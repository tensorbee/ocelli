/* global volumeSeriesId, sourceMode, settledVolumeCapture */
// F-252 slice E, the linked cursor's browser rows over one folder of
// synthetic series. AC12's off state at open and with the toggle off,
// AC13's stack to stack draw and scroll, AC14's lifecycle over the stack
// and over the MPR planes, AC15's named planes with the turned cell and
// the oblique one, AC16's mixed layout stepping both ways, AC17's
// refusals with no F-209 link set and the notes that survive the cursor,
// and AC21's tier read from the volume worker's bind reply. The review
// rows ride the same fixtures: D1's dead MPR flight leaving busy with the
// live exchange, D2's edge to moved note, D3's sentence surviving a
// settled link pass, S1's dead follow-up post, S2's stamp taken from the
// record the plane reply carried and S3's at-once layer read.
//
// The fixtures are two synthetic CT series of four 32 by 32 mono16 slices
// in one Frame of Reference, built in this script with shortEl and longEl
// the way link.mjs builds its fixtures, PS3.3 C.7.6.2.1-1 for the planes:
//
//   series 1, the axial source. IOP `1\0\0\0\1\0`, so the first triplet,
//     the direction of increasing column index, is +x and the second, the
//     direction of increasing row index, is +y. PixelSpacing `1\1`, IPP of
//     slice k `(0, 0, k)`, Instance Number k+1. The index point (c, r) of
//     the shown slice 0 is the patient point (c, r, 0).
//   series 2, the sagittal target. IOP `0\1\0\0\0\-1`, so the columns run
//     +y from y 0 and the rows run -z from z 31. PixelSpacing `1\1`, IPP
//     of slice k `(8k, 0, 31)`, Instance Number k+1, so the stack order
//     and the spatial order agree and the planes sit at patient x = 8k.
//   series 3, two more axial slices at z 0 and 1 in the same Frame of
//     Reference, so an MPR cell holding it has a still axis of extent 2
//     and a source point at patient z 3 lies past its edge, the AC14 edge
//     row's drive.
//
// Every expected value below is computed by hand from these attributes,
// never from the page or the route: the source line's page point (x, y)
// is the index point (x - 0.5, y - 0.5) plus the patient origin, because
// the first pixel centre sits at index 0, PS3.3 C.7.6.2.1-1. The patient
// point over the source's slice 0 is (x - 0.5, y - 0.5, 0). The nearest
// sagittal slice is the k whose 8k is nearest that patient x, ties to the
// higher index as the plan's nearest-slice rule does, and the distance is
// at most 4 mm, inside the 5 mm display threshold. The located column on
// the target is the patient y and the located row satisfies
// z = 31 - row, so the row is 31 and the reply's page point,
// index + 0.5, is (y, 31.5).
//
// The MPR rows read the volume the preset builds from series 1: 32
// columns over x, 32 rows over y, 4 slices over z, 1 mm steps, PS3.3
// C.7.6.2.1-1. The named planes open at the centre of their own axis,
// floor(32 / 2) = 16 over x and y and floor(4 / 2) = 2 over z, D8's
// ruling. The worker's plane grids put the first pixel's corner at the
// plane origin, PS3.3 C.7.6.2.1.1's plane equation, so an MPR source
// pixel (c, r) on the axial plane at index 2 names the patient point
// (c, r, 2). The sagittal and coronal planes run their columns over +y
// and +x and their rows over -z from z 3, the letters A, P, H, F and
// R, L, H, F the facts reply names, so the page point of a locate is
// column + 0.5 and (3 - z) + 0.5 on both.
//
// The files carry no patient attributes and live in a temporary folder
// removed at exit. The viewer starts with OCELLI_PORT=0, the URL it
// prints is read, and it stops by its PID. The /cursor requests are
// counted through the page's network, and the volume worker's cursor
// messages through a Worker hook the init script installs.

import { viewerAction } from "./viewer-tool.mjs";
import { choosePicker } from "./select-picker.mjs";
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";

const FRAME_OF_REFERENCE = "2.25.252000";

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

/** One 32 by 32 mono16 CT slice, explicit VR little endian, no patient attributes. */
function slice({ sop, series, number, instance, position, orientation }) {
  const sopClass = "1.2.840.10008.5.1.4.1.1.2";
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(sopClass)),
    shortEl(0x0002, 0x0003, "UI", uid(sop)),
    shortEl(0x0002, 0x0010, "UI", uid("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.252")),
  ]);
  const pixels = Buffer.alloc(32 * 32 * 2);
  for (let at = 0; at < 32 * 32; at += 1) pixels.writeUInt16LE(1000 + ((at * 7) % 200), at * 2);
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    shortEl(0x0008, 0x0016, "UI", uid(sopClass)),
    shortEl(0x0008, 0x0018, "UI", uid(sop)),
    shortEl(0x0008, 0x0060, "CS", text("CT")),
    shortEl(0x0020, 0x000e, "UI", uid(series)),
    shortEl(0x0020, 0x0011, "IS", text(String(number))),
    shortEl(0x0020, 0x0013, "IS", text(String(instance))),
    shortEl(0x0020, 0x0032, "DS", text(position)),
    shortEl(0x0020, 0x0037, "DS", text(orientation)),
    shortEl(0x0020, 0x0052, "UI", uid(FRAME_OF_REFERENCE)),
    shortEl(0x0028, 0x0002, "US", u16(1)),
    shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2")),
    shortEl(0x0028, 0x0010, "US", u16(32)),
    shortEl(0x0028, 0x0011, "US", u16(32)),
    shortEl(0x0028, 0x0030, "DS", text("1\\1")),
    shortEl(0x0028, 0x0100, "US", u16(16)),
    shortEl(0x0028, 0x0101, "US", u16(16)),
    shortEl(0x0028, 0x0102, "US", u16(15)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
    shortEl(0x0028, 0x1050, "DS", text("40")),
    shortEl(0x0028, 0x1051, "DS", text("400")),
    shortEl(0x0028, 0x1052, "DS", text("-1024")),
    shortEl(0x0028, 0x1053, "DS", text("1")),
    longEl(0x7fe0, 0x0010, "OW", pixels),
  ]);
}

/** Series 1 axial at z = 0 to 3, series 2 sagittal at x = 0 to 24, and
 * series 3 two axial slices at z = 0 and 1. */
function writeFolder(folder) {
  for (let k = 0; k < 4; k += 1) {
    writeFileSync(join(folder, `axial-${k}.dcm`), slice({
      sop: `2.25.25201${k}`,
      series: "2.25.252001",
      number: 1,
      instance: k + 1,
      position: `0\\0\\${k}`,
      orientation: "1\\0\\0\\0\\1\\0",
    }));
    writeFileSync(join(folder, `sagittal-${k}.dcm`), slice({
      sop: `2.25.25202${k}`,
      series: "2.25.252002",
      number: 2,
      instance: k + 1,
      position: `${k * 8}\\0\\31`,
      orientation: "0\\1\\0\\0\\0\\-1",
    }));
  }
  for (let k = 0; k < 2; k += 1) {
    writeFileSync(join(folder, `short-${k}.dcm`), slice({
      sop: `2.25.25203${k}`,
      series: "2.25.252003",
      number: 3,
      instance: k + 1,
      position: `0\\0\\${k}`,
      orientation: "1\\0\\0\\0\\1\\0",
    }));
  }
}

/**
 * The expected target answer for one /cursor body, hand-computed from the
 * fixture's DICOM attributes, the head comment's arithmetic, never from
 * the page or the route.
 */
function expectedFromSource(body) {
  const source = body.split("\n")[0].split(" ");
  if (source[0] !== "source") throw new Error("the body's head line is not a stack source: " + source[0]);
  const x = Number(source[4]);
  const y = Number(source[5]);
  // The patient point over the source's shown slice 0, the index point
  // (x - 0.5, y - 0.5) on the axial plane, PS3.3 C.7.6.2.1-1.
  const patientX = x - 0.5;
  const patientY = y - 0.5;
  // The nearest sagittal plane, x = 8k, ties to the higher index, the
  // plan's nearest-slice rule.
  let shown = 0;
  for (let k = 1; k < 4; k += 1) {
    if (Math.abs(patientX - 8 * k) <= Math.abs(patientX - 8 * shown)) shown = k;
  }
  // The located column is the patient y and the located row satisfies
  // z = 31 - row, so the row is 31 with the source's patient z of 0. The
  // reply's page point is index + 0.5.
  return { shown, pageX: patientY + 0.5, pageY: 31.5, sourceX: x, sourceY: y };
}

function sourcePointOf(body) {
  const source = body.split("\n")[0].split(" ");
  return { x: Number(source[4]), y: Number(source[5]) };
}

/** The worker hook: every worker message body of kind cursor, recorded;
 * an incoming-message log for the tier row; and two holds the lifecycle
 * rows use. `__cursorHold` keeps the page's outgoing cursor messages from
 * reaching the worker until `__cursorReleaseHeld` posts them, and
 * `__factsHold` keeps the worker's facts replies from the page until
 * `__releaseFacts` replays them, so a mid-flight change can be made
 * between the request and the reply. The hook's own message listener runs
 * before the page's onmessage, so stopImmediatePropagation holds the
 * reply from the page without holding it from the log. */
const WORKER_HOOK = `
  window.__cursorWorkerLog = [];
  window.__volumeInLog = [];
  window.__planeLog = [];
  window.__cursorHold = false;
  window.__cursorHeld = [];
  window.__factsHold = false;
  window.__factsHeld = [];
  window.__factsReplay = false;
  const OriginalWorker = window.Worker;
  window.Worker = function (...args) {
    const worker = new OriginalWorker(...args);
    const originalPost = worker.postMessage.bind(worker);
    worker.postMessage = (...postArgs) => {
      const body = postArgs[0];
      if (body && typeof body === "object" && body.kind === "plane") {
        window.__planeLog.push({ viewport: body.viewport, index: body.index });
      }
      if (body && typeof body === "object" && body.kind === "cursor") {
        window.__cursorWorkerLog.push(JSON.parse(JSON.stringify(body)));
        if (window.__cursorHold) {
          window.__cursorHeld.push({ post: originalPost, body: JSON.parse(JSON.stringify(body)) });
          return;
        }
      }
      return originalPost(...postArgs);
    };
    worker.addEventListener("message", (event) => {
      const body = event && event.data;
      if (!(body && typeof body === "object")) return;
      window.__volumeInLog.push(JSON.parse(JSON.stringify(body)));
      if (window.__factsReplay) return;
      if (window.__factsHold && body.kind === "facts") {
        window.__factsHeld.push({ worker, body });
        event.stopImmediatePropagation();
      }
    });
    return worker;
  };
  window.__cursorReleaseHeld = () => {
    const held = window.__cursorHeld;
    window.__cursorHeld = [];
    for (const item of held) item.post(item.body);
  };
  window.__releaseFacts = () => {
    window.__factsHold = false;
    const held = window.__factsHeld;
    window.__factsHeld = [];
    for (const item of held) {
      item.worker.dispatchEvent(new MessageEvent("message", { data: item.body }));
    }
  };
  // S2, review pass 2: one viewport's oldest held facts reply, replayed
  // past the hold through the replay flag, so the newer replies stay held
  // while the released one stamps the page.
  window.__releaseFactsFor = (viewport) => {
    const at = window.__factsHeld.findIndex((item) => item.body && item.body.viewport === viewport);
    if (at < 0) return false;
    const [item] = window.__factsHeld.splice(at, 1);
    window.__factsReplay = true;
    try {
      item.worker.dispatchEvent(new MessageEvent("message", { data: item.body }));
    } finally {
      window.__factsReplay = false;
    }
    return true;
  };
`;

function watchCursor(page) {
  const requests = [];
  const responses = [];
  page.on("request", (request) => {
    if (new URL(request.url()).pathname === "/cursor" && request.method() === "POST") {
      requests.push(request);
    }
  });
  page.on("response", (response) => {
    if (new URL(response.url()).pathname === "/cursor") responses.push(response);
  });
  return { requests, responses };
}

async function openViewer(page, url, folder) {
  await page.goto(url);
  await page.locator("#folder").setInputFiles(folder);
  await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("3 series."));
  await viewerAction(page.locator("#layout"), "click");
  await page.locator('#layout-picker [aria-label="2 by 1"]').click();
  await page.locator('.cell[data-cell="0"]').click();
  await page.locator("#series-list button", { hasText: "#1" }).click();
  await page.locator('.cell[data-cell="1"]').click();
  await page.locator("#series-list button", { hasText: "#2" }).click();
  await page.waitForFunction(() => Boolean(viewports[0] && viewports[0].paintedImage && viewports[1] && viewports[1].paintedImage), null, { timeout: 10000 });
  // Both cells show their first image, the source's slice 0 the head
  // comment's arithmetic names.
  await page.waitForFunction(() => viewports[0].viewIndex === 0 && viewports[1].viewIndex === 0, null, { timeout: 10000 });
}

async function cursorLayers(page) {
  return page.evaluate(() => Array.from(document.querySelectorAll(".cell:not([hidden]) .cursor-layer"))
    .map((node) => ({
      hidden: node.hasAttribute("hidden") || window.getComputedStyle(node).display === "none",
      children: node.childElementCount,
      lines: Array.from(node.querySelectorAll("line")).map((line) => ({
        x1: Number(line.getAttribute("x1")), y1: Number(line.getAttribute("y1")),
        x2: Number(line.getAttribute("x2")), y2: Number(line.getAttribute("y2")),
      })),
      points: Array.from(node.querySelectorAll("circle")).map((dot) => ({
        cx: Number(dot.getAttribute("cx")), cy: Number(dot.getAttribute("cy")),
      })),
    })));
}

async function observeOffState(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  const problems = [];
  try {
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    await page.addInitScript(WORKER_HOOK);
    const seen = watchCursor(page);
    await openViewer(page, url, folder);
    // AC12, first half: at page open the toggle is off and pressed false.
    const pressed = await page.locator("#toggle-cursor").getAttribute("aria-pressed");
    const active = await page.locator("#toggle-cursor").getAttribute("class");
    if (pressed !== "false") problems.push(`at page open the toggle's aria-pressed is ${pressed}, not false`);
    if (active && active.split(/\s+/).includes("active")) problems.push("at page open the toggle carries the active class");
    // With it off, moving the pointer over the stack cell beside the other
    // stack cell posts nothing and draws nothing.
    const box = await page.locator('.cell[data-cell="0"]').boundingBox();
    for (const step of [0.3, 0.5, 0.7]) {
      await page.mouse.move(box.x + box.width * step, box.y + box.height * 0.5);
      await page.waitForTimeout(120);
    }
    await page.waitForTimeout(400);
    if (seen.requests.length !== 0) problems.push(`with the toggle off ${seen.requests.length} /cursor requests posted`);
    const workerLog = await page.evaluate(() => window.__cursorWorkerLog);
    if (workerLog.length !== 0) problems.push(`with the toggle off ${workerLog.length} worker cursor messages queued`);
    const layers = await cursorLayers(page);
    if (layers.some((layer) => !layer.hidden && layer.children > 0)) problems.push("with the toggle off a cursor layer drew");
    if (seen.responses.length !== 0) problems.push("with the toggle off a /cursor reply arrived");
    // S5: AC12's off state covers the MPR preset too. The preset builds
    // the three planes of series 1, the pointer crosses the axial cell,
    // and no worker cursor message is queued and no plane steps off the
    // axis centres 2, 16, 16, the head comment's volume facts.
    await page.locator('.cell[data-cell="0"]').click();
    await viewerAction(page.locator("#mpr-preset"), "click");
    await page.waitForFunction(() => [0, 1, 2].every((c) => viewports[c].mprFacts && viewports[c].mprResidency > 0), null, { timeout: 30000 });
    await page.waitForTimeout(300);
    const offCentres = await page.evaluate(() => [0, 1, 2].map((c) => viewports[c].mprIndex));
    const offBox = await page.locator('.cell[data-cell="0"]').boundingBox();
    for (const step of [0.3, 0.5, 0.7]) {
      await page.mouse.move(offBox.x + offBox.width * step, offBox.y + offBox.height * 0.5);
      await page.waitForTimeout(120);
    }
    await page.waitForTimeout(400);
    const offWorkerLog = await page.evaluate(() => window.__cursorWorkerLog);
    if (offWorkerLog.length !== 0) problems.push(`with the toggle off over the MPR preset ${offWorkerLog.length} worker cursor messages queued`);
    const offMpr = await page.evaluate(() => [0, 1, 2].map((c) => viewports[c].mprIndex));
    if (offMpr.join() !== offCentres.join()) {
      problems.push(`with the toggle off the planes stepped from ${JSON.stringify(offCentres)} to ${JSON.stringify(offMpr)}`);
    }
    if (seen.requests.length !== 0) problems.push("with the toggle off over the MPR preset a /cursor request posted");
  } finally {
    await browser.close();
  }
  return problems;
}

async function cursorStackRasters(page, shown) {
  // The native stack renderer publishes into its existing Canvas2D.
  // Wait for the actual sagittal target raster, independently of its SVG.
  const state = await page.waitForFunction((slice) => {
    const pixels = [0, 1].map(cell => {
      const view = viewports[cell];
      const image = view.paintedImage;
      const canvas = view.dom.canvas;
      const paint = view.viewContext;
      if (!image || image !== currentImage(view) || view.mprMode || view.remoteDisplayed || view.tileMode ||
          !canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) ||
          !(paint instanceof window.CanvasRenderingContext2D) || paint.canvas !== canvas ||
          canvas.width !== 32 || canvas.height !== 32) return null;
      const row = Array.from(paint.getImageData(0, 16, 32, 1).data);
      return { cell, shown: view.viewIndex, seriesUid: image.info.seriesUid, sopUid: image.info.sopInstanceUid,
        frameOfReferenceUid: image.info.frameOfReferenceUid, extent: [canvas.width, canvas.height], row };
    });
    return pixels.every(Boolean) && pixels[0].shown === 0 && pixels[1].shown === slice ? pixels : null;
  }, shown);
  try { return await state.jsonValue(); } finally { await state.dispose(); }
}

async function observeStackToStack(url, chromium, folder, receipts = null) {
  const browser = await chromium.launch({ headless: true });
  const problems = [];
  try {
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    await page.addInitScript(WORKER_HOOK);
    const seen = watchCursor(page);
    await openViewer(page, url, folder);
    await receipts?.reach(page);
    await viewerAction(page.locator("#toggle-cursor"), "click");
    const pressed = await page.locator("#toggle-cursor").getAttribute("aria-pressed");
    if (pressed !== "true") problems.push(`after the click the toggle's aria-pressed is ${pressed}, not true`);
    // AC13: the pointer over the source cell asks once, the target draws
    // the reply's point and scrolls to the named slice.
    const box = await page.locator('.cell[data-cell="0"]').boundingBox();
    await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.5);
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="1"] .cursor-layer');
      return Boolean(layer && !layer.hasAttribute("hidden") && window.getComputedStyle(layer).display !== "none" && layer.childElementCount > 0);
    }, null, { timeout: 10000 });
    if (seen.requests.length !== 1) problems.push(`the first pointer frame posted ${seen.requests.length} /cursor requests, not 1`);
    const body = seen.requests[0].postData();
    const want = expectedFromSource(body);
    const reply = await seen.responses[0].json();
    const answer = Array.isArray(reply.targets) ? reply.targets[0] : null;
    const primaryRequests = seen.requests.length;
    let drawnPoint;
    if (!answer || answer.cell !== 1) problems.push("the reply's first answer does not name cell 1");
    if (answer && answer.shown !== want.shown) {
      problems.push(`the reply names shown ${answer.shown}, the hand-computed slice is ${want.shown}`);
    }
    if (answer && (Math.abs(answer.x - want.pageX) > 1e-9 || Math.abs(answer.y - want.pageY) > 1e-9)) {
      problems.push(`the reply's page point is (${answer.x}, ${answer.y}), the hand-computed point is (${want.pageX}, ${want.pageY})`);
    }
    // The target scrolled to the named slice.
    const shown = await page.evaluate(() => viewports[1].viewIndex);
    if (shown !== want.shown) problems.push(`the target shows ${shown}, the reply named ${want.shown}`);
    // The drawn layer is the two full-span lines and the point, in the
    // cell's own pixels, and the point sits at the reply's page point
    // through the page's own layout transform.
    // The drawn layer is the two full-span lines, each painted as an
    // under and an over stroke, and the point, in the cell's own pixels.
    const layers = await cursorLayers(page);
    const target = layers[1];
    if (!target || target.hidden || target.children !== 5 || target.lines.length !== 4 || target.points.length !== 1) {
      problems.push("the target's cursor layer is not two painted lines and a point: " + JSON.stringify(target));
    } else {
      const cellBox = await page.locator('.cell[data-cell="1"]').boundingBox();
      const horizontal = target.lines[0];
      const vertical = target.lines[2];
      const dot = target.points[0];
      const twin = (line, other) => line.x1 === other.x1 && line.y1 === other.y1
        && line.x2 === other.x2 && line.y2 === other.y2;
      if (!twin(horizontal, target.lines[1]) || !twin(vertical, target.lines[3])) {
        problems.push("the under and over strokes of one segment disagree: " + JSON.stringify(target.lines));
      }
      const within = (got, expected) => Math.abs(got - expected) <= 1e-6;
      if (!within(horizontal.y1, dot.cy) || !within(horizontal.y2, dot.cy)
        || !within(horizontal.x1, 0) || !within(horizontal.x2, cellBox.width)) {
        problems.push(`the horizontal line is not full span at the point: ${JSON.stringify(horizontal)}, cell width ${cellBox.width}`);
      }
      if (!within(vertical.x1, dot.cx) || !within(vertical.x2, dot.cx)
        || !within(vertical.y1, 0) || !within(vertical.y2, cellBox.height)) {
        problems.push(`the vertical line is not full span at the point: ${JSON.stringify(vertical)}, cell height ${cellBox.height}`);
      }
      // The page's own clientToImage reads the drawn point back to the
      // reply's page point.
      const readBack = await page.evaluate(({ clientX, clientY }) => {
        const point = clientToImage(viewports[1], clientX, clientY);
        return point ? { x: point.x, y: point.y } : null;
      }, { clientX: cellBox.x + dot.cx, clientY: cellBox.y + dot.cy });
      drawnPoint = readBack;
      if (!readBack || Math.abs(readBack.x - answer.x) > 1e-6 || Math.abs(readBack.y - answer.y) > 1e-6) {
        problems.push(`the drawn point reads back as ${JSON.stringify(readBack)}, the reply's page point is (${answer.x}, ${answer.y})`);
      }
    }
    // The source draws no layer of its own: the targets are the other
    // cells, never the source.
    if (layers[0] && !layers[0].hidden && layers[0].children > 0) problems.push("the source cell drew a cursor layer");
    const rasters = receipts && await cursorStackRasters(page, want.shown);
    // D1: a refusal whose answer names a different slice still scrolls the
    // target. The pointer sits at image page x 30.7 on the source's slice
    // 0, the index point 30.2, so the patient point is (30.2, 10, 0) by
    // PS3.3 C.7.6.2.1-1, the head comment's arithmetic. The sagittal
    // planes sit at patient x = 8k, so the nearest is slice 3 at x 24 and
    // the distance is 6.2 mm, past the 5 mm display threshold, so the
    // route refuses the draw and still names slice 3. The target scrolls
    // to 3 and draws nothing, the position sync cornerstone3D 5.8.2 keeps
    // by syncing before its display filters.
    await page.evaluate(() => showIndex(viewports[1], 0));
    await page.waitForFunction(() => viewports[1].viewIndex === 0 && viewports[1].paintedImage, null, { timeout: 10000 });
    const farCount = seen.requests.length;
    const far = await page.evaluate(() => imageToClient(viewports[0], { x: 30.7, y: 10.5 }));
    await page.mouse.move(far.x, far.y);
    await page.waitForFunction(() => viewports[1].viewIndex === 3, null, { timeout: 10000 });
    await page.waitForTimeout(400);
    if (seen.responses.length <= farCount) {
      problems.push("the threshold reply did not arrive");
    } else {
      const refused = await seen.responses[seen.responses.length - 1].json();
      const answer = Array.isArray(refused.targets) ? refused.targets[0] : null;
      if (!answer || answer.refused !== "threshold" || answer.shown !== 3) {
        problems.push(`the reply at patient x 30.2 is ${JSON.stringify(answer)}, not a threshold refusal naming slice 3`);
      }
    }
    const refusedLayers = await cursorLayers(page);
    if (refusedLayers[1] && !refusedLayers[1].hidden && refusedLayers[1].children > 0) {
      problems.push("the target whose answer refused the draw drew a cursor anyway");
    }
    // AC12, second half: off again, every layer clears. A later pointer
    // move posts nothing.
    await viewerAction(page.locator("#toggle-cursor"), "click");
    await page.waitForTimeout(100);
    const cleared = await cursorLayers(page);
    if (cleared.some((layer) => !layer.hidden && layer.children > 0)) problems.push("after off a cursor layer stayed drawn");
    const offPressed = await page.locator("#toggle-cursor").getAttribute("aria-pressed");
    if (offPressed !== "false") problems.push(`after off the toggle's aria-pressed is ${offPressed}, not false`);
    const count = seen.requests.length;
    await page.mouse.move(box.x + box.width * 0.4, box.y + box.height * 0.4);
    await page.waitForTimeout(300);
    if (seen.requests.length !== count) problems.push("with the toggle off a later pointer move posted a /cursor request");
    const workerLog = await page.evaluate(() => window.__cursorWorkerLog);
    if (workerLog.length !== 0) problems.push(`the stack rows queued ${workerLog.length} worker cursor messages`);
    if (receipts) {
      const [kind, sourceCell, frameUid, , x, y] = body.split("\n")[0].split(" ");
      receipts.settle({ native: seen.responses[0].status(), primaryRequests, pressed,
        head: { kind, cell: Number(sourceCell), frameUid, page: [Number(x), Number(y)] },
        answer, patient: reply.point, targets: (reply.targets || []).length, shown, layers, drawnPoint, rasters,
        thresholdShown: await page.evaluate(() => viewports[1].viewIndex),
        cleared, offPressed, offRequests: seen.requests.length - count, workerMessages: workerLog.length });
    }
    // D4: the slice-intersection note survives the cursor, the note's own
    // rule the fix keeps. The target cell holds slice intersection beside
    // the parallel axial series 3, so its link note names the parallel
    // refusal, and with the cursor on a drawn answer and the pointer's
    // departure, whose clear sweeps every layer, leave the note alone.
    await viewerAction(page.locator("#toggle-cursor"), "click");
    await page.locator('.cell[data-cell="1"]').click();
    await page.locator("#series-list button", { hasText: "#3" }).click();
    await page.waitForFunction(() => viewports[1].paintedImage && viewports[1].viewIndex === 0, null, { timeout: 10000 });
    await viewerAction(page.locator("#toggle-sliceinter"), "click");
    await page.waitForFunction(() => {
      const note = viewports[1] && viewports[1].dom && viewports[1].dom.linkNote;
      return Boolean(note && !note.hidden && note.textContent.includes("the planes are parallel"));
    }, null, { timeout: 15000 });
    const noteAt = await page.evaluate(() => imageToClient(viewports[0], { x: 16.5, y: 16.5 }));
    await page.mouse.move(noteAt.x, noteAt.y);
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="1"] .cursor-layer');
      return Boolean(layer && !layer.hasAttribute("hidden") && window.getComputedStyle(layer).display !== "none" && layer.childElementCount > 0);
    }, null, { timeout: 10000 });
    const noteHolder = await page.locator('.cell[data-cell="1"]').boundingBox();
    await page.mouse.move(noteHolder.x + noteHolder.width * 0.5, noteHolder.y + noteHolder.height * 0.5);
    await page.waitForTimeout(400);
    const parallelNote = await noteOf(page, 1);
    if (!parallelNote.includes("the planes are parallel")) {
      problems.push(`the slice-intersection note did not survive the cursor: ${JSON.stringify(parallelNote)}`);
    }
  } finally {
    await browser.close();
  }
  return problems;
}

/** A bounded node-side poll, the waiting the request counts need: the
 * counts live here, and Playwright's waitForFunction runs in the page. */
async function waitFor(what, bound, timeoutMs = 10000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    if (what()) return;
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  throw new Error("timed out waiting for " + bound);
}

/** The client point of one page pixel of an MPR cell's plane, through the
 * page's own plane box and its inverse mapping, the transforms the marks
 * use. The test computes no transform of its own. */
async function planeClientOf(page, cell, pageX, pageY) {
  return page.evaluate(([c, x, y]) => {
    const vp = viewports[c];
    const box = volumePlaneBox(vp);
    const client = box ? volumePlaneClient(vp.mprFacts, box, x, y) : null;
    return client ? { x: client.x, y: client.y } : null;
  }, [cell, pageX, pageY]);
}

/** The plane page pixel the page itself reads back at one client point,
 * volumePoint's own undoing of the cell's display turn. */
async function volumeReadBack(page, cell, clientX, clientY) {
  return page.evaluate(([c, x, y]) => {
    const point = volumePoint(viewports[c], { clientX: x, clientY: y });
    return point ? { x: point.x, y: point.y } : null;
  }, [cell, clientX, clientY]);
}

/** The drawn cursor dot's client position in one cell, or null. */
async function cursorDotClient(page, cell) {
  return page.evaluate((c) => {
    const layer = document.querySelector(`.cell[data-cell="${c}"] .cursor-layer`);
    const dot = layer && !layer.hasAttribute("hidden") ? layer.querySelector("circle") : null;
    if (!dot) return null;
    const box = document.querySelector(`.cell[data-cell="${c}"]`).getBoundingClientRect();
    return { x: box.left + Number(dot.getAttribute("cx")), y: box.top + Number(dot.getAttribute("cy")) };
  }, cell);
}

/** One cell's link note text, or "" while it is hidden. */
async function noteOf(page, cell) {
  return page.evaluate((c) => {
    const note = viewports[c] && viewports[c].dom && viewports[c].dom.linkNote;
    return note && !note.hidden ? note.textContent : "";
  }, cell);
}

/** One cell's cursor note text, or "" while it is hidden. The cursor's
 * sentences live in their own note element, D3, review pass 2, beside the
 * link note the F-209 refusals write. */
async function cursorNoteOf(page, cell) {
  return page.evaluate((c) => {
    const note = viewports[c] && viewports[c].dom && viewports[c].dom.cursorNote;
    return note && !note.hidden ? note.textContent : "";
  }, cell);
}

async function observeLifecycle(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  const problems = [];
  try {
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    await page.addInitScript(WORKER_HOOK);
    const seen = watchCursor(page);
    await openViewer(page, url, folder);
    await viewerAction(page.locator("#toggle-cursor"), "click");
    const box = await page.locator('.cell[data-cell="0"]').boundingBox();
    // Hold the first reply so pointer frames run faster than it.
    let release = null;
    let held = 0;
    await page.route("**/cursor", async (route) => {
      const response = await route.fetch();
      if (held++ === 0) {
        await new Promise((resolve) => { release = resolve; });
      }
      await route.fulfill({ response });
    });
    // AC14: the first exchange goes out and is held; further pointer
    // frames replace the want and never post a second request.
    await page.mouse.move(box.x + box.width * 0.2, box.y + box.height * 0.5);
    await waitFor(() => seen.requests.length > 0, "the first /cursor request");
    for (const step of [0.35, 0.5, 0.65, 0.8]) {
      await page.mouse.move(box.x + box.width * step, box.y + box.height * 0.5);
      await page.waitForTimeout(120);
    }
    if (seen.requests.length !== 1) {
      problems.push(`while the first exchange was in flight ${seen.requests.length} requests posted, not 1`);
    }
    // The held reply names the first frame's slice. A newer pointer state
    // replaces the want, so once it lands a second exchange posts and the
    // final state is the second body's, never the first's.
    const firstBody = seen.requests[0].postData();
    const first = expectedFromSource(firstBody);
    release();
    await waitFor(() => seen.requests.length > 1, "the second exchange");
    const secondBody = seen.requests[1].postData();
    const second = expectedFromSource(secondBody);
    const secondPoint = sourcePointOf(secondBody);
    const firstPoint = sourcePointOf(firstBody);
    if (secondPoint.x === firstPoint.x) {
      problems.push("the second exchange carried the first frame's pointer state, so the replacement shows nothing");
    }
    if (first.shown === second.shown) {
      problems.push("the two frames name the same slice, so the replacement row shows nothing");
    }
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="1"] .cursor-layer');
      return Boolean(layer && !layer.hasAttribute("hidden") && window.getComputedStyle(layer).display !== "none" && layer.childElementCount > 0);
    }, null, { timeout: 10000 });
    const shown = await page.evaluate(() => viewports[1].viewIndex);
    if (shown !== second.shown) {
      problems.push(`the target shows ${shown}, the second exchange named ${second.shown}, the first named ${first.shown}`);
    }
    // AC14: a target whose shown slice changed mid-flight draws nothing
    // stale and is not moved. Hold one more reply, scroll the target by
    // hand, then let the reply land: its ticket is still the latest, so
    // only the target's own commit rule can refuse it.
    let release2 = null;
    let held2 = 0;
    await page.unroute("**/cursor");
    await page.route("**/cursor", async (route) => {
      const response = await route.fetch();
      if (held2++ === 0) {
        await new Promise((resolve) => { release2 = resolve; });
      }
      await route.fulfill({ response });
    });
    await page.mouse.move(box.x + box.width * 0.3, box.y + box.height * 0.5);
    await waitFor(() => seen.requests.length > 2, "the third exchange");
    const manual = (second.shown + 1) % 4;
    await page.evaluate((index) => showIndex(viewports[1], index), manual);
    await page.waitForFunction((index) => viewports[1].viewIndex === index, manual, { timeout: 10000 });
    release2();
    await page.waitForTimeout(500);
    const afterManual = await page.evaluate(() => viewports[1].viewIndex);
    if (afterManual !== manual) {
      problems.push(`the held reply moved the target to ${afterManual}, the slice it changed to mid-flight is ${manual}`);
    }
    const layers = await cursorLayers(page);
    if (layers[1] && !layers[1].hidden && layers[1].children > 0) {
      problems.push("the target whose shown slice changed mid-flight drew a stale cursor");
    }
    // The toggle-off drop: hold a reply, turn the toggle off, then let the
    // reply land under its dead ticket.
    let release3 = null;
    let held3 = 0;
    await page.unroute("**/cursor");
    await page.route("**/cursor", async (route) => {
      const response = await route.fetch();
      if (held3++ === 0) {
        await new Promise((resolve) => { release3 = resolve; });
      }
      await route.fulfill({ response });
    });
    await viewerAction(page.locator("#toggle-cursor"), "click");
    await viewerAction(page.locator("#toggle-cursor"), "click");
    await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.5);
    await waitFor(() => seen.requests.length > 3, "the fourth exchange");
    await viewerAction(page.locator("#toggle-cursor"), "click");
    release3();
    await page.waitForTimeout(500);
    const droppedShown = await page.evaluate(() => viewports[1].viewIndex);
    if (droppedShown !== manual) {
      problems.push(`the dropped reply moved the target to ${droppedShown}, the slice the reader chose is ${manual}`);
    }
    const droppedLayers = await cursorLayers(page);
    if (droppedLayers.some((layer) => !layer.hidden && layer.children > 0)) {
      problems.push("after the toggle-off drop a cursor layer drew");
    }
    // S1: the ticket half of the commit rule, pinned apart from the toggle
    // being off. The block above left the toggle off and the target on the
    // reader's slice. The toggle goes on, the exchange goes out held, the
    // toggle goes off and on again, so the cursor is on and the ticket has
    // moved twice while the flight stayed live, and the released reply is
    // dropped under its dead ticket: no move, no draw.
    let release4 = null;
    let held4 = 0;
    await page.unroute("**/cursor");
    await page.route("**/cursor", async (route) => {
      try {
        const response = await route.fetch();
        if (held4++ === 0) {
          await new Promise((resolve) => { release4 = resolve; });
        }
        await route.fulfill({ response });
      } catch {
        // The route's plumbing can lose the race with the block's own
        // unroute, and the row reads the page's state, never the route's,
        // so a lost hold or fulfil is not a row's answer.
      }
    });
    await viewerAction(page.locator("#toggle-cursor"), "click");
    await page.mouse.move(box.x + box.width * 0.7, box.y + box.height * 0.5);
    await waitFor(() => seen.requests.length > 4, "the fifth exchange");
    await viewerAction(page.locator("#toggle-cursor"), "click");
    await viewerAction(page.locator("#toggle-cursor"), "click");
    release4();
    await page.waitForTimeout(500);
    // The row means something only if the held reply names a move: the
    // request snapshotted the reader's slice, so a reply whose shown
    // differs would move the target under a live ticket.
    const ticketReply = await seen.responses[seen.responses.length - 1].json();
    const ticketAnswer = Array.isArray(ticketReply.targets) ? ticketReply.targets[0] : null;
    if (!ticketAnswer || ticketAnswer.shown === manual) {
      problems.push(`the held reply names shown ${JSON.stringify(ticketAnswer && ticketAnswer.shown)}, the reader's slice ${manual}, so the ticket row shows no move`);
    }
    const ticketShown = await page.evaluate(() => viewports[1].viewIndex);
    if (ticketShown !== manual) {
      problems.push(`the reply under the bumped ticket moved the target to ${ticketShown}, the slice the reader chose is ${manual}`);
    }
    const ticketLayers = await cursorLayers(page);
    if (ticketLayers.some((layer) => !layer.hidden && layer.children > 0)) {
      problems.push("the reply under the bumped ticket drew a cursor");
    }
    // S2: a dropped exchange returns at once. The toggle's off and on
    // kills a held exchange's ticket while its reply is still held, a
    // later live exchange completes and draws, and a third exchange goes
    // out held with a newer pointer frame queued behind it. Releasing the
    // dead reply then must sweep no layer, queue no worker message and
    // leave busy to the live flight: no further request posts and the
    // drawn layer survives.
    await page.unroute("**/cursor");
    // The pointer over the sagittal cell at image page (16.5, 31.2) names
    // patient z 31.5 - 31.2 = 0.3, the sagittal rows running -z from z 31
    // by PS3.3 C.7.6.2.1.1, so the axial target's nearest slice 0 sits
    // 0.3 mm away, inside the threshold, and the kept answer draws at
    // once. The cell's centre would name z 15.5, a threshold refusal that
    // draws nothing.
    const draw1 = await page.evaluate(() => imageToClient(viewports[1], { x: 16.5, y: 31.2 }));
    await page.mouse.move(draw1.x, draw1.y);
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="0"] .cursor-layer');
      return Boolean(layer && !layer.hasAttribute("hidden") && window.getComputedStyle(layer).display !== "none" && layer.childElementCount > 0);
    }, null, { timeout: 10000 });
    let release5 = null;
    let held5 = 0;
    await page.route("**/cursor", async (route) => {
      const response = await route.fetch();
      if (held5++ === 0) {
        await new Promise((resolve) => { release5 = resolve; });
      }
      await route.fulfill({ response });
    });
    const s2Count = seen.requests.length;
    const s2a = await page.evaluate(() => imageToClient(viewports[0], { x: 16.5, y: 16.5 }));
    await page.mouse.move(s2a.x, s2a.y);
    await waitFor(() => seen.requests.length > s2Count, "the exchange whose ticket dies");
    await viewerAction(page.locator("#toggle-cursor"), "click");
    await viewerAction(page.locator("#toggle-cursor"), "click");
    await page.mouse.move(draw1.x, draw1.y);
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="0"] .cursor-layer');
      return Boolean(layer && !layer.hasAttribute("hidden") && window.getComputedStyle(layer).display !== "none" && layer.childElementCount > 0);
    }, null, { timeout: 10000 });
    // The hold-everything route stacks on the hold-first one, so the dead
    // reply stays inside the first handler while the live one is held here.
    const s2Held = [];
    await page.route("**/cursor", async (route) => {
      const response = await route.fetch();
      await new Promise((resolve) => { s2Held.push(resolve); });
      await route.fulfill({ response });
    });
    const s2c = await page.evaluate(() => imageToClient(viewports[1], { x: 17.5, y: 31.2 }));
    await page.mouse.move(s2c.x, s2c.y);
    await waitFor(() => seen.requests.length > s2Count + 2, "the live exchange held");
    const s2w = await page.evaluate(() => imageToClient(viewports[0], { x: 17.5, y: 16.5 }));
    await page.mouse.move(s2w.x, s2w.y);
    await page.waitForTimeout(300);
    if (seen.requests.length !== s2Count + 3) {
      problems.push(`a pointer frame while the live exchange flew posted ${seen.requests.length - s2Count - 2} requests, not 0`);
    }
    release5();
    await page.waitForTimeout(500);
    if (seen.requests.length !== s2Count + 3) {
      problems.push(`the dropped exchange's tail posted ${seen.requests.length - s2Count - 3} requests, not 0`);
    }
    const s2Worker = await page.evaluate(() => window.__cursorWorkerLog.length);
    if (s2Worker !== 0) {
      problems.push(`the dropped exchange's tail queued ${s2Worker} worker cursor messages, not 0`);
    }
    const s2Layers = await cursorLayers(page);
    if (!s2Layers[0] || s2Layers[0].hidden || s2Layers[0].children === 0) {
      problems.push("the dropped exchange's tail swept the layer the live exchange drew");
    }
    while (s2Held.length) s2Held.shift()();
    await page.waitForTimeout(300);
    await page.unroute("**/cursor");
  } finally {
    await browser.close();
  }
  return problems;
}

/**
 * AC15 and AC21, over the MPR preset's 3 by 1 layout of series 1, with D3's
 * turned-cell row and D2's oblique row. The preset opens the axial plane at
 * z index 2 and the sagittal and coronal planes at x and y index 16,
 * floor(4 / 2) and floor(32 / 2), D8's ruling, the head comment's volume
 * facts. The pointer over the axial cell at plane page (10.7, 20.7) probes
 * pixel (10, 20), whose corner is the patient point (10, 20, 2) by the
 * plane equation, PS3.3 C.7.6.2.1.1, so the sagittal target moves from its
 * axis centre 16 to 10, the distance 0 mm at the moved index, and draws at
 * the page point (20.5, 1.5), the column the patient y 20 names and the
 * row 3 - z = 1, and the coronal target moves to y 20 and draws at
 * (10.5, 1.5). The test reads both drawn points back through the page's
 * own volumePoint, never through arithmetic of its own.
 */
async function collectNamedMprPlanes(page, withPixels) {
  return page.evaluate(pixels => [0, 1, 2].map(viewport => {
    const vp = viewports[viewport], canvas = vp.mprCanvas;
    const samples = [];
    if (pixels && canvas?.width && canvas.height) {
      const copy = document.createElement("canvas");
      copy.width = canvas.width;
      copy.height = canvas.height;
      const context = copy.getContext("2d");
      context.drawImage(canvas, 0, 0);
      for (const part of [1, 2]) samples.push(Array.from(context.getImageData(
        Math.floor(canvas.width * part / 3), Math.floor(canvas.height / 2), 1, 1).data));
    }
    return {
      viewport, generation: vp.mprGeneration, series: volumeSeriesId(vp.seriesKey), residency: vp.mprResidency,
      local: sourceMode === "folder" && !vp.mprRemote && !vp.remoteDisplayed,
      mode: vp.mprShownSnap?.mode, index: vp.mprShownSnap?.index, gpu: vp.mprGpu,
      settled: settledVolumeCapture(vp), visible: canvas?.checkVisibility({ checkVisibilityCSS: true, checkOpacity: true }),
      bind: window.__volumeInLog.findLast(message => message.kind === "status" && "gpu" in message &&
        message.viewport === viewport && message.generation === vp.mprGeneration), samples,
    };
  }), withPixels);
}

async function observeMprPreset(url, chromium, folder, receipts) {
  const browser = await chromium.launch({ headless: true });
  const problems = [];
  let tier = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    await page.addInitScript(WORKER_HOOK);
    const seen = watchCursor(page);
    await openViewer(page, url, folder);
    await page.locator('.cell[data-cell="0"]').click();
    await viewerAction(page.locator("#mpr-preset"), "click");
    await page.waitForFunction(() => [0, 1, 2].every((c) => viewports[c].mprFacts && viewports[c].mprResidency > 0), null, { timeout: 30000 });
    await page.waitForTimeout(500);
    // AC21: the tier the run resolves, taken from the worker's own bind
    // reply and claimed as nothing else.
    const bind = await page.evaluate(() => window.__volumeInLog.find((m) => m.kind === "status" && "gpu" in m) || null);
    if (!bind || (bind.gpu !== 0 && bind.gpu !== 1)) {
      problems.push(`the volume worker's bind answered ${JSON.stringify(bind)}, not a tier the run can claim`);
    } else {
      tier = bind.gpu;
    }
    const centres = await page.evaluate(() => [0, 1, 2].map((c) => viewports[c].mprIndex));
    if (centres[0] !== 2 || centres[1] !== 16 || centres[2] !== 16) {
      problems.push(`the preset opened the planes at ${JSON.stringify(centres)}, not the axis centres 2, 16, 16`);
    }
    await receipts?.reachMpr(page);
    await viewerAction(page.locator("#toggle-cursor"), "click");
    const initial = receipts && await collectNamedMprPlanes(page, false);
    const offsets = receipts && await page.evaluate(() => [window.__cursorWorkerLog.length, window.__volumeInLog.length]);
    const nativeStart = seen.requests.length;
    // AC15: the pointer over the axial cell steps and draws both named
    // planes through the worker's answer.
    const at = await planeClientOf(page, 0, 10.7, 20.7);
    await page.mouse.move(at.x, at.y);
    await page.waitForFunction(() => viewports[1].mprIndex === 10 && viewports[2].mprIndex === 20, null, { timeout: 15000 });
    await page.waitForTimeout(500);
    const stepped = await page.evaluate(() => [0, 1, 2].map((c) => viewports[c].mprIndex));
    if (stepped[0] !== 2) problems.push(`the axial source cell stepped to ${stepped[0]}, its own plane stays at 2`);
    // The drawn points read back through the page's own volumePoint at the
    // hand-computed page pixels, the sagittal (20.5, 1.5) and the coronal
    // (10.5, 1.5).
    for (const [cell, want] of [[1, { x: 20.5, y: 1.5 }], [2, { x: 10.5, y: 1.5 }]]) {
      const dot = await cursorDotClient(page, cell);
      if (!dot) {
        problems.push(`the MPR target cell ${cell} drew no cursor dot`);
        continue;
      }
      const readBack = await volumeReadBack(page, cell, dot.x, dot.y);
      if (!readBack || Math.abs(readBack.x - want.x) > 1e-6 || Math.abs(readBack.y - want.y) > 1e-6) {
        problems.push(`cell ${cell}'s drawn point reads back as ${JSON.stringify(readBack)}, the hand-computed page point is (${want.x}, ${want.y})`);
      }
      const words = await cursorNoteOf(page, cell);
      if (words !== "") problems.push(`cell ${cell}'s answer named words: ${words}`);
    }
    if (receipts) {
      await page.waitForFunction(() => [0, 1, 2].every(cell => settledVolumeCapture(viewports[cell])));
      const exchanged = await page.evaluate(([sent, received]) => {
        const request = window.__cursorWorkerLog.slice(sent).findLast(message =>
          message.source?.viewport === 0 && message.source.column === 10 && message.source.row === 20);
        const tail = window.__volumeInLog.slice(received);
        const reply = request && tail.find(message => message.kind === "cursor" && message.id === request.id);
        const presented = tail.flatMap(message => message.kind === "events" ? message.events : []);
        return { request, reply, presented };
      }, offsets);
      const dots = await Promise.all([1, 2].map(async viewport => {
        const dot = await cursorDotClient(page, viewport);
        return { viewport, ...(dot && await volumeReadBack(page, viewport, dot.x, dot.y)) };
      }));
      const native = seen.requests.slice(nativeStart);
      assert.equal(native.length, 1, "expected the MPR point's single native follow-up");
      const [followUp] = native;
      const response = seen.responses.find(item => item.request() === followUp) ??
        await page.waitForResponse(item => item.request() === followUp);
      receipts.settleMpr({ ...exchanged, initial, drawn: await collectNamedMprPlanes(page, true),
        dots, followUp: { body: followUp.postData(), status: response.status(), reply: await response.json() },
        pressed: await page.locator("#toggle-cursor").getAttribute("aria-pressed"),
      });
    }
    // D3: the same target read back through a 90 degree planar turn. The
    // wheel turns the sagittal cell, then the pointer names patient
    // (16, 12, 2), which moves the sagittal plane from 10 to 16 and draws
    // at the page point (12.5, 1.5), the column y 12 and the row 3 - 2.
    // The turn is the cell's own display transform, so the drawn point
    // must read back through volumePoint's undoing of it.
    await page.locator('.cell[data-cell="1"]').click();
    await viewerAction(page.locator("#tool-rotate-planar"), "click");
    const box1 = await page.locator('.cell[data-cell="1"]').boundingBox();
    await page.mouse.move(box1.x + box1.width / 2, box1.y + box1.height / 2);
    for (let i = 0; i < 9; i += 1) {
      await page.mouse.wheel(0, 40);
      await page.waitForTimeout(30);
    }
    await viewerAction(page.locator("#tool-scroll"), "click").catch(() => {});
    await page.waitForFunction(() => viewports[1].rotation === 90, null, { timeout: 10000 });
    await page.waitForTimeout(500);
    // The positioning move over the sagittal cell made it the source, and
    // its answer followed the axial plane to the point's nearest slice.
    // The axial plane returns to 2, so the turned row's pointer names
    // patient (16, 12, 2) and the draw reads back at the answered page
    // point (12.5, 1.5), the row 3 - 2.
    await page.evaluate(() => showIndex(viewports[0], 2));
    await page.waitForFunction(() => viewports[0].mprIndex === 2, null, { timeout: 10000 });
    await page.waitForTimeout(300);
    const turned = await planeClientOf(page, 0, 16.7, 12.7);
    await page.mouse.move(turned.x, turned.y);
    await page.waitForFunction(() => viewports[1].mprIndex === 16, null, { timeout: 15000 });
    await page.waitForTimeout(500);
    const turnedDot = await cursorDotClient(page, 1);
    if (!turnedDot) {
      problems.push("the turned sagittal cell drew no cursor dot");
    } else {
      const turnedBack = await volumeReadBack(page, 1, turnedDot.x, turnedDot.y);
      if (!turnedBack || Math.abs(turnedBack.x - 12.5) > 1e-6 || Math.abs(turnedBack.y - 1.5) > 1e-6) {
        problems.push(`the turned cell's drawn point reads back as ${JSON.stringify(turnedBack)}, the answered page point is (12.5, 1.5)`);
      }
    }
    // D2 and AC15's oblique half: the coronal cell switched to oblique
    // draws the cursor where the point locates on it and names
    // oblique-fixed-centre, and its angles stay 0, the plane unturned by
    // the cursor.
    await choosePicker(page, page.locator('.cell[data-cell="2"] .mpr-select'), "oblique");
    await page.waitForFunction(() => viewports[2].mprMode === "oblique" && viewports[2].mprFacts, null, { timeout: 30000 });
    await page.waitForTimeout(500);
    await page.mouse.move(at.x, at.y);
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="2"] .cursor-layer');
      return Boolean(layer && !layer.hasAttribute("hidden") && window.getComputedStyle(layer).display !== "none" && layer.childElementCount > 0);
    }, null, { timeout: 15000 });
    const obliqueNote = await cursorNoteOf(page, 2);
    if (obliqueNote !== "This oblique plane does not follow the cursor yet.") {
      problems.push(`the oblique target's note reads ${JSON.stringify(obliqueNote)}, not the plan's sentence`);
    }
    const angles = await page.evaluate(() => ({ h: viewports[2].mprHorizontal, v: viewports[2].mprVertical }));
    if (angles.h !== 0 || angles.v !== 0) {
      problems.push(`the oblique plane followed the cursor by turning to ${JSON.stringify(angles)}`);
    }
    // AC17: the cursor works with no F-209 link set. None of the link
    // picker's toggles is on, and the stepping and drawing above happened
    // anyway, so the target set never read the link state. The mutation
    // coupling cursorTargets to the link state leaves every draw above
    // undone.
    const linkSet = await page.evaluate(() => ({ scroll: links.scroll, window: links.window, zoom: links.zoom }));
    if (linkSet.scroll || linkSet.window || linkSet.zoom) {
      problems.push("a F-209 link was set, so the independence row shows nothing");
    }
    // AC14, mode change: the drawn layer clears when the cell changes MPR
    // mode, the plan's "the layer is cleared when the cell enters or
    // leaves an MPR mode". The turned row left the sagittal draw on
    // cell 1, the pointer's last position having been the axial source,
    // so the row has a draw to read. The sagittal cell switches to
    // coronal and the row reads its layer empty at once, before any later
    // draw can fill it, S3, review pass 2: read after the facts wait, the
    // moved answer's own pending entry would clear the layer first and
    // the clear the row is named for would hide.
    const beforeMode = await cursorLayers(page);
    if (!beforeMode[1] || beforeMode[1].hidden || beforeMode[1].children === 0) {
      problems.push("cell 1 holds no drawn cursor before the mode-change row, so the row shows nothing");
    }
    await choosePicker(page, page.locator('.cell[data-cell="1"] .mpr-select'), "coronal");
    const afterMode = await cursorLayers(page);
    if (afterMode[1] && !afterMode[1].hidden && afterMode[1].children > 0) {
      problems.push("the sagittal cell's cursor stayed drawn through the mode change");
    }
    await page.waitForFunction(() => viewports[1].mprMode === "coronal" && viewports[1].mprFacts, null, { timeout: 30000 });
    // AC14, generation change: the exchange goes out held, the coronal
    // cell returns to the stack and re-enters coronal, so its generation
    // and residency changed mid-flight, and the released message's stale
    // generation refuses whole. Nothing stale draws and the re-entered
    // plane is not moved by the cursor.
    await page.evaluate(() => { window.__cursorHold = true; });
    await page.mouse.move(at.x + 3, at.y);
    await page.waitForFunction(() => window.__cursorHeld.length > 0, null, { timeout: 15000 });
    await choosePicker(page, page.locator('.cell[data-cell="1"] .mpr-select'), "stack");
    await choosePicker(page, page.locator('.cell[data-cell="1"] .mpr-select'), "coronal");
    await page.waitForFunction(() => viewports[1].mprMode === "coronal" && viewports[1].mprFacts, null, { timeout: 30000 });
    await page.evaluate(() => { window.__cursorHold = false; });
    const refusalBefore = await page.evaluate(() => window.__volumeInLog.length);
    await page.evaluate(() => window.__cursorReleaseHeld());
    // The worker answers the stale generation with a refusal, which rides
    // the status kind, ok false.
    await page.waitForFunction((before) => window.__volumeInLog.some((m, at) => at >= before
      && m.kind === "status" && m.ok === false), refusalBefore, { timeout: 15000 });
    await page.waitForTimeout(300);
    const afterGeneration = await cursorLayers(page);
    if (afterGeneration[1] && !afterGeneration[1].hidden && afterGeneration[1].children > 0) {
      problems.push("the re-entered cell drew a cursor from the reply its stale generation refused");
    }
    // AC14, shown slice changed mid-flight: the facts replies are held, so
    // the reader's scroll moves the coronal cell to 4 while its stamp
    // still names the re-entry centre 16. The pointer then names patient
    // (20, 6, 2), pixel (20, 6) of the axial source plane by the plane
    // equation, PS3.3 C.7.6.2.1.1. The worker answers on the plane it
    // holds, the reader's coronal 4: the point's y 6 is 2 mm off that
    // plane, outside the dead zone, so the record names moved 6 and echoes
    // the index 4. The echo names coronal 4 while the page's stamp still
    // names coronal 16, so the commit rule refuses: nothing draws and the
    // cell is not moved.
    await page.evaluate(() => { window.__factsHold = true; });
    await page.evaluate(() => showIndex(viewports[1], 4));
    await page.waitForFunction(() => viewports[1].mprIndex === 4, null, { timeout: 10000 });
    const lagged = await planeClientOf(page, 0, 20.7, 6.7);
    await page.mouse.move(lagged.x, lagged.y);
    await page.waitForTimeout(600);
    const lagIndex = await page.evaluate(() => viewports[1].mprIndex);
    if (lagIndex !== 4) {
      problems.push(`the cursor moved the mid-flight-changed cell to ${lagIndex}, the reader's slice is 4`);
    }
    const lagLayers = await cursorLayers(page);
    if (lagLayers[1] && !lagLayers[1].hidden && lagLayers[1].children > 0) {
      problems.push("the cell whose shown slice changed mid-flight drew a stale cursor");
    }
    await page.evaluate(() => window.__releaseFacts());
    await page.waitForFunction(() => viewports[1].mprShownStamp && viewports[1].mprShownStamp.index === 4, null, { timeout: 10000 });
    await page.waitForTimeout(300);
    const lagLate = await cursorLayers(page);
    if (lagLate[1] && !lagLate[1].hidden && lagLate[1].children > 0) {
      problems.push("the refused answer drew late, after the stamp caught up");
    }
    // S6: a repaint before the moved plane lands keeps the deferred draw.
    // The coronal cell sits at 4 and the pointer names patient (20, 12, 2)
    // on the axial source, pixel (20, 12), so the coronal target's
    // distance is 8 mm, past the 5 mm display threshold, and the answer
    // moves it to 12. The facts replies stay held, so the stamp still
    // names 4 while the move is in flight: a repaint then must keep the
    // deferred entry, and the released facts reply, whose recorded index
    // is the move's 12, draws at the answered page point (20.5, 1.5), the
    // column x 20 and the row 3 - 2.
    await page.evaluate(() => { window.__factsHold = true; });
    const repaint = await planeClientOf(page, 0, 20.7, 12.7);
    await page.mouse.move(repaint.x, repaint.y);
    await page.waitForFunction(() => viewports[1].mprIndex === 12, null, { timeout: 15000 });
    await page.evaluate(() => paintOverlays(viewports[1]));
    await page.waitForTimeout(200);
    const keptEntry = await cursorLayers(page);
    if (keptEntry[1] && !keptEntry[1].hidden && keptEntry[1].children > 0) {
      problems.push("the deferred draw landed before the move did, so the S6 row shows nothing");
    }
    await page.evaluate(() => window.__releaseFacts());
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="1"] .cursor-layer');
      return Boolean(layer && !layer.hasAttribute("hidden") && window.getComputedStyle(layer).display !== "none" && layer.childElementCount > 0);
    }, null, { timeout: 15000 });
    const deferredDot = await cursorDotClient(page, 1);
    const deferredBack = deferredDot ? await volumeReadBack(page, 1, deferredDot.x, deferredDot.y) : null;
    if (!deferredBack || Math.abs(deferredBack.x - 20.5) > 1e-6 || Math.abs(deferredBack.y - 1.5) > 1e-6) {
      problems.push(`the deferred draw reads back as ${JSON.stringify(deferredBack)}, the answered page point is (20.5, 1.5)`);
    }
    // S3: an MPR source keeps one exchange in flight. The route holds
    // every /cursor reply, so the follow-up post never completes: ten
    // pointer frames over the axial source replace the want and post one
    // /cursor request through the one worker leg, the count the ruling
    // asks for. The exchange's flight owns busy across the worker leg and
    // the post, so a newer pointer state waits instead of posting.
    const held = [];
    await page.route("**/cursor", async (route) => {
      try {
        const response = await route.fetch();
        await new Promise((resolve) => { held.push(resolve); });
        await route.fulfill({ response });
      } catch {
        // The route's plumbing can lose the race with the block's own
        // unroute or the close, and the row reads the page's state, never
        // the route's, so a lost hold or fulfil is not a row's answer.
      }
    });
    const s3Posts = seen.requests.length;
    const s3Worker = await page.evaluate(() => window.__cursorWorkerLog.length);
    const s3Box = await page.locator('.cell[data-cell="0"]').boundingBox();
    for (const step of [0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.35, 0.55, 0.75]) {
      await page.mouse.move(s3Box.x + s3Box.width * step, s3Box.y + s3Box.height * 0.5);
      await page.waitForTimeout(60);
    }
    await page.waitForTimeout(800);
    const s3After = seen.requests.length - s3Posts;
    if (s3After !== 1) {
      problems.push(`ten pointer frames over an MPR source posted ${s3After} /cursor requests, not 1`);
    }
    const s3WorkerAfter = await page.evaluate(() => window.__cursorWorkerLog.length);
    if (s3WorkerAfter !== s3Worker + 1) {
      problems.push(`ten pointer frames over an MPR source queued ${s3WorkerAfter - s3Worker} worker cursor messages, not 1`);
    }
    while (held.length) held.pop()();
    // The ten frames left a want no row reads, and the released reply would
    // send it straight into this route's hold, so it goes before the
    // release and the block ends with the page idle and the route gone.
    await page.evaluate(() => { cursorState.want = null; });
    await page.waitForFunction(() => !cursorState.busy && !cursorFrame, null, { timeout: 15000 });
    // The hold-everything route served its block, so it goes: a later
    // exchange's post must complete for its flight to end.
    await page.unroute("**/cursor");
    // D1, review pass 2: an MPR source's dead exchange leaves busy with the
    // live one. The worker hook holds the exchange's message, the toggle's
    // off and on replaces the flight, a second message is held, and
    // releasing only the dead one must end nothing: the three pointer
    // frames that follow queue no third worker message, the count the
    // ruling asks for. The mutation calls cursorFlightDone
    // unconditionally, the dead reply clears busy, and the next frame
    // queues a third message.
    await page.evaluate(() => { window.__cursorHold = true; });
    const d1First = await planeClientOf(page, 0, 10.7, 20.7);
    await page.mouse.move(d1First.x, d1First.y);
    await page.waitForFunction(() => window.__cursorHeld.length > 0, null, { timeout: 15000 });
    await viewerAction(page.locator("#toggle-cursor"), "click");
    await viewerAction(page.locator("#toggle-cursor"), "click");
    const d1Second = await planeClientOf(page, 0, 12.7, 20.7);
    await page.mouse.move(d1Second.x, d1Second.y);
    await page.waitForFunction(() => window.__cursorHeld.length > 1, null, { timeout: 15000 });
    const d1Before = await page.evaluate(() => window.__cursorWorkerLog.length);
    await page.evaluate(() => { const item = window.__cursorHeld.shift(); item.post(item.body); });
    await page.waitForTimeout(600);
    const d1Busy = await page.evaluate(() => cursorState.busy);
    if (!d1Busy) {
      problems.push("the dead MPR exchange's reply cleared busy while the live one still flew");
    }
    for (const x of [14.7, 18.7, 22.7]) {
      const at = await planeClientOf(page, 0, x, 20.7);
      await page.mouse.move(at.x, at.y);
      await page.waitForTimeout(150);
    }
    await page.waitForTimeout(600);
    const d1After = await page.evaluate(() => window.__cursorWorkerLog.length);
    if (d1After !== d1Before) {
      problems.push(`the dead exchange's tail queued ${d1After - d1Before} worker cursor messages, not 0`);
    }
    await page.evaluate(() => { window.__cursorHold = false; });
    await page.evaluate(() => window.__cursorReleaseHeld());
    await page.waitForFunction(() => !cursorState.busy && !cursorFrame, null, { timeout: 15000 });
    await page.waitForTimeout(400);
    // D1's post-shaped row, the ruling's own clauses: hold a post, toggle
    // off and on, hold a second, release the first, and count two worker
    // messages. The dead post's reply is dropped under its ticket and its
    // tail must end nothing, or the next pointer frame sends a third
    // exchange and the count rises to three. The mutation drops the tail's
    // flight check, the dead tail clears busy, and the third message
    // queues.
    const postResolvers = [];
    await page.route("**/cursor", async (route) => {
      try {
        const response = await route.fetch();
        await new Promise((resolve) => { postResolvers.push(resolve); });
        await route.fulfill({ response });
      } catch {
        // The route's plumbing can lose the race with the block's own
        // unroute, and the row reads the page's worker count, never the
        // route's, so a lost hold or fulfil is not a row's answer.
      }
    });
    const d1pWorkerBefore = await page.evaluate(() => window.__cursorWorkerLog.length);
    const d1p1 = await planeClientOf(page, 0, 10.7, 20.7);
    await page.mouse.move(d1p1.x, d1p1.y);
    await waitFor(() => postResolvers.length > 0, "the first held post");
    await viewerAction(page.locator("#toggle-cursor"), "click");
    await viewerAction(page.locator("#toggle-cursor"), "click");
    const d1p2 = await planeClientOf(page, 0, 12.7, 20.7);
    await page.mouse.move(d1p2.x, d1p2.y);
    await waitFor(() => postResolvers.length > 1, "the second held post");
    const d1pCount = await page.evaluate(() => window.__cursorWorkerLog.length);
    if (d1pCount !== d1pWorkerBefore + 2) {
      problems.push(`the two exchanges queued ${d1pCount - d1pWorkerBefore} worker messages, not 2, so the row shows nothing`);
    }
    postResolvers.shift()();
    await page.waitForTimeout(600);
    for (const x of [14.7, 18.7, 22.7]) {
      const at = await planeClientOf(page, 0, x, 20.7);
      await page.mouse.move(at.x, at.y);
      await page.waitForTimeout(150);
    }
    await page.waitForTimeout(600);
    const d1pAfter = await page.evaluate(() => window.__cursorWorkerLog.length);
    if (d1pAfter !== d1pCount) {
      problems.push(`the dead post's tail queued ${d1pAfter - d1pCount} worker messages past the two, not 0`);
    }
    // The three frames left a want no row reads, and the second release
    // would send it straight into this route's hold, so it goes before the
    // drain and the block ends with the page idle and the route gone.
    await page.evaluate(() => { cursorState.want = null; });
    while (postResolvers.length) postResolvers.shift()();
    await page.waitForFunction(() => !cursorState.busy && !cursorFrame, null, { timeout: 15000 });
    await page.unroute("**/cursor");
    // S2, review pass 2: the stamp is the record the accepted facts reply
    // carried, never the live field. The coronal plane returns to its
    // entry centre 16 and the facts land, so the stamp and the worker hold
    // 16. The probe at plane page (10.7, 10.7) names pixel (10, 10) of the
    // axial plane at index 2, the patient point (10, 10, 2) by the plane
    // equation, PS3.3 C.7.6.2.1.1, so the coronal target at 16 is 6 mm
    // away, past the 5 mm display threshold, and the answer moves it to 10
    // while the plane message carries 10. The reader then scrolls the
    // target to 11 while both facts replies are held, so the live field is
    // 11 under a stamp that still names 16. Releasing the first reply
    // stamps the move's own 10 and the deferred draw fires at the answered
    // page point (10.5, 1.5), the column x 10 and the row 3 - 2. The next
    // probe names patient (11, 11, 2) and the worker, holding the second
    // plane, answers kept at index 11: the stamp still names 10, so the
    // answer draws nothing until the second reply lands and stamps 11.
    await page.evaluate(() => showIndex(viewports[1], 16));
    await page.waitForFunction(() => viewports[1].mprShownStamp && viewports[1].mprShownStamp.index === 16, null, { timeout: 15000 });
    await page.evaluate(() => { window.__factsHold = true; });
    const s2a = await planeClientOf(page, 0, 10.7, 10.7);
    await page.mouse.move(s2a.x, s2a.y);
    await page.waitForFunction(() => viewports[1].mprIndex === 10, null, { timeout: 15000 });
    await page.waitForFunction(() => window.__planeLog.some((m) => m.viewport === 1 && m.index === 10), null, { timeout: 15000 });
    await page.evaluate(() => showIndex(viewports[1], 11));
    await page.waitForFunction(() => window.__planeLog.some((m) => m.viewport === 1 && m.index === 11), null, { timeout: 15000 });
    // D2, review pass 2: the release is only honest when the reply it
    // releases is already held. Under load the worker's reply can land
    // after the release, the release then returns false, the reply stays
    // held for good, the deferred draw never fires and the drawn-dot wait
    // times out, which was this row's flake. Each release waits for its
    // held reply first and the row fails by name when the release finds
    // nothing to release.
    await page.waitForFunction(() => window.__factsHeld.some((item) => item.body && item.body.viewport === 1), null, { timeout: 15000 });
    const firstReleased = await page.evaluate(() => window.__releaseFactsFor(1));
    if (!firstReleased) {
      throw new Error("the first facts release for viewport 1 found no held reply to release");
    }
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="1"] .cursor-layer');
      const dot = layer && !layer.hasAttribute("hidden") ? layer.querySelector("circle") : null;
      if (!dot) return false;
      const box = document.querySelector('.cell[data-cell="1"]').getBoundingClientRect();
      const point = volumePoint(viewports[1], { clientX: box.left + Number(dot.getAttribute("cx")), clientY: box.top + Number(dot.getAttribute("cy")) });
      return Boolean(point && Math.abs(point.x - 10.5) <= 1e-6 && Math.abs(point.y - 1.5) <= 1e-6);
    }, null, { timeout: 15000 });
    const s2b = await planeClientOf(page, 0, 11.7, 11.7);
    await page.mouse.move(s2b.x, s2b.y);
    await page.waitForTimeout(800);
    const s2Index = await page.evaluate(() => viewports[1].mprIndex);
    if (s2Index !== 11) {
      problems.push(`the probe over the second plane moved the target to ${s2Index}, the reader's scroll is 11`);
    }
    const s2Layers = await cursorLayers(page);
    if (s2Layers[1] && !s2Layers[1].hidden && s2Layers[1].children > 0) {
      problems.push("the answer echoing the second index drew while the stamp still named the first reply's index");
    }
    await page.waitForFunction(() => window.__factsHeld.some((item) => item.body && item.body.viewport === 1), null, { timeout: 15000 });
    const secondReleased = await page.evaluate(() => window.__releaseFactsFor(1));
    if (!secondReleased) {
      throw new Error("the second facts release for viewport 1 found no held reply to release");
    }
    await page.waitForFunction(() => viewports[1].mprShownStamp && viewports[1].mprShownStamp.index === 11, null, { timeout: 15000 });
    const s2c = await planeClientOf(page, 0, 12.7, 11.7);
    await page.mouse.move(s2c.x, s2c.y);
    await page.waitForTimeout(600);
    const s2Drawn = await cursorDotClient(page, 1);
    if (!s2Drawn) {
      problems.push("the same answer drew nothing after the second reply landed, so the row shows nothing");
    }
    await page.evaluate(() => window.__releaseFacts());
  } finally {
    await browser.close();
  }
  return { problems, tier };
}

/**
 * AC16, AC17's named refusal and the enter and leave clears, over a 2 by 2
 * layout of three MPR cells and one stack cell, all series 1 in one Frame
 * of Reference. The volume facts are the head comment's: 32 columns over x,
 * 32 rows over y, 4 slices over z, 1 mm steps, the planes at the axis
 * centres 2, 16, 16. A stack source point at image page (x, y) on slice k
 * names the patient point (x - 0.5, y - 0.5, k) by PS3.3 C.7.6.2.1-1's
 * pixel-centre rule, and an MPR source pixel (c, r) on the axial plane at
 * index 2 names (c, r, 2) by the plane equation, PS3.3 C.7.6.2.1.1. The
 * located page point is index + 0.5 on every grid, the sagittal and
 * coronal rows running -z from z 3.
 */
async function observeMixed(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  const problems = [];
  try {
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    await page.addInitScript(WORKER_HOOK);
    const seen = watchCursor(page);
    await openViewer(page, url, folder);
    await viewerAction(page.locator("#layout"), "click");
    await page.locator('#layout-picker [aria-label="2 by 2"]').click();
    for (const cell of [1, 2, 3]) {
      await page.locator(`.cell[data-cell="${cell}"]`).click();
      await page.locator("#series-list button", { hasText: "#1" }).click();
    }
    await page.waitForFunction(() => [1, 2, 3].every((c) => viewports[c] && viewports[c].paintedImage), null, { timeout: 10000 });
    await choosePicker(page, page.locator('.cell[data-cell="0"] .mpr-select'), "axial");
    await choosePicker(page, page.locator('.cell[data-cell="1"] .mpr-select'), "sagittal");
    await choosePicker(page, page.locator('.cell[data-cell="2"] .mpr-select'), "coronal");
    await page.waitForFunction(() => [0, 1, 2].every((c) => viewports[c].mprFacts && viewports[c].mprResidency > 0), null, { timeout: 30000 });
    await page.waitForFunction(() => viewports[3].viewIndex === 0, null, { timeout: 10000 });
    await page.waitForTimeout(300);
    await viewerAction(page.locator("#toggle-cursor"), "click");
    // AC16, MPR source: the pointer at plane page (6.7, 9.7) on the axial
    // cell probes pixel (6, 9), patient (6, 9, 2) by the plane equation,
    // PS3.3 C.7.6.2.1.1, the axial plane at its entry centre 2. The stack
    // target scrolls to the nearest slice z 2 and draws at page (6.5, 9.5),
    // the located column 6 and row 9. The sagittal target at plane x 16 is
    // 10 mm from the point, past the 5 mm display threshold, so it moves to
    // 6 and draws at page (9.5, 1.5), the column y 9 and the row 3 - 2. The
    // coronal target at plane y 16 moves to 9 and draws at (6.5, 1.5). The
    // MPR source reaches /cursor through the worker reply's forwarded
    // point, so a request posts.
    const posts = seen.requests.length;
    const sourceAt = await planeClientOf(page, 0, 6.7, 9.7);
    await page.mouse.move(sourceAt.x, sourceAt.y);
    await page.waitForFunction(() => viewports[3].viewIndex === 2, null, { timeout: 15000 });
    await page.waitForTimeout(500);
    if (seen.requests.length <= posts) problems.push("the MPR source posted no /cursor request");
    const stackShown = await page.evaluate(() => viewports[3].viewIndex);
    if (stackShown !== 2) problems.push(`the stack target shows ${stackShown}, the nearest slice is 2`);
    const stackDot = await cursorDotClient(page, 3);
    const stackBack = stackDot
      ? await page.evaluate(({ clientX, clientY }) => {
        const point = clientToImage(viewports[3], clientX, clientY);
        return point ? { x: point.x, y: point.y } : null;
      }, { clientX: stackDot.x, clientY: stackDot.y })
      : null;
    if (!stackBack || Math.abs(stackBack.x - 6.5) > 1e-6 || Math.abs(stackBack.y - 9.5) > 1e-6) {
      problems.push(`the stack target's drawn point reads back as ${JSON.stringify(stackBack)}, the hand point is (6.5, 9.5)`);
    }
    const mprStepped = await page.evaluate(() => [0, 1, 2].map((c) => viewports[c].mprIndex));
    if (mprStepped[0] !== 2) problems.push(`the axial source cell stepped to ${mprStepped[0]}, its own plane stays at 2`);
    for (const [cell, want] of [[1, { x: 9.5, y: 1.5 }], [2, { x: 6.5, y: 1.5 }]]) {
      const dot = await cursorDotClient(page, cell);
      const readBack = dot ? await volumeReadBack(page, cell, dot.x, dot.y) : null;
      if (!readBack || Math.abs(readBack.x - want.x) > 1e-6 || Math.abs(readBack.y - want.y) > 1e-6) {
        problems.push(`the mixed MPR-source row's cell ${cell} reads back as ${JSON.stringify(readBack)}, the hand point is (${want.x}, ${want.y})`);
      }
    }
    // AC16, stack source: the pointer at image page (6.5, 9.5) on the
    // stack cell's slice 2 names patient (6, 9, 2) by PS3.3 C.7.6.2.1-1's
    // pixel-centre rule. The axial target's plane sits at z 2, the point's
    // own slice, so the answer is kept and draws at page (6.5, 9.5). The
    // sagittal target's plane sits at 6, the point's own slice, kept, drawn
    // at (9.5, 1.5), and the coronal at 9, kept, drawn at (6.5, 1.5). A
    // source never moves.
    const stackAt = await page.evaluate(() => imageToClient(viewports[3], { x: 6.5, y: 9.5 }));
    await page.mouse.move(stackAt.x, stackAt.y);
    await page.waitForTimeout(600);
    const stepped = await page.evaluate(() => [0, 1, 2].map((c) => viewports[c].mprIndex).concat([viewports[3].viewIndex]));
    if (stepped[0] !== 2 || stepped[1] !== 6 || stepped[2] !== 9) {
      problems.push(`the planes sit at ${JSON.stringify(stepped)}, the point's own slices 2, 6, 9`);
    }
    if (stepped[3] !== 2) problems.push(`the stack source scrolled to ${stepped[3]}, a source never moves`);
    for (const [cell, want] of [[0, { x: 6.5, y: 9.5 }], [1, { x: 9.5, y: 1.5 }], [2, { x: 6.5, y: 1.5 }]]) {
      const dot = await cursorDotClient(page, cell);
      const readBack = dot ? await volumeReadBack(page, cell, dot.x, dot.y) : null;
      if (!readBack || Math.abs(readBack.x - want.x) > 1e-6 || Math.abs(readBack.y - want.y) > 1e-6) {
        problems.push(`the mixed stack-source row's cell ${cell} reads back as ${JSON.stringify(readBack)}, the hand point is (${want.x}, ${want.y})`);
      }
    }
    // D2's edge half: the sagittal cell returns to the stack, takes the
    // two-slice series 3 and re-enters as an axial plane of extent 2, the
    // entry centre floor(2 / 2) = 1. The stack cell shows slice 3, patient
    // z 3, and the pointer names (10, 20, 3). The point's still coordinate
    // lies past the volume's edge, so the answer is edge and kept: the
    // plane stays, the cursor draws at the located page point (10.5, 20.5)
    // and the cell names the edge sentence, AC9's edge rows and D2.
    await choosePicker(page, page.locator('.cell[data-cell="1"] .mpr-select'), "stack");
    await page.locator('.cell[data-cell="1"]').click();
    await page.locator("#series-list button", { hasText: "#3" }).click();
    await page.waitForFunction(() => viewports[1].paintedImage, null, { timeout: 10000 });
    await choosePicker(page, page.locator('.cell[data-cell="1"] .mpr-select'), "axial");
    await page.waitForFunction(() => viewports[1].mprMode === "axial" && viewports[1].mprFacts, null, { timeout: 30000 });
    await page.waitForTimeout(300);
    await page.evaluate(() => showIndex(viewports[3], 3));
    await page.waitForFunction(() => viewports[3].viewIndex === 3 && viewports[3].paintedImage, null, { timeout: 10000 });
    const edgeAt = await page.evaluate(() => imageToClient(viewports[3], { x: 10.5, y: 20.5 }));
    await page.mouse.move(edgeAt.x, edgeAt.y);
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="1"] .cursor-layer');
      return Boolean(layer && !layer.hasAttribute("hidden") && window.getComputedStyle(layer).display !== "none" && layer.childElementCount > 0);
    }, null, { timeout: 15000 });
    const edgeDot = await cursorDotClient(page, 1);
    const edgeBack = edgeDot ? await volumeReadBack(page, 1, edgeDot.x, edgeDot.y) : null;
    if (!edgeBack || Math.abs(edgeBack.x - 10.5) > 1e-6 || Math.abs(edgeBack.y - 20.5) > 1e-6) {
      problems.push(`the edge answer drew at ${JSON.stringify(edgeBack)}, the located page point is (10.5, 20.5)`);
    }
    const edgeNote = await cursorNoteOf(page, 1);
    if (edgeNote !== "The cursor is beyond this volume.") {
      problems.push(`the edge target's note reads ${JSON.stringify(edgeNote)}, not the plan's sentence`);
    }
    const edgeIndex = await page.evaluate(() => viewports[1].mprIndex);
    if (edgeIndex !== 1) problems.push(`the edge answer moved the plane to ${edgeIndex}, an edge answer keeps it at 1`);
    // D2, review pass 2: the moved answer clears the sentence the edge
    // answer wrote, so the drawn cursor is never beside a stale sentence.
    // The stack source goes to slice 0, so the pointer names (11, 20, 0)
    // by PS3.3 C.7.6.2.1-1's pixel-centre rule, the point lies inside the
    // two-slice volume, and the axial plane held at 1 moves to 0 at
    // distance 0: the answer is moved, the plane moves, the cursor draws
    // at the located page point (11.5, 20.5) and the cell's cursor note is
    // empty.
    await page.evaluate(() => showIndex(viewports[3], 0));
    await page.waitForFunction(() => viewports[3].viewIndex === 0 && viewports[3].paintedImage, null, { timeout: 10000 });
    const inAt = await page.evaluate(() => imageToClient(viewports[3], { x: 11.5, y: 20.5 }));
    await page.mouse.move(inAt.x, inAt.y);
    await page.waitForFunction(() => viewports[1].mprIndex === 0, null, { timeout: 15000 });
    // The draw the row reads is the moved answer's own: the poll waits for
    // the dot whose read-back is the hand-computed located point, because a
    // predecessor exchange's forwarded reply can redraw its own point while
    // the moved answer's facts reply is still in flight.
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="1"] .cursor-layer');
      const dot = layer && !layer.hasAttribute("hidden") ? layer.querySelector("circle") : null;
      if (!dot) return false;
      const box = document.querySelector('.cell[data-cell="1"]').getBoundingClientRect();
      const point = volumePoint(viewports[1], { clientX: box.left + Number(dot.getAttribute("cx")), clientY: box.top + Number(dot.getAttribute("cy")) });
      return Boolean(point && Math.abs(point.x - 11.5) <= 1e-6 && Math.abs(point.y - 20.5) <= 1e-6);
    }, null, { timeout: 15000 });
    const inDot = await cursorDotClient(page, 1);
    const inBack = inDot ? await volumeReadBack(page, 1, inDot.x, inDot.y) : null;
    if (!inBack || Math.abs(inBack.x - 11.5) > 1e-6 || Math.abs(inBack.y - 20.5) > 1e-6) {
      problems.push(`the moved answer drew at ${JSON.stringify(inBack)}, the located page point is (11.5, 20.5)`);
    }
    const inNote = await cursorNoteOf(page, 1);
    if (inNote !== "") {
      problems.push(`the moved answer left the cursor note ${JSON.stringify(inNote)}, the edge sentence the last answer wrote is stale`);
    }
    // AC17 and D4: the stack cell holds slice intersection, so its link
    // note names the MPR cells' refusal, an MPR mode drawing its plane in
    // the volume worker, F-209's mpr word. The MPR cells are cursor
    // sources and targets at the same time, and the refusal stays named
    // while the cursor works: a drawn answer, the toggle's own clear, and
    // the note holder becoming the source, whose sweep clears its layer,
    // each leave the note alone.
    await page.locator('.cell[data-cell="3"]').click();
    await viewerAction(page.locator("#toggle-sliceinter"), "click");
    await page.waitForFunction(() => {
      const note = viewports[3] && viewports[3].dom && viewports[3].dom.linkNote;
      return Boolean(note && !note.hidden && note.textContent.includes("an MPR mode draws its plane in the volume worker"));
    }, null, { timeout: 15000 });
    const refAt = await planeClientOf(page, 0, 6.7, 9.7);
    await page.mouse.move(refAt.x, refAt.y);
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="3"] .cursor-layer');
      return Boolean(layer && !layer.hasAttribute("hidden") && window.getComputedStyle(layer).display !== "none" && layer.childElementCount > 0);
    }, null, { timeout: 15000 });
    let refusalNote = await noteOf(page, 3);
    if (!refusalNote.includes("an MPR mode draws its plane in the volume worker")) {
      problems.push(`the mpr refusal note did not survive the drawn answer: ${JSON.stringify(refusalNote)}`);
    }
    await viewerAction(page.locator("#toggle-cursor"), "click");
    refusalNote = await noteOf(page, 3);
    if (!refusalNote.includes("an MPR mode draws its plane in the volume worker")) {
      problems.push(`the mpr refusal note did not survive the toggle's clear: ${JSON.stringify(refusalNote)}`);
    }
    await viewerAction(page.locator("#toggle-cursor"), "click");
    await page.mouse.move(refAt.x, refAt.y);
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="3"] .cursor-layer');
      return Boolean(layer && !layer.hasAttribute("hidden") && window.getComputedStyle(layer).display !== "none" && layer.childElementCount > 0);
    }, null, { timeout: 15000 });
    const holder = await page.locator('.cell[data-cell="3"]').boundingBox();
    await page.mouse.move(holder.x + holder.width * 0.5, holder.y + holder.height * 0.5);
    await page.waitForTimeout(400);
    refusalNote = await noteOf(page, 3);
    if (!refusalNote.includes("an MPR mode draws its plane in the volume worker")) {
      problems.push(`the mpr refusal note did not survive the cursor: ${JSON.stringify(refusalNote)}`);
    }
    // The layer is cleared when the cell enters or leaves an MPR mode, the
    // plan's drawing rule. A drawn cursor on the stack cell goes with the
    // cell's entry into an MPR mode, and a drawn cursor on the MPR cell
    // goes with its return to the stack, each before any reply or sweep.
    await page.mouse.move(refAt.x, refAt.y);
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="3"] .cursor-layer');
      return Boolean(layer && !layer.hasAttribute("hidden") && window.getComputedStyle(layer).display !== "none" && layer.childElementCount > 0);
    }, null, { timeout: 15000 });
    await choosePicker(page, page.locator('.cell[data-cell="3"] .mpr-select'), "axial");
    const entered = await cursorLayers(page);
    if (entered[3] && !entered[3].hidden && entered[3].children > 0) {
      problems.push("the stack cell's cursor stayed drawn through its entry into an MPR mode");
    }
    await page.waitForFunction(() => viewports[3].mprMode === "axial" && viewports[3].mprFacts, null, { timeout: 30000 });
    await page.waitForTimeout(300);
    await page.mouse.move(refAt.x, refAt.y);
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="3"] .cursor-layer');
      return Boolean(layer && !layer.hasAttribute("hidden") && window.getComputedStyle(layer).display !== "none" && layer.childElementCount > 0);
    }, null, { timeout: 15000 });
    await choosePicker(page, page.locator('.cell[data-cell="3"] .mpr-select'), "stack");
    await page.waitForFunction(() => !viewports[3].mprMode, null, { timeout: 10000 });
    const left = await cursorLayers(page);
    if (left[3] && !left[3].hidden && left[3].children > 0) {
      problems.push("the MPR cell's cursor stayed drawn through its return to the stack");
    }
    // D3, review pass 2: the cursor writes its sentences into its own note
    // element in the cell, beside the link note, so a settled link pass
    // cannot erase the cursor's sentence while the oblique cursor stays
    // drawn. The coronal cell switches to oblique, the pointer over the
    // stack cell draws on it and names the oblique sentence, and one wheel
    // step on the stack cell, whose reference-line pass settles every
    // viewport's notice, leaves the sentence and the draw alone.
    await choosePicker(page, page.locator('.cell[data-cell="2"] .mpr-select'), "oblique");
    await page.waitForFunction(() => viewports[2].mprMode === "oblique" && viewports[2].mprFacts, null, { timeout: 30000 });
    await page.waitForTimeout(300);
    await page.evaluate(() => showIndex(viewports[3], 0));
    await page.waitForFunction(() => viewports[3].viewIndex === 0 && viewports[3].paintedImage, null, { timeout: 10000 });
    const settleAt = await page.evaluate(() => imageToClient(viewports[3], { x: 16.5, y: 16.5 }));
    await page.mouse.move(settleAt.x, settleAt.y);
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="2"] .cursor-layer');
      return Boolean(layer && !layer.hasAttribute("hidden") && window.getComputedStyle(layer).display !== "none" && layer.childElementCount > 0);
    }, null, { timeout: 15000 });
    const settleNote = await cursorNoteOf(page, 2);
    if (settleNote !== "This oblique plane does not follow the cursor yet.") {
      problems.push(`the oblique target's cursor note reads ${JSON.stringify(settleNote)}, not the plan's sentence`);
    }
    await page.mouse.wheel(0, 100);
    await page.waitForFunction(() => viewports[3].viewIndex === 1, null, { timeout: 10000 });
    await page.waitForTimeout(600);
    const afterSettle = await cursorLayers(page);
    if (!afterSettle[2] || afterSettle[2].hidden || afterSettle[2].children === 0) {
      problems.push("the wheel step's link pass swept the oblique cell's drawn cursor");
    }
    const keptSentence = await cursorNoteOf(page, 2);
    if (keptSentence !== "This oblique plane does not follow the cursor yet.") {
      problems.push(`the wheel step's link pass left the oblique note ${JSON.stringify(keptSentence)}, not the plan's sentence`);
    }
    const settledLink = await noteOf(page, 2);
    if (settledLink !== "") {
      problems.push(`the oblique cell's link note reads ${JSON.stringify(settledLink)}, the cursor's sentence is not the link note's`);
    }
    // S1, review pass 2: the MPR source's follow-up post dies with its
    // ticket too, and cursorReply's ticket check is the only guard there.
    // The axial source's post is held, the toggle goes off and on so the
    // cursor is on while the ticket has moved, and the released reply must
    // drop whole: the stack target stays on the reader's slice and draws
    // nothing. The mutation reduces the check to the toggle alone, and the
    // dead reply scrolls the stack target and draws. The axial plane
    // returns to index 2 first, so the probe at plane page (6.7, 9.7)
    // names the patient point (6, 9, 2), pixel (6, 9) of the axial plane
    // at index 2 by the plane equation, PS3.3 C.7.6.2.1.1, and the stack
    // target's nearest slice is 2.
    await page.evaluate(() => showIndex(viewports[0], 2));
    await page.waitForFunction(() => viewports[0].mprShownStamp && viewports[0].mprShownStamp.index === 2, null, { timeout: 15000 });
    await page.evaluate(() => showIndex(viewports[3], 3));
    await page.waitForFunction(() => viewports[3].viewIndex === 3 && viewports[3].paintedImage, null, { timeout: 10000 });
    let releasePost = null;
    let heldPost = 0;
    await page.route("**/cursor", async (route) => {
      const response = await route.fetch();
      if (heldPost++ === 0) await new Promise((resolve) => { releasePost = resolve; });
      await route.fulfill({ response });
    });
    const postCount = seen.requests.length;
    await page.mouse.move(refAt.x, refAt.y);
    await waitFor(() => seen.requests.length > postCount, "the held post");
    await viewerAction(page.locator("#toggle-cursor"), "click");
    await viewerAction(page.locator("#toggle-cursor"), "click");
    releasePost();
    await page.waitForTimeout(800);
    const postReply = await seen.responses[seen.responses.length - 1].json();
    const postAnswer = Array.isArray(postReply.targets) ? postReply.targets[0] : null;
    if (!postAnswer || postAnswer.shown !== 2) {
      problems.push(`the held post's reply names ${JSON.stringify(postAnswer)}, not a move of the stack target to slice 2, so the row shows nothing`);
    }
    const postShown = await page.evaluate(() => viewports[3].viewIndex);
    if (postShown !== 3) {
      problems.push(`the dead post's reply moved the stack target to ${postShown}, the reader's slice is 3`);
    }
    const postLayers = await cursorLayers(page);
    if (postLayers[3] && !postLayers[3].hidden && postLayers[3].children > 0) {
      problems.push("the dead post's reply drew a cursor on the stack target");
    }
    await page.unroute("**/cursor");
  } finally {
    await browser.close();
  }
  return problems;
}

async function main() {
  const { chromium } = await loadPlaywright();
  const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  const pinned = runId && process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY;
  if (runId) assert(pinned && process.argv.length === 2, "cursor receipt needs the pinned release and registered invocation");
  const binary = pinned || await ensureViewerBinary("release", true);
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f252-"));
  const server = await startViewer(binary);
  try {
    let receipts;
    if (runId) {
      const { createCursorObserver } = await import("./cursor-case-receipts.mjs");
      const { observeImagesControl } = await import("./rendered-workflows.mjs");
      const assets = JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
      receipts = await createCursorObserver({ runId, assets, binary, viewerUrl: server.url, observeControl: observeImagesControl });
    }
    writeFolder(folder);
    const off = await observeOffState(server.url, chromium, folder);
    const stack = await observeStackToStack(server.url, chromium, folder, receipts);
    const lifecycle = await observeLifecycle(server.url, chromium, folder);
    const preset = await observeMprPreset(server.url, chromium, folder, receipts);
    const mixed = await observeMixed(server.url, chromium, folder);
    const problems = [...off, ...stack, ...lifecycle, ...preset.problems, ...mixed];
    if (problems.length) {
      for (const problem of problems) console.error(problem);
      process.exitCode = 1;
      return;
    }
    await receipts?.finish();
    const tierWord = preset.tier === 1 ? "a GPU tier, A or B" : "tier C, the CPU raster";
    console.log("the linked cursor's rows: off at open and silent, the stack target draws the reply's point and scrolls,"
      + " the lifecycle drops what changed, the MPR preset steps and draws both named planes and the turned and oblique"
      + ` targets draw where the worker answers, the mixed layout steps both ways and keeps the refusal notes,`
      + ` the bind answered ${tierWord}`);
  } finally {
    await stopByPid(server.pid);
    rmSync(folder, { recursive: true, force: true });
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
