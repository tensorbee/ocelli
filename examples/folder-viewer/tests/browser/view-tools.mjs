// F-283 slice A2. The per-viewport slice intersection and overlay grid
// toggles over the multi-source /link body, the hide paths they share with
// the reference lines, and the refusals. Slice B adds the planar rotate
// tool (AC1), the advanced magnify lens (AC2) and its tile-mode hide and
// refusal (AC16), with the remote refusals of the new controls. The AC14
// row drives the same controls on a real F-203 MPR cell, and the AC15 row
// reads the MPR source exclusion and the mode-change clearing beside it.
//
// The page globals the scenarios drive are the viewer's own top-level names.
/* global assignText, countLinkSources, drawLine, getComputedStyle, setReference, scheduleLink, remoteOwner, remotePairs, mag, linkState, HTMLCanvasElement, tool, playing, playToken */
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

import { viewerAction } from "./viewer-tool.mjs";
import assert from "node:assert/strict";
import { choosePicker } from "./select-picker.mjs";
import { createFolderRotationReceipt, observeFolderRotationFrame, observeFolderRotationPreview } from "./folder-rotation-case-receipts.mjs";
import { Buffer } from "node:buffer";
import http from "node:http";
import net from "node:net";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { newRemoteObservationPage, startSyntheticDicomweb } from "./dicomweb.mjs";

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
 * The AC14 volume fixture, one synthetic CT series of 20 axial slices, 48
 * columns by 32 rows, the mpr.mjs builder's shape: IOP 1\0\0\0\1\0,
 * Pixel Spacing 1.0\1.0, IPP of slice k (0, 0, 5k) and Instance Number
 * k+1, so the stack order and the spatial order agree (PS3.3
 * C.7.6.2.1-1). The stored value is the modality value 10*column + 20*k
 * behind the Rescale intercept -1024 and slope 1, with Window Center 40
 * and Width 400 (PS3.3 C.11.2). The slices share one Frame of Reference
 * UID, which the volume route refuses without (PS3.3 C.7.4.1.1.1). The
 * files carry no patient attributes.
 */
function volumeSlice(k) {
  const sopClass = "1.2.840.10008.5.1.4.1.1.2";
  const sop = `2.25.283200.${k + 1}`;
  const series = "2.25.283201";
  const columns = 48;
  const rows = 32;
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(sopClass)),
    shortEl(0x0002, 0x0003, "UI", uid(sop)),
    shortEl(0x0002, 0x0010, "UI", uid("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.283")),
  ]);
  const pixels = Buffer.alloc(columns * rows * 2);
  for (let at = 0; at < columns * rows; at += 1) {
    pixels.writeUInt16LE(1024 + 10 * (at % columns) + 20 * k, at * 2);
  }
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    shortEl(0x0008, 0x0016, "UI", uid(sopClass)),
    shortEl(0x0008, 0x0018, "UI", uid(sop)),
    shortEl(0x0008, 0x0060, "CS", text("CT")),
    shortEl(0x0020, 0x000e, "UI", uid(series)),
    shortEl(0x0020, 0x0011, "IS", text("1")),
    shortEl(0x0020, 0x0013, "IS", text(String(k + 1))),
    shortEl(0x0020, 0x0052, "UI", uid("2.25.2831103")),
    shortEl(0x0018, 0x0050, "DS", text("5")),
    shortEl(0x0020, 0x0032, "DS", text(`0\\0\\${5 * k}`)),
    shortEl(0x0020, 0x0037, "DS", text("1\\0\\0\\0\\1\\0")),
    shortEl(0x0028, 0x0002, "US", u16(1)),
    shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2")),
    shortEl(0x0028, 0x0010, "US", u16(rows)),
    shortEl(0x0028, 0x0011, "US", u16(columns)),
    shortEl(0x0028, 0x0030, "DS", text("1.0\\1.0")),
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

/** The volume fixture's one series, one file per slice. */
function writeVolumeFolder(folder) {
  for (let k = 0; k < 20; k += 1) {
    writeFileSync(join(folder, `v-${String(k).padStart(2, "0")}.dcm`), volumeSlice(k));
  }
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
  await viewerAction(page.locator("#layout"), "click");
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

/**
 * The volume worker's out-message counter, an init script for the AC14
 * page. Every postMessage to a worker whose URL names the volume worker
 * is counted, so a refused control is proven silent by a count that does
 * not move, the way mpr.mjs records its worker log.
 */
const VOLUME_OUT_COUNTER = () => {
  window.__volumeOut = 0;
  const Native = window.Worker;
  window.Worker = class extends Native {
    constructor(url, opts) {
      super(url, opts);
      this.__url = String(url);
    }
    postMessage(m, t) {
      if (this.__url.includes("volume")) window.__volumeOut += 1;
      return super.postMessage(m, t);
    }
  };
};

// F-331. Open the same workbench controls a reader sees. The tab
// transitions alone must neither change the active cell nor repaint it.
async function viewerTabs(page, url, folder) {
  await openLocal(page, url, folder, 1, 1, [[0, 1]]);
  const initial = await page.evaluate(() => {
    const vp = activeViewport();
    if (!vp.paintedImage || !(vp.dom.canvas instanceof HTMLCanvasElement)) {
      throw new Error("The active viewport has no painted image canvas.");
    }
    window.ribbonTestFrame = vp.paintedImage;
    window.ribbonTestCanvas = vp.dom.canvas;
    return { cell: activeCell, index: vp.viewIndex, scale: vp.scale, tool,
      position: imageToClient(vp, { x: 0, y: 0 }),
      box: vp.dom.cell.getBoundingClientRect().toJSON() };
  });
  const selectors = [
    ["navigate", "#fit"], ["playback", "#play"], ["image", "#tool-wl"],
    ["compare", "#layout"], ["inspect", "#headers"],
  ];
  for (const [tab, control] of selectors) {
    await page.locator("#ribbon-tab-" + tab).click();
    assert.ok(await page.locator(control).isVisible(), control);
    assert.ok(await page.locator("#scrub").isVisible());
  }
  assert.equal(await page.locator("#fit").isVisible(), false);
  await page.locator("#ribbon-tab-inspect").press("Home");
  assert.ok(await page.locator("#ribbon-tab-navigate").evaluate(node => node === document.activeElement));
  await page.locator("#ribbon-tab-navigate").press("ArrowRight");
  assert.ok(await page.locator("#play").isVisible());
  await page.locator("#ribbon-tab-playback").press("End");
  assert.ok(await page.locator("#headers").isVisible());
  await page.locator("#sidebar-tab-annotations").click();
  assert.ok(await page.locator("#tool-length").isVisible());
  assert.equal(await page.locator("#histogram").isVisible(), false);
  await page.locator("#sidebar-tab-annotations").press("ArrowRight");
  assert.equal(await page.locator("#sidebar-tab-segmentation").getAttribute("aria-selected"), "true");
  await page.locator("#ribbon-tab-image").click();
  await page.locator("#window-presets").click();
  assert.ok(await page.locator("#histogram").isVisible());
  const final = await page.evaluate(() => {
    const vp = activeViewport();
    const matched = vp.paintedImage === window.ribbonTestFrame && vp.dom.canvas === window.ribbonTestCanvas;
    delete window.ribbonTestFrame;
    delete window.ribbonTestCanvas;
    return { cell: activeCell, index: vp.viewIndex, scale: vp.scale, tool, matched,
      position: imageToClient(vp, { x: 0, y: 0 }),
      box: vp.dom.cell.getBoundingClientRect().toJSON() };
  });
  assert.deepEqual(final, { ...initial, matched: true });
  await page.locator("#window-presets").focus();
  await page.keyboard.press("l");
  assert.ok(await page.locator("#tool-length").isVisible());
  assert.equal(await page.evaluate(() => tool), "length");
  await page.locator("#tool-length").focus();
  await page.keyboard.press("a");
  assert.ok(await page.locator("#sidebar-tab-view").evaluate(node => node === document.activeElement));

  const toolsPanel = page.locator("#toggle-inspector");
  for (const control of ["#sidebar-tab-view", "#toggle-corners"]) {
    await page.locator(control).press("]");
    assert.equal(await page.locator(control).isVisible(), false);
    assert.ok(await toolsPanel.evaluate(node => node === document.activeElement));
    await toolsPanel.click();
    assert.ok(await page.locator(control).isVisible());
  }
  for (const [control, popup] of [["#layout", "#layout-picker"], ["#link", "#link-menu"]]) {
    await viewerAction(page.locator(control), "click");
    const menu = page.locator(popup);
    assert.ok(await menu.evaluate(node => node.contains(document.activeElement)));
    await page.keyboard.press("w");
    assert.equal(await menu.isVisible(), false);
    assert.equal(await page.locator(control).getAttribute("aria-expanded"), "false");
    assert.ok(await page.locator("#ribbon-tab-image").evaluate(node => node === document.activeElement));
  }

  await viewerAction(page.locator("#play"), "click");
  await page.waitForFunction((index) => playing && activeViewport().viewIndex !== index, initial.index);
  const cine = await page.evaluate(() => ({ token: playToken, frame: activeViewport().viewIndex }));
  await page.locator("#ribbon-tab-inspect").click();
  await page.locator("#sidebar-tab-segmentation").click();
  await page.waitForFunction(({ token, frame }) =>
    playing && playToken === token && activeViewport().viewIndex !== frame, cine);
  await viewerAction(page.locator("#play"), "click");
  assert.equal(await page.evaluate(() => playing), false);
}

/** AC3 rows 1 and 4: one toggled axial cell, the cut, ref and parallel rows. */
async function oneHolder(page, url, folder) {
  const link = intercept(page);
  await openLocal(page, url, folder, 3, 3, [[0, 1], [1, 2], [2, 3]]);
  await clickCell(page, 0);
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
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
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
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

async function cutGeometry(page, url, folder, receipt) {
  const link = intercept(page);
  await openLocal(page, url, folder, 2, 2, [], 2);
  await clickCell(page, 0);
  const rows = {};
  const click = async (purpose) => {
    const isCut = purpose === "cut";
    await viewerAction(page.locator(isCut ? "#toggle-sliceinter" : "#toggle-overlaygrid"), "click");
    await page.waitForFunction(isCut ? cutVisible : gridVisible, 0, { timeout: 10000 });
    rows[purpose] = await observe(page, 0);
  };
  if (receipt) {
    const { waitForHeldGeometry } = await import("./linked-geometry-case-receipts.mjs");
    await waitForHeldGeometry(page);
    await receipt.run(page, click);
  } else {
    await click("cut");
    await click("grid");
  }
  void link;
  return rows;
}

/** AC3 row 2: two toggled cells beside two more, four cut lines in one body. */
async function twoHolders(page, url, folder) {
  const link = intercept(page);
  await openLocal(page, url, folder, 2, 2, [[0, 1], [1, 2], [2, 3], [3, 4]]);
  // All four fixture sources participate in these cut results, including
  // the auto-filled fourth viewport in the linked-scroll case.
  await page.waitForFunction(() => viewports.slice(0, 4).every((vp) =>
    vp.paintedImage && vp.paintedImage === currentImage(vp)), null, { timeout: 15000 });
  await clickCell(page, 0);
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
  await clickCell(page, 1);
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  await page.waitForFunction(cutVisible, 1, { timeout: 10000 });
  await page.waitForFunction(() => !linkState.busy && !linkState.want, null, { timeout: 10000 });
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
  // The auto-filled fourth viewport also supplies a cut.
  await page.waitForFunction(() => viewports.slice(0, 4).every((vp) =>
    vp.paintedImage && vp.paintedImage === currentImage(vp)), null, { timeout: 15000 });
  // Linked scroll on, and the toggle on in cells 1 and 2.
  await viewerAction(page.locator("#link"), "click");
  await page.locator("#link-scroll").click();
  await viewerAction(page.locator("#link"), "click");
  await clickCell(page, 1);
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
  await clickCell(page, 2);
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
  await page.waitForFunction(cutVisible, 2, { timeout: 10000 });
  await page.waitForFunction(() => !linkState.busy && !linkState.want, null, { timeout: 10000 });
  const before = await observe(page, 2);
  const cell1Index = await page.evaluate(() => viewports[1].viewIndex);
  // Scroll the axial cell 0 two images, to z = 2. One more request may
  // pass, the scroll's own; every request after it, the reply-driven
  // follow-up, is held, so the page can be read after cell 1's new grey
  // lands and before the held reply is released.
  await clickCell(page, 0);
  await page.waitForFunction(() => !linkState.busy && !linkState.want, null, { timeout: 10000 });
  link.holdAfter(link.bodies.length + 1);
  await page.mouse.wheel(0, 240);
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
  await page.waitForFunction(() => !linkState.busy && !linkState.want, null, { timeout: 10000 });
  const after = await observe(page, 2);
  return { before, heldCell2, heldCell1, after, bodies: link.bodies.length, heldCount };
}

/** AC4: the overlay grid, its body order attribution and the parallel rows. */
async function overlayGrid(page, url, folder) {
  const link = intercept(page);
  await openLocal(page, url, folder, 3, 3, [[0, 1], [1, 2], [2, 3]]);
  await clickCell(page, 0);
  await viewerAction(page.locator("#toggle-overlaygrid"), "click");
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
  await viewerAction(page.locator("#toggle-overlaygrid"), "click");
  await page.waitForFunction(gridVisible, 2, { timeout: 10000 });
  const drawn = await observe(page, 2);
  // drawLine(vp, null) on that cell: the reference pair hides, the grid
  // nodes and the layer stay.
  await page.evaluate(() => drawLine(viewports[2], null));
  const afterNull = await observe(page, 2);
  // Reference lines off with slice intersection on keeps the cuts.
  await clickCell(page, 0);
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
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
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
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
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
  const sliceWords = await remoteStateText(page);
  const sliceState = await observe(page, 1);
  await viewerAction(page.locator("#toggle-overlaygrid"), "click");
  const gridWords = await remoteStateText(page);
  // F-283 slice B, approach step 4: the lens button and the planar rotate
  // tool refuse by name on #remote-state while the remote frame owns the
  // cell, and neither changes the cell's state.
  await viewerAction(page.locator("#toggle-lens"), "click");
  const lensWords = await remoteStateText(page);
  await viewerAction(page.locator("#tool-rotate-planar"), "click");
  const rotateWords = await remoteStateText(page);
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
    lensWords,
    rotateWords,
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
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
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
 * F-283 AC15, a live row on F-203's MPR mode. Cell 0 holds slice
 * intersection, whose cut from the coronal cell 1 draws, and cell 1 then
 * enters the acquired plane through its own per-cell Plane control, the
 * entry path the reader drives, so the volume worker draws that cell's
 * plane. The real MPR cell is no local source: its drawn cut goes, the
 * overlay grid toggled beside it sends no line of its own, and cell 0's
 * notice names the exclusion. Then the toggled cell itself enters an MPR
 * mode through its own Plane control: the held toggles clear with a named
 * sentence, no cut or grid line stands anywhere, and neither toggle
 * carries into the mode.
 */
async function mprSourceAndClear(page, url, folder) {
  await openLocal(page, url, folder, 2, 1, [[0, 1], [1, 2]]);
  await clickCell(page, 0);
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  const stack = await observe(page, 0);
  // Cell 1 enters the acquired plane through the cell's own Plane select.
  await clickCell(page, 1);
  await choosePicker(page, page.locator('.cell[data-cell="1"] .mpr-select'), "acquired");
  await page.waitForFunction(() => viewports[1].mprFacts && viewports[1].mprResidency > 0, null, { timeout: 30000 });
  await page.waitForTimeout(800);
  const mprState = await page.evaluate(() => ({
    mode: viewports[1].mprMode,
    residency: viewports[1].mprResidency,
  }));
  const excluded = await observe(page, 0);
  // The overlay grid beside the MPR cell: cell 0 is the sole holder, so no
  // grid line can draw, and the notice keeps naming the MPR exclusion.
  await clickCell(page, 0);
  await viewerAction(page.locator("#toggle-overlaygrid"), "click");
  await page.waitForTimeout(600);
  const gridBeside = await observe(page, 0);
  // The toggled cell itself enters an MPR mode through its own Plane
  // select. The sentence is read as the change handler writes it, before
  // the worker's first reply can arrive.
  await choosePicker(page, page.locator('.cell[data-cell="0"] .mpr-select'), "acquired");
  const sentence = await page.evaluate(() => document.getElementById("status").textContent);
  await page.waitForFunction(() => viewports[0].mprFacts && viewports[0].mprResidency > 0, null, { timeout: 30000 });
  await page.waitForTimeout(800);
  const cleared = {
    sentence,
    state: await page.evaluate(() => ({
      mode: viewports[0].mprMode,
      residency: viewports[0].mprResidency,
      sliceInter: viewports[0].sliceInter,
      overlayGrid: viewports[0].overlayGrid,
      slicePressed: document.getElementById("toggle-sliceinter").getAttribute("aria-pressed"),
      gridPressed: document.getElementById("toggle-overlaygrid").getAttribute("aria-pressed"),
    })),
    cell0: await observe(page, 0),
    cell1: await observe(page, 1),
  };
  return { stack, mprState, excluded, gridBeside, cleared };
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
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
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
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  await viewerAction(page.locator("#toggle-overlaygrid"), "click");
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
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  await viewerAction(page.locator("#toggle-overlaygrid"), "click");
  await page.waitForFunction(gridVisible, 0, { timeout: 10000 });
  const before = await observe(page, 0);
  await viewerAction(page.locator("#layout"), "click");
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
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  await viewerAction(page.locator("#toggle-overlaygrid"), "click");
  await page.waitForFunction(gridVisible, 0, { timeout: 10000 });
  const withBoth = await observe(page, 0);
  link.holdAfter(link.bodies.length);
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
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
  await viewerAction(page.locator("#toggle-overlaygrid"), "click");
  await page.waitForFunction(gridVisible, 0, { timeout: 10000 });
  link.holdAfter(link.bodies.length);
  const drive = () => page.evaluate(() => {
    const sources = Array.from({ length: 65537 }, (_, at) => ({ purpose: at ? "grid" : "ref" }));
    countLinkSources(sources);
    return document.getElementById("status").textContent;
  });
  const words = await drive();
  await page.evaluate(() => setReference(false));
  await viewerAction(page.locator("#toggle-overlaygrid"), "click");
  await page.waitForTimeout(300);
  const afterToggleOff = await page.evaluate(() => document.getElementById("status").textContent);
  const again = await drive();
  await viewerAction(page.locator("#layout"), "click");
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
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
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
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
  await page.waitForFunction(cutVisible, 0, { timeout: 10000 });
  const during = await greyOf(page, 1);
  await viewerAction(page.locator("#toggle-overlaygrid"), "click");
  await page.waitForFunction(gridVisible, 0, { timeout: 10000 });
  const gridDuring = await greyOf(page, 1);
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
  await viewerAction(page.locator("#toggle-overlaygrid"), "click");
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

// F-283 slice B, AC1. The planar rotate tool over the synthetic study: the
// AC1 drag sweeps about 30 degrees counter-clockwise and writes 330, the
// stage transform turns with it, the corner letters hide, a pre-rotation
// length's label is unchanged, the wheel steps 10 degrees a burst with
// scroll down adding 10 without scrolling the frame, a held one-to-one
// mode refuses entry at a non-quadrant angle and exits to Fit with the
// named sentence, and the normalised 270 re-enters one to one.
async function planarRotate(page, url, folder, receipt, packets) {
  const responses = [];
  if (receipt) page.on("response", response => {
    const address = new URL(response.url());
    if (address.origin === new URL(url).origin && address.pathname === "/preview") responses.push(response);
  });
  if (folder) await openLocal(page, url, folder, 1, 1, [[0, 1]], 1);
  else {
    await page.goto(url);
    await page.locator("#source-synthetic").click();
  }
  await page.waitForFunction(() => viewports.some((vp) => vp.paintedImage), null, { timeout: 20000 });
  await page.waitForTimeout(400);
  const before = receipt && await observeFolderRotationFrame(page);
  // A pre-rotation length whose label must survive the turn unchanged.
  await viewerAction(page.locator("#tool-length"), "click");
  const centre = await page.evaluate(() => {
    const rect = viewports[0].dom.cell.getBoundingClientRect();
    return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
  });
  await page.mouse.move(centre.x - 40, centre.y - 40);
  await page.mouse.down();
  await page.mouse.move(centre.x + 40, centre.y + 40, { steps: 4 });
  await page.mouse.up();
  // The length's label arrives from the local process's measurement, so it
  // reads "measuring" until the reply lands. Wait for the settled words.
  await page.waitForFunction(() => {
    const words = [...viewports[0].dom.ink.querySelectorAll("text")].map((node) => node.textContent);
    return Boolean(words.find((one) => one && one.includes("mm")));
  }, null, { timeout: 10000 });
  const labelBefore = await page.evaluate(() => {
    const words = [...viewports[0].dom.ink.querySelectorAll("text")].map((node) => node.textContent);
    return words.find((one) => one && one.trim()) ?? "";
  });
  await receipt?.reach(page);
  await viewerAction(page.locator("#tool-rotate-planar"), "click");
  // The AC1 drag, relative to the cell centre so the sweep is the AC's
  // (473, 200) to (473, 100) around (300, 200), that is (+173, 0) to
  // (+173, -100), whatever the cell's on-screen place. Hand arithmetic:
  // atan2(0, 173) = 0 and atan2(-100, 173) = -30.0294 degrees, so the
  // counter-clockwise sweep is +30.0294 and 0 - 30.0294 normalises to 330.
  await page.mouse.move(centre.x + 173, centre.y);
  await page.mouse.down();
  await page.mouse.move(centre.x + 173, centre.y - 100, { steps: 8 });
  await page.mouse.up();
  await page.waitForTimeout(200);
  const rotated = await page.evaluate(() => ({
    rotation: viewports[0].rotation,
    stage: getComputedStyle(viewports[0].dom.stage).transform,
    letters: ["left", "right", "top", "bottom"].map((side) => viewports[0].dom.edges[side].hidden),
    labelAfter: [...viewports[0].dom.ink.querySelectorAll("text")].map((node) => node.textContent).find((one) => one && one.trim()) ?? "",
  }));
  const dragged = receipt && await observeFolderRotationFrame(page);
  // The wheel, two bursts of 120: 10 degrees each, scroll down adding 10,
  // and the frame under the pointer does not scroll.
  const indexBefore = await page.evaluate(() => viewports[0].viewIndex);
  await page.mouse.move(centre.x, centre.y);
  await page.mouse.wheel(0, 120);
  await page.waitForTimeout(150);
  await page.mouse.wheel(0, 120);
  await page.waitForTimeout(150);
  const wheeled = await page.evaluate(() => ({ rotation: viewports[0].rotation, viewIndex: viewports[0].viewIndex }));
  const settledWheel = receipt && await observeFolderRotationFrame(page);
  // One to one refuses at 350, a non-quadrant angle, with the named sentence.
  await viewerAction(page.locator("#one-to-one"), "click");
  await page.waitForTimeout(150);
  const refused = await page.evaluate(() => ({ mode: viewports[0].zoomMode, reason: viewports[0].zoomRefusal }));
  // One burst reaches the quadrant 0 and the mode enters. The button click
  // moved the pointer to the toolbar, so the wheel's viewport is brought
  // back under the pointer first.
  await page.mouse.move(centre.x, centre.y);
  await page.mouse.wheel(0, 120);
  await page.waitForTimeout(150);
  const atQuadrant = await page.evaluate(() => viewports[0].rotation);
  await viewerAction(page.locator("#one-to-one"), "click");
  await page.waitForTimeout(200);
  const held = await page.evaluate(() => ({ mode: viewports[0].zoomMode, backing: viewports[0].oneBacking }));
  // The AC1 drag again: the held mode exits to Fit at the non-quadrant
  // angle and the corner keeps the sentence.
  await page.mouse.move(centre.x + 173, centre.y);
  await page.mouse.down();
  await page.mouse.move(centre.x + 173, centre.y - 100, { steps: 8 });
  await page.mouse.up();
  await page.waitForTimeout(200);
  const exited = await page.evaluate(() => ({
    mode: viewports[0].zoomMode, rotation: viewports[0].rotation, reason: viewports[0].zoomRefusal,
  }));
  // Continuing the pointer to the -90 direction sweeps 60 more degrees
  // counter-clockwise and lands on the normalised 270, where one to one
  // re-enters and draws through the unchanged quadrant resample.
  await page.mouse.move(centre.x + 173, centre.y - 100);
  await page.mouse.down();
  await page.mouse.move(centre.x, centre.y - 173, { steps: 8 });
  await page.mouse.up();
  await page.waitForTimeout(200);
  const at270 = await page.evaluate(() => ({ rotation: viewports[0].rotation }));
  await viewerAction(page.locator("#one-to-one"), "click");
  await page.waitForTimeout(200);
  const reentered = await page.evaluate(() => ({
    mode: viewports[0].zoomMode, rotation: viewports[0].rotation, backing: viewports[0].oneBacking,
  }));
  // AC1. The re-entered mode's drawn bytes: the -90 drag lands on the
  // normalised 270 through the round and mod, and the mode must draw the
  // same pixels a direct 270 draws, reached without the sweep.
  const quadrant = receipt && await observeFolderRotationFrame(page, true);
  const reenteredPixels = await page.evaluate(() => {
    const vp = viewports[0];
    return Array.from(vp.dom.canvas.getContext("2d").getImageData(0, 0, vp.dom.canvas.width, vp.dom.canvas.height).data);
  });
  const direct = await page.evaluate(() => {
    const vp = viewports[0];
    vp.zoomMode = "fit";
    vp.rotation = 270;
    layoutViewport(vp);
    return vp.rotation;
  });
  await viewerAction(page.locator("#one-to-one"), "click");
  await page.waitForTimeout(200);
  const directEntered = await page.evaluate(() => ({
    mode: viewports[0].zoomMode, rotation: viewports[0].rotation, backing: viewports[0].oneBacking,
  }));
  const directPixels = await page.evaluate(() => {
    const vp = viewports[0];
    return Array.from(vp.dom.canvas.getContext("2d").getImageData(0, 0, vp.dom.canvas.width, vp.dom.canvas.height).data);
  });
  const result = { labelBefore, rotated, indexBefore, wheeled, refused, atQuadrant, held, exited, at270,
    reentered, reenteredPixels, direct, directEntered, directPixels };
  if (receipt) {
    assert.deepEqual(planarRotationProblems(result), []);
    const native = await observeFolderRotationPreview(responses, before);
    await receipt.finish({ before, dragged, wheeled: settledWheel, quadrant, native,
      metrics: { cssTurn: "counter-clockwise-30", labelRetained: true, refusal: "multiple of 90",
        wheelKeepsFrame: true, direct270Equal: true } }, packet => packets.push(packet));
  }
  return result;
}

// F-283 slice B, AC2 and lead ruling 1. The plain magnifier's general
// branch under a non-quadrant rotation: at 30 degrees the disc copies the
// drawn canvas through the context rotation. Hand computation at scale 1,
// power 2 (ratio 1) and aspectY 1.4, the pointer at the image point (64,
// 48): the backing offset (-19.5, -19.5) device pixels, the read pixel
// (-20, -20)'s centre, is rotated by minus 30 degrees and divided by the
// power times the shown sizes, giving the drawn canvas point (50.681,
// 45.451), stored cell (50, 45) inside the left lung at -800 HU, grey 0
// (PS3.3 C.11.2.1.2.1, src/synthetic.rs sample_hu). The same offset
// without the rotation samples (54, 41) in the body at grey 128, and with
// the reversed sign (60, 38) on the ring at grey 255, so a wrong branch
// reads a different byte.
async function magRotated(page, url) {
  await page.goto(url);
  await page.locator("#source-synthetic").click();
  await page.waitForFunction(() => viewports.some((vp) => vp.paintedImage), null, { timeout: 20000 });
  await page.waitForTimeout(400);
  await page.evaluate(() => {
    const vp = activeViewport();
    vp.zoomMode = "free";
    vp.scale = 1;
    vp.rotation = 30;
    layoutViewport(vp);
  });
  await viewerAction(page.locator("#toggle-mag"), "click");
  const at = await page.evaluate(() => imageToClient(activeViewport(), { x: 64, y: 48 }));
  await page.mouse.move(at.x, at.y);
  await page.waitForTimeout(200);
  return await page.evaluate(() => {
    const context = mag.getContext("2d");
    const half = mag.width / 2;
    return {
      hidden: mag.hidden,
      lung: Array.from(context.getImageData(half - 20, half - 20, 1, 1).data),
    };
  });
}

// F-283 slice B, AC2. The lens over the synthetic at viewport scale 1,
// factor 2 and device ratio 2, the fixture rows read off the disc's own
// backing: CSS offset +24 samples stored column 76 on the ring at grey
// 255, odd +25 the centre of column 76 at grey 255, and columns 77 to 90
// the lung at grey 0 (PS3.3 C.11.2.1.2.1). The canvas samples destination
// pixel centres, so the read at device +52 lands on page x 77.125, column
// 77 still, and the exact page x 77.0 floor tie is pinned on
// lensSamplePoint in page-view-tools.test.ts, the function the drawing
// itself maps through. The 30-degree rows are the ring texel (74, 43) at
// grey 255 and the lung texel (52, 42) at grey 0, the read point chosen so
// every wrong mapping of the one transform reads a cell and a byte other
// than the lung's 0: no rotation samples stored cell (57, 39), distance
// squared 130 from the ring centre, on the ring at 255, the reversed sign
// (64, 38) on the ring at 255, and no aspect correction (52, 40) in the
// body at 128 (src/synthetic.rs sample_hu). The vertical +34 reads the ring
// texel (64, 60) at grey 255 through aspectY 1.4 (PS3.3 10.7.1.3). The
// placing click is consumed before the tool dispatch and consumes the
// arming while the button stays pressed with the lens shown, a later
// primary press goes to the active tool, one press on the placed lens
// removes it, a press outside the picture does not place, a window change
// re-renders the disc from the new grey, one lens moves and resizes, a
// press off the disc centre keeps its offset, the factor travels from the
// select, and the removal row starts from the placed lens with no armed
// leftover.
/** The D3 ruling's live case, F-246 slice C review pass 1. The lens under
 * Linear: the arming press refuses with the named sentence, a placed lens
 * hides with it on the switch to Linear and shows again on Nearest, and the
 * disc is never redrawn from the target raster the Linear reply puts in the
 * cell's grey. The sentence is the page's own linear-unavailable words. */
export async function lensLinear(page, url) {
  const SENTENCE = "The lens is not available while linear display interpolation is selected, because its sampling is nearest only.";
  const choose = async (mode) => {
    await choosePicker(page, page.locator(".cell[data-cell='0'] .interp-select"), String(mode));
    await page.waitForFunction((want) => {
      const vp = activeViewport();
      return Boolean(vp.grey) && (vp.grey.sourceWidth != null) === (want === 1);
    }, mode, { timeout: 20000 });
  };
  await page.goto(url);
  await page.locator("#source-synthetic").click();
  await page.waitForFunction(() => viewports.some((vp) => vp.paintedImage), null, { timeout: 20000 });
  await page.waitForTimeout(400);
  await page.evaluate(() => {
    const vp = activeViewport();
    vp.zoomMode = "free";
    vp.scale = 1;
    layoutViewport(vp);
  });
  await page.waitForTimeout(200);
  // The arming press refuses by name in a Linear cell and arms nothing.
  await choose(1);
  await viewerAction(page.locator("#toggle-lens"), "click");
  const armed = await page.evaluate(() => ({
    words: document.getElementById("status").textContent,
    armed: activeViewport().lensArmed === true,
  }));
  const armedRefused = armed.words === SENTENCE && !armed.armed;
  // Back to Nearest: the lens arms, the placing click places one lens, and
  // the disc draws from the source-size grey.
  await choose(0);
  await choosePicker(page, page.locator("#lens-factor"), "2");
  await viewerAction(page.locator("#toggle-lens"), "click");
  // Move the picture under the selector. Opening the picker must leave the
  // lens armed even when the same coordinates could place it on the image.
  const previousScale = await page.evaluate(() => {
    const vp = activeViewport();
    const previous = vp.scale;
    vp.scale = 16;
    layoutViewport(vp);
    return previous;
  });
  const interpolation = page.locator('button[role="combobox"][aria-label="Interpolation"]');
  const box = await interpolation.boundingBox();
  const underPicture = box && await page.evaluate(({ x, y, width, height }) => {
    const vp = activeViewport();
    const point = clientToImage(vp, x + width / 2, y + height / 2);
    return point && point.x > 0 && point.x < vp.imageWidth && point.y > 0 && point.y < vp.imageHeight;
  }, box);
  if (!underPicture) throw new Error("the interpolation picker did not cover the image");
  await interpolation.click();
  await page.getByRole("listbox").waitFor();
  if (!await page.evaluate(() => activeViewport().lensArmed && !activeViewport().lens)) {
    throw new Error("opening interpolation consumed an armed lens");
  }
  await page.keyboard.press("Escape");
  await page.getByRole("listbox").waitFor({ state: "hidden" });
  await page.evaluate((scale) => {
    const vp = activeViewport();
    vp.scale = scale;
    layoutViewport(vp);
  }, previousScale);
  const at = await page.evaluate(() => imageToClient(activeViewport(), { x: 64, y: 48 }));
  await page.mouse.click(at.x, at.y);
  await page.waitForTimeout(150);
  const placed = await page.evaluate(() => {
    const vp = activeViewport();
    if (!vp.lens || !vp.dom.lens || vp.dom.lens.hidden) return null;
    const context = vp.dom.lens.getContext("2d");
    return {
      at: { x: vp.lens.x, y: vp.lens.y },
      disc: Array.from(context.getImageData(vp.dom.lens.width / 2, vp.dom.lens.height / 2, 1, 1).data),
    };
  });
  // The switch to Linear hides the placed lens with the sentence and
  // redraws nothing: the disc's bytes stay the source-size draw's.
  await choose(1);
  await page.waitForTimeout(300);
  const underLinear = await page.evaluate(() => {
    const vp = activeViewport();
    const context = vp.dom.lens.getContext("2d");
    return {
      hidden: vp.dom.lens.hidden,
      words: document.getElementById("status").textContent,
      disc: Array.from(context.getImageData(vp.dom.lens.width / 2, vp.dom.lens.height / 2, 1, 1).data),
    };
  });
  // The switch back to Nearest shows the lens again from the source-size
  // grey, at the same placed point.
  await choose(0);
  await page.waitForTimeout(300);
  const again = await page.evaluate(() => {
    const vp = activeViewport();
    return {
      hidden: vp.dom.lens ? vp.dom.lens.hidden : null,
      at: vp.lens ? { x: vp.lens.x, y: vp.lens.y } : null,
    };
  });
  // The pass 2 D2 race, derived by hand from synthetic.rs sample_hu and
  // PS3.3 C.11.2.1.2.1's window (centre 40, width 400) on slice 0. The
  // settled Linear at scale 2 holds the 256 by 192 target raster in the
  // cell's grey, and choosing Nearest starts its trial while the grey is
  // still that raster, until the source-size reply lands. In that window
  // the lens guard must read what the grey holds, not the trial's mode: the
  // zoom's layout re-render in the same task must refuse, because the disc
  // would otherwise draw the target raster through source coordinates. The
  // lens sits at image point (64, 48), sample_hu's body at 40 HU, whose
  // display byte is ((40 - 39.5) / 399 + 0.5) * 255 rounded once, 128. The
  // target raster's texel (64, 48) samples source (32.25, 24.25), whose
  // four neighbours (31, 23) through (32, 24) all lie outside the body
  // ellipse, 32^2 * 28^2 + 24^2 * 40^2 = 1,724,416 against 1,254,400, so
  // all four are air at -1000 HU and the misread disc centre would read 0.
  await page.evaluate(() => {
    const vp = activeViewport();
    vp.zoomMode = "free";
    vp.scale = 2;
    layoutViewport(vp);
  });
  await choose(1);
  const race = await page.evaluate(() => {
    const vp = activeViewport();
    chooseInterpolation(vp, 0);
    const rect = vp.dom.canvas.getBoundingClientRect();
    zoomAt(vp, rect.left + rect.width / 2, rect.top + rect.height / 2, 1.05);
    const node = vp.dom.lens;
    const context = node.getContext("2d");
    return {
      hidden: node.hidden,
      words: document.getElementById("status").textContent,
      disc: Array.from(context.getImageData(node.width / 2, node.height / 2, 1, 1).data),
    };
  });
  // Once the source-size reply lands the lens shows again from the stored
  // grey at 128, and the lens's own refusal sentence leaves the status line
  // (the pass 2 N2 row).
  await page.waitForFunction(() => activeViewport().grey && activeViewport().grey.sourceWidth == null,
    null, { timeout: 20000 });
  await page.waitForTimeout(300);
  const raceAfter = await page.evaluate(() => {
    const vp = activeViewport();
    const node = vp.dom.lens;
    const context = node.getContext("2d");
    return {
      hidden: node.hidden,
      words: document.getElementById("status").textContent,
      disc: Array.from(context.getImageData(node.width / 2, node.height / 2, 1, 1).data),
    };
  });
  return {
    armedRefused,
    armedWords: armed.words,
    placed: Boolean(placed),
    hiddenUnderLinear: underLinear.hidden && underLinear.words === SENTENCE,
    linearWords: underLinear.words,
    discUnchanged: Boolean(placed) && placed.disc.join(",") === underLinear.disc.join(","),
    shownAgain: Boolean(placed) && again.hidden === false
      && again.at && again.at.x === placed.at.x && again.at.y === placed.at.y,
    raceRefused: race.hidden === true,
    raceDisc: race.disc[0],
    raceShownAgain: raceAfter.hidden === false && raceAfter.disc[0] === 128,
    raceWordsCleared: raceAfter.words === "",
  };
}

async function lensFixture(page, url) {
  await page.goto(url);
  await page.locator("#source-synthetic").click();
  await page.waitForFunction(() => viewports.some((vp) => vp.paintedImage), null, { timeout: 20000 });
  await page.waitForTimeout(400);
  await page.evaluate(() => {
    const vp = activeViewport();
    vp.zoomMode = "free";
    vp.scale = 1;
    layoutViewport(vp);
  });
  await viewerAction(page.locator("#tool-length"), "click");
  await choosePicker(page, page.locator("#lens-factor"), "2");
  await viewerAction(page.locator("#toggle-lens"), "click");
  const armed = await page.evaluate(() => ({
    pressed: document.getElementById("toggle-lens").getAttribute("aria-pressed"),
    active: document.getElementById("toggle-lens").classList.contains("active"),
  }));
  // The placing click at the image point (64, 48), consumed before the
  // length tool's dispatch: the lens places and no mark is drawn.
  const at = await page.evaluate(() => imageToClient(activeViewport(), { x: 64, y: 48 }));
  await page.mouse.click(at.x, at.y);
  await page.waitForTimeout(150);
  const placed = await page.evaluate(() => {
    const vp = activeViewport();
    return {
      lens: vp.lens ? { x: vp.lens.x, y: vp.lens.y, radius: vp.lens.radius, factor: vp.lens.factor } : null,
      hidden: vp.dom.lens ? vp.dom.lens.hidden : null,
      marks: vp.dom.ink.querySelectorAll("[data-id]").length,
      draft: typeof draft === "undefined" || draft === null,
      pressed: document.getElementById("toggle-lens").getAttribute("aria-pressed"),
    };
  });
  // The fixture rows, each a hand-computed grey byte off the disc's backing.
  const rows = await page.evaluate(() => {
    const node = activeViewport().dom.lens;
    const context = node.getContext("2d");
    const centre = node.width / 2;
    const read = (dx, dy) => Array.from(context.getImageData(centre + Math.round(dx * 2), centre + Math.round(dy * 2), 1, 1).data);
    return { at24: read(24, 0), at25: read(25, 0), at26: read(26, 0), at40: read(40, 0), at52: read(52, 0) };
  });
  // A pointer move that changes no input draws nothing.
  const stampBefore = await page.evaluate(() => activeViewport().dom.lens.dataset.lensStamp);
  await page.mouse.move(at.x + 30, at.y + 10);
  const stampAfter = await page.evaluate(() => activeViewport().dom.lens.dataset.lensStamp);
  // The 30-degree rows: CSS offset (24, 0) samples the ring texel (74, 43),
  // and CSS offset (-12.75, -23.75) the lung texel (52, 42), the read point
  // where no rotation and the reversed sign both land on the ring at 255
  // and the missing aspect correction lands in the body at 128, each a byte
  // other than the lung's 0.
  await page.evaluate(() => {
    const vp = activeViewport();
    vp.rotation = 30;
    layoutViewport(vp);
  });
  const rotatedRow = await page.evaluate(() => {
    const node = activeViewport().dom.lens;
    const context = node.getContext("2d");
    const half = node.width / 2;
    return {
      ring: Array.from(context.getImageData(half + 48, half, 1, 1).data),
      lung: Array.from(context.getImageData(half - 26, half - 48, 1, 1).data),
    };
  });
  // The anisotropic row at rotation 0: the vertical offset samples row 60
  // through aspectY 1.4, where the uncorrected rule would land at row 65.
  await page.evaluate(() => {
    const vp = activeViewport();
    vp.rotation = 0;
    layoutViewport(vp);
  });
  const verticalRow = await page.evaluate(() => {
    const node = activeViewport().dom.lens;
    const context = node.getContext("2d");
    return Array.from(context.getImageData(node.width / 2, node.width / 2 + 68, 1, 1).data);
  });
  // D1. After a window or invert change the lens reads the grey the cell
  // now shows: the lens texel that samples stored cell (76, 48), on the
  // ring at grey 255 before the invert, equals the picture's own texel
  // there after it, which the inverted reply draws at 0. A disc one reply
  // behind reads the old 255 against the picture's 0.
  await viewerAction(page.locator("#invert"), "click");
  await page.waitForFunction(() => activeViewport().dom.canvas.getContext("2d").getImageData(76, 48, 1, 1).data[0] !== 255, null, { timeout: 10000 });
  await page.waitForTimeout(150);
  const inverted = await page.evaluate(() => ({
    lens: activeViewport().dom.lens.getContext("2d").getImageData(activeViewport().dom.lens.width / 2 + 48, activeViewport().dom.lens.width / 2, 1, 1).data[0],
    picture: activeViewport().dom.canvas.getContext("2d").getImageData(76, 48, 1, 1).data[0],
  }));
  // One lens: shrink the placed disc by its rim first, because at scale 1
  // and factor 2 the whole 128 by 96 picture sits inside a radius 125 disc.
  const rimIn = await page.evaluate(() => ({
    point: imageToClient(activeViewport(), activeViewport().lens),
    radius: activeViewport().lens.radius,
  }));
  await page.mouse.move(rimIn.point.x + rimIn.radius - 3, rimIn.point.y);
  await page.mouse.down();
  await page.mouse.move(rimIn.point.x + 42, rimIn.point.y, { steps: 4 });
  await page.mouse.up();
  await page.waitForTimeout(100);
  const shrunk = await page.evaluate(() => activeViewport().lens?.radius ?? null);
  // D2. The placing click consumed the arming, so a later primary press
  // goes to the active tool, not the lens: a length drag from image (2, 94)
  // draws its mark and the single lens stays where it was placed, while the
  // button still reads pressed with the lens shown.
  const second = await page.evaluate(() => imageToClient(activeViewport(), { x: 2, y: 94 }));
  await page.mouse.move(second.x, second.y);
  await page.mouse.down();
  await page.mouse.move(second.x + 30, second.y, { steps: 3 });
  await page.mouse.up();
  await page.waitForTimeout(400);
  const replaced = await page.evaluate(() => ({
    x: activeViewport().lens?.x ?? null,
    y: activeViewport().lens?.y ?? null,
    radius: activeViewport().lens?.radius ?? null,
    nodes: document.querySelectorAll(".cell canvas.lens").length,
    marks: activeViewport().dom.ink.querySelectorAll("[data-id]").length,
    pressed: document.getElementById("toggle-lens").getAttribute("aria-pressed"),
  }));
  // D2. A press outside the picture does not place a lens either: with the
  // button armed and no lens on screen, a click in the cell past the
  // picture's edge is not the placing click, so no lens appears and the
  // button stays armed. The row runs at the end of the fixture, from the
  // arming the removal row's press left behind.
  const outside = await page.evaluate(() => {
    const rect = activeViewport().dom.cell.getBoundingClientRect();
    return { x: rect.left + 4, y: rect.top + 4 };
  });
  // The lens drags by its disc and resizes at its rim. The null guard keeps
  // a lost lens a red row in problems() instead of a TypeError here, so the
  // disarm rows report through the assertions that own them.
  const lensAt = await page.evaluate(() => {
    const vp = activeViewport();
    return vp.lens ? imageToClient(vp, vp.lens) : null;
  });
  let dragged = null;
  let offsetFrom = null;
  let offsetDragged = null;
  let resized = { radius: null };
  if (lensAt) {
    await page.mouse.move(lensAt.x, lensAt.y);
    await page.mouse.down();
    await page.mouse.move(lensAt.x + 30, lensAt.y, { steps: 4 });
    await page.mouse.up();
    await page.waitForTimeout(100);
    dragged = await page.evaluate(() => activeViewport().lens?.x ?? null);
    // N1. A press off the disc centre keeps its offset: the press lands 20
    // pixels right of the centre and the 30 pixel drag moves the centre by
    // exactly 30, where dropping the offset snaps the centre to the pointer
    // and moves it 50.
    const held = await page.evaluate(() => {
      const vp = activeViewport();
      return vp.lens ? { centre: vp.lens.x, point: imageToClient(vp, vp.lens) } : null;
    });
    if (held) {
      offsetFrom = held.centre;
      await page.mouse.move(held.point.x + 20, held.point.y);
      await page.mouse.down();
      await page.mouse.move(held.point.x + 50, held.point.y, { steps: 4 });
      await page.mouse.up();
      await page.waitForTimeout(100);
      offsetDragged = await page.evaluate(() => activeViewport().lens?.x ?? null);
    }
    const rim = await page.evaluate(() => {
      const vp = activeViewport();
      return vp.lens ? { point: imageToClient(vp, vp.lens), radius: vp.lens.radius } : null;
    });
    if (rim) {
      await page.mouse.move(rim.point.x + rim.radius - 3, rim.point.y);
      await page.mouse.down();
      await page.mouse.move(rim.point.x + rim.radius + 27, rim.point.y, { steps: 4 });
      await page.mouse.up();
      await page.waitForTimeout(100);
      resized = await page.evaluate(() => ({ radius: activeViewport().lens?.radius ?? null }));
    }
  }
  // The factor travels from the select, and lensFactor refuses 1.7 by name.
  await choosePicker(page, page.locator("#lens-factor"), "2.5");
  await page.waitForTimeout(100);
  const factor = await page.evaluate(() => {
    const refused = lensFactor(1.7);
    const words = document.getElementById("status").textContent;
    return { lens: activeViewport().lens?.factor ?? null, refused, words };
  });
  // D1. The removal row starts from the placed lens with no armed leftover:
  // the placing click consumed the arming, so one press removes the lens
  // and leaves the button unpressed.
  await viewerAction(page.locator("#toggle-lens"), "click");
  const removed = await page.evaluate(() => ({
    lens: activeViewport().lens,
    hidden: activeViewport().dom.lens ? activeViewport().dom.lens.hidden : null,
    pressed: document.getElementById("toggle-lens").getAttribute("aria-pressed"),
  }));
  // Open evidence for the MPR refusal until F-203's MPR mode lands: the
  // predicate this slice implements is driven on a real cell. The press
  // arms, so the refusal is the arming path's own.
  await page.evaluate(() => { activeViewport().mprMode = true; });
  await viewerAction(page.locator("#toggle-lens"), "click");
  const mprWords = await page.evaluate(() => document.getElementById("status").textContent);
  await page.evaluate(() => { activeViewport().mprMode = false; });
  // Arm again with no lens on screen for the outside-picture row.
  await viewerAction(page.locator("#toggle-lens"), "click");
  await page.mouse.click(outside.x, outside.y);
  await page.waitForTimeout(150);
  const outsideRow = await page.evaluate(() => {
    const lens = activeViewport().lens;
    return {
      x: lens ? lens.x : null,
      y: lens ? lens.y : null,
      radius: lens ? lens.radius : null,
      pressed: document.getElementById("toggle-lens").getAttribute("aria-pressed"),
    };
  });
  return { armed, placed, rows, stampHeld: stampBefore === stampAfter, rotatedRow, verticalRow, inverted, shrunk, replaced, outsideRow, dragged, offsetFrom, offsetDragged, resized, factor, removed, mprWords };
}

// F-283 slice B, AC16. A placed lens is removed with the named sentence when its
// cell enters tile mode, and the lens refuses by name in tile mode.
async function lensTileHide(page, url) {
  await page.goto(url);
  await page.locator("#source-synthetic").click();
  await page.waitForFunction(() => viewports.some((vp) => vp.paintedImage), null, { timeout: 20000 });
  await page.waitForTimeout(400);
  await viewerAction(page.locator("#toggle-lens"), "click");
  const centre = await page.evaluate(() => {
    const rect = viewports[0].dom.cell.getBoundingClientRect();
    return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
  });
  await page.mouse.click(centre.x, centre.y);
  await page.waitForTimeout(150);
  const before = await page.evaluate(() => ({
    lens: Boolean(activeViewport().lens),
    hidden: activeViewport().dom.lens ? activeViewport().dom.lens.hidden : null,
  }));
  await viewerAction(page.locator("#tile-mode"), "click");
  await page.waitForTimeout(300);
  const hidden = await page.evaluate(() => ({
    lens: activeViewport().lens,
    nodeHidden: activeViewport().dom.lens ? activeViewport().dom.lens.hidden : null,
    words: document.getElementById("status").textContent,
    pressed: document.getElementById("toggle-lens").getAttribute("aria-pressed"),
  }));
  // The refusal by name while the cell is in tile mode.
  await viewerAction(page.locator("#toggle-lens"), "click");
  const refused = await page.evaluate(() => document.getElementById("status").textContent);
  // Back out of tile mode, arm and place again, and enter tile mode once
  // more: the hide path runs from a placed lens, not only from the entry
  // state. The entry removed the lens and the placement had already
  // consumed the arming, so arm it again first.
  await viewerAction(page.locator("#tile-mode"), "click");
  await page.waitForTimeout(300);
  await viewerAction(page.locator("#toggle-lens"), "click");
  await page.mouse.click(centre.x, centre.y);
  await page.waitForTimeout(150);
  const replaced = await page.evaluate(() => ({ lens: Boolean(activeViewport().lens) }));
  await viewerAction(page.locator("#tile-mode"), "click");
  await page.waitForTimeout(300);
  const hiddenAgain = await page.evaluate(() => ({
    lens: activeViewport().lens,
    nodeHidden: activeViewport().dom.lens ? activeViewport().dom.lens.hidden : null,
    words: document.getElementById("status").textContent,
  }));
  await viewerAction(page.locator("#tile-mode"), "click");
  return { before, hidden, refused, replaced, hiddenAgain };
}

// F-283 AC14 on F-203's MPR cell. The preset enters the outlined cell's
// series as its three orthogonal planes and the row drives cell 0, the
// axial one, through the view controls. Planar rotate acts on the cell's
// drawn plane through the stage transform: the drag is AC1's own gesture
// around the cell centre, (+173, 0) to (+173, -100), whose hand-computed
// sweep is +30.0294 degrees, so 0 - 30.0294 normalises to 330, and the
// wheel turns in steps of ten with the tool chosen. The lens button and
// the two link toggles refuse by name with no request sent: the lens
// because the plane is drawn in the volume worker and the page holds no
// grey bytes for it (F-203-design.md, its Scope), the toggles because
// F-203 refuses F-209 links in an MPR cell (F-203-design.md, its Scope,
// the per-frame refusal bullet).
async function mprControls(page, url, folder) {
  const link = intercept(page);
  await page.addInitScript(VOLUME_OUT_COUNTER);
  await openLocal(page, url, folder, 1, 1, [[0, 1]], 1);
  await viewerAction(page.locator("#mpr-preset"), "click");
  await page.waitForFunction(() => viewports[0].mprFacts && viewports[0].mprResidency > 0, null, { timeout: 30000 });
  await page.waitForTimeout(800);
  await clickCell(page, 0);
  const workersOut = () => page.evaluate(() => window.__volumeOut);
  // The planar rotate tool is chosen on the MPR cell and the AC1 drag
  // turns the drawn plane.
  await viewerAction(page.locator("#tool-rotate-planar"), "click");
  const centre = await page.evaluate(() => {
    const rect = viewports[0].dom.cell.getBoundingClientRect();
    return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
  });
  await page.mouse.move(centre.x + 173, centre.y);
  await page.mouse.down();
  await page.mouse.move(centre.x + 173, centre.y - 100, { steps: 8 });
  await page.mouse.up();
  await page.waitForTimeout(200);
  const rotated = await page.evaluate(() => ({
    rotation: viewports[0].rotation,
    stage: getComputedStyle(viewports[0].dom.mprWrap).transform,
    active: document.getElementById("tool-rotate-planar").classList.contains("active"),
  }));
  // The wheel, two bursts of 120 with the pointer over the plane: 10
  // degrees each, scroll down adding 10, 330 to 350. The plane's still
  // index does not move: the wheel turns instead of scrolling it.
  const indexBefore = await page.evaluate(() => viewports[0].viewIndex);
  await page.mouse.move(centre.x + 173, centre.y - 100);
  await page.mouse.wheel(0, 120);
  await page.waitForTimeout(150);
  await page.mouse.wheel(0, 120);
  await page.waitForTimeout(150);
  const wheeled = await page.evaluate(() => ({
    rotation: viewports[0].rotation, index: viewports[0].viewIndex,
  }));
  // F-283 review pass 1, D3. The preset's sagittal cell is cell 1, whose
  // still index at entry is the centre of its own axis, the 48 column
  // axis, so 24, past the 20 slice stack the cell left. The wheel's gate
  // reads the plane there, never the stack image, so the rotate tool's
  // wheel turns it and the scroll tool's wheel moves its still index.
  const sagittal = { before: await page.evaluate(() => viewports[1].viewIndex) };
  await clickCell(page, 1);
  await viewerAction(page.locator("#tool-rotate-planar"), "click");
  const sagittalCentre = await page.evaluate(() => {
    const rect = viewports[1].dom.cell.getBoundingClientRect();
    return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
  });
  await page.mouse.move(sagittalCentre.x, sagittalCentre.y);
  await page.mouse.wheel(0, 120);
  await page.waitForTimeout(150);
  await page.mouse.wheel(0, 120);
  await page.waitForTimeout(150);
  sagittal.wheeled = await page.evaluate(() => ({
    rotation: viewports[1].rotation, index: viewports[1].viewIndex,
  }));
  // The scroll tool's wheel moves the plane's still index along the
  // plane's own axis and leaves the turn alone. The tool click moved the
  // pointer to the toolbar, so the wheel's viewport is brought back under
  // the pointer first, the way the AC1 row does.
  await viewerAction(page.locator("#tool-scroll"), "click");
  await page.mouse.move(sagittalCentre.x, sagittalCentre.y);
  await page.mouse.wheel(0, 120);
  await page.waitForTimeout(300);
  sagittal.scrolled = await page.evaluate(() => ({
    rotation: viewports[1].rotation, index: viewports[1].viewIndex,
  }));
  // F-283 review pass 1, S2. Cell 1 returns to its stack view beside the
  // MPR cell, so the refusal half's fixture holds a real link source: an
  // accepted toggle would send a request body, and the counters can go
  // red under a deleted refusal. The outlined cell comes back to the MPR
  // cell 0 before the refusals are driven.
  await choosePicker(page, page.locator('.cell[data-cell="1"] .mpr-select'), "stack");
  await page.waitForFunction(() => viewports[1].mprMode === null, null, { timeout: 15000 });
  await page.waitForTimeout(600);
  const stackSource = await page.evaluate(() => ({
    mpr: viewports[1].mprMode, series: Boolean(viewports[1].seriesKey),
  }));
  await clickCell(page, 0);
  // The refusals. The request and worker counts are taken after the
  // rotate row settles, and each refused control must move neither.
  const requestsBefore = link.bodies.length;
  const workersBefore = await workersOut();
  await page.waitForTimeout(400);
  await viewerAction(page.locator("#toggle-lens"), "click");
  const lensWords = await page.evaluate(() => document.getElementById("status").textContent);
  const lensState = await page.evaluate(() => ({
    armed: viewports[0].lensArmed,
    pressed: document.getElementById("toggle-lens").getAttribute("aria-pressed"),
  }));
  await page.waitForTimeout(400);
  const afterLens = { requests: link.bodies.length, workers: await workersOut() };
  await viewerAction(page.locator("#toggle-sliceinter"), "click");
  const sliceWords = await page.evaluate(() => document.getElementById("status").textContent);
  const sliceState = await page.evaluate(() => ({
    held: viewports[0].sliceInter,
    pressed: document.getElementById("toggle-sliceinter").getAttribute("aria-pressed"),
  }));
  await page.waitForTimeout(400);
  const afterSlice = { requests: link.bodies.length, workers: await workersOut() };
  await viewerAction(page.locator("#toggle-overlaygrid"), "click");
  const gridWords = await page.evaluate(() => document.getElementById("status").textContent);
  const gridState = await page.evaluate(() => ({
    held: viewports[0].overlayGrid,
    pressed: document.getElementById("toggle-overlaygrid").getAttribute("aria-pressed"),
  }));
  await page.waitForTimeout(400);
  const afterGrid = { requests: link.bodies.length, workers: await workersOut() };
  // The matrix's second entry is the sine of the angle, so the drawn
  // plane's 330 degree turn reads b = sin(330 degrees) = -0.5.
  const matrix = rotated.stage.startsWith("matrix(")
    ? rotated.stage.slice(7, -1).split(",").map(Number)
    : null;
  return {
    rotated: { ...rotated, b: matrix ? matrix[1] : null },
    indexBefore,
    wheeled,
    sagittal,
    stackSource,
    refusals: { requestsBefore, workersBefore, lensWords, lensState, afterLens, sliceWords, sliceState, afterSlice, gridWords, gridState, afterGrid },
  };
}

// The wheel's turn step, shared by the MPR turn rows: single bursts of 10
// degrees, scroll down adding 10, the AC14 step, over the cell named.
// N3, review pass 2: the loop is bounded, so a page mutation that stops
// the wheel from turning names its row instead of hanging the suite until
// the outer timeout. The bound is twice the longest real climb, the 18
// bursts from 180 back to 0.
async function wheelTo(page, cell, target) {
  for (let bursts = 0; bursts < 36; bursts += 1) {
    const rotation = await page.evaluate((c) => viewports[c].rotation, cell);
    if (rotation === target) return;
    await page.mouse.wheel(0, 120);
    await page.waitForTimeout(150);
  }
  throw new Error(`wheelTo did not reach ${target} degrees in 36 wheel bursts on cell ${cell}, the wheel stopped turning the plane`);
}

// F-283 review pass 1, D1 and D2, on the AC14 volume fixture. The wrap's
// rotate is a display turn, so the pointer readout is taken back through
// the same rotate step clientToImage uses before the grid mapping, and a
// turn moves the drawn plane under a standing readout, which goes. The
// orientation letters hide while the plane is turned, as the stack route's
// corner letters do, and return at 0. Hand computation from the fixture's
// spec: the axial plane is 48 columns by 32 rows over slice k = 10, the
// centre of the 20 slice axis, whose modality value at grid column c is
// 10 * c + 20 * 10, the stored value 10 * column + 20 * k behind the
// rescale (PS3.3 C.7.6.2.1-1 and C.11.2). A CSS
// rotate(90deg) is a clockwise turn, so the drawn picture's on-screen
// top-left corner 3 px inside shows grid column 0, row 31, and at 180
// degrees grid column 47, row 31: the readout names "C 1  R 32" and
// "C 48  R 32", with the worker's probe values 200 and 670.
async function mprTurnRows(page, url, folder) {
  await openLocal(page, url, folder, 1, 1, [[0, 1]], 1);
  await viewerAction(page.locator("#mpr-preset"), "click");
  await page.waitForFunction(() => viewports[0].mprFacts && viewports[0].mprResidency > 0, null, { timeout: 30000 });
  await page.waitForTimeout(800);
  await clickCell(page, 0);
  await viewerAction(page.locator("#tool-rotate-planar"), "click");
  // The cross and its readout show only while the cross toggle holds.
  await viewerAction(page.locator("#toggle-cross"), "click");
  const centre = await page.evaluate(() => {
    const rect = viewports[0].dom.cell.getBoundingClientRect();
    return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
  });
  // The readout stands over the unturned plane first, and one wheel burst
  // clears it: the turn moved the drawn plane under the standing readout.
  await page.mouse.move(centre.x, centre.y);
  await page.waitForTimeout(200);
  const standing = await page.evaluate(() => ({
    hidden: document.getElementById("cross-h").hidden,
    words: document.getElementById("cross-read").textContent,
  }));
  await page.mouse.wheel(0, 120);
  await page.waitForTimeout(250);
  const clearedOnTurn = await page.evaluate(() => document.getElementById("cross-h").hidden);
  // Wheel to the target angle in single bursts of 10 degrees, scroll down
  // adding 10, the AC14 step.
  await wheelTo(page, 0, 90);
  // 3 px inside the drawn picture's top-left corner: the turned canvas's
  // own bounding box is the drawn picture's box at 90 and at 180 degrees.
  await page.mouse.move(await page.evaluate(() => {
    const box = viewports[0].mprCanvas.getBoundingClientRect();
    return box.left + 3;
  }), await page.evaluate(() => {
    const box = viewports[0].mprCanvas.getBoundingClientRect();
    return box.top + 3;
  }));
  await page.waitForTimeout(250);
  const read90 = await page.evaluate(() => document.getElementById("cross-read").textContent);
  await page.waitForFunction(() => document.getElementById("cross-read").textContent.includes("200  ("), null, { timeout: 10000 })
    .catch(async () => {
      console.error("D1: the worker's probe value at the 90 degree corner did not arrive:", await page.evaluate(() => document.getElementById("cross-read").textContent));
    });
  const value90 = await page.evaluate(() => document.getElementById("cross-read").textContent);
  const edges = () => page.evaluate(() => ["left", "right", "top", "bottom"].map((side) => ({
    side, hidden: viewports[0].dom.edges[side].hidden, words: viewports[0].dom.edges[side].textContent,
  })));
  const edges90 = await edges();
  await wheelTo(page, 0, 180);
  await page.mouse.move(await page.evaluate(() => {
    const box = viewports[0].mprCanvas.getBoundingClientRect();
    return box.left + 3;
  }), await page.evaluate(() => {
    const box = viewports[0].mprCanvas.getBoundingClientRect();
    return box.top + 3;
  }));
  await page.waitForTimeout(250);
  const read180 = await page.evaluate(() => document.getElementById("cross-read").textContent);
  await page.waitForFunction(() => document.getElementById("cross-read").textContent.includes("670  ("), null, { timeout: 10000 })
    .catch(async () => {
      console.error("D1: the worker's probe value at the 180 degree corner did not arrive:", await page.evaluate(() => document.getElementById("cross-read").textContent));
    });
  const value180 = await page.evaluate(() => document.getElementById("cross-read").textContent);
  const edges180 = await edges();
  const letters = await page.evaluate(() => (viewports[0].mprFacts && Array.isArray(viewports[0].mprFacts.letters)) ? viewports[0].mprFacts.letters : null);
  // Eighteen bursts back round to 0 degrees: the letters return and the
  // wrap carries no transform.
  await wheelTo(page, 0, 0);
  await page.waitForTimeout(250);
  const edges0 = await edges();
  const wrap0 = await page.evaluate(() => viewports[0].dom.mprWrap.style.transform);
  return { standing, clearedOnTurn, read90, value90, edges90, read180, value180, edges180, letters, edges0, wrap0 };
}

// F-283 review pass 1, S1. A stack rotation does not carry into the MPR
// plane: entering an MPR mode starts the plane unturned, the way the
// flips already stay with the stack view, and leaving it restores the
// stack view's own rotation.
async function mprTurnCarry(page, url, folder) {
  await openLocal(page, url, folder, 1, 1, [[0, 1]], 1);
  await clickCell(page, 0);
  await viewerAction(page.locator("#rotate"), "click");
  await page.waitForTimeout(300);
  const stack = await page.evaluate(() => ({
    rotation: viewports[0].rotation,
    stage: viewports[0].dom.stage.style.transform,
  }));
  await viewerAction(page.locator("#mpr-preset"), "click");
  await page.waitForFunction(() => viewports[0].mprFacts && viewports[0].mprResidency > 0, null, { timeout: 30000 });
  await page.waitForTimeout(800);
  const entered = await page.evaluate(() => ({
    rotation: viewports[0].rotation,
    wrap: viewports[0].dom.mprWrap.style.transform,
    mode: viewports[0].mprMode,
  }));
  await choosePicker(page, page.locator('.cell[data-cell="0"] .mpr-select'), "stack");
  await page.waitForFunction(() => viewports[0].mprMode === null, null, { timeout: 15000 });
  await page.waitForTimeout(600);
  const left = await page.evaluate(() => ({
    rotation: viewports[0].rotation,
    stage: viewports[0].dom.stage.style.transform,
  }));
  return { stack, entered, left };
}

// F-283 review pass 2, D1 and S1, on the AC14 volume fixture. D1: a
// quarter turn of a non-square plane is fitted through the turned extents
// the way the stack route's fitScale fits its own turned picture, so the
// whole turned plane stays inside its cell. Hand computation from the
// fixture's spec: the preset's sagittal plane is 32 columns by 20 rows
// over the 48 slice column axis and the coronal plane 48 columns by 20
// rows over the 32 slice row axis, so each plane's shown box is taller
// than its cell is wide, and a 90 degree clockwise turn lays the plane's
// long side across the cell's width. The fit through the turned extents
// bounds that side by the cell's width, so the canvas's turned bounding
// box lies inside the cell box. S1: a plane change inside an MPR mode
// starts the new plane unturned, the way entering one does, so the axial
// plane turned to 30 degrees reads 0 once Sagittal is chosen in the Plane
// control.
async function mprTurnFitRows(page, url, folder) {
  await openLocal(page, url, folder, 1, 1, [[0, 1]], 1);
  await viewerAction(page.locator("#mpr-preset"), "click");
  await page.waitForFunction(() => viewports[0].mprFacts && viewports[0].mprResidency > 0, null, { timeout: 30000 });
  await page.waitForTimeout(800);
  // The axial cell turned to 30 degrees: three wheel bursts with the
  // rotate tool, the pointer brought back over the cell after the tool
  // click moved it to the toolbar.
  await clickCell(page, 0);
  await viewerAction(page.locator("#tool-rotate-planar"), "click");
  const axialCentre = await page.evaluate(() => {
    const rect = viewports[0].dom.cell.getBoundingClientRect();
    return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
  });
  await page.mouse.move(axialCentre.x, axialCentre.y);
  await wheelTo(page, 0, 30);
  const turnedAxial = await page.evaluate(() => ({
    rotation: viewports[0].rotation,
    wrap: viewports[0].dom.mprWrap.style.transform,
    mode: viewports[0].mprMode,
  }));
  // Sagittal chosen in the Plane control on the turned cell: the new
  // plane starts unturned.
  await choosePicker(page, page.locator('.cell[data-cell="0"] .mpr-select'), "sagittal");
  await page.waitForFunction(() => viewports[0].mprMode === "sagittal" && viewports[0].mprFacts && viewports[0].mprResidency > 0, null, { timeout: 30000 });
  await page.waitForTimeout(800);
  const changed = await page.evaluate(() => ({
    rotation: viewports[0].rotation,
    wrap: viewports[0].dom.mprWrap.style.transform,
    mode: viewports[0].mprMode,
  }));
  // The preset's sagittal and coronal cells turned 90 degrees: the drawn
  // plane's turned bounding box, the canvas's own box under the wrap's
  // rotate, lies inside the cell's box.
  const fits = {};
  for (const cell of [1, 2]) {
    await clickCell(page, cell);
    await viewerAction(page.locator("#tool-rotate-planar"), "click");
    const centre = await page.evaluate((c) => {
      const rect = viewports[c].dom.cell.getBoundingClientRect();
      return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
    }, cell);
    await page.mouse.move(centre.x, centre.y);
    await wheelTo(page, cell, 90);
    await page.waitForTimeout(300);
    fits[cell === 1 ? "sagittal" : "coronal"] = await page.evaluate((c) => {
      const cellBox = viewports[c].dom.cell.getBoundingClientRect();
      const turned = viewports[c].mprCanvas.getBoundingClientRect();
      return {
        rotation: viewports[c].rotation,
        cell: { left: cellBox.left, top: cellBox.top, right: cellBox.right, bottom: cellBox.bottom },
        turned: { left: turned.left, top: turned.top, right: turned.right, bottom: turned.bottom },
      };
    }, cell);
  }
  return { turnedAxial, changed, fits };
}

function planarRotationProblems(rot) {
  const found = [];
  if (Math.abs(rot.rotated.rotation - 330) > 0.5) {
    found.push(`AC1: the drag left rotation ${rot.rotated.rotation}, not 330 within half a degree`);
  }
  const matrix = rot.rotated.stage.match(/matrix\(([^)]+)\)/);
  const b = matrix ? Number(matrix[1].split(",")[1]) : NaN;
  if (!(Math.abs(b + 0.5) <= 1e-6)) {
    found.push(`AC1: the stage transform at 330 degrees reads ${rot.rotated.stage}, not a 30 degree counter-clockwise turn`);
  }
  if (!rot.rotated.letters.every((hidden) => hidden)) {
    found.push(`AC1: the corner letters did not all hide under the non-zero rotation: ${rot.rotated.letters}`);
  }
  if (!rot.rotated.labelAfter || rot.rotated.labelAfter !== rot.labelBefore) {
    found.push(`AC1: the pre-rotation length label changed from ${rot.labelBefore} to ${rot.rotated.labelAfter}`);
  }
  if (rot.wheeled.rotation !== 350) {
    found.push(`AC1: two wheel bursts left rotation ${rot.wheeled.rotation}, not 350 with 10 degrees a burst`);
  }
  if (rot.wheeled.viewIndex !== rot.indexBefore) {
    found.push(`AC1: the wheel scrolled the frame from index ${rot.indexBefore} to ${rot.wheeled.viewIndex} while the rotate tool is active`);
  }
  if (rot.refused.mode !== "fit" || !rot.refused.reason.includes("multiple of 90")) {
    found.push(`AC1: one to one at 350 degrees gave mode ${rot.refused.mode} with reason ${rot.refused.reason}, not Fit with the rotation sentence`);
  }
  if (rot.atQuadrant !== 0) found.push(`AC1: the wheel from 350 did not land on the normalised 0 (${rot.atQuadrant})`);
  if (rot.held.mode !== "one" || !rot.held.backing) {
    found.push(`AC1: one to one did not enter at the quadrant (mode ${rot.held.mode}, backing ${rot.held.backing})`);
  }
  if (rot.exited.mode !== "fit" || rot.exited.rotation !== 330 || !rot.exited.reason.includes("multiple of 90")) {
    found.push(`AC1: the held mode did not exit to Fit at 330 with the sentence (mode ${rot.exited.mode}, rotation ${rot.exited.rotation}, reason ${rot.exited.reason})`);
  }
  if (rot.at270.rotation !== 270) found.push(`AC1: the drag to the -90 direction left ${rot.at270.rotation}, not the normalised 270`);
  if (rot.reentered.mode !== "one" || rot.reentered.rotation !== 270 || !rot.reentered.backing) {
    found.push(`AC1: one to one did not re-enter at the normalised 270 (mode ${rot.reentered.mode}, rotation ${rot.reentered.rotation}, backing ${rot.reentered.backing})`);
  }
  if (rot.direct !== 270 || rot.directEntered.mode !== "one" || !rot.directEntered.backing) {
    found.push(`AC1: the direct 270 gave rotation ${rot.direct} with mode ${rot.directEntered.mode} and backing ${rot.directEntered.backing}, not one to one at 270`);
  }
  if (rot.reenteredPixels.length !== rot.directPixels.length
    || rot.reenteredPixels.some((byte, at) => byte !== rot.directPixels[at])) {
    found.push("AC1: the re-entered one to one at the normalised 270 does not draw the same pixels as a direct 270");
  }
  return found;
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
  // F-283 AC15, the live row: a real MPR cell is no local source for a
  // toggled stack cell, and a toggle does not carry into the MPR mode its
  // own cell enters.
  const ac15 = rows.mprSourceAndClear;
  if (ac15.stack.cut !== 1) {
    found.push(`AC15: cell 0 held ${ac15.stack.cut} cuts before cell 1 entered the MPR mode, not the one drawn cut`);
  }
  if (ac15.mprState.mode === null || ac15.mprState.residency < 1) {
    found.push(`AC15: cell 1 did not become a real MPR cell (mode ${ac15.mprState.mode}, residency ${ac15.mprState.residency})`);
  }
  if (ac15.excluded.cut !== 0) {
    found.push(`AC15: cell 0 keeps ${ac15.excluded.cut} cut nodes drawn from the MPR cell 1, not none`);
  }
  const excludedNote = noteWords(ac15.excluded);
  if (!excludedNote.includes("Cell 1") || !excludedNote.includes("MPR")) {
    found.push(`AC15: the toggled cell's notice does not name the MPR source: ${excludedNote}`);
  }
  if (ac15.gridBeside.cut !== 0 || ac15.gridBeside.grid !== 0) {
    found.push(`AC15: beside the MPR cell cell 0 holds cut ${ac15.gridBeside.cut} and grid ${ac15.gridBeside.grid}, not none drawn from cell 1`);
  }
  const ac15GridNote = noteWords(ac15.gridBeside);
  if (!ac15GridNote.includes("Cell 1") || !ac15GridNote.includes("MPR")) {
    found.push(`AC15: the notice beside the grid toggle does not name the MPR source: ${ac15GridNote}`);
  }
  const cleared = ac15.cleared;
  if (!cleared.sentence.includes("slice intersection") || !cleared.sentence.includes("overlay grid") || !cleared.sentence.includes("MPR")) {
    found.push(`AC15: entering the MPR mode in the toggled cell does not name the clearing: "${cleared.sentence}"`);
  }
  if (cleared.state.mode === null || cleared.state.residency < 1) {
    found.push(`AC15: the toggled cell did not enter a real MPR mode (mode ${cleared.state.mode}, residency ${cleared.state.residency})`);
  }
  if (cleared.state.sliceInter || cleared.state.overlayGrid) {
    found.push(`AC15: a toggle carried into the MPR mode (sliceInter ${cleared.state.sliceInter}, overlayGrid ${cleared.state.overlayGrid})`);
  }
  if (cleared.state.slicePressed !== "false" || cleared.state.gridPressed !== "false") {
    found.push(`AC15: the toggle buttons stayed pressed in the MPR mode (slice ${cleared.state.slicePressed}, grid ${cleared.state.gridPressed})`);
  }
  if (cleared.cell0.cut !== 0 || cleared.cell0.grid !== 0) {
    found.push(`AC15: after the clearing cell 0 holds cut ${cleared.cell0.cut} and grid ${cleared.cell0.grid}, not none`);
  }
  if (cleared.cell1.cut !== 0 || cleared.cell1.grid !== 0) {
    found.push(`AC15: after the clearing cell 1 holds cut ${cleared.cell1.cut} and grid ${cleared.cell1.grid}, not none`);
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
  // F-283 slice B, AC1.
  found.push(...planarRotationProblems(rows.planarRotate));
  // D5. AC2 and lead ruling 1: the plain magnifier's general branch at a
  // non-quadrant rotation.
  const magRow = rows.magRotated;
  if (magRow.hidden) found.push("AC2: the plain magnifier stayed hidden under the 30-degree rotation");
  if (!magRow.lung || magRow.lung[0] !== 0) {
    found.push(`AC2: the plain magnifier's rotated copy at the lung read reads ${magRow.lung ? magRow.lung[0] : "nothing"}, not grey 0`);
  }
  // F-283 slice B, AC2.
  const lens = rows.lensFixture;
  if (lens.armed.pressed !== "true" || !lens.armed.active) {
    found.push(`AC2: arming the lens gave aria-pressed ${lens.armed.pressed} and active ${lens.armed.active}`);
  }
  if (!lens.placed.lens || lens.placed.lens.x !== 64 || lens.placed.lens.y !== 48
    || lens.placed.lens.radius !== 125 || lens.placed.lens.factor !== 2) {
    found.push(`AC2: the placing click left ${JSON.stringify(lens.placed.lens)}, not one lens of radius 125 and factor 2 at (64, 48)`);
  }
  if (lens.placed.pressed !== "true") {
    found.push(`AC2: the placing click left the button aria-pressed ${lens.placed.pressed}, not still pressed while the lens is shown`);
  }
  if (lens.placed.hidden !== false || lens.placed.marks !== 0 || !lens.placed.draft) {
    found.push(`AC2: the placing click was not consumed before the tool dispatch (hidden ${lens.placed.hidden}, marks ${lens.placed.marks}, draft free ${lens.placed.draft})`);
  }
  for (const [name, row, byte] of [
    ["+24 the ring column 76", lens.rows.at24, 255],
    ["+25 the centre of column 76", lens.rows.at25, 255],
    ["+26 into column 77", lens.rows.at26, 0],
    ["+40 the lung", lens.rows.at40, 0],
    ["+52 the lung column 90", lens.rows.at52, 0],
    ["the 30-degree ring texel (74, 43)", lens.rotatedRow.ring, 255],
    ["the 30-degree lung texel (52, 42)", lens.rotatedRow.lung, 0],
    ["the vertical row texel (64, 60)", lens.verticalRow, 255],
  ]) {
    if (!row || row[0] !== byte) {
      found.push(`AC2: the lens row ${name} reads ${row ? row[0] : "nothing"}, not grey ${byte}`);
    }
  }
  if (lens.inverted.picture !== 0 || lens.inverted.lens !== lens.inverted.picture) {
    found.push(`D1: after the invert the lens texel reads ${lens.inverted.lens} against the picture's ${lens.inverted.picture}, not the grey the cell now shows`);
  }
  if (!lens.stampHeld) found.push("AC2: a pointer move that changes no lens input drew again");
  if (lens.shrunk === null || Math.abs(lens.shrunk - 42) > 1) {
    found.push(`AC2: the inward rim drag left radius ${lens.shrunk}, not 42 within a pixel`);
  }
  if (lens.replaced.nodes !== 1 || lens.replaced.x !== 64 || Math.abs(lens.replaced.y - 48) > 0.5
    || lens.replaced.radius === null || Math.abs(lens.replaced.radius - 42) > 1) {
    found.push(`AC2: the primary press after the placing click left ${JSON.stringify(lens.replaced)}, not the one lens untouched at (64, 48) with radius 42`);
  }
  if (lens.replaced.marks < 1) {
    found.push(`AC2: the primary press after the placing click drew ${lens.replaced.marks} marks, not the active length tool's one`);
  }
  if (lens.replaced.pressed !== "true") {
    found.push(`AC2: the primary press after the placing click left the button aria-pressed ${lens.replaced.pressed}, not still pressed while the lens is shown`);
  }
  if (lens.outsideRow.x !== null || lens.outsideRow.y !== null || lens.outsideRow.radius !== null) {
    found.push(`AC2: the armed press outside the picture left ${JSON.stringify(lens.outsideRow)}, not no lens and no placement`);
  }
  if (lens.outsideRow.pressed !== "true") {
    found.push(`AC2: the armed press outside the picture left the button aria-pressed ${lens.outsideRow.pressed}, not still armed`);
  }
  if (lens.dragged === null || Math.abs(lens.dragged - 94) > 0.5) {
    found.push(`AC2: dragging the lens 30 canvas pixels left x ${lens.dragged}, not 94 within half a stored pixel`);
  }
  if (lens.offsetFrom === null || lens.offsetDragged === null
    || Math.abs(lens.offsetDragged - (lens.offsetFrom + 30)) > 0.5) {
    found.push(`AC2: the off-centre press drag left the lens at ${lens.offsetDragged}, not the ${lens.offsetFrom} centre carried by exactly the 30 pixel drag, the press offset dropped`);
  }
  if (!lens.resized.radius || Math.abs(lens.resized.radius - 69) > 1) {
    found.push(`AC2: the outward rim drag from the 42 pixel disc left radius ${lens.resized.radius}, not 69 within a pixel`);
  }
  if (lens.factor.lens !== 2.5) found.push(`AC2: the select left the lens factor ${lens.factor.lens}, not 2.5`);
  if (lens.factor.refused !== null || !lens.factor.words.includes("1.7")) {
    found.push(`AC2: lensFactor(1.7) gave ${lens.factor.refused} with status ${lens.factor.words}, not a refusal naming 1.7`);
  }
  if (lens.removed.lens !== null || lens.removed.hidden !== true || lens.removed.pressed !== "false") {
    found.push(`AC2: one press on the placed lens left lens ${JSON.stringify(lens.removed.lens)} hidden ${lens.removed.hidden} pressed ${lens.removed.pressed}, not removed with the button unpressed`);
  }
  if (!lens.mprWords.includes("lens") || !lens.mprWords.includes("MPR")) {
    found.push(`AC14: the lens arming refusal does not name itself in an MPR mode: ${lens.mprWords}`);
  }
  // F-283 AC14 on F-203's MPR cell, the row above. The rotate half reads
  // the AC1 hand computation, the refusal halves read the page's own
  // sentences and the silence of the request and worker counters.
  const mpr = rows.mprControls;
  if (!mpr.rotated.active) {
    found.push("AC14: the planar rotate tool did not stay chosen on the MPR cell");
  }
  if (mpr.rotated.rotation !== 330) {
    found.push(`AC14: the rotate drag on the MPR cell left rotation ${mpr.rotated.rotation}, not 330, the AC1 sweep hand computation`);
  }
  if (mpr.rotated.b === null || Math.abs(mpr.rotated.b + 0.5) > 1e-6) {
    found.push(`AC14: the plane's stage transform at 330 degrees reads ${mpr.rotated.stage}, not a 30 degree counter-clockwise turn of the drawn plane`);
  }
  if (mpr.wheeled.rotation !== 350) {
    found.push(`AC14: two wheel bursts on the MPR cell left rotation ${mpr.wheeled.rotation}, not 350 with 10 degrees a burst`);
  }
  if (mpr.wheeled.index !== mpr.indexBefore) {
    found.push(`AC14: the wheel moved the plane's still index from ${mpr.indexBefore} to ${mpr.wheeled.index}, not none while the rotate tool turns it`);
  }
  const refusals = mpr.refusals;
  if (refusals.lensWords !== "The lens is not available in an MPR mode, because the volume worker draws the cell's plane.") {
    found.push(`AC14: the lens refusal reads "${refusals.lensWords}", not the named sentence`);
  }
  if (refusals.lensState.armed || refusals.lensState.pressed === "true") {
    found.push(`AC14: the lens refusal left the arming held (armed ${refusals.lensState.armed}, pressed ${refusals.lensState.pressed})`);
  }
  if (refusals.sliceWords !== "Slice intersection is not available in an MPR mode, because the volume worker draws the cell's plane.") {
    found.push(`AC14: the slice intersection refusal reads "${refusals.sliceWords}", not the named sentence`);
  }
  if (refusals.sliceState.held || refusals.sliceState.pressed === "true") {
    found.push(`AC14: the slice intersection refusal left the toggle held (${JSON.stringify(refusals.sliceState)})`);
  }
  if (refusals.gridWords !== "The overlay grid is not available in an MPR mode, because the volume worker draws the cell's plane.") {
    found.push(`AC14: the overlay grid refusal reads "${refusals.gridWords}", not the named sentence`);
  }
  if (refusals.gridState.held || refusals.gridState.pressed === "true") {
    found.push(`AC14: the overlay grid refusal left the toggle held (${JSON.stringify(refusals.gridState)})`);
  }
  for (const [name, after] of [["the lens", refusals.afterLens], ["slice intersection", refusals.afterSlice], ["the overlay grid", refusals.afterGrid]]) {
    if (after.requests !== refusals.requestsBefore) {
      found.push(`AC14: ${name}'s refusal moved the link request count from ${refusals.requestsBefore} to ${after.requests}, not none sent`);
    }
    if (after.workers !== refusals.workersBefore) {
      found.push(`AC14: ${name}'s refusal moved the volume worker's out count from ${refusals.workersBefore} to ${after.workers}, not silent`);
    }
  }
  // F-283 review pass 1, S2. The refusal fixture holds a stack cell beside
  // the MPR cell, so an accepted toggle would send a request body and the
  // count assertions above can go red under a deleted refusal.
  if (mpr.stackSource.mpr !== null || !mpr.stackSource.series) {
    found.push(`AC14: the refusal fixture's second cell did not return to a stack series beside the MPR cell (mpr ${JSON.stringify(mpr.stackSource.mpr)}, series ${mpr.stackSource.series})`);
  }
  // F-283 review pass 1, D3. The wheel's gate reads the volume plane on an
  // MPR cell, never the stack image the cell left, whose index the named
  // plane's still index can sit past.
  if (mpr.sagittal.before !== 24) {
    found.push(`D3: the preset's sagittal cell started at still index ${mpr.sagittal.before}, not 24, the centre of its own 48 column axis over the 20 slice fixture`);
  }
  if (mpr.sagittal.wheeled.rotation !== 20) {
    found.push(`D3: two wheel bursts with the rotate tool on the sagittal cell left rotation ${mpr.sagittal.wheeled.rotation}, not 20 with 10 degrees a burst`);
  }
  if (mpr.sagittal.wheeled.index !== 24) {
    found.push(`D3: the rotate tool's wheel moved the sagittal cell's still index from ${mpr.sagittal.before} to ${mpr.sagittal.wheeled.index}, not none while it turns the plane`);
  }
  if (mpr.sagittal.scrolled.index !== 25) {
    found.push(`D3: one scroll-tool wheel burst on the sagittal cell left the still index ${mpr.sagittal.scrolled.index}, not 25, the plane's own axis moved`);
  }
  if (mpr.sagittal.scrolled.rotation !== 20) {
    found.push(`D3: the scroll tool's wheel turned the sagittal plane from 20 to ${mpr.sagittal.scrolled.rotation}, not the turn kept`);
  }
  // F-283 review pass 1, D1. The turned plane's pointer readout names the
  // drawn pixel, through the same rotate step clientToImage inverts, and a
  // turn clears a standing readout.
  const turn = rows.mprTurnRows;
  if (turn.standing.hidden) {
    found.push("D1: the readout did not stand over the unturned plane before the turn");
  }
  if (!turn.clearedOnTurn) {
    found.push("D1: a wheel turn did not clear the standing readout over the MPR cell");
  }
  if (!turn.read90.startsWith("C 1  R 32")) {
    found.push(`D1: the readout 3 px inside the drawn picture's top-left corner at 90 degrees reads "${turn.read90}", not "C 1  R 32", the hand computation from the clockwise turn and the 48 by 32 grid`);
  }
  if (!turn.value90.includes("200  (")) {
    found.push(`D1: the probe at the 90 degree corner reads "${turn.value90}", not the fixture's 10 * 0 + 20 * 10 = 200 with its patient point, PS3.3 C.7.6.2.1-1 and C.11.2`);
  }
  if (!turn.read180.startsWith("C 48  R 32")) {
    found.push(`D1: the readout 3 px inside the drawn picture's top-left corner at 180 degrees reads "${turn.read180}", not "C 48  R 32", the hand computation from the half turn and the 48 by 32 grid`);
  }
  if (!turn.value180.includes("670  (")) {
    found.push(`D1: the probe at the 180 degree corner reads "${turn.value180}", not the fixture's 10 * 47 + 20 * 10 = 670 with its patient point, PS3.3 C.7.6.2.1-1 and C.11.2`);
  }
  if (turn.wrap0 !== "none") {
    found.push(`D1: the wrap transform after the return to 0 degrees reads "${turn.wrap0}", not "none"`);
  }
  // F-283 review pass 1, D2. The letters hide while the plane is turned
  // and return at 0, the stack route's own rule for a turned picture.
  if (turn.edges90.some((edge) => !edge.hidden) || turn.edges180.some((edge) => !edge.hidden)) {
    found.push(`D2: the orientation letters stay drawn on the turned MPR plane (at 90 ${JSON.stringify(turn.edges90)}, at 180 ${JSON.stringify(turn.edges180)}), not hidden as the stack route hides its corner letters`);
  }
  if (turn.edges0.some((edge) => edge.hidden || edge.words === "")) {
    found.push(`D2: the orientation letters did not return at 0 degrees: ${JSON.stringify(turn.edges0)}`);
  }
  if (JSON.stringify(turn.edges0.map((edge) => edge.words)) !== JSON.stringify(turn.letters)) {
    found.push(`D2: the letters at 0 degrees read ${JSON.stringify(turn.edges0.map((edge) => edge.words))}, not the facts reply's own ${JSON.stringify(turn.letters)}`);
  }
  // F-283 review pass 1, S1. Entering an MPR mode starts the plane
  // unturned and leaving it restores the stack view's own rotation.
  const carry = rows.mprTurnCarry;
  if (carry.stack.rotation !== 90 || carry.stack.stage !== "rotate(90deg) scale(1, 1)") {
    found.push(`S1: the stack cell's Rotate 90 left rotation ${carry.stack.rotation} with stage "${carry.stack.stage}", not the turned stack view`);
  }
  if (carry.entered.rotation !== 0 || carry.entered.wrap !== "none") {
    found.push(`S1: entering the MPR mode kept the stack's turn (rotation ${carry.entered.rotation}, wrap "${carry.entered.wrap}"), not an unturned plane`);
  }
  if (carry.left.rotation !== 90 || carry.left.stage !== "rotate(90deg) scale(1, 1)") {
    found.push(`S1: leaving the MPR mode did not restore the stack's own rotation (rotation ${carry.left.rotation}, stage "${carry.left.stage}")`);
  }
  // F-283 review pass 2, D1. A quarter turn of a non-square plane is
  // fitted through the turned extents, the stack route's own fit, so the
  // whole turned plane stays inside its cell. The only slack the hand
  // computation allows is the half pixel the floor centring can leave at
  // each edge, bounded here at one pixel.
  for (const [name, fit] of [["sagittal", rows.mprTurnFit.fits.sagittal], ["coronal", rows.mprTurnFit.fits.coronal]]) {
    if (fit.rotation !== 90) {
      found.push(`D1: the preset's ${name} cell's wheel left rotation ${fit.rotation}, not 90 degrees`);
    }
    if (fit.turned.left < fit.cell.left - 1 || fit.turned.top < fit.cell.top - 1
      || fit.turned.right > fit.cell.right + 1 || fit.turned.bottom > fit.cell.bottom + 1) {
      found.push(`D1: the ${name} plane turned 90 degrees spans (${fit.turned.left}, ${fit.turned.top}) to (${fit.turned.right}, ${fit.turned.bottom}) beside its cell (${fit.cell.left}, ${fit.cell.top}) to (${fit.cell.right}, ${fit.cell.bottom}), not whole inside it, the fit through the turned extents`);
    }
  }
  // F-283 review pass 2, S1. A plane change inside an MPR mode starts the
  // new plane unturned, the way entering one does.
  if (rows.mprTurnFit.turnedAxial.rotation !== 30 || rows.mprTurnFit.turnedAxial.wrap !== "rotate(30deg)") {
    found.push(`S1: the axial plane's wheel left rotation ${rows.mprTurnFit.turnedAxial.rotation} with wrap "${rows.mprTurnFit.turnedAxial.wrap}", not the 30 degree turn the row turns to`);
  }
  if (rows.mprTurnFit.changed.mode !== "sagittal") {
    found.push(`S1: the Plane control's Sagittal choice left mode ${JSON.stringify(rows.mprTurnFit.changed.mode)}, not the sagittal plane`);
  }
  if (rows.mprTurnFit.changed.rotation !== 0 || rows.mprTurnFit.changed.wrap !== "none") {
    found.push(`S1: choosing Sagittal after a 30 degree axial turn left rotation ${rows.mprTurnFit.changed.rotation} with wrap "${rows.mprTurnFit.changed.wrap}", not the new plane started unturned`);
  }
  // F-283 slice B, AC16.
  const tile = rows.lensTileHide;
  if (!tile.before.lens || tile.before.hidden !== false) {
    found.push(`AC16: the lens did not place before tile mode (${JSON.stringify(tile.before)})`);
  }
  if (tile.hidden.lens !== null || tile.hidden.nodeHidden !== true || !tile.hidden.words.includes("The placed lens is removed in tile mode")) {
    found.push(`AC16: entering tile mode left lens ${JSON.stringify(tile.hidden.lens)} node hidden ${tile.hidden.nodeHidden} with status ${tile.hidden.words}`);
  }
  if (!tile.refused.includes("The lens is not available in tile mode")) {
    found.push(`AC16: the lens press in tile mode does not refuse by name: ${tile.refused}`);
  }
  if (!tile.replaced.lens) found.push("AC16: the lens did not place again outside tile mode");
  if (tile.hiddenAgain.lens !== null || tile.hiddenAgain.nodeHidden !== true || !tile.hiddenAgain.words.includes("The placed lens is removed in tile mode")) {
    found.push(`AC16: the second tile entry left lens ${JSON.stringify(tile.hiddenAgain.lens)} node hidden ${tile.hiddenAgain.nodeHidden} with status ${tile.hiddenAgain.words}`);
  }
  // F-283 slice B, approach step 4: the new controls refuse on a remote-owned cell.
  if (!rows.remoteRefusals.lensWords.includes("lens") || !rows.remoteRefusals.lensWords.includes("remote")) {
    found.push(`AC2: the lens refusal does not name itself on #remote-state: ${rows.remoteRefusals.lensWords}`);
  }
  if (!rows.remoteRefusals.rotateWords.includes("rotate-planar") || !rows.remoteRefusals.rotateWords.includes("remote")) {
    found.push(`AC1: the planar rotate refusal does not name itself on #remote-state: ${rows.remoteRefusals.rotateWords}`);
  }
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

async function folderLens() {
  const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  const boundBinary = process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY;
  if (runId) assert(boundBinary, "named Folder Lens needs the frozen release viewer");
  const binary = runId ? boundBinary : await ensureViewerBinary("release", true);
  const { folderFixture, folderLensControl, folderLensReceipt, nativeFolderLensPreviews, observeFolderLens,
    verifyFolderLens } = await import("./folder-lens-case-receipts.mjs");
  const { observeImagesControl } = await import("./rendered-workflows.mjs");
  const { chromium } = await loadPlaywright();
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f283-folder-lens-"));
  let viewer, browser;
  try {
    writeFileSync(join(folder, folderFixture), volumeSlice(0));
    viewer = await startViewer(binary);
    const receipt = runId && await folderLensReceipt({ runId, binary, viewerUrl: viewer.url,
      assets: JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) });
    browser = await chromium.launch({ headless: true });
    const page = await newRemoteObservationPage(browser, { viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 2 });
    const responses = [];
    page.on("response", response => {
      const address = new URL(response.url());
      if (address.origin === new URL(viewer.url).origin && address.pathname === "/preview") responses.push(response);
    });
    await page.goto(viewer.url);
    const folderControl = await observeImagesControl(page, viewer.url, page, "#source-folder");
    const [chooser] = await Promise.all([page.waitForEvent("filechooser"), page.locator("#source-folder").click()]);
    await chooser.setFiles(folder);
    await page.locator("#series-list button", { hasText: "#1" }).waitFor({ state: "visible" });
    await page.waitForFunction(() => Boolean(activeViewport().paintedImage), null, { timeout: 20000 });
    // The ordinary lens fixture uses unrotated scale 1 so source samples
    // have an independent analytic mapping. This only sets the view scale.
    await page.evaluate(() => {
      const vp = activeViewport();
      vp.zoomMode = "free";
      vp.scale = 1;
      layoutViewport(vp);
    });
    const ready = await observeFolderLens(page, "ready");
    await viewerAction(page.locator("#tool-length"), "click");
    await choosePicker(page, page.locator("#lens-factor"), "2");
    const control = await observeImagesControl(page, viewer.url, page, folderLensControl);
    await page.locator(folderLensControl).click();
    const armed = { pressed: await page.locator(folderLensControl).getAttribute("aria-pressed"),
      armed: await page.evaluate(() => activeViewport().lensArmed) };
    const at = await page.evaluate(() => imageToClient(activeViewport(), { x: 14.5, y: 16.5 }));
    await page.mouse.click(Math.round(at.x), Math.round(at.y));
    const placed = await observeFolderLens(page, "placed");
    await viewerAction(page.locator("#invert"), "click");
    const inverted = await observeFolderLens(page, "inverted", placed);
    await page.locator(folderLensControl).click();
    const removed = await observeFolderLens(page, "removed", inverted);
    const previews = await nativeFolderLensPreviews(responses, placed);
    const witness = { folderControl, control, ready, armed, placed, inverted, removed, previews };
    if (receipt) await receipt.finish(witness);
    else verifyFolderLens(witness);
  } finally {
    try { await browser?.close(); }
    finally {
      try { if (viewer) await stopByPid(viewer.pid); }
      finally { rmSync(folder, { recursive: true, force: true }); }
    }
  }
}

async function main() {
  if (process.argv.includes("--folder-lens")) {
    assert.deepEqual(process.argv.slice(2), ["--folder-lens"]);
    await folderLens();
    return;
  }
  const { chromium } = await loadPlaywright();
  const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  const boundBinary = process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY;
  const mpeg2Scrubber = process.env.OCELLI_F262_MPEG2_SCRUBBER;
  if (mpeg2Scrubber !== undefined) {
    assert.equal(mpeg2Scrubber, "1");
    assert(runId, "MPEG-2 named cases require the frozen view-tools/default run");
  }
  if (runId) {
    assert.deepEqual(process.argv.slice(2), []);
    assert(boundBinary, "named linked geometry needs the frozen release viewer");
  }
  const binary = runId ? boundBinary : await ensureViewerBinary("release", true);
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
  let receipt;
  const packets = [];
  try {
    if (runId) {
      const { createLinkedObserver } = await import("./linked-geometry-case-receipts.mjs");
      receipt = createLinkedObserver(runId, binary,
        JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")), localServer.url);
    }
    writeFolder(folder);
    // Each scenario runs on its own page, closed when its row is taken, so
    // a scenario's pending loads never compete with the next one's.
    const run = async (scenario, options) => {
      const page = await newRemoteObservationPage(browser, { viewport: { width: 1600, height: 1000 }, ...options });
      page.on("pageerror", (error) => console.error("page error", error.message));
      page.on("console", (message) => { if (message.type() === "error") console.error("console", message.text()); });
      try {
        return await scenario(page);
      } finally {
        await page.unrouteAll({ behavior: "wait" });
        await page.close();
      }
    };
    await run((page) => viewerTabs(page, localServer.url, folder));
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
    rows.cutGeometry = await run((page) => cutGeometry(page, localServer.url, geometryFolder, receipt));
    rmSync(geometryFolder, { recursive: true, force: true });
    console.log(`D1: cut ${rows.cutGeometry.cut.cutLines.at(-1)?.[1]?.join(" | ")}, grid ${rows.cutGeometry.grid.gridLines.at(-1)?.join(" | ")}`);
    const volumeFolder = mkdtempSync(join(tmpdir(), "ocelli-f283-volume-"));
    writeVolumeFolder(volumeFolder);
    rows.mprControls = await run((page) => mprControls(page, localServer.url, volumeFolder));
    console.log(`AC14: rotate ${rows.mprControls.rotated.rotation} stage ${rows.mprControls.rotated.stage}, wheel ${rows.mprControls.wheeled.rotation}, sagittal wheel ${rows.mprControls.sagittal.wheeled.rotation} scroll ${rows.mprControls.sagittal.scrolled.index}, lens "${rows.mprControls.refusals.lensWords}", slice "${rows.mprControls.refusals.sliceWords}", grid "${rows.mprControls.refusals.gridWords}"`);
    rows.mprTurnRows = await run((page) => mprTurnRows(page, localServer.url, volumeFolder));
    console.log(`D1 and D2: standing hidden ${rows.mprTurnRows.standing.hidden}, cleared on turn ${rows.mprTurnRows.clearedOnTurn}, at 90 "${rows.mprTurnRows.read90}" probe ${rows.mprTurnRows.value90}, at 180 "${rows.mprTurnRows.read180}" probe ${rows.mprTurnRows.value180}, letters at 0 ${JSON.stringify(rows.mprTurnRows.edges0.map((edge) => edge.words))} against facts ${JSON.stringify(rows.mprTurnRows.letters)}`);
    rows.mprTurnCarry = await run((page) => mprTurnCarry(page, localServer.url, volumeFolder));
    rows.mprTurnFit = await run((page) => mprTurnFitRows(page, localServer.url, volumeFolder));
    console.log(`D1 and S1 pass 2: axial turned ${rows.mprTurnFit.turnedAxial.rotation} "${rows.mprTurnFit.turnedAxial.wrap}", after Sagittal rotation ${rows.mprTurnFit.changed.rotation} wrap "${rows.mprTurnFit.changed.wrap}", sagittal turned box (${rows.mprTurnFit.fits.sagittal.turned.left}, ${rows.mprTurnFit.fits.sagittal.turned.top}) to (${rows.mprTurnFit.fits.sagittal.turned.right}, ${rows.mprTurnFit.fits.sagittal.turned.bottom}) in cell (${rows.mprTurnFit.fits.sagittal.cell.left}, ${rows.mprTurnFit.fits.sagittal.cell.top}) to (${rows.mprTurnFit.fits.sagittal.cell.right}, ${rows.mprTurnFit.fits.sagittal.cell.bottom}), coronal turned box (${rows.mprTurnFit.fits.coronal.turned.left}, ${rows.mprTurnFit.fits.coronal.turned.top}) to (${rows.mprTurnFit.fits.coronal.turned.right}, ${rows.mprTurnFit.fits.coronal.turned.bottom}) in cell (${rows.mprTurnFit.fits.coronal.cell.left}, ${rows.mprTurnFit.fits.coronal.cell.top}) to (${rows.mprTurnFit.fits.coronal.cell.right}, ${rows.mprTurnFit.fits.coronal.cell.bottom})`);
    rmSync(volumeFolder, { recursive: true, force: true });
    console.log(`S1: stack ${rows.mprTurnCarry.stack.rotation} "${rows.mprTurnCarry.stack.stage}", entered rotation ${rows.mprTurnCarry.entered.rotation} wrap "${rows.mprTurnCarry.entered.wrap}", left rotation ${rows.mprTurnCarry.left.rotation} "${rows.mprTurnCarry.left.stage}"`);
    rows.mprSourceAndClear = await run((page) => mprSourceAndClear(page, localServer.url, folder));
    console.log(`AC15: MPR cell 1 residency ${rows.mprSourceAndClear.mprState.residency}, cell 0 after the exclusion cut ${rows.mprSourceAndClear.excluded.cut} grid ${rows.mprSourceAndClear.excluded.grid}, note ${rows.mprSourceAndClear.excluded.note && !rows.mprSourceAndClear.excluded.note.hidden ? rows.mprSourceAndClear.excluded.note.words : "(hidden)"}, clearing "${rows.mprSourceAndClear.cleared.sentence}", state ${JSON.stringify(rows.mprSourceAndClear.cleared.state)}`);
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
    rows.planarRotate = await run((page) => planarRotate(page, localServer.url));
    console.log(`AC1: rotation ${rows.planarRotate.rotated.rotation}, stage ${rows.planarRotate.rotated.stage}, wheel ${rows.planarRotate.wheeled.rotation}, refused ${rows.planarRotate.refused.reason}, at 270 ${rows.planarRotate.at270.rotation}, reentered ${rows.planarRotate.reentered.mode} backing ${rows.planarRotate.reentered.backing}, direct 270 pixels equal ${rows.planarRotate.reenteredPixels.length === rows.planarRotate.directPixels.length && rows.planarRotate.reenteredPixels.every((byte, at) => byte === rows.planarRotate.directPixels[at])}`);
    rows.magRotated = await run((page) => magRotated(page, localServer.url));
    console.log(`AC2 lead ruling 1: the plain magnifier at 30 degrees hidden ${rows.magRotated.hidden}, lung read ${rows.magRotated.lung?.[0]}`);
    rows.lensFixture = await run((page) => lensFixture(page, localServer.url), { deviceScaleFactor: 2 });
    console.log(`AC2: lens ${JSON.stringify(rows.lensFixture.placed.lens)}, rows ${rows.lensFixture.rows.at24?.[0]}/${rows.lensFixture.rows.at25?.[0]}/${rows.lensFixture.rows.at26?.[0]}/${rows.lensFixture.rows.at52?.[0]}, rotated ${rows.lensFixture.rotatedRow.ring?.[0]}/${rows.lensFixture.rotatedRow.lung?.[0]}, vertical ${rows.lensFixture.verticalRow?.[0]}, inverted ${rows.lensFixture.inverted.lens}/${rows.lensFixture.inverted.picture}, moved ${rows.lensFixture.replaced.x}, dragged ${rows.lensFixture.dragged}, offset drag ${rows.lensFixture.offsetDragged}, radius ${rows.lensFixture.resized.radius}, factor ${rows.lensFixture.factor.lens}, removed ${rows.lensFixture.removed.lens === null}`);
    rows.lensTileHide = await run((page) => lensTileHide(page, localServer.url));
    console.log(`AC16: placed ${rows.lensTileHide.before.lens}, hidden ${rows.lensTileHide.hidden.nodeHidden} with ${rows.lensTileHide.hidden.words}, refused ${rows.lensTileHide.refused}, again ${rows.lensTileHide.hiddenAgain.nodeHidden}`);
    // AC2's linear clause, the D3 ruling after F-246's slice C review pass
    // 1, now the live case the old trip wire waited for. F-246's selector
    // exists, so the lens's linear-unavailable sentence is driven: the
    // arming press refuses by name in a Linear cell, a placed lens hides
    // with that sentence on the switch to Linear and shows again on
    // Nearest, and its disc is never redrawn from the target raster the
    // Linear reply puts in the cell's grey.
    rows.lensLinear = await run((page) => lensLinear(page, localServer.url));
    console.log(`AC2 lead ruling, the lens under Linear: armed refused with "${rows.lensLinear.armedWords}", placed ${rows.lensLinear.placed}, hidden under Linear ${rows.lensLinear.hiddenUnderLinear} with "${rows.lensLinear.linearWords}", disc bytes unchanged ${rows.lensLinear.discUnchanged}, shown again on Nearest ${rows.lensLinear.shownAgain}, race refused ${rows.lensLinear.raceRefused} with the misread disc byte ${rows.lensLinear.raceDisc}, shown again at ${rows.lensLinear.raceShownAgain}, sentence cleared ${rows.lensLinear.raceWordsCleared}`);
    if (!rows.lensLinear.armedRefused || !rows.lensLinear.placed
      || !rows.lensLinear.hiddenUnderLinear || !rows.lensLinear.discUnchanged
      || !rows.lensLinear.shownAgain || !rows.lensLinear.raceRefused
      || !rows.lensLinear.raceShownAgain || !rows.lensLinear.raceWordsCleared) {
      console.error("AC2: the lens's linear-unavailable case does not hold");
      process.exitCode = 1;
    }
    // AC15 is a live row now: F-203's MPR mode is on this branch, and the
    // mprSourceAndClear row above drives a toggled stack cell beside a real
    // MPR cell and then through its own mode entry, with the exclusion
    // named in the toggled viewport and the clearing sentence on the
    // status line. S3, review pass 1: each sentence claims a pass, so it
    // prints only when its own rows held, never beside a red row.
    const acFindings = problems(rows);
    if (!acFindings.some((line) => line.startsWith("AC15:"))) {
      console.log(`AC15: the exclusion and the clearing hold on real F-203 MPR cells, the cut from the MPR cell gone with the reason named in the toggled viewport, both toggles cleared by the named sentence and no line drawn in either MPR cell`);
    }
    // AC14 is a live row now: F-203's MPR mode is on this branch, and the
    // mprControls row above drives the planar rotate, the lens and the two
    // link toggles on a real MPR cell, with the AC1 hand computation and
    // the page's own refusal sentences. N2, review pass 2: the summary
    // claims the whole AC14 surface, so every prefix the AC14 rows report
    // under holds the line back, never the AC14 prefix alone.
    const ac14Prefixes = ["AC14:", "D1:", "D2:", "D3:", "S1:"];
    if (!acFindings.some((line) => ac14Prefixes.some((prefix) => line.startsWith(prefix)))) {
      console.log(`AC14: the view controls hold on an F-203 MPR cell, rotate ${rows.mprControls.rotated.rotation} through the stage transform, the lens and the two toggles refusing by name with no request and no worker message sent`);
    }
    if (receipt && acFindings.length === 0 && !process.exitCode) {
      await receipt.finish(packet => packets.push(packet));
      const rotationFolder = mkdtempSync(join(tmpdir(), "ocelli-f283-folder-rotate-"));
      try {
        writeVolumeFolder(rotationFolder);
        const rotation = await createFolderRotationReceipt({ runId, binary, viewerUrl: localServer.url,
          assets: JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) });
        await run(page => planarRotate(page, localServer.url, rotationFolder, rotation, packets), { deviceScaleFactor: 1 });
      } finally {
        rmSync(rotationFolder, { recursive: true, force: true });
      }
      if (mpeg2Scrubber) {
        const { observeMpeg2Scrubbers } = await import("./mpeg2-scrubber-case-receipts.mjs");
        await observeMpeg2Scrubbers({ runId, binary, url: localServer.url, run,
          assets: JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")),
          mpeg2Assets: JSON.parse(readFileSync(process.env.OCELLI_F262_MPEG2_ASSETS, "utf8")),
          fixtureRoot: process.env.OCELLI_F262_MPEG2_FIXTURES, fixtureAuthority: {
            mode: process.env.OCELLI_F262_MPEG2_FIXTURE_AUTHORITY,
            profile: process.env.OCELLI_F262_MPEG2_FIXTURE_PROFILE,
            sha256: process.env.OCELLI_F262_MPEG2_FIXTURE_AUTHORITY_SHA256,
            manifestPath: process.env.OCELLI_F262_MPEG2_FIXTURE_MANIFEST,
          } }, packet => packets.push(packet));
      }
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
  for (const packet of packets) console.log(packet);
  console.log("view tools: slice intersection, the overlay grid, the shared hide paths, the refusals, planar rotate and the lens hold");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
