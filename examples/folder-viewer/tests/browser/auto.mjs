// F-227 AC15. The automatic window in the page, on synthetic folders.
//
//   PT     20 slices of 32 by 32, unsigned, no window, Rescale Slope 0.5,
//          0.75, 1 and 1.25 in turn, stored 0 outside a disc of radius 12
//          and a pattern from 10 to 99 inside it
//   MR     3 slices of the same shape, no window, slope 1, stored three
//          times the PT pattern
//   CT     1 slice storing Window Center 40 and Width 400
//
// The design's rule is computed here again, independently of the local
// process: `series_sample(20)` picks `k * 19 / 15` for k from 0 to 15, each
// slice's modality value is `stored * slope` in f32 with stored 0 left out,
// and the window runs between the nearest ranks `ceil(n / 100)` and
// `ceil(99 n / 100)` of the pooled values. The library moves each edge at
// most 16 f32 units inward, so the reply must agree with it to 0.01.
//
// Each check names the wrong page it rejects. Every PT slice must show the
// same WW and WL with `Auto window`, which a per-slice window does not. The
// grey at the disc centre must be that window's LINEAR_EXACT grey on the
// first and the last slice, whose slopes differ, so one slope for the pool
// or a per-slice window draws a different grey. Exactly one
// `/series-window` request is made per series that stores no window, none
// for the windowed CT and none on scrolling, a W/L drag or Reset. A drag
// removes the words, Reset and the `Auto window` row restore them. A
// refused `/series-window` shows `Auto window, this image`. With the window
// link on, Reset in the outlined cell sends the outlined one's own series
// window pair, so the other cell shows that pair labelled `manual`, not its
// own series' window. A series first shown after a
// process restart, a 40-file series under a 4 MiB cache that evicts the
// files posted at open, and a series with a changed file outside and one
// inside its sample each still show one series window, which a page that
// re-posts one gone file, stops at the first 410 or posts every image to ask
// does not. The 4 MiB case also requires exactly one 410 then a 200, which a
// process whose round evicts the sampled files it has not read yet does not
// give. Under a 1 MiB cache, which cannot hold the 16 sampled files, the
// page stops within 17 replies and shows `Auto window, this image`, which a
// page that does not remember what it posted never does.
//
// The files are written by this script into a temporary folder, carry no
// patient attributes, and are removed afterwards. Each observation starts its
// own viewer with OCELLI_PORT=0 and reads the URL it prints. The restart case
// starts the second process on the first one's port. The first three are
// stopped by PID, the others through `stopViewer`, through tools/bench's
// pinned Playwright. Every viewer is stopped in a `finally` of its own, so a
// thrown step or a failed browser launch or close cannot skip it, and the run
// ends by confirming that no viewer it started is still alive.
// `bin/ocelli.sh gate viewer-browser` runs it after changed.mjs.

import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { mkdtempSync, readFileSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { ensureViewerBinary, longEl, shortEl, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { enhanced, heldCleanup, PAINT_PROBE } from "./window.mjs";

// The page's own top-level bindings, read inside `page.evaluate` bodies,
// which run in the page and not in Node. F-275's twice case calls
// `markChanged` twice through `page.evaluate`.
/* global setLayout, setLink, cellShown, seriesWindows, seriesWindowJobs, probeFiles, seriesFiles,  changedFiles, markChanged, queueMicrotask, seriesWindowWanted */

// Every viewer this run started, so the end of the run can confirm each is gone.
const started = [];

async function track(binary, env) {
  const server = await startViewer(binary, env);
  started.push(server.pid);
  return server;
}

/** `run(holder)` with a viewer in `holder.server`, stopped whatever happens. */
async function withViewer(binary, env, run) {
  const holder = { server: await track(binary, env) };
  try {
    return await run(holder);
  } finally {
    await stopViewer(holder.server.child);
  }
}

/** `run(browser)` with a headless Chromium, closed without masking a throw. */
async function withBrowser(chromium, run) {
  const browser = await chromium.launch({ headless: true });
  try {
    return await run(browser);
  } finally {
    await browser.close().catch(() => {});
  }
}

/** The pids this run started that are still alive. Each is then killed. */
export function survivors(pids = started) {
  const alive = [];
  for (const pid of pids) {
    try {
      process.kill(pid, 0);
      alive.push(pid);
      process.kill(pid, "SIGKILL");
    } catch {
      // Gone, as it should be.
    }
  }
  return alive;
}

export const PT_SLICES = 20;
export const MR_SLICES = 3;
const EDGE = 32;

function text(value) {
  const bytes = Buffer.from(value, "latin1");
  return bytes.length % 2 ? Buffer.concat([bytes, Buffer.from(" ")]) : bytes;
}

function uid(value) {
  const bytes = Buffer.from(value, "latin1");
  return bytes.length % 2 ? Buffer.concat([bytes, Buffer.from([0])]) : bytes;
}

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

/** The PT slope of slice `k`, exact in binary. */
export function ptSlope(k) {
  return 0.5 + 0.25 * (k % 4);
}

/** The stored value at column `x`, row `y` of slice `k`, times `scale`. */
export function storedAt(x, y, k, scale = 1) {
  const dx = x - 16;
  const dy = y - 16;
  if (dx * dx + dy * dy > 144) return 0;
  return scale * (10 + ((x + 2 * y + 3 * k) % 90));
}

/** `ocelli_pixel::series_sample`, from the design's item 6. */
export function seriesSample(images) {
  const sampled = Math.min(images, 16);
  if (sampled === 1) return [0];
  const out = [];
  for (let k = 0; k < sampled; k += 1) out.push(Math.floor((k * (images - 1)) / (sampled - 1)));
  return out;
}

/** The nearest-rank window of the pooled modality values, before any margin. */
export function expectedWindow(slices, slopeOf, scale) {
  const values = [];
  for (const k of seriesSample(slices)) {
    const slope = Math.fround(slopeOf(k));
    for (let y = 0; y < EDGE; y += 1) {
      for (let x = 0; x < EDGE; x += 1) {
        const stored = storedAt(x, y, k, scale);
        if (stored === 0) continue;
        values.push(Math.fround(stored * slope));
      }
    }
  }
  values.sort((a, b) => a - b);
  const n = values.length;
  const low = values[Math.ceil(n / 100) - 1];
  const high = values[Math.ceil((99 * n) / 100) - 1];
  return { center: low + (high - low) / 2, width: high - low };
}

/** PS3.3 C.11.2.1.3.2 LINEAR_EXACT, then `floor(y + 0.5)`. */
export function exactGrey(x, center, width) {
  if (x <= center - width / 2) return 0;
  if (x > center + width / 2) return 255;
  return Math.floor(((x - center) / width + 0.5) * 255 + 0.5);
}

function slice({ sop, series, number, instance, modality, slope, pixels, window, edge = EDGE }) {
  const sopClass = "1.2.840.10008.5.1.4.1.1.128";
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(sopClass)),
    shortEl(0x0002, 0x0003, "UI", uid(sop)),
    shortEl(0x0002, 0x0010, "UI", uid("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.227")),
  ]);
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    shortEl(0x0008, 0x0016, "UI", uid(sopClass)),
    shortEl(0x0008, 0x0018, "UI", uid(sop)),
    shortEl(0x0008, 0x0060, "CS", text(modality)),
    shortEl(0x0020, 0x000e, "UI", uid(series)),
    shortEl(0x0020, 0x0011, "IS", text(String(number))),
    shortEl(0x0020, 0x0013, "IS", text(String(instance))),
    shortEl(0x0028, 0x0002, "US", u16(1)),
    shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2")),
    shortEl(0x0028, 0x0010, "US", u16(edge)),
    shortEl(0x0028, 0x0011, "US", u16(edge)),
    shortEl(0x0028, 0x0100, "US", u16(16)),
    shortEl(0x0028, 0x0101, "US", u16(16)),
    shortEl(0x0028, 0x0102, "US", u16(15)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
    ...(window ? [shortEl(0x0028, 0x1050, "DS", text(window[0])), shortEl(0x0028, 0x1051, "DS", text(window[1]))] : []),
    shortEl(0x0028, 0x1052, "DS", text("0")),
    shortEl(0x0028, 0x1053, "DS", text(String(slope))),
    longEl(0x7fe0, 0x0010, "OW", pixels),
  ]);
}

function pixelsOf(k, scale) {
  const bytes = Buffer.alloc(EDGE * EDGE * 2);
  for (let y = 0; y < EDGE; y += 1) {
    for (let x = 0; x < EDGE; x += 1) bytes.writeUInt16LE(storedAt(x, y, k, scale), (y * EDGE + x) * 2);
  }
  return bytes;
}

function writeFolder(folder) {
  for (let k = 0; k < PT_SLICES; k += 1) {
    writeFileSync(join(folder, `pt-${String(k).padStart(2, "0")}.dcm`), slice({
      sop: `2.25.2271${k}`,
      series: "2.25.22701",
      number: 1,
      instance: k + 1,
      modality: "PT",
      slope: ptSlope(k),
      pixels: pixelsOf(k, 1),
    }));
  }
  for (let k = 0; k < MR_SLICES; k += 1) {
    writeFileSync(join(folder, `mr-${k}.dcm`), slice({
      sop: `2.25.2272${k}`,
      series: "2.25.22702",
      number: 2,
      instance: k + 1,
      modality: "MR",
      slope: 1,
      pixels: pixelsOf(k, 3),
    }));
  }
  writeFileSync(join(folder, "ct-0.dcm"), slice({
    sop: "2.25.22730",
    series: "2.25.22703",
    number: 3,
    instance: 1,
    modality: "CT",
    slope: 1,
    pixels: pixelsOf(0, 1),
    window: ["40", "400"],
  }));
}

// Review pass 16, D1 and D2. Two no-window series of 20 slices, A shown at
// open and B shown later, for a restart and for files F-224 marks changed.
// `series_sample(20)` takes 0 to 3, 5 to 8, 10 to 13, 15 to 17 and 19, so
// index 4 is outside the sample and index 5 inside it.
export const PAIR_SLICES = 20;
export const OUTSIDE = 4;
export const INSIDE = 5;

// The sentence a changed file's tile or viewport reads, page.html's own.
const FILE_CHANGED = "This file changed or was removed on disk after the folder was opened. Open the folder again to see it.";

function writePair(folder) {
  for (const [series, number] of [["2.25.22711", 1], ["2.25.22712", 2]]) {
    for (let k = 0; k < PAIR_SLICES; k += 1) {
      writeFileSync(join(folder, `s${number}-${String(k).padStart(2, "0")}.dcm`), slice({
        sop: `${series}.${k}`,
        series,
        number,
        instance: k + 1,
        modality: "PT",
        slope: ptSlope(k),
        pixels: pixelsOf(k, number),
      }));
    }
  }
}

// D1 under F-216's budget. 40 slices of 256 by 256, 128 KiB each, more than
// a 4 MiB cache holds, so files posted at open are evicted before the
// series window is asked for.
export const BIG_SLICES = 40;
const BIG_EDGE = 256;

function writeBig(folder) {
  for (let k = 0; k < BIG_SLICES; k += 1) {
    const bytes = Buffer.alloc(BIG_EDGE * BIG_EDGE * 2);
    for (let at = 0; at < BIG_EDGE * BIG_EDGE; at += 1) {
      const x = at % BIG_EDGE;
      const y = Math.floor(at / BIG_EDGE);
      bytes.writeUInt16LE(at % 7 === 0 ? 0 : 10 + ((x + 2 * y + 3 * k) % 90), at * 2);
    }
    writeFileSync(join(folder, `big-${String(k).padStart(2, "0")}.dcm`), slice({
      sop: `2.25.22721.${k}`,
      series: "2.25.22721",
      number: 1,
      instance: k + 1,
      modality: "PT",
      slope: ptSlope(k),
      pixels: bytes,
      edge: BIG_EDGE,
    }));
  }
}

/** The first `count` slices of the outlined cell, stepping with ArrowDown. */
async function slicesOf(page, count) {
  await drawn(page);
  await settle(page, { suffix: "  Auto window" });
  const seen = [await sample(page)];
  for (let k = 1; k < count; k += 1) {
    await page.keyboard.press("ArrowDown");
    await drawn(page);
    await settle(page, { suffix: "  Auto window" });
    seen.push(await sample(page));
  }
  return seen;
}

/**
 * Wait until the active cell has drawn the slice it is on, or shows a fault.
 * Until then the corner names the window of the frame still on screen, by
 * design, so after a series change the previous series' window is a
 * correct label for that frame and `settle` alone would accept it.
 */
async function drawn(page) {
  await page.waitForFunction(() => {
    const vp = activeViewport();
    if (!vp) return false;
    if (vp.dom.fault && !vp.dom.fault.hidden) return true;
    return Boolean(vp.paintedImage && vp.paintedImage === currentImage(vp));
  }, undefined, { timeout: 8000 }).catch(() => {});
}

function watchReplies(page) {
  const replies = [];
  page.on("response", async (response) => {
    if (new URL(response.url()).pathname !== "/series-window") return;
    replies.push({ status: response.status(), body: response.status() === 200 ? await response.json().catch(() => null) : null });
  });
  return replies;
}

/** Series A drawn, the process restarted on the same port, then series B. */
export function observeRestart(binary, chromium, folder) {
  return withViewer(binary, {}, (holder) => withBrowser(chromium, async (browser) => {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const replies = watchReplies(page);
    await page.goto(holder.server.url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settle(page, { suffix: "  Auto window" });
    const port = holder.server.port;
    await stopViewer(holder.server.child);
    holder.server = await track(binary, { OCELLI_PORT: String(port) });
    await page.keyboard.press("s");
    await page.locator("#series-list button", { hasText: "#2" }).click();
    const slices = await slicesOf(page, 4);
    return { slices, replies };
  }));
}

/** A 4 MiB cache that evicts the files posted at open. */
export function observeEvicted(binary, chromium, folder) {
  return withViewer(binary, { OCELLI_CACHE_MIB: "4" }, (holder) => withBrowser(chromium, async (browser) => {
    const server = holder.server;
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const replies = watchReplies(page);
    await page.goto(server.url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("1 series."));
    const slices = await slicesOf(page, 4);
    return { slices, replies };
  }));
}

/**
 * S1, the stopping rule. The 40-file series under a 1 MiB cache, which
 * cannot hold its 16 sampled files. Every `/series-window` reply is counted
 * for 6 s after the first slice settles.
 */
export function observeStarved(binary, chromium, folder, named) {
  return withViewer(binary, { OCELLI_CACHE_MIB: "1" }, (holder) => withBrowser(chromium, async (browser) => {
    const server = holder.server;
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const replies = watchReplies(page);
    if (named) {
      const { observeAcceptedAutoPreview } = await import("./auto-window-native-preview.mjs");
      await page.addInitScript(observeAcceptedAutoPreview);
    }
    await page.goto(server.url);
    const receipt = named && await named.observer.begin("fallback", page, server.url);
    let action;
    if (receipt) action = await named.api.chooseObservedFolder(page, folder, server.url);
    else await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("1 series."));
    await settle(page, { suffix: "  Auto window, this image" });
    await page.waitForTimeout(6000);
    const observation = { first: await sample(page), replies: replies.length };
    if (receipt) {
      const frame = await named.api.captureAutoFrame(page, receipt.replies, "fallback");
      await receipt.finish(action, { ...frame, observation, cacheMiB: 1,
        failedSeriesWindows: replies.filter(reply => reply.status !== 200).length });
    }
    return observation;
  }));
}

export function starvedProblems(seen) {
  const problems = [];
  if (seen.replies > 17) problems.push(`under a 1 MiB cache the page sent ${seen.replies} series window requests, more than the 17 its stopping rule allows`);
  if (!seen.first.line.endsWith("  Auto window, this image")) problems.push(`under a 1 MiB cache slice 1 reads ${JSON.stringify(seen.first.line)}, wanted its own window`);
  return problems;
}

/** Series B's files at `OUTSIDE` and `INSIDE` changed on disk, then B shown. */
export function observeChanged(binary, chromium, folder) {
  return withViewer(binary, {}, (holder) => withBrowser(chromium, async (browser) => {
    const server = holder.server;
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const replies = watchReplies(page);
    await page.goto(server.url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settle(page, { suffix: "  Auto window" });
    const later = new Date(Date.now() + 5000);
    for (const k of [OUTSIDE, INSIDE]) utimesSync(join(folder, `s2-${String(k).padStart(2, "0")}.dcm`), later, later);
    // F-224's probe over series B, as a selection would run it, before B is shown.
    const marked = await page.evaluate(async () => {
      const series = Array.from(seriesByKey.values()).find((row) => row.number === "2");
      await probeFiles(seriesFiles(series), currentGeneration);
      return series.images.filter((image) => changedFiles.has(image.file)).length;
    });
    const before = replies.length;
    await page.keyboard.press("s");
    await page.locator("#series-list button", { hasText: "#2" }).click();
    const slices = await slicesOf(page, 4);
    return { marked, slices, replies: replies.slice(before) };
  }));
}

/** Every observed slice reads one series window with Auto window. */
function oneWindow(name, slices) {
  const first = slices[0] ? slices[0].line : "";
  if (!first.endsWith("  Auto window")) return [`${name}: slice 1 reads ${JSON.stringify(first)}, not a series window`];
  const other = slices.find((got) => got.line !== first);
  return other ? [`${name}: a slice reads ${JSON.stringify(other.line)} beside ${JSON.stringify(first)}`] : [];
}

/** The `WW w  WL c` numbers a text carries, or null when it carries none. */
function labelNumbers(line) {
  const match = /^WW (\S+) {2}WL (\S+)$/.exec(line);
  return match ? { width: match[1], center: match[2] } : null;
}

/** The label problems for one WW/WL line read from the page. The page prints
 * the process's float32 pool text, so the numbers are compared to `pool` with
 * `within` at the file's 0.01 and the rest structurally: the `Image N  `
 * prefix a tile label carries, the `  Auto window` suffix, and never the
 * refusal's `this image`. */
function labelProblems(name, line, pool, prefix = "") {
  const suffix = "  Auto window";
  if (line.includes("this image")) {
    return [`${name} reads ${JSON.stringify(line)}, which names this image`];
  }
  if (!line.endsWith(suffix)) return [`${name} reads ${JSON.stringify(line)}, not a series window`];
  if (!line.startsWith(prefix + "WW ")) {
    return [`${name} reads ${JSON.stringify(line)}, wanted the prefix ${JSON.stringify(prefix)}`];
  }
  const numbers = labelNumbers(line.slice(prefix.length, line.length - suffix.length));
  if (!numbers || !within(numbers.width, pool.width) || !within(numbers.center, pool.center)) {
    return [`${name} reads ${JSON.stringify(line)}, wanted WW to 0.01 of ${pool.width} and WL to 0.01 of ${pool.center}`];
  }
  return [];
}

export function restartProblems(seen) {
  return oneWindow("after a restart", seen.slices);
}

export function evictedProblems(seen) {
  const problems = oneWindow("under a 4 MiB cache", seen.slices);
  // Review pass 18 S2. One 410 naming the files evicted at open, then 200.
  // A round that evicts sampled files of its own makes a second 410.
  const statuses = seen.replies.map((reply) => reply.status).join(", ");
  if (statuses !== "410, 200") problems.push(`under a 4 MiB cache the series window replies were ${statuses}, wanted 410, 200`);
  return problems;
}

export function changedProblems(seen) {
  const problems = [];
  if (seen.marked !== 2) problems.push(`the probe marked ${seen.marked} files of series B, wanted 2`);
  problems.push(...oneWindow("with two changed files", seen.slices));
  const done = seen.replies.find((reply) => reply.status === 200);
  if (!done || !done.body || done.body.sampled !== 16 || done.body.skipped !== 1) {
    problems.push(`with two changed files the series window reply was ${JSON.stringify(done)}, wanted sampled 16 and skipped 1`);
  }
  return problems;
}

// F-275. The pool golds come from the pair fixture's own formula at run
// time, never from the product. Pool A is all 16 sampled slices of series 2
// at stored scale 2, pool B the same minus index 5, pool C with index 5
// rewritten to stored scale 8. A and B are numerically equal for this
// fixture, which is why the discard rows discriminate on the request
// sequence and the skipped fields, and C differs, which is what makes the
// reopen observable.
function poolOf(sampled, scaleOf) {
  const values = [];
  for (const k of sampled) {
    const slope = Math.fround(ptSlope(k));
    for (let y = 0; y < EDGE; y += 1) {
      for (let x = 0; x < EDGE; x += 1) {
        const stored = storedAt(x, y, k, scaleOf(k));
        if (stored === 0) continue;
        values.push(Math.fround(stored * slope));
      }
    }
  }
  values.sort((a, b) => a - b);
  const n = values.length;
  const low = values[Math.ceil(n / 100) - 1];
  const high = values[Math.ceil((99 * n) / 100) - 1];
  return { center: low + (high - low) / 2, width: high - low };
}

function poolA() {
  return poolOf(seriesSample(PAIR_SLICES), () => 2);
}

function poolC() {
  return poolOf(seriesSample(PAIR_SLICES), (k) => (k === INSIDE ? 8 : 2));
}

// AC12's fresh pool. The same 16 sampled slices as pool A minus index 5, the
// file the microtask marks changed. The design's own formula puts pool B at
// centre 128.5 and width 233 over 6615 values, numerically equal to pool A,
// because removing slice 5 moves neither nearest rank, which is why this
// case discriminates on the request sequence, the skipped fields and the
// committed entry's own fields rather than on the window numbers alone.
function poolB() {
  return poolOf(seriesSample(PAIR_SLICES).filter((k) => k !== INSIDE), () => 2);
}

/** Rewrite pair series 2's slice `k` with `pixelsOf(k, scale)` under the
 * same SOP, series and instance, and move its modification time. */
function rewriteSlice(folder, k, scale) {
  const path = join(folder, `s2-${String(k).padStart(2, "0")}.dcm`);
  writeFileSync(path, slice({
    sop: `2.25.22712.${k}`,
    series: "2.25.22712",
    number: 2,
    instance: k + 1,
    modality: "PT",
    slope: ptSlope(k),
    pixels: pixelsOf(k, scale),
  }));
  const later = new Date(Date.now() + 5000);
  utimesSync(path, later, later);
}

/** F-224's probe over pair series 2, as a selection would run it. */
async function probeSeries2(page) {
  return page.evaluate(async () => {
    const series = Array.from(seriesByKey.values()).find((row) => row.number === "2");
    await probeFiles(seriesFiles(series), currentGeneration);
    return series.images.filter((image) => changedFiles.has(image.file)).length;
  });
}

/** Wait until pair series 2's slice `k` file is marked changed on the page. */
async function waitMarked(page, k) {
  await page.waitForFunction((at) => {
    const series = Array.from(seriesByKey.values()).find((row) => row.number === "2");
    return series && changedFiles.has(series.images[at].file);
  }, k, { timeout: 8000 });
}

/** A POST /forget counter, shaped like counter. */
function forgetCounter(page) {
  const seen = { count: 0 };
  page.on("request", (request) => {
    if (request.method() === "POST" && new URL(request.url()).pathname === "/forget") seen.count += 1;
  });
  return seen;
}

/** The four tile labels and the grey at pixel (16, 16) of each 32 by 32 tile canvas. */
function tilesOf(page) {
  return page.$$eval(".cell.active .tiles .tile", (nodes) => nodes.map((node) => {
    const canvas = node.querySelector("canvas[data-tile]");
    return {
      label: (node.querySelector(".tile-label") || {}).textContent || "",
      grey: canvas && canvas.width === 32 ? canvas.getContext("2d").getImageData(16, 16, 1, 1).data[0] : null,
    };
  }));
}

/** Wait until the four tiles carry labels, every one ending with `suffix`. */
async function settleTiles(page, suffix, name) {
  const end = Date.now() + 8000;
  for (;;) {
    const labels = await page.$$eval(".cell.active .tile-label", (nodes) => nodes.map((node) => node.textContent || ""));
    if (labels.length === 4 && labels.every((label) => label.endsWith(suffix))) return labels;
    if (Date.now() > end) throw new Error(`${name} never settled to ${suffix}`);
    await page.waitForTimeout(50);
  }
}

/** Wait for the POST /forget reply, registered before the probe runs. */
function forgetReply(page) {
  return page.waitForResponse((response) => response.request().method() === "POST"
    && new URL(response.url()).pathname === "/forget", { timeout: 8000 });
}

/** AC1, AC5 and AC6. Series 2 is drawn and pooled in tile view with index 5
 * in tile 3, index 5 is rewritten and marked changed, the kept window, the
 * unchanged tiles and the window row are read, and then the same folder is
 * chosen again, which computes pool C of the rewritten folder. */
export function observeChangedAfterKeep(binary, chromium, folder, named) {
  return withViewer(binary, {}, (holder) => withBrowser(chromium, async (browser) => {
    const server = holder.server;
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const requests = counter(page);
    const replies = watchReplies(page);
    await page.goto(server.url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settle(page, { suffix: "  Auto window" });
    // AC1's navigation: series 2, Shift+G for the four tiles, then two
    // ArrowDown presses so the view index is 2 and the tiles hold indices
    // 2 to 5, putting index 5 in tile 3.
    await page.keyboard.press("s");
    await page.locator("#series-list button", { hasText: "#2" }).click();
    await settle(page, { suffix: "  Auto window" });
    await page.keyboard.press("Shift+G");
    await settleTiles(page, "  Auto window", "series 2's tiles");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowDown");
    // The previous tile paints can still carry the same window suffix while
    // the two scrolls commit. Observe the requested images before rewriting.
    await page.waitForFunction(() => {
      const labels = Array.from(document.querySelectorAll(".cell.active .tile-label"));
      return labels.length === 4 && labels.every((node, offset) => {
        const label = node.textContent || "";
        return label.startsWith(`Image ${offset + 3}  `) && label.endsWith("  Auto window");
      });
    }, undefined, { timeout: 8000 });
    const before = await tilesOf(page);
    rewriteSlice(folder, INSIDE, 8);
    const marked = await probeSeries2(page);
    const end = Date.now() + 8000;
    for (;;) {
      const labels = await page.$$eval(".cell.active .tile-label", (nodes) => nodes.map((node) => node.textContent || ""));
      if (labels.length === 4 && labels[3] === FILE_CHANGED
        && labels.slice(0, 3).every((label) => label.endsWith("  Auto window"))) break;
      if (Date.now() > end) throw new Error("tile 3 never showed the changed-file sentence");
      await page.waitForTimeout(50);
    }
    const after = await tilesOf(page);
    // AC1 leaves tile mode with a second Shift+G, never setLayout.
    await page.keyboard.press("Shift+G");
    await settle(page, { suffix: "  Auto window" });
    const single = await sample(page);
    // AC6. The Auto window row keeps the pooled numbers, not this image.
    const row = await page.evaluate(() => {
      for (const button of document.querySelectorAll("#window-list button")) {
        const label = button.querySelector(".window-label");
        if (label && label.textContent === "Auto window") {
          const numbers = button.querySelector(".window-numbers");
          return numbers ? numbers.textContent : "";
        }
      }
      return "";
    });
    const keptRequests = requests.count;
    // AC5. The same folder chosen again is a new open.
    const beforeReplies = replies.length;
    const beforeGeneration = named && await page.evaluate(() => currentGeneration);
    const receipt = named && await named.observer.begin("changed", page, server.url);
    let action;
    if (receipt) action = await named.api.chooseObservedFolder(page, folder, server.url);
    else await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settle(page, { suffix: "  Auto window" });
    await page.keyboard.press("s");
    await page.locator("#series-list button", { hasText: "#2" }).click();
    await settle(page, { suffix: "  Auto window" });
    const reopened = await sample(page);
    const observation = { marked, before, after, single, row, keptRequests, reopened,
      requests: requests.count, replies: replies.slice(beforeReplies) };
    if (receipt) await receipt.finish(action, {
      ...await named.api.captureAutoFrame(page, receipt.replies, "changed"), observation, beforeGeneration,
    });
    return observation;
  }));
}

export function afterKeepProblems(seen) {
  const problems = [];
  if (seen.marked !== 1) problems.push(`the probe marked ${seen.marked} file of series B, wanted 1`);
  if (seen.keptRequests !== 2) {
    problems.push(`after the change the open had made ${seen.keptRequests} series window requests, wanted 2, one a series`);
  }
  const a = poolA();
  // AC1. All four tiles read a pooled label before the rewrite, tile 4
  // included, which settleTiles has already required, and after it the
  // three unchanged tiles keep their labels and grey bytes while the
  // changed tile reads the changed-file sentence. The page prints the
  // process's float32 pool text, so the numbers are compared to 0.01 and
  // the rest of each label structurally.
  seen.before.forEach((tile, at) => {
    problems.push(...labelProblems(`tile ${at + 1}'s first label`, tile.label, a, "Image " + (at + 3) + "  "));
  });
  if (seen.after.length !== 4) problems.push(`the tiles read ${seen.after.length} labels, wanted 4`);
  seen.after.forEach((tile, at) => {
    if (at === 3) {
      if (tile.label !== FILE_CHANGED) problems.push(`tile 4 reads ${JSON.stringify(tile.label)}, wanted the changed-file sentence`);
      return;
    }
    problems.push(...labelProblems(`tile ${at + 1}'s kept label`, tile.label, a, "Image " + (at + 3) + "  "));
    const k = at + 2;
    const want = exactGrey(Math.fround(storedAt(16, 16, k, 2) * ptSlope(k)), a.center, a.width);
    if (tile.grey == null || Math.abs(tile.grey - want) > 1) {
      problems.push(`tile ${at + 1} draws grey ${tile.grey} at the disc centre, wanted ${want}`);
    }
    if (seen.before[at].grey !== tile.grey) {
      problems.push(`tile ${at + 1} drew ${seen.before[at].grey} before the change and ${tile.grey} after it`);
    }
  });
  if (seen.single.fault) problems.push(`the single view shows the fault ${JSON.stringify(seen.single.fault)}`);
  problems.push(...labelProblems("the single view's label", seen.single.line, a));
  // AC6. The Auto window row keeps the pooled text.
  const row = labelNumbers(seen.row);
  if (!row || !within(row.width, a.width) || !within(row.center, a.center)) {
    problems.push(`the Auto window row reads ${JSON.stringify(seen.row)}, wanted WW to 0.01 of ${a.width} and WL to 0.01 of ${a.center}`);
  }
  // AC5. The reopen asks once for the new open and draws pool C, the pool
  // of the rewritten folder computed by the case's own formula.
  const statuses = seen.replies.map((reply) => reply.status).join(", ");
  if (statuses !== "200, 200") problems.push(`the reopen made the series window replies ${statuses}, wanted 200, 200`);
  if (seen.requests !== 4) problems.push(`two opens made ${seen.requests} series window requests, wanted 4, one a series each`);
  const c = poolC();
  if (seen.reopened.fault) problems.push(`the reopened view shows the fault ${JSON.stringify(seen.reopened.fault)}`);
  problems.push(...labelProblems("the reopened series' label", seen.reopened.line, c));
  const want = exactGrey(Math.fround(storedAt(16, 16, 0, 2) * ptSlope(0)), c.center, c.width);
  if (seen.reopened.grey == null || Math.abs(seen.reopened.grey - want) > 1) {
    problems.push(`the reopened series draws grey ${seen.reopened.grey} at the disc centre, wanted ${want}`);
  }
  return problems;
}

/** AC2. Only index 4, outside the sample, is changed before series 2 is
 * first shown, and the pool is computed from all 16 sampled files. */
export function observeChangedOutside(binary, chromium, folder) {
  return withViewer(binary, {}, (holder) => withBrowser(chromium, async (browser) => {
    const server = holder.server;
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const replies = watchReplies(page);
    await page.goto(server.url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settle(page, { suffix: "  Auto window" });
    const later = new Date(Date.now() + 5000);
    utimesSync(join(folder, `s2-${String(OUTSIDE).padStart(2, "0")}.dcm`), later, later);
    const marked = await probeSeries2(page);
    const before = replies.length;
    await page.keyboard.press("s");
    await page.locator("#series-list button", { hasText: "#2" }).click();
    const slices = await slicesOf(page, 4);
    return { marked, slices, replies: replies.slice(before) };
  }));
}

export function changedOutsideProblems(seen) {
  const problems = [];
  if (seen.marked !== 1) problems.push(`the probe marked ${seen.marked} file of series B, wanted 1`);
  problems.push(...oneWindow("with one changed file outside the sample", seen.slices));
  const statuses = seen.replies.map((reply) => reply.status).join(", ");
  if (statuses !== "200") {
    problems.push(`with one changed file outside the sample the series window replies were ${statuses}, wanted one 200`);
    return problems;
  }
  const done = seen.replies[0];
  if (!done.body || done.body.sampled !== 16 || done.body.skipped !== 0) {
    problems.push(`the series window reply was ${JSON.stringify(done.body)}, wanted sampled 16 and skipped 0`);
  }
  const a = poolA();
  if (done.body && (!within(done.body.center, a.center) || !within(done.body.width, a.width))) {
    problems.push(`the pool was ${JSON.stringify(done.body)}, wanted centre ${a.center} and width ${a.width}`);
  }
  return problems;
}

/** AC3. Series 2's request is held before the series is first shown, index
 * 5's time is moved and the probe marks it, the forget is waited for, and
 * only then is the request released into a process that no longer holds
 * the id, which answers 410 and then 200 with skipped 1. */
export function observeChangedHeldRequest(binary, chromium, folder) {
  return withViewer(binary, {}, (holder) => withBrowser(chromium, async (browser) => {
    const server = holder.server;
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const requests = counter(page);
    const replies = watchReplies(page);
    const forgets = forgetCounter(page);
    await page.goto(server.url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settle(page, { suffix: "  Auto window" });
    // Installed before the click, so the open's own series 1 request has
    // passed and series 2's is the one held. Later requests, the 410
    // round's re-ask among them, pass through.
    let heldRequest = null;
    await page.route("**/series-window", (route) => {
      if (heldRequest) {
        route.continue();
        return;
      }
      heldRequest = route;
    });
    // The watcher already holds the open's own series 1 reply, so the slice
    // starts here and carries only series 2's replies.
    const before = replies.length;
    await page.keyboard.press("s");
    await page.locator("#series-list button", { hasText: "#2" }).click();
    const deadline = Date.now() + 5000;
    while (!heldRequest) {
      if (Date.now() > deadline) throw new Error("series 2's series-window request was never held");
      await page.waitForTimeout(50);
    }
    const later = new Date(Date.now() + 5000);
    utimesSync(join(folder, `s2-${String(INSIDE).padStart(2, "0")}.dcm`), later, later);
    const forget = forgetReply(page);
    await probeSeries2(page);
    await waitMarked(page, INSIDE);
    await forget;
    await heldRequest.continue();
    await drawn(page);
    await settle(page, { suffix: "  Auto window" });
    const first = await sample(page);
    // Index 5's own view reads the changed-file sentence.
    for (let k = 0; k < INSIDE; k += 1) await page.keyboard.press("ArrowDown");
    const end = Date.now() + 8000;
    let changedCell = null;
    for (;;) {
      changedCell = await sample(page);
      if (changedCell.fault) break;
      if (Date.now() > end) throw new Error("index 5 never showed the changed-file sentence");
      await page.waitForTimeout(50);
    }
    await page.waitForTimeout(500);
    // The timer stays as the bound, and the job's end is observed in the
    // page before the counters are read, so the negative below rests on it.
    const jobs = await jobsEnded(page);
    return { first, changedCell, jobs, forgets: forgets.count, requests: requests.count, replies: replies.slice(before) };
  }));
}

export function changedHeldRequestProblems(seen) {
  const problems = [];
  const statuses = seen.replies.map((reply) => reply.status).join(", ");
  if (statuses !== "410, 200") {
    problems.push(`the held request drew the replies ${statuses}, wanted 410, 200`);
    return problems;
  }
  const done = seen.replies[1];
  if (!done.body || done.body.sampled !== 16 || done.body.skipped !== 1) {
    problems.push(`the reply after the 410 was ${JSON.stringify(done.body)}, wanted sampled 16 and skipped 1`);
  }
  const a = poolA();
  if (seen.first.fault) problems.push(`slice 1 shows the fault ${JSON.stringify(seen.first.fault)}`);
  problems.push(...labelProblems("slice 1's label", seen.first.line, a));
  if (seen.changedCell.fault !== FILE_CHANGED) {
    problems.push(`index 5 reads the fault ${JSON.stringify(seen.changedCell.fault)}, wanted the changed-file sentence`);
  }
  if (seen.forgets !== 1) problems.push(`the change made ${seen.forgets} forgets, wanted 1`);
  if (!seen.jobs || seen.jobs.jobs !== 0 || !seen.jobs.activeJobEnded) {
    problems.push(`the page read ${JSON.stringify(seen.jobs)}, wanted no running series window job and the active series' job ended`);
  }
  if (seen.requests !== 3) {
    problems.push(`the open made ${seen.requests} series window requests, wanted 3, the held one, the 410 round's re-ask and no third`);
  }
  return problems;
}

/** AC4. The reply is computed from pre-change bytes and lands after the
 * refusal. The interceptor fetches series 2's reply while every id is
 * present, the file is marked changed and its id forgotten, and the held
 * 200 with skipped 0 is fulfilled only then, so the page must discard it
 * and ask again without the file. No pixels are rewritten, so the case
 * isolates the landing order. */
export function observeChangedDiscard(binary, chromium, folder) {
  return withViewer(binary, {}, (holder) => withBrowser(chromium, async (browser) => {
    const server = holder.server;
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const requests = counter(page);
    const replies = watchReplies(page);
    const forgets = forgetCounter(page);
    await page.goto(server.url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settle(page, { suffix: "  Auto window" });
    let holding = null;
    await page.route("**/series-window", async (route) => {
      if (holding) {
        await route.continue();
        return;
      }
      holding = route;
      const response = await route.fetch();
      holding = { route, response };
    });
    // The watcher already holds the open's own series 1 reply, so the slice
    // starts here and carries only series 2's replies.
    const before = replies.length;
    await page.keyboard.press("s");
    await page.locator("#series-list button", { hasText: "#2" }).click();
    const deadline = Date.now() + 8000;
    for (;;) {
      if (holding && holding.response) break;
      if (Date.now() > deadline) throw new Error("series 2's pre-change reply was never fetched");
      await page.waitForTimeout(50);
    }
    const later = new Date(Date.now() + 5000);
    utimesSync(join(folder, `s2-${String(INSIDE).padStart(2, "0")}.dcm`), later, later);
    const forget = forgetReply(page);
    await probeSeries2(page);
    await waitMarked(page, INSIDE);
    await forget;
    await holding.route.fulfill({ response: holding.response });
    await drawn(page);
    await settle(page, { suffix: "  Auto window" });
    const first = await sample(page);
    await page.waitForTimeout(500);
    const jobs = await jobsEnded(page);
    return { first, jobs, forgets: forgets.count, requests: requests.count, replies: replies.slice(before) };
  }));
}

export function changedDiscardProblems(seen) {
  const problems = [];
  const statuses = seen.replies.map((reply) => reply.status).join(", ");
  if (statuses !== "200, 200") {
    problems.push(`the recorded replies were ${statuses}, wanted two 200s, the stale one and the re-ask's`);
    return problems;
  }
  const skipped = seen.replies.map((reply) => (reply.body ? reply.body.skipped : null)).join(" then ");
  if (skipped !== "0 then 1") {
    problems.push(`the recorded replies skipped ${skipped}, wanted 0 then 1`);
  }
  // No pixels were rewritten, so the case's own pool gold is pool A.
  const a = poolA();
  if (seen.first.fault) problems.push(`slice 1 shows the fault ${JSON.stringify(seen.first.fault)}`);
  problems.push(...labelProblems("slice 1's label", seen.first.line, a));
  if (seen.forgets !== 1) problems.push(`the change made ${seen.forgets} forgets, wanted 1`);
  if (!seen.jobs || seen.jobs.jobs !== 0 || !seen.jobs.activeJobEnded) {
    problems.push(`the page read ${JSON.stringify(seen.jobs)}, wanted no running series window job and the active series' job ended`);
  }
  if (seen.requests !== 3) {
    problems.push(`the open made ${seen.requests} series window requests, wanted 3, the held one, the discard's re-ask and no third`);
  }
  return problems;
}

/** AC7. AC1's navigation with index 5 in tile 3, series 2's pool set and
 * the file posted, then markChanged twice through page.evaluate. */
export function observeChangedTwice(binary, chromium, folder) {
  return withViewer(binary, {}, (holder) => withBrowser(chromium, async (browser) => {
    const server = holder.server;
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const requests = counter(page);
    const forgets = forgetCounter(page);
    await page.goto(server.url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settle(page, { suffix: "  Auto window" });
    await page.keyboard.press("s");
    await page.locator("#series-list button", { hasText: "#2" }).click();
    await settle(page, { suffix: "  Auto window" });
    await page.keyboard.press("Shift+G");
    await settleTiles(page, "  Auto window", "series 2's tiles");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowDown");
    await settleTiles(page, "  Auto window", "the tiles at indices 2 to 5");
    const afterPool = requests.count;
    const marked = await page.evaluate((at) => {
      const series = Array.from(seriesByKey.values()).find((row) => row.number === "2");
      const file = series.images[at].file;
      markChanged(file);
      markChanged(file);
      return changedFiles.has(file);
    }, INSIDE);
    await page.waitForTimeout(500);
    const jobs = await jobsEnded(page);
    return { marked, jobs, forgets: forgets.count, newRequests: requests.count - afterPool };
  }));
}

export function changedTwiceProblems(seen) {
  const problems = [];
  if (!seen.marked) problems.push("the doubled markChanged did not mark the file");
  if (!seen.jobs || seen.jobs.jobs !== 0 || !seen.jobs.activeJobEnded) {
    problems.push(`the page read ${JSON.stringify(seen.jobs)}, wanted no running series window job and the active series' job ended`);
  }
  if (seen.forgets !== 1) problems.push(`two markChanged calls made ${seen.forgets} forgets, wanted 1`);
  if (seen.newRequests !== 0) problems.push(`two markChanged calls made ${seen.newRequests} new series window requests, wanted 0`);
  return problems;
}

/** AC12. The seam the repair guards, driven from inside the page rather than
 * through the network. askSeriesWindow is wrapped so that, in the window
 * between its resolving with a reply's submitted files and the job's
 * synchronous recheck before seriesWindows.set, a queued microtask marks one
 * submitted file changed through the page's own markChanged. The wrapper is
 * installed before series 2 is first shown, so its first job runs through it.
 * The page's one classic script puts its top-level function declarations on
 * the global object, and ensureSeriesWindow calls askSeriesWindow as a bare
 * identifier at its two call sites, so the assignment through `window`
 * replaces the reference the job resolves. The stale reply, computed from
 * bytes the process still held, must be refused at the recheck, exactly one
 * bounded re-ask must exclude the refused file, and the fresh pool must be
 * what the map commits. The old page, which set the stale answer, makes one
 * request and commits skipped 0 with the refused file still carried. The
 * network-held cases above stay separate race controls, this one adds none. */
export function observeChangedMicrotask(binary, chromium, folder) {
  return withViewer(binary, {}, (holder) => withBrowser(chromium, async (browser) => {
    const server = holder.server;
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const requests = counter(page);
    const replies = watchReplies(page);
    const forgets = forgetCounter(page);
    await page.goto(server.url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settle(page, { suffix: "  Auto window" });
    // Installed after series 1 has settled and before series 2 is first
    // shown, so series 1's job is done and series 2's first ask is the first
    // wrapped call. The microtask records whether the map holds an entry at
    // the moment it runs, which the consuming callback's commit cannot yet.
    await page.evaluate((inside) => {
      window.__ac12 = { calls: [], jobs: [], committedAtMark: null, marked: false };
      const original = window.askSeriesWindow;
      window.askSeriesWindow = async (series) => {
        const entry = await original(series);
        if (!entry || !entry.files) return entry;
        // Stash the job promise the map still holds for the series, which
        // the job's finally has not removed yet, so each resolution records
        // which shared job the caller was inside.
        window.__ac12.jobs.push(seriesWindowJobs.get(series.key));
        window.__ac12.calls.push({ committedBefore: seriesWindows.has(series.key) });
        if (window.__ac12.calls.length !== 1) return entry;
        const target = Array.from(seriesByKey.values()).find((row) => row.number === "2");
        const file = target && target.images[inside] ? target.images[inside].file : null;
        if (!file || !entry.files.includes(file)) return entry;
        queueMicrotask(() => {
          markChanged(file);
          window.__ac12.marked = changedFiles.has(file);
          window.__ac12.committedAtMark = seriesWindows.has(series.key);
        });
        return entry;
      };
    }, INSIDE);
    const forget = forgetReply(page);
    const before = replies.length;
    await page.keyboard.press("s");
    await page.locator("#series-list button", { hasText: "#2" }).click();
    await drawn(page);
    await settle(page, { suffix: "  Auto window" });
    await forget;
    const first = await sample(page);
    // The actual map commit. A stale answer committed here reads skipped 0
    // and still carries the refused file among its submitted files.
    const committed = await page.evaluate((inside) => {
      const series = Array.from(seriesByKey.values()).find((row) => row.number === "2");
      const file = series.images[inside].file;
      const entry = seriesWindows.get(series.key);
      return entry ? {
        center: entry.center,
        width: entry.width,
        sampled: entry.sampled,
        skipped: entry.skipped,
        carriesChangedFile: entry.files.includes(file),
      } : null;
    }, INSIDE);
    const afterPool = requests.count;
    const markedAgain = await page.evaluate((inside) => {
      const series = Array.from(seriesByKey.values()).find((row) => row.number === "2");
      const file = series.images[inside].file;
      markChanged(file);
      return changedFiles.has(file);
    }, INSIDE);
    await page.waitForTimeout(500);
    const jobs = await jobsEnded(page);
    return {
      first,
      committed,
      calls: await page.evaluate(() => window.__ac12.calls),
      // Both resolutions naming one promise is the plan's same-shared-job
      // requirement, read in the page so the promises never cross to Node.
      askJobs: await page.evaluate(() => ({
        seen: window.__ac12.jobs.length,
        same: window.__ac12.jobs.length === 2 && window.__ac12.jobs[0] === window.__ac12.jobs[1],
      })),
      jobs,
      marked: await page.evaluate(() => window.__ac12.marked === true),
      committedAtMark: await page.evaluate(() => window.__ac12.committedAtMark === true),
      markedAgain,
      forgets: forgets.count,
      newRequests: requests.count - afterPool,
      replies: replies.slice(before),
    };
  }));
}

export function changedMicrotaskProblems(seen) {
  const problems = [];
  if (seen.calls.length !== 2) {
    problems.push(`the wrapped askSeriesWindow resolved ${seen.calls.length} times, wanted 2, the stale reply and the re-ask`);
  }
  // The plan's Scope puts the re-ask within the same shared job. A two-job
  // implementation, which returns from the job without setting or refusing
  // and lets the next draw open a fresh job, resolves the wrapper twice
  // through two different promises and fails this.
  if (seen.calls.length === 2 && !seen.askJobs.same) {
    problems.push(`the two askSeriesWindow resolutions recorded ${JSON.stringify(seen.askJobs)}, wanted both inside one shared job promise`);
  }
  if (seen.calls.length > 0 && seen.calls[0].committedBefore) {
    problems.push("series 2 was already pooled when its first ask resolved, wanted no pooled window at the start");
  }
  if (seen.calls.length > 1 && seen.calls[1].committedBefore) {
    problems.push("the stale first reply was committed before the re-ask resolved, which is the stale answer");
  }
  if (!seen.marked) problems.push("the queued microtask did not mark index 5's file changed on the page");
  if (seen.committedAtMark) problems.push("a window was already committed when the microtask ran, before the consuming callback");
  const statuses = seen.replies.map((reply) => reply.status).join(", ");
  if (statuses !== "200, 200") {
    problems.push(`the replies were ${statuses}, wanted two 200s, the stale one and the re-ask's`);
    return problems;
  }
  const skipped = seen.replies.map((reply) => (reply.body ? reply.body.skipped : null)).join(" then ");
  if (skipped !== "0 then 1") {
    problems.push(`the replies skipped ${skipped}, wanted 0 then 1, the re-ask without the refused file`);
  }
  if (!seen.committed) {
    problems.push("no window was committed for series 2");
    return problems;
  }
  // The commit point itself. Pool B equals pool A numerically for this
  // fixture, so the committed entry's sampled and skipped fields and its
  // submitted files are the discriminators, not the window numbers alone.
  const b = poolB();
  if (!within(seen.committed.center, b.center) || !within(seen.committed.width, b.width)) {
    problems.push(`the committed window was ${JSON.stringify(seen.committed)}, wanted centre ${b.center} and width ${b.width}`);
  }
  if (seen.committed.sampled !== 16 || seen.committed.skipped !== 1) {
    problems.push(`the committed window is the ${JSON.stringify({ sampled: seen.committed.sampled, skipped: seen.committed.skipped })} reply, wanted the re-ask's sampled 16 and skipped 1, so the stale answer was committed`);
  }
  if (seen.committed.carriesChangedFile) {
    problems.push("the committed window still carries the refused file among its submitted files");
  }
  if (seen.first.fault) problems.push(`slice 1 shows the fault ${JSON.stringify(seen.first.fault)}`);
  problems.push(...labelProblems("slice 1's label", seen.first.line, b));
  const want = exactGrey(Math.fround(storedAt(16, 16, 0, 2) * ptSlope(0)), b.center, b.width);
  if (seen.first.grey == null || Math.abs(seen.first.grey - want) > 1) {
    problems.push(`slice 1 draws grey ${seen.first.grey} at the disc centre, wanted ${want}`);
  }
  if (seen.forgets !== 1) problems.push(`the change made ${seen.forgets} forgets, wanted 1`);
  if (!seen.markedAgain) problems.push("the second markChanged did not find the file marked");
  if (seen.newRequests !== 0) problems.push(`a second identical markChanged made ${seen.newRequests} new series window requests, wanted 0`);
  return problems;
}


/** The outlined cell's first corner line, its fault, and the grey at the disc centre. */
function sample(page, cell = ".cell.active") {
  return page.evaluate((selector) => {
    const node = document.querySelector(selector);
    const line = (node.querySelector(".overlay.br").textContent || "").split("\n")[0];
    const faultNode = node.querySelector(".fault");
    const fault = faultNode && !faultNode.hidden ? faultNode.textContent : "";
    const canvas = node.querySelector("canvas.view");
    let grey = null;
    if (canvas && canvas.width === 32) grey = canvas.getContext("2d").getImageData(16, 16, 1, 1).data[0];
    return { line, fault, grey };
  }, cell);
}

/** Wait until the cell's first corner line ends with `want.suffix` or starts with `want.prefix`. */
async function settle(page, want, cell = ".cell.active") {
  await page.waitForFunction(([selector, suffix, prefix]) => {
    const node = document.querySelector(selector);
    const line = (node.querySelector(".overlay.br").textContent || "").split("\n")[0];
    const fault = node.querySelector(".fault");
    const matched = suffix ? line.endsWith(suffix) : line.startsWith(prefix);
    return matched || (fault && !fault.hidden);
  }, [cell, want.suffix || "", want.prefix || ""], { timeout: 8000 }).catch(() => {});
  await page.waitForTimeout(150);
}

/** Wait, in the page, until every series window job has ended, then read
 * the observation out. The negative assertions of the changed-file cases
 * rest on this and not on the 500 ms timer alone, because size 0 says the
 * active series' job has ended and no further request can come from it,
 * which a slow machine cannot fake. */
async function jobsEnded(page) {
  await page.waitForFunction(() => {
    const series = seriesOf(activeViewport());
    return seriesWindowJobs.size === 0 && !(series && seriesWindowJobs.has(series.key));
  }, undefined, { timeout: 8000 });
  return page.evaluate(() => {
    const series = seriesOf(activeViewport());
    return { jobs: seriesWindowJobs.size, activeJobEnded: !series || !seriesWindowJobs.has(series.key) };
  });
}

function counter(page) {
  const seen = { count: 0 };
  page.on("request", (request) => {
    if (request.method() === "POST" && new URL(request.url()).pathname === "/series-window") seen.count += 1;
  });
  return seen;
}

async function dragWindow(page) {
  await page.keyboard.press("w");
  const box = await page.locator(".cell.active canvas.view").boundingBox();
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 30, y + 20, { steps: 4 });
  await page.mouse.move(x + 60, y + 40, { steps: 4 });
  await page.mouse.up();
}

/** One page: the PT series held in the window, an optional ArrowDown, then release and the row. */
export async function observeTilesBeforeSeriesWindow(url, chromium, folder, scroll = false, fail = false) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const held = [];
    let asked = 0;
    await page.route("**/series-window", (route) => {
      // A failed request never stores a window, so abort instead of holding.
      if (fail) {
        asked += 1;
        route.abort();
        return;
      }
      held.push(route);
    });
    await page.goto(url);
    await page.evaluate(() => {
      window.__labels = [];
      new MutationObserver(() => {
        for (const label of document.querySelectorAll(".cell .tiles .tile-label")) {
          const text = label.textContent || "";
          if (text) window.__labels.push(text);
        }
      }).observe(document.body, { subtree: true, characterData: true, childList: true });
    });
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("3 series."));
    // page.waitForFunction runs in the page and cannot see Node state, so poll here.
    if (!fail) {
      const heldDeadline = Date.now() + 5000;
      while (held.length < 1) {
        if (Date.now() > heldDeadline) throw new Error("series-window request was never held");
        await page.waitForTimeout(50);
      }
    }
    await page.keyboard.press("Shift+G");
    await page.waitForTimeout(1500);
    if (scroll) {
      // Exercise tile layout again while the series window request is still held.
      await page.keyboard.press("ArrowDown");
      await page.waitForTimeout(300);
    }
    if (fail) {
      // A refusal is not asked again for this open after the one in-job
      // retry (AC9, D5), so count every route call.
      await page.keyboard.press("ArrowDown");
      await page.waitForTimeout(400);
      await page.keyboard.press("ArrowDown");
      await page.waitForTimeout(400);
    }
    const tiles = () => page.$$eval(".cell.active .tiles .tile", (nodes) => nodes.map((node) => ({
      label: (node.querySelector(".tile-label") || {}).textContent || "",
    })));
    const during = await tiles();
    for (const route of held.splice(0)) await route.continue();
    const end = Date.now() + 8000;
    for (;;) {
      const labels = await page.$$eval(".cell.active .tile-label", (nodes) => nodes.map((node) => node.textContent || ""));
      if (labels.length === 4 && (fail ? labels.every((label) => label.includes("WW ")) : labels.every((label) => label.endsWith("  Auto window")))) break;
      if (Date.now() > end) {
        if (fail) break;
        throw new Error("tiles never settled to Auto window");
      }
      await page.waitForTimeout(50);
    }
    const after = await tiles();
    const log = await page.evaluate(() => window.__labels);
    return { during, after, log, fail, asked };
  } finally {
    await browser.close();
  }
}

export async function observeSeriesSwitchDuringWait(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const held = [];
    let open = false;
    await page.route("**/series-window", (route) => (open ? route.continue() : held.push(route)));
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("3 series."));
    const deadline = Date.now() + 5000;
    while (held.length < 1) {
      if (Date.now() > deadline) throw new Error("series-window request was never held");
      await page.waitForTimeout(50);
    }
    await page.keyboard.press("Shift+G");
    await page.waitForTimeout(800);
    await page.locator("#series-list button").filter({ hasText: "#2" }).click();
    await page.waitForTimeout(300);
    // The pump is still waiting on the PT request, so the MR request is sent
    // only once that wait ends. Continue the PT request, then read while the
    // MR request is held.
    await held[0].continue();
    const mrDeadline = Date.now() + 5000;
    while (held.length < 2) {
      if (Date.now() > mrDeadline) throw new Error("the MR series-window request was never held");
      await page.waitForTimeout(50);
    }
    await page.waitForTimeout(1200);
    const labels = () => page.$$eval(".cell.active .tile-label", (nodes) => nodes.map((node) => node.textContent || ""));
    const during = await labels();
    open = true;
    for (const route of held.slice(1)) await route.continue();
    const end = Date.now() + 8000;
    let after;
    for (;;) {
      // The MR series holds three images, so the fourth tile stays empty.
      after = (await labels()).filter((label) => label !== "");
      if (after.length > 0 && after.every((label) => label.endsWith("  Auto window"))) break;
      if (Date.now() > end) break;
      await page.waitForTimeout(50);
    }
    return { during, after, held: held.length };
  } finally {
    await browser.close();
  }
}

export function seriesSwitchDuringWaitProblems(seen) {
  const problems = [];
  if (seen.held < 2) {
    problems.push(`expected at least two held series-window requests but saw ${seen.held}`);
  }
  if (seen.during.some((label) => label.includes("WW "))) {
    problems.push(`MR tiles were painted before the MR series-window request was released: ${JSON.stringify(seen.during)}`);
  }
  if (seen.after.length === 0 || !seen.after.every((label) => label.endsWith("  Auto window"))) {
    problems.push(`the MR tiles did not settle to Auto window labels after the MR request: ${JSON.stringify(seen.after)}`);
  }
  return problems;
}

export function failedSeriesWindowTileProblems(seen) {
  // A failed series-window request leaves each image at its own window and never leaves tile mode blank.
  const problems = [];
  // AC9, D5. A rejected fetch is a transport failure, not a definite
  // answer: the job retries once inside itself and is then sticky, so the
  // abort arm asks exactly twice and never asks again after the refusal.
  if (seen.asked !== 2) {
    problems.push(`a failed request is a refusal for this open and was asked ${seen.asked} times instead of twice: one ask and the one in-job retry`);
  }
  if (seen.after.length !== 4 || !seen.after.every((tile) => (tile.label || "").includes("WW "))) {
    problems.push("a failed series-window request did not leave four tiles with WW labels");
  }
  return problems;
}

export function tilesBeforeSeriesWindowProblems(seen) {
  // F-227 never draws an image at two windows, and tile mode must wait for the series window too.
  const problems = [];
  if (!seen.during.every((tile) => tile.label === "")) {
    problems.push("tile mode painted before the series window was stored");
  }
  if (seen.after.length !== 4 || !seen.after.every((tile) => (tile.label || "").endsWith("  Auto window"))) {
    problems.push("tile labels did not all end with Auto window");
  }
  if (seen.log.some((label) => label.includes("this image"))) {
    problems.push("tile labels mentioned this image");
  }
  const windows = new Set(seen.log.map((label) => label.replace(/^Image \d+ {2}/, "").replace("  Auto window", "")).filter((label) => label.includes("WW ")));
  if (windows.size !== 1) problems.push(`tile labels showed ${windows.size} distinct WW/WL strings`);
  return problems;
}

/** One page: the PT series opened and read. */
export async function observeSeries(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const requests = counter(page);
    const replies = [];
    page.on("response", async (response) => {
      if (new URL(response.url()).pathname !== "/series-window") return;
      replies.push(await response.json().catch(() => null));
    });
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("3 series."));
    await settle(page, { suffix: "  Auto window" });
    const slices = [];
    slices.push(await sample(page));
    for (let k = 1; k < PT_SLICES; k += 1) {
      await page.keyboard.press("ArrowDown");
      await settle(page, { suffix: "  Auto window" });
      slices.push(await sample(page));
    }
    const afterScroll = requests.count;
    await dragWindow(page);
    await settle(page, { suffix: "  manual" });
    const dragged = await sample(page);
    await page.keyboard.press("Shift+R");
    await settle(page, { suffix: "  Auto window" });
    const reset = await sample(page);
    await dragWindow(page);
    await settle(page, { suffix: "  manual" });
    await page.keyboard.press("1");
    await settle(page, { suffix: "  Auto window" });
    const row = await sample(page);
    const rowLabel = await page.evaluate(() => {
      const active = document.querySelector("#window-list button.active .window-label");
      return active ? active.textContent : "";
    });
    const beforeOthers = requests.count;
    await page.keyboard.press("s");
    await page.locator("#series-list button", { hasText: "#2" }).click();
    await settle(page, { suffix: "  Auto window" });
    const mr = await sample(page);
    await page.locator("#series-list button", { hasText: "#3" }).click();
    await settle(page, { prefix: "WW 400  WL 40" });
    const ct = await sample(page);
    await page.locator("#series-list button", { hasText: "#1" }).click();
    await settle(page, { suffix: "  Auto window" });
    const back = await sample(page);
    return { slices, afterScroll, dragged, reset, row, rowLabel, beforeOthers, mr, ct, back, total: requests.count, replies };
  } finally {
    await browser.close();
  }
}

/** A refused `/series-window`: the image is drawn at its own window, so labelled. */
export async function observeRefused(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await page.route("**/series-window", (route) => route.fulfill({
      status: 400,
      headers: { "X-Ocelli-Error": "window", "Content-Type": "text/plain" },
      body: "refused",
    }));
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("3 series."));
    await settle(page, { suffix: "  Auto window, this image" });
    return await sample(page);
  } finally {
    await browser.close();
  }
}

/** Two cells, PT and MR, window link on. A drag then Reset in the PT cell. */
export async function observeLinked(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("3 series."));
    await settle(page, { suffix: "  Auto window" });
    await page.evaluate(() => {
      setLayout(2, 1);
      setLink("window", true);
    });
    const other = ".cell:not(.active)";
    await settle(page, { suffix: "  Auto window" }, other);
    const before = await sample(page, other);
    await dragWindow(page);
    await settle(page, { suffix: "  manual" }, other);
    const dragged = await sample(page, other);
    // F-274 AC18. The source's series entry is read before Shift+R, as the
    // pair object the copy now sends, and the settle waits for the copied
    // pair's full line, which differs from the dragged line the cell already
    // shows. A settle on the suffix `  manual` alone would return at once.
    const source = await page.evaluate(() => {
      const entry = seriesWindows.get(activeViewport().seriesKey);
      return entry ? { center: entry.center, width: entry.width } : null;
    });
    const copied = source ? "WW " + source.width + "  WL " + source.center + "  manual" : "";
    await page.keyboard.press("Shift+R");
    await settle(page, { prefix: copied }, other);
    const after = await sample(page, other);
    const own = await page.evaluate(() => {
      const target = viewports.find((vp) => vp.cell !== activeCell && cellShown(vp));
      const entry = target ? seriesWindows.get(target.seriesKey) : null;
      return entry ? "WW " + entry.width + "  WL " + entry.center + "  Auto window" : "";
    });
    return { before, dragged, after, own, source };
  } finally {
    await browser.close();
  }
}

function within(text, want) {
  const value = Number(text);
  return Number.isFinite(value) && Math.abs(value - want) <= 0.01;
}

export function seriesProblems(seen) {
  const problems = [];
  const pt = expectedWindow(PT_SLICES, ptSlope, 1);
  const reply = seen.replies[0];
  if (!reply || !within(reply.center, pt.center) || !within(reply.width, pt.width)) {
    problems.push(`the PT series window was ${JSON.stringify(reply)}, wanted centre ${pt.center} and width ${pt.width}`);
    return problems;
  }
  if (reply.sampled !== 16 || reply.skipped !== 0) {
    problems.push(`the PT series sampled ${reply.sampled} and skipped ${reply.skipped}, wanted 16 and 0`);
  }
  const line = "WW " + reply.width + "  WL " + reply.center + "  Auto window";
  const center = Number(reply.center);
  const width = Number(reply.width);
  seen.slices.forEach((got, k) => {
    if (got.fault) problems.push(`PT slice ${k + 1} shows the fault ${got.fault}`);
    else if (got.line !== line) problems.push(`PT slice ${k + 1} reads ${JSON.stringify(got.line)}, wanted ${JSON.stringify(line)}`);
  });
  for (const k of [0, PT_SLICES - 1]) {
    const want = exactGrey(Math.fround(storedAt(16, 16, k) * ptSlope(k)), center, width);
    const got = seen.slices[k].grey;
    if (got == null || Math.abs(got - want) > 1) problems.push(`PT slice ${k + 1} draws grey ${got} at the disc centre, wanted ${want}`);
  }
  if (seen.afterScroll !== 1) problems.push(`opening and scrolling the PT series made ${seen.afterScroll} series window requests, wanted 1`);
  if (seen.dragged.line.includes("Auto window")) problems.push(`a W/L drag kept the words: ${JSON.stringify(seen.dragged.line)}`);
  if (seen.reset.line !== line) problems.push(`Reset reads ${JSON.stringify(seen.reset.line)}, wanted ${JSON.stringify(line)}`);
  if (seen.row.line !== line || seen.rowLabel !== "Auto window") {
    problems.push(`the Auto window row reads ${JSON.stringify(seen.row.line)} with ${JSON.stringify(seen.rowLabel)} active`);
  }
  if (seen.beforeOthers !== 1) problems.push(`a drag, Reset and the row made ${seen.beforeOthers - 1} more series window requests`);
  const mr = expectedWindow(MR_SLICES, () => 1, 3);
  const mrReply = seen.replies[1];
  if (!mrReply || !within(mrReply.center, mr.center) || !within(mrReply.width, mr.width)) {
    problems.push(`the MR series window was ${JSON.stringify(mrReply)}, wanted centre ${mr.center} and width ${mr.width}`);
  } else if (seen.mr.line !== "WW " + mrReply.width + "  WL " + mrReply.center + "  Auto window") {
    problems.push(`the MR reads ${JSON.stringify(seen.mr.line)}`);
  }
  if (seen.ct.line !== "WW 400  WL 40" && !seen.ct.line.startsWith("WW 400  WL 40  Window")) {
    problems.push(`the windowed CT reads ${JSON.stringify(seen.ct.line)}, which must carry no Auto window`);
  }
  if (seen.ct.line.includes("Auto window")) problems.push("the windowed CT was labelled Auto window");
  if (seen.back.line !== line) problems.push(`the PT series shown again reads ${JSON.stringify(seen.back.line)}`);
  if (seen.total !== 2) problems.push(`three series made ${seen.total} series window requests, wanted 2`);
  return problems;
}

export function refusedProblems(seen) {
  if (!seen.line.endsWith("  Auto window, this image") || seen.fault) {
    return [`a refused series window reads ${JSON.stringify(seen.line)} with fault ${JSON.stringify(seen.fault)}`];
  }
  return [];
}

export function linkedProblems(seen) {
  const problems = [];
  // F-274 AC18. `source` is the outlined cell's series entry pair object, so
  // the two cells' own windows are compared as pairs: the old string
  // equality could never fire once source became an object (the round 4
  // ruling SM1), and the copied Reset line is the source's pair with the
  // copied word, not the target's own series window.
  if (!seen.own || seen.own === "WW " + seen.source.width + "  WL " + seen.source.center + "  Auto window") {
    problems.push(`the two cells did not get two series windows: ${JSON.stringify(seen.own)} and ${JSON.stringify(seen.source)}`);
  }
  if (seen.before.line !== seen.own) problems.push(`the MR cell first read ${JSON.stringify(seen.before.line)}, wanted ${JSON.stringify(seen.own)}`);
  if (!seen.dragged.line.endsWith("  manual")) problems.push(`the linked drag left the MR cell at ${JSON.stringify(seen.dragged.line)}`);
  const copied = "WW " + seen.source.width + "  WL " + seen.source.center + "  manual";
  if (seen.after.line !== copied) problems.push(`after a linked Reset the MR cell reads ${JSON.stringify(seen.after.line)}, wanted the outlined one's pair ${JSON.stringify(copied)}`);
  return problems;
}

function writePlainSeries(folder) {
  // Three plain no-window CT slices: every image is auto-eligible, so the
  // pooled series window is wanted from page start (AC9, AC15). The slope
  // argument is carried like every other fixture's, because a present
  // RescaleSlope that is not a usable decimal is refused (PS3.3
  // C.7.6.16.2.9), and the builder's missing argument wrote the literal
  // text "undefined" into the DS, faulting every preview of these slices.
  for (let k = 0; k < 3; k += 1) {
    writeFileSync(join(folder, `plain-${k}.dcm`), slice({
      sop: `2.25.21309${k}`,
      series: "2.25.21309",
      number: 1,
      instance: k + 1,
      modality: "CT",
      slope: 1,
      pixels: pixelsOf(k, 1),
    }));
  }
}

function writeFrameSeries(folder) {
  // One series: the plain slice is instance 1 and the per-frame multiframe
  // instance 2, so the multiframe sits later in tileImages' forward window
  // (AC11). The plain slice carries the slope like every other fixture's,
  // for the same refused-decimal reason as writePlainSeries.
  writeFileSync(join(folder, "plain.dcm"), slice({
    sop: "2.25.213100",
    series: "2.25.21310",
    number: 7,
    instance: 1,
    modality: "CT",
    slope: 1,
    pixels: pixelsOf(0, 1),
  }));
  writeFileSync(join(folder, "frames.dcm"), enhanced([
    { centers: "40\\-600", widths: "400\\1500", explanation: "F0A\\F0B" },
    { centers: "300", widths: "1500", explanation: "F1ONLY" },
  ], null, "2.25.21310", "7", "2"));
}

// AC9. The series-window failure stays sticky for the open, with the D5
// one in-job retry. A rejected fetch asks exactly twice, a fulfilled 400
// with X-Ocelli-Error window asks exactly once and never retries, and a
// fulfilled non-busy 500 asks exactly twice. Later navigation never asks
// again, and the slices draw at their own windows once the refusal is
// recorded. The fixture is a series of plain no-window slices, so every
// image is auto-eligible and the pooled answer is wanted.
export async function observeSeriesWindowFailure(url, chromium, folder, mode) {
  const browser = await chromium.launch({ headless: true });
  let primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    let asks = 0;
    page.on("request", (request) => {
      if (new URL(request.url()).pathname === "/series-window") asks += 1;
    });
    await page.route("**/series-window", async (route) => {
      if (mode === "abort") return route.abort();
      if (mode === "400") return route.fulfill({ status: 400, headers: { "x-ocelli-error": "window" }, body: "" });
      return route.fulfill({ status: 500, body: "boom" });
    });
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("1 series."));
    await page.waitForFunction(() => {
      const vp = activeViewport();
      return !vp.mainBusy && !seriesWindowWanted(vp, currentImage(vp)) && vp.dom.canvas.width === 32;
    }, null, { timeout: 15000 });
    await page.waitForTimeout(300);
    const afterFailure = { asks, ...(await sample(page)) };
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction(() => !activeViewport().mainBusy, null, { timeout: 8000 });
    await page.waitForTimeout(400);
    const afterScroll = { asks, ...(await sample(page)) };
    return { mode, afterFailure, afterScroll };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([() => browser.close()], primary); }
}

export function seriesWindowFailureProblems(seen) {
  const problems = [];
  const wants = { abort: 2, "400": 1, "500": 2 };
  if (seen.afterFailure.asks !== wants[seen.mode]) {
    problems.push(`the ${seen.mode} failure asked ${seen.afterFailure.asks} times, wanted ${wants[seen.mode]}`);
  }
  if (seen.afterScroll.asks !== seen.afterFailure.asks) {
    problems.push(`the refused series asked again after the refusal: ${seen.afterScroll.asks} asks, wanted ${seen.afterFailure.asks}`);
  }
  for (const [name, step] of [["after the failure", seen.afterFailure], ["after the scroll", seen.afterScroll]]) {
    if (step.fault) problems.push(`the refused series shows the fault ${JSON.stringify(step.fault)} ${name}`);
    // This suite's sample names the centre grey `grey`.
    if (step.grey == null) problems.push(`the refused series drew nothing ${name}`);
  }
  return problems;
}

// AC11. A tile-mode viewport whose current image is auto-eligible and
// whose later tile is a per-frame multiframe with a pending frame list: no
// tile paints while the series window is wanted, including the repaint
// refreshFrameWindows triggers (S46 pass 5 N6). The plain slice is instance
// 1 and the multiframe instance 2 of one series, so tileImages' forward
// window carries both, and the series' images are the plain slice, frame 0
// and frame 1, so ArrowDown twice reaches frame 1 (review pass 2, D2: one
// ArrowDown reaches frame 0, whose list the scan already gave, so the
// /inspect hold never caught a request and the control passed vacuously).
// The fixture bytes come from this file's own builders, never from the
// page.
export async function observeFrameListTilesRespectSeriesWindow(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await page.addInitScript(PAINT_PROBE);
    let heldInspects = 0;
    let releaseInspect;
    const inspectGate = new Promise((resolve) => { releaseInspect = resolve; });
    let releaseSeries;
    const seriesGate = new Promise((resolve) => { releaseSeries = resolve; });
    await page.route("**/inspect", (route) => {
      heldInspects += 1;
      return inspectGate.then(() => route.continue());
    });
    await page.route("**/series-window", (route) => seriesGate.then(() => route.continue()));
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("1 series."));
    // Onto the multiframe's frame 1 with /inspect held, so its frame list
    // stays pending, then back to the plain slice, then into tile mode.
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction(() => {
      const image = currentImage(activeViewport());
      return Boolean(image && image.info.windowsPerFrame === true && image.frame === 1);
    }, null, { timeout: 8000 });
    const heldDeadline = Date.now() + 8000;
    while (heldInspects < 1) {
      if (Date.now() > heldDeadline) throw new Error("the /inspect hold never caught frame 1's request");
      await page.waitForTimeout(50);
    }
    await page.keyboard.press("ArrowUp");
    await page.keyboard.press("ArrowUp");
    await page.waitForFunction(() => currentImage(activeViewport())?.info.windowsPerFrame === false, null, { timeout: 8000 });
    await page.keyboard.press("Shift+G");
    await page.waitForFunction(() => activeViewport().tileMode === true, null, { timeout: 8000 });
    // The frame list lands while the series window is still wanted: the
    // repaint must not paint a tile. The wait is the page's own terminal
    // event, frame 1's list being known, never a sleep (review pass 2, S4).
    releaseInspect();
    await page.waitForFunction(() => {
      const image = seriesOf(activeViewport())?.images[2];
      return Boolean(image && image.frameWindows != null);
    }, null, { timeout: 8000 });
    const heldCounts = await page.evaluate(() => ({ ...window.__f280Tiles }));
    // The pooled window lands: the tiles paint at it. The painted set is
    // the series' images at 32 device pixels wide: the plain slice and the
    // multiframe's two frames, one image per frame in the series build, so
    // three, not two. The rest are cleared to 1 by 1, so the count runs
    // over the painted set. Frame 1's list was asked under the hold and is
    // known before this draw, so tile 2 paints once, at its own file
    // window index and word (review pass 2, D2: the tile-2-twice shape
    // existed only because the list was still unknown at the settled
    // paint, which D2's sequence removes).
    releaseSeries();
    await page.waitForFunction(() => {
      const canvases = Array.from(document.querySelectorAll(".cell.active .tiles canvas"));
      const painted = canvases.filter((node) => node.width > 1);
      return painted.length === 3 && painted.every((node) => node.width === 32);
    }, null, { timeout: 15000 });
    // The settle before a negative count may stay (review pass 2, S4).
    await page.waitForTimeout(600);
    // The cumulative settledCounts, whose probe never resets, is the leg that goes red under the mutation, so this read must stay after the settle (review pass 3, N2).
    const settledCounts = await page.evaluate(() => ({ ...window.__f280Tiles }));
    const tilePaints = await page.evaluate(() => JSON.parse(JSON.stringify(window.__f280TilePaints || {})));
    const fault = await page.evaluate(() => activeViewport().dom.fault.hidden ? "" : activeViewport().dom.fault.textContent);
    return { heldInspects, heldCounts, settledCounts, tilePaints, fault };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([() => browser.close()], primary); }
}

export function frameListTilesRespectSeriesWindowProblems(seen) {
  const problems = [];
  if (seen.fault) problems.push(`the tile control left the fault ${JSON.stringify(seen.fault)}`);
  // The hold must catch the request the row is about, so the control
  // cannot pass vacuously again (review pass 2, D2).
  if (seen.heldInspects < 1) problems.push(`the /inspect hold caught ${seen.heldInspects} requests, wanted frame 1's ask`);
  for (const [key, count] of Object.entries(seen.heldCounts)) {
    if (count !== 0) problems.push(`tile ${key} painted ${count} times while the series window was wanted, wanted zero (the unguarded repaint, S46 pass 5 N6)`);
  }
  const painted = Object.entries(seen.settledCounts);
  if (!painted.length) problems.push("no tile ever painted");
  for (const [key, count] of painted) {
    if (count !== 1) problems.push(`tile ${key} painted ${count} times in the settled draw, wanted once`);
  }
  // Tile 2's single settled paint is at the frame's own file window index
  // 0, because its list was known before the draw, and names the fixture's
  // F1ONLY row that preview.rs pins (review pass 2, D2).
  const paints = (seen.tilePaints && seen.tilePaints["2"]) || [];
  if (paints.length !== 1) {
    problems.push(`the probe recorded ${paints.length} paint words for tile 2, wanted the one paint at its known frame list`);
  } else {
    if (!String(paints[0].key || "").includes("file0/")) {
      problems.push(`tile 2's settled paint carried key ${JSON.stringify(paints[0].key)}, wanted the frame's own file window index 0, not the unconfirmed default`);
    }
    if (!paints[0].word.includes("F1ONLY")) problems.push(`tile 2's settled paint named ${JSON.stringify(paints[0].word)}, wanted the frame's own window F1ONLY from the fixture`);
  }
  return problems;
}

// AC15. One logical draw of a tile-mode viewport paints a given tile set
// once, probed per tile (N1: the probe is this control's init script). The
// S7 trigger is probed first: the tile paint after the series-window wait,
// together with any showIndex or frame-list paint after it lands. The count
// is asserted at one. If the double paint the S46 review recorded does not
// reproduce here, the row stands as the regression pin at count one and N3
// closes as its harmless option.
export async function observeTilePaintCount(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await page.addInitScript(PAINT_PROBE);
    // The held ask is the request the release continues, so the control
    // collects the routes and waits Node-side until one is held, the way
    // observeTilesBeforeSeriesWindow arms its hold (AC11, AC15). A gate
    // promise alone cannot tell the release whether the page's ask is the
    // request in flight, and the release must land on the pump waiting on
    // the held window in tile mode, the state whose repaint is the trigger
    // AC15 probes.
    const held = [];
    let released = false;
    await page.route("**/series-window", (route) => {
      if (released) return route.continue();
      held.push(route);
    });
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("1 series."));
    const heldDeadline = Date.now() + 5000;
    while (held.length < 1) {
      if (Date.now() > heldDeadline) throw new Error("series-window request was never held");
      await page.waitForTimeout(50);
    }
    await page.keyboard.press("Shift+G");
    await page.waitForFunction(() => activeViewport().tileMode === true, null, { timeout: 8000 });
    // The release must land on the pump parked on the held window in tile
    // mode, the state whose repaint is the trigger AC15 probes (AC15, S7).
    // mainBusy alone is true from the open's own pump, so it cannot tell
    // that state from any other parked pump, and the wait pins the
    // conjunctive state instead.
    await page.waitForFunction(() => {
      const vp = activeViewport();
      return vp.tileMode && vp.mainBusy && seriesWindowWanted(vp, currentImage(vp));
    }, null, { timeout: 8000 });
    released = true;
    for (const route of held.splice(0)) await route.continue();
    try {
      await page.waitForFunction(() => {
        const canvases = Array.from(document.querySelectorAll(".cell.active .tiles canvas"));
        // The painted set, for the same reason the two-image wait above gives.
        const painted = canvases.filter((node) => node.width > 1);
        return painted.length === 3 && painted.every((node) => node.width === 32);
      }, null, { timeout: 15000 });
    } catch {
      // S7 and OQ4: the probe runs before any rule is chosen, so a timeout
      // carries the page's own state at the failing wait instead of a bare
      // Playwright timeout.
      const state = await page.evaluate(() => ({
        fault: activeViewport().dom.fault.hidden ? "" : activeViewport().dom.fault.textContent,
        corner: (document.querySelector(".cell.active .overlay.br")?.textContent || "").split("\n")[0],
        counts: { ...window.__f280Tiles },
        mainBusy: activeViewport().mainBusy,
        wanted: seriesWindowWanted(activeViewport(), currentImage(activeViewport())),
      }));
      throw new Error(`the tiles never painted at the pooled window: ${JSON.stringify(state)}`);
    }
    await page.waitForTimeout(800);
    const counts = await page.evaluate(() => ({ ...window.__f280Tiles }));
    const fault = await page.evaluate(() => activeViewport().dom.fault.hidden ? "" : activeViewport().dom.fault.textContent);
    return { counts, fault };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([() => browser.close()], primary); }
}

export function tilePaintCountProblems(seen) {
  const problems = [];
  if (seen.fault) problems.push(`the count probe left the fault ${JSON.stringify(seen.fault)}`);
  const painted = Object.entries(seen.counts);
  if (painted.length !== 3) problems.push(`the probe saw ${painted.length} tile canvases, wanted three`);
  for (const [key, count] of painted) {
    if (count !== 1) problems.push(`tile ${key} painted ${count} times in one settled draw, wanted once (pass 3 N3 recorded two)`);
  }
  return problems;
}

async function main() {
  const { chromium } = await loadPlaywright();
  const runId = process.env.OCELLI_WORKFLOW_AUTO_WINDOW_RUN;
  const binary = runId ? process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY : await ensureViewerBinary("release", true);
  let named;
  if (runId) {
    assert(binary && process.argv.length === 2, "named auto-window needs the exact registered invocation and binary");
    const api = await import("./auto-window-case-receipts.mjs");
    const assets = JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
    named = { api, observer: await api.createAutoWindowObserver(runId, binary, assets) };
  }
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f227-"));
  const alone = async (observe) => {
    const server = await track(binary);
    try {
      return await observe(server.url);
    } finally {
      await stopByPid(server.pid);
    }
  };
  const pairRestart = mkdtempSync(join(tmpdir(), "ocelli-f227-restart-"));
  const pairChanged = mkdtempSync(join(tmpdir(), "ocelli-f227-changed-"));
  const pairKeep = mkdtempSync(join(tmpdir(), "ocelli-f275-keep-"));
  const pairOutside = mkdtempSync(join(tmpdir(), "ocelli-f275-outside-"));
  const pairHeld = mkdtempSync(join(tmpdir(), "ocelli-f275-held-"));
  const pairDiscard = mkdtempSync(join(tmpdir(), "ocelli-f275-discard-"));
  const pairTwice = mkdtempSync(join(tmpdir(), "ocelli-f275-twice-"));
  const pairMicrotask = mkdtempSync(join(tmpdir(), "ocelli-f275-microtask-"));
  const big = mkdtempSync(join(tmpdir(), "ocelli-f227-big-"));
  const plain = mkdtempSync(join(tmpdir(), "ocelli-f280-plain-"));
  const frameSeries = mkdtempSync(join(tmpdir(), "ocelli-f280-frames-"));
  let seen;
  let tilesScroll;
  let refused;
  let linked;
  let restart;
  let evicted;
  let changed;
  let starved;
  let tiles;
  let tilesFailed;
  let seriesSwitch;
  let afterKeep;
  let changedOutside;
  let changedHeld;
  let changedDiscard;
  let changedTwice;
  let changedMicrotask;
  let frameTiles, tileCount, seriesAbort, series400, series500;
  try {
    writeFolder(folder);
    writePair(pairRestart);
    writePair(pairChanged);
    writePair(pairKeep);
    writePair(pairOutside);
    writePair(pairHeld);
    writePair(pairDiscard);
    writePair(pairTwice);
    writePair(pairMicrotask);
    writeBig(big);
    writePlainSeries(plain);
    writeFrameSeries(frameSeries);
    seen = await alone((url) => observeSeries(url, chromium, folder));
    refused = await alone((url) => observeRefused(url, chromium, folder));
    linked = await alone((url) => observeLinked(url, chromium, folder));
    restart = await observeRestart(binary, chromium, pairRestart);
    evicted = await observeEvicted(binary, chromium, big);
    changed = await observeChanged(binary, chromium, pairChanged);
    afterKeep = await observeChangedAfterKeep(binary, chromium, pairKeep, named);
    changedOutside = await observeChangedOutside(binary, chromium, pairOutside);
    changedHeld = await observeChangedHeldRequest(binary, chromium, pairHeld);
    changedDiscard = await observeChangedDiscard(binary, chromium, pairDiscard);
    changedTwice = await observeChangedTwice(binary, chromium, pairTwice);
    changedMicrotask = await observeChangedMicrotask(binary, chromium, pairMicrotask);
    starved = await observeStarved(binary, chromium, big, named);
    tiles = await alone((url) => observeTilesBeforeSeriesWindow(url, chromium, folder));
    tilesScroll = await alone((url) => observeTilesBeforeSeriesWindow(url, chromium, folder, true));
    tilesFailed = await alone((url) => observeTilesBeforeSeriesWindow(url, chromium, folder, false, true));
    seriesSwitch = await alone((url) => observeSeriesSwitchDuringWait(url, chromium, folder));
    frameTiles = await alone((url) => observeFrameListTilesRespectSeriesWindow(url, chromium, frameSeries));
    tileCount = await alone((url) => observeTilePaintCount(url, chromium, plain));
    seriesAbort = await alone((url) => observeSeriesWindowFailure(url, chromium, plain, "abort"));
    series400 = await alone((url) => observeSeriesWindowFailure(url, chromium, plain, "400"));
    series500 = await alone((url) => observeSeriesWindowFailure(url, chromium, plain, "500"));
    console.log("tiles before series window with ArrowDown:", JSON.stringify({ during: tilesScroll.during.length, after: tilesScroll.after.length, labels: tilesScroll.log.length }));
  } finally {
    for (const dir of [folder, pairRestart, pairChanged, pairKeep, pairOutside, pairHeld, pairDiscard, pairTwice, pairMicrotask, big, plain, frameSeries]) rmSync(dir, { recursive: true, force: true });
    // Every case stops its own viewer. Any still alive here is a leak, even
    // when a case threw, and it is killed and reported.
    const orphans = survivors();
    if (orphans.length) {
      console.error(`viewers left running by this run: ${orphans.join(", ")}`);
      process.exitCode = 1;
    }
  }
  console.log(`PT: ${JSON.stringify(seen.slices[0].line)} on slice 1, grey ${seen.slices[0].grey} and ${seen.slices[PT_SLICES - 1].grey} at the centre of slices 1 and ${PT_SLICES}`);
  console.log(`series window requests: ${seen.afterScroll} for the PT series, ${seen.total} in all`);
  console.log(`MR ${JSON.stringify(seen.mr.line)}, CT ${JSON.stringify(seen.ct.line)}, refused ${JSON.stringify(refused.line)}`);
  console.log(`linked: before ${JSON.stringify(linked.before.line)}, after Reset ${JSON.stringify(linked.after.line)}`);
  console.log(`restart: ${restart.replies.map((reply) => reply.status).join(", ")}, slice 1 ${JSON.stringify(restart.slices[0].line)}`);
  console.log(`4 MiB cache: ${evicted.replies.map((reply) => reply.status).join(", ")}, slice 1 ${JSON.stringify(evicted.slices[0].line)}`);
  console.log(`changed: ${changed.marked} marked, ${changed.replies.map((reply) => reply.status).join(", ")}, slice 1 ${JSON.stringify(changed.slices[0].line)}`);
  console.log(`changed keep: tile 4 ${JSON.stringify(afterKeep.after[3].label)}, slice 3 ${JSON.stringify(afterKeep.single.line)}, row ${JSON.stringify(afterKeep.row)}, reopen ${JSON.stringify(afterKeep.reopened.line)}`);
  console.log(`changed outside: ${changedOutside.marked} marked, ${changedOutside.replies.map((reply) => `${reply.status} sampled ${reply.body && reply.body.sampled} skipped ${reply.body && reply.body.skipped}`).join(", ")}`);
  console.log(`changed held: ${changedHeld.replies.map((reply) => reply.status).join(", ")}, slice 1 ${JSON.stringify(changedHeld.first.line)}, index 5 fault ${changedHeld.changedCell.fault ? "shown" : "missing"}`);
  console.log(`changed discard: ${changedDiscard.replies.map((reply) => reply.status).join(", ")}, slice 1 ${JSON.stringify(changedDiscard.first.line)}`);
  console.log(`changed twice: ${changedTwice.forgets} forget, ${changedTwice.newRequests} new series window requests`);
  console.log(`changed microtask: ${changedMicrotask.replies.map((reply) => reply.status).join(", ")}, committed ${changedMicrotask.committed ? "sampled " + changedMicrotask.committed.sampled + " skipped " + changedMicrotask.committed.skipped : "none"}`);
  console.log(`1 MiB cache: ${starved.replies} replies, slice 1 ${JSON.stringify(starved.first.line)}`);
  console.log(`tiles: during ${tiles.during.length} blank expected, after ${tiles.after.length} tiles, ${tiles.log.length} labels seen`);
  console.log(`frame-list tiles: inspect held ${frameTiles.heldInspects}, during ${JSON.stringify(frameTiles.heldCounts)}, settled ${JSON.stringify(frameTiles.settledCounts)}, tile 2 paints ${JSON.stringify((frameTiles.tilePaints && frameTiles.tilePaints["2"]) || [])}`);
  console.log(`tile paint count: ${JSON.stringify(tileCount.counts)}`);
  console.log(`series-window failures: abort ${seriesAbort.afterFailure.asks}/${seriesAbort.afterScroll.asks}, 400 ${series400.afterFailure.asks}/${series400.afterScroll.asks}, 500 ${series500.afterFailure.asks}/${series500.afterScroll.asks}`);
  const problems = seriesProblems(seen).concat(
    refusedProblems(refused),
    linkedProblems(linked),
    restartProblems(restart),
    evictedProblems(evicted),
    changedProblems(changed),
    afterKeepProblems(afterKeep),
    changedOutsideProblems(changedOutside),
    changedHeldRequestProblems(changedHeld),
    changedDiscardProblems(changedDiscard),
    changedTwiceProblems(changedTwice),
    changedMicrotaskProblems(changedMicrotask),
    starvedProblems(starved),
    tilesBeforeSeriesWindowProblems(tiles),
    tilesBeforeSeriesWindowProblems(tilesScroll),
    failedSeriesWindowTileProblems(tilesFailed),
    seriesSwitchDuringWaitProblems(seriesSwitch),
    frameListTilesRespectSeriesWindowProblems(frameTiles),
    tilePaintCountProblems(tileCount),
    seriesWindowFailureProblems(seriesAbort),
    seriesWindowFailureProblems(series400),
    seriesWindowFailureProblems(series500),
  );
  if (problems.length) {
    for (const problem of problems) console.error(problem);
    process.exitCode = 1;
    return;
  }
  named?.observer.print();
  console.log("a series that stores no window is drawn at one automatic window, labelled as the reply names it");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
