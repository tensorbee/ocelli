import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { collectEquippedNativeEvidence, verifyInventoryBinding, verifyNormalizedEvidence, verifyStandingProducts, verifyStandingRegistration } from "./workflow-inventory.mjs";

function fixture() {
  const hash = value => createHash("sha256").update(value).digest("hex");
  const documents = { "/": hash("Images"), "/more": hash("More"), "/use": hash("Use") };
  const tree = "a".repeat(40);
  const binarySha256 = hash("synthetic binary");
  const assets = { ...documents, "/decode-worker.js": hash("synthetic worker") };
  const servedAssetsSha256 = hash(JSON.stringify(Object.entries(assets).sort(([a], [b]) => a.localeCompare(b, "en"))));
  const artifactDigest = hash(JSON.stringify({ schema: "f262-named-product-v1", tree, binarySha256, servedAssetsSha256 }));
  return {
    expected: { tree, binarySha256, documents },
    proof: { tree, binarySha256, servedAssetsSha256, artifactDigest, assets, viewerEvidence: [{ tree, artifactDigest }] },
  };
}

test("inventory binds physical More, Use and Images to the named browser artifact", () => {
  const { expected, proof } = fixture();
  assert.equal(verifyInventoryBinding(proof, expected), proof.artifactDigest);
  for (const route of Object.keys(expected.documents)) {
    const mixed = globalThis.structuredClone(proof);
    mixed.assets[route] = "e".repeat(64);
    assert.throws(() => verifyInventoryBinding(mixed, expected), /route differs from the staged document/u);
  }
  for (const [field, value, reason] of [
    ["tree", "f".repeat(40), /acquisition tree differs/u],
    ["binarySha256", "e".repeat(64), /viewer binary differs/u],
    ["servedAssetsSha256", "e".repeat(64), /asset manifest differs/u],
    ["artifactDigest", "e".repeat(64), /artifact digest differs/u],
  ]) {
    assert.throws(() => verifyInventoryBinding({ ...proof, [field]: value }, expected), reason);
  }
  assert.throws(() => verifyInventoryBinding({
    ...proof, viewerEvidence: [{ ...proof.viewerEvidence[0], artifactDigest: "e".repeat(64) }],
  }, expected), /named observation comes from another served artifact/u);
  assert.throws(() => verifyInventoryBinding({ ...proof, viewerEvidence: [] }, expected), /no named observations/u);
});

test("a hosted proof needs the exact scope and cannot certify the complete gate", () => {
  const { expected, proof } = fixture();
  const deviceCasesPending = ["slab/remote-four-blends", "fusion/direct-remote"];
  const hosted = { ...expected, deviceCasesPending };
  const receipt = { ...proof, executionScope: "hosted-cpu", deviceCasesPending };
  assert.equal(verifyInventoryBinding(receipt, hosted), proof.artifactDigest);
  assert.throws(() => verifyInventoryBinding(receipt, expected), /cannot certify the complete standing gate/u);
  assert.throws(() => verifyInventoryBinding(proof, hosted), /is not a hosted CPU receipt/u);
  assert.throws(() => verifyInventoryBinding({ ...receipt, deviceCasesPending: [...deviceCasesPending].reverse() }, hosted),
    /hosted device case registration differs/u);
});

test("inventory rejects normalized records replaced on the same product", () => {
  const { proof } = fixture();
  const original = { ...proof.viewerEvidence[0], case: "settled-action", routeWitness: { selected: 2 } };
  const scoped = { ...proof.viewerEvidence[0], case: "refused-action", outcome: "refused" };
  const normalized = { viewerEvidence: [original], scopedObservations: [scoped] };
  const bound = { ...proof, ...normalized };
  verifyNormalizedEvidence(bound, normalized);
  assert.throws(() => verifyNormalizedEvidence({
    ...bound, viewerEvidence: [{ ...original, routeWitness: { selected: 3 } }],
  }, normalized), /viewer evidence differs from the sealed named packets/u);
  assert.throws(() => verifyNormalizedEvidence({ ...bound, scopedObservations: [] }, normalized),
    /scoped observations differ from the sealed named packets/u);
});

test("an equipped inventory requires the independently selected equipped proof", () => {
  const { expected, proof } = fixture();
  const equipped = { ...expected, profile: "equipped-native" };
  const nativeProof = { ...proof, profile: "equipped-native" };
  assert.equal(verifyInventoryBinding(nativeProof, equipped), proof.artifactDigest);
  assert.throws(() => verifyInventoryBinding(proof, equipped), /acquisition browser profile differs/u);
  assert.throws(() => verifyInventoryBinding(nativeProof, expected), /acquisition browser profile differs/u);
});

test("equipped inventory refuses an ordinary receipt or a native command without sealed files", async () => {
  await assert.rejects(collectEquippedNativeEvidence({ standing: { profile: "portable" } }), /equipped-native/u);
  const standing = { profile: "equipped-native", runs: [] };
  await assert.rejects(collectEquippedNativeEvidence({ standing }), /omitted its terminal native Scrubber/u);
  standing.runs = [{ invocation: "video/native-scrubber", status: "completed", direct: { status: 0, signal: null } }];
  await assert.rejects(collectEquippedNativeEvidence({ standing, scriptSha256: "a".repeat(64) }),
    /another staged script/u);
});

test("standing proof binds actual capture bookends and direct result", async () => {
  const { proof } = fixture();
  const root = await mkdtemp(join(tmpdir(), "ocelli-f262-inventory-bookends-"));
  const { tree, binarySha256, servedAssetsSha256, artifactDigest, assets } = proof;
  const observed = { productIdentity: { schema: "f262-named-product-v1", tree, binarySha256, servedAssetsSha256 },
    binding: { artifactDigest }, assets };
  const bytes = JSON.stringify(observed);
  const hash = value => createHash("sha256").update(value).digest("hex");
  const receipt = { productProofs: { beforeSha256: hash(bytes), afterSha256: hash(bytes) },
    aggregate: { log: "gate.log", sha256: hash("ordinary child output"), direct: { status: 0, signal: null } } };
  try {
    await Promise.all([writeFile(join(root, "product-before.json"), bytes),
      writeFile(join(root, "product-after.json"), bytes),
      writeFile(join(root, "gate.log"), "ordinary child output"),
      writeFile(join(root, "gate.direct.json"), JSON.stringify(receipt.aggregate))]);
    await verifyStandingProducts(root, receipt, proof);
    await assert.rejects(verifyStandingProducts(root, receipt, { ...proof, binarySha256: "e".repeat(64) }),
      /standing product identity differs/u);
    await writeFile(join(root, "product-after.json"), bytes + "\n");
    await assert.rejects(verifyStandingProducts(root, receipt, proof), /sealed digest/u);
    await writeFile(join(root, "product-after.json"), bytes);
    await writeFile(join(root, "gate.direct.json"), JSON.stringify(
      { ...receipt.aggregate, direct: { status: 3, signal: null } }));
    await assert.rejects(verifyStandingProducts(root, receipt, proof), /did not complete directly/u);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("standing registration requires the exact registered scripts from the staged tree", async () => {
  const { proof } = fixture();
  const root = await mkdtemp(join(tmpdir(), "ocelli-f262-inventory-registration-"));
  const invocation = "mpr/default";
  const script = "examples/folder-viewer/tests/browser/mpr.mjs";
  const commands = [{ invocation, script, args: [], env: {}, kind: "browser-candidate" }];
  const readSource = name => name;
  const hash = value => createHash("sha256").update(value).digest("hex");
  const registration = { commands, tree: proof.tree, gateSha256: hash("bin/ocelli.sh"),
    checkerSha256: hash("examples/folder-viewer/tests/browser/workflow-commands.py"),
    scriptSha256: { [invocation]: hash(script) } };
  const bind = async record => {
    const bytes = JSON.stringify(record);
    await writeFile(join(root, "registration.json"), bytes);
    return { registrationSha256: hash(bytes) };
  };
  const expected = { tree: proof.tree, profile: "portable", readSource };
  try {
    const sealed = await bind(registration);
    await verifyStandingRegistration(root, sealed, commands, expected);
    await assert.rejects(verifyStandingRegistration(root, sealed, commands, { ...expected, profile: "equipped-native" }),
      /registration uses another profile/u);
    await assert.rejects(verifyStandingRegistration(root, sealed, [{ ...commands[0], args: ["--four"] }], expected),
      /command declarations differ/u);
    const otherScript = await bind({ ...registration, scriptSha256: { [invocation]: hash("other script") } });
    await assert.rejects(verifyStandingRegistration(root, otherScript, commands, expected), /registered script source differs/u);
    await assert.rejects(verifyStandingRegistration(root, sealed, commands, expected), /sealed digest/u);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
