// F-262 scratch validator. Input records come from adapters for the staged
// inventory, rendered viewer observations and qualified reference receipts.
import { resolve } from "node:path";
import { correlationCase, mixedCase, slideCase, verifyCorrelation, verifyMixed, verifySlide } from "./whole-slide-case.mjs";
import { studySourcesCase, verifyStudySources } from "./study-sources-case.mjs";
import { fileURLToPath } from "node:url";
import { displayAnnotationCase, displayCase, displayLinkCase, displayPresenceCase, displayReportCase, displayRoomCase, verifyDisplayWitness } from "./displays.mjs";
import { isSettledPriorQuery } from "./workflow-case-receipts.mjs";
import { isChecksCase, isChecksWitness } from "./checks-case-receipts.mjs";
import { isDocumentsCase, isDocumentsWitness } from "./documents-case-receipts.mjs";
import { measurementSaveCase, verifyMeasurementSave } from "./measurement-save-case-receipts.mjs";
import { isPreferenceCase, isPreferenceWitness, preferencesControl } from "./preferences-case-receipts.mjs";
import { headerCompareProviderScope, isHeaderCompareCase, isHeaderCompareWitness } from "./header-compare-inventory.mjs";
import { remoteWorkerReleaseCase, verifyRemoteWorkerRelease } from "./remote-worker-release-case-receipts.mjs";
import { remoteWindowCase, remoteWorkerDisplayCase, remoteReturnLocalCase, verifyRemoteWindow,
  verifyRemoteWorkerDisplay, verifyRemoteReturnLocal } from "./remote-window-case-receipts.mjs";
import { ecgCase, ecgControl, isWaveformWitness } from "./waveform-case-receipts.mjs";
import { localCaliperCase, verifyLocalCaliper } from "./local-caliper-case-receipts.mjs";
import { hoverWaveformCases, verifyHover } from "./waveform-hover-receipts.mjs";
import { remoteWaveformCases, verifyRemoteWaveform } from "./remote-waveform-case-receipts.mjs";
import { verifyCorners } from "./acquisition-corners-case-receipts.mjs";
import { folderRotationCase, verifyFolderRotation } from "./folder-rotation-case-receipts.mjs";
import { verifyFolderLens } from "./folder-lens-case-receipts.mjs";
import { oneToOneCase, oneToOneControl, verifyOneToOne } from "./one-to-one-case-receipts.mjs";
import { localMaskCases } from "./mask-case-receipts.mjs";
import { remoteMaskCases } from "./remote-mask-case-receipts.mjs";
import { remoteOutlineCase, verifyRemoteOutline } from "./segmentation-case-receipts.mjs";
import { eraseCase, undoRedoCase, verifyErase, verifyUndoRedo } from "./undo-redo-case-receipts.mjs";
import { remoteSlabCase, verifyRemoteSlab } from "./remote-slab-case-receipts.mjs";
import { mprCursorCase, verifyMprCursorWitness } from "./cursor-case-receipts.mjs";
import { autoWindowCases, autoWindowControl, autoWindowInvocation, autoWindowScript,
  verifyAutoWindowWitness } from "./auto-window-case-receipts.mjs";
import { betweenLifecycleControl, verifyBetweenLifecycle } from "./between-lifecycle-case-receipts.mjs";
import { mpeg2ScrubberCases, verifyMpeg2ScrubberWitness } from "./mpeg2-scrubber-case-receipts.mjs";
import { localMprCase, presetCases, presetControl, verifyLocalMprWitness,
  verifyMprPresetWitness } from "./mpr-case-receipts.mjs";
import { colourRegionCase, verifyColourRegion } from "./colour-region-case-receipts.mjs";
import { circleRoiCase, verifyCircleRoi } from "./circle-roi-case-receipts.mjs";
import { dragProbeCase, verifyDragProbe } from "./drag-probe-case-receipts.mjs";
import { etdrsCase, verifyEtdrsWitness } from "./etdrs-case-receipts.mjs";
import { filterCases, verifyFilterFrames } from "./filter-case-receipts.mjs";
import { localWindowCase, verifyLocalWindowWitness } from "./local-window-case-receipts.mjs";
import { numericWindowLinkCase, numericWindowLinkArgs, verifyNumericWindowLink } from "./numeric-window-link-case-receipts.mjs";
import { hierarchyCase, verifyHierarchy } from "./dicomweb-hierarchy-case-receipts.mjs";
import { linkedActions, linkedInvocation, linkedProviderScope, linkedScript,
  verifyLinkedGeometry } from "./linked-geometry-case-receipts.mjs";

import { histogramCases, histogramInvocation, histogramScope, histogramScript,
  verifyHistogramPair } from "./histogram-case-receipts.mjs";

import { headersReadCases, headersReadControl, headersReadInvocation, headersReadScope, headersReadScript,
  verifyHeadersRead } from "./headers-read-case-receipts.mjs";
import { sculptCase, verifyFolderSculpt } from "./folder-sculpt-case-receipts.mjs";
import { pairedRayShadingCase, verifyPairedRayShading } from "./volume-ray-case-receipts.mjs";

import { equippedProfile, nativeVideoArgs, nativeVideoCases, nativeVideoControl, nativeVideoInvocation, nativeVideoProfile,
  nativeVideoScope, nativeVideoScript, verifyNativeVideoCase, workflowProfiles } from "./native-video-case-receipts.mjs";

const maskCases = [...localMaskCases, ...remoteMaskCases];
const [mpeg2ScrubberCase] = mpeg2ScrubberCases;
const betweenLifecycleCase = Object.freeze({
  workflow: "acquired-between-lifecycle", invocation: "mpr/default", case: "folder-between-slices-position-lifecycle",
  control: betweenLifecycleControl, script: localMprCase.script, source: "local", providerScope: "folder-mpr-lifecycle",
});
const scopedActionWorkflows = new Set([betweenLifecycleCase.workflow, dragProbeCase.workflow, undoRedoCase.workflow, eraseCase.workflow]);

const sourceModes = new Set(["local", "dicomweb", "generated"]);
const tiers = ["A", "B", "C"];
const deliveries = new Set(["available", "partial", "planned", "deferred"]);
const observedTierResults = new Map([
  ["available", "observed"], ["degraded", "observed"], ["unavailable", "refused"],
]);
const unresolvedTiers = new Set(["not-applicable", "unmeasured"]);
const providerByTier = { A: "webgpu", B: "webgl2", C: "cpu" };
const exactRemoteCpu = new Map([
  [remoteWindowCase.workflow, { definition: remoteWindowCase, label: "window policy", controlName: "scrub", verify: verifyRemoteWindow }],
  [remoteWorkerDisplayCase.workflow, { definition: remoteWorkerDisplayCase, label: "worker display", controlName: "Display",
    verify: verifyRemoteWorkerDisplay }],
  [remoteReturnLocalCase.workflow, { definition: remoteReturnLocalCase, label: "return to local", controlName: "Show local",
    verify: verifyRemoteReturnLocal }],
  [remoteWorkerReleaseCase.workflow, { definition: remoteWorkerReleaseCase, label: "worker release", controlName: "Show local",
    verify: verifyRemoteWorkerRelease }],
]);
const slabActions = [
  { ...remoteSlabCase, outcome: "observed", forced: false },
  { ...remoteSlabCase, invocation: "slab/default", args: [], case: "local-axial-four-blends",
    source: "local", outcome: "observed", forced: false },
  { ...remoteSlabCase, invocation: "slab/default", args: [], case: "local-axial-thick-slab-unavailable",
    source: "local", tier: "C", outcome: "refused", forced: true, refusal: "tier-c-unavailable" },
];
const slabAction = item => slabActions.find(action => ["invocation", "script", "case", "source", "tier"]
  .every(field => item[field] === action[field]));
const waveformActions = new Map([
  [ecgCase.workflow, { primary: ecgControl, cases: [{ ...ecgCase, case: ecgCase.name, control: ecgControl, verify: isWaveformWitness }] }],
  [remoteWaveformCases.display.workflow, { primary: remoteWaveformCases.display.control,
    cases: [{ ...remoteWaveformCases.display, verify: verifyRemoteWaveform }] }],
  [localCaliperCase.workflow, { primary: localCaliperCase.control,
    cases: [
      { ...localCaliperCase, verify: verifyLocalCaliper },
      { ...remoteWaveformCases.caliper, verify: verifyRemoteWaveform },
      ...hoverWaveformCases.map(item => ({ ...item, verify: witness => verifyHover(item.invocation, witness) })),
    ] }],
]);
const waveformCase = (allowed, item) => allowed?.cases.find(expected =>
  item.invocation === expected.invocation && item.script === expected.script &&
  item.case === expected.case && item.source === expected.source);
const stackCanvasActions = new Map([
  [folderRotationCase.workflow, { ...folderRotationCase, args: [], verify: verifyFolderRotation }],
  [oneToOneCase.workflow, { ...oneToOneCase, control: oneToOneControl, args: [], verify: verifyOneToOne }],
  ["stack-acquisition-corners", {
    control: "#toggle-corners", invocation: "corners/default", case: "acquired-corner-keeps-painted-frame-facts",
    script: "examples/folder-viewer/tests/browser/corners.mjs", args: [], verify: verifyCorners,
  }],
  ["stack-magnify-lens", {
    control: "#toggle-lens", invocation: "view-tools/folder-lens", case: "folder-acquired-lens-place-invert-remove",
    script: "examples/folder-viewer/tests/browser/view-tools.mjs", args: ["--folder-lens"], verify: verifyFolderLens,
  }],
]);
const linkedGeometryActions = new Map(Object.entries(linkedActions)
  .map(([purpose, action]) => [action.workflow, { ...action, purpose }]));
const scopedSprints = new Set(["S47", "S48", "S49", "S50", "S57", "S58", "S60", "S62", "S64", "S66", "S67", "S68", "S72", "S73", "S74", "S75", "S77", "S78", "S79", "S80", "S81", "S82"]);
const statuses = new Set(["pending", "in-progress", "done"]);
const featureId = /^F-\d+$/;
const methods = new Set(["measured", "source-inspected", "beyond-reference", "unverified"]);
const versions = new Set(["5.8.2", "5.28.0"]);
const sha256 = /^[0-9a-f]{64}$/;
const gitTree = /^[0-9a-f]{40}$/;
const text = (value) => typeof value === "string" && value.trim() !== "";
const tuple = (...values) => JSON.stringify(values);

function requireFact(condition, key, reason) {
  if (!condition) throw new Error(`${key}: ${reason}`);
}

function indexBy(records, keyOf, label) {
  requireFact(Array.isArray(records), label, "expected an array");
  const index = new Map();
  for (const record of records) {
    const key = keyOf(record);
    requireFact(text(key) && !index.has(key), label, `invalid or duplicate identity ${key}`);
    index.set(key, record);
  }
  return index;
}

function backlogRows(backlog, eligible) {
  requireFact(text(backlog), "scope", "BACKLOG authority is missing");
  const rows = [];
  for (const line of backlog.split(/\r?\n/)) {
    if (!line.startsWith("|")) continue;
    const cells = line.trim().slice(1, -1).split("|").map((cell) => cell.trim());
    // The recorded-defects table has no status or sprint columns.
    if (cells.length === 3 || !eligible.has(cells[0])) continue;
    rows.push({ fid: cells[0], eid: cells[1], sprint: cells[2], status: cells.at(-1) });
  }
  return indexBy(rows, (row) => row.fid, "scoped BACKLOG row");
}

export function resolveAllocationScope({ allocation, backlog, currentSprint, scopePolicy }) {
  requireFact(Array.isArray(allocation?.stories), "scope", "allocation stories authority is missing");
  const allocated = indexBy(allocation.stories.filter((row) => scopedSprints.has(row.sprint)),
    (row) => row.fid, "scoped allocation row");
  requireFact(allocated.size > 0, "scope", "empty scoped allocation");
  const decisions = indexBy(scopePolicy?.decisions, (entry) => entry.fid, "scope decision");
  const backlogById = backlogRows(backlog, allocated);
  const result = new Map();
  for (const [fid, story] of allocated) {
    requireFact(featureId.test(fid), fid, "invalid allocated F-ID");
    const backlogRow = backlogById.get(fid);
    requireFact(backlogRow?.eid === story.eid && backlogRow?.sprint === story.sprint && statuses.has(backlogRow?.status),
      fid, "missing or inconsistent scoped BACKLOG row");
    const decision = decisions.get(fid);
    requireFact(decision?.sprint === story.sprint, fid, "missing scope decision or allocation sprint mismatch");
    if (decision.kind === "workflow") {
      requireFact(Array.isArray(decision.leaves) && decision.leaves.length > 0 && decision.leaves.every(text) &&
        new Set(decision.leaves).size === decision.leaves.length, fid, "workflow decision needs unique exact leaves");
    } else {
      requireFact((decision.kind === "foundation" || decision.kind === "hold") && !Object.hasOwn(decision, "leaves") &&
        text(decision.reason) && text(decision.authority), fid, "invalid or unexplained exclusion");
      if (decision.kind === "foundation") {
        requireFact(decision.locator === "docs/sprints/BACKLOG.md", fid, "foundation needs its tracked BACKLOG locator");
      } else {
        const carrySections = String(currentSprint ?? "").split(/^## Carried forward from S\d+\s*$/mu);
        const currentCarry = carrySections.length > 1 ? carrySections.at(-1).split(/^## /mu)[0] : "";
        const hold = currentCarry.split(/\r?\n/).some((line) =>
          line.startsWith(`- **${fid}** `) && /\b(?:hold|held)\b/iu.test(line));
        requireFact(decision.locator === "docs/sprints/CURRENT_SPRINT.md" && hold && backlogRow.status !== "done",
          fid, "hold exclusion is stale or its tracked authority is missing");
      }
    }
    result.set(fid, { ...decision, status: backlogRow.status });
  }
  for (const fid of decisions.keys()) requireFact(allocated.has(fid), fid, "scope decision outside authoritative allocation");
  return result;
}

function checkInverseScope(scope, byWorkflow) {
  for (const [fid, decision] of scope) {
    if (decision.kind !== "workflow") continue;
    for (const leaf of decision.leaves) {
      requireFact(byWorkflow.get(leaf)?.features?.includes(fid), fid, `allocated workflow leaf ${leaf} is missing`);
    }
  }
}

function checkTierDisclosure(key, tier, expected, rendered) {
  requireFact(rendered?.state === expected.state && rendered.reason === expected.reason &&
    rendered.refusal === expected.refusal && rendered.evidenceMode === expected.evidenceMode,
  key, `rendered tier ${tier} disposition drift`);
}

function checkReference(key, expected, rendered, evidence, profiles, expectedTree, artifactDigest) {
  requireFact(methods.has(expected?.method) && versions.has(expected.version) && text(expected.claim),
    key, "invalid reference declaration");
  requireFact(rendered?.method === expected.method && rendered.version === expected.version &&
    rendered.claim === expected.claim && rendered.locator === expected.locator,
    key, "rendered reference method, version, claim or locator mismatch");
  if (expected.method === "unverified") {
    requireFact(text(expected.reason) && expected.reason === rendered.reason && !expected.evidence,
      key, "unverified reference needs visible reason and no qualifying receipt");
    return;
  }
  if (!evidence) {
    const profile = profiles.get(expected.version);
    requireFact(profile && sha256.test(profile.digest), key, "reference declaration needs a pinned profile");
    requireFact(typeof expected.evidence === "string" && /^[a-z0-9][a-z0-9._-]*$/iu.test(expected.evidence) &&
      typeof expected.locator === "string" && /^[a-z0-9][a-z0-9._/@#:+-]*$/iu.test(expected.locator) &&
      !expected.locator.includes("://") && !expected.locator.includes(".."),
    key, "unsafe or missing reference evidence identifier or locator");
    return;
  }
  const receipt = evidence.get(expected.evidence);
  requireFact(receipt, key, "missing qualifying reference evidence");
  requireFact(receipt.version === expected.version && receipt.method === expected.method &&
    receipt.claim === expected.claim, key, "qualifying reference method, version or claim mismatch");
  const profile = profiles.get(expected.version);
  requireFact(profile && sha256.test(profile.digest) && receipt.profileDigest === profile.digest,
    key, "reference profile identity mismatch");
  requireFact(text(expected.locator) && receipt.locator === expected.locator,
    key, "reference evidence locator mismatch");
  requireFact(expected.method !== "source-inspected" || receipt.observation === "source",
    key, "source inspection requires a pinned source observation");
  if (expected.method === "measured" || receipt.observation === "controlled") {
    requireFact(receipt.observation === "controlled" && receipt.tree === expectedTree &&
      receipt.artifactDigest === artifactDigest && receipt.exit === 0 &&
      sha256.test(receipt.workloadDigest) && text(receipt.host) && text(receipt.observationId),
      key, "comparison observation is incomplete or belongs to another tree");
  } else {
    requireFact(receipt.observation === "source", key, "missing pinned source observation");
  }
  if (expected.method === "measured") {
    const pair = receipt.pair;
    const identities = pair && [pair.referenceSha256, pair.candidateSha256, pair.reportSha256];
    requireFact(identities?.every(identity => sha256.test(identity)) && new Set(identities).size === 3,
      key, "measured reference needs separate paired reports");
  }
}

export function validateCatalogueDeclarations(input, checkCase) {
  requireFact(typeof checkCase === "function", "catalogue", "missing staged case authority");
  validate(input, checkCase);
}

export function validateInventory(input) {
  return validate(input);
}

function validate({
  expectedTree, tree, artifactDigest, allocation, backlog, currentSprint, scopePolicy, invocations, workflows, renderedRows,
  viewerEvidence = [], scopedObservations = [], referenceProfiles, referenceEvidence, profile = "portable", nativeDeclaration, mpeg2Authority,
  hostedDeviceCases,
}, checkCase) {
  requireFact(gitTree.test(expectedTree) && tree === expectedTree, "inventory", "exact staged tree mismatch");
  requireFact(checkCase || sha256.test(artifactDigest), "inventory", "missing expected candidate artifact identity");
  requireFact(workflowProfiles.includes(profile), "inventory", "unknown browser profile");
  // Native rows are declared but not run under `portable` and `equipped`.
  const nativePending = profile !== nativeVideoProfile;
  if (nativePending) {
    requireFact(!invocations.some(row => row.invocation === nativeVideoInvocation) &&
      !viewerEvidence.some(row => row.invocation === nativeVideoInvocation || row.profile === nativeVideoProfile ||
        row.providerScope === nativeVideoScope), "inventory", "native Scrubber requires the equipped profile");
  }
  requireFact(nativePending || nativeDeclaration === undefined,
    "inventory", "equipped registration must own its native declaration");
  const pendingNativeWorkflows = [];
  const pendingDeviceWorkflows = [];
  const hosted = hostedDeviceCases !== undefined;
  requireFact(!hosted || (!checkCase && profile === "portable" && Array.isArray(hostedDeviceCases) &&
    hostedDeviceCases.length > 0 && new Set(hostedDeviceCases).size === hostedDeviceCases.length),
  "inventory", "invalid hosted CPU device scope");
  const byWorkflow = indexBy(workflows, (row) => row.workflow, "workflow");
  const byRendered = indexBy(renderedRows, (row) => row.workflow, "rendered workflow");
  const byInvocation = indexBy(invocations, (row) => row.invocation, "standing invocation");
  if (hosted) {
    requireFact(hostedDeviceCases.every(invocation => byInvocation.has(invocation)),
      "inventory", "hosted CPU scope contains an unregistered device case");
    for (const item of [...viewerEvidence, ...scopedObservations]) {
      requireFact(!hostedDeviceCases.includes(item.invocation) && byInvocation.has(item.invocation),
        item.workflow, "hosted CPU evidence cannot come from a device-only or unregistered invocation");
      requireFact(!["A", "B"].includes(item.tier) && !["webgpu", "webgl2"].includes(item.provider),
        item.workflow, "hosted CPU evidence cannot qualify a GPU renderer");
    }
  }
  const byViewer = indexBy(viewerEvidence,
    (row) => tuple(row.workflow, row.invocation, row.case, row.source, row.tier), "viewer evidence");
  for (const item of viewerEvidence) {
    requireFact(!scopedActionWorkflows.has(item.workflow), item.workflow, "this action must retain its scoped provenance");
  }
  const byScopedAction = indexBy(scopedObservations.filter(item => scopedActionWorkflows.has(item.workflow)),
    item => tuple(item.workflow, item.invocation, item.case, item.source, item.tier), "scoped viewer action evidence");
  const profiles = indexBy(referenceProfiles, (row) => row.version, "reference profile");
  const references = checkCase ? null : indexBy(referenceEvidence, (row) => row.id, "reference evidence");
  const allocated = resolveAllocationScope({ allocation, backlog, currentSprint, scopePolicy });
  checkInverseScope(allocated, byWorkflow);
  requireFact(byWorkflow.size > 0, "inventory", "empty catalogue");

  const histogramEvidence = new Map();
  const headersRuns = new Set();
  const nativeVideoRuns = new Set();
  let nativeVideoCount = 0;
  const mpeg2Runs = new Set();
  let headersCount = 0;
  let linkedRun;
  let linkedCount = 0;
  let folderRotationRun;
  for (const [key, row] of byWorkflow) {
    const rendered = byRendered.get(key);
    requireFact(text(row.moreRow) && rendered?.moreRow === row.moreRow, key, "missing or changed More row");
    requireFact(Array.isArray(row.features) && row.features.length > 0 &&
      new Set(row.features).size === row.features.length && row.features.every((id) => allocated.has(id)),
      key, "missing, duplicate or unallocated feature identity");
    for (const fid of row.features) {
      const decision = allocated.get(fid);
      requireFact(decision.kind === "workflow", key, `excluded feature ${fid} cannot deliver a workflow leaf`);
      requireFact(decision.leaves.includes(key), key, `workflow leaf is outside ${fid}'s exact scope decision`);
    }
    requireFact(deliveries.has(row.delivery) && rendered.delivery === row.delivery, key, "delivery status drift");
    checkReference(key, row.reference, rendered.reference, references, profiles, expectedTree, artifactDigest);
    requireFact(row.tiers && Object.keys(row.tiers).length === tiers.length && tiers.every((tier) => row.tiers[tier]),
      key, "missing or extra tier disposition");
    requireFact(rendered.tiers && Object.keys(rendered.tiers).length === tiers.length,
      key, "missing or extra rendered tier disposition");
    for (const tier of tiers) checkTierDisclosure(key, tier, row.tiers[tier], rendered.tiers[tier]);

    if (row.delivery === "planned" || row.delivery === "deferred") {
      requireFact(text(row.owner) && text(row.reason) && rendered.reason === row.reason && rendered.owner === row.owner, key, "missing visible roadmap reason or owner");
      requireFact(!Object.hasOwn(row, "control") && !row.sources?.length && !rendered.sources?.length,
        key, "undelivered workflow has an active control or source");
      requireFact(tiers.every((tier) => unresolvedTiers.has(row.tiers[tier].state) && text(row.tiers[tier].reason) &&
        !row.tiers[tier].evidence && !row.tiers[tier].refusal && !row.tiers[tier].evidenceMode) &&
        !(row.cases?.length) && !viewerEvidence.some((receipt) => receipt.workflow === key),
        key, "undelivered workflow has an active tier or case");
      continue;
    }

    requireFact(text(row.control), key, "missing Images control selector");
    requireFact(Array.isArray(row.sources) && row.sources.length > 0 &&
      new Set(row.sources).size === row.sources.length && row.sources.every((source) => sourceModes.has(source)),
      key, "invalid declared source modes");
    requireFact(Array.isArray(rendered.sources) && rendered.sources.length === row.sources.length &&
      new Set(rendered.sources).size === rendered.sources.length &&
      rendered.sources.every((source) => row.sources.includes(source)), key, "visible source modes drift");
    requireFact(Array.isArray(row.cases) && row.cases.length > 0, key, "missing permanent named case");
    if (checkCase) {
      requireFact(row.sources.every(source => row.cases.some(item => item.source === source &&
        row.tiers[item.tier]?.state !== "unavailable")), key, "declared source lacks a positive permanent named case");
      for (const [tier, disposition] of Object.entries(row.tiers)) {
        const target = disposition.evidence;
        if (unresolvedTiers.has(disposition.state)) {
          requireFact(text(disposition.reason) && !target && !disposition.refusal && !disposition.evidenceMode &&
            !row.cases.some(item => item.tier === tier), key, `tier ${tier} unresolved disposition conflicts with cases`);
        } else {
          requireFact(observedTierResults.has(disposition.state) &&
            row.cases.some(item => item.tier === tier && ["invocation", "case", "source"]
              .every(field => item[field] === target?.[field])),
          key, `tier ${tier} lacks its declared permanent case`);
        }
      }
    }
    const slideRoute = [slideCase, mixedCase, correlationCase, studySourcesCase].find(expected =>
      key === expected.workflow || row.cases.some(item => item.providerScope === expected.providerScope));
    if (slideRoute) {
      const [item] = row.cases;
      requireFact(key === slideRoute.workflow && row.control === slideRoute.control && row.cases.length === 1 &&
        row.sources.length === 1 && row.sources[0] === slideRoute.source &&
        ["invocation", "script", "case", "source", "providerScope"].every(field => item[field] === slideRoute[field]) &&
        !Object.hasOwn(item, "provider"), key, "expected the named whole-slide lifecycle case");
    }
    const hierarchyOnly = key === hierarchyCase.workflow || row.cases.some(item => item.providerScope === hierarchyCase.providerScope);
    if (hierarchyOnly) {
      const [item] = row.cases;
      requireFact(key === hierarchyCase.workflow && row.control === hierarchyCase.control && row.cases.length === 1 &&
        row.sources.length === 1 && row.sources[0] === hierarchyCase.source &&
        ["invocation", "script", "case", "source", "providerScope"].every(field => item[field] === hierarchyCase[field]) &&
        !Object.hasOwn(item, "provider"), key, "expected exact named DICOMweb hierarchy actions");
    }
    const queryOnly = row.cases.some(item => item.providerScope === "query-ui");
    if (queryOnly) {
      requireFact(key === "prior-search" && row.control === "#prior-search" &&
        row.cases.every(item => item.providerScope === "query-ui" && item.invocation === "priors/default" &&
          item.case === "prior-filter-pages" && item.source === "dicomweb"), key,
        "query evidence belongs to its named Priors action");
    }
    const checksOnly = row.cases.some(item => item.providerScope === "checks-ui");
    if (checksOnly) {
      requireFact(row.control === "#headers" && row.cases.every(item => item.providerScope === "checks-ui" &&
        isChecksCase(key, item.invocation, item.case, item.source)), key,
        "Checks evidence belongs to its named Headers source");
    }
    const measurementSave = key === measurementSaveCase.workflow;
    const documentsOnly = measurementSave || row.cases.some(item => item.providerScope === "documents-ui");
    if (measurementSave) {
      requireFact(row.control === measurementSaveCase.control && row.sources.length === 1 &&
        row.sources[0] === measurementSaveCase.source && row.cases.length === 1 &&
        ["invocation", "script", "case", "source", "providerScope"].every(field => row.cases[0][field] === measurementSaveCase[field]),
      key, "measurement save needs the exact tierless Save marks and reopen case");
    } else if (documentsOnly) {
      requireFact(row.control === "#load-marks" && row.cases.every(item => item.providerScope === "documents-ui" &&
        isDocumentsCase(key, item.invocation, item.case, item.source)), key,
        "document evidence belongs to its named local SR/KOS action");
    }
    const displayDefinition = [displayCase, displayLinkCase, displayReportCase, displayAnnotationCase, displayPresenceCase, displayRoomCase].find((entry) => entry.workflow === key);
    const displayPlacement = Boolean(displayDefinition);
    if (displayDefinition) {
      requireFact(row.control === displayDefinition.control && row.cases.length === 1 &&
        Object.entries(displayDefinition).every(([field, value]) =>
          ["workflow", "control"].includes(field) || row.cases[0][field] === value),
      key, "linked viewer features need their named local browser case");
    }
    const preferencesOnly = row.cases.some(item => item.providerScope === "preferences-ui");
    if (preferencesOnly) {
      requireFact(row.control === preferencesControl && row.cases.every(item => item.providerScope === "preferences-ui" &&
        isPreferenceCase(key, item.invocation, item.case, item.source)), key,
        "Preferences evidence belongs to the named local Mouse profile action");
    }
    const waveform = waveformActions.get(key);
    const waveformOnly = Boolean(waveform) || row.cases.some(item => item.providerScope === "waveform-ui");
    if (waveformOnly) {
      requireFact(waveform && row.control === waveform.primary && row.cases.length === waveform.cases.length &&
        waveform.cases.every(expected => row.sources.includes(expected.source) &&
          row.cases.some(item => waveformCase(waveform, item) === expected)) &&
        row.cases.every(item => item.providerScope === "waveform-ui" && waveformCase(waveform, item) &&
          !Object.hasOwn(item, "provider")), key, "waveform evidence needs its exact named action and source cases");

    }
    const remoteCpu = exactRemoteCpu.get(key);
    if (remoteCpu) {
      const { definition, label, controlName } = remoteCpu;
      requireFact(row.control === definition.control && row.cases.length === 1 &&
        Object.entries(definition).every(([property, value]) =>
          property === "workflow" || property === "control" || row.cases[0]?.[property] === value),
      key, `remote ${label} needs the exact named DICOMweb CPU ${controlName} case`);
    }
    const headerCompareOnly = row.cases.some(item => item.providerScope === headerCompareProviderScope);
    if (headerCompareOnly) {
      requireFact(row.cases.every(item => item.providerScope === headerCompareProviderScope &&
        isHeaderCompareCase(key, item, row.control)), key, "comparison evidence belongs to its named local held-pair action");
    }
    const folderRotation = key === folderRotationCase.workflow;
    const stackCanvas = folderRotation || key === oneToOneCase.workflow ||
      row.cases.some(item => item.providerScope === "stack-ui-canvas");
    const stackAction = stackCanvasActions.get(key);
    if (stackCanvas) {
      requireFact(stackAction && row.control === stackAction.control &&
        row.cases.every(item => item.providerScope === "stack-ui-canvas" && item.invocation === stackAction.invocation &&
          item.case === stackAction.case && item.script === stackAction.script && item.source === "local" &&
          !Object.hasOwn(item, "provider")), key, "stack canvas evidence belongs to an exact local Corners, Folder Lens or 1:1 action");
    }
    if (folderRotation) {
      requireFact(row.cases.length === 1 && row.sources.length === 1 && row.sources[0] === "local",
        key, "Folder rotation requires exactly its held local action");
    }
    const linkedAction = linkedGeometryActions.get(key);
    const linkedGeometry = linkedAction || row.cases.some(item => item.providerScope === linkedProviderScope);
    if (linkedGeometry) {
      const [item] = row.cases;
      requireFact(linkedAction && row.sources.length === 1 && row.sources[0] === "local" &&
        row.control === linkedAction.control && row.cases.length === 1 && item.providerScope === linkedProviderScope &&
        item.invocation === linkedInvocation && item.script === linkedScript && item.case === linkedAction.name &&
        item.source === "local" && !Object.hasOwn(item, "provider"),
      key, "linked SVG evidence belongs to its exact local native geometry action");
    }
    const histogramCase = histogramCases.get(key);
    const histogramOnly = histogramCase || row.cases.some(item => item.providerScope === histogramScope);
    if (histogramOnly) {
      const [item] = row.cases;
      requireFact(histogramCase && row.control === histogramCase.control && row.sources.length === 1 &&
        row.sources[0] === "local" && row.cases.length === 1 && item.providerScope === histogramScope &&
        item.source === "local" && item.invocation === histogramInvocation && item.script === histogramScript &&
        item.case === histogramCase.case && !Object.hasOwn(item, "provider"),
      key, "histogram evidence belongs only to its distinct local native panel action");
    }
    const localMpr = key === localMprCase.workflow;
    if (localMpr) {
      const [item] = row.cases;
      requireFact(row.cases.length === 1 && row.sources.length === 1 && row.sources[0] === localMprCase.source &&
        row.control === localMprCase.control && item.tier === "A" &&
        ["invocation", "script", "case", "source"].every(field => item[field] === localMprCase[field]),
      key, "expected exact named Folder Coronal Plane evidence");
    }
    const filter = filterCases.find(item => item.workflow === key);
    if (filter) {
      requireFact(row.control === filter.control && row.sources.length === 1 &&
        row.sources[0] === filter.source && row.cases.length === 1 && row.cases[0].tier === "C" &&
        ["invocation", "script", "case", "source"].every(field => row.cases[0][field] === filter[field]),
      key, "expected the named filter action");
    }
    const localWindow = key === localWindowCase.workflow;
    if (localWindow) {
      const [item] = row.cases;
      requireFact(row.control === localWindowCase.control && row.sources.length === 1 &&
        row.sources[0] === localWindowCase.source && row.cases.length === 1 && item.tier === "C" &&
        ["invocation", "script", "case", "source"].every(field => item[field] === localWindowCase[field]),
      key, "expected the exact local Window level ownership case");
    }
    const pairedShading = key === pairedRayShadingCase.workflow;
    if (pairedShading) {
      requireFact(row.control === pairedRayShadingCase.control && row.sources.length === 1 &&
        row.sources[0] === pairedRayShadingCase.source && row.cases.length === 1 && row.cases[0].tier === "A" &&
        ["invocation", "script", "case", "source"].every(field => row.cases[0][field] === pairedRayShadingCase[field]),
      key, "expected both independently observed local WebGPU shading actions");
    }
    const numericWindow = key === numericWindowLinkCase.workflow;
    if (numericWindow) {
      requireFact(row.control === numericWindowLinkCase.control && row.sources.length === 1 &&
        row.sources[0] === numericWindowLinkCase.source && row.cases.length === 1 &&
        ["invocation", "script", "case", "source", "tier"].every(field => row.cases[0][field] === numericWindowLinkCase[field]),
      key, "expected the exact local physical numeric Window link case");
    }
    const betweenLifecycle = key === betweenLifecycleCase.workflow ||
      row.cases.some(item => item.providerScope === betweenLifecycleCase.providerScope);
    if (betweenLifecycle) {
      const [item] = row.cases;
      requireFact(key === betweenLifecycleCase.workflow && row.control === betweenLifecycleCase.control &&
        row.sources.length === 1 && row.sources[0] === betweenLifecycleCase.source && row.cases.length === 1 &&
        ["invocation", "script", "case", "source", "providerScope"].every(field => item[field] === betweenLifecycleCase[field]) &&
        !Object.hasOwn(item, "provider"), key, "expected the exact managed Folder fractional lifecycle case");
    }
    const mprPreset = key === "mpr-preset";
    if (mprPreset) {
      requireFact(row.control === presetControl && row.sources.length === 2 && row.cases.length === 2 &&
        Object.entries(presetCases).every(([source, caseName]) =>
          row.sources.includes(source) && row.cases.some(item => item.source === source && item.case === caseName &&
            item.invocation === localMprCase.invocation && item.script === localMprCase.script)),
      key, "expected distinct Folder and DICOMweb preset cases");
    }
    const colourRegion = key === colourRegionCase.workflow;
    if (colourRegion) {
      requireFact(row.control === colourRegionCase.control && row.sources.length === 1 &&
        row.sources[0] === colourRegionCase.source && row.cases.length === 1 &&
        ["invocation", "script", "case", "source", "tier"].every(field => row.cases[0][field] === colourRegionCase[field]),
      key, "expected the exact Folder RGB region-window case");
    }
    const autoWindowKind = Object.keys(autoWindowCases).find(kind => autoWindowCases[kind].workflow === key);
    if (autoWindowKind) {
      const [item] = row.cases;
      requireFact(row.sources.length === 1 && row.sources[0] === "local" && row.cases.length === 1 &&
        row.control === autoWindowControl && item.source === "local" && item.tier === "C" &&
        item.invocation === autoWindowInvocation && item.script === autoWindowScript &&
        item.case === autoWindowCases[autoWindowKind].case, key, "expected exact named local automatic-window action");
    }
    const mprCursor = key === mprCursorCase.workflow;
    if (mprCursor) {
      const [item] = row.cases;
      requireFact(row.sources.length === 1 && row.sources[0] === "local" && row.cases.length === 1 &&
        row.control === mprCursorCase.control && item.source === "local" && item.tier === "C" &&
        ["invocation", "script", "case"].every(field => item[field] === mprCursorCase[field]),
      key, "expected exact named local MPR cursor action");
    }
    const thickSlab = key === "mpr-thick-slab";
    if (thickSlab) {
      requireFact(row.control === remoteSlabCase.control && row.cases.length === slabActions.length &&
        slabActions.every(expected => row.cases.some(item => slabAction(item) === expected)),
      key, "expected exact local WebGPU, local forced CPU refusal and DICOMweb axial WebGPU actions");
    }
    const headersReadCase = headersReadCases.get(key);
    const headersReadOnly = headersReadCase || row.cases.some(item => item.providerScope === headersReadScope);
    if (headersReadOnly) {
      const [item] = row.cases;
      requireFact(headersReadCase && row.control === headersReadControl && row.sources.length === 1 &&
        row.sources[0] === headersReadCase.source && row.cases.length === 1 && item.providerScope === headersReadScope &&
        item.source === headersReadCase.source && item.invocation === headersReadInvocation &&
        item.script === headersReadScript && item.case === headersReadCase.case && !Object.hasOwn(item, "provider"),
      key, "Headers evidence belongs only to the exact local or DICOMweb read and search action");
    }
    const etdrs = key === etdrsCase.workflow || row.cases.some(item => item.providerScope === etdrsCase.providerScope);
    if (etdrs) {
      requireFact(key === etdrsCase.workflow && row.control === etdrsCase.control && row.sources.length === 1 &&
        row.sources[0] === etdrsCase.source && row.cases.length === 1 &&
        ["source", "providerScope", "invocation", "script", "case"].every(field => row.cases[0][field] === etdrsCase[field]) &&
        !Object.hasOwn(row.cases[0], "provider"), key, "expected the exact Folder ETDRS grid and readout action");
    }
    const circleRoi = key === circleRoiCase.workflow;
    if (circleRoi) {
      requireFact(row.control === circleRoiCase.control && row.sources.length === 1 &&
        row.sources[0] === circleRoiCase.source && row.cases.length === 1 &&
        ["source", "invocation", "script", "case", "tier"].every(field => row.cases[0][field] === circleRoiCase[field]),
      key, "expected the exact native Folder Circle ROI action");
    }
    const dragProbe = key === dragProbeCase.workflow || row.cases.some(item => item.providerScope === dragProbeCase.providerScope);
    if (dragProbe) {
      requireFact(key === dragProbeCase.workflow && row.control === dragProbeCase.control && row.sources.length === 1 &&
        row.sources[0] === dragProbeCase.source && row.cases.length === 1 &&
        ["source", "providerScope", "invocation", "script", "case"].every(field => row.cases[0][field] === dragProbeCase[field]) &&
        !Object.hasOwn(row.cases[0], "provider"), key, "expected the exact native Folder drag probe action");
    }
    const annotationCase = [undoRedoCase, eraseCase, sculptCase].find(definition => definition.workflow === key);
    const annotationHistory = annotationCase ||
      row.cases.some(item => item.providerScope === undoRedoCase.providerScope);
    if (annotationHistory) {
      requireFact(annotationCase && row.control === annotationCase.control &&
        row.sources.length === 1 && row.sources[0] === annotationCase.source && row.cases.length === 1 &&
        ["source", "providerScope", "invocation", "script", "case"].every(field => row.cases[0][field] === annotationCase[field]) &&
        !Object.hasOwn(row.cases[0], "provider"), key, "expected the exact Folder history action");
    }
    const masks = maskCases.filter(definition => definition.workflow === key);
    const maskCase = item => masks.find(definition =>
      ["source", "invocation", "script", "case", "tier"].every(field => item[field] === definition[field]));
    if (masks.length) {
      requireFact(masks.length === 2 && row.control === masks[0].control && row.sources.length === 2 &&
        masks.every(definition => row.sources.includes(definition.source)) && row.cases.length === 2 &&
        masks.every(definition => row.cases.some(item => maskCase(item) === definition)),
      key, "mask actions need both exact local and DICOMweb CPU cases");
    }
    const remoteOutline = key === remoteOutlineCase.workflow;
    if (remoteOutline) {
      requireFact(row.control === remoteOutlineCase.control && row.sources.length === 1 &&
        row.sources[0] === remoteOutlineCase.source && row.cases.length === 1 && row.cases[0].tier === "A" &&
        ["source", "invocation", "script", "case"].every(field => row.cases[0][field] === remoteOutlineCase[field]),
      key, "expected the exact DICOMweb outline on local WebGPU MPR");
    }
    const mpeg2Scrubber = key === mpeg2ScrubberCase.workflow ||
      row.cases.some(item => item.providerScope === mpeg2ScrubberCase.providerScope);
    if (mpeg2Scrubber) {
      requireFact(key === mpeg2ScrubberCase.workflow && row.control === mpeg2ScrubberCase.control &&
        row.sources.length === 1 && row.sources[0] === mpeg2ScrubberCase.source &&
        row.cases.length === mpeg2ScrubberCases.length &&
        mpeg2ScrubberCases.every(expected => row.cases.some(item =>
          ["invocation", "script", "case", "source", "providerScope"].every(field => item[field] === expected[field]) &&
          !Object.hasOwn(item, "provider"))), key, "expected both native Folder MPEG-2 Scrubber containers");
    }
    const videoCases = nativeVideoCases(key);
    const nativeVideo = videoCases.length > 0 || row.cases.some(item => item.providerScope === nativeVideoScope);
    if (nativeVideo) {
      const registered = nativePending ? nativeDeclaration : byInvocation.get(nativeVideoInvocation);
      requireFact(registered?.invocation === nativeVideoInvocation && registered.script === nativeVideoScript &&
        registered.kind === "browser-candidate" && Array.isArray(registered.args) &&
        tuple(...registered.args) === tuple(...nativeVideoArgs), key, "missing staged equipped native Scrubber declaration");
      if (nativePending && !checkCase) pendingNativeWorkflows.push(key);
      requireFact(videoCases.length === 2 && row.control === nativeVideoControl &&
        row.sources.length === 1 && row.sources[0] === "local" && row.cases.length === 2 &&
        videoCases.every(name => row.cases.some(item => item.case === name)) &&
        row.cases.every(item => item.source === "local" && item.invocation === nativeVideoInvocation &&
          item.script === nativeVideoScript && item.providerScope === nativeVideoScope && !Object.hasOwn(item, "provider")),
      key, "expected both approved equipped native Folder Scrubber cases");
    }
    const scopedCase = displayPlacement || nativeVideo || mpeg2Scrubber || betweenLifecycle || hierarchyOnly || slideRoute || queryOnly || checksOnly || documentsOnly || preferencesOnly ||
      waveformOnly || headerCompareOnly || stackCanvas || linkedGeometry || histogramOnly || headersReadOnly || annotationHistory || etdrs || dragProbe;
    const selected = new Map();
    const pending = new Set();
    for (const item of row.cases) {
      const identity = tuple(key, item.invocation, item.case, item.source, item.tier);
      const invocation = nativeVideo && nativePending ? nativeDeclaration : byInvocation.get(item.invocation);
      const caseScope = scopedCase ? !Object.hasOwn(item, "tier") : tiers.includes(item.tier);
      requireFact(invocation?.script === item.script && invocation.kind === "browser-candidate" &&
        text(item.case) && row.sources.includes(item.source) && caseScope && !selected.has(identity),
        key, "missing or mismatched permanent named case");
      if (checkCase) {
        checkCase(row, item, invocation, waveformOnly ? waveformCase(waveform, item).control : row.control);
        selected.set(identity, item);
        continue;
      }
      if (nativeVideo && nativePending) continue;
      if (hosted && (["A", "B"].includes(item.tier) || hostedDeviceCases.includes(item.invocation))) {
        const { invocation, case: name, source, tier } = item;
        requireFact(["A", "B"].includes(tier), key,
          "a hosted device-only invocation contains a CPU or tierless case");
        pending.add(item);
        pendingDeviceWorkflows.push({ workflow: key, invocation, case: name, source, tier,
          outcome: "unmeasured", reason: "requires an observed GPU renderer on the equipped host" });
        continue;
      }
      const receipt = (scopedActionWorkflows.has(key) ? byScopedAction : byViewer).get(identity);
      requireFact(receipt?.tree === expectedTree && receipt.exit === 0 && receipt.artifactDigest === artifactDigest,
        key, "missing successful named case on the exact candidate");
      const hostedSlab = hosted && item.invocation === "slab/default" &&
        item.case === "local-axial-thick-slab-unavailable";
      requireFact(hostedSlab ? receipt.executionScope === "hosted-cpu" : !Object.hasOwn(receipt, "executionScope"),
        key, "named case comes from another viewer execution scope");
      const route = receipt.control === row.control && receipt.settled === true;
      const action = receipt.outcome === "observed" && receipt.enabled === true && receipt.visible === true;
      if (localMpr) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && action &&
          receipt.forced === false && receipt.provider === "webgpu", key, "expected ordinary local Coronal renderer evidence");
        try {
          requireFact(verifyLocalMprWitness(receipt.routeWitness).tier === item.tier,
            key, "addressed local Coronal renderer was unresolved");
        } catch (error) {
          throw new Error(`${key}: invalid settled local Coronal witness`, { cause: error });
        }
      }
      if (mprPreset) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && route && action &&
          receipt.forced === false, key, "missing ordinary MPR preset observation");
        try {
          const measured = verifyMprPresetWitness(receipt.routeWitness, item.source);
          requireFact(measured.tier === item.tier && measured.provider === receipt.provider,
            key, "MPR preset renderer or source did not match");
        } catch (error) {
          throw new Error(`${key}: invalid visible three-plane MPR preset witness`, { cause: error });
        }
      }
      if (colourRegion) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && route && action &&
          receipt.forced === false && receipt.provider === "cpu" && receipt.acquisitionScope === "full-standing" &&
          sha256.test(receipt.fullSummarySha256), key, "missing the complete standing native RGB region result");
        try { verifyColourRegion(receipt.routeWitness); }
        catch (error) { throw new Error(`${key}: invalid observed RGB region witness`, { cause: error }); }
      }
      if (autoWindowKind) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && route && action &&
          receipt.forced === false && receipt.provider === "cpu", key, "missing ordinary local automatic-window evidence");
        try {
          requireFact(verifyAutoWindowWitness(autoWindowKind, receipt.routeWitness).tier === "C",
            key, "automatic window lacks a matching held native preview");
        } catch (error) { throw new Error(`${key}: invalid automatic-window witness`, { cause: error }); }
      }
      if (mprCursor) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && route && action &&
          receipt.forced === false && receipt.provider === "cpu", key, "missing ordinary local MPR cursor evidence");
        try { requireFact(verifyMprCursorWitness(receipt.routeWitness).tier === "C", key, "MPR cursor lacks addressed CPU evidence"); }
        catch (error) { throw new Error(`${key}: invalid local MPR cursor witness`, { cause: error }); }
      }
      if (filter) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && route && action &&
          receipt.forced === false && receipt.provider === "cpu", key, "missing CPU filter evidence");
        verifyFilterFrames(filter.source, receipt.routeWitness?.frames);
      }
      if (localWindow) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && route && action &&
          receipt.forced === false && receipt.provider === "cpu", key, "missing ordinary Folder native Window level evidence");
        try {
          requireFact(verifyLocalWindowWitness(receipt.routeWitness).tier === "C", key, "local window lacks matched CPU raster");
        } catch (error) {
          throw new Error(`${key}: invalid local window ownership witness`, { cause: error });
        }
      }
      if (circleRoi) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && route && action &&
          receipt.forced === false && receipt.provider === "cpu", key, "missing ordinary native Folder Circle ROI evidence");
        try { verifyCircleRoi(receipt.routeWitness); }
        catch (error) { throw new Error(`${key}: invalid native Folder Circle ROI result`, { cause: error }); }
      }
      if (pairedShading) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && route && action &&
          !receipt.forced && receipt.provider === "webgpu", key, "missing paired local WebGPU shading evidence");
        try {
          requireFact(verifyPairedRayShading(receipt.routeWitness).tier === "A", key, "incomplete paired shading response");
        } catch (error) {
          throw new Error(`${key}: invalid paired Ambient and Diffuse witness`, { cause: error });
        }
      }
      if (numericWindow) {
        requireFact(Array.isArray(invocation.args) && tuple(...invocation.args) === tuple(...numericWindowLinkArgs) &&
          route && action && receipt.forced === false && receipt.provider === "cpu" &&
          receipt.acquisitionScope === "full-standing" && sha256.test(receipt.fullSummarySha256),
        key, "missing the complete published native numeric Window link result");
        try { verifyNumericWindowLink(receipt.routeWitness); }
        catch (error) { throw new Error(`${key}: invalid observed numeric Window link witness`, { cause: error }); }
      }
      if (thickSlab) {
        const specified = slabAction(item);
        requireFact(invocation.args && tuple(...invocation.args) === tuple(...specified.args) &&
          receipt.outcome === specified.outcome && receipt.forced === specified.forced &&
          receipt.refusal === specified.refusal, key, "slab must use its expanded exact registered command and outcome");
        if (specified.source === "dicomweb") {
          try { verifyRemoteSlab(receipt.routeWitness); }
          catch (error) { throw new Error(`${key}: missing exact DICOMweb axial four-blend witness`, { cause: error }); }
        }
      }
      if (betweenLifecycle) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && route && action &&
          receipt.providerScope === betweenLifecycleCase.providerScope && receipt.forced === true &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider"),
        key, "missing the exact scoped Folder fractional lifecycle evidence");
        try { verifyBetweenLifecycle(receipt.routeWitness); }
        catch (error) { throw new Error(`${key}: invalid held Folder fractional lifecycle witness`, { cause: error }); }
      } else if (slideRoute) {
        const args = slideRoute === slideCase || slideRoute === studySourcesCase ? [] : ["--" + slideRoute.invocation.split("/")[1]];
        const argumentsMatch = invocation.args?.length === args.length && args.every((arg, index) => invocation.args[index] === arg);
        requireFact(argumentsMatch && route && action &&
          receipt.providerScope === slideRoute.providerScope && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider"),
        key, "missing exact tier-independent whole-slide evidence");
        try {
          if (slideRoute === studySourcesCase) verifyStudySources(receipt.routeWitness);
          else if (slideRoute === correlationCase) verifyCorrelation(receipt.routeWitness);
          else if (slideRoute === mixedCase) verifyMixed(receipt.routeWitness);
          else verifySlide(receipt.routeWitness);
        }
        catch (error) { throw new Error(`${key}: invalid visible-frame witness`, { cause: error }); }
      } else if (hierarchyOnly) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && route && action &&
          receipt.providerScope === hierarchyCase.providerScope && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider"),
        key, "missing exact tierless DICOMweb hierarchy evidence");
        try { verifyHierarchy(receipt.routeWitness); }
        catch (error) { throw new Error(`${key}: invalid settled DICOMweb hierarchy witness`, { cause: error }); }
      } else if (queryOnly) {
        requireFact(route && action && receipt.providerScope === "query-ui" && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider") &&
          isSettledPriorQuery(receipt.routeWitness), key, "missing exact query and settled Images evidence");
      } else if (checksOnly) {
        requireFact(route && action && receipt.providerScope === "checks-ui" && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider") &&
          isChecksWitness(item.invocation, receipt.routeWitness), key, "missing exact Checks findings and source ownership");
      } else if (documentsOnly) {
        requireFact(route && action && receipt.providerScope === "documents-ui" && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider"),
        key, "missing exact SR/KOS actions, source or fresh reopen");
        if (measurementSave) {
          requireFact(receipt.acquisitionScope === "full-standing" && sha256.test(receipt.fullSummarySha256) &&
            Array.isArray(invocation.args) && invocation.args.length === 0,
          key, "measurement save needs the completed standing Save and reopen run");
          try { verifyMeasurementSave(receipt.routeWitness); }
          catch (error) { throw new Error(`${key}: invalid observed measurement save witness`, { cause: error }); }
        } else {
          requireFact(isDocumentsWitness(receipt.routeWitness), key, "missing exact SR/KOS actions, source or fresh reopen");
        }
      } else if (displayPlacement) {
        requireFact(route && action && receipt.providerScope === displayCase.providerScope &&
          receipt.forced === false && !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider"),
        key, "linked viewer features need their observed browser action and result");
        try { verifyDisplayWitness(receipt.routeWitness, key); }
        catch (error) { throw new Error(`${key}: invalid linked viewer witness`, { cause: error }); }
      } else if (preferencesOnly) {
        requireFact(route && action && receipt.providerScope === "preferences-ui" && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider") &&
          isPreferenceWitness(receipt.routeWitness), key, "missing exact same-origin Preferences persistence");
      } else if (mpeg2Scrubber) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && route && action &&
          receipt.providerScope === mpeg2ScrubberCase.providerScope && receipt.forced === false &&
          /^[0-9a-f]{32}$/u.test(receipt.runId ?? "") &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider"),
        key, "missing the exact tierless Folder MPEG-2 Scrubber evidence");
        requireFact(mpeg2Authority?.profile === profile && receipt.mpeg2FixtureAuthority === mpeg2Authority.mode &&
          receipt.mpeg2FixtureAuthoritySha256 === mpeg2Authority.sha256,
        key, "MPEG-2 observation differs from the sealed synthetic fixture authority");
        try { verifyMpeg2ScrubberWitness(receipt.routeWitness, item.case, mpeg2Authority); }
        catch (error) { throw new Error(`${key}: invalid Folder MPEG-2 Scrubber witness`, { cause: error }); }
        mpeg2Runs.add(receipt.runId);
      } else if (nativeVideo) {
        requireFact(Array.isArray(invocation.args) && tuple(...invocation.args) === tuple(...nativeVideoArgs) &&
          route && action && receipt.forced === false && receipt.providerScope === nativeVideoScope &&
          receipt.profile === nativeVideoProfile && sha256.test(receipt.reportSha256) &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider"),
        key, "missing exact equipped native Folder Scrubber evidence");
        try { verifyNativeVideoCase(key, item.case, receipt.routeWitness); }
        catch (error) { throw new Error(`${key}: invalid equipped native Folder Scrubber witness`, { cause: error }); }
        nativeVideoRuns.add(receipt.reportSha256);
        nativeVideoCount += 1;
      } else if (waveformOnly) {
        const expected = waveformCase(waveform, item);
        requireFact(receipt.control === expected.control && receipt.settled === true && action &&
          receipt.providerScope === "waveform-ui" && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider") &&
          receipt.evidenceScope === expected.evidenceScope &&
          (item.source !== "dicomweb" || (Array.isArray(invocation.args) && invocation.args.length === 0 &&
            invocation.env?.F265_DPR === "1" &&
            sha256.test(receipt.waveformAssetsSha256))), key, "missing exact tierless waveform action evidence");
        try {
          requireFact(expected.verify(receipt.routeWitness) !== false, key, "missing exact waveform route witness");
        } catch (error) {
          throw new Error(`${key}: invalid observed waveform route witness`, { cause: error });
        }
      } else if (headerCompareOnly) {
        requireFact(route && action && receipt.providerScope === headerCompareProviderScope && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider") &&
          isHeaderCompareWitness(key, receipt.routeWitness), key, "missing exact local comparison or explicit clipboard evidence");
      } else if (histogramOnly) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 &&
          route && action && receipt.providerScope === histogramScope && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider"),
        key, "missing exact local histogram action evidence without a graphics tier");
        histogramEvidence.set(key, receipt);
      } else if (headersReadOnly) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 &&
          route && action && receipt.providerScope === headersReadScope && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider") &&
          typeof receipt.runId === "string" && /^[0-9a-f]{32}$/u.test(receipt.runId),
        key, "missing exact Headers search evidence without a graphics tier");
        try { verifyHeadersRead(headersReadCase.source, receipt.routeWitness); }
        catch (error) { throw new Error(`${key}: invalid observed Headers search witness`, { cause: error }); }
        headersRuns.add(receipt.runId);
        headersCount += 1;
      } else if (linkedGeometry) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 &&
          route && action && receipt.providerScope === linkedProviderScope && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider") &&
          typeof receipt.runId === "string" && /^[0-9a-f]{32}$/u.test(receipt.runId),
        key, "missing exact linked SVG action evidence without a graphics tier");
        try { verifyLinkedGeometry(linkedAction.purpose, receipt.routeWitness); }
        catch (error) { throw new Error(`${key}: invalid observed linked SVG witness`, { cause: error }); }
        const frames = receipt.routeWitness.scene.frames;
        requireFact(!linkedRun || (linkedRun.id === receipt.runId && linkedRun.frames === tuple(frames)),
          key, "linked SVG actions used different acquisitions or held owners");
        linkedRun = { id: receipt.runId, frames: tuple(frames) };
        linkedCount += 1;
      } else if (etdrs) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && route && action &&
          receipt.providerScope === etdrsCase.providerScope && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider") &&
          receipt.acquisitionScope === "full-standing" && sha256.test(receipt.fullSummarySha256),
        key, "missing the completed tierless Folder ETDRS action");
        try { verifyEtdrsWitness(receipt.routeWitness); }
        catch (error) { throw new Error(`${key}: invalid observed Folder ETDRS SVG and readout`, { cause: error }); }
      } else if (dragProbe) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && route && action &&
          receipt.providerScope === dragProbeCase.providerScope && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider"),
        key, "missing the exact tierless native Folder drag probe action");
        try { verifyDragProbe(receipt.routeWitness); }
        catch (error) { throw new Error(`${key}: invalid native Folder drag probe witness`, { cause: error }); }
      } else if (annotationHistory) {
        requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && route && action &&
          receipt.providerScope === undoRedoCase.providerScope && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider"), key, "missing exact Folder SVG history evidence");
        try {
          if (annotationCase === eraseCase) verifyErase(receipt.routeWitness);
          else if (annotationCase === sculptCase) verifyFolderSculpt(receipt.routeWitness);
          else verifyUndoRedo(receipt.routeWitness);
        }
        catch (error) { throw new Error(`${key}: invalid Folder annotation history witness`, { cause: error }); }
      } else if (stackCanvas) {
        requireFact(Array.isArray(invocation.args) && tuple(...invocation.args) === tuple(...stackAction.args) &&
          route && action && receipt.providerScope === "stack-ui-canvas" && receipt.forced === false &&
          !Object.hasOwn(receipt, "tier") && !Object.hasOwn(receipt, "provider"),
        key, "missing exact stack canvas action evidence without a graphics tier");
        if (folderRotation) {
          requireFact(/^[0-9a-f]{32}$/u.test(receipt.runId ?? ""), key, "missing exact standing Folder rotation acquisition");
          folderRotationRun = receipt.runId;
        }
        try { stackAction.verify(receipt.routeWitness); }
        catch (error) { throw new Error(`${key}: invalid observed stack canvas witness`, { cause: error }); }
      } else {
        requireFact(receipt.providerScope !== headersReadScope && receipt.providerScope !== histogramScope && receipt.providerScope !== "query-ui" && receipt.providerScope !== "checks-ui" &&
          receipt.providerScope !== "documents-ui" && receipt.providerScope !== "preferences-ui" &&
          receipt.providerScope !== "waveform-ui" && receipt.providerScope !== linkedProviderScope &&
          receipt.providerScope !== headerCompareProviderScope && receipt.providerScope !== "stack-ui-canvas" &&
          receipt.providerScope !== undoRedoCase.providerScope && receipt.providerScope !== nativeVideoScope &&
          receipt.provider === providerByTier[item.tier] &&
          typeof receipt.forced === "boolean", key, `tier ${item.tier} lacks matching actual provider or refusal mode`);
        requireFact(!action || receipt.forced === false, key,
          `tier ${item.tier} cannot use a forced refusal as an observation`);
        const refusal = receipt.outcome === "refused" && text(receipt.refusal);
        requireFact(route && (action || refusal), key, "missing observed enabled Images control or settled route");
        if (masks.length) {
          requireFact(Array.isArray(invocation.args) && invocation.args.length === 0 && action &&
            receipt.forced === false && receipt.provider === "cpu", key, "missing ordinary CPU mask evidence");
          try { maskCase(item).verify(receipt.routeWitness); }
          catch (error) { throw new Error(`${key}: invalid addressed mask pixels`, { cause: error }); }
        }
        if (remoteOutline) {
          requireFact(Array.isArray(invocation.args) && tuple(...invocation.args) === tuple("--remote-segmentation") &&
            action && receipt.forced === false && receipt.provider === "webgpu", key, "missing ordinary DICOMweb WebGPU outline");
          try { requireFact(verifyRemoteOutline(receipt.routeWitness)?.tier === "A", key, "missing matched overlay application and clear"); }
          catch (error) { throw new Error(`${key}: invalid DICOMweb outline witness`, { cause: error }); }
        }
        if (remoteCpu) {
          requireFact(action && receipt.forced === false && receipt.acquisitionScope === "full-standing" &&
            sha256.test(receipt.fullSummarySha256) && Array.isArray(invocation.args) && invocation.args.length === 0,
          key, `remote ${remoteCpu.label} needs the completed standing CPU observation`);
          try { remoteCpu.verify(receipt.routeWitness); }
          catch (error) { throw new Error(`${key}: invalid observed CPU ${remoteCpu.label} witness`, { cause: error }); }
        }
      }
      selected.set(identity, receipt);
    }
    const observations = [...selected.values()];
    requireFact(checkCase || (nativeVideo && nativePending) || row.sources.every(source => {
      if (observations.some(receipt => receipt.source === source && receipt.outcome === "observed")) return true;
      const positiveCases = row.cases.filter(item => item.source === source && row.tiers[item.tier]?.state !== "unavailable");
      return hosted && positiveCases.length > 0 && positiveCases.every(item => pending.has(item));
    }), key, "missing positive admitted source evidence");

    for (const tier of tiers) {
      const disposition = row.tiers[tier];
      requireFact(!slideRoute || disposition.state === "not-applicable", key,
        `The dedicated whole-slide canvas is independent of tier ${tier}`);
      requireFact(!hierarchyOnly || disposition.state === "not-applicable", key,
        `DICOMweb hierarchy needs tier ${tier} to be not applicable`);
      requireFact(!queryOnly || disposition.state === "not-applicable", key,
        `query-only workflow needs tier ${tier} to be not applicable`);
      requireFact(!checksOnly || disposition.state === "not-applicable", key,
        `Checks workflow needs tier ${tier} to be not applicable`);
      requireFact(!documentsOnly || disposition.state === "not-applicable", key,
        `SR/KOS interchange needs tier ${tier} to be not applicable`);
      requireFact(!displayPlacement || disposition.state === "not-applicable", key,
        `display placement needs tier ${tier} to be not applicable`);
      requireFact(!preferencesOnly || disposition.state === "not-applicable", key,
        `Preferences workflow needs tier ${tier} to be not applicable`);
      requireFact(!nativeVideo || unresolvedTiers.has(disposition.state), key,
        `native Folder video does not qualify graphics tier ${tier}`);
      requireFact(!mpeg2Scrubber || unresolvedTiers.has(disposition.state), key,
        `native Folder MPEG-2 does not qualify graphics tier ${tier}`);
      requireFact(!betweenLifecycle || disposition.state === "unmeasured", key,
        `the managed Folder lifecycle keeps graphics tier ${tier} unmeasured`);
      requireFact(!waveformOnly || disposition.state === "not-applicable", key,
        `waveform action needs tier ${tier} to be not applicable`);
      requireFact(!headerCompareOnly || disposition.state === "not-applicable", key,
        `header comparison needs tier ${tier} to be not applicable`);
      requireFact(!linkedGeometry || unresolvedTiers.has(disposition.state), key,
        `native linked SVG evidence cannot qualify tier ${tier}`);
      requireFact(!folderRotation || disposition.state === "unmeasured", key,
        `Folder rotation keeps tier ${tier} unmeasured`);
      requireFact(!histogramOnly || disposition.state === "unmeasured", key,
        `native histogram observation keeps tier ${tier} unmeasured`);
      requireFact(!headersReadOnly || disposition.state === "not-applicable", key,
        `Headers search needs tier ${tier} to be not applicable`);
      requireFact(!dragProbe || disposition.state === "unmeasured", key,
        `native Folder readout keeps tier ${tier} unmeasured`);
      requireFact(!etdrs || disposition.state === "unmeasured", key,
        `Folder ETDRS SVG evidence keeps tier ${tier} unmeasured`);
      requireFact(!annotationHistory || disposition.state === "unmeasured", key,
        `Folder SVG history keeps tier ${tier} unmeasured`);
      if (checkCase) continue;
      if (unresolvedTiers.has(disposition.state)) {
        requireFact(text(disposition.reason) && !disposition.evidence && !disposition.refusal && !disposition.evidenceMode &&
          !observations.some((receipt) => receipt.tier === tier),
          key, `tier ${tier} ${disposition.state} conflicts with evidence or lacks a reason`);
        continue;
      }
      const target = disposition.evidence;
      if ([...pending].some(item => item.tier === tier && item.invocation === target?.invocation &&
        item.case === target?.case && item.source === target?.source)) continue;
      const receipt = selected.get(tuple(key, target?.invocation, target?.case, target?.source, tier));
      const expected = observedTierResults.get(disposition.state);
      requireFact(expected && receipt?.outcome === expected, key, `tier ${tier} lacks its named outcome`);
      requireFact(disposition.state === "available" || text(disposition.reason), key, `tier ${tier} needs a reason`);
      if (expected === "refused") {
        requireFact(text(disposition.refusal) && receipt.refusal === disposition.refusal, key, `tier ${tier} refused for a different reason`);
        requireFact(disposition.evidenceMode === (receipt.forced ? "forced-refusal" : "ordinary"),
          key, `tier ${tier} refusal mode mismatch`);
      }
    }
  }
  requireFact(!folderRotationRun || !linkedRun || folderRotationRun === linkedRun.id, "view tools",
    "Folder rotation and linked SVG use different acquisitions");
  requireFact(nativeVideoCount === 0 || (nativeVideoCount === 4 && nativeVideoRuns.size === 1),
    "native Folder Scrubber", "both workflows need all four cases from the same native acquisition");
  requireFact(mpeg2Runs.size <= 1, mpeg2ScrubberCase.workflow,
    "both Folder MPEG-2 containers must belong to the same standing acquisition");
  requireFact(linkedCount === 0 || linkedCount === linkedGeometryActions.size, "linked SVG",
    "both linked actions must be observed in the same acquisition");
  if (histogramEvidence.size) {
    requireFact(histogramEvidence.size === histogramCases.size, "histogram",
      "both native histogram actions need the same observed acquisition");
    try { verifyHistogramPair(histogramEvidence.get("histogram-image"), histogramEvidence.get("histogram-region")); }
    catch (error) { throw new Error("histogram: invalid physical image or rectangle witness", { cause: error }); }
  }
  requireFact(headersCount === 0 || (headersCount === headersReadCases.size && headersRuns.size === 1), "Headers search",
    "both source actions must belong to one observed acquisition");
  for (const key of byRendered.keys()) requireFact(byWorkflow.has(key), key, "orphan rendered workflow");
  // F-310. Under `equipped` the native workflows are unavailable on this host
  // by name rather than pending an equipped run.
  const nativeWorkflows = profile === equippedProfile
    ? { unavailableNativeWorkflows: pendingNativeWorkflows.sort() }
    : { pendingNativeWorkflows: pendingNativeWorkflows.sort() };
  return { ...nativeWorkflows,
    ...(hosted ? { pendingDeviceWorkflows } : {}) };
}

// Use a dynamic entry import after this module has finished evaluating.
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const argv = process.argv.slice(2);
  const acquisition = (async () => {
    // F-310. workflow-gate.sh passes the profile it derived from the viewer's
    // native video capability. Equipped mode must agree with it.
    const explicit = argv[0] === "--profile";
    const profile = explicit ? argv[1] : "portable";
    const args = explicit ? argv.slice(2) : argv;
    requireFact(workflowProfiles.includes(profile), "inventory", "unknown browser profile");
    const equipped = process.env.OCELLI_F262_EQUIPPED ?? "0";
    requireFact(["0", "1"].includes(equipped), "inventory", "OCELLI_F262_EQUIPPED must be 0 or 1");
    requireFact((equipped === "1") === (profile !== "portable"), "inventory",
      `profile ${profile} disagrees with OCELLI_F262_EQUIPPED=${equipped}`);
    if (args.length === 1 && args[0] === "--preflight") {
      const { runCataloguePreflight } = await import("./workflow-preflight.mjs");
      process.stdout.write(JSON.stringify(runCataloguePreflight(profile)) + "\n");
      return;
    }
    const { inventoryMain } = await import("./workflow-inventory.mjs");
    await inventoryMain(args, profile);
  })();
  acquisition
    .catch(error => {
      process.stderr.write(error.message + "\n");
      process.exitCode = 1;
    });
}
