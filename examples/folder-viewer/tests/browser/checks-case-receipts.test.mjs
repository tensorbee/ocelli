import assert from "node:assert/strict";
import { test } from "node:test";
import { checksReceiptPrefix, normalizeChecks } from "./checks-case-receipts.mjs";

function example(remote) {
  const d = "a".repeat(64);
  const before = {
    artifactDigest: d, acquisitionDigest: d, scriptSha256: d, binarySha256: d, servedAssetsSha256: d,
    tree: "b".repeat(40), runId: "c".repeat(32), invocation: remote ? "metadata/default" : "conformance/default",
    script: `examples/folder-viewer/tests/browser/${remote ? "metadata" : "conformance"}.mjs`,
  };
  const kind = remote ? "checks-staged" : "checks-part10";
  const common = [["(0008,0080)", "VALUE-LENGTH"], ["(0010,1010)", "AS-FORMAT"]];
  const row = {
    case: remote ? "dicomweb-retained-checks-two-findings" : "local-checks-four-findings",
    source: remote ? "dicomweb" : "local",
    action: { selector: "#headers", visible: true, enabled: true },
    routeWitness: {
      request: kind, reply: kind, matchedReply: true, requests: 1,
      ...(remote ? { reportRows: 2, retainedParse: 1 }
        : { completedLocalTransfer: true, workerTerminations: 1, reportBadge: 4 }),
      findings: remote ? common : [["(0008,0018)", "TYPE1-EMPTY"], ["(0008,0060)", "TYPE1-EMPTY"], ...common],
      serverChecksRequests: 0, ...(remote ? { instanceFetches: 1, reportReusedOnSecondFrame: true } : {}),
    },
    runId: before.runId, binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256,
  };
  return { row, input: { before, after: {...before}, status: 0, signal: null } };
}
const normalize = ({row, input}) => normalizeChecks(checksReceiptPrefix + JSON.stringify(row), input);
for (const remote of [false, true]) {
  test(`normalize ${remote ? "retained DICOMweb" : "local Part 10"} Checks without tier`, () => {
    const probe = example(remote);
    const [result] = normalize(probe).viewerEvidence;
    assert.equal(result.providerScope, "checks-ui");
    assert.equal(result.source, probe.row.source);
    assert.equal(result.artifactDigest, probe.input.before.artifactDigest);
    assert.equal("tier" in result || "provider" in result, false);
  });
}
for (const [name, change] of [
  ["source swap", p => { p.row.source = "local"; }],
  ["missing finding", p => { p.row.routeWitness.findings.pop(); }],
  ["different owning request", p => { p.row.routeWitness.request = "checks-part10"; }],
  ["unmatched reply", p => { p.row.routeWitness.matchedReply = false; }],
  ["repeat upstream fetch", p => { p.row.routeWitness.instanceFetches = 2; }],
  ["source values or extra fields", p => { p.row.routeWitness.values = []; }],
  ["raster tier attribution", p => { p.row.tier = "C"; }],
  ["nonvisible control", p => { p.row.action.visible = false; }],
  ["direct failure", p => { p.input.status = 1; }],
  ["stale acquisition", p => { p.row.runId = "d".repeat(32); }],
  ["artifact drift", p => { p.input.after.artifactDigest = "e".repeat(64); }],
  ["invocation drift", p => { p.input.after.acquisitionDigest = "f".repeat(64); }],
]) {
  test(`reject ${name}`, () => {
    const probe = example(true);
    change(probe);
    assert.throws(() => normalize(probe));
  });
}
