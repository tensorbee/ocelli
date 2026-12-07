import assert from "node:assert/strict";
import { test } from "node:test";
import { runInNewContext } from "node:vm";
import { normalizeFolderSculpt, observeSculptMeasure, observeSculptState, sculptControl, verifyFolderSculpt } from "./folder-sculpt-case-receipts.mjs";

function sample() {
  const owner = { source: "folder", cell: 0, file: "history.dcm", frame: 0, load: 2, fileSize: 9000,
    fileModified: 12345, held: "id-123", key: ["folder/history.dcm", "9000", "12345", "0"].join("\0"),
    study: "2.25.2860", series: "2.25.2862", sop: "2.25.2861", extent: [64, 64] };
  const state = (top, history, revision) => {
    const points = [[24, top], [36, 24], [36, 36], [24, 36]];
    const vertices = points.map(point => point.join(",")).join(" ");
    return { owner: { ...owner }, tracking: "2.25.1", groups: 1, points, history, revision, measured: true,
      strokes: [{ vertices, visible: true }, { vertices, visible: true }] };
  };
  const raster = () => ({ size: [64, 64], samples: Array.from({ length: 5 }, () => [128, 128, 128, 255]) });
  return { before: state(24, [1, 0], 1), pushed: state(23, [2, 0], 2),
    undone: state(24, [1, 1], 3), redone: state(23, [2, 0], 4), rasterBefore: raster(), rasterAfter: raster(),
    action: { selector: sculptControl, enabled: true, visible: true },
    folderAction: { selector: "#source-folder", enabled: true, visible: true },
    measure: { sameOrigin: true, method: "POST", path: "/measure", status: 200, held: owner.held,
      frame: "0", shape: "freeform", vertices: state(23, [2, 0], 2).strokes[0].vertices } };
}

test("qualifies changed visible polygons on one held Folder picture", () => {
  verifyFolderSculpt(sample());
  for (const mutate of [
    w => { w.pushed = w.before; },
    w => { w.pushed.owner.load = 99; },
    w => { w.pushed.owner.key += "wrong"; },
    w => { w.pushed.tracking = "2.25.4"; },
    w => { w.pushed.strokes[0].vertices = w.before.strokes[0].vertices; },
    w => { w.pushed.strokes[1].visible = false; },
    w => { w.pushed.measured = false; },
    w => { w.measure.status = 409; },
    w => { w.measure.sameOrigin = false; },
    w => { w.measure.held = "different-file"; },
    w => { w.measure.frame = "1"; },
    w => { w.measure.shape = "rectangle"; },
    w => { w.measure.vertices = w.before.strokes[0].vertices; },
    w => { w.rasterAfter.samples[4][0] = 0; },
  ]) {
    const witness = sample();
    mutate(witness);
    assert.throws(() => verifyFolderSculpt(witness));
  }
});

test("checks the one-entry exact undo and redo", () => {
  for (const mutate of [
    w => { w.undone = w.pushed; },
    w => { w.redone = w.undone; },
    w => { w.undone.history = [0, 2]; },
  ]) {
    const witness = sample();
    mutate(witness);
    assert.throws(() => verifyFolderSculpt(witness));
  }
});

test("one direct matching standing receipt carries no raster provider or tier", () => {
  const before = { invocation: "marks-history/default", script: "examples/folder-viewer/tests/browser/marks-history.mjs",
    tree: "a".repeat(40), runId: "b".repeat(32),
    ...Object.fromEntries(["artifactDigest", "acquisitionDigest", "binarySha256", "scriptSha256", "servedAssetsSha256"]
      .map(key => [key, "1".repeat(64)])) };
  const event = { ...before, name: "folder-contour-sculpt-history", witness: sample() };
  const ctx = { before, after: before, status: 0, signal: null };
  const line = raw => "F262_FOLDER_SCULPT " + JSON.stringify(raw);
  const result = normalizeFolderSculpt(line(event), ctx);
  assert.deepEqual(result.scopedObservations, []);
  assert.equal(result.viewerEvidence.length, 1);
  assert.equal(result.viewerEvidence[0].tier, undefined);
  assert.equal(result.viewerEvidence[0].providerScope, "folder-annotation-svg");
  for (const bad of [line({ ...event, tier: "C" }), line({ ...event, runId: "c".repeat(32) }), "", line(event) + "\n" + line(event)]) {
    assert.throws(() => normalizeFolderSculpt(bad, ctx));
  }
  assert.throws(() => normalizeFolderSculpt(line(event), { ...ctx, status: 1 }));
  assert.throws(() => normalizeFolderSculpt(line(event), { ...ctx, after: { ...before, scriptSha256: "2".repeat(64) } }));
});

test("reads the actual successful measure request owner and geometry", () => {
  const expected = sample().measure;
  const request = { method: () => "POST", postData: () => expected.vertices,
    headers: () => ({ "x-ocelli-file": expected.held, "x-ocelli-frame": "0", "x-ocelli-shape": "freeform" }) };
  const response = { request: () => request, url: () => "http://127.0.0.1:7444/measure", status: () => 200 };
  assert.deepEqual(observeSculptMeasure(response, "http://127.0.0.1:7444/"), expected);
  assert.equal(observeSculptMeasure(response, "http://127.0.0.1:7445/").sameOrigin, false);
});

async function inspectStroke(edit = () => {}) {
  const { owner, points, tracking, revision } = sample().before;
  const vertices = points.map(point => point.join(",")).join(" ");
  const style = { display: "inline", opacity: "1", visibility: "visible",
    stroke: "rgb(255, 0, 0)", strokeOpacity: "1", strokeWidth: "2px" };
  const ink = { style: { ...style }, parentElement: null, checkVisibility: () => true,
    querySelector: () => group, querySelectorAll: () => [group] };
  const group = { style: { ...style }, parentNode: ink, parentElement: ink, querySelectorAll: () => polygons };
  const polygons = Array.from({ length: 3 }, () =>
    ({ style: { ...style }, parentElement: group, getAttribute: () => vertices }));
  const image = { file: { name: owner.file, size: owner.fileSize, lastModified: owner.fileModified }, frame: 0,
    info: { studyUid: owner.study, seriesUid: owner.series, sopInstanceUid: owner.sop } };
  const vp = { cell: 0, paintedImage: image, paintedRaster: true, loadToken: owner.load,
    dom: { canvas: { width: 64, height: 64, checkVisibility: () => true }, ink } };
  const note = { type: "contour", id: 1, tracking, revision, result: {}, points: points.map(([x, y]) => ({ x, y })) };
  const context = { fillStyle: null, clearRect() {}, fillRect() {}, getImageData() {
    return { data: [255, 0, 0, ["transparent", "rgba(255, 0, 0, 0)"].includes(this.fillStyle) ? 0 : 255] };
  } };
  edit(polygons[0].style, group.style);
  const page = { evaluate(callback) {
    return runInNewContext(`(${callback})()`, {
      activeViewport: () => vp, displayedImage: () => image, sourceMode: "folder", remoteOwns: () => false,
      noteKey: () => owner.key, notes: new Map([[owner.key, [note]]]), filePosts: new Map([[image.file, owner.held]]),
      annState: { undo: [{}], redo: [] }, window: { getComputedStyle: node => node.style },
      document: { createElement: () => ({ getContext: () => context }) },
    });
  } };
  const observed = JSON.parse(JSON.stringify(await observeSculptState(page)));
  return observed.strokes.map(stroke => stroke.visible);
}

test("checks physical SVG paint, including opacity inherited through the painted group", async () => {
  assert.deepEqual(await inspectStroke(), [true, true]);
  assert.deepEqual(await inspectStroke(stroke => { stroke.stroke = "rgba(255, 0, 0, 0)"; }), [false, true]);
  assert.deepEqual(await inspectStroke(stroke => { stroke.strokeOpacity = "0"; }), [false, true]);
  assert.deepEqual(await inspectStroke(stroke => { stroke.visibility = "hidden"; }), [false, true]);
  assert.deepEqual(await inspectStroke((_, group) => { group.opacity = "0"; }), [false, false]);
  assert.deepEqual(await inspectStroke((_, group) => { group.display = "none"; }), [false, false]);
});
