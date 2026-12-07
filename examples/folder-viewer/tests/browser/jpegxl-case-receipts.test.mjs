import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { createJpegXlObserver, normalizeJpegXl } from "./jpegxl-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "jpegxl-reconstruction/default";
const before = { invocation, script: "examples/folder-viewer/tests/browser/jpegxl-reconstruction.mjs", tree: "a".repeat(40),
  runId: "b".repeat(32), scriptSha256: "c".repeat(64), artifactDigest: "d".repeat(64), servedAssetsSha256: "e".repeat(64),
  binarySha256: "f".repeat(64) };
const direct = { before, after: { ...before }, status: 0, signal: null };
const controls = Array.from({ length: 4 }, () => ({ selector: "#remote-display", enabled: true, visible: true }));
const order = ["mono50", "mono111", "rgb50", "rgb111", "mono111", "rgb111"];
const fixtures = [
  { name: "mono111", syntax: "1.2.840.10008.1.2.4.111", uid: "synthetic-mono",
    sha256: "f041781eda5fc2625e9850e14b8ff6081b4b50851add5cfce60a7fea75fe9e21", part10Sha256: "1".repeat(64),
    spec: { rows: 288, columns: 512 } },
  { name: "rgb111", syntax: "1.2.840.10008.1.2.4.111", uid: "synthetic-rgb",
    sha256: "cc6fd453a1cb46e20b7720e530aa0a3d27942dcc768787f61562607b2d32ea9a", part10Sha256: "2".repeat(64),
    spec: { rows: 64, columns: 96 } },
];

function syntheticPacket(route) {
  const records = order.map((name, index) => {
    const fixture = fixtures[name.startsWith("mono") ? 0 : 1];
    const paint = { width: 40, height: 32, byteCount: 40 * 32 * 4, opaque: 90, uniqueOpaqueColors: 12,
      chromatic: name.startsWith("rgb") ? 20 : 0, sha256: name.startsWith("rgb") ? "3".repeat(64) : "4".repeat(64) };
    const generation = index + 1;
    const renderGeneration = generation + 10;
    const uid = fixture.uid;
    const settle = { ok: true, published: 0, generation: renderGeneration, intent: 2,
      captureSettled: true, captureFrame: 0, captureRevision: 3, captureWidth: paint.width, captureHeight: paint.height };
    return { name, uid, paint, native2d: true, fileId: "synthetic-held",
      preview: [{ fileId: "synthetic-held", frame: "0", ...fixture.spec }],
      wado: { method: "GET", path: "/instances/" + uid },
      stage: { instance: uid, id: 2 }, stageResult: { id: 2, kind: "status", generation,
        ok: true, staged: true, frames: 1, sourceKind: 0 },
      decode: { instance: uid, frame: 0, generation }, settle, release: { generation },
      provider: { renderers: 1, stamp: { generation: renderGeneration, intent: 2, frame: 0, revision: 3,
        width: paint.width, height: paint.height }, settled: { ...settle },
      counters: { adapterRequests: 0, webglContextAttempts: 0 } } };
  });
  return { route, name: route === "local" ? "folder-jpegxl-111-baseline-canvas" : "dicomweb-jpegxl-111-baseline-canvas",
    controls: route === "remote" ? globalThis.structuredClone(controls) : [], fixtures: globalThis.structuredClone(fixtures), records,
    invocation, runId: before.runId, servedAssetsSha256: before.servedAssetsSha256, binarySha256: before.binarySha256 };
}

const encode = (local, remote) => [local, remote].map(packet => receiptPrefix + JSON.stringify(packet)).join("\n");
const actual = () => [syntheticPacket("local"), syntheticPacket("remote")];

test("registered local physical proof stays scoped while owned remote CPU proof normalizes", () => {
  const seen = normalizeJpegXl(encode(...actual()), direct);
  assert.equal(seen.viewerEvidence.length, 1);
  const [remote] = seen.viewerEvidence;
  assert.deepEqual([remote.workflow, remote.source, remote.tier, remote.provider, remote.control],
    ["jpegxl-baseline-recompression-dicomweb", "dicomweb", "C", "cpu", "#remote-display"]);
  assert.equal(seen.scopedObservations.length, 1);
  assert.equal(seen.scopedObservations[0].source, "local");
  assert.equal(seen.scopedObservations[0].tier, undefined);
  assert.match(seen.scopedObservations[0].reason, /Folder toolbar action was not exercised/);
});

test("even a painted remote frame stays scoped without actual Display control or addressed CPU settle", () => {
  const alternatives = [
    [row => { row.controls[2] = null; }, /Display button witness/],
    [row => { row.records[5].provider = null; }, /CPU counters and stamp/],
    [row => { row.records[1].provider.counters.adapterRequests = 1; }, /CPU counters and stamp/],
    [row => { row.records[3].provider.stamp.generation += 1; }, /CPU counters and stamp/],
    [row => { row.records[4].provider.settled.captureRevision += 1; }, /CPU counters and stamp/],
  ];
  for (const [edit, reason] of alternatives) {
    const [local, remote] = actual();
    edit(remote);
    const seen = normalizeJpegXl(encode(local, remote), direct);
    assert.deepEqual(seen.viewerEvidence, []);
    assert.match(seen.scopedObservations.find(row => row.source === "dicomweb").reason, reason);
  }
});

test("exact selected fixture, source, frame, and restored physical paint are mandatory", () => {
  const alternatives = [
    [row => { row.fixtures[0].syntax = "1.2.840.10008.1.2.4.110"; }, /wrong transfer syntax/],
    [row => { row.fixtures[0].sha256 = "0".repeat(64); }, /wrong checked fixture/],
    [row => { row.records[5].paint.sha256 = "0".repeat(64); }, /reopen canvas differs/],
    [row => { row.records[1].stage.instance = "peer"; }, /wrong worker source/],
    [row => { row.records[5].wado.path = "/instances/peer"; }, /wrong DICOMweb instance/],
  ];
  for (const [edit, reason] of alternatives) {
    const [local, remote] = actual();
    edit(remote);
    assert.throws(() => normalizeJpegXl(encode(local, remote), direct), reason);
  }
  const [local, remote] = actual();
  local.records[1].preview[0].frame = "1";
  assert.throws(() => normalizeJpegXl(encode(local, remote), direct), /missing native selected-file preview/);
});

test("wrong exact product evidence or child failure cannot qualify either route", () => {
  const [local, remote] = actual();
  const stdout = encode(local, remote);
  assert.throws(() => normalizeJpegXl(stdout, { ...direct, status: 1 }), /did not pass directly/);
  assert.throws(() => normalizeJpegXl(stdout, { ...direct, after: { ...before, tree: "0".repeat(40) } }), /binding changed/);
  assert.throws(() => normalizeJpegXl(encode(local, { ...remote, runId: "0".repeat(32) }), direct), /another exact binding/);
  assert.throws(() => normalizeJpegXl(encode(local, local), direct), /wrong or duplicate/);
});

test("asset checks bypass the recording relay and controls stay on its real browser origin", async () => {
  const origins = [];
  let record;
  const observe = await createJpegXlObserver({
    runId: before.runId, assets: {}, binary: fileURLToPath(import.meta.url),
    viewerUrl: "http://localhost:3000", assetUrl: "http://localhost:3001",
    observeControl: async (_page, viewerUrl, _scope, selector) => {
      assert.equal(viewerUrl, "http://localhost:3000");
      return { selector, visible: true, enabled: true };
    },
    readServed: async url => { origins.push(url); return before.servedAssetsSha256; },
  });
  const [local, remote] = actual();
  for (let index = 0; index < 4; index += 1) await observe.reachRemote({});
  observe.settle("local", local.records, local.fixtures);
  observe.settle("remote", remote.records, remote.fixtures);
  await observe.finish(value => { record = value; });
  assert.ok(record.startsWith(receiptPrefix));
  assert.deepEqual(origins, ["http://localhost:3001", "http://localhost:3001"]);
});

function toolbarLocal() {
  const row = syntheticPacket("local");
  row.fixtures.push({ ...fixtures[0], name: "mono50", uid: "mono-companion", part10Sha256: "a".repeat(64) },
    { ...fixtures[1], name: "rgb50", uid: "rgb-companion", part10Sha256: "b".repeat(64) });
  row.controls = order.map(() => ({ selector: "#source-folder", visible: true, enabled: true }));
  for (const record of row.records) {
    const fixture = row.fixtures.find(item => item.name === record.name);
    const name = record.name + ".dcm";
    record.uid = fixture.uid;
    record.folder = {
      chooser: { id: "folder", type: "file", directory: true },
      picked: { name, relativePath: record.name + "/" + name, bytes: 425,
        sha256: fixture.part10Sha256, sop: fixture.uid },
      submitted: { bytes: 425, sha256: fixture.part10Sha256 },
    };
  }
  return row;
}

test("six actual directory selections and native held previews qualify Folder without changing remote scope", () => {
  const [, remote] = actual();
  const oldRemote = normalizeJpegXl(encode(syntheticPacket("local"), remote), direct).viewerEvidence[0];
  const [local, replayedRemote] = normalizeJpegXl(encode(toolbarLocal(), remote), direct).viewerEvidence;
  assert.deepEqual([local.workflow, local.source, local.tier, local.provider, local.control],
    ["jpegxl-baseline-recompression-folder", "local", "C", "cpu", "#source-folder"]);
  assert.deepEqual(replayedRemote, oldRemote);
});

test("the toolbar, actual chooser, painted file and transmitted part 10 must agree on every reopen", () => {
  for (const [mutate, expected] of [
    [row => { row.controls.pop(); }, /one actual Folder chooser/u],
    [row => { row.records[3].folder.chooser.id = "marks-file"; }, /different chooser/u],
    [row => { row.records[1].folder.chooser.directory = false; }, /different chooser/u],
    [row => { row.records[4].folder.picked.relativePath = "other/mono111.dcm"; }, /not from the chosen directory/u],
    [row => { row.records[2].folder.picked.sop = "other"; }, /not from the chosen directory/u],
    [row => { row.records[4].folder.picked.sha256 = "c".repeat(64); }, /painted File bytes/u],
    [row => { row.records[3].folder.submitted.sha256 = "c".repeat(64); }, /native \/file upload/u],
    [row => { row.records[5].folder.submitted.bytes += 1; }, /native \/file upload/u],
    [row => { row.records[2].preview[0].fileId = "different-file"; }, /did not own the native/u],
  ]) {
    const row = toolbarLocal();
    mutate(row);
    assert.throws(() => normalizeJpegXl(encode(row, syntheticPacket("remote")), direct), expected);
  }
  const hidden = toolbarLocal();
  hidden.controls[4].enabled = false;
  const result = normalizeJpegXl(encode(hidden, syntheticPacket("remote")), direct);
  assert.equal(result.viewerEvidence.length, 1);
  assert.match(result.scopedObservations[0].reason, /enabled Folder action is missing/u);
});
