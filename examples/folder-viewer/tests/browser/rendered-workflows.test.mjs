import assert from "node:assert/strict";
import test from "node:test";
import { validateRenderedWorkflows } from "./rendered-workflows.mjs";

const leaf = (workflow, title) => ({
  workflow, label: title, moreRow: "stack", delivery: "available", deliveryLabel: "Available", images: true,
  sources: [{ mode: "local", label: "Local" }],
  tiers: ["A", "B", "C"].map(tier => ({ tier, state: "unmeasured", label: "Unmeasured", reason: "No acquired provider" })),
  reference: { method: "unverified", label: "Unverified", version: "5.8.2", claim: "Unverified", reason: "No comparable observation" },
});
const observed = () => ({ keys: ["stack"], outside: [], rows: [leaf("zoom", "Zoom"), leaf("pan", "Pan")] });

test("two distinct visible workflows can use the same More row", () => {
  assert.deepEqual(validateRenderedWorkflows(observed()).map(row => row.workflow), ["zoom", "pan"]);
});

test("an orphan, duplicate, or uncovered More row fails by identity", () => {
  assert.throws(() => validateRenderedWorkflows({ ...observed(), outside: ["zoom"] }), /outside its More row/);
  assert.throws(() => validateRenderedWorkflows({ ...observed(), keys: ["stack", "stack"] }), /must be unique/);
  assert.throws(() => validateRenderedWorkflows({ ...observed(), keys: ["stack", "volume"] }), /volume has no visible leaf/);
});

test("an available workflow requires a visible link, claim and matching delivery text", () => {
  const input = observed();
  input.rows[0].images = false;
  assert.throws(() => validateRenderedWorkflows(input), /zoom has no visible Images link/);
  input.rows[0].images = true;
  input.rows[0].reference.claim = "";
  assert.throws(() => validateRenderedWorkflows(input), /zoom is missing its visible reference/);
  input.rows[0].reference.claim = "Unverified";
  input.rows[0].deliveryLabel = "Partial";
  assert.throws(() => validateRenderedWorkflows(input), /zoom has no matching visible delivery label/);
  input.rows[0].deliveryLabel = "Available";
  assert.equal(validateRenderedWorkflows(input).length, 2);
});

test("known out-of-scope rows may have no leaf and scoped tiers must remain visible", () => {
  const input = { ...observed(), keys: ["stack", "roadmap"] };
  assert.equal(validateRenderedWorkflows(input, ["stack"]).length, 2);
  input.rows[0].tiers[0].label = "Available";
  assert.throws(() => validateRenderedWorkflows(input, ["stack"]), /zoom has no matching visible tier A/);
  input.rows[0].tiers[0].label = "Unmeasured";
  input.rows[0].tiers.pop();
  assert.throws(() => validateRenderedWorkflows(input, ["stack"]), /zoom needs three visible tier/);
});

test("unmeasured, not applicable and forced refusal have separate visible requirements", () => {
  const input = observed();
  input.rows[0].tiers[1] = { tier: "B", state: "unavailable", label: "Unavailable",
    reason: "Needs a volume provider", refusal: "volume-refused", evidenceMode: "Forced refusal" };
  input.rows[0].tiers[2] = { tier: "C", state: "not-applicable", label: "Not applicable", reason: "Only search" };
  assert.deepEqual(validateRenderedWorkflows(input)[0].tiers, {
    A: { state: "unmeasured", reason: "No acquired provider", refusal: undefined, evidenceMode: undefined },
    B: { state: "unavailable", reason: "Needs a volume provider", refusal: "volume-refused", evidenceMode: "forced-refusal" },
    C: { state: "not-applicable", reason: "Only search", refusal: undefined, evidenceMode: undefined },
  });
  input.rows[0].tiers[1].refusal = "";
  assert.throws(() => validateRenderedWorkflows(input), /no visible named tier B refusal/);
  input.rows[0].tiers[1].refusal = "volume-refused";
  input.rows[0].tiers[2].evidenceMode = "Forced refusal";
  assert.throws(() => validateRenderedWorkflows(input), /misleading tier C disposition/);
});

test("source markers and qualified reference locators need visible, correct text", () => {
  const input = observed();
  input.rows[0].sources = [{ mode: "dicomweb", label: "Local" }];
  assert.throws(() => validateRenderedWorkflows(input), /unknown visible source mode/);
  input.rows[0].sources = [{ mode: "dicomweb", label: "DICOMweb" }];
  input.rows[0].reference = { method: "source-inspected", label: "Source inspected", version: "5.8.2",
    claim: "Synthetic provider API" };
  assert.throws(() => validateRenderedWorkflows(input), /no visible reference evidence locator/);
  input.rows[0].reference.locator = "Named synthetic provider API";
  assert.equal(validateRenderedWorkflows(input)[0].reference.locator, "Named synthetic provider API");
});

test("planned entries require a visible owner and carry no premature Images action", () => {
  const input = observed();
  Object.assign(input.rows[0], {
    delivery: "planned", deliveryLabel: "Planned", reason: "Awaiting workflow", images: false, sources: [],
  });
  assert.throws(() => validateRenderedWorkflows(input), /no visible roadmap owner/);
  input.rows[0].owner = "Synthetic owner";
  assert.equal(validateRenderedWorkflows(input)[0].owner, "Synthetic owner");
  input.rows[0].images = true;
  assert.throws(() => validateRenderedWorkflows(input), /visible action or admitted source before delivery/);
});
