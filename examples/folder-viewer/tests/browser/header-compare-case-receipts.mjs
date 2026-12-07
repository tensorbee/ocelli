import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { compactHeaderCompareWitness, headerCompareCases, headerCompareProviderScope, isHeaderCompareWitness } from "./header-compare-inventory.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "compare/default";
const script = "examples/folder-viewer/tests/browser/compare.mjs";
export const compareControl = headerCompareCases["headers-compare"].control;
export const copyControl = headerCompareCases["headers-explicit-copy"].control;
const hash = value => createHash("sha256").update(value).digest("hex");

export function verifyHeaderCompare(witness) {
  for (const [role, selector] of [["compare", compareControl], ["copy", copyControl]]) {
    assert.deepEqual(witness.controls[role], { selector, enabled: true, visible: true },
      "the public header action was missing");
  }
  for (const workflow of Object.keys(headerCompareCases)) {
    assert.ok(isHeaderCompareWitness(workflow, compactHeaderCompareWitness(workflow, witness)),
      "missing exact local comparison or explicit clipboard evidence");
  }
}

export async function createHeaderCompareObserver({ runId, binary, viewerUrl, assets, observeControl }) {
  assert.match(runId, /^[a-f0-9]{32}$/u);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const controls = {};
  let witness;
  return {
    async reach(page, role) {
      assert(!Object.hasOwn(controls, role));
      controls[role] = await observeControl(page, viewerUrl, page, role === "compare" ? compareControl : copyControl);
    },
    settle(observation) {
      assert(!witness);
      witness = { ...observation, controls };
      verifyHeaderCompare(witness);
    },
    async finish() {
      assert(witness);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      return receiptPrefix + JSON.stringify({
        runId, invocation, binarySha256: hash(await readFile(binary)), servedAssetsSha256, witness,
      });
    },
  };
}

export function normalizeHeaderCompare(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "standing header comparison did not pass directly");
  assert.equal(signal, null);
  assert.deepEqual(before, after);
  assert.equal(before.invocation, invocation);
  assert.equal(before.script, script);
  const records = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix));
  assert.equal(records.length, 1);
  const packet = JSON.parse(records[0].slice(receiptPrefix.length));
  for (const field of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) {
    assert.equal(packet[field], before[field]);
  }
  verifyHeaderCompare(packet.witness);
  const cases = Object.entries(headerCompareCases).map(([workflow, { name, control }]) => ({
    workflow, invocation, case: name, control, source: "local",
    tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
    visible: true, enabled: true, settled: true,
  }));
  return {
    binding: before,
    viewerEvidence: cases.map(item => ({
      ...item, outcome: "observed", forced: false, providerScope: headerCompareProviderScope,
      routeWitness: compactHeaderCompareWitness(item.workflow, packet.witness),
    })),
    scopedObservations: cases.map(item => ({ ...item, outcome: "scoped-headers-observed" })),
  };
}
