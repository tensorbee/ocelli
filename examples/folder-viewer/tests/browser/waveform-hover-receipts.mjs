import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const definitions = {
  "waveform-readouts/default": {
    source: "local", name: "folder-skewed-calibrated-hover",
    script: "examples/folder-viewer/tests/browser/waveform-readouts.mjs",
    control: ".cell:not([hidden]) canvas.view",
  },
  "remote-waveform/dpr-1": {
    source: "dicomweb", name: "dicomweb-calibrated-hover",
    script: "examples/folder-viewer/tests/browser/remote-waveform.mjs",
    control: ".cell:not([hidden]) .remote-wrap canvas",
  },
};

export const hoverWaveformCases = Object.entries(definitions).map(([invocation, definition]) => ({
  invocation, script: definition.script, source: definition.source, case: definition.name,
  control: definition.control, evidenceScope: "hover-only",
}));
export const waveformReadoutOutput = "#ecg-readout";
const hex = /^[a-f0-9]{64}$/u;
const waveformRoutes = ["/lib/ocelli-core/waveform.js", "/lib/ocelli-wasm-waveform/ocelli_wasm.js",
  "/lib/ocelli-wasm-waveform/ocelli_wasm_bg.wasm"];
const hash = value => createHash("sha256").update(value).digest("hex");

export function waveformAssetDigest(entries) {
  assert.deepEqual(Object.keys(entries).sort(), waveformRoutes);
  for (const digest of Object.values(entries)) assert.match(digest, hex);
  return hash(JSON.stringify(waveformRoutes.map(route => [route, entries[route]])));
}

export async function observeHoverWaveformAssets(viewerUrl, entries, request = fetch) {
  const digest = waveformAssetDigest(entries);
  for (const route of waveformRoutes) {
    const url = new URL(route, viewerUrl);
    const response = await request(url, { redirect: "error" });
    assert(response.ok && response.url === url.href, "expected same-origin waveform asset " + route);
    assert.equal(hash(new Uint8Array(await response.arrayBuffer())), entries[route], "served waveform asset differs: " + route);
  }
  return digest;
}

export function verifyHover(invocation, witness) {
  const route = definitions[invocation];
  assert(route, "unknown waveform hover route");
  const { before, after, text, control, output, reads } = witness;
  assert.deepEqual(control, { selector: route.control, visible: true, enabled: true });
  assert.deepEqual(output, { selector: waveformReadoutOutput, visible: true, owned: true });
  assert.deepEqual(after, before, "hover replaced its waveform owner");
  assert.equal(before.current, true, "hover lacks an active published source");
  assert.equal(before.viewport, 0);
  assert.deepEqual(reads.after, reads.before, "hover fetched or decoded a recording again");
  if (route.source === "local") {
    assert.equal(before.file, "skew.dcm");
    assert.equal(before.sop, "2.25.2657001");
    assert.equal(before.frame, 0);
    assert.equal(before.deviceWidth, 600);
    assert(Number.isSafeInteger(before.load) && before.load > 0);
    assert(typeof before.held === "string" && before.held.length > 0);
    assert.equal(text, "Source fallback: 0.525 s, 0.5 mV");
    return;
  }
  assert.deepEqual(before.uids, ["2.25.265001", "2.25.265002", "2.25.265003"]);
  assert.equal(before.spawn, 0, "fresh DICOMweb Display must use the initial pair");
  assert.equal(before.pairCurrent, true, "hover did not use the live DICOMweb renderer pair");
  for (const key of ["generation", "decodeGeneration", "deviceWidth", "deviceHeight"]) {
    assert(Number.isSafeInteger(before[key]) && before[key] > 0 && before[key] <= 0xffffffff, "invalid waveform owner");
  }
  assert(Number.isSafeInteger(before.intent) && before.intent >= 0 &&
    before.intent <= (Number.MAX_SAFE_INTEGER - 1) / 2, "invalid waveform owner intent");
  assert.equal(before.frame, 0);
  assert.equal(reads.before.parses, 1);
  const { baseline, post, reply } = witness;
  assert(Number.isSafeInteger(baseline) && baseline > 0 && baseline % 2 === 0 &&
    Number.isSafeInteger(post.id) && post.id % 2 === 0 && post.id <= Number.MAX_SAFE_INTEGER - 2 &&
    post.id > baseline && post.id === reply.id, "missing fresh hover request and reply");
  assert.equal(post.caliper, null);
  assert.equal(reply.caliper, null);
  for (const state of [post, reply]) {
    assert.equal(state.generation, before.generation);
    assert.equal(state.frame, before.frame);
    assert.equal(state.intent, before.intent);
    assert.equal(state.samePair, true, "the event belongs to another live worker pair");
  }
  assert.equal(reply.ok, true);
  assert.equal(reply.drawn, true);
  assert.deepEqual([post.view.timeStart, post.view.timeSpan, post.view.visible], [0, 1.002, [true, true, true]]);
  assert(post.readout.y > before.deviceHeight / 3 && post.readout.y < before.deviceHeight * 2 / 3,
    "pointer missed the middle lead");
  // The unchanged synthetic recording has 501 samples at 500 Hz. Lead II
  // holds stored 500 on the interior plateau, or 500 × .001 = .5 mV.
  const index = Math.round(post.readout.x * 501 / before.deviceWidth);
  assert(index >= 124 && index <= 126, "pointer missed the sample-125 neighbourhood");
  assert.deepEqual(reply.readout, { channel: 1, timeSeconds: index / 500, value: .5, unit: "mV" });
  assert.equal(text, `II: ${index / 500} s, 0.5 mV`);
}

export async function createHoverReceipt(invocation, viewerUrl, binary, env = process.env) {
  const runId = env.OCELLI_WAVEFORM_HOVER_RUN;
  if (!runId) return null;
  assert.match(runId, /^[a-f0-9]{32}$/u);
  assert.equal(binary, env.OCELLI_WORKFLOW_RECEIPTS_BINARY);
  const waveformAssets = JSON.parse(await readFile(env.OCELLI_WORKFLOW_WAVEFORM_ASSETS, "utf8"));
  const assets = JSON.parse(await readFile(env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const waveformAssetsSha256 = await observeHoverWaveformAssets(viewerUrl, waveformAssets);
  return {
    control: definitions[invocation].control,
    async finish(witness) {
      verifyHover(invocation, witness);
      assert.equal(await observeHoverWaveformAssets(viewerUrl, waveformAssets), waveformAssetsSha256);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      const binarySha256 = createHash("sha256").update(await readFile(binary)).digest("hex");
      console.log(receiptPrefix + JSON.stringify({ invocation, name: definitions[invocation].name, runId,
        binarySha256, servedAssetsSha256, waveformAssetsSha256, witness }));
    },
  };
}

export function normalizeHover(stdout, { before, after, status, signal }) {
  assert.equal(status, 0);
  assert.equal(signal, null);
  assert.deepEqual(after, before);
  const route = definitions[before.invocation];
  assert(route);
  assert.equal(before.script, route.script);
  assert.match(before.runId, /^[a-f0-9]{32}$/u);
  for (const key of ["artifactDigest", "scriptSha256", "waveformAssetsSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], hex);
  }
  const packets = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix));
  assert.equal(packets.length, 1);
  const packet = JSON.parse(packets[0].slice(receiptPrefix.length));
  for (const key of ["invocation", "runId", "waveformAssetsSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.equal(packet[key], before[key]);
  }
  assert.equal(packet.name, route.name);
  assert(!Object.hasOwn(packet, "tier") && !Object.hasOwn(packet, "provider"));
  verifyHover(before.invocation, packet.witness);
  return { binding: before, viewerEvidence: [{
    workflow: "ecg-readout-caliper", invocation: before.invocation, case: route.name, source: route.source,
    control: route.control, tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
    visible: true, enabled: true, settled: true, forced: false, outcome: "observed",
    providerScope: "waveform-ui", evidenceScope: "hover-only",
    routeWitness: packet.witness, waveformAssetsSha256: before.waveformAssetsSha256,
  }], scopedObservations: [] };
}
