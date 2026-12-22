/// <reference types="@webgpu/types" />

import type { InferenceSession, Tensor } from "onnxruntime-web/webgpu";

type Ort = typeof import("onnxruntime-web/webgpu");

export interface VolumeGpuTensor {
  readonly buffer: GPUBuffer;
  readonly logicalBytes: bigint;
  readonly shape: Uint32Array;
}

export interface GpuInferenceRequest {
  /** The worker caller holds the model and input buffer immutable through settlement. */
  readonly model: Uint8Array;
  readonly inputName: string;
  readonly outputName: string;
  readonly input: VolumeGpuTensor;
  readonly output: VolumeGpuTensor;
}

interface BoundTensor {
  readonly buffer: GPUBuffer;
  readonly shape: readonly number[];
}

type BoundInference = Omit<GpuInferenceRequest, "input" | "output"> & {
  readonly input: BoundTensor;
  readonly output: BoundTensor;
};

const ORT_VERSION = "1.30.0";
const ORT_MODULE = "/lib/onnxruntime-web/ort.webgpu.min.mjs";
let runtime: Promise<Ort> | undefined;
const readers = new WeakMap<GPUBuffer, number>();
const destinations = new WeakSet<GPUBuffer>();
// ORT's Asyncify instance is shared by the worker. Queue requests while
// retaining their reservations so duplicate destinations refuse immediately.
let tail = Promise.resolve();

function loadRuntime(): Promise<Ort> {
  runtime ??= (import(/* @vite-ignore */ ORT_MODULE) as Promise<Ort>).then(ort => {
    if (ort.env.versions.web !== ORT_VERSION) throw new Error("gpu-inference-runtime");
    ort.env.wasm.numThreads = 1;
    ort.env.wasm.proxy = false;
    ort.env.wasm.wasmPaths = new URL("/lib/onnxruntime-web/", globalThis.location.origin).href;
    return ort;
  }).catch(() => {
    runtime = undefined;
    throw new Error("gpu-inference-runtime");
  });
  return runtime;
}

function matchesTensor(
  entries: readonly InferenceSession.ValueMetadata[],
  name: string,
  shape: readonly number[],
): boolean {
  const entry = entries[0];
  return entries.length === 1 && entry !== undefined && entry.name === name && entry.isTensor &&
    entry.type === "float32" && entry.shape.length === shape.length &&
    shape.every((size, axis) => entry.shape[axis] === size);
}

/** Run only on the renderer's current device. The device callback validates
 * both Rust leases and the cell generation at each asynchronous boundary. */
export function runGpuInference(
  request: GpuInferenceRequest,
  currentDevice: () => GPUDevice,
): Promise<VolumeGpuTensor> {
  const { model, inputName, outputName, input, output } = request;
  if (!(model instanceof Uint8Array) || model.byteLength === 0 || !inputName || !outputName) {
    return Promise.reject(new Error("gpu-inference-invalid-model"));
  }
  const device = currentDevice();
  const inputBuffer = input.buffer;
  const outputBuffer = output.buffer;
  if (inputBuffer === outputBuffer) {
    return Promise.reject(new Error("gpu-inference-invalid-tensor"));
  }
  if (destinations.has(inputBuffer) || destinations.has(outputBuffer) || readers.has(outputBuffer)) {
    return Promise.reject(new Error("gpu-inference-busy"));
  }
  const binding: BoundInference = {
    model, inputName, outputName,
    input: { buffer: inputBuffer, shape: Array.from(input.shape) },
    output: { buffer: outputBuffer, shape: Array.from(output.shape) },
  };
  readers.set(inputBuffer, (readers.get(inputBuffer) ?? 0) + 1);
  destinations.add(outputBuffer);
  const checkCurrent = () => {
    if (currentDevice() !== device) throw new Error("gpu-inference-stale");
  };
  const started = tail.then(async () => {
    await execute(binding, device, checkCurrent);
    checkCurrent();
    return output;
  }).finally(() => {
    const count = (readers.get(inputBuffer) ?? 1) - 1;
    if (count === 0) readers.delete(inputBuffer);
    else readers.set(inputBuffer, count);
    destinations.delete(outputBuffer);
  });
  tail = started.then(() => undefined, () => undefined);
  return started;
}

async function execute(
  { model, inputName, outputName, input, output }: BoundInference,
  device: GPUDevice,
  checkCurrent: () => void,
): Promise<void> {
  checkCurrent();
  const inputBuffer = input.buffer;
  const outputBuffer = output.buffer;
  const shapeIn = input.shape;
  const shapeOut = output.shape;
  let session: InferenceSession | undefined;
  let inputTensor: Tensor | undefined;
  let outputTensor: Tensor | undefined;
  let result: InferenceSession.ReturnType | undefined;
  let submitted = false;
  try {
    const ort = await loadRuntime();
    checkCurrent();
    try {
      session = await ort.InferenceSession.create(model, {
        executionProviders: [{ name: "webgpu", device }],
        preferredOutputLocation: "gpu-buffer",
        extra: { session: { disable_cpu_ep_fallback: "1" } },
      });
    } catch {
      checkCurrent();
      throw new Error("gpu-inference-model-refused");
    }
    checkCurrent();
    if (!matchesTensor(session.inputMetadata, inputName, shapeIn) ||
      !matchesTensor(session.outputMetadata, outputName, shapeOut)) {
      throw new Error("gpu-inference-invalid-tensor");
    }
    try {
      inputTensor = ort.Tensor.fromGpuBuffer(inputBuffer, { dataType: "float32", dims: shapeIn });
      outputTensor = ort.Tensor.fromGpuBuffer(outputBuffer, { dataType: "float32", dims: shapeOut });
      submitted = true;
      result = await session.run({ [inputName]: inputTensor }, { [outputName]: outputTensor });
      await device.queue.onSubmittedWorkDone();
      submitted = false;
    } catch {
      checkCurrent();
      throw new Error("gpu-inference-execution");
    }
    checkCurrent();
    const received = result[outputName];
    if (received?.location !== "gpu-buffer" || received.gpuBuffer !== outputBuffer) {
      throw new Error("gpu-inference-output");
    }
  } finally {
    if (submitted) await device.queue.onSubmittedWorkDone().catch(() => {});
    try {
      for (const tensor of new Set([inputTensor, outputTensor, ...Object.values(result ?? {})])) {
        tensor?.dispose();
      }
    } finally {
      await session?.release();
    }
  }
}
