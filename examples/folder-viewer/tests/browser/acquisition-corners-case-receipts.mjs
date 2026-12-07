/* global fileSerial, sourceMode */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "corners/default";
const script = "examples/folder-viewer/tests/browser/corners.mjs";
const name = "acquired-corner-keeps-painted-frame-facts";
export const cornersControl = "#toggle-corners";
const digest = /^[a-f0-9]{64}$/u;
const nonce = /^[a-f0-9]{32}$/u;
const hash = data => createHash("sha256").update(data).digest("hex");

export async function captureCornersFrame(page) {
  return page.evaluate(() => {
    const vp = activeViewport(), painted = vp.paintedImage, selected = currentImage(vp), canvas = vp.dom.canvas;
    const context = vp.viewContext, nodes = vp.dom.corners, facts = vp.shownFacts;
    if (sourceMode !== "folder" || !selected || !painted || vp.tileMode || vp.mprMode || remoteOwns(vp) ||
        !vp.paintedRaster || !(context instanceof window.CanvasRenderingContext2D) || context.canvas !== canvas ||
        !canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return null;
    const identity = image => ({
      file: image.file.name, sop: image.info.sopInstanceUid, series: image.info.seriesUid,
      frame: image.frame, held: filePosts.get(image.file),
    });
    return {
      source: sourceMode, cell: vp.cell, painted: identity(painted), selected: identity(selected),
      revision: vp.paintedRevision, mainBusy: vp.mainBusy, extent: [canvas.width, canvas.height],
      rgba: Array.from(context.getImageData(0, 0, 1, 1).data),
      ownedCanvas2d: true, visible: nodes.bl.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }),
      hidden: [nodes.tl.hidden, nodes.tr.hidden, nodes.bl.hidden, nodes.br.hidden],
      active: document.getElementById("toggle-corners").classList.contains("active"),
      text: nodes.bl.textContent,
      facts: facts && facts.serial === fileSerial(painted.file) && facts.frame === painted.frame ? {
        frame: facts.frame, thickness: facts.sliceThickness, kvp: facts.kvp, exposure: facts.exposureMas,
        repetition: facts.repetitionTime, echo: facts.echoTime,
      } : null,
    };
  });
}

const coordinates = {
  enhanced: ["b-enhanced.dcm", "2.25.21312", "2.25.21302"],
  classic: ["a-classic.dcm", "2.25.21311", "2.25.21301"],
  mr: ["c-enhanced-mr.dcm", "2.25.21313", "2.25.21303"],
};

function verifyIdentity(identity, kind, frame) {
  assert.deepEqual([identity.file, identity.sop, identity.series, identity.frame], [...coordinates[kind], frame],
    "corner observation has the wrong file, SOP, series or frame");
  assert.match(identity.held, /^\S{1,100}$/u);
}

function verifyDraw(state, kind, frame, gray, words, busy = false) {
  assert.deepEqual([state.source, state.cell, state.ownedCanvas2d, state.extent], ["folder", 0, true, [32, 32]]);
  assert(!Object.hasOwn(state, "tier"));
  verifyIdentity(state.painted, kind, frame);
  assert(Number.isSafeInteger(state.revision) && state.revision > 0);
  assert.deepEqual(state.rgba, [gray, gray, gray, 255], "corner facts outlived physical frame ownership");
  assert.deepEqual([state.visible, state.hidden, state.active], [true, [false, false, false, false], true],
    "acquisition corner did not visibly reopen");
  for (const text of words) assert(state.text.includes(text), "visible corner lacks " + text);
  if (busy) assert.equal(state.mainBusy, true, "replacement was not held while corners reopened");
  else assert.deepEqual(state.selected, state.painted, "corner evidence did not settle on the selected frame");
}

function verifyHeld(transition, kind, frame, gray, words, previous, nextKind, nextFrame, next, receipt) {
  assert.deepEqual(transition.control, { selector: cornersControl, visible: true, enabled: true },
    "missing actual visible Images Corners control");
  const { hidden, restored } = transition;
  verifyDraw(restored, kind, frame, gray, words, true);
  verifyIdentity(restored.selected, nextKind, nextFrame);
  assert.deepEqual([hidden.visible, hidden.hidden, hidden.active, hidden.text],
    [false, [true, true, true, true], false, ""], "visible Corners toggle did not hide and clear its labels");
  for (const key of ["painted", "selected", "source", "cell", "revision", "rgba", "ownedCanvas2d", "facts"]) {
    assert.deepEqual(hidden[key], restored[key], "hiding and showing corners changed the held frame");
  }
  assert(hidden.mainBusy);
  assert.equal(restored.revision, previous.revision, "retained paint changed before the held request completed");
  assert.deepEqual(restored.painted, previous.painted);
  assert.deepEqual(restored.facts, previous.facts);
  assert(next.revision > restored.revision, "new corner text has no matching new paint");
  assert.deepEqual(next.painted, restored.selected, "painted replacement differs from the held request owner");
  assert.deepEqual(receipt.tuple, { path: "/preview", file: next.painted.held, frame: nextFrame, plain: true });
  assert.equal(receipt.terminals.length, 1);
  const [terminal] = receipt.terminals;
  assert.deepEqual([terminal.kind, terminal.status, terminal.headers["x-ocelli-file"], terminal.headers["x-ocelli-frame"]],
    ["completed", 200, next.painted.held, String(nextFrame)], "native held preview did not complete for the new frame");
}

export function verifyCorners(witness) {
  assert(!Object.hasOwn(witness, "tier"), "corner draw does not identify a graphics tier");
  const { frame0, frame2, frame3, classic, mr, enhancedToggle, classicToggle, terminals } = witness;
  verifyDraw(frame0, "enhanced", 0, 102, ["Thickness 2 mm"]);
  verifyDraw(frame2, "enhanced", 2, 153, ["Image 3 / 4", "Frame 3 / 4", "Thickness 4 mm"]);
  verifyDraw(frame3, "enhanced", 3, 179, ["Image 4 / 4", "Frame 4 / 4", "Thickness 5 mm"]);
  verifyDraw(classic, "classic", 0, 87, ["Thickness -12.5 mm", "120 kVp", "200 mAs"]);
  verifyDraw(mr, "mr", 0, 255, ["TR 500 ms", "TE 30 ms"]);
  assert.deepEqual([frame0, frame2, frame3].map(row => [row.facts?.frame, row.facts?.thickness]),
    [[0, 2], [2, 4], [3, 5]], "enhanced frame facts are stale");
  assert.deepEqual([mr.facts?.frame, mr.facts?.repetition, mr.facts?.echo], [0, 500, 30],
    "enhanced MR timing does not belong to the drawn frame");
  assert.equal(frame0.painted.held, frame2.painted.held);
  assert.equal(frame2.painted.held, frame3.painted.held);
  assert.equal(new Set([frame3.painted.held, classic.painted.held, mr.painted.held]).size, 3);
  assert.equal(terminals.length, 2);
  verifyHeld(enhancedToggle, "enhanced", 2, 153, ["Thickness 4 mm"], frame2, "enhanced", 3, frame3, terminals[0]);
  verifyHeld(classicToggle, "enhanced", 3, 179, ["Thickness 5 mm"], frame3, "classic", 0, classic, terminals[1]);
}

export async function createCornersReceipt({ runId, viewerUrl, binary, assets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const binarySha256 = hash(await readFile(binary));
  return {
    reach(page) { return observeImagesControl(page, viewerUrl, page, cornersControl); },
    async finish(witness) {
      verifyCorners(witness);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      assert.equal(hash(await readFile(binary)), binarySha256);
      return receiptPrefix + JSON.stringify({ invocation, name, runId, servedAssetsSha256, binarySha256, witness });
    },
  };
}

export function normalizeCorners(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "registered corners case did not pass directly");
  assert.equal(signal, null, "registered corners case was interrupted");
  assert.deepEqual(after, before, "registered corners binding changed");
  assert.deepEqual([before.invocation, before.script], [invocation, script]);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const matches = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(matches.length, 1);
  const [row] = matches;
  assert.equal(row.name, name);
  assert(!Object.hasOwn(row, "tier") && !Object.hasOwn(row, "provider"));
  for (const key of ["invocation", "runId", "servedAssetsSha256", "binarySha256"]) assert.equal(row[key], before[key]);
  verifyCorners(row.witness);
  return { binding: before, viewerEvidence: [{
    workflow: "stack-acquisition-corners", invocation, case: name, source: "local", providerScope: "stack-ui-canvas",
    control: cornersControl, tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
    visible: true, enabled: true, settled: true, forced: false, outcome: "observed",
    routeWitness: row.witness,
  }] };
}
