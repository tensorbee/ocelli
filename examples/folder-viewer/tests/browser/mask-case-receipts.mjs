import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "overlays/default";
const script = "examples/folder-viewer/tests/browser/overlays.mjs";
const control = "#toggle-overlays";
const cases = {
  overlay: { name: "local-overlay-same-frame-toggle-and-frame-step", workflow: "dicom-overlay-planes" },
  shutter: { name: "local-shutter-toggle-and-invert", workflow: "dicom-display-shutter" },
};
const digest = /^[0-9a-f]{64}$/;
const nonce = /^[0-9a-f]{32}$/;
const positive = value => Number.isSafeInteger(value) && value > 0;

function verifyPaint(paint, filename, extent, frame, bytes, { overlays = "1", invert = "0", bits = 0, shutter = "none" } = {}) {
  assert.ok(paint?.source === "local" && paint.route === "native-preview-canvas-2d" && paint.visible && paint.settled,
    "no settled Folder Canvas2D image");
  assert.deepEqual([paint.viewport, paint.filename, paint.frame, paint.extent], [0, filename, frame, extent]);
  assert(positive(paint.serial) && positive(paint.generation) && typeof paint.file === "string" && paint.file.length > 0,
    "missing local frame owner");
  assert.deepEqual([paint.marker, paint.bits, paint.shutter], [overlays === "1", bits, shutter],
    "the painted canvas has the wrong mask state");
  const reply = paint.request;
  assert.deepEqual([reply?.method, reply?.id, reply?.generation, reply?.frame, reply?.responseFrame, reply?.status,
    reply?.overlays, reply?.invert, reply?.responseInvert, reply?.channels, reply?.bits, reply?.shutter],
  ["POST", paint.file, paint.generation, String(frame), String(frame), 200, overlays, invert, invert, "1", String(bits), shutter],
  "native /preview does not match the held frame, inversion and mask");
  assert.deepEqual(reply.bytes, bytes, "native monochrome bytes differ");
  assert.deepEqual(paint.rgba, bytes.flatMap(value => [value, value, value, 255]), "visible Canvas2D bytes differ");
}

function verifyChronology(paints) {
  for (const [index, paint] of paints.entries()) {
    assert.deepEqual([paint.file, paint.generation], [paints[0].file, paints[0].generation],
      "mask operation changed its held Folder image");
    if (index > 0) assert(paint.serial > paints[index - 1].serial, "no new canvas paint after the public action");
  }
}

function verifyOverlay({ first, second, marked, unmarked, restored }) {
  verifyPaint(first, "overlay-multiframe.dcm", [2, 1], 0, [255, 128], { bits: 1 });
  verifyPaint(second, "overlay-multiframe.dcm", [2, 1], 1, [128, 255], { bits: 1 });
  verifyChronology([first, second]);
  const img = "overlay-hit.dcm";
  const expected = [255, ...Array(15).fill(128)];
  verifyPaint(marked, img, [4, 4], 0, expected, { bits: 1 });
  verifyPaint(unmarked, img, [4, 4], 0, Array(16).fill(128), { overlays: "0" });
  verifyPaint(restored, img, [4, 4], 0, expected, { bits: 1 });
  verifyChronology([marked, unmarked, restored]);
}

function verifyShutter({ masked, inverse, beforeToggle, unmasked, restored }) {
  const img = "mono1-invert.dcm";
  const expected = [128, 191, 127, 0];
  for (const paint of [masked, beforeToggle, restored]) {
    verifyPaint(paint, img, [4, 1], 0, expected, { shutter: "applied" });
  }
  verifyPaint(inverse, img, [4, 1], 0, [128, 64, 128, 255], { shutter: "applied", invert: "1" });
  verifyPaint(unmasked, img, [4, 1], 0, [255, 191, 127, 0], { overlays: "0" });
  verifyChronology([masked, inverse, beforeToggle, unmasked, restored]);
}

const verify = { overlay: verifyOverlay, shutter: verifyShutter };
export const localMaskCases = Object.entries(cases).map(([key, { workflow, name }]) =>
  ({ workflow, case: name, invocation, script, control, source: "local", tier: "C", verify: verify[key] }));
export async function createMaskObserver({ runId, binary, viewerUrl, assets, observeControl, readServed = observeServedAssets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await readServed(viewerUrl, assets);
  const reached = new Map(), observed = new Map();
  return {
    async reach(page, key) {
      assert(Object.hasOwn(cases, key) && !reached.has(key), "unknown or duplicate mask action");
      reached.set(key, await observeControl(page, viewerUrl, page, control));
    },
    settle(key, witness) {
      assert(reached.has(key) && !observed.has(key), "mask action did not reach its visible toggle");
      verify[key](witness);
      observed.set(key, witness);
    },
    async finish(print = console.log) {
      assert.equal(observed.size, Object.keys(cases).length, "missing a settled overlay or shutter toggle");
      assert.equal(await readServed(viewerUrl, assets), servedAssetsSha256, "served mask assets changed");
      const binarySha256 = createHash("sha256").update(await readFile(binary)).digest("hex");
      for (const [key, { name }] of Object.entries(cases)) {
        print(receiptPrefix + JSON.stringify({ runId, invocation, name, binarySha256, servedAssetsSha256,
          control: reached.get(key), witness: observed.get(key) }));
      }
    },
  };
}

export function normalizeMaskCases(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "overlay and shutter suite did not pass directly");
  assert.equal(signal, null, "overlay and shutter suite was interrupted");
  assert.deepEqual(before, after, "mask source or artifact binding changed");
  assert.deepEqual([before.invocation, before.script], [invocation, script]);
  assert.match(before.runId, nonce);
  assert.match(before.tree, /^[0-9a-f]{40}$/);
  for (const key of ["artifactDigest", "binarySha256", "servedAssetsSha256", "scriptSha256", "acquisitionDigest"]) {
    assert.match(before[key], digest);
  }
  const packets = stdout.split(/\r?\n/).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(packets.length, Object.keys(cases).length, "both exact mask actions are required");
  const viewerEvidence = Object.entries(cases).map(([key, { name, workflow }]) => {
    const matching = packets.filter(packet => packet.name === name);
    assert.equal(matching.length, 1, "missing or duplicate exact mask action");
    const [packet] = matching;
    for (const field of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) {
      assert.equal(packet[field], before[field], "mask action belongs to a different binding");
    }
    assert.deepEqual(packet.control, { selector: control, visible: true, enabled: true }, "real mask toggle was not observed");
    verify[key](packet.witness);
    return { workflow, invocation, case: name, control, source: "local", tier: "C", provider: "cpu",
      tree: before.tree, artifactDigest: before.artifactDigest, exit: status, forced: false, outcome: "observed",
      visible: true, enabled: true, settled: true, routeWitness: packet.witness };
  });
  return { binding: { ...before }, viewerEvidence, scopedObservations: [] };
}
