// Only the equipped Folder Scrubber evidence belongs to these cases.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { verifyNativeVideoScrubber } from "./video.mjs";

export const nativeVideoProfile = "equipped-native";
// F-310. An equipped host whose viewer has no native video backend runs
// the portable commands with the equipped bindings under this profile.
export const equippedProfile = "equipped";
export const workflowProfiles = Object.freeze(["portable", equippedProfile, nativeVideoProfile]);
export const nativeVideoInvocation = "video/native-scrubber";
export const nativeVideoScript = "examples/folder-viewer/tests/browser/video.mjs";
export const nativeVideoControl = "#scrub";
export const nativeVideoScope = "native-platform-video";
export const nativeVideoArgs = Object.freeze(["--native-scrubber"]);
const groups = Object.freeze({
  "folder-video-avc": Object.freeze(["video_h264_mp4", "video_h264_ts"]),
  "folder-video-hevc": Object.freeze(["video_hevc_main_mp4", "video_hevc_main_ts"]),
});
const names = Object.values(groups).flat();
const sha = /^[a-f0-9]{64}$/u;
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const sortAssets = assets => Object.entries(assets).sort(([a], [b]) => a.localeCompare(b, "en"));

export function nativeVideoCases(workflow) {
  return Object.hasOwn(groups, workflow) ? groups[workflow] : [];
}

export function verifyNativeVideoCase(workflow, name, witness) {
  assert(nativeVideoCases(workflow).includes(name), "native Scrubber case belongs to another workflow");
  assert.equal(witness.name, name, "native Scrubber fixture differs from its case");
  verifyNativeVideoScrubber(witness);
}

export function normalizeNativeVideo({ before, after, direct, reportBytes, assetManifestBytes }, {
  profile, registration, expected, sealedRegistration,
}) {
  assert.equal(profile, nativeVideoProfile, "native Scrubber requires equipped registration profile");
  assert.deepEqual([registration?.invocation, registration?.script, registration?.args, registration?.kind],
    [nativeVideoInvocation, nativeVideoScript, nativeVideoArgs, "browser-candidate"], "wrong registered native Scrubber command");
  assert.deepEqual(direct, { status: 0, signal: null }, "missing successful direct native Scrubber exit");
  assert.deepEqual(after, before, "native Scrubber product or acquisition changed");
  const { productIdentity, acquisition, assets, inputs } = before;
  const { tree, binarySha256, servedAssetsSha256 } = productIdentity;
  assert.match(tree, /^[a-f0-9]{40}$/u);
  for (const digest of [binarySha256, servedAssetsSha256, acquisition.scriptSha256, acquisition.corpusManifest])
    assert.match(digest, sha);
  const sorted = sortAssets(assets);
  assert.equal(sorted.length, 37, "native Scrubber requires the exact common 37-route product");
  assert(sorted.every(([route, digest]) => route.startsWith("/") && sha.test(digest)));
  for (const route of ["/", "/more", "/use", "/lib/ocelli-core/video.worker.js",
    "/lib/ocelli-video/ocelli_wasm.js", "/lib/ocelli-video/ocelli_wasm_bg.wasm"])
    assert.match(assets[route], sha, "missing equipped product route " + route);
  const identity = { schema: "f262-named-product-v1", tree, binarySha256, servedAssetsSha256 };
  assert.deepEqual(productIdentity, identity);
  assert.equal(hash(JSON.stringify(sorted)), servedAssetsSha256, "common asset digest differs from its routes");
  assert.deepEqual(JSON.parse(assetManifestBytes), assets, "executed native Scrubber asset manifest differs");
  const artifactDigest = hash(JSON.stringify(identity));
  assert.equal(before.artifactDigest, artifactDigest, "native Scrubber product digest differs");
  assert.deepEqual([productIdentity, artifactDigest, assets],
    [expected.productIdentity, expected.artifactDigest, expected.assets], "native Scrubber is not on the expected common product");
  assert.deepEqual(acquisition, expected.acquisition, "native Scrubber differs from the expected acquisition");
  assert.deepEqual([acquisition.harnessTree, acquisition.script, acquisition.args],
    [tree, nativeVideoScript, nativeVideoArgs], "native Scrubber used a different staged harness");

  const report = JSON.parse(reportBytes);
  assert.equal(report.scope, "equipped native Folder Scrubber");
  assert.equal(report.controlsPassed, true, "native Scrubber controls did not complete");
  assert.deepEqual([report.tree, report.binarySha256, report.servedAssetsSha256, report.workerSha, report.browserVersion],
    [tree, binarySha256, servedAssetsSha256, assets["/lib/ocelli-core/video.worker.js"], acquisition.chrome],
    "native Scrubber raw report mixes product or browser identities");
  assert.deepEqual([report.manifestSha256, report.assetManifestSha256],
    [acquisition.corpusManifest, hash(assetManifestBytes)], "native Scrubber raw manifest identities differ");
  assert.deepEqual(inputs.map(input => input.name), names, "equipped case list changed");
  assert.deepEqual(report.inputHashes, inputs, "native Scrubber input manifest witness differs");
  assert.deepEqual(report.cases.map(item => item.name), names, "native Scrubber needs four unique ordered native cases");

  const reportSha256 = hash(reportBytes);
  const binding = {
    tree, artifactDigest, binarySha256, servedAssetsSha256, profile, invocation: nativeVideoInvocation,
    script: nativeVideoScript, args: [...nativeVideoArgs], scriptSha256: acquisition.scriptSha256, reportSha256,
  };
  if (sealedRegistration) {
    assert.deepEqual(sealedRegistration, {
      ...binding, harnessTree: tree, status: "completed", direct,
    }, "missing exact completed equipped standing command seal");
  }
  const outcome = sealedRegistration ? "observed" : "supplemental-physical-observed";
  const observations = Object.entries(groups).flatMap(([workflow, cases]) => cases.map(name => {
    const witness = report.cases[names.indexOf(name)];
    verifyNativeVideoCase(workflow, name, witness);
    const { name: fixture, sha256, transferSyntax } = witness;
    assert.deepEqual(inputs[names.indexOf(name)], { name: fixture, sha256, transferSyntax, license: "MIT OR Apache-2.0" },
      "native Scrubber physical fixture differs from its admitted input");
    return {
      workflow, invocation: nativeVideoInvocation, case: name, source: "local", control: nativeVideoControl,
      providerScope: nativeVideoScope, profile, reportSha256, tree, artifactDigest, exit: direct.status,
      settled: true, enabled: true, visible: true, forced: false, outcome, routeWitness: witness,
    };
  }));
  return { binding, viewerEvidence: sealedRegistration ? observations : [],
    scopedObservations: sealedRegistration ? [] : observations };
}
