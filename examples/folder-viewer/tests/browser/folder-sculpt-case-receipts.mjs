/* global displayedImage, noteKey, sourceMode */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets } from "./workflow-case-receipts.mjs";

export const sculptControl = "#tool-sculpt";
const invocation = "marks-history/default";
const script = "examples/folder-viewer/tests/browser/marks-history.mjs";
const name = "folder-contour-sculpt-history";
export const sculptCase = Object.freeze({ workflow: "annotation-sculpt", invocation, script, case: name,
  source: "local", control: sculptControl, providerScope: "folder-annotation-svg" });
const prefix = "F262_FOLDER_SCULPT ";
const nonce = /^[0-9a-f]{32}$/u;
const digest = /^[0-9a-f]{64}$/u;
const positive = value => Number.isSafeInteger(value) && value > 0;
const action = selector => ({ selector, visible: true, enabled: true });

export async function observeSculptState(page) {
  return page.evaluate(() => {
    const vp = activeViewport(), image = displayedImage(vp), canvas = vp?.dom.canvas;
    if (sourceMode !== "folder" || !image || vp.paintedImage !== image || !vp.paintedRaster ||
        vp.mprMode || remoteOwns(vp) || !canvas.checkVisibility()) return null;
    const held = filePosts.get(image.file);
    if (!held) return null;
    const key = noteKey(image), marks = notes.get(key);
    const [mark] = marks ?? [];
    if (marks?.length !== 1 || mark.type !== "contour") return null;
    const groups = vp.dom.ink.querySelectorAll(":scope > g[data-id]");
    const group = vp.dom.ink.querySelector(`g[data-id="${mark.id}"]`);
    const polygons = group ? [...group.querySelectorAll("polygon[data-shape]")] : [];
    const colourProbe = document.createElement("canvas");
    colourProbe.width = colourProbe.height = 1;
    const colour = colourProbe.getContext("2d");
    const paints = (node, style) => {
      if (style.visibility !== "visible" || style.stroke === "none" ||
          !(Number.parseFloat(style.strokeWidth) > 0) || !(Number(style.strokeOpacity) > 0)) return false;
      for (let parent = node; parent; parent = parent.parentElement) {
        const layer = window.getComputedStyle(parent);
        if (layer.display === "none" || !(Number(layer.opacity) > 0)) return false;
      }
      colour.clearRect(0, 0, 1, 1);
      colour.fillStyle = "transparent";
      colour.fillStyle = style.stroke;
      colour.fillRect(0, 0, 1, 1);
      return colour.getImageData(0, 0, 1, 1).data[3] > 0;
    };
    return {
      owner: { source: sourceMode, cell: vp.cell, file: image.file.name, frame: image.frame, load: vp.loadToken,
        fileSize: image.file.size, fileModified: image.file.lastModified, key, held,
        study: image.info.studyUid, series: image.info.seriesUid, sop: image.info.sopInstanceUid,
        extent: [canvas.width, canvas.height] },
      history: [annState.undo.length, annState.redo.length],
      groups: groups.length,
      tracking: mark.tracking,
      revision: mark.revision,
      measured: !mark.pending && Boolean(mark.result),
      points: mark.points.map(point => [point.x, point.y]),
      strokes: polygons.slice(0, 2).map(node => {
        const style = window.getComputedStyle(node);
        return { vertices: node.getAttribute("points"),
          visible: polygons.length === 3 && group.parentNode === vp.dom.ink && vp.dom.ink.checkVisibility() &&
            paints(node, style) };
      }),
    };
  });
}

export function observeSculptMeasure(response, viewerUrl) {
  const address = new URL(response.url());
  const request = response.request();
  const headers = request.headers();
  return { sameOrigin: address.origin === new URL(viewerUrl).origin, path: address.pathname,
    method: request.method(), status: response.status(), held: headers["x-ocelli-file"],
    frame: headers["x-ocelli-frame"], shape: headers["x-ocelli-shape"], vertices: request.postData() };
}

export function verifyFolderSculpt(witness) {
  const { before, pushed, undone, redone, rasterBefore, rasterAfter } = witness;
  assert.deepEqual(witness.folderAction, action("#source-folder"));
  assert.deepEqual(witness.action, action(sculptControl));
  const { owner, tracking } = before;
  assert(positive(owner.load) && positive(owner.fileModified) && owner.fileSize > 8192);
  assert.match(owner.held, /^\S{1,100}$/u);
  const key = owner.key.split("\0");
  assert.equal(key.length, 4);
  assert.equal(key[0].split("/").at(-1), "history.dcm");
  assert.deepEqual(key.slice(1), [String(owner.fileSize), String(owner.fileModified), "0"]);
  assert.deepEqual(owner, { source: "folder", cell: 0, file: "history.dcm", frame: 0, load: owner.load,
    fileSize: owner.fileSize, fileModified: owner.fileModified, key: owner.key, held: owner.held,
    study: "2.25.2860", series: "2.25.2862", sop: "2.25.2861", extent: [64, 64] });
  assert.match(tracking, /^[0-9]+(?:\.[0-9]+)+$/u);
  for (const [state, history] of [[before, [1, 0]], [pushed, [2, 0]], [undone, [1, 1]], [redone, [2, 0]]]) {
    assert.deepEqual(state.owner, owner);
    assert.equal(state.tracking, tracking);
    assert.equal(state.groups, 1);
    assert.equal(state.measured, true);
    assert(positive(state.revision));
    assert.deepEqual(state.history, history);
    assert(state.points.length >= 4 && state.points.every(point =>
      point.length === 2 && point.every(value => Number.isFinite(value) && value >= 0 && value <= 64)));
    const vertices = state.points.map(point => point.join(",")).join(" ");
    assert.deepEqual(state.strokes, [{ visible: true, vertices }, { visible: true, vertices }]);
  }
  assert.deepEqual(witness.measure, { sameOrigin: true, method: "POST", path: "/measure", status: 200,
    held: owner.held, frame: String(owner.frame), shape: "freeform",
    vertices: pushed.points.map(point => point.join(",")).join(" ") });
  assert(pushed.revision > before.revision);
  assert.notDeepEqual(pushed.points, before.points);
  const top = state => Math.min(...state.points.map(point => point[1]));
  assert(top(pushed) < top(before), "the visible contour did not expand outward");
  assert.deepEqual(undone.points, before.points);
  assert.deepEqual(redone.points, pushed.points);
  assert.deepEqual(rasterBefore.size, owner.extent);
  assert.equal(rasterBefore.samples.length, 5);
  for (const [r, g, b, a] of rasterBefore.samples) {
    assert(Number.isInteger(r) && r > 0 && r < 255 && r === g && r === b && a === 255);
  }
  assert.deepEqual(rasterBefore, rasterAfter);
}

export async function createFolderSculptReceipt(runId, binary, url) {
  assert.match(runId, nonce);
  const assets = JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
  const servedAssetsSha256 = await observeServedAssets(url, assets);
  return {
    reach: (page, selector) => observeImagesControl(page, url, page, selector),
    async finish(witness) {
      verifyFolderSculpt(witness);
      assert.equal(await observeServedAssets(url, assets), servedAssetsSha256);
      const hash = createHash("sha256");
      for await (const chunk of createReadStream(binary)) hash.update(chunk);
      console.log(prefix + JSON.stringify({ name, invocation, runId, binarySha256: hash.digest("hex"),
        servedAssetsSha256, witness }));
    },
  };
}

export function normalizeFolderSculpt(stdout, { before, after, status, signal }) {
  assert.equal(status, 0);
  assert.equal(signal, null);
  assert.deepEqual(after, before);
  assert.equal(before.invocation, invocation);
  assert.equal(before.script, script);
  assert.match(before.runId, nonce);
  assert.match(before.tree, /^[0-9a-f]{40}$/u);
  for (const field of ["artifactDigest", "acquisitionDigest", "binarySha256", "scriptSha256", "servedAssetsSha256"]) {
    assert.match(before[field], digest);
  }
  assert(!Object.hasOwn(before, "tier") && !Object.hasOwn(before, "provider"));
  const lines = stdout.split(/\r?\n/u).filter(line => line.startsWith(prefix));
  assert.equal(lines.length, 1);
  const event = JSON.parse(lines[0].slice(prefix.length));
  assert.equal(event.name, name);
  for (const field of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) {
    assert.equal(event[field], before[field]);
  }
  assert(!Object.hasOwn(event, "tier") && !Object.hasOwn(event, "provider"));
  verifyFolderSculpt(event.witness);
  return { binding: before, viewerEvidence: [{
    workflow: sculptCase.workflow, invocation, case: name, source: sculptCase.source, control: sculptControl,
    providerScope: sculptCase.providerScope, tree: before.tree, artifactDigest: before.artifactDigest,
    routeWitness: event.witness, visible: true, enabled: true, settled: true, forced: false, outcome: "observed",
    exit: status,
  }], scopedObservations: [] };
}
