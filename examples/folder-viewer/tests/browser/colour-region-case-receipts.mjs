/* global mprCell, sourceMode */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const colourRegionCase = Object.freeze({
  workflow: "window-colour-region", invocation: "colour/default", case: "folder-rgb-region-native-canvas",
  script: "examples/folder-viewer/tests/browser/colour.mjs", source: "local", control: "#tool-wlregion", tier: "C",
});
const digest = /^[0-9a-f]{64}$/u;
const nonce = /^[0-9a-f]{32}$/u;
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const prefix = "colour region window: ";
const reset = "held colour region then reset: override null, held 1";
const original = [10, 20, 30, 200, 100, 50, 10, 20, 30, 200, 100, 50];
const mapped = [0, 4, 30, 255, 212, 82, 0, 4, 30, 255, 212, 82];
const rgba = bytes => bytes.flatMap((byte, index) => index % 3 === 2 ? [byte, 255] : [byte]);

export function captureColourRegionFrame(page) {
  return page.evaluate(() => {
    const vp = activeViewport(), image = currentImage(vp), canvas = vp.dom.canvas, ctx = vp.viewContext;
    return { cell: vp.cell, mode: sourceMode, frame: image.frame, series: image.info.seriesUid,
      sop: image.info.sopInstanceUid, name: image.file.name, held: filePosts.get(image.file), generation: currentGeneration,
      revision: vp.paintedRevision, current: vp.paintedImage === image && !remoteOwns(vp) && !mprCell(vp) && !vp.tileMode &&
        canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }),
      canvas2d: ctx instanceof CanvasRenderingContext2D && ctx.canvas === canvas,
      extent: [canvas.width, canvas.height],
      pixels: ctx && Array.from(ctx.getImageData(0, 0, canvas.width, canvas.height).data),
    };
  });
}

export function verifyColourRegion(witness) {
  const { control, initial, latest, standing, preview, paint, window } = witness;
  assert.deepEqual(control, { selector: colourRegionCase.control, visible: true, enabled: true });
  const { source, region } = standing;
  assert.equal(source.name, "rgb-region.dcm");
  assert(typeof source.id === "string" && source.id.length > 0);
  assert(Number.isSafeInteger(source.generation) && source.generation > 0);
  for (const [frame, expected] of [[initial, original], [latest, mapped]]) {
    assert.deepEqual([frame.cell, frame.mode, frame.frame, frame.name, frame.series, frame.sop],
      [0, "folder", 0, source.name, "2.25.23910095", "2.25.23900095"]);
    assert.deepEqual([frame.held, frame.generation, frame.current, frame.canvas2d, frame.extent],
      [source.id, source.generation, true, true, [2, 2]], "missing visible owned RGB CPU canvas");
    assert(Number.isSafeInteger(frame.revision) && frame.revision > 0);
    assert.deepEqual(frame.pixels, rgba(expected));
  }
  assert(latest.revision > initial.revision, "the existing RGB canvas did not receive a newer paint");
  assert.deepEqual([source.frame, region.id, region.frame, region.generation, region.status, region.consumed],
    ["0", source.id, source.frame, source.generation, 200, true]);
  assert.deepEqual(region.result, { min: 18.596, max: 117.65, count: 4 });
  const rect = region.rect.split(",").map(Number);
  assert(rect.length === 4 && rect.every(Number.isFinite) && rect[0] >= 0 && rect[0] < .5 &&
    rect[1] >= 0 && rect[1] < .5 && rect[2] > 1.5 && rect[2] <= 2 && rect[3] > 1.5 && rect[3] <= 2,
  "the real region request did not include the same four pixel centres");
  assert.deepEqual({ id: preview.id, frame: preview.frame, generation: preview.generation, center: preview.center,
    width: preview.width, fn: preview.fn, preset: preview.preset, invert: preview.invert, status: preview.status,
    channels: preview.channels, bytes: preview.bytes }, {
    id: source.id, frame: source.frame, generation: source.generation, center: "68.123", width: "99.054",
    fn: "LINEAR", preset: null, invert: "0", status: 200, channels: "3", bytes: mapped,
  });
  assert(standing.previewCount > 0 && paint.cell === 0 && Number.isSafeInteger(preview.paintFloor) &&
    Number.isSafeInteger(paint.serial) && paint.serial > preview.paintFloor, "native preview never reached the actual active canvas");
  assert.deepEqual(window, { value: { center: 68.123, width: 99.054, fn: "LINEAR", from: "region" },
    corner: "WW 99.054  WL 68.123  region", fault: "" });
  assert.equal(standing.corner, window.corner);
}

export async function createColourRegionReceipt({ runId, viewerUrl, binary, assets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const binarySha256 = hash(await readFile(binary));
  let witness;
  return {
    async reach(page) {
      witness = { control: await observeImagesControl(page, viewerUrl, page, colourRegionCase.control),
        initial: await captureColourRegionFrame(page) };
    },
    async settle(page, standing, preview, window) {
      const paint = await page.evaluate(floor => globalThis.__colour.paints.find(paint => paint.cell === 0 && paint.serial > floor),
        preview.paintFloor);
      Object.assign(witness, { latest: await captureColourRegionFrame(page), standing, preview, paint, window });
      verifyColourRegion(witness);
    },
    async finish() {
      verifyColourRegion(witness);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      assert.equal(hash(await readFile(binary)), binarySha256);
      const { invocation, case: name } = colourRegionCase;
      console.log(receiptPrefix + JSON.stringify({ invocation, name, runId, servedAssetsSha256, binarySha256, witness,
        fullSummarySha256: hash(reset) }));
    },
  };
}

export function normalizeColourRegion(stdout, { before, after, status, signal }) {
  assert.deepEqual([status, signal], [0, null]);
  assert.deepEqual(after, before, "colour region binding changed");
  const { workflow, invocation, script, case: name, source, control, tier } = colourRegionCase;
  assert.deepEqual([before.invocation, before.script, before.pilot], [invocation, script, false]);
  assert.match(before.tree, /^[0-9a-f]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const lines = stdout.split(/\r?\n/u);
  const rows = lines.filter(line => line.startsWith(receiptPrefix));
  const standing = lines.filter(line => line.startsWith(prefix));
  const completion = lines.filter(line => line === reset);
  assert.deepEqual([rows.length, standing.length, completion.length], [1, 1, 1], "missing unique completed standing colour result");
  assert(lines.indexOf(standing[0]) < lines.indexOf(reset) && lines.indexOf(reset) < lines.indexOf(rows[0]));
  const record = JSON.parse(rows[0].slice(receiptPrefix.length));
  assert.deepEqual([record.invocation, record.name, record.fullSummarySha256], [invocation, name, hash(reset)]);
  for (const key of ["runId", "binarySha256", "servedAssetsSha256"]) assert.equal(record[key], before[key]);
  verifyColourRegion(record.witness);
  assert.deepEqual(record.witness.standing, JSON.parse(standing[0].slice(prefix.length)));
  return { binding: before, viewerEvidence: [{ workflow, invocation, case: name, control, source, tier, provider: "cpu",
    tree: before.tree, artifactDigest: before.artifactDigest, exit: status, visible: true, enabled: true, settled: true,
    forced: false, outcome: "observed", acquisitionScope: "full-standing",
    fullSummarySha256: record.fullSummarySha256, routeWitness: record.witness }], scopedObservations: [] };
}
