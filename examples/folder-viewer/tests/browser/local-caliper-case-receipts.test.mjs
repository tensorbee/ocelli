import assert from "node:assert/strict";
import { test } from "node:test";
import { normalizeLocalCaliper } from "./local-caliper-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const clone = value => JSON.parse(JSON.stringify(value));
const invocation = "waveform/default";
const before = { invocation, script: "examples/folder-viewer/tests/browser/waveform.mjs", dpr: 1,
  tree: "a".repeat(40), runId: "b".repeat(32), artifactDigest: "c".repeat(64), acquisitionDigest: "d".repeat(64),
  scriptSha256: "e".repeat(64), binarySha256: "f".repeat(64), servedAssetsSha256: "1".repeat(64), waveformSha256: "2".repeat(64) };
const owner = { source: "folder", cell: 0, file: "synthetic-caliper.dcm", frame: 0, index: 0,
  sop: "2.25.265004", series: "2.25.265005", held: "owned-ecg", load: 4, recordSamples: 1503,
  dpr: 1, amplitude: 0.5, same: [true, true, true], toolbarLocal: true,
  output: { visible: false, text: "" }, canvas: [668, 575], result: null, ruler: null };
const packet = { invocation, name: "local-ecg-held-record-caliper", runId: before.runId, binarySha256: before.binarySha256,
  servedAssetsSha256: before.servedAssetsSha256, waveformSha256: before.waveformSha256, witness: {
    control: { selector: '#ecg-controls button:text-is("Caliper")', visible: true, enabled: true },
    initial: owner, gesture: { ...owner, output: { visible: true, text: "1 s, 2 mV" },
      result: { channel: 0, deltaSeconds: 1, deltaValue: 2, unit: "mV" },
      ruler: { attached: true, extent: "0 0 668 575", stroke: "rgb(255, 255, 0)", points: [0, 57, 666, 462] } },
    resize: { ...owner, canvas: [748, 635] }, traces: [true, true, true], pressed: { armed: "true", cleared: "false" },
    native: { held: owner.held, status: 200, transport: "held", contentType: "application/octet-stream", magic: "WFM1",
      sha256: "3".repeat(64), header: { samples: 501, frequency: 500, interpretation: "SS", bits: 16,
        channels: [["I", "mV"], ["II", "mV"], ["III", "mV"]] },
      ordinates: Array.from({ length: 3 }, () => [0.5, -1.5, -1.5]) },
    recordRequests: [owner.held],
  } };
const direct = { before, after: clone(before), status: 0, signal: null };
const emit = row => receiptPrefix + JSON.stringify(row);
const run = (row = packet, state = direct) => normalizeLocalCaliper(emit(row), state);

test("local Caliper accepts only the exact held Folder recording with no hardware tier", () => {
  const { viewerEvidence } = run();
  assert.equal(viewerEvidence.length, 1);
  const [result] = viewerEvidence;
  assert.deepEqual([result.workflow, result.source, result.control, result.providerScope],
    ["ecg-readout-caliper", "local", '#ecg-controls button:text-is("Caliper")', "waveform-ui"]);
  assert(!Object.hasOwn(result, "tier") && !Object.hasOwn(result, "provider"));
});

test("local Caliper refuses substituted ownership, refetch, native values, stale output and missing visible ruler", () => {
  for (const [edit, want] of [
    [w => { w.gesture.source = "synthetic"; }, /wrong held local Caliper source/u],
    [w => { w.resize.held = "other"; }, /record changed during Caliper/u],
    [w => { w.gesture.same[1] = false; }, /changed the owner, recording or canvas/u],
    [w => { w.gesture.toolbarLocal = false; }, /falsy/u],
    [w => { w.recordRequests.push("owned-ecg"); }, /refetched or used a different recording/u],
    [w => { w.native.ordinates[0][0] = -1.5; }, /deep-equal/u],
    [w => { w.gesture.result.channel = 2; }, /deep-equal/u],
    [w => { w.gesture.output.visible = false; }, /deep-equal/u],
    [w => { w.gesture.ruler.attached = false; }, /not drawn on its own waveform/u],
    [w => { w.gesture.ruler.points[3] = 80; }, /cross-lane drag/u],
    [w => { w.resize.ruler = w.gesture.ruler; }, /did not clear the ruler/u],
    [w => { w.traces[1] = false; }, /did not physically repaint/u],
  ]) {
    const row = clone(packet);
    edit(row.witness);
    assert.throws(() => run(row), want);
  }
});

test("local Caliper binds direct completion and exact viewer, paint and acquisition identities", () => {
  assert.throws(() => run(packet, { ...direct, status: 1 }), /standing local waveform did not pass/u);
  assert.throws(() => run({ ...packet, waveformSha256: "4".repeat(64) }), /Expected values/u);
  assert.throws(() => run({ ...packet, tier: "C" }), /falsy/u);
  assert.throws(() => normalizeLocalCaliper(emit(packet) + "\n" + emit(packet), direct), /2 !== 1/u);
});
