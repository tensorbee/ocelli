/* global canvasPublication, canvasPublicationSettled, canvasRevision, generation, intent, interpolationPublished, publication, sourceKind */

import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "interpolation/default";
const script = "examples/folder-viewer/tests/browser/interpolation.mjs";
const workflow = "stack-interpolation-nearest-linear";
export const interpolationControl = '.cell[data-cell="0"] viewer-select:has(.interp-select) button[role="combobox"]';
const names = { local: "folder-linear-and-nearest", dicomweb: "dicomweb-linear-frame-publication" };
const nonce = /^[a-f0-9]{32}$/u;
const digest = /^[a-f0-9]{64}$/u;
const positive = value => Number.isSafeInteger(value) && value > 0;
const hash = value => createHash("sha256").update(value).digest("hex");
const gray = value => [value, value, value, 255];

function probePublication() {
  globalThis.__f262InterpolationPublication = address => {
    if (sourceKind !== 0 || !canvasPublication || canvasPublication !== publication ||
        !canvasPublicationSettled || generation !== address.generation || intent !== address.intent ||
        canvasPublication.frame !== address.frame) return null;
    if (address.trial === undefined) {
      if (canvasRevision !== address.revision) return null;
    } else if (canvasRevision <= address.afterRevision || interpolationPublished?.generation !== address.trial ||
        interpolationPublished.mode !== address.mode) return null;
    return { generation, intent, frame: canvasPublication.frame, revision: canvasRevision,
      ...(address.trial === undefined ? {} : { trial: interpolationPublished.generation, mode: interpolationPublished.mode }),
      ...globalThis.__ocelliWorkerCounters() };
  };
}

function verifyLocal(witness) {
  const { before, after, reply, geometry, pixels } = witness;
  const identity = ["f246-a1.dcm", "2.25.246101", "2.25.246101", 0, 0];
  for (const owner of [before, after]) {
    assert.deepEqual(owner.identity, identity);
    assert.equal(owner.route, "folder-native-canvas-2d");
    assert.equal(owner.held, before.held);
    assert.equal(owner.load, before.load);
  }
  assert.match(before.held, /^\S{1,100}$/u);
  assert.ok(positive(before.load) && positive(before.paint) && after.paint > before.paint);
  assert.deepEqual([before.mode, after.mode], [0, 1]);
  assert.deepEqual(reply, { held: before.held, frame: "0", mode: "1", status: 200,
    target: geometry.target.map(String), source: ["32", "32"] });
  assert.ok(geometry.target.length === 2 && geometry.target.every(positive));
  assert.deepEqual(geometry.nearest, [32, 32]);
  assert.deepEqual(geometry.linear, geometry.target);
  assert.notDeepEqual(geometry.target, geometry.nearest);
  assert.deepEqual(pixels.nearest, [241, 253, 202, 85].map(gray));
  assert.deepEqual(pixels.linear, pixels.derived);
  assert.equal(pixels.linear.length, 4);
  assert.ok(new Set(pixels.linear.map(pixel => pixel[0])).size >= 3);
  assert.ok(pixels.linear.every(pixel => pixel.length === 4 && Number.isInteger(pixel[0]) &&
    pixel[0] >= 0 && pixel[0] <= 255 && pixel.every((byte, index) => byte === gray(pixel[0])[index])));
  assert.notDeepEqual(pixels.linear, pixels.nearest);
  assert.ok(pixels.peerUnchanged);
}

function rgbaRamp(pixels, low, high, increasing) {
  assert.equal(pixels.length, 7);
  const values = pixels.map(pixel => {
    assert.deepEqual(pixel, gray(pixel[0]));
    assert.ok(Number.isInteger(pixel[0]) && pixel[0] > low && pixel[0] < high);
    return pixel[0];
  });
  assert(new Set(values).size >= 3);
  assert.ok(values.slice(1).every((value, index) => increasing ? value >= values[index] : value <= values[index]));
}

function cpuPublication(owner, observed) {
  return Boolean(observed && owner.stamp) && owner.frame === owner.stamp.frame &&
    owner.generation === owner.stamp.generation && owner.intent === owner.stamp.intent &&
    observed.generation === owner.stamp.generation && observed.intent === owner.stamp.intent &&
    observed.frame === owner.stamp.frame && observed.revision === owner.stamp.revision &&
    positive(observed.revision) && observed.adapterRequests === 0 && observed.webglContextAttempts === 0;
}

function verifyRemote(witness) {
  const { nearest, linear, next, trials, pixels, renderer } = witness;
  for (const owner of [nearest, linear, next]) {
    assert.equal(owner.route, "dicomweb-render-canvas");
    assert.equal(owner.viewport, 0);
    assert.deepEqual(owner.identity, ["2.25.202001", "2.25.202002", "2.25.202005"]);
    assert.ok(positive(owner.generation) && positive(owner.intent));
    assert.equal(owner.generation, nearest.generation);
  }
  assert.deepEqual([nearest.frame, linear.frame, next.frame], [0, 0, 1]);
  assert.deepEqual([nearest.mode, linear.mode, next.mode], [0, 1, 1]);
  assert.deepEqual(trials, [{ generation: 1, interpolation: 1 }, { generation: 2, interpolation: 1 }]);
  const { first, second, nearestSum, linearSum, repeatedSum } = pixels;
  assert(Number.isSafeInteger(nearestSum.sum) && Number.isSafeInteger(linearSum.sum));
  assert.ok([nearestSum.width, nearestSum.height].every(positive));
  assert.equal(linearSum.width, nearestSum.width);
  assert.equal(linearSum.height, nearestSum.height);
  assert.notEqual(linearSum.sum, nearestSum.sum);
  assert.deepEqual(repeatedSum, linearSum);
  rgbaRamp(first, 0, 128, true);
  rgbaRamp(second, 191, 255, false);
  const settled = renderer?.linear;
  const ownsLinear = nearest.stamp && settled && settled.trial === trials[0].generation &&
    settled.mode === linear.mode && settled.generation === linear.generation && settled.intent === linear.intent &&
    settled.frame === linear.frame && positive(settled.revision) && settled.revision > nearest.stamp.revision &&
    settled.adapterRequests === 0 && settled.webglContextAttempts === 0;
  return Boolean(ownsLinear && cpuPublication(next, renderer.next) && next.stamp.revision > settled.revision);
}

export function createInterpolationObserver({ runId, binary, assets }) {
  assert.match(runId, nonce);
  const observed = new Map();
  return {
    workerSource(source) {
      assert.equal(hash(source), assets["/render-worker.js"]);
      return source + `\n;(${probePublication.toString()})();\n`;
    },
    async bind(viewerUrl, source) {
      const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
      assert(!observed.has(source));
      const item = {};
      observed.set(source, item);
      return {
        async reach(page) {
          assert(!item.control);
          item.control = await observeImagesControl(page, viewerUrl, page, interpolationControl);
        },
        async settle(witness) {
          assert(item.control && !item.witness);
          if (source === "local") verifyLocal(witness);
          else verifyRemote(witness);
          assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
          Object.assign(item, { witness, servedAssetsSha256 });
        },
      };
    },
    async finish(print = console.log) {
      const binarySha256 = hash(await readFile(binary));
      for (const [source, name] of Object.entries(names)) {
        const entry = observed.get(source);
        assert(entry?.witness, "both standing interpolation routes must settle");
        print(receiptPrefix + JSON.stringify({ invocation, runId, name, binarySha256, ...entry }));
      }
    },
  };
}

export function normalizeInterpolation(stdout, { before, after, status, signal }) {
  assert.equal(status, 0);
  assert.equal(signal, null);
  assert.deepEqual(after, before);
  assert.equal(before.invocation, invocation);
  assert.equal(before.script, script);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, nonce);
  for (const field of ["binarySha256", "servedAssetsSha256", "scriptSha256", "artifactDigest", "acquisitionDigest"]) {
    assert.match(before[field], digest);
  }
  const packets = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(packets.length, 2);
  const viewerEvidence = [], scopedObservations = [];
  for (const [source, name] of Object.entries(names)) {
    const candidates = packets.filter(item => item.name === name);
    assert.equal(candidates.length, 1);
    const [packet] = candidates;
    for (const field of ["invocation", "runId", "binarySha256", "servedAssetsSha256"]) assert.equal(packet[field], before[field]);
    assert.deepEqual(packet.control, { selector: interpolationControl, visible: true, enabled: true });
    const row = { workflow, invocation, case: name, source, control: interpolationControl,
      tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
      visible: true, enabled: true, settled: true, forced: false, outcome: "observed" };
    if (source === "local") {
      verifyLocal(packet.witness);
      viewerEvidence.push({ ...row, tier: "C", provider: "cpu" });
    } else if (verifyRemote(packet.witness)) {
      viewerEvidence.push({ ...row, tier: "C", provider: "cpu" });
    } else {
      scopedObservations.push({ ...row, routeWitness: packet.witness,
        reason: "The DICOMweb canvas was observed without an exact addressed CPU publication." });
    }
  }
  return { binding: before, viewerEvidence, scopedObservations };
}
