// F-283 slice A2. The per-viewport slice intersection and overlay grid
// toggles over the multi-source /link body, the hide paths they share with
// the reference lines, and the refusals.
//
// The page globals the scenarios drive are the viewer's own top-level names.
/* global assignText, countLinkSources, drawLine, setReference, scheduleLink, remoteOwner, remotePairs, mprCell, SENTENCE, linkState */
//
// The synthetic folder holds four series in one Frame of Reference, PS3.3
// C.7.4.1.1.1: series 1 axial at z = 0 to 3, series 2 coronal, series 3
// axial at z = 0.5 to 3.5 and series 4 axial at z = 10 to 13, each 32 by 32
// at 1 mm spacing, so a coronal viewport cuts every axial one and the axial
// pairs are parallel to each other. The files are written by this script
// into a temporary folder, carry no patient attributes, and are removed
// afterwards. It starts the viewer with OCELLI_PORT=0, reads the URL it
// prints and stops it by its PID, through tools/bench's pinned Playwright.
// `bin/ocelli.sh gate viewer-browser` runs it after link.mjs.
//
// The AC3 hand-computed geometry fixture, a 128 by 96 axial target of
// Pixel Spacing 0.7\0.5 cut by a sagittal plane at x = 32, is asserted in
// the Rust suite (link_route_carries_the_hand_computed_cut, PS3.3
// C.7.6.2.1.1 and 10.7.1.3). The browser suite writes the same fixture as
// two one-image series and reads the drawn SVG nodes' attributes against
// the hand-computed page points, so a cut drawn off by even half a pixel
// goes red. The other rows assert the nodes the reply reached, the reasons
// beside the toggled viewport's notices and the status line.

import { Buffer } from "node:buffer";
import http from "node:http";
import net from "node:net";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { startSyntheticDicomweb } from "./dicomweb.mjs";

const FRAME_OF_REFERENCE = "2.25.283000";
const FETCHED = "The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.";
const SHOWN = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";
const REMOTE_STUDY = "2.25.283100";
const REMOTE_SERIES = "2.25.283101";
const REMOTE_INSTANCE = "2.25.283102";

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

/** One mono16 CT slice, explicit VR little endian, no patient attributes. */
function slice({ sop, series, number, position, orientation, rows = 32, columns = 32, spacing = "1\\1" }) {
  const sopClass = "1.2.840.10008.5.1.4.1.1.2";
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(sopClass)),
    shortEl(0x0002, 0x0003, "UI", uid(sop)),
    shortEl(0x0002, 0x0010, "UI", uid("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.283")),
  ]);
  const pixels = Buffer.alloc(rows * columns * 2);
  for (let at = 0; at < rows * columns; at += 1) pixels.writeUInt16LE(1000 + ((at * 7) % 200), at * 2);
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
    shortEl(0x0020, 0x0013, "IS", text("1")),
    shortEl(0x0020, 0x0032, "DS", text(position)),
    shortEl(0x0020, 0x0037, "DS", text(orientation)),
    shortEl(0x0020, 0x0052, "UI", uid(FRAME_OF_REFERENCE)),
    shortEl(0x0028, 0x0002, "US", u16(1)),
    shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2")),
    shortEl(0x0028, 0x0010, "US", u16(rows)),
    shortEl(0x0028, 0x0011, "US", u16(columns)),
    shortEl(0x0028, 0x0030, "DS", text(spacing)),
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

/** One 64 by 64 mono16 secondary capture frame the remote panel can display. */
function remoteImage() {
  const sopClass = "1.2.840.10008.5.1.4.1.1.7";
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(sopClass)),
    shortEl(0x0002, 0x0003, "UI", uid(REMOTE_INSTANCE)),
    shortEl(0x0002, 0x0010, "UI", uid("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.283")),
  ]);
  const pixels = Buffer.alloc(64 * 64 * 2);
  for (let at = 0; at < 64 * 64; at += 1) pixels.writeUInt16LE(200 + (at % 100), at * 2);
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    shortEl(0x0008, 0x0016, "UI", uid(sopClass)),
    shortEl(0x0008, 0x0018, "UI", uid(REMOTE_INSTANCE)),
    shortEl(0x0008, 0x0060, "CS", text("OT")),
    shortEl(0x0020, 0x000d, "UI", uid(REMOTE_STUDY)),
    shortEl(0x0020, 0x000e, "UI", uid(REMOTE_SERIES)),
    shortEl(0x0028, 0x0002, "US", u16(1)),
    shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2")),
    shortEl(0x0028, 0x0010, "US", u16(64)),
    shortEl(0x0028, 0x0011, "US", u16(64)),
    shortEl(0x0028, 0x0100, "US", u16(16)),
    shortEl(0x0028, 0x0101, "US", u16(16)),
    shortEl(0x0028, 0x0102, "US", u16(15)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
    shortEl(0x0028, 0x1050, "DS", text("300")),
    shortEl(0x0028, 0x1051, "DS", text("400")),
    longEl(0x7fe0, 0x0010, "OW", pixels),
  ]);
}

/** Series 1, 3 and 4 axial at their z offsets, series 2 coronal. */
function writeFolder(folder) {
  const series = [
    { number: 1, orientation: "1\\0\\0\\0\\1\\0", position: (k) => `0\\0\\${k}` },
    { number: 2, orientation: "1\\0\\0\\0\\0\\-1", position: (k) => `0\\${k * 8}\\31` },
    { number: 3, orientation: "1\\0\\0\\0\\1\\0", position: (k) => `0\\0\\${k + 0.25}` },
    { number: 4, orientation: "1\\0\\0\\0\\1\\0", position: (k) => `0\\0\\${k + 10}` },
  ];
  for (const { number, orientation, position } of series) {
    for (let k = 0; k < 4; k += 1) {
      const bytes = slice({
        sop: `2.25.2830${number}${k}`,
        series: `2.25.2830${number}`,
        number,
        position: position(k),
        orientation,
      });
      writeFileSync(join(folder, `s${number}-${k}.dcm`), bytes);
    }
  }
}

/**
 * The AC3 hand-computed geometry fixture as a folder of two one-image
 * series in one Frame of Reference. The target is a 128 column by 96 row
 * axial at IPP (0,0,0), IOP 1\0\0\0\1\0 and Pixel Spacing 0.7\0.5. The
 * source is a sagittal at x = 32 with IPP (32,0,50), IOP 0\1\0\0\0\-1,
 * 96 columns at column spacing 0.5 and 128 rows at row spacing 0.7, whose
 * edges cut the target's plane z = 0 at (32, 0, 0) and (32, 47.5, 0)
 * (PS3.3 C.7.6.2.1.1).
 */
function writeGeometryFolder(folder) {
  writeFileSync(join(folder, "g1-0.dcm"), slice({
    sop: "2.25.283051", series: "2.25.283052", number: 1,
    position: "0\\0\\0", orientation: "1\\0\\0\\0\\1\\0",
    rows: 96, columns: 128, spacing: "0.7\\0.5",
  }));
  writeFileSync(join(folder, "g2-0.dcm"), slice({
    sop: "2.25.283053", series: "2.25.283054", number: 2,
    position: "32\\0\\50", orientation: "0\\1\\0\\0\\0\\-1",
    rows: 128, columns: 96, spacing: "0.7\\0.5",
  }));
}

/**
 * One `/link` interceptor. Every request body is recorded. `holdAfter(n)`
 * holds every request past the nth until `release()` fulfils them, so a
 * test can read the page between a reply-driven move and the follow-up
 * reply.
 */
function intercept(page) {
  const state = { bodies: [], held: [], holding: Number.MAX_SAFE_INTEGER };
  state.holdAfter = (at) => { state.holding = at; };
  state.release = async () => {
    state.holding = Number.MAX_SAFE_INTEGER;
    while (state.held.length) {
      const route = state.held.shift();
      const response = await route.fetch();
      await route.fulfill({ response });
    }
  };
  page.route("**/link", async (route) => {
    state.bodies.push(route.request().postData() ?? "");
    if (state.bodies.length > state.holding) {
      state.held.push(route);
      return;
    }
    const response = await route.fetch();
    await route.fulfill({ response });
  });
  return state;
}

/** How many node pairs of one kind are displayed, and the layer's display. */
const observe = (page, cell) => page.evaluate((cell) => {
  const vp = viewports[cell];
  const mapShown = (map) => {
    if (!map) return 0;
    let count = 0;
    for (const nodes of map.values()) if (nodes.some((node) => node.style.display !== "none")) count += 1;
    return count;
  };
  return {
    ref: vp.dom.refLines[0]?.style.display !== "none" ? 1 : 0,
    cut: mapShown(vp.dom.cutLines),
    grid: mapShown(vp.dom.gridLines),
    layer: vp.dom.refs.style.display,
    cutLines: vp.dom.cutLines
      ? [...vp.dom.cutLines.entries()].map(([key, nodes]) => [key, nodes.map((node) => `${node.getAttribute("x1")},${node.getAttribute("y1")},${node.getAttribute("x2")},${node.getAttribute("y2")}`)]) : [],
    gridLines: vp.dom.gridLines
      ? [...vp.dom.gridLines.values()].map((nodes) => nodes.map((node) => `${node.getAttribute("x1")},${node.getAttribute("y1")},${node.getAttribute("x2")},${node.getAttribute("y2")}`)) : [],
    gridKeys: vp.dom.gridLines ? [...vp.dom.gridLines.keys()].length : 0,
    note: vp.dom.linkNote ? { hidden: vp.dom.linkNote.hidden, words: vp.dom.linkNote.textContent } : null,
    sliceInter: vp.sliceInter,
    overlayGrid: vp.overlayGrid,
  };
}, cell);

const greyOf = (page, cell) => page.evaluate((cell) => {
  const canvas = viewports[cell].dom.canvas;
  const copy = document.createElement("canvas");
  copy.width = canvas.width;
  copy.height = canvas.height;
  const context = copy.getContext("2d");
  context.drawImage(canvas, 0, 0);
  return Array.from(context.getImageData(0, 0, copy.width, copy.height).data);
}, cell);

async function clickCell(page, cell) {
  const box = await page.locator(`.cell[data-cell="${cell}"]`).boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
}

const remoteStateText = (page) => page.evaluate(() => document.getElementById("remote-state").textContent);

async function openLocal(page, url, folder, columns, rows, cells, seriesCount = 4) {
  await page.goto(url);
  await page.locator("#folder").setInputFiles(folder);
  await page.waitForFunction((count) => (document.getElementById("status").textContent || "").startsWith(`${count} series.`), seriesCount, { timeout: 20000 })
    .catch(async (error) => {
      console.error("the folder did not open:", await page.evaluate(() => ({
        status: document.getElementById("status").textContent,
        fault: document.querySelector(".fault")?.textContent ?? "",
        ready: document.readyState,
        chosen: document.getElementById("folder").files.length,
        cells: viewports.length,
      })));
      throw error;
    });
  await page.locator("#layout").click();
  await page.locator(`#layout-picker [aria-label="${columns} by ${rows}"]`).click();
  for (const [cell, series] of cells) {
    await clickCell(page, cell);
    await page.locator("#series-list button", { hasText: `#${series}` }).click();
  }
  await page.waitForFunction(() => viewports.some((vp) => vp.paintedImage), null, { timeout: 15000 });
  await page.waitForTimeout(600);
}

const cutVisible = (cell) => viewports[cell].dom.cutLines
  && [...viewports[cell].dom.cutLines.values()].some((nodes) => nodes[0].style.display !== "none");
const gridVisible = (cell) => viewports[cell].dom.gridLines
  && [...viewports[cell].dom.gridLines.values()].some((nodes) => nodes[0].style.display !== "none");

/** AC3 rows 1 and 4: one toggled axial cell, the cut, ref and parallel rows. */
async function oneHolder(page, url, folder) {
  const link = intercept(page);
  await openLocal(page, url, folder, 3, 3, [[0, 1], [1, 2], [2, 3]]);
  await clickCell(page, 0);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  const body = link.bodies.at(-1);
  const cell0 = await observe(page, 0);
  const cell1 = await observe(page, 1);
  const row = {
    body: {
      ref: (body.match(/source \d+ ref /g) ?? []).length,
      cutCells: [...body.matchAll(/source (\d) cut /g)].map((m) => Number(m[1])),
      targets: [...body.matchAll(/target (\d) /g)].map((m) => Number(m[1])),
    },
    cell0,
    cell1,
  };
  // Row 4, AC3: with the reference lines at their default and the toggle on
  // in the outlined viewport, the reference line and the cut both draw.
  row.row4 = await observe(page, 1);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction((cell) => {
    const map = viewports[cell].dom.cutLines;
    return !map || ![...map.values()].some((nodes) => nodes[0].style.display !== "none");
  }, 0, { timeout: 10000 });
  row.afterOff = await observe(page, 0);
  return row;
}

/**
 * D1: the drawn cut and grid nodes read against AC3's hand-computed page
 * points, within 1e-9, in the fixture folder's own page. The target is a
 * 128 column by 96 row axial at IPP (0,0,0), IOP 1\0\0\0\1\0 and Pixel
 * Spacing 0.7\0.5, so its voxel (i, j) sits at (0.5 i, 0.7 j, 0). The
 * source is a sagittal at x = 32 with IPP (32,0,50), IOP 0\1\0\0\0\-1, 96
 * columns at column spacing 0.5 and 128 rows at row spacing 0.7, so it
 * spans y = 0 to 95 * 0.5 = 47.5 and z = 50 down to 50 - 127 * 0.7,
 * and its edges cut the target's plane z = 0 at (32, 0, 0) and
 * (32, 47.5, 0) (PS3.3 C.7.6.2.1.1). In the target's index space
 * (PS3.3 10.7.1.3) element 1 divides x and element 0 divides y: column
 * 32 / 0.5 = 64, row 0 to 47.5 / 0.7 = 67.857142857142857. The reply adds
 * the page pixel centre 0.5 to each index, so the drawn page segment
 * carries (64.5, 0.5) to (64.5, 68.357142857142857).
 */
const CUT_X = 32 / 0.5 + 0.5;
const CUT_Y0 = 0 / 0.7 + 0.5;
const CUT_Y1 = 47.5 / 0.7 + 0.5;

function segmentHolds(words) {
  const parts = words.split(",").map(Number);
  return parts.length === 4
    && Math.abs(parts[0] - CUT_X) <= 1e-9 && Math.abs(parts[2] - CUT_X) <= 1e-9
    && ((Math.abs(parts[1] - CUT_Y0) <= 1e-9 && Math.abs(parts[3] - CUT_Y1) <= 1e-9)
      || (Math.abs(parts[1] - CUT_Y1) <= 1e-9 && Math.abs(parts[3] - CUT_Y0) <= 1e-9));
}

async function cutGeometry(page, url, folder) {
  const link = intercept(page);
  await openLocal(page, url, folder, 2, 2, [], 2);
  await clickCell(page, 0);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  const cut = await observe(page, 0);
  await page.locator("#toggle-overlaygrid").click();
  await page.waitForFunction(gridVisible, 0, { timeout: 10000 });
  const grid = await observe(page, 0);
  void link;
  return { cut, grid };
}

/** AC3 row 2: two toggled cells beside two more, four cut lines in one body. */
async function twoHolders(page, url, folder) {
  const link = intercept(page);
  await openLocal(page, url, folder, 2, 2, [[0, 1], [1, 2], [2, 3], [3, 4]]);
  await clickCell(page, 0);
  await page.locator("#toggle-sliceinter").click();
  await clickCell(page, 1);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  await page.waitForFunction(cutVisible, 1, { timeout: 10000 });
  const body = link.bodies.at(-1);
  const cell0 = await observe(page, 0);
  const cell1 = await observe(page, 1);
  return {
    cutCells: [...body.matchAll(/source (\d) cut /g)].map((m) => Number(m[1])),
    cell0,
    cell1,
  };
}

/** AC3 row 3: a reply-driven move schedules the follow-up and clears first. */
async function replyDrivenMove(page, url, folder) {
  const link = intercept(page);
  await openLocal(page, url, folder, 3, 3, [[0, 1], [1, 3], [2, 2]]);
  // Linked scroll on, and the toggle on in cells 1 and 2.
  await page.locator("#link").click();
  await page.locator("#link-scroll").click();
  await page.locator("#link").click();
  await clickCell(page, 1);
  await page.locator("#toggle-sliceinter").click();
  await clickCell(page, 2);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction(cutVisible, 2, { timeout: 10000 });
  const before = await observe(page, 2);
  const cell1Index = await page.evaluate(() => viewports[1].viewIndex);
  // Scroll the axial cell 0 two images, to z = 2. One more request may
  // pass, the scroll's own; every request after it, the reply-driven
  // follow-up, is held, so the page can be read after cell 1's new grey
  // lands and before the held reply is released.
  await clickCell(page, 0);
  await page.mouse.wheel(0, 240);
  link.holdAfter(link.bodies.length + 1);
  await page.waitForFunction((at) => viewports[1].viewIndex !== at, cell1Index, { timeout: 10000 });
  await page.waitForFunction((cell) => {
    const vp = viewports[cell];
    const mapShown = (map) => Boolean(map && [...map.values()].some((nodes) => nodes[0].style.display !== "none"));
    return vp.dom.refLines.every((node) => node.style.display === "none") && !mapShown(vp.dom.cutLines) && !mapShown(vp.dom.gridLines);
  }, 1, { timeout: 10000 });
  const heldCell2 = await observe(page, 2);
  const heldCell1 = await observe(page, 1);
  const heldCount = link.held.length;
  await link.release();
  await page.waitForFunction(cutVisible, 2, { timeout: 10000 });
  const after = await observe(page, 2);
  return { before, heldCell2, heldCell1, after, bodies: link.bodies.length, heldCount };
}

/** AC4: the overlay grid, its body order attribution and the parallel rows. */
async function overlayGrid(page, url, folder) {
  const link = intercept(page);
  await openLocal(page, url, folder, 3, 3, [[0, 1], [1, 2], [2, 3]]);
  await clickCell(page, 0);
  await page.locator("#toggle-overlaygrid").click();
  await page.waitForFunction(gridVisible, 0, { timeout: 10000 });
  const body = [...link.bodies].reverse().find((candidate) => candidate.includes(" grid ")) ?? link.bodies.at(-1);
  const cell0 = await observe(page, 0);
  // D2: the cells that do not hold the toggle draw no grid node.
  const cell1 = await observe(page, 1);
  const cell2 = await observe(page, 2);
  const cell3 = await observe(page, 3);
  // The count refusal, driven at the named function: 65537 sources keep the
  // ref line and drop every grid line, the sentence names the count on the
  // status line, and a later within-cap call clears the line again.
  await page.mouse.move(4, 4);
  const driven = await page.evaluate(() => {
    const status = document.getElementById("status");
    const sources = Array.from({ length: 65537 }, (_, at) => ({ purpose: at ? "grid" : "ref" }));
    const kept = countLinkSources(sources);
    const words = status.textContent;
    const under = countLinkSources(Array.from({ length: 10 }, () => ({ purpose: "grid" })));
    return { kept: kept.length, keptPurpose: kept[0]?.purpose, words, cleared: status.textContent, under: under.length };
  });
  const control = await page.evaluate(() => countLinkSources(Array.from({ length: 65536 }, () => ({ purpose: "grid" }))).length);
  return {
    gridSources: [...body.matchAll(/source (\d) grid /g)].map((m) => Number(m[1])),
    refInBody: /source \d+ ref /.test(body),
    gridCellsInBody: [...body.matchAll(/source (\d) grid /g)].length,
    drawn: cell0.grid,
    gridKeys: cell0.gridKeys,
    cell0,
    cell1,
    cell2,
    cell3,
    driven,
    control,
  };
}
/** AC17: the hide paths across all three kinds of node. */
async function hidePaths(page, url, folder) {
  const link = intercept(page);
  await openLocal(page, url, folder, 3, 3, [[0, 1], [1, 2], [2, 3]]);
  // The overlay grid on in the axial cell 2, coplanar with the outlined
  // axial cell 0: the grid draws from the coronal cell 1's images, and the
  // ref entry for cell 2 is parallel, line null.
  await clickCell(page, 0);
  await clickCell(page, 2);
  await page.locator("#toggle-overlaygrid").click();
  await page.waitForFunction(gridVisible, 2, { timeout: 10000 });
  const drawn = await observe(page, 2);
  // drawLine(vp, null) on that cell: the reference pair hides, the grid
  // nodes and the layer stay.
  await page.evaluate(() => drawLine(viewports[2], null));
  const afterNull = await observe(page, 2);
  // Reference lines off with slice intersection on keeps the cuts.
  await clickCell(page, 0);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  const withCuts = await observe(page, 0);
  await page.evaluate(() => setReference(false));
  const refOff = await observe(page, 0);
  await page.evaluate(() => setReference(true));
  // A refused reply clears all three kinds.
  await page.evaluate(() => scheduleLink());
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  await page.route("**/link", async (route) => {
    await route.fulfill({ status: 400, contentType: "text/plain", body: "the link request is too large" });
  });
  await page.evaluate(() => scheduleLink());
  await page.waitForFunction((cell) => viewports[cell].dom.refs.style.display === "none", 0, { timeout: 10000 });
  const refused = await observe(page, 0);
  void link;
  return { drawn, afterNull, withCuts, refOff, refused };
}

/** AC5 and AC18's remote half: the refusals on a remote-owned cell. */
async function remoteRefusals(page, url, folder) {
  const link = intercept(page);
  // The 2 by 2 layout auto-fills cells 0 to 3 with the four series, so the
  // outlined axial cell 0 keeps the coronal cell 1's cut while the remote
  // frame owns the axial cell 3.
  await openLocal(page, url, folder, 2, 2, []);
  await clickCell(page, 0);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  // The remote frame is displayed in the outlined cell 3.
  await clickCell(page, 3);
  await page.click("#source-dicomweb");
  await page.locator("#remote-list button", { hasText: REMOTE_STUDY }).click();
  await page.locator("#remote-list button", { hasText: REMOTE_SERIES }).click();
  await page.locator("#remote-list button", { hasText: REMOTE_INSTANCE }).click();
  await page.waitForFunction((expected) => document.getElementById("remote-state").textContent === expected, FETCHED, { timeout: 15000 })
    .catch(async (error) => {
      console.error("the remote instance did not fetch:", await page.evaluate(() => ({
        state: document.getElementById("remote-state").textContent,
        rows: [...document.querySelectorAll("#remote-list button")].map((button) => button.textContent),
      })));
      throw error;
    });
  await page.click("#remote-display");
  await page.waitForFunction((expected) => document.getElementById("remote-state").textContent === expected, SHOWN, { timeout: 15000 })
    .catch(async (error) => {
      console.error("the remote frame did not show:", await page.evaluate(() => ({
        state: document.getElementById("remote-state").textContent,
        owner: typeof remoteOwner === "undefined" || remoteOwner === null ? null : { intent: remoteOwner.intent, done: remoteOwner.done, dead: remoteOwner.dead },
        pairs: typeof remotePairs === "undefined" ? [] : [...remotePairs.values()].map((pair) => ({ dead: pair.dead, pending: [...pair.pending.values()].map((entry) => entry.kind) })),
      })));
      throw error;
    });
  // The toggles refuse by name on #remote-state, the toggle state is
  // unchanged, and the local cells are unchanged.
  await clickCell(page, 3);
  await page.locator("#toggle-sliceinter").click();
  const sliceWords = await remoteStateText(page);
  const sliceState = await observe(page, 1);
  await page.locator("#toggle-overlaygrid").click();
  const gridWords = await remoteStateText(page);
  // AC18: with the remote-owned cell active, the cuts from the local cell 0
  // stay, and the body omits only the ref line.
  link.holdAfter(link.bodies.length);
  const [body] = await Promise.all([
    page.waitForRequest("**/link").then((request) => request.postData() ?? ""),
    page.evaluate(() => scheduleLink()),
  ]);
  await link.release();
  await page.waitForTimeout(500);
  return {
    sliceWords,
    gridWords,
    sliceState: { sliceInter: sliceState.sliceInter, overlayGrid: sliceState.overlayGrid },
    body: {
      refLines: (body.match(/source \d+ ref /g) ?? []).length,
      cutCells: [...body.matchAll(/source (\d) cut /g)].map((m) => Number(m[1])),
    },
    cell0: await observe(page, 0),
  };
}

/** AC18's imageless half: an outlined cell before its first paint. */
async function imagelessActive(page, url, folder) {
  const link = intercept(page);
  await openLocal(page, url, folder, 3, 3, [[0, 1], [1, 2], [2, 3]]);
  await clickCell(page, 0);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  await clickCell(page, 5);
  // A request the toggle's reply or a late paint schedules can still be in
  // flight here, and the interceptor counts a request only when its route
  // handler has run, so a body count taken now can sit below the requests
  // the page has issued and hold one of them, which pins the page's sender
  // until release. The row drains first: busy false means no link request
  // is open, then the schedule below sends exactly one more, whose body
  // the row reads at its known place in the record.
  await page.waitForFunction(() => !linkState.busy, null, { timeout: 10000 });
  const sent = link.bodies.length;
  await page.evaluate(() => scheduleLink());
  await page.waitForFunction(() => !linkState.busy, null, { timeout: 10000 });
  const body = link.bodies.at(sent) ?? "";
  await page.waitForTimeout(500);
  return {
    body: {
      refLines: (body.match(/source \d+ ref /g) ?? []).length,
      cutCells: [...body.matchAll(/source (\d) cut /g)].map((m) => Number(m[1])),
    },
    cell0: await observe(page, 0),
  };
}

/**
 * D3's MPR row, open evidence until F-203's MPR mode lands: the exclusion
 * predicate the plan names is driven on a real cell by setting the state
 * that mode will set, so the toggled cell's notice is read through the
 * same linkRequest and applyLink path a real MPR cell will take.
 */
async function mprSource(page, url, folder) {
  await openLocal(page, url, folder, 3, 3, [[0, 1], [1, 2], [2, 3]]);
  await clickCell(page, 0);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  await page.evaluate(() => {
    viewports[3].mprMode = true;
    scheduleLink();
  });
  // The wait is soft: a missing sentence is problems()' report, not a
  // timeout, so the row reads what the page actually shows.
  await page.waitForFunction((cell) => {
    const note = viewports[cell].dom.linkNote;
    return Boolean(note && !note.hidden && note.textContent.includes("Cell 3") && note.textContent.includes("MPR"));
  }, 0, { timeout: 10000 }).catch(() => {});
  return observe(page, 0);
}

/**
 * D1: a request whose every candidate source is excluded sends nothing and
 * still names each exclusion (plan item 3, AC15). Two cells, slice
 * intersection on in cell 0, whose cut from cell 1 draws. Cell 1 is then
 * outlined and excluded, first through the MPR predicate, then separately
 * as remote-owned: the outlined cell gives no ref source, cell 0 is the
 * sole holder and is skipped, cell 1 is dropped, and no request is sent.
 * The drawn cut goes and cell 0's notice names cell 1's reason.
 */
async function excludedOnlySource(page, url, folder, kind) {
  await openLocal(page, url, folder, 2, 1, [[0, 1], [1, 2]]);
  await clickCell(page, 0);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  const before = await observe(page, 0);
  await clickCell(page, 1);
  await page.evaluate((kind) => {
    if (kind === "mpr") viewports[1].mprMode = true;
    else viewports[1].remoteDisplayed = true;
    scheduleLink();
  }, kind);
  // The wait is soft: a missing sentence is problems()' report, not a
  // timeout, so the row reads what the page actually shows.
  const word = kind === "mpr" ? "MPR" : "remote";
  await page.waitForFunction((word) => {
    const note = viewports[0].dom.linkNote;
    return Boolean(note && !note.hidden && note.textContent.includes("Cell 1") && note.textContent.includes(word));
  }, word, { timeout: 10000 }).catch(() => {});
  return { before, after: await observe(page, 0) };
}

/**
 * D1: a cell that goes remote-displayed through the real UI stops being a
 * local source, and the link reschedules on its own. Cell 0 holds both
 * toggles beside the coronal cell 1, whose cut and grid lines draw. Cell 1
 * is outlined and shows the remote instance through the panel, never by
 * setting the flag or scheduling here: the stale lines go and cell 0's
 * notice names the remote exclusion. Show local returns cell 1 to local,
 * and the cut and grid draw again.
 */
async function remoteToggleReschedules(page, url, folder) {
  await openLocal(page, url, folder, 2, 1, [[0, 1], [1, 2]]);
  await clickCell(page, 0);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  await page.locator("#toggle-overlaygrid").click();
  await page.waitForFunction(gridVisible, 0, { timeout: 10000 });
  const before = await observe(page, 0);
  // Cell 1 is outlined, then fetches and displays the remote instance the
  // F-202 rows use, through the panel's own controls.
  await clickCell(page, 1);
  await page.click("#source-dicomweb");
  await page.locator("#remote-list button", { hasText: REMOTE_STUDY }).click();
  await page.locator("#remote-list button", { hasText: REMOTE_SERIES }).click();
  await page.locator("#remote-list button", { hasText: REMOTE_INSTANCE }).click();
  await page.waitForFunction((expected) => document.getElementById("remote-state").textContent === expected, FETCHED, { timeout: 15000 })
    .catch(async (error) => {
      console.error("the remote instance did not fetch:", await page.evaluate(() => ({
        state: document.getElementById("remote-state").textContent,
        rows: [...document.querySelectorAll("#remote-list button")].map((button) => button.textContent),
      })));
      throw error;
    });
  await page.click("#remote-display");
  await page.waitForFunction((expected) => document.getElementById("remote-state").textContent === expected, SHOWN, { timeout: 15000 })
    .catch(async (error) => {
      console.error("the remote frame did not show:", await page.evaluate(() => ({
        state: document.getElementById("remote-state").textContent,
        owner: typeof remoteOwner === "undefined" || remoteOwner === null ? null : { intent: remoteOwner.intent, done: remoteOwner.done, dead: remoteOwner.dead },
        pairs: typeof remotePairs === "undefined" ? [] : [...remotePairs.values()].map((pair) => ({ dead: pair.dead, pending: [...pair.pending.values()].map((entry) => entry.kind) })),
      })));
      throw error;
    });
  // The wait is soft: a stale line or a missing sentence is problems()'
  // report, not a timeout, so the row reads what the page actually shows.
  await page.waitForFunction((cell) => {
    const vp = viewports[cell];
    const kept = (map) => Boolean(map && [...map.values()].some((nodes) => nodes[0].style.display !== "none"));
    const note = vp.dom.linkNote;
    return !kept(vp.dom.cutLines) && !kept(vp.dom.gridLines)
      && Boolean(note && !note.hidden && note.textContent.includes("Cell 1") && note.textContent.includes("remote"));
  }, 0, { timeout: 10000 }).catch(() => {});
  const during = await observe(page, 0);
  // Show local returns cell 1 to local through the panel's own button.
  await page.click("#remote-local");
  await page.waitForFunction((cell) => {
    const vp = viewports[cell];
    const shown = (map) => Boolean(map && [...map.values()].some((nodes) => nodes[0].style.display !== "none"));
    return shown(vp.dom.cutLines) && shown(vp.dom.gridLines);
  }, 0, { timeout: 10000 }).catch(() => {});
  const after = await observe(page, 0);
  return { before, during, after };
}

/**
 * D1: with no request wanted, a shown cell keeps nothing drawn from a cell
 * that went hidden, and a notice that is showing settles with the lines.
 * Cell 0 holds both toggles beside the coronal cell 1 and the parallel
 * axial cell 2, so cell 1's cut and grid draw while cell 2's pairs are
 * refused by name, then the layout goes to one cell: setLayout schedules,
 * no request is wanted, so no sweep runs, and the shown cell's stale nodes
 * would stay drawn. The notices settle beside them.
 */
async function oneCellHidesSources(page, url, folder) {
  await openLocal(page, url, folder, 3, 1, [[0, 1], [1, 2], [2, 3]]);
  await clickCell(page, 0);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  await page.locator("#toggle-overlaygrid").click();
  await page.waitForFunction(gridVisible, 0, { timeout: 10000 });
  const before = await observe(page, 0);
  await page.locator("#layout").click();
  await page.locator('#layout-picker [aria-label="1 by 1"]').click();
  // The wait is soft: a kept node is problems()' report, not a timeout,
  // so the row reads what the page actually shows.
  await page.waitForFunction((cell) => {
    const cuts = viewports[cell].dom.cutLines;
    const grids = viewports[cell].dom.gridLines;
    const kept = (map) => Boolean(map && [...map.values()].some((nodes) => nodes[0].style.display !== "none"));
    return !kept(cuts) && !kept(grids);
  }, 0, { timeout: 10000 }).catch(() => {});
  return { before, after: await observe(page, 0) };
}

/**
 * N2: turning one toggle off keeps the notice while the cell's other
 * toggle still holds. Both toggles hold in cell 0 beside two parallel
 * axial cells, every further request is held so no reply can rewrite the
 * notice, then slice intersection goes off: the notice stays and still
 * names the grid's parallel pairs, and it settles to them after the
 * release.
 */
async function toggleOffKeepsNote(page, url, folder) {
  const link = intercept(page);
  await openLocal(page, url, folder, 3, 3, [[0, 1], [1, 2], [2, 3]]);
  await clickCell(page, 0);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  await page.locator("#toggle-overlaygrid").click();
  await page.waitForFunction(gridVisible, 0, { timeout: 10000 });
  const withBoth = await observe(page, 0);
  link.holdAfter(link.bodies.length);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForTimeout(300);
  const held = await observe(page, 0);
  await link.release();
  await page.waitForTimeout(300);
  const settled = await observe(page, 0);
  return { withBoth, held, settled };
}

/**
 * N3: the count sentence clears when the grid's source lines are no longer
 * over the limit, including when no further request is built. The sentence
 * is driven onto the status line with every further request held, then
 * Reference lines go off and the grid goes off, which builds no request:
 * the sentence yields with the state that wrote it. The same holds when
 * the layout goes to one cell, where setLayout schedules and nothing is
 * sent.
 */
async function capClearsWhenUnwanted(page, url, folder) {
  const link = intercept(page);
  await openLocal(page, url, folder, 3, 3, [[0, 1], [1, 2], [2, 3]]);
  await clickCell(page, 0);
  await page.locator("#toggle-overlaygrid").click();
  await page.waitForFunction(gridVisible, 0, { timeout: 10000 });
  link.holdAfter(link.bodies.length);
  const drive = () => page.evaluate(() => {
    const sources = Array.from({ length: 65537 }, (_, at) => ({ purpose: at ? "grid" : "ref" }));
    countLinkSources(sources);
    return document.getElementById("status").textContent;
  });
  const words = await drive();
  await page.evaluate(() => setReference(false));
  await page.locator("#toggle-overlaygrid").click();
  await page.waitForTimeout(300);
  const afterToggleOff = await page.evaluate(() => document.getElementById("status").textContent);
  const again = await drive();
  await page.locator("#layout").click();
  await page.locator('#layout-picker [aria-label="1 by 1"]').click();
  await page.waitForTimeout(300);
  const oneCell = await page.evaluate(() => document.getElementById("status").textContent);
  await link.release();
  return { words, afterToggleOff, again, oneCell };
}

/**
 * S2: the link note joins the bottom left corner's flow, so the note's box
 * and the corner text's box do not intersect, whatever the corner carries.
 * The corner is driven to five lines, the count a real CT corner shows
 * (Image, Instance, Location, Thickness and the acquisition values), and
 * the toggled cell's parallel note is read beside it through the page's
 * own assignText.
 */
async function noteClearsCorner(page, url, folder) {
  await openLocal(page, url, folder, 3, 3, [[0, 1], [1, 2], [2, 3]]);
  await clickCell(page, 0);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction((cell) => {
    const note = viewports[cell].dom.linkNote;
    return Boolean(note && !note.hidden && note.textContent);
  }, 0, { timeout: 10000 });
  return page.evaluate(() => {
    const vp = viewports[0];
    assignText(vp.dom.corners.bl, ["Image 1 / 4", "Instance 2", "Location -2.5 mm", "Thickness 0.7 mm", "120 kVp  240 mAs"].join("\n"));
    const noteBox = vp.dom.linkNote.getBoundingClientRect();
    const cornerBox = vp.dom.corners.bl.getBoundingClientRect();
    return {
      shown: !vp.dom.linkNote.hidden && vp.dom.linkNote.textContent !== "",
      cornerLines: vp.dom.corners.bl.textContent.split("\n").length,
      intersects: noteBox.left < cornerBox.right && cornerBox.left < noteBox.right
        && noteBox.top < cornerBox.bottom && cornerBox.top < noteBox.bottom,
    };
  });
}

/** AC6: the drawn grey bytes are identical before, during and after. */
async function greyIdentity(page, url, folder) {
  await openLocal(page, url, folder, 3, 3, [[0, 1], [1, 2], [2, 3]]);
  await clickCell(page, 0);
  const before = await greyOf(page, 1);
  await page.locator("#toggle-sliceinter").click();
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  const during = await greyOf(page, 1);
  await page.locator("#toggle-overlaygrid").click();
  await page.waitForFunction(gridVisible, 0, { timeout: 10000 });
  const gridDuring = await greyOf(page, 1);
  await page.locator("#toggle-sliceinter").click();
  await page.locator("#toggle-overlaygrid").click();
  await page.waitForTimeout(400);
  const after = await greyOf(page, 1);
  const same = (a, b) => a.length === b.length && a.every((byte, at) => byte === b[at]);
  return {
    cutUnchanged: same(before, during),
    gridUnchanged: same(before, gridDuring),
    afterUnchanged: same(before, after),
    requestAdapter: readFileSync(new URL("../../src/page.html", import.meta.url), "utf8").includes("requestAdapter"),
  };
}

function problems(rows) {
  const found = [];
  const r1 = rows.oneHolder;
  // The layout auto-fills the shown cells with the four series, so the sole
  // holder cell 0 is left out and cells 1, 2 and 3 are the cut sources.
  if (r1.body.ref !== 1) found.push(`AC3 row 1: the body carries ${r1.body.ref} ref lines, not 1`);
  if (JSON.stringify(r1.body.cutCells) !== JSON.stringify([1, 2, 3])) {
    found.push(`AC3 row 1: the body's cut sources are ${r1.body.cutCells}, not [1, 2, 3] with the sole holder left out`);
  }
  if (JSON.stringify(r1.body.targets) !== JSON.stringify([0, 1, 2, 3])) {
    found.push(`AC3 row 1: the body's targets are ${r1.body.targets}, not [0, 1, 2, 3] with the toggled cell named`);
  }
  if (!(r1.cell0.cut === 1 && r1.cell0.ref === 0 && r1.cell0.layer !== "none")) {
    found.push(`AC3 row 1: cell 0 shows ref ${r1.cell0.ref} and cut ${r1.cell0.cut} with layer ${r1.cell0.layer}, not one cut, no doubled ref line and a shown layer`);
  }
  if (r1.cell1.ref !== 1 || r1.cell1.cut !== 0) {
    found.push(`AC3 row 1: cell 1 shows ref ${r1.cell1.ref} and cut ${r1.cell1.cut}, not the reference line only`);
  }
  if (r1.row4.ref !== 1) found.push(`AC3 row 4: the reference line does not draw beside the toggle (ref ${r1.row4.ref})`);
  if (r1.afterOff.cut !== 0) found.push(`AC3 row 1: cell 0 keeps ${r1.afterOff.cut} cut nodes after the toggle went off`);
  // D3: the parallel pairs are named in the toggled cell's notice. Cells 2
  // and 3 are axial beside the toggled axial cell 0, so both pairs draw
  // nothing and the reply's reason names each.
  const noteWords = (observed) => (observed.note && !observed.note.hidden ? observed.note.words : "");
  const cell0Note = noteWords(r1.cell0);
  if (!cell0Note.includes("Cell 2") || !cell0Note.includes("Cell 3") || !cell0Note.includes("parallel")) {
    found.push(`AC3 row 1: the toggled cell's notice does not name the parallel pairs: ${cell0Note}`);
  }
  const rg = rows.cutGeometry;
  if (!(rg.cut.cut === 1 && rg.cut.cutLines.some(([key, pairs]) => key === 1 && pairs.length === 2 && pairs.every(segmentHolds)))) {
    found.push(`D1: the drawn cut in the geometry cell is ${JSON.stringify(rg.cut.cutLines)}, not the hand-computed page segment (64.5, 0.5) to (64.5, ${CUT_Y1}) within 1e-9`);
  }
  if (!(rg.grid.grid >= 1 && rg.grid.gridLines.some((pairs) => pairs.length === 2 && pairs.every(segmentHolds)))) {
    found.push(`D1: the drawn grid line in the geometry cell is ${JSON.stringify(rg.grid.gridLines)}, not the hand-computed page segment (64.5, 0.5) to (64.5, ${CUT_Y1}) within 1e-9`);
  }
  const r2 = rows.twoHolders;
  if (JSON.stringify(r2.cutCells) !== JSON.stringify([0, 1, 2, 3])) {
    found.push(`AC3 row 2: the body's cut sources are ${r2.cutCells}, not [0, 1, 2, 3] sent once`);
  }
  // Cell 0 (axial) is cut by the coronal cell 1 and answered null by the
  // parallel axial cells 2 and 3, and a null answer makes no node, so one
  // drawn segment over one pair. Cell 1 (coronal) is cut by all three axial
  // sources.
  const cell0From = r2.cell0.cutLines.map(([key]) => key).sort();
  if (!(JSON.stringify(cell0From) === JSON.stringify([1]) && r2.cell0.cut === 1)) {
    found.push(`AC3 row 2: cell 0 holds cuts from ${cell0From} with ${r2.cell0.cut} drawn, not [1] with the coronal one drawn and no node for a null answer`);
  }
  const cell1From = r2.cell1.cutLines.map(([key]) => key).sort();
  if (!(JSON.stringify(cell1From) === JSON.stringify([0, 2, 3]) && r2.cell1.cut === 3)) {
    found.push(`AC3 row 2: cell 1 holds cuts from ${cell1From} with ${r2.cell1.cut} drawn, not [0, 2, 3] all drawn`);
  }
  const r3 = rows.replyDrivenMove;
  // Cells 0, 1 and 3 hold axial series and all three cut the coronal cell 2.
  if (r3.before.cut !== 3) found.push(`AC3 row 3: cell 2 held ${r3.before.cut} cuts before the scroll, not the three axial ones`);
  if (r3.heldCell1.ref !== 0 || r3.heldCell1.cut !== 0 || r3.heldCell1.grid !== 0) {
    found.push(`AC3 row 3: after cell 1's new grey landed it kept ref ${r3.heldCell1.ref} cut ${r3.heldCell1.cut} grid ${r3.heldCell1.grid}, not none while the follow-up is held`);
  }
  if (r3.after.cut !== 3) found.push(`AC3 row 3: cell 2 drew ${r3.after.cut} cuts after the follow-up reply was released, not all three again`);
  const beforeFrom1 = r3.before.cutLines.find(([key]) => key === 1)?.[1];
  const afterFrom1 = r3.after.cutLines.find(([key]) => key === 1)?.[1];
  if (!beforeFrom1 || !afterFrom1 || beforeFrom1.join(";") === afterFrom1.join(";")) {
    found.push("AC3 row 3: cell 2's cut from cell 1 did not move to cell 1's new position");
  }
  if (r3.heldCount < 1) found.push(`AC3 row 3: the follow-up request was not held back (${r3.heldCount} held)`);
  const r4 = rows.overlayGrid;
  // The layout auto-fills the shown cells with the four series, so the sole
  // holder cell 0 is left out and cells 1, 2 and 3 send one grid line per
  // image, of which the coronal cell 1's four cut the outlined axial cell.
  if (JSON.stringify(r4.gridSources) !== JSON.stringify([1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3])) {
    found.push(`AC4: the body's grid sources are ${r4.gridSources}, not one line per image of cells 1, 2 and 3`);
  }
  if (!r4.refInBody) found.push("AC4: the body lost the ref line beside the grid's");
  if (!(r4.drawn === 4 && r4.gridKeys === 4)) {
    found.push(`AC4: cell 0 draws ${r4.drawn} grid lines over ${r4.gridKeys} node pairs, not the coronal four with no pair made for a null answer`);
  }
  if (!(r4.cell1.grid === 0 && r4.cell2.grid === 0 && r4.cell3.grid === 0)) {
    found.push(`AC4: grid lines drew in cells that do not hold the toggle (cell1 ${r4.cell1.grid}, cell2 ${r4.cell2.grid}, cell3 ${r4.cell3.grid})`);
  }
  // D2 and N1: the grid's parallel pairs are named in the toggled cell's
  // notice, as sentences, not protocol words. Cells 2 and 3 are axial
  // beside the toggled axial cell 0, so their grid pairs answer null with
  // the parallel reason.
  const gridNote = noteWords(r4.cell0);
  if (!gridNote.includes("Cell 2") || !gridNote.includes("Cell 3")) {
    found.push(`AC4: the toggled cell's notice does not name the grid's parallel sources: ${gridNote}`);
  }
  if (!gridNote.includes("the planes are parallel")) {
    found.push(`AC4 and N1: the toggled cell's notice does not read the parallel reason as a sentence: ${gridNote}`);
  }
  if (r4.driven.kept !== 1 || r4.driven.keptPurpose !== "ref") {
    found.push(`AC4: countLinkSources kept ${r4.driven.kept} of 65537, not the ref line only`);
  }
  if (!r4.driven.words.includes("65537")) {
    found.push(`AC4: the count sentence does not name 65537 on the status line: ${r4.driven.words}`);
  }
  if (r4.driven.cleared !== "") {
    found.push(`AC4: the count sentence did not clear when the request fell under the cap: ${r4.driven.cleared}`);
  }
  if (r4.control !== 65536) found.push(`AC4: countLinkSources kept ${r4.control} at the cap, not 65536`);
  const r5 = rows.hidePaths;
  if (!(r5.drawn.grid >= 1 && r5.drawn.ref === 0)) {
    found.push(`AC17: the coplanar cell draws grid ${r5.drawn.grid} with ref ${r5.drawn.ref}, not its grid without a ref line`);
  }
  if (!(r5.afterNull.grid >= 1 && r5.afterNull.ref === 0 && r5.afterNull.layer !== "none")) {
    found.push(`AC17: after drawLine(vp, null) the grid ${r5.afterNull.grid} or the layer ${r5.afterNull.layer} did not stay`);
  }
  if (!(r5.withCuts.cut >= 1 && r5.withCuts.ref === 0)) {
    found.push(`AC17: slice intersection draws cut ${r5.withCuts.cut} ref ${r5.withCuts.ref} in the outlined cell, not cuts only`);
  }
  if (!(r5.refOff.cut >= 1 && r5.refOff.ref === 0)) {
    found.push(`AC17: setReference(false) left cut ${r5.refOff.cut} ref ${r5.refOff.ref}, not the cuts kept and the ref cleared`);
  }
  if (r5.refused.cut !== 0 || r5.refused.ref !== 0 || r5.refused.grid !== 0 || r5.refused.layer !== "none") {
    found.push(`AC17: the refused reply left cut ${r5.refused.cut} grid ${r5.refused.grid} ref ${r5.refused.ref} layer ${r5.refused.layer}, not all three cleared`);
  }
  const r6 = rows.remoteRefusals;
  if (!r6.sliceWords.includes("Slice intersection") || !r6.sliceWords.includes("remote")) {
    found.push(`AC5: the slice intersection refusal does not name itself on #remote-state: ${r6.sliceWords}`);
  }
  if (!r6.gridWords.includes("overlay grid") || !r6.gridWords.includes("remote")) {
    found.push(`AC5: the overlay grid refusal does not name itself on #remote-state: ${r6.gridWords}`);
  }
  if (r6.sliceState.sliceInter || r6.sliceState.overlayGrid) {
    found.push("AC5: a refusal changed the remote cell's toggle state");
  }
  if (r6.body.refLines !== 0) found.push(`AC18: the body carries ${r6.body.refLines} ref lines with a remote-owned outlined cell, not only the cut sources`);
  if (JSON.stringify(r6.body.cutCells) !== JSON.stringify([1, 2])) {
    found.push(`AC18: the body's cut sources are ${r6.body.cutCells}, not [1, 2] with the remote-owned cell and the sole holder left out`);
  }
  if (r6.cell0.cut < 1) found.push("AC18: the local cell's cuts did not stay with a remote-owned outlined cell");
  const remoteNote = noteWords(r6.cell0);
  if (!remoteNote.includes("Cell 3") || !remoteNote.includes("remote")) {
    found.push(`D3: the toggled cell's notice does not name the remote-owned source: ${remoteNote}`);
  }
  const r7 = rows.imagelessActive;
  if (r7.body.refLines !== 0) found.push(`AC18: the body carries ${r7.body.refLines} ref lines with an imageless outlined cell`);
  if (JSON.stringify(r7.body.cutCells) !== JSON.stringify([1, 2, 3])) {
    found.push(`AC18: the body's cut sources are ${r7.body.cutCells}, not [1, 2, 3]`);
  }
  if (r7.cell0.cut < 1) found.push("AC18: the cuts did not stay with an imageless outlined cell");
  const mprNote = noteWords(rows.mprSource);
  if (!mprNote.includes("Cell 3") || !mprNote.includes("MPR")) {
    found.push(`AC15 open evidence: the toggled cell's notice does not name the MPR source: ${mprNote}`);
  }
  // D1: a request whose every candidate source is excluded sends nothing
  // and still names each exclusion in the toggled cell's notice, once
  // through the MPR predicate and once as remote-owned.
  for (const [kind, row] of [["MPR", rows.excludedMpr], ["remote", rows.excludedRemote]]) {
    if (row.before.cut !== 1) {
      found.push(`D1: cell 0 held ${row.before.cut} cuts before cell 1 was excluded as ${kind}, not the one drawn cut`);
    }
    if (row.after.cut !== 0) {
      found.push(`D1: cell 0 keeps ${row.after.cut} cut nodes after every candidate source was excluded as ${kind}, not none`);
    }
    const excludedNote = noteWords(row.after);
    if (!excludedNote.includes("Cell 1") || !excludedNote.includes(kind)) {
      found.push(`D1: the toggled cell's notice does not name the excluded ${kind} source: ${excludedNote}`);
    }
  }
  // D1: a cell that goes remote-displayed through the real UI stops being
  // a local source. The toggled cell's stale cut and grid from the remote
  // cell's local image go, the notice names the remote exclusion, and Show
  // local draws them again.
  const remoteToggle = rows.remoteToggleReschedules;
  if (remoteToggle.before.cut !== 1 || remoteToggle.before.grid < 1) {
    found.push(`D1: cell 0 held cut ${remoteToggle.before.cut} and grid ${remoteToggle.before.grid} before cell 1 went remote-displayed, not the drawn cut and grid from cell 1`);
  }
  if (remoteToggle.during.cut !== 0 || remoteToggle.during.grid !== 0) {
    found.push(`D1: after cell 1 went remote-displayed cell 0 keeps cut ${remoteToggle.during.cut} and grid ${remoteToggle.during.grid} drawn from cell 1's local image, not none`);
  }
  const remoteToggleNote = noteWords(remoteToggle.during);
  if (!remoteToggleNote.includes("Cell 1") || !remoteToggleNote.includes("remote")) {
    found.push(`D1: the toggled cell's notice does not name the remote-owned cell 1 after the real-UI display: ${remoteToggleNote}`);
  }
  if (remoteToggle.after.cut !== 1 || remoteToggle.after.grid < 1) {
    found.push(`D1: after Show local cell 0 holds cut ${remoteToggle.after.cut} and grid ${remoteToggle.after.grid}, not cell 1's cut and grid drawn again`);
  }
  if (noteWords(remoteToggle.after) !== "") {
    found.push(`D1: after Show local cell 0's notice does not settle to nothing: ${noteWords(remoteToggle.after)}`);
  }
  // D1: with no request wanted, a shown cell keeps nothing drawn from a
  // cell that went hidden, and its notice settles from a showing parallel
  // reason to nothing stale.
  const oneCell = rows.oneCellHidesSources;
  if (oneCell.before.cut !== 1 || oneCell.before.grid < 1) {
    found.push(`D1: cell 0 held cut ${oneCell.before.cut} and grid ${oneCell.before.grid} before the layout went to one cell, not the drawn cut and grid from cell 1`);
  }
  const oneCellBeforeNote = noteWords(oneCell.before);
  if (!oneCellBeforeNote.includes("Cell 2") || !oneCellBeforeNote.includes("parallel")) {
    found.push(`D1: cell 0's notice before the one-cell layout does not name the parallel cell 2: ${oneCellBeforeNote}`);
  }
  if (oneCell.after.cut !== 0 || oneCell.after.grid !== 0) {
    found.push(`D1: after the one-cell layout cell 0 keeps cut ${oneCell.after.cut} and grid ${oneCell.after.grid} drawn from the hidden cells 1 and 2, not none`);
  }
  if (oneCell.after.note === null || (!oneCell.after.note.hidden && oneCell.after.note.words !== "")) {
    found.push(`D1: after the one-cell layout cell 0's notice does not settle to nothing stale: ${JSON.stringify(oneCell.after.note)}`);
  }
  // N2: one toggle off keeps the notice while the cell's other toggle
  // still holds, and the notice settles to the remaining toggle's reasons.
  const r11 = rows.toggleOffKeepsNote;
  const bothNote = noteWords(r11.withBoth);
  if (!bothNote.includes("Cell 2") || !bothNote.includes("parallel")) {
    found.push(`N2: cell 0's notice with both toggles does not name the parallel pairs: ${bothNote}`);
  }
  if (r11.held.note === null || r11.held.note.hidden || !noteWords(r11.held).includes("Cell 2")) {
    found.push(`N2: cell 0's notice did not keep the other toggle's reasons while the reply is held: ${JSON.stringify(r11.held.note)}`);
  }
  const settledNote = noteWords(r11.settled);
  if (!settledNote.includes("Cell 2") || !settledNote.includes("parallel")) {
    found.push(`N2: cell 0's notice after the release does not name the remaining grid pairs: ${settledNote}`);
  }
  // N3: the count sentence yields with the state that wrote it, including
  // when no further request is built.
  const r12 = rows.capClearsWhenUnwanted;
  if (!r12.words.includes("65537")) {
    found.push(`N3: the count sentence is not on the status line before the state change: ${r12.words}`);
  }
  if (r12.afterToggleOff !== "") {
    found.push(`N3: the count sentence stayed after the grid went off with no further request built: ${r12.afterToggleOff}`);
  }
  if (!r12.again.includes("65537")) {
    found.push(`N3: the count sentence was not written again before the layout change: ${r12.again}`);
  }
  if (r12.oneCell !== "") {
    found.push(`N3: the count sentence stayed after the layout went to one cell: ${r12.oneCell}`);
  }
  // S2: the note's box and the corner text's box do not intersect, with a
  // corner of five lines showing.
  const r13 = rows.noteClearsCorner;
  if (!r13.shown || r13.cornerLines !== 5) {
    found.push(`S2: the note or the five-line corner did not show (note ${r13.shown}, corner ${r13.cornerLines} lines)`);
  } else if (r13.intersects) {
    found.push("S2: the link note's box intersects the five-line corner text's box");
  }
  const r8 = rows.greyIdentity;
  if (!r8.cutUnchanged) found.push("AC6: the slice intersection toggle changed the drawn grey bytes");
  if (!r8.gridUnchanged) found.push("AC6: the overlay grid toggle changed the drawn grey bytes");
  if (!r8.afterUnchanged) found.push("AC6: removing the toggles changed the drawn grey bytes");
  if (r8.requestAdapter) found.push("AC6: the page names requestAdapter");
  return found;
}

function freePort() {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.listen(0, "127.0.0.1", () => {
      const port = server.address().port;
      server.close(() => resolve(port));
    });
    server.on("error", reject);
  });
}

/**
 * A pass-through proxy on a fixed port, so the page origin is known before
 * the viewer that serves it starts and the DICOMweb upstream can allow it.
 */
function relay(port, nativePort) {
  const server = http.createServer((req, res) => {
    const request = http.request({ hostname: "127.0.0.1", port: nativePort, path: req.url, method: req.method, headers: req.headers }, (response) => {
      res.writeHead(response.statusCode, response.headers);
      response.pipe(res);
    });
    request.on("error", () => { res.writeHead(502); res.end(); });
    req.pipe(request);
  });
  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, "127.0.0.1", () => resolve({ close: () => new Promise((done) => server.close(done)) }));
  });
}

async function main() {
  const { chromium } = await loadPlaywright();
  const binary = await ensureViewerBinary("release", true);
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f283-"));
  const localServer = await startViewer(binary);
  const remotePort = await freePort();
  const nativePort = await freePort();
  const origin = `http://127.0.0.1:${remotePort}`;
  const upstream = await startSyntheticDicomweb({
    origin,
    study: REMOTE_STUDY,
    series: REMOTE_SERIES,
    instances: [{ uid: REMOTE_INSTANCE, part10: remoteImage() }],
  });
  const remoteServer = await startViewer(binary, {
    OCELLI_PORT: String(nativePort),
    OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url,
    OCELLI_VIEWER_WADO_URI_URL: `${upstream.url}/wado`,
  });
  const proxy = await relay(remotePort, nativePort);
  const browser = await chromium.launch({ headless: true });
  const rows = {};
  try {
    writeFolder(folder);
    // Each scenario runs on its own page, closed when its row is taken, so
    // a scenario's pending loads never compete with the next one's.
    const run = async (scenario) => {
      const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
      page.on("pageerror", (error) => console.error("page error", error.message));
      page.on("console", (message) => { if (message.type() === "error") console.error("console", message.text()); });
      try {
        return await scenario(page);
      } finally {
        await page.close();
      }
    };
    rows.oneHolder = await run((page) => oneHolder(page, localServer.url, folder));
    console.log(`AC3 rows 1 and 4: body ref ${rows.oneHolder.body.ref}, cut sources ${rows.oneHolder.body.cutCells}, cell0 ref ${rows.oneHolder.cell0.ref} cut ${rows.oneHolder.cell0.cut} layer ${rows.oneHolder.cell0.layer}`);
    rows.twoHolders = await run((page) => twoHolders(page, localServer.url, folder));
    console.log(`AC3 row 2: cut sources ${rows.twoHolders.cutCells}, cell0 draws ${rows.twoHolders.cell0.cut}, cell1 draws ${rows.twoHolders.cell1.cut}`);
    rows.replyDrivenMove = await run((page) => replyDrivenMove(page, localServer.url, folder));
    console.log(`AC3 row 3: held cell2 cut ${rows.replyDrivenMove.heldCell2.cut}, after release cut ${rows.replyDrivenMove.after.cut}, ${rows.replyDrivenMove.bodies} requests`);
    rows.overlayGrid = await run((page) => overlayGrid(page, localServer.url, folder));
    console.log(`AC4: ${rows.overlayGrid.gridCellsInBody} grid lines from cells ${rows.overlayGrid.gridSources.join(",")}, drawn ${rows.overlayGrid.drawn} of ${rows.overlayGrid.gridKeys}, sentence ${rows.overlayGrid.driven.words}`);
    rows.hidePaths = await run((page) => hidePaths(page, localServer.url, folder));
    console.log(`AC17: grid ${rows.hidePaths.drawn.grid}, after null grid ${rows.hidePaths.afterNull.grid} layer ${rows.hidePaths.afterNull.layer}, refused layer ${rows.hidePaths.refused.layer}`);
    rows.greyIdentity = await run((page) => greyIdentity(page, localServer.url, folder));
    console.log(`AC6: grey unchanged ${rows.greyIdentity.cutUnchanged && rows.greyIdentity.gridUnchanged && rows.greyIdentity.afterUnchanged}, requestAdapter ${rows.greyIdentity.requestAdapter}`);
    rows.remoteRefusals = await run((page) => remoteRefusals(page, origin, folder));
    console.log(`AC5 and AC18: ${rows.remoteRefusals.sliceWords} | body ref ${rows.remoteRefusals.body.refLines} cut ${rows.remoteRefusals.body.cutCells}, local cell keeps cut ${rows.remoteRefusals.cell0.cut}`);
    rows.imagelessActive = await run((page) => imagelessActive(page, localServer.url, folder));
    console.log(`AC18: imageless outlined cell, body ref ${rows.imagelessActive.body.refLines} cut ${rows.imagelessActive.body.cutCells}, local cell keeps cut ${rows.imagelessActive.cell0.cut}`);
    const geometryFolder = mkdtempSync(join(tmpdir(), "ocelli-f283-geo-"));
    writeGeometryFolder(geometryFolder);
    rows.cutGeometry = await run((page) => cutGeometry(page, localServer.url, geometryFolder));
    rmSync(geometryFolder, { recursive: true, force: true });
    console.log(`D1: cut ${rows.cutGeometry.cut.cutLines.at(-1)?.[1]?.join(" | ")}, grid ${rows.cutGeometry.grid.gridLines.at(-1)?.join(" | ")}`);
    rows.mprSource = await run((page) => mprSource(page, localServer.url, folder));
    console.log(`D3 open evidence: the toggled cell's notice names the MPR source: ${rows.mprSource.note ? rows.mprSource.note.words : "(none)"}`);
    rows.excludedMpr = await run((page) => excludedOnlySource(page, localServer.url, folder, "mpr"));
    console.log(`D1: every source excluded, MPR cell 1, cell 0 cut ${rows.excludedMpr.after.cut}, note ${rows.excludedMpr.after.note && !rows.excludedMpr.after.note.hidden ? rows.excludedMpr.after.note.words : "(hidden)"}`);
    rows.excludedRemote = await run((page) => excludedOnlySource(page, localServer.url, folder, "remote"));
    console.log(`D1: every source excluded, remote cell 1, cell 0 cut ${rows.excludedRemote.after.cut}, note ${rows.excludedRemote.after.note && !rows.excludedRemote.after.note.hidden ? rows.excludedRemote.after.note.words : "(hidden)"}`);
    rows.remoteToggleReschedules = await run((page) => remoteToggleReschedules(page, origin, folder));
    console.log(`D1: cell 1 remote-displayed through the real UI, cell 0 cut ${rows.remoteToggleReschedules.during.cut} grid ${rows.remoteToggleReschedules.during.grid}, after Show local cut ${rows.remoteToggleReschedules.after.cut} grid ${rows.remoteToggleReschedules.after.grid}`);
    rows.oneCellHidesSources = await run((page) => oneCellHidesSources(page, localServer.url, folder));
    console.log(`D1: one cell after cell 0 drew cell 1's cut and grid beside the parallel cell 2, cell 0 cut ${rows.oneCellHidesSources.after.cut} grid ${rows.oneCellHidesSources.after.grid}, note ${rows.oneCellHidesSources.after.note && !rows.oneCellHidesSources.after.note.hidden ? rows.oneCellHidesSources.after.note.words : "(hidden)"}`);
    rows.toggleOffKeepsNote = await run((page) => toggleOffKeepsNote(page, localServer.url, folder));
    console.log(`N2: with both toggles the notice reads ${rows.toggleOffKeepsNote.withBoth.note && !rows.toggleOffKeepsNote.withBoth.note.hidden ? rows.toggleOffKeepsNote.withBoth.note.words : "(hidden)"}, held ${rows.toggleOffKeepsNote.held.note && !rows.toggleOffKeepsNote.held.note.hidden ? rows.toggleOffKeepsNote.held.note.words : "(hidden)"}, settled ${rows.toggleOffKeepsNote.settled.note && !rows.toggleOffKeepsNote.settled.note.hidden ? rows.toggleOffKeepsNote.settled.note.words : "(hidden)"}`);
    rows.capClearsWhenUnwanted = await run((page) => capClearsWhenUnwanted(page, localServer.url, folder));
    console.log(`N3: sentence ${rows.capClearsWhenUnwanted.words}, after the grid off ${rows.capClearsWhenUnwanted.afterToggleOff === "" ? "cleared" : rows.capClearsWhenUnwanted.afterToggleOff}, after one cell ${rows.capClearsWhenUnwanted.oneCell === "" ? "cleared" : rows.capClearsWhenUnwanted.oneCell}`);
    rows.noteClearsCorner = await run((page) => noteClearsCorner(page, localServer.url, folder));
    console.log(`S2: note shown ${rows.noteClearsCorner.shown}, corner ${rows.noteClearsCorner.cornerLines} lines, boxes intersect ${rows.noteClearsCorner.intersects}`);
    // AC15. F-203's MPR mode is not on this branch, so the real MPR cell and
    // the mode-change clearing stay open evidence, never a pass. The
    // exclusion predicate this slice implements is driven directly, and the
    // row above reads the exclusion sentence through the same linkRequest
    // and applyLink path a real MPR cell will take.
    const mpr = await run(async (page) => {
      await page.goto(localServer.url);
      return page.evaluate(() => ({
        predicate: mprCell({ mprMode: true }),
        plain: mprCell({ mprMode: false }),
        sentences: SENTENCE["toggle-sliceinter"].includes("MPR") && SENTENCE["toggle-overlaygrid"].includes("MPR"),
      }));
    });
    console.log(`AC15 open evidence: F-203's MPR mode is not on this branch, so the toggled cell beside an MPR cell and the mode-change clearing are not proven in the browser. The exclusion predicate the plan names is implemented and driven: mprCell({mprMode: true}) is ${mpr.predicate}, ${mpr.plain} for a plain cell, and both sentences name the mode: ${mpr.sentences}.`);
    if (!mpr.predicate || mpr.plain || !mpr.sentences) {
      console.error("AC15: the MPR exclusion predicate or its named sentence is missing");
      process.exitCode = 1;
    }
  } finally {
    await browser.close();
    await stopByPid(localServer.pid);
    await stopByPid(remoteServer.pid);
    await proxy.close();
    upstream.close();
    rmSync(folder, { recursive: true, force: true });
  }
  const found = problems(rows);
  for (const problem of found) console.error(problem);
  if (found.length) {
    process.exitCode = 1;
    return;
  }
  console.log("view tools: slice intersection, the overlay grid, the shared hide paths and the refusals hold");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
