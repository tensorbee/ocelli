// Shared work for the two F-203 MPR subjects, `viewer.mpr_first_plane` and
// `viewer.mpr_plane_step`, and for F-253's `viewer.slab_step`, which rides
// the same workload, the same hooks and the same step machinery at the
// thickness the runner holds. Each runner generates its own geometric CT
// series in a temporary directory, drives the release folder viewer, and
// times the page's own MPR route with performance.now() in the page, the
// clock the page-timed rows state.
//
// The workload exists only inside the runner: the other viewer subjects'
// 1,693-file series carries no Image Position, no Image Orientation, no
// Pixel Spacing and no Frame of Reference UID, so `frame_plane` refuses it,
// and at 887,619,584 bytes it sits far over `VOLUME_RESIDENCY_BYTES`. This
// series is 128 axial slices of 256 by 256 16-bit pixels with full geometry,
// 16,777,216 bytes assembled, and it is written to a temporary directory and
// removed. No corpus data and no workload bytes land in git.

/* global viewports:readonly, volumeWorker:readonly, volumeSeriesIds:readonly */

import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import * as os from "node:os";
import { join } from "node:path";
import { Buffer } from "node:buffer";

import { conditions, hostClass } from "./hostclass.mjs";
import { repoPath } from "./paths.mjs";
import {
  ensureViewerBinary,
  filledPixels,
  launchBrowser,
  longEl,
  median,
  openFolder,
  openPage,
  reportedBuild,
  shortEl,
  startViewer,
  stopViewer,
} from "./viewer_work.mjs";

/** The browser handle the pages come from, set by `withRun`. */
const browserState = { browser: null };

/** The run's shared frame: the release binary, a fresh temporary workload,
 * one viewer process and one browser, all torn down in the caller's sight.
 * Each acquisition sits inside its own try, in reverse order of release, so
 * an early failure releases what the steps before it already made. The
 * workload is created inside the outer try and removes its own partial
 * directory when a write fails, so no early failure leaks it. */
async function withRun(options, body) {
  await ensureVolumeGlueBuilt();
  const binary = await ensureViewerBinary(options.profile, options.build);
  let workload = null;
  try {
    workload = await ensureMprWorkload();
    const server = await startViewer(binary);
    try {
      const { browser, chromium } = await launchBrowser();
      browserState.browser = browser;
      try {
        const reported = await reportedBuild(server.url);
        return await body({ workload, server, chromium, reported, binary });
      } finally {
        browserState.browser = null;
        await browser.close();
      }
    } finally {
      await stopViewer(server.child);
    }
  } finally {
    // The workload removes its own partial directory when a write fails, so
    // a null here means nothing was created and nothing is left to remove.
    if (workload) await rm(workload.dir, { recursive: true, force: true });
  }
}

/** The workload's extent. 128 slices of 256 by 256, one 16-bit sample each. */
export const MPR_COUNT = 128;
export const MPR_EDGE = 256;
export const MPR_STORED = 50;
/** 128 * 256 * 256 * 2 = 16,777,216 assembled bytes. */
export const MPR_VOLUME_BYTES = MPR_COUNT * MPR_EDGE * MPR_EDGE * 2;
/** `VOLUME_RESIDENCY_BYTES`, crates/ocelli-wasm/src/volume.rs. */
export const VOLUME_RESIDENCY_BYTES = 268435456;
/** One-index steps per page for the step subjects, issued serially. */
export const MPR_STEPS_PER_PAGE = 12;
/** The slab step subject's held thickness in millimetres. The workload's
 * slices sit 1.0 mm apart along patient z, Image Position z being the slice
 * spacing times the index, PS3.3 C.7.6.2.1.1, so a 5.0 mm thickness includes
 * every integer t with abs(t * 1.0) within 2.5, t = -2 to 2, a five-sample
 * slab the admission admits beside an empty budget. */
export const MPR_SLAB_THICKNESS_MM = 5.0;
/** Fresh pages per recorded run, the figure both rows state. */
export const MPR_PAGES = 5;
/** One Frame of Reference UID for the whole series, PS3.3 C.7.4.1.1.1. */
export const MPR_FRAME_UID = "2.25.2169000102";
export const MPR_SERIES_UID = "2.25.2169000101";
const MPR_SOP_CLASS = "1.2.840.10008.5.1.4.1.1.2";
const MPR_MODALITY = "CT";

function u16(value) {
  const bytes = Buffer.alloc(2);
  bytes.writeUInt16LE(value);
  return bytes;
}

function u32(value) {
  const bytes = Buffer.alloc(4);
  bytes.writeUInt32LE(value);
  return bytes;
}

function textPad(text) {
  const bytes = Buffer.from(text, "latin1");
  if (bytes.length % 2 === 0) return bytes;
  return Buffer.concat([bytes, Buffer.from(" ")]);
}

function ui(text) {
  const bytes = Buffer.from(text, "latin1");
  if (bytes.length % 2 === 0) return bytes;
  return Buffer.concat([bytes, Buffer.from([0])]);
}

/**
 * Explicit VR little endian Part 10, one mono16 CT frame with the full image
 * plane geometry. The elements the other CT workload omits are here, in
 * ascending tag order, PS3.5:
 *
 * - Image Position (Patient) (0020,0032), PS3.3 C.7.6.2.1.1, the centre of
 *   the first transmitted voxel, z at the slice spacing times the index.
 * - Image Orientation (Patient) (0020,0037), PS3.3 C.7.6.2.1.1, an axial
 *   stack: row direction along patient x, column direction along patient y.
 * - Frame of Reference UID (0020,0052), PS3.3 C.7.4.1.1.1, one per series.
 * - Pixel Spacing (0028,0030), PS3.3 C.7.6.2.1.1, row then column, 0.5 mm.
 */
export function geometricCtPart10({ index, pixels, sopUid, seriesUid = MPR_SERIES_UID,
  position = null, orientation = null }) {
  if (!Number.isInteger(index) || index < 0) {
    throw new Error("a geometric slice needs its stack index");
  }
  if (!Buffer.isBuffer(pixels) || pixels.length !== MPR_EDGE * MPR_EDGE * 2) {
    throw new Error("a geometric slice needs one 256 by 256 16-bit pixel block");
  }
  // The axial defaults are the F-203 workload's own. A second series in the
  // same Frame of Reference, PS3.3 C.7.4.1.1.1, overrides the Series
  // Instance UID, the position and the orientation, nothing else.
  const slicePosition = position ?? `0\\0\\${index}`;
  const sliceOrientation = orientation ?? "1\\0\\0\\0\\1\\0";
  const metaBody = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", ui(MPR_SOP_CLASS)),
    shortEl(0x0002, 0x0003, "UI", ui(sopUid)),
    shortEl(0x0002, 0x0010, "UI", ui("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", ui("2.25.216")),
  ]);
  const spacing = "0.5\\0.5";
  const dataset = Buffer.concat([
    shortEl(0x0008, 0x0016, "UI", ui(MPR_SOP_CLASS)),
    shortEl(0x0008, 0x0018, "UI", ui(sopUid)),
    shortEl(0x0008, 0x0060, "CS", textPad(MPR_MODALITY)),
    shortEl(0x0010, 0x0010, "PN", textPad("SYNTHETIC")),
    shortEl(0x0020, 0x000e, "UI", ui(seriesUid)),
    shortEl(0x0020, 0x0011, "IS", textPad("1")),
    shortEl(0x0020, 0x0013, "IS", textPad(String(index + 1))),
    shortEl(0x0020, 0x0032, "DS", textPad(slicePosition)),
    shortEl(0x0020, 0x0037, "DS", textPad(sliceOrientation)),
    shortEl(0x0020, 0x0052, "UI", ui(MPR_FRAME_UID)),
    shortEl(0x0028, 0x0002, "US", u16(1)),
    shortEl(0x0028, 0x0004, "CS", textPad("MONOCHROME2")),
    shortEl(0x0028, 0x0010, "US", u16(MPR_EDGE)),
    shortEl(0x0028, 0x0011, "US", u16(MPR_EDGE)),
    shortEl(0x0028, 0x0030, "DS", textPad(spacing)),
    shortEl(0x0028, 0x0100, "US", u16(16)),
    shortEl(0x0028, 0x0101, "US", u16(16)),
    shortEl(0x0028, 0x0102, "US", u16(15)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
    shortEl(0x0028, 0x1050, "DS", textPad("40")),
    shortEl(0x0028, 0x1051, "DS", textPad("400")),
    shortEl(0x0028, 0x1052, "DS", textPad("0")),
    shortEl(0x0028, 0x1053, "DS", textPad("1")),
    shortEl(0x0028, 0x1056, "CS", textPad("LINEAR")),
    longEl(0x7fe0, 0x0010, "OW", pixels),
  ]);
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(metaBody.length)),
    metaBody,
    dataset,
  ]);
}

/**
 * The residency guard, raised before the workload writes a file, so a series
 * the budget cannot hold never reaches a viewer and the worker's own
 * ResidencyExceeded never becomes a measurement's failure mode.
 */
export function refuseOverResidencyBudget(bytes) {
  if (bytes > VOLUME_RESIDENCY_BYTES) {
    throw new Error(
      `the workload's ${bytes} assembled bytes exceed the residency budget`
      + ` of ${VOLUME_RESIDENCY_BYTES}`,
    );
  }
}

function mprSliceName(index) {
  return `mpr-${String(index).padStart(4, "0")}.dcm`;
}

/**
 * The workload series, generated fresh in a temporary directory the caller
 * removes. Nothing is cached between runs, because the workload exists only
 * inside the runner and no corpus data lands in git. The size, the directory
 * maker and the writer are injectable so the unit rows can drive the budget
 * refusal and a failing write without touching the real temporary
 * directory: the defaults are the real ones. The injected size is only the
 * one checked against the budget, and the descriptor's `volumeBytes` always
 * reports the bytes the written series has.
 */
export async function ensureMprWorkload(options = {}) {
  const bytes = options.bytes ?? MPR_VOLUME_BYTES;
  const makeDir = options.mkdtemp ?? mkdtemp;
  const write = options.writeFile ?? writeFile;
  refuseOverResidencyBudget(bytes);
  const dir = await makeDir(join(os.tmpdir(), "ocelli-mpr-"));
  const pixels = filledPixels(MPR_EDGE * MPR_EDGE, MPR_STORED);
  try {
    for (let index = 0; index < MPR_COUNT; index += 1) {
      const name = mprSliceName(index);
      const slice = geometricCtPart10({
        index,
        pixels,
        sopUid: `2.25.2169000103${index}`,
      });
      await write(join(dir, name), slice);
    }
  } catch (error) {
    // A write that fails part way, a full disk being the likely case on
    // this host, leaves a partial series: remove it, then rethrow, so no
    // ocelli-mpr-* directory outlives a failed workload.
    await rm(dir, { recursive: true, force: true });
    throw error;
  }
  return {
    dir,
    count: MPR_COUNT,
    rows: MPR_EDGE,
    columns: MPR_EDGE,
    // The bytes the written series has, not the injected size the budget
    // refusal checked: a caller passing a different size must not read a
    // claim the 128 written slices do not carry.
    volumeBytes: MPR_VOLUME_BYTES,
  };
}

/**
 * The page-side hooks, installed after the folder is open and before the
 * first MPR mode is entered. They wrap four functions the page's own script
 * declares at global scope, so the runner reads the route's real posts and
 * the page's real consumption without the page carrying any bench code:
 *
 * - `volumeSend` records every outgoing message kind and id. The first
 *   `stage` post is the first subject's start.
 * - `volumeReply` records every incoming message, so a refusal status, which
 *   answers as `kind: "status", ok: false`, is counted wherever it lands.
 * - `volumePlaneReply` records what the page did with a plane reply. The
 *   wrapper reads the cell's `mprFacts` before and after the page's own
 *   handler, so a reply the page accepted is `consumed` and a reply it
 *   discarded as stale, a left generation or a stale residency, is not.
 * - `volumeSlabReply` records what the page did with a slab reply the same
 *   way, the accepted reply's `mprFacts` rewrite being the slab path's own
 *   consumption, F-253's `volumeSlabReply`.
 */
export function installMprHooks(trackPlaneIdentity = false) {
  const events = [];
  window.__mprEvents = events;
  const record = (entry) => events.push({ at: performance.now(), ...entry });
  if (typeof window.volumeSend !== "function"
    || typeof window.volumeReply !== "function"
    || typeof window.volumePlaneReply !== "function"
    || typeof window.volumeSlabReply !== "function") {
    throw new Error("the page did not expose the volume route's functions");
  }
  // Ordinals belong to this page and identify the actual Worker objects.
  // A restarted worker may reuse the page's numeric residency handles.
  const workerIds = trackPlaneIdentity ? new WeakMap() : null;
  let nextWorker = 0;
  let replyingWorker = null;
  function workerId(source) {
    if (!source || typeof source !== "object") return null;
    if (!workerIds.has(source)) workerIds.set(source, ++nextWorker);
    return workerIds.get(source);
  }
  const sendOriginal = window.volumeSend;
  window.volumeSend = function hookedVolumeSend(message, transfer, onReply) {
    if (message && typeof message.kind === "string") {
      let identity;
      if (trackPlaneIdentity && message.kind === "plane") {
        const vp = viewports[message.viewport];
        identity = {
          mode: message.mode, index: message.index,
          generation: message.generation, viewport: message.viewport,
          worker: workerId(volumeWorker), series: message.series,
          seriesKey: vp?.mprSeriesKey, residency: vp?.mprResidency,
        };
      }
      record({ dir: "out", kind: message.kind, id: message.id, ...identity });
    }
    return sendOriginal.call(this, message, transfer, onReply);
  };
  const replyOriginal = window.volumeReply;
  window.volumeReply = function hookedVolumeReply(message, source) {
    if (message && typeof message.kind === "string") {
      record({
        dir: "in",
        kind: message.kind,
        id: message.id,
        ok: message.ok,
        // A refusal status carries its name, page.html's
        // volumeRefuseSentence vocabulary, so a wait that ends on one can
        // name it. The slab self test's tier C outcome reads the name off
        // this record.
        name: typeof message.name === "string" ? message.name : null,
      });
    }
    if (!trackPlaneIdentity) return replyOriginal.call(this, message, source);
    const previous = replyingWorker;
    replyingWorker = workerId(source);
    try {
      return replyOriginal.call(this, message, source);
    } finally {
      replyingWorker = previous;
    }
  };
  const planeOriginal = window.volumePlaneReply;
  // F-253 groups the requested mode and index into a drawn record, so
  // `volumePlaneReply(vp, generation, drawn, reply)` takes the reply fourth.
  window.volumePlaneReply = function hookedVolumePlaneReply(...args) {
    const vp = args[0];
    const reply = args[3];
    const before = vp && vp.mprFacts ? vp.mprFacts : null;
    planeOriginal.apply(this, args);
    const identity = trackPlaneIdentity ? {
      at: performance.now(),
      mode: vp?.mprShownStamp?.mode, index: vp?.mprShownStamp?.index,
      generation: reply?.generation, viewport: reply?.viewport, residency: reply?.residencyId,
      worker: replyingWorker, series: volumeSeriesIds.get(vp?.mprSeriesKey),
      seriesKey: vp?.mprSeriesKey,
      acquiredIndex: vp?.mprShownSnap?.acquired?.spatialIndex,
    } : {};
    record({
      dir: "in",
      kind: "consumed",
      id: reply && reply.id,
      ok: Boolean(reply) && reply.ok === true,
      consumed: Boolean(vp) && Boolean(vp.mprFacts) && vp.mprFacts !== before,
      ...identity,
    });
  };
  // The slab handler takes `volumeSlabReply(vp, generation, fields, reply)`,
  // so the reply is the fourth argument and the same before-and-after read
  // decides consumption: the accepted reply rewrites the cell's `mprFacts`
  // and a refused or stale one leaves it.
  const slabOriginal = window.volumeSlabReply;
  window.volumeSlabReply = function hookedVolumeSlabReply(...args) {
    const vp = args[0];
    const reply = args[3];
    const before = vp && vp.mprFacts ? vp.mprFacts : null;
    slabOriginal.apply(this, args);
    record({
      dir: "in",
      kind: "consumed",
      id: reply && reply.id,
      ok: Boolean(reply) && reply.ok === true,
      consumed: Boolean(vp) && Boolean(vp.mprFacts) && vp.mprFacts !== before,
    });
  };
}

export async function instrumentMpr(page, trackPlaneIdentity = false) {
  await page.evaluate(installMprHooks, trackPlaneIdentity);
}

/** Enter one named plane mode on the page's cell, and clear the recorded
 * events in place, so the entry's own `stage` post is the first one kept. */
export async function enterMprMode(page, mode) {
  await page.evaluate((entered) => {
    const select = document.querySelector(".mpr-select");
    if (!select) throw new Error("the page has no plane control");
    window.__mprEvents.length = 0;
    select.value = entered;
    select.dispatchEvent(new Event("change", { bubbles: true }));
  }, mode);
}

/** Wait for the page to consume its first facts reply, or stop early on a
 * refusal status, a reply the page discarded as stale, or a worker trap, so
 * the sample ends at once and the failure names the cause and its counts
 * instead of the wait running out against a silent page. The construct's
 * reply is a status, so the first consumed facts reply is the first plane's.
 * The trap is read from the page's own DOM: the cell's `.fault` paragraph
 * carries page.html's volumeTrap sentence, and a shown one means the worker
 * is gone and no reply can ever arrive. */
export async function waitForFirstFacts(page) {
  // Playwright's waitForFunction answers with a JSHandle, not the value, so
  // the outcome is unwrapped before its fields are read.
  const outcome = await (await page.waitForFunction(() => {
    const events = window.__mprEvents || [];
    if (events.some((event) => event.dir === "in"
      && event.kind === "status" && event.ok === false)) {
      return { refused: true };
    }
    if (events.some((event) => event.dir === "in"
      && event.kind === "consumed" && event.ok === true && event.consumed === false)) {
      return { stale: true };
    }
    const trapped = Array.from(document.querySelectorAll(".fault")).some(
      (node) => !node.hidden && typeof node.textContent === "string"
        && node.textContent.startsWith("The volume worker hit a trap"),
    );
    if (trapped) return { trapped: true };
    const consumed = events.some((event) => event.dir === "in"
      && event.kind === "consumed" && event.ok === true && event.consumed === true);
    return consumed ? { ok: true } : false;
  }, null, { timeout: 180000 })).jsonValue();
  if (outcome.ok) return;
  if (outcome.trapped) {
    throw new Error("the first plane never completed: the volume worker trapped"
      + " before any reply, the cell shows the worker trap fault");
  }
  // The message is the pure builder's, so the reason names the cause that
  // ended the wait and the counts are the classifier's own.
  throw new Error(firstPlaneFailureOf(await readEvents(page)).message);
}

export async function readEvents(page) {
  return page.evaluate(() => window.__mprEvents || []);
}

/**
 * Commit the slab step subject's held thickness on the page's first cell's
 * Thickness control, the input's change event being the commit the page
 * acts on, and wait for that first slab post's matching consumed slabFacts
 * reply, so the measured steps below start from a cell whose slab is
 * already drawn. The wait is takeStep's own observable condition over the
 * recorded events, never a fixed sleep, and it ends early on a refusal
 * status, on a stale discard and on a worker trap: the first two are the
 * failure builder's to name, the trap is named at the throw.
 */
export async function commitSlabThickness(page, thicknessMm = MPR_SLAB_THICKNESS_MM) {
  const baseline = await page.evaluate(() => (window.__mprEvents || []).length);
  await page.evaluate((thickness) => {
    const input = document.querySelector(".mpr-thickness");
    if (!input) throw new Error("the page has no thickness control");
    input.value = String(thickness);
    input.dispatchEvent(new Event("change", { bubbles: true }));
  }, thicknessMm);
  const outcome = await (await page.waitForFunction((start) => {
    const fresh = (window.__mprEvents || []).slice(start);
    const refusal = fresh.find((event) => event.dir === "in"
      && event.kind === "status" && event.ok === false);
    if (refusal) return { ended: refusal };
    // A stale first slab, a reply the page discarded because the generation
    // moved under it, never closes the window either, so it ends the wait
    // here the way takeStep's wait ends on one, and the failure builder
    // names it.
    const stale = fresh.find((event) => event.dir === "in"
      && event.kind === "consumed" && event.ok === true && event.consumed === false);
    if (stale) return { ended: stale };
    // The trap read is the first plane wait's own, for the same reason: a
    // trapped worker answers nothing, so the wait ends at once and names
    // the fault instead of running out against a silent page.
    const trapped = Array.from(document.querySelectorAll(".fault")).some(
      (node) => !node.hidden && typeof node.textContent === "string"
        && node.textContent.startsWith("The volume worker hit a trap"),
    );
    if (trapped) return { trapped: true };
    const post = fresh.find((event) => event.dir === "out" && event.kind === "slab");
    if (!post) return false;
    const consumed = fresh.find((event) => event.dir === "in"
      && event.kind === "consumed" && event.id === post.id
      && event.ok === true && event.consumed === true);
    return consumed ? { ok: true } : false;
  }, baseline, { timeout: 180000 })).jsonValue();
  if (outcome.ok) return;
  if (outcome.trapped) {
    throw new Error("the first slab never completed: the volume worker trapped"
      + " before any reply, the cell shows the worker trap fault");
  }
  // A refusal or a stale discard ends the wait at once, and the pure builder
  // names the event that ended it and its counts instead of the silence
  // every early end shares.
  throw new Error(stepFailureOf(await readEvents(page), baseline, outcome.ended ?? null).message);
}

/**
 * One one-index step, issued only after the previous reply, so animation-
 * frame coalescing never folds two steps into one sample. ArrowDown is the
 * page's own next-index key, `showIndex(vp, vp.viewIndex + 1)`, which marks
 * the plane dirty and posts one message on the next animation frame: a
 * `plane` post at thickness 0 and a `slab` post at the held thickness, so
 * the slab step subject passes `postKind` "slab" and measures the same
 * navigation's slab route.
 */
export async function takeStep(page, postKind = "plane") {
  const baseline = await page.evaluate(() => (window.__mprEvents || []).length);
  await page.keyboard.press("ArrowDown");
  // Playwright's waitForFunction answers with a JSHandle, not the value, so
  // the outcome is unwrapped before its fields are read.
  const outcome = await (await page.waitForFunction(([start, kind]) => {
    const fresh = (window.__mprEvents || []).slice(start);
    const refusal = fresh.find((event) => event.dir === "in"
      && event.kind === "status" && event.ok === false);
    if (refusal) return { ended: refusal };
    const stale = fresh.find((event) => event.dir === "in"
      && event.kind === "consumed" && event.ok === true && event.consumed === false);
    if (stale) return { ended: stale };
    const post = fresh.find((event) => event.dir === "out" && event.kind === kind);
    if (!post) return false;
    const consumed = fresh.find((event) => event.dir === "in"
      && event.kind === "consumed" && event.id === post.id
      && event.ok === true && event.consumed === true);
    return consumed ? { start: post.at, end: consumed.at } : false;
  }, [baseline, postKind], { timeout: 60000 })).jsonValue();
  if (outcome.start !== undefined) {
    return { start: outcome.start, end: outcome.end, ms: outcome.end - outcome.start };
  }
  // A refusal or a stale discard ends the step at once, and the pure builder
  // names the event that ended the wait and its counts instead of the wait
  // running out against a silent page.
  throw new Error(stepFailureOf(await readEvents(page), baseline, outcome.ended).message);
}

/**
 * The tier the volume worker itself resolved, read from the worker's own
 * realm through the same glue namespace the worker's bind imported and the
 * same instance's stored tier. The worker response carries the
 * `'wasm-unsafe-eval'` the page policy keeps out, so this runs in the worker
 * realm and not in the page. The URL below is the route the worker itself
 * imports, examples/folder-viewer/src/volume-worker.js.
 */
export async function observeTier(page) {
  const worker = page.workers().find((candidate) => candidate.url().endsWith("/volume-worker.js"));
  if (!worker) throw new Error("the page has no volume worker to ask its tier");
  return worker.evaluate(async () => {
    const glue = await import("/lib/ocelli-volume/ocelli_wasm.js");
    // The namespace wrapper, not the raw export: `default()` initialises the
    // glue's own module state, and the wrapper reads the same instance the
    // worker's bind resolved.
    await glue.default();
    return glue.resolvedTier();
  });
}

/**
 * The first subject's sample from one page's recorded events. The span runs
 * from the first `stage` post, the moment the page enters an MPR mode on the
 * cell, to the first consumed facts reply. A refusal status or a reply the
 * page discarded as stale invalidates the sample, and both are counted.
 */
export function firstPlaneSampleOf(events) {
  const counts = { refusals: 0, stale: 0 };
  for (const event of events) {
    if (event.dir !== "in") continue;
    if (event.kind === "status" && event.ok === false) counts.refusals += 1;
    else if (event.kind === "consumed" && event.ok === true && event.consumed === false) {
      counts.stale += 1;
    }
  }
  const stage = events.find((event) => event.dir === "out" && event.kind === "stage");
  const consumed = events.find((event) => event.dir === "in"
    && event.kind === "consumed" && event.ok === true && event.consumed === true);
  if (!stage) {
    return { valid: false, reason: "the page posted no stage message", counts };
  }
  // An early end happens precisely because no consumed reply arrived, so a
  // refusal status and a stale discard are judged before the missing
  // consumed reply: the reason names the cause that ended the wait, not the
  // silence every early end shares.
  if (counts.refusals > 0) {
    return { valid: false, reason: "the span carries a refusal status", counts };
  }
  if (counts.stale > 0) {
    return { valid: false, reason: "the span carries a stale reply", counts };
  }
  if (!consumed) {
    return { valid: false, reason: "the page consumed no facts reply", counts };
  }
  return { valid: true, start: stage.at, end: consumed.at, ms: consumed.at - stage.at, counts };
}

/**
 * The step subjects' samples from one page's recorded events after
 * `baseline`. Each post of `postKind`, `plane` for F-203's step subject and
 * `slab` for F-253's, opens one window, closed by the consumed facts or
 * slabFacts reply that matches its id. A refusal status or a stale reply inside
 * a window invalidates that window's sample, and a refusal or a stale reply
 * outside any window is counted too, so every event the wait ends on is
 * counted wherever it falls. A second post while one waits, or a post
 * that never met its reply, is counted and produces no sample.
 */
export function stepSamplesOf(events, baseline, postKind = "plane") {
  const fresh = events.slice(baseline);
  const samples = [];
  const counts = { refusals: 0, stale: 0, unmatchedPosts: 0 };
  let post = null;
  let windowEvents = null;
  const close = (reply) => {
    const refusals = windowEvents.filter((event) => event.dir === "in"
      && event.kind === "status" && event.ok === false).length;
    const stale = windowEvents.filter((event) => event.dir === "in"
      && event.kind === "consumed" && event.ok === true && event.consumed === false).length;
    counts.refusals += refusals;
    counts.stale += stale;
    let reason = null;
    if (refusals > 0) reason = "the step window carries a refusal status";
    else if (stale > 0) reason = "the step window carries a stale reply";
    samples.push({
      start: post.at,
      end: reply.at,
      ms: reply.at - post.at,
      valid: reason === null,
      reason,
    });
    post = null;
    windowEvents = null;
  };
  for (const event of fresh) {
    if (post === null) {
      if (event.dir === "out" && event.kind === postKind) {
        post = event;
        windowEvents = [];
      } else if (event.dir === "in" && event.kind === "status" && event.ok === false) {
        counts.refusals += 1;
      } else if (event.dir === "in" && event.kind === "consumed"
        && event.ok === true && event.consumed === false) {
        // The wait ends on a stale reply wherever it falls, so one outside
        // any window is counted here, beside the refusal this branch
        // already counted, and the failure message never reports 0 stale
        // replies for the event that ended the wait.
        counts.stale += 1;
      }
      continue;
    }
    if (event.dir === "out" && event.kind === postKind) {
      counts.unmatchedPosts += 1;
      continue;
    }
    windowEvents.push(event);
    const consumed = event.dir === "in" && event.kind === "consumed"
      && event.id === post.id && event.ok === true && event.consumed === true;
    const refusal = event.dir === "in" && event.kind === "status"
      && event.ok === false && event.id === post.id;
    if (consumed || refusal) close(event);
  }
  if (post !== null) {
    // The window never closed: the matching consumed reply never arrived,
    // which is exactly what ended the step. Its refusal statuses and stale
    // discards are counted here, beside unmatchedPosts, so the failure
    // message carries a true count for the cause that ended the wait.
    counts.refusals += windowEvents.filter((event) => event.dir === "in"
      && event.kind === "status" && event.ok === false).length;
    counts.stale += windowEvents.filter((event) => event.dir === "in"
      && event.kind === "consumed" && event.ok === true && event.consumed === false).length;
    counts.unmatchedPosts += 1;
  }
  return { samples, counts };
}

/**
 * The first plane's early-end message, built from the recorded events alone.
 * The reason names the cause, a refusal status or a stale discard, and the
 * message carries both counts, so the two waits throw exactly what the unit
 * rows pin and a silent page cannot turn a refusal into "consumed no facts
 * reply".
 */
export function firstPlaneFailureOf(events) {
  const sample = firstPlaneSampleOf(events);
  return {
    reason: sample.reason,
    counts: sample.counts,
    message: `the first plane never completed: ${sample.reason}`
      + `, ${sample.counts.refusals} refusals and ${sample.counts.stale} stale replies`,
  };
}

/**
 * The step's early-end message, built from the recorded events after
 * `baseline` alone, in the same shape as the first plane's. `ended` is the
 * event the wait ended on, a refusal status or a stale reply, and the reason
 * names it: the classifier counts that event wherever it falls against the
 * windows. The fallback reason is kept only for a wait that ended on no
 * event.
 */
export function stepFailureOf(events, baseline, ended = null) {
  const audited = stepSamplesOf(events, baseline);
  let reason = null;
  if (ended !== null) {
    reason = ended.kind === "status"
      ? "the step wait ended on a refusal status"
      : "the step wait ended on a stale reply";
  } else {
    const invalid = audited.samples.find((sample) => !sample.valid);
    reason = invalid ? invalid.reason : "the step wait ended on no event";
  }
  return {
    reason,
    counts: audited.counts,
    message: `the step's sample is invalid: ${reason}`
      + `, ${audited.counts.refusals} refusals and ${audited.counts.stale} stale replies`,
  };
}

/**
 * The run's tier is the first sample's tier, the tier the launch resolved on
 * this host. A sample whose page resolved a different tier is invalid,
 * never kept, so a figure never mixes tiers and a tier C figure never lands
 * beside a tier B one. An already-invalid sample keeps its own reason and
 * is not recounted. No separate mismatch count is returned: the count a
 * reader sees is the invalid-sample count the figure refuses on.
 */
export function samplesOfRunTier(samples, tiers) {
  const tier = tiers[0];
  const classified = samples.map((sample, index) => {
    if (sample.valid === false || tiers[index] === tier) return sample;
    return {
      ...sample,
      valid: false,
      reason: `the page resolved tier ${tiers[index]} against the run's tier ${tier}`,
    };
  });
  return { tier, samples: classified };
}

/**
 * The per-sample tier list, one entry per sample, each sample named by the
 * tier its own page resolved. Page i's samples carry page i's tier, and
 * every caller refuses a page that took fewer or more samples than
 * `perPage` before the call, so the sample's page is its position over
 * `perPage` and a figure never pools samples from pages of mixed tiers
 * without marking them invalid. This is the shared rule of both step runs
 * here and of the cursor subjects, which import it.
 */
export function tiersPerSampleOf(samples, tiers, perPage) {
  return samples.map((_, index) => tiers[Math.floor(index / perPage)]);
}

/**
 * The recorded figure: the median over exactly the expected sample count,
 * every one of them valid. A shorter set or an invalid sample is not a
 * measurement and refuses by name, the shape the scroll row states.
 */
export function figureFromSamples(samples, expected, label) {
  if (samples.length !== expected) {
    throw new Error(`${label} took ${samples.length} samples, expected ${expected}`);
  }
  const invalid = samples.filter((sample) => !sample.valid);
  if (invalid.length > 0) {
    throw new Error(
      `${label} has ${invalid.length} invalid samples: ${invalid[0].reason}`,
    );
  }
  return median(samples.map((sample) => sample.ms));
}

/**
 * The first plane run's recorded detail, built from the run's classified
 * samples and the workload alone. First-plane samples carry the per-page
 * counts, so the audited totals sum the samples.
 */
export function firstPlaneDetailOf({ reported, pages, run, workload }) {
  return {
    profile: reported,
    pages,
    samples_ms: run.samples.map((sample) => sample.ms),
    refusals: run.samples.reduce((total, sample) => total + sample.counts.refusals, 0),
    stale: run.samples.reduce((total, sample) => total + sample.counts.stale, 0),
    tier: run.tier,
    workload: {
      count: workload.count,
      rows: workload.rows,
      columns: workload.columns,
      volume_bytes: workload.volumeBytes,
    },
  };
}

/**
 * The plane step run's recorded detail, built from the run's classified
 * samples, the per-page classifier results and the workload alone. Step
 * samples carry start, end, ms, valid and reason and no counts field, so
 * the audited totals sum the per-page results the classifier returned and
 * never a counts field read off the samples.
 */
export function planeStepDetailOf({ reported, pages, stepsPerPage, run, pageResults, workload }) {
  return {
    profile: reported,
    pages,
    steps_per_page: stepsPerPage,
    samples_ms: run.samples.map((sample) => sample.ms),
    refusals: pageResults.reduce((total, result) => total + result.counts.refusals, 0),
    stale: pageResults.reduce((total, result) => total + result.counts.stale, 0),
    tier: run.tier,
    workload: {
      count: workload.count,
      rows: workload.rows,
      columns: workload.columns,
      volume_bytes: workload.volumeBytes,
    },
  };
}

/** The five @ocelli/core leaf modules the volume worker imports at its top
 * level, examples/folder-viewer/src/volume-worker.js's BULK_URL, PANIC_URL,
 * LOAD_URL, OPTIONS_URL and ERROR_URL, served from packages/core/dist. A
 * missing one 404s inside the module worker, the worker never evaluates, and
 * the page's onerror turns that into the worker trap with no reply, which in
 * a fresh worktree read as a 180 s wait against a silent page. The
 * precondition therefore names the missing module and the build command. */
export const VOLUME_WORKER_CORE_MODULES = [
  "bulk.js",
  "panic.js",
  "load.js",
  "options.js",
  "ocelli-error.js",
];

/** The volume module build the served page fetches and the five core
 * modules the volume worker imports at its top level must both be on disk.
 * The cursor subject's MPR configuration rides the same worker, so it
 * imports this check rather than copying it. */
export async function ensureVolumeGlueBuilt() {
  try {
    await readFile(repoPath("crates", "ocelli-wasm", "pkg-volume", "ocelli_wasm.js"));
  } catch {
    throw new Error(
      "the volume module build is not on disk. Run bin/ocelli.sh wasm-volume in the repository",
    );
  }
  for (const name of VOLUME_WORKER_CORE_MODULES) {
    try {
      await readFile(repoPath("packages", "core", "dist", name));
    } catch {
      throw new Error(
        `the volume worker's core module ${name} is not on disk. `
        + "Run npm run build --workspace @ocelli/core in the repository",
      );
    }
  }
}

async function openMprPage(browser, server, workload) {
  const page = await openPage(browser, server.url);
  await openFolder(page, workload.dir);
  await instrumentMpr(page);
  await enterMprMode(page, "axial");
  await waitForFirstFacts(page);
  return page;
}

async function runFirstPlane(options) {
  return withRun(options, async ({ workload, server, chromium, reported }) => {
    const pages = MPR_PAGES;
    const samples = [];
    const tiers = [];
    for (let index = 0; index < pages; index += 1) {
      const page = await openPage(browserState.browser, server.url);
      try {
        await openFolder(page, workload.dir);
        await instrumentMpr(page);
        await enterMprMode(page, "axial");
        await waitForFirstFacts(page);
        const sample = firstPlaneSampleOf(await readEvents(page));
        samples.push(sample);
        // Each page spawns its own volume worker and resolves its own tier,
        // so every page is asked. A page whose tier differs from the run's
        // first sample is invalid and counted, never kept, because a median
        // over mixed tiers describes neither.
        tiers.push(await observeTier(page));
      } finally {
        await page.close();
      }
    }
    const run = samplesOfRunTier(samples, tiers);
    const figure = figureFromSamples(run.samples, pages, "the first plane");
    return {
      value: figure,
      detail: firstPlaneDetailOf({ reported, pages, run, workload }),
      instrument: { chromium, tier: run.tier },
    };
  });
}

async function runPlaneStep(options) {
  return withRun(options, async ({ workload, server, chromium, reported }) => {
    const pages = MPR_PAGES;
    const stepsPerPage = MPR_STEPS_PER_PAGE;
    const pageResults = [];
    const tiers = [];
    for (let index = 0; index < pages; index += 1) {
      const page = await openPage(browserState.browser, server.url);
      try {
        await openFolder(page, workload.dir);
        await instrumentMpr(page);
        await enterMprMode(page, "axial");
        await waitForFirstFacts(page);
        const baseline = await page.evaluate(() => (window.__mprEvents || []).length);
        const arrivals = [];
        for (let step = 0; step < stepsPerPage; step += 1) {
          arrivals.push(await takeStep(page));
        }
        const audited = stepSamplesOf(await readEvents(page), baseline);
        if (audited.samples.length !== stepsPerPage) {
          throw new Error(
            `the page recorded ${audited.samples.length} step samples, issued ${stepsPerPage}`,
          );
        }
        if (audited.counts.unmatchedPosts !== 0) {
          throw new Error(
            `the page recorded ${audited.counts.unmatchedPosts} plane posts outside a serial step`,
          );
        }
        pageResults.push(audited);
        tiers.push(await observeTier(page));
      } finally {
        await page.close();
      }
    }
    const samples = pageResults.flatMap((result) => result.samples);
    const tiersPerSample = tiersPerSampleOf(samples, tiers, stepsPerPage);
    const run = samplesOfRunTier(samples, tiersPerSample);
    const figure = figureFromSamples(run.samples, pages * stepsPerPage, "the plane step");
    return {
      value: figure,
      detail: planeStepDetailOf({ reported, pages, stepsPerPage, run, pageResults, workload }),
      instrument: { chromium, tier: run.tier },
    };
  });
}

const ACQUIRED_OWNER_FIELDS = ["worker", "series", "seriesKey", "generation", "residency", "viewport"];

/** Qualify the public acquired route before admitting its post-to-facts span. */
export function acquiredStepOf(events, baseline, mode, index, warmOwner) {
  const { samples, counts } = stepSamplesOf(events, baseline);
  if (samples.length !== 1 || !samples[0].valid || Object.values(counts).some(Boolean)) {
    throw new Error(`mode ${mode} at ${index} did not consume exactly one plane: ${JSON.stringify(counts)}`);
  }
  const fresh = events.slice(baseline);
  const post = fresh.find((event) => event.dir === "out" && event.kind === "plane");
  const reply = fresh.find((event) => event.dir === "in" && event.kind === "consumed"
    && event.id === post.id);
  if (post.viewport !== 0 || post.mode !== mode || post.index !== index
    || !Number.isSafeInteger(post.generation) || !Number.isSafeInteger(post.id)
    || typeof post.seriesKey !== "string" || !post.seriesKey
    || ![post.worker, post.series, post.residency].every((value) => Number.isSafeInteger(value) && value > 0)
    || !reply || ACQUIRED_OWNER_FIELDS.some((field) => reply[field] !== post[field])
    || reply.mode !== mode || reply.index !== index
    || (mode === 5 && reply.acquiredIndex !== index)
    || !Number.isFinite(samples[0].ms) || samples[0].ms < 0) {
    throw new Error(`mode ${mode} at ${index} did not match the posted and consumed plane identity`);
  }
  const owner = Object.fromEntries(ACQUIRED_OWNER_FIELDS.map((field) => [field, post[field]]));
  if (warmOwner) {
    const changed = ACQUIRED_OWNER_FIELDS.filter((field) => owner[field] !== warmOwner[field]);
    if (changed.length > 0) {
      throw new Error(`mode ${mode} at ${index} replaced the warm plane owner: ${changed.join(", ")}`);
    }
  }
  return { ...samples[0], owner };
}

async function takeAcquiredStep(page, mode, index, action, warmOwner) {
  const baseline = await page.evaluate(() => window.__mprEvents.length);
  await action();
  await page.waitForFunction((start) => {
    const fresh = window.__mprEvents.slice(start);
    return fresh.some((event) => event.dir === "in" && (
      event.kind === "consumed" || event.kind === "trap"
      || (event.kind === "status" && event.ok === false)
    ));
  }, baseline, { timeout: 60000 });
  return acquiredStepOf(await readEvents(page), baseline, mode, index, warmOwner);
}

const ACQUIRED_WARM_INDEX = 48;

async function runAcquiredPage(server, workload, mode) {
  const page = await openPage(browserState.browser, server.url);
  try {
    await openFolder(page, workload.dir);
    await instrumentMpr(page, true);
    await enterMprMode(page, "acquired");
    await waitForFirstFacts(page);
    const warm = await takeAcquiredStep(page, 0, ACQUIRED_WARM_INDEX, () => page.locator("#scrub").evaluate((input, index) => {
      input.value = String(index);
      input.dispatchEvent(new Event("input", { bubbles: true }));
    }, ACQUIRED_WARM_INDEX));
    const { owner } = warm;
    if (owner.seriesKey !== `uid:${MPR_SERIES_UID}`) {
      throw new Error("the warm plane does not belong to the synthetic acquired series");
    }
    if (mode === 5) {
      await takeAcquiredStep(page, mode, ACQUIRED_WARM_INDEX,
        () => page.locator("[data-between-slices]").evaluate((input) => input.click()), owner);
    }
    const tier = await observeTier(page);
    const samples = [];
    const increment = mode === 5 ? 0.5 : 1;
    for (let step = 1; step <= MPR_STEPS_PER_PAGE; step += 1) {
      const index = ACQUIRED_WARM_INDEX + step * increment;
      samples.push(await takeAcquiredStep(page, mode, index, () => page.keyboard.press("ArrowDown"), owner));
    }
    return { tier, owner, samples };
  } finally {
    await page.close();
  }
}

async function acquiredArtifacts(url, binary) {
  const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
  const served = async (path) => {
    const response = await globalThis.fetch(new URL(path, url));
    if (!response.ok) throw new Error(`the viewer could not serve ${path}`);
    return sha256(Buffer.from(await response.arrayBuffer()));
  };
  return {
    viewer_sha256: sha256(await readFile(binary)),
    volume_worker_sha256: await served("/volume-worker.js"),
    volume_glue_sha256: await served("/lib/ocelli-volume/ocelli_wasm.js"),
    volume_wasm_sha256: await served("/lib/ocelli-volume/ocelli_wasm_bg.wasm"),
  };
}

async function acquiredWorkloadHash(workload) {
  const files = (await readdir(workload.dir)).sort();
  if (files.length !== MPR_COUNT || files.some((name, index) => name !== mprSliceName(index))) {
    throw new Error("the acquired workload does not have its exact synthetic series files");
  }
  const digest = createHash("sha256");
  for (const name of files) {
    digest.update(name);
    digest.update(createHash("sha256").update(await readFile(join(workload.dir, name))).digest());
  }
  return digest.digest("hex");
}

async function runBetweenSlices(options) {
  if (options.profile != null && options.profile !== "release") {
    throw new Error("the between-slices variant requires the release viewer");
  }
  return withRun({ ...options, profile: "release" }, async ({ workload, server, chromium, reported, binary }) => {
    if (reported !== "release") throw new Error("the viewer process did not report release");
    const artifacts = await acquiredArtifacts(server.url, binary);
    const workloadSha256 = await acquiredWorkloadHash(workload);
    const host = hostClass(os);
    const before = conditions(os);
    const byMode = { 0: [], 5: [] };
    let tier;
    for (let pair = 0; pair < MPR_PAGES; pair += 1) {
      for (const mode of pair % 2 === 0 ? [0, 5] : [5, 0]) {
        const result = await runAcquiredPage(server, workload, mode);
        tier ??= result.tier;
        if (!["A", "B", "C"].includes(tier) || tier !== result.tier) {
          throw new Error(`mode ${mode} page resolved tier ${result.tier} against the run tier ${tier}`);
        }
        byMode[mode].push(result);
      }
    }
    const after = conditions(os);
    const endArtifacts = await acquiredArtifacts(server.url, binary);
    if (Object.keys(artifacts).some((name) => artifacts[name] !== endArtifacts[name])) {
      throw new Error("the viewer or its volume artifacts changed during the paired run");
    }
    if (await acquiredWorkloadHash(workload) !== workloadSha256) {
      throw new Error("the synthetic acquired series changed during the paired run");
    }
    const report = (mode) => ({
      median_ms: figureFromSamples(byMode[mode].flatMap(({ samples }) => samples),
        MPR_PAGES * MPR_STEPS_PER_PAGE, `mode ${mode}`),
      samples_ms_by_page: byMode[mode].map(({ samples }) => samples.map((sample) => sample.ms)),
      warm_owner_by_page: byMode[mode].map(({ owner }) => owner),
    });
    return {
      variant: "between-slices",
      profile: reported,
      instrument: { chromium, tier },
      host,
      conditions: { before, after },
      artifacts,
      workload: {
        series_uid: MPR_SERIES_UID,
        sha256: workloadSha256,
        count: workload.count,
        rows: workload.rows,
        columns: workload.columns,
        volume_bytes: workload.volumeBytes,
        warm_index: ACQUIRED_WARM_INDEX,
        pages_per_mode: MPR_PAGES,
        requests_per_page: MPR_STEPS_PER_PAGE,
      },
      mode0: report(0),
      mode5: report(5),
    };
  });
}

/**
 * The first subject, `viewer.mpr_first_plane`. The figure is the median of
 * 5 fresh pages of one span each. `selfTest` runs one page and reports no
 * figure, only the proof that the page reaches a matching facts reply.
 */
export async function measureMprFirstPlane(options = {}) {
  if (options.selfTest === true) {
    return withRun({}, async ({ workload, server, chromium, reported }) => {
      const page = await openMprPage(browserState.browser, server, workload);
      try {
        const events = await readEvents(page);
        const sample = firstPlaneSampleOf(events);
        if (!sample.valid) throw new Error(`the first plane never completed: ${sample.reason}`);
        const tier = await observeTier(page);
        return {
          selfTest: true,
          profile: reported,
          first_plane_ms: sample.ms,
          refusals: sample.counts.refusals,
          stale: sample.counts.stale,
          tier,
          workload: {
            count: workload.count,
            rows: workload.rows,
            columns: workload.columns,
            volume_bytes: workload.volumeBytes,
          },
          instrument: { chromium, tier },
        };
      } finally {
        await page.close();
      }
    });
  }
  return runFirstPlane(options);
}

/**
 * The second subject, `viewer.mpr_plane_step`. The figure is the median of
 * the step samples over 5 fresh pages, 12 serial one-index steps per page.
 * `selfTest` runs one page with 3 steps and reports no figure.
 */
export async function measureMprPlaneStep(options = {}) {
  if (options.variant === "between-slices") return runBetweenSlices(options);
  if (options.selfTest === true) {
    return withRun({}, async ({ workload, server, chromium, reported }) => {
      const page = await openMprPage(browserState.browser, server, workload);
      try {
        const baseline = await page.evaluate(() => (window.__mprEvents || []).length);
        for (let step = 0; step < 3; step += 1) await takeStep(page);
        const audited = stepSamplesOf(await readEvents(page), baseline);
        if (audited.samples.length !== 3) {
          throw new Error(`the self test recorded ${audited.samples.length} step samples, issued 3`);
        }
        const invalid = audited.samples.filter((sample) => !sample.valid);
        if (invalid.length > 0) {
          throw new Error(`the self test recorded an invalid step sample: ${invalid[0].reason}`);
        }
        const tier = await observeTier(page);
        return {
          selfTest: true,
          profile: reported,
          step_ms: audited.samples.map((sample) => sample.ms),
          refusals: audited.counts.refusals,
          stale: audited.counts.stale,
          tier,
          workload: {
            count: workload.count,
            rows: workload.rows,
            columns: workload.columns,
            volume_bytes: workload.volumeBytes,
          },
          instrument: { chromium, tier },
        };
      } finally {
        await page.close();
      }
    });
  }
  return runPlaneStep(options);
}

/**
 * F-253's slab step run, the plane step run's shape at the held thickness:
 * each page enters the axial mode, commits the runner's thickness and waits
 * for the first slab's own reply, then issues the serial one-index steps,
 * whose posts are `slab` messages now. The detail builder is the step
 * subjects' shared one, the recorded fields being the same shape.
 */
async function runSlabStep(options) {
  return withRun(options, async ({ workload, server, chromium, reported }) => {
    const pages = MPR_PAGES;
    const stepsPerPage = MPR_STEPS_PER_PAGE;
    const pageResults = [];
    const tiers = [];
    for (let index = 0; index < pages; index += 1) {
      const page = await openPage(browserState.browser, server.url);
      try {
        await openFolder(page, workload.dir);
        await instrumentMpr(page);
        await enterMprMode(page, "axial");
        await waitForFirstFacts(page);
        await commitSlabThickness(page);
        const baseline = await page.evaluate(() => (window.__mprEvents || []).length);
        const arrivals = [];
        for (let step = 0; step < stepsPerPage; step += 1) {
          arrivals.push(await takeStep(page, "slab"));
        }
        const audited = stepSamplesOf(await readEvents(page), baseline, "slab");
        if (audited.samples.length !== stepsPerPage) {
          throw new Error(
            `the page recorded ${audited.samples.length} step samples, issued ${stepsPerPage}`,
          );
        }
        if (audited.counts.unmatchedPosts !== 0) {
          throw new Error(
            `the page recorded ${audited.counts.unmatchedPosts} slab posts outside a serial step`,
          );
        }
        pageResults.push(audited);
        tiers.push(await observeTier(page));
      } finally {
        await page.close();
      }
    }
    const samples = pageResults.flatMap((result) => result.samples);
    const tiersPerSample = tiersPerSampleOf(samples, tiers, stepsPerPage);
    const run = samplesOfRunTier(samples, tiersPerSample);
    const figure = figureFromSamples(run.samples, pages * stepsPerPage, "the slab step");
    return {
      value: figure,
      detail: planeStepDetailOf({ reported, pages, stepsPerPage, run, pageResults, workload }),
      instrument: { chromium, tier: run.tier },
    };
  });
}

/**
 * The slab self test's named tier C outcome. A headless launch resolves
 * tier C, which refuses every slab before allocation, so the commit's
 * failure is the subject's "does not apply on tier C" answer exactly when
 * the tier reads C and the refusal is named tier-c-unavailable, the worker's
 * own name for that refusal, crates/ocelli-wasm/src/volume.rs. The outcome
 * records nothing: no figure, no samples. Any other failure, including the
 * same refusal on a tier that draws slabs, is the failure it was and the
 * caller rethrows it.
 */
export function slabSelfTestOutcomeOf(events, tier) {
  if (tier !== "C") return null;
  const refusal = events.find((event) => event.dir === "in"
    && event.kind === "status" && event.ok === false
    && event.name === "tier-c-unavailable");
  if (!refusal) return null;
  return {
    applies: false,
    outcome: "does not apply on tier C",
    tier,
    refusal: refusal.name,
  };
}

/**
 * The third subject, `viewer.slab_step`. The figure is the median of the
 * slab step samples over 5 fresh pages, 12 serial one-index steps per page
 * at the held thickness. `selfTest` runs one page with 3 steps and reports
 * no figure, and on tier C, which refuses every slab, it reports the named
 * does-not-apply outcome and records nothing.
 */
export async function measureSlabStep(options = {}) {
  if (options.selfTest === true) {
    return withRun({}, async ({ workload, server, chromium, reported }) => {
      const page = await openMprPage(browserState.browser, server, workload);
      try {
        let commitFailure = null;
        try {
          await commitSlabThickness(page);
        } catch (error) {
          commitFailure = error;
        }
        const tier = await observeTier(page);
        if (commitFailure !== null) {
          const outcome = slabSelfTestOutcomeOf(await readEvents(page), tier);
          if (outcome === null) throw commitFailure;
          return {
            selfTest: true,
            applies: outcome.applies,
            outcome: outcome.outcome,
            refusal: outcome.refusal,
            profile: reported,
            thickness_mm: MPR_SLAB_THICKNESS_MM,
            tier: outcome.tier,
            workload: {
              count: workload.count,
              rows: workload.rows,
              columns: workload.columns,
              volume_bytes: workload.volumeBytes,
            },
            instrument: { chromium, tier: outcome.tier },
          };
        }
        const baseline = await page.evaluate(() => (window.__mprEvents || []).length);
        for (let step = 0; step < 3; step += 1) await takeStep(page, "slab");
        const audited = stepSamplesOf(await readEvents(page), baseline, "slab");
        if (audited.samples.length !== 3) {
          throw new Error(`the self test recorded ${audited.samples.length} step samples, issued 3`);
        }
        const invalid = audited.samples.filter((sample) => !sample.valid);
        if (invalid.length > 0) {
          throw new Error(`the self test recorded an invalid step sample: ${invalid[0].reason}`);
        }
        return {
          selfTest: true,
          profile: reported,
          thickness_mm: MPR_SLAB_THICKNESS_MM,
          step_ms: audited.samples.map((sample) => sample.ms),
          refusals: audited.counts.refusals,
          stale: audited.counts.stale,
          tier,
          workload: {
            count: workload.count,
            rows: workload.rows,
            columns: workload.columns,
            volume_bytes: workload.volumeBytes,
          },
          instrument: { chromium, tier },
        };
      } finally {
        await page.close();
      }
    });
  }
  return runSlabStep(options);
}
