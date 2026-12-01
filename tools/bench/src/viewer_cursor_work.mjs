// Shared work for the F-252 cursor subjects, `viewer.cursor_stack_pair` and
// `viewer.cursor_mpr_preset`, beside the
// two F-203 MPR subjects. The runners reuse the F-203 workload module's
// geometric CT series, its over-budget refusal, its tier rule and its figure
// rule, and drive the page's own linked cursor: one exchange from
// immediately before the animation-frame slot's send to the cursor layer
// holding the drawn glyph, its move landed and its answer applied. Each
// subject records one configuration, a 1 by 2 stack pair and the 3 by 1 MPR
// preset, as one scalar figure over its own samples, and no subject's figure
// pools the two configurations' samples.
//
// The workload exists only inside the runner: the F-203 geometric series in
// its temporary directory, plus one 8-slice sagittal stack series written
// into the same directory in the same Frame of Reference, PS3.3
// C.7.4.1.1.1, so the /cursor route answers across the two series. Nothing
// lands in git. The sagittal series is the stack source and the 128-slice
// axial series the stack target, so one exchange's request body re-sends the
// axial target's whole 128-plane list, the per-request body size OQ3 names
// as part of what this subject measures.

import { Buffer } from "node:buffer";
import { rm, writeFile } from "node:fs/promises";
import { join } from "node:path";

import {
  ensureMprWorkload,
  ensureVolumeGlueBuilt,
  figureFromSamples,
  geometricCtPart10,
  MPR_COUNT,
  MPR_EDGE,
  MPR_STORED,
  observeTier,
  samplesOfRunTier,
} from "./viewer_mpr_work.mjs";
import {
  ensureViewerBinary,
  filledPixels,
  launchBrowser,
  median,
  openFolder,
  openPage,
  reportedBuild,
  startViewer,
  stopViewer,
} from "./viewer_work.mjs";

/** The browser handle the pages come from, set by `withRun`. */
const browserState = { browser: null };

/** The run's shared frame: the release binary, a fresh temporary workload,
 * one viewer process and one browser, all torn down in the caller's sight,
 * in the acquisition order the F-203 module's withRun states. */
async function withRun(options, body) {
  await ensureVolumeGlueBuilt();
  const binary = await ensureViewerBinary(options.profile, options.build);
  let workload = null;
  try {
    workload = await ensureCursorWorkload();
    const server = await startViewer(binary);
    try {
      const { browser, chromium } = await launchBrowser();
      browserState.browser = browser;
      try {
        const reported = await reportedBuild(server.url);
        return await body({ workload, server, chromium, reported });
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

/** The stack series' slices. Eight sagittal planes at patient x = 8k, so the
 * pointer column over the axial volume names a slice no further than 0.5 mm
 * from the nearest plane of an axial target, inside the 5 mm display
 * threshold, and the target's whole 128-plane list rides every request. */
export const CURSOR_STACK_COUNT = 8;
/** One Series Instance UID for the stack series, PS3.3 C.7.4.1.1.1, the same
 * text length as the MPR series' so the generator's UI padding is unchanged. */
export const CURSOR_STACK_SERIES_UID = "2.25.2169000201";
/** Exchanges per page and fresh pages per recorded run, per configuration. */
export const CURSOR_EXCHANGES_PER_PAGE = 8;
export const CURSOR_PAGES = 5;

/**
 * One sagittal stack slice, explicit VR little endian Part 10, built through
 * the F-203 generator with the sagittal geometry. PS3.3 C.7.6.2.1.1:
 * Image Position (Patient) of slice k is (8k, 0, 127), the centre of the
 * first transmitted voxel, Image Orientation (Patient) `0\1\0\0\0\-1`, the
 * columns running +y from y 0 and the rows running -z from z 127, and
 * Pixel Spacing 0.5 mm row then column, so the last row's centre sits at
 * z = 127 - 0.5 * 255 = -0.5.
 */
export function stackSlicePart10({ index, pixels, sopUid }) {
  if (!Number.isInteger(index) || index < 0) {
    throw new Error("a geometric slice needs its stack index");
  }
  if (!Buffer.isBuffer(pixels) || pixels.length !== MPR_EDGE * MPR_EDGE * 2) {
    throw new Error("a geometric slice needs one 256 by 256 16-bit pixel block");
  }
  return geometricCtPart10({
    index,
    pixels,
    sopUid,
    seriesUid: CURSOR_STACK_SERIES_UID,
    position: `${8 * index}\\0\\127`,
    orientation: "0\\1\\0\\0\\0\\-1",
  });
}

/**
 * The workload series, generated fresh in a temporary directory the caller
 * removes: the F-203 geometric CT series through its own maker, then the
 * sagittal stack series written beside it. The writer is injectable so the
 * unit rows can drive a failing stack write without touching the real
 * temporary directory, and a failing stack write removes the whole workload
 * directory, so no ocelli-mpr-* directory outlives a failed workload.
 */
export async function ensureCursorWorkload(options = {}) {
  const write = options.writeFile ?? writeFile;
  const workload = await ensureMprWorkload(options.mpr);
  try {
    const pixels = filledPixels(MPR_EDGE * MPR_EDGE, MPR_STORED);
    for (let index = 0; index < CURSOR_STACK_COUNT; index += 1) {
      const name = `cursor-${String(index).padStart(4, "0")}.dcm`;
      const slice = stackSlicePart10({
        index,
        pixels,
        sopUid: `2.25.216900030${index}`,
      });
      await write(join(workload.dir, name), slice);
    }
  } catch (error) {
    await rm(workload.dir, { recursive: true, force: true });
    throw error;
  }
  return {
    ...workload,
    stackCount: CURSOR_STACK_COUNT,
    stackSeriesUid: CURSOR_STACK_SERIES_UID,
  };
}

/**
 * The page-side hooks, installed after the page's cells are ready and before
 * the first exchange. They wrap five functions the page's own script
 * declares at global scope, so the runner reads the cursor route's real
 * sends, answers and draws without the page carrying any bench code:
 *
 * - `cursorExchange` pushes the span's start at its own entry, immediately
 *   before the send, and keeps the event only when the page's async
 *   function resolves truthy: a call that resolves null or false, an early
 *   return's sweep or a dead ticket's, is not an exchange. The falsy
 *   resolution's entry is marked `kept: false`, never spliced out, so the
 *   event log stays append-only and the wait's baseline over it keeps
 *   reading the same positions, and the classifier skips a marked entry.
 * - `cursorReply` records every stack target's commit-rule inputs at reply
 *   time, the same fields the page's own commit rule reads one line later.
 * - `applyCursorMpr` records every MPR target's stamp through the page's own
 *   `cursorStampHolds`, never a copy of the rule.
 * - `drawCursor` wraps the target cell's cursor layer, so the draw event is
 *   recorded when the layer's own replaceChildren lands the glyph, the
 *   span's end. An early return or a callback bail that clears or mutates
 *   nothing records no draw. The draw records the ticket the page drew it
 *   under, so the classifier pairs draws with exchanges by flight.
 * - `volumeReply` records the worker's status verdicts, the MPR path's
 *   refusals.
 */
export function installCursorHooks() {
  const events = [];
  window.__cursorEvents = events;
  const record = (entry) => {
    const pushed = { at: performance.now(), ...entry };
    events.push(pushed);
    return pushed;
  };
  if (typeof window.cursorExchange !== "function"
    || typeof window.cursorReply !== "function"
    || typeof window.applyCursorMpr !== "function"
    || typeof window.drawCursor !== "function"
    || typeof window.volumeReply !== "function"
    || typeof window.cursorStampHolds !== "function") {
    throw new Error("the page did not expose the cursor route's functions");
  }
  const exchangeOriginal = window.cursorExchange;
  window.cursorExchange = function hookedCursorExchange(want) {
    // The span's start is stamped at the hook's own entry, immediately
    // before the original builds the body and sends the request, and the
    // event is pushed there so the window opens before the reply's events.
    // The page's function is async, so the return is a Promise and never
    // the flight itself: the event stays only when the promise resolves
    // truthy, and a resolved null or false, an early return's sweep or a
    // dead ticket's, is not an exchange. S2, review pass 2: the falsy
    // resolution marks its entry instead of splicing it. The wait reads
    // the log by position from its own baseline, so removing an entry the
    // baseline already counted shifts every later one across it and loses
    // the live exchange the baseline was taken for. The classifier skips
    // a marked entry, and the log stays append-only everywhere else.
    const entry = record({ dir: "out", kind: "exchange" });
    const flight = exchangeOriginal.call(this, want);
    Promise.resolve(flight).then((resolved) => {
      if (resolved) return;
      entry.kept = false;
    });
    return flight;
  };
  const replyOriginal = window.cursorReply;
  window.cursorReply = function hookedCursorReply(reply, stackTargets, ticket) {
    const answers = reply && Array.isArray(reply.targets) ? reply.targets : [];
    const targets = stackTargets.map((target, at) => {
      const vp = target.vp;
      return {
        cell: vp ? vp.cell : -1,
        shown: target.shown,
        // The page's own commit-rule inputs, read at reply time: a target
        // whose load token or view index moved since the request is dropped.
        loadTokenHeld: Boolean(vp) && vp.loadToken === target.loadToken,
        viewIndexHeld: Boolean(vp) && vp.viewIndex === target.viewIndex,
        answer: answers[at] ?? null,
      };
    });
    record({ dir: "in", kind: "stack", ticket, targets });
    return replyOriginal.call(this, reply, stackTargets, ticket);
  };
  const mprOriginal = window.applyCursorMpr;
  window.applyCursorMpr = function hookedApplyCursorMpr(reply, mprTargets, ticket) {
    const records = reply && reply.ok === true && Array.isArray(reply.targets)
      ? reply.targets
      : [];
    const targets = mprTargets.map((target, at) => {
      const vp = target.vp;
      const one = records[at] ?? null;
      return {
        cell: vp ? vp.cell : -1,
        stampHeld: Boolean(vp && one) && window.cursorStampHolds(one, vp),
        residencyHeld: Boolean(vp && one) && one.residencyId === vp.mprResidency,
        record: one,
      };
    });
    record({ dir: "in", kind: "mpr", ticket, targets });
    return mprOriginal.call(this, reply, mprTargets, ticket);
  };
  const drawOriginal = window.drawCursor;
  const wrappedLayers = new WeakSet();
  window.drawCursor = function hookedDrawCursor(vp, clientX, clientY, ticket) {
    // The span's end is the cell's cursor layer holding the drawn glyph, so
    // the draw event is recorded by the layer's own replaceChildren and not
    // at the call: drawCursor returns early on a missing layer or a cleared
    // toggle, and its loadLibrary callback bails on a moved ticket, a
    // remote or signal cell, an empty box or no lines, each of which is not
    // a draw. A clearing call lands no node and records nothing. The draw
    // carries the ticket the page drew it under, so the classifier pairs
    // the draw with the exchange whose flight it answers: the page's
    // callback draws only under the ticket it was handed, page.html's
    // drawCursor, so the stamp the call leaves on the layer is the ticket
    // of any glyph that callback lands.
    const layer = vp && vp.dom && vp.dom.cursor;
    if (layer && !wrappedLayers.has(layer)) {
      wrappedLayers.add(layer);
      const replaceOriginal = layer.replaceChildren;
      layer.replaceChildren = function hookedReplaceChildren(...nodes) {
        const drawn = replaceOriginal.apply(this, nodes);
        if (nodes.length > 0) {
          record({ dir: "in", kind: "drawn", cell: vp.cell, ticket: layer.__cursorTicket });
        }
        return drawn;
      };
    }
    if (layer) layer.__cursorTicket = ticket;
    return drawOriginal.call(this, vp, clientX, clientY, ticket);
  };
  const volumeReplyOriginal = window.volumeReply;
  window.volumeReply = function hookedVolumeReply(message, source) {
    if (message && message.kind === "status") {
      record({ dir: "in", kind: "workerStatus", ok: message.ok === true });
    }
    return volumeReplyOriginal.call(this, message, source);
  };
}

export async function readCursorEvents(page) {
  return page.evaluate(() => window.__cursorEvents || []);
}

/** One stack target's verdict under the page's own commit rule, read from
 * the recorded inputs alone: null keeps, "refused" names a route refusal,
 * "dropped" names a stale discard. */
function stackTargetVerdict(entry) {
  const answer = entry.answer;
  if (!answer || answer.cell !== entry.cell
    || !entry.loadTokenHeld || !entry.viewIndexHeld
    || !Number.isInteger(answer.shown)) {
    return "dropped";
  }
  if (answer.refused) return "refused";
  if (!Number.isFinite(answer.x) || !Number.isFinite(answer.y)) return "dropped";
  return null;
}

/** One MPR target's verdict under the page's own commit rule: a record the
 * stamp or the residency refuses is dropped, and a threshold or outside flag
 * refuses the draw, the plan's refused answer. */
function mprTargetVerdict(entry) {
  const one = entry.record;
  if (!one || !entry.stampHeld || !entry.residencyHeld) return "dropped";
  if (one.threshold || one.outside) return "refused";
  if (one.status === "moved" && !Number.isFinite(one.movedIndex)) return "dropped";
  if (one.status !== "moved"
    && (!Number.isFinite(one.pageX) || !Number.isFinite(one.pageY))) {
    return "dropped";
  }
  return null;
}

/**
 * The exchange samples from one page's recorded events after `baseline`.
 * Each exchange the hook kept opens one window, closed by the draws of
 * every expected cell: the span the subject states, from immediately
 * before the request is sent to the cursor layer holding the drawn glyph.
 * A refused answer, a dropped answer or a worker refusal inside a window
 * invalidates that window's sample, and each is counted wherever it falls.
 * A newer exchange that replaces an open window ends it invalid, and a
 * window that never closed is counted and produces no sample.
 * S2, review pass 2: an entry the hook marked `kept: false`, a flight that
 * resolved falsy after it was recorded, opens no window, so the append-only
 * log's positions stay true and the pairing is the flights' own: the open
 * window adopts its flight's ticket from the reply that answers it, and a
 * draw closes only a window whose ticket is its own. S3, review pass 3:
 * the pairing is by flight only, so a draw recorded with no ticket is
 * never paired by position: it ends the open window as a sample invalid
 * with that named cause, and a draw whose ticket the window has not
 * adopted yet closes nothing.
 */
export function cursorExchangeSamplesOf(events, expectedCells, baseline) {
  const fresh = events.slice(baseline);
  const wanted = new Set(expectedCells);
  const samples = [];
  const counts = { refusedAnswers: 0, droppedAnswers: 0, workerRefusals: 0, unclosedExchanges: 0 };
  let open = null;
  const close = (end) => {
    samples.push({
      start: open.start,
      end,
      ms: end - open.start,
      valid: open.tainted === null,
      reason: open.tainted,
    });
    open = null;
  };
  for (const event of fresh) {
    if (event.dir === "out" && event.kind === "exchange") {
      if (event.kept === false) continue;
      if (open !== null) {
        counts.unclosedExchanges += 1;
        samples.push({
          start: open.start, end: event.at, ms: event.at - open.start, valid: false,
          reason: "a newer exchange replaced the open one before every target drew",
        });
      }
      open = { start: event.at, ticket: null, draws: new Set(), tainted: null };
      continue;
    }
    if (event.dir !== "in") continue;
    if (event.kind === "workerStatus") {
      if (event.ok === false) {
        counts.workerRefusals += 1;
        if (open !== null && open.tainted === null) {
          open.tainted = "a worker status refused the exchange";
        }
      }
      continue;
    }
    if (event.kind === "drawn") {
      if (open !== null && wanted.has(event.cell)) {
        // S3, review pass 3: the pairing is by flight only. A draw with no
        // ticket has no flight to pair with, so it never pairs by
        // position: it ends the open window as a sample invalid with that
        // named cause. A draw under a ticket the window has not adopted
        // yet closes nothing, and a draw the page drew under another
        // flight's ticket closes nothing, as before.
        if (event.ticket == null) {
          if (open.tainted === null) {
            open.tainted = "a draw landed with no ticket, so no flight pairs it";
          }
          close(event.at);
        } else if (open.ticket !== null && event.ticket === open.ticket) {
          open.draws.add(event.cell);
          if (open.draws.size === wanted.size) close(event.at);
        }
      }
      continue;
    }
    if (event.kind !== "stack" && event.kind !== "mpr") continue;
    if (open !== null && open.ticket === null && event.ticket != null) {
      open.ticket = event.ticket;
    }
    for (const entry of event.targets) {
      const verdict = event.kind === "stack"
        ? stackTargetVerdict(entry)
        : mprTargetVerdict(entry);
      if (verdict === "refused") counts.refusedAnswers += 1;
      if (verdict === "dropped") counts.droppedAnswers += 1;
      if (verdict !== null && open !== null && open.tainted === null) {
        open.tainted = verdict === "refused"
          ? "a target's answer was refused"
          : "a target's answer was dropped as stale";
      }
    }
  }
  if (open !== null) counts.unclosedExchanges += 1;
  return { samples, counts };
}

/**
 * The exchange's early-end message, built from the recorded events after
 * `baseline` alone, in the shape the step's builder keeps. `ended` is the
 * cause the wait ended on, so the reason names it, not the silence every
 * early end shares.
 */
export function cursorFailureOf(events, baseline, expectedCells, ended = null) {
  const audited = cursorExchangeSamplesOf(events, expectedCells, baseline);
  let reason = null;
  if (ended === "worker refusal") {
    reason = "the exchange wait ended on a worker refusal";
  } else if (ended === "refused answer") {
    reason = "the exchange wait ended on a refused answer";
  } else if (ended === "dropped answer") {
    reason = "the exchange wait ended on a dropped answer";
  } else {
    const invalid = audited.samples.find((sample) => !sample.valid);
    reason = invalid ? invalid.reason
      : audited.counts.unclosedExchanges > 0
        ? "the exchange's window never closed"
        : "the exchange wait ended on no event";
  }
  return {
    reason,
    counts: audited.counts,
    message: `the cursor exchange's sample is invalid: ${reason}`
      + `, ${audited.counts.refusedAnswers} refused and ${audited.counts.droppedAnswers}`
      + ` dropped answers and ${audited.counts.workerRefusals} worker refusals`,
  };
}

/** The page function the wait runs, self-contained so Playwright can
 * serialize it: it ends early on the same three causes the classifier
 * invalidates a sample for, and succeeds when every expected cell has drawn
 * since the baseline. */
function cursorWaitPage({ start, cells }) {
  const fresh = (window.__cursorEvents || []).slice(start);
  for (const event of fresh) {
    if (event.kind === "workerStatus" && event.ok === false) {
      return { ended: "worker refusal" };
    }
    if (event.kind === "stack" || event.kind === "mpr") {
      for (const entry of event.targets) {
        const answer = event.kind === "stack" ? entry.answer : entry.record;
        const stale = event.kind === "stack"
          ? !answer || answer.cell !== entry.cell
            || !entry.loadTokenHeld || !entry.viewIndexHeld
            || !Number.isInteger(answer.shown)
            || (!answer.refused && !Number.isFinite(answer.x))
          : !answer || !entry.stampHeld || !entry.residencyHeld;
        if (stale) return { ended: "dropped answer" };
        if (answer && (answer.refused || answer.threshold || answer.outside)) {
          return { ended: "refused answer" };
        }
      }
    }
  }
  const drawn = new Set(fresh
    .filter((event) => event.kind === "drawn" && cells.includes(event.cell))
    .map((event) => event.cell));
  return drawn.size >= cells.length ? { ok: true } : false;
}

/**
 * One exchange, issued by the pointer move the caller positions, sampled
 * from the page's own recorded events. The wait ends at once on a worker
 * refusal, a refused answer or a dropped answer, so a silent page cannot
 * turn a named cause into a timeout.
 */
export async function takeCursorExchange(page, position, expectedCells) {
  const baseline = await page.evaluate(() => (window.__cursorEvents || []).length);
  await page.mouse.move(position.x, position.y);
  // Playwright's waitForFunction answers with a JSHandle, not the value, so
  // the outcome is unwrapped before its fields are read.
  const outcome = await (await page.waitForFunction(
    cursorWaitPage,
    { start: baseline, cells: expectedCells },
    { timeout: 60000 },
  )).jsonValue();
  const events = await readCursorEvents(page);
  if (outcome.ok) {
    const audited = cursorExchangeSamplesOf(events, expectedCells, baseline);
    const sample = audited.samples[audited.samples.length - 1];
    if (sample && sample.valid) return sample;
    return Promise.reject(new Error(
      cursorFailureOf(events, baseline, expectedCells, null).message));
  }
  return Promise.reject(new Error(
    cursorFailureOf(events, baseline, expectedCells, outcome.ended).message));
}

/**
 * The per-page tier mapped over one run's samples, the plane step's own
 * rule: page i's samples carry page i's tier, so a page whose worker or
 * route resolved another tier marks only its own samples. Each page
 * contributes exactly `perPage` samples, which both exchange loops refuse
 * otherwise, so the sample's page is its position over `perPage`.
 */
export function tiersPerSampleOf(samples, tiers, perPage) {
  return samples.map((_, index) => tiers[Math.floor(index / perPage)]);
}

/**
 * One configuration's classified run and its figure, the recorded half of
 * one subject. The configuration is classified by the tiers its own pages
 * read, the MPR preset's from each page's volume worker and the stack
 * pair's from the stack route's own draw path, so one configuration never
 * borrows the other's tier and a mismatch within it marks its samples
 * invalid. Its figure is the median over exactly its expected sample
 * count, every one of them valid, the shared figure rule's refusal naming
 * the configuration that fell short. No figure pools two configurations'
 * samples: each subject drives its own call with its own samples.
 */
export function cursorSyncRunOf({ label, samples, tiers, counts, pages, exchangesPerPage }) {
  const run = samplesOfRunTier(
    samples,
    tiersPerSampleOf(samples, tiers, exchangesPerPage),
  );
  return {
    tier: run.tier,
    samples: run.samples,
    counts,
    figure: figureFromSamples(run.samples, pages * exchangesPerPage, label),
  };
}

/**
 * The recorded detail, built from one configuration's classified run and
 * the workload alone. It carries the tier of the path that served the
 * samples, the samples, their median and the audited counts, so a reader
 * never reads one configuration through the other.
 */
export function cursorSyncDetailOf({ reported, pages, exchangesPerPage, configuration, run, workload }) {
  const medianOf = median(run.samples.map((sample) => sample.ms));
  return {
    profile: reported,
    pages,
    exchanges_per_page: exchangesPerPage,
    configuration,
    tier: run.tier,
    samples_ms: run.samples.map((sample) => sample.ms),
    median_ms: medianOf,
    refused_answers: run.counts.refusedAnswers,
    dropped_answers: run.counts.droppedAnswers,
    worker_refusals: run.counts.workerRefusals,
    unclosed_exchanges: run.counts.unclosedExchanges,
    workload: {
      count: workload.count,
      rows: workload.rows,
      columns: workload.columns,
      volume_bytes: workload.volumeBytes,
      stack_count: workload.stackCount,
    },
  };
}

/** The page's series-list key of the series holding exactly `count` images,
 * found in the page's own list, never assumed from file order. */
async function seriesKeyOf(page, count) {
  const key = await page.evaluate((wanted) => {
    const row = seriesList.find((candidate) => candidate.images.length === wanted);
    return row ? row.key : null;
  }, count);
  if (!key) {
    throw new Error(`the workload has no series of ${count} images in the page's list`);
  }
  return key;
}

/**
 * The stack pair's page: the 1 by 2 layout, the sagittal stack series as the
 * source cell 0 and the 128-slice axial series as the target cell 1, so one
 * exchange's request body re-sends the axial target's whole 128-plane list.
 * The pointer's page pixels over the source are chosen from the source's own
 * geometry, PS3.3 C.7.6.2.1.1: the source's columns run +y at 0.5 mm and its
 * rows run -z from z 127 at 0.5 mm, so page pixel (px, py) names the patient
 * point (0, (px - 0.5) * 0.5, 127 - (py - 0.5) * 0.5). The axial target's
 * nearest slice is the one at patient z, 0.5 mm away at most, inside the
 * 5 mm display threshold, and it moves exchange to exchange as py does.
 */
const STACK_Z = [10, 20, 30, 40, 50, 60, 70, 80];
/** py = 254.5 - 2z, the page row of patient z on the source's own plane. */
const STACK_POSITIONS = STACK_Z.map((z) => ({ px: 128.5, py: 254.5 - 2 * z }));

async function openStackPairPage(browser, server, workload) {
  const page = await openPage(browser, server.url);
  await openFolder(page, workload.dir);
  await page.locator("#layout").click();
  await page.locator('#layout-picker [aria-label="1 by 2"]').click();
  const stackKey = await seriesKeyOf(page, CURSOR_STACK_COUNT);
  const volumeKey = await seriesKeyOf(page, MPR_COUNT);
  await page.locator('.cell[data-cell="0"]').click();
  await page.locator(`#series-list button[data-key="${stackKey}"]`).click();
  await page.locator('.cell[data-cell="1"]').click();
  await page.locator(`#series-list button[data-key="${volumeKey}"]`).click();
  await page.waitForFunction(
    () => Boolean(viewports[0] && viewports[0].paintedImage
      && viewports[1] && viewports[1].paintedImage),
    null,
    { timeout: 30000 },
  );
  await page.evaluate(installCursorHooks);
  await page.locator("#toggle-cursor").click();
  return page;
}

function zeroCounts() {
  return { refusedAnswers: 0, droppedAnswers: 0, workerRefusals: 0, unclosedExchanges: 0 };
}

function addCounts(total, audited) {
  total.refusedAnswers += audited.counts.refusedAnswers;
  total.droppedAnswers += audited.counts.droppedAnswers;
  total.workerRefusals += audited.counts.workerRefusals;
  total.unclosedExchanges += audited.counts.unclosedExchanges;
}

/** The stack pair's exchanges over one open page: one exchange per position,
 * each waited out before the next pointer move, then the page's own recorded
 * events audited over the whole page, so every window is classified and
 * counted, never only the spans the waits returned. */
async function takeStackExchanges(page, positions) {
  for (const position of positions) {
    const client = await page.evaluate(([px, py]) => {
      const at = imageToClient(viewports[0], { x: px, y: py });
      return at ? { x: at.x, y: at.y } : null;
    }, [position.px, position.py]);
    if (!client) throw new Error("the source cell mapped no client point for the exchange");
    await takeCursorExchange(page, client, [1]);
  }
  const audited = cursorExchangeSamplesOf(await readCursorEvents(page), [1], 0);
  if (audited.samples.length !== positions.length) {
    throw new Error(
      `the stack pair's page recorded ${audited.samples.length} exchange samples, took ${positions.length}`,
    );
  }
  const invalid = audited.samples.find((sample) => !sample.valid);
  if (invalid) {
    throw new Error(`the stack pair's page recorded an invalid exchange sample: ${invalid.reason}`);
  }
  return audited;
}

/** The MPR preset's exchanges over one open page, the stack pair's shape
 * over the two named planes. */
async function takeMprExchanges(page, planes) {
  for (const [planeX, planeY] of planes) {
    const client = await page.evaluate(([cell, px, py]) => {
      const vp = viewports[cell];
      const box = volumePlaneBox(vp);
      const at = box ? volumePlaneClient(vp.mprFacts, box, px, py) : null;
      return at ? { x: at.x, y: at.y } : null;
    }, [0, planeX + 0.5, planeY + 0.5]);
    if (!client) throw new Error("the axial cell mapped no client point for the exchange");
    await takeCursorExchange(page, client, [1, 2]);
  }
  const audited = cursorExchangeSamplesOf(await readCursorEvents(page), [1, 2], 0);
  if (audited.samples.length !== planes.length) {
    throw new Error(
      `the MPR preset's page recorded ${audited.samples.length} exchange samples, took ${planes.length}`,
    );
  }
  const invalid = audited.samples.find((sample) => !sample.valid);
  if (invalid) {
    throw new Error(`the MPR preset's page recorded an invalid exchange sample: ${invalid.reason}`);
  }
  return audited;
}

/**
 * The stack pair's tier, read from the stack route's own draw path. The
 * stack pair's page holds no MPR cell and spawns no volume worker, so the
 * volume worker's tier is not the stack samples' tier and is never
 * borrowed: the route draws through the page's own 2d canvas raster, the
 * CPU tier D-07 declares for that path, and the read refuses a page whose
 * painted cells draw any other way, an MPR cell included or a context
 * that is not the page's 2d raster.
 */
export async function observeStackTier(page) {
  const tier = await page.evaluate(() => {
    const painted = viewports.filter((vp) => vp && vp.paintedImage);
    if (painted.length === 0) return null;
    for (const vp of painted) {
      if (vp.mprFacts || vp.mprMode) return null;
      // N1, review pass 2: the definition states the draw goes through the
      // page's 2d raster, so the read checks the context is one, not
      // merely that some context exists.
      if (!(vp.viewContext instanceof CanvasRenderingContext2D)) return null;
    }
    return "C";
  });
  if (tier !== "C") {
    throw new Error("the stack pair's page draws through no 2d raster to read its tier from");
  }
  return tier;
}

async function runStackPair(browser, server, workload) {
  const samples = [];
  const counts = zeroCounts();
  const tiers = [];
  for (let index = 0; index < CURSOR_PAGES; index += 1) {
    const page = await openStackPairPage(browser, server, workload);
    try {
      const audited = await takeStackExchanges(page, STACK_POSITIONS);
      samples.push(...audited.samples);
      addCounts(counts, audited);
      // Each page's stack route is read for the tier the path that served
      // its samples draws through, never borrowed from another
      // configuration's worker.
      tiers.push(await observeStackTier(page));
    } finally {
      await page.close();
    }
  }
  return { samples, counts, tiers };
}

/**
 * The MPR preset's page: the outlined cell 0 selects the 128-slice axial
 * series through the list by its image count, the preset builds its three
 * orthogonal planes, and the pointer over the axial cell makes the sagittal
 * and coronal targets the exchange's two named planes. The pointer's plane
 * page pixels are chosen from the volume's own geometry, PS3.3
 * C.7.6.2.1.1: the axial plane at its centre index names the patient point
 * (0.5 * (px - 0.5), 0.5 * (py - 0.5), 64), so page pixel px = j + 0.5
 * names the sagittal plane index j exactly, 0 mm away, and py = i + 0.5
 * the coronal index i.
 */
const MPR_PLANES = [
  [60, 100], [90, 60], [120, 140], [70, 90],
  [140, 110], [100, 70], [160, 130], [80, 150],
];

async function openMprPage(browser, server, workload) {
  const page = await openPage(browser, server.url);
  await openFolder(page, workload.dir);
  // The preset builds over the active cell's series, so the page selects
  // the 128-slice axial series through the list by its image count, the
  // stack pair page's own rule, and the list's order is never assumed.
  const volumeKey = await seriesKeyOf(page, MPR_COUNT);
  await page.locator('.cell[data-cell="0"]').click();
  await page.locator(`#series-list button[data-key="${volumeKey}"]`).click();
  // N2, review pass 2: the paint wait is tied to the series the click
  // selected, so a page where cell 0 already held any painted series from
  // the folder open cannot satisfy the wait without the selection.
  await page.waitForFunction(
    (key) => Boolean(viewports[0] && viewports[0].paintedImage
      && viewports[0].seriesKey === key),
    volumeKey,
    { timeout: 30000 },
  );
  await page.locator("#mpr-preset").click();
  await page.waitForFunction(
    () => [0, 1, 2].every((cell) => viewports[cell].mprFacts && viewports[cell].mprResidency > 0),
    null,
    { timeout: 60000 },
  );
  await page.evaluate(installCursorHooks);
  await page.locator("#toggle-cursor").click();
  return page;
}

async function runMprPreset(browser, server, workload) {
  const samples = [];
  const counts = zeroCounts();
  const tiers = [];
  for (let index = 0; index < CURSOR_PAGES; index += 1) {
    const page = await openMprPage(browser, server, workload);
    try {
      const audited = await takeMprExchanges(page, MPR_PLANES);
      samples.push(...audited.samples);
      addCounts(counts, audited);
      // Each page spawns its own volume worker and resolves its own tier,
      // so every page is asked, the F-203 rule.
      tiers.push(await observeTier(page));
    } finally {
      await page.close();
    }
  }
  return { samples, counts, tiers };
}

/**
 * One cursor subject's recorded outcome, the shape run.mjs's runSubjects
 * consumes: one scalar value, the recorded detail and the runner's own
 * instrument. Both runCursor functions return through this builder, and the
 * record row in viewer_cursor_work_test.mjs drives it, so the row pins the
 * record the harness records and not a hand-built shape: the value is the
 * run's one scalar figure, the tier rides the detail, and the runner's
 * instrument carries only the chromium version beside the tier read.
 */
export function cursorRunnerOutcome({ configuration, run, workload, reported, chromium }) {
  return {
    value: run.figure,
    detail: cursorSyncDetailOf({
      reported,
      pages: CURSOR_PAGES,
      exchangesPerPage: CURSOR_EXCHANGES_PER_PAGE,
      configuration,
      run,
      workload,
    }),
    instrument: { chromium, tier: run.tier },
  };
}

/** The stack pair subject's recorded run: the configuration's samples,
 * its own figure and its own tier, one scalar value. */
async function runCursorStackPair(options) {
  return withRun(options, async ({ workload, server, chromium, reported }) => {
    const stack = await runStackPair(browserState.browser, server, workload);
    const run = cursorSyncRunOf({
      label: "the stack pair",
      samples: stack.samples,
      tiers: stack.tiers,
      counts: stack.counts,
      pages: CURSOR_PAGES,
      exchangesPerPage: CURSOR_EXCHANGES_PER_PAGE,
    });
    return cursorRunnerOutcome({
      configuration: "stack-pair", run, workload, reported, chromium,
    });
  });
}

/** The MPR preset subject's recorded run, the stack pair's shape over the
 * volume worker's tier. */
async function runCursorMprPreset(options) {
  return withRun(options, async ({ workload, server, chromium, reported }) => {
    const mpr = await runMprPreset(browserState.browser, server, workload);
    const run = cursorSyncRunOf({
      label: "the MPR preset",
      samples: mpr.samples,
      tiers: mpr.tiers,
      counts: mpr.counts,
      pages: CURSOR_PAGES,
      exchangesPerPage: CURSOR_EXCHANGES_PER_PAGE,
    });
    return cursorRunnerOutcome({
      configuration: "mpr-preset", run, workload, reported, chromium,
    });
  });
}

/**
 * The stack pair subject, `viewer.cursor_stack_pair`. One scalar figure,
 * the median of the stack pair's own samples. `selfTest` runs one page
 * with 3 exchanges and reports no figure, only the proof that the
 * exchanges complete, their samples classify valid and the page's own
 * tier read names the stack route's 2d raster, the read the recorded run
 * does on every page.
 */
export async function measureCursorStackPair(options = {}) {
  if (options.selfTest === true) {
    return withRun({}, async ({ workload, server, chromium, reported }) => {
      const page = await openStackPairPage(browserState.browser, server, workload);
      let audited;
      let tier;
      try {
        audited = await takeStackExchanges(page, STACK_POSITIONS.slice(0, 3));
        // S1, review pass 2: the self-test reaches the stack route's own
        // tier read, so the guard limit names what its rows drive.
        tier = await observeStackTier(page);
      } finally {
        await page.close();
      }
      return {
        selfTest: true,
        profile: reported,
        stack_exchange_ms: audited.samples.map((sample) => sample.ms),
        tier,
        workload: {
          count: workload.count,
          rows: workload.rows,
          columns: workload.columns,
          volume_bytes: workload.volumeBytes,
          stack_count: workload.stackCount,
        },
        instrument: { chromium, tier },
      };
    });
  }
  return runCursorStackPair(options);
}

/**
 * The MPR preset subject, `viewer.cursor_mpr_preset`. One scalar figure,
 * the median of the MPR preset's own samples. `selfTest` runs one page
 * with 3 exchanges and reports no figure, only the proof that the
 * exchanges complete, their samples classify valid and the page's volume
 * worker names its tier.
 */
export async function measureCursorMprPreset(options = {}) {
  if (options.selfTest === true) {
    return withRun({}, async ({ workload, server, chromium, reported }) => {
      const page = await openMprPage(browserState.browser, server, workload);
      let audited;
      let tier;
      try {
        audited = await takeMprExchanges(page, MPR_PLANES.slice(0, 3));
        tier = await observeTier(page);
      } finally {
        await page.close();
      }
      return {
        selfTest: true,
        profile: reported,
        mpr_exchange_ms: audited.samples.map((sample) => sample.ms),
        tier,
        workload: {
          count: workload.count,
          rows: workload.rows,
          columns: workload.columns,
          volume_bytes: workload.volumeBytes,
          stack_count: workload.stackCount,
        },
        instrument: { chromium, tier },
      };
    });
  }
  return runCursorMprPreset(options);
}
