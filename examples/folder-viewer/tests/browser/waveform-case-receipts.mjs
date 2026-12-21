import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const ecgControl = '#series-list button:has(.meta > span:text-is("Trace synthetic"))';
export const ecgCase = Object.freeze({
  invocation: "waveform/default", script: "examples/folder-viewer/tests/browser/waveform.mjs",
  name: "local-ecg-three-lane-chart", workflow: "ecg-local", source: "local",
});
const { invocation, script, name } = ecgCase;
const waveformRoute = "/lib/ocelli-core/waveform.js";
const digest = /^[a-f0-9]{64}$/u;
const nonce = /^[a-f0-9]{32}$/u;
const hash = data => createHash("sha256").update(data).digest("hex");
const positive = value => Number.isSafeInteger(value) && value > 0;

function verifyWitness(witness) {
  const { owner, picture, native, recordRequests } = witness;
  assert.equal(owner.source, "local-current-waveform");
  assert.equal(owner.viewport, 0);
  assert.ok(positive(owner.load));
  assert.equal(owner.file, "synthetic-ecg.dcm");
  assert.equal(owner.sop, "2.25.265003");
  assert.equal(owner.frame, 0);
  assert.match(owner.held, /^\S{1,100}$/u);
  assert.equal(owner.held, native.held);
  assert.equal(owner.visible, true);
  assert.deepEqual(recordRequests, [owner.held]);
  assert.deepEqual([native.status, native.transport, native.contentType, native.magic],
    [200, "held", "application/octet-stream", "WFM1"]);
  assert.match(native.sha256, digest);
  assert.deepEqual(native.header, {
    samples: 501, frequency: 500, interpretation: "SS", bits: 16,
    channels: [["I", "mV"], ["II", "mV"], ["III", "mV"]],
  });
  assert.deepEqual(native.ordinates, Array.from({ length: 3 }, () => [0, 0.5, 1]));
  assert.equal(owner.samples, 1503);
  assert(positive(picture.width) && Number.isSafeInteger(picture.height) && picture.height >= 60);
  assert.deepEqual(picture.lanes, Array.from({ length: 3 }, () =>
    ({ trace: true, label: true, background: true })));
  assert.equal(picture.fault, "");
}

// Chromium can discard a response body while later gestures and resizes run.
// Read the matched POST as it arrives and keep only its parsed evidence.
export async function selectHeldWaveform(page, button, viewerUrl, held) {
  if (!held) return button.click();
  const origin = new URL(viewerUrl).origin;
  const [native] = await Promise.all([
    page.waitForResponse(response => {
      const url = new URL(response.url());
      return url.origin === origin && url.pathname === "/waveform" &&
        response.request().method() === "POST" && response.request().headers()["x-ocelli-file"] === held;
    }).then(observeNativeEcg),
    button.click(),
  ]);
  return native;
}

export async function observeNativeEcg(response) {
  const bytes = await response.body();
  assert.ok(bytes.length >= 8);
  const headerLength = bytes.readUInt32LE(4);
  const sampleStart = 8 + headerLength;
  assert.equal(bytes.length, sampleStart + 501 * 3 * 4);
  const header = JSON.parse(bytes.toString("utf8", 8, sampleStart));
  const ordinates = [0, 1, 2].map(lane =>
    [0, 250, 500].map(sample => bytes.readFloatLE(sampleStart + (lane * 501 + sample) * 4)));
  return { status: response.status(), transport: await response.headerValue("x-ocelli-source"),
    contentType: await response.headerValue("content-type"), held: response.request().headers()["x-ocelli-file"],
    magic: bytes.toString("ascii", 0, 4), sha256: hash(bytes), ordinates,
    header: { samples: header.samples, frequency: header.samplingFrequency,
      interpretation: header.sampleInterpretation, bits: header.bitsAllocated,
      channels: header.channels.map(channel => [channel.label, channel.unit]) } };
}

export function isWaveformWitness(witness) {
  try {
    verifyWitness(witness);
    return true;
  } catch {
    return false;
  }
}

export async function observeWaveformAsset(origin, expected, request = fetch) {
  assert.match(expected, digest);
  const url = new URL(waveformRoute, origin);
  const response = await request(url, { redirect: "error" });
  assert(response.ok && response.url === url.href, "the same-origin waveform painter was not served");
  assert.equal(hash(Buffer.from(await response.arrayBuffer())), expected, "served waveform painter differs from its pinned identity");
}

export async function createWaveformObserver({ runId, viewerUrl, binary, assets, waveformSha256 }) {
  assert.match(runId, nonce);
  assert.match(waveformSha256, digest);
  async function observe() {
    await observeWaveformAsset(viewerUrl, waveformSha256);
    return observeServedAssets(viewerUrl, assets);
  }
  const servedAssetsSha256 = await observe();
  let control, witness;
  return {
    async reach(page) {
      assert(!control);
      control = await observeImagesControl(page, viewerUrl, page, ecgControl);
    },
    settle(value) {
      assert(control && !witness);
      verifyWitness(value);
      witness = value;
    },
    async finish(print = console.log) {
      assert(witness);
      assert.equal(await observe(), servedAssetsSha256);
      print(receiptPrefix + JSON.stringify({ runId, invocation, name, control, witness, waveformSha256,
        binarySha256: hash(await readFile(binary)), servedAssetsSha256 }));
    },
  };
}

export function normalizeWaveform(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "standing waveform invocation did not pass directly");
  assert.equal(signal, null);
  assert.deepEqual(after, before, "waveform artifact binding changed");
  assert.equal(before.script, script);
  assert.equal(before.invocation, invocation);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, nonce);
  for (const field of ["scriptSha256", "binarySha256", "artifactDigest", "servedAssetsSha256",
    "acquisitionDigest", "waveformSha256"]) assert.match(before[field], digest);
  const lines = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix));
  assert.equal(lines.length, 1);
  const row = JSON.parse(lines[0].slice(receiptPrefix.length));
  for (const field of ["invocation", "runId", "binarySha256", "servedAssetsSha256", "waveformSha256"]) {
    assert.equal(row[field], before[field]);
  }
  assert.equal(row.name, name);
  assert.deepEqual(row.control, { selector: ecgControl, visible: true, enabled: true });
  verifyWitness(row.witness);
  return { binding: before, viewerEvidence: [{
    invocation, workflow: ecgCase.workflow, case: name, control: ecgControl,
    source: ecgCase.source, providerScope: "waveform-ui", routeWitness: row.witness,
    artifactDigest: before.artifactDigest, tree: before.tree, exit: status,
    visible: true, enabled: true, settled: true, forced: false, outcome: "observed",
  }], scopedObservations: [] };
}
