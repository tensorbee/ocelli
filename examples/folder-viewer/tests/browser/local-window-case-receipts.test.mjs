/* global structuredClone */
import assert from "node:assert/strict";
import test from "node:test";
import { localWindowCase, normalizeLocalWindow, verifyLocalWindowWitness } from "./local-window-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";
import { validateInventory } from "./workflow-coverage.mjs";

const frame = (index, rev, center, width, gray) => ({
  cell: 0, index, seriesUid: "2.25.21301", sop: "2.25.21301" + index, file: `ct-${index}.dcm`, frame: 0,
  held: "fixture." + index, current: true, canvas2d: true, tool: true, revision: rev,
  extent: [32, 32], pixels: [[gray, gray, gray, 255], [0, 0, 0, 255]], override: [center, width, "LINEAR"],
  corner: `WW ${width}  WL ${center}  manual`, fault: "",
});
const oldRequest = { path: "POST /preview", file: "fixture.0", frame: "0", center: "172", width: "575", fn: "LINEAR" };
const witness = {
  initial: frame(0, 1, 80, 460, 106), held: frame(1, 2, 80, 460, 106), settled: frame(1, 3, 172, 575, 69),
  oldRequest, oldTerminal: { kind: "completed", status: 200 },
  native: { ...oldRequest, file: "fixture.1", status: 200, mime: "application/octet-stream", shape: [32, 32, 1],
    length: 1024, responseFrame: "0", responseWindow: [172, 575, "LINEAR"], pixels: [69, 0] },
};
const sha = "f".repeat(64), tree = "c".repeat(40);
const before = { invocation: localWindowCase.invocation, script: localWindowCase.script, tree, runId: "1".repeat(32),
  artifactDigest: sha, acquisitionDigest: sha, scriptSha256: sha, binarySha256: sha, servedAssetsSha256: sha };
const packet = { invocation: before.invocation, runId: before.runId, name: localWindowCase.case,
  binarySha256: sha, servedAssetsSha256: sha, witness, action: { selector: localWindowCase.control, visible: true, enabled: true } };
const normalized = (value = packet, result = { status: 0, signal: null }) =>
  normalizeLocalWindow(receiptPrefix + JSON.stringify(value), { before, after: before, ...result });

test("native local window owns the held and then the actual current painted frame", () => {
  assert.deepEqual(verifyLocalWindowWitness(witness), { tier: "C", provider: "cpu" });
  assert.deepEqual(verifyLocalWindowWitness({ ...witness, oldTerminal: { kind: "aborted" } }), { tier: "C", provider: "cpu" });
  for (const mutate of [
    value => { value.oldRequest.file = "fixture.1"; },
    value => { value.oldTerminal.status = 410; },
    value => { value.held.current = false; },
    value => { value.held.override = [172, 575, "LINEAR"]; },
    value => { value.settled.held = value.initial.held; },
    value => { value.settled.revision = 2; },
    value => { value.settled.pixels[0][1] = 106; },
    value => { value.native.responseFrame = "1"; },
    value => { value.native.shape[2] = 3; },
    value => { value.native.file = value.initial.held; },
  ]) {
    const changed = structuredClone(witness);
    mutate(changed);
    assert.throws(() => verifyLocalWindowWitness(changed));
  }
});

test("keeps missing CPU route evidence scoped and refuses a supplied rendering tier", () => {
  for (const edited of [{ ...witness, native: null },
    { ...witness, settled: { ...witness.settled, canvas2d: false } }]) {
    const row = normalized({ ...packet, witness: edited });
    assert.deepEqual(row.viewerEvidence, []);
    assert.equal(row.scopedObservations[0].outcome, "unmeasured");
    assert(!Object.hasOwn(row.scopedObservations[0], "provider"));
  }
  assert.equal(normalized().viewerEvidence[0].provider, "cpu");
  assert.throws(() => normalized({ ...packet, tier: "A" }));
  assert.throws(() => normalized(packet, { status: 1, signal: null }));
});

test("catalogue accepts only the registered Window level action with native raster and held paint", () => {
  const { workflow, invocation, script, control, source, case: name } = localWindowCase;
  const candidate = { invocation, script, case: name, source, tier: "C" };
  const row = { workflow, control, moreRow: "viewer-window-ownership", features: ["F-280"], delivery: "partial",
    sources: [source], cases: [candidate],
    reference: { version: "5.8.2", method: "unverified", reason: "No comparison.", claim: "Synthetic local ownership" },
    tiers: { A: { state: "unmeasured", reason: "No evidence." }, B: { state: "unmeasured", reason: "No evidence." },
      C: { state: "available", evidence: candidate } } };
  const input = { tree, expectedTree: tree, artifactDigest: sha, currentSprint: "# synthetic coverage",
    allocation: { stories: [{ fid: "F-280", eid: "E4.1", sprint: "S48" }] },
    backlog: "| F-280 | E4.1 | S48 | Synthetic | All | 1w | done |",
    scopePolicy: { decisions: [{ fid: "F-280", sprint: "S48", kind: "workflow", leaves: [workflow] }] },
    invocations: [{ invocation, script, args: [], kind: "browser-candidate" }],
    workflows: [row], renderedRows: [structuredClone(row)], referenceProfiles: [], referenceEvidence: [],
    viewerEvidence: normalized().viewerEvidence };
  validateInventory(input);
  for (const mutate of [
    value => { value.invocations[0].args = ["--unregistered"]; },
    value => { value.viewerEvidence[0].routeWitness.native = null; },
    value => { value.viewerEvidence[0].routeWitness.oldRequest.file = "fixture.1"; },
    value => { value.workflows[0].control = "#tool-wlregion"; },
  ]) {
    const changed = structuredClone(input);
    mutate(changed);
    assert.throws(() => validateInventory(changed), /window-local-ownership/);
  }
});
