/* global structuredClone */
import assert from "node:assert/strict";
import test from "node:test";
import { headersReadCases, headersReadControl, headersReadInvocation, headersReadPrefix,
  headersReadScript, normalizeHeadersRead, observeLocalHeadersRequest, summarizeMetadataOpen } from "./headers-read-case-receipts.mjs";
import { checksReceiptPrefix, normalizeChecks } from "./checks-case-receipts.mjs";
import { validateInventory } from "./workflow-coverage.mjs";

const before = {
  tree: "a".repeat(40), runId: "1".repeat(32), invocation: headersReadInvocation, script: headersReadScript,
  scriptSha256: "2".repeat(64), acquisitionDigest: "3".repeat(64), artifactDigest: "4".repeat(64),
  binarySha256: "5".repeat(64), servedAssetsSha256: "6".repeat(64),
};
const direct = { before, after: { ...before }, status: 0, signal: null };
const action = selector => ({ selector, visible: true, enabled: true });
const search = { control: action("#filter"),
  first: { tags: ["(0008,1140)[0].(0008,1155)", "(0008,1140)[1].(0008,1155)"], count: "1 of 2", current: 0 },
  next: [1, "2 of 2", true], previous: [0, "1 of 2", true], cleared: ["", 0] };
const triple = ["2.25.24990", "2.25.24991", "2.25.24992"];
const local = { source: "local", cell: 0, file: "main.dcm", sop: "2.25.2491", frame: 0, held: "a.1" };
const remote = { source: "dicomweb", cell: 1, identity: triple, spawn: 1, generation: 2, decodeGeneration: 3 };
const open = (id, token) => ({ id, token, matched: true, kind: "metadata", generation: 2,
  decodeGeneration: 3, identity: triple, parseCount: 1 });
const native = (held, status) => ({ path: "/headers", method: "POST", sameOrigin: true, status, held });
const routes = {
  local: { previousOwner: { ...local }, attempts: [native("a.1", 200)] },
  dicomweb: { opens: [open(11, 22), open(12, 23)], addedFetches: 0, addedLocalRequests: 0 },
};

function packets() {
  return [...headersReadCases.values()].map(definition => {
    const { source } = definition;
    const owner = source === "local" ? local : remote;
    return { ...definition, control: action(headersReadControl),
      witness: { owner, after: owner, route: routes[source], search },
      runId: before.runId, binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256 };
  }).map(row => structuredClone(row));
}
const wire = rows => rows.map(row => headersReadPrefix + JSON.stringify(row)).join("\n");
const normalize = (rows = packets(), evidence = direct) => normalizeHeadersRead(wire(rows), evidence);

test("two Headers receipts leave the separate Checks prefix and findings untouched", () => {
  const checks = { case: "dicomweb-retained-checks-two-findings", source: "dicomweb", action: action("#headers"),
    runId: before.runId, binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256,
    routeWitness: { request: "checks-staged", reply: "checks-staged", matchedReply: true, requests: 1,
      reportRows: 2, retainedParse: 1, findings: [["(0008,0080)", "VALUE-LENGTH"], ["(0010,1010)", "AS-FORMAT"]],
      instanceFetches: 1, reportReusedOnSecondFrame: true, serverChecksRequests: 0 } };
  const output = wire(packets()) + "\n" + checksReceiptPrefix + JSON.stringify(checks);
  assert.deepEqual(normalizeHeadersRead(output, direct), normalize());
  assert.deepEqual(normalizeChecks(output, direct).viewerEvidence.map(row => row.workflow), ["checks-dicomweb"]);
});

test("the first paired worker and a zero display epoch remain valid with a positive staged generation", () => {
  const rows = packets();
  const witness = rows[1].witness;
  witness.owner.spawn = 0;
  witness.owner.generation = 0;
  witness.after = { ...witness.owner };
  for (const open of witness.route.opens) open.generation = 0;
  const result = normalize(rows).viewerEvidence[1].routeWitness;
  assert.equal(result.owner.spawn, 0);
  assert.equal(result.after.generation, 0);
  assert.equal(result.route.opens[1].decodeGeneration, 3);
});

for (const [field, bad, reason] of [
  ["spawn", -1, /paired-worker spawn/u],
  ["spawn", 0.5, /paired-worker spawn/u],
  ["spawn", "0", /paired-worker spawn/u],
  ["generation", -1, /display epoch/u],
  ["decodeGeneration", 0, /retained decode generation/u],
  ["decodeGeneration", 0x100000000, /retained decode generation/u],
]) {
  test(`rejects invalid ${field} ${bad} even when both opens agree`, () => {
    const rows = packets();
    const witness = rows[1].witness;
    witness.owner[field] = bad;
    witness.after = { ...witness.owner };
    if (field !== "spawn") for (const open of witness.route.opens) open[field] = bad;
    assert.throws(() => normalize(rows), reason);
  });
}

test("normalizes the retained worker echo without exporting row values", () => {
  const req = { kind: "metadata", id: 11, requestToken: 22, generation: 2, decodeGeneration: 3,
    study: triple[0], series: triple[1], instance: triple[2] };
  const opened = { sent: [req], reply: { ...req, parseCount: 1, rows: "[]" }, token: 22, epoch: 2, decode: 3 };
  assert.deepEqual(summarizeMetadataOpen(opened), open(11, 22));
  opened.reply.generation += 1;
  assert.equal(summarizeMetadataOpen(opened).matched, false);
});

for (const [label, alter] of [
  ["unknown fixture", ([row]) => { row.witness.owner.file = "other.dcm"; }],
  ["unheld POST", ([row]) => { row.witness.route.attempts[0].held = "a.2"; }],
  ["off-origin POST", ([row]) => { row.witness.route.attempts[0].sameOrigin = false; }],
  ["wrong route", ([row]) => { row.witness.route.attempts[0].path = "/conformance"; }],
  ["invisible search", ([row]) => { row.witness.search.next[2] = false; }],
  ["empty results", ([, row]) => { row.witness.search.first.tags = []; }],
  ["missing previous", ([, row]) => { row.witness.search.previous[0] = 1; }],
  ["stale remote echo", ([, row]) => { row.witness.route.opens[1].matched = false; }],
  ["different retained generation", ([, row]) => { row.witness.route.opens[1].decodeGeneration = 4; }],
  ["duplicate sheet token", ([, row]) => { row.witness.route.opens[1].token = 22; }],
  ["reparsed remote", ([, row]) => { row.witness.route.opens[1].parseCount = 2; }],
  ["refetched instance", ([, row]) => { row.witness.route.addedFetches = 1; }],
  ["local fallback", ([, row]) => { row.witness.route.addedLocalRequests = 1; }],
  ["changed owner", ([, row]) => { row.witness.after = { ...row.witness.owner, spawn: 5 }; }],
  ["wrong run", ([row]) => { row.runId = "9".repeat(32); }],
  ["guessed provider", ([row]) => { row.provider = "cpu"; }],
  ["duplicate case", rows => { rows[1] = rows[0]; }],
]) {
  test(`normalizer rejects ${label}`, () => {
    const rows = packets();
    alter(rows);
    assert.throws(() => normalize(rows));
  });
}
test("captures one click's stale 410 and current 200 without choosing by arrival", async () => {
  let listener;
  const url = "http://127.0.0.1:39811";
  const page = {
    on: (event, handle) => { assert.equal(event, "response"); listener = handle; },
    off: (event, handle) => { assert.equal(event, "response"); assert.equal(handle, listener); listener = null; },
  };
  const response = ({ path = "/headers", host = url, method = "POST", held, status }) => ({
    url: () => host + path,
    request: () => ({ method: () => method, headerValue: async () => held }),
    status: () => status,
  });
  const opened = await observeLocalHeadersRequest(page, url, async () => {
    listener(response({ held: "a.0", status: 410 }));
    listener(response({ held: "a.1", status: 200, path: "/check" }));
    listener(response({ held: "a.2", status: 200, host: "http://127.0.0.1:39812" }));
    listener(response({ held: "a.2", status: 200, method: "GET" }));
    listener(response({ held: "a.1", status: 200 }));
    return "settled";
  });
  assert.deepEqual(opened, { sheet: "settled", attempts: [native("a.0", 410), native("a.1", 200)] });
  assert.equal(listener, null);
  const rows = packets();
  rows[0].witness.route = { previousOwner: { ...local, held: "a.0" }, attempts: opened.attempts };
  assert.equal(normalize(rows).viewerEvidence[0].routeWitness.route.attempts.at(-1).held, local.held);
  for (const attempts of [
    [native("a.0", 410)],
    [native("a.0", 410), native("a.0", 200)],
    [native("a.0", 410), native("a.2", 200)],
    [native("a.0", 200), native("a.1", 200)],
    [native("a.1", 200), native("a.0", 410)],
  ]) {
    rows[0].witness.route.attempts = attempts;
    assert.throws(() => normalize(rows), /retire the stale lease and settle on the current held file/u);
  }
});

test("normalizer requires unaltered binding and direct success", () => {
  assert.throws(() => normalize([], direct));
  assert.throws(() => normalize(packets(), { ...direct, status: 1 }));
  assert.throws(() => normalize(packets(), { ...direct, after: { ...before, binarySha256: "9".repeat(64) } }));
});

function catalogue() {
  const { viewerEvidence } = normalize();
  const tiers = Object.fromEntries(["A", "B", "C"].map(tier => [
    tier, { state: "not-applicable", reason: "Attribute search uses the Headers sheet." },
  ]));
  const reference = { method: "unverified", version: "5.8.2", claim: "Synthetic headers", reason: "No paired result." };
  const workflows = viewerEvidence.map(({ workflow, control, invocation, case: name, source, providerScope }) => ({
    workflow, control, sources: [source], moreRow: "metadata-headers", delivery: "partial", reference, tiers,
    features: ["F-249"], cases: [{ invocation, case: name, source, providerScope, script: before.script }],
  }));
  return {
    expectedTree: before.tree, tree: before.tree, artifactDigest: before.artifactDigest, workflows,
    renderedRows: workflows.map(({ workflow, sources, moreRow, delivery }) =>
      ({ workflow, sources, moreRow, delivery, tiers, reference })),
    allocation: { stories: [{ fid: "F-249", eid: "E1.1", sprint: "S48" }] },
    backlog: "| F-249 | E1.1 | S48 | synthetic headers | All | 1w | done |",
    currentSprint: "# Synthetic scope",
    scopePolicy: { decisions: [{ fid: "F-249", sprint: "S48", kind: "workflow", leaves: workflows.map(row => row.workflow) }] },
    invocations: [{ invocation: before.invocation, script: before.script, args: [], kind: "browser-candidate" }],
    viewerEvidence, referenceProfiles: [], referenceEvidence: [],
  };
}

test("the exact two positive Headers actions validate without a raster tier", () => validateInventory(catalogue()));
for (const [label, alter, reason] of [
  ["Checks substitution", input => { input.viewerEvidence[1].providerScope = "checks-ui"; }, /without a graphics tier/u],
  ["wrong source", input => { input.workflows[1].cases[0].source = "local"; }, /exact local or DICOMweb/u],
  ["unregistered args", input => { input.invocations[0].args = ["--search"]; }, /without a graphics tier/u],
  ["renderer", input => { input.viewerEvidence[0].provider = "cpu"; }, /without a graphics tier/u],
  ["changed text disclosure", input => { input.workflows[0].tiers.A = { state: "unmeasured", reason: "Wrong." }; }, /not applicable/u],
  ["stale worker", input => { input.viewerEvidence[1].routeWitness.route.opens[0].generation = 7; }, /invalid observed Headers/u],
  ["cross-run join", input => { input.viewerEvidence[0].runId = "2".repeat(32); }, /one observed acquisition/u],
]) {
  test(`inventory rejects ${label}`, () => {
    const input = catalogue();
    alter(input);
    assert.throws(() => validateInventory(input), reason);
  });
}
