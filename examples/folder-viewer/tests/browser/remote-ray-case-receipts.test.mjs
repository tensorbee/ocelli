import assert from "node:assert/strict";
import test from "node:test";
import { verifyRemoteRayWitness } from "./volume-ray-case-receipts.mjs";

function remoteFixture() {
  const owner = sameVolumeSource => ({ identity: ["2.25.25500", "2.25.25501", "2.25.25501.1", 0],
    ownership: [1, 2, 3], sameVolumeSource });
  const source = { viewport: 0, generation: 2, series: 3, residency: 4 };
  return {
    before: owner(false), held: owner(false), ray: owner(true), restored: owner(false),
    beforePixels: { fingerprint: 39, brightest: 81 }, heldPixels: { fingerprint: 39, brightest: 81 },
    restoredPixels: { fingerprint: 39, brightest: 81 },
    painted: { ...source, local: false, gpu: 1, extent: [512, 512], brightest: 140, fingerprint: 526,
      raw: { kind: "rayFacts", ok: true, viewport: 0, generation: 2, residencyId: 4, totalBricks: 2,
        residentBricks: 2, id: 5, workerNumber: 1 } },
    provider: { ...source, tier: "A" }, workers: 1, adapter: ["[gpucount] device ok fixture"],
  };
}

test("qualifies only an admitted remote ray that restores the original acquired pixels", () => {
  assert.deepEqual(verifyRemoteRayWitness(remoteFixture()), { tier: "A", provider: "webgpu" });
  const wrong = remoteFixture();
  wrong.restored.identity[3] = 1;
  assert.throws(() => verifyRemoteRayWitness(wrong), /instance or frame/);
  const pixel = remoteFixture();
  pixel.restoredPixels.brightest = 80;
  assert.throws(() => verifyRemoteRayWitness(pixel), /pixels did not return/);
});

test("requires a visible remote volume owned by the matching renderer", () => {
  const local = remoteFixture();
  local.painted.local = true;
  assert.throws(() => verifyRemoteRayWitness(local), /worker-owned volume/);
  const other = remoteFixture();
  other.provider.series += 1;
  assert.throws(() => verifyRemoteRayWitness(other), /another remote source/);
  const unwitnessed = remoteFixture();
  unwitnessed.adapter = [];
  assert.equal(verifyRemoteRayWitness(unwitnessed).tier, undefined);
});

test("requires the same acquired owner and stable held pixels before the physical ray", () => {
  const owner = remoteFixture();
  owner.held.ownership[2] += 1;
  assert.throws(() => verifyRemoteRayWitness(owner), /changed the acquired owner/);
  const source = remoteFixture();
  source.ray.sameVolumeSource = false;
  assert.throws(() => verifyRemoteRayWitness(source), /another volume source/);
  const pixels = remoteFixture();
  pixels.heldPixels.fingerprint += 1;
  assert.throws(() => verifyRemoteRayWitness(pixels), /pixels changed while the rest was held/);
});
