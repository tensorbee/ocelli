/* global remoteOwner, remotePairs */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "remote-waveform/dpr-1";
const script = "examples/folder-viewer/tests/browser/remote-waveform.mjs";
const routes = ["/lib/ocelli-core/waveform.js", "/lib/ocelli-wasm-waveform/ocelli_wasm.js",
  "/lib/ocelli-wasm-waveform/ocelli_wasm_bg.wasm"];
const study = "2.25.265001";
const series = "2.25.265002";
const channelShape = ["I", "II", "III"].map(label => ({ label, unit: "mV", status: null }));
export const remoteWaveformCases = Object.freeze({
  display: { workflow: "ecg-remote", invocation, script, source: "dicomweb",
    case: "dicomweb-ecg-three-lane-chart", control: "#remote-display", sop: "2.25.265003" },
  caliper: { workflow: "ecg-readout-caliper", invocation, script, source: "dicomweb", evidenceScope: "caliper-only",
    case: "dicomweb-ecg-native-caliper", control: '#ecg-controls button:text-is("Caliper")', sop: "2.25.265004" },
});
const digest = /^[a-f0-9]{64}$/u;
const nonce = /^[a-f0-9]{32}$/u;
const hash = data => createHash("sha256").update(data).digest("hex");
const positive = value => Number.isSafeInteger(value) && value > 0;
const wireDimension = value => positive(value) && value <= 0xffffffff;
const wireIntent = value => Number.isSafeInteger(value) && value >= 0 && value <= (Number.MAX_SAFE_INTEGER - 1) / 2;
// Include only bounded numeric/boolean diagnostics. The source identity has
// its own exact check and does not belong in an owner-envelope refusal.
const numberOrType = value => typeof value === "number" && Number.isFinite(value) ? value :
  value == null ? null : typeof value;
const ownerDiagnostic = owner => JSON.stringify({
  spawn: numberOrType(owner?.spawn), render: numberOrType(owner?.render), decode: numberOrType(owner?.decode),
  intent: numberOrType(owner?.intent),
  extent: Array.isArray(owner?.extent) ? owner.extent.slice(0, 2).map(numberOrType) : null,
  pairCurrent: owner?.pairCurrent === true,
});

export function waveformAssetDigest(entries) {
  assert.deepEqual(Object.keys(entries).sort(), routes);
  for (const sha of Object.values(entries)) assert.match(sha, digest);
  return hash(JSON.stringify(routes.map(route => [route, entries[route]])));
}

export async function observeRemoteWaveformAssets(viewerUrl, entries, request = fetch) {
  const sha = waveformAssetDigest(entries);
  for (const route of routes) {
    const url = new URL(route, viewerUrl);
    const response = await request(url, { redirect: "error" });
    assert(response.ok && response.url === url.href, "expected same-origin waveform asset " + route);
    assert.equal(hash(await response.arrayBuffer().then(bytes => new Uint8Array(bytes))), entries[route],
      "served waveform asset differs: " + route);
  }
  return sha;
}

export function remoteAdmission(response, viewerUrl) {
  const url = new URL(response.url());
  const request = response.request();
  if (url.origin !== new URL(viewerUrl).origin || url.pathname !== "/dicweb/instance" || request.method() !== "POST") return null;
  const headers = request.headers();
  return { path: url.pathname, method: request.method(), status: response.status(), type: headers["content-type"],
    identity: [headers["x-wado-study-instance-uid"], headers["x-wado-series-instance-uid"], headers["x-wado-sop-instance-uid"]] };
}

export function captureRemoteWaveformOwner(page) {
  return page.evaluate(() => {
    const owner = remoteOwner, vp = owner?.vp, pair = owner && remotePairs.get(owner.spawn), canvas = pair?.canvas;
    if (!canvas || !vp.remoteDisplayed || owner.frameFailed || vp.dom.remoteWrap.firstElementChild !== canvas ||
        vp.dom.remoteWrap.hidden || !canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return null;
    return {
      identity: [owner.identity.studyUid, owner.identity.seriesUid, owner.identity.instanceUid],
      sourceKind: owner.sourceKind, cell: vp.cell, spawn: owner.spawn, render: owner.renderGeneration,
      decode: owner.decodeGeneration, intent: owner.intent, frame: owner.publishedFrame,
      published: owner.waveformPublished, extent: [canvas.width, canvas.height], dpr: window.devicePixelRatio,
      pairCurrent: vp === activeViewport() && !pair.dead && pair.owner === owner && pair.spawn === owner.spawn &&
        pair.renderGeneration === owner.renderGeneration && pair.decodeGeneration === owner.decodeGeneration &&
        pair.renderIntent === owner.intent,
      toolbarInRemote: Boolean(document.getElementById("ecg-controls")?.closest("#remote")),
    };
  });
}

function checkOwner(owner, expected, spawn) {
  assert(owner?.spawn === spawn && owner.pairCurrent === true && positive(owner.render) && positive(owner.decode) &&
    wireIntent(owner.intent) && Array.isArray(owner.extent) && owner.extent.length === 2 &&
    owner.extent.every(wireDimension), `invalid ${expected.case} owner envelope ${ownerDiagnostic(owner)}`);
  assert.deepEqual(owner.identity, [study, series, expected.sop], "wrong published DICOMweb source");
  assert.deepEqual([owner.sourceKind, owner.cell, owner.frame, owner.published, owner.dpr, owner.toolbarInRemote],
    [1, 0, 0, true, 1, true], "missing owned remote waveform canvas and controls");
}

function checkAck(ack, owner, kind) {
  assert.deepEqual([ack.kind, ack.ok, ack.drawn, ack.generation, ack.intent, ack.frame],
    [kind, true, true, owner.render, owner.intent, owner.frame], "stale or unowned waveform draw");
  assert(positive(ack.id));
}

export function verifyRemoteWaveform(witness) {
  const { trace, caliper, admissions, upstream } = witness;
  for (const [role, entry] of Object.entries({ display: trace, caliper })) {
    const expected = remoteWaveformCases[role];
    assert.deepEqual(entry.control, { selector: expected.control, visible: true, enabled: true });
    // The fresh page assigns spawn 0 to its first Display, and Show local
    // returns that same clean pair for the subsequent Caliper instance.
    checkOwner(entry.owner, expected, role === "display" ? 0 : trace.owner.spawn);
    const identity = [study, series, expected.sop];
    const queue = admissions.filter(row => row.identity[2] === expected.sop);
    assert.equal(queue.length, 1, "missing distinct native instance admission");
    assert.deepEqual([queue[0].path, queue[0].method, queue[0].status, queue[0].identity],
      ["/dicweb/instance", "POST", 200, identity], "native staged waveform identity differs");
    assert.match(queue[0].type, /^multipart\/related; type="application\/dicom"; boundary=/u);
    assert(upstream.some(row => row.method === "GET" && row.path.split("?")[0] ===
      `/dicom-web/studies/${study}/series/${series}/instances/${expected.sop}`), "missing actual WADO retrieval for the owner");
    assert.deepEqual([entry.ready.kind, entry.ready.frame, entry.ready.generation, entry.ready.decodeGeneration, entry.ready.intent],
      ["waveform", 0, entry.owner.render, entry.owner.decode, entry.owner.intent], "waveform metadata belongs to another owner");
    assert.deepEqual([entry.ready.deviceWidth, entry.ready.deviceHeight], entry.owner.extent);
    assert.equal(entry.ready.metadata.parseCount, 1);
    assert.deepEqual(entry.ready.metadata.channels, channelShape);
    checkAck(entry.ack, entry.owner, "ecg-view");
  }
  assert.deepEqual(trace.lanes, Array.from({ length: 3 }, () => ({ trace: true, label: true, background: true })));
  assert.deepEqual(trace.restored, { record: true, view: true, viewText: true, load: true, pixels: true, remoteGone: true });
  assert.equal(trace.ack.caliper, null);
  checkAck(trace.resize.changed, trace.owner, "resize");
  checkAck(trace.resize.returned, trace.owner, "resize");
  assert.notDeepEqual([trace.resize.changed.deviceWidth, trace.resize.changed.deviceHeight], trace.owner.extent);
  assert.deepEqual([trace.resize.returned.deviceWidth, trace.resize.returned.deviceHeight], trace.owner.extent);
  assert.equal(trace.resize.unchangedAcks, 0);
  assert.deepEqual(caliper.ownerBefore, caliper.owner, "the Caliper gesture changed the waveform owner");
  assert.notEqual(caliper.owner.render, trace.owner.render);
  assert.deepEqual(caliper.ack.caliper, { channel: 0, deltaSeconds: 1, deltaValue: 2, unit: "mV" });
  assert.deepEqual(caliper.output, { visible: true, text: "I: 1 s, 2 mV", pressed: "true" });
}

export async function createRemoteWaveformReceipt({ runId, viewerUrl, binary, assets, waveformAssets }) {
  assert.match(runId, nonce);
  const binarySha256 = hash(await readFile(binary));
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const waveformAssetsSha256 = await observeRemoteWaveformAssets(viewerUrl, waveformAssets);
  return {
    reach(page, role) { return observeImagesControl(page, viewerUrl, page, remoteWaveformCases[role].control); },
    async finish(witness) {
      verifyRemoteWaveform(witness);
      assert.equal(hash(await readFile(binary)), binarySha256);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      assert.equal(await observeRemoteWaveformAssets(viewerUrl, waveformAssets), waveformAssetsSha256);
      console.log(receiptPrefix + JSON.stringify({ invocation, runId, binarySha256, servedAssetsSha256, waveformAssetsSha256, witness }));
    },
  };
}

export function normalizeRemoteWaveform(stdout, { before, after, status, signal }) {
  assert.deepEqual([status, signal], [0, null], "standing remote waveform did not pass directly");
  assert.deepEqual(after, before, "remote waveform binding changed");
  assert.deepEqual([before.invocation, before.script, before.dpr], [invocation, script, 1]);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256", "waveformAssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const records = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(records.length, 1);
  const [row] = records;
  assert(!Object.hasOwn(row, "tier") && !Object.hasOwn(row, "provider"));
  for (const key of ["invocation", "runId", "binarySha256", "servedAssetsSha256", "waveformAssetsSha256"]) assert.equal(row[key], before[key]);
  verifyRemoteWaveform(row.witness);
  return { binding: before, viewerEvidence: Object.values(remoteWaveformCases).map(item => ({
    workflow: item.workflow, invocation, case: item.case, source: item.source, control: item.control, providerScope: "waveform-ui",
    ...(item.evidenceScope ? { evidenceScope: item.evidenceScope } : {}),
    tree: before.tree, artifactDigest: before.artifactDigest, exit: status, visible: true, enabled: true, settled: true,
    forced: false, outcome: "observed", routeWitness: row.witness, waveformAssetsSha256: before.waveformAssetsSha256,
  })), scopedObservations: [] };
}
