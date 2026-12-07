import assert from "node:assert/strict";
import { test } from "node:test";
import { defaultPresetControl, normalizePreferences, preferencesControl, preferencesInvocation } from "./preferences-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const digest = "b".repeat(64);
const runId = "a".repeat(32);
const identity = { runId, binarySha256: digest, servedAssetsSha256: digest };
const binding = { ...identity, tree: "c".repeat(40), artifactDigest: digest,
  scriptSha256: digest, acquisitionDigest: digest, invocation: preferencesInvocation,
  script: "examples/folder-viewer/tests/browser/preferences.mjs" };
const context = { before: binding, after: binding, status: 0, signal: null };
function unitPreferenceEvidence() {
  return [{
    kind: "persistence", ...identity, action: { selector: preferencesControl, visible: true, enabled: true },
    witness: {
      sameOrigin: true, differentSecondOrigin: true, restartedNativeProcess: true, reopenedBrowserProfile: true,
      stored: { version: 1, mouseProfile: "window-left", cineFps: 7, hideSeries: false,
        hideInspector: true, defaultPreset: "bone" },
      restored: { profile: "window-left", rate: "7", defaultPreset: "bone", noInspector: true, windowToolShown: true },
      fresh: { profile: "ocelli", rate: "10", defaultPreset: "none", noInspector: false, document: null },
    },
  }, {
    kind: "preset", ...identity, action: { selector: defaultPresetControl, visible: true, enabled: true },
    witness: {
      selected: "lung", stored: "lung", held: { before: 4, paints: 4, labels: [] },
      released: { paints: 5, labels: ["WW 1500  WL -600  Lung"] },
      native: { request: "POST /preview", preset: "lung", sameHeldFile: true, frame: "0", extent: [32, 32],
        channels: 1, bytes: 1024, centre: -600, width: 1500, voiFunction: "LINEAR", soft: 236, lung: 94 },
      canvas: { local: true, sameHeldFile: true, frame: 0, extent: [32, 32], corner: "WW 1500  WL -600  Lung",
        soft: [236, 236, 236, 255], lung: [94, 94, 94, 255] },
    },
  }];
}

const normalize = (packets = unitPreferenceEvidence(), outcome = context) =>
  normalizePreferences(packets.map(item => receiptPrefix + JSON.stringify(item)).join("\n"), outcome);

test("Preferences route and native stored-window preset normalize separately", () => {
  const [preferences, preset] = normalize().viewerEvidence;
  assert.equal(preferences.workflow, "viewer-preferences");
  assert.equal(preferences.providerScope, "preferences-ui");
  assert(!Object.hasOwn(preferences, "tier") && !Object.hasOwn(preferences, "provider"));
  assert.equal(preset.workflow, "viewer-stored-window-preset");
  assert.equal(preset.source, "local");
  assert.equal(preset.provider, "cpu");
  assert.equal(preset.tier, "C");
});

test("Preferences refuses unchanged origin, missing restore and hidden backing control", () => {
  for (const mutate of [
    rows => { rows[0].witness.differentSecondOrigin = false; },
    rows => { rows[0].witness.restartedNativeProcess = false; },
    rows => { rows[0].witness.restored.defaultPreset = "none"; },
    rows => { rows[0].action.selector = "#mouse-profile"; },
    rows => { rows[0].action.enabled = false; },
  ]) {
    const altered = unitPreferenceEvidence();
    mutate(altered);
    assert.throws(() => normalize(altered));
  }
});

test("stored preset refuses seeded-only inputs, an early paint, wrong native frame or stale canvas", () => {
  for (const mutate of [
    rows => { rows[1].witness.selected = "none"; },
    rows => { rows[1].witness.held.paints++; },
    rows => { rows[1].witness.native.frame = "1"; },
    rows => { rows[1].witness.canvas.sameHeldFile = false; },
    rows => { rows[1].witness.canvas.lung[0] = 95; },
  ]) {
    const altered = unitPreferenceEvidence();
    mutate(altered);
    assert.throws(() => normalize(altered));
  }
});

test("registered preference exit, launcher identities and both receipts are required", () => {
  assert.throws(() => normalize(unitPreferenceEvidence().slice(1)), /both named/);
  assert.throws(() => normalize(undefined, { ...context, status: 1 }), /suite failed/);
  assert.throws(() => normalize(undefined, { ...context, after: { ...binding, tree: "d".repeat(40) } }), /binding changed/);
  const altered = unitPreferenceEvidence();
  altered[1].binarySha256 = "d".repeat(64);
  assert.throws(() => normalize(altered));
});
