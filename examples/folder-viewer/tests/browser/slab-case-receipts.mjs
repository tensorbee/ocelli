/* global cells, residencyHandleOf, requireExport */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const defaultInvocation = "slab/default";
const forcedInvocation = "slab/tier-b";
const script = "examples/folder-viewer/tests/browser/slab.mjs";
const selector = ".mpr-thickness";
const digest = /^[a-f0-9]{64}$/;
const nonce = /^[a-f0-9]{32}$/;
const hash = value => createHash("sha256").update(value).digest("hex");
const positive = value => Number.isSafeInteger(value) && value > 0;
const cases = {
  A: "local-axial-four-blends",
  C: "local-axial-thick-slab-unavailable",
};
const hostedScope = "hosted-cpu";
const hostedCases = { C: cases.C };
const forcedCases = { B: "local-axial-four-blends-forced-webgl2" };

function slabProviderProbe(name) {
  const channel = new globalThis.BroadcastChannel(name);
  channel.onmessage = async ({ data: owner }) => {
    if (owner?.viewport !== 0) return;
    const cell = cells.get(owner.viewport);
    const stillOwned = () => cell?.generation === owner.generation && cells.get(owner.viewport) === cell &&
      residencyHandleOf(owner.series) === owner.residency;
    if (!stillOwned()) return;
    const tier = await requireExport("resolvedTier")();
    if (stillOwned()) channel.postMessage({ owner, tier });
  };
}

export function slabProviderSource(name) {
  return `(\n${slabProviderProbe}\n)(${JSON.stringify(name)});\n`;
}

export function querySlabProvider(page, name, owner) {
  return page.evaluate(({ name, owner }) => new Promise(resolve => {
    const probe = new globalThis.BroadcastChannel(name);
    const finish = value => {
      clearTimeout(timeout);
      probe.close();
      resolve(value);
    };
    const timeout = setTimeout(() => finish(null), 1800);
    probe.onmessage = ({ data }) => finish(data);
    probe.postMessage(owner);
  }), { name, owner });
}

export async function createSlabReceipts({ runId, assets, binary, viewerUrl, forcedWebGl = false, hostedCpu = false }) {
  const invocation = forcedWebGl ? forcedInvocation : defaultInvocation;
  assert(!hostedCpu || invocation === defaultInvocation, "hosted CPU slab requires the default invocation");
  const expected = hostedCpu ? hostedCases : forcedWebGl ? forcedCases : cases;
  assert.match(runId, nonce);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const actions = new Map(), settled = new Map();
  const channel = tier => `f262-slab-${tier}-${runId}`;
  return {
    workerSource(source, tier) {
      assert(Object.hasOwn(expected, tier));
      assert.equal(hash(source), assets["/volume-worker.js"], "served slab worker source drift");
      return slabProviderSource(channel(tier));
    },
    async reach(page, tier) {
      assert(Object.hasOwn(expected, tier) && !actions.has(tier));
      actions.set(tier, await observeImagesControl(page, viewerUrl, page.locator('.cell[data-cell="0"]'), selector));
    },
    provider(page, tier, owner) {
      return querySlabProvider(page, channel(tier), owner);
    },
    settle(tier, witness) {
      assert(actions.has(tier) && !settled.has(tier));
      verifySlabWitness(tier, witness);
      settled.set(tier, witness);
    },
    async finish(print = console.log) {
      assert.equal(settled.size, Object.keys(expected).length, "registered slab invocation must settle its exact cases");
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      const binarySha256 = hash(await readFile(binary));
      for (const [tier, name] of Object.entries(expected)) {
        print(receiptPrefix + JSON.stringify({
          runId, invocation, name, tier, action: actions.get(tier), witness: settled.get(tier),
          binarySha256, servedAssetsSha256, ...(hostedCpu ? { executionScope: hostedScope } : {}),
        }));
      }
    },
  };
}

export function verifySlabWitness(tier, witness, { local = true } = {}) {
  const { owner, provider, devices } = witness;
  assert(owner?.viewport === 0 && positive(owner.generation) && positive(owner.series) && positive(owner.residency));
  assert.deepEqual(provider, { owner, tier }, "slab worker tier did not belong to the exact displayed owner");
  assert(Array.isArray(devices) && devices.length > 0);
  if (tier === "C") {
    const { request, reply, before, after, plane } = witness;
    assert(devices.includes("absent") || devices.some(line => /^adapter \d+ null$/.test(line)));
    assert(!devices.some(line => line.startsWith("device ok") || line.endsWith(" resolved")));
    assert.deepEqual(plane, { local: true, visible: true, mode: "axial", index: 6, thickness: 0, slab: false, gpu: 0 });
    assert.deepEqual(request, { viewport: 0, generation: owner.generation, series: owner.series,
      id: request.id, thickness: 10, blend: 0, index: 6 });
    assert(positive(request.id));
    assert.deepEqual(reply, { id: request.id, viewport: 0, generation: owner.generation, residency: owner.residency,
      name: "tier-c-unavailable", code: 41, ok: false, hasMaximum: false });
    assert.match(before, /^[1-9]\d*x[1-9]\d*:[a-f0-9]+$/);
    assert.equal(after, before, "forced thick-slab refusal did not preserve the held plane");
    return;
  }
  if (tier === "B") {
    assert(devices.includes("WebGPU disabled true"), "no observed WebGPU override");
    assert(devices.some(line => /^WebGL2 .+/.test(line) && !/swiftshader|llvmpipe|software|basic render/i.test(line)),
      "no actual physical WebGL2 renderer");
    assert.deepEqual(witness.forcedBindings, [{ viewport: 0, tier: "B", gpu: 1 }, { viewport: 1, tier: "B", gpu: 1 }],
      "the explicit path did not bind both physical cells");
  } else {
    assert.equal(tier, "A");
    assert(devices.some(line => /^device ok(?: |$)/.test(line)), "no actual WebGPU device");
  }
  assert.equal(witness.frames?.length, 4);
  let previous = 0;
  for (const [blend, sample] of witness.frames.entries()) {
    const { publication, event, bytes, requestId, sampleCount, stepMm, maxThicknessMm } = sample;
    assert.deepEqual(sample.owner, owner);
    assert(positive(requestId) && requestId > previous);
    previous = requestId;
    assert.deepEqual(publication, { local, visible: true, mode: "axial", index: 6, thickness: 10,
      slab: true, blend, gpu: 1, replyId: requestId });
    assert.deepEqual(event, { viewport: 0, residency: owner.residency, mode: 1, index: 6, slabThickness: 10 });
    assert.deepEqual([sampleCount, stepMm, maxThicknessMm], [3, 5, 50]);
    assert.deepEqual(bytes, Array(3).fill([51, 224, 32, 102][blend]), "settled physical slab probe differs");
  }
}

export function normalizeSlab(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "registered slab invocation failed directly");
  assert.equal(signal, null);
  assert.deepEqual(before, after, "slab before/after binding drift");
  const invocation = before.invocation;
  assert(invocation === defaultInvocation || invocation === forcedInvocation, "unknown slab invocation");
  const hostedCpu = before.executionScope === hostedScope;
  assert(!hostedCpu || invocation === defaultInvocation, "hosted CPU slab requires the default invocation");
  const expected = hostedCpu ? hostedCases : invocation === forcedInvocation ? forcedCases : cases;
  assert.equal(before.script, script);
  assert.match(before.runId, nonce);
  assert.match(before.tree, /^[a-f0-9]{40}$/);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const raw = stdout.split(/\r?\n/).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(raw.length, Object.keys(expected).length, "missing or duplicate named slab case");
  const observations = Object.entries(expected).map(([tier, name]) => {
    const hits = raw.filter(row => row.name === name && row.tier === tier);
    assert.equal(hits.length, 1, "incorrect local slab case/tier");
    const [row] = hits;
    for (const key of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) assert.equal(row[key], before[key]);
    assert.equal(Object.hasOwn(row, "executionScope"), hostedCpu, "slab packet scope differs from the recorder");
    if (hostedCpu) assert.equal(row.executionScope, hostedScope, "slab packet scope differs from the recorder");
    assert.deepEqual(row.action, { selector, visible: true, enabled: true });
    verifySlabWitness(tier, row.witness);
    return {
      invocation, workflow: "mpr-thick-slab", case: name, source: "local", tier,
      provider: tier === "A" ? "webgpu" : tier === "B" ? "webgl2" : "cpu",
      control: selector, tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
      visible: true, enabled: true, settled: true, forced: tier !== "A",
      ...(hostedCpu ? { executionScope: hostedScope } : {}),
      ...(tier === "C" ? { outcome: "refused", refusal: "tier-c-unavailable" } : { outcome: "observed" }),
    };
  });
  if (invocation === forcedInvocation) {
    return { binding: { ...before }, viewerEvidence: [], scopedObservations: observations.map(row => ({
      ...row, outcome: "forced-physical-observed", reason: "WebGPU disabled for the explicit physical WebGL2 control",
    })) };
  }
  return { binding: { ...before }, viewerEvidence: observations, scopedObservations: [] };
}
