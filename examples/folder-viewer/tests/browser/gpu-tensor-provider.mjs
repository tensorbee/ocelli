/* global OffscreenCanvas, Worker */
import assert from "node:assert/strict";
import { isEntryPoint } from "../../../../tools/bench/src/paths.mjs";
import {
  ensureViewerBinary, reportedBuild, startViewer, stopViewer,
} from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { GPU_ARGS, TIER_C_ARGS } from "./gpu_env.mjs";
import { LIFECYCLE_WRAP } from "./volume-ray.mjs";

// ONNX IR 8, opset 13. Transpose [2,3] over the default reversed axes,
// then add a [3,2] initializer with values 1, 3, 9, 27, 81, 243.
const MODEL = "CAg6sQEKIAoHc2FtcGxlcxIKdHJhbnNwb3NlZCIJVHJhbnNwb3NlCh8KCnRyYW5zcG9zZWQKBGJpYXMSBnNjb3JlcyIDQWRkEg90ZW5zb3ItcHJvdmlkZXIqJggDCAIQAUIEYmlhc0oYAACAPwAAQEAAABBBAADYQQAAokIAAHNDWhkKB3NhbXBsZXMSDgoMCAESCAoCCAIKAggDYhgKBnNjb3JlcxIOCgwIARIICgIIAwoCCAJCAhAN";

const WORKER_ROUTE = "/gpu-tensor-provider-worker.js";
const WASM = "/lib/ocelli-volume/ocelli_wasm.js";

function workerSource(tier) {
  return `
    const tier = ${JSON.stringify(tier)};
    ${tier === "A" ? LIFECYCLE_WRAP : ""}
    if (tier === "B") Object.defineProperty(navigator, "gpu", { value: undefined });
    const { prepareVolumeInferenceTensor, runVolumeGpuInference } =
      await import("/volume-worker.js");
    const glue = await import(${JSON.stringify(WASM)});
    const delegate = self.onmessage;
    let resumeProbe;
    const model = Uint8Array.from(atob(${JSON.stringify(MODEL)}), c => c.charCodeAt(0));
    const fail = (reason) => { throw new Error(reason); };
    const refusal = async (fn, expected) => {
      try { await fn(); }
      catch (error) {
        if ((error?.message ?? error) === expected) return;
        fail("wrong refusal for " + expected);
      }
      fail("accepted " + expected);
    };
    const equal = (actual, expected) =>
      actual.length === expected.length && actual.every((value, index) => value === expected[index]);
    const prepare = (shape, generation = 1) =>
      prepareVolumeInferenceTensor(0, generation, new Uint32Array(shape));
    async function checkRaster(device, gpuBuffer, expected) {
      const read = device.createBuffer({ size: 24, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
      try {
        const encoder = device.createCommandEncoder();
        encoder.copyBufferToBuffer(gpuBuffer, 0, read, 0, 24);
        device.queue.submit([encoder.finish()]);
        await read.mapAsync(GPUMapMode.READ);
        if (!equal(Array.from(new Float32Array(read.getMappedRange())), expected)) fail("GPU output mismatch");
      } finally {
        read.destroy();
      }
    }
    async function probe() {
      if (await glue.resolvedTier() !== tier) fail("unexpected renderer tier");
      if (tier !== "A") {
        await refusal(() => prepare([2, 3]), "gpu-inference-unavailable");
        return { tier, refused: true };
      }
      await refusal(() => prepare([2, 0]), "gpu-inference-invalid-tensor");
      await refusal(() => prepareVolumeInferenceTensor(0, 1, [2.5, 3]), "gpu-inference-invalid-tensor");
      const input = prepare([2, 3]);
      const output = prepare([3, 2]);
      const other = prepare([3, 2]);
      const wrong = prepare([2, 3]);
      const options = { viewport: 0, generation: 1, model, inputName: "samples", outputName: "scores", input, output };
      const device = glue.volumeGpuInferenceDevice(0, 1, input, output);
      if (input.logicalBytes !== 24n || input.buffer.size !== 32) fail("GPU tensor extent mismatch");
      const queue = device.queue;
      let submits = 0, dispatches = 0, newDevices = 0;
      const submit = GPUQueue.prototype.submit;
      const dispatch = GPUComputePassEncoder.prototype.dispatchWorkgroups;
      const requestDevice = GPUAdapter.prototype.requestDevice;
      try {
        GPUQueue.prototype.submit = function (...args) {
          if (this === queue) submits += 1;
          return submit.apply(this, args);
        };
        GPUComputePassEncoder.prototype.dispatchWorkgroups = function (...args) {
          dispatches += 1;
          return dispatch.apply(this, args);
        };
        GPUAdapter.prototype.requestDevice = function (...args) {
          newDevices += 1;
          return requestDevice.apply(this, args);
        };
        queue.writeBuffer(input.buffer, 0, new Float32Array([2, 4, 7, 11, 16, 22]));
        const reusedOptions = { ...options };
        const inference = runVolumeGpuInference(reusedOptions);
        reusedOptions.output = wrong;
        await refusal(() => runVolumeGpuInference(options), "gpu-inference-busy");
        if (await inference !== output || submits === 0 || dispatches === 0 || newDevices !== 0) {
          fail("the renderer queue did not execute the bound WebGPU inference");
        }
        await checkRaster(device, output.buffer, [3, 14, 13, 43, 88, 265]);
        await refusal(() => runVolumeGpuInference({ ...options, output: wrong }), "gpu-inference-invalid-tensor");
        await refusal(() => runVolumeGpuInference({ ...options, generation: 2 }), "gpu-inference-stale");
        queue.writeBuffer(input.buffer, 0, new Float32Array([1, 2, 3, 4, 5, 6]));
        if (await runVolumeGpuInference({ ...options, output: other }) !== other) fail("retry did not return its output");
        await checkRaster(device, other.buffer, [2, 7, 11, 32, 84, 249]);
        const workDone = GPUQueue.prototype.onSubmittedWorkDone;
        let arrived;
        const paused = new Promise(resolve => { arrived = resolve; });
        const resume = new Promise(resolve => { resumeProbe = resolve; });
        GPUQueue.prototype.onSubmittedWorkDone = function (...args) {
          const done = workDone.apply(this, args);
          if (this !== queue || !arrived) return done;
          arrived();
          arrived = undefined;
          return done.then(() => resume);
        };
        try {
          const stale = refusal(() => runVolumeGpuInference(options), "gpu-inference-stale");
          await Promise.race([paused, stale]);
          self.postMessage({ kind: "replace-generation" });
          await stale;
          await refusal(
            () => runVolumeGpuInference({ ...options, generation: 2 }),
            "gpu-inference-stale",
          );
        } finally {
          GPUQueue.prototype.onSubmittedWorkDone = workDone;
        }
      } finally {
        GPUQueue.prototype.submit = submit;
        GPUComputePassEncoder.prototype.dispatchWorkgroups = dispatch;
        GPUAdapter.prototype.requestDevice = requestDevice;
      }
      const foreignAdapter = await navigator.gpu.requestAdapter();
      if (!foreignAdapter) fail("missing foreign adapter");
      const foreign = await foreignAdapter.requestDevice();
      const next = prepare([2, 3], 2);
      const nextOutput = prepare([3, 2], 2);
      const current = { ...options, generation: 2, input: next, output: nextOutput };
      try {
        const buffer = foreign.createBuffer({ size: 32, usage: GPUBufferUsage.STORAGE });
        await refusal(() => runVolumeGpuInference({
          ...current, input: { buffer, shape: next.shape, logicalBytes: 24n },
        }), "gpu-inference-invalid-tensor");
        queue.writeBuffer(next.buffer, 0, new Float32Array([2, 4, 7, 11, 16, 22]));
        if (await runVolumeGpuInference(current) !== nextOutput) fail("replacement could not infer");
        await checkRaster(device, nextOutput.buffer, [3, 14, 13, 43, 88, 265]);
      } finally {
        foreign.destroy();
      }
      const loss = new BroadcastChannel("ocelli-f255-synthetic-loss");
      try {
        await new Promise(resolve => {
          loss.onmessage = ({ data }) => { if (data === "delivered") resolve(); };
          loss.postMessage("retire device");
        });
      } finally {
        loss.close();
      }
      if (await glue.volumeRecover() !== 1) fail("physical renderer replacement did not recover");
      await refusal(() => runVolumeGpuInference(current), "gpu-inference-stale");
      const replacement = prepare([2, 3], 2);
      const replacementOutput = prepare([3, 2], 2);
      const newDevice = glue.volumeGpuInferenceDevice(0, 2, replacement, replacementOutput);
      if (newDevice === device) fail("the renderer reused the retired device");
      newDevice.queue.writeBuffer(replacement.buffer, 0, new Float32Array([2, 4, 7, 11, 16, 22]));
      if (await runVolumeGpuInference({ ...current, input: replacement, output: replacementOutput }) !== replacementOutput) {
        fail("the replacement renderer did not complete inference");
      }
      await checkRaster(newDevice, replacementOutput.buffer, [3, 14, 13, 43, 88, 265]);
      return { tier, submits, dispatches, newDevices, numeric: true, refusal: true, recovered: true };
    }
    self.onmessage = event => {
      if (event.data.kind === "resume-probe") {
        resumeProbe();
        return;
      }
      if (event.data.kind !== "probe") return delegate(event);
      void probe().then(
        evidence => self.postMessage({ kind: "proof", evidence }),
        error => self.postMessage({ kind: "proof", error: String(error) }),
      );
    };
    self.postMessage({ kind: "probe-ready" });
  `;
}

async function checkTier(chromium, url, tier) {
  const approved = process.env.OCELLI_F262_CHROME_VERSION;
  const cpuArgs = approved ? ["--disable-3d-apis", "--disable-gpu", "--disable-webgl"] : TIER_C_ARGS;
  const browser = await chromium.launch({
    ...(approved ? { channel: "chrome", headless: false } : {}),
    args: tier === "C" ? cpuArgs : GPU_ARGS,
  });
  try {
    if (approved) assert.equal(browser.version(), approved);
    const page = await browser.newPage();
    const requested = [];
    const messages = [];
    page.on("request", request => requested.push(request.url()));
    page.on("console", message => messages.push(message.text()));
    await page.route("**" + WORKER_ROUTE, route => route.fulfill({
      contentType: "text/javascript", body: workerSource(tier),
      headers: { "Content-Security-Policy": "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'" },
    }));
    await page.goto(url);
    const proof = await page.evaluate(async (path) => {
      const worker = new Worker(path, { type: "module" });
      try {
        return await new Promise((resolve, reject) => {
          const replies = [];
          const deadline = setTimeout(() => reject(new Error("GPU inference worker timed out after " + replies.join(", "))), 45000);
          worker.onerror = (event) => { clearTimeout(deadline); reject(new Error(event.message)); };
          worker.onmessage = ({ data }) => {
            const kind = data?.kind;
            const keys = Object.keys(data ?? {});
            const expected = kind === "status"
              ? ["kind", "ok", "id", "viewport", "generation", ...(data.id === 1 ? ["gpu"] : [])]
              : kind === "proof"
                ? ["kind", data.error ? "error" : "evidence"]
                : ["probe-ready", "replace-generation"].includes(kind) ? ["kind"] : null;
            if (!expected || expected.length !== keys.length || !keys.every(key => expected.includes(key)) ||
              keys.some(key => key !== "evidence" && !["string", "boolean", "number"].includes(typeof data[key]))) {
              clearTimeout(deadline);
              reject(new Error("Unexpected inference worker message " + kind));
              return;
            }
            replies.push(data.kind + (data.id === undefined ? "" : " " + data.id));
            if (data.kind === "probe-ready") {
              const canvas = new OffscreenCanvas(32, 32);
              worker.postMessage({
                kind: "stage", id: 1, viewport: 0, generation: 1, width: 32, height: 32, dpr: 1, canvas,
              }, [canvas]);
            }
            if (data.kind === "replace-generation") {
              worker.postMessage({ kind: "stage", id: 2, viewport: 0, generation: 2 });
            }
            if (data.kind === "status" && data.id === 2) {
              if (data.ok) worker.postMessage({ kind: "resume-probe" });
              else { clearTimeout(deadline); reject(new Error("renderer replacement refused")); }
            }
            if (data.kind === "status" && data.id === 1) {
              if (data.ok) worker.postMessage({ kind: "probe" });
              else { clearTimeout(deadline); reject(new Error("renderer bind refused")); }
            }
            if (data.kind === "proof") {
              clearTimeout(deadline);
              if (data.error) reject(new Error(data.error));
              else resolve(data.evidence);
            }
          };
        });
      } finally {
        worker.terminate();
      }
    }, WORKER_ROUTE).catch(error => {
      throw new Error("GPU inference probe failed " + JSON.stringify({ requested, messages }), { cause: error });
    });
    assert.equal(proof.tier, tier);
    assert.ok(requested.every(request => new URL(request).origin === new URL(url).origin));
    if (tier === "A") {
      assert.deepEqual(Object.keys(proof).sort(), ["dispatches", "newDevices", "numeric", "recovered", "refusal", "submits", "tier"]);
      assert.ok(Number.isSafeInteger(proof.dispatches) && proof.dispatches > 0);
      assert.ok(Number.isSafeInteger(proof.submits) && proof.submits > 0);
      assert.equal(proof.newDevices, 0);
      assert.equal(proof.numeric, true);
      assert.equal(proof.refusal, true);
      assert.equal(proof.recovered, true);
      for (const asset of ["ort.webgpu.min.mjs", "ort-wasm-simd-threaded.asyncify.mjs", "ort-wasm-simd-threaded.asyncify.wasm"]) {
        assert.ok(requested.some(request => new URL(request).pathname === "/lib/onnxruntime-web/" + asset), asset);
      }
    } else {
      assert.deepEqual(proof, { tier, refused: true });
      assert.ok(!requested.some(request => new URL(request).pathname.startsWith("/lib/onnxruntime-web/")));
    }
    console.log("F-132 GPU tensor provider " + tier + " " + JSON.stringify({ chrome: browser.version(), ...proof }));
  } finally {
    await browser.close();
  }
}

async function main() {
  const tier = process.argv[2] ?? "A";
  assert.ok(["A", "B", "C"].includes(tier));
  const binary = process.env.F132_VIEWER_BINARY || await ensureViewerBinary("release", true);
  const server = await startViewer(binary);
  try {
    assert.equal(await reportedBuild(server.url), "release");
    const { chromium } = await loadPlaywright();
    await checkTier(chromium, server.url, tier);
  } finally {
    await stopViewer(server.child);
  }
}

if (isEntryPoint(import.meta.url)) await main();
