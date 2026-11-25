// F-280 AC19. A remote command batch held before frame flush is superseded
// by a newer choice on the same viewport. Releasing the flush drops the
// older batch, and the page's committed state and final canvas show the
// newer choice. The flush gate wraps remoteFlushBatch from the control, the
// same wrap point observeRegionGestureOwnership uses for applyRegion, and
// records each batch's captured windowChoice, the entry point's epoch, at
// dispatch. One epoch: the gate compares the batch's captured windowChoice
// against the entry point's, and F-202's owner.choice stays the per-batch
// retirement identity beside it (review pass 1, S1). No worker receipt
// exists and none is added: the pin is the page's own epoch check at flush.
//
// PS3.3 C.11.2.1.2.1 LINEAR_EXACT, x <= c - w/2 -> 0 and x > c + w/2 -> 255.
// The staged fixture is the quadrant image at centre 127.5, width 255, so
// the stored 0, 64, 128, 255 map to the same display bytes and every window
// pair draws a distinguishable frame. The remote W/L drag maps client
// deltas from remoteWindowCandidate's origin at the speed
// max(0.5, width / 200), so each drag's origin is the window the page
// published or queued before it, never the facts again (review pass 1, D5):
//   warm-up, plus 50 in x and minus 40 in y, facts 127.5 and 255,
//     speed 1.275 -> centre 127.5 + 40*1.275 = 178.5, width 255 + 50*1.275 = 318.75
//   held choice A, minus 40 in x and plus 30 in y from the published
//     178.5 and 318.75, speed max(0.5, 318.75/200) = 1.59375
//     -> centre 178.5 - 30*1.59375 = 130.6875, width 318.75 - 40*1.59375 = 255
//   newer choice B, plus 20 in x and minus 10 in y from the pending A,
//     speed max(0.5, 255/200) = 1.275
//     -> centre 130.6875 + 10*1.275 = 143.4375, width 255 + 20*1.275 = 280.5
// Every pair is exactly representable in f32, which remoteNormalizeWindow
// rounds to, so no pair is quietly renamed. Under choice B the stored
// quadrants 0, 64, 128, 255 draw 0, ((64-143.4375)/280.5+0.5)*255 = 55.28,
// ((128-143.4375)/280.5+0.5)*255 = 113.47 and ((255-143.4375)/280.5+0.5)*255
// = 228.92, so the display bytes are 0, 55, 113 and 229, and the two
// choices name distinguishable frames.
//
// This script acquires no performance, security or trap evidence. Synthetic
// files remain in memory on the DICOMweb upstream.
//
// Browser globals inside page.evaluate callbacks.
/* global remoteOwner, remotePairs, remoteFlushBatch */
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createServer } from "node:net";
import http from "node:http";
import { fileURLToPath } from "node:url";

import { longEl, shortEl, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { startSyntheticDicomweb } from "./dicomweb.mjs";

const STUDY = "2.25.203001";
const SERIES = "2.25.203002";
const QUADRANTS = "2.25.203003";
const JXL = "2.25.203004";
const FETCHED = "The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.";
const SHOWN = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";

function text(value, nul = false) {
  // PS3.5 6.2. CS, DS and the other string VRs pad with a space, which the
  // staged parse trims; UI pads with one NULL, which the identity read
  // strips. remote-display.mjs's fixture, which stages on this tree, is
  // the comparison: the same builder with the space default and the NULL
  // reserved for the UI VRs.
  return Buffer.from(value.length % 2 ? value + (nul ? "\0" : " ") : value, "ascii");
}
function u16(value) { const out = Buffer.alloc(2); out.writeUInt16LE(value); return out; }

// One 64 by 64 mono16 Secondary Capture with four constant quadrants, so
// the image is nonconstant and every window pair draws a distinguishable
// frame.
function quadrantImage(uid) {
  const sop = "1.2.840.10008.5.1.4.1.1.7";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)),
    shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)),
    shortEl(2, 0x12, "UI", text("2.25.203", true))
  ]);
  const groupLength = Buffer.alloc(4); groupLength.writeUInt32LE(meta.length);
  const pixels = Buffer.alloc(64 * 64 * 2);
  for (let y = 0; y < 64; y++) for (let x = 0; x < 64; x++) {
    pixels.writeUInt16LE([0, 64, 128, 255][(y >= 32 ? 2 : 0) + (x >= 32 ? 1 : 0)], (y * 64 + x) * 2);
  }
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", groupLength), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uid, true)),
    shortEl(8, 0x60, "CS", text("OT")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text("MONOCHROME2")),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(64)),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1050, "DS", text("127.5")), shortEl(0x28, 0x1051, "DS", text("255")),
    shortEl(0x28, 0x1056, "CS", text("LINEAR_EXACT")), longEl(0x7fe0, 0x10, "OW", pixels)
  ]);
}

// F-202 AC8. A monochrome instance whose transfer syntax is JPEG XL JPEG
// Recompression, PS3.5 Annex A's 1.2.840.10008.1.2.4.111, known to the
// registry and unregistered in this build. PS3.5 A.4 and 7.5: an
// encapsulated transfer syntax carries Pixel Data as an undefined-length OB
// with an empty Basic Offset Table item, one fragment and the sequence end.
// The fragment bytes are never read: the refusal happens at the decode
// worker's stage-time registry lookup.
function jpegXlImage(uid) {
  const sop = "1.2.840.10008.5.1.4.1.1.7";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)),
    shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.4.111", true)),
    shortEl(2, 0x12, "UI", text("2.25.203", true))
  ]);
  const groupLength = Buffer.alloc(4); groupLength.writeUInt32LE(meta.length);
  const item = (bytes) => {
    const header = Buffer.alloc(8);
    header.writeUInt16LE(0xfffe, 0); header.writeUInt16LE(0xe000, 2);
    header.writeUInt32LE(bytes.length, 4);
    return Buffer.concat([header, bytes]);
  };
  const pixel = Buffer.concat([
    Buffer.from([0xe0, 0x7f, 0x10, 0x00]), Buffer.from("OB"), Buffer.from([0, 0]),
    Buffer.from([0xff, 0xff, 0xff, 0xff]),
    item(Buffer.alloc(0)), item(Buffer.alloc(16)),
    Buffer.from([0xfe, 0xff, 0xdd, 0xe0]), Buffer.from([0, 0, 0, 0])
  ]);
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", groupLength), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uid, true)),
    shortEl(8, 0x60, "CS", text("OT")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text("MONOCHROME2")),
    shortEl(0x28, 8, "IS", text("1")),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(64)),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1052, "DS", text("0")), shortEl(0x28, 0x1053, "DS", text("1")),
    pixel
  ]);
}

async function freePort() {
  const server = createServer();
  await new Promise((resolve, reject) => { server.once("error", reject); server.listen(0, "127.0.0.1", resolve); });
  const port = server.address().port;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

// A test-only relay passes every byte through unchanged. It exists so the
// page and the upstream share one origin shape with the other remote
// suites, and so the control owns no upstream bytes of its own.
function relay(port, nativePort) {
  const server = http.createServer((req, res) => {
    const request = http.request({ hostname: "127.0.0.1", port: nativePort,
      path: req.url, method: req.method, headers: req.headers }, (response) => {
      res.writeHead(response.statusCode, response.headers); response.pipe(res);
    });
    request.on("error", () => { res.writeHead(502); res.end(); });
    req.pipe(request);
  });
  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, "127.0.0.1", () => resolve(server));
  });
}

async function state(page, expected) {
  await page.waitForFunction((value) => document.querySelector("#remote-state")?.textContent === value, expected);
}

// The decode worker puts its refusal code in the stage reply the page
// receives, but the page names only the waveform codes in its status
// sentence, so the sentence alone cannot tell `unsupported-syntax` from any
// other stage refusal (review pass 1, S1). This wraps the page's stage
// reply handler, the hook pattern the suites use for such reads, and
// records every refusal code the page receives.
async function watchStageRefusalCodes(page) {
  await page.evaluate(() => {
    window.__f202StageCodes = [];
    const original = window.remoteStageReply;
    window.remoteStageReply = (pair, owner, reply) => {
      if (!reply || reply.ok !== true) window.__f202StageCodes.push(reply?.code ?? null);
      return original(pair, owner, reply);
    };
  });
}

async function lastStageRefusalCode(page) {
  return page.evaluate(() => (window.__f202StageCodes || []).at(-1) ?? null);
}

async function remotePixels(page) {
  return page.evaluate(() => {
    const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
    const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
    const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
    const side = Math.min(canvas.width, canvas.height);
    const left = (canvas.width - side) / 2, top = (canvas.height - side) / 2;
    const values = [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]].map(([x, y]) =>
      ctx.getImageData(Math.floor(left + side * x), Math.floor(top + side * y), 1, 1).data[0]);
    return values;
  });
}

async function dragPoint(page) {
  // The cell template carries the hidden local stage's view canvas, four
  // tile canvases and the remote wrapper's canvas, so the bare canvas
  // locator resolves to six elements under Playwright's strict mode. This
  // control never opens a local series, so the displayed canvas is the
  // remote wrapper's, the same element remotePixels reads below and the
  // one remote-display.mjs reads for this state.
  const box = await page.locator(".cell.active .remote-wrap canvas").boundingBox();
  if (!box) throw new Error("the remote cell has no canvas to drag");
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

async function dragBy(page, dx, dy) {
  const at = await dragPoint(page);
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await page.mouse.move(at.x + dx, at.y + dy, { steps: 4 });
  await page.mouse.up();
}

async function main() {
  const binary = process.env.F202_VIEWER_BINARY;
  if (!binary) throw new Error("F202_VIEWER_BINARY must name the separately built normal viewer");
  const port = await freePort(), origin = `http://127.0.0.1:${port}`;
  const upstream = await startSyntheticDicomweb({ origin, study: STUDY, series: SERIES,
    instances: [{ uid: QUADRANTS, part10: quadrantImage(QUADRANTS) }, { uid: JXL, part10: jpegXlImage(JXL) }] });
  const nativePort = await freePort();
  const proxy = await relay(port, nativePort);
  let viewer, browser;
  try {
    viewer = await startViewer(binary, { OCELLI_PORT: String(nativePort),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url, OCELLI_VIEWER_WADO_URI_URL: upstream.url + "/wado" });
    const { chromium } = await loadPlaywright(); browser = await chromium.launch();
    const page = await browser.newPage({ viewport: { width: 1100, height: 800 } });
    page.setDefaultTimeout(30000);
    const errors = [];
    page.on("pageerror", (error) => { errors.push(error.message); console.error("page error", error.message); });
    await page.goto(origin);
    await page.click("#source-dicomweb");
    await page.locator("#remote-list button", { hasText: STUDY }).click();
    await page.locator("#remote-list button", { hasText: SERIES }).click();
    await page.locator("#remote-list button", { hasText: QUADRANTS }).click();
    await state(page, FETCHED);
    await page.click("#remote-display");
    await state(page, SHOWN);
    // The remote W/L tool, so the drags below are window choices through
    // the folded entry point.
    await page.keyboard.press("w");
    // The warm-up drag settles, so the committed remote window is the
    // first pair before the held round starts.
    await dragBy(page, 50, -40);
    await page.waitForFunction(() => remoteOwner?.publishedFrame === 0 && remoteOwner?.remoteWindow?.center === 178.5);
    // The flush gate: while held, remoteFlushBatch records the suspended
    // batch's captured windowChoice, the entry point's epoch at queue time,
    // and returns without dispatching, exactly the wrap point the region
    // ownership control uses for applyRegion. One epoch: the flush gate
    // compares the batch's captured windowChoice against the entry point's,
    // so the entry point's bumps are what the gate reads (review pass 1,
    // S1). A batch queued while held replaces the suspended one at
    // pair.batch, so the first release dispatches the latest batch.
    await page.evaluate(() => {
      window.__f280 = { suspended: [], dispatched: [], holding: false, pending: false, pair: null, stale: null };
      const actual = remoteFlushBatch;
      // Assigned through the global object because the wrapper must replace
      // the binding the page's own scheduler calls, and the eslint block for
      // these suites names no writable remote binding.
      window.remoteFlushBatch = (pair) => {
        if (!window.__f280.holding) {
          // The record is the outcome, never the attempt: a flush the
          // epoch gate drops moves no window, so it is not dispatched. A
          // flush without the gate sends the stale batch and moves the
          // window, which the dispatched-epoch assertion below rejects.
          window.__f280.pending = false;
          const before = remoteOwner && remoteOwner.remoteWindow ? remoteOwner.remoteWindow.center : null;
          const attempted = pair.batch ? pair.batch.windowChoice : null;
          actual(pair);
          const after = remoteOwner && remoteOwner.remoteWindow ? remoteOwner.remoteWindow.center : null;
          if (after !== before) window.__f280.dispatched.push(attempted);
          return;
        }
        window.__f280.pending = true;
        if (pair.batch) window.__f280.suspended.push(pair.batch.windowChoice);
        window.__f280.pair = pair;
      };
    });
    await page.evaluate(() => { window.__f280.holding = true; });
    // The first held choice, centre 130.6875 and width 255, from the
    // published warm-up pair.
    await dragBy(page, -40, 30);
    // The flush attempt is a animation-frame later than the queue, so the
    // suspension is awaited before anything reads it.
    await page.waitForFunction(() => window.__f280.pair !== null, null, { timeout: 8000 });
    const epochA = await page.evaluate(() => {
      const pair = remotePairs.get(remoteOwner.spawn);
      return pair && pair.batch ? pair.batch.windowChoice : null;
    });
    if (epochA == null) throw new Error("the first held choice queued no batch");
    // Keep the superseded batch object in the page, for the gate assertion
    // on the batch the flush would have sent (review pass 1, S2).
    await page.evaluate(() => { window.__f280.stale = window.__f280.pair && window.__f280.pair.batch; });
    // The newer choice on the same viewport, centre 143.4375 and width
    // 280.5, from the pending first choice.
    await dragBy(page, 20, -10);
    const epochB = await page.evaluate(() => {
      const pair = remotePairs.get(remoteOwner.spawn);
      return pair && pair.batch ? pair.batch.windowChoice : null;
    });
    if (epochB == null) throw new Error("the newer choice queued no batch");
    // The first release dispatches the latest batch only.
    await page.evaluate(() => {
      window.__f280.holding = false;
      if (window.__f280.pending && window.__f280.pair) remoteFlushBatch(window.__f280.pair);
    });
    await page.waitForFunction(() => remoteOwner?.remoteWindow?.center === 143.4375);
    await page.waitForFunction(() => !window.__f280.pending);
    // The gate itself, red-capable (review pass 1, S2). The single
    // pair.batch slot is replaced at queue time, so a flush that ignores
    // the epoch would still send the newest batch and stay green on slot
    // replacement alone. The control therefore hands the flush the stale
    // batch itself: the older batch object, captured while the gate held,
    // goes back into the slot, so it is exactly the batch the flush would
    // send. A flush that ignores the entry point's epoch dispatches it and
    // moves the window and the canvas back to choice A, which the
    // dispatched-epoch and final-state assertions below reject.
    await page.evaluate(() => { window.__f280.holding = true; });
    await page.evaluate(() => { if (window.__f280.stale) window.__f280.pair.batch = window.__f280.stale; });
    await page.evaluate(() => {
      window.__f280.holding = false;
      if (window.__f280.pair) remoteFlushBatch(window.__f280.pair);
    });
    await page.waitForTimeout(300);
    // The probe copy carries only the JSON-safe record. The recorded
    // epochs are the entry point's windowChoice, a Number under the page's
    // own safe-integer choice budget (remoteNextChoice), so they transfer
    // and stringify exactly and need no conversion. The pair and stale
    // handles stay page-side: they reach the worker facts' two u64
    // identities, which are BigInt by the worker contract and have no
    // exact Number form, so spreading them into this copy made every
    // failure message's JSON.stringify below refuse to serialize, however
    // the assertions themselves would have judged.
    const flushes = await page.evaluate(() => ({
      suspended: [...window.__f280.suspended],
      dispatched: [...window.__f280.dispatched],
      holding: window.__f280.holding,
      pending: window.__f280.pending
    }));
    const window_ = await page.evaluate(() => remoteOwner.remoteWindow && { ...remoteOwner.remoteWindow });
    const pixels = await remotePixels(page);
    // The expected bytes under the newest window, LINEAR_EXACT with
    // c = 143.4375 and w = 280.5, so the comparisons are c - w/2 = 3.1875
    // and c + w/2 = 283.6875: stored 0 sits below the lower boundary and
    // draws 0, stored 64 draws ((64-143.4375)/280.5+0.5)*255 = 55.28,
    // display 55, stored 128 draws 113.47, display 113, and stored 255
    // draws 228.92, display 229.
    const want = [0, 55, 113, 229];
    assert.deepEqual(pixels, want, `the final canvas shows the newest window's bytes, got ${JSON.stringify(pixels)}`);
    assert.equal(window_.center, 143.4375);
    assert.equal(window_.width, 280.5);
    assert.ok(flushes.suspended.includes(epochA), `the older batch was never suspended: ${JSON.stringify(flushes)}`);
    assert.ok(!flushes.dispatched.includes(epochA),
      `the older batch's epoch ${epochA} dispatched after a newer choice: ${JSON.stringify(flushes)}`);
    assert.ok(flushes.dispatched.includes(epochB),
      `the newer batch's epoch ${epochB} never dispatched: ${JSON.stringify(flushes)}`);
    assert.deepEqual(errors, []);
    console.log(`remote batch supersession: suspended ${JSON.stringify(flushes.suspended)}, dispatched ${JSON.stringify(flushes.dispatched)}, window ${JSON.stringify(window_)}, pixels ${JSON.stringify(pixels)}`);
    console.log("the held remote batch never dispatches after a newer choice on the same viewport");

    // F-202 AC8. A staged instance whose transfer syntax is JPEG XL JPEG
    // Recompression refuses `unsupported-syntax` by name, the workers stay
    // usable, and a following valid instance displays. The page's
    // stage-refusal sentence is the one it writes today, the AC36
    // precedent, and the code itself is read from the reply the page
    // receives through the wrapped stage reply handler above, so a fixture
    // refused as anything but `unsupported-syntax` goes red.
    const refusal = "The remote instance could not be staged.";
    // After a settled draw. The quadrants frame above is published and
    // settled, so the release and the refusal run after a settled draw.
    await watchStageRefusalCodes(page);
    await page.click("#remote-local"); await state(page, "The DICOMweb panel is idle.");
    await page.locator("#remote-list button", { hasText: JXL }).click();
    await state(page, FETCHED);
    await page.click("#remote-display");
    await state(page, refusal);
    assert.equal(await lastStageRefusalCode(page), "unsupported-syntax",
      "the page received the named stage refusal code");
    assert.equal(await page.evaluate(() => activeViewport().remoteDisplayed), false,
      "the refusal drew no fallback frame");
    await page.locator("#remote-list button", { hasText: QUADRANTS }).click();
    await state(page, FETCHED);
    await page.click("#remote-display");
    await state(page, SHOWN);
    assert.deepEqual(await remotePixels(page), [0, 64, 128, 255],
      "the workers stay usable: the valid instance displays after the refusal");
    // Before any settled draw: a fresh page refuses first and still serves
    // the valid instance afterwards.
    const first = await browser.newPage({ viewport: { width: 1100, height: 800 } });
    first.setDefaultTimeout(30000);
    const firstErrors = [];
    first.on("pageerror", (error) => firstErrors.push(error.message));
    await first.goto(origin);
    await watchStageRefusalCodes(first);
    await first.click("#source-dicomweb");
    await first.locator("#remote-list button", { hasText: STUDY }).click();
    await first.locator("#remote-list button", { hasText: SERIES }).click();
    await first.locator("#remote-list button", { hasText: JXL }).click();
    await state(first, FETCHED);
    await first.click("#remote-display");
    await state(first, refusal);
    assert.equal(await lastStageRefusalCode(first), "unsupported-syntax",
      "the fresh page received the named stage refusal code");
    assert.equal(await first.evaluate(() => activeViewport().remoteDisplayed), false,
      "the first display is the refusal, never a fallback draw");
    await first.locator("#remote-list button", { hasText: QUADRANTS }).click();
    await state(first, FETCHED);
    await first.click("#remote-display");
    await state(first, SHOWN);
    assert.deepEqual(await remotePixels(first), [0, 64, 128, 255],
      "the workers stay usable before any draw: the valid instance displays");
    assert.deepEqual(firstErrors, []);
    console.log("AC8: the JPEG XL stage refusal names no fallback draw and the valid instance displays before and after a settled draw:", JSON.stringify(refusal));
  } finally {
    try { if (browser) await browser.close(); }
    finally {
      try { if (viewer) await stopViewer(viewer.child); }
      finally {
        try { await new Promise((resolve) => proxy.close(resolve)); }
        finally { await upstream.close(); }
      }
    }
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
