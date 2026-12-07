import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "marks-tools/default";
const script = "examples/folder-viewer/tests/browser/marks-tools.mjs";
const name = "folder-circle-native-statistics";
const selector = "#tool-circle";
export const circleRoiCase = { workflow: "roi-measurement-tools", invocation, script, case: name,
  control: selector, source: "local", tier: "C" };
const digest = /^[0-9a-f]{64}$/;
const nonce = /^[0-9a-f]{32}$/;
const grab = value => createHash("sha256").update(value).digest("hex");
const geometryTolerance = 1e-5;

export function verifyCircleRoi({ before, after, native, mark }) {
  assert.deepEqual(before, after, "circle did not retain its local image owner");
  assert.deepEqual([before.source, before.filename, before.series, before.viewport, before.frame, before.extent],
    ["local", "etdrs-l.dcm", "2.25.283020", 0, 0, [64, 48]]);
  assert.ok(typeof before.file === "string" && before.file.length > 0 && Number.isSafeInteger(before.generation) &&
    before.generation > 0 && before.shown && before.visibleCanvas2d, "held local Canvas2D frame is missing");
  const { result } = native;
  assert.deepEqual([native.method, native.path, native.status, native.file, native.frame, native.shape, native.source],
    ["POST", "/measure", 200, before.file, "0", "circle", "held"], "native measure did not use the held Folder frame");
  const points = native.points.trim().split(/\s+/u).map(point => point.split(",").map(Number));
  assert.ok(points.length === 2 && points.every(point => point.length === 2 && point.every(Number.isFinite)));
  const [[cx, cy], [x, y]] = points;
  const close = (observed, expected) => Math.abs(observed - expected) <= geometryTolerance;
  assert.ok(close(cx, 32) && close(cy, 24) && close(x, 35) && close(y, 24), "posted circle missed its physical gesture");
  assert.deepEqual([result.shape, result.frame, result.calibration],
    ["circle", 0, { source: "pixel-spacing", row_mm: 0.5, column_mm: 0.5 }]);
  const radiusPx = Math.hypot(x - cx, y - cy), radiusMm = radiusPx * 0.5;
  assert.ok(close(radiusPx, 3) && Math.abs(result.radius.value - radiusMm) < 1e-12 &&
    Math.abs(result.area.value - Math.PI * radiusMm ** 2) < 1e-12, "native millimetre radius or area differs");
  assert.deepEqual([result.radius.unit, result.radius.text, result.area.unit, result.area.text],
    ["mm", "1.5 mm", "mm²", "7.07 mm²"]);

  // The existing fixture has 40 above row 24 and 200 below it (identity
  // rescale). With the half-pixel sample convention and radius of 3 px,
  // the circle contains 16 centres in each band. No centre lies on the rim.
  assert.deepEqual(result.stats, { count: 32, padding_excluded: 0, unit: "unspecified", mean: 120, sd: 80, min: 40,
    max: 200, text: "mean 120.0 unspecified, SD 80.0 unspecified, min 40 unspecified, max 200 unspecified" });
  assert.equal(result.draw.kind, "ellipse");
  assert.ok(close(result.draw.cx, cx) && close(result.draw.cy, cy) &&
    close(result.draw.rx, radiusPx) && close(result.draw.ry, radiusPx), "native index-space circle differs");
  assert.deepEqual([mark.count, mark.type, mark.pending, mark.error, mark.visible], [1, "circle", false, "", true]);
  assert.deepEqual(mark.ellipse, [result.draw.cx, result.draw.cy, result.draw.rx, result.draw.ry],
    "visible SVG does not use the native ellipse");
  assert.deepEqual(mark.result, result, "visible mark belongs to another native reply");
  assert.equal(mark.label, [result.radius.text, result.area.text, result.stats.text].join(", "));
}

export async function createCircleRoiObserver({ runId, binary, viewerUrl, assets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  let control, observation;
  return {
    async reach(page) {
      assert(!control);
      control = await observeImagesControl(page, viewerUrl, page, selector);
    },
    settle(witness) {
      assert(control && !observation);
      verifyCircleRoi(witness);
      observation = witness;
    },
    async finish(print = console.log) {
      assert(observation, "circle geometry and native statistics did not settle");
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      const binarySha256 = grab(await readFile(binary));
      print(receiptPrefix + JSON.stringify({ runId, invocation, name, binarySha256, servedAssetsSha256,
        control, witness: observation }));
    },
  };
}

export function normalizeCircleRoi(stdout, { before, after, signal, status }) {
  assert.equal(status, 0, "registered marks suite failed directly");
  assert.equal(signal, null, "registered marks suite was interrupted");
  assert.deepEqual(before, after, "circle source or artifact binding changed");
  assert.deepEqual([before.invocation, before.script], [invocation, script]);
  assert.match(before.runId, nonce);
  assert.match(before.tree, /^[0-9a-f]{40}$/);
  for (const key of ["artifactDigest", "binarySha256", "servedAssetsSha256", "scriptSha256", "acquisitionDigest"]) {
    assert.match(before[key], digest);
  }
  const packets = stdout.split(/\r?\n/).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length))).filter(packet => packet.name === name);
  assert.equal(packets.length, 1, "expected one exact circle receipt");
  const [packet] = packets;
  for (const key of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) {
    assert.equal(packet[key], before[key], "circle belongs to a different binding");
  }
  assert.deepEqual(packet.control, { selector, visible: true, enabled: true }, "visible Circle ROI action was not observed");
  verifyCircleRoi(packet.witness);
  return { binding: { ...before }, viewerEvidence: [{
    workflow: "roi-measurement-tools", invocation, case: name, control: selector, source: "local",
    tier: "C", provider: "cpu", tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
    forced: false, outcome: "observed", visible: true, enabled: true, settled: true, routeWitness: packet.witness,
  }], scopedObservations: [] };
}
