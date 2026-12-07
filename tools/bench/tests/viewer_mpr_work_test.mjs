// Hand checks for the two F-203 MPR subjects. These numbers are computed
// here, not copied from a run. The file does not launch a browser.

import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { readFile, readdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { readFileSync } from "node:fs";
import test from "node:test";

import {
  acquiredStepOf,
  commitSlabThickness,
  ensureMprWorkload,
  figureFromSamples,
  firstPlaneDetailOf,
  firstPlaneFailureOf,
  firstPlaneSampleOf,
  geometricCtPart10,
  installMprHooks,
  MPR_COUNT,
  MPR_EDGE,
  MPR_FRAME_UID,
  MPR_PAGES,
  MPR_SERIES_UID,
  MPR_SLAB_THICKNESS_MM,
  MPR_STEPS_PER_PAGE,
  MPR_VOLUME_BYTES,
  planeStepDetailOf,
  refuseOverResidencyBudget,
  samplesOfRunTier,
  slabSelfTestOutcomeOf,
  stepFailureOf,
  stepSamplesOf,
  takeStep,
  tiersPerSampleOf,
  VOLUME_RESIDENCY_BYTES,
  VOLUME_WORKER_CORE_MODULES,
  waitForFirstFacts,
} from "../src/viewer_mpr_work.mjs";
import { repoPath } from "../src/paths.mjs";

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
  // The residency budget is read from its Rust source, not restated here, so
  // a change to the Rust constant goes red beside this claim. The worker
  // refuses ResidencyExceeded before any decode, so a workload over the
  // budget never reaches a plane.
  const volumeRs = readFileSync(repoPath("crates", "ocelli-wasm", "src", "volume.rs"), "utf8");
  const expression = /VOLUME_RESIDENCY_BYTES:\s*u64\s*=\s*([^;]+);/.exec(volumeRs)?.[1];
  assert.ok(expression, "VOLUME_RESIDENCY_BYTES is declared in crates/ocelli-wasm/src/volume.rs");
  const terms = expression.split("*").map((term) => Number(term.trim()));
  assert.ok(terms.length > 0 && terms.every((term) => Number.isInteger(term) && term > 0),
    "the Rust budget is a product of positive integer literals");
  const residencyBytes = terms.reduce((total, term) => total * term, 1);
  assert.equal(residencyBytes, VOLUME_RESIDENCY_BYTES,
    "the JS constant must agree with VOLUME_RESIDENCY_BYTES in volume.rs");
  assert.ok(MPR_VOLUME_BYTES < residencyBytes / 4,
    "the workload must sit well inside the budget, not beside it");
  // Twelve one-index steps from the centre stay on the plane's own axis:
  // centre 64, last step 76, extent 128.
  assert.ok(Math.floor(MPR_COUNT / 2) + MPR_STEPS_PER_PAGE < MPR_COUNT);
  assert.equal(MPR_PAGES, 5);
});

test("the workload refuses a series the residency budget cannot hold before any file is written", () => {
  // The refusal is the workload module's own guard, raised before mkdtemp
  // writes anything, so an over-budget series never reaches a viewer and the
  // worker's ResidencyExceeded never becomes a measurement's failure mode.
  refuses(() => refuseOverResidencyBudget(VOLUME_RESIDENCY_BYTES + 1),
    "exceed the residency budget");
  // The worker's own check is strict: crates/ocelli-wasm/src/volume.rs
  // refuses when residency > VOLUME_RESIDENCY_BYTES, so a series at exactly
  // the budget is accepted and the two checks agree at the boundary.
  assert.doesNotThrow(() => refuseOverResidencyBudget(VOLUME_RESIDENCY_BYTES));
  assert.doesNotThrow(() => refuseOverResidencyBudget(MPR_VOLUME_BYTES));
});

test("withRun creates the workload inside its try", () => {
  // D2: the series is created inside withRun's outer try, so a failure
  // while it is written sits inside the acquisition order the comment
  // states, never outside every try. This row checks the order by reading
  // the source, not by running the failure path: ESM imports cannot be
  // stubbed, so withRun's acquisitions cannot be injected here, and the
  // order is proven by reading the source and by the runners' self tests.
  // Moving the call back before the try goes red here.
  const source = readFileSync(new URL("../src/viewer_mpr_work.mjs", import.meta.url), "utf8");
  const start = source.indexOf("async function withRun");
  const tryAt = source.indexOf("try {", start);
  const workloadAt = source.indexOf("await ensureMprWorkload()", start);
  assert.ok(start > -1 && tryAt > -1 && workloadAt > -1,
    "withRun and its try are in the module source");
  assert.ok(workloadAt > tryAt,
    "ensureMprWorkload runs inside withRun's try");
});

test("ensureMprWorkload removes its partial directory when a write fails part way", async () => {
  // D2: a write that fails after four files, a full disk being the likely
  // case on this host, must leave no ocelli-mpr-* directory behind. The row
  // removes what it made in a finally, so a failing assertion on this red
  // path never leaks the directory the helper is being proven to remove.
  const made = [];
  const recordingMkdtemp = async (prefix) => {
    const dir = await mkdtemp(prefix);
    made.push(dir);
    return dir;
  };
  let writes = 0;
  const failingWrite = async (path, data) => {
    writes += 1;
    if (writes === 5) throw new Error("injected write failure");
    return writeFile(path, data);
  };
  try {
    await assert.rejects(
      () => ensureMprWorkload({ mkdtemp: recordingMkdtemp, writeFile: failingWrite }),
      /injected write failure/,
    );
    assert.equal(writes, 5, "the injected failure fired after four written files");
    assert.equal(made.length, 1, "exactly one directory was created");
    await assert.rejects(readdir(made[0]), { code: "ENOENT" },
      "the partial directory is removed");
  } finally {
    if (made.length > 0) await rm(made[0], { recursive: true, force: true });
  }
});

test("ensureMprWorkload refuses an over-budget series before any directory or file exists", async () => {
  // S1: the budget guard must be the workload's own call, not only the
  // helper's, so deleting it from ensureMprWorkload goes red here. The
  // makers are recorded, never real: an over-budget series reaches neither
  // a directory nor a first write.
  const made = [];
  const recordingMkdtemp = async (prefix) => {
    made.push(prefix);
    return `${prefix}recording`;
  };
  const written = [];
  const recordingWrite = async (path) => { written.push(path); };
  await assert.rejects(
    () => ensureMprWorkload({
      bytes: VOLUME_RESIDENCY_BYTES + 1,
      mkdtemp: recordingMkdtemp,
      writeFile: recordingWrite,
    }),
    /exceed the residency budget/,
  );
  assert.equal(made.length, 0, "no directory is created");
  assert.equal(written.length, 0, "no file is written");
});

test("volumeBytes reports the bytes the written series has, not the size checked", async () => {
  // N2: the injected size exists for the budget refusal alone, and only a
  // test passes one. The descriptor's volumeBytes must claim what the 128
  // written slices are, so a caller cannot read a size the series does not
  // have. The makers are recorded, never real, so nothing is written.
  const recordingMkdtemp = async (prefix) => `${prefix}recording`;
  const written = [];
  const recordingWrite = async (path) => { written.push(path); };
  // One slice's bytes: under the budget, so the refusal never fires, and
  // not the size the 128 written slices have.
  const checkedBytes = MPR_EDGE * MPR_EDGE * 2;
  const workload = await ensureMprWorkload({
    bytes: checkedBytes,
    mkdtemp: recordingMkdtemp,
    writeFile: recordingWrite,
  });
  assert.equal(written.length, MPR_COUNT,
    "the recorded writer saw the full series");
  assert.equal(workload.volumeBytes, MPR_VOLUME_BYTES);
  assert.notEqual(workload.volumeBytes, checkedBytes,
    "the checked size is not reported as the series' size");
});

test("geometricCtPart10 refuses a slice without its index or without its pixel block", () => {
  // Both refusals are the generator's own guard, driven here so the
  // catalogue entry's first two claims are red-provable without a browser.
  const pixels = Buffer.alloc(MPR_EDGE * MPR_EDGE * 2);
  refuses(() => geometricCtPart10({ index: -1, pixels, sopUid: "2.25.21690001030" }),
    "needs its stack index");
  refuses(() => geometricCtPart10({ pixels, sopUid: "2.25.21690001030" }),
    "needs its stack index");
  refuses(() => geometricCtPart10({ index: 0, pixels: Buffer.alloc(16), sopUid: "2.25.21690001030" }),
    "needs one 256 by 256 16-bit pixel block");
  refuses(() => geometricCtPart10({ index: 0, pixels: "not a buffer", sopUid: "2.25.21690001030" }),
    "needs one 256 by 256 16-bit pixel block");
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

test("stepSamplesOf pairs slab posts with their own consumed slabFacts replies", () => {
  // F-253's step subject classifies the same windows over `slab` posts. The
  // spans are hand-computed off the consumed records that close them:
  // 31 - 10 = 21 and 62 - 50 = 12, and a `plane` post between the two slab
  // windows opens no window, because the caller named `slab`.
  const events = [
    { at: 10, dir: "out", kind: "slab", id: 11 },
    { at: 30, dir: "in", kind: "slabFacts", id: 11, ok: true },
    { at: 31, dir: "in", kind: "consumed", id: 11, ok: true, consumed: true },
    { at: 40, dir: "out", kind: "plane", id: 12 },
    { at: 42, dir: "in", kind: "consumed", id: 12, ok: true, consumed: true },
    { at: 50, dir: "out", kind: "slab", id: 13 },
    { at: 62, dir: "in", kind: "consumed", id: 13, ok: true, consumed: true },
  ];
  const result = stepSamplesOf(events, 0, "slab");
  assert.equal(result.samples.length, 2);
  assert.equal(result.samples[0].ms, 21);
  assert.equal(result.samples[1].ms, 12);
  assert.ok(result.samples.every((sample) => sample.valid));
  assert.equal(result.counts.refusals, 0);
  assert.equal(result.counts.stale, 0);
  assert.equal(result.counts.unmatchedPosts, 0);
  // The default stays F-203's: the same events classify the one plane
  // window when the caller names no kind, the slab posts opening nothing.
  const planeDefault = stepSamplesOf(events, 0);
  assert.equal(planeDefault.samples.length, 1);
  assert.equal(planeDefault.samples[0].ms, 2);
  assert.equal(planeDefault.counts.unmatchedPosts, 0);
});

test("a refusal status invalidates the slab window it matches", () => {
  // The refused slab step is a sample, invalidated and counted, and the
  // following step is valid, the same shape the plane rows pin.
  const refused = [
    { at: 10, dir: "out", kind: "slab", id: 11 },
    { at: 20, dir: "in", kind: "status", id: 11, ok: false },
    { at: 21, dir: "in", kind: "consumed", id: 11, ok: false, consumed: false },
    { at: 50, dir: "out", kind: "slab", id: 13 },
    { at: 62, dir: "in", kind: "consumed", id: 13, ok: true, consumed: true },
  ];
  const result = stepSamplesOf(refused, 0, "slab");
  assert.equal(result.samples.length, 2);
  assert.equal(result.samples[0].valid, false);
  assert.equal(result.samples[1].valid, true);
  assert.equal(result.samples[1].ms, 12);
  assert.equal(result.counts.refusals, 1);
});

test("takeStep matches only the post kind its caller names", async () => {
  // The stub page pattern the plane row uses. Appended events carry a
  // `plane` post and its consumed reply, so the default call pairs them,
  // and the same events at `slab` end the wait on no event, because the
  // named kind opens no window. Deleting the kind from the wait's find goes
  // red on the second call, which then pairs the plane post.
  const appended = [
    { at: 10, dir: "out", kind: "plane", id: 5 },
    { at: 30, dir: "in", kind: "consumed", id: 5, ok: true, consumed: true },
  ];
  const stubPage = () => {
    const page = {
      __mprEvents: [],
      evaluate(fn) {
        globalThis.window = page;
        return fn();
      },
      keyboard: { press: () => page.__mprEvents.push(...appended) },
      waitForFunction(fn, start) {
        globalThis.window = page;
        return Promise.resolve({ jsonValue: async () => fn(start) });
      },
    };
    return page;
  };
  try {
    const paired = await takeStep(stubPage());
    assert.equal(paired.ms, 20);
    await assert.rejects(takeStep(stubPage(), "slab"),
      /the step wait ended on no event/);
  } finally {
    delete globalThis.window;
  }
});

test("firstPlaneFailureOf names a refusal status, whatever id it carries, with its count", () => {
  // The early end happens because no consumed reply arrived, so the reason
  // must name the refusal status that ended the wait, not the missing
  // consumed reply every early end shares. The status id is not the stage
  // post's: the first plane matches no id, and the count is 1.
  const events = [
    { at: 10, dir: "out", kind: "stage", id: 1 },
    { at: 30, dir: "in", kind: "status", id: 9, ok: false },
  ];
  const failure = firstPlaneFailureOf(events);
  assert.equal(failure.reason, "the span carries a refusal status");
  assert.equal(failure.counts.refusals, 1);
  assert.equal(failure.counts.stale, 0);
  assert.match(failure.message,
    /^the first plane never completed: the span carries a refusal status/);
  assert.match(failure.message, /1 refusals and 0 stale replies/);
});

test("firstPlaneFailureOf names a stale discard with its count", () => {
  // A stale discard never produces a consumed reply either, so without the
  // ordering above it read as "consumed no facts reply" with no count.
  const events = [
    { at: 10, dir: "out", kind: "stage", id: 1 },
    { at: 30, dir: "in", kind: "consumed", id: 4, ok: true, consumed: false },
  ];
  const failure = firstPlaneFailureOf(events);
  assert.equal(failure.reason, "the span carries a stale reply");
  assert.equal(failure.counts.refusals, 0);
  assert.equal(failure.counts.stale, 1);
  assert.match(failure.message,
    /^the first plane never completed: the span carries a stale reply/);
  assert.match(failure.message, /0 refusals and 1 stale replies/);
});

test("stepFailureOf names the stale reply inside a window that never closed", () => {
  // A stale discard never closes the window: the matching consumed reply
  // never arrives, so the step ends with the window open and no sample
  // classified. The wait ends on that stale reply, the event takeStep hands
  // to the builder, and the reason names it, not the missing consumed reply
  // every early end shares. Its stale reply is counted where unmatchedPosts
  // is counted.
  const events = [
    { at: 10, dir: "out", kind: "plane", id: 5 },
    { at: 20, dir: "in", kind: "consumed", id: 5, ok: true, consumed: false },
  ];
  const failure = stepFailureOf(events, 0, events[1]);
  assert.equal(failure.reason, "the step wait ended on a stale reply");
  assert.equal(failure.counts.stale, 1);
  assert.equal(failure.counts.refusals, 0);
  assert.equal(failure.counts.unmatchedPosts, 1);
  assert.equal(failure.message,
    "the step's sample is invalid: the step wait ended on a stale reply"
    + ", 0 refusals and 1 stale replies");
});

test("stepFailureOf names a refusal whose id is not the post's", () => {
  // A status with another id is not this post's refusal: it cannot close
  // the window, and it is counted inside the window that never closed. The
  // wait ends on that status, so the reason names the refusal, wherever the
  // status falls against the windows.
  const events = [
    { at: 10, dir: "out", kind: "plane", id: 5 },
    { at: 20, dir: "in", kind: "status", id: 6, ok: false },
  ];
  const failure = stepFailureOf(events, 0, events[1]);
  assert.equal(failure.reason, "the step wait ended on a refusal status");
  assert.equal(failure.counts.refusals, 1);
  assert.equal(failure.counts.stale, 0);
  assert.equal(failure.counts.unmatchedPosts, 1);
  assert.equal(failure.message,
    "the step's sample is invalid: the step wait ended on a refusal status"
    + ", 1 refusals and 0 stale replies");
});

test("stepFailureOf names a refusal after a completed step", () => {
  // The wait checks a refusal before it looks for the matching consumed
  // reply, so a refusal that lands after the step's own reply ends the wait
  // even though the step completed. The reason still names that refusal,
  // and the classifier counts it, here outside every window because the
  // matching reply closed the step's own window first.
  const events = [
    { at: 10, dir: "out", kind: "plane", id: 5 },
    { at: 20, dir: "in", kind: "consumed", id: 5, ok: true, consumed: true },
    { at: 30, dir: "in", kind: "status", id: 9, ok: false },
  ];
  const failure = stepFailureOf(events, 0, events[2]);
  assert.equal(failure.reason, "the step wait ended on a refusal status");
  assert.equal(failure.counts.refusals, 1);
  assert.equal(failure.counts.stale, 0);
  assert.equal(failure.counts.unmatchedPosts, 0);
  assert.equal(failure.message,
    "the step's sample is invalid: the step wait ended on a refusal status"
    + ", 1 refusals and 0 stale replies");
});

test("stepFailureOf names a stale reply before the plane post", () => {
  // A stale reply can land before this step's post, a previous step's late
  // reply the page discards just after the baseline. The wait ends on it,
  // so the classifier must count it outside any window, as it already
  // counts a refusal there, and the reason must name it. Without the count
  // the message reports 0 stale replies for the exact event that ended the
  // wait.
  const events = [
    { at: 20, dir: "in", kind: "consumed", id: 4, ok: true, consumed: false },
  ];
  const failure = stepFailureOf(events, 0, events[0]);
  assert.equal(failure.reason, "the step wait ended on a stale reply");
  assert.equal(failure.counts.stale, 1);
  assert.equal(failure.counts.refusals, 0);
  assert.equal(failure.message,
    "the step's sample is invalid: the step wait ended on a stale reply"
    + ", 0 refusals and 1 stale replies");
});

test("stepFailureOf's fallback names a wait that ended on no event", () => {
  // The fallback is reached only when `ended` is absent, a wait whose poll
  // ended on no event at all, so the reason says that. The old fallback,
  // "no step sample was classified", stated something untrue whenever a
  // valid sample existed, and restoring it goes red here.
  const events = [
    { at: 10, dir: "out", kind: "plane", id: 5 },
    { at: 20, dir: "in", kind: "consumed", id: 5, ok: true, consumed: true },
  ];
  const failure = stepFailureOf(events, 0, null);
  assert.equal(failure.reason, "the step wait ended on no event");
  assert.equal(failure.counts.refusals, 0);
  assert.equal(failure.counts.stale, 0);
  assert.equal(failure.message,
    "the step's sample is invalid: the step wait ended on no event"
    + ", 0 refusals and 0 stale replies");
});

test("takeStep hands the event that ended its wait to the failure builder", async () => {
  // The stub page runs the wait's own callbacks in node against a stand-in
  // window, the pattern the installMprHooks row uses, so the hand-off is
  // proven without a browser. The keyboard appends the events the wait then
  // classifies, and the handle unwraps the poll's answer the way
  // Playwright's does. Deleting `outcome.ended` from the throw site goes red
  // here: the stale row's message then names no event at all, because an
  // unclosed window pushes no sample and the fallback fires, and the
  // refusal row's names a window cause. Either way the reason is not the
  // event the wait ended on, which is what the hand-off exists to name.
  const stubPage = (appended) => {
    // Two stubs exist beside each other, so each callback binds the
    // stand-in window to its own page before it runs, the way a real page's
    // realm would.
    const page = {
      __mprEvents: [],
      evaluate(fn) {
        globalThis.window = page;
        return fn();
      },
      keyboard: { press: () => page.__mprEvents.push(...appended) },
      waitForFunction(fn, start) {
        globalThis.window = page;
        return Promise.resolve({ jsonValue: async () => fn(start) });
      },
    };
    return page;
  };
  // A stale reply the page discarded from this step's own open window.
  const stalePage = stubPage([
    { at: 10, dir: "out", kind: "plane", id: 5 },
    { at: 20, dir: "in", kind: "consumed", id: 5, ok: true, consumed: false },
  ]);
  // A refusal status that closes the window, the id matching the post's.
  const refusalPage = stubPage([
    { at: 10, dir: "out", kind: "plane", id: 5 },
    { at: 20, dir: "in", kind: "status", id: 5, ok: false },
  ]);
  try {
    await assert.rejects(takeStep(stalePage), (error) => error.message
      === "the step's sample is invalid: the step wait ended on a stale reply"
      + ", 0 refusals and 1 stale replies");
    await assert.rejects(takeStep(refusalPage), (error) => error.message
      === "the step's sample is invalid: the step wait ended on a refusal status"
      + ", 1 refusals and 0 stale replies");
  } finally {
    delete globalThis.window;
  }
});

/** The stub page the commit-wait rows drive, the takeStep stub pattern with
 * the two pieces the commit adds: the change dispatch the second evaluate
 * runs, which appends the recorded events, and the `document` the waits
 * read the trap through. The fault paragraphs are the caller's, so a row
 * decides what the cell shows. */
function stubCommitPage(appended, faults = []) {
  const page = {
    __mprEvents: [],
    document: {
      querySelector: () => ({ value: "", dispatchEvent: () => {} }),
      querySelectorAll: (selector) => (selector === ".fault" ? faults : []),
    },
    evaluate(fn, ...args) {
      globalThis.window = page;
      globalThis.document = page.document;
      const value = fn(...args);
      // The commit's second evaluate is the change dispatch, the one that
      // takes the thickness argument, and that is the moment the page's
      // own route would post.
      if (args.length > 0) page.__mprEvents.push(...appended);
      return value;
    },
    waitForFunction(fn, start) {
      globalThis.window = page;
      globalThis.document = page.document;
      return Promise.resolve({ jsonValue: async () => fn(start) });
    },
  };
  return page;
}

/** The trap fault paragraph page.html's volumeTrap writes on every MPR
 * cell, the sentence both waits read. */
const trapFault = () => [{
  hidden: false,
  textContent: "The volume worker hit a trap, so this cell's plane stopped."
    + " Use the cell again to restart the volume route.",
}];

function deleteStubGlobals() {
  delete globalThis.window;
  delete globalThis.document;
}

test("commitSlabThickness pairs the slab post with its accepted consumed reply", async () => {
  // The stub page pattern the takeStep rows use. The change dispatch
  // appends one slab post and its consumed slabFacts reply, so the commit
  // resolves. Waiting on a plane post instead goes red on the first stub:
  // the named kind opens no window and the poll ends on no event. The
  // second stub pins the ok check in the wait's consumed match: a consumed
  // record that did not come from an accepted reply must not end the
  // commit as success, so the wait keeps waiting and ends on no event.
  const accepted = [
    { at: 10, dir: "out", kind: "slab", id: 9 },
    { at: 30, dir: "in", kind: "consumed", id: 9, ok: true, consumed: true },
  ];
  const unaccepted = [
    { at: 10, dir: "out", kind: "slab", id: 9 },
    { at: 30, dir: "in", kind: "consumed", id: 9, ok: false, consumed: true },
  ];
  try {
    await assert.doesNotReject(commitSlabThickness(stubCommitPage(accepted)));
    await assert.rejects(commitSlabThickness(stubCommitPage(unaccepted)),
      /the step wait ended on no event/);
  } finally {
    deleteStubGlobals();
  }
});

test("commitSlabThickness ends at once on a refusal status and on a stale discard", async () => {
  // The refusal closes the window, the wait ends on it and the failure
  // builder names it, the hand-off the step-wait row pins for takeStep. A
  // stale first slab, a reply the page discarded because the generation
  // moved under it, never closes the window, so without the stale branch
  // the commit ran the full 180 s against a silent page and the builder
  // saw no cause at all.
  const refusal = [
    { at: 10, dir: "out", kind: "slab", id: 9 },
    { at: 20, dir: "in", kind: "status", id: 9, ok: false, name: "slab-budget" },
  ];
  const stale = [
    { at: 10, dir: "out", kind: "slab", id: 9 },
    { at: 20, dir: "in", kind: "consumed", id: 8, ok: true, consumed: false },
  ];
  try {
    await assert.rejects(commitSlabThickness(stubCommitPage(refusal)), (error) => error.message
      === "the step's sample is invalid: the step wait ended on a refusal status"
      + ", 1 refusals and 0 stale replies");
    await assert.rejects(commitSlabThickness(stubCommitPage(stale)), (error) => error.message
      === "the step's sample is invalid: the step wait ended on a stale reply"
      + ", 0 refusals and 1 stale replies");
  } finally {
    deleteStubGlobals();
  }
});

test("commitSlabThickness ends early when the cell shows the worker trap", async () => {
  // The trap is page.html's volumeTrap sentence on the cell's fault
  // paragraph. A trapped worker answers nothing, so before this check the
  // commit ran out against a silent page, the unbuilt-core failure the
  // bench precondition exists to name. A shown fault that is not the trap
  // does not end the wait, which is what keeps the read from matching
  // every fault the page can show.
  const otherFault = [{ hidden: false, textContent: "The decode refused the frame." }];
  try {
    await assert.rejects(commitSlabThickness(stubCommitPage([], trapFault())),
      (error) => error.message
        === "the first slab never completed: the volume worker trapped"
        + " before any reply, the cell shows the worker trap fault");
    await assert.rejects(commitSlabThickness(stubCommitPage([], otherFault)),
      /the step wait ended on no event/);
  } finally {
    deleteStubGlobals();
  }
});

/** The stub facts page the first plane wait's rows drive: the wait polls
 * once and the recorded events answer it, so a stub is its events plus any
 * shown `.fault` paragraphs. Playwright keeps polling while the wait body
 * returns false and rejects on its timeout, so the stub rejects on a false
 * return too: a wait that never ended is a rejection, never an outcome. */
function stubFactsPage(appended, faults = []) {
  const page = {
    __mprEvents: appended,
    document: {
      querySelectorAll: (selector) => (selector === ".fault" ? faults : []),
    },
    evaluate(fn) {
      globalThis.window = page;
      globalThis.document = page.document;
      return fn();
    },
    waitForFunction(fn, start) {
      globalThis.window = page;
      globalThis.document = page.document;
      const value = fn(start);
      if (value === false) {
        return Promise.reject(new Error("the wait ran out against the page"));
      }
      return Promise.resolve({ jsonValue: async () => value });
    },
  };
  return page;
}

test("waitForFirstFacts resolves on the first consumed facts reply and ends on the worker trap", async () => {
  // The stub page pattern: the wait polls once and the recorded events
  // answer it. The healthy stub carries the stage post and its consumed
  // facts reply, so the wait resolves. The trapped stub shows the trap
  // fault, and the wait ends at once naming it, the unbuilt-core failure
  // that used to read as a 180 s timeout against a silent page.
  const healthy = [
    { at: 10, dir: "out", kind: "stage", id: 1 },
    { at: 40, dir: "in", kind: "consumed", id: 4, ok: true, consumed: true },
  ];
  try {
    await assert.doesNotReject(waitForFirstFacts(stubFactsPage(healthy)));
    await assert.rejects(waitForFirstFacts(stubFactsPage([], trapFault())),
      (error) => error.message
        === "the first plane never completed: the volume worker trapped"
        + " before any reply, the cell shows the worker trap fault");
  } finally {
    deleteStubGlobals();
  }
});

test("waitForFirstFacts ends at once on a refusal status and on a stale discard", async () => {
  // The refusal and stale branches are the two early ends the first plane
  // wait owns, the ones that keep a refused or a discarded first plane from
  // reading as the 180 s wait against a silent page. Two stubs on
  // stubFactsPage drive them, each carrying its ending event beside a fully
  // consumed reply: with the branch in place the wait rejects naming the
  // event through the pure builder, and with the branch removed the wait
  // either runs out against the page or resolves on the consumed reply, so
  // each stub goes red exactly when its branch is gone.
  const refusal = [
    { at: 5, dir: "out", kind: "stage", id: 1 },
    { at: 10, dir: "in", kind: "status", id: 4, ok: false, name: "tier-c-unavailable" },
    { at: 40, dir: "in", kind: "consumed", id: 5, ok: true, consumed: true },
  ];
  const stale = [
    { at: 5, dir: "out", kind: "stage", id: 1 },
    { at: 10, dir: "in", kind: "consumed", id: 4, ok: true, consumed: false },
    { at: 40, dir: "in", kind: "consumed", id: 5, ok: true, consumed: true },
  ];
  try {
    await assert.rejects(waitForFirstFacts(stubFactsPage(refusal)),
      (error) => error.message
        === "the first plane never completed: the span carries a refusal status"
        + ", 1 refusals and 0 stale replies");
    await assert.rejects(waitForFirstFacts(stubFactsPage(stale)),
      (error) => error.message
        === "the first plane never completed: the span carries a stale reply"
        + ", 0 refusals and 1 stale replies");
  } finally {
    deleteStubGlobals();
  }
});

test("ensureVolumeGlueBuilt checks the core modules the volume worker imports, by name", () => {
  // The volume worker's top-level imports, examples/folder-viewer/src/
  // volume-worker.js's five /lib/ocelli-core leaves, are what a fresh
  // worktree has not built. A missing one 404s inside the module worker,
  // the worker never evaluates and the page traps with no reply, which
  // read as a 180 s timeout. The precondition must name every module the
  // worker imports, so this row reads the worker's own import list and
  // fails when the two lists move apart, and it pins the build command the
  // refusal names.
  const worker = readFileSync(
    repoPath("examples", "folder-viewer", "src", "volume-worker.js"), "utf8",
  );
  const imported = [...worker.matchAll(/\/lib\/ocelli-core\/([a-z-]+\.js)/g)]
    .map((match) => match[1]);
  assert.ok(imported.length > 0, "the worker imports core leaf modules");
  assert.deepEqual([...new Set(imported)].sort(), [...VOLUME_WORKER_CORE_MODULES].sort());
  const source = readFileSync(
    new URL("../src/viewer_mpr_work.mjs", import.meta.url), "utf8",
  );
  const check = source.slice(source.indexOf("export async function ensureVolumeGlueBuilt"));
  assert.match(check, /for \(const name of VOLUME_WORKER_CORE_MODULES\)/);
  assert.match(check, /packages", "core", "dist", name/);
  assert.match(check, /npm run build --workspace @ocelli\/core in the repository/);
});

test("slabSelfTestOutcomeOf names the does-not-apply outcome only on tier C refused by name", () => {
  // A headless launch resolves tier C, which refuses every slab before
  // allocation, so the commit's failure is the subject's named answer
  // exactly when the tier reads C and the refusal is the worker's own
  // tier-c-unavailable. The outcome carries no figure and no samples: it
  // records nothing. The same refusal on a tier that draws slabs, a
  // different refusal on tier C and a refusal with no status record are
  // each the failure they were.
  const refusal = [
    { at: 10, dir: "out", kind: "slab", id: 9 },
    { at: 20, dir: "in", kind: "status", id: 9, ok: false, name: "tier-c-unavailable" },
  ];
  assert.deepEqual(slabSelfTestOutcomeOf(refusal, "C"), {
    applies: false,
    outcome: "does not apply on tier C",
    tier: "C",
    refusal: "tier-c-unavailable",
  });
  assert.equal(slabSelfTestOutcomeOf(refusal, "B"), null);
  const other = [
    { at: 10, dir: "out", kind: "slab", id: 9 },
    { at: 20, dir: "in", kind: "status", id: 9, ok: false, name: "slab-budget" },
  ];
  assert.equal(slabSelfTestOutcomeOf(other, "C"), null);
  assert.equal(slabSelfTestOutcomeOf([], "C"), null);
  // The self test must read the outcome through the pure helper before it
  // steps, so a self test that swallows the commit failure inline, or one
  // that reports the outcome after recording steps, goes red here.
  const source = readFileSync(
    new URL("../src/viewer_mpr_work.mjs", import.meta.url), "utf8",
  );
  const selfTest = source.slice(
    source.indexOf("export async function measureSlabStep"),
    source.indexOf("const baseline = await page.evaluate", source.indexOf("export async function measureSlabStep")),
  );
  assert.match(selfTest, /slabSelfTestOutcomeOf\(await readEvents\(page\), tier\)/);
  assert.match(selfTest, /applies: outcome\.applies/);
  assert.equal(selfTest.includes("step_ms"), false,
    "the outcome branch records no figure");
  // A commit failure that is not the tier C refusal is the failure it was,
  // so the self test rethrows it. A self test that returns a bare result in
  // place of the rethrow would exit 0 with no figure and no outcome, and
  // goes red here.
  assert.match(selfTest, /if \(outcome === null\) throw commitFailure;/);
});

test("the step runs classify each sample's tier and the slab run never steps the plane route", () => {
  // The per-sample tier is what keeps a figure from pooling samples from
  // mixed tiers into one median without saying so: replacing
  // samplesOfRunTier(samples, tiersPerSample) with a figure over the raw
  // samples, or with tiers[0] named for every sample, goes red here in
  // both step runs. The slab run must also name its post kind to both
  // takeStep and the classifier, because defaulting either to the plane
  // route measures the plane while the row claims the slab, and the audit
  // must classify slab posts for the same reason. Each run builds its
  // per-sample tier list through the pure helper, so the helper's own row
  // covers both runs.
  const source = readFileSync(
    new URL("../src/viewer_mpr_work.mjs", import.meta.url), "utf8",
  );
  const planeRun = source.slice(
    source.indexOf("async function runPlaneStep"),
    source.indexOf("export async function measureMprFirstPlane"),
  );
  assert.match(planeRun, /samplesOfRunTier\(samples, tiersPerSample\)/);
  assert.match(planeRun, /tiersPerSampleOf\(samples, tiers, stepsPerPage\)/);
  const slabRun = source.slice(
    source.indexOf("async function runSlabStep"),
    source.indexOf("export async function measureSlabStep"),
  );
  assert.match(slabRun, /samplesOfRunTier\(samples, tiersPerSample\)/);
  assert.match(slabRun, /tiersPerSampleOf\(samples, tiers, stepsPerPage\)/);
  assert.match(slabRun, /takeStep\(page, "slab"\)/);
  assert.match(slabRun, /stepSamplesOf\(await readEvents\(page\), baseline, "slab"\)/);
  assert.equal(slabRun.includes("takeStep(page)"), false,
    "the slab run names the slab post kind to its step wait");
});

test("tiersPerSampleOf names each sample with its page's tier, so mixed tiers cannot pool", () => {
  // Two pages of different tiers: page 0 resolved tier C and stepped twice,
  // page 1 resolved tier B and stepped twice, so the flat samples carry
  // page 0's twice then page 1's twice over a per-page count of 2. The
  // helper reads one tier per sample, C, C, B, B, so the classifier sees
  // both tiers and invalidates page 1's samples against the run's tier C.
  // A builder that labels every sample with the first page's tier, the
  // mutation the S1 ruling names, pools the mixed tiers into one figure and
  // goes red here, and both step runs build their list through it.
  const samples = [
    { ms: 10, valid: true }, { ms: 20, valid: true },
    { ms: 30, valid: true }, { ms: 40, valid: true },
  ];
  const tiers = tiersPerSampleOf(samples, ["C", "B"], 2);
  assert.deepEqual(tiers, ["C", "C", "B", "B"]);
  const run = samplesOfRunTier(samples, tiers);
  assert.equal(run.tier, "C");
  assert.equal(run.samples[0].valid, true);
  assert.equal(run.samples[1].valid, true);
  assert.equal(run.samples[2].valid, false);
  assert.equal(run.samples[2].reason, "the page resolved tier B against the run's tier C");
  assert.equal(run.samples[3].valid, false);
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

test("firstPlaneDetailOf builds the first plane's recorded detail from the run's samples", () => {
  // First-plane samples carry the per-page counts, so the audited totals
  // sum the samples. The builder is pure, so this row proves the detail
  // the recorded run writes without running that run, whose browser half
  // only the end-of-sprint batch reaches.
  const run = samplesOfRunTier(
    [
      { valid: true, ms: 10, counts: { refusals: 1, stale: 0 } },
      { valid: true, ms: 30, counts: { refusals: 0, stale: 2 } },
    ],
    ["C", "C"],
  );
  const detail = firstPlaneDetailOf({
    reported: "debug",
    pages: 2,
    run,
    workload: { count: 128, rows: 256, columns: 256, volumeBytes: MPR_VOLUME_BYTES },
  });
  assert.deepEqual(detail, {
    profile: "debug",
    pages: 2,
    samples_ms: [10, 30],
    refusals: 1,
    stale: 2,
    tier: "C",
    workload: { count: 128, rows: 256, columns: 256, volume_bytes: 16777216 },
  });
});

test("planeStepDetailOf sums the per-page audited counts, never the samples'", () => {
  // A step sample carries start, end, ms, valid and reason and no counts
  // field, so the audited totals come from the classifier results each page
  // returned. Summing a counts field off the samples throws a TypeError
  // inside the builder, the exact defect the recorded run carried: the line
  // ran after figureFromSamples succeeded, so the batch threw on the one
  // run that should have recorded a figure. Restoring that reduce here goes
  // red without the batch.
  const audited = stepSamplesOf([
    { at: 10, dir: "out", kind: "plane", id: 5 },
    { at: 20, dir: "in", kind: "consumed", id: 5, ok: true, consumed: true },
    { at: 30, dir: "out", kind: "plane", id: 6 },
    { at: 45, dir: "in", kind: "consumed", id: 6, ok: true, consumed: true },
  ], 0);
  assert.equal(audited.samples.length, 2);
  assert.ok(audited.samples.every((sample) => sample.valid),
    "the row's samples are valid, as a recorded run's must be");
  assert.ok(audited.samples.every((sample) => !("counts" in sample)),
    "a step sample carries no counts field");
  // A second page whose own audit counted a refusal outside any window.
  const second = stepSamplesOf([
    { at: 10, dir: "out", kind: "plane", id: 5 },
    { at: 20, dir: "in", kind: "consumed", id: 5, ok: true, consumed: true },
    { at: 30, dir: "in", kind: "status", id: 9, ok: false },
  ], 0);
  const run = samplesOfRunTier(
    [...audited.samples, ...second.samples],
    ["C", "C", "C"],
  );
  const detail = planeStepDetailOf({
    reported: "debug",
    pages: 2,
    stepsPerPage: 2,
    run,
    pageResults: [audited, second],
    workload: { count: 128, rows: 256, columns: 256, volumeBytes: MPR_VOLUME_BYTES },
  });
  assert.deepEqual(detail, {
    profile: "debug",
    pages: 2,
    steps_per_page: 2,
    samples_ms: [10, 15, 10],
    refusals: 1,
    stale: 0,
    tier: "C",
    workload: { count: 128, rows: 256, columns: 256, volume_bytes: 16777216 },
  });
});

test("each recorded run builds its detail through its pure builder", () => {
  // Re-inlining a counts reduce inside a recorded run goes red here, the
  // shape D1 took: the step samples carry no counts, so the inlined reduce
  // threw only in the batch, past every self test.
  const source = readFileSync(new URL("../src/viewer_mpr_work.mjs", import.meta.url), "utf8");
  assert.match(source, /detail: firstPlaneDetailOf\(/);
  const stepRun = source.slice(
    source.indexOf("async function runPlaneStep"),
    source.indexOf("export async function measureMprFirstPlane"),
  );
  assert.match(stepRun, /detail: planeStepDetailOf\(/);
  assert.equal(stepRun.includes("reduce"), false,
    "the step run sums counts through its builder, not inline");
  // F-253's slab step run is the same shape at the held thickness, and the
  // detail builder is the shared one, so re-inlining a counts reduce inside
  // the slab run goes red here too.
  const slabRun = source.slice(
    source.indexOf("async function runSlabStep"),
    source.indexOf("export async function measureSlabStep"),
  );
  assert.match(slabRun, /detail: planeStepDetailOf\(/);
  assert.equal(slabRun.includes("reduce"), false,
    "the slab step run sums counts through its builder, not inline");
});

test("the MPR page hooks wrap the page's own send, reply and plane-reply functions", () => {
  const source = installMprHooks.toString();
  assert.match(source, /window\.volumeSend/);
  assert.match(source, /window\.volumeReply/);
  assert.match(source, /window\.volumePlaneReply/);
  assert.match(source, /window\.volumeSlabReply/);
  assert.match(source, /__mprEvents/);
});

test("installMprHooks records the slab reply's consumption through the page's own handler", () => {
  // The slab hook is driven in node against a stand-in window, the pattern
  // the plane hook row uses. The page's real slab handler takes
  // `volumeSlabReply(vp, generation, fields, reply)`, page.html's
  // volumeSlabReply and its caller, so the reply is the fourth argument, and
  // an accepted reply rewrites the cell's `mprFacts` while a refused one
  // leaves it. Swapping the reply's position with a field's goes red here.
  const seen = [];
  const page = {
    volumeSend() { return "sent"; },
    volumeReply() { return "replied"; },
    volumePlaneReply() { return "planned"; },
    volumeSlabReply(vp, generation, fields, reply) {
      seen.push([generation, fields && fields.mode, reply && reply.id]);
      if (reply && reply.accept) vp.mprFacts = { generation: reply.id };
    },
  };
  const vp = { mprFacts: { generation: 0 } };
  globalThis.window = page;
  try {
    installMprHooks();
    const events = page.__mprEvents;
    page.volumeSend({ kind: "slab", id: 21 });
    page.volumeReply({ kind: "slabFacts", id: 21, ok: true });
    page.volumeSlabReply(vp, 1, { mode: "axial" }, { id: 21, ok: true, accept: true });
    page.volumeSlabReply(vp, 1, { mode: "axial" }, { id: 22, ok: false, accept: false });
    assert.deepEqual(seen, [
      [1, "axial", 21],
      [1, "axial", 22],
    ], "the hook forwards every argument the page's slab handler takes");
    assert.deepEqual(events.map((event) => [event.dir, event.kind, event.id]), [
      ["out", "slab", 21],
      ["in", "slabFacts", 21],
      ["in", "consumed", 21],
      ["in", "consumed", 22],
    ]);
    assert.equal(events[2].consumed, true, "an accepted reply changed the cell's facts");
    // A refused reply records ok false, so the step classifier's stale count,
    // which requires ok true, never mistakes it for a stale discard.
    assert.equal(events[3].ok, false);
    assert.equal(events[3].consumed, false);
  } finally {
    delete globalThis.window;
  }
});

test("installMprHooks records an accepted reply, a stale discard and a refusal as they arrive", () => {
  // The hook is driven in node against a stand-in window, so inverting the
  // comparison that decides consumed goes red here and not only in a live
  // run, where the same inversion records every accepted reply as stale,
  // ends every sample invalid and records no figure.
  // The plane post's callback passes the drawn record and the reply
  // separately. The facts event must keep the reply id and status while
  // the page uses the mode and index from the drawn record.
  const seen = [];
  const page = {
    volumeSend() { return "sent"; },
    volumeReply() { return "replied"; },
    // The page's own handler consumes a reply by writing the cell's facts,
    // so a reply that writes them is accepted and one that leaves them is
    // discarded as stale, the two outcomes the page's plane handler has.
    volumePlaneReply(vp, generation, drawn, reply) {
      seen.push([generation, drawn.mode, drawn.index, reply && reply.id]);
      if (reply && reply.accept) vp.mprFacts = { generation: reply.id, mode: drawn.mode, index: drawn.index };
    },
    // The hooks now also wrap the slab handler, so the stand-in page
    // declares it, doing nothing: this row drives the plane hook alone.
    volumeSlabReply() { return "slabbed"; },
  };
  const vp = { mprFacts: { generation: 0 } };
  globalThis.window = page;
  try {
    installMprHooks();
    const events = page.__mprEvents;
    page.volumeSend({ kind: "plane", id: 7 });
    page.volumeReply({ kind: "status", id: 9, ok: false });
    page.volumeReply({ kind: "status", id: 12, ok: false, name: "tier-c-unavailable" });
    page.volumePlaneReply(vp, 1, { mode: "axial", index: 10 }, { id: 7, ok: true, accept: true });
    page.volumePlaneReply(vp, 1, { mode: "axial", index: 11 }, { id: 8, ok: true, accept: false });
    assert.deepEqual(seen, [
      [1, "axial", 10, 7],
      [1, "axial", 11, 8],
    ], "the hook forwards every argument the page's handler takes");
    assert.deepEqual(events.map((event) => [event.dir, event.kind, event.id]), [
      ["out", "plane", 7],
      ["in", "status", 9],
      ["in", "status", 12],
      ["in", "consumed", 7],
      ["in", "consumed", 8],
    ]);
    assert.equal(events[1].ok, false, "a refusal status is recorded with its id");
    assert.equal(events[1].name, null,
      "a refusal without a name records null, not undefined");
    assert.equal(events[2].name, "tier-c-unavailable",
      "the named refusal's name reaches the record the tier C outcome reads");
    assert.equal(events[3].ok, true, "the accepted reply retains its own status");
    assert.equal(events[4].ok, true, "the stale reply retains its own status");
    assert.equal(events[3].consumed, true, "an accepted reply changed the cell's facts");
    assert.equal(events[4].consumed, false, "a reply the page discarded as stale did not");
    assert.deepEqual(vp.mprFacts, { generation: 7, mode: "axial", index: 10 },
      "the accepted reply's mode and index reach the page's handler");
  } finally {
    delete globalThis.window;
  }
});

test("each MPR runner is a thin wrapper that names its subject and self-tests", () => {
  for (const [file, id, measure] of [
    ["viewer_mpr_first_plane.mjs", "viewer\\.mpr_first_plane", "measureMprFirstPlane"],
    ["viewer_mpr_plane_step.mjs", "viewer\\.mpr_plane_step", "measureMprPlaneStep"],
    ["viewer_slab_step.mjs", "viewer\\.slab_step", "measureSlabStep"],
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

test("samplesOfRunTier invalidates a sample whose tier differs from the run's first sample", () => {
  const valid = (ms) => ({ valid: true, ms, counts: { refusals: 0, stale: 0 } });
  // The run's tier is the first sample's tier, and matching samples are kept.
  const same = samplesOfRunTier([valid(10), valid(20)], ["C", "C"]);
  assert.equal(same.tier, "C");
  assert.equal(same.samples[0].valid, true);
  assert.equal(same.samples[1].valid, true);
  // A later page on another tier is invalid, never kept.
  const mixed = samplesOfRunTier([valid(10), valid(20), valid(30)], ["C", "B", "C"]);
  assert.equal(mixed.tier, "C");
  assert.equal(mixed.samples[0].valid, true);
  assert.equal(mixed.samples[1].valid, false);
  assert.match(mixed.samples[1].reason, /tier B against the run's tier C/);
  assert.equal(mixed.samples[2].valid, true);
  // The first sample leads whatever tier it resolves.
  const leadsWithB = samplesOfRunTier([valid(10), valid(20)], ["B", "C"]);
  assert.equal(leadsWithB.tier, "B");
  assert.equal(leadsWithB.samples[1].valid, false);
  assert.match(leadsWithB.samples[1].reason, /tier C against the run's tier B/);
  // An already-invalid sample keeps its own reason and is not recounted.
  const refused = { valid: false, reason: "the span carries a refusal status",
    counts: { refusals: 1, stale: 0 } };
  const kept = samplesOfRunTier([valid(10), refused], ["C", "B"]);
  assert.equal(kept.samples[1].reason, "the span carries a refusal status");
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
    // D1: the run measures the tier it resolves and claims no other, and a
    // headless launch reaches only tier C on this host class.
    assert.match(row.definition,
      /a page whose tier differs from the run's first sample each invalidate the sample/);
    assert.equal(row.definition.includes("a tier other than the row's"), false,
      "no sentence claims a tier the runner does not observe");
    assert.match(row.note,
      /A headless launch resolves tier C, so this runner fills only the C row/);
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

test("the slab step subject's held thickness is a five-sample slab of the workload", () => {
  // The workload's Image Position z is the slice spacing times the index,
  // PS3.3 C.7.6.2.1.1, so the slices sit 1.0 mm apart along patient z. The
  // thick-slab inclusion rule, docs/lld/volumes.md "Thick slab", includes
  // every integer t whose abs(t * step_mm) is within half the thickness:
  // abs(t * 1.0) <= 2.5 gives t = -2 to 2, five samples. A held thickness
  // the admission refused would make the subject measure refusals instead
  // of slab steps. This row pins the thickness constant against the
  // inclusion rule with the 1.0 mm spacing it states here, a constant of
  // this row and not a value read back from the writer, so the writer's
  // own spacing is the geometricCtPart10 row's to catch.
  assert.equal(MPR_SLAB_THICKNESS_MM, 5.0);
  const sliceSpacingMm = 1.0;
  const included = [];
  for (let t = -5; t <= 5; t += 1) {
    if (Math.abs(t * sliceSpacingMm) <= MPR_SLAB_THICKNESS_MM / 2) included.push(t);
  }
  assert.deepEqual(included, [-2, -1, 0, 1, 2]);
  assert.equal(included.length, 5);
  // Twelve one-index steps from the volume's centre stay on the axis:
  // centre 64, last step 76, extent 128, the same walk the plane step rows
  // state.
  assert.ok(Math.floor(MPR_COUNT / 2) + MPR_STEPS_PER_PAGE < MPR_COUNT);
});

test("the F-253 slab step row is registered beside the plane step row with no threshold", () => {
  const registry = JSON.parse(
    readFileSync(new URL("../subjects.json", import.meta.url), "utf8"),
  );
  const row = registry.subjects.find((subject) => subject.id === "viewer.slab_step");
  assert.ok(row, "viewer.slab_step is registered in tools/bench/subjects.json");
  assert.equal(row.subject_story, "F-253");
  assert.deepEqual(row.dimensions, ["host", "profile", "series", "tier"]);
  // Tier C refuses every slab by name, so the row declares no C row to wait
  // for, D-07's "does not apply" answer the stack-pair row set the shape of.
  assert.deepEqual(row.tiers, ["A", "B"]);
  assert.equal(row.unit, "ms");
  assert.match(row.definition, /posts one slab message for a one-index step/);
  assert.match(row.definition, /matching slabFacts reply/);
  assert.match(row.definition, /the step issued only after the previous reply/);
  assert.match(row.definition, /12 one-index steps per page/);
  // One scalar figure for the one configuration the runner measures, never
  // a pooled median across configurations.
  assert.match(row.definition, /one figure for the one configuration the runner measures/);
  assert.match(row.definition, /No threshold\.$/);
  assert.match(row.note, /geometricCtPart10/);
  assert.match(row.note, /temporary directory/);
  assert.match(row.note, /no figure is recorded until the end-of-sprint batch/);
  assert.match(row.note, /Tier C refuses the slab by name, so this runner fills no C row/);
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


test("the acquired pair times mode 0 and mode 5 only from post to matched consumption", () => {
  const owner = { worker: 1, series: 2, seriesKey: `uid:${MPR_SERIES_UID}`, viewport: 0, generation: 2, residency: 11 };
  const events = (mode, index) => [
    { dir: "in", kind: "status", ok: false, at: 1 },
    { dir: "out", kind: "plane", mode, index, id: 3, ...owner, at: 5 },
    { dir: "in", kind: "facts", id: 3, ok: true, at: 8 },
    { dir: "in", kind: "consumed", id: 3, ok: true, consumed: true,
      mode, index, ...owner, acquiredIndex: index, at: 12 },
  ];
  const warm = acquiredStepOf(events(0, 48), 1, 0, 48).owner;
  for (const [mode, index] of [[0, 49], [5, 48.5], [5, 49]]) {
    assert.deepEqual(acquiredStepOf(events(mode, index), 1, mode, index, warm), {
      start: 5, end: 12, ms: 7, valid: true, reason: null, owner,
    });
  }
  const mistakenRoute = events(0, 49);
  refuses(() => acquiredStepOf(mistakenRoute, 1, 5, 49, warm), "plane identity");
  const wrongPhysicalIndex = events(5, 48.5);
  wrongPhysicalIndex[3].acquiredIndex = 49;
  refuses(() => acquiredStepOf(wrongPhysicalIndex, 1, 5, 48.5, warm), "plane identity");
  const extraPost = events(5, 48.5);
  extraPost.splice(2, 0, { ...extraPost[1], id: 4, at: 6 });
  refuses(() => acquiredStepOf(extraPost, 1, 5, 48.5, warm), '"unmatchedPosts":1');

  for (const [field, value] of Object.entries({
    worker: 2, series: 3, seriesKey: "uid:2.25.2169000109", generation: 3, residency: 12,
  })) {
    const differentReply = events(5, 48.5);
    differentReply[3][field] = value;
    refuses(() => acquiredStepOf(differentReply, 1, 5, 48.5, warm), "plane identity");
    // A replacement can be self-consistent within one timed step and
    // still be disqualified because that step changed the warm owner.
    differentReply[1][field] = value;
    refuses(() => acquiredStepOf(differentReply, 1, 5, 48.5, warm), `replaced the warm plane owner: ${field}`);
  }
});

test("the paired hooks qualify the actual Worker delivering the plane reply", () => {
  const outgoingWorker = {};
  const replacementWorker = {};
  const seriesKey = `uid:${MPR_SERIES_UID}`;
  const vp = { mprFacts: {}, mprSeriesKey: seriesKey, mprResidency: 11 };
  const page = {
    volumeSend() {},
    volumeReply(reply) {
      this.volumePlaneReply(vp, 2, { mode: "acquired", index: reply.index }, reply);
    },
    volumePlaneReply(cell, _generation, drawn) {
      cell.mprFacts = {};
      cell.mprShownStamp = { mode: 0, index: drawn.index };
    },
    volumeSlabReply() {},
  };
  globalThis.window = page;
  globalThis.volumeWorker = outgoingWorker;
  globalThis.viewports = [vp];
  globalThis.volumeSeriesIds = new Map([[seriesKey, 2]]);
  try {
    installMprHooks(true);
    function step(id, index, incomingWorker) {
      const baseline = page.__mprEvents.length;
      page.volumeSend({ kind: "plane", id, index, generation: 2, mode: 0, viewport: 0, series: 2 });
      page.volumeReply({ kind: "facts", id, index, generation: 2, viewport: 0, residencyId: 11, ok: true },
        incomingWorker);
      return baseline;
    }
    const warmStart = step(1, 48, outgoingWorker);
    const warm = acquiredStepOf(page.__mprEvents, warmStart, 0, 48).owner;
    const wrongWorker = step(2, 49, replacementWorker);
    refuses(() => acquiredStepOf(page.__mprEvents, wrongWorker, 0, 49, warm), "plane identity");
    globalThis.volumeWorker = replacementWorker;
    const newOwner = step(3, 50, replacementWorker);
    refuses(() => acquiredStepOf(page.__mprEvents, newOwner, 0, 50, warm), "replaced the warm plane owner: worker");
  } finally {
    delete globalThis.window;
    delete globalThis.volumeWorker;
    delete globalThis.viewports;
    delete globalThis.volumeSeriesIds;
  }
});
