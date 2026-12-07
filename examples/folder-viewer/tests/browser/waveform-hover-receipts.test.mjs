/* global structuredClone, TextEncoder */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import test from "node:test";
import { normalizeHover, observeHoverWaveformAssets, verifyHover, waveformAssetDigest } from "./waveform-hover-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const output = { selector: "#ecg-readout", visible: true, owned: true };
const lane = { current: true, file: "skew.dcm", sop: "2.25.2657001", frame: 0, viewport: 0,
  deviceWidth: 600, load: 3, held: "fixture-held-local" };
const remote = { current: true, uids: ["2.25.265001", "2.25.265002", "2.25.265003"], viewport: 0, spawn: 0, pairCurrent: true,
  frame: 0, generation: 2, decodeGeneration: 3, intent: 4, deviceWidth: 1002, deviceHeight: 800 };
const base = (before, selector) => ({ before, after: { ...before }, output,
  control: { selector, visible: true, enabled: true }, reads: { before: { parses: 1 }, after: { parses: 1 } } });
const localWitness = { ...base(lane, ".cell:not([hidden]) canvas.view"), text: "Source fallback: 0.525 s, 0.5 mV" };
const remoteWitness = { ...base(remote, ".cell:not([hidden]) .remote-wrap canvas"), baseline: 8, text: "II: 0.25 s, 0.5 mV",
  post: { id: 10, generation: 2, frame: 0, intent: 4, samePair: true, caliper: null, readout: { x: 250, y: 400 },
    view: { timeStart: 0, timeSpan: 1.002, visible: [true, true, true] } },
  reply: { id: 10, generation: 2, frame: 0, intent: 4, samePair: true, ok: true, drawn: true, caliper: null,
    readout: { channel: 1, timeSeconds: .25, value: .5, unit: "mV" } } };

test("requires the live held Folder owner and exact visible skewed readout", () => {
  verifyHover("waveform-readouts/default", localWitness);
  for (const update of [
    value => { value.after.held = "another-record"; },
    value => { value.text = "Source fallback: 0.523 s, -1.5 mV"; },
    value => { value.output.visible = false; },
    value => { value.reads.after = 2; },
  ]) {
    const trial = structuredClone(localWitness);
    update(trial);
    assert.throws(() => verifyHover("waveform-readouts/default", trial));
  }
});

test("requires fresh worker hover for the accepted DICOMweb owner and calibrated visible point", () => {
  verifyHover("remote-waveform/dpr-1", remoteWitness);
  for (const update of [
    value => { value.baseline = 10; },
    value => { value.reply.intent = 5; },
    value => { value.before.spawn = value.after.spawn = 1; },
    value => { value.before.pairCurrent = value.after.pairCurrent = false; },
    value => { value.post.samePair = false; },
    value => { value.reply.samePair = false; },
    value => { value.post.intent = 5; },
    value => { value.before.intent = value.after.intent = value.post.intent = value.reply.intent = Number.MAX_SAFE_INTEGER; },
    value => { value.reply.caliper = {}; },
    value => { value.reply.readout.value = 500; },
    value => { value.reply.readout.timeSeconds = .252; },
    value => { value.post.readout.y = 1; },
    value => { value.reads.after.parses = 2; },
  ]) {
    const trial = structuredClone(remoteWitness);
    update(trial);
    assert.throws(() => verifyHover("remote-waveform/dpr-1", trial));
  }
});

test("normalization preserves hover-only waveform scope and rejects a renderer claim or wrong source", () => {
  const invocation = "remote-waveform/dpr-1";
  const sha = "f".repeat(64);
  const before = { invocation, script: "examples/folder-viewer/tests/browser/remote-waveform.mjs",
    runId: "1".repeat(32), waveformAssetsSha256: sha, servedAssetsSha256: sha, binarySha256: sha,
    scriptSha256: sha, artifactDigest: sha, tree: "c".repeat(40) };
  const packet = { ...before, name: "dicomweb-calibrated-hover", witness: remoteWitness };
  const run = value => normalizeHover(receiptPrefix + JSON.stringify(value), { before, after: before, status: 0, signal: null });
  const result = run(packet);
  assert.deepEqual(result.scopedObservations, []);
  const [row] = result.viewerEvidence;
  assert.equal(row.evidenceScope, "hover-only");
  assert.equal(row.source, "dicomweb");
  assert(!Object.hasOwn(row, "tier") && !Object.hasOwn(row, "provider"));
  assert.throws(() => run({ ...packet, tier: "C" }));
  assert.throws(() => run({ ...packet, witness: localWitness }));
});

test("binds all three same-origin waveform assets in canonical route order", async () => {
  const paths = ["/lib/ocelli-core/waveform.js", "/lib/ocelli-wasm-waveform/ocelli_wasm.js",
    "/lib/ocelli-wasm-waveform/ocelli_wasm_bg.wasm"];
  const hash = bytes => createHash("sha256").update(bytes).digest("hex");
  const origin = "http://127.0.0.1:4567";
  const pins = Object.fromEntries(paths.map(path => [path, hash(path)]));
  const seen = [];
  const request = async (url, options) => {
    seen.push(url.pathname);
    assert.equal(options.redirect, "error");
    return { ok: true, url: url.href, arrayBuffer: async () => new TextEncoder().encode(url.pathname) };
  };
  assert.equal(await observeHoverWaveformAssets(origin, pins, request), waveformAssetDigest(pins));
  assert.deepEqual(seen, paths);
  const missing = { ...pins };
  delete missing[paths[2]];
  await assert.rejects(observeHoverWaveformAssets(origin, missing, request));
  await assert.rejects(observeHoverWaveformAssets(origin, { ...pins, [paths[1]]: "f".repeat(64) }, request),
    /served waveform asset differs/);
  await assert.rejects(observeHoverWaveformAssets(origin, pins, async url =>
    ({ ...await request(url, { redirect: "error" }), url: "http://127.0.0.1:4568" })), /same-origin/);
});
