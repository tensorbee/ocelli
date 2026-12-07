/* global structuredClone */
import assert from "node:assert/strict";
import { test } from "node:test";
import { createLocalMprObserver, localMprCase, verifyLocalMprWitness } from "./mpr-case-receipts.mjs";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import { receiptPrefix } from "./workflow-case-receipts.mjs";
import { validateInventory } from "./workflow-coverage.mjs";

const owner = { viewport: 0, generation: 2, series: 3, residency: 4 };
const start = { local: true, seriesUid: "2.25.2031101", mode: null };
const witness = { start, publication: {
  ...owner, local: true, visible: true, settled: true, seriesUid: start.seriesUid, gpu: 1, replyId: 6, latest: 7,
  stamp: { mode: 3, index: 16 }, grid: [48, 20, 1, 5], extent: [448, 933],
  event: { viewport: 0, mode: 3, index: 16, residency: 4, slabThickness: 0 },
}, bytes: [102, 205, 255, 255, 217, 255], provider: { ...owner, kind: "provider", tier: "A" },
devices: ["[gpucount] installed", "[gpucount] device ok volume"] };

test("only the owned and presented Folder Coronal canvas can qualify the exact six-pixel witness", () => {
  assert.deepEqual(verifyLocalMprWitness(witness), { provider: "webgpu", tier: "A" });
  for (const mutate of [
    value => { value.start.local = false; },
    value => { value.publication.seriesUid = "2.25.2031102"; },
    value => { value.publication.stamp.index = 15; },
    value => { value.publication.event.residency = 5; },
    value => { value.publication.latest = 5; },
    value => { value.publication.visible = false; },
    value => { value.bytes[1] = 204; },
    value => { value.provider.generation = 7; },
    value => { value.provider.tier = "B"; },
  ]) {
    const changed = structuredClone(witness);
    mutate(changed);
    assert.throws(() => verifyLocalMprWitness(changed));
  }
});

test("renderer absence and an otherwise valid bitmap do not infer a tier", () => {
  assert.match(verifyLocalMprWitness({ ...witness, provider: null }).reason, /renderer observation missing/);
  assert.match(verifyLocalMprWitness({ ...witness, devices: ["[gpucount] installed"] }).reason, /physical adapter/);
  const cpu = { start, devices: ["[gpucount] absent"], cpuBind: true,
    absence: "the addressed Coronal pixel path did not acquire WebGPU" };
  assert.deepEqual(verifyLocalMprWitness(cpu), { reason: cpu.absence });
  assert.throws(() => verifyLocalMprWitness({ ...cpu, devices: witness.devices }));
});

test("local observer keeps the named public Plane action and served-worker identity", async () => {
  const worker = "original volume worker";
  const digest = createHash("sha256").update(worker).digest("hex");
  const observed = await createLocalMprObserver({
    runId: "a".repeat(32), assets: { "/volume-worker.js": digest }, binary: fileURLToPath(import.meta.url),
    viewerUrl: "http://127.0.0.1:4567",
    readServed: async () => "b".repeat(64),
    observeControl: async (_page, _url, _scope, selector) => ({ selector, visible: true, enabled: true }),
  });
  assert.throws(() => observed.verifyWorker("a different worker"), /worker source hash/);
  observed.verifyWorker(worker);
  await observed.reach({});
  observed.settle(witness);
  await observed.finish(line => {
    const parsed = JSON.parse(line.slice(receiptPrefix.length));
    assert.equal(parsed.name, localMprCase.case);
    assert.equal(parsed.control.selector, localMprCase.control);
  });
});

test("catalogue accepts only the exact registered ordinary Coronal action", () => {
  const { workflow, invocation, script, control, source, case: name } = localMprCase;
  const tree = "c".repeat(40), artifactDigest = "d".repeat(64);
  const observed = { invocation, script, source, case: name, tier: "A" };
  const reference = { version: "5.8.2", method: "unverified", claim: "Synthetic Coronal claim", reason: "No comparison" };
  const row = { workflow, moreRow: "multiplanar-reconstruction", delivery: "partial", features: ["F-203"],
    control, sources: [source], cases: [observed], reference,
    tiers: { A: { state: "available", evidence: observed }, B: { state: "unmeasured", reason: "No B evidence" },
      C: { state: "unmeasured", reason: "No C evidence" } } };
  const input = { tree, expectedTree: tree, artifactDigest, currentSprint: "# Synthetic fixture",
    backlog: "| F-203 | E5.1 | S50 | Synthetic | All | 1w | done |",
    allocation: { stories: [{ fid: "F-203", eid: "E5.1", sprint: "S50" }] },
    scopePolicy: { decisions: [{ fid: "F-203", sprint: "S50", kind: "workflow", leaves: [workflow] }] },
    invocations: [{ invocation, script, args: [], kind: "browser-candidate" }],
    workflows: [row], renderedRows: [structuredClone(row)], referenceProfiles: [], referenceEvidence: [],
    viewerEvidence: [{ ...observed, tree, artifactDigest, workflow, control, exit: 0, provider: "webgpu",
      enabled: true, visible: true, settled: true, forced: false, outcome: "observed", routeWitness: witness }],
  };
  validateInventory(input);
  for (const mutate of [
    value => { value.invocations[0].args.push("--unregistered"); },
    value => { value.workflows[0].control = "#mpr-preset"; },
    value => { value.viewerEvidence[0].routeWitness.publication.event.residency = 55; },
    value => { value.viewerEvidence[0].routeWitness.provider = null; },
  ]) {
    const changed = structuredClone(input);
    mutate(changed);
    assert.throws(() => validateInventory(changed), /mpr-local/);
  }
});
