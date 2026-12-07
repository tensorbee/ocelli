import assert from "node:assert/strict";
import { betweenLifecyclePrefix, normalizeBetweenLifecycle } from "./between-lifecycle-case-receipts.mjs";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const remoteMprControl = '.cell.active .mpr-bar viewer-select:has(.mpr-select) button[role="combobox"]';
export const betweenMprControl = "[data-between-slices]";
const invocation = "mpr/default";
const script = "examples/folder-viewer/tests/browser/mpr.mjs";
const workflow = "mpr-dicomweb";
const caseName = "remote-acquired-sagittal-plane";
export const localMprCase = Object.freeze({
  workflow: "mpr-local", invocation, script, case: "folder-coronal-six-fitted-pixels",
  control: remoteMprControl, source: "local",
});
export const presetControl = "#mpr-preset";
export const presetCases = { local: "folder-mpr-preset-three-planes", dicomweb: "dicomweb-mpr-preset-three-planes" };

// Named-plane centres are floor(extent / 2), with superior at the top of
// Sagittal and Coronal. The fixture modality ramp is 10*column + 20*k.
// These bytes use the entry window LINEAR 40/400. Sagittal holds column 24,
// where even the bottom slice is saturated; require opaque white in both rows.
export function mprPresetTargets(source) {
  assert.ok(Object.hasOwn(presetCases, source));
  const remote = source === "dicomweb";
  const h = remote ? 4 : 20, dx = remote ? 1.5 : 1, dy = remote ? 2 : 1;
  return [
    { mode: 1, index: h / 2, grid: [48, 32, dx, dy],
      samples: [[0, 16, remote ? 128 : 230], [16, 16, remote ? 230 : 255]] },
    { mode: 2, index: 24, grid: [32, h, dy, 5],
      samples: [[8, 0, 255], [24, h - 1, 255]] },
    { mode: 3, index: 16, grid: [48, h, dx, 5],
      samples: [[0, h - 1, 102], [16, h - 1, 205], [0, 0, remote ? 141 : 255]] },
  ];
}

export function verifyMprPresetWitness(witness, source) {
  const { start, layout, planes, devices } = witness;
  assert.deepEqual(start, { source, seriesUid: "2.25.2031101", stack: true, frame: source === "dicomweb" ? 0 : null });
  assert.deepEqual(layout, [3, 1]);
  assert.equal(planes?.length, 3, "missing three visible preset canvases");
  assert.ok(Array.isArray(devices));
  for (const [viewport, target] of mprPresetTargets(source).entries()) {
    const { publication, provider, samples } = planes[viewport];
    assert.ok(publication?.visible === true && publication.settled === true);
    assert.equal(publication.source, source, "preset accepted another source");
    assert.equal(publication.seriesUid, start.seriesUid);
    assert.equal(publication.viewport, viewport);
    assert.ok([publication.generation, publication.series, publication.residency, publication.replyId,
      publication.latest].every(positive) && publication.latest >= publication.replyId);
    assert.deepEqual([publication.series, publication.residency],
      [planes[0].publication.series, planes[0].publication.residency], "preset cells lost their shared residency");
    assert.deepEqual(publication.grid, target.grid);
    assert.deepEqual(publication.stamp, { mode: target.mode, index: target.index });
    assert.deepEqual(publication.window, { center: 40, width: 400, fn: "LINEAR" });
    assert.ok(publication.extent?.length === 2 && publication.extent.every(positive));
    assert.deepEqual(publication.event, { viewport, mode: target.mode, index: target.index,
      residency: publication.residency, slabThickness: 0 });
    assert.deepEqual(samples, target.samples.map(([column, row, byte]) =>
      ({ column, row, rgba: [byte, byte, byte, 255] })), "preset physical pixel oracle differs");
    if (provider) {
      assert.equal(provider.kind, "provider");
      assert.deepEqual(identity(provider), identity(publication), "preset renderer belongs to another cell owner");
      assert.ok(Object.hasOwn(providerByTier, provider.tier));
      assert.equal(publication.gpu, provider.tier === "C" ? 0 : 1);
    }
  }
  const tiers = planes.map(plane => plane.provider?.tier);
  if (tiers.includes(undefined)) return { reason: "addressed provider observation missing for a preset viewport" };
  assert.equal(new Set(tiers).size, 1, "shared preset has inconsistent providers");
  return validateDevice(tiers[0], devices);
}

export function createMprPresetObserver(options, source) {
  assert.ok(Object.hasOwn(presetCases, source));
  return createMprObserver(options, presetCases[source], presetControl, witness => verifyMprPresetWitness(witness, source));
}

const digest = /^[a-f0-9]{64}$/;
const nonce = /^[a-f0-9]{32}$/;
const bitmapId = /^[1-9]\d*x[1-9]\d*:[a-f0-9]+$/;
const positive = value => Number.isSafeInteger(value) && value > 0;
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const providerByTier = { A: "webgpu", B: "webgl2", C: "cpu" };

function identity(facts) {
  return [facts.viewport, facts.generation, facts.series, facts.residency];
}

function verifyPlane(sample, role, grid) {
  assert.equal(sample?.role, role);
  const { facts, bitmap, row, fingerprint, provider } = sample;
  assert.ok(facts?.remote === true && facts.visible === true && facts.settled === true && facts.thickness === 0,
    "matched DICOMweb plane was not settled and visible");
  assert.ok(facts.viewport === 0 && positive(facts.generation) && positive(facts.series) && positive(facts.residency),
    "missing remote viewport ownership");
  assert.equal(facts.mode, role);
  assert.deepEqual(facts.grid, grid, "wrong physically selected plane geometry");
  assert.ok(positive(bitmap?.width) && positive(bitmap.height) && positive(bitmap.distinct),
    "missing physical plane canvas readback");
  assert.ok(row?.length === 8 && row.every(byte => Number.isInteger(byte) && byte >= 0 && byte <= 255),
    "missing physical plane centre-row probes");
  assert.match(fingerprint, bitmapId);
  if (provider !== null) {
    assert.equal(provider?.kind, "provider", "invalid addressed device proof");
    assert.deepEqual(identity(provider), identity(facts), "device proof belongs to another remote owner");
    assert.ok(Object.hasOwn(providerByTier, provider.tier), "unrecognized addressed provider");
    assert.equal(facts.gpu, provider.tier === "C" ? 0 : 1, "resolved provider disagrees with the cell bind");
  }
}

export function verifyRemoteMprWitness(witness) {
  const { acquired, sagittal, selectedProbe, scrubByte, windowFingerprint, devices } = witness;
  verifyPlane(acquired, "acquired", [48, 32, 1.5, 2]);
  verifyPlane(sagittal, "sagittal", [32, 4, 2, 5]);
  assert.deepEqual(identity(acquired.facts), identity(sagittal.facts), "plane change lost its DICOMweb owner");
  assert.equal(acquired.facts.index, 2);
  assert.ok(new Set(acquired.row).size > 1, "the accepted acquired plane was blank or uniform");
  assert.notEqual(acquired.fingerprint, sagittal.fingerprint, "physical plane did not change");
  assert.deepEqual(selectedProbe, { value: 40, patientZ: 10 });
  assert.equal(scrubByte, 20);
  assert.ok(windowFingerprint?.length === 2 && windowFingerprint.every(value => bitmapId.test(value)) &&
    windowFingerprint[0] !== windowFingerprint[1], "remote window did not repaint the visible plane");
  const tier = acquired.provider?.tier;
  if (!tier || !sagittal.provider) return { reason: "addressed volume-worker provider observation missing" };
  assert.equal(sagittal.provider.tier, tier, "provider changed between the two correlated planes");
  return validateDevice(tier, devices);
}

export function verifyLocalMprWitness(witness) {
  const { start, publication, provider, devices, bytes } = witness;
  assert.deepEqual(start, { local: true, seriesUid: "2.25.2031101", mode: null }, "expected the actual Folder Stack entry");
  assert(Array.isArray(devices) && devices.some(line => /^\[gpucount\] (installed|absent)$/.test(line)));
  if (witness.absence !== undefined) {
    assert.equal(witness.absence, "the addressed Coronal pixel path did not acquire WebGPU");
    assert(witness.cpuBind === true && !devices.some(line => /device ok| resolved$/.test(line)));
    assert.equal(publication, undefined);
    assert.equal(provider, undefined);
    assert.equal(bytes, undefined);
    return { reason: witness.absence };
  }
  assert(publication?.local === true && publication.visible === true && publication.settled === true,
    "missing settled local Coronal canvas");
  assert.deepEqual([publication.seriesUid, publication.viewport, publication.gpu], ["2.25.2031101", 0, 1]);
  assert([publication.generation, publication.series, publication.residency, publication.replyId,
    publication.latest].every(positive) && publication.latest >= publication.replyId);
  assert.deepEqual(publication.grid, [48, 20, 1, 5]);
  assert.deepEqual(publication.stamp, { mode: 3, index: 16 });
  assert(publication.extent.length === 2 && publication.extent.every(positive));
  assert.deepEqual(publication.event, { viewport: 0, mode: 3, index: 16,
    residency: publication.residency, slabThickness: 0 });
  assert.deepEqual(bytes, [102, 205, 255, 255, 217, 255], "Coronal physical pixel oracle differs");
  if (!provider) return { reason: "addressed local Coronal renderer observation missing" };
  assert.equal(provider.kind, "provider");
  assert.deepEqual(identity(provider), identity(publication), "renderer belongs to another local Coronal owner");
  assert.equal(provider.tier, "A", "the ordinary Coronal device check can qualify only observed WebGPU");
  return validateDevice(provider.tier, devices);
}

export function createLocalMprObserver(options) {
  return createMprObserver(options, localMprCase.case, localMprCase.control, verifyLocalMprWitness);
}

const fractionalCases = {
  local: { name: "local-acquired-between-slices", uid: "2.25.2619.1", grid: [48, 32, 1, 1], index: 0 },
  dicomweb: { name: "remote-acquired-between-slices", uid: "2.25.2031101", grid: [48, 32, 1.5, 2], index: 2 },
};

export function verifyFractionalMprWitness(witness, source) {
  const expected = fractionalCases[source];
  assert.ok(expected, "unrecognized fractional source");
  const { start, fractional, restored, devices } = witness;
  for (const [sample, role, mode, index] of [
    [start, "start", 0, expected.index], [fractional, "fractional", 5, 0.5],
    [restored, "restored", 0, expected.index],
  ]) {
    assert.equal(sample?.role, role);
    const { facts, provider, fingerprint, bitmap, patientPixels } = sample;
    assert.ok(facts?.visible === true && facts.settled === true && facts.mode === "acquired" && facts.thickness === 0,
      "acquired plane was not visible and settled");
    assert.equal(facts.remote, source === "dicomweb");
    assert.equal(facts.sourceUid, expected.uid, "wrong admitted DICOM series");
    assert.ok(facts.viewport === 0 && positive(facts.generation) && positive(facts.series) && positive(facts.residency));
    assert.deepEqual(identity(facts), identity(start.facts), "acquired fractional owner changed");
    assert.deepEqual(facts.grid, expected.grid, "wrong acquired grid");
    assert.deepEqual(facts.wire, { mode, index }, "wrong acquired presentation stamp");
    assert.ok(positive(bitmap?.width) && positive(bitmap.height) && positive(bitmap.distinct));
    assert.match(fingerprint, bitmapId);
    assert.deepEqual(patientPixels?.extent, [bitmap.width, bitmap.height], "patient probes used a stale bitmap extent");
    assert.deepEqual(patientPixels.samples.map(({ column, row }) => [column, row]),
      [[0, 16], [2, 16], [5, 16], [8, 16]], "wrong patient-grid sample centres");
    for (const { rgba } of patientPixels.samples) {
      assert.ok(rgba.length === 4 && rgba[3] === 255 && rgba[0] === rgba[1] && rgba[1] === rgba[2] &&
        Number.isInteger(rgba[0]) && rgba[0] >= 0 && rgba[0] <= 255, "invalid visible opaque grayscale pixel");
    }
    if (provider !== null) {
      assert.equal(provider?.kind, "provider");
      assert.deepEqual(identity(provider), identity(facts), "provider belongs to another acquired owner");
      assert.ok(Object.hasOwn(providerByTier, provider.tier));
      assert.equal(facts.gpu, provider.tier === "C" ? 0 : 1, "provider disagrees with the acquired bind");
    }
  }
  const pixelValues = sample => sample.patientPixels.samples.map(({ rgba }) => rgba[0]);
  const initialValues = pixelValues(start);
  const fractionalValues = pixelValues(fractional);
  const restoredValues = pixelValues(restored);
  assert.notDeepEqual(fractionalValues, initialValues, "fraction did not repaint the visible patient-grid samples");
  assert.deepEqual(restoredValues, initialValues, "clearing Between slices did not restore the acquired patient-grid samples");
  assert.equal(start.facts.acquired, null);
  assert.equal(restored.facts.acquired, null);
  if (source === "local") {
    assert.deepEqual(fractional.facts.acquired, { spatialIndex: 0.5, origin: [11, 13, 5], slicePositionMm: 5 });
    assert.deepEqual(initialValues, Array(4).fill(223));
    assert.deepEqual(fractionalValues, Array(4).fill(191));
    assert.deepEqual(witness.localRgba, [[223, 223, 223, 255], [191, 191, 191, 255], [223, 223, 223, 255]]);
    assert.deepEqual(witness.fractionalProbe, { value: 101.5, patientZ: 5 });
  } else {
    assert.deepEqual(fractional.facts.acquired, { spatialIndex: 0.5, origin: [0, 0, 2.5], slicePositionMm: 2.5 });
    assert.ok(initialValues.every((value, index) => index === 0 || value > initialValues[index - 1]) &&
      fractionalValues.every((value, index) => index === 0 || value > fractionalValues[index - 1]),
    "the DICOMweb patient-grid samples lost their visible source ramp");
    assert.deepEqual(witness.probes, [{ value: 40, patientZ: 10 }, { value: 10, patientZ: 2.5 }, { value: 40, patientZ: 10 }]);
    assert.deepEqual(witness.retrievals, [4, 4], "fraction replaced or refetched the DICOMweb cohort");
  }
  const tier = start.provider?.tier;
  if (!tier || !fractional.provider || !restored.provider) {
    return { reason: "addressed fractional volume-worker provider observation missing" };
  }
  assert.equal(fractional.provider.tier, tier, "provider changed during the fractional presentation");
  assert.equal(restored.provider.tier, tier, "provider changed during acquired restoration");
  return validateDevice(tier, devices);
}

function validateDevice(tier, devices) {
  const device = tier === "A" ? devices.some(row => /^\[gpucount\] device ok(?: |$)/.test(row)) :
    tier === "B" ? devices.some(row => /^\[gpucount\] WebGL2 .+/.test(row) &&
      !/swiftshader|llvmpipe|software/i.test(row)) : true;
  if (!device) return { reason: "physical adapter evidence missing for resolved tier " + tier };
  return { tier, provider: providerByTier[tier] };
}

export function createRemoteMprObserver(options) {
  return createMprObserver(options, caseName, remoteMprControl, verifyRemoteMprWitness);
}

export function createFractionalMprObserver(options, source) {
  assert.ok(Object.hasOwn(fractionalCases, source));
  return createMprObserver(options, fractionalCases[source].name, betweenMprControl,
    witness => verifyFractionalMprWitness(witness, source));
}

async function createMprObserver({ runId, assets, binary, viewerUrl, observeControl,
  readServed = observeServedAssets }, name, selector, verify) {
  assert.match(runId, nonce);
  assert.match(assets["/volume-worker.js"], digest);
  const servedAssetsSha256 = await readServed(viewerUrl, assets);
  let control, witness;
  return {
    verifyWorker(source) {
      assert.equal(hash(source), assets["/volume-worker.js"], "unmodified volume-worker source hash drift");
    },
    async reach(page, scope = page) {
      assert(!control, "duplicate remote Plane action");
      control = await observeControl(page, viewerUrl, scope, selector);
    },
    settle(observation) {
      assert(control && !witness, "remote Plane action was not reached");
      verify(observation);
      witness = observation;
    },
    async finish(print = console.log) {
      assert(witness, "remote Plane action did not settle");
      assert.equal(await readServed(viewerUrl, assets), servedAssetsSha256, "remote MPR served assets changed");
      const binarySha256 = hash(await readFile(binary));
      print(receiptPrefix + JSON.stringify({
        runId, invocation, name, binarySha256, servedAssetsSha256, control, witness,
      }));
    },
  };
}

export function normalizeRemoteMpr(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "remote MPR did not pass directly");
  assert.equal(signal, null, "remote MPR was interrupted");
  assert.deepEqual(before, after, "remote MPR source or artifact binding changed");
  assert.equal(before.script, script);
  assert.equal(before.invocation, invocation);
  assert.match(before.tree, /^[a-f0-9]{40}$/);
  assert.match(before.runId, nonce);
  for (const field of ["artifactDigest", "binarySha256", "scriptSha256", "servedAssetsSha256"]) {
    assert.match(before[field], digest);
  }
  const entries = stdout.split(/\r?\n/).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  const names = entries.map(entry => entry.name);
  assert.equal(new Set(names).size, entries.length, "duplicate MPR case");
  const legacy = [caseName, ...Object.values(fractionalCases).map(item => item.name)];
  const complete = [...legacy, localMprCase.case];
  const expected = entries.length === 1 ? [caseName] : entries.length === 3 ? legacy :
    entries.length === 6 ? [...complete, ...Object.values(presetCases)] : complete;
  assert.deepEqual([...new Set(names)].sort(), expected.sort(),
    "expected the remote-acquired-sagittal-plane alone or a supported complete three, four, or six-case MPR set");
  const viewerEvidence = [];
  const scopedObservations = [];
  for (const entry of entries) {
    for (const field of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) {
      assert.equal(entry[field], before[field], "MPR case belongs to another binding");
    }
    const local = entry.name === localMprCase.case;
    const presetSource = Object.keys(presetCases).find(key => presetCases[key] === entry.name);
    const fractional = !local && !presetSource && entry.name !== caseName;
    const source = presetSource || (local ? "local" : fractional
      ? Object.keys(fractionalCases).find(key => fractionalCases[key].name === entry.name) : "dicomweb");
    const control = presetSource ? presetControl : fractional ? betweenMprControl : remoteMprControl;
    assert.deepEqual(entry.control, { selector: control, visible: true, enabled: true },
      presetSource ? "the actual MPR preset was not observed" : fractional
        ? "the actual Between slices toolbar action was not observed" : "the actual Plane toolbar action was not observed");
    const provider = presetSource ? verifyMprPresetWitness(entry.witness, source) :
      local ? verifyLocalMprWitness(entry.witness) :
      fractional ? verifyFractionalMprWitness(entry.witness, source) : verifyRemoteMprWitness(entry.witness);
    const row = { workflow: presetSource ? "mpr-preset" :
      local ? localMprCase.workflow : fractional ? "acquired-between-slices" : workflow,
      invocation, case: entry.name, source, control, tree: before.tree, artifactDigest: before.artifactDigest,
      exit: status, settled: true, visible: true, enabled: true, forced: false,
      outcome: (local || presetSource) && !provider.tier ? "unmeasured" : "observed",
      ...((local || presetSource) && { routeWitness: entry.witness }) };
    if (before.executionScope === "hosted-cpu") {
      assert(local ? entry.witness.absence !== undefined : provider.tier === "C", "hosted MPR must attest its CPU path");
      if (source === "dicomweb") {
        scopedObservations.push({ ...row, outcome: "unmeasured",
          reason: "the checked CPU route leaves the declared GPU workflow pending on the equipped host" });
        continue;
      }
    }
    (provider.tier ? viewerEvidence : scopedObservations).push({ ...row, ...provider });
  }
  if (stdout.split(/\r?\n/u).some(line => line.startsWith(betweenLifecyclePrefix))) {
    const lifecycle = normalizeBetweenLifecycle(stdout, { before, after, status, signal });
    scopedObservations.push(...lifecycle.scopedObservations);
  }
  return { binding: { ...before }, viewerEvidence, scopedObservations };
}
