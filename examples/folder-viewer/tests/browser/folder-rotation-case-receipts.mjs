/* global sourceMode */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets } from "./workflow-case-receipts.mjs";
import { normalizeLinkedGeometry } from "./linked-geometry-case-receipts.mjs";

const invocation = "view-tools/default";
const prefix = "F262_FOLDER_ROTATION ";
const script = "examples/folder-viewer/tests/browser/view-tools.mjs";
const name = "folder-acquired-planar-rotation";
const control = "#tool-rotate-planar";
export const folderRotationCase = {
  workflow: "stack-planar-rotation", invocation, script, case: name, source: "local",
  control, providerScope: "stack-ui-canvas",
};
const digest = /^[a-f0-9]{64}$/u;
const nonce = /^[a-f0-9]{32}$/u;
const hash = data => createHash("sha256").update(data).digest("hex");
const positive = value => Number.isSafeInteger(value) && value > 0;

export async function observeFolderRotationFrame(page, quadrant = false) {
  const frame = await page.waitForFunction(quadrant => {
    const vp = viewports[0], image = currentImage(vp), canvas = vp.dom.canvas;
    const paint = vp.viewContext;
    if (sourceMode !== "folder" || !image || vp.paintedImage !== image || remoteOwns(vp) ||
        vp.mprMode || vp.tileMode || !vp.paintedRaster || !(paint instanceof window.CanvasRenderingContext2D) ||
        paint.canvas !== canvas || !canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return false;
    const held = filePosts.get(image.file);
    if (!held) return false;
    const state = { source: sourceMode, file: image.file.name, series: image.info.seriesUid,
      sop: image.info.sopInstanceUid, frame: image.frame, index: vp.viewIndex, load: vp.loadToken, held,
      paint: vp.paintedRevision, rotation: vp.rotation };
    if (!quadrant) return state;
    if (vp.zoomMode !== "one" || !vp.oneBacking || vp.rotation !== 270 || window.devicePixelRatio !== 1) return false;
    const { paintOffsetX: x, paintOffsetY: y } = vp;
    if (!Number.isInteger(x) || !Number.isInteger(y) || x < 0 || y < 0 ||
        x + 32 > canvas.width || y + 48 > canvas.height) return false;
    return { ...state, crop: Array.from(paint.getImageData(x, y, 32, 48).data) };
  }, quadrant);
  try { return await frame.jsonValue(); } finally { await frame.dispose(); }
}

export async function observeFolderRotationPreview(responses, owner) {
  for (const response of responses) {
    const request = response.request(), headers = request.headers();
    if (request.method() !== "POST" || headers["x-ocelli-file"] !== owner.held ||
        headers["x-ocelli-frame"] !== "0" || response.status() !== 200 ||
        await response.headerValue("x-ocelli-channels") !== "1" ||
        await response.headerValue("x-ocelli-width") !== "48" ||
        await response.headerValue("x-ocelli-height") !== "32") continue;
    const gray = Array.from(await response.body());
    return { held: headers["x-ocelli-file"], frame: headers["x-ocelli-frame"], method: request.method(),
      status: response.status(), extent: [48, 32], gray };
  }
  assert.fail("the held Folder frame has no observed native gray preview");
}

export function verifyFolderRotation(witness) {
  const { before, dragged, wheeled, quadrant, native, metrics } = witness;
  const expected = ["folder", "v-00.dcm", "2.25.283201", "2.25.283200.1", 0, 0];
  for (const frame of [before, dragged, wheeled, quadrant]) {
    assert.deepEqual([frame.source, frame.file, frame.series, frame.sop, frame.frame, frame.index], expected);
    assert.equal(frame.held, before.held);
    assert.equal(frame.load, before.load);
    assert(positive(frame.paint));
  }
  assert.match(before.held, /^\S{1,100}$/u);
  assert(positive(before.load));
  assert.deepEqual([before.rotation, dragged.rotation, wheeled.rotation, quadrant.rotation], [0, 330, 350, 270]);
  assert(quadrant.paint > before.paint, "the 270-degree canvas did not repaint");
  assert.equal(native.held, before.held);
  assert.deepEqual([native.frame, native.status, native.method, native.extent], ["0", 200, "POST", [48, 32]]);
  assert.equal(native.gray.length, 48 * 32);
  assert(native.gray.every(value => Number.isInteger(value) && value >= 0 && value <= 255));
  assert.equal(native.gray[0], 102, "the first native CT sample disagrees with LINEAR C40/W400");
  assert.equal(native.gray[47], 255);
  assert(native.gray[0] < native.gray[12] && native.gray[12] < native.gray[47]);
  const turn = [];
  for (let y = 0; y < 48; y += 1) {
    for (let x = 0; x < 32; x += 1) {
      const gray = native.gray[48 * x + 47 - y];
      turn.push(gray, gray, gray, 255);
    }
  }
  assert.deepEqual(quadrant.crop, turn, "visible 270-degree pixels do not match the independent native preview permutation");
  assert.deepEqual(metrics, { cssTurn: "counter-clockwise-30", labelRetained: true,
    refusal: "multiple of 90", wheelKeepsFrame: true, direct270Equal: true });
}

export async function createFolderRotationReceipt({ runId, binary, viewerUrl, assets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  let reached;
  return {
    async reach(page) {
      assert(!reached);
      reached = await observeImagesControl(page, viewerUrl, page, control);
    },
    async finish(witness, print = console.log) {
      assert(reached);
      verifyFolderRotation(witness);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      print(prefix + JSON.stringify({ invocation, name, runId, control: reached, witness,
        binarySha256: hash(await readFile(binary)), servedAssetsSha256 }));
    },
  };
}

export function normalizeFolderRotation(stdout, { before, after, status, signal }) {
  assert.equal(status, 0);
  assert.equal(signal, null);
  assert.deepEqual(before, after);
  assert.equal(before.invocation, invocation);
  assert(!Object.hasOwn(before, "tier") && !Object.hasOwn(before, "provider"), "the Folder rotation case has no image-render tier");
  assert.equal(before.script, script);
  assert.match(before.runId, nonce);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  for (const key of ["artifactDigest", "acquisitionDigest", "binarySha256", "servedAssetsSha256", "scriptSha256"]) {
    assert.match(before[key], digest);
  }
  const rows = stdout.split(/\r?\n/u).filter(row => row.startsWith(prefix));
  assert.equal(rows.length, 1);
  const row = JSON.parse(rows[0].slice(prefix.length));
  for (const key of ["invocation", "runId", "binarySha256", "servedAssetsSha256"]) assert.equal(row[key], before[key]);
  assert.equal(row.name, name);
  assert(!Object.hasOwn(row, "tier") && !Object.hasOwn(row, "provider"), "the Folder rotation packet has no image-render tier");
  assert.deepEqual(row.control, { selector: control, visible: true, enabled: true });
  verifyFolderRotation(row.witness);
  return { binding: before, viewerEvidence: [{
    ...folderRotationCase, tree: before.tree, artifactDigest: before.artifactDigest,
    runId: row.runId, routeWitness: row.witness, settled: true, visible: true,
    enabled: true, forced: false, outcome: "observed", exit: status,
  }] };
}

export function normalizeViewTools(stdout, context) {
  const linked = normalizeLinkedGeometry(stdout, context);
  const rotation = normalizeFolderRotation(stdout, context);
  assert.deepEqual(linked.binding, rotation.binding);
  return { ...linked, viewerEvidence: [...linked.viewerEvidence, ...rotation.viewerEvidence] };
}
