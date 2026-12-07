import assert from "node:assert/strict";
import { test } from "node:test";
import { createCursorObserver, normalizeNativeCursor, verifyNativeCursorWitness, mprCursorCase } from "./cursor-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";
import { fileURLToPath } from "node:url";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";

const binary = fileURLToPath(import.meta.url);
const binding = { invocation: "cursor/default", script: "examples/folder-viewer/tests/browser/cursor.mjs",
  runId: "a".repeat(32), artifactDigest: "b".repeat(64), tree: "c".repeat(40),
  scriptSha256: "d".repeat(64), binarySha256: createHash("sha256").update(await readFile(binary)).digest("hex"),
  servedAssetsSha256: "f".repeat(64) };
const direct = { before: binding, after: { ...binding }, signal: null, status: 0 };
const control = { selector: "#toggle-cursor", visible: true, enabled: true };
const hidden = { hidden: true, children: 0 };
const uid = "2.25.252000";

function witness() {
  const row = Array.from({ length: 32 }, (_, index) => [index + 40, index + 40, index + 40, 255]).flat();
  const raster = (cell, shown, seriesUid, sopUid) => ({ cell, shown, seriesUid, sopUid,
    frameOfReferenceUid: uid, extent: [32, 32], row: [...row] });
  return {
    native: 200, primaryRequests: 1, pressed: "true", head: { kind: "source", cell: 0, frameUid: uid, page: [16.5, 12.5] },
    patient: [16, 12, 0], answer: { cell: 1, shown: 2, x: 12.5, y: 31.5 }, shown: 2, targets: 1,
    layers: [{ ...hidden }, { hidden: false, children: 5, lines: [{}, {}, {}, {}], points: [{}] }],
    drawnPoint: { x: 12.5, y: 31.5 }, rasters: [raster(0, 0, "2.25.252001", "2.25.252010"),
      raster(1, 2, "2.25.252002", "2.25.252022")],
    thresholdShown: 3, cleared: [{ ...hidden }, { ...hidden }], offPressed: "false", offRequests: 0, workerMessages: 0,
  };
}
const packet = () => ({ ...binding, name: "local-stack-patient-cursor", control: { ...control }, witness: witness() });
const line = entry => receiptPrefix + JSON.stringify(entry);

test("the visible registered click and native source/target normalize to the local stack CPU row only", () => {
  const result = normalizeNativeCursor(line(packet()), direct);
  assert.deepEqual(result.viewerEvidence.map(row => [row.workflow, row.source, row.tier, row.provider, row.control]),
    [["patient-cursor-stack", "local", "C", "cpu", "#toggle-cursor"]]);
  assert.deepEqual(result.scopedObservations, []);
});

test("wrong patient point, slice, raster, view mode proxy or hidden glyph refuse evidence", () => {
  for (const [mutate, reason] of [
    [row => { row.patient[0] += 0.5; }, /wrong patient-space source/u],
    [row => { row.answer.shown = 1; }, /wrong nearest sagittal slice/u],
    [row => { row.answer.y = 30.5; }, /wrong sagittal plane projection/u],
    [row => { row.shown = 1; }, /target did not follow/u],
    [row => { row.rasters[1].sopUid = "2.25.252021"; }, /wrong painted native/u],
    [row => { row.rasters[1].row.fill(0); }, /no opaque gray native paint/u],
    [row => { row.drawnPoint.y = 32; }, /visible glyph belongs/u],
    [row => { row.layers[1].hidden = true; }, /missing actual visible target/u],
    [row => { row.workerMessages = 1; }, /must use the native stack path/u],
    [row => { row.cleared[1] = { hidden: false, children: 5 }; }, /off toggle left/u],
  ]) {
    const seen = witness();
    mutate(seen);
    assert.throws(() => verifyNativeCursorWitness(seen), reason);
  }
});

test("alternate actions, incomplete suites, interrupted children and stale artifacts refuse evidence", () => {
  const current = packet();
  assert.throws(() => normalizeNativeCursor(line(current), { ...direct, status: 1 }), /did not pass directly/u);
  assert.throws(() => normalizeNativeCursor(line(current), { ...direct, signal: "SIGTERM" }), /interrupted/u);
  assert.throws(() => normalizeNativeCursor("", direct), /expected registered local stack/u);
  assert.throws(() => normalizeNativeCursor(line(current), { ...direct, after: { ...binding, tree: "a".repeat(40) } }), /binding changed/u);
  current.control.enabled = false;
  assert.throws(() => normalizeNativeCursor(line(current), direct), /toggle was not observed/u);
  current.binarySha256 = "c".repeat(64);
  assert.throws(() => normalizeNativeCursor(line(current), direct), /belongs to another binding/u);
});

test("observer binds exact binary and twice-checked served assets after the real action and settlement", async () => {
  let reads = 0;
  let raw;
  const observer = await createCursorObserver({ runId: binding.runId, assets: {}, binary,
    viewerUrl: "http://127.0.0.1:43567", observeControl: async () => control,
    readServed: async () => { reads += 1; return binding.servedAssetsSha256; } });
  assert.throws(() => observer.settle(witness()), /action was not reached/u);
  await assert.rejects(observer.finish(), /did not settle/u);
  await observer.reach({});
  observer.settle(witness());
  await observer.finish(value => { raw = value; });
  assert.equal(reads, 2);
  assert.equal(normalizeNativeCursor(raw, direct).viewerEvidence[0].provider, "cpu");
});


function mprPacket() {
  const owners = [0, 1, 2].map(viewport => ({ viewport, generation: viewport + 3, series: 5 }));
  const plane = (owner, mode, index) => ({ ...owner, mode, index, residency: 7, local: true,
    visible: true, settled: true, gpu: 0, bind: { viewport: owner.viewport, generation: owner.generation, ok: true, gpu: 0 },
    samples: [[43, 43, 43, 255], [182, 182, 182, 255]] });
  const planes = indexes => ["axial", "sagittal", "coronal"].map((mode, i) => plane(owners[i], mode, indexes[i]));
  const target = (mode, index, pageX) => ({ mode, residencyId: 7, status: "moved", movedIndex: index,
    distanceMm: 0, pageX, pageY: 1.5 });
  return { ...binding, name: mprCursorCase.case, control: { ...control }, witness: {
    pressed: "true", followUp: { body: `point ${uid} 10 20 2`, status: 200, reply: { targets: [] } },
    initial: planes([2, 16, 16]), drawn: planes([2, 10, 20]),
    request: { kind: "cursor", id: 17, source: { ...owners[0], kind: "cell", column: 10, row: 20 },
      targets: owners.slice(1) },
    reply: { kind: "cursor", id: 17, ok: true, residencyId: 7, generation: 3, frame: uid,
      point: [10, 20, 2], targets: [target(2, 10, 20.5), target(3, 20, 10.5)] },
    dots: [{ viewport: 1, x: 20.5, y: 1.5 }, { viewport: 2, x: 10.5, y: 1.5 }],
    presented: [[1, 2, 10], [2, 3, 20]].map(([viewport, mode, index]) =>
      ({ kind: "presented", viewport, mode, index, residency: 7 })),
  } };
}

test("MPR receipt binds both moved planes to visible crosshairs and each addressed CPU binding", () => {
  const mpr = mprPacket();
  const stdout = () => [line(packet()), line(mpr)].join("\n");
  assert.deepEqual(normalizeNativeCursor(stdout(), direct).viewerEvidence.map(row => [row.workflow, row.tier]),
    [["patient-cursor-stack", "C"], [mprCursorCase.workflow, "C"]]);
  mpr.witness.drawn[2].bind.gpu = 1;
  const unmeasured = normalizeNativeCursor(stdout(), direct);
  assert.equal(unmeasured.viewerEvidence.length, 1);
  assert.equal(unmeasured.scopedObservations[0].outcome, "unmeasured");
  assert.ok(!Object.hasOwn(unmeasured.scopedObservations[0], "tier"));
});

test("MPR receipt refuses wrong ownership, a stale reply, absent paint and the wrong dot", () => {
  for (const mutate of [
    row => { row.drawn[1].bind.generation += 1; },
    row => { row.reply.id += 1; },
    row => { row.followUp.reply.targets.push({}); },
    row => { row.reply.targets[1].residencyId += 1; },
    row => { row.presented.pop(); },
    row => { row.dots[1].x += 1; },
    row => { row.drawn[0].samples = [[0, 0, 0, 0], [0, 0, 0, 0]]; },
  ]) {
    const mpr = mprPacket();
    mutate(mpr.witness);
    assert.throws(() => normalizeNativeCursor([line(packet()), line(mpr)].join("\n"), direct));
  }
  assert.throws(() => normalizeNativeCursor(line(mprPacket()), direct), /expected registered local stack/u);
});
