import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { Buffer } from "node:buffer";
import { nativeVideoCases, nativeVideoInvocation, nativeVideoProfile, nativeVideoScope,
  nativeVideoScript, normalizeNativeVideo } from "./native-video-case-receipts.mjs";
import { validateCatalogueDeclarations, validateInventory } from "./workflow-coverage.mjs";
import { workflowAssetRoutes } from "./workflow-product.mjs";

const digest = value => createHash("sha256").update(value).digest("hex");
const bytes = value => Buffer.from(JSON.stringify(value));
const fixtures = [
  ["video_h264_mp4", "1175dac2b126b5baab02121eaa3ff67827e76dea5c007b3e1ac045c8272d1887", "102", "Mp4", "avc1.64000a"],
  ["video_h264_ts", "255eaf9935cbae9f91e744be37255db70b262a485a970fec681a1d76ebbb8f2f", "102.1", "MpegTs", "avc1.64000a"],
  ["video_hevc_main_mp4", "be78a770b09659ceb66ba58621d0c5feda0e63f55deddf76a14d292dcdb25233", "107", "Mp4", "hvc1.1.6.L30.B0"],
  ["video_hevc_main_ts", "8e1e2546babf8c9ed160900ffa9f22891829ff66f3aab52ce47e1630f1229c28", "107", "MpegTs", "hvc1.1.6.L30.B0"],
];
function witness([name, sha256, suffix, container, codec]) {
  const file = "fixture-file", page = "fixture-page", rgbSha256 = digest("physical pixels");
  const physical = frame => ({
    frame, wanted: frame, file: name + ".dcm", visible: true, width: 64, height: 64, counter: `${frame + 1} / 60`,
    rgbSha256, blocks: Array.from({ length: 8 }, (_, at) => ((frame >> (2 * (7 - at))) & 3) * 85), neutral: 128, opaque: true,
  });
  return {
    name, sha256, transferSyntax: "1.2.840.10008.1.2.4." + suffix, disposition: "scrubber-painted", route: "native-platform",
    seed: physical(0), selected: physical(59), control: { selector: "#scrub", visible: true, enabled: true },
    min: "0", max: "59", previousValue: "0", value: "59", key: "End", focused: true,
    source: { producer: "native", file, page, codec, container, bitsStored: 8, samples: 60, visibleSize: { width: 64, height: 64 } },
    transport: {
      http: { method: "POST", path: "/video-want", status: 200, file, page, slot: "0", sample: "59", issue: "3", epoch: "1",
        acknowledgement: { file, page, slot: 0, sample: 59, issue: 3, epoch: 1, hit: true } },
      raster: { method: "POST", path: "/preview", status: 200, file, sample: "59",
        preview: { frame: "59", shape: [64, 64, 3], length: 12288, sha256: rgbSha256 } },
      worker: { retargets: [], shows: [], uploads: [] },
    },
  };
}

function sample() {
  const tree = "f".repeat(40);
  const assets = Object.fromEntries(workflowAssetRoutes(nativeVideoProfile).map(route => [route, digest(route)]));
  const binarySha256 = digest("native"), servedAssetsSha256 = digest(bytes(Object.entries(assets)));
  const productIdentity = { schema: "f262-named-product-v1", tree, binarySha256, servedAssetsSha256 };
  const artifactDigest = digest(bytes(productIdentity));
  const acquisition = { harnessTree: tree, script: nativeVideoScript, args: ["--native-scrubber"],
    scriptSha256: digest(nativeVideoScript), corpusManifest: digest("manifest"), chrome: "fixture browser" };
  const cases = fixtures.map(witness);
  const inputs = cases.map(({ name, sha256, transferSyntax }) => ({ name, sha256, transferSyntax, license: "MIT OR Apache-2.0" }));
  const before = { productIdentity, artifactDigest, acquisition, assets, inputs };
  const assetManifestBytes = bytes(assets);
  const report = { scope: "equipped native Folder Scrubber", tree, binarySha256, servedAssetsSha256, controlsPassed: true,
    workerSha: assets["/lib/ocelli-core/video.worker.js"], browserVersion: acquisition.chrome, manifestSha256: acquisition.corpusManifest,
    assetManifestSha256: digest(assetManifestBytes), inputHashes: inputs, cases };
  const direct = { status: 0, signal: null };
  const registration = { invocation: nativeVideoInvocation, script: nativeVideoScript, args: acquisition.args, kind: "browser-candidate" };
  return {
    report, data: { before, after: JSON.parse(bytes(before)), direct, assetManifestBytes, reportBytes: bytes(report) },
    settings: { profile: nativeVideoProfile, registration, expected: JSON.parse(bytes(before)) },
  };
}

test("equipped native projection keeps four distinct tierless named scopes and requires a completed standing seal", () => {
  const { data, settings } = sample();
  const partial = normalizeNativeVideo(data, settings);
  assert.deepEqual(partial.viewerEvidence, []);
  assert.deepEqual(partial.scopedObservations.map(({ workflow, case: name, source, control, providerScope, outcome }) =>
    [workflow, name, source, control, providerScope, outcome]),
  ["folder-video-avc", "folder-video-hevc"].flatMap(workflow => nativeVideoCases(workflow).map(name =>
    [workflow, name, "local", "#scrub", nativeVideoScope, "supplemental-physical-observed"])));
  assert.ok(partial.scopedObservations.every(item => !Object.hasOwn(item, "tier") && !Object.hasOwn(item, "provider")));
  const seal = { ...partial.binding, harnessTree: partial.binding.tree, status: "completed", direct: data.direct };
  const complete = normalizeNativeVideo(data, { ...settings, sealedRegistration: seal });
  assert.deepEqual(complete.scopedObservations, []);
  assert.ok(complete.viewerEvidence.length === 4 && complete.viewerEvidence.every(row => row.outcome === "observed"));
  assert.throws(() => normalizeNativeVideo(data, { ...settings, sealedRegistration: { ...seal, reportSha256: digest("other report") } }),
    /missing exact completed equipped standing command seal/u);
});

test("equipped native projection rejects mixed acquisition, incomplete roles and portable producer", () => {
  for (const [change, reason] of [
    [({ settings }) => { settings.profile = "portable"; }, /requires equipped registration profile/u],
    [({ settings }) => { settings.registration.args = []; }, /wrong registered native Scrubber command/u],
    [({ data }) => { data.direct.status = 1; }, /missing successful direct native Scrubber exit/u],
    [({ data }) => { data.after.productIdentity.tree = "b".repeat(40); }, /product or acquisition changed/u],
    [({ data }) => {
      const assets = data.before.assets;
      assets["/replacement.js"] = assets["/lib/ocelli-core/generated/document-wasm.js"];
      delete assets["/lib/ocelli-core/generated/document-wasm.js"];
      data.after.assets = { ...assets };
    }, /requires the exact equipped product routes/u],
    [({ data }) => { data.assetManifestBytes = bytes({}); }, /executed native Scrubber asset manifest differs/u],
    [({ settings }) => { settings.expected.productIdentity.binarySha256 = digest("other binary"); }, /expected common product/u],
    [({ report }) => { report.cases.pop(); }, /needs four unique ordered native cases/u],
    [({ report }) => { report.cases[0] = report.cases[1]; }, /needs four unique ordered native cases/u],
    [({ report }) => { report.cases[0].route = "webcodecs-resident"; }, /needs a native publication/u],
    [({ report }) => { report.cases[0].sha256 = digest("substituted facility input"); }, /wrong approved native fixture digest/u],
    [({ report }) => { report.cases[3].transport.raster.preview.sha256 = digest("other canvas"); }, /deep-equal/u],
  ]) {
    const input = sample();
    change(input);
    input.data.reportBytes = bytes(input.report);
    assert.throws(() => normalizeNativeVideo(input.data, input.settings), reason);
  }
});

test("catalogue requires both containers per Folder leaf and one common equipped native report", () => {
  const { data, settings } = sample();
  const partial = normalizeNativeVideo(data, settings);
  const sealedRegistration = { ...partial.binding, harnessTree: partial.binding.tree, status: "completed", direct: data.direct };
  const { binding, viewerEvidence } = normalizeNativeVideo(data, { ...settings, sealedRegistration });
  const fids = ["F-241"];
  const keys = ["folder-video-avc", "folder-video-hevc"];
  const workflows = keys.map(workflow => ({
    workflow, moreRow: "dicom-video", features: fids, delivery: "partial", control: "#scrub", sources: ["local"],
    cases: nativeVideoCases(workflow).map(name => ({ source: "local", invocation: nativeVideoInvocation, case: name,
      script: nativeVideoScript, providerScope: nativeVideoScope })),
    tiers: Object.fromEntries(["A", "B", "C"].map(tier => [tier, { state: "unmeasured", reason: "Tier unmeasured." }])),
    reference: { method: "unverified", version: "5.8.2", claim: "Compare the selected frame.", reason: "Reference unverified." },
  }));
  const input = {
    expectedTree: binding.tree, tree: binding.tree, artifactDigest: binding.artifactDigest, profile: nativeVideoProfile,
    invocations: [settings.registration], viewerEvidence, workflows, renderedRows: JSON.parse(bytes(workflows)),
    allocation: { stories: [{ fid: "F-241", eid: "E5.1", sprint: "S49" }] },
    backlog: "| F-241 | E5.1 | S49 | Video | done |",
    scopePolicy: { decisions: [{ fid: "F-241", sprint: "S49", kind: "workflow", leaves: keys }] },
    referenceProfiles: [], referenceEvidence: [],
  };
  validateInventory(input);
  for (const profile of ["portable", undefined, "fake"]) {
    assert.throws(() => validateInventory({ ...input, profile }), /requires the equipped profile|unknown browser profile/u);
  }
  const portable = { ...input, profile: "portable", invocations: [], viewerEvidence: [],
    nativeDeclaration: settings.registration };
  const declarations = [];
  validateCatalogueDeclarations(portable, (row, item, registration) => {
    assert.equal(registration, settings.registration);
    declarations.push([row.workflow, item.case]);
  });
  assert.equal(declarations.length, 4);
  assert.deepEqual(validateInventory(portable), { pendingNativeWorkflows: keys });
  assert.throws(() => validateInventory({ ...portable, nativeDeclaration: undefined }), /missing staged equipped/u);
  assert.throws(() => validateCatalogueDeclarations({ ...portable,
    nativeDeclaration: { ...settings.registration, args: [] } }, () => {}), /missing staged equipped/u);
  assert.throws(() => validateInventory({ ...portable, viewerEvidence: [
    { ...viewerEvidence[0], invocation: "other/default" },
  ] }), /requires the equipped profile/u);
  for (const [edit, reason] of [
    [draft => { draft.workflows[0].cases.pop(); }, /needs|expected both approved/u],
    [draft => { draft.viewerEvidence[2].reportSha256 = digest("different native report"); }, /same native acquisition/u],
    [draft => { draft.viewerEvidence[0].provider = "cpu"; }, /missing exact equipped native Folder Scrubber evidence/u],
  ]) {
    const draft = JSON.parse(bytes(input));
    edit(draft);
    assert.throws(() => validateInventory(draft), reason);
  }
});
