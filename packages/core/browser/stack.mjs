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

import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const { chromium } = require("../../../tools/oracle/node_modules/playwright");

const ROOT = fileURLToPath(new URL("../../..", import.meta.url));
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

const FILES = {
  "/files/voi.dcm": voiLutInstance(),
  "/files/rgb.dcm": rgbInstance(),
  "/files/range.dcm": rangeInstance(),
  "/files/pt.dcm": percentileInstance(),
};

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
  const path = new URL(request.url, "http://localhost").pathname;
  if (path === "/") {
    response.writeHead(200, { "content-type": "text/html" });
    response.end(HARNESS);
    return;
  }
  if (Object.hasOwn(FILES, path)) {
    response.writeHead(200, { "content-type": "application/dicom", "content-length": FILES[path].length });
    response.end(FILES[path]);
    return;
  }
  for (const [prefix, directory] of Object.entries(MOUNTS)) {
    if (!path.startsWith(prefix)) continue;
    const file = normalize(join(directory, path.slice(prefix.length)));
    if (!file.startsWith(directory)) break;
    try {
      const body = await readFile(file);
      response.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" });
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
const browser = await chromium.launch();
try {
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
} finally {
  await browser.close();
  server.close();
}
