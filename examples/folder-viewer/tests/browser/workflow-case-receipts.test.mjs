import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { createCaseObserver, normalizePriors, observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";
import { validateInventory } from "./workflow-coverage.mjs";

const binding = { tree: "a".repeat(40), runId: "b".repeat(32), artifactDigest: "c".repeat(64),
  scriptSha256: "d".repeat(64), binarySha256: "e".repeat(64), servedAssetsSha256: "f".repeat(64),
  invocation: "priors/default", script: "examples/folder-viewer/tests/browser/priors.mjs" };
const direct = { before: binding, after: { ...binding }, status: 0, signal: null };
const definitions = [
  ["prior-filter-pages", "#prior-search", null],
  ["prior-two-cells", "#remote-display", 2],
  ["prior-held-release-reopen", "#remote-local", 2],
  ["prior-local-duplicate-and-preset", "#remote-display", 1],
  ["prior-derived-mpr-ownership", "#remote-local", 1],
];

const queryWitness = {
  queryPages: [{ offset: 0, limit: 25 }, { offset: 25, limit: 25 }],
  visibleRows: [25, 1], nextPageHidden: true, staleReplyRetired: true,
};

async function packets() {
  const rows = [];
  const observer = createCaseObserver({ runId: binding.runId, viewerUrl: "http://localhost:3000",
    observeControl: async (_page, _url, _scope, selector) => ({ selector, visible: true, enabled: true }) });
  assert.throws(() => observer.settle("prior-filter-pages"), /without its observed action/);
  assert.throws(() => observer.finish(binding.binarySha256, binding.servedAssetsSha256, line => rows.push(line)), /did not settle/);
  assert.deepEqual(rows, []);
  for (const [name, control, renderers] of definitions) {
    await observer.reach({}, name);
    observer.settle(name, renderers === null ? queryWitness : { renderers, adapterRequests: 0, webglContextAttempts: 0 });
    assert.equal(typeof control, "string");
  }
  observer.finish(binding.binarySha256, binding.servedAssetsSha256, line => rows.push(line));
  return rows;
}

function inventory(observed) {
  const reference = { method: "unverified", version: "5.8.2", claim: "synthetic claim", reason: "synthetic only" };
  const workflows = observed.viewerEvidence.map(({ workflow, control, invocation, case: name, source, providerScope, tier }) => {
    const item = { invocation, case: name, script: binding.script, source };
    const query = providerScope === "query-ui";
    Object.assign(item, query ? { providerScope } : { tier });
    return { workflow, control, moreRow: "prior-study-reading", features: ["F-257"], delivery: "partial",
      sources: [source], cases: [item], reference,
      tiers: query
        ? Object.fromEntries(["A", "B", "C"].map(key => [key, { state: "not-applicable", reason: "Query result" }]))
        : { A: { state: "unmeasured", reason: "synthetic" }, B: { state: "unmeasured", reason: "synthetic" },
          C: { state: "available", evidence: item } } };
  });
  return { expectedTree: binding.tree, tree: binding.tree, artifactDigest: binding.artifactDigest,
    allocation: { stories: [{ fid: "F-257", eid: "E1.1", sprint: "S50" }] },
    backlog: "| F-257 | E1.1 | S50 | synthetic | All | 1w | done |",
    scopePolicy: { decisions: [{ fid: "F-257", sprint: "S50", kind: "workflow", leaves: workflows.map(row => row.workflow) }] },
    invocations: [{ invocation: binding.invocation, script: binding.script, kind: "browser-candidate" }],
    workflows, renderedRows: globalThis.structuredClone(workflows), viewerEvidence: observed.viewerEvidence,
    referenceProfiles: [], referenceEvidence: [] };
}

test("synthetic query actions carry positive source evidence without a raster tier", async () => {
  const observed = normalizePriors((await packets()).join("\n"), direct);
  assert.equal(observed.viewerEvidence.length, 3);
  const query = observed.viewerEvidence.find(row => row.workflow === "prior-search");
  assert.equal(query.providerScope, "query-ui");
  assert.equal(Object.hasOwn(query, "tier"), false);
  assert.equal(Object.hasOwn(query, "provider"), false);
  assert.deepEqual(query.routeWitness, queryWitness);
  assert.equal(observed.scopedObservations.length, 2);
  assert(!observed.scopedObservations.some(row => "tier" in row));
  validateInventory(inventory(observed));
});

test("even a settled query receipt needs the exact visible action, source, tree and query results", async () => {
  const observed = normalizePriors((await packets()).join("\n"), direct);
  const input = inventory(observed);
  const checks = [
    [row => { delete row.routeWitness; }, /missing exact query and settled Images evidence/],
    [row => { row.routeWitness.visibleRows = [25, 2]; }, /missing exact query and settled Images evidence/],
    [row => { row.control = "#remote-display"; }, /missing exact query and settled Images evidence/],
    [row => { row.enabled = false; }, /missing exact query and settled Images evidence/],
    [row => { row.provider = "cpu"; }, /missing exact query and settled Images evidence/],
    [row => { row.source = "local"; }, /missing successful named case on the exact candidate/],
    [row => { row.tree = "1".repeat(40); }, /missing successful named case on the exact candidate/],
    [row => { row.artifactDigest = "1".repeat(64); }, /missing successful named case on the exact candidate/],
  ];
  for (const [change, error] of checks) {
    const altered = globalThis.structuredClone(input);
    change(altered.viewerEvidence.find(row => row.workflow === "prior-search"));
    assert.throws(() => validateInventory(altered), error);
  }
  const altered = globalThis.structuredClone(input);
  for (const group of [altered.workflows, altered.renderedRows]) {
    group.find(row => row.workflow === "prior-search").tiers.C = { state: "unmeasured", reason: "falsely needs a raster" };
  }
  assert.throws(() => validateInventory(altered), /query-only workflow needs tier C to be not applicable/);
  validateInventory(input);
});

test("raw provider-only or incorrect selected query results never normalize", async () => {
  const rows = await packets();
  const query = JSON.parse(rows[0].slice(receiptPrefix.length));
  const emit = alteration => [receiptPrefix + JSON.stringify({ ...query, ...alteration }), ...rows.slice(1)].join("\n");
  assert.throws(() => normalizePriors(emit({ routeWitness: undefined }), direct), /lacks exact request and settled UI/);
  assert.throws(() => normalizePriors(emit({ routeWitness: { ...queryWitness, nextPageHidden: false } }), direct),
    /lacks exact request and settled UI/);
  assert.throws(() => normalizePriors(emit({ providerWitness: { renderers: 1 } }), direct), /cannot report a renderer/);
});

test("a direct failure or before/after source or artifact drift cannot certify settled packets", async () => {
  const output = (await packets()).join("\n");
  assert.throws(() => normalizePriors(output, { ...direct, status: 1 }), /did not pass directly/);
  assert.throws(() => normalizePriors(output, { ...direct, signal: "SIGTERM" }), /interrupted/);
  assert.throws(() => normalizePriors(output, { ...direct, after: { ...binding, artifactDigest: "5".repeat(64) } }), /binding changed/);
});

test("missing, foreign, wrong-control, changed-served-asset and false-provider packets refuse", async () => {
  const rows = await packets();
  const pack = record => receiptPrefix + JSON.stringify(record);
  const row = JSON.parse(rows[1].slice(receiptPrefix.length));
  assert.throws(() => normalizePriors(rows.slice(0, -1).join("\n"), direct), /all named/);
  for (const [alter, pattern] of [
    [{ runId: "9".repeat(32) }, /different acquisition/],
    [{ control: { ...row.control, enabled: false } }, /actual enabled control/],
    [{ servedAssetsSha256: "9".repeat(64) }, /different product assets/],
    [{ providerWitness: { ...row.providerWitness, adapterRequests: 1 } }, /lacks worker evidence/],
  ]) {
    assert.throws(() => normalizePriors([rows[0], pack({ ...row, ...alter }), ...rows.slice(2)].join("\n"), direct), pattern);
  }
});

test("served bytes must match the supplied locked route inventory", async () => {
  const documentAssets = ["/lib/ocelli-core/document-codec.js", "/lib/ocelli-core/generated/document-wasm.js"];
  const presentationAssets = ["/lib/ocelli-presentation/ocelli_wasm.js", "/lib/ocelli-presentation/ocelli_wasm_bg.wasm"];
  const paths = ["/", "/decode-worker.js", "/render-worker.js", "/volume-worker.js", "/lib/ocelli-core/index.js",
    "/lib/ocelli-core/dicomweb-viewer.js", ...documentAssets, ...presentationAssets,
    "/lib/ocelli-wasm/ocelli_wasm.js", "/lib/ocelli-wasm/ocelli_wasm_bg.wasm",
    "/lib/ocelli-wasm-decode/ocelli_wasm.js", "/lib/ocelli-wasm-decode/ocelli_wasm_bg.wasm",
    "/lib/ocelli-volume/ocelli_wasm.js", "/lib/ocelli-volume/ocelli_wasm_bg.wasm",
    "/lib/ocelli-wasm-checks/ocelli_wasm.js", "/lib/ocelli-wasm-checks/ocelli_wasm_bg.wasm"];
  const manifest = Object.fromEntries(paths.map(path => [path, createHash("sha256").update(path).digest("hex")]));
  const request = async url => ({ ok: true, url: url.href, arrayBuffer: async () => Buffer.from(url.pathname) });
  assert.match(await observeServedAssets("http://localhost:3000", manifest, request), /^[0-9a-f]{64}$/);
  for (const asset of [...documentAssets, ...presentationAssets]) {
    const missing = { ...manifest };
    delete missing[asset];
    await assert.rejects(observeServedAssets("http://localhost:3000", missing, request), /assets are incomplete/);
    await assert.rejects(observeServedAssets("http://localhost:3000", { ...manifest, [asset]: "a".repeat(64) }, request),
      /differs from the runner/);
  }
  await assert.rejects(observeServedAssets("http://localhost:3000", { ...manifest, "/decode-worker.js": "a".repeat(64) }, request),
    /differs from the runner/);
  await assert.rejects(observeServedAssets("http://localhost:3000", { ...manifest, "/": "a".repeat(64) }, request),
    /differs from the runner/);
});
