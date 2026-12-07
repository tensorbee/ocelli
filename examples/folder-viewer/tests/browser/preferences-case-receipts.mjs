import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { readFile } from "node:fs/promises";
import { isDeepStrictEqual } from "node:util";

import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const preferencesInvocation = "preferences/default";
export const preferencesControl = 'viewer-select:has(#mouse-profile) button[role="combobox"]';
export const defaultPresetControl = 'viewer-select:has(#default-preset) button[role="combobox"]';
const script = "examples/folder-viewer/tests/browser/preferences.mjs";
const sha256 = /^[a-f0-9]{64}$/;
const cases = {
  persistence: { workflow: "viewer-preferences", case: "local-preferences-restart-origin",
    control: preferencesControl },
  preset: { workflow: "viewer-stored-window-preset", case: "local-stored-lung-native-paint",
    control: defaultPresetControl },
};
const savedPreferences = {
  version: 1, mouseProfile: "window-left", cineFps: 7, hideSeries: false, hideInspector: true, defaultPreset: "bone",
};

export function isPreferenceCase(workflow, invocation, name, source) {
  return invocation === preferencesInvocation && source === "local" &&
    workflow === cases.persistence.workflow && name === cases.persistence.case;
}

export function isPreferenceWitness(witness) {
  return isDeepStrictEqual(witness, {
    sameOrigin: true, differentSecondOrigin: true, restartedNativeProcess: true, reopenedBrowserProfile: true,
    stored: savedPreferences,
    restored: { profile: "window-left", rate: "7", defaultPreset: "bone", noInspector: true, windowToolShown: true },
    fresh: { profile: "ocelli", rate: "10", defaultPreset: "none", noInspector: false, document: null },
  });
}

function verifyPreset(witness) {
  assert(witness?.selected === "lung" && witness.stored === "lung", "the visible Lung choice was not stored");
  assert(Number.isSafeInteger(witness.held?.before) && witness.held.paints === witness.held.before &&
    witness.held.labels?.length === 0 && witness.released?.paints > witness.held.paints &&
    witness.released.labels?.at(-1)?.endsWith("  Lung"), "same-source preset did not own the post-release paint");
  assert.deepEqual(witness.native, {
    request: "POST /preview", preset: "lung", sameHeldFile: true, frame: "0", extent: [32, 32],
    channels: 1, bytes: 1024, centre: -600, width: 1500, voiFunction: "LINEAR",
    soft: 236, lung: 94,
  }, "missing actual native CPU preview or exact header and samples");
  assert.deepEqual(witness.canvas, {
    local: true, sameHeldFile: true, frame: 0, extent: [32, 32],
    corner: "WW 1500  WL -600  Lung", soft: [236, 236, 236, 255], lung: [94, 94, 94, 255],
  }, "native preset did not settle on the owning native Canvas2D view");
}

async function hashFile(path) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest("hex");
}

export async function createPreferencesRun(env = process.env) {
  const runId = env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  if (!runId) return null;
  assert.match(runId, /^[a-f0-9]{32}$/);
  const binary = env.OCELLI_WORKFLOW_RECEIPTS_BINARY;
  assert(binary, "preferences evidence requires the bound release viewer");
  const assets = JSON.parse(await readFile(env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
  const actions = new Map(), observations = new Map(), origins = new Set();
  let servedAssetsSha256;
  return {
    binary,
    async bind(origin) {
      const digest = await observeServedAssets(origin, assets);
      servedAssetsSha256 ??= digest;
      assert.equal(digest, servedAssetsSha256, "preferences server differs from the bound product");
      origins.add(new URL(origin).origin);
    },
    async reach(kind, page, origin) {
      assert(Object.hasOwn(cases, kind) && origins.has(new URL(origin).origin) && !actions.has(kind));
      await page.locator(cases[kind].control).waitFor({ state: "visible" });
      actions.set(kind, await observeImagesControl(page, origin, page, cases[kind].control));
    },
    settle(kind, witness) {
      assert(actions.has(kind) && !observations.has(kind));
      observations.set(kind, witness);
    },
    async finish(print = console.log) {
      assert.equal(origins.size, 3, "initial, restarted and separate preference origins were not bound");
      assert.equal(observations.size, 2, "both registered Preferences cases must settle");
      const binarySha256 = await hashFile(binary);
      for (const [kind, witness] of observations) {
        if (kind === "persistence") assert(isPreferenceWitness(witness), "same-origin persistence is missing");
        else verifyPreset(witness);
        print(receiptPrefix + JSON.stringify({ kind, action: actions.get(kind), witness,
          runId, binarySha256, servedAssetsSha256 }));
      }
    },
  };
}

export function normalizePreferences(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "registered Preferences browser suite failed");
  assert.equal(signal, null, "registered Preferences browser suite was interrupted");
  assert.deepEqual(after, before, "Preferences source, artifact or acquisition binding changed");
  assert.equal(before.invocation, preferencesInvocation);
  assert.equal(before.script, script);
  assert.match(before.tree, /^[0-9a-f]{40}$/);
  assert.match(before.runId, /^[0-9a-f]{32}$/);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], sha256);
  }
  const packets = stdout.split(/\r?\n/).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(packets.length, 2, "both named Preferences records are required");
  assert.deepEqual(packets.map(item => item.kind).sort(), Object.keys(cases).sort());
  const viewerEvidence = [];
  for (const packet of packets) {
    const { kind, action, witness, ...identity } = packet;
    const { workflow, case: name, control } = cases[kind];
    assert.deepEqual(identity, { runId: before.runId, binarySha256: before.binarySha256,
      servedAssetsSha256: before.servedAssetsSha256 });
    assert.deepEqual(action, { selector: control, visible: true, enabled: true });
    if (kind === "persistence") assert(isPreferenceWitness(witness), "same-origin persistence is missing");
    else verifyPreset(witness);
    viewerEvidence.push({ workflow, case: name, control, invocation: preferencesInvocation, source: "local",
      tree: before.tree, artifactDigest: before.artifactDigest, exit: status, outcome: "observed",
      visible: true, enabled: true, settled: true, forced: false, routeWitness: witness,
      ...(kind === "persistence" ? { providerScope: "preferences-ui" } : { tier: "C", provider: "cpu" }),
    });
  }
  return { binding: { ...before }, viewerEvidence, scopedObservations: [] };
}
