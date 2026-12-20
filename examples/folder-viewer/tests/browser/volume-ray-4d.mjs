// F-124. Generated temporal markers exercised through the real folder and volume workers.
/* global seriesList, loadSeries, setLayout, volumeSetRayControls, volumeWarmTime */
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ensureViewerBinary, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { choosePicker } from "./select-picker.mjs";
import { GPU_ARGS, GPU_COUNT_WRAP, TIER_C_ARGS } from "./gpu_env.mjs";
import { LIFECYCLE_WRAP, WEBGL_COUNT_WRAP, lateResizeControl, observedTier, signedSlice } from "./volume-ray.mjs";

const totalTimes = 12;
const totalSlices = 8;
const cell = (viewport) => `.cell[data-cell="${viewport}"]`;

function writeFixture(folder) {
  let largestSource = 0;
  // Spatial-major input exercises the Rust inverse map when each slice has all the times.
  for (let slice = 0; slice < totalSlices; slice++) {
    for (let time = 0; time < totalTimes; time++) {
      const index = slice * totalTimes + time;
      const marker = (x, y) => x > 8 && x < 54 && y > 8 && y < 54
        ? -55 + time * 24 + slice * 3
        : -75 + ((x + y) % 7);
      const body = signedSlice(60, index, 64, 64, marker, { position: time + 1, count: totalTimes, slice });
      largestSource = Math.max(largestSource, body.length);
      writeFileSync(join(folder, `synthetic-${String(index).padStart(2, "0")}.dcm`), body);
    }
  }
  // The largest raw time group bounds its native U16 samples plus retained source headers.
  return largestSource * totalSlices;
}

function writeEnhancedFixture(folder) {
  const frames = [];
  for (let slice = 0; slice < totalSlices; slice++) {
    for (let position = 1; position <= totalTimes; position++) frames.push({ position, slice });
  }
  const marker = (x, y, frame) => x > 8 && x < 54 && y > 8 && y < 54
    ? -55 + (frame.position - 1) * 24 + frame.slice * 3
    : -75 + ((x + y) % 7);
  writeFileSync(join(folder, "enhanced-synthetic.dcm"),
    signedSlice(61, 0, 64, 64, marker, { frames, count: totalTimes }));
}

async function readCanvas(page, viewport = 0) {
  return page.locator(`${cell(viewport)} canvas.mpr-plane`).evaluate((canvas) => {
    const copy = document.createElement("canvas");
    copy.width = 64;
    copy.height = 64;
    const context = copy.getContext("2d");
    context.drawImage(canvas, 0, 0, copy.width, copy.height);
    const image = context.getImageData(0, 0, copy.width, copy.height);
    const hash = image.data.reduce((result, byte) => Math.imul(result ^ byte, 16777619) >>> 0, 2166136261);
    return { hash, marker: image.data[(32 * copy.width + 32) * 4] };
  });
}

async function settled(page, viewport, time) {
  await page.waitForFunction(([v, t]) => {
    const vp = viewports[v];
    return vp?.mprTimeCount === 12 && vp.mprTime === t && Boolean(vp.mprShownSnap) && !vp.mprTimeAttempt;
  }, [viewport, time]);
  const rail = page.locator(`${cell(viewport)} .mpr-time-readout`);
  assert.equal(await rail.textContent(), `${time + 1} of ${totalTimes}`);
}

async function setTime(page, viewport, time) {
  await page.locator(`${cell(viewport)} .mpr-time`).evaluate((rail, value) => {
    rail.value = String(value);
    rail.dispatchEvent(new Event("change", { bubbles: true }));
  }, time);
}

async function mode(page, viewport, name) {
  await choosePicker(page, page.locator(`${cell(viewport)} .mpr-select`), name);
}

function observeWorker() {
  const Worker = window.Worker;
  window.temporalTrace = [];
  window.Worker = class extends Worker {
    constructor(url, options) {
      super(url, options);
      if (!String(url).includes("volume-worker.js")) return;
      this.addEventListener("message", ({ data }) => {
        if (data.times > 1 || data.ok === false) {
          const { id, viewport, kind, ok, name, time, times, residencyId, preload, readyTimes,
            decodedBytes, stagedBytes, speculativePromotions, misses } = data;
          window.temporalTrace.push({ id, viewport, kind, ok, name, time, times, residencyId, preload, readyTimes,
            decodedBytes, stagedBytes, speculativePromotions, misses });
        }
      });
    }
    set onmessage(receive) {
      super.onmessage = (event) => {
        if (window.refusedTemporalConstruct !== undefined && event.data.id === window.refusedTemporalConstruct) {
          delete window.refusedTemporalConstruct;
          receive(new window.MessageEvent("message", { data: {
            ...event.data, kind: "status", ok: false, name: "temporal-residency-exceeded",
          } }));
          return;
        }
        const hold = window.temporalHold;
        if (hold && event.data.kind === hold.kind && event.data.viewport === 0 && event.data.time === hold.time &&
            (!hold.stage || event.data.id === hold.stageId)) {
          window.temporalHold = null;
          window.deliverTemporalReply = () => receive(event);
          return;
        }
        receive(event);
      };
    }
    postMessage(data, transfers) {
      if (data.kind === "time-construct" && !data.preload && data.viewport === 0 &&
          data.time === window.refuseTemporalTime) {
        delete window.refuseTemporalTime;
        window.refusedTemporalConstruct = data.id;
      }
      if (data.kind === "time-stage") {
        const hold = window.temporalHold;
        if (hold?.stage && data.viewport === 0 && data.time === hold.time) hold.stageId = data.id;
        window.temporalTrace.push({ kind: "time-stage", viewport: data.viewport, time: data.time, frames: data.frames.length / 2 });
      }
      if (data.kind === "ray" && Number.isInteger(data.time)) {
        window.temporalTrace.push({ kind: "ray-request", viewport: data.viewport, time: data.time });
      }
      if (data.kind === "plane" && Number.isInteger(data.time)) {
        window.temporalTrace.push({ kind: "plane-request", id: data.id,
          viewport: data.viewport, time: data.time, mode: data.mode });
      }
      return super.postMessage(data, transfers);
    }
  };
}

async function priceAfterTimeRefusal(page, held) {
  const form = page.getByRole("group", { name: "Chunk cost" });
  const zoom = form.getByRole("spinbutton", { name: "Proposed zoom" });
  const preview = form.getByRole("button", { name: "Preview" });
  const apply = form.getByRole("button", { name: "Apply" });
  const estimate = form.getByRole("status");
  await zoom.fill("1.5");
  await preview.click();
  await estimate.filter({ hasText: "Estimated footprint" }).waitFor();
  await page.evaluate(() => { window.refuseTemporalTime = 5; });
  await setTime(page, 0, 5);
  await page.getByText("The volume memory budget could not admit the requested timepoint.").waitFor();
  await settled(page, 0, 0);
  assert.deepEqual(await readCanvas(page), held, "an early timepoint refusal retains the priced frame");
  assert.equal(await estimate.textContent(), "", "the old estimate was cleared");
  assert.equal(await apply.isEnabled(), false);
  assert.equal(await preview.isEnabled(), true, "Preview returns for the held timepoint after construct refusal");
  await zoom.fill("1");
  await preview.click();
  await estimate.filter({ hasText: "Estimated footprint" }).waitFor();
  const before = await page.evaluate(() => viewports[0].mprRayFacts.id);
  await apply.click();
  await page.waitForFunction((id) => viewports[0].mprRayFacts?.id > id && viewports[0].mprRayFacts?.time === 0, before);
  assert.deepEqual(await readCanvas(page), held, "pricing and applying the held full view keeps its pixels");
}

function observeIndirectionWrites() {
  const tables = new WeakMap();
  let next = 0;
  const record = (texture, data) => {
    const table = tables.get(texture);
    if (table && ArrayBuffer.isView(data) && data.byteLength >= 4) {
      const cell = new DataView(data.buffer, data.byteOffset, data.byteLength).getUint32(0, true);
      console.log(`[gpucount] temporal table ${table} cell ${cell}`);
    }
  };
  if (!globalThis.navigator.gpu) {
    const wrapped = new WeakSet();
    const context = globalThis.OffscreenCanvas.prototype.getContext;
    globalThis.OffscreenCanvas.prototype.getContext = function (kind, ...args) {
      const gl = context.call(this, kind, ...args);
      if (kind !== "webgl2" || !gl || wrapped.has(gl)) return gl;
      wrapped.add(gl);
      const storage = gl.texStorage3D;
      gl.texStorage3D = function (target, levels, format, ...dimensions) {
        if (target === gl.TEXTURE_3D && format === gl.R32UI) {
          const texture = gl.getParameter(gl.TEXTURE_BINDING_3D);
          if (texture) tables.set(texture, ++next);
        }
        return storage.call(this, target, levels, format, ...dimensions);
      };
      const write = gl.texSubImage3D;
      gl.texSubImage3D = function (...fields) {
        if (fields[0] === gl.TEXTURE_3D) record(gl.getParameter(gl.TEXTURE_BINDING_3D), fields[10]);
        return write.apply(this, fields);
      };
      return gl;
    };
    return;
  }
  if (!globalThis.GPUDevice || !globalThis.GPUQueue) return;
  const create = globalThis.GPUDevice.prototype.createTexture;
  globalThis.GPUDevice.prototype.createTexture = function (descriptor) {
    const texture = create.call(this, descriptor);
    if (descriptor.label === "ocelli ray indirection") tables.set(texture, ++next);
    return texture;
  };
  const write = globalThis.GPUQueue.prototype.writeTexture;
  globalThis.GPUQueue.prototype.writeTexture = function (destination, data, ...rest) {
    record(destination.texture, data);
    return write.call(this, destination, data, ...rest);
  };
}

async function armRefusal(page) {
  await page.evaluate(async () => {
    const channel = new globalThis.BroadcastChannel("ocelli-f255-resize-control");
    try {
      const armed = new Promise((resolve) => { channel.onmessage = resolve; });
      channel.postMessage({ kind: "refuse resize", count: 1 });
      await armed;
    } finally {
      channel.close();
    }
  });
}

async function entry() {
  const tier = process.env.OCELLI_F255_TIER ?? "A";
  assert.ok(["A", "B", "C"].includes(tier), "the temporal test expects tier A, B or C");
  const equipped = process.env.OCELLI_F262_EQUIPPED === "1";
  const { chromium } = await loadPlaywright();
  const binary = process.env.F255_VIEWER_BINARY ?? await ensureViewerBinary("release", true);
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f124-temporal-"));
  let server;
  let browser;
  try {
    const classic = join(folder, "classic");
    const enhanced = join(folder, "enhanced");
    mkdirSync(classic);
    mkdirSync(enhanced);
    const timeBytesBound = writeFixture(classic);
    writeEnhancedFixture(enhanced);
    const webGlArgs = ["--use-gl=angle", process.platform === "darwin" ? "--use-angle=metal" : "--use-angle=vulkan", "--ignore-gpu-blocklist"];
    const cpuArgs = equipped ? ["--disable-3d-apis", "--disable-gpu", "--disable-webgl"] : TIER_C_ARGS;
    const args = tier === "C" ? cpuArgs : tier === "B" ? webGlArgs : equipped ? [] : GPU_ARGS;
    server = await startViewer(binary);
    browser = await chromium.launch({ ...(equipped ? { channel: "chrome" } : {}), headless: !equipped, args });
    if (equipped) assert.equal(browser.version(), process.env.OCELLI_F262_CHROME_VERSION);
    const page = await browser.newPage({ viewport: { width: 1200, height: 820 } });
    page.setDefaultTimeout(45_000);
    const adapter = [];
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    page.on("console", (message) => {
      if (message.text().startsWith("[gpucount]")) adapter.push(message.text());
    });
    await page.route("**/volume-worker.js", async (route) => {
      const response = await route.fetch();
      const source = await response.text();
      const forceWebGl = tier === "B" ? 'Object.defineProperty(self.navigator, "gpu", { value: undefined });\n' : "";
      const refusal = tier === "C" ? "" : `(${lateResizeControl.toString()})();\n`;
      const recovery = tier === "A" ? LIFECYCLE_WRAP : "";
      const tables = tier === "C" ? "" : `(${observeIndirectionWrites.toString()})();\n`;
      await route.fulfill({ response, body: forceWebGl + GPU_COUNT_WRAP + WEBGL_COUNT_WRAP + refusal + recovery + tables + source });
    });
    await page.addInitScript(observeWorker);
    try {
      await page.goto(server.url);
      await page.locator("#folder").setInputFiles(classic);
      await page.waitForFunction(() => viewports[0]?.seriesKey && seriesList[0]?.timeAxis?.timeGroups.length === 12);
      const mapping = await page.evaluate(() => seriesList[0].timeAxis);
      assert.equal(mapping.inverse.length, totalTimes * totalSlices);
      for (const [time, slices] of mapping.timeGroups.entries()) {
        assert.equal(slices.length, totalSlices);
        for (const [slice, index] of slices.entries()) assert.deepEqual(mapping.inverse[index], [time, slice]);
      }
      if (tier === "C") {
        await mode(page, 0, "ray");
        await page.waitForFunction(() => window.temporalTrace.some(({ name }) => name === "tier-c-unavailable"));
        await mode(page, 0, "axial");
      } else {
        await mode(page, 0, "ray");
      }
      await settled(page, 0, 0);
      const readState = () => page.evaluate(() => {
        const vp = viewports[0];
        return { slice: vp.mprIndex, camera: vp.mprRayControls, window: vp.mprWindow };
      });
      const initial = await readCanvas(page);
      const state = await readState();
      const slider = page.getByRole("slider", { name: "Volume timepoint" }).first();
      await page.waitForFunction(() => window.temporalTrace.some(({ time, preload }) => time === 1 && preload));
      await slider.focus();
      await slider.press("ArrowRight");
      await settled(page, 0, 1);
      for (let time = 2; time < totalTimes; time++) {
        await setTime(page, 0, time);
        await settled(page, 0, time);
      }
      const last = await readCanvas(page);
      assert.notEqual(last.hash, initial.hash);
      assert.ok(last.marker > initial.marker, "the independent time 12 marker must brighten");
      assert.deepEqual(await readState(), state, "time changes preserve slice, camera and window");
      await setTime(page, 0, 0);
      await settled(page, 0, 0);
      assert.deepEqual(await readCanvas(page), initial, "an evicted timepoint reproduces its original pixels");
      if (tier !== "C") {
        const tableWrites = adapter.flatMap((line) => {
          const match = /temporal table (\d+) cell (\d+)/u.exec(line);
          return match ? [{ table: match[1], cell: match[2] }] : [];
        });
        assert.ok(tableWrites.length >= totalTimes);
        assert.equal(new Set(tableWrites.map(({ table }) => table)).size, 1, "time rewrites the same GPU table");
        assert.ok(new Set(tableWrites.map(({ cell }) => cell)).size > 1, "different times address different atlas cells");
      }

      if (tier !== "C") {
        await priceAfterTimeRefusal(page, initial);
        const beforeRefusal = adapter.length;
        await armRefusal(page);
        await setTime(page, 0, 5);
        await page.waitForFunction(() => !viewports[0]?.mprTimeAttempt);
        assert.equal(await page.evaluate(() => viewports[0].mprTime), 0);
        assert.ok(adapter.slice(beforeRefusal).some((line) => line.includes("refused one valid resize")));
        assert.deepEqual(await readCanvas(page), initial, "a late GPU refusal preserves the displayed pixels");
        assert.deepEqual(await readState(), state, "a late GPU refusal preserves all displayed controls");
        await setTime(page, 0, 5);
        await settled(page, 0, 5);
        const raceStart = await page.evaluate(() => {
          window.temporalHold = { kind: "rayFacts", time: 6 };
          return window.temporalTrace.length;
        });
        await setTime(page, 0, 6);
        await page.waitForFunction(() => typeof window.deliverTemporalReply === "function");
        await page.evaluate(async () => {
          volumeSetRayControls(viewports[0], { azimuthDeg: 8 });
          await new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve)));
        });
        assert.equal(await page.evaluate((start) => window.temporalTrace.slice(start)
          .filter(({ kind, viewport, time }) => kind === "ray-request" && viewport === 0 && time === 6).length, raceStart), 1);
        await armRefusal(page);
        await page.evaluate(() => { window.deliverTemporalReply(); delete window.deliverTemporalReply; });
        await settled(page, 0, 6);
        await page.waitForFunction((start) => {
          const race = window.temporalTrace.slice(start);
          const accepted = race.find(({ kind, time }) => kind === "rayFacts" && time === 6);
          return accepted && race.some(({ id, name }) =>
            (name === "ray-not-presented" || name === "graph-refused") && id > accepted.id);
        }, raceStart);
        assert.equal(await page.evaluate(() => viewports[0].mprTime), 6, "a later refusal keeps the time that really drew");
        const appearance = page.locator(`${cell(0)} [data-volume-appearance]`);
        await appearance.locator("summary").click();
        await choosePicker(page, appearance.locator("[data-ray-opacity]"), "ramp");
        await page.waitForFunction(() => viewports[0].mprRayAppearance?.opacity === "ramp");
        const modeRace = await page.evaluate(() => {
          window.temporalHold = { kind: "rayFacts", time: 7 };
          return window.temporalTrace.length;
        });
        await setTime(page, 0, 7);
        await page.waitForFunction(() => typeof window.deliverTemporalReply === "function");
        await mode(page, 0, "axial");
        assert.equal(await page.evaluate(() => viewports[0].mprMode), "ray", "the mode waits for the time receipt");
        const beforeModeRefusal = adapter.length;
        await armRefusal(page);
        await page.evaluate(() => { window.deliverTemporalReply(); delete window.deliverTemporalReply; });
        await settled(page, 0, 7);
        await page.waitForFunction((start) => {
          const race = window.temporalTrace.slice(start);
          const accepted = race.find(({ kind, time }) => kind === "rayFacts" && time === 7);
          const axial = accepted && race.find(({ id, kind, mode, time, viewport }) =>
            kind === "plane-request" && mode === 1 && time === 7 && viewport === 0 && id > accepted.id);
          return axial && race.some(({ id, ok }) => ok === false && id === axial.id) &&
            viewports[0].mprMode === "ray" && viewports[0].mprRayFacts?.time === 7 &&
            viewports[0].mprRayFacts?.residencyId === accepted.residencyId;
        }, modeRace);
        assert.ok(adapter.slice(beforeModeRefusal).some((line) => line.includes("refused one valid resize")));
        assert.equal(await appearance.locator("[data-ray-opacity]").inputValue(), "ramp");
        assert.equal(await page.evaluate(() => viewports[0].mprRayAppearanceFlight), null);
      }
      const trace = await page.evaluate(() => window.temporalTrace);
      if (tier !== "C") {
        const sweep = trace.filter(({ kind }) => kind === "rayFacts");
        assert.ok(sweep.some((ray, index) => {
          const preceding = sweep[index - 1];
          return preceding && ray.time === preceding.time + 1 &&
            ray.speculativePromotions > preceding.speculativePromotions && ray.misses === preceding.misses;
        }), "a time step promotes prefetched GPU cells without uploading them again");
      }
      const constructs = trace.filter(({ readyTimes }) => readyTimes !== undefined);
      assert.ok(constructs.some(({ preload }) => preload), "a ready neighbour was constructed");
      assert.ok(constructs.every(({ readyTimes, stagedBytes }) => readyTimes <= 2 && stagedBytes === 0));
      const decodedPeak = Math.max(...constructs.map(({ decodedBytes }) => decodedBytes));
      assert.ok(decodedPeak <= timeBytesBound * 2,
        `decoded high-water mark ${decodedPeak} exceeds two time groups of ${timeBytesBound} bytes`);
      assert.ok(trace.filter(({ kind, time }) => kind === "time-stage" && time === 0).length >= totalSlices * 2,
        "returning to the evicted timepoint stages it again");
      assert.equal(observedTier(adapter), tier, JSON.stringify(adapter));
      if (tier === "A") assert.ok(adapter.some((line) => line.includes("device ok ocelli device")));
      await page.evaluate(() => {
        setLayout(2, 1);
        return loadSeries(viewports[1], viewports[0].seriesKey);
      });
      await mode(page, 1, tier === "C" ? "axial" : "ray");
      const secondStart = await page.evaluate(() => seriesList[0].timeAxis.inverse[viewports[1].mprStackIndex][0]);
      await settled(page, 1, secondStart);
      const left = await readCanvas(page, 0);
      const right = await readCanvas(page, 1);
      const different = secondStart === 9 ? 8 : 9;
      await setTime(page, 1, different);
      await settled(page, 1, different);
      assert.notEqual((await readCanvas(page, 1)).hash, right.hash);
      assert.deepEqual(await readCanvas(page, 0), left, "a second viewport pins its own timepoint");
      if (tier === "A") {
        const beforeRecovery = await page.evaluate(() => {
          const joined = window.temporalTrace.filter(({ kind }) => kind === "rayFacts");
          return {
            rayId: Math.max(...joined.map(({ id }) => id)),
            handles: viewports.slice(0, 2).map(({ mprResidency }) => mprResidency),
            times: viewports.slice(0, 2).map(({ mprTime }) => mprTime),
          };
        });
        await page.evaluate(async () => {
          const channel = new globalThis.BroadcastChannel("ocelli-f255-synthetic-loss");
          try {
            const delivered = new Promise((resolve) => { channel.onmessage = resolve; });
            channel.postMessage("retire device");
            await delivered;
          } finally {
            channel.close();
          }
          volumeSetRayControls(viewports[0], { azimuthDeg: 11 });
        });
        await page.waitForFunction(({ rayId, handles, times }) =>
          window.temporalTrace.some(({ kind, id, viewport, residencyId, time }) =>
            kind === "rayFacts" && id > rayId && viewport === 0 && residencyId === handles[0] && time === times[0]),
        beforeRecovery);
        assert.equal(adapter.filter((line) => line.includes("lifecycle physical volume device")).length, 2);
        const active = await page.evaluate(() => ({
          handles: viewports.slice(0, 2).map(({ mprResidency }) => mprResidency),
          times: viewports.slice(0, 2).map(({ mprTime }) => mprTime),
        }));
        assert.deepEqual(active, { handles: beforeRecovery.handles, times: beforeRecovery.times });
        const peerTime = await page.evaluate(() => viewports[0].mprTime);
        await setTime(page, 1, peerTime);
        await settled(page, 1, peerTime);
        const next = peerTime + 1;
        await page.evaluate((time) => {
          window.temporalHold = { kind: "status", time, stage: true };
          volumeWarmTime(viewports[0], time);
        }, next);
        await page.waitForFunction(() => typeof window.deliverTemporalReply === "function");
        await mode(page, 0, "stack");
        await setTime(page, 1, next);
        await page.evaluate(() => { window.deliverTemporalReply(); delete window.deliverTemporalReply; });
        await settled(page, 1, next);
        assert.equal(await page.evaluate(() => viewports[1].mprTime), next, "retiring a warm-up leaves no partial stage for the peer");
      }
      await page.reload();
      await page.locator("#folder").setInputFiles(enhanced);
      await page.waitForFunction(() => viewports[0]?.seriesKey &&
        seriesList[0]?.timeAxis?.timeGroups.length === 12);
      await mode(page, 0, tier === "C" ? "axial" : "ray");
      await settled(page, 0, 0);
      const enhancedInitial = await readCanvas(page);
      await setTime(page, 0, 11);
      await settled(page, 0, 11);
      assert.ok((await readCanvas(page)).marker > enhancedInitial.marker, "enhanced markers follow the addressed frames");
      const enhancedTransfers = await page.evaluate(() => window.temporalTrace
        .filter(({ kind, time }) => kind === "time-stage" && time === 11));
      assert.deepEqual(enhancedTransfers.map(({ frames }) => frames), [totalSlices],
        "the enhanced instance transfers once with eight frame addresses");
      await mode(page, 0, "acquired");
      await page.waitForFunction(() => viewports[0].mprShownSnap?.mode === "acquired");
      await page.locator("#scrub").evaluate((rail) => {
        rail.value = "3";
        rail.dispatchEvent(new Event("input", { bubbles: true }));
      });
      await page.waitForFunction(() => viewports[0].mprShownSnap?.index === 3);
      assert.equal(await page.evaluate(() => viewports[0].mprTime), 11, "a slice change preserves Time");
      await mode(page, 0, "stack");
      assert.deepEqual(await page.evaluate(() => seriesList[0].timeAxis.inverse[viewports[0].viewIndex]),
        [11, 3], "returning to the stack keeps the displayed time and source slice");
      assert.deepEqual(errors, []);
      console.log(JSON.stringify({ feature: "F-124", tier, chrome: browser.version(), markerFirst: initial.marker,
        markerLast: last.marker, decodedPeak, readyTimes: Math.max(...constructs.map(({ readyTimes }) => readyTimes)),
        chunkCostAfterRefusal: tier !== "C",
        adapter: adapter.filter((line) => /device ok|WebGL2 |absent/u.test(line)) }));
    } catch (error) {
      const trace = await page.evaluate(() => window.temporalTrace.slice(-15));
      throw new Error(JSON.stringify({ tier, adapter: adapter.slice(-30), errors, trace }), { cause: error });
    }
  } finally {
    if (browser) await browser.close();
    if (server) await stopViewer(server.child);
    rmSync(folder, { recursive: true, force: true });
  }
}

await entry();
