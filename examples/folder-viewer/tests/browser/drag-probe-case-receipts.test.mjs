/* global structuredClone */
import assert from "node:assert/strict";
import test from "node:test";
import { verifyDragProbe } from "./drag-probe-case-receipts.mjs";

const held = { source: "folder", name: "etdrs-l.dcm", sop: "2.25.283010", series: "2.25.283020",
  frame: 0, extent: [64, 48], load: 1, file: "held", visible: true, current: true, readout: false, marks: 0, ink: 0 };
const samples = [[30, 18, 40], [35, 30, 200]].map(([c, r, value]) => ({
  owner: { ...held, readout: true }, readout: `C ${c + 1}  R ${r + 1}  ${value} US`,
  native: { file: held.file, frame: "0", replyFrame: 0, status: 200, points: [c + 0.5, r + 0.5], unit: "US",
    point: { column: c + 1, row: r + 1, index_column: c, index_row: r, padding: false, value, text: `${value} US` } },
}));
const witness = { before: held, after: held, samples, control: { selector: "#tool-dragprobe", enabled: true, visible: true } };

test("Folder drag probe qualifies two native sample positions on the visible held image", () => {
  verifyDragProbe(witness);
});

for (const [label, mutate] of [
  ["a stale response lease", v => { v.samples[1].native.file = "another"; }],
  ["a response from the first drag point", v => { v.samples[1].native = v.samples[0].native; }],
  ["an invisible readout", v => { v.samples[0].owner.readout = false; }],
  ["a retained annotation", v => { v.after = { ...v.after, ink: 1 }; }],
]) {
  test(`Folder drag probe refuses ${label}`, () => {
    const changed = structuredClone(witness);
    mutate(changed);
    assert.throws(() => verifyDragProbe(changed));
  });
}
