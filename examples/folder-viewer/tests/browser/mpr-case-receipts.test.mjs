import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import { createRemoteMprObserver, normalizeRemoteMpr, remoteMprControl, verifyRemoteMprWitness } from "./mpr-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const binary = fileURLToPath(import.meta.url);
const hash = value => createHash("sha256").update(value).digest("hex");
const binding = { tree: "a".repeat(40), artifactDigest: "b".repeat(64), scriptSha256: "c".repeat(64),
  binarySha256: hash(await readFile(binary)), servedAssetsSha256: "d".repeat(64), runId: "e".repeat(32),
  invocation: "mpr/default", script: "examples/folder-viewer/tests/browser/mpr.mjs" };
const control = { selector: remoteMprControl, visible: true, enabled: true };
const direct = { before: binding, after: { ...binding }, status: 0, signal: null };
const owner = { viewport: 0, generation: 4, series: 3, residency: 2 };
function witness(tier = "A") {
  const base = { ...owner, remote: true, visible: true, settled: true, thickness: 0, gpu: tier === "C" ? 0 : 1 };
  const provider = { kind: "provider", ...owner, tier };
  const bitmap = { width: 888, height: 666, distinct: 120 };
  return {
    acquired: { role: "acquired", facts: { ...base, mode: "acquired", index: 2, grid: [48, 32, 1.5, 2] },
      bitmap, row: [41, 66, 111, 180, 220, 255, 255, 255], fingerprint: "888x666:111a", provider: { ...provider } },
    sagittal: { role: "sagittal", facts: { ...base, mode: "sagittal", index: 24, grid: [32, 4, 2, 5] },
      bitmap, row: Array(8).fill(255), fingerprint: "888x666:ee1", provider: { ...provider } },
    selectedProbe: { value: 40, patientZ: 10 }, scrubByte: 20,
    windowFingerprint: ["888x666:1a", "888x666:1b"],
    devices: ["[gpucount] device ok volume", "[gpucount] WebGL2 ANGLE Apple"],
  };
}

const packet = value => ({ runId: binding.runId, invocation: binding.invocation, binarySha256: binding.binarySha256,
  servedAssetsSha256: binding.servedAssetsSha256, name: "remote-acquired-sagittal-plane", control, witness: value });
const line = value => receiptPrefix + JSON.stringify(value);

test("eligible packets normalize the observed provider and DICOMweb Plane action only", () => {
  for (const [tier, provider] of [["A", "webgpu"], ["B", "webgl2"], ["C", "cpu"]]) {
    const approved = normalizeRemoteMpr(line(packet(witness(tier))), direct);
    const [row] = approved.viewerEvidence;
    assert.deepEqual([row.workflow, row.invocation, row.tier, row.provider, row.source, row.control],
      ["mpr-dicomweb", "mpr/default", tier, provider, "dicomweb", remoteMprControl]);
    assert.deepEqual(approved.scopedObservations, []);
  }
});

test("hosted MPR verifies the CPU route without supplying the declared remote GPU verdict", () => {
  const hosted = { ...binding, executionScope: "hosted-cpu" };
  const acquired = { ...direct, before: hosted, after: { ...hosted } };
  const cpu = witness("C");
  cpu.devices = ["[gpucount] absent"];
  const output = normalizeRemoteMpr(line(packet(cpu)), acquired);
  assert.deepEqual(output.viewerEvidence, []);
  const [pending] = output.scopedObservations;
  assert.equal(pending.outcome, "unmeasured");
  assert.match(pending.reason, /checked CPU route.*pending/);
  assert.equal(pending.tier, undefined);
  assert.throws(() => normalizeRemoteMpr(line(packet(witness())), acquired), /must attest its CPU path/);
  cpu.sagittal.provider = null;
  assert.throws(() => normalizeRemoteMpr(line(packet(cpu)), acquired), /must attest its CPU path/);
});

test("a visible change with missing or software-only GPU proof stays scoped", () => {
  const missing = witness();
  missing.sagittal.provider = null;
  const output = normalizeRemoteMpr(line(packet(missing)), direct);
  assert.deepEqual(output.viewerEvidence, []);
  assert.equal(output.scopedObservations[0].tier, undefined);
  assert.match(output.scopedObservations[0].reason, /provider observation missing/);
  const software = witness("B");
  software.devices = ["[gpucount] WebGL2 SwiftShader"];
  assert.match(verifyRemoteMprWitness(software).reason, /physical adapter evidence missing/);
  const device = witness();
  device.devices = [];
  assert.match(verifyRemoteMprWitness(device).reason, /physical adapter evidence missing/);
});

test("wrong physical source stamp, footprint or rendered action clears no acceptance", () => {
  const cases = [
    [value => { value.sagittal.facts.remote = false; }, /DICOMweb plane was not settled/],
    [value => { value.sagittal.provider.residency = 9; }, /another remote owner/],
    [value => { value.sagittal.facts.gpu = 0; }, /disagrees with the cell bind/],
    [value => { value.sagittal.facts.grid[0] = 48; }, /plane geometry/],
    [value => { value.sagittal.fingerprint = value.acquired.fingerprint; }, /physical plane did not change/],
    [value => { value.acquired.row.fill(0); }, /blank or uniform/],
    [value => { value.windowFingerprint[1] = value.windowFingerprint[0]; }, /window did not repaint/],
    [value => { value.selectedProbe.patientZ = 0; }, /Expected values to be strictly deep-equal/],
  ];
  for (const [change, expected] of cases) {
    const seen = witness();
    change(seen);
    assert.throws(() => verifyRemoteMprWitness(seen), expected);
  }
});

test("nonzero exit, stale receipt, backing select or supplemental case fails", () => {
  const raw = packet(witness());
  assert.throws(() => normalizeRemoteMpr(line(raw), { ...direct, status: 1 }), /did not pass directly/);
  assert.throws(() => normalizeRemoteMpr(line(raw), { ...direct, after: { ...binding, tree: "1".repeat(40) } }),
    /binding changed/);
  assert.throws(() => normalizeRemoteMpr(line({ ...raw, runId: "0".repeat(32) }), direct), /another binding/);
  assert.throws(() => normalizeRemoteMpr(line({ ...raw, control: { ...control, selector: ".mpr-select" } }), direct),
    /actual Plane toolbar action/);
  assert.throws(() => normalizeRemoteMpr(line({ ...raw, name: "mpr-preset" }), direct), /remote-acquired-sagittal-plane/);
});

test("observer checks original worker bytes and emits only after settled visible action", async () => {
  const worker = "original selected worker source";
  let reads = 0;
  let output;
  const observer = await createRemoteMprObserver({
    runId: binding.runId, binary, viewerUrl: "http://localhost:3000", assets: { "/volume-worker.js": hash(worker) },
    observeControl: async (_page, _url, _scope, selector) => ({ ...control, selector }),
    readServed: async () => { reads += 1; return binding.servedAssetsSha256; },
  });
  assert.throws(() => observer.verifyWorker("different"), /unmodified volume-worker source hash drift/);
  observer.verifyWorker(worker);
  assert.throws(() => observer.settle(witness()), /action was not reached/);
  await assert.rejects(observer.finish(), /action did not settle/);
  await observer.reach({});
  observer.settle(witness());
  await observer.finish(record => { output = record; });
  assert.equal(reads, 2);
  assert.equal(normalizeRemoteMpr(output, direct).viewerEvidence[0].tier, "A");
});
