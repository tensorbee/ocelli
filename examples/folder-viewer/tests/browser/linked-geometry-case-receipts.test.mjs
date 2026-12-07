import assert from "node:assert/strict";
import test from "node:test";
import { validateInventory } from "./workflow-coverage.mjs";
import { deserialize, serialize } from "node:v8";
import { linkedActions, normalizeLinkedGeometry } from "./linked-geometry-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const before = {
  tree: "1".repeat(40), runId: "2".repeat(32), invocation: "view-tools/default",
  script: "examples/folder-viewer/tests/browser/view-tools.mjs",
  scriptSha256: "3".repeat(64), artifactDigest: "4".repeat(64), acquisitionDigest: "5".repeat(64),
  binarySha256: "6".repeat(64), servedAssetsSha256: "7".repeat(64),
};
const direct = { before, after: { ...before }, status: 0, signal: null };
const frameOfReference = "2.25.283000";
const frames = [
  { cell: 0, file: "g1-0.dcm", sop: "2.25.283051", series: "2.25.283052", index: 0, frame: 0,
    held: "f.a", frameOfReference, plane: "0e0,0e0,0e0,1e0,0e0,0e0,0e0,1e0,0e0,7e-1,5e-1,96,128" },
  { cell: 1, file: "g2-0.dcm", sop: "2.25.283053", series: "2.25.283054", index: 0, frame: 0,
    held: "f.b", frameOfReference, plane: "3.2e1,0e0,5e1,0e0,1e0,0e0,0e0,0e0,-1e0,7e-1,5e-1,128,96" },
];
const line = [64.5, 0.5, 64.5, 68.35714285714286];
function packet(purpose) {
  const { name, control: selector } = linkedActions[purpose];
  const coordinates = purpose === "cut" ? line : [...line.slice(2), ...line.slice(0, 2)];
  return {
    name, control: { selector, visible: true, enabled: true }, runId: before.runId,
    binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256,
    witness: {
      scene: { source: "folder", activeCell: 0, frames, pressed: true,
        strokes: [{ coordinates, visible: true, layerOwned: true }, { coordinates, visible: true, layerOwned: true }] },
      route: {
        method: "POST", path: "/link", sameOrigin: true, status: 200,
        body: `source 0 ref ${frameOfReference} ${frames[0].plane}\nsource 1 ${purpose} ${frameOfReference} ${frames[1].plane}\ntarget 0 0 0 ${frameOfReference} ${frames[0].plane}`,
        reply: { sources: [
          { cell: 0, purpose: "ref", uid: frameOfReference, targets: [] },
          { cell: 1, purpose, uid: frameOfReference, targets: [{ cell: 0, index: null, line: coordinates, reason: "" }] },
        ] },
      },
    },
  };
}
const serialized = rows => rows.map(row => receiptPrefix + JSON.stringify(row)).join("\n");
const normalize = (changes = () => {}, result = direct) => {
  const rows = [packet("cut"), packet("grid")].map(row => deserialize(serialize(row)));
  changes(rows);
  return normalizeLinkedGeometry(serialized(rows), result);
};

test("both actions emit local SVG named receipts with no raster provider", () => {
  const { viewerEvidence, scopedObservations } = normalize();
  assert.deepEqual(scopedObservations, []);
  assert.deepEqual(viewerEvidence.map(row => [row.workflow, row.source, row.providerScope]), [
    ["linked-slice-intersection", "local", "native-link-svg"],
    ["linked-overlay-grid", "local", "native-link-svg"],
  ]);
  assert(viewerEvidence.every(row => !Object.hasOwn(row, "tier") && !Object.hasOwn(row, "provider")));
});

for (const [title, change] of [
  ["missing packet", rows => rows.pop()],
  ["duplicate action", rows => { rows[1] = rows[0]; }],
  ["relabelled action", rows => { rows[1].control.selector = rows[0].control.selector; }],
  ["hidden control", ([row]) => { row.control.visible = false; }],
  ["stale run", ([row]) => { row.runId = "a".repeat(32); }],
  ["wrong binary", ([row]) => { row.binarySha256 = "a".repeat(64); }],
  ["wrong assets", ([row]) => { row.servedAssetsSha256 = "a".repeat(64); }],
  ["invented renderer", ([row]) => { row.tier = "C"; }],
  ["invented renderer in witness", ([row]) => { row.witness.scene.provider = "CPU"; }],
  ["remote scene", ([row]) => { row.witness.scene.source = "dicomweb"; }],
  ["unpressed control", ([row]) => { row.witness.scene.pressed = false; }],
  ["different active cell", ([row]) => { row.witness.scene.activeCell = 1; }],
  ["anonymous held frame", ([row]) => { row.witness.scene.frames[1].held = "-"; }],
  ["foreign held frame", ([row]) => { row.witness.scene.frames[1].held = "e.b"; }],
  ["owners changed between actions", ([, row]) => { row.witness.scene.frames[1].held = "f.c"; }],
  ["duplicate held owner", ([row]) => { row.witness.scene.frames[1].held = "f.a"; }],
  ["different fixture frame", ([row]) => { row.witness.scene.frames[1].frame = 1; }],
  ["different fixture identity", ([row]) => { row.witness.scene.frames[1].sop = "2.25.283151"; }],
  ["different native plane", ([row]) => { row.witness.scene.frames[1].plane = frames[0].plane; }],
  ["one hidden SVG stroke", ([row]) => { row.witness.scene.strokes[1].visible = false; }],
  ["unowned SVG stroke", ([row]) => { row.witness.scene.strokes[1].layerOwned = false; }],
  ["stale stroke", ([row]) => { row.witness.scene.strokes[1].coordinates = [...line, 0]; }],
  ["wrong shared geometry", ([row]) => { row.witness.route.reply.sources[1].targets[0].line[0] = 65; }],
  ["non-finite coordinate", ([row]) => { row.witness.route.reply.sources[1].targets[0].line[1] = NaN; }],
  ["off-origin link", ([row]) => { row.witness.route.sameOrigin = false; }],
  ["wrong verb", ([row]) => { row.witness.route.method = "GET"; }],
  ["wrong route", ([row]) => { row.witness.route.path = "/preview"; }],
  ["refused route", ([row]) => { row.witness.route.status = 422; }],
  ["wrong requested source", ([row]) => { row.witness.route.body = row.witness.route.body.replace("source 1 cut", "source 2 cut"); }],
  ["wrong requested target", ([row]) => { row.witness.route.body = row.witness.route.body.replace("target 0 0 0", "target 0 1 0"); }],
  ["wrong reply purpose", ([row]) => { row.witness.route.reply.sources[1].purpose = "grid"; }],
  ["wrong reply target", ([row]) => { row.witness.route.reply.sources[1].targets[0].cell = 1; }],
  ["refused reply line", ([row]) => { row.witness.route.reply.sources[1].targets[0].line = null; }],
]) {
  test(`refuses ${title}`, () => assert.throws(() => normalize(change)));
}

for (const [title, result] of [
  ["failed browser", { ...direct, status: 1 }],
  ["interrupted browser", { ...direct, signal: "SIGTERM" }],
  ["changed product", { ...direct, after: { ...before, artifactDigest: "8".repeat(64) } }],
  ["unregistered invocation", { ...direct, before: { ...before, invocation: "view-tools/folder-lens" },
    after: { ...before, invocation: "view-tools/folder-lens" } }],
]) {
  test(`refuses ${title}`, () => assert.throws(() => normalize(undefined, result)));
}

function linkedInventory() {
  const { viewerEvidence } = normalize();
  const tiers = Object.fromEntries(["A", "B", "C"].map(tier => [
    tier, { state: "unmeasured", reason: "No qualifying renderer observation." },
  ]));
  const reference = { method: "unverified", version: "5.8.2", claim: "Synthetic geometry action",
    reason: "No paired result." };
  const workflows = viewerEvidence.map(({ workflow, control, invocation, case: name, source, providerScope }) => ({
    workflow, control, moreRow: "measurements-roi", delivery: "partial", sources: ["local"],
    cases: [{ invocation, script: before.script, case: name, source, providerScope }], tiers, reference,
    features: ["F-283"],
  }));
  return {
    expectedTree: before.tree, tree: before.tree, artifactDigest: before.artifactDigest, workflows,
    renderedRows: workflows.map(({ workflow, moreRow, delivery, sources }) =>
      ({ workflow, moreRow, delivery, sources, tiers, reference })),
    invocations: [{ invocation: before.invocation, script: before.script, args: [], kind: "browser-candidate" }],
    allocation: { stories: [{ fid: "F-283", eid: "E1.1", sprint: "S49" }] },
    backlog: "| F-283 | E1.1 | S49 | synthetic geometry | All | 1w | done |",
    currentSprint: "# Synthetic scope",
    scopePolicy: { decisions: [{ fid: "F-283", sprint: "S49", kind: "workflow", leaves: workflows.map(row => row.workflow) }] },
    viewerEvidence, referenceProfiles: [], referenceEvidence: [],
  };
}

test("catalogue accepts the two exact linked actions with independent tier disclosures", () => {
  validateInventory(linkedInventory());
});

for (const [title, change, reason] of [
  ["Lens variant", input => { input.invocations[0].args = ["--folder-lens"]; }, /without a graphics tier/u],
  ["another script", input => { input.invocations[0].script = "other.mjs"; }, /mismatched permanent named case/u],
  ["changed action", input => { input.workflows[1].control = "#toggle-sliceinter"; }, /exact local native geometry action/u],
  ["graphics provider", input => { input.viewerEvidence[1].provider = "cpu"; }, /without a graphics tier/u],
  ["unknown proof scope", input => { input.viewerEvidence[0].providerScope = "stack-ui-canvas"; }, /without a graphics tier/u],
  ["forced wrapper", input => { input.viewerEvidence[1].forced = true; }, /without a graphics tier/u],
  ["different placed SVG", input => { input.viewerEvidence[1].routeWitness.scene.strokes[0].visible = false; },
    /invalid observed linked SVG witness/u],
  ["other route", input => { input.viewerEvidence[0].routeWitness.route.path = "/preview"; },
    /invalid observed linked SVG witness/u],
  ["different run", input => { input.viewerEvidence[1].runId = "a".repeat(32); }, /different acquisitions or held owners/u],
  ["different held owners", input => { input.viewerEvidence[1].routeWitness.scene.frames[1].held = "f.c"; },
    /different acquisitions or held owners/u],
  ["unpaired action", input => {
    input.workflows.pop();
    input.renderedRows.pop();
    input.viewerEvidence.pop();
    input.scopePolicy.decisions[0].leaves.pop();
  }, /both linked actions/u],
  ["inferred Tier C result", input => {
    const tier = { state: "available", evidence: input.workflows[1].cases[0] };
    input.workflows[1].tiers.C = tier;
    input.renderedRows[1].tiers.C = tier;
  }, /native linked SVG evidence cannot qualify tier C/u],
]) {
  test(`catalogue refuses ${title}`, () => {
    const input = linkedInventory();
    change(input);
    assert.throws(() => validateInventory(input), reason);
  });
}
