import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { etdrsCase, normalizeEtdrs } from "./etdrs-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const copy = value => JSON.parse(JSON.stringify(value));
const { invocation, script, case: name } = etdrsCase;
const before = { invocation, script, pilot: false, tree: "a".repeat(40), runId: "b".repeat(32),
  artifactDigest: "c".repeat(64), acquisitionDigest: "d".repeat(64), scriptSha256: "e".repeat(64),
  binarySha256: "f".repeat(64), servedAssetsSha256: "1".repeat(64) };
const attempt = { before, after: copy(before), status: 0, signal: null };
const centre = { x: 32, y: 24 };
const pointAt = (x, y) => ({ x: centre.x + x, y: centre.y + y });
const rings = [1, 3, 6].map(radius => {
  const points = Array.from({ length: 32 }, (_, index) => {
    const angle = index * Math.PI / 16;
    return pointAt(radius * Math.cos(angle), radius * Math.sin(angle));
  });
  return [...points, points[0]];
});
const spokes = [[1, 1], [-1, 1], [-1, -1], [1, -1]].map(([x, y]) =>
  [1, 6].map(radius => pointAt(x * radius * Math.SQRT1_2, y * radius * Math.SQRT1_2)));
const marks = [...rings, ...spokes];
const readouts = [
  { central: "C 33  R 25  central", outerSuperior: "C 33  R 20  outer superior", outside: "C 47  R 25  outside",
    side: "C 36  R 25  outer temporal" },
  { side: "C 36  R 25  outer nasal" },
  { side: "C 36  R 25  outer, no nasal or temporal name without Image Laterality or Laterality" },
];
const placement = { served: true, cases: {
  l: { grid: { centre, laterality: "L", marks }, readouts: readouts[0] },
  r: { grid: { centre, laterality: "R", marks }, readouts: readouts[1] },
  none: { grid: { centre, laterality: "", marks }, readouts: readouts[2] },
  detector: { said: "This image is uncalibrated or at the detector.", gridPlaced: false },
  anisotropic: { said: "The grid needs equal spacing, and this image is anisotropic.", gridPlaced: false },
} };
const cases = Object.fromEntries(["etdrs-l", "etdrs-60-r", "etdrs-no-side", "etdrs-detector", "etdrs-anisotropic"]
  .map((stem, index) => {
    const source = { name: stem + ".dcm", sop: "2.25.28301" + index, series: "2.25.28302" + index,
      frame: 0, cell: 0, mode: "folder", held: "owned-" + index, current: true };
    const points = index < 3
      ? marks.map(ring => ({ points: ring.map(point => [point.x, point.y].join(",")).join(" "), visible: true })) : [];
    return [["l", "r", "none", "detector", "anisotropic"][index], {
      before: { source, nodeCount: 0, points: [] }, after: { source, nodeCount: points.length, points },
      readouts: Object.fromEntries(Object.entries(readouts[index] || {}).map(([key, text]) => [key, { text, source, visible: true }])),
    }];
  }));
const completion = "the six new controls place their marks, the spline gestures work, the drag probe keeps nothing, the ETDRS grid refuses the anisotropic synthetic, places on the isotropic fixture with the reference's circles, spokes and readouts, refuses the detector and anisotropic fixtures, and the save names the angle's refusal";
const packet = { invocation, name, runId: before.runId, binarySha256: before.binarySha256,
  servedAssetsSha256: before.servedAssetsSha256, fullSummarySha256: createHash("sha256").update(completion).digest("hex"),
  witness: { control: { selector: "#tool-etdrs", visible: true, enabled: true }, cases, placement } };
const run = (record = packet, state = attempt, marker = completion) =>
  normalizeEtdrs(marker + "\n" + receiptPrefix + JSON.stringify(record), state);

test("the full Folder ETDRS run proves real SVG geometry, same-image readouts, and the named calibration refusals", () => {
  const result = run();
  assert.deepEqual(result.scopedObservations, []);
  assert.equal(result.viewerEvidence.length, 1);
  const receipt = result.viewerEvidence[0];
  assert.deepEqual([receipt.workflow, receipt.case, receipt.control, receipt.source, receipt.providerScope],
    ["roi-etdrs-grid", name, "#tool-etdrs", "local", "etdrs-ui-svg"]);
  assert(!Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider"));
});

test("ETDRS proof refuses wrong held sources, hidden or wrong SVG, changed side text and a grid on refusal", () => {
  for (const change of [
    w => { w.control.visible = false; },
    w => { w.cases.l.after.source.frame = 1; },
    w => { w.cases.l.after.points[0].visible = false; },
    w => { w.cases.l.after.points[1].points = "1,1 2,2"; },
    w => { w.cases.l.readouts.central.visible = false; },
    w => { w.cases.r.readouts.side.text = "C 36  R 25  outer temporal"; },
    w => { w.cases.r.readouts.side.source.held = "other"; },
    w => { w.cases.detector.after.nodeCount = 1; },
    w => { w.placement.cases.anisotropic.said = "Opened."; },
  ]) {
    const row = copy(packet);
    change(row.witness);
    assert.throws(() => run(row));
  }
  assert.throws(() => run(packet, attempt, ""), /missing unique completed standing/u);
  assert.throws(() => run(packet, { ...attempt, status: 1 }));
});
