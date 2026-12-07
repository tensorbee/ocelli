/* global cells, requireExport, residencyHandleOf */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";

import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const fusionOverlayControl = '.cell[data-cell="0"] viewer-select:has(.fusion-overlay) button[role="combobox"]';
export const fusionOpacityControl = 'input[aria-label="Fusion overlay opacity"]';
const localInvocation = "fusion/configured-tier";
const remoteInvocation = "fusion/direct-remote";
const remoteFusionControl = "#remote-fusion";
const script = "examples/folder-viewer/tests/browser/fusion.mjs";
const identity = /^[a-f0-9]{64}$/;
const nonce = /^[a-f0-9]{32}$/;
const providers = { A: "webgpu", B: "webgl2", C: "cpu" };
const hash = data => createHash("sha256").update(data).digest("hex");
const positive = value => Number.isSafeInteger(value) && value > 0;

function workerProviderProbe(name) {
  const channel = new globalThis.BroadcastChannel(name);
  channel.onmessage = async ({ data: owner }) => {
    if (owner?.viewport !== 0) return;
    const cell = cells.get(owner.viewport);
    const stillOwned = () => cell?.generation === owner.generation && cells.get(owner.viewport) === cell &&
      residencyHandleOf(owner.back.series) === owner.back.residencyId &&
      residencyHandleOf(owner.front.series) === owner.front.residencyId;
    if (!stillOwned()) return;
    const tier = await requireExport("resolvedTier")();
    if (stillOwned()) channel.postMessage({ owner, tier });
  };
}

export async function createFusionReceipt({ runId, assets, binary, viewerUrl, remote = false, arm }) {
  const invocation = remote ? remoteInvocation : localInvocation;
  assert.match(runId, nonce);
  const channelName = `f262-fusion-${runId}${arm ? "-" + arm : ""}`;
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  let overlay, opacity, witness, checked = false;
  return {
    workerSource(source) {
      assert.equal(hash(source), assets["/volume-worker.js"], "served fusion worker source drift");
      return `(\n${workerProviderProbe}\n)(${JSON.stringify(channelName)});\n`;
    },
    async reachOverlay(page) {
      assert(!remote && !overlay);
      overlay = await observeImagesControl(page, viewerUrl, page, fusionOverlayControl);
    },
    async reachRemoteOverlay(page) {
      assert(remote && !overlay);
      overlay = await observeImagesControl(page, viewerUrl, page, remoteFusionControl);
    },
    async reachOpacity(page) {
      assert(!remote && overlay && !opacity);
      opacity = await observeImagesControl(page, viewerUrl, page.locator('.cell[data-cell="0"]'), fusionOpacityControl);
    },
    async provider(page, owner) {
      return page.evaluate(({ channelName, owner }) => new Promise(resolve => {
        const channel = new globalThis.BroadcastChannel(channelName);
        const finish = value => {
          clearTimeout(timeout);
          channel.close();
          resolve(value);
        };
        const timeout = setTimeout(() => finish(null), 1800);
        channel.onmessage = ({ data }) => finish(data);
        channel.postMessage(owner);
      }), { channelName, owner });
    },
    settle(facts) {
      assert(overlay && !witness);
      witness = facts;
    },
    async verify() {
      assert(witness);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      checked = true;
    },
    async finish(print = console.log) {
      assert(checked);
      print(receiptPrefix + JSON.stringify({
        runId, invocation, ...(arm ? { arm } : {}), overlay, ...(opacity ? { opacity } : {}), witness,
        binarySha256: hash(await readFile(binary)), servedAssetsSha256,
      }));
    },
  };
}

function verifyAction(action, selector) {
  assert.deepEqual(action, { selector, visible: true, enabled: true }, "missing exact public Fusion control");
}

function verifyOwner(owner) {
  assert.equal(owner.viewport, 0);
  assert(positive(owner.generation));
  for (const side of [owner.back, owner.front]) {
    assert(positive(side.series) && positive(side.residencyId));
  }
  assert.notEqual(owner.back.series, owner.front.series);
  assert.notEqual(owner.back.residencyId, owner.front.residencyId);
}

function verifyBitmap(bitmap) {
  assert(positive(bitmap?.width) && positive(bitmap.height));
  assert(Array.isArray(bitmap.sha256) && bitmap.sha256.length === 32 &&
    bitmap.sha256.every(byte => Number.isInteger(byte) && byte >= 0 && byte <= 255));
}

export function verifyFusionWitness(witness, tier) {
  const { owner, provider, devices, canvas, peer } = witness;
  assert(Object.hasOwn(providers, tier));
  verifyOwner(owner);
  assert.deepEqual(provider, { owner, tier }, "renderer does not own this exact local pair");
  assert(Array.isArray(devices) && devices.length > 0);
  for (const bitmap of [canvas?.before, canvas?.after, peer?.before, peer?.after]) verifyBitmap(bitmap);
  assert.deepEqual(peer.before, peer.after, "fusion changed the independent acquired peer");
  if (tier === "C") {
    assert.equal(witness.refusal, "tier-c-unavailable");
    assert(!devices.some(line => line.includes("device ok") || line.endsWith(" resolved") || line.includes("WebGL2")));
    assert.deepEqual(canvas.before, canvas.after, "forced refusal changed the acquired canvas");
    assert.equal(witness.noReplacement, true);
    assert.equal(Object.hasOwn(witness, "quarter"), false);
    return;
  }
  verifyGpuPaint(witness, tier);
}

function verifyGpuPaint(witness, tier) {
  const { owner, devices, canvas } = witness;
  assert.equal(Object.hasOwn(witness, "refusal"), false);
  assert.equal(devices.includes("[gpucount] WebGPU disabled true"), tier === "B",
    "renderer selection must match the explicit WebGPU override");
  assert(devices.some(line => tier === "A" ? /^\[gpucount\] device ok(?: |$)/.test(line)
    : /^\[gpucount\] WebGL2 .+/.test(line) && !/swiftshader|llvmpipe|software/i.test(line)),
  "physical renderer evidence is missing");
  assert.notDeepEqual(canvas.before.sha256, canvas.after.sha256);
  const { half, quarter, unchanged } = witness;
  // The four numeric values in checkPixels are grayscale levels, one per fitted pixel.
  const grayCanvas = levels => levels.flatMap(level => [level, level, level, 255]);
  assert.deepEqual(half.pixels, grayCanvas([0, 128, 255, 255]));
  assert.deepEqual(quarter.pixels, grayCanvas([0, 64, 255, 255]));
  assert.deepEqual(unchanged, quarter.pixels);
  assert.match(half.serial, /^[1-9]\d*$/);
  assert.equal(quarter.serial, half.serial);
  assert.deepEqual(half.owner, owner);
  assert.deepEqual(quarter.owner, owner);
  assert(positive(half.id) && positive(quarter.id) && half.id < quarter.id);
  assert.match(half.uploads, /^[1-9]\d*$/);
  assert.equal(quarter.uploads, half.uploads);
  assert.match(half.submissions, /^[1-9]\d*$/);
  assert.match(quarter.submissions, /^[1-9]\d*$/);
  assert.equal(BigInt(quarter.submissions), BigInt(half.submissions) + 1n);
}

function verifyRemoteFusion(witness, tier) {
  const { owner, source, remoteStage, provider, devices, canvas } = witness;
  assert.ok(tier === "A" || tier === "B", "remote overlay receipt needs an observed GPU provider");
  verifyOwner(owner);
  assert.deepEqual(provider, { owner, tier }, "renderer does not own this exact remote-overlay pair");
  assert(Array.isArray(devices) && devices.length > 0);
  verifyBitmap(canvas?.before);
  verifyBitmap(canvas?.after);
  assert.equal(canvas.before.hasWhite, true);
  assert.deepEqual(source.owner, owner);
  const study = "2.25.25400", overlay = study + ".2";
  const members = [overlay + ".1", overlay + ".2", overlay + ".3"];
  assert.deepEqual(source.localBase, [study, study + ".1"]);
  assert.deepEqual(source.selected, [study, overlay, members[1]]);
  assert.deepEqual(source.staged, source.selected);
  assert.deepEqual(remoteStage.offsets, [0, 3]);
  assert.equal(remoteStage.requests[0], members[1]);
  assert.deepEqual(remoteStage.requests.slice(1).sort(), members);
  assert.deepEqual(remoteStage.staged,
    members.map((uid, index) => [owner.front.series, index, [study, overlay, uid]]));
  assert.equal(remoteStage.generation, owner.generation);
  assert.deepEqual(remoteStage.back, owner.back);
  assert.deepEqual(remoteStage.front, owner.front);
  assert.equal(remoteStage.preparedSerial, witness.quarter.serial);
  assert.equal(remoteStage.detachedBeforePrepare, true);
  assert.equal(remoteStage.preparesFrontWindow, true);
  assert.deepEqual(remoteStage.initialWindow, { centre: 35, width: 2, invert: 0, function: 0 });
  verifyGpuPaint(witness, tier);
}

export function normalizeFusion(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "fusion invocation failed");
  assert.equal(signal, null);
  assert.deepEqual(before, after, "fusion binding changed");
  const { invocation } = before;
  assert([localInvocation, remoteInvocation].includes(invocation));
  assert.equal(before.script, script);
  assert.match(before.tree, /^[a-f0-9]{40}$/);
  assert.match(before.runId, nonce);
  for (const field of ["binarySha256", "scriptSha256", "servedAssetsSha256", "acquisitionDigest", "artifactDigest"]) {
    assert.match(before[field], identity);
  }
  const packets = stdout.split(/\r?\n/).filter(line => line.startsWith(receiptPrefix));
  assert.equal(packets.length, 1, "missing or duplicate fusion publication");
  const receipt = JSON.parse(packets[0].slice(receiptPrefix.length));
  for (const field of ["invocation", "runId", "binarySha256", "servedAssetsSha256"]) assert.equal(receipt[field], before[field]);
  const { tier } = before;
  if (Object.hasOwn(receipt, "arm")) assert.equal(receipt.arm, tier, "fusion packet arm differs from its provider proof");
  const remote = invocation === remoteInvocation;
  const base = { invocation, tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
    source: remote ? "dicomweb" : "local", tier, provider: providers[tier], visible: true, enabled: true, settled: true };
  const report = rows => tier === "B"
    ? { binding: before, viewerEvidence: [], scopedObservations: rows.map(row => ({
      ...row, forced: true, outcome: "forced-physical-observed",
      reason: "WebGPU disabled for the explicit physical WebGL2 control",
    })) }
    : { binding: before, viewerEvidence: rows, scopedObservations: [] };
  if (remote) {
    verifyAction(receipt.overlay, remoteFusionControl);
    assert(!Object.hasOwn(receipt, "opacity"));
    verifyRemoteFusion(receipt.witness, tier);
    return report([{ ...base, workflow: "fusion-dicomweb-overlay",
      case: "dicomweb-overlay-on-local-base", control: remoteFusionControl, outcome: "observed", forced: false }]);
  }
  verifyAction(receipt.overlay, fusionOverlayControl);
  verifyFusionWitness(receipt.witness, tier);
  const overlay = { ...base, workflow: "fusion-local-local", case: "local-two-cell-fusion",
    control: fusionOverlayControl };
  if (tier === "C") {
    assert(!Object.hasOwn(receipt, "opacity"));
    return { binding: before, viewerEvidence: [{
      ...overlay, outcome: "refused", refusal: "tier-c-unavailable", forced: true,
    }], scopedObservations: [] };
  }
  verifyAction(receipt.opacity, fusionOpacityControl);
  return report([
    { ...overlay, outcome: "observed", forced: false },
    { ...base, workflow: "fusion-presentation-controls", case: "local-fusion-opacity-published",
      control: fusionOpacityControl, outcome: "observed", forced: false },
  ]);
}

export function normalizeConfiguredFusion(stdout, context) {
  const { before, after } = context;
  assert.deepEqual(after, before, "configured fusion source or artifact binding changed");
  assert.equal(before.invocation, localInvocation);
  if (before.tier !== "A") return normalizeFusion(stdout, context);

  const packets = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix));
  const arms = packets.map(line => JSON.parse(line.slice(receiptPrefix.length)).arm);
  assert.deepEqual(arms, ["A", "C"], "configured Tier A Fusion needs both its ordinary arm and the separate forced CPU refusal");
  const joined = { binding: before, viewerEvidence: [], scopedObservations: [] };
  for (const [index, tier] of arms.entries()) {
    const binding = { ...before, tier };
    const normalized = normalizeFusion(packets[index], { ...context, before: binding, after: binding });
    joined.viewerEvidence.push(...normalized.viewerEvidence);
    joined.scopedObservations.push(...normalized.scopedObservations);
  }
  return joined;
}
