/* global remoteOwnerAt */
// F-255 controls on the canonical viewer and the actual volume-worker canvas.
/* global cells, residencyHandleOf, requireExport */
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ensureViewerBinary, longEl, median, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { GPU_ARGS, GPU_COUNT_WRAP, TIER_C_ARGS } from "./gpu_env.mjs";
import { choosePicker } from "./select-picker.mjs";
import { isEntryPoint } from "../../../../tools/bench/src/paths.mjs";

const CELL = '.cell[data-cell="0"]';
const CANVAS = `${CELL} .mpr-plane`;
const APPEARANCE = `${CELL} [data-volume-appearance]`;
const STACK = `${CELL} .stage canvas.view`;
const CT = "1.2.840.10008.5.1.4.1.1.2";

// F-121. Equipped evidence runs the approved Chrome stable build named by
// the common equipped variables. On Linux that build exposes no WebGPU
// adapter in headless mode, so it also opens a headed window. The gate's
// default stays the bundled headless Chromium it already installs.
const EQUIPPED = process.env.OCELLI_F262_EQUIPPED === "1";
const APPROVED_CHROME = process.env.OCELLI_F262_CHROME_VERSION ?? "";
const launchChromium = async (chromium, args) => {
  const browser = await chromium.launch({
    ...(EQUIPPED ? { channel: "chrome" } : {}),
    headless: !EQUIPPED,
    args,
  });
  if (EQUIPPED) {
    assert.match(APPROVED_CHROME, /^\d+\.\d+\.\d+\.\d+$/u,
      "the equipped run needs OCELLI_F262_CHROME_VERSION");
    assert.equal(browser.version(), APPROVED_CHROME,
      "the launched Chrome is not the approved equipped version");
  }
  return browser;
};
export const WEBGL_COUNT_WRAP = `
(() => {
  const get = self.OffscreenCanvas.prototype.getContext;
  self.OffscreenCanvas.prototype.getContext = function (kind, ...args) {
    const result = get.call(this, kind, ...args);
    if (kind === "webgl2" && result) {
      const debug = result.getExtension("WEBGL_debug_renderer_info");
      const renderer = debug ? result.getParameter(debug.UNMASKED_RENDERER_WEBGL) : result.getParameter(result.RENDERER);
      console.log("[gpucount] WebGL2 " + renderer);
      console.log("[gpucount] GL sampled " + result.getParameter(result.MAX_TEXTURE_IMAGE_UNITS));
      console.log("[gpucount] GL maxtexture " + result.getParameter(result.MAX_TEXTURE_SIZE));
      const upload = result.texSubImage3D;
      result.texSubImage3D = function (...uploadArgs) {
        console.log("[gpucount] brick upload");
        return upload.apply(this, uploadArgs);
      };
      const bind = result.bindTexture;
      result.bindTexture = function (target, texture) {
        if (target === this.TEXTURE_3D && texture) console.log("[gpucount] ray binding");
        return bind.call(this, target, texture);
      };
    }
    return result;
  };
})();
`;
const WEBGPU_LIMIT_WRAP = `
(() => {
  if (!self.GPUAdapter || !self.GPUQueue) return;
  const request = self.GPUAdapter.prototype.requestDevice;
  self.GPUAdapter.prototype.requestDevice = async function (...args) {
    const device = await request.apply(this, args);
    console.log("[gpucount] limits " + device.limits.maxSampledTexturesPerShaderStage + " " + device.limits.maxBindingsPerBindGroup + " " + device.limits.maxTextureDimension2D);
    return device;
  };
  const upload = self.GPUQueue.prototype.writeTexture;
  self.GPUQueue.prototype.writeTexture = function (destination, ...args) {
    if (destination.texture.dimension === "3d") console.log("[gpucount] brick upload");
    return upload.call(this, destination, ...args);
  };
  const bind = self.GPUDevice.prototype.createBindGroup;
  self.GPUDevice.prototype.createBindGroup = function (descriptor) {
    if (descriptor.label === "ocelli volume ray source") console.log("[gpucount] ray binding");
    return bind.call(this, descriptor);
  };
})();
`;
const FORCE_WEBGL_WRAP = `
Object.defineProperty(self.navigator, "gpu", { value: undefined });
console.log("[gpucount] WebGPU disabled for the explicit WebGL2 observation");
`;

// The fixture chooses the recoverable notification while still destroying
// the old physical device. The worker must open a real replacement device.
export const LIFECYCLE_WRAP = `
(() => {
  if (!self.GPUAdapter) return;
  const request = self.GPUAdapter.prototype.requestDevice;
  let active = null;
  const channel = new BroadcastChannel("ocelli-f255-synthetic-loss");
  channel.onmessage = () => {
    if (!active) return;
    const { device, inject } = active;
    active = null;
    inject({ reason: "unknown", message: "Synthetic notification for the F-255 recovery control" });
    device.destroy();
    channel.postMessage("delivered");
  };
  self.GPUAdapter.prototype.requestDevice = async function (descriptor) {
    const device = await request.call(this, descriptor);
    if (descriptor?.label !== "ocelli device") return device;
    const original = device.lost;
    let inject;
    const notice = new Promise((resolve) => { inject = resolve; });
    Object.defineProperty(device, "lost", { value: Promise.race([notice, original]) });
    active = { device, inject };
    console.log("[gpucount] lifecycle physical volume device");
    return device;
  };
})();
`;

async function rayLifecycle(page, adapter, tier, applied) {
  const original = await snapshot(page);
  const repeat = await postLifecycleRequest(page, {
    kind: "ray", azimuthDeg: applied.azimuthDeg, elevationDeg: applied.elevationDeg,
    panXmm: applied.panXmm, panYmm: applied.panYmm, zoom: applied.zoom,
  });
  assert.equal(repeat.kind, "rayFacts");
  assert.equal(repeat.submissions, applied.submissions, "the same applied camera does not redraw");
  assert.equal(repeat.brickUploads, applied.brickUploads);
  assert.equal((await snapshot(page, undefined, original.fingerprint)).fingerprint, original.fingerprint);

  const refused = await postLifecycleRequest(page, { kind: "resize", width: 65_536, height: 720, dpr: 1 });
  assert.equal(refused.ok, false);
  assert.equal(refused.name, "oversize-surface");
  assert.equal((await snapshot(page, undefined, original.fingerprint)).fingerprint, original.fingerprint);
  assert.equal(await page.locator(`${CELL} .mpr-select`).inputValue(), "ray");

  await page.setViewportSize({ width: 1_080, height: 805 });
  const resizedHandle = await page.waitForFunction(([id, width, height]) => window.rayReplies.find((reply) =>
    reply.id > id && reply.id < 100_000 && reply.kind === "rayFacts" && (reply.width !== width || reply.height !== height)),
  [applied.id, applied.width, applied.height]);
  const resized = await resizedHandle.jsonValue();
  assert.equal(resized.brickUploads, applied.brickUploads, "resize does not upload immutable bricks");
  assert.equal(resized.residencyId, applied.residencyId);
  const reshaped = await snapshot(page);
  console.log(JSON.stringify({ lifecycle: tier, repeat: repeat.submissions, resized: [resized.width, resized.height], brickUploads: resized.brickUploads }));

  if (tier !== "A") return resized;
  const opens = adapter.filter((line) => line.includes("lifecycle physical volume device")).length;
  assert.equal(opens, 1, "the settled ray is on the original physical device");
  await page.evaluate(() => new Promise((resolve, reject) => {
    const channel = new window.BroadcastChannel("ocelli-f255-synthetic-loss");
    const timeout = setTimeout(() => {
      channel.close();
      reject(new Error("the volume worker did not acknowledge the loss control"));
    }, 30_000);
    channel.onmessage = ({ data }) => {
      if (data !== "delivered") return;
      clearTimeout(timeout);
      channel.close();
      resolve();
    };
    channel.postMessage("retire device");
  }));
  await drag(page, 35, -16);
  const recoveredHandle = await page.waitForFunction((id) => window.rayReplies.find((reply) =>
    reply.id > id && reply.id < 100_000 && reply.kind === "rayFacts" && reply.azimuthDeg !== 0 && reply.residentBricks === reply.totalBricks), resized.id);
  const recovered = await recoveredHandle.jsonValue();
  assert.equal(recovered.residencyId, resized.residencyId);
  assert.equal(adapter.filter((line) => line.includes("lifecycle physical volume device")).length, opens + 1);
  assert.equal(recovered.brickUploads - resized.brickUploads, recovered.totalBricks,
    "a replacement GPU receives exactly the complete ray's brick set");
  await snapshot(page, reshaped.fingerprint);
  console.log(JSON.stringify({ lifecycle: "physical WebGPU rebuild with injected recoverable notification and destroyed original device", recovered }));
  return recovered;
}

export function lateResizeControl() {
  let pendingRefusals = 0;
  let observeCopy = false;
  const arm = new globalThis.BroadcastChannel("ocelli-f255-resize-control");
  arm.onmessage = ({ data }) => {
    if (data?.kind !== "refuse resize") return;
    pendingRefusals = data.count;
    observeCopy = true;
    arm.postMessage("armed");
  };
  const fail = () => {
    if (pendingRefusals > 0) {
      pendingRefusals -= 1;
      console.log("[gpucount] refused one valid resize surface acquisition or publication");
      throw new Error("synthetic surface acquisition or publication refusal");
    }
  };
  if (globalThis.navigator.gpu) {
    const get = globalThis.GPUCanvasContext.prototype.getCurrentTexture;
    globalThis.GPUCanvasContext.prototype.getCurrentTexture = function () {
      fail();
      return get.call(this);
    };
  } else {
    const owners = new WeakMap();
    let planned = [];
    globalThis.addEventListener("message", ({ data }) => {
      if (data?.kind === "stage" && data.canvas instanceof globalThis.OffscreenCanvas) {
        owners.set(data.canvas, data.viewport);
      }
    });
    const transaction = new globalThis.BroadcastChannel("ocelli-f256-publication-control");
    transaction.onmessage = ({ data }) => {
      if (!Array.isArray(data)) return;
      planned = data;
      transaction.postMessage("armed");
    };
    const draw = globalThis.OffscreenCanvasRenderingContext2D.prototype.drawImage;
    globalThis.OffscreenCanvasRenderingContext2D.prototype.drawImage = function (...args) {
      fail();
      const owner = owners.get(this.canvas);
      const tracing = planned.length > 0;
      if (tracing && owner === planned[0]) {
        planned.shift();
        console.log(`[gpucount] F-256 publication refused viewport ${owner}`);
        throw new Error("synthetic per-cell publication refusal");
      }
      const result = draw.apply(this, args);
      if (tracing) console.log(`[gpucount] F-256 publication copied viewport ${owner}`);
      if (observeCopy) {
        observeCopy = false;
        console.log("[gpucount] shared ray publication copied real pixels");
      }
      return result;
    };
  }
}

async function rayResizeRollback(page, adapter, tier, repeat = "single") {
  const failures = repeat === "single" ? 1 : 2;
  const latestRequest = await page.evaluate(() => window.lifecycleRay.id);
  const previous = await snapshot(page);
  await drag(page, 35, -16);
  const applied = await waitRay(page, latestRequest, true, "orbit");
  const held = await snapshot(page, previous.fingerprint);
  const bitmapExtent = () => page.locator(CANVAS).evaluate((canvas) => [canvas.width, canvas.height]);
  const originalExtent = await bitmapExtent();
  const refusalCount = () => adapter.filter((line) => line.includes("refused one valid resize surface acquisition")).length;
  const refusalsBefore = refusalCount();
  await page.evaluate((count) => new Promise((resolve, reject) => {
    const channel = new window.BroadcastChannel("ocelli-f255-resize-control");
    const timeout = setTimeout(() => {
      channel.close();
      reject(new Error("the volume worker did not acknowledge the surface control"));
    }, 10_000);
    channel.onmessage = ({ data }) => {
      if (data !== "armed") return;
      clearTimeout(timeout);
      channel.close();
      resolve();
    };
    channel.postMessage({ kind: "refuse resize", count });
  }), failures);
  const changed = { kind: "resize", width: applied.width + 30, height: applied.height + 40, dpr: 1 };
  const refused = await postLifecycleRequest(page, changed);
  assert.equal(refused.ok, false);
  assert.equal(refused.name, tier === "A" ? "ray-not-presented" : "graph-refused");
  assert.equal(refusalCount(), refusalsBefore + failures);
  // Let OffscreenCanvas commit the worker's last frame before comparing.
  // This direct control posts no additional camera or resize in the gap.
  await page.evaluate(() => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve))));
  assert.deepEqual(await bitmapExtent(), originalExtent, "a late resize refusal restores the held bitmap extent");
  if (failures === 1) await snapshot(page, undefined, held.fingerprint);
  const copyCount = () => adapter.filter((line) => line.includes("publication copied real pixels")).length;
  if (repeat === "resize") {
    const before = copyCount();
    const sameExtent = await postLifecycleRequest(page,
      { kind: "resize", width: originalExtent[0], height: originalExtent[1], dpr: 1 });
    assert.equal(sameExtent.ok, true);
    assert.equal(copyCount(), before + 1, "equal size still requires publication after both attempted copies refused");
    await snapshot(page, undefined, held.fingerprint);
  }
  const copiesBefore = copyCount();
  const heldCamera = await postLifecycleRequest(page, {
    kind: "ray", azimuthDeg: applied.azimuthDeg, elevationDeg: applied.elevationDeg,
    panXmm: applied.panXmm, panYmm: applied.panYmm, zoom: applied.zoom,
  });
  assert.equal(heldCamera.kind, "rayFacts");
  assert.deepEqual([heldCamera.width, heldCamera.height], originalExtent,
    "a camera request after resize refusal still fits the held extent");
  assert.equal(heldCamera.brickUploads, applied.brickUploads);
  if (failures > 1) {
    const extraCopy = repeat === "camera" ? 1 : 0;
    assert.equal(copyCount(), copiesBefore + extraCopy,
      "an identical camera must republish when dirty and stay clean after a successful resize retry");
    await snapshot(page, undefined, held.fingerprint);
  }
  const retry = await postLifecycleRequest(page, changed);
  assert.equal(retry.ok, true, "the same admitted extent remains eligible on retry");
  const latest = await postLifecycleRequest(page, {
    kind: "ray", azimuthDeg: applied.azimuthDeg, elevationDeg: applied.elevationDeg,
    panXmm: applied.panXmm, panYmm: applied.panYmm, zoom: applied.zoom,
  });
  assert.equal(latest.width, changed.width);
  assert.equal(latest.height, changed.height);
  assert.equal(latest.azimuthDeg, applied.azimuthDeg);
  assert.equal(latest.elevationDeg, applied.elevationDeg);
  assert.equal(latest.residencyId, applied.residencyId);
  assert.equal(latest.brickUploads, applied.brickUploads);
  await snapshot(page);
  // Direct lifecycle requests resize the worker without updating the page's
  // layout. Restore that extent before later controls use the same page.
  const restored = await postLifecycleRequest(page,
    { kind: "resize", width: originalExtent[0], height: originalExtent[1], dpr: 1 });
  assert.equal(restored.ok, true, "the original page extent can be restored after the resize probe");
  await page.evaluate(() => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve))));
  assert.deepEqual(await bitmapExtent(), originalExtent);
  console.log(JSON.stringify({ lateResize: "restored bitmap and admitted retry", failures, repeat, originalExtent, target: [latest.width, latest.height] }));
}

async function postLifecycleRequest(page, fields) {
  const id = await page.evaluate((fields) => {
    const id = window.lifecycleId++;
    const latest = fields.viewport === undefined ? window.lifecycleRay : window.rayInputs[fields.viewport];
    if (!latest) throw new Error("the requested viewport has no observed ray input");
    window.lifecycleWorker.postMessage({ generation: latest.generation, viewport: latest.viewport, id,
      ...(["ray", "window", "rayAppearance", "ray-cost"].includes(fields.kind) ? { series: latest.series } : {}), ...fields });
    window.lifecycleWorker.postMessage({ kind: "status", id: window.lifecycleId++ });
    return id;
  }, fields);
  const reply = await page.waitForFunction((id) => window.lifecycleReplies[id], id);
  return reply.jsonValue();
}

function padded(value, pad = " ") {
  return Buffer.from(value.length % 2 ? value + pad : value, "ascii");
}

function u16(value) {
  const bytes = Buffer.alloc(2);
  bytes.writeUInt16LE(value);
  return bytes;
}

export function signedSlice(series, index, width, height, value = null, temporal = null, rescale = [1, 0]) {
  const enhanced = temporal?.frames;
  const sopClass = enhanced ? "1.2.840.10008.5.1.4.1.1.4.1" : temporal ? "1.2.840.10008.5.1.4.1.1.4" : CT;
  const uid = `2.25.2550${series}.${index + 1}`;
  const ui = (group, el, value) => shortEl(group, el, "UI", padded(value, "\0"));
  const ds = (group, el, value) => shortEl(group, el, "DS", padded(value));
  const is = (group, el, value) => shortEl(group, el, "IS", padded(String(value)));
  const cs = (group, el, value) => shortEl(group, el, "CS", padded(value));
  const us = (el, value) => shortEl(0x0028, el, "US", u16(value));
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    ui(0x0002, 0x0002, sopClass), ui(0x0002, 0x0003, uid),
    ui(0x0002, 0x0010, "1.2.840.10008.1.2.1"), ui(0x0002, 0x0012, "2.25.255"),
  ]);
  const length = Buffer.alloc(4);
  length.writeUInt32LE(meta.length);
  const pixels = Buffer.alloc(width * height * 2 * (enhanced?.length ?? 1));
  for (const [frame, descriptor] of (enhanced ?? [index]).entries()) {
    for (let y = 0; y < height; y += 1) {
      for (let x = 0; x < width; x += 1) {
        const bright = index >= 2 && x > index * 2 && x < 38 && y > 5 && y + index < height - 3;
        const medium = x > 45 && y < 17;
        const stored = value ? value(x, y, descriptor) : bright ? 210 : medium ? 45 : -110;
        pixels.writeInt16LE(stored, 2 * ((frame * height + y) * width + x));
      }
    }
  }
  const item = (body) => {
    const header = Buffer.alloc(8);
    header.writeUInt16LE(0xfffe);
    header.writeUInt16LE(0xe000, 2);
    header.writeUInt32LE(body.length, 4);
    return Buffer.concat([header, body]);
  };
  const temporalGroups = enhanced?.map(({ position, slice }) => {
    const ul = Buffer.alloc(4);
    ul.writeUInt32LE(position);
    return item(Buffer.concat([
      longEl(0x0020, 0x9111, "SQ", item(shortEl(0x0020, 0x9128, "UL", ul))),
      longEl(0x0020, 0x9113, "SQ", item(ds(0x0020, 0x0032, `0\\0\\${3 * slice}`))),
    ]));
  });
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(0x0002, 0x0000, "UL", length), meta,
    ui(0x0008, 0x0016, sopClass), ui(0x0008, 0x0018, uid), cs(0x0008, 0x0060, temporal ? "MR" : "CT"),
    ui(0x0020, 0x000d, "2.25.25500"), ui(0x0020, 0x000e, `2.25.2550${series}`),
    is(0x0020, 0x0011, series), is(0x0020, 0x0013, index + 1),
    ui(0x0020, 0x0052, "2.25.255000"),
    ds(0x0020, 0x0032, `0\\0\\${temporal && !enhanced ? 3 * temporal.slice : 2 * index}`),
    ds(0x0020, 0x0037, "1\\0\\0\\0\\1\\0"),
    ...(temporal && !enhanced ? [is(0x0020, 0x0100, temporal.position)] : []),
    ...(temporal ? [is(0x0020, 0x0105, temporal.count)] : []),
    us(0x0002, 1), cs(0x0028, 0x0004, "MONOCHROME2"),
    ...(enhanced ? [is(0x0028, 0x0008, enhanced.length)] : []), us(0x0010, height), us(0x0011, width),
    ds(0x0028, 0x0030, "0.8\\1.2"), us(0x0100, 16), us(0x0101, 16), us(0x0102, 15), us(0x0103, 1),
    ds(0x0028, 0x1050, "80"), ds(0x0028, 0x1051, "320"), cs(0x0028, 0x1056, "LINEAR_EXACT"),
    ds(0x0028, 0x1052, String(rescale[1])), ds(0x0028, 0x1053, String(rescale[0])),
    ...(temporalGroups ? [longEl(0x5200, 0x9230, "SQ", Buffer.concat(temporalGroups))] : []),
    longEl(0x7fe0, 0x0010, "OW", pixels),
  ]);
}

// F-122, AC3. An eight-bit series whose six z bricks give the Depth control
// a cold brick-width ahead of the visible band. The in-plane grid is four by
// four on tier A and one by one on tier B, so both fit their admitted cells.
function byteSlice(series, index, width, height) {
  const uid = `2.25.2551${series}.${index + 1}`;
  const ui = (group, el, value) => shortEl(group, el, "UI", padded(value, "\0"));
  const ds = (group, el, value) => shortEl(group, el, "DS", padded(value));
  const is = (group, el, value) => shortEl(group, el, "IS", padded(String(value)));
  const cs = (group, el, value) => shortEl(group, el, "CS", padded(value));
  const us = (el, value) => shortEl(0x0028, el, "US", u16(value));
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    ui(0x0002, 0x0002, CT), ui(0x0002, 0x0003, uid),
    ui(0x0002, 0x0010, "1.2.840.10008.1.2.1"), ui(0x0002, 0x0012, "2.25.256"),
  ]);
  const length = Buffer.alloc(4);
  length.writeUInt32LE(meta.length);
  const pixels = Buffer.alloc(width * height);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      pixels[y * width + x] = (x * 7 + y * 3 + index * 5) & 0xff;
    }
  }
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(0x0002, 0x0000, "UL", length), meta,
    ui(0x0008, 0x0016, CT), ui(0x0008, 0x0018, uid), cs(0x0008, 0x0060, "CT"),
    ui(0x0020, 0x000d, "2.25.25600"), ui(0x0020, 0x000e, `2.25.2551${series}`),
    is(0x0020, 0x0011, series), is(0x0020, 0x0013, index + 1),
    ui(0x0020, 0x0052, "2.25.256000"),
    ds(0x0020, 0x0032, `0\\0\\${index}`), ds(0x0020, 0x0037, "1\\0\\0\\0\\1\\0"),
    us(0x0002, 1), cs(0x0028, 0x0004, "MONOCHROME2"), us(0x0010, height), us(0x0011, width),
    ds(0x0028, 0x0030, "1\\1"), us(0x0100, 8), us(0x0101, 8), us(0x0102, 7), us(0x0103, 0),
    ds(0x0028, 0x1050, "128"), ds(0x0028, 0x1051, "256"), cs(0x0028, 0x1056, "LINEAR_EXACT"),
    ds(0x0028, 0x1052, "0"), ds(0x0028, 0x1053, "1"), longEl(0x7fe0, 0x0010, "OB", pixels),
  ]);
}

function writeFixture(folder) {
  for (let index = 0; index < 8; index += 1) {
    writeFileSync(join(folder, `1-${index}.dcm`), signedSlice(1, index, 65, 40));
  }
}

function recordWorkerMessages() {
  const NativeWorker = window.Worker;
  let volumeWorkerCount = 0;
  window.rayReplies = [];
  window.appearanceReplies = [];
  window.appearanceRequests = {};
  window.lifecycleId = 100000;
  window.lifecycleReplies = {};
  window.raySent = {};
  window.rayInputs = {};
  window.rayInputHistory = [];
  window.volumeTrace = [];
  window.Worker = class extends NativeWorker {
    constructor(url, options) {
      super(url, options);
      this.isVolume = String(url).includes("volume-worker.js");
      if (this.isVolume) {
        this.volumeWorkerNumber = ++volumeWorkerCount;
        window.lifecycleWorker = this;
        this.addEventListener("message", (event) => {
          const { data } = event;
          if (data.id === window.heldReplacementStageId) {
            window.heldReplacementStageId = null;
            window.heldReplacementStage = { worker: this, receive: this.onmessage, data };
            event.stopImmediatePropagation();
            return;
          }
          if (window.holdRayReply === true && data.kind === "rayFacts" && data.id < 100000) {
            window.holdRayReply = false;
            window.heldRayReply = { worker: this, receive: this.onmessage, data };
            event.stopImmediatePropagation();
            return;
          }
          if (window.holdRayCostReply === true && data.kind === "rayCost") {
            window.holdRayCostReply = false;
            window.heldRayCostReply = { worker: this, receive: this.onmessage, data };
            event.stopImmediatePropagation();
            return;
          }
          if (window.holdAppearanceReply === true && data.kind === "rayAppearanceFacts" && data.id < 100000) {
            window.holdAppearanceReply = false;
            window.heldAppearanceReply = { worker: this, receive: this.onmessage, data };
            event.stopImmediatePropagation();
            return;
          }
          if (data.kind !== "bytes" && data.kind !== "status" && window.volumeTrace.length < 500) {
            window.volumeTrace.push(["in", data.kind, data.id, data.ok, data.name]);
          }
          if (data.id >= 100000) window.lifecycleReplies[data.id] = data;
          if (data.kind === "facts") window.planeReady = true;
          if (Object.hasOwn(window.appearanceRequests, data.id)) {
            const request = window.appearanceRequests[data.id];
            const elapsedMs = performance.now() - request.started;
            delete window.appearanceRequests[data.id];
            window.appearanceReplies.push({ ...data, workerNumber: this.volumeWorkerNumber, elapsedMs,
              series: request.series, operation: request.operation });
            if (window.appearanceReplies.length > 32) window.appearanceReplies.shift();
          }
          if (!Object.hasOwn(window.raySent, data.id)) return;
          window.rayReplies.push({ ...data, workerNumber: this.volumeWorkerNumber, elapsedMs: performance.now() - window.raySent[data.id] });
        });
      }
    }

    postMessage(message, transfer) {
      if (this.isVolume) {
        if (message.kind !== "bytes" && window.volumeTrace.length < 500) {
          window.volumeTrace.push(["out", message.kind, message.id]);
        }
        if (message.kind === "ray") {
          // F-122, AC3. The focused negative control turns the lookahead off
          // on every ray request from this page.
          if (window.__ocelliRayPrefetchOff === true) message.prefetch = false;
          window.rayInputHistory.push({ id: message.id, depth: message.depth, prefetch: message.prefetch, zoom: message.zoom });
          if (message.id < 100000) {
            window.lifecycleRay = message;
            window.rayInputs[message.viewport] = message;
          }
          window.raySent[message.id] = performance.now();
        }
        if (message.kind === "rayAppearance") window.appearanceRequests[message.id] = {
          started: performance.now(), series: message.series, operation: message.change.kind,
        };
        if (window.holdReplacementStage === true && message.kind === "stage" && !message.canvas) {
          window.holdReplacementStage = false;
          window.heldReplacementStageId = message.id;
        }
      }
      return super.postMessage(message, transfer);
    }
  };
}

function observedTier(adapter) {
  if (adapter.some((line) => line.includes("device ok"))) return "A";
  if (adapter.some((line) => line.includes("WebGL2") && !/swiftshader|llvmpipe|software/i.test(line))) return "B";
  return "C";
}

// Receipt mode asks the actual worker after the accepted publication. Its
// cached tier shares the same cell and residency as the painted ray.
function installRayProviderProbe() {
  globalThis.__f262RayProvider = async ({ viewport, generation, series, residency }) => {
    const cell = cells.get(viewport);
    if (!cell || cell.generation !== generation || cell.captureResidency !== residency ||
      residencyHandleOf(series) !== residency) return null;
    const tier = await requireExport("resolvedTier")();
    if (cells.get(viewport) !== cell || cell.generation !== generation || cell.captureResidency !== residency) return null;
    return { viewport, generation, series, residency, tier };
  };
}

async function setup(browser, url, folder, forceWebGl = false, lifecycle = false, named = null,
  viewport = { width: 920, height: 700 }) {
  const page = await browser.newPage({ viewport });
  // The equipped device's first volume pipeline can take two minutes to
  // compile before the browser cache holds it. The measured latency rows
  // keep their own thresholds; this only bounds how long a reply may take.
  page.setDefaultTimeout(EQUIPPED ? 180_000 : 30_000);
  await page.addInitScript(recordWorkerMessages);
  const adapter = [];
  const errors = [];
  page.on("console", (message) => {
    if (message.text().startsWith("[gpucount] ")) adapter.push(message.text());
    else if (message.type() === "error") errors.push(message.text());
  });
  page.on("pageerror", (error) => errors.push(error.message));
  await page.route("**/volume-worker.js", async (route) => {
    const response = await route.fetch();
    const source = await response.text();
    named?.verifyWorker(source);
    const provider = named ? `
;(${installRayProviderProbe.toString()})();
` : "";
    await route.fulfill({
      response,
      body: GPU_COUNT_WRAP + WEBGL_COUNT_WRAP + WEBGPU_LIMIT_WRAP
        + (forceWebGl ? FORCE_WEBGL_WRAP : lifecycle ? LIFECYCLE_WRAP : "")
        + (lifecycle ? `(${lateResizeControl.toString()})();` : "") + source + provider,
    });
  });
  await page.goto(url);
  await page.locator("#folder").setInputFiles(folder);
  await page.locator("#series-list button", { hasText: "#1" }).first().click();
  await page.locator(`${CELL} .mpr-select`).waitFor({ state: "attached" });
  return { page, adapter, errors };
}

async function mode(page, value) {
  await choosePicker(page, page.locator(`${CELL} .mpr-select`), value);
}

async function waitRay(page, after, ready = true, change = null) {
  const handle = await page.waitForFunction(([id, complete, change]) => window.rayReplies.find((reply) => {
    if (reply.id <= id || reply.kind !== "rayFacts" || (complete && reply.residentBricks !== reply.totalBricks)) return false;
    if (change === "orbit") return reply.azimuthDeg !== 0 && reply.elevationDeg !== 0;
    if (change === "pan") return reply.panXmm !== 0 && reply.panYmm !== 0;
    if (change === "zoom") return reply.zoom > 1;
    if (change === "fit") return reply.zoom === 1 && reply.azimuthDeg === 0 && reply.elevationDeg === 0 && reply.panXmm === 0 && reply.panYmm === 0;
    if (typeof change === "number") return reply.azimuthDeg !== change;
    return true;
  }), [after, ready, change]);
  return handle.jsonValue();
}

async function snapshot(page, different, same, selector = CANVAS, camera = null) {
  const result = await page.waitForFunction(({ selector, different, same, camera }) => {
    const shown = document.querySelector(selector);
    if (!shown || !shown.width || !shown.height) return null;
    const copy = document.createElement("canvas");
    copy.width = 72;
    copy.height = 72;
    const pixels = copy.getContext("2d", { willReadFrequently: true });
    pixels.drawImage(shown, 0, 0, 72, 72);
    const bitmap = pixels.getImageData(0, 0, 72, 72).data;
    let fingerprint = 5381;
    let brightest = 0;
    let redPixels = 0;
    for (let at = 0; at < bitmap.length; at += 4) {
      if (camera?.appearanceId !== undefined && bitmap[at] > 64 && bitmap[at + 1] === 0 && bitmap[at + 2] === 0) redPixels += 1;
      fingerprint = ((fingerprint * 33) ^ bitmap[at]) >>> 0;
      brightest = Math.max(brightest, bitmap[at]);
    }
    if (!brightest || fingerprint === different || (same !== undefined && fingerprint !== same)) return null;
    if (!camera) return { fingerprint, brightest };
    const view = viewports[0];
    const appearance = camera.appearanceId !== undefined;
    const published = view.mprShownSnap?.mode === "ray" && (appearance ? view.mprRayAppearance : view.mprShownSnap.ray);
    const replies = appearance ? window.appearanceReplies : window.rayReplies;
    const raw = published && replies.find(reply => reply.id === published.id);
    if (!raw || raw.ok !== true || view.mprPlaneDirty || view.mprResizeDirty ||
      !shown.getClientRects().length || !shown.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return null;
    if (appearance && (raw.id !== camera.appearanceId || view.mprRayAppearanceFlight)) return null;
    if (!appearance && (window.rayInputs[0]?.id !== raw.id || window.rayInputs[0].kind !== "ray" ||
      raw.id < camera.minimumId || view.mprRayFacts?.id !== raw.id)) return null;
    const series = appearance ? raw.series : window.rayInputs[0].series;
    let calibrated;
    if (camera.centrePixel) {
      // Read the actual centre backing pixel directly, with no 72px scaling.
      const centre = document.createElement("canvas");
      centre.width = 1;
      centre.height = 1;
      const context = centre.getContext("2d", { willReadFrequently: true });
      const point = [Math.floor(shown.width / 2), Math.floor(shown.height / 2)];
      context.drawImage(shown, ...point, 1, 1, 0, 0, 1, 1);
      const applied = view.mprShownSnap.ray;
      calibrated = { point, rgba: Array.from(context.getImageData(0, 0, 1, 1).data),
        cameraState: [applied.azimuthDeg, applied.elevationDeg, applied.panXmm, applied.panYmm, applied.zoom] };
    }
    return { fingerprint, brightest, ...(appearance && { redPixels }), extent: [shown.width, shown.height],
      viewport: raw.viewport, generation: view.mprGeneration, series, residency: view.mprResidency,
      local: !view.mprRemote && !view.remoteDisplayed && currentImage(view)?.info?.seriesUid === "2.25.25501",
      gpu: view.mprGpu, raw, ...(calibrated && { calibrated }) };
  }, { selector, different, same, camera });
  return result.jsonValue();
}

async function drag(page, dx, dy, button = "left") {
  const box = await page.locator(CANVAS).boundingBox();
  assert.ok(box, "the actual volume canvas is visible");
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down({ button });
  await page.mouse.move(box.x + box.width / 2 + dx, box.y + box.height / 2 + dy);
  await page.mouse.up({ button });
}

async function addressedRayProvider(page, frame) {
  const workers = page.workers().filter(worker => new URL(worker.url()).pathname === "/volume-worker.js");
  const { viewport, generation, series, residency } = frame;
  const provider = workers.length === 1 ? await workers[0].evaluate(address =>
    globalThis.__f262RayProvider?.(address) ?? null, { viewport, generation, series, residency }).catch(() => null) : null;
  return { provider, workers: workers.length };
}

async function orbitPanZoom(page, adapter, expected, named = null) {
  await page.evaluate((selector) => {
    const progress = document.querySelector(selector);
    window.partialBricks = null;
    const observer = new MutationObserver(() => {
      if (!progress.hidden && progress.textContent) {
        window.partialBricks = progress.textContent;
        observer.disconnect();
      }
    });
    observer.observe(progress, { attributes: true, attributeFilter: ["hidden"], childList: true });
  }, `${CELL} .mpr-ray-progress`);
  await named?.reach(page, "entry");
  await mode(page, "ray");
  const partial = await waitRay(page, 0, false);
  let applied = await waitRay(page, partial.id);
  assert.equal(partial.residentBricks, 1);
  assert.equal(applied.totalBricks, 2);
  assert.equal(await page.evaluate(() => window.partialBricks), "Volume bricks 1 of 2");
  await page.locator(`${CELL} .mpr-ray-progress`).waitFor({ state: "hidden" });
  assert.equal(applied.brickUploads, partial.brickUploads + 1);
  assert.deepEqual([applied.azimuthDeg, applied.elevationDeg, applied.panXmm, applied.panYmm, applied.zoom], [0, 0, 0, 0, 1]);
  const captured = (minimumId, different, same) =>
    snapshot(page, different, same, CANVAS, named ? { minimumId } : null);
  const fitted = await captured(applied.id);
  await named?.reach(page, "camera");
  assert.ok(fitted.brightest > 0, "the visible worker canvas contains image pixels");
  if (expected === "A") assert.ok(adapter.some((line) => line.includes("device ok")), JSON.stringify(adapter));
  if (expected === "B") {
    assert.ok(!adapter.some((line) => line.includes("device ok")), JSON.stringify(adapter));
    assert.ok(adapter.some((line) => line.includes("WebGL2") && !/swiftshader|llvmpipe|software/i.test(line)), JSON.stringify(adapter));
  }
  await drag(page, 57, 25);
  applied = await waitRay(page, applied.id, true, "orbit");
  assert.ok(applied.azimuthDeg !== 0 && applied.elevationDeg !== 0);
  const orbited = await captured(applied.id, fitted.fingerprint);
  assert.notEqual(orbited.fingerprint, fitted.fingerprint, "orbit visibly changes the rendered volume");
  await drag(page, 29, -18, "right");
  applied = await waitRay(page, applied.id, true, "pan");
  assert.ok(applied.panXmm !== 0 && applied.panYmm !== 0);
  const panned = await captured(applied.id, orbited.fingerprint);
  assert.notEqual(panned.fingerprint, orbited.fingerprint, "pan visibly moves image pixels");
  await page.mouse.wheel(0, -180);
  applied = await waitRay(page, applied.id, true, "zoom");
  assert.ok(applied.zoom > 1);
  const zoomed = await captured(applied.id, panned.fingerprint);
  assert.notEqual(zoomed.fingerprint, panned.fingerprint, "zoom visibly changes the image");
  // F-122. The reset may upload a coarse-level cell the gestures did not
  // make resident. It never drops a resident cell, so the count cannot fall.
  const zoomedUploads = applied.brickUploads;
  await page.getByRole("button", { name: "Reset view" }).click();
  applied = await waitRay(page, applied.id, true, "fit");
  assert.deepEqual([applied.azimuthDeg, applied.elevationDeg, applied.panXmm, applied.panYmm, applied.zoom], [0, 0, 0, 0, 1]);
  assert.ok(applied.brickUploads >= zoomedUploads, "reset dropped a resident cell");
  const reset = await captured(applied.id, undefined, fitted.fingerprint);
  assert.equal(reset.fingerprint, fitted.fingerprint);
  if (named) {
    named.settle({ fitted, orbited, panned, zoomed, reset,
      ...await addressedRayProvider(page, reset), adapter: [...adapter] });
  }
  return applied;
}

async function refusal(page, name) {
  await page.waitForFunction((expected) => window.rayReplies.some((reply) => reply.ok === false && reply.name === expected), name);
  assert.equal(await page.locator(`${CELL} .mpr-select`).inputValue(), "stack");
  assert.equal(await page.locator(CANVAS).isVisible(), false);
}

async function appearanceAction(page, action, refusalName) {
  const before = await page.evaluate(() => window.appearanceReplies.findLast((reply) => reply.id < 100000)?.id ?? 0);
  await action();
  const handle = await page.waitForFunction((id) => window.appearanceReplies.find((reply) => reply.id > id && reply.id < 100000), before);
  const reply = await handle.jsonValue();
  if (refusalName) assert.match(reply.name ?? "", refusalName);
  else assert.equal(reply.kind, "rayAppearanceFacts", JSON.stringify(reply));
  return reply;
}

function appearanceSnapshot(page, named, reply, different, same) {
  return snapshot(page, different, same, CANVAS, named ? { appearanceId: reply.id } : null);
}

async function appearanceTransfer(page, applied, named = null, adapter = []) {
  const controls = page.locator(APPEARANCE);
  await controls.locator("summary").click();
  const before = await snapshot(page);
  const opacity = controls.locator("[data-ray-opacity]");
  await named?.reach(page, "transfer");
  const ramp = await appearanceAction(page, () => choosePicker(page, opacity, "ramp"));
  assert.equal(ramp.opacity, "ramp");
  assert.equal(ramp.colour, "grayscale");
  assert.equal(ramp.brickUploads, applied.brickUploads);
  const rampPaint = await appearanceSnapshot(page, named, ramp, before.fingerprint);
  const flat = await appearanceAction(page, () => choosePicker(page, opacity, "flat"));
  assert.equal(flat.submissions, ramp.submissions + 1);
  const flatPaint = await appearanceSnapshot(page, named, flat, undefined, before.fingerprint);

  // The near-entry background stores -110, so moving the window centre
  // to -110 makes its display index 128 where Stops has pure red.
  const window = await postLifecycleRequest(page, { kind: "window", centre: -110, width: 320, invert: 0, function: 1 });
  assert.equal(window.ok, true);
  await named?.reach(page, "colour");
  const stops = await appearanceAction(page, () => choosePicker(page, controls.locator("[data-ray-colour]"), "stops"));
  assert.equal(stops.colour, "stops");
  assert.equal(stops.opacity, "flat");
  assert.equal(stops.brickUploads, applied.brickUploads);
  const red = await page.waitForFunction((selector) => {
    const visible = document.querySelector(selector);
    if (!visible?.width || !visible.height) return false;
    const target = document.createElement("canvas");
    target.width = 72;
    target.height = 72;
    const ctx = target.getContext("2d", { willReadFrequently: true });
    ctx.drawImage(visible, 0, 0, 72, 72);
    const pixels = ctx.getImageData(0, 0, 72, 72).data;
    for (let at = 0; at < pixels.length; at += 4) {
      if (pixels[at] > 64 && pixels[at + 1] === 0 && pixels[at + 2] === 0) return true;
    }
    return false;
  }, CANVAS);
  assert.equal(await red.jsonValue(), true);
  const stopsPaint = named && await appearanceSnapshot(page, named, stops);
  const defaults = await appearanceAction(page, () => controls.getByRole("button", { name: "Reset appearance" }).click());
  assert.equal(defaults.colour, "grayscale");
  assert.equal(defaults.opacity, "flat");
  const restored = await postLifecycleRequest(page, { kind: "window", centre: 80, width: 320, invert: 0, function: 1 });
  assert.equal(restored.ok, true);
  const resetPaint = await appearanceSnapshot(page, named, defaults, undefined, before.fingerprint);
  if (named) named.settleAppearance("transfer", { baseline: before, ramp: rampPaint, flat: flatPaint,
    stops: stopsPaint, reset: resetPaint, ...await addressedRayProvider(page, resetPaint), adapter: [...adapter] });
  console.log("F-256 physical Ramp/Flat and post-VOI Stops passed");
}

async function appearanceShade(page, applied, named = null, adapter = []) {
  const controls = page.locator(APPEARANCE);
  const baseline = await snapshot(page);
  const ambient = controls.locator("[data-ray-ambient]");
  await named?.reach(page, "ambient");
  const shaded = await appearanceAction(page, async () => {
    await ambient.fill("0.5");
    await ambient.press("Tab");
  });
  assert.equal(shaded.ambient, 0.5);
  assert.equal(shaded.diffuse, 0);
  assert.equal(shaded.brickUploads, applied.brickUploads);
  const dark = await appearanceSnapshot(page, named, shaded, baseline.fingerprint);
  assert.ok(dark.brightest < baseline.brightest);
  const repeat = await postLifecycleRequest(page, { kind: "rayAppearance", residencyId: applied.residencyId,
    change: { kind: "shade", ambient: 0.5, diffuse: 0 } });
  assert.equal(repeat.kind, "rayAppearanceFacts");
  assert.equal(repeat.submissions, shaded.submissions);
  assert.equal(repeat.brickUploads, shaded.brickUploads);
  const reset = await appearanceAction(page, () => controls.getByRole("button", { name: "Reset appearance" }).click());
  const restored = await appearanceSnapshot(page, named, reset, undefined, baseline.fingerprint);
  if (named) named.settleAppearance("ambient", { baseline, dark, restored, repeat,
    ...await addressedRayProvider(page, restored), adapter: [...adapter] });
  console.log("F-256 physical shading and idle repeat passed");
}

async function appearanceDiffuse(page, named, adapter) {
  const controls = page.locator(APPEARANCE);
  const capture = reply => snapshot(page, undefined, undefined, CANVAS,
    { appearanceId: reply.id, centrePixel: true });
  const setNumber = (input, value) => appearanceAction(page, async () => {
    await input.fill(value);
    await input.press("Tab");
  });
  const baseline = await snapshot(page);
  await appearanceAction(page, () => controls.getByRole("button", { name: "Add clip plane" }).click());
  // The fitted ray looks along +Z at x=32, y=19 or 20. A +Z clip at
  // 13 mm keeps only slice 7 at 14 mm. It and the previous slice store
  // 210 along this ray and in its x/y neighbours. Its out-of-volume next
  // neighbour supplies zero. The central difference is (0, 0, -52.5)
  // and the camera headlight faces -Z, so their unit dot product is one.
  const clip = controls.getByRole("spinbutton", { name: "Clip 1 Point (mm) Z" });
  const calibrated = await capture(await setNumber(clip, "13"));
  const ambient = controls.locator("[data-ray-ambient]");
  const diffuse = controls.locator("[data-ray-diffuse]");
  await named.reach(page, "gradientAmbient");
  const dark = await capture(await setNumber(ambient, "0.5"));
  await named.reach(page, "diffuse");
  const quarter = await capture(await setNumber(diffuse, "0.25"));
  const lit = await capture(await setNumber(diffuse, "0.5"));
  const off = await capture(await setNumber(diffuse, "0"));
  const restored = await capture(await appearanceAction(page, () => controls.getByRole("button", { name: "Reset appearance" }).click()));
  named.settleAppearance("diffuse", { baseline, calibrated, dark, quarter, lit, off, restored,
    ...await addressedRayProvider(page, restored), adapter: [...adapter] });
}

async function appearanceLatency(browser, url, folder, forceWebGl, tier) {
  const acquisitions = [];
  for (let repetition = 0; repetition < 5; repetition += 1) {
    const { page, adapter, errors } = await setup(browser, url, folder, forceWebGl, true);
    try {
      await mode(page, "ray");
      const applied = await waitRay(page, 0);
      const identity = ({ viewport, generation, residencyId, workerNumber }) =>
        [viewport, generation, residencyId, workerNumber];
      assert.equal(applied.residentBricks, applied.totalBricks);
      assert.equal(applied.totalBricks, 2);
      if (tier === "A") assert.ok(adapter.some((line) => line.includes("device ok")), JSON.stringify(adapter));
      if (tier === "B") {
        assert.ok(!adapter.some((line) => line.includes("device ok")), JSON.stringify(adapter));
        assert.ok(adapter.some((line) => line.includes("WebGL2") && !/swiftshader|llvmpipe|software/i.test(line)), JSON.stringify(adapter));
      }
      const baseline = await snapshot(page);
      const controls = page.locator(APPEARANCE);
      await controls.locator("summary").click();
      const opacity = controls.locator("[data-ray-opacity]");
      let previous = await appearanceAction(page, () => choosePicker(page, opacity, "ramp"));
      assert.deepEqual(identity(previous), identity(applied));
      const ramp = await snapshot(page, baseline.fingerprint);
      const samples = [];
      for (let step = 0; step < 20; step += 1) {
        const preset = step % 2 === 0 ? "flat" : "ramp";
        const next = await appearanceAction(page, () => choosePicker(page, opacity, preset));
        assert.deepEqual(identity(next), identity(applied));
        assert.equal(next.opacity, preset);
        assert.equal(next.colour, "grayscale");
        assert.equal(next.submissions, previous.submissions + 1);
        assert.equal(next.brickUploads, applied.brickUploads);
        assert.ok(Number.isFinite(next.elapsedMs) && next.elapsedMs >= 0);
        samples.push({ id: next.id, preset, submissions: next.submissions, elapsedMs: next.elapsedMs });
        previous = next;
      }
      await snapshot(page, undefined, ramp.fingerprint);
      assert.deepEqual(errors, []);
      acquisitions.push({ identity: identity(applied), brickUploads: applied.brickUploads, samples });
    } finally {
      await page.close();
    }
  }
  const times = acquisitions.flatMap(({ samples }) => samples.map(({ elapsedMs }) => elapsedMs));
  console.log(JSON.stringify({ subject: "ray appearance", tier, medianMs: median(times), acquisitions }));
}

async function appearanceClipRefusal(page, applied, named = null, adapter = []) {
  const controls = page.locator(APPEARANCE);
  const baseline = await snapshot(page);
  await named?.reach(page, "clip");
  const clipped = await appearanceAction(page, () => controls.getByRole("button", { name: "Add clip plane" }).click());
  assert.equal(clipped.brickUploads, applied.brickUploads);
  assert.deepEqual(clipped.centre, [32 * 1.2, 19.5 * 0.8, 7]);
  assert.deepEqual(clipped.planes, [{ originMm: clipped.centre, normal: [0, 0, 1] }]);
  const kept = await appearanceSnapshot(page, named, clipped, baseline.fingerprint);
  const flipped = await appearanceAction(page, () => controls.getByRole("button", { name: "Flip kept side" }).click());
  assert.deepEqual(flipped.planes[0].normal, [0, 0, -1]);
  assert.equal(flipped.submissions, clipped.submissions + 1);
  const other = await appearanceSnapshot(page, named, flipped, kept.fingerprint);
  const normal = controls.getByRole("spinbutton", { name: "Clip 1 Normal Z" });
  const refusalReply = await appearanceAction(page, async () => {
    await normal.fill("0");
    await normal.press("Tab");
  }, /^ray-clip-zero-normal$/);
  const held = await appearanceSnapshot(page, named, flipped, undefined, other.fingerprint);
  assert.equal(await normal.inputValue(), "-1");
  const bad = await postLifecycleRequest(page, { kind: "rayAppearance", residencyId: applied.residencyId,
    change: { kind: "clip", planes: [...flipped.planes, ...Array(6).fill(flipped.planes[0])] } });
  assert.equal(bad.name, "ray-clip-count");
  const nonfinite = await postLifecycleRequest(page, { kind: "rayAppearance", residencyId: applied.residencyId,
    change: { kind: "clip", planes: [{ ...flipped.planes[0], originMm: [NaN, 0, 0] }] } });
  assert.equal(nonfinite.name, "ray-clip-not-finite");
  await snapshot(page, undefined, other.fingerprint);
  const removed = await appearanceAction(page, () => controls.getByRole("button", { name: "Remove clip" }).click());
  assert.deepEqual(removed.planes, []);
  assert.equal(removed.brickUploads, applied.brickUploads);
  const restored = await appearanceSnapshot(page, named, removed, undefined, baseline.fingerprint);
  if (named) named.settleAppearance("clip", { baseline, kept, other, held, restored, refusal: refusalReply.name,
    ...await addressedRayProvider(page, restored), adapter: [...adapter] });
  console.log("F-256 physical patient clips, refusals and removal passed");
  return removed;
}

async function appearanceLifecycle(page, adapter, tier, applied) {
  const controls = page.locator(APPEARANCE);
  const baseline = await snapshot(page);
  const count = () => adapter.filter((line) => line.includes("refused one valid resize surface acquisition")).length;
  const before = count();
  await page.evaluate(() => new Promise((resolve, reject) => {
    const channel = new window.BroadcastChannel("ocelli-f255-resize-control");
    const timeout = setTimeout(() => {
      channel.close();
      reject(new Error("failed to arm the appearance surface refusal"));
    }, 10_000);
    channel.onmessage = ({ data }) => {
      if (data !== "armed") return;
      clearTimeout(timeout);
      channel.close();
      resolve();
    };
    channel.postMessage({ kind: "refuse resize", count: 1 });
  }));
  const opacity = controls.locator("[data-ray-opacity]");
  await appearanceAction(page, () => choosePicker(page, opacity, "ramp"),
    tier === "A" ? /^ray-not-presented$/ : /^graph-refused$/);
  assert.equal(count(), before + 1);
  assert.equal(await opacity.inputValue(), "flat");
  await snapshot(page, undefined, baseline.fingerprint);
  // Keep the stored near-entry background away from display 128, where
  // Flat and Ramp have almost the same opacity.
  const changedWindow = await postLifecycleRequest(page, { kind: "window", centre: 40, width: 320, invert: 0, function: 1 });
  assert.equal(changedWindow.ok, true);
  const windowPixels = await snapshot(page, baseline.fingerprint);
  const retry = await appearanceAction(page, () => choosePicker(page, opacity, "ramp"));
  assert.equal(retry.opacity, "ramp");
  assert.equal(retry.brickUploads, applied.brickUploads);
  await snapshot(page, windowPixels.fingerprint);
  await appearanceAction(page, () => choosePicker(page, opacity, "flat"));
  const restoredWindow = await postLifecycleRequest(page, { kind: "window", centre: 80, width: 320, invert: 0, function: 1 });
  assert.equal(restoredWindow.ok, true);
  await snapshot(page, undefined, baseline.fingerprint);

  const ambient = controls.locator("[data-ray-ambient]");
  const shade = await appearanceAction(page, async () => {
    await ambient.fill("0.5");
    await ambient.press("Tab");
  });
  assert.equal(shade.ambient, 0.5);
  assert.equal(shade.opacity, "flat");
  const dark = await snapshot(page, baseline.fingerprint);
  assert.ok(dark.brightest < baseline.brightest);
  await controls.locator("summary").click();
  const rebuilt = await rayLifecycle(page, adapter, tier, { ...applied, submissions: shade.submissions });
  const same = await postLifecycleRequest(page, { kind: "rayAppearance", residencyId: rebuilt.residencyId,
    change: { kind: "shade", ambient: 0.5, diffuse: 0 } });
  assert.equal(same.kind, "rayAppearanceFacts");
  assert.equal(same.ambient, 0.5);
  assert.equal(same.submissions, rebuilt.submissions, "resize or recovery retained the committed shade");
  assert.equal(same.brickUploads, rebuilt.brickUploads);
  await controls.locator("summary").click();
  await appearanceAction(page, () => controls.getByRole("button", { name: "Reset appearance" }).click());
  await controls.locator("summary").click();
  console.log(`F-256 changed and restored physical ray appearance on tier ${tier}`);
}

async function armAppearancePublication(page, failures) {
  await page.evaluate((owners) => new Promise((resolve, reject) => {
    const channel = new window.BroadcastChannel("ocelli-f256-publication-control");
    const timeout = setTimeout(() => {
      channel.close();
      reject(new Error("the worker did not arm per-cell publication refusals"));
    }, 10_000);
    channel.onmessage = ({ data }) => {
      if (data !== "armed") return;
      clearTimeout(timeout);
      channel.close();
      resolve();
    };
    channel.postMessage(owners);
  }), failures);
}

async function appearancePeerRollback(browser, url, folder) {
  // The 3D appearance popover is 20rem wide, and a 920-pixel two-cell
  // layout gives each cell about 244 pixels, so the popover overflows into
  // the series panel and its picker trigger is covered. A wider page keeps
  // the popover inside cell 0; the ray semantics do not depend on it.
  const { page, adapter } = await setup(browser, url, folder, true, true, null,
    { width: 1280, height: 720 });
  const peer = '.cell[data-cell="1"]';
  const peerCanvas = `${peer} .mpr-plane`;
  try {
    await page.locator("#ribbon-tab-compare").click();
    await page.getByRole("button", { name: "Layout", exact: true }).click();
    await page.getByRole("menuitem", { name: "2 by 1", exact: true }).click();
    await page.locator(peer).click();
    await page.locator("#series-list button", { hasText: "#1" }).first().click();
    await mode(page, "ray");
    await choosePicker(page, page.locator(`${peer} .mpr-select`), "ray");
    await page.waitForFunction(() => [0, 1].every((viewport) => window.rayReplies.some((reply) =>
      reply.viewport === viewport && reply.kind === "rayFacts" && reply.totalBricks === reply.residentBricks)));
    assert.equal(observedTier(adapter), "B", JSON.stringify(adapter));
    const before = await snapshot(page);
    const peerBefore = await snapshot(page, undefined, undefined, peerCanvas);
    const publication = () => adapter.filter((line) => line.startsWith("[gpucount] F-256 publication "));
    await armAppearancePublication(page, [1]);
    // Fail the peer's current frame publication. It still holds its prior
    // bitmap and the shared graph must include it on the next submission.
    const peerEdit = await postLifecycleRequest(page, {
      kind: "window", viewport: 1, centre: 80, width: 320, invert: 1, function: 1,
    });
    assert.equal(peerEdit.ok, false);
    assert.match(peerEdit.name, /^graph-refused$/);
    assert.match(publication().at(-1), /refused viewport 1$/);
    await snapshot(page, undefined, peerBefore.fingerprint, peerCanvas);

    const cut = publication().length;
    await armAppearancePublication(page, [1, 0]);
    const controls = page.locator(APPEARANCE);
    await controls.locator("summary").click();
    const opacity = controls.locator("[data-ray-opacity]");
    await appearanceAction(page, () => choosePicker(page, opacity, "ramp"), /^graph-refused$/);
    const copies = publication().slice(cut);
    assert.match(copies.find((line) => /refused viewport 1$/.test(line)), /refused viewport 1$/);
    assert.match(copies.find((line) => /refused viewport 0$/.test(line)), /refused viewport 0$/);
    assert.equal(await opacity.inputValue(), "flat");
    // OffscreenCanvas presentation follows browser frames, so the trace
    // also rejects a provisional successful copy even if never sampled.
    console.log(JSON.stringify({ appearanceRollback: copies }));
    assert.equal(copies.some((line) => /copied viewport 0$/.test(line)), false);
    await snapshot(page, undefined, before.fingerprint);

    // Repeating the committed default repairs any lingering dirty row.
    // A subsequent valid edit must produce different real target pixels.
    const flat = await appearanceAction(page, () => controls.getByRole("button", { name: "Reset appearance" }).click());
    assert.equal(flat.opacity, "flat");
    await snapshot(page, undefined, before.fingerprint);
    const ramp = await appearanceAction(page, () => choosePicker(page, opacity, "ramp"));
    assert.equal(ramp.submissions, flat.submissions + 1);
    assert.equal(ramp.brickUploads, flat.brickUploads);
    await snapshot(page, before.fingerprint);
    console.log("F-256 Tier B peer and rollback refusals kept the exact target bitmap, then admitted retry");
  } finally {
    await page.close();
  }
}

async function appearanceSeriesReplacement(browser, url, tier) {
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f256-same-folder-"));
  try {
    writeFixture(folder);
    for (let index = 0; index < 6; index += 1) {
      writeFileSync(join(folder, `3-${index}.dcm`), signedSlice(3, index, 50, 48));
    }
    const { page, adapter } = await setup(browser, url, folder, tier === "B", true);
    try {
      await mode(page, "ray");
      const original = await waitRay(page, 0);
      assert.equal(observedTier(adapter), tier, JSON.stringify(adapter));
      const controls = page.locator(APPEARANCE);
      const add = controls.getByRole("button", { name: "Add clip plane" });
      await controls.locator("summary").click();
      await add.click();
      await page.waitForFunction(() => viewports[0]?.mprRayAppearance?.planes.length === 1);
      const originalClip = await page.evaluate(() => viewports[0].mprRayAppearance.planes[0]);
      const clippedPixels = await snapshot(page);

      // An ordinary mode change keeps the same source and its appearance.
      await mode(page, "axial");
      await page.waitForFunction(() => viewports[0]?.mprShownSnap?.mode === "axial");
      await mode(page, "ray");
      const returned = await waitRay(page, original.id);
      assert.equal(returned.generation, original.generation);
      assert.equal(returned.residencyId, original.residencyId);
      assert.deepEqual(await page.evaluate(() => viewports[0]?.mprRayAppearance?.planes), [originalClip]);
      const beforeShade = await snapshot(page, undefined, clippedPixels.fingerprint);
      await controls.locator("summary").click();
      await page.evaluate(() => { window.holdAppearanceReply = true; });
      const ambient = controls.locator("[data-ray-ambient]");
      await ambient.fill("0.5");
      await ambient.press("Tab");
      await page.waitForFunction(() => window.heldAppearanceReply?.data.ambient === 0.5);
      const heldPixels = await snapshot(page, beforeShade.fingerprint);

      // The source stays in the same folder, viewport and worker. Pause the
      // acknowledged generation marker before staging the new source bytes.
      await page.evaluate(() => { window.holdReplacementStage = true; });
      await page.locator("#series-list button", { hasText: "#3" }).first().click();
      await page.waitForFunction(() => window.heldReplacementStage?.data.ok === true);
      assert.equal(await controls.isVisible(), false);
      await snapshot(page, undefined, heldPixels.fingerprint);
      await page.evaluate(() => {
        const { worker, receive, data } = window.heldReplacementStage;
        if (worker !== window.lifecycleWorker || worker !== window.heldAppearanceReply.worker) {
          throw new Error("the two local sources must share the same worker");
        }
        receive.call(worker, new window.MessageEvent("message", { data }));
        window.heldReplacementStage = null;
      });
      const next = await page.waitForFunction((generation) => viewports[0]?.mprRayFacts?.generation > generation
        && viewports[0].mprRayFacts.residentBricks === viewports[0].mprRayFacts.totalBricks
        && viewports[0].mprRayFacts, original.generation);
      const replacement = await next.jsonValue();
      assert.notEqual(replacement.residencyId, original.residencyId);
      const replacementPixels = await snapshot(page, heldPixels.fingerprint);
      await controls.locator("summary").click();
      assert.equal(await controls.locator("[data-ray-opacity]").inputValue(), "flat");
      assert.equal(await controls.locator("[data-ray-colour]").inputValue(), "grayscale");
      assert.equal(await ambient.inputValue(), "1");
      assert.equal(await controls.locator("[data-ray-diffuse]").inputValue(), "0");
      assert.equal(await controls.locator("[data-ray-clip-index]").count(), 0);
      await page.evaluate(() => {
        const { worker, receive, data } = window.heldAppearanceReply;
        receive.call(worker, new window.MessageEvent("message", { data }));
        window.heldAppearanceReply = null;
      });
      assert.equal(await page.evaluate(() => viewports[0].mprRayAppearance), null);
      await snapshot(page, undefined, replacementPixels.fingerprint);
      await add.click();
      await page.waitForFunction(() => viewports[0]?.mprRayAppearance?.planes.length === 1);
      const applied = await page.evaluate(() => viewports[0].mprRayAppearance);
      const centre = [24.5 * 1.2, 23.5 * 0.8, 5];
      assert.equal(applied.residencyId, replacement.residencyId);
      assert.deepEqual(applied.planes, [{ originMm: centre, normal: [0, 0, 1] }]);
      assert.notDeepEqual(applied.planes, [originalClip]);
      console.log(JSON.stringify({
        tier, backend: adapter.filter((line) => /request adapter|adapter ok|device ok|WebGL2/.test(line)),
        previous: [original.generation, original.residencyId, heldPixels.fingerprint],
        replacement: [replacement.generation, replacement.residencyId, replacementPixels.fingerprint],
        previousClip: originalClip.originMm, replacementClip: applied.planes[0].originMm,
      }));
      console.log(`F-256 Tier ${tier} same-folder replacement retained the prior bitmap while staging and began with a fresh appearance`);
    } finally {
      await page.close();
    }
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

async function sourceChangeDuringDraw(page) {
  const replacement = mkdtempSync(join(tmpdir(), "ocelli-f255-ray-replace-"));
  try {
    for (let index = 0; index < 6; index += 1) {
      writeFileSync(join(replacement, `3-${index}.dcm`), signedSlice(3, index, 50, 48));
    }
    await page.locator(`${APPEARANCE} summary`).click();
    await page.evaluate(() => { window.holdAppearanceReply = true; });
    const ambient = page.locator(`${APPEARANCE} [data-ray-ambient]`);
    await ambient.fill("0.75");
    await ambient.press("Tab");
    await page.waitForFunction(() => window.heldAppearanceReply?.data.ambient === 0.75);
    await page.evaluate(() => { window.holdRayReply = true; });
    await drag(page, 44, -17);
    const held = await page.waitForFunction(() => window.heldRayReply?.data);
    const old = await held.jsonValue();
    assert.equal(old.kind, "rayFacts");
    assert.equal(old.ok, true);

    await page.locator("#folder").setInputFiles(replacement);
    await page.locator("#series-list button", { hasText: "#3" }).first().click();
    await page.waitForFunction(() => viewports[0]?.imageWidth === 50);
    await snapshot(page, undefined, undefined, STACK);
    await mode(page, "ray");
    const replacementRay = await page.waitForFunction((retiredId) => {
      if (window.lifecycleWorker === window.heldRayReply.worker) return null;
      return window.rayReplies.find((reply) => reply.id > retiredId && reply.kind === "rayFacts"
        && reply.workerNumber === window.lifecycleWorker.volumeWorkerNumber
        && reply.residentBricks === reply.totalBricks);
    }, old.id);
    const current = await replacementRay.jsonValue();
    assert.equal(current.totalBricks, 1);
    const visible = await snapshot(page);

    await page.evaluate(() => {
      const { worker, receive, data } = window.heldRayReply;
      if (worker === window.lifecycleWorker) throw new Error("the replacement must own a different volume worker");
      receive.call(worker, new window.MessageEvent("message", { data }));
      window.heldRayReply = null;
      const appearance = window.heldAppearanceReply;
      if (appearance.worker !== worker) throw new Error("the stale appearance must belong to the retired worker");
      appearance.receive.call(worker, new window.MessageEvent("message", { data: appearance.data }));
      window.heldAppearanceReply = null;
    });
    assert.equal((await snapshot(page, undefined, visible.fingerprint)).fingerprint, visible.fingerprint);
    const presented = await page.evaluate(() => viewports[0]?.mprRayFacts);
    assert.equal(presented.generation, current.generation);
    assert.ok(presented.id >= current.id);
    assert.equal(await page.evaluate(() => viewports[0]?.mprRayAppearance), null);
    console.log("A delayed actual ray reply from the retired folder preserved the replacement volume and pixels");
  } finally {
    rmSync(replacement, { recursive: true, force: true });
  }
}

async function rayAdmission(page, folder, adapter, tier) {
  const line = tier === "A"
    ? adapter.findLast((entry) => entry.startsWith("[gpucount] limits "))
    : adapter.findLast((entry) => entry.startsWith("[gpucount] GL sampled "));
  assert.ok(line, `missing device limits in ${JSON.stringify(adapter)}`);
  const [sampled, bindings = Number.MAX_SAFE_INTEGER] = line.split(" ").slice(tier === "A" ? 2 : 3).map(Number);
  const effective = tier === "A" ? sampled : Math.min(sampled, 16);
  const oldSlots = Math.min(effective - 2, bindings - 1);
  // F-122, AC6. The atlas path admits a complete visible set larger than the
  // former direct slots when the 256 MiB cell budget and the device limits
  // admit it. The target is 100 bricks on tier A and 32 on tier B, both above
  // the measured old slots of 46 and 14.
  const target = tier === "A" ? 100 : 32;
  // F-122. The sixteen-bit atlas admits 494 padded cells on tier A and 64
  // on tier B's 256-cube 3D limit. The culling fixture is 16-bit, so the
  // culling assertions bound the visible set by the atlas, not the target.
  const atlasCells = tier === "A" ? 494 : 64;
  const columns = tier === "A" ? 10 : 8;
  const rows = tier === "A" ? 10 : 4;
  const width = columns * 64;
  const height = rows * 64;
  const grid = columns * rows;
  assert.equal(grid, target);
  assert.ok(target > oldSlots,
    `the ${target}-brick target must exceed the ${oldSlots} former direct slots on ${line}`);
  const admitted = mkdtempSync(join(folder, "admitted-"));
  for (let index = 0; index < 3; index += 1) {
    writeFileSync(join(admitted, `4-${index}.dcm`), signedSlice(4, index, width, height));
  }
  await page.locator("#folder").setInputFiles(admitted);
  await page.locator("#series-list button", { hasText: "#4" }).first().click();
  await page.waitForFunction((columns) => viewports[0]?.imageWidth === columns, width);
  const acquired = await snapshot(page, undefined, undefined, STACK);
  const uploads = adapter.filter((entry) => entry.includes("brick upload")).length;
  const before = await lastOwnId(page);
  await mode(page, "ray");
  const opened = await ownRay(page, before, { zoom: 1 });
  assert.equal(opened.lod?.state, "available", JSON.stringify(opened));
  assert.equal(opened.residentBricks, opened.totalBricks, JSON.stringify(opened));
  assert.equal(opened.totalBricks, target, JSON.stringify(opened));
  assertBudget(opened, `${target}-brick admission`);
  console.log(`Series #4 peak ${opened.peakBytes} of ${opened.budgetBytes} bytes with ${opened.usedBytes} charged`);
  assert.ok(opened.totalBricks > oldSlots,
    `the drawn visible set ${opened.totalBricks} must exceed the ${oldSlots} old slots`);
  const lod = page.locator(`${CELL} .mpr-ray-lod`);
  assert.equal(await lod.textContent(),
    `Level ${opened.lod.level}, ${opened.lod.visibleBricks}/${opened.lod.totalBricks} bricks`);
  assert.match(await lod.getAttribute("title"),
    new RegExp(`Drawing level ${opened.lod.level}, ${opened.residentBricks} of ${opened.totalBricks} bricks bound`));
  const afterUploads = adapter.filter((entry) => entry.includes("brick upload")).length;
  assert.ok(afterUploads > uploads,
    `the atlas uploaded the visible set ${JSON.stringify([uploads, afterUploads])}`);
  assert.notEqual((await snapshot(page, acquired.fingerprint, undefined, CANVAS)).fingerprint,
    acquired.fingerprint, "the admitted ray drew a real volume, not the acquired frame");
  console.log(`The ${target}-brick visible set drew complete from the atlas, above the ${oldSlots} former direct slots on ${line}`);
  await rayCulling(page, folder, adapter, tier, target, atlasCells);
  if (tier === "B") await chunkCostCapacity(page, folder);
  await raySeams(page, folder);
}

// F-296, AC6. A ramp 129 columns wide is three x bricks on a 64 edge, with
// seams between columns 63 and 64 and between 127 and 128. Stored values
// are `2 x - 2 z - 60`, from -74 to 196, inside the file window of centre
// 80 and width 320, so no column saturates and both seams stay visible. The
// gradient is the same everywhere inside the volume. With ambient 0 and diffuse 1 the shade is then uniform, and the
// centre row of the 3D view is a smooth ramp. A neighbour read as 0 at a
// seam turns the normal along x and darkens a column, which spikes the
// row's second difference there.
// F-122, AC3. A synthetic six-z-brick series starts cold ahead of the band.
// A forward Depth step uploads one brick-width of lookahead before the next
// request. The next adjacent band reuses that brick with no mandatory
// upload. A reversal retires the forward lookahead. With the lookahead
// disabled the same forward band pays the upload the enabled run saved.
async function rayPrefetch(page, gpu, url, folder, forceWebGl, tier) {
  // The eight-bit brick edge is 128, so 256 wide is two bricks and 128 wide
  // is one. Six z bricks give the band a cold brick-width ahead of it.
  const inplane = tier === "A" ? 2 : 1;
  const width = tier === "A" ? 256 : 128;
  const height = tier === "A" ? 256 : 128;
  const slices = 768;
  const brickKeys = inplane * inplane;
  const prefetchFolder = mkdtempSync(join(folder, "prefetch-"));
  for (let index = 0; index < slices; index += 1) {
    writeFileSync(join(prefetchFolder, `5-${index}.dcm`), byteSlice(5, index, width, height));
  }
  await page.locator("#folder").setInputFiles(prefetchFolder);
  await page.locator("#series-list button", { hasText: "#5" }).first().click();
  await page.waitForFunction((width) => {
    const vp = viewports[0];
    return vp?.imageWidth === width && vp.seriesKey
      && typeof seriesOf === "function" && seriesOf(vp)?.images?.length === 768;
  }, width);
  const before = await lastOwnId(page);
  await mode(page, "ray");
  await waitRay(page, before, false);
  // Enter the near band while the full-volume progressive reveal is still
  // short, so the far bricks the forward step will need are cold.
  let requestId = await setDepth(page, 0.25);
  const warm = await bandRay(page, requestId);
  assert.ok(warm.residentBricks === warm.totalBricks && warm.totalBricks >= brickKeys,
    JSON.stringify(warm));
  // One forward Depth step uploads its own new brick and then one adjacent
  // brick-width of lookahead, before the next request exists.
  requestId = await setDepth(page, 0.5);
  const band = await bandRay(page, requestId);
  assert.ok(band.prefetchCandidates > 0,
    `the forward step selected lookahead ${JSON.stringify(band)}`);
  const speculative = band.speculativeAdmissions - warm.speculativeAdmissions;
  assert.ok(band.speculativeAdmissions > warm.speculativeAdmissions,
    `the forward step uploaded lookahead before the next request ${JSON.stringify([warm.speculativeAdmissions, band.speculativeAdmissions])}`);
  assert.ok(band.brickUploads > warm.brickUploads,
    `the lookahead reached the device ${JSON.stringify([warm.brickUploads, band.brickUploads])}`);
  assert.ok(speculative >= brickKeys,
    `the whole next brick was prefetched ${JSON.stringify([speculative, brickKeys])}`);
  // F-122. A tiny pan at the unchanged Depth keeps the same band and level,
  // so it must not release the forward lookahead, and the reversal after it
  // must still measure against the direction the forward step carried.
  const panMm = 0.25;
  await page.evaluate((pan) => window.volumeSetRayControls(viewports[0], { panXmm: pan }), panMm);
  const panned = await ownRay(page, band.id, { panXmm: panMm });
  assert.equal(await page.evaluate(() => window.rayInputs[0]?.depth), 0.5,
    "the tiny pan request kept the unchanged Depth");
  assert.equal(panned.speculativeReleases, band.speculativeReleases,
    `a pan at unchanged Depth left the forward lookahead in place ${JSON.stringify([band.speculativeReleases, panned.speculativeReleases])}`);
  assert.equal(panned.prefetchCandidates, 0,
    `a pan at unchanged Depth started no new speculation ${JSON.stringify(panned)}`);
  // Reversing to the near band retires the forward lookahead before any
  // backward lookahead is prepared.
  requestId = await setDepth(page, 0.25);
  const back = await bandRay(page, requestId);
  const released = back.speculativeReleases - band.speculativeReleases;
  assert.ok(released >= brickKeys,
    `the reversal retired the whole wrong-direction brick ${JSON.stringify([band.speculativeReleases, back.speculativeReleases])}`);
  const afterPan = back.speculativeReleases - panned.speculativeReleases;
  assert.ok(afterPan >= brickKeys,
    `the reversal after a same-level pan retired the carried lookahead ${JSON.stringify([panned.speculativeReleases, back.speculativeReleases])}`);
  // Forward again re-admits the same layer, and the next adjacent band
  // reuses it with no mandatory upload while the bind promotes it.
  requestId = await setDepth(page, 0.5);
  const again = await bandRay(page, requestId);
  assert.ok(again.speculativeAdmissions > back.speculativeAdmissions,
    `the repeated forward step re-admitted the lookahead ${JSON.stringify([back.speculativeAdmissions, again.speculativeAdmissions])}`);
  requestId = await setDepth(page, 0.75);
  const next = await bandRay(page, requestId);
  const nextMandatory = (next.brickUploads - again.brickUploads)
    - (next.speculativeAdmissions - again.speculativeAdmissions);
  assert.equal(nextMandatory, 0,
    `the next band reused the prefetched brick with no mandatory upload ${JSON.stringify([again, next])}`);
  assert.ok(next.hits > again.hits,
    `the prefetched cells were reused ${JSON.stringify([again.hits, next.hits])}`);
  assert.ok(next.speculativePromotions > again.speculativePromotions,
    `the accepted bind promoted the prefetched cells ${JSON.stringify([again.speculativePromotions, next.speculativePromotions])}`);
  await priceHeldRay(page, next, "selected Depth band without speculative bricks");
  // The disabled control runs on a fresh cold page after the enabled page
  // releases its device: the same forward band pays the mandatory upload the
  // enabled run prefetched.
  await page.close();
  // The cold page needs a base folder of its own: the prefetch folder is
  // nested inside the main one, and pointing the base load at the main
  // folder would ingest all 768 prefetch slices before the switch.
  const coldFolder = mkdtempSync(join(tmpdir(), "ocelli-f255-prefetch-cold-"));
  writeFixture(coldFolder);
  const cold = await setup(gpu, url, coldFolder, forceWebGl, true);
  const coldPage = cold.page;
  let offMandatory = 0;
  try {
    await coldPage.evaluate(() => { window.__ocelliRayPrefetchOff = true; });
    // The fresh page reaches a drawn plane on the base series first, the way
    // the enabled page did before it switched to the prefetch series.
    await mode(coldPage, "axial");
    await coldPage.waitForFunction(() => window.planeReady === true);
    await coldPage.locator("#folder").setInputFiles(prefetchFolder);
    await coldPage.locator("#series-list button", { hasText: "#5" }).first().click();
    await coldPage.waitForFunction((width) => {
      const vp = viewports[0];
      return vp?.imageWidth === width && vp.seriesKey
      && typeof seriesOf === "function" && seriesOf(vp)?.images?.length === 768;
    }, width);
    const coldBefore = await lastOwnId(coldPage);
    await mode(coldPage, "ray");
    try {
      await coldPage.waitForFunction(() => window.rayInputs[0], null, { timeout: 30_000 });
      await waitRay(coldPage, coldBefore, false);
    } catch (error) {
      const state = await coldPage.evaluate(() => ({
        mode: viewports[0]?.mprMode, picker: document.querySelector('.cell[data-cell="0"] .mpr-select')?.value,
        width: viewports[0]?.imageWidth, extents: viewports[0]?.mprExtents,
        residency: viewports[0]?.mprResidency, images: seriesOf(viewports[0])?.images?.length,
        status: document.querySelector("#status")?.textContent,
        inputs: window.rayInputs, replies: window.rayReplies.slice(-20),
        trace: window.volumeTrace.slice(-20),
      }));
      throw new Error(`cold prefetch startup: ${JSON.stringify({ errors: cold.errors, state })}`, { cause: error });
    }
    requestId = await setDepth(coldPage, 0.25);
    const offNear = await bandRay(coldPage, requestId);
    assert.equal(offNear.prefetchCandidates, 0,
      `the disabled run selected no lookahead ${JSON.stringify(offNear)}`);
    requestId = await setDepth(coldPage, 0.5);
    const offBand = await bandRay(coldPage, requestId);
    assert.equal(offBand.speculativeAdmissions, offNear.speculativeAdmissions,
      `the disabled run made no speculative admission ${JSON.stringify([offNear, offBand])}`);
    requestId = await setDepth(coldPage, 0.75);
    const offLast = await bandRay(coldPage, requestId);
    offMandatory = (offLast.brickUploads - offBand.brickUploads)
      - (offLast.speculativeAdmissions - offBand.speculativeAdmissions);
    assert.equal(offLast.speculativePromotions, offBand.speculativePromotions,
      `the disabled run promoted nothing ${JSON.stringify([offBand, offLast])}`);
    assert.ok(offMandatory >= brickKeys,
      `without lookahead the next band paid its own upload ${JSON.stringify([offBand, offLast, offMandatory])}`);
    console.log(`Disabled lookahead on a cold page paid ${offMandatory} mandatory cells at the next band`);
  } finally {
    await coldPage.close();
    rmSync(coldFolder, { recursive: true, force: true });
  }
  console.log(`Depth lookahead prefetched ${speculative} cells, next-band mandatory ${nextMandatory}, reversal released ${released}, disabled next-band mandatory ${offMandatory}`);
}

// F-122, AC3. The Depth slider is keyboard reachable, moves a finite band
// along the camera forward axis, and Reset view returns the full volume.
async function rayDepth(page) {
  const before = await lastOwnId(page);
  await page.locator(`${CELL} .mpr-ray-reset`).click();
  const full = await ownRay(page, before, {
    zoom: 1, azimuthDeg: 0, elevationDeg: 0, panXmm: 0, panYmm: 0,
  });
  assertBudget(full, "full volume");
  const fullFrame = await snapshot(page, undefined, undefined, CANVAS, { minimumId: full.id });
  const slider = page.locator(`${CELL} input.mpr-ray-depth`);
  const readout = page.locator(`${CELL} .mpr-ray-depth-readout`);
  assert.equal(await slider.isVisible(), true, "the Depth slider is visible in the 3D view");
  assert.equal(await readout.textContent(), "Full volume");
  // Adjacent Depth. One ArrowRight moves the band one slider step. The
  // request advances the cell generation, reuses resident bricks and
  // spends no upload on the cells the full view already made resident.
  await slider.focus();
  await page.keyboard.press("ArrowRight");
  await page.waitForFunction(() => {
    const depth = window.rayInputs[0]?.depth;
    return Number.isFinite(depth) && depth > 0.5 && depth < 0.6;
  });
  const adjacent = await ownRay(page, full.id, { zoom: 1 });
  // A Depth step is a request on the same cell generation; the per-request
  // send sequence, not the generation, is what discards an older reply.
  assert.equal(adjacent.generation, full.generation,
    `the adjacent Depth request kept the cell generation ${JSON.stringify([full.generation, adjacent.generation])}`);
  assert.ok(adjacent.brickUploads >= full.brickUploads,
    `the adjacent Depth request never lost an upload ${JSON.stringify([full.brickUploads, adjacent.brickUploads])}`);
  assert.ok(adjacent.hits >= full.hits,
    `the adjacent Depth request reused resident cells ${JSON.stringify([full.hits, adjacent.hits])}`);
  assertBudget(adjacent, "adjacent Depth");
  await page.keyboard.press("End");
  await page.waitForFunction(() => window.rayInputs[0]?.depth === 1);
  assert.equal(await readout.textContent(), "100%");
  const last = await ownRay(page, adjacent.id, { zoom: 1 });
  assertBudget(last, "far Depth");
  const lastFrame = await snapshot(page, fullFrame.fingerprint, undefined, CANVAS, { minimumId: last.id });
  assert.notEqual(lastFrame.fingerprint, fullFrame.fingerprint,
    "the far Depth band drew a different frame from the full volume");
  // A reversal releases the old lookahead and moves to the near band.
  await page.keyboard.press("Home");
  await page.waitForFunction(() => window.rayInputs[0]?.depth === 0);
  assert.equal(await readout.textContent(), "0%");
  const near = await ownRay(page, last.id, { zoom: 1 });
  assertBudget(near, "near Depth");
  const nearFrame = await snapshot(page, lastFrame.fingerprint, undefined, CANVAS, { minimumId: near.id });
  assert.notEqual(nearFrame.fingerprint, lastFrame.fingerprint,
    "the reversed Depth band drew a different frame");
  // Cancellation. Hold the far reply, send a newer near request, then
  // deliver the held reply. The page keeps the newer generation.
  await page.evaluate(() => { window.holdRayReply = true; });
  await slider.focus();
  await page.keyboard.press("End");
  await page.waitForFunction(() => window.heldRayReply?.data);
  const heldId = await page.evaluate(() => window.heldRayReply?.data?.id);
  assert.ok(Number.isSafeInteger(heldId), "the held older Depth reply has an id");
  await page.keyboard.press("Home");
  await page.waitForFunction(() => window.rayInputs[0]?.depth === 0);
  const newest = await ownRay(page, heldId, { zoom: 1 });
  await page.evaluate(() => {
    const { worker, receive, data } = window.heldRayReply;
    receive.call(worker, new window.MessageEvent("message", { data }));
    window.heldRayReply = null;
  });
  const published = await page.evaluate(() => viewports[0]?.mprShownSnap?.ray?.id);
  assert.equal(published, newest.id, "a held older Depth reply did not publish");
  await page.locator(`${CELL} .mpr-ray-reset`).click();
  const reset = await ownRay(page, newest.id, {
    zoom: 1, azimuthDeg: 0, elevationDeg: 0, panXmm: 0, panYmm: 0,
  });
  assertBudget(reset, "reset full volume");
  assert.equal(await readout.textContent(), "Full volume");
  assert.equal(await page.evaluate(() => window.rayInputs[0]?.depth), Number.NaN);
  const resetFrame = await snapshot(page, undefined, fullFrame.fingerprint, CANVAS, { minimumId: reset.id });
  assert.equal(resetFrame.fingerprint, fullFrame.fingerprint,
    "Reset view restored the full-volume frame");
  console.log("Moved the Depth band by one step, to both ends and through a cancelled older reply; Reset view restored the full volume");
}

async function raySeams(page, folder) {
  const ramp = mkdtempSync(join(folder, "seams-"));
  const value = (x, _y, index) => 2 * x - 2 * index - 60;
  for (let index = 0; index < 8; index += 1) {
    writeFileSync(join(ramp, `4-${index}.dcm`), signedSlice(4, index, 129, 40, value));
  }
  await page.locator("#folder").setInputFiles(ramp);
  await page.locator("#series-list button", { hasText: "#4" }).first().click();
  await page.waitForFunction(() => viewports[0]?.imageWidth === 129);
  const before = await lastOwnId(page);
  await mode(page, "ray");
  const opened = await ownRay(page, before, { zoom: 1 });
  await page.evaluate(() => {
    window.volumeSendRayAppearance(viewports[0], { kind: "shade", ambient: 0, diffuse: 1 });
  });
  await page.waitForFunction(() => !viewports[0].mprRayAppearanceFlight &&
    viewports[0].mprRayAppearance?.diffuse === 1);
  await page.evaluate(() => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve))));
  const centreRow = () => page.evaluate((selector) => {
    const shown = document.querySelector(selector);
    const copy = document.createElement("canvas");
    copy.width = shown.width;
    copy.height = 1;
    const context = copy.getContext("2d", { willReadFrequently: true });
    context.drawImage(shown, 0, Math.floor(shown.height / 2), shown.width, 1, 0, 0, shown.width, 1);
    const data = context.getImageData(0, 0, shown.width, 1).data;
    return Array.from({ length: shown.width }, (_, x) => data[4 * x]);
  }, CANVAS);
  const profile = await centreRow();
  // Nearest-voxel sampling draws each voxel column as a plateau a few
  // pixels wide. Collapse the lit run into plateaus and skip two at each
  // end, where the x faces use the one-sided clamped difference by design.
  // Inside, every voxel steps the ramp by the same small rise, and a seam
  // column darkened by a zero neighbour would break that.
  const lit = profile.filter((red) => red > 0);
  const plateaus = lit.filter((red, at) => at === 0 || red !== lit[at - 1]);
  assert.ok(plateaus.length > 50, `the ramp spans the window ${JSON.stringify(profile)}`);
  const inner = plateaus.slice(2, -2);
  const steps = inner.slice(1).map((red, at) => red - inner[at]);
  const worst = steps.find((step) => step < 1 || step > 5);
  assert.equal(worst, undefined, `a seam breaks the shaded ramp ${JSON.stringify(inner)}`);
  console.log(`Shaded a three-brick ramp at ${opened.width} pixels over ${inner.length} voxel columns with no seam`);

  // F-296. Unlit, the hull's right edge on cell 63 leaves brick 1 out of
  // the cell footprint. Turning diffuse on through the appearance path must
  // rebind with the gradient margin, so cell 63's +x neighbour is read from
  // brick 1. The ramp's z gradient makes the shade depend on that x
  // difference. A fresh camera at the same view, bound with the gradient
  // footprint, must draw the identical centre row.
  const settle = () => page.evaluate(() => new Promise((resolve) =>
    window.requestAnimationFrame(() => window.requestAnimationFrame(resolve))));
  const shade = async (ambient, diffuse) => {
    await page.evaluate(([a, d]) => {
      window.volumeSendRayAppearance(viewports[0], { kind: "shade", ambient: a, diffuse: d });
    }, [ambient, diffuse]);
    await page.waitForFunction((d) => !viewports[0].mprRayAppearanceFlight &&
      viewports[0].mprRayAppearance?.diffuse === d, diffuse);
    await settle();
  };
  await shade(1, 0);
  await page.evaluate(() => window.volumeSetRayControls(viewports[0], { zoom: 4, panXmm: 0 }));
  const zoomed = await ownRay(page, opened.id, { zoom: 4, panXmm: 0 });
  // Column spacing 1.2 mm. The centre index is 64 plus pan / 1.2, and the
  // hull reaches `(width - 1) * mm / 2 / 1.2` voxels to the right.
  const reach = (zoomed.width - 1) * zoomed.millimetresPerPixel / 2 / 1.2;
  const edgePan = 1.2 * (63 - 64 - reach);
  await page.evaluate((pan) => window.volumeSetRayControls(viewports[0], { panXmm: pan }), edgePan);
  const unlit = await ownRay(page, zoomed.id, { panXmm: edgePan });
  await shade(0, 1);
  // Review pass 3 D1: the page redraws the held camera after diffuse
  // crosses 0, so the facts and the chip report the rebound set.
  const relit = await page.waitForFunction(([id, pan, before]) => window.rayReplies.find((reply) =>
    reply.kind === "rayFacts" && reply.id > id && reply.id < 100_000 && reply.panXmm === pan &&
    reply.totalBricks > before), [unlit.id, edgePan, unlit.totalBricks]).then((handle) => handle.jsonValue());
  await page.waitForFunction(([selector, text]) =>
    document.querySelector(selector)?.title.includes(text),
  [`${CELL} .mpr-ray-lod`, `${relit.residentBricks} of ${relit.totalBricks} bricks bound`]);
  await settle();
  const appearanceRow = await centreRow();
  await page.evaluate((pan) => window.volumeSetRayControls(viewports[0], { panXmm: pan }), edgePan - 12);
  const aside = await ownRay(page, unlit.id, { panXmm: edgePan - 12 });
  await page.evaluate((pan) => window.volumeSetRayControls(viewports[0], { panXmm: pan }), edgePan);
  const fresh = await ownRay(page, aside.id, { panXmm: edgePan });
  assert.ok(fresh.totalBricks > unlit.totalBricks, JSON.stringify([unlit.totalBricks, fresh.totalBricks]));
  await settle();
  const litRow = await centreRow();
  assert.deepEqual(appearanceRow, litRow, "turning diffuse on rebinds the held view's gradient bricks");
  // Review pass 3 S1: refuse the presentation of a change that turns
  // diffuse off. The worker restores the gradient binding with the lit
  // appearance, so an opacity round trip redraws exactly the lit row.
  await page.evaluate(() => new Promise((resolve, reject) => {
    const channel = new window.BroadcastChannel("ocelli-f255-resize-control");
    const timeout = setTimeout(() => { channel.close(); reject(new Error("the volume worker did not arm a refusal")); }, 10_000);
    channel.onmessage = ({ data }) => {
      if (data !== "armed") return;
      clearTimeout(timeout);
      channel.close();
      resolve();
    };
    channel.postMessage({ kind: "refuse resize", count: 1 });
  }));
  await page.evaluate(() => {
    window.volumeSendRayAppearance(viewports[0], { kind: "shade", ambient: 1, diffuse: 0 });
  });
  await page.waitForFunction(() => !viewports[0].mprRayAppearanceFlight);
  assert.equal(await page.evaluate(() => viewports[0].mprRayAppearance?.diffuse), 1, "the refused change keeps the lit appearance");
  for (const preset of ["ramp", "flat"]) {
    await page.evaluate((value) => {
      window.volumeSendRayAppearance(viewports[0], { kind: "opacity", preset: value });
    }, preset);
    await page.waitForFunction(() => !viewports[0].mprRayAppearanceFlight);
  }
  await settle();
  assert.deepEqual(await centreRow(), litRow, "a refused diffuse change restores the gradient binding");
  // F-297. With a clip plane the reference reads modality 0 for a removed
  // gradient neighbour. Keep x >= 60, patient x = 60 * 1.2 = 72 mm. The cut
  // face's -x neighbour then reads 0, so its x difference becomes about
  // `(m(61) - 0) / 2` instead of 2, and its shade changes. Columns well
  // inside the kept volume read no removed neighbour and stay identical.
  await page.evaluate(() => window.volumeSetRayControls(viewports[0], { zoom: 1, panXmm: 0 }));
  await ownRay(page, fresh.id, { zoom: 1, panXmm: 0 });
  await settle();
  const wholeRow = await centreRow();
  await page.evaluate(() => {
    window.volumeSendRayAppearance(viewports[0], { kind: "clip", planes: [{ originMm: [72, 0, 0], normal: [1, 0, 0] }] });
  });
  await page.waitForFunction(() => !viewports[0].mprRayAppearanceFlight && viewports[0].mprRayAppearance?.planes?.length === 1);
  await settle();
  const cutRow = await centreRow();
  const face = cutRow.findIndex((red) => red > 0);
  const end = cutRow.findLastIndex((red) => red > 0);
  assert.ok(face > 0 && end - face > 80, `the clip keeps the right part of the ramp ${face} ${end}`);
  assert.notEqual(cutRow[face + 1], wholeRow[face + 1], "the cut face shades against modality 0");
  for (let x = face + 20; x < end - 20; x += 1) {
    assert.equal(cutRow[x], wholeRow[x], `column ${x} inside the kept volume is unchanged`);
  }
  await page.evaluate(() => window.volumeSendRayAppearance(viewports[0], { kind: "clip", planes: [] }));
  await page.waitForFunction(() => !viewports[0].mprRayAppearanceFlight);
  console.log(`Turning diffuse on rebound ${unlit.totalBricks} to ${fresh.totalBricks} bricks and matched a fresh draw`);
}

// The page's own replies, not the lifecycle harness's ids above 100000,
// after `after`, complete, and matching `fields`.
// F-122, AC4. Every settled ray reply carries the graph's own-resource
// trace. The charge and its peak never exceed the configured budget.
function assertBudget(reply, label) {
  assert.ok(Number.isSafeInteger(reply.budgetBytes) && reply.budgetBytes > 0,
    `${label}: missing byte budget ${JSON.stringify(reply)}`);
  assert.ok(reply.usedBytes <= reply.budgetBytes,
    `${label}: used ${reply.usedBytes} over budget ${reply.budgetBytes}`);
  assert.ok(reply.peakBytes <= reply.budgetBytes,
    `${label}: peak ${reply.peakBytes} over budget ${reply.budgetBytes}`);
  assert.ok(reply.peakBytes >= reply.usedBytes,
    `${label}: peak ${reply.peakBytes} below used ${reply.usedBytes}`);
}

async function chunkCostProposal(page, adapter) {
  const form = page.getByRole("group", { name: "Chunk cost" });
  assert.equal(await form.count(), 1, "the active 3D View sidebar exposes a chunk-cost proposal");
  await form.waitFor({ state: "visible" });
  const preview = form.getByRole("button", { name: "Preview" });
  const apply = form.getByRole("button", { name: "Apply" });
  const zoom = form.getByRole("spinbutton", { name: "Proposed zoom" });
  const summary = form.getByRole("status");
  assert.equal(await apply.isEnabled(), false);
  await zoom.fill("");
  assert.equal(await preview.isEnabled(), false, "an empty proposed zoom cannot be priced");
  await page.waitForFunction(() => window.volumeRayCostSettled(viewports[0]));
  const { residencyId, azimuthDeg, elevationDeg, panXmm, panYmm, depth } = await page.evaluate(() => ({
    ...viewports[0].mprShownSnap.controls, residencyId: viewports[0].mprResidency,
  }));
  const refused = await postLifecycleRequest(page, { kind: "ray-cost", residencyId, sequence: 21,
    azimuthDeg, elevationDeg, panXmm: panXmm + 1, panYmm, zoom: 2, depth });
  assert.equal(refused.name, "ray-camera", "a different pan cannot be priced as a zoom proposal");
  await zoom.fill("1.5");
  for (const name of ["pyramid-pending", "pyramid-budget", "incomplete-volume"]) {
    await page.evaluate(() => { window.holdRayCostReply = true; });
    await preview.click();
    await page.waitForFunction(() => Boolean(window.heldRayCostReply));
    await page.evaluate((name) => {
      const { worker, receive, data } = window.heldRayCostReply;
      window.heldRayCostReply = null;
      receive.call(worker, new window.MessageEvent("message", { data: {
        id: data.id, kind: "status", ok: false, name,
      } }));
    }, name);
    assert.equal(await summary.textContent(), `Chunk cost unavailable (${name}).`);
    assert.equal(await apply.isEnabled(), false, `the View control cannot apply a ${name} estimate`);
  }
  const nativeActivity = () => adapter.filter((line) => /brick upload|ray binding/.test(line)).length;
  assert.ok(nativeActivity() > 0, "the worker observer has witnessed real GPU ray activity");
  const count = nativeActivity();
  const requests = await page.evaluate(() => window.rayInputHistory.length);
  const before = await lastOwnId(page);
  const drawn = await snapshot(page);
  const lod = page.locator(`${CELL} .mpr-ray-lod`);
  const label = await lod.textContent();
  await page.evaluate(() => { window.holdRayCostReply = true; });
  await zoom.fill("1.5");
  await preview.click();
  await page.waitForFunction(() => Boolean(window.heldRayCostReply));
  await zoom.fill("2");
  await page.evaluate(() => {
    const { worker, receive, data } = window.heldRayCostReply;
    receive.call(worker, new window.MessageEvent("message", { data }));
    window.heldRayCostReply = null;
  });
  assert.equal(await form.getByRole("status").textContent(), "");
  assert.equal(await apply.isEnabled(), false, "a late price cannot restore a superseded proposal");
  await preview.click();
  await summary.filter({ hasText: /Estimated footprint/ }).waitFor();
  const priced = (await summary.textContent()).match(
    /Level (\d+), (\d+) of (\d+) bricks\. Estimated footprint (\d+) bytes: (\d+) bytes for padded cells, (\d+) bytes for indirection\. GPU budget (\d+) bytes, (\d+) used/,
  );
  assert.ok(priced, "the user can read every estimate and budget field");
  const [level, visible, total, footprint, cells, indirection, budget, used] = priced.slice(1).map(Number);
  assert.equal(cells, visible * 524_288, "the signed 16-bit fixture charges padded 64-cubed cells");
  assert.equal(indirection, 4 * total, "indirection covers all bricks at the proposed level");
  assert.equal(footprint, cells + indirection);
  assert.ok(budget > 0 && used <= budget);
  assert.equal(await lastOwnId(page), before, "preview did not receive a draw reply");
  assert.equal(await page.evaluate(() => window.rayInputHistory.length), requests, "preview sent no ray");
  assert.equal(nativeActivity(), count, "preview neither bound volume data nor uploaded any bricks");
  assert.equal((await snapshot(page)).fingerprint, drawn.fingerprint);
  assert.equal(await lod.textContent(), label);
  assert.equal(await apply.isEnabled(), true);
  await preview.focus();
  await page.keyboard.press("Escape");
  assert.equal(await apply.isEnabled(), false);
  await preview.press("Enter");
  await summary.filter({ hasText: /Estimated footprint/ }).waitFor();
  const applyRequestIndex = await page.evaluate(() => window.rayInputHistory.length);
  await apply.click();
  const request = await page.waitForFunction((index) => window.rayInputHistory[index], applyRequestIndex);
  assert.equal((await request.jsonValue()).zoom, 2, "Apply sends the priced zoom");
  const settled = await ownRay(page, before, { zoom: 2 });
  assert.equal(settled.lod.level, level);
  assert.equal(settled.lod.visibleBricks, visible);
  assert.equal(settled.lod.totalBricks, total);
  assertBudget(settled, "applied chunk-cost proposal");
  assert.equal(await apply.isEnabled(), false);
  await page.locator(`${CELL} .mpr-ray-reset`).click();
  await ownRay(page, settled.id, { zoom: 1 });
  await preview.click();
  await summary.filter({ hasText: /Estimated footprint/ }).waitFor();
  const race = await page.evaluate(() => {
    const oldWidth = viewports[0].mprSentWidth;
    const requests = window.rayInputHistory.length;
    document.getElementById("ray-cost-apply").click();
    document.body.style.transition = "none";
    document.body.style.setProperty("--left", "320px");
    window.volumeFlush();
    return { oldWidth, newWidth: viewports[0].mprSentWidth, sent: window.rayInputHistory.slice(requests) };
  });
  assert.notEqual(race.oldWidth, race.newWidth, "the Series panel changed the live extent before its observer");
  assert.equal(race.sent.length, 0, "Apply did not send the zoom at an unpriced extent");
  assert.equal(await apply.isEnabled(), false);
  await page.waitForFunction(() => window.volumeRayCostSettled(viewports[0]));
  await page.evaluate(() => {
    document.body.style.removeProperty("--left");
    window.relayout();
    document.body.style.removeProperty("transition");
  });
  await page.waitForFunction(() => window.volumeRayCostSettled(viewports[0]));
  console.log(`F-123: zoom 2 priced level ${level}, ${visible} of ${total} bricks, ${footprint} bytes. ` +
    "Preview preserved the frame, and Escape and resize discarded the proposal.");
}

async function priceHeldRay(page, ray, label) {
  const form = page.getByRole("group", { name: "Chunk cost" });
  await form.getByRole("spinbutton", { name: "Proposed zoom" }).fill(String(ray.zoom));
  await form.getByRole("button", { name: "Preview" }).click();
  const summary = form.getByRole("status");
  await summary.filter({ hasText: /Estimated footprint/ }).waitFor();
  assert.match(await summary.textContent(), new RegExp(`^Level ${ray.lod.level}, ${ray.totalBricks} of ${ray.lod.totalBricks} bricks`), label);
  await form.getByRole("button", { name: "Cancel" }).click();
  console.log(`F-123 estimate matched ${label}, ${ray.totalBricks} visible bricks`);
}

async function chunkCostCapacity(page, folder) {
  const viewport = page.viewportSize();
  await page.setViewportSize({ width: 1620, height: 950 });
  const large = mkdtempSync(join(folder, "cost-capacity-"));
  for (let index = 0; index < 3; index += 1) {
    writeFileSync(join(large, `6-${index}.dcm`), signedSlice(6, index, 5000, 1450,
      (x, y) => (Math.floor(x / 16) % 2 ? 210 : -110) + (y % 64 < 32 ? 0 : 40)));
  }
  await page.locator("#folder").setInputFiles(large);
  await page.locator("#series-list button", { hasText: "#6" }).first().click();
  await page.waitForFunction(() => viewports[0]?.imageWidth === 5000);
  await mode(page, "ray");
  await page.waitForFunction(() => window.volumeRayCostSettled(viewports[0]));
  const held = await snapshot(page);
  const { zoom: heldZoom, millimetresPerPixel } = await page.evaluate(() => viewports[0].mprRayFacts);
  const form = page.getByRole("group", { name: "Chunk cost" });
  const field = form.getByRole("spinbutton", { name: "Proposed zoom" });
  const preview = form.getByRole("button", { name: "Preview" });
  const apply = form.getByRole("button", { name: "Apply" });
  const summary = form.getByRole("status");
  const estimates = [];
  // The fixture's level-1 columns are approximately 2.4 mm apart. Offer
  // a zoom just finer than that threshold, while the hull still covers
  // many level-0 cells on the physical framebuffer.
  const nearLevelZero = heldZoom * millimetresPerPixel / 2.4;
  for (const scale of [1.01, 1.05, 1.1]) {
    const zoom = nearLevelZero * scale;
    await field.fill(String(zoom));
    await preview.click();
    await summary.filter({ hasText: /Estimated footprint/ }).waitFor();
    const price = (await summary.textContent()).match(
      /Level \d+, (\d+) of \d+ bricks\. Estimated footprint (\d+) bytes:.*GPU budget (\d+) bytes/,
    );
    assert.ok(price, "the user can compare the estimate and GPU budget");
    const [visible, footprint, budget] = price.slice(1).map(Number);
    estimates.push({ zoom, visible, footprint, budget });
    if (footprint > budget) break;
  }
  const priced = estimates.at(-1);
  assert.ok(priced.footprint > priced.budget, `fixture never reached the GPU budget: ${JSON.stringify(estimates)}`);
  console.log(`F-123 pressure case: held zoom ${heldZoom}, ${priced.visible} bricks priced at zoom ${priced.zoom}`);
  let before = await lastOwnId(page);
  for (let attempt = 0; attempt < 2; attempt += 1) {
    const requestIndex = await page.evaluate(() => window.rayInputHistory.length);
    await apply.click();
    const next = await page.waitForFunction((index) => window.rayInputHistory[index], requestIndex, { timeout: 15_000 });
    const request = await next.jsonValue();
    assert.equal(request.zoom, priced.zoom, "the attempted zoom matches the over-capacity estimate");
    const receipt = await page.waitForFunction((id) => window.rayReplies.find((reply) => reply.id === id),
      request.id, { timeout: 30_000 });
    const refused = await receipt.jsonValue();
    assert.ok(["ray-capacity", "ray-pressure"].includes(refused.name), JSON.stringify(refused));
    assert.equal(await page.evaluate(() => viewports[0].mprShownSnap.controls.zoom), heldZoom);
    assert.equal((await snapshot(page)).fingerprint, held.fingerprint);
    assert.equal(await apply.isEnabled(), true, "the same proposal can be retried after a refusal");
    before = refused.id;
  }
  await field.fill("12");
  await preview.click();
  await summary.filter({ hasText: /Estimated footprint/ }).waitFor();
  await apply.click();
  await ownRay(page, before, { zoom: 12 });
  await page.setViewportSize(viewport);
  console.log(`F-123: physical WebGL2 refused and retried ${priced.visible} bricks at zoom ${priced.zoom}, then accepted a smaller footprint`);
}

// F-122, AC3. Set the Depth range directly and return the id of the first
// ray request that carries the value, so a later reply can be matched to it.
async function setDepth(page, value) {
  await page.locator(`${CELL} input.mpr-ray-depth`).evaluate((input, value) => {
    input.value = String(value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  }, value);
  const handle = await page.waitForFunction((value) => {
    const request = window.rayInputs[0];
    return request && Math.abs((request.depth ?? Number.NaN) - value) < 1e-6 ? request.id : false;
  }, value);
  return handle.jsonValue();
}

// The first complete reply for a request id or any later progressive
// advance of the same band.
async function bandRay(page, requestId) {
  const handle = await page.waitForFunction((id) => window.rayReplies.find((reply) =>
    reply.kind === "rayFacts" && reply.id >= id && reply.id < 100_000 &&
    reply.residentBricks === reply.totalBricks), requestId);
  return handle.jsonValue();
}

async function ownRay(page, after, fields) {
  const handle = await page.waitForFunction(([id, fields]) => window.rayReplies.find((reply) =>
    reply.kind === "rayFacts" && reply.id > id && reply.id < 100_000 &&
    reply.residentBricks === reply.totalBricks &&
    Object.entries(fields).every(([key, value]) => reply[key] === value)), [after, fields]);
  return handle.jsonValue();
}

async function ownRefusal(page, after) {
  const handle = await page.waitForFunction((id) => window.rayReplies.find((reply) =>
    reply.ok === false && reply.id > id && reply.id < 100_000), after);
  return handle.jsonValue();
}

function lastOwnId(page) {
  return page.evaluate(() => Math.max(0, ...window.rayReplies.map((reply) => reply.id).filter((id) => id < 100_000)));
}

// F-120, AC11 to AC13, with F-121's adaptive level and F-122's atlas. A
// source whose level-zero grid exceeds the admitted cells opens at its full
// view, where F-121 selects a coarse level whose bricks fit. Zoom 2 selects
// level 0 for the sweep. Reset view returns to the coarse full view, and back
// to zoom 2 restores the same level-0 frame. A sweep across the source uploads
// each brick that enters. A full bank evicts the least-recently-used unpinned
// cells, so returning to the start reuses what the bank kept and re-uploads
// what it evicted. A late refusal of a camera that changed the bound set keeps
// the held frame, and the next camera draws.
async function rayCulling(page, folder, adapter, tier, slots, capacity) {
  const brickColumns = Math.min(32, slots + 1);
  const brickRows = Math.ceil((slots + 1) / brickColumns);
  // F-121. The full view must select a coarse level so the first entry
  // draws it, and the level-zero grid must exceed the slots so the sweep
  // releases bricks. Level 1 is the coarsest the fit scale can reach when
  // the source is at least twice the 580-pixel canvas minimum wide, so
  // 1200 voxels keep a 14-slot tier on level 1 while leaving a grid above
  // its slots.
  const width = Math.max((brickColumns - 1) * 64 + 1, 1200);
  // A one-row tier would otherwise give a one-voxel-high source, which the
  // 72-pixel snapshot downsample cannot see. Forty voxels still lie in the
  // single level-zero brick row, and give the coarse and zoom-2 frames
  // different vertical coverage.
  const height = Math.max((brickRows - 1) * 64 + 1, 40);
  const grid = Math.ceil(width / 64) * Math.ceil(height / 64);
  const large = mkdtempSync(join(folder, "culling-"));
  for (let index = 0; index < 3; index += 1) {
    // Stripes 16 columns wide, so every pan of more than a pixel moves an
    // edge, and the held-frame check after a refusal can see a change.
    const stripes = (x, y) => (Math.floor(x / 16) % 2 ? 210 : -110) + (y % 64 < 32 ? 0 : 40);
    writeFileSync(join(large, `3-${index}.dcm`), signedSlice(3, index, width, height, stripes));
  }
  await page.locator("#folder").setInputFiles(large);
  await page.locator("#series-list button", { hasText: "#3" }).first().click();
  await page.waitForFunction((columns) => viewports[0]?.imageWidth === columns, width);
  const before = await lastOwnId(page);
  await mode(page, "ray");
  // F-121. The full view selects a coarse level whose bricks fit the slots,
  // so the first entry draws it instead of retrying at zoom 2, 4 and 8.
  const first = await ownRay(page, before, { zoom: 1 });
  assert.equal(first.lod?.state, "available", JSON.stringify(first.lod));
  assert.ok(first.lod.level > 0, `the full view selects a coarse level ${JSON.stringify(first.lod)}`);
  assert.equal(first.residentBricks, first.totalBricks, JSON.stringify(first));
  assert.ok(first.totalBricks <= slots, JSON.stringify([first.totalBricks, slots]));
  assertBudget(first, "coarse full view");
  const lod = page.locator(`${CELL} .mpr-ray-lod`);
  assert.equal(await lod.textContent(),
    `Level ${first.lod.level}, ${first.lod.visibleBricks}/${first.lod.totalBricks} bricks`);
  assert.match(await lod.getAttribute("title"),
    new RegExp(`Drawing level ${first.lod.level}, ${first.residentBricks} of ${first.totalBricks} bricks bound`));
  const coarseFrame = await snapshot(page, undefined, undefined, CANVAS, { minimumId: first.id });
  const cost = page.getByRole("group", { name: "Chunk cost" });
  await cost.getByRole("spinbutton", { name: "Proposed zoom" }).fill(String(first.zoom));
  const lastDraw = await lastOwnId(page);
  const rayActivity = () => adapter.filter((line) => /brick upload|ray binding/.test(line)).length;
  const beforeCost = rayActivity();
  await cost.getByRole("button", { name: "Preview" }).click();
  const summary = cost.getByRole("status");
  await summary.filter({ hasText: /Estimated footprint/ }).waitFor();
  assert.match(await summary.textContent(), new RegExp(`^Level ${first.lod.level},`),
    "the estimate selects the same coarse level as the held ray");
  assert.equal(rayActivity(), beforeCost, "pricing a coarse view performs no GPU binding or upload");
  assert.equal(await lastOwnId(page), lastDraw, "pricing a coarse view leaves the committed camera alone");
  await cost.getByRole("button", { name: "Cancel" }).click();
  assert.equal(await cost.getByRole("button", { name: "Apply" }).isEnabled(), false);
  // Zoom 4 selects level 0, the grid the sweep and the F-296 margin case
  // below are written for.
  await page.evaluate(() => window.volumeSetRayControls(viewports[0], { panXmm: 0, zoom: 4 }));
  let opened;
  try {
    opened = await ownRay(page, first.id, { panXmm: 0, zoom: 4 });
  } catch (error) {
    const state = await page.evaluate(() => ({
      status: document.getElementById("status")?.textContent,
      mode: viewports[0]?.mprMode, controls: viewports[0]?.mprRayControls,
      facts: viewports[0]?.mprRayFacts, replies: window.rayReplies.slice(-4),
      trace: window.volumeTrace.slice(-24),
    }));
    throw new Error(`zoom 4 did not draw level 0: ${JSON.stringify(state)}`, { cause: error });
  }
  assert.equal(opened.lod?.state, "available", JSON.stringify(opened.lod));
  assert.equal(opened.lod.level, 0, JSON.stringify(opened.lod));
  assert.ok(opened.totalBricks <= capacity && opened.totalBricks < grid, JSON.stringify(opened));
  assertBudget(opened, "level-0 zoom");
  const openedFrame = await snapshot(page, coarseFrame.fingerprint, undefined, CANVAS, { minimumId: opened.id });
  // Reset view returns to the full view and its coarse level.
  await page.getByRole("button", { name: "Reset view" }).click();
  const reset = await ownRay(page, opened.id, { zoom: 1 });
  assert.ok(reset.lod?.level > opened.lod.level,
    `the full view selects a coarser level ${JSON.stringify([opened.lod, reset.lod])}`);
  assert.equal(reset.residentBricks, reset.totalBricks, JSON.stringify(reset));
  assertBudget(reset, "reset full view");
  assert.equal(await lod.textContent(),
    `Level ${reset.lod.level}, ${reset.lod.visibleBricks}/${reset.lod.totalBricks} bricks`);
  assert.match(await lod.getAttribute("title"),
    new RegExp(`Drawing level ${reset.lod.level}, ${reset.residentBricks} of ${reset.totalBricks} bricks bound`));
  const resetFrame = await snapshot(page, undefined, coarseFrame.fingerprint, CANVAS, { minimumId: reset.id });
  assert.equal(resetFrame.fingerprint, coarseFrame.fingerprint,
    "the reset view redraws the same coarse frame");
  // Column spacing is 1.2 mm, so the source is `width * 1.2` mm wide.
  const millimetres = width * 1.2;
  // Back to zoom 4 restores the level-0 frame before the sweep.
  await page.evaluate(() => window.volumeSetRayControls(viewports[0], { panXmm: 0, zoom: 4 }));
  let applied = await ownRay(page, reset.id, { panXmm: 0, zoom: 4 });
  assert.equal((await snapshot(page, undefined, openedFrame.fingerprint, CANVAS, { minimumId: applied.id })).fingerprint,
    openedFrame.fingerprint, "returning to zoom 4 restores the level-0 frame");
  for (const fraction of [-0.45, -0.3, -0.15, 0.15, 0.3, 0.45]) {
    await page.evaluate((pan) => window.volumeSetRayControls(viewports[0], { panXmm: pan, zoom: viewports[0].mprRayFacts.zoom }), fraction * millimetres);
    applied = await ownRay(page, Math.max(applied.id, reset.id), { panXmm: fraction * millimetres });
    assertBudget(applied, `pan ${fraction}`);
  }
  assert.ok(applied.brickUploads >= opened.brickUploads,
    `the sweep uploads only newly visible cells ${JSON.stringify(applied)}`);
  await page.evaluate(() => window.volumeSetRayControls(viewports[0], { panXmm: 0 }));
  const back = await ownRay(page, applied.id, { panXmm: 0 });
  assertBudget(back, "return pan");
  console.log(`Series #3 peak ${back.peakBytes} of ${back.budgetBytes} bytes with ${back.usedBytes} charged`);
  assert.equal(back.totalBricks, opened.totalBricks);
  assert.ok(back.brickUploads >= applied.brickUploads,
    `returning never loses an upload ${JSON.stringify(back)}`);
  if (tier === "A") {
    // The tier A bank holds every brick of this grid, so the return reuses.
    assert.equal(back.brickUploads, applied.brickUploads,
      `returning reuses the retained cells without an upload ${JSON.stringify(back)}`);
  }
  // D3, review pass 1: refuse the presentation of a camera whose bound set
  // differs from the held one.
  const held = await snapshot(page);
  await page.evaluate(() => new Promise((resolve, reject) => {
    const channel = new window.BroadcastChannel("ocelli-f255-resize-control");
    const timeout = setTimeout(() => { channel.close(); reject(new Error("the volume worker did not arm a refusal")); }, 10_000);
    channel.onmessage = ({ data }) => {
      if (data !== "armed") return;
      clearTimeout(timeout);
      channel.close();
      resolve();
    };
    channel.postMessage({ kind: "refuse resize", count: 1 });
  }));
  await page.evaluate((pan) => window.volumeSetRayControls(viewports[0], { panXmm: pan }), 0.3 * millimetres);
  const refused = await ownRefusal(page, back.id);
  assert.equal(refused.name, tier === "A" ? "ray-not-presented" : "graph-refused", JSON.stringify(refused));
  await page.evaluate(() => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve))));
  await snapshot(page, undefined, held.fingerprint);
  // The refused present left the old bitmap, which proves nothing about the
  // binding. An appearance change redraws the held camera with whatever is
  // bound, so Ramp then Flat must give back exactly the held frame.
  for (const preset of ["ramp", "flat"]) {
    await page.evaluate((value) => {
      window.volumeSendRayAppearance(viewports[0], { kind: "opacity", preset: value });
    }, preset);
    await page.waitForFunction(() => !viewports[0].mprRayAppearanceFlight);
  }
  await snapshot(page, undefined, held.fingerprint);
  await page.evaluate((pan) => window.volumeSetRayControls(viewports[0], { panXmm: pan }), 0.15 * millimetres);
  const next = await ownRay(page, refused.id, { panXmm: 0.15 * millimetres });
  assert.ok(next.totalBricks <= capacity, JSON.stringify(next));
  await snapshot(page, held.fingerprint);
  // F-296. An unlit view binds only the bricks whose cells are in view.
  // A pan puts the hull's right edge one voxel short of a brick face, at
  // index `64 k - 1`, outside that brick's cells and inside its one-cell
  // gradient margin. Column spacing is 1.2 mm and the hull reaches
  // `(width - 1) * mm / 2` either side of the panned centre. Turning diffuse
  // on rebinds the held camera with the margin, so the same camera then
  // binds brick column k in each brick row as well.
  const reach = (next.width - 1) * next.millimetresPerPixel / 2 / 1.2;
  const k = Math.ceil(((width - 1) / 2 + reach) / 64);
  const edgePan = 1.2 * (64 * k - 1 - (width - 1) / 2 - reach);
  await page.evaluate((pan) => window.volumeSetRayControls(viewports[0], { panXmm: pan }), edgePan);
  const unlit = await ownRay(page, next.id, { panXmm: edgePan });
  const shade = async (ambient, diffuse) => {
    await page.evaluate(([a, d]) => {
      window.volumeSendRayAppearance(viewports[0], { kind: "shade", ambient: a, diffuse: d });
    }, [ambient, diffuse]);
    await page.waitForFunction((d) => !viewports[0].mprRayAppearanceFlight &&
      viewports[0].mprRayAppearance?.diffuse === d, diffuse);
  };
  await shade(0.5, 0.5);
  await page.evaluate((pan) => window.volumeSetRayControls(viewports[0], { panXmm: pan }), edgePan - 12);
  const aside = await ownRay(page, unlit.id, { panXmm: edgePan - 12 });
  await page.evaluate((pan) => window.volumeSetRayControls(viewports[0], { panXmm: pan }), edgePan);
  const lit = await ownRay(page, aside.id, { panXmm: edgePan });
  assert.equal(lit.totalBricks, unlit.totalBricks + brickRows,
    `the gradient margin binds brick column ${k} ${JSON.stringify([unlit.totalBricks, lit.totalBricks])}`);
  await priceHeldRay(page, lit, "gradient margin");
  await shade(1, 0);
  console.log(`A ${grid}-brick level-0 grid drew level ${first.lod.level} with ${first.totalBricks} bricks at the full view, zoom ${opened.zoom} drew level 0 with ${opened.totalBricks} in view under the ${capacity}-cell atlas, the reset redrew the coarse level, a pan reused retained cells, and a refused rebind kept the frame`);
}

async function remoteRayState(page) {
  const accepted = await page.waitForFunction(() => {
    const view = viewports[0];
    const owner = remoteOwnerAt(view);
    if (!owner || !view.remoteDisplayed || owner.publishedFrame !== owner.frame || owner.frameFailed) return null;
    const { studyUid, seriesUid, instanceUid } = owner.identity;
    return { identity: [studyUid, seriesUid, instanceUid, owner.frame],
      ownership: [owner.spawn, owner.epoch, owner.loadToken],
      sameVolumeSource: Boolean(view.mprRemote?.shown && view.mprRemote.source === owner.volumeSource) };
  });
  return accepted.jsonValue();
}

async function remoteRay(binary, browser, folder, forceWebGl, named) {
  const upstream = "http://127.0.0.1:8401/dicom-web";
  const study = "2.25.25500";
  const series = "2.25.25501";
  const studiesUrl = `${upstream}/studies`;
  const seriesUrl = `${studiesUrl}/${study}/series`;
  const instancesUrl = `${seriesUrl}/${series}/instances`;
  const selected = `${series}.1`;
  const server = await startViewer(binary, {
    OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream,
    OCELLI_VIEWER_WADO_URI_URL: `${upstream}/wado`,
  });
  let release;
  let started;
  const held = new Promise((resolve) => { release = resolve; });
  const staging = new Promise((resolve) => { started = resolve; });
  let page, adapter;
  try {
    ({ page, adapter } = await setup(browser, server.url, folder, forceWebGl, false, named));
    await page.route(`${upstream}/**`, async (route) => {
      const url = new URL(route.request().url());
      const path = url.origin + url.pathname;
      const headers = { "access-control-allow-origin": new URL(server.url).origin };
      const ui = (value) => ({ vr: "UI", Value: [value] });
      const json = (rows) => route.fulfill({ headers, contentType: "application/dicom+json", json: rows });
      if (path === studiesUrl) return json([{ "0020000D": ui(study) }]);
      if (path === seriesUrl) return json([{ "0020000D": ui(study), "0020000E": ui(series) }]);
      if (path === instancesUrl) {
        const offset = Number(url.searchParams.get("offset") || 0);
        return json(Array.from({ length: Math.max(0, 8 - offset) }, (_, position) => ({
          "0020000D": ui(study), "0020000E": ui(series), "00080018": ui(`${series}.${offset + position + 1}`),
        })));
      }
      const prefix = `${instancesUrl}/${series}.`;
      const index = Number(path.slice(prefix.length)) - 1;
      if (!path.startsWith(prefix) || !Number.isInteger(index) || index < 0 || index >= 8) {
        return route.fulfill({ headers, status: 404 });
      }
      if (index !== 0) { started(); await held; }
      const boundary = "ocelli-ray-fixture";
      const part = signedSlice(1, index, 65, 40);
      const body = Buffer.concat([
        Buffer.from(`--${boundary}\r\nContent-Type: application/dicom\r\nContent-Location: ${path}\r\nContent-Length: ${part.length}\r\n\r\n`),
        part, Buffer.from(`\r\n--${boundary}--\r\n`),
      ]);
      return route.fulfill({ headers, contentType: `multipart/related; type="application/dicom"; boundary=${boundary}`, body });
    });
    await page.locator("#source-dicomweb").click();
    for (const identity of [study, series, selected]) await page.locator("#remote-list button", { hasText: identity }).click();
    await page.waitForFunction(() => document.getElementById("remote-state")?.textContent.startsWith("The remote instance is fetched and validated."));
    await page.locator("#remote-display").click();
    const acquired = page.locator(`${CELL} .remote-wrap`);
    await acquired.waitFor();
    const before = named && await remoteRayState(page);
    const acquiredCanvas = `${CELL} .remote-wrap canvas`;
    const beforePixels = named && await snapshot(page, undefined, undefined, acquiredCanvas);
    if (named) await named.reachRemote(page, server.url);
    await mode(page, "ray");
    await Promise.race([staging, new Promise((_, reject) => {
      AbortSignal.timeout(30_000).addEventListener("abort", () => reject(new Error("the ray did not request remaining remote instances")), { once: true });
    })]);
    assert.equal(await acquired.isVisible(), true);
    assert.equal(await page.locator(CANVAS).isVisible(), false);
    const heldState = named && await remoteRayState(page);
    const heldPixels = named && await snapshot(page, undefined, beforePixels.fingerprint, acquiredCanvas);
    release();
    const applied = await waitRay(page, 0);
    assert.equal(applied.totalBricks, 2);
    const painted = named ? await snapshot(page, undefined, undefined, CANVAS, { minimumId: applied.id })
      : await snapshot(page);
    assert.equal(await acquired.isVisible(), false);
    const ray = named && await remoteRayState(page);
    const witnessedProvider = named && await addressedRayProvider(page, painted);
    await mode(page, "stack");
    await acquired.waitFor();
    assert.equal(await page.locator(CANVAS).isVisible(), false);
    if (named) {
      const restored = await remoteRayState(page);
      const restoredPixels = await snapshot(page, undefined, beforePixels.fingerprint, acquiredCanvas);
      await named.settleRemote({ before, held: heldState, ray, restored, beforePixels, heldPixels, restoredPixels,
        painted, ...witnessedProvider, adapter }, server.url);
    }
    console.log("A bounded remote ray took the surface after presentation and returned to its acquired source");
  } finally {
    release?.();
    if (page) await page.close();
    await stopByPid(server.pid);
  }
}

async function main() {
  const expected = process.env.OCELLI_F255_TIER;
  const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  const hosted = process.env.OCELLI_F262_HOSTED_RAY_CPU;
  if (hosted !== undefined) assert(hosted === "1" && runId, "hosted CPU ray requires its bound named invocation");
  if (runId) assert(process.env.F255_VIEWER_BINARY && process.argv.length === 2 && !expected,
    "named ray receipt needs the pinned release and unforced registered invocation");
  const { chromium } = await loadPlaywright();
  const binary = process.env.F255_VIEWER_BINARY ?? await ensureViewerBinary("release", true);
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f255-ray-"));
  const server = await startViewer(binary);
  const webgl = [
    "--use-gl=angle", process.platform === "darwin" ? "--use-angle=metal" : "--use-angle=vulkan",
    "--ignore-gpu-blocklist",
  ];
  const forceWebGl = expected === "B";
  try {
    let named;
    if (runId) {
      const { createVolumeRayObserver } = await import("./volume-ray-case-receipts.mjs");
      const { observeImagesControl } = await import("./rendered-workflows.mjs");
      const assets = JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
      named = await createVolumeRayObserver({ runId, binary, viewerUrl: server.url, assets, observeControl: observeImagesControl });
    }
    writeFixture(folder);
    // Chrome stable keeps a physical WebGPU adapter when only WebGPU and
    // WebGL are disabled. `--disable-3d-apis` with `--disable-gpu`, the pair
    // metadata.mjs uses, leaves no WebGPU adapter and no WebGL for Tier C.
    const cpu = await launchChromium(chromium,
      EQUIPPED ? ["--disable-3d-apis", "--disable-gpu"] : TIER_C_ARGS);
    if (EQUIPPED) console.log(`Tier C browser ${cpu.version()} (approved stable channel)`);
    try {
      const { page, adapter } = await setup(cpu, server.url, folder);
      await mode(page, "ray");
      await refusal(page, "tier-c-unavailable");
      assert.equal(await page.locator(APPEARANCE).isVisible(), false);
      assert.equal(await page.getByRole("group", { name: "Chunk cost" }).isVisible(), false);
      assert.ok(adapter.length > 0, "the worker installed the adapter observation");
      assert.equal(observedTier(adapter), "C", JSON.stringify(adapter));
      console.log("Tier C refused 3D and kept the acquired display");
    } finally {
      await cpu.close();
    }
    if (hosted) {
      await named.finishUnmeasured({ hostedCpu: true });
      return;
    }
    // The equipped stable build reaches its real adapter with default flags.
    // Forcing Vulkan ANGLE there leaves the worker without a WebGPU device.
    // Tier B keeps the WebGL2 ANGLE flags and the worker's navigator.gpu
    // override, as the existing suite does.
    const gpuArgs = EQUIPPED && !forceWebGl ? [] : (forceWebGl ? webgl : GPU_ARGS);
    const gpu = await launchChromium(chromium, gpuArgs);
    if (EQUIPPED) console.log(`GPU browser ${gpu.version()} (approved stable channel)`);
    try {
      if (process.argv.includes("--appearance-peer-rollback")) {
        assert.equal(expected, "B", "the shared publication check needs physical WebGL2");
        await appearancePeerRollback(gpu, server.url, folder);
        return;
      }
      if (process.argv.includes("--appearance-source-replacement")) {
        assert.ok(expected === "A" || expected === "B", "select an explicit physical replacement tier");
        await appearanceSeriesReplacement(gpu, server.url, expected);
        return;
      }
      if (process.argv.includes("--appearance-latency")) {
        assert.ok(expected === "A" || expected === "B", "select an explicit physical timing tier");
        await appearanceLatency(gpu, server.url, folder, forceWebGl, expected);
        return;
      }
      const { page, adapter, errors } = await setup(gpu, server.url, folder, forceWebGl, true, named);
      await mode(page, "axial");
      try {
        await page.waitForFunction(() => window.planeReady === true ||
          window.volumeTrace.some(([direction, kind, , ok]) => direction === "in" && (kind === "trap" || ok === false)));
        assert.equal(await page.evaluate(() => window.planeReady), true);
      } catch (error) {
        const trace = await page.evaluate(() => window.volumeTrace.slice(-20));
        throw new Error(`volume startup: ${JSON.stringify({ adapter, errors, trace })}`, { cause: error });
      }
      const tier = observedTier(adapter);
      if (expected) assert.equal(tier, expected, JSON.stringify(adapter));
      if (!expected && tier === "C") {
        console.log("No qualifying GPU tier was requested. Tier C evidence acquired independently.");
        await named?.finishUnmeasured();
        return;
      }
      if (process.argv.includes("--prefetch-only")) {
        await rayPrefetch(page, gpu, server.url, folder, forceWebGl, expected ?? tier);
        return;
      }
      if (process.argv.includes("--chunk-cost-only")) {
        await mode(page, "ray");
        await waitRay(page, 0);
        await chunkCostProposal(page, adapter);
        return;
      }
      if (process.argv.includes("--chunk-cost-level")) {
        await mode(page, "stack");
        await rayAdmission(page, folder, adapter, expected ?? tier);
        return;
      }
      await mode(page, "stack");
      const applied = await orbitPanZoom(page, adapter, expected ?? tier, named);
      await appearanceTransfer(page, applied, named, adapter);
      await appearanceShade(page, applied, named, adapter);
      await appearanceClipRefusal(page, applied, named, adapter);
      if (named) await appearanceDiffuse(page, named, adapter);
      await appearanceLifecycle(page, adapter, tier, applied);
      await appearanceSeriesReplacement(gpu, server.url, tier);
      if (process.argv.includes("--appearance-only")) {
        await sourceChangeDuringDraw(page);
        return;
      }
      await rayResizeRollback(page, adapter, tier);
      if (tier === "B") {
        await appearancePeerRollback(gpu, server.url, folder);
        for (const repeat of ["camera", "resize"]) {
          const trial = await setup(gpu, server.url, folder, forceWebGl, true);
          try {
            await mode(trial.page, "ray");
            await waitRay(trial.page, 0);
            await rayResizeRollback(trial.page, trial.adapter, tier, repeat);
          } finally {
            await trial.page.close();
          }
        }
      }
      await rayDepth(page);
      await chunkCostProposal(page, adapter);
      console.log(`Applied orbit, pan, zoom, Depth and reset with physical pixels (${expected ?? tier})`);
      await sourceChangeDuringDraw(page);
      await mode(page, "stack");
      await rayAdmission(page, folder, adapter, expected ?? tier);
      await rayPrefetch(page, gpu, server.url, folder, forceWebGl, expected ?? tier);
      await remoteRay(binary, gpu, folder, forceWebGl, named);
      await named?.finish();
      if (process.argv.includes("--latency")) {
        const samples = [];
        for (let repetition = 0; repetition < 5; repetition += 1) {
          const warm = await setup(gpu, server.url, folder, forceWebGl);
          try {
            await mode(warm.page, "ray");
            let applied = await waitRay(warm.page, 0);
            const uploads = applied.brickUploads;
            for (let step = 0; step < 20; step += 1) {
              await drag(warm.page, 7, 1);
              const next = await waitRay(warm.page, applied.id, true, applied.azimuthDeg);
              assert.equal(next.brickUploads, uploads);
              assert.equal(next.submissions, applied.submissions + 1);
              samples.push(next.elapsedMs);
              applied = next;
            }
          } finally {
            await warm.page.close();
          }
        }
        console.log(JSON.stringify({ tier: expected ?? tier, medianMs: median(samples), samples }));
      }
    } finally {
      await gpu.close();
    }
  } finally {
    await stopByPid(server.pid);
    rmSync(folder, { recursive: true, force: true });
  }
}

export { drag, mode, observedTier, setup, writeFixture };

if (isEntryPoint(import.meta.url)) await main();
