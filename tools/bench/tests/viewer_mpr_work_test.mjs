// Hand checks for the two F-203 MPR subjects. These numbers are computed
// here, not copied from a run. The file does not launch a browser.

import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { readFile, readdir, rm } from "node:fs/promises";
import { readFileSync } from "node:fs";
import test from "node:test";

import {
  figureFromSamples,
  firstPlaneSampleOf,
  geometricCtPart10,
  installMprHooks,
  MPR_COUNT,
  MPR_EDGE,
  MPR_FRAME_UID,
  MPR_PAGES,
  MPR_SERIES_UID,
  MPR_STEPS_PER_PAGE,
  MPR_VOLUME_BYTES,
  stepSamplesOf,
  VOLUME_RESIDENCY_BYTES,
} from "../src/viewer_mpr_work.mjs";

function refuses(fn, text) {
  assert.throws(fn, (error) => error instanceof Error && String(error.message).includes(text));
}

/** The offset of the first element `(group,element)` in `bytes`, or -1. */
function tagAt(bytes, group, element) {
  const tag = Buffer.alloc(4);
  tag.writeUInt16LE(group, 0);
  tag.writeUInt16LE(element, 2);
  return bytes.indexOf(tag, 132);
}

/** The element value at a tag offset, as text, without DICOM's pad byte. */
function tagText(bytes, group, element) {
  const at = tagAt(bytes, group, element);
  assert.ok(at > 0, `tag (${group.toString(16)},${element.toString(16)}) is absent`);
  const length = bytes.readUInt16LE(at + 6);
  const raw = bytes.subarray(at + 8, at + 8 + length);
  return raw.toString("latin1").replace(/[\s ]+$/, "").replace(/\0+$/, "");
}

test("the MPR workload is a hand-computed size inside the residency budget", () => {
  // The generator's contract: 128 axial slices of 256 by 256 16-bit pixels.
  assert.equal(MPR_COUNT, 128);
  assert.equal(MPR_EDGE, 256);
  // 128 * 256 * 256 * 2 = 16777216, the assembled volume's bytes.
  assert.equal(MPR_VOLUME_BYTES, 16777216);
  // VOLUME_RESIDENCY_BYTES, crates/ocelli-wasm/src/volume.rs, 256 MiB. The
  // worker refuses ResidencyExceeded before any decode, so a workload over
  // this never reaches a plane.
  assert.equal(VOLUME_RESIDENCY_BYTES, 268435456);
  assert.ok(MPR_VOLUME_BYTES < VOLUME_RESIDENCY_BYTES / 4,
    "the workload must sit well inside the budget, not beside it");
  // Twelve one-index steps from the centre stay on the plane's own axis:
  // centre 64, last step 76, extent 128.
  assert.ok(Math.floor(MPR_COUNT / 2) + MPR_STEPS_PER_PAGE < MPR_COUNT);
  assert.equal(MPR_PAGES, 5);
});

test("geometricCtPart10 writes the image plane geometry PS3.3 C.7.6.2.1.1 names", () => {
  // PS3.3 C.7.6.2.1.1: Image Position (Patient) is the centre of the first
  // transmitted voxel, Image Orientation (Patient) is the first row and
  // first column direction cosines, Pixel Spacing is row then column.
  const pixels = Buffer.alloc(MPR_EDGE * MPR_EDGE * 2);
  const slice = geometricCtPart10({ index: 2, pixels, sopUid: "2.25.21690001030" });
  assert.equal(slice.subarray(128, 132).toString("ascii"), "DICM");
  // Axial stack: position z is the slice spacing times the index, 2 mm.
  assert.equal(tagText(slice, 0x0020, 0x0032), "0\\0\\2");
  // Row direction along patient x, column direction along patient y.
  assert.equal(tagText(slice, 0x0020, 0x0037), "1\\0\\0\\0\\1\\0");
  // Row spacing then column spacing, 0.5 mm each.
  assert.equal(tagText(slice, 0x0028, 0x0030), "0.5\\0.5");
  const first = geometricCtPart10({ index: 0, pixels, sopUid: "2.25.21690001030" });
  assert.equal(tagText(first, 0x0020, 0x0032), "0\\0\\0");
});

test("every file of the series carries the one Frame of Reference UID", () => {
  // PS3.3 C.7.4.1.1.1: Frame of Reference UID (0020,0052) identifies the
  // frame of reference the image belongs to. One series is one frame.
  const pixels = Buffer.alloc(MPR_EDGE * MPR_EDGE * 2);
  const first = geometricCtPart10({ index: 0, pixels, sopUid: "2.25.21690001030" });
  const seventh = geometricCtPart10({ index: 7, pixels, sopUid: "2.25.21690001037" });
  assert.equal(tagText(first, 0x0020, 0x0052), MPR_FRAME_UID);
  assert.equal(tagText(seventh, 0x0020, 0x0052), MPR_FRAME_UID);
  assert.equal(tagText(first, 0x0020, 0x000e), MPR_SERIES_UID);
  assert.equal(tagText(seventh, 0x0020, 0x000e), MPR_SERIES_UID);
  assert.notEqual(tagText(first, 0x0008, 0x0018), tagText(seventh, 0x0008, 0x0018),
    "each file carries its own SOP Instance UID");
});

test("the geometry elements sit in ascending tag order inside the dataset", () => {
  // PS3.5: data elements are ordered increasingly within the dataset.
  const pixels = Buffer.alloc(MPR_EDGE * MPR_EDGE * 2);
  const slice = geometricCtPart10({ index: 3, pixels, sopUid: "2.25.21690001033" });
  const position = tagAt(slice, 0x0020, 0x0032);
  const orientation = tagAt(slice, 0x0020, 0x0037);
  const frame = tagAt(slice, 0x0020, 0x0052);
  const columns = tagAt(slice, 0x0028, 0x0011);
  const spacing = tagAt(slice, 0x0028, 0x0030);
  const bits = tagAt(slice, 0x0028, 0x0100);
  assert.ok(position < orientation && orientation < frame);
  assert.ok(columns < spacing && spacing < bits);
});

test("firstPlaneSampleOf pairs the first stage post with the first consumed facts reply", () => {
  const events = [
    { at: 10, dir: "out", kind: "stage", id: 1 },
    { at: 12, dir: "out", kind: "bytes", id: 2 },
    { at: 14, dir: "out", kind: "construct", id: 3 },
    { at: 20, dir: "in", kind: "status", id: 3, ok: true },
    { at: 22, dir: "out", kind: "plane", id: 4 },
    { at: 40, dir: "in", kind: "facts", id: 4, ok: true },
    { at: 41, dir: "in", kind: "consumed", id: 4, ok: true, consumed: true },
  ];
  const sample = firstPlaneSampleOf(events);
  assert.equal(sample.valid, true);
  assert.equal(sample.start, 10);
  assert.equal(sample.end, 41);
  assert.equal(sample.ms, 31);
  assert.equal(sample.counts.refusals, 0);
  assert.equal(sample.counts.stale, 0);
});

test("firstPlaneSampleOf refuses a span without a stage post or a consumed reply", () => {
  const noStage = [
    { at: 20, dir: "out", kind: "construct", id: 3 },
    { at: 40, dir: "in", kind: "consumed", id: 4, ok: true, consumed: true },
  ];
  const withoutStage = firstPlaneSampleOf(noStage);
  assert.equal(withoutStage.valid, false);
  assert.match(withoutStage.reason, /stage/);
  const noReply = [
    { at: 10, dir: "out", kind: "stage", id: 1 },
    { at: 20, dir: "in", kind: "status", id: 3, ok: true },
  ];
  const withoutReply = firstPlaneSampleOf(noReply);
  assert.equal(withoutReply.valid, false);
  assert.match(withoutReply.reason, /facts/);
});

test("a refusal status or a stale discard invalidates the first-plane sample", () => {
  const refused = [
    { at: 10, dir: "out", kind: "stage", id: 1 },
    { at: 30, dir: "in", kind: "status", id: 9, ok: false },
    { at: 40, dir: "in", kind: "consumed", id: 4, ok: true, consumed: true },
  ];
  const sample = firstPlaneSampleOf(refused);
  assert.equal(sample.valid, false);
  assert.equal(sample.counts.refusals, 1);
  assert.match(sample.reason, /refusal/);
  const stale = [
    { at: 10, dir: "out", kind: "stage", id: 1 },
    { at: 32, dir: "in", kind: "consumed", id: 8, ok: true, consumed: false },
    { at: 41, dir: "in", kind: "consumed", id: 4, ok: true, consumed: true },
  ];
  const staleSample = firstPlaneSampleOf(stale);
  assert.equal(staleSample.valid, false);
  assert.equal(staleSample.counts.stale, 1);
  assert.match(staleSample.reason, /stale/);
});

test("stepSamplesOf pairs each plane post with its own consumed reply", () => {
  const events = [
    { at: 10, dir: "out", kind: "plane", id: 7 },
    { at: 30, dir: "in", kind: "facts", id: 7, ok: true },
    { at: 31, dir: "in", kind: "consumed", id: 7, ok: true, consumed: true },
    { at: 50, dir: "out", kind: "plane", id: 8 },
    { at: 61, dir: "in", kind: "facts", id: 8, ok: true },
    { at: 62, dir: "in", kind: "consumed", id: 8, ok: true, consumed: true },
  ];
  const result = stepSamplesOf(events, 0);
  assert.equal(result.samples.length, 2);
  assert.equal(result.samples[0].ms, 21);
  assert.equal(result.samples[1].ms, 12);
  assert.equal(result.samples[0].valid, true);
  assert.equal(result.counts.refusals, 0);
  assert.equal(result.counts.stale, 0);
  assert.equal(result.counts.unmatchedPosts, 0);
});

test("stepSamplesOf counts a refusal and a stale discard inside the step windows", () => {
  const refused = [
    { at: 10, dir: "out", kind: "plane", id: 7 },
    { at: 20, dir: "in", kind: "status", id: 7, ok: false },
    { at: 21, dir: "in", kind: "consumed", id: 7, ok: false, consumed: false },
    { at: 50, dir: "out", kind: "plane", id: 8 },
    { at: 62, dir: "in", kind: "consumed", id: 8, ok: true, consumed: true },
  ];
  const result = stepSamplesOf(refused, 0);
  // The refused step is a sample, invalidated and counted. The second is valid.
  assert.equal(result.samples.length, 2);
  assert.equal(result.samples[0].valid, false);
  assert.equal(result.samples[1].valid, true);
  assert.equal(result.samples[1].ms, 12);
  assert.equal(result.counts.refusals, 1);
  const stale = [
    { at: 10, dir: "out", kind: "plane", id: 7 },
    { at: 15, dir: "in", kind: "consumed", id: 6, ok: true, consumed: false },
    { at: 31, dir: "in", kind: "consumed", id: 7, ok: true, consumed: true },
  ];
  const staleResult = stepSamplesOf(stale, 0);
  assert.equal(staleResult.samples.length, 1);
  assert.equal(staleResult.samples[0].valid, false);
  assert.equal(staleResult.counts.stale, 1);
});

test("stepSamplesOf does not pair a post with a reply that carries another id", () => {
  // Two cells post planes in one page: a reply to the other cell's post
  // must not close this post's window, or the step measures a different
  // message's round trip.
  const events = [
    { at: 10, dir: "out", kind: "plane", id: 7 },
    { at: 20, dir: "in", kind: "consumed", id: 6, ok: true, consumed: true },
    { at: 30, dir: "in", kind: "consumed", id: 7, ok: true, consumed: true },
  ];
  const result = stepSamplesOf(events, 0);
  assert.equal(result.samples.length, 1);
  assert.equal(result.samples[0].ms, 20);
});

test("stepSamplesOf counts a post that never met its reply", () => {
  const unmatched = [
    { at: 10, dir: "out", kind: "plane", id: 7 },
    { at: 20, dir: "in", kind: "status", id: 7, ok: true },
  ];
  const result = stepSamplesOf(unmatched, 0);
  assert.equal(result.samples.length, 0);
  assert.equal(result.counts.unmatchedPosts, 1);
});

test("figureFromSamples takes the median only over a full valid set", () => {
  assert.equal(figureFromSamples(
    [{ ms: 10, valid: true }, { ms: 20, valid: true }, { ms: 30, valid: true }],
    3,
    "the first plane",
  ), 20);
  refuses(() => figureFromSamples(
    [{ ms: 10, valid: true }, { ms: 20, valid: true }],
    3,
    "the first plane",
  ), "expected 3");
  refuses(() => figureFromSamples(
    [{ ms: 10, valid: true }, { ms: 20, valid: false, reason: "a refusal status" }],
    2,
    "the first plane",
  ), "invalid samples");
});

test("the MPR page hooks wrap the page's own send, reply and plane-reply functions", () => {
  const source = installMprHooks.toString();
  assert.match(source, /window\.volumeSend/);
  assert.match(source, /window\.volumeReply/);
  assert.match(source, /window\.volumePlaneReply/);
  assert.match(source, /__mprEvents/);
});

test("each MPR runner is a thin wrapper that names its subject and self-tests", () => {
  for (const [file, id, measure] of [
    ["viewer_mpr_first_plane.mjs", "viewer\\.mpr_first_plane", "measureMprFirstPlane"],
    ["viewer_mpr_plane_step.mjs", "viewer\\.mpr_plane_step", "measureMprPlaneStep"],
  ]) {
    const source = readFileSync(new URL(`../src/runners/${file}`, import.meta.url), "utf8");
    assert.match(source, new RegExp(`export const id = "${id}"`));
    assert.match(source, /export async function run\(/);
    assert.match(source, new RegExp(`${measure}\\(`));
    assert.match(source, /selfTest/);
    assert.equal(source.includes("playwright"), false,
      "a runner wraps shared work and imports no browser itself");
  }
});

test("the tracked subject rows carry the amended workload and the tier dimension", () => {
  const registry = JSON.parse(
    readFileSync(new URL("../subjects.json", import.meta.url), "utf8"),
  );
  const rows = registry.subjects.filter((row) => row.subject_story === "F-203");
  assert.equal(rows.length, 2);
  const ids = rows.map((row) => row.id).sort();
  assert.deepEqual(ids, ["viewer.mpr_first_plane", "viewer.mpr_plane_step"]);
  for (const row of rows) {
    assert.deepEqual(row.dimensions, ["host", "profile", "series", "tier"]);
    assert.match(row.note, /geometricCtPart10/);
    assert.match(row.note, /16,777,216 bytes/);
    assert.match(row.note, /temporary directory/);
    assert.equal(row.note.includes("pending"), false,
      "a ledger status written in prose beside the ledger goes false when the status moves");
    assert.match(row.note, /end-of-sprint batch/);
  }
  const firstPlane = rows.find((row) => row.id === "viewer.mpr_first_plane");
  const step = rows.find((row) => row.id === "viewer.mpr_plane_step");
  assert.match(firstPlane.definition, /posts the volume worker's first stage message/);
  assert.match(firstPlane.definition, /consumes the first facts reply/);
  assert.match(step.definition, /posts one plane message for a one-index step/);
  assert.match(step.definition, /the step issued only after the previous reply/);
  assert.match(step.definition, /12 one-index steps per page/);
});

test("the MPR workload writer produces the series it declares, in a temporary directory", async () => {
  const { ensureMprWorkload } = await import("../src/viewer_mpr_work.mjs");
  const workload = await ensureMprWorkload();
  try {
    const names = (await readdir(workload.dir)).sort();
    assert.equal(names.length, MPR_COUNT);
    assert.equal(names[0], "mpr-0000.dcm");
    const bytes = await readFile(`${workload.dir}/mpr-0000.dcm`);
    assert.equal(bytes.subarray(128, 132).toString("ascii"), "DICM");
    assert.equal(tagText(bytes, 0x0020, 0x0052), MPR_FRAME_UID);
    assert.equal(workload.volumeBytes, MPR_VOLUME_BYTES);
  } finally {
    await rm(workload.dir, { recursive: true, force: true });
  }
});
