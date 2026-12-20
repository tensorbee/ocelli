import assert from "node:assert/strict";
import test from "node:test";
import { filterCases, normalizeFilters } from "./filter-case-receipts.mjs";

test("filter evidence binds the actual route, run, strength and restored remote frame", () => {
  const route = filterCases.find(item => item.source === "dicomweb");
  const digest = "a".repeat(64);
  const identity = { runId: "b".repeat(32), binarySha256: digest, servedAssetsSha256: digest };
  const before = { ...identity, tree: "c".repeat(40), invocation: route.invocation, script: route.script,
    artifactDigest: digest, acquisitionDigest: digest, scriptSha256: digest };
  const packet = { ...route, ...identity, action: { selector: route.control, visible: true, enabled: true },
    frames: [87, 0, 44, 64, 44, 87].map(v => Array(4).fill([v, v, v, 255])) };
  const normalize = (extra, status = 0) => normalizeFilters("F262_FILTER " + JSON.stringify({ ...packet, ...extra }),
    { before, after: before, status, signal: null });
  assert.equal(normalize({}).viewerEvidence[0].provider, "cpu");
  for (const extra of [{ source: "local" }, { tier: "A" }, { runId: "0".repeat(32) },
    { frames: packet.frames.slice(1) }, { action: { ...packet.action, enabled: false } }]) {
    assert.throws(() => normalize(extra));
  }
  assert.throws(() => normalize({}, 1));
  packet.frames[4][0][0] = 87;
  assert.throws(() => normalize({}));
});
