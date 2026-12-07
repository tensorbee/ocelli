import assert from "node:assert/strict";
import { test } from "node:test";
import { normalizeSlab } from "./slab-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

function fixture() {
  const digest = "a".repeat(64), runId = "b".repeat(32), invocation = "slab/default";
  const before = { invocation, runId, tree: "c".repeat(40), artifactDigest: digest, acquisitionDigest: digest,
    binarySha256: digest, scriptSha256: digest, servedAssetsSha256: digest,
    script: "examples/folder-viewer/tests/browser/slab.mjs" };
  const owner = { viewport: 0, generation: 2, series: 3, residency: 4 };
  const action = { selector: ".mpr-thickness", visible: true, enabled: true };
  const plane = { local: true, visible: true, mode: "axial", index: 6, thickness: 0, slab: false, gpu: 0 };
  const row = { invocation, runId, action, binarySha256: digest, servedAssetsSha256: digest };
  const records = [
    { ...row, tier: "A", name: "local-axial-four-blends", witness: {
      owner, provider: { owner: globalThis.structuredClone(owner), tier: "A" }, devices: ["installed", "device ok record"],
      frames: [51, 224, 32, 102].map((value, blend) => ({
        owner: globalThis.structuredClone(owner), requestId: 10 + blend,
        publication: { ...plane, gpu: 1, slab: true, thickness: 10, blend, replyId: 10 + blend },
        event: { viewport: 0, residency: 4, mode: 1, index: 6, slabThickness: 10 },
        bytes: [value, value, value], sampleCount: 3, stepMm: 5, maxThicknessMm: 50,
      })),
    } },
    { ...row, tier: "C", name: "local-axial-thick-slab-unavailable", witness: {
      owner, provider: { owner: globalThis.structuredClone(owner), tier: "C" }, devices: ["absent"], plane,
      request: { viewport: 0, generation: 2, series: 3, id: 8, thickness: 10, blend: 0, index: 6 },
      reply: { id: 8, viewport: 0, generation: 2, residency: 4, name: "tier-c-unavailable", code: 41, ok: false, hasMaximum: false },
      before: "1400x900:c0ffee", after: "1400x900:c0ffee",
    } },
  ];
  return { records, status: { before, after: { ...before }, status: 0, signal: null } };
}
const normalize = ({ records, status }) => normalizeSlab(records.map(row => receiptPrefix + JSON.stringify(row)).join("\n"), status);

test("standing local slab keeps GPU landmark values and forced CPU refusal distinct", () => {
  const { viewerEvidence, scopedObservations } = normalize(fixture());
  assert.deepEqual(viewerEvidence.map(row => [row.source, row.tier, row.outcome, row.forced]), [
    ["local", "A", "observed", false], ["local", "C", "refused", true],
  ]);
  assert.equal(viewerEvidence[1].refusal, "tier-c-unavailable");
  assert.deepEqual(scopedObservations, []);
});
for (const [name, change] of [
  ["invented Tier B", f => { f.records[0].tier = "B"; }],
  ["missing actual WebGPU device", f => { f.records[0].witness.devices = ["installed"]; }],
  ["draw belongs to another residency", f => { f.records[0].witness.frames[2].event.residency = 5; }],
  ["renderer belongs to another generation", f => { f.records[0].witness.provider.owner.generation = 8; }],
  ["stale blend publication", f => { f.records[0].witness.frames[3].publication.blend = 2; }],
  ["stale bitmap bytes", f => { f.records[0].witness.frames[3].bytes = [32, 32, 32]; }],
  ["changed sampling step", f => { f.records[0].witness.frames[3].stepMm = 6; }],
  ["refusal with changed canvas", f => { f.records[1].witness.after = "1400x900:face"; }],
  ["refusal from different render owner", f => { f.records[1].witness.reply.generation = 11; }],
  ["hidden control", f => { f.records[0].action.visible = false; }],
  ["duplicate receipt", f => { f.records[1] = f.records[0]; }],
  ["direct browser failure", f => { f.status.status = 1; }],
]) {
  test(`reject ${name}`, () => {
    const input = fixture();
    change(input);
    assert.throws(() => normalize(input));
  });
}

function forcedFixture() {
  const { records, status } = fixture();
  const invocation = "slab/tier-b";
  const physical = records[0];
  physical.invocation = invocation;
  physical.tier = "B";
  physical.name = "local-axial-four-blends-forced-webgl2";
  physical.witness.provider.tier = "B";
  physical.witness.devices = ["WebGPU disabled true", "WebGL2 ANGLE Metal Apple M4 Max"];
  physical.witness.forcedBindings = [{ viewport: 0, tier: "B", gpu: 1 }, { viewport: 1, tier: "B", gpu: 1 }];
  status.before.invocation = invocation;
  status.after.invocation = invocation;
  return { records: [physical], status };
}

test("the explicit physical Tier B run stays separate from ordinary positive or CPU refusal evidence", () => {
  const result = normalize(forcedFixture());
  assert.deepEqual(result.viewerEvidence, []);
  const [physical] = result.scopedObservations;
  assert.deepEqual([physical.invocation, physical.case, physical.source, physical.tier, physical.provider,
    physical.forced, physical.outcome], ["slab/tier-b", "local-axial-four-blends-forced-webgl2", "local",
    "B", "webgl2", true, "forced-physical-observed"]);
  const defaults = normalize(fixture());
  assert.deepEqual(defaults.viewerEvidence.map(row => [row.tier, row.outcome]), [["A", "observed"], ["C", "refused"]]);
});

test("an override without physical renderer, exact provider, real cells or four fresh slab fills cannot qualify", () => {
  for (const [change, reason] of [
    [input => { input.records[0].witness.devices[0] = "WebGPU disabled false"; }, /no observed WebGPU override/u],
    [input => { input.records[0].witness.devices[1] = "WebGL2 SwiftShader"; }, /no actual physical WebGL2/u],
    [input => { input.records[0].witness.provider.tier = "A"; }, /exact displayed owner/u],
    [input => { input.records[0].witness.provider.owner.series += 1; }, /exact displayed owner/u],
    [input => { input.records[0].witness.forcedBindings.pop(); }, /both physical cells/u],
    [input => { input.records[0].witness.frames[0].publication.slab = false; }, /strictly deep-equal/u],
    [input => { input.records[0].witness.frames[1].bytes.fill(0); }, /physical slab probe differs/u],
    [input => { input.records[0].action.enabled = false; }, /strictly deep-equal/u],
    [input => { input.status.before.invocation = input.status.after.invocation = "slab/default"; }, /missing or duplicate/u],
    [input => { input.status.signal = "SIGTERM"; }, /strictly equal/u],
  ]) {
    const source = forcedFixture();
    change(source);
    assert.throws(() => normalize(source), reason);
  }
});

function hostedFixture() {
  const { records, status } = fixture();
  const executionScope = "hosted-cpu";
  return { records: [{ ...records[1], executionScope }], status: {
    ...status, before: { ...status.before, executionScope }, after: { ...status.after, executionScope },
  } };
}

test("hosted slab/default records only its observed forced CPU refusal", () => {
  const input = hostedFixture();
  const { binding, viewerEvidence, scopedObservations } = normalize(input);
  assert.deepEqual(binding, input.status.before);
  assert.deepEqual(scopedObservations, []);
  assert.equal(viewerEvidence.length, 1);
  const [observed] = viewerEvidence;
  assert.deepEqual([observed.invocation, observed.case, observed.executionScope, observed.source, observed.tier,
    observed.provider, observed.outcome, observed.refusal, observed.forced],
  ["slab/default", "local-axial-thick-slab-unavailable", "hosted-cpu", "local", "C", "cpu", "refused", "tier-c-unavailable", true]);
});

for (const [name, change] of [
  ["only the raw packet claims hosted scope", f => {
    delete f.status.before.executionScope; delete f.status.after.executionScope;
  }],
  ["a different recorder scope", f => { f.status.before.executionScope = f.status.after.executionScope = "equipped-native"; }],
  ["after-binding scope drift", f => { delete f.status.after.executionScope; }],
  ["the hosted packet omitted its execution scope", f => { delete f.records[0].executionScope; }],
  ["the hosted packet changed its execution scope", f => { f.records[0].executionScope = "portable"; }],
  ["the hosted invocation contains an extra GPU packet", f => { f.records.unshift(fixture().records[0]); }],
  ["a GPU packet substitutes for the CPU one", f => { f.records[0] = fixture().records[0]; }],
  ["a different registered invocation", f => { f.status.before.invocation = f.status.after.invocation = "slab/tier-b"; }],
  ["the CPU reply used a different residency", f => { f.records[0].witness.reply.residency += 1; }],
  ["the CPU reply used a different error code", f => { f.records[0].witness.reply.code += 1; }],
  ["the refusal changed the pixels", f => { f.records[0].witness.after = "1400x900:bad"; }],
  ["the refusal had no ordinary canvas", f => { f.records[0].witness.plane.visible = false; }],
  ["a nonzero browser exit", f => { f.status.status = 1; }],
]) {
  test(`hosted slab refuses when ${name}`, () => {
    const input = hostedFixture();
    change(input);
    assert.throws(() => normalize(input));
  });
}

test("ordinary slab/default still requires the ordinary WebGPU and forced CPU packets", () => {
  const input = fixture();
  input.records.shift();
  assert.throws(() => normalize(input), /missing or duplicate/u);

  const two = fixture();
  two.records[1].executionScope = "hosted-cpu";
  assert.throws(() => normalize(two), /scope differs/u);
});
