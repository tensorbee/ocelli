import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { normalizeRemoteWindow } from "./remote-window-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const clone = value => JSON.parse(JSON.stringify(value));
const invocation = "remote-display/default";
const before = { invocation, script: "examples/folder-viewer/tests/browser/remote-display.mjs", pilot: false,
  tree: "a".repeat(40), runId: "b".repeat(32), artifactDigest: "c".repeat(64), acquisitionDigest: "d".repeat(64),
  scriptSha256: "e".repeat(64), binarySha256: "f".repeat(64), servedAssetsSha256: "1".repeat(64) };
const identity = ["2.25.202001", "2.25.202002", "2.25.202005"];
const frames = [[0, 40, 87], [1, 2000, 128], [0, 40, 87]].map(([frame, center, gray], index) => {
  const window = { center, width: 400, fn: "linear" };
  const extent = { width: 668, height: 575 };
  return {
    physical: { frame, frames: 2, window, parseCount: 1, counter: `${frame + 1} / 2 remote`,
      decodes: index === 0 ? [0] : [0, 1], ...extent, values: Array.from({ length: 4 }, () => [gray, gray, gray, 255]) },
    owner: { frame, cell: 0, sourceKind: 0, identity, spawn: 0, decode: 1, pairOwned: true, window,
      stamp: { generation: 1, intent: index + 2, frame, revision: index + 5, ...extent },
      scrub: { min: "0", max: "1", value: String(frame), enabled: true } },
    counters: { adapterRequests: 0, webglContextAttempts: 0 },
  };
});
const packet = { invocation, name: "dicomweb-window-policy-cold-0-1-resident-0", runId: before.runId,
  binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256, pilot: false,
  witness: { control: { selector: "#scrub", visible: true, enabled: true }, gestures: { endFocused: true, returnReleased: true }, frames,
    admissions: [{ method: "POST", status: 200, identity, multipart: true }],
    upstream: [{ method: "GET", path: "/dicom-web/studies/2.25.202001/series/2.25.202002/instances/2.25.202005" }] } };
const attempt = { before, after: clone(before), status: 0, signal: null };
const standingSummary = JSON.stringify({
  scope: "actual normal workers and WASM, CPU canvas single and multiframe controls",
  observations: [
    { case: "actual-native-preset-lung" }, { case: "actual-per-frame-physical-aspect-cold0-cold1-resident0" },
    { case: "actual-mono-WL-drag-and-invert" }, { case: "AC27-image-waveform-same-image-handback" },
    { case: "enhanced-CT-cold-0-cold-1-resident-0", frames: frames.map(row => row.physical) },
  ],
});
const summaryDigest = createHash("sha256").update(standingSummary).digest("hex");
const run = (row = packet, state = attempt, suffix = standingSummary) => normalizeRemoteWindow(
  receiptPrefix + JSON.stringify(row.pilot ? row : { fullSummarySha256: summaryDigest, ...row }) +
    (row.pilot ? "" : "\n" + suffix), state);


test("full standing qualification binds the actual CPU route and the named exact scrub case", () => {
  const { viewerEvidence, scopedObservations } = run();
  assert.equal(viewerEvidence.length, 1);
  assert.deepEqual(scopedObservations, []);
  const row = viewerEvidence[0];
  assert.deepEqual([row.workflow, row.source, row.control, row.tier, row.provider, row.forced],
    ["window-remote-frame-policy", "dicomweb", "#scrub", "C", "cpu", false]);
  assert.equal(row.acquisitionScope, "full-standing");
  assert.equal(row.fullSummarySha256, summaryDigest);
  assert.throws(() => run(packet, attempt, ""), /missing unique completed standing/u);
  assert.throws(() => run(packet, attempt, standingSummary + "\n" + standingSummary), /missing unique completed standing/u);
  assert.throws(() => run({ ...packet, fullSummarySha256: "0".repeat(64) }), /summary differs/u);
  const changed = standingSummary.replace("actual-mono-WL-drag-and-invert", "different-route");
  assert.throws(() => run({ ...packet, fullSummarySha256: createHash("sha256").update(changed).digest("hex") },
    attempt, changed), /missing standing outcome/u);
});

test("a focused pilot cannot be promoted to standing even when the same window pixels passed", () => {
  const pilot = { ...before, pilot: true };
  const { viewerEvidence, scopedObservations } = run({ ...packet, pilot: true }, { ...attempt, before: pilot, after: pilot });
  assert.deepEqual(viewerEvidence, []);
  assert.equal(scopedObservations[0].outcome, "scoped-canvas-observed");
  assert.throws(() => run({ ...packet, pilot: true }));
  assert.throws(() => run({ ...packet, pilot: true, fullSummarySha256: summaryDigest },
    { ...attempt, before: pilot, after: pilot }), /focused pilot cannot carry/u);
});

test("acceptance requires actual control, native route, current CPU owner, distinct paint and resident reuse", () => {
  for (const [change, reason] of [
    [w => { w.control.visible = false; }, /deep-equal/u],
    [w => { w.gestures.endFocused = false; }, /deep-equal/u],
    [w => { w.admissions[0].status = 404; }, /native DICOMweb admission/u],
    [w => { w.upstream = []; }, /actual instance retrieval/u],
    [w => { w.frames[1].owner.pairOwned = false; }, /deep-equal/u],
    [w => { w.frames[1].owner.scrub.value = "0"; }, /deep-equal/u],
    [w => { w.frames[1].counters.adapterRequests = 1; }, /deep-equal/u],
    [w => { w.frames[2].counters.webglContextAttempts = 1; }, /deep-equal/u],
    [w => { w.frames[2].physical.decodes.push(0); }, /resident return decoded again/u],
    [w => { w.frames[2].physical.values[0][0] = 128; }, /deep-equal/u],
    [w => { w.frames[2].owner.stamp.revision = 6; }, /older physical publication/u],
  ]) {
    const row = clone(packet);
    change(row.witness);
    assert.throws(() => run(row), reason);
  }
  assert.throws(() => run(packet, { ...attempt, status: 1 }));
  assert.throws(() => run(packet, { ...attempt, after: { ...before, artifactDigest: "2".repeat(64) } }), /binding changed/u);
});

const displayPacket = {
  ...packet,
  displayWitness: {
    control: { selector: "#remote-display", visible: true, enabled: true },
    staged: { identity, cell: 0, heldLocal: true, remoteAbsent: true, admittedBeforeClick: 1 },
    admissions: packet.witness.admissions,
    upstream: packet.witness.upstream,
    stageConsumed: true,
    first: frames[0],
  },
};

test("the native CPU Display observation qualifies the initial paint separately from later window operations", () => {
  const { viewerEvidence, scopedObservations } = run(displayPacket);
  assert.deepEqual(scopedObservations, []);
  assert.equal(viewerEvidence.length, 2);
  assert.deepEqual(viewerEvidence[0], run().viewerEvidence[0]);
  const display = viewerEvidence[1];
  assert.deepEqual([display.workflow, display.case, display.source, display.control, display.tier, display.provider, display.forced],
    ["remote-worker-display", "dicomweb-worker-first-enhanced-ct-frame", "dicomweb", "#remote-display", "C", "cpu", false]);
  assert.equal(display.acquisitionScope, "full-standing");
  assert.equal(display.fullSummarySha256, summaryDigest);
  assert.deepEqual(display.routeWitness, displayPacket.displayWitness);
  const pilot = { ...before, pilot: true };
  const pilotRows = run({ ...displayPacket, pilot: true }, { ...attempt, before: pilot, after: pilot });
  assert.deepEqual(pilotRows.viewerEvidence, []);
  assert.deepEqual(pilotRows.scopedObservations.map(row => row.outcome), ["scoped-canvas-observed", "scoped-canvas-observed"]);
});

test("Display requires the visible action, prior admission of the same instance, and fresh owned CPU frame zero", () => {
  for (const [change, reason] of [
    [w => { w.control.selector = "#scrub"; }, /visible DICOMweb Display/u],
    [w => { w.staged.remoteAbsent = false; }, /exact staged remote instance/u],
    [w => { w.staged.heldLocal = false; }, /held local canvas/u],
    [w => { w.staged.admittedBeforeClick = 2; }, /exact staged remote instance/u],
    [w => { w.staged.identity = [...identity.slice(0, 2), "2.25.202008"]; }, /exact staged remote instance/u],
    [w => { w.stageConsumed = false; }, /did not consume the staged instance/u],
    [w => { w.admissions[0].status = 503; }, /native DICOMweb admission/u],
    [w => { w.first = clone(frames[1]); }, /deep-equal/u],
    [w => { w.first.owner.pairOwned = false; }, /deep-equal/u],
    [w => { w.first.counters.adapterRequests = 1; }, /deep-equal/u],
    [w => { w.first.owner.stamp.revision += 1; }, /differs from the first accepted frame/u],
  ]) {
    const row = clone(displayPacket);
    change(row.displayWitness);
    assert.throws(() => run(row), reason);
  }
  assert.throws(() => run({ ...packet, displayWitness: null }));
});

const returnOwnerIdentity = [...identity.slice(0, 2), "2.25.202003"];
const heldLocal = { cell: 0, source: "synthetic", series: "held-series", index: 0, file: "synthetic-0.dcm",
  serial: 3, frame: 0, rotation: 90, flipH: true, flipV: true };
const localDraw = { local: heldLocal, remoteAbsent: true, width: 512, height: 512, pixelSha256: "5".repeat(64) };
const priorRemote = { width: 668, height: 575, values: [255, 191, 127, 0].map(gray => [gray, gray, gray, 255]) };
const returnSummaryObject = JSON.parse(standingSummary);
returnSummaryObject.observations.unshift({ uid: returnOwnerIdentity[2], hiddenCorners: true, ...priorRemote });
const returnSummary = JSON.stringify(returnSummaryObject);
const returnPacket = { ...displayPacket, fullSummarySha256: createHash("sha256").update(returnSummary).digest("hex"),
  returnToLocal: {
    control: { selector: "#remote-local", visible: true, enabled: true },
    before: localDraw, after: localDraw,
    remote: { local: heldLocal, physical: priorRemote, counters: { adapterRequests: 0, webglContextAttempts: 0 },
      owner: { identity: returnOwnerIdentity, kind: 0, spawn: 0, decode: 1, frame: 0, width: 668, height: 575,
        stamp: { generation: 1, intent: 2, frame: 0, revision: 1, width: 668, height: 575 } } },
  } };

test("full Show local qualifies the CPU-to-held-Synthetic handback alongside the existing two rows", () => {
  const { viewerEvidence, scopedObservations } = run(returnPacket, attempt, returnSummary);
  assert.deepEqual(scopedObservations, []);
  assert.deepEqual(viewerEvidence.map(row => row.workflow),
    ["window-remote-frame-policy", "remote-worker-display", "remote-return-local"]);
  assert.deepEqual(viewerEvidence.slice(0, 2).map(row => row.routeWitness), [packet.witness, displayPacket.displayWitness]);
  const handback = viewerEvidence[2];
  assert.deepEqual([handback.case, handback.control, handback.source, handback.tier, handback.provider, handback.forced],
    ["dicomweb-cpu-show-local-to-held-synthetic", "#remote-local", "dicomweb", "C", "cpu", false]);
  assert.equal(handback.fullSummarySha256, returnPacket.fullSummarySha256);
  assert.deepEqual(handback.routeWitness, returnPacket.returnToLocal);
  assert.equal(run(displayPacket).viewerEvidence.length, 2);
  const pilot = { ...before, pilot: true };
  const pilotPacket = { ...returnPacket, pilot: true };
  delete pilotPacket.fullSummarySha256;
  assert.throws(() => run(pilotPacket, { ...attempt, before: pilot, after: pilot }), /pilot did not exercise Show local/u);
});

test("Show local refuses changed held identity, any GPU attempt, changed pixels and missing standing remote paint", () => {
  for (const [change, reason] of [
    [w => { w.control.selector = "#remote-display"; }, /missing visible DICOMweb Show local/u],
    [w => { w.remote.local.serial += 1; }, /did not hold the same synthetic frame/u],
    [w => { w.before.local.source = "folder"; }, /deep-equal/u],
    [w => { w.after.pixelSha256 = "6".repeat(64); }, /did not restore the original visible synthetic canvas/u],
    [w => { w.after.remoteAbsent = false; }, /did not restore the original visible synthetic canvas/u],
    [w => { w.after.width -= 1; }, /did not restore the original visible synthetic canvas/u],
    [w => { w.remote.counters.webglContextAttempts = 1; }, /deep-equal/u],
    [w => { w.remote.owner.identity = identity; }, /deep-equal/u],
    [w => { w.remote.owner.stamp.generation = 0; }],
    [w => { w.remote.physical.values[1][1] = 0; }, /deep-equal/u],
  ]) {
    const row = clone(returnPacket);
    change(row.returnToLocal);
    assert.throws(() => run(row, attempt, returnSummary), reason);
  }
  assert.throws(() => run({ ...returnPacket, fullSummarySha256: summaryDigest }), /missing normal single-frame publication/u);
});
