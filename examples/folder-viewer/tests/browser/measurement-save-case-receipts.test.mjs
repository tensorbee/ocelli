import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { buildDocuments } from "../../src/mark-documents.mjs";
import { measurementSaveCase, normalizeMeasurementSave, readMeasurementSr } from "./measurement-save-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const copy = value => JSON.parse(JSON.stringify(value));
const { invocation, script, case: name } = measurementSaveCase;
const before = { invocation, script, pilot: false, tree: "a".repeat(40), runId: "b".repeat(32),
  artifactDigest: "c".repeat(64), acquisitionDigest: "d".repeat(64), scriptSha256: "e".repeat(64),
  binarySha256: "f".repeat(64), servedAssetsSha256: "1".repeat(64) };
const attempt = { before, after: copy(before), status: 0, signal: null };
const source = { source: "synthetic", cell: 0, name: "synthetic-0.dcm", frame: 0, frames: 1, study: "2.25.43000",
  series: "2.25.42000", sop: "2.25.41000", class: "1.2.840.10008.5.1.4.1.1.2" };
const sr = "1.2.840.10008.5.1.4.1.1.88.34";
const nameSr = "ocelli-marks-control.dcm";
const length = { type: "length", image: "synthetic-0.dcm:0", points: [{ x: 10.12, y: 60.25 }, { x: 50.5, y: 80.75 }] };
const values = length.points.flatMap(p => [Math.fround(p.x), Math.fround(p.y)]);
const loaded = { ...length, points: length.points.map(p => ({ x: Math.fround(p.x), y: Math.fround(p.y) })) };
const completion = "the marks and the key image were saved as two documents and came back on their image, and a dragged mark stayed inside it";
const packet = { invocation, name, runId: before.runId, binarySha256: before.binarySha256,
  servedAssetsSha256: before.servedAssetsSha256,
  fullSummarySha256: createHash("sha256").update(completion).digest("hex"),
  witness: {
    saveControl: { selector: "#save-marks", enabled: true, visible: true },
    loadMenuControl: { selector: "#documents summary", enabled: true, visible: true },
    loadControl: { selector: "#load-marks", enabled: true, visible: true }, chooserInput: "marks-file",
    sourceBefore: source, sourceReopened: source, sourceAfter: source, fresh: { marks: 0, keys: 0 },
    saved: "Saved 4 marks and 1 key image in 2 files.",
    loaded: "Read 2 documents: 4 marks and 1 key image placed. Key images from ocelli-key-images-control.dcm.", keys: 1,
    artifact: { name: nameSr, sha256: "2".repeat(64), study: source.study, class: sr, sop: "2.25.101", metaSop: "2.25.101",
      metaClass: sr, points: [{ values, sop: source.sop, class: source.class, frame: null }] },
    opened: [{ name: nameSr, sha256: "2".repeat(64) }, { name: "ocelli-key-images-control.dcm", sha256: "3".repeat(64) }],
    held: [length], restored: [loaded], ink: values, report: "2.25.101",
  },
};
const run = (row = packet, state = attempt, marker = completion) => normalizeMeasurementSave(
  marker + "\n" + receiptPrefix + JSON.stringify(row), state);

test("the actual mark document writer exposes the held length geometry to the independent Part 10 reader", async () => {
  const directory = await mkdtemp(join(tmpdir(), "ocelli-measurement-synthetic-control-"));
  try {
    const path = join(directory, nameSr);
    const result = buildDocuments({ entries: [{ image: { study: source.study, series: source.series,
      sopClass: source.class, sopInstance: source.sop, frame: 0, frames: 1, key: source.name },
    marks: [length], key: false }], predecessors: {}, contentDate: "20261108", contentTime: "093000" });
    assert.equal(result.documents.length, 1);
    await writeFile(path, result.documents[0].bytes);
    const actual = await readMeasurementSr(path);
    assert.equal(actual.class, sr);
    assert.equal(actual.study, source.study);
    assert.deepEqual(actual.points, [{ values, sop: source.sop, class: source.class, frame: null }]);
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});

test("full Save marks qualifies only the actual tierless same-study SR geometry on a fresh reopen", () => {
  const result = run();
  assert.deepEqual(result.scopedObservations, []);
  assert.equal(result.viewerEvidence.length, 1);
  const receipt = result.viewerEvidence[0];
  assert.deepEqual([receipt.workflow, receipt.case, receipt.control, receipt.source, receipt.providerScope],
    ["measurement-documents-save-reopen", name, "#save-marks", "local", "documents-ui"]);
  assert(!Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider"));
});

test("measurement reopen rejects wrong source, report bytes, persistent marks, invisible geometry and missing standing result", () => {
  for (const change of [
    w => { w.loadMenuControl.visible = false; },
    w => { w.loadControl.visible = false; },
    w => { w.chooserInput = "folder"; },
    w => { w.artifact.study = "2.25.9"; },
    w => { w.sourceReopened.sop = "2.25.41001"; },
    w => { w.fresh.marks = 1; },
    w => { w.artifact.metaSop = "2.25.8"; },
    w => { w.opened[0].sha256 = "4".repeat(64); },
    w => { w.artifact.points[0].sop = "2.25.41004"; },
    w => { w.restored[0].points[0].x += 1; },
    w => { w.ink[0] += 1; },
    w => { w.report = "2.25.7"; },
  ]) {
    const row = copy(packet);
    change(row.witness);
    assert.throws(() => run(row));
  }
  assert.throws(() => run(packet, attempt, ""), /missing unique completed standing/u);
  assert.throws(() => run(packet, { ...attempt, status: 1 }));
});

test("the visible reopen status names exactly the downloaded KOS selected in the fresh chooser", () => {
  for (const value of [
    "Read 2 documents: 4 marks and 1 key image placed.",
    "Read 2 documents: 4 marks and 1 key image placed. Key images from ocelli-key-images-other.dcm.",
    "Read 2 documents: 4 marks and 1 key image placed. Key images from ocelli-key-images-control.dcm, ocelli-key-images-other.dcm.",
  ]) {
    const row = copy(packet);
    row.witness.loaded = value;
    assert.throws(() => run(row), /status did not bind the exact downloaded key image selection/u);
  }
});
