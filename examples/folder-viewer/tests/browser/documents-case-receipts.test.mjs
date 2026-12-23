import assert from "node:assert/strict";
import test from "node:test";
import { createHash } from "node:crypto";
import { normalizeDocuments } from "./documents-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";
const binding = { tree: "1".repeat(40), runId: "2".repeat(32), artifactDigest: "3".repeat(64),
  scriptSha256: "4".repeat(64), binarySha256: "5".repeat(64), servedAssetsSha256: "6".repeat(64),
  pythonSha256: "7".repeat(64), script: "examples/folder-viewer/tests/browser/documents.mjs" };
const legacyScript = "e63c554eef553dcb9b302338013899023fdffb9c576c92c6620a2d3d4bc0c2da";
function input(profile, cases, tier, scriptSha256 = binding.scriptSha256) {
  const before = { ...binding, scriptSha256, invocation: "documents/" + profile, tier };
  const output = cases.map(([name, selector, witness]) =>
    receiptPrefix + JSON.stringify({ ...before, name, witness, control: { selector, enabled: true, visible: true } })).join("\n");
  return [output, { before, after: { ...before }, status: 0, signal: null }];
}
test("local capture, GSPS and non-rendering document reopen preserve distinct scope", () => {
  const result = normalizeDocuments(...input("default", [
    ["local-mono-and-rgb-exact-capture", "#capture-rendered", { route: "local-stack-canvas-2d" }],
    ["local-sr-kos-save-reopen", "#load-marks", { route: "local-document-reopen" }],
  ], undefined, legacyScript));
  assert.equal(result.viewerEvidence[0].workflow, "capture-local-stack");
  assert.equal(result.viewerEvidence[0].tier, "C");
  assert.equal(result.scopedObservations[0].workflow, "documents-workflow");
  assert.equal(result.scopedObservations[0].tier, undefined);
  const gsps = normalizeDocuments(...input("gsps-browser", [
    ["gsps-local-apply-capture-clear", "#load-marks", { route: "local-gsps-canvas-2d" }],
    ["gsps-local-export-reapply", "#export-gsps", {
      route: "local-gsps-export-reapply", sopClass: "1.2.840.10008.5.1.4.1.1.11.1",
      corners: [[1, 1], [4, 3]], window: [104, 16, "LINEAR"], polarity: "IDENTITY",
      matchingRaster: true, refusedGeometry: true, ignoredStaleReply: true, refusedInexactInvert: true,
    }],
  ]));
  assert.equal(gsps.viewerEvidence[0].source, "local");
  assert.equal(gsps.viewerEvidence[0].provider, "cpu");
  assert.equal(gsps.viewerEvidence[1].workflow, "gsps-export-scoped");
});
test("remote render witness and local held volume provider survive normalized case typing", () => {
  const remote = normalizeDocuments(...input("remote-capture", [
    ["remote-stack-exact-capture", "#capture-rendered", { renderers: 1, adapterAttempts: 0, webglAttempts: 0, revision: 2 }],
  ]));
  assert.equal(remote.viewerEvidence[0].source, "dicomweb");
  assert.equal(remote.viewerEvidence[0].tier, "C");
  for (const [tier, bit, provider] of [["A", 1, "webgpu"], ["B", 1, "webgl2"], ["C", 0, "cpu"]]) {
    const result = normalizeDocuments(...input("volume-capture", [
      ["local-volume-exact-capture", "#capture-rendered", { tier, admittedGpu: bit, mode: "axial", source: "local" }],
    ], tier));
    assert.deepEqual([result.viewerEvidence[0].tier, result.viewerEvidence[0].provider], [tier, provider]);
  }
});
test("direct failure, wrong source or provider and stale Python or product identities refuse", () => {
  const volume = [["local-volume-exact-capture", "#capture-rendered", { tier: "B", admittedGpu: 1, mode: "axial", source: "local" }]];
  const [out, record] = input("volume-capture", volume, "B");
  assert.throws(() => normalizeDocuments(out, { ...record, status: 1 }), /did not pass directly/);
  assert.throws(() => normalizeDocuments(out, { ...record, after: { ...record.after, artifactDigest: "8".repeat(64) } }), /binding changed/);
  assert.throws(() => normalizeDocuments(out.replace(binding.pythonSha256, "9".repeat(64)), record), /different binding/);
  assert.throws(() => normalizeDocuments(...input("volume-capture", volume, "C")), /provider and held plane/);
  volume[0][2].source = "dicomweb";
  assert.throws(() => normalizeDocuments(...input("volume-capture", volume, "B")), /provider and held plane/);
});

function documentCases() {
  const identity = createHash("sha256").update(JSON.stringify([
    "2.25.25800", "1.2.840.10008.5.1.4.1.1.2", "2.25.25800.1.1",
  ])).digest("hex");
  const sr = "a".repeat(64);
  const kos = "b".repeat(64);
  return [
    ["local-mono-and-rgb-exact-capture", "#capture-rendered", { route: "local-stack-canvas-2d" }],
    ["local-sr-kos-save-reopen", "#load-marks", {
      route: "local-document-reopen",
      saveControl: { selector: "#save-marks", enabled: true, visible: true },
      sourceBefore: { identity, frameIndex: 0 },
      sourceAfter: { identity, frameIndex: 0 },
      documents: [
        { sopClass: "1.2.840.10008.5.1.4.1.1.88.34", sha256: sr, source: identity },
        { sopClass: "1.2.840.10008.5.1.4.1.1.88.59", sha256: kos, source: identity },
      ],
      reopened: [sr, kos],
      before: { marks: 0, keys: 0 },
      after: { marks: 1, keys: 1 },
    }],
  ];
}

test("only both public actions and same-source document round-trip yield named documents-ui evidence", () => {
  const cases = documentCases();
  const result = normalizeDocuments(...input("default", cases));
  const document = result.viewerEvidence.find(row => row.workflow === "documents-workflow");
  assert.deepEqual(document.routeWitness, cases[1][2]);
  assert.equal(document.providerScope, "documents-ui");
  assert.equal(document.source, "local");
  assert.equal(document.control, "#load-marks");
  assert(!Object.hasOwn(document, "tier") && !Object.hasOwn(document, "provider"));
  assert.deepEqual(result.scopedObservations, []);
  const replacements = [
    { route: "local-document-reopen" },
    { ...cases[1][2], saveControl: { selector: "#other", visible: true, enabled: true } },
    { ...cases[1][2], sourceAfter: { ...cases[1][2].sourceAfter, frameIndex: 1 } },
    { ...cases[1][2], reopened: [...cases[1][2].reopened].reverse() },
    { ...cases[1][2], documents: cases[1][2].documents.map(document => ({ ...document, source: "0".repeat(64) })) },
    { ...cases[1][2], before: { marks: 1, keys: 0 } },
    { ...cases[1][2], after: { marks: 1, keys: 0 } },
  ];
  for (const invalid of replacements) {
    const altered = documentCases();
    altered[1][2] = invalid;
    assert.throws(() => normalizeDocuments(...input("default", altered)), /public Save, exact source or fresh reopen/);
  }
  assert.throws(() => normalizeDocuments(...input("default", cases, "C")), /cannot gain a raster tier/);
});

function remoteVolumeCase(tier = "A") {
  const source = ["2.25.25500", "2.25.25501", "2.25.25501.1"];
  const references = Array.from({ length: 8 }, (_, index) =>
    ["1.2.840.10008.5.1.4.1.1.2", source[1] + "." + (index + 1)]);
  const captures = ["axial", "ray", "ray"].map((mode, index) => {
    const address = { viewport: 0, series: 10, residency: 11, generation: 12 };
    const revision = 13 + index;
    const fingerprint = (index + 1).toString().repeat(64);
    return {
      owner: { ...address, revision, mode, remote: [...source], gpu: 1 },
      binding: { ...address, tier },
      reply: { id: 20 + index, publication: 8 + index, ok: true, viewport: address.viewport,
        residency: address.residency, generation: address.generation, revision, type: "application/dicom",
        extent: [10, 15], keys: ["blob", "generation", "height", "id", "kind", "name", "ok", "publication",
          "residencyId", "revision", "viewport", "width"] },
      download: { format: "DICM", fileSha256: fingerprint, study: source[0], sources: globalThis.structuredClone(references),
        sopClass: "1.2.840.10008.5.1.4.1.1.7", extent: [10, 15], sampleCount: 150,
        visiblePixels: fingerprint, encodedPixels: fingerprint },
    };
  });
  return [["dicomweb-volume-axial-ray-dicom", "#capture-rendered", {
    captures, tier, devices: tier === "A" ? ["[gpucount] device ok ocelli device"] :
      ["[gpucount] WebGPU disabled for the explicit WebGL2 observation", "[gpucount] WebGL2 ANGLE Metal"],
  }]];
}

test("DICOMweb volume capture without matching standing proof stays scoped", () => {
  for (const [tier, provider] of [["A", "webgpu"], ["B", "webgl2"]]) {
    const result = normalizeDocuments(...input("remote-volume-capture", remoteVolumeCase(tier), tier));
    assert.deepEqual(result.viewerEvidence, []);
    assert.equal(result.scopedObservations.length, 1);
    const [row] = result.scopedObservations;
    assert.deepEqual([row.workflow, row.invocation, row.source, row.tier, row.provider], [
      "capture-volume", "documents/remote-volume-capture", "dicomweb", tier, provider,
    ]);
    assert.equal(row.routeWitness.captures[0].download.format, "DICM");
  }
});

test("remote stack, absent witness and requested renderer alone cannot qualify DICOMweb volume", () => {
  assert.throws(() => normalizeDocuments(...input("remote-volume-capture", [
    ["remote-stack-exact-capture", "#capture-rendered", { renderers: 1, adapterAttempts: 0, webglAttempts: 0, revision: 2 }],
  ], "A")));
  assert.throws(() => normalizeDocuments(...input("remote-capture", remoteVolumeCase(), "A")));
  assert.throws(() => normalizeDocuments(...input("remote-volume-capture", [], "A")));
  assert.throws(() => normalizeDocuments(...input("remote-volume-capture", remoteVolumeCase(), "B")));
  assert.throws(() => normalizeDocuments(...input("remote-volume-capture", remoteVolumeCase("C"), "C")));
});

test("wrong ownership, submitted source or downloaded raster do not normalize", () => {
  for (const bad of [
    w => { w.captures[0].owner.remote[1] = "local"; },
    w => { w.captures[0].binding = null; },
    w => { w.captures[0].binding.tier = "B"; },
    w => { w.captures[0].reply.revision += 1; },
    w => { w.captures[0].reply.type = "image/png"; },
    w => { w.captures[0].download.format = "PNG"; },
    w => { w.captures[1].download.sources.pop(); },
    w => { w.captures[1].download.visiblePixels = "f".repeat(64); },
    w => { w.captures[2].download.visiblePixels = w.captures[1].download.visiblePixels;
      w.captures[2].download.encodedPixels = w.captures[1].download.encodedPixels; },
    w => { w.captures[2].reply.publication = w.captures[1].reply.publication; },
  ]) {
    const cases = remoteVolumeCase();
    bad(cases[0][2]);
    assert.throws(() => normalizeDocuments(...input("remote-volume-capture", cases, "A")));
  }
});

function remoteVolumeStanding() {
  return { ...binding, invocation: "documents/remote-volume-capture", args: ["--remote-volume-capture"],
    tier: "A", direct: { status: 0, signal: null }, logSha256: "a".repeat(64) };
}

test("only ordinary actual Tier A bound to successful standing DICOMweb volume enters named evidence", () => {
  const [stdout, context] = input("remote-volume-capture", remoteVolumeCase(), "A");
  const remoteVolume = normalizeDocuments(stdout, { ...context, remoteVolumeStanding: remoteVolumeStanding() });
  assert.deepEqual(remoteVolume.scopedObservations, []);
  assert.equal(remoteVolume.viewerEvidence.length, 1);
  const [row] = remoteVolume.viewerEvidence;
  assert.deepEqual([row.workflow, row.invocation, row.case, row.source, row.control, row.tier, row.provider], [
    "capture-volume", "documents/remote-volume-capture", "dicomweb-volume-axial-ray-dicom",
    "dicomweb", "#capture-rendered", "A", "webgpu",
  ]);
  assert.equal(row.routeWitness.captures[0].download.format, "DICM");
  for (const altered of [{ tree: "b".repeat(40) }, { artifactDigest: "c".repeat(64) },
    { binarySha256: "c".repeat(64) }, { scriptSha256: "c".repeat(64) }, { tier: "B" },
    { direct: { status: 1, signal: null } }, { args: ["--remote-capture"] }, { logSha256: "" }]) {
    assert.throws(() => normalizeDocuments(stdout, { ...context,
      remoteVolumeStanding: { ...remoteVolumeStanding(), ...altered } }));
  }
});

test("WebGL2 must prove deliberate override before physical binding and remains supplemental", () => {
  const [stdout, context] = input("remote-volume-capture", remoteVolumeCase("B"), "B");
  const result = normalizeDocuments(stdout, { ...context, remoteVolumeStanding: remoteVolumeStanding() });
  assert.deepEqual(result.viewerEvidence, []);
  assert.equal(result.scopedObservations[0].backendOverride, "webgpu-disabled-in-volume-worker");
  for (const devices of [["[gpucount] WebGL2 ANGLE Metal"],
    ["[gpucount] WebGL2 ANGLE Metal", "[gpucount] WebGPU disabled for the explicit WebGL2 observation"],
    ["[gpucount] WebGPU disabled for the explicit WebGL2 observation", "[gpucount] WebGL2 SwiftShader"],
    ["[gpucount] WebGPU disabled for the explicit WebGL2 observation", "[gpucount] WebGL2 ANGLE Metal", "[gpucount] device ok ocelli device"]]) {
    const cases = remoteVolumeCase("B");
    cases[0][2].devices = devices;
    assert.throws(() => normalizeDocuments(...input("remote-volume-capture", cases, "B")), /override before/);
  }
  const cases = remoteVolumeCase("A");
  cases[0][2].devices.unshift("[gpucount] WebGPU disabled for the explicit WebGL2 observation");
  assert.throws(() => normalizeDocuments(...input("remote-volume-capture", cases, "A")), /no backend override/);
});
