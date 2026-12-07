import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { isDeepStrictEqual } from "node:util";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "jpegxl-reconstruction/default";
const script = "examples/folder-viewer/tests/browser/jpegxl-reconstruction.mjs";
const syntax = "1.2.840.10008.1.2.4.111";
const digest = /^[a-f0-9]{64}$/;
const nonce = /^[a-f0-9]{32}$/;
const hash = value => createHash("sha256").update(value).digest("hex");
const positive = value => Number.isSafeInteger(value) && value > 0;
const order = ["mono50", "mono111", "rgb50", "rgb111", "mono111", "rgb111"];
const encoded = [1, 3, 4, 5];
const cases = {
  local: { name: "folder-jpegxl-111-baseline-canvas", control: "#source-folder",
    workflow: "jpegxl-baseline-recompression-folder", source: "local" },
  remote: { name: "dicomweb-jpegxl-111-baseline-canvas", control: "#remote-display",
    workflow: "jpegxl-baseline-recompression-dicomweb", source: "dicomweb" },
};
const payloads = {
  mono111: "f041781eda5fc2625e9850e14b8ff6081b4b50851add5cfce60a7fea75fe9e21",
  rgb111: "cc6fd453a1cb46e20b7720e530aa0a3d27942dcc768787f61562607b2d32ea9a",
};

function verifyCompanions(records, fixtures) {
  assert.deepEqual(records?.map(record => record.name), order, "missing accepted frame/reopen");
  for (const [baseline, selected, reopened] of [[0, 1, 4], [2, 3, 5]]) {
    assert.deepEqual(records[selected].paint, records[baseline].paint, "JPEG XL/.50 canvas differs");
    assert.deepEqual(records[reopened].paint, records[baseline].paint, "JPEG XL reopen canvas differs");
    const record = records[selected];
    const source = fixtures.find(item => item.name === record.name);
    assert.equal(source?.syntax, syntax, "wrong transfer syntax");
    assert.equal(source?.sha256, payloads[record.name], "wrong checked fixture");
    assert.match(source.part10Sha256, digest);
    assert.equal(records[reopened].uid, source.uid);
    assert.equal(record.uid, source.uid);
    const canvas = record.paint;
    assert.ok(positive(canvas.width) && positive(canvas.height) && canvas.opaque > 0 && canvas.uniqueOpaqueColors >= 8 &&
      canvas.byteCount === canvas.width * canvas.height * 4, "missing visible physical canvas");
    assert.match(canvas.sha256, digest);
    assert.equal(canvas.chromatic > 0, record.name === "rgb111", "monochrome/RGB presentation mismatch");
  }
  assert.notEqual(records[0].paint.sha256, records[2].paint.sha256, "companion paints collapsed");
}

function verifyFolder(records, fixtures, controls) {
  for (const index of encoded) {
    const row = records[index];
    const { rows, columns } = fixtures.find(item => item.name === row.name).spec;
    assert.ok(row.fileId && row.preview.some(preview => preview.fileId === row.fileId && preview.frame === "0" &&
      preview.rows === rows && preview.columns === columns), "missing native selected-file preview");
  }
  const cpu = encoded.every(index => records[index].native2d === true);
  if (controls.length === 0) {
    return cpu ? { reason: "Folder toolbar action was not exercised by the registered file-input case", observedProvider: "cpu" } :
      { reason: "Folder toolbar action and native canvas provider were not both observed" };
  }
  assert.equal(controls.length, order.length, "one actual Folder chooser per companion selection required");
  for (const row of records) {
    const fixture = fixtures.find(item => item.name === row.name);
    const { chooser, picked, submitted } = row.folder;
    assert.deepEqual(chooser, { id: "folder", type: "file", directory: true }, "Folder action opened a different chooser");
    const name = row.name + ".dcm";
    assert.deepEqual([picked.name, picked.relativePath, picked.sop],
      [name, row.name + "/" + name, fixture.uid], "the painted File is not from the chosen directory");
    assert.equal(row.uid, fixture.uid);
    assert.match(fixture.part10Sha256, digest);
    assert.deepEqual(submitted, { sha256: fixture.part10Sha256, bytes: picked.bytes },
      "the actual native /file upload is not the approved Part 10");
    assert.equal(picked.sha256, fixture.part10Sha256, "the painted File bytes do not match the approved Part 10");
    assert.ok(positive(picked.bytes) && row.fileId && row.preview.some(preview => preview.fileId === row.fileId &&
      preview.frame === "0" && preview.rows === fixture.spec.rows && preview.columns === fixture.spec.columns),
    "the selected Folder File did not own the native frame-0 preview");
  }
  const controlProven = controls.every(control => isDeepStrictEqual(control,
    { selector: cases.local.control, visible: true, enabled: true }));
  if (cpu && controlProven) return { tier: "C", provider: "cpu" };
  return { reason: !controlProven ? "a visible enabled Folder action is missing" :
    "native Canvas2D provider was not proved for every JPEG XL frame" };
}

function verifyRemote(records, controls) {
  assert.equal(controls.length, encoded.length, "one control opportunity per .111 action required");
  let providerProven = true;
  for (const index of encoded) {
    const { uid, wado, stage, stageResult, decode, settle, release, paint, provider } = records[index];
    assert.ok(wado.method === "GET" && wado.path.split("?")[0].endsWith("/instances/" + uid),
      "wrong DICOMweb instance retrieval");
    assert.ok(stage.instance === uid && decode.instance === uid && decode.frame === 0 &&
      stageResult?.kind === "status" && stageResult?.ok === true && stageResult?.staged === true &&
      stageResult.frames === 1 && stageResult.sourceKind === 0 && positive(decode.generation) &&
      stageResult.id === stage.id && stageResult.generation === decode.generation, "wrong worker source/frame publication");
    assert.ok(settle.ok && settle.published === 0 && release.generation === decode.generation,
      "wrong painted or retired frame");
    const stamp = provider?.stamp;
    const counters = provider?.counters;
    const settled = provider?.settled;
    providerProven &&= Boolean(provider?.renderers === 1 &&
      isDeepStrictEqual(counters, { adapterRequests: 0, webglContextAttempts: 0 }) &&
      stamp && settled && stamp.generation === settled.generation && stamp.intent === settled.intent && stamp.frame === 0 &&
      settled.ok === true && settled.published === 0 &&
      stamp.width === paint.width && stamp.height === paint.height && positive(stamp.revision) &&
      settled.captureSettled === true && settled.captureFrame === 0 && settled.captureRevision === stamp.revision &&
      settled.captureWidth === paint.width && settled.captureHeight === paint.height);
  }
  const controlProven = controls.every(control => isDeepStrictEqual(control,
    { selector: cases.remote.control, visible: true, enabled: true }));
  if (controlProven && providerProven) return { tier: "C", provider: "cpu" };
  return { reason: !controlProven ? "a DICOMweb Display button witness is missing" :
    "the settled renderer publication lacks its addressed CPU counters and stamp" };
}

function qualify(route, packet) {
  verifyCompanions(packet.records, packet.fixtures);
  if (route === "local") return verifyFolder(packet.records, packet.fixtures, packet.controls);
  return verifyRemote(packet.records, packet.controls);
}

export async function createJpegXlObserver({ runId, assets, binary, viewerUrl, assetUrl, observeControl,
  readServed = observeServedAssets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await readServed(assetUrl, assets);
  const controls = [];
  const localControls = [];
  const observations = new Map();
  return {
    expectedAsset(route) {
      assert.match(assets[route], digest);
      return assets[route];
    },
    async reachLocal(page) {
      const control = await observeControl(page, viewerUrl, page, cases.local.control);
      localControls.push(control);
    },
    async reachRemote(page) {
      const control = await observeControl(page, viewerUrl, page, cases.remote.control).catch(() => null);
      controls.push(control);
    },
    settle(route, records, fixtures) {
      assert(Object.hasOwn(cases, route) && !observations.has(route));
      const packet = { route, records, fixtures, controls: route === "remote" ? [...controls] : [...localControls] };
      qualify(route, packet);
      observations.set(route, packet);
    },
    async finish(print = console.log) {
      assert.equal(observations.size, 2, "both registered JPEG XL routes must finish");
      assert.equal(await readServed(assetUrl, assets), servedAssetsSha256, "JPEG XL served assets changed");
      const binarySha256 = hash(await readFile(binary));
      for (const [route, packet] of observations) {
        print(receiptPrefix + JSON.stringify({
          runId, invocation, name: cases[route].name, binarySha256, servedAssetsSha256, ...packet,
        }));
      }
    },
  };
}

export function normalizeJpegXl(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "JPEG XL did not pass directly");
  assert.equal(signal, null, "JPEG XL was interrupted");
  assert.deepEqual(before, after, "JPEG XL source or artifact binding changed");
  assert.equal(before.script, script);
  assert.equal(before.invocation, invocation);
  assert.match(before.tree, /^[a-f0-9]{40}$/);
  assert.match(before.runId, nonce);
  for (const key of ["scriptSha256", "artifactDigest", "binarySha256", "servedAssetsSha256"]) assert.match(before[key], digest);
  const rows = stdout.split(/\r?\n/).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(rows.length, 2, "missing exact JPEG XL source route");
  const viewerEvidence = [], scopedObservations = [];
  for (const [route, definition] of Object.entries(cases)) {
    const hits = rows.filter(row => row.route === route && row.name === definition.name);
    assert.equal(hits.length, 1, "wrong or duplicate JPEG XL source action");
    const [row] = hits;
    for (const key of ["runId", "binarySha256", "servedAssetsSha256", "invocation"]) {
      assert.equal(row[key], before[key], "JPEG XL case belongs to another exact binding");
    }
    const verdict = qualify(route, row);
    const identity = { workflow: definition.workflow, source: definition.source, case: definition.name,
      invocation, tree: before.tree, artifactDigest: before.artifactDigest, exit: status };
    if (verdict.tier) {
      viewerEvidence.push({ ...identity, ...verdict, control: definition.control,
        settled: true, visible: true, enabled: true, forced: false, outcome: "observed" });
    } else {
      scopedObservations.push({ ...identity, ...verdict, outcome: "scoped-canvas-observed" });
    }
  }
  return { binding: { ...before }, viewerEvidence, scopedObservations };
}
