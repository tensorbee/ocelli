import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { remoteProviderWorkerSuffix, verifyRemoteProvider } from "./remote-segmentation-provider.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const script = "examples/folder-viewer/tests/browser/segmentation.mjs";
const control = "#acquired-seg-apply";
const remoteInvocation = "segmentation/remote-segmentation";
export const remoteSegmentationControl = "#remote-segmentation";
export const remoteOutlineCase = { workflow: "segmentation-mpr-remote-outline", invocation: remoteInvocation,
  script, case: "dicomweb-seg-outline-local-axial", control: remoteSegmentationControl, source: "dicomweb" };
const digest = /^[0-9a-f]{64}$/;
const nonce = /^[0-9a-f]{32}$/;
const cases = new Map([
  [remoteInvocation, [{ control: remoteOutlineCase.control, name: remoteOutlineCase.case,
    workflow: remoteOutlineCase.workflow }]],
  ["segmentation/default", [{ control, name: "acquired-binary-fill-clear", workflow: "segmentation-acquired-binary" }]],
  ["segmentation/mpr-planar-tier-c", [{ control, name: "mpr-planar-rt-outline-clear", workflow: "segmentation-mpr-planar" }]],
  ["segmentation/rt-acquired", [{ control, name: "acquired-rt-outline-clear", workflow: "segmentation-acquired-contour" }]],
  ["segmentation/surface-acquired", [{ control, name: "acquired-surface-outline-clear", workflow: "segmentation-acquired-surface" }]],
  ["segmentation/editing", [
    { control: "#seg-grow-scope", name: "acquired-region-grow", workflow: "segmentation-region-grow" },
    { control: "#seg-edit-tool", name: "acquired-edit-brush-history", workflow: "segmentation-edit-acquired" },
    { control: "#seg-export", name: "native-seg-export-reimport-seeded-edit", workflow: "segmentation-export-reimport" },
  ]],
]);
const opaque = value => [value, value, value, 255];
const stackRgba = row => [...row, ...row].flatMap(opaque);
const planarGrid = (marked, color) => Array.from({ length: 25 }, (_, index) =>
  marked.includes(index) ? color : opaque(40));
const positive = value => Number.isSafeInteger(value) && value > 0;

function verifyStack(witness) {
  assert.equal(witness?.route, "native-acquired-canvas-2d", "wrong acquired stack route");
  assert.match(witness.acceptedRevision, /^[1-9][0-9]*$/, "missing native acquired preview revision");
  for (const canvas of [witness.filled, witness.cleared]) {
    assert(canvas?.localStack === true && canvas.visible === true, "local acquired stack canvas was not visible");
  }
  assert.deepEqual(witness.filled.rgba, stackRgba([100, 178, 0, 0]), "acquired overlay did not paint");
  assert.deepEqual(witness.cleared.rgba, stackRgba([100, 100, 0, 0]), "acquired clear did not restore the canvas");
}

function verifyPlanar(witness) {
  assert.equal(witness?.route, "worker-local-mpr-2d", "wrong planar MPR route");
  const { axial, coronal, clearOwner } = witness;
  assert.ok(axial && Number.isInteger(axial.viewport) && axial.viewport >= 0 &&
    positive(axial.generation) && positive(axial.residency), "missing exact planar owner");
  for (const owner of [axial, coronal, clearOwner]) {
    assert.ok(owner?.local === true && owner.visible === true && owner.thickness === 0,
      "no visible local zero-thickness plane");
    assert.ok(owner.gpu === 0 && owner.boundViewport === owner.viewport && owner.boundGeneration === owner.generation,
      "plane did not belong to its observed CPU binding");
    assert.deepEqual([owner.viewport, owner.generation, owner.residency], [axial.viewport, axial.generation, axial.residency],
      "planar owner changed before apply and clear settled");
    assert.equal(owner.index, 2, "wrong painted patient plane");
  }
  assert.deepEqual([axial.mode, coronal.mode, clearOwner.mode], ["axial", "coronal", "axial"]);
  assert.deepEqual([axial.revision, coronal.revision, clearOwner.revision], [1, 1, 2], "wrong committed overlay revision");
  assert.deepEqual(witness.ring, planarGrid([6, 7, 8, 11, 13, 16, 17, 18], [255, 0, 0, 255]), "axial RT ring did not paint");
  assert.deepEqual(witness.chord, planarGrid([11, 12, 13], [255, 0, 0, 255]), "coronal RT chord did not paint");
  assert.deepEqual(witness.cleared, planarGrid([], null), "planar clear did not restore the canvas");
}

const editingCross = [7, 11, 12, 13, 17];
const fullMask = Array.from({ length: 25 }, (_, index) => index);

function verifyEditedCanvas(canvas, frame, mask, viewport) {
  assert.equal(canvas?.route, "native-acquired-canvas-2d");
  assert.ok(canvas.local && canvas.visible && canvas.frame === frame, "unqualified local acquired edit canvas");
  assert.ok(Number.isSafeInteger(canvas.viewport) && canvas.viewport >= 0);
  if (viewport !== undefined) assert.equal(canvas.viewport, viewport, "edit was observed on a different viewport");
  assert.deepEqual(canvas.rgba, planarGrid(mask, opaque(148)).flat(),
    "native label pixels differ from the expected mask");
}

function verifyGrowth({ grown, untouched, distant, reverted, restored, preserved, counts }) {
  // The two left columns are connected. Column 2 is the 60 HU barrier.
  for (const [canvas, frame, active] of [[grown, 0, true], [untouched, 1, false],
    [distant, 2, true], [reverted, 2, false], [restored, 2, true]]) {
    assert.equal(canvas.route, "native-acquired-canvas-2d");
    assert.ok(canvas.local && canvas.visible && canvas.frame === frame && canvas.viewport === grown.viewport);
    const row = active ? [148, 148, 60, 40, 40] : [40, 40, 60, 40, 40];
    assert.deepEqual(canvas.rgba, Array(5).fill(row).flat().flatMap(opaque), "wrong connected component");
  }
  verifyEditedCanvas(preserved, 0, editingCross, grown.viewport);
  assert.deepEqual(counts, [10, 30, 20]);
}

function verifyEditHistory(witness) {
  const { before, brush, fill, undo, redo, clearedAfterReplacement, counts } = witness;
  for (const [canvas, mask] of [[before, []], [brush, editingCross], [fill, fullMask], [undo, editingCross],
    [redo, fullMask], [clearedAfterReplacement, []]]) verifyEditedCanvas(canvas, 0, mask, before.viewport);
  assert.deepEqual(counts, { brush: 5, fill: 20 });
  assert.equal(witness.retiredReply, true);
}

function verifyEditExport(witness) {
  const { beforeExport, reloaded, first, second, download, seed } = witness;
  const retained = fullMask.filter(index => index !== 6);
  verifyEditedCanvas(beforeExport, 1, retained);
  verifyEditedCanvas(reloaded, 0, [], beforeExport.viewport);
  verifyEditedCanvas(first, 0, fullMask, beforeExport.viewport);
  verifyEditedCanvas(second, 1, retained, beforeExport.viewport);
  assert.ok(download?.ok && positive(download.size) && download.size >= 132 && download.magic === "DICM");
  assert.equal(download.name, "segmentation.dcm");
  assert.equal(download.map, "1:1,17:2");
  assert.equal(download.skipped, "9");
  assert.match(seed?.revision, /^[1-9][0-9]*$/, "the accepted edit did not use a reimported seed");
  assert.equal(seed.changed, 1);
}

function verifyAcquiredSurface(witness) {
  assert.equal(witness?.route, "native-acquired-canvas-2d", "wrong acquired Surface route");
  assert.equal(witness.source, "Planar Source");
  assert.equal(witness.acquiredSurface, true);
  assert.match(witness.action, /^select 0 \S+ outline$/u, "wrong native Surface selection");
  assert.equal(witness.sources?.length, 5);
  assert.equal(new Set(witness.sources).size, 5);
  assert.ok(witness.sources.every(source => /^\S+ 0$/u.test(source)));
  assert.match(witness.revision, /^[1-9][0-9]*$/u, "missing native Surface revision");
  assert.equal(witness.previewRevision, witness.revision, "preview did not apply the Surface revision");
  assert.equal(witness.previewFrame, witness.sources[2], "preview did not use the selected source frame");
  assert.equal(witness.clearAction, "clear " + witness.revision, "Clear targeted a different Surface revision");
  const ring = planarGrid([6, 7, 8, 11, 13, 16, 17, 18], opaque(148)).flat();
  const background = planarGrid([], null).flat();
  for (const frame of [witness.outlined, witness.returned]) {
    assert.deepEqual(frame, ring, "visible acquired Surface outline differs");
  }
  for (const frame of [witness.base, witness.offPlane, witness.cleared]) {
    assert.deepEqual(frame, background, "acquired Surface background differs");
  }
}

function verifyAcquiredContour(witness) {
  assert.equal(witness?.route, "native-acquired-canvas-2d");
  const { native, base, ring, retained, refusalName, refusalAction, offPlane, restored, cleared } = witness;
  assert.match(native.revision, /^[1-9][0-9]*$/u);
  assert.equal(native.previewRevision, native.revision);
  const [select, ...sources] = native.selection.split("\n");
  assert.match(select, /^select 0 \S+ outline$/u);
  assert.equal(sources.length, 2);
  assert.equal(new Set(sources).size, 2);
  assert.ok(sources.every(source => /^\S+ 0$/u.test(source)));
  assert.equal(native.source, sources[0]);
  assert.equal(native.status, 200);
  assert.equal(native.channels, "3");
  assert.deepEqual(native.extent, ["4", "3"]);
  assert.equal(native.clearAction, "clear " + native.revision);
  assert.equal(refusalName, "seg-contour");
  const [refused, ...refusedSources] = refusalAction.split("\n");
  const [verb, expected, overlay, style] = refused.split(" ");
  assert.deepEqual([verb, expected, style], ["select", native.revision, "outline"]);
  assert(overlay && overlay !== select.split(" ")[2] && refused.split(" ").length === 4);
  assert.deepEqual(refusedSources, sources);

  const outline = [0, 1, 2, 4, 6, 8, 9, 10];
  const rgb = Array.from({ length: 12 }, (_, i) => [outline.includes(i) ? 255 : 0, 0, 0]);
  assert.deepEqual(native.rgb, rgb.flat());
  assert.ok(Number.isSafeInteger(base.viewport) && base.viewport >= 0 && positive(base.load));
  for (const [canvas, index, outlined] of [[base, 0, false], [ring, 0, true], [retained, 0, true],
    [offPlane, 1, false], [restored, 0, true], [cleared, 0, false]]) {
    assert.deepEqual([canvas.viewport, canvas.load, canvas.index, canvas.frame, canvas.sop],
      [base.viewport, base.load, index, 0, ["2.25.251111", "2.25.251112"][index]]);
    assert(positive(canvas.serial));
    assert.deepEqual(canvas.rgba, rgb.flatMap(pixel => [...(outlined ? pixel : [0, 0, 0]), 255]));
  }
  assert(ring.serial > base.serial && retained.serial >= ring.serial && offPlane.serial > retained.serial &&
    restored.serial > offPlane.serial && cleared.serial > restored.serial,
  "acquired RT images did not settle in order");
}

export function verifyRemoteOutline(witness) {
  assert.equal(witness?.route, "volume-worker-local-mpr", "wrong remote overlay render route");
  assert.deepEqual(witness.overlay, { source: "dicomweb", fetched: 1, stagedIdentity: true },
    "the selected DICOMweb SEG was not the single staged instance");
  assert.deepEqual(witness.controls, { applyHiddenOnSlab: true, clearVisible: true, clearEnabled: true },
    "remote overlay action did not honor single-plane eligibility and expose Clear");
  assert.deepEqual(witness.panelVisibility, [false, true, false],
    "DICOMweb controls must not occlude either physical paint sample");
  const { baseline, ready, applied, cleared } = witness.planes;
  assert.ok(Number.isSafeInteger(baseline?.viewport) && baseline.viewport >= 0 && positive(baseline.generation) &&
    positive(baseline.residency), "missing local MPR owner");
  const [center, width, fn] = baseline.window ?? [];
  assert.ok(Number.isFinite(Number(center)) && Number(width) > 0 && typeof fn === "string" && fn.length > 0,
    "missing applied local MPR window");
  for (const plane of [baseline, ready, applied, cleared]) {
    assert.equal(plane?.baseSource, "local", "DICOMweb overlay must retain a local base");
    assert.ok(plane.visible && plane.axial && plane.index === 2 && plane.singlePlane,
      "overlay is not settled on the visible axial plane");
    assert.deepEqual([plane.viewport, plane.generation, plane.residency],
      [baseline.viewport, baseline.generation, baseline.residency], "overlay did not retain its local MPR owner");
    assert.deepEqual(plane.window, baseline.window, "overlay did not retain the applied local MPR window");
  }
  assert.deepEqual([baseline.revision, ready.revision, applied.revision, cleared.revision], [0, 0, 1, 2], "wrong overlay revisions");
  assert.deepEqual([baseline.remoteSelected, ready.remoteSelected, applied.remoteSelected, cleared.remoteSelected], [false, false, true, false],
    "the staged remote overlay did not apply and clear");
  const base = [0, 0, 0, 0].map(opaque);
  assert.deepEqual(witness.before, base, "local MPR background differs");
  assert.deepEqual(witness.outlined, [0, 255, 0, 0].map(opaque), "remote outline did not physically paint");
  assert.deepEqual(witness.cleared, base, "remote clear did not restore the local plane");
  assert.ok(!Object.hasOwn(witness, "tier"), "unqualified remote overlay tier");
  if (!Object.hasOwn(witness, "providerDraws")) return null;
  assert.ok(positive(baseline.series) && [ready, applied, cleared].every(plane => plane.series === baseline.series),
    "overlay changed its addressed local series");
  return verifyRemoteProvider(witness.providerDraws, witness.planes);
}

function verifyPaint(invocation, selector, witness) {
  if (invocation === remoteInvocation) return verifyRemoteOutline(witness);
  else if (invocation === "segmentation/default") verifyStack(witness);
  else if (invocation === "segmentation/mpr-planar-tier-c") verifyPlanar(witness);
  else if (invocation === "segmentation/rt-acquired") verifyAcquiredContour(witness);
  else if (invocation === "segmentation/surface-acquired") verifyAcquiredSurface(witness);
  else if (selector === "#seg-grow-scope") verifyGrowth(witness);
  else if (selector === "#seg-edit-tool") verifyEditHistory(witness);
  else verifyEditExport(witness);
}

export async function createSegmentationObserver({ runId, invocation, binary, viewerUrl, observeControl, assets,
  readServed = observeServedAssets }) {
  assert.match(runId, nonce);
  const definitions = cases.get(invocation);
  assert.ok(definitions, "unregistered segmentation receipt invocation");
  const servedAssetsSha256 = await readServed(viewerUrl, assets);
  const reached = new Map(), settled = new Map();
  const providerChannel = invocation === remoteInvocation ? "f262-standing-remote-seg-" + runId : null;
  return {
    providerChannel,
    async attachProviderProbe(page) {
      if (!providerChannel) return;
      assert.match(assets["/volume-worker.js"], digest, "missing original worker digest");
      await page.route("**/volume-worker.js", async route => {
        const response = await route.fetch();
        const worker = await response.text();
        await route.fulfill({ response, body: worker +
          remoteProviderWorkerSuffix(worker, assets["/volume-worker.js"], providerChannel) });
      });
    },
    async reach(page, selector = control) {
      assert(definitions.some(item => item.control === selector) && !reached.has(selector), "unknown or duplicate segmentation action");
      reached.set(selector, await observeControl(page, viewerUrl, page, selector));
    },
    settle(witness, selector = control) {
      assert(reached.has(selector) && !settled.has(selector), "segmentation did not reach its named action");
      const provider = verifyPaint(invocation, selector, witness);
      assert(!providerChannel || provider, "named remote SEG requires a physical renderer");
      settled.set(selector, witness);
    },
    async finish(print = console.log) {
      assert.equal(settled.size, definitions.length, "segmentation had no settled canvas for each named action");
      assert.equal(await readServed(viewerUrl, assets), servedAssetsSha256, "segmentation served assets changed");
      const binarySha256 = createHash("sha256").update(await readFile(binary)).digest("hex");
      for (const { name, control: selector } of definitions) {
        print(receiptPrefix + JSON.stringify({
          runId, invocation, name, binarySha256, servedAssetsSha256, control: reached.get(selector), witness: settled.get(selector),
        }));
      }
    },
  };
}

export function normalizeSegmentation(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "segmentation did not pass directly");
  assert.equal(signal, null, "segmentation was interrupted");
  assert.deepEqual(after, before, "segmentation source or artifact binding changed");
  assert.equal(before.script, script);
  const definitions = cases.get(before.invocation);
  assert.ok(definitions, "unregistered segmentation receipt invocation");
  assert.match(before.tree, /^[a-f0-9]{40}$/);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "binarySha256", "servedAssetsSha256", "scriptSha256"]) {
    assert.match(before[key], digest);
  }
  const rows = stdout.split(/\r?\n/).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(rows.length, definitions.length, "expected one exact segmentation case per named action");
  const observations = definitions.map(({ name, workflow, control: selector }) => {
    const matches = rows.filter(row => row.name === name);
    assert.equal(matches.length, 1, "segmentation action or selector mismatch");
    const [row] = matches;
    for (const key of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) {
      assert.equal(row[key], before[key], "segmentation ran from a different binding");
    }
    assert.deepEqual(row.control, { selector, visible: true, enabled: true }, "segmentation apply control was not observed");
    const provider = verifyPaint(before.invocation, selector, row.witness);
    const action = {
      workflow, invocation: before.invocation, case: name, control: selector,
      tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
      settled: true, enabled: true, visible: true, forced: false,
    };
    if (before.invocation === remoteInvocation) {
      assert.ok(!Object.hasOwn(row, "tier"), "unqualified remote overlay tier");
      assert.match(before.acquisitionDigest, digest);
      const remote = { ...action, source: "dicomweb", baseSource: "local" };
      if (provider) return { ...remote, ...provider, outcome: "observed", routeWitness: row.witness };
      return { ...remote, provider: "volume-worker-local-mpr", outcome: "scoped-canvas-observed", witness: row.witness };
    }
    return { ...action, source: "local", tier: "C", provider: "cpu", outcome: "observed" };
  });
  return { binding: { ...before }, viewerEvidence: observations.filter(row => row.outcome === "observed"),
    scopedObservations: observations.filter(row => row.outcome === "scoped-canvas-observed") };
}
