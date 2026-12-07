import assert from "node:assert/strict";
import { test } from "node:test";
import { normalizeRemoteMask } from "./remote-mask-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

function fixture(kind) {
  const overlay = kind === "overlay";
  const invocation = overlay ? "worker/default" : "remote-display/default";
  const before = { invocation, script: "examples/folder-viewer/tests/browser/" + invocation.split("/")[0] + ".mjs",
    tree: "a".repeat(40), runId: "b".repeat(32), binarySha256: "c".repeat(64), servedAssetsSha256: "d".repeat(64),
    scriptSha256: "e".repeat(64), artifactDigest: "f".repeat(64), acquisitionDigest: "1".repeat(64) };
  const direct = { before, after: { ...before }, status: 0, signal: null };
  const identity = overlay ? ["2.25.203001", "2.25.203002", "2.25.203005"] : ["2.25.202001", "2.25.202002", "2.25.202110"];
  const input = overlay ? [
    [0, true, false, [255, 64, 128, 255]],
    [0, false, false, [0, 64, 128, 255]],
    [1, false, false, [0, 64, 128, 255]],
    [0, false, false, [0, 64, 128, 255]],
    [0, true, false, [255, 64, 128, 255]],
  ] : [
    [0, true, true, [128, 191, 127, 0]],
    [0, true, false, [128, 64, 128, 255]],
    [0, true, true, [128, 191, 127, 0]],
    [0, false, true, [255, 191, 127, 0]],
    [0, true, true, [128, 191, 127, 0]],
  ];
  const witness = {
    admissions: [{ identity, status: 200, multipart: true }],
    retrieved: [{ method: "GET", path: `/dicom-web/studies/${identity[0]}/series/${identity[1]}/instances/${identity[2]}` }],
    paints: input.map(([frame, mask, inverse, grey], i) => ({ identity: [...identity], grid: overlay ? [64, 64] : [4, 1],
      frames: overlay ? 3 : 1, sourceKind: 0, viewport: 0, frame, mask, inverse, visible: true, pairOwned: true, unarmed: true,
      extent: [600, 400], spawn: 2, render: 8, decode: 6, revision: 1 + i, intent: overlay ? [4, 4, 5, 6, 6][i] : 7,
      rgba: grey.map(byte => [byte, byte, byte, 255]), counters: { adapterRequests: 0, webglContextAttempts: 0 } })),
  };
  const packet = { ...before,
    name: overlay ? "dicomweb-overlay-resident-and-fresh-toggle" : "dicomweb-shutter-toggle-and-invert",
    control: { selector: "#toggle-overlays", visible: true, enabled: true }, witness };
  return { direct, packet };
}

test("registered remote overlay and remote shutter establish only their own DICOMweb CPU paint", () => {
  for (const [kind, workflow] of [["overlay", "dicom-overlay-planes"], ["shutter", "dicom-display-shutter"]]) {
    const { packet, direct } = fixture(kind);
    const result = normalizeRemoteMask(receiptPrefix + JSON.stringify(packet), direct);
    assert.deepEqual(result.scopedObservations, []);
    const [row] = result.viewerEvidence;
    assert.deepEqual([row.workflow, row.source, row.tier, row.provider, row.invocation],
      [workflow, "dicomweb", "C", "cpu", direct.before.invocation]);
  }
});

test("remote mask phases require actual retrieved object, held pair, zero GPU and exact new pixels", () => {
  for (const [kind, change, error] of [
    ["overlay", p => { p.witness.admissions[0].status = 404; }, /native admission/],
    ["shutter", p => { p.witness.retrieved[0].path += "0"; }, /actual retrieval/],
    ["overlay", p => { p.witness.paints[2].intent = 4; }, /new intent/],
    ["overlay", p => { p.witness.paints[1].revision = 1; }, /new canvas revision/],
    ["overlay", p => { p.witness.paints[4].decode++; }, /left its held/],
    ["shutter", p => { p.witness.paints[4].counters.adapterRequests++; }, /not the observed CPU/],
    ["shutter", p => { p.witness.paints[1].rgba[0][0] = 0; }, /canvas mask bytes differ/],
    ["shutter", p => { p.witness.paints[3].mask = true; }, /wrong settled frame or mask/],
    ["shutter", p => { p.control.enabled = false; }, /public remote mask action/],
    ["overlay", p => { p.witness.paints[2].unarmed = false; }, /missing unarmed visible/],
  ]) {
    const { packet, direct } = fixture(kind);
    change(packet);
    assert.throws(() => normalizeRemoteMask(receiptPrefix + JSON.stringify(packet), direct), error);
  }
});

test("wrong entry point, changed binding and interrupted suite never qualify", () => {
  const { packet, direct } = fixture("overlay");
  const line = receiptPrefix + JSON.stringify(packet);
  assert.throws(() => normalizeRemoteMask(line, fixture("shutter").direct), /one exact remote mask case/);
  assert.throws(() => normalizeRemoteMask(line, { ...direct, after: { ...direct.after, runId: "0".repeat(32) } }),
    /binding changed/);
  assert.throws(() => normalizeRemoteMask(line, { ...direct, signal: "SIGTERM" }), /interrupted/);
});
