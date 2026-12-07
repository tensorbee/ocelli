import assert from "node:assert/strict";
import test from "node:test";
import { normalizeFolderRotation, normalizeViewTools } from "./folder-rotation-case-receipts.mjs";
import { linkedActions } from "./linked-geometry-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";
import { validateInventory } from "./workflow-coverage.mjs";

const sha = "a".repeat(64);
const before = { tree: "b".repeat(40), runId: "c".repeat(32), invocation: "view-tools/default",
  script: "examples/folder-viewer/tests/browser/view-tools.mjs", artifactDigest: sha, acquisitionDigest: sha,
  binarySha256: sha, servedAssetsSha256: sha, scriptSha256: sha };
const holder = "folder-id";
const paint = (rotation, revision) => ({ source: "folder", file: "v-00.dcm", series: "2.25.283201",
  sop: "2.25.283200.1", frame: 0, index: 0, load: 3, held: holder, paint: revision, rotation });

function fixture() {
  const line = Array.from({ length: 48 }, (_, x) => Math.min(255, 102 + 6 * x));
  const gray = Array.from({ length: 32 }, () => line).flat();
  const crop = [...line].reverse().flatMap(value => Array.from({ length: 32 }, () => [value, value, value, 255]).flat());
  return { ...before, name: "folder-acquired-planar-rotation",
    control: { selector: "#tool-rotate-planar", visible: true, enabled: true },
    witness: {
      before: paint(0, 5), dragged: paint(330, 5), wheeled: paint(350, 5), quadrant: { ...paint(270, 9), crop },
      native: { held: holder, frame: "0", method: "POST", status: 200, extent: [48, 32], gray },
      metrics: { cssTurn: "counter-clockwise-30", labelRetained: true, refusal: "multiple of 90",
        wheelKeepsFrame: true, direct270Equal: true },
    } };
}

const packet = row => "F262_FOLDER_ROTATION " + JSON.stringify(row);
const run = (row, options) => normalizeFolderRotation(packet(row), { before, after: before, status: 0, signal: null, ...options });

test("a held Folder frame yields registered tierless evidence with exact quadrant pixels", () => {
  const result = run(fixture());
  assert.equal(result.viewerEvidence.length, 1);
  const [row] = result.viewerEvidence;
  assert.equal(row.runId, before.runId);
  assert.equal(row.outcome, "observed");
  assert.deepEqual([row.workflow, row.source, row.providerScope, row.control],
    ["stack-planar-rotation", "local", "stack-ui-canvas", "#tool-rotate-planar"]);
  assert.equal(Object.hasOwn(row, "tier"), false);
  assert.equal(Object.hasOwn(row, "provider"), false);
  const withTier = { ...before, tier: "C" };
  assert.throws(() => run(fixture(), { before: withTier, after: withTier }), /no image-render tier/u);
  assert.throws(() => run({ ...fixture(), provider: "cpu" }), /no image-render tier/u);
});

test("the action cannot be remapped onto synthetic or unrelated display", () => {
  for (const patch of [{ source: "synthetic" }, { file: "v-01.dcm" }, { sop: "2.25.283200.2" },
    { frame: 1 }, { index: 1 }, { load: 4 }, { held: "peer" }, { rotation: 10 }]) {
    const row = fixture();
    Object.assign(row.witness.wheeled, patch);
    assert.throws(() => run(row));
  }
});

test("stale, differently rotated, source-swapped and missing physical bytes refuse", () => {
  for (const change of [
    row => { row.witness.quadrant.paint = 5; },
    row => { row.witness.quadrant.crop.reverse(); },
    row => { row.witness.quadrant.crop[0] = 0; },
    row => { row.witness.quadrant.crop = []; },
    row => { row.witness.native.held = "different-file"; },
    row => { row.witness.native.gray[0] = 101; },
    row => { row.witness.metrics.wheelKeepsFrame = false; },
  ]) {
    const row = fixture();
    change(row);
    assert.throws(() => run(row));
  }
});

test("direct failures, artifact drift, unobserved control and duplicate cases refuse", () => {
  const row = fixture();
  assert.throws(() => run(row, { status: 1 }));
  assert.throws(() => run(row, { signal: "SIGINT" }));
  assert.throws(() => run(row, { after: { ...before, artifactDigest: "d".repeat(64) } }));
  assert.throws(() => run({ ...row, control: { ...row.control, enabled: false } }));
  assert.throws(() => normalizeFolderRotation(packet(row) + "\n" + packet(row), { before, after: before, status: 0, signal: null }));
});

function linkedPacket(purpose) {
  const frameOfReference = "2.25.283000";
  const frames = [
    { cell: 0, file: "g1-0.dcm", sop: "2.25.283051", series: "2.25.283052", index: 0, frame: 0,
      held: "f.a", frameOfReference, plane: "0e0,0e0,0e0,1e0,0e0,0e0,0e0,1e0,0e0,7e-1,5e-1,96,128" },
    { cell: 1, file: "g2-0.dcm", sop: "2.25.283053", series: "2.25.283054", index: 0, frame: 0,
      held: "f.b", frameOfReference, plane: "3.2e1,0e0,5e1,0e0,1e0,0e0,0e0,0e0,-1e0,7e-1,5e-1,128,96" },
  ];
  const forward = [64.5, 0.5, 64.5, 68.35714285714286];
  const line = purpose === "cut" ? forward : [...forward.slice(2), ...forward.slice(0, 2)];
  const { name, control: selector } = linkedActions[purpose];
  return receiptPrefix + JSON.stringify({ name, control: { selector, visible: true, enabled: true },
    runId: before.runId, binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256,
    witness: {
      scene: { source: "folder", activeCell: 0, frames, pressed: true,
        strokes: Array.from({ length: 2 }, () => ({ coordinates: line, visible: true, layerOwned: true })) },
      route: { method: "POST", path: "/link", sameOrigin: true, status: 200,
        body: `source 0 ref ${frameOfReference} ${frames[0].plane}\nsource 1 ${purpose} ${frameOfReference} ${frames[1].plane}\ntarget 0 0 0 ${frameOfReference} ${frames[0].plane}`,
        reply: { sources: [{ cell: 0, purpose: "ref", uid: frameOfReference, targets: [] },
          { cell: 1, purpose, uid: frameOfReference, targets: [{ cell: 0, index: null, line, reason: "" }] }] },
      },
    },
  });
}

const direct = { before, after: before, status: 0, signal: null };
const combined = () => [linkedPacket("cut"), linkedPacket("grid"), packet(fixture())];
test("the combined registered invocation requires both original linked cases and Folder rotation", () => {
  const raw = combined();
  const result = normalizeViewTools(raw.join("\n"), direct);
  assert.deepEqual(result.scopedObservations, []);
  assert.deepEqual(result.viewerEvidence.map(row => row.workflow), [
    "linked-slice-intersection", "linked-overlay-grid", "stack-planar-rotation",
  ]);
  assert(result.viewerEvidence.every(row => row.runId === before.runId));
  for (const missing of [0, 1, 2]) {
    assert.throws(() => normalizeViewTools(raw.filter((_, index) => index !== missing).join("\n"), direct));
  }
  assert.throws(() => normalizeViewTools([...raw, packet(fixture())].join("\n"), direct));
  assert.throws(() => normalizeViewTools([...raw.slice(0, 2), packet({ ...fixture(), runId: "d".repeat(32) })].join("\n"), direct));
  assert.throws(() => normalizeViewTools(raw.join("\n"), { ...direct, status: 1 }));
});

function inventory() {
  const { viewerEvidence } = normalizeViewTools(combined().join("\n"), direct);
  const tiers = Object.fromEntries(["A", "B", "C"].map(tier => [tier, { state: "unmeasured", reason: "No tier evidence" }]));
  const reference = { version: "5.8.2", method: "unverified", claim: "Native view tools", reason: "No paired reference" };
  const workflows = viewerEvidence.map(row => {
    const { workflow, invocation, control, providerScope, source, case: name } = row;
    return { workflow, control, moreRow: "measurements-roi", features: ["F-283"], delivery: "partial",
      sources: [source], cases: [{ invocation, script: before.script, source, providerScope, case: name }],
      tiers: JSON.parse(JSON.stringify(tiers)), reference: { ...reference } };
  });
  return {
    tree: before.tree, expectedTree: before.tree, artifactDigest: before.artifactDigest, viewerEvidence, workflows,
    renderedRows: workflows.map(({ workflow, moreRow, delivery, sources, tiers, reference }) =>
      JSON.parse(JSON.stringify({ workflow, moreRow, delivery, sources, tiers, reference }))),
    invocations: [{ invocation: before.invocation, script: before.script, kind: "browser-candidate", args: [] }],
    allocation: { stories: [{ fid: "F-283", eid: "E2", sprint: "S49" }] },
    backlog: "| F-283 | E2 | S49 | View tools | All | 1w | done |",
    currentSprint: "# S50",
    scopePolicy: { decisions: [{ fid: "F-283", sprint: "S49", kind: "workflow", leaves: workflows.map(row => row.workflow) }] },
    referenceProfiles: [{ version: "5.8.2", digest: sha }, { version: "5.28.0", digest: "e".repeat(64) }],
    referenceEvidence: [],
  };
}

test("coverage refuses supplemental argv, changed-acquisition linkage and a raster tier", () => {
  validateInventory(inventory());
  for (const [mutate, reason] of [
    [i => { i.invocations[0].args = ["--folder-planar-rotation"]; }, /without a graphics tier/u],
    [i => { i.viewerEvidence[2].runId = "d".repeat(32); }, /different acquisitions/u],
    [i => { i.viewerEvidence[2].provider = "cpu"; }, /without a graphics tier/u],
    [i => { i.viewerEvidence[2].tier = "C"; }, /missing successful named case/u],
    [i => { i.viewerEvidence[2].routeWitness.quadrant.crop[0] = 0; }, /invalid observed stack canvas witness/u],
    [i => {
      i.workflows[2].tiers.C.state = i.renderedRows[2].tiers.C.state = "not-applicable";
    }, /Folder rotation keeps tier C unmeasured/u],
  ]) {
    const input = inventory();
    mutate(input);
    assert.throws(() => validateInventory(input), reason);
  }
});
