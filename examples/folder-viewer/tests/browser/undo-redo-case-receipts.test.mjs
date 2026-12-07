/* global structuredClone */
import assert from "node:assert/strict";
import test from "node:test";
import { normalizeUndoRedo, undoControl, redoControl, eraseControl } from "./undo-redo-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const before = {
  tree: "1".repeat(40), runId: "2".repeat(32), invocation: "marks-history/default",
  script: "examples/folder-viewer/tests/browser/marks-history.mjs", scriptSha256: "3".repeat(64),
  acquisitionDigest: "4".repeat(64), artifactDigest: "5".repeat(64), binarySha256: "6".repeat(64),
  servedAssetsSha256: "7".repeat(64),
};
const direct = { before, after: { ...before }, status: 0, signal: null };
const owner = { source: "folder", cell: 0, file: "history.dcm", frame: 0, load: 3, fileSize: 8600, fileModified: 12345,
  noteKey: ["fixture/history.dcm", 8600, 12345, 0].join("\0"),
  study: "2.25.2860", series: "2.25.2862", sop: "2.25.2861", extent: [64, 64] };
const action = selector => ({ selector, visible: true, enabled: true });
const visibleStroke = coordinates => ({ coordinates, visible: true });
const line = end => ({ points: [[15, 20], [end, 37]], strokes: [
  visibleStroke([15, 20, end, 37]), visibleStroke([15, 20, end, 37]),
] });
const box = { points: [[41, 24], [52, 37]], strokes: [
  visibleStroke([41, 24, 11, 13]), visibleStroke([41, 24, 11, 13]),
] };
const state = (name, undo, redo, length, rect) => ({ name, undo, redo, length, rect, owner,
  groups: Number(Boolean(length)) + Number(Boolean(rect)), buttons: [undo > 0, redo > 0] });
const packet = {
  name: "folder-annotation-undo-redo-chronology", runId: before.runId, binarySha256: before.binarySha256,
  servedAssetsSha256: before.servedAssetsSha256, witness: {
    actions: [action(undoControl), action(redoControl)],
    states: [
      state("open", 0, 0, null, null), state("length", 1, 0, line(15), null), state("region", 2, 0, line(15), box),
      state("move", 3, 0, line(23), box), state("erase", 4, 0, line(23), null),
      state("undo-erase-key", 3, 1, line(23), box), state("undo-move-key", 2, 2, line(15), box),
      state("redo-move-key", 3, 1, line(23), box), state("undo-button", 2, 2, line(15), box),
      state("redo-button", 3, 1, line(23), box),
    ],
  },
};
const raw = row => receiptPrefix + JSON.stringify(row);
const normalize = (row = packet, result = direct) => normalizeUndoRedo(raw(row), result);

test("the same Folder owner and visible chronology qualify the scoped Undo/Redo observation", () => {
  const { viewerEvidence, scopedObservations: [caseRow] } = normalize();
  assert.deepEqual(viewerEvidence, []);
  assert.equal(caseRow.workflow, "annotation-undo-redo");
  assert.equal(caseRow.source, "local");
  assert.equal(caseRow.providerScope, "folder-annotation-svg");
  assert(!Object.hasOwn(caseRow, "tier") && !Object.hasOwn(caseRow, "provider"));
});

for (const [label, alter] of [
  ["Synthetic substitution", row => { row.witness.states[0].owner.source = "synthetic"; }],
  ["wrong frame", row => { row.witness.states[9].owner = { ...owner, frame: 1 }; }],
  ["different local file", row => { row.witness.states[4].owner = { ...owner, sop: "2.25.2869" }; }],
  ["replacement history", row => { row.witness.states[5].owner = { ...owner, load: 4 }; }],
  ["wrong backing file size", row => { row.witness.states[0].owner.fileSize = 8599; }],
  ["different history identity", row => { row.witness.states[6].owner = { ...owner, noteKey: ["fixture/history.dcm", 8600, 12346, 0].join("\0") }; }],
  ["invisible SVG stroke", row => { row.witness.states[7].length.strokes[1].visible = false; }],
  ["orphaned SVG stroke", row => { row.witness.states[3].rect.strokes.pop(); }],
  ["orphaned rectangle SVG after erase", row => { row.witness.states[4].groups = 2; }],
  ["erased rectangle remains", row => { row.witness.states[4].rect = structuredClone(box); }],
  ["stale redraw after Undo", row => { row.witness.states[8].length.strokes = line(23).strokes; }],
  ["wrong chronological entry", row => { row.witness.states[6].undo = 3; }],
  ["both handles moved", row => { row.witness.states[3].length.points[0][0] = 16; }],
  ["disabled Redo control", row => { row.witness.actions[1].enabled = false; }],
  ["swapped button ownership", row => { row.witness.actions.reverse(); }],
  ["changed apparatus", row => { row.binarySha256 = "9".repeat(64); }],
  ["invented graphics tier", row => { row.tier = "C"; }],
]) {
  test(`refuses ${label}`, () => {
    const row = structuredClone(packet);
    alter(row);
    assert.throws(() => normalize(row));
  });
}

test("requires a single raw case in an exact successful direct run", () => {
  assert.throws(() => normalizeUndoRedo(raw(packet) + "\n" + raw(packet), direct));
  assert.throws(() => normalizeUndoRedo("", direct));
  assert.throws(() => normalize(packet, { ...direct, status: 1 }));
  assert.throws(() => normalize(packet, { ...direct, after: { ...before, artifactDigest: "9".repeat(64) } }));
});

test("Folder Erase has its own enabled control and removal on the same held frame", () => {
  const row = { ...structuredClone(packet), eraser: action(eraseControl) };
  const { scopedObservations: [, erased] } = normalize(row);
  assert.equal(erased.workflow, "annotation-erase");
  assert.equal(erased.control, eraseControl);
  assert.equal(erased.routeWitness.history.states[4].rect, null);
  for (const wrong of [action(undoControl), { ...action(eraseControl), visible: false }]) {
    assert.throws(() => normalize({ ...row, eraser: wrong }));
  }
});
