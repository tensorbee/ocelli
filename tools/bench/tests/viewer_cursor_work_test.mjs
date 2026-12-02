// Hand checks for the F-252 cursor subjects, `viewer.cursor_stack_pair` and
// `viewer.cursor_mpr_preset`. These
// numbers are computed here, not copied from a run. The file does not launch
// a browser.

import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { spawnSync } from "node:child_process";
import { readFile, readdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { readFileSync } from "node:fs";
import test from "node:test";

import {
  cursorExchangeSamplesOf,
  cursorFailureOf,
  cursorRunnerOutcome,
  cursorSyncDetailOf,
  cursorSyncRunOf,
  CURSOR_EXCHANGES_PER_PAGE,
  CURSOR_PAGES,
  CURSOR_STACK_COUNT,
  CURSOR_STACK_SERIES_UID,
  ensureCursorWorkload,
  installCursorHooks,
  observeStackTier,
  stackSlicePart10,
  takeCursorExchange,
} from "../src/viewer_cursor_work.mjs";
import { acceptRecord } from "../src/record.mjs";
import { loadRegistry } from "../src/registry.mjs";
import { MEASURED, subjectState } from "../src/state.mjs";
import {
  MPR_COUNT,
  MPR_SERIES_UID,
  MPR_VOLUME_BYTES,
  tiersPerSampleOf,
} from "../src/viewer_mpr_work.mjs";
import { VOLUME_RESIDENCY_BYTES } from "../src/viewer_mpr_work.mjs";

function refuses(fn, text) {
  assert.throws(fn, (error) => error instanceof Error && String(error.message).includes(text));
}

/** Valid samples at the hand-chosen millisecond values. */
function samplesOf(values) {
  return values.map((ms) => ({ valid: true, ms }));
}

/** The audited counts at zero, the shape both exchange loops return. */
function zeroCounts() {
  return { refusedAnswers: 0, droppedAnswers: 0, workerRefusals: 0, unclosedExchanges: 0 };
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

test("the cursor workload is the MPR series plus a hand-computed stack series", () => {
  // The generator's contract: the F-203 geometric CT series of 128 axial
  // slices, plus one 8-slice sagittal stack series of the same 256 by 256
  // 16-bit image shape, both inside the residency budget.
  assert.equal(MPR_COUNT, 128);
  assert.equal(CURSOR_STACK_COUNT, 8);
  // 8 exchanges a page over 5 fresh pages, per configuration.
  assert.equal(CURSOR_EXCHANGES_PER_PAGE, 8);
  assert.equal(CURSOR_PAGES, 5);
  // The two series are distinct series in one Frame of Reference, PS3.3
  // C.7.4.1.1.1, so the /cursor route answers across them.
  assert.notEqual(CURSOR_STACK_SERIES_UID, MPR_SERIES_UID);
  assert.equal(CURSOR_STACK_SERIES_UID.length, MPR_SERIES_UID.length,
    "the two series UIDs keep the same text length, so the generator's UI padding is unchanged");
  assert.ok(MPR_VOLUME_BYTES < VOLUME_RESIDENCY_BYTES / 4,
    "the workload sits well inside the residency budget");
});

test("stackSlicePart10 writes the sagittal image plane geometry PS3.3 C.7.6.2.1.1 names", async () => {
  // PS3.3 C.7.6.2.1.1: Image Position (Patient) is the centre of the first
  // transmitted voxel, Image Orientation (Patient) is the first row and the
  // first column direction cosine, Pixel Spacing is row then column.
  //
  // The stack series is sagittal so the axial target's nearest slice moves
  // with the pointer's row: IOP `0\1\0\0\0\-1`, the columns running +y from
  // y 0 and the rows running -z from z 127, the same shape cursor.mjs's
  // fixtures use. Pixel Spacing 0.5 mm, so slice k of 256 rows covers z from
  // 127 down to 0: the first transmitted voxel's centre sits at z 127 and
  // the last row's centre at 127 - 0.5 * 255 = 0. IPP of slice k is
  // (8k, 0, 127), the planes at patient x = 8k, 8 mm apart, so a pointer
  // column landing exactly on a plane sits 0 mm from it, inside the 5 mm
  // display threshold, and the plane indexes 0 to 7 cover patient x 0 to 56,
  // inside the 128 mm extent the 256 columns at 0.5 mm span.
  const pixels = Buffer.alloc(256 * 256 * 2);
  const slice = stackSlicePart10({ index: 3, pixels, sopUid: "2.25.2169000303" });
  assert.equal(slice.subarray(128, 132).toString("ascii"), "DICM");
  // 8 * 3 = 24, the plane's patient x, and z 127, the first transmitted
  // voxel's centre.
  assert.equal(tagText(slice, 0x0020, 0x0032), "24\\0\\127");
  // Columns run +y, rows run -z.
  assert.equal(tagText(slice, 0x0020, 0x0037), "0\\1\\0\\0\\0\\-1");
  // Row spacing then column spacing, 0.5 mm each.
  assert.equal(tagText(slice, 0x0028, 0x0030), "0.5\\0.5");
  const first = stackSlicePart10({ index: 0, pixels, sopUid: "2.25.2169000300" });
  assert.equal(tagText(first, 0x0020, 0x0032), "0\\0\\127");
  // One Frame of Reference UID across both series, PS3.3 C.7.4.1.1.1, and
  // each series its own Series Instance UID.
  const axial = Buffer.alloc(256 * 256 * 2);
  const mprSlice = (await import("../src/viewer_mpr_work.mjs")).geometricCtPart10({
    index: 0, pixels: axial, sopUid: "2.25.21690001030",
  });
  assert.equal(tagText(first, 0x0020, 0x0052), tagText(mprSlice, 0x0020, 0x0052));
  assert.equal(tagText(first, 0x0020, 0x000e), CURSOR_STACK_SERIES_UID);
  assert.equal(tagText(mprSlice, 0x0020, 0x000e), MPR_SERIES_UID);
});

test("stackSlicePart10 refuses a slice without its index or without its pixel block", () => {
  const pixels = Buffer.alloc(256 * 256 * 2);
  refuses(() => stackSlicePart10({ index: -1, pixels, sopUid: "2.25.2169000300" }),
    "needs its stack index");
  refuses(() => stackSlicePart10({ pixels, sopUid: "2.25.2169000300" }),
    "needs its stack index");
  refuses(() => stackSlicePart10({ index: 0, pixels: Buffer.alloc(16), sopUid: "2.25.2169000300" }),
    "needs one 256 by 256 16-bit pixel block");
});

test("ensureCursorWorkload refuses an over-budget series before any directory or file exists", async () => {
  // The budget guard is the workload's own entry, raised through the MPR
  // workload maker before the stack series writes a file, so an over-budget
  // series never reaches a viewer. The makers are recorded, never real.
  const made = [];
  const recordingMkdtemp = async (prefix) => {
    made.push(prefix);
    return `${prefix}recording`;
  };
  const written = [];
  const recordingWrite = async (path) => { written.push(path); };
  await assert.rejects(
    () => ensureCursorWorkload({
      mpr: { bytes: VOLUME_RESIDENCY_BYTES + 1, mkdtemp: recordingMkdtemp, writeFile: recordingWrite },
      writeFile: recordingWrite,
    }),
    /exceed the residency budget/,
  );
  assert.equal(made.length, 0, "no directory is created");
  assert.equal(written.length, 0, "no file is written");
});

test("ensureCursorWorkload removes the whole workload when a stack write fails part way", async () => {
  // A stack-series write that fails after three files, a full disk being the
  // likely case on this host, must leave no ocelli-mpr-* directory behind:
  // the workload exists only inside the runner. The row removes what it made
  // in a finally, so a failing assertion on this red path never leaks it.
  const made = [];
  const recordingMkdtemp = async (prefix) => {
    const dir = await mkdtemp(prefix);
    made.push(dir);
    return dir;
  };
  let stackWrites = 0;
  const realWrite = writeFile;
  const failingStackWrite = async (path, data) => {
    if (String(path).includes("cursor-")) {
      stackWrites += 1;
      if (stackWrites === 4) throw new Error("injected stack write failure");
    }
    return realWrite(path, data);
  };
  try {
    await assert.rejects(
      () => ensureCursorWorkload({
        mpr: { mkdtemp: recordingMkdtemp, writeFile: failingStackWrite },
        writeFile: failingStackWrite,
      }),
      /injected stack write failure/,
    );
    assert.equal(stackWrites, 4, "the injected failure fired after three stack files");
    assert.equal(made.length, 1, "exactly one directory was created");
    await assert.rejects(readdir(made[0]), { code: "ENOENT" },
      "the whole workload directory is removed");
  } finally {
    if (made.length > 0) await rm(made[0], { recursive: true, force: true });
  }
});

test("ensureCursorWorkload writes the series it declares, in one temporary directory", async () => {
  const workload = await ensureCursorWorkload();
  try {
    const names = (await readdir(workload.dir)).sort();
    assert.equal(names.length, MPR_COUNT + CURSOR_STACK_COUNT);
    assert.equal(names[0], "cursor-0000.dcm");
    assert.equal(names[CURSOR_STACK_COUNT], "mpr-0000.dcm");
    const bytes = await readFile(`${workload.dir}/cursor-0003.dcm`);
    assert.equal(bytes.subarray(128, 132).toString("ascii"), "DICM");
    assert.equal(tagText(bytes, 0x0020, 0x0052), tagText(
      await readFile(`${workload.dir}/mpr-0000.dcm`), 0x0020, 0x0052));
    assert.equal(workload.volumeBytes, MPR_VOLUME_BYTES);
    assert.equal(workload.stackCount, CURSOR_STACK_COUNT);
    assert.equal(workload.stackSeriesUid, CURSOR_STACK_SERIES_UID);
  } finally {
    await rm(workload.dir, { recursive: true, force: true });
  }
});

/** A stand-in window carrying the page's own cursor functions, so the hook
 * driver runs in node the way installMprHooks' row does. */
function stubWindow(overrides = {}) {
  const page = {
    cursorStampHolds: overrides.cursorStampHolds
      ?? ((record, vp) => Boolean(vp.mprShownStamp)
        && record.mode === vp.mprShownStamp.mode && record.index === vp.mprShownStamp.index),
    cursorExchange: overrides.cursorExchange ?? ((want) => want.flight ?? null),
    cursorReply() {},
    applyCursorMpr() {},
    drawCursor() {},
    volumeReply() {},
    __cursorEvents: [],
    ...overrides,
  };
  return page;
}

function driveHooks(page, body) {
  globalThis.window = page;
  try {
    installCursorHooks();
    return body(page);
  } finally {
    delete globalThis.window;
  }
}

test("installCursorHooks wraps the page's own exchange, reply, apply, draw and volume-reply functions", () => {
  const source = installCursorHooks.toString();
  assert.match(source, /window\.cursorExchange/);
  assert.match(source, /window\.cursorReply/);
  assert.match(source, /window\.applyCursorMpr/);
  assert.match(source, /window\.drawCursor/);
  assert.match(source, /window\.volumeReply/);
  assert.match(source, /__cursorEvents/);
  assert.match(source, /cursorStampHolds/,
    "the mpr hook reads the stamp through the page's own rule, never a copy");
});

test("installCursorHooks records an exchange only when the page's async flight resolves truthy", async () => {
  // The page's cursorExchange is async, so its return is a Promise and
  // never the flight itself, page.html's cursorExchange: a call that
  // resolves null, an early return's sweep, or false, a dead ticket's, is
  // not an exchange and records nothing. The stub is async the way the
  // page's function is, so a hook that checks the unresolved value
  // records both calls and this row goes red. The span's start is stamped
  // at the hook's entry, immediately before the send, so the kept event's
  // stamp sits at or before the stub's own send stamp.
  const sentAt = [];
  const page = stubWindow({
    cursorExchange: async (want) => {
      sentAt.push(performance.now());
      return want.flight ?? null;
    },
  });
  driveHooks(page, () => {
    page.cursorExchange({ cell: 0 });
    page.cursorExchange({ cell: 0, flight: true });
  });
  await new Promise((resolve) => setImmediate(resolve));
  // S2, review pass 2: the falsy flight's entry is marked `kept: false` and
  // stays in the append-only log, and the classifier skips it, so no
  // sample and no window comes from it.
  const exchanges = page.__cursorEvents.filter((event) => event.kind === "exchange");
  assert.equal(exchanges.length, 2, "the log is append-only, both entries stay");
  assert.equal(exchanges[0].kept, false, "a resolved null is marked, not an exchange");
  assert.equal(exchanges[1].kept === undefined, true, "a kept exchange carries no mark");
  const audited = cursorExchangeSamplesOf(page.__cursorEvents, [1], 0);
  assert.equal(audited.samples.length, 0, "a resolved null opens no window");
  assert.deepEqual(audited.counts, {
    refusedAnswers: 0, droppedAnswers: 0, workerRefusals: 0, unclosedExchanges: 1,
  });
  assert.ok(exchanges[1].at <= sentAt[1],
    "the span starts immediately before the request is sent");
});

test("installCursorHooks records a stack reply's kept, refused and dropped targets", () => {
  const page = stubWindow();
  driveHooks(page, () => {
    // A kept answer, a route refusal and a stale target: the first's load
    // token holds, the second's answer is refused, the third's view index
    // moved since the request, the page's own commit-rule inputs.
    page.cursorReply(
      { targets: [
        { cell: 1, shown: 4, x: 12.5, y: 20.5 },
        { cell: 2, shown: 3, refused: "threshold" },
        { cell: 3, shown: 9, x: 1, y: 1 },
      ] },
      [
        { vp: { cell: 1, loadToken: 7, viewIndex: 2 }, shown: 2, loadToken: 7, viewIndex: 2 },
        { vp: { cell: 2, loadToken: 7, viewIndex: 3 }, shown: 3, loadToken: 7, viewIndex: 3 },
        { vp: { cell: 3, loadToken: 7, viewIndex: 5 }, shown: 4, loadToken: 7, viewIndex: 4 },
      ],
      11,
    );
  });
  const event = page.__cursorEvents.find((candidate) => candidate.kind === "stack");
  assert.equal(event.ticket, 11);
  assert.equal(event.targets.length, 3);
  assert.deepEqual(
    event.targets.map((entry) => [entry.cell, entry.loadTokenHeld, entry.viewIndexHeld]),
    [[1, true, true], [2, true, true], [3, true, false]],
  );
  assert.equal(event.targets[0].answer.shown, 4);
  assert.equal(event.targets[1].answer.refused, "threshold");
});

test("installCursorHooks reads the mpr stamp through the page's own cursorStampHolds", () => {
  const page = stubWindow();
  driveHooks(page, () => {
    page.applyCursorMpr(
      { ok: true, targets: [
        { cell: 1, status: "moved", movedIndex: 10, mode: "axial", index: 2, residencyId: "r1" },
        { cell: 2, status: "edge", pageX: 1, pageY: 2, mode: "axial", index: 2, residencyId: "r1" },
        { cell: 3, status: "moved", movedIndex: 4, mode: "axial", index: 2, residencyId: "r1" },
      ] },
      [
        { vp: { cell: 1, mprResidency: "r1", mprShownStamp: { mode: "axial", index: 2 } } },
        { vp: { cell: 2, mprResidency: "r9", mprShownStamp: { mode: "axial", index: 2 } } },
        // The third cell's stamp names another mode, so the page's own
        // cursorStampHolds refuses it and the hook must record that refusal,
        // not a stamp held.
        { vp: { cell: 3, mprResidency: "r1", mprShownStamp: { mode: "coronal", index: 2 } } },
      ],
      12,
    );
  });
  const event = page.__cursorEvents.find((candidate) => candidate.kind === "mpr");
  assert.deepEqual(
    event.targets.map((entry) => [entry.cell, entry.stampHeld, entry.residencyHeld]),
    [[1, true, true], [2, true, false], [3, false, true]],
  );
});

test("installCursorHooks records a worker refusal with its verdict and not a facts reply", () => {
  const page = stubWindow();
  driveHooks(page, () => {
    page.volumeReply({ kind: "status", id: 9, ok: false });
    page.volumeReply({ kind: "facts", id: 8, ok: true });
  });
  const status = page.__cursorEvents.filter((candidate) => candidate.kind === "workerStatus");
  assert.equal(status.length, 1, "a facts reply is not a status");
  assert.equal(status[0].ok, false);
});

test("installCursorHooks records the draw when the cell's cursor layer holds the glyph", () => {
  // The span's end is the layer holding the drawn glyph, so the draw event
  // is recorded by the layer's own replaceChildren landing nodes, not at
  // the drawCursor call. The stub's drawCursor stands in for the page's
  // loadLibrary callback, which lands the two full-span lines and the
  // point through the layer's own replaceChildren, page.html's drawCursor.
  const layer = { replaceChildren(...nodes) { this.nodes = nodes; } };
  const vp = { cell: 2, dom: { cursor: layer } };
  const page = stubWindow({
    drawCursor: (target) => { target.dom.cursor.replaceChildren({}); },
  });
  driveHooks(page, () => {
    page.drawCursor(vp, 10, 20, 13);
  });
  const drawn = page.__cursorEvents.filter((event) => event.kind === "drawn");
  assert.equal(drawn.length, 1);
  assert.equal(drawn[0].cell, 2);
  assert.equal(layer.nodes.length, 1, "the glyph the event names is in the layer");
});

test("installCursorHooks stamps the draw's ticket on the cursor layer and the draw records it", () => {
  // S3, review pass 3: the pairing is by flight, so the draw must carry
  // the ticket the page drew it under. The hook stamps the ticket the
  // drawCursor call hands it onto the layer before the page's callback
  // lands the glyph, and the layer's own replaceChildren records the draw
  // with that stamp. The call carries ticket 13, so the drawn event names
  // 13 and the layer holds the stamp.
  const layer = { replaceChildren(...nodes) { this.nodes = nodes; } };
  const vp = { cell: 2, dom: { cursor: layer } };
  const page = stubWindow({
    drawCursor: (target) => { target.dom.cursor.replaceChildren({}); },
  });
  driveHooks(page, () => {
    page.drawCursor(vp, 10, 20, 13);
  });
  const drawn = page.__cursorEvents.find((event) => event.kind === "drawn");
  assert.equal(drawn.ticket, 13,
    "the draw records the ticket the call drew under");
  assert.equal(layer.__cursorTicket, 13,
    "the layer carries the call's ticket stamp");
});

test("installCursorHooks records no draw when the callback clears or returns before the layer holds a glyph", () => {
  // drawCursor returns early on a missing layer or a cleared toggle, and
  // its loadLibrary callback bails on a moved ticket, a remote or signal
  // cell, an empty box or no lines, clearing the layer through
  // replaceChildren with no node. Neither is a draw, so neither records,
  // and the sample waits or is invalid with a named cause.
  const cleared = { cell: 1, dom: { cursor: { replaceChildren(...nodes) { this.nodes = nodes; } } } };
  const untouched = { cell: 2, dom: { cursor: { replaceChildren(...nodes) { this.nodes = nodes; } } } };
  const page = stubWindow({
    drawCursor: (target) => {
      if (target.cell === 1) target.dom.cursor.replaceChildren();
    },
  });
  driveHooks(page, () => {
    page.drawCursor(cleared, 1, 2, 13);
    page.drawCursor(untouched, 1, 2, 14);
  });
  assert.equal(page.__cursorEvents.filter((event) => event.kind === "drawn").length, 0,
    "an early return or a callback bail is not a draw");
  assert.equal(cleared.dom.cursor.nodes.length, 0);
  assert.equal(untouched.dom.cursor.nodes, undefined);
});

test("cursorExchangeSamplesOf pairs each exchange with the draws of all its expected cells", () => {
  // Two serial exchanges over two expected cells. The first opens at 10,
  // its targets draw at 30 and 32, so the sample is 22 ms. The second opens
  // at 40 and closes at 45, 5 ms. Hand-computed from the event stamps.
  const events = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "stack", ticket: 1, targets: [] },
    { at: 30, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
    { at: 32, dir: "in", kind: "drawn", cell: 2, ticket: 1 },
    { at: 40, dir: "out", kind: "exchange" },
    { at: 41, dir: "in", kind: "mpr", ticket: 2, targets: [] },
    { at: 44, dir: "in", kind: "drawn", cell: 1, ticket: 2 },
    { at: 45, dir: "in", kind: "drawn", cell: 2, ticket: 2 },
  ];
  const result = cursorExchangeSamplesOf(events, [1, 2], 0);
  assert.equal(result.samples.length, 2);
  assert.equal(result.samples[0].start, 10);
  assert.equal(result.samples[0].end, 32);
  assert.equal(result.samples[0].ms, 22);
  assert.equal(result.samples[0].valid, true);
  assert.equal(result.samples[1].ms, 5);
  assert.equal(result.samples[1].valid, true);
  assert.deepEqual(result.counts, {
    refusedAnswers: 0, droppedAnswers: 0, workerRefusals: 0, unclosedExchanges: 0,
  });
});

test("cursorExchangeSamplesOf closes a window on one expected cell alone", () => {
  const events = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "stack", ticket: 1, targets: [] },
    { at: 20, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
  ];
  const result = cursorExchangeSamplesOf(events, [1], 0);
  assert.equal(result.samples.length, 1);
  assert.equal(result.samples[0].ms, 10);
  assert.equal(result.samples[0].valid, true);
});

test("a refused answer or a dropped answer invalidates the exchange's sample", () => {
  const refused = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "stack", ticket: 1, targets: [
      { cell: 1, loadTokenHeld: true, viewIndexHeld: true, answer: { cell: 1, shown: 3, refused: "threshold" } },
    ] },
    { at: 20, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
  ];
  const refusedResult = cursorExchangeSamplesOf(refused, [1], 0);
  assert.equal(refusedResult.samples.length, 1);
  assert.equal(refusedResult.samples[0].valid, false);
  assert.match(refusedResult.samples[0].reason, /refused/);
  assert.equal(refusedResult.counts.refusedAnswers, 1);
  // The mpr shape: a threshold or outside flag refuses the draw.
  const mprRefused = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "mpr", ticket: 1, targets: [
      { cell: 1, stampHeld: true, residencyHeld: true,
        record: { cell: 1, status: "edge", threshold: true, pageX: 1, pageY: 2 } },
    ] },
    { at: 20, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
  ];
  const mprResult = cursorExchangeSamplesOf(mprRefused, [1], 0);
  assert.equal(mprResult.samples[0].valid, false);
  assert.match(mprResult.samples[0].reason, /refused/);
  assert.equal(mprResult.counts.refusedAnswers, 1);
  const dropped = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "stack", ticket: 1, targets: [
      { cell: 1, loadTokenHeld: false, viewIndexHeld: true, answer: { cell: 1, shown: 3, x: 1, y: 2 } },
    ] },
    { at: 20, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
  ];
  const droppedResult = cursorExchangeSamplesOf(dropped, [1], 0);
  assert.equal(droppedResult.samples[0].valid, false);
  assert.match(droppedResult.samples[0].reason, /dropped as stale/);
  assert.equal(droppedResult.counts.droppedAnswers, 1);
});

test("a stack answer without a finite point, without its cell or without a shown index is dropped", () => {
  const build = (answer, held) => [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "stack", ticket: 1, targets: [
      { cell: 1, loadTokenHeld: held, viewIndexHeld: true, answer },
    ] },
  ];
  const noPoint = cursorExchangeSamplesOf(
    build({ cell: 1, shown: 3, x: "NaN", y: 2 }, true), [1], 0);
  assert.equal(noPoint.counts.droppedAnswers, 1);
  const wrongCell = cursorExchangeSamplesOf(
    build({ cell: 9, shown: 3, x: 1, y: 2 }, true), [1], 0);
  assert.equal(wrongCell.counts.droppedAnswers, 1);
  const noShown = cursorExchangeSamplesOf(
    build({ cell: 1, x: 1, y: 2 }, true), [1], 0);
  assert.equal(noShown.counts.droppedAnswers, 1);
  const noAnswer = cursorExchangeSamplesOf(
    build(null, true), [1], 0);
  assert.equal(noAnswer.counts.droppedAnswers, 1);
});

test("an mpr record without its stamp or its residency is dropped", () => {
  const build = (target) => [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "mpr", ticket: 1, targets: [target] },
  ];
  const noStamp = cursorExchangeSamplesOf(build(
    { cell: 1, stampHeld: false, residencyHeld: true,
      record: { cell: 1, status: "moved", movedIndex: 4 } }), [1], 0);
  assert.equal(noStamp.counts.droppedAnswers, 1);
  const noResidency = cursorExchangeSamplesOf(build(
    { cell: 1, stampHeld: true, residencyHeld: false,
      record: { cell: 1, status: "moved", movedIndex: 4 } }), [1], 0);
  assert.equal(noResidency.counts.droppedAnswers, 1);
  const noRecord = cursorExchangeSamplesOf(build(
    { cell: 1, stampHeld: true, residencyHeld: true, record: null }), [1], 0);
  assert.equal(noRecord.counts.droppedAnswers, 1);
});

test("a stack target whose view index moved since the request is dropped", () => {
  // The stack commit rule reads both holds at reply time, page.html's
  // cursorReply: a target whose view index moved since the request is
  // stale even when its answer is otherwise keepable, so the load-token
  // hold alone does not keep it.
  const events = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "stack", ticket: 1, targets: [
      { cell: 1, loadTokenHeld: true, viewIndexHeld: false,
        answer: { cell: 1, shown: 5, x: 1, y: 2 } },
    ] },
    { at: 20, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
  ];
  const result = cursorExchangeSamplesOf(events, [1], 0);
  assert.equal(result.samples[0].valid, false);
  assert.match(result.samples[0].reason, /dropped as stale/);
  assert.equal(result.counts.droppedAnswers, 1);
});

test("an mpr record the extent marks outside refuses the draw", () => {
  // The mpr commit rule refuses on the threshold flag or the outside flag,
  // the plan's refused answer: the extent answer names outside and draws
  // nothing, so the sample is invalid with the refused reason and counted.
  const events = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "mpr", ticket: 1, targets: [
      { cell: 1, stampHeld: true, residencyHeld: true,
        record: { cell: 1, status: "kept", outside: true, pageX: 1, pageY: 2 } },
    ] },
    { at: 20, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
  ];
  const result = cursorExchangeSamplesOf(events, [1], 0);
  assert.equal(result.samples[0].valid, false);
  assert.match(result.samples[0].reason, /refused/);
  assert.equal(result.counts.refusedAnswers, 1);
});

test("an mpr moved record without a finite moved index is dropped", () => {
  // The moved answer's commit moves the plane to movedIndex, so a moved
  // record whose moved index is not finite cannot commit and is stale, the
  // page's own finiteness check beside the move.
  const events = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "mpr", ticket: 1, targets: [
      { cell: 1, stampHeld: true, residencyHeld: true,
        record: { cell: 1, status: "moved", movedIndex: "10" } },
    ] },
    { at: 20, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
  ];
  const result = cursorExchangeSamplesOf(events, [1], 0);
  assert.equal(result.samples[0].valid, false);
  assert.match(result.samples[0].reason, /dropped as stale/);
  assert.equal(result.counts.droppedAnswers, 1);
});

test("a worker refusal inside the window invalidates the sample and one outside is counted", () => {
  const inside = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "workerStatus", ok: false },
    { at: 14, dir: "in", kind: "stack", ticket: 1, targets: [] },
    { at: 20, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
  ];
  const insideResult = cursorExchangeSamplesOf(inside, [1], 0);
  assert.equal(insideResult.samples[0].valid, false);
  assert.match(insideResult.samples[0].reason, /worker status/);
  assert.equal(insideResult.counts.workerRefusals, 1);
  const outside = [
    { at: 1, dir: "in", kind: "workerStatus", ok: false },
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "stack", ticket: 1, targets: [] },
    { at: 20, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
  ];
  const outsideResult = cursorExchangeSamplesOf(outside, [1], 0);
  assert.equal(outsideResult.samples[0].valid, true,
    "a refusal before the exchange opened is not the exchange's");
  assert.equal(outsideResult.counts.workerRefusals, 1);
});

test("an exchange another exchange replaces never closes and is counted", () => {
  // The first exchange opens over two expected cells, only one of which
  // draws before the newer exchange opens, so its window never closed and
  // the replacement ends it invalid.
  const events = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 11, dir: "in", kind: "stack", ticket: 1, targets: [] },
    { at: 12, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
    { at: 14, dir: "out", kind: "exchange" },
    { at: 15, dir: "in", kind: "stack", ticket: 2, targets: [] },
    { at: 20, dir: "in", kind: "drawn", cell: 1, ticket: 2 },
    { at: 22, dir: "in", kind: "drawn", cell: 2, ticket: 2 },
  ];
  const result = cursorExchangeSamplesOf(events, [1, 2], 0);
  assert.equal(result.samples.length, 2);
  assert.equal(result.samples[0].valid, false);
  assert.match(result.samples[0].reason, /replaced/);
  assert.equal(result.samples[1].valid, true);
  assert.equal(result.counts.unclosedExchanges, 1);
});

test("an exchange whose window never closed is counted and produces no sample", () => {
  const events = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 11, dir: "in", kind: "stack", ticket: 1, targets: [] },
    { at: 12, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
  ];
  const result = cursorExchangeSamplesOf(events, [1, 2], 0);
  assert.equal(result.samples.length, 0);
  assert.equal(result.counts.unclosedExchanges, 1);
});

test("the baseline keeps events before it out of the audit", () => {
  const events = [
    { at: 1, dir: "out", kind: "exchange" },
    { at: 2, dir: "in", kind: "drawn", cell: 1 },
    { at: 10, dir: "out", kind: "exchange" },
    { at: 11, dir: "in", kind: "stack", ticket: 1, targets: [] },
    { at: 12, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
  ];
  const result = cursorExchangeSamplesOf(events, [1], 2);
  assert.equal(result.samples.length, 1);
  assert.equal(result.samples[0].start, 10);
});

test("a falsy flight's exchange is marked, never spliced, so the baseline keeps the live exchange", async () => {
  // S2, review pass 2, the reviewer's splice scenario: exchange 1's stack
  // flight dies, the wait reads its baseline with the dead exchange in the
  // log, exchange 2 opens and its target draws, and only then does the
  // dead flight resolve false. A hook that splices the falsy resolution's
  // entry out removes it from before the baseline and shifts every later
  // entry across it, so the wait's slice holds the draw with no exchange
  // and the live sample is lost. The log is append-only: the hook marks
  // the entry it resolved falsy and the classifier skips a marked entry,
  // pairing the live exchange with its draw.
  const layer = { replaceChildren() {} };
  let releaseDead;
  const page = stubWindow({
    cursorExchange: (want) => want.n === 1
      ? new Promise((resolve) => { releaseDead = () => resolve(false); })
      : Promise.resolve(true),
    drawCursor: (target) => { target.dom.cursor.replaceChildren({}); },
  });
  let baseline;
  driveHooks(page, () => {
    page.cursorExchange({ n: 1 });
    // The wait's baseline, read with the dead exchange already in the log
    // and before the live exchange or the falsy resolution.
    baseline = page.__cursorEvents.length;
    page.cursorExchange({ n: 2 });
    // The reply the live exchange's window adopts its flight's ticket
    // from, and the draw under that ticket, S3 review pass 3.
    page.cursorReply(
      { targets: [{ cell: 1, shown: 1, x: 5, y: 6 }] },
      [{ vp: { cell: 1, loadToken: 1, viewIndex: 1 }, loadToken: 1, viewIndex: 1, shown: true }],
      7,
    );
    page.drawCursor({ cell: 1, dom: { cursor: layer } }, 1, 2, 7);
    releaseDead();
  });
  await new Promise((resolve) => setImmediate(resolve));
  const kept = page.__cursorEvents.filter((event) => event.kind === "exchange");
  assert.equal(kept.length, 2, "the log is append-only, the falsy flight's entry stays");
  assert.equal(kept[0].kept, false, "the falsy flight's entry is marked, not removed");
  assert.equal(kept[1].kept === undefined, true, "a kept exchange carries no mark");
  const result = cursorExchangeSamplesOf(page.__cursorEvents, [1], baseline);
  assert.equal(result.samples.length, 1, "the live exchange survives the late falsy resolution");
  assert.equal(result.samples[0].valid, true);
  assert.equal(result.counts.unclosedExchanges, 0);
  // A falsy flight inside the audit range opens no window either: its
  // marked entry is skipped, so the live exchange's window is its own.
  let releaseSecond;
  const pageTwo = stubWindow({
    cursorExchange: (want) => want.n === 1
      ? new Promise((resolve) => { releaseSecond = () => resolve(false); })
      : Promise.resolve(true),
    drawCursor: (target) => { target.dom.cursor.replaceChildren({}); },
  });
  driveHooks(pageTwo, () => {
    pageTwo.cursorExchange({ n: 1 });
    releaseSecond();
    pageTwo.cursorExchange({ n: 2 });
    pageTwo.cursorReply(
      { targets: [{ cell: 1, shown: 1, x: 5, y: 6 }] },
      [{ vp: { cell: 1, loadToken: 1, viewIndex: 1 }, loadToken: 1, viewIndex: 1, shown: true }],
      7,
    );
    pageTwo.drawCursor({ cell: 1, dom: { cursor: { replaceChildren() {} } } }, 1, 2, 7);
  });
  await new Promise((resolve) => setImmediate(resolve));
  const inside = cursorExchangeSamplesOf(pageTwo.__cursorEvents, [1], 0);
  assert.equal(inside.samples.length, 1);
  assert.equal(inside.samples[0].valid, true,
    "the marked entry opens no window, the live exchange's window is its own");
  assert.equal(inside.counts.unclosedExchanges, 0);
});

test("cursorExchangeSamplesOf pairs the draw with the open exchange's flight, not the next draw", () => {
  // The wait pairs draws with exchanges by flight, not by log position:
  // the open window adopts its flight's ticket from the reply that answers
  // it, and a draw the page drew under another flight's ticket cannot
  // close it. Hand-computed from the stamps: the exchange opens at 10, the
  // other flight's draw at 20 closes nothing, its own draw at 30 closes
  // the window at 20 ms.
  const events = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "stack", ticket: 1, targets: [] },
    { at: 20, dir: "in", kind: "drawn", cell: 1, ticket: 2 },
    { at: 30, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
  ];
  const result = cursorExchangeSamplesOf(events, [1], 0);
  assert.equal(result.samples.length, 1);
  assert.equal(result.samples[0].start, 10);
  assert.equal(result.samples[0].end, 30);
  assert.equal(result.samples[0].ms, 20);
  assert.equal(result.samples[0].valid, true);
});

test("cursorExchangeSamplesOf pairs by flight only and a draw with no ticket invalidates by name", () => {
  // S3, review pass 3: a draw closes a window only when both tickets are
  // known and equal. A draw recorded with no ticket has no flight to pair
  // with, so it never pairs by position: the open window is invalid with
  // that named cause. Hand-computed from the stamps: the exchange opens at
  // 10, its reply adopts ticket 1 at 12, and the ticket-less draw at 20
  // invalidates the window instead of closing it at 10 ms.
  const ticketless = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "stack", ticket: 1, targets: [] },
    { at: 20, dir: "in", kind: "drawn", cell: 1, ticket: undefined },
  ];
  const result = cursorExchangeSamplesOf(ticketless, [1], 0);
  assert.equal(result.samples.length, 1);
  assert.equal(result.samples[0].valid, false,
    "a draw with no ticket is never paired by position");
  assert.match(result.samples[0].reason, /no ticket/);
  // A draw under a ticket the window has not adopted yet pairs with
  // nothing either: without the reply there is no flight to match, and
  // the window stays open rather than closing on the draw's position.
  const beforeReply = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 20, dir: "in", kind: "drawn", cell: 1, ticket: 1 },
  ];
  const open = cursorExchangeSamplesOf(beforeReply, [1], 0);
  assert.deepEqual(open.samples, []);
  assert.equal(open.counts.unclosedExchanges, 1,
    "the draw before the reply closes nothing, the window is unclosed");
});

test("observeStackTier reads the stack route's tier from 2d raster cells and refuses any other context", async () => {
  // N1, review pass 2: the tier read refuses a page whose painted cells
  // draw any other way, so it checks the context is the page's 2d raster,
  // not merely that one exists. The stub page runs the read's own page
  // function in node against a stand-in viewports list and a stand-in
  // context class, the way the hook rows run against a stand-in window.
  const previousViewports = globalThis.viewports;
  const previousContext = globalThis.CanvasRenderingContext2D;
  class CanvasRenderingContext2D {}
  const painted = (viewContext, extra = {}) => ({
    paintedImage: {}, viewContext, mprFacts: null, mprMode: null, ...extra,
  });
  globalThis.CanvasRenderingContext2D = CanvasRenderingContext2D;
  globalThis.viewports = [painted(new CanvasRenderingContext2D()), painted(new CanvasRenderingContext2D())];
  try {
    const tier = await observeStackTier({ evaluate: (fn) => fn() });
    assert.equal(tier, "C", "two cells drawing through the 2d raster read tier C");
    globalThis.viewports = [
      painted(new CanvasRenderingContext2D()),
      painted({ canvas: {} }),
    ];
    await assert.rejects(
      () => observeStackTier({ evaluate: (fn) => fn() }),
      /draws through no 2d raster/,
      "a cell whose context is not the page's 2d raster refuses the read",
    );
    globalThis.viewports = [
      painted(new CanvasRenderingContext2D()),
      painted(new CanvasRenderingContext2D(), { mprFacts: {} }),
    ];
    await assert.rejects(
      () => observeStackTier({ evaluate: (fn) => fn() }),
      /draws through no 2d raster/,
      "a page holding an MPR cell is not the stack route's draw path",
    );
  } finally {
    if (previousViewports === undefined) delete globalThis.viewports;
    else globalThis.viewports = previousViewports;
    if (previousContext === undefined) delete globalThis.CanvasRenderingContext2D;
    else globalThis.CanvasRenderingContext2D = previousContext;
  }
});

test("cursorFailureOf names the cause the wait ended on, with its counts", () => {
  // The wait hands the cause it ended on, the way stepFailureOf's does, so
  // the message names a refusal, a refused answer or a dropped answer rather
  // than the silence every early end shares.
  const refused = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "stack", ticket: 1, targets: [
      { cell: 1, loadTokenHeld: true, viewIndexHeld: true, answer: { cell: 1, shown: 3, refused: "threshold" } },
    ] },
  ];
  const refusedFailure = cursorFailureOf(refused, 0, [1], "refused answer");
  assert.equal(refusedFailure.reason, "the exchange wait ended on a refused answer");
  assert.equal(refusedFailure.counts.refusedAnswers, 1);
  assert.match(refusedFailure.message,
    /^the cursor exchange's sample is invalid: the exchange wait ended on a refused answer/);
  assert.match(refusedFailure.message, /1 refused and 0 dropped answers and 0 worker refusals/);
  const worker = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "workerStatus", ok: false },
  ];
  const workerFailure = cursorFailureOf(worker, 0, [1, 2], "worker refusal");
  assert.equal(workerFailure.reason, "the exchange wait ended on a worker refusal");
  assert.equal(workerFailure.counts.workerRefusals, 1);
  assert.match(workerFailure.message, /0 refused and 0 dropped answers and 1 worker refusals/);
  const dropped = [
    { at: 10, dir: "out", kind: "exchange" },
    { at: 12, dir: "in", kind: "mpr", ticket: 1, targets: [
      { cell: 1, stampHeld: false, residencyHeld: true,
        record: { cell: 1, status: "moved", movedIndex: 4 } },
    ] },
  ];
  const droppedFailure = cursorFailureOf(dropped, 0, [1], "dropped answer");
  assert.equal(droppedFailure.reason, "the exchange wait ended on a dropped answer");
  assert.equal(droppedFailure.counts.droppedAnswers, 1);
  const silent = [
    { at: 10, dir: "out", kind: "exchange" },
  ];
  const silentFailure = cursorFailureOf(silent, 0, [1], null);
  // The wait ran out against an exchange whose window never closed, which is
  // exactly what the classifier counted, so the reason names the open window
  // rather than a generic no-event fallback.
  assert.equal(silentFailure.reason, "the exchange's window never closed");
  assert.equal(silentFailure.counts.unclosedExchanges, 1);
});

test("takeCursorExchange hands the wait's end to the failure builder", async () => {
  // The stub page runs the wait's own callbacks in node against a stand-in
  // window, the pattern the takeStep row uses. The refused answer ends the
  // wait at once, and the throw names that answer, not a timeout.
  const page = {
    __cursorEvents: [],
    evaluate(fn) {
      globalThis.window = page;
      return fn();
    },
    mouse: {
      move: () => page.__cursorEvents.push(
        { at: 10, dir: "out", kind: "exchange" },
        { at: 12, dir: "in", kind: "stack", ticket: 1, targets: [
          { cell: 1, loadTokenHeld: true, viewIndexHeld: true,
            answer: { cell: 1, shown: 3, refused: "threshold" } },
        ] }),
    },
    waitForFunction(fn, arg) {
      globalThis.window = page;
      return Promise.resolve({ jsonValue: async () => fn(arg) });
    },
  };
  try {
    await assert.rejects(takeCursorExchange(page, { x: 1, y: 2 }, [1]),
      (error) => error.message.includes("the exchange wait ended on a refused answer")
        && error.message.includes("1 refused and 0 dropped answers and 0 worker refusals"));
  } finally {
    delete globalThis.window;
  }
});

test("takeCursorExchange returns the closed sample's span", async () => {
  const page = {
    __cursorEvents: [],
    evaluate(fn) {
      globalThis.window = page;
      return fn();
    },
    mouse: {
      move: () => page.__cursorEvents.push(
        { at: 10, dir: "out", kind: "exchange" },
        { at: 12, dir: "in", kind: "stack", ticket: 1, targets: [] },
        { at: 30, dir: "in", kind: "drawn", cell: 1, ticket: 1 }),
    },
    waitForFunction(fn, arg) {
      globalThis.window = page;
      return Promise.resolve({ jsonValue: async () => fn(arg) });
    },
  };
  try {
    const sample = await takeCursorExchange(page, { x: 1, y: 2 }, [1]);
    assert.equal(sample.valid, true);
    assert.equal(sample.start, 10);
    assert.equal(sample.end, 30);
    assert.equal(sample.ms, 20);
  } finally {
    delete globalThis.window;
  }
});

test("takeCursorExchange ends the wait on an mpr answer the extent marks outside", async () => {
  // The wait ends at once on the same refused answer the classifier
  // counts, so a silent page cannot turn the named cause into a timeout.
  // The record keeps its stamp, residency and finite point, so the outside
  // flag is the only end the wait can name.
  const page = {
    __cursorEvents: [],
    evaluate(fn) {
      globalThis.window = page;
      return fn();
    },
    mouse: {
      move: () => page.__cursorEvents.push(
        { at: 10, dir: "out", kind: "exchange" },
        { at: 12, dir: "in", kind: "mpr", ticket: 1, targets: [
          { cell: 1, stampHeld: true, residencyHeld: true,
            record: { cell: 1, status: "kept", outside: true, pageX: 1, pageY: 2 } },
        ] }),
    },
    waitForFunction(fn, arg) {
      globalThis.window = page;
      return Promise.resolve({ jsonValue: async () => fn(arg) });
    },
  };
  try {
    await assert.rejects(takeCursorExchange(page, { x: 1, y: 2 }, [1]),
      (error) => error.message.includes("the exchange wait ended on a refused answer"));
  } finally {
    delete globalThis.window;
  }
});

test("takeCursorExchange ends the wait on an mpr answer whose residency moved", async () => {
  // The residency hold is the wait's own stale input beside the stamp, the
  // page's commit rule, so an answer whose residency moved ends the wait
  // as a dropped answer rather than leaving it to time out.
  const page = {
    __cursorEvents: [],
    evaluate(fn) {
      globalThis.window = page;
      return fn();
    },
    mouse: {
      move: () => page.__cursorEvents.push(
        { at: 10, dir: "out", kind: "exchange" },
        { at: 12, dir: "in", kind: "mpr", ticket: 1, targets: [
          { cell: 1, stampHeld: true, residencyHeld: false,
            record: { cell: 1, status: "kept", pageX: 1, pageY: 2 } },
        ] }),
    },
    waitForFunction(fn, arg) {
      globalThis.window = page;
      return Promise.resolve({ jsonValue: async () => fn(arg) });
    },
  };
  try {
    await assert.rejects(takeCursorExchange(page, { x: 1, y: 2 }, [1]),
      (error) => error.message.includes("the exchange wait ended on a dropped answer"));
  } finally {
    delete globalThis.window;
  }
});

test("takeCursorExchange ends the wait on a stack answer whose view index moved", async () => {
  // The view-index hold is the wait's stale input beside the load token,
  // and the answer itself is keepable, so only the wait's own check ends
  // the exchange with the dropped cause.
  const page = {
    __cursorEvents: [],
    evaluate(fn) {
      globalThis.window = page;
      return fn();
    },
    mouse: {
      move: () => page.__cursorEvents.push(
        { at: 10, dir: "out", kind: "exchange" },
        { at: 12, dir: "in", kind: "stack", ticket: 1, targets: [
          { cell: 1, loadTokenHeld: true, viewIndexHeld: false,
            answer: { cell: 1, shown: 5, x: 1, y: 2 } },
        ] }),
    },
    waitForFunction(fn, arg) {
      globalThis.window = page;
      return Promise.resolve({ jsonValue: async () => fn(arg) });
    },
  };
  try {
    await assert.rejects(takeCursorExchange(page, { x: 1, y: 2 }, [1]),
      (error) => error.message.includes("the exchange wait ended on a dropped answer"));
  } finally {
    delete globalThis.window;
  }
});

test("takeCursorExchange waits for every expected cell's draw", async () => {
  // The wait succeeds when every expected cell has drawn since the
  // baseline, not the first one. The stub's wait polls, the first poll
  // sees only cell 1's draw, and cell 2's draw lands before the next
  // poll. The sample's span is hand-computed from the stamps: the send at
  // 10, cell 1's draw at 30 and cell 2's at 50, so the sample is 40 ms.
  const page = {
    __cursorEvents: [],
    evaluate(fn) {
      globalThis.window = page;
      return fn();
    },
    mouse: {
      move: () => page.__cursorEvents.push(
        { at: 10, dir: "out", kind: "exchange" },
        { at: 12, dir: "in", kind: "stack", ticket: 1, targets: [] },
        { at: 30, dir: "in", kind: "drawn", cell: 1, ticket: 1 }),
    },
    waitForFunction(fn, arg) {
      globalThis.window = page;
      return (async () => {
        for (;;) {
          const outcome = fn(arg);
          if (outcome) return { jsonValue: async () => outcome };
          if (page.__cursorEvents.some((event) => event.kind === "drawn" && event.cell === 2)) {
            throw new Error("the wait never succeeded against the stub's events");
          }
          page.__cursorEvents.push({ at: 50, dir: "in", kind: "drawn", cell: 2, ticket: 1 });
        }
      })();
    },
  };
  try {
    const sample = await takeCursorExchange(page, { x: 1, y: 2 }, [1, 2]);
    assert.equal(sample.valid, true);
    assert.equal(sample.start, 10);
    assert.equal(sample.end, 50);
    assert.equal(sample.ms, 40);
  } finally {
    delete globalThis.window;
  }
});

test("tiersPerSampleOf maps each page's tier over its own samples", () => {
  // Hand-computed: five samples at two samples a page, and the pages read
  // tiers C, C and A, so samples 0 to 3 carry C, page 0's and page 1's,
  // and sample 4 carries A, page 2's. A mapping that pins every sample to
  // the first page's tier reads C for sample 4 and goes red here.
  const tiers = tiersPerSampleOf(
    [10, 20, 30, 40, 50].map((ms) => ({ valid: true, ms })),
    ["C", "C", "A"],
    2,
  );
  assert.deepEqual(tiers, ["C", "C", "C", "C", "A"]);
});

test("cursorSyncRunOf records one scalar figure for its own configuration", () => {
  // Each subject records one scalar figure, the median of its own samples.
  // The mpr samples 48, 50, 52, 46 sort to 46, 48, 50, 52 and their median
  // is (48 + 50) / 2 = 49. The stack samples 2.5, 3.5, 3, 4 sort to 2.5,
  // 3, 3.5, 4 and their median is (3 + 3.5) / 2 = 3.25. The pooled eight
  // samples sort to 2.5, 3, 3.5, 4, 46, 48, 50, 52, whose median is
  // (4 + 46) / 2 = 25, a value neither subject ever records, so each
  // subject's figure is its own median and neither is 25.
  const mpr = cursorSyncRunOf({
    label: "the MPR preset",
    samples: samplesOf([48, 50, 52, 46]),
    tiers: ["C", "C"],
    counts: zeroCounts(),
    pages: 2,
    exchangesPerPage: 2,
  });
  const stack = cursorSyncRunOf({
    label: "the stack pair",
    samples: samplesOf([2.5, 3.5, 3, 4]),
    tiers: ["C", "C"],
    counts: zeroCounts(),
    pages: 2,
    exchangesPerPage: 2,
  });
  assert.equal(mpr.figure, 49);
  assert.equal(stack.figure, 3.25);
  assert.equal(mpr.figure === 25 || stack.figure === 25, false,
    "no subject records the pooled median of the two configurations' samples");
});

test("cursorSyncRunOf classifies its configuration by the tiers its own path read", () => {
  // The stack pair's tier comes from the stack route's own reads, never
  // from the MPR preset's worker: with the worker resolving tier A on a
  // GPU host and the stack route reading its 2d raster, the stack run
  // keeps tier C with every sample valid, and the mpr run keeps tier A.
  const mpr = cursorSyncRunOf({
    label: "the MPR preset",
    samples: samplesOf([50, 52]),
    tiers: ["A", "A"],
    counts: zeroCounts(),
    pages: 1,
    exchangesPerPage: 2,
  });
  const stack = cursorSyncRunOf({
    label: "the stack pair",
    samples: samplesOf([3, 4]),
    tiers: ["C", "C"],
    counts: zeroCounts(),
    pages: 1,
    exchangesPerPage: 2,
  });
  assert.equal(mpr.tier, "A");
  assert.equal(stack.tier, "C");
  assert.equal(stack.samples.every((sample) => sample.valid), true);
});

test("a stack page whose route read another tier marks its own samples invalid", () => {
  // The tier rule inside the cursor run is the MPR module's own: the
  // second stack page read tier A against the configuration's first
  // sample C, so page 2's samples are invalid with the tier reason and
  // the stack figure refuses rather than mixing tiers. Four samples at
  // two a page, so samples 2 and 3 are page 2's, and the refusal names
  // both their count and the first one's reason.
  const build = () => cursorSyncRunOf({
    label: "the stack pair",
    samples: samplesOf([3, 4, 5, 6]),
    tiers: ["C", "A"],
    counts: zeroCounts(),
    pages: 2,
    exchangesPerPage: 2,
  });
  refuses(build, "the stack pair has 2 invalid samples");
  refuses(build, "the page resolved tier A against the run's tier C");
});

test("cursorSyncRunOf refuses a configuration that took fewer samples than the run issued", () => {
  // The figure rule's count refusal names the configuration that fell
  // short, so a silent page cannot become a shorter median.
  refuses(() => cursorSyncRunOf({
    label: "the stack pair",
    samples: samplesOf([3]),
    tiers: ["C"],
    counts: zeroCounts(),
    pages: 1,
    exchangesPerPage: 2,
  }), "the stack pair took 1 samples, expected 2");
  refuses(() => cursorSyncRunOf({
    label: "the MPR preset",
    samples: samplesOf([50]),
    tiers: ["C"],
    counts: zeroCounts(),
    pages: 1,
    exchangesPerPage: 2,
  }), "the MPR preset took 1 samples, expected 2");
});

test("cursorSyncDetailOf builds the recorded detail from its own configuration", () => {
  // The configuration carries the tier of the path that served it, its
  // own samples, median and audited counts. The medians here are
  // hand-computed: the mpr samples 10, 30, 20, 40 median to 25, the stack
  // samples 12 and 18 to 15, and the pooled 10, 30, 20, 40, 12, 18 sort
  // to 10, 12, 18, 20, 30, 40, whose median is 19 and is recorded
  // nowhere.
  const mpr = {
    tier: "C",
    samples: [
      { valid: true, ms: 10 }, { valid: true, ms: 30 },
      { valid: true, ms: 20 }, { valid: true, ms: 40 },
    ],
    counts: { refusedAnswers: 0, droppedAnswers: 0, workerRefusals: 0, unclosedExchanges: 0 },
  };
  const stack = {
    tier: "C",
    samples: [{ valid: true, ms: 12 }, { valid: true, ms: 18 }],
    counts: { refusedAnswers: 1, droppedAnswers: 0, workerRefusals: 0, unclosedExchanges: 0 },
  };
  const workload = {
    count: MPR_COUNT, rows: 256, columns: 256, volumeBytes: MPR_VOLUME_BYTES,
    stackCount: CURSOR_STACK_COUNT,
  };
  const mprDetail = cursorSyncDetailOf({
    reported: "release",
    pages: CURSOR_PAGES,
    exchangesPerPage: CURSOR_EXCHANGES_PER_PAGE,
    configuration: "mpr-preset",
    run: mpr,
    workload,
  });
  assert.deepEqual(mprDetail, {
    profile: "release",
    pages: 5,
    exchanges_per_page: 8,
    configuration: "mpr-preset",
    tier: "C",
    samples_ms: [10, 30, 20, 40],
    median_ms: 25,
    refused_answers: 0,
    dropped_answers: 0,
    worker_refusals: 0,
    unclosed_exchanges: 0,
    workload: {
      count: 128, rows: 256, columns: 256, volume_bytes: 16777216, stack_count: 8,
    },
  });
  const stackDetail = cursorSyncDetailOf({
    reported: "release",
    pages: CURSOR_PAGES,
    exchangesPerPage: CURSOR_EXCHANGES_PER_PAGE,
    configuration: "stack-pair",
    run: stack,
    workload,
  });
  assert.equal(stackDetail.median_ms, 15);
  assert.equal(stackDetail.refused_answers, 1);
  // Neither detail carries the other configuration's samples, and the
  // pooled 19 is recorded nowhere.
  assert.equal(mprDetail.configuration, "mpr-preset");
  assert.equal(stackDetail.configuration, "stack-pair");
  assert.equal(stackDetail.median_ms === 19, false,
    "no subject records the pooled median");
});

test("each cursor subject's record drives acceptRecord and the baseline check as a scalar", async () => {
  // S2, review pass 3: the row drives the record run.mjs actually builds,
  // not a hand-built shape. Each subject's outcome comes from the same
  // builder its runner returns through, cursorRunnerOutcome, and the row
  // pins both runCursor functions returning through it, so a runner that
  // assembles a keyed value beside the builder cannot hide. The record is
  // assembled the way run.mjs's main assembles it: the resolved registry
  // rows through subjectState, the record-level instrument of node,
  // playwright and chromium, which carries no tier, and the runner's own
  // detail beside the value. The tier is asserted in the detail, the only
  // place a real record carries it. Both accepted entries go through
  // check_baseline, and the keyed value a runner of pass 2's shape returns
  // is refused by name. The medians are the hand-computed ones from the
  // cursorSyncRunOf row above: the stack pair's 3.25 and the MPR preset's
  // 49.
  const resolved = Object.fromEntries(loadRegistry()
    .filter((row) => row.subject.id === "viewer.cursor_stack_pair"
      || row.subject.id === "viewer.cursor_mpr_preset")
    .map((row) => [row.subject.id, row]));
  const work = readFileSync(
    new URL("../src/viewer_cursor_work.mjs", import.meta.url), "utf8");
  assert.equal([...work.matchAll(/return cursorRunnerOutcome\(/g)].length, 2,
    "each runCursor function returns through the builder the row drives");
  const hostClass = {
    platform: "test", release: "test", arch: "test",
    cpu_model: "test", cpu_count: 1, memory_bytes: 1,
  };
  const workload = {
    count: MPR_COUNT, rows: 256, columns: 256,
    volumeBytes: MPR_VOLUME_BYTES, stackCount: CURSOR_STACK_COUNT,
  };
  // The runs are the hand-computed fixtures the cursorSyncRunOf row uses:
  // the stack samples 2.5, 3.5, 3, 4 sort to 2.5, 3, 3.5, 4 and their
  // median is (3 + 3.5) / 2 = 3.25 at the stack route's tier C, and the
  // mpr samples 48, 50, 52, 46 sort to 46, 48, 50, 52 and their median is
  // (48 + 50) / 2 = 49 at the volume worker's tier A.
  const stackRun = cursorSyncRunOf({
    label: "the stack pair",
    samples: samplesOf([2.5, 3.5, 3, 4]),
    tiers: ["C", "C"],
    counts: zeroCounts(),
    pages: 2,
    exchangesPerPage: 2,
  });
  const mprRun = cursorSyncRunOf({
    label: "the MPR preset",
    samples: samplesOf([48, 50, 52, 46]),
    tiers: ["A", "A"],
    counts: zeroCounts(),
    pages: 2,
    exchangesPerPage: 2,
  });
  const outcomeOf = (configuration, run) => cursorRunnerOutcome({
    configuration, run, workload, reported: "release", chromium: "test",
  });
  const stackOutcome = outcomeOf("stack-pair", stackRun);
  const mprOutcome = outcomeOf("mpr-preset", mprRun);
  assert.equal(stackOutcome.value, 3.25);
  assert.equal(mprOutcome.value, 49);
  assert.equal(Number.isFinite(stackOutcome.value) &&
    Number.isFinite(mprOutcome.value), true,
    "each runner's value is one finite number, never a keyed object");
  // The record, assembled the way run.mjs's main assembles it from the
  // runners' outcomes and the harness's own record-level instrument.
  const record = {
    tool: "tools/bench/run.mjs",
    host_class: hostClass,
    conditions: { load_average: [1, 1, 1], free_memory_bytes: 8, uptime_seconds: 10 },
    instrument: { node: "test", playwright: "test", chromium: "test" },
    subjects: [
      subjectState(resolved["viewer.cursor_stack_pair"],
        { hasRunner: true, value: stackOutcome.value, detail: stackOutcome.detail }),
      subjectState(resolved["viewer.cursor_mpr_preset"],
        { hasRunner: true, value: mprOutcome.value, detail: mprOutcome.detail }),
    ],
  };
  // No tier reaches a record's instrument, so the tier a real record
  // carries rides the detail alone. That is a harness property F-203's
  // subjects share, recorded in the sprint review notes rather than
  // changed here.
  assert.equal(record.instrument.tier, undefined);
  for (const entry of record.subjects) {
    assert.equal(entry.state, MEASURED);
    assert.equal(entry.instrument, undefined,
      "a record entry carries no instrument, the tier rides the detail");
  }
  const baseline = acceptRecord({ host_classes: {} }, record, {
    story: "F-252",
    why: "the record row's drive of the record run.mjs builds",
    tolerance: 0.2,
    toleranceWhy: "the record row's drive carries a tolerance so the baseline shape is the recorded one",
    today: "2026-12-01",
  });
  const key = Object.keys(baseline.host_classes)[0];
  const accepted = baseline.host_classes[key].subjects;
  assert.equal(accepted["viewer.cursor_stack_pair"].value, 3.25);
  assert.equal(accepted["viewer.cursor_mpr_preset"].value, 49);
  assert.equal(accepted["viewer.cursor_stack_pair"].detail.tier, "C",
    "the stack pair's detail carries the stack route's own tier");
  assert.equal(accepted["viewer.cursor_mpr_preset"].detail.tier, "A",
    "the MPR preset's detail carries the volume worker's own tier, not the stack route's");
  // scripts/bench_check.py's baseline check accepts both accepted entries
  // and refuses the keyed value a runner returning pass 2's shape
  // produces, driven through the same accept.
  const root = new URL("../../..", import.meta.url).pathname;
  const { mkdtempSync, writeFileSync, rmSync } = await import("node:fs");
  const { join } = await import("node:path");
  const { tmpdir } = await import("node:os");
  const dir = mkdtempSync(join(tmpdir(), "ocelli-unit-baseline-"));
  const script = [
    "import importlib.util, json",
    `spec = importlib.util.spec_from_file_location("bench_check", ${JSON.stringify(`${root}scripts/bench_check.py`)})`,
    "module = importlib.util.module_from_spec(spec)",
    "spec.loader.exec_module(module)",
    `registry = json.load(open(${JSON.stringify(`${root}tools/bench/subjects.json`)}))`,
    'rows = {subject["id"]: subject for subject in registry["subjects"]}',
    "statuses = module.backlog_statuses(open(module.BACKLOG).read())",
    `for name in ${JSON.stringify(["both", "keyed"])}:`,
    `    baseline = json.load(open(${JSON.stringify(dir)} + "/baseline-" + name + ".json"))`,
    "    print(name, json.dumps(module.check_baseline(baseline, rows, statuses)))",
  ].join("\n");
  try {
    writeFileSync(join(dir, "baseline-both.json"), JSON.stringify({
      host_classes: baseline.host_classes,
    }));
    // The keyed shape a runner returning pass 2's value would record,
    // through the same accept, so the refusal names the shape and not an
    // unrelated field.
    const keyedRecord = {
      ...record,
      subjects: record.subjects.map((entry) => entry.id === "viewer.cursor_mpr_preset"
        ? { ...entry, value: { "mpr-preset": 49, "stack-pair": 3.25 } }
        : entry),
    };
    const keyed = acceptRecord({ host_classes: {} }, keyedRecord, {
      story: "F-252",
      why: "the record row's drive of the keyed runner shape the refusal names",
      tolerance: 0.2,
      toleranceWhy: "the record row's drive carries a tolerance so the baseline shape is the recorded one",
      today: "2026-12-01",
    });
    writeFileSync(join(dir, "baseline-keyed.json"), JSON.stringify({
      host_classes: keyed.host_classes,
    }));
    writeFileSync(join(dir, "drive.py"), script);
    const driven = spawnSync("python3", [join(dir, "drive.py")], { encoding: "utf8" });
    assert.equal(driven.status, 0, `the python drive ran: ${driven.stderr}`);
    const lines = driven.stdout.trim().split("\n");
    assert.deepEqual(JSON.parse(lines[0].replace(/^both /, "")), [],
      "check_baseline accepts each scalar subject's accepted entry");
    const keyedProblems = JSON.parse(lines[1].replace(/^keyed /, ""));
    assert.equal(keyedProblems.length, 1);
    assert.match(keyedProblems[0], /has value \{/,
      "the keyed value a runner of pass 2's shape returns is refused by name");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("the tracked subject rows carry both cursor subjects beside the MPR step", () => {
  const registry = JSON.parse(
    readFileSync(new URL("../subjects.json", import.meta.url), "utf8"),
  );
  const ids = registry.subjects.map((row) => row.id);
  // D1, review pass 2: the two configurations are two subjects, one for the
  // stack pair and one for the MPR preset, each with a scalar value and its
  // own tier, and the keyed `viewer.cursor_sync` row is gone.
  assert.ok(ids.includes("viewer.cursor_stack_pair"), "the stack pair subject is registered");
  assert.ok(ids.includes("viewer.cursor_mpr_preset"), "the MPR preset subject is registered");
  assert.equal(ids.includes("viewer.cursor_sync"), false,
    "the keyed one-figure-per-configuration subject is replaced by the two scalar ones");
  // Beside viewer.mpr_plane_step, the plan's placement.
  assert.equal(ids.indexOf("viewer.cursor_stack_pair"), ids.indexOf("viewer.mpr_plane_step") + 1);
  assert.equal(ids.indexOf("viewer.cursor_mpr_preset"), ids.indexOf("viewer.cursor_stack_pair") + 1);
  const rows = Object.fromEntries(registry.subjects
    .filter((candidate) => candidate.subject_story === "F-252"
      && candidate.id.startsWith("viewer.cursor_"))
    .map((candidate) => [candidate.id, candidate]));
  assert.deepEqual(Object.keys(rows).sort(),
    ["viewer.cursor_mpr_preset", "viewer.cursor_stack_pair"]);
  for (const row of Object.values(rows)) {
    assert.equal(row.subject_story, "F-252");
    assert.deepEqual(row.feeds, ["F-252"]);
    // One scalar figure per subject: no series dimension keys the value, the
    // tier is the only figure-varying dimension left beside host and profile.
    assert.deepEqual(row.dimensions, ["host", "profile", "tier"]);
    assert.equal(row.unit, "ms");
    // The definition states the span the plan names: immediately before the
    // animation-frame slot's send to the cursor layer holding the drawn
    // glyph, its move landed and its answer applied.
    assert.match(row.definition, /immediately before the cursor's animation-frame slot sends an exchange/);
    assert.match(row.definition, /cursor layer holds the drawn glyph/);
    assert.match(row.definition, /performance\.now\(\)/);
    assert.match(row.definition, /release/);
    assert.match(row.definition, /One figure is recorded, the median of the configuration's own samples/);
    assert.match(row.definition, /dropped as stale or refused/);
    assert.match(row.definition, /the tier of the path that served them, read from that path/);
    assert.match(row.definition, /No threshold/);
    // OQ3: the per-request body size, which re-sends each stack target's
    // plane list, is part of what the stack pair measures.
    assert.match(row.note, /geometricCtPart10/);
    assert.match(row.note, /temporary directory/);
    assert.match(row.note, /end-of-sprint idle-host batch/);
    assert.match(row.note, /PS3\.3 C\.7\.4\.1\.1\.1 names/);
    assert.equal(row.note.includes("ms"), false,
      "the row records no measured figure");
  }
  // Each subject names its own configuration, its own tier path and the
  // other subject as the workload's sharer, never a keyed value.
  assert.match(rows["viewer.cursor_stack_pair"].definition, /1 by 2 stack pair/);
  assert.match(rows["viewer.cursor_stack_pair"].definition,
    /the stack route's own draw path, which spawns no volume worker and draws through the page's 2d raster/);
  assert.match(rows["viewer.cursor_stack_pair"].definition,
    /the runner-generated series the MPR preset subject shares/);
  assert.match(rows["viewer.cursor_stack_pair"].definition, /plane list/);
  assert.match(rows["viewer.cursor_mpr_preset"].definition, /3 by 1 MPR preset/);
  assert.match(rows["viewer.cursor_mpr_preset"].definition,
    /each page's volume worker/);
  assert.match(rows["viewer.cursor_mpr_preset"].definition,
    /the runner-generated series the stack-pair subject shares/);
  // S1, review pass 3: the stack pair declares tier C only, because its
  // tier read returns C on every host: the stack route draws through the
  // page's 2d raster whatever adapter the host resolves, so an A or B row
  // could never be filled and D-07 makes "does not apply" the answer. The
  // MPR preset's tier is each page's volume worker's, which varies by host,
  // so it keeps all three rows.
  assert.deepEqual(rows["viewer.cursor_stack_pair"].tiers, ["C"],
    "the stack route is tier C on every host, so the A and B rows cannot be filled");
  assert.deepEqual(rows["viewer.cursor_mpr_preset"].tiers, ["A", "B", "C"]);
  assert.match(rows["viewer.cursor_stack_pair"].definition,
    /tier C on every host/);
  assert.equal(rows["viewer.cursor_stack_pair"].definition.includes(
    "the A and B rows are filled only by a run on a host that resolves them"),
  false, "the stack pair declares no A or B row to wait for");
  assert.match(rows["viewer.cursor_stack_pair"].note,
    /tier C on every host/);
  // N2, review pass 3: the stack route spawns no volume worker, so a
  // worker status can never refuse its exchange and the definition does
  // not name one. The MPR preset's route is the pages' volume workers, so
  // its definition keeps the worker-status refusal.
  assert.equal(rows["viewer.cursor_stack_pair"].definition.includes(
    "a worker status refuses the exchange"), false,
    "the stack route spawns no volume worker, so its definition names no worker-status refusal");
  assert.match(rows["viewer.cursor_mpr_preset"].definition,
    /a worker status refuses the exchange/);
  // AC23 names both subjects.
  assert.match(rows["viewer.cursor_stack_pair"].note, /one figure, the median of the stack pair's own samples/);
  assert.match(rows["viewer.cursor_mpr_preset"].note, /one figure, the median of the MPR preset's own samples/);
});

test("each cursor runner file is a thin wrapper that names its subject and self-tests", () => {
  for (const [file, id, measure] of [
    ["viewer_cursor_stack_pair.mjs", "viewer\\.cursor_stack_pair", "measureCursorStackPair"],
    ["viewer_cursor_mpr_preset.mjs", "viewer\\.cursor_mpr_preset", "measureCursorMprPreset"],
  ]) {
    const source = readFileSync(
      new URL(`../src/runners/${file}`, import.meta.url), "utf8");
    assert.match(source, new RegExp(`export const id = "${id}"`));
    assert.match(source, /export async function run\(/);
    assert.match(source, new RegExp(`${measure}\\(`));
    assert.match(source, /selfTest/);
    assert.equal(source.includes("playwright"), false,
      "a runner wraps shared work and imports no browser itself");
  }
  assert.equal(readFileSync(
    new URL("../src/viewer_cursor_work.mjs", import.meta.url), "utf8",
  ).includes("measureCursorSync"), false,
  "the keyed subject's measure entry is gone with its subject");
});

test("the cursor module reuses the MPR workload's residency and figure rules", () => {
  // The rules the plan says to keep identical: the over-budget refusal, the
  // tier-of-the-first-sample rule and the median-over-a-full-valid-set rule
  // are the MPR module's own, imported rather than copied.
  const source = readFileSync(new URL("../src/viewer_cursor_work.mjs", import.meta.url), "utf8");
  assert.match(source, /from "\.\/viewer_mpr_work\.mjs"/);
  assert.match(source, /samplesOfRunTier/);
  assert.match(source, /figureFromSamples/);
  assert.match(source, /ensureMprWorkload/);
  assert.match(source, /refuseOverResidencyBudget|ensureMprWorkload\(/,
    "the budget refusal rides the workload maker");
});
