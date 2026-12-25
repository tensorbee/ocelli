import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash } from "node:crypto";
import { isDeepStrictEqual } from "node:util";

export const receiptPrefix = "F262_WORKFLOW_CASE ";
const digest = /^[0-9a-f]{64}$/;
const treeId = /^[0-9a-f]{40}$/;
const nonce = /^[0-9a-f]{32}$/;
const cases = new Map([
  ["prior-filter-pages", { workflow: "prior-search", control: "#prior-search", providerScope: "query-ui" }],
  ["prior-two-cells", { workflow: "prior-two-cell-reading", control: "#remote-display", providerScope: "remote-stack", renderers: 2 }],
  ["prior-held-release-reopen", { workflow: "prior-retire-reopen", control: "#remote-local", providerScope: "remote-stack", renderers: 1 }],
  ["prior-local-duplicate-and-preset", { workflow: "prior-two-cell-reading", control: "#remote-display", providerScope: "mixed-peer", renderers: 1 }],
  ["prior-derived-mpr-ownership", { workflow: "prior-retire-reopen", control: "#remote-local", providerScope: "mixed-peer", renderers: 1 }],
]);

export function isSettledPriorQuery(witness) {
  return isDeepStrictEqual(witness, {
    queryPages: [{ offset: 0, limit: 25 }, { offset: 25, limit: 25 }],
    visibleRows: [25, 1],
    nextPageHidden: true,
    staleReplyRetired: true,
  });
}

export async function observeServedAssets(origin, assets, request = fetch) {
  const required = ["/decode-worker.js", "/render-worker.js", "/volume-worker.js", "/lib/ocelli-core/index.js",
    "/lib/ocelli-core/dicomweb-viewer.js",
    "/lib/ocelli-core/document-codec.js",
    "/lib/ocelli-core/generated/document-wasm.js",
    "/lib/ocelli-wasm/ocelli_wasm.js", "/lib/ocelli-wasm/ocelli_wasm_bg.wasm",
    "/lib/ocelli-wasm-decode/ocelli_wasm.js", "/lib/ocelli-wasm-decode/ocelli_wasm_bg.wasm",
    "/lib/ocelli-volume/ocelli_wasm.js", "/lib/ocelli-volume/ocelli_wasm_bg.wasm",
    "/lib/ocelli-wasm-checks/ocelli_wasm.js", "/lib/ocelli-wasm-checks/ocelli_wasm_bg.wasm",
    "/lib/ocelli-presentation/ocelli_wasm.js", "/lib/ocelli-presentation/ocelli_wasm_bg.wasm"];
  const rows = Object.entries(assets).sort(([a], [b]) => a.localeCompare(b, "en"));
  assert(required.every(path => Object.hasOwn(assets, path)), "the expected served product assets are incomplete");
  for (const [path, expected] of rows) {
    assert(path === "/" || /^\/[a-zA-Z0-9._/-]+$/.test(path));
    assert.match(expected, digest);
    const url = new URL(path, origin);
    assert.equal(url.origin, new URL(origin).origin);
    const response = await request(url);
    assert(response.ok && response.url === url.href, "required product asset was not served");
    assert.equal(createHash("sha256").update(Buffer.from(await response.arrayBuffer())).digest("hex"),
      expected, "served product asset differs from the runner's manifest");
  }
  return createHash("sha256").update(JSON.stringify(rows)).digest("hex");
}

export function createCaseObserver({ runId, viewerUrl, observeControl }) {
  assert.match(runId, nonce);
  const reached = new Map(), settled = new Map();
  return {
    async reach(page, name) {
      const definition = cases.get(name);
      assert(definition && !reached.has(name), "duplicate or unknown workflow action");
      reached.set(name, await observeControl(page, viewerUrl, page, definition.control));
    },
    settle(name, witness = null) {
      const control = reached.get(name);
      assert(control && !settled.has(name), "case settled without its observed action or settled twice");
      const observed = cases.get(name).providerScope === "query-ui"
        ? { routeWitness: witness }
        : { providerWitness: witness };
      settled.set(name, { name, control, ...observed });
    },
    finish(binarySha256, servedAssetsSha256, print) {
      assert.match(binarySha256, digest);
      assert.match(servedAssetsSha256, digest);
      assert.equal(settled.size, cases.size, "a required Priors case did not settle");
      for (const record of settled.values()) {
        print(receiptPrefix + JSON.stringify({ ...record, runId, binarySha256, servedAssetsSha256 }));
      }
    },
  };
}

function verifyBinding(binding) {
  assert.match(binding.tree, treeId);
  for (const name of ["artifactDigest", "binarySha256", "scriptSha256", "servedAssetsSha256"]) {
    assert.match(binding[name], digest);
  }
  assert.match(binding.runId, nonce);
  assert.equal(binding.invocation, "priors/default");
  assert.equal(binding.script, "examples/folder-viewer/tests/browser/priors.mjs");
}

// The runner supplies directly observed process status and rehashed before/after
// source and artifact bindings. Child packets are provisional until then.
export function normalizePriors(output, { before, after, status, signal }) {
  assert.equal(status, 0, "the browser invocation did not pass directly");
  assert.equal(signal, null, "the browser invocation was interrupted");
  verifyBinding(before);
  assert.deepEqual(after, before, "source or artifact binding changed during the browser invocation");
  const raw = output.split(/\r?\n/).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(raw.length, cases.size, "Priors did not supply all named case packets");
  const seen = new Set(), viewerEvidence = [], scopedObservations = [];
  for (const record of raw) {
    const definition = cases.get(record.name);
    assert(definition && !seen.has(record.name), "missing, duplicate or unrecognized Priors case");
    seen.add(record.name);
    assert.equal(record.runId, before.runId, "Priors case belongs to a different acquisition");
    assert.equal(record.binarySha256, before.binarySha256, "Priors applied a different release binary");
    assert.equal(record.servedAssetsSha256, before.servedAssetsSha256, "Priors served different product assets");
    assert.deepEqual(record.control, { selector: definition.control, visible: true, enabled: true },
      "Priors case lacks its actual enabled control");
    const { providerWitness: facts } = record;
    if (definition.renderers) {
      assert(Number.isSafeInteger(facts?.renderers) && facts.renderers >= definition.renderers &&
        facts.adapterRequests === 0 && facts.webglContextAttempts === 0, "remote CPU render route lacks worker evidence");
    } else {
      assert.equal(facts, undefined, "query-only action cannot report a renderer");
      assert.ok(isSettledPriorQuery(record.routeWitness), "Priors query lacks exact request and settled UI evidence");
    }
    const row = {
      workflow: definition.workflow, invocation: before.invocation, case: record.name,
      source: "dicomweb", tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
      control: definition.control, visible: true, enabled: true, settled: true, outcome: "observed", forced: false,
      providerScope: definition.providerScope,
    };
    if (definition.providerScope === "remote-stack") {
      viewerEvidence.push({ ...row, tier: "C", provider: "cpu" });
    } else if (definition.providerScope === "query-ui") {
      viewerEvidence.push({ ...row, routeWitness: record.routeWitness });
    } else {
      scopedObservations.push({ ...row, provider: "cpu-remote-peer" });
    }
  }
  return { binding: { ...before }, viewerEvidence, scopedObservations };
}
