// F-267 AC11 and AC7. The acquisition corner lines of the folder viewer.
//
//   frame0      the page opens its largest series, an enhanced CT of four
//               frames whose per-frame Pixel Measures name 2.0, 3.0, 4.0
//               and 5.0 and whose top level names no thickness. Frame 0
//               must name its own 2 mm.
//   frame3Held  after physically painting frame2, hold the exact frame3
//               preview and repaint the corners. Image3/Frame3/Thickness4
//               remain attached to the retained frame2 pixels, byte153.
//   frame3      released, frame3 publishes Thickness5 and byte179 together.
//   classicHeld hold the exact classic frame0 request. The enhanced frame3
//               identity, Thickness5 and byte179 remain until publication.
//   classic     released, the classic corner names its own scan values,
//               -12.5 mm, 120 kVp and200mAs, with physical byte87.
//   mr          the third series, an enhanced MR of one frame whose
//               per-frame MR Timing Sequence names Repetition Time 500 and
//               whose per-frame MR Echo Sequence names Effective Echo Time
//               30, must name its own TR and TE lines. They come only from
//               the reply headers, so a header name the page mistypes
//               leaves its line out, and a swapped repetitionTime and
//               echoTime shows the wrong values, TR 30 ms and TE 500 ms,
//               with the wanted lines missing.
//
// The files are written by this script into a temporary folder, carry no
// patient attributes, and are removed afterwards. It starts the viewer with
// OCELLI_PORT=0, reads the URL it prints and stops it by its PID, through
// tools/bench's pinned Playwright. `bin/ocelli.sh gate viewer-browser` runs
// it after window.mjs.

import { viewerAction } from "./viewer-tool.mjs";
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { armPassthroughRoute, heldCleanup, holdRequests } from "./window.mjs";
import { captureCornersFrame, createCornersReceipt } from "./acquisition-corners-case-receipts.mjs";

/** The classic CT, the enhanced CT and the enhanced MR of the folder. */
const FILES = ["a-classic.dcm", "b-enhanced.dcm", "c-enhanced-mr.dcm"];

/** What each reading must and must not name. */
export const WANTED = {
  frame0: { yes: ["Thickness 2 mm"], no: [] },
  frame3Held: {
    yes: ["Image 3 / 4", "Frame 3 / 4", "Thickness 4 mm"],
    no: ["Thickness 2 mm", "Thickness 3 mm", "Thickness 5 mm", "-12.5"],
  },
  frame3: {
    yes: ["Thickness 5 mm"],
    no: ["Thickness 2 mm", "Thickness 3 mm", "Thickness 4 mm"],
  },
  classicHeld: {
    yes: ["Image 4 / 4", "Frame 4 / 4", "Thickness 5 mm"],
    no: ["Thickness -12.5 mm", "120 kVp", "200 mAs", "Thickness 4 mm"],
  },
  classic: { yes: ["Thickness -12.5 mm", "120 kVp", "200 mAs"], no: ["-12.50"] },
  mr: { yes: ["TR 500 ms", "TE 30 ms"], no: [] },
  classicScan: { yes: ["Thickness -12.5 mm", "120 kVp", "200 mAs"], no: ["-12.50", "Frame 4", "Thickness 5 mm"] },
};

export function cornerProblems(seen) {
  const problems = [];
  for (const name of Object.keys(WANTED)) {
    const text = seen[name];
    if (typeof text !== "string") {
      problems.push(`the ${name} corner was not read`);
      continue;
    }
    for (const word of WANTED[name].yes) {
      if (!text.includes(word)) {
        problems.push(`the ${name} corner is ${JSON.stringify(text)}, wanted ${word}`);
      }
    }
    for (const word of WANTED[name].no) {
      if (text.includes(word)) {
        problems.push(`the ${name} corner names ${word}: ${JSON.stringify(text)}`);
      }
    }
  }
  return problems;
}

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

function item(content) {
  return Buffer.concat([u16(0xfffe), u16(0xe000), u32(content.length), content]);
}

/** The encoded element, in the long form the VRs of PS3.5 7.1.2 require. */
function elementOf({ group, element, vr, value }) {
  return ["OB", "OD", "OF", "OL", "OV", "OW", "SQ", "UC", "UR", "UT", "UN"].includes(vr)
    ? longEl(group, element, vr, value)
    : shortEl(group, element, vr, value);
}

function ordered(elements) {
  return elements
    .slice()
    .sort((a, b) => a.group - b.group || a.element - b.element)
    .map(elementOf);
}

function meta(sopClass, sop) {
  return Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(sopClass)),
    shortEl(0x0002, 0x0003, "UI", uid(sop)),
    shortEl(0x0002, 0x0010, "UI", uid("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.213")),
  ]);
}

const PIXELS = 32;

function body(sopClass, sop, series, number, elements) {
  const pixels = Buffer.alloc(PIXELS * PIXELS * 2);
  for (let at = 0; at < PIXELS * PIXELS; at += 1) pixels.writeUInt16LE(1000, at * 2);
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta(sopClass, sop).length)),
    meta(sopClass, sop),
    ...ordered([
      { group: 0x0008, element: 0x0016, vr: "UI", value: uid(sopClass) },
      { group: 0x0008, element: 0x0060, vr: "CS", value: text("CT") },
      { group: 0x0020, element: 0x000e, vr: "UI", value: uid(series) },
      { group: 0x0020, element: 0x0011, vr: "IS", value: text(String(number)) },
      { group: 0x0020, element: 0x0013, vr: "IS", value: text("1") },
      { group: 0x0028, element: 0x0002, vr: "US", value: u16(1) },
      { group: 0x0028, element: 0x0004, vr: "CS", value: text("MONOCHROME2") },
      { group: 0x0028, element: 0x0010, vr: "US", value: u16(PIXELS) },
      { group: 0x0028, element: 0x0011, vr: "US", value: u16(PIXELS) },
      { group: 0x0028, element: 0x0100, vr: "US", value: u16(16) },
      { group: 0x0028, element: 0x0101, vr: "US", value: u16(16) },
      { group: 0x0028, element: 0x0102, vr: "US", value: u16(15) },
      { group: 0x0028, element: 0x0103, vr: "US", value: u16(0) },
      { group: 0x0028, element: 0x1050, vr: "DS", value: text("40") },
      { group: 0x0028, element: 0x1051, vr: "DS", value: text("400") },
      { group: 0x0028, element: 0x1052, vr: "DS", value: text("-1024") },
      { group: 0x0028, element: 0x1053, vr: "DS", value: text("1") },
      ...elements,
      { group: 0x7fe0, element: 0x0010, vr: "OW", value: pixels },
    ]),
  ]);
}

/** One classic CT frame with the top-level acquisition attributes planted. */
export function classicCT({ series, sop, number, thickness, kvp, exposure }) {
  const plants = [];
  if (thickness != null) {
    plants.push({ group: 0x0018, element: 0x0050, vr: "DS", value: text(thickness) });
  }
  if (kvp != null) plants.push({ group: 0x0018, element: 0x0060, vr: "DS", value: text(kvp) });
  if (exposure != null) {
    plants.push({ group: 0x0018, element: 0x1152, vr: "IS", value: text(exposure) });
  }
  return body("1.2.840.10008.5.1.4.1.1.2", sop, series, number, plants);
}

/**
 * One enhanced CT of one frame per thickness, each frame's own Pixel
 * Measures Sequence carrying the slice thickness and nothing at the top
 * level, PS3.3 2026c C.7.6.16.2.1 Table C.7.6.16-2.
 */
export function enhancedCT({ series, sop, number, thicknesses, samplesByFrame = thicknesses.map(() => 1000) }) {
  const sopClass = "1.2.840.10008.5.1.4.1.1.2.1";
  const rescaleGroup = longEl(
    0x0028,
    0x9145,
    "SQ",
    item(Buffer.concat([
      shortEl(0x0028, 0x1052, "DS", text("0")),
      shortEl(0x0028, 0x1053, "DS", text("1")),
    ])),
  );
  const shared = { group: 0x5200, element: 0x9229, vr: "SQ", value: item(rescaleGroup) };
  const perFrameItems = thicknesses.map((thickness) =>
    item(
      longEl(
        0x0028,
        0x9110,
        "SQ",
        item(shortEl(0x0018, 0x0050, "DS", text(thickness))),
      ),
    ),
  );
  const perFrame = {
    group: 0x5200,
    element: 0x9230,
    vr: "SQ",
    value: Buffer.concat(perFrameItems),
  };
  const pixels = Buffer.alloc(PIXELS * PIXELS * 2 * thicknesses.length);
  for (let at = 0; at < PIXELS * PIXELS * thicknesses.length; at += 1) {
    pixels.writeUInt16LE(samplesByFrame[Math.floor(at / (PIXELS * PIXELS))], at * 2);
  }
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta(sopClass, sop).length)),
    meta(sopClass, sop),
    ...ordered([
      { group: 0x0008, element: 0x0016, vr: "UI", value: uid(sopClass) },
      { group: 0x0008, element: 0x0060, vr: "CS", value: text("CT") },
      { group: 0x0020, element: 0x000e, vr: "UI", value: uid(series) },
      { group: 0x0020, element: 0x0011, vr: "IS", value: text(String(number)) },
      { group: 0x0020, element: 0x0013, vr: "IS", value: text("1") },
      { group: 0x0028, element: 0x0002, vr: "US", value: u16(1) },
      { group: 0x0028, element: 0x0004, vr: "CS", value: text("MONOCHROME2") },
      { group: 0x0028, element: 0x0008, vr: "IS", value: text(String(thicknesses.length)) },
      { group: 0x0028, element: 0x0010, vr: "US", value: u16(PIXELS) },
      { group: 0x0028, element: 0x0011, vr: "US", value: u16(PIXELS) },
      { group: 0x0028, element: 0x0100, vr: "US", value: u16(16) },
      { group: 0x0028, element: 0x0101, vr: "US", value: u16(16) },
      { group: 0x0028, element: 0x0102, vr: "US", value: u16(15) },
      { group: 0x0028, element: 0x0103, vr: "US", value: u16(0) },
      { group: 0x0028, element: 0x1050, vr: "DS", value: text("40") },
      { group: 0x0028, element: 0x1051, vr: "DS", value: text("400") },
      shared,
      perFrame,
      { group: 0x7fe0, element: 0x0010, vr: "OW", value: pixels },
    ]),
  ]);
}

/**
 * One enhanced MR of one frame whose per-frame item carries the MR Timing
 * and Related Parameters Sequence with Repetition Time and the MR Echo
 * Sequence with Effective Echo Time, PS3.3 2026c C.8.13.5.2 Table C.8-89
 * and C.8.13.5.4 Table C.8-91, and nothing at the top level.
 */
export function enhancedMR({ series, sop, number, timing, echo }) {
  const sopClass = "1.2.840.10008.5.1.4.1.1.4.1";
  const rescaleGroup = longEl(
    0x0028,
    0x9145,
    "SQ",
    item(Buffer.concat([
      shortEl(0x0028, 0x1052, "DS", text("0")),
      shortEl(0x0028, 0x1053, "DS", text("1")),
    ])),
  );
  const shared = { group: 0x5200, element: 0x9229, vr: "SQ", value: item(rescaleGroup) };
  const echoMs = Buffer.alloc(8);
  echoMs.writeDoubleLE(echo);
  const perFrameItem = item(Buffer.concat([
    longEl(
      0x0018,
      0x9112,
      "SQ",
      item(shortEl(0x0018, 0x0080, "DS", text(timing))),
    ),
    longEl(0x0018, 0x9114, "SQ", item(shortEl(0x0018, 0x9082, "FD", echoMs))),
  ]));
  const perFrame = { group: 0x5200, element: 0x9230, vr: "SQ", value: perFrameItem };
  const pixels = Buffer.alloc(PIXELS * PIXELS * 2);
  for (let at = 0; at < PIXELS * PIXELS; at += 1) pixels.writeUInt16LE(1000, at * 2);
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta(sopClass, sop).length)),
    meta(sopClass, sop),
    ...ordered([
      { group: 0x0008, element: 0x0016, vr: "UI", value: uid(sopClass) },
      { group: 0x0008, element: 0x0060, vr: "CS", value: text("MR") },
      { group: 0x0020, element: 0x000e, vr: "UI", value: uid(series) },
      { group: 0x0020, element: 0x0011, vr: "IS", value: text(String(number)) },
      { group: 0x0020, element: 0x0013, vr: "IS", value: text("1") },
      { group: 0x0028, element: 0x0002, vr: "US", value: u16(1) },
      { group: 0x0028, element: 0x0004, vr: "CS", value: text("MONOCHROME2") },
      { group: 0x0028, element: 0x0008, vr: "IS", value: text("1") },
      { group: 0x0028, element: 0x0010, vr: "US", value: u16(PIXELS) },
      { group: 0x0028, element: 0x0011, vr: "US", value: u16(PIXELS) },
      { group: 0x0028, element: 0x0100, vr: "US", value: u16(16) },
      { group: 0x0028, element: 0x0101, vr: "US", value: u16(16) },
      { group: 0x0028, element: 0x0102, vr: "US", value: u16(15) },
      { group: 0x0028, element: 0x0103, vr: "US", value: u16(0) },
      { group: 0x0028, element: 0x1050, vr: "DS", value: text("40") },
      { group: 0x0028, element: 0x1051, vr: "DS", value: text("400") },
      shared,
      perFrame,
      { group: 0x7fe0, element: 0x0010, vr: "OW", value: pixels },
    ]),
  ]);
}

function corner(page) {
  return page.evaluate(() => {
    const cell = document.querySelector(".cell.active");
    const node = cell && cell.querySelector(".overlay.bl");
    return node ? node.textContent : "";
  });
}

/** Repaints every viewport through the corner toggle, off and on. */
async function repaint(page, receipt) {
  const control = receipt && await receipt.reach(page);
  await viewerAction(page.locator("#toggle-corners"), "click");
  const hidden = receipt && await captureCornersFrame(page);
  await viewerAction(page.locator("#toggle-corners"), "click");
  if (receipt) return { control, hidden, restored: await captureCornersFrame(page) };
}

/** Waits until the corner names `want` or the fault shows. */
async function settle(page, want) {
  await page.waitForFunction((word) => {
    const cell = document.querySelector(".cell.active");
    const node = cell && cell.querySelector(".overlay.bl");
    const fault = cell && cell.querySelector(".fault");
    return (node && (node.textContent || "").includes(word)) || (fault && !fault.hidden);
  }, want, { timeout: 8000 });
  const fault = await page.locator(".cell.active .fault").evaluate(node => node.hidden ? "" : node.textContent);
  assert.equal(fault, "", "corner settlement must not hide a product fault");
}

/** The corner of every case, in order. */
export async function observeCorners(url, chromium, folder, receipt) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    page.setDefaultTimeout(15000);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("3 series."));
    const idle = () => page.waitForFunction(() => inflight.size === 0 && !activeViewport().mainBusy);
    const paint = () => page.evaluate(() => {
      const vp = activeViewport(), selected = currentImage(vp), painted = vp.paintedImage;
      const pixel = vp.dom.canvas.getContext("2d").getImageData(0, 0, 1, 1).data;
      return { selected: selected.file.name, selectedFrame: selected.frame,
        painted: painted?.file.name, paintedFrame: painted?.frame, rgba: Array.from(pixel) };
    });
    const tupleFor = (name, frame) => page.evaluate(({ name, frame }) => {
      const image = Array.from(seriesByKey.values()).flatMap(series => series.images).find(image => image.file.name === name && image.frame === frame);
      return image && { path: "/preview", file: filePosts.get(image.file), frame, plain: true };
    }, { name, frame });
    await settle(page, "Thickness 2 mm");
    const seen = { frame0: await corner(page), receipts: [] };
    const witness = receipt ? { frame0: await captureCornersFrame(page) } : null;
    // PS3.3 C.11.2.1.2.1, LINEAR c40/w400: samples0/40/80/120
    // map to rounded bytes102/128/153/179. Distinct frames witness publication.
    assert.deepEqual((await paint()).rgba, [102, 102, 102, 255]);
    await page.keyboard.press("ArrowDown"); await settle(page, "Thickness 3 mm");
    await page.keyboard.press("ArrowDown"); await settle(page, "Thickness 4 mm");
    await idle();
    const old = await paint();
    assert.equal(old.paintedFrame, 2); assert.deepEqual(old.rgba, [153, 153, 153, 255]);
    if (witness) witness.frame2 = await captureCornersFrame(page);
    const enhanced = await tupleFor("b-enhanced.dcm", 3);
    assert(enhanced?.file, "enhanced frame3 has a held file identity");
    await page.evaluate(() => dropCache());
    hold = await holdRequests(page, enhanced);
    await page.keyboard.press("ArrowDown"); await hold.admitted.catch(error => { throw new Error("enhanced frame3: " + error.message); });
    await page.waitForFunction(() => currentImage(activeViewport()).frame === 3 && activeViewport().mainBusy);
    const enhancedToggle = await repaint(page, receipt);
    if (witness) witness.enhancedToggle = enhancedToggle;
    const retained = await paint();
    assert.equal(retained.selectedFrame, 3); assert.equal(retained.paintedFrame, 2);
    assert.equal(retained.painted, "b-enhanced.dcm"); assert.deepEqual(retained.rgba, old.rgba);
    seen.frame3Held = await corner(page);
    hold.release(); seen.receipts.push({ tuple: enhanced, terminals: await hold.receipts(), retained });
    await settle(page, "Thickness 5 mm");
    assert.deepEqual((await paint()).rgba, [179, 179, 179, 255]);
    seen.frame3 = await corner(page);
    if (witness) witness.frame3 = await captureCornersFrame(page);
    await hold.dispose(); hold = null; await idle();
    const classic = await tupleFor("a-classic.dcm", 0);
    assert(classic?.file, "classic frame0 has a held file identity");
    await page.evaluate(() => dropCache());
    hold = await holdRequests(page, classic);
    await page.locator("#series-list button", { hasText: "#1" }).click(); await hold.admitted.catch(error => { throw new Error("classic replacement: " + error.message); });
    await page.waitForFunction(() => currentImage(activeViewport()).file.name === "a-classic.dcm" && activeViewport().mainBusy);
    const classicToggle = await repaint(page, receipt);
    if (witness) witness.classicToggle = classicToggle;
    const retainedClassic = await paint();
    assert.equal(retainedClassic.selected, "a-classic.dcm"); assert.equal(retainedClassic.painted, "b-enhanced.dcm");
    assert.equal(retainedClassic.paintedFrame, 3); assert.deepEqual(retainedClassic.rgba, [179, 179, 179, 255]);
    seen.classicHeld = await corner(page);
    hold.release(); seen.receipts.push({ tuple: classic, terminals: await hold.receipts(), retained: retainedClassic });
    await settle(page, "Thickness -12.5 mm");
    assert.equal((await paint()).painted, "a-classic.dcm");
    // C.11.1 rescale: stored1000 *1 -1024 = -24. Under LINEAR40/400,
    // ((-24 -39.5)/399 +0.5)*255 = 11560/133, rounded87.
    assert.deepEqual((await paint()).rgba, [87, 87, 87, 255]);
    seen.classic = await corner(page);
    if (witness) witness.classic = await captureCornersFrame(page);
    await hold.dispose(); hold = null;
    for (const receipt of seen.receipts) {
      assert.equal(receipt.terminals.length, 1, "one exact main request was held");
      assert.equal(receipt.terminals[0].kind, "completed"); assert.equal(receipt.terminals[0].status, 200);
    }
    await page.locator("#series-list button", { hasText: "#3" }).click();
    await settle(page, "TR 500 ms"); seen.mr = await corner(page);
    if (witness) {
      witness.mr = await captureCornersFrame(page);
      witness.terminals = seen.receipts.map(({ tuple, terminals }) => ({ tuple, terminals }));
      seen.named = await receipt.finish(witness);
    }
    return seen;
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (hold) await hold.dispose(); }, () => browser.close()], primary); }
}

/** The scan fallback before any accepted paint, in a one-file/one-frame realm. */
export async function observeClassicScan(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    // The server-generated file id does not exist until this first upload.
    // Admit its sole preview, then qualify its actual id against the selected
    // synthetic file before reading anything. Any extra request fails closed.
    hold = await holdRequests(page, { path: "/preview", all: true });
    await page.locator("#folder").setInputFiles(folder);
    const entry = await hold.admitted.catch(error => { throw new Error("classic initial scan: " + error.message); });
    await page.waitForFunction(() => currentImage(activeViewport())?.file.name === "a-classic.dcm" && activeViewport().mainBusy);
    const source = await page.evaluate(() => {
      const vp = activeViewport(), image = currentImage(vp);
      return { file: filePosts.get(image.file), frame: image.frame, painted: Boolean(vp.paintedImage) };
    });
    assert.equal(source.painted, false, "scan fallback has no accepted prior paint");
    assert.equal(source.frame, 0); assert(source.file);
    assert.equal(entry.headers["x-ocelli-file"], source.file);
    assert.equal(entry.headers["x-ocelli-frame"], "0");
    await repaint(page);
    const scan = await corner(page);
    hold.release(); const terminals = await hold.receipts();
    assert.equal(terminals.length, 1); assert.equal(terminals[0].kind, "completed"); assert.equal(terminals[0].status, 200);
    await page.waitForFunction(() => activeViewport().paintedImage === currentImage(activeViewport()) && !activeViewport().mainBusy);
    const pixel = await page.evaluate(() => Array.from(activeViewport().dom.canvas.getContext("2d").getImageData(0, 0, 1, 1).data));
    assert.deepEqual(pixel, [87, 87, 87, 255]);
    return { scan, painted: await corner(page), source, terminals };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (hold) await hold.dispose(); }, () => browser.close()], primary); }
}

async function main() {
  const { chromium } = await loadPlaywright();
  const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  const boundBinary = process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY;
  if (runId) assert(boundBinary && process.argv.length === 2, "named Corners needs the frozen registered invocation");
  const binary = runId ? boundBinary : await ensureViewerBinary("release", true);
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f267-"));
  const classicOnly = mkdtempSync(join(tmpdir(), "ocelli-f267-classic-scan-"));
  const run = async (observe) => {
    const server = await startViewer(binary);
    try {
      return await observe(server.url);
    } finally {
      await stopByPid(server.pid);
    }
  };
  let seen;
  try {
    writeFileSync(join(folder, FILES[0]), classicCT({
      series: "2.25.21301",
      sop: "2.25.21311",
      number: 1,
      thickness: "-12.50",
      kvp: "120",
      exposure: "200",
    }));
    writeFileSync(join(folder, FILES[1]), enhancedCT({
      series: "2.25.21302",
      sop: "2.25.21312",
      number: 2,
      thicknesses: ["2.0", "3.0", "4.0", "5.0"],
      samplesByFrame: [0, 40, 80, 120],
    }));
    writeFileSync(join(folder, FILES[2]), enhancedMR({
      series: "2.25.21303",
      sop: "2.25.21313",
      number: 3,
      timing: "500",
      echo: 30,
    }));
    copyFileSync(join(folder, FILES[0]), join(classicOnly, FILES[0]));
    seen = await run(async url => {
      const receipt = runId && await createCornersReceipt({ runId, binary, viewerUrl: url,
        assets: JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) });
      return observeCorners(url, chromium, folder, receipt);
    });
    const firstLoad = await run(url => observeClassicScan(url, chromium, classicOnly));
    seen.classicScan = firstLoad.scan;
    seen.firstLoad = firstLoad;
  } finally {
    rmSync(folder, { recursive: true, force: true });
    rmSync(classicOnly, { recursive: true, force: true });
  }
  for (const name of Object.keys(WANTED)) {
    console.log(`${name}: ${JSON.stringify(seen[name])}`);
  }
  const problems = cornerProblems(seen);
  if (problems.length) {
    for (const problem of problems) console.error(problem);
    process.exitCode = 1;
    return;
  }
  console.log("the acquisition corners retain the painted frame with its own facts, then publish the new frame and facts together");
  if (seen.named) console.log(seen.named);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
