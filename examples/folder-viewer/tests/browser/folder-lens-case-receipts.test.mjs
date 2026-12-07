import assert from "node:assert/strict";
import { Buffer } from "node:buffer";

import { test } from "node:test";
import { createHash, webcrypto } from "node:crypto";
import { runInNewContext } from "node:vm";
import { normalizeFolderLens, observeFolderLens } from "./folder-lens-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const clone = value => JSON.parse(JSON.stringify(value));

const invocation = "view-tools/folder-lens";
const before = { invocation, script: "examples/folder-viewer/tests/browser/view-tools.mjs",
  tree: "a".repeat(40), runId: "b".repeat(32), artifactDigest: "c".repeat(64), acquisitionDigest: "d".repeat(64),
  scriptSha256: "e".repeat(64), binarySha256: "f".repeat(64), servedAssetsSha256: "1".repeat(64) };
const source = { source: "folder", file: "v-00.dcm", series: "2.25.283201", sop: "2.25.283200.1", frame: 0,
  index: 0, cell: 0, fileSha256: "38bc1e320156c8083d8d250323b5bd0a1b29572350b8a922c0f40b9e6b063e08",
  held: "held-file-1", paint: 3, sourceExtent: [48, 32], scale: [1, 1], rotation: 0,
  flip: [false, false], marks: 0, draft: false, armed: false, pressed: "false", invert: false };
const gray = bytes => bytes.map(value => [value, value, value, 255]);
const forward = [141, 192, 243], reverse = [114, 63, 12];
const placed = { ...source, pressed: "true", stamp: "14.5|16.5|1", lens: { x: 14.5, y: 16.5, radius: 125, factor: 2 },
  sourcePixels: [[6, 16], [14, 16], [22, 16]], extent: [500, 500], css: ["250px", "250px"], dpr: 2,
  ownedCanvas2d: true, visible: true, picture: gray(forward), disc: gray(forward) };
const inverted = { ...placed, paint: 4, invert: true, stamp: "14.5|16.5|2", picture: gray(reverse), disc: gray(reverse) };
const preview = { held: source.held, frame: 0, extent: [48, 32], bytes: 1536 };
const packet = { name: "folder-acquired-lens-place-invert-remove", invocation,
  runId: before.runId, binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256,
  witness: {
    folderControl: { selector: "#source-folder", visible: true, enabled: true },
    control: { selector: "#toggle-lens", visible: true, enabled: true },
    ready: source, armed: { pressed: "true", armed: true }, placed, inverted,
    removed: { ...source, paint: 4, invert: true, hidden: true, picture: gray(reverse) },
    previews: [{ ...preview, invert: false, pixels: forward }, { ...preview, invert: true, pixels: reverse }],
  } };
const clean = { before, after: clone(before), status: 0, signal: null };
const line = row => receiptPrefix + JSON.stringify(row);
const run = (row = packet, state = clean) => normalizeFolderLens(line(row), state);

test("binds one actual subject to the supplemental Folder Lens action without any renderer tier", () => {
  const result = run();
  assert.equal(result.viewerEvidence.length, 1);
  assert.deepEqual(result.binding, before);
  const [row] = result.viewerEvidence;
  assert.deepEqual([row.source, row.control, row.providerScope, row.outcome],
    ["local", "#toggle-lens", "stack-ui-canvas", "observed"]);
  assert(!Object.hasOwn(row, "tier"));
  assert(!Object.hasOwn(row, "provider"));
});

test("refuses a fake Folder action, generated source, substituted bytes or reused held identity", () => {
  for (const [change, message] of [
    [row => { row.witness.folderControl.visible = false; }, /deep-equal/u],
    [row => { row.witness.placed.source = "synthetic"; }, /wrong acquired Folder identity/u],
    [row => { row.witness.inverted.frame = 1; }, /wrong acquired Folder identity/u],
    [row => { row.witness.placed.fileSha256 = "0".repeat(64); }, /held bytes differ/u],
    [row => { row.witness.inverted.held = "different"; }, /native file ID changed/u],
    [row => { row.witness.inverted.tier = "A"; }, /falsy/u],
  ]) {
    const row = clone(packet);
    change(row);
    assert.throws(() => run(row), message);
  }
});

test("refuses wrong physical backing, stale invert, stale pixels, incorrect native proof and retained lens", () => {
  for (const [change, message] of [
    [row => { row.witness.placed.dpr = 1; }, /backing or DPR/u],
    [row => { row.witness.placed.ownedCanvas2d = false; }, /backing or DPR/u],
    [row => { row.witness.inverted.paint = 3; }, /invert did not repaint/u],
    [row => { row.witness.inverted.stamp = placed.stamp; }, /lens backing did not repaint/u],
    [row => { row.witness.inverted.disc = placed.disc; }, /physical lens pixels/u],
    [row => { row.witness.placed.picture = inverted.picture; }, /painted Folder pixels/u],
    [row => { row.witness.previews[1].held = "different"; }, /missing exact held native/u],
    [row => { row.witness.removed.hidden = false; }, /visible lens stayed/u],
  ]) {
    const row = clone(packet);
    change(row);
    assert.throws(() => run(row), message);
  }
});

test("refuses artifact drift, ambiguous receipts and a nonzero direct outcome", () => {
  assert.throws(() => run(packet, { ...clean, status: 1 }), /exited before settlement/u);
  assert.throws(() => run(packet, { ...clean, after: { ...before, artifactDigest: "d".repeat(64) } }), /binding changed/u);
  assert.throws(() => run({ ...packet, servedAssetsSha256: "d".repeat(64) }), /Expected values/u);
  assert.throws(() => normalizeFolderLens(line(packet) + "\n" + line(packet), clean), /2 !== 1/u);
});


test("waits past absent and stale Invert snapshots, then hashes the File pinned with settled pixels", async () => {
  class CanvasContext {
    constructor(canvas) { this.canvas = canvas; }
    getImageData() { return { data: [114, 114, 114, 255] }; }
  }
  const bytes = Buffer.from("exact fixture bytes");
  const file = { name: "v-00.dcm", arrayBuffer: async () => bytes };
  const replacement = { name: "different.dcm", arrayBuffer: async () => Buffer.from("replacement") };
  const image = { file, frame: 0, info: { seriesUid: "2.25.283201", sopInstanceUid: "2.25.283200.1" } };
  const picture = { width: 48, height: 32, checkVisibility: () => true };
  const cell = {};
  const disc = { parentNode: cell, width: 500, height: 500, hidden: false, checkVisibility: () => true,
    dataset: { lensStamp: placed.stamp }, style: { width: "250px", height: "250px" },
    classList: { contains: () => true }, getContext: () => new CanvasContext(disc) };
  const viewport = { cell: 0, paintedImage: image, paintedRaster: true, viewContext: new CanvasContext(picture),
    dom: { cell, canvas: picture, lens: disc, ink: { querySelectorAll: () => [] } }, lens: placed.lens,
    cssScaleX: 1, cssScaleY: 1, paintedRevision: placed.paint, invert: true };
  let active = null, selected = null, settled, disposed = false;
  const globals = { activeViewport: () => active, currentImage: () => selected, remoteOwns: () => false,
    sourceMode: "folder", filePosts: new Map([[file, "held-file-1"], [replacement, "different"]]),
    document: { getElementById: () => ({ getAttribute: () => "true" }) },
    window: { CanvasRenderingContext2D: CanvasContext, devicePixelRatio: 2, crypto: webcrypto } };
  const page = {
    async waitForFunction(fn, argument) {
      const predicate = runInNewContext(`(${String(fn)})`, globals);
      const poll = () => {
        const value = predicate(argument);
        assert.equal(value?.then, undefined, "browser polling must never see a promise as a settled value");
        return value;
      };
      assert.equal(poll(), null, "absent viewport");
      active = viewport;
      assert.equal(poll(), null, "selected image is missing");
      selected = image;
      viewport.dom.lens = null;
      assert.equal(poll(), null, "Lens canvas temporarily unmounted");
      viewport.dom.lens = disc;
      assert.equal(poll(), null, "prior paint and Lens stamp still held");
      viewport.paintedRevision++;
      assert.equal(poll(), null, "prior Lens stamp still held");
      disc.dataset.lensStamp = inverted.stamp;
      settled = poll();
      assert(settled);
      assert.equal(settled.file, file);
      selected = { ...image, file: replacement };
      return {
        evaluate: fn => runInNewContext(`(${String(fn)})`, globals)(settled),
        dispose: () => { disposed = true; },
      };
    },
  };
  const sample = await observeFolderLens(page, "inverted", placed);
  assert.equal(sample.file, file.name);
  assert.equal(sample.fileSha256, createHash("sha256").update(bytes).digest("hex"));
  assert.equal(sample.stamp, inverted.stamp);
  assert.deepEqual(clone(sample.sourcePixels), placed.sourcePixels);
  assert(disposed);
  await assert.rejects(() => observeFolderLens(page, "removed", null), /missing preceding settled Lens sample/u);
});
