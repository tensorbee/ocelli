import assert from "node:assert/strict";
import test from "node:test";
import { interpolationControl, normalizeInterpolation } from "./interpolation-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const sha = "a".repeat(64);
const before = { invocation: "interpolation/default", script: "examples/folder-viewer/tests/browser/interpolation.mjs",
  tree: "b".repeat(40), runId: "c".repeat(32), binarySha256: sha, servedAssetsSha256: sha, scriptSha256: sha,
  artifactDigest: sha, acquisitionDigest: sha };
const control = { selector: interpolationControl, visible: true, enabled: true };
const gray = value => [value, value, value, 255];

function records() {
  const folder = { identity: ["f246-a1.dcm", "2.25.246101", "2.25.246101", 0, 0],
    route: "folder-native-canvas-2d", held: "h", load: 1, mode: 0, paint: 2 };
  const local = { before: folder, after: { ...folder, mode: 1, paint: 3 },
    reply: { held: "h", frame: "0", mode: "1", status: 200, target: ["404", "404"], source: ["32", "32"] },
    geometry: { target: [404, 404], nearest: [32, 32], linear: [404, 404] },
    pixels: { nearest: [241, 253, 202, 85].map(gray), linear: [12, 13, 11, 0].map(gray),
      derived: [12, 13, 11, 0].map(gray), peerUnchanged: true } };
  const owner = (frame, mode, revision) => ({ route: "dicomweb-render-canvas", viewport: 0,
    identity: ["2.25.202001", "2.25.202002", "2.25.202005"], generation: 1, intent: frame + 1, frame, mode,
    stamp: { generation: 1, intent: frame + 1, frame, revision } });
  const nearest = owner(0, 0, 2), linear = owner(0, 1, 2), next = owner(1, 1, 4);
  const bind = ({ stamp }) => ({ ...stamp, adapterRequests: 0, webglContextAttempts: 0 });
  const remote = { nearest, linear, next, trials: [{ interpolation: 1, generation: 1 }, { interpolation: 1, generation: 2 }],
    pixels: { first: [1, 2, 3, 4, 5, 6, 7].map(gray), second: [250, 249, 248, 247, 246, 245, 244].map(gray),
      nearestSum: { width: 64, height: 64, sum: 1 }, linearSum: { width: 64, height: 64, sum: 2 },
      repeatedSum: { width: 64, height: 64, sum: 2 } },
    renderer: { linear: { ...bind(linear), revision: 3, trial: 1, mode: 1 }, next: bind(next) } };
  return [{ ...before, name: "folder-linear-and-nearest", control, witness: local },
    { ...before, name: "dicomweb-linear-frame-publication", control, witness: remote }];
}

const run = (packets, options) => normalizeInterpolation(packets.map(row => receiptPrefix + JSON.stringify(row)).join("\n"),
  { before, after: before, status: 0, signal: null, ...options });

test("both registered source cases use the public Radix control and exact CPU provenance", () => {
  const result = run(records());
  assert.deepEqual(result.scopedObservations, []);
  assert.deepEqual(result.viewerEvidence.map(row => [row.source, row.tier, row.provider]),
    [["local", "C", "cpu"], ["dicomweb", "C", "cpu"]]);
});

test("unknown or stale provider leaves physical DICOMweb evidence scoped with no tier", () => {
  for (const change of [
    row => { row.renderer = null; },
    row => { row.renderer.linear = null; },
    row => { row.renderer.linear.trial = 2; },
    row => { row.renderer.linear.generation += 1; },
    row => { row.renderer.linear.mode = 0; },
    row => { row.renderer.linear.revision = row.nearest.stamp.revision; },
    row => { row.renderer.next.webglContextAttempts = 1; },
    row => { row.renderer.next.intent += 1; },
  ]) {
    const packets = records();
    change(packets[1].witness);
    const result = run(packets);
    assert.deepEqual(result.viewerEvidence.map(row => row.source), ["local"]);
    const [scoped] = result.scopedObservations;
    assert.equal(scoped.source, "dicomweb");
    assert.equal(Object.hasOwn(scoped, "tier"), false);
  }
});

test("local canvas requires changed native paint, related held request and independent sample values", () => {
  for (const change of [
    row => { row.after.route = "generated"; },
    row => { row.after.held = "old"; },
    row => { row.after.paint = row.before.paint; },
    row => { row.reply.frame = "1"; },
    row => { row.reply.status = 404; },
    row => { row.geometry.linear = [32, 32]; },
    row => { row.pixels.nearest[0][0] = 0; },
    row => { row.pixels.linear[0][0] = 0; },
    row => { row.pixels.peerUnchanged = false; },
  ]) {
    const packets = records();
    change(packets[0].witness);
    assert.throws(() => run(packets));
  }
});

test("a different remote SOP, stale frame, missing blended ramp or repeated redraw refuses", () => {
  for (const change of [
    row => { row.next.identity[2] = "2.25.202007"; },
    row => { row.next.frame = 0; },
    row => { row.pixels.first.fill(gray(128)); },
    row => { row.pixels.repeatedSum.sum += 1; },
  ]) {
    const packets = records();
    change(packets[1].witness);
    assert.throws(() => run(packets));
  }
});

test("wrong control, duplicate and zero output or direct failed run refuse", () => {
  const packets = records();
  assert.throws(() => run(packets, { status: 1 }));
  assert.throws(() => run(packets, { signal: "SIGINT" }));
  assert.throws(() => run(packets, { after: { ...before, binarySha256: "d".repeat(64) } }));
  assert.throws(() => run([packets[0], packets[0]]));
  assert.throws(() => run([]));
  packets[1].control = { ...control, selector: ".interp-select" };
  assert.throws(() => run(packets));
});
