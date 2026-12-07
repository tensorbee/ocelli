/* global remoteOwnerAt, remotePairs, self */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const remoteWorkerReleaseCase = Object.freeze({
  workflow: "remote-worker-release", invocation: "worker/default",
  script: "examples/folder-viewer/tests/browser/worker.mjs", case: "dicomweb-cpu-retire-matched-worker-owners",
  source: "dicomweb", control: "#remote-local", tier: "C",
});

const identity = ["2.25.203001", "2.25.203002", "2.25.203003"];
const sides = ["decode", "render"];
const digest = /^[a-f0-9]{64}$/u;
const nonce = /^[a-f0-9]{32}$/u;
const positive = value => Number.isSafeInteger(value) && value > 0;
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const markers = [
  "AC34: the wrapper's box is non-zero after a fault, over the fault state",
  "AC6: the handback is byte-identical, the key image survives, cache.released is the render session's counted release, and the remote surface is gone",
  "S1: a refused release does not count",
];
const standingDigest = hash(markers.join("\n"));

export function verifyRemoteWorkerRelease(witness) {
  assert.deepEqual(witness.control, { selector: remoteWorkerReleaseCase.control, visible: true, enabled: true },
    "missing visible DICOMweb Show local release action");
  const { owner, physical, counters, requests, responses, releaseCount, after } = witness;
  assert.deepEqual([owner.identity, owner.cell, owner.kind, owner.frame], [identity, 0, 0, 0]);
  assert(Number.isSafeInteger(owner.spawn) && owner.spawn >= 0);
  assert([owner.decode, owner.render, owner.revision, owner.width, owner.height].every(positive));
  assert.deepEqual(physical, [0, 64, 128, 255], "remote CPU canvas did not publish the selected fixture");
  assert.deepEqual(counters, { adapterRequests: 0, webglContextAttempts: 0 });
  assert.deepEqual(requests.map(item => item.side).sort(), sides, "expected one release on each exact worker");
  assert.deepEqual(responses.map(item => item.side).sort(), sides, "expected two matched worker acknowledgements");
  assert.equal(new Set(requests.map(item => item.id)).size, sides.length);
  for (const request of requests) {
    assert(positive(request.id) && request.id % 2 === 0);
    assert.equal(request.generation, owner[request.side], "release request did not own the observed generation");
    const response = responses.find(item => item.side === request.side);
    assert.deepEqual(response, {
      ...request, kind: "status", ok: true, staged: false, poisoned: false, publication: false,
      ...(request.side === "decode" ? { released: true } : { bound: true }),
    }, "acknowledgement did not retire the exact worker source");
  }
  assert(Number.isSafeInteger(releaseCount.before) && releaseCount.before >= 0 &&
    Number.isSafeInteger(releaseCount.after) && releaseCount.after === releaseCount.before + 1,
  "the render session did not release exactly one resident surface");
  assert.deepEqual(after, { absent: true, disconnected: true, cancelled: true, idlePair: true, drained: true },
    "the released owner or surface survived the cut");
}

export async function createRemoteWorkerReleaseReceipt({ runId, viewerUrl, binary, assets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const binarySha256 = hash(await readFile(binary));
  let witness;
  return {
    async reach(page, renderWorker, physical) {
      assert(!witness);
      const control = await observeImagesControl(page, viewerUrl, page, remoteWorkerReleaseCase.control);
      const owner = await page.evaluate(sides => {
        const vp = activeViewport(), owner = remoteOwnerAt(vp), pair = owner && remotePairs.get(owner.spawn);
        const stamp = owner?.captureStamp;
        const canvas = pair?.canvas;
        if (!stamp || !canvas || owner.cancelled || owner.frameFailed || pair.dead ||
            pair.owner !== owner || owner.vp !== vp || pair.decodeGeneration !== owner.decodeGeneration ||
            pair.renderGeneration !== owner.renderGeneration || pair.renderIntent !== owner.intent ||
            stamp.intent !== owner.intent || stamp.generation !== owner.renderGeneration || stamp.frame !== owner.publishedFrame ||
            !vp.remoteDisplayed || vp.dom.remoteWrap.hidden || vp.dom.remoteWrap.firstElementChild !== canvas ||
            !canvas.checkVisibility() || canvas.width !== stamp.width || canvas.height !== stamp.height) return null;
        const requests = [], responses = [];
        const cleanups = sides.map(side => {
          const worker = pair[side], original = worker.postMessage;
          const own = Object.hasOwn(worker, "postMessage");
          const tap = function (...args) {
            const result = Reflect.apply(original, this, args);
            const message = args[0];
            if (message?.kind === "release") requests.push({ side, id: message.id, generation: message.generation });
            return result;
          };
          const reply = ({ data }) => {
            if (!requests.some(item => item.side === side && item.id === data?.id)) return;
            responses.push({ side, id: data.id, generation: data.generation, kind: data.kind, ok: data.ok,
              staged: data.staged, poisoned: data.poisoned,
              publication: ["published", "captureFrame", "frames"].some(key => Object.hasOwn(data, key)),
              ...(side === "decode" ? { released: data.released } : { bound: data.bound }) });
          };
          worker.addEventListener("message", reply);
          worker.postMessage = tap;
          return () => {
            worker.removeEventListener("message", reply);
            if (worker.postMessage !== tap) return;
            if (own) worker.postMessage = original;
            else delete worker.postMessage;
          };
        });
        window.__f262Release = { vp, owner, pair, canvas, requests, responses, cleanups };
        return { identity: [owner.identity.studyUid, owner.identity.seriesUid, owner.identity.instanceUid],
          cell: vp.cell, kind: owner.sourceKind, frame: owner.publishedFrame, spawn: pair.spawn,
          decode: owner.decodeGeneration, render: owner.renderGeneration, revision: stamp.revision,
          width: canvas.width, height: canvas.height };
      }, sides);
      assert(owner, "no exact visible remote owner before Show local");
      const workers = page.workers().filter(worker => worker.url() === new URL("/render-worker.js", viewerUrl).href);
      assert(workers.length === 1 && workers[0] === renderWorker,
        "the native render counter must come from the only live render worker");
      const { counters, count } = await renderWorker.evaluate(() =>
        ({ counters: self.__ocelliWorkerCounters(), count: self.__ocelliReleaseCount() }));
      witness = { control, owner, physical, counters, releaseCount: { before: count } };
    },
    async complete(page, renderWorker) {
      const acks = await page.waitForFunction(() => window.__f262Release.responses.length >= 2, null, { timeout: 20000 });
      await acks.dispose();
      const { requests, responses, after } = await page.evaluate(() => {
        const { vp, owner, pair, canvas, requests, responses, cleanups } = window.__f262Release;
        const after = { absent: !remoteOwnerAt(vp) && !vp.remoteDisplayed && vp.dom.remoteWrap.hidden &&
          vp.dom.remoteWrap.childElementCount === 0, disconnected: !canvas.isConnected, cancelled: owner.cancelled === true,
          idlePair: remotePairs.get(pair.spawn) === pair && !pair.dead && pair.owner === null,
          drained: requests.every(request => !pair.pending.has(request.id)) };
        cleanups.forEach(cleanup => cleanup());
        delete window.__f262Release;
        return { requests, responses, after };
      });
      Object.assign(witness, { requests, responses, after });
      witness.releaseCount.after = await renderWorker.evaluate(() => self.__ocelliReleaseCount());
      verifyRemoteWorkerRelease(witness);
    },
    async finish() {
      verifyRemoteWorkerRelease(witness);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      assert.equal(hash(await readFile(binary)), binarySha256);
      const { invocation, case: name } = remoteWorkerReleaseCase;
      console.log(receiptPrefix + JSON.stringify({ invocation, name, runId, servedAssetsSha256, binarySha256,
        fullSummarySha256: standingDigest, witness }));
    },
  };
}

export function normalizeRemoteWorkerRelease(stdout, { before, after, status, signal }) {
  assert.deepEqual([status, signal], [0, null]);
  assert.deepEqual(after, before, "worker release binding changed");
  const { workflow, invocation, script, case: name, source, tier, control } = remoteWorkerReleaseCase;
  assert.deepEqual([before.invocation, before.script, before.pilot], [invocation, script, false]);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const lines = stdout.split(/\r?\n/u);
  const packets = lines.filter(line => line.startsWith(receiptPrefix));
  assert.equal(packets.length, 1);
  const record = JSON.parse(packets[0].slice(receiptPrefix.length));
  assert.deepEqual([record.invocation, record.name, record.fullSummarySha256], [invocation, name, standingDigest]);
  for (const key of ["runId", "binarySha256", "servedAssetsSha256"]) assert.equal(record[key], before[key]);
  let previous = -1;
  for (const marker of [...markers, packets[0]]) {
    const index = lines.indexOf(marker);
    assert(index > previous && index === lines.lastIndexOf(marker), "missing unique completed standing worker outcome");
    previous = index;
  }
  verifyRemoteWorkerRelease(record.witness);
  return { binding: before, viewerEvidence: [{ workflow, invocation, case: name, source, tier, control, provider: "cpu",
    tree: before.tree, artifactDigest: before.artifactDigest, exit: status, visible: true, enabled: true, settled: true,
    forced: false, outcome: "observed", acquisitionScope: "full-standing", fullSummarySha256: standingDigest,
    routeWitness: record.witness }], scopedObservations: [] };
}
