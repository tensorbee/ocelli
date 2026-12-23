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
  readonly prompt?: { readonly name: string; readonly tensor: VolumeGpuTensor };
  readonly output: VolumeGpuTensor;
}

interface BoundTensor {
  readonly buffer: GPUBuffer;
  readonly shape: readonly number[];
}

type BoundInference = Omit<GpuInferenceRequest, "input" | "output" | "prompt"> & {
  readonly input: BoundTensor;
  readonly prompt?: { readonly name: string; readonly tensor: BoundTensor };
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
  entry: InferenceSession.ValueMetadata | undefined,
  name: string,
  shape: readonly number[],
  spatialSymbols = false,
): boolean {
  return entry !== undefined && entry.name === name && entry.isTensor &&
    entry.type === "float32" && entry.shape.length === shape.length &&
    shape.every((size, axis) => {
      const dimension = entry.shape[axis];
      return dimension === size ||
        (spatialSymbols && axis >= 2 && typeof dimension === "string" && dimension !== "");
    });
}

/** Run only on the renderer's current device. The device callback validates
 * both Rust leases and the cell generation at each asynchronous boundary. */
export function runGpuInference(
  request: GpuInferenceRequest,
  currentDevice: () => GPUDevice,
): Promise<VolumeGpuTensor> {
  const { model, inputName, outputName, input, output, prompt } = request;
  if (!(model instanceof Uint8Array) || model.byteLength === 0 || !inputName || !outputName) {
    return Promise.reject(new Error("gpu-inference-invalid-model"));
  }
  const device = currentDevice();
  const inputBuffer = input.buffer;
  const outputBuffer = output.buffer;
  const inputBuffers = [inputBuffer];
  const boundPrompt = prompt && {
    name: prompt.name,
    tensor: { buffer: prompt.tensor.buffer, shape: Array.from(prompt.tensor.shape) },
  };
  if (boundPrompt) {
    if (!boundPrompt.name || boundPrompt.name === inputName || boundPrompt.tensor.buffer === inputBuffer) {
      return Promise.reject(new Error("gpu-inference-invalid-tensor"));
    }
    inputBuffers.push(boundPrompt.tensor.buffer);
  }
  if (inputBuffers.includes(outputBuffer)) {
    return Promise.reject(new Error("gpu-inference-invalid-tensor"));
  }
  if (inputBuffers.some(buffer => destinations.has(buffer)) || destinations.has(outputBuffer) || readers.has(outputBuffer)) {
    return Promise.reject(new Error("gpu-inference-busy"));
  }
  const binding: BoundInference = {
    model, inputName, outputName,
    input: { buffer: inputBuffer, shape: Array.from(input.shape) },
    output: { buffer: outputBuffer, shape: Array.from(output.shape) },
    ...(boundPrompt && { prompt: boundPrompt }),
  };
  for (const buffer of inputBuffers) readers.set(buffer, (readers.get(buffer) ?? 0) + 1);
  destinations.add(outputBuffer);
  const checkCurrent = () => {
    if (currentDevice() !== device) throw new Error("gpu-inference-stale");
  };
  const started = tail.then(async () => {
    await execute(binding, device, checkCurrent);
    checkCurrent();
    return output;
  }).finally(() => {
    for (const buffer of inputBuffers) {
      const count = (readers.get(buffer) ?? 1) - 1;
      if (count === 0) readers.delete(buffer);
      else readers.set(buffer, count);
    }
    destinations.delete(outputBuffer);
  });
  tail = started.then(() => undefined, () => undefined);
  return started;
}

async function execute(
  { model, inputName, outputName, input, output, prompt }: BoundInference,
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
  let promptTensor: Tensor | undefined;
  let result: InferenceSession.ReturnType | undefined;
  let submitted = false;
  let scoped = false;
  let gpuFailed = false;
  try {
    const ort = await loadRuntime();
    checkCurrent();
    if (prompt) {
      device.pushErrorScope("internal");
      device.pushErrorScope("out-of-memory");
      device.pushErrorScope("validation");
      scoped = true;
    }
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
    const { inputMetadata, outputMetadata } = session;
    const samples = inputMetadata.find(entry => entry.name === inputName);
    const promptEntry = prompt && inputMetadata.find(entry => entry.name === prompt.name);
    if (inputMetadata.length !== (prompt ? 2 : 1) || outputMetadata.length !== 1 ||
      !matchesTensor(samples, inputName, shapeIn, Boolean(prompt)) ||
      !matchesTensor(outputMetadata[0], outputName, shapeOut, Boolean(prompt)) ||
      (prompt && !matchesTensor(promptEntry, prompt.name, prompt.tensor.shape))) {
      throw new Error("gpu-inference-invalid-tensor");
    }
    try {
      inputTensor = ort.Tensor.fromGpuBuffer(inputBuffer, { dataType: "float32", dims: shapeIn });
      outputTensor = ort.Tensor.fromGpuBuffer(outputBuffer, { dataType: "float32", dims: shapeOut });
      const feeds = { [inputName]: inputTensor };
      if (prompt) {
        promptTensor = ort.Tensor.fromGpuBuffer(prompt.tensor.buffer, {
          dataType: "float32", dims: prompt.tensor.shape,
        });
        feeds[prompt.name] = promptTensor;
      }
      submitted = true;
      result = await session.run(feeds, { [outputName]: outputTensor });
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
    try {
      if (submitted) await device.queue.onSubmittedWorkDone().catch(() => {});
      try {
        for (const tensor of new Set([inputTensor, outputTensor, promptTensor, ...Object.values(result ?? {})])) {
          tensor?.dispose();
        }
      } finally {
        await session?.release();
      }
    } finally {
      if (scoped) {
        // Queue completion can also settle a rejected WebGPU command.
        const errors = await Promise.all([
          device.popErrorScope(), device.popErrorScope(), device.popErrorScope(),
        ]);
        gpuFailed = errors.some(error => error !== null);
      }
    }
  }
  if (gpuFailed) {
    checkCurrent();
    throw new Error("gpu-inference-execution");
  }
}
