// F-254's settled local pair and its synthetic PS3.3 C.7.6.2.1.1 geometry.
// Run from the repository with the release volume package and viewer assets.
// Pass --tier-c for the independent unavailable control. --direct-local
// selects the folder overlay. --direct-remote selects a detached DICOMweb
// overlay in a single cell and also checks the public scalar probe.
// --terminal-fault selects real destruction in A or WebGL2 loss in B.
// --all-probes, --absent-overlay, --independent-voi and --rotated select
// extra detached folder observations. --refusals and --lifetime select public
// two-cell ownership and refusal controls.
/* global openIds, remoteOwner, remoteStagedMeta, requestAnimationFrame, volumeFusionCurrent, volumeFusionSource, volumeWorker */
import { viewerAction } from "./viewer-tool.mjs";
import assert from "node:assert/strict";
import { newRemoteObservationPage } from "./dicomweb.mjs";
import { Buffer } from "node:buffer";
import { existsSync, mkdtempSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { isEntryPoint, repoPath } from "../../../../tools/bench/src/paths.mjs";
import { ensureViewerBinary, longEl, shortEl, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { GPU_ARGS, GPU_COUNT_WRAP, TIER_C_ARGS } from "./gpu_env.mjs";
import { choosePicker } from "./select-picker.mjs";
import { createFusionReceipt } from "./fusion-case-receipts.mjs";

const STUDY = "2.25.25400";
const FRAME = "1.2.3";
const REMOTE = "http://127.0.0.1:8401/dicom-web";
const BASE = { number: 1, modality: "CT", sopClass: "1.2.840.10008.5.1.4.1.1.2",
  gap: 2, spacing: "0.5\\1.0", centre: "2", values: [[5, 5, 5, 5], [1, 1, 3, 4],
    [5, 5, 5, 5], [5, 5, 5, 5], [5, 5, 5, 5], [5, 5, 5, 5]] };
const FRONT = { number: 2, modality: "PT", sopClass: "1.2.840.10008.5.1.4.1.1.128",
  gap: 4, spacing: "1.0\\2.0", centre: "35", values: [[10, 20, 30, 40],
    [50, 60, 70, 80], [90, 100, 110, 120]] };

function padded(value, pad = " ") {
  return Buffer.from(value.length % 2 === 0 ? value : value + pad, "ascii");
}

function word(value) {
  const bytes = Buffer.alloc(2);
  bytes.writeUInt16LE(value);
  return bytes;
}

function fusionSlice(series, index, unexpectedUid, bits = 8) {
  const stored = bits === 16 ? Buffer.concat(series.values[index].map(word)) : Buffer.from(series.values[index]);
  const seriesUid = `${STUDY}.${series.number}`;
  const sopUid = unexpectedUid ?? `${seriesUid}.${index + 1}`;
  const ui = (value) => padded(value, "\0");
  const info = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", ui(series.sopClass)),
    shortEl(0x0002, 0x0003, "UI", ui(sopUid)),
    shortEl(0x0002, 0x0010, "UI", ui("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", ui("2.25.25401")),
  ]);
  const groupLength = Buffer.alloc(4);
  groupLength.writeUInt32LE(info.length);
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(0x0002, 0x0000, "UL", groupLength), info,
    shortEl(0x0008, 0x0016, "UI", ui(series.sopClass)),
    shortEl(0x0008, 0x0018, "UI", ui(sopUid)),
    shortEl(0x0008, 0x0060, "CS", padded(series.modality)),
    shortEl(0x0018, 0x0050, "DS", padded(String(series.gap))),
    // A deliberate decoy. Projected Image Position sets the slice gap.
    shortEl(0x0018, 0x0088, "DS", padded("5.0")),
    shortEl(0x0020, 0x000d, "UI", ui(STUDY)),
    shortEl(0x0020, 0x000e, "UI", ui(seriesUid)),
    shortEl(0x0020, 0x0011, "IS", padded(String(series.number))),
    shortEl(0x0020, 0x0013, "IS", padded(String(index + 1))),
    shortEl(0x0020, 0x0032, "DS", padded(`0\\0\\${index * series.gap}`)),
    shortEl(0x0020, 0x0037, "DS", padded(series.orientation ?? "1\\0\\0\\0\\1\\0")),
    shortEl(0x0020, 0x0052, "UI", ui(series.frameOfReference ?? FRAME)),
    shortEl(0x0028, 0x0002, "US", word(1)),
    shortEl(0x0028, 0x0004, "CS", padded("MONOCHROME2")),
    shortEl(0x0028, 0x0010, "US", word(2)),
    shortEl(0x0028, 0x0011, "US", word(2)),
    shortEl(0x0028, 0x0030, "DS", padded(series.spacing)),
    shortEl(0x0028, 0x0100, "US", word(bits)),
    shortEl(0x0028, 0x0101, "US", word(bits)),
    shortEl(0x0028, 0x0102, "US", word(bits - 1)),
    shortEl(0x0028, 0x0103, "US", word(0)),
    shortEl(0x0028, 0x1050, "DS", padded(series.centre)),
    shortEl(0x0028, 0x1051, "DS", padded("2")),
    shortEl(0x0028, 0x1052, "DS", padded("0")),
    shortEl(0x0028, 0x1053, "DS", padded("1")),
    shortEl(0x0028, 0x1056, "CS", padded("LINEAR")),
    longEl(0x7fe0, 0x0010, bits === 16 ? "OW" : "OB", stored),
  ]);
}

export function writeFusionFolder(folder, includeLocalOverlay = true, includeMismatch = false, bits = 8, rotated = false) {
  const seriesList = includeLocalOverlay ? [BASE, FRONT] : [BASE];
  if (includeMismatch) seriesList.push({ ...FRONT, number: 3, frameOfReference: "1.2.4" });
  for (const entry of seriesList) {
    // Rotating both source grids preserves their patient-space overlap.
    const series = rotated ? { ...entry, orientation: "0\\1\\0\\-1\\0\\0" } : entry;
    series.values.forEach((_, index) => {
      writeFileSync(join(folder, `${series.number}-${index}.dcm`), fusionSlice(series, index, undefined, bits));
    });
  }
}

async function routeRemoteSeries(page, origin, sources) {
  const studies = `${REMOTE}/studies`;
  const series = `${studies}/${STUDY}/series`;
  const fixtures = sources.map((source) => {
    const seriesUid = `${STUDY}.${source.number}`;
    const instances = `${series}/${seriesUid}/instances`;
    const order = [2, 0, 1, ...source.values.slice(3).map((_, index) => index + 3)];
    const members = order.map((index) => ({ index, uid: `${seriesUid}.${index + 1}` }));
    const fixture = { source, seriesUid, instances, members, selected: `${seriesUid}.2`, requests: [], offsets: [],
      uids: members.map(({ uid }) => uid).sort(), mismatch: false };
    return fixture;
  });
  await page.route(`${REMOTE}/**`, async (route) => {
    const { origin: source, pathname, searchParams } = new URL(route.request().url());
    const path = source + pathname;
    const headers = { "access-control-allow-origin": origin };
    const ui = (value) => ({ vr: "UI", Value: [value] });
    const json = (rows) => route.fulfill({ headers, contentType: "application/dicom+json", json: rows });
    if (path === studies) return json([{ "0020000D": ui(STUDY) }]);
    if (path === series) return json(fixtures.map(({ seriesUid }) => ({ "0020000D": ui(STUDY), "0020000E": ui(seriesUid) })));
    const fixture = fixtures.find(({ instances }) => path === instances || path.startsWith(instances + "/"));
    if (!fixture) return route.fulfill({ headers, status: 404 });
    const { source: selectedSource, seriesUid, instances, members, requests, offsets, selected, mismatch } = fixture;
    if (path === instances) {
      const offset = Number(searchParams.get("offset") || 0);
      if (searchParams.has("offset")) offsets.push(offset);
      return json(members.slice(offset).map(({ uid }) => ({
        "0020000D": ui(STUDY), "0020000E": ui(seriesUid), "00080018": ui(uid),
      })));
    }
    const member = members.find(({ uid }) => path === `${instances}/${uid}`);
    if (!member) return route.fulfill({ headers, status: 404 });
    requests.push(member.uid);
    // The panel selects z=4. The detached residency's physical first
    // slice at z=0 contributes the window of 35 used by the fused drawing.
    const badUid = mismatch && member.index === 2 ? `${seriesUid}.987` : undefined;
    const part10 = fusionSlice(selectedSource === FRONT && member.uid === selected ? { ...FRONT, centre: "73" } : selectedSource,
      member.index, badUid);
    const boundary = "fusion-overlay-boundary";
    const body = Buffer.concat([
      Buffer.from(`--${boundary}\r\nContent-Type: application/dicom\r\nContent-Location: ${path}\r\nContent-Length: ${part10.length}\r\n\r\n`),
      part10, Buffer.from(`\r\n--${boundary}--\r\n`),
    ]);
    return route.fulfill({ headers, contentType: `multipart/related; type="application/dicom"; boundary=${boundary}`, body });
  });
  return new Map(fixtures.map((fixture) => [fixture.source, fixture]));
}

async function selectRemote(page, fixture) {
  if (!await page.locator("#remote").isVisible()) await page.locator("#source-dicomweb").click();
  const back = page.getByRole("button", { name: "Back to studies", exact: true });
  if (await back.count()) await back.click();
  const list = page.locator("#remote-list");
  for (const name of [STUDY, fixture.seriesUid, fixture.selected]) {
    await list.getByRole("button", { name, exact: true }).click();
  }
  await page.locator("#remote-fusion").waitFor({ state: "visible" });
}

const traceVolume = () => {
  window.__fusionTrace = [];
  const NativeWorker = window.Worker;
  window.Worker = class extends NativeWorker {
    constructor(url, options) {
      super(url, options);
      this.volume = String(url).endsWith("/volume-worker.js");
      if (this.volume) this.addEventListener("message", (event) => {
        const { data } = event;
        if (window.__holdNextFusionFacts && data.kind === "fusionFacts" && data.ok === true) {
          window.__holdNextFusionFacts = false;
          window.__heldFusionFacts = { worker: this, data };
          event.stopImmediatePropagation();
          return;
        }
        window.__fusionTrace.push({ direction: "in", data });
      });
    }

    terminate() {
      super.terminate();
      if (this.volume) this.fusionTerminated = true;
    }

    postMessage(message, transfer) {
      if (this.volume) {
        if (message.kind === "fusion" && message.extent && window.__fusionNextExtent) {
          message = { ...message, extent: window.__fusionNextExtent };
        }
        const data = { ...message };
        delete data.buffer;
        delete data.canvas;
        window.__fusionTrace.push({ direction: "out", data });
      }
      return super.postMessage(message, transfer);
    }
  };
};

const cellAt = (page, cell) => page.locator(`.cell[data-cell="${cell}"]`);

export async function selectSeries(page, cell, number) {
  await cellAt(page, cell).click({ position: { x: 5, y: 5 } });
  await page.locator("#series-list button", { hasText: `#${number}` }).click();
  await page.waitForFunction(([index, series]) => Number(viewports[index]?.paintedImage?.info?.seriesNumber) === series,
    [cell, number]);
}

export async function settleAcquired(page, cell, expectedIndex) {
  await choosePicker(page, cellAt(page, cell).locator(".mpr-select"), "acquired");
  return waitSettledPlane(page, cell, 0, expectedIndex);
}

async function waitSettledPlane(page, cell, mode, expectedIndex) {
  const handle = await page.waitForFunction(([index, shownMode, position]) => {
    const vp = viewports[index];
    if (!vp?.mprFacts || !vp.mprWindow || !vp.mprResidency || vp.mprPlaneDirty || vp.mprResizeDirty ||
        vp.mprShownSnap?.seq !== vp.mprSendSeq || vp.mprShownStamp?.mode !== shownMode || (position !== null && vp.mprShownStamp.index !== position)) {
      return false;
    }
    // The page clears resize-dirty on send. Wait for the worker's exact
    // extent acknowledgement and the transferred canvas's backing extent.
    const extent = window.__fusionTrace.findLast(({ direction, data }) => direction === "out" &&
      ["stage", "resize"].includes(data.kind) && data.viewport === index && data.generation === vp.mprGeneration &&
      data.width === vp.mprSentWidth && data.height === vp.mprSentHeight && data.dpr === vp.mprSentDpr)?.data;
    if (!extent || !window.__fusionTrace.some(({ direction, data }) => direction === "in" &&
        data.kind === "status" && data.id === extent.id && data.ok === true &&
        data.viewport === index && data.generation === vp.mprGeneration)) return false;
    const canvas = vp.mprCanvas;
    if (canvas.width !== Math.round(extent.width * extent.dpr) ||
        canvas.height !== Math.round(extent.height * extent.dpr)) return false;
    return { residencyId: vp.mprResidency, generation: vp.mprGeneration, window: vp.mprWindow };
  }, [cell, mode, expectedIndex]);
  return handle.jsonValue();
}

async function waitExchange(page, match) {
  const handle = await page.waitForFunction((filter) => {
    const request = window.__fusionTrace.find(({ direction, data }) => direction === "out" &&
      data.kind === filter.command && data.id > filter.after &&
      (filter.opacity === undefined || data.front.opacity === filter.opacity && data.front.preset === filter.preset) &&
      (filter.baseOpacity === undefined || data.back.opacity === filter.baseOpacity) &&
      (!filter.probePixel || data.column === filter.probePixel[0] && data.row === filter.probePixel[1]))?.data;
    const reply = request && window.__fusionTrace.find(({ direction, data }) => direction === "in" &&
      data.id === request.id && (data.kind === filter.reply || data.kind === "status" && data.ok === false))?.data;
    return reply && { request, reply };
  }, match);
  return handle.jsonValue();
}

function refuseNextFusionResize() {
  let pending = false;
  const channel = new globalThis.BroadcastChannel("ocelli-f254-resize-control");
  channel.onmessage = ({ data }) => {
    if (data !== "arm") return;
    pending = true;
    channel.postMessage("armed");
  };
  const refuse = () => {
    if (!pending) return;
    pending = false;
    console.log("[gpucount] refused one fusion extent presentation");
    throw new Error("synthetic surface acquisition or publication refusal");
  };
  if (globalThis.navigator.gpu) {
    const get = globalThis.GPUCanvasContext.prototype.getCurrentTexture;
    globalThis.GPUCanvasContext.prototype.getCurrentTexture = function () {
      refuse();
      return get.call(this);
    };
  } else {
    const draw = globalThis.OffscreenCanvasRenderingContext2D.prototype.drawImage;
    globalThis.OffscreenCanvasRenderingContext2D.prototype.drawImage = function (...args) {
      refuse();
      return draw.apply(this, args);
    };
  }
}

function retirePhysicalFusionDevice() {
  const requestDevice = globalThis.GPUAdapter.prototype.requestDevice;
  const configure = globalThis.GPUCanvasContext.prototype.configure;
  const acquire = globalThis.GPUCanvasContext.prototype.getCurrentTexture;
  const devices = new WeakMap();
  const cells = new WeakMap();
  const surfaceDevice = new WeakMap();
  let opens = 0;
  let active = null;
  globalThis.addEventListener("message", ({ data }) => {
    if (data?.kind === "stage" && data.canvas) cells.set(data.canvas, data.viewport);
  });
  const channel = new globalThis.BroadcastChannel("ocelli-f254-device-control");
  channel.onmessage = async ({ data }) => {
    if (!active || !["retire device", "destroy device"].includes(data)) return;
    const { device, notify } = active;
    active = null;
    if (data === "retire device") {
      notify({ reason: "unknown", message: "Synthetic recoverable loss for the fusion fixture" });
    }
    device.destroy();
    const loss = await device.lost;
    channel.postMessage(data === "retire device" ? "retired" : loss.reason);
  };
  globalThis.GPUAdapter.prototype.requestDevice = async function (descriptor) {
    const device = await requestDevice.call(this, descriptor);
    if (descriptor?.label !== "ocelli device") return device;
    const original = device.lost;
    let notify;
    const notice = new Promise((resolve) => { notify = resolve; });
    Object.defineProperty(device, "lost", { value: Promise.race([notice, original]) });
    active = { device, notify };
    devices.set(device, ++opens);
    console.log(`[gpucount] fusion physical device ${opens}`);
    return device;
  };
  globalThis.GPUCanvasContext.prototype.configure = function (configuration) {
    const result = configure.call(this, configuration);
    surfaceDevice.set(this, devices.get(configuration.device));
    return result;
  };
  globalThis.GPUCanvasContext.prototype.getCurrentTexture = function () {
    const texture = acquire.call(this);
    const device = surfaceDevice.get(this);
    if (device > 1) console.log(`[gpucount] fusion device ${device} acquired cell ${cells.get(this.canvas)}`);
    return texture;
  };
}

async function fusionResize(page, tier, applied, gpu, peer) {
  const held = await capturePlane(page, 0);
  const extent = { width: held.width - 80, height: held.height - 80, dpr: 1 };
  const original = await page.evaluate(() => viewports[0].mprFusion.extent);
  const pixelCommit = () => page.evaluate(() => new Promise((resolve) =>
    requestAnimationFrame(() => requestAnimationFrame(resolve))));
  const expectRetained = async () => {
    await pixelCommit();
    assert.deepEqual(await capturePlane(page, 0), held);
    assert.deepEqual(await capturePlane(page, 1), peer);
    assert.deepEqual(await page.evaluate(() => viewports[0].mprFusion.extent), original);
  };
  const cell = cellAt(page, 0);
  await cell.evaluate((node, { width, height }) => {
    window.__fusionNextExtent = { width: 65_536, height: 720, dpr: 1 };
    node.style.width = `${width}px`;
    node.style.height = `${height}px`;
    window.dispatchEvent(new Event("resize"));
  }, extent);
  const oversized = await waitExchange(page, { command: "fusion", reply: "fusionFacts", after: applied.request.id });
  assert.deepEqual(oversized.request.extent, { width: 65_536, height: 720, dpr: 1 });
  assert.equal(oversized.reply.ok, false);
  assert.equal(oversized.reply.name, "oversize-surface");
  await expectRetained();
  await page.waitForFunction(() => !viewports[0].mprFusion.inFlight && !viewports[0].mprFusion.preferredExtent);
  const afterPreflight = await page.evaluate(() => {
    window.__fusionNextExtent = null;
    return window.__fusionTrace.reduce((last, { data }) => Math.max(last, data.id ?? 0), 0);
  });
  assert.equal(gpu.some((line) => line.includes("refused one fusion extent presentation")), false);
  await page.evaluate(() => new Promise((resolve, reject) => {
    const channel = new window.BroadcastChannel("ocelli-f254-resize-control");
    const timeout = setTimeout(() => { channel.close(); reject(new Error("fusion resize injection was not armed")); }, 10000);
    channel.onmessage = ({ data }) => {
      if (data !== "armed") return;
      clearTimeout(timeout);
      channel.close();
      resolve();
    };
    channel.postMessage("arm");
  }));
  const offerSameSize = () => page.evaluate(() => window.dispatchEvent(new Event("resize")));
  await offerSameSize();
  const late = await waitExchange(page, { command: "fusion", reply: "fusionFacts", after: afterPreflight });
  assert.equal(late.reply.ok, false);
  assert.equal(late.reply.name, tier === "A" ? "fusion-not-presented" : "graph-refused");
  assert.equal(gpu.filter((line) => line.includes("refused one fusion extent presentation")).length, 1);
  assert.notDeepEqual(late.request.extent, original);
  await expectRetained();

  await offerSameSize();
  const retried = await waitExchange(page, { command: "fusion", reply: "fusionFacts", after: late.request.id });
  assert.equal(retried.reply.ok, true, retried.reply.name);
  assert.deepEqual(retried.request.extent, late.request.extent);
  assert.deepEqual(retried.reply.extent, [late.request.extent.width, late.request.extent.height]);
  assert.equal(retried.reply.serial, applied.reply.serial);
  assert.equal(retried.reply.sampleUploads, applied.reply.sampleUploads);
  assert.deepEqual(retried.reply.back, applied.reply.back);
  assert.deepEqual(retried.reply.front, applied.reply.front);
  await checkPixels(page, retried.reply.rect, [0, 64, 255, 255]);
  const resized = await capturePlane(page, 0);
  assert.deepEqual([resized.width, resized.height], retried.reply.extent);
  assert.deepEqual(await capturePlane(page, 1), peer);
  await checkFusionProbe(page, retried);
  const displaced = await page.evaluate((after) => window.__fusionTrace.some(({ direction, data }) =>
    direction === "out" && data.id > after && data.viewport === 0 &&
    ["plane", "resize", "construct", "release", "fusion-prepare"].includes(data.kind)), applied.request.id);
  assert.equal(displaced, false, "resize never switched the active pair back to an ordinary plane or restaged either source");
  console.log(`F-254 Tier ${tier}: rejected oversize and late resize, retained both physical canvases, and retried the exact extent without uploads`);
}

async function fusionDeviceRecovery(page, applied, gpu, peer, remote) {
  const held = await capturePlane(page, 0);
  const ownFacts = () => page.evaluate(() => {
    const fusion = viewports[0].mprFusion;
    return { extent: fusion.extent, appearance: fusion.applied, presentation: fusion.presentation };
  });
  const facts = await ownFacts();
  const requested = remote?.requests.slice();
  const inventory = remote?.offsets.slice();
  assert.deepEqual(gpu.filter((line) => line.includes("fusion physical device")), ["[gpucount] fusion physical device 1"]);
  await page.evaluate(() => new Promise((resolve, reject) => {
    const channel = new window.BroadcastChannel("ocelli-f254-device-control");
    const timeout = setTimeout(() => { channel.close(); reject(new Error("fusion device loss was not delivered")); }, 10000);
    channel.onmessage = ({ data }) => {
      if (data !== "retired") return;
      clearTimeout(timeout);
      channel.close();
      resolve();
    };
    channel.postMessage("retire device");
  }));
  const opacity = cellAt(page, 0).locator('input[aria-label="Fusion overlay opacity"]');
  const offer = () => opacity.evaluate((input) => {
    input.valueAsNumber = 0.5;
    input.dispatchEvent(new window.Event("input", { bubbles: true }));
  });
  await offer();
  const refused = await waitExchange(page, { command: "fusion", reply: "fusionFacts", after: applied.request.id, opacity: 0.5, preset: 1 });
  assert.equal(refused.reply.ok, false);
  assert.equal(refused.reply.name, "device-lost");
  assert.equal(refused.reply.viewport, applied.request.viewport);
  assert.equal(refused.reply.generation, applied.request.generation);
  assert.equal(refused.request.serial, applied.reply.serial);
  await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  assert.deepEqual(gpu.filter((line) => line.includes("fusion physical device")),
    ["[gpucount] fusion physical device 1", "[gpucount] fusion physical device 2"]);
  const replacement = gpu.filter((line) => line.includes("fusion device 2 acquired cell")).sort();
  assert.deepEqual(replacement, peer
    ? ["[gpucount] fusion device 2 acquired cell 0", "[gpucount] fusion device 2 acquired cell 1"]
    : ["[gpucount] fusion device 2 acquired cell 0"]);
  assert.deepEqual(await capturePlane(page, 0), held);
  if (peer) assert.deepEqual(await capturePlane(page, 1), peer);
  assert.deepEqual(await ownFacts(), facts);
  assert.equal(await opacity.inputValue(), "0.25");
  assert.equal(await page.evaluate((after) => window.__fusionTrace.filter(({ direction, data }) => direction === "out" &&
    data.id > after && ["fusion", "fusion-prepare", "plane", "bytes", "construct", "remote-bytes", "fusion-local-bytes"].includes(data.kind)).length,
  applied.request.id), 1, "the worker republishes the committed pair without a second page draw or source staging");
  await page.mouse.move(0, 0);
  await checkFusionProbe(page, applied, refused.request.id);

  await offer();
  const retried = await waitExchange(page, { command: "fusion", reply: "fusionFacts", after: refused.request.id, opacity: 0.5, preset: 1 });
  assert.equal(retried.reply.ok, true, retried.reply.name);
  assert.equal(retried.reply.serial, applied.reply.serial);
  assert.deepEqual(retried.reply.back, applied.reply.back);
  assert.deepEqual(retried.reply.front, applied.reply.front);
  assert.deepEqual(retried.reply.rect, applied.reply.rect);
  await checkPixels(page, retried.reply.rect, [0, 128, 255, 255]);
  await checkFusionProbe(page, retried);
  assert.deepEqual(remote?.requests, requested);
  assert.deepEqual(remote?.offsets, inventory);
  console.log(`F-254 Tier A ${remote ? "DICOMweb" : "two-cell local"}: replacement device republished the held RGBA and preserved the exact pair for retry`);
}

export async function checkPixels(page, rect, expected, readback = false) {
  const painted = await page.waitForFunction(([bounds, wanted, shouldRead]) => {
    const source = document.querySelector('.cell[data-cell="0"] .mpr-plane');
    if (!source?.width || !source.height) return false;
    const [left, top, width, height] = bounds;
    const copy = document.createElement("canvas");
    copy.width = copy.height = 2;
    const context = copy.getContext("2d", { willReadFrequently: true });
    for (let row = 0; row < 2; row += 1) {
      for (let column = 0; column < 2; column += 1) {
        const x = Math.floor(left + (column + 0.5) * width / 2);
        const y = Math.floor(top + (row + 0.5) * height / 2);
        if (x < 0 || y < 0 || x >= source.width || y >= source.height) return false;
        context.drawImage(source, x, y, 1, 1, column, row, 1, 1);
      }
    }
    const actual = context.getImageData(0, 0, 2, 2).data;
    const matches = wanted.every((colour, pixel) => {
      const offset = pixel * 4;
      const [red, green, blue] = typeof colour === "number" ? [colour, colour, colour] : colour;
      return actual[offset] === red && actual[offset + 1] === green && actual[offset + 2] === blue && actual[offset + 3] === 255;
    });
    return matches && (shouldRead ? Array.from(actual) : true);
  }, [rect, expected, readback]);
  if (readback) {
    const pixels = await painted.jsonValue();
    await painted.dispose();
    return pixels;
  }
}

async function capturePlane(page, cell) {
  return captureCanvas(cellAt(page, cell).locator(".mpr-plane"));
}

async function captureCanvas(locator) {
  return locator.evaluate(async (source) => {
    const copy = document.createElement("canvas");
    copy.width = source.width;
    copy.height = source.height;
    const context = copy.getContext("2d", { willReadFrequently: true });
    context.drawImage(source, 0, 0);
    const rgba = context.getImageData(0, 0, copy.width, copy.height).data;
    const hasWhite = rgba.some((value, offset) => offset % 4 === 0 && value === 255);
    const digest = await crypto.subtle.digest("SHA-256", rgba);
    return { width: copy.width, height: copy.height, hasWhite, sha256: Array.from(new Uint8Array(digest)) };
  });
}

export const WEBGL_ARGS = [
  "--use-gl=angle", process.platform === "darwin" ? "--use-angle=metal" : "--use-angle=vulkan",
  "--ignore-gpu-blocklist",
];

export const WEBGL_WRAP = `
Object.defineProperty(self.navigator, "gpu", { value: undefined });
(() => {
  const get = self.OffscreenCanvas.prototype.getContext;
  self.OffscreenCanvas.prototype.getContext = function (kind, ...args) {
    const context = get.call(this, kind, ...args);
    if (kind === "webgl2" && context) {
      const debug = context.getExtension("WEBGL_debug_renderer_info");
      const renderer = debug ? debug.UNMASKED_RENDERER_WEBGL : context.RENDERER;
      console.log("[gpucount] WebGL2 " + context.getParameter(renderer));
    }
    return context;
  };
})();
`;

function armPhysicalWebGlLoss() {
  const get = globalThis.OffscreenCanvas.prototype.getContext;
  const contexts = new Set();
  globalThis.OffscreenCanvas.prototype.getContext = function (kind, ...args) {
    const context = get.call(this, kind, ...args);
    if (kind === "webgl2" && context) contexts.add(context);
    return context;
  };
  const channel = new globalThis.BroadcastChannel("ocelli-f254-device-control");
  channel.onmessage = ({ data }) => {
    if (data !== "lose atlas context") return;
    // The live atlas has the published cell extent. Tiny capability
    // probes are not eligible and a second candidate is a fixture error.
    const live = [...contexts].filter(({ canvas }) => canvas.width > 1 && canvas.height > 1);
    if (live.length !== 1) {
      channel.postMessage(`expected one live WebGL2 atlas, found ${live.length}`);
      return;
    }
    const [context] = live;
    const lose = context.getExtension("WEBGL_lose_context");
    if (!lose) {
      channel.postMessage("WEBGL_lose_context unavailable");
      return;
    }
    context.canvas.addEventListener("webglcontextlost", () => {
      channel.postMessage(context.isContextLost() ? "webglcontextlost" : "atlas remained live");
    }, { once: true });
    lose.loseContext();
  };
}

async function fusionTerminalFault(page, tier, applied, gpu, peer) {
  const fused = await capturePlane(page, 0);
  const heldFacts = () => page.evaluate(() => {
    const { applied, extent, presentation } = viewports[0].mprFusion;
    return { applied, extent, presentation };
  });
  const before = await heldFacts();
  const signal = await page.evaluate((data) => new Promise((resolve, reject) => {
    const channel = new window.BroadcastChannel("ocelli-f254-device-control");
    const timeout = setTimeout(() => { channel.close(); reject(new Error("fusion terminal fault was not delivered")); }, 10000);
    channel.onmessage = (event) => {
      clearTimeout(timeout);
      channel.close();
      resolve(event.data);
    };
    channel.postMessage(data);
  }), tier === "A" ? "destroy device" : "lose atlas context");
  assert.equal(signal, tier === "A" ? "destroyed" : "webglcontextlost");

  const opacity = cellAt(page, 0).locator('input[aria-label="Fusion overlay opacity"]');
  let after = applied.request.id;
  for (const requested of [0.5, 0.75]) {
    await opacity.evaluate((input, value) => {
      input.valueAsNumber = value;
      input.dispatchEvent(new window.Event("input", { bubbles: true }));
    }, requested);
    const { request, reply } = await waitExchange(page, {
      command: "fusion", reply: "fusionFacts", after, opacity: requested, preset: 1,
    });
    assert.equal(reply.ok, false, "lost hardware must not publish applied fusion facts");
    const lossNames = tier === "A" ? ["device-lost"] : ["device-lost", "graph-refused"];
    assert.ok(lossNames.includes(reply.name), `unexpected lost hardware refusal: ${reply.name}`);
    assert.equal(reply.viewport, applied.request.viewport);
    assert.equal(reply.generation, applied.request.generation);
    assert.equal(request.serial, applied.reply.serial);
    assert.equal(await opacity.inputValue(), "0.25");
    after = request.id;
  }
  assert.deepEqual(await heldFacts(), before);
  if (tier === "A") {
    assert.deepEqual(gpu.filter((line) => line.includes("fusion physical device")),
      ["[gpucount] fusion physical device 1"], "a deliberately destroyed device is terminal");
  } else {
    assert.deepEqual(await capturePlane(page, 0), fused, "lost atlas contents cannot replace the held 2D canvas");
    assert.deepEqual(await capturePlane(page, 1), peer, "the failed fused draw cannot change a clean peer");
  }
  await cellAt(page, 0).locator(".fusion-close").click();
  const released = await waitExchange(page, { command: "fusion-release", reply: "status", after });
  assert.equal(released.request.serial, applied.reply.serial);
  assert.equal(released.reply.ok, true, released.reply.name);
  await page.waitForFunction(() => viewports[0].mprFusion === null);
  if (tier === "B") assert.deepEqual(await capturePlane(page, 1), peer);
  console.log(`F-254 Tier ${tier}: observed ${signal}, refused two fusion changes and released the held pair`);
}

async function checkDetachedStaging(page, cutoff, prepare) {
  const trace = await page.evaluate((after) => window.__fusionTrace.filter(({ data }) => data.id > after), cutoff);
  const claims = trace.filter(({ direction, data }) => direction === "out" && data.kind === "fusion-local-claim");
  assert.equal(claims.length, 1);
  const claim = claims[0].data;
  const claimed = trace.find(({ direction, data }) => direction === "in" && data.id === claim.id)?.data;
  assert.equal(claimed?.ok, true);
  assert.ok(claimed.claim > 0n);
  assert.deepEqual(prepare.request.front, { series: claim.series, residencyId: 0, claim: claimed.claim });
  assert.ok(prepare.reply.front.residencyId > 0);
  const writes = trace.filter(({ direction, data }) => direction === "out" && data.kind === "fusion-local-bytes");
  assert.deepEqual(writes.map(({ data }) => data.index), [0, 1, 2]);
  for (const { data } of writes) {
    assert.equal(data.viewport, claim.viewport);
    assert.equal(data.generation, claim.generation);
    assert.equal(data.series, claim.series);
    assert.equal(data.claim, claimed.claim);
    const written = trace.find(({ direction, data: reply }) => direction === "in" && reply.id === data.id)?.data;
    assert.equal(written?.ok, true);
    assert.equal(written.index, data.index);
    assert.equal(written.claim, claimed.claim);
  }
}

// Patient points and stored samples are from the approved hand fixture.
const FUSION_POINTS = [
  { pixel: [0, 0], patient: [0, 0, 2], back: 1, front: 30 },
  { pixel: [1, 0], patient: [1, 0, 2], back: 1, front: 35 },
  { pixel: [0, 1], patient: [0, 0.5, 2], back: 3, front: 40 },
  { pixel: [1, 1], patient: [1, 0.5, 2], back: 4, front: 45 },
];

const ROTATED_POINTS = [
  { pixel: [0, 0], patient: [-0.5, 0, 2], back: 3, front: 40 },
  { pixel: [1, 0], patient: [0, 0, 2], back: 1, front: 30 },
  { pixel: [0, 1], patient: [-0.5, 1, 2], back: 4, front: 45 },
  { pixel: [1, 1], patient: [0, 1, 2], back: 1, front: 35 },
];

async function checkFusionProbe(page, applied, after = applied.request.id, expected = FUSION_POINTS[1]) {
  const point = await cellAt(page, 0).locator(".mpr-plane").evaluate((canvas, [rect, pixel]) => {
    const box = canvas.getBoundingClientRect();
    const [left, top, width, height] = rect;
    const [column, row] = pixel;
    return { x: box.left + (left + width * (column + 0.5) / 2) / canvas.width * box.width,
      y: box.top + (top + height * (row + 0.5) / 2) / canvas.height * box.height };
  }, [applied.reply.rect, expected.pixel]);
  if (!await page.locator("#toggle-cross.active").count()) await viewerAction(page.locator("#toggle-cross"), "click");
  await page.mouse.move(point.x, point.y);
  const probe = await waitExchange(page, { command: "fusion-probe", reply: "fusionProbe", after, probePixel: expected.pixel });
  assert.equal(probe.reply.ok, true, probe.reply.name);
  assert.deepEqual([probe.request.column, probe.request.row], expected.pixel);
  assert.equal(probe.request.serial, applied.reply.serial);
  assert.deepEqual(probe.request.back, applied.reply.back);
  assert.deepEqual(probe.request.front, applied.reply.front);
  assert.deepEqual(probe.reply.point, expected.patient);
  assert.equal(probe.reply.backValue, expected.back);
  assert.equal(probe.reply.frontValue, expected.front);
  const patient = expected.patient.map((value) => value.toFixed(2)).join(", ");
  const wanted = `Base ${expected.back}  Overlay ${expected.front ?? "absent"}  (${patient})`;
  await page.waitForFunction((text) => {
    const read = document.getElementById("cross-read");
    return read && !read.hidden && read.textContent.includes(text);
  }, wanted);
  return probe.request.id;
}

async function checkAbsentOverlay(page, initial) {
  await checkPixels(page, initial.reply.rect, [255, 255, 255, 255]);
  const opacity = cellAt(page, 0).locator('input[aria-label="Fusion base opacity"]');
  await opacity.evaluate((input) => {
    input.valueAsNumber = 0.75;
    input.dispatchEvent(new window.Event("input", { bubbles: true }));
  });
  const applied = await waitExchange(page, {
    command: "fusion", reply: "fusionFacts", after: initial.request.id, baseOpacity: 0.75,
  });
  assert.equal(applied.reply.ok, true, applied.reply.name);
  assert.equal(applied.reply.serial, initial.reply.serial);
  assert.equal(applied.reply.ready, true);
  assert.deepEqual([applied.reply.absentBack, applied.reply.absentFront], [0, 4]);
  assert.equal(applied.reply.sampleUploads, initial.reply.sampleUploads);
  assert.equal(applied.reply.submissions, initial.reply.submissions + 1n);
  await checkPixels(page, applied.reply.rect, [191, 191, 191, 191]);
  await checkFusionProbe(page, applied, applied.request.id, { pixel: [0, 0], patient: [0, 0, 10], back: 5, front: null });
}

async function checkIndependentVoi(page, start) {
  const cell = cellAt(page, 0);
  let applied = start;
  const observe = async (side, field, label, value, expected) => {
    const input = cell.getByLabel(label, { exact: true });
    if (field === "invert") await input.check();
    else {
      await input.fill(String(value));
      await input.press("Tab");
    }
    const next = await waitExchange(page, { command: "fusion", reply: "fusionFacts", after: applied.request.id });
    assert.equal(next.reply.ok, true, next.reply.name);
    assert.equal(next.reply.serial, start.reply.serial);
    assert.equal(next.reply.sampleUploads, start.reply.sampleUploads);
    assert.equal(next.reply.submissions, applied.reply.submissions + 1n);
    assert.deepEqual(next.request.back, { ...applied.request.back, ...(side === "back" ? { [field]: value } : {}) });
    assert.deepEqual(next.request.front, { ...applied.request.front, ...(side === "front" ? { [field]: value } : {}) });
    await checkPixels(page, next.reply.rect, expected);
    applied = next;
  };
  // Stored 35 maps to display 127.5 with LINEAR centre 35.5 and width 2.
  // Stops index 128 is red. Using the stored index 35 would display black.
  await observe("front", "centre", "Fusion overlay window level", 35.5, [0, [64, 0, 0], 255, 255]);
  await checkFusionProbe(page, applied);
  await observe("front", "centre", "Fusion overlay window level", 35, [0, 64, 255, 255]);
  // LINEAR centre 5 maps base stored 1, 1, 3, 4 to black.
  await observe("back", "centre", "Fusion base window level", 5, [0, 64, 64, 64]);
  // LINEAR centre 50 also maps overlay stored 30, 35, 40, 45 to black.
  await observe("front", "centre", "Fusion overlay window level", 50, [0, 0, 0, 0]);
  // With the black quarter-opacity front still present, an inverted white
  // base contributes 0.75 × 255. Inverting the front adds its own quarter.
  await observe("back", "invert", "Fusion base invert", 1, [191, 191, 191, 191]);
  await observe("front", "invert", "Fusion overlay invert", 1, [255, 255, 255, 255]);
  await checkFusionProbe(page, applied);
}

async function checkPublicRefusal(page, index, overlayLabel, name) {
  const before = await capturePlane(page, index);
  assert.ok(before.hasWhite, "the held ordinary plane is physically visible before refusal");
  const cutoff = await page.evaluate(() => window.__fusionTrace.length);
  const picker = cellAt(page, index).locator(".fusion-overlay");
  await choosePicker(page, picker, { label: overlayLabel });
  await page.waitForFunction((expected) => document.getElementById("status")?.textContent.includes(expected), name);
  assert.equal(await picker.inputValue(), "");
  assert.deepEqual(await capturePlane(page, index), before);
  const work = await page.evaluate((start) => window.__fusionTrace.slice(start)
    .filter(({ direction, data }) => direction === "out" && (data.kind.startsWith("fusion") ||
      ["bytes", "construct", "plane", "resize", "remote-bytes"].includes(data.kind))), cutoff);
  assert.deepEqual(work, [], "the refusal started no staging, preparation or replacement plane");
}

async function holdFusionDraw(page, applied) {
  await page.evaluate(() => { window.__holdNextFusionFacts = true; });
  await cellAt(page, 0).getByLabel("Fusion overlay opacity", { exact: true }).evaluate((input) => {
    input.valueAsNumber = 0.75;
    input.dispatchEvent(new window.Event("input", { bubbles: true }));
  });
  const handle = await page.waitForFunction((id) => {
    const data = window.__heldFusionFacts?.data;
    return data && data.id > id && data;
  }, applied.request.id);
  return handle.jsonValue();
}

async function replayFusionDraw(page) {
  await page.evaluate(() => {
    const { worker, data } = window.__heldFusionFacts;
    worker.onmessage({ data, target: worker });
    window.__heldFusionFacts = null;
  });
}

async function checkFusionLifetime(page, applied, baseBefore, front) {
  const cell = cellAt(page, 0);
  const peer = cellAt(page, 1);
  const held = await holdFusionDraw(page, applied);
  assert.equal(held.serial, applied.reply.serial);
  assert.deepEqual(held.back, applied.reply.back);
  assert.deepEqual(held.front, applied.reply.front);

  // The native renderer completed, but the actual page handler still owns
  // its pending reply. Retire the overlay generation through the public pane
  // and require the exact ticket release and ordinary base presentation.
  await choosePicker(page, peer.locator(".mpr-select"), "stack");
  const released = await waitExchange(page, { command: "fusion-release", reply: "status", after: held.id });
  assert.equal(released.request.serial, held.serial);
  assert.equal(released.reply.ok, true, released.reply.name);
  const returned = await waitExchange(page, { command: "plane", reply: "facts", after: released.request.id });
  assert.equal(returned.reply.ok, true, returned.reply.name);
  assert.equal(returned.reply.residencyId, applied.reply.back.residencyId);
  assert.equal(returned.request.index, 1);
  await waitSettledPlane(page, 0, 0, 1);
  assert.deepEqual(await capturePlane(page, 0), baseBefore);

  await replayFusionDraw(page);
  assert.equal(await page.evaluate(() => viewports[0].mprFusion), null);
  assert.deepEqual(await capturePlane(page, 0), baseBefore);
  const nextFront = await settleAcquired(page, 1, 0);
  assert.notEqual(nextFront.generation, front.generation);
  await choosePicker(page, cell.locator(".fusion-overlay"), "1");
  const prepared = await waitExchange(page, { command: "fusion-prepare", reply: "fusionPrepared", after: returned.request.id });
  assert.equal(prepared.reply.ok, true, prepared.reply.name);
  assert.notEqual(prepared.reply.serial, held.serial);
  assert.equal(prepared.reply.front.residencyId, nextFront.residencyId);
  const redrawn = await waitExchange(page, { command: "fusion", reply: "fusionFacts", after: prepared.request.id });
  assert.equal(redrawn.reply.ok, true, redrawn.reply.name);
  assert.equal(redrawn.reply.serial, prepared.reply.serial);
  await checkPixels(page, redrawn.reply.rect, [0, 128, 255, 255]);
  return redrawn;
}

async function checkForgottenBaseFile(page, applied, folder, peerBefore) {
  const held = await holdFusionDraw(page, applied);
  const fileId = await page.evaluate(() => {
    const view = viewports[0];
    const file = seriesByKey.get(view.seriesKey)?.images[1]?.file;
    return file ? filePosts.get(file) : null;
  });
  assert.ok(fileId, "the acquired base slice belongs to an actual native file owner");
  const forgotten = page.waitForResponse((response) => {
    const request = response.request();
    return new URL(response.url()).pathname.endsWith("/forget") && request.method() === "POST" &&
      request.postData()?.split("\n").includes(fileId);
  });
  const path = join(folder, "1-1.dcm");
  const stamp = new Date(statSync(path).mtimeMs + 5000);
  const values = BASE.values.map((slice, index) => index === 1 ? [9, 9, 9, 9] : slice);
  writeFileSync(path, fusionSlice({ ...BASE, values }, 1));
  utimesSync(path, stamp, stamp);
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  assert.ok((await forgotten).ok(), "the changed file was forgotten through the actual route");

  const released = await waitExchange(page, { command: "fusion-release", reply: "status", after: held.id });
  assert.equal(released.request.serial, applied.reply.serial);
  assert.equal(released.reply.ok, true, released.reply.name);
  await page.waitForFunction(() => {
    const view = viewports[0];
    return !view.mprFusion && !view.mprMode && view.dom.mprWrap.hidden;
  });
  await replayFusionDraw(page);
  assert.equal(await page.evaluate(() => viewports[0].mprFusion), null);
  assert.deepEqual(await capturePlane(page, 1), peerBefore);
}

async function checkFolderForget(page, applied, folder) {
  const cell = cellAt(page, 0);
  const held = await holdFusionDraw(page, applied);
  const ids = await page.evaluate(() => [...openIds]);
  assert.ok(ids.length > 0, "the synthetic folder has actual owned decoder IDs");
  const forgotten = page.waitForResponse((response) => {
    const request = response.request();
    if (!new URL(response.url()).pathname.endsWith("/forget") || request.method() !== "POST") return false;
    const body = request.postData()?.split("\n");
    return body && ids.every((id) => body.includes(id));
  });
  await page.locator("#folder").setInputFiles(folder);
  assert.equal((await forgotten).ok(), true);
  await page.waitForFunction(() => window.__heldFusionFacts?.worker.fusionTerminated &&
    volumeWorker !== window.__heldFusionFacts.worker && !viewports[0].mprFusion);
  await selectSeries(page, 0, 1);
  await page.locator("#scrub").evaluate((input) => {
    input.valueAsNumber = 1;
    input.dispatchEvent(new window.Event("input", { bubbles: true }));
  });
  await page.waitForFunction(() => viewports[0].viewIndex === 1 &&
    Number(viewports[0].paintedImage?.info?.instanceNumber) === 2);
  await settleAcquired(page, 0, 1);
  await choosePicker(page, cell.locator(".fusion-overlay"), { label: "Folder series 2" });
  const prepared = await waitExchange(page, { command: "fusion-prepare", reply: "fusionPrepared", after: held.id });
  assert.equal(prepared.reply.ok, true, prepared.reply.name);
  const redrawn = await waitExchange(page, { command: "fusion", reply: "fusionFacts", after: prepared.request.id });
  assert.equal(redrawn.reply.ok, true, redrawn.reply.name);
  await checkPixels(page, redrawn.reply.rect, [0, 128, 255, 255]);
  await page.evaluate(() => {
    const held = window.__heldFusionFacts;
    if (!held.worker.fusionTerminated || !volumeWorker || volumeWorker === held.worker ||
        volumeWorker.__ocelliSpawn === held.worker.__ocelliSpawn) {
      throw new Error("the new pair did not present from a different worker lifetime");
    }
    const current = viewports[0].mprFusion;
    held.worker.onmessage({ data: held.data, target: held.worker });
    window.__heldFusionFacts = null;
    if (viewports[0].mprFusion !== current || !current.presentation || current.applied.front.opacity !== 0.5) {
      throw new Error("retired worker reply changed the fresh pair");
    }
  });
  await checkPixels(page, redrawn.reply.rect, [0, 128, 255, 255]);
}

async function localFusionOwner(page, expected) {
  return page.evaluate((matching) => {
    const view = viewports[0];
    const peer = viewports[1];
    const back = volumeFusionSource(view), front = volumeFusionSource(peer);
    if (!back?.localRecord || !front?.localRecord || view.remoteDisplayed || peer.remoteDisplayed) {
      throw new Error("named fusion source is not the two local folder cells");
    }
    if (!view.mprCanvas?.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) {
      throw new Error("named fusion did not preserve a visible acquired canvas");
    }
    if (matching) {
      const fusion = view.mprFusion;
      if (!volumeFusionCurrent(view, fusion) || fusion.inFlight || fusion.dirty || !fusion.presentation?.ready ||
          fusion.serial !== BigInt(matching.serial) || fusion.applied?.front?.opacity !== matching.opacity) {
        throw new Error("named fusion readback does not belong to the settled presentation");
      }
    }
    const pair = source => ({ series: source.series, residencyId: source.residencyId });
    return { viewport: 0, generation: back.generation, back: pair(back), front: pair(front) };
  }, expected);
}

async function remoteFusionOwner(page, expected) {
  const settled = await page.waitForFunction(({ serial, opacity }) => {
    const view = viewports[0];
    const back = volumeFusionSource(view);
    const fusion = view.mprFusion;
    const front = fusion?.front;
    if (!back?.localRecord || view.remoteDisplayed || view.mprRemote || remoteOwner || !front?.remote ||
        front.vp || !remoteStagedMeta || !volumeFusionCurrent(view, fusion) || fusion.inFlight ||
        fusion.dirty || !fusion.presentation?.ready || fusion.serial !== BigInt(serial) ||
        fusion.applied?.front?.opacity !== opacity ||
        !view.mprCanvas?.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return false;
    const pair = source => ({ series: source.series, residencyId: source.residencyId });
    const identity = source => [source.studyUid, source.seriesUid, source.instanceUid];
    return { owner: { viewport: 0, generation: back.generation, back: pair(back), front: pair(front) },
      localBase: [back.identity.studyUid, back.identity.seriesUid], selected: identity(front.remote.identity),
      staged: identity(remoteStagedMeta.identity) };
  }, expected);
  try { return await settled.jsonValue(); } finally { await settled.dispose(); }
}

function fusionFrame(frame, pixels) {
  const { id, viewport, generation, back, front, serial } = frame.request;
  const side = ({ series, residencyId }) => ({ series, residencyId });
  const owner = { viewport, generation, back: side(back), front: side(front) };
  assert.deepEqual(side(frame.reply.back), owner.back);
  assert.deepEqual(side(frame.reply.front), owner.front);
  assert.equal(frame.reply.id, id);
  assert.equal(frame.reply.viewport, viewport);
  assert.equal(frame.reply.generation, generation);
  assert.equal(frame.reply.serial, serial);
  return { owner, id, serial: String(serial), pixels, uploads: String(frame.reply.sampleUploads),
    submissions: String(frame.reply.submissions) };
}

async function fusedDisplay(browser, url, folder, { tier, direct, detachedRemote, remoteBase, resize, recovery, terminal, allProbes, absentOverlay, independentVoi, rotated, refusals, lifetime, forgottenFile, receipt }) {
  const cpu = tier === "C";
  const page = await newRemoteObservationPage(browser, { viewport: { width: 1440, height: 960 } });
  page.setDefaultTimeout(30000);
  const gpu = [];
  page.on("console", (message) => {
    if (message.text().startsWith("[gpucount] ")) gpu.push(message.text());
  });
  await page.addInitScript(traceVolume);
  await page.route("**/volume-worker.js", async (route) => {
    const response = await route.fetch();
    const prefix = tier === "B"
      ? WEBGL_WRAP + 'console.log("[gpucount] WebGPU disabled " + (self.navigator.gpu === undefined));\n'
      : "";
    const resizeControl = resize ? `(${refuseNextFusionResize})();\n` : "";
    const deviceControl = recovery || terminal && tier === "A" ? `(${retirePhysicalFusionDevice})();\n` : "";
    const webGlLoss = terminal && tier === "B" ? `(${armPhysicalWebGlLoss})();\n` : "";
    const source = await response.text();
    const receiptProbe = receipt?.workerSource(source) ?? "";
    await route.fulfill({ response, body: prefix + GPU_COUNT_WRAP + resizeControl + deviceControl + webGlLoss + receiptProbe + source });
  });
  const sources = [remoteBase ? BASE : null, detachedRemote ? FRONT : null].filter(Boolean);
  const fixtures = sources.length ? await routeRemoteSeries(page, new URL(url).origin, sources) : new Map();
  const remote = fixtures.get(FRONT);
  const baseRemote = fixtures.get(BASE);
  await page.goto(url);
  await page.locator("#folder").setInputFiles(folder);
  await page.locator("#series-list button").nth(remote && !baseRemote ? 0 : 1).waitFor();
  const cell = cellAt(page, 0);
  const remoteCanvas = cell.locator(".remote-wrap canvas");
  const shownRemote = () => page.evaluate(() => ({ identity: remoteOwner?.identity, window: remoteOwner?.remoteWindow,
    invert: remoteOwner?.remoteInvert, publishedFrame: remoteOwner?.publishedFrame }));
  let heldRemote = null;
  let heldStack = null;
  const baseIndex = absentOverlay ? 5 : 1;
  let front = null;
  if (!direct) {
    await viewerAction(page.locator("#layout"), "click");
    await page.getByRole("menuitem", { name: "2 by 1", exact: true }).click();
    await selectSeries(page, 1, 2);
    front = await settleAcquired(page, 1, 0);
  }
  await selectSeries(page, 0, 1);
  if (baseRemote) {
    await selectRemote(page, baseRemote);
    await page.locator("#remote-display").click();
    await page.waitForFunction(() => viewports[0].remoteDisplayed);
    await remoteCanvas.waitFor({ state: "visible" });
    heldRemote = await shownRemote();
    assert.equal(heldRemote.identity.instanceUid, baseRemote.selected);
    heldStack = await captureCanvas(remoteCanvas);
    assert.ok(heldStack.hasWhite);
  } else {
    await page.locator("#scrub").evaluate((input, index) => {
      input.valueAsNumber = index;
      input.dispatchEvent(new window.Event("input", { bubbles: true }));
    }, baseIndex);
    await page.waitForFunction((index) => viewports[0].viewIndex === index &&
      Number(viewports[0].paintedImage?.info?.instanceNumber) === index + 1, baseIndex);
  }
  let base = await settleAcquired(page, 0, baseIndex);
  if (rotated) {
    await choosePicker(page, cell.locator(".mpr-select"), "axial");
    await waitSettledPlane(page, 0, 1, 3);
    await page.locator("#scrub").evaluate((input, index) => {
      input.valueAsNumber = index;
      input.dispatchEvent(new window.Event("input", { bubbles: true }));
    }, baseIndex);
    base = await waitSettledPlane(page, 0, 1, baseIndex);
  }
  if (refusals) {
    await choosePicker(page, cell.locator(".mpr-select"), "oblique");
    await waitSettledPlane(page, 0, 4, null);
    await checkPublicRefusal(page, 0, "Folder series 2", "fusion-geometry");
    base = await settleAcquired(page, 0, baseIndex);
  }
  assert.deepEqual(base.window, { center: 2, width: 2, fn: "LINEAR" });
  if (front) {
    assert.notEqual(base.residencyId, front.residencyId);
    assert.deepEqual(front.window, { center: 35, width: 2, fn: "LINEAR" });
  }
  let baseSeries;
  if (baseRemote) {
    await page.waitForFunction(() => viewports[0].mprRemote?.shown && viewports[0].dom.remoteWrap.hidden);
    baseSeries = await page.evaluate(() => viewports[0].mprRemote.cohort.series);
    assert.deepEqual(baseRemote.offsets, [0, 6]);
    assert.deepEqual([...baseRemote.requests].sort(), baseRemote.uids);
    assert.deepEqual(await shownRemote(), heldRemote);
    const choices = await cell.locator(".fusion-overlay").evaluate((input) => Array.from(input.options, (option) => option.text));
    assert.equal(choices.includes("Folder series 1"), false);
    assert.ok(choices.includes("Folder series 2"));
    if (!remote && await page.locator("#remote").isVisible()) {
      await page.locator("#source-dicomweb").click();
      await page.locator("#remote").waitFor({ state: "hidden" });
    }
  }
  if (remote) {
    await selectRemote(page, remote);
    assert.deepEqual(remote.requests, [remote.selected]);
    assert.deepEqual(remote.offsets, []);
  }
  const baseBefore = await capturePlane(page, 0);
  const peerBefore = front ? await capturePlane(page, 1) : null;
  for (const [index, frame] of (peerBefore ? [baseBefore, peerBefore] : [baseBefore]).entries()) {
    assert.ok(frame.hasWhite,
      `acquired cell ${index} displayed white source pixels before admission`);
  }
  const expectedGpu = cpu ? 0 : 1;
  const bound = await page.evaluate((value) => window.__fusionTrace.filter(({ direction, data }) =>
    direction === "in" && data.kind === "status" && data.ok && data.gpu === value)
    .map(({ data }) => data.viewport), expectedGpu);
  assert.ok(bound.includes(0) && (direct || bound.includes(1)));
  const sentThrough = () => page.evaluate(() => window.__fusionTrace.reduce((last, { data }) => Math.max(last, data.id ?? 0), 0));
  let cutoff = await sentThrough();
  if (baseRemote && !remote && !cpu) {
    await choosePicker(page, cell.locator(".fusion-overlay"), { label: "Folder series 3" });
    const refused = await waitExchange(page, { command: "fusion-prepare", reply: "fusionPrepared", after: cutoff });
    assert.deepEqual(refused.request.back, { series: baseSeries, residencyId: base.residencyId });
    assert.equal(refused.reply.ok, false);
    assert.equal(refused.reply.name, "fusion-frame-mismatch");
    const canceled = await waitExchange(page, { command: "fusion-local-cancel", reply: "status", after: refused.request.id });
    assert.equal(canceled.request.series, refused.request.front.series);
    assert.equal(canceled.reply.removed, true);
    assert.deepEqual(await capturePlane(page, 0), baseBefore);
    assert.deepEqual(await shownRemote(), heldRemote);
    assert.deepEqual([...baseRemote.requests].sort(), baseRemote.uids);
    cutoff = await sentThrough();
    console.log(`F-254 Tier ${tier}: incompatible folder frame refused while the DICOMweb base stayed visible`);
  }
  if (remote && !cpu) {
    remote.mismatch = true;
    await page.locator("#remote-fusion").click();
    const refused = await waitExchange(page, { command: "fusion-prepare", reply: "fusionPrepared", after: cutoff });
    assert.equal(refused.reply.ok, false);
    assert.equal(refused.reply.name, "remote-identity");
    const discarded = await waitExchange(page, { command: "remote-discard", reply: "status", after: refused.request.id });
    assert.equal(discarded.request.series, refused.request.front.series);
    assert.equal(discarded.reply.removed, 1);
    await page.waitForFunction(() => document.getElementById("status")?.textContent.includes("remote-identity"));
    assert.deepEqual(await capturePlane(page, 0), baseBefore);
    assert.equal(await page.evaluate(([after, residency]) => viewports[0].mprResidency === residency &&
      !viewports[0].mprFusion && !window.__fusionTrace.some(({ direction, data }) => direction === "out" &&
        data.id > after && ["plane", "resize", "construct", "fusion"].includes(data.kind)), [cutoff, base.residencyId]), true);
    assert.deepEqual(remote.offsets, [0, 3]);
    assert.deepEqual(remote.requests.slice(1).sort(), remote.uids);
    remote.mismatch = false;
    remote.requests.splice(1);
    remote.offsets.length = 0;
    cutoff = await sentThrough();
    console.log(`F-254 Tier ${tier}: mismatched encoded SOP refused, detached bodies released, and acquired RGBA preserved`);
  }
  if (remote) {
    await receipt?.reachRemoteOverlay(page);
    await page.locator("#remote-fusion").click();
    await page.locator("#source-dicomweb").click();
  } else {
    if (receipt) await receipt.reachOverlay(page);
    await choosePicker(page, cell.locator(".fusion-overlay"), direct ? { label: "Folder series 2" } : "1");
  }
  if (remote && cpu) {
    await page.waitForFunction(() => document.getElementById("status")?.textContent.includes("tier-c-unavailable"));
    assert.deepEqual(remote.requests, [remote.selected]);
    assert.deepEqual(remote.offsets, []);
    assert.deepEqual(await capturePlane(page, 0), baseBefore);
    assert.equal(await page.evaluate((after) => window.__fusionTrace.some(({ direction, data }) => direction === "out" &&
      data.id > after && ["plane", "resize", "construct", "remote-bytes", "fusion-prepare", "fusion"].includes(data.kind)), cutoff), false);
    console.log("F-254 Tier C refused the direct DICOMweb overlay before inventory, staging or drawing");
    return;
  }
  const command = direct && cpu ? "fusion-local-claim" : "fusion-prepare";
  const prepare = await waitExchange(page, { command, reply: "fusionPrepared", after: cutoff });
  assert.equal(prepare.request.viewport, 0);
  assert.equal(prepare.request.generation, base.generation);
  if (command === "fusion-prepare") {
    assert.equal(prepare.request.back.residencyId, base.residencyId);
    if (baseRemote) assert.equal(prepare.request.back.series, baseSeries);
    assert.equal(prepare.request.front.residencyId, direct ? 0 : front.residencyId);
  }
  const staged = await page.evaluate(([after, detached]) => window.__fusionTrace.some(({ direction, data }) =>
    direction === "out" && data.id > after && (["bytes", "construct"].includes(data.kind) ||
      (!detached && data.kind === "fusion-local-claim"))), [cutoff, direct]);
  assert.equal(staged, false, "fusion neither restages nor relinks the ordinary base cell");
  if (cpu) {
    assert.equal(prepare.reply.ok, false);
    assert.equal(prepare.reply.name, "tier-c-unavailable");
    assert.ok(gpu.length > 0 && gpu.every((line) => !line.includes("device ok") && !line.endsWith(" resolved")));
    assert.deepEqual(await capturePlane(page, 0), baseBefore);
    if (peerBefore) assert.deepEqual(await capturePlane(page, 1), peerBefore);
    assert.equal(await page.evaluate(() => window.__fusionTrace.some(({ direction, data }) =>
      direction === "out" && ["fusion", "fusion-local-bytes"].includes(data.kind))), false);
    assert.equal(await page.evaluate((after) => window.__fusionTrace.some(({ direction, data }) =>
      direction === "out" && data.id > after && ["plane", "resize"].includes(data.kind)), cutoff), false,
    "The refused overlay did not request a replacement acquired bitmap.");
    if (receipt) {
      const owner = await localFusionOwner(page, null);
      assert.deepEqual(prepare.request.back, owner.back);
      assert.deepEqual(prepare.request.front, owner.front);
      assert.equal(prepare.request.generation, owner.generation);
      const provider = await receipt.provider(page, owner);
      receipt.settle({
        owner, provider, devices: gpu, refusal: prepare.reply.name, noReplacement: true,
        canvas: { before: baseBefore, after: await capturePlane(page, 0) },
        peer: { before: peerBefore, after: await capturePlane(page, 1) },
      });
    }
    console.log("F-254 Tier C refused fusion before staging or drawing and preserved the acquired display");
    return;
  }
  assert.equal(gpu.some((line) => line.includes("device ok")), tier === "A", JSON.stringify(gpu));
  if (tier === "B") {
    assert.ok(gpu.some((line) => line.includes("WebGL2") && !/swiftshader|llvmpipe|software/i.test(line)), JSON.stringify(gpu));
  }
  assert.equal(prepare.reply.ok, true, prepare.reply.name);
  let remoteStage;
  if (remote) {
    assert.equal(prepare.request.initialFrontWindow, true);
    assert.deepEqual(prepare.reply.initialFrontWindow, { centre: 35, width: 2, invert: 0, function: 0 });
    assert.deepEqual(remote.offsets, [0, 3]);
    assert.deepEqual(remote.requests.slice(1).sort(), remote.uids);
    const staged = await page.evaluate((after) => window.__fusionTrace.filter(({ direction, data }) => direction === "out" &&
      data.id > after && data.kind === "remote-bytes").map(({ data }) => [data.series, data.index, data.expected]), cutoff);
    assert.deepEqual(staged.sort((left, right) => left[1] - right[1]), remote.uids.map((uid, index) =>
      [prepare.request.front.series, index, [STUDY, remote.seriesUid, uid]]));
    if (receipt) remoteStage = { staged, offsets: [...remote.offsets], requests: [...remote.requests],
      initialWindow: prepare.reply.initialFrontWindow, preparedSerial: String(prepare.reply.serial),
      generation: prepare.request.generation, back: prepare.request.back, front: prepare.reply.front,
      detachedBeforePrepare: prepare.request.front.residencyId === 0, preparesFrontWindow: prepare.request.initialFrontWindow };
    assert.equal(await page.evaluate((remoteBase) => Boolean(remoteStagedMeta) &&
      (remoteBase ? Boolean(remoteOwner && viewports[0].mprRemote?.shown) : !remoteOwner && !viewports[0].remoteDisplayed), remoteBase), true);
  } else if (direct) await checkDetachedStaging(page, cutoff, prepare);
  const initial = await waitExchange(page, { command: "fusion", reply: "fusionFacts", after: prepare.request.id });
  assert.equal(initial.reply.ok, true, initial.reply.name);
  assert.equal(initial.request.mode, rotated ? 1 : 0);
  assert.equal(initial.request.index, baseIndex);
  assert.equal(initial.request.front.centre, 35);
  assert.equal(initial.request.front.width, 2);
  assert.equal(initial.reply.serial, prepare.reply.serial);
  assert.deepEqual([initial.reply.width, initial.reply.height], [2, 2]);
  assert.ok(initial.reply.sampleUploads > 0n);
  assert.equal(initial.reply.ready, true);
  const absentFront = absentOverlay ? 4 : 0;
  assert.deepEqual([initial.reply.absentBack, initial.reply.absentFront], [0, absentFront]);
  await cell.locator(".fusion-readiness").waitFor({ state: "visible" });
  assert.equal(await cell.locator(".fusion-readiness").textContent(),
    `Ready · Base 0 of 4 absent · Overlay ${absentFront} of 4 absent`);
  if (absentOverlay) {
    await checkAbsentOverlay(page, initial);
    console.log(`F-254 Tier ${tier}: four absent overlay samples left four physical base-only pixels at 191`);
    return;
  }

  await choosePicker(page, cell.locator('select[aria-label="Fusion overlay palette"]'), "1");
  const stops = await waitExchange(page, { command: "fusion", reply: "fusionFacts", after: initial.request.id, opacity: 0.5, preset: 1 });
  assert.equal(stops.reply.ok, true, stops.reply.name);
  const opacity = cell.locator('input[aria-label="Fusion overlay opacity"]');
  const halfPixels = receipt ? await checkPixels(page, stops.reply.rect, [0, 128, 255, 255], true) : null;
  if (receipt && !remote) await receipt.reachOpacity(page);
  const postQuarter = () => opacity.evaluate((input) => {
    input.valueAsNumber = 0.25;
    input.dispatchEvent(new window.Event("input", { bubbles: true }));
  });
  await postQuarter();
  const quarter = await waitExchange(page, { command: "fusion", reply: "fusionFacts", after: stops.request.id, opacity: 0.25, preset: 1 });
  assert.equal(quarter.reply.ok, true, quarter.reply.name);
  assert.equal(quarter.request.back.opacity, 1);
  assert.equal(quarter.reply.ready, true);
  assert.deepEqual([quarter.reply.absentBack, quarter.reply.absentFront], [0, 0]);
  assert.equal(quarter.reply.sampleUploads, stops.reply.sampleUploads, "opacity keeps the exact sampled planes");
  assert.equal(quarter.reply.submissions, stops.reply.submissions + 1n);
  if (rotated) {
    assert.equal(quarter.reply.rect[3], 2 * quarter.reply.rect[2], "the patient-axial rectangle fits the transposed 1:2 physical extent");
    await checkPixels(page, quarter.reply.rect, [255, 0, 255, 64]);
    let after = quarter.request.id;
    for (const expected of ROTATED_POINTS) after = await checkFusionProbe(page, quarter, after, expected);
    console.log(`F-254 Tier ${tier}: rotated patient-axial flip and transpose retained the 1:2 fit, four physical pixels and four scalar probes`);
    return;
  }
  assert.equal(quarter.reply.rect[2], 2 * quarter.reply.rect[3], "the device rectangle fits the base's 2:1 physical extent");
  const quarterPixels = await checkPixels(page, quarter.reply.rect, [0, 64, 255, 255], Boolean(receipt));
  if (peerBefore) assert.deepEqual(await capturePlane(page, 1), peerBefore);
  if (refusals) {
    const held = await capturePlane(page, 0);
    await checkPublicRefusal(page, 1, "Folder series 1", "fusion-active");
    assert.deepEqual(await capturePlane(page, 0), held);
    await checkPixels(page, quarter.reply.rect, [0, 64, 255, 255]);
    console.log(`F-254 Tier ${tier}: named oblique and second-fused-cell refusals kept both physical panes`);
  }
  if (allProbes) {
    let after = quarter.request.id;
    for (const expected of FUSION_POINTS) after = await checkFusionProbe(page, quarter, after, expected);
    console.log(`F-254 Tier ${tier}: the public probes returned overlay values 30, 35, 40 and 45 on the four patient points`);
  } else if (direct && !recovery) await checkFusionProbe(page, quarter);

  await postQuarter();
  await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  const later = await page.evaluate((after) => window.__fusionTrace.filter(({ direction, data }) =>
    direction === "out" && data.id > after && ["fusion", "fusion-prepare", "bytes", "construct"].includes(data.kind)), quarter.request.id);
  assert.deepEqual(later, [], "an equal settled opacity does not post another draw or start staging");
  const unchangedPixels = await checkPixels(page, quarter.reply.rect, [0, 64, 255, 255], Boolean(receipt));
  if (receipt && remote) {
    const expected = { serial: String(quarter.reply.serial), opacity: 0.25 };
    const source = await remoteFusionOwner(page, expected);
    const { owner } = source;
    const provider = await receipt.provider(page, owner);
    const canvas = { before: baseBefore, after: await capturePlane(page, 0) };
    assert.deepEqual(await remoteFusionOwner(page, expected), source);
    receipt.settle({ owner, source, remoteStage, provider, devices: gpu, canvas, half: fusionFrame(stops, halfPixels),
      quarter: fusionFrame(quarter, quarterPixels), unchanged: unchangedPixels });
  } else if (receipt) {
    const expected = { serial: String(quarter.reply.serial), opacity: 0.25 };
    const owner = await localFusionOwner(page, expected);
    const provider = await receipt.provider(page, owner);
    const canvas = { before: baseBefore, after: await capturePlane(page, 0) };
    const peer = { before: peerBefore, after: await capturePlane(page, 1) };
    assert.deepEqual(await localFusionOwner(page, expected), owner);
    receipt.settle({ owner, provider, devices: gpu, canvas, peer, half: fusionFrame(stops, halfPixels),
      quarter: fusionFrame(quarter, quarterPixels), unchanged: unchangedPixels });
  }
  if (independentVoi) {
    await checkIndependentVoi(page, quarter);
    console.log(`F-254 Tier ${tier}: separate base and overlay windows and inversions changed the exact physical pixels without resampling`);
  }
  if (forgottenFile) {
    await checkForgottenBaseFile(page, quarter, folder, peerBefore);
    console.log(`F-254 Tier ${tier}: an actual changed file forgot the base lease, released fusion and kept the unrelated pane`);
    return;
  }
  if (lifetime) {
    const redrawn = await checkFusionLifetime(page, quarter, baseBefore, front);
    await checkFolderForget(page, redrawn, folder);
    console.log(`F-254 Tier ${tier}: generation retirement and folder forget rejected late actual facts and a fresh pair drew`);
    return;
  }
  if (resize) await fusionResize(page, tier, quarter, gpu, peerBefore);
  if (recovery) await fusionDeviceRecovery(page, quarter, gpu, peerBefore, remote);
  if (terminal) await fusionTerminalFault(page, tier, quarter, gpu, peerBefore);
  if (baseRemote) {
    assert.deepEqual(await shownRemote(), heldRemote);
    assert.deepEqual([...baseRemote.requests].sort(), baseRemote.uids);
    const after = await sentThrough();
    await cell.locator(".fusion-close").click();
    const released = await waitExchange(page, { command: "fusion-release", reply: "status", after });
    assert.equal(released.request.serial, quarter.reply.serial);
    assert.equal(released.reply.ok, true, released.reply.name);
    const returned = await waitExchange(page, { command: "plane", reply: "facts", after: released.request.id });
    assert.equal(returned.reply.ok, true, returned.reply.name);
    assert.equal(returned.request.series, baseSeries);
    assert.equal(returned.reply.residencyId, base.residencyId);
    assert.equal(returned.request.index, 1);
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    assert.deepEqual(await capturePlane(page, 0), baseBefore);
    if (!await page.locator("#remote").isVisible()) await page.locator("#source-dicomweb").click();
    await choosePicker(page, cell.locator(".mpr-select"), "stack");
    await remoteCanvas.waitFor({ state: "visible" });
    assert.deepEqual(await captureCanvas(remoteCanvas), heldStack);
    assert.deepEqual(await shownRemote(), heldRemote);
    await page.locator("#remote-local").click();
    await page.waitForFunction(() => !remoteOwner && !viewports[0].remoteDisplayed && !viewports[0].mprFusion);
    assert.deepEqual([...baseRemote.requests].sort(), baseRemote.uids);
    console.log(`F-254 Tier ${tier}: held DICOMweb base fused without restaging and returned to its exact acquired bitmap`);
  }
  console.log(`F-254 Tier ${tier}: public ${remote ? "DICOMweb" : "local"} fusion displayed RGBA 0, 64, 255, 255 at the four fitted pixel centers and reused its sampled planes`);
  if (direct) console.log(`F-254 detached ${remote ? "DICOMweb" : "folder"} overlay staged three slices and the public pointer reported Base 1, Overlay 35 at (1, 0, 2)`);
}

async function main() {
  for (const asset of ["crates/ocelli-wasm/pkg-volume/ocelli_wasm_bg.wasm", "packages/core/dist/bulk.js"]) {
    if (!existsSync(repoPath(asset))) throw new Error(`build the release viewer assets first (${asset} is missing)`);
  }
  const tierArguments = [["--tier-a", "A"], ["--tier-b", "B"], ["--tier-c", "C"]];
  const selectedTiers = tierArguments.filter(([flag]) => process.argv.includes(flag));
  if (selectedTiers.length > 1) throw new Error("choose one F-254 browser tier");
  const tier = selectedTiers[0]?.[1] ?? "A";
  const remote = process.argv.includes("--direct-remote");
  const remoteBase = process.argv.includes("--remote-base");
  const direct = remoteBase || remote || process.argv.includes("--direct-local");
  const resize = process.argv.includes("--resize");
  const recovery = process.argv.includes("--recover");
  const terminal = process.argv.includes("--terminal-fault");
  const allProbes = process.argv.includes("--all-probes");
  const absentOverlay = process.argv.includes("--absent-overlay");
  const independentVoi = process.argv.includes("--independent-voi");
  const rotated = process.argv.includes("--rotated");
  const refusals = process.argv.includes("--refusals");
  const lifetime = process.argv.includes("--lifetime");
  const forgottenFile = process.argv.includes("--forgotten-file");
  const handControls = [allProbes, absentOverlay, independentVoi, rotated].filter(Boolean).length;
  if (handControls && (!direct || remote || remoteBase || tier === "C" ||
      resize || recovery || terminal || handControls > 1)) {
    throw new Error("the hand fixture controls each require the isolated GPU --direct-local route");
  }
  const ownershipControls = [refusals, lifetime, forgottenFile].filter(Boolean).length;
  if (ownershipControls && (direct || tier === "C" || resize || recovery || terminal || handControls || ownershipControls > 1)) {
    throw new Error("ownership and refusal controls each require the isolated GPU two-cell route");
  }
  if (resize && (direct || tier === "C")) throw new Error("resize controls require an admitted GPU pair in two cells");
  if (recovery && (resize || tier !== "A")) throw new Error("device recovery control requires Tier A without other injections");
  if (terminal && (direct || resize || recovery || tier === "C")) {
    throw new Error("terminal GPU fault control requires the two-cell route without other injections");
  }
  const { chromium } = await loadPlaywright();
  const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  if (runId) {
    const tierFlag = `--tier-${tier.toLowerCase()}`;
    assert.ok(!remote || (tier !== "C" && !remoteBase));
    assert.deepEqual(process.argv.slice(2), remote ? ["--direct-remote", tierFlag] : [tierFlag],
      "named Fusion receipt requires the exact isolated tier invocation");
  }
  const binary = runId ? process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY
    : process.env.F254_VIEWER_BINARY ?? await ensureViewerBinary("release", true);
  assert(binary, "named fusion requires the frozen release viewer");
  async function run(selectedTier, arm) {
    let receipt;
    const folder = mkdtempSync(join(tmpdir(), "ocelli-f254-fusion-"));
    try {
      writeFusionFolder(folder, remoteBase || !remote, remoteBase && !remote, 8, rotated);
      const server = await startViewer(binary, remoteBase || remote ? {
        OCELLI_VIEWER_STUDIES_SERVICE_URL: REMOTE,
        OCELLI_VIEWER_WADO_URI_URL: `${REMOTE}/wado`,
      } : undefined);
      try {
        if (runId) receipt = await createFusionReceipt({ runId, binary, viewerUrl: server.url, remote, arm,
          assets: JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) });
        const browser = await chromium.launch({ args: { A: GPU_ARGS, B: WEBGL_ARGS, C: TIER_C_ARGS }[selectedTier] });
        try {
          await fusedDisplay(browser, server.url, folder, { tier: selectedTier, direct, detachedRemote: remote, remoteBase,
            resize, recovery, terminal, allProbes, absentOverlay, independentVoi, rotated, refusals, lifetime, forgottenFile, receipt });
          if (receipt) await receipt.verify();
        } finally {
          await browser.close();
        }
      } finally {
        await stopViewer(server.child);
      }
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
    if (receipt) await receipt.finish();
  }

  if (runId && !remote && tier === "A") {
    await run("A", "A");
    await run("C", "C");
  } else {
    await run(tier);
  }
}

if (isEntryPoint(import.meta.url)) await main();
