import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { colourRegionCase, normalizeColourRegion } from "./colour-region-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const copy = value => JSON.parse(JSON.stringify(value));
const { invocation, script, case: name } = colourRegionCase;
const before = { invocation, script, pilot: false, tree: "a".repeat(40), runId: "b".repeat(32),
  artifactDigest: "c".repeat(64), acquisitionDigest: "d".repeat(64), scriptSha256: "e".repeat(64),
  binarySha256: "f".repeat(64), servedAssetsSha256: "1".repeat(64) };
const attempt = { before, after: copy(before), status: 0, signal: null };
const reset = "held colour region then reset: override null, held 1";
const regionPrefix = "colour region window: ";
const source = { id: "held-RGB", frame: "0", name: "rgb-region.dcm", generation: 25, regionFloor: 0 };
const region = { id: source.id, frame: source.frame, generation: source.generation, rect: "0.05,0.05,1.95,1.95", consumed: true,
  status: 200, result: { min: 18.596, max: 117.65, count: 4 } };
const corner = "WW 99.054  WL 68.123  region";
const standing = { source, region, previewCount: 1, corner };
const initial = { cell: 0, mode: "folder", frame: 0, series: "2.25.23910095", sop: "2.25.23900095", name: source.name,
  held: source.id, generation: 25, revision: 1, current: true, canvas2d: true, extent: [2, 2],
  pixels: [10, 20, 30, 255, 200, 100, 50, 255, 10, 20, 30, 255, 200, 100, 50, 255] };
const latest = { ...initial, revision: 2, pixels: [0, 4, 30, 255, 255, 212, 82, 255, 0, 4, 30, 255, 255, 212, 82, 255] };
const preview = { id: source.id, frame: source.frame, generation: source.generation, center: "68.123", width: "99.054",
  fn: "LINEAR", preset: null, invert: "0", status: 200, channels: "3", bytes: [0, 4, 30, 255, 212, 82, 0, 4, 30, 255, 212, 82],
  paintFloor: 12 };
const packet = { invocation, name, runId: before.runId, binarySha256: before.binarySha256,
  servedAssetsSha256: before.servedAssetsSha256, fullSummarySha256: createHash("sha256").update(reset).digest("hex"),
  witness: { control: { selector: "#tool-wlregion", visible: true, enabled: true }, initial, latest, standing, preview,
    paint: { serial: 13, cell: 0 }, window: { value: { center: 68.123, width: 99.054, fn: "LINEAR", from: "region" }, corner, fault: "" } } };
const run = (record = packet, state = attempt, lines = [regionPrefix + JSON.stringify(standing), reset]) => normalizeColourRegion(
  [...lines, receiptPrefix + JSON.stringify(record)].join("\n"), state);

test("the standing RGB region control binds real luminance, preview and canvas to one held CPU image", () => {
  const result = run();
  assert.deepEqual(result.scopedObservations, []);
  assert.equal(result.viewerEvidence.length, 1);
  const receipt = result.viewerEvidence[0];
  assert.deepEqual([receipt.workflow, receipt.case, receipt.control, receipt.source, receipt.tier, receipt.provider],
    ["window-colour-region", name, "#tool-wlregion", "local", "C", "cpu"]);
});

test("the colour region qualifier refuses old or wrong pixels, a different source or a missing standing result", () => {
  for (const change of [
    w => { w.control.visible = false; },
    w => { w.latest.held = "other-RGB"; },
    w => { w.latest.revision = w.initial.revision; },
    w => { w.latest.canvas2d = false; },
    w => { w.latest.pixels[1] = 5; },
    w => { w.standing.region.rect = ".5,0,2,2"; },
    w => { w.standing.region.result.max = 117.64; },
    w => { w.standing.region.consumed = false; },
    w => { w.preview.center = "68.124"; },
    w => { w.preview.bytes[5] = 81; },
    w => { w.paint.serial = w.preview.paintFloor; },
    w => { w.window.value.from = "manual"; },
  ]) {
    const row = copy(packet);
    change(row.witness);
    assert.throws(() => run(row));
  }
  assert.throws(() => run(packet, attempt, [regionPrefix + JSON.stringify(standing)]), /missing unique completed standing/u);
  assert.throws(() => run(packet, { ...attempt, status: 1 }));
});
