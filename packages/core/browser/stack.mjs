// F-300 AC18. The packaged stack workers on real glue in real Chromium.
//
// One decode pool of two packaged decode workers and three packaged render
// workers, one per view under D-36, each drawing into its own
// OffscreenCanvas on the CPU raster. Each view fetches one synthetic Part 10
// instance by URL through `postStackFetch`, and the drawn bytes are read
// off the canvas and compared with the hand values below.
//
// - VOI LUT, PS3.3 C.11.2 and C.11.2.1.1, AC6: a 6 by 1 signed instance
//   storing -3, -2, -1, 0, 1, 2, rescale 1 and 0, Window 40/400 and a VOI
//   LUT Sequence item, 8-bit entries, first mapped -2, data 0, 85, 170, 255.
//   The item wins over the pair and maps the modality values to 0, 0, 85,
//   170, 255, 255. The declared range 0 to 255 maps v to
//   round(v * 255 / 255) = v.
// - RGB, PS3.3 C.7.6.3: a 2 by 2 interleaved 8-bit instance whose pixels
//   are drawn as stored, (200, 10, 20), (30, 150, 40), (50, 60, 250) and
//   (128, 64, 32), with no window.
// - Range window, PS3.3 C.7.5.1.1.2, C.11.1 and C.11.2.1.3.2, AC1 and AC3:
//   a 10 by 15 unsigned instance storing 0 to 149, rescale 1 and 0, no
//   window pair and a Pixel Padding Range Limit with no Pixel Padding Value,
//   so the automatic window refuses and the frame records the range window,
//   centre 74.5 and width 149, LINEAR_EXACT. 0 takes ymin and otherwise
//   y = ((x - 74.5) / 149 + 0.5) * 255 = x * 255 / 149, so 38 draws 65.03,
//   73 draws 124.93, 100 draws 171.14 and 149 draws 255.
// - F-303 AC14, the PET percentile window, from a second pool opened with
//   `ptWindow: INCUMBENT_PET_WINDOW`: a 16 by 16 unsigned PT instance,
//   rescale slope 0.25 and intercept 0, PS3.3 C.11.1, and a file pair of
//   40 and 400. Row 0 stores 0, 2, 4, 12, 13, 24, 26 and 28, the modality
//   values 0, 0.5, 1, 3, 3.25, 6, 6.5 and 7, and the other 248 pixels
//   store 4, the value 1. The step is max(1, floor(256 / 200000)) = 1, so
//   every pixel is read. 255 values are positive, the stored 0 is not, and
//   the index is min(254, floor(255 * 0.995)) = floor(253.725) = 253, the
//   second highest in ascending order, 6.5, above 249 ones, 0.5, 3, 3.25
//   and 6, and below the single 7. The record is `percentile`, width 6.5
//   and centre 3.25, LINEAR_EXACT, over the file pair, and row 0 draws
//   F-303 AC8's ramp bytes 0, 19, 39, 118, 128, 236, 255 and 255.
//
// Development evidence on this host only. It is not an equipped run, a GPU
// observation or a size measurement. Build first:
//
//     bin/ocelli.sh wasm && bin/ocelli.sh wasm-decode
//     npm run build --workspace @ocelli/core
//     node packages/core/browser/stack.mjs
//
// F-305's rows are `--overlay`, the overlay surface over a real view, and
// `--overlay-skew`, the overlay's lag behind a scripted pan. F-302's row is
// `--release`, a view's frame releases and the pool's body release on the
// real render and decode modules. F-299 AC14 runs in the default mode and
// alone as `--part10-url`.

import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash, randomBytes } from "node:crypto";
import { mkdir, readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const { chromium } = require("../../../tools/oracle/node_modules/playwright");

const ROOT = fileURLToPath(new URL("../../..", import.meta.url));
const MODES = [null, "--dpr", "--dpr-change", "--session-clear", "--cine", "--memory", "--overlay", "--overlay-skew", "--release", "--part10-url"];
const MODE = process.argv[2] ?? null;
if (!MODES.includes(MODE)) throw new Error(`unknown mode ${MODE}, expected one of ${MODES.slice(1).join(", ")}`);
// The stack_view bench runners under tools/bench/src/runners/ set these two.
// OCELLI_STACK_JSON=1 adds one machine-readable line to the --cine, --memory
// and --overlay-skew output, and OCELLI_STACK_HEADED=1 launches a headed
// browser. Unset, neither changes anything this driver prints or does.
const STACK_JSON = process.env.OCELLI_STACK_JSON === "1";
const STACK_HEADED = process.env.OCELLI_STACK_HEADED === "1";
function emit(browser, record) {
  if (STACK_JSON) console.log(`OCELLI_STACK_JSON ${JSON.stringify({ mode: MODE, chromium: browser.version(), ...record })}`);
}
const MOUNTS = {
  "/core/": join(ROOT, "packages", "core", "dist"),
  "/render/": join(ROOT, "crates", "ocelli-wasm", "pkg"),
  "/decode/": join(ROOT, "crates", "ocelli-wasm", "pkg-decode"),
};
const TYPES = { ".js": "text/javascript", ".wasm": "application/wasm", ".html": "text/html" };
const SC_SOP = "1.2.840.10008.5.1.4.1.1.7";
const STUDY = "2.25.300001";
const SERIES = "2.25.300002";

function text(value) {
  return Buffer.from(value.length % 2 ? value + " " : value, "ascii");
}
function uid(value) {
  return Buffer.from(value.length % 2 ? value + "\0" : value, "ascii");
}
function words(values, signed = false) {
  const out = Buffer.alloc(values.length * 2);
  values.forEach((value, at) => (signed ? out.writeInt16LE(value, at * 2) : out.writeUInt16LE(value, at * 2)));
  return out;
}
/** Explicit VR little endian, PS3.5 7.1.2. */
function element(group, number, vr, value) {
  const long = ["OB", "OW", "SQ", "UN", "UT"].includes(vr);
  const head = Buffer.alloc(long ? 12 : 8);
  head.writeUInt16LE(group, 0);
  head.writeUInt16LE(number, 2);
  head.write(vr, 4, "ascii");
  if (long) head.writeUInt32LE(value.length, 8);
  else head.writeUInt16LE(value.length, 6);
  return Buffer.concat([head, value]);
}
function item(bytes) {
  const head = Buffer.alloc(8);
  head.writeUInt16LE(0xfffe, 0);
  head.writeUInt16LE(0xe000, 2);
  head.writeUInt32LE(bytes.length, 4);
  return Buffer.concat([head, bytes]);
}
function part10(instance, dataset, modality = "OT") {
  const meta = Buffer.concat([
    element(2, 1, "OB", Buffer.from([0, 1])),
    element(2, 2, "UI", uid(SC_SOP)),
    element(2, 3, "UI", uid(instance)),
    element(2, 0x10, "UI", uid("1.2.840.10008.1.2.1")),
    element(2, 0x12, "UI", uid("2.25.300099")),
  ]);
  const length = Buffer.alloc(4);
  length.writeUInt32LE(meta.length);
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), element(2, 0, "UL", length), meta,
    element(8, 0x16, "UI", uid(SC_SOP)), element(8, 0x18, "UI", uid(instance)), element(8, 0x60, "CS", text(modality)),
    element(0x20, 0xd, "UI", uid(STUDY)), element(0x20, 0xe, "UI", uid(SERIES)),
    ...dataset,
  ]);
}

function voiLutInstance() {
  return part10("2.25.300011", [
    element(0x28, 2, "US", words([1])), element(0x28, 4, "CS", text("MONOCHROME2")), element(0x28, 8, "IS", text("1")),
    element(0x28, 0x10, "US", words([1])), element(0x28, 0x11, "US", words([6])),
    element(0x28, 0x100, "US", words([16])), element(0x28, 0x101, "US", words([16])),
    element(0x28, 0x102, "US", words([15])), element(0x28, 0x103, "US", words([1])),
    element(0x28, 0x1050, "DS", text("40")), element(0x28, 0x1051, "DS", text("400")),
    element(0x28, 0x1052, "DS", text("0")), element(0x28, 0x1053, "DS", text("1")),
    element(0x28, 0x3010, "SQ", item(Buffer.concat([
      element(0x28, 0x3002, "US", words([4, 0xfffe, 8])),
      element(0x28, 0x3006, "US", words([0, 85, 170, 255])),
    ]))),
    element(0x7fe0, 0x10, "OW", words([-3, -2, -1, 0, 1, 2], true)),
  ]);
}

const RGB = [[200, 10, 20], [30, 150, 40], [50, 60, 250], [128, 64, 32]];
function rgbInstance() {
  return part10("2.25.300012", [
    element(0x28, 2, "US", words([3])), element(0x28, 4, "CS", text("RGB")), element(0x28, 6, "US", words([0])),
    element(0x28, 8, "IS", text("1")),
    element(0x28, 0x10, "US", words([2])), element(0x28, 0x11, "US", words([2])),
    element(0x28, 0x100, "US", words([8])), element(0x28, 0x101, "US", words([8])),
    element(0x28, 0x102, "US", words([7])), element(0x28, 0x103, "US", words([0])),
    element(0x7fe0, 0x10, "OB", Buffer.from(RGB.flat())),
  ]);
}

function rangeInstance() {
  return part10("2.25.300013", [
    element(0x28, 2, "US", words([1])), element(0x28, 4, "CS", text("MONOCHROME2")), element(0x28, 8, "IS", text("1")),
    element(0x28, 0x10, "US", words([15])), element(0x28, 0x11, "US", words([10])),
    element(0x28, 0x100, "US", words([16])), element(0x28, 0x101, "US", words([16])),
    element(0x28, 0x102, "US", words([15])), element(0x28, 0x103, "US", words([0])),
    element(0x28, 0x121, "US", words([149])),
    element(0x28, 0x1052, "DS", text("0")), element(0x28, 0x1053, "DS", text("1")),
    element(0x7fe0, 0x10, "OW", words(Array.from({ length: 150 }, (_, value) => value))),
  ]);
}

const PT_ROW = [0, 2, 4, 12, 13, 24, 26, 28];
function percentileInstance() {
  const stored = Array.from({ length: 256 }, (_, at) => (at < PT_ROW.length ? PT_ROW[at] : 4));
  return part10("2.25.300014", [
    element(0x28, 2, "US", words([1])), element(0x28, 4, "CS", text("MONOCHROME2")), element(0x28, 8, "IS", text("1")),
    element(0x28, 0x10, "US", words([16])), element(0x28, 0x11, "US", words([16])),
    element(0x28, 0x100, "US", words([16])), element(0x28, 0x101, "US", words([16])),
    element(0x28, 0x102, "US", words([15])), element(0x28, 0x103, "US", words([0])),
    element(0x28, 0x1050, "DS", text("40")), element(0x28, 0x1051, "DS", text("400")),
    element(0x28, 0x1052, "DS", text("0")), element(0x28, 0x1053, "DS", text("0.25")),
    element(0x7fe0, 0x10, "OW", words(stored)),
  ], "PT");
}

/** F-301. A 16-bit unsigned monochrome instance, rescale 1 and 0. */
function monoInstance(instance, options = {}) {
  const { columns = 4, rows = 2, pixels = MONO, photometric = "MONOCHROME2", window = [128, 256] } = options;
  const dataset = [
    element(0x28, 2, "US", words([1])), element(0x28, 4, "CS", text(photometric)), element(0x28, 8, "IS", text("1")),
    element(0x28, 0x10, "US", words([rows])), element(0x28, 0x11, "US", words([columns])),
  ];
  if (options.spacing !== undefined) dataset.push(element(0x28, 0x30, "DS", text(options.spacing)));
  dataset.push(
    element(0x28, 0x100, "US", words([16])), element(0x28, 0x101, "US", words([16])),
    element(0x28, 0x102, "US", words([15])), element(0x28, 0x103, "US", words([0])),
    element(0x28, 0x1050, "DS", text(String(window[0]))), element(0x28, 0x1051, "DS", text(String(window[1]))),
    element(0x28, 0x1052, "DS", text("0")), element(0x28, 0x1053, "DS", text("1")),
    element(0x7fe0, 0x10, "OW", words(pixels)),
  );
  return part10(instance, dataset, options.modality ?? "OT");
}

/** F-301 AC6. The RGB instance carrying its own window pair, 40 and 400. */
function rgbPairInstance() {
  return part10("2.25.301007", [
    element(0x28, 2, "US", words([3])), element(0x28, 4, "CS", text("RGB")), element(0x28, 6, "US", words([0])),
    element(0x28, 8, "IS", text("1")),
    element(0x28, 0x10, "US", words([2])), element(0x28, 0x11, "US", words([2])),
    element(0x28, 0x100, "US", words([8])), element(0x28, 0x101, "US", words([8])),
    element(0x28, 0x102, "US", words([7])), element(0x28, 0x103, "US", words([0])),
    element(0x28, 0x1050, "DS", text("40")), element(0x28, 0x1051, "DS", text("400")),
    element(0x7fe0, 0x10, "OB", Buffer.from(RGB.flat())),
  ]);
}

// F-301's 4 by 2 stored row-major values. Window 128 and 256 LINEAR, PS3.3
// C.11.2.1.2: c' = 127.5 and w' = 255, so 0 takes ymin, nothing exceeds
// c' + w'/2 = 255, and otherwise y = ((x - 127.5) / 255 + 0.5) * 255 = x.
// Each stored value draws as itself.
const MONO = [0, 40, 80, 120, 160, 200, 240, 255];

const FILES = {
  "/files/voi.dcm": voiLutInstance(),
  "/files/rgb.dcm": rgbInstance(),
  "/files/range.dcm": rangeInstance(),
  "/files/pt.dcm": percentileInstance(),
  "/files/mono2.dcm": monoInstance("2.25.301001"),
  "/files/mono2b.dcm": monoInstance("2.25.301002"),
  "/files/mono1.dcm": monoInstance("2.25.301003", { photometric: "MONOCHROME1" }),
  "/files/monoB.dcm": monoInstance("2.25.301004", { window: [64, 128] }),
  "/files/aspect.dcm": monoInstance("2.25.301005", { spacing: "2\\1" }),
  "/files/bright.dcm": monoInstance("2.25.301006", { pixels: new Array(8).fill(200) }),
  "/files/rgbpair.dcm": rgbPairInstance(),
  // F-305 AC9. A 16 by 16 checkerboard, pixel (i, j) 255 when i + j is odd
  // and 0 otherwise. Window 128 and 256 draws each stored value as itself.
  "/files/checker.dcm": monoInstance("2.25.305001", {
    columns: 16,
    rows: 16,
    pixels: Array.from({ length: 256 }, (_, at) => ((at % 16) + Math.floor(at / 16)) % 2 === 1 ? 255 : 0),
  }),
};

/** F-301. Instances generated on first request, by route and number. */
const GENERATED = new Map();
function generated(path) {
  const match = /^\/(seq|mem|ct|pt)\/(\d+)\.dcm$/.exec(path);
  if (match === null) return null;
  const [, route, digits] = match;
  const n = Number(digits);
  if (!GENERATED.has(path)) {
    const instance = `2.25.3012${["seq", "mem", "ct", "pt"].indexOf(route)}${n}`;
    if (route === "seq") GENERATED.set(path, monoInstance(instance));
    if (route === "mem") GENERATED.set(path, monoInstance(instance, { columns: 64, rows: 64, pixels: new Array(4096).fill(10 + (n % 200)) }));
    if (route === "ct") {
      const pixels = Array.from({ length: 512 * 512 }, (_, at) => (at + n * 37) % 4096);
      GENERATED.set(path, monoInstance(instance, { columns: 512, rows: 512, pixels, window: [2048, 4096], modality: "CT" }));
    }
    if (route === "pt") {
      const pixels = Array.from({ length: 128 * 128 }, (_, at) => (at + n * 11) % 1000);
      GENERATED.set(path, monoInstance(instance, { columns: 128, rows: 128, pixels, window: [400, 800], modality: "PT" }));
    }
  }
  return GENERATED.get(path);
}

/** F-301. Fetches served per path, so a row can count what a view asked for. */
const REQUESTS = new Map();

// F-299 AC14. The target's own policy, `_CSP` in
// `dicom_tools/viewer/app.py` on `feature/operator-workspace`, read-only,
// sent on the page that opens the pools. Its `connect-src 'self'` is what
// makes the decode worker's fetch same-origin, and `worker-src 'self'
// blob:` is what the packaged workers start under.
const TARGET_CSP = [
  "default-src 'self'", "script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval' blob:",
  "style-src 'self' 'unsafe-inline'", "img-src 'self' data: blob:", "font-src 'self'", "connect-src 'self'",
  "worker-src 'self' blob:", "frame-src 'self' blob:", "frame-ancestors 'self'", "object-src 'none'",
  "base-uri 'self'", "form-action 'self'",
].join("; ");
// The target's session is a cookie the page cannot read, so the server sets
// it HttpOnly and only the browser can attach it to the worker's request.
const SESSION = randomBytes(16).toString("hex");
// The target's study route shape, `/files/{acc}/{series}/{sop}.dcm?view=`,
// with the incumbent's `_cb` token. `_cb=7` is fetched under
// `credentials: "same-origin"` and `_cb=8` under `"omit"`, the control that
// shows the server's observation can tell the two apart.
const F299_PATH = "/files/a/b/c.dcm";
const F299_FILE = monoInstance("2.25.299014");
/** Every request the server saw on `F299_PATH`, with its Cookie header. */
const F299_SEEN = [];
const F299_PAGE = `<!DOCTYPE html>
<meta charset="utf-8">
<title>ocelli F-299 AC14</title>
<script type="module">
// Count every main-thread request before the package loads, so a package
// that fetched the file on the main thread would be seen here.
const mainThread = [];
const nativeFetch = window.fetch.bind(window);
window.fetch = (input, init) => {
  mainThread.push(String(input instanceof Request ? input.url : input));
  return nativeFetch(input, init);
};
const xhrOpen = XMLHttpRequest.prototype.open;
XMLHttpRequest.prototype.open = function (method, url, ...rest) {
  mainThread.push(String(url));
  return xhrOpen.call(this, method, url, ...rest);
};
const violations = [];
document.addEventListener("securitypolicyviolation", (event) => violations.push(event.effectiveDirective));
// The policy is live: a fetch to another origin of the same server refuses.
const other = location.protocol + "//localhost:" + location.port + "${F299_PATH}?view=orig&_cb=probe";
const crossOrigin = await nativeFetch(other).then(() => "fetched", () => "refused");
// The package, its workers and the wasm all come from \`/csp/\`, where the
// server sends the same policy, because the target sends it on every
// response and a worker runs under its own script's policy.
const { openStackDecodePool, startStackRenderWorker, connectStackRenderWorker, postStackFetch } = await import("/csp/core/stack-workers.js");
const origin = location.origin;
const modules = { render: origin + "/csp/render/ocelli_wasm.js", decode: origin + "/csp/decode/ocelli_wasm.js" };
function reply(worker, kind, id) {
  return new Promise((resolve) => {
    const listen = (event) => {
      const data = event.data;
      if (data && (data.kind === kind || data.kind === "refused" || data.kind === "trap") && (data.id === id || data.kind === "trap")) {
        worker.removeEventListener("message", listen);
        resolve(data);
      }
    };
    worker.addEventListener("message", listen);
  });
}
async function view(name, credentials, url) {
  const pool = openStackDecodePool({}, { modules, decodeWorkers: 1, fetch: { credentials } });
  const canvas = document.createElement("canvas");
  canvas.id = name; canvas.width = 120; canvas.height = 120;
  canvas.style.width = "120px"; canvas.style.height = "120px";
  document.body.append(canvas);
  const render = startStackRenderWorker(pool);
  const link = connectStackRenderWorker(pool, render);
  const offscreen = canvas.transferControlToOffscreen();
  const ready = reply(render, "ready", 1);
  render.postMessage({ kind: "bind", id: 1, canvas: offscreen, width: 120, height: 120, dpr: 1 }, [offscreen]);
  const bound = await ready;
  if (!bound.ok) return { name, bound };
  const stacked = reply(render, "stack", 2);
  render.postMessage({ kind: "stack", id: 2, keys: [{ series: 1n, instance: 1, frame: 0 }] });
  const stack = await stacked;
  if (!stack.ok) return { name, stack };
  const presented = reply(render, "presented", 3);
  const fetched = await postStackFetch(pool, 0, link, { id: 3, source: { url, frame: 0 }, index: 0, epoch: stack.epoch });
  const shown = await presented;
  await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  return { name, ok: fetched.ok, refusal: fetched.ok ? null : fetched.refusal,
    shown: { ok: shown.ok, kind: shown.kind, code: shown.code ?? null } };
}
// Relative, as the target's StudyPage writes it, resolved against
// document.baseURI on the main thread.
const views = [await view("same-origin", "same-origin", "${F299_PATH}?view=orig&_cb=7"),
  await view("omit", "omit", "${F299_PATH}?view=orig&_cb=8")];
window.f299 = { views, mainThread, violations, crossOrigin, cookieVisible: document.cookie.includes("ocelli_session") };
window.grid = (name, columns, rows, points) => {
  const canvas = document.getElementById(name);
  const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
  const context = copy.getContext("2d"); context.drawImage(canvas, 0, 0);
  const scale = Math.min(canvas.width / columns, canvas.height / rows);
  const left = (canvas.width - columns * scale) / 2, top = (canvas.height - rows * scale) / 2;
  return points.map(([x, y]) => [...context.getImageData(Math.floor(left + (x + 0.5) * scale), Math.floor(top + (y + 0.5) * scale), 1, 1).data]);
};
</script>
`;

const HARNESS = `<!DOCTYPE html>
<meta charset="utf-8">
<title>ocelli packaged stack workers</title>
<script type="module">
import { INCUMBENT_PET_WINDOW, openStackDecodePool, startStackRenderWorker, connectStackRenderWorker, postStackFetch } from "/core/stack-workers.js";
import { readFrameFacts } from "/core/frame-facts.js";
const origin = location.origin;
const modules = { render: origin + "/render/ocelli_wasm.js", decode: origin + "/decode/ocelli_wasm.js" };
const pool = openStackDecodePool({}, { modules, decodeWorkers: 2 });
const ptPool = openStackDecodePool({}, { modules, decodeWorkers: 1, ptWindow: INCUMBENT_PET_WINDOW });
function reply(worker, kind, id) {
  return new Promise((resolve) => {
    const listen = (event) => {
      const data = event.data;
      if (data && (data.kind === kind || data.kind === "refused" || data.kind === "trap") && (id === undefined || data.id === id || data.kind === "trap")) {
        worker.removeEventListener("message", listen);
        resolve(data);
      }
    };
    worker.addEventListener("message", listen);
  });
}
async function view(name, url, slot, from = pool) {
  const canvas = document.createElement("canvas");
  canvas.id = name; canvas.width = 120; canvas.height = 120;
  canvas.style.width = "120px"; canvas.style.height = "120px";
  document.body.append(canvas);
  const render = startStackRenderWorker(from);
  const link = connectStackRenderWorker(from, render);
  const offscreen = canvas.transferControlToOffscreen();
  const ready = reply(render, "ready", 1);
  render.postMessage({ kind: "bind", id: 1, canvas: offscreen, width: 120, height: 120, dpr: 1 }, [offscreen]);
  const bound = await ready;
  if (!bound.ok) return { name, bound };
  const stacked = reply(render, "stack", 2);
  render.postMessage({ kind: "stack", id: 2, keys: [{ series: 1n, instance: 1, frame: 0 }] });
  const stack = await stacked;
  if (!stack.ok) return { name, stack };
  const presented = reply(render, "presented", 3);
  const fetched = await postStackFetch(from, slot, link, { id: 3, source: { url: origin + url, frame: 0 }, index: 0, epoch: stack.epoch });
  const shown = await presented;
  const facts = fetched.ok ? readFrameFacts(fetched.facts) : null;
  await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  return { name, ok: fetched.ok, refusal: fetched.ok ? null : fetched.refusal, modality: fetched.modality,
    shown: { ok: shown.ok, kind: shown.kind, code: shown.code ?? null },
    facts: facts && { kind: facts.kind, columns: facts.columns, rows: facts.rows, windowSource: facts.windowSource, window: facts.window } };
}
window.views = Promise.all([view("voi", "/files/voi.dcm", 0), view("rgb", "/files/rgb.dcm", 1), view("range", "/files/range.dcm", 0),
  view("pt", "/files/pt.dcm", 0, ptPool)]);
window.grid = (name, columns, rows, points) => {
  const canvas = document.getElementById(name);
  const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
  const context = copy.getContext("2d"); context.drawImage(canvas, 0, 0);
  const scale = Math.min(canvas.width / columns, canvas.height / rows);
  const left = (canvas.width - columns * scale) / 2, top = (canvas.height - rows * scale) / 2;
  const all = context.getImageData(0, 0, canvas.width, canvas.height).data;
  return { points: points.map(([x, y]) => [...context.getImageData(Math.floor(left + (x + 0.5) * scale), Math.floor(top + (y + 0.5) * scale), 1, 1).data]),
    all: Array.from(all) };
};
</script>
`;

async function serve(request, response) {
  const { pathname, searchParams } = new URL(request.url, "http://localhost");
  let path = pathname;
  // F-299 AC14. Under `/csp/` the mounts answer with the target's policy.
  const policy = path.startsWith("/csp/") ? TARGET_CSP : null;
  if (policy !== null) path = path.slice("/csp".length);
  if (path === "/favicon.ico") {
    // Headed Chrome requests an icon even when the synthetic page has none.
    response.writeHead(204).end();
    return;
  }
  if (path === "/") {
    response.writeHead(200, { "content-type": "text/html" });
    response.end(HARNESS);
    return;
  }
  if (path === "/view") {
    response.writeHead(200, { "content-type": "text/html" });
    response.end(VIEW_PAGE);
    return;
  }
  if (path === "/f299") {
    response.writeHead(200, {
      "content-type": "text/html",
      "content-security-policy": TARGET_CSP,
      "set-cookie": `ocelli_session=${SESSION}; Path=/; HttpOnly; SameSite=Strict`,
    });
    response.end(F299_PAGE);
    return;
  }
  if (path === F299_PATH) {
    F299_SEEN.push({ search: new URL(request.url, "http://localhost").search, cookie: request.headers.cookie ?? null });
    response.writeHead(200, {
      "content-type": "application/dicom", "content-length": F299_FILE.length,
      "cache-control": "no-store", "content-security-policy": TARGET_CSP,
    });
    response.end(F299_FILE);
    return;
  }
  const cineView = /^\/(ct|pt)\//.test(path) && searchParams.get("cine");
  const requestKey = cineView ? `${path}?cine=${cineView}` : path;
  REQUESTS.set(requestKey, (REQUESTS.get(requestKey) ?? 0) + 1);
  // F-301 AC17 and AC19. A delayed route, so a fetch is still in flight
  // when the row clears a view.
  const slow = path.startsWith("/slow/") ? "/files/" + path.slice("/slow/".length) : null;
  if (slow !== null) await new Promise((resolve) => setTimeout(resolve, 500));
  const body = Object.hasOwn(FILES, slow ?? path) ? FILES[slow ?? path] : generated(path);
  if (body !== null && body !== undefined) {
    response.writeHead(200, { "content-type": "application/dicom", "content-length": body.length,
      ...(cineView ? { "cache-control": "no-store" } : {}) });
    response.end(body);
    return;
  }
  for (const [prefix, directory] of Object.entries(MOUNTS)) {
    if (!path.startsWith(prefix)) continue;
    const file = normalize(join(directory, path.slice(prefix.length)));
    if (!file.startsWith(directory)) break;
    try {
      const body = await readFile(file);
      response.writeHead(200, {
        "content-type": TYPES[extname(file)] ?? "application/octet-stream",
        ...(policy === null ? {} : { "content-security-policy": policy }),
      });
      response.end(body);
      return;
    } catch {
      break;
    }
  }
  response.writeHead(404);
  response.end();
}

const server = createServer((request, response) => {
  serve(request, response).catch(() => {
    response.writeHead(500);
    response.end();
  });
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
async function f300Rows(browser) {
  const page = await browser.newPage();
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await page.goto(origin);
  const views = await page.evaluate(() => window.views);
  assert.deepEqual(errors, []);
  const byName = Object.fromEntries(views.map((entry) => [entry.name, entry]));
  for (const entry of views) {
    assert.equal(entry.ok, true, `${entry.name} fetched: ${JSON.stringify(entry)}`);
    assert.deepEqual(entry.shown, { ok: true, kind: "presented", code: null }, `${entry.name} presented`);
  }
  assert.equal(byName.voi.facts.windowSource, "voi-lut");
  assert.equal(byName.voi.facts.window, null);
  assert.equal(byName.rgb.facts.kind, "rgb");
  assert.equal(byName.range.facts.windowSource, "range");
  assert.deepEqual(byName.range.facts.window, { center: 74.5, width: 149, fn: "linear_exact", source: "range", fileIndex: null });
  const digest = (all) => createHash("sha256").update(Buffer.from(all)).digest("hex").slice(0, 16);

  const voi = await page.evaluate(() => window.grid("voi", 6, 1, [[0, 0], [1, 0], [2, 0], [3, 0], [4, 0], [5, 0]]));
  assert.deepEqual(voi.points, [0, 0, 85, 170, 255, 255].map((v) => [v, v, v, 255]),
    "the VOI LUT item's bytes at -3, -2, -1, 0, 1, 2");
  console.log(`AC18 voi-lut: 0, 0, 85, 170, 255, 255, canvas sha256 ${digest(voi.all)}`);

  const rgb = await page.evaluate(() => window.grid("rgb", 2, 2, [[0, 0], [1, 0], [0, 1], [1, 1]]));
  assert.deepEqual(rgb.points, RGB.map((colour) => [...colour, 255]), "the RGB pixels as stored");
  console.log(`AC18 rgb: drawn as stored, canvas sha256 ${digest(rgb.all)}`);

  const range = await page.evaluate(() => window.grid("range", 10, 15, [[0, 0], [8, 3], [3, 7], [0, 10], [9, 14]]));
  assert.deepEqual(range.points, [0, 65, 125, 171, 255].map((v) => [v, v, v, 255]),
    "the range window's LINEAR_EXACT bytes at stored 0, 38, 73, 100, 149");
  console.log(`AC18 range: 0, 65, 125, 171, 255, canvas sha256 ${digest(range.all)}`);
  console.log("AC18: the packaged workers drew the VOI LUT, RGB and range frames, read in Chromium");

  assert.equal(byName.pt.modality, "PT");
  assert.equal(byName.pt.facts.windowSource, "percentile");
  assert.deepEqual(byName.pt.facts.window, { center: 3.25, width: 6.5, fn: "linear_exact", source: "percentile", fileIndex: null });
  const pt = await page.evaluate(() => window.grid("pt", 16, 16, [[0, 0], [1, 0], [2, 0], [3, 0], [4, 0], [5, 0], [6, 0], [7, 0]]));
  assert.deepEqual(pt.points, [0, 19, 39, 118, 128, 236, 255, 255].map((v) => [v, v, v, 255]),
    "F-303 AC8's ramp bytes at modality 0, 0.5, 1, 3, 3.25, 6, 6.5, 7");
  console.log(`F-303 AC14 percentile: 0, 19, 39, 118, 128, 236, 255, 255, canvas sha256 ${digest(pt.all)}`);
}

// F-299 AC14. The packaged decode worker fetches the target's study route
// shape under the target's policy, and the server sees the session cookie.
// The Fetch standard's credentials mode decides whether a request carries
// cookies: "same-origin" includes them for a same-origin URL and "omit"
// never does, so the `_cb=8` control must arrive bare. The file is F-301's
// 4 by 2 monochrome instance under Window 128 and 256, which draws each
// stored value as itself (PS3.3 C.11.2.1.2, derived at `MONO`).
async function f299Row(browser) {
  const context = await browser.newContext();
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    // The policy probe's own refusal is the one expected console error.
    if (message.type() === "error" && !/Content Security Policy/u.test(message.text())) errors.push(message.text());
  });
  F299_SEEN.length = 0;
  await page.goto(`${origin}/f299`);
  await page.waitForFunction(() => window.f299 !== undefined, undefined, { timeout: 60_000 });
  const result = await page.evaluate(() => window.f299);
  assert.deepEqual(errors, []);
  assert.equal(result.crossOrigin, "refused", "the target's connect-src 'self' is in force on the page");
  assert.ok(result.violations.includes("connect-src"), `a connect-src violation was reported: ${JSON.stringify(result.violations)}`);
  assert.equal(result.cookieVisible, false, "the session cookie is HttpOnly, so no script attached it");
  for (const entry of result.views) {
    assert.equal(entry.ok, true, `${entry.name} fetched: ${JSON.stringify(entry)}`);
    assert.deepEqual(entry.shown, { ok: true, kind: "presented", code: null }, `${entry.name} presented`);
  }
  assert.deepEqual(result.mainThread.filter((url) => url.includes("/files/")).filter((url) => !url.includes("_cb=probe")), [],
    "the main thread fetched no file, the decode worker did");
  assert.deepEqual(F299_SEEN.map((entry) => entry.search), ["?view=orig&_cb=7", "?view=orig&_cb=8"],
    "one request per URL, the policy probe never reached the server");
  const [sameOrigin, omitted] = F299_SEEN;
  const cookies = (header) => (header ?? "").split(/;\s*/u).filter((pair) => pair !== "");
  assert.ok(cookies(sameOrigin.cookie).includes(`ocelli_session=${SESSION}`),
    `credentials "same-origin": the server saw the session cookie, got ${JSON.stringify(sameOrigin.cookie)}`);
  assert.equal(omitted.cookie, null, `credentials "omit": the server saw no cookie, got ${JSON.stringify(omitted.cookie)}`);
  const points = [[0, 0], [1, 0], [2, 0], [3, 0], [0, 1], [1, 1], [2, 1], [3, 1]];
  const drawn = await page.evaluate((at) => window.grid("same-origin", 4, 2, at), points);
  assert.deepEqual(drawn, MONO.map((v) => [v, v, v, 255]), "the frame draws each stored value as itself");
  console.log(
    `F-299 AC14: the packaged decode worker fetched ${F299_PATH}?view=orig&_cb=7 under the target's CSP, the server saw the HttpOnly session cookie under credentials "same-origin" and none under "omit", nothing was fetched on the main thread, and the frame drew 0, 40, 80, 120, 160, 200, 240, 255`,
  );
  await context.close();
}

// F-301. The stack view drawing into the caller's element, on real glue.
//
// `pageMain` runs in the page, serialised into `VIEW_PAGE`, so it names no
// node binding. It makes views on host elements and answers plain values:
// show results without facts, sampled RGBA, bitmaps and event counts.
function pageMain({ createStackView, openStackDecodePool, imageToElement }) {
  const origin = window.location.origin;
  const modules = { render: origin + "/render/ocelli_wasm.js", decode: origin + "/decode/ocelli_wasm.js" };
  const pools = new Map();
  const poolOf = (workers) => {
    if (!pools.has(workers)) pools.set(workers, openStackDecodePool({}, { modules, decodeWorkers: workers }));
    return pools.get(workers);
  };
  const views = new Map();
  let nextTop = 0;
  let statusId = 0xfffff000;
  const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const frames = (count) =>
    new Promise((resolve) => {
      const step = (left) => (left === 0 ? resolve() : requestAnimationFrame(() => step(left - 1)));
      step(count);
    });
  const settle = async () => {
    await frames(3);
    await wait(60);
    await frames(3);
  };
  const entry = (name) => {
    const found = views.get(name);
    if (found === undefined) throw new Error("no view " + name);
    return found;
  };
  const plain = (result) => ({
    status: result.status,
    index: result.index,
    resident: result.resident ?? null,
    code: result.code ?? null,
  });
  async function read(name) {
    const canvas = entry(name).host.querySelector("canvas");
    if (canvas === null) return null;
    const bitmap = await window.createImageBitmap(canvas);
    const copy = new OffscreenCanvas(bitmap.width, bitmap.height);
    const context = copy.getContext("2d");
    context.drawImage(bitmap, 0, 0);
    const data = context.getImageData(0, 0, bitmap.width, bitmap.height).data;
    return { width: bitmap.width, height: bitmap.height, data: Array.from(data) };
  }
  const t = {
    settle,
    wait,
    make(name, width, height, options = {}) {
      const host = document.createElement("div");
      host.id = name;
      Object.assign(host.style, {
        position: "absolute",
        left: "0px",
        top: nextTop + "px",
        width: width + "px",
        height: height + "px",
      });
      nextTop += 1100;
      document.body.append(host);
      const counts = { presented: 0, resized: 0, errors: [], pressure: [], evicted: 0, released: 0 };
      host.addEventListener("frame.presented", () => (counts.presented += 1));
      host.addEventListener("viewport.resized", () => (counts.resized += 1));
      host.addEventListener("error", (event) => counts.errors.push(event.detail && event.detail.code));
      host.addEventListener("cache.pressure", (event) => {
        const payload = event.detail.payload;
        counts.pressure.push({ used: Number(payload.used), budget: Number(payload.budget), entries: payload.entries });
      });
      host.addEventListener("cache.evicted", () => (counts.evicted += 1));
      host.addEventListener("cache.released", () => (counts.released += 1));
      // The page starts the render worker itself through the renderWorker
      // option, so it can ask that worker for its status. A status id from
      // the top of the u32 range cannot meet the view's own request ids
      // within a run, since those count up from 1.
      let render = null;
      const view = createStackView(host, {
        pool: poolOf(options.workers ?? 2),
        renderWorker: () => {
          render = new Worker(new URL("/core/stack-render.worker.js", origin), { type: "module" });
          return render;
        },
        ...(options.budget === undefined ? {} : { frameBudgetBytes: options.budget }),
      });
      views.set(name, { view, host, counts, render: () => render });
      return { drawing: view.drawing, route: view.route, canvases: host.querySelectorAll("canvas").length };
    },
    stack(name, urls) {
      entry(name).view.setStack(urls.map((url) => ({ url: origin + url, frame: 0 })));
      return entry(name).view.length;
    },
    async show(name, index) {
      return plain(await entry(name).view.show(index));
    },
    async showMany(name, indices) {
      const shown = indices.map((index) => entry(name).view.show(index));
      return (await Promise.all(shown)).map(plain);
    },
    display(name, display) {
      entry(name).view.setDisplay(display);
    },
    fileLut(name, enabled) {
      entry(name).view.useFileVoiLut(enabled);
    },
    prefetch(name, indices) {
      entry(name).view.prefetch(indices);
    },
    fit(name) {
      entry(name).view.fit();
    },
    resize(name) {
      entry(name).view.resize();
    },
    async clear(name) {
      await entry(name).view.clear();
    },
    releaseFrame(name, index) {
      return entry(name).view.releaseFrame(index);
    },
    release(name) {
      return entry(name).view.release();
    },
    releaseBodies(workers) {
      return poolOf(workers).releaseBodies();
    },
    // AC25's memory half: the render worker's own status reply, which
    // carries the render module's memory.buffer.byteLength.
    memoryBytes(name) {
      const worker = entry(name).render();
      if (worker === null) return null;
      statusId = statusId >= 0xffffffff ? 0xfffff000 : statusId + 1;
      const id = statusId;
      return new Promise((resolve) => {
        const listen = (event) => {
          const data = event.data;
          if (data === null || typeof data !== "object" || data.kind !== "status" || data.id !== id) return;
          worker.removeEventListener("message", listen);
          resolve(data.ok === true ? data.memoryBytes : null);
        };
        worker.addEventListener("message", listen);
        worker.postMessage({ kind: "status", id });
      });
    },
    destroy(name) {
      entry(name).view.destroy();
      return entry(name).host.querySelectorAll("canvas").length;
    },
    box(name, width, height) {
      Object.assign(entry(name).host.style, { width: width + "px", height: height + "px" });
    },
    map(name, points) {
      return points.map(([x, y]) => entry(name).view.imageToCanvas(x, y));
    },
    back(name, points) {
      return points.map(([x, y]) => entry(name).view.canvasToImage(x, y));
    },
    fitScale(name) {
      return entry(name).view.fitScale();
    },
    defaultWindow(name) {
      return entry(name).view.defaultWindow();
    },
    counts(name) {
      return JSON.parse(JSON.stringify(entry(name).counts));
    },
    read,
    /**
     * F-305. The target's layering: a wrapper sized by the app holding the
     * view's host and, after it, an overlay layer, both filling it, the
     * layer with `pointer-events: none`. The overlay is re-rendered from
     * `onView` only: `rect` an SVG rectangle from image (0, 0) to (columns,
     * rows), `checker` an app-style 16 by 16 2D canvas placed with CSS
     * `matrix(a, b, c, d, e, f)`, `bar` a 2 CSS px red bar centred on the
     * image's left edge, over the top 20 CSS px.
     */
    wrapped(name, width, height, kind) {
      const wrapper = document.createElement("div");
      wrapper.id = name;
      Object.assign(wrapper.style, {
        position: "absolute",
        left: "0px",
        top: nextTop + "px",
        width: width + "px",
        height: height + "px",
      });
      nextTop += 1100;
      const host = document.createElement("div");
      Object.assign(host.style, { position: "absolute", inset: "0px" });
      const layer = document.createElement("div");
      Object.assign(layer.style, { position: "absolute", inset: "0px", pointerEvents: "none" });
      wrapper.append(host, layer);
      document.body.append(wrapper);
      const counts = { presented: 0, resized: 0, errors: [], pressure: [], evicted: 0, views: 0 };
      host.addEventListener("frame.presented", () => (counts.presented += 1));
      host.addEventListener("error", (event) => counts.errors.push(event.detail && event.detail.code));
      const view = createStackView(host, { pool: poolOf(2) });
      let draw = () => undefined;
      if (kind === "rect") {
        const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
        Object.assign(svg.style, { position: "absolute", left: "0px", top: "0px", overflow: "visible" });
        svg.setAttribute("width", String(width));
        svg.setAttribute("height", String(height));
        const rect = document.createElementNS("http://www.w3.org/2000/svg", "rect");
        rect.setAttribute("fill", "none");
        svg.append(rect);
        layer.append(svg);
        draw = (map) => {
          if (map === null) return rect.setAttribute("visibility", "hidden");
          const from = imageToElement(map, 0, 0);
          const to = imageToElement(map, map.columns, map.rows);
          rect.setAttribute("visibility", "visible");
          rect.setAttribute("x", String(Math.min(from.x, to.x)));
          rect.setAttribute("y", String(Math.min(from.y, to.y)));
          rect.setAttribute("width", String(Math.abs(to.x - from.x)));
          rect.setAttribute("height", String(Math.abs(to.y - from.y)));
        };
      } else if (kind === "checker") {
        const paint = document.createElement("canvas");
        paint.width = 16;
        paint.height = 16;
        const context = paint.getContext("2d");
        for (let j = 0; j < 16; j += 1) {
          for (let i = 0; i < 16; i += 1) {
            context.fillStyle = (i + j) % 2 === 1 ? "#ffffff" : "#000000";
            context.fillRect(i, j, 1, 1);
          }
        }
        Object.assign(paint.style, {
          position: "absolute",
          left: "0px",
          top: "0px",
          width: "16px",
          height: "16px",
          transformOrigin: "0 0",
          imageRendering: "pixelated",
        });
        layer.append(paint);
        draw = (map) => {
          if (map === null) return (paint.style.visibility = "hidden");
          const { a, b, c, d, e, f } = map.affine;
          paint.style.visibility = "visible";
          paint.style.transform = `matrix(${a}, ${b}, ${c}, ${d}, ${e}, ${f})`;
        };
      } else if (kind === "bar") {
        const bar = document.createElement("div");
        Object.assign(bar.style, { position: "absolute", top: "0px", width: "2px", height: "20px", background: "#ff0000" });
        layer.append(bar);
        draw = (map) => {
          if (map === null) return (bar.style.visibility = "hidden");
          bar.style.visibility = "visible";
          bar.style.left = imageToElement(map, 0, 0).x - 1 + "px";
        };
      }
      view.onView((map) => {
        counts.views += 1;
        counts.lastViewAt = performance.now();
        draw(map);
      });
      views.set(name, { view, host, counts, render: () => null, wrapper, layer });
      return { drawing: view.drawing, canvases: host.querySelectorAll("canvas").length };
    },
    /** The SVG rectangle's box in wrapper CSS pixels. */
    overlayBox(name) {
      const { wrapper, layer } = entry(name);
      const outer = wrapper.getBoundingClientRect();
      const box = layer.querySelector("rect").getBoundingClientRect();
      return { left: box.left - outer.left, top: box.top - outer.top, right: box.right - outer.left, bottom: box.bottom - outer.top };
    },
    /** The lit columns and rows of the view's own bitmap, in device pixels. */
    async litBox(name) {
      const bitmap = await read(name);
      let left = null;
      let right = null;
      let top = null;
      let bottom = null;
      for (let y = 0; y < bitmap.height; y += 1) {
        for (let x = 0; x < bitmap.width; x += 1) {
          if (bitmap.data[(y * bitmap.width + x) * 4] === 0) continue;
          left = left === null ? x : Math.min(left, x);
          right = right === null ? x + 1 : Math.max(right, x + 1);
          top = top ?? y;
          bottom = y + 1;
        }
      }
      return { width: bitmap.width, height: bitmap.height, left, right, top, bottom };
    },
    pixelMap(name) {
      return entry(name).view.pixelMap();
    },
    hide(name, part, hidden) {
      const target = part === "host" ? entry(name).host : entry(name).layer;
      target.style.visibility = hidden ? "hidden" : "visible";
    },
    /** Decode a PNG and return its red channel. */
    async pngRed(base64) {
      const bytes = Uint8Array.from(window.atob(base64), (char) => char.charCodeAt(0));
      const bitmap = await window.createImageBitmap(new window.Blob([bytes], { type: "image/png" }));
      const copy = new OffscreenCanvas(bitmap.width, bitmap.height);
      const context = copy.getContext("2d");
      context.drawImage(bitmap, 0, 0);
      const data = context.getImageData(0, 0, bitmap.width, bitmap.height).data;
      const red = new Array(bitmap.width * bitmap.height);
      for (let at = 0; at < red.length; at += 1) red[at] = data[at * 4];
      return { width: bitmap.width, height: bitmap.height, red };
    },
    /**
     * Two rows of a PNG: red and green along `imageRow`, and red minus
     * green along `barRow`, so the red bar reads high and grey reads 0.
     */
    async pngRows(base64, cssWidth, imageRow, barRow) {
      const bytes = Uint8Array.from(window.atob(base64), (char) => char.charCodeAt(0));
      const bitmap = await window.createImageBitmap(new window.Blob([bytes], { type: "image/png" }));
      const copy = new OffscreenCanvas(bitmap.width, bitmap.height);
      const context = copy.getContext("2d");
      context.drawImage(bitmap, 0, 0);
      // A screencast frame may be scaled, so rows are named in CSS pixels.
      const scale = bitmap.width / cssWidth;
      const row = (y) => context.getImageData(0, Math.round(y * scale), bitmap.width, 1).data;
      const lit = Array.from(row(imageRow)).filter((_, at) => at % 4 === 1);
      const bar = row(barRow);
      const red = [];
      for (let x = 0; x < bitmap.width; x += 1) red.push(bar[x * 4] - bar[x * 4 + 1]);
      return { width: bitmap.width, height: bitmap.height, scale, lit, red };
    },
    /** Record the app wrapper's pointer, wheel and click events. */
    listen(name) {
      const { wrapper, layer } = entry(name);
      const heard = [];
      const record = (event) =>
        heard.push({ type: event.type, target: event.target.tagName.toLowerCase(), prevented: event.defaultPrevented });
      wrapper.addEventListener("pointerdown", record);
      wrapper.addEventListener("click", record);
      wrapper.addEventListener(
        "wheel",
        (event) => {
          event.preventDefault();
          heard.push({ type: "wheel", target: event.target.tagName.toLowerCase(), prevented: event.defaultPrevented });
        },
        { passive: false },
      );
      const handle = document.createElement("button");
      handle.type = "button";
      Object.assign(handle.style, { position: "absolute", left: "10px", top: "10px", width: "20px", height: "20px", pointerEvents: "auto" });
      layer.append(handle);
      entry(name).heard = heard;
    },
    heard(name) {
      return entry(name).heard;
    },
    /** Sample the deadline on the page clock after an onView from the drag. */
    async quiet(name, ms, after) {
      const { counts } = entry(name);
      const deadline = performance.now() + 30_000;
      while (performance.now() < deadline) {
        const last = counts.lastViewAt ?? 0;
        const elapsed = performance.now() - last;
        if (last >= after && elapsed >= ms) return { last, elapsed };
        await wait(last >= after ? ms - elapsed : 1);
      }
      throw new Error(`AC6 did not observe a post-drag onView quiet for ${ms} ms`);
    },
    /**
     * F-305 AC6's drag: at each of `count` animation frames `setDisplay`
     * with pan x advanced by `total / count` CSS pixels.
     */
    async drag(name, total, count) {
      const { view } = entry(name);
      for (let step = 1; step <= count; step += 1) {
        await frames(1);
        view.setDisplay({ window: null, invert: false, zoom: 1, pan: { x: (total * step) / count, y: 0 } });
      }
      return performance.now();
    },
    /** RGBA at the device pixel under each image pixel's centre. */
    async sample(name, pixels) {
      const bitmap = await read(name);
      const ratio = window.devicePixelRatio;
      return pixels.map(([x, y]) => {
        const at = entry(name).view.imageToCanvas(x + 0.5, y + 0.5);
        const px = Math.floor(at.x * ratio);
        const py = Math.floor(at.y * ratio);
        const offset = (py * bitmap.width + px) * 4;
        return bitmap.data.slice(offset, offset + 4);
      });
    },
    /** The rows of the bitmap's centre column whose red is above zero. */
    async litRows(name) {
      const bitmap = await read(name);
      const column = Math.floor(bitmap.width / 2);
      const lit = [];
      for (let row = 0; row < bitmap.height; row += 1) {
        if (bitmap.data[(row * bitmap.width + column) * 4] > 0) lit.push(row);
      }
      return { width: bitmap.width, height: bitmap.height, first: lit[0] ?? null, last: lit.at(-1) ?? null };
    },
    /** The target's `blankCanvases`, `session/clear.ts:29-39`, as the plan quotes it. */
    blankCanvases() {
      const found = Array.from(document.querySelectorAll("canvas"));
      try {
        for (const canvas of found) {
          try {
            canvas.getContext("2d");
          } catch {
            // The target ignores a context it cannot get.
          }
          canvas.width = 0;
          canvas.height = 0;
        }
        return { threw: null, canvases: found.length };
      } catch (error) {
        return { threw: String(error && error.message), canvases: found.length };
      }
    },
    /**
     * F-301 AC24's pacing, `cine.tsx`: a due time advancing by 1000/30 ms,
     * and at each animation frame one `show(i + 1)` per view whose previous
     * show resolved. Start is the call, end is the resolution.
     */
    async cine(names, length, prefetch, seconds) {
      const longTasks = [];
      const observer = new window.PerformanceObserver((list) => {
        for (const task of list.getEntries()) longTasks.push(task.startTime);
      });
      observer.observe({ type: "longtask", buffered: false });
      const state = names.map((name) => ({ name, index: 0, busy: false, shows: [], resident: 0 }));
      const step = 1000 / 30;
      const start = performance.now();
      let due = start;
      let hidden = document.hidden;
      let unfocused = !document.hasFocus();
      const onVisibility = () => { hidden ||= document.hidden; };
      const onBlur = () => { unfocused = true; };
      document.addEventListener("visibilitychange", onVisibility);
      window.addEventListener("blur", onBlur);
      await new Promise((resolve) => {
        const tick = () => {
          const now = performance.now();
          hidden ||= document.hidden;
          unfocused ||= !document.hasFocus();
          if (now - start >= (1 + seconds) * 1000) {
            resolve();
            return;
          }
          if (now >= due) {
            due += step;
            for (const view of state) {
              if (view.busy) continue;
              view.busy = true;
              const index = (view.index + 1) % length;
              const begun = performance.now();
              entry(view.name)
                .view.show(index)
                .then((result) => {
                  const ended = performance.now();
                  view.index = index;
                  view.busy = false;
                  if (result.status === "shown") {
                    view.shows.push({ begun, ended, resident: result.resident });
                    if (prefetch) {
                      const ahead = [1, 2, 3, 4].map((k) => (index + k) % length);
                      entry(view.name).view.prefetch(ahead);
                    }
                  }
                });
            }
          }
          requestAnimationFrame(tick);
        };
        requestAnimationFrame(tick);
      });
      document.removeEventListener("visibilitychange", onVisibility);
      window.removeEventListener("blur", onBlur);
      observer.disconnect();
      const windowStart = start + 1000;
      return {
        hidden,
        unfocused,
        longTasks: longTasks.filter((time) => time >= windowStart).length,
        views: state.map((view) => {
          const timed = view.shows.filter((show) => show.begun >= windowStart);
          const latency = timed.map((show) => show.ended - show.begun).sort((a, b) => a - b);
          const pick = (q) => latency[Math.min(latency.length - 1, Math.floor(q * latency.length))] ?? null;
          return {
            name: view.name,
            presented: timed.length,
            perSecond: timed.length / seconds,
            p50: pick(0.5),
            p95: pick(0.95),
            resident: timed.filter((show) => show.resident).length,
          };
        }),
      };
    },
  };
  window.t = t;
  window.ready = true;
}

const VIEW_PAGE = `<!DOCTYPE html>
<meta charset="utf-8">
<title>ocelli stack view</title>
<body style="margin:0">
<script type="module">
import { createStackView, imageToElement } from "/core/stack-view.js";
import { openStackDecodePool } from "/core/stack-workers.js";
(${String(pageMain)})({ createStackView, openStackDecodePool, imageToElement });
</script>
`;

async function viewPage(browser, contextOptions = {}) {
  const context = await browser.newContext(contextOptions);
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await page.goto(origin + "/view");
  await page.waitForFunction(() => window.ready === true);
  const t = (method, ...args) => page.evaluate(([name, values]) => window.t[name](...values), [method, args]);
  return { context, page, errors, t };
}

const close = (a, b, digits = 4) =>
  a !== null && Math.abs(a.x - b[0]) < 10 ** -digits && Math.abs(a.y - b[1]) < 10 ** -digits;
const grey = (values) => values.map((v) => [v, v, v, 255]);
const PIXELS = [[0, 0], [1, 0], [2, 0], [3, 0], [0, 1], [1, 1], [2, 1], [3, 1]];
const RGB_PIXELS = [[0, 0], [1, 0], [0, 1], [1, 1]];
const DISPLAY = { window: null, invert: false, zoom: 1, pan: { x: 0, y: 0 } };
const shot = (page, name, file) =>
  page.locator("#" + name).screenshot({ path: join(SHOTS, file), omitBackground: true }).catch(() => undefined);
const SHOTS = process.env.OCELLI_F301_SHOTS ?? join(ROOT, "target", "f301-shots");
const sha = (data) => createHash("sha256").update(Buffer.from(data)).digest("hex").slice(0, 16);
/** Wait until the server has seen every path, then `after` ms for the last decode and cache. */
async function requested(t, paths, after) {
  for (let turn = 0; turn < 200 && !paths.every((path) => REQUESTS.has(path)); turn += 1) await t("wait", 50);
  await t("wait", after);
  await t("settle");
}

async function f301Rows(browser) {
  await mkdir(SHOTS, { recursive: true });
  const { page, errors, t, context } = await viewPage(browser);

  // AC1, one canvas, the CPU route.
  assert.deepEqual(await t("make", "colour", 200, 100), { drawing: "available", route: "cpu", canvases: 1 });

  // AC6, colour, PS3.3 C.7.6.3 and C.11.6.1, D-29. A caller window never
  // reaches colour, whether the RGB file carries its own pair (index 0) or
  // the frame follows a windowed monochrome frame (index 2). Invert draws
  // 255 - v per channel.
  await t("stack", "colour", ["/files/rgbpair.dcm", "/files/mono2.dcm", "/files/rgb.dcm"]);
  await t("display", "colour", { ...DISPLAY, window: { center: 40, width: 400 } });
  assert.equal((await t("show", "colour", 0)).status, "shown");
  await t("settle");
  assert.deepEqual(await t("sample", "colour", RGB_PIXELS), RGB.map((c) => [...c, 255]), "AC6 RGB with its own pair");
  assert.equal(await t("defaultWindow", "colour"), null);
  assert.equal((await t("show", "colour", 1)).status, "shown");
  assert.equal((await t("show", "colour", 2)).status, "shown");
  await t("settle");
  assert.deepEqual(await t("sample", "colour", RGB_PIXELS), RGB.map((c) => [...c, 255]), "AC6 RGB after monochrome");
  await t("display", "colour", { ...DISPLAY, window: { center: 40, width: 400 }, invert: true });
  await t("settle");
  // 255 - (200, 10, 20) and so on, by hand.
  const inverted = [[55, 245, 235, 255], [225, 105, 215, 255], [205, 195, 5, 255], [127, 191, 223, 255]];
  assert.deepEqual(await t("sample", "colour", RGB_PIXELS), inverted, "AC6 RGB invert");
  await shot(page, "colour", "ac6-rgb-invert.png");
  console.log("F-301 AC6: RGB drawn as stored under a caller window, 255 - v inverted");

  // AC7, monochrome invert. `SetInvert` is absolute in the core
  // (`public-api.md` "Commands"), and the render worker packs it per frame
  // from the caller's flag and MONOCHROME1. MONOCHROME2 draws MONO and
  // inverted 255 - v. MONOCHROME1, minimum white by PS3.3 C.7.6.3.1.2,
  // draws 255 - v and inverted v.
  await t("make", "invert", 200, 100);
  await t("stack", "invert", ["/files/mono2.dcm", "/files/mono1.dcm"]);
  await t("display", "invert", DISPLAY);
  await t("show", "invert", 0);
  await t("settle");
  assert.deepEqual(await t("sample", "invert", PIXELS), grey(MONO), "AC7 MONOCHROME2");
  await t("display", "invert", { ...DISPLAY, invert: true });
  await t("settle");
  assert.deepEqual(await t("sample", "invert", PIXELS), grey(MONO.map((v) => 255 - v)), "AC7 MONOCHROME2 inverted");
  await t("display", "invert", DISPLAY);
  await t("show", "invert", 1);
  await t("settle");
  assert.deepEqual(await t("sample", "invert", PIXELS), grey(MONO.map((v) => 255 - v)), "AC7 MONOCHROME1");
  await t("display", "invert", { ...DISPLAY, invert: true });
  await t("settle");
  assert.deepEqual(await t("sample", "invert", PIXELS), grey(MONO), "AC7 MONOCHROME1 inverted");
  console.log("F-301 AC7: MONOCHROME2 inverts to 255 - v, MONOCHROME1 draws 255 - v and inverts to v");

  // AC9 in the browser, `docs/lld/viewport.md` "The mapping": 4 by 2 on
  // 200 by 100 CSS, fit scale 50.
  await t("make", "geom", 200, 100);
  await t("stack", "geom", ["/files/mono2.dcm"]);
  await t("display", "geom", DISPLAY);
  await t("show", "geom", 0);
  await t("settle");
  const fitPoints = [[0, 0], [4, 2], [2, 1], [0.5, 0.5]];
  const fitCanvas = [[0, 0], [200, 100], [100, 50], [25, 25]];
  const fresh = await t("map", "geom", fitPoints);
  fresh.forEach((point, at) => assert.ok(close(point, fitCanvas[at]), `AC9 fit ${JSON.stringify(point)}`));
  (await t("back", "geom", fitCanvas)).forEach((point, at) =>
    assert.ok(close(point, fitPoints[at]), `AC9 inverse ${JSON.stringify(point)}`),
  );
  assert.ok(Math.abs((await t("fitScale", "geom")) - 50) < 1e-4, "AC9 fitScale");
  const freshBitmap = sha((await t("read", "geom")).data);
  await t("display", "geom", { ...DISPLAY, zoom: 2 });
  await t("settle");
  assert.ok(close((await t("map", "geom", [[0, 0]]))[0], [-100, -50]), "AC9 zoom 2");
  await t("display", "geom", { ...DISPLAY, zoom: 2, pan: { x: 10, y: -5 } });
  await t("settle");
  assert.ok(close((await t("map", "geom", [[0, 0]]))[0], [-90, -55]), "AC9 zoom 2 and pan");
  assert.ok(Math.abs((await t("fitScale", "geom")) - 50) < 1e-4, "AC9 fitScale at zoom 2");
  console.log("F-301 AC9: the transform fixture read back from the presented camera");

  // AC8, fit after pan and zoom: the fresh camera bit for bit, window kept.
  await t("fit", "geom");
  await t("settle");
  assert.deepEqual(await t("map", "geom", fitPoints), fresh, "AC8 fit camera");
  assert.equal(sha((await t("read", "geom")).data), freshBitmap, "AC8 fit bitmap");
  console.log("F-301 AC8: fit restores the fresh camera bit for bit and keeps the window");

  // AC13, resize 200 by 100 to 400 by 100 at zoom 2 and pan (10, -5): scale
  // min(400 / 4, 100 / 2) = 50, centre (200, 50), image (2, 1) at (210, 45).
  await t("display", "geom", { ...DISPLAY, zoom: 2, pan: { x: 10, y: -5 } });
  await t("settle");
  const before13 = await t("counts", "geom");
  await t("box", "geom", 400, 100);
  await t("settle");
  assert.ok(close((await t("map", "geom", [[2, 1]]))[0], [210, 45]), "AC13 centre");
  const after13 = await t("counts", "geom");
  assert.equal(after13.resized - before13.resized, 1, "AC13 one resize");
  assert.equal(after13.presented - before13.presented, 1, "AC13 one publish");
  await t("resize", "geom");
  await t("settle");
  assert.deepEqual(await t("counts", "geom"), after13, "AC13 an unchanged box sends nothing");
  console.log("F-301 AC13: the image stays centred across a resize, one publish");

  // AC10, Pixel Spacing 2\1, PS3.3 10.7.1.3: rows 2 mm apart, 4 by 4 mm,
  // scale min(200 / 4, 100 / 4) = 25 per mm.
  await t("make", "aspect", 200, 100);
  await t("stack", "aspect", ["/files/aspect.dcm"]);
  await t("display", "aspect", DISPLAY);
  await t("show", "aspect", 0);
  await t("settle");
  const aspect = await t("map", "aspect", [[0, 0], [4, 2], [0.5, 0.5]]);
  [[50, 0], [150, 100], [62.5, 25]].forEach((want, at) => assert.ok(close(aspect[at], want), `AC10 ${JSON.stringify(aspect[at])}`));
  assert.deepEqual(await t("sample", "aspect", PIXELS), grey(MONO), "AC10 pixels");
  await shot(page, "aspect", "ac10-aspect.png");
  console.log("F-301 AC10: Pixel Spacing 2\\1 fits at 25 per mm, (0, 0) at (50, 0)");

  // AC14 and AC16, two views A and B on one display D. monoB's file pair
  // 64 and 128 LINEAR: c' = 63.5 and w' = 127, so 0 takes ymin, anything
  // above c' + w'/2 = 127 takes ymax and otherwise y = ((x - 63.5) / 127 +
  // 0.5) * 255 = x * 255 / 127: 40 to 80.31, 80 to 160.63, 120 to 240.94.
  const RAMP = [0, 80, 161, 241, 255, 255, 255, 255];
  await t("make", "A", 200, 100);
  await t("make", "B", 200, 100);
  await t("stack", "A", ["/files/mono2.dcm", "/files/mono2b.dcm", "/slow/mono2.dcm"]);
  await t("stack", "B", ["/files/monoB.dcm", "/slow/monoB.dcm"]);
  await t("display", "A", DISPLAY);
  await t("display", "B", DISPLAY);
  await t("show", "A", 0);
  await t("show", "B", 0);
  await t("settle");
  assert.deepEqual(await t("sample", "A", PIXELS), grey(MONO), "AC16 A draws its own pair");
  assert.deepEqual(await t("sample", "B", PIXELS), grey(RAMP), "AC16 B draws its own pair");
  const bBitmap = sha((await t("read", "B")).data);
  const bCamera = await t("map", "B", fitPoints);
  const bCounts = await t("counts", "B");
  await t("display", "A", { ...DISPLAY, window: { center: 64, width: 128 } });
  await t("settle");
  assert.deepEqual(await t("sample", "A", PIXELS), grey(RAMP), "AC14 A's window");
  assert.equal(sha((await t("read", "B")).data), bBitmap, "AC14 B's bitmap");
  assert.deepEqual(await t("map", "B", fitPoints), bCamera, "AC14 B's camera");
  assert.deepEqual(await t("counts", "B"), bCounts, "AC14 B saw nothing");
  await t("show", "A", 1);
  await t("settle");
  assert.deepEqual(await t("sample", "A", PIXELS), grey(RAMP), "AC16 the caller's window over a new file pair");
  console.log("F-301 AC14 and AC16: one view's window reaches only that view, the owner flag holds");

  // AC17, A's clear while B's fetch is in flight, then A destroyed.
  const bShow = t("show", "B", 1);
  await t("wait", 50);
  await t("clear", "A");
  assert.deepEqual(await bShow, { status: "shown", index: 1, resident: false, code: null }, "AC17 B's fetch");
  await t("settle");
  assert.deepEqual(await t("sample", "B", PIXELS), grey(RAMP), "AC17 B draws");
  assert.equal(await t("destroy", "A"), 0, "AC17 A's canvas is gone");
  assert.equal((await t("show", "B", 0)).status, "shown");
  await t("settle");
  assert.deepEqual(await t("sample", "B", PIXELS), grey(RAMP), "AC17 B draws after A's destroy");
  console.log("F-301 AC17: A's clear and destroy left B drawing");

  // AC19, clear: every pixel (0, 0, 0, 0), a resize republishes nothing, a
  // show draws, and a frame whose fetch began before the clear never draws.
  await t("make", "clear", 200, 100);
  await t("stack", "clear", ["/files/mono2.dcm", "/slow/mono2b.dcm"]);
  await t("display", "clear", DISPLAY);
  await t("show", "clear", 0);
  await t("settle");
  await t("clear", "clear");
  await t("settle");
  const blank = (bitmap) => bitmap.data.every((value) => value === 0);
  assert.ok(blank(await t("read", "clear")), "AC19 cleared");
  await shot(page, "clear", "ac19-cleared.png");
  const cleared = await t("counts", "clear");
  await t("box", "clear", 240, 100);
  await t("settle");
  assert.ok(blank(await t("read", "clear")), "AC19 a resize keeps it clear");
  assert.equal((await t("counts", "clear")).presented, cleared.presented, "AC19 the resize published nothing");
  assert.equal((await t("show", "clear", 0)).status, "shown");
  await t("settle");
  assert.ok(!blank(await t("read", "clear")), "AC19 a show draws");
  const late = t("show", "clear", 1);
  await t("wait", 50);
  await t("clear", "clear");
  assert.equal((await late).status, "superseded", "AC19 the late show");
  await t("wait", 800);
  await t("settle");
  assert.ok(blank(await t("read", "clear")), "AC19 the late frame never drew");
  console.log("F-301 AC19: clear blanks the canvas, and neither a resize nor a late frame draws it again");

  // AC28, prefetch with index 3 shown: four fetches, nothing presented,
  // the bitmap unchanged, then show(5) resident.
  await t("make", "prefetch", 200, 100);
  const seq = Array.from({ length: 8 }, (_, n) => `/seq/${n}.dcm`);
  await t("stack", "prefetch", seq);
  await t("display", "prefetch", DISPLAY);
  await t("show", "prefetch", 3);
  await t("settle");
  const shown3 = sha((await t("read", "prefetch")).data);
  const camera3 = await t("map", "prefetch", fitPoints);
  const counted = (await t("counts", "prefetch")).presented;
  await t("prefetch", "prefetch", [4, 5, 6, 7]);
  await requested(t, [4, 5, 6, 7].map((n) => `/seq/${n}.dcm`), 1000);
  assert.deepEqual([4, 5, 6, 7].map((n) => REQUESTS.get(`/seq/${n}.dcm`) ?? 0), [1, 1, 1, 1], "AC28 four fetches");
  assert.equal(sha((await t("read", "prefetch")).data), shown3, "AC28 the bitmap is unchanged");
  assert.deepEqual(await t("map", "prefetch", fitPoints), camera3, "AC28 the readback is unchanged");
  assert.equal((await t("counts", "prefetch")).presented, counted, "AC28 nothing presented");
  assert.deepEqual(await t("show", "prefetch", 5), { status: "shown", index: 5, resident: true, code: null });
  await t("prefetch", "prefetch", [4]);
  await t("wait", 200);
  assert.equal(REQUESTS.get("/seq/4.dcm"), 1, "AC28 a kept index fetches nothing");
  console.log("F-301 AC28: prefetch kept four frames without drawing, show(5) was resident");

  // AC31, the VOI LUT frame of F-300 AC6 draws 0, 0, 85, 170, 255, 255. A
  // caller window LINEAR_EXACT 0.5 and 10, PS3.3 C.11.2.1.3.2: y = ((x -
  // 0.5) / 10 + 0.5) * 255, so -3 to 38.25, -2 to 63.75, -1 to 89.25, 0 to
  // 114.75, 1 to 140.25 and 2 to 165.75, rounded 38, 64, 89, 115, 140, 166.
  const LUT_PIXELS = [[0, 0], [1, 0], [2, 0], [3, 0], [4, 0], [5, 0]];
  const LUT = [0, 0, 85, 170, 255, 255];
  const callerWindow = { center: 0.5, width: 10, fn: "linear_exact" };
  await t("make", "lut", 200, 100);
  await t("stack", "lut", ["/files/voi.dcm"]);
  await t("display", "lut", DISPLAY);
  await t("show", "lut", 0);
  await t("settle");
  assert.deepEqual(await t("sample", "lut", LUT_PIXELS), grey(LUT), "AC31 the file's LUT");
  await t("display", "lut", { ...DISPLAY, window: callerWindow });
  await t("settle");
  let lutCounts = await t("counts", "lut");
  assert.deepEqual(lutCounts.errors, ["voi-lut-active"], "AC31 one named refusal");
  assert.deepEqual(await t("sample", "lut", LUT_PIXELS), grey(LUT), "AC31 the LUT stays");
  await t("fileLut", "lut", false);
  await t("settle");
  assert.deepEqual(await t("sample", "lut", LUT_PIXELS), grey([38, 64, 89, 115, 140, 166]), "AC31 the caller's window");
  assert.equal((await t("counts", "lut")).presented - lutCounts.presented, 1, "AC31 one publish");
  await t("fileLut", "lut", true);
  await t("stack", "lut", ["/files/voi.dcm"]);
  await t("show", "lut", 0);
  await t("settle");
  assert.deepEqual(await t("sample", "lut", LUT_PIXELS), grey(LUT), "AC31 the LUT reinstalled at the next commit");
  lutCounts = await t("counts", "lut");
  assert.deepEqual(lutCounts.errors, ["voi-lut-active", "voi-lut-active"], "AC31 the reinstall names the refusal again");
  console.log("F-301 AC31: the file's VOI LUT refuses a caller window by name, and useFileVoiLut(false) drops it");

  assert.deepEqual(errors, []);
  await context.close();
}

// AC11, the ratio matrix. The bitmap is round(css * dpr) per axis, and the
// lit rows of bright.dcm (every pixel 200) start and end within one device
// pixel of imageToCanvas(0, 0).y * dpr and imageToCanvas(4, 2).y * dpr.
// AC9 at each ratio: the camera is in CSS pixels, so in a 200 by 200 box,
// scale min(200 / 4, 200 / 2) = 50, image (0, 0) is (0, 50) and (4, 2) is
// (200, 150) whatever the ratio.
async function dprRows(browser) {
  await mkdir(SHOTS, { recursive: true });
  const runs = [[200, 200, 1], [200, 200, 1.25], [200, 200, 1.5], [200, 200, 2], [200, 200, 3], [201, 101, 1.25]];
  for (const [width, height, ratio] of runs) {
    const { errors, t, context, page } = await viewPage(browser, { deviceScaleFactor: ratio });
    await t("make", "dpr", width, height);
    await t("stack", "dpr", ["/files/bright.dcm"]);
    await t("display", "dpr", DISPLAY);
    await t("show", "dpr", 0);
    await t("settle");
    const lit = await t("litRows", "dpr");
    const [top, bottom] = await t("map", "dpr", [[0, 0], [4, 2]]);
    if (width === 200 && height === 200) {
      assert.ok(close(top, [0, 50]) && close(bottom, [200, 150]), `AC9 at ${ratio}: ${JSON.stringify([top, bottom])}`);
    }
    assert.equal(lit.width, Math.round(width * ratio), `AC11 ${width}x${height}@${ratio} bitmap width`);
    assert.equal(lit.height, Math.round(height * ratio), `AC11 ${width}x${height}@${ratio} bitmap height`);
    assert.ok(Math.abs(lit.first - top.y * ratio) <= 1, `AC11 top ${lit.first} against ${top.y * ratio}`);
    assert.ok(Math.abs(lit.last + 1 - bottom.y * ratio) <= 1, `AC11 bottom ${lit.last + 1} against ${bottom.y * ratio}`);
    await shot(page, "dpr", `ac11-${width}x${height}-${ratio}.png`);
    console.log(`F-301 AC11 ${width}x${height} at ${ratio}: bitmap ${lit.width}x${lit.height}, lit rows ${lit.first} to ${lit.last}, edges ${top.y * ratio} and ${bottom.y * ratio}`);
    assert.deepEqual(errors, []);
    await context.close();
  }
}

// AC12, ratio 1 to 2 with the box unchanged, through CDP. Headless
// Chromium under this emulation fires no media query change, and on this
// host no window resize either when only the ratio moves, so the override
// also widens the window by one CSS pixel. The host box stays 200 by 200,
// and the view's window resize listener is what reacts. The media query
// path is the unit row in `stack-view.test.ts`.
async function dprChangeRow(browser) {
  const { errors, t, context, page } = await viewPage(browser, { viewport: { width: 400, height: 400 } });
  await t("make", "ratio", 200, 200);
  await t("stack", "ratio", ["/files/bright.dcm"]);
  await t("display", "ratio", DISPLAY);
  await t("show", "ratio", 0);
  await t("settle");
  const before = await t("counts", "ratio");
  const camera = await t("map", "ratio", [[0, 0], [4, 2], [2, 1]]);
  assert.equal((await t("read", "ratio")).width, 200);
  const cdp = await context.newCDPSession(page);
  await cdp.send("Emulation.setDeviceMetricsOverride", { width: 401, height: 400, deviceScaleFactor: 2, mobile: false });
  await t("wait", 300);
  await t("settle");
  const after = await t("counts", "ratio");
  const bitmap = await t("read", "ratio");
  assert.deepEqual([bitmap.width, bitmap.height], [400, 400], "AC12 the doubled bitmap");
  assert.equal(after.resized - before.resized, 1, "AC12 viewport.resized once");
  assert.equal(after.presented - before.presented, 1, "AC12 one republish");
  assert.deepEqual(await t("map", "ratio", [[0, 0], [4, 2], [2, 1]]), camera, "AC12 the camera is unchanged");
  console.log("F-301 AC12: a ratio change republished once at 400 by 400 with the camera unchanged");
  assert.deepEqual(errors, []);
  await context.close();
}

// AC20, the target's session clear against a live view and after destroy.
async function sessionClearRow(browser) {
  const { errors, t, context } = await viewPage(browser);
  await t("make", "session", 200, 100);
  await t("stack", "session", ["/files/mono2.dcm"]);
  await t("show", "session", 0);
  await t("settle");
  const live = await t("blankCanvases");
  assert.notEqual(live.threw, null, "AC20 the live placeholder refuses width");
  console.log(`F-301 AC20 live view: blankCanvases threw "${live.threw}", recorded for F-306`);
  assert.equal(await t("destroy", "session"), 0);
  const destroyed = await t("blankCanvases");
  assert.deepEqual(destroyed, { threw: null, canvases: 0 }, "AC20 after destroy");
  console.log("F-301 AC20: after destroy blankCanvases ran with no throw and found no Ocelli canvas");
  assert.deepEqual(errors.filter((message) => !message.includes(live.threw)), []);
  await context.close();
}

// Slice F, AC24's driver. A Linux run is a development diagnostic, never
// acceptance, and nothing here is a threshold check.
async function cineRun(browser) {
  const seconds = 10;
  const ct = Array.from({ length: 100 }, (_, n) => `/ct/${n}.dcm`);
  const pt = Array.from({ length: 100 }, (_, n) => `/pt/${n}.dcm`);
  const runs = [];
  for (const [label, second] of [["split", ct], ["mixed", pt]]) {
    for (const prefetch of [false, true]) {
      const { errors, t, context, page } = await viewPage(browser, { deviceScaleFactor: 2, viewport: { width: 1100, height: 600 } });
      const urls = {
        left: ct.map((path) => `${path}?cine=${label}-${prefetch}-left`),
        right: second.map((path) => `${path}?cine=${label}-${prefetch}-right`),
      };
      const fetchCount = (url) => REQUESTS.get(url) ?? 0;
      await t("make", "left", 512, 512);
      await t("make", "right", 512, 512);
      await t("stack", "left", urls.left);
      await t("stack", "right", urls.right);
      await t("display", "left", DISPLAY);
      await t("display", "right", DISPLAY);
      const before = {
        left: urls.left.filter((url) => fetchCount(url) !== 0).length,
        right: urls.right.filter((url) => fetchCount(url) !== 0).length,
      };
      if (!prefetch) {
        // The warm pass: every index shown once, so each timed show is resident.
        for (let n = 0; n < 100; n += 1) {
          await t("show", "left", n);
          await t("show", "right", n);
        }
      } else {
        await t("show", "left", 0);
        await t("show", "right", 0);
        await t("prefetch", "left", [1, 2, 3, 4]);
        await t("prefetch", "right", [1, 2, 3, 4]);
      }
      await page.bringToFront();
      const result = await t("cine", ["left", "right"], 100, prefetch, seconds);
      assert.deepEqual(errors, []);
      await context.close();
      const run = `${label} ${prefetch ? "cold with prefetch" : "resident"}`;
      for (const view of result.views) {
        if (prefetch) {
          const counts = urls[view.name].map(fetchCount);
          view.coldFetches = {
            before: before[view.name],
            missing: counts.filter((count) => count === 0).length,
            repeated: counts.filter((count) => count > 1).length,
          };
        }
        console.log(
          `F-301 AC24 ${run} ${view.name}: ${view.presented} shown in ${seconds} s, ${view.perSecond.toFixed(1)} per second, p50 ${view.p50?.toFixed(1)} ms, p95 ${view.p95?.toFixed(1)} ms, resident ${view.resident}`,
        );
      }
      console.log(`F-301 AC24 ${run}: long tasks ${result.longTasks}, hidden ${result.hidden}, unfocused ${result.unfocused}`);
      runs.push({ series: label, cold: prefetch, ...result });
      if (!prefetch) {
        for (const view of result.views) {
          if (view.resident !== view.presented) console.log(`F-301 AC24 ${run} ${view.name}: INVALID, a timed show was not resident`);
        }
      }
    }
  }
  emit(browser, { seconds, runs });
  console.log("F-301 AC24: development diagnostic only, the measurement is the equipped Mac batch");
}

// Slice F, AC25 and AC30. 64 by 64 frames, stored as 4 bytes per pixel in
// the frame cache, 16384 bytes each, so a budget of 131072 holds 8.
async function memoryRun(browser) {
  const frameBytes = 64 * 64 * 4;
  const budget = 8 * frameBytes;
  const { errors, t, context } = await viewPage(browser);
  await t("make", "memory", 200, 200, { budget, workers: 1 });
  await t("stack", "memory", Array.from({ length: 17 }, (_, n) => `/mem/${n}.dcm`));
  await t("display", "memory", DISPLAY);
  await t("show", "memory", 0);
  await t("settle");
  const drawn = sha((await t("read", "memory")).data);
  await t("prefetch", "memory", Array.from({ length: 16 }, (_, n) => n + 1));
  await requested(t, ["/mem/16.dcm"], 1500);
  const counts = await t("counts", "memory");
  const over = counts.pressure.filter((reading) => reading.used > budget);
  assert.deepEqual(over, [], "AC30 used stays at or below the budget");
  assert.equal(sha((await t("read", "memory")).data), drawn, "AC30 the displayed frame stays drawn");
  // Newest first, stopping at the first miss, since a fetched show is
  // accepted into the cache and would displace an older kept frame.
  const kept = [];
  for (let n = 16; n >= 1; n -= 1) {
    const before = REQUESTS.get(`/mem/${n}.dcm`) ?? 0;
    const shown = await t("show", "memory", n);
    if (shown.resident !== true || (REQUESTS.get(`/mem/${n}.dcm`) ?? 0) !== before) break;
    kept.push(n);
  }
  console.log(
    `F-301 AC30: ${counts.pressure.length} pressure readings, max used ${Math.max(0, ...counts.pressure.map((r) => r.used))} of ${budget}, evicted ${counts.evicted}, resident after the prefetch ${JSON.stringify(kept)}`,
  );
  assert.deepEqual(kept, [16, 15, 14, 13, 12, 11, 10, 9], "AC30 the 8 most recently accepted frames are kept");
  // AC25 over 200 shows. The cache half reads every pressure event. The
  // memory half reads the render worker's memory.buffer.byteLength through
  // its status reply after show 100 and after show 200, and the growth over
  // the second 100 is at most one frame's bytes.
  for (let n = 0; n < 100; n += 1) await t("show", "memory", n % 17);
  const atHundred = await t("memoryBytes", "memory");
  for (let n = 100; n < 200; n += 1) await t("show", "memory", n % 17);
  const atTwoHundred = await t("memoryBytes", "memory");
  const readings = (await t("counts", "memory")).pressure;
  console.log(`F-301 AC25 cache half: ${readings.length} pressure readings over 200 shows, max used ${Math.max(0, ...readings.map((r) => r.used))} of ${budget}`);
  assert.ok(Number.isInteger(atHundred) && Number.isInteger(atTwoHundred), `AC25 memory readings ${atHundred} and ${atTwoHundred}`);
  console.log(`F-301 AC25 memory half: render worker memory ${atHundred} bytes after 100 shows, ${atTwoHundred} after 200, growth ${atTwoHundred - atHundred}, bound ${frameBytes}`);
  emit(browser, { frameBytes, budget, readings: readings.length, maxUsed: Math.max(0, ...readings.map((r) => r.used)), atHundred, atTwoHundred });
  assert.ok(readings.every((reading) => reading.used <= budget), "AC25 used stays at or below the budget");
  assert.ok(atTwoHundred - atHundred <= frameBytes, "AC25 the render worker's memory grows by at most one frame's bytes over the second 100 shows");
  assert.deepEqual(errors, []);
  await context.close();
}
// F-305 AC5, AC8 and AC9, the overlay surface over a real view.
//
// AC5: bright.dcm, 4 by 2 every pixel 200, in a 200 by 100 wrapper. The
// SVG rectangle from imageToElement(map, 0, 0) to (columns, rows) is
// measured in CSS pixels and times the ratio, against the lit box of the
// view's own bitmap in device pixels, both clipped to the canvas. Fit is
// scale 50, (0, 0) to (200, 100). Zoom 3 with pan (250, 130) is scale 150
// with image (0, 0) at (100 - 300 + 250, 50 - 150 + 130) = (50, 30), so its
// left and top edges are inside and its right and bottom clipped. Pan (30,
// 10) at zoom 1 puts (0, 0) at (30, 10). Each edge inside the canvas lies
// within one device pixel of the lit box.
//
// AC9: checker.dcm in a 128 by 128 wrapper, fit min(128 / 16, 128 / 16) =
// 8 CSS pixels per image pixel, and an app canvas of the same checkerboard
// placed with matrix(a, b, c, d, e, f). Two element screenshots, one with
// the layer hidden and one with the host hidden, and along every cell row
// and cell column the 15 interior cell edges of each lie within one device
// pixel of the other's.
const OVERLAY_CASES = [
  ["fit", { ...DISPLAY }],
  ["zoom 3, pan (250, 130)", { ...DISPLAY, zoom: 3, pan: { x: 250, y: 130 } }],
  ["pan (30, 10)", { ...DISPLAY, pan: { x: 30, y: 10 } }],
];
const OVERLAY_EXPECTED = { fit: [0, 0, 200, 100], "zoom 3, pan (250, 130)": [50, 30, 650, 330], "pan (30, 10)": [30, 10, 230, 110] };

/** Interior edges along a row or column of grey values: where a step crosses 128. */
function edges(values) {
  const found = [];
  for (let at = 1; at < values.length; at += 1) {
    if ((values[at - 1] >= 128) !== (values[at] >= 128)) found.push(at);
  }
  return found;
}

async function overlayRows(browser) {
  await mkdir(SHOTS, { recursive: true });
  for (const ratio of [1, 1.25, 2]) {
    const { errors, t, context, page } = await viewPage(browser, { deviceScaleFactor: ratio });
    await t("wrapped", "over", 200, 100, "rect");
    await t("stack", "over", ["/files/bright.dcm"]);
    for (const [label, display] of OVERLAY_CASES) {
      await t("display", "over", display);
      if ((await t("pixelMap", "over")) === null) await t("show", "over", 0);
      await t("settle");
      const box = await t("overlayBox", "over");
      const lit = await t("litBox", "over");
      const want = OVERLAY_EXPECTED[label];
      const got = [box.left, box.top, box.right, box.bottom];
      got.forEach((value, at) => assert.ok(Math.abs(value - want[at]) < 1e-3, `AC5 ${label} at ${ratio}: rectangle ${JSON.stringify(got)}`));
      const clip = (value, extent) => Math.min(Math.max(value * ratio, 0), extent);
      const overlay = [clip(box.left, lit.width), clip(box.top, lit.height), clip(box.right, lit.width), clip(box.bottom, lit.height)];
      const drawn = [lit.left, lit.top, lit.right, lit.bottom];
      overlay.forEach((value, at) =>
        assert.ok(Math.abs(value - drawn[at]) <= 1, `AC5 ${label} at ${ratio}: overlay ${JSON.stringify(overlay)} against lit ${JSON.stringify(drawn)}`),
      );
      console.log(`F-305 AC5 ${label} at ${ratio}: overlay ${overlay.map((v) => v.toFixed(2)).join(", ")} device px, lit ${drawn.join(", ")}`);
    }
    await shot(page, "over", `f305-ac5-${ratio}.png`);

    // AC8. A pointerdown on the canvas, under the layer, reaches the app's
    // wrapper unprevented with the canvas as its target, the wrapper's
    // non-passive wheel listener can prevent the scroll, and a child the
    // app opted in with pointer-events auto takes its own click.
    await t("listen", "over");
    await t("display", "over", DISPLAY);
    await t("settle");
    const origin = await page.locator("#over").boundingBox();
    const scrollBefore = await page.evaluate(() => window.scrollY);
    await page.mouse.move(origin.x + 150, origin.y + 60);
    await page.mouse.down();
    await page.mouse.up();
    await page.mouse.wheel(0, 120);
    await t("wait", 100);
    const scrollAfter = await page.evaluate(() => window.scrollY);
    await page.mouse.click(origin.x + 20, origin.y + 20);
    const heard = await t("heard", "over");
    assert.deepEqual(heard.find((event) => event.type === "pointerdown"), { type: "pointerdown", target: "canvas", prevented: false }, "AC8 pointerdown");
    assert.deepEqual(heard.find((event) => event.type === "wheel"), { type: "wheel", target: "canvas", prevented: true }, "AC8 wheel");
    assert.equal(scrollAfter, scrollBefore, "AC8 the prevented wheel scrolled nothing");
    assert.ok(heard.some((event) => event.type === "click" && event.target === "button"), `AC8 the opted-in child: ${JSON.stringify(heard)}`);
    console.log(`F-305 AC8 at ${ratio}: ${JSON.stringify(heard)}`);

    // AC9.
    await t("wrapped", "checker", 128, 128, "checker");
    await t("stack", "checker", ["/files/checker.dcm"]);
    await t("display", "checker", DISPLAY);
    await t("show", "checker", 0);
    await t("settle");
    const map = await t("pixelMap", "checker");
    assert.ok(Math.abs(map.affine.a - 8) < 1e-4 && Math.abs(map.affine.d - 8) < 1e-4, `AC9 scale ${JSON.stringify(map.affine)}`);
    const capture = async () => (await page.locator("#checker").screenshot()).toString("base64");
    await t("hide", "checker", "layer", true);
    const image = await t("pngRed", await capture());
    await t("hide", "checker", "layer", false);
    await t("hide", "checker", "host", true);
    const paint = await t("pngRed", await capture());
    await t("hide", "checker", "host", false);
    await shot(page, "checker", `f305-ac9-${ratio}.png`);
    assert.equal(image.width, paint.width);
    const side = image.width;
    let worst = 0;
    let counted = 0;
    for (let cell = 0; cell < 16; cell += 1) {
      const centre = Math.floor((cell + 0.5) * 8 * ratio);
      const lines = [
        [(grid) => grid.red.slice(centre * side, centre * side + side), "row"],
        [(grid) => Array.from({ length: side }, (_, y) => grid.red[y * side + centre]), "column"],
      ];
      for (const [line, axis] of lines) {
        const a = edges(line(image));
        const b = edges(line(paint));
        assert.equal(a.length, 15, `AC9 ${axis} ${cell} at ${ratio}: image edges ${JSON.stringify(a)}`);
        assert.equal(b.length, 15, `AC9 ${axis} ${cell} at ${ratio}: overlay edges ${JSON.stringify(b)}`);
        a.forEach((edge, at) => {
          worst = Math.max(worst, Math.abs(edge - b[at]));
          counted += 1;
        });
      }
    }
    assert.ok(worst <= 1, `AC9 at ${ratio}: largest edge offset ${worst} device px`);
    console.log(`F-305 AC9 at ${ratio}: ${counted} cell edges, largest offset ${worst} device px`);
    assert.deepEqual(errors, []);
    await context.close();
  }
}

// F-305 AC6, the overlay's lag behind a pan, measured. At ratio 2 a 200
// CSS pixel pan over 60 animation frames through setDisplay, the overlay
// re-rendered from onView only, recorded with CDP Page.startScreencast.
// bright.dcm in an 800 by 200 wrapper fits at 100, so image (0, 0) starts
// at (200, 0). Per captured frame, the image's left edge (the first column
// lit in a row 150 CSS pixels down) against the centre of the red bar the
// overlay centres on that edge (a row 10 CSS pixels down), in device
// pixels, signed positive when the overlay is ahead of a pan to the right.
// Hard acceptance: 100 ms after the last onView the offset is at most one
// device pixel. The plan states no bound on how long after the last
// setDisplay that last onView comes, so the time is printed and not
// asserted. The drag figures are a record. A Linux run is a
// development observation, the drag figure is the equipped Mac batch.
async function overlaySkewRun(browser) {
  const ratio = 2;
  const { errors, t, context, page } = await viewPage(browser, { deviceScaleFactor: ratio, viewport: { width: 900, height: 300 } });
  await t("wrapped", "skew", 800, 200, "bar");
  await t("stack", "skew", ["/files/bright.dcm"]);
  await t("display", "skew", DISPLAY);
  await t("show", "skew", 0);
  await t("settle");
  const box = await page.locator("#skew").boundingBox();
  const measure = async (base64) => {
    const rows = await t("pngRows", base64, 900, box.y + 150, box.y + 10);
    const left = Math.round(box.x * rows.scale);
    const lit = rows.lit.findIndex((value, at) => at >= left && value >= 100);
    const bar = rows.red.map((value, at) => (value > 128 ? at : -1)).filter((at) => at >= 0);
    if (lit < 0 || bar.length === 0) return null;
    const centre = (bar[0] + bar[bar.length - 1] + 1) / 2;
    // Frame pixels to device pixels.
    // Positive when the bar is right of the image edge, ahead of a pan to
    // the right.
    const signed = ((centre - lit) / rows.scale) * ratio;
    return { offset: Math.abs(signed), signed, lit, centre, scale: rows.scale };
  };
  const cdp = await context.newCDPSession(page);
  const captured = [];
  cdp.on("Page.screencastFrame", (frame) => {
    captured.push(frame.data);
    cdp.send("Page.screencastFrameAck", { sessionId: frame.sessionId }).catch(() => undefined);
  });
  await cdp.send("Page.enable");
  await cdp.send("Page.startScreencast", { format: "png", maxWidth: 900 * ratio, maxHeight: 300 * ratio, everyNthFrame: 1 });
  await t("wait", 200);
  const settledBefore = captured.length;
  const lastSet = await t("drag", "skew", 200, 60);
  const sample = await t("quiet", "skew", 100, lastSet);
  const dragEnd = captured.length;
  const screenshot = await cdp.send("Page.captureScreenshot", { format: "png" });
  await cdp.send("Page.stopScreencast");
  const { last: lastView } = await t("quiet", "skew", 300, lastSet);
  const settled = sample.last === lastView ? await measure(screenshot.data) : null;
  const during = [];
  for (const frame of captured.slice(settledBefore, dragEnd)) {
    const result = await measure(frame);
    if (result !== null) during.push(result.signed);
  }
  const over = during.filter((signed) => Math.abs(signed) > 1);
  const ahead = during.filter((signed) => signed > 1).length;
  const lead = Math.max(0, ...during);
  const lag = Math.max(0, ...during.map((signed) => -signed));
  console.log(
    `F-305 AC6 drag at ${ratio}: ${during.length} captured frames, ${over.length} with an offset over one device px, ${ahead} of them with the overlay ahead, largest lead ${lead.toFixed(2)} and largest lag ${lag.toFixed(2)} device px. Development observation, not the equipped figure`,
  );
  const settle = lastView - lastSet;
  console.log(
    `F-305 AC6 settle: the last onView ${settle.toFixed(1)} ms after the last setDisplay, offset ${settled === null ? "unmeasured" : settled.offset.toFixed(2)} device px, capture requested at ${sample.elapsed.toFixed(1)} ms after its onView`,
  );
  emit(browser, { ratio, captured: during.length, over: over.length, ahead, lead, lag, settleMs: settle, captureRequestMs: sample.elapsed, settled: settled === null ? null : settled.offset, settledSigned: settled === null ? null : settled.signed });
  assert.ok(settled !== null, "AC6 the settled frame shows the image edge and the bar");
  assert.ok(settled.offset <= 1, `AC6 settled offset ${settled.offset} device px, lit ${settled.lit}, bar centre ${settled.centre}`);
  assert.deepEqual(errors, []);
  await context.close();
}

// F-302 AC5 and AC6 on the real modules. Four 64 by 64 frames, each its
// own URL and so its own series, 16384 cached bytes each, under a budget of
// five frames, 81920 bytes. Three cached frames are 49152 bytes, at or above
// half the budget, the elevated band, and two are 32768, below half, the low
// band, so releasing one of three crosses a band. Development evidence on
// this host only.
async function releaseRow(browser) {
  const frameBytes = 64 * 64 * 4;
  const { errors, t, context } = await viewPage(browser);
  await t("make", "release", 200, 200, { workers: 1, budget: 5 * frameBytes });
  await t("stack", "release", Array.from({ length: 4 }, (_, n) => `/mem/${n}.dcm`));
  await t("display", "release", DISPLAY);
  for (const n of [0, 1, 2]) assert.equal((await t("show", "release", n)).resident, false);
  await t("settle");
  const fetchesOf = (n) => REQUESTS.get(`/mem/${n}.dcm`) ?? 0;
  const pressureBefore = (await t("counts", "release")).pressure.length;
  assert.equal(await t("releaseFrame", "release", 0), true, "AC5 frame 0 was cached");
  await t("settle");
  const afterOne = await t("counts", "release");
  assert.equal(afterOne.released, 0, "AC3 a one-frame release reports no cache.released");
  assert.equal(afterOne.pressure.length, pressureBefore + 1, "AC3 the band crossing pushes one cache.pressure");
  assert.equal(afterOne.pressure.at(-1).used, 2 * frameBytes, "AC3 used drops by one frame");
  assert.equal(await t("releaseFrame", "release", 0), false, "AC5 a second release finds nothing");
  const before = [0, 1].map(fetchesOf);
  assert.equal((await t("show", "release", 1)).resident, true, "AC5 frame 1 stays resident");
  assert.equal(fetchesOf(1), before[1], "AC5 frame 1 fetched nothing");
  assert.equal((await t("show", "release", 0)).resident, false, "AC5 frame 0 is fetched again");
  assert.equal(fetchesOf(0), before[0] + 1, "AC5 frame 0 fetched once more");
  await t("settle");
  const drawn = sha((await t("read", "release")).data);
  const beforeAll = await t("counts", "release");
  assert.equal(beforeAll.released, 0, "AC5 a one-frame release reports no cache.released");
  const count = await t("release", "release");
  assert.equal(count, 3, "AC5 release() frees frames 0, 1 and 2");
  await t("settle");
  assert.equal(sha((await t("read", "release")).data), drawn, "AC5 the frame on screen stays drawn");
  const afterAll = await t("counts", "release");
  const released = afterAll.released;
  assert.equal(released, 3, "AC5 one cache.released per series that held a frame");
  // The first series released leaves two frames, below half: one crossing.
  assert.equal(afterAll.pressure.length, beforeAll.pressure.length + 1, "AC5 release() crosses one band");
  assert.equal(afterAll.pressure.at(-1).used, 2 * frameBytes);
  const again = fetchesOf(1);
  assert.equal((await t("show", "release", 1)).resident, false, "AC5 every next show fetches");
  assert.equal(fetchesOf(1), again + 1);
  console.log(
    `F-302 AC5: releaseFrame true then false with one cache.pressure at ${afterOne.pressure.at(-1).used} bytes and no cache.released, frame 1 resident with no fetch, frame 0 fetched again, release() freed ${count} frames with ${released} cache.released events and one cache.pressure, the bitmap unchanged`,
  );
  const bodies = await t("releaseBodies", 1);
  const second = await t("releaseBodies", 1);
  assert.equal(bodies, 1, "AC6 the one decode worker held a body");
  assert.equal(second, 0, "AC6 a second purge finds none");
  const fetched = fetchesOf(2);
  assert.equal((await t("show", "release", 2)).resident, false);
  assert.equal(fetchesOf(2), fetched + 1, "AC6 the next show fetches its file again");
  console.log(`F-302 AC6: releaseBodies() resolved ${bodies} then ${second}, and the next show fetched its file again`);
  assert.deepEqual(errors, []);
  await context.close();
}

let browser;
try {
  const approved = process.env.OCELLI_F262_CHROME_VERSION ?? "";
  if (STACK_HEADED) assert.match(approved, /^\d+\.\d+\.\d+\.\d+$/, "set the approved OCELLI_F262_CHROME_VERSION for a headed run");
  browser = await chromium.launch(STACK_HEADED ? { channel: "chrome", headless: false } : { headless: true });
  if (STACK_HEADED) assert.equal(browser.version(), approved, "Chrome stable differs from the approved recording version");
  if (MODE === null) await f300Rows(browser);
  if (MODE === null) await f301Rows(browser);
  if (MODE === null || MODE === "--part10-url") await f299Row(browser);
  if (MODE === "--dpr") await dprRows(browser);
  if (MODE === "--dpr-change") await dprChangeRow(browser);
  if (MODE === "--session-clear") await sessionClearRow(browser);
  if (MODE === "--cine") await cineRun(browser);
  if (MODE === "--memory") await memoryRun(browser);
  if (MODE === "--overlay") await overlayRows(browser);
  if (MODE === "--overlay-skew") await overlaySkewRun(browser);
  if (MODE === "--release") await releaseRow(browser);
} finally {
  await browser?.close();
  server.close();
}
