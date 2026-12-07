import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "cursor/default";
const script = "examples/folder-viewer/tests/browser/cursor.mjs";
const control = "#toggle-cursor";
const caseName = "local-stack-patient-cursor";
export const mprCursorCase = { workflow: "patient-cursor-mpr", invocation, script, control,
  case: "local-mpr-axial-point-to-two-named-planes" };
const digest = /^[0-9a-f]{64}$/u;
const nonce = /^[0-9a-f]{32}$/u;
const FRAME_OF_REFERENCE = "2.25.252000";
const noGlyph = layer => layer?.hidden === true || layer?.children === 0;
const near = (actual, expected, tolerance) => Number.isFinite(actual) && Math.abs(actual - expected) <= tolerance;

export function verifyNativeCursorWitness(witness) {
  assert.equal(witness.native, 200, "missing native cursor success");
  assert.equal(witness.primaryRequests, 1, "wrong native cursor request count");
  assert.equal(witness.pressed, "true");
  const { head, patient, answer, shown, layers, drawnPoint, rasters } = witness;
  assert.equal(head?.kind, "source");
  assert.equal(head.cell, 0);
  assert.equal(head.frameUid, FRAME_OF_REFERENCE);
  assert.ok(head.page.length === 2 && head.page.every(value => Number.isFinite(value) && value >= 0 && value < 32));
  // PS3.3 C.7.6.2.1.1. The source is axial slice 0. The sagittal
  // target moves along x in 8 mm steps and points its rows along -z.
  const [x, y] = head.page.map(value => value - 0.5);
  const sagittal = Math.max(0, Math.min(3, Math.floor((x + 4) / 8)));
  assert.deepEqual(patient, [x, y, 0], "wrong patient-space source point");
  assert.equal(witness.targets, 1);
  assert.equal(answer?.cell, 1);
  assert.equal(answer.shown, sagittal, "wrong nearest sagittal slice");
  assert.ok(near(answer.x, y + 0.5, 1e-9) && near(answer.y, 31.5, 1e-9), "wrong sagittal plane projection");
  assert.equal(shown, sagittal, "target did not follow the patient point");
  assert.ok(layers?.length === 2 && noGlyph(layers[0]));
  const target = layers[1];
  assert.ok(target.hidden === false && target.children === 5 && target.lines.length === 4 && target.points.length === 1,
    "missing actual visible target crosshair");
  assert.ok(near(drawnPoint?.x, answer.x, 1e-6) && near(drawnPoint?.y, answer.y, 1e-6),
    "visible glyph belongs to a different patient point");
  assert.equal(rasters.length, 2);
  for (const [raster, cell, seriesUid, sopUid, index] of [
    [rasters[0], 0, "2.25.252001", "2.25.252010", 0],
    [rasters[1], 1, "2.25.252002", "2.25.25202" + sagittal, sagittal],
  ]) {
    assert.deepEqual([raster.cell, raster.seriesUid, raster.sopUid, raster.shown], [cell, seriesUid, sopUid, index],
      "wrong painted native source or target");
    assert.equal(raster.frameOfReferenceUid, FRAME_OF_REFERENCE);
    assert.deepEqual(raster.extent, [32, 32]);
    assert.equal(raster.row.length, 128);
    const tones = new Set();
    for (let at = 0; at < raster.row.length; at += 4) {
      const [r, g, b, a] = raster.row.slice(at, at + 4);
      assert.ok(Number.isInteger(r) && r >= 0 && r <= 255 && r === g && g === b && a === 255,
        "no opaque gray native paint");
      tones.add(r);
    }
    assert.ok(tones.size > 1, "native canvas is uniform");
  }
  assert.equal(witness.thresholdShown, 3);
  assert.equal(witness.offPressed, "false");
  assert.ok(witness.cleared?.length === 2 && witness.cleared.every(noGlyph), "off toggle left a visible cursor");
  assert.equal(witness.offRequests, 0);
  assert.equal(witness.workerMessages, 0, "this witness must use the native stack path");
}

// PS3.3 C.7.6.2.1.1. The axial fixture names patient (10, 20, 2).
// Sagittal columns follow +y and coronal columns +x. Their first row is z=3.
export function verifyMprCursorWitness(witness) {
  const { initial, drawn, request, reply, dots, presented } = witness;
  assert.equal(witness.pressed, "true");
  // Even with no stack targets, the named MPR point is forwarded intact
  // to the native cursor endpoint. That reply must carry no stack targets.
  assert.equal(witness.followUp?.body, `point ${FRAME_OF_REFERENCE} 10 20 2`);
  assert.equal(witness.followUp.status, 200);
  assert.deepEqual(witness.followUp.reply, { targets: [] });
  assert.deepEqual(initial.map(row => row.index), [2, 16, 16]);
  assert.deepEqual(drawn.map(row => row.index), [2, 10, 20]);
  const owners = initial.map(({ viewport, generation, series }) => ({ viewport, generation, series }));
  assert.deepEqual(drawn.map(({ viewport, generation, series }) => ({ viewport, generation, series })), owners);
  const [axial, sagittal, coronal] = owners;
  assert.deepEqual(owners.map(row => row.viewport), [0, 1, 2]);
  assert.ok(owners.every(row => row.series === axial.series && Number.isSafeInteger(row.series) &&
    row.series > 0 && Number.isSafeInteger(row.generation) && row.generation > 0));
  const residency = initial[0].residency;
  assert.ok(Number.isSafeInteger(residency) && residency > 0);
  const modes = ["axial", "sagittal", "coronal"];
  for (const [index, plane] of drawn.entries()) {
    assert.equal(plane.mode, modes[index]);
    assert.equal(plane.residency, residency);
    assert.equal(initial[index].residency, residency);
    assert.equal(plane.local, true);
    assert.equal(plane.visible, true);
    assert.equal(plane.settled, true);
    assert.ok(plane.samples.length === 2 && plane.samples.some(sample => sample[0] > 0) &&
      plane.samples.every(([r, g, b, alpha]) => Number.isInteger(r) && r >= 0 && r <= 255 && r === g && r === b && alpha === 255),
    "missing visible opaque grayscale plane");
    assert.equal(plane.bind?.viewport, index);
    assert.equal(plane.bind?.generation, owners[index].generation);
    assert.equal(plane.bind?.ok, true);
  }
  assert.equal(request.kind, "cursor");
  assert.ok(Number.isSafeInteger(request.id) && request.id > 0);
  assert.deepEqual(request.source, { kind: "cell", ...axial, column: 10, row: 20 });
  assert.deepEqual(request.targets, [sagittal, coronal]);
  assert.equal(reply.kind, "cursor");
  assert.equal(reply.id, request.id);
  assert.equal(reply.ok, true);
  assert.equal(reply.residencyId, residency);
  assert.equal(reply.generation, axial.generation);
  assert.equal(reply.frame, FRAME_OF_REFERENCE);
  assert.deepEqual(reply.point, [10, 20, 2]);
  assert.equal(reply.targets.length, 2);
  assert.equal(dots.length, 2);
  for (const [offset, { viewport, mode, index, x }] of [
    { viewport: 1, mode: 2, index: 10, x: 20.5 }, { viewport: 2, mode: 3, index: 20, x: 10.5 },
  ].entries()) {
    const target = reply.targets[offset];
    assert.equal(target.residencyId, residency);
    assert.equal(target.mode, mode);
    assert.equal(target.status, "moved");
    assert.equal(target.movedIndex, index);
    assert.ok(near(target.distanceMm, 0, 1e-6));
    assert.ok(near(target.pageX, x, 1e-6) && near(target.pageY, 1.5, 1e-6));
    const dot = dots[offset];
    assert.equal(dot.viewport, viewport);
    assert.ok(near(dot?.x, x, 1e-6) && near(dot?.y, 1.5, 1e-6), "drawn crosshair mismatch");
    assert.ok(presented.some(event => event.kind === "presented" && event.viewport === viewport &&
      event.residency === residency && event.mode === mode && event.index === index),
    "missing fresh worker presentation for the moved target");
  }
  if (drawn.every(plane => plane.bind.gpu === 0 && plane.gpu === 0)) return { tier: "C", provider: "cpu" };
  return { reason: "Addressed CPU bindings were unavailable for all three visible MPR planes." };
}

export async function createCursorObserver({ runId, assets, binary, viewerUrl, observeControl,
  readServed = observeServedAssets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await readServed(viewerUrl, assets);
  let reached, witness, reachedMpr, mprWitness;
  return {
    async reach(page) {
      assert.ok(!reached, "duplicate local cursor toolbar action");
      reached = await observeControl(page, viewerUrl, page, control);
    },
    settle(observation) {
      assert.ok(reached && !witness, "local cursor action was not reached");
      verifyNativeCursorWitness(observation);
      witness = observation;
    },
    async reachMpr(page) {
      assert.ok(!reachedMpr, "duplicate linked MPR cursor action");
      reachedMpr = await observeControl(page, viewerUrl, page, control);
    },
    settleMpr(observation) {
      assert.ok(reachedMpr && !mprWitness);
      verifyMprCursorWitness(observation);
      mprWitness = observation;
    },
    async finish(print = console.log) {
      assert.ok(witness, "local cursor did not settle");
      assert.equal(await readServed(viewerUrl, assets), servedAssetsSha256, "cursor served assets changed");
      const binarySha256 = createHash("sha256").update(await readFile(binary)).digest("hex");
      print(receiptPrefix + JSON.stringify({
        runId, invocation, name: caseName, binarySha256, servedAssetsSha256, control: reached, witness,
      }));
      if (reachedMpr) {
        assert.ok(mprWitness, "linked MPR cursor did not settle");
        print(receiptPrefix + JSON.stringify({ runId, invocation, name: mprCursorCase.case, binarySha256,
          servedAssetsSha256, control: reachedMpr, witness: mprWitness }));
      }
    },
  };
}

export function normalizeNativeCursor(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "registered cursor suite did not pass directly");
  assert.equal(signal, null, "registered cursor suite was interrupted");
  assert.deepEqual(after, before, "cursor source or artifact binding changed");
  assert.equal(before.invocation, invocation);
  assert.equal(before.script, script);
  assert.match(before.tree, /^[0-9a-f]{40}$/u);
  assert.match(before.runId, nonce);
  for (const field of ["artifactDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[field], digest);
  }
  const entries = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  const names = entries.map(entry => entry.name);
  assert.deepEqual(names, entries.length === 1 ? [caseName] : [caseName, mprCursorCase.case],
    "expected registered local stack and optional MPR cursor cases");
  const viewerEvidence = [], scopedObservations = [];
  for (const entry of entries) {
    for (const key of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) {
      assert.equal(entry[key], before[key], "cursor case belongs to another binding");
    }
    assert.deepEqual(entry.control, { selector: control, visible: true, enabled: true }, "real linked cursor toggle was not observed");
    const mpr = entry.name === mprCursorCase.case;
    let provider = { tier: "C", provider: "cpu" };
    if (mpr) provider = verifyMprCursorWitness(entry.witness);
    else verifyNativeCursorWitness(entry.witness);
    const row = {
      invocation, case: entry.name, workflow: mpr ? mprCursorCase.workflow : "patient-cursor-stack",
      source: "local", control, tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
      settled: true, visible: true, enabled: true, forced: false, outcome: provider.tier ? "observed" : "unmeasured",
      ...(mpr && { routeWitness: entry.witness }), ...provider,
    };
    (provider.tier ? viewerEvidence : scopedObservations).push(row);
  }
  return { binding: { ...before }, viewerEvidence, scopedObservations };
}
