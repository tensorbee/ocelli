import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { normalizeRemoteWaveform, observeRemoteWaveformAssets, remoteAdmission } from "./remote-waveform-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const clone = value => JSON.parse(JSON.stringify(value));
const invocation = "remote-waveform/dpr-1";
const before = { invocation, script: "examples/folder-viewer/tests/browser/remote-waveform.mjs", dpr: 1,
  tree: "a".repeat(40), runId: "b".repeat(32), artifactDigest: "c".repeat(64), acquisitionDigest: "d".repeat(64),
  scriptSha256: "e".repeat(64), binarySha256: "f".repeat(64), servedAssetsSha256: "1".repeat(64), waveformAssetsSha256: "2".repeat(64) };
const identity = suffix => ["2.25.265001", "2.25.265002", "2.25.26500" + suffix];
const extent = [668, 575];
const owner = (suffix, render, intent) => ({ identity: identity(suffix), sourceKind: 1, cell: 0, spawn: 0, pairCurrent: true,
  render, decode: render, intent, frame: 0, published: true, extent, dpr: 1, toolbarInRemote: true });
const waveform = owner(3, 1, 2), calibration = owner(4, 2, 4);
const ready = owner => ({ kind: "waveform", frame: 0, generation: owner.render, intent: owner.intent,
  decodeGeneration: owner.decode, deviceWidth: extent[0], deviceHeight: extent[1], metadata: { parseCount: 1,
    channels: ["I", "II", "III"].map(label => ({ label, unit: "mV", status: null })) } });
const ack = (owner, id, kind, more = {}) => ({ kind, ok: true, drawn: true, generation: owner.render,
  intent: owner.intent, frame: 0, id, ...more });
const control = selector => ({ selector, visible: true, enabled: true });
const bodyType = 'multipart/related; type="application/dicom"; boundary="synthetic"';
const packet = { invocation, runId: before.runId, binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256,
  waveformAssetsSha256: before.waveformAssetsSha256,
  witness: {
    trace: {
      control: control("#remote-display"), owner: waveform, ready: ready(waveform),
      ack: ack(waveform, 8, "ecg-view", { caliper: null }),
      lanes: Array.from({ length: 3 }, () => ({ trace: true, label: true, background: true })),
      restored: { record: true, view: true, viewText: true, load: true, pixels: true, remoteGone: true },
      resize: { changed: ack(waveform, 32, "resize", { deviceWidth: 528, deviceHeight: 441 }),
        returned: ack(waveform, 36, "resize", { deviceWidth: 668, deviceHeight: 575 }), unchangedAcks: 0 },
    },
    caliper: {
      control: control('#ecg-controls button:text-is("Caliper")'), ownerBefore: calibration, owner: calibration, ready: ready(calibration),
      ack: ack(calibration, 56, "ecg-view", { caliper: { channel: 0, deltaSeconds: 1, deltaValue: 2, unit: "mV" } }),
      output: { visible: true, text: "I: 1 s, 2 mV", pressed: "true" },
    },
    admissions: [3, 4].map(suffix => ({ path: "/dicweb/instance", method: "POST", status: 200, type: bodyType, identity: identity(suffix) })),
    upstream: [3, 4].map(suffix => ({ method: "GET",
      path: "/dicom-web/studies/2.25.265001/series/2.25.265002/instances/2.25.26500" + suffix })),
  },
};
const direct = { before, after: clone(before), status: 0, signal: null };
const line = row => receiptPrefix + JSON.stringify(row);
const run = (row = packet, state = direct) => normalizeRemoteWaveform(line(row), state);

test("DPR1 binds two separate exact DICOMweb actions without assigning a hardware tier", () => {
  const { viewerEvidence } = run();
  assert.deepEqual(viewerEvidence.map(row => [row.workflow, row.source, row.control, row.providerScope]), [
    ["ecg-remote", "dicomweb", "#remote-display", "waveform-ui"],
    ["ecg-readout-caliper", "dicomweb", '#ecg-controls button:text-is("Caliper")', "waveform-ui"],
  ]);
  assert(viewerEvidence.every(row => !Object.hasOwn(row, "tier") && !Object.hasOwn(row, "provider")));
});

test("rejects stale owner or pixels, missing physical trace, or a nominal caliper string without the owning ACK", () => {
  for (const [change, want] of [
    [row => { row.witness.trace.owner.identity = identity(4); }, /wrong published DICOMweb source/u],
    [row => { row.witness.trace.lanes[1].trace = false; }, /deep-equal/u],
    [row => { row.witness.trace.restored.pixels = false; }, /deep-equal/u],
    [row => { row.witness.caliper.ownerBefore.intent = 9; }, /changed the waveform owner/u],
    [row => { row.witness.caliper.ack.intent = 9; }, /stale or unowned waveform draw/u],
    [row => { row.witness.caliper.ack.caliper.channel = 2; }, /deep-equal/u],
    [row => { row.witness.caliper.output.visible = false; }, /deep-equal/u],
    [row => { row.witness.admissions[1].status = 404; }, /native staged waveform identity differs/u],
    [row => { row.witness.upstream.pop(); }, /actual WADO retrieval/u],
    [row => { row.provider = "cpu"; }, /falsy/u],
  ]) {
    const row = clone(packet);
    change(row);
    assert.throws(() => run(row), want);
  }
  assert.throws(() => run(packet, { ...direct, status: 1 }), /did not pass directly/u);
  assert.throws(() => run(packet, { ...direct, before: { ...before, dpr: 2 }, after: { ...before, dpr: 2 } }), /deep-equal/u);
});

test("accepts the exact first cohort zero with wire-valid intent and refuses unknown or stale fields", () => {
  const zeroIntent = clone(packet);
  zeroIntent.witness.trace.owner.intent = 0;
  for (const reply of [zeroIntent.witness.trace.ready, zeroIntent.witness.trace.ack,
    zeroIntent.witness.trace.resize.changed, zeroIntent.witness.trace.resize.returned]) reply.intent = 0;
  assert.equal(run(zeroIntent).viewerEvidence.length, 2);

  for (const [field, value, role] of [
    ["spawn", 1, "trace"], ["spawn", -1, "trace"], ["spawn", "0", "trace"], ["spawn", 1, "caliper"],
    ["render", 0, "trace"], ["decode", null, "trace"], ["intent", -1, "trace"],
    ["intent", Number.MAX_SAFE_INTEGER, "trace"], ["extent", [1, 0x100000000], "trace"],
    ["extent", [668, 575, 17], "trace"], ["pairCurrent", false, "caliper"],
  ]) {
    const row = clone(packet);
    row.witness[role].owner[field] = value;
    assert.throws(() => run(row), error => {
      assert.match(error.message, /^invalid dicomweb-ecg-(three-lane-chart|native-caliper) owner envelope/u);
      const diagnostic = JSON.parse(error.message.slice(error.message.indexOf("{")));
      assert.deepEqual(Object.keys(diagnostic), ["spawn", "render", "decode", "intent", "extent", "pairCurrent"]);
      assert(error.message.length < 220);
      return true;
    });
  }
});

test("admits only the same-origin native POST metadata", () => {
  const response = (url, method) => ({
    url: () => url, status: () => 200, request: () => ({ method: () => method,
      headers: () => ({ "content-type": bodyType, "x-wado-study-instance-uid": "2.25.265001",
        "x-wado-series-instance-uid": "2.25.265002", "x-wado-sop-instance-uid": "2.25.265003" }) }),
  });
  const viewer = "http://localhost:8123/";
  assert.deepEqual(remoteAdmission(response(viewer + "dicweb/instance", "POST"), viewer), packet.witness.admissions[0]);
  assert.equal(remoteAdmission(response("http://localhost:8124/dicweb/instance", "POST"), viewer), null);
  assert.equal(remoteAdmission(response(viewer + "dicweb/instance", "GET"), viewer), null);
});

test("locks painter, waveform glue and WASM separately and rejects a wrong or missing original asset", async () => {
  const routes = ["/lib/ocelli-core/waveform.js", "/lib/ocelli-wasm-waveform/ocelli_wasm.js", "/lib/ocelli-wasm-waveform/ocelli_wasm_bg.wasm"];
  const assets = Object.fromEntries(routes.map(route => [route, createHash("sha256").update(route).digest("hex")]));
  const requested = [];
  const request = async url => {
    requested.push(url.pathname);
    return { ok: true, url: url.href, arrayBuffer: async () => Buffer.from(url.pathname) };
  };
  assert.match(await observeRemoteWaveformAssets("http://localhost:8123/", assets, request), /^[a-f0-9]{64}$/u);
  assert.deepEqual(requested, routes);
  await assert.rejects(observeRemoteWaveformAssets("http://localhost:8123/",
    { ...assets, [routes[2]]: "0".repeat(64) }, request), /asset differs/u);
  delete assets[routes[1]];
  await assert.rejects(observeRemoteWaveformAssets("http://localhost:8123/", assets, request), /deep-equal/u);
});
