import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash } from "node:crypto";
import { EventEmitter } from "node:events";
import test from "node:test";

import { mpeg2ScrubberCases, normalizeMpeg2Scrubber, observeMpeg2ScrubberAssets,
  recordMpeg2Requests, verifyMpeg2FixtureAuthority, verifyMpeg2ScrubberWitness } from "./mpeg2-scrubber-case-receipts.mjs";

const digest = number => String(number).repeat(64);
const [es, ts] = mpeg2ScrubberCases.map(definition => definition.case);
const fixtures = [
  { name: "video_mpeg2_es.dcm", syntax: "1.2.840.10008.1.2.4.100", container: "Mpeg2Es",
    sha256: "c90fae5da5435a6baca3e386b7699519eebe3f30be39545ce6c84504e1dc885d",
    series: "2.25.287753595020515729809394625542645831398", sop: "2.25.78046797072993111702737266846911496469" },
  { name: "video_mpeg2_ts.dcm", syntax: "1.2.840.10008.1.2.4.100.1", container: "MpegTs",
    sha256: "ab68f027092fa4676e5abe679d3dc923a6fff886aded5cefef61a21ab672006e",
    series: "2.25.253188788939774381035465848869109278092", sop: "2.25.163873309644393285951043465865510017905" },
];

function makeWitness(index) {
  const { name, syntax, container, sha256, series, sop } = fixtures[index];
  const file = "2.a", page = String(index).repeat(32);
  const native = { file, page, container, producer: "native", codec: null, samples: 60, declaredFrames: 60,
    bitsStored: 8, photometric: "YBR_PARTIAL_420", extent: [720, 576] };
  const raster = (blocks, rgbSha256) => ({ blocks, rgbSha256, neutral: 128, opaque: true, extent: [720, 576] });
  const phase = (sample, paint, bitmap) => ({ source: "folder", slot: 0, file, page, native: globalThis.structuredClone(native),
    series, sop, fileName: name, fileSha256: sha256, sample, index: sample, paint, visible: true,
    counter: `${sample + 1} / 60`, raster: bitmap });
  const want = (sample, issue) => {
    const request = { file, page, slot: 0, sample, issue, epoch: 1 };
    return { path: "/video-want", method: "POST", status: 200, request, ack: { ...request, hit: true } };
  };
  return { fixture: { name, syntax, sha256 }, folder: { selector: "#source-folder", visible: true, enabled: true },
    before: phase(0, 3, raster(Array(8).fill(0), digest(2))),
    selected: phase(59, 4, raster([0, 0, 0, 0, 0, 255, 170, 255], digest(3))),
    action: { key: "End", focused: true, min: "0", max: "59", before: "0", after: "59" },
    transport: {
      source: { path: "/video-source", method: "POST", status: 200, request: { file, page }, facts: globalThis.structuredClone(native) },
      seed: want(0, 8),
      selected: [want(59, 9), { path: "/preview", method: "POST", status: 200, request: { file, page: null, sample: 59 },
        frame: 59, extent: [720, 576, 3], bytes: 1244160, sha256: digest(3) }],
      superseded: [],
    },
    boundary: { pageErrors: 0, pixelMessages: 0, videoWorkerCommands: [], portableRequests: [] } };
}

test("observed synthetic TS and ES each bind their own Scrubber source, pixels and native transport", () => {
  verifyMpeg2ScrubberWitness(makeWitness(0), es);
  verifyMpeg2ScrubberWitness(makeWitness(1), ts);
});

for (const [description, edit] of [
  ["fixture digest", row => { row.fixture.sha256 = digest(1); }],
  ["fixture syntax", row => { row.fixture.syntax = fixtures[1].syntax; }],
  ["selected File bytes", row => { row.selected.fileSha256 = digest(1); }],
  ["selected SOP", row => { row.selected.sop = fixtures[1].sop; }],
  ["selected series", row => { row.selected.series = fixtures[1].series; }],
  ["container", row => { row.selected.native.container = "ProgramStream"; }],
  ["provider", row => { row.selected.native.producer = "webcodecs"; }],
  ["codec string", row => { row.selected.native.codec = "mpeg2"; }],
  ["source route ownership", row => { row.transport.source.request.page = "a".repeat(32); }],
  ["selected File handle", row => { row.selected.file = "2.b"; }],
  ["physical frame index", row => { row.selected.sample = 58; }],
  ["paint marker", row => { row.selected.raster.blocks[7] = 0; }],
  ["transparent seed", row => { row.before.raster.opaque = false; }],
  ["neutral patch", row => { row.selected.raster.neutral = 0; }],
  ["visible canvas", row => { row.selected.visible = false; }],
  ["paint revision", row => { row.selected.paint = row.before.paint; }],
  ["preview bytes", row => { row.transport.selected[1].sha256 = digest(2); }],
  ["preview size", row => { row.transport.selected[1].extent[0] = 719; }],
  ["preview length", row => { row.transport.selected[1].bytes -= 1; }],
  ["preview sample", row => { row.transport.selected[1].frame = 58; }],
  ["extra preview", row => { row.transport.selected.push(row.transport.selected[1]); }],
  ["superseded list absent", row => { delete row.transport.superseded; }],
  ["superseded want never answered", row => { row.transport.superseded.push(stale(null)); }],
  ["superseded 200 that claims a skipped body", row => { row.transport.superseded.push({ ...stale(200), body: "skipped" }); }],
  ["superseded 409 that claims a retired body", row => { row.transport.superseded.push({ ...stale(409), body: "retired" }); }],
  ["superseded want answered 302", row => { row.transport.superseded.push(stale(302)); }],
  ["superseded want with a body", row => { row.transport.superseded.push({ ...stale(409), bytes: 3 }); }],
  ["superseded want to another route", row => { row.transport.superseded.push({ ...stale(409), path: "/video-frame" }); }],
  // Review pass 2, S1. A product refusal mid-scrub is not a supersede.
  ["superseded want answered 500", row => { row.transport.superseded.push({ ...stale(500), error: null }); }],
  ["superseded want refused video-payload", row => { row.transport.superseded.push({ ...stale(409), error: "video-payload" }); }],
  ["superseded preview answered 500", row => { row.transport.superseded.push(routeRow("/preview", 500, null)); }],
  ["superseded source refused video-demux", row => { row.transport.superseded.push(routeRow("/video-source", 422, "video-demux")); }],
  ["superseded preview refused video-stale", row => { row.transport.superseded.push(routeRow("/preview", 409, "video-stale")); }],
  ["superseded want after the selected one", row => { row.transport.superseded.push(stale(409, 10)); }],
  ["superseded want as late as the selected one", row => { row.transport.superseded.push(stale(409, 9)); }],
  ["superseded want with no issue", row => { row.transport.superseded.push(stale(409, null)); }],
  ["superseded preview with an issue", row => { row.transport.superseded.push({ ...routeRow("/preview", 409, "video-frame-required"), issue: 3 }); }],
  ["superseded 200 with a refusal code", row => { row.transport.superseded.push({ ...stale(200), error: "video-stale" }); }],
  ["preview before want", row => { row.transport.selected.reverse(); }],
  ["missing cache hit", row => { row.transport.selected[0].ack.hit = false; }],
  ["old issue", row => { row.transport.selected[0].request.issue = row.transport.selected[0].ack.issue = 8; }],
  ["unfocused control", row => { row.action.focused = false; }],
  ["different end value", row => { row.action.after = "58"; }],
  ["hidden Folder origin", row => { row.folder.visible = false; }],
  ["foreign render tier", row => { row.tier = "C"; }],
  ["portable worker command", row => { row.boundary.videoWorkerCommands.push("folderShow"); }],
  ["portable HTTP", row => { row.boundary.portableRequests.push("/video-stream"); }],
  ["portable upload", row => { row.boundary.portableRequests.push("/video-frame"); }],
  ["transferred pixels", row => { row.boundary.pixelMessages = 1; }],
  ["page error", row => { row.boundary.pageErrors = 1; }],
]) test(`rejects ${description}`, () => {
  const witness = makeWitness(0);
  edit(witness);
  assert.throws(() => verifyMpeg2ScrubberWitness(witness, es));
});

for (const [field, value] of [
  ["file", "2.b"], ["page", "1".repeat(32)], ["slot", 1], ["sample", 58], ["issue", 11], ["epoch", 2],
]) test(`requires exact request/acknowledgement ${field}`, () => {
  const witness = makeWitness(0);
  witness.transport.selected[0].ack[field] = value;
  assert.throws(() => verifyMpeg2ScrubberWitness(witness, es));
});

const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const approvedManifest = Buffer.from(fixtures.map(({ name, syntax, sha256 }, index) =>
  [`synthetic/${name}`, "XC", syntax, `synthetic, colour, video, mpeg2-${index ? "mpegts" : "mpeg2video"}-8bit`,
    "Ocelli synthetic, scripts/corpus_synth.py", "MIT OR Apache-2.0", "https://www.apache.org/licenses/LICENSE-2.0", sha256].join("\t")
).join("\n") + "\n");
const binding = { mpeg2FixtureAuthority: "approved-corpus", mpeg2FixtureAuthoritySha256: hash(approvedManifest),
  ...Object.fromEntries(["artifactDigest", "acquisitionDigest", "binarySha256", "servedAssetsSha256",
  "scriptSha256", "mpeg2AssetsSha256"].map((field, index) => [field, digest(index)])),
tree: "a".repeat(40), runId: "b".repeat(32), invocation: "view-tools/default",
script: "examples/folder-viewer/tests/browser/view-tools.mjs" };
const context = () => ({ before: globalThis.structuredClone(binding), after: globalThis.structuredClone(binding), status: 0,
  signal: null, mpeg2FixtureProfile: "portable", mpeg2FixtureManifestBytes: approvedManifest });
const named = () => mpeg2ScrubberCases.map((definition, index) => ({
  ...Object.fromEntries(["invocation", "runId", "binarySha256", "servedAssetsSha256", "mpeg2AssetsSha256",
    "mpeg2FixtureAuthority", "mpeg2FixtureAuthoritySha256"]
    .map(field => [field, binding[field]])),
  name: definition.case, control: { selector: "#scrub", visible: true, enabled: true }, witness: makeWitness(index),
}));
const stdout = rows => rows.map(row => "F262_MPEG2_SCRUBBER " + JSON.stringify(row)).join("\n");

test("the counted invocation yields both tierless native MPEG-2 packets", () => {
  const normalized = normalizeMpeg2Scrubber(stdout(named()), context());
  assert.deepEqual(normalized.binding, binding);
  assert.deepEqual(normalized.viewerEvidence.map(row => [row.case, row.providerScope, row.source, row.exit]),
    [[es, "folder-native-mpeg2", "local", 0], [ts, "folder-native-mpeg2", "local", 0]]);
  assert(normalized.viewerEvidence.every(row => !Object.hasOwn(row, "provider") && !Object.hasOwn(row, "tier")));
});

for (const [label, edit] of [
  ["a missing second container", rows => { rows.pop(); }],
  ["a duplicated container", rows => { rows[1] = rows[0]; }],
  ["an attribution to VideoToolbox", rows => { rows[0].provider = "VideoToolbox"; }],
  ["an attribution to a graphics tier", rows => { rows[0].tier = "A"; }],
  ["a mismatch in product closure", rows => { rows[0].mpeg2AssetsSha256 = digest(8); }],
  ["another run", rows => { rows[0].runId = "a".repeat(32); }],
  ["a disabled Scrubber", rows => { rows[0].control.enabled = false; }],
]) test(`normalizer refuses ${label}`, () => {
  const rows = named();
  edit(rows);
  assert.throws(() => normalizeMpeg2Scrubber(stdout(rows), context()));
});

test("normalizer refuses change across acquisition and nonzero direct status", () => {
  const env = context();
  env.after.mpeg2AssetsSha256 = digest(8);
  assert.throws(() => normalizeMpeg2Scrubber(stdout(named()), env));
  assert.throws(() => normalizeMpeg2Scrubber(stdout(named()), { ...context(), status: 1 }));
});

test("serving proof bounds exact Folder JS routes and checks bytes", async () => {
  const origin = "http://127.0.0.1:1234/";
  const assets = Object.fromEntries(["video-folder-page", "video-folder", "video-protocol"].map(name => {
    const route = `/lib/ocelli-core/${name}.js`;
    return [route, createHash("sha256").update(route).digest("hex")];
  }));
  const request = async url => ({ ok: true, url, arrayBuffer: async () => new globalThis.TextEncoder().encode(new URL(url).pathname) });
  assert.match(await observeMpeg2ScrubberAssets(origin, assets, request), /^[0-9a-f]{64}$/u);
  await assert.rejects(observeMpeg2ScrubberAssets(origin, { ...assets, "/other.js": digest(9) }, request));
  await assert.rejects(observeMpeg2ScrubberAssets(origin, { ...assets, "/lib/ocelli-core/video-protocol.js": digest(9) }, request));
});

function sampleGeneratedManifest() {
  return {
    schemaVersion: 1, authority: "portable-generated", purpose: "folder-mpeg2-scrubber",
    sourceFiles: Object.fromEntries(["scripts/mpeg2_scrubber_fixtures.py", "scripts/corpus_synth.py", "scripts/video_synth.py",
      "scripts/video_corpus_cases.json", "crates/ocelli-codec/tests/fixtures/video/identity/generate_identity.py"]
      .map(name => [name, digest(7)])),
    tools: { ffmpeg: "ffmpeg version 8.1.2", ffprobe: "ffprobe version 8.1.2" },
    cases: fixtures.map(({ name, syntax, container, series, sop }, index) => ({
      name, relativePath: `synthetic/${name}`, transferSyntax: syntax, container, seriesUid: series, sopInstanceUid: sop,
      part10Sha256: digest(8 + index), streamSha256: digest(6), goldSha256: digest(5), width: 720, height: 576,
      frames: 60, rate: 25, gop: 12, keyOrdinals: [0, 12, 24, 36, 48], bitsStored: 8, photometric: "YBR_PARTIAL_420",
      fragments: index === 0 ? 1 : 3, decodedOrdinals: Array.from({ length: 60 }, (_, ordinal) => ordinal),
    })),
  };
}

function authorityArgs(rows = sampleGeneratedManifest(), profile = "portable") {
  const manifestBytes = Buffer.from(JSON.stringify(rows));
  return { mode: "portable-generated", profile, manifestBytes, sha256: hash(manifestBytes) };
}

function generatedPackets(authority) {
  return named().map((packet, index) => {
    const sha256 = authority.cases[mpeg2ScrubberCases[index].case].sha256;
    packet.witness.fixture.sha256 = sha256;
    packet.witness.before.fileSha256 = sha256;
    packet.witness.selected.fileSha256 = sha256;
    return { ...packet, mpeg2FixtureAuthority: authority.mode, mpeg2FixtureAuthoritySha256: authority.sha256 };
  });
}

function generatedContext(args) {
  const next = context();
  for (const marker of [next.before, next.after]) {
    marker.mpeg2FixtureAuthority = args.mode;
    marker.mpeg2FixtureAuthoritySha256 = args.sha256;
  }
  return { ...next, mpeg2FixtureProfile: args.profile, mpeg2FixtureManifestBytes: args.manifestBytes };
}

test("portable-generated digests qualify only on explicitly bound validated portable authority", () => {
  const args = authorityArgs();
  const authority = verifyMpeg2FixtureAuthority(args);
  const packets = generatedPackets(authority);
  const normalized = normalizeMpeg2Scrubber(stdout(packets), generatedContext(args));
  assert.deepEqual(normalized.viewerEvidence.map(row => [row.mpeg2FixtureAuthority, row.mpeg2FixtureAuthoritySha256]),
    [["portable-generated", authority.sha256], ["portable-generated", authority.sha256]]);
  assert.throws(() => verifyMpeg2ScrubberWitness(packets[0].witness, es), /Expected values/u);
  assert.throws(() => verifyMpeg2ScrubberWitness(packets[0].witness, es, { ...authority }), /unverified/u);
  assert.throws(() => normalizeMpeg2Scrubber(stdout(packets), { ...generatedContext(args), mpeg2FixtureProfile: "equipped-native" }),
    /cannot qualify/u);
  assert.throws(() => normalizeMpeg2Scrubber(stdout(packets), context()));
});

test("approved corpus pins remain usable on both profiles and a rewritten pin is refused", () => {
  for (const profile of ["portable", "equipped-native"]) {
    const trusted = verifyMpeg2FixtureAuthority({
      mode: "approved-corpus", profile, manifestBytes: approvedManifest, sha256: hash(approvedManifest),
    });
    verifyMpeg2ScrubberWitness(makeWitness(0), es, trusted);
  }
  const drift = Buffer.from(approvedManifest.toString("utf8").replace(fixtures[0].sha256, digest(8)));
  assert.throws(() => verifyMpeg2FixtureAuthority({
    mode: "approved-corpus", profile: "portable", manifestBytes: drift, sha256: hash(drift),
  }));
});

for (const [label, edit] of [
  ["a fixture relabelled as approved corpus", manifest => { manifest.authority = "approved-corpus"; }],
  ["missing independent picture identity", manifest => { manifest.cases[0].decodedOrdinals[59] = 58; }],
  ["an omitted native GOP observation", manifest => { manifest.cases[0].keyOrdinals = [0, 12, 24, 36]; }],
  ["a changed native GOP size", manifest => { manifest.cases[0].gop = 15; }],
  ["the wrong wrapper UID", manifest => { manifest.cases[0].sopInstanceUid = fixtures[1].sop; }],
  ["a missing writer signature", manifest => { delete manifest.sourceFiles["scripts/corpus_synth.py"]; }],
  ["an escaped fixture path", manifest => { manifest.cases[0].relativePath = "outside/video_mpeg2_es.dcm"; }],
  ["a changed fragment count", manifest => { manifest.cases[1].fragments = 1; }],
  ["an invented rate", manifest => { manifest.cases[0].rate = 30; }],
  ["a missing FFprobe observation", manifest => { delete manifest.tools.ffprobe; }],
  ["the same container twice", manifest => { manifest.cases[1] = manifest.cases[0]; }],
]) test(`portable manifest refuses ${label}`, () => {
  const rows = sampleGeneratedManifest();
  edit(rows);
  assert.throws(() => verifyMpeg2FixtureAuthority(authorityArgs(rows)));
});

test("exact portable sidecar hash and normalized fixture hash are mandatory", () => {
  const args = authorityArgs();
  assert.throws(() => verifyMpeg2FixtureAuthority({ ...args, sha256: digest(1) }), /authority digest changed/u);
  const packets = generatedPackets(verifyMpeg2FixtureAuthority(args));
  packets[0].mpeg2FixtureAuthoritySha256 = digest(1);
  assert.throws(() => normalizeMpeg2Scrubber(stdout(packets), generatedContext(args)));
  const both = generatedPackets(verifyMpeg2FixtureAuthority(args));
  both[0].witness.fixture.sha256 = fixtures[0].sha256;
  assert.throws(() => normalizeMpeg2Scrubber(stdout(both), generatedContext(args)));
});

test("capture reads the actual preview body before the browser can retire it", async () => {
  const page = new EventEmitter(), origin = "http://127.0.0.1:1234";
  const requests = recordMpeg2Requests(page, origin);
  const bytes = Buffer.from([11, 22, 33]);
  let retained = true;
  const request = {
    url: () => origin + "/preview",
    method: () => "POST",
    headers: () => ({ "x-ocelli-file": "2.a", "x-ocelli-frame": "59" }),
    response: async () => ({
      status: () => 200,
      body: async () => {
        assert(retained, "the browser retired these response bytes");
        return bytes;
      },
      headerValue: async name => ({ "x-ocelli-frame": "59", "x-ocelli-width": "720",
        "x-ocelli-height": "576", "x-ocelli-channels": "3" })[name],
    }),
  };
  page.emit("request", request);
  await Promise.resolve();
  retained = false;
  assert.deepEqual(await requests[0].observation, { path: "/preview", method: "POST", status: 200,
    request: { file: "2.a", page: null, sample: 59 }, frame: 59, extent: [720, 576, 3],
    bytes: bytes.length, sha256: hash(bytes) });
});

test("eager bodies preserve the exact failure for the observed request and ignore other origins", async () => {
  const page = new EventEmitter(), origin = "http://127.0.0.1:1234";
  const requests = recordMpeg2Requests(page, origin);
  const failure = new Error("preview body was unavailable");
  const response = async () => ({ status: () => 200, headers: () => ({}), body: async () => { throw failure; } });
  const request = { method: () => "POST", headers: () => ({}), response };
  page.emit("request", { ...request, url: () => "http://127.0.0.1:5678/preview" });
  page.emit("request", { ...request, url: () => origin + "/preview" });
  page.emit("request", { ...request, url: () => origin + "/preview" });
  assert.equal(requests.length, 2);
  // The first response is irrelevant to this selected frame. A failure in
  // the second is kept unchanged on its entry, so the receipt that needs it
  // raises it, and the observation records the retired body.
  assert.deepEqual(await requests[1].observation, { path: "/preview", method: "POST", url: origin + "/preview",
    status: 200, superseded: true, error: null, body: "retired", issue: null });
  assert.equal(requests[1].failure, failure);
});

function stale(status, issue = 5) {
  return { path: "/video-want", method: "POST", url: "http://127.0.0.1:1234/video-want", status,
    superseded: true, error: status === null || status === 200 ? null : "video-stale",
    body: status === 200 ? "retired" : "skipped", issue };
}

// A superseded row on another route, refused or answered as given.
function routeRow(path, status, error) {
  return { path, method: "POST", url: `http://127.0.0.1:1234${path}`, status, superseded: true, error,
    body: status === 200 ? "retired" : "skipped", issue: null };
}

// F-310 amendment, operator 2026-12-09. The Linux run's command 04 failed on
// a /video-want the page superseded: its 409 arrived and the browser retired
// the body before the eager read. The recorder takes the URL, status and
// refusal code from the headers and never asks for that body.
test("a superseded 409 want is recorded without its body and the receipt keeps it", async () => {
  const page = new EventEmitter(), origin = "http://127.0.0.1:1234";
  const requests = recordMpeg2Requests(page, origin);
  let asked = 0;
  const retired = async () => { asked += 1; throw new Error("No data found for resource with given identifier"); };
  page.emit("request", {
    url: () => origin + "/video-want",
    method: () => "POST",
    headers: () => ({ "x-ocelli-file": "2.a", "x-ocelli-frame": "41", "x-ocelli-video-slot": "0", "x-ocelli-video-issue": "5" }),
    response: async () => ({ status: () => 409, headers: () => ({ "x-ocelli-error": "video-stale" }),
      json: retired, body: retired }),
  });
  const observed = await requests[0].observation;
  assert.equal(asked, 0, "the superseded body was read");
  assert.deepEqual(observed, stale(409));
  const witness = makeWitness(0);
  witness.transport.superseded.push(observed);
  verifyMpeg2ScrubberWitness(witness, es);
});

test("an aborted want the server never answered refuses the receipt", async () => {
  const page = new EventEmitter(), origin = "http://127.0.0.1:1234";
  const requests = recordMpeg2Requests(page, origin);
  page.emit("request", { url: () => origin + "/video-want", method: () => "POST", headers: () => ({ "x-ocelli-video-issue": "5" }),
    response: async () => null });
  const observed = await requests[0].observation;
  assert.deepEqual(observed, stale(null));
  const witness = makeWitness(0);
  witness.transport.superseded.push(observed);
  assert.throws(() => verifyMpeg2ScrubberWitness(witness, es), /superseded and the server never answered it, so the receipt cannot prove every want was answered/u);
});

test("a superseded 200 want whose body the browser retired stays in the receipt as answered", async () => {
  const page = new EventEmitter(), origin = "http://127.0.0.1:1234";
  const requests = recordMpeg2Requests(page, origin);
  const failure = new Error("No data found for resource with given identifier");
  page.emit("request", { url: () => origin + "/video-want", method: () => "POST", headers: () => ({ "x-ocelli-video-issue": "5" }),
    response: async () => ({ status: () => 200, headers: () => ({}), json: async () => { throw failure; } }) });
  const observed = await requests[0].observation;
  assert.deepEqual(observed, stale(200));
  assert.equal(requests[0].failure, failure);
  const witness = makeWitness(0);
  witness.transport.superseded.push(observed);
  verifyMpeg2ScrubberWitness(witness, es);
});

test("a 200 want whose CDP body was lost is read from the page's tee'd copy by its header key", async () => {
  const page = new EventEmitter(), origin = "http://127.0.0.1:1234";
  const asked = [];
  const ack = { file: "1", page: "p", slot: 0, sample: 0, issue: 3, epoch: 1, hit: true };
  page.waitForFunction = async (_probe, key) => { asked.push(key); return { jsonValue: async () => JSON.stringify(ack) }; };
  const requests = recordMpeg2Requests(page, origin);
  const headers = { "x-ocelli-file": "1", "x-ocelli-page": "p", "x-ocelli-frame": "0", "x-ocelli-video-slot": "0",
    "x-ocelli-video-issue": "3", "x-ocelli-video-epoch": "1" };
  page.emit("request", { url: () => origin + "/video-want", method: () => "POST", headers: () => headers,
    response: async () => ({ status: () => 200, headers: () => ({}), json: async () => { throw new Error("No data found"); } }) });
  const observed = await requests[0].observation;
  assert.deepEqual(asked, [JSON.stringify(["/video-want", [["x-ocelli-file", "1"], ["x-ocelli-frame", "0"],
    ["x-ocelli-page", "p"], ["x-ocelli-video-epoch", "1"], ["x-ocelli-video-issue", "3"], ["x-ocelli-video-slot", "0"]]])]);
  assert.equal(observed.superseded, undefined);
  assert.deepEqual(observed.ack, ack);
  assert.deepEqual(observed.request, { file: "1", page: "p", slot: 0, sample: 0, issue: 3, epoch: 1 });
  assert.equal(requests[0].failure, undefined);
});

test("a lost 200 body the page never copied keeps CDP's own failure", async () => {
  const page = new EventEmitter(), origin = "http://127.0.0.1:1234";
  const failure = new Error("No data found");
  page.waitForFunction = async () => { throw new Error("Timeout 5000ms exceeded"); };
  const requests = recordMpeg2Requests(page, origin);
  page.emit("request", { url: () => origin + "/video-source", method: () => "POST", headers: () => ({}),
    response: async () => ({ status: () => 200, headers: () => ({}), json: async () => { throw failure; } }) });
  assert.equal((await requests[0].observation).body, "retired");
  assert.equal(requests[0].failure, failure);
});

test("a 200 preview whose CDP body was lost takes its byte count and SHA-256 from the page's copy", async () => {
  const page = new EventEmitter(), origin = "http://127.0.0.1:1234";
  const asked = [];
  const kept = { bytes: 720 * 576 * 3, sha256: "b".repeat(64) };
  page.waitForFunction = async (_probe, key) => { asked.push(key); return { jsonValue: async () => JSON.stringify(kept) }; };
  const requests = recordMpeg2Requests(page, origin);
  page.emit("request", { url: () => origin + "/preview", method: () => "POST",
    headers: () => ({ "x-ocelli-window-center": "40", "x-ocelli-file": "2.a", "content-type": "x", "x-ocelli-invert": "1",
      "x-ocelli-frame": "59" }),
    response: async () => ({ status: () => 200, headers: () => ({}),
      body: async () => { throw new Error("No data found"); },
      headerValue: async name => ({ "x-ocelli-frame": "59", "x-ocelli-width": "720",
        "x-ocelli-height": "576", "x-ocelli-channels": "3" })[name] ?? null }) });
  const observed = await requests[0].observation;
  assert.deepEqual(asked, [JSON.stringify(["/preview", [["x-ocelli-file", "2.a"], ["x-ocelli-frame", "59"],
    ["x-ocelli-invert", "1"], ["x-ocelli-window-center", "40"]]])]);
  assert.equal(requests[0].failure, undefined);
  assert.deepEqual({ bytes: observed.bytes, sha256: observed.sha256, frame: observed.frame, extent: observed.extent },
    { ...kept, frame: 59, extent: [720, 576, 3] });
});

test("the supersede refusals and the frame-first preview are kept, in request order before the selected want", () => {
  const witness = makeWitness(0);
  witness.transport.superseded.push(stale(409, 1), routeRow("/preview", 409, "video-frame-required"),
    routeRow("/video-source", 409, "video-stale"), stale(200, 8), routeRow("/preview", 200, null));
  verifyMpeg2ScrubberWitness(witness, es);
});
