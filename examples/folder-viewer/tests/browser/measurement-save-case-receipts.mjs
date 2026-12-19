/* global noteKey, sourceMode */
import { viewerAction } from "./viewer-tool.mjs";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { basename } from "node:path";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const measurementSaveCase = Object.freeze({
  workflow: "measurement-documents-save-reopen", invocation: "marks/default",
  script: "examples/folder-viewer/tests/browser/marks.mjs", case: "synthetic-held-sr-save-and-reopen-length",
  control: "#save-marks", source: "local", providerScope: "documents-ui",
});
const ct = "1.2.840.10008.5.1.4.1.1.2";
const sr = "1.2.840.10008.5.1.4.1.1.88.34";
const digest = /^[0-9a-f]{64}$/u;
const nonce = /^[0-9a-f]{32}$/u;
const uid = /^[0-9]+(?:\.[0-9]+)+$/u;
const saveStatus = "Saved 4 marks and 1 key image in 2 files.";
const loadStatus = "Read 2 documents: 4 marks and 1 key image placed.";
const completion = "the marks and the key image were saved as two documents and came back on their image, and a dragged mark stayed inside it";
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const list = value => Array.isArray(value) ? value : value ? [value] : [];

function coordinateItems(item) {
  return [item, ...list(item.ContentSequence).flatMap(coordinateItems)].filter(child =>
    child.ValueType === "SCOORD" && child.GraphicType === "POLYLINE" && child.GraphicData?.length === 4);
}

export async function readMeasurementSr(path) {
  const bytes = await readFile(path);
  const { default: dcmjs } = await import("dcmjs");
  const { DicomMessage, DicomMetaDictionary } = dcmjs.data;
  const { dict, meta } = DicomMessage.readFile(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength));
  const dataset = DicomMetaDictionary.naturalizeDataset(dict);
  const points = coordinateItems(dataset).map(geometry => {
    const sources = list(geometry.ContentSequence).filter(item =>
      item.ValueType === "IMAGE" && item.RelationshipType === "SELECTED FROM");
    const [ref] = list(sources[0]?.ReferencedSOPSequence);
    assert.equal(sources.length, 1, "the stored length must name its source image");
    assert.equal(list(sources[0].ReferencedSOPSequence).length, 1);
    return { values: geometry.GraphicData, sop: ref.ReferencedSOPInstanceUID, class: ref.ReferencedSOPClassUID,
      frame: ref.ReferencedFrameNumber ?? null };
  });
  return { name: basename(path), sha256: hash(bytes), study: dataset.StudyInstanceUID, class: dataset.SOPClassUID,
    sop: dataset.SOPInstanceUID, metaSop: meta["00020003"].Value[0], metaClass: meta["00020002"].Value[0], points };
}

async function fixtureImage(page) {
  const result = await page.waitForFunction(() => {
    const vp = activeViewport(), image = vp && currentImage(vp);
    if (!image || image !== vp.paintedImage) return null;
    return { source: sourceMode, cell: vp.cell, name: image.file.name, frame: image.frame, frames: image.reported,
      study: image.info.studyUid, series: image.info.seriesUid, sop: image.info.sopInstanceUid, class: image.info.sopClassUid };
  }, null, { timeout: 15000 });
  try { return await result.jsonValue(); } finally { await result.dispose(); }
}

function lineCoordinates(marks) {
  const values = marks.flatMap(mark => mark.points.flatMap(point => [point.x, point.y]));
  assert.equal(marks.length, 1, "the standing fixture must draw one length");
  assert(values.length === 4 && values.every(value => Number.isFinite(value) && value >= 0 && value <= 128) &&
    (values[0] !== values[2] || values[1] !== values[3]), "missing nondegenerate measured geometry");
  return values;
}

export function verifyMeasurementSave(witness) {
  assert.deepEqual(witness.saveControl, { selector: measurementSaveCase.control, enabled: true, visible: true });
  assert.deepEqual(witness.loadMenuControl, { selector: "#documents summary", enabled: true, visible: true });
  assert.deepEqual(witness.loadControl, { selector: "#load-marks", enabled: true, visible: true });
  assert.equal(witness.chooserInput, "marks-file", "Load document did not open the viewer's mark file chooser");
  const { sourceBefore, sourceReopened, sourceAfter, fresh, artifact, opened, held, restored, ink, report } = witness;
  const filename = /^synthetic-([0-9]+)\.dcm$/u.exec(sourceBefore.name);
  assert(filename, "the held source must be the built-in Synthetic study");
  assert.deepEqual(sourceBefore, { source: "synthetic", cell: 0, name: filename[0], frame: 0, frames: 1,
    study: "2.25.43000", series: "2.25.42000", sop: "2.25.41" + filename[1].padStart(3, "0"), class: ct });
  assert.deepEqual([sourceReopened, sourceAfter], [sourceBefore, sourceBefore], "the fresh report placed on a different image");
  assert.deepEqual(fresh, { marks: 0, keys: 0 }, "reopen must start with an empty annotation state");
  assert.deepEqual([witness.saved, witness.keys], [saveStatus, 1]);
  assert.match(artifact.name, /^ocelli-marks-[^/]+\.dcm$/u);
  assert.match(artifact.sha256, digest);
  assert.match(artifact.sop, uid);
  assert.deepEqual([artifact.class, artifact.metaClass, artifact.study, artifact.metaSop, report],
    [sr, sr, sourceBefore.study, artifact.sop, artifact.sop]);
  assert.deepEqual(opened.filter(file => file.name === artifact.name), [{ name: artifact.name, sha256: artifact.sha256 }],
    "the newly loaded report differs from the real download");
  assert.equal(opened.length, 2);
  assert(opened.every(file => digest.test(file.sha256)));
  const keyFiles = opened.filter(file => /^ocelli-key-images-[^/]+\.dcm$/u.test(file.name));
  assert.equal(keyFiles.length, 1, "expected exactly one downloaded key image selection");
  assert.equal(witness.loaded, `${loadStatus} Key images from ${keyFiles[0].name}.`,
    "the reopen status did not bind the exact downloaded key image selection");
  const expected = lineCoordinates(held).map(Math.fround);
  assert.deepEqual(lineCoordinates(restored), expected, "the held length was not restored at the same coordinates");
  assert.deepEqual(ink, expected, "the loaded length did not paint those endpoints in the visible SVG");
  assert(artifact.points.some(geometry => geometry.sop === sourceBefore.sop && geometry.class === ct &&
    geometry.frame === null && geometry.values.length === expected.length &&
    geometry.values.every((value, index) => value === expected[index])), "the downloaded SR lacks the held length SCOORD");
  for (const mark of [...held, ...restored]) assert.equal(mark.image, sourceBefore.name + ":0");
}

export async function createMeasurementSaveReceipt({ runId, viewerUrl, binary, assets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const binarySha256 = hash(await readFile(binary));
  const witness = {};
  return {
    async reach(page, held) {
      witness.saveControl = await observeImagesControl(page, viewerUrl, page, measurementSaveCase.control);
      witness.sourceBefore = await fixtureImage(page);
      witness.held = held.filter(mark => mark.type === "length");
    },
    async reopen(page, paths, saved) {
      witness.saved = saved;
      witness.sourceReopened = await fixtureImage(page);
      witness.fresh = await page.evaluate(() =>
        ({ keys: keyImages.size, marks: [...notes.values()].reduce((n, list) => n + list.length, 0) }));
      const reports = paths.filter(path => basename(path).startsWith("ocelli-marks-"));
      assert.equal(reports.length, 1);
      witness.artifact = await readMeasurementSr(reports[0]);
      witness.loadMenuControl = await observeImagesControl(page, viewerUrl, page, "#documents summary");
      await viewerAction(page.locator("#documents summary"), "click");
      witness.loadControl = await observeImagesControl(page, viewerUrl, page, "#load-marks");
      const [chooser] = await Promise.all([page.waitForEvent("filechooser"), viewerAction(page.locator("#load-marks"), "click")]);
      witness.chooserInput = await chooser.element().getAttribute("id");
      await chooser.setFiles(paths);
      witness.opened = await Promise.all(paths.map(async path => ({ name: basename(path), sha256: hash(await readFile(path)) })));
    },
    async settle(page, loaded, status, keys) {
      witness.sourceAfter = await fixtureImage(page);
      witness.restored = loaded.filter(mark => mark.type === "length");
      const visual = await page.waitForFunction(() => {
        const vp = activeViewport(), image = currentImage(vp);
        const length = image && notes.get(noteKey(image))?.find(mark => mark.type === "length");
        const line = length && vp.dom.ink.querySelector(`g[data-id="${length.id}"] line[data-shape]`);
        if (!line || !vp.dom.ink.checkVisibility() || window.getComputedStyle(line).visibility !== "visible") return false;
        const bounds = line.getBoundingClientRect();
        if (bounds.width <= 0 || bounds.height <= 0) return false;
        return { report: length.report, ink: ["x1", "y1", "x2", "y2"].map(name => Number(line.getAttribute(name))) };
      }, null, { timeout: 15000 });
      try { Object.assign(witness, await visual.jsonValue()); } finally { await visual.dispose(); }
      Object.assign(witness, { loaded: status, keys });
      verifyMeasurementSave(witness);
    },
    async finish() {
      verifyMeasurementSave(witness);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      assert.equal(hash(await readFile(binary)), binarySha256);
      const { invocation, case: name } = measurementSaveCase;
      return receiptPrefix + JSON.stringify({ invocation, name, runId, servedAssetsSha256, binarySha256, witness,
        fullSummarySha256: hash(completion) });
    },
  };
}

export function normalizeMeasurementSave(stdout, { before, after, status, signal }) {
  assert.deepEqual([status, signal], [0, null]);
  assert.deepEqual(after, before, "measurement save binding changed");
  const { workflow, invocation, script, case: name, source, control, providerScope } = measurementSaveCase;
  assert.deepEqual([before.invocation, before.script, before.pilot], [invocation, script, false]);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const lines = stdout.split(/\r?\n/u);
  const rows = lines.filter(line => line.startsWith(receiptPrefix));
  assert.equal(rows.length, 1);
  assert(lines.indexOf(completion) >= 0 && lines.indexOf(completion) < lines.indexOf(rows[0]) &&
    lines.indexOf(completion) === lines.lastIndexOf(completion), "missing unique completed standing Save and reopen result");
  const record = JSON.parse(rows[0].slice(receiptPrefix.length));
  assert.deepEqual([record.invocation, record.name, record.fullSummarySha256], [invocation, name, hash(completion)]);
  for (const key of ["runId", "binarySha256", "servedAssetsSha256"]) assert.equal(record[key], before[key]);
  verifyMeasurementSave(record.witness);
  return { binding: before, viewerEvidence: [{ workflow, invocation, case: name, control, source, providerScope,
    tree: before.tree, artifactDigest: before.artifactDigest, exit: status, visible: true, enabled: true,
    settled: true, forced: false, outcome: "observed", acquisitionScope: "full-standing",
    fullSummarySha256: record.fullSummarySha256, routeWitness: record.witness }], scopedObservations: [] };
}
