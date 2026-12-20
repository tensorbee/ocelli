import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash } from "node:crypto";
import test from "node:test";
import { ecgControl, normalizeWaveform, observeNativeEcg, observeWaveformAsset, selectHeldWaveform } from "./waveform-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const sha = "a".repeat(64);
const binding = { tree: "b".repeat(40), runId: "c".repeat(32), script: "examples/folder-viewer/tests/browser/waveform.mjs",
  invocation: "waveform/default", binarySha256: sha, artifactDigest: sha, acquisitionDigest: sha,
  scriptSha256: sha, servedAssetsSha256: sha, waveformSha256: "d".repeat(64) };
const control = { selector: ecgControl, visible: true, enabled: true };
const held = "synthetic-held-id";

function nativeResponse() {
  const channels = ["I", "II", "III"].map(label => ({ label, unit: "mV" }));
  const header = Buffer.from(JSON.stringify({ samples: 501, samplingFrequency: 500, sampleInterpretation: "SS",
    bitsAllocated: 16, channels }).padEnd(256));
  const bytes = Buffer.alloc(8 + header.length + 501 * 3 * 4);
  bytes.write("WFM1");
  bytes.writeUInt32LE(header.length, 4);
  header.copy(bytes, 8);
  for (let lane = 0; lane < 3; lane += 1) {
    for (let i = 1; i < 501; i += 1) bytes.writeFloatLE(i === 500 ? 1 : .5, 8 + header.length + (lane * 501 + i) * 4);
  }
  return {
    body: async () => bytes,
    status: () => 200,
    headerValue: async name => ({ "x-ocelli-source": "held", "content-type": "application/octet-stream" })[name],
    url: () => "http://localhost/waveform",
    request: () => ({ method: () => "POST", headers: () => ({ "x-ocelli-file": held }) }),
  };
}

test("capture the held POST before the click finishes, even if the body expires immediately afterwards", async () => {
  let deliver;
  const page = {
    waitForResponse: matches => new Promise(resolve => {
      deliver = response => {
        assert.equal(matches({ ...response, url: () => "http://other/waveform" }), false);
        assert.equal(matches({ ...response, request: () => ({ method: () => "POST", headers: () => ({}) }) }), false);
        assert.ok(matches(response));
        resolve(response);
      };
    }),
  };
  const response = nativeResponse();
  const button = { async click() {
    deliver(response);
    await Promise.resolve();
    response.body = async () => { throw new Error("body expired"); };
  } };
  const result = await selectHeldWaveform(page, button, "http://localhost/", held);
  assert.deepEqual(result, await observeNativeEcg(nativeResponse()));
  await assert.rejects(selectHeldWaveform(page, button, "http://localhost/", held), /body expired/u);
});

async function record() {
  return { ...binding, name: "local-ecg-three-lane-chart", control: { ...control },
    witness: {
      native: await observeNativeEcg(nativeResponse()),
      owner: { source: "local-current-waveform", viewport: 0, load: 3, file: "synthetic-ecg.dcm",
        sop: "2.25.265003", frame: 0, held, visible: true, samples: 1503 },
      picture: { width: 700, height: 460, fault: "",
        lanes: Array.from({ length: 3 }, () => ({ trace: true, label: true, background: true })) },
      recordRequests: [held],
    },
  };
}

const packet = row => receiptPrefix + JSON.stringify(row);
const run = (row, options) => normalizeWaveform(packet(row), { before: binding, after: binding,
  status: 0, signal: null, ...options });

test("local held chart binds three calibrated leads without raster tier", async () => {
  const row = await record();
  const { viewerEvidence, scopedObservations } = run(row);
  assert.deepEqual(scopedObservations, []);
  assert.equal(viewerEvidence.length, 1);
  const [out] = viewerEvidence;
  assert.equal(out.workflow, "ecg-local");
  assert.equal(out.source, "local");
  assert.equal(out.providerScope, "waveform-ui");
  assert.equal(Object.hasOwn(out, "tier"), false);
  assert.equal(Object.hasOwn(out, "provider"), false);
});

test("native WFM1 observation must use the actual held calibrated sample record", async () => {
  for (const patch of [{ transport: "body" }, { magic: "WFM2" }, { held: "other" }, { status: 304 },
    { ordinates: [[0, .5, 1], [0, 1, 1], [0, .5, 1]] }]) {
    const row = await record();
    Object.assign(row.witness.native, patch);
    assert.throws(() => run(row));
  }
});

test("all three real canvas traces and positive source identity are required", async () => {
  for (const patch of [{ source: "remote" }, { sop: "2.25.265004" }, { load: 0 },
    { visible: false }, { frame: 1 }]) {
    const row = await record();
    Object.assign(row.witness.owner, patch);
    assert.throws(() => run(row));
  }
  const row = await record();
  row.witness.picture.lanes[1].trace = false;
  assert.throws(() => run(row));
});

test("a failed, duplicated or remapped acquisition yields no receipt", async () => {
  const row = await record();
  assert.throws(() => run(row, { status: 1 }));
  assert.throws(() => run(row, { signal: "SIGINT" }));
  assert.throws(() => run(row, { after: { ...binding, waveformSha256: sha } }));
  assert.throws(() => run({ ...row, waveformSha256: sha }));
  assert.throws(() => normalizeWaveform(packet(row) + "\n" + packet(row),
    { before: binding, after: binding, status: 0, signal: null }));
  assert.throws(() => run({ ...row, control: { ...control, visible: false } }));
});

test("the supplemental waveform asset is checked independently on the exact origin and path", async () => {
  const origin = "http://127.0.0.1:32100";
  const painter = Buffer.from("synthetic expected JS bytes");
  const expected = createHash("sha256").update(painter).digest("hex");
  const response = { ok: true, url: origin + "/lib/ocelli-core/waveform.js", arrayBuffer: async () => painter };
  let calls = 0;
  await observeWaveformAsset(origin, expected, async (url, options) => {
    calls += 1;
    assert.equal(url.href, response.url);
    assert.deepEqual(options, { redirect: "error" });
    return response;
  });
  assert.equal(calls, 1);
  for (const patch of [{ ok: false }, { url: origin + "/lib/ocelli-core/index.js" },
    { url: "http://127.0.0.1:32101/lib/ocelli-core/waveform.js" },
    { arrayBuffer: async () => Buffer.from("different source") }]) {
    await assert.rejects(() => observeWaveformAsset(origin, expected, async () => ({ ...response, ...patch })));
  }
});
