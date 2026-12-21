// F-213 AC13 and lead amendment 2. The window rows on the number keys, the
// file window index in the cache key, and the region window.
//
//   CT     three 32 by 32 slices, slope 1, intercept -1024. Columns 0 to 15
//          store HU -800 and columns 16 to 31 store HU 40. Slices 1 and 2
//          store Window Center `40\-600`, Window Width `400\1500` and
//          Window Center & Width Explanation `WINDOW1\WINDOW2`. Slice 3
//          stores one window, 40 and 400, explained `ONLY`.
//   MR     one slice storing one window, 500 and 1000, with no explanation.
//
// PS3.3 C.11.2.1.2.1 LINEAR, `c' = c - 0.5`, `w' = w - 1`, then
// `y = ((x - c') / w' + 0.5) * 255` inside the window, and `display_index`
// addresses the largest n with `n <= y + 0.5`. At HU 40 and HU -800:
//
//   soft tissue and WINDOW1, 40 and 400   128 and 0
//   lung and WINDOW2, -600 and 1500       236 and 94
//   bone, 300 and 1500                    83 and 0
//
// On the CT, keys 1, 2 and 3 are the presets and 4 and 5 the file windows.
// Key 5 after key 4 must draw lung grey under WINDOW2. A cache key without
// the file window index would hand back key 4's grey. Two arrow presses
// from WINDOW2 reach slice 3, whose list is shorter, and it shows ONLY with
// no fault. On the MR, key 1 is its one file window and key 2 does nothing.
// A region drag over columns 8 to 24 spans HU -800 to 40, so
// `windowRegion` gives centre -380 and width 840. When the library build is
// not served the drag must say so instead.
//
// Review pass 1, D1 and D2. An enhanced CT of two frames carries a Frame VOI
// LUT item per frame. Frame 0 stores `40\-600` and `400\1500` explained
// `F0A\F0B`, frame 1 stores 300 and 1500 explained `F1ONLY`. Key 5 on frame
// 0 is F0B, grey 236 and 94. One ArrowDown reaches frame 1, whose own list
// holds one window, so it must show F1ONLY at bone, grey 83 and 0, and no
// fault at any sampled moment on the way. A request that sent index 1 for
// frame 1 before its list was known is the window error, which shows as a
// fault. By then the prefetch holds both frames and the process has dropped
// the posted bytes, so the frame's list must come from `/inspect` by id
// with no `POST /file`.
//
// Review pass 3, D2. A three-frame enhanced CT whose frame 0 has no Frame
// VOI LUT, so it takes the top-level `40\-600`, `400\1500`, `TOPA\TOPB`,
// while frames 1 and 2 carry 300 and 1500 explained `F1ONLY`. Key 5 on frame
// 0 is TOPB, grey 236 and 94. ArrowDown must name F1ONLY at grey 83 and 0,
// never TOPB beside frame 1's own window and never a fault.
//
// Review pass 2, D2. In Four images every tile follows the single view's
// rule. A four-frame enhanced CT stores `40\-600` and `400\1500` in every
// frame, explained `Ak\Bk` for frame k. Key 5 then Shift G must draw all
// four tiles at lung, grey 236 and 94, each labelled with its own frame's
// B name, once each frame's list is known.
//
// F-214 review pass 1, D1 and D4. The mouse profile control. A choice made
// on the control and then W must pick the W/L tool and keep the chosen
// profile and its stored key. A tool key pressed while the control has the
// focus belongs to the control, so P must not pick Pan there, and no option
// starts with P. After a reload on Window on left the active tool button
// must be W/L before any folder is opened.
//
// Review pass 2, S1. A choice after a key on the control is a keyboard
// choice and keeps the focus there. A key, then a press on the control, then
// a choice is a pointer choice, so the control is blurred and W picks W/L
// with the profile and its stored key kept.
//
// The files are written by this script into a temporary folder, carry no
// patient attributes, and are removed afterwards. It starts the viewer with
// OCELLI_PORT=0, reads the URL it prints and stops it by its PID, through
// tools/bench's pinned Playwright. `bin/ocelli.sh gate viewer-browser` runs
// it after forget.mjs.

// Browser globals inside page.evaluate callbacks.
/* global requestAnimationFrame, dragWindow */

import assert from "node:assert/strict";
import { chooseFilterControl, observeFilter } from "./filter-case-receipts.mjs";
import { viewerAction } from "./viewer-tool.mjs";
import { choosePicker } from "./select-picker.mjs";
import { Buffer } from "node:buffer";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { captureLocalPreview, captureLocalWindowFrame, createLocalWindowObserver, localPreviewRequest } from "./local-window-case-receipts.mjs";

export const LIBRARY_MISSING = "The region window needs the library build. Run npm run build -w @ocelli/core in the repository, then start the viewer again.";

/** What each step must show: the corner word, and the grey at HU 40 and HU -800. */
export const EXPECTED = [
  { name: "key 1 on the CT", word: "Soft tissue", soft: 128, lung: 0 },
  { name: "key 2 on the CT", word: "Lung", soft: 236, lung: 94 },
  { name: "key 3 on the CT", word: "Bone", soft: 83, lung: 0 },
  { name: "key 4 on the CT", word: "WINDOW1", soft: 128, lung: 0 },
  { name: "key 5 on the CT", word: "WINDOW2", soft: 236, lung: 94 },
  { name: "two slices on, a list of one", word: "ONLY", soft: 128, lung: 0 },
  { name: "key 1 on the MR", word: "Window 1" },
  { name: "key 2 on the MR", word: "Window 1" },
];

/**
 * `seen` is `{ before, after, faults, posts }`: the corner line and greys
 * after key 5 and after one ArrowDown, the faults sampled between them, and
 * the `POST /file` requests made after the first image was drawn.
 */
/** The two multiframe files: frame 0's first and chosen names, frame 1's. */
export const MULTIFRAME = { name: "per-frame multiframe", first: "F0A", chosen: "F0B", next: "F1ONLY", frames: 2 };
export const LATE = { name: "late per-frame multiframe", first: "TOPA", chosen: "TOPB", next: "F1ONLY", frames: 3 };

export function multiframeProblems(seen, want = MULTIFRAME) {
  const problems = [];
  if (!seen || !seen.before || !seen.after) {
    problems.push(`the ${want.name} case was not observed`);
    return problems;
  }
  if (!seen.before.line.endsWith("  " + want.chosen) || seen.before.soft !== 236 || seen.before.lung !== 94) {
    problems.push(`${want.name}: key 5 on frame 0 showed ${JSON.stringify(seen.before.line)}, grey ${seen.before.soft} and ${seen.before.lung}, wanted ${want.chosen} with 236 and 94`);
  }
  if (!seen.after.line.endsWith("  " + want.next) || seen.after.soft !== 83 || seen.after.lung !== 0) {
    problems.push(`${want.name}: frame 1 showed ${JSON.stringify(seen.after.line)}, grey ${seen.after.soft} and ${seen.after.lung}, wanted ${want.next} with 83 and 0`);
  }
  if (seen.faults.length) {
    problems.push(`${want.name}: frame 1 showed the fault ${JSON.stringify(seen.faults[0])} before its own window list arrived`);
  }
  if (seen.posts !== 0) {
    problems.push(`${want.name}: one ArrowDown on a fully held multiframe posted the file ${seen.posts} times`);
  }
  return problems;
}

/** `tiles` is one `{ label, soft, lung }` per tile of the four-frame file. */
export function tileProblems(tiles) {
  const problems = [];
  if (!Array.isArray(tiles) || tiles.length !== 4) {
    problems.push("the four tiles were not observed");
    return problems;
  }
  tiles.forEach((tile, k) => {
    if (!String(tile.label).endsWith("  B" + k) || tile.soft !== 236 || tile.lung !== 94) {
      problems.push(`tile ${k + 1} showed ${JSON.stringify(tile.label)}, grey ${tile.soft} and ${tile.lung}, wanted B${k} with 236 and 94`);
    }
  });
  return problems;
}

/**
 * Review pass 4, S2. `tiles` is the four tiles read while every `/inspect`
 * is held back. Tile 1 is frame 0, whose list the scan gave, so it is B0 at
 * lung, grey 236 and 94. Tiles 2 to 4 are drawn at their frame's first
 * usable window, centre 40 width 400, which gives HU 40 grey 128 and HU -800
 * grey 0, and their labels must give those numbers.
 */
export function interimProblems(tiles) {
  const problems = [];
  if (!Array.isArray(tiles) || tiles.length !== 4) {
    problems.push("the interim tiles were not observed");
    return problems;
  }
  tiles.forEach((tile, k) => {
    const want = k === 0
      ? { tail: "  B0", soft: 236, lung: 94 }
      : { tail: "  WW 400  WL 40", soft: 128, lung: 0 };
    if (!String(tile.label).endsWith(want.tail) || tile.soft !== want.soft || tile.lung !== want.lung) {
      problems.push(`while its list was on its way tile ${k + 1} showed ${JSON.stringify(tile.label)}, grey ${tile.soft} and ${tile.lung}, wanted ${want.tail.trim()} with ${want.soft} and ${want.lung}`);
    }
  });
  return problems;
}

/**
 * `seen` is `{ steps, mrRows, region }`. Each step is `{ name, corner, soft,
 * lung, fault }`. `region` is `{ served, corner, sentence }`.
 */
export function windowProblems(seen) {
  const problems = [];
  if (!seen || !Array.isArray(seen.steps) || seen.steps.length !== EXPECTED.length) {
    problems.push("the window steps were not all observed");
    return problems;
  }
  EXPECTED.forEach((want, at) => {
    const got = seen.steps[at];
    if (got.fault) {
      problems.push(`${want.name}: the cell shows the fault ${got.fault}`);
      return;
    }
    if (!String(got.corner || "").split("\n")[0].endsWith("  " + want.word)) {
      problems.push(`${want.name}: the corner reads ${JSON.stringify(got.corner)}, not the word ${want.word}`);
    }
    if (want.soft !== undefined && (got.soft !== want.soft || got.lung !== want.lung)) {
      problems.push(`${want.name}: grey ${got.soft} and ${got.lung}, wanted ${want.soft} and ${want.lung}`);
    }
  });
  if (seen.mrRows !== 1) {
    problems.push(`the MR lists ${seen.mrRows} window rows, wanted its one file window and no preset`);
  }
  const region = seen.region;
  if (!region) {
    problems.push("the region window was not observed");
  } else if (region.served) {
    if (!String(region.corner || "").startsWith("WW 840  WL -380  region")) {
      problems.push(`the region window reads ${JSON.stringify(region.corner)}, wanted WW 840 WL -380 region`);
    }
  } else if (region.sentence !== LIBRARY_MISSING) {
    problems.push(`with no library build the region window said ${JSON.stringify(region.sentence)}`);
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

/** One 32 by 32 mono16 slice, explicit VR little endian, no patient attributes. */
function slice({ sop, series, number, instance, modality, centers, widths, explanation, photo = "MONOCHROME2", samples = 1 }) {
  const sopClass = "1.2.840.10008.5.1.4.1.1.2";
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(sopClass)),
    shortEl(0x0002, 0x0003, "UI", uid(sop)),
    shortEl(0x0002, 0x0010, "UI", uid("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.213")),
  ]);
  // Stored = HU + 1024: 224 is HU -800 and 1064 is HU 40.
  const pixels = Buffer.alloc(32 * 32 * 2);
  for (let at = 0; at < 32 * 32; at += 1) pixels.writeUInt16LE(at % 32 < 16 ? 224 : 1064, at * 2);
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
    shortEl(0x0028, 0x0002, "US", u16(samples)),
    shortEl(0x0028, 0x0004, "CS", text(photo)),
    shortEl(0x0028, 0x0010, "US", u16(32)),
    shortEl(0x0028, 0x0011, "US", u16(32)),
    shortEl(0x0028, 0x0100, "US", u16(16)),
    shortEl(0x0028, 0x0101, "US", u16(16)),
    shortEl(0x0028, 0x0102, "US", u16(15)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
    // F-280 AC9 and AC11. No window elements at all makes the slice
    // auto-eligible: monochrome, with no window and no VOI LUT Sequence.
    ...(centers == null ? [] : [
      shortEl(0x0028, 0x1050, "DS", text(centers)),
      shortEl(0x0028, 0x1051, "DS", text(widths)),
    ]),
    shortEl(0x0028, 0x1052, "DS", text("-1024")),
    shortEl(0x0028, 0x1053, "DS", text("1")),
    ...(explanation ? [shortEl(0x0028, 0x1055, "LO", text(explanation))] : []),
    longEl(0x7fe0, 0x0010, "OW", pixels),
  ]);
}

// Exported for the auto suite's frame-list tile control (F-280 AC11).
export function item(content) {
  return Buffer.concat([u16(0xfffe), u16(0xe000), u32(content.length), content]);
}

/**
 * One enhanced CT of 32 by 32 frames. A `null` frame has an empty per-frame
 * item, so it falls back to `top`, the top-level window when one is given.
 * Exported for the preferences suite's held-inspect tile case. `series`,
 * `number` and `instance` default to the original file's identity, so the
 * existing callers are unchanged, and the frame-list control writes the
 * multiframe into another series as instance 2 (F-280 AC11).
 */
export function enhanced(frames, top, series = "2.25.21303", number = "3", instance = "1") {
  const sopClass = "1.2.840.10008.5.1.4.1.1.2.1";
  const sop = "2.25.213030";
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(sopClass)),
    shortEl(0x0002, 0x0003, "UI", uid(sop)),
    shortEl(0x0002, 0x0010, "UI", uid("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.213")),
  ]);
  const one = Buffer.alloc(32 * 32 * 2);
  for (let at = 0; at < 32 * 32; at += 1) one.writeUInt16LE(at % 32 < 16 ? 224 : 1064, at * 2);
  const shared = item(longEl(0x0028, 0x9145, "SQ", item(Buffer.concat([
    shortEl(0x0028, 0x1052, "DS", text("-1024")),
    shortEl(0x0028, 0x1053, "DS", text("1")),
  ]))));
  const perFrame = Buffer.concat(frames.map((win) => (win == null ? item(Buffer.alloc(0)) : item(longEl(0x0028, 0x9132, "SQ", item(Buffer.concat([
    shortEl(0x0028, 0x1050, "DS", text(win.centers)),
    shortEl(0x0028, 0x1051, "DS", text(win.widths)),
    shortEl(0x0028, 0x1055, "LO", text(win.explanation)),
  ])))))));
  const topWindow = top ? [
    shortEl(0x0028, 0x1050, "DS", text(top.centers)),
    shortEl(0x0028, 0x1051, "DS", text(top.widths)),
    shortEl(0x0028, 0x1055, "LO", text(top.explanation)),
  ] : [];
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    shortEl(0x0008, 0x0016, "UI", uid(sopClass)),
    shortEl(0x0008, 0x0018, "UI", uid(sop)),
    shortEl(0x0008, 0x0060, "CS", text("CT")),
    shortEl(0x0020, 0x000e, "UI", uid(series)),
    shortEl(0x0020, 0x0011, "IS", text(number)),
    shortEl(0x0020, 0x0013, "IS", text(instance)),
    shortEl(0x0028, 0x0002, "US", u16(1)),
    shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2")),
    shortEl(0x0028, 0x0008, "IS", text(String(frames.length))),
    shortEl(0x0028, 0x0010, "US", u16(32)),
    shortEl(0x0028, 0x0011, "US", u16(32)),
    shortEl(0x0028, 0x0100, "US", u16(16)),
    shortEl(0x0028, 0x0101, "US", u16(16)),
    shortEl(0x0028, 0x0102, "US", u16(15)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
    ...topWindow,
    longEl(0x5200, 0x9229, "SQ", shared),
    longEl(0x5200, 0x9230, "SQ", perFrame),
    longEl(0x7fe0, 0x0010, "OW", Buffer.concat(frames.map(() => one))),
  ]);
}

// One 32 by 32 RGB interleaved 8-bit slice, explicit VR little endian, no
// patient attributes. Two column bands of constant colour, dark at columns
// 0 to 15 and bright at columns 16 to 31, so a region drag over both bands
// has a derivable extent and a drawn window has derivable greys.
function colourSlice({ sop, series, number, instance }) {
  const sopClass = "1.2.840.10008.5.1.4.1.1.7";
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(sopClass)),
    shortEl(0x0002, 0x0003, "UI", uid(sop)),
    shortEl(0x0002, 0x0010, "UI", uid("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.213")),
  ]);
  const pixels = Buffer.alloc(32 * 32 * 3);
  for (let at = 0; at < 32 * 32; at += 1) {
    const band = at % 32 < 16 ? [16, 16, 16] : [240, 240, 240];
    pixels[at * 3] = band[0];
    pixels[at * 3 + 1] = band[1];
    pixels[at * 3 + 2] = band[2];
  }
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    shortEl(0x0008, 0x0016, "UI", uid(sopClass)),
    shortEl(0x0008, 0x0018, "UI", uid(sop)),
    shortEl(0x0008, 0x0060, "CS", text("OT")),
    shortEl(0x0020, 0x000e, "UI", uid(series)),
    shortEl(0x0020, 0x0011, "IS", text(String(number))),
    shortEl(0x0020, 0x0013, "IS", text(String(instance))),
    shortEl(0x0028, 0x0002, "US", u16(3)),
    shortEl(0x0028, 0x0004, "CS", text("RGB")),
    shortEl(0x0028, 0x0006, "US", u16(0)),
    shortEl(0x0028, 0x0010, "US", u16(32)),
    shortEl(0x0028, 0x0011, "US", u16(32)),
    shortEl(0x0028, 0x0100, "US", u16(8)),
    shortEl(0x0028, 0x0101, "US", u16(8)),
    shortEl(0x0028, 0x0102, "US", u16(7)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
    longEl(0x7fe0, 0x0010, "OW", pixels),
  ]);
}

function writeTiles(folder) {
  const frames = [0, 1, 2, 3].map((k) => ({ centers: "40\\-600", widths: "400\\1500", explanation: `A${k}\\B${k}` }));
  writeFileSync(join(folder, "tiles.dcm"), enhanced(frames));
}

function readTiles(page) {
  return page.evaluate(() => Array.from(document.querySelectorAll(".cell.active .tiles .tile")).map((tile) => {
    const canvas = tile.querySelector("canvas");
    const label = tile.querySelector(".tile-label").textContent;
    if (!canvas || canvas.width !== 32) return { label, soft: null, lung: null };
    const context = canvas.getContext("2d");
    return { label, soft: context.getImageData(24, 16, 1, 1).data[0], lung: context.getImageData(8, 16, 1, 1).data[0] };
  }));
}

/** The four tile canvases with their width and greys, for the kind arms. */
function readKindTiles(page) {
  return page.evaluate(() => Array.from(document.querySelectorAll(".cell.active .tiles canvas")).map((node) => {
    const label = node.parentElement ? node.parentElement.querySelector(".tile-label").textContent : "";
    if (node.width !== 32) return { width: node.width, label, soft: null, lung: null };
    const context = node.getContext("2d");
    return { width: node.width, label, soft: context.getImageData(24, 16, 1, 1).data[0], lung: context.getImageData(8, 16, 1, 1).data[0] };
  }));
}

/** The tiles while every `/inspect` is held back for `delay` ms, then settled. */
export async function observeTiles(url, chromium, folder, delay = 0) {
  const browser = await chromium.launch({ headless: true });
  let inspectHold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    if (delay > 0) inspectHold = await holdRequests(page, { path: "/inspect", all: true }, delay);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("1 series."));
    await settleHeld(page, { word: "A0" });
    await page.keyboard.press("5");
    await settleHeld(page, { word: "B0" });
    await page.keyboard.press("Shift+G");
    let interim = null;
    if (delay > 0) {
      // Every tile is drawn before any held-back list is answered.
      await page.waitForFunction(() => {
        const canvases = Array.from(document.querySelectorAll(".cell.active .tiles canvas"));
        return canvases.length === 4 && canvases.every(node => node.width === 32);
      }, null, { timeout: Math.max(500, delay - 300) });
      interim = await readTiles(page);
    }
    await page.waitForFunction(() => {
      const labels = Array.from(document.querySelectorAll(".cell.active .tile-label"));
      return labels.length === 4 && labels.every((node, k) => (node.textContent || "").endsWith("  B" + k));
    }, null, { timeout: 8000 });
    await page.waitForTimeout(300);
    const settled = await readTiles(page);
    if (inspectHold) {
      const terminals = await inspectHold.receipts();
      if (!terminals.length || !terminals.some(entry => entry.kind === "completed" && entry.status === 200) ||
          terminals.some(entry => !entry.headers["x-ocelli-file"] || entry.headers["x-ocelli-frame"] === undefined) ||
          receiptProblems({ held: terminals.length, terminals }).length) throw new Error("all-inspect delay lacks qualified file/frame terminal receipts");
      return { interim, settled, inspectTerminals: terminals };
    }
    return settled;
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (inspectHold) await inspectHold.dispose(); }, () => browser.close()], primary); }
}

function writeMultiframe(folder) {
  writeFileSync(join(folder, "enhanced.dcm"), enhanced([
    { centers: "40\\-600", widths: "400\\1500", explanation: "F0A\\F0B" },
    { centers: "300", widths: "1500", explanation: "F1ONLY" },
  ]));
}

function writeLate(folder) {
  const own = { centers: "300", widths: "1500", explanation: "F1ONLY" };
  writeFileSync(join(folder, "late.dcm"), enhanced([null, own, own], { centers: "40\\-600", widths: "400\\1500", explanation: "TOPA\\TOPB" }));
}

/** Poll `GET /held` until the process holds every frame and no posted bytes. */
async function waitFullyHeld(page, url, frames) {
  const deadline = Date.now() + 8000;
  for (;;) {
    const held = await (await page.request.get(url + "held")).json();
    if (held.files === 0 && held.frames === frames) return;
    if (Date.now() > deadline) {
      throw new Error(`the process never held all ${frames} frames without the posted bytes: ${JSON.stringify(held)}`);
    }
    await page.waitForTimeout(100);
  }
}

export async function observeMultiframe(url, chromium, folder, want = MULTIFRAME) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    let drawn = false;
    let posts = 0;
    page.on("request", (request) => {
      if (drawn && request.method() === "POST" && new URL(request.url()).pathname === "/file") posts += 1;
    });
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("1 series."));
    await settle(page, { word: want.first });
    drawn = true;
    await page.keyboard.press("5");
    await settle(page, { word: want.chosen });
    // The prefetch holds every frame, and the process then drops the bytes.
    // A run that never reaches that state fails here rather than passing.
    await waitFullyHeld(page, url, want.frames);
    const first = await sample(page);
    const before = { line: first.corner.split("\n")[0], soft: first.soft, lung: first.lung };
    await page.evaluate(() => {
      window.__faults = [];
      const cell = document.querySelector(".cell.active");
      const fault = cell.querySelector(".fault");
      const watch = () => {
        if (!fault.hidden && fault.textContent) window.__faults.push(fault.textContent);
      };
      new window.MutationObserver(watch).observe(cell, { subtree: true, childList: true, attributes: true, characterData: true });
      window.__faultTimer = window.setInterval(watch, 5);
    });
    await page.keyboard.press("ArrowDown");
    await settle(page, { word: want.next });
    await page.waitForTimeout(400);
    const faults = await page.evaluate(() => {
      window.clearInterval(window.__faultTimer);
      return window.__faults;
    });
    const last = await sample(page);
    const after = { line: last.corner.split("\n")[0], soft: last.soft, lung: last.lung };
    return { before, after, faults, posts };
  } finally {
    await browser.close();
  }
}

function writeFolder(folder) {
  const ct = [
    { centers: "40\\-600", widths: "400\\1500", explanation: "WINDOW1\\WINDOW2" },
    { centers: "40\\-600", widths: "400\\1500", explanation: "WINDOW1\\WINDOW2" },
    { centers: "40", widths: "400", explanation: "ONLY" },
  ];
  ct.forEach((windows, k) => {
    writeFileSync(join(folder, `ct-${k}.dcm`), slice({
      sop: `2.25.21301${k}`,
      series: "2.25.21301",
      number: 1,
      instance: k + 1,
      modality: "CT",
      ...windows,
    }));
  });
  writeFileSync(join(folder, "mr-0.dcm"), slice({
    sop: "2.25.213020",
    series: "2.25.21302",
    number: 2,
    instance: 1,
    modality: "MR",
    centers: "500",
    widths: "1000",
    explanation: "",
  }));
}

/** The active cell's corner, its fault, and the grey at image (24, 16) and (8, 16). */
export function sample(page) {
  return page.evaluate(() => {
    const cell = document.querySelector(".cell.active");
    const corner = cell.querySelector(".overlay.br").textContent;
    const faultNode = cell.querySelector(".fault");
    const fault = faultNode && !faultNode.hidden ? faultNode.textContent : "";
    const canvas = cell.querySelector("canvas.view");
    let soft = null;
    let lung = null;
    if (canvas && canvas.width === 32) {
      const context = canvas.getContext("2d");
      soft = context.getImageData(24, 16, 1, 1).data[0];
      lung = context.getImageData(8, 16, 1, 1).data[0];
    }
    return { corner, fault, soft, lung };
  });
}

async function settle(page, want) {
  await page.waitForFunction((word) => {
    const cell = document.querySelector(".cell.active");
    const line = (cell.querySelector(".overlay.br").textContent || "").split("\n")[0];
    const fault = cell.querySelector(".fault");
    return line.endsWith("  " + word) || (fault && !fault.hidden);
  }, want.word, { timeout: 5000 }).catch(() => {});
  // The corner can move before the grey of the same reply is painted.
  await page.waitForTimeout(150);
}

async function press(page, key, want) {
  await page.keyboard.press(key);
  await settle(page, want);
  return { name: want.name, ...(await sample(page)) };
}

export async function dragImage(page, from, to) {
  const box = await page.locator(".cell.active canvas.view").boundingBox();
  const at = (point) => [box.x + (point[0] / 32) * box.width, box.y + (point[1] / 32) * box.height];
  const [x0, y0] = at(from);
  const [x1, y1] = at(to);
  await page.mouse.move(x0, y0);
  await page.mouse.down();
  await page.mouse.move((x0 + x1) / 2, (y0 + y1) / 2, { steps: 4 });
  await page.mouse.move(x1, y1, { steps: 4 });
  await page.mouse.up();
}

export async function observeWindows(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settle(page, EXPECTED[3]);
    const steps = [];
    for (const [key, at] of [["1", 0], ["2", 1], ["3", 2], ["4", 3], ["5", 4]]) {
      steps.push(await press(page, key, EXPECTED[at]));
    }
    await page.keyboard.press("ArrowDown");
    steps.push(await press(page, "ArrowDown", EXPECTED[5]));
    const served = await page.evaluate(async () => (await window.fetch("/lib/ocelli-core/index.js")).ok);
    await page.keyboard.press("y");
    await dragImage(page, [8, 8], [24, 24]);
    let region;
    if (served) {
      await page.waitForFunction(() => (document.querySelector(".cell.active .overlay.br").textContent || "").includes("region"), null, { timeout: 8000 }).catch(() => {});
      region = { served, corner: (await sample(page)).corner };
    } else {
      await page.waitForFunction((words) => document.getElementById("sentence").textContent === words, LIBRARY_MISSING, { timeout: 8000 }).catch(() => {});
      region = { served, sentence: await page.evaluate(() => document.getElementById("sentence").textContent) };
    }
    await page.keyboard.press("s");
    await page.locator("#series-list button", { hasText: "#2" }).click();
    await settle(page, EXPECTED[6]);
    steps.push(await press(page, "1", EXPECTED[6]));
    steps.push(await press(page, "2", EXPECTED[7]));
    const mrRows = await page.evaluate(() => document.querySelectorAll("#window-list button").length);
    return { steps, mrRows, region };
  } finally {
    await browser.close();
  }
}

// Waits until no request is in flight and the main pump is idle.
export async function settled(page) {
  await page.waitForFunction(() => inflight.size === 0 && !activeViewport().mainBusy, null, { timeout: 8000 });
  await page.waitForTimeout(50);
}

/** Match one synthetic HTTP tuple, never a neighbour carrying the same preset. */
export function heldRequestMatches(request, tuple) {
  const headers = request.headers();
  return new URL(request.url()).pathname === tuple.path && request.method() === "POST" &&
    (tuple.all === true || (headers["x-ocelli-file"] === tuple.file && headers["x-ocelli-frame"] === String(tuple.frame) &&
      (tuple.preset === undefined || (headers["x-ocelli-window-preset"] || "") === tuple.preset) &&
      (tuple.windowIndex === undefined || (headers["x-ocelli-window-index"] || "") === tuple.windowIndex) &&
      // F-280 AC4, AC6, AC12 and AC20. A routed commit's numeric override
      // travels in these three headers, the same headers the live preview
      // sends, so a hold that cannot pin them cannot tell the two apart.
      (tuple.center === undefined || (headers["x-ocelli-window-center"] || "") === tuple.center) &&
      (tuple.width === undefined || (headers["x-ocelli-window-width"] || "") === tuple.width) &&
      (tuple.windowFunction === undefined || (headers["x-ocelli-window-function"] || "") === tuple.windowFunction) &&
      (!tuple.plain || ["x-ocelli-window-center", "x-ocelli-window-width", "x-ocelli-window-function", "x-ocelli-window-preset"].every(key => headers[key] === undefined))));
}

// The single wait budget for held-request terminal and admission deadlines.
const HOLD_BUDGET_MS = 8000;

function deadline(label, milliseconds = HOLD_BUDGET_MS) {
  let resolve, reject;
  const promise = new Promise((yes, no) => { resolve = yes; reject = no; });
  const timer = setTimeout(() => reject(new Error(`${label} timed out`)), milliseconds);
  // Prevent an early unhandled rejection. Owners still await this same promise.
  void promise.catch(() => {});
  return { promise, resolve: value => { clearTimeout(timer); resolve(value); },
    cancel: () => { clearTimeout(timer); reject(new Error(`${label} disposed`)); } };
}

/**
 * Arm one pass-through route for every URL on a fresh page, before its first
 * goto. Interception enabled mid-session can miss the first request.
 */
export async function armPassthroughRoute(page) {
  await page.route("**/*", route => route.fallback());
}

/** Own actual Request identities and their terminal events before any newer intent. */
export async function holdRequests(page, tuple, delayMs = null) {
  // Every request the route handler sees on tuple.path, recorded before the
  // match test, so an admission timeout can name what arrived instead.
  // Recording stops once the hold is admitted: only the timeout reads it.
  const saw = [];
  let sawSealed = false;
  let admissionResolve, admissionReject;
  const admissionPromise = new Promise((yes, no) => { admissionResolve = yes; admissionReject = no; });
  // Prevent an early unhandled rejection. Owners still await this same promise.
  void admissionPromise.catch(() => {});
  let admissionTimer = null;
  const admit = value => {
    sawSealed = true;
    if (admissionTimer !== null) clearTimeout(admissionTimer);
    admissionResolve(value);
  };
  const cancelAdmission = () => {
    if (admissionTimer !== null) clearTimeout(admissionTimer);
    admissionReject(new Error("exact held request admission disposed"));
  };
  const entries = [];
  let released = false;
  const gate = {};
  gate.promise = new Promise(resolve => { gate.release = resolve; });
  const finished = async request => {
    const entry = entries.find(value => value.request === request);
    if (!entry) return;
    try {
      const response = await request.response();
      entry.terminal.resolve(response ? { kind: "completed", status: response.status() } : { kind: "unexpected-failure", error: "completed request has no response" });
    } catch (error) { entry.terminal.resolve({ kind: "unexpected-failure", error: error.message }); }
  };
  const failed = request => {
    const entry = entries.find(value => value.request === request);
    if (!entry) return;
    const error = request.failure()?.errorText || "unknown request failure";
    entry.terminal.resolve({ kind: /^(?:net::ERR_ABORTED|NS_BINDING_ABORTED|(?:request )?cancel(?:led|ed))$/i.test(error) ? "aborted" : "unexpected-failure", error });
  };
  page.on("requestfinished", finished);
  page.on("requestfailed", failed);
  const handler = async route => {
    const request = route.request();
    if (!sawSealed && new URL(request.url()).pathname === tuple.path) {
      const headers = request.headers();
      const record = { method: request.method() };
      for (const key of Object.keys(headers)) {
        if (key.startsWith("x-ocelli-")) record[key] = headers[key];
      }
      saw.push(record);
    }
    if (!heldRequestMatches(request, tuple) || released) { await route.continue(); return; }
    const terminal = deadline("exact held request terminal");
    const entry = { request, headers: { ...request.headers() }, terminal, diagnostic: null, action: null };
    entries.push(entry);
    entry.action = (async () => {
      if (delayMs === null) await gate.promise;
      else await page.waitForTimeout(delayMs);
      try { await route.continue(); }
      catch (error) {
        const end = await terminal.promise;
        if (end.kind !== "aborted") throw error;
        entry.diagnostic = error.message;
      }
    })();
    // Retain the original action for receipts/disposal, including rejection.
    void entry.action.catch(() => {});
    admit(entry);
    await entry.action;
  };
  const pattern = `**${tuple.path}`;
  try { await page.route(pattern, handler); }
  catch (error) { page.off("requestfinished", finished); page.off("requestfailed", failed); cancelAdmission(); throw error; }
  // Registration time is not charged to the request: the admission deadline
  // starts here, after the route is in place, with HOLD_BUDGET_MS, deadline's default.
  if (entries.length === 0) {
    admissionTimer = setTimeout(() => admissionReject(new Error(`exact held request admission timed out for ${JSON.stringify(tuple)}, saw ${JSON.stringify(saw)}`)), HOLD_BUDGET_MS);
  }
  const release = () => { released = true; gate.release(); };
  return {
    admitted: admissionPromise,
    entries,
    release,
    async receipts() {
      const receipts = [];
      for (const entry of entries) {
        const terminal = await entry.terminal.promise;
        if (terminal.kind === "unexpected-failure") throw new Error(terminal.error);
        await entry.action;
        receipts.push({ headers: entry.headers, ...terminal, releaseDiagnostic: entry.diagnostic });
      }
      return receipts;
    },
    async dispose() {
      release(); cancelAdmission();
      try { await heldCleanup(entries.map(entry => async () => { try { await entry.action; } finally { entry.terminal.cancel(); } })); }
      finally { try { await page.unroute(pattern, handler); } finally { page.off("requestfinished", finished); page.off("requestfailed", failed); } }
    },
  };
}

/** Attempt all owned cleanup and preserve an already-recorded primary failure. */
export async function heldCleanup(actions, primary = null) {
  const errors = [];
  for (const action of actions) { try { await action(); } catch (error) { errors.push(error); } }
  if (primary !== null) { for (const error of errors) console.error("secondary held-request cleanup failure", error); throw primary.error; }
  if (errors.length) throw new AggregateError(errors, "held-request cleanup failed");
}

// These held controls never convert a wait timeout into a success.
export async function settleHeld(page, want) {
  await page.waitForFunction(expected => {
    const cell = document.querySelector(".cell.active");
    const line = (cell.querySelector(".overlay.br").textContent || "").split("\n")[0];
    const fault = cell.querySelector(".fault");
    if (fault && !fault.hidden) return true;
    if (!line.endsWith("  " + expected.word)) return false;
    if (expected.soft === undefined) return true;
    const canvas = cell.querySelector("canvas.view");
    if (!canvas || canvas.width !== 32) return false;
    const context = canvas.getContext("2d");
    return context.getImageData(24, 16, 1, 1).data[0] === expected.soft &&
      context.getImageData(8, 16, 1, 1).data[0] === expected.lung;
  }, want, { timeout: 8000 });
  const seen = await sample(page);
  if (seen.fault) throw new Error(`held control encountered a product fault: ${seen.fault}`);
}

async function activeHeldTuple(page, preset, path = "/preview") {
  const tuple = await page.evaluate(() => {
    const image = currentImage(activeViewport());
    return image ? { file: filePosts.get(image.file), frame: image.frame, name: image.file.name, monochrome: image.info.monochrome } : null;
  });
  if (!tuple || !tuple.file || !tuple.monochrome || tuple.name !== "ct-0.dcm" || tuple.frame !== 0) throw new Error("held case did not select synthetic CT file0/frame0");
  return { path, ...tuple, preset };
}

export function receiptProblems(seen, completed = false) {
  if (seen.fault) return [`held request left a visible product fault: ${seen.fault}`];
  if (!Array.isArray(seen.terminals) || seen.terminals.length !== seen.held) return ["held requests lack exact terminal receipts"];
  return seen.terminals.flatMap(entry => {
    if (entry.kind === "completed" && entry.status === 200) return [];
    if (!completed && entry.kind === "aborted") return [];
    return [`held request ended ${entry.kind} (${entry.status ?? entry.error}), wanted ${completed ? "completed200" : "completed200 or observed abort"}`];
  });
}

// An exact Lung request retired by Bone must not be painted under
// the Bone label (PS3.3 C.11.2.1.2.1 gold, Bone 83 and 0, Lung 236 and 94).
export async function observeOutOfOrderPresets(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    const tuple = await activeHeldTuple(page, "lung");
    hold = await holdRequests(page, tuple);
    await page.keyboard.press("2");
    await hold.admitted;
    await page.keyboard.press("3");
    await settleHeld(page, EXPECTED[2]);
    hold.release();
    const terminals = await hold.receipts();
    await settled(page);
    await settleHeld(page, EXPECTED[2]);
    return { ...(await sample(page)), held: hold.entries.length, heldPreset: "lung", tuple, terminals };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (hold) await hold.dispose(); }, () => browser.close()], primary); }
}

function outOfOrderPresetProblems(seen) {
  const problems = receiptProblems(seen);
  if (seen.held !== 1) problems.push('the held preset case did not hold exactly one preview request');
  if (!seen.heldPreset) problems.push('the held preset case did not record an x-ocelli-window-preset request header');
  const corner = String(seen.corner).split("\n")[0];
  if (!corner.endsWith('  ' + EXPECTED[2].word) || seen.soft !== EXPECTED[2].soft || seen.lung !== EXPECTED[2].lung) {
    problems.push(`the held preset corner is ${JSON.stringify(corner)} with greys ${seen.soft} and ${seen.lung}, not the Bone line with greys ${EXPECTED[2].soft} and ${EXPECTED[2].lung}`);
  }
  return problems;
}

export async function observeHeldPresetThenReset(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    const tuple = await activeHeldTuple(page, "lung");
    hold = await holdRequests(page, tuple);
    await page.keyboard.press("2");
    await hold.admitted;
    await viewerAction(page.locator("#reset"), "click");
    await settleHeld(page, EXPECTED[3]);
    hold.release();
    const terminals = await hold.receipts();
    await settled(page);
    return { ...(await sample(page)), held: hold.entries.length, heldPreset: "lung", tuple, terminals };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (hold) await hold.dispose(); }, () => browser.close()], primary); }
}

export async function observeHeldPresetDuringDrag(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    const tuple = await activeHeldTuple(page, "lung");
    hold = await holdRequests(page, tuple);
    await page.keyboard.press("2");
    await hold.admitted;
    await page.keyboard.press("w");
    const box = await page.locator(".cell.active canvas.view").boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.down();
    for (let step = 1; step <= 6; step += 1) await page.mouse.move(box.x + box.width / 2 + step * 10, box.y + box.height / 2);
    const dragWasActive = await page.evaluate(() => Boolean(activeViewport().draftWindow));
    if (!dragWasActive) throw new Error("the exact preset was not released during an active window drag");
    // This case requires genuine network completion before mouseup, not an
    // abort receipt. The real old reply must not replace the current draft.
    hold.release();
    const terminals = await hold.receipts();
    await settled(page);
    await page.mouse.up();
    await settled(page);
    return { held: hold.entries.length, heldPreset: "lung", tuple, terminals, dragWasActive, ...(await sample(page)) };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (hold) await hold.dispose(); }, () => browser.close()], primary); }
}

export function heldPresetDuringDragProblems(seen) {
  const problems = receiptProblems(seen, true);
  if (!seen.dragWasActive) problems.push("the delayed reply was not released during the active drag");
  if (seen.held !== 1) {
    problems.push(`the Lung preset was held ${seen.held} times instead of once`);
  }
  const first = (seen.corner || "").split("\n")[0];
  if (first.includes("Lung")) {
    problems.push("the corner still names Lung after the drag");
  }
  if (first.startsWith("WW 1500  WL -600")) {
    problems.push("the corner still shows the preset window after the drag");
  }
  if (!first.endsWith("  manual")) {
    problems.push(`the corner's first line does not end with the manual marker: ${first}`);
  }
  return problems;
}

function heldPresetThenResetProblems(seen) {
  const problems = receiptProblems(seen);
  if (seen.held !== 1) problems.push('the held preset then reset case did not hold exactly one preview request');
  if (!seen.heldPreset) problems.push('the held preset then reset case did not record an x-ocelli-window-preset request header');
  const corner = String(seen.corner).split("\n")[0];
  if (!corner.endsWith('  ' + EXPECTED[3].word) || seen.soft !== EXPECTED[3].soft || seen.lung !== EXPECTED[3].lung) {
    problems.push(`the reset corner is ${JSON.stringify(corner)} with greys ${seen.soft} and ${seen.lung}, not the ${EXPECTED[3].word} line with greys ${EXPECTED[3].soft} and ${EXPECTED[3].lung}, because the reset window must not be replaced by the late Lung reply`);
  }
  return problems;
}

export async function observeHeldLoad(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    const tuple = await page.evaluate(() => {
      const image = seriesOf(activeViewport()).images.find(item => item.file.name === "ct-1.dcm");
      return image ? { file: filePosts.get(image.file), frame: image.frame, name: image.file.name } : null;
    });
    if (!tuple?.file || tuple.frame !== 0) throw new Error("the held load has no synthetic middle-file/frame0 identity");
    // All initial jobs settled. Cancel thumbnails/prefetch and clear the
    // plain raster before navigation. Its new neighbours are different
    // files, so an admitted middle-file request is the displayed main key.
    await page.evaluate(() => dropCache());
    hold = await holdRequests(page, { ...tuple, path: "/preview", preset: "", plain: true, windowIndex: "" });
    await page.keyboard.press("ArrowDown");
    await hold.admitted;
    await page.waitForFunction(expected => {
      const vp = activeViewport(), image = currentImage(vp);
      return image && filePosts.get(image.file) === expected.file && image.frame === expected.frame &&
        vp.mainBusy && inflight.has(cacheKey(image, vp));
    }, tuple);
    const mainKeyAdmitted = true;
    await page.keyboard.press("3");
    await settleHeld(page, EXPECTED[2]);
    hold.release();
    const terminals = await hold.receipts();
    await settled(page);
    return { ...(await sample(page)), held: hold.entries.length, tuple, terminals, mainKeyAdmitted };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (hold) await hold.dispose(); }, () => browser.close()], primary); }
}

function heldLoadProblems(seen) {
  const problems = receiptProblems(seen);
  // This control explicitly admits the displayed middle-file key after
  // initial jobs are settled and caches cleared. It makes no assumption
  // about how many thumbnail or neighbour jobs existed during open.
  if (seen.held !== 1 || !seen.mainKeyAdmitted) problems.push("the held load did not admit exactly its displayed main file/frame key");
  const corner = String(seen.corner).split("\n")[0];
  if (!corner.endsWith('  Bone') || seen.soft !== 83 || seen.lung !== 0) {
    problems.push(`the held load corner is ${JSON.stringify(corner)} with greys ${seen.soft} and ${seen.lung}, not the Bone line with greys 83 and 0, because the held slice reply fetched at WINDOW1 must not be painted under the Bone label`);
  }
  return problems;
}

/** The profile control, then a key, then a reload on Window on left. */
export async function observeProfileKeys(url, chromium) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    const read = () => page.evaluate(() => ({
      profile: document.getElementById("mouse-profile").value,
      stored: document.defaultView.localStorage.getItem("ocelli.mouse"),
      tools: Array.from(document.querySelectorAll('button[id^="tool-"].active')).map((node) => node.id),
      focused: document.activeElement?.getAttribute("data-picker-for") === "mouse-profile",
    }));
    const source = page.locator("#mouse-profile");
    const control = source.locator("..").locator('button[role="combobox"]');
    await control.focus();
    await choosePicker(page, source, "scroll-left");
    await page.keyboard.press("w");
    const chosen = await read();
    await control.focus();
    await page.keyboard.press("p");
    const focusedKey = await read();
    await choosePicker(page, source, "window-left");
    await page.reload();
    const reloaded = await read();
    await control.press("Space");
    const menu = page.getByRole("listbox");
    await menu.waitFor();
    await page.waitForFunction(() => document.activeElement?.getAttribute("data-option-value") === "window-left");
    await page.keyboard.press("Home");
    await page.waitForFunction(() => document.activeElement?.getAttribute("data-option-value") === "ocelli");
    await page.keyboard.press("Enter");
    await menu.waitFor({ state: "hidden" });
    await page.waitForFunction(() => document.activeElement?.getAttribute("data-picker-for") === "mouse-profile");
    const keyboardChoice = await read();
    await choosePicker(page, source, "scroll-left");
    await page.keyboard.press("w");
    const pressedChoice = await read();
    return { chosen, focusedKey, reloaded, keyboardChoice, pressedChoice };
  } finally {
    await browser.close();
  }
}

export function profileProblems(seen) {
  const problems = [];
  if (!seen || !seen.chosen || !seen.focusedKey || !seen.reloaded || !seen.keyboardChoice || !seen.pressedChoice) {
    problems.push("the profile control was not observed");
    return problems;
  }
  const { chosen, focusedKey, reloaded, keyboardChoice, pressedChoice } = seen;
  if (chosen.profile !== "scroll-left" || chosen.stored !== "scroll-left") {
    problems.push(`W after choosing Scroll on left left the profile ${chosen.profile}, stored ${chosen.stored}`);
  }
  if (chosen.focused || chosen.tools.join() !== "tool-wl") {
    problems.push(`W after a choice did not reach the page: focus on the control ${chosen.focused}, active ${chosen.tools.join()}`);
  }
  if (focusedKey.tools.join() !== "tool-wl" || focusedKey.profile !== "scroll-left") {
    problems.push(`P on the focused control ran a page key: active ${focusedKey.tools.join()}, profile ${focusedKey.profile}`);
  }
  if (reloaded.profile !== "window-left" || reloaded.tools.join() !== "tool-wl") {
    problems.push(`after a reload on Window on left the profile was ${reloaded.profile} and the active tool ${reloaded.tools.join()}`);
  }
  if (keyboardChoice.profile !== "ocelli" || !keyboardChoice.focused) {
    problems.push(`a choice after a key left the profile ${keyboardChoice.profile} and focus on the control ${keyboardChoice.focused}`);
  }
  if (pressedChoice.focused || pressedChoice.profile !== "scroll-left" || pressedChoice.stored !== "scroll-left" || pressedChoice.tools.join() !== "tool-wl") {
    problems.push(`W after a key, a press and a choice: focus on the control ${pressedChoice.focused}, profile ${pressedChoice.profile}, stored ${pressedChoice.stored}, active ${pressedChoice.tools.join()}`);
  }
  return problems;
}

/** Hold the region request, switch to Bone, then release and sample. */
export async function observeHeldRegionThenPreset(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    const served = await page.evaluate(async () => (await window.fetch("/lib/ocelli-core/index.js")).ok);
    if (!served) return { served: false };
    const tuple = await activeHeldTuple(page, undefined, "/region");
    hold = await holdRequests(page, tuple);
    await page.keyboard.press("y");
    await dragImage(page, [8, 8], [24, 24]);
    await hold.admitted;
    await page.keyboard.press("3");
    await settleHeld(page, EXPECTED[2]);
    hold.release();
    const terminals = await hold.receipts();
    // The exact non-abortable region completed. Yield through page frames
    // so its body continuation runs before final physical Bone validation.
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    await settled(page);
    return { served: true, held: hold.entries.length, tuple, terminals, ...(await sample(page)) };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (hold) await hold.dispose(); }, () => browser.close()], primary); }
}

export function heldRegionThenPresetProblems(seen) {
  if (!seen.served) return [];
  // A real late-completed region must not replace the newer Bone choice.
  const problems = receiptProblems(seen, true);
  if (seen.held !== 1) problems.push("the region request was not held");
  const line = (seen.corner || "").split("\n")[0];
  if (!line.startsWith("WW 1500  WL 300  Bone")) {
    problems.push("the corner did not show WW 1500  WL 300  Bone after the preset");
  }
  if (seen.soft !== EXPECTED[2].soft || seen.lung !== EXPECTED[2].lung) {
    problems.push("the Bone greys did not match the expected values");
  }
  return problems;
}

// F-279 AC1. A region belongs to its source image. Its linked numeric
// window is manual on a different image, PS3.3 C.11.2 window semantics.
export async function observeLinkedRegionDropsLabel(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    await viewerAction(page.locator("#layout"), "click");
    await page.locator('#layout-picker [data-columns="2"][data-rows="1"]').click();
    await page.locator("#series-list button", { hasText: "#1" }).dragTo(page.locator('.cell[data-cell="1"]'));
    await page.locator('.cell[data-cell="1"]').click();
    await page.waitForFunction(() => currentImage(activeViewport())?.file.name === "ct-0.dcm");
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction(() => currentImage(viewports[1])?.file.name === "ct-1.dcm" && !viewports[1].mainBusy);
    await page.locator('.cell[data-cell="0"]').click();
    await settleHeld(page, EXPECTED[3]);
    await viewerAction(page.locator("#link"), "click");
    await page.locator("#link-window").click();
    await page.keyboard.press("Escape");
    const linked = await page.locator("#link-window").getAttribute("aria-checked");
    if (linked !== "true") throw new Error("AC1 window link was not enabled by its control");
    const tuple = await activeHeldTuple(page, undefined, "/region");
    const requests = [], replies = [];
    page.on("request", request => { if (heldRequestMatches(request, tuple)) requests.push(request); });
    page.on("response", response => { if (requests.includes(response.request())) replies.push({ status: response.status(), headers: response.request().headers() }); });
    await viewerAction(page.locator("#tool-wlregion"), "click");
    await dragImage(page, [8, 8], [24, 24]);
    await page.waitForFunction(() => viewports.slice(0, 2).every(vp => vp.overrideWindow?.center === -380 && vp.overrideWindow?.width === 840 && !vp.mainBusy));
    await settled(page);
    const cells = await page.evaluate(() => viewports.slice(0, 2).map(vp => ({
      file: currentImage(vp).file.name, frame: currentImage(vp).frame,
      corner: vp.dom.cell.querySelector(".overlay.br").textContent.split("\n")[0],
      window: vp.overrideWindow && { ...vp.overrideWindow },
      pixels: [vp.dom.canvas.getContext("2d").getImageData(8, 16, 1, 1).data[0], vp.dom.canvas.getContext("2d").getImageData(24, 16, 1, 1).data[0]],
      fault: vp.dom.fault.hidden ? "" : vp.dom.fault.textContent,
    })));
    return { linked, tuple, replies, cells };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([() => browser.close()], primary); }
}

export function linkedRegionDropsLabelProblems(seen) {
  const problems = [];
  if (seen.linked !== "true") problems.push("AC1 window link was not enabled");
  if (!seen.replies?.some(reply => reply.status === 200 && reply.headers["x-ocelli-file"] === seen.tuple?.file && reply.headers["x-ocelli-frame"] === "0")) problems.push("AC1 lacks its real source region reply");
  if (!Array.isArray(seen.cells) || seen.cells.length !== 2) return problems.concat("AC1 requires two cells");
  for (const [at, cell] of seen.cells.entries()) {
    const word = at === 0 ? "region" : "manual";
    if (cell.file !== `ct-${at}.dcm` || cell.frame !== 0) problems.push(`AC1 cell${at} has the wrong source image`);
    if (cell.fault) problems.push(`AC1 cell${at} fault: ${cell.fault}`);
    // The region LINEAR window clamps HU-800 to0 and HU40 to255.
    if (cell.pixels?.[0] !== 0 || cell.pixels?.[1] !== 255) problems.push(`AC1 cell${at} retains pixels from another window`);
    if (cell.window?.center !== -380 || cell.window?.width !== 840 || cell.window?.fn !== "LINEAR" || cell.window?.from !== word || cell.corner !== `WW 840  WL -380  ${word}`) problems.push(`AC1 cell${at} must name its numeric ${word} window`);
  }
  return problems;
}

// A gesture owns the painted image and load at pointer-down, including when
// a pending selection publishes before pointer-up. Use exact request admission.
export async function observeRegionGestureOwnership(url, chromium, folder, publishDuringGesture = false) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    await viewerAction(page.locator("#tool-wlregion"), "click");
    if (!(await page.evaluate(async () => Boolean(await loadLibrary())))) throw new Error("gesture control requires the real library");
    // Track completion of the actual function, rather than guessing how many
    // promise turns precede a forbidden request. No implementation is replaced.
    await page.evaluate(() => {
      window.regionOwnershipWork = [];
      const actual = applyRegion;
      applyRegion = (...args) => {
        const work = actual(...args);
        window.regionOwnershipWork.push(work);
        return work;
      };
    });
    const read = () => page.evaluate(() => {
      const vp = activeViewport(), image = currentImage(vp), painted = vp.paintedImage;
      const ctx = vp.dom.canvas.getContext("2d");
      return { selected: image.file.name, painted: painted?.file.name, choice: vp.windowChoice || 0,
        window: vp.overrideWindow && { ...vp.overrideWindow },
        pixels: [ctx.getImageData(8, 16, 1, 1).data[0], ctx.getImageData(24, 16, 1, 1).data[0]],
        fault: vp.dom.fault.hidden ? "" : vp.dom.fault.textContent };
    });
    const before = await read();
    if (before.selected !== "ct-0.dcm" || before.painted !== "ct-0.dcm" || before.fault) throw new Error("gesture control lacks the initial actual paint");
    const tuple = await page.evaluate(() => {
      const image = seriesOf(activeViewport()).images.find(item => item.file.name === "ct-1.dcm");
      return image && { path: "/preview", file: filePosts.get(image.file), frame: image.frame, plain: true, preset: "", windowIndex: "" };
    });
    if (!tuple?.file || tuple.frame !== 0) throw new Error("gesture control lacks the next file/frame identity");
    await page.evaluate(() => dropCache());
    hold = await holdRequests(page, tuple);
    await page.keyboard.press("ArrowDown");
    await hold.admitted;
    await page.waitForFunction(() => currentImage(activeViewport()).file.name === "ct-1.dcm" && activeViewport().mainBusy);
    const pending = await read();
    if (pending.selected !== "ct-1.dcm" || pending.painted !== "ct-0.dcm" || pending.fault || JSON.stringify(pending.pixels) !== JSON.stringify(before.pixels)) throw new Error("gesture control did not retain the actual old paint under the exact pending request");
    const regions = [];
    page.on("request", request => { if (new URL(request.url()).pathname === "/region") regions.push({ ...request.headers() }); });
    const points = await page.evaluate(() => [[8, 8], [24, 24]].map(([x, y]) => imageToClient(activeViewport(), { x, y })));
    if (points.some(point => !point)) throw new Error("gesture control has no retained image geometry");
    await page.mouse.move(points[0].x, points[0].y);
    await page.mouse.down();
    await page.mouse.move(points[1].x, points[1].y, { steps: 8 });
    const armed = await page.evaluate(() => Boolean(drag?.mode === "wlregion" && drag.region?.a && drag.region?.b));
    if (!armed) throw new Error("gesture control did not arm an actual rectangle");
    let terminals;
    if (publishDuringGesture) {
      hold.release(); terminals = await hold.receipts(); await settled(page);
      if ((await read()).painted !== "ct-1.dcm") throw new Error("the next image did not publish during the armed gesture");
    }
    await page.mouse.up();
    await page.evaluate(async () => { await Promise.all(window.regionOwnershipWork); });
    const refused = await read();
    if (regions.length !== 0 || refused.choice !== before.choice) throw new Error("a stale geometry gesture requested or changed the pending image window");
    if (!publishDuringGesture) { hold.release(); terminals = await hold.receipts(); await settled(page); }
    if (terminals.length !== 1 || terminals[0].kind !== "completed" || terminals[0].status !== 200) throw new Error("gesture control lacks one exact completed preview receipt");
    const painted = await read();
    if (painted.painted !== "ct-1.dcm" || painted.selected !== "ct-1.dcm") throw new Error("gesture retry lacks its settled new image");
    await dragImage(page, [8, 8], [24, 24]);
    await page.evaluate(async () => { await Promise.all(window.regionOwnershipWork); });
    await settled(page);
    const final = await read();
    if (regions.length !== 1 || regions[0]["x-ocelli-file"] !== tuple.file || regions[0]["x-ocelli-frame"] !== "0" || final.choice <= before.choice || final.window?.center !== -380 || final.window?.width !== 840 || final.window?.fn !== "LINEAR" || final.window?.from !== "region" || final.pixels[0] !== 0 || final.pixels[1] !== 255 || final.fault) throw new Error("a valid fresh gesture did not window the new file/frame once: " + JSON.stringify({ regions, tuple, before, final }));
    return { publishDuringGesture, before, pending, armed, refused, final, tuple, terminals, regions };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (hold) await hold.dispose(); }, () => browser.close()], primary); }
}

// Deliberately inconsistent pixel module, PS3.3 C.7.6.3: RGB requires
// three samples. The scanner must report neither supported image kind.
function writeUndrawableFolder(folder) {
  for (const [instance, photo] of [[1, "MONOCHROME2"], [2, "RGB"]]) writeFileSync(join(folder, `ct-${instance - 1}.dcm`), slice({
    sop: `2.25.27908${instance}`, series: "2.25.27908", number: 1, instance,
    modality: "CT", centers: "40", widths: "400", explanation: "WINDOW1", photo, samples: 1,
  }));
}

export async function observeUndrawableRegion(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction(() => currentImage(activeViewport())?.file.name === "ct-1.dcm" && !activeViewport().dom.fault.hidden);
    await viewerAction(page.locator("#tool-wlregion"), "click");
    const before = await page.evaluate(() => {
      const vp = activeViewport(), image = currentImage(vp);
      return { file: image.file.name, monochrome: image.info.monochrome, colour: image.info.colour,
        choice: vp.windowChoice, width: vp.imageWidth, height: vp.imageHeight,
        sentence: document.getElementById("sentence").textContent };
    });
    if (before.monochrome !== false || before.colour !== false || before.width !== 32 || before.height !== 32) throw new Error("AC8 did not reach the scanned undrawable image with retained dimensions");
    const requests = [];
    page.on("request", request => { if (new URL(request.url()).pathname === "/region") requests.push(request.headers()); });
    const points = await page.evaluate(() => [[8, 8], [24, 24]].map(([x, y]) => imageToClient(activeViewport(), { x, y })));
    if (points.some(point => !point)) throw new Error("AC8 stale image coordinates are unavailable");
    await page.mouse.move(points[0].x, points[0].y);
    await page.mouse.down();
    await page.mouse.move(points[1].x, points[1].y, { steps: 8 });
    const armed = await page.evaluate(() => Boolean(drag?.mode === "wlregion" && drag.region?.a && drag.region?.b));
    if (!armed) throw new Error("AC8 actual pointer region drag did not arm on the undrawable cell");
    await page.mouse.up();
    await page.waitForFunction(() => document.getElementById("sentence").textContent === "This image has no window to set.");
    const after = await page.evaluate(() => ({ choice: activeViewport().windowChoice, sentence: document.getElementById("sentence").textContent, file: currentImage(activeViewport()).file.name }));
    return { before, after, requests, armed };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([() => browser.close()], primary); }
}

export function undrawableRegionProblems(seen) {
  const problems = [];
  if (seen.before?.file !== "ct-1.dcm" || seen.after?.file !== "ct-1.dcm" || seen.before?.monochrome !== false || seen.before?.colour !== false || seen.before?.width !== 32 || seen.before?.height !== 32 || !seen.armed) problems.push("AC8 did not exercise a real region drag on the scanned undrawable image after a valid paint");
  if (seen.before?.sentence === "This image has no window to set.") problems.push("AC8 refusal sentence was already present before the drag");
  if (seen.after?.sentence !== "This image has no window to set.") problems.push("AC8 lacks the pinned undrawable region sentence");
  if (seen.requests?.length !== 0) problems.push("AC8 sent a region request for an undrawable image");
  if (seen.before?.choice !== seen.after?.choice) problems.push("AC8 bumped the window choice before refusing");
  return problems;
}

// ---------------------------------------------------------------------------
// F-280, Viewer window has one owner. One control per setter that can hold
// the late request, the refusal invariants, the folded findings, the count
// probe and the focus-change pin. Every gold is derived in the comment that
// asserts it, from PS3.3 C.11.2.1.2.1 LINEAR and C.11.6 INVERSE, never from
// the page's current output. Each problem function names the wrong
// implementation its row rejects.
//
// Drag pairs, from the page's own mapping (origin centre 40, width 400, so
// the speed is max(0.5, 400/200) = 2, and the round is to two decimals):
//   plus 30 in x, minus 20 in y  ->  centre 40 + 20*2 = 80,  width 400 + 30*2 = 460
// A second drag of plus 50 in x and minus 40 in y starts from the committed
// 80 and 460, because dragWindow reads the shown window first, so its speed
// is max(0.5, 460/200) = 2.3 and the pair is:
//   plus 50 in x, minus 40 in y  ->  centre 80 + 40*2.3 = 172, width 460 + 50*2.3 = 575
// A single drag from the file window (AC10) keeps the first origin:
//   plus 50 in x, minus 40 in y  ->  centre 120, width 500
// PS3.3 C.11.2.1.2.1 LINEAR, c' = c - 0.5, w' = w - 1,
// y = ((x - c') / w' + 0.5) * 255 inside the window, clamped outside, and
// display_index addresses the largest n with n <= y + 0.5:
//   pair 80 and 460:   c' 79.5, w' 459.  HU 40: ((40-79.5)/459+0.5)*255 =
//     105.556, +0.5 -> 106.  HU -800 clamps to 0.
//   pair 172 and 575:  c' 171.5, w' 574. HU 40: ((40-171.5)/574+0.5)*255 =
//     69.081, +0.5 -> 69.   HU -800 is below c'-w'/2 = -115.5, clamps to 0.
//   pair 120 and 500:  c' 119.5, w' 499. HU 40: ((40-119.5)/499+0.5)*255 =
//     86.874, +0.5 -> 87.   HU -800 clamps to 0.
// Bone, 300 and 1500: 83 and 0 (the file's own gold). INVERSE of
// PS3.3 C.11.6 maps the stage-2 output through 255 - y and display_index
// then addresses the largest n with n <= y' + 0.5: 255 - 83.356 = 171.644
// gives 172, and the clamped row gives 255. The viewer's own order is the
// display byte first and 255 - byte after, and both orders give 172 and
// 255 here, because display_index of 83.356 is 83 and 255 - 83 is 172.
// ---------------------------------------------------------------------------

// The sentence the page promises for a window trial whose preview reply the
// route refused at the transport. requestGrey's catch maps a rejected
// preview fetch whose process still answers through the changed-file path
// (`if (await processAnswers()) throw new Error(UNREADABLE)`), and
// setWindowNotice capitalizes the first letter and appends the period. AC5
// and AC12 promise "the sentence names the refusal" and name no literal, so
// the aborted-reply controls wait on this sentence, the one the page
// actually writes for the refusal.
const FETCH_REFUSAL = "This file could not be read from the folder. It may have been changed or moved since the folder was opened. Open the folder again.";

/**
 * Counts view paints and their corner labels, and paints per tile canvas.
 * Each tile paint also records the drawn key the page keeps on the canvas
 * and the tile's label text, read just after the paint call this hook sees,
 * so a control can tell a repaint at a new key from a double paint at the
 * same one (F-280 AC11's frame-list case).
 */
export const PAINT_PROBE = `
  window.__f280Paints = 0;
  window.__f280PaintLabels = [];
  window.__f280Tiles = {};
  window.__f280TilePaints = {};
  const original = CanvasRenderingContext2D.prototype.putImageData;
  CanvasRenderingContext2D.prototype.putImageData = function (...args) {
    const canvas = this.canvas;
    if (canvas) {
      if (canvas.classList.contains("view")) {
        window.__f280Paints += 1;
        window.setTimeout(() => {
          const cell = canvas.closest(".cell");
          const corner = cell ? cell.querySelector(".overlay.br") : null;
          window.__f280PaintLabels.push(corner ? (corner.textContent || "").split("\\n")[0] : "");
        }, 0);
      }
      if (canvas.hasAttribute("data-tile")) {
        const key = canvas.getAttribute("data-tile");
        window.__f280Tiles[key] = (window.__f280Tiles[key] || 0) + 1;
        window.setTimeout(() => {
          const label = canvas.parentElement ? canvas.parentElement.querySelector(".tile-label") : null;
          const paints = window.__f280TilePaints[key] || (window.__f280TilePaints[key] = []);
          paints.push({
            key: canvas.paintedKey == null ? null : String(canvas.paintedKey),
            word: label ? label.textContent || "" : "",
          });
        }, 0);
      }
    }
    return original.apply(this, args);
  };
`;

/** Records the fixture columns' bytes from every view paint, oldest first. */
const LIVE_PROBE = `
  window.__f280Live = [];
  const original = CanvasRenderingContext2D.prototype.putImageData;
  CanvasRenderingContext2D.prototype.putImageData = function (...args) {
    const result = original.apply(this, args);
    const canvas = this.canvas;
    if (canvas && canvas.classList.contains("view") && canvas.width === 32) {
      window.__f280Live.push([
        this.getImageData(8, 16, 1, 1).data[0],
        this.getImageData(24, 16, 1, 1).data[0],
      ]);
    }
    return result;
  };
`;

/** The active cell's drag centre, on the painted canvas. */
async function dragPoint(page) {
  const box = await page.locator(".cell.active canvas.view").boundingBox();
  if (!box) throw new Error("the active cell has no painted canvas to drag");
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

/** A W/L drag with exact client deltas, button still down for a held commit. */
async function dragBy(page, dx, dy, steps = 4) {
  const at = await dragPoint(page);
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await page.mouse.move(at.x + dx, at.y + dy, { steps });
}

async function settleLive(page) {
  await page.waitForFunction(() => !activeViewport().liveBusy && !activeViewport().liveDirty, null, { timeout: 8000 });
  await page.waitForTimeout(150);
}

/** A file identity tuple for any cell, without the monochrome assertion. */
export async function cellTuple(page, cell, extra = {}) {
  const tuple = await page.evaluate((at) => {
    const image = currentImage(viewports[at]);
    return image ? { file: filePosts.get(image.file), frame: image.frame, name: image.file.name } : null;
  }, cell);
  if (!tuple || !tuple.file) throw new Error(`cell ${cell} has no held file identity`);
  return { path: "/preview", ...tuple, ...extra };
}

/** Two cells on ct-0 and ct-1 with the window link on. */
async function openLinkedPair(page) {
  await viewerAction(page.locator("#layout"), "click");
  await page.locator('#layout-picker [data-columns="2"][data-rows="1"]').click();
  await page.locator("#series-list button", { hasText: "#1" }).dragTo(page.locator('.cell[data-cell="1"]'));
  await page.locator('.cell[data-cell="1"]').click();
  await page.waitForFunction(() => currentImage(activeViewport())?.file.name === "ct-0.dcm");
  await page.keyboard.press("ArrowDown");
  await page.waitForFunction(() => currentImage(viewports[1])?.file.name === "ct-1.dcm" && !viewports[1].mainBusy);
  await page.locator('.cell[data-cell="0"]').click();
  await settleHeld(page, EXPECTED[3]);
  await viewerAction(page.locator("#link"), "click");
  await page.locator("#link-window").click();
  await page.keyboard.press("Escape");
  const linked = await page.locator("#link-window").getAttribute("aria-checked");
  if (linked !== "true") throw new Error("the window link was not enabled by its control");
}

function dragCornerProblems(seen, want) {
  const problems = [];
  const corner = String(seen.corner || "").split("\n")[0];
  if (!corner.startsWith(`WW ${want.width}  WL ${want.center}  ${want.word}`)) {
    problems.push(`the corner reads ${JSON.stringify(corner)}, wanted WW ${want.width}  WL ${want.center}  ${want.word}`);
  }
  if (seen.soft !== want.soft || seen.lung !== want.lung) {
    problems.push(`the greys are ${seen.soft} and ${seen.lung}, wanted ${want.soft} and ${want.lung}, derived under PS3.3 C.11.2.1.2.1`);
  }
  return problems;
}

// AC4. The drag commit's own preview held, a preset chosen, released. The
// preset wins and the drag's reply never paints. The route arms only after
// the live preview settles, because the live request sends the same window
// headers as the commit (D4), and held === 1 asserts the hold caught the
// commit. The second drag ends at pair 172 and 575, never drawn, so its
// commit is issued and not a cache hit (D8). GREEN on both sources, a
// regression pin for the routed ordering.
export async function observeHeldDragThenPreset(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    // The W/L tool, so the drags below are window choices and not scroll
    // drags (review pass 1, D1). The base drag controls press the same key.
    await page.keyboard.press("w");
    // The first drag settles, so the pre-drag grey of the second drag's
    // start is the committed state, and its pair differs from the second's.
    // The second drag starts from the committed 80 and 460, so its speed is
    // 2.3 and its pair is 172 and 575, never drawn (D8, D2).
    await dragBy(page, 30, -20);
    await page.mouse.up();
    await settled(page);
    await dragBy(page, 50, -40);
    await settleLive(page);
    const tuple = await cellTuple(page, 0, { preset: "", windowIndex: "", center: "172", width: "575" });
    hold = await holdRequests(page, tuple);
    await page.mouse.up();
    await hold.admitted;
    if (hold.entries.length !== 1) throw new Error(`the hold caught ${hold.entries.length} requests, wanted the one commit`);
    await page.keyboard.press("2");
    await settleHeld(page, EXPECTED[1]);
    hold.release();
    const terminals = await hold.receipts();
    await settled(page);
    await settleHeld(page, EXPECTED[1]);
    return { ...(await sample(page)), held: hold.entries.length, tuple, terminals };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (hold) await hold.dispose(); }, () => browser.close()], primary); }
}

export function heldDragThenPresetProblems(seen) {
  const problems = receiptProblems(seen);
  if (seen.held !== 1) problems.push(`the held drag case held ${seen.held} requests, wanted the one commit whose pair is 172 and 575`);
  return problems.concat(dragCornerProblems(seen, { word: EXPECTED[1].word, center: -600, width: 1500, soft: EXPECTED[1].soft, lung: EXPECTED[1].lung }));
}

// AC5. The reset window's own reply held, a preset chosen, released. The
// preset wins. The aborted variant refuses the reset's reply: the
// pre-reset window stays on screen and in state, no fault, and the sentence
// names the refusal. dropCache before Reset, because the initial load's
// prefetch warms the neighbour slices at the file window and would make the
// reset trial a hit (D6). The precondition presses a preset and moves one
// slice first, so the current slice was never drawn at the file window and
// the reset's trial is a miss (D8).
export async function observeHeldResetThenPreset(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    await page.keyboard.press("3");
    await settleHeld(page, EXPECTED[2]);
    await page.keyboard.press("ArrowDown");
    await settleHeld(page, EXPECTED[2]);
    await page.evaluate(() => dropCache());
    const tuple = await cellTuple(page, 0, { preset: "", plain: true, windowIndex: "" });
    hold = await holdRequests(page, tuple);
    await viewerAction(page.locator("#reset"), "click");
    await hold.admitted;
    if (hold.entries.length !== 1) throw new Error(`the hold caught ${hold.entries.length} requests, wanted the one header-less reset trial`);
    await page.keyboard.press("2");
    await settleHeld(page, EXPECTED[1]);
    hold.release();
    const terminals = await hold.receipts();
    await settled(page);
    await settleHeld(page, EXPECTED[1]);
    const heldHalf = { ...(await sample(page)), held: hold.entries.length, tuple, terminals };
    // The aborted half: the reset's trial refused, the pre-reset window
    // stays, the sentence names the refusal, and no fault shows.
    await page.evaluate(() => dropCache());
    const sentenceBefore = await page.evaluate(() => document.getElementById("sentence").textContent);
    let aborted = 0;
    const abortRoute = async (route) => {
      if (heldRequestMatches(route.request(), tuple)) { aborted += 1; await route.abort(); return; }
      await route.continue();
    };
    await page.route("**/preview", abortRoute);
    await viewerAction(page.locator("#reset"), "click");
    // The pointer rests on the Reset button after the click, and the
    // button's hover sentence outranks the refusal notice in showSentence
    // (hoverSentence first, then windowNotice). The page keeps both
    // promises, so the control leaves the button before it reads the
    // sentence line.
    const canvasBox = await page.locator(".cell.active canvas.view").boundingBox();
    await page.mouse.move(canvasBox.x + canvasBox.width / 2, canvasBox.y + canvasBox.height / 2);
    await page.waitForFunction((wanted) => document.getElementById("sentence").textContent === wanted, FETCH_REFUSAL, { timeout: 8000 });
    await page.unroute("**/preview", abortRoute);
    await settled(page);
    const after = await sample(page);
    const sentence = await page.evaluate(() => document.getElementById("sentence").textContent);
    return { heldHalf, abortedHalf: { ...after, aborted, sentence, sentenceBefore }, tuple };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (hold) await hold.dispose(); }, () => browser.close()], primary); }
}

export function heldResetThenPresetProblems(seen) {
  const problems = [];
  problems.push(...receiptProblems(seen.heldHalf));
  if (seen.heldHalf.held !== 1) problems.push(`the held reset case held ${seen.heldHalf.held} requests, wanted the one header-less trial`);
  problems.push(...dragCornerProblems(seen.heldHalf, { word: EXPECTED[1].word, center: -600, width: 1500, soft: EXPECTED[1].soft, lung: EXPECTED[1].lung }));
  const aborted = seen.abortedHalf;
  if (aborted.aborted < 1) problems.push("the aborted reset case never refused its trial");
  if (aborted.sentence !== FETCH_REFUSAL) problems.push(`the refused reset said ${JSON.stringify(aborted.sentence)}, wanted the page's sentence for the refused trial`);
  const corner = String(aborted.corner || "").split("\n")[0];
  if (!corner.startsWith("WW 1500  WL -600  Lung") || aborted.soft !== EXPECTED[1].soft || aborted.lung !== EXPECTED[1].lung) {
    problems.push(`after the refused reset the corner is ${JSON.stringify(corner)} with greys ${aborted.soft} and ${aborted.lung}, wanted the pre-reset Lung line with ${EXPECTED[1].soft} and ${EXPECTED[1].lung}`);
  }
  if (aborted.fault) problems.push(`the refused reset left the fault ${JSON.stringify(aborted.fault)}`);
  return problems;
}

// Review pass 5, D1. The two red-capable controls for the pump yield's owed
// draw. Slice 12's pump stops when a reply is dropped only because the
// choice epoch moved, on the premise that the choice's commit re-issues the
// draw. Both controls hold the displaced draw's own request, refuse the
// choice's trial, and then release, so the choice ends without a commit and
// nothing but the owed draw can paint the frame the viewport names. The
// wrong implementation each rejects is the slice 12 yield without the owed
// draw: the old frame or the uninverted image stays on screen while the
// viewport names the new one, the quietly wrong pixel class.

// Control 1. A held preview for an uncached frame step: dropCache makes the
// step to ct-1 a miss (the initial prefetch warms it at the file window),
// the step's header-less preview is held, a Lung preset chosen during it is
// refused by an aborted route, and the release lets the step's reply land.
// The refused trial leaves the file window committed, so the new frame must
// paint at WINDOW1 with its gold greys 128 and 0 (PS3.3 C.11.2.1.2.1 LINEAR
// at HU 40 and HU -800, centre 40 width 400: y = ((40 - 39.5) / 399 + 0.5)
// * 255 = 127.819, display_index 128, and -800 clamps below c' - w'/2 = -160
// to 0), with viewIndex 1 naming the image that was painted. RED on the
// slice 12 yield, which leaves ct-0 on screen.
export async function observeOwedDrawAfterRefusedPreset(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    await page.evaluate(() => dropCache());
    // The step's own request names the next image of the series, which the
    // opening scan has already posted, so its held identity is known before
    // the step fires.
    const tuple = await page.evaluate(() => {
      const vp = activeViewport();
      const image = seriesOf(vp) && seriesOf(vp).images[vp.viewIndex + 1];
      return image ? { file: filePosts.get(image.file), frame: image.frame, name: image.file.name } : null;
    });
    if (!tuple || !tuple.file || tuple.name !== "ct-1.dcm" || tuple.frame !== 0) {
      throw new Error(`held step case did not resolve ct-1: ${JSON.stringify(tuple)}`);
    }
    const stepTuple = { path: "/preview", ...tuple, plain: true, windowIndex: "" };
    hold = await holdRequests(page, stepTuple);
    await page.keyboard.press("ArrowDown");
    await hold.admitted;
    if (hold.entries.length !== 1) throw new Error(`the hold caught ${hold.entries.length} requests, wanted the one header-less step preview`);
    // The trial's own request carries the preset header, so the same file
    // and frame never confuse the two routes.
    let refused = 0;
    const trialTuple = { path: "/preview", ...tuple, preset: "lung" };
    const refuseRoute = async (route) => {
      if (heldRequestMatches(route.request(), trialTuple)) { refused += 1; await route.abort(); return; }
      await route.continue();
    };
    await page.route("**/preview", refuseRoute);
    await page.keyboard.press("2");
    await page.waitForFunction((wanted) => document.getElementById("sentence").textContent === wanted, FETCH_REFUSAL, { timeout: 8000 });
    await page.unroute("**/preview", refuseRoute);
    hold.release();
    const terminals = await hold.receipts();
    await settled(page);
    const after = await sample(page);
    const state = await page.evaluate(() => {
      const vp = activeViewport();
      return { viewIndex: vp.viewIndex, painted: vp.paintedImage === currentImage(vp) };
    });
    const sentence = await page.evaluate(() => document.getElementById("sentence").textContent);
    return { ...after, state, sentence, held: hold.entries.length, refused, tuple, terminals };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (hold) await hold.dispose(); }, () => browser.close()], primary); }
}

export function owedDrawAfterRefusedPresetProblems(seen) {
  const problems = receiptProblems(seen);
  if (seen.held !== 1) problems.push(`the held step case held ${seen.held} requests, wanted the one header-less preview of ct-1`);
  if (seen.refused < 1) problems.push("the Lung trial chosen during the held step was never refused");
  if (!seen.state || seen.state.viewIndex !== 1 || !seen.state.painted) {
    problems.push(`the viewport names view ${JSON.stringify(seen.state && seen.state.viewIndex)} but paints another image: the pump yield without the owed draw left the old frame on screen`);
  }
  const corner = String(seen.corner || "").split("\n")[0];
  if (!corner.startsWith("WW 400  WL 40  WINDOW1") || seen.soft !== EXPECTED[3].soft || seen.lung !== EXPECTED[3].lung) {
    problems.push(`after the release the corner is ${JSON.stringify(corner)} with greys ${seen.soft} and ${seen.lung}, wanted the stepped-to frame at the committed file window with ${EXPECTED[3].soft} and ${EXPECTED[3].lung}`);
  }
  if (seen.sentence !== FETCH_REFUSAL) problems.push(`the refusal sentence did not stand beside the repaint: ${JSON.stringify(seen.sentence)}`);
  return problems;
}

// Control 2. An invert press with its preview held: the inverted key is a
// miss (ct-0 was drawn only uninverted), the invert request is held, a Lung
// preset chosen during it is refused by an aborted route, and the release
// lets the inverted reply land. The refused trial leaves the file window
// committed, so the inverted image must paint: INVERSE of PS3.3 C.11.6 maps
// through 255 minus the unrounded y, and display_index addresses the largest
// n with n <= y' + 0.5, so WINDOW1's 127.819 and 0 become 127 and 255. RED
// on the slice 12 yield, which leaves the uninverted image on screen under
// an invert flag the viewport already names.
export async function observeOwedDrawAfterRefusedChoiceOnInvert(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    const tuple = await cellTuple(page, 0, { plain: true, windowIndex: "" });
    hold = await holdRequests(page, tuple);
    await page.keyboard.press("i");
    await hold.admitted;
    if (hold.entries.length !== 1) throw new Error(`the hold caught ${hold.entries.length} requests, wanted the one held invert preview`);
    await page.waitForFunction(() => activeViewport().invert === true, null, { timeout: 8000 });
    let refused = 0;
    const trialTuple = await cellTuple(page, 0, { preset: "lung" });
    const refuseRoute = async (route) => {
      if (heldRequestMatches(route.request(), trialTuple)) { refused += 1; await route.abort(); return; }
      await route.continue();
    };
    await page.route("**/preview", refuseRoute);
    await page.keyboard.press("2");
    await page.waitForFunction((wanted) => document.getElementById("sentence").textContent === wanted, FETCH_REFUSAL, { timeout: 8000 });
    await page.unroute("**/preview", refuseRoute);
    hold.release();
    const terminals = await hold.receipts();
    await settled(page);
    const after = await sample(page);
    const state = await page.evaluate(() => {
      const vp = activeViewport();
      return { invert: vp.invert, viewIndex: vp.viewIndex, painted: vp.paintedImage === currentImage(vp) };
    });
    const sentence = await page.evaluate(() => document.getElementById("sentence").textContent);
    return { ...after, state, sentence, held: hold.entries.length, refused, tuple, terminals };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (hold) await hold.dispose(); }, () => browser.close()], primary); }
}

export function owedDrawAfterRefusedChoiceOnInvertProblems(seen) {
  const problems = receiptProblems(seen);
  if (seen.held !== 1) problems.push(`the held invert case held ${seen.held} requests, wanted the one inverted preview of ct-0`);
  if (seen.refused < 1) problems.push("the Lung trial chosen during the held invert was never refused");
  if (!seen.state || seen.state.invert !== true || !seen.state.painted) {
    problems.push(`the viewport names invert ${JSON.stringify(seen.state && seen.state.invert)} but paints another image: the pump yield without the owed draw left the uninverted image on screen`);
  }
  const corner = String(seen.corner || "").split("\n")[0];
  if (!corner.startsWith("WW 400  WL 40  WINDOW1")) {
    problems.push(`after the release the corner is ${JSON.stringify(corner)}, wanted the committed file window word`);
  }
  // The inverted golds 127 and 255, derived from the same unrounded y as the
  // file header's LINEAR row and PS3.3 C.11.6's INVERSE.
  if (seen.soft !== 127 || seen.lung !== 255) {
    problems.push(`the greys are ${seen.soft} and ${seen.lung}, wanted the inverted 127 and 255`);
  }
  if (seen.sentence !== FETCH_REFUSAL) problems.push(`the refusal sentence did not stand beside the repaint: ${JSON.stringify(seen.sentence)}`);
  return problems;
}

// Control 3, review pass 6, S1. Controls 1 and 2 refuse the trial before the
// render is released, so both observe only the pump's post-loop self-honour,
// and removing the four honourOwedDraw calls in chooseWindow turns neither
// red. This one holds the trial's request in flight across the render's
// release: the step's reply lands while the trial is still asking, the yield
// raises the mark under a wait that only the newest trial's own ending may
// release, and the abort then leaves the refusal exit as the only honour
// left. The refused trial leaves the file window committed, so the
// stepped-to frame must paint at WINDOW1 with its gold greys 128 and 0
// (PS3.3 C.11.2.1.2.1 LINEAR at HU 40 and HU -800, as control 1). RED on the
// slice 13 exits removed, which leave the old frame on screen while the
// viewport names view 1.
export async function observeOwedDrawAfterRefusalWithTrialHeld(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  let releaseTrial = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    await page.evaluate(() => dropCache());
    // The step's own request names the next image of the series, which the
    // opening scan has already posted, so its held identity is known before
    // the step fires.
    const tuple = await page.evaluate(() => {
      const vp = activeViewport();
      const image = seriesOf(vp) && seriesOf(vp).images[vp.viewIndex + 1];
      return image ? { file: filePosts.get(image.file), frame: image.frame, name: image.file.name } : null;
    });
    if (!tuple || !tuple.file || tuple.name !== "ct-1.dcm" || tuple.frame !== 0) {
      throw new Error(`held step case did not resolve ct-1: ${JSON.stringify(tuple)}`);
    }
    const stepTuple = { path: "/preview", ...tuple, plain: true, windowIndex: "" };
    hold = await holdRequests(page, stepTuple);
    await page.keyboard.press("ArrowDown");
    await hold.admitted;
    if (hold.entries.length !== 1) throw new Error(`the hold caught ${hold.entries.length} requests, wanted the one header-less step preview`);
    // The trial's route is captured and held in flight, aborted only after
    // the render's release, so the yield meets a trial still asking.
    const trialTuple = { path: "/preview", ...tuple, preset: "lung" };
    let caught = null;
    const admittedTrial = new Promise((resolve) => { caught = resolve; });
    const trialGate = new Promise((resolve) => { releaseTrial = resolve; });
    let refused = 0;
    const holdTrial = async (route) => {
      if (!heldRequestMatches(route.request(), trialTuple)) { await route.continue(); return; }
      refused += 1;
      caught(route);
      await trialGate;
      await route.abort();
    };
    await page.route("**/preview", holdTrial);
    await page.keyboard.press("2");
    await admittedTrial;
    // The render is released first, so its reply is dropped by the yield
    // while the trial is still in flight, and the wait outlives the pump.
    hold.release();
    const terminals = await hold.receipts();
    // The render's reply must have been dropped and the mark raised before
    // the trial ends, or the row would only test the pump's own honour after
    // its loop. Wait on the page's own state, not on transport timing.
    await page.waitForFunction(() => {
      const vp = activeViewport();
      return vp.owedDraw === true && !vp.mainBusy && vp.trialInFlight !== null;
    }, null, { timeout: 8000 });
    releaseTrial();
    await page.waitForFunction((wanted) => document.getElementById("sentence").textContent === wanted, FETCH_REFUSAL, { timeout: 8000 });
    await page.unroute("**/preview", holdTrial);
    await settled(page);
    const after = await sample(page);
    const state = await page.evaluate(() => {
      const vp = activeViewport();
      return { viewIndex: vp.viewIndex, painted: vp.paintedImage === currentImage(vp) };
    });
    const sentence = await page.evaluate(() => document.getElementById("sentence").textContent);
    return { ...after, state, sentence, held: hold.entries.length, refused, tuple, terminals };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([
    async () => { if (hold) await hold.dispose(); },
    () => { if (releaseTrial) releaseTrial(); },
    () => browser.close(),
  ], primary); }
}

export function owedDrawAfterRefusalWithTrialHeldProblems(seen) {
  const problems = receiptProblems(seen);
  if (seen.held !== 1) problems.push(`the held step case held ${seen.held} requests, wanted the one header-less preview of ct-1`);
  if (seen.refused < 1) problems.push("the Lung trial held across the render's release was never refused");
  if (!seen.state || seen.state.viewIndex !== 1 || !seen.state.painted) {
    problems.push(`the viewport names view ${JSON.stringify(seen.state && seen.state.viewIndex)} but paints another image: the trial held across the release ended in the refusal exit and nothing re-issued the owed draw, so the old frame stayed on screen`);
  }
  const corner = String(seen.corner || "").split("\n")[0];
  if (!corner.startsWith("WW 400  WL 40  WINDOW1") || seen.soft !== EXPECTED[3].soft || seen.lung !== EXPECTED[3].lung) {
    problems.push(`after the refusal the corner is ${JSON.stringify(corner)} with greys ${seen.soft} and ${seen.lung}, wanted the stepped-to frame at the committed file window with ${EXPECTED[3].soft} and ${EXPECTED[3].lung}`);
  }
  if (seen.sentence !== FETCH_REFUSAL) problems.push(`the refusal sentence did not stand beside the repaint: ${JSON.stringify(seen.sentence)}`);
  return problems;
}


// AC6. A linked target's copied reply held, the source commits a newer
// window, released. The target shows the newer window and the held reply is
// dropped. The aborted variant refuses the target's copied replies: the
// target keeps its own window, corner and greys, and the source's sentence
// is untouched, because the refusal notice is written only in the active
// cell (D6). The copied key is a miss on the target, because the fixture's
// two files have distinct serials (D8). The source's choices are presets
// (keys 3 and 2), and the routed copy of a preset source sends the target
// the preset token, whose request carries X-Ocelli-Window-Preset and no
// centre or width header (review pass 1, D3), so the holds and waits pin
// the preset shape, never a numeric override.
export async function observeHeldLinkTargetThenNewer(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await openLinkedPair(page);
    const targetTuple = await cellTuple(page, 1);
    // The ordering half: the target's Bone copy held, the source commits
    // Lung, the Lung copy goes through, and the release drops the held one.
    // A neighbour prefetch for the target sends the same preset header as
    // the copy, so the hold may catch both, and the row asserts at least
    // one held request, never exactly one.
    const boneTuple = { ...targetTuple, preset: "bone" };
    let ordering = null;
    let hold = null;
    try {
      hold = await holdRequests(page, boneTuple);
      await page.keyboard.press("3");
      await hold.admitted;
      await page.keyboard.press("2");
      await page.waitForFunction(() => {
        const vp = viewports[1];
        return vp.activePreset === "lung" && !vp.mainBusy;
      }, null, { timeout: 8000 });
      hold.release();
      const terminals = await hold.receipts();
      await settled(page);
      const held = await page.evaluate(() => {
        const vp = viewports[1];
        const canvas = vp.dom.canvas;
        return { corner: vp.dom.cell.querySelector(".overlay.br").textContent, soft: canvas.getContext("2d").getImageData(24, 16, 1, 1).data[0], lung: canvas.getContext("2d").getImageData(8, 16, 1, 1).data[0], fault: vp.dom.fault.hidden ? "" : vp.dom.fault.textContent };
      });
      ordering = { ...held, held: hold.entries.length, terminals };
    } finally { if (hold) await hold.dispose(); }
    // The aborted half: a fresh page, the target's copied replies refused.
    const page2 = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    await armPassthroughRoute(page2);
    await page2.goto(url);
    await page2.locator("#folder").setInputFiles(folder);
    await page2.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await openLinkedPair(page2);
    const targetTuple2 = await cellTuple(page2, 1);
    let refused = 0;
    const abortRoute = async (route) => {
      const request = route.request();
      if (new URL(request.url()).pathname === "/preview" && request.headers()["x-ocelli-file"] === targetTuple2.file &&
        request.headers()["x-ocelli-window-preset"] !== undefined) {
        refused += 1;
        await route.abort();
        return;
      }
      await route.continue();
    };
    await page2.route("**/preview", abortRoute);
    // The pointer rests over the Link menu's item after openLinkedPair, and
    // showSentence reads the hover sentence first, so the hover sentence
    // outranks the sentence this half compares. The pointer moves off the
    // toolbar before either read, so both reads name the tool's own sentence
    // and the comparison tests the refusal-notice guard alone (D6).
    await page2.mouse.move(700, 500);
    await page2.waitForTimeout(150);
    const sentenceBefore = await page2.evaluate(() => document.getElementById("sentence").textContent);
    await page2.keyboard.press("3");
    await page2.waitForFunction(() => {
      const vp = viewports[0];
      return vp.activePreset === "bone" && !vp.mainBusy;
    }, null, { timeout: 8000 });
    // The wait is the Node-side refusal counter reaching 1, the page's own
    // terminal event for the first committed copy's refused request, never a
    // sleep (review pass 3, S1).
    const firstRefusalDeadline = Date.now() + 8000;
    while (refused < 1) {
      if (Date.now() > firstRefusalDeadline) throw new Error("the first committed copy was never refused");
      await page2.waitForTimeout(50);
    }
    await page2.keyboard.press("2");
    await page2.waitForFunction(() => {
      const vp = viewports[0];
      return vp.activePreset === "lung" && !vp.mainBusy;
    }, null, { timeout: 8000 });
    // The same shape for the second commit: the counter reaches 2, so the
    // unroute cannot land before the second copy's refusal (review pass 3, S1).
    const secondRefusalDeadline = Date.now() + 8000;
    while (refused < 2) {
      if (Date.now() > secondRefusalDeadline) throw new Error("the second committed copy was never refused");
      await page2.waitForTimeout(50);
    }
    await page2.unroute("**/preview", abortRoute);
    await settled(page2);
    const kept = await page2.evaluate(() => {
      const vp = viewports[1];
      const canvas = vp.dom.canvas;
      return { corner: vp.dom.cell.querySelector(".overlay.br").textContent, soft: canvas.getContext("2d").getImageData(24, 16, 1, 1).data[0], lung: canvas.getContext("2d").getImageData(8, 16, 1, 1).data[0], fault: vp.dom.fault.hidden ? "" : vp.dom.fault.textContent, override: vp.overrideWindow, preset: vp.activePreset };
    });
    const sentence = await page2.evaluate(() => document.getElementById("sentence").textContent);
    return { ordering, aborted: { ...kept, refused, sentence, sentenceBefore }, targetTuple, targetTuple2 };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([() => browser.close()], primary); }
}

export function heldLinkTargetThenNewerProblems(seen) {
  const problems = [];
  const ordering = seen.ordering;
  if (ordering.held < 1) problems.push("the ordering half held no copied request");
  problems.push(...receiptProblems(ordering));
  const corner = String(ordering.corner || "").split("\n")[0];
  // The copied Lung preset names its own word, never manual: the target's
  // window arrived as a preset token, and the corner names the preset.
  if (!corner.startsWith("WW 1500  WL -600  Lung") || ordering.soft !== 236 || ordering.lung !== 94) {
    problems.push(`the target shows ${JSON.stringify(corner)} with greys ${ordering.soft} and ${ordering.lung}, wanted the newer Lung copy with 236 and 94`);
  }
  if (ordering.fault) problems.push(`the ordering half left the fault ${JSON.stringify(ordering.fault)}`);
  const aborted = seen.aborted;
  if (aborted.refused < 1) problems.push("the aborted half never refused a copied request");
  const keptCorner = String(aborted.corner || "").split("\n")[0];
  if (!keptCorner.startsWith("WW 400  WL 40") || aborted.soft !== 128 || aborted.lung !== 0) {
    problems.push(`the refused target shows ${JSON.stringify(keptCorner)} with greys ${aborted.soft} and ${aborted.lung}, wanted its own WINDOW1 line with 128 and 0`);
  }
  if (aborted.override || aborted.preset) problems.push("the refused target's state names a copied window");
  if (aborted.fault) problems.push(`the aborted half left the fault ${JSON.stringify(aborted.fault)}`);
  if (aborted.sentence !== aborted.sentenceBefore) problems.push(`the source's sentence moved from ${JSON.stringify(aborted.sentenceBefore)} to ${JSON.stringify(aborted.sentence)}`);
  return problems;
}

// AC10. After the pointer stops, the last live paint names the final draft.
// The drag pixels are fixed client deltas, plus 50 in x and minus 40 in y,
// from the settled file window, origin 40 and 400 so the speed is 2, giving
// the final draft pair centre 120 and width 500. Under
// PS3.3 C.11.2.1.2.1, c' 119.5 and w' 499, HU 40 draws 87 and HU -800
// clamps to 0, so the last record is [0, 87]. GREEN on old and new source
// alike, this row pins the guarantee the dropped stale-draft check would
// have broken (D2).
export async function observeFinalLivePaint(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.addInitScript(LIVE_PROBE);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    // The W/L tool, so the drag is a window choice and not a scroll drag
    // (review pass 1, D1). One drag from the file window: origin 40 and 400.
    await page.keyboard.press("w");
    await dragBy(page, 50, -40);
    await settleLive(page);
    const paints = await page.evaluate(() => window.__f280Live.slice());
    await page.mouse.up();
    await settled(page);
    const final = await sample(page);
    return { paints, final };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([() => browser.close()], primary); }
}

export function finalLivePaintProblems(seen) {
  const problems = [];
  if (!Array.isArray(seen.paints) || !seen.paints.length) return ["the live probe recorded no paints"];
  const last = seen.paints[seen.paints.length - 1];
  if (last[0] !== 0 || last[1] !== 87) {
    problems.push(`the last live paint recorded ${JSON.stringify(last)}, wanted the final draft pair 120 and 500 at greys 0 and 87`);
  }
  return problems.concat(dragCornerProblems(seen.final, { word: "manual", center: 120, width: 500, soft: 87, lung: 0 }));
}

// AC12. A refused drag commit leaves the state and the shown image alone
// and names the refusal in the sentence line. After the refused reply the
// viewport is repainted from its committed state, so the pre-drag window
// returns to the screen under the repaint option, and a valid retry then
// draws the drag window. The first drag settles so the pre-drag grey is
// cached and the repaint is a hit (S2, D8).
export async function observeRefusedDragCommit(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    // The W/L tool, so the drags below are window choices and not scroll
    // drags (review pass 1, D1). The first drag settles so the pre-drag
    // grey is cached and the repaint is a hit (S2, D8). The second drag
    // starts from the committed 80 and 460, so its pair is 172 and 575
    // (D2), and the retry lands on the same pair from the repainted state.
    await page.keyboard.press("w");
    await dragBy(page, 30, -20);
    await page.mouse.up();
    await settled(page);
    const preDrag = await sample(page);
    await dragBy(page, 50, -40);
    await settleLive(page);
    const tuple = await cellTuple(page, 0, { preset: "", windowIndex: "", center: "172", width: "575" });
    let refused = 0;
    const abortRoute = async (route) => {
      if (heldRequestMatches(route.request(), tuple)) { refused += 1; await route.abort(); return; }
      await route.continue();
    };
    await page.route("**/preview", abortRoute);
    await page.mouse.up();
    await page.waitForFunction((wanted) => document.getElementById("sentence").textContent === wanted, FETCH_REFUSAL, { timeout: 8000 });
    await page.unroute("**/preview", abortRoute);
    await settled(page);
    const refusedState = await sample(page);
    const sentence = await page.evaluate(() => document.getElementById("sentence").textContent);
    // A valid retry of the same drag draws the drag window.
    await dragBy(page, 50, -40);
    await page.mouse.up();
    await settled(page);
    const retried = await sample(page);
    return { preDrag, refused, refusedState, sentence, retried };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([() => browser.close()], primary); }
}

export function refusedDragCommitProblems(seen) {
  const problems = [];
  if (seen.refused !== 1) problems.push(`the refused commit caught ${seen.refused} requests, wanted the one commit`);
  problems.push(...dragCornerProblems(seen.preDrag, { word: "manual", center: 80, width: 460, soft: 106, lung: 0 }));
  problems.push(...dragCornerProblems(seen.refusedState, { word: "manual", center: 80, width: 460, soft: 106, lung: 0 }));
  if (seen.sentence !== FETCH_REFUSAL) problems.push(`the refused drag said ${JSON.stringify(seen.sentence)}, wanted the page's sentence for the refused trial`);
  if (seen.refusedState.fault) problems.push(`the refused drag left the fault ${JSON.stringify(seen.refusedState.fault)}`);
  problems.push(...dragCornerProblems(seen.retried, { word: "manual", center: 172, width: 575, soft: 69, lung: 0 }));
  return problems;
}

// AC13. A preset trial held across an invert press ends with the preset
// window drawn inverted. RED on the old source and GREEN after (review
// pass 2, S2): on the old source the trial fetched under the pump's abort
// signal, and every showIndex aborts that signal, so the invert press's
// own draw dropped the held trial as an AbortError. After the trial
// carried its own abort controller the commit rule has no invert term and
// the invert handler bumps no epoch, and the row is a regression pin for
// the composition. The inverted golds are
// derived under N3 from the unrounded LINEAR y of Bone, centre 300 width
// 1500, which is 83.356 at HU 40 and clamps to 0.000 at HU -800; INVERSE of
// PS3.3 C.11.6 maps through 255 minus y and display_index addresses the
// largest n with n <= y' + 0.5, giving 172 and 255.
export async function observeInvertDuringHeldTrial(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    const tuple = await cellTuple(page, 0, { preset: "bone" });
    hold = await holdRequests(page, tuple);
    await page.keyboard.press("3");
    await hold.admitted;
    await page.keyboard.press("i");
    await page.waitForFunction(() => activeViewport().invert === true && !activeViewport().mainBusy, null, { timeout: 8000 });
    hold.release();
    const terminals = await hold.receipts();
    await settled(page);
    // The committed Bone window drawn inverted: 172 and 255, not the
    // uninverted 83 and 0.
    await settleHeld(page, { word: EXPECTED[2].word, soft: 172, lung: 255 });
    const inverted = await sample(page);
    const state = await page.evaluate(() => ({ invert: activeViewport().invert, preset: activeViewport().activePreset }));
    return { ...(inverted), state, held: hold.entries.length, tuple, terminals };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (hold) await hold.dispose(); }, () => browser.close()], primary); }
}

export function invertDuringHeldTrialProblems(seen) {
  const problems = receiptProblems(seen);
  if (seen.held !== 1) problems.push(`the held Bone trial held ${seen.held} requests, wanted one`);
  if (!seen.state || seen.state.invert !== true || seen.state.preset !== "bone") {
    problems.push(`the trial did not compose with the invert: ${JSON.stringify(seen.state)}`);
  }
  const corner = String(seen.corner || "").split("\n")[0];
  if (!corner.startsWith("WW 1500  WL 300  Bone")) problems.push(`the corner reads ${JSON.stringify(corner)}, wanted the Bone line`);
  // The inverted greys 172 and 255, derived under N3 in this file's header.
  if (seen.soft !== 172 || seen.lung !== 255) {
    problems.push(`the inverted greys are ${seen.soft} and ${seen.lung}, wanted 172 and 255`);
  }
  return problems;
}

// AC16. A held preset trial, then ArrowDown, then release: the new slice
// shows the chosen window, corner and greys 83 and 0 (key 3, Bone). RED on
// the old source, where the commit rule's viewIndex term dropped the
// choice. The drag arm: the first drag settles at 80 and 460, and the
// second drag of AC10's deltas starts from it, so its pair is 172 and 575
// with greys 69 and 0 (D2), armed after the live settles with held === 1,
// ArrowDown, release, the new slice at the dragged pair. GREEN on the old
// source, where the direct write committed at the gesture and survived the
// move, and GREEN after.
export async function observeHeldChoiceAcrossSlice(url, chromium, folder, receipt = null) {
  const browser = await chromium.launch({ headless: true });
  let primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    // The preset arm.
    let hold = null;
    let presetArm;
    try {
      const tuple = await cellTuple(page, 0, { preset: "bone" });
      hold = await holdRequests(page, tuple);
      await page.keyboard.press("3");
      await hold.admitted;
      await page.keyboard.press("ArrowDown");
      await settleHeld(page, EXPECTED[3]);
      hold.release();
      const terminals = await hold.receipts();
      await settled(page);
      await settleHeld(page, EXPECTED[2]);
      presetArm = { ...(await sample(page)), held: hold.entries.length, tuple, terminals };
    } finally { if (hold) await hold.dispose(); }
    // The drag arm. ArrowUp returns to the first slice. The preset arm's
    // committed choice is the viewport's (D1) and survives the move, so
    // without a reset the drag origin here is the committed Bone pair
    // 300 and 1500, and the plan's "from the settled file window, origin
    // 40 and 400" could never hold. Reset returns the viewport to the file
    // window first: the reset's own trial is a cache hit and issues no
    // request, so the hold below still catches the one commit. The W/L
    // tool makes the drags window choices and not scroll drags (review
    // pass 1, D1). The first drag settles, and the second starts from the
    // committed 80 and 460, so its speed is 2.3 and its pair is 172 and
    // 575 (D2).
    await page.keyboard.press("ArrowUp");
    await settled(page);
    await viewerAction(page.locator("#reset"), "click");
    await settleHeld(page, EXPECTED[3]);
    await settled(page);
    await receipt?.reach(page);
    await page.keyboard.press("w");
    await dragBy(page, 30, -20);
    await page.mouse.up();
    await settled(page);
    const initial = receipt && await captureLocalWindowFrame(page);
    let hold2 = null;
    let dragArm;
    try {
      await dragBy(page, 50, -40);
      await settleLive(page);
      const tuple = await cellTuple(page, 0, { preset: "", windowIndex: "", center: "172", width: "575" });
      hold2 = await holdRequests(page, tuple);
      await page.mouse.up();
      await hold2.admitted;
      if (hold2.entries.length !== 1) throw new Error(`the drag arm held ${hold2.entries.length} requests, wanted the one commit`);
      await page.keyboard.press("ArrowDown");
      // While the commit is held the new slice shows the first drag's
      // committed pair 80 and 460, greys 106 and 0.
      await settleHeld(page, { word: "manual", soft: 106, lung: 0 });
      const held = receipt && await captureLocalWindowFrame(page);
      const nativePreview = receipt && captureLocalPreview(page, url, held);
      hold2.release();
      const terminals = await hold2.receipts();
      await settled(page);
      const want = { word: "manual", center: 172, width: 575, soft: 69, lung: 0 };
      await page.waitForFunction((w) => {
        const cell = document.querySelector(".cell.active");
        const line = (cell.querySelector(".overlay.br").textContent || "").split("\n")[0];
        return line.startsWith(`WW ${w.width}  WL ${w.center}  ${w.word}`);
      }, want, { timeout: 8000 });
      dragArm = { ...(await sample(page)), held: hold2.entries.length, tuple, terminals };
      if (receipt) {
        const native = await nativePreview;
        const settled = await captureLocalWindowFrame(page);
        const [oldTerminal] = terminals;
        receipt.settle({ initial, held, settled, native,
          oldRequest: localPreviewRequest(hold2.entries[0].request),
          oldTerminal: { kind: oldTerminal.kind, ...(oldTerminal.kind === "completed" && { status: oldTerminal.status }) } });
      }
    } finally { if (hold2) await hold2.dispose(); }
    return { presetArm, dragArm };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([() => browser.close()], primary); }
}

export function heldChoiceAcrossSliceProblems(seen) {
  const problems = [];
  problems.push(...receiptProblems(seen.presetArm));
  if (seen.presetArm.held !== 1) problems.push(`the preset arm held ${seen.presetArm.held} requests, wanted one`);
  problems.push(...dragCornerProblems(seen.presetArm, { word: EXPECTED[2].word, center: 300, width: 1500, soft: EXPECTED[2].soft, lung: EXPECTED[2].lung }));
  problems.push(...receiptProblems(seen.dragArm));
  if (seen.dragArm.held !== 1) problems.push(`the drag arm held ${seen.dragArm.held} requests, wanted the one commit`);
  problems.push(...dragCornerProblems(seen.dragArm, { word: "manual", center: 172, width: 575, soft: 69, lung: 0 }));
  return problems;
}

// AC17. A linked copy carries only the window. The target's invert is
// pressed by hand, a Bone copy commits in the target, and the target keeps
// the user's invert under the copied window: greys 172 and 255, the
// inverted gold derived under N3. The source's choice is the Bone preset
// (key 3), and the routed copy sends the target the preset token, so the
// target's committed state is activePreset bone with no override and the
// corner names the preset word (review pass 1, D3). GREEN on the old source
// for invert (today's copy already carries none), the row pins D7 against
// regression.
export async function observeCopyKeepsTargetInvert(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await openLinkedPair(page);
    await page.locator('.cell[data-cell="1"]').click();
    await page.keyboard.press("i");
    await page.waitForFunction(() => viewports[1].invert === true && !viewports[1].mainBusy, null, { timeout: 8000 });
    await page.locator('.cell[data-cell="0"]').click();
    await page.keyboard.press("3");
    await page.waitForFunction(() => viewports[1].activePreset === "bone" && !viewports[1].mainBusy, null, { timeout: 8000 });
    await settled(page);
    const cells = await page.evaluate(() => viewports.slice(0, 2).map((vp) => ({
      invert: vp.invert,
      override: vp.overrideWindow && { ...vp.overrideWindow },
      preset: vp.activePreset,
      corner: vp.dom.cell.querySelector(".overlay.br").textContent,
      soft: vp.dom.canvas.getContext("2d").getImageData(24, 16, 1, 1).data[0],
      lung: vp.dom.canvas.getContext("2d").getImageData(8, 16, 1, 1).data[0],
      fault: vp.dom.fault.hidden ? "" : vp.dom.fault.textContent,
      rotation: vp.rotation,
      zoomMode: vp.zoomMode,
    })));
    return { cells };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([() => browser.close()], primary); }
}

export function copyKeepsTargetInvertProblems(seen) {
  const problems = [];
  if (!Array.isArray(seen.cells) || seen.cells.length !== 2) return problems.concat("the copy control needs two cells");
  const [source, target] = seen.cells;
  for (const [name, cell] of [["source", source], ["target", target]]) {
    if (cell.fault) problems.push(`the ${name} left the fault ${JSON.stringify(cell.fault)}`);
  }
  if (source.invert !== false) problems.push("the source's invert moved");
  // The copy of a preset source arrives as the preset token, so the
  // target's committed state is activePreset bone and no override.
  if (target.preset !== "bone" || target.override !== null) {
    problems.push(`the target's copied state is ${JSON.stringify({ preset: target.preset, override: target.override })}, wanted the Bone preset with no override`);
  }
  if (target.invert !== true) problems.push("the copy wrote the target's invert, which travels with no copy (D7)");
  const corner = String(target.corner || "").split("\n")[0];
  if (!corner.startsWith("WW 1500  WL 300  Bone")) problems.push(`the target's corner reads ${JSON.stringify(corner)}, wanted the copied Bone line`);
  if (target.soft !== 172 || target.lung !== 255) {
    problems.push(`the target's greys are ${target.soft} and ${target.lung}, wanted the user's invert kept at 172 and 255`);
  }
  if (target.rotation !== 0 || target.zoomMode !== "fit") problems.push("the copy carried non-window state beside the window (D7)");
  return problems;
}

// AC20. A drag in A whose commit reply is held, a click on B before the
// reply lands, the release. A commits, and B's copied request carries A's
// pair and function, because the entry point captured that A was the active
// cell at gesture time (D10). The copy is sent when the drag ends, at the
// commit, and a commit that read the live active cell instead would drop
// it, which is the regression this control pins.
export async function observeCopySurvivesFocusChange(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let hold = null, primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await openLinkedPair(page);
    // The W/L tool, so the drags are window choices and not scroll drags
    // (review pass 1, D1). The first drag settles at 80 and 460, and the
    // second starts from it, so its pair is 172 and 575 (D2).
    await page.keyboard.press("w");
    await dragBy(page, 30, -20);
    await page.mouse.up();
    await settled(page);
    // The target's requests with a numeric window, recorded by header and
    // filtered to the target's file id. The copy is sent when the drag ends,
    // at the commit (the plan's copy trigger, D7 with D10), so A's own live
    // trials, which carry A's file and A's live drafts, are not copies and
    // are not asserted.
    const targetTuple = await cellTuple(page, 1);
    const copied = [];
    page.on("request", (request) => {
      const headers = request.headers();
      if (new URL(request.url()).pathname === "/preview" && headers["x-ocelli-file"] === targetTuple.file && headers["x-ocelli-window-center"] !== undefined) {
        copied.push({ file: headers["x-ocelli-file"], center: headers["x-ocelli-window-center"], width: headers["x-ocelli-window-width"], fn: headers["x-ocelli-window-function"] });
      }
    });
    await dragBy(page, 50, -40);
    await settleLive(page);
    const tuple = await cellTuple(page, 0, { preset: "", windowIndex: "", center: "172", width: "575" });
    hold = await holdRequests(page, tuple);
    await page.mouse.up();
    await hold.admitted;
    // The focus change lands before the reply.
    await page.locator('.cell[data-cell="1"]').click();
    hold.release();
    const terminals = await hold.receipts();
    await settled(page);
    const states = await page.evaluate(() => viewports.slice(0, 2).map((vp) => ({
      corner: vp.dom.cell.querySelector(".overlay.br").textContent,
      override: vp.overrideWindow && { ...vp.overrideWindow },
      soft: vp.dom.canvas.getContext("2d").getImageData(24, 16, 1, 1).data[0],
      lung: vp.dom.canvas.getContext("2d").getImageData(8, 16, 1, 1).data[0],
      fault: vp.dom.fault.hidden ? "" : vp.dom.fault.textContent,
    })));
    return { copied, states, held: hold.entries.length, tuple, targetTuple, terminals };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([async () => { if (hold) await hold.dispose(); }, () => browser.close()], primary); }
}

export function copySurvivesFocusChangeProblems(seen) {
  const problems = [];
  problems.push(...receiptProblems(seen));
  if (seen.held !== 1) problems.push(`the held commit caught ${seen.held} requests, wanted one`);
  const [source, target] = seen.states;
  problems.push(...dragCornerProblems(source, { word: "manual", center: 172, width: 575, soft: 69, lung: 0 }));
  const targetTupleFile = seen.targetTuple.file;
  const copied = seen.copied.filter((request) => request.file === targetTupleFile);
  if (!copied.length) problems.push("no copied request reached the target after the focus change, so the commit read the live active cell (D10)");
  for (const request of copied) {
    if (request.center !== "172" || request.width !== "575" || request.fn !== "LINEAR") {
      problems.push(`the copied request carried ${JSON.stringify(request)}, wanted A's committed pair 172 and 575 LINEAR`);
    }
  }
  if (target.fault) problems.push(`the target left the fault ${JSON.stringify(target.fault)}`);
  return problems;
}

// The round-3 arms. The retained colour kind is the last drawable
// destination's, so window fields and invert survive ordinary scroll
// through an unreadable slice in both directions, a genuine mono/colour
// transition clears them once, and Reset on the unreadable frame clears
// them under its own guard.
export async function observeKindTransitions(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("3 series."));
    await settled(page);
    const state = (cell) => page.evaluate((at) => {
      const vp = viewports[at];
      return {
        override: vp.overrideWindow && { ...vp.overrideWindow },
        preset: vp.activePreset,
        index: vp.windowIndex,
        invert: vp.invert,
        choice: vp.windowChoice || 0,
        fault: vp.dom.fault.hidden ? "" : vp.dom.fault.textContent,
      };
    }, cell);
    // Arm 1, colour -> undrawable -> colour. A drag override and the invert
    // survive ordinary scroll in both directions. The W/L tool first
    // (review pass 1, D1), and the drag's origin is read from the viewport
    // before the drag, because dragWindow reads the shown window first and
    // an RGB frame's reported pair decides the speed (review pass 1, S5).
    await page.locator("#series-list button", { hasText: "#1" }).click();
    await page.waitForFunction(() => currentImage(activeViewport())?.info.colour === true && !activeViewport().mainBusy, null, { timeout: 8000 });
    const colourOrigin = await page.evaluate(() => {
      const drag = dragWindow(activeViewport());
      return { center: drag.center, width: drag.width };
    });
    await page.keyboard.press("w");
    await dragBy(page, 50, -40);
    await page.mouse.up();
    await settled(page);
    await page.keyboard.press("i");
    await settled(page);
    const colourStart = await state(0);
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction(() => !activeViewport().dom.fault.hidden, null, { timeout: 8000 });
    const undrawable1 = await state(0);
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction(() => currentImage(activeViewport())?.info.colour === true && activeViewport().dom.fault.hidden, null, { timeout: 8000 });
    await settled(page);
    const colourEnd = await state(0);
    await page.keyboard.press("ArrowUp");
    await page.waitForFunction(() => !activeViewport().dom.fault.hidden, null, { timeout: 8000 });
    await page.keyboard.press("ArrowUp");
    await settled(page);
    const colourBack = await state(0);
    // Arm 2, mono -> undrawable -> mono. The same-kind recovery.
    await page.locator("#series-list button", { hasText: "#2" }).click();
    await page.waitForFunction(() => currentImage(activeViewport())?.info.monochrome === true && !activeViewport().mainBusy, null, { timeout: 8000 });
    await page.keyboard.press("3");
    await settled(page);
    const monoStart = await state(0);
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction(() => !activeViewport().dom.fault.hidden, null, { timeout: 8000 });
    const undrawable2 = await state(0);
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction(() => currentImage(activeViewport())?.info.monochrome === true && activeViewport().dom.fault.hidden, null, { timeout: 8000 });
    await settled(page);
    const monoEnd = await state(0);
    // Arm 3, mono -> undrawable -> colour. The genuine kind change clears.
    await page.locator("#series-list button", { hasText: "#3" }).click();
    await page.waitForFunction(() => currentImage(activeViewport())?.info.monochrome === true && !activeViewport().mainBusy, null, { timeout: 8000 });
    await page.keyboard.press("3");
    await settled(page);
    const mixedStart = await state(0);
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction(() => !activeViewport().dom.fault.hidden, null, { timeout: 8000 });
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction(() => currentImage(activeViewport())?.info.colour === true && activeViewport().dom.fault.hidden, null, { timeout: 8000 });
    await settled(page);
    const mixedEnd = await state(0);
    // Arm 4, Reset on the unreadable frame clears the fields and bumps.
    await page.keyboard.press("ArrowUp");
    await page.waitForFunction(() => !activeViewport().dom.fault.hidden, null, { timeout: 8000 });
    const beforeReset = await state(0);
    await viewerAction(page.locator("#reset"), "click");
    await settled(page);
    const afterReset = await state(0);
    return { colourOrigin, colourStart, undrawable1, colourEnd, colourBack,
      monoStart, undrawable2, monoEnd, mixedStart, mixedEnd, beforeReset, afterReset };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([() => browser.close()], primary); }
}

export function kindTransitionsProblems(seen) {
  const problems = [];
  // The drag pair, derived from the origin the viewport reported before the
  // drag (review pass 1, S5) through the page's own mapping: the speed is
  // max(0.5, width / 200), plus 50 in x widens by 50 * speed, minus 40 in y
  // raises the centre by 40 * speed, and the round is to two decimals. The
  // reported origin travels as text, the shown width is the widthText the
  // reply named, and the page converts its own drag origin with Number
  // before the same arithmetic, so the conversion happens here before the
  // mapping and the mapping arithmetic stays this comment's, never the
  // page's.
  const speed = Math.max(0.5, Number(seen.colourOrigin.width) / 200);
  const wantCentre = Math.round((Number(seen.colourOrigin.center) + 40 * speed) * 100) / 100;
  const wantWidth = Math.round((Number(seen.colourOrigin.width) + 50 * speed) * 100) / 100;
  for (const [name, step] of [["colour end", seen.colourEnd], ["colour back", seen.colourBack]]) {
    if (!step.override || step.override.center !== wantCentre || step.override.width !== wantWidth) {
      problems.push(`the ${name} lost the drag override: ${JSON.stringify(step.override)}, wanted centre ${wantCentre} and width ${wantWidth} from the reported origin ${JSON.stringify(seen.colourOrigin)}`);
    }
    if (step.invert !== true) problems.push(`the ${name} lost the user's invert`);
  }
  if (seen.undrawable1.fault === "" || seen.undrawable1.choice <= seen.colourStart.choice) {
    problems.push("the unreadable colour slice did not show its fault or did not bump the epoch");
  }
  for (const [name, step] of [["mono end", seen.monoEnd]]) {
    if (step.preset !== "bone") problems.push(`the ${name} lost the Bone preset through the unreadable slice`);
    if (step.invert !== false) problems.push(`the ${name} moved the invert`);
  }
  if (seen.mixedEnd.preset !== null || seen.mixedEnd.override !== null || seen.mixedEnd.index !== 0) {
    problems.push(`the genuine kind change kept state: ${JSON.stringify({ preset: seen.mixedEnd.preset, override: seen.mixedEnd.override, index: seen.mixedEnd.index })}`);
  }
  if (seen.beforeReset.choice == null || seen.afterReset.choice <= seen.beforeReset.choice) {
    problems.push("Reset on the unreadable frame did not bump the choice epoch");
  }
  if (seen.afterReset.preset !== null || seen.afterReset.override !== null || seen.afterReset.index !== 0) {
    problems.push(`Reset on the unreadable frame left window state: ${JSON.stringify({ preset: seen.afterReset.preset, override: seen.afterReset.override, index: seen.afterReset.index })}`);
  }
  return problems;
}

function writeKindFolder(folder) {
  // Three series for the retained-kind arms. Each middle slice is the
  // deliberately inconsistent RGB-with-one-sample pixel module of
  // PS3.3 C.7.6.3, which the scanner reports as undrawable.
  const parts = (sop, series, number, instance, photo, samples) => ({
    sop, series, number, instance, modality: "CT", photo, samples,
  });
  writeFileSync(join(folder, "kind-a-0.dcm"), colourSlice({ sop: "2.25.213110", series: "2.25.21311", number: 1, instance: 1 }));
  writeFileSync(join(folder, "kind-a-1.dcm"), slice({
    ...parts("2.25.213111", "2.25.21311", 1, 2, "RGB", 1), centers: "40", widths: "400", explanation: "WINDOW1",
  }));
  writeFileSync(join(folder, "kind-a-2.dcm"), colourSlice({ sop: "2.25.213112", series: "2.25.21311", number: 1, instance: 3 }));
  writeFileSync(join(folder, "kind-b-0.dcm"), slice({
    ...parts("2.25.213120", "2.25.21312", 2, 1, "MONOCHROME2", 1), centers: "40", widths: "400", explanation: "WINDOW1",
  }));
  writeFileSync(join(folder, "kind-b-1.dcm"), slice({
    ...parts("2.25.213121", "2.25.21312", 2, 2, "RGB", 1), centers: "40", widths: "400", explanation: "WINDOW1",
  }));
  writeFileSync(join(folder, "kind-b-2.dcm"), slice({
    ...parts("2.25.213122", "2.25.21312", 2, 3, "MONOCHROME2", 1), centers: "40", widths: "400", explanation: "WINDOW1",
  }));
  writeFileSync(join(folder, "kind-c-0.dcm"), slice({
    ...parts("2.25.213130", "2.25.21313", 3, 1, "MONOCHROME2", 1), centers: "40", widths: "400", explanation: "WINDOW1",
  }));
  writeFileSync(join(folder, "kind-c-1.dcm"), slice({
    ...parts("2.25.213131", "2.25.21313", 3, 2, "RGB", 1), centers: "40", widths: "400", explanation: "WINDOW1",
  }));
  writeFileSync(join(folder, "kind-c-2.dcm"), colourSlice({ sop: "2.25.213132", series: "2.25.21313", number: 3, instance: 3 }));
}

// Review pass 2, D1. showFault resets every tile canvas to 1 by 1, so the
// AC15 skip must find no paintedKey on the tiles a fault blanked. The kind
// fixture's series #2, mono, RGB-with-one-sample, mono, does it in Four
// images: Shift+G paints the two monochrome tiles, ArrowDown onto the
// unreadable slice faults the viewport and resets every tile canvas,
// ArrowUp, and every painted tile is back at width 32 with its gold greys.
// On the pre-repair tree the first tile kept its pre-fault paintedKey, the
// skip suppressed its repaint, and it stayed 1 by 1, so the control goes
// red there. Golds from the header's own derivation: the kind-b slices
// carry WINDOW1, 40 over 400, so HU 40 draws 128 and HU -800 draws 0.
export async function observeKindTilesAcrossFault(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  let primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("3 series."));
    await page.locator("#series-list button", { hasText: "#2" }).click();
    await page.waitForFunction(() => currentImage(activeViewport())?.info.monochrome === true && !activeViewport().mainBusy, null, { timeout: 8000 });
    await settled(page);
    await page.keyboard.press("Shift+G");
    await page.waitForFunction(() => activeViewport().tileMode === true, null, { timeout: 8000 });
    await page.waitForFunction(() => {
      const canvases = Array.from(document.querySelectorAll(".cell.active .tiles canvas"));
      return canvases[0]?.width === 32 && canvases[2]?.width === 32;
    }, null, { timeout: 8000 });
    const before = await readKindTiles(page);
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction(() => !activeViewport().dom.fault.hidden, null, { timeout: 8000 });
    const faulted = await readKindTiles(page);
    await page.keyboard.press("ArrowUp");
    await page.waitForFunction(() => activeViewport().dom.fault.hidden, null, { timeout: 8000 });
    try {
      await page.waitForFunction(() => {
        const canvases = Array.from(document.querySelectorAll(".cell.active .tiles canvas"));
        return canvases[0]?.width === 32 && canvases[2]?.width === 32;
      }, null, { timeout: 8000 });
    } catch {
      // A timeout here is the defect itself, so the error carries the
      // page's own widths instead of a bare Playwright timeout.
      const state = await page.evaluate(() => ({
        widths: Array.from(document.querySelectorAll(".cell.active .tiles canvas")).map((node) => node.width),
        fault: activeViewport().dom.fault.hidden ? "" : activeViewport().dom.fault.textContent,
      }));
      throw new Error(`the faulted tiles never repainted after the scroll back: ${JSON.stringify(state)}`);
    }
    const recovered = await readKindTiles(page);
    return { before, faulted, recovered };
  } catch (error) { primary = { error }; throw error; }
  finally { await heldCleanup([() => browser.close()], primary); }
}

export function kindTilesAcrossFaultProblems(seen) {
  const problems = [];
  // The pre-fault draw: tiles 1 and 3 painted at WINDOW1, 40 over 400,
  // grey 128 and 0. Tile 2 is the unreadable slice and tile 4 has no
  // image, so both stay 1 by 1 with no grey.
  for (const [index, tile] of seen.before.entries()) {
    const painted = index === 0 || index === 2;
    if (painted && (tile.width !== 32 || tile.soft !== 128 || tile.lung !== 0)) {
      problems.push(`before the fault, tile ${index + 1} showed width ${tile.width}, grey ${tile.soft} and ${tile.lung}, wanted width 32 with 128 and 0`);
    }
    if (!painted && tile.width !== 1) {
      problems.push(`before the fault, tile ${index + 1} painted at width ${tile.width}, wanted the 1 by 1 blank`);
    }
  }
  if (seen.faulted.some((tile) => tile.width !== 1)) {
    problems.push(`the fault left tile widths ${JSON.stringify(seen.faulted.map((tile) => tile.width))}, wanted every canvas reset to 1 by 1`);
  }
  for (const [index, tile] of seen.recovered.entries()) {
    if (index === 1 || index === 3) {
      if (tile.width !== 1) problems.push(`after the fault, tile ${index + 1} painted at width ${tile.width}, wanted the 1 by 1 blank`);
      continue;
    }
    if (tile.width !== 32 || tile.soft !== 128 || tile.lung !== 0) {
      problems.push(`after the fault, tile ${index + 1} showed width ${tile.width}, grey ${tile.soft} and ${tile.lung}, wanted width 32 with 128 and 0 (the AC15 skip suppressed the repaint, review pass 2, D1)`);
    }
  }
  return problems;
}

// PS3.3 C.11.1, C.11.2.1.2. Stored 1184 -> HU 160. LINEAR 128/256
// gives a 160 impulse on zero. Second slice changes the peak to 80.
async function observeFilters(url, chromium, folder, binary) {
  const browser = await chromium.launch({ headless: true });
  try {
    for (const k of [0, 1]) {
      const file = slice({ sop: "2.25.1270" + k, series: "2.25.127", number: 1,
        instance: k + 1, modality: "CT", centers: "128", widths: "256", explanation: "Impulse" });
      const samples = file.subarray(-2048);
      for (let i = 0; i < 1024; i++) samples.writeUInt16LE(i === 528 ? 1184 - k * 80 : 1024, 2 * i);
      writeFileSync(join(folder, "impulse-" + k + ".dcm"), file);
    }
    const page = await browser.newPage({ viewport: { width: 1440, height: 960 } });
    page.setDefaultTimeout(8000);
    await armPassthroughRoute(page);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    const read = async (code, index = 0) => {
      await page.waitForFunction(([code, index]) => {
        const vp = activeViewport();
        return vp?.paintedImage === currentImage(vp) && vp.viewIndex === index &&
          vp.grey?.filterCode === code && !vp.mainBusy;
      }, [code, index]);
      return page.evaluate(() => {
        const vp = activeViewport();
        if (!vp.dom.canvas.checkVisibility() || vp.viewContext.canvas !== vp.dom.canvas ||
            !vp.dom.fault.hidden) throw new Error("missing local canvas");
        return [16, 17].map(x => Array.from(vp.viewContext.getImageData(x,16,1,1).data));
      });
    };
    const frames = [await read(0)];
    const recordFilters = await observeFilter(page, url, "local", binary);
    for (const kind of [1, 2, 3, 4]) {
      await chooseFilterControl(page, "image-filter", kind);
      frames.push(await read(kind * 256 + 100));
      await page.click("#sidebar-tab-view");
      await chooseFilterControl(page, "filter-strength", 50, true);
      frames.push(await read(kind * 256 + 50));
      await page.click("#ribbon-tab-navigate");
      await page.click("#sidebar-tab-segmentation");
      assert.deepEqual(await read(kind * 256 + 50), frames.at(-1));
      await page.click("#sidebar-tab-view");
      await chooseFilterControl(page, "image-filter", 0);
      assert.deepEqual(await read(0), frames[0]);
      await chooseFilterControl(page, "image-filter", kind, true);
      assert.deepEqual(await read(kind * 256 + 100), frames.at(-2));
      await chooseFilterControl(page, "filter-strength", 50);
      assert.deepEqual(await read(kind * 256 + 50), frames.at(-1));
      await chooseFilterControl(page, "image-filter", 0, true);
      assert.deepEqual(await read(0), frames[0]);
    }
    await chooseFilterControl(page, "image-filter", 2);
    await read(612);
    // The preset owns a separate trial signal. A late success must not
    // put filtered pixels back after Off.
    const hold = await holdRequests(page, await cellTuple(page, 0, { preset: "bone" }));
    try {
      await page.evaluate(() => document.activeElement.blur());
      await page.keyboard.press("3");
      await hold.admitted;
      await chooseFilterControl(page, "image-filter", 0);
      assert.deepEqual(await read(0), frames[0]);
      hold.release();
      await hold.receipts();
      await settled(page);
      assert.deepEqual(await read(0), frames[0]);
    } finally { await hold.dispose(); }
    await chooseFilterControl(page, "image-filter", 2);
    await read(612);
    // Hold a previously uncached strength, then change slice and turn off.
    let release;
    const wait = new Promise(resolve => { release = resolve; });
    const admitted = page.waitForRequest(req => req.headers()["x-ocelli-filter"] === "smooth:75");
    await page.route("**/preview", async route => {
      if (route.request().headers()["x-ocelli-filter"] !== "smooth:75") return route.continue();
      const response = await route.fetch();
      await wait;
      await route.fulfill({ response }).catch(() => {});
    });
    try {
      await chooseFilterControl(page, "filter-strength", 75);
      await admitted;
      await chooseFilterControl(page, "image-filter", 0);
      await page.locator("#scrub").press("End");
      frames.push(await read(0,1));
    } finally { release(); }
    await settled(page);
    assert.deepEqual(await read(0,1),frames.at(-1));
    await page.unroute("**/preview");
    // Try an uncached strength so prefetch cannot satisfy the request.
    await chooseFilterControl(page, "image-filter", 1);
    const prior = await read(356, 1);
    await page.route("**/preview", route => route.fulfill({ status: 400, body: "Filter trial refused" }));
    await chooseFilterControl(page, "filter-strength", 25);
    await page.getByText("Filter trial refused", { exact: true }).waitFor();
    assert.deepEqual(await read(356, 1), prior);
    assert.equal(await page.inputValue("#filter-strength"), "100");
    await page.unroute("**/preview");
    await chooseFilterControl(page, "filter-strength", 25);
    const retry = await read(281, 1);
    assert.equal(retry[0][0], 60);
    await viewerAction(page.locator("#layout"), "click");
    await page.locator('#layout-picker [data-columns="2"][data-rows="1"]').click();
    const other = page.locator('.cell[data-cell="1"]');
    await page.locator("#series-list button", { hasText: "#1" }).dragTo(other);
    await other.click();
    await page.locator("#scrub").press("Home");
    assert.deepEqual(await read(0), frames[0]);
    assert.equal(await page.inputValue("#image-filter"), "0");
    await choosePicker(page, other.locator(".interp-select"), "1");
    await page.getByText("Choose Nearest interpolation to filter.", { exact: true }).waitFor();
    assert(await page.locator("#image-filter").isDisabled());
    await page.locator('.cell[data-cell="0"]').click();
    assert.deepEqual(await read(281, 1), retry);
    assert.equal(await page.inputValue("#image-filter"), "1");
    assert.equal(await page.inputValue("#filter-strength"), "25");
    await recordFilters(frames);
  } finally { await browser.close(); }
}

async function main() {
  const { chromium } = await loadPlaywright();
  const runId = process.env.OCELLI_LOCAL_WINDOW_RECEIPT_RUN;
  const binary = runId ? process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY : await ensureViewerBinary("release", true);
  if (runId && (!binary || process.argv.length !== 2)) throw new Error("named window needs the exact standing invocation");
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f213-"));
  const multi = mkdtempSync(join(tmpdir(), "ocelli-f213-multi-"));
  const tiled = mkdtempSync(join(tmpdir(), "ocelli-f213-tiles-"));
  const late = mkdtempSync(join(tmpdir(), "ocelli-f213-late-"));
  const undrawable = mkdtempSync(join(tmpdir(), "ocelli-f279-undrawable-"));
  const kindFolder = mkdtempSync(join(tmpdir(), "ocelli-f280-kinds-"));
  // Each observation has its own viewer process, so `GET /held` counts that
  // observation's file alone. Any error on the path is prefixed with the case
  // name, so a failure names its case even when the message itself does not.
  // startViewer sits inside the try for the same reason, and the viewer it
  // did start is stopped whether the observation passed or failed.
  const alone = async (name, observe) => {
    let server = null;
    try {
      server = await startViewer(binary);
      return await observe(server.url);
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      throw new Error(`${name}: ${message}`, { cause: error });
    } finally {
      if (server !== null) await stopByPid(server.pid);
    }
  };
  let seen;
  let heldPreset;
  let heldLoad;
  let heldPresetThenReset;
  let heldRegion;
  let heldDrag;
  let frames;
  let tiles;
  let lateFrames;
  let delayed;
  let profiles;
  let linkedRegion, undrawableRegion, pendingRegion, publishingRegion;
  let heldDragPreset, heldResetPreset, linkTarget, finalLive, refusedDrag, invertTrial;
  let owedStep, owedInvert, owedHeldTrial;
  let choiceAcrossSlice, copyInvert, copyFocus, kindArms, kindTiles, receipt;
  try {
    writeFolder(folder);
    const filters = mkdtempSync(join(tmpdir(), "ocelli-f127-"));
    try {
      await alone("display filters", url => observeFilters(url, chromium, filters, binary));
    } finally { rmSync(filters, { recursive: true, force: true }); }
    writeMultiframe(multi);
    writeTiles(tiled);
    writeLate(late);
    writeUndrawableFolder(undrawable);
    writeKindFolder(kindFolder);
    linkedRegion = await alone("linkedRegion", url => observeLinkedRegionDropsLabel(url, chromium, folder));
    undrawableRegion = await alone("undrawableRegion", url => observeUndrawableRegion(url, chromium, undrawable));
    pendingRegion = await alone("pendingRegion", url => observeRegionGestureOwnership(url, chromium, folder));
    publishingRegion = await alone("publishingRegion", url => observeRegionGestureOwnership(url, chromium, folder, true));
    seen = await alone("seen", (url) => observeWindows(url, chromium, folder));
    heldPreset = await alone("heldPreset", (url) => observeOutOfOrderPresets(url, chromium, folder));
    heldPresetThenReset = await alone("heldPresetThenReset", (url) => observeHeldPresetThenReset(url, chromium, folder));
    heldRegion = await alone("heldRegion", (url) => observeHeldRegionThenPreset(url, chromium, folder));
    heldDrag = await alone("heldDrag", (url) => observeHeldPresetDuringDrag(url, chromium, folder));
    heldLoad = await alone("heldLoad", (url) => observeHeldLoad(url, chromium, folder));
    frames = await alone("frames", (url) => observeMultiframe(url, chromium, multi));
    tiles = await alone("tiles", (url) => observeTiles(url, chromium, tiled));
    delayed = await alone("delayed", (url) => observeTiles(url, chromium, tiled, 2500));
    lateFrames = await alone("lateFrames", (url) => observeMultiframe(url, chromium, late, LATE));
    profiles = await alone("profiles", (url) => observeProfileKeys(url, chromium));
    heldDragPreset = await alone("heldDragPreset", (url) => observeHeldDragThenPreset(url, chromium, folder));
    heldResetPreset = await alone("heldResetPreset", (url) => observeHeldResetThenPreset(url, chromium, folder));
    linkTarget = await alone("linkTarget", (url) => observeHeldLinkTargetThenNewer(url, chromium, folder));
    finalLive = await alone("finalLive", (url) => observeFinalLivePaint(url, chromium, folder));
    refusedDrag = await alone("refusedDrag", (url) => observeRefusedDragCommit(url, chromium, folder));
    invertTrial = await alone("invertTrial", (url) => observeInvertDuringHeldTrial(url, chromium, folder));
    owedStep = await alone("owedStep", (url) => observeOwedDrawAfterRefusedPreset(url, chromium, folder));
    owedInvert = await alone("owedInvert", (url) => observeOwedDrawAfterRefusedChoiceOnInvert(url, chromium, folder));
    owedHeldTrial = await alone("owedHeldTrial", (url) => observeOwedDrawAfterRefusalWithTrialHeld(url, chromium, folder));
    choiceAcrossSlice = await alone("choiceAcrossSlice", async (url) => {
      if (runId) receipt = await createLocalWindowObserver({ runId, binary, viewerUrl: url,
        assets: JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) });
      const result = await observeHeldChoiceAcrossSlice(url, chromium, folder, receipt);
      if (receipt && heldChoiceAcrossSliceProblems(result).length === 0) await receipt.finish();
      return result;
    });
    copyInvert = await alone("copyInvert", (url) => observeCopyKeepsTargetInvert(url, chromium, folder));
    copyFocus = await alone("copyFocus", (url) => observeCopySurvivesFocusChange(url, chromium, folder));
    kindArms = await alone("kindArms", (url) => observeKindTransitions(url, chromium, kindFolder));
    kindTiles = await alone("kindTiles", (url) => observeKindTilesAcrossFault(url, chromium, kindFolder));
  } finally {
    rmSync(folder, { recursive: true, force: true });
    rmSync(multi, { recursive: true, force: true });
    rmSync(tiled, { recursive: true, force: true });
    rmSync(late, { recursive: true, force: true });
    rmSync(undrawable, { recursive: true, force: true });
    rmSync(kindFolder, { recursive: true, force: true });
  }
  for (const step of seen.steps) {
    console.log(`${step.name}: ${JSON.stringify(step.corner.split("\n")[0])}, grey ${step.soft} and ${step.lung}`);
  }
  console.log(`the MR lists ${seen.mrRows} window rows`);
  console.log(heldRegion.served ? `held region then preset: ${JSON.stringify(heldRegion.corner.split("\n")[0])}, grey ${heldRegion.soft} and ${heldRegion.lung}` : "held region then preset: library missing");
  console.log(seen.region.served
    ? `region window: ${JSON.stringify(String(seen.region.corner).split("\n")[0])}`
    : `region window, no library build: ${JSON.stringify(seen.region.sentence)}`);
  console.log(`multiframe: key 5 ${JSON.stringify(frames.before.line)} grey ${frames.before.soft} and ${frames.before.lung}, ArrowDown ${JSON.stringify(frames.after.line)} grey ${frames.after.soft} and ${frames.after.lung}, ${frames.faults.length} faults seen, ${frames.posts} file posts`);
  console.log(`tiles: ${tiles.map((tile) => `${JSON.stringify(tile.label)} ${tile.soft}/${tile.lung}`).join(", ")}`);
  console.log(`tiles, lists held back: ${delayed.interim.map((tile) => `${JSON.stringify(tile.label)} ${tile.soft}/${tile.lung}`).join(", ")}`);
  console.log(`late: key 5 ${JSON.stringify(lateFrames.before.line)} grey ${lateFrames.before.soft} and ${lateFrames.before.lung}, ArrowDown ${JSON.stringify(lateFrames.after.line)} grey ${lateFrames.after.soft} and ${lateFrames.after.lung}, ${lateFrames.faults.length} faults seen, ${lateFrames.posts} file posts`);
  console.log(`profile: W after a choice ${JSON.stringify(profiles.chosen)}, P on the control ${JSON.stringify(profiles.focusedKey)}, reload ${JSON.stringify(profiles.reloaded)}, keyboard choice ${JSON.stringify(profiles.keyboardChoice)}, key then press then choice ${JSON.stringify(profiles.pressedChoice)}`);
  console.log(`out of order presets: ${JSON.stringify(heldPreset.corner.split("\n")[0])}, grey ${heldPreset.soft} and ${heldPreset.lung}, held ${heldPreset.held}`);
  console.log(`held load: ${JSON.stringify(heldLoad.corner.split("\n")[0])}, grey ${heldLoad.soft} and ${heldLoad.lung}, held ${heldLoad.held}`);
  console.log(`linked region labels: ${JSON.stringify(linkedRegion.cells)}`);
  console.log(`region gesture ownership: ${JSON.stringify([pendingRegion, publishingRegion])}`);
  console.log(`undrawable region refusal: ${JSON.stringify(undrawableRegion.after)}, ${undrawableRegion.requests.length} region requests`);
  console.log(`held drag then preset: ${JSON.stringify(heldDragPreset.corner.split("\n")[0])}, grey ${heldDragPreset.soft} and ${heldDragPreset.lung}, held ${heldDragPreset.held}`);
  console.log(`held reset then preset: ${JSON.stringify(heldResetPreset.heldHalf.corner.split("\n")[0])}, held ${heldResetPreset.heldHalf.held}, refused reset said ${JSON.stringify(heldResetPreset.abortedHalf.sentence)}`);
  console.log(`held link target: ordering ${JSON.stringify(linkTarget.ordering.corner.split("\n")[0])}, refused kept ${JSON.stringify(linkTarget.aborted.corner.split("\n")[0])}, refused ${linkTarget.aborted.refused}`);
  console.log(`final live paint: last ${JSON.stringify(finalLive.paints[finalLive.paints.length - 1])}, corner ${JSON.stringify(finalLive.final.corner.split("\n")[0])}`);
  console.log(`refused drag commit: kept ${JSON.stringify(refusedDrag.refusedState.corner.split("\n")[0])}, said ${JSON.stringify(refusedDrag.sentence)}, retried ${JSON.stringify(refusedDrag.retried.corner.split("\n")[0])}`);
  console.log(`invert during held trial: corner ${JSON.stringify(invertTrial.corner.split("\n")[0])}, grey ${invertTrial.soft} and ${invertTrial.lung}`);
  console.log(`owed draw after refused preset: view ${owedStep.state.viewIndex}, corner ${JSON.stringify(owedStep.corner.split("\n")[0])}, grey ${owedStep.soft} and ${owedStep.lung}, held ${owedStep.held}, refused ${owedStep.refused}`);
  console.log(`owed draw after refused choice on invert: invert ${owedInvert.state.invert}, corner ${JSON.stringify(owedInvert.corner.split("\n")[0])}, grey ${owedInvert.soft} and ${owedInvert.lung}, held ${owedInvert.held}, refused ${owedInvert.refused}`);
  console.log(`owed draw after refusal with the trial held across the release: view ${owedHeldTrial.state.viewIndex}, corner ${JSON.stringify(owedHeldTrial.corner.split("\n")[0])}, grey ${owedHeldTrial.soft} and ${owedHeldTrial.lung}, held ${owedHeldTrial.held}, refused ${owedHeldTrial.refused}`);
  console.log(`held choice across slice: preset ${JSON.stringify(choiceAcrossSlice.presetArm.corner.split("\n")[0])}, drag ${JSON.stringify(choiceAcrossSlice.dragArm.corner.split("\n")[0])}`);
  console.log(`copy keeps target invert: target ${JSON.stringify(copyInvert.cells[1].corner.split("\n")[0])}, grey ${copyInvert.cells[1].soft} and ${copyInvert.cells[1].lung}`);
  console.log(`copy survives focus change: ${copyFocus.copied.length} copied requests, target ${JSON.stringify(copyFocus.states[1].corner.split("\n")[0])}`);
  console.log(`kind transitions: colour end ${JSON.stringify(kindArms.colourEnd.override)}, mono preset ${JSON.stringify(kindArms.monoEnd.preset)}, mixed end preset ${JSON.stringify(kindArms.mixedEnd.preset)}, reset cleared ${JSON.stringify([kindArms.afterReset.preset, kindArms.afterReset.override, kindArms.afterReset.index])}`);
  console.log(`kind tiles across a fault: before ${JSON.stringify(kindTiles.before.map((tile) => tile.width))}, faulted ${JSON.stringify(kindTiles.faulted.map((tile) => tile.width))}, recovered ${JSON.stringify(kindTiles.recovered.map((tile) => [tile.width, tile.soft, tile.lung]))}`);
  const problems = windowProblems(seen).concat(
    linkedRegionDropsLabelProblems(linkedRegion),
    undrawableRegionProblems(undrawableRegion),
    heldPresetThenResetProblems(heldPresetThenReset),
    heldRegionThenPresetProblems(heldRegion),
    heldPresetDuringDragProblems(heldDrag),
    multiframeProblems(frames),
    tileProblems(tiles),
    multiframeProblems(lateFrames, LATE),
    interimProblems(delayed.interim),
    tileProblems(delayed.settled),
    profileProblems(profiles),
    outOfOrderPresetProblems(heldPreset),
    heldLoadProblems(heldLoad),
    heldDragThenPresetProblems(heldDragPreset),
    heldResetThenPresetProblems(heldResetPreset),
    heldLinkTargetThenNewerProblems(linkTarget),
    finalLivePaintProblems(finalLive),
    refusedDragCommitProblems(refusedDrag),
    invertDuringHeldTrialProblems(invertTrial),
    owedDrawAfterRefusedPresetProblems(owedStep),
    owedDrawAfterRefusedChoiceOnInvertProblems(owedInvert),
    owedDrawAfterRefusalWithTrialHeldProblems(owedHeldTrial),
    heldChoiceAcrossSliceProblems(choiceAcrossSlice),
    copyKeepsTargetInvertProblems(copyInvert),
    copySurvivesFocusChangeProblems(copyFocus),
    kindTransitionsProblems(kindArms),
    kindTilesAcrossFaultProblems(kindTiles),
  );
  if (problems.length) {
    for (const problem of problems) console.error(problem);
    process.exitCode = 1;
    return;
  }
  console.log("the window rows, the file window index and the region window draw what they name, the profile control keeps the chosen profile, and every window setter commits through the one entry point that owns the latest choice");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
