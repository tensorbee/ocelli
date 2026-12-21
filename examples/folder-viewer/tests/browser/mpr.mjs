// F-203 slice D, fix round 2. The MPR browser case, Approach step 7, one
// row per defect the slice D review pass 2 saw in a real browser, plus the
// tier row the pass 2 ruling ordered and the ring rows S1 names.
//
//   D1  the construct reply's extents reach the page as a plain array of
//       three numbers, so a named plane opens at its axis centre and the
//       wheel moves it. D8's ruling: a named plane's still index runs over
//       that plane's own axis, the page learns each extent from the
//       construct reply, never by computing it.
//   D2  a mode change between MPR planes sends one plane message of the
//       new mode and the cell draws that plane under the new label.
//   D3  the edge letters, the corner text and the scale bar repaint from
//       the facts reply on entry, on each facts reply and on each mode
//       change, so a coronal cell's edges read R, L, H, F.
//   D4  the corner window text is the window the worker applied, the
//       facts reply's window, never the stack's last shown window.
//   D5  Probe is a mark tool here and refuses at the pointer on an MPR
//       cell like the other mark tools, adding no mark.
//   D6  the acquired plane opens on the volume slice that holds the
//       cell's current stack image, mapped from the stack position to the
//       spatial slice, never sent as the stack position. The fixture
//       series whose Instance Number ascends while z descends separates
//       the two orders, PS3.3 C.7.6.2.1-1 for the geometry.
//   D7  a series replace in an MPR cell keeps the new series' remembered
//       position and opens the acquired plane on its current image.
//   D8  after an armed volume worker trap, a mode change respawns the
//       worker and the fault text clears on every redrawn cell, hidden
//       ones too, through the arming the F-202 AC25 and AC26 rows use.
//   D9  the plane box follows the cell, so a layout change and a window
//       resize send the resize message and the plane fills the cell at
//       the facts aspect, AC24.
//   S1  the frame drain rows: a presented event reaches the page through
//       the frame's one drain, at most one drain per animation frame,
//       and a window commit's presented event is not held to the next
//       scheduled frame.
//   T   the tier row, the pass 3 ruling: with WebGPU enabled on this host
//       the bind answers a GPU tier, the facts arrive, and the plane's
//       pixels match the hand-computed values, fitted to the cell, so a
//       bind that refuses is a red row and not an untested tier. The
//       worker realm's GPU calls are counted, so the row also asserts one
//       detection per worker, the lead ruling. The tier C branch keys on
//       the counted adapter results, the pass 5 ruling, never on the bind
//       reply it is testing, and on the counter's own marker line, the
//       pass 6 N1 ruling: a worker with no [gpucount] line at all is red
//       here, not read as an adapter that answered null. A host whose
//       worker resolves no adapter ends on tier C and says so.
//   S3  the first-draw camera row, the pass 4 ruling: with the page's
//       resize sender held over one coronal to oblique switch, the plane
//       redraw stands under the camera show_plane installs, and the three
//       hand-computed bands around and inside the fitted rect match, so a
//       removed first-draw set_view is red here and not only behind the
//       resize refit. The release is watched by the bitmap extent and the
//       resize count, the pass 5 S2 ruling.
//   A   the oblique angle row, the pass 5 D2 ruling, the pass 6 D1
//       ruling and pass 8's own: the two .mpr-angle labels and their
//       inputs are visible in the oblique mode, a typed angle, real key
//       events on a clicked field committed by Tab and by Enter, sends its
//       own plane message, the worker answers a new plane's facts, the
//       redrawn bitmap left the 0-degree draw, and the draw tick's report
//       naming the committed angle. The pass 8 D1 ruling: each key proves
//       it reached the field by what it does to the field's own value,
//       and that no shortcut ran by the shortcut's own observable, the N2
//       refusal line for the delete keys, the window message for the
//       digits, and the field's commit for the ArrowUp, with one mark
//       drawn and left selected first so the N2 refusal is live.
//   FM  the focus and marks row, pass 7's N1 and N2 rulings: Enter
//       commits the angle and returns focus to the cell, so ArrowDown
//       steps the slice again, and Backspace and Delete on the MPR cell
//       delete nothing the cell does not draw.
//
// The fixtures are two synthetic CT series of 20 axial slices, 48 columns
// by 32 rows, built in this script with shortEl and longEl the way
// window.mjs builds its fixtures, PS3.3 C.7.6.2.1-1 for the planes:
//
//   series 1, the ascending series. IOP `1\0\0\0\1\0`, PixelSpacing
//     `1.0\1.0`, SliceThickness 5, IPP of slice k `(0, 0, 5k)`, Instance
//     Number k+1, so the stack order and the spatial order agree.
//   series 2, the reversed series. The same grid with IPP of slice k
//     `(0, 0, (19-k)*5)` and Instance Number k+1, so the stack position
//     p holds the spatial slice 19-p. Each slice carries Window Center
//     `40+k` and Width 400, so sorted slice 0, the slice with the lowest
//     z at k=19, holds the plane's initial window, PS3.3 C.11.2.
//
// Both series store the modality value 10*column + 20*k with intercept
// -1024 and slope 1, so a probe at column 0 names its slice k with the
// value 20k, and the probe's patient z names it again, 5k on series 1
// and (19-k)*5 on series 2. The files carry no patient attributes and
// live in a temporary folder removed at exit. The viewer starts with
// OCELLI_PORT=0, the URL it prints is read, and it stops by its PID.

// Browser globals inside page.evaluate callbacks. The names the lint
// config already grants the browser suites, viewports, showIndex,
// chooseWindow, currentImage and notes among them, are not repeated here.
/* global setTool, setLayout, windowInfo, positions, volumeWorker, remoteOwner,
   volumeLayout, volumeProbePixel, volumeRequestProbe, volumeSendResize, volumeSchedule,
   OffscreenCanvas, requestAnimationFrame, PerformanceObserver,
   cells, residencyHandleOf, requireExport */

import { viewerAction } from "./viewer-tool.mjs";
import { newRemoteObservationPage } from "./dicomweb.mjs";
import { expectVolumeCapture } from "./documents.mjs";
import { choosePicker } from "./select-picker.mjs";
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import { setTimeout as pause } from "node:timers/promises";

import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
// The launch args and the worker-realm adapter counter are the shared
// module's, review N1 of F-253 slice 5 pass 1, so the two suites' values
// cannot drift.
import { GPU_ARGS, GPU_COUNT_WRAP, TIER_C_ARGS } from "./gpu_env.mjs";

const REPO = fileURLToPath(new URL("../../../../", import.meta.url));
const STUDY = "2.25.2031100";
const ASC = "2.25.2031101";
const REV = "2.25.2031102";
const SLICES = 20;

const CORONAL_LETTERS = ["R", "L", "H", "F"];
const SAGITTAL_LETTERS = ["A", "P", "H", "F"];
const ASPECT = 48 / 32;
const ASPECT_TOLERANCE = 0.02;

function text(value, nul = false) {
  // PS3.5 6.2: UI pads with one NULL, other text VRs with a space.
  return Buffer.from(value.length % 2 ? value + (nul ? "\0" : " ") : value, "ascii");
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
 */
function mprSlice({ uid, series, number, k, z, windowCenter, spacing = "1.0\\1.0", study = STUDY, fractional = null,
  columns = 48, rows = 32, sampleAt = null, windowFunction = "LINEAR" }) {
  const sopClass = "1.2.840.10008.5.1.4.1.1.2";
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", text(sopClass, true)),
    shortEl(0x0002, 0x0003, "UI", text(uid, true)),
    shortEl(0x0002, 0x0010, "UI", text("1.2.840.10008.1.2.1", true)),
    shortEl(0x0002, 0x0012, "UI", text("2.25.203", true)),
  ]);
  const groupLength = Buffer.alloc(4);
  groupLength.writeUInt32LE(meta.length);
  // Stored = modality + 1024: the modality value 10*column + 20*k behind
  // the Rescale intercept -1024 and slope 1, PS3.3 C.7.6.2.1-1.
  const pixels = Buffer.alloc(columns * rows * 2);
  for (let at = 0; at < columns * rows; at += 1) {
    const column = at % columns;
    pixels.writeUInt16LE(sampleAt?.(Math.floor(at / columns))
      ?? fractional?.sample ?? (1024 + 10 * column + 20 * k), at * 2);
  }
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    shortEl(0x0008, 0x0016, "UI", text(sopClass, true)),
    shortEl(0x0008, 0x0018, "UI", text(uid, true)),
    shortEl(0x0008, 0x0060, "CS", text("CT")),
    shortEl(0x0020, 0x000d, "UI", text(study, true)),
    shortEl(0x0020, 0x000e, "UI", text(series, true)),
    shortEl(0x0020, 0x0011, "IS", text(number)),
    shortEl(0x0020, 0x0013, "IS", text(String(k + 1))),
    // PS3.3 C.7.6.2.1-1: the slices of one volume share one Frame of
    // Reference UID, which the volume route refuses without.
    shortEl(0x0020, 0x0052, "UI", text("2.25.2031103", true)),
    shortEl(0x0018, 0x0050, "DS", text("5")),
    ...(fractional?.spacingBetweenSlices ? [
      shortEl(0x0018, 0x0088, "DS", text(fractional.spacingBetweenSlices)),
    ] : []),
    shortEl(0x0020, 0x0032, "DS", text(`${fractional ? "11\\13" : "0\\0"}\\${z}`)),
    shortEl(0x0020, 0x0037, "DS", text("1\\0\\0\\0\\1\\0")),
    shortEl(0x0028, 0x0002, "US", u16(1)),
    shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2")),
    shortEl(0x0028, 0x0010, "US", u16(rows)),
    shortEl(0x0028, 0x0011, "US", u16(columns)),
    shortEl(0x0028, 0x0030, "DS", text(spacing)),
    shortEl(0x0028, 0x0100, "US", u16(16)),
    shortEl(0x0028, 0x0101, "US", u16(16)),
    shortEl(0x0028, 0x0102, "US", u16(15)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
    shortEl(0x0028, 0x1050, "DS", text(String(windowCenter))),
    shortEl(0x0028, 0x1051, "DS", text(fractional?.width ?? "400")),
    shortEl(0x0028, 0x1056, "CS", text(windowFunction)),
    shortEl(0x0028, 0x1052, "DS", text(fractional?.intercept ?? "-1024")),
    shortEl(0x0028, 0x1053, "DS", text(fractional?.slope ?? "1")),
    longEl(0x7fe0, 0x0010, "OW", pixels),
  ]);
}

function writeBetweenSlicesFolder(folder, includeNonuniform) {
  // PS3.3 C.7.6.2.1.1. Instance Numbers order the stack at z 20, 0,
  // 10. The patient axis orders it at z 0, 10, 20. In-plane origin
  // (11, 13) gives the spatial midpoint an origin of (11, 13, 5).
  const stack = [[20, 102], [0, 100], [10, 103]];
  const mappings = [
    { center: 101, width: "5", intercept: "0", slope: "1" },
    { center: 101.5, width: "9", intercept: "-100", slope: "2" },
  ];
  if (includeNonuniform) mappings.push({ ...mappings[0], spacingBetweenSlices: "10" });
  for (const [seriesIndex, mapping] of mappings.entries()) {
    const number = String(seriesIndex + 1);
    const series = `2.25.2619.${number}`;
    for (const [k, [z, sample]] of stack.entries()) {
      writeFileSync(join(folder, `${number}-${k}.dcm`), mprSlice({
        uid: `${series}.${k + 1}`, series, number, k, z: mapping.spacingBetweenSlices && z === 10 ? 5 : z,
        windowCenter: mapping.center, fractional: { ...mapping, sample },
      }));
    }
  }
}

/** The two series, one file per slice, named so the list order is stable. */
function writeFolder(folder, sliceStep = 5) {
  for (let k = 0; k < SLICES; k += 1) {
    // Series 1, ascending: z rises with the Instance Number.
    writeFileSync(join(folder, `a-${String(k).padStart(2, "0")}.dcm`),
      mprSlice({ uid: `${ASC}.${k + 1}`, series: ASC, number: "1", k, z: sliceStep * k, windowCenter: 40 }));
    // Series 2, reversed: the Instance Number ascends while z descends,
    // and each slice carries its own file window centre 40+k.
    writeFileSync(join(folder, `b-${String(k).padStart(2, "0")}.dcm`),
      mprSlice({ uid: `${REV}.${k + 1}`, series: REV, number: "2", k, z: (SLICES - 1 - k) * sliceStep, windowCenter: 40 + k }));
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
// frame counter the drain rows read, and the volume module fetches.
const INSTRUMENT = () => {
  window.__log = [];
  window.__frames = 0;
  window.__volumeFetches = 0;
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
  const observer = new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) {
      if (entry.name.includes("ocelli-volume") || entry.name.endsWith("/volume-worker.js")) {
        window.__volumeFetches += 1;
      }
    }
  });
  observer.observe({ type: "resource", buffered: true });
};

async function openPage(browser, url, options = {}) {
  const page = await newRemoteObservationPage(browser, { viewport: { width: 1400, height: 900 }, deviceScaleFactor: options.dpr || 1 });
  page.setDefaultTimeout(30000);
  page.on("pageerror", (e) => console.log("pageerror", String(e)));
  await page.addInitScript(INSTRUMENT);
  await page.goto(options.query ? url + options.query : url);
  await page.locator("#folder").setInputFiles(options.folder);
  await page.waitForFunction((count) => document.getElementById("status").textContent
    .startsWith(`${count} series.`), options.seriesCount ?? 2);
  await page.waitForTimeout(800);
  return page;
}

const sel = (cell) => `.cell[data-cell="${cell}"] .mpr-select`;
async function mode(page, cell, m) {
  await choosePicker(page, page.locator(sel(cell)), m);
}
async function pickSeries(page, cell, n) {
  const box = await page.locator(`.cell[data-cell="${cell}"]`).boundingBox();
  await page.mouse.click(box.x + 5, box.y + 5);
  await page.locator("#series-list button", { hasText: `#${n}` }).first().click();
  await page.waitForTimeout(800);
}
async function waitFacts(page, cell, timeout = 30000) {
  await page.waitForFunction((c) => {
    const vp = viewports[c];
    return Boolean(vp && vp.mprFacts && vp.mprWindow && vp.mprResidency > 0);
  }, cell, { timeout });
  await page.waitForTimeout(500);
}
const log = (page) => page.evaluate(() => window.__log);
const clearLog = (page) => page.evaluate(() => { window.__log.length = 0; });
const statusText = (page) => page.evaluate(() => document.getElementById("status").textContent);
const state = (page, cell) => page.evaluate((c) => {
  const vp = viewports[c];
  return { mode: vp.mprMode, index: vp.mprIndex, extents: vp.mprExtents, facts: vp.mprFacts,
    win: vp.mprWindow, residency: vp.mprResidency, seriesKey: vp.seriesKey };
}, cell);
const edges = (page, cell) => page.evaluate((c) => Array.from(document.querySelectorAll(`.cell[data-cell="${c}"] .edge`))
  .map((node) => (node.hidden ? "-" : node.textContent)), cell);
const corners = (page, cell) => page.evaluate((c) => {
  const dom = viewports[c].dom.corners;
  return { tl: dom.tl.hidden ? "-" : dom.tl.textContent, tr: dom.tr.hidden ? "-" : dom.tr.textContent,
    bl: dom.bl.hidden ? "-" : dom.bl.textContent, br: dom.br.hidden ? "-" : dom.br.textContent,
    scaleHidden: viewports[c].dom.scale.hidden };
}, cell);
const noteCount = (page) => page.evaluate(() => {
  let n = 0;
  for (const value of notes.values()) n += Array.isArray(value) ? value.length : 1;
  return n;
});
const planeMessages = async (page) => (await log(page))
  .filter((entry) => entry.dir === "out" && entry.m.kind === "plane")
  .map((entry) => ({ mode: entry.m.mode, index: entry.m.index }));
const presentedEvents = async (page) => (await log(page))
  .filter((entry) => entry.dir === "in" && entry.m.kind === "events")
  .flatMap((entry) => entry.m.events.filter((event) => event.kind === "presented"));
const planeBox = (page, cell) => page.evaluate((c) => {
  const canvas = viewports[c].mprCanvas.getBoundingClientRect();
  const cellBox = viewports[c].dom.cell.getBoundingClientRect();
  return { canvas: [canvas.width, canvas.height], cell: [cellBox.width, cellBox.height] };
}, cell);

/** A probe request at a fractional position of the plane canvas. */
async function probeAt(page, cell, fx, fy) {
  await page.evaluate(([c, x, y]) => {
    const rect = viewports[c].mprCanvas.getBoundingClientRect();
    const clientX = rect.left + rect.width * x;
    const clientY = rect.top + rect.height * y;
    const pixel = volumeProbePixel(viewports[c].mprFacts, rect, clientX, clientY);
    volumeRequestProbe(viewports[c], pixel.column, pixel.row);
  }, [cell, fx, fy]);
  await page.waitForTimeout(700);
  const replies = await log(page);
  const mine = replies.filter((entry) => entry.dir === "in" && entry.m.kind === "probe" && entry.m.ok === true);
  return mine.length ? mine[mine.length - 1].m : null;
}

/** Distinct display bytes sampled from the plane canvas, the canvas read
 * remote-display.mjs's transferred-canvas observation uses. */
const planePixels = (page, cell) => page.evaluate((c) => {
  const canvas = viewports[c].mprCanvas;
  const copy = document.createElement("canvas");
  copy.width = canvas.width;
  copy.height = canvas.height;
  const ctx = copy.getContext("2d");
  ctx.drawImage(canvas, 0, 0);
  const data = ctx.getImageData(0, 0, copy.width, copy.height).data;
  const distinct = new Set();
  const stride = Math.max(4, Math.floor(data.length / 4 / 64) * 4);
  for (let at = 0; at < data.length; at += stride) distinct.add(data[at]);
  return { width: canvas.width, height: canvas.height, distinct: distinct.size };
}, cell);

/** The plane canvas's whole bitmap fingerprint, an FNV-1a over the copied
 * draw's red bytes with the bitmap extent in front. S2's lead ruling after
 * review pass 6: the angle row compares the redrawn bitmap with the
 * 0-degree one, beside the facts grid. Pass 7's D2 ruling narrows what it
 * watches: a new angle changes the facts grid and the page resizes the
 * cell, so the resize alone changes the fingerprint, and the row's report
 * assertion, the draw tick's plane report naming the committed angle, is
 * what watches the skipped `show_ortho` or the skipped tick. The canvas
 * read is planePixels' copied draw. */
function readPlaneFingerprint([cell, restored = null]) {
  const canvas = viewports[cell].mprCanvas;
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
  const extent = `${copy.width}x${copy.height}:`;
  const fingerprint = `${extent}${(hash >>> 0).toString(16)}`;
  // The worker reply can precede the placeholder canvas update. Retry a
  // cleared canvas at the expected extent and surface any other mismatch.
  if (restored !== null && restored.startsWith(extent) && fingerprint !== restored &&
      data.every((value) => value === 0)) return false;
  return fingerprint;
}

const planeFingerprint = (page, cell) => page.evaluate(readPlaneFingerprint, [cell]);

/** The red display byte at device coordinates of the plane canvas, the
 * tier row's hand-value read. The coordinates are computed in the test
 * from the facts reply and the canvas extent, never in the page. */
const planeBytesAt = (page, cell, points) => page.evaluate(([c, pts]) => {
  const canvas = viewports[c].mprCanvas;
  const copy = document.createElement("canvas");
  copy.width = canvas.width;
  copy.height = canvas.height;
  const ctx = copy.getContext("2d");
  ctx.drawImage(canvas, 0, 0);
  const data = ctx.getImageData(0, 0, copy.width, copy.height).data;
  return pts.map(([x, y]) => data[(y * copy.width + x) * 4]);
}, [cell, points]);

const canvasCenter = (page, cell) => page.evaluate((c) => {
  const rect = viewports[c].mprCanvas.getBoundingClientRect();
  return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
}, cell);

async function waitBetweenSlicesFacts(page, mode, index) {
  const result = await page.waitForFunction(([wireMode, wanted]) => {
    const request = window.__log.findLast(({ dir, m }) => dir === "out" && m.kind === "plane" &&
      m.viewport === 0 && m.mode === wireMode && m.index === wanted)?.m;
    return request && window.__log.find(({ dir, m }) => dir === "in" && m.kind === "facts" &&
      m.id === request.id && m.viewport === request.viewport && m.generation === request.generation)?.m;
  }, [mode, index]);
  return result.jsonValue();
}

async function waitBetweenSlicesByte(page, expected) {
  const result = await page.waitForFunction((grey) => {
    const plane = document.querySelector('.cell[data-cell="0"] .mpr-plane');
    if (!plane?.width || !plane.height) return false;
    const copy = document.createElement("canvas");
    copy.width = 1;
    copy.height = 1;
    const context = copy.getContext("2d");
    context.drawImage(plane, Math.floor(plane.width / 2), Math.floor(plane.height / 2), 1, 1, 0, 0, 1, 1);
    const pixel = context.getImageData(0, 0, 1, 1).data;
    return pixel[0] === grey && pixel[1] === grey && pixel[2] === grey && pixel[3] === 255
      ? Array.from(pixel) : null;
  }, expected);
  try { return await result.jsonValue(); } finally { await result.dispose(); }
}

async function setBetweenSlicesPosition(page, position, index) {
  await clearLog(page);
  await position.evaluate((input, value) => {
    input.valueAsNumber = value;
    input.dispatchEvent(new window.Event("input", { bubbles: true }));
  }, index);
  const facts = await waitBetweenSlicesFacts(page, 5, index);
  await page.waitForFunction((value) => document.querySelector('.cell[data-cell="0"] [data-between-slices-readout]')
    ?.textContent.startsWith(`${value.toFixed(2)} ·`), index);
  return facts;
}

async function waitVolumeStatus(page, kind, accepted, name = null) {
  const result = await page.waitForFunction(([command, ok, reason]) => {
    const requests = window.__log.filter(({ dir, m }) => dir === "out" && m.kind === command && m.viewport === 0);
    return window.__log.find(({ dir, m }) => dir === "in" && m.kind === "status" && m.ok === ok &&
      (reason === null || m.name === reason) && requests.some(({ m: request }) => request.id === m.id))?.m;
  }, [kind, accepted, name]);
  return result.jsonValue();
}

async function betweenSlicesToolAdmission(page, cell, position) {
  const namedRefusal = "The volume route refused: fractional-plane.";
  const held = await planeFingerprint(page, 0);
  await clearLog(page);
  await mode(page, 0, "sagittal");
  assert.equal(await statusText(page), namedRefusal);
  assert.equal(await cell.locator(".mpr-select").inputValue(), "acquired");
  const slab = cell.locator(".mpr-thickness");
  assert.equal(await slab.isVisible(), false);
  // A queued change can still reach the backing control after it hides.
  await slab.evaluate((input) => {
    input.value = "3";
    input.dispatchEvent(new window.Event("change", { bubbles: true }));
  });
  assert.equal(await statusText(page), namedRefusal);
  assert.equal(await position.inputValue(), "0.5");
  assert.equal(await planeFingerprint(page, 0), held);
  assert.equal((await log(page)).some(({ dir, m }) => dir === "out" && ["plane", "slab"].includes(m.kind)), false);

  await viewerAction(page.locator("#layout"), "click");
  await page.getByRole("menuitem", { name: "2 by 1" }).click();
  await pickSeries(page, 1, 1);
  await page.waitForFunction(() => Boolean(viewports[1]?.paintedImage));
  await viewerAction(page.locator("#toggle-cursor"), "click");
  await clearLog(page);
  const source = await page.locator('.cell[data-cell="1"] canvas.view').boundingBox();
  assert.ok(source);
  await page.mouse.move(source.x + source.width / 2, source.y + source.height / 2);
  await page.waitForFunction(() => window.__log.some(({ dir, m }) => dir === "in" && m.kind === "cursor" && m.ok &&
    m.targets.some((target) => target.mode === 5 && target.index === 0.5 && target.status === "fractional-fixed")));
  const note = cell.locator(".cursor-note");
  await note.waitFor({ state: "visible" });
  assert.equal(await note.textContent(), "A between-slice plane does not follow the cursor.");
  assert.equal(await position.inputValue(), "0.5");
  await waitBetweenSlicesByte(page, 191);
  await viewerAction(page.locator("#toggle-cursor"), "click");

  // The preset reads the outlined whole-frame series. Its different
  // fractional peer must keep the current layout, owner and bitmap.
  await pickSeries(page, 1, 2);
  await page.waitForFunction(() => viewports[1].dom.cell.classList.contains("active") &&
    viewports[1].paintedImage && viewports[1].seriesKey !== viewports[0].seriesKey);
  const addressed = () => page.evaluate(() => {
    const vp = viewports[0];
    const layoutStyle = document.getElementById("wrap").style;
    return {
      layout: [layoutStyle.getPropertyValue("--columns"), layoutStyle.getPropertyValue("--rows")],
      series: vp.seriesKey, generation: vp.mprGeneration, residency: vp.mprResidency,
      mode: vp.mprMode, spatialIndex: vp.mprShownSnap?.acquired?.spatialIndex,
    };
  });
  const heldPeer = await addressed();
  assert.deepEqual(heldPeer.layout, ["2", "1"]);
  assert.equal(heldPeer.spatialIndex, 0.5);
  const heldPeerPixels = await planeFingerprint(page, 0);
  await clearLog(page);
  await viewerAction(page.locator("#mpr-preset"), "click");
  assert.equal(await statusText(page), namedRefusal);
  assert.deepEqual(await addressed(), heldPeer);
  assert.equal(await position.inputValue(), "0.5");
  assert.equal(await planeFingerprint(page, 0), heldPeerPixels);
  assert.equal((await log(page)).some(({ dir, m }) => dir === "out" && m.viewport === 0 &&
    ["stage", "construct", "release", "plane"].includes(m.kind)), false);
  console.log("F-261 preset preserved the inactive fractional peer's layout, residency and physical bitmap");

  await clearLog(page);
  await viewerAction(page.locator("#layout"), "click");
  await page.getByRole("menuitem", { name: "1 by 1" }).click();
  await waitVolumeStatus(page, "resize", true);
  await waitBetweenSlicesByte(page, 191);
}

async function betweenLifecycleObserver(page, cell, channelName, url, receiptRun) {
  const { observeImagesControl } = await import("./rendered-workflows.mjs");
  const { betweenLifecycleControl, emitBetweenLifecycle } = await import("./between-lifecycle-case-receipts.mjs");
  const control = await observeImagesControl(page, url, cell, betweenLifecycleControl);
  const state = async () => {
    const source = await page.evaluate(() => {
      const view = viewports[0];
      const owner = window.volumeFusionSource(view);
      const canvas = view.mprCanvas;
      const cell = canvas.closest(".cell");
      const readout = cell.querySelector("[data-between-slices-readout]");
      const position = cell.querySelector("[data-between-slices-position]");
      const toggle = cell.querySelector("[data-between-slices]");
      const copy = document.createElement("canvas");
      copy.width = copy.height = 1;
      const context = copy.getContext("2d");
      context.drawImage(canvas, Math.floor(canvas.width / 2), Math.floor(canvas.height / 2), 1, 1, 0, 0, 1, 1);
      return {
        identity: { viewport: view.cell, generation: owner?.generation, series: owner?.series,
          residency: owner?.residencyId },
        local: document.querySelector("#source-folder").classList.contains("active") &&
          !!owner?.localRecord && !view.remoteDisplayed,
        uid: owner?.identity?.seriesUid,
        visible: canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }),
        readout: readout.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) ? readout.textContent : null,
        checked: toggle.checked,
        position: toggle.checked ? Number(position.value) : null,
        extent: [canvas.width, canvas.height],
        rgba: Array.from(context.getImageData(0, 0, 1, 1).data),
      };
    });
    const fingerprint = await planeFingerprint(page, 0);
    const provider = await readMprProvider(page, channelName, source.identity);
    return { ...source, fingerprint, provider };
  };
  return { state, finish: witness => emitBetweenLifecycle({ ...receiptRun, url }, control, witness) };
}

async function betweenSlicesLifecycle(page, cell, toggle, position, observe = null) {
  const readout = cell.locator("[data-between-slices-readout]");
  const viewport = page.viewportSize();
  const heldReadout = await readout.textContent();
  const heldBitmap = await planeFingerprint(page, 0);
  const heldExtent = await cell.locator(".mpr-plane").evaluate((canvas) => [canvas.width, canvas.height]);
  const before = observe && await observe.state();
  await clearLog(page);
  await page.evaluate(witness => {
    const worker = volumeWorker;
    const original = worker.postMessage;
    worker.postMessage = function refuseOnePlane(message, transfer) {
      if (message.kind === "plane" && message.mode === 5 && message.index === 1.5) {
        worker.postMessage = original;
        if (witness) window.__f262BetweenInjected = { id: message.id, viewport: message.viewport,
          generation: message.generation, series: message.series, originalIndex: message.index };
        return original.call(this, { ...message, index: -0.5 }, transfer);
      }
      return original.call(this, message, transfer);
    };
  }, Boolean(observe));
  await position.evaluate((input) => {
    input.valueAsNumber = 1.5;
    input.dispatchEvent(new window.Event("input", { bubbles: true }));
  });
  const refusal = await waitVolumeStatus(page, "plane", false, "plane-out-of-range");
  await page.waitForFunction(() => document.querySelector('.cell[data-cell="0"] [data-between-slices-position]').value === "0.5");
  assert.equal(await statusText(page), "The volume route refused: plane-out-of-range.");
  assert.equal(await readout.textContent(), heldReadout);
  assert.equal(await planeFingerprint(page, 0), heldBitmap);
  const refused = observe && await observe.state();
  const injection = observe && await page.evaluate(id => {
    const captured = window.__f262BetweenInjected;
    const sent = window.__log.find(({ dir, m }) => dir === "out" && m.id === id && m.kind === "plane")?.m;
    return captured && { ...captured, sentIndex: sent?.index };
  }, refusal.id);

  await clearLog(page);
  await page.setViewportSize({ width: viewport.width - 280, height: viewport.height - 180 });
  await waitVolumeStatus(page, "resize", true);
  await page.waitForFunction(([w, h]) => {
    const plane = document.querySelector('.cell[data-cell="0"] .mpr-plane');
    return plane?.width !== w || plane.height !== h;
  }, heldExtent);
  await waitBetweenSlicesByte(page, 191);
  assert.equal(await readout.textContent(), heldReadout);
  const resized = observe && await observe.state();

  await clearLog(page);
  await viewerAction(page.locator("#tool-wl"), "click");
  const center = await canvasCenter(page, 0);
  await page.mouse.move(Math.floor(center.x), Math.floor(center.y));
  await page.mouse.down();
  await page.mouse.move(Math.floor(center.x) + 40, Math.floor(center.y));
  await page.mouse.up();
  const windowReply = await waitVolumeStatus(page, "window", true);
  const windowCommand = (await log(page)).find(({ dir, m }) => dir === "out" && m.id === windowReply.id)?.m;
  assert.equal(windowCommand?.centre, 101.5);
  assert.equal(windowCommand?.width, 29);
  // Modality 103 at centre 101.5, width 29 is 0.5 + 2/28 of 255.
  await waitBetweenSlicesByte(page, 146);
  assert.equal(await readout.textContent(), heldReadout);
  assert.deepEqual(await planeMessages(page), [], "a window change reuses the held fractional plane");

  const windowed = observe && await observe.state();
  const retried = await setBetweenSlicesPosition(page, position, 1.5);
  assert.deepEqual(retried.acquired, { spatialIndex: 1.5, origin: [11, 13, 15], slicePositionMm: 15 });
  // Stored 102.5 at this midpoint gives modality 105 and (0.5 + 4/28) * 255.
  await waitBetweenSlicesByte(page, 164);
  const retriedRaster = observe && await observe.state();
  await page.evaluate(() => {
    const original = window.volumeReply;
    window.volumeReply = function holdOldFacts(reply, worker) {
      if (reply.kind === "facts" && reply.ok && reply.viewport === 0 && reply.acquired?.spatialIndex === 0.5) {
        window.__deliverOldBetweenSlicesFacts = () => {
          window.volumeReply = original;
          original.call(this, reply, worker);
          return { viewport: reply.viewport, generation: reply.generation, residency: reply.residencyId,
            index: reply.acquired.spatialIndex };
        };
        return;
      }
      return original.call(this, reply, worker);
    };
  });
  await position.evaluate((input) => {
    input.valueAsNumber = 0.5;
    input.dispatchEvent(new window.Event("input", { bubbles: true }));
  });
  await page.waitForFunction(() => typeof window.__deliverOldBetweenSlicesFacts === "function");
  await clearLog(page);
  await pickSeries(page, 0, 1);
  if (await cell.locator(".mpr-select").inputValue() === "stack") await mode(page, 0, "acquired");
  const current = await waitBetweenSlicesFacts(page, 0, 0);
  assert.notEqual(current.generation, retried.generation);
  await waitBetweenSlicesByte(page, 223);
  const currentBitmap = await planeFingerprint(page, 0);
  const replacement = observe && await observe.state();
  const oldFacts = await page.evaluate(() => window.__deliverOldBetweenSlicesFacts());
  assert.equal(await toggle.isChecked(), false);
  assert.equal(await readout.isVisible(), false);
  assert.equal(await planeFingerprint(page, 0), currentBitmap);
  if (observe) {
    const after = await observe.state();
    await observe.finish({ before, refused, resized, windowed, retried: retriedRaster, replacement, after, oldFacts, injection,
      execution: { rendererSelection: "explicit-cpu", refusal: "test-injected-wire-index" },
      refusal: { kind: refusal.kind, id: refusal.id, ok: refusal.ok, name: refusal.name },
      window: { centre: windowCommand.centre, width: windowCommand.width },
      retryWire: { id: retried.id, kind: retried.kind, ok: retried.ok, viewport: retried.viewport,
        generation: retried.generation, residency: retried.residencyId, index: retried.acquired.spatialIndex },
      retryGeometry: retried.acquired });
  }
}

async function betweenSlicesNonuniform(page, cell, toggle) {
  await mode(page, 0, "stack");
  await pickSeries(page, 0, 3);
  await clearLog(page);
  await mode(page, 0, "acquired");
  await waitVolumeStatus(page, "construct", false, "non-uniform-spacing");
  assert.equal(await statusText(page), "The volume route refused: non-uniform-spacing.");
  assert.equal(await toggle.isEnabled(), false);
  assert.deepEqual(await planeMessages(page), []);
  assert.equal(await cell.locator("[data-between-slices-readout]").isVisible(), false);
}

// The two late publication seams also exercised by the 3D volume test.
// Arm inside the worker so the request still uses the real GPU provider.
function lateBetweenSlicesControl(cpu = false) {
  let armed = false;
  let doubleRefusal = null;
  let refuseWindowAt = null;
  let cpuResize = null;
  const channel = new globalThis.BroadcastChannel("ocelli-f261-fractional-publication");
  channel.onmessage = ({ data }) => {
    if (data === "refuse next publication") {
      armed = true;
    } else if (data?.kind === "refuse resize and rollback") {
      doubleRefusal = { extent: data.extent, target: null, remaining: 2 };
    } else if (data?.kind === "observe fractional CPU blits") {
      cpuResize = { extent: data.extent, failures: data.failures, target: null };
    } else if (data?.kind === "refuse addressed window") {
      refuseWindowAt = data.extent;
    } else {
      return;
    }
    channel.postMessage("armed");
  };
  const refuse = () => {
    if (!armed) return;
    armed = false;
    console.log("[gpucount] refused one fractional publication");
    throw new Error("synthetic fractional publication refusal");
  };
  if (cpu) {
    const put = globalThis.OffscreenCanvasRenderingContext2D.prototype.putImageData;
    globalThis.OffscreenCanvasRenderingContext2D.prototype.putImageData = function (...args) {
      const { width, height } = this.canvas;
      if (cpuResize && (cpuResize.target === this || (!cpuResize.target
          && width === cpuResize.extent[0] && height === cpuResize.extent[1]))) {
        cpuResize.target = this;
        console.log(`[gpucount] fractional CPU blit ${width} x ${height}`);
        if (cpuResize.failures > 0) {
          cpuResize.failures -= 1;
          throw new Error("synthetic fractional CPU publication refusal");
        }
      }
      return put.apply(this, args);
    };
    return;
  }
  if (globalThis.navigator.gpu) {
    const acquire = globalThis.GPUCanvasContext.prototype.getCurrentTexture;
    globalThis.GPUCanvasContext.prototype.getCurrentTexture = function () {
      refuse();
      return acquire.call(this);
    };
  } else {
    const copy = globalThis.OffscreenCanvasRenderingContext2D.prototype.drawImage;
    globalThis.OffscreenCanvasRenderingContext2D.prototype.drawImage = function (...args) {
      refuse();
      if (refuseWindowAt
          && this.canvas.width === refuseWindowAt[0] && this.canvas.height === refuseWindowAt[1]) {
        refuseWindowAt = null;
        console.log("[gpucount] refused addressed fractional window copy");
        throw new Error("synthetic addressed window publication refusal");
      }
      if (doubleRefusal) {
        const { width, height } = this.canvas;
        const { target, extent } = doubleRefusal;
        if (target === this || (!target && width === extent[0] && height === extent[1])) {
          doubleRefusal.target = this;
          doubleRefusal.remaining -= 1;
          console.log(`[gpucount] refused fractional resize copy ${width} x ${height}`);
          if (doubleRefusal.remaining === 0) doubleRefusal = null;
          throw new Error("synthetic fractional resize copy refusal");
        }
      }
      return copy.apply(this, args);
    };
  }
}

async function armFractionalPublicationRefusal(page, request = "refuse next publication") {
  await page.evaluate((message) => new Promise((resolve, reject) => {
    const channel = new window.BroadcastChannel("ocelli-f261-fractional-publication");
    const timeout = setTimeout(() => {
      channel.close();
      reject(new Error("the volume worker did not arm fractional publication refusal"));
    }, 10_000);
    channel.onmessage = ({ data }) => {
      if (data !== "armed") return;
      clearTimeout(timeout);
      channel.close();
      resolve();
    };
    channel.postMessage(message);
  }), request);
}

async function betweenSlicesGpuRollback(page, cell, position, tier, gpu) {
  const canvas = cell.locator(".mpr-plane");
  const readout = cell.locator("[data-between-slices-readout]");
  const bitmapExtent = () => canvas.evaluate((plane) => [plane.width, plane.height]);
  const viewport = page.viewportSize();
  const heldExtent = await bitmapExtent();
  const heldBitmap = await planeFingerprint(page, 0);
  const heldReadout = await readout.textContent();
  assert.equal(await position.inputValue(), "0.5");
  await clearLog(page);
  await armFractionalPublicationRefusal(page);
  const injected = page.waitForEvent("console", {
    predicate: (message) => message.text() === "[gpucount] refused one fractional publication",
  });
  await position.evaluate((input) => {
    input.valueAsNumber = 1.5;
    input.dispatchEvent(new window.Event("input", { bubbles: true }));
  });
  const [refused] = await Promise.all([waitVolumeStatus(page, "plane", false), injected]);
  const request = (await log(page)).find(({ dir, m }) => dir === "out" && m.id === refused.id)?.m;
  assert.equal(request?.mode, 5);
  assert.equal(request?.index, 1.5);
  assert.equal(request?.generation, refused.generation);
  const expectedRefusal = tier === "A" ? "plane-not-presented" : "graph-refused";
  assert.equal(refused.name, expectedRefusal);
  assert.equal(await statusText(page), `The volume route refused: ${expectedRefusal}.`);
  await page.evaluate(() => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve))));
  assert.equal(await position.inputValue(), "0.5");
  assert.equal(await readout.textContent(), heldReadout);
  assert.deepEqual(await bitmapExtent(), heldExtent);
  assert.equal(await planeFingerprint(page, 0), heldBitmap);

  // Widen the window through the existing pointer tool. The held sample
  // 103 becomes byte 146, while the refused sample 105 would become 164.
  // The resize must likewise use the same held plane. No explicit plane
  // request is allowed to repair accidentally retained candidate textures.
  await clearLog(page);
  await viewerAction(page.locator("#tool-wl"), "click");
  const center = await canvasCenter(page, 0);
  await page.mouse.move(Math.floor(center.x), Math.floor(center.y));
  await page.mouse.down();
  await page.mouse.move(Math.floor(center.x) + 40, Math.floor(center.y));
  await page.mouse.up();
  const windowReply = await waitVolumeStatus(page, "window", true);
  const windowCommand = (await log(page)).find(({ dir, m }) => dir === "out" && m.id === windowReply.id)?.m;
  assert.equal(windowCommand?.centre, 101.5);
  assert.equal(windowCommand?.width, 29);
  await waitPlaneReport(page, { mode: 5, index: 0.5, horizontal: 0, vertical: 0 });
  await waitBetweenSlicesByte(page, 146);
  assert.equal(await readout.textContent(), heldReadout);
  assert.deepEqual(await planeMessages(page), []);

  // A separate one-shot fault after a legal physical resize reaches the
  // surface. The old extent and new windowed bitmap must both survive.
  const windowedBitmap = await planeFingerprint(page, 0);
  await clearLog(page);
  await armFractionalPublicationRefusal(page);
  const [resizeRefused] = await Promise.all([
    waitVolumeStatus(page, "resize", false),
    page.waitForEvent("console", { predicate: (message) => message.text() === "[gpucount] refused one fractional publication" }),
    page.setViewportSize({ width: viewport.width - 280, height: viewport.height - 180 }),
  ]);
  const resize = (await log(page)).find(({ dir, m }) => dir === "out" && m.id === resizeRefused.id)?.m;
  assert.ok(resize && resize.width > 0 && resize.height > 0 && resize.dpr > 0);
  assert.equal(resizeRefused.name, expectedRefusal);
  assert.equal(resizeRefused.generation, resize.generation);
  const target = [Math.round(resize.width * resize.dpr), Math.round(resize.height * resize.dpr)];
  assert.notDeepEqual(target, heldExtent);
  await page.evaluate(() => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve))));
  assert.deepEqual(await bitmapExtent(), heldExtent);
  assert.equal(await planeFingerprint(page, 0), windowedBitmap);
  assert.equal(await readout.textContent(), heldReadout);
  assert.deepEqual(await planeMessages(page), []);

  // Measure the same CSS box again through the ordinary layout path.
  // A refused request must leave that extent eligible for a fresh send.
  await clearLog(page);
  await page.evaluate(() => volumeLayout(viewports[0]));
  const resized = await waitVolumeStatus(page, "resize", true);
  const retriedResize = (await log(page)).find(({ dir, m }) => dir === "out" && m.id === resized.id)?.m;
  assert.deepEqual(retriedResize, { ...resize, id: resized.id });
  await waitPlaneReport(page, { mode: 5, index: 0.5, horizontal: 0, vertical: 0 });
  await waitBetweenSlicesByte(page, 146);
  assert.deepEqual(await bitmapExtent(), target);
  assert.equal(await readout.textContent(), heldReadout);
  assert.deepEqual(await planeMessages(page), []);
  assert.equal(gpu.filter((line) => line === "[gpucount] refused one fractional publication").length, 2);
  console.log(`F-261 tier ${tier}: one-shot late resize refusal restored the prior extent and pixels, and the exact retry presented`);

  const retried = await setBetweenSlicesPosition(page, position, 1.5);
  assert.deepEqual(retried.acquired, { spatialIndex: 1.5, origin: [11, 13, 15], slicePositionMm: 15 });
  await waitBetweenSlicesByte(page, 164);
  console.log(`F-261 tier ${tier}: late fractional publication refusal preserved physical pixels, window, resize and retry`);
}

async function changeFractionalCellExtent(page) {
  // Hold the target's actual layout callback until the worker knows the
  // exact new backing size. The peer keeps its grid track and owner.
  return page.evaluate(() => new Promise((resolve) => {
    const target = viewports[0];
    const original = window.volumeSendResize;
    window.volumeSendResize = (vp) => {
      if (vp !== target) return original(vp);
      window.volumeSendResize = original;
      resolve({ width: vp.mprSentWidth, height: vp.mprSentHeight, dpr: vp.mprSentDpr });
    };
    target.dom.cell.style.width = `${Math.floor(target.dom.cell.getBoundingClientRect().width / 2)}px`;
    volumeLayout(target);
  }));
}

async function refuseBetweenSlicesResize(page, canvas, heldExtent, gpu) {
  const css = await changeFractionalCellExtent(page);
  const target = [Math.round(css.width * css.dpr), Math.round(css.height * css.dpr)];
  assert.notDeepEqual(target, heldExtent);
  await clearLog(page);
  const copyStart = gpu.length;
  await armFractionalPublicationRefusal(page, { kind: "refuse resize and rollback", extent: target });
  await page.evaluate(() => volumeSendResize(viewports[0]));
  const refusal = await waitVolumeStatus(page, "resize", false);
  assert.deepEqual(gpu.slice(copyStart).filter((line) => line.startsWith("[gpucount] refused fractional resize copy")), [
    `[gpucount] refused fractional resize copy ${target.join(" x ")}`,
    `[gpucount] refused fractional resize copy ${heldExtent.join(" x ")}`,
  ]);
  assert.deepEqual(await canvas.evaluate((plane) => [plane.width, plane.height]), heldExtent);
  return { css, target, refusal };
}

async function betweenSlicesCpuResize(page, cell, toggle, position, gpu) {
  const viewport = page.viewportSize();
  const oldWidth = await cell.evaluate((element) => element.style.width);
  await page.setViewportSize({ width: 1500, height: 900 });
  await viewerAction(page.locator("#layout"), "click");
  await page.getByRole("menuitem", { name: "2 by 1" }).click();
  await pickSeries(page, 1, 1);
  await mode(page, 1, "acquired");
  await waitFacts(page, 1);
  await pickSeries(page, 0, 1);
  if (await cell.locator(".mpr-select").inputValue() !== "acquired") await mode(page, 0, "acquired");
  await waitFacts(page, 0);
  await clearLog(page);
  await toggle.check();
  const seed = await page.waitForFunction(() => {
    const request = window.__log.find(({ dir, m }) => dir === "out" && m.kind === "acquired-facts" && m.viewport === 0)?.m;
    return request && window.__log.find(({ dir, m }) => dir === "in" && m.kind === "acquiredFacts" &&
      m.ok && m.id === request.id && m.viewport === request.viewport && m.generation === request.generation)?.m.acquired;
  });
  const seeded = await seed.jsonValue();
  const initial = await waitBetweenSlicesFacts(page, 5, seeded.spatialIndex);
  assert.deepEqual(initial.acquired, seeded);
  await page.waitForFunction(() => {
    const input = document.querySelector('.cell[data-cell="0"] [data-between-slices-position]');
    return input && !input.disabled;
  });
  const fractional = await setBetweenSlicesPosition(page, position, 0.5);
  assert.deepEqual(fractional.acquired, { spatialIndex: 0.5, origin: [11, 13, 5], slicePositionMm: 5 });
  await waitBetweenSlicesByte(page, 191);
  const bitmap = () => planeFingerprint(page, 0);
  const canvas = cell.locator(".mpr-plane");
  const readout = cell.locator("[data-between-slices-readout]");
  const extent = () => canvas.evaluate((plane) => [plane.width, plane.height]);
  const held = await bitmap();
  const heldExtent = await extent();
  const heldReadout = await readout.textContent();
  const peer = await planeFingerprint(page, 1);
  const change = async () => {
    const css = await changeFractionalCellExtent(page);
    return [Math.round(css.width * css.dpr), Math.round(css.height * css.dpr)];
  };
  const record = (start) => gpu.slice(start).filter((line) => line.startsWith("[gpucount] fractional CPU blit"));
  const expected = (size) => `[gpucount] fractional CPU blit ${size.join(" x ")}`;
  const arm = (size, failures) => armFractionalPublicationRefusal(
    page, { kind: "observe fractional CPU blits", extent: size, failures },
  );

  const target = await change();
  assert.notDeepEqual(target, heldExtent);
  await clearLog(page);
  const one = gpu.length;
  await arm(target, 1);
  await page.evaluate(() => volumeSendResize(viewports[0]));
  await waitVolumeStatus(page, "resize", false, "raster-refused");
  assert.deepEqual(record(one), [expected(target), expected(heldExtent)]);
  assert.deepEqual(await extent(), heldExtent);
  assert.equal(await bitmap(), held);
  assert.equal(await planeFingerprint(page, 1), peer);
  assert.equal(await readout.textContent(), heldReadout);

  await clearLog(page);
  const retry = gpu.length;
  await arm(target, 0);
  await page.evaluate(() => volumeLayout(viewports[0]));
  await waitVolumeStatus(page, "resize", true);
  assert.deepEqual(record(retry), [expected(target)]);
  assert.deepEqual(await extent(), target);
  await waitBetweenSlicesByte(page, 191);
  const resized = await bitmap();

  const next = await change();
  assert.notDeepEqual(next, target);
  await clearLog(page);
  const twice = gpu.length;
  await arm(next, 2);
  await page.evaluate(() => volumeSendResize(viewports[0]));
  const unavailable = await waitVolumeStatus(page, "resize", false, "fractional-resize-unpresented");
  assert.deepEqual(record(twice), [expected(next), expected(target)]);
  assert.deepEqual(await extent(), target);
  assert.equal(await canvas.isVisible(), false);
  assert.equal(await readout.isVisible(), false);
  assert.equal(await planeFingerprint(page, 1), peer);

  await arm(target, 0);
  const restored = gpu.length;
  await page.evaluate(() => window.volumeSendWindow(viewports[0]));
  const window = await waitVolumeStatus(page, "window", true);
  assert.deepEqual(window.acquired, { spatialIndex: 0.5, origin: [11, 13, 5], slicePositionMm: 5 });
  await readout.waitFor({ state: "visible" });
  assert.equal(await readout.textContent(), heldReadout);
  const drawn = await page.waitForFunction(readPlaneFingerprint, [0, resized], { timeout: 1500 });
  try { assert.equal(await drawn.jsonValue(), resized); } finally { await drawn.dispose(); }
  assert.deepEqual(await extent(), target);
  assert.deepEqual(record(restored), [expected(target)]);
  assert.equal(window.generation, fractional.generation);
  assert.equal(window.residencyId, fractional.residencyId);
  const commands = await log(page);
  assert.deepEqual(commands.filter(({ dir, m }) => dir === "out" && m.viewport === 0 &&
    m.kind !== "probe" && m.kind !== "status").map(({ m: { kind, id, generation } }) =>
    ({ kind, id, generation })), [
    { kind: "resize", id: unavailable.id, generation: unavailable.generation },
    { kind: "window", id: window.id, generation: window.generation },
  ]);
  assert.equal(await planeFingerprint(page, 1), peer);
  await viewerAction(page.locator("#layout"), "click");
  await cell.evaluate((element, width) => { element.style.width = width; }, oldWidth);
  await page.getByRole("menuitem", { name: "1 by 1" }).click();
  await page.locator('.cell[data-cell="1"]').waitFor({ state: "hidden" });
  if (viewport) await page.setViewportSize(viewport);
  console.log("F-261 tier C: a failed resize preserved the old bitmap, accepted resize used one blit, and Window restored authority after rollback refused");
}

// The fixture assigns SOP suffixes 1, 2 and 3 at z20, z0 and z10.
// Derived SourceImageSequence follows the volume's increasing spatial order.
const FRACTIONAL_SPATIAL_INSTANCES = [2, 3, 1];

function expectFractionalCapture(page, output, seriesNumber, instances) {
  return expectVolumeCapture(page, output, instances, {
    study: STUDY, series: `2.25.2619.${seriesNumber}`, nonconstant: false,
  });
}

async function refuseFractionalCapture(page) {
  const button = page.getByRole("button", { name: "Capture rendered image" });
  if (!(await button.isVisible())) await viewerAction(page.locator("#documents summary"), "click");
  let downloads = 0;
  const countDownload = () => { downloads += 1; };
  page.on("download", countDownload);
  await page.evaluate(() => {
    const original = URL.createObjectURL;
    let count = 0;
    URL.createObjectURL = function (blob) {
      if (blob.type === "application/dicom") count += 1;
      return original.call(URL, blob);
    };
    window.__f258ReadCaptureUrls = () => {
      URL.createObjectURL = original;
      return count;
    };
  });
  try {
    await clearLog(page);
    await button.click();
    await page.getByText("Select a settled image to capture.", { exact: true }).waitFor();
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    assert.deepEqual((await log(page)).filter(({ dir, m }) => dir === "out" && m.kind === "capture"), []);
    assert.equal(downloads, 0);
  } finally {
    page.off("download", countDownload);
    assert.equal(await page.evaluate(() => window.__f258ReadCaptureUrls()), 0);
  }
}

async function betweenSlicesLostResize(page, cell, position, gpu, captureOutput) {
  await viewerAction(page.locator("#layout"), "click");
  await page.getByRole("menuitem", { name: "2 by 1" }).click();
  await pickSeries(page, 1, 1);
  await mode(page, 1, "acquired");
  await waitFacts(page, 1);
  await setBetweenSlicesPosition(page, position, 0.5);
  await waitBetweenSlicesByte(page, 146);
  const canvas = cell.locator(".mpr-plane");
  const readout = cell.locator("[data-between-slices-readout]");
  const bitmapExtent = () => canvas.evaluate((plane) => [plane.width, plane.height]);
  const heldExtent = await bitmapExtent();
  const heldReadout = await readout.textContent();
  const peer = await planeFingerprint(page, 1);

  const { css, target, refusal } = await refuseBetweenSlicesResize(page, canvas, heldExtent, gpu);
  assert.equal(await planeFingerprint(page, 1), peer);
  console.log("F-261 tier B: the actual target copies refused at the new and old extents");
  assert.equal(await readout.isVisible(), false, "a lost bitmap must not advertise the old spatial position");
  assert.equal(await canvas.isVisible(), false);
  assert.equal(refusal.name, "fractional-resize-unpresented");
  assert.equal(refusal.code, 99);
  assert.equal(await statusText(page), "The volume route refused: fractional-resize-unpresented.");

  await clearLog(page);
  await page.evaluate(() => volumeRequestProbe(viewports[0], 0, 0));
  const probe = await page.waitForFunction(() => window.__log.find(({ dir, m }) =>
    dir === "in" && m.kind === "probe" && m.viewport === 0)?.m);
  assert.deepEqual((await probe.jsonValue()).refusal, { name: "plane-not-presented", code: 75 });

  await clearLog(page);
  await page.evaluate(() => volumeLayout(viewports[0]));
  const retry = await waitVolumeStatus(page, "resize", true);
  const retried = (await log(page)).find(({ dir, m }) => dir === "out" && m.id === retry.id)?.m;
  assert.deepEqual(retried, { kind: "resize", id: retry.id, viewport: 0, generation: refusal.generation, ...css });
  await readout.waitFor({ state: "visible" });
  assert.equal(await readout.textContent(), heldReadout);
  assert.equal(await position.inputValue(), "0.5");
  assert.deepEqual(await bitmapExtent(), target);
  await waitBetweenSlicesByte(page, 146);
  assert.deepEqual(await planeMessages(page), []);
  assert.equal(await planeFingerprint(page, 1), peer);
  console.log("F-261 tier B: lost publication withheld its readout and probe and recovered the held position on exact resize retry");

  await cell.click({ position: { x: 5, y: 5 } });
  const secondLoss = await refuseBetweenSlicesResize(page, canvas, target, gpu);
  assert.equal(secondLoss.refusal.name, "fractional-resize-unpresented");
  assert.equal(await readout.isVisible(), false);
  if (captureOutput) await refuseFractionalCapture(page);
  await clearLog(page);
  const invert = page.locator("#invert");
  await viewerAction(invert, "click");
  const window = await waitVolumeStatus(page, "window", true);
  await waitPlaneReport(page, { mode: 5, index: 0.5, horizontal: 0, vertical: 0 });
  await waitBetweenSlicesByte(page, 109);
  assert.equal(await planeFingerprint(page, 1), peer);
  console.log("F-261 tier B: the real Window operation re-presented the held fractional pixels on the canvas");
  assert.equal(await readout.isVisible(), true, "a matching Window publication must restore the held readout");
  assert.deepEqual(window.acquired, { spatialIndex: 0.5, origin: [11, 13, 5], slicePositionMm: 5 });
  assert.equal(await canvas.isVisible(), true);
  assert.equal(await position.inputValue(), "0.5");
  assert.equal(await readout.textContent(), heldReadout);
  assert.deepEqual(await planeMessages(page), []);

  if (captureOutput) {
    await expectFractionalCapture(page, captureOutput, 2, FRACTIONAL_SPATIAL_INSTANCES);
    assert.equal(await planeFingerprint(page, 1), peer);
    console.log("F-258 Tier B fractional capture refused with no worker request, object URL or download during bitmap loss. Window recovered the same plane and its captured canvas matched all three source instances.");
  }

  const heldWindowed = await planeFingerprint(page, 0);
  const peerExtent = await page.evaluate(() => [viewports[1].mprCanvas.width, viewports[1].mprCanvas.height]);
  assert.notDeepEqual(target, peerExtent, "the addressed-copy control must select only one canvas");
  const copyStart = gpu.length;
  await clearLog(page);
  await armFractionalPublicationRefusal(page, { kind: "refuse addressed window", extent: target });
  await viewerAction(invert, "click");
  await waitVolumeStatus(page, "window", false, "graph-refused");
  assert.equal(gpu.slice(copyStart).filter((line) =>
    line === "[gpucount] refused addressed fractional window copy").length, 1);
  assert.equal(await planeFingerprint(page, 0), heldWindowed);
  assert.equal(await planeFingerprint(page, 1), peer);

  await clearLog(page);
  await page.evaluate(() => window.volumeSendWindow(viewports[1]));
  await page.waitForFunction(() => {
    const request = window.__log.find(({ dir, m }) => dir === "out" && m.kind === "window" && m.viewport === 1);
    return request && window.__log.some(({ dir, m }) => dir === "in" && m.id === request.m.id && m.ok === true);
  });
  assert.equal(await planeFingerprint(page, 0), heldWindowed,
    "a peer draw must not publish an earlier refused Window");
  assert.equal(await planeFingerprint(page, 1), peer);
  assert.equal(await readout.textContent(), heldReadout);

  await clearLog(page);
  await page.evaluate(() => window.volumeSendWindow(viewports[0]));
  await waitVolumeStatus(page, "window", true);
  await waitBetweenSlicesByte(page, 146);
  assert.equal(await planeFingerprint(page, 1), peer);
  assert.equal(await readout.textContent(), heldReadout);
  assert.deepEqual(await planeMessages(page), []);
  console.log("F-261 tier B: refused Window retained its exact pixels across a peer draw and valid retry");
}

async function betweenSlicesRemoteLostResize(page, cell, gpu, originalProbe) {
  const canvas = cell.locator(".mpr-plane");
  const readout = cell.locator("[data-between-slices-readout]");
  const counter = page.locator("#counter");
  const scrubber = page.locator("#scrub");
  const selector = () => scrubber.evaluate((input) => ({ value: input.value, max: input.max, disabled: input.disabled }));
  const lastCounter = await counter.textContent();
  assert.match(lastCounter, / \/ 4 plane$/);
  const heldSelector = await selector();
  assert.equal(heldSelector.disabled, true);
  const heldReadout = await readout.textContent();
  const heldExtent = await canvas.evaluate((plane) => [plane.width, plane.height]);
  const { css, target, refusal } = await refuseBetweenSlicesResize(page, canvas, heldExtent, gpu);
  assert.equal(refusal.name, "fractional-resize-unpresented");
  assert.equal(await canvas.isVisible(), false);
  assert.equal(await readout.isVisible(), false);
  console.log("F-261 remote Tier B: both physical copies refused and the fractional canvas is unavailable");
  assert.equal(await counter.textContent(), "MPR plane unavailable.",
    "the remote counter must stop claiming an old plane after the actual copies refuse");
  assert.deepEqual(await selector(), heldSelector);

  await clearLog(page);
  await page.evaluate(() => volumeLayout(viewports[0]));
  const retry = await waitVolumeStatus(page, "resize", true);
  const retried = (await log(page)).find(({ dir, m }) => dir === "out" && m.id === retry.id)?.m;
  assert.deepEqual(retried, { kind: "resize", id: retry.id, viewport: 0, generation: refusal.generation, ...css });
  await readout.waitFor({ state: "visible" });
  assert.equal(await readout.textContent(), heldReadout);
  assert.equal(await counter.textContent(), lastCounter);
  assert.deepEqual(await selector(), heldSelector);
  assert.deepEqual(await canvas.evaluate((plane) => [plane.width, plane.height]), target);
  assert.deepEqual(await planeMessages(page), []);
  const probe = await probeAt(page, 0, 0.02, 0.5);
  assert.equal(probe.value, originalProbe.value);
  assert.equal(probe.patientZ, originalProbe.patientZ);
  console.log("F-261 remote Tier B: the counter withheld the old plane and restored the same remote probe after retry");
}

// Keep F-255's recoverable-notification pattern. The old physical device
// is destroyed and the worker must configure the canvas on a new device.
function betweenSlicesDeviceLossControl() {
  if (!globalThis.GPUAdapter || !globalThis.GPUCanvasContext) return;
  const request = globalThis.GPUAdapter.prototype.requestDevice;
  const configure = globalThis.GPUCanvasContext.prototype.configure;
  const acquire = globalThis.GPUCanvasContext.prototype.getCurrentTexture;
  const devices = new WeakMap();
  const surfaces = new WeakMap();
  let opens = 0;
  let active = null;
  const channel = new globalThis.BroadcastChannel("ocelli-f261-fractional-loss");
  channel.onmessage = ({ data }) => {
    if (data !== "retire device" || !active) return;
    const { device, inject } = active;
    active = null;
    inject({ reason: "unknown", message: "Synthetic recoverable loss for the fractional plane control" });
    device.destroy();
    channel.postMessage("delivered");
  };
  globalThis.GPUAdapter.prototype.requestDevice = async function (descriptor) {
    const device = await request.call(this, descriptor);
    if (descriptor?.label !== "ocelli device") return device;
    const original = device.lost;
    let inject;
    const notice = new Promise((resolve) => { inject = resolve; });
    Object.defineProperty(device, "lost", { value: Promise.race([notice, original]) });
    active = { device, inject };
    devices.set(device, ++opens);
    console.log(`[gpucount] fractional physical device ${opens}`);
    return device;
  };
  globalThis.GPUCanvasContext.prototype.configure = function (configuration) {
    const result = configure.call(this, configuration);
    surfaces.set(this, devices.get(configuration.device));
    return result;
  };
  globalThis.GPUCanvasContext.prototype.getCurrentTexture = function () {
    const texture = acquire.call(this);
    const device = surfaces.get(this);
    if (device > 1) console.log(`[gpucount] fractional acquired surface on device ${device}`);
    return texture;
  };
}

async function retireVolumeDevice(page) {
  await page.evaluate(() => new Promise((resolve, reject) => {
    const channel = new window.BroadcastChannel("ocelli-f261-fractional-loss");
    const timeout = setTimeout(() => {
      channel.close();
      reject(new Error("the volume worker did not deliver recoverable device loss"));
    }, 10_000);
    channel.onmessage = ({ data }) => {
      if (data !== "delivered") return;
      clearTimeout(timeout);
      channel.close();
      resolve();
    };
    channel.postMessage("retire device");
  }));
}

async function betweenSlicesGpuRecovery(url, chromium) {
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f261-device-"));
  const browser = await chromium.launch({ args: GPU_ARGS });
  try {
    writeBetweenSlicesFolder(folder, false);
    const page = await openPage(browser, url, { folder });
    const gpu = [];
    page.on("console", (message) => {
      if (message.text().startsWith("[gpucount] ")) gpu.push(message.text());
    });
    await page.route("**/volume-worker.js", async (route) => {
      const response = await route.fetch();
      const control = `(${betweenSlicesDeviceLossControl.toString()})();\n`;
      await route.fulfill({ response, body: GPU_COUNT_WRAP + control + await response.text() });
    });
    const cell = page.locator('.cell[data-cell="0"]');
    const position = cell.locator("[data-between-slices-position]");
    const readout = cell.locator("[data-between-slices-readout]");
    await pickSeries(page, 0, 2);
    await mode(page, 0, "acquired");
    await waitBetweenSlicesFacts(page, 0, 0);
    await cell.locator("[data-between-slices]").check();
    await waitBetweenSlicesFacts(page, 5, 2);
    const held = await setBetweenSlicesPosition(page, position, 0.5);
    assert.deepEqual(held.acquired, { spatialIndex: 0.5, origin: [11, 13, 5], slicePositionMm: 5 });
    await waitPlaneReport(page, { mode: 5, index: 0.5, horizontal: 0, vertical: 0 });
    await waitBetweenSlicesByte(page, 191);
    const heldBitmap = await planeFingerprint(page, 0);
    const heldReadout = await readout.textContent();
    assert.deepEqual(gpu.filter((line) => line.includes("fractional physical device")),
      ["[gpucount] fractional physical device 1"]);

    await clearLog(page);
    await retireVolumeDevice(page);
    const acquiredReplacement = page.waitForEvent("console", {
      predicate: (message) => message.text() === "[gpucount] fractional acquired surface on device 2",
    });
    await position.evaluate((input) => {
      input.valueAsNumber = 1.5;
      input.dispatchEvent(new window.Event("input", { bubbles: true }));
    });
    const [refused] = await Promise.all([waitVolumeStatus(page, "plane", false), acquiredReplacement]);
    const entries = await log(page);
    const request = entries.find(({ dir, m }) => dir === "out" && m.id === refused.id)?.m;
    assert.equal(request?.mode, 5);
    assert.equal(request?.index, 1.5);
    assert.equal(refused.name, "device-lost");
    assert.equal(refused.generation, held.generation);
    assert.equal(refused.residencyId, held.residencyId);
    assert.equal(entries.some(({ dir, m }) => dir === "in" && m.kind === "facts" && m.id === refused.id), false);
    await waitPlaneReport(page, { mode: 5, index: 0.5, horizontal: 0, vertical: 0 });
    const reports = (await presentedEvents(page)).filter((event) => event.viewport === 0 && event.mode === 5);
    assert.ok(reports.some((event) => event.index === 0.5 && event.residency === held.residencyId));
    assert.ok(reports.every((event) => event.index === 0.5));
    assert.deepEqual(await planeMessages(page), [{ mode: 5, index: 1.5 }],
      "the replacement redraws the held fractional plane without a page reslice");
    await waitBetweenSlicesByte(page, 191);
    assert.equal(await planeFingerprint(page, 0), heldBitmap);
    assert.equal(await position.inputValue(), "0.5");
    assert.equal(await readout.textContent(), heldReadout);
    assert.deepEqual(gpu.filter((line) => line.includes("fractional physical device")),
      ["[gpucount] fractional physical device 1", "[gpucount] fractional physical device 2"]);

    const retried = await setBetweenSlicesPosition(page, position, 1.5);
    assert.equal(retried.generation, held.generation);
    assert.equal(retried.residencyId, held.residencyId);
    assert.deepEqual(retried.acquired, { spatialIndex: 1.5, origin: [11, 13, 15], slicePositionMm: 15 });
    // Stored 102.5 becomes modality 105, the upper bound of the held LINEAR window.
    await waitBetweenSlicesByte(page, 255);
    console.log("F-261 Tier A: recoverable loss refused the pending request and republished the held fractional plane on the second physical device");
  } finally {
    await browser.close();
    rmSync(folder, { recursive: true, force: true });
  }
}

const hostedCpu = process.env.OCELLI_F262_HOSTED_MPR_CPU;
const ordinaryMprArgs = hostedCpu === "1" ? TIER_C_ARGS : GPU_ARGS;
const defaultMprArgs = hostedCpu === "1" ? TIER_C_ARGS : [];

const BETWEEN_WEBGL_ARGS = [
  "--use-gl=angle", process.platform === "darwin" ? "--use-angle=metal" : "--use-angle=vulkan",
  "--ignore-gpu-blocklist",
];

const OBSERVE_WEBGL_RENDERER = `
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

const BETWEEN_WEBGL_WRAP = 'Object.defineProperty(self.navigator, "gpu", { value: undefined });\n' + OBSERVE_WEBGL_RENDERER;

async function betweenSlicesSpatialOrder(url, chromium, tier = "C", captureOutput = null, receiptRun = null) {
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f261-fractional-"));
  const args = { A: GPU_ARGS, B: BETWEEN_WEBGL_ARGS, C: TIER_C_ARGS }[tier];
  const browser = await chromium.launch({ args });
  try {
    const verifyC = tier === "C";
    writeBetweenSlicesFolder(folder, verifyC);
    const page = await openPage(browser, url, { folder, seriesCount: verifyC ? 3 : 2 });
    const gpu = [];
    page.on("console", (message) => {
      if (message.text().startsWith("[gpucount] ")) gpu.push(message.text());
    });
    const channelName = receiptRun && "f262-local-between-" + receiptRun.runId;
    const receipts = receiptRun && await fractionalMprObserver(receiptRun, url, "local");
    await page.route("**/volume-worker.js", async (route) => {
      const response = await route.fetch();
      const prefix = tier === "B" ? BETWEEN_WEBGL_WRAP : "";
      const publicationControl = `(${lateBetweenSlicesControl.toString()})(${verifyC});\n`;
      const source = await response.text();
      receipts?.verifyWorker(source);
      await route.fulfill({ response, body: prefix + GPU_COUNT_WRAP + publicationControl + source +
        (receipts ? mprReceiptProbeScript(channelName) : "") });
    });
    const cell = page.locator('.cell[data-cell="0"]');
    const toggle = cell.locator("[data-between-slices]");
    const position = cell.locator("[data-between-slices-position]");
    const canvas = cell.locator(".mpr-plane");
    for (const [series, expectedProbe] of [[1, 101.5], [2, 103]]) {
      await clearLog(page);
      await pickSeries(page, 0, series);
      if (verifyC && series === 1) {
        await choosePicker(page, cell.locator(".interp-select"), "1");
        await page.waitForFunction(() => viewports[0].interpolation === 1 && !viewports[0].interpTrial);
      }
      await mode(page, 0, "acquired");
      await waitBetweenSlicesFacts(page, 0, 0);
      const initialRgba = await waitBetweenSlicesByte(page, 223);
      let fractionalStart;
      if (series === 1) {
        const bound = (await log(page)).find(({ dir, m }) => dir === "in" && m.kind === "status" && m.ok && m.viewport === 0 && m.gpu === (tier === "C" ? 0 : 1));
        assert.ok(bound, `the actual volume worker binds its tier ${tier} canvas`);
        const observedWebGpu = gpu.some((line) => line.includes("device ok"));
        const observedGl = gpu.some((line) => line.includes("WebGL2") && !/swiftshader|llvmpipe|software/i.test(line));
        assert.ok(gpu.length > 0, "the worker adapter observations must be present");
        assert.equal(observedWebGpu, tier === "A", JSON.stringify(gpu));
        assert.equal(observedGl, tier === "B", JSON.stringify(gpu));
        if (tier === "C") assert.ok(gpu.every((line) => !line.endsWith(" resolved")), JSON.stringify(gpu));
        assert.equal(await toggle.isEnabled(), true);
        if (captureOutput) await expectFractionalCapture(page, captureOutput, 1, [1]);
        if (receipts) {
          await receipts.reach(page, cell);
          fractionalStart = await mprReceiptSample(page, channelName, "start", "local");
        }
      }
      await clearLog(page);
      await toggle.check();
      const seed = await waitBetweenSlicesFacts(page, 5, 2);
      assert.deepEqual(seed.acquired, { spatialIndex: 2, origin: [11, 13, 20], slicePositionMm: 20 });
      const query = (await log(page)).find(({ dir, m }) => dir === "in" && m.kind === "acquiredFacts")?.m;
      assert.deepEqual(query?.acquired, seed.acquired, "the whole display index is seeded through the worker's spatial query");
      await position.waitFor({ state: "visible" });
      assert.equal(await position.getAttribute("min"), "0");
      assert.equal(await position.getAttribute("max"), "2");
      assert.equal(await position.getAttribute("step"), "0.5");

      const middle = await setBetweenSlicesPosition(page, position, 0.5);
      assert.deepEqual(middle.acquired, { spatialIndex: 0.5, origin: [11, 13, 5], slicePositionMm: 5 });
      // PS3.3 C.11.2.1.2.1. Identity gives 101.5 at c=101,w=5.
      // The second series gives 2*101.5-100=103 at c=101.5,w=9.
      // Each is 0.75 of the display range, 191.25 before byte rounding.
      const middleRgba = await waitBetweenSlicesByte(page, 191);
      const fractionalPaint = receipts && series === 1
        ? await mprReceiptSample(page, channelName, "fractional", "local") : null;
      if (captureOutput && series === 1) {
        await expectFractionalCapture(page, captureOutput, 1, FRACTIONAL_SPATIAL_INSTANCES);
        console.log("F-258 acquired and fractional captures matched the canvas and distinguished single-instance from same-study provenance.");
      }
      if (series === 1) await viewerAction(page.locator("#toggle-cross"), "click");
      await clearLog(page);
      const box = await canvas.boundingBox();
      assert.ok(box);
      await page.mouse.move(box.x + box.width * (series === 1 ? 0.4 : 0.45), box.y + box.height * 0.6);
      const probe = await page.waitForFunction(() => window.__log.find(({ dir, m }) =>
        dir === "in" && m.kind === "probe" && m.ok && m.viewport === 0)?.m);
      const measured = await probe.jsonValue();
      assert.equal(measured.value, expectedProbe);
      assert.equal(measured.patientZ, 5);

      if (series === 1) {
        if (verifyC) await betweenSlicesToolAdmission(page, cell, position);
        await setBetweenSlicesPosition(page, position, 0);
        await clearLog(page);
        await canvas.evaluate((plane) => {
          const rect = plane.getBoundingClientRect();
          for (let step = 0; step < 4; step += 1) {
            plane.dispatchEvent(new window.WheelEvent("wheel", {
              bubbles: true, cancelable: true, deltaY: 40,
              clientX: rect.left + rect.width / 2, clientY: rect.top + rect.height / 2,
            }));
          }
        });
        const endpoint = await waitBetweenSlicesFacts(page, 5, 2);
        assert.deepEqual(endpoint.acquired, seed.acquired);
        await waitBetweenSlicesByte(page, 223);
        assert.deepEqual(await planeMessages(page), [{ mode: 5, index: 2 }],
          "four wheel events in the same task post one final half-step command");
        assert.equal(await position.inputValue(), "2");
        await toggle.uncheck();
        await waitBetweenSlicesFacts(page, 0, 0);
        const restoredRgba = await waitBetweenSlicesByte(page, 223);
        if (receipts) {
          const restored = await mprReceiptSample(page, channelName, "restored", "local");
          receipts.settle({ start: fractionalStart, fractional: fractionalPaint, restored,
            localRgba: [initialRgba, middleRgba, restoredRgba],
            fractionalProbe: { value: measured.value, patientZ: measured.patientZ }, devices: [...gpu] });
        }
        await mode(page, 0, "stack");
        if (verifyC) {
          assert.equal(await cell.locator(".interp-select").inputValue(), "1");
          await choosePicker(page, cell.locator(".interp-select"), "0");
        }
      }
    }
    if (verifyC) {
      const lifecycle = receiptRun && await betweenLifecycleObserver(page, cell, channelName, url, receiptRun);
      await betweenSlicesLifecycle(page, cell, toggle, position, lifecycle);
      await betweenSlicesCpuResize(page, cell, toggle, position, gpu);
      await betweenSlicesNonuniform(page, cell, toggle);
      console.log("F-261 tier C: tool refusal, rejected draw recovery, resize, window, source generation and nonuniform IPP asserted");
    } else {
      await betweenSlicesGpuRollback(page, cell, position, tier, gpu);
      if (tier === "B") await betweenSlicesLostResize(page, cell, position, gpu, captureOutput);
    }
    console.log(`F-261 tier ${tier}: display and spatial order, half-step batch, physical byte 191 and both modality probes asserted`);
    await receipts?.finish();
  } finally {
    await browser.close();
    rmSync(folder, { recursive: true, force: true });
  }
}

/**
 * The AC18 preset row, the D9 layout row and the S1 window commit row on
 * one fresh page, where the preset is the first MPR action and the staged
 * set posts once.
 */
async function observePresetAndLayout(url, chromium, folder, receiptRun = null) {
  const browser = await chromium.launch({ headless: true, args: defaultMprArgs });
  try {
    const page = await openPage(browser, url, { folder });
    const presetReceipt = receiptRun && await mprPresetObserver(receiptRun, url, "local");
    const channelName = receiptRun && "f262-local-mpr-preset-" + receiptRun.runId;
    const devices = [];
    if (presetReceipt) {
      page.on("console", message => {
        if (/^\[gpucount\] (?:device ok|WebGL2 )/.test(message.text())) devices.push(message.text());
      });
      await page.route("**/volume-worker.js", async route => {
        const response = await route.fetch();
        const script = await response.text();
        presetReceipt.verifyWorker(script);
        await route.fulfill({ response, body: GPU_COUNT_WRAP + OBSERVE_WEBGL_RENDERER + script +
          mprReceiptProbeScript(channelName) });
      });
    }
    let fetches = await page.evaluate(() => window.__volumeFetches);
    assert.equal(fetches, 0, "the volume module loaded before any MPR mode, AC9");

    await pickSeries(page, 0, 1);
    await clearLog(page);
    const entry = presetReceipt && await reachMprPreset(page, presetReceipt, "local");
    await viewerAction(page.locator("#mpr-preset"), "click");
    await page.waitForFunction(() => [0, 1, 2].every((c) => viewports[c].mprFacts && viewports[c].mprResidency > 0),
      null, { timeout: 30000 });
    await page.waitForTimeout(800);
    fetches = await page.evaluate(() => window.__volumeFetches);
    assert.ok(fetches > 0, "the first MPR mode fetched the volume module, AC9");
    const presetLog = await log(page);
    const presetBytes = presetLog.filter((entry) => entry.dir === "out" && entry.m.kind === "bytes").length;
    const presetConstructs = presetLog.filter((entry) => entry.dir === "out" && entry.m.kind === "construct").length;
    assert.equal(presetBytes, SLICES, `the preset posted the ${SLICES} staged slices once, S1`);
    assert.equal(presetConstructs, 3, "the preset sent one construct per cell");
    const presetLayout = await page.evaluate(() => document.getElementById("wrap").style.getPropertyValue("--columns"));
    assert.equal(presetLayout, "3", "the preset set the 3 by 1 layout, AC18");
    const presetResidencies = await page.evaluate(() => [0, 1, 2].map((c) => viewports[c].mprResidency));
    assert.ok(presetResidencies.every((id) => id > 0 && id === presetResidencies[0]),
      "the three cells hold one residency");
    assert.deepEqual(await edges(page, 1), SAGITTAL_LETTERS, "preset cell 1's sagittal edges read A, P, H, F, D3");
    assert.deepEqual(await edges(page, 2), CORONAL_LETTERS, "preset cell 2's coronal edges read R, L, H, F, D3");

    if (presetReceipt) {
      presetReceipt.settle(await observeMprPresetPaint(page, channelName, "local", entry, devices));
    }

    // D9. The plane box follows the cell: a layout change to 1 by 1 and a
    // window resize each send the resize message and the plane fills the
    // cell at the facts aspect, AC24.
    await page.evaluate(() => setLayout(2, 1));
    await page.waitForTimeout(800);
    const in2x1 = await planeBox(page, 0);
    assert.ok(Math.abs(in2x1.canvas[0] / in2x1.canvas[1] - ASPECT) < ASPECT_TOLERANCE,
      `the axial plane holds the facts aspect in 2 by 1, got ${in2x1.canvas}`);
    await clearLog(page);
    await page.evaluate(() => setLayout(1, 1));
    await page.waitForTimeout(1200);
    const in1x1 = await planeBox(page, 0);
    assert.ok(in1x1.canvas[0] > in2x1.canvas[0] || in1x1.canvas[1] > in2x1.canvas[1],
      `the plane box followed the cell from ${in2x1.canvas} to ${in1x1.canvas}, D9`);
    let resizes = (await log(page)).filter((entry) => entry.dir === "out" && entry.m.kind === "resize");
    assert.ok(resizes.length >= 1, "the layout change sent the resize message, D9");
    assert.ok(Math.abs(in1x1.canvas[0] / in1x1.canvas[1] - ASPECT) < ASPECT_TOLERANCE,
      `the plane keeps the facts aspect after the layout change, got ${in1x1.canvas}`);
    await clearLog(page);
    await page.setViewportSize({ width: 1000, height: 800 });
    await page.waitForTimeout(1200);
    const afterResize = await planeBox(page, 0);
    assert.ok(afterResize.canvas[1] <= afterResize.cell[1] && afterResize.canvas[0] <= afterResize.cell[0],
      `the plane box fits the cell ${afterResize.cell} after the window resize at ${afterResize.canvas}, D9`);
    resizes = (await log(page)).filter((entry) => entry.dir === "out" && entry.m.kind === "resize");
    assert.ok(resizes.length >= 1, "the window resize sent the resize message, D9");

    // S1, the window commit half. A preset commit on the MPR cell is not
    // held to the next scheduled frame: its presented event arrives with
    // no further interaction.
    await clearLog(page);
    const presetToken = await page.evaluate(() => windowInfo(currentImage(viewports[0])).presets[0]?.token ?? null);
    assert.ok(presetToken, "the fixture series offers a window preset");
    const commitFrame = await page.evaluate(() => window.__frames);
    const committed = await page.evaluate((token) => chooseWindow(viewports[0], { preset: token }), presetToken);
    assert.equal(committed, true, "the preset committed on the MPR cell");
    let commitPresented = false;
    for (let waited = 0; waited < 24 && !commitPresented; waited += 1) {
      await page.waitForTimeout(120);
      commitPresented = await page.evaluate((frame) => window.__log
        .some((entry) => entry.dir === "in" && entry.m.kind === "events"
          && entry.f >= frame && entry.m.events.some((event) => event.kind === "presented")), commitFrame);
    }
    assert.ok(commitPresented, "the window commit's presented event arrived through the frame drain, not held, S1");

    await page.close();
    await presetReceipt?.finish();
  } finally {
    await browser.close();
  }
}

/**
 * The defect rows D1 to D7 on one page over both fixture series. Every
 * assertion names the defect row it proves.
 */
async function observeRows(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: defaultMprArgs });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);

    // D1 and D3, the coronal entry. The extents are the construct reply's
    // plain array, the plane opens at the coronal axis centre
    // floor(32 / 2) = 16, and the edges are the plane's own letters.
    await mode(page, 0, "coronal");
    await waitFacts(page, 0);
    const entered = await state(page, 0);
    assert.deepEqual(entered.extents, [48, 32, 20], "the construct reply's extents are the plain array [48, 32, 20], D1");
    assert.equal(entered.index, 16, "the coronal plane opens at floor(32 / 2) = 16, its own axis centre, D1");
    assert.equal(entered.facts.width, 48, "the coronal plane is 48 columns wide");
    assert.equal(entered.facts.height, 20, "the coronal plane is 20 slices tall");

    // D3. The coronal letters read left R, right L, top H, bottom F, the
    // corner window line is the plane's own and the scale bar hides.
    assert.deepEqual(await edges(page, 0), CORONAL_LETTERS, "the coronal cell's edges read R, L, H, F from the facts reply, D3");
    let corner = await corners(page, 0);
    assert.equal(corner.bl, "", "the bottom left corner names no acquired frame, D3");
    assert.equal(corner.br, "WW 400  WL 40", "the corner window line is the plane's applied window 40 and 400, D3 and D4");
    assert.equal(corner.scaleHidden, true, "the acquired frame's scale bar hides on the plane, D3");

    // D1, the wheel moves the plane. One wheel step moves index 16 to 17.
    let centre = await canvasCenter(page, 0);
    await page.mouse.move(centre.x, centre.y);
    await page.mouse.wheel(0, 120);
    await page.waitForTimeout(800);
    let stepped = await state(page, 0);
    assert.equal(stepped.index, 17, "one wheel step moves the coronal index 16 to 17, D1");
    let planes = await planeMessages(page);
    assert.ok(planes.some((m) => m.mode === 3 && m.index === 17), "the wheel sent plane mode 3 index 17, D1");
    assert.deepEqual(await edges(page, 0), CORONAL_LETTERS, "the edges repaint from the facts reply after the wheel, D3");

    // D1, the index runs over the plane's own axis and wraps against its
    // extent 32, never the slice count 20.
    await page.evaluate(() => showIndex(viewports[0], 30));
    await page.waitForTimeout(500);
    stepped = await state(page, 0);
    assert.equal(stepped.index, 30, "showIndex 30 sends the coronal axis index 30, D1");
    await page.evaluate(() => showIndex(viewports[0], 50));
    await page.waitForTimeout(500);
    stepped = await state(page, 0);
    assert.equal(stepped.index, 18, "showIndex 50 wraps against the coronal axis extent 32 to 18, D1");

    // D2. Coronal to Sagittal sends one plane message of the new mode and
    // the cell draws the sagittal plane under the Sagittal label.
    await clearLog(page);
    await mode(page, 0, "sagittal");
    await waitFacts(page, 0);
    planes = await planeMessages(page);
    assert.equal(planes.length, 1, "the mode change sent exactly one plane message, D2");
    assert.equal(planes[0].mode, 2, "the mode change's plane message is mode 2, sagittal, D2");
    assert.equal(planes[0].index, 24, "the sagittal plane opens at floor(48 / 2) = 24, its own axis centre, D2");
    const sagittal = await state(page, 0);
    assert.equal(sagittal.facts.width, 32, "the sagittal plane is 32 rows wide, not the coronal 48, D2");
    assert.equal(sagittal.facts.height, 20, "the sagittal plane is 20 slices tall, D2");
    assert.equal(await page.locator(sel(0)).inputValue(), "sagittal", "the cell's label says Sagittal, D2");
    assert.deepEqual(await edges(page, 0), SAGITTAL_LETTERS, "the sagittal cell's edges read A, P, H, F from the facts reply, D3");

    // S1, the drain rows. The presented event reaches the page through the
    // frame's one drain, and the frames carry at most one drain each.
    const presented = await presentedEvents(page);
    assert.ok(presented.some((event) => event.viewport === 0 && event.residency === sagittal.residency),
      "a presented event for the cell reached the page through the frame's drain, S1");
    const drainsByFrame = await page.evaluate(() => {
      const byFrame = new Map();
      for (const entry of window.__log) {
        if (entry.dir === "out" && entry.m.kind === "status") {
          byFrame.set(entry.f, (byFrame.get(entry.f) || 0) + 1);
        }
      }
      return Math.max(0, ...byFrame.values());
    });
    assert.ok(drainsByFrame <= 1, `a frame carried ${drainsByFrame} drains, the one drain per animation frame, S1`);

    // D5. Probe chosen in stack mode, then coronal, one click on the plane
    // adds no mark and the refusal names the tool at the pointer.
    await mode(page, 0, "stack");
    await page.waitForTimeout(600);
    await page.evaluate(() => setTool("probe"));
    await mode(page, 0, "coronal");
    await waitFacts(page, 0);
    const marksBefore = await noteCount(page);
    centre = await canvasCenter(page, 0);
    await page.mouse.click(centre.x, centre.y);
    await page.waitForTimeout(400);
    assert.equal(await noteCount(page), marksBefore, "a Probe click on the plane added no mark, D5");
    assert.match(await statusText(page), /The probe tool is not available in an MPR mode/,
      "the Probe refusal names the tool at the pointer, D5");

    // The setTool refusal, review pass 2 S3's M9: a tool that cannot run
    // refuses by name and keeps the plane.
    await page.evaluate(() => setTool("length"));
    assert.match(await statusText(page), /The length tool is not available in an MPR mode/,
      "the length tool refuses by name on an MPR cell, M9");
    await page.mouse.click(centre.x, centre.y);
    await page.waitForTimeout(400);
    assert.equal(await noteCount(page), marksBefore, "the refused tool added no mark either, M9");
    await page.evaluate(() => setTool("scroll"));

    // D6. On the reversed series the acquired plane opens on the volume
    // slice that holds the cell's current stack image. Stack position 3
    // holds k=3, whose probe at column 0 reads 60 at patient z 80.
    await pickSeries(page, 0, 2);
    await mode(page, 0, "stack");
    await page.waitForTimeout(600);
    await page.evaluate(() => showIndex(viewports[0], 3));
    await page.waitForTimeout(600);
    await mode(page, 0, "acquired");
    await waitFacts(page, 0);
    planes = await planeMessages(page);
    assert.equal(planes[planes.length - 1].mode, 0, "the acquired entry sent plane mode 0, D6");
    assert.equal(planes[planes.length - 1].index, 3, "the acquired entry sent the staged stack position 3, D6");
    let probed = await probeAt(page, 0, 0.02, 0.5);
    assert.ok(Math.abs(probed.value - 60) < 1e-4,
      `the acquired plane shows the stack image's slice, probe ${probed.value} at k=3's 60, D6`);
    assert.ok(Math.abs(probed.patientZ - 80) < 1e-6,
      `the probe's patient z ${probed.patientZ} is k=3's 80, not another slice, D6`);
    await page.evaluate(() => showIndex(viewports[0], 4));
    await page.waitForTimeout(700);
    probed = await probeAt(page, 0, 0.02, 0.5);
    assert.ok(Math.abs(probed.value - 80) < 1e-4, `one scroll steps k to 4, probe ${probed.value}, D6`);
    assert.ok(Math.abs(probed.patientZ - 75) < 1e-6,
      `the patient z follows the stack's direction, ${probed.patientZ} at k=4's 75, D6`);

    // D7. A series replace in the acquired cell keeps the new series'
    // remembered position and opens on its current image. The reader last
    // left series 2 at 9 and series 1 at 4.
    await page.evaluate(() => showIndex(viewports[0], 9));
    await page.waitForTimeout(600);
    await pickSeries(page, 0, 1);
    await page.evaluate(() => showIndex(viewports[0], 4));
    await page.waitForTimeout(600);
    const rememberedA = await page.evaluate(() => positions.get(viewports[0].seriesKey));
    assert.equal(rememberedA, 4, "series 1 was remembered at 4, D7");
    probed = await probeAt(page, 0, 0.02, 0.5);
    assert.ok(Math.abs(probed.value - 80) < 1e-4, `series 1's image 4 shows probe ${probed.value}, D7`);
    assert.ok(Math.abs(probed.patientZ - 20) < 1e-6,
      `the probe's patient z ${probed.patientZ} is series 1 k=4's 20, D7`);
    await pickSeries(page, 0, 2);
    await page.waitForFunction(() => viewports[0].mprResidency > 0 && viewports[0].mprFacts, null, { timeout: 30000 });
    await page.waitForTimeout(800);
    planes = await planeMessages(page);
    assert.equal(planes[planes.length - 1].mode, 0, "the replace kept the acquired mode, D7");
    assert.equal(planes[planes.length - 1].index, 9, "the replace opened the acquired plane on series 2's image 9, D7");
    probed = await probeAt(page, 0, 0.02, 0.5);
    assert.ok(Math.abs(probed.value - 180) < 1e-4,
      `the replaced acquired plane shows series 2's image 9, probe ${probed.value}, D7`);
    assert.ok(Math.abs(probed.patientZ - 50) < 1e-6,
      `the probe's patient z ${probed.patientZ} is series 2 k=9's 50, D7`);
    const rememberedB = await page.evaluate(() => positions.get(viewports[0].seriesKey));
    assert.equal(rememberedB, 9, "the replace kept series 2's remembered position 9, not the old series' index, D7");

    // D4. The corner window text is the drawn window. The stack override
    // 300 and 100 is the reader's own, the plane's entry window is sorted
    // slice 0's file window, centre 59 on series 2, PS3.3 C.11.2.
    await mode(page, 0, "stack");
    await page.waitForTimeout(600);
    await page.evaluate(() => chooseWindow(viewports[0], { override: { center: 300, width: 100, fn: "LINEAR", from: "manual" } }));
    await page.waitForTimeout(400);
    corner = await corners(page, 0);
    assert.ok(String(corner.br).includes("WL 300"), "the stack cell shows the reader's own window, D4");
    await mode(page, 0, "coronal");
    await waitFacts(page, 0);
    const entry = await state(page, 0);
    assert.equal(entry.win.center, 59, "the facts reply's applied window centre is sorted slice 0's 59, D4");
    assert.equal(entry.win.width, 400, "the facts reply's applied window width is 400, D4");
    corner = await corners(page, 0);
    assert.equal(corner.br, "WW 400  WL 59",
      `the corner shows the drawn window, not the stack's override, got ${corner.br}, D4`);
    // The drag origin half of D4, review pass 2 S3's M4b: a W/L drag on
    // the plane starts from the window the worker applied, the facts
    // reply's 59 and 400, never the stack's override.
    await page.evaluate(() => setTool("wl"));
    centre = await canvasCenter(page, 0);
    await page.mouse.move(centre.x, centre.y);
    await page.mouse.down();
    await page.mouse.move(centre.x + 1, centre.y, { steps: 1 });
    await page.waitForTimeout(150);
    const origin = await page.evaluate(() => drag && [drag.originCenter, drag.originWidth]);
    await page.mouse.up();
    await page.waitForTimeout(600);
    assert.deepEqual(origin, [59, 400], `the W/L drag starts from the drawn window, got ${origin}, D4`);
    await page.evaluate(() => setTool("scroll"));
    // The preset half: the commit shows the reader's own numbers at once,
    // and the next facts reply confirms the applied window, D9's ruling.
    const tokens = await page.evaluate(() => windowInfo(currentImage(viewports[0])).presets
      .map((row) => [row.token, row.center, row.width]));
    assert.ok(tokens.length > 0, "the preset list is offered, D4");
    await page.evaluate((token) => chooseWindow(viewports[0], { preset: token }), tokens[0][0]);
    await page.waitForTimeout(400);
    corner = await corners(page, 0);
    assert.ok(String(corner.br).startsWith(`WW ${tokens[0][2]}  WL ${tokens[0][1]}`),
      `the corner shows the preset commit's own numbers at once, got ${corner.br}, D4`);
    await page.evaluate(() => showIndex(viewports[0], viewports[0].viewIndex + 1));
    await page.waitForTimeout(900);
    const afterPreset = await state(page, 0);
    corner = await corners(page, 0);
    assert.ok(String(corner.br).startsWith(`WW ${afterPreset.win.width}  WL ${afterPreset.win.center}`),
      `the corner repaints from the applied window the facts reply confirmed, got ${corner.br}, D4`);

    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * The tier row, the pass 3 ruling: with WebGPU enabled on this host the
 * bind answers a GPU tier, the facts arrive, and the plane's pixels match
 * the hand-computed values, fitted to the cell, so a bind that refuses is
 * a red row and not an untested tier. The worker realm's GPU calls are
 * counted by the route prefix, so the row also asserts one detection per
 * worker, the lead ruling: three adapter requests, wgpu's own WebGPU
 * availability request, the detection's enumeration and the session's
 * fresh-adapter open, two device opens, the detection's probe and the
 * session's, and no failure. The tier C branch keys on the counted
 * adapter results themselves, D1's lead ruling after review pass 5, never
 * on the bind reply the row is testing. A host whose worker resolves no
 * adapter ends on tier C and says so.
 */
async function observeTier(url, chromium, folder, receiptRun = null, requireGpuReslice = false) {
  // This row measures WebGPU detection and its CPU fallback. The slab suite
  // exercises WebGL2 on its own, with WebGPU unavailable.
  const browser = await chromium.launch({ headless: true, args: [...ordinaryMprArgs, "--disable-webgl"] });
  try {
    const page = await openPage(browser, url, { folder });
    const receipt = receiptRun && await localMprObserver(receiptRun, url);
    const channelName = receiptRun && "f262-local-coronal-" + receiptRun.runId;
    const gpuLines = [];
    page.on("console", (message) => {
      const text = message.text();
      if (text.startsWith("[gpucount]")) gpuLines.push(text.slice("[gpucount] ".length));
    });
    await page.route("**/volume-worker.js", async (route) => {
      const response = await route.fetch();
      const body = await response.text();
      receipt?.verifyWorker(body);
      await route.fulfill({ response, body: GPU_COUNT_WRAP + body + (receipt ? mprReceiptProbeScript(channelName) : "") });
    });
    await pickSeries(page, 0, 1);
    const start = receipt && await page.evaluate(() => {
      const vp = viewports[0];
      return { local: Boolean(vp.paintedImage && !vp.remoteDisplayed && !vp.mprRemote),
        seriesUid: currentImage(vp)?.info.seriesUid, mode: vp.mprMode };
    });
    await receipt?.reach(page);
    await mode(page, 0, "coronal");
    let bound = null;
    let refused = null;
    for (let waited = 0; waited < 90 && bound === null && refused === null; waited += 1) {
      await page.waitForTimeout(500);
      const entries = await log(page);
      bound = entries.find((entry) => entry.dir === "in" && entry.m.kind === "status" && "gpu" in entry.m) ?? null;
      refused = entries.find((entry) => entry.dir === "in" && entry.m.kind === "status"
        && entry.m.ok === false && entry.m.viewport === 0) ?? null;
    }
    // D1, the lead ruling after slice D review pass 5: the tier C branch
    // keys on the worker realm's own requestAdapter results, the
    // [gpucount] lines the route prefix collects, never on the bind reply
    // the branch is testing. A resolved adapter in the worker demands a
    // GPU tier, and only requests that all answered null may take the tier
    // C branch. With --enable-unsafe-webgpu the page's navigator.gpu
    // object is present even when requestAdapter() answers null, a
    // blocklisted GPU among them, and that host ends on tier C here rather
    // than going red as an untested GPU host.
    // N1, the lead ruling after slice D review pass 6: the branch also
    // demands the prefix's own marker line, `installed` or `absent`. A
    // realm with no [gpucount] line at all, a route prefix that stopped
    // applying or a worker script that changed underneath it, is red here,
    // not silently read as an adapter that answered null.
    await page.waitForTimeout(500);
    const marker = gpuLines.find((line) => line === "installed" || line === "absent");
    assert.ok(marker !== undefined,
      `the worker realm's GPU counter printed its marker line, installed or absent, N1: `
      + `a worker with no [gpucount] line at all is uninstrumented and is red here, `
      + `got ${JSON.stringify(gpuLines)}`);
    const adapterLines = gpuLines.filter((line) => line.startsWith("adapter "));
    const resolvedAdapters = adapterLines.filter((line) => line.endsWith(" resolved"));
    const everyAdapterNull = adapterLines.length > 0 && resolvedAdapters.length === 0;
    if (marker === "absent" || everyAdapterNull) {
      assert.ok(!requireGpuReslice, "the equipped reslice test requires a WebGPU adapter");
      await waitFacts(page, 0, 45000);
      assert.equal((await state(page, 0)).facts.resliceProvider, "cpu");
      assert.ok(bound !== null && bound.m.ok === true && bound.m.gpu === 0,
        `a host whose worker resolved no WebGPU adapter ends on tier C, the tier row`
        + `${bound === null ? ", the bind never answered" : `, got ${JSON.stringify(bound.m).slice(0, 220)}`}`);
      console.log("tier row: the worker resolved no WebGPU adapter, the cell ended on tier C "
        + "and drew through the CPU raster");
      if (receipt) {
        receipt.settle({ start, devices: gpuLines.map(line => "[gpucount] " + line), cpuBind: bound.m.gpu === 0,
          absence: "the addressed Coronal pixel path did not acquire WebGPU" });
        await receipt.finish();
      }
      await page.close();
      return;
    }
    assert.ok(bound !== null,
      `the bind answers a GPU tier with WebGPU enabled, a refusal is a red row and not `
      + `an untested tier, the tier row${refused ? `, got refusal ${JSON.stringify(refused.m).slice(0, 220)}` : ""}`);
    assert.equal(bound.m.gpu, 1, "the bind answers a GPU tier, tiers A or B, the tier row");
    await waitFacts(page, 0, 45000);
    const shown = await state(page, 0);
    assert.equal(shown.facts.resliceProvider, "gpu", "the named plane was computed on WebGPU");
    assert.equal(shown.facts.width, 48, "the coronal plane is 48 columns wide, the tier row");
    assert.equal(shown.facts.height, 20, "the coronal plane is 20 slices tall, the tier row");
    assert.equal(shown.facts.columnMm, 1,
      "the plane's columns step 1 mm, the fixture's PixelSpacing, PS3.3 C.7.6.2.1-1");
    assert.equal(shown.facts.rowMm, 5,
      "the plane's rows step 5 mm, the fixture's slice step, PS3.3 C.7.6.2.1-1");
    const dpr = await page.evaluate(() => window.devicePixelRatio);
    assert.equal(dpr, 1, "the tier row's hand computation runs at the page's dpr 1");
    const accepted = receipt && await localCoronalPublication(page);
    const drawn = await planePixels(page, 0);
    // The fit, hand-computed from the facts the worker answered: the
    // coronal plane is 48 columns at 1 mm and 20 rows at 5 mm, so its
    // physical box is 48 by 100 mm, and the fit scale into the W by H
    // device cell is min(W / 48, H / 100). The plane centres on the cell,
    // image x 0 and 48 land on the canvas's left and right edges, and
    // image y 0 and 20 on the letterbox edges, which on this cell are
    // nearly the canvas's own edges because the plane's 48 to 100 aspect
    // is nearly the cell's. Grid column c of plane row r centres at
    // device x W / 2 + scale * (c + 0.5 - 24) and device y
    // H / 2 + scale * 5 * (r + 0.5 - 10).
    const scale = Math.min(drawn.width / 48, drawn.height / 100);
    const at = (c, row) => [
      Math.round(drawn.width / 2 + scale * (c + 0.5 - 24)),
      Math.round(drawn.height / 2 + scale * 5 * (row + 0.5 - 10)),
    ];
    // Plane row r holds spatial slice k = 19 - r, feet F at the bottom,
    // whose modality values are 10 * column + 20 * k, PS3.3 C.7.6.2.1-1.
    // Under the plane's entry window 40 / 400 LINEAR the display byte is
    // ((value - (40 - 0.5)) / (400 - 1) + 0.5) * 255 clamped and
    // byte-rounded, PS3.3 C.11.2.1.2: the bottom row k=0 reads 102 at
    // column 0 (value 0), 205 at column 16 (160, 204.51 rounded) and
    // saturates at 255 from column 32 (320) to the right edge (470). The
    // middle row k=9 reads 217 at column 0 (180) and the top row k=19
    // saturates at column 0 (380), head H at the top. A plane that drew
    // at its grid size in the corner, or stretched by another rule, lands
    // these fitted positions on other texels or on the background.
    const bytes = await planeBytesAt(page, 0, [
      at(0, 19), at(16, 19), at(32, 19), at(47, 19), at(0, 10), at(0, 0),
    ]);
    assert.equal(bytes[0], 102,
      "grid column 0 of the bottom plane row reads 102 under 40/400 LINEAR, PS3.3 C.11.2.1.2");
    assert.equal(bytes[1], 205,
      "grid column 16 of the bottom plane row reads 205, modality 160, PS3.3 C.11.2.1.2");
    assert.equal(bytes[2], 255,
      "grid column 32 of the bottom plane row saturates at 255, modality 320, PS3.3 C.11.2.1.2");
    assert.equal(bytes[3], 255,
      "the bottom plane row still saturates at its last grid column, modality 470, so the "
      + "plane spans the full canvas width, fitted to the cell, D4");
    assert.equal(bytes[4], 217,
      "the middle plane row k=9 reads 217 at column 0, modality 180, PS3.3 C.11.2.1.2");
    assert.equal(bytes[5], 255,
      "the top plane row is k=19 with column 0 at 380, head H at the top, PS3.3 C.7.6.2.1-1");
    const events = await presentedEvents(page);
    assert.ok(events.length > 0, "the presented event rode the ring's drain, the tier row");
    // One detection per worker, the lead ruling after slice D review pass
    // 3: the tier probe opens exactly once, so a second detection is red
    // here. The adapter requests are three, measured: wgpu's own WebGPU
    // availability request inside the instance's detection setup, the
    // detection's enumeration, and the session's fresh-adapter open. A
    // failed open, the browser's consumed-adapter refusal, is red too.
    const adapters = gpuLines.filter((line) => line.startsWith("adapter ")).length;
    const devices = gpuLines.filter((line) => line.startsWith("device ok")).length;
    const probes = gpuLines.filter((line) => line.startsWith("device ok ocelli tier probe")).length;
    const failed = gpuLines.filter((line) => line.startsWith("device FAILED"));
    assert.equal(probes, 1,
      `one detection per worker: the tier probe opened once, got ${gpuLines.join(" | ")}`);
    assert.equal(devices, 2,
      "the detection's probe device and the session device are the only device opens");
    assert.equal(adapters, 3,
      "three adapter requests: wgpu's availability probe, the detection's enumeration "
      + `and the session's fresh-adapter open, got ${gpuLines.join(" | ")}`);
    assert.equal(failed.length, 0,
      `no requestDevice failed, the consumed-adapter refusal is fixed, got ${failed.join(" | ")}`);
    assert.equal(resolvedAdapters.length, adapters,
      `every adapter request in the worker resolved, the tier C branch may not take a `
      + `GPU host, got ${gpuLines.join(" | ")}`);
    if (receipt) {
      assert.deepEqual(accepted.extent, [drawn.width, drawn.height]);
      const provider = await readMprProvider(page, channelName, { viewport: accepted.viewport,
        generation: accepted.generation, series: accepted.series, residency: accepted.residency });
      assert.deepEqual(await localCoronalPublication(page), accepted, "local Coronal ownership changed after readback");
      receipt.settle({ start, publication: accepted, bytes, provider, devices: gpuLines.map(line => "[gpucount] " + line) });
      await receipt.finish();
    }
    console.log(`tier row: the bind answered a GPU tier, gpu ${bound.m.gpu}, the facts arrived, `
      + `the plane's pixels matched the hand values fitted to the cell, and the worker ran `
      + `one detection with ${adapters} adapter requests and ${devices} device opens`);
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * The S3 row, the lead ruling after slice D review pass 4: show_plane's
 * first-draw set_view is watched by nothing, because the facts-aspect
 * resize's refit re-fits every plane change that moves the canvas box, and
 * the box-keeping oblique angle steps keep the grid and the millimetre
 * steps too, so their own camera is unchanged. The row holds the page's
 * resize sender across one plane change, coronal to the 0-degree oblique,
 * so the first-draw camera stands: the plane redraws at the held canvas
 * extent under the camera show_plane installs and no refit follows.
 *
 * The held draw is hand-computed from the reslice's own geometry and the
 * fixture, PS3.3 C.7.6.2.1-1 for the plane elements and C.11.2.1.2 for the
 * window bytes. The 0-degree oblique over the coronal base keeps the
 * coronal view right and up, so its display row is patient +x and its
 * display column is -z; the grid is symmetric about the volume centre
 * (23.5, 15.5, 47.5) with 49 columns and 97 rows at 1 mm, so pixel (c, r)
 * sits at patient (c - 0.5, 15.5, 95.5 - r), the plane equation PS3.3
 * C.7.6.2.1.1 names. The trilinear read at i = c - 0.5 and
 * k = (95.5 - r) / 5 gives the modality value 10c + 377 - 4r. Row 0 reads
 * k 19.1, whose stencil touches slice 20 outside the 20-slice volume, and
 * row 96 reads k -0.1 below it, and columns 0 and 48 read outside the
 * 48-column grid, so the absent census is 49 + 49 + 95 + 95 = 288, the
 * facts reply's own number. At DPR 1, fit the fixture's 48 by 100 mm
 * coronal plane into the measured cell to get the held bitmap extent.
 * Fit the 49 by 97 mm oblique plane into that held extent and center it
 * vertically. The
 * rows above the rect and below its bottom edge are the clear byte 0, and
 * image rows 1 to 33 read 387 - 4r or more, past the 239 saturation of the
 * cell's 40 / 400 LINEAR window, so that band is display byte 255 beside
 * the absent columns' 0. A stale camera, the mutation this row exists for,
 * maps the oblique grid through the coronal camera's 5 mm rows and cannot
 * keep all three bands at once. The row then releases the sender, dirties
 * the resize flag and schedules, and asserts the refit through the bitmap
 * extent and the resize count the release moved, S2's lead ruling after
 * review pass 5, beside the facts box, pass 3 D4's watched path.
 */
async function observePlaneCamera(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: ordinaryMprArgs });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "coronal");
    await waitFacts(page, 0, 45000);
    assert.equal(await page.evaluate(() => window.devicePixelRatio), 1,
      "the first-draw row's hand computation runs at the page's dpr 1");
    assert.deepEqual((await state(page, 0)).win, { center: 40, width: 400, fn: "LINEAR" },
      "the cell's window is the fixture's 40 / 400 LINEAR, PS3.3 C.11.2");
    const held = await page.evaluate((c) => {
      const canvas = viewports[c].mprCanvas;
      return { w: canvas.width, h: canvas.height };
    }, 0);
    const { cell: [cellWidth, cellHeight] } = await planeBox(page, 0);
    // The fixture spans 48 one-mm columns and 20 five-mm rows.
    const coronalFit = Math.min(cellWidth / 48, cellHeight / 100);
    const coronalExtent = [Math.floor(48 * coronalFit), Math.floor(100 * coronalFit)];
    assert.deepEqual([held.w, held.h], coronalExtent,
      "the coronal plane settled at the physical fixture extent fitted to its cell");

    // The hold: the resize sender is the page's one resize path, so a
    // no-op holds the refit while the first draw stands. The row restores
    // it before it returns.
    await page.evaluate(() => {
      window.__realVolumeSendResize = volumeSendResize;
      window.volumeSendResize = () => {};
    });
    await mode(page, 0, "oblique");
    await waitFacts(page, 0, 45000);
    const facts = (await state(page, 0)).facts;
    assert.deepEqual(
      [facts.width, facts.height, facts.columnMm, facts.rowMm], [49, 97, 1, 1],
      "the 0-degree oblique over the coronal base is 49 by 97 at 1 mm, the odd "
      + "sample counts 48 and 96 over the 47 and 95 mm projected extents at "
      + "the smallest spacing");
    assert.equal(facts.absent, 288,
      "the absent census is 49 + 49 + 95 + 95 = 288, rows 0 and 96 and "
      + "columns 0 and 48 outside the grid");
    const scale = Math.min(held.w / facts.width, held.h / facts.height);
    const top = (held.h - facts.height * scale) / 2;
    const bottom = top + facts.height * scale;
    const bands = await page.evaluate(([cell, topEdge, bottomEdge, step, height]) => {
      const canvas = viewports[cell].mprCanvas;
      const copy = document.createElement("canvas");
      copy.width = canvas.width;
      copy.height = canvas.height;
      const ctx = copy.getContext("2d");
      ctx.drawImage(canvas, 0, 0);
      const data = ctx.getImageData(0, 0, copy.width, copy.height).data;
      const rowBytes = (y) => {
        const set = new Set();
        for (let x = 0; x < copy.width; x += 1) set.add(data[(y * copy.width + x) * 4]);
        return set;
      };
      const allZero = (from, to) => {
        for (let y = from; y <= to; y += 1) {
          for (const b of rowBytes(y)) if (b !== 0) return false;
        }
        return true;
      };
      const has = (from, to, byte) => {
        for (let y = from; y <= to; y += 1) {
          if (rowBytes(y).has(byte)) return true;
        }
        return false;
      };
      const headFrom = Math.ceil(topEdge + step);
      const headTo = Math.floor(topEdge + 2 * step);
      return {
        topClear: allZero(2, Math.floor(topEdge) - 2),
        bottomClear: allZero(Math.ceil(bottomEdge) + 2, height - 3),
        head255: has(headFrom, headTo, 255),
        head0: has(headFrom, headTo, 0),
      };
    }, [0, top, bottom, scale, held.h]);
    assert.ok(bands.topClear,
      "the rows above the held plane rect are the clear byte 0, the first-draw "
      + "camera letterboxed the 49 by 97 mm plane into the held coronal bitmap");
    assert.ok(bands.bottomClear,
      "the rows below the held plane rect are the clear byte 0, the rect's "
      + "computed bottom edge");
    assert.ok(bands.head255 && bands.head0,
      "the first image rows' band is display byte 255 at the saturated "
      + "387 - 4r values beside the absent columns' 0, PS3.3 C.11.2.1.2");

    // S2, the lead ruling after slice D review pass 5: the release only
    // restores the sender. The held switch's facts reply already laid the
    // canvas CSS box and recorded the sent extent, so restoring alone
    // sends nothing and the last assertion would pass on the CSS box
    // alone, hold.mjs measured that. The row dirties the resize flag and
    // schedules after the restore, so the refit the page's one resize
    // path owes actually runs, then reads the resize count and the bitmap
    // extent, which a restore without a release cannot move.
    const resizesBefore = (await log(page))
      .filter((entry) => entry.dir === "out" && entry.m.kind === "resize").length;
    await page.evaluate(() => { window.volumeSendResize = window.__realVolumeSendResize; });
    await page.evaluate((c) => {
      viewports[c].mprResizeDirty = true;
      volumeSchedule();
    }, 0);
    const cellBox = await page.evaluate((c) => {
      const box = viewports[c].dom.cell.getBoundingClientRect();
      return { w: box.width, h: box.height };
    }, 0);
    const fit = Math.min(cellBox.w / facts.width, cellBox.h / facts.height);
    const want = [Math.max(1, Math.floor(facts.width * fit)), Math.max(1, Math.floor(facts.height * fit))];
    let refit = null;
    for (let waited = 0; waited < 60 && refit === null; waited += 1) {
      await page.waitForTimeout(500);
      refit = await page.evaluate(([w, h]) => {
        const canvas = viewports[0].mprCanvas;
        return canvas.width === w && canvas.height === h ? [canvas.width, canvas.height] : null;
      }, want);
    }
    assert.ok(refit !== null,
      "the released resize refit redraws the plane at the facts box's own bitmap "
      + `extent, the D9 fit the resize path owns, wanted ${want[0]} by ${want[1]}`);
    const resizesAfter = (await log(page))
      .filter((entry) => entry.dir === "out" && entry.m.kind === "resize").length;
    assert.ok(resizesAfter > resizesBefore,
      `the release sent a resize message the held sender could not, ${resizesBefore} `
      + `before the release and ${resizesAfter} after, S2`);
    assert.deepEqual((await planeBox(page, 0)).canvas, want,
      "the released resize refit lands at the facts box, the D9 fit the resize "
      + `path owns, ${want[0]} by ${want[1]}`);
    console.log("S3: the first-draw camera stood over the held coronal to oblique "
      + "switch, the three hand bands matched, and the released refit landed at the facts box");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * The drawn plane's report, D2's pass 7 ruling and pass 9's own: the
 * worker's draw tick names the plane the graph holds, the identity the
 * graph's `held_plane` accessor answers for the texture it uploaded, so the
 * row waits for a presented event naming exactly the fields the committed
 * plane message carried. The angles travel as f32, N1's pass 8 ruling, so
 * the comparison rounds the message's f64 angle with Math.fround before it
 * compares.
 */
const waitPlaneReport = (page, want) => page.waitForFunction((expected) => window.__log
  .some((entry) => entry.dir === "in" && entry.m.kind === "events"
    && (entry.m.events || []).some((event) => event.kind === "presented"
      && event.viewport === 0
      && event.mode === expected.mode
      && event.index === expected.index
      && event.horizontal === Math.fround(expected.horizontal)
      && event.vertical === Math.fround(expected.vertical))),
want, { timeout: 30000 });

/**
 * The oblique angle row, D1's lead ruling after slice D review pass 6 and
 * pass 8's own: scope item 2 puts an oblique angle input among the per-cell
 * controls, and the data-flow row "MPR cell, oblique requested" takes its
 * two angles from it. The row enters the oblique mode over the coronal
 * base, asserts the two .mpr-angle labels and their inputs are visible with
 * a nonzero box, then clicks the horizontal field and types the angle with
 * real key events, the way a reader edits it, and commits once by Tab and
 * once by Enter, one field each. Playwright's fill sends no key events, so
 * the pass 5 row could not see the page's shortcuts eat every digit typed
 * into a type="number" field. The pass 8 D1 ruling: each key proves it
 * reached the field by what it does to the field's own value, and that no
 * shortcut ran by the shortcut's own observable, because an MPR cell gives
 * the page's shortcuts nothing else to move, the stage is hidden to zoom
 * and the oblique still index has no axis. Backspace and Delete edit the
 * field's value and the N2 refusal line never appears, a leading "-" lands
 * in the field and no window message goes out, ArrowUp steps the field's
 * value and no plane message goes out before its commit, and the digits
 * leave the window message count at zero. The row draws one rectangle mark
 * on the stack image and leaves it selected first, because the selection
 * is what makes the N2 refusal the delete keys' own observable. D2's pass
 * 7 ruling and pass 9's own: the worker's draw tick names the plane the
 * graph holds, and the row asserts that the report names the committed
 * angle, so a skipped `show_ortho` with the tick kept leaves the graph's
 * previous upload's identity standing, and the committed angle's report
 * never comes. The fingerprint check
 * stays beside it. S2's lead ruling after slice D review pass 11: after
 * the committed angle has reported, the row resizes the page and commits a
 * window preset, and after each reads the plane report against the
 * committed plane, never the last presented event, so a planeless resize
 * or window redraw on the GPU tier goes red.
 */
async function observeObliqueAngles(url, chromium, folder, expectedProvider = null) {
  const browser = await chromium.launch({ headless: true, args: ordinaryMprArgs });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    // D1's pass 7 ruling, kept for pass 8's own: one rectangle mark on the
    // stack image, left selected, before the row enters the MPR modes. The
    // selection is what makes the N2 refusal the delete keys' own shortcut
    // observable: a delete key that reached the page's shortcut on an MPR
    // cell would answer the named refusal, so the row asserts it never
    // appears.
    await page.waitForFunction(() => Boolean(viewports[0] && viewports[0].scale),
      null, { timeout: 30000 });
    await viewerAction(page.locator("#tool-rect"), "click");
    const stackBox = await page.locator('.cell[data-cell="0"]').boundingBox();
    await page.mouse.move(stackBox.x + stackBox.width / 3, stackBox.y + stackBox.height / 3);
    await page.mouse.down();
    await page.mouse.move(stackBox.x + (2 * stackBox.width) / 3, stackBox.y + (2 * stackBox.height) / 3,
      { steps: 6 });
    await page.mouse.up();
    const marksBefore = await noteCount(page);
    assert.equal(marksBefore, 1, "the stack image holds the one rectangle mark, D1");
    const selectedBefore = await page.evaluate(() => selected);
    assert.ok(selectedBefore !== null, "the drawn mark is selected, D1");
    await mode(page, 0, "coronal");
    await waitFacts(page, 0, 45000);
    await mode(page, 0, "oblique");
    await waitFacts(page, 0, 45000);
    const zeroDegree = (await state(page, 0)).facts;
    assert.deepEqual(
      [zeroDegree.width, zeroDegree.height, zeroDegree.columnMm, zeroDegree.rowMm],
      [49, 97, 1, 1],
      "the oblique row's 0-degree baseline is the S3 row's 49 by 97 at 1 mm grid");
    const shown = await page.evaluate(() => {
      const visible = (node) => {
        const rect = node.getBoundingClientRect();
        return Boolean(node.checkVisibility()) && rect.width > 0 && rect.height > 0;
      };
      const cell = document.querySelector('.cell[data-cell="0"]');
      return {
        labels: Array.from(cell.querySelectorAll(".mpr-angle")).map(visible),
        inputs: Array.from(cell.querySelectorAll(".mpr-angle-x, .mpr-angle-y")).map(visible),
      };
    });
    assert.deepEqual(shown.labels, [true, true],
      "the two oblique angle labels are visible in the oblique mode, D2: the "
      + "label carries the hidden attribute, so toggling the inputs alone "
      + "leaves the angles unreachable");
    assert.deepEqual(shown.inputs, [true, true],
      "the two oblique angle inputs are visible in the oblique mode, D2");
    // The window row is the baseline the digits' own shortcut would move:
    // chooseRow would send a window message and move the window row, so
    // the row reads mprWindow fresh before the keys fall, D1.
    const before = await page.evaluate((c) => ({ win: viewports[c].mprWindow }), 0);
    const zeroBits = await planeFingerprint(page, 0);
    await clearLog(page);
    // A real reader's edit: the click that focuses the field, then the
    // keys D1's pass 8 ruling names, Backspace and Delete with the mark
    // selected, a leading "-" and the digits, then the commit. The
    // keyboard events are the point, D1: fill inserts text with no key
    // events, so onKey never ran and the pass 5 row passed beside a page
    // whose shortcuts ate every digit.
    const angleInput = page.locator('.cell[data-cell="0"] .mpr-angle-x');
    await angleInput.click();
    // S2, the pass 9 ruling: the delete keys' only observable is the N2
    // refusal line, which the page writes only while the mark is still
    // selected, so the row asserts the selection here, in the MPR mode,
    // before the keys fall. A page that cleared the selection on entering
    // an MPR mode would leave both delete bypass mutations silent, so the
    // precondition is the row's own assertion, not the stack image's.
    const selectedAtKeys = await page.evaluate(() => selected);
    assert.equal(selectedAtKeys, selectedBefore,
      "the mark is still selected in the MPR mode before the delete keys, "
      + "the N2 refusal's own precondition, S2");
    // Backspace edits the field's own value, and the N2 refusal line never
    // appears: with the mark selected, the key on the page would reach the
    // delete shortcut and answer the named refusal, D1.
    await page.keyboard.press("Backspace");
    assert.equal(await angleInput.inputValue(), "",
      "the Backspace edited the field's own value away from 0, the key "
      + "reached the field, D1");
    assert.doesNotMatch(await statusText(page), /not deleted in an MPR mode/,
      "the N2 refusal line never appeared after the Backspace, the delete "
      + "shortcut did not run, D1");
    // Delete's own edit is the empty field the Backspace left, so its
    // observable is the N2 refusal line alone, D1.
    await page.keyboard.press("Delete");
    assert.doesNotMatch(await statusText(page), /not deleted in an MPR mode/,
      "the N2 refusal line never appeared after the Delete, the delete "
      + "shortcut did not run, D1");
    // A leading "-" lands in the field, the type=number field's own
    // badInput, and the digits then type -30: "-" would zoom and "3" would
    // choose window row 3, were they not the field's, and the window
    // message count below is the digits' own observable.
    await page.keyboard.type("-");
    assert.equal(await angleInput.evaluate((node) => node.validity.badInput), true,
      "the leading - landed in the field, the type=number field's own "
      + "badInput, D1");
    await page.keyboard.type("30");
    const windows = (await log(page))
      .filter((entry) => entry.dir === "out" && entry.m.kind === "window");
    assert.equal(windows.length, 0,
      "no window message went out while the angle was typed, the keys never "
      + "reached the page's shortcuts, D1");
    await page.keyboard.press("Tab");
    let commitX = null;
    for (let waited = 0; waited < 60 && commitX === null; waited += 1) {
      await page.waitForTimeout(500);
      const entries = await log(page);
      const mine = entries.find((entry) => entry.dir === "out" && entry.m.kind === "plane"
        && entry.m.mode === 4 && entry.m.horizontal === -30);
      if (mine) commitX = mine.m;
    }
    assert.ok(commitX !== null,
      "the -30 typed into the horizontal field sent the oblique plane "
      + "message carrying the angle, D1");
    const answered = await page.waitForFunction((id) => window.__log.some((entry) => entry.dir === "in"
      && entry.m.kind === "facts" && entry.m.ok === true && entry.m.id === id),
    commitX.id, { timeout: 30000 });
    assert.ok(answered, "the angle's plane request was answered by a facts reply, D1");
    // The typed value reached the cell's own state, and the digits' own
    // shortcut moved nothing: the window message count above is zero and
    // the window row below is the one read before the keys fell, D1.
    const afterX = await page.evaluate((c) => viewports[c].mprHorizontal, 0);
    assert.equal(afterX, -30, "the typed -30 reached the cell's mprHorizontal, D1");
    assert.deepEqual((await page.evaluate((c) => viewports[c].mprWindow, 0)), before.win,
      "the window row is unchanged while the angle was typed, D1");
    // D2's pass 7 ruling and pass 9's own: the worker's draw tick names
    // the plane the graph holds, the identity `show_ortho` stored with the
    // texture it uploaded, and the report carries the committed plane
    // message's own mode, index and two angles. A skipped `show_ortho`
    // with the tick kept leaves the graph's previous upload's identity
    // standing, and the committed angle's report never comes.
    await waitPlaneReport(page, commitX);
    if (expectedProvider) assert.equal((await state(page, 0)).facts.resliceProvider, expectedProvider);

    // S2, the lead ruling after slice D review pass 11: the GPU tier's
    // resize redraw and the window preset's redraw each report the plane
    // the graph holds, so each report is read against the committed plane
    // itself, never the last presented event, which a layout resize's own
    // planeless redraw can agree with. The committed -30 angle tells a
    // stale plane apart from the held one, and each wait times out on a
    // no-plane or stale report.
    await clearLog(page);
    await page.setViewportSize({ width: 1000, height: 800 });
    await waitPlaneReport(page, commitX);
    await clearLog(page);
    const presetToken = await page.evaluate(() =>
      windowInfo(currentImage(viewports[0])).presets[0]?.token ?? null);
    assert.ok(presetToken, "a window preset is offered in the oblique mode, S2");
    const presetCommitted = await page.evaluate(
      (token) => chooseWindow(viewports[0], { preset: token }), presetToken);
    assert.equal(presetCommitted, true, "the window preset committed, S2");
    await waitPlaneReport(page, commitX);
    // One ArrowUp in the field steps the angle by the field's own step of
    // one degree, page.html's step="1", and the step commits its own
    // angle. The field's value and its commit are the key's own
    // observables, D1: an arrow that reached the page's shortcut would be
    // preventDefaulted, the field would keep -30, and no plane message
    // would go out before the commit. The Tab commit left the focus on the
    // vertical field, so the horizontal field is clicked again first.
    await angleInput.click();
    const logBefore = (await log(page)).length;
    await page.keyboard.press("ArrowUp");
    let commitUp = null;
    for (let waited = 0; waited < 60 && commitUp === null; waited += 1) {
      await page.waitForTimeout(500);
      const entries = await log(page);
      const mine = entries.find((entry) => entry.dir === "out" && entry.m.kind === "plane"
        && entry.m.mode === 4 && entry.m.horizontal === -29);
      if (mine) commitUp = mine.m;
    }
    assert.ok(commitUp !== null,
      "the ArrowUp stepped the field to -29 and its change sent the oblique "
      + "plane message carrying the stepped angle, D1");
    // No plane message went out before the commit: the key's window holds
    // the step's own message alone, D1.
    const since = (await log(page)).slice(logBefore);
    const planes = since.filter((entry) => entry.dir === "out" && entry.m.kind === "plane");
    assert.equal(planes.length, 1,
      "no plane message went out before the ArrowUp's own commit, D1");
    assert.deepEqual(planes[0].m, commitUp,
      "the one plane message is the ArrowUp's own commit, D1");
    const afterUp = await page.evaluate((c) => viewports[c].mprHorizontal, 0);
    assert.equal(afterUp, -29,
      "the ArrowUp stepped the field's angle to -29, the step=\"1\" field's "
      + "own step, D1");
    await waitPlaneReport(page, commitUp);
    // S2, the pass 6 ruling: the row reads the redrawn bitmap and asserts
    // that it changed, beside the facts grid and beside D2's report of the
    // drawn plane, so a defect that answers new facts and leaves the
    // canvas on the 0-degree draw is red here in its fingerprint too.
    const rotated = (await state(page, 0)).facts;
    assert.ok(rotated.width !== zeroDegree.width || rotated.height !== zeroDegree.height,
      `the 29 degree oblique drew a new plane, its facts grid ${rotated.width} by `
      + `${rotated.height} left the 0-degree 49 by 97, D2`);
    const rotatedBits = await planeFingerprint(page, 0);
    assert.notEqual(rotatedBits, zeroBits,
      `the 29 degree oblique redrew the bitmap, its fingerprint ${rotatedBits} `
      + `left the 0-degree ${zeroBits}, S2`);
    // The vertical field commits by Enter, the keyboard's other way a
    // reader commits the field, D1. Its Backspace answers the same N2
    // observable, the refusal line never appearing.
    const angleY = page.locator('.cell[data-cell="0"] .mpr-angle-y');
    await angleY.click();
    // S2, the pass 9 ruling, again before the vertical field's Backspace:
    // the same precondition, asserted where the key falls.
    const selectedAtVerticalKeys = await page.evaluate(() => selected);
    assert.equal(selectedAtVerticalKeys, selectedBefore,
      "the mark is still selected in the MPR mode before the vertical "
      + "field's Backspace, the N2 refusal's own precondition, S2");
    await page.keyboard.press("Backspace");
    assert.doesNotMatch(await statusText(page), /not deleted in an MPR mode/,
      "the N2 refusal line never appeared after the vertical field's "
      + "Backspace, the delete shortcut did not run, D1");
    await page.keyboard.type("15");
    await page.keyboard.press("Enter");
    let commitY = null;
    for (let waited = 0; waited < 60 && commitY === null; waited += 1) {
      await page.waitForTimeout(500);
      const entries = await log(page);
      const mine = entries.find((entry) => entry.dir === "out" && entry.m.kind === "plane"
        && entry.m.mode === 4 && entry.m.vertical === 15);
      if (mine) commitY = mine.m;
    }
    assert.ok(commitY !== null,
      "the 15 degrees typed into the vertical field sent the oblique plane "
      + "message carrying the angle, committed by Enter, D1");
    const answeredY = await page.waitForFunction((id) => window.__log.some((entry) => entry.dir === "in"
      && entry.m.kind === "facts" && entry.m.ok === true && entry.m.id === id),
    commitY.id, { timeout: 30000 });
    assert.ok(answeredY, "the vertical angle's plane request was answered by a facts reply, D1");
    const afterY = await page.evaluate((c) => viewports[c].mprVertical, 0);
    assert.equal(afterY, 15, "the typed 15 reached the cell's mprVertical, D1");
    await waitPlaneReport(page, commitY);
    const finalBits = await planeFingerprint(page, 0);
    assert.notEqual(finalBits, zeroBits,
      "the vertical angle's commit redrew the bitmap away from the 0-degree "
      + `draw, its fingerprint ${finalBits}, S2`);
    console.log("D1: the typed angles commit by Tab and by Enter, reach mprHorizontal and "
      + "mprVertical, and each key's field edit and shortcut observable held, and D2: "
      + "the draw tick's report names the committed angle, and S2: the redrawn bitmap "
      + "left the 0-degree draw, and the resize and window redraws reported the "
      + "committed plane");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * The focus and marks row, N1's and N2's lead rulings after slice D review
 * pass 7. N1: Enter commits the angle and returns focus to the cell, so
 * the arrows step slices again after the commit instead of stepping the
 * committed angle, and each step sends the slice's own plane. The oblique
 * plane's own still index has no axis to step, the page's extent table
 * names extents for the named modes only, so the row also steps the named
 * plane's slice, coronal, the arrows actually move. N2: Backspace
 * and Delete in an MPR cell delete nothing the cell does not draw, the
 * pointer down refusing every mark tool there by name, so the delete
 * refuses there too with the status the tools give and the selected mark
 * the stack image keeps survives.
 */
async function observeFocusAndMarks(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: ordinaryMprArgs });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await page.waitForFunction(() => Boolean(viewports[0] && viewports[0].scale),
      null, { timeout: 30000 });
    // The mark the MPR cell does not draw, N2: one rectangle on the stack
    // image, left selected.
    await viewerAction(page.locator("#tool-rect"), "click");
    const stackBox = await page.locator('.cell[data-cell="0"]').boundingBox();
    await page.mouse.move(stackBox.x + stackBox.width / 3, stackBox.y + stackBox.height / 3);
    await page.mouse.down();
    await page.mouse.move(stackBox.x + (2 * stackBox.width) / 3, stackBox.y + (2 * stackBox.height) / 3,
      { steps: 6 });
    await page.mouse.up();
    const marksBefore = await noteCount(page);
    assert.equal(marksBefore, 1, "the stack image holds the one rectangle mark, N2");
    const selectedBefore = await page.evaluate(() => selected);
    assert.ok(selectedBefore !== null, "the drawn mark is selected, N2");
    await mode(page, 0, "oblique");
    await waitFacts(page, 0, 45000);
    assert.equal(await page.evaluate(() => selected), selectedBefore,
      "the mark is still selected in the oblique mode, N2");
    // N1: the angle commits by Enter, real key events, and the commit
    // returns focus to the cell.
    const angleInput = page.locator('.cell[data-cell="0"] .mpr-angle-x');
    await angleInput.click();
    await clearLog(page);
    await page.keyboard.press("Backspace");
    await page.keyboard.type("15");
    await page.keyboard.press("Enter");
    let commit = null;
    for (let waited = 0; waited < 60 && commit === null; waited += 1) {
      await page.waitForTimeout(500);
      const entries = await log(page);
      const mine = entries.find((entry) => entry.dir === "out" && entry.m.kind === "plane"
        && entry.m.mode === 4 && entry.m.horizontal === 15);
      if (mine) commit = mine.m;
    }
    assert.ok(commit !== null,
      "the 15 degrees typed into the horizontal field sent the oblique plane "
      + "message carrying the angle, committed by Enter, N1");
    const answered = await page.waitForFunction((id) => window.__log.some((entry) => entry.dir === "in"
      && entry.m.kind === "facts" && entry.m.ok === true && entry.m.id === id),
    commit.id, { timeout: 30000 });
    assert.ok(answered, "the committed angle's plane request was answered by a facts reply, N1");
    assert.equal(await page.evaluate(() => document.activeElement === document.body), true,
      "Enter commits the angle and returns focus to the cell, N1");
    // The arrow reached the page's shortcuts, not the field: the committed
    // angle did not move, where a field that kept the focus would have
    // stepped it to 14.
    await page.keyboard.press("ArrowDown");
    await page.waitForTimeout(800);
    assert.equal(await page.evaluate((c) => viewports[c].mprHorizontal, 0), 15,
      "ArrowDown after the Enter commit reached the page's shortcuts, the "
      + "committed angle did not move, N1");
    // The arrows step slices again. The oblique plane's still index has no
    // axis to step, the page's extent table names extents for the named
    // modes only, so the slice the arrows step is the named plane's: the
    // cell goes back to coronal, the mode the fixture's rows step, and one
    // ArrowDown steps the slice and sends the slice's own plane.
    await mode(page, 0, "coronal");
    await waitFacts(page, 0, 45000);
    const indexBefore = (await state(page, 0)).index;
    await viewerAction(page.locator("#tool-scroll"), "focus");
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction((index) => viewports[0].mprIndex === index + 1,
      indexBefore, { timeout: 30000 });
    assert.equal((await state(page, 0)).index, indexBefore + 1,
      "ArrowDown after the Enter commit steps the slice, N1");
    await page.waitForFunction((index) => window.__log.some((entry) => entry.dir === "out"
      && entry.m.kind === "plane" && entry.m.index === index),
    indexBefore + 1, { timeout: 30000 });
    const stepPlanes = (await log(page))
      .filter((entry) => entry.dir === "out" && entry.m.kind === "plane"
        && entry.m.index === indexBefore + 1);
    assert.ok(stepPlanes.length > 0,
      "the slice step sent its own plane message, N1");
    // N2: Backspace and Delete on the cell, focus off the field and the
    // mark still selected, delete nothing the cell does not draw, and the
    // refusal names itself the way the mark tools' does.
    await page.keyboard.press("Backspace");
    assert.equal(await noteCount(page), marksBefore,
      "Backspace on the MPR cell deleted nothing the cell does not draw, N2");
    assert.match(await statusText(page), /not deleted in an MPR mode/,
      "the Backspace refusal names the MPR mode, N2");
    assert.equal(await page.evaluate(() => selected), selectedBefore,
      "the mark keeps its selection through the refused Backspace, N2");
    await page.keyboard.press("Delete");
    assert.equal(await noteCount(page), marksBefore,
      "Delete on the MPR cell deleted nothing the cell does not draw, N2");
    assert.equal(await page.evaluate(() => selected), selectedBefore,
      "the mark keeps its selection through the refused Delete, N2");
    console.log("N1: Enter commits the angle and returns focus to the cell, so ArrowDown "
      + "steps the slice, and N2: Backspace and Delete on the MPR cell delete nothing the "
      + "cell does not draw");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * The F-246 integration pass 1 S1 row. The interpolation selector is a
 * stack-route control, so it hides on an MPR cell, whose plane the volume
 * worker draws, and shows again on Stack with the cell's committed mode.
 * The row commits Linear on a stack cell with the selector visible, enters
 * Axial, reads the selector hidden with the committed mode unchanged and
 * no /preview request sent since the commit, returns to Stack, and reads
 * the selector shown again with the committed mode.
 */
async function observeInterpHide(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: ordinaryMprArgs });
  try {
    const page = await openPage(browser, url, { folder });
    let previews = 0;
    page.on("request", (request) => {
      if (new URL(request.url()).pathname === "/preview") previews += 1;
    });
    await pickSeries(page, 0, 1);
    // The committed Linear. The commit is waited for by its own observables,
    // the mode committed, no trial standing, the select at the committed
    // value and the selector visible.
    await choosePicker(page, page.locator('.cell[data-cell="0"] .interp-select'), "1");
    await page.waitForFunction(() => viewports[0].interpolation === 1
      && !viewports[0].interpTrial && viewports[0].dom.interpSelect.value === "1"
      && !viewports[0].dom.interp.hidden, null, { timeout: 30000 });
    await page.waitForTimeout(800);
    const before = await page.evaluate(() => ({
      hidden: viewports[0].dom.interp.hidden,
      select: viewports[0].dom.interpSelect.value,
      mode: viewports[0].interpolation,
    }));
    assert.equal(before.hidden, false, "the selector is visible on the stack cell before the entry");
    // The mark the request count is read against: everything from here to
    // the Stack return, the entry included, must send no preview request.
    const mark = previews;
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await page.waitForTimeout(800);
    const entered = await page.evaluate(() => ({
      hidden: viewports[0].dom.interp.hidden,
      select: viewports[0].dom.interpSelect.value,
      mode: viewports[0].interpolation,
      trial: viewports[0].interpTrial ? viewports[0].interpTrial.mode : null,
    }));
    assert.equal(entered.hidden, true, "the interpolation selector hides on the MPR cell");
    assert.equal(entered.select, "1", "the select keeps the committed Linear on the MPR cell");
    assert.equal(entered.mode, 1, "the committed mode is unchanged on the MPR cell");
    assert.equal(entered.trial, null, "no trial stands on the MPR cell");
    await mode(page, 0, "stack");
    await page.waitForFunction(() => viewports[0].mprMode === null, null, { timeout: 30000 });
    await page.waitForTimeout(1000);
    const back = await page.evaluate(() => ({
      hidden: viewports[0].dom.interp.hidden,
      select: viewports[0].dom.interpSelect.value,
      mode: viewports[0].interpolation,
    }));
    assert.equal(back.hidden, false, "the selector shows again on Stack");
    assert.equal(back.select, "1", "the selector shows the committed mode again on Stack");
    assert.equal(back.mode, 1, "the committed mode survived the return to Stack");
    assert.equal(previews, mark,
      "no /preview request was sent between the committed Linear and the Stack return");
    console.log("F-246: the selector committed Linear visible, hid on the Axial entry with the committed mode unchanged and no preview request, and returned visible on Stack with the committed mode");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * The D8 trap row over the armed viewer, the F-202 AC25 and AC26 arming:
 * OCELLI_TEST_ARMING=1 serves the volume panic-probe build and the page's
 * one-shot query flag ocelli-test-trap-volume arms the volume spawn's
 * trap point. The MPR preset puts three cells in MPR modes, the armed
 * bind traps, every cell shows the named fault, and a mode change
 * respawns the worker and redraws, clearing the fault on the redrawn
 * cell, the hidden one included.
 */
async function observeTrap(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: defaultMprArgs });
  try {
    const page = await openPage(browser, url, { folder, query: "?ocelli-test-trap-volume" });
    await pickSeries(page, 0, 1);
    await viewerAction(page.locator("#mpr-preset"), "click");
    await page.waitForFunction(() => volumeWorker === null
      && [0, 1, 2].every((c) => !viewports[c].dom.fault.hidden), null, { timeout: 30000 });
    assert.match(await statusText(page), /The volume worker hit a trap/,
      "the trap names itself in the status line, D8");
    const faults = await page.evaluate(() => [0, 1, 2].map((c) => viewports[c].dom.fault.textContent));
    assert.ok(faults.every((line) => line.includes("volume worker hit a trap")),
      "every MPR cell learned of the trap, D8");

    // The mode change is the next use, driven straight after the trap with
    // no layout change or scroll before it, D3's pass 3 fix: a layout
    // change runs showIndex on every shown cell, whose prepare clause
    // respawns the worker first, and the mode change would then find a
    // live worker and prove nothing. The worker respawns, the plane
    // redraws and the fault clears.
    await mode(page, 0, "sagittal");
    // N1, review pass 4: the respawn itself is waited for and asserted by
    // name before the facts wait, so a removed prepare fails this row with
    // the D8 sentence and not with a 40 second waitFacts timeout.
    await page.waitForFunction(() => volumeWorker !== null, null, { timeout: 40000 })
      .catch(() => {});
    assert.ok(await page.evaluate(() => volumeWorker !== null),
      "the mode change respawned the volume worker, D8");
    await waitFacts(page, 0, 40000);
    const after = await page.evaluate(() => ({
      worker: volumeWorker !== null, residency: viewports[0].mprResidency,
      fault: viewports[0].dom.fault.hidden,
    }));
    assert.ok(after.residency > 0, "the respawned worker reconstructed the residency, D8");
    assert.equal(after.fault, true, "the fault cleared on the redrawn cell, D8");
    assert.deepEqual(await edges(page, 0), SAGITTAL_LETTERS, "the redrawn cell's edges are the new plane's own, D8");

    // The hidden cell's fault clears when its plane is drawn again too.
    await page.evaluate(() => setLayout(2, 1));
    await page.waitForFunction(() => viewports[1].dom.fault.hidden
      && viewports[1].mprFacts !== null && viewports[1].mprResidency > 0, null, { timeout: 40000 });
    const hidden = await page.evaluate(() => ({
      fault: viewports[1].dom.fault.hidden, residency: viewports[1].mprResidency,
    }));
    assert.ok(hidden.residency > 0, "the shown-again cell reconstructed its residency, D8");
    assert.equal(hidden.fault, true, "the hidden cell's fault cleared when its plane was drawn again, D8");
    console.log("D8: the armed trap respawned on the mode change and cleared the fault on the redrawn cell, hidden one included");
    await page.close();
  } finally {
    await browser.close();
  }
}

async function pollRemote(check, message) {
  const deadline = Date.now() + 15000;
  while (Date.now() < deadline) {
    if (await check()) return;
    await pause(20);
  }
  assert.fail(message);
}

// Receipt-only observer in the same volume worker. After actual publication
// the already-initialized module holds its tier and the displayed residency.
function installMprReceiptProbe(name) {
  const channel = new globalThis.BroadcastChannel(name);
  channel.onmessage = async ({ data }) => {
    if (data?.kind !== "read") return;
    const { viewport, generation, series, residency } = data;
    const cell = cells.get(viewport);
    if (cell?.generation !== generation || residencyHandleOf(series) !== residency) return;
    const tier = await requireExport("resolvedTier")();
    if (cells.get(viewport) === cell && cell.generation === generation && residencyHandleOf(series) === residency) {
      channel.postMessage({ kind: "provider", viewport, generation, series, residency, tier });
    }
  };
}

function mprReceiptProbeScript(channelName) {
  return `\n;(${installMprReceiptProbe.toString()})(${JSON.stringify(channelName)});\n`;
}

async function localMprObserver(receiptRun, viewerUrl) {
  const { createLocalMprObserver } = await import("./mpr-case-receipts.mjs");
  const { observeImagesControl } = await import("./rendered-workflows.mjs");
  return createLocalMprObserver({ ...receiptRun, viewerUrl, observeControl: observeImagesControl });
}

async function localCoronalPublication(page) {
  const handle = await page.waitForFunction(() => {
    const view = viewports[0], canvas = view.mprCanvas, snap = view.mprShownSnap;
    const owner = window.volumeFusionSource(view);
    if (!owner?.localRecord || view.remoteDisplayed || view.mprRemote || snap?.mode !== "coronal" ||
        snap.seq !== view.mprSendSeq || view.mprPlaneDirty || view.mprResizeDirty || view.mprResizeUnavailable ||
        !canvas?.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return null;
    const latest = view.mprPublicationReplyId;
    const matches = entry => entry.dir === "out" && entry.m.kind === "plane" && entry.m.id <= latest &&
      entry.m.viewport === view.cell && entry.m.generation === owner.generation && entry.m.series === owner.series &&
      entry.m.mode === 3 && entry.m.index === 16;
    const sent = window.__log.findLastIndex(matches);
    const request = sent >= 0 ? window.__log[sent].m : null;
    const reply = request && window.__log.slice(sent + 1).find(entry => entry.dir === "in" &&
      entry.m.kind === "facts" && entry.m.ok === true && entry.m.id === request.id &&
      entry.m.viewport === view.cell && entry.m.generation === owner.generation &&
      entry.m.residencyId === owner.residencyId);
    if (!reply) return null;
    const event = sent < 0 ? null : window.__log.slice(sent + 1)
      .flatMap(entry => entry.dir === "in" && entry.m.kind === "events" ? entry.m.events : [])
      .find(item => item.kind === "presented" && item.viewport === view.cell && item.residency === owner.residencyId &&
        item.mode === 3 && item.index === 16 && item.slabThickness === 0);
    if (!event) return null;
    return { local: true, visible: true, settled: true, seriesUid: owner.identity.seriesUid, viewport: view.cell,
      generation: owner.generation, series: owner.series, residency: owner.residencyId, gpu: view.mprGpu,
      replyId: reply.m.id, latest, stamp: view.mprShownStamp, extent: [canvas.width, canvas.height],
      grid: [view.mprFacts.width, view.mprFacts.height, view.mprFacts.columnMm, view.mprFacts.rowMm],
      event: { viewport: event.viewport, mode: event.mode, index: event.index,
        residency: event.residency, slabThickness: event.slabThickness } };
  }, null, { timeout: 10000 });
  try { return await handle.jsonValue(); } finally { await handle.dispose(); }
}

async function fractionalMprObserver(receiptRun, viewerUrl, source) {
  const { createFractionalMprObserver } = await import("./mpr-case-receipts.mjs");
  const { observeImagesControl } = await import("./rendered-workflows.mjs");
  return createFractionalMprObserver({ ...receiptRun, viewerUrl, observeControl: observeImagesControl }, source);
}

async function fractionalMprPatientPixels(page) {
  // Sample centres of fixed source-grid cells in the current fitted bitmap.
  // The backing extent can change while the patient plane stays the same.
  const settled = await page.waitForFunction(() => {
    const view = viewports[0];
    const canvas = view.mprCanvas;
    const facts = view.mprFacts;
    const width = Math.round(view.mprSentWidth * view.mprSentDpr);
    const height = Math.round(view.mprSentHeight * view.mprSentDpr);
    if (view.mprShownSnap?.seq !== view.mprSendSeq || view.mprPlaneDirty || view.mprResizeDirty ||
        view.mprResizeUnavailable || !facts?.width || !facts.height || !width || !height ||
        !canvas?.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) ||
        canvas.width !== width || canvas.height !== height) return null;
    const copy = document.createElement("canvas");
    copy.width = 1;
    copy.height = 1;
    const context = copy.getContext("2d");
    context.globalCompositeOperation = "copy";
    const samples = [0, 2, 5, 8].map(column => {
      const row = Math.floor(facts.height / 2);
      const x = Math.floor(width * (column + 0.5) / facts.width);
      const y = Math.floor(height * (row + 0.5) / facts.height);
      context.drawImage(canvas, x, y, 1, 1, 0, 0, 1, 1);
      return { column, row, rgba: Array.from(context.getImageData(0, 0, 1, 1).data) };
    });
    return { extent: [width, height], samples };
  });
  try { return await settled.jsonValue(); } finally { await settled.dispose(); }
}

function readMprProvider(page, channelName, identity) {
  return page.evaluate(({ channelName, identity }) => new Promise(resolve => {
    const channel = new globalThis.BroadcastChannel(channelName);
    const finish = value => {
      globalThis.clearTimeout(timeout);
      channel.close();
      resolve(value);
    };
    const timeout = globalThis.setTimeout(() => finish(null), 1800);
    channel.onmessage = ({ data }) => {
      if (data?.kind === "provider") finish(data);
    };
    channel.postMessage({ kind: "read", ...identity });
  }), { channelName, identity });
}

async function mprReceiptSample(page, channelName, role, fractionalSource = null) {
  const patientPixels = fractionalSource ? await fractionalMprPatientPixels(page) : null;
  const facts = await page.evaluate((source) => {
    const view = viewports[0];
    const snap = view.mprShownSnap;
    const canvas = view.mprCanvas;
    const owner = source ? window.volumeFusionSource(view) : null;
    return {
      viewport: view.cell, generation: view.mprGeneration, series: owner?.series ?? view.mprRemote?.cohort?.series,
      residency: view.mprResidency, gpu: view.mprGpu,
      remote: view.remoteDisplayed === true && view.mprRemote?.shown === true && view.dom.remoteWrap.hidden,
      visible: canvas?.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) && canvas.getClientRects().length > 0,
      settled: snap?.seq === view.mprSendSeq && !view.mprPlaneDirty && !view.mprResizeDirty,
      mode: snap?.mode, index: snap?.index, thickness: snap?.thickness,
      grid: [view.mprFacts?.width, view.mprFacts?.height, view.mprFacts?.columnMm, view.mprFacts?.rowMm],
      ...(source ? { sourceUid: owner?.identity?.seriesUid,
        acquired: snap?.acquired ?? null, wire: view.mprShownStamp } : {}),
    };
  }, fractionalSource);
  const bitmap = await planePixels(page, 0);
  const points = [1, 3, 5, 7, 9, 11, 13, 15].map(
    numerator => [Math.floor(bitmap.width * numerator / 16), Math.floor(bitmap.height / 2)]);
  const row = await planeBytesAt(page, 0, points);
  const fingerprint = await planeFingerprint(page, 0);
  const identity = { viewport: facts.viewport, generation: facts.generation, series: facts.series, residency: facts.residency };
  const provider = await readMprProvider(page, channelName, identity);
  return { role, facts, bitmap, row, fingerprint, provider, ...(patientPixels && { patientPixels }) };
}

async function mprPresetObserver(receiptRun, viewerUrl, source) {
  const { createMprPresetObserver } = await import("./mpr-case-receipts.mjs");
  const { observeImagesControl } = await import("./rendered-workflows.mjs");
  return createMprPresetObserver({ ...receiptRun, viewerUrl, observeControl: observeImagesControl }, source);
}

async function reachMprPreset(page, observer, source) {
  await observer.reach(page);
  return page.evaluate((which) => {
    const vp = viewports[0];
    const remote = which === "dicomweb";
    const seriesUid = remote ? vp.remoteMprSource?.identity?.seriesUid : currentImage(vp)?.info?.seriesUid;
    const stack = vp.mprMode === null && (remote
      ? vp.remoteDisplayed && !vp.dom.remoteWrap.hidden && remoteOwner?.vp === vp && Boolean(remoteOwner.publishedFacts)
      : !vp.remoteDisplayed && Boolean(vp.paintedImage));
    const frame = remote ? remoteOwner?.publishedFrame : null;
    return { start: { source: which, seriesUid, stack, frame }, boundary: window.__log.length };
  }, source);
}

async function observeMprPresetPaint(page, channelName, source, { start, boundary }, devices) {
  const { mprPresetTargets } = await import("./mpr-case-receipts.mjs");
  const targets = mprPresetTargets(source);
  const read = async () => {
    const handle = await page.waitForFunction(({ targets, boundary, source }) => {
      const wrap = document.getElementById("wrap").style;
      const layout = ["--columns", "--rows"].map(key => Number(wrap.getPropertyValue(key)));
      const entries = window.__log.slice(boundary);
      const planes = targets.map(({ mode, index, samples }, viewport) => {
        const view = viewports[viewport], canvas = view.mprCanvas, snap = view.mprShownSnap;
        const owner = window.volumeFusionSource(view);
        if (!(source === "local" ? owner?.localRecord && !view.remoteDisplayed && !view.mprRemote : owner?.cohort) ||
            !snap || snap.seq !== view.mprSendSeq || snap.thickness !== 0 ||
            view.mprShownStamp?.mode !== mode || view.mprShownStamp.index !== index ||
            view.mprPlaneDirty || view.mprResizeDirty || view.mprResizeUnavailable ||
            !canvas?.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return null;
        const { width, height } = canvas;
        if (!width || !height || width !== Math.round(view.mprSentWidth * view.mprSentDpr) ||
            height !== Math.round(view.mprSentHeight * view.mprSentDpr)) return null;
        const latest = view.mprPublicationReplyId;
        const addressed = (m) => m.viewport === viewport && m.generation === owner.generation;
        const sent = entries.findLastIndex(({ dir, m }) => dir === "out" && m.kind === "plane" &&
          m.id <= latest && addressed(m) && m.series === owner.series && m.mode === mode && m.index === index);
        if (sent < 0) return null;
        const request = entries[sent].m;
        const returned = entries.slice(sent + 1);
        const reply = returned.find(({ dir, m }) => dir === "in" && m.kind === "facts" && m.ok === true &&
          m.id === request.id && addressed(m) && m.residencyId === owner.residencyId);
        const event = returned.flatMap(({ dir, m }) => dir === "in" && m.kind === "events" ? m.events : [])
          .find(item => item.kind === "presented" && item.viewport === viewport && item.residency === owner.residencyId &&
            item.mode === mode && item.index === index && item.slabThickness === 0);
        if (!reply || !event) return null;
        const facts = view.mprFacts;
        const { columnMm, rowMm } = facts;
        const scale = Math.min(width / (facts.width * columnMm), height / (facts.height * rowMm));
        const copy = document.createElement("canvas");
        copy.width = 1;
        copy.height = 1;
        const ctx = copy.getContext("2d");
        ctx.globalCompositeOperation = "copy";
        return { publication: { source, visible: true, settled: true, seriesUid: owner.identity.seriesUid, viewport,
          generation: owner.generation, series: owner.series, residency: owner.residencyId, gpu: view.mprGpu,
          replyId: reply.m.id, latest, stamp: view.mprShownStamp, extent: [width, height],
          grid: [facts.width, facts.height, columnMm, rowMm], window: view.mprWindow,
          event: { viewport: event.viewport, mode: event.mode, index: event.index, residency: event.residency,
            slabThickness: event.slabThickness } },
        samples: samples.map(([column, row]) => {
          const x = Math.round(width / 2 + scale * columnMm * (column + 0.5 - facts.width / 2));
          const y = Math.round(height / 2 + scale * rowMm * (row + 0.5 - facts.height / 2));
          ctx.drawImage(canvas, x, y, 1, 1, 0, 0, 1, 1);
          return { column, row, rgba: Array.from(ctx.getImageData(0, 0, 1, 1).data) };
        }) };
      });
      return planes.every(Boolean) ? { layout, planes } : null;
    }, { targets, boundary, source }, { timeout: 15000 });
    try { return await handle.jsonValue(); } finally { await handle.dispose(); }
  };
  const first = await read();
  const providers = [];
  for (const { publication } of first.planes) {
    const { viewport, generation, series, residency } = publication;
    providers.push(await readMprProvider(page, channelName, { viewport, generation, series, residency }));
  }
  assert.deepEqual(await read(), first, "the preset paint or its owner changed during provider observation");
  return { start, layout: first.layout, devices: [...new Set(devices)],
    planes: first.planes.map((plane, index) => ({ ...plane, provider: providers[index] })) };
}

async function observeRemoteMpr(binary, chromium, folder, doubleResize = false, receiptRun = null, expectedReslice = null) {
  const upstream = "http://127.0.0.1:8401/dicom-web";
  const studies = `${upstream}/studies`;
  const series = `${studies}/${STUDY}/series`;
  const instances = `${series}/${ASC}/instances`;
  const membership = [2, 0, 3, 1].map(k => ({
    uid: `${ASC}.${k + 1}`,
    part10: mprSlice({ uid: `${ASC}.${k + 1}`, series: ASC, number: "1", k, z: 5 * k,
      windowCenter: 40, spacing: "2.0\\1.5" }),
  }));
  const selected = membership[0].uid;
  const requested = [];
  const pending = new Map();
  let inFlight = 0;
  let maxInFlight = 0;
  let hold = true;
  let holdInventory = true;
  let releaseInventory = null;
  let refusalCase = "";
  const browser = await chromium.launch({ args: doubleResize ? BETWEEN_WEBGL_ARGS : ordinaryMprArgs });
  const server = await startViewer(binary, {
    OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream,
    OCELLI_VIEWER_WADO_URI_URL: upstream + "/wado",
  });
  const page = await newRemoteObservationPage(browser, { viewport: { width: 1400, height: 900 } });
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.addInitScript(INSTRUMENT);
  const gpu = [];
  const channelName = receiptRun && "f262-remote-mpr-" + receiptRun.runId;
  let betweenReceipts;
  let receipts;
  let presetReceipt;
  if (doubleResize) {
    page.on("console", (message) => {
      if (message.text().startsWith("[gpucount] ")) gpu.push(message.text());
    });
    await page.route("**/volume-worker.js", async (route) => {
      const response = await route.fetch();
      const control = `(${lateBetweenSlicesControl.toString()})();\n`;
      await route.fulfill({ response, body: BETWEEN_WEBGL_WRAP + control + await response.text() });
    });
  }
  await page.route(`${upstream}/**`, async (route) => {
    const url = new URL(route.request().url());
    const path = url.origin + url.pathname;
    const cors = { "access-control-allow-origin": new URL(server.url).origin };
    const json = (rows) => route.fulfill({ headers: cors, contentType: "application/dicom+json", json: rows });
    const ui = (value) => ({ vr: "UI", Value: [value] });
    if (path === studies) return json([{ "0020000D": ui(STUDY) }]);
    if (path === series) return json([{ "0020000D": ui(STUDY), "0020000E": ui(ASC) }]);
    if (path === instances) {
      const offset = Number(url.searchParams.get("offset") || 0);
      if (holdInventory && url.searchParams.has("offset")) {
        holdInventory = false;
        await new Promise(resolve => { releaseInventory = resolve; });
      }
      return json(membership.slice(offset).map(({ uid }) => ({
        "0020000D": ui(STUDY), "0020000E": ui(ASC), "00080018": ui(uid),
      })));
    }
    const member = membership.find(({ uid }) => path === `${instances}/${uid}`);
    if (!member) return route.fulfill({ headers: cors, status: 404 });
    requested.push(member.uid);
    inFlight += 1;
    maxInFlight = Math.max(maxInFlight, inFlight);
    try {
      if (hold && member.uid !== selected) {
        await new Promise(resolve => pending.set(member.uid, resolve));
      }
      const boundary = "ocelli-mpr-fixture";
      const invalid = refusalCase && member.uid === `${ASC}.1`;
      const part10 = invalid ? mprSlice({
        uid: refusalCase === "sop" ? `${ASC}.999` : member.uid,
        study: refusalCase === "study" ? "2.25.999" : STUDY,
        series: refusalCase === "series" ? "2.25.999" : ASC,
        number: "1", k: 0, z: 0, windowCenter: 40, spacing: "2.0\\1.5",
      }) : member.part10;
      const body = Buffer.concat([
        Buffer.from(`--${boundary}\r\nContent-Type: application/dicom\r\nContent-Location: ${instances}/${member.uid}\r\nContent-Length: ${part10.length}\r\n\r\n`),
        part10,
        Buffer.from(`\r\n--${boundary}--\r\n`),
      ]);
      const declaredBoundary = invalid && refusalCase === "boundary" ? "wrong-boundary" : boundary;
      await route.fulfill({
        headers: cors, contentType: `multipart/related; type="application/dicom"; boundary=${declaredBoundary}`, body,
      });
    } catch (error) {
      if (!page.isClosed() && !/aborted|already handled|not found/i.test(String(error))) throw error;
    } finally {
      inFlight -= 1;
    }
  });
  try {
    if (receiptRun) {
      const { createRemoteMprObserver } = await import("./mpr-case-receipts.mjs");
      const { observeImagesControl } = await import("./rendered-workflows.mjs");
      receipts = await createRemoteMprObserver({ ...receiptRun, viewerUrl: server.url, binary,
        observeControl: observeImagesControl });
      betweenReceipts = await fractionalMprObserver({ ...receiptRun, binary }, server.url, "dicomweb");
      presetReceipt = await mprPresetObserver({ ...receiptRun, binary }, server.url, "dicomweb");
      page.on("console", message => {
        if (/^\[gpucount\] (?:device ok|WebGL2 )/.test(message.text())) gpu.push(message.text());
      });
      await page.route("**/volume-worker.js", async route => {
        const response = await route.fetch();
        const script = await response.text();
        receipts.verifyWorker(script);
        const probe = mprReceiptProbeScript(channelName);
        await route.fulfill({ response, body: GPU_COUNT_WRAP + OBSERVE_WEBGL_RENDERER + script + probe });
      });
    }
    await page.goto(server.url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => document.getElementById("status")?.textContent.startsWith("2 series."));
    await mode(page, 0, "axial");
    await waitFacts(page, 0);
    const moduleCount = await page.evaluate(() => window.__volumeFetches);
    // Replace the local MPR source directly. The remote Display commit
    // must retire its local residency before the next plane selection.
    await page.click("#source-dicomweb");
    await page.locator("#remote-list button", { hasText: STUDY }).click();
    await page.locator("#remote-list button", { hasText: ASC }).click();
    await page.locator("#remote-list button", { hasText: selected }).click();
    await page.waitForFunction(() => {
      const state = document.getElementById("remote-state")?.textContent || "";
      if (state.includes("refused")) throw new Error(state);
      return state.startsWith("The remote instance is fetched and validated.");
    });
    await page.locator("#remote-display").click();
    await page.waitForFunction(() => viewports[0].remoteDisplayed);
    assert.equal(await page.evaluate(() => viewports[0].mprMode), null,
      "remote activation retired the local MPR source");
    await viewerAction(page.locator("#tool-pan"), "click");
    const activeTool = () => page.locator(".icon.active[id^='tool-']").getAttribute("id");
    assert.equal(await activeTool(), "tool-pan");
    const stackPresentation = () => page.evaluate(() => ({
      camera: remoteOwner.camera,
      invert: remoteOwner.remoteInvert,
      frame: remoteOwner.publishedFrame,
      window: remoteOwner.remoteWindow,
    }));
    const heldStack = await stackPresentation();
    await receipts?.reach(page);
    await mode(page, 0, "acquired");
    await pollRemote(() => releaseInventory !== null, "the displayed series inventory is held");
    await page.getByRole("button", { name: "Back to studies" }).click();
    await page.waitForFunction(() => document.getElementById("remote-state")?.textContent === "Choose a study.");
    assert.equal(await page.evaluate(() => viewports[0].remoteDisplayed && !viewports[0].dom.remoteWrap.hidden), true,
      "browsing retains the acquired frame while its inventory is pending");
    releaseInventory();
    await pollRemote(() => pending.size === 2, "two remote WADO requests were admitted");
    assert.equal(await page.evaluate(() => viewports[0].dom.remoteWrap.hidden), false, "staging kept the remote stack visible");
    const [first, second] = [...pending.keys()];
    pending.get(second)();
    pending.delete(second);
    await pollRemote(() => pending.size === 2, "a third request starts only after the second completes");
    for (const release of pending.values()) release();
    pending.clear();
    await waitFacts(page, 0);
    const acquired = await state(page, 0);
    assert.equal(acquired.index, 2, "the acquired plane starts at the originally displayed SOP");
    assert.equal(acquired.facts.columnMm, 1.5);
    assert.equal(acquired.facts.rowMm, 2);
    const acquiredProbe = await probeAt(page, 0, 0.02, 0.5);
    // PS3.3 C.7.6.2.1-1: selected k=2 has modality 20*k at
    // column zero and patient z=5*k, independently of UID arrival order.
    assert.equal(acquiredProbe.value, 40, "the remote acquired probe identifies physical slice k=2");
    assert.equal(acquiredProbe.patientZ, 10, "the remote plane uses the selected slice's patient position");
    const acquiredPaint = receipts && await mprReceiptSample(page, channelName, "acquired");
    assert.equal(maxInFlight, 2);
    assert.deepEqual([...requested].sort(), membership.map(member => member.uid).sort());
    assert.equal(requested.filter(uid => uid === first).length, 1);
    assert.equal(await page.evaluate(() => window.__volumeFetches), moduleCount, "the local and remote route share one module");
    assert.equal(await page.evaluate(() => viewports[0].dom.remoteWrap.hidden), true, "the settled plane owns the surface");
    await page.locator("#series-list button", { hasText: "#2" }).first().click();
    assert.match(await page.locator("#remote-state").textContent(), /Show local before opening a local series/);
    assert.equal((await state(page, 0)).residency, acquired.residency,
      "refused local-series replacement preserves the remote residency");
    assert.equal((await probeAt(page, 0, 0.02, 0.5)).value, 40,
      "refused local-series replacement preserves physical remote pixels");
    const remoteCell = page.locator('.cell[data-cell="0"]');
    const between = remoteCell.locator("[data-between-slices]");
    const position = remoteCell.locator("[data-between-slices-position]");
    const requestsBeforeBetween = requested.length;
    await betweenReceipts?.reach(page, remoteCell);
    const fractionalStart = betweenReceipts && await mprReceiptSample(page, channelName, "start", "dicomweb");
    await clearLog(page);
    await between.check();
    const seed = await waitBetweenSlicesFacts(page, 5, 2);
    assert.equal(seed.residencyId, acquired.residency);
    assert.deepEqual(seed.acquired.origin, [0, 0, 10]);
    const fractional = await setBetweenSlicesPosition(page, position, 0.5);
    assert.equal(fractional.residencyId, acquired.residency);
    assert.deepEqual(fractional.acquired, {
      spatialIndex: 0.5, origin: [0, 0, 2.5], slicePositionMm: 2.5,
    });
    const fractionalProbe = await probeAt(page, 0, 0.02, 0.5);
    assert.equal(fractionalProbe.value, 10);
    assert.equal(fractionalProbe.patientZ, 2.5);
    const fractionalPaint = betweenReceipts && await mprReceiptSample(page, channelName, "fractional", "dicomweb");
    if (doubleResize) {
      assert.ok(gpu.some((line) => line.startsWith("[gpucount] WebGL2 ") && !/swiftshader|llvmpipe|software/i.test(line)));
      await betweenSlicesRemoteLostResize(page, remoteCell, gpu, fractionalProbe);
      assert.equal(requested.length, requestsBeforeBetween);
      assert.deepEqual(await stackPresentation(), heldStack);
      assert.deepEqual(errors, []);
      return;
    }
    await clearLog(page);
    await between.uncheck();
    await waitBetweenSlicesFacts(page, 0, 2);
    const restoredProbe = await probeAt(page, 0, 0.02, 0.5);
    assert.equal(restoredProbe.value, 40);
    if (betweenReceipts) {
      const restored = await mprReceiptSample(page, channelName, "restored", "dicomweb");
      betweenReceipts.settle({ start: fractionalStart, fractional: fractionalPaint, restored,
        probes: [acquiredProbe, fractionalProbe, restoredProbe].map(({ value, patientZ }) => ({ value, patientZ })),
        retrievals: [requestsBeforeBetween, requested.length], devices: [...gpu] });
    }
    assert.equal(requested.length, requestsBeforeBetween,
      "remote fractional inspection uses the already resident volume");
    assert.deepEqual(await stackPresentation(), heldStack);
    console.log("F-261 remote: committed progress and physical probe remained on the admitted DICOMweb series");

    const initialPlanePixels = await planeFingerprint(page, 0);
    await viewerAction(page.locator("#invert"), "click");
    assert.equal(await page.locator("#invert").evaluate(button => button.classList.contains("active")), true);
    assert.ok((await log(page)).some(entry => entry.dir === "out" && entry.m.kind === "window"
      && entry.m.invert === 1 && entry.m.viewport === 0),
    "Invert applies the initial plane window through the volume worker");
    await pollRemote(async () => (await planeFingerprint(page, 0)) !== initialPlanePixels,
      "Invert changes the visible remote MPR pixels");
    await viewerAction(page.locator("#reset"), "click");
    await pollRemote(async () => (await planeFingerprint(page, 0)) === initialPlanePixels,
      "Reset restores the initial MPR window and presentation");
    assert.equal(await page.locator("#invert").evaluate(button => button.classList.contains("active")), false);
    for (const [selector, message] of [
      ["#rotate", /Rotate is not available in an MPR mode/],
      ["#flip-h", /Flip is not available in an MPR mode/],
      ["#flip-v", /Flip is not available in an MPR mode/],
      ["#one-to-one", /1:1 is not available in an MPR mode/],
    ]) {
      await viewerAction(page.locator(selector), "click");
      assert.match(await statusText(page), message);
    }
    await viewerAction(page.locator("#fit"), "click");
    assert.deepEqual(await stackPresentation(), heldStack,
      "plane presentation controls preserve the acquired stack");
    const bone = await page.evaluate(() => remoteOwner.presets.find(row => row.id === "bone"));
    assert.ok(bone, "the displayed instance offers the Bone preset");
    await page.locator("#remote-presets button", { hasText: "Bone" }).click();
    const boneWindow = await page.evaluate(() => viewports[0].overrideWindow);
    assert.deepEqual(boneWindow, { center: bone.center, width: bone.width, fn: "LINEAR", from: "preset" });
    assert.ok((await log(page)).some(entry => entry.dir === "out" && entry.m.kind === "window"
      && entry.m.viewport === 0 && entry.m.centre === boneWindow.center && entry.m.width === boneWindow.width),
    "the remote preset applies its reported window to the visible plane");
    await viewerAction(page.locator("#reset"), "click");
    await viewerAction(page.locator("#tool-wl"), "click");
    assert.equal(await activeTool(), "tool-wl");
    const beforeWindow = await page.evaluate(() => ({ ...viewports[0].mprWindow }));
    const beforePixels = await planeFingerprint(page, 0);
    const centre = await canvasCenter(page, 0);
    await page.mouse.move(centre.x, centre.y);
    await page.mouse.down();
    await page.mouse.move(centre.x + 25, centre.y + 15, { steps: 3 });
    await page.mouse.up();
    const committed = await page.evaluate(() => ({ ...viewports[0].overrideWindow }));
    const speed = Math.max(0.5, Math.abs(beforeWindow.width) / 200);
    assert.equal(committed.center, Math.round((beforeWindow.center - 15 * speed) * 100) / 100);
    assert.equal(committed.width, Math.round((beforeWindow.width + 25 * speed) * 100) / 100);
    assert.ok((await log(page)).some(entry => entry.dir === "out" && entry.m.kind === "window"
      && entry.m.viewport === 0 && entry.m.centre === committed.center && entry.m.width === committed.width),
    "the committed window reaches the volume worker");
    await pollRemote(async () => (await planeFingerprint(page, 0)) !== beforePixels,
      "the remote MPR canvas displays the changed window");
    const afterPixels = receipts && await planeFingerprint(page, 0);
    assert.equal(await page.evaluate(() => viewports[0].remoteDisplayed), true,
      "ordinary plane W/L preserves the remote owner");
    assert.equal((await state(page, 0)).residency, acquired.residency);
    await viewerAction(page.locator("#tool-scroll"), "click");
    assert.equal(await activeTool(), "tool-scroll");
    const scrub = page.locator("#scrub");
    assert.equal(await scrub.getAttribute("max"), "3", "the scrubber follows the visible acquired plane axis");
    const scrubBox = await scrub.boundingBox();
    assert.ok(scrubBox, "the plane scrubber is visible");
    await page.mouse.click(scrubBox.x + scrubBox.width / 3, scrubBox.y + scrubBox.height / 2);
    await page.waitForFunction(() => viewports[0].mprShownSnap?.index === 1
      && document.getElementById("counter").textContent === "2 / 4 plane");
    const scrubProbe = await probeAt(page, 0, 0.02, 0.5);
    assert.equal(scrubProbe.value, 20, "the scrubber presents the previous physical plane");

    await mode(page, 0, "sagittal");
    await waitFacts(page, 0);
    const sagittal = await state(page, 0);
    assert.deepEqual([sagittal.facts.width, sagittal.facts.height], [32, 4]);
    assert.deepEqual([sagittal.facts.columnMm, sagittal.facts.rowMm], [2, 5]);
    if (receipts) {
      const sagittalPaint = await mprReceiptSample(page, channelName, "sagittal");
      receipts.settle({ acquired: acquiredPaint, sagittal: sagittalPaint,
        selectedProbe: { value: acquiredProbe.value, patientZ: acquiredProbe.patientZ }, scrubByte: scrubProbe.value,
        windowFingerprint: [beforePixels, afterPixels], devices: [...new Set(gpu)] });
    }
    if (expectedReslice) {
      assert.equal(sagittal.facts.resliceProvider, expectedReslice, "DICOMweb sagittal provider");
      await mode(page, 0, "oblique");
      await waitFacts(page, 0);
      await clearLog(page);
      const angle = remoteCell.locator(".mpr-angle-x");
      await angle.fill("30");
      await angle.press("Tab");
      const sent = await page.waitForFunction(() => window.__log.find(entry => entry.dir === "out"
        && entry.m.kind === "plane" && entry.m.mode === 4 && entry.m.horizontal === 30)?.m);
      await waitPlaneReport(page, await sent.jsonValue());
      const oblique = await state(page, 0);
      assert.equal(oblique.facts.resliceProvider, expectedReslice, "DICOMweb oblique provider");
      assert.equal(oblique.residency, acquired.residency);
      assert.ok(oblique.facts.absent > 0);
      assert.ok((await planePixels(page, 0)).distinct > 2, "the remote oblique plane paints samples");
      await mode(page, 0, "sagittal");
      await waitFacts(page, 0);
    }
    await choosePicker(page, page.locator('.cell[data-cell="0"] .mpr-blend-select'), "3");
    const thickness = page.locator('.cell[data-cell="0"] .mpr-thickness');
    await thickness.fill("3");
    await thickness.press("Tab");
    const gpuBind = (await log(page)).some(entry => entry.dir === "in" && entry.m.kind === "status" && entry.m.gpu === 1);
    if (gpuBind) {
      await page.waitForFunction(() => viewports[0].mprFacts?.sampleCount === 3);
      assert.equal(await page.evaluate(() => viewports[0].mprDrawnSlab), true,
        "the remote residency draws an average slab through the same worker");
    } else {
      await page.waitForFunction(() => viewports[0].mprThicknessMm === 0);
      assert.match(await statusText(page), /tier-c-unavailable/,
        "the remote CPU plane names its unavailable thick slab and keeps the plane");
    }
    await thickness.fill("0");
    await thickness.press("Tab");
    await page.waitForFunction(() => viewports[0].mprShownSnap?.thickness === 0);
    await mode(page, 0, "stack");
    assert.equal(await page.evaluate(() => viewports[0].dom.remoteWrap.hidden), false);
    assert.equal(await activeTool(), "tool-pan",
      "returning to the stack restores its own tool");
    assert.deepEqual(await stackPresentation(), heldStack,
      "returning to the stack retains the original camera, inversion and frame");

    await mode(page, 0, "coronal");
    await pollRemote(() => pending.size === 2, "retry requests are in flight");
    await mode(page, 0, "stack");
    hold = false;
    for (const release of pending.values()) release();
    pending.clear();
    await mode(page, 0, "coronal");
    await waitFacts(page, 0);
    assert.equal(await page.evaluate(() => viewports[0].dom.remoteWrap.hidden), true);
    assert.equal(requested.filter(uid => uid === selected).length, 1, "cancellation and retry reuse the displayed instance");

    for (const rejected of ["study", "series", "sop", "boundary"]) {
      await mode(page, 0, "stack");
      refusalCase = rejected;
      await mode(page, 0, "axial");
      await page.waitForFunction(() => viewports[0].mprMode === null, null, { timeout: 40000 });
      assert.equal(await page.evaluate(() => viewports[0].dom.remoteWrap.hidden), false,
        `${rejected} refusal preserves the displayed remote stack`);
      assert.equal(await page.evaluate(() => viewports[0].remoteDisplayed), true,
        `${rejected} refusal preserves the remote source`);
      assert.match(await statusText(page), rejected === "boundary" ? /parse/ : /remote-identity/,
        `${rejected} refusal is named`);
      refusalCase = "";
      await mode(page, 0, "acquired");
      await waitFacts(page, 0);
      const retried = await probeAt(page, 0, 0.02, 0.5);
      assert.equal(retried.value, 40, `${rejected} refusal leaves a valid physical-frame retry`);
    }
    assert.equal(requested.filter(uid => uid === selected).length, 1, "all refusal retries reuse the displayed snapshot");
    await mode(page, 0, "stack");
    const presetEntry = presetReceipt && await reachMprPreset(page, presetReceipt, "dicomweb");
    await viewerAction(page.locator("#mpr-preset"), "click");
    for (const cell of [0, 1, 2]) await waitFacts(page, cell);
    const preset = await page.evaluate(() => viewports.slice(0, 3).map(vp => ({
      shown: vp.dom.cell.getClientRects().length > 0, mode: vp.mprMode,
      residency: vp.mprResidency, cohort: vp.mprRemote?.cohort?.series,
    })));
    assert.ok(preset.every(cell => cell.shown), "the remote MPR preset opens three visible cells");
    assert.deepEqual(preset.map(cell => cell.mode), ["axial", "sagittal", "coronal"]);
    assert.equal(new Set(preset.map(cell => cell.residency)).size, 1, "the preset shares one remote residency");
    assert.equal(new Set(preset.map(cell => cell.cohort)).size, 1, "the preset shares one retrieval cohort");
    assert.equal(requested.filter(uid => uid === selected).length, 1, "the remote preset reuses the displayed snapshot");
    if (presetReceipt) {
      presetReceipt.settle(await observeMprPresetPaint(page, channelName, "dicomweb", presetEntry, gpu));
    }
    const secondary = await canvasCenter(page, 1);
    await page.mouse.click(secondary.x, secondary.y);
    assert.equal(await scrub.getAttribute("max"), "47", "the secondary sagittal plane exposes its own axis");
    assert.equal(await scrub.inputValue(), "24", "the scrubber names the secondary's presented centre");
    const secondaryScrub = await scrub.boundingBox();
    assert.ok(secondaryScrub, "the secondary plane scrubber is visible");
    await page.mouse.click(secondaryScrub.x + secondaryScrub.width / 4, secondaryScrub.y + secondaryScrub.height / 2);
    await page.waitForFunction(() => {
      const index = viewports[1].mprShownSnap?.index;
      return Number.isInteger(index) && index !== 24 && index === Number(document.getElementById("scrub").value);
    });
    assert.deepEqual(await stackPresentation(), heldStack, "secondary scrubbing preserves the acquired remote stack");
    assert.deepEqual(errors, []);
    await receipts?.finish();
    await betweenReceipts?.finish();
    await presetReceipt?.finish();
  } finally {
    releaseInventory?.();
    for (const release of pending.values()) release();
    await browser.close();
    await stopByPid(server.pid);
  }
}

async function observeReslicePrecision(url, chromium) {
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f129-precision-"));
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const centre = 23139.451171875;
    // Patient-grid row 23 at seven degrees crosses y=64.35308540383603.
    // The stored interpolation of 0 and 65535 rounds to the centre.
    for (let k = 0; k < 16; k += 1) {
      writeFileSync(join(folder, String(k).padStart(2, "0") + ".dcm"), mprSlice({
        uid: `${ASC}.${k + 1}`, series: ASC, number: "1", k, z: k,
        columns: 8, rows: 128, sampleAt: row => row <= 64 ? 0 : 65535,
        windowCenter: centre, windowFunction: "LINEAR_EXACT",
        fractional: { intercept: "0", width: "1" },
      }));
    }
    const page = await openPage(browser, url, { folder, seriesCount: 1 });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "coronal");
    await waitFacts(page, 0);
    await mode(page, 0, "oblique");
    await waitFacts(page, 0);
    const cell = page.locator('.cell[data-cell="0"]');
    const angle = cell.locator(".mpr-angle-x");
    const setAngle = async horizontal => {
      await clearLog(page);
      await angle.evaluate((input, value) => {
        input.valueAsNumber = value;
        input.dispatchEvent(new window.Event("change", { bubbles: true }));
      }, horizontal);
      const sent = await page.waitForFunction(value => window.__log.find(entry => entry.dir === "out"
        && entry.m.kind === "plane" && entry.m.mode === 4 && entry.m.horizontal === value)?.m,
      horizontal);
      await waitPlaneReport(page, await sent.jsonValue());
    };
    const setWindow = async width => {
      await clearLog(page);
      assert.equal(await page.evaluate(({ center, width }) => chooseWindow(viewports[0], {
        override: { center, width, fn: "LINEAR_EXACT", from: "manual" },
      }), { center: centre, width }), true);
      await waitVolumeStatus(page, "window", true);
    };
    const grey = () => page.evaluate(() => {
      const canvas = viewports[0].mprCanvas;
      const copy = document.createElement("canvas");
      copy.width = canvas.width;
      copy.height = canvas.height;
      const ctx = copy.getContext("2d");
      ctx.drawImage(canvas, 0, 0);
      const scale = Math.min(copy.width / 9, copy.height / 33);
      const x = Math.floor(copy.width / 2);
      const y = Math.floor(copy.height / 2 + scale * (23.5 - 16.5));
      return ctx.getImageData(x, y, 1, 1).data[0];
    });
    await setAngle(7);
    const held = await state(page, 0);
    assert.deepEqual([held.facts.width, held.facts.height, held.facts.resliceProvider], [9, 33, "cpu"]);
    await pollRemote(async () => Math.abs(await grey() - 128) <= 1, "CPU interpolation at the narrow window centre");
    await setWindow(1000);
    await setAngle(8);
    await setAngle(7);
    assert.equal((await state(page, 0)).facts.resliceProvider, "gpu");
    await setWindow(1);
    const narrow = await state(page, 0);
    assert.equal(narrow.residency, held.residency);
    assert.equal(narrow.facts.resliceProvider, "cpu");
    await pollRemote(async () => Math.abs(await grey() - 128) <= 1, "narrowing the held GPU plane reproduces the CPU byte");
    console.log("F-129: a steep oblique gradient uses the CPU result under a one-unit window");
  } finally {
    await browser.close();
    rmSync(folder, { recursive: true, force: true });
  }
}

async function replayOldResliceReply(page) {
  const before = await state(page, 0);
  await page.evaluate(() => {
    const original = window.volumeReply;
    window.volumeReply = function (reply, worker) {
      if (!window.__deliverOldReslice && reply.kind === "facts" && reply.ok
          && reply.viewport === 0 && reply.resliceProvider === "gpu") {
        window.__deliverOldReslice = () => {
          window.volumeReply = original;
          original.call(this, reply, worker);
          return reply.residencyId;
        };
        return;
      }
      return original.call(this, reply, worker);
    };
  });
  const angle = page.locator('.cell[data-cell="0"] .mpr-angle-x');
  await angle.fill("12");
  await angle.press("Tab");
  await page.waitForFunction(() => typeof window.__deliverOldReslice === "function");
  await pickSeries(page, 0, 2);
  if (await page.locator(sel(0)).inputValue() === "stack") await mode(page, 0, "coronal");
  await page.waitForFunction(prior => viewports[0].mprResidency > 0
    && viewports[0].mprResidency !== prior && viewports[0].mprFacts?.resliceProvider === "gpu",
  before.residency);
  const drawn = await state(page, 0);
  const bitmap = await planeFingerprint(page, 0);
  assert.equal(await page.evaluate(() => window.__deliverOldReslice()), before.residency);
  assert.deepEqual(await state(page, 0), drawn);
  assert.equal(await planeFingerprint(page, 0), bitmap);
}

async function observeFullResolutionReslice(url, chromium) {
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f129-reslice-"));
  try {
    writeFolder(folder, 48);
    for (const [tier, args, provider] of [
      ["A", GPU_ARGS, "gpu"],
      ["B", BETWEEN_WEBGL_ARGS, "cpu"],
      ["C", TIER_C_ARGS, "cpu"],
    ]) {
      const browser = await chromium.launch({ headless: true, args });
      try {
        const page = await openPage(browser, url, { folder });
        if (tier !== "C") {
          await page.route("**/volume-worker.js", async route => {
            const response = await route.fetch();
            const prefix = tier === "A" ? `(${betweenSlicesDeviceLossControl.toString()})();\n` : BETWEEN_WEBGL_WRAP;
            await route.fulfill({ response, body: prefix + await response.text() });
          });
        }
        await pickSeries(page, 0, 1);
        await mode(page, 0, "coronal");
        await waitFacts(page, 0, 45000);
        const bound = (await log(page)).find(entry => entry.dir === "in" && entry.m.gpu !== undefined)?.m;
        assert.equal(bound?.gpu, tier === "C" ? 0 : 1, `Tier ${tier} bound its presentation path`);
        assert.equal((await state(page, 0)).facts.resliceProvider, provider);
        await mode(page, 0, "oblique");
        await waitFacts(page, 0, 45000);
        const oblique = await state(page, 0);
        // Coronal base, zero rotation. 19 gaps of 48 mm and a centre
        // sample yield 913 rows at the one-mm in-plane sample spacing.
        assert.equal(oblique.facts.height, 913);
        assert.equal(oblique.facts.resliceProvider, provider);
        const bitmap = await planePixels(page, 0);
        assert.ok(bitmap.height < oblique.facts.height && bitmap.distinct > 2);
        await page.setViewportSize({ width: 1050, height: 780 });
        await page.waitForFunction(prior => viewports[0].mprCanvas.height !== prior, bitmap.height);
        assert.equal((await state(page, 0)).facts.height, 913);
        assert.equal((await state(page, 0)).facts.resliceProvider, provider);
        console.log(`F-129 Tier ${tier}: ${provider} reslice retained 913 source rows across a canvas resize`);
        if (tier === "A") {
          await replayOldResliceReply(page);
          const held = await state(page, 0);
          const replacement = page.waitForEvent("console", {
            predicate: message => message.text() === "[gpucount] fractional acquired surface on device 2",
          });
          await clearLog(page);
          await retireVolumeDevice(page);
          await page.evaluate(() => chooseWindow(viewports[0], {
            override: { center: 70, width: 410, fn: "LINEAR", from: "manual" },
          }));
          await Promise.all([waitVolumeStatus(page, "window", false), replacement]);
          await page.waitForFunction(() => viewports[0].mprFacts?.resliceProvider === "cpu");
          const recovered = await state(page, 0);
          assert.equal(recovered.residency, held.residency);
          assert.equal(recovered.facts.height, held.facts.height);
          assert.ok((await planePixels(page, 0)).distinct > 2);
        }
      } finally {
        await browser.close();
      }
    }
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

async function main() {
  const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  const equipped = process.env.OCELLI_F262_EQUIPPED === "1";
  if (hostedCpu !== undefined) assert(hostedCpu === "1" && runId && process.argv.length === 2,
    "hosted CPU MPR requires its bound named invocation");
  ensureVolumeModule();
  const { chromium } = await loadPlaywright();
  const pinnedViewer = (runId ? process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY : undefined)
    ?? process.env.F261_VIEWER_BINARY;
  let receiptRun;
  if (runId) {
    assert(pinnedViewer && process.argv.length === 2, "MPR receipt needs pinned release and the standing invocation");
    receiptRun = { runId, assets: JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) };
  }
  const binary = pinnedViewer ?? await ensureViewerBinary("release", true);
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f203-mpr-"));
  const server = await startViewer(binary);
  console.log(`viewer ${server.url} pid ${server.pid}`);
  try {
    if (process.argv.includes("--reslice-gpu")) {
      writeFolder(folder);
      await observeTier(server.url, chromium, folder, null, true);
      await observePlaneCamera(server.url, chromium, folder);
      await observeObliqueAngles(server.url, chromium, folder, "gpu");
      await observeRemoteMpr(binary, chromium, folder, false, null, "gpu");
      await observeFullResolutionReslice(server.url, chromium);
      await observeReslicePrecision(server.url, chromium);
      console.log("F-129: named and oblique GPU reslices drew through local Folder and DICOMweb");
      return;
    }
    const remoteResize = process.argv.includes("--between-slices-remote-resize-b");
    if (remoteResize || process.argv.includes("--between-slices-remote")) {
      writeFolder(folder);
      await observeRemoteMpr(binary, chromium, folder, remoteResize);
      return;
    }
    if (process.argv.includes("--between-slices-recover-a")) {
      await betweenSlicesGpuRecovery(server.url, chromium);
      return;
    }
    if (process.argv.includes("--fractional-capture-b")) {
      const output = mkdtempSync(join(tmpdir(), "ocelli-f258-fractional-capture-"));
      try {
        await betweenSlicesSpatialOrder(server.url, chromium, "B", output);
      } finally {
        rmSync(output, { recursive: true, force: true });
      }
      return;
    }
    const betweenTier = ["A", "B", "C"].find((tier) =>
      process.argv.includes(`--between-slices-${tier.toLowerCase()}`));
    await betweenSlicesSpatialOrder(server.url, chromium, betweenTier, null, receiptRun && { ...receiptRun, binary });
    if (betweenTier) return;
    writeFolder(folder);
    // The unarmed server answers the volume trap route 404 with the
    // test-arming error, the F-202 trap routes' fail-closed rule.
    const unarmed = await fetch(`${server.url}lib/volume-trap-probe/ocelli_wasm.js`);
    assert.equal(unarmed.status, 404, "the unarmed server answers the volume trap route 404");
    assert.equal(unarmed.headers.get("x-ocelli-error"), "test-arming", "the unarmed volume trap route named no test-arming error");

    await observeRemoteMpr(binary, chromium, folder, false, receiptRun, equipped ? "gpu" : null);
    console.log("AC15: DICOMweb staging, shared worker, spatial facts and retry asserted");
    await observePresetAndLayout(server.url, chromium, folder, receiptRun && { ...receiptRun, binary });
    console.log("AC18, AC9, D9 and the S1 commit row: all asserted");
    await observeRows(server.url, chromium, folder);
    console.log("D1, D2, D3, D4, D5, D6, D7 and the S1 drain rows: all asserted");
    await observeTier(server.url, chromium, folder, receiptRun && { ...receiptRun, binary }, equipped);
    await observePlaneCamera(server.url, chromium, folder);
    await observeObliqueAngles(server.url, chromium, folder, equipped ? "gpu" : null);
    console.log("the angle row: all asserted");
    await observeFocusAndMarks(server.url, chromium, folder);
    console.log("the focus and marks row: all asserted");
    await observeInterpHide(server.url, chromium, folder);
    console.log("the F-246 interpolation hide row: all asserted");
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
