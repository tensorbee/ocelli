/* global cells, captureDeviceEpoch, residencyHandleOf, requireExport, runSegSelection:writable, post:writable */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";

const physical = /apple|metal|nvidia|intel|radeon|amd|qualcomm|adreno|mali|arm/u;
const software = /swiftshader|llvmpipe|softpipe|software|basic render|lavapipe/u;
const positive = value => Number.isSafeInteger(value) && value > 0;

// Appended to the verified worker only in named remote SEG mode.
// Wraps the native calls that already happen without changing their results,
// ordering, ownership or arguments. The exact two selection calls are sync.
function watchRemoteOutlineProvider(name) {
  const api = globalThis;
  const devices = new WeakMap(), contexts = new WeakMap(), glSources = new WeakMap();
  const evidence = new Map();
  let active = null;
  const originalContext = api.OffscreenCanvas.prototype.getContext;
  api.OffscreenCanvas.prototype.getContext = function (kind, ...args) {
    const context = originalContext.call(this, kind, ...args);
    if (context && kind === "webgpu" && !contexts.has(context)) contexts.set(context, { canvas: this });
    if (context && kind === "webgl2" && !glSources.has(this)) {
      const extension = context.getExtension("WEBGL_debug_renderer_info");
      const renderer = extension ? context.getParameter(extension.UNMASKED_RENDERER_WEBGL) : "";
      glSources.set(this, { context, renderer });
    }
    return context;
  };

  if (api.GPUAdapter && api.GPUCanvasContext && api.GPUQueue) {
    const requestDevice = api.GPUAdapter.prototype.requestDevice;
    api.GPUAdapter.prototype.requestDevice = async function (...args) {
      const device = await requestDevice.apply(this, args);
      const info = this.info ?? device.adapterInfo;
      devices.set(device, { queue: device.queue,
        adapter: [info?.vendor, info?.architecture, info?.device, info?.description].filter(Boolean).join(" "),
        fallback: info?.isFallbackAdapter ?? null });
      return device;
    };
    const configure = api.GPUCanvasContext.prototype.configure;
    api.GPUCanvasContext.prototype.configure = function (configuration) {
      const result = configure.call(this, configuration);
      const entry = contexts.get(this);
      if (entry) entry.device = devices.get(configuration.device);
      return result;
    };
    const getTexture = api.GPUCanvasContext.prototype.getCurrentTexture;
    api.GPUCanvasContext.prototype.getCurrentTexture = function () {
      const texture = getTexture.call(this);
      const entry = contexts.get(this);
      if (active && entry?.canvas === active.canvas && entry.device) active.device = entry.device;
      return texture;
    };
    const submit = api.GPUQueue.prototype.submit;
    api.GPUQueue.prototype.submit = function (...args) {
      const result = submit.apply(this, args);
      if (active?.device?.queue === this) active.submissions += 1;
      return result;
    };
  }

  if (api.WebGL2RenderingContext && api.OffscreenCanvasRenderingContext2D) {
    for (const verb of ["drawArrays", "drawElements", "drawArraysInstanced", "drawElementsInstanced", "blitFramebuffer"]) {
      const draw = api.WebGL2RenderingContext.prototype[verb];
      api.WebGL2RenderingContext.prototype[verb] = function (...args) {
        const result = draw.apply(this, args);
        if (active) active.glDraws.add(this);
        return result;
      };
    }
    const copy = api.OffscreenCanvasRenderingContext2D.prototype.drawImage;
    api.OffscreenCanvasRenderingContext2D.prototype.drawImage = function (source, ...args) {
      const result = copy.call(this, source, ...args);
      const gl = glSources.get(source);
      if (active && this.canvas === active.canvas && gl && active.glDraws.has(gl.context)) {
        active.renderer = gl.renderer;
        active.copies += 1;
      }
      return result;
    };
  }

  const originalPost = post;
  post = function (message) {
    if (active && message.id === active.id && message.kind === "status" && message.ok) active.reply = message;
    return originalPost(message);
  };

  const select = runSegSelection;
  runSegSelection = function (request) {
    const { id, viewport, generation, series, residencyId: residency, expectedRevision, style } = request;
    const cell = cells.get(viewport);
    const transaction = { id, canvas: cell?.canvas, submissions: 0, copies: 0, glDraws: new Set() };
    active = transaction;
    try {
      const result = select(request);
      const reply = transaction.reply;
      if (cell && reply?.viewport === viewport && reply.generation === generation && reply.series === series &&
          reply.residencyId === residency && reply.segRevision === expectedRevision + 1) {
        const { device, submissions, renderer, copies } = transaction;
        evidence.set(reply.segRevision, { cell, owner: { viewport, generation, series, residency },
          id, revision: reply.segRevision, style, remote: Boolean(request.remote), epoch: captureDeviceEpoch,
          webgpu: device ? { adapter: device.adapter, fallback: device.fallback, submissions } : null,
          webgl2: renderer ? { renderer, copies } : null });
      }
      return result;
    } finally {
      active = null;
    }
  };

  const channel = new api.BroadcastChannel(name);
  channel.onmessage = async ({ data }) => {
    if (data?.kind !== "inspect") return;
    const proof = evidence.get(data.revision);
    if (!proof) return;
    const { cell, ...receipt } = proof;
    const { owner, epoch } = receipt;
    const current = () => cells.get(owner.viewport) === cell && cell.generation === owner.generation &&
      captureDeviceEpoch === epoch && residencyHandleOf(owner.series) === owner.residency;
    if (!current() || !Object.keys(owner).every(key => owner[key] === data.owner?.[key])) return;
    const tier = await requireExport("resolvedTier")();
    if (current()) channel.postMessage({ ...receipt, tier });
  };
}

export function remoteProviderWorkerSuffix(raw, digest, name) {
  assert.equal(createHash("sha256").update(raw).digest("hex"), digest, "served volume worker source drift");
  return `\n;(${watchRemoteOutlineProvider.toString()})(${JSON.stringify(name)});\n`;
}

export function verifyRemoteProvider(records, planes) {
  assert.equal(records?.length, 2, "both real overlay publications must have provider evidence");
  const [applied, cleared] = records;
  assert.ok(["A", "B"].includes(applied?.tier) && cleared?.tier === applied.tier,
    "missing one consistent GPU renderer on the actual worker");
  assert.ok(Number.isSafeInteger(applied.epoch) && applied.epoch >= 0 && cleared.epoch === applied.epoch,
    "worker device changed between physical outline and clear");
  assert.ok(positive(applied.id) && positive(cleared.id) && cleared.id > applied.id);
  assert.ok(positive(applied.owner?.series) && cleared.owner?.series === applied.owner.series,
    "worker did not retain the selected local series");
  for (const [index, [phase, proof]] of [["applied", applied], ["cleared", cleared]].entries()) {
    const { viewport, generation, series, residency, revision } = planes[phase];
    assert.deepEqual(proof.owner, { viewport, generation, residency, series },
      "GPU worker draw belongs to a different viewport, generation or residency");
    assert.deepEqual([proof.revision, proof.style, proof.remote], [revision, index ? 0 : 2, index === 0],
      "GPU draw was not the actual outline or clear transaction");
    if (proof.tier === "A") {
      const adapter = proof.webgpu?.adapter?.toLowerCase() ?? "";
      assert.ok(physical.test(adapter) && !software.test(adapter) && proof.webgpu.fallback !== true &&
        positive(proof.webgpu.submissions) && proof.webgl2 === null, "no physical WebGPU surface submission");
    } else {
      const renderer = proof.webgl2?.renderer?.toLowerCase() ?? "";
      assert.ok(physical.test(renderer) && !software.test(renderer) &&
        positive(proof.webgl2.copies) && proof.webgpu === null, "no physical WebGL2 draw copied into the MPR canvas");
    }
  }
  return { tier: applied.tier, provider: applied.tier === "A" ? "webgpu" : "webgl2" };
}
