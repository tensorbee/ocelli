/* global volumeViewportSeries, remoteOwnerAt */
// F-253 slice 5. The slab controls' browser case: the page's Thickness and
// Blend controls, the plane-or-slab selection, the batching, the reply
// discard, the drawn-state restore, the trap resume, and the surface
// behaviours slice 4's review listed, end to end in the browser. The
// canvas paths are host-tested, so these rows prove the page and the
// worker wiring, the plan's Slice 5.
//
//   TC  the tier C headless row set, AC10 and AC11: with WebGPU disabled
//       the thickness above 0 refuses tier-c-unavailable by name and the
//       plane stays, the controls show in every MPR mode and hide in
//       stack, the thickness commits on change, no slab message ever
//       carries thickness 0, and thickness 0 draws F-203's plane again,
//       byte for byte. Every blend refuses: MIP, MinIP and Average ride
//       their own thickness commit and refuse by name, AC11's every
//       blend, review S8.
//   P   f-253-primary, AC1 and AC2's browser half: the facts reply's
//       maximum reaches the input's max and the readout, one thickness
//       commit sends one slab message, the slabFacts reply names the hand
//       count and step, and each blend change rides one repeated slab
//       message and redraws the hand bytes, PS3.3 C.11.2.1.2.1.
//   S   f-253-surface, AC15, AC9 and AC22: composite at count 3 on the
//       anisotropic sagittal is byte-identical to the plane at thickness
//       0, one bind across thickness 0, above 0 and 0, the resize on the
//       row holding the surface reports the held slab, and the window
//       change on a slab cell reaches the plane drawn at thickness 0 at a
//       byte unlike the clear colour, slice 4 review pass 1's D1, review
//       S2 and S3.
//   U   f-253-reuse, AC15's worker half, review S5: thickness toggled 0
//       and 10 mm more times than the worker's row capacity, and no
//       slab-capacity refusal ever answers, the registered slab row
//       reused on the worker side.
//   R   f-253-refusal-retry, AC14, AC21 and obligation 2: a past-end
//       index refuses slab-incomplete carrying the requested frame's
//       maximum 0.0 with the drawn record beside it, the canvas keeps the
//       held slab, the page restores the drawn still index, a thickness
//       above the maximum goes out as typed and never clamped, and a
//       valid retry draws a new picture.
//   B   the probe on a slab cell, AC20: at thickness 0 the probe reads
//       F-203's modality value, and on the held slab it refuses
//       slab-probe by name and the cross readout names it.
//   O   f-253-ownership, AC17's browser half: a slab reply from a
//       generation the page left is discarded, the stack return is clean
//       and the cell re-enters drawing again. The pending request is held
//       in the page's Worker wrapper, so the reply's arrival after the
//       leave is deterministic, review D2.
//   X   the oblique slab leaving the volume, AC21's drawn half: the
//       0-degree oblique over the coronal base at a held thickness draws
//       byte 0 at the hand-chosen absent corner pixel, where a stored-0
//       draw would read 32.
//   C   the linked cursor on a slab cell, the sprint merge review's D1
//       ruling: the slab sits at index 8, not the entry plane's 6, the
//       worker's cursor answer for the slab cell names the slab's centre
//       plane stamp at 8, and the slab cell draws the target, review S4.
//   T   f-253-trap, AC19: after an armed trap, the respawn's first
//       request is the held slab at the held thickness and blend, the
//       blend MIP set before the trap, so a trap that dropped it is red,
//       review S6, and the controls agree.
//   W   the DICOMweb cell, AC24: the MPR entry refuses by name, the slab
//       controls stay hidden, and no volume message is ever sent.
//   V   f-253-plane-restore, S1 of slice 5 review pass 3: a refused plane
//       restores the drawn state the way a refused slab does. The wrapper
//       holds the plane request the scroll from 6 sent and answers it with
//       the plane-out-of-range refusal the worker names at a past-end
//       index, by name and code, so the page's index returns to the drawn
//       snapshot's plane and the drawn picture stays, and the retry after
//       the refusal draws.
//   N   f-253-snapshot-restore, the lead ruling after slice 5 review
//       pass 4: the property is the test. A refusal from each control in
//       turn, the thickness, the blend, the scroll, the mode and the two
//       oblique angles, the review's three cases among them, and after
//       each refusal every control value and the cell's state equal the
//       drawn snapshot of what the canvas shows, the held picture
//       unchanged.
//   Q   f-253-superseded-refusal, D1 of slice 5 review pass 5: a refusal
//       of a request the cell already superseded never restores, so the
//       drawn 20 behind a refused 60 leaves the readout, the field and the
//       state on 20, and the next scroll sends 20.
//   A   f-253-acquired-restore, D2 of slice 5 review pass 5: a refused
//       acquired scroll and a refused switch away from acquired return the
//       stack image the acquired plane showed.
//   Z   f-253-turn-restore, D3 of slice 5 review pass 5: a refused mode
//       switch, once or twice before the reply, puts the reader's planar
//       turn back on the drawn plane.
//
// Every wait in this file waits on something observable, review S1 and
// the lead ruling after slice 5 review pass 1: a reply matched by its
// request's id, a presented event with the expected thickness, a control
// state, or a canvas byte polled until the hand value or a deadline.
// There is no fixed sleep.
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
// chooseWindow, viewports among them, are not repeated here. MessageEvent
// is the init script's own: row V's held plane refusal is dispatched as
// one, so the page's onmessage handler receives it like a real reply.
/* global volumeWorker, setLayout, setTool, volumeThicknessCommit, volumeFlush, volumeStagedPosition, OffscreenCanvas, requestAnimationFrame, MessageEvent */

import { viewerAction } from "./viewer-tool.mjs";
import { choosePicker } from "./select-picker.mjs";
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "node:net";
import { spawnSync } from "node:child_process";

import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { startSyntheticDicomweb } from "./dicomweb.mjs";
// The launch args and the worker-realm adapter counter are the shared
// module's, review N1 of F-253 slice 5 pass 1, so the two suites' values
// cannot drift.
import { GPU_ARGS, GPU_COUNT_WRAP, TIER_C_ARGS } from "./gpu_env.mjs";
import { createSlabReceipts } from "./slab-case-receipts.mjs";
import { createRemoteSlabReceipt } from "./remote-slab-case-receipts.mjs";

const REPO = fileURLToPath(new URL("../../../../", import.meta.url));
const STUDY = "2.25.2031200";
const SLAB = "2.25.2031201";
const SLICES = 12;
const STILL = 6;
const MAX_MM = 50.0;
const COMPOSITE_BYTE = 51;
const MIP_BYTE = 224;
const MINIP_BYTE = 32;
const AVERAGE_BYTE = 102;
// The stored 0's display byte under 150/400 LINEAR, the same number the
// MinIP reduction reads on this fixture: y = 31.9549, byte 32,
// PS3.3 C.11.2.1.2.1.
const ZERO_BYTE = 32;
// The DICOMweb row's synthetic upstream identities, AC24. The instance is
// one 4 by 4 mono frame the upstream serves, no patient attributes.
const REMOTE_STUDY = "2.25.2031300";
const REMOTE_SERIES = "2.25.2031301";
const REMOTE_INSTANCE = "2.25.2031302";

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
 * 0, 30 and 300 at k - 1, k and k + 1 around the still index 6. The
 * optional `seriesUid`, `frameOfReference` and `value` fields stage the
 * ownership row's second series, whose six slices all store 30.
 */
function slabSlice({ uid, k, seriesUid = SLAB, frameOfReference = "2.25.2031203", value, encodeUid = text }) {
  const sopClass = "1.2.840.10008.5.1.4.1.1.2";
  const columns = 48;
  const rows = 32;
  const stored = value ?? (k === STILL - 1 ? 0 : k === STILL ? 30 : k === STILL + 1 ? 300 : 0);
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", encodeUid(sopClass)),
    shortEl(0x0002, 0x0003, "UI", encodeUid(uid)),
    shortEl(0x0002, 0x0010, "UI", encodeUid("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", encodeUid("2.25.203")),
  ]);
  const groupLength = Buffer.alloc(4);
  groupLength.writeUInt32LE(meta.length);
  // Slope 1 and intercept 0, so the stored value is the modality value
  // the hand bytes read, PS3.3 C.7.6.2.1-1.
  const pixels = Buffer.alloc(columns * rows * 2);
  for (let at = 0; at < columns * rows; at += 1) {
    pixels.writeUInt16LE(stored, at * 2);
  }
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    shortEl(0x0008, 0x0016, "UI", encodeUid(sopClass)),
    shortEl(0x0008, 0x0018, "UI", encodeUid(uid)),
    shortEl(0x0008, 0x0060, "CS", text("CT")),
    shortEl(0x0020, 0x000d, "UI", encodeUid(STUDY)),
    shortEl(0x0020, 0x000e, "UI", encodeUid(seriesUid)),
    shortEl(0x0020, 0x0011, "IS", text("1")),
    shortEl(0x0020, 0x0013, "IS", text(String(k + 1))),
    // PS3.3 C.7.6.2.1-1: the slices of one volume share one Frame of
    // Reference UID, which the volume route refuses without.
    shortEl(0x0020, 0x0052, "UI", encodeUid(frameOfReference)),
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

/**
 * The ownership row's two-series folder: the fixture series first, then a
 * second six-slice series whose every slice stores 30, a different Series
 * Instance UID and Frame of Reference UID, so the series replace is a real
 * replace. The axial plane of the second series at its centre index 3 has
 * the reach min(3, 5 - 3) = 2 and the 5.0 mm step, so its maximum is
 * 2 * 2 * 5.0 = 20.0 mm, PS3.3 C.7.6.2 Table C.7-10, where the first
 * series' record names the 50.0 mm maximum.
 */
const SECOND_SERIES = "2.25.2031211";

function writeTwoSeries(folder) {
  writeFolder(folder);
  for (let k = 0; k < 6; k += 1) {
    writeFileSync(join(folder, `t-${String(k).padStart(2, "0")}.dcm`),
      slabSlice({ uid: `${SECOND_SERIES}.${k + 1}`, k, seriesUid: SECOND_SERIES,
        frameOfReference: "2.25.2031213", value: 30 }));
  }
}

/**
 * The DICOMweb row's one remote instance, AC24: a 4 by 4 MONOCHROME2
 * frame, explicit VR little endian, slope 1, intercept 0, window centre
 * 150 width 400 LINEAR, the study and series the upstream serves, the
 * shape dicomweb.mjs's own Part 10 builder stages. The UI VRs pad with
 * one NULL, PS3.5 6.2, which the route's identity check requires, and the
 * Study, Series and SOP Instance UIDs are required, the route's
 * validation proving them before the Display button enables. No patient
 * attributes.
 */
function ui(value) {
  const padded = value.length % 2 === 0 ? value : `${value}\0`;
  return Buffer.from(padded, "ascii");
}

function remoteInstance() {
  const sopClass = "1.2.840.10008.5.1.4.1.1.7";
  const pixels = Buffer.alloc(2 * 2 * 2);
  for (let at = 0; at < 2 * 2; at += 1) pixels.writeUInt16LE(30, at * 2);
  const meta = Buffer.concat([
    shortEl(0x0002, 0x0002, "UI", ui(sopClass)),
    shortEl(0x0002, 0x0003, "UI", ui(REMOTE_INSTANCE)),
    shortEl(0x0002, 0x0010, "UI", ui("1.2.840.10008.1.2.1")),
  ]);
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    shortEl(0x0008, 0x0016, "UI", ui(sopClass)),
    shortEl(0x0008, 0x0018, "UI", ui(REMOTE_INSTANCE)),
    shortEl(0x0008, 0x0060, "CS", text("OT")),
    shortEl(0x0020, 0x000d, "UI", ui(REMOTE_STUDY)),
    shortEl(0x0020, 0x000e, "UI", ui(REMOTE_SERIES)),
    shortEl(0x0028, 0x0002, "US", u16(1)),
    shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2")),
    shortEl(0x0028, 0x0010, "US", u16(2)),
    shortEl(0x0028, 0x0011, "US", u16(2)),
    shortEl(0x0028, 0x0100, "US", u16(16)),
    shortEl(0x0028, 0x0101, "US", u16(16)),
    shortEl(0x0028, 0x0102, "US", u16(15)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
    longEl(0x7fe0, 0x0010, "OW", pixels),
  ]);
}

/** One free loopback port, the DICOMweb row's pinned viewer port, whose
 * origin the upstream's CORS answer must name before it starts. */
function freePort() {
  return new Promise((resolve, reject) => {
    const server = createServer();
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const port = server.address().port;
      server.close(() => resolve(port));
    });
  });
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
// frame counter the drain rows read, mpr.mjs's own instrumentation. The
// same wrapper can hold the page's outgoing slab messages, review D2's
// request interception: with `__holdSlab` set, a slab message is logged
// and kept instead of posted, and `__releaseHeldSlabs` posts the held
// ones later, so a reply's arrival after a generation bump is
// deterministic rather than a race. With `__refusePlane` set to an index,
// a plane message at that index is logged and kept too, and the wrapper
// itself answers it with the plane-out-of-range refusal the worker names
// at a past-end index, row V's own deterministic refusal.
const INSTRUMENT = () => {
  window.__log = [];
  window.__frames = 0;
  window.__holdSlab = false;
  window.__heldSlabs = [];
  window.__refusePlane = null;
  // The in-order refusal, slice 5 review pass 6's hook: a plane at this
  // index is refused only after every earlier plane or slab request has
  // its reply, the order the real worker keeps, so a refusal of the
  // newest request lands after the reply of a request sent before it.
  // The check runs when the refused request goes out and on every reply
  // that arrives, never on a timer.
  window.__refuseInOrder = null;
  // The held refusal: a plane at this index is answered with a refusal
  // only when the test releases it, so a reader action can land while the
  // request is pending, the lead's correction after slice 5 review pass 6.
  window.__refuseHeld = null;
  const heldRefusals = [];
  window.__releaseRefusals = () => {
    for (const [worker, reply] of heldRefusals.splice(0)) {
      worker.dispatchEvent(new MessageEvent("message", { data: reply }));
    }
  };
  const pendingInOrder = [];
  const answered = (id) => window.__log.some((entry) => entry.dir === "in"
    && entry.m && entry.m.id === id);
  const flushInOrder = () => {
    for (let at = pendingInOrder.length - 1; at >= 0; at -= 1) {
      const [worker, reply, earlier] = pendingInOrder[at];
      if (!earlier.every(answered)) continue;
      pendingInOrder.splice(at, 1);
      setTimeout(() => {
        worker.dispatchEvent(new MessageEvent("message", { data: reply }));
      }, 0);
    }
  };
  window.__releaseHeldSlabs = () => {
    window.__holdSlab = false;
    const held = window.__heldSlabs;
    window.__heldSlabs = [];
    for (const [worker, message, transfer] of held) worker.postMessage(message, transfer);
  };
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
        this.addEventListener("message", (e) => {
          window.__log.push({ dir: "in", f: window.__frames, m: summarize(e.data) });
          flushInOrder();
        });
      }
    }
    postMessage(m, t) {
      if (this.__url.includes("volume")) {
        window.__log.push({ dir: "out", f: window.__frames, m: summarize(m) });
        if (window.__holdSlab && m && typeof m === "object" && m.kind === "slab") {
          window.__heldSlabs.push([this, m, t]);
          return;
        }
        if (window.__refusePlane !== null && m && typeof m === "object"
          && m.kind === "plane" && m.index === window.__refusePlane) {
          // The held plane request's refusal, the reply shape the worker's
          // own refusal answers with, dispatched on the task after the
          // send the way a real reply arrives, never inside the send.
          const reply = { kind: "status", ok: false, id: m.id,
            name: "plane-out-of-range", code: 26,
            residencyId: viewports[m.viewport].mprResidency,
            viewport: m.viewport, generation: m.generation };
          setTimeout(() => {
            this.dispatchEvent(new MessageEvent("message", { data: reply }));
          }, 0);
          return;
        }
        if (window.__refuseInOrder !== null && m && typeof m === "object"
          && m.kind === "plane" && m.index === window.__refuseInOrder) {
          const reply = { kind: "status", ok: false, id: m.id,
            name: "plane-out-of-range", code: 26,
            residencyId: viewports[m.viewport].mprResidency,
            viewport: m.viewport, generation: m.generation };
          const earlier = window.__log.filter((entry) => entry.dir === "out"
            && (entry.m.kind === "plane" || entry.m.kind === "slab")
            && entry.m.id < m.id).map((entry) => entry.m.id);
          pendingInOrder.push([this, reply, earlier]);
          flushInOrder();
          return;
        }
        if (window.__refuseHeld !== null && m && typeof m === "object"
          && m.kind === "plane" && m.index === window.__refuseHeld) {
          heldRefusals.push([this, { kind: "status", ok: false, id: m.id,
            name: "plane-out-of-range", code: 26,
            residencyId: viewports[m.viewport].mprResidency,
            viewport: m.viewport, generation: m.generation }]);
          return;
        }
      }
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
  const seriesCount = options.seriesCount ?? 1;
  await page.waitForFunction((n) => (document.getElementById("status").textContent || "")
    .startsWith(`${n} series.`), seriesCount);
  // The series list the pickers click, the state pickSeries needs, never
  // a sleep, review S1.
  await page.waitForFunction(() => document.querySelectorAll("#series-list button").length > 0);
  return page;
}

const WEBGL_ARGS = ["--use-gl=angle", "--use-angle=metal", "--ignore-gpu-blocklist"];

// Disable WebGPU in the production worker before it resolves its tier.
// Observe the selected adapter and real canvas binds without supplying a
// substitute renderer or changing the worker's messages.
async function countWebGlBinds(page, cells, receipt = null) {
  const observed = new Map(), devices = [];
  if (receipt) page.on("console", message => {
    const line = message.text();
    if (line.startsWith("[slab-tier-b] ")) devices.push(line.slice("[slab-tier-b] ".length));
  });
  const binding = page.waitForEvent("console", {
    predicate: (message) => {
      const match = /^\[slab-webgl\] (\d+) ([ABC]) ([01])$/.exec(message.text());
      if (!match) return false;
      observed.set(Number(match[1]), [match[2], Number(match[3])]);
      return cells.every((cell) => observed.has(cell));
    },
  }).then(() => {
    for (const cell of cells) {
      assert.deepEqual(observed.get(cell), ["B", 1], `cell ${cell} binds a resolved WebGL2 adapter`);
    }
    return cells.map(viewport => {
      const [tier, gpu] = observed.get(viewport);
      return { viewport, tier, gpu };
    });
  });
  void binding.catch(() => {});
  await page.route("**/volume-worker.js", async (route) => {
    const response = await route.fetch();
    const body = await response.text();
    const observe = `
      Object.defineProperty(self.navigator, "gpu", { value: undefined });
      const send = self.postMessage;
      self.postMessage = function observeBind(message, ...args) {
        const result = send.call(this, message, ...args);
        if (message.kind === "status" && message.ok && typeof message.gpu === "number") {
          import("/lib/ocelli-volume/ocelli_wasm.js").then(async (wasm) => {
            const tier = await wasm.resolvedTier();
            console.log("[slab-webgl] " + message.viewport + " " + tier + " " + message.gpu);
          });
        }
        return result;
      };
    `;
    const inspectHardware = receipt ? `
      console.log("[slab-tier-b] WebGPU disabled " + (typeof self.navigator.gpu === "undefined"));
      const getContext = self.OffscreenCanvas.prototype.getContext;
      self.OffscreenCanvas.prototype.getContext = function (kind, ...args) {
        const context = getContext.call(this, kind, ...args);
        if (kind === "webgl2" && context) {
          const debug = context.getExtension("WEBGL_debug_renderer_info");
          if (debug) console.log("[slab-tier-b] WebGL2 " + context.getParameter(debug.UNMASKED_RENDERER_WEBGL));
        }
        return context;
      };
    ` : "";
    const providerProbe = receipt?.workerSource(body, "B") ?? "";
    await route.fulfill({ response, body: observe + inspectHardware + providerProbe + body });
  });
  return { binding, devices };
}

/** The GPU counter's route and console collection, installed before the
 * first MPR entry, the volume module loading on the first bind. */
async function countGpu(page, receipt = null, tier = undefined) {
  const gpuLines = [];
  page.on("console", (message) => {
    const line = message.text();
    if (line.startsWith("[gpucount]")) gpuLines.push(line.slice("[gpucount] ".length));
  });
  await page.route("**/volume-worker.js", async (route) => {
    const response = await route.fetch();
    const body = await response.text();
    const probe = receipt?.workerSource(body, tier) ?? "";
    await route.fulfill({ response, body: GPU_COUNT_WRAP + probe + body });
  });
  return gpuLines;
}

const sel = (cell) => `.cell[data-cell="${cell}"] .mpr-select`;
async function mode(page, cell, m) {
  await choosePicker(page, page.locator(sel(cell)), m);
}
/** Pick the series in the cell: `n` is the list's own number, and
 * `images`, when given, narrows the list's two same-numbered series of
 * the ownership row's two-series folder by their image counts. */
async function pickSeries(page, cell, n, images) {
  const box = await page.locator(`.cell[data-cell="${cell}"]`).boundingBox();
  await page.mouse.click(box.x + 5, box.y + 5);
  const wanted = images === undefined
    ? page.locator("#series-list button", { hasText: `#${n}` })
    : page.locator("#series-list button", { hasText: `${images} images` });
  await wanted.first().click();
  // The stack draw the cell's own picture is, the observable the click
  // produces, never a sleep, review S1.
  await page.waitForFunction((c) => Boolean(viewports[c] && viewports[c].paintedImage), cell,
    { timeout: 30000 });
}

/** The thickness control's commit: fill the field, then Tab commits on change. */
async function setThickness(page, cell, value) {
  const input = page.locator(`.cell[data-cell="${cell}"] .mpr-thickness`);
  await input.fill(String(value));
  await input.press("Tab");
}
async function setBlend(page, cell, value) {
  await choosePicker(page, page.locator(`.cell[data-cell="${cell}"] .mpr-blend-select`), value);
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

/** The oblique angle control's commit: fill the field, then Tab commits on
 * change, the thickness control's own shape. */
async function setAngle(page, cell, which, value) {
  const input = page.locator(`.cell[data-cell="${cell}"] .mpr-angle-${which}`);
  await input.fill(String(value));
  await input.press("Tab");
}

/** The property the lead ruling after slice 5 review pass 4 states, read
 * in the page: every control value and the cell's state equal the drawn
 * snapshot of what the canvas shows. Returns the list of mismatches, the
 * empty list the pass. */
const snapshotMismatches = (page, cell) => page.evaluate((c) => {
  const vp = viewports[c];
  const snap = vp.mprShownSnap;
  const words = {
    mode: vp.mprMode, index: vp.mprIndex,
    horizontal: vp.mprHorizontal, vertical: vp.mprVertical,
    thickness: vp.mprThicknessMm, blend: vp.mprBlend,
  };
  const controls = {
    mode: vp.dom.mprSelect.value,
    index: null,
    horizontal: vp.dom.mprAngleX.value,
    vertical: vp.dom.mprAngleY.value,
    thickness: vp.dom.mprThickness.value,
    blend: vp.dom.mprBlendSelect.value,
  };
  const bad = [];
  const word = (value) => (typeof value === "number" ? String(value) : value);
  for (const [name, value] of Object.entries(words)) {
    if (snap[name] !== value) {
      bad.push(`state ${name} is ${String(value)}, snapshot ${String(snap[name])}`);
    }
    if (controls[name] !== null && controls[name] !== word(snap[name])) {
      bad.push(`control ${name} shows ${controls[name]}, snapshot ${String(snap[name])}`);
    }
  }
  if (snap.slab !== vp.mprDrawnSlab) {
    bad.push(`held slab is ${String(vp.mprDrawnSlab)}, snapshot ${String(snap.slab)}`);
  }
  return bad;
}, cell);

async function waitFacts(page, cell, timeout = 30000) {
  await page.waitForFunction((c) => {
    const vp = viewports[c];
    return Boolean(vp && vp.mprFacts && vp.mprWindow && vp.mprResidency > 0);
  }, cell, { timeout });
}
async function waitOut(page, kind, timeout = 20000) {
  await page.waitForFunction((k) => window.__log.some((entry) => entry.dir === "out"
    && entry.m.kind === k), kind, { timeout });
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

/** Wait for the cell's canvas bitmap to settle at the fitted plane rect:
 * the worker owns the canvas, so the fit resize lands with a redraw after
 * the first draw, and a fingerprint or extent captured before the settle
 * races the resize, the bitmap's extent prefix alone then breaking the
 * comparison. The fitted rect is the facts' millimetre box scaled by
 * min(cell / mm box), the fit arithmetic mpr.mjs's tier row states, at
 * the suite's deviceScaleFactor 1. */
async function waitPlaneSettled(page, cell, timeout = 10000) {
  await page.waitForFunction((c) => {
    const vp = viewports[c];
    if (!vp || !vp.mprFacts || !vp.mprCanvas || !vp.dom.cell) return false;
    const box = vp.dom.cell.getBoundingClientRect();
    const mmWidth = vp.mprFacts.width * vp.mprFacts.columnMm;
    const mmHeight = vp.mprFacts.height * vp.mprFacts.rowMm;
    if (!mmWidth || !mmHeight || !box.width || !box.height) return false;
    const scale = Math.min(box.width / mmWidth, box.height / mmHeight);
    const canvas = vp.mprCanvas;
    const near = (value, want) => Math.abs(value - want) < 1.5;
    return near(canvas.width, mmWidth * scale)
      && near(canvas.height, mmHeight * scale);
  }, cell, { timeout });
}

/** Wait for a stack control state on the cell, the labels' hidden flags
 * among them, the settle the mode rows read, never a sleep, review S1. */
async function waitWords(page, cell, want, timeout = 20000) {
  const wanted = Object.entries(want);
  await page.waitForFunction(([c, fields]) => {
    const vp = viewports[c];
    if (!vp) return false;
    const words = {
      thicknessHidden: vp.dom.mprThickness.closest("label").hidden,
      blendHidden: vp.dom.mprBlendSelect.closest("label").hidden,
    };
    return fields.every(([name, value]) => words[name] === value);
  }, [cell, wanted], { timeout });
}

/** Poll the cell's canvas red bytes at the points until they all equal
 * the hand values or the deadline passes, review S1's byte poll. `want`
 * is one byte for every point or one byte per point. The caller asserts
 * on what comes back, so a deadline expiry is red with the last bytes in
 * the message. */
async function pollBytes(page, cell, points, want, deadline = 10000) {
  const wanted = Array.isArray(want) ? want : points.map(() => want);
  const end = Date.now() + deadline;
  let bytes = await bytesAt(page, cell, points);
  while (!bytes.every((b, at) => b === wanted[at]) && Date.now() < end) {
    await page.waitForTimeout(150);
    bytes = await bytesAt(page, cell, points);
  }
  return bytes;
}

/** Poll the cell's canvas fingerprint until it equals the wanted one or
 * the deadline passes, the redraw the comparison needs proven, review
 * S1's byte poll over the whole bitmap. */
async function pollFingerprint(page, cell, want, deadline = 10000) {
  const end = Date.now() + deadline;
  let fp = await fingerprint(page, cell);
  while (fp !== want && Date.now() < end) {
    await page.waitForTimeout(150);
    fp = await fingerprint(page, cell);
  }
  return fp;
}

/** Poll the cell's canvas fingerprint until it differs from the wanted one
 * or the deadline passes, pollFingerprint's shape for a changed picture,
 * review pass 4's N1: the presented event can arrive before the bitmap
 * reaches the canvas, so a single read after waitPresented can race the
 * draw and go red without a defect. */
async function pollFingerprintAway(page, cell, want, deadline = 10000) {
  const end = Date.now() + deadline;
  let fp = await fingerprint(page, cell);
  while (fp === want && Date.now() < end) {
    await page.waitForTimeout(150);
    fp = await fingerprint(page, cell);
  }
  return fp;
}

/** Wait for any reply matched by the request's id, ok or refused, returning
 * it, for the late-reply rows whose claim is the page's discard of
 * whatever came back, never a sleep. */
async function waitAnyReply(page, id, timeout = 30000) {
  await page.waitForFunction((i) => window.__log.some((entry) => entry.dir === "in"
    && entry.m.id === i
    && (entry.m.ok === true || entry.m.ok === false)), id, { timeout });
  const replies = (await log(page)).filter((entry) => entry.dir === "in"
    && entry.m.id === id
    && (entry.m.ok === true || entry.m.ok === false));
  return replies[replies.length - 1].m;
}

const outSlabs = async (page) => (await log(page))
  .filter((entry) => entry.dir === "out" && entry.m.kind === "slab")
  .map((entry) => entry.m);
const outRequests = async (page) => (await log(page))
  .filter((entry) => entry.dir === "out" && (entry.m.kind === "plane" || entry.m.kind === "slab"))
  .map((entry) => entry.m);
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

/**
 * The tier C row set, AC10 and AC11, over a Chromium whose worker realm
 * has no WebGPU: the thickness above 0 refuses tier-c-unavailable by
 * name and the plane stays, the controls show in every MPR mode and hide
 * in stack, no slab message ever carries thickness 0, and thickness 0
 * draws F-203's plane again byte for byte. The row keys its tier on the
 * counted adapter results, mpr.mjs's tier row rule, so a realm that
 * resolved an adapter here is red instead of silently untested.
 */
async function observedSlab(page, request = null, remoteIdentity = null) {
  const sampled = await page.waitForFunction(({ seriesKey, request, remoteIdentity }) => {
    const vp = viewports[0], shown = vp?.mprShownSnap, canvas = vp?.mprCanvas;
    const local = Boolean(vp && !vp.remoteDisplayed && !vp.mprRemote &&
      vp.seriesKey === seriesKey && vp.mprSeriesKey === seriesKey && seriesByKey.has(seriesKey));
    const visible = Boolean(canvas?.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }));
    const source = remoteIdentity && vp && remoteOwnerAt(vp);
    const remote = source && vp.mprRemote;
    const cohort = remote?.cohort;
    const identity = source && [source.identity.studyUid, source.identity.seriesUid, source.identity.instanceUid];
    const matches = remoteIdentity && identity && identity.every((word, index) => word === remoteIdentity[index]);
    const ready = Boolean(vp?.remoteDisplayed && source?.publishedFrame === 0 && !source.frameFailed &&
      remote?.shown && cohort?.ready && cohort.cells.get(vp) === vp.mprGeneration);
    const sourceMatches = Boolean(remote?.source === source?.volumeSource && cohort?.source === remote?.source);
    if (!(remoteIdentity ? matches && ready && sourceMatches : local) || !visible || !vp.mprResidency || !Number.isSafeInteger(shown?.seq) ||
      shown.seq > vp.mprSendSeq || vp.mprPlaneDirty || vp.mprResizeDirty) return false;
    const owner = { viewport: vp.cell, generation: vp.mprGeneration, series: volumeViewportSeries(vp), residency: vp.mprResidency };
    const publication = { local, visible, mode: shown.mode, index: shown.index, thickness: shown.thickness,
      slab: shown.slab, gpu: vp.mprGpu };
    // The refused request advances the send sequence while the unchanged plane
    // keeps its accepted sequence and pixels. A positive slab must advance both.
    if (request === null) return !shown.slab && shown.thickness === 0 && { owner, publication, acceptedSeq: shown.seq };
    if (shown.seq !== vp.mprSendSeq || !shown.slab || shown.blend !== request.blend || shown.thickness !== request.thicknessMm ||
      vp.mprPublicationReplyId !== request.id || owner.generation !== request.generation ||
      owner.series !== request.series || owner.viewport !== request.viewport) return false;
    const sent = window.__log.findIndex(entry => entry.dir === "out" && entry.m.id === request.id && entry.m.kind === "slab");
    const event = sent < 0 ? null : window.__log.slice(sent + 1).flatMap(entry => entry.dir === "in" &&
      entry.m.kind === "events" ? entry.m.events : []).find(event => event.kind === "presented" &&
      event.viewport === owner.viewport && event.residency === owner.residency && event.mode === request.mode &&
      event.index === request.index && event.slabThickness === request.thicknessMm);
    if (!event) return false;
    return {
      owner, publication: { ...publication, blend: shown.blend, replyId: vp.mprPublicationReplyId },
      ...(remoteIdentity ? { remote: { identity, ownership: [source.spawn, source.epoch, source.loadToken],
        ready, sourceMatches, selectedStagedIndex: cohort.selectedIndex } } : {}),
      event: { viewport: event.viewport, residency: event.residency, mode: event.mode,
        index: event.index, slabThickness: event.slabThickness },
    };
  }, { seriesKey: `uid:${SLAB}`, request, remoteIdentity }, { timeout: 6000 }).catch(async error => {
    const snapshot = await page.evaluate(() => {
      const vp = viewports[0], canvas = vp?.mprCanvas;
      return { seriesKey: vp?.seriesKey, volumeSeriesKey: vp?.mprSeriesKey, remote: Boolean(vp?.mprRemote),
        remoteDisplayed: Boolean(vp?.remoteDisplayed), residency: vp?.mprResidency, seq: vp?.mprSendSeq,
        planeDirty: vp?.mprPlaneDirty, resizeDirty: vp?.mprResizeDirty, shown: vp?.mprShownSnap,
        canvas: { width: canvas?.width, height: canvas?.height, visible: canvas?.checkVisibility() },
        hasSource: seriesByKey.has(vp?.seriesKey) };
    });
    throw new Error(`named slab witness did not settle: ${JSON.stringify(snapshot)}`, { cause: error });
  });
  const result = await sampled.jsonValue();
  await sampled.dispose();
  return result;
}

async function sampleSlab(page, request, reply, bytes, remoteIdentity = null) {
  const observation = await observedSlab(page, request, remoteIdentity);
  assert.equal(reply.kind, "slabFacts");
  assert.equal(reply.id, request.id);
  assert.equal(reply.generation, observation.owner.generation);
  assert.equal(reply.residencyId, observation.owner.residency);
  return { ...observation, requestId: request.id, sampleCount: reply.sampleCount, stepMm: reply.stepMm,
    maxThicknessMm: reply.maxThicknessMm, bytes };
}

async function observeTierSlab(url, chromium, folder, receipt = null) {
  const browser = await chromium.launch({ headless: true, args: TIER_C_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    const gpuLines = await countGpu(page, receipt, "C");
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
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
    await waitWords(page, 0, { thicknessHidden: true, blendHidden: true });
    words = await slabWords(page, 0);
    assert.equal(words.thicknessHidden, true, "the thickness control hides in stack");
    assert.equal(words.blendHidden, true, "the blend control hides in stack");
    await mode(page, 0, "axial");
    await waitFacts(page, 0);
    await waitPlaneSettled(page, 0);

    const input = page.locator('.cell[data-cell="0"] .mpr-thickness');
    if (receipt) await receipt.reach(page, "C");
    await input.fill("10");
    await clearLog(page);
    await page.setViewportSize({ width: 1300, height: 820 });
    const resized = await waitOutMatch(page, "resize", { viewport: 0 });
    await waitReply(page, resized.id, true);
    await page.waitForFunction((resizeId) => {
      const log = window.__log;
      const sent = log.findIndex(entry => entry.dir === "out" && entry.m.kind === "resize" && entry.m.id === resizeId);
      return sent >= 0 && log.some((entry, at) => at > sent && entry.dir === "in" && entry.m.kind === "events"
        && entry.m.events.some(event => event.kind === "presented" && event.viewport === 0));
    }, resized.id);
    await waitPlaneSettled(page, 0);
    assert.equal(await input.inputValue(), "10", "a presentation while editing preserves the typed thickness");
    const planeFp = await fingerprint(page, 0);
    const ownerBeforeRefusal = receipt ? await observedSlab(page) : null;
    await input.press("Tab");
    // The refusal matched by its request's id, never a poll, review S1.
    const sent = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10 });
    const refused = await waitReply(page, sent.id, false);
    assert.equal(refused.name, "tier-c-unavailable",
      `the tier C refusal names itself, got ${JSON.stringify(refused)}`);
    assert.equal(refused.code, 41, "the tier C refusal keeps its vocabulary code 41");
    assert.ok(!("maxThicknessMm" in refused),
      "a refusal whose frame did not resolve carries no maximum, the field absent, "
      + `got ${JSON.stringify(refused)}`);
    // The refusal is the proof no redraw could happen: the one trigger
    // was refused, so the fingerprint comparison that follows reads a
    // canvas nothing could have redrawn, review D2's rule.
    const afterRefusal = await fingerprint(page, 0);
    assert.equal(afterRefusal, planeFp, "the tier C plane stays, AC11");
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
      "the page's index returned to the drawn snapshot's plane, the drawn plane");
    assert.equal(readback.max, "0", "the control's maximum is still the tier C plane's 0");
    if (receipt) {
      const after = await observedSlab(page);
      assert.deepEqual(after, ownerBeforeRefusal);
      const provider = await receipt.provider(page, "C", after.owner);
      assert.deepEqual(await observedSlab(page), after);
      receipt.settle("C", {
        owner: after.owner, provider, devices: gpuLines, plane: after.publication, before: planeFp, after: afterRefusal,
        request: { viewport: sent.viewport, generation: sent.generation, series: sent.series,
          id: sent.id, thickness: sent.thicknessMm, blend: sent.blend, index: sent.index },
        reply: { id: refused.id, viewport: refused.viewport, generation: refused.generation,
          residency: refused.residencyId, name: refused.name, code: refused.code, ok: refused.ok,
          hasMaximum: Object.hasOwn(refused, "maxThicknessMm") },
      });
    }

    // Thickness 0 sends the plane and draws F-203's plane byte for byte,
    // AC10. The restore already set the control to 0, so the field's
    // change event cannot fire again, the commit riding the page's own
    // thickness commit, the same function the control's change listener
    // calls.
    await clearLog(page);
    await page.evaluate(() => volumeThicknessCommit(viewports[0], "0"));
    const plane = await waitOutMatch(page, "plane", { viewport: 0 });
    await waitReply(page, plane.id, true);
    assert.equal((await outSlabs(page)).length, 0, "thickness 0 sent no slab message, AC10");
    await waitPresented(page, 0);
    assert.equal(await fingerprint(page, 0), planeFp,
      "the plane at thickness 0 draws F-203's plane byte for byte, AC10");
    const drained = await presentedEvents(page);
    assert.ok(drained.some((event) => Number(event.slabThickness) === 0),
      "the plane draw's presented event names the drawn thickness 0, bytes 28..32");

    // A blend change at thickness 0 sends nothing at all: the select
    // commits its state, and the batched flush sends no request, the
    // blend applying at the next slab entry. The quiet window starts
    // after a sentinel round-trip the flush carried, so a slow page
    // cannot pass by not having flushed yet, review S1's negative
    // windows: the equal plane commit rides the same flush the blend
    // change landed in, and its reply proves the flush ran.
    await clearLog(page);
    await setBlend(page, 0, "1");
    await page.evaluate(() => volumeThicknessCommit(viewports[0], "0"));
    const sentinel = await waitOutMatch(page, "plane", { viewport: 0 });
    await waitReply(page, sentinel.id, true);
    assert.equal((await outSlabs(page)).length, 0,
      "a blend change at thickness 0 sent no slab message through a completed flush");

    // AC11's every blend, review S8: each blend change at thickness 0
    // commits alone, then the thickness commit rides the blend, and the
    // request refuses tier-c-unavailable by name with the plane kept.
    // MIP, MinIP and Average, the blends AC11 names.
    for (const [wire, name, byte] of [["1", "MIP", MIP_BYTE], ["2", "MinIP", MINIP_BYTE], ["3", "Average", AVERAGE_BYTE]]) {
      await clearLog(page);
      await setBlend(page, 0, wire);
      await setThickness(page, 0, 10);
      const blendSent = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10, blend: Number(wire) });
      const blendRefused = await waitReply(page, blendSent.id, false);
      assert.equal(blendRefused.name, "tier-c-unavailable",
        `the tier C ${name} slab refusal names itself, got ${JSON.stringify(blendRefused)}`);
      const blendSlabs = await outSlabs(page);
      assert.equal(blendSlabs.length, 1, `the ${name} change rode one slab message`);
      assert.equal(blendSlabs[0].blend, Number(wire), `the slab message carried ${name}`);
      // The refusal again proves no redraw could happen, review D2.
      assert.equal(await fingerprint(page, 0), planeFp,
        `the tier C plane stays under the ${name} refusal, the centre plane never `
        + `presented as the ${byte} slab, AC11`);
      assert.equal((await slabWords(page, 0)).value, "0",
        `the ${name} refusal restored thickness 0, the cell holding no slab`);
      assert.equal((await state(page, 0)).index, STILL,
        `the ${name} refusal restored the drawn snapshot's index`);
    }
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
async function observePrimary(url, chromium, folder, webGl = false, receipt = null) {
  const browser = await chromium.launch({ headless: true, args: webGl ? WEBGL_ARGS : GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    const tier = webGl ? "B" : "A";
    const observer = webGl ? await countWebGlBinds(page, [0, 1], receipt) : null;
    const gpuLines = observer ? observer.devices : await countGpu(page, receipt, tier);
    if (webGl) await page.evaluate(() => setLayout(2, 1));
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);
    let secondPlane = null, forcedBindings;
    if (observer) {
      await pickSeries(page, 1, 1);
      await mode(page, 1, "axial");
      forcedBindings = await observer.binding;
      await waitFacts(page, 1, 45000);
      await waitPlaneSettled(page, 1);
      const extent = await page.evaluate(() => {
        const canvas = viewports[1].mprCanvas;
        return { width: canvas.width, height: canvas.height };
      });
      const centre = axialAt(extent, 24, 16);
      assert.deepEqual(await pollBytes(page, 1, [centre], COMPOSITE_BYTE), [COMPOSITE_BYTE],
        "the second WebGL2 cell presents its own plane");
      secondPlane = await fingerprint(page, 1);
    } else {
      assert.ok(gpuLines.some((line) => line === "installed"),
        "the GPU row's realm is instrumented, N1's marker rule");
      assert.ok(gpuLines.some((line) => line.startsWith("adapter ") && line.endsWith(" resolved")),
        `the GPU row's realm resolved an adapter, got ${JSON.stringify(gpuLines)}`);
    }

    // The facts reply's maximum reaches the control: the axial plane at
    // index 6 of the extent 12 has the reach 5 and the step 5.0 mm, so
    // the maximum is 2 * 5 * 5.0 = 50.0 mm, and the readout prints it
    // beside the plane draw's own thickness 0.
    let words = await slabWords(page, 0);
    assert.equal(words.max, "50", "the input's max is the facts reply's 50.0 mm maximum");
    assert.equal(words.readout, "max 50.00 mm, drawn 0.00 mm", "the readout prints the plane reply's maximum and the drawn thickness");

    // One thickness commit, one slab message, the hand count and step.
    const frames = [];
    await clearLog(page);
    if (receipt) await receipt.reach(page, tier);
    await setThickness(page, 0, 10);
    const slabSent = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10, blend: 0, mode: 1, index: STILL });
    const slabs = await outSlabs(page);
    assert.equal(slabs.length, 1, "one thickness commit sent one slab message");
    assert.equal(slabs[0].thicknessMm, 10, "the slab message carried the committed 10 mm");
    assert.equal(slabs[0].blend, 0, "the slab message carried Composite");
    assert.equal(slabs[0].mode, 1, "the slab message carried the axial mode");
    assert.equal(slabs[0].index, STILL, "the slab message carried the still index 6");
    // The reply matched by the request's own id, never a sleep.
    const reply = await waitReply(page, slabSent.id, true);
    const shown = await state(page, 0);
    // PS3.3 C.7.6.2 Table C.7-10: the axial step is the 5.0 mm slice
    // step, thickness 10 mm includes t with |t * 5.0| within 5.0, so
    // t = -1, 0, 1 and the count is 3, the staged span 10.0 mm. The
    // reply's own record names them; the page's record carries the sample
    // count and the maximum the readout and the control read.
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
    // inside the drawn rect. The bytes are polled until the hand value or
    // the deadline, the redraw proven, review S1.
    const extent = await page.evaluate((c) => {
      const vp = viewports[c];
      if (!vp || !vp.mprCanvas) {
        throw new Error("no canvas on cell " + c + ": " + viewports.length
          + " cells, the record's keys " + Object.keys(vp || {}).join(","));
      }
      const canvas = vp.mprCanvas;
      return { width: canvas.width, height: canvas.height };
    }, 0);
    const compositePoints = [axialAt(extent, 24, 16), axialAt(extent, 6, 6), axialAt(extent, 42, 26)];
    const compositeBytes = await pollBytes(page, 0, compositePoints, COMPOSITE_BYTE);
    assert.deepEqual(compositeBytes, [COMPOSITE_BYTE, COMPOSITE_BYTE, COMPOSITE_BYTE],
      "composite reads the centre sample's 51");
    if (receipt) frames.push(await sampleSlab(page, slabSent, reply, compositeBytes));

    // Each blend change rides one repeated slab message and redraws the
    // hand bytes, AC1 and AC16's browser half: MIP 300 reads 224, MinIP 0
    // reads 32, average 110 reads 102, PS3.3 C.11.2.1.2.1. Each wait is
    // the reply matched by its request's id and the presented event, then
    // the byte poll, review S1.
    await clearLog(page);
    await setBlend(page, 0, "1");
    const mipSent = await waitOutMatch(page, "slab", { viewport: 0, blend: 1, thicknessMm: 10 });
    const mipReply = await waitReply(page, mipSent.id, true);
    assert.equal((await outSlabs(page)).length, 1, "the MIP change rode one repeated slab message");
    assert.equal((await outSlabs(page))[0].blend, 1, "the repeated message carried MIP");
    assert.equal((await outSlabs(page))[0].thicknessMm, 10, "the repeated message carried the held thickness");
    await waitPresented(page, 10);
    const mipBytes = await pollBytes(page, 0, compositePoints, MIP_BYTE);
    assert.deepEqual(mipBytes, [MIP_BYTE, MIP_BYTE, MIP_BYTE], "MIP reads the largest sample's 224");
    if (receipt) frames.push(await sampleSlab(page, mipSent, mipReply, mipBytes));
    const mipState = await state(page, 0);
    assert.equal(mipState.facts.sampleCount, 3, "the blend change's reply named the same count");

    await clearLog(page);
    await setBlend(page, 0, "2");
    const minipSent = await waitOutMatch(page, "slab", { viewport: 0, blend: 2, thicknessMm: 10 });
    const minipReply = await waitReply(page, minipSent.id, true);
    assert.equal((await outSlabs(page)).length, 1, "the MinIP change rode one repeated slab message");
    await waitPresented(page, 10);
    const minipBytes = await pollBytes(page, 0, compositePoints, MINIP_BYTE);
    assert.deepEqual(minipBytes, [MINIP_BYTE, MINIP_BYTE, MINIP_BYTE], "MinIP reads the smallest sample's 32");
    if (receipt) frames.push(await sampleSlab(page, minipSent, minipReply, minipBytes));

    await clearLog(page);
    await setBlend(page, 0, "3");
    const avgSent = await waitOutMatch(page, "slab", { viewport: 0, blend: 3, thicknessMm: 10 });
    const avgReply = await waitReply(page, avgSent.id, true);
    assert.equal((await outSlabs(page)).length, 1, "the Average change rode one repeated slab message");
    await waitPresented(page, 10);
    const avgBytes = await pollBytes(page, 0, compositePoints, AVERAGE_BYTE);
    assert.deepEqual(avgBytes, [AVERAGE_BYTE, AVERAGE_BYTE, AVERAGE_BYTE], "average reads 102");
    if (receipt) frames.push(await sampleSlab(page, avgSent, avgReply, avgBytes));
    const avgWords = await slabWords(page, 0);
    assert.equal(avgWords.blend, "3", "the blend select shows the committed Average");
    if (receipt) {
      const last = frames.at(-1);
      const provider = await receipt.provider(page, tier, last.owner);
      const current = await observedSlab(page, avgSent);
      assert.deepEqual(current, { owner: last.owner, publication: last.publication, event: last.event });
      receipt.settle(tier, { owner: last.owner, provider, devices: gpuLines, frames,
        ...(forcedBindings && { forcedBindings }) });
    }
    if (secondPlane !== null) {
      assert.equal(await fingerprint(page, 1), secondPlane,
        "the second cell retains its plane through changes to the first cell");
    }
    console.log("f-253-primary: the controls, the selection, the batching and the four blends all asserted");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-surface, AC15, AC9 and AC22, on the GPU: composite at count 3 on
 * the anisotropic sagittal is byte-identical to the plane at thickness 0,
 * one bind crosses thickness 0, above 0 and 0, the resize on the row
 * holding the surface reports the held slab, and the window change on a
 * slab cell reaches the plane drawn at thickness 0 at a byte unlike the
 * clear colour, review S2 and S3.
 *
 * The sagittal plane of the fixture is the anisotropic one, AC9's ruling:
 * 32 columns of patient y at 1 mm and 12 rows of slices at 5 mm, so its
 * physical box is 32 by 60 mm and the fit scale into the W by H device
 * cell is min(W / 32, H / 60), the arithmetic mpr.mjs's tier row states.
 * The plane's edges read A, P, H, F from the facts reply, so the display
 * column runs down the patient -z, head at the top: grid row r holds the
 * slice k = 11 - r, PS3.3 C.7.6.2.1-1 for the plane elements. Grid column
 * c of row r centres at device x W / 2 + scale * (c + 0.5 - 16) and
 * device y H / 2 + scale * 5 * (r + 0.5 - 6). Slice k stores 300 for
 * k = 7, 30 for k = 6, 0 otherwise, so under the entry window 150/400
 * LINEAR the display bytes at rows 4, 5, 6 are 224, 51, 32,
 * PS3.3 C.11.2.1.2.1: y = ((x - 149.5) / 399 + 0.5) * 255 clamped.
 */
function sagittalAt(drawn, c, r) {
  const scale = Math.min(drawn.width / 32, drawn.height / 60);
  return [
    Math.round(drawn.width / 2 + scale * (c + 0.5 - 16)),
    Math.round(drawn.height / 2 + scale * 5 * (r + 0.5 - 6)),
  ];
}

async function observeSurface(url, chromium, folder, webGl = false) {
  const browser = await chromium.launch({ headless: true, args: webGl ? WEBGL_ARGS : GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    const observer = webGl ? await countWebGlBinds(page, [0]) : null;
    await pickSeries(page, 0, 1);
    await mode(page, 0, "sagittal");
    if (observer) await observer.binding;
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);

    // Thickness 0 first: the plane's fingerprint, AC9's other side. The
    // bind count is accumulated across the clears, which wipe the log, so
    // the row can count every bind the switches produced.
    let bound = (await binds(page)).length;
    assert.equal(bound, 1, "the sagittal entry bound the canvas once");
    const planeFp = await fingerprint(page, 0);
    const countBinds = async () => {
      bound += (await binds(page)).length;
      return bound;
    };
    const extent = await page.evaluate((c) => {
      const canvas = viewports[c].mprCanvas;
      return { width: canvas.width, height: canvas.height };
    }, 0);
    const bandPoints = [sagittalAt(extent, 8, 4), sagittalAt(extent, 16, 5), sagittalAt(extent, 24, 6)];
    const planeBytes = await pollBytes(page, 0, bandPoints, [MIP_BYTE, COMPOSITE_BYTE, MINIP_BYTE]);
    assert.deepEqual(planeBytes, [224, 51, 32],
      "the sagittal plane reads the slices' hand bytes down the -z column, "
      + "rows 4, 5, 6 holding k 7, 6, 5");

    // The slab at 2 mm, count 3 over the 1.0 mm column step: thickness
    // 2 mm includes t with |t * 1.0| within 1.0, so t = -1, 0, 1 and the
    // count is 3, PS3.3 C.7.6.2 Table C.7-10. The value is constant
    // across the slab's own axis, so composite at count 3 is
    // byte-identical to the plane, AC9 on the anisotropic sagittal,
    // review S3: an aspect-dropping slab camera cannot pass here, the
    // axial 1 mm by 1 mm fit could not tell it from the plane's.
    await clearLog(page);
    await setThickness(page, 0, 2);
    const slabSent = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 2 });
    const slabReply = await waitReply(page, slabSent.id, true);
    assert.equal(slabReply.sampleCount, 3, "the sagittal slab reply names the hand count 3");
    assert.equal(slabReply.stepMm, 1, "the sagittal slab reply names the 1.0 mm column step");
    await waitPresented(page, 2);
    const slabFp = await pollFingerprint(page, 0, planeFp);
    assert.equal(slabFp, planeFp,
      "composite at count 3 is byte-identical to the plane at thickness 0 under the "
      + "same window and cell, on the anisotropic sagittal, AC9");
    await clearLog(page);
    await setThickness(page, 0, 0);
    const backPlane = await waitOutMatch(page, "plane", { viewport: 0 });
    await waitReply(page, backPlane.id, true);
    await waitPresented(page, 0);
    assert.equal(await fingerprint(page, 0), planeFp,
      "thickness 0 draws the plane again, one canvas across the switches, AC15");
    await clearLog(page);
    await setThickness(page, 0, 2);
    const againSent = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 2 });
    await waitReply(page, againSent.id, true);
    await waitPresented(page, 2);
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
    const resize = await waitOutMatch(page, "resize", { viewport: 0 });
    await waitReply(page, resize.id, true);
    await waitPresented(page, 2);
    const after = await presentedEvents(page);
    assert.ok(after.some((event) => Number(event.slabThickness) === 2),
      "the presented report after the resize names the held slab's 2 mm span, AC22");
    assert.equal((await state(page, 0)).facts.sampleCount, 3,
      "the slab facts survive the resize, AC22");
    // The layout change moved the cell's box, so the fitted points are
    // taken from the resized canvas's own extent, never the held one. The
    // settle wait is the canvas at the new cell box's own fit, the resize
    // the worker applies with its redraw, never a read mid-refit.
    await waitPlaneSettled(page, 0);
    const resized = await page.evaluate((c) => {
      const canvas = viewports[c].mprCanvas;
      return { width: canvas.width, height: canvas.height };
    }, 0);

    // The window change on the slab cell, then thickness 0: the plane
    // draws under the new window, slice 4 review pass 1's D1. The new
    // window is centre 100 width 200 LINEAR, whose linear range is
    // 0 < x <= 199, so the sample 30 sits strictly inside the ramp,
    // PS3.3 C.11.2.1.2.1: y = ((30 - 99.5) / 199 + 0.5) * 255 = 38.44,
    // byte 38, unlike the clear colour 0 and unlike the entry window's
    // 51, review S2. The bytes are polled until the hand value, the
    // redraw proven by the byte itself.
    await clearLog(page);
    await page.evaluate(() => chooseWindow(viewports[0], {
      override: { center: 100, width: 200, fn: "LINEAR" },
    }));
    await waitPresented(page, 2, 30000);
    const windowBytes = await pollBytes(page, 0, [sagittalAt(resized, 8, 5), sagittalAt(resized, 16, 5), sagittalAt(resized, 24, 5)], 38);
    assert.deepEqual(windowBytes, [38, 38, 38],
      "the slab cell redraws under the new window, the sample 30 inside the LINEAR "
      + "ramp reads 38, never the clear colour 0, review S2");
    await clearLog(page);
    await setThickness(page, 0, 0);
    const newPlane = await waitOutMatch(page, "plane", { viewport: 0 });
    await waitReply(page, newPlane.id, true);
    await waitPresented(page, 0);
    const planeWindowBytes = await pollBytes(page, 0, [sagittalAt(resized, 8, 5), sagittalAt(resized, 16, 5), sagittalAt(resized, 24, 5)], 38);
    assert.deepEqual(planeWindowBytes, [38, 38, 38],
      "the plane at thickness 0 draws under the new window too, the stale chain mark "
      + "proven, D1, at a byte unlike the clear colour, review S2");
    const corner = await page.evaluate((c) => viewports[c].dom.corners.br.textContent, 0);
    assert.equal(corner, "WW 200  WL 100", "the corner window line is the plane's applied window, D4");
    console.log("f-253-surface: the byte-identity, the one bind, the resize report and the window reach all asserted");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-reuse, AC15's worker half, review S5, on the GPU: the page's bind
 * count cannot see a worker-side re-registration, so the row toggles the
 * thickness 0 and 10 mm more times than the worker's row capacity, eight
 * slots in the render graph, and asserts no slab-capacity refusal ever
 * answers and the last slab still draws its hand bytes. A worker that
 * registered a fresh row per slab request would exhaust the graph's slots
 * inside the ten slab requests and refuse by name.
 */
async function observeReuse(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);
    const extent = await page.evaluate((c) => {
      const canvas = viewports[c].mprCanvas;
      return { width: canvas.width, height: canvas.height };
    }, 0);
    // S1, slice 5 review pass 2: the log clears at the top of every
    // cycle, so each wait can only be satisfied by that cycle's own
    // messages, never an earlier cycle's, and the row counts the slab
    // requests it actually produced against the eleven it means to send,
    // ten cycles plus the last held slab, over the eight graph slots.
    let slabRequests = 0;
    const capacityRefusals = async () => (await log(page)).filter((entry) => entry.dir === "in"
      && entry.m.ok === false
      && ((entry.m.kind === "slabFacts" && entry.m.name === "slab-capacity")
        || (entry.m.kind === "status" && entry.m.name === "slab-capacity")));
    for (let cycle = 0; cycle < 10; cycle += 1) {
      await clearLog(page);
      await setThickness(page, 0, 10);
      const slabSent = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10, index: STILL });
      await waitReply(page, slabSent.id, true);
      await setThickness(page, 0, 0);
      const planeSent = await waitOutMatch(page, "plane", { viewport: 0 });
      await waitReply(page, planeSent.id, true);
      const cycleSlabs = await outSlabs(page);
      assert.equal(cycleSlabs.length, 1,
        `cycle ${cycle} sent one slab request, got ${cycleSlabs.length}`);
      slabRequests += cycleSlabs.length;
      assert.deepEqual(await capacityRefusals(), [],
        `cycle ${cycle} never refused slab-capacity`);
    }
    await clearLog(page);
    await setThickness(page, 0, 10);
    const lastSent = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10, index: STILL });
    await waitReply(page, lastSent.id, true);
    slabRequests += (await outSlabs(page)).length;
    await waitPresented(page, 10);
    assert.equal(slabRequests, 11,
      `eleven slab requests left the page over eight graph slots, got ${slabRequests}`);
    assert.deepEqual(await capacityRefusals(), [],
      "eleven slab requests over eight graph slots never refused slab-capacity, the "
      + "registered row reused on the worker side, AC15 and review S5");
    const bytes = await pollBytes(page, 0, [axialAt(extent, 24, 16), axialAt(extent, 6, 6), axialAt(extent, 42, 26)], COMPOSITE_BYTE);
    assert.deepEqual(bytes, [COMPOSITE_BYTE, COMPOSITE_BYTE, COMPOSITE_BYTE],
      "the last slab still draws the centre sample's 51, the row's slot live");
    console.log("f-253-reuse: eleven slab requests over eight slots, no slab-capacity refusal, asserted");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * The probe on a slab cell, AC20, on the GPU: at thickness 0 the probe
 * reads F-203's modality value, the centre slice's stored 30, and on the
 * held slab the probe refuses slab-probe by name and the cross readout
 * names it. The probe rides the pointer move over the plane canvas, the
 * value path F-203 built, and the reply matched by its request's id.
 */
async function observeProbe(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);
    await viewerAction(page.locator("#toggle-cross"), "click");
    const box = await page.locator('.cell[data-cell="0"]').boundingBox();

    // At thickness 0 the probe is F-203's: the pointer's hover probes the
    // plane's grid, and the centre slice stores 30, slope 1 and intercept
    // 0, so the reply's modality value is 30, PS3.3 C.7.6.2.1-1.
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    const planeProbe = await waitOutMatch(page, "probe", { viewport: 0 });
    const planeValue = await waitReply(page, planeProbe.id, true);
    assert.equal(planeValue.value, 30,
      "the probe at thickness 0 reads the centre slice's stored 30, F-203's value");
    await page.waitForFunction(() => /\b30\b/.test(document.getElementById("cross-read").textContent || ""),
      null, { timeout: 10000 });

    // On the held slab the probe refuses by name, ruling Q5, and the
    // readout names the refusal instead of a value.
    await setThickness(page, 0, 10);
    const slabSent = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10 });
    await waitReply(page, slabSent.id, true);
    await waitPresented(page, 10);
    await page.mouse.move(box.x + box.width / 2 + 10, box.y + box.height / 2 + 10);
    const slabProbe = await waitOutMatch(page, "probe", { viewport: 0 });
    const slabRefused = await waitReply(page, slabProbe.id, false);
    assert.equal(slabRefused.refusal.name, "slab-probe",
      `the probe on a held slab refuses by name, got ${JSON.stringify(slabRefused)}`);
    await page.waitForFunction(() => /slab-probe/.test(document.getElementById("cross-read").textContent || ""),
      null, { timeout: 10000 });
    assert.match(await page.evaluate(() => document.getElementById("cross-read").textContent),
      /slab-probe/, "the cross readout names the slab-probe refusal");
    console.log("the probe row: the thickness 0 value and the slab refusal's named readout asserted");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * The oblique slab leaving the volume, AC21's drawn half, on the GPU: the
 * 0-degree oblique over the coronal base holds a 10 mm slab, and the
 * hand-chosen absent corner pixel of the bound surface draws byte 0,
 * where a stored-0 draw would read 32 under 150/400 LINEAR.
 *
 * The 0-degree oblique over the coronal base keeps the coronal view's
 * axes, mpr.mjs's camera row's geometry: the grid is symmetric about the
 * volume centre (23.5, 15.5, 27.5) with 49 columns and 57 rows at 1 mm,
 * the odd sample counts over the 47 and 55 mm projected extents at the
 * smallest spacing. Column c sits at patient x c - 0.5, row r at patient
 * z 55.5 - r, head at the top, so the trilinear read at row r interpolates
 * between the slices at k = (55.5 - r) / 5, PS3.3 C.7.6.2.1-1 for the
 * plane elements and C.11.2.1.2.1 for the bytes,
 * y = ((x - 149.5) / 399 + 0.5) * 255 clamped over 0 to 255:
 *
 *   corner (0, 0), patient (-0.5, 15.5, 55.5): x is outside the 48
 *     columns 0..47 and z outside the 12 slices 0..55, so every one of
 *     the slab's samples is absent and the pixel draws byte 0, the
 *     absent sample never drawn as stored 0, whose byte would be 32.
 *   (24, 24), z 31.5, k 6.3: 0.7 * 30 + 0.3 * 300 = 111, byte 102.9, 103
 *   (24, 25), z 30.5, k 6.1: 0.9 * 30 + 0.1 * 300 = 57, byte 68.4, 68
 *   (24, 26), z 29.5, k 5.9: 0.1 * 0 + 0.9 * 30 = 27, byte 49.2, 49
 *   (24, 28), z 27.5, k 5.5: 15, byte 41.6, 42
 *
 * The fit scale is min(W / 49, H / 57) and grid column c of row r centres
 * at device x W / 2 + scale * (c + 0.5 - 24.5), y H / 2 + scale *
 * (r + 0.5 - 28.5). The slab's samples run down the plane normal, the
 * patient y at 1 mm, thickness 10 mm counting 2 * 5 + 1 = 11 samples,
 * PS3.3 C.7.6.2 Table C.7-10, all inside the 32 rows and constant per
 * slice, so the composite reads the trilinear value at the pixel.
 */
function obliqueAt(drawn, c, r) {
  const scale = Math.min(drawn.width / 49, drawn.height / 57);
  return [
    Math.round(drawn.width / 2 + scale * (c + 0.5 - 24.5)),
    Math.round(drawn.height / 2 + scale * (r + 0.5 - 28.5)),
  ];
}

async function observeOblique(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "coronal");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    await mode(page, 0, "oblique");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);
    const facts = (await state(page, 0)).facts;
    assert.deepEqual([facts.width, facts.height, facts.columnMm, facts.rowMm], [49, 57, 1, 1],
      "the 0-degree oblique over the coronal base is 49 by 57 at 1 mm, the odd "
      + "sample counts over the 47 and 55 mm projected extents at the smallest spacing");
    const extent = await page.evaluate((c) => {
      const canvas = viewports[c].mprCanvas;
      return { width: canvas.width, height: canvas.height };
    }, 0);
    const points = [obliqueAt(extent, 0, 0), obliqueAt(extent, 24, 24), obliqueAt(extent, 24, 25),
      obliqueAt(extent, 24, 26), obliqueAt(extent, 24, 28)];
    const planeBytes = await pollBytes(page, 0, points, [0, 103, 68, 49, 42]);
    assert.deepEqual(planeBytes, [0, 103, 68, 49, 42],
      "the oblique plane reads the trilinear hand bytes, the corner already absent at 0");

    await setThickness(page, 0, 10);
    const slabSent = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10 });
    const slabReply = await waitReply(page, slabSent.id, true);
    assert.equal(slabReply.sampleCount, 11, "the oblique slab reply names the hand count 11");
    assert.equal(slabReply.stepMm, 1, "the oblique slab reply names the 1.0 mm normal step");
    await waitPresented(page, 10);
    const slabBytes = await pollBytes(page, 0, points, [0, 103, 68, 49, 42]);
    assert.deepEqual(slabBytes, [0, 103, 68, 49, 42],
      "the oblique slab leaving the volume draws byte 0 at the absent corner pixel, "
      + "never the stored-0 byte 32, AC21");
    console.log("the oblique row: the absent corner's byte 0 and the trilinear interior asserted");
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
 * maximum goes out as typed and never clamped, and a valid retry draws a
 * new picture, the bytes proving the draw, review D2's M8 fix.
 */
async function observeRefusal(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);
    await setThickness(page, 0, 10);
    const heldSent = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10, index: STILL });
    await waitReply(page, heldSent.id, true);
    await waitPresented(page, 10);
    const extent = await page.evaluate((c) => {
      const canvas = viewports[c].mprCanvas;
      return { width: canvas.width, height: canvas.height };
    }, 0);
    const heldBytes = await pollBytes(page, 0, [axialAt(extent, 24, 16), axialAt(extent, 6, 6), axialAt(extent, 42, 26)], COMPOSITE_BYTE);
    assert.deepEqual(heldBytes, [COMPOSITE_BYTE, COMPOSITE_BYTE, COMPOSITE_BYTE],
      "the held slab at index 6 draws the centre sample's 51");
    const heldFp = await fingerprint(page, 0);
    const heldIndex = (await state(page, 0)).index;
    assert.equal(heldIndex, STILL, "the slab opened at the still index 6");

    // The past-end request: the axial index 0 has the reach 0, so every
    // thickness refuses slab-incomplete and the requested frame's maximum
    // is 0.0, ruling OQ2. The drawn record rides beside it, ruling S5.
    // The refusal matched by its request's id, review S1.
    await clearLog(page);
    await page.evaluate(() => showIndex(viewports[0], 0));
    const pastEnd = await waitOutMatch(page, "slab", { viewport: 0, index: 0 });
    const refused = await waitReply(page, pastEnd.id, false);
    assert.equal(refused.name, "slab-incomplete",
      `the past-end refusal names itself, got ${JSON.stringify(refused)}`);
    assert.equal(refused.maxThicknessMm, 0,
      "the refusal's own maximum names the requested frame's 0.0, not the held record's 50.0");
    assert.equal(refused.drawn.index, STILL,
      "the refusal carries the cell's drawn slab record beside it, the drawn index 6, ruling S5");
    // The refusal is the proof no redraw could follow, review D2's rule.
    assert.equal(await fingerprint(page, 0), heldFp,
      "the held slab keeps showing, the canvas unchanged, D3's ruled agreement");
    assert.equal((await state(page, 0)).index, STILL,
      "the page restored the drawn still index from the drawn snapshot");
    assert.equal((await slabWords(page, 0)).max, "50",
      "the control's maximum never comes from the refused reply, pass 6 of slice 3b");
    await page.waitForFunction(() => /slab-incomplete/.test(document.getElementById("status").textContent || ""),
      null, { timeout: 10000 });
    assert.match(await statusText(page), /slab-incomplete/, "the refusal named itself in the sentence");

    // Obligation 2's browser half: a thickness above the maximum goes out
    // as typed, never clamped to the input's 50, and the refusal keeps the
    // drawn view. Thickness 60 at index 6 counts 2 * 30 + 1 samples past
    // the reach 5, so it refuses slab-incomplete carrying the maximum 50.
    await clearLog(page);
    await setThickness(page, 0, 60);
    const overSent = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 60 });
    const overRefused = await waitReply(page, overSent.id, false);
    assert.equal(overRefused.name, "slab-incomplete", "the over-thickness refusal names itself");
    assert.equal(overRefused.maxThicknessMm, MAX_MM,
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
      "the refusal restored the held thickness from the drawn snapshot, the lead ruling "
      + "after slice 5 review pass 1 widening the index-only restore");

    // The valid retry draws a new picture, AC14's retry half and review
    // D2's M8 fix: the restore returned the cell to the held 10 mm
    // composite at index 6, so the retry is the scroll to index 7, whose
    // centre slice stores 300, reading 224 under 150/400 LINEAR,
    // PS3.3 C.11.2.1.2.1, where index 6's slab read 51. A new ok
    // slabFacts answers the retry's own id and the bytes prove the draw,
    // so a refused retry cannot pass here.
    await clearLog(page);
    await page.evaluate(() => showIndex(viewports[0], 7));
    const retrySent = await waitOutMatch(page, "slab", { viewport: 0, index: 7, thicknessMm: 10 });
    const retryReply = await waitReply(page, retrySent.id, true);
    assert.equal(retryReply.index, 7, "the retry's slabFacts names the drawn index 7");
    assert.equal(retryReply.sampleCount, 3, "the retry's slabFacts names the hand count 3");
    await waitPresented(page, 10);
    const retryBytes = await pollBytes(page, 0, [axialAt(extent, 24, 16), axialAt(extent, 6, 6), axialAt(extent, 42, 26)], MIP_BYTE);
    assert.deepEqual(retryBytes, [MIP_BYTE, MIP_BYTE, MIP_BYTE],
      "the valid retry drew index 7's slab, the centre sample 300 reading 224, AC14");
    assert.notEqual(await fingerprint(page, 0), heldFp,
      "the retry changed the picture, the bytes prove the draw");
    console.log("f-253-refusal-retry: the past-end refusal, the restore, the unclamped send and the retry all asserted");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-ownership, AC17's browser half, on the GPU: a slab reply from a
 * generation the page left is discarded, the stack return is clean, and
 * the cell re-enters drawing again. The pass 6 re-read is required with a
 * clean log and after cell 0's presented event, review D2's M5 fix, and
 * the pending slab request is held in the page's Worker wrapper so each
 * late reply's arrival after the leave is deterministic, review D2's M6
 * fix: once for the stack return the mode guard covers, once for the
 * series replace only the generation guard covers, over the two-series
 * folder.
 */
async function observeOwnership(url, chromium, folder, seriesFolder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder: seriesFolder, seriesCount: 2 });
    await page.evaluate(() => setLayout(2, 1));
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await pickSeries(page, 1, 1);
    await mode(page, 1, "axial");
    await waitFacts(page, 0, 45000);
    await waitFacts(page, 1);

    // Pass 6's browser half, review D2's M5 fix: the log is cleared after
    // both cells have drawn, so cell 1's own entry plane request cannot
    // stand in for the re-read, and the equal plane request for viewport 1
    // is required after cell 0's slab presented event. Under a mutation
    // that never marks the re-read, no such request exists and the wait
    // expires red.
    await clearLog(page);
    await setThickness(page, 0, 10);
    const heldSent = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10 });
    await waitReply(page, heldSent.id, true);
    await waitPresented(page, 10);
    await page.waitForFunction(() => {
      const entries = window.__log;
      const presented = entries.findLastIndex((entry) => entry.dir === "in"
        && entry.m.kind === "events"
        && entry.m.events.some((event) => event.kind === "presented"
          && Number(event.slabThickness) === 10));
      if (presented < 0) return false;
      return entries.some((entry, at) => at > presented && entry.dir === "out"
        && entry.m.kind === "plane" && entry.m.viewport === 1);
    }, null, { timeout: 20000 });
    const reread = await waitOutMatch(page, "plane", { viewport: 1 });
    await waitReply(page, reread.id, true);
    console.log("f-253-ownership: the re-read arrived after cell 0's presented event");

    // The stack return, the mode guard's case, review D2's M6 fix: the
    // 25 mm request is held before the mode change, so it is observed
    // leaving the page and its reply is deterministic, arriving after the
    // leave. The worker's release drops the residency hold, not the
    // canvas rows, so the stale request is admitted and answers ok: the
    // page must discard it before use, no sentence, no restore, the held
    // thickness standing.
    await page.evaluate(() => { window.__holdSlab = true; });
    await setThickness(page, 0, 25);
    const pending = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 25, mode: 1 });
    await mode(page, 0, "stack");
    const statusBefore = await statusText(page);
    await page.evaluate(() => window.__releaseHeldSlabs());
    const lateReply = await waitReply(page, pending.id, true);
    assert.equal(lateReply.ok, true, "the late reply arrived after the stack return");
    const left = await state(page, 0);
    assert.equal(left.mode, null, "the stack return left the mode");
    assert.equal(left.facts, null, "no late slabFacts was adopted in stack mode, AC17");
    assert.equal(left.residency, 0, "the release dropped the residency");
    assert.equal(left.drawnThickness, 0,
      "the stack return dropped the drawn read state with the mode");
    assert.equal(left.thickness, 25,
      "the late reply was discarded before any restore, the held thickness "
      + "standing, AC17");
    assert.equal(await statusText(page), statusBefore,
      "the late reply named no sentence, discarded before use, AC17");
    const faultHidden = await page.evaluate((c) => viewports[c].dom.fault.hidden, 0);
    assert.equal(faultHidden, true, "the stack return showed no fault");

    // The cell re-enters and draws again.
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    assert.ok((await state(page, 0)).residency > 0, "the re-entry reconstructed the residency");

    // The series replace, the generation guard's case, review D2's M6
    // fix: the held 15 mm axial request is released only after the
    // replaced series' own first slab request has answered, so the stale
    // reply lands last and must be discarded. The replace bumps the
    // generation, which a mode change within MPR does not, so the replace
    // is the case the review's generation half names. Under a mutation
    // that drops the guard, the stale first-series record's 50.0 mm
    // maximum overwrites the replaced record's 20.0 mm one and the row is
    // red, the refusal restore with it.
    await page.evaluate(() => { window.__holdSlab = true; });
    await setThickness(page, 0, 15);
    const stale = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 15 });
    // The hold ends here: only the stale request is held, and the
    // replaced series' own requests flow, review S1's observable waits.
    await page.evaluate(() => { window.__holdSlab = false; });
    await clearLog(page);
    await pickSeries(page, 0, 1, 6);
    await waitFacts(page, 0, 45000);
    await waitPlaneSettled(page, 0);
    const fresh = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 15 });
    const freshReply = await waitReply(page, fresh.id, true);
    assert.equal(freshReply.maxThicknessMm, 20,
      "the replaced series' slab answered with its own 20.0 mm maximum, "
      + "2 * 2 * 5.0 at the centre index 3 of the six slices, the reach 2");
    const statusBeforeReplace = await statusText(page);
    await page.evaluate(() => window.__releaseHeldSlabs());
    // Whatever the worker answers the stale request with, ok or a refusal
    // for the replaced residency, the page must discard it before use.
    await waitAnyReply(page, stale.id);
    const kept = await state(page, 0);
    // The page's record carries the reply's maximum, so the replaced
    // record's 20.0 mm standing is the discard's proof: the stale
    // first-series record's 50.0 mm would overwrite it under a dropped
    // guard, and the refused restore with it.
    assert.equal(kept.facts.maxThicknessMm, 20,
      "the stale reply was discarded, the replaced record's 20.0 mm maximum "
      + "standing, AC17");
    assert.equal(kept.mode, "axial", "the cell still draws the axial mode");
    assert.equal(await statusText(page), statusBeforeReplace,
      "the stale reply named no sentence, discarded before use, AC17");
    assert.equal(kept.thickness, 15,
      "the stale reply restored nothing, the held thickness standing, AC17");
    console.log("f-253-ownership: the re-read, the generation discard and the clean re-entry asserted");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * The linked cursor on a slab cell, the sprint merge review's D1 ruling,
 * on the GPU: a slab cell and a stack cell linked, the slab first moved to
 * index 8, not the entry plane's 6, review S4, the cursor moved over the
 * stack cell at the same slice 8, and the worker's answer for the slab
 * cell names the slab's centre plane stamp, the axial mode at the slab's
 * own index 8, and the slab cell draws the target.
 */
async function observeCursorSlab(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await viewerAction(page.locator("#layout"), "click");
    await page.locator('#layout-picker [aria-label="2 by 1"]').click();
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await setThickness(page, 0, 10);
    const entrySent = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10, index: STILL });
    await waitReply(page, entrySent.id, true);
    await waitPresented(page, 10);
    await waitPlaneSettled(page, 0);
    // The slab moves to index 8, so the stamp the cursor answers with
    // cannot be a plane the cell drew at entry: index 8's centre slice
    // stores 0, reading 32 under 150/400 LINEAR, PS3.3 C.11.2.1.2.1,
    // where index 6's slab read 51. The byte poll proves the draw.
    const extent = await page.evaluate((c) => {
      const canvas = viewports[c].mprCanvas;
      return { width: canvas.width, height: canvas.height };
    }, 0);
    await page.evaluate(() => showIndex(viewports[0], 8));
    const moved = await waitOutMatch(page, "slab", { viewport: 0, index: 8, thicknessMm: 10 });
    const movedReply = await waitReply(page, moved.id, true);
    assert.equal(movedReply.index, 8, "the slab move's slabFacts names the drawn index 8");
    await waitPresented(page, 10);
    const movedBytes = await pollBytes(page, 0, [axialAt(extent, 24, 16), axialAt(extent, 6, 6), axialAt(extent, 42, 26)], ZERO_BYTE);
    assert.deepEqual(movedBytes, [ZERO_BYTE, ZERO_BYTE, ZERO_BYTE],
      "the slab at index 8 draws the centre sample's 32, off the entry plane's index");
    // The stack cell on the same series at slice 8, so the pointer's
    // patient point projects onto the axial plane at the slab's own
    // index. The drawn slice-8 image is the wait, cursor.mjs's own
    // conjunction.
    await pickSeries(page, 1, 1);
    await page.evaluate(() => showIndex(viewports[1], 8));
    await page.waitForFunction(() => Boolean(viewports[1].paintedImage && viewports[1].viewIndex === 8),
      null, { timeout: 30000 });
    await viewerAction(page.locator("#toggle-cursor"), "click");
    await page.waitForFunction(() => document.getElementById("toggle-cursor").getAttribute("aria-pressed") === "true",
      null, { timeout: 10000 });

    const box = await page.locator('.cell[data-cell="1"]').boundingBox();
    await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.5);
    const exchange = await waitOutMatch(page, "cursor", {});
    const reply = await waitReply(page, exchange.id, true);
    const answer = Array.isArray(reply.targets) ? reply.targets[0] : null;
    assert.ok(answer, "the reply carried the slab cell's target record");
    // The stamp is the slab's centre plane, the axial mode at the slab's
    // own index 8, never a plane the cell drew earlier, D1's ruling and
    // review S4.
    assert.equal(answer.mode, 1, "the target's stamp names the axial mode, the slab's centre plane");
    assert.equal(answer.index, 8, "the target's stamp names the slab's own index 8");
    assert.ok(answer.status === "kept" || answer.status === "moved",
      `the target's answer located the point, got ${JSON.stringify(answer)}`);
    await page.waitForFunction(() => {
      const node = document.querySelector('.cell[data-cell="0"] .cursor-layer');
      return Boolean(node && !node.hidden && node.childElementCount > 0);
    }, null, { timeout: 10000 });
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
 * f-253-trap, AC19, over the armed viewer: after an armed trap, the
 * respawn's first request is the held slab at the held thickness and the
 * held blend, and the controls agree with the redrawn cell. The blend MIP
 * is committed before the trap fires, review S6, so a trap that dropped
 * the blend is red on the first slab request's blend and on the select.
 */
async function observeTrap(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder, query: "?ocelli-test-trap-volume" });
    await pickSeries(page, 0, 1);
    // The blend MIP commits before the MPR entry, whose bind is the trap:
    // the select's change listener commits the state whatever the mode,
    // so the held blend is 1 when the trap's reset runs, review S6.
    await page.evaluate(() => {
      const select = viewports[0].dom.mprBlendSelect;
      select.value = "1";
      select.dispatchEvent(new Event("change"));
    });
    await page.waitForFunction(() => viewports[0].mprBlend === 1, null, { timeout: 10000 });
    await mode(page, 0, "axial");
    await page.waitForFunction(() => volumeWorker === null
      && !viewports[0].dom.fault.hidden, null, { timeout: 30000 });
    assert.match(await statusText(page), /The volume worker hit a trap/,
      "the trap names itself in the status line");

    // The thickness commit holds while the worker is dead: no residency,
    // so the batched flush sends nothing, and the state survives.
    await setThickness(page, 0, 10);
    await page.waitForFunction(() => viewports[0].mprThicknessMm === 10, null, { timeout: 10000 });
    assert.equal((await state(page, 0)).thickness, 10, "the held thickness survived the trap");

    // The mode change is the next use: the worker respawns, the re-stage
    // runs, and the first request after the construct is the held slab.
    await mode(page, 0, "sagittal");
    await page.waitForFunction(() => volumeWorker !== null, null, { timeout: 40000 })
      .catch(() => {});
    assert.ok(await page.evaluate(() => volumeWorker !== null),
      "the mode change respawned the volume worker");
    await waitOut(page, "construct", 60000);
    const afterHandle = await page.waitForFunction(() => {
      const entries = window.__log;
      const constructAt = entries.findLastIndex((entry) => entry.dir === "out" && entry.m.kind === "construct");
      if (constructAt < 0) return null;
      const found = entries.slice(constructAt + 1)
        .find((entry) => entry.dir === "out" && (entry.m.kind === "slab" || entry.m.kind === "plane"));
      return found ? found.m : null;
    }, null, { timeout: 60000 });
    const after = await afterHandle.jsonValue();
    assert.ok(after, "a request followed the construct");
    assert.equal(after.kind, "slab",
      "the first request after the re-stage is the held slab, AC19");
    assert.equal(after.thicknessMm, 10, "the first slab request carried the held 10 mm");
    assert.equal(after.blend, 1,
      "the first slab request carried the held MIP, committed before the trap, review S6");
    // The reply matched by its request's id, never a sleep, review S1.
    const reply = await waitReply(page, after.id, true, 60000);
    const shown = await state(page, 0);
    // The sagittal plane at index 24 of the extent 48 has the reach 23
    // and the 1.0 mm column step, so thickness 10 mm counts 11 samples
    // and the maximum is 2 * 23 * 1.0 = 46.0 mm, PS3.3 C.7.6.2 Table
    // C.7-10.
    assert.equal(reply.sampleCount, 11, "the slabFacts reply names the sagittal count 11");
    assert.equal(reply.stepMm, 1, "the slabFacts reply names the 1.0 mm sagittal step");
    assert.equal(reply.maxThicknessMm, 46, "the sagittal reply names the 46.0 mm maximum");
    assert.equal(shown.facts.sampleCount, 11, "the page's record carries the reply's sample count");
    await waitPresented(page, 10);
    const words = await slabWords(page, 0);
    assert.equal(words.value, "10", "the thickness control agrees with the redrawn cell");
    assert.equal(words.blend, "1",
      "the blend select shows the held MIP the respawned cell drew, review S6");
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
 * the GPU: a refusal restores the whole drawn state, the held slab's own
 * still index, thickness and blend, now from the cell's drawn snapshot,
 * a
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
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);
    // The held slab: composite 10 mm at the still index 6.
    await clearLog(page);
    await setThickness(page, 0, 10);
    const held = await waitOutMatch(page, "slab", { viewport: 0, index: STILL, thicknessMm: 10, blend: 0 });
    await waitReply(page, held.id, true);
    await waitPresented(page, 10);
    const heldFp = await fingerprint(page, 0);

    // The 60 mm refusal: the request goes out as typed and refuses
    // slab-incomplete with the drawn record beside it, and the page
    // restores the snapshot's index, thickness and blend.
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
      "the refusal restored the held thickness from the drawn snapshot, red with only "
      + "the index restored");
    assert.equal(restored.blend, 0,
      "the refusal restored the held blend from the drawn snapshot, red with only "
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
    // blend from the drawn snapshot, AC19's rejected shape undone.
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
 * back, the cell holding no slab, so the page restores the drawn
 * snapshot's thickness 0 and index, and a scroll after the refusal sends the plane
 * and draws it, the page's index left on the drawn plane. The scroll at a
 * slab thickness, D1 of slice 5 review pass 2, lands in the same commit
 * frame as the thickness commit, so the one flush sends the slab at the
 * scrolled index alone, and the refusal's restore puts the page's index
 * back on the drawn plane. Red with the restore leaving the thickness at
 * 10, the scroll then sending the slab that refuses and the plane never
 * drawing, and with the snapshot restore removed, the index left at
 * the refused 7.
 */
async function observeTierRestore(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: TIER_C_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    // The plane's presented event precedes the capture: the canvas settles
    // from its creation extent to the fitted plane rect with the first
    // layout, and a fingerprint captured before that settle races the
    // resize, the extent prefix alone then breaking the comparison. The
    // presented event is the draw the capture follows, review S1.
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);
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
      "the page's index returned to the drawn snapshot's plane, red with the index left "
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
    assert.notEqual(await pollFingerprintAway(page, 0, planeFp), planeFp,
      "the plane at index 7 drew, the picture changed");

    // D1, slice 5 review pass 2, the scroll at a slab thickness: the
    // thickness commit and the scroll land in one commit frame, so the
    // one batched flush sends the slab at the scrolled index 7 alone, the
    // plane and slab selection being one request per dirty cell per
    // frame. The request refuses tier-c-unavailable by name with no
    // drawn record, and the restore puts the thickness back to
    // 0 and the page's index back on the drawn snapshot's plane, the index
    // 6 plane the canvas still shows. Red with the snapshot restore
    // removed, the index left at the refused 7.
    await clearLog(page);
    await page.evaluate(() => showIndex(viewports[0], 6));
    const backPlane = await waitOutMatch(page, "plane", { viewport: 0, index: 6 });
    await waitReply(page, backPlane.id, true);
    await waitPresented(page, 0);
    assert.equal(await pollFingerprint(page, 0, planeFp), planeFp,
      "the plane at index 6 drew again, the still plane back under the same bytes");
    await page.evaluate(() => {
      const vp = viewports[0];
      vp.dom.mprThickness.value = "10";
      vp.dom.mprThickness.dispatchEvent(new Event("change"));
      showIndex(vp, 7);
    });
    const both = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10, index: 7 });
    const bothRefused = await waitReply(page, both.id, false);
    assert.equal(bothRefused.name, "tier-c-unavailable",
      "the slab request at the scrolled index refuses by name");
    assert.ok(!("drawn" in bothRefused),
      "no drawn record rides the refusal, the cell holding no slab");
    const scrolled = await state(page, 0);
    assert.equal(scrolled.index, STILL,
      "the page's index returned to the drawn plane, red with the snapshot "
      + "restore removed, the index left at the refused 7");
    assert.equal(scrolled.thickness, 0,
      "the refusal restored thickness 0 after the scrolled slab");
    assert.equal(await fingerprint(page, 0), planeFp,
      "the canvas still shows the index 6 plane the restore named");
    console.log("f-253-tier-restore: the no-record restore, the drawn plane's index and "
      + "the scroll at a slab thickness asserted");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-plane-restore, S1 of slice 5 review pass 3, on the GPU: a refused
 * plane restores the drawn state the way a refused slab does, the
 * documents' sentence about a refused plane. The wrapper holds the plane
 * request the scroll from 6 sent and answers it with the plane-out-of-range
 * refusal the worker names at a past-end index, a still index outside the
 * volume's own axis extent, by name and code 26, so the refusal is
 * deterministic where no natural one exists at an in-range index, the
 * __holdSlab precedent. The worker never sees the held request, so the
 * canvas keeps the index 6 plane, and the page's restore puts the index
 * back on the drawn snapshot's plane, the page, the controls and the
 * canvas agreeing. Red with the plane reply's refusal restore removed, the index
 * left at the refused 7. The retry after the refusal is not held and
 * draws, the page's index left on the drawn plane.
 */
async function observePlaneRestore(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);
    const planeFp = await fingerprint(page, 0);
    // The scroll from 6 to 7 with the wrapper refusing the plane at 7.
    await clearLog(page);
    await page.evaluate(() => { window.__refusePlane = 7; });
    await page.evaluate(() => showIndex(viewports[0], 7));
    const sent = await waitOutMatch(page, "plane", { viewport: 0, index: 7 });
    const refusal = await waitReply(page, sent.id, false);
    assert.equal(refusal.name, "plane-out-of-range",
      "the held plane request answers the named refusal");
    assert.equal(refusal.code, 26, "the plane refusal keeps its vocabulary code 26");
    const restored = await state(page, 0);
    assert.equal(restored.index, STILL,
      "the page's index returned to the drawn snapshot's plane, red with the plane "
      + "reply's refusal restore removed, the index left at the refused 7");
    assert.equal(restored.thickness, 0,
      "the cell holds no slab, the refusal's thickness rule keeps the 0");
    assert.equal((await slabWords(page, 0)).value, "0",
      "the thickness control shows the restored 0");
    assert.equal((await slabWords(page, 0)).blend, "0",
      "the blend control keeps Composite");
    assert.equal(await fingerprint(page, 0), planeFp,
      "the canvas keeps the index 6 plane, the held request never reached the worker");
    assert.equal(await statusText(page), "The volume route refused: plane-out-of-range.",
      "the status line names the plane refusal");
    // The retry: the wrapper disarmed, the plane at 7 answers and draws,
    // the page's index left on the drawn plane, the cell not wedged.
    await clearLog(page);
    await page.evaluate(() => { window.__refusePlane = null; });
    await page.evaluate(() => showIndex(viewports[0], 7));
    const plane = await waitOutMatch(page, "plane", { viewport: 0, index: 7 });
    await waitReply(page, plane.id, true);
    await waitPresented(page, 0);
    assert.equal((await state(page, 0)).index, 7,
      "the page's index left on the drawn plane after the retry");
    assert.notEqual(await pollFingerprintAway(page, 0, planeFp), planeFp,
      "the plane at index 7 drew, the picture changed, the comparison polled "
      + "like pollFingerprint, review pass 4's N1");
    console.log("f-253-plane-restore: the refused plane's restore, the drawn plane's "
      + "index and the retry asserted");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-snapshot-restore, the lead ruling after slice 5 review pass 4, on
 * the GPU: the property is the test. A refusal from each control in turn,
 * the thickness, the blend, the scroll, the mode and the two oblique
 * angles, the review's three cases among them: a plane refused over a
 * held slab, a refused oblique angle change, and a refused plane after a
 * mode switch. After each refusal every control value and the cell's
 * state equal the drawn snapshot of what the canvas shows, and every
 * canvas comparison polls like pollFingerprint, N1, the presented event
 * racing the bitmap. Red with any field of the restore removed, the
 * refused value left standing in its control, with the snapshot cleared
 * on a mode change, the refused mode left on the cell, and with the
 * snapshot written on the send, the refused request's own values left on
 * the cell.
 */
async function observeSnapshotRestore(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);
    const planeFp = await fingerprint(page, 0);
    // The snapshot the plane draw wrote: the controls and the state agree
    // with it before any refusal runs.
    let bad = await snapshotMismatches(page, 0);
    assert.deepEqual(bad, [], "the controls and the state equal the drawn snapshot");

    // The thickness refusal over the held slab: 60 above the 50.0 maximum
    // refuses slab-incomplete, and the field goes back to the snapshot's
    // 10.
    await clearLog(page);
    await setThickness(page, 0, 10);
    const held = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10 });
    await waitReply(page, held.id, true);
    await waitPresented(page, 10);
    const slabFp = await pollFingerprint(page, 0, planeFp);
    bad = await snapshotMismatches(page, 0);
    assert.deepEqual(bad, [], "the held slab's controls and state equal its snapshot");
    await clearLog(page);
    await setThickness(page, 0, 60);
    const over = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 60 });
    const overRefused = await waitReply(page, over.id, false);
    assert.equal(overRefused.name, "slab-incomplete", "the over-thickness refusal names itself");
    bad = await snapshotMismatches(page, 0);
    assert.deepEqual(bad, [], "the thickness refusal restored every control and the state "
      + "to the snapshot, red with the thickness restore removed");
    assert.equal(await pollFingerprint(page, 0, slabFp), slabFp,
      "the held slab keeps showing through the thickness refusal");

    // The blend refusal: the reader's MIP pick and an over-thickness 60
    // land in one commit frame, one slab request refuses, and the select
    // goes back to the snapshot's Composite.
    await clearLog(page);
    await page.evaluate(() => {
      const vp = viewports[0];
      vp.dom.mprBlendSelect.value = "1";
      vp.dom.mprBlendSelect.dispatchEvent(new Event("change"));
      vp.dom.mprThickness.value = "60";
      vp.dom.mprThickness.dispatchEvent(new Event("change"));
    });
    const mip = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 60, blend: 1 });
    const mipRefused = await waitReply(page, mip.id, false);
    assert.equal(mipRefused.name, "slab-incomplete", "the refused MIP names its refusal");
    bad = await snapshotMismatches(page, 0);
    assert.deepEqual(bad, [], "the blend refusal restored every control and the state to "
      + "the snapshot, red with the blend restore removed");
    assert.equal(await pollFingerprint(page, 0, slabFp), slabFp,
      "the held slab keeps showing through the blend refusal");

    // The scroll refusal at thickness 0: the commit draws the plane
    // again, the plane request the scroll sent is refused by the wrapper,
    // and the index goes back to the snapshot's 6.
    await clearLog(page);
    await setThickness(page, 0, 0);
    const plane = await waitOutMatch(page, "plane", { viewport: 0, index: STILL });
    await waitReply(page, plane.id, true);
    await waitPresented(page, 0);
    assert.equal(await pollFingerprint(page, 0, planeFp), planeFp,
      "the plane at thickness 0 drew the still plane again");
    await page.evaluate(() => { window.__refusePlane = 7; });
    await page.evaluate(() => showIndex(viewports[0], 7));
    const scroll = await waitOutMatch(page, "plane", { viewport: 0, index: 7 });
    const scrollRefused = await waitReply(page, scroll.id, false);
    assert.equal(scrollRefused.name, "plane-out-of-range",
      "the held plane request answers the named refusal");
    bad = await snapshotMismatches(page, 0);
    assert.deepEqual(bad, [], "the scroll refusal restored every control and the state to "
      + "the snapshot, red with the index restore removed");
    assert.equal(await pollFingerprint(page, 0, planeFp), planeFp,
      "the drawn plane keeps showing through the scroll refusal");
    await page.evaluate(() => { window.__refusePlane = null; });

    // Review case A, a plane refused over a held slab: the thickness
    // commit to 0 sends the plane, the wrapper refuses it, and the field
    // goes back to the held slab's 10, the readout and the canvas the
    // held slab's own.
    await clearLog(page);
    await setThickness(page, 0, 10);
    const heldAgain = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10 });
    await waitReply(page, heldAgain.id, true);
    await waitPresented(page, 10);
    assert.equal(await pollFingerprint(page, 0, slabFp), slabFp,
      "the held slab drew the same bytes again");
    await page.evaluate(() => {
      window.__refusePlane = 6;
      const vp = viewports[0];
      vp.dom.mprThickness.value = "0";
      vp.dom.mprThickness.dispatchEvent(new Event("change"));
    });
    const overPlane = await waitOutMatch(page, "plane", { viewport: 0, index: STILL });
    const planeRefused = await waitReply(page, overPlane.id, false);
    assert.equal(planeRefused.name, "plane-out-of-range", "the refused plane names itself");
    bad = await snapshotMismatches(page, 0);
    assert.deepEqual(bad, [], "the refused plane over the held slab restored every control "
      + "and the state to the snapshot, review case A, red with the thickness "
      + "restore removed, the field left at 0");
    assert.equal((await slabWords(page, 0)).value, "10",
      "the field went back to the held slab's 10, review case A");
    assert.equal((await slabWords(page, 0)).readout, "3 samples, max 50.00 mm, drawn 10.00 mm",
      "the readout still names the held slab");
    assert.equal(await pollFingerprint(page, 0, slabFp), slabFp,
      "the held slab keeps showing through the refused plane, review case A");
    await page.evaluate(() => { window.__refusePlane = null; });
    // The disarm: the thickness commit to 0 draws the plane, the cell back
    // on the drawn plane for the mode case.
    await clearLog(page);
    await setThickness(page, 0, 0);
    const back = await waitOutMatch(page, "plane", { viewport: 0, index: STILL });
    await waitReply(page, back.id, true);
    await waitPresented(page, 0);
    assert.equal(await pollFingerprint(page, 0, planeFp), planeFp,
      "the plane drew after the disarm, the cell not wedged");

    // Review case C, a refused plane after a mode switch: the sagittal
    // request at the entry centre 24 refuses, and the mode select, the
    // letters and the state go back to the drawn axial plane.
    await clearLog(page);
    await page.evaluate(() => { window.__refusePlane = 24; });
    await mode(page, 0, "sagittal");
    const sagittal = await waitOutMatch(page, "plane", { viewport: 0, mode: 2, index: 24 });
    const modeRefused = await waitReply(page, sagittal.id, false);
    assert.equal(modeRefused.name, "plane-out-of-range",
      "the refused mode switch names its refusal");
    bad = await snapshotMismatches(page, 0);
    assert.deepEqual(bad, [], "the refused mode switch restored every control and the "
      + "state to the snapshot, review case C, red with the mode restore "
      + "removed, the sagittal mode left on the cell");
    assert.equal(await pollFingerprint(page, 0, planeFp), planeFp,
      "the drawn axial plane keeps showing through the refused mode switch");
    const letters = await page.evaluate((c) => {
      const vp = viewports[c];
      const want = vp.mprShownSnap.facts.letters;
      return [vp.dom.edges.left.textContent, vp.dom.edges.right.textContent,
        vp.dom.edges.top.textContent, vp.dom.edges.bottom.textContent]
        .every((word, at) => word === want[at]);
    }, 0);
    assert.ok(letters, "the letters were repainted from the snapshot's facts, review case C");
    await page.evaluate(() => { window.__refusePlane = null; });

    // Review case B, a refused oblique angle change: the oblique entry
    // draws at the carried index, the horizontal commit to 20 refuses,
    // and the field and the state go back to the drawn 0.
    await clearLog(page);
    await mode(page, 0, "oblique");
    const oblique = await waitOutMatch(page, "plane", { viewport: 0, mode: 4 });
    await waitReply(page, oblique.id, true);
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);
    const obliqueFp = await fingerprint(page, 0);
    bad = await snapshotMismatches(page, 0);
    assert.deepEqual(bad, [], "the oblique entry's controls and state equal its snapshot");
    const obliqueIndex = await page.evaluate((c) => viewports[c].mprShownSnap.index, 0);
    await page.evaluate((i) => { window.__refusePlane = i; }, obliqueIndex);
    await setAngle(page, 0, "x", 20);
    const turned = await waitOutMatch(page, "plane", { viewport: 0, horizontal: 20 });
    const angleRefused = await waitReply(page, turned.id, false);
    assert.equal(angleRefused.name, "plane-out-of-range",
      "the refused angle change names its refusal");
    bad = await snapshotMismatches(page, 0);
    assert.deepEqual(bad, [], "the refused horizontal angle restored every control and the "
      + "state to the snapshot, review case B, red with the angle restore "
      + "removed, the 20 left in the field");
    assert.equal(await pollFingerprint(page, 0, obliqueFp), obliqueFp,
      "the drawn oblique plane keeps showing through the refused angle");
    // The vertical angle the same way, the row's final comparison polled
    // like pollFingerprint, N1.
    await page.evaluate((i) => { window.__refusePlane = i; }, obliqueIndex);
    await setAngle(page, 0, "y", -10);
    const tilted = await waitOutMatch(page, "plane", { viewport: 0, vertical: -10 });
    const verticalRefused = await waitReply(page, tilted.id, false);
    assert.equal(verticalRefused.name, "plane-out-of-range",
      "the refused vertical angle names its refusal");
    bad = await snapshotMismatches(page, 0);
    assert.deepEqual(bad, [], "the refused vertical angle restored every control and the "
      + "state to the snapshot, red with the angle restore removed");
    assert.equal(await pollFingerprint(page, 0, obliqueFp), obliqueFp,
      "the drawn oblique plane keeps showing through the refused vertical "
      + "angle, the row's final comparison polled, N1");
    await page.evaluate(() => { window.__refusePlane = null; });
    console.log("f-253-snapshot-restore: every control's refusal restored the drawn snapshot");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-superseded-refusal, D1 of slice 5 review pass 5, on the GPU: a
 * refusal of a request the cell has already superseded never restores.
 * Over a held 10 mm slab, 60 and 20 are committed in two flushes before
 * either reply, the page's own frame flush called twice so both requests
 * are in flight when the first reply lands, deterministic rather than a
 * race on the worker's latency. The real worker refuses 60 above the
 * 50.0 mm maximum and draws 20 in order. Afterwards the canvas readout,
 * the Thickness field and the cell state all name 20, and the next scroll
 * sends a slab at 20. Red with the send sequence check dropped, the
 * older refusal then putting the field and the state back to 10 under a
 * canvas showing 20.
 */
async function observeSupersededRestore(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);
    await clearLog(page);
    await setThickness(page, 0, 10);
    const held = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10 });
    await waitReply(page, held.id, true);
    await waitPresented(page, 10);
    await clearLog(page);
    await page.evaluate(() => {
      const vp = viewports[0];
      vp.dom.mprThickness.value = "60";
      vp.dom.mprThickness.dispatchEvent(new Event("change"));
      volumeFlush();
      vp.dom.mprThickness.value = "20";
      vp.dom.mprThickness.dispatchEvent(new Event("change"));
      volumeFlush();
    });
    const over = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 60 });
    const twenty = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 20 });
    const overRefused = await waitReply(page, over.id, false);
    assert.equal(overRefused.name, "slab-incomplete", "the over-thickness 60 refuses by name");
    await waitReply(page, twenty.id, true);
    await waitPresented(page, 20);
    // PS3.3 C.7.6.2 Table C.7-10: the axial step is 5.0 mm, so 20 mm at
    // the still index 6 counts floor(20 / 5) + 1 = 5 samples under the
    // 50.0 mm maximum.
    await page.waitForFunction(() => viewports[0].dom.mprSlabReadout.textContent
      === "5 samples, max 50.00 mm, drawn 20.00 mm", null, { timeout: 20000 });
    const words = await slabWords(page, 0);
    assert.equal(words.value, "20",
      "the Thickness field names the drawn 20, red with the send sequence check dropped");
    const cell = await state(page, 0);
    assert.equal(cell.thickness, 20,
      "the cell's thickness is the drawn 20, red with the send sequence check dropped");
    const bad = await snapshotMismatches(page, 0);
    assert.deepEqual(bad, [], "every control and the state equal the drawn 20's snapshot");
    // The next scroll carries the drawn thickness.
    await clearLog(page);
    await page.evaluate(() => showIndex(viewports[0], 5));
    const next = await waitOutMatch(page, "slab", { viewport: 0, index: 5 });
    assert.equal(next.thicknessMm, 20, "the next scroll sends a slab at the drawn 20");
    await waitReply(page, next.id, true);
    console.log("f-253-superseded-refusal: the older refusal left the drawn 20 standing");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-acquired-restore, D2 of slice 5 review pass 5, on the GPU: a
 * refusal on an acquired snapshot puts the stack image back. In acquired
 * mode a scroll writes the stack image index before the request goes out,
 * so the restore returns it to the image the acquired plane showed. A
 * refused scroll from image 0 to image 1 returns the image index to 0 and
 * the next wheel step goes to image 1's staged position, never past it.
 * A refused switch from acquired to axial returns the acquired mode and
 * the image it showed, so the stack return opens on image 0 rather than
 * the refused axial centre 6. Red with the old restore that left the
 * image index alone on an acquired snapshot.
 */
async function observeAcquiredRestore(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "acquired");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);
    const start = await page.evaluate(() => viewports[0].viewIndex);
    assert.equal(start, 0, "the acquired plane opens on the stack's image 0");
    const staged = await page.evaluate(() => [0, 1].map((n) => volumeStagedPosition(seriesOf(viewports[0]), n)));
    assert.notEqual(staged[0], staged[1], "images 0 and 1 stage at two positions");
    const drawnFp = await fingerprint(page, 0);

    // The refused scroll from image 0 to image 1.
    await clearLog(page);
    await page.evaluate((i) => { window.__refusePlane = i; }, staged[1]);
    await page.evaluate(() => showIndex(viewports[0], 1));
    const scroll = await waitOutMatch(page, "plane", { viewport: 0, index: staged[1] });
    await waitReply(page, scroll.id, false);
    await page.evaluate(() => { window.__refusePlane = null; });
    const afterScroll = await page.evaluate(() => ({
      index: viewports[0].mprIndex, viewIndex: viewports[0].viewIndex,
    }));
    assert.equal(afterScroll.index, staged[0], "the still index is the drawn image's staged position");
    assert.equal(afterScroll.viewIndex, 0,
      "the refused acquired scroll returned the image index to 0, red with the old acquired branch");
    assert.equal(await pollFingerprint(page, 0, drawnFp), drawnFp,
      "the drawn acquired plane keeps showing through the refused scroll");
    // The next wheel step forward goes to image 1, not image 2.
    await clearLog(page);
    const box = await page.locator('.cell[data-cell="0"]').boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.wheel(0, 120);
    const step = await waitOutMatch(page, "plane", { viewport: 0 });
    assert.equal(step.index, staged[1],
      "the next wheel step sends image 1's staged position, red with the old acquired branch");
    await waitReply(page, step.id, true);
    await waitPresented(page, 0);
    // Back on image 0 for the mode case.
    await clearLog(page);
    await page.evaluate(() => showIndex(viewports[0], 0));
    const home = await waitOutMatch(page, "plane", { viewport: 0, index: staged[0] });
    await waitReply(page, home.id, true);
    await waitPresented(page, 0);
    assert.equal(await pollFingerprint(page, 0, drawnFp), drawnFp, "image 0 drew again");

    // The refused switch from acquired to axial, the axial centre 6.
    await clearLog(page);
    await page.evaluate((i) => { window.__refusePlane = i; }, STILL);
    await mode(page, 0, "axial");
    const axial = await waitOutMatch(page, "plane", { viewport: 0, mode: 1, index: STILL });
    await waitReply(page, axial.id, false);
    await page.evaluate(() => { window.__refusePlane = null; });
    const afterMode = await page.evaluate(() => ({
      mode: viewports[0].mprMode, select: viewports[0].dom.mprSelect.value,
      index: viewports[0].mprIndex, viewIndex: viewports[0].viewIndex,
    }));
    assert.equal(afterMode.mode, "acquired", "the refused switch returned the acquired mode");
    assert.equal(afterMode.select, "acquired", "the mode select reads acquired again");
    assert.equal(afterMode.index, staged[0], "the still index is image 0's staged position");
    assert.equal(afterMode.viewIndex, 0,
      "the refused switch returned the image the acquired plane showed, red with the old acquired branch");
    assert.equal(await pollFingerprint(page, 0, drawnFp), drawnFp,
      "the drawn acquired plane keeps showing through the refused switch");
    // The stack return opens on the image the acquired plane showed.
    await mode(page, 0, "stack");
    await page.waitForFunction(() => !viewports[0].mprMode);
    assert.equal(await page.evaluate(() => viewports[0].viewIndex), 0,
      "the stack return opens on image 0, the image the acquired plane showed");
    console.log("f-253-acquired-restore: the refused scroll and switch restored the stack image");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-turn-restore, D3 of slice 5 review pass 5, on the GPU: a refused
 * mode switch keeps the reader's planar turn. The planar rotate tool turns
 * the axial plane 90 degrees in nine 10 degree wheel notches, the switch
 * to sagittal resets the turn and is refused, and the wrap's transform and
 * the cell's rotation come back at the turn. Two switches before the
 * reply, sagittal then coronal in one frame, keep the turn the same way,
 * the second switch finding the cell already off the drawn mode. A
 * refused scroll inside the drawn mode leaves the reader's current turn
 * alone, the reader's own turn having reached the drawn snapshot. Red
 * with the rotation restore dropped, and red at the refused scroll with
 * the reader's turn kept out of the snapshot.
 */
async function observeTurnRestore(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);
    const turn = () => page.evaluate(() => ({
      rotation: viewports[0].rotation, transform: viewports[0].dom.mprWrap.style.transform,
      mode: viewports[0].mprMode,
    }));
    await page.evaluate(() => setTool("rotate-planar"));
    const box = await page.locator('.cell[data-cell="0"]').boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    for (let notch = 1; notch <= 9; notch += 1) {
      await page.mouse.wheel(0, 120);
      await page.waitForFunction((want) => viewports[0].rotation === want, notch * 10);
    }
    assert.deepEqual(await turn(), { rotation: 90, transform: "rotate(90deg)", mode: "axial" },
      "the planar rotate tool turned the axial plane 90 degrees");

    // One refused switch: sagittal at its centre 24.
    await clearLog(page);
    await page.evaluate(() => { window.__refusePlane = 24; });
    await mode(page, 0, "sagittal");
    const sagittal = await waitOutMatch(page, "plane", { viewport: 0, mode: 2, index: 24 });
    await waitReply(page, sagittal.id, false);
    await page.evaluate(() => { window.__refusePlane = null; });
    assert.deepEqual(await turn(), { rotation: 90, transform: "rotate(90deg)", mode: "axial" },
      "the refused switch put the turn back, red with the rotation restore dropped");

    // Two switches before the reply: sagittal then coronal in one frame,
    // so one coronal request at its centre 16 goes out and is refused.
    await clearLog(page);
    await page.evaluate(() => {
      window.__refusePlane = 16;
      const select = viewports[0].dom.mprSelect;
      select.value = "sagittal";
      select.dispatchEvent(new Event("change"));
      select.value = "coronal";
      select.dispatchEvent(new Event("change"));
    });
    const coronal = await waitOutMatch(page, "plane", { viewport: 0, mode: 3, index: 16 });
    await waitReply(page, coronal.id, false);
    await page.evaluate(() => { window.__refusePlane = null; });
    assert.deepEqual(await turn(), { rotation: 90, transform: "rotate(90deg)", mode: "axial" },
      "two switches before the refusal kept the turn");

    // A refused scroll inside the drawn mode, after the reader turned the
    // plane one more notch, leaves that turn alone.
    await page.mouse.wheel(0, 120);
    await page.waitForFunction(() => viewports[0].rotation === 100);
    await clearLog(page);
    await page.evaluate(() => { window.__refusePlane = 7; });
    await page.evaluate(() => showIndex(viewports[0], 7));
    const scroll = await waitOutMatch(page, "plane", { viewport: 0, index: 7 });
    await waitReply(page, scroll.id, false);
    await page.evaluate(() => { window.__refusePlane = null; });
    assert.deepEqual(await turn(), { rotation: 100, transform: "rotate(100deg)", mode: "axial" },
      "a refused scroll inside the drawn mode left the reader's turn alone, red with the reader's turn kept out of the snapshot");
    assert.equal(await page.evaluate(() => viewports[0].mprIndex), STILL,
      "the refused scroll restored the drawn still index");
    console.log("f-253-turn-restore: the refused switches kept the planar turn");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * f-253-turn-snapshot, D1 of slice 5 review pass 6, on the GPU: the drawn
 * snapshot records the turn the shown picture is displayed at, so every
 * refusal of the cell's newest request shows the picture at that turn.
 * The planar rotate tool turns the axial plane 90 degrees. A switch to
 * sagittal and back to axial in one frame sends one axial request, which
 * is refused, and the held axial plane comes back at 90. Then sagittal
 * and coronal go out in two frames, the worker draws sagittal, and the
 * coronal refusal, answered in the worker's order after the sagittal
 * reply, leaves the cell on sagittal at its own turn 0, never the axial
 * 90. A drag rotate while a further switch is held turns the shown
 * sagittal picture, and that switch's refusal shows it at the dragged
 * turn. Red with the snapshot's turn restore dropped, with the mode
 * switch's reset written into the snapshot, and at the held switch with
 * the reader's turn kept to the snapshot's mode.
 */
async function observeTurnSnapshot(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true, args: GPU_ARGS });
  try {
    const page = await openPage(browser, url, { folder });
    await pickSeries(page, 0, 1);
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await waitPresented(page, 0);
    await waitPlaneSettled(page, 0);
    const turn = () => page.evaluate(() => ({
      rotation: viewports[0].rotation, transform: viewports[0].dom.mprWrap.style.transform,
      mode: viewports[0].mprMode,
    }));
    await page.evaluate(() => setTool("rotate-planar"));
    const box = await page.locator('.cell[data-cell="0"]').boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    for (let notch = 1; notch <= 9; notch += 1) {
      await page.mouse.wheel(0, 120);
      await page.waitForFunction((want) => viewports[0].rotation === want, notch * 10);
    }
    assert.deepEqual(await turn(), { rotation: 90, transform: "rotate(90deg)", mode: "axial" },
      "the planar rotate tool turned the axial plane 90 degrees");

    // Away to sagittal and back to axial in one frame: one axial request
    // at the still index goes out and is refused.
    await clearLog(page);
    await page.evaluate((still) => {
      window.__refusePlane = still;
      const select = viewports[0].dom.mprSelect;
      select.value = "sagittal";
      select.dispatchEvent(new Event("change"));
      select.value = "axial";
      select.dispatchEvent(new Event("change"));
    }, STILL);
    const axial = await waitOutMatch(page, "plane", { viewport: 0, mode: 1, index: STILL });
    await waitReply(page, axial.id, false);
    await page.evaluate(() => { window.__refusePlane = null; });
    assert.deepEqual((await outRequests(page)).map((m) => [m.kind, m.mode, m.index]),
      [["plane", 1, STILL]], "the away and back switch sent the one axial request");
    assert.deepEqual(await turn(), { rotation: 90, transform: "rotate(90deg)", mode: "axial" },
      "the refused axial request showed the held axial plane at its 90, red with the turn restore dropped");
    // The turn re-fits the canvas box and the worker redraws at the new
    // extent on its own schedule, so a fingerprint taken after the turn
    // races that redraw. The one refused request above is the witness that
    // nothing else was drawn, and the snapshot still names the axial plane.
    assert.equal(await page.evaluate(() => viewports[0].mprShownSnap.mode), "axial",
      "the held axial plane stays the shown picture");

    // Sagittal, then coronal in the next frame before either reply. The
    // worker draws sagittal at its centre 24 and the coronal request at
    // its centre 16 is refused after the sagittal reply.
    await clearLog(page);
    await page.evaluate(() => {
      window.__refuseInOrder = 16;
      const select = viewports[0].dom.mprSelect;
      select.value = "sagittal";
      select.dispatchEvent(new Event("change"));
      volumeFlush();
      select.value = "coronal";
      select.dispatchEvent(new Event("change"));
      volumeFlush();
    });
    const sagittal = await waitOutMatch(page, "plane", { viewport: 0, mode: 2, index: 24 });
    const coronal = await waitOutMatch(page, "plane", { viewport: 0, mode: 3, index: 16 });
    await waitReply(page, sagittal.id, true);
    await waitReply(page, coronal.id, false);
    await page.evaluate(() => { window.__refuseInOrder = null; });
    assert.deepEqual(await turn(), { rotation: 0, transform: "none", mode: "sagittal" },
      "the refused coronal request left the drawn sagittal plane at its own turn 0, never the axial 90");
    assert.equal(await page.evaluate(() => viewports[0].mprIndex), 24,
      "the refused coronal request restored the drawn sagittal still index");
    assert.deepEqual(await snapshotMismatches(page, 0), [],
      "every control and the cell's state equal the drawn sagittal snapshot");

    // A reader turn while a switch is pending, the lead's correction after
    // slice 5 review pass 6: the canvas still shows the drawn sagittal
    // plane, so a drag rotate turns that picture. The switch to coronal
    // is held, the reader drags a quarter turn about the cell centre, and
    // the coronal refusal shows the sagittal plane at the dragged turn.
    await clearLog(page);
    await page.evaluate(() => { window.__refuseHeld = 16; });
    await mode(page, 0, "coronal");
    const held = await waitOutMatch(page, "plane", { viewport: 0, mode: 3, index: 16 });
    await page.waitForFunction(() => viewports[0].rotation === 0);
    const cell = await page.locator('.cell[data-cell="0"]').boundingBox();
    const cx = cell.x + cell.width / 2;
    const cy = cell.y + cell.height / 2;
    await page.mouse.move(cx + 100, cy);
    await page.mouse.down();
    for (let step = 1; step <= 9; step += 1) {
      const angle = (step / 9) * (Math.PI / 2);
      await page.mouse.move(cx + 100 * Math.cos(angle), cy + 100 * Math.sin(angle));
    }
    await page.mouse.up();
    await page.waitForFunction(() => viewports[0].rotation !== 0);
    const dragged = await page.evaluate(() => viewports[0].rotation);
    assert.equal(await page.evaluate(() => viewports[0].mprMode), "coronal",
      "the drag landed while the coronal switch was pending");
    await page.evaluate(() => { window.__refuseHeld = null; window.__releaseRefusals(); });
    await waitReply(page, held.id, false);
    assert.deepEqual(await turn(), { rotation: dragged, transform: `rotate(${dragged}deg)`, mode: "sagittal" },
      "the refused switch showed the sagittal plane at the reader's latest turn, red with the mode condition on the reader's turn");
    // The turn re-fits the canvas box, so the bitmap is redrawn at the new
    // extent and a fingerprint is no witness here. The witness is that the
    // held coronal request was the only plane or slab request and the
    // snapshot still names the drawn sagittal plane.
    assert.deepEqual((await outRequests(page)).map((m) => [m.kind, m.mode, m.index]),
      [["plane", 3, 16]], "the held coronal request was the only plane request");
    assert.equal(await page.evaluate(() => viewports[0].mprShownSnap.mode), "sagittal",
      "the drawn sagittal plane stays the shown picture");
    console.log("f-253-turn-snapshot: the refusals showed the drawn picture at its own turn");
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
 * on every presented frame. A mode change inside MPR at the equal held
 * thickness, D2 of slice 5 review pass 2, is a change to the held slab's
 * charge, the axial stamp 48 by 32 by 3 against the sagittal 32 by 12 by
 * 11, so the neighbour's maximum is re-read with the thickness unmoved.
 * Red with the re-read gate keyed on the thickness alone.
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
    // Cell 0's canvas settles at its fitted rect before the slab: the
    // settle's own redraw presents the plane's drawn 0, and a settle that
    // landed after the slab's presented 10 would re-mark the re-read
    // inside the drag's quiet window, the race this row exists to refuse.
    await waitPlaneSettled(page, 0);
    await setThickness(page, 0, 10);
    const slab = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10 });
    await waitReply(page, slab.id, true);
    await waitPresented(page, 10);
    // Cell 1's pass 6 re-read: the held slab's arrival marked it once, the
    // equal plane request answering with the fresh maximum. The log was
    // never cleared, so cell 1's own entry plane request already stands in
    // it, and the wait requires a cell 1 plane sent after the first
    // presented 10, the ordering the row's second half uses, S1 of slice 5
    // review pass 5. The wait for that re-read's reply ends the marked
    // window, so the drag's count starts clean.
    const rereadHandle = await page.waitForFunction(() => {
      const entries = window.__log;
      const presented = entries.findIndex((entry) => entry.dir === "in"
        && entry.m.kind === "events"
        && entry.m.events.some((event) => event.kind === "presented"
          && Number(event.slabThickness) === 10));
      if (presented < 0) return false;
      const reread = entries.find((entry, at) => at > presented && entry.dir === "out"
        && entry.m.kind === "plane" && entry.m.viewport === 1);
      return reread ? reread.m.id : false;
    }, null, { timeout: 20000 });
    const rereadId = await rereadHandle.jsonValue();
    await waitReply(page, rereadId, true);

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

    // D2, slice 5 review pass 2: the axial to sagittal switch at the
    // equal held thickness re-presents the same 10 mm and still marks the
    // neighbour's re-read, the charge moving with the mode. The switch's
    // own slab request in the new mode is answered first, and the re-read
    // is required after the re-presented 10, the ordering the pass 6 row
    // requires, so an earlier stray plane cannot stand in for it.
    await clearLog(page);
    await mode(page, 0, "sagittal");
    const sag = await waitOutMatch(page, "slab", { viewport: 0, thicknessMm: 10, mode: 2 });
    const sagReply = await waitReply(page, sag.id, true);
    // PS3.3 C.7.6.2 Table C.7-10: the sagittal step is the 1.0 mm column
    // step, thickness 10 mm counts floor(10 / 1) + 1 = 11 samples, the
    // charge the mode change moves against the axial 3.
    assert.equal(sagReply.sampleCount, 11,
      "the sagittal slab at 10 mm counts 11 samples over the 1.0 mm step, "
      + "the charge the mode change moves against the axial 3");
    const modeReread = await page.waitForFunction(([request, residency]) => {
      const entries = window.__log;
      const sent = entries.findIndex((entry) => entry.dir === "out" && entry.m.id === request.id);
      if (sent < 0) return false;
      // A later resize can present the same slab again without changing
      // the charged identity. The first matching presentation owns the
      // maximum re-read, even if Chromium drains another one afterward.
      const presented = entries.findIndex((entry, at) => at > sent && entry.dir === "in"
        && entry.m.kind === "events"
        && entry.m.events.some((event) => event.kind === "presented"
          && event.viewport === request.viewport && event.residency === residency
          && event.mode === request.mode && event.index === request.index
          && event.horizontal === Math.fround(request.horizontal) && event.vertical === Math.fround(request.vertical)
          && event.slabThickness === 10));
      if (presented < 0) return false;
      const reread = entries.find((entry, at) => at > presented && entry.dir === "out"
        && entry.m.kind === "plane" && entry.m.viewport === 1);
      return reread ? reread.m.id : false;
    }, [sag, sagReply.residencyId], { timeout: 20000 }).catch(async (error) => {
      const trace = (await log(page)).filter(({ m }) => ["slab", "plane", "events"].includes(m.kind));
      console.log("f-253-max-quiet mode-switch trace", JSON.stringify(trace));
      throw error;
    });
    await waitReply(page, await modeReread.jsonValue(), true);
    console.log("f-253-max-quiet: the equal-thickness mode switch re-read the neighbour");
    await page.close();
  } finally {
    await browser.close();
  }
}

/**
 * The DICOMweb cell, AC24, over the pinned viewer and the synthetic
 * upstream: a remote series with only one slice refuses MPR admission by
 * name. The accepted stack remains visible, the slab controls are hidden
 * after the refusal, and no slice bytes or plane work reach the worker.
 */
async function observeRemote(url, chromium) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, deviceScaleFactor: 1 });
    page.setDefaultTimeout(30000);
    page.on("pageerror", (e) => console.log("pageerror", String(e)));
    await page.addInitScript(INSTRUMENT);
    await page.goto(url);
    await page.waitForSelector("#source-dicomweb", { state: "visible" });
    await page.click("#source-dicomweb");
    await page.locator("#remote-list button", { hasText: REMOTE_STUDY }).first().click();
    await page.locator("#remote-list button", { hasText: REMOTE_SERIES }).first().click();
    await page.locator("#remote-list button", { hasText: REMOTE_INSTANCE }).first().click();
    await page.waitForFunction(() => !document.getElementById("remote-display").disabled);
    await page.click("#remote-display");
    await page.waitForFunction(() => Boolean(viewports[0] && viewports[0].remoteDisplayed));

    await mode(page, 0, "axial");
    await page.waitForFunction(() => (document.getElementById("status").textContent || "")
      .includes("The DICOMweb series needs at least two slices including the displayed image."), null, { timeout: 10000 });
    const left = await state(page, 0);
    assert.equal(left.mode, null, "the refused entry leaves the cell in Stack");
    assert.equal(await page.evaluate(() => viewports[0].remoteDisplayed && !viewports[0].dom.remoteWrap.hidden),
      true, "the mounted remote stack remains visible");
    const words = await slabWords(page, 0);
    assert.equal(words.thicknessHidden, true,
      "the thickness control is absent outside an MPR mode, the remote cell's refusal, AC24");
    assert.equal(words.blendHidden, true,
      "the blend control is absent outside an MPR mode, the remote cell's refusal, AC24");
    const work = (await log(page)).filter(entry => entry.dir === "out" &&
      ["bytes", "construct", "plane", "slab"].includes(entry.m.kind));
    assert.deepEqual(work, [], "the incomplete remote series sends no bytes or plane work");
    console.log("the remote row: the single-slice refusal keeps the remote stack and submits no volume work");
    await page.close();
  } finally {
    await browser.close();
  }
}

async function observeRemoteFourBlends(binary, chromium, runId) {
  const port = await freePort();
  const instances = Array.from({ length: SLICES }, (_, k) => {
    const uid = `${SLAB}.${k + 1}`;
    return { uid, part10: slabSlice({ uid, k, encodeUid: ui }) };
  });
  const selected = instances[STILL].uid;
  const identity = [STUDY, SLAB, selected];
  const upstream = await startSyntheticDicomweb({
    origin: `http://127.0.0.1:${port}`, study: STUDY, series: SLAB, instances,
  });
  const getInstances = () => upstream.requests.filter(entry => entry.method === "GET" &&
    entry.path.startsWith(`/dicom-web/studies/${STUDY}/series/${SLAB}/instances/`))
    .map(entry => entry.path.split("/").at(-1)).sort();
  let browser, viewer;
  try {
    viewer = await startViewer(binary, { OCELLI_PORT: String(port),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url, OCELLI_VIEWER_WADO_URI_URL: upstream.url + "/wado" });
    const receipt = await createRemoteSlabReceipt({ runId, binary, viewerUrl: viewer.url,
      assets: runId ? JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) : null });
    browser = await chromium.launch({ headless: true, args: GPU_ARGS });
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, deviceScaleFactor: 1 });
    await page.addInitScript(INSTRUMENT);
    const devices = await countGpu(page, receipt, "A");
    await page.goto(viewer.url);
    await page.click("#source-dicomweb");
    for (const uid of identity) await page.locator("#remote-list button", { hasText: uid }).first().click();
    await page.click("#remote-display");
    const acquiredOwner = async () => {
      const match = await page.waitForFunction(ids => {
        const vp = viewports[0], source = remoteOwnerAt(vp);
        if (!source || !vp.remoteDisplayed || vp.dom.remoteWrap.hidden || source.publishedFrame !== 0 ||
            source.frameFailed || [source.identity.studyUid, source.identity.seriesUid, source.identity.instanceUid]
              .some((value, index) => value !== ids[index])) return null;
        return { ownership: [source.spawn, source.epoch, source.loadToken], frame: source.publishedFrame };
      }, identity);
      try { return await match.jsonValue(); } finally { await match.dispose(); }
    };
    const acquired = await acquiredOwner();
    await mode(page, 0, "axial");
    await waitFacts(page, 0, 45000);
    await waitPlaneSettled(page, 0);
    await observedSlab(page, null, identity);
    const instanceGets = getInstances();
    // Capture the staging address before clearing the standing worker log.
    // No bodies are retained here, only the known synthetic identity and its ACK.
    const wire = await log(page);
    const staged = wire.filter(entry => entry.dir === "out" && entry.m.kind === "remote-bytes").map(({ m }) => {
      const ack = wire.find(entry => entry.dir === "in" && entry.m.kind === "status" && entry.m.id === m.id)?.m;
      return { id: m.id, index: m.index, series: m.series, identity: m.expected,
        ack: ack && { id: ack.id, index: ack.index, series: ack.series, ok: ack.ok } };
    });
    const extent = await page.evaluate(() => ({ width: viewports[0].mprCanvas.width, height: viewports[0].mprCanvas.height }));
    const points = [[24, 16], [6, 6], [42, 26]].map(([c, r]) => axialAt(extent, c, r));
    await receipt.reach(page);
    const frames = [];
    for (const [blend, byte] of [COMPOSITE_BYTE, MIP_BYTE, MINIP_BYTE, AVERAGE_BYTE].entries()) {
      await clearLog(page);
      if (blend === 0) await setThickness(page, 0, 10);
      else await setBlend(page, 0, String(blend));
      const sent = await waitOutMatch(page, "slab", { viewport: 0, blend, thicknessMm: 10, mode: 1, index: STILL });
      const reply = await waitReply(page, sent.id, true);
      await observedSlab(page, sent, identity);
      const bytes = await pollBytes(page, 0, points, byte);
      frames.push(await sampleSlab(page, sent, reply, bytes, identity));
      assert.equal((await outSlabs(page)).length, 1, "one slab command per ordinary control move");
    }
    const { owner } = frames.at(-1);
    const provider = await receipt.provider(page, "A", owner);
    const afterGets = getInstances();
    await mode(page, 0, "stack");
    const returned = await acquiredOwner();
    await receipt.finish({ identity, acquired, returned, owner, provider, devices, frames, instanceGets, afterGets, staged });
  } finally {
    try { await browser?.close(); }
    finally {
      try { if (viewer) await stopByPid(viewer.pid); }
      finally { await upstream.close(); }
    }
  }
}

async function main() {
  const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  const hosted = process.env.OCELLI_F262_HOSTED_SLAB_CPU;
  const hostedCpu = hosted === "1";
  if (hosted !== undefined) {
    assert(hostedCpu && runId, "hosted CPU slab requires its bound named invocation");
    assert.deepEqual(process.argv.slice(2), [], "hosted CPU slab must use the registered default invocation");
  }
  ensureVolumeModule();
  const { chromium } = await loadPlaywright();
  const forcedWebGl = process.argv.includes("--tier-b");
  if (process.argv.includes("--remote-four-blends")) {
    assert.deepEqual(process.argv.slice(2), ["--remote-four-blends"]);
    const binary = runId ? process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY : await ensureViewerBinary("release", true);
    assert(binary, "remote slab needs a matched native viewer");
    await observeRemoteFourBlends(binary, chromium, runId);
    return;
  }
  if (runId) assert.deepEqual(process.argv.slice(2), forcedWebGl ? ["--tier-b"] : [],
    "named slab evidence requires the exact registered default or forced WebGL2 invocation");
  const binary = runId ? process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY : await ensureViewerBinary("release", true);
  assert(binary, "named slab evidence requires the pinned native viewer");
  let receipt;
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f253-slab-"));
  const seriesFolder = mkdtempSync(join(tmpdir(), "ocelli-f253-slab2-"));
  const server = await startViewer(binary);
  console.log(`viewer ${server.url} pid ${server.pid}`);
  try {
    writeFolder(folder);
    if (runId) receipt = await createSlabReceipts({ runId, binary, viewerUrl: server.url, forcedWebGl, hostedCpu,
      assets: JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) });
    if (process.argv.includes("--max-quiet")) {
      await observeMaxQuiet(server.url, chromium, folder);
      console.log("f-253-max-quiet: all asserted");
      return;
    }
    if (forcedWebGl) {
      await observePrimary(server.url, chromium, folder, true, receipt);
      await observeSurface(server.url, chromium, folder, true);
      console.log("the tier B slab and surface rows: all asserted");
      await receipt?.finish();
      return;
    }
    if (!hostedCpu) writeTwoSeries(seriesFolder);
    await observeTierSlab(server.url, chromium, folder, receipt);
    console.log("the tier C rows: all asserted");
    await observeTierRestore(server.url, chromium, folder);
    console.log("f-253-tier-restore: all asserted");
    if (!hostedCpu) {
      await observePlaneRestore(server.url, chromium, folder);
      console.log("f-253-plane-restore: all asserted");
      await observeSnapshotRestore(server.url, chromium, folder);
      console.log("f-253-snapshot-restore: all asserted");
      await observeSupersededRestore(server.url, chromium, folder);
      console.log("f-253-superseded-refusal: all asserted");
      await observeAcquiredRestore(server.url, chromium, folder);
      console.log("f-253-acquired-restore: all asserted");
      await observeTurnRestore(server.url, chromium, folder);
      console.log("f-253-turn-restore: all asserted");
      await observeTurnSnapshot(server.url, chromium, folder);
      console.log("f-253-turn-snapshot: all asserted");
      await observePrimary(server.url, chromium, folder, false, receipt);
      console.log("f-253-primary: all asserted");
      await observeSurface(server.url, chromium, folder);
      console.log("f-253-surface: all asserted");
      await observeReuse(server.url, chromium, folder);
      console.log("f-253-reuse: all asserted");
      await observeRefusal(server.url, chromium, folder);
      console.log("f-253-refusal-retry: all asserted");
      await observeProbe(server.url, chromium, folder);
      console.log("the probe row: all asserted");
      await observeOblique(server.url, chromium, folder);
      console.log("the oblique row: all asserted");
      await observeDrawnRestore(server.url, chromium, folder);
      console.log("f-253-drawn-restore: all asserted");
      await observeOwnership(server.url, chromium, folder, seriesFolder);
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
    }
    // The DICOMweb row's viewer is pinned to a port chosen before the
    // upstream starts, because the upstream's CORS origin is that viewer
    // origin, histogram.mjs's own rule.
    const remotePort = await freePort();
    const upstream = await startSyntheticDicomweb({
      origin: `http://127.0.0.1:${remotePort}`,
      study: REMOTE_STUDY,
      series: REMOTE_SERIES,
      instances: [{ uid: REMOTE_INSTANCE, part10: remoteInstance() }],
    });
    const remoteViewer = await startViewer(binary, {
      OCELLI_PORT: String(remotePort),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url,
      OCELLI_VIEWER_WADO_URI_URL: `${upstream.url}/wado`,
    });
    console.log(`remote viewer ${remoteViewer.url} pid ${remoteViewer.pid}`);
    try {
      await observeRemote(remoteViewer.url, chromium);
    } finally {
      await stopByPid(remoteViewer.pid);
      await upstream.close();
    }
    if (receipt) await receipt.finish();
  } finally {
    await stopByPid(server.pid);
    rmSync(folder, { recursive: true, force: true });
    rmSync(seriesFolder, { recursive: true, force: true });
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.stack : String(error));
    process.exitCode = 1;
  });
}
