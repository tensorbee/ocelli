// F-252 slice E1, the page's stack side of the linked cursor. AC12, AC13
// and AC14's stack rows.
//
//   AC12  at page open the toggle is off and pressed false. With it off,
//         moving the pointer over a stack cell beside a same-frame stack
//         scrolls and steps nothing and posts no /cursor and no worker
//         cursor message. On, the cursor is drawn. Off again, every layer
//         clears and a reply in flight is dropped under its old ticket.
//   AC13  stack to stack: a 1 by 2 layout, an axial source series and a
//         sagittal target series of one-frame images, written by this
//         script the way link.mjs writes its own. The target draws the
//         full-span lines and the point at the reply's page point and
//         scrolls to the named slice.
//   AC14  lifecycle, stack rows. Pointer frames faster than replies leave
//         one exchange in flight and a newer pointer state replaces the
//         want. A target whose shown slice changed mid-flight draws
//         nothing stale and is not moved.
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
//
// Every expected value below is computed by hand from these attributes,
// never from the page or the route: the source line's page point (x, y)
// is the index point (x - 0.5, y - 0.5) plus the patient origin, because
// the first pixel centre sits at index 0, PS3.3 C.7.6.2.1-1. The patient
// point over the source's slice 0 is (x - 0.5, y - 0.5, 0). The nearest
// sagittal slice is the k whose 8k is nearest that patient x, ties to the
// lower index, and the distance is at most 4 mm, inside the 5 mm display
// threshold. The located column on the target is the patient y and the
// located row satisfies z = 31 - row, so the row is 31 and the reply's
// page point, index + 0.5, is (y, 31.5).
//
// The files carry no patient attributes and live in a temporary folder
// removed at exit. The viewer starts with OCELLI_PORT=0, the URL it
// prints is read, and it stops by its PID. The /cursor requests are
// counted through the page's network, and the volume worker's cursor
// messages through a Worker hook the init script installs.

import { Buffer } from "node:buffer";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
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

/** Series 1 axial at z = 0 to 3, series 2 sagittal at x = 0 to 24. */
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
  // The nearest sagittal plane, x = 8k, ties to the lower index.
  let shown = 0;
  for (let k = 1; k < 4; k += 1) {
    if (Math.abs(patientX - 8 * k) < Math.abs(patientX - 8 * shown)) shown = k;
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

/** The worker hook: every worker message body of kind cursor, recorded. */
const WORKER_HOOK = `
  window.__cursorWorkerLog = [];
  const OriginalWorker = window.Worker;
  window.Worker = function (...args) {
    const worker = new OriginalWorker(...args);
    const originalPost = worker.postMessage.bind(worker);
    worker.postMessage = (...postArgs) => {
      const body = postArgs[0];
      if (body && typeof body === "object" && body.kind === "cursor") {
        window.__cursorWorkerLog.push(JSON.parse(JSON.stringify(body)));
      }
      return originalPost(...postArgs);
    };
    return worker;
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
  await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
  await page.locator("#layout").click();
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
      hidden: node.hidden,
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
  } finally {
    await browser.close();
  }
  return problems;
}

async function observeStackToStack(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  const problems = [];
  try {
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    await page.addInitScript(WORKER_HOOK);
    const seen = watchCursor(page);
    await openViewer(page, url, folder);
    await page.locator("#toggle-cursor").click();
    const pressed = await page.locator("#toggle-cursor").getAttribute("aria-pressed");
    if (pressed !== "true") problems.push(`after the click the toggle's aria-pressed is ${pressed}, not true`);
    // AC13: the pointer over the source cell asks once, the target draws
    // the reply's point and scrolls to the named slice.
    const box = await page.locator('.cell[data-cell="0"]').boundingBox();
    await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.5);
    await page.waitForFunction(() => {
      const layer = document.querySelector('.cell[data-cell="1"] .cursor-layer');
      return Boolean(layer && !layer.hidden && layer.childElementCount > 0);
    }, null, { timeout: 10000 });
    if (seen.requests.length !== 1) problems.push(`the first pointer frame posted ${seen.requests.length} /cursor requests, not 1`);
    const body = seen.requests[0].postData();
    const want = expectedFromSource(body);
    const reply = await seen.responses[0].json();
    const answer = Array.isArray(reply.targets) ? reply.targets[0] : null;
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
      if (!readBack || Math.abs(readBack.x - answer.x) > 1e-6 || Math.abs(readBack.y - answer.y) > 1e-6) {
        problems.push(`the drawn point reads back as ${JSON.stringify(readBack)}, the reply's page point is (${answer.x}, ${answer.y})`);
      }
    }
    // The source draws no layer of its own: the targets are the other
    // cells, never the source.
    if (layers[0] && !layers[0].hidden && layers[0].children > 0) problems.push("the source cell drew a cursor layer");
    // AC12, second half: off again, every layer clears. A later pointer
    // move posts nothing.
    await page.locator("#toggle-cursor").click();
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

async function observeLifecycle(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  const problems = [];
  try {
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    await page.addInitScript(WORKER_HOOK);
    const seen = watchCursor(page);
    await openViewer(page, url, folder);
    await page.locator("#toggle-cursor").click();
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
      return Boolean(layer && !layer.hidden && layer.childElementCount > 0);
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
    await page.locator("#toggle-cursor").click();
    await page.locator("#toggle-cursor").click();
    await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.5);
    await waitFor(() => seen.requests.length > 3, "the fourth exchange");
    await page.locator("#toggle-cursor").click();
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
  } finally {
    await browser.close();
  }
  return problems;
}

async function main() {
  const { chromium } = await loadPlaywright();
  const binary = await ensureViewerBinary("release", true);
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f252-"));
  const server = await startViewer(binary);
  try {
    writeFolder(folder);
    const off = await observeOffState(server.url, chromium, folder);
    const stack = await observeStackToStack(server.url, chromium, folder);
    const lifecycle = await observeLifecycle(server.url, chromium, folder);
    const problems = [...off, ...stack, ...lifecycle];
    if (problems.length) {
      for (const problem of problems) console.error(problem);
      process.exitCode = 1;
      return;
    }
    console.log("the linked cursor's stack rows: off at open and silent, the stack target draws the reply's point and scrolls, the lifecycle drops what changed");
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
