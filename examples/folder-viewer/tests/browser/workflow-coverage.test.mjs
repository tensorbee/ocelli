/* global structuredClone */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { displayCase } from "./displays.mjs";
import { headerCompareCases, headerCompareInvocation, headerCompareProviderScope } from "./header-compare-inventory.mjs";
import { preferencesControl, preferencesInvocation } from "./preferences-case-receipts.mjs";
import { ecgCase, ecgControl } from "./waveform-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";
import { validateCatalogueDeclarations, validateInventory } from "./workflow-coverage.mjs";

test("the display capture recipe seals one packet per registered workflow", () => {
  const records = (name) => JSON.parse(readFileSync(new URL(name, import.meta.url), "utf8"));
  const { workflows } = records("./workflows.json");
  const recipe = records("./workflow-recipes.json")[displayCase.invocation];
  const cases = workflows.flatMap((workflow) => workflow.cases.filter((entry) => entry.invocation === displayCase.invocation));
  assert.equal(recipe.prefixes[receiptPrefix], cases.length);
});

// Unit fixtures describe a standing command shape and synthetic outcomes.
const tree = "a".repeat(40);
const artifactDigest = "b".repeat(64);
const oldDigest = "c".repeat(64);
const newDigest = "d".repeat(64);
const workloadDigest = "e".repeat(64);
const control = "[data-synthetic-action]";
const workflow = "synthetic-action";
const key = "synthetic-action: ";
const invocation = "aspect/default";
const script = "examples/folder-viewer/tests/browser/aspect.mjs";
const invocations = [{ invocation, script, kind: "browser-candidate" }];
const referenceProfiles = [
  { version: "5.8.2", digest: oldDigest },
  { version: "5.28.0", digest: newDigest },
];
const observations = [
  { case: "synthetic-a", source: "local", tier: "A", outcome: "observed" },
  { case: "synthetic-b", source: "dicomweb", tier: "B", outcome: "observed" },
  { case: "synthetic-c", source: "local", tier: "C", outcome: "refused", refusal: "synthetic-tier-limit" },
];
const candidates = observations.map((outcome) => ({
  ...outcome, invocation, workflow, tree, artifactDigest, control, settled: true, exit: 0,
  enabled: outcome.tier !== "C", visible: outcome.tier !== "C", forced: outcome.tier === "C",
  provider: { A: "webgpu", B: "webgl2", C: "cpu" }[outcome.tier],
}));
const caseAt = (index) => {
  const { case: name, source, tier } = observations[index];
  return { invocation, script, case: name, source, tier };
};

function fixture(method = "source-inspected") {
  const old = method === "source-inspected";
  const version = old ? "5.8.2" : "5.28.0";
  const claim = "synthetic-profile-fact";
  const referenceEvidence = [];
  const reference = { version, method, claim };
  if (method === "unverified") reference.reason = "synthetic profile unavailable";
  else {
    Object.assign(reference, { evidence: "sample", locator: "synthetic-profile-anchor" });
    referenceEvidence.push({
      id: reference.evidence, version, method, claim, locator: reference.locator,
      profileDigest: old ? oldDigest : newDigest,
      observation: old ? "source" : "controlled", exit: 0, tree, artifactDigest, workloadDigest,
      host: "synthetic-host", observationId: "synthetic-observation",
      pair: { referenceSha256: "8".repeat(64), candidateSha256: "9".repeat(64), reportSha256: "0".repeat(64) },
    });
  }
  const row = {
    workflow, moreRow: "synthetic-product", features: ["F-262"], delivery: "available", control,
    sources: ["local", "dicomweb"], cases: [caseAt(0), caseAt(1), caseAt(2)], reference,
    tiers: {
      A: { state: "available", evidence: caseAt(0) },
      B: { state: "available", evidence: caseAt(1) },
      C: { state: "unavailable", evidence: caseAt(2), reason: "synthetic limitation", refusal: "synthetic-tier-limit", evidenceMode: "forced-refusal" },
    },
  };
  return structuredClone({
    expectedTree: tree, tree, artifactDigest, invocations, workflows: [row],
    allocation: { stories: [{ fid: "F-262", eid: "E1.1", sprint: "S50" }] },
    backlog: "| F-262 | E1.1 | S50 | synthetic action | All | 1w | done |",
    currentSprint: "# Synthetic scope",
    scopePolicy: { decisions: [{ fid: "F-262", sprint: "S50", kind: "workflow", leaves: [workflow] }] },
    renderedRows: [{ workflow, moreRow: row.moreRow, delivery: row.delivery, sources: row.sources, tiers: structuredClone(row.tiers),
      reference: { version, method, claim, reason: reference.reason, locator: reference.locator } }],
    viewerEvidence: candidates, referenceProfiles, referenceEvidence,
  });
}

test("hosted inventory discloses GPU cases while still requiring each retained CPU outcome", () => {
  const input = fixture();
  const deviceInvocation = "slab/remote-four-blends";
  const deviceScript = "examples/folder-viewer/tests/browser/slab.mjs";
  input.invocations.push({ invocation: deviceInvocation, script: deviceScript, kind: "browser-candidate" });
  const [row] = input.workflows;
  Object.assign(row.cases[1], { invocation: deviceInvocation, script: deviceScript });
  Object.assign(row.tiers.B.evidence, { invocation: deviceInvocation, script: deviceScript });
  input.hostedDeviceCases = [deviceInvocation];
  input.viewerEvidence = input.viewerEvidence.filter(item => item.tier === "C");
  const observed = validateInventory(input);
  assert.deepEqual(observed.pendingDeviceWorkflows.map(({ invocation, case: name, tier, source, outcome }) =>
    [invocation, name, tier, source, outcome]), [
    [invocation, "synthetic-a", "A", "local", "unmeasured"],
    [deviceInvocation, "synthetic-b", "B", "dicomweb", "unmeasured"],
  ]);
  assert.throws(() => validateInventory({ ...input, viewerEvidence: [] }), /missing successful named case/u);
  assert.throws(() => validateInventory({ ...input, viewerEvidence: candidates }),
    /hosted CPU evidence cannot qualify a GPU renderer/u);
  assert.throws(() => validateInventory({ ...input, hostedDeviceCases: [invocation], viewerEvidence: [] }),
    /device-only invocation contains a CPU or tierless case/u);
  assert.throws(() => validateInventory({ ...input, hostedDeviceCases: undefined }), /missing successful named case/u);
});

function rejectsThenRestores(input, change, reason) {
  validateInventory(input);
  const altered = structuredClone(input);
  change(altered);
  assert.throws(() => validateInventory(altered), (error) => error.message === key + reason);
  validateInventory(input);
}

test("f-262-verdicts accepts exact 5.8.2 source, stable-profile measurement and disclosed unverified references", () => {
  for (const method of ["source-inspected", "measured", "unverified"]) validateInventory(fixture(method));
});

test("f-262-verdicts refuses to treat 5.8.2 inspection as a 5.28.0 measurement", () => {
  rejectsThenRestores(fixture("measured"), (value) => {
    value.referenceEvidence = fixture().referenceEvidence;
  }, "qualifying reference method, version or claim mismatch");
});

test("f-262-verdicts rejects changed profile, rendered wording, and absent measured observation", () => {
  const input = fixture("measured");
  rejectsThenRestores(input, (value) => {
    value.referenceEvidence[0].profileDigest = oldDigest;
  }, "reference profile identity mismatch");
  rejectsThenRestores(input, (value) => {
    value.renderedRows[0].reference.claim = "different-claim";
  }, "rendered reference method, version, claim or locator mismatch");
  rejectsThenRestores(input, (value) => {
    value.referenceEvidence[0].observation = "source";
  }, "comparison observation is incomplete or belongs to another tree");
});

test("f-262-inventory-negative removes control, case, tier and qualifying reference independently", () => {
  const input = fixture();
  rejectsThenRestores(input, (value) => { delete value.workflows[0].control; }, "missing Images control selector");
  rejectsThenRestores(input, (value) => { value.workflows[0].cases = []; }, "missing permanent named case");
  rejectsThenRestores(input, (value) => { delete value.workflows[0].tiers.B; }, "missing or extra tier disposition");
  rejectsThenRestores(input, (value) => { value.referenceEvidence = []; }, "missing qualifying reference evidence");
});

test("f-262-inventory-negative detects drift, stale artifact, and passing suite without named action", () => {
  const input = fixture();
  rejectsThenRestores(input, (value) => { value.renderedRows[0].delivery = "planned"; }, "delivery status drift");
  rejectsThenRestores(input, (value) => { value.viewerEvidence[0].artifactDigest = oldDigest; }, "missing successful named case on the exact candidate");
  rejectsThenRestores(input, (value) => { value.viewerEvidence[0].case = "suite-exit-only"; }, "missing successful named case on the exact candidate");
  rejectsThenRestores(input, (value) => { value.viewerEvidence[0].forced = true; }, "tier A cannot use a forced refusal as an observation");
});

test("f-262 AC8 planned-to-available transition requires a registered case and enabled route", () => {
  const available = fixture();
  const planned = structuredClone(available);
  const reason = "awaiting synthetic workflow";
  Object.assign(planned.workflows[0], {
    delivery: "planned", owner: "synthetic-owner", reason, sources: [], cases: [],
    tiers: Object.fromEntries(["A", "B", "C"].map((tier) => [tier, { state: "not-applicable", reason }])),
  });
  delete planned.workflows[0].control;
  Object.assign(planned.renderedRows[0], { delivery: "planned", owner: planned.workflows[0].owner, reason, sources: [], tiers: planned.workflows[0].tiers });
  planned.viewerEvidence = [];
  validateInventory(planned);
  rejectsThenRestores(planned, (value) => { value.workflows[0].control = control; },
    "undelivered workflow has an active control or source");
  rejectsThenRestores(planned, (value) => { value.workflows[0].sources = ["local"]; },
    "undelivered workflow has an active control or source");
  validateInventory(available);
  rejectsThenRestores(available, (value) => { value.workflows[0].cases[0].script = "other.mjs"; }, "missing or mismatched permanent named case");
  rejectsThenRestores(available, (value) => { value.viewerEvidence[0].enabled = false; }, "missing observed enabled Images control or settled route");
  validateInventory(planned);
});


function scopeRejects(input, change, expectedMessage) {
  validateInventory(input);
  const altered = structuredClone(input);
  change(altered);
  assert.throws(() => validateInventory(altered), (error) => error.message === expectedMessage);
  validateInventory(input);
}

function addFeature(input, decision, status = "pending") {
  const { fid, sprint } = decision;
  const eid = "E1." + (input.allocation.stories.length + 1);
  input.allocation.stories.push({ fid, sprint, eid });
  input.backlog += `\n| ${fid} | ${eid} | ${sprint} | synthetic authority | All | 1w | ${status} |`;
  input.scopePolicy.decisions.push(decision);
}

test("inverse allocation rejects missing scope and leaves even if rendered catalogue is internally consistent", () => {
  const input = fixture();
  scopeRejects(input, (value) => { value.scopePolicy.decisions = []; },
    "F-262: missing scope decision or allocation sprint mismatch");
  scopeRejects(input, (value) => { value.workflows = []; value.renderedRows = []; },
    `F-262: allocated workflow leaf ${workflow} is missing`);
  scopeRejects(input, (value) => { value.scopePolicy.decisions[0].leaves.push("synthetic-unlisted-leaf"); },
    "F-262: allocated workflow leaf synthetic-unlisted-leaf is missing");
  scopeRejects(input, (value) => { value.backlog = "| F-262 | E1.1 | S48 | wrong sprint | All | 1w | done |"; },
    "F-262: missing or inconsistent scoped BACKLOG row");
});

test("scope reads status rows alongside historical dependency defects", () => {
  const input = fixture();
  const status = input.backlog;
  const defect = "| F-262 | E1.1 | declared dependency E9.9 does not exist |";
  input.backlog = [
    "| F-ID | Epic ref | Defect |",
    "|------|----------|--------|",
    defect,
    "",
    "| F-ID | Epic ref | Sprint | Story | Layer | Est | Depends on | Status |",
    status,
  ].join("\n");
  validateInventory(input);
  scopeRejects(input, (value) => { value.backlog += "\n" + status; },
    "scoped BACKLOG row: invalid or duplicate identity F-262");
  scopeRejects(input, (value) => { value.backlog = defect; },
    "F-262: missing or inconsistent scoped BACKLOG row");
});

test("scope refuses stale exclusions and an excluded ID cannot back a visible leaf", () => {
  const input = fixture();
  addFeature(input, { fid: "F-273", sprint: "S50", kind: "hold", authority: "operator",
    reason: "awaiting an equipped study", locator: "docs/sprints/CURRENT_SPRINT.md" });
  input.currentSprint += "\n## What is carried in\n- **F-273** Older hold.\n## Carried forward from S50\n- **F-273** Remains held pending the synthetic authority.";
  addFeature(input, { fid: "F-268", sprint: "S47", kind: "foundation", authority: "review",
    reason: "source verification", locator: "docs/sprints/BACKLOG.md" }, "done");
  scopeRejects(input, (value) => { value.currentSprint = value.currentSprint.replace("- **F-273** Remains held pending the synthetic authority.", "- Hold closed."); },
    "F-273: hold exclusion is stale or its tracked authority is missing");
  scopeRejects(input, (value) => { value.currentSprint = value.currentSprint.replace("## Carried forward from S50", "## Historical record"); },
    "F-273: hold exclusion is stale or its tracked authority is missing");
  scopeRejects(input, (value) => { value.backlog = value.backlog.replace("| pending |", "| done |"); },
    "F-273: hold exclusion is stale or its tracked authority is missing");
  scopeRejects(input, (value) => { value.workflows[0].features.push("F-268"); },
    key + "excluded feature F-268 cannot deliver a workflow leaf");
  scopeRejects(input, (value) => { value.scopePolicy.decisions.push({ fid: "F-999", sprint: "S50", kind: "foundation" }); },
    "F-999: scope decision outside authoritative allocation");
});

test("shared workflow leaves count once and must carry each required feature", () => {
  const input = fixture();
  addFeature(input, { fid: "F-245", sprint: "S49", kind: "workflow", leaves: [workflow] }, "done");
  input.workflows[0].features.push("F-245");
  validateInventory(input);
  scopeRejects(input, (value) => { value.workflows[0].features = ["F-262"]; },
    `F-245: allocated workflow leaf ${workflow} is missing`);
  scopeRejects(input, (value) => {
    const copy = structuredClone(value.workflows[0]);
    copy.workflow = "orphan-leaf";
    value.workflows.push(copy);
    value.renderedRows.push({ ...value.renderedRows[0], workflow: "orphan-leaf" });
  }, "orphan-leaf: workflow leaf is outside F-262's exact scope decision");
});

test("explicit unmeasured, not-applicable and forced refusal survive as distinct tier disclosures", () => {
  const input = fixture("unverified");
  input.workflows[0].sources = ["local"];
  input.renderedRows[0].sources = ["local"];
  input.workflows[0].cases = [caseAt(0), caseAt(2)];
  input.viewerEvidence = [input.viewerEvidence[0], input.viewerEvidence[2]];
  const setB = (value, disposition) => {
    value.workflows[0].tiers.B = structuredClone(disposition);
    value.renderedRows[0].tiers.B = structuredClone(disposition);
  };
  setB(input, { state: "unmeasured", reason: "no physical WebGL2 result" });
  validateInventory(input);
  const notApplicable = structuredClone(input);
  setB(notApplicable, { state: "not-applicable", reason: "synthetic source is outside this tier" });
  validateInventory(notApplicable);
  scopeRejects(input, (value) => setB(value, { state: "unmeasured" }),
    key + "tier B unmeasured conflicts with evidence or lacks a reason");
  scopeRejects(input, (value) => { value.renderedRows[0].tiers.B.state = "not-applicable"; },
    key + "rendered tier B disposition drift");
  scopeRejects(input, (value) => { value.viewerEvidence[1].forced = false; },
    key + "tier C refusal mode mismatch");
  scopeRejects(input, (value) => { value.viewerEvidence[0].provider = "webgl2"; },
    key + "tier A lacks matching actual provider or refusal mode");
  const ordinaryRefusal = structuredClone(input);
  ordinaryRefusal.viewerEvidence[1].forced = false;
  ordinaryRefusal.workflows[0].tiers.C.evidenceMode = "ordinary";
  ordinaryRefusal.renderedRows[0].tiers.C.evidenceMode = "ordinary";
  validateInventory(ordinaryRefusal);
});

test("viewer coverage cannot qualify a measured reference even when its observed route passed", () => {
  const input = fixture("measured");
  scopeRejects(input, (value) => { delete value.referenceEvidence[0].pair; },
    key + "measured reference needs separate paired reports");
  scopeRejects(input, (value) => { value.referenceEvidence = value.viewerEvidence.map(row => ({ ...row, id: row.case })); },
    key + "missing qualifying reference evidence");
});

test("a tier can transition from unmeasured only after reproving actual named admission", () => {
  const undisclosed = fixture("unverified");
  const row = undisclosed.workflows[0];
  const rendered = undisclosed.renderedRows[0];
  row.sources = ["local"];
  rendered.sources = ["local"];
  row.cases = [caseAt(0), caseAt(2)];
  row.tiers.B = { state: "unmeasured", reason: "awaiting the named physical case" };
  rendered.tiers.B = structuredClone(row.tiers.B);
  undisclosed.viewerEvidence = [undisclosed.viewerEvidence[0], undisclosed.viewerEvidence[2]];
  validateInventory(undisclosed);
  const visibleOnly = structuredClone(undisclosed);
  visibleOnly.workflows[0].sources.push("dicomweb");
  visibleOnly.renderedRows[0].sources.push("dicomweb");
  visibleOnly.workflows[0].cases.push(caseAt(1));
  visibleOnly.workflows[0].tiers.B = { state: "available", evidence: caseAt(1) };
  visibleOnly.renderedRows[0].tiers.B = structuredClone(visibleOnly.workflows[0].tiers.B);
  assert.throws(() => validateInventory(visibleOnly), /missing successful named case on the exact candidate/);
  const admitted = structuredClone(visibleOnly);
  admitted.viewerEvidence.push(structuredClone(candidates[1]));
  validateInventory(admitted);
  assert.equal(admitted.workflows[0].reference.method, "unverified");
  validateInventory(undisclosed);
});

test("More must visibly disclose catalogue sources and the exact reference locator", () => {
  const input = fixture("source-inspected");
  rejectsThenRestores(input, value => { value.renderedRows[0].sources = ["local"]; }, "visible source modes drift");
  rejectsThenRestores(input, value => { value.renderedRows[0].reference.locator = "wrong-location"; },
    "rendered reference method, version, claim or locator mismatch");
});

function checksFixture(remote) {
  const value = fixture("unverified");
  const row = value.workflows[0];
  const rendered = value.renderedRows[0];
  const source = remote ? "dicomweb" : "local";
  const workflow = remote ? "checks-dicomweb" : "checks-local";
  const name = remote ? "dicomweb-retained-checks-two-findings" : "local-checks-four-findings";
  const suite = remote ? "metadata" : "conformance";
  const invocation = `${suite}/default`;
  const script = `examples/folder-viewer/tests/browser/${suite}.mjs`;
  const providerScope = "checks-ui";
  const common = [["(0008,0080)", "VALUE-LENGTH"], ["(0010,1010)", "AS-FORMAT"]];
  const request = remote ? "checks-staged" : "checks-part10";
  const routeWitness = {
    request, reply: request, matchedReply: true, requests: 1, serverChecksRequests: 0,
    ...(remote
      ? { findings: common, reportRows: 2, retainedParse: 1, instanceFetches: 1, reportReusedOnSecondFrame: true }
      : { findings: [["(0008,0018)", "TYPE1-EMPTY"], ["(0008,0060)", "TYPE1-EMPTY"], ...common],
        completedLocalTransfer: true, workerTerminations: 1, reportBadge: 4 }),
  };
  const cases = [{ invocation, script, case: name, source, providerScope }];
  const tiers = Object.fromEntries(["A", "B", "C"].map(tier => [tier,
    { state: "not-applicable", reason: "Checks report uses no raster provider" }]));
  Object.assign(row, { workflow, sources: [source], tiers, cases, control: "#headers" });
  Object.assign(rendered, { workflow, sources: [source], tiers: structuredClone(tiers) });
  value.scopePolicy.decisions[0].leaves = [workflow];
  value.invocations = [{ invocation, script, kind: "browser-candidate" }];
  value.viewerEvidence = [{
    workflow, invocation, case: name, source, providerScope, tree, artifactDigest, routeWitness,
    control: "#headers", settled: true, outcome: "observed", enabled: true, visible: true, exit: 0, forced: false,
  }];
  return value;
}

test("named Checks accepts exact source-specific settled non-raster evidence", () => {
  for (const remote of [true, false]) validateInventory(checksFixture(remote));
});

test("named Checks refuses guessed raster, missing findings and another workflow or source", () => {
  const { workflow } = checksFixture(true).workflows[0];
  for (const [change, reason] of [
    [value => { value.viewerEvidence[0].provider = "cpu"; }, /missing exact Checks/],
    [value => { value.viewerEvidence[0].routeWitness.findings.pop(); }, /missing exact Checks/],
    [value => { value.workflows[0].tiers.A.state = value.renderedRows[0].tiers.A.state = "unmeasured"; },
      /Checks workflow needs tier A to be not applicable/],
    [value => { value.workflows[0].cases[0].source = "local"; }, /named Headers source/],
    [value => { value.workflows[0].control = value.viewerEvidence[0].control = "#other-control"; }, /named Headers source/],
    [value => {
      value.workflows[0].workflow = value.renderedRows[0].workflow = value.viewerEvidence[0].workflow = "documents-workflow";
      value.scopePolicy.decisions[0].leaves = ["documents-workflow"];
    }, /named Headers source/],
  ]) {
    const value = checksFixture(true);
    assert.equal(value.workflows[0].workflow, workflow);
    change(value);
    assert.throws(() => validateInventory(value), reason);
  }
});

test("a non-summary forced receipt cannot supply the only positive for another source", () => {
  const input = fixture("unverified");
  const row = input.workflows[0];
  const rendered = input.renderedRows[0];
  row.cases[1].tier = "A";
  input.viewerEvidence[1].tier = "A";
  input.viewerEvidence[1].provider = "webgpu";
  row.tiers.B = { state: "unmeasured", reason: "no ordinary result" };
  rendered.tiers.B = structuredClone(row.tiers.B);
  rejectsThenRestores(input, value => { value.viewerEvidence[1].forced = true; },
    "tier A cannot use a forced refusal as an observation");
});

test("controlled references bind the current artifact and three distinct report roles", () => {
  const measured = fixture("measured");
  rejectsThenRestores(measured, value => { value.referenceEvidence[0].artifactDigest = oldDigest; },
    "comparison observation is incomplete or belongs to another tree");
  rejectsThenRestores(measured, value => {
    value.referenceEvidence[0].pair.candidateSha256 = value.referenceEvidence[0].pair.referenceSha256;
  }, "measured reference needs separate paired reports");
  rejectsThenRestores(fixture("source-inspected"), value => { value.referenceEvidence[0].observation = "controlled"; },
    "source inspection requires a pinned source observation");
});

test("a Priors-shaped query witness cannot qualify an unrelated registered action", () => {
  const value = fixture("unverified");
  const row = value.workflows[0];
  const rendered = value.renderedRows[0];
  const workflow = "prior-search";
  const control = "#prior-search";
  const invocation = "priors/default";
  const script = "examples/folder-viewer/tests/browser/priors.mjs";
  const providerScope = "query-ui";
  const name = "prior-filter-pages";
  const source = "dicomweb";
  const tiers = Object.fromEntries(["A", "B", "C"].map(tier => [tier,
    { state: "not-applicable", reason: "actual query does not render pixels" }]));
  Object.assign(row, { workflow, control, sources: [source], tiers,
    cases: [{ invocation, script, case: name, source, providerScope }] });
  Object.assign(rendered, { workflow, sources: [source], tiers: structuredClone(tiers) });
  value.scopePolicy.decisions[0].leaves = [workflow];
  value.invocations = [{ invocation, script, kind: "browser-candidate" }];
  value.viewerEvidence = [{ workflow, invocation, case: name, source, providerScope, control,
    tree, artifactDigest, settled: true, outcome: "observed", enabled: true, visible: true, exit: 0, forced: false,
    routeWitness: { queryPages: [{ offset: 0, limit: 25 }, { offset: 25, limit: 25 }],
      visibleRows: [25, 1], nextPageHidden: true, staleReplyRetired: true } }];
  validateInventory(value);
  value.invocations = invocations;
  Object.assign(row.cases[0], invocations[0]);
  value.viewerEvidence[0].invocation = invocations[0].invocation;
  assert.throws(() => validateInventory(value), /named Priors action/);
});

test("documents-ui accepts only exact local SR/KOS and three not-applicable raster tiers", () => {
  const input = fixture("unverified");
  const route = "documents-workflow";
  const control = "#load-marks";
  const script = "examples/folder-viewer/tests/browser/documents.mjs";
  const invocation = "documents/default";
  const providerScope = "documents-ui";
  const name = "local-sr-kos-save-reopen";
  const source = "local";
  const identity = "41b4a20c76f5d9f0d60ca22d60f595a42ea177e7b07e911af1e60ab126536079";
  const documentCase = { invocation, script, providerScope, case: name, source };
  const witness = {
    route: "local-document-reopen",
    sourceBefore: { identity, frameIndex: 0 },
    sourceAfter: { identity, frameIndex: 0 },
    saveControl: { selector: "#save-marks", visible: true, enabled: true },
    documents: [
      { sopClass: "1.2.840.10008.5.1.4.1.1.88.34", sha256: "a".repeat(64), source: identity },
      { sopClass: "1.2.840.10008.5.1.4.1.1.88.59", sha256: "b".repeat(64), source: identity },
    ],
    reopened: ["a".repeat(64), "b".repeat(64)],
    before: { marks: 0, keys: 0 },
    after: { marks: 1, keys: 1 },
  };
  const tiers = Object.fromEntries(["A", "B", "C"].map(tier => [tier, {
    state: "not-applicable", reason: "Document interchange has no raster tier.",
  }]));
  input.invocations = [{ invocation, script, kind: "browser-candidate" }];
  input.scopePolicy.decisions[0].leaves = [route];
  Object.assign(input.workflows[0], {
    workflow: route, delivery: "partial", control, cases: [documentCase], sources: [source], tiers,
  });
  Object.assign(input.renderedRows[0], {
    workflow: route, delivery: "partial", sources: [source], tiers: structuredClone(tiers),
  });
  input.viewerEvidence = [{
    ...(candidates[0]), workflow: route, invocation, case: name, source, control, providerScope, routeWitness: witness,
  }];
  delete input.viewerEvidence[0].tier;
  delete input.viewerEvidence[0].provider;
  validateInventory(input);
  for (const mutate of [
    value => { value.viewerEvidence[0].routeWitness = { route: "local-document-reopen" }; },
    value => { value.viewerEvidence[0].provider = null; },
    value => { value.viewerEvidence[0].forced = true; },
    value => { value.viewerEvidence[0].source = "dicomweb"; },
    value => { value.workflows[0].cases[0].tier = "C"; },
    value => {
      value.workflows[0].tiers.C.state = "unmeasured";
      value.renderedRows[0].tiers.C.state = "unmeasured";
    },
  ]) {
    const altered = structuredClone(input);
    mutate(altered);
    assert.throws(() => validateInventory(altered));
  }
  validateInventory(input);
});

test("Preferences exact local persistence is a route without any raster tier", () => {
  const input = fixture("unverified");
  const row = input.workflows[0];
  const rendered = input.renderedRows[0];
  const script = "examples/folder-viewer/tests/browser/preferences.mjs";
  const workflow = "viewer-preferences";
  const named = { invocation: preferencesInvocation, script, case: "local-preferences-restart-origin",
    source: "local", providerScope: "preferences-ui" };
  Object.assign(row, { workflow, sources: ["local"], control: preferencesControl, cases: [named] });
  const tiers = Object.fromEntries(["A", "B", "C"].map(tier => [tier,
    { state: "not-applicable", reason: "Preference persistence does not render pixels" }]));
  row.tiers = tiers;
  Object.assign(rendered, { workflow, sources: ["local"], tiers: structuredClone(tiers) });
  input.scopePolicy.decisions[0].leaves = [workflow];
  input.invocations = [{ invocation: preferencesInvocation, script, kind: "browser-candidate" }];
  input.viewerEvidence = [{
    ...named, workflow, tree, artifactDigest, control: preferencesControl,
    settled: true, visible: true, enabled: true, forced: false, exit: 0, outcome: "observed",
    routeWitness: {
      sameOrigin: true, differentSecondOrigin: true, restartedNativeProcess: true, reopenedBrowserProfile: true,
      stored: { version: 1, mouseProfile: "window-left", cineFps: 7, hideSeries: false,
        hideInspector: true, defaultPreset: "bone" },
      restored: { profile: "window-left", rate: "7", defaultPreset: "bone", noInspector: true, windowToolShown: true },
      fresh: { profile: "ocelli", rate: "10", defaultPreset: "none", noInspector: false, document: null },
    },
  }];
  validateInventory(input);
  for (const mutate of [
    candidate => { candidate.viewerEvidence[0].provider = "cpu"; },
    candidate => { candidate.viewerEvidence[0].routeWitness.sameOrigin = false; },
    candidate => { candidate.workflows[0].tiers.C.state = "unmeasured"; candidate.renderedRows[0].tiers.C.state = "unmeasured"; },
  ]) {
    const changed = structuredClone(input);
    mutate(changed);
    assert.throws(() => validateInventory(changed), /Preferences/);
  }
  validateInventory(input);
});

test("only the observed local ECG chart belongs to the provider-free waveform route", () => {
  const input = fixture("unverified");
  const { workflow, script, invocation, name, source } = ecgCase;
  const providerScope = "waveform-ui";
  const named = { script, invocation, case: name, providerScope, source };
  const tiers = Object.fromEntries(["A", "B", "C"].map(tier => [tier,
    { state: "not-applicable", reason: "The local waveform chart uses Canvas2D." }]));
  Object.assign(input.workflows[0], { workflow, sources: [source], tiers, control: ecgControl, cases: [named] });
  Object.assign(input.renderedRows[0], { workflow, sources: [source], tiers: structuredClone(tiers) });
  input.scopePolicy.decisions[0].leaves = [workflow];
  input.invocations = [{ invocation, script, kind: "browser-candidate" }];
  const held = "synthetic-held-id";
  input.viewerEvidence = [{
    ...named, workflow, tree, artifactDigest, control: ecgControl, settled: true, visible: true, enabled: true,
    forced: false, exit: 0, outcome: "observed",
    routeWitness: {
      owner: { source: "local-current-waveform", viewport: 0, load: 2, file: "synthetic-ecg.dcm",
        sop: "2.25.265003", frame: 0, held, visible: true, samples: 1503 },
      native: { status: 200, transport: "held", contentType: "application/octet-stream", magic: "WFM1",
        sha256: "f".repeat(64), held, header: { samples: 501, frequency: 500, interpretation: "SS", bits: 16,
          channels: [["I", "mV"], ["II", "mV"], ["III", "mV"]] },
        ordinates: Array.from({ length: 3 }, () => [0, .5, 1]) },
      picture: { width: 400, height: 360, fault: "",
        lanes: Array.from({ length: 3 }, () => ({ trace: true, label: true, background: true })) },
      recordRequests: [held],
    },
  }];
  validateInventory(input);
  for (const mutate of [
    value => { value.workflows[0].control = value.viewerEvidence[0].control = "#series-list button"; },
    value => { value.workflows[0].cases[0].providerScope = "documents-ui"; },
    value => { value.workflows[0].cases[0].provider = "cpu"; },
    value => { value.workflows[0].cases[0].tier = "C"; },
    value => { value.viewerEvidence[0].provider = "cpu"; },
    value => { value.viewerEvidence[0].tier = "C"; },
    value => { value.viewerEvidence[0].visible = false; },
    value => { value.viewerEvidence[0].forced = true; },
    value => { value.viewerEvidence[0].outcome = "refused"; },
    value => { value.viewerEvidence[0].exit = 1; },
    value => { value.viewerEvidence[0].artifactDigest = "e".repeat(64); },
    value => { value.viewerEvidence[0].routeWitness.native.ordinates[1][1] = 1; },
    value => { value.viewerEvidence[0].routeWitness.picture.lanes[2].trace = false; },
    value => { value.viewerEvidence[0].routeWitness.owner.file = "synthetic-caliper.dcm"; },
    value => { value.viewerEvidence[0].routeWitness.owner.held = "another-held-id"; },
    value => { value.viewerEvidence[0].routeWitness.native.transport = "body"; },
    value => {
      value.workflows[0].cases[0].source = value.viewerEvidence[0].source = "dicomweb";
      value.workflows[0].sources = value.renderedRows[0].sources = ["dicomweb"];
    },
    value => {
      value.workflows[0].cases[0].case = value.viewerEvidence[0].case = "local-ecg-caliper";
    },
    value => {
      value.workflows[0].tiers.C.state = "unmeasured";
      value.renderedRows[0].tiers.C.state = "unmeasured";
    },
    value => {
      value.workflows[0].workflow = value.renderedRows[0].workflow = value.viewerEvidence[0].workflow = "ecg-remote";
      value.scopePolicy.decisions[0].leaves = ["ecg-remote"];
    },
  ]) {
    const changed = structuredClone(input);
    mutate(changed);
    assert.throws(() => validateInventory(changed));
  }
  validateInventory(input);
});


function namedHeaderComparison() {
  const input = fixture("unverified");
  const script = "examples/folder-viewer/tests/browser/compare.mjs";
  const files = ["pair/a.dcm", "pair/b.dcm"];
  const known = Object.entries(headerCompareCases);
  const digest = "1".repeat(64);
  const cases = [
    { files, detailsOpen: true, headerCount: 41, paintedCount: 34,
      changedCenter: ["(0028,1050)", "WindowCenter", "changed", "DS", "40", "DS", "60"],
      requests: { count: 1, changedA: true, changedB: true, gone: [410, 410], oneHold: true } },
    { files, clipboard: { precedingWrites: 3, writes: 4, lines: 35, fourFields: true,
      header: "path\tresult\tA pair/a.dcm\tB pair/b.dcm", sha256: digest, expectedSha256: digest } },
  ];
  const tiers = Object.fromEntries(["A", "B", "C"].map(tier => [tier,
    { state: "not-applicable", reason: "Headers and clipboard operations do not draw a raster." }]));
  input.invocations = [{ invocation: headerCompareInvocation, script, kind: "browser-candidate" }];
  input.scopePolicy.decisions[0].leaves = known.map(([workflow]) => workflow);
  const base = input.workflows[0], rendered = input.renderedRows[0];
  const namedCase = name => ({
    case: name, script, invocation: headerCompareInvocation, source: "local", providerScope: headerCompareProviderScope,
  });
  input.workflows = known.map(([workflow, { name, control }]) => ({
    ...base, workflow, control, tiers: structuredClone(tiers), sources: ["local"], cases: [namedCase(name)],
  }));
  input.renderedRows = known.map(([workflow]) => ({ ...rendered, workflow, sources: ["local"], tiers: structuredClone(tiers) }));
  input.viewerEvidence = known.map(([workflow, { name, control }], index) => ({
    ...namedCase(name), workflow, control, tree, artifactDigest, exit: 0, outcome: "observed",
    settled: true, enabled: true, visible: true, forced: false, routeWitness: cases[index],
  }));
  return input;
}

test("local Headers Compare and its explicit copy are separate exact non-raster actions", () => {
  validateInventory(namedHeaderComparison());
});

test("Headers Compare rejects swapped roles, unproved local scope and raster claims", () => {
  const mutations = [
    [value => { value.workflows[0].control = "#compare-b"; }, /named local held-pair action/],
    [value => { value.workflows[0].cases[0].source = "dicomweb"; }, /named local held-pair action/],
    [value => { value.viewerEvidence[0].routeWitness = value.viewerEvidence[1].routeWitness; }, /explicit clipboard evidence/],
    [value => { value.viewerEvidence[0].routeWitness.requests.changedB = false; }, /explicit clipboard evidence/],
    [value => { value.viewerEvidence[0].routeWitness.requests.gone = [410, 200]; }, /explicit clipboard evidence/],
    [value => { value.viewerEvidence[0].routeWitness.requests.count = 2; }, /explicit clipboard evidence/],
    [value => { value.viewerEvidence[1].routeWitness.clipboard.writes = 3; }, /explicit clipboard evidence/],
    [value => { value.viewerEvidence[1].routeWitness.clipboard.expectedSha256 = "f".repeat(64); }, /explicit clipboard evidence/],
    [value => { value.viewerEvidence[1].routeWitness.clipboard.lines = 34; }, /explicit clipboard evidence/],
    [value => { value.viewerEvidence[1].provider = "cpu"; }, /explicit clipboard evidence/],
    [value => { value.workflows[1].cases[0].tier = "C"; }, /mismatched permanent named case/],
    [value => { value.viewerEvidence[1].forced = true; }, /explicit clipboard evidence/],
    [value => {
      value.workflows[0].tiers.A.state = "unmeasured";
      value.renderedRows[0].tiers.A.state = "unmeasured";
    }, /header comparison needs tier A to be not applicable/],
  ];
  for (const [mutate, reason] of mutations) {
    const input = namedHeaderComparison();
    mutate(input);
    assert.throws(() => validateInventory(input), reason);
  }
  validateInventory(namedHeaderComparison());
});

function stackCanvasDraft() {
  const input = fixture("unverified");
  const route = "stack-magnify-lens";
  const control = "#toggle-lens";
  const invocation = "view-tools/folder-lens";
  const script = "examples/folder-viewer/tests/browser/view-tools.mjs";
  const providerScope = "stack-ui-canvas";
  const item = { invocation, script, providerScope, case: "folder-acquired-lens-place-invert-remove", source: "local" };
  const dispositions = Object.fromEntries(["A", "B", "C"].map(tier => [tier,
    { state: "unmeasured", reason: "synthetic route-specific result has no tier measurement" }]));
  Object.assign(input.workflows[0], { workflow: route, control, sources: ["local"], tiers: dispositions, cases: [item] });
  Object.assign(input.renderedRows[0], { workflow: route, sources: ["local"], tiers: structuredClone(dispositions) });
  input.scopePolicy.decisions[0].leaves = [route];
  input.invocations = [{ invocation, script, args: ["--folder-lens"], kind: "browser-candidate" }];
  input.viewerEvidence = [{ ...item, workflow: route, control, tree, artifactDigest,
    visible: true, enabled: true, settled: true, exit: 0, forced: false, outcome: "observed", routeWitness: {} }];
  return input;
}

test("stack canvas case cannot certify another action, a generated substitute or a generic hardware tier", () => {
  for (const [change, reason] of [
    [value => { value.workflows[0].control = "#toggle-corners"; }, /exact local Corners, Folder Lens or 1:1 action/u],
    [value => { value.workflows[0].cases[0].case = "generated-stack-lens-place-probe-remove"; }, /exact local Corners, Folder Lens or 1:1 action/u],
    [value => {
      value.workflows[0].cases[0].source = value.viewerEvidence[0].source = "generated";
      value.workflows[0].sources = value.renderedRows[0].sources = ["generated"];
    }, /exact local Corners, Folder Lens or 1:1 action/u],
    [value => { value.invocations[0].args = []; }, /without a graphics tier/u],
    [value => { value.workflows[0].cases[0].provider = "cpu"; }, /exact local Corners, Folder Lens or 1:1 action/u],
    [value => { value.workflows[0].cases[0].tier = "C"; }, /mismatched permanent named case/u],
    [value => { value.viewerEvidence[0].provider = "cpu"; }, /without a graphics tier/u],
    [value => { value.viewerEvidence[0].forced = true; }, /without a graphics tier/u],
    [value => { value.viewerEvidence[0].enabled = false; }, /without a graphics tier/u],
    [value => { value.viewerEvidence[0].tier = "C"; }, /missing successful named case/u],
    [() => {}, /invalid observed stack canvas witness/u],
  ]) {
    const input = stackCanvasDraft();
    change(input);
    assert.throws(() => validateInventory(input), reason);
  }

  rejectsThenRestores(fixture(), value => { value.viewerEvidence[0].providerScope = "stack-ui-canvas"; },
    "tier A lacks matching actual provider or refusal mode");
});

test("1:1 coverage requires the native square-pixel extent and grants no renderer tier", () => {
  const input = stackCanvasDraft();
  const workflow = "stack-one-to-one";
  const control = "#one-to-one";
  const invocation = "one-to-one/default";
  const script = "examples/folder-viewer/tests/browser/one-to-one.mjs";
  const named = { invocation, script, providerScope: "stack-ui-canvas",
    case: "local-stack-one-to-one-square-pixels", source: "local" };
  Object.assign(input.workflows[0], { workflow, control, cases: [named] });
  input.renderedRows[0].workflow = workflow;
  input.scopePolicy.decisions[0].leaves = [workflow];
  input.invocations = [{ invocation, script, args: [], kind: "browser-candidate" }];
  Object.assign(input.viewerEvidence[0], named, { workflow, control, routeWitness: {
    provider: "native-canvas-2d", identity: ["f204-p.dcm", "2.25.21340", "2.25.21341", 0],
    modes: ["fit", "one"], revisions: [1, 2], dpr: 2, extent: [128, 96], pixelCount: 12288,
    pixelSha256: "9609e44f14a1a10f10e7a527fb850d526c606247058afc37184ec27ee147088e",
  } });
  validateInventory(input);
  const wrongDpr = globalThis.structuredClone(input);
  wrongDpr.viewerEvidence[0].routeWitness.dpr = 1;
  assert.throws(() => validateInventory(wrongDpr), /invalid observed stack canvas witness/u);
  const wrongScope = globalThis.structuredClone(input);
  delete wrongScope.workflows[0].cases[0].providerScope;
  assert.throws(() => validateInventory(wrongScope), /belongs to an exact local/u);
  const tierGuess = globalThis.structuredClone(input);
  tierGuess.viewerEvidence[0].provider = "cpu";
  assert.throws(() => validateInventory(tierGuess), /without a graphics tier/u);
});

function caliperCoverageDraft() {
  const input = fixture("unverified");
  const workflow = "ecg-readout-caliper";
  const control = '#ecg-controls button:text-is("Caliper")';
  const providerScope = "waveform-ui";
  const sources = ["local", "dicomweb"];
  const cases = [
    { invocation: "waveform/default", script: "examples/folder-viewer/tests/browser/waveform.mjs",
      case: "local-ecg-held-record-caliper", source: "local", providerScope },
    { invocation: "remote-waveform/dpr-1", script: "examples/folder-viewer/tests/browser/remote-waveform.mjs",
      case: "dicomweb-ecg-native-caliper", source: "dicomweb", providerScope },
    { invocation: "waveform-readouts/default", script: "examples/folder-viewer/tests/browser/waveform-readouts.mjs",
      case: "folder-skewed-calibrated-hover", source: "local", providerScope },
    { invocation: "remote-waveform/dpr-1", script: "examples/folder-viewer/tests/browser/remote-waveform.mjs",
      case: "dicomweb-calibrated-hover", source: "dicomweb", providerScope },
  ];
  const tiers = Object.fromEntries(["A", "B", "C"].map(tier => [tier,
    { state: "not-applicable", reason: "The waveform controls use the ECG chart." }]));
  Object.assign(input.workflows[0], { workflow, delivery: "partial", control, sources, cases, tiers });
  Object.assign(input.renderedRows[0], { workflow, delivery: "partial", sources, tiers });
  input.scopePolicy.decisions[0].leaves = [workflow];
  input.invocations = [...new Map(cases.map(({ invocation, script }) =>
    [invocation, { invocation, script, kind: "browser-candidate", args: [], env: { F265_DPR: "1" } }])).values()];
  input.viewerEvidence = cases.map(item => ({ ...item, workflow, control, tree, artifactDigest, evidenceScope: "caliper-only",
    settled: true, visible: true, enabled: true, forced: false, exit: 0, outcome: "observed", routeWitness: {},
    waveformAssetsSha256: "5".repeat(64) }));
  return input;
}

test("the combined waveform leaf requires both exact Caliper and hover cases", () => {
  for (const [edit, want] of [
    [value => { value.workflows[0].cases.pop(); }, /exact named action and source cases/u],
    [value => {
      value.workflows[0].sources = value.renderedRows[0].sources = ["local"];
    }, /exact named action and source cases/u],
    [value => { value.workflows[0].cases[1].case = "dicomweb-ordinary-hover"; }, /exact named action and source cases/u],
    [value => { value.workflows[0].cases[1].invocation = "remote-waveform/dpr-2"; }, /exact named action and source cases/u],
    [value => { value.workflows[0].cases = value.workflows[0].cases.slice(0, 2); }, /exact named action and source cases/u],
    [value => { value.workflows[0].cases[3].case = value.workflows[0].cases[1].case; }, /exact named action and source cases/u],
    [value => { value.viewerEvidence[0].evidenceScope = "hover"; }, /exact tierless waveform action evidence/u],
    [value => { value.viewerEvidence[0].control = "#remote-display"; }, /exact tierless waveform action evidence/u],
    [value => { value.viewerEvidence[0].provider = "cpu"; }, /exact tierless waveform action evidence/u],
    [() => {}, /invalid observed waveform route witness/u],
  ]) {
    const input = caliperCoverageDraft();
    edit(input);
    assert.throws(() => validateInventory(input), want);
  }
});

function remoteWindowPolicyDraft() {
  const input = fixture("unverified");
  const workflow = "window-remote-frame-policy";
  const control = "#scrub";
  const name = "dicomweb-window-policy-cold-0-1-resident-0";
  const invocation = "remote-display/default";
  const script = "examples/folder-viewer/tests/browser/remote-display.mjs";
  const item = { invocation, script, case: name, tier: "C", source: "dicomweb" };
  const tiers = {
    A: { state: "unmeasured", reason: "synthetic A disclosure" },
    B: { state: "unmeasured", reason: "synthetic B disclosure" },
    C: { state: "available", evidence: { invocation, case: name, source: "dicomweb" } },
  };
  Object.assign(input.workflows[0], { workflow, control, sources: ["dicomweb"], tiers, cases: [item] });
  Object.assign(input.renderedRows[0], { workflow, sources: ["dicomweb"], tiers });
  input.scopePolicy.decisions[0].leaves = [workflow];
  input.invocations = [{ invocation, script, kind: "browser-candidate", args: [] }];
  input.viewerEvidence = [{ ...item, workflow, control, tree, artifactDigest, provider: "cpu", settled: true,
    exit: 0, visible: true, enabled: true, forced: false, outcome: "observed", acquisitionScope: "full-standing",
    fullSummarySha256: "4".repeat(64), routeWitness: {} }];
  return input;
}

test("remote window policy cannot borrow a CPU draw or a focused case from another route", () => {
  for (const [change, expected] of [
    [value => { value.workflows[0].cases[0].case = "other-window-case"; }, /exact named DICOMweb CPU scrub case/u],
    [value => { value.workflows[0].cases[0].tier = "A"; }, /exact named DICOMweb CPU scrub case/u],
    [value => { value.viewerEvidence[0].acquisitionScope = "focused-pilot"; }, /completed standing CPU observation/u],
    [value => { delete value.viewerEvidence[0].fullSummarySha256; }, /completed standing CPU observation/u],
    [value => { value.invocations[0].args = ["--focused"]; }, /completed standing CPU observation/u],
    [() => {}, /invalid observed CPU window policy witness/u],
  ]) {
    const input = remoteWindowPolicyDraft();
    change(input);
    assert.throws(() => validateInventory(input), expected);
  }
});

test("remote worker Display accepts only its own completed standing DICOMweb CPU case and witness", () => {
  const workflow = "remote-worker-display";
  const control = "#remote-display";
  const name = "dicomweb-worker-first-enhanced-ct-frame";
  for (const [change, expected] of [
    [value => { value.workflows[0].control = "#scrub"; }, /exact named DICOMweb CPU Display case/u],
    [value => { value.workflows[0].cases[0].case = "dicomweb-window-policy-cold-0-1-resident-0"; },
      /exact named DICOMweb CPU Display case/u],
    [value => { value.workflows[0].cases[0].tier = "A"; }, /exact named DICOMweb CPU Display case/u],
    [value => { value.viewerEvidence[0].acquisitionScope = "focused-pilot"; }, /completed standing CPU observation/u],
    [value => { delete value.viewerEvidence[0].fullSummarySha256; }, /completed standing CPU observation/u],
    [value => { value.invocations[0].args = ["--focused"]; }, /completed standing CPU observation/u],
    [() => {}, /invalid observed CPU worker display witness/u],
  ]) {
    const input = remoteWindowPolicyDraft();
    Object.assign(input.workflows[0], { workflow, control });
    input.workflows[0].cases[0].case = name;
    input.workflows[0].tiers.C.evidence.case = name;
    input.renderedRows[0].workflow = workflow;
    input.scopePolicy.decisions[0].leaves = [workflow];
    Object.assign(input.viewerEvidence[0], { workflow, control, case: name });
    change(input);
    assert.throws(() => validateInventory(input), expected);
  }
});

test("Show local availability requires only its exact full-standing CPU-to-held-Synthetic action", () => {
  const workflow = "remote-return-local";
  const control = "#remote-local";
  const name = "dicomweb-cpu-show-local-to-held-synthetic";
  for (const [change, expected] of [
    [value => { value.workflows[0].control = "#remote-display"; }, /exact named DICOMweb CPU Show local case/u],
    [value => { value.workflows[0].cases[0].tier = "A"; }, /exact named DICOMweb CPU Show local case/u],
    [value => { value.workflows[0].cases[0].invocation = "worker/default"; }, /exact named DICOMweb CPU Show local case/u],
    [value => { value.viewerEvidence[0].acquisitionScope = "focused-pilot"; }, /completed standing CPU observation/u],
    [() => {}, /invalid observed CPU return to local witness/u],
  ]) {
    const input = remoteWindowPolicyDraft();
    Object.assign(input.workflows[0], { workflow, control });
    input.workflows[0].cases[0].case = name;
    input.workflows[0].tiers.C.evidence.case = name;
    input.renderedRows[0].workflow = workflow;
    input.scopePolicy.decisions[0].leaves = [workflow];
    Object.assign(input.viewerEvidence[0], { workflow, control, case: name });
    change(input);
    assert.throws(() => validateInventory(input), expected);
  }
});

test("worker release cannot borrow the independent Show local handback or a focused receipt", () => {
  const workflow = "remote-worker-release";
  const control = "#remote-local";
  const name = "dicomweb-cpu-retire-matched-worker-owners";
  const invocation = "worker/default";
  const script = "examples/folder-viewer/tests/browser/worker.mjs";
  for (const [change, expected] of [
    [value => { value.workflows[0].cases[0].case = "dicomweb-cpu-show-local-to-held-synthetic"; },
      /exact named DICOMweb CPU Show local case/u],
    [value => { value.workflows[0].cases[0].invocation = "remote-display/default"; }, /exact named DICOMweb CPU Show local case/u],
    [value => { value.viewerEvidence[0].acquisitionScope = "focused-pilot"; }, /completed standing CPU observation/u],
    [() => {}, /invalid observed CPU worker release witness/u],
  ]) {
    const input = remoteWindowPolicyDraft();
    Object.assign(input.workflows[0], { workflow, control });
    Object.assign(input.workflows[0].cases[0], { case: name, invocation, script });
    Object.assign(input.workflows[0].tiers.C.evidence, { case: name, invocation });
    input.renderedRows[0].workflow = workflow;
    input.scopePolicy.decisions[0].leaves = [workflow];
    Object.assign(input.invocations[0], { invocation, script });
    Object.assign(input.viewerEvidence[0], { workflow, control, case: name, invocation, script });
    change(input);
    assert.throws(() => validateInventory(input), expected);
  }
});

test("the measurement document leaf requires the standing Save marks case and a validated fresh SR reopen", () => {
  const workflow = "measurement-documents-save-reopen";
  const invocation = "marks/default";
  const script = "examples/folder-viewer/tests/browser/marks.mjs";
  const name = "synthetic-held-sr-save-and-reopen-length";
  for (const [change, expected] of [
    [value => { value.workflows[0].control = "#load-marks"; }, /exact tierless Save marks/u],
    [value => { value.workflows[0].cases[0].case = "local-sr-kos-save-reopen"; }, /exact tierless Save marks/u],
    [value => { value.viewerEvidence[0].provider = "cpu"; }, /missing exact SR\/KOS/u],
    [value => { value.viewerEvidence[0].acquisitionScope = "focused-pilot"; }, /completed standing Save and reopen/u],
    [() => {}, /invalid observed measurement save witness/u],
  ]) {
    const input = fixture("unverified");
    const source = "local", control = "#save-marks", providerScope = "documents-ui", caseRow = { invocation, script, source,
      providerScope, case: name };
    const tiers = Object.fromEntries(["A", "B", "C"].map(tier =>
      [tier, { state: "not-applicable", reason: "Document interchange has no raster tier." }]));
    input.invocations = [{ invocation, script, kind: "browser-candidate", args: [] }];
    input.scopePolicy.decisions[0].leaves = [workflow];
    Object.assign(input.workflows[0], { workflow, control, sources: [source], cases: [caseRow], tiers });
    Object.assign(input.renderedRows[0], { workflow, sources: [source], tiers: structuredClone(tiers) });
    const evidence = { ...candidates[0], workflow, invocation, case: name, source, control, providerScope,
      acquisitionScope: "full-standing", fullSummarySha256: "4".repeat(64), routeWitness: {} };
    delete evidence.tier;
    delete evidence.provider;
    input.viewerEvidence = [evidence];
    change(input);
    assert.throws(() => validateInventory(input), expected);
  }
});

test("numeric Window link refuses selftest, wrong command and an unrelated CPU canvas receipt", () => {
  const workflow = "window-link-numeric";
  const control = "#link-window";
  const name = "file-row-pair-native-canvas";
  const invocation = "window-link/physical-browser";
  const script = "examples/folder-viewer/tests/browser/window-link.mjs";
  for (const [change, expected] of [
    [value => { value.workflows[0].cases[0].invocation = "window-link/default"; }, /exact local physical numeric/u],
    [value => { value.invocations[0].args = []; }, /complete published native numeric/u],
    [value => { value.viewerEvidence[0].acquisitionScope = "focused-pilot"; }, /complete published native numeric/u],
    [() => {}, /invalid observed numeric Window link witness/u],
  ]) {
    const input = remoteWindowPolicyDraft();
    Object.assign(input.workflows[0], { workflow, control, sources: ["local"] });
    Object.assign(input.workflows[0].cases[0], { invocation, script, case: name, source: "local" });
    Object.assign(input.workflows[0].tiers.C.evidence, { invocation, case: name, source: "local" });
    Object.assign(input.renderedRows[0], { workflow, sources: ["local"] });
    input.scopePolicy.decisions[0].leaves = [workflow];
    Object.assign(input.invocations[0], { invocation, script, args: ["--browser", "--viewer", "$viewer_browser_binary"] });
    Object.assign(input.viewerEvidence[0], { workflow, control, case: name, invocation, script, source: "local" });
    change(input);
    assert.throws(() => validateInventory(input), expected);
  }
});

test("colour region requires the exact ordinary Folder RGB case and validated native paint", () => {
  const workflow = "window-colour-region";
  const control = "#tool-wlregion";
  const name = "folder-rgb-region-native-canvas";
  const invocation = "colour/default";
  const script = "examples/folder-viewer/tests/browser/colour.mjs";
  for (const [change, expected] of [
    [value => { value.workflows[0].cases[0].tier = "B"; }, /exact Folder RGB region-window/u],
    [value => { value.invocations[0].args = ["--force-cpu"]; }, /complete standing native RGB region/u],
    [value => { value.viewerEvidence[0].acquisitionScope = "focused-pilot"; }, /complete standing native RGB region/u],
    [() => {}, /invalid observed RGB region witness/u],
  ]) {
    const input = remoteWindowPolicyDraft();
    Object.assign(input.workflows[0], { workflow, control, sources: ["local"] });
    Object.assign(input.workflows[0].cases[0], { invocation, script, case: name, source: "local" });
    Object.assign(input.workflows[0].tiers.C.evidence, { invocation, case: name, source: "local" });
    Object.assign(input.renderedRows[0], { workflow, sources: ["local"] });
    input.scopePolicy.decisions[0].leaves = [workflow];
    Object.assign(input.invocations[0], { invocation, script });
    Object.assign(input.viewerEvidence[0], { workflow, control, case: name, invocation, script, source: "local" });
    change(input);
    assert.throws(() => validateInventory(input), expected);
  }
});

test("Folder ETDRS requires its exact tierless SVG and readout evidence", () => {
  const workflow = "roi-etdrs-grid";
  const invocation = "marks-tools/default";
  const script = "examples/folder-viewer/tests/browser/marks-tools.mjs";
  const name = "folder-etdrs-held-svg-and-readout";
  for (const [change, expected] of [
    [value => { value.workflows[0].cases[0].case = "other-svg"; }, /exact Folder ETDRS grid/u],
    [value => { value.viewerEvidence[0].provider = "cpu"; }, /completed tierless Folder ETDRS/u],
    [value => { value.viewerEvidence[0].acquisitionScope = "focused-pilot"; }, /completed tierless Folder ETDRS/u],
    [() => {}, /invalid observed Folder ETDRS SVG/u],
  ]) {
    const input = fixture("unverified");
    const source = "local", control = "#tool-etdrs", providerScope = "etdrs-ui-svg", caseRow = { invocation, script, source,
      providerScope, case: name };
    const tiers = Object.fromEntries(["A", "B", "C"].map(tier =>
      [tier, { state: "unmeasured", reason: "SVG geometry does not measure this image rendering tier." }]));
    input.invocations = [{ invocation, script, kind: "browser-candidate", args: [] }];
    input.scopePolicy.decisions[0].leaves = [workflow];
    Object.assign(input.workflows[0], { workflow, control, delivery: "partial", sources: [source], cases: [caseRow], tiers });
    Object.assign(input.renderedRows[0], { workflow, delivery: "partial", sources: [source], tiers: structuredClone(tiers) });
    const evidence = { ...candidates[0], workflow, invocation, case: name, source, control, providerScope,
      acquisitionScope: "full-standing", fullSummarySha256: "4".repeat(64), routeWitness: {} };
    delete evidence.tier;
    delete evidence.provider;
    input.viewerEvidence = [evidence];
    change(input);
    assert.throws(() => validateInventory(input), expected);
  }
});

test("catalogue preflight checks declarations without consuming evidence", () => {
  const input = fixture();
  delete input.artifactDigest;
  delete input.viewerEvidence;
  delete input.referenceEvidence;
  const cases = [];
  validateCatalogueDeclarations(input, (_row, item, command) => cases.push([item.case, command.invocation]));
  assert.deepEqual(cases, observations.map(item => [item.case, invocation]));

  for (const [mutate, reason] of [
    [value => { value.workflows.push(value.workflows[0]); }, /duplicate identity/],
    [value => { value.workflows = []; }, /allocated workflow leaf synthetic-action is missing/],
    [value => { value.workflows[0].cases.splice(1, 1); }, /declared source lacks a positive permanent named case/],
    [value => { value.workflows[0].cases[0].script = "wrong.mjs"; }, /mismatched permanent named case/],
    [value => { value.workflows[0].tiers.A.evidence.case = "unregistered-case"; }, /tier A lacks its declared permanent case/],
    ...["../../package.json", "javascript:alert(1)", "https://invalid.test/scope"].map(locator => [
      value => { value.workflows[0].reference.locator = value.renderedRows[0].reference.locator = locator; },
      /unsafe or missing reference evidence identifier or locator/,
    ]),
  ]) {
    const copy = structuredClone(input);
    mutate(copy);
    assert.throws(() => validateCatalogueDeclarations(copy, () => {}), reason);
  }
});

test("managed Folder fractional lifecycle needs its scoped route witness and cannot supply a graphics tier", () => {
  const input = fixture("unverified");
  const row = input.workflows[0];
  const lifecycleWorkflow = "acquired-between-lifecycle";
  const lifecycleControl = "[data-between-slices-position]";
  const lifecycleInvocation = "mpr/default";
  const lifecycleScript = "examples/folder-viewer/tests/browser/mpr.mjs";
  const lifecycleCase = "folder-between-slices-position-lifecycle";
  const providerScope = "folder-mpr-lifecycle";
  const cases = [{ invocation: lifecycleInvocation, script: lifecycleScript,
    source: "local", case: lifecycleCase, providerScope }];
  Object.assign(row, { workflow: lifecycleWorkflow, control: lifecycleControl, sources: ["local"], cases,
    tiers: Object.fromEntries(["A", "B", "C"].map(tier =>
      [tier, { state: "unmeasured", reason: "Managed lifecycle scope." }])) });
  input.invocations = [{ invocation: lifecycleInvocation, script: lifecycleScript, kind: "browser-candidate", args: [] }];
  input.scopePolicy.decisions[0].leaves = [lifecycleWorkflow];
  input.renderedRows[0] = structuredClone(row);
  input.viewerEvidence = [];

  const [declared] = cases;
  const routes = [];
  validateCatalogueDeclarations(input, (_, item, __, selector) => routes.push([item, selector]));
  assert.deepEqual(routes, [[declared, lifecycleControl]]);
  assert.throws(() => validateInventory(input), /missing successful named case/);
  const scoped = {
    ...declared, tree, artifactDigest, workflow: lifecycleWorkflow, control: lifecycleControl, exit: 0,
    visible: true, enabled: true, settled: true, forced: true, outcome: "observed",
  };
  assert.throws(() => validateInventory({ ...input, viewerEvidence: [scoped] }), /retain its scoped provenance/);
  assert.throws(() => validateInventory({ ...input, scopedObservations: [{ ...scoped, forced: false }] }), /exact scoped Folder fractional lifecycle/);
  assert.throws(() => validateInventory({ ...input, scopedObservations: [{ ...scoped, provider: "cpu" }] }), /exact scoped Folder fractional lifecycle/);
  assert.throws(() => validateInventory({ ...input, scopedObservations: [scoped] }), /invalid held Folder fractional lifecycle witness/);
});
