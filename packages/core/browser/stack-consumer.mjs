// F-304. The browser consumer proof outside the workspace.
//
// Packs @ocelli/core, @ocelli/react and @ocelli/wasm from this tree,
// installs them with the migration target's own toolchain into a temp
// directory, type-checks and builds the template in `stack-consumer/` at
// the target's `/app/` base, vendors the wasm package same-origin under
// `/vendor/ocelli-wasm/`, serves every response under the strict embedding
// policy of `docs/lld/typescript-packaging.md`, and drives Chromium. The
// drawn pixels are checked two ways and kept apart:
//
// - Independent. Sampled canvas pixels equal values computed here from the
//   file, read by this repository's development dcmjs oracle outside the
//   packed consumer, through HLD 18.1's modality
//   transform, PS3.3 C.11.2.1.2's LINEAR window, the cornerstone3D 1024-wide
//   ramp grey LINEAR draws through for parity (`crates/ocelli-render/src/
//   colour.rs:453-460`, restated here, not called), and the mapping of
//   `docs/lld/viewport.md`, never from Ocelli code. The RGB frame's values
//   are the plan's hand values from `scripts/corpus_synth.py`'s `rgb_ramp`.
// - Consistent. Each screenshot equals, over every pixel, the bytes the
//   native producer `crates/ocelli-wasm/tests/consumer_bytes.rs` draws for
//   the same file, frame, CSS extent and device pixel ratio.
//
//   node packages/core/browser/stack-consumer.mjs --floor     synthetic frames, no corpus needed
//   node packages/core/browser/stack-consumer.mjs --corpus    the real CT from corpus/data
//   node packages/core/browser/stack-consumer.mjs --self-test the arithmetic, the build-id rule, the cleanup
//
// `--keep` leaves the temp directory and prints it. `--mutate invert`,
// `frame-zero`, `producer-dpr`, `workspace-type`, `paths`, `alias`,
// `symlink-alias` and `missing-destroy` change the template copy, the
// installed packages or the producer's input so the matching comparison goes
// red. Every `--floor` and `--corpus` run executes the `--self-test`
// arithmetic first and stops if it fails. A mutation that does not apply is refused,
// and a mutated run that passes exits 1. The view's RGB frame is the synthetic
// `sc_rgb_interleaved.dcm`. The corpus holds no real colour row, so the
// backlog's "a real RGB frame" is not met by this proof.

import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { extname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { setInterval } from "node:timers";
import { fileURLToPath, pathToFileURL } from "node:url";
import { inflateSync } from "node:zlib";

import { installPacks, listen, mime, root, withConsumerDir } from "./consumer-kit.mjs";

const ARGS = process.argv.slice(2);
const KEEP = ARGS.includes("--keep");
const MUTATIONS = ["invert", "frame-zero", "producer-dpr", "workspace-type", "paths", "alias", "symlink-alias", "missing-destroy"];
const MUTATE = ARGS.includes("--mutate") ? ARGS[ARGS.indexOf("--mutate") + 1] : null;
if (MUTATE !== null && !MUTATIONS.includes(MUTATE)) throw new Error(`--mutate takes one of ${MUTATIONS.join(", ")}`);
const VARIANT = ARGS.includes("--corpus") ? "corpus" : ARGS.includes("--floor") ? "floor" : null;

const TEMPLATE = join(root, "packages/core/browser/stack-consumer");
const PYTHON = process.env.OCELLI_PYTHON ?? join(root, ".venv/bin/python");
const CSS_W = 200;
const CSS_H = 240;
const DPR = 1;
/** The template's page background, `rgb(17, 34, 51)` in `src/main.tsx`. */
const BACKGROUND = [17, 34, 51];
const TYPES = { ...mime, ".dcm": "application/dicom", ".json": "application/json" };

const FIXTURES = {
  ct: { floor: "synthetic/ct_series_uniform/slice_000.dcm", corpus: "real/ct_cmb_mml/00000001.dcm", case: "ct_series_uniform" },
  rgb: { floor: "synthetic/sc_rgb_interleaved.dcm", corpus: "synthetic/sc_rgb_interleaved.dcm", case: "sc_rgb_interleaved" },
  mf: { floor: "synthetic/ct_multiframe_perframe.dcm", corpus: "synthetic/ct_multiframe_perframe.dcm", case: "ct_multiframe_perframe" },
};

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const git = (...args) => execFileSync("git", args, { cwd: root, encoding: "utf8" }).trim();

// ---------------------------------------------------------------------------
// The arithmetic, independent of Ocelli.

/**
 * PS3.3 C.11.2.1.2, LINEAR, HLD 18.2 as transcribed in the plan, with ymin 0
 * and ymax 255. Requires w >= 1.
 */
export function linear(x, c, w) {
  assert(w >= 1, "LINEAR requires a width of at least 1");
  const centre = c - 0.5;
  const span = w - 1;
  if (x <= centre - span / 2) return 0;
  if (x > centre + span / 2) return 255;
  return ((x - centre) / span + 0.5) * 255;
}

/**
 * The byte a grey LINEAR or LINEAR_EXACT display value draws on this route.
 * Grey LINEAR and LINEAR_EXACT draw through the cornerstone3D 5.8.2 ramp
 * for parity, `crates/ocelli-render/src/colour.rs:453-460`, and
 * `docs/lld/pixel-pipeline.md` measures the same ramp under D14 for the
 * percentile window. The tier C raster quantises through that 1024-wide ramp,
 * which samples `i / 1023`, stores `255 * table` rounding half to even, and
 * is read NEAREST after CLAMP_TO_EDGE, so texel `floor(1024 * y / 255)`
 * clamped to 0 and 1023. It moves a display value by at most 255 / 1023.
 */
export function rampByte(y) {
  if (y <= 0) return 0;
  if (y >= 255) return 255;
  const bin = Math.min(1023, Math.max(0, Math.floor((y / 255) * 1024)));
  const value = (255 * bin) / 1023;
  const floor = Math.floor(value);
  const fraction = value - floor;
  return fraction > 0.5 || (fraction === 0.5 && floor % 2 === 1) ? floor + 1 : floor;
}

/** `scripts/corpus_synth.py` `rgb_ramp` for 12 rows and 20 columns. */
export function rgbRamp(i, j) {
  const red = Math.floor((255 * j) / 19);
  const green = Math.floor((255 * i) / 11);
  return [red, green, Math.floor((red + green) / 2)];
}

/** The plan's AC8 hand values, texel (i, j) to stored (R, G, B). */
const RGB_HAND = [
  [[0, 0], [0, 0, 0]],
  [[5, 10], [134, 115, 124]],
  [[11, 0], [0, 255, 127]],
  [[0, 19], [255, 0, 127]],
  [[11, 19], [255, 255, 255]],
];

/**
 * `docs/lld/viewport.md` "The mapping" at fit, zoom 1, no pan, no rotation
 * or flip: the image is `columns * columnMm` by `rows * rowMm`, the scale is
 * the largest that fits the canvas, the margin is split equally, and a
 * canvas pixel is sampled at its centre. Returns the image point.
 */
export function canvasToImage(px, py, image) {
  const width = image.columns * image.columnMm;
  const height = image.rows * image.rowMm;
  const scale = Math.min(CSS_W / width, CSS_H / height);
  const left = (CSS_W - width * scale) / 2;
  const top = (CSS_H - height * scale) / 2;
  return {
    x: (px + 0.5 - left) / scale / image.columnMm,
    y: (py + 0.5 - top) / scale / image.rowMm,
  };
}

/** The canvas pixel whose centre lies nearest texel (i, j)'s centre. */
function pixelForTexel(i, j, image) {
  const width = image.columns * image.columnMm;
  const height = image.rows * image.rowMm;
  const scale = Math.min(CSS_W / width, CSS_H / height);
  const left = (CSS_W - width * scale) / 2;
  const top = (CSS_H - height * scale) / 2;
  return [Math.floor(left + (j + 0.5) * image.columnMm * scale), Math.floor(top + (i + 0.5) * image.rowMm * scale)];
}

// ---------------------------------------------------------------------------
// The file, read by the repository's development dcmjs oracle.

function first(value) {
  return Array.isArray(value) ? value[0] : value;
}

/** Stored values, modality pair, window and spacing of one frame. */
function readFrame(dcmjs, path, frame) {
  const bytes = readFileSync(path);
  const buffer = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
  const ds = dcmjs.data.DicomMetaDictionary.naturalizeDataset(dcmjs.data.DicomMessage.readFile(buffer).dict);
  const perFrame = first(ds.PerFrameFunctionalGroupsSequence) === undefined ? null : ds.PerFrameFunctionalGroupsSequence[frame];
  const shared = first(ds.SharedFunctionalGroupsSequence) ?? null;
  const group = (name) => first(perFrame?.[name]) ?? first(shared?.[name]) ?? null;
  const transform = group("PixelValueTransformationSequence") ?? ds;
  const voi = group("FrameVOILUTSequence") ?? ds;
  const measures = group("PixelMeasuresSequence") ?? ds;
  const spacing = measures.PixelSpacing ?? [1, 1];
  const samples = ds.SamplesPerPixel ?? 1;
  assert.equal(ds.BitsAllocated, samples === 1 ? 16 : 8, `${path}: the reader handles 16-bit grey and 8-bit colour`);
  assert.equal(ds.HighBit, ds.BitsStored - 1, `${path}: High Bit must be Bits Stored - 1`);
  const pixels = ds.Rows * ds.Columns;
  const data = Buffer.from(first(ds.PixelData));
  const frameBytes = pixels * samples * (ds.BitsAllocated / 8);
  const view = data.subarray(frame * frameBytes, (frame + 1) * frameBytes);
  assert.equal(view.length, frameBytes, `${path}: frame ${frame} is outside the pixel data`);
  const stored = (i, j) => {
    if (samples === 3) {
      const at = (i * ds.Columns + j) * 3;
      return [view[at], view[at + 1], view[at + 2]];
    }
    // PS3.5 8.1.1: Bits Stored from bit 0, two's complement when signed.
    let value = view.readUInt16LE((i * ds.Columns + j) * 2) & ((1 << ds.BitsStored) - 1);
    if (ds.PixelRepresentation === 1 && value >= 1 << (ds.BitsStored - 1)) value -= 1 << ds.BitsStored;
    return value;
  };
  const fn = first(voi.VOILUTFunction) ?? "LINEAR";
  return {
    rows: ds.Rows,
    columns: ds.Columns,
    rowMm: Number(spacing[0]),
    columnMm: Number(spacing[1]),
    samples,
    stored,
    slope: Number(first(transform.RescaleSlope) ?? 1),
    intercept: Number(first(transform.RescaleIntercept) ?? 0),
    centre: Number(first(voi.WindowCenter)),
    width: Number(first(voi.WindowWidth)),
    fn,
  };
}

/** HLD 18.1 then LINEAR, the real-valued byte a texel should draw. */
function expectedGrey(image, i, j) {
  assert.equal(image.fn, "LINEAR", "the CT frames here declare LINEAR or no function");
  return linear(image.stored(i, j) * image.slope + image.intercept, image.centre, image.width);
}

/**
 * Up to 16 points at texel centres: canvas pixels whose sampled image point
 * lies within the middle half of one texel. Twelve take values inside the
 * window, the rest come from the corners. A value within 0.001 of a ramp
 * bin edge is excluded, because f32 arithmetic may land on either side.
 */
function ctPoints(image) {
  const candidates = [];
  for (let i = 0; i < image.rows; i += 1) {
    for (let j = 0; j < image.columns; j += 1) {
      const [px, py] = pixelForTexel(i, j, image);
      const point = canvasToImage(px, py, image);
      const fx = point.x - Math.floor(point.x);
      const fy = point.y - Math.floor(point.y);
      if (Math.floor(point.x) !== j || Math.floor(point.y) !== i || fx < 0.25 || fx > 0.75 || fy < 0.25 || fy > 0.75) continue;
      const y = expectedGrey(image, i, j);
      const edge = (y / 255) * 1024;
      if (y > 0 && y < 255 && Math.abs(edge - Math.round(edge)) < 0.001) continue;
      candidates.push({ i, j, px, py, y });
    }
  }
  const inside = candidates.filter((point) => point.y > 0 && point.y < 255);
  const step = Math.max(1, Math.floor(inside.length / 12));
  const picked = inside.filter((_, at) => at % step === 0).slice(0, 12);
  for (const corner of [candidates[0], candidates.at(-1), candidates[Math.floor(candidates.length / 3)], candidates[Math.floor((2 * candidates.length) / 3)]]) {
    if (corner !== undefined && !picked.includes(corner)) picked.push(corner);
  }
  return picked.slice(0, 16);
}

/**
 * Compare a grey frame's screenshot with the rule: each point draws the ramp
 * byte of its LINEAR value exactly, and so lies within 0.5 + 255 / 1023 of
 * the real-valued y. The first failure, or null.
 */
function greyFailure(shot, image) {
  for (const point of ctPoints(image)) {
    const at = (point.py * shot.width + point.px) * 4;
    const [r, g, b] = shot.rgba.subarray(at, at + 3);
    const expected = rampByte(point.y);
    if (r !== g || g !== b || r !== expected) {
      return `texel (${point.i}, ${point.j}) at canvas (${point.px}, ${point.py}) drew (${r}, ${g}, ${b}), expected ${expected} from y ${point.y.toFixed(3)}`;
    }
  }
  return null;
}

/** The largest distance of a drawn point from its real-valued y. */
function greyDistance(shot, image) {
  return Math.max(...ctPoints(image).map((point) => Math.abs(shot.rgba[(point.py * shot.width + point.px) * 4] - point.y)));
}

// ---------------------------------------------------------------------------
// PNG, for the element screenshots. 8-bit RGB or RGBA, not interlaced.

export function decodePng(png) {
  assert.equal(png.subarray(0, 8).toString("hex"), "89504e470d0a1a0a", "not a PNG");
  let at = 8;
  let header = null;
  const data = [];
  while (at < png.length) {
    const length = png.readUInt32BE(at);
    const type = png.toString("ascii", at + 4, at + 8);
    const body = png.subarray(at + 8, at + 8 + length);
    if (type === "IHDR") {
      header = { width: body.readUInt32BE(0), height: body.readUInt32BE(4), depth: body[8], colour: body[9], interlace: body[12] };
    } else if (type === "IDAT") data.push(body);
    at += 12 + length;
  }
  assert(header !== null && header.depth === 8 && header.interlace === 0 && [2, 6].includes(header.colour), "unsupported PNG");
  const channels = header.colour === 6 ? 4 : 3;
  const stride = header.width * channels;
  const raw = inflateSync(Buffer.concat(data));
  const out = Buffer.alloc(header.width * header.height * 4);
  let previous = Buffer.alloc(stride);
  for (let y = 0; y < header.height; y += 1) {
    const filter = raw[y * (stride + 1)];
    const line = Buffer.from(raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
    for (let x = 0; x < stride; x += 1) {
      const a = x >= channels ? line[x - channels] : 0;
      const b = previous[x];
      const c = x >= channels ? previous[x - channels] : 0;
      let add = 0;
      if (filter === 1) add = a;
      else if (filter === 2) add = b;
      else if (filter === 3) add = (a + b) >> 1;
      else if (filter === 4) {
        const p = a + b - c;
        const pa = Math.abs(p - a);
        const pb = Math.abs(p - b);
        const pc = Math.abs(p - c);
        add = pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
      } else assert.equal(filter, 0, `PNG filter ${filter}`);
      line[x] = (line[x] + add) & 0xff;
    }
    for (let x = 0; x < header.width; x += 1) {
      const target = (y * header.width + x) * 4;
      out[target] = line[x * channels];
      out[target + 1] = line[x * channels + 1];
      out[target + 2] = line[x * channels + 2];
      out[target + 3] = channels === 4 ? line[x * channels + 3] : 255;
    }
    previous = line;
  }
  return { width: header.width, height: header.height, rgba: out };
}

// ---------------------------------------------------------------------------
// AC1, the build identity, by package_check.py's own rule.

function identityProblems(tarball, version) {
  const script = [
    "import json, sys",
    "from pathlib import Path",
    "sys.path.insert(0, sys.argv[1])",
    "import package_check",
    "print(json.dumps(package_check.wasm_identity_from_tarball(Path(sys.argv[2]), sys.argv[3])))",
  ].join("\n");
  return JSON.parse(execFileSync(PYTHON, ["-c", script, join(root, "scripts"), tarball, version], { cwd: root, encoding: "utf8" }));
}

function identityRuleProblems(buildId, modules) {
  const script = [
    "import hashlib, json, sys",
    "sys.path.insert(0, sys.argv[1])",
    "import package_check",
    "modules = {name: bytes.fromhex(value) for name, value in json.loads(sys.argv[3]).items()}",
    "print(json.dumps(package_check.wasm_identity_problems(sys.argv[2].encode(), modules, sys.argv[4], sys.argv[5], sys.argv[6])))",
  ].join("\n");
  return JSON.parse(
    execFileSync(PYTHON, ["-c", script, join(root, "scripts"), JSON.stringify(buildId), JSON.stringify(modules), git("rev-parse", "HEAD"), git("write-tree"), "0.1.0"], {
      cwd: root,
      encoding: "utf8",
    }),
  );
}

// ---------------------------------------------------------------------------
// The fixtures. No DICOM is written into the repository.

function manifestDigests() {
  const rows = readFileSync(join(root, "corpus/manifest.tsv"), "utf8").split("\n").slice(1).filter(Boolean);
  return new Map(rows.map((row) => row.split("\t")).map((cells) => [cells[0], cells[7]]));
}

function fixtures(variant, consumer) {
  const digests = manifestDigests();
  const out = {};
  for (const [name, row] of Object.entries(FIXTURES)) {
    const path = row[variant];
    let file = join(root, "corpus/data", path);
    if (!existsSync(file)) {
      assert.equal(variant, "floor", `the corpus variant needs corpus/data/${path}`);
      const synth = join(consumer, "synth");
      execFileSync(PYTHON, [join(root, "scripts/corpus_synth.py"), "--out", synth, "--case", row.case], { cwd: root, stdio: "ignore" });
      file = join(synth, path);
      console.log(`generated ${path} with scripts/corpus_synth.py --case ${row.case}`);
    }
    const digest = sha256(readFileSync(file));
    assert.equal(digest, digests.get(path), `${path} hashes to ${digest}, which is not its corpus/manifest.tsv row`);
    console.log(`frame file ${name} ${path} sha256 ${digest}`);
    out[name] = file;
  }
  return out;
}

// ---------------------------------------------------------------------------
// The host: the app, the vendored library, the files, one policy.

function readPolicy() {
  const text = readFileSync(join(root, "docs/lld/typescript-packaging.md"), "utf8");
  const block = /<!-- ocelli:csp -->\s*```text\s*\nContent-Security-Policy: ([^\n]+)\n```/u.exec(text);
  assert(block !== null, "docs/lld/typescript-packaging.md has no marked policy block");
  return block[1].trim();
}

function inside(base, path) {
  const target = resolve(base, `.${path}`);
  return target === base || target.startsWith(base + sep) ? target : null;
}

function hostHandler({ dist, vendor, files, log, slow }) {
  return (request, response) => {
    const url = new URL(request.url, "http://localhost");
    const entry = { path: url.pathname + url.search, status: 0 };
    log.push(entry);
    const send = (status, body = "", type = null) => {
      entry.status = status;
      response.writeHead(status, type === null ? {} : { "Content-Type": type }).end(body);
    };
    const file = (path) => {
      try {
        if (path === null || !statSync(path).isFile()) return send(404);
        return send(200, readFileSync(path), TYPES[extname(path)] ?? "application/octet-stream");
      } catch {
        return send(404);
      }
    };
    if (url.pathname.startsWith("/files/")) {
      const name = url.pathname.slice("/files/".length);
      if (name === "slow.dcm") {
        slow.arrived(entry);
        slow.release.then(() => file(files.ct));
        return undefined;
      }
      const known = { "ct.dcm": files.ct, "rgb.dcm": files.rgb, "mf.dcm": files.mf }[name];
      return known === undefined ? send(404) : file(known);
    }
    if (url.pathname === "/probe/eval-worker.js") {
      // AC5's worker-side control: an eval the policy refuses inside a worker.
      return send(200, 'try { eval("1"); } catch { /* refused */ }', TYPES[".js"]);
    }
    if (url.pathname.startsWith("/vendor/ocelli-wasm/")) return file(inside(vendor, url.pathname.slice("/vendor/ocelli-wasm".length)));
    if (url.pathname === "/app/") return file(join(dist, "index.html"));
    if (url.pathname.startsWith("/app/")) return file(inside(dist, url.pathname.slice("/app".length)));
    return send(404);
  };
}

function slowGate() {
  let open;
  let seen;
  const gate = { release: new Promise((resolve) => (open = resolve)), seen: new Promise((resolve) => (seen = resolve)) };
  gate.arrived = (entry) => seen(entry);
  gate.open = () => open();
  return gate;
}

// ---------------------------------------------------------------------------
// The page.

const PANE = (pane) => `[data-pane="${pane}"]`;

async function paneState(page, pane) {
  return page.locator(PANE(pane)).evaluate((node) => ({ ...node.dataset }));
}

async function waitCount(page, pane, count) {
  await page.waitForFunction(
    ([selector, wanted]) => Number(document.querySelector(selector)?.dataset.count ?? 0) >= wanted,
    [PANE(pane), count],
    { timeout: 60_000 },
  );
  return paneState(page, pane);
}

async function settle(page) {
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 300)))));
}

/** The pane's canvas as composited, twice, and the two must agree. */
async function shot(page, pane) {
  const take = async () => decodePng(await page.locator(`${PANE(pane)} canvas`).screenshot({ animations: "disabled" }));
  const one = await take();
  await settle(page);
  const two = await take();
  assert(one.rgba.equals(two.rgba), `pane ${pane}'s screenshot is not stable`);
  assert.equal(one.width, CSS_W * DPR);
  assert.equal(one.height, CSS_H * DPR);
  return one;
}

function rgbFailure(drawn) {
  for (const [[i, j], value] of RGB_HAND) {
    const at = ((20 * i + 10) * drawn.width + 10 * j + 5) * 4;
    const got = [...drawn.rgba.subarray(at, at + 3)];
    if (got.join() !== value.join()) return `texel (${i}, ${j}) at canvas (${10 * j + 5}, ${20 * i + 10}) drew (${got}), expected (${value})`;
  }
  return null;
}

/** AC9. The native producer's bytes, composited over the page background. */
function producerBytes(consumer, file, frame) {
  const out = join(consumer, `native-${frame}-${createHash("sha256").update(file).digest("hex").slice(0, 8)}.rgba`);
  const env = {
    ...process.env,
    OCELLI_CONSUMER_FILE: file,
    OCELLI_CONSUMER_FRAME: String(frame),
    OCELLI_CONSUMER_CSS_W: String(CSS_W),
    OCELLI_CONSUMER_CSS_H: String(CSS_H),
    OCELLI_CONSUMER_DPR: String(MUTATE === "producer-dpr" ? 2 : DPR),
    OCELLI_CONSUMER_OUT: out,
  };
  const stdout = execFileSync(
    "cargo",
    ["test", "-q", "-p", "ocelli-wasm", "--features", "decode-worker", "--test", "consumer_bytes", "--", "--ignored", "--nocapture"],
    { cwd: root, env, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], maxBuffer: 1 << 26 },
  );
  const line = stdout.split("\n").find((text) => text.startsWith("consumer_bytes:"));
  console.log(line);
  const rgba = readFileSync(out);
  const composited = Buffer.alloc(rgba.length);
  for (let at = 0; at < rgba.length; at += 4) {
    const alpha = rgba[at + 3];
    assert(alpha === 0 || alpha === 255, "the producer wrote a partial alpha");
    for (let c = 0; c < 3; c += 1) composited[at + c] = alpha === 255 ? rgba[at + c] : BACKGROUND[c];
    composited[at + 3] = 255;
  }
  return composited;
}

function byteDiff(name, drawn, native) {
  if (drawn.rgba.length !== native.length) return `${name}: the screenshot has ${drawn.rgba.length} bytes and the producer ${native.length}`;
  let count = 0;
  let firstAt = -1;
  let max = 0;
  for (let at = 0; at < native.length; at += 1) {
    const delta = Math.abs(drawn.rgba[at] - native[at]);
    if (delta === 0) continue;
    count += 1;
    if (firstAt < 0) firstAt = at;
    max = Math.max(max, delta);
  }
  if (count === 0) return null;
  const pixel = Math.floor(firstAt / 4);
  return `${name}: ${count} bytes differ, first at canvas (${pixel % drawn.width}, ${Math.floor(pixel / drawn.width)}), maximum ${max}`;
}

/** Apply one mutation, refusing one whose text is not there. */
function mutateFile(path, from, to) {
  const text = readFileSync(path, "utf8");
  assert(text.includes(from), `--mutate ${MUTATE}: ${path} has no ${JSON.stringify(from)}, so the mutation would not apply`);
  writeFileSync(path, text.replace(from, to));
}

/** `vite build` through the consumer's own Vite, with a module id recorder. */
/** Ids Vite gives modules that are not files. Every other id must be a file inside the consumer. */
const VIRTUAL_IDS = ["vite/modulepreload-polyfill.js"];

/** Every id, after its query and Rollup's virtual prefix go, whose real path is not inside `consumer`. */
function outsideConsumer(ids, consumer) {
  const home = realpathSync(consumer) + sep;
  return [...ids].filter((raw) => {
    const id = raw.replace(/^\0/u, "").split("?")[0];
    if (VIRTUAL_IDS.includes(id)) return false;
    if (!isAbsolute(id) || !existsSync(id)) return true;
    return !realpathSync(id).startsWith(home);
  });
}

async function viteBuild(app) {
  const ids = new Set();
  const recorder = () => ({
    name: "f304-module-ids",
    buildEnd() {
      for (const id of this.getModuleIds()) ids.add(id);
    },
  });
  const vite = await import(pathToFileURL(join(app, "node_modules/vite/dist/node/index.js")).href);
  await vite.build({
    root: app,
    configFile: join(app, "vite.config.mjs"),
    plugins: [recorder()],
    worker: { plugins: () => [recorder()] },
  });
  return ids;
}

function samePixels(a, b) {
  return a.rgba.equals(b.rgba);
}

/** Policy observations: the page's own events and the CDP Audits domain, page and workers. */
async function watchPolicy(context, page, observed) {
  await context.addInitScript(() => {
    window.__violations = [];
    window.addEventListener("securitypolicyviolation", (event) => window.__violations.push(`${event.violatedDirective} ${event.blockedURI}`));
  });
  return watchIssues(context, page, observed);
}

/** The CDP Audits domain over one page and every worker it starts. */
async function watchIssues(context, page, observed) {
  const cdp = await context.newCDPSession(page);
  cdp.on("Audits.issueAdded", ({ issue }) => observed.issues.push(`page ${issue.code}`));
  await cdp.send("Audits.enable");
  let id = 1;
  cdp.on("Target.attachedToTarget", ({ sessionId, targetInfo }) => {
    observed.targets.push(targetInfo.type);
    id += 1;
    void cdp
      .send("Target.sendMessageToTarget", { sessionId, message: JSON.stringify({ id, method: "Audits.enable" }) })
      .catch(() => undefined);
  });
  cdp.on("Target.receivedMessageFromTarget", ({ message }) => {
    const parsed = JSON.parse(message);
    if (parsed.method === "Audits.issueAdded") observed.issues.push(`worker ${parsed.params.issue.code}`);
  });
  await cdp.send("Target.setAutoAttach", { autoAttach: true, waitForDebuggerOnStart: false, flatten: false });
  return cdp;
}

function freePort() {
  return new Promise((done, fail) => {
    const probe = createServer();
    probe.once("error", fail);
    probe.listen(0, "127.0.0.1", () => {
      const { port } = probe.address();
      probe.close(() => done(port));
    });
  });
}

// ---------------------------------------------------------------------------
// The run.

let active = null;
let child = null;
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => {
    child?.kill("SIGTERM");
    if (active !== null) rmSync(active, { recursive: true, force: true });
    process.exit(signal === "SIGINT" ? 130 : 143);
  });
}

function query(v1, v2) {
  return `?v1=${encodeURIComponent(v1)}&v2=${encodeURIComponent(v2)}`;
}

async function drive(browser, base, files, dcmjs, consumer, log, slow, policy) {
  const observed = { issues: [], targets: [] };
  const context = await browser.newContext({ viewport: { width: 640, height: 400 }, deviceScaleFactor: DPR });
  const page = await context.newPage();
  const errors = [];
  const requests = [];
  page.on("pageerror", (error) => errors.push(error.message));
  context.on("request", (request) => requests.push(request.url()));
  const headerless = [];
  let responses = 0;
  context.on("response", (response) => {
    responses += 1;
    if (response.headers()["content-security-policy"] !== policy) headerless.push(response.url());
  });
  await watchPolicy(context, page, observed);

  const ct = readFrame(dcmjs, files.ct, 0);
  const rgb = readFrame(dcmjs, files.rgb, 0);
  for (const [[i, j], value] of RGB_HAND) assert.deepEqual(rgb.stored(i, j), value, `the RGB file's texel (${i}, ${j})`);

  // AC7.
  await page.goto(`${base}/app/${query("/files/ct.dcm?_cb=1", "/files/rgb.dcm?_cb=1")}`);
  const one = await waitCount(page, 1, 1);
  const two = await waitCount(page, 2, 1);
  assert.equal(one.status, "shown", `view 1 resolved ${one.status} ${one.code}`);
  assert.equal(two.status, "shown", `view 2 resolved ${two.status} ${two.code}`);
  assert.equal(one.kind, "monochrome");
  assert.equal(two.kind, "rgb");
  console.log("AC7: view 1 shown, facts.kind monochrome. View 2 shown, facts.kind rgb");
  await settle(page);
  const ctShot = await shot(page, 1);
  const rgbShot = await shot(page, 2);

  // AC8.
  const rgbWrong = rgbFailure(rgbShot);
  assert.equal(rgbWrong, null, `AC8 RGB: ${rgbWrong}`);
  const ctWrong = greyFailure(ctShot, ct);
  assert.equal(ctWrong, null, `AC8 CT: ${ctWrong}`);
  console.log(
    `AC8: the RGB frame's 5 hand values drawn exactly. The CT's ${ctPoints(ct).length} points draw the ramp byte of LINEAR exactly, at most ${greyDistance(ctShot, ct).toFixed(3)} from the real-valued y`,
  );

  // AC9.
  const nativeCt = producerBytes(consumer, files.ct, 0);
  const nativeRgb = producerBytes(consumer, files.rgb, 0);
  const differs = [byteDiff("CT", ctShot, nativeCt), byteDiff("RGB", rgbShot, nativeRgb)].filter(Boolean);
  assert.deepEqual(differs, [], `AC9: ${differs.join(". ")}`);
  console.log(`AC9: both screenshots equal the native producer over all ${CSS_W * CSS_H} pixels`);

  // AC11.
  await page.evaluate(() => window.ocelliConsumer.setFile(1, "/files/missing.dcm?_cb=1"));
  const missing = await waitCount(page, 1, 2);
  assert.equal(missing.status, "refused");
  assert.equal(missing.code, "http");
  assert(log.some((entry) => entry.path === "/files/missing.dcm?_cb=1" && entry.status === 404), "the server answered the missing file 404");
  await settle(page);
  assert(samePixels(await shot(page, 1), ctShot), "AC11: view 1 changed after the refused load");
  console.log("AC11: refused, code http, the server answered 404, and view 1's screenshot is unchanged");

  // AC12.
  await page.evaluate(() => window.ocelliConsumer.setFile(1, "/files/slow.dcm?_cb=1"));
  const slowEntry = await slow.seen;
  await page.evaluate(() => window.ocelliConsumer.view(1).clear());
  slow.open();
  for (let turn = 0; turn < 100 && slowEntry.status === 0; turn += 1) await page.waitForTimeout(20);
  assert.equal(slowEntry.status, 200, "the slow file was answered");
  await page.waitForTimeout(500);
  await settle(page);
  const cleared = await shot(page, 1);
  for (let at = 0; at < cleared.rgba.length; at += 4) {
    assert.deepEqual([...cleared.rgba.subarray(at, at + 3)], BACKGROUND, "AC12: a pixel survived clear() or a late frame drew");
  }
  const widthProbe = await page.evaluate((selector) => {
    try {
      document.querySelector(selector).width = 0;
      return "no error";
    } catch (error) {
      return error.name;
    }
  }, `${PANE(1)} canvas`);
  assert.equal(widthProbe, "InvalidStateError", "AC12: setting width on the transferred canvas");
  console.log("AC12: clear() left the page background at every pixel, still so 500 ms after the slow answer");
  console.log("AC12: canvas.width = 0 on the view's transferred canvas throws InvalidStateError, so the target's blankCanvases width reset cannot be used");
  await page.evaluate(() => window.ocelliConsumer.setFile(1, "/files/ct.dcm?_cb=1"));
  const again = await waitCount(page, 1, 4);
  assert.equal(again.status, "shown");
  await settle(page);
  assert(samePixels(await shot(page, 1), ctShot), "view 1 redraws the CT after clear()");
  console.log("After clear(): the CT entry draws again, byte-identical to its first draw");

  // AC10, on a fresh page so the server log names this load alone.
  const before = log.length;
  const mfPage = await context.newPage();
  mfPage.on("pageerror", (error) => errors.push(error.message));
  // The context's init script records this page's violations too, and a
  // session of its own watches its Audits issues and its workers.
  await watchIssues(context, mfPage, observed);
  await mfPage.goto(`${base}/app/${query("/files/mf.dcm?_cb=1&frame=1", "/files/rgb.dcm?_cb=1")}`);
  const mf = await waitCount(mfPage, 1, 1);
  assert.equal(mf.status, "shown");
  await settle(mfPage);
  const mfShot = await shot(mfPage, 1);
  const mfRequests = log.slice(before).filter((entry) => entry.path.startsWith("/files/mf.dcm"));
  assert.deepEqual(mfRequests.map((entry) => entry.path), ["/files/mf.dcm?_cb=1"], "AC10: one request, without frame=");
  const frame1 = readFrame(dcmjs, files.mf, 1);
  const frame0 = readFrame(dcmjs, files.mf, 0);
  const asFrame1 = greyFailure(mfShot, frame1);
  const asFrame0 = greyFailure(mfShot, frame0);
  assert.equal(asFrame1, null, `AC10 frame 1: ${asFrame1}`);
  assert.notEqual(asFrame0, null, "AC10: the frame 0 rule must fail");
  const nativeMf = producerBytes(consumer, files.mf, 1);
  const mfDiff = byteDiff("multi-frame", mfShot, nativeMf);
  assert.equal(mfDiff, null, `AC9 multi-frame: ${mfDiff}`);
  console.log(
    `AC10: /files/mf.dcm?_cb=1&frame=1 fetched once as /files/mf.dcm?_cb=1 and drew frame 1, at most ${greyDistance(mfShot, frame1).toFixed(3)} from the real-valued y. The frame 0 rule fails at ${asFrame0}`,
  );
  const mfViolations = await mfPage.evaluate(() => window.__violations);
  assert.deepEqual(mfViolations, [], "AC5: securitypolicyviolation events on the AC10 page");
  await mfPage.close();

  // AC4 and AC5.
  const answered = (pattern) => log.filter((entry) => pattern.test(entry.path));
  for (const [name, pattern] of [
    ["the app", /^\/app\/\?/u],
    ["the render glue", /^\/vendor\/ocelli-wasm\/ocelli_wasm\.js$/u],
    ["the render module", /^\/vendor\/ocelli-wasm\/ocelli_wasm_bg\.wasm$/u],
    ["the decode glue", /^\/vendor\/ocelli-wasm\/decode\/ocelli_wasm\.js$/u],
    ["the decode module", /^\/vendor\/ocelli-wasm\/decode\/ocelli_wasm_bg\.wasm$/u],
    ["the decode worker", /^\/app\/assets\/stack-decode\.worker[^/]*\.js$/u],
    ["the render worker", /^\/app\/assets\/stack-render\.worker[^/]*\.js$/u],
  ]) {
    const hits = answered(pattern);
    assert(hits.length > 0 && hits.every((entry) => entry.status === 200), `AC4: ${name} was not answered 200`);
    console.log(`AC4: ${name} ${hits[0].path} 200`);
  }
  const violations = await page.evaluate(() => window.__violations);
  const foreign = requests.filter((url) => !url.startsWith(`${base}/`));
  const csp = observed.issues.filter((issue) => issue.includes("ContentSecurityPolicy"));
  assert.deepEqual(violations, [], "AC5: securitypolicyviolation events");
  assert.deepEqual(csp, [], "AC5: CDP Content Security Policy issues");
  assert.deepEqual(foreign, [], "AC5: requests that left the test origin");
  assert.deepEqual(headerless, [], "AC5: responses without the policy");
  assert.deepEqual(errors, [], "page errors");
  const unanswered = log.filter((entry) => entry.status !== 200 && entry.path !== "/files/missing.dcm?_cb=1");
  assert.deepEqual(unanswered, [], "AC4: every request but the deliberate 404 is answered 200");
  // The observers are live: a blob worker, which the policy refuses, is seen by both.
  await page.evaluate(() => {
    try {
      new Worker(URL.createObjectURL(new window.Blob([""], { type: "text/javascript" })));
    } catch {
      // A synchronous refusal still fires the event.
    }
  });
  for (let turn = 0; turn < 50 && !observed.issues.some((issue) => issue.includes("ContentSecurityPolicy")); turn += 1) {
    await page.waitForTimeout(20);
  }
  const control = await page.evaluate(() => window.__violations);
  assert(control.length > 0, "AC5 control: the blob worker raised no securitypolicyviolation event");
  assert(observed.issues.some((issue) => issue.includes("ContentSecurityPolicy")), "AC5 control: the blob worker raised no CDP issue");
  console.log(`AC5 control: a blob worker is refused and seen by both page observers (${control[0]}, ${observed.issues.at(-1)})`);
  // The worker observer is live: a same-origin worker whose eval the policy refuses.
  await page.evaluate(() => new Worker("/probe/eval-worker.js"));
  const workerIssue = (issue) => issue.startsWith("worker ") && issue.includes("ContentSecurityPolicy");
  for (let turn = 0; turn < 100 && !observed.issues.some(workerIssue); turn += 1) await page.waitForTimeout(20);
  assert(observed.issues.some(workerIssue), "AC5 control: the eval worker raised no worker-side CDP issue");
  console.log(`AC5 control: an eval inside a worker is refused and seen by the worker observer (${observed.issues.find(workerIssue)})`);
  assert(requests.some((url) => url.endsWith("/probe/eval-worker.js")), "AC5 control: the eval worker was never requested");
  assert.deepEqual(headerless, [], "AC5: responses without the policy, the eval worker's included");
  console.log(
    `AC5: all ${responses} responses carried the policy, worker scripts included, 0 securitypolicyviolation events, 0 CSP issues over the page and ${observed.targets.length} attached worker targets (${[...new Set(observed.targets)].join(", ")}), 0 requests off the origin among ${requests.length}`,
  );
  await context.close();
  return { ctShot, rgbShot };
}

async function devMode(browser, app, host, baseline) {
  const port = await freePort();
  // The in-process `vite build` set NODE_ENV to production. Inherited, it
  // would serve production React, where StrictMode never remounts, so dev
  // runs as `npm run dev` does, with NODE_ENV unset.
  const env = { ...process.env };
  delete env.NODE_ENV;
  const vite = spawn(join(app, "node_modules/.bin/vite"), ["--host", "127.0.0.1", "--port", String(port), "--strictPort"], {
    cwd: app,
    env: { ...env, OCELLI_CONSUMER_HOST: host },
    stdio: ["ignore", "pipe", "pipe"],
  });
  child = vite;
  const errors = [];
  let output = "";
  vite.stdout.on("data", (chunk) => (output += chunk));
  vite.stderr.on("data", (chunk) => (output += chunk));
  try {
    const base = `http://127.0.0.1:${port}`;
    for (let turn = 0; turn < 200; turn += 1) {
      if (/ready in/u.test(output)) break;
      await new Promise((done) => setTimeout(done, 100));
    }
    const context = await browser.newContext({ viewport: { width: 640, height: 400 }, deviceScaleFactor: DPR });
    const page = await context.newPage();
    page.on("pageerror", (error) => errors.push(error.message));
    await page.goto(`${base}/app/${query("/files/ct.dcm?_cb=1", "/files/rgb.dcm?_cb=1")}`);
    const one = await waitCount(page, 1, 1);
    const two = await waitCount(page, 2, 1);
    assert.equal(one.status, "shown", `vite dev view 1 resolved ${one.status} ${one.code}`);
    assert.equal(two.status, "shown", `vite dev view 2 resolved ${two.status} ${two.code}`);
    await settle(page);
    assert(samePixels(await shot(page, 1), baseline.ctShot), "AC6: vite dev's CT differs from the build's");
    assert(samePixels(await shot(page, 2), baseline.rgbShot), "AC6: vite dev's RGB differs from the build's");
    assert.deepEqual(errors, []);
    const config = readFileSync(join(app, "vite.config.mjs"), "utf8");
    console.log(
      `AC6: vite dev draws both views byte-identical to the build. optimizeDeps.exclude for @ocelli/core ${config.includes("optimizeDeps") ? "is carried by the template" : "was not needed"}. Dev mode is served by Vite without the strict policy, whose inline React refresh preamble it would refuse`,
    );
    await context.close();
  } catch (error) {
    console.error(output);
    if (errors.length > 0) console.error(`Vite dev page errors: ${errors.join("\n")}`);
    throw error;
  } finally {
    vite.kill("SIGTERM");
    child = null;
  }
}

async function run(consumer) {
  // The arithmetic the expectations rest on, pinned to HLD 18.3 and
  // pixel-pipeline.md before any of it is used.
  await selfTest();
  active = consumer;
  const head = git("rev-parse", "HEAD");
  const tree = git("write-tree");
  console.log(`F-304 ${VARIANT} variant. HEAD ${head}, staged tree ${tree}${MUTATE === null ? "" : `, mutation ${MUTATE}`}`);
  const files = fixtures(VARIANT, consumer);

  // The template, then the install.
  const app = join(consumer, "app");
  cpSync(TEMPLATE, app, { recursive: true, filter: (path) => !path.includes(`${sep}node_modules`) && !path.endsWith(`${sep}dist`) });
  if (MUTATE === "invert") mutateFile(join(app, "src/main.tsx"), "invert: false", "invert: true");
  if (MUTATE === "frame-zero") mutateFile(join(app, "src/main.tsx"), "frame: frame ? Number(frame[1]) : 0", "frame: 0");
  if (MUTATE === "alias") {
    // A one-line config edit that builds the workspace's own core.
    mutateFile(
      join(app, "vite.config.mjs"),
      "plugins: [react()],",
      `plugins: [react()],\n  resolve: { alias: { "@ocelli/core": ${JSON.stringify(join(root, "packages/core/dist/index.js"))} } },`,
    );
  }
  if (MUTATE === "paths") {
    // A tsconfig mapping that reads the workspace's declarations.
    mutateFile(
      join(app, "tsconfig.json"),
      '"noEmit": true',
      `"noEmit": true,\n    "paths": { "@ocelli/*": [${JSON.stringify(join(root, "packages/*/dist"))}] }`,
    );
  }
  const manifest = JSON.parse(readFileSync(join(TEMPLATE, "package.json"), "utf8"));
  const tarballs = installPacks(app, manifest);
  if (MUTATE === "missing-destroy") {
    // A hook cleanup that no longer destroys its view. StrictMode's remount in
    // dev then finds the host still enabled.
    mutateFile(join(app, "node_modules/@ocelli/react/dist/useStackView.js"), "created.destroy();", "");
  }
  if (MUTATE === "symlink-alias") {
    // An alias that is lexically inside the consumer but reaches a core
    // outside both the consumer and this repository through a link, the way
    // every worktree's node_modules reaches another checkout. The other
    // checkout is a copy of the core just built, so the build succeeds and
    // only the recorder can refuse it.
    const other = mkdtempSync(join(tmpdir(), "ocelli-other-checkout-"));
    process.on("exit", () => rmSync(other, { recursive: true, force: true }));
    cpSync(join(root, "packages/core/dist"), join(other, "dist"), { recursive: true });
    cpSync(join(root, "packages/core/package.json"), join(other, "package.json"));
    symlinkSync(join(app, "node_modules"), join(other, "node_modules"));
    symlinkSync(other, join(app, "linked-core"));
    mutateFile(
      join(app, "vite.config.mjs"),
      "plugins: [react()],",
      `plugins: [react()],\n  resolve: { alias: { "@ocelli/core": ${JSON.stringify(join(app, "linked-core/dist/index.js"))} } },`,
    );
  }

  // AC1.
  const wasmTarball = tarballs.find(({ name }) => name === "wasm").file;
  const version = JSON.parse(readFileSync(join(root, "packages/wasm/package.json"), "utf8")).version;
  const problems = identityProblems(wasmTarball, version);
  assert.deepEqual(problems, [], `AC1: the packed module is not this tree's:\n${problems.join("\n")}`);
  console.log(`AC1: the installed build id names HEAD ${head}, tree ${tree} and a clean tracked tree`);

  // AC2, the install.
  for (const name of ["core", "react", "wasm"]) {
    const real = realpathSync(join(app, "node_modules/@ocelli", name));
    assert(real.startsWith(consumer + sep), `AC2: @ocelli/${name} resolves to ${real}`);
  }

  // AC5. The packed Core carries no runtime dcmjs or adm-zip, so a clean
  // consumer installs neither. The oracle above is this repository's
  // development dependency and is resolved outside the app.
  const packedCore = JSON.parse(readFileSync(join(app, "node_modules/@ocelli/core/package.json"), "utf8"));
  assert.deepEqual(packedCore.dependencies ?? {}, {}, "AC5: the packed Core declares a runtime dependency");
  const consumerLock = JSON.parse(readFileSync(join(app, "package-lock.json"), "utf8"));
  for (const name of ["dcmjs", "adm-zip"]) {
    assert(!existsSync(join(app, "node_modules", name)), `AC5: the consumer installed ${name}`);
    const resolved = Object.keys(consumerLock.packages ?? {}).filter((path) => path === `node_modules/${name}` || path.endsWith(`/node_modules/${name}`));
    assert.deepEqual(resolved, [], `AC5: the consumer lock resolves ${name}`);
  }

  // AC3.
  const pins = { ...manifest.dependencies, ...manifest.devDependencies };
  for (const [name, wanted] of Object.entries(pins)) {
    if (name.startsWith("@ocelli/")) continue;
    const installed = JSON.parse(readFileSync(join(app, "node_modules", name, "package.json"), "utf8")).version;
    assert.equal(installed, wanted, `AC3: ${name} installed ${installed}`);
    console.log(`AC3: ${name} ${installed}`);
  }
  if (MUTATE === "workspace-type") {
    // An installed declaration that names a type only the workspace holds.
    const declaration = join(app, "node_modules/@ocelli/core/dist/stack-view.d.ts");
    mutateFile(declaration, "readonly invert: boolean;", "readonly invert: WorkspaceOnly;");
    mutateFile(declaration, "/**", 'import type { WorkspaceOnly } from "../../../../packages/core/src/workspace-only";\n/**');
  }
  execFileSync(join(app, "node_modules/.bin/tsc"), ["--noEmit", "-p", "."], { cwd: app, stdio: "inherit" });
  // The template keeps the target's skipLibCheck. The second run checks the
  // installed declarations themselves, so one that names a workspace-only
  // type fails here instead of reading as `any`.
  // It also lists every file it read, and refuses one whose real path is
  // outside the consumer, so a `paths` mapping to the workspace fails.
  let listed;
  try {
    listed = execFileSync(join(app, "node_modules/.bin/tsc"), ["--noEmit", "-p", ".", "--skipLibCheck", "false", "--listFiles"], {
      cwd: app,
      encoding: "utf8",
    });
  } catch (error) {
    process.stdout.write(error.stdout ?? "");
    throw error;
  }
  const read = listed.split("\n").map((line) => line.trim()).filter((line) => line !== "");
  const home = realpathSync(consumer) + sep;
  const libs = realpathSync(join(app, "node_modules/typescript")) + sep;
  const strays = read.filter((file) => {
    if (!isAbsolute(file) || !existsSync(file)) return true;
    const real = realpathSync(file);
    return !real.startsWith(home) && !real.startsWith(libs);
  });
  assert.deepEqual(strays, [], "AC3: tsc read files from outside the consumer");
  const own = read.filter((file) => realpathSync(file).startsWith(realpathSync(join(app, "node_modules/@ocelli/core")) + sep));
  assert(own.length > 0, "AC3: tsc read no declaration from the installed @ocelli/core");
  console.log(
    `AC3: tsc --noEmit with TypeScript 7.0.2 passes over the template, and again with --skipLibCheck false, reading ${read.length} files, all inside the consumer, ${own.length} of them from the installed @ocelli/core`,
  );

  // The build, recording every module the main and worker bundles resolve.
  const ids = await viteBuild(app);
  const outside = outsideConsumer(ids, consumer);
  assert.deepEqual(outside, [], "AC2: the build resolved modules from outside the consumer");
  const retired = [...ids].filter((id) => /\/(?:dcmjs|adm-zip)\//u.test(id));
  assert.deepEqual(retired, [], "AC5: the consumer build resolved dcmjs or adm-zip");
  assert([...ids].some((id) => id.endsWith("stack-decode.worker.js")), "AC2: the recorder saw no worker module");
  console.log(
    `AC2: all ${ids.size} module ids the build resolved, worker bundles included, are files whose real path is inside the consumer, or one of ${VIRTUAL_IDS.length} named Vite virtual ids`,
  );
  const dist = join(app, "dist");
  const vendor = join(consumer, "vendor/ocelli-wasm");
  mkdirSync(join(consumer, "vendor"));
  cpSync(join(app, "node_modules/@ocelli/wasm/dist"), vendor, { recursive: true });
  const built = readdirSync(dist, { recursive: true }).filter((path) => statSync(join(dist, path)).isFile());
  for (const path of built) {
    const text = readFileSync(join(dist, path), "latin1");
    assert(!text.includes(root.replace(/\/$/u, "")), `AC2: dist/${path} names the repository path`);
  }
  console.log(`AC2: every @ocelli package resolves inside ${consumer}, and none of the ${built.length} built files names the repository`);

  const log = [];
  const slow = slowGate();
  const policy = readPolicy();
  const host = await listen(hostHandler({ dist, vendor, files, log, slow }), { "Content-Security-Policy": policy });
  const require = createRequire(join(root, "tools/bench/package.json"));
  const { chromium } = require("playwright");
  // The independent oracle is the repository's own development dependency,
  // resolved outside the packed consumer. Requiring it from the app would
  // make the proof depend on the dependency the packed Core retired.
  const dcmjs = createRequire(join(root, "packages/core/package.json"))("dcmjs");
  dcmjs.log?.setLevel?.("error");
  const browser = await chromium.launch({ args: ["--force-color-profile=srgb"] });
  try {
    console.log(`Chromium ${browser.version()}, policy ${policy}`);
    const baseline = await drive(browser, host.origin, files, dcmjs, consumer, log, slow, policy);
    await devMode(browser, app, host.origin, baseline);
  } finally {
    await browser.close();
    await host.close();
  }
}

async function selfTest() {
  // HLD 18.3's LINEAR rows, centre 40, width 400.
  for (const [x, y] of [[-160, 0], [40, 127.819], [240, 255], [-60, 63.91]]) {
    assert(Math.abs(linear(x, 40, 400) - y) < 0.001, `LINEAR(${x}) is ${linear(x, 40, 400)}, HLD 18.3 says ${y}`);
  }
  // The ramp against docs/lld/pixel-pipeline.md's LINEAR_EXACT row, centre
  // 3.25 and width 6.5: modality 0, 0.5, 1, 3, 3.25, 6, 6.5 and 7 draw 0, 19,
  // 39, 118, 128, 236, 255 and 255, where the nearest byte gives 20 and 235.
  const exact = (x) => ((x - 3.25) / 6.5 + 0.5) * 255;
  assert.deepEqual([0, 0.5, 1, 3, 3.25, 6, 6.5, 7].map((x) => rampByte(exact(x))), [0, 19, 39, 118, 128, 236, 255, 255]);
  assert.deepEqual([0.5, 6].map((x) => Math.round(exact(x))), [20, 235]);
  // AC8's hand values against the rgb_ramp definition.
  for (const [[i, j], value] of RGB_HAND) assert.deepEqual(rgbRamp(i, j), value);
  // The mapping: the RGB frame's texel (i, j) at canvas (10 j + 5, 20 i + 10).
  const rgb = { rows: 12, columns: 20, rowMm: 0.5, columnMm: 0.25 };
  for (const [[i, j]] of RGB_HAND) {
    const point = canvasToImage(10 * j + 5, 20 * i + 10, rgb);
    assert.deepEqual([Math.floor(point.y), Math.floor(point.x)], [i, j]);
  }
  // The LINEAR mutation the plan names: a colour byte windowed at 127.5 and 255 moves.
  assert.equal(Math.round(linear(134, 127.5, 255)), 135);
  // AC1's rule, through package_check.py: a build id for this HEAD and index passes, an edited one fails.
  const modules = { "dist/ocelli_wasm_bg.wasm": "00", "dist/decode/ocelli_wasm_bg.wasm": "01" };
  const digests = Object.fromEntries(Object.entries(modules).map(([name, hex]) => [name, sha256(Buffer.from(hex, "hex"))]));
  const good = { version: "0.1.0", git_sha: git("rev-parse", "HEAD"), tree: git("write-tree"), dirty: false, modules: digests };
  assert.deepEqual(identityRuleProblems(good, modules), []);
  assert.equal(identityRuleProblems({ ...good, git_sha: "0".repeat(40) }, modules).length, 1, "an edited build id must be refused");
  assert.equal(identityRuleProblems({ ...good, dirty: true }, modules).length, 1, "a dirty build id must be refused");
  // AC14: a failure and an interrupt leave nothing behind.
  let made = null;
  await assert.rejects(
    withConsumerDir("ocelli-stack-consumer-", async (consumer) => {
      made = consumer;
      throw new Error("forced");
    }),
    /forced/u,
  );
  assert(made !== null && !existsSync(made), "a failed run left its temp directory");
  const probe = spawn(process.execPath, [fileURLToPath(import.meta.url), "--interrupt-probe"], { stdio: ["ignore", "pipe", "inherit"] });
  const path = await new Promise((done) => probe.stdout.once("data", (chunk) => done(chunk.toString().trim())));
  assert(existsSync(path), "the probe made its directory");
  probe.kill("SIGINT");
  const code = await new Promise((done) => probe.once("exit", done));
  assert.equal(code, 130);
  assert(!existsSync(path), "an interrupted run left its temp directory");
  // A mutation whose text is absent is refused, never a silent no-op.
  await withConsumerDir("ocelli-stack-consumer-", async (consumer) => {
    const target = join(consumer, "main.tsx");
    writeFileSync(target, "invert: false");
    assert.throws(() => mutateFile(target, "invert: nope", "x"), /would not apply/u);
  });
  console.log("OK: LINEAR against HLD 18.3, the ramp against pixel-pipeline.md, a mutation that does not apply, the RGB hand values, the mapping, the build-id rule, cleanup after a failure and an interrupt");
}

if (ARGS.includes("--interrupt-probe")) {
  await withConsumerDir("ocelli-stack-consumer-", async (consumer) => {
    active = consumer;
    console.log(consumer);
    // Held open until the parent's SIGINT, which the handler above answers.
    await new Promise(() => setInterval(() => undefined, 1000));
  });
} else if (ARGS.includes("--self-test")) {
  await selfTest();
} else {
  assert(VARIANT !== null, "pass --floor or --corpus");
  let made = null;
  try {
    await withConsumerDir("ocelli-stack-consumer-", async (consumer) => {
      made = consumer;
      await run(consumer);
    }, { keep: KEEP });
  } finally {
    // AC14.
    if (made !== null && !KEEP) assert(!existsSync(made), `the run left ${relative(root, made)}`);
    active = null;
  }
  if (MUTATE !== null) {
    console.error(`FAIL: F-304 ${VARIANT} variant passed under mutation ${MUTATE}, which must go red`);
    process.exit(1);
  }
  console.log(`OK: F-304 ${VARIANT} variant`);
}
