/* global structuredClone */
import assert from "node:assert/strict";
import { test } from "node:test";
import { normalizeMaskCases } from "./mask-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const before = { invocation: "overlays/default", script: "examples/folder-viewer/tests/browser/overlays.mjs",
  runId: "a".repeat(32), tree: "b".repeat(40), binarySha256: "c".repeat(64), servedAssetsSha256: "d".repeat(64),
  artifactDigest: "e".repeat(64), scriptSha256: "f".repeat(64), acquisitionDigest: "1".repeat(64) };
const direct = { before, after: { ...before }, status: 0, signal: null };

function paint({ filename, serial, bytes, extent, frame = 0, overlays = "1", invert = "0", bits = 0, shutter = "none" }) {
  const file = "held-" + filename;
  return { source: "local", route: "native-preview-canvas-2d", visible: true, settled: true,
    viewport: 0, serial, file, filename, generation: 2, extent, frame, marker: overlays === "1", bits, shutter,
    rgba: bytes.flatMap(value => [value, value, value, 255]), request: { id: file, generation: 2, method: "POST",
      status: 200, frame: String(frame), responseFrame: String(frame), overlays, invert, responseInvert: invert,
      channels: "1", bits: String(bits), shutter, bytes } };
}
const movie = (frame, bytes) => paint({ filename: "overlay-multiframe.dcm", serial: 1 + frame,
  extent: [2, 1], frame, bytes, bits: 1 });
const overlay = (serial, overlays = "1") => paint({ filename: "overlay-hit.dcm", serial, extent: [4, 4],
  overlays, bytes: [overlays === "1" ? 255 : 128, ...Array(15).fill(128)], bits: Number(overlays) });
const shutter = (serial, bytes, overlays = "1", invert = "0") => paint({ filename: "mono1-invert.dcm", serial,
  bytes, extent: [4, 1], overlays, invert, shutter: overlays === "1" ? "applied" : "none" });
const packet = (name, witness) => ({
  invocation: before.invocation, runId: before.runId, binarySha256: before.binarySha256,
  servedAssetsSha256: before.servedAssetsSha256, name, control: { selector: "#toggle-overlays", visible: true, enabled: true }, witness,
});
function packets() {
  return [
    packet("local-overlay-same-frame-toggle-and-frame-step", {
      first: movie(0, [255, 128]), second: movie(1, [128, 255]), marked: overlay(3),
      unmarked: overlay(4, "0"), restored: overlay(5),
    }),
    packet("local-shutter-toggle-and-invert", {
      masked: shutter(6, [128, 191, 127, 0]), inverse: shutter(7, [128, 64, 128, 255], "1", "1"),
      beforeToggle: shutter(8, [128, 191, 127, 0]), unmasked: shutter(9, [255, 191, 127, 0], "0"),
      restored: shutter(10, [128, 191, 127, 0]),
    }),
  ];
}
const parse = (rows, run = direct) => normalizeMaskCases(rows.map(row => receiptPrefix + JSON.stringify(row)).join("\n"), run);

test("the distinct local overlay and shutter actions both prove native preview and physical Canvas2D", () => {
  const result = parse(packets());
  assert.deepEqual(result.scopedObservations, []);
  assert.deepEqual(result.viewerEvidence.map(({ workflow, source, tier, provider, control }) =>
    [workflow, source, tier, provider, control]), [
    ["dicom-overlay-planes", "local", "C", "cpu", "#toggle-overlays"],
    ["dicom-display-shutter", "local", "C", "cpu", "#toggle-overlays"],
  ]);
});

test("missing actions, stale bindings, stopped suite and fake controls cannot qualify", () => {
  const full = packets();
  assert.throws(() => parse(full.slice(0, 1)), /both exact mask actions/);
  assert.throws(() => parse([full[0], full[0]]), /duplicate exact mask action/);
  assert.throws(() => parse(full, { ...direct, status: 1 }), /did not pass directly/);
  assert.throws(() => parse(full, { ...direct, after: { ...before, artifactDigest: "0".repeat(64) } }), /binding changed/);
  full[1].control.visible = false;
  assert.throws(() => parse(full), /mask toggle was not observed/);
});

test("stale paint, wrong file, visible or underlying native bytes, and missing shutter inversion are refused", () => {
  for (const [mutate, message] of [
    [r => { r[0].witness.second.serial = 1; }, /new canvas paint/],
    [r => { const p = r[0].witness.unmarked; p.file = p.request.id = "different"; }, /changed its held Folder image/],
    [r => { r[0].witness.first.request.responseFrame = "1"; }, /native \/preview/],
    [r => { r[0].witness.first.request.bytes[0] = 128; }, /native monochrome bytes/],
    [r => { r[0].witness.unmarked.marker = true; }, /wrong mask state/],
    [r => { r[1].witness.inverse.request.responseInvert = "0"; }, /native \/preview/],
    [r => { r[1].witness.inverse.rgba[0] = 127; }, /visible Canvas2D bytes/],
    [r => { r[1].witness.masked.visible = false; }, /settled Folder Canvas2D/],
    [r => { r[1].witness.restored.route = "worker"; }, /settled Folder Canvas2D/],
  ]) {
    const next = structuredClone(packets());
    mutate(next);
    assert.throws(() => parse(next), message);
  }
});
