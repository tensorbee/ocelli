import assert from "node:assert/strict";
import { test } from "node:test";
import { normalizeFusion, normalizeConfiguredFusion, fusionOverlayControl, fusionOpacityControl } from "./fusion-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

function fixture(tier) {
  const a = "a".repeat(64);
  const invocation = "fusion/configured-tier";
  const before = {
    runId: "b".repeat(32), tree: "c".repeat(40), artifactDigest: a, acquisitionDigest: a,
    scriptSha256: a, servedAssetsSha256: a, binarySha256: a, invocation, tier,
    script: "examples/folder-viewer/tests/browser/fusion.mjs",
  };
  const owner = { viewport: 0, generation: 2, back: { series: 1, residencyId: 7 }, front: { series: 2, residencyId: 8 } };
  const bitmap = byte => ({ width: 40, height: 30, hasWhite: true, sha256: Array(32).fill(byte) });
  const control = selector => ({ selector, visible: true, enabled: true });
  const record = {
    invocation, runId: before.runId, binarySha256: a, servedAssetsSha256: a,
    overlay: control(fusionOverlayControl),
    witness: {
      owner, provider: { owner: globalThis.structuredClone(owner), tier },
      devices: tier === "B" ? ["[gpucount] WebGPU disabled true", "[gpucount] WebGL2 ANGLE Metal"]
        : [tier === "A" ? "[gpucount] device ok actual" : "[gpucount] absent"],
      canvas: { before: bitmap(1), after: bitmap(tier === "C" ? 1 : 2) },
      peer: { before: bitmap(3), after: bitmap(3) },
    },
  };
  if (tier === "C") Object.assign(record.witness, { refusal: "tier-c-unavailable", noReplacement: true });
  else {
    record.opacity = control(fusionOpacityControl);
    const half = { owner: globalThis.structuredClone(owner), id: 23, serial: "2", uploads: "4", submissions: "2",
      pixels: [0, 0, 0, 255, 128, 128, 128, 255, 255, 255, 255, 255, 255, 255, 255, 255] };
    const quarter = { ...half, owner: globalThis.structuredClone(owner), id: 24, submissions: "3",
      pixels: [0, 0, 0, 255, 64, 64, 64, 255, 255, 255, 255, 255, 255, 255, 255, 255] };
    Object.assign(record.witness, { half, quarter, unchanged: [...quarter.pixels] });
  }
  return { record, context: { before, after: { ...before }, status: 0, signal: null } };
}

const normalize = ({ record, context }) => normalizeFusion(receiptPrefix + JSON.stringify(record), context);
test("settled real-provider fixture shape keeps local overlay and opacity as two named cases", () => {
  for (const [tier, provider] of [["A", "webgpu"], ["B", "webgl2"]]) {
    const { viewerEvidence, scopedObservations } = normalize(fixture(tier));
    const selected = tier === "B";
    const [rows, excluded] = selected ? [scopedObservations, viewerEvidence] : [viewerEvidence, scopedObservations];
    assert.deepEqual(excluded, []);
    const outcome = selected ? "forced-physical-observed" : "observed";
    assert.deepEqual(rows.map(row => [row.workflow, row.provider, row.source, row.forced, row.outcome]), [
      ["fusion-local-local", provider, "local", selected, outcome],
      ["fusion-presentation-controls", provider, "local", selected, outcome],
    ]);
  }
});
test("the forced CPU arm yields only its named refusal on the public Overlay action", () => {
  const { viewerEvidence } = normalize(fixture("C"));
  assert.equal(viewerEvidence.length, 1);
  const [refusal] = viewerEvidence;
  assert.equal(refusal.outcome, "refused");
  assert.equal(refusal.refusal, "tier-c-unavailable");
  assert.equal(refusal.forced, true);
});
for (const [name, change, tier = "A"] of [
  ["hidden backing select", f => { f.record.overlay.selector = ".fusion-overlay"; }],
  ["source owner crossing", f => { f.record.witness.quarter.owner.front.residencyId += 1; }],
  ["other renderer generation", f => { f.record.witness.provider.owner.generation += 1; }],
  ["swapped provider", f => { f.record.witness.provider.tier = "B"; }],
  ["selected WebGL2 without the actual override", f => { f.record.witness.devices.shift(); }, "B"],
  ["WebGPU reported with a disabled adapter", f => { f.record.witness.devices.push("[gpucount] WebGPU disabled true"); }],
  ["software WebGL2", f => { f.record.witness.devices[1] = "[gpucount] WebGL2 ANGLE SwiftShader"; }, "B"],
  ["stale physical frame", f => { f.record.witness.quarter.pixels = f.record.witness.half.pixels; }],
  ["four repeated colored pixels", f => { f.record.witness.half.pixels = Array(4).fill([0, 128, 255, 255]).flat(); }],
  ["absence of peer preservation", f => { f.record.witness.peer.after.sha256[0] = 1; }],
  ["sample replacement", f => { f.record.witness.quarter.uploads = "5"; }],
  ["wrong forced refusal", f => { f.record.witness.refusal = "fusion-active"; }, "C"],
  ["forced CPU publishing a changed canvas", f => { f.record.witness.canvas.after.sha256[0] = 2; }, "C"],
  ["invented CPU opacity action", f => { f.record.opacity = { selector: fusionOpacityControl }; }, "C"],
  ["failed parent invocation", f => { f.context.status = 1; }],
  ["different run", f => { f.record.runId = "d".repeat(32); }],
]) {
  test(`reject ${name}`, () => {
    const input = fixture(tier);
    change(input);
    assert.throws(() => normalize(input));
  });
}

function remoteFixture(tier) {
  const input = fixture(tier);
  const { record, context } = input;
  context.before.invocation = context.after.invocation = record.invocation = "fusion/direct-remote";
  record.overlay.selector = "#remote-fusion";
  delete record.opacity;
  const { witness } = record;
  delete witness.peer;
  const study = "2.25.25400";
  const series = study + ".2";
  const uids = [series + ".1", series + ".2", series + ".3"];
  witness.source = { owner: globalThis.structuredClone(witness.owner), localBase: [study, study + ".1"],
    selected: [study, series, uids[1]], staged: [study, series, uids[1]] };
  witness.remoteStage = { staged: uids.map((uid, index) => [witness.owner.front.series, index, [study, series, uid]]),
    offsets: [0, 3], requests: [uids[1], uids[2], uids[0], uids[1]],
    initialWindow: { centre: 35, width: 2, invert: 0, function: 0 }, preparedSerial: "2",
    generation: witness.owner.generation, back: globalThis.structuredClone(witness.owner.back),
    front: globalThis.structuredClone(witness.owner.front), detachedBeforePrepare: true, preparesFrontWindow: true };
  return input;
}

test("DICOMweb overlay stays exact to its public button, source and observed backend", () => {
  for (const [tier, provider] of [["A", "webgpu"], ["B", "webgl2"]]) {
    const { viewerEvidence, scopedObservations } = normalize(remoteFixture(tier));
    const selected = tier === "B";
    const [rows, excluded] = selected ? [scopedObservations, viewerEvidence] : [viewerEvidence, scopedObservations];
    assert.deepEqual(excluded, []);
    assert.deepEqual(rows.map(row => [row.workflow, row.source, row.tier, row.provider, row.control, row.forced]),
      [["fusion-dicomweb-overlay", "dicomweb", tier, provider, "#remote-fusion", selected]]);
  }
});

for (const [name, alter, tier = "A"] of [
  ["remote-base swap", input => { input.record.witness.source.localBase[1] = "2.25.25400.2"; }],
  ["hidden remote action", input => { input.record.overlay.visible = false; }],
  ["different staged SOP", input => { input.record.witness.source.staged[2] = "2.25.25400.2.1"; }],
  ["incorrect WADO cohort", input => { input.record.witness.remoteStage.requests.pop(); }],
  ["unlinked worker staging", input => { input.record.witness.remoteStage.staged[0][0] = 9; }],
  ["replayed prepare owner", input => { input.record.witness.remoteStage.preparedSerial = "3"; }],
  ["still-detached overlay", input => { input.record.witness.remoteStage.front.residencyId = 0; }],
  ["invented remote opacity leaf", input => { input.record.opacity = {}; }],
  ["wrong bound renderer", input => { input.record.witness.provider.tier = "B"; }],
  ["software WebGL2 on remote route", input => { input.record.witness.devices[1] = "[gpucount] WebGL2 SwiftShader"; }, "B"],
  ["unchanged physical repaint", input => { input.record.witness.canvas.after.sha256 = [...input.record.witness.canvas.before.sha256]; }],
  ["CPU remote availability", () => {}, "C"],
]) {
  test(`reject ${name} for the DICOMweb overlay receipt`, () => {
    const input = remoteFixture(tier);
    alter(input);
    assert.throws(() => normalize(input));
  });
}

test("one configured Tier A invocation requires its separate forced CPU refusal", () => {
  const a = fixture("A");
  const c = fixture("C");
  const pair = [
    receiptPrefix + JSON.stringify({ ...a.record, arm: "A" }),
    receiptPrefix + JSON.stringify({ ...c.record, arm: "C" }),
  ];
  const run = records => normalizeConfiguredFusion(records.join("\n"), a.context);
  const { viewerEvidence, scopedObservations, binding } = run(pair);
  assert.equal(binding, a.context.before);
  assert.deepEqual(scopedObservations, []);
  assert.deepEqual(viewerEvidence.map(({ workflow, tier, forced, outcome }) => [workflow, tier, forced, outcome]), [
    ["fusion-local-local", "A", false, "observed"],
    ["fusion-presentation-controls", "A", false, "observed"],
    ["fusion-local-local", "C", true, "refused"],
  ]);
  for (const records of [[pair[0]], [pair[1]], [pair[1], pair[0]], [pair[0], pair[0]]]) {
    assert.throws(() => run(records), /needs both/u);
  }
  assert.throws(() => run([pair[0], receiptPrefix + JSON.stringify({ ...a.record, arm: "C" })]));
  assert.throws(() => run([pair[0], receiptPrefix + JSON.stringify({ ...c.record, arm: "C", runId: "d".repeat(32) })]));
  for (const tier of ["B", "C"]) {
    const single = fixture(tier);
    assert.deepEqual(normalizeConfiguredFusion(receiptPrefix + JSON.stringify(single.record), single.context), normalize(single));
  }
});
