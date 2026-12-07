import assert from "node:assert/strict";
import { isDeepStrictEqual } from "node:util";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { readFile } from "node:fs/promises";

import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets } from "./workflow-case-receipts.mjs";

const hex = /^[0-9a-f]{64}$/;
export const checksReceiptPrefix = "F262_CHECKS_CASE ";
const roots = "examples/folder-viewer/tests/browser";
const commonFindings = [
  ["(0008,0080)", "VALUE-LENGTH"],
  ["(0010,1010)", "AS-FORMAT"],
];
const definitions = {
  "conformance/default": {
    workflow: "checks-local", case: "local-checks-four-findings", script: `${roots}/conformance.mjs`,
    source: "local",
    witness: {
      request: "checks-part10", reply: "checks-part10", matchedReply: true, requests: 1,
      completedLocalTransfer: true, workerTerminations: 1, reportBadge: 4,
      findings: [["(0008,0018)", "TYPE1-EMPTY"], ["(0008,0060)", "TYPE1-EMPTY"], ...commonFindings],
      serverChecksRequests: 0,
    },
  },
  "metadata/default": {
    workflow: "checks-dicomweb", case: "dicomweb-retained-checks-two-findings", script: `${roots}/metadata.mjs`,
    source: "dicomweb",
    witness: {
      request: "checks-staged", reply: "checks-staged", matchedReply: true, requests: 1,
      reportRows: 2, retainedParse: 1,
      findings: commonFindings, instanceFetches: 1, reportReusedOnSecondFrame: true,
      serverChecksRequests: 0,
    },
  },
};
const control = "#headers";

export function isChecksCase(workflow, invocation, name, source) {
  if (!Object.hasOwn(definitions, invocation)) return false;
  const definition = definitions[invocation];
  return definition.workflow === workflow && definition.case === name && definition.source === source;
}

export async function createChecksRun(invocation, env = process.env) {
  const runId = env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  if (!runId) return null;
  assert.match(runId, /^[0-9a-f]{32}$/);
  assert(Object.hasOwn(definitions, invocation));
  const definition = definitions[invocation];
  const binary = env.OCELLI_WORKFLOW_RECEIPTS_BINARY;
  assert(binary, "Checks evidence requires the bound release viewer");
  const assets = JSON.parse(await readFile(env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
  const required = ["conformance", "conformance.generated", "bulk", "commands", "ocelli-error", "options", "generated"];
  assert(required.every(name => Object.hasOwn(assets, `/lib/ocelli-core/${name}.js`)),
    "Checks evidence requires the common Core report converter and copy assets");
  let origin, action, routeWitness, servedAssetsSha256;
  let verified = false;
  return {
    binary,
    async start(url) {
      assert(!origin);
      origin = url;
      servedAssetsSha256 = await observeServedAssets(origin, assets);
    },
    async reach(page) {
      assert(servedAssetsSha256 && !action && !verified);
      action = await observeImagesControl(page, origin, page, control);
    },
    settle(witness) {
      assert(action && !routeWitness && !verified);
      routeWitness = witness;
    },
    async verify() {
      assert(servedAssetsSha256 && !verified);
      assert.equal(await observeServedAssets(origin, assets), servedAssetsSha256);
      verified = true;
    },
    async finish(print) {
      assert(verified, "Checks evidence requires both served product snapshots");
      assert(isChecksWitness(invocation, routeWitness), "named Checks did not settle its actual source and findings");
      const hash = createHash("sha256");
      for await (const chunk of createReadStream(binary)) hash.update(chunk);
      print(checksReceiptPrefix + JSON.stringify({
        case: definition.case, source: definition.source, action, routeWitness,
        runId, binarySha256: hash.digest("hex"), servedAssetsSha256,
      }));
    },
  };
}

export function isChecksWitness(invocation, witness) {
  return Object.hasOwn(definitions, invocation) && isDeepStrictEqual(witness, definitions[invocation].witness);
}

// The launcher binds direct status and the product and acquisition identities
// before and after. The child packet binds the observed served bytes and action.
export function normalizeChecks(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "registered Checks browser suite failed");
  assert.equal(signal, null, "registered Checks browser suite was interrupted");
  assert.deepEqual(after, before, "Checks source, artifact or acquisition binding changed");
  assert(Object.hasOwn(definitions, before.invocation), "unknown Checks invocation");
  const definition = definitions[before.invocation];
  assert.equal(before.script, definition.script);
  assert.match(before.tree, /^[0-9a-f]{40}$/);
  assert.match(before.runId, /^[0-9a-f]{32}$/);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], hex);
  }
  const packets = stdout.split(/\r?\n/).filter(line => line.startsWith(checksReceiptPrefix));
  assert.equal(packets.length, 1, "one settled Checks case is required");
  const row = JSON.parse(packets[0].slice(checksReceiptPrefix.length));
  const { case: name, source, action, routeWitness, ...keys } = row;
  assert.deepEqual(keys, {
    runId: before.runId, binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256,
  }, "Checks packet belongs to a different acquisition");
  assert.equal(name, definition.case);
  assert.equal(source, definition.source);
  assert.deepEqual(action, { selector: control, visible: true, enabled: true });
  assert(isChecksWitness(before.invocation, routeWitness), "missing source-specific Checks ownership or findings");
  return {
    binding: { ...before },
    viewerEvidence: [{
      workflow: definition.workflow, invocation: before.invocation, case: name, source, control,
      tree: before.tree, artifactDigest: before.artifactDigest, exit: status, outcome: "observed",
      visible: action.visible, enabled: action.enabled, settled: true, forced: false,
      providerScope: "checks-ui", routeWitness,
    }],
    scopedObservations: [],
  };
}
