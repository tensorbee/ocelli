/* global togglePanel */
// F-248. The histogram panel in headless Chromium, over synthetic folders.
//
//   stale    frame 0's reply is held while the page scrubs to frame 1. The
//            stale reply is dropped, frame 1's graph and caption commit, and
//            scrubbing back draws frame 0 again, its settled reply reading
//            X-Ocelli-Source: held. A page that commits any reply that
//            arrives draws frame 0's graph and caption over frame 1, the
//            stale-readout defect class, and one that never re-asks leaves
//            frame 0's graph on frame 1. An ask that decoded the frame a
//            second time would show a decoded source on a held frame.
//   noreask  on a drawn histogram, an invert, a rotate, a flip, a zoom, a
//            pan, a W/L drag and a preset send no /histogram request and
//            leave data-histogram-counts byte-identical, while
//            data-histogram-band changes across the W/L drag and the preset.
//            A page that re-asks on every window change floods the process
//            with walks, and one that bins the windowed display bytes draws
//            a different graph after the same drag, visible as a changed
//            counts attribute where none is allowed.
//   deleted  a rectangle's reply is held while the mark is deleted. The
//            deleted mark's histogram never commits and the image histogram
//            returns. A revision guard that only checks existence commits
//            the deleted shape's counts as if they were the current
//            region's. A mark edited while its first reply is still in
//            flight re-asks under the new revision, and the stale reply,
//            carrying marked counts that would change the drawn attribute,
//            drops: a guard that checks existence but not revision commits
//            it. Deselecting returns the panel to the image graph, and
//            drawing a length mark never asks for a region. The token names
//            the mark too, not just the mark's shape and revision: two
//            rectangles of the same type and revision on one frame otherwise
//            share one token, the second selection deduplicates against the
//            first mark's ask in flight, and the first mark's released reply
//            commits as the second's, so the row beside the revision row
//            holds the first mark's reply, selects a second rectangle, and
//            reads the second's own graph standing after the first's marked
//            reply drops.
//   colour   a colour frame refuses client side with no request and no
//            graph, which a page that draws three channel graphs would
//            invent. The refusal drops the committed token with the graph
//            it cleared, so the monochrome frame the refusal replaced
//            re-asks on reselection and its graph returns, which a page
//            that kept the cleared graph's token deduplicates, leaving the
//            colour sentence standing over a CT frame. A 503 on one frame
//            behaves the same: the scrub back to the frame whose graph the
//            failure replaced re-asks and draws. A forgotten file's next
//            ask reads one 410 and then a 200 after the re-post, which a
//            page that stops at the 410 leaves dead. The ask is triggered
//            by drawing a rectangle on the drawn frame itself, with the
//            mark's own /measure held at a route so the measure's 410
//            recovery cannot re-post the file first, and the 410 is the
//            ask's own, the retry reading a decoded source. A reply whose counts
//            length is not the reply's own bins is refused, not drawn
//            from, and the graph returns on a later frame.
//   cells    in a two-cell layout the graph follows the active cell, a
//            series selection and a reset, which a panel that keeps asking
//            for the previous cell's image shows as a caption naming one
//            position over another image's counts.
//   fault    a frame the page cannot draw clears both canvases and the
//            caption, names no histogram in the note, sends no request, and
//            the graph returns when a drawable frame commits again.
//   settled  frame 1's preview is held while the page scrubs to it and the
//            panel is hidden and shown with ]. Nothing is sent while the
//            drawn marker is closed, through the settle timer and the
//            toggles, then the commit sends exactly one ask, held, with the
//            caption naming that frame. A schedule-time token without the
//            drawn marker sends the route for an undrawn frame. AC6's
//            second scenario runs beside it: frame 1's reply is held while
//            frame 1 is drawn, the scrub to frame 0 draws, the W/L drag
//            re-keys frame 1's grey, and the scrub back to frame 1 hangs on
//            the held preview with frame 0's grey still the drawn one.
//            Releasing frame 1's reply then drops it on the drawn-image
//            check, so it never commits under frame 0's graph; a page
//            without that check commits frame 1's counts while frame 1's
//            grey is still pending.
//   band     the caption literal on the 4 by 1 stored 20, 40, 40, 80 frame
//            whose modality values PS3.3 C.11.1 puts at -980, -960, -960 and
//            -920, and the band edges per VOI function, from PS3.3
//            C.11.2.1.2.1 and C.11.2.1.3.2: LINEAR from (c - 0.5) - (w - 1)
//            / 2 to (c - 0.5) + (w - 1) / 2, LINEAR_EXACT from c - w / 2 to
//            c + w / 2, SIGMOID dashed at c - w / 2 and c + w / 2 with the
//            centre line at c. A band computed from the LINEAR formula for
//            every function reads 49.50 where LINEAR_EXACT reads 50.00. An
//            edge outside the reply's range clips to the canvas edge, and on
//            a constant frame an edge above the one value maps to 256 and an
//            edge equal to it maps to 0, never NaN and never a full-width
//            special case.
//   cap      a 4097 by 4096 frame the preview draws answers the image-form
//            walk-limit literal, never the preview's own too-large sentence,
//            and a 4000-point freeform over a 400 by 300 box answers the
//            region-form literal naming both caps, while the frame's own
//            image histogram walks. Showing the route body would tell the
//            operator the preview cannot draw a frame it is looking at.
//   hide     the forget suite's pagehide contract applied to the panel's own
//            ask: the beacon forgets every file the page posted, and nothing
//            is posted after it. A second page holds three files first, so
//            the census the page under test must return to is a count and
//            not a zero. The page opens its own folder, draws frame 0, then
//            scrubs to frame 1 so a settle timer is pending with the ask
//            unsent, and pagehide is dispatched. F-248's settle-cancel rule
//            kills that timer, so no /histogram follows. F-226's contract
//            covers the rest: no POST /file follows, and GET /held counts
//            exactly what the second page held before the folder opened. A
//            panel whose settle timer survives the pagehide asks after the
//            beacon, reads 410
//            for the id the beacon forgot, re-posts the file and draws, and
//            the request counter, the post counter and the census each
//            catch that on its own. A 410 re-post without the open guard
//            does the same from an ask already in flight when the pagehide
//            landed, and that in-flight half is pinned by its own case
//            beside the settle-cancel one: frame 1's reply is held across
//            the dispatch through holdFirst and answered 410, the answer
//            F-226's AC13 gives an id the beacon forgot, so the ask reads
//            410 only after the page has left. AC14's rule refuses the
//            re-post the 410 offers, and AC15's census returns to the
//            second page's count: no ask follows the dispatch, no
//            POST /file follows it, and GET /held counts what the second
//            page held alone. The case names the wrong implementations the
//            settle-cancel one cannot reach, because there the timer dies
//            unsent and no ask is ever consulted: the page with no handler
//            line at all, whose openFiles never empties and whose 410
//            re-posts and holds the file again, the pre-repair page, whose
//            410 branch deletes filePosts and re-posts with no open guard,
//            and a guard that copies openIds' members rather than its
//            reference, which the replacement leaves populated. Slice 1's
//            identity capture is not rejected, because it, too, saw the
//            replacement. The request counter, the post counter and the
//            census each catch all three.
//   remote   after a local graph was drawn, Display of a remote frame bumps
//            the panel generation, cancels the settle timer, clears both
//            canvases, the caption and the note, writes the exact sentence
//            "Histograms are not available on the remote frame." to
//            #histogram-note while F-202's own sentence stays on
//            #remote-state, and sends no POST /histogram across the settle
//            window the cancel would have fired in. Every trigger while the
//            remote frame shows runs the same clear-and-refuse and sends
//            nothing, and a reply in flight when the remote frame appears is
//            dropped by the commit step's generation and remoteDisplayed
//            re-check. In a two-cell layout, switching the active cell onto
//            the remote cell runs the same clear-and-refuse and sends
//            nothing. Show local bumps the generation and the redraw
//            re-asks, and the local graph is drawn again. Releasing an
//            inactive remote cell while another active cell's reply is in
//            flight schedules a fresh active-cell ask after the generation
//            bump, and the stale reply still drops: the reply is released
//            with marked counts that would change the drawn attribute if
//            it committed, so the assertion tells the drop from a
//            same-data commit, which is what a commit step that rechecks
//            against a freshly recomputed token instead of the captured
//            one produces. A panel that kept asking
//            for the active viewport's local image would draw that image's
//            histogram over the remote frame, and one that wrote the
//            refusal to #remote-state would race F-202's seven owned
//            sentences. The remote refusal acts only when the published
//            viewport is the active cell, so a waveform re-layout into an
//            inactive remote cell on a window resize leaves the active
//            cell's local graph and its note untouched.
//   waveform the remote waveform is displayed into cell 0 while it is
//            active, the clear-and-refuse runs there, and the active cell
//            then moves to cell 1, whose own graph draws. A window resize
//            re-lays the waveform out in the inactive cell 0: the geometry
//            reply re-publishes the remote frame there, and the refusal
//            must not act, the plan's "displayed in the active viewport".
//            A page without the active-cell guard clears cell 1's graph
//            and writes the remote sentence over its local image.
//   localwf  the S48 whole-sprint review's D1. A local ECG series takes the
//            active cell twice: the row is clicked while the CT graph
//            stands, and in a 2 by 1 layout the active cell moves onto a
//            waveform cell. A waveform commits no grey, so the drawn gate
//            never opens for it and a page without the local refusal keeps
//            the CT's bars, band and caption standing beside the ECG with
//            an empty note. Both triggers must bump the generation, clear
//            both canvases and the caption, write the exact sentence
//            "Not available on a waveform." to #histogram-note, send no
//            POST /histogram, and re-arm: the CT's graph returns when the
//            reader goes back.
//   mpr      the MPR cell's own refusal, beside the remote and waveform
//            ones. A slice's reply is held in flight while the active cell
//            enters the axial plane, then released. The MPR target carries
//            no image, so the commit step must drop the reply there:
//            nothing commits, no ask stays marked in flight, the exact
//            sentence "Histograms are not available in an MPR mode,
//            because the volume worker draws the plane." stands, and the
//            page raises no error. A commit step that filters only the
//            remote and waveform targets reads the absent image's file and
//            throws "Cannot read properties of undefined (reading 'file')"
//            when the held reply lands.
//   sameframe the S48 whole-sprint review's D2. One series in two cells on
//            one frame at two presets shares the histogram token, so the
//            schedule returns on the committed token and no cell draws.
//            Only a band repaint on that early return moves the band to
//            the newly active cell's window. The bars are windowless and
//            stay, and no POST /histogram goes out. Frame 0's span 2 clips
//            both presets' edges to the canvas boundary, so the case runs
//            on frame 1, whose span 150 keeps the two band attributes
//            apart.
//
// The files are written by this script into temporary folders, carry no
// patient attributes, and are removed afterwards. Each observation starts
// its own viewer, the remote one pinned to the port its upstream's CORS
// origin names, and reads the URL it prints, through tools/bench's pinned
// Playwright, and every viewer is stopped in a finally of its own, the run
// ending by confirming that none is still alive.
// `bin/ocelli.sh gate viewer-browser` runs it after auto.mjs.

import assert from "node:assert/strict";
import { chooseFilterControl } from "./filter-case-receipts.mjs";
import { viewerAction } from "./viewer-tool.mjs";
import { Buffer } from "node:buffer";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { ensureViewerBinary, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { choosePicker } from "./select-picker.mjs";
import { newRemoteObservationPage, startSyntheticDicomweb } from "./dicomweb.mjs";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { createHistogramReceipt, imageHistogramControl, regionHistogramControl } from "./histogram-case-receipts.mjs";

// The page's own top-level bindings, read inside `page.evaluate` bodies,
// which run in the page and not in Node. The browser block of
// eslint.config.js already grants activeViewport, currentImage, filePosts
// and viewports.
/* global addNote, currentColor, displayedImage, findNote, histogram, noteKey, remoteDisplayBusy, remoteOwner, remotePairs, remeasure, resetViewports, scheduleHistogram, setActive, setLayout */

const started = [];

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * The process census, `{ files, frames }`, read the way forget.mjs reads
 * GET /held. A file the page under test re-posts after its pagehide shows
 * up here as one file and one frame more.
 */
async function heldCensus(url) {
  const response = await globalThis.fetch(`${url}held`, { cache: "no-store" });
  if (!response.ok) throw new Error(`GET /held answered ${response.status}`);
  return response.json();
}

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

/** One free loopback port, for the viewer origin the upstream's CORS names. */
async function freePort() {
  const server = createServer();
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });
  const port = server.address().port;
  await new Promise((resolve) => server.close(resolve));
  return port;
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

// ---------------------------------------------------------------------------
// Builders. Every file is a plain explicit-VR little-endian Part 10 object.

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

function el(group, element, vr, value) {
  if (value.length % 2) throw new Error(`odd ${group},${element}`);
  if (["OB", "OW", "OF", "SQ", "UT", "UN"].includes(vr)) {
    const long = Buffer.alloc(12);
    long.writeUInt16LE(group);
    long.writeUInt16LE(element, 2);
    long.write(vr, 4, "latin1");
    long.writeUInt32LE(value.length, 8);
    return Buffer.concat([long, value]);
  }
  const head = Buffer.alloc(8);
  head.writeUInt16LE(group);
  head.writeUInt16LE(element, 2);
  head.write(vr, 4, "latin1");
  head.writeUInt16LE(value.length, 6);
  return Buffer.concat([head, value]);
}

function part10(sopClass, sop, elements) {
  const meta = Buffer.concat([
    el(0x0002, 0x0002, "UI", uid(sopClass)),
    el(0x0002, 0x0003, "UI", uid(sop)),
    el(0x0002, 0x0010, "UI", uid("1.2.840.10008.1.2.1")),
    el(0x0002, 0x0012, "UI", uid("2.25.248")),
  ]);
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    el(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    ...elements,
  ]);
}

function u32(value) {
  const bytes = Buffer.alloc(4);
  bytes.writeUInt32LE(value);
  return bytes;
}

/**
 * One monochrome file, `columns` by `rows`, `frames` frames. `values(frame)`
 * gives one frame's stored u16 in row-major order. `window` is an optional
 * `[center, width]` and `voi` an optional window function. `intercept` is the
 * Rescale Intercept, `0` unless given, and the slope is always `1`, so the
 * modality values are PS3.3 C.11.1's stored value plus the intercept.
 * `study` is an optional StudyInstanceUID. The remote route's validation
 * proves the parsed StudyInstanceUID against the requested study before the
 * Display button enables, so the instance served to that route must carry it.
 */
function monoFile({ sop, series, number, columns, rows, frames = 1, values, window = null, voi = null, intercept = "0", slope = "1", padding = null, photometric = "MONOCHROME2", sopClass = "1.2.840.10008.5.1.4.1.1.7", modality = "CT", study = null }) {
  const elements = [
    el(0x0008, 0x0016, "UI", uid(sopClass)),
    el(0x0008, 0x0018, "UI", uid(sop)),
    el(0x0008, 0x0060, "CS", text(modality)),
    el(0x0020, 0x000e, "UI", uid(series)),
    el(0x0020, 0x0011, "IS", text(String(number))),
    el(0x0028, 0x0002, "US", u16(1)),
    el(0x0028, 0x0004, "CS", text(photometric)),
    el(0x0028, 0x0010, "US", u16(rows)),
    el(0x0028, 0x0011, "US", u16(columns)),
    el(0x0028, 0x0100, "US", u16(16)),
    el(0x0028, 0x0101, "US", u16(16)),
    el(0x0028, 0x0102, "US", u16(15)),
    el(0x0028, 0x0103, "US", u16(0)),
    el(0x0028, 0x1052, "DS", text(intercept)),
    el(0x0028, 0x1053, "DS", text(slope)),
    el(0x0028, 0x1054, "CS", text("HU")),
  ];
  if (padding !== null) elements.push(el(0x0028, 0x0120, "US", u16(padding)));
  if (study) elements.push(el(0x0020, 0x000d, "UI", uid(study)));
  if (frames > 1) elements.push(el(0x0028, 0x0008, "IS", text(String(frames))));
  if (window) {
    elements.push(el(0x0028, 0x1050, "DS", text(window[0])));
    elements.push(el(0x0028, 0x1051, "DS", text(window[1])));
  }
  if (voi) elements.push(el(0x0028, 0x1056, "CS", text(voi)));
  const pixels = Buffer.alloc(columns * rows * frames * 2);
  for (let frame = 0; frame < frames; frame += 1) {
    const stored = values(frame);
    for (let at = 0; at < columns * rows; at += 1) {
      pixels.writeUInt16LE(stored(at), (frame * columns * rows + at) * 2);
    }
  }
  elements.push(el(0x7fe0, 0x0010, "OW", pixels));
  return part10(sopClass, sop, elements);
}

/** One 8 by 8 RGB file. */
function colourFile({ sop, series, number }) {
  const pixels = Buffer.alloc(8 * 8 * 3);
  for (let at = 0; at < 8 * 8; at += 1) {
    pixels[at * 3] = at % 8 * 30;
    pixels[at * 3 + 1] = Math.floor(at / 8) * 30;
    pixels[at * 3 + 2] = 128;
  }
  // PS3.3 C.7.6.3.1.3 makes Planar Configuration required when Samples per
  // Pixel is 3. Zero is interleaved, which matches the RGBRGB layout written
  // above. Without it the preview refuses the frame as an attribute fault
  // before the colour classification runs.
  return part10("1.2.840.10008.5.1.4.1.1.7", sop, [
    el(0x0008, 0x0016, "UI", uid("1.2.840.10008.5.1.4.1.1.7")),
    el(0x0008, 0x0018, "UI", uid(sop)),
    el(0x0008, 0x0060, "CS", text("OT")),
    el(0x0020, 0x000e, "UI", uid(series)),
    el(0x0020, 0x0011, "IS", text(String(number))),
    el(0x0028, 0x0001, "US", u16(0)),
    el(0x0028, 0x0002, "US", u16(3)),
    el(0x0028, 0x0004, "CS", text("RGB")),
    el(0x0028, 0x0006, "US", u16(0)),
    el(0x0028, 0x0010, "US", u16(8)),
    el(0x0028, 0x0011, "US", u16(8)),
    el(0x0028, 0x0100, "US", u16(8)),
    el(0x0028, 0x0101, "US", u16(8)),
    el(0x0028, 0x0102, "US", u16(7)),
    el(0x0028, 0x0103, "US", u16(0)),
    el(0x7fe0, 0x0010, "OW", pixels),
  ]);
}

/** The main folder: the scrub series, a second series, colour and mixed. */
function writeMain(folder) {
  // One file of two 16 by 16 frames, so scrubbing moves image.frame and a
  // /preview request names its frame. Frame 0 stores 5 on the first half of
  // each row and 7 on the second, so its histogram is 128 at bin 0 and 128
  // at bin 255 over a span of 2, and frame 1 stores 100, 150 and 250 in
  // quarter, half and quarter rows, so its histogram is 64, 128 and 64 at
  // bins 0, 85 and 255 over a span of 150. The file window is centre 100
  // width 101, so a preset row exists to click.
  writeFileSync(join(folder, "scroll.dcm"), monoFile({
    sop: "2.25.2481",
    series: "2.25.24801",
    number: 1,
    columns: 16,
    rows: 16,
    frames: 2,
    values: (frame) => {
      if (frame === 0) return (at) => (at % 16 < 8 ? 5 : 7);
      return (at) => (at % 16 < 4 ? 100 : at % 16 < 12 ? 150 : 250);
    },
    window: ["100", "101"],
  }));
  // A second series of one 8 by 8 frame of a different pattern, so a two
  // cell layout shows two different images.
  writeFileSync(join(folder, "second.dcm"), monoFile({
    sop: "2.25.2482",
    series: "2.25.24802",
    number: 2,
    columns: 8,
    rows: 8,
    values: () => (at) => 40 + (at % 8) * 3,
    modality: "OT",
  }));
  writeFileSync(join(folder, "colour.dcm"), colourFile({
    sop: "2.25.2483",
    series: "2.25.24803",
    number: 3,
  }));
  // MIXED is neither a monochrome nor a colour space, PS3.3 C.7.6.3.1.2, so
  // the page cannot draw it and the fault path runs.
  writeFileSync(join(folder, "mixed.dcm"), monoFile({
    sop: "2.25.2484",
    series: "2.25.24804",
    number: 4,
    columns: 8,
    rows: 8,
    values: () => () => 20,
    photometric: "MIXED",
    modality: "OT",
  }));
}

/** The waveform folder: the main series beside one local ECG series. */
function writeWaveform(folder) {
  writeMain(folder);
  // The remote observation's ECG instance doubles as the local one. The
  // folder route reads the same Part 10 object the DICOMweb route serves,
  // so one builder covers both routes.
  writeFileSync(join(folder, "ecg.dcm"), waveformInstance());
}

/** The band folder: the caption fixture and six band fixtures. */
function writeBand(folder) {
  // The AC1 fixture. Stored 20, 40, 40, 80 with intercept -1000, so the
  // modality values are PS3.3 C.11.1's stored * 1 + (-1000), that is
  // -980, -960, -960, -920, and the caption is the exact literal the plan
  // states.
  writeFileSync(join(folder, "ac1.dcm"), monoFile({
    sop: "2.25.24850",
    series: "2.25.248500",
    number: 1,
    columns: 4,
    rows: 1,
    values: () => (at) => [20, 40, 40, 80][at],
    intercept: "-1000",
  }));
  // The band rows. The 2 by 1 domain [0, 256] gives x(v) = v, and the two
  // constant frames of 7 give the constant-span rule. Each is its own
  // series, numbered 2 to 7.
  const bands = [
    ["bandlin", [0, 256], ["100", "101"], "LINEAR"],
    ["bandexact", [0, 256], ["100", "100"], "LINEAR_EXACT"],
    ["bandsig", [0, 256], ["100", "100"], "SIGMOID"],
    ["bandwide", [0, 256], ["100", "401"], "LINEAR"],
    ["bandc7", [7, 7], ["100", "101"], "LINEAR"],
    ["bandc7x", [7, 7], ["57", "100"], "LINEAR_EXACT"],
  ];
  bands.forEach(([name, stored, window, voi], at) => {
    writeFileSync(join(folder, `${name}.dcm`), monoFile({
      sop: `2.25.24851${at}`,
      series: `2.25.248510${at}`,
      number: at + 2,
      columns: 2,
      rows: 1,
      values: () => (column) => stored[column % stored.length],
      window,
      voi,
    }));
  });
}

/** The 4097 by 4096 frame the preview draws and the walk refuses. */
function writeBig(folder) {
  writeFileSync(join(folder, "big.dcm"), monoFile({
    sop: "2.25.2487",
    series: "2.25.24870",
    number: 1,
    columns: 4097,
    rows: 4096,
    values: () => () => 0,
  }));
}

/** The 500 by 400 frame the over-cap freeform is drawn on. */
function writeFree(folder) {
  writeFileSync(join(folder, "free.dcm"), monoFile({
    sop: "2.25.2488",
    series: "2.25.24880",
    number: 1,
    columns: 500,
    rows: 400,
    values: () => (at) => at % 7,
  }));
}

/**
 * The hide case's folders. `gone` is the page under test's one file of two
 * 16 by 16 frames, so the scrub to frame 1 is a grey of its own and the
 * drawn gate opens on its commit. `kept` is the second page's series of
 * three 8 by 8 frames, the census the page under test must return to.
 */
function writeHideGone(folder) {
  writeFileSync(join(folder, "gone.dcm"), monoFile({
    sop: "2.25.24895",
    series: "2.25.248950",
    number: 1,
    columns: 16,
    rows: 16,
    frames: 2,
    values: (frame) => {
      if (frame === 0) return (at) => (at % 16 < 8 ? 5 : 7);
      return (at) => (at % 16 < 4 ? 100 : at % 16 < 12 ? 150 : 250);
    },
    window: ["100", "101"],
  }));
}

function writeHideKept(folder) {
  for (let at = 0; at < 3; at += 1) {
    writeFileSync(join(folder, `kept-${at}.dcm`), monoFile({
      sop: `2.25.24896${at}`,
      series: "2.25.248960",
      number: at + 1,
      columns: 8,
      rows: 8,
      values: () => (pixel) => 30 + at * 10 + (pixel % 8),
    }));
  }
}

/**
 * Five 8 by 8 CT slices 2 mm apart on one frame of reference, a stack the
 * volume worker constructs, so the cell offers the MPR planes. Slice n's
 * stored values are 10 n plus the pixel index. The elements are in
 * ascending tag order, PS3.5 7.1.
 */
function writeMpr(folder) {
  const ct = "1.2.840.10008.5.1.4.1.1.2";
  for (let slice = 1; slice <= 5; slice += 1) {
    const sop = `2.25.248921${slice}`;
    const pixels = Buffer.alloc(8 * 8 * 2);
    for (let at = 0; at < 64; at += 1) pixels.writeUInt16LE(10 * slice + at, at * 2);
    writeFileSync(join(folder, `mpr-${slice}.dcm`), part10(ct, sop, [
      el(0x0008, 0x0016, "UI", uid(ct)),
      el(0x0008, 0x0018, "UI", uid(sop)),
      el(0x0008, 0x0060, "CS", text("CT")),
      el(0x0020, 0x000d, "UI", uid("2.25.248920")),
      el(0x0020, 0x000e, "UI", uid("2.25.248921")),
      el(0x0020, 0x0011, "IS", text("1")),
      el(0x0020, 0x0013, "IS", text(String(slice))),
      el(0x0020, 0x0032, "DS", text(`0\\0\\${2 * (slice - 1)}`)),
      el(0x0020, 0x0037, "DS", text("1\\0\\0\\0\\1\\0")),
      el(0x0020, 0x0052, "UI", uid("2.25.248922")),
      el(0x0028, 0x0002, "US", u16(1)),
      el(0x0028, 0x0004, "CS", text("MONOCHROME2")),
      el(0x0028, 0x0010, "US", u16(8)),
      el(0x0028, 0x0011, "US", u16(8)),
      el(0x0028, 0x0030, "DS", text("1\\1")),
      el(0x0028, 0x0100, "US", u16(16)),
      el(0x0028, 0x0101, "US", u16(16)),
      el(0x0028, 0x0102, "US", u16(15)),
      el(0x0028, 0x0103, "US", u16(0)),
      el(0x0028, 0x1050, "DS", text("100")),
      el(0x0028, 0x1051, "DS", text("200")),
      el(0x0028, 0x1052, "DS", text("0")),
      el(0x0028, 0x1053, "DS", text("1")),
      el(0x0028, 0x1054, "CS", text("HU")),
      el(0x7fe0, 0x0010, "OW", pixels),
    ]));
  }
}

/**
 * The remote DICOMweb instance, the 64 by 64 quadrant frame F-202's display
 * path shows: PS3.3 C.11.2.1.3.2's LINEAR_EXACT centre 127.5 width 255 maps
 * the stored 0, 64, 128, 255 quadrants to the same display bytes. The
 * StudyInstanceUID is required: the route's validation proves the parsed
 * StudyInstanceUID, SeriesInstanceUID and SOP Instance UID against the
 * requested triple, and that validation runs before the Display button
 * enables, so an instance without it is refused and the Display wait would
 * time out naming nothing.
 */
function remoteInstance() {
  return monoFile({
    sop: REMOTE_INSTANCE,
    series: REMOTE_SERIES,
    number: 1,
    columns: 64,
    rows: 64,
    values: () => (at) => [0, 64, 128, 255][(Math.floor(at / 64) >= 32 ? 2 : 0) + (at % 64 >= 32 ? 1 : 0)],
    window: ["127.5", "255"],
    voi: "LINEAR_EXACT",
    study: REMOTE_STUDY,
  });
}

/** One nested sequence with undefined-length items' explicit lengths. */
function wfSequence(group, element, items) {
  return el(group, element, "SQ", Buffer.concat(items.map((bytes) => {
    const head = Buffer.alloc(8);
    head.writeUInt16LE(0xfffe);
    head.writeUInt16LE(0xe000, 2);
    head.writeUInt32LE(bytes.length, 4);
    return Buffer.concat([head, bytes]);
  })));
}

/**
 * The remote waveform instance: three mV lanes, stored 0 at sample 0, 500
 * for the middle, 1000 at the last sample, sensitivity .001, 501 samples at
 * 500 Hz, so PS3.3 C.10.9 gives 0, .5 and 1 mV per lane. The
 * StudyInstanceUID is required: the route's validation proves the parsed
 * study, series and instance before the Display button enables.
 */
function waveformInstance() {
  const channels = ["I", "II", "III"].map((label) => Buffer.concat([
    el(0x3a, 0x203, "SH", text(label)),
    el(0x3a, 0x21a, "US", u16(16)),
    el(0x3a, 0x210, "DS", text("0.001")),
    el(0x3a, 0x212, "DS", text("1")),
    el(0x3a, 0x213, "DS", text("0")),
    wfSequence(0x3a, 0x211, [el(8, 0x100, "SH", text("mV"))]),
  ]));
  const data = Buffer.alloc(501 * 3 * 2);
  for (let at = 0; at < 501; at += 1) {
    for (let channel = 0; channel < 3; channel += 1) {
      data.writeInt16LE(at === 0 ? 0 : at === 500 ? 1000 : 500, (at * 3 + channel) * 2);
    }
  }
  const group = Buffer.concat([
    el(0x3a, 0x0005, "US", u16(3)),
    el(0x3a, 0x0010, "UL", u32(501)),
    el(0x3a, 0x001a, "DS", text("500")),
    el(0x3a, 0x0020, "SH", text("synthetic")),
    wfSequence(0x3a, 0x200, channels),
    el(0x5400, 0x1004, "US", u16(16)),
    el(0x5400, 0x1006, "CS", text("SS")),
    el(0x5400, 0x1010, "OW", data),
  ]);
  return part10("1.2.840.10008.5.1.4.1.1.9.1.2", WF_INSTANCE, [
    el(0x0008, 0x0016, "UI", uid("1.2.840.10008.5.1.4.1.1.9.1.2")),
    el(0x0008, 0x0018, "UI", uid(WF_INSTANCE)),
    el(0x0008, 0x0060, "CS", text("ECG")),
    el(0x0008, 0x103e, "LO", text("Histogram waveform synthetic")),
    el(0x0020, 0x000d, "UI", uid(WF_STUDY)),
    el(0x0020, 0x000e, "UI", uid(WF_SERIES)),
    wfSequence(0x5400, 0x0100, [group]),
  ]);
}

// ---------------------------------------------------------------------------
// Observation machinery.

/**
 * The caption, note and both data attributes, read in one pass. The element
 * ids are inline because Playwright serializes this function's source into
 * the page, where the Node side's own bindings do not exist.
 */
function panelState() {
  return {
    caption: document.getElementById("histogram-caption").textContent,
    note: document.getElementById("histogram-note").textContent,
    counts: document.getElementById("histogram").dataset.histogramCounts || "",
    band: document.getElementById("histogram-band").dataset.histogramBand || "",
    aria: document.getElementById("histogram").getAttribute("aria-label") || ""
  };
}

/**
 * The viewport's window as the page exposes it, the override a W/L drag
 * commits or else the shown window the frame was drawn at, read in one
 * pass. Recorded before and after the band drag so a band that did not
 * move is told apart from a window that did not move.
 */
function shownWindowState() {
  const vp = activeViewport();
  const win = (vp && (vp.overrideWindow || vp.shownWindow)) || null;
  return win ? { center: win.center, width: win.width, fn: win.fn, from: win.from || "" } : null;
}

/**
 * One graph wait that observes the trigger's own commit. The counts must be
 * present, and when `previous` carries the panel state the trigger
 * inherited, the caption or the counts must differ from it, since a bare
 * counts wait returns a panel an earlier trigger drew. Where the case
 * expects a specific caption or band, `wanted` names it and the wait
 * returns once the panel shows it, which covers a redraw whose counts and
 * caption equal the ones it inherited.
 */
async function waitForGraph(page, previous = null, wanted = null) {
  await page.waitForFunction((state) => {
    const counts = document.getElementById("histogram").dataset.histogramCounts || "";
    if (!counts) return false;
    const caption = document.getElementById("histogram-caption").textContent;
    if (state && state.wanted) {
      if (state.wanted.caption && caption === state.wanted.caption) return true;
      if (state.wanted.band && (document.getElementById("histogram-band").dataset.histogramBand || "") === state.wanted.band) return true;
    }
    if (!state || !state.previous) return true;
    return caption !== state.previous.caption || counts !== state.previous.counts;
  }, { previous, wanted });
  return page.evaluate(panelState);
}

/**
 * One note wait on the same rule. A refusal note stays until the next note
 * replaces it, so when `previous` carries the inherited panel state the
 * note must differ from it, not merely exist.
 */
async function waitForNote(page, previous = null) {
  await page.waitForFunction((state) => {
    const note = document.getElementById("histogram-note").textContent;
    if (!note) return false;
    return !state || note !== state.note;
  }, previous);
  return page.evaluate(panelState);
}

/**
 * One page whose /histogram and /preview routes are under the suite's
 * control. `holdHistogram(match)` holds the next matching /histogram request
 * unfulfilled until `releaseHeld`, `armBadReply` answers the next one with a
 * 255-entry counts array, and `holdPreview(frame)` holds every /preview for
 * frame `frame` unfulfilled until `releasePreview` drains them, so no grey
 * for that frame can reach the page while the hold is armed. Every
 * /histogram request's X-Ocelli-Frame and X-Ocelli-File headers are recorded
 * in `seen.asks`, so a failure names the frame it was for. Every other
 * request passes through and is recorded.
 * `holdFirst`, when given, is installed as the hold matcher before the
 * folder load, so an ask the page sends while opening the folder is the
 * held one rather than the next ask after the load.
 */
async function observedPage(browser, url, folder, holdFirst = null, named = false) {
  const page = await newRemoteObservationPage(browser, { viewport: { width: 1400, height: 900 } });
  page.setDefaultTimeout(30000);
  const seen = { requests: 0, replies: [], held: 0, asks: [] };
  // The page errors the Display diagnostics name when a wait fails.
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  let holdMatch = holdFirst;
  let heldRoute = null;
  let badArmed = false;
  let failArmed = false;
  let previewFrame = null;
  let previewRoutes = [];
  await page.route("**/histogram", async (route) => {
    const request = route.request();
    const headers = request.headers();
    seen.requests += 1;
    seen.asks.push({ frame: headers["x-ocelli-frame"] || "", file: headers["x-ocelli-file"] || "" });
    if (heldRoute === null && holdMatch && holdMatch(request)) {
      holdMatch = null;
      heldRoute = route;
      seen.held += 1;
      return;
    }
    if (failArmed) {
      failArmed = false;
      await route.fulfill({ status: 503, contentType: "text/plain; charset=utf-8", body: "" });
      return;
    }
    if (badArmed) {
      badArmed = false;
      await route.fulfill({
        status: 200,
        contentType: "application/json; charset=utf-8",
        body: JSON.stringify({
          shape: "image", frame: 0, bins: 256,
          counts: Array.from({ length: 255 }, () => 0),
          min: 0, max: 0, width: 0, unit: "HU", count: 0,
          padding_excluded: 0, text: "HU, min 0, max 0, bin 0, 0 values"
        })
      });
      return;
    }
    const response = await route.fetch();
    seen.replies.push({
      status: response.status(),
      source: response.headers()["x-ocelli-source"] || "",
      provider: response.headers()["x-ocelli-statistics-provider"],
      body: response.status() === 200 ? await response.text() : ""
    });
    await route.fulfill({ response });
  });
  await page.route("**/preview", async (route) => {
    const frame = route.request().headers()["x-ocelli-frame"];
    if (previewFrame !== null && frame === previewFrame) {
      previewRoutes.push(route);
      return;
    }
    const response = await route.fetch();
    await route.fulfill({ response });
  });
  await page.goto(url);
  if (named && !await page.locator("body").evaluate(body => body.classList.contains("no-inspector"))) {
    await page.locator(imageHistogramControl).click();
  }
  await page.locator("#folder").setInputFiles(folder);
  await page.waitForFunction(() => (document.getElementById("status").textContent || "").includes("series"));
  await page.waitForFunction(() => {
    const vp = activeViewport();
    return Boolean(vp && vp.imageWidth && vp.scale);
  });
  const inspector = named && await openHistogramInspector(page, url);
  return {
    page,
    seen,
    errors,
    inspector,
    holdHistogram(match) {
      holdMatch = match;
    },
    armBadReply() {
      badArmed = true;
    },
    armServerError() {
      failArmed = true;
    },
    holdPreview(frame) {
      previewFrame = String(frame);
      previewRoutes = [];
    },
    /**
     * Releases the held reply. `mark`, when given, rewrites the 200 body
     * before it is fulfilled, so the released reply carries counts that
     * differ from what a correct commit drew and a row can tell a real
     * drop from a same-data commit. `status`, when given, answers the
     * held ask with that status and an empty body instead of fetching
     * the upstream's reply, the 410 an id the beacon forgot reads.
     */
    async releaseHeld(mark, status = 0) {
      const route = heldRoute;
      heldRoute = null;
      if (route) {
        if (status) {
          seen.replies.push({ status, source: "", body: "" });
          await route.fulfill({ status, contentType: "text/plain; charset=utf-8", body: "" });
          return;
        }
        const response = await route.fetch();
        const record = {
          status: response.status(),
          source: response.headers()["x-ocelli-source"] || "",
          provider: response.headers()["x-ocelli-statistics-provider"],
          body: response.status() === 200 ? await response.text() : ""
        };
        seen.replies.push(record);
        if (mark && record.status === 200) {
          const reply = JSON.parse(record.body);
          mark(reply);
          record.body = JSON.stringify(reply);
          const headers = { ...response.headers() };
          delete headers["content-length"];
          delete headers["content-type"];
          delete headers["content-encoding"];
          delete headers["transfer-encoding"];
          await route.fulfill({ status: record.status, contentType: "application/json; charset=utf-8", headers, body: record.body });
          return;
        }
        await route.fulfill({ response });
      }
    },
    async releasePreview() {
      previewFrame = null;
      const routes = previewRoutes;
      previewRoutes = [];
      for (const route of routes) {
        const response = await route.fetch();
        await route.fulfill({ response });
      }
    }
  };
}

/** A drag in sixteenths of the canvas box, the tools' own mapping. */
async function dragCanvas(page, from, to) {
  const box = await page.evaluate(() => {
    const vp = activeViewport();
    const rect = vp.dom.canvas.getBoundingClientRect();
    return { left: rect.left, top: rect.top, width: rect.width, height: rect.height };
  });
  const ax = box.left + (box.width * from[0]) / 16;
  const ay = box.top + (box.height * from[1]) / 16;
  const bx = box.left + (box.width * to[0]) / 16;
  const by = box.top + (box.height * to[1]) / 16;
  await page.mouse.move(ax, ay);
  await page.mouse.down();
  await page.mouse.move((ax + bx) / 2, (ay + by) / 2, { steps: 4 });
  await page.mouse.move(bx, by, { steps: 4 });
  await page.mouse.up();
}

async function openFolder(page, folder) {
  await page.locator("#folder").setInputFiles(folder);
  await page.waitForFunction(() => (document.getElementById("status").textContent || "").includes("series"));
  await page.waitForFunction(() => {
    const vp = activeViewport();
    return Boolean(vp && vp.imageWidth && vp.scale);
  });
}

/** Wait until `seen.held` reaches `count` held asks, the replies AC9 races. */
async function awaitHeld(page, seen, count) {
  for (let tick = 0; tick < 200 && seen.held < count; tick += 1) await page.waitForTimeout(50);
  if (seen.held < count) throw new Error(`only ${seen.held} of ${count} asks were held in flight`);
}

/**
 * The panel's own quiescence, then a bounded read, in the shape F-275's S1
 * repair gave the series-window negatives. The wait is on the page's state,
 * not a clock: `timer === 0` says no settle is pending, and `issued === null`
 * says no ask is in flight, so any ask a wrong trigger scheduled has been
 * sent and answered before the caller reads the request counter, and a slow
 * machine delays the predicate, it cannot pass it early. While a reply is
 * deliberately held in flight, `held` keeps the wait anchored on the timer
 * and the issued token the hold explains, so a fresh ask a wrong
 * implementation sent still blocks the predicate until it resolves.
 */
async function panelSettled(page, held = false) {
  const issued = held ? await page.evaluate(() => histogram.issued) : null;
  await page.waitForFunction(
    (inFlight) => histogram.timer === 0
      && (histogram.issued === null || (inFlight && histogram.issued === inFlight.issued)),
    held ? { issued } : null,
    { timeout: 8000 }
  );
  return page.evaluate(panelState);
}

/**
 * The refusal diagnostics a failed Display wait names: the #remote-state
 * sentence and remoteDisplayBusy read in one page pass, collected the way
 * remote-display.mjs's state helper collects its context, plus the pageerror
 * list the observed page accumulated since it opened.
 */
async function remoteDiagnostics(page, errors) {
  const state = await page.evaluate(() => ({
    state: document.querySelector("#remote-state")?.textContent ?? "",
    busy: remoteDisplayBusy
  })).catch(() => null);
  const line = state
    ? `#remote-state ${JSON.stringify(state.state)}, remoteDisplayBusy ${state.busy}`
    : "#remote-state and remoteDisplayBusy unreadable";
  return `${line}, page errors ${JSON.stringify(errors)}`;
}

/**
 * F-202's DICOMweb flow on the folder page: open the panel, walk the list,
 * fetch the instance, then Display. The panel open is a toggle, so an open
 * panel is left alone, and a list left at the instances needs Back first.
 * When the Display waits fail, the throw names the panel's refusal: the
 * #remote-state sentence, remoteDisplayBusy and the pageerror list, so the
 * next failure names the refusal instead of timing out silently.
 */
async function displayRemote(page, errors, study = REMOTE_STUDY, series = REMOTE_SERIES, instance = REMOTE_INSTANCE) {
  await page.waitForSelector("#source-dicomweb", { state: "visible" });
  const open = await page.evaluate(() => !document.getElementById("remote").hidden);
  if (!open) await page.click("#source-dicomweb");
  const back = page.locator("#remote-list button", { hasText: "Back to studies" });
  if (await back.count()) await back.first().click();
  await page.locator("#remote-list button", { hasText: study }).first().click();
  await page.locator("#remote-list button", { hasText: series }).first().click();
  await page.locator("#remote-list button", { hasText: instance }).first().click();
  try {
    await page.waitForFunction(() => !document.getElementById("remote-display").disabled);
    await page.click("#remote-display");
    await page.waitForFunction(() => Boolean(activeViewport() && activeViewport().remoteDisplayed));
  } catch (error) {
    throw new Error(`Display did not show the remote frame: ${await remoteDiagnostics(page, errors)}`, { cause: error });
  }
}

// ---------------------------------------------------------------------------
// The main folder.

const AC1_CAPTION = "Image, 1 / 1, HU, min -980, max -920, bin 0.234375, 4 values";
const FRAME0_CAPTION = "Image, 1 / 2, HU, min 5, max 7, bin 0.0078125, 256 values";
const FRAME1_CAPTION = "Image, 2 / 2, HU, min 100, max 250, bin 0.5859375, 256 values";
const TOO_LARGE_IMAGE = "This image is larger than the 4096 by 4096 sample walk limit, so there is no histogram.";
const TOO_LARGE_REGION = "This region is larger than the 4096 by 4096 sample walk limit, or above the freeform work cap, so there is no histogram.";
const COLOUR_NOTE = "Histograms are available on monochrome images. This image is colour.";
const FAULT_NOTE = "This image cannot be drawn, so there is no histogram.";
const REMOTE_NOTE = "Histograms are not available on the remote frame.";
const MPR_NOTE = "Histograms are not available in an MPR mode, because the volume worker draws the plane.";
const WAVEFORM_NOTE = "Not available on a waveform.";
const REMOTE_SHOWN = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";
const REMOTE_STUDY = "2.25.248901";
const REMOTE_SERIES = "2.25.248902";
const REMOTE_INSTANCE = "2.25.248903";
const WF_STUDY = "2.25.248911";
const WF_SERIES = "2.25.248912";
const WF_INSTANCE = "2.25.248913";

async function openHistogramInspector(page, url) {
  const button = page.locator(imageHistogramControl);
  await page.locator("body.no-inspector").waitFor({ state: "attached" });
  await page.waitForFunction(() => {
    const vp = activeViewport();
    return Boolean(vp.paintedImage && vp.paintedImage === currentImage(vp) && vp.paintedRaster);
  });
  const control = await observeImagesControl(page, url, page, imageHistogramControl);
  await button.click();
  await page.locator("body.no-inspector").waitFor({ state: "detached" });
  await page.locator("#histogram").waitFor({ state: "visible" });
  return { control, states: ["closed", "open"] };
}

async function paintedHistogram(page, frame) {
  const witness = await page.waitForFunction(frame => {
    const vp = activeViewport();
    const image = currentImage(vp);
    const canvas = document.getElementById("histogram");
    if (!image || vp.paintedImage !== image || !vp.paintedRaster || vp.remoteDisplayed || vp.mprMode ||
        image.frame !== frame || !canvas?.dataset.histogramCounts) return null;
    const { width, height } = canvas;
    const context = canvas.getContext("2d");
    const pixels = context.getImageData(0, 0, width, height).data;
    const heights = Array.from({ length: width }, (_, x) => {
      let opaque = 0;
      for (let y = 0; y < height; y += 1) {
        if (pixels[(y * width + x) * 4 + 3] === 255) opaque += 1;
      }
      return opaque;
    });
    return {
      identity: [image.file.name, image.info.seriesUid, image.info.sopInstanceUid, image.frame],
      visible: canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }), extent: [width, height],
      caption: document.getElementById("histogram-caption").textContent,
      aria: canvas.getAttribute("aria-label"), note: document.getElementById("histogram-note").textContent,
      counts: canvas.dataset.histogramCounts, heights,
    };
  }, frame);
  try { return await witness.jsonValue(); } finally { await witness.dispose(); }
}

async function observePaddedStatistics(url, chromium, folder, expectedProvider) {
  return withBrowser(chromium, async browser => {
    const { page, seen } = await observedPage(browser, url, folder);
    const image = await waitForGraph(page);
    // PS3.3 C.11.1 and C.7.5.1.1.2. Each row has four padding
    // samples, six stored ones and six stored threes. 2s-8 gives 96
    // values of -6 and 96 of -2 after excluding 64 padding samples.
    const expectedBins = Array.from({ length: 256 }, (_, i) => i === 0 || i === 255 ? 96 : 0);
    const check = (shape) => {
      const row = seen.replies.find(entry => entry.status === 200 && JSON.parse(entry.body).shape === shape);
      const reply = JSON.parse(row?.body ?? "{}");
      assert.deepEqual([row?.provider, reply.min, reply.max, reply.width, reply.count, reply.padding_excluded],
        [expectedProvider, -6, -2, 1 / 64, 192, 64]);
      assert.deepEqual(reply.counts, expectedBins);
    };
    check("image");
    await viewerAction(page.locator("#tool-rect"), "click");
    const response = page.waitForResponse(reply => new URL(reply.url()).pathname === "/measure" &&
      reply.request().headers()["x-ocelli-shape"] === "rectangle")
      .then(async reply => [reply.headers()["x-ocelli-statistics-provider"], await reply.json()]);
    const [a, b] = await page.evaluate(() => [
      imageToClient(activeViewport(), {x: .25, y: .25}),
      imageToClient(activeViewport(), {x: 15.75, y: 15.75}),
    ]);
    await page.mouse.move(a.x, a.y);
    await page.mouse.down();
    await page.mouse.move(b.x, b.y, { steps: 5 });
    await page.mouse.up();
    const [provider, { stats }] = await response;
    assert.deepEqual([provider, stats.count, stats.mean, stats.sd, stats.min, stats.max, stats.padding_excluded, stats.unit],
      [expectedProvider, 192, -4, 2, -6, -2, 64, "HU"]);
    await page.waitForFunction(text => document.querySelector("#marks .mark-main")?.title.includes(text), stats.text);
    await page.locator("#sidebar-tab-view").click();
    const region = await waitForGraph(page, image);
    check("rectangle");
    const before = seen.requests;
    await chooseFilterControl(page, "image-filter", 2);
    await page.waitForFunction(() => activeViewport()?.grey?.filterCode === ((2 << 8) | 100));
    await panelSettled(page);
    const after = await page.evaluate(panelState);
    assert.equal(after.counts, region.counts);
    assert.equal(seen.requests, before);
    await page.locator("#sidebar-tab-annotations").click();
    assert((await page.locator("#marks .mark-main").getAttribute("title"))?.includes(stats.text));
    console.log(`F-128 ${expectedProvider}: exact modality histogram and displayed ROI survived display filtering`);
  });
}

async function observeMain(url, chromium, folder, named = null) {
  return withBrowser(chromium, async (browser) => {
    // stale. Frame 0's first reply is held while the page scrubs to frame 1.
    // The matcher is armed before the folder load and matches frame 0's ask
    // by its X-Ocelli-Frame header, so frame 0's first ask is the held one
    // and frame 1's own ask passes. Armed after the load, the hold would
    // trap frame 1's ask instead, because frame 0's first ask has already
    // gone out and returned by then, and frame 1 could never draw.
    const view = await observedPage(browser, url, folder,
      (request) => request.headers()["x-ocelli-frame"] === "0", Boolean(named));
    const { page, seen } = view;
    const live = named && {};
    // The held ask is frame 0's first one, confirmed in flight before the
    // scrub, so the released reply is frame 0's whatever the relative
    // timing of the load and the 300 ms settle window.
    await awaitHeld(page, seen, 1);
    await page.keyboard.press("ArrowDown");
    const second = await waitForGraph(page);
    if (second.caption !== FRAME1_CAPTION) throw new Error(`frame 1's caption read ${second.caption}`);
    const provider = process.env.OCELLI_F128_EXPECT_PROVIDER ??
      (process.env.OCELLI_F262_EQUIPPED === "1" ? "gpu" : null);
    if (provider) {
      const reply = seen.replies.find(row => row.status === 200 && JSON.parse(row.body).frame === 1);
      if (!reply || reply.provider !== provider) {
        throw new Error(`the Folder histogram must complete on the ${provider}`);
      }
    }
    if (live) live.second = await paintedHistogram(page, 1);
    await view.releaseHeld();
    await panelSettled(page);
    const kept = await page.evaluate(panelState);
    if (kept.caption !== second.caption || kept.counts !== second.counts) {
      throw new Error("the stale frame 0 reply committed over frame 1");
    }
    if (live) live.heldImage = await paintedHistogram(page, 1);
    // A settled scrub back to frame 0 asks again and reads held. Frame 1's
    // graph is on the panel at the trigger, so the wait is on a panel that
    // differs from it, not on counts being present.
    await page.keyboard.press("ArrowUp");
    const first = await waitForGraph(page, second);
    if (first.caption !== FRAME0_CAPTION) throw new Error(`frame 0's caption read ${first.caption}`);
    if (first.aria !== first.caption) throw new Error("the caption is not the bars' aria-label");
    if (live) live.first = await paintedHistogram(page, 0);
    const firstReply = seen.replies[seen.replies.length - 1];
    if (firstReply.source !== "held") throw new Error(`the settled scrub read ${firstReply.source}, not held`);
    const frame0Counts = first.counts;
    // Hold frame 1 across a round trip to frame 0. The old reply must
    // not overwrite a new settlement on frame 1.
    view.holdHistogram(request => request.headers()["x-ocelli-frame"] === "1");
    await page.keyboard.press("ArrowDown");
    await awaitHeld(page, seen, 2);
    await page.evaluate(() => togglePanel("no-inspector"));
    await page.keyboard.press("ArrowUp");
    await page.waitForFunction(() => currentImage(activeViewport()).frame === 0);
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction(() => currentImage(activeViewport()).frame === 1);
    await page.evaluate(() => togglePanel("no-inspector"));
    const again = await waitForGraph(page, first);
    if (again.caption !== FRAME1_CAPTION) throw new Error("fresh frame 1 did not settle");
    await view.releaseHeld(reply => { reply.counts[0] += 1; });
    await panelSettled(page);
    const afterRoundTrip = await page.evaluate(panelState);
    if (afterRoundTrip.counts !== again.counts) {
      throw new Error("an obsolete frame 1 histogram overwrote the fresh frame 1 result");
    }
    await page.keyboard.press("ArrowUp");
    await waitForGraph(page, again);
    // noreask. Seven triggers, no new request, the counts byte-identical.
    const before = seen.requests;
    await viewerAction(page.locator("#invert"), "click");
    await viewerAction(page.locator("#rotate"), "click");
    await viewerAction(page.locator("#flip-h"), "click");
    await page.keyboard.press("=");
    await viewerAction(page.locator("#tool-pan"), "click");
    await dragCanvas(page, [6, 6], [8, 7]);
    await viewerAction(page.locator("#tool-wl"), "click");
    await dragCanvas(page, [6, 6], [8, 8]);
    await panelSettled(page);
    const dragged = await page.evaluate(panelState);
    if (seen.requests !== before) throw new Error(`the seven triggers sent ${seen.requests - before} asks`);
    if (dragged.counts !== frame0Counts) throw new Error("a trigger moved the bars");
    if (dragged.band === first.band) throw new Error("the W/L drag did not move the band");
    await viewerAction(page.locator("#window-list button", { hasText: "Soft tissue" }).first(), "click");
    // The preset sends no ask and moves only the band, so nothing can be
    // waited for. The read is the explicit no-change read on the panel's
    // own quiescence.
    await panelSettled(page);
    const preset = await page.evaluate(panelState);
    if (seen.requests !== before) throw new Error("the preset sent an ask");
    if (preset.counts !== frame0Counts) throw new Error("the preset moved the bars");
    if (preset.band === first.band) throw new Error("the preset did not move the band");
    // deleted. A rectangle's reply is held while the mark is deleted.
    const regionStart = seen.replies.length;
    const regionControl = live && await observeImagesControl(page, url, page, regionHistogramControl);
    await viewerAction(page.locator("#tool-rect"), "click");
    await dragCanvas(page, [2, 2], [8, 8]);
    await page.locator("#sidebar-tab-view").click();
    const regionState = await waitForGraph(page, preset);
    if (!regionState.caption.startsWith("Rectangle,")) throw new Error(`the region caption read ${regionState.caption}`);
    if (live) {
      const response = seen.replies.slice(regionStart).find(entry => entry.status === 200 &&
        JSON.parse(entry.body).shape === "rectangle");
      const { shape, frame, count, counts } = JSON.parse(response.body);
      live.reply = { status: response.status, shape, frame, count, counts };
      live.region = await paintedHistogram(page, 0);
    }
    view.holdHistogram((request) => Boolean(request.postData() && request.postData().length > 0));
    // The second drag starts clear of every mark. A draw press on an
    // existing mark belongs to that mark and page.html's onPointerDown
    // returns before any draft starts, so the earlier placement on the
    // first rectangle's own drawn corner pressed the mark, drew nothing,
    // and no region ask existed for the hold to catch. [10, 3] sits two
    // sixteenths right of the rectangle's edge, outside its 12-pixel hit
    // stroke, so the press begins a draft and the region ask goes out.
    await viewerAction(page.locator("#tool-rect"), "click");
    await dragCanvas(page, [10, 3], [14, 7]);
    // seen.held counts every row's holds, so the wait is on the delta, the
    // drawn rectangle's ask caught by this row's own hold.
    const deletedHeldBefore = seen.held;
    for (let tick = 0; tick < 200 && seen.held <= deletedHeldBefore; tick += 1) {
      await page.waitForTimeout(50);
    }
    if (seen.held <= deletedHeldBefore) throw new Error("the rectangle's ask was not held in flight");
    // Delete the selected mark while its reply is in flight. The deletion
    // deselects, so the image token asks and commits.
    await page.keyboard.press("Delete");
    await page.locator("#sidebar-tab-view").click();
    const imageState = await waitForGraph(page, regionState);
    if (!imageState.caption.startsWith("Image,")) throw new Error(`after delete the caption read ${imageState.caption}`);
    if (live) live.releasedImage = await paintedHistogram(page, 0);
    // The held reply is released with marked counts that would move the
    // bars, so the panel keeping the image graph is the commit check's
    // drop and not a same-data commit.
    await view.releaseHeld((reply) => {
      reply.counts[0] += 1;
    });
    await panelSettled(page);
    const afterRelease = await page.evaluate(panelState);
    if (afterRelease.caption !== imageState.caption || afterRelease.counts !== imageState.counts) {
      throw new Error("the deleted mark's histogram committed");
    }
    if (live) live.afterRelease = await paintedHistogram(page, 0);
    // The row's own end state, read before the length row below takes its
    // baseline: the image graph is the committed token, no ask is in flight
    // and no settle timer is pending, so the length row's assertion counts
    // the length mark alone and nothing this row left behind.
    const rowEnd = await page.evaluate(() => ({
      timer: histogram.timer,
      issued: histogram.issued,
      committed: histogram.committed
    }));
    if (rowEnd.timer !== 0) throw new Error("the deletion row left a settle timer pending");
    if (rowEnd.issued !== null) throw new Error("the deletion row left an ask in flight");
    if (!rowEnd.committed || rowEnd.committed.split("\0")[2] !== "image") {
      throw new Error("the deletion row did not end on the committed image token");
    }
    // A length mark is never a region: drawing one sends no /histogram ask.
    // It runs before the revision row below, while the image token is still
    // the committed one the length draw deduplicates against. The drag starts
    // clear of the first rectangle the deletion row above left on the canvas,
    // whose drawn corner sits at [2, 2]: a press there belongs to that mark,
    // selects it, and the panel asks for the rectangle, the failure this
    // placement avoids.
    const beforeLength = seen.requests;
    await viewerAction(page.locator("#tool-length"), "click");
    await dragCanvas(page, [12, 9], [15, 12]);
    await panelSettled(page);
    if (seen.requests !== beforeLength) throw new Error("a length mark asked for a histogram");
    // AC7's revision half, beside the deletion. A rectangle's first reply
    // is held in flight while the mark is edited: the edit re-asks under
    // the new revision and that fresh reply commits, and the stale reply,
    // released with marked counts that would change the drawn attribute,
    // must drop. A revision guard that only checks existence commits the
    // marked counts over the current region's, visible in the attribute.
    //
    // The drag starts clear of the length mark the previous row drew on the
    // diagonal. Every mark carries a transparent 12-pixel hit stroke, and a
    // draw press on an existing mark belongs to that mark, page.html's
    // onPointerDown returns before any draft starts, so a pressed mark draws
    // nothing and no region ask exists for the hold to catch. The deletion
    // row above starts its own drag clear of the first rectangle for the
    // same reason. The placement below keeps over six sixteenths of
    // clearance from the length's line, which runs y = x - 3 over the
    // twelfth to fifteenth sixteenths, and from its label at the middle of
    // that line and from its handles at its ends while it stays selected.
    const selectedState = () => page.evaluate(() => {
      const note = findNote(selected);
      return note ? { id: note.id, type: note.type, revision: note.revision || 0 } : null;
    });
    const rectBefore = {
      requests: seen.requests,
      held: seen.held,
      selected: await selectedState(),
      issued: await page.evaluate(() => histogram.issued)
    };
    view.holdHistogram((request) => Boolean(request.postData() && request.postData().length > 0));
    await viewerAction(page.locator("#tool-rect"), "click");
    await dragCanvas(page, [10, 3], [14, 7]);
    const rectAfter = {
      requests: seen.requests,
      selected: await selectedState(),
      issued: await page.evaluate(() => histogram.issued)
    };
    // The bounded wait names which happened: the hold took the rectangle's
    // ask, or a request went out that the matcher refused, or no ask was
    // scheduled at all.
    let engaged = false;
    let strayAsk = false;
    for (let tick = 0; tick < 200 && !engaged && !strayAsk; tick += 1) {
      if (seen.held > rectBefore.held) engaged = true;
      else if (seen.requests > rectAfter.requests) strayAsk = true;
      else await page.waitForTimeout(50);
    }
    if (!engaged) {
      const nowState = {
        selected: await selectedState(),
        issued: await page.evaluate(() => histogram.issued),
        committed: await page.evaluate(() => histogram.committed)
      };
      const trail = `selected ${JSON.stringify(rectBefore.selected)} then ${JSON.stringify(rectAfter.selected)} then ${JSON.stringify(nowState.selected)}`
        + `, issued ${JSON.stringify(rectBefore.issued)} then ${JSON.stringify(rectAfter.issued)} then ${JSON.stringify(nowState.issued)}`
        + `, committed ${JSON.stringify(nowState.committed)}`;
      if (strayAsk) {
        const asked = seen.asks.slice(rectBefore.requests).map((ask) => `frame ${ask.frame} of file ${ask.file}`).join(", ");
        throw new Error(`the rectangle's ask was sent and the hold refused it: ${asked}, ${trail}`);
      }
      throw new Error(`no rectangle ask was scheduled in ten seconds: ${trail}`);
    }
    await page.evaluate(() => {
      const vp = activeViewport();
      const shown = displayedImage(vp);
      remeasure(findNote(selected), noteKey(shown), shown);
    });
    const edited = await waitForGraph(page, afterRelease);
    if (!edited.caption.startsWith("Rectangle,")) throw new Error(`the edited mark's caption read ${edited.caption}`);
    await view.releaseHeld((reply) => {
      reply.counts[0] += 1;
    });
    await panelSettled(page);
    const afterEdit = await page.evaluate(panelState);
    if (afterEdit.caption !== edited.caption || afterEdit.counts !== edited.counts) {
      throw new Error("the stale reply for the mark's older revision committed");
    }
    // AC7's mark-identity half. The token names the mark, not just the
    // mark's shape and revision: two rectangles on one frame at the same
    // revision otherwise share a token, so the second selection is
    // deduplicated against the first mark's ask in flight and the first
    // mark's reply commits as the second's. The first rectangle's reply is
    // held, the second is selected while it is held, and the released reply
    // carries marked counts that would change the drawn attribute if it
    // committed: the panel keeps the second mark's own graph. The drags run
    // clear of the length, the edited rectangle above and each other, and
    // the two rectangles differ in area so the second's caption and counts
    // cannot be the first's.
    view.holdHistogram((request) => Boolean(request.postData() && request.postData().length > 0));
    await viewerAction(page.locator("#tool-rect"), "click");
    await dragCanvas(page, [2, 10], [6, 13]);
    // seen.held counts every row's holds, so the wait is on the delta, the
    // first mark's ask caught by this row's own hold.
    const heldBefore = seen.held;
    for (let tick = 0; tick < 200 && seen.held <= heldBefore; tick += 1) {
      await page.waitForTimeout(50);
    }
    if (seen.held <= heldBefore) throw new Error("the first mark's ask was not held in flight");
    const beforeSecond = seen.requests;
    await dragCanvas(page, [10, 10], [13, 14]);
    let secondAsked = false;
    for (let tick = 0; tick < 200 && !secondAsked; tick += 1) {
      if (seen.requests > beforeSecond) secondAsked = true;
      else await page.waitForTimeout(50);
    }
    if (!secondAsked) {
      throw new Error("the second selection was deduplicated against the first mark's ask in flight, so the token does not name the mark");
    }
    const secondRegion = await waitForGraph(page, afterEdit);
    await view.releaseHeld((reply) => {
      reply.counts[0] += 1;
    });
    await panelSettled(page);
    const afterSecond = await page.evaluate(panelState);
    if (afterSecond.caption !== secondRegion.caption || afterSecond.counts !== secondRegion.counts) {
      throw new Error("the first mark's histogram committed over the second's");
    }
    // colour. The colour series refuses client side with no request.
    await page.locator("#series-list button", { hasText: "#3" }).click();
    const colourState = await waitForNote(page);
    if (colourState.note !== COLOUR_NOTE) throw new Error(`the colour note read ${colourState.note}`);
    if (colourState.counts !== "" || colourState.caption !== "") throw new Error("the colour frame kept a graph");
    const colourRequests = seen.requests;
    await panelSettled(page);
    if (seen.requests !== colourRequests) throw new Error("the colour frame sent a request");
    // D1, the refusal half. The colour refusal dropped the committed token
    // with the graph it cleared, so selecting the monochrome series again
    // is a fresh trigger: the graph returns with its own caption and one
    // new ask, and the refusal sentence is gone. A page that left
    // `committed` holding the cleared graph's token deduplicates the
    // return, leaving the colour sentence standing over a CT frame with a
    // valid histogram.
    await page.locator("#series-list button", { hasText: "#1" }).click();
    const revived0 = await waitForGraph(page, colourState);
    if (revived0.caption !== FRAME0_CAPTION) throw new Error(`the shown-again frame's caption read ${revived0.caption}`);
    if (revived0.note !== "") throw new Error(`the returned graph kept the note ${revived0.note}`);
    if (seen.requests !== colourRequests + 1) throw new Error(`the shown-again frame sent ${seen.requests - colourRequests} asks, wanted 1`);
    // D1, the transport half. A 503 on frame 1 clears the panel and the
    // committed token of the graph it replaced, so the scrub back to
    // frame 0 re-asks and its graph returns, where a page that kept the
    // cleared graph's token deduplicated the scrub and left the failure
    // sentence standing over frame 0.
    view.armServerError();
    await page.keyboard.press("ArrowDown");
    const failedState = await waitForNote(page, revived0);
    if (failedState.note !== "the local process did not answer") throw new Error(`the 503 note read ${failedState.note}`);
    if (failedState.counts !== "" || failedState.caption !== "") throw new Error("the 503 kept a graph");
    const failedRequests = seen.requests;
    await page.keyboard.press("ArrowUp");
    const recovered503 = await waitForGraph(page, failedState);
    if (recovered503.caption !== FRAME0_CAPTION) throw new Error(`after the 503 the caption read ${recovered503.caption}`);
    if (recovered503.note !== "") throw new Error(`the graph after the 503 kept the note ${recovered503.note}`);
    if (seen.requests !== failedRequests + 1) throw new Error(`the scrub back sent ${seen.requests - failedRequests} asks, wanted 1`);
    // forget. The scrub series' file is forgotten while frame 0 stays
    // drawn, and the next ask is triggered on that same drawn frame by
    // drawing a rectangle, a region selection. Drawing the rectangle also
    // posts the mark's own /measure through postMeasure, and askMeasure's
    // ensureFile runs before that fetch is issued. With the forgotten id
    // still in filePosts that ensureFile is a map hit and issues no
    // request, but the measure's send would read the 410, and its 410
    // branch would delete the id and re-post the file through ensureFile
    // before or alongside the histogram ask, so the ask went out with the
    // fresh id and read 200, 200. The /measure request is therefore held
    // at a route armed before the drag, so it never reaches the process
    // until released. The hold works at the route, not on the id refresh:
    // the refresh lives in askMeasure's 410 branch after the send returns,
    // and a held send never returns, so between the forget and the release
    // no request can re-post the file. The histogram ask's ensureFile hits
    // the stale id in filePosts, its send reads the 410, and the ask's own
    // re-post through ensureFile re-sends and reads the 200 with
    // X-Ocelli-Source decoded, the re-posted file having no decoded frame
    // of its own yet. The recorder is sliced from the row's baseline, not
    // from the tail, so exactly the ask's two replies are asserted.
    // Releasing the hold then lets the mark's measurement complete: the
    // released send reads the 410 too, and askMeasure's own recovery
    // re-posts and re-measures.
    const forgetBaseline = seen.replies.length;
    await page.evaluate(async () => {
      const image = currentImage(activeViewport());
      const id = filePosts.get(image.file);
      await fetch("/forget", { method: "POST", body: id });
    });
    const heldMeasures = [];
    const holdMeasure = (route) => {
      heldMeasures.push(route);
    };
    await page.route("**/measure", holdMeasure);
    await viewerAction(page.locator("#tool-rect"), "click");
    await dragCanvas(page, [7, 10], [9, 13]);
    const revived = await waitForGraph(page, recovered503);
    const forgetReplies = seen.replies.slice(forgetBaseline);
    const codes = forgetReplies.map((reply) => reply.status);
    if (forgetReplies.length !== 2 || codes[0] !== 410 || codes[1] !== 200) {
      throw new Error(`after a forget the replies were ${codes}`);
    }
    const retrySource = forgetReplies[1].source;
    if (retrySource !== "decoded") throw new Error(`the retry after the 410 read ${retrySource}, not decoded`);
    if (!revived.caption.startsWith("Rectangle,")) throw new Error("the re-posted file did not draw the region ask's retry");
    for (const route of heldMeasures) {
      const response = await route.fetch();
      await route.fulfill({ response });
    }
    await page.unroute("**/measure", holdMeasure);
    await page.waitForFunction(() => {
      const note = findNote(selected);
      return Boolean(note && !note.pending);
    });
    // A graph after the 503 refusal replaces the refusal sentence.
    if (revived.note !== "") throw new Error(`the graph after the 503 kept the note ${revived.note}`);
    // The rectangle's work is done. Deleting it deselects and asks the
    // image token over the re-posted file, which leaves the rows below the
    // image graph and no selection, the state the scrub flow left here
    // before.
    await page.keyboard.press("Delete");
    const repostedImage = await waitForGraph(page, revived);
    if (!repostedImage.caption.startsWith("Image,")) throw new Error(`after the region ask the image graph read ${repostedImage.caption}`);
    // cells. Two cells, the graph follows the active one. The forget row
    // above never leaves the scrub series' first frame, and the page
    // remembers each series' last shown index for the life of the open (the
    // positions map in page.html, written by showIndex, read back by
    // loadSeries and cleared only on a folder open), so every reload below,
    // the reset and the bad-reply scrubs read the FRAME0_CAPTION literal
    // deterministically.
    await page.locator("#series-list button", { hasText: "#1" }).click();
    // The reload can be deduplicated against the committed token, so this
    // is a no-change read on the panel's own quiescence, and the read is
    // the state the cell switch below inherits.
    await panelSettled(page);
    const cell0 = await page.evaluate(panelState);
    await page.evaluate(() => setLayout(2, 1));
    await page.waitForFunction(() => Boolean(viewports[1] && viewports[1].imageWidth));
    await page.evaluate(() => setActive(1));
    const cell1 = await waitForGraph(page, cell0);
    if (cell1.caption === first.caption) throw new Error("cell 1 kept cell 0's caption");
    // A series selection into the active cell moves the graph.
    await page.locator("#series-list button", { hasText: "#1" }).click();
    const reloaded = await waitForGraph(page, cell1);
    if (reloaded.caption !== first.caption) throw new Error(`the series reload read ${reloaded.caption}`);
    // The reset leaves cell 0, whose graph returns from its own ask. The
    // reload after the reset carries the token the series reload above
    // committed, so the ask can be deduplicated and the redraw reads the
    // same counts and caption it inherited. The read is the explicit
    // no-change read on the panel's own quiescence.
    await page.evaluate(() => resetViewports());
    await page.locator("#series-list button", { hasText: "#1" }).click();
    await panelSettled(page);
    const reset = await page.evaluate(panelState);
    if (reset.caption !== first.caption) throw new Error(`after the reset the caption read ${reset.caption}`);
    // bad reply. A reply whose counts length is not its own bins is refused,
    // not drawn from, and the graph returns on the other frame.
    view.armBadReply();
    await page.keyboard.press("ArrowDown");
    const refused = await waitForNote(page, reset);
    if (refused.note !== "the histogram reply is not usable") throw new Error(`the bad reply note read ${refused.note}`);
    if (refused.counts !== "") throw new Error("the bad reply was drawn from");
    await page.keyboard.press("ArrowUp");
    const recovered = await waitForGraph(page);
    if (recovered.counts !== frame0Counts) throw new Error("the graph did not return after the bad reply");
    // A graph after the bad-reply refusal replaces the refusal sentence.
    if (recovered.note !== "") throw new Error(`the graph after the bad reply kept the note ${recovered.note}`);
    // fault. The MIXED frame cannot be drawn: the panel clears and says so,
    // and no request goes out for it.
    await page.locator("#series-list button", { hasText: "#4" }).click();
    const fault = await waitForNote(page, refused);
    if (fault.note !== FAULT_NOTE) throw new Error(`the fault note read ${fault.note}`);
    if (fault.counts !== "" || fault.caption !== "") throw new Error("the fault kept a graph");
    const faultRequests = seen.requests;
    await panelSettled(page);
    if (seen.requests !== faultRequests) throw new Error("the faulted frame sent a request");
    // The graph returns on a drawable frame.
    await page.locator("#series-list button", { hasText: "#1" }).click();
    const restored = await waitForGraph(page);
    if (restored.counts !== frame0Counts) throw new Error("the graph did not return after the fault");
    // A graph after the fault refusal replaces the refusal sentence.
    if (restored.note !== "") throw new Error(`the graph after the fault kept the note ${restored.note}`);
    // settled. AC6's second scenario runs inside the held preview. Frame 1
    // is drawn at the preset window first, its reply held in flight; the
    // scrub back to frame 0 draws; the W/L drag moves the panel to an
    // override window, so every fetch for frame 1 at the new key, the
    // prefetch's and the draw's own, hangs on the held preview, and no grey
    // for frame 1 can commit until the release. Frame 0's redraw at the
    // dragged window passes the hold and its ask is deduplicated. Then the
    // page scrubs to frame 1, frame 1 is current with its grey pending
    // behind frame 0's, and releasing the held reply drops it on the
    // drawn-image check, so it never commits while frame 1's grey is
    // pending. The panel is then hidden and shown with ] with nothing in
    // flight: issued is null and committed names frame 0, so the toggles'
    // token for the undrawn frame differs from both and only the drawn
    // gate keeps the count at zero. Then the preview releases, frame 1's
    // grey commits, and the commit sends exactly one held ask whose
    // caption names frame 1.
    const settledHeldBefore = seen.held;
    view.holdHistogram((request) => request.headers()["x-ocelli-frame"] === "1");
    await page.keyboard.press("ArrowDown");
    for (let tick = 0; tick < 200 && seen.held <= settledHeldBefore; tick += 1) {
      await page.waitForTimeout(50);
    }
    if (seen.held <= settledHeldBefore) throw new Error("frame 1's ask was not held in flight");
    await page.keyboard.press("ArrowUp");
    view.holdPreview(1);
    await viewerAction(page.locator("#tool-wl"), "click");
    await dragCanvas(page, [6, 6], [8, 8]);
    // F-280. The drag commits on its preview reply, not on the gesture, so
    // the scrub waits for the committed override before it lands.
    await page.waitForFunction(() => Boolean(activeViewport().overrideWindow));
    await panelSettled(page, true);
    await page.keyboard.press("ArrowDown");
    await panelSettled(page, true);
    // The held reply for frame 1 arrives while frame 1 is current but its
    // grey is still pending behind frame 0's: the drawn-image check drops
    // it and the panel keeps frame 0's graph.
    await view.releaseHeld();
    await panelSettled(page);
    const dropped = await page.evaluate(panelState);
    if (dropped.caption !== restored.caption || dropped.counts !== restored.counts) {
      throw new Error("frame 1's held reply committed while frame 1's grey was pending");
    }
    // The toggles run with nothing in flight: issued is null and committed
    // names frame 0, so the toggles' token for the undrawn frame differs
    // from both, and only the drawn gate can keep the count at zero. With
    // the held reply still in flight the token would equal issued and the
    // dedupe would explain the zero count instead of the gate.
    const settledBefore = seen.requests;
    await page.keyboard.press("]");
    await page.keyboard.press("]");
    await panelSettled(page);
    if (seen.requests !== settledBefore) {
      const asked = seen.asks.slice(settledBefore).map((ask) => `frame ${ask.frame} of file ${ask.file}`).join(", ");
      throw new Error(`an ask was sent for an undrawn frame: ${asked}`);
    }
    const repliesBefore = seen.replies.length;
    const commitHeldBefore = seen.held;
    view.holdHistogram(() => true);
    await view.releasePreview();
    for (let tick = 0; tick < 200 && seen.held <= commitHeldBefore; tick += 1) {
      await page.waitForTimeout(50);
    }
    if (seen.held <= commitHeldBefore) throw new Error("the settled commit's ask was not held in flight");
    const held = await page.evaluate(panelState);
    if (held.caption !== restored.caption || held.counts !== restored.counts) {
      throw new Error("the held preview's commit changed the panel before its reply");
    }
    await view.releaseHeld();
    // Frame 0's graph is still on the panel through the held preview, so
    // the wait is on the panel frame 1's commit draws over it.
    const settled = await waitForGraph(page, restored);
    if (seen.requests !== settledBefore + 1) {
      const asked = seen.asks.slice(settledBefore).map((ask) => `frame ${ask.frame} of file ${ask.file}`).join(", ");
      throw new Error(`the settled commit sent ${seen.requests - settledBefore} asks, wanted 1: ${asked}`);
    }
    const fresh = seen.replies[seen.replies.length - 1];
    if (seen.replies.length !== repliesBefore + 1 || fresh.source !== "held") {
      throw new Error(`the settled ask read ${fresh.source}, not held`);
    }
    if (!settled.caption.startsWith("Image, 2 / 2,")) throw new Error(`the settled caption read ${settled.caption}`);
    const packet = live && await named({
      imageControl: view.inspector.control, inspector: view.inspector.states, regionControl, ...live,
    });
    await page.close();
    return { first, settled, ...(packet && { packet }) };
  });
}

// ---------------------------------------------------------------------------
// The band folder: the caption literal and the edges per VOI function.

async function observeBand(url, chromium, folder) {
  return withBrowser(chromium, async (browser) => {
    const page = await newRemoteObservationPage(browser, { viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(30000);
    await page.goto(url);
    await openFolder(page, folder);
    const wanted = [
      ["#1", AC1_CAPTION, ""],
      ["#2", "", "LINEAR,49.50,149.50"],
      ["#3", "", "LINEAR_EXACT,50.00,150.00"],
      ["#4", "", "SIGMOID,50.00,150.00"],
      ["#5", "", "LINEAR,0.00,256.00"],
      ["#6", "", "LINEAR,256.00,256.00"],
      ["#7", "", "LINEAR_EXACT,0.00,256.00"],
    ];
    const seen = [];
    let previous = null;
    for (const [row, caption, band] of wanted) {
      await page.locator("#series-list button", { hasText: row }).click();
      // Each row after the first inherits the previous row's graph, so the
      // wait is on a panel that differs from it, with the row's own
      // expected caption or band as the value the wait may return on. The
      // expected value covers the rows whose counts and caption equal the
      // inherited ones and only the band moves.
      const state = await waitForGraph(page, previous, caption ? { caption } : { band });
      previous = state;
      seen.push(state);
      if (caption && state.caption !== caption) throw new Error(`${row}: the caption read ${state.caption}`);
      if (band && state.band !== band) throw new Error(`${row}: the band read ${state.band}`);
      if (!state.counts) throw new Error(`${row}: no bars were drawn`);
      if (state.aria !== state.caption) throw new Error(`${row}: the caption is not the bars' aria-label`);
    }
    // The band moves with a W/L drag while the bars' counts stay. Row #7 is
    // still shown, the constant 7 frame at window 57/100, LINEAR_EXACT,
    // whose band reads 0.00 and 256.00. Both edges already sit on the
    // canvas edges and the constant-span rule keeps an edge below the one
    // value at 0 and an edge above it at 256, so a widening drag redraws
    // the same string while the window moves. The drag narrows the window
    // instead, the lower edge rises above 7, and the left edge lifts to
    // 256.00. The wait is on the band itself, bounded by the page's default
    // timeout, because the repaint rides the live drag's trial grey and the
    // commit redraw, both asynchronous, where a fixed settle races them.
    const before = await page.evaluate(panelState);
    const windowBefore = await page.evaluate(shownWindowState);
    await viewerAction(page.locator("#tool-wl"), "click");
    await dragCanvas(page, [2, 0], [0, 0]);
    try {
      await page.waitForFunction((band) => {
        const now = document.getElementById("histogram-band").dataset.histogramBand || "";
        return now !== band && now !== "";
      }, before.band);
    } catch {
      const windowAfter = await page.evaluate(shownWindowState);
      throw new Error(`the W/L drag did not move the band: the window read ${JSON.stringify(windowBefore)} before the drag and ${JSON.stringify(windowAfter)} after it`);
    }
    const state = await page.evaluate(panelState);
    const windowAfter = await page.evaluate(shownWindowState);
    if (state.counts === "") throw new Error("the drag cleared the bars");
    await page.close();
    return { rows: seen, windowBefore, windowAfter };
  });
}

// ---------------------------------------------------------------------------
// The cap folders and the freeform.

async function observeBig(url, chromium, folder) {
  return withBrowser(chromium, async (browser) => {
    const page = await newRemoteObservationPage(browser, { viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(60000);
    await page.goto(url);
    await openFolder(page, folder);
    const state = await waitForNote(page);
    if (state.note !== TOO_LARGE_IMAGE) throw new Error(`the big frame note read ${state.note}`);
    if (state.counts !== "") throw new Error("the big frame drew bars");
    await page.close();
    return state;
  });
}

async function observeFree(url, chromium, folder) {
  return withBrowser(chromium, async (browser) => {
    const page = await newRemoteObservationPage(browser, { viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(60000);
    await page.goto(url);
    await openFolder(page, folder);
    // The frame's own image histogram walks fine.
    const image = await waitForGraph(page);
    if (!image.counts) throw new Error("the 500 by 400 frame's own histogram did not draw");
    // A 4000-point freeform over a 400 by 300 box: the bounding box holds
    // 120000 samples and 120000 * 4000 is above the freeform work cap,
    // 268435456.
    await page.evaluate(() => {
      const vp = activeViewport();
      const shown = displayedImage(vp);
      const key = noteKey(shown);
      const points = [];
      const corners = [[0, 0], [400, 0], [400, 300], [0, 300]];
      const perEdge = 1000;
      for (let edge = 0; edge < 4; edge += 1) {
        const [x0, y0] = corners[edge];
        const [x1, y1] = corners[(edge + 1) % 4];
        for (let step = 0; step < perEdge; step += 1) {
          points.push({ x: x0 + ((x1 - x0) * step) / perEdge, y: y0 + ((y1 - y0) * step) / perEdge });
        }
      }
      addNote({ type: "contour", points, color: currentColor }, key, shown);
    });
    const state = await waitForNote(page);
    if (state.note !== TOO_LARGE_REGION) throw new Error(`the freeform note read ${state.note}`);
    await page.close();
    return state;
  });
}

// ---------------------------------------------------------------------------
// The pagehide case. F-226's contract says the beacon forgets every file
// the page posted and nothing is posted after it, so an ask already out
// must never re-post on its 410. F-248 adds the panel's own settle-cancel
// rule: a settle timer pending when the pagehide lands dies with the page,
// so no ask follows the beacon at all.

async function observeHide(url, chromium, goneFolder, keptFolder) {
  return withBrowser(chromium, async (browser) => {
    // The second page holds three files first. Its own asks and prefetches
    // settle before the census is read, so the count the page under test
    // must return to is stable: the census only rises while the page works,
    // so two equal reads in a row are the settle.
    const other = await newRemoteObservationPage(browser, { viewport: { width: 1400, height: 900 } });
    await other.goto(url);
    await openFolder(other, keptFolder);
    let before = await heldCensus(url);
    for (let tick = 0; tick < 40; tick += 1) {
      await pause(250);
      const next = await heldCensus(url);
      if (next.files + next.frames === before.files + before.frames) break;
      before = next;
    }
    // The page under test, with the /histogram route counted and the /file
    // posts observed beside it.
    const view = await observedPage(browser, url, goneFolder);
    const { page, seen } = view;
    const posts = [];
    page.on("response", (response) => {
      if (!response.url().endsWith("/file") || response.request().method() !== "POST") return;
      posts.push(response.status());
    });
    // Frame 0 commits, asks and draws.
    const local = await waitForGraph(page);
    if (!local.counts) throw new Error("the hide case's first frame drew no graph");
    // The scrub to frame 1 commits its grey and the commit schedules the
    // ask, so a settle timer is pending with frame 1's graph undrawn.
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction(() => histogram.timer !== 0);
    const requestsBefore = seen.requests;
    const postsBefore = posts.length;
    // The pending read and the dispatch are one page pass, so the case
    // cannot pass vacuously: a timer that already fired fails the pending
    // read instead of asserting nothing.
    const pending = await page.evaluate(() => {
      const wasPending = histogram.timer !== 0;
      window.dispatchEvent(new window.PageTransitionEvent("pagehide", { persisted: false }));
      return wasPending;
    });
    if (!pending) throw new Error("the settle timer was not pending when pagehide was dispatched");
    // The settle window and the checks ask behind it pass before the read,
    // so an ask a wrong implementation sent after the beacon is counted.
    await pause(800);
    await panelSettled(page);
    // F-248's settle-cancel rule: the timer died with the page, so no
    // /histogram follows the beacon. The two checks below it are F-226's
    // contract: the beacon forgets every file the page posted, so no
    // POST /file follows and the census returns to the second page's count.
    if (seen.requests !== requestsBefore) {
      const asked = seen.asks.slice(requestsBefore).map((ask) => `frame ${ask.frame} of file ${ask.file}`).join(", ");
      throw new Error(`after the pagehide ${seen.requests - requestsBefore} asks followed: ${asked}`);
    }
    if (posts.length !== postsBefore) {
      throw new Error(`after the pagehide ${posts.length - postsBefore} files were posted`);
    }
    // The beacon may land a beat after the dispatch, so the census is
    // polled, but a re-post holds its file for good and never reads equal.
    let after = null;
    for (let tick = 0; tick < 40; tick += 1) {
      await pause(100);
      after = await heldCensus(url);
      if (after.files + after.frames === before.files + before.frames) break;
    }
    if (!after || after.files + after.frames !== before.files + before.frames) {
      throw new Error(`after the pagehide GET /held counted ${after ? after.files + after.frames : "nothing"}, not the ${before.files + before.frames} the second page held`);
    }
    await page.close();
    // The in-flight half, on a fresh page under test. The holdFirst
    // matcher takes frame 1's ask and passes frame 0's, whose reply has
    // come and gone by the scrub, so the held reply is in flight across
    // the dispatch and the 410 lands only after the beacon forgot the
    // id. F-226's AC13 makes the forgotten id answer 410, AC14's rule
    // refuses the re-post that 410 offers, and AC15's census returns to
    // the second page's count, the expectations the three reads below
    // carry. A page with no handler line at all re-posts from the 410
    // and holds the file again, and so does the pre-repair page, whose
    // 410 branch deletes filePosts and re-posts with no open guard, and
    // a guard that copies openIds' members rather than its reference,
    // which the replacement leaves populated. Slice 1's identity capture
    // is not rejected, because it, too, saw the replacement.
    const held = await observedPage(browser, url, goneFolder,
      (request) => request.headers()["x-ocelli-frame"] === "1");
    const heldPosts = [];
    held.page.on("response", (response) => {
      if (!response.url().endsWith("/file") || response.request().method() !== "POST") return;
      heldPosts.push(response.status());
    });
    // Frame 0 commits and draws, its ask passing the matcher.
    const heldLocal = await waitForGraph(held.page);
    if (!heldLocal.counts) throw new Error("the held case's first frame drew no graph");
    // The scrub to frame 1 commits its grey, the settle fires and the ask
    // goes out, and the hold takes it. The dispatch waits on that hold,
    // so the 410 cannot be answered while the open is still current.
    await held.page.keyboard.press("ArrowDown");
    await awaitHeld(held.page, held.seen, 1);
    const heldRequestsBefore = held.seen.requests;
    const heldPostsBefore = heldPosts.length;
    await held.page.evaluate(() => {
      window.dispatchEvent(new window.PageTransitionEvent("pagehide", { persisted: false }));
    });
    // The 410, the reply the beacon's forget now gives the id.
    await held.releaseHeld(null, 410);
    // The settle window passes before the reads, so a re-post and the
    // re-ask behind it that a wrong implementation sent are both made
    // and counted, the way the settle-cancel case reads its window.
    await pause(800);
    // AC14's rule at the panel's own ask: the 410 offers a re-post and
    // the page refuses it, so no /histogram follows the dispatch either.
    if (held.seen.requests !== heldRequestsBefore) {
      const asked = held.seen.asks.slice(heldRequestsBefore)
        .map((ask) => `frame ${ask.frame} of file ${ask.file}`).join(", ");
      throw new Error(`after the held reply's 410 ${held.seen.requests - heldRequestsBefore} asks followed: ${asked}`);
    }
    if (heldPosts.length !== heldPostsBefore) {
      throw new Error(`after the held reply's 410 ${heldPosts.length - heldPostsBefore} files were posted`);
    }
    // AC15's census: the beacon forgot the page's one file and the 410
    // held nothing back, so GET /held counts the second page's files
    // alone, the count the settle-cancel case returned to above.
    let heldAfter = null;
    for (let tick = 0; tick < 40; tick += 1) {
      await pause(100);
      heldAfter = await heldCensus(url);
      if (heldAfter.files + heldAfter.frames === before.files + before.frames) break;
    }
    if (!heldAfter || heldAfter.files + heldAfter.frames !== before.files + before.frames) {
      throw new Error(`after the held reply's 410 GET /held counted ${heldAfter ? heldAfter.files + heldAfter.frames : "nothing"}, not the ${before.files + before.frames} the second page held`);
    }
    // The panel's own quiescence seals the reads: the dropped ask left no
    // issued token behind and nothing re-scheduled a settle.
    await panelSettled(held.page);
    await held.page.close();
    await other.close();
    return {
      before: before.files + before.frames,
      after: after.files + after.frames,
      asks: seen.requests,
      held: { before: before.files + before.frames, after: heldAfter.files + heldAfter.frames }
    };
  });
}

// ---------------------------------------------------------------------------
// The remote frame: AC9 over F-202's landed display flow, with a request
// counter and a held in-flight reply raced against the display.

async function observeRemote(url, chromium, folder) {
  return withBrowser(chromium, async (browser) => {
    const view = await observedPage(browser, url, folder);
    const { page, seen, errors } = view;
    const generation = () => page.evaluate(() => histogram.generation);
    // A local graph first: the scroll series' frame 0 commits and asks.
    const local = await waitForGraph(page);
    if (local.caption !== FRAME0_CAPTION) throw new Error(`the local caption read ${local.caption}`);
    if (local.note !== "") throw new Error(`the first graph kept a note ${local.note}`);
    // Frame 1's ask is held in flight while the remote instance is fetched,
    // so a reply is pending when the remote frame appears.
    view.holdHistogram(() => true);
    await page.keyboard.press("ArrowDown");
    await awaitHeld(page, seen, 1);
    const before = seen.requests;
    const g0 = await generation();
    await displayRemote(page, errors);
    // Display clears and refuses by name, F-202's own line stays its own,
    // and nothing is sent across the settle window.
    const shown = await page.evaluate(panelState);
    if (shown.note !== REMOTE_NOTE) throw new Error(`the remote note read ${shown.note}`);
    if (shown.caption !== "" || shown.counts !== "" || shown.band !== "") {
      throw new Error("Display kept a local graph over the remote frame");
    }
    if ((await page.evaluate(() => document.getElementById("remote-state").textContent)) !== REMOTE_SHOWN) {
      throw new Error("the histogram refusal was written over F-202's own line");
    }
    const g1 = await generation();
    if (g1 <= g0) throw new Error("Display did not bump the panel generation");
    await panelSettled(page, true);
    if (seen.requests !== before) throw new Error(`Display sent ${seen.requests - before} histogram asks`);
    // Every trigger while the remote frame shows runs the same
    // clear-and-refuse and sends nothing. Each trigger here is the panel's
    // one choke point, which every trigger the plan names calls, and the
    // two-cell switch below is the same step through a real one.
    let mark = g1;
    for (let round = 0; round < 2; round += 1) {
      await page.evaluate(() => scheduleHistogram());
      const retriggered = await page.evaluate(panelState);
      if (retriggered.note !== REMOTE_NOTE) throw new Error(`a trigger while remote showed read ${retriggered.note}`);
      if (retriggered.counts !== "" || retriggered.caption !== "") throw new Error("a trigger kept a graph over the remote frame");
      const bumped = await generation();
      if (bumped <= mark) throw new Error("a trigger while remote showed did not bump the generation");
      mark = bumped;
    }
    await panelSettled(page, true);
    if (seen.requests !== before) throw new Error("a trigger while the remote frame shows sent an ask");
    // The held reply arrives after the display: the commit step's generation
    // and remoteDisplayed re-check drop it, nothing commits, nothing re-asks.
    await view.releaseHeld();
    // The in-flight reply must be dropped without committing, so the
    // no-change read waits for the panel's own quiescence first.
    await panelSettled(page);
    const dropped = await page.evaluate(panelState);
    if (dropped.note !== REMOTE_NOTE || dropped.counts !== "" || dropped.caption !== "") {
      throw new Error("the in-flight reply committed over the remote frame");
    }
    if ((await generation()) !== mark) throw new Error("a dropped reply moved the panel generation");
    await panelSettled(page);
    if (seen.requests !== before) throw new Error("the dropped reply scheduled a re-ask");
    // Show local. The release bumps the generation, the redraw re-asks and
    // the local frame's graph is drawn again.
    const g2 = await generation();
    await page.click("#remote-local");
    await page.waitForFunction(() => Boolean(activeViewport() && !activeViewport().remoteDisplayed));
    const reasked = await waitForGraph(page);
    if (reasked.caption !== FRAME1_CAPTION) throw new Error(`after Show local the caption read ${reasked.caption}`);
    if (reasked.counts === local.counts) throw new Error("Show local redrew frame 0 over frame 1");
    if (reasked.note !== "") throw new Error(`the redraw kept the refusal note ${reasked.note}`);
    if ((await generation()) <= g2) throw new Error("Show local did not bump the panel generation");
    if (seen.requests !== before + 1) throw new Error(`the release re-ask sent ${seen.requests - before - 1} asks`);
    // Two cells. Cell 1 takes the second series, so the captions differ.
    // The panel keeps cell 0's graph until cell 1's own reply commits, so
    // the wait is on the caption leaving frame 1's caption, not on counts.
    await page.evaluate(() => setLayout(2, 1));
    await page.waitForFunction(() => Boolean(viewports[1] && viewports[1].imageWidth));
    await page.evaluate(() => setActive(1));
    await page.waitForFunction(
      (previous) => document.getElementById("histogram-caption").textContent !== previous,
      FRAME1_CAPTION,
    );
    const cell1 = await page.evaluate(panelState);
    if (cell1.caption === FRAME1_CAPTION) throw new Error("cell 1 kept cell 0's caption");
    // The remote frame is displayed again, in cell 0.
    await page.evaluate(() => setActive(0));
    await displayRemote(page, errors);
    const shownAgain = await page.evaluate(panelState);
    if (shownAgain.note !== REMOTE_NOTE || shownAgain.counts !== "") throw new Error("the second Display kept a graph");
    await page.evaluate(() => setActive(1));
    const returned = await waitForGraph(page);
    if (returned.caption !== cell1.caption) throw new Error("cell 1's graph did not return after the switch");
    // Switching the active cell onto the remote cell runs the same
    // clear-and-refuse and sends nothing.
    const reqA = seen.requests;
    const g3 = await generation();
    await page.evaluate(() => setActive(0));
    const switched = await page.evaluate(panelState);
    if (switched.note !== REMOTE_NOTE) throw new Error(`the cell switch note read ${switched.note}`);
    if (switched.counts !== "" || switched.caption !== "" || switched.band !== "") {
      throw new Error("the cell switch kept the previous cell's graph");
    }
    if ((await generation()) <= g3) throw new Error("the cell switch did not bump the panel generation");
    await panelSettled(page);
    if (seen.requests !== reqA) throw new Error("the cell switch sent an ask");
    // Releasing an inactive remote cell while another active cell's reply is
    // in flight. The active cell draws a rectangle whose ask is held, Show
    // local releases remote cell 0, and the generation bump schedules a
    // fresh active-cell ask while the stale reply is still held.
    await page.evaluate(() => setActive(1));
    // Cell 1's graph was cleared by the remote refusal, so the counts wait
    // observes cell 1's own commit, and the read is the state the drawn
    // rectangle's wait below inherits.
    const beforeRect = await waitForGraph(page);
    view.holdHistogram((request) => Boolean(request.postData() && request.postData().length > 0));
    await viewerAction(page.locator("#tool-rect"), "click");
    await dragCanvas(page, [2, 2], [8, 8]);
    await awaitHeld(page, seen, 2);
    const reqB = seen.requests;
    const g4 = await generation();
    await page.click("#remote-local");
    await page.waitForFunction(() => Boolean(activeViewport() && !activeViewport().remoteDisplayed));
    if ((await generation()) <= g4) throw new Error("the inactive release did not bump the panel generation");
    for (let tick = 0; tick < 100 && seen.requests === reqB; tick += 1) await page.waitForTimeout(50);
    if (seen.requests === reqB) throw new Error("the inactive release scheduled no fresh active-cell ask");
    const fresh = await waitForGraph(page, beforeRect);
    if (!fresh.caption.startsWith("Rectangle,")) throw new Error(`the fresh ask's caption read ${fresh.caption}`);
    // The stale reply is released with marked counts that would change the
    // drawn attribute if it committed, so the read tells the drop from a
    // same-data commit: a commit step that rechecks against a freshly
    // recomputed token instead of the one captured at the ask sees no
    // generation bump and commits the marked counts over the fresh graph.
    await view.releaseHeld((reply) => {
      reply.counts[0] += 1;
    });
    await panelSettled(page);
    const kept = await page.evaluate(panelState);
    if (kept.caption !== fresh.caption || kept.counts !== fresh.counts) {
      throw new Error("the stale in-flight reply committed after the release");
    }
    await page.close();
    return { shown, fresh };
  });
}

// ---------------------------------------------------------------------------
// The remote waveform: the active-cell guard on the re-publication. A
// waveform re-laid out in an inactive remote cell must not clear the active
// cell's graph.

/**
 * The MPR refusal against a reply in flight. The MPR target names no image,
 * so the reply must drop there without an error.
 */
async function observeMpr(url, chromium, folder) {
  return withBrowser(chromium, async (browser) => {
    const view = await observedPage(browser, url, folder);
    const { page, seen, errors } = view;
    const plane = page.locator(".cell.active .mpr-select");
    const failed = (what) => new Error(`${what}, page errors ${JSON.stringify(errors)}`);
    await waitForGraph(page);
    // The reply in flight. Slice 2's ask is held while the cell enters the
    // axial plane, then released into the MPR target.
    view.holdHistogram(() => true);
    await page.keyboard.press("ArrowDown");
    await awaitHeld(page, seen, 1);
    await choosePicker(page, plane, "axial");
    await page.waitForFunction(() => activeViewport().mprMode === "axial");
    const entered = await page.evaluate(panelState);
    if (entered.note !== MPR_NOTE || entered.counts !== "") throw failed(`entering the plane read ${JSON.stringify(entered)}`);
    const replies = seen.replies.length;
    await view.releaseHeld();
    if (seen.replies.length !== replies + 1) throw failed("the held reply was not released");
    try {
      await panelSettled(page);
    } catch {
      throw failed("the released reply left an ask marked in flight over the plane");
    }
    const dropped = await page.evaluate(panelState);
    if (dropped.note !== MPR_NOTE || dropped.counts !== "" || dropped.caption !== "") throw failed(`the released reply read ${JSON.stringify(dropped)}`);
    if (errors.length) throw failed("the released reply raised a page error");
    if ((await page.evaluate(() => histogram.timer)) !== 0) throw failed("the dropped reply scheduled a re-ask");
    return { dropped };
  });
}

async function observeWaveformRemote(url, chromium, folder) {
  return withBrowser(chromium, async (browser) => {
    const view = await observedPage(browser, url, folder);
    const { page } = view;
    // A local graph in cell 0 first.
    const local = await waitForGraph(page);
    if (local.caption !== FRAME0_CAPTION) throw new Error(`the local caption read ${local.caption}`);
    await page.evaluate(() => setLayout(2, 1));
    await page.waitForFunction(() => Boolean(viewports[1] && viewports[1].imageWidth));
    // The waveform is displayed into cell 0 while it is active: the
    // clear-and-refuse runs there, then the active cell moves to cell 1
    // and cell 1's own graph draws.
    await displayRemote(page, view.errors, WF_STUDY, WF_SERIES, WF_INSTANCE);
    await page.waitForFunction(() => Boolean(remoteOwner && remoteOwner.sourceKind === 1));
    await page.evaluate(() => setActive(1));
    const cell1 = await waitForGraph(page);
    if (cell1.caption === local.caption) throw new Error("cell 1 kept cell 0's caption");
    if (cell1.note !== "") throw new Error(`cell 1's graph kept the refusal note ${cell1.note}`);
    // A window resize re-lays the waveform out in the inactive cell 0: the
    // geometry reply re-publishes the remote frame there, and the refusal
    // must not act, the plan's "displayed in the active viewport". A page
    // without the active-cell guard clears cell 1's graph, bumps the
    // generation and writes the remote sentence over cell 1's local image.
    // The wait is on the redrawn waveform canvas: its device width only
    // changes once the geometry reply has been drawn, so the read that
    // follows observes the panel after the re-publication, not beside it.
    const before = await page.evaluate(panelState);
    const widthBefore = await page.evaluate(() => remotePairs.get(remoteOwner.spawn).canvas.width);
    await page.setViewportSize({ width: 1100, height: 900 });
    await page.waitForFunction((device) => {
      const owner = remoteOwner;
      const pair = owner ? remotePairs.get(owner.spawn) : null;
      return Boolean(pair && pair.canvas && pair.canvas.width !== device);
    }, widthBefore, { timeout: 8000 });
    const after = await page.evaluate(panelState);
    if (after.caption !== before.caption || after.counts !== before.counts || after.note !== before.note) {
      throw new Error("the waveform re-layout into the inactive cell cleared the active cell's graph");
    }
    await page.close();
    return { cell1, after };
  });
}

// ---------------------------------------------------------------------------
// The local waveform: the panel refuses it like the remote frame. S48
// whole-sprint review, D1. A waveform commits no grey, so the drawn gate
// never opens for it and a page without the local refusal leaves the
// previous image's graph, band and caption standing beside the waveform
// with an empty note, on the series click and again when the active cell
// moves onto the waveform cell.

async function observeWaveformLocal(url, chromium, folder) {
  return withBrowser(chromium, async (browser) => {
    const view = await observedPage(browser, url, folder);
    const { page, seen } = view;
    const generation = () => page.evaluate(() => histogram.generation);
    // A local graph first: the scroll series' frame 0 commits and asks.
    const local = await waitForGraph(page);
    if (local.caption !== FRAME0_CAPTION) throw new Error(`the local caption read ${local.caption}`);
    if (local.note !== "") throw new Error(`the first graph kept a note ${local.note}`);
    // Trigger 1, the series click. The ECG row loads while the CT graph
    // stands. The refusal runs inside the click's own schedule, and the
    // waveform display that follows must not resurrect the graph.
    const before = seen.requests;
    const g0 = await generation();
    await page.locator("#series-list button", { hasText: "Histogram waveform synthetic" }).click();
    await page.waitForFunction(() => Boolean(activeViewport() && activeViewport().signalDisplayed));
    const refused = await page.evaluate(panelState);
    if (refused.note !== WAVEFORM_NOTE) throw new Error(`the waveform note read ${refused.note}`);
    if (refused.counts !== "" || refused.caption !== "" || refused.band !== "") {
      throw new Error("the waveform series click kept the CT graph");
    }
    if ((await generation()) <= g0) throw new Error("the waveform series click did not bump the panel generation");
    await panelSettled(page);
    if (seen.requests !== before) throw new Error(`the waveform series click sent ${seen.requests - before} histogram asks`);
    // The CT returns and its graph re-asks, the re-arm the generation bump
    // promises.
    await page.locator("#series-list button", { hasText: "#1" }).click();
    const restored = await waitForGraph(page, refused);
    if (restored.caption !== FRAME0_CAPTION) throw new Error(`the restored caption read ${restored.caption}`);
    if (restored.note !== "") throw new Error(`the restored graph kept the refusal note ${restored.note}`);
    // Trigger 2, the active cell. Cell 1 takes the ECG, cell 0 keeps the CT
    // with its graph, and moving the active cell onto the waveform cell
    // runs the same clear-and-refuse and sends nothing.
    await page.evaluate(() => setLayout(2, 1));
    await page.waitForFunction(() => Boolean(viewports[1] && viewports[1].imageWidth));
    await page.evaluate(() => setActive(1));
    await page.locator("#series-list button", { hasText: "Histogram waveform synthetic" }).click();
    await page.waitForFunction(() => Boolean(viewports[1] && viewports[1].signalDisplayed));
    await page.evaluate(() => setActive(0));
    const cell0 = await waitForGraph(page);
    if (cell0.caption !== FRAME0_CAPTION) throw new Error(`cell 0's caption read ${cell0.caption}`);
    const reqA = seen.requests;
    const g1 = await generation();
    await page.evaluate(() => setActive(1));
    const switched = await page.evaluate(panelState);
    if (switched.note !== WAVEFORM_NOTE) throw new Error(`the cell switch note read ${switched.note}`);
    if (switched.counts !== "" || switched.caption !== "" || switched.band !== "") {
      throw new Error("the cell switch kept the previous cell's graph");
    }
    if ((await generation()) <= g1) throw new Error("the cell switch did not bump the panel generation");
    await panelSettled(page);
    if (seen.requests !== reqA) throw new Error("the cell switch sent an ask");
    await page.close();
    return { refused, switched };
  });
}

// ---------------------------------------------------------------------------
// The band follows the active cell's window when the token deduplicates.
// S48 whole-sprint review, D2. One series in two cells on one frame shares
// the histogram token, so the schedule returns on the committed token and
// no cell draws. Only a band repaint on that early return moves the band to
// the newly active cell's window.

async function observeSameFrame(url, chromium, folder) {
  return withBrowser(chromium, async (browser) => {
    const view = await observedPage(browser, url, folder);
    const { page, seen } = view;
    // Frame 0's graph commits, then the scrub moves the page to frame 1,
    // whose span 150 keeps the Lung and Soft tissue band attributes apart.
    // Frame 0's span 2 clips both presets' edges to the canvas boundary,
    // where the two band attributes would read equal.
    const first = await waitForGraph(page);
    if (first.caption !== FRAME0_CAPTION) throw new Error(`the first caption read ${first.caption}`);
    await page.keyboard.press("ArrowDown");
    const frame1 = await waitForGraph(page, first);
    if (frame1.caption !== FRAME1_CAPTION) throw new Error(`frame 1's caption read ${frame1.caption}`);
    // The same series in both cells on the same slice, the window link off
    // by default. Lung in cell 0, Soft tissue in cell 1.
    await page.evaluate(() => setLayout(2, 1));
    await page.waitForFunction(() => Boolean(viewports[1] && viewports[1].imageWidth));
    await page.evaluate(() => setActive(1));
    await page.locator("#series-list button", { hasText: "#1" }).click();
    await page.waitForFunction(() => {
      const vp = viewports[1];
      const image = currentImage(vp);
      return Boolean(vp && vp.drawnKey && image && image.frame === 1 && vp.drawnKey === noteKey(image));
    });
    await panelSettled(page);
    const counts = await page.evaluate(panelState);
    if (counts.counts !== frame1.counts) throw new Error("cell 1's bars are not frame 1's");
    await page.locator('.cell[data-cell="0"]').click();
    await page.keyboard.press("2");
    await page.waitForFunction(() => (viewports[0].dom.cell.querySelector(".overlay.br").textContent || "").includes("Lung"));
    await panelSettled(page);
    const lungBand = (await page.evaluate(panelState)).band;
    if (!lungBand) throw new Error("cell 0's Lung preset drew no band");
    await page.locator('.cell[data-cell="1"]').click();
    await page.keyboard.press("1");
    await page.waitForFunction(() => (viewports[1].dom.cell.querySelector(".overlay.br").textContent || "").includes("Soft tissue"));
    await panelSettled(page);
    const soft = await page.evaluate(panelState);
    if (!soft.band || soft.band === lungBand) throw new Error(`the Soft tissue band read ${soft.band}, Lung's read ${lungBand}`);
    // The switch. The token is the file id, the frame, the mark and the
    // generation, so it equals the committed one and the schedule returns
    // on it. The band must move to cell 0's Lung edges, the bars must stay,
    // and no ask may go out.
    const before = seen.requests;
    await page.locator('.cell[data-cell="0"]').click();
    const switched = await page.evaluate(panelState);
    if (switched.band !== lungBand) throw new Error(`the switch kept cell 1's band ${switched.band}, wanted cell 0's ${lungBand}`);
    if (switched.counts !== soft.counts) throw new Error("the switch changed the bars");
    await panelSettled(page);
    if (seen.requests !== before) throw new Error(`the switch sent ${seen.requests - before} histogram asks`);
    await page.close();
    return { lungBand, softBand: soft.band, counts: soft.counts, switched, asks: seen.requests - before };
  });
}

// ---------------------------------------------------------------------------
// Problems.

export function mainProblems(seen) {
  const problems = [];
  if (!seen || !seen.main) return ["the main observation did not run"];
  if (!seen.band || !seen.band.rows || seen.band.rows.length !== 7) problems.push("the band rows were not all observed");
  if (!seen.big || seen.big.note !== TOO_LARGE_IMAGE) problems.push(`the big frame note read ${seen.big && seen.big.note}`);
  if (!seen.free || seen.free.note !== TOO_LARGE_REGION) problems.push(`the freeform note read ${seen.free && seen.free.note}`);
  if (!seen.remote || seen.remote.shown.note !== REMOTE_NOTE) problems.push("the remote display did not clear and refuse by name");
  if (!seen.mpr || seen.mpr.dropped.note !== MPR_NOTE) problems.push("the MPR plane did not drop the reply in flight and refuse by name");
  if (!seen.remote || !seen.remote.fresh || !seen.remote.fresh.caption.startsWith("Rectangle,")) {
    problems.push("the inactive remote release did not re-arm the active cell");
  }
  if (!seen.waveformRemote || !seen.waveformRemote.after || seen.waveformRemote.after.note !== ""
    || !seen.waveformRemote.after.counts) {
    problems.push("the waveform re-layout into the inactive cell did not leave the active cell's graph standing");
  }
  if (!seen.waveformLocal || seen.waveformLocal.refused.note !== WAVEFORM_NOTE || seen.waveformLocal.refused.counts !== ""
    || seen.waveformLocal.switched.note !== WAVEFORM_NOTE || seen.waveformLocal.switched.counts !== "") {
    problems.push("the local waveform did not clear and refuse by name on the series click and the cell switch");
  }
  if (!seen.sameFrame || !seen.sameFrame.switched || seen.sameFrame.switched.band !== seen.sameFrame.lungBand
    || seen.sameFrame.switched.counts !== seen.sameFrame.counts || seen.sameFrame.asks !== 0) {
    problems.push("the active-cell switch between two cells on one frame did not move the band to the new cell's window without an ask");
  }
  if (!seen.hide || typeof seen.hide.after !== "number" || typeof seen.hide.before !== "number") {
    problems.push("the pagehide observation did not run");
  } else if (seen.hide.after !== seen.hide.before) {
    problems.push(`after the pagehide GET /held counted ${seen.hide.after}, not the second page's ${seen.hide.before}`);
  } else if (!seen.hide.held || seen.hide.held.after !== seen.hide.held.before) {
    problems.push(`after the held reply's 410 GET /held counted ${seen.hide.held ? seen.hide.held.after : "nothing"}, not the second page's ${seen.hide.before}`);
  }
  return problems;
}

// ---------------------------------------------------------------------------

async function main() {
  const { chromium } = await loadPlaywright();
  const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  if (runId && process.argv.length !== 2) throw new Error("named histogram needs the registered default arguments");
  const binary = runId ? process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY : await ensureViewerBinary("release", true);
  if (!binary) throw new Error("histogram receipts require the bound release viewer");
  const mainFolder = mkdtempSync(join(tmpdir(), "ocelli-f248-"));
  const paddedFolder = mkdtempSync(join(tmpdir(), "ocelli-f128-"));
  const bandFolder = mkdtempSync(join(tmpdir(), "ocelli-f248-band-"));
  const bigFolder = mkdtempSync(join(tmpdir(), "ocelli-f248-big-"));
  const freeFolder = mkdtempSync(join(tmpdir(), "ocelli-f248-free-"));
  const remoteFolder = mkdtempSync(join(tmpdir(), "ocelli-f248-remote-"));
  const hideGoneFolder = mkdtempSync(join(tmpdir(), "ocelli-f248-hide-gone-"));
  const hideKeptFolder = mkdtempSync(join(tmpdir(), "ocelli-f248-hide-kept-"));
  const waveformFolder = mkdtempSync(join(tmpdir(), "ocelli-f248-waveform-"));
  const mprFolder = mkdtempSync(join(tmpdir(), "ocelli-f248-mpr-"));
  // The remote frame's synthetic DICOMweb upstream. The viewer is pinned to
  // a port chosen before the upstream starts, because the upstream's CORS
  // origin is that viewer origin, and startViewer reads it from the env.
  const remotePort = await freePort();
  const upstream = await startSyntheticDicomweb({
    origin: `http://127.0.0.1:${remotePort}`,
    study: REMOTE_STUDY,
    series: REMOTE_SERIES,
    instances: [{ uid: REMOTE_INSTANCE, part10: remoteInstance() }],
  });
  const waveformPort = await freePort();
  const waveformUpstream = await startSyntheticDicomweb({
    origin: `http://127.0.0.1:${waveformPort}`,
    study: WF_STUDY,
    series: WF_SERIES,
    instances: [{ uid: WF_INSTANCE, part10: waveformInstance() }],
  });
  let seen = {};
  try {
    writeMain(mainFolder);
    writeBand(bandFolder);
    writeBig(bigFolder);
    writeFree(freeFolder);
    writeMain(remoteFolder);
    writeHideGone(hideGoneFolder);
    writeHideKept(hideKeptFolder);
    writeWaveform(waveformFolder);
    writeMpr(mprFolder);
    seen.main = await withViewer(binary, {}, async (holder) => {
      const { url } = holder.server;
      const named = runId ? await createHistogramReceipt({ runId, binary, url,
        assets: JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) }) : null;
      return observeMain(url, chromium, mainFolder, named);
    });
    writeFileSync(join(paddedFolder, "padded.dcm"), monoFile({
      sop: "2.25.128001", series: "2.25.128002", number: 1, columns: 16, rows: 16,
      values: () => i => i % 16 < 4 ? 0 : i % 16 < 10 ? 1 : 3,
      window: ["0", "20"], slope: "2", intercept: "-8", padding: 0,
    }));
    const providers = process.env.OCELLI_F262_EQUIPPED === "1"
      ? [[{}, "gpu"], [{ OCELLI_TIER: "b" }, "cpu"], [{ OCELLI_TIER: "cpu" }, "cpu"]]
      : [[{ OCELLI_TIER: "cpu" }, "cpu"]];
    for (const [env, provider] of providers) {
      await withViewer(binary, env, holder => observePaddedStatistics(holder.server.url, chromium, paddedFolder, provider));
    }
    seen.sameFrame = await withViewer(binary, {}, (holder) => observeSameFrame(holder.server.url, chromium, mainFolder));
    seen.band = await withViewer(binary, {}, (holder) => observeBand(holder.server.url, chromium, bandFolder));
    seen.big = await withViewer(binary, {}, (holder) => observeBig(holder.server.url, chromium, bigFolder));
    seen.free = await withViewer(binary, {}, (holder) => observeFree(holder.server.url, chromium, freeFolder));
    seen.hide = await withViewer(binary, {}, (holder) => observeHide(holder.server.url, chromium, hideGoneFolder, hideKeptFolder));
    seen.remote = await withViewer(binary, {
      OCELLI_PORT: String(remotePort),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url,
      OCELLI_VIEWER_WADO_URI_URL: `${upstream.url}/wado`,
    }, (holder) => observeRemote(holder.server.url, chromium, remoteFolder));
    seen.waveformRemote = await withViewer(binary, {
      OCELLI_PORT: String(waveformPort),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: waveformUpstream.url,
      OCELLI_VIEWER_WADO_URI_URL: `${waveformUpstream.url}/wado`,
    }, (holder) => observeWaveformRemote(holder.server.url, chromium, mainFolder));
    seen.waveformLocal = await withViewer(binary, {}, (holder) => observeWaveformLocal(holder.server.url, chromium, waveformFolder));
    seen.mpr = await withViewer(binary, {}, (holder) => observeMpr(holder.server.url, chromium, mprFolder));
  } finally {
    for (const dir of [mainFolder, paddedFolder, bandFolder, bigFolder, freeFolder, remoteFolder, hideGoneFolder, hideKeptFolder, waveformFolder, mprFolder]) {
      rmSync(dir, { recursive: true, force: true });
    }
    await upstream.close().catch(() => {});
    await waveformUpstream.close().catch(() => {});
    const orphans = survivors();
    if (orphans.length) {
      console.error(`viewers left running by this run: ${orphans.join(", ")}`);
      process.exitCode = 1;
    }
  }
  console.log(`graph: ${seen.main.first.caption}`);
  console.log(`settled: ${seen.main.settled.caption}, band ${seen.main.settled.band}`);
  console.log(`band rows: ${seen.band.rows.map((state) => state.band || state.caption).join(" | ")}`);
  console.log(`band drag window: ${JSON.stringify(seen.band.windowBefore)} to ${JSON.stringify(seen.band.windowAfter)}`);
  console.log(`big: ${seen.big.note}`);
  console.log(`free: ${seen.free.note}`);
  console.log(`hide: pagehide left ${seen.hide.after} files and frames held, the second page's ${seen.hide.before}; the held reply's 410 left ${seen.hide.held.after}`);
  console.log(`remote: ${seen.remote.shown.note}`);
  console.log(`waveform relayout: ${seen.waveformRemote.after.note === "" && seen.waveformRemote.after.counts ? "the active cell's graph stood" : "cleared"}`);
  console.log(`local waveform: click note ${seen.waveformLocal.refused.note}, switch note ${seen.waveformLocal.switched.note}`);
  console.log(`mpr: ${seen.mpr.dropped.note}`);
  console.log(`same frame switch: band ${seen.sameFrame.switched.band}, asks ${seen.sameFrame.asks}`);
  const problems = mainProblems(seen);
  if (problems.length) {
    for (const problem of problems) console.error(problem);
    process.exitCode = 1;
    return;
  }
  if (seen.main.packet) console.log(seen.main.packet);
  console.log("the histogram panel follows the frame, the selection, the cell and the series, refuses by name across remote frames, local waveforms, MPR planes and the colour and fault paths, clears and re-arms, draws the window band over unchanged bars and moves it with the active cell on a shared frame, and posts nothing after the page's pagehide");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
