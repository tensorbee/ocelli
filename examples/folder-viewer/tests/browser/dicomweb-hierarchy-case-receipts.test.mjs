/* global structuredClone */
import assert from "node:assert/strict";
import test from "node:test";
import { hierarchyCase, normalizeHierarchy, verifyHierarchy } from "./dicomweb-hierarchy-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";
import { validateInventory } from "./workflow-coverage.mjs";

const study = "2.25.245001", series = "2.25.245002";
const upstream = "/dicom-web/studies";
const pixels = "c".repeat(64);
const local = { pixels, canvases: 1 };
const rows = labels => labels.map(label => ({ label, visible: true, enabled: true }));
const actions = [
  ["study", "Choose a study.", [null, null], [study]],
  ["series", "Choose a series.", [study, null], ["Back to studies", series]],
  ["instance", "Choose an instance.", [study, series], ["Back to studies", "2.25.245003", "2.25.245004"]],
];
const witness = { initial: local, settled: local, browserRequests: Array(3).fill("POST /dicweb/qido"),
  upstreamGets: [upstream, `${upstream}/${study}/series`, `${upstream}/${study}/series/${series}/instances`],
  observations: actions.map(([level, state, parents, labels]) => ({
    level, state, parents, rows: rows(labels), actionVisible: true, actionEnabled: true, status: 200,
  })) };
const before = { invocation: hierarchyCase.invocation, script: hierarchyCase.script, tree: "a".repeat(40),
  runId: "1".repeat(32), artifactDigest: pixels, acquisitionDigest: pixels, scriptSha256: pixels,
  binarySha256: pixels, servedAssetsSha256: pixels };
const packet = { invocation: before.invocation, runId: before.runId, name: hierarchyCase.case,
  binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256, witness,
  action: { selector: hierarchyCase.control, enabled: true, visible: true } };
const normalized = () => normalizeHierarchy(receiptPrefix + JSON.stringify(packet), { before, after: before, status: 0, signal: null });

test("checks exact public hierarchy results and the corresponding native parent scopes", () => {
  verifyHierarchy(witness);
  for (const mutate of [
    value => { value.observations[2].parents[0] = series; },
    value => { value.observations[1].rows[1].visible = false; },
    value => { value.observations[0].status = 202; },
    value => { value.browserRequests.push("POST /dicweb/instance"); },
    value => { value.upstreamGets.reverse(); },
    value => { value.settled = { ...local, pixels: "d".repeat(64) }; },
  ]) {
    const changed = structuredClone(witness);
    mutate(changed);
    assert.throws(() => verifyHierarchy(changed));
  }
});

test("normalizer preserves the exact tierless case and refuses provider, forced or failed runs", () => {
  const [row] = normalized().viewerEvidence;
  assert.equal(row.providerScope, "dicomweb-query-ui");
  assert(!Object.hasOwn(row, "provider") && !Object.hasOwn(row, "tier"));
  assert.equal(row.forced, false);
  assert.throws(() => normalizeHierarchy(receiptPrefix + JSON.stringify({ ...packet, tier: "C" }),
    { before, after: before, status: 0, signal: null }));
  assert.throws(() => normalizeHierarchy(receiptPrefix + JSON.stringify(packet), { before, after: before, status: 1, signal: null }));
});

test("catalogue accepts the dedicated non-raster action with all A/B/C tiers not applicable", () => {
  const { workflow, invocation, script, control, source, providerScope, case: name } = hierarchyCase;
  const reference = { version: "5.8.2", method: "unverified", claim: "Browse hierarchy", reason: "No reference measurement" };
  const row = { workflow, moreRow: "dicomweb", features: ["F-245"], delivery: "partial", control, sources: [source],
    cases: [{ invocation, script, source, providerScope, case: name }], reference,
    tiers: Object.fromEntries(["A", "B", "C"].map(tier => [tier, { state: "not-applicable", reason: "Query action." }])) };
  const input = { tree: before.tree, expectedTree: before.tree, artifactDigest: before.artifactDigest,
    currentSprint: "# Synthetic workflow", backlog: "| F-245 | E4.1 | S49 | Synthetic | All | 1w | done |",
    allocation: { stories: [{ fid: "F-245", eid: "E4.1", sprint: "S49" }] },
    scopePolicy: { decisions: [{ fid: "F-245", sprint: "S49", kind: "workflow", leaves: [workflow] }] },
    invocations: [{ invocation, script, args: [], kind: "browser-candidate" }],
    workflows: [row], renderedRows: [structuredClone(row)], referenceProfiles: [], referenceEvidence: [],
    viewerEvidence: normalized().viewerEvidence };
  validateInventory(input);
  for (const mutate of [
    value => { value.invocations[0].args = ["--unregistered"]; },
    value => { value.viewerEvidence[0].provider = "cpu"; },
    value => { value.workflows[0].cases[0].source = "local"; },
    value => { value.workflows[0].tiers.C.state = value.renderedRows[0].tiers.C.state = "unmeasured"; },
    value => { value.viewerEvidence[0].routeWitness.observations[2].parents = [study, null]; },
  ]) {
    const changed = structuredClone(input);
    mutate(changed);
    assert.throws(() => validateInventory(changed), /dicomweb-browse-hierarchy/);
  }
});
