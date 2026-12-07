import assert from "node:assert/strict";
import { test } from "node:test";
import { normalizeCorners } from "./acquisition-corners-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const clone = value => JSON.parse(JSON.stringify(value));
const invocation = "corners/default";
const before = { invocation, script: "examples/folder-viewer/tests/browser/corners.mjs",
  tree: "a".repeat(40), runId: "b".repeat(32), artifactDigest: "c".repeat(64), acquisitionDigest: "d".repeat(64),
  scriptSha256: "e".repeat(64), binarySha256: "f".repeat(64), servedAssetsSha256: "1".repeat(64) };
const control = { selector: "#toggle-corners", visible: true, enabled: true };
const enhanced = frame => ({ file: "b-enhanced.dcm", sop: "2.25.21312", series: "2.25.21302", frame, held: "enhanced-id" });
const classic = { file: "a-classic.dcm", sop: "2.25.21311", series: "2.25.21301", frame: 0, held: "classic-id" };
const mr = { file: "c-enhanced-mr.dcm", sop: "2.25.21313", series: "2.25.21303", frame: 0, held: "mr-id" };
const pixel = gray => [gray, gray, gray, 255];
const state = (painted, revision, gray, text, facts) => ({
  source: "folder", cell: 0, painted, selected: painted, revision, mainBusy: false, extent: [32, 32],
  rgba: pixel(gray), ownedCanvas2d: true, visible: true, hidden: [false, false, false, false], active: true, text, facts,
});
const frame0 = state(enhanced(0), 1, 102, "Thickness 2 mm", { frame: 0, thickness: 2 });
const frame2 = state(enhanced(2), 3, 153, "Image 3 / 4\nFrame 3 / 4\nThickness 4 mm", { frame: 2, thickness: 4 });
const frame3 = state(enhanced(3), 4, 179, "Image 4 / 4\nFrame 4 / 4\nThickness 5 mm", { frame: 3, thickness: 5 });
const toggle = (previous, selected) => {
  const restored = { ...previous, selected, mainBusy: true };
  const hidden = { ...restored, visible: false, hidden: [true, true, true, true], active: false, text: "" };
  return { hidden, restored, control };
};
const terminal = ({ held, frame }) => ({
  tuple: { path: "/preview", file: held, frame, plain: true },
  terminals: [{ kind: "completed", status: 200, headers: { "x-ocelli-file": held, "x-ocelli-frame": String(frame) } }],
});
const packet = { name: "acquired-corner-keeps-painted-frame-facts", invocation,
  runId: before.runId, binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256,
  witness: { frame0, frame2, frame3,
    classic: state(classic, 5, 87, "Thickness -12.5 mm\n120 kVp  200 mAs", null),
    mr: state(mr, 6, 255, "TR 500 ms  TE 30 ms", { frame: 0, repetition: 500, echo: 30 }),
    enhancedToggle: toggle(frame2, frame3.painted), classicToggle: toggle(frame3, classic),
    terminals: [terminal(frame3.painted), terminal(classic)] },
};
const clean = { before, after: clone(before), status: 0, signal: null };
const line = row => receiptPrefix + JSON.stringify(row);
const run = (row = packet, state = clean) => normalizeCorners(line(row), state);

test("accepts only the registered acquisition corners control, source and scoped native canvas proof", () => {
  const result = run();
  assert.equal(result.viewerEvidence.length, 1);
  assert.deepEqual(result.binding, before);
  const [row] = result.viewerEvidence;
  assert.deepEqual([row.source, row.control, row.providerScope, row.outcome],
    ["local", "#toggle-corners", "stack-ui-canvas", "observed"]);
  assert(!Object.hasOwn(row, "tier"));
  assert(!Object.hasOwn(row, "provider"));
});

test("rejects visibility, source, ownership, stale facts and wrong pixels", () => {
  for (const [edit, message] of [
    [w => { w.enhancedToggle.control.enabled = false; }, /actual visible Images Corners/u],
    [w => { w.enhancedToggle.hidden.hidden[0] = false; }, /did not hide and clear/u],
    [w => { w.classicToggle.restored.visible = false; }, /did not visibly reopen/u],
    [w => { w.enhancedToggle.restored.mainBusy = false; }, /replacement was not held/u],
    [w => { w.classicToggle.hidden.painted.held = "unowned"; }, /changed the held frame/u],
    [w => { w.enhancedToggle.hidden.revision++; }, /changed the held frame/u],
    [w => { w.enhancedToggle.restored.facts.thickness = 5; }, /changed the held frame/u],
    [w => { w.classic.painted.sop = "2.25.21312"; }, /wrong file, SOP, series or frame/u],
    [w => { w.frame3.revision = 3; }, /new corner text has no matching/u],
    [w => { w.frame3.rgba = pixel(153); }, /outlived physical frame/u],
    [w => { w.frame3.facts.thickness = 4; }, /enhanced frame facts are stale/u],
    [w => { w.mr.facts.echo = 500; }, /MR timing does not belong/u],
    [w => { w.terminals[1].terminals[0].headers["x-ocelli-file"] = "wrong"; }, /native held preview/u],
    [w => { w.tier = "C"; }, /does not identify a graphics tier/u],
  ]) {
    const row = clone(packet);
    edit(row.witness);
    assert.throws(() => run(row), message);
  }
});

test("rejects direct failure, receipt provenance drift and ambiguous packets", () => {
  assert.throws(() => run(packet, { ...clean, status: 1 }), /did not pass directly/u);
  assert.throws(() => run(packet, { ...clean, after: { ...before, artifactDigest: "2".repeat(64) } }), /binding changed/u);
  assert.throws(() => run({ ...packet, binarySha256: "2".repeat(64) }), /Expected values/u);
  assert.throws(() => normalizeCorners(line(packet) + "\n" + line(packet), clean), /2 !== 1/u);
});
