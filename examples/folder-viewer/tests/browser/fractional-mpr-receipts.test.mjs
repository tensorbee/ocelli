import assert from "node:assert/strict";
import { test } from "node:test";
import { betweenMprControl, normalizeRemoteMpr, remoteMprControl, verifyFractionalMprWitness } from "./mpr-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const binding = { tree: "a".repeat(40), artifactDigest: "b".repeat(64), scriptSha256: "c".repeat(64),
  binarySha256: "d".repeat(64), servedAssetsSha256: "e".repeat(64), runId: "f".repeat(32),
  invocation: "mpr/default", script: "examples/folder-viewer/tests/browser/mpr.mjs" };
const direct = { before: binding, after: { ...binding }, status: 0, signal: null };
const owner = { viewport: 0, generation: 4, series: 3, residency: 2 };
const bitmap = { width: 888, height: 666, distinct: 120 };
const fingerprint = "888x666:111a";
const changed = "888x666:123b";
const physicalDevices = ["[gpucount] device ok volume", "[gpucount] WebGL2 ANGLE Apple"];

function point(index, origin) {
  return { spatialIndex: index, origin, slicePositionMm: origin[2] };
}

function physical(source = "local", tier = source === "local" ? "C" : "A") {
  const remote = source === "dicomweb";
  const grid = remote ? [48, 32, 1.5, 2] : [48, 32, 1, 1];
  const index = remote ? 2 : 0;
  const provider = { kind: "provider", ...owner, tier };
  const sample = (role, fraction) => ({
    role, bitmap: { ...bitmap }, fingerprint: fraction ? changed : fingerprint, provider: { ...provider },
    patientPixels: { extent: [bitmap.width, bitmap.height], samples: [0, 2, 5, 8].map((column, index) => {
      const byte = remote ? 110 + 5 * index - (fraction ? 20 : 0) : fraction ? 191 : 223;
      return { column, row: 16, rgba: [byte, byte, byte, 255] };
    }) },
    facts: { ...owner, remote, sourceUid: remote ? "2.25.2031101" : "2.25.2619.1",
      visible: true, settled: true, thickness: 0, mode: "acquired", gpu: tier === "C" ? 0 : 1, grid: [...grid],
      wire: { mode: fraction ? 5 : 0, index: fraction ? 0.5 : index },
      acquired: fraction ? point(0.5, remote ? [0, 0, 2.5] : [11, 13, 5]) : null },
  });
  return { start: sample("start", false), fractional: sample("fractional", true),
    restored: sample("restored", false), devices: [...physicalDevices],
    ...(remote ? { probes: [{ value: 40, patientZ: 10 }, { value: 10, patientZ: 2.5 }, { value: 40, patientZ: 10 }],
      retrievals: [4, 4] } : { localRgba: [[223, 223, 223, 255], [191, 191, 191, 255], [223, 223, 223, 255]],
      fractionalProbe: { value: 101.5, patientZ: 5 } }) };
}

function standing(tier = "A") {
  const sample = (role, index, grid) => ({ role, bitmap, row: [1, 2, 3, 4, 5, 6, 7, 8],
    facts: { ...owner, remote: true, visible: true, settled: true, mode: role, index, thickness: 0,
      gpu: tier === "C" ? 0 : 1, grid },
    provider: { ...owner, kind: "provider", tier }, fingerprint: role === "acquired" ? fingerprint : changed });
  return { acquired: sample("acquired", 2, [48, 32, 1.5, 2]), sagittal: sample("sagittal", 24, [32, 4, 2, 5]),
    selectedProbe: { value: 40, patientZ: 10 }, scrubByte: 20, windowFingerprint: [fingerprint, changed],
    devices: tier === "C" ? ["[gpucount] absent"] : physicalDevices };
}

function packet(name, witness, selector = betweenMprControl) {
  const { runId, invocation, binarySha256, servedAssetsSha256 } = binding;
  return { name, witness, runId, invocation, binarySha256, servedAssetsSha256,
    control: { selector, visible: true, enabled: true } };
}

const packets = () => [packet("local-acquired-between-slices", physical()),
  packet("remote-acquired-sagittal-plane", standing(), remoteMprControl),
  packet("remote-acquired-between-slices", physical("dicomweb"))];
const stdout = rows => rows.map(row => receiptPrefix + JSON.stringify(row)).join("\n");

test("separate same-invocation packets prove local Tier C and DICOMweb Tier A on the true checkbox", () => {
  const records = normalizeRemoteMpr(stdout(packets()), direct);
  assert.deepEqual(records.viewerEvidence.map(row => [row.workflow, row.source, row.tier, row.control]), [
    ["acquired-between-slices", "local", "C", betweenMprControl],
    ["mpr-dicomweb", "dicomweb", "A", remoteMprControl],
    ["acquired-between-slices", "dicomweb", "A", betweenMprControl],
  ]);
  assert.deepEqual(records.scopedObservations, []);
});

test("hosted Coronal requires the typed CPU bind rather than an unqualified GPU publication", () => {
  const hostedBinding = { ...binding, executionScope: "hosted-cpu" };
  const hosted = { ...direct, before: hostedBinding, after: { ...hostedBinding } };
  const shared = [packet("local-acquired-between-slices", physical()),
    packet("remote-acquired-sagittal-plane", standing("C"), remoteMprControl),
    packet("remote-acquired-between-slices", physical("dicomweb", "C"))];
  const normalize = witness => normalizeRemoteMpr(stdout([...shared,
    packet("folder-coronal-six-fitted-pixels", witness, remoteMprControl)]), hosted);
  const seriesUid = "2.25.2031101";
  const start = { local: true, seriesUid, mode: null };
  const absent = { start, devices: ["[gpucount] absent"], cpuBind: true,
    absence: "the addressed Coronal pixel path did not acquire WebGPU" };
  const [scoped] = normalize(absent).scopedObservations.filter(row => row.workflow === "mpr-local");
  assert.equal(scoped.outcome, "unmeasured");
  assert.equal(scoped.tier, undefined);
  assert.equal(scoped.reason, absent.absence);

  const gpu = { start, provider: { ...owner, kind: "provider", tier: "A" },
    devices: ["[gpucount] installed", "[gpucount] device ok volume"],
    publication: { ...owner, local: true, visible: true, settled: true, seriesUid, gpu: 1, replyId: 6, latest: 7,
      stamp: { mode: 3, index: 16 }, grid: [48, 20, 1, 5], extent: [448, 933],
      event: { viewport: 0, mode: 3, index: 16, residency: owner.residency, slabThickness: 0 } },
    bytes: [102, 205, 255, 255, 217, 255] };
  for (const invalid of [gpu, { ...gpu, provider: null },
    { ...gpu, devices: ["[gpucount] installed"] }, { ...gpu, provider: null, cpuBind: true }]) {
    assert.throws(() => normalize(invalid), /hosted MPR must attest its CPU path/);
  }
  assert.throws(() => normalize({ ...absent, provider: gpu.provider }));
});

test("wrong source, inherited generation, hidden plane, wrong pixel or missing restore refuses evidence", () => {
  for (const [mutate, reason] of [
    [row => { row.fractional.facts.sourceUid = "2.25.2619.2"; }, /wrong admitted DICOM series/u],
    [row => { row.fractional.facts.generation += 1; }, /fractional owner changed/u],
    [row => { row.fractional.facts.visible = false; }, /not visible and settled/u],
    [row => { row.fractional.facts.wire.mode = 0; }, /wrong acquired presentation stamp/u],
    [row => { row.localRgba[1][2] = 190; }, /not deep-equal|strictly deep-equal/u],
    [row => { row.restored.patientPixels.samples = row.fractional.patientPixels.samples; }, /did not restore/u],
    [row => { row.fractional.patientPixels.samples = row.start.patientPixels.samples; }, /did not repaint/u],
    [row => { row.restored.patientPixels.extent[1] -= 64; }, /stale bitmap extent/u],
    [row => { row.restored.patientPixels.samples[0].row = 15; }, /wrong patient-grid sample/u],
    [row => { row.restored.patientPixels.samples[0].rgba[3] = 0; }, /invalid visible opaque/u],
    [row => { row.restored.provider.residency += 1; }, /provider belongs to another/u],
  ]) {
    const witness = physical();
    mutate(witness);
    assert.throws(() => verifyFractionalMprWitness(witness, "local"), reason);
  }
});

test("the acquired source restored at a new backing extent retains the exact patient-grid values", () => {
  for (const source of ["local", "dicomweb"]) {
    const witness = physical(source);
    witness.start.bitmap = { width: 968, height: 709, distinct: 12 };
    witness.start.patientPixels.extent = [968, 709];
    witness.start.fingerprint = "968x709:e0ae083d";
    witness.restored.bitmap = { width: 968, height: 645, distinct: 12 };
    witness.restored.patientPixels.extent = [968, 645];
    witness.restored.fingerprint = "968x645:fd8803d";
    assert.ok(verifyFractionalMprWitness(witness, source).provider);
  }
});

test("remote interpolation requires its own exact patient midpoint and resident retrieval census", () => {
  const wrongProbe = physical("dicomweb");
  wrongProbe.probes[1].patientZ = 5;
  assert.throws(() => verifyFractionalMprWitness(wrongProbe, "dicomweb"), /strictly deep-equal/u);
  const reloaded = physical("dicomweb");
  reloaded.retrievals[1] += 1;
  assert.throws(() => verifyFractionalMprWitness(reloaded, "dicomweb"), /replaced or refetched/u);
});

test("missing tier, software-only GL and a GPU bit without a matching provider give no tier credit", () => {
  const noProvider = physical();
  noProvider.fractional.provider = null;
  assert.match(verifyFractionalMprWitness(noProvider, "local").reason, /observation missing/u);
  const emulated = physical("dicomweb", "B");
  emulated.devices = ["[gpucount] WebGL2 SwiftShader"];
  assert.match(verifyFractionalMprWitness(emulated, "dicomweb").reason, /physical adapter evidence missing/u);
  const bind = physical("dicomweb");
  bind.start.facts.gpu = 0;
  assert.throws(() => verifyFractionalMprWitness(bind, "dicomweb"), /disagrees with the acquired bind/u);
});

test("incomplete or duplicate cases, wrong checkbox, stale binding or interrupted invocation cannot normalize", () => {
  const all = packets();
  assert.throws(() => normalizeRemoteMpr(stdout(all.slice(0, 2)), direct), /complete three/u);
  assert.throws(() => normalizeRemoteMpr(stdout([...all, all[0]]), direct), /duplicate/u);
  assert.throws(() => normalizeRemoteMpr(stdout(all), { ...direct, status: 1 }), /did not pass directly/u);
  assert.throws(() => normalizeRemoteMpr(stdout(all), { ...direct, signal: "SIGTERM" }), /interrupted/u);
  all[0].control.selector = "[data-between-slices-position]";
  assert.throws(() => normalizeRemoteMpr(stdout(all), direct), /actual Between slices/u);
  all[0].runId = "a".repeat(32);
  assert.throws(() => normalizeRemoteMpr(stdout(all), direct), /belongs to another binding/u);
});
