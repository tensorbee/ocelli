// F-253 slice 5. The slab controls' browser case: the page's Thickness and
// Blend controls, the plane-or-slab selection, the batching, the reply
// discard, the drawn-index restore, the trap resume, and the surface
// behaviours slice 4's review listed, end to end in the browser. The
// canvas paths are host-tested, so these rows prove the page and the
// worker wiring, the plan's Slice 5.
//
//   TC  the tier C headless row set, AC10 and AC11: with WebGPU disabled
//       the thickness above 0 refuses tier-c-unavailable by name and the
//       plane stays, the controls show in every MPR mode and hide in
//       stack, the thickness commits on change, no slab message ever
//       carries thickness 0, and thickness 0 draws F-203's plane again,
//       byte for byte.
//   P   f-253-primary, AC1 and AC2's browser half: the facts reply's
//       maximum reaches the input's max and the readout, one thickness
//       commit sends one slab message, the slabFacts reply names the hand
//       count and step, and each blend change rides one repeated slab
//       message and redraws the hand bytes, PS3.3 C.11.2.1.2.1.
//   S   f-253-surface, AC15, AC9 and AC22: composite at count 3 is
//       byte-identical to the plane at thickness 0, one bind across
//       thickness 0, above 0 and 0, the resize on the row holding the
//       surface reports the held slab, and the window change on a slab
//       cell reaches the plane drawn at thickness 0, slice 4 review
//       pass 1's D1.
//   R   f-253-refusal-retry, AC14, AC21 and obligation 2: a past-end
//       index refuses slab-incomplete carrying the requested frame's
//       maximum 0.0 with the drawn record beside it, the canvas keeps the
//       held slab, the page restores the drawn still index, a thickness
//       above the maximum goes out as typed and never clamped, and a
//       valid retry draws.
//   O   f-253-ownership, AC17's browser half: a slab reply from a
//       generation the page left is discarded, the stack return is clean
//       and the cell re-enters drawing again.
//   C   the linked cursor on a slab cell, the sprint merge review's D1
//       ruling: the worker's cursor answer for the slab cell names the
//       slab's centre plane stamp and the slab cell draws the target.
//   T   f-253-trap, AC19: after an armed trap, the respawn's first
//       request is the held slab at the held thickness and blend, and
//       the controls agree.
//
// The fixture is one synthetic CT series of 12 axial slices, 48 columns
// by 32 rows, built in this script the way mpr.mjs builds its fixtures,
// PS3.3 C.7.6.2.1-1 for the planes. PixelSpacing 1.0\1.0, slice step 5 mm,
// IPP of slice k (0, 0, 5k), Instance Number k+1, so the stack order and
// the spatial order agree. Slope 1, intercept 0, and every slice carries
// Window Center 150, Width 400, LINEAR. The stored value is constant per
// slice, the plan's three-slice rule around the still index k = 6:
//
//   slice 5 stores 0, slice 6 stores 30, slice 7 stores 300, and every
//   other slice stores 0, so the axial slab at index 6 with thickness
//   10 mm walks exactly slices 5, 6 and 7.
//
// The hand values, PS3.3 C.7.6.2 Table C.7-10 for the steps and
// PS3.3 C.11.2.1.2.1 LINEAR for the display bytes, centre 150 width 400
// over 0 to 255, y = ((x - 149.5) / 399 + 0.5) * 255 clamped, the
// float-to-unorm conversion of the WebGPU specification rounding to
// nearest, the same surface and readback path mpr.mjs's band row asserts
// through:
//
//   composite, the centre sample 30: y = 51.1278, byte 51
//   MIP, the largest sample 300:     y = 223.6842, byte 224
//   MinIP, the smallest sample 0:    y = 31.9549, byte 32
//   average, (0 + 30 + 300) / 3 = 110: y = 102.2556, byte 102
//
// The axial named plane at index 6 of the extent 12 has the in-volume
// reach min(6, 11 - 6) = 5, so with a step of 5.0 mm the reported maximum
// is 2 * 5 * 5.0 = 50.0 mm and thickness 10 mm counts 3 samples, the
// staged span (3 - 1) * 5.0 = 10.0 mm. At axial index 0 the reach is 0,
// so every thickness refuses slab-incomplete and the requested frame's
// maximum is 0.0. The sagittal plane at index 24 of the extent 48 has the
// reach 23 and a step of 1.0 mm, so thickness 10 mm counts 11 samples and
// the maximum is 2 * 23 * 1.0 = 46.0 mm. On tier C every maximum is 0.
//
// The files carry no patient attributes and live in a temporary folder
// removed at exit. The viewer starts with OCELLI_PORT=0, the URL it
// prints is read, and it stops by its PID.

// Browser globals inside page.evaluate callbacks. The names the lint
// config already grants the browser suites, setLayout, showIndex,
// chooseWindow, viewports among them, are not repeated here.
/* global volumeWorker, setLayout, setTool, volumeThicknessCommit, OffscreenCanvas, requestAnimationFrame */

import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { existsSync, mkdtempSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";

import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";

const REPO = fileURLToPath(new URL("../../../../", import.meta.url));
const STUDY = "2.25.2031200";
const SLAB = "2.25.2031201";
const SLICES = 12;
const STILL = 6;
const MAX_MM = 50.0;
const GPU_ARGS = ["--enable-unsafe-webgpu", "--enable-features=WebGPU", "--use-angle=metal", "--ignore-gpu-blocklist"];
const TIER_C_ARGS = ["--disable-features=WebGPU"];
const COMPOSITE_BYTE = 51;
const MIP_BYTE = 224;
const MINIP_BYTE = 32;
const AVERAGE_BYTE = 102;

/**
 * The worker-realm GPU counter, mpr.mjs's own prefix: every
 * `GPU.requestAdapter` and `GPUAdapter.requestDevice` in the volume
 * worker reports one console line, `[gpucount] ...`, so the tier rows key
 * on the counted adapter results, never on the bind reply they test.
 */
const GPU_COUNT_WRAP = `
(() => {
  const say = (line) => console.log("[gpucount] " + line);
  if (!self.navigator.gpu || !self.GPU) { say("absent"); return; }
  say("installed");
  let adapters = 0;
  const GA = self.GPU.prototype.requestAdapter;
  self.GPU.prototype.requestAdapter = async function (...args) {
    const adapter = await GA.apply(this, args);
    adapters += 1;
    say("adapter " + adapters + (adapter ? " resolved" : " null"));
    return adapter;
  };
  const RD = self.GPUAdapter.prototype.requestDevice;
  self.GPUAdapter.prototype.requestDevice = async function (descriptor) {
    try {
      const device = await RD.call(this, descriptor);
      say("device ok " + ((descriptor && descriptor.label) || ""));
      return device;
    } catch (error) {
      say("device FAILED " + String(error).slice(0, 80));
      throw error;
    }
  };
})();
`;

function text(value) {
  // PS3.5 6.2. The string VRs pad with a space, which the staged parse
  // trims, the same builder mpr.mjs's fixture stages.
  return Buffer.from(value.length % 2 ? value + " " : value, "ascii");
}
function u16(value) {
  const bytes = Buffer.alloc(2);
  bytes.writeUInt16LE(value);
  return bytes;
}
function u32(value) {
  const bytes = Buffer.alloc(4);
  bytes.writeUInt32LE(value);
  return bytes;
}

/**
 * One 48 by 32 mono16 CT slice, explicit VR little endian, no patient
 * attributes. `k` is the slice's own index in the series' geometry and
 * the Instance Number is k+1, PS3.3 C.7.6.2.1-1 for the plane elements.
 * The stored value is constant per slice, the plan's three-slice rule:
 * 0, 30 and 300 at k - 1, k and k + 1 around the still index 6.
 */
function slabSlice({ uid, k }) {
  const sopClass = "1.2.840.10008.5.1.4.1.1.2";
  const columns = 48;
  const rows = 32;
  const value = k === STILL - 1 ? 0 : k === STILL ? 30 : k === STILL + 1 ? 300 : 0;
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", text(sopClass)),
    shortEl(0x0002, 0x0003, "UI", text(uid)),
    shortEl(0x0002, 0x0010, "UI", text("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", text("2.25.203")),
  ]);
  const groupLength = Buffer.alloc(4);
  groupLength.writeUInt32LE(meta.length);
  // Slope 1 and intercept 0, so the stored value is the modality value
  // the hand bytes read, PS3.3 C.7.6.2.1-1.
  const pixels = Buffer.alloc(columns * rows * 2);
  for (let at = 0; at < columns * rows; at += 1) {
    pixels.writeUInt16LE(value, at * 2);
  }
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    shortEl(0x0008, 0x0016, "UI", text(sopClass)),
    shortEl(0x0008, 0x0018, "UI", text(uid)),
    shortEl(0x0008, 0x0060, "CS", text("CT")),
    shortEl(0x0020, 0x000d, "UI", text(STUDY)),
    shortEl(0x0020, 0x000e, "UI", text(SLAB)),
    shortEl(0x0020, 0x0011, "IS", text("1")),
    shortEl(0x0020, 0x0013, "IS", text(String(k + 1))),
    // PS3.3 C.7.6.2.1-1: the slices of one volume share one Frame of
    // Reference UID, which the volume route refuses without.
    shortEl(0x0020, 0x0052, "UI", text("2.25.2031203")),
    shortEl(0x0018, 0x0050, "DS", text("5")),
    shortEl(0x0020, 0x0032, "DS", text(`0\\0\\${5 * k}`)),
    shortEl(0x0020, 0x0037, "DS", text("1\\0\\0\\0\\1\\0")),
    shortEl(0x0028, 0x0002, "US", u16(1)),
    shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2")),
    shortEl(0x0028, 0x0010, "US", u16(rows)),
    shortEl(0x0028, 0x0011, "US", u16(columns)),
    shortEl(0x0028, 0x0030, "DS", text("1.0\\1.0")),
    shortEl(0x0028, 0x0100, "US", u16(16)),
    shortEl(0x0028, 0x0101, "US", u16(16)),
    shortEl(0x0028, 0x0102, "US", u16(15)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
    shortEl(0x0028, 0x1050, "DS", text("150")),
    shortEl(0x0028, 0x1051, "DS", text("400")),
    shortEl(0x0028, 0x1056, "CS", text("LINEAR")),
    shortEl(0x0028, 0x1052, "DS", text("0")),
    shortEl(0x0028, 0x1053, "DS", text("1")),
    longEl(0x7fe0, 0x0010, "OW", pixels),
  ]);
}

/** The one fixture series, one file per slice, named so the list order is stable. */
function writeFolder(folder) {
  for (let k = 0; k < SLICES; k += 1) {
    writeFileSync(join(folder, `s-${String(k).padStart(2, "0")}.dcm`),
      slabSlice({ uid: `${SLAB}.${k + 1}`, k }));
  }
}

function ensureVolumeModule() {
  const volume = join(REPO, "crates/ocelli-wasm/pkg-volume");
  if (!existsSync(join(volume, "ocelli_wasm.js")) || !existsSync(join(volume, "ocelli_wasm_bg.wasm"))) {
    throw new Error("the volume module build is not on disk. Run bin/ocelli.sh wasm-volume in the repository");
  }
  if (!existsSync(join(REPO, "packages/core/dist/bulk.js"))) {
    throw new Error("the core library build is not on disk. Run npm run build -w @ocelli/core in the repository");
  }
}

const VOLUME_TRAP_BUILD = {
  dir: "crates/ocelli-wasm/target/volume-trap-probe",
  args: ["build", "crates/ocelli-wasm", "--target", "web", "--out-dir", "target/volume-trap-probe",
    "--", "--no-default-features", "--features", "volume-worker,panic-probe"],
};

// The newest mtime under the wasm crate's sources and its Cargo.toml, the
// worker.mjs trap builds' staleness rule.
function wasmSourcesMtime() {
  const crate = join(REPO, "crates/ocelli-wasm");
  let newest = statSync(join(crate, "Cargo.toml")).mtimeMs;
  const walk = (dir) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) walk(path);
      else newest = Math.max(newest, statSync(path).mtimeMs);
    }
  };
  walk(join(crate, "src"));
  return newest;
}

function ensureVolumeTrapProbe() {
  const wasm = join(REPO, VOLUME_TRAP_BUILD.dir, "ocelli_wasm_bg.wasm");
  const glue = join(REPO, VOLUME_TRAP_BUILD.dir, "ocelli_wasm.js");
  const stale = !existsSync(wasm) || !existsSync(glue)
    || statSync(wasm).mtimeMs < wasmSourcesMtime();
  if (!stale) return;
  const built = spawnSync("wasm-pack", VOLUME_TRAP_BUILD.args, { cwd: REPO, stdio: "inherit" });
  if (built.status !== 0 || !existsSync(wasm) || !existsSync(glue)) {
    throw new Error(`the volume trap probe module could not be built: wasm-pack ${VOLUME_TRAP_BUILD.args.join(" ")}`);
  }
}

// Records the volume worker's messages both ways without buffers, the
// frame counter the drain rows read, mpr.mjs's own instrumentation.
const INSTRUMENT = () => {
  window.__log = [];
  window.__frames = 0;
  const summarize = (data) => {
    if (!data || typeof data !== "object") return data;
    const out = {};
    for (const [k, v] of Object.entries(data)) {
      if (v instanceof ArrayBuffer || ArrayBuffer.isView(v)) out[k] = `[bytes ${v.byteLength}]`;
      else if (typeof OffscreenCanvas !== "undefined" && v instanceof OffscreenCanvas) out[k] = "[canvas]";
      else out[k] = v;
    }
    return out;
  };
  const tick = () => {
    window.__frames += 1;
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
  const Native = window.Worker;
  window.Worker = class extends Native {
    constructor(url, opts) {
      super(url, opts);
      this.__url = String(url);
      if (this.__url.includes("volume")) {
        this.addEventListener("message", (e) => window.__log.push({ dir: "in", f: window.__frames, m: summarize(e.data) }));
      }
    }
    postMessage(m, t) {
      if (this.__url.includes("volume")) window.__log.push({ dir: "out", f: window.__frames, m: summarize(m) });
      return super.postMessage(m, t);
    }
  };
};

async function openPage(browser, url, options = {}) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, deviceScaleFactor: options.dpr || 1 });
  page.setDefaultTimeout(30000);
  page.on("pageerror", (e) => console.log("pageerror", String(e)));
  await page.addInitScript(INSTRUMENT);
  await page.goto(options.query ? url + options.query : url);
  await page.locator("#folder").setInputFiles(options.folder);
  await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("1 series."));
  await page.waitForTimeout(800);
  return page;
}

/** The GPU counter's route and console collection, installed before the
 * first MPR entry, the volume module loading on the first bind. */
async function countGpu(page) {
  const gpuLines = [];
  page.on("console", (message) => {
    const line = message.text();
    if (line.startsWith("[gpucount]")) gpuLines.push(line.slice("[gpucount] ".length));
  });
  await page.route("**/volume-worker.js", async (route) => {
    const response = await route.fetch();
    const body = await response.text();
    await route.fulfill({ response, body: GPU_COUNT_WRAP + body });
  });
  return gpuLines;
}

const sel = (cell) => `.cell[data-cell="${cell}"] .mpr-select`;
async function mode(page, cell, m) {
  await page.locator(sel(cell)).selectOption(m);
}
async function pickSeries(page, cell, n) {
  const box = await page.locator(`.cell[data-cell="${cell}"]`).boundingBox();
  await page.mouse.click(box.x + 5, box.y + 5);
  await page.locator("#series-list button", { hasText: `#${n}` }).first().click();
  await page.waitForTimeout(800);
}

/** The thickness control's commit: fill the field, then Tab commits on change. */
async function setThickness(page, cell, value) {
  const input = page.locator(`.cell[data-cell="${cell}"] .mpr-thickness`);
  await input.fill(String(value));
  await input.press("Tab");
}
async function setBlend(page, cell, value) {
  await page.locator(`.cell[data-cell="${cell}"] .mpr-blend-select`).selectOption(value);
}

const log = (page) => page.evaluate(() => window.__log);
const clearLog = (page) => page.evaluate(() => { window.__log.length = 0; });
const statusText = (page) => page.evaluate(() => document.getElementById("status").textContent);
const state = (page, cell) => page.evaluate((c) => {
  const vp = viewports[c];
  return { mode: vp.mprMode, index: vp.mprIndex, facts: vp.mprFacts,
    residency: vp.mprResidency, thickness: vp.mprThicknessMm, blend: vp.mprBlend,
    drawnThickness: vp.mprDrawnThickness };
}, cell);
const slabWords = (page, cell) => page.evaluate((c) => {
  const vp = viewports[c];
  return {
    thicknessHidden: vp.dom.mprThickness.closest("label").hidden,
    blendHidden: vp.dom.mprBlendSelect.closest("label").hidden,
    max: vp.dom.mprThickness.max,
    value: vp.dom.mprThickness.value,
    blend: vp.dom.mprBlendSelect.value,
    readout: vp.dom.mprSlabReadout.hidden ? "" : vp.dom.mprSlabReadout.textContent,
  };
}, cell);

async function waitFacts(page, cell, timeout = 30000) {
  await page.waitForFunction((c) => {
    const vp = viewports[c];
    return Boolean(vp && vp.mprFacts && vp.mprWindow && vp.mprResidency > 0);
  }, cell, { timeout });
  await page.waitForTimeout(400);
}
async function waitOut(page, kind, timeout = 20000) {
  await page.waitForFunction((k) => window.__log.some((entry) => entry.dir === "out"
    && entry.m.kind === k), kind, { timeout });
  await page.waitForTimeout(600);
}
async function waitSlabReply(page, cell, timeout = 45000) {
  await page.waitForFunction((c) => {
    const vp = viewports[c];
    return Boolean(vp && vp.mprFacts && vp.mprFacts.sampleCount >= 1);
  }, cell, { timeout });
  await page.waitForTimeout(400);
}
async function waitPresented(page, thickness, timeout = 20000) {
  await page.waitForFunction((t) => window.__log.some((entry) => entry.dir === "in"
    && entry.m.kind === "events"
    && entry.m.events.some((event) => event.kind === "presented"
      && Number(event.slabThickness) === t)), thickness, { timeout });
}

/** Wait for the page to send one message of the kind whose fields contain
 * the wanted subset, and return it, the request's own id riding the reply
 * waits. The wait is the observable condition itself, never a sleep,
 * review S1's rule for the rows slice 5's fix round 1 adds. */
async function waitOutMatch(page, kind, want, timeout = 20000) {
  const wanted = Object.entries(want);
  await page.waitForFunction(([k, fields]) => window.__log.some((entry) => entry.dir === "out"
    && entry.m.kind === k
    && fields.every(([name, value]) => entry.m[name] === value)),
  [kind, wanted], { timeout });
  const entries = (await log(page)).filter((entry) => entry.dir === "out"
    && entry.m.kind === kind
    && wanted.every(([name, value]) => entry.m[name] === value));
  return entries[entries.length - 1].m;
}

/** Wait for the reply matched by the request's id, the answer when ok is
 * true and the refusal when false, returning it, never a sleep. */
async function waitReply(page, id, ok, timeout = 30000) {
  await page.waitForFunction(([i, want]) => window.__log.some((entry) => entry.dir === "in"
    && entry.m.id === i && entry.m.ok === want), [id, ok], { timeout });
  const replies = (await log(page)).filter((entry) => entry.dir === "in"
    && entry.m.id === id && entry.m.ok === ok);
  return replies[replies.length - 1].m;
}

const outSlabs = async (page) => (await log(page))
  .filter((entry) => entry.dir === "out" && entry.m.kind === "slab")
  .map((entry) => entry.m);
const slabReplies = async (page) => (await log(page))
  .filter((entry) => entry.dir === "in" && entry.m.kind === "slabFacts" && entry.m.ok === true)
  .map((entry) => entry.m);
const inStatus = async (page) => (await log(page))
  .filter((entry) => entry.dir === "in" && entry.m.kind === "status");
const presentedEvents = async (page) => (await log(page))
  .filter((entry) => entry.dir === "in" && entry.m.kind === "events")
  .flatMap((entry) => entry.m.events.filter((event) => event.kind === "presented"));
const binds = async (page) => (await log(page))
  // The page's outgoing binds: the transferred canvas is summarized to
  // its marker before the post, so the entry survives the log read.
  .filter((entry) => entry.dir === "out" && entry.m.kind === "stage" && entry.m.canvas === "[canvas]");

/** The canvas bitmap's fingerprint, an FNV-1a over the copied draw's red
 * bytes with the bitmap extent in front, mpr.mjs's planeFingerprint. */
const fingerprint = (page, cell) => page.evaluate((c) => {
  const canvas = viewports[c].mprCanvas;
  const copy = document.createElement("canvas");
  copy.width = canvas.width;
  copy.height = canvas.height;
  const ctx = copy.getContext("2d");
  ctx.drawImage(canvas, 0, 0);
  const data = ctx.getImageData(0, 0, copy.width, copy.height).data;
  let hash = 2166136261;
  for (let at = 0; at < data.length; at += 4) {
    hash ^= data[at];
    hash = Math.imul(hash, 16777619);
  }
  return `${canvas.width}x${canvas.height}:${(hash >>> 0).toString(16)}`;
}, cell);

/** The red display byte at device coordinates of the cell's canvas, the
 * coordinates computed in the test from the facts and the canvas extent,
 * never in the page, mpr.mjs's planeBytesAt. */
const bytesAt = (page, cell, points) => page.evaluate(([c, pts]) => {
  const canvas = viewports[c].mprCanvas;
  const copy = document.createElement("canvas");
  copy.width = canvas.width;
  copy.height = canvas.height;
  const ctx = copy.getContext("2d");
  ctx.drawImage(canvas, 0, 0);
  const data = ctx.getImageData(0, 0, copy.width, copy.height).data;
  return pts.map(([x, y]) => data[(y * copy.width + x) * 4]);
}, [cell, points]);

/**
 * The fitted grid-to-device mapping for the axial plane, 48 columns at
 * 1 mm and 32 rows at 1 mm, the fit arithmetic mpr.mjs's tier row states:
 * grid column c of grid row r centres at device x W / 2 + scale *
 * (c + 0.5 - 24) and device y H / 2 + scale * (r + 0.5 - 16), with
 * scale min(W / 48, H / 32).
 */
function axialAt(drawn, c, r) {
  const scale = Math.min(drawn.width / 48, drawn.height / 32);
  return [
    Math.round(drawn.width / 2 + scale * (c + 0.5 - 24)),
    Math.round(drawn.height / 2 + scale * (r + 0.5 - 16)),
  ];
}

/** The three hand-byte reads at fitted points of the axial plane. */
async function assertSlabBytes(page, extent, want, message) {
  const points = [axialAt(extent, 24, 16), axialAt(extent, 6, 6), axialAt(extent, 42, 26)];
  const bytes = await bytesAt(page, 0, points);
  assert.deepEqual(bytes, [want, want, want], message);
}

/**
 * The tier C row set, AC10 and AC11, over a Chromium whose worker realm
 * has no WebGPU: the thickness above 0 refuses tier-c-unavailable by
 * name and the plane stays, the controls show in every MPR mode and hide
 * in stack, no slab message ever carries thickness 0, and thickness 0
 * draws F-203's plane again byte for byte. The row keys its tier on the
 * counted adapter results, mpr.mjs's tier row rule, so a realm that
 * resolved an adapter here is red instead of silently untested.
 */
async function observeTierSlab(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: TIER_C_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    const gpuLines = await countGpu(page);
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    await page.waitForTimeout(400);
    const marker = gpuLines.find((line) => line === "installed" || line === "absent");
    const adapterLines = gpuLines.filter((line) => line.startsWith("adapter "));
    const everyAdapterNull = adapterLines.length > 0
      && adapterLines.every((line) => line.endsWith(" null"));
    assert.ok(marker === "absent" || everyAdapterNull,
      `the tier C row's realm has no WebGPU, got the marker ${String(marker)} `
      + `and the adapter lines ${JSON.stringify(gpuLines)}`);

    // The controls show in the axial mode and hide in stack. The plane
    // facts reply's maximum is 0 on tier C, so the input's max is 0 and
    // the readout prints it beside the plane draw's own thickness 0.
    let words = await slabWords(page, 0);
    assert.equal(words.thicknessHidden, false, "the thickness control shows in an MPR mode");
    assert.equal(words.blendHidden, false, "the blend control shows in an MPR mode");
    assert.equal(words.value, "0", "the thickness control starts at 0");
    assert.equal(words.blend, "0", "the blend control starts at Composite");
    assert.equal(words.max, "0", "the tier C facts reply's maximum is 0, the ruling on review S3");
    assert.equal(words.readout, "max 0.00 mm, drawn 0.00 mm", "the readout prints the reply's maximum and the drawn thickness");
    await mode(page, 0, "stack");
    await page.waitForTimeout(300);
    words = await slabWords(page, 0);
    assert.equal(words.thicknessHidden, true, "the thickness control hides in stack");
    assert.equal(words.blendHidden, true, "the blend control hides in stack");
    await mode(page, 0, "axial");
    await waitFacts(page, 0);
    await page.waitForTimeout(400);

    const planeFp = await fingerprint(page, 0);
    await clearLog(page);
    await setThickness(page, 0, 10);
    await waitOut(page, "slab");
    // The refusal names the tier by name, AC11, and the plane stays.
    let refused = null;
    for (let waited = 0; waited < 40 && refused === null; waited += 1) {
      await page.waitForTimeout(250);
      refused = (await inStatus(page)).find((entry) => entry.m.ok === false) ?? null;
    }
    assert.ok(refused, "the tier C slab request answers a refusal");
    assert.equal(refused.m.name, "tier-c-unavailable",
      `the tier C refusal names itself, got ${JSON.stringify(refused.m)}`);
    assert.equal(refused.m.code, 41, "the tier C refusal keeps its vocabulary code 41");
    assert.ok(!("maxThicknessMm" in refused.m),
      "a refusal whose frame did not resolve carries no maximum, the field absent, "
      + `got ${JSON.stringify(refused.m)}`);
    assert.equal(await fingerprint(page, 0), planeFp, "the tier C plane stays, AC11");
    // AC10's half: no slab message at thickness 0, and the only slab
    // message the row produced carried the committed 10.
    const slabs = await outSlabs(page);
    assert.equal(slabs.length, 1, "one slab message left the page");
    assert.equal(slabs[0].thicknessMm, 10, "the slab message carried the committed thickness");
    assert.ok(slabs.every((m) => m.thicknessMm > 0),
      "no slab message at thickness 0, AC10");
    const readback = await slabWords(page, 0);
    assert.equal(readback.value, "0",
      "the refusal restored thickness 0, the cell holding no slab, the lead ruling "
      + "after slice 5 review pass 1's no-record half");
    assert.equal((await state(page, 0)).index, STILL,
      "the page's index returned to the shown stamp's plane, the drawn plane");
    assert.equal(readback.max, "0", "the control's maximum is still the tier C plane's 0");

    // Thickness 0 sends the plane and draws F-203's plane byte for byte,
    // AC10. The restore already set the control to 0, so the field's
    // change event cannot fire again, the commit riding the page's own
    // thickness commit, the same function the control's change listener
    // calls.
    await clearLog(page);
    await page.evaluate(() => volumeThicknessCommit(viewports[0], "0"));
    await waitOut(page, "plane");
    assert.equal((await outSlabs(page)).length, 0, "thickness 0 sent no slab message, AC10");
    await waitPresented(page, 0);
    await page.waitForTimeout(600);
    assert.equal(await fingerprint(page, 0), planeFp,
      "the plane at thickness 0 draws F-203's plane byte for byte, AC10");
    const drained = await presentedEvents(page);
    assert.ok(drained.some((event) => Number(event.slabThickness) === 0),
      "the plane draw's presented event names the drawn thickness 0, bytes 28..32");

    // A blend change at thickness 0 sends nothing at all: the select
    // commits its state, and the batched flush sends no request, the
    // blend applying at the next slab entry.
    await clearLog(page);
    await setBlend(page, 0, "1");
    await page.waitForTimeout(1000);
    assert.equal((await outSlabs(page)).length, 0,
      "a blend change at thickness 0 sent no slab message");
    assert.ok((await log(page)).every((entry) => !(entry.dir === "out"
      && (entry.m.kind === "plane" || entry.m.kind === "slab"))),
      "a blend change at thickness 0 sent no request at all");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-primary, AC1 and AC2's browser half, on the GPU: the facts
 * reply's maximum reaches the input's max and the readout, one thickness
 * commit sends one slab message, the slabFacts reply names the hand count
 * and step, and each blend change rides one repeated slab message and
 * redraws the hand bytes, PS3.3 C.11.2.1.2.1 and C.7.6.2 Table C.7-10.
 */
async function observePrimary(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    const gpuLines = await countGpu(page);
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    assert.ok(gpuLines.some((line) => line === "installed"),
      "the GPU row's realm is instrumented, N1's marker rule");
    assert.ok(gpuLines.some((line) => line.startsWith("adapter ") && line.endsWith(" resolved")),
      `the GPU row's realm resolved an adapter, got ${JSON.stringify(gpuLines)}`);

    // The facts reply's maximum reaches the control: the axial plane at
    // index 6 of the extent 12 has the reach 5 and the step 5.0 mm, so
    // the maximum is 2 * 5 * 5.0 = 50.0 mm, and the readout prints it
    // beside the plane draw's own thickness 0.
    let words = await slabWords(page, 0);
    assert.equal(words.max, "50", "the input's max is the facts reply's 50.0 mm maximum");
    assert.equal(words.readout, "max 50.00 mm, drawn 0.00 mm", "the readout prints the plane reply's maximum and the drawn thickness");

    // One thickness commit, one slab message, the hand count and step.
    await clearLog(page);
    await setThickness(page, 0, 10);
    await waitOut(page, "slab");
    await waitSlabReply(page, 0);
    const slabs = await outSlabs(page);
    assert.equal(slabs.length, 1, "one thickness commit sent one slab message");
    assert.equal(slabs[0].thicknessMm, 10, "the slab message carried the committed 10 mm");
    assert.equal(slabs[0].blend, 0, "the slab message carried Composite");
    assert.equal(slabs[0].mode, 1, "the slab message carried the axial mode");
    assert.equal(slabs[0].index, STILL, "the slab message carried the still index 6");
    const shown = await state(page, 0);
    // PS3.3 C.7.6.2 Table C.7-10: the axial step is the 5.0 mm slice
    // step, thickness 10 mm includes t with |t * 5.0| within 5.0, so
    // t = -1, 0, 1 and the count is 3, the staged span 10.0 mm. The
    // reply's own record names them; the page's record carries the sample
    // count and the maximum the readout and the control read.
    const reply = (await slabReplies(page)).at(-1);
    assert.ok(reply, "the slab request answered slabFacts");
    assert.equal(reply.sampleCount, 3, "the slabFacts reply names the hand count 3");
    assert.equal(reply.stepMm, 5, "the slabFacts reply names the 5.0 mm step");
    assert.equal(reply.thicknessMm, 10, "the slabFacts reply names the 10.0 mm staged span");
    assert.equal(reply.index, STILL, "the slabFacts reply names the drawn index 6");
    assert.equal(reply.maxThicknessMm, MAX_MM, "the slabFacts reply names the 50.0 mm maximum");
    assert.equal(shown.facts.sampleCount, 3, "the page's record carries the reply's sample count");
    assert.equal(shown.facts.maxThicknessMm, MAX_MM, "the page's record carries the reply's maximum");
    await waitPresented(page, 10);
    words = await slabWords(page, 0);
    assert.equal(words.readout, "3 samples, max 50.00 mm, drawn 10.00 mm",
      "the readout prints the reply's sample count and maximum with the presented payload's drawn thickness");
    assert.equal(words.max, "50", "the input's max stays the reply's maximum");

    // The composite slab's bytes, PS3.3 C.11.2.1.2.1: the centre sample
    // 30 under 150/400 LINEAR reads 51.1278, byte 51, at every texel of
    // the constant slice, so the fitted points read it wherever they land
    // inside the drawn rect.
    const extent = await page.evaluate((c) => {
      const vp = viewports[c];
      if (!vp || !vp.mprCanvas) {
        throw new Error("no canvas on cell " + c + ": " + viewports.length
          + " cells, the record's keys " + Object.keys(vp || {}).join(","));
      }
      const canvas = vp.mprCanvas;
      return { width: canvas.width, height: canvas.height };
    }, 0);
    await assertSlabBytes(page, extent, COMPOSITE_BYTE, "composite reads the centre sample's 51");

    // Each blend change rides one repeated slab message and redraws the
    // hand bytes, AC1 and AC16's browser half: MIP 300 reads 224, MinIP 0
    // reads 32, average 110 reads 102, PS3.3 C.11.2.1.2.1.
    await clearLog(page);
    await setBlend(page, 0, "1");
    await waitOut(page, "slab");
    await waitSlabReply(page, 0);
    assert.equal((await outSlabs(page)).length, 1, "the MIP change rode one repeated slab message");
    assert.equal((await outSlabs(page))[0].blend, 1, "the repeated message carried MIP");
    assert.equal((await outSlabs(page))[0].thicknessMm, 10, "the repeated message carried the held thickness");
    await assertSlabBytes(page, extent, MIP_BYTE, "MIP reads the largest sample's 224");
    const mipState = await state(page, 0);
    assert.equal(mipState.facts.sampleCount, 3, "the blend change's reply named the same count");

    await clearLog(page);
    await setBlend(page, 0, "2");
    await waitOut(page, "slab");
    await waitSlabReply(page, 0);
    assert.equal((await outSlabs(page)).length, 1, "the MinIP change rode one repeated slab message");
    await assertSlabBytes(page, extent, MINIP_BYTE, "MinIP reads the smallest sample's 32");

    await clearLog(page);
    await setBlend(page, 0, "3");
    await waitOut(page, "slab");
    await waitSlabReply(page, 0);
    assert.equal((await outSlabs(page)).length, 1, "the Average change rode one repeated slab message");
    await assertSlabBytes(page, extent, AVERAGE_BYTE, "average reads 102");
    const avgWords = await slabWords(page, 0);
    assert.equal(avgWords.blend, "3", "the blend select shows the committed Average");
    console.log("f-253-primary: the controls, the selection, the batching and the four blends all asserted");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-surface, AC15, AC9 and AC22, on the GPU: composite at count 3 is
 * byte-identical to the plane at thickness 0, one bind crosses thickness
 * 0, above 0 and 0, the resize on the row holding the surface reports the
 * held slab, and the window change on a slab cell reaches the plane drawn
 * at thickness 0.
 */
async function observeSurface(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await page.waitForTimeout(400);

    // Thickness 0 first: the plane's fingerprint, AC9's other side. The
    // bind count is accumulated across the clears, which wipe the log, so
    // the row can count every bind the switches produced.
    let bound = (await binds(page)).length;
    assert.equal(bound, 1, "the axial entry bound the canvas once");
    const planeFp = await fingerprint(page, 0);
    const countBinds = async () => {
      bound += (await binds(page)).length;
      return bound;
    };
    await clearLog(page);
    await setThickness(page, 0, 10);
    await waitOut(page, "slab");
    await waitSlabReply(page, 0);
    await waitPresented(page, 10);
    await page.waitForTimeout(400);
    const slabFp = await fingerprint(page, 0);
    assert.equal(slabFp, planeFp,
      "composite at count 3 is byte-identical to the plane at thickness 0 under the same window and cell, AC9");
    await clearLog(page);
    await setThickness(page, 0, 0);
    await waitOut(page, "plane");
    await waitPresented(page, 0);
    await page.waitForTimeout(400);
    assert.equal(await fingerprint(page, 0), planeFp,
      "thickness 0 draws the plane again, one canvas across the switches, AC15");
    await clearLog(page);
    await setThickness(page, 0, 10);
    await waitOut(page, "slab");
    await waitSlabReply(page, 0);
    await waitPresented(page, 10);
    await page.waitForTimeout(400);
    assert.equal(await fingerprint(page, 0), slabFp,
      "thickness above 0 draws the slab again on the same canvas, AC15");
    // Reuse of the registered slab row: no bind after the first, across
    // every switch. The count is read before the next clear wipes it.
    assert.equal(await countBinds(), 1,
      "no stage bind followed the first, thickness 0, above 0 and 0 included, no re-registration, AC15");

    // The resize on the row holding the surface: a layout change resizes
    // the cell, the resize message goes out, and the presented report
    // names the held slab, AC22.
    await countBinds();
    await clearLog(page);
    await page.evaluate(() => setLayout(1, 2));
    await waitOut(page, "resize");
    await waitPresented(page, 10);
    await page.waitForTimeout(600);
    const after = await presentedEvents(page);
    assert.ok(after.some((event) => Number(event.slabThickness) === 10),
      "the presented report after the resize names the held slab's 10 mm span, AC22");
    assert.equal((await state(page, 0)).facts.sampleCount, 3,
      "the slab facts survive the resize, AC22");

    // The window change on the slab cell, then thickness 0: the plane
    // draws under the new window, slice 4 review pass 1's D1. The new
    // window is centre 310 width 200 LINEAR, under which the sample 30
    // sits below the lower threshold c - 0.5 - (w - 1) / 2 = 210, so the
    // display byte is 0, PS3.3 C.11.2.1.2.1, where the entry window's
    // 150/400 read 51.
    await page.evaluate(() => chooseWindow(viewports[0], {
      override: { center: 310, width: 200, fn: "LINEAR" },
    }));
    await waitPresented(page, 10, 30000);
    await page.waitForTimeout(800);
    const extent = await page.evaluate((c) => {
      const canvas = viewports[c].mprCanvas;
      return { width: canvas.width, height: canvas.height };
    }, 0);
    await assertSlabBytes(page, extent, 0,
      "the slab cell redraws under the new window, the sample 30 below the LINEAR threshold reads 0");
    await clearLog(page);
    await setThickness(page, 0, 0);
    await waitOut(page, "plane");
    await waitPresented(page, 0);
    await page.waitForTimeout(600);
    await assertSlabBytes(page, extent, 0,
      "the plane at thickness 0 draws under the new window too, the stale chain mark proven, D1");
    const corner = await page.evaluate((c) => viewports[c].dom.corners.br.textContent, 0);
    assert.equal(corner, "WW 200  WL 310", "the corner window line is the plane's applied window, D4");
    console.log("f-253-surface: the byte-identity, the one bind, the resize report and the window reach all asserted");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-refusal-retry, AC14, AC21 and obligation 2, on the GPU: a
 * past-end index refuses slab-incomplete carrying the requested frame's
 * maximum 0.0 with the drawn record beside it, the canvas keeps the held
 * slab, the page restores the drawn still index, a thickness above the
 * maximum goes out as typed and never clamped, and a valid retry draws.
 */
async function observeRefusal(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await setThickness(page, 0, 10);
    await waitOut(page, "slab");
    await waitSlabReply(page, 0);
    await page.waitForTimeout(400);
    const heldFp = await fingerprint(page, 0);
    const heldIndex = (await state(page, 0)).index;
    assert.equal(heldIndex, STILL, "the slab opened at the still index 6");

    // The past-end request: the axial index 0 has the reach 0, so every
    // thickness refuses slab-incomplete and the requested frame's maximum
    // is 0.0, ruling OQ2. The drawn record rides beside it, ruling S5.
    await clearLog(page);
    await page.evaluate(() => showIndex(viewports[0], 0));
    await waitOut(page, "slab");
    let refused = null;
    for (let waited = 0; waited < 40 && refused === null; waited += 1) {
      await page.waitForTimeout(250);
      refused = (await inStatus(page)).find((entry) => entry.m.ok === false) ?? null;
    }
    assert.ok(refused, "the past-end slab request answered a refusal");
    assert.equal(refused.m.name, "slab-incomplete",
      `the past-end refusal names itself, got ${JSON.stringify(refused.m)}`);
    assert.equal(refused.m.code, 66, "the past-end refusal keeps its vocabulary code 66");
    assert.equal(refused.m.maxThicknessMm, 0,
      "the refusal's own maximum names the requested frame's 0.0, not the held record's 50.0");
    assert.equal(refused.m.drawn.index, STILL,
      "the refusal carries the cell's drawn slab record beside it, the drawn index 6, ruling S5");
    assert.equal(await fingerprint(page, 0), heldFp,
      "the held slab keeps showing, the canvas unchanged, D3's ruled agreement");
    assert.equal((await state(page, 0)).index, STILL,
      "the page restored the drawn still index from the reply's drawn record");
    assert.equal((await slabWords(page, 0)).max, "50",
      "the control's maximum never comes from the refused reply, pass 6 of slice 3b");
    assert.match(await statusText(page), /slab-incomplete/, "the refusal named itself in the sentence");

    // Obligation 2's browser half: a thickness above the maximum goes out
    // as typed, never clamped to the input's 50, and the refusal keeps the
    // drawn view. Thickness 60 at index 6 counts 2 * 30 + 1 samples past
    // the reach 5, so it refuses slab-incomplete carrying the maximum 50.
    await clearLog(page);
    await setThickness(page, 0, 60);
    await waitOut(page, "slab");
    refused = null;
    for (let waited = 0; waited < 40 && refused === null; waited += 1) {
      await page.waitForTimeout(250);
      refused = (await inStatus(page)).find((entry) => entry.m.ok === false) ?? null;
    }
    assert.ok(refused, "the over-thickness request answered a refusal");
    assert.equal(refused.m.name, "slab-incomplete", "the over-thickness refusal names itself");
    assert.equal(refused.m.maxThicknessMm, MAX_MM,
      "the refusal's maximum names the held frame's 50.0, the requested frame equal to it");
    const sent = await outSlabs(page);
    assert.ok(sent.some((m) => m.thicknessMm === 60),
      `the committed 60 went out as typed, never clamped to the maximum, got `
      + `${JSON.stringify(sent.map((m) => m.thicknessMm))}`);
    assert.ok(sent.every((m) => m.thicknessMm === 60 || m.thicknessMm === 10),
      "no clamped value rode any request, obligation 2");
    assert.equal(await fingerprint(page, 0), heldFp,
      "the held slab keeps showing after the over-thickness refusal");
    assert.equal((await state(page, 0)).thickness, 10,
      "the refusal restored the held thickness from the drawn record, the lead ruling "
      + "after slice 5 review pass 1 widening the index-only restore");

    // The valid retry draws: the restore already returned the control to
    // the held 10, so the field's change event cannot fire again, the
    // commit riding the page's own thickness commit, the same function
    // the control's change listener calls. The equal request
    // short-circuits, answers slabFacts and leaves the held slab showing,
    // byte for byte, AC14's retry half.
    await clearLog(page);
    await page.evaluate(() => volumeThicknessCommit(viewports[0], "10"));
    await waitOut(page, "slab");
    await waitSlabReply(page, 0);
    await page.waitForTimeout(800);
    assert.equal(await fingerprint(page, 0), heldFp, "the valid retry drew the held slab again, AC14");
    console.log("f-253-refusal-retry: the past-end refusal, the restore, the unclamped send and the retry all asserted");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-ownership, AC17's browser half, on the GPU: a slab reply from a
 * generation the page left is discarded, the stack return is clean, and
 * the cell re-enters drawing again.
 */
async function observeOwnership(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await page.evaluate(() => setLayout(2, 1));
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await pickSeries(page, 1, 1);
    await mode(page, 1, "axial");
    await waitFacts(page, 0, 45000);
    await waitFacts(page, 1);
    await setThickness(page, 0, 10);
    await waitOut(page, "slab");
    await waitSlabReply(page, 0);
    await page.waitForTimeout(800);

    // Pass 6's browser half: cell 0's held slab changed, so cell 1's
    // shown maximum is re-read through the equal plane request the
    // batched flush sent, the fresh record answering with the maximum
    // computed on read.
    const reread = (await log(page)).some((entry) => entry.dir === "out"
      && entry.m.kind === "plane" && entry.m.viewport === 1);
    assert.ok(reread,
      "cell 0's held slab re-read cell 1's shown maximum through the flush's equal request, pass 6 of slice 3b");

    // The commit and the stack return race: the request is in flight when
    // the generation bumps, so its reply, whenever it lands, belongs to a
    // generation the page has left and is discarded before use.
    await setThickness(page, 0, 25);
    await mode(page, 0, "stack");
    await page.waitForTimeout(1500);
    const left = await state(page, 0);
    assert.equal(left.mode, null, "the stack return left the mode");
    assert.equal(left.facts, null, "no late slabFacts was adopted in stack mode, AC17");
    assert.equal(left.residency, 0, "the release dropped the residency");
    assert.equal(left.drawnThickness, 0,
      "the stack return dropped the drawn read state with the mode");
    const faultHidden = await page.evaluate((c) => viewports[c].dom.fault.hidden, 0);
    assert.equal(faultHidden, true, "the stack return showed no fault");

    // The cell re-enters and draws again.
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    assert.ok((await state(page, 0)).residency > 0, "the re-entry reconstructed the residency");
    console.log("f-253-ownership: the re-read, the generation discard and the clean re-entry asserted");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * The linked cursor on a slab cell, the sprint merge review's D1 ruling,
 * on the GPU: a slab cell and a stack cell linked, the cursor moved over
 * the stack cell, and the worker's answer for the slab cell names the
 * slab's centre plane stamp, the axial mode at the slab's still index 6,
 * and the slab cell draws the target.
 */
async function observeCursorSlab(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await page.locator("#layout").click();
    await page.locator('#layout-picker [aria-label="2 by 1"]').click();
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await setThickness(page, 0, 10);
    await waitOut(page, "slab");
    await waitSlabReply(page, 0);
    // The stack cell on the same series at slice 6, so the pointer's
    // patient point projects onto the axial plane at the slab's own index.
    await pickSeries(page, 1, 1);
    await page.evaluate((k) => showIndex(viewports[1], k), STILL);
    await page.waitForTimeout(600);
    await page.locator("#toggle-cursor").click();
    await page.waitForTimeout(200);

    const box = await page.locator('.cell[data-cell="1"]').boundingBox();
    await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.5);
    let reply = null;
    for (let waited = 0; waited < 40 && reply === null; waited += 1) {
      await page.waitForTimeout(250);
      reply = (await log(page)).find((entry) => entry.dir === "in" && entry.m.kind === "cursor") ?? null;
    }
    assert.ok(reply, "the worker cursor exchange answered");
    assert.equal(reply.m.ok, true, "the worker cursor exchange was admitted");
    const answer = Array.isArray(reply.m.targets) ? reply.m.targets[0] : null;
    assert.ok(answer, "the reply carried the slab cell's target record");
    // The stamp is the slab's centre plane, the axial mode at the slab's
    // still index 6, never a plane the cell drew earlier, D1's ruling.
    assert.equal(answer.mode, 1, "the target's stamp names the axial mode, the slab's centre plane");
    assert.equal(answer.index, STILL, "the target's stamp names the slab's still index 6");
    assert.ok(answer.status === "kept" || answer.status === "moved",
      `the target's answer located the point, got ${JSON.stringify(answer)}`);
    await page.waitForTimeout(600);
    const layer = await page.evaluate(() => {
      const node = document.querySelector('.cell[data-cell="0"] .cursor-layer');
      return { hidden: node.hidden, children: node.childElementCount };
    });
    assert.ok(!layer.hidden && layer.children > 0,
      "the slab cell drew the cursor target, the point on the slab's centre plane");
    console.log("the cursor row: the slab cell's stamp and drawn target asserted");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-trap, AC19, over the armed viewer: after the armed trap, the
 * respawn's first request is the held slab at the held thickness and
 * blend, and the controls agree with the redrawn cell.
 */
async function observeTrap(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder, query: "?ocelli-test-trap-volume" });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await page.waitForFunction(() => volumeWorker === null
      && !viewports[0].dom.fault.hidden, null, { timeout: 30000 });
    assert.match(await statusText(page), /The volume worker hit a trap/,
      "the trap names itself in the status line");

    // The thickness commit holds while the worker is dead: no residency,
    // so the batched flush sends nothing, and the state survives.
    await setThickness(page, 0, 10);
    await page.waitForTimeout(400);
    assert.equal((await state(page, 0)).thickness, 10, "the held thickness survived the trap");

    // The mode change is the next use: the worker respawns, the re-stage
    // runs, and the first request after the construct is the held slab.
    await mode(page, 0, "sagittal");
    await page.waitForFunction(() => volumeWorker !== null, null, { timeout: 40000 })
      .catch(() => {});
    assert.ok(await page.evaluate(() => volumeWorker !== null),
      "the mode change respawned the volume worker");
    await waitOut(page, "construct", 60000);
    await waitSlabReply(page, 0, 60000);
    const entries = await log(page);
    const constructAt = entries.findLastIndex((entry) => entry.dir === "out" && entry.m.kind === "construct");
    assert.ok(constructAt >= 0, "the respawn constructed the residency");
    const after = entries.slice(constructAt + 1)
      .find((entry) => entry.dir === "out" && (entry.m.kind === "slab" || entry.m.kind === "plane"));
    assert.ok(after, "a request followed the construct");
    assert.equal(after.m.kind, "slab",
      "the first request after the re-stage is the held slab, AC19");
    assert.equal(after.m.thicknessMm, 10, "the first slab request carried the held 10 mm");
    assert.equal(after.m.blend, 0, "the first slab request carried the held Composite");
    const shown = await state(page, 0);
    // The sagittal plane at index 24 of the extent 48 has the reach 23
    // and the 1.0 mm column step, so thickness 10 mm counts 11 samples
    // and the maximum is 2 * 23 * 1.0 = 46.0 mm, PS3.3 C.7.6.2 Table
    // C.7-10.
    const reply = (await slabReplies(page)).at(-1);
    assert.ok(reply, "the respawn's slab request answered slabFacts");
    assert.equal(reply.sampleCount, 11, "the slabFacts reply names the sagittal count 11");
    assert.equal(reply.stepMm, 1, "the slabFacts reply names the 1.0 mm sagittal step");
    assert.equal(reply.maxThicknessMm, 46, "the sagittal reply names the 46.0 mm maximum");
    assert.equal(shown.facts.sampleCount, 11, "the page's record carries the reply's sample count");
    await waitPresented(page, 10);
    const words = await slabWords(page, 0);
    assert.equal(words.value, "10", "the thickness control agrees with the redrawn cell");
    assert.equal(words.max, "46", "the input's max follows the sagittal frame's maximum");
    assert.equal(words.readout, "11 samples, max 46.00 mm, drawn 10.00 mm",
      "the readout names the drawn slab");
    console.log("f-253-trap: the respawn's first request was the held slab and the controls agree");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-drawn-restore, the lead ruling after slice 5 review pass 1, on
 * the GPU: a refusal restores the whole drawn state from the reply's
 * drawn record, the held slab's own still index, thickness and blend, a
 * scroll after the refusal sends the restored thickness and draws, and a
 * refused MIP leaves the select on the held blend. Each restore
 * assertion is red with only the index restored.
 */
async function observeDrawnRestore(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    // The held slab: composite 10 mm at the still index 6.
    await clearLog(page);
    await setThickness(page, 0, 10);
    const held = await waitOutMatch(page, "slab", { viewport: 0, index: STILL, thicknessMm: 10, blend: 0 });
    await waitReply(page, held.id, true);
    await waitPresented(page, 10);
    const heldFp = await fingerprint(page, 0);

    // The 60 mm refusal: the request goes out as typed and refuses
    // slab-incomplete with the drawn record beside it, and the page
    // restores the record's index, thickness and blend.
    await clearLog(page);
    await setThickness(page, 0, 60);
    const refused60 = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 60 });
    const refusal = await waitReply(page, refused60.id, false);
    assert.equal(refusal.name, "slab-incomplete",
      `the over-thickness refusal names itself, got ${JSON.stringify(refusal)}`);
    assert.equal(refusal.drawn.index, STILL, "the refusal carries the held slab's drawn record");
    assert.equal(refusal.drawn.thicknessMm, 10, "the drawn record names the held thickness");
    assert.equal(refusal.drawn.blend, 0, "the drawn record names the held blend");
    const restored = await state(page, 0);
    assert.equal(restored.index, STILL, "the refusal restored the drawn still index");
    assert.equal(restored.thickness, 10,
      "the refusal restored the held thickness from the drawn record, red with only "
      + "the index restored");
    assert.equal(restored.blend, 0,
      "the refusal restored the held blend from the drawn record, red with only "
      + "the index restored");
    const words = await slabWords(page, 0);
    assert.equal(words.value, "10", "the thickness control shows the restored 10");
    assert.equal(words.blend, "0", "the blend select shows the held Composite");
    assert.equal(await fingerprint(page, 0), heldFp,
      "the held slab keeps showing through the refusal, D3's agreement");

    // The scroll after the refusal draws at the restored thickness: the
    // request carries index 7 and the restored 10, answers slabFacts and
    // the canvas changes, the cell not wedged at the refused 60.
    await clearLog(page);
    await page.evaluate(() => showIndex(viewports[0], 7));
    const scrolled = await waitOutMatch(page, "slab", { viewport: 0, index: 7, thicknessMm: 10, blend: 0 });
    await waitReply(page, scrolled.id, true);
    await waitPresented(page, 10);
    assert.equal((await state(page, 0)).index, 7, "the scroll left the page's index on 7");
    assert.notEqual(await fingerprint(page, 0), heldFp,
      "the scroll drew index 7's slab, the picture changed");
    const drawnFp = await fingerprint(page, 0);

    // The refused MIP: the reader's MIP pick and an over-thickness 60
    // land in one commit frame, so one flush sends one slab request
    // carrying both, it refuses, and the select returns to the held
    // blend from the drawn record, AC19's rejected shape undone.
    await clearLog(page);
    await page.evaluate(() => {
      const vp = viewports[0];
      vp.dom.mprBlendSelect.value = "1";
      vp.dom.mprBlendSelect.dispatchEvent(new Event("change"));
      vp.dom.mprThickness.value = "60";
      vp.dom.mprThickness.dispatchEvent(new Event("change"));
    });
    const mip = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 60, blend: 1 });
    const mipRefusal = await waitReply(page, mip.id, false);
    assert.equal(mipRefusal.name, "slab-incomplete", "the refused MIP names its refusal");
    assert.equal(mipRefusal.drawn.blend, 0, "the drawn record names the held Composite");
    const afterMip = await state(page, 0);
    assert.equal(afterMip.blend, 0,
      "the refused MIP restored the held blend, red with only the index restored");
    assert.equal(afterMip.thickness, 10, "the refused MIP restored the held thickness");
    assert.equal((await slabWords(page, 0)).blend, "0",
      "the select shows the held Composite, never a blend the canvas is not drawing");
    assert.equal(await fingerprint(page, 0), drawnFp,
      "the held slab keeps showing through the refused MIP");
    console.log("f-253-drawn-restore: the whole drawn state restored on every refusal");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-tier-restore, the lead ruling's no-record half, on tier C: every
 * slab thickness refuses tier-c-unavailable and no drawn record comes
 * back, the cell holding no slab, so the page restores thickness 0 and
 * the shown stamp's index, and a scroll after the refusal sends the plane
 * and draws it, the page's index left on the drawn plane, the review D1
 * tier C case. Red with the restore leaving the thickness at 10, the
 * scroll then sending the slab that refuses and the plane never drawing.
 */
async function observeTierRestore(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: TIER_C_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    const planeFp = await fingerprint(page, 0);
    await clearLog(page);
    await setThickness(page, 0, 10);
    const slab = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10 });
    const refusal = await waitReply(page, slab.id, false);
    assert.equal(refusal.name, "tier-c-unavailable", "the tier C slab request refuses by name");
    assert.ok(!("drawn" in refusal),
      "no drawn record rides the tier C refusal, the cell holding no slab");
    const restored = await state(page, 0);
    assert.equal(restored.thickness, 0,
      "the page restored thickness 0, the cell holding no slab, the lead ruling's "
      + "no-record half");
    assert.equal(restored.index, STILL,
      "the page's index returned to the shown stamp's plane, red with the index left "
      + "at the refused 7");
    assert.equal((await slabWords(page, 0)).value, "0",
      "the thickness control shows the restored 0");
    assert.equal(await fingerprint(page, 0), planeFp, "the plane keeps showing, AC11");

    // The scroll after the refusal: thickness 0 sends the plane at the
    // scrolled index, answers facts and draws it, the page's index left
    // on the drawn plane.
    await clearLog(page);
    await page.evaluate(() => showIndex(viewports[0], 7));
    const plane = await waitOutMatch(page, "plane", { viewport: 0, index: 7 });
    await waitReply(page, plane.id, true);
    await waitPresented(page, 0);
    assert.equal((await state(page, 0)).index, 7,
      "the page's index left on the drawn plane");
    assert.notEqual(await fingerprint(page, 0), planeFp,
      "the plane at index 7 drew, the picture changed");
    console.log("f-253-tier-restore: the no-record restore and the drawn plane's index asserted");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-max-quiet, review N3, on the GPU: a window drag on a slab cell
 * re-presents the held thickness every frame but sends no plane or slab
 * request for the neighbouring MPR cell, the re-read running when the
 * cell's held slab changes, the arrival mark that already completed, not
 * on every presented frame.
 */
async function observeMaxQuiet(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await page.evaluate(() => setLayout(2, 1));
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await pickSeries(page, 1, 1);
    await mode(page, 1, "axial");
    await waitFacts(page, 0, 45000);
    await waitFacts(page, 1);
    await setThickness(page, 0, 10);
    const slab = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10 });
    await waitReply(page, slab.id, true);
    await waitPresented(page, 10);
    // Cell 1's pass 6 re-read: the held slab's arrival marked it once, the
    // equal plane request answering with the fresh maximum. The wait for
    // its reply ends the marked window, so the drag's count starts clean.
    const reread = await waitOutMatch(page, "plane", { viewport: 1 });
    await waitReply(page, reread.id, true);

    // The drag drives the flush: window messages for cell 0 and
    // presented events at the held thickness both land.
    await clearLog(page);
    await page.evaluate(() => setTool("wl"));
    const box = await page.locator('.cell[data-cell="0"]').boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width / 2 + 120, box.y + box.height / 2, { steps: 24 });
    await page.mouse.up();
    await waitOutMatch(page, "window", { viewport: 0 });
    await waitPresented(page, 10);
    const toOne = (await log(page)).filter((entry) => entry.dir === "out"
      && entry.m.viewport === 1
      && (entry.m.kind === "plane" || entry.m.kind === "slab"));
    assert.deepEqual(toOne.map((entry) => entry.m.kind), [],
      "the window drag on the slab cell sent the neighbouring MPR cell no request, N3");
    console.log("f-253-max-quiet: the drag re-presented the slab and sent the neighbour nothing");
    await page.close();
  } finally {
    await browser.close();
  }
}

async function main() {
  ensureVolumeModule();
  const { chromium } = await loadPlaywright();
  const binary = await ensureViewerBinary("release", true);
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f253-slab-"));
  const server = await startViewer(binary);
  console.log(`viewer ${server.url} pid ${server.pid}`);
  try {
    writeFolder(folder);
    await observeTierSlab(server.url, chromium, folder);
    console.log("the tier C rows: all asserted");
    await observeTierRestore(server.url, chromium, folder);
    console.log("f-253-tier-restore: all asserted");
    await observePrimary(server.url, chromium, folder);
    console.log("f-253-primary: all asserted");
    await observeSurface(server.url, chromium, folder);
    console.log("f-253-surface: all asserted");
    await observeRefusal(server.url, chromium, folder);
    console.log("f-253-refusal-retry: all asserted");
    await observeDrawnRestore(server.url, chromium, folder);
    console.log("f-253-drawn-restore: all asserted");
    await observeOwnership(server.url, chromium, folder);
    console.log("f-253-ownership: all asserted");
    await observeMaxQuiet(server.url, chromium, folder);
    console.log("f-253-max-quiet: all asserted");
    await observeCursorSlab(server.url, chromium, folder);
    console.log("the cursor row: all asserted");
    ensureVolumeTrapProbe();
    const armed = await startViewer(binary, { OCELLI_TEST_ARMING: "1" });
    console.log(`armed viewer ${armed.url} pid ${armed.pid}`);
    try {
      const armedGlue = await (await fetch(`${armed.url}lib/ocelli-volume/ocelli_wasm.js`)).text();
      assert.ok(armedGlue.includes("panic_probe_trigger"), "the armed volume module route serves the trap probe build");
      await observeTrap(armed.url, chromium, folder);
    } finally {
      await stopByPid(armed.pid);
    }
  } finally {
    await stopByPid(server.pid);
    rmSync(folder, { recursive: true, force: true });
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.stack : String(error));
    process.exitCode = 1;
  });
}
