// Hand checks for the F-252 cursor subject, `viewer.cursor_sync`. These
// numbers are computed here, not copied from a run. The file does not launch
// a browser.

import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { readFile, readdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { readFileSync } from "node:fs";
import test from "node:test";

import {
  cursorExchangeSamplesOf,
  cursorFailureOf,
  cursorSyncDetailOf,
  cursorSyncRunsOf,
  CURSOR_EXCHANGES_PER_PAGE,
  CURSOR_PAGES,
  CURSOR_STACK_COUNT,
  CURSOR_STACK_SERIES_UID,
  ensureCursorWorkload,
  installCursorHooks,
  stackSlicePart10,
  takeCursorExchange,
  tiersPerSampleOf,
} from "../src/viewer_cursor_work.mjs";
import { MPR_COUNT, MPR_SERIES_UID, MPR_VOLUME_BYTES } from "../src/viewer_mpr_work.mjs";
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
  const exchanges = page.__cursorEvents.filter((event) => event.kind === "exchange");
  assert.equal(exchanges.length, 1, "a resolved null is not an exchange");
  assert.equal(exchanges[0].dir, "out");
  assert.ok(exchanges[0].at <= sentAt[1],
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
    { at: 30, dir: "in", kind: "drawn", cell: 1 },
    { at: 32, dir: "in", kind: "drawn", cell: 2 },
    { at: 40, dir: "out", kind: "exchange" },
    { at: 41, dir: "in", kind: "mpr", ticket: 2, targets: [] },
    { at: 44, dir: "in", kind: "drawn", cell: 1 },
    { at: 45, dir: "in", kind: "drawn", cell: 2 },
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
    { at: 20, dir: "in", kind: "drawn", cell: 1 },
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
    { at: 20, dir: "in", kind: "drawn", cell: 1 },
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
    { at: 20, dir: "in", kind: "drawn", cell: 1 },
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
    { at: 20, dir: "in", kind: "drawn", cell: 1 },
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
    { at: 20, dir: "in", kind: "drawn", cell: 1 },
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
    { at: 20, dir: "in", kind: "drawn", cell: 1 },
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
    { at: 20, dir: "in", kind: "drawn", cell: 1 },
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
    { at: 20, dir: "in", kind: "drawn", cell: 1 },
  ];
  const insideResult = cursorExchangeSamplesOf(inside, [1], 0);
  assert.equal(insideResult.samples[0].valid, false);
  assert.match(insideResult.samples[0].reason, /worker status/);
  assert.equal(insideResult.counts.workerRefusals, 1);
  const outside = [
    { at: 1, dir: "in", kind: "workerStatus", ok: false },
    { at: 10, dir: "out", kind: "exchange" },
    { at: 20, dir: "in", kind: "drawn", cell: 1 },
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
    { at: 12, dir: "in", kind: "drawn", cell: 1 },
    { at: 14, dir: "out", kind: "exchange" },
    { at: 20, dir: "in", kind: "drawn", cell: 1 },
    { at: 22, dir: "in", kind: "drawn", cell: 2 },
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
    { at: 12, dir: "in", kind: "drawn", cell: 1 },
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
    { at: 12, dir: "in", kind: "drawn", cell: 1 },
  ];
  const result = cursorExchangeSamplesOf(events, [1], 2);
  assert.equal(result.samples.length, 1);
  assert.equal(result.samples[0].start, 10);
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
        { at: 30, dir: "in", kind: "drawn", cell: 1 }),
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
        { at: 30, dir: "in", kind: "drawn", cell: 1 }),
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
          page.__cursorEvents.push({ at: 50, dir: "in", kind: "drawn", cell: 2 });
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

test("cursorSyncRunsOf records one figure per configuration and never a pooled median", () => {
  // Two configurations of different spans read two figures, each the
  // median of its own samples, recorded through the subject's series
  // dimension. The mpr samples 48, 50, 52, 46 sort to 46, 48, 50, 52 and
  // their median is (48 + 50) / 2 = 49. The stack samples 2.5, 3.5, 3, 4
  // sort to 2.5, 3, 3.5, 4 and their median is (3 + 3.5) / 2 = 3.25. The
  // pooled eight samples sort to 2.5, 3, 3.5, 4, 46, 48, 50, 52, whose
  // median is (4 + 46) / 2 = 25, a value neither configuration ever takes,
  // so the figures carry exactly the two keys and neither is 25.
  const runs = cursorSyncRunsOf({
    mpr: { samples: samplesOf([48, 50, 52, 46]), tiers: ["C", "C"], counts: zeroCounts() },
    stack: { samples: samplesOf([2.5, 3.5, 3, 4]), tiers: ["C", "C"], counts: zeroCounts() },
    pages: 2,
    exchangesPerPage: 2,
  });
  assert.deepEqual(runs.figures, { "mpr-preset": 49, "stack-pair": 3.25 });
  assert.deepEqual(Object.keys(runs.figures).sort(), ["mpr-preset", "stack-pair"]);
  assert.equal(Object.values(runs.figures).includes(25), false,
    "no figure pools the two configurations' samples");
});

test("cursorSyncRunsOf classifies each configuration by the tiers its own path read", () => {
  // The stack pair's tier comes from the stack route's own reads, never
  // from the MPR preset's worker: with the worker resolving tier A on a
  // GPU host and the stack route reading its 2d raster, the stack run
  // keeps tier C with every sample valid, and the mpr run keeps tier A.
  const runs = cursorSyncRunsOf({
    mpr: { samples: samplesOf([50, 52]), tiers: ["A", "A"], counts: zeroCounts() },
    stack: { samples: samplesOf([3, 4]), tiers: ["C", "C"], counts: zeroCounts() },
    pages: 1,
    exchangesPerPage: 2,
  });
  assert.equal(runs.mpr.tier, "A");
  assert.equal(runs.stack.tier, "C");
  assert.equal(runs.stack.samples.every((sample) => sample.valid), true);
});

test("a stack page whose route read another tier marks its own samples invalid", () => {
  // The tier rule inside the cursor run is the MPR module's own: the
  // second stack page read tier A against the configuration's first
  // sample C, so page 2's samples are invalid with the tier reason and
  // the stack figure refuses rather than mixing tiers. Four samples at
  // two a page, so samples 2 and 3 are page 2's, and the refusal names
  // both their count and the first one's reason.
  const build = () => cursorSyncRunsOf({
    mpr: { samples: samplesOf([50, 52, 51, 53]), tiers: ["C", "C"], counts: zeroCounts() },
    stack: { samples: samplesOf([3, 4, 5, 6]), tiers: ["C", "A"], counts: zeroCounts() },
    pages: 2,
    exchangesPerPage: 2,
  });
  refuses(build, "the stack pair has 2 invalid samples");
  refuses(build, "the page resolved tier A against the run's tier C");
});

test("cursorSyncRunsOf refuses a configuration that took fewer samples than the run issued", () => {
  // The figure rule's count refusal names the configuration that fell
  // short, so a silent page cannot become a shorter median.
  refuses(() => cursorSyncRunsOf({
    mpr: { samples: samplesOf([50, 52]), tiers: ["C", "C"], counts: zeroCounts() },
    stack: { samples: samplesOf([3]), tiers: ["C"], counts: zeroCounts() },
    pages: 1,
    exchangesPerPage: 2,
  }), "the stack pair took 1 samples, expected 2");
  refuses(() => cursorSyncRunsOf({
    mpr: { samples: samplesOf([50]), tiers: ["C"], counts: zeroCounts() },
    stack: { samples: samplesOf([3, 4]), tiers: ["C", "C"], counts: zeroCounts() },
    pages: 1,
    exchangesPerPage: 2,
  }), "the MPR preset took 1 samples, expected 2");
});

test("cursorSyncDetailOf builds the recorded detail from both configurations", () => {
  // Each configuration carries the tier of the path that served it, its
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
  const detail = cursorSyncDetailOf({
    reported: "release",
    pages: CURSOR_PAGES,
    exchangesPerPage: CURSOR_EXCHANGES_PER_PAGE,
    mpr,
    stack,
    workload: {
      count: MPR_COUNT, rows: 256, columns: 256, volumeBytes: MPR_VOLUME_BYTES,
      stackCount: CURSOR_STACK_COUNT,
    },
  });
  assert.deepEqual(detail, {
    profile: "release",
    pages: 5,
    exchanges_per_page: 8,
    mpr: {
      tier: "C",
      samples_ms: [10, 30, 20, 40],
      median_ms: 25,
      refused_answers: 0,
      dropped_answers: 0,
      worker_refusals: 0,
      unclosed_exchanges: 0,
    },
    stack: {
      tier: "C",
      samples_ms: [12, 18],
      median_ms: 15,
      refused_answers: 1,
      dropped_answers: 0,
      worker_refusals: 0,
      unclosed_exchanges: 0,
    },
    workload: {
      count: 128, rows: 256, columns: 256, volume_bytes: 16777216, stack_count: 8,
    },
  });
  assert.equal(detail.mpr.median_ms, 25);
  assert.equal(detail.stack.median_ms, 15);
});

test("the tracked subject row carries the cursor_sync instrument beside the MPR step", () => {
  const registry = JSON.parse(
    readFileSync(new URL("../subjects.json", import.meta.url), "utf8"),
  );
  const ids = registry.subjects.map((row) => row.id);
  assert.ok(ids.includes("viewer.cursor_sync"), "the subject is registered");
  // Beside viewer.mpr_plane_step, the plan's placement.
  assert.equal(ids.indexOf("viewer.cursor_sync"), ids.indexOf("viewer.mpr_plane_step") + 1);
  const row = registry.subjects.find((candidate) => candidate.id === "viewer.cursor_sync");
  assert.equal(row.subject_story, "F-252");
  assert.deepEqual(row.feeds, ["F-252"]);
  assert.deepEqual(row.dimensions, ["host", "profile", "series", "tier"]);
  assert.deepEqual(row.tiers, ["A", "B", "C"]);
  assert.equal(row.unit, "ms");
  // The definition states the span the plan names: immediately before the
  // animation-frame slot's send to the cursor layer holding the drawn
  // glyph, its move landed and its answer applied, over the two
  // configurations.
  assert.match(row.definition, /immediately before the cursor's animation-frame slot sends an exchange/);
  assert.match(row.definition, /cursor layer holds the drawn glyph/);
  assert.match(row.definition, /1 by 2 stack pair/);
  assert.match(row.definition, /3 by 1 MPR preset/);
  assert.match(row.definition, /performance\.now\(\)/);
  assert.match(row.definition, /release/);
  // D2: one figure per configuration through the series dimension, never a
  // pooled median.
  assert.match(row.definition, /One figure is recorded per configuration through the series dimension/);
  assert.match(row.definition, /each the median of its own configuration's samples/);
  assert.match(row.definition, /no figure pools the two configurations' samples/);
  // The invalidity causes the plan states, and the tier rule per
  // configuration, each sample's tier read from the path that served it.
  assert.match(row.definition, /dropped as stale or refused/);
  assert.match(row.definition, /the tier of the path that served them, read from that path/);
  assert.match(row.definition, /the MPR preset's from each page's volume worker/);
  assert.match(row.definition, /the stack pair's from the stack route's own draw path/);
  assert.match(row.definition, /resolves tier C on the MPR configuration and fills only that tier's row/);
  assert.match(row.definition, /No threshold/);
  // OQ3: the per-request body size, which re-sends each stack target's
  // plane list, is part of what this subject measures.
  assert.match(row.definition, /plane list/);
  // The note names the workload, the temporary directory, the batch and
  // the recorded shape, and never claims a figure.
  assert.match(row.note, /geometricCtPart10/);
  assert.match(row.note, /temporary directory/);
  assert.match(row.note, /end-of-sprint idle-host batch/);
  assert.match(row.note, /one figure per configuration through the series dimension/);
  assert.match(row.note, /PS3\.3 C\.7\.4\.1\.1\.1 names/);
  assert.equal(row.note.includes("ms"), false,
    "the row records no measured figure");
});

test("each cursor runner file is a thin wrapper that names its subject and self-tests", () => {
  const source = readFileSync(
    new URL("../src/runners/viewer_cursor_sync.mjs", import.meta.url), "utf8");
  assert.match(source, /export const id = "viewer\.cursor_sync"/);
  assert.match(source, /export async function run\(/);
  assert.match(source, /measureCursorSync\(/);
  assert.match(source, /selfTest/);
  assert.equal(source.includes("playwright"), false,
    "a runner wraps shared work and imports no browser itself");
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
