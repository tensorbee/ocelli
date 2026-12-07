/* global displayedImage, noteKey, sourceMode */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { etdrsPlacementProblems } from "./marks-tools.mjs";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const etdrsCase = Object.freeze({
  workflow: "roi-etdrs-grid", invocation: "marks-tools/default", case: "folder-etdrs-held-svg-and-readout",
  script: "examples/folder-viewer/tests/browser/marks-tools.mjs", source: "local", control: "#tool-etdrs",
  providerScope: "etdrs-ui-svg",
});
const sources = ["etdrs-l", "etdrs-60-r", "etdrs-no-side", "etdrs-detector", "etdrs-anisotropic"];
const keys = ["l", "r", "none", "detector", "anisotropic"];
const digest = /^[a-f0-9]{64}$/u;
const nonce = /^[a-f0-9]{32}$/u;
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const completion = "the six new controls place their marks, the spline gestures work, the drag probe keeps nothing, the ETDRS grid refuses the anisotropic synthetic, places on the isotropic fixture with the reference's circles, spokes and readouts, refuses the detector and anisotropic fixtures, and the save names the angle's refusal";

async function scene(page, withReadout) {
  return page.evaluate(wantReadout => {
    const vp = activeViewport(), image = currentImage(vp), shown = displayedImage(vp);
    const key = image && noteKey(image);
    const grid = (notes.get(key) || []).find(mark => mark.type === "etdrs");
    const ink = vp.dom.ink;
    const group = grid && ink.querySelector(`g[data-id="${grid.id}"]`);
    const points = [...(group?.querySelectorAll("polyline[data-shape]") || [])].map(node => {
      const box = node.getBoundingClientRect(), style = window.getComputedStyle(node);
      return { points: node.getAttribute("points"), visible: node.isConnected && ink.checkVisibility() &&
        style.visibility === "visible" && style.display !== "none" && style.stroke !== "none" &&
        Number(style.opacity) > 0 && box.width > 0 && box.height > 0 };
    });
    const readout = document.getElementById("cross-read");
    const source = image && { name: image.file.name, sop: image.info.sopInstanceUid, series: image.info.seriesUid,
      frame: image.frame, cell: vp.cell, mode: sourceMode, held: filePosts.get(image.file),
      current: image === shown && image === vp.paintedImage && vp.drawnKey === key && !remoteOwns(vp) &&
        vp.dom.canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) };
    return { source, points, nodeCount: ink.querySelectorAll("polyline[data-shape]").length,
      ...(wantReadout ? { readout: { visible: readout.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }),
        text: (readout.textContent || "").trim() } } : {}) };
  }, withReadout);
}

export function verifyEtdrsWitness(witness) {
  assert.deepEqual(witness.control, { selector: etdrsCase.control, visible: true, enabled: true });
  assert.deepEqual(etdrsPlacementProblems(witness.placement), [], "the original ETDRS placement protocol did not pass");
  const held = new Set();
  for (const [index, kind] of keys.entries()) {
    const { before, after, readouts } = witness.cases[kind];
    const { source } = before;
    assert.deepEqual(source, { name: sources[index] + ".dcm", sop: "2.25.28301" + index, series: "2.25.28302" + index,
      frame: 0, cell: 0, mode: "folder", held: source.held, current: true });
    assert(typeof source.held === "string" && source.held.length > 0 && !held.has(source.held),
      "missing independently held Folder source");
    held.add(source.held);
    assert.deepEqual([before.nodeCount, before.points], [0, []], "the grid was present before placement");
    assert.deepEqual(after.source, source, "placement or refusal changed the held image");
    const expected = witness.placement.cases[kind];
    if (index < 3) {
      const points = expected.grid.marks.map(ring => ({ points: ring.map(point => [point.x, point.y].join(",")).join(" "),
        visible: true }));
      assert.equal(points.length, 7);
      assert.deepEqual([after.nodeCount, after.points], [7, points], "the exact held grid geometry was not visibly drawn in SVG");
      assert.deepEqual(Object.keys(readouts), Object.keys(expected.readouts));
      for (const [key, readout] of Object.entries(readouts)) {
        assert.deepEqual(readout.source, source, "the readout belongs to a different held image");
        // A late modality value may append to the same region string. Preserve
        // the standing readout and require its exact region prefix on screen.
        assert(readout.visible && readout.text.startsWith(expected.readouts[key]),
          "the acquired ETDRS region readout was not visible");
      }
    } else {
      assert.deepEqual([after.nodeCount, after.points, readouts], [0, [], {}], "the named refusal left a visible grid");
    }
  }
}

export async function createEtdrsReceipt({ runId, viewerUrl, binary, assets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const binarySha256 = hash(await readFile(binary));
  const witness = { cases: {} };
  return {
    async before(page, kind) {
      if (kind === "l") witness.control = await observeImagesControl(page, viewerUrl, page, etdrsCase.control);
      witness.cases[kind] = { before: await scene(page, false), readouts: {} };
    },
    async read(page, kind, key) {
      const { source, readout } = await scene(page, true);
      witness.cases[kind].readouts[key] = { source, ...readout };
    },
    async after(page, kind) { witness.cases[kind].after = await scene(page, false); },
    async finish(placement) {
      witness.placement = placement;
      verifyEtdrsWitness(witness);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      assert.equal(hash(await readFile(binary)), binarySha256);
      const { invocation, case: name } = etdrsCase;
      console.log(receiptPrefix + JSON.stringify({ invocation, name, runId, binarySha256, servedAssetsSha256, witness,
        fullSummarySha256: hash(completion) }));
    },
  };
}

export function normalizeEtdrs(stdout, { before, after, status, signal }) {
  assert.deepEqual([status, signal], [0, null]);
  assert.deepEqual(after, before, "ETDRS binding changed");
  const { workflow, invocation, script, case: name, source, control, providerScope } = etdrsCase;
  assert.deepEqual([before.invocation, before.script, before.pilot], [invocation, script, false]);
  assert.match(before.tree, /^[0-9a-f]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const lines = stdout.split(/\r?\n/u);
  const packets = lines.filter(line => line.startsWith(receiptPrefix));
  assert.equal(packets.length, 1);
  assert(lines.indexOf(completion) >= 0 && lines.indexOf(completion) < lines.indexOf(packets[0]) &&
    lines.indexOf(completion) === lines.lastIndexOf(completion), "missing unique completed standing ETDRS result");
  const record = JSON.parse(packets[0].slice(receiptPrefix.length));
  assert.deepEqual([record.invocation, record.name, record.fullSummarySha256], [invocation, name, hash(completion)]);
  for (const key of ["runId", "binarySha256", "servedAssetsSha256"]) assert.equal(record[key], before[key]);
  verifyEtdrsWitness(record.witness);
  return { binding: before, viewerEvidence: [{ workflow, invocation, case: name, control, source, providerScope,
    tree: before.tree, artifactDigest: before.artifactDigest, exit: status, visible: true, enabled: true, settled: true,
    forced: false, outcome: "observed", acquisitionScope: "full-standing",
    fullSummarySha256: record.fullSummarySha256, routeWitness: record.witness }], scopedObservations: [] };
}
