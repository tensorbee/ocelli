/* global PAGE_TOKEN, sourceMode */
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { identity } from "./video.mjs";
import { observeServedAssets } from "./workflow-case-receipts.mjs";

const invocation = "view-tools/default";
const script = "examples/folder-viewer/tests/browser/view-tools.mjs";
const prefix = "F262_MPEG2_SCRUBBER ";
const control = "#scrub";
const hash = value => createHash("sha256").update(value).digest("hex");
const digest = /^[0-9a-f]{64}$/u;
const nonce = /^[0-9a-f]{32}$/u;
const extent = [720, 576];
const approvedMode = "approved-corpus";
const portableMode = "portable-generated";
const generatedSources = [
  "scripts/mpeg2_scrubber_fixtures.py", "scripts/corpus_synth.py", "scripts/video_synth.py",
  "scripts/video_corpus_cases.json", "crates/ocelli-codec/tests/fixtures/video/identity/generate_identity.py",
].sort();
const mpeg2Routes = ["video-folder-page", "video-folder", "video-protocol"]
  .map(path => `/lib/ocelli-core/${path}.js`).sort((a, b) => a.localeCompare(b, "en"));
const inputs = {
  "folder-mpeg2-es-scrubber": ["video_mpeg2_es.dcm", "1.2.840.10008.1.2.4.100", "Mpeg2Es",
    "c90fae5da5435a6baca3e386b7699519eebe3f30be39545ce6c84504e1dc885d"],
  "folder-mpeg2-ts-scrubber": ["video_mpeg2_ts.dcm", "1.2.840.10008.1.2.4.100.1", "MpegTs",
    "ab68f027092fa4676e5abe679d3dc923a6fff886aded5cefef61a21ab672006e"],
};
export const mpeg2ScrubberCases = Object.freeze(Object.keys(inputs).map(name => Object.freeze({
  workflow: "folder-video-mpeg2", invocation, script, case: name, source: "local",
  control, providerScope: "folder-native-mpeg2",
})));

// scripts/corpus_synth.py new_dataset derives these IDs from the fixed synthetic label.
function syntheticUid(kind, fileName) {
  const packed = hash(`ocelli-f009-synthetic:${kind}:${fileName.slice(0, -4)}`).slice(0, 32);
  return `2.25.${BigInt(`0x${packed}`)}`;
}

const approvedCases = Object.fromEntries(Object.entries(inputs).map(([caseName, [name, syntax, , sha256]]) =>
  [caseName, Object.freeze({ name, syntax, sha256, relativePath: name })]));
const verifiedAuthorities = new WeakSet();

function verifyApprovedRows(manifest) {
  const rows = manifest.trimEnd().split(/\r?\n/u).map(line => line.split("\t"));
  for (const { name, syntax, sha256 } of Object.values(approvedCases)) {
    const exact = rows.filter(row => row[0] === `synthetic/${name}`);
    assert.equal(exact.length, 1, `expected one approved synthetic fixture row for ${name}`);
    const [, modality, transferSyntax, kind, provenance, license, , digest] = exact[0];
    assert.deepEqual([modality, transferSyntax, provenance, license, digest],
      ["XC", syntax, "Ocelli synthetic, scripts/corpus_synth.py", "MIT OR Apache-2.0", sha256]);
    assert.match(kind, /^synthetic, colour, video, mpeg2-(?:mpeg2video|mpegts)-8bit$/u);
  }
  return approvedCases;
}

function verifyGeneratedRows(manifest) {
  const { schemaVersion, authority, purpose, sourceFiles, tools, cases } = JSON.parse(manifest);
  assert.deepEqual([schemaVersion, authority, purpose], [1, portableMode, "folder-mpeg2-scrubber"]);
  assert.deepEqual(Object.keys(sourceFiles).sort(), generatedSources, "portable MPEG-2 fixture sources differ");
  assert(Object.values(sourceFiles).every(value => digest.test(value)));
  assert.deepEqual(Object.keys(tools).sort(), ["ffmpeg", "ffprobe"]);
  for (const [tool, version] of Object.entries(tools)) {
    assert(typeof version === "string" && version.length <= 512 && version.startsWith(`${tool} version `),
      "portable MPEG-2 tool version is absent");
  }
  const definitions = Object.entries(inputs);
  assert.equal(cases.length, definitions.length);
  const approved = [];
  for (const [index, [caseName, [name, syntax, container]]] of definitions.entries()) {
    const item = cases[index];
    const path = `synthetic/${name}`;
    assert.deepEqual([item.name, item.relativePath, item.transferSyntax, item.container], [name, path, syntax, container]);
    assert.deepEqual([item.width, item.height, item.frames, item.rate, item.gop, item.bitsStored, item.photometric, item.fragments],
      [720, 576, 60, 25, 12, 8, "YBR_PARTIAL_420", container === "Mpeg2Es" ? 1 : 3]);
    assert.deepEqual([item.seriesUid, item.sopInstanceUid], [syntheticUid("series", name), syntheticUid("sop", name)]);
    assert.deepEqual(item.keyOrdinals, [0, 12, 24, 36, 48], "portable MPEG-2 fixture has different GOP starts");
    assert.deepEqual(item.decodedOrdinals, Array.from({ length: 60 }, (_, ordinal) => ordinal),
      "portable MPEG-2 fixture did not prove all sixty source markers");
    for (const key of ["part10Sha256", "streamSha256", "goldSha256"]) assert.match(item[key], digest);
    approved.push([caseName, Object.freeze({ name, syntax, sha256: item.part10Sha256, relativePath: path })]);
  }
  return Object.fromEntries(approved);
}

export function verifyMpeg2FixtureAuthority({ mode, profile, manifestBytes, sha256 }) {
  assert(["portable", "equipped-native"].includes(profile), "unknown MPEG-2 fixture profile");
  assert([approvedMode, portableMode].includes(mode), "unrecognized MPEG-2 fixture authority");
  assert(mode !== portableMode || profile === "portable", "portable MPEG-2 fixtures cannot qualify the equipped profile");
  assert.match(sha256, digest);
  assert(manifestBytes instanceof Uint8Array, "MPEG-2 fixture authority must bind exact manifest bytes");
  assert.equal(hash(manifestBytes), sha256, "MPEG-2 fixture authority digest changed");
  const manifest = Buffer.from(manifestBytes).toString("utf8");
  const cases = mode === approvedMode ? verifyApprovedRows(manifest) : verifyGeneratedRows(manifest);
  const verified = Object.freeze({ mode, profile, sha256, cases: Object.freeze(cases) });
  verifiedAuthorities.add(verified);
  return verified;
}

function positive(value) { return Number.isSafeInteger(value) && value > 0; }

function verifyWant(observed, owner, sample) {
  assert.deepEqual([observed.path, observed.method, observed.status], ["/video-want", "POST", 200]);
  const { issue } = observed.request;
  assert(positive(issue), "native MPEG-2 wire issue must be a positive safe integer");
  assert.deepEqual(observed.request, { file: owner.file, page: owner.page, slot: 0, sample, issue, epoch: 1 });
  assert.deepEqual(observed.ack, { ...observed.request, hit: true }, "MPEG-2 acknowledgement has a different owner");
}

export function verifyMpeg2ScrubberWitness(witness, caseName, authority) {
  assert(Object.hasOwn(inputs, caseName), "unknown MPEG-2 Scrubber case");
  if (authority !== undefined) assert(verifiedAuthorities.has(authority), "unverified MPEG-2 fixture authority");
  const { name, syntax, sha256 } = (authority === undefined ? approvedCases : authority.cases)[caseName];
  const [, , container] = inputs[caseName];
  const { fixture, folder, before, selected, action, transport, boundary } = witness;
  assert(!Object.hasOwn(witness, "tier") && !Object.hasOwn(witness, "provider"));
  assert.deepEqual(fixture, { name, syntax, sha256 });
  assert.deepEqual(folder, { selector: "#source-folder", visible: true, enabled: true });
  assert.deepEqual(action, { key: "End", focused: true, min: "0", max: "59", before: "0", after: "59" });
  assert.match(before.file, /^(?:0|[1-9a-f][0-9a-f]{0,15})\.(?:0|[1-9a-f][0-9a-f]{0,15})$/u);
  assert.match(before.page, nonce);
  assert(positive(before.paint) && positive(selected.paint) && selected.paint > before.paint, "MPEG-2 Scrubber did not repaint");
  for (const [sample, frame] of [[0, before], [59, selected]]) {
    assert.deepEqual([frame.source, frame.slot, frame.fileName, frame.fileSha256, frame.series, frame.sop,
      frame.sample, frame.index, frame.counter, frame.file, frame.page, frame.visible],
    ["folder", 0, name, sha256, syntheticUid("series", name), syntheticUid("sop", name),
      sample, sample, `${sample + 1} / 60`, before.file, before.page, true]);
    assert.deepEqual(frame.native, { file: before.file, page: before.page, container, codec: null,
      producer: "native", samples: 60, declaredFrames: 60, bitsStored: 8, photometric: "YBR_PARTIAL_420",
      extent });
    assert.deepEqual(frame.raster.extent, extent);
    assert.match(frame.raster.rgbSha256, digest);
    assert.equal(identity(frame.raster), sample, "physical MPEG-2 canvas has the wrong selected picture");
  }
  assert.notEqual(before.raster.rgbSha256, selected.raster.rgbSha256);
  assert.deepEqual(transport.source, { path: "/video-source", method: "POST", status: 200,
    request: { file: before.file, page: before.page }, facts: before.native });
  verifyWant(transport.seed, before, 0);
  assert.equal(transport.selected.length, 2, "Scrubber must issue one want and one preview");
  const [want, preview] = transport.selected;
  verifyWant(want, before, 59);
  assert(want.request.issue > transport.seed.request.issue, "MPEG-2 Scrubber reused a prior issue");
  // This route sends no page header in an ordinary native video preview.
  // Page ownership is witnessed by the source and the matching /video-want.
  assert.deepEqual(preview, { path: "/preview", method: "POST", status: 200,
    request: { file: before.file, page: null, sample: 59 }, frame: 59, extent: [...extent, 3],
    bytes: 720 * 576 * 3, sha256: selected.raster.rgbSha256 });
  assert.deepEqual(boundary, { pageErrors: 0, pixelMessages: 0, videoWorkerCommands: [],
    portableRequests: [] }, "MPEG-2 Scrubber used a different producer or emitted a page error");
}

async function observeFrame(page, sample) {
  const settled = await page.waitForFunction(sample => {
    const vp = viewports[0];
    const image = currentImage(vp);
    return sourceMode === "folder" && vp === activeViewport() && image?.frame === sample &&
      vp.paintedImage === image && vp.paintedFile === image.file && vp.paintedRaster && vp.viewIndex === sample;
  }, sample, { timeout: 60_000 });
  await settled.dispose();
  return page.evaluate(async () => {
    const vp = viewports[0], image = currentImage(vp), canvas = vp.dom.canvas;
    const shown = canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true });
    const ctx = canvas.getContext("2d"), rect = canvas.getBoundingClientRect();
    if (canvas.width !== 720 || canvas.height !== 576 || !ctx) {
      throw new Error("MPEG-2 physical canvas has the wrong raster shape");
    }
    const bytes = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
    const mean = (x0, y0, x1, y1) => {
      let sum = 0;
      for (let y = y0; y < y1; y += 1) for (let x = x0; x < x1; x += 1) {
        const at = (y * canvas.width + x) * 4;
        sum += (bytes[at] + bytes[at + 1] + bytes[at + 2]) / 3;
      }
      return sum / ((x1 - x0) * (y1 - y0));
    };
    const blocks = [];
    for (let y = 0; y < 2; y += 1) for (let x = 0; x < 4; x += 1) {
      blocks.push(mean(x * 16 + 4, y * 16 + 4, x * 16 + 12, y * 16 + 12));
    }
    const rgb = new Uint8Array(canvas.width * canvas.height * 3);
    let opaque = true;
    for (let pos = 0, at = 0; pos < bytes.length; pos += 4, at += 3) {
      rgb[at] = bytes[pos]; rgb[at + 1] = bytes[pos + 1]; rgb[at + 2] = bytes[pos + 2];
      if (bytes[pos + 3] !== 255) opaque = false;
    }
    const sha = async data => Array.from(new Uint8Array(await window.crypto.subtle.digest("SHA-256", data)),
      byte => byte.toString(16).padStart(2, "0")).join("");
    const native = image.video.source;
    const { file, page, container, codec, producer, samples, bitsStored, photometric } = native;
    const frame = { source: sourceMode, slot: vp.cell, fileName: image.file.name, series: image.info.seriesUid,
      sop: image.info.sopInstanceUid, file: filePosts.get(image.file), page: PAGE_TOKEN, sample: image.frame,
      index: vp.viewIndex, paint: vp.paintedRevision, counter: document.getElementById("counter").textContent,
      visible: shown && rect.width > 0 && rect.height > 0 && !vp.dom.stage.hidden && !vp.dom.cell.hidden,
      native: { file, page, container, codec, producer, samples, bitsStored, photometric,
        declaredFrames: native.diagnostics.declaredFrames, extent: [native.visibleSize.width, native.visibleSize.height] },
    };
    const [fileSha256, rgbSha256] = await Promise.all([image.file.arrayBuffer().then(sha), sha(rgb)]);
    if (vp.paintedRevision !== frame.paint || currentImage(vp) !== image || PAGE_TOKEN !== frame.page ||
        vp.paintedImage !== image || vp.viewIndex !== frame.index || filePosts.get(image.file) !== frame.file ||
        vp !== activeViewport()) {
      throw new Error("MPEG-2 canvas owner changed while binding its physical evidence");
    }
    return { ...frame, fileSha256,
      raster: { blocks, neutral: mean(24, 48, 40, 56), opaque, rgbSha256, extent: [canvas.width, canvas.height] } };
  });
}

async function watchBoundary(page) {
  await page.addInitScript(() => {
    const result = window.__f262Mpeg2Boundary = { pixelMessages: 0, videoWorkerCommands: [] };
    const seenPixels = value => {
      if (!value || typeof value !== "object" || ArrayBuffer.isView(value) || value instanceof ArrayBuffer) return false;
      if ((window.VideoFrame && value instanceof window.VideoFrame) || value instanceof window.ImageBitmap) return true;
      return Object.values(value).some(seenPixels);
    };
    const NativeWorker = window.Worker;
    window.Worker = class extends NativeWorker {
      constructor(...args) {
        super(...args);
        this.addEventListener("message", event => { if (seenPixels(event.data)) result.pixelMessages += 1; });
        const nativePost = this.postMessage;
        this.postMessage = function(message, transfer) {
          if (seenPixels(message) || seenPixels(transfer)) result.pixelMessages += 1;
          if (["folderOpen", "folderRetarget", "folderShow"].includes(message?.type)) {
            result.videoWorkerCommands.push(message.type);
          }
          return Reflect.apply(nativePost, this, arguments);
        };
      }
    };
  });
}

function field(request, name) { return request.headers()[`x-ocelli-${name}`] ?? null; }
function readNumber(header) { return header !== null && /^(?:0|[1-9]\d*)$/u.test(header) ? Number(header) : null; }

async function observeNetwork({ request, path }) {
  const response = await request.response();
  assert(response, `MPEG-2 Scrubber request has no ${path} response`);
  const actual = { path, method: request.method(), status: response.status() };
  const file = field(request, "file"), page = field(request, "page"), sample = readNumber(field(request, "frame"));
  if (path === "/video-source") {
    const source = await response.json();
    const { file: sourceFile, page: sourcePage, container, codec, producer, samples, bitsStored, photometric } = source;
    return { ...actual, request: { file, page }, facts: { file: sourceFile, page: sourcePage, container, codec,
      producer, samples, bitsStored, photometric, declaredFrames: source.diagnostics.declaredFrames,
      extent: [source.visibleSize.width, source.visibleSize.height] } };
  }
  if (path === "/video-want") {
    const slot = readNumber(field(request, "video-slot")), issue = readNumber(field(request, "video-issue"));
    const epoch = readNumber(field(request, "video-epoch"));
    return { ...actual, request: { file, page, slot, sample, issue, epoch }, ack: await response.json() };
  }
  const bytes = await response.body();
  return { ...actual, request: { file, page, sample }, frame: readNumber(await response.headerValue("x-ocelli-frame")),
    extent: await Promise.all(["width", "height", "channels"].map(async label =>
      readNumber(await response.headerValue(`x-ocelli-${label}`)))), bytes: bytes.byteLength, sha256: hash(bytes) };
}

export function recordMpeg2Requests(page, origin) {
  const requests = [];
  page.on("request", request => {
    const address = new URL(request.url());
    if (address.origin !== origin) return;
    const entry = { request, path: address.pathname };
    requests.push(entry);
    if (["/video-source", "/video-want", "/preview"].includes(entry.path)) {
      // Read the actual browser response while its body is still available.
      // Later selection awaits the same promise and propagates its failure.
      entry.observation = observeNetwork(entry);
      void entry.observation.catch(() => {});
    }
  });
  return requests;
}

async function acquireCase({ page, url, fixture, folderPath }) {
  const requests = recordMpeg2Requests(page, new URL(url).origin);
  let pageErrors = 0;
  page.on("pageerror", () => { pageErrors += 1; });
  await watchBoundary(page);
  await page.goto(url);
  const folder = await observeImagesControl(page, url, page, "#source-folder");
  const [chooser] = await Promise.all([page.waitForEvent("filechooser"), page.locator("#source-folder").click()]);
  await chooser.setFiles(folderPath);
  const before = await observeFrame(page, 0);
  const visibleControl = await observeImagesControl(page, url, page, control);
  const scrub = page.locator(control);
  const [min, max, oldValue] = await Promise.all([scrub.getAttribute("min"), scrub.getAttribute("max"), scrub.inputValue()]);
  await scrub.focus();
  const focused = await scrub.evaluate(node => document.activeElement === node);
  const seed = requests.findLast(({ path, request }) => path === "/video-want" &&
    field(request, "file") === before.file && field(request, "frame") === "0");
  const source = requests.findLast(({ path, request }) =>
    path === "/video-source" && field(request, "file") === before.file);
  assert(source && seed, "missing native MPEG-2 source or seed");
  const floor = requests.length;
  const key = "End";
  await scrub.press(key);
  const selected = await observeFrame(page, 59);
  const selectedRequests = () => requests.slice(floor).filter(({ path }) => ["/video-want", "/preview"].includes(path));
  const settled = selectedRequests();
  const action = { key, focused, min, max, before: oldValue, after: await scrub.inputValue() };
  const transport = { source: await source.observation, seed: await seed.observation,
    selected: await Promise.all(settled.map(entry => entry.observation)) };
  const boundary = { ...await page.evaluate(() => window.__f262Mpeg2Boundary), pageErrors,
    portableRequests: requests.map(row => row.path).filter(path => ["/video-stream", "/video-frame"].includes(path)) };
  assert.equal(selectedRequests().length, settled.length, "MPEG-2 native traffic changed during receipt collection");
  return { control: visibleControl, witness: { fixture, folder, before, selected, action, transport, boundary } };
}

export async function observeMpeg2ScrubberAssets(origin, assets, request = fetch) {
  const rows = Object.entries(assets).sort(([a], [b]) => a.localeCompare(b, "en"));
  assert.deepEqual(rows.map(([path]) => path), mpeg2Routes, "MPEG-2 Folder asset closure is incomplete or changed");
  for (const [path, expected] of rows) {
    assert.match(expected, digest);
    const address = new URL(path, origin).href;
    const response = await request(address);
    assert(response.ok && response.url === address, "MPEG-2 Folder dependency was not served");
    assert.equal(hash(Buffer.from(await response.arrayBuffer())), expected, "MPEG-2 Folder dependency differs from the manifest");
  }
  return hash(JSON.stringify(rows));
}

export async function observeMpeg2Scrubbers({ runId, binary, url, assets, mpeg2Assets, fixtureRoot, fixtureAuthority, run },
  print = console.log) {
  assert.match(runId, nonce);
  assert(fixtureRoot && fixtureAuthority.manifestPath, "MPEG-2 Scrubber requires bound fixture and manifest paths");
  const verifyAuthority = async () => verifyMpeg2FixtureAuthority({ ...fixtureAuthority,
    manifestBytes: await readFile(fixtureAuthority.manifestPath) });
  const authority = await verifyAuthority();
  const { mode: mpeg2FixtureAuthority, sha256: mpeg2FixtureAuthoritySha256 } = authority;
  const servedAssetsSha256 = await observeServedAssets(url, assets);
  const mpeg2AssetsSha256 = await observeMpeg2ScrubberAssets(url, mpeg2Assets);
  const binarySha256 = hash(await readFile(binary));
  const packets = [];
  for (const definition of mpeg2ScrubberCases) {
    const { name, syntax, sha256, relativePath } = authority.cases[definition.case];
    const bytes = await readFile(join(fixtureRoot, relativePath));
    assert.equal(hash(bytes), sha256, `MPEG-2 Scrubber fixture digest changed for ${name}`);
    const folderPath = await mkdtemp(join(tmpdir(), "ocelli-f262-mpeg2-scrub-"));
    try {
      await writeFile(join(folderPath, name), bytes);
      const observed = await run(page => acquireCase({ page, url, fixture: { name, syntax, sha256 }, folderPath }));
      verifyMpeg2ScrubberWitness(observed.witness, definition.case, authority);
      packets.push({ invocation, name: definition.case, runId, binarySha256, servedAssetsSha256, mpeg2AssetsSha256,
      mpeg2FixtureAuthority, mpeg2FixtureAuthoritySha256, ...observed });
    } finally { await rm(folderPath, { recursive: true, force: true }); }
  }
  assert.equal(await observeServedAssets(url, assets), servedAssetsSha256);
  assert.equal(await observeMpeg2ScrubberAssets(url, mpeg2Assets), mpeg2AssetsSha256);
  assert.equal(hash(await readFile(binary)), binarySha256);
  assert.deepEqual(await verifyAuthority(), authority);
  for (const packet of packets) print(prefix + JSON.stringify(packet));
}

export function normalizeMpeg2Scrubber(stdout, { before, after, status, signal, mpeg2FixtureProfile, mpeg2FixtureManifestBytes }) {
  assert.equal(status, 0);
  assert.equal(signal, null);
  assert.deepEqual(before, after);
  assert.deepEqual([before.invocation, before.script], [invocation, script]);
  assert(!Object.hasOwn(before, "tier") && !Object.hasOwn(before, "provider"));
  assert.match(before.runId, nonce);
  assert.match(before.tree, /^[0-9a-f]{40}$/u);
  for (const key of ["artifactDigest", "acquisitionDigest", "binarySha256", "servedAssetsSha256", "scriptSha256", "mpeg2AssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const authority = verifyMpeg2FixtureAuthority({ mode: before.mpeg2FixtureAuthority, profile: mpeg2FixtureProfile,
    manifestBytes: mpeg2FixtureManifestBytes, sha256: before.mpeg2FixtureAuthoritySha256 });
  const rows = stdout.split(/\r?\n/u).filter(line => line.startsWith(prefix)).map(line => JSON.parse(line.slice(prefix.length)));
  assert.deepEqual(rows.map(row => row.name), mpeg2ScrubberCases.map(definition => definition.case));
  assert.equal(new Set(rows.map(row => row.witness?.before?.page)).size, rows.length,
    "MPEG-2 ES and TS must come from independent Folder pages");
  return { binding: before, viewerEvidence: rows.map((row, index) => {
    for (const key of ["invocation", "runId", "binarySha256", "servedAssetsSha256", "mpeg2AssetsSha256",
      "mpeg2FixtureAuthority", "mpeg2FixtureAuthoritySha256"]) assert.equal(row[key], before[key]);
    assert(!Object.hasOwn(row, "tier") && !Object.hasOwn(row, "provider"));
    assert.deepEqual(row.control, { selector: control, visible: true, enabled: true });
    verifyMpeg2ScrubberWitness(row.witness, row.name, authority);
    return { ...mpeg2ScrubberCases[index], tree: before.tree, artifactDigest: before.artifactDigest, runId: row.runId,
      mpeg2FixtureAuthority: authority.mode, mpeg2FixtureAuthoritySha256: authority.sha256,
      routeWitness: row.witness, settled: true, visible: true, enabled: true, forced: false, outcome: "observed", exit: status };
  }) };
}
