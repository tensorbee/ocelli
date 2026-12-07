/* global displayedImage, noteKey, sourceMode */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "marks-history/default";
const script = "examples/folder-viewer/tests/browser/marks-history.mjs";
const name = "folder-annotation-undo-redo-chronology";
export const undoControl = "#undo-button";
export const redoControl = "#redo-button";
export const undoRedoCase = { workflow: "annotation-undo-redo", case: name, source: "local",
  providerScope: "folder-annotation-svg", control: undoControl, invocation, script };
export const eraseControl = "#tool-eraser";
export const eraseCase = { ...undoRedoCase, workflow: "annotation-erase",
  case: "folder-annotation-erase-and-restore", control: eraseControl };
const nonce = /^[a-f0-9]{32}$/u;
const digest = /^[a-f0-9]{64}$/u;
const action = selector => ({ selector, enabled: true, visible: true });
const stages = [
  ["open", 0, 0, null, null],
  ["length", 1, 0, "before", null],
  ["region", 2, 0, "before", "region"],
  ["move", 3, 0, "moved", "region"],
  ["erase", 4, 0, "moved", null],
  ["undo-erase-key", 3, 1, "moved", "region"],
  ["undo-move-key", 2, 2, "before", "region"],
  ["redo-move-key", 3, 1, "moved", "region"],
  ["undo-button", 2, 2, "before", "region"],
  ["redo-button", 3, 1, "moved", "region"],
];

function verifyShape(mark, wanted, kind) {
  if (!wanted) {
    assert.equal(mark, null, "an erased or absent SVG mark remained");
    return;
  }
  assert.deepEqual(Object.keys(mark).sort(), ["points", "strokes"]);
  assert.deepEqual(mark.points, wanted, "the history rebuilt different mark points");
  const [a, b] = wanted;
  const coordinates = kind === "length" ? [...a, ...b] :
    [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1])];
  assert.deepEqual(mark.strokes, Array.from({ length: 2 }, () => ({ coordinates, visible: true })),
    "the visible SVG shapes do not match the mark");
}

export function verifyUndoRedo(witness) {
  assert.deepEqual(Object.keys(witness).sort(), ["actions", "states"]);
  assert.deepEqual(witness.actions, [action(undoControl), action(redoControl)]);
  const states = witness.states;
  assert.equal(states.length, stages.length);
  const owner = states[0].owner;
  assert(Number.isSafeInteger(owner.load) && owner.load > 0);
  const key = owner.noteKey.split("\0");
  assert(Number.isSafeInteger(owner.fileSize) && owner.fileSize > 8192 &&
    Number.isSafeInteger(owner.fileModified) && owner.fileModified > 0);
  assert(key.length === 4 && key[0].split("/").at(-1) === "history.dcm" &&
    key[1] === String(owner.fileSize) && key[2] === String(owner.fileModified) && key[3] === "0",
    "the source lacks its exact per-file and per-frame history key");
  assert.deepEqual(owner, { source: "folder", cell: 0, file: "history.dcm", frame: 0, load: owner.load,
    fileSize: owner.fileSize, fileModified: owner.fileModified, noteKey: owner.noteKey,
    study: "2.25.2860", series: "2.25.2862", sop: "2.25.2861", extent: [64, 64] });
  const points = { before: states[1].length.points, region: states[2].rect.points, moved: states[3].length.points };
  const expected = { before: [[15, 20], [15, 37]], region: [[41, 24], [52, 37]], moved: [[15, 20], [23, 37]] };
  for (const [label, want] of Object.entries(expected)) {
    assert.equal(points[label].length, 2);
    for (const [at, point] of points[label].entries()) {
      assert(point.length === 2 && point.every((value, axis) => Number.isFinite(value) &&
        Math.abs(value - want[at][axis]) <= 1), "the actual gesture landed on different image coordinates");
    }
  }
  assert.deepEqual(points.before[0], points.moved[0], "moving one handle changed the other");
  for (const [at, [name, undo, redo, length, rect]] of stages.entries()) {
    const state = states[at];
    assert.deepEqual(Object.keys(state).sort(), ["buttons", "groups", "length", "name", "owner", "rect", "redo", "undo"]);
    assert.equal(state.name, name);
    assert.deepEqual(state.owner, owner, "the history changed the displayed frame owner");
    assert.deepEqual([state.undo, state.redo], [undo, redo], "the history did not move one chronological entry");
    assert.deepEqual(state.buttons, [undo > 0, redo > 0]);
    assert.equal(state.groups, Number(Boolean(length)) + Number(Boolean(rect)),
      "an extra or missing SVG mark group is visible in the history image");
    verifyShape(state.length, points[length], "length");
    verifyShape(state.rect, points[rect], "rect");
  }
}

export function verifyErase(witness) {
  assert.deepEqual(witness.eraser, action(eraseControl));
  verifyUndoRedo(witness.history);
}

export async function observeUndoRedoState(page, name) {
  return { name, ...await page.evaluate(() => {
    const vp = activeViewport(), image = displayedImage(vp), canvas = vp?.dom.canvas;
    if (sourceMode !== "folder" || !image || vp.paintedImage !== image || !vp.paintedRaster ||
        vp.mprMode || remoteOwns(vp) || !canvas.checkVisibility()) return null;
    const key = noteKey(image), currentNotes = notes.get(key) ?? [];
    const marks = kind => {
      const matching = currentNotes.filter(note => note.type === kind);
      if (!matching.length) return null;
      if (matching.length !== 1) throw new Error("unexpected notes in the history image");
      const [note] = matching;
      const group = vp.dom.ink.querySelector(`g[data-id="${note.id}"]`);
      const attrs = kind === "length" ? ["x1", "y1", "x2", "y2"] : ["x", "y", "width", "height"];
      const elements = group ? [...group.querySelectorAll("[data-shape]")] : [];
      return { points: note.points.map(({ x, y }) => [x, y]),
        strokes: elements.slice(0, 2).map(node => {
          const style = window.getComputedStyle(node);
          return {
            coordinates: attrs.map(attr => node.hasAttribute(attr) ? Number(node.getAttribute(attr)) : null),
            visible: elements.length === 3 && group.parentNode === vp.dom.ink &&
              node.localName === (kind === "length" ? "line" : "rect") && vp.dom.ink.checkVisibility() &&
              style.display !== "none" && style.visibility === "visible" && style.stroke !== "none" &&
              Number.parseFloat(style.strokeWidth) > 0 && Number(style.opacity) > 0,
          };
        }) };
    };
    return {
      owner: { source: sourceMode, cell: vp.cell, file: image.file.name, frame: image.frame, load: vp.loadToken,
        fileSize: image.file.size, fileModified: image.file.lastModified, noteKey: key,
        study: image.info.studyUid, series: image.info.seriesUid, sop: image.info.sopInstanceUid,
        extent: [canvas.width, canvas.height] },
      undo: annState.undo.length, redo: annState.redo.length,
      buttons: ["undo-button", "redo-button"].map(id => !document.getElementById(id).disabled),
      groups: vp.dom.ink.querySelectorAll(":scope > g[data-id]").length,
      length: marks("length"), rect: marks("rect"),
    };
  }) };
}

export async function createUndoRedoReceipt(runId, binary, url) {
  assert.match(runId, nonce);
  const assets = JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
  const servedAssetsSha256 = await observeServedAssets(url, assets);
  return {
    reach: (page, selector) => observeImagesControl(page, url, page, selector),
    async packet(witness, eraser) {
      verifyErase({ eraser, history: witness });
      assert.equal(await observeServedAssets(url, assets), servedAssetsSha256);
      const hash = createHash("sha256");
      for await (const chunk of createReadStream(binary)) hash.update(chunk);
      return receiptPrefix + JSON.stringify({ name, runId, binarySha256: hash.digest("hex"), servedAssetsSha256, witness, eraser });
    },
  };
}

export function normalizeUndoRedo(output, { before, after, status, signal }) {
  assert.equal(status, 0);
  assert.equal(signal, null);
  assert.deepEqual(after, before);
  assert.equal(before.invocation, invocation);
  assert.equal(before.script, script);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, nonce);
  for (const field of ["scriptSha256", "binarySha256", "servedAssetsSha256", "artifactDigest", "acquisitionDigest"]) {
    assert.match(before[field], digest);
  }
  const packets = output.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix));
  assert.equal(packets.length, 1);
  const { witness, eraser, ...binding } = JSON.parse(packets[0].slice(receiptPrefix.length));
  assert.deepEqual(binding, { name, runId: before.runId, binarySha256: before.binarySha256,
    servedAssetsSha256: before.servedAssetsSha256 });
  verifyUndoRedo(witness);
  const evidence = {
    tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
    visible: true, enabled: true, settled: true, outcome: "observed", forced: false,
  };
  const observed = ({ workflow, case: caseName, source, control, providerScope }, routeWitness) =>
    ({ workflow, case: caseName, source, control, providerScope, invocation, ...evidence, routeWitness });
  const scopedObservations = [observed(undoRedoCase, witness)];
  if (eraser !== undefined) {
    const routeWitness = { eraser, history: witness };
    verifyErase(routeWitness);
    scopedObservations.push(observed(eraseCase, routeWitness));
  }
  return { binding: before, viewerEvidence: [], scopedObservations };
}
