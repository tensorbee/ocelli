import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { normalizeNumericWindowLink, numericWindowLinkCase } from "./numeric-window-link-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const copy = value => JSON.parse(JSON.stringify(value));
const { invocation, script, case: name } = numericWindowLinkCase;
const before = { invocation, script, pilot: false, tree: "a".repeat(40), runId: "b".repeat(32),
  artifactDigest: "c".repeat(64), acquisitionDigest: "d".repeat(64), scriptSha256: "e".repeat(64),
  binarySha256: "f".repeat(64), servedAssetsSha256: "1".repeat(64) };
const attempt = { before, after: copy(before), status: 0, signal: null };
const markerLines = ["reset-pair-and-function: green", "file-row-pair: green", "region-focus-change: green",
  "window link sends the numeric window: all observed cases green"];
const initial = [0, 1].map(cell => ({ cell, file: cell === 0 ? "WL-A.dcm" : "WL-B.dcm",
  series: `2.25.27410${cell + 1}`, sop: `2.25.2740${cell + 1}`, frame: 0, index: 0, current: true, canvas2d: true,
  held: `held-${cell}`, revision: 1, extent: [32, 32], pixels: [[0, 0, 0, 255], [128, 128, 128, 255]] }));
const latest = initial.map(frame => ({ ...frame, revision: 2, pixels: [[0, 0, 0, 255], [87, 87, 87, 255]] }));
const nativeWindow = ["200", "1000", "LINEAR_EXACT"];
const packet = { invocation, name, runId: before.runId, binarySha256: before.binarySha256,
  servedAssetsSha256: before.servedAssetsSha256,
  fullSummarySha256: createHash("sha256").update(markerLines.join("\n")).digest("hex"),
  witness: { control: { selector: "#link-window", visible: true, enabled: true }, selected: ["false", "true"], initial, latest,
    sourceFocus: 0, targetCorner: "WW 1000  WL 200  manual", target: { path: "POST /preview", file: "held-1", frame: "0",
      requested: nativeWindow, status: 200, mime: "application/octet-stream", shape: [32, 32, 1], length: 1024,
      responseFrame: "0", responded: nativeWindow, pixels: [0, 87], indexed: false, preset: false } } };
const run = (row = packet, state = attempt, markers = markerLines) => normalizeNumericWindowLink(
  [...markers, receiptPrefix + JSON.stringify(row)].join("\n"), state);

test("physical numeric link qualifies only the held Folder CPU route under the completed standing command", () => {
  const result = run();
  assert.deepEqual(result.scopedObservations, []);
  assert.equal(result.viewerEvidence.length, 1);
  const receipt = result.viewerEvidence[0];
  assert.deepEqual([receipt.workflow, receipt.case, receipt.control, receipt.source, receipt.tier, receipt.provider],
    ["window-link-numeric", name, "#link-window", "local", "C", "cpu"]);
});

test("numeric link rejects a wrong held image, no repaint, index or preset, wrong VOI and native raster drift", () => {
  for (const change of [
    w => { w.control.visible = false; },
    w => { w.selected = ["true", "true"]; },
    w => { w.latest[1].held = "held-2"; },
    w => { w.latest[1].revision = 1; },
    w => { w.latest[0].canvas2d = false; },
    w => { w.latest[1].pixels[1] = [86, 86, 86, 255]; },
    w => { w.target.file = "held-0"; },
    w => { w.target.indexed = true; },
    w => { w.target.preset = true; },
    w => { w.target.responded[2] = "SIGMOID"; },
    w => { w.target.pixels[1] = 86; },
  ]) {
    const row = copy(packet);
    change(row.witness);
    assert.throws(() => run(row));
  }
  assert.throws(() => run(packet, attempt, markerLines.slice(0, -1)), /missing unique completed standing/u);
  const selftest = { ...before, invocation: "window-link/default" };
  assert.throws(() => run(packet, { ...attempt, before: selftest, after: selftest }));
  assert.throws(() => run(packet, { ...attempt, status: 1 }));
});
