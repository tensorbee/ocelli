/* global remoteOwner, remoteOwnerAt, remotePairs, sourceMode, getComputedStyle, setActive */
// F-246 slice C. The per-cell interpolation selector in the folder viewer,
// through real preview replies and the real remote canvas.
//
// Fixtures, all written by this script into temporary folders and removed
// afterwards. Every expected byte is derived in this file from the DICOM
// stored values and PS3.3's own formulas, never from the page's output.
//
//   RAMP A   four images, 32 by 32, 8-bit MONOCHROME2, no Pixel Spacing,
//            stored(x, y) = (8x + 5y + 40k) mod 256 for the k-th image,
//            Window Center 128, Window Width 256, VOI LUT Function LINEAR.
//   RAMP B   one image, 32 by 32, stored(x, y) = (3x + 11y) mod 256, the
//            same window identity.
//   WAVE     one ECG waveform file, PS3.3 C.10.9.1.4.2 multiplex groups.
//   D        one image, 128 by 96, Pixel Spacing 0.7\0.5, stored(x, y) = 2x,
//            the same window identity, in its own folder for the one-to-one
//            pages.
//
// PS3.3 C.11.2.1.2.1 and its Note 4: Window Center 2^(n-1) and Window Width
// 2^n on n-bit unsigned stored values is the mathematical identity VOI LUT
// transformation, so the display value at every stored sample is the stored
// value, restored exactly by the final display byte round the same way
// one-to-one.mjs derives it. The identity window's binary32 evaluation is
// mirrored operation for operation below, so the blend expectations carry
// the chain's own rounding and no tolerance is introduced.
//
// The display contract, F-246: at target device pixel (dx, dy) the source
// corner-origin coordinate is ((dx + 0.5) * sourceWidth / targetWidth,
// (dy + 0.5) * sourceHeight / targetHeight) in binary64. Nearest passes it
// to the floor texel choice. Linear subtracts 0.5 on both axes and blends
// the four corner display floats with blend_points' weights and operation
// order, then one display byte round. The drawn canvas lays out at exactly
// its raster extent over the device pixel ratio, so the page adds no second
// filter. The target extent the layout rounds, width first with the height
// rounded from it, is derived here from observed cell and tile boxes.
//
// The selector is per viewport. The committed Nearest draws the source-size
// reply the viewer has always drawn, so the default state's assertions pin
// the pre-existing behavior while a selected or trialled Linear drives the
// display request with its target extent.
//
// Acceptance coverage. AC6, the local halves: two viewports in different
// modes through a window drag, scroll, tiles, fit, rotation, a flip, linked
// zoom, a viewport resize and Reset keeping the mode. AC8: the anisotropic
// one-to-one at device pixel ratio 1 and 2, Linear and Nearest column
// samples and the source-coordinate readout. AC9: the remote monochrome and
// RGB frame through worker.mjs's own envelope, Linear after a settled
// Nearest, the identical repeat that does not republish, the next frame's
// changed pixels and the RGB quadrant border's channel blend. AC11: the
// waveform's named refusal and a supported image's retry. The video and
// orthographic refusals of AC11 are the render session's own
// SecondInterpolant vocabulary, exercised by the unchanged Rust suites, and
// the viewer's named surface for them is the same selector refusal path
// this suite checks on the waveform; the selector's local video sentence
// is pinned in the page-video vitest rows. AC13 is this suite's
// registration in the viewer-browser gate and the README, Use and More
// updates. The review pass 1 rows: a settled Linear's switch back to
// Nearest commits (the source-size reply's null interpMode is the commit),
// a new series starts Nearest with no trial, an over-cap Linear zoom
// refuses before the zoom changes with the named refusal and the last
// usable frame, a minified Nearest cell keeps nearest rendering, and AC1's
// 2x2 fixture draws 139 on a real canvas at target 1x1. The review pass 3
// rows: a refused ratio change keeps the kept raster's extent at the named
// zoom and the window drag and window choice refuse before they send, the
// cap sentence leaves the status line when the refusal no longer holds, a
// one-to-one entry over the cap refuses with the named sentence and so does
// the zoom link's one-to-one entry, and the refused link keeps the linked
// cell's own scale and label. The review pass 4 rows: the scroll's
// neighbour prefetch sends nothing over the cap because the request builder
// itself refuses before any request is built, a scroll made while the
// refusal holds draws the image it names when the refusal clears with the
// counter reading it, and a refusal that begins during a window drag names
// the sentence at the live tail's re-ask. The review pass 8 rows: two
// changes with no drain between them at the zoomed extent, invert twice and
// invert then scroll, each painting within one render of being asked under
// the cache budget rule that does not prefetch a neighbour whose grey
// cannot sit beside the drawn one.
//
// The script starts the release viewer with OCELLI_PORT=0, reads the one
// URL it prints and stops it by its PID, through tools/bench's pinned
// Playwright. The remote half uses the same binary the gate built, as
// remote-display.mjs does.

import { viewerAction } from "./viewer-tool.mjs";
import { choosePicker } from "./select-picker.mjs";
import { createInterpolationObserver } from "./interpolation-case-receipts.mjs";
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createServer } from "node:net";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { newRemoteObservationPage, startSyntheticDicomweb } from "./dicomweb.mjs";

const STUDY = "2.25.202001";
const SERIES = "2.25.202002";
const MONO_UID = "2.25.202005";
const COLOUR_UID = "2.25.202007";
const WAVE_UID = "2.25.202008";
const WAVE_SHOWN = "Showing the remote waveform. ECG controls change this remote view. Show local returns the local source.";
const FETCHED = "The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.";
const SHOWN = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";
const WAVEFORM_REFUSAL = "Not available on a waveform.";

const fr = Math.fround;

// PS3.3 C.11.2.1.2.1's LINEAR window in binary32, operation for operation
// the render chain's apply_window evaluates it: the adjusted centre and
// width, the two clamps, then the scaled ramp.
function windowByte(c, w, x) {
  const adjustedCenter = fr(c - 0.5);
  const adjustedWidth = fr(w - 1);
  const lower = fr(adjustedCenter - fr(adjustedWidth / 2));
  const upper = fr(adjustedCenter + fr(adjustedWidth / 2));
  if (x <= lower) return 0;
  if (x > upper) return 255;
  return displayByte(fr(fr(fr(fr(x - adjustedCenter) / adjustedWidth) + 0.5) * 255));
}

// The final display byte, the chain's round to nearest through halves.
function displayByte(value) {
  if (!Number.isFinite(value) || value <= 0) return 0;
  if (value >= 255) return 255;
  const rounded = fr(value + 0.5);
  if (rounded >= 255) return 255;
  return Math.floor(rounded);
}

// The unrounded display float one stored sample reads, for blends.
function windowFloat(c, w, x) {
  const adjustedCenter = fr(c - 0.5);
  const adjustedWidth = fr(w - 1);
  const lower = fr(adjustedCenter - fr(adjustedWidth / 2));
  const upper = fr(adjustedCenter + fr(adjustedWidth / 2));
  if (x <= lower) return 0;
  if (x > upper) return 255;
  return fr(fr(fr(fr(x - adjustedCenter) / adjustedWidth) + 0.5) * 255);
}

// The greatest integer n with n <= value, and the fraction past it, the
// binary32 evaluation blend_points' floor_fraction performs for in-range
// positions. Integers up to the limits here are exact in binary32.
function floorFraction(value) {
  const lo = Math.floor(value);
  return [lo, fr(value - lo)];
}

// The byte one Linear target pixel draws: the corner-origin coordinate
// minus 0.5 on both axes, then blend_points' weights and operation order
// over the corner display floats, then one display byte round. A corner
// footprint that leaves the image draws opaque black and is never clamped.
// With the invert flag the draw is the inverted state's: the chain applies
// PS3.3 C.11.6's INVERSE, the reflection about the VOI output range, to each
// sample's display float before the blend reads it, so each corner float is
// reflected, not the blended result.
function linearByte(stored, columns, rows, sx, sy, windowPair, invert = false) {
  if (!Number.isFinite(sx) || sx < 0 || sx >= columns) return 0;
  if (!Number.isFinite(sy) || sy < 0 || sy >= rows) return 0;
  const x = fr(sx - 0.5);
  const y = fr(sy - 0.5);
  const [column, tx] = floorFraction(x);
  const [row, ty] = floorFraction(y);
  const at = (cx, ry) => {
    if (cx < 0 || ry < 0 || cx >= columns || ry >= rows) return null;
    const value = windowFloat(windowPair[0], windowPair[1], stored[ry * columns + cx]);
    return invert ? fr(255 - value) : value;
  };
  const p00 = at(column, row);
  if (p00 === null) return 0;
  const p10 = tx === 0 ? 0 : at(column + 1, row);
  if (p10 === null) return 0;
  const p01 = ty === 0 ? 0 : at(column, row + 1);
  if (p01 === null) return 0;
  let p11 = 0;
  if (tx !== 0 && ty !== 0) {
    p11 = at(column + 1, row + 1);
    if (p11 === null) return 0;
  }
  const w00 = fr(fr(1 - tx) * fr(1 - ty));
  const w10 = fr(tx * fr(1 - ty));
  const w01 = fr(fr(1 - tx) * ty);
  const w11 = fr(tx * ty);
  return displayByte(fr(fr(fr(fr(w00 * p00) + fr(w10 * p10)) + fr(w01 * p01)) + fr(w11 * p11)));
}

// The drawn target extent the layout rounds for a fit view: the picture
// extent of the observed cell, width first, with the height rounded from
// the rounded width so the drawn extent keeps the picture's own shape.
function fitTarget(cellBox, dpr, columns, rows) {
  const shownW = columns;
  const shownH = rows;
  const scale = Math.min(cellBox[0] / shownW, cellBox[1] / shownH);
  const pictureW = Math.max(1, columns * scale);
  const pictureH = Math.max(1, rows * scale);
  const targetW = Math.max(1, Math.round(pictureW * dpr));
  const targetH = Math.max(1, Math.round(targetW * pictureH / pictureW));
  return [targetW, targetH];
}

// The drawn target extent of one tile: the image's displayed shape, rows
// times aspectY over aspectX, fitted into the observed tile box.
function tileTarget(tileBox, dpr, columns, rows, aspectX, aspectY) {
  const perRow = aspectY / aspectX;
  const fit = Math.min(tileBox[0] / columns, tileBox[1] / (rows * perRow));
  const targetW = Math.max(1, Math.round(columns * fit * dpr));
  const targetH = Math.max(1, Math.round(targetW * rows * perRow / columns));
  return [targetW, targetH];
}

// The identity one-to-one extents of the D fixture: rows are one device row
// per stored row and the columns carry PS3.3 10.7.1.3's spacing order,
// round(128 * 0.5 / 0.7) = 91 device columns.
function oneToOneExtents(columns, rows, spacingRow, spacingColumn) {
  const least = Math.min(spacingRow, spacingColumn);
  const aspectX = spacingColumn / least;
  const aspectY = spacingRow / least;
  return [Math.max(1, Math.round(columns * aspectX / aspectY)), rows, aspectX, aspectY];
}

function text(value, nul = false) {
  return Buffer.from(value.length % 2 ? value + (nul ? "\0" : " ") : value, "ascii");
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

// One Part 10 file of the identity shape, PS3.3 C.7.6.3's image pixel
// module with C.11.2.1.2.1's identity window.
function part10(name, sop, series, seriesNumber, instance, columns, rows, stored, spacing) {
  const sopClass = "1.2.840.10008.5.1.4.1.1.4";
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(sopClass)),
    shortEl(0x0002, 0x0003, "UI", uid(sop)),
    shortEl(0x0002, 0x0010, "UI", uid("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.213")),
  ]);
  const pixels = Buffer.alloc(columns * rows + ((columns * rows) % 2));
  for (let y = 0; y < rows; y += 1) {
    for (let x = 0; x < columns; x += 1) pixels[y * columns + x] = stored(x, y);
  }
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    shortEl(0x0008, 0x0016, "UI", uid(sopClass)),
    shortEl(0x0008, 0x0018, "UI", uid(sop)),
    shortEl(0x0008, 0x0060, "CS", text("MR")),
    shortEl(0x0020, 0x000e, "UI", uid(series)),
    shortEl(0x0020, 0x0011, "IS", text(String(seriesNumber))),
    shortEl(0x0020, 0x0013, "IS", text(String(instance))),
    shortEl(0x0028, 0x0002, "US", u16(1)),
    shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2")),
    shortEl(0x0028, 0x0010, "US", u16(rows)),
    shortEl(0x0028, 0x0011, "US", u16(columns)),
    ...(spacing ? [shortEl(0x0028, 0x0030, "DS", text(spacing))] : []),
    shortEl(0x0028, 0x0100, "US", u16(8)),
    shortEl(0x0028, 0x0101, "US", u16(8)),
    shortEl(0x0028, 0x0102, "US", u16(7)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
    shortEl(0x0028, 0x1050, "DS", text("128")),
    shortEl(0x0028, 0x1051, "DS", text("256")),
    shortEl(0x0028, 0x1056, "CS", text("LINEAR")),
    longEl(0x7fe0, 0x0010, "OB", pixels),
  ]);
}

// The ECG waveform file, PS3.3 C.10.9.1.4.2's Waveform Sequence with three
// multiplex groups and one .5 mV plateau, the shape remote-display.mjs's
// waveform fixture validates with.
function waveformPart10(uidValue) {
  const sop = "1.2.840.10008.5.1.4.1.1.9.1.2";
  const sopClass = sop;
  const sequence = (group, element, items) => longEl(group, element, "SQ", Buffer.concat(items.map((bytes) => {
    const header = Buffer.alloc(8);
    header.writeUInt16LE(0xfffe);
    header.writeUInt16LE(0xe000, 2);
    header.writeUInt32LE(bytes.length, 4);
    return Buffer.concat([header, bytes]);
  })));
  const channels = ["I", "II", "III"].map((label) => Buffer.concat([
    shortEl(0x3a, 0x203, "SH", text(label)),
    shortEl(0x3a, 0x21a, "US", u16(16)),
    shortEl(0x3a, 0x210, "DS", text("0.001")),
    shortEl(0x3a, 0x212, "DS", text("1")),
    shortEl(0x3a, 0x213, "DS", text("0")),
    shortEl(0x3a, 0x214, "DS", text("0")),
    sequence(0x3a, 0x211, [shortEl(8, 0x100, "SH", text("mV"))]),
  ]));
  const samples = Buffer.alloc(501 * 3 * 2);
  for (let index = 0; index < 501; index += 1) {
    for (let channel = 0; channel < 3; channel += 1) {
      samples.writeInt16LE(index === 0 ? 0 : index === 500 ? 1000 : 500, (index * 3 + channel) * 2);
    }
  }
  const count = Buffer.alloc(4);
  count.writeUInt32LE(501);
  const multiplex = Buffer.concat([
    shortEl(0x3a, 5, "US", u16(3)),
    shortEl(0x3a, 0x10, "UL", count),
    shortEl(0x3a, 0x1a, "DS", text("500")),
    shortEl(0x3a, 0x20, "SH", text("AC27 synthetic")),
    sequence(0x3a, 0x200, channels),
    shortEl(0x5400, 0x1004, "US", u16(16)),
    shortEl(0x5400, 0x1006, "CS", text("SS")),
    longEl(0x5400, 0x1010, "OW", samples),
  ]);
  const meta = Buffer.concat([longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sopClass, true)), shortEl(2, 3, "UI", text(uidValue, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)), shortEl(2, 0x12, "UI", text("2.25.202", true))]);
  const length = Buffer.alloc(4);
  length.writeUInt32LE(meta.length);
  return Buffer.concat([Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", length), meta,
    shortEl(8, 0x16, "UI", text(sopClass, true)), shortEl(8, 0x18, "UI", text(uidValue, true)),
    shortEl(8, 0x60, "CS", text("ECG")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    sequence(0x5400, 0x100, [multiplex])]);
}

// The remote monochrome enhanced multiframe, two frames of different
// quadrant interiors. The pixel module, per-frame functional groups and
// presentation transforms are the shape remote-display.mjs's enhanced
// fixture validates with, PS3.3 C.7.6.16, with each frame's own quadrant
// values; the expected display bytes come from the window mirror below.
function monoEnhanced(uidValue, frameValues) {
  const sop = "1.2.840.10008.5.1.4.1.1.2.1";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)), shortEl(2, 3, "UI", text(uidValue, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)),
    shortEl(2, 0x12, "UI", text("2.25.202", true)),
  ]);
  const groupLength = Buffer.alloc(4);
  groupLength.writeUInt32LE(meta.length);
  const item = (bytes) => {
    const header = Buffer.alloc(8);
    header.writeUInt16LE(0xfffe, 0);
    header.writeUInt16LE(0xe000, 2);
    header.writeUInt32LE(bytes.length, 4);
    return Buffer.concat([header, bytes]);
  };
  const frame = () => item(Buffer.concat([
    longEl(0x28, 0x9132, "SQ", item(Buffer.concat([
      shortEl(0x28, 0x1050, "DS", text("40")),
      shortEl(0x28, 0x1051, "DS", text("400")),
      shortEl(0x28, 0x1056, "CS", text("LINEAR")),
    ]))),
    longEl(0x28, 0x9145, "SQ", item(Buffer.concat([
      shortEl(0x28, 0x1052, "DS", text("-1024")),
      shortEl(0x28, 0x1053, "DS", text("1")),
      shortEl(0x28, 0x1054, "LO", text("HU")),
    ]))),
  ]));
  const pixels = Buffer.alloc(frameValues.length * 64 * 64 * 2);
  for (let f = 0; f < frameValues.length; f += 1) {
    for (let y = 0; y < 64; y += 1) {
      for (let x = 0; x < 64; x += 1) {
        const value = frameValues[f][(y >= 32 ? 2 : 0) + (x >= 32 ? 1 : 0)];
        pixels.writeUInt16LE(value, (f * 64 * 64 + y * 64 + x) * 2);
      }
    }
  }
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", groupLength), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uidValue, true)),
    shortEl(8, 0x60, "CS", text("CT")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text("MONOCHROME2")),
    shortEl(0x28, 8, "IS", text(String(frameValues.length))),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(64)),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1052, "DS", text("-1024")), shortEl(0x28, 0x1053, "DS", text("1")),
    longEl(0x5200, 0x9230, "SQ", Buffer.concat([frame(), frame()])),
    longEl(0x7fe0, 0x10, "OW", pixels),
  ]);
}

// The two frames' stored quadrant values and the display bytes the
// presentation chain draws from them, the mirror's own evaluation.
const QUADS_A = [864, 1063, 1163, 1263];
const QUADS_B = [1263, 1163, 1063, 864];

// The remote RGB image, PS3.3 C.7.6.3's interleaved RGB with four constant
// quadrant interiors and no window or ICC.
function colourPart10(uidValue) {
  const sop = "1.2.840.10008.5.1.4.1.1.7";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)), shortEl(2, 3, "UI", text(uidValue, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)),
    shortEl(2, 0x12, "UI", text("2.25.202", true)),
  ]);
  const length = Buffer.alloc(4);
  length.writeUInt32LE(meta.length);
  const colours = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [128, 64, 32]];
  const bytes = Buffer.alloc(64 * 64 * 3);
  for (let y = 0; y < 64; y += 1) {
    for (let x = 0; x < 64; x += 1) {
      const rgb = colours[(y >= 32 ? 2 : 0) + (x >= 32 ? 1 : 0)];
      for (let c = 0; c < 3; c += 1) bytes[(y * 64 + x) * 3 + c] = rgb[c];
    }
  }
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", length), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uidValue, true)),
    shortEl(8, 0x60, "CS", text("OT")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    shortEl(0x28, 2, "US", u16(3)), shortEl(0x28, 4, "CS", text("RGB")), shortEl(0x28, 6, "US", u16(0)),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(64)),
    shortEl(0x28, 0x100, "US", u16(8)), shortEl(0x28, 0x101, "US", u16(8)),
    shortEl(0x28, 0x102, "US", u16(7)), shortEl(0x28, 0x103, "US", u16(0)),
    longEl(0x7fe0, 0x10, "OB", bytes),
  ]);
}

async function freePort() {
  const server = createServer();
  await new Promise((resolve, reject) => { server.once("error", reject); server.listen(0, "127.0.0.1", resolve); });
  const port = server.address().port;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

// The page-to-render-worker observation. Records the commands envelopes
// that carry an interpolation trial, without replacing any message.
function hookWorkerTrials(context) {
  return context.addInitScript(() => {
    window.__f246Trials = [];
    const OriginalWorker = window.Worker;
    window.Worker = class extends OriginalWorker {
      constructor(url, options) {
        super(url, options);
        this.__f246Render = new URL(String(url), location.href).pathname === "/render-worker.js";
      }
      postMessage(...args) {
        const message = args[0];
        if (this.__f246Render && message && message.kind === "commands" && message.interpolation !== undefined) {
          window.__f246Trials.push({ interpolation: message.interpolation, generation: message.interpolationGeneration });
        }
        return Reflect.apply(OriginalWorker.prototype.postMessage, this, args);
      }
    };
  });
}

/** The remote controller's state wait, with the state dumped on a timeout. */
async function remoteState(page, expected, upstream) {
  try {
    await page.waitForFunction((value) => document.getElementById("remote-state")?.textContent === value,
      expected, { timeout: 20000 });
  } catch (error) {
    console.error("remote state:", await page.evaluate(() => ({
      state: document.getElementById("remote-state")?.textContent,
      owner: remoteOwner ? { sourceKind: remoteOwner.sourceKind, facts: Boolean(remoteOwner.facts),
        decode: remoteOwner.decodeGeneration, render: remoteOwner.renderGeneration, done: remoteOwner.done } : null,
      list: [...document.querySelectorAll("#remote-list button")].map((button) => button.textContent.slice(0, 40)),
      fetches: window.__f246Fetches,
    })), JSON.stringify(upstream ? upstream.requests : []));
    throw error;
  }
}

/** One local viewport's committed state and its canvas bytes at points. */
function cellState(page, cell, points) {
  return page.evaluate(({ cell, points }) => {
    const vp = viewports[cell];
    const canvas = vp.dom.canvas;
    const context = canvas.getContext("2d");
    const rect = canvas.getBoundingClientRect();
    const cellBox = vp.dom.cell.getBoundingClientRect();
    const pixels = points.map(([x, y]) => [...context.getImageData(x, y, 1, 1).data]);
    const status = document.getElementById("status").textContent;
    return {
      select: vp.dom.interpSelect.value,
      hidden: vp.dom.interp.hidden,
      interpolation: vp.interpolation,
      trial: vp.interpTrial ? vp.interpTrial.mode : null,
      backing: [canvas.width, canvas.height],
      css: [rect.width, rect.height],
      cellBox: [cellBox.width, cellBox.height],
      imageWidth: vp.imageWidth,
      imageHeight: vp.imageHeight,
      zoomMode: vp.zoomMode,
      source: vp.grey && vp.grey.sourceWidth != null ? [vp.grey.sourceWidth, vp.grey.sourceHeight] : null,
      status,
      pixels,
    };
  }, { cell, points });
}

function tileState(page, cell, tile, points) {
  return page.evaluate(({ cell, tile, points }) => {
    const vp = viewports[cell];
    const canvas = vp.dom.tiles.querySelector(`canvas[data-tile="${tile}"]`);
    const context = canvas.getContext("2d");
    const rect = canvas.getBoundingClientRect();
    const box = canvas.parentElement.getBoundingClientRect();
    const pixels = points.map(([x, y]) => [...context.getImageData(x, y, 1, 1).data]);
    return {
      select: vp.dom.interpSelect.value,
      backing: [canvas.width, canvas.height],
      css: [rect.width, rect.height],
      box: [box.width, box.height],
      pixels,
    };
  }, { cell, tile, points });
}

/** Preview request header capture that always forwards the real response.
 *
 * Each entry records the order the page dispatches the request in (the
 * array order, which is the order the route handler saw, not the order the
 * server admitted them: the page's fetches race across connections, review
 * pass 11, D1) and, once the forwarded reply has come back, the order the
 * route handler's forwards came back in. A request whose forwarding failed,
 * as at teardown or on an abort, keeps a null `served`. */
function capturePreviews(page, observed = false) {
  const state = { headers: [], served: 0 };
  page.route("**/preview", async (route) => {
    const headers = route.request().headers();
    const entry = {
      mode: headers["x-ocelli-interpolation"] || null,
      width: headers["x-ocelli-display-width"] || null,
      height: headers["x-ocelli-display-height"] || null,
      center: headers["x-ocelli-window-center"] || null,
      windowWidth: headers["x-ocelli-window-width"] || null,
      id: headers["x-ocelli-file"] || null,
      served: null,
    };
    state.headers.push(entry);
    try {
      const response = await route.fetch();
      state.served += 1;
      entry.served = state.served;
      if (observed) {
        const reply = response.headers();
        entry.receipt = { held: entry.id, frame: headers["x-ocelli-frame"], mode: entry.mode,
          status: response.status(), target: [entry.width, entry.height],
          source: [reply["x-ocelli-source-width"], reply["x-ocelli-source-height"]] };
      }
      await route.fulfill({ response });
    } catch {
      // The page went away with a request on the wire, as at teardown.
      await route.abort().catch(() => {});
    }
  });
  return state;
}

/**
 * Waits for the viewer's render gate to be idle, so a row's own requests are
 * not queued behind the previous row's neighbour renders.
 *
 * `/held` reports `grey_replies`, the grey bytes held by replies from
 * admission to write (examples/folder-viewer/src/serve.rs `held_reply`).
 * Zero means no render is admitted. A queued render is admitted within
 * milliseconds of the previous reply's write, because the gate wakes its
 * waiters on release, so two zero readings 300 ms apart cannot straddle the
 * gap between two serial renders. The 6456-square renders the zoomed rows
 * use take about six seconds each on this host, so the bound, one hundred
 * readings three hundred milliseconds apart, is far past two of them.
 */
async function waitGateIdle(page) {
  let zeros = 0;
  for (let waited = 0; waited < 100; waited += 1) {
    const held = await page.evaluate(() => fetch("/held").then((r) => r.json()));
    zeros = held.grey_replies === 0 ? zeros + 1 : 0;
    if (zeros >= 2) return;
    await page.waitForTimeout(300);
  }
  assert.ok(zeros >= 2, "the render gate drains between rows");
}

/**
 * A device pixel ratio change with the CSS viewport held constant, one to
 * one.mjs's changeRatio: a device scale factor only override updates
 * window.devicePixelRatio and the query values but dispatches no
 * MediaQueryList change event in this Chromium, and the pending change
 * dispatches on the next evaluation pass. A clipped raw CDP page capture is
 * one that neither resizes nor lays out, and unlike an unclipped one it
 * dispatches the pending change reliably on every transition, so the
 * override is followed by one.
 */
async function changeRatio(page, session, factor) {
  const size = page.viewportSize();
  await session.send("Emulation.setDeviceMetricsOverride", {
    width: size.width, height: size.height, deviceScaleFactor: factor, mobile: false,
  });
  await session.send("Page.captureScreenshot", {
    format: "png",
    clip: { x: 0, y: 0, width: size.width, height: size.height, scale: 1 },
  });
}

async function waitBacking(page, cell, want) {
  try {
    await page.waitForFunction(({ cell, want }) => {
      const canvas = viewports[cell].dom.canvas;
      return canvas.width === want[0] && canvas.height === want[1];
    }, { cell, want }, { timeout: 20000 });
  } catch (error) {
    // N1, review pass 9. A timeout here should name its state, so a later
    // run that fails this wait is not read as new: the canvas size, the
    // wanted size, the pump's busy flag and the owed draw at the timeout.
    const state = await page.evaluate(({ cell, want }) => ({
      canvas: [viewports[cell].dom.canvas.width, viewports[cell].dom.canvas.height],
      want,
      mainBusy: viewports[cell].mainBusy,
      owedDraw: viewports[cell].owedDraw,
    }), { cell, want }).catch(() => null);
    console.error("waitBacking timed out at cell", cell, JSON.stringify(state));
    throw error;
  }
}

/** The viewport's grey has become a display reply for the current choice. */
async function waitDisplayReply(page, cell) {
  await page.waitForFunction((cell) => {
    const vp = viewports[cell];
    return Boolean(vp.grey && vp.grey.sourceWidth != null);
  }, cell, { timeout: 20000 });
}

/** The viewport's committed paint names the image it currently shows. */
async function waitSettled(page, cell) {
  await page.waitForFunction((cell) => {
    const vp = viewports[cell];
    return vp.paintedImage === currentImage(vp) && !vp.mainBusy && !vp.liveBusy;
  }, cell, { timeout: 20000 });
}

async function waitTileBacking(page, cell, tile, want) {
  await page.waitForFunction(({ cell, tile, want }) => {
    const canvas = viewports[cell].dom.tiles.querySelector(`canvas[data-tile="${tile}"]`);
    return canvas.width === want[0] && canvas.height === want[1];
  }, { cell, tile, want }, { timeout: 20000 });
}

async function choose(page, cell, mode) {
  await choosePicker(page, page.locator(`.cell[data-cell="${cell}"] .interp-select`), String(mode));
  // The following scenario uses viewer shortcuts. Radix returns focus
  // to its trigger after closing. Wait for that before moving focus.
  await page.waitForFunction((cell) => viewports[cell].dom.interpSelect.parentElement
    .querySelector('button[role="combobox"]') === document.activeElement, cell);
  await viewerAction(page.locator("#tool-scroll"), "focus");
}

async function cornerWindow(page, cell) {
  return page.evaluate((cell) => {
    const line = (viewports[cell].dom.corners.br.textContent || "").split("\n")[0];
    const width = /WW ([0-9.]+)/.exec(line);
    const center = /WL ([0-9.]+)/.exec(line);
    return width && center ? [Number(center[1]), Number(width[1])] : null;
  }, cell);
}

/** The stored ramp of the RAMP series, image k. */
function rampA(x, y, k) {
  return (8 * x + 5 * y + 40 * k) % 256;
}

function rampB(x, y) {
  return (3 * x + 11 * y) % 256;
}

async function main() {
  const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  if (runId) assert(process.env.F246_VIEWER_BINARY && process.argv.length === 2);
  const binary = process.env.F246_VIEWER_BINARY || await ensureViewerBinary("release", true);
  const receipt = runId ? createInterpolationObserver({ runId, binary,
    assets: JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) }) : null;
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f246-"));
  const oneFolder = mkdtempSync(join(tmpdir(), "ocelli-f246-one-"));
  const sopSeries = "2.25.246101";
  const sopSeriesB = "2.25.246102";
  try {
    for (let k = 0; k < 4; k += 1) {
      writeFileSync(join(folder, `f246-a${k + 1}.dcm`),
        part10(`2.25.24611${k + 1}`, sopSeries, sopSeries, 1, k + 1, 32, 32, (x, y) => rampA(x, y, k)));
    }
    writeFileSync(join(folder, "f246-b1.dcm"),
      part10("2.25.246121", sopSeriesB, sopSeriesB, 2, 1, 32, 32, rampB));
    writeFileSync(join(oneFolder, "f246-d1.dcm"),
      part10("2.25.246131", "2.25.246103", "2.25.246104", 3, 1, 128, 96, (x) => 2 * x, "0.7\\0.5"));
    // F-246 review pass 3, S2 and N2. A frame whose identity target exceeds
    // the preview's 8192 by 8192 device pixel cap: 700 by 1000 stored with
    // Pixel Spacing 1\100, PS3.3 10.7.1.3's spacing order, so the identity
    // target is 70000 by 1000 device pixels, 70 megapixels, over the page's
    // own 8192 by 8192 cap.
    writeFileSync(join(oneFolder, "f246-g1.dcm"),
      part10("2.25.246141", "2.25.246141", "2.25.246105", 4, 1, 700, 1000,
        (x, y) => (x + 3 * y) % 256, "1\\100"));

    const { chromium } = await loadPlaywright();
    const browser = await chromium.launch({ headless: true });
    const observations = [];
    try {
      await runLocal(browser, binary, folder, oneFolder, observations, receipt);
      await runRemote(browser, binary, observations, receipt);
      await receipt?.finish();
    } finally {
      await browser.close();
    }
    console.log(JSON.stringify(observations, null, 1));
  } finally {
    rmSync(folder, { recursive: true, force: true });
    rmSync(oneFolder, { recursive: true, force: true });
  }
}

async function localInterpolationOwner(page) {
  return page.evaluate(() => {
    const vp = viewports[0], image = currentImage(vp), canvas = vp.dom.canvas;
    if (!image || sourceMode !== "folder" || vp.paintedImage !== image || !vp.paintedRaster ||
        vp.remoteDisplayed || vp.mprMode || vp.tileMode ||
        !(vp.viewContext instanceof window.CanvasRenderingContext2D) || vp.viewContext.canvas !== canvas ||
        !canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return null;
    return { route: "folder-native-canvas-2d",
      identity: [image.file.name, image.info.seriesUid, image.info.sopInstanceUid, image.frame, vp.viewIndex],
      held: filePosts.get(image.file), load: vp.loadToken, mode: vp.interpolation, paint: vp.paintedRevision };
  });
}

/** AC6, AC8 and AC11's local halves. */
async function runLocal(browser, binary, folder, oneFolder, observations, receipt) {
  const server = await startViewer(binary);
  try {
    const page = await newRemoteObservationPage(browser, { viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 });
    page.setDefaultTimeout(30000);
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    const named = await receipt?.bind(server.url, "local");
    const previews = capturePreviews(page, Boolean(named));
    await page.goto(server.url);
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => activeViewport().imageWidth, null, { timeout: 20000 });
    // The two series fill the first two cells of the two by two grid.
    await viewerAction(page.locator("#layout"), "click");
    await page.locator('#layout-picker [data-columns="2"][data-rows="2"]').click();
    await page.waitForFunction(() => Boolean(viewports[1] && viewports[1].imageWidth), null, { timeout: 20000 });
    await page.waitForTimeout(300);
    const dpr = 1;
    // N1. The first three points map inside the image at the 404 target
    // (index (0.886, 1.203), (1.599, 0.252) and (0.252, 1.599)), so the
    // Linear legs verify real blends; the last maps to index x -0.064, in
    // the outside band that draws opaque black. All four are stored texel
    // coordinates for the source-size Nearest draws.
    const points = [[17, 21], [26, 9], [9, 26], [5, 9]];
    const rampAStored = rampStored(0);
    const rampA2Stored = rampStored(1);
    const rampBBytes = rampBStored();

    // The default state: both image viewports commit Nearest, draw the
    // source-size reply at the picture extent and store the source extent
    // in the viewport's image dimensions.
    const initial0 = await cellState(page, 0, points);
    const initial1 = await cellState(page, 1, points);
    assert.equal(initial0.select, "0", "the selector commits Nearest by default");
    assert.equal(initial1.select, "0", "the second viewport commits Nearest by default");
    assert.equal(initial0.hidden, false, "the selector is offered on an image cell");
    assert.deepEqual(initial0.imageWidth, 32, "the source width stays in imageWidth");
    assert.deepEqual(initial0.imageHeight, 32, "the source height stays in imageHeight");
    assert.equal(initial0.source, null, "the default reply is a source-size reply");
    for (let index = 0; index < points.length; index += 1) {
      const [x, y] = points[index];
      const want = windowByte(128, 256, rampAStored[y * 32 + x]);
      assert.deepEqual(initial0.pixels[index], [want, want, want, 255],
        `the default draw is the stored texel at (${x}, ${y})`);
      const other = windowByte(128, 256, rampBBytes[y * 32 + x]);
      assert.deepEqual(initial1.pixels[index], [other, other, other, 255],
        `the second viewport draws its own image at (${x}, ${y})`);
    }
    observations.push({ case: "default-nearest", cell0: initial0, cell1: initial1 });
    console.error("case done:", "default-nearest");

    // AC6, choose Linear on the first viewport only. The trial commits mode
    // and pixels together at the display reply's draw, the canvas lays out
    // at the target raster's exact device-size CSS extent, and the second
    // viewport keeps its own mode, its own reply and its own bytes.
    const before0 = await cellState(page, 0, points);
    const fitWant = fitTarget(before0.cellBox, dpr, 32, 32);
    const before = named && await localInterpolationOwner(page);
    if (named) {
      assert(before);
      await named.reach(page);
    }
    const reviewStart = previews.headers.length;
    await choose(page, 0, 1);
    await waitDisplayReply(page, 0);
    await waitBacking(page, 0, fitWant);
    const linear0 = await cellState(page, 0, points);
    assert.equal(linear0.select, "1", "the selector follows the committed Linear");
    assert.deepEqual(linear0.source, [32, 32], "the display reply names the source extent");
    assert.equal(linear0.css[0] * dpr, fitWant[0], "the CSS extent is the target's exact device extent");
    assert.equal(linear0.css[1] * dpr, fitWant[1], "the CSS extent is the target's exact device extent");
    const sxOf = (dx) => (dx + 0.5) * 32 / fitWant[0];
    const syOf = (dy) => (dy + 0.5) * 32 / fitWant[1];
    for (let index = 0; index < points.length; index += 1) {
      const [dx, dy] = points[index];
      const want = linearByte(rampAStored, 32, 32, sxOf(dx), syOf(dy), [128, 256]);
      assert.deepEqual(linear0.pixels[index], [want, want, want, 255],
        `the Linear draw blends the display floats at (${dx}, ${dy})`);
    }
    const linear1 = await cellState(page, 1, points);
    assert.equal(linear1.select, "0", "the second viewport keeps its own Nearest");
    assert.equal(linear1.source, null, "the second viewport draws no display reply");
    assert.deepEqual(linear1.backing, initial1.backing, "the second viewport's reply is unchanged");
    for (let index = 0; index < points.length; index += 1) {
      assert.deepEqual(linear1.pixels[index], initial1.pixels[index],
        `the second viewport's pixels are unchanged at (${points[index][0]}, ${points[index][1]})`);
    }
    if (named) {
      const after = await localInterpolationOwner(page);
      const reply = previews.headers.slice(reviewStart).map(entry => entry.receipt)
        .find(entry => entry?.held === before.held && entry.mode === "1" &&
          entry.target.every((value, index) => value === String(fitWant[index])));
      const derived = points.map(([x, y]) => {
        const value = linearByte(rampAStored, 32, 32, sxOf(x), syOf(y), [128, 256]);
        return [value, value, value, 255];
      });
      await named.settle({ before, after, reply,
        geometry: { nearest: before0.backing, target: fitWant, linear: linear0.backing },
        pixels: { nearest: before0.pixels, linear: linear0.pixels, derived,
          peerUnchanged: JSON.stringify(initial1.pixels) === JSON.stringify(linear1.pixels) } });
    }
    observations.push({ case: "choose-linear", cell0: linear0, cell1: linear1 });
    console.error("case done:", "choose-linear");

    // The pass 2 S1 row. A window choice under a committed Linear runs
    // through chooseWindow's trial view, which carries the viewport's own
    // interpolation state and geometry, so the trial's own request, the
    // first one this choice sends, draws at the display target, the mode
    // and the extent beside the chosen window. Without the trial view's
    // rotation the fit derivation is NaN, the trial's own request derives
    // no display target, and the first request arrives mode-less.
    const s1Mark = previews.headers.length;
    await page.evaluate(() => chooseWindow(viewports[0],
      { override: { center: "100", width: "300", fn: "LINEAR" } }));
    let s1Requests = [];
    for (let waited = 0; waited < 100; waited += 1) {
      s1Requests = previews.headers.slice(s1Mark);
      if (s1Requests.length >= 1) break;
      await page.waitForTimeout(100);
    }
    assert.ok(s1Requests.length >= 1, "the window choice sent its trial request");
    assert.equal(s1Requests[0].mode, "1",
      "the window trial's own request carries the committed Linear");
    assert.deepEqual([Number(s1Requests[0].width), Number(s1Requests[0].height)], fitWant,
      "the window trial's own request carries the display target");
    observations.push({ case: "window-trial-display", requests: s1Requests.length });
    console.error("case done:", "window-trial-display");

    // AC6, the window leg. The W/L drag runs through the display request:
    // the headers carry the mode and the target beside the dragged window,
    // and the drawn bytes are the dragged window's own blend.
    const requestCount = previews.headers.length;
    await page.keyboard.press("w");
    const canvasBox = await page.evaluate(() => {
      const rect = viewports[0].dom.canvas.getBoundingClientRect();
      return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
    });
    await page.mouse.move(canvasBox.x, canvasBox.y);
    await page.mouse.down();
    await page.mouse.move(canvasBox.x + 60, canvasBox.y + 40, { steps: 8 });
    await page.mouse.up();
    // Wait for the drag's committed draw. The existing W/L corner can
    // already be visible while the final trial and its draw are pending.
    await page.waitForFunction(() => {
      const vp = viewports[0];
      const image = currentImage(vp);
      return image && vp.overrideWindow?.from === "manual" && !vp.draftWindow
        && vp.trialInFlight == null && !vp.liveBusy && !vp.mainBusy
        && vp.paintedImage === image && vp.paintedKey === cacheKey(image, vp);
    }, null, { timeout: 20000 });
    const dragRequests = previews.headers.slice(requestCount);
    assert.ok(dragRequests.length >= 1, "the window drag asked for previews");
    const dragDisplay = dragRequests.filter((request) => request.mode === "1");
    assert.ok(dragDisplay.length >= 1, "the dragged window's request carries the committed Linear");
    for (const request of dragDisplay) {
      assert.deepEqual([Number(request.width), Number(request.height)], fitWant,
        "the display target rides the dragged request unchanged");
    }
    const dragged = await cellState(page, 0, points);
    assert.equal(dragged.select, "1", "the mode survives the window drag");
    const windowPair = await cornerWindow(page, 0);
    assert.ok(windowPair, "the corner names the dragged window");
    for (let index = 0; index < points.length; index += 1) {
      const [dx, dy] = points[index];
      const want = linearByte(rampAStored, 32, 32, sxOf(dx), syOf(dy), windowPair);
      assert.deepEqual(dragged.pixels[index], [want, want, want, 255],
        `the dragged window's blend draws at (${dx}, ${dy})`);
    }
    observations.push({ case: "window-drag", requests: dragRequests.length, windowPair });
    console.error("case done:", "window-drag");

    // Reset keeps the mode and restores the stored window, so the following
    // legs derive their bytes at the identity window again.
    await page.keyboard.press("Shift+r");
    await page.waitForFunction(() => {
      const vp = viewports[0];
      const image = currentImage(vp);
      return image && !vp.overrideWindow && !vp.draftWindow
        && vp.trialInFlight == null && !vp.liveBusy && !vp.mainBusy
        && vp.paintedImage === image && vp.paintedKey === cacheKey(image, vp);
    }, null, { timeout: 20000 });
    await waitBacking(page, 0, fitWant);
    const reset0 = await cellState(page, 0, points);
    assert.equal(reset0.select, "1", "Reset keeps the committed mode");
    for (let index = 0; index < points.length; index += 1) {
      const [dx, dy] = points[index];
      const want = linearByte(rampAStored, 32, 32, sxOf(dx), syOf(dy), [128, 256]);
      assert.deepEqual(reset0.pixels[index], [want, want, want, 255],
        `the fit draw blends again at (${dx}, ${dy})`);
    }
    observations.push({ case: "reset" });
    console.error("case done:", "reset");

    // AC6, the scroll leg. The next image draws its own Linear blend.
    await page.keyboard.press("ArrowDown");
    await waitSettled(page, 0);
    await waitDisplayReply(page, 0);
    const scrolled = await cellState(page, 0, points);
    assert.equal(scrolled.select, "1", "the mode survives the scroll");
    for (let index = 0; index < points.length; index += 1) {
      const [dx, dy] = points[index];
      const want = linearByte(rampA2Stored, 32, 32, sxOf(dx), syOf(dy), [128, 256]);
      assert.deepEqual(scrolled.pixels[index], [want, want, want, 255],
        `the next image's Linear blend draws at (${dx}, ${dy})`);
    }
    observations.push({ case: "scroll" });
    console.error("case done:", "scroll");

    // AC6, the tile leg. Every tile draws its own display raster at the
    // tile's fitted device extent, and the selector stays on the cell.
    await page.keyboard.press("Shift+G");
    const tileBox = await page.evaluate(() => {
      const node = viewports[0].dom.tiles.querySelector("canvas[data-tile='0']");
      const box = node.parentElement.getBoundingClientRect();
      return [box.width, box.height];
    });
    const tileWant = tileTarget(tileBox, dpr, 32, 32, 1, 1);
    await waitTileBacking(page, 0, 0, tileWant);
    const tile0 = await tileState(page, 0, 0, [[4, 7]]);
    assert.equal(tile0.select, "1", "the selector stays Linear in tile mode");
    const tsx = (dx) => (dx + 0.5) * 32 / tileWant[0];
    const tsy = (dy) => (dy + 0.5) * 32 / tileWant[1];
    {
      const want = linearByte(rampA2Stored, 32, 32, tsx(4), tsy(7), [128, 256]);
      assert.deepEqual(tile0.pixels[0], [want, want, want, 255], "the tile draws its own Linear blend");
    }
    await page.keyboard.press("Shift+G");
    await page.waitForTimeout(300);
    observations.push({ case: "tiles", tileWant });
    console.error("case done:", "tiles");

    // AC6, the rotation and flip legs. They are shell placement of the same
    // raster: no new request, the same backing and the committed mode, and
    // the raster's own bytes are unchanged (N1).
    const beforeRotate = (await cellState(page, 0, points));
    const requestsBeforeRotate = previews.headers.length;
    await page.keyboard.press("o");
    await page.waitForTimeout(300);
    await page.keyboard.press("h");
    await page.waitForTimeout(300);
    assert.equal(previews.headers.length, requestsBeforeRotate, "rotation and a flip send no request");
    const rotated = await cellState(page, 0, points);
    assert.equal(rotated.select, "1", "the mode survives rotation and a flip");
    assert.equal(rotated.backing.join("x"), beforeRotate.backing.join("x"), "the raster is unchanged by shell placement");
    assert.deepEqual(rotated.pixels, beforeRotate.pixels, "the raster's bytes are unchanged by shell placement");
    observations.push({ case: "rotation-flip" });
    console.error("case done:", "rotation-flip");

    // AC6, the linked zoom leg. The zoom link moves the second viewport's
    // view but never copies the mode: the first viewport re-derives its
    // target and the second keeps its source-size Nearest reply.
    await viewerAction(page.locator("#link"), "click");
    await page.locator("#link-zoom").click();
    await page.keyboard.press("z");
    const zoomBefore = await cellState(page, 1, points);
    const zoomBox = await page.evaluate(() => {
      const rect = viewports[0].dom.canvas.getBoundingClientRect();
      return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
    });
    await page.mouse.move(zoomBox.x, zoomBox.y);
    await page.mouse.down();
    await page.mouse.move(zoomBox.x, zoomBox.y - 120, { steps: 6 });
    await page.mouse.up();
    await page.waitForFunction((fit) => viewports[0].dom.canvas.width > fit[0], fitWant, { timeout: 20000 });
    await page.waitForTimeout(700);
    const zoomed0 = await cellState(page, 0, points);
    const zoomed1 = await cellState(page, 1, points);
    assert.equal(zoomed0.select, "1", "the zoomed viewport keeps Linear");
    assert.equal(zoomed1.select, "0", "the link never copies the mode");
    assert.equal(zoomed1.source, null, "the linked viewport draws no display reply");
    assert.equal(zoomed1.backing.join("x"), zoomBefore.backing.join("x"), "the linked viewport's reply is unchanged");
    assert.deepEqual(zoomed1.pixels, zoomBefore.pixels, "the linked viewport's own Nearest bytes are unchanged");
    const zoomRequests = previews.headers.slice(requestsBeforeRotate).filter((request) => request.mode === "1");
    assert.ok(zoomRequests.length >= 1, "the zoomed viewport re-derives its display target");
    // N1. The re-derived raster draws the Linear blend at its own extent:
    // the fractional positions of three interior sample points, read from
    // the drawn backing, and the exact bytes the display contract blends
    // there.
    const zoomSide = zoomed0.backing[0];
    const zoomPoints = [0.25, 0.5, 0.75].map((fraction) => Math.floor(zoomSide * fraction));
    const zoomPixels = await cellState(page, 0, zoomPoints.map((dx) => [dx, dx]));
    for (let index = 0; index < zoomPoints.length; index += 1) {
      const dx = zoomPoints[index];
      const want = linearByte(rampA2Stored, 32, 32, (dx + 0.5) * 32 / zoomSide, (dx + 0.5) * 32 / zoomed0.backing[1], [128, 256]);
      assert.deepEqual(zoomPixels.pixels[index], [want, want, want, 255],
        `the zoomed raster blends at (${dx}, ${dx})`);
    }
    await viewerAction(page.locator("#link"), "click");
    await page.locator("#link-zoom").click();
    await page.keyboard.press("Escape");
    observations.push({ case: "linked-zoom", zoomRequests: zoomRequests.length });
    console.error("case done:", "linked-zoom");

    // AC6, Reset keeps the mode. The fit draw is the Linear blend again.
    await page.keyboard.press("Shift+r");
    await waitBacking(page, 0, fitWant);
    const resetZoom = await cellState(page, 0, points);
    assert.equal(resetZoom.select, "1", "Reset keeps the committed mode");
    for (let index = 0; index < points.length; index += 1) {
      const [dx, dy] = points[index];
      const want = linearByte(rampA2Stored, 32, 32, sxOf(dx), syOf(dy), [128, 256]);
      assert.deepEqual(resetZoom.pixels[index], [want, want, want, 255],
        `the fit draw blends again at (${dx}, ${dy})`);
    }
    observations.push({ case: "reset" });
    console.error("case done:", "reset");

    // The D4 ruling: a Linear request over the preview's 8192 by 8192 target
    // cap refuses before the zoom changes. The zoom that would derive the
    // overlarge target is not applied, the cell keeps the last usable frame
    // at its own extent, and the named refusal shows. No request with an
    // over-cap target is ever sent. The zooms run synchronously through the
    // page's own zoomAt, so the refusal is read in the same evaluate.
    const CAP_SENTENCE = "The display target is larger than this preview will draw.";
    const capRun = await page.evaluate((sentence) => {
      const vp = viewports[0];
      const rect = vp.dom.canvas.getBoundingClientRect();
      const x = rect.left + rect.width / 2;
      const y = rect.top + rect.height / 2;
      const scales = [];
      let refused = "";
      for (let step = 0; step < 6; step += 1) {
        zoomAt(vp, x, y, 4);
        scales.push(vp.scale);
        if (document.getElementById("status").textContent === sentence) {
          refused = document.getElementById("status").textContent;
          break;
        }
      }
      return { scales, refused, backing: [vp.dom.canvas.width, vp.dom.canvas.height],
        status: document.getElementById("status").textContent };
    }, CAP_SENTENCE);
    assert.ok(capRun.refused, "the over-cap zoom refused");
    assert.equal(capRun.refused, CAP_SENTENCE, "the named refusal is the cap sentence");
    assert.equal(capRun.status, capRun.refused, "the refusal shows in the sentence line");
    assert.equal(capRun.scales[capRun.scales.length - 1], capRun.scales[capRun.scales.length - 2],
      "the refused zoom changed no scale");
    const usable = capRun.scales[capRun.scales.length - 2];
    const capWant = [Math.round(32 * usable), Math.round(32 * usable)];
    await waitBacking(page, 0, capWant);
    const capPoints = [[17, 21], [200, 200], [390, 390]];
    const capState = await cellState(page, 0, capPoints);
    assert.equal(capState.select, "1", "the cap refusal keeps the committed Linear");
    const csxOf = (dx) => (dx + 0.5) * 32 / capWant[0];
    const csyOf = (dy) => (dy + 0.5) * 32 / capWant[1];
    for (let index = 0; index < capPoints.length; index += 1) {
      const [dx, dy] = capPoints[index];
      const want = linearByte(rampA2Stored, 32, 32, csxOf(dx), csyOf(dy), [128, 256]);
      assert.deepEqual(capState.pixels[index], [want, want, want, 255],
        `the last usable frame still draws its Linear blend at (${dx}, ${dy})`);
    }
    const overCap = previews.headers.filter((request) => request.mode === "1"
      && Number(request.width) * Number(request.height) > 8192 * 8192);
    assert.deepEqual(overCap, [], "no over-cap display request was sent");
    // The following legs derive their bytes at the fit extent again.
    await page.keyboard.press("Shift+r");
    await waitBacking(page, 0, fitWant);
    // F-246 review pass 3, N1. The fit retry commits a display reply at the
    // fit extent, and the cap sentence leaves the status line at that
    // commit's paint, so it does not outlive the refusal that named it.
    const capRetryStatus = await page.evaluate(() => document.getElementById("status").textContent);
    assert.equal(capRetryStatus, "", "the cap sentence clears when the fit retry commits");
    observations.push({ case: "cap-refusal", usable, capWant });
    console.error("case done:", "cap-refusal");

    // AC6, the resize leg. A smaller cell re-derives the target extent and
    // the draw follows it.
    await page.setViewportSize({ width: 900, height: 640 });
    await page.waitForTimeout(400);
    const smallBox = await page.evaluate(() => {
      const box = viewports[0].dom.cell.getBoundingClientRect();
      return [box.width, box.height];
    });
    const smallWant = fitTarget(smallBox, dpr, 32, 32);
    await waitBacking(page, 0, smallWant);
    const resized = await cellState(page, 0, points);
    assert.equal(resized.select, "1", "the mode survives the resize");
    const rsxOf = (dx) => (dx + 0.5) * 32 / smallWant[0];
    const rsyOf = (dy) => (dy + 0.5) * 32 / smallWant[1];
    for (let index = 0; index < points.length; index += 1) {
      const [dx, dy] = points[index];
      const want = linearByte(rampA2Stored, 32, 32, rsxOf(dx), rsyOf(dy), [128, 256]);
      assert.deepEqual(resized.pixels[index], [want, want, want, 255],
        `the resized draw blends at the new extent (${dx}, ${dy})`);
    }
    await page.setViewportSize({ width: 1600, height: 1000 });
    observations.push({ case: "resize", smallWant });
    console.error("case done:", "resize");

    // AC11's local half. A supported image commits through the same selector
    // that refused nothing here; the waveform's named refusal runs in the
    // remote half, where this environment's waveform source lives.
    await choose(page, 1, 1);
    await waitDisplayReply(page, 1);
    const retry = await cellState(page, 1, points);
    assert.equal(retry.select, "1", "a supported image retries and commits");
    assert.ok(retry.source, "the supported retry drew a display reply");
    observations.push({ case: "supported-retry" });
    console.error("case done:", "supported-retry");

    // The D1 ruling: a settled Linear's switch back to Nearest commits. The
    // Nearest reply is the source-size reply, whose interpMode is null, so
    // the commit path must accept it, commit Nearest and clear the trial.
    // The drawn bytes return to the stored texels, which differ from the
    // Linear fit blend of the same state at every interior point.
    await choose(page, 0, 0);
    await page.waitForFunction(() => viewports[0].dom.interpSelect.value === "0", null, { timeout: 20000 });
    const backNearest = await cellState(page, 0, points);
    assert.equal(backNearest.select, "0", "the selector follows the committed Nearest");
    assert.equal(backNearest.interpolation, 0, "the committed mode is Nearest");
    assert.equal(backNearest.trial, null, "no trial lingers after the commit");
    assert.equal(backNearest.source, null, "the Nearest commit drew the source-size reply");
    let nearestDiffers = false;
    for (let index = 0; index < points.length; index += 1) {
      const [x, y] = points[index];
      const want = windowByte(128, 256, rampA2Stored[y * 32 + x]);
      assert.deepEqual(backNearest.pixels[index], [want, want, want, 255],
        `the Nearest commit draws the stored texel at (${x}, ${y})`);
      if (backNearest.pixels[index][0] !== resetZoom.pixels[index][0]) nearestDiffers = true;
    }
    assert.ok(nearestDiffers, "the Nearest commit really redrew the Linear cell");
    observations.push({ case: "linear-back-to-nearest", cell0: backNearest });
    console.error("case done:", "linear-back-to-nearest");

    // The D1 ruling after review pass 2, the link half. The zoom link moves
    // the committed Linear cell's scale too, so a linked zoom can carry it
    // over the 8192 by 8192 target cap. Two admitted zooms move the linked
    // cell under the cap and it re-derives its own target, and the third
    // refuses before any geometry changes: the linked cell keeps its own
    // scale, its backing and its last usable frame, the named refusal shows
    // in the sentence line, and no over-cap request is ever sent.
    await viewerAction(page.locator("#link"), "click");
    await page.locator("#link-zoom").click();
    await page.keyboard.press("Escape");
    const linkBox = await page.evaluate(() => {
      const rect = viewports[0].dom.canvas.getBoundingClientRect();
      return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
    });
    const linkBackingBefore = (await cellState(page, 1, [])).backing;
    const linkZoom = async () => {
      await page.evaluate(({ x, y }) => {
        zoomAt(viewports[0], x, y, 4);
        copyZoom(viewports[0]);
      }, linkBox);
    };
    await linkZoom();
    await linkZoom();
    await page.waitForFunction((old) => {
      const canvas = viewports[1].dom.canvas;
      return canvas.width !== old[0] || canvas.height !== old[1];
    }, linkBackingBefore, { timeout: 20000 });
    await page.waitForTimeout(300);
    const linkUsable = await cellState(page, 1, points);
    const linkStatus = await page.evaluate(() => document.getElementById("status").textContent);
    // F-246 review pass 3, S1. The refused link's own claim is the linked
    // cell's geometry: its scale and its zoom label, read after the last
    // admitted zoom and asserted against the refused zoom's result below,
    // so disabling the link's own refusal goes red on the geometry it
    // would have kept.
    const linkKeptView = await page.evaluate(() => ({
      scale: viewports[1].scale,
      zoom: (viewports[1].dom.corners.br.textContent || "").split("\n")[1],
    }));
    const linkRun = await page.evaluate(() => {
      const rect = viewports[0].dom.canvas.getBoundingClientRect();
      zoomAt(viewports[0], rect.left + rect.width / 2, rect.top + rect.height / 2, 4);
      copyZoom(viewports[0]);
      return {
        status: document.getElementById("status").textContent,
        targetScale: viewports[1].scale,
        sourceScale: viewports[0].scale,
      };
    });
    assert.equal(linkRun.targetScale, linkKeptView.scale,
      "the refused link keeps the linked cell's own scale");
    const linkZoomAfter = await page.evaluate(() =>
      (viewports[1].dom.corners.br.textContent || "").split("\n")[1]);
    assert.equal(linkZoomAfter, linkKeptView.zoom,
      "the refused link keeps the linked cell's zoom label");
    assert.equal(linkRun.status, CAP_SENTENCE, "the linked zoom shows the named cap refusal");
    const linkRefused = await cellState(page, 1, points);
    assert.equal(linkRefused.select, "1", "the refused link keeps the committed Linear");
    assert.deepEqual(linkRefused.backing, linkUsable.backing,
      "the refused link keeps the last usable backing");
    assert.deepEqual(linkRefused.pixels, linkUsable.pixels,
      "the refused link keeps the last usable frame's bytes");
    const linkRequests = previews.headers.filter((request) => request.mode === "1"
      && Number(request.width) * Number(request.height) > 8192 * 8192);
    assert.deepEqual(linkRequests, [], "no over-cap display request was sent by the link");
    observations.push({ case: "cap-refusal-link", linkStatus, targetScale: linkRun.targetScale });
    console.error("case done:", "cap-refusal-link");
    await viewerAction(page.locator("#link"), "click");
    await page.locator("#link-zoom").click();
    await page.keyboard.press("Escape");

    // The D1 ruling after review pass 2, the choice half. A Nearest cell
    // zoomed past the cap derives no display request, so the zoom gesture
    // admits it, and choosing Linear there would send a target over the
    // cap. The choice refuses before any geometry changes: no trial, the
    // committed Nearest keeps the selector, the zoomed cell keeps its last
    // usable frame, the named refusal shows, and no request is sent.
    const choiceCapBefore = await cellState(page, 0, points);
    const choiceCapRun = await page.evaluate(() => {
      const vp = viewports[0];
      const before = { scale: vp.scale, backing: [vp.dom.canvas.width, vp.dom.canvas.height] };
      chooseInterpolation(vp, 1);
      return {
        scale: vp.scale,
        backing: [vp.dom.canvas.width, vp.dom.canvas.height],
        select: vp.dom.interpSelect.value,
        interpolation: vp.interpolation,
        trial: vp.interpTrial ? vp.interpTrial.mode : null,
        status: document.getElementById("status").textContent,
        before,
      };
    });
    assert.ok(choiceCapRun.scale * 32 > 8192,
      "the zoomed Nearest cell's Linear target would exceed the cap");
    assert.equal(choiceCapRun.status, CAP_SENTENCE, "the choice shows the named cap refusal");
    assert.equal(choiceCapRun.select, "0", "the refused choice keeps the committed Nearest");
    assert.equal(choiceCapRun.interpolation, 0, "the refused choice commits no mode");
    assert.equal(choiceCapRun.trial, null, "the refused choice leaves no trial");
    assert.equal(choiceCapRun.scale, choiceCapRun.before.scale, "the refused choice changed no scale");
    assert.deepEqual(choiceCapRun.backing, choiceCapRun.before.backing,
      "the refused choice changed no backing");
    const choiceCapAfter = await cellState(page, 0, points);
    assert.deepEqual(choiceCapAfter.pixels, choiceCapBefore.pixels,
      "the refused choice keeps the last usable frame's bytes");
    const choiceRequests = previews.headers.filter((request) => request.mode === "1"
      && Number(request.width) * Number(request.height) > 8192 * 8192);
    assert.deepEqual(choiceRequests, [], "no over-cap display request was sent by the choice");
    observations.push({ case: "cap-refusal-choice", scale: choiceCapRun.scale });
    console.error("case done:", "cap-refusal-choice");

    // F-246 review pass 3, D1, D2 and N1. A device pixel ratio change
    // re-derives the committed Linear cell's target over the cap: the pump's
    // send point refuses, the kept raster keeps its CSS extent at the named
    // zoom so the picture on screen stays the size the zoom label names,
    // and the window drag and the window choice refuse before they send, so
    // no over-cap request reaches the wire and the corner keeps naming the
    // window actually drawn. The ratio returns to 1 and the sentence leaves
    // with the refusal, and a Nearest commit and an admitted one to one
    // clear it the same way.
    await page.evaluate(() => setActive(1));
    const ratioSession = await page.context().newCDPSession(page);
    const ratioBefore = await page.evaluate(() => {
      const vp = viewports[1];
      const rect = vp.dom.canvas.getBoundingClientRect();
      return {
        stamp: vp.layoutStamp,
        css: [rect.width, rect.height],
        backing: [vp.dom.canvas.width, vp.dom.canvas.height],
        scale: vp.scale,
        aspectX: vp.aspectX,
        imageWidth: vp.imageWidth,
        fitted: fitScale(vp),
        window: (vp.dom.corners.br.textContent || "").split("\n")[0],
        label: (vp.dom.corners.br.textContent || "").split("\n")[1],
      };
    });
    assert.ok(ratioBefore.scale * ratioBefore.imageWidth * ratioBefore.aspectX <= 8192
      && ratioBefore.scale * 2 * ratioBefore.imageWidth * ratioBefore.aspectX > 8192,
      "the cell is zoomed near the cap: under it at ratio 1, over it at ratio 2");
    const ratioMark = previews.headers.length;
    await changeRatio(page, ratioSession, 2);
    await page.waitForFunction((stamp) => viewports[1].layoutStamp !== stamp,
      ratioBefore.stamp, { timeout: 20000 });
    await page.waitForFunction((sentence) => document.getElementById("status").textContent === sentence,
      CAP_SENTENCE, { timeout: 20000 });
    const ratioAtTwo = await page.evaluate(() => {
      const vp = viewports[1];
      const rect = vp.dom.canvas.getBoundingClientRect();
      return {
        stamp: vp.layoutStamp,
        css: [rect.width, rect.height],
        backing: [vp.dom.canvas.width, vp.dom.canvas.height],
        scale: vp.scale,
        status: document.getElementById("status").textContent,
      };
    });
    assert.equal(ratioAtTwo.status, CAP_SENTENCE, "the ratio change shows the named cap refusal");
    assert.deepEqual(ratioAtTwo.backing, ratioBefore.backing,
      "the refused ratio change keeps the kept raster's backing");
    // D2. The kept raster lays out at the extent the named zoom lays out,
    // the picture extent the scale names, not grey.width over the new ratio,
    // which would halve the picture on screen while the label stays true.
    const namedExtent = ratioBefore.scale * ratioBefore.imageWidth * ratioBefore.aspectX;
    assert.ok(Math.abs(ratioAtTwo.css[0] - namedExtent) <= 1
      && Math.abs(ratioAtTwo.css[0] - ratioBefore.css[0]) <= 1,
      "the kept raster keeps its CSS extent at the named zoom");
    assert.equal(ratioAtTwo.scale, ratioBefore.scale, "the refused ratio change keeps the scale");
    const labelAtTwo = await page.evaluate(() => Math.round(viewports[1].scale / fitScale(viewports[1]) * 100) + "%");
    assert.equal(ratioBefore.label, "Zoom " + labelAtTwo, "the zoom label names the scale before the change");
    const labelReadAtTwo = await page.evaluate(() =>
      (viewports[1].dom.corners.br.textContent || "").split("\n")[1]);
    assert.equal(labelReadAtTwo, "Zoom " + labelAtTwo, "the zoom label stays true across the refused change");
    assert.deepEqual(previews.headers.slice(ratioMark).filter((request) => request.mode === "1"), [],
      "the pump sends no display request at ratio 2");

    // D1, the window drag. The live drag refuses before the draft is
    // written and before its request is built: the corner keeps naming the
    // window the screen shows, and no request rides the wire.
    const dragMark = previews.headers.length;
    await page.keyboard.press("w");
    const dragBox = await page.evaluate(() => {
      const rect = viewports[1].dom.canvas.getBoundingClientRect();
      return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
    });
    await page.mouse.move(dragBox.x, dragBox.y);
    await page.mouse.down();
    await page.mouse.move(dragBox.x + 60, dragBox.y + 40, { steps: 8 });
    await page.mouse.up();
    const dragAtTwo = await page.evaluate(() => ({
      window: (viewports[1].dom.corners.br.textContent || "").split("\n")[0],
      status: document.getElementById("status").textContent,
    }));
    assert.deepEqual(previews.headers.slice(dragMark).filter((request) => request.mode === "1"), [],
      "the window drag sends no display request over the cap");
    assert.equal(dragAtTwo.window, ratioBefore.window,
      "the corner keeps naming the window actually drawn");
    assert.equal(dragAtTwo.status, CAP_SENTENCE, "the refused drag shows the named cap refusal");

    // D1, the window choice. The trial refuses before it is sent: no
    // request, the committed window stays, the corner stays true.
    const choiceMark = previews.headers.length;
    await page.evaluate(() => chooseWindow(viewports[1],
      { override: { center: "90", width: "280", fn: "LINEAR" } }));
    await page.waitForTimeout(300);
    const choiceAtTwo = await page.evaluate(() => ({
      window: (viewports[1].dom.corners.br.textContent || "").split("\n")[0],
      status: document.getElementById("status").textContent,
    }));
    assert.deepEqual(previews.headers.slice(choiceMark).filter((request) => request.mode === "1"), [],
      "the window choice sends no display request over the cap");
    assert.equal(choiceAtTwo.window, ratioBefore.window,
      "the refused choice keeps the drawn window in the corner");
    assert.equal(choiceAtTwo.status, CAP_SENTENCE, "the refused choice shows the named cap refusal");

    // N1, the ratio's return. The refusal no longer holds, and the sentence
    // leaves the status line at the relayout's paint.
    await changeRatio(page, ratioSession, 1);
    await page.waitForFunction((stamp) => viewports[1].layoutStamp !== stamp,
      ratioAtTwo.stamp, { timeout: 20000 });
    const backAtOne = await page.evaluate(() => {
      const vp = viewports[1];
      const rect = vp.dom.canvas.getBoundingClientRect();
      return {
        status: document.getElementById("status").textContent,
        css: [rect.width, rect.height],
        backing: [vp.dom.canvas.width, vp.dom.canvas.height],
      };
    });
    assert.equal(backAtOne.status, "", "the cap sentence clears when the ratio returns to 1");
    assert.deepEqual(backAtOne.backing, ratioBefore.backing, "the return keeps the raster");
    assert.ok(Math.abs(backAtOne.css[0] - ratioBefore.css[0]) <= 1,
      "the return keeps the named extent");

    // N1, the Nearest commit and the admitted one to one. The over-cap zoom
    // refuses again under Linear, the Nearest commit draws the source-size
    // reply and the sentence leaves at that paint, and the admitted
    // one-to-one keeps it away.
    await page.evaluate(() => {
      const rect = viewports[1].dom.canvas.getBoundingClientRect();
      zoomAt(viewports[1], rect.left + rect.width / 2, rect.top + rect.height / 2, 4);
    });
    const reRefused = await page.evaluate(() => document.getElementById("status").textContent);
    assert.equal(reRefused, CAP_SENTENCE, "the over-cap zoom shows the sentence again");
    await choose(page, 1, 0);
    await page.waitForFunction(() => viewports[1].dom.interpSelect.value === "0"
      && !viewports[1].interpTrial, null, { timeout: 20000 });
    const nearestCleared = await page.evaluate(() => document.getElementById("status").textContent);
    assert.equal(nearestCleared, "", "the cap sentence clears when the Nearest commit lands");
    await page.keyboard.press("\\");
    await page.waitForFunction(() => viewports[1].zoomMode === "one", null, { timeout: 20000 })
      .catch(async (error) => {
        console.error("Nearest 1:1 state:", await page.evaluate(() => ({
          focus: document.activeElement?.outerHTML.slice(0, 150), activeCell,
          zoom: viewports[1].zoomMode, status: document.getElementById("status").textContent,
        })));
        throw error;
      });
    const oneToOneCleared = await page.evaluate(() => ({
      status: document.getElementById("status").textContent,
      mode: viewports[1].zoomMode,
    }));
    assert.equal(oneToOneCleared.mode, "one", "the Nearest one to one is admitted");
    assert.equal(oneToOneCleared.status, "", "the admitted one to one keeps the sentence away");
    await page.evaluate(() => setActive(0));
    observations.push({ case: "ratio-refusal", atTwo: ratioAtTwo, backAtOne });
    console.error("case done:", "ratio-refusal");

    // F-246 review pass 4, the lead ruling. Cell 0 is the multi-image A
    // series, committed Linear, zoomed to a target under the 8192 by 8192
    // device pixel cap at ratio 1 and over it at ratio 2, which the single
    // image cell of the pass 3 ratio row could not show. D1: the scroll's
    // neighbour prefetch builds its requests through the one display request
    // builder, so the builder's own cap check refuses them before any
    // request is built and nothing over the cap reaches the wire. D2: the
    // scroll itself still lands, the view index advances over the kept
    // frame, and the draw it owes is honoured at the first layout where the
    // refusal no longer holds, so the counter reads the image the cell
    // names. S1 follows on the same cell: a refusal that begins during a
    // window drag, after the live trial's request is already on the wire,
    // names the sentence at the live tail's re-ask.
    await page.keyboard.press("Shift+r");
    await waitSettled(page, 0);
    await page.waitForTimeout(300);
    await choose(page, 0, 1);
    await waitDisplayReply(page, 0);
    const pass4FitBox = (await cellState(page, 0, [])).cellBox;
    const pass4Fit = fitTarget(pass4FitBox, dpr, 32, 32);
    await waitBacking(page, 0, pass4Fit);
    // The earlier legs left the series wherever their scrolls did, so the
    // rows start from the first image and one ArrowDown names image 2.
    for (let up = 0; up < 4; up += 1) {
      const at = await page.evaluate(() => viewports[0].viewIndex);
      if (at === 0) break;
      await page.keyboard.press("ArrowUp");
      await waitSettled(page, 0);
    }
    assert.equal(await page.evaluate(() => viewports[0].viewIndex), 0,
      "the pass 4 rows start at the first image of the series");
    // D1, review pass 9. The zoom-in from fit is the change that reaches
    // the large extent, so the budget estimate's drawn side is the display
    // request the visible draw names, not the fit grey still in the cache:
    // a cache reading would pass every neighbour at this extent, and the
    // neighbour replies would evict the drawn grey and keep every later
    // change at the zoom prefetching. The zoom-in change asks for the
    // drawn image alone, and after an invert then a scroll the grey the
    // reader is looking at is still cached.
    const pass9ZoomMark = previews.headers.length;
    const pass4Zoom = await page.evaluate(() => {
      const vp = viewports[0];
      const rect = vp.dom.canvas.getBoundingClientRect();
      const x = rect.left + rect.width / 2;
      const y = rect.top + rect.height / 2;
      zoomAt(vp, x, y, 4);
      zoomAt(vp, x, y, 4);
      return { scale: vp.scale };
    });
    const pass4Want = Math.round(32 * pass4Zoom.scale);
    await waitBacking(page, 0, [pass4Want, pass4Want]);
    assert.ok(pass4Want <= 8192 && pass4Want * 2 > 8192,
      "the cell is zoomed near the cap: under it at ratio 1, over it at ratio 2");
    const pass9Budget = await page.evaluate(() => CACHE_BYTE_BUDGET);
    assert.ok(pass4Want * pass4Want * 2 > pass9Budget,
      "two display greys at the zoomed extent cannot sit beside each other in the cache budget");
    const pass9ZoomDraws = previews.headers.slice(pass9ZoomMark)
      .filter((request) => request.mode === "1");
    assert.equal(pass9ZoomDraws.length, 1,
      "the zoom-in change asks for the drawn image alone: no neighbour at the large extent is sent (review pass 9, D1)");
    let pass9ZoomPaint = null;
    for (let waited = 0; waited < 200; waited += 1) {
      pass9ZoomPaint = await page.evaluate(() => ({
        key: viewports[0].paintedKey === cacheKey(currentImage(viewports[0]), viewports[0]),
        busy: viewports[0].mainBusy || viewports[0].liveBusy,
      }));
      if (pass9ZoomPaint.key && !pass9ZoomPaint.busy) break;
      await page.waitForTimeout(100);
    }
    assert.ok(pass9ZoomPaint.key && !pass9ZoomPaint.busy,
      "the zoom-in paints inside the suite's display-wait margin");
    const pass9ZoomServed = pass9ZoomDraws.map((request) => request.served)
      .filter((served) => served !== null);
    assert.ok(pass9ZoomServed.length >= 1, "the zoom-in change's request is answered");
    assert.equal(Math.min(...pass9ZoomServed), pass9ZoomDraws[0].served,
      "the visible draw's forward is the first of the zoom-in change's forwards to come back");
    // The change after the zoom-in, then the scroll: each asks for the
    // drawn image alone, and the grey the reader is looking at stays in the
    // cache, because no neighbour reply evicted it.
    const pass9InvertMark = previews.headers.length;
    await viewerAction(page.locator("#invert"), "click");
    let pass9InvertPaint = null;
    for (let waited = 0; waited < 200; waited += 1) {
      pass9InvertPaint = await page.evaluate(() => ({
        key: viewports[0].paintedKey === cacheKey(currentImage(viewports[0]), viewports[0]),
        busy: viewports[0].mainBusy || viewports[0].liveBusy,
      }));
      if (pass9InvertPaint.key && !pass9InvertPaint.busy) break;
      await page.waitForTimeout(100);
    }
    const pass9InvertDraws = previews.headers.slice(pass9InvertMark)
      .filter((request) => request.mode === "1");
    assert.ok(pass9InvertPaint.key && !pass9InvertPaint.busy,
      "the invert after the zoom-in paints inside the suite's display-wait margin");
    assert.equal(pass9InvertDraws.length, 1,
      "the change after the zoom-in asks for the drawn image alone");
    const pass9BeforeScrollIndex = await page.evaluate(() => viewports[0].viewIndex);
    const pass9ScrollMark = previews.headers.length;
    await page.keyboard.press("ArrowDown");
    let pass9ScrollPaint = null;
    for (let waited = 0; waited < 200; waited += 1) {
      pass9ScrollPaint = await page.evaluate(() => ({
        key: viewports[0].paintedKey === cacheKey(currentImage(viewports[0]), viewports[0]),
        busy: viewports[0].mainBusy || viewports[0].liveBusy,
        index: viewports[0].viewIndex,
      }));
      if (pass9ScrollPaint.key && !pass9ScrollPaint.busy
        && pass9ScrollPaint.index === pass9BeforeScrollIndex + 1) break;
      await page.waitForTimeout(100);
    }
    const pass9ScrollDraws = previews.headers.slice(pass9ScrollMark)
      .filter((request) => request.mode === "1");
    assert.ok(pass9ScrollPaint.key && !pass9ScrollPaint.busy,
      "the scroll after the invert paints inside the suite's display-wait margin");
    assert.equal(pass9ScrollPaint.index, pass9BeforeScrollIndex + 1,
      "the scroll lands on the image after the drawn one");
    assert.equal(pass9ScrollDraws.length, 1,
      "the scroll asks for the frame it names alone");
    assert.ok(await page.evaluate(() => cache.has(viewports[0].paintedKey)),
      "the drawn grey is still cached after the invert and the scroll: no neighbour reply evicted the image the reader is looking at");
    // The rows below name the first image uninverted at this extent, so the
    // row restores that state before the refusal rows act.
    await page.keyboard.press("ArrowUp");
    await waitSettled(page, 0);
    await viewerAction(page.locator("#invert"), "click");
    await waitSettled(page, 0);
    // D1, review pass 10. The pass 9 extent keeps every neighbour out of
    // the budget, so it cannot see the band where the old per-neighbour
    // check passed all three. The zoom-out lands near 4800 square, where
    // one display grey is about 23 MB: the budget of 64 MiB holds the
    // drawn grey and one neighbour, and not the drawn grey and three, so
    // the schedule admits one neighbour, and after an invert then a scroll
    // the grey the reader is looking at is still cached.
    const pass10Before = await page.evaluate(() => viewports[0].scale);
    const pass10ZoomMark = previews.headers.length;
    const pass10Zoom = await page.evaluate(() => {
      const vp = viewports[0];
      const rect = vp.dom.canvas.getBoundingClientRect();
      const x = rect.left + rect.width / 2;
      const y = rect.top + rect.height / 2;
      zoomAt(vp, x, y, 4800 / (32 * vp.scale));
      return { scale: vp.scale };
    });
    const pass10Want = Math.round(32 * pass10Zoom.scale);
    await waitBacking(page, 0, [pass10Want, pass10Want]);
    await waitGateIdle(page);
    const pass10Budget = await page.evaluate(() => CACHE_BYTE_BUDGET);
    assert.ok(Math.abs(pass10Want - 4800) <= 40,
      "the pass 10 row zooms to an extent near 4800 square");
    assert.ok(pass10Want * pass10Want * 2 <= pass10Budget && pass10Want * pass10Want * 4 > pass10Budget,
      "the pass 10 extent's budget holds two display greys and not four");
    const pass10ZoomDraws = previews.headers.slice(pass10ZoomMark)
      .filter((request) => request.mode === "1");
    assert.equal(pass10ZoomDraws.length, 2,
      "the zoom to the mid extent asks for the drawn grey and the one neighbour the budget holds, not three (review pass 10, D1)");
    const pass10InvertMark = previews.headers.length;
    await viewerAction(page.locator("#invert"), "click");
    let pass10InvertPaint = null;
    for (let waited = 0; waited < 200; waited += 1) {
      pass10InvertPaint = await page.evaluate(() => ({
        key: viewports[0].paintedKey === cacheKey(currentImage(viewports[0]), viewports[0]),
        busy: viewports[0].mainBusy || viewports[0].liveBusy,
      }));
      if (pass10InvertPaint.key && !pass10InvertPaint.busy) break;
      await page.waitForTimeout(100);
    }
    await waitGateIdle(page);
    assert.ok(pass10InvertPaint.key && !pass10InvertPaint.busy,
      "the invert at the mid extent paints inside the suite's display-wait margin");
    const pass10InvertDraws = previews.headers.slice(pass10InvertMark)
      .filter((request) => request.mode === "1");
    assert.equal(pass10InvertDraws.length, 2,
      "the invert at the mid extent asks for its own inverted grey and the one neighbour the budget holds, not three");
    const pass10ScrollIndex = await page.evaluate(() => viewports[0].viewIndex);
    const pass10ScrollMark = previews.headers.length;
    await page.keyboard.press("ArrowDown");
    let pass10ScrollPaint = null;
    for (let waited = 0; waited < 200; waited += 1) {
      pass10ScrollPaint = await page.evaluate(() => ({
        key: viewports[0].paintedKey === cacheKey(currentImage(viewports[0]), viewports[0]),
        busy: viewports[0].mainBusy || viewports[0].liveBusy,
        index: viewports[0].viewIndex,
      }));
      if (pass10ScrollPaint.key && !pass10ScrollPaint.busy
        && pass10ScrollPaint.index === pass10ScrollIndex + 1) break;
      await page.waitForTimeout(100);
    }
    await waitGateIdle(page);
    assert.ok(pass10ScrollPaint.key && !pass10ScrollPaint.busy,
      "the scroll at the mid extent paints inside the suite's display-wait margin");
    const pass10ScrollDraws = previews.headers.slice(pass10ScrollMark)
      .filter((request) => request.mode === "1");
    assert.equal(pass10ScrollDraws.length, 1,
      "the scroll at the mid extent sends the one neighbour the budget holds: its own grey is already cached from the invert's neighbour, and the two further neighbours would push the drawn grey out of the cache");
    assert.equal(pass10ScrollPaint.index, pass10ScrollIndex + 1,
      "the mid extent's scroll lands on the image after the drawn one");
    assert.ok(await page.evaluate(() => cache.has(viewports[0].paintedKey)),
      "the drawn grey is still cached after the invert and the scroll at the mid extent: no neighbour reply evicted the image the reader is looking at (review pass 10, D1)");
    // The refusal rows below need the pass 9 extent and the first image
    // uninverted, so the row scrolls back, un-inverts and zooms back.
    await page.keyboard.press("ArrowUp");
    await waitSettled(page, 0);
    await waitGateIdle(page);
    await viewerAction(page.locator("#invert"), "click");
    await waitSettled(page, 0);
    await waitGateIdle(page);
    await page.evaluate((scale) => {
      const vp = viewports[0];
      const rect = vp.dom.canvas.getBoundingClientRect();
      const x = rect.left + rect.width / 2;
      const y = rect.top + rect.height / 2;
      zoomAt(vp, x, y, scale / vp.scale);
    }, pass10Before);
    await waitBacking(page, 0, [Math.round(32 * pass10Before), Math.round(32 * pass10Before)]);
    await waitGateIdle(page);
    await waitSettled(page, 0);
    await page.evaluate(() => setActive(0));
    const pass4Session = await page.context().newCDPSession(page);
    const pass4Mark = previews.headers.length;
    await changeRatio(page, pass4Session, 2);
    await page.waitForFunction((sentence) => document.getElementById("status").textContent === sentence,
      CAP_SENTENCE, { timeout: 20000 });
    await page.waitForTimeout(300);
    assert.deepEqual(previews.headers.slice(pass4Mark).filter((request) => request.mode === "1"
      && Number(request.width) * Number(request.height) > 8192 * 8192), [],
      "the refused relayout sends no display request over the cap");

    // D1. One ArrowDown in the refused state: the pump refuses at the cap
    // before its own send point, so no neighbour prefetch is scheduled from
    // it and the wire stays empty of display requests over the cap.
    const pass4ScrollMark = previews.headers.length;
    await page.keyboard.press("ArrowDown");
    await page.waitForTimeout(400);
    const scrolledInRefusal = await page.evaluate(() => {
      const vp = viewports[0];
      return {
        viewIndex: vp.viewIndex,
        painted: seriesOf(vp).images.indexOf(vp.paintedImage),
        status: document.getElementById("status").textContent,
      };
    });
    assert.equal(scrolledInRefusal.viewIndex, 1, "the scroll lands in the refused state");
    assert.equal(scrolledInRefusal.painted, 0, "the kept frame still shows the image it was drawn for");
    assert.equal(scrolledInRefusal.status, CAP_SENTENCE, "the refusal names the held state");
    assert.deepEqual(previews.headers.slice(pass4ScrollMark).filter((request) => request.mode === "1"
      && Number(request.width) * Number(request.height) > 8192 * 8192), [],
      "the scroll's prefetch sends no display request over the cap");
    observations.push({ case: "cap-refusal-prefetch", viewIndex: scrolledInRefusal.viewIndex });
    console.error("case done:", "cap-refusal-prefetch");

    // D2. The ratio returns to 1 and the first layout honours the draw the
    // refused scroll owed: the cell draws the image the scroll named, the
    // counter and the corner read it, and the sentence left with the
    // refusal. The drawn bytes are image 2's own Linear blend at the zoomed
    // extent, PS3.3 C.11.2.1.2.1's identity window.
    const stampInRefusal = await page.evaluate(() => viewports[0].layoutStamp);
    await changeRatio(page, pass4Session, 1);
    await page.waitForFunction((stamp) => viewports[0].layoutStamp !== stamp,
      stampInRefusal, { timeout: 20000 });
    // The zoom row's neighbour renders may still be queued at the render
    // gate, and the honoured draw must not wait behind them.
    await waitGateIdle(page);
    let drawHonoured = null;
    // The honoured draw is the scroll's own request, first in the page's
    // dispatch order, which is not the server's admission order (review
    // pass 7, D1, review pass 11, D1), and the gate was drained before the
    // ratio change, so the wait covers one render, about six seconds
    // measured on this host, inside the suite's twenty second display-wait
    // margin.
    for (let waited = 0; waited < 200; waited += 1) {
      drawHonoured = await page.evaluate(() => {
        const vp = viewports[0];
        return {
          painted: seriesOf(vp).images.indexOf(vp.paintedImage),
          busy: vp.mainBusy || vp.liveBusy,
        };
      });
      if (drawHonoured.painted === 1 && !drawHonoured.busy) break;
      await page.waitForTimeout(100);
    }
    assert.equal(drawHonoured.painted, 1,
      "the cleared refusal draws the image the scroll named");
    const recovered = await page.evaluate(() => {
      const vp = viewports[0];
      return {
        viewIndex: vp.viewIndex,
        painted: seriesOf(vp).images.indexOf(vp.paintedImage),
        counter: document.getElementById("counter").textContent,
        corner: (vp.dom.corners.bl.textContent || "").split("\n")[0],
        status: document.getElementById("status").textContent,
        grey: [vp.grey.width, vp.grey.height],
      };
    });
    assert.equal(recovered.viewIndex, 1, "the recovery keeps the scrolled view index");
    assert.equal(recovered.counter, "2 / 4", "the counter reads the drawn image");
    assert.equal(recovered.corner, "Image 2 / 4", "the corner names the drawn image");
    assert.equal(recovered.status, "", "the sentence left with the refusal");
    assert.deepEqual(recovered.grey, [pass4Want, pass4Want],
      "the recovered draw names the zoomed extent again");
    const pass4Points = [
      [Math.round(pass4Want / 2), Math.round(pass4Want / 2)],
      [Math.round(pass4Want / 4), Math.round(pass4Want / 4)],
    ];
    const recoveredState = await cellState(page, 0, pass4Points);
    for (let index = 0; index < pass4Points.length; index += 1) {
      const [dx, dy] = pass4Points[index];
      const want = linearByte(rampA2Stored, 32, 32,
        (dx + 0.5) * 32 / pass4Want, (dy + 0.5) * 32 / pass4Want, [128, 256]);
      assert.deepEqual(recoveredState.pixels[index], [want, want, want, 255],
        `the recovered draw blends image 2 at (${dx}, ${dy})`);
    }
    observations.push({ case: "cap-refusal-scroll-draw", counter: recovered.counter });
    console.error("case done:", "cap-refusal-scroll-draw");
    // The honoured draw's neighbour renders may still be queued at the
    // render gate, and the drag row's live trial must not wait behind them.
    await waitGateIdle(page);

    // S1. A refusal that begins during a window drag. The drag starts at
    // ratio 1 and its live trial's request is held on the wire, the ratio
    // goes to 2 mid-drag, and the reply's paint ends in the live tail, whose
    // re-ask finds the refusal and names the sentence for the active cell.
    // The delayed route holds every preview reply while the row runs, so the
    // ratio change reliably lands while the trial is in flight.
    const preDragCorner = await page.evaluate(() =>
      (viewports[0].dom.corners.br.textContent || "").split("\n")[0]);
    const delayPreviews = { on: true };
    const delayRoute = async (route) => {
      if (delayPreviews.on) await new Promise((resolve) => setTimeout(resolve, 1500));
      await route.fallback();
    };
    await page.route("**/preview", delayRoute);
    await page.keyboard.press("w");
    const pass4DragBox = await page.evaluate(() => {
      const rect = viewports[0].dom.canvas.getBoundingClientRect();
      return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
    });
    await page.mouse.move(pass4DragBox.x, pass4DragBox.y);
    await page.mouse.down();
    await page.mouse.move(pass4DragBox.x + 30, pass4DragBox.y + 20, { steps: 3 });
    await page.waitForFunction(() => viewports[0].liveBusy === true, null, { timeout: 20000 });
    await page.mouse.move(pass4DragBox.x + 45, pass4DragBox.y + 30, { steps: 3 });
    await changeRatio(page, pass4Session, 2);
    await page.waitForFunction(() => viewports[0].liveBusy === false, null, { timeout: 20000 });
    const midDrag = await page.evaluate(() => ({
      status: document.getElementById("status").textContent,
      draft: Boolean(viewports[0].draftWindow),
      live: viewports[0].liveBusy,
      window: (viewports[0].dom.corners.br.textContent || "").split("\n")[0],
    }));
    assert.ok(midDrag.draft, "the drag keeps its draft across the refusal");
    assert.equal(midDrag.live, false, "the live trial ended before the re-ask");
    assert.equal(midDrag.status, CAP_SENTENCE,
      "the mid-drag refusal names the sentence at the live tail's re-ask");
    assert.notEqual(midDrag.window, preDragCorner,
      "the live paint drew the drag window the refusal interrupted");
    assert.deepEqual(previews.headers.filter((request) => request.mode === "1"
      && Number(request.width) * Number(request.height) > 8192 * 8192), [],
      "the drag sends no display request over the cap");
    delayPreviews.on = false;
    await page.mouse.up();
    await page.waitForTimeout(300);
    // D2. The corner is compared with the window the draw reports it used,
    // the numbers the reply carried and the name recorded at that draw,
    // never with an earlier corner reading: the refused commit repainted the
    // corner to the drawn window after the drag end cleared the draft the
    // old reading named, a draft the refusal never drew.
    const dragEnd = await page.evaluate(() => {
      const vp = viewports[0];
      const word = vp.paintedWindowWord;
      return {
        status: document.getElementById("status").textContent,
        corner: (vp.dom.corners.br.textContent || "").split("\n")[0],
        drawn: "WW " + vp.shownWindow.width + "  WL " + vp.shownWindow.center
          + (word ? "  " + word : "") + autoWords(vp.shownWindow.auto),
      };
    });
    assert.equal(dragEnd.corner, dragEnd.drawn,
      "the refused commit repaints the corner to the window the draw used");
    assert.equal(dragEnd.status, CAP_SENTENCE, "the refused commit keeps the named sentence");
    await page.unroute("**/preview", delayRoute);
    await changeRatio(page, pass4Session, 1);
    // D1, review pass 6. A drag end made while the refusal holds is drawn
    // when the refusal clears. The live reply stored the key the request
    // was built under, the draft window as the override and the extent and
    // ratio at the send, so the cleared layout finds the painted key
    // differing from the state's key and honours the owed draw. The drawn
    // window is the committed one, the file's Window 1 at 256 and 128, read
    // from the draw's report and from the corner, never from the functions
    // paintOverlays reads. PS3.3 C.11.2.1.2.1's identity window draws the
    // stored values again.
    let clearedDragDraw = null;
    // The draw is the pump's own re-ask once the refusal clears, so the
    // wait allows for one request and its reply, or the cached paint the
    // re-ask takes. The measured paint here was the cached one, so the
    // ceiling is the suite's twenty second display-wait margin, the same
    // bound the sibling loops below name, not one render.
    for (let waited = 0; waited < 200; waited += 1) {
      clearedDragDraw = await page.evaluate(() => {
        const vp = viewports[0];
        return {
          key: vp.paintedKey === cacheKey(currentImage(vp), vp),
          busy: vp.mainBusy || vp.liveBusy,
          status: document.getElementById("status").textContent,
        };
      });
      if (clearedDragDraw.key && !clearedDragDraw.busy) break;
      await page.waitForTimeout(100);
    }
    assert.ok(clearedDragDraw.key && !clearedDragDraw.busy,
      "the cleared refusal draws the committed window the controls name");
    assert.equal(clearedDragDraw.status, "", "the sentence left with the refusal");
    const clearedDragState = await page.evaluate(() => {
      const vp = viewports[0];
      return {
        width: vp.shownWindow.width,
        center: vp.shownWindow.center,
        word: vp.paintedWindowWord,
        corner: (vp.dom.corners.br.textContent || "").split("\n")[0],
      };
    });
    assert.equal(String(clearedDragState.width), "256",
      "the cleared refusal draws the file window's width");
    assert.equal(String(clearedDragState.center), "128",
      "the cleared refusal draws the file window's centre");
    assert.equal(clearedDragState.word, "Window 1",
      "the cleared refusal draws the file window under its own name");
    assert.equal(clearedDragState.corner, "WW 256  WL 128  Window 1",
      "the cleared refusal's corner names the window the draw used");
    observations.push({ case: "cap-refusal-mid-drag" });
    console.error("case done:", "cap-refusal-mid-drag");
    // The cleared draw's neighbour renders may still be queued at the
    // render gate, and the invert row's cleared draw must not wait behind
    // them.
    await waitGateIdle(page);

    // D1, review pass 5. A control that changes the painted key while a
    // refusal holds is drawn when the refusal clears. The invert press
    // lands on the image already drawn, so the round 4 mark, which compared
    // images alone, owed nothing and the cleared refusal left the invert
    // button active over pixels that were not inverted. The drawn bytes
    // after the clear are the inverted Linear blend of the committed state
    // the refused drag left standing, the file window, each sample's
    // display float reflected about the output range before the blend,
    // PS3.3 C.11.6 in the chain's stage order over C.11.2.1.2.1's identity
    // window.
    // S1, review pass 6. The refusal this press lands in already owes the
    // draw the ratio change marked, so the owed flag alone cannot fail on
    // the press here. It is asserted against the reading taken before the
    // press, and the drawn bytes are named beside it.
    await changeRatio(page, pass4Session, 2);
    await page.waitForFunction((sentence) => document.getElementById("status").textContent === sentence,
      CAP_SENTENCE, { timeout: 20000 });
    const invertMark = previews.headers.length;
    const invertOwedControl = await page.evaluate(() => viewports[0].owedDraw);
    const keptPixels = (await cellState(page, 0, pass4Points)).pixels;
    await viewerAction(page.locator("#invert"), "click");
    await page.waitForFunction(() => viewports[0].invert === true, null, { timeout: 20000 });
    await page.waitForTimeout(300);
    const invertRefused = await page.evaluate(() => ({
      status: document.getElementById("status").textContent,
      active: document.getElementById("invert").classList.contains("active"),
      owed: viewports[0].owedDraw,
    }));
    assert.equal(invertRefused.status, CAP_SENTENCE, "the invert press lands in the held refusal");
    assert.ok(invertRefused.active, "the invert button follows the pressed state");
    assert.equal(invertRefused.owed, invertOwedControl,
      "the refused invert leaves the draw the refusal already owes standing");
    assert.deepEqual(previews.headers.slice(invertMark).filter((request) => request.mode === "1"), [],
      "the invert press sends no display request over the cap");
    assert.deepEqual((await cellState(page, 0, pass4Points)).pixels, keptPixels,
      "the refused invert keeps the drawn bytes");
    await changeRatio(page, pass4Session, 1);
    let invertedDraw = null;
    // The cleared draw is the row's own request, first in the page's
    // dispatch order, which is not the server's admission order (review
    // pass 7, D1, review pass 11, D1), and the gate was drained after the
    // drag row, so the
    // wait covers one render, about six seconds measured on this host,
    // inside the suite's twenty second display-wait margin.
    for (let waited = 0; waited < 200; waited += 1) {
      invertedDraw = await page.evaluate(() => {
        const vp = viewports[0];
        return {
          key: vp.paintedKey === cacheKey(currentImage(vp), vp),
          busy: vp.mainBusy || vp.liveBusy,
          status: document.getElementById("status").textContent,
        };
      });
      if (invertedDraw.key && !invertedDraw.busy) break;
      await page.waitForTimeout(100);
    }
    assert.ok(invertedDraw.key && !invertedDraw.busy, "the cleared refusal draws the state the controls name");
    assert.equal(invertedDraw.status, "", "the sentence left with the refusal");
    const invertedState = await cellState(page, 0, pass4Points);
    for (let index = 0; index < pass4Points.length; index += 1) {
      const [dx, dy] = pass4Points[index];
      const want = linearByte(rampA2Stored, 32, 32,
        (dx + 0.5) * 32 / pass4Want, (dy + 0.5) * 32 / pass4Want, [128, 256], true);
      assert.deepEqual(invertedState.pixels[index], [want, want, want, 255],
        `the cleared refusal draws the inverted blend at (${dx}, ${dy})`);
    }
    // The cleared draw is the committed state's own, so the corner names the
    // window that draw reports, the file window with its own name.
    const invertedCorner = await page.evaluate(() => {
      const vp = viewports[0];
      const word = vp.paintedWindowWord;
      return {
        corner: (vp.dom.corners.br.textContent || "").split("\n")[0],
        drawn: "WW " + vp.shownWindow.width + "  WL " + vp.shownWindow.center
          + (word ? "  " + word : "") + autoWords(vp.shownWindow.auto),
      };
    });
    assert.equal(invertedCorner.corner, invertedCorner.drawn,
      "the cleared draw repaints the corner with the window it used");
    // The invert is cleared by its own toggle at the zoomed extent, no
    // refusal holding: the press re-asks through showIndex and the drawn
    // bytes are the uninverted blend again. The overlay row's refusal then
    // starts from this drawn state, so the zoom the cap rows use is kept
    // and the reset that restores the fit moves to the end of the overlay
    // row.
    //
    // D1, review pass 7. The press changes the key of the drawn image, and
    // a prefetch scheduled ahead of the visible draw would put neighbour
    // renders on the wire first, which a server that answers in order
    // serves ahead of the frame the reader asked for. Review pass 8, D1,
    // adds the budget rule beside the draw-first order: at this extent one
    // display grey is larger than half the page's cache budget, so a
    // neighbour's grey cannot sit beside the drawn one and no neighbour is
    // prefetched at all. The capture records the requests in the order the
    // page dispatches them and each reply in the order the route handler's
    // forwards came back, which is the page's dispatch order and not the
    // server's admission order: the visible draw's own request is
    // dispatched first and its forward comes back before the others. The
    // server's admission order itself is the review pass 11 row's, which
    // observes the requests with no interception. The request headers
    // cannot tell the visible request from a neighbour's, because every
    // image of this series stores one frame and the press sends every
    // request with the headers of the state it names, so each request is
    // told by the file post id the page holds for its image.
    const pressMark = previews.headers.length;
    // The previous row's neighbour renders may still be queued at the
    // render gate, and the press's own draw must not wait behind them, so
    // the gate is drained before the press.
    await waitGateIdle(page);
    await viewerAction(page.locator("#invert"), "click");
    let firstZoomRequest = null;
    for (let waited = 0; waited < 100; waited += 1) {
      firstZoomRequest = previews.headers.slice(pressMark)
        .find((request) => request.mode === "1") || null;
      if (firstZoomRequest) break;
      await page.waitForTimeout(100);
    }
    const zoomAsked = await page.evaluate(() => ({
      viewIndex: viewports[0].viewIndex,
      ids: seriesOf(viewports[0]).images.map((image) => filePosts.get(image.file)),
    }));
    assert.ok(firstZoomRequest, "the zoomed state change asks for the drawn image");
    assert.equal(firstZoomRequest.id, zoomAsked.ids[zoomAsked.viewIndex],
      "the visible draw's request is the first the page dispatches");
    let unInvertedDraw = null;
    // The redraw is the press's own request, first in the page's dispatch
    // order, which is not the server's admission order (review pass 7, D1,
    // review pass 11, D1), and its forward the first of the press's
    // forwards to come back, and the gate
    // was drained before the press, so the wait covers one render, about
    // six seconds measured on this host, inside the suite's twenty second
    // display-wait margin.
    for (let waited = 0; waited < 200; waited += 1) {
      unInvertedDraw = await page.evaluate(() => {
        const vp = viewports[0];
        return {
          key: vp.paintedKey === cacheKey(currentImage(vp), vp),
          busy: vp.mainBusy || vp.liveBusy,
        };
      });
      unInvertedDraw.zoomMode1 = previews.headers.slice(pressMark)
        .filter((request) => request.mode === "1");
      unInvertedDraw.neighboursServed = unInvertedDraw.zoomMode1.slice(1)
        .filter((request) => request.served !== null).length;
      if (unInvertedDraw.key && !unInvertedDraw.busy) break;
      await page.waitForTimeout(100);
    }
    assert.ok(unInvertedDraw.key && !unInvertedDraw.busy,
      "the invert toggle redraws the uninverted state at the zoomed extent");
    assert.equal(unInvertedDraw.zoomMode1.length, 1,
      "the zoomed state change asks for the drawn image alone: a neighbour's grey cannot fit the cache budget beside the drawn one (review pass 8, D1)");
    assert.equal(unInvertedDraw.neighboursServed, 0,
      "the visible draw's forward comes back before any neighbour's");
    const zoomServed = unInvertedDraw.zoomMode1
      .map((request) => request.served).filter((served) => served !== null);
    assert.ok(zoomServed.length >= 1, "the zoomed state change's own requests are answered");
    assert.equal(Math.min(...zoomServed), unInvertedDraw.zoomMode1[0].served,
      "the visible draw's forward is the first of the press's forwards to come back");
    assert.equal(await page.evaluate(() => viewports[0].invert), false,
      "the toggle cleared the refused invert");
    const unInvertedState = await cellState(page, 0, pass4Points);
    for (let index = 0; index < pass4Points.length; index += 1) {
      const [dx, dy] = pass4Points[index];
      const want = linearByte(rampA2Stored, 32, 32,
        (dx + 0.5) * 32 / pass4Want, (dy + 0.5) * 32 / pass4Want, [128, 256]);
      assert.deepEqual(unInvertedState.pixels[index], [want, want, want, 255],
        `the restored state draws the uninverted blend at (${dx}, ${dy})`);
    }
    observations.push({ case: "cap-refusal-invert" });
    console.error("case done:", "cap-refusal-invert");
    // The press's neighbour renders may still be queued at the render
    // gate, and the overlay row's waits must not queue behind them.
    await waitGateIdle(page);

    // D1, review pass 8. Two changes with no drain between them, invert
    // twice and then invert and scroll. Every other zoomed row drains the
    // render gate before it acts, which hides the queue a second change
    // made in a reader's stride lands in. At this extent one display grey
    // is larger than half the page's cache budget, so the budget rule
    // prefetches no neighbour: each change asks for the drawn image alone,
    // and each change's draw paints within one render of being asked. The
    // first change's own ask-to-paint is the one render this extent costs,
    // measured here, and the second change is bounded by twice it. The row
    // restores the state the overlay row
    // below names, the second image uninverted at this extent, through
    // draws that ask for the drawn image alone the same way.
    const pass8FirstMark = previews.headers.length;
    const pass8FirstAsked = Date.now();
    await viewerAction(page.locator("#invert"), "click");
    let pass8FirstPaint = null;
    for (let waited = 0; waited < 200; waited += 1) {
      pass8FirstPaint = await page.evaluate(() => ({
        key: viewports[0].paintedKey === cacheKey(currentImage(viewports[0]), viewports[0]),
        busy: viewports[0].mainBusy || viewports[0].liveBusy,
      }));
      if (pass8FirstPaint.key && !pass8FirstPaint.busy) break;
      await page.waitForTimeout(100);
    }
    const pass8FirstPainted = Date.now();
    const pass8FirstDraws = previews.headers.slice(pass8FirstMark)
      .filter((request) => request.mode === "1");
    console.error("case measured:", "pass8-invert-first",
      JSON.stringify({ want: pass4Want, draws: pass8FirstDraws.length, ms: pass8FirstPainted - pass8FirstAsked }));
    // The second change lands 800 ms after the first paint, with the gate
    // idle since the first change's draw. No drain runs between the two
    // changes.
    await page.waitForTimeout(800);
    const pass8SecondMark = previews.headers.length;
    const pass8ServedBefore = previews.served;
    const pass8SecondAsked = Date.now();
    await viewerAction(page.locator("#invert"), "click");
    let pass8SecondPaint = null;
    for (let waited = 0; waited < 200; waited += 1) {
      pass8SecondPaint = await page.evaluate(() => ({
        key: viewports[0].paintedKey === cacheKey(currentImage(viewports[0]), viewports[0]),
        busy: viewports[0].mainBusy || viewports[0].liveBusy,
      }));
      if (pass8SecondPaint.key && !pass8SecondPaint.busy) break;
      await page.waitForTimeout(100);
    }
    const pass8SecondPainted = Date.now();
    const pass8SecondDraws = previews.headers.slice(pass8SecondMark)
      .filter((request) => request.mode === "1");
    console.error("case measured:", "pass8-invert-second",
      JSON.stringify({ draws: pass8SecondDraws.length, before: pass8ServedBefore,
        served: pass8SecondDraws[0] ? pass8SecondDraws[0].served : null,
        ms: pass8SecondPainted - pass8SecondAsked }));
    // The scroll half. The first change draws, and the second change lands
    // 800 ms later as one ArrowDown, with no drain between them.
    const pass8ScrollMark = previews.headers.length;
    const pass8ScrollAsked = Date.now();
    await viewerAction(page.locator("#invert"), "click");
    let pass8ScrollPaint = null;
    for (let waited = 0; waited < 200; waited += 1) {
      pass8ScrollPaint = await page.evaluate(() => ({
        key: viewports[0].paintedKey === cacheKey(currentImage(viewports[0]), viewports[0]),
        busy: viewports[0].mainBusy || viewports[0].liveBusy,
      }));
      if (pass8ScrollPaint.key && !pass8ScrollPaint.busy) break;
      await page.waitForTimeout(100);
    }
    const pass8ScrollPainted = Date.now();
    const pass8ScrollDraws = previews.headers.slice(pass8ScrollMark)
      .filter((request) => request.mode === "1");
    console.error("case measured:", "pass8-scroll-first",
      JSON.stringify({ draws: pass8ScrollDraws.length, ms: pass8ScrollPainted - pass8ScrollAsked }));
    await page.waitForTimeout(800);
    const pass8BeforeScrollIndex = await page.evaluate(() => viewports[0].viewIndex);
    const pass8MovedMark = previews.headers.length;
    const pass8MovedServedBefore = previews.served;
    const pass8MovedAsked = Date.now();
    await page.keyboard.press("ArrowDown");
    let pass8MovedPaint = null;
    for (let waited = 0; waited < 200; waited += 1) {
      pass8MovedPaint = await page.evaluate(() => ({
        key: viewports[0].paintedKey === cacheKey(currentImage(viewports[0]), viewports[0]),
        busy: viewports[0].mainBusy || viewports[0].liveBusy,
        index: viewports[0].viewIndex,
      }));
      if (pass8MovedPaint.key && !pass8MovedPaint.busy) break;
      await page.waitForTimeout(100);
    }
    const pass8MovedPainted = Date.now();
    const pass8MovedDraws = previews.headers.slice(pass8MovedMark)
      .filter((request) => request.mode === "1");
    console.error("case measured:", "pass8-scroll-second",
      JSON.stringify({ draws: pass8MovedDraws.length, before: pass8MovedServedBefore,
        served: pass8MovedDraws[0] ? pass8MovedDraws[0].served : null,
        ms: pass8MovedPainted - pass8MovedAsked }));
    // The rows below name the second image uninverted at this extent, so
    // the row restores that state through draws that ask for the drawn
    // image alone the same way.
    const pass8BackMark = previews.headers.length;
    await page.keyboard.press("ArrowUp");
    let pass8BackPaint = null;
    for (let waited = 0; waited < 200; waited += 1) {
      pass8BackPaint = await page.evaluate(() => ({
        key: viewports[0].paintedKey === cacheKey(currentImage(viewports[0]), viewports[0]),
        busy: viewports[0].mainBusy || viewports[0].liveBusy,
      }));
      if (pass8BackPaint.key && !pass8BackPaint.busy) break;
      await page.waitForTimeout(100);
    }
    const pass8BackDraws = previews.headers.slice(pass8BackMark)
      .filter((request) => request.mode === "1");
    console.error("case measured:", "pass8-restore-up",
      JSON.stringify({ draws: pass8BackDraws.length }));
    const pass8ClearMark = previews.headers.length;
    await viewerAction(page.locator("#invert"), "click");
    let pass8ClearPaint = null;
    for (let waited = 0; waited < 200; waited += 1) {
      pass8ClearPaint = await page.evaluate(() => ({
        key: viewports[0].paintedKey === cacheKey(currentImage(viewports[0]), viewports[0]),
        busy: viewports[0].mainBusy || viewports[0].liveBusy,
      }));
      if (pass8ClearPaint.key && !pass8ClearPaint.busy) break;
      await page.waitForTimeout(100);
    }
    const pass8ClearDraws = previews.headers.slice(pass8ClearMark)
      .filter((request) => request.mode === "1");
    console.error("case measured:", "pass8-restore-invert",
      JSON.stringify({ draws: pass8ClearDraws.length }));
    // Every change's numbers are collected above, so a tree that fails
    // this row reports its own measurements in the log beside the named
    // assertion.
    assert.ok(pass8FirstPaint.key && !pass8FirstPaint.busy,
      "the first change paints inside the suite's display-wait margin");
    assert.equal(pass8FirstDraws.length, 1,
      "the first change asks for the drawn image alone: a neighbour's grey cannot fit the cache budget beside the drawn one at this extent");
    assert.ok(pass8SecondPaint.key && !pass8SecondPaint.busy,
      "the second change paints inside the suite's display-wait margin");
    assert.equal(pass8SecondDraws.length, 1,
      "the second change asks for the drawn image alone the same way");
    assert.equal(pass8SecondDraws[0].served, pass8ServedBefore + 1,
      "the second draw's forward is the first of the second change's forwards to come back");
    assert.ok(pass8SecondPainted - pass8SecondAsked <= 2 * (pass8FirstPainted - pass8FirstAsked),
      "the second change paints within one render of being asked, twice the first change's own measured render at most");
    assert.ok(pass8ScrollPaint.key && !pass8ScrollPaint.busy,
      "the scroll half's first change paints inside the suite's display-wait margin");
    assert.equal(pass8ScrollDraws.length, 1,
      "the scroll half's first change asks for the drawn image alone");
    assert.ok(pass8MovedPaint.key && !pass8MovedPaint.busy,
      "the scroll's draw paints inside the suite's display-wait margin");
    assert.equal(pass8MovedPaint.index, pass8BeforeScrollIndex + 1,
      "the scroll lands on the image after the drawn one");
    assert.equal(pass8MovedDraws.length, 1,
      "the scroll asks for the frame it names alone");
    assert.equal(pass8MovedDraws[0].served, pass8MovedServedBefore + 1,
      "the scroll's forward is the first of the scroll's forwards to come back");
    assert.ok(pass8MovedPainted - pass8MovedAsked <= 2 * (pass8ScrollPainted - pass8ScrollAsked),
      "the scroll paints within one render of being asked, twice the first change's own measured render at most");
    assert.ok(pass8BackPaint.key && !pass8BackPaint.busy,
      "the ArrowUp restore paints inside the suite's display-wait margin");
    assert.equal(pass8BackDraws.length, 1,
      "the ArrowUp restore asks for the drawn image alone");
    assert.ok(pass8ClearPaint.key && !pass8ClearPaint.busy,
      "the invert restore paints inside the suite's display-wait margin");
    assert.equal(pass8ClearDraws.length, 1,
      "the invert restore asks for the drawn image alone");
    assert.equal(await page.evaluate(() => viewports[0].invert), false,
      "the row leaves the invert off for the rows below");
    observations.push({ case: "pass8-two-changes" });
    console.error("case done:", "pass8-two-changes");

    // S1, review pass 6. The overlay toggle's own refusal, the invert
    // untouched: the toggle lands in a fresh holding refusal over the
    // uninverted drawn state, sends no display request over the cap, and
    // keeps the drawn bytes. The refusal already owes the draw the ratio
    // change marked, so the owed flag is asserted against the reading taken
    // before the press and the drawn bytes are named beside it. The cleared
    // refusal draws the mask flag the controls name, read from the painted
    // key against the state's key, and the toggle's own re-ask redraws the
    // mask at the row's own restore, so removing the re-ask goes red here
    // at a named assertion and not at an unnamed timeout.
    const maskBefore = await page.evaluate(() => showPresentationMask);
    await changeRatio(page, pass4Session, 2);
    await page.waitForFunction((sentence) => document.getElementById("status").textContent === sentence,
      CAP_SENTENCE, { timeout: 20000 });
    const maskMark = previews.headers.length;
    const maskOwedControl = await page.evaluate(() => viewports[0].owedDraw);
    const maskKeptPixels = (await cellState(page, 0, pass4Points)).pixels;
    await viewerAction(page.locator("#toggle-overlays"), "click");
    await page.waitForFunction((on) => showPresentationMask === !on, maskBefore, { timeout: 20000 });
    await page.waitForTimeout(300);
    const maskRefused = await page.evaluate(() => ({
      status: document.getElementById("status").textContent,
      owed: viewports[0].owedDraw,
    }));
    assert.equal(maskRefused.status, CAP_SENTENCE, "the overlay toggle lands in the held refusal");
    assert.equal(maskRefused.owed, maskOwedControl,
      "the refused overlay toggle leaves the draw the refusal already owes standing");
    assert.deepEqual(previews.headers.slice(maskMark).filter((request) => request.mode === "1"), [],
      "the overlay toggle sends no display request over the cap");
    assert.deepEqual((await cellState(page, 0, pass4Points)).pixels, maskKeptPixels,
      "the refused overlay toggle keeps the drawn bytes");
    await changeRatio(page, pass4Session, 1);
    let maskDraw = null;
    // The draw is the state change's own request, first in the page's
    // dispatch order, which is not the server's admission order (review
    // pass 7, D1, review pass 11, D1), and its forward the first of the
    // change's forwards to come back, and the gate
    // was drained after the previous row, so the wait covers one render,
    // about six seconds measured on this host, inside the suite's twenty
    // second display-wait margin.
    for (let waited = 0; waited < 200; waited += 1) {
      maskDraw = await page.evaluate(() => {
        const vp = viewports[0];
        return {
          key: vp.paintedKey === cacheKey(currentImage(vp), vp),
          busy: vp.mainBusy || vp.liveBusy,
          status: document.getElementById("status").textContent,
        };
      });
      if (maskDraw.key && !maskDraw.busy) break;
      await page.waitForTimeout(100);
    }
    assert.ok(maskDraw.key && !maskDraw.busy,
      "the cleared refusal draws the mask flag the controls name");
    assert.equal(maskDraw.status, "", "the sentence left with the refusal");
    // The clear's neighbour renders may still be queued at the render
    // gate, and the restore press's own draw must not wait behind them.
    await waitGateIdle(page);
    await viewerAction(page.locator("#toggle-overlays"), "click");
    await page.waitForFunction((on) => showPresentationMask === on, maskBefore, { timeout: 20000 });
    let maskRestored = null;
    // The redraw is the toggle's own request, first in the page's dispatch
    // order, which is not the server's admission order (review pass 7, D1,
    // review pass 11, D1), and its forward the first of the toggle's
    // forwards to come back, and the gate was
    // drained before the press, so the wait covers one render, about six
    // seconds measured on this host, inside the suite's twenty second
    // display-wait margin.
    for (let waited = 0; waited < 200; waited += 1) {
      maskRestored = await page.evaluate(() => {
        const vp = viewports[0];
        return {
          key: vp.paintedKey === cacheKey(currentImage(vp), vp),
          busy: vp.mainBusy || vp.liveBusy,
        };
      });
      if (maskRestored.key && !maskRestored.busy) break;
      await page.waitForTimeout(100);
    }
    assert.ok(maskRestored.key && !maskRestored.busy,
      "the overlay toggle's re-ask redraws the mask the controls name");
    // The state is restored for the rows that follow. The reset comes last,
    // so the restore draws run at the fit extent instead of queueing more
    // square-raster draws, and the rows after this section start from the
    // fit they name.
    await page.keyboard.press("Shift+r");
    await waitBacking(page, 0, pass4Fit);
    await waitSettled(page, 0);
    await page.waitForTimeout(300);
    const restoredState = await cellState(page, 0, points);
    for (let index = 0; index < points.length; index += 1) {
      const [x, y] = points[index];
      const want = linearByte(rampA2Stored, 32, 32, sxOf(x), syOf(y), [128, 256]);
      assert.deepEqual(restoredState.pixels[index], [want, want, want, 255],
        `the restored state draws the uninverted blend at (${x}, ${y})`);
    }
    observations.push({ case: "cap-refusal-overlay" });
    console.error("case done:", "cap-refusal-overlay");

    // The D2 ruling: a new series starts Nearest with no trial. The pass 2
    // D3 row: cell 0 first settles Linear at fit and re-chooses Linear so a
    // trial is in flight when the other series loads, because only a Linear
    // state can tell the reset from a carried-over mode. Loading the series
    // resets the mode, clears the trial and supersedes the in-flight reply.
    await page.keyboard.press("Shift+r");
    await waitSettled(page, 0);
    await page.waitForTimeout(300);
    await choose(page, 0, 1);
    await waitDisplayReply(page, 0);
    const settledLinear = await cellState(page, 0, points);
    assert.equal(settledLinear.select, "1", "the cell settles Linear before the series change");
    assert.deepEqual(settledLinear.backing, fitWant, "the settled Linear draws at the fit target");
    const pendingMark = previews.headers.length;
    // The settled fit reply is cached, so an identical re-choose would take
    // the cache and put no trial on the wire. The zoom moves the geometry
    // and the re-choose rides it in the same task, before the zoom's own
    // re-ask can run, so the trial's extent is one no reply has cached and
    // its request is genuinely in flight when the other series loads.
    await page.evaluate(() => {
      const vp = viewports[0];
      const rect = vp.dom.canvas.getBoundingClientRect();
      zoomAt(vp, rect.left + rect.width / 2, rect.top + rect.height / 2, 1.1);
      chooseInterpolation(vp, 1);
    });
    let trialRequests = [];
    for (let waited = 0; waited < 100; waited += 1) {
      trialRequests = previews.headers.slice(pendingMark);
      if (trialRequests.length >= 1) break;
      await page.waitForTimeout(100);
    }
    assert.ok(trialRequests.length >= 1, "the in-flight trial's request was sent");
    await page.locator("#series-list button", { hasText: "#2" }).click();
    await waitSettled(page, 0);
    const newSeries = await cellState(page, 0, points);
    assert.equal(newSeries.select, "0", "the new series starts at Nearest");
    assert.equal(newSeries.interpolation, 0, "the new series commits no mode");
    assert.equal(newSeries.trial, null, "the new series keeps no trial");
    assert.equal(newSeries.source, null, "the new series draws the source-size reply");
    assert.ok(previews.headers.length > pendingMark, "the in-flight trial's request was sent");
    for (let index = 0; index < points.length; index += 1) {
      const [x, y] = points[index];
      const want = windowByte(128, 256, rampBBytes[y * 32 + x]);
      assert.deepEqual(newSeries.pixels[index], [want, want, want, 255],
        `the new series draws its own stored texel at (${x}, ${y})`);
    }
    observations.push({ case: "new-series-nearest", cell0: newSeries });
    console.error("case done:", "new-series-nearest");

    // AC8. The anisotropic one-to-one at device pixel ratio 1, then 2.
    const dStored = rampD();
    for (const dprOfPage of [1, 2]) {
      const onePage = await newRemoteObservationPage(browser, { viewport: { width: 1100, height: 800 }, deviceScaleFactor: dprOfPage });
      onePage.setDefaultTimeout(30000);
      try {
        await onePage.goto(server.url);
        await onePage.locator("#folder").setInputFiles(oneFolder);
        await onePage.waitForFunction(() => activeViewport().imageWidth, null, { timeout: 20000 });
        await onePage.waitForTimeout(300);
        await viewerAction(onePage.locator("#one-to-one"), "click");
        await onePage.waitForTimeout(300);
        // The identity extents: 91 device columns over 128 stored columns
        // and one device row per stored row, PS3.3 10.7.1.3's spacing order.
        const extents = oneToOneExtents(128, 96, 0.7, 0.5);
        assert.deepEqual(extents.slice(0, 2), [91, 96], "the anisotropic identity extents");
        // The raster's device offset inside the box backing, observed from
        // the laid-out ink overlay the placement positions over the raster.
        const placement = await onePage.evaluate(() => {
          const canvas = viewports[0].dom.canvas.getBoundingClientRect();
          const ink = viewports[0].dom.ink.getBoundingClientRect();
          return {
            ox: Math.round((ink.left - canvas.left) * (window.devicePixelRatio || 1)),
            oy: Math.round((ink.top - canvas.top) * (window.devicePixelRatio || 1)),
            backing: [viewports[0].dom.canvas.width, viewports[0].dom.canvas.height],
          };
        });
        const samplePoints = [[30, 20], [70, 60]];
        const pagePoints = samplePoints.map(([dx, dy]) => [placement.ox + dx, placement.oy + dy]);
        // The committed Nearest's own column resample is the declared
        // nearest-centre choice, 128 stored columns onto 91 device columns.
        const nearest = await cellState(onePage, 0, pagePoints);
        assert.equal(nearest.select, "0", "the one-to-one page commits Nearest by default");
        for (let index = 0; index < samplePoints.length; index += 1) {
          const [dx, dy] = samplePoints[index];
          const su = Math.min(127, Math.max(0, Math.floor((dx + 0.5) * 128 / extents[0])));
          const want = windowByte(128, 256, dStored[dy * 128 + su]);
          assert.deepEqual(nearest.pixels[index], [want, want, want, 255],
            `the Nearest identity column choice draws at (${dx}, ${dy}) at ratio ${dprOfPage}`);
        }
        await choose(onePage, 0, 1);
        await waitDisplayReply(onePage, 0);
        const linearOne = await cellState(onePage, 0, pagePoints);
        assert.equal(linearOne.select, "1", "the one-to-one page commits Linear");
        assert.deepEqual(linearOne.source, [128, 96], "the one-to-one display reply names the anisotropic source");
        assert.deepEqual(linearOne.imageWidth, 128, "the source width stays in imageWidth");
        for (let index = 0; index < samplePoints.length; index += 1) {
          const [dx, dy] = samplePoints[index];
          const want = linearByte(dStored, 128, 96, (dx + 0.5) * 128 / extents[0], (dy + 0.5) * 96 / extents[1], [128, 256]);
          assert.deepEqual(linearOne.pixels[index], [want, want, want, 255],
            `the Linear identity column resample draws at (${dx}, ${dy}) at ratio ${dprOfPage}`);
        }
        // The readout keeps source coordinates at the drawn raster's centre.
        await viewerAction(onePage.locator("#toggle-cross"), "click");
        const centre = await onePage.evaluate(() => {
          const ink = viewports[0].dom.ink.getBoundingClientRect();
          return { x: (ink.left + ink.width / 2), y: (ink.top + ink.height / 2) };
        });
        await onePage.mouse.move(centre.x, centre.y);
        await onePage.waitForTimeout(500);
        const readout = await onePage.evaluate(() => document.getElementById("cross-read").textContent);
        // The drawn raster's centre rounds to whole device pixels, so the
        // readout names a source column and row within one of the centre's
        // own, and the value is the centre texel's own stored value. A
        // target-dimensions readout would name 45, the raster's half width.
        assert.match(readout, /C 6[45]/, "the readout names a source column at the drawn centre");
        assert.match(readout, /R 4[89]/, "the readout names a source row at the drawn centre");
        // N2. The value is asserted exactly against the fixture's own
        // stored rule, PS3.3 C.7.6.3's stored(x, y) = 2x with no rescale:
        // the modality value at the named one-based column is twice its
        // zero-based column, 128 or 130 here.
        const read = /C (\d+)\s+R (\d+)\s+(\S+)/.exec(readout);
        assert.ok(read, "the readout names its column, row and value");
        assert.equal(Number(read[3]), 2 * (Number(read[1]) - 1),
          "the readout's value is the named texel's own stored value");
        observations.push({ case: `one-to-one-dpr${dprOfPage}`, extents: extents.slice(0, 2), readout });
        console.error("case done:", `one-to-one-dpr${dprOfPage}`);
      } finally {
        await onePage.close();
      }
    }

    // F-246 review pass 3, S2 and N2. The one-to-one entry refuses over the
    // cap with the named sentence before the mode changes, and the zoom
    // link's one-to-one entry refuses its over-cap target with the same
    // sentence. The G frame's identity target is 70000 by 1000 device
    // pixels, PS3.3 10.7.1.3's spacing order, over the 8192 by 8192 cap.
    const gPage = await newRemoteObservationPage(browser, { viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 });
    gPage.setDefaultTimeout(30000);
    const gPreviews = capturePreviews(gPage);
    try {
      await gPage.goto(server.url);
      await gPage.locator("#folder").setInputFiles(oneFolder);
      await gPage.waitForFunction(() => activeViewport().imageWidth, null, { timeout: 20000 });
      await viewerAction(gPage.locator("#layout"), "click");
      await gPage.locator('#layout-picker [data-columns="2"][data-rows="2"]').click();
      await gPage.waitForFunction(() => Boolean(viewports[1] && viewports[1].imageWidth === 700),
        null, { timeout: 20000 });
      await gPage.waitForTimeout(300);
      await gPage.evaluate(() => setActive(1));
      await choose(gPage, 1, 1);
      await waitDisplayReply(gPage, 1);
      const gFit = await gPage.evaluate(() => {
        const vp = viewports[1];
        return {
          backing: [vp.dom.canvas.width, vp.dom.canvas.height],
          stamp: vp.layoutStamp,
          mode: vp.zoomMode,
        };
      });
      const gMark = gPreviews.headers.length;
      await gPage.keyboard.press("\\");
      await gPage.waitForTimeout(200);
      const gRefused = await gPage.evaluate(() => ({
        status: document.getElementById("status").textContent,
        mode: viewports[1].zoomMode,
        backing: [viewports[1].dom.canvas.width, viewports[1].dom.canvas.height],
        stamp: viewports[1].layoutStamp,
      }));
      assert.equal(gRefused.status, CAP_SENTENCE, "one to one over the cap shows the named refusal");
      assert.equal(gRefused.mode, "fit", "the refused one to one keeps the fit mode");
      assert.deepEqual(gRefused.backing, gFit.backing, "the refused one to one keeps the last usable frame");
      assert.equal(gRefused.stamp, gFit.stamp, "the refused one to one changed no layout");
      assert.deepEqual(gPreviews.headers.slice(gMark).filter((request) => request.mode === "1"), [],
        "the refused one to one sends no display request");
      observations.push({ case: "one-to-one-cap-refusal" });
      console.error("case done:", "one-to-one-cap-refusal");

      // N2. The source cell enters the mode and the link propagates it: the
      // over-cap target refuses with the named sentence and keeps its own
      // mode, so a linked zoom refuses with its named sentence in the
      // documents' words.
      await viewerAction(gPage.locator("#link"), "click");
      await gPage.locator("#link-zoom").click();
      await gPage.keyboard.press("Escape");
      await gPage.evaluate(() => setActive(0));
      const gLinkMark = gPreviews.headers.length;
      await gPage.keyboard.press("\\");
      await gPage.waitForTimeout(200);
      const gLinked = await gPage.evaluate(() => ({
        status: document.getElementById("status").textContent,
        sourceMode: viewports[0].zoomMode,
        targetMode: viewports[1].zoomMode,
      }));
      assert.equal(gLinked.sourceMode, "one", "the source cell enters one to one");
      assert.equal(gLinked.targetMode, "fit", "the linked over-cap target keeps the fit mode");
      assert.equal(gLinked.status, CAP_SENTENCE,
        "the linked one-to-one entry refuses with the named sentence");
      assert.deepEqual(gPreviews.headers.slice(gLinkMark).filter((request) => request.mode === "1"), [],
        "the linked one-to-one refusal sends no display request");
      observations.push({ case: "one-to-one-cap-link" });
      console.error("case done:", "one-to-one-cap-link");
    } finally {
      await gPage.close();
    }
    assert.deepEqual(errors, [], "the local pages raised no page errors");

    // S3. A Nearest cell drawn smaller than its source keeps nearest
    // rendering: the committed mode and the browser's filter agree, so the
    // minified draw is not smoothed behind the label. The same zoom under
    // Linear draws its own target raster laid out one to one, where no
    // second filter exists to disagree with.
    await page.evaluate(() => {
      const vp = viewports[0];
      vp.zoomMode = "free";
      vp.scale = 0.25;
      layoutViewport(vp);
    });
    await page.waitForTimeout(300);
    const minified = await page.evaluate(() => ({
      rendering: getComputedStyle(viewports[0].dom.canvas).imageRendering,
      select: viewports[0].dom.interpSelect.value,
    }));
    assert.equal(minified.select, "0", "the minified cell is committed Nearest");
    assert.equal(minified.rendering, "pixelated", "the minified Nearest cell keeps nearest rendering");
    await choose(page, 0, 1);
    await waitDisplayReply(page, 0);
    const linearMinified = await page.evaluate(() => getComputedStyle(viewports[0].dom.canvas).imageRendering);
    assert.equal(linearMinified, "pixelated",
      "the Linear cell draws its own target raster one to one, still nearest rendering");

    // S2, AC1's browser canvas half. The 2x2 [[0, 100], [200, 255]]
    // fixture, PS3.3 C.7.6.3's image pixel module, drawn through the real
    // request path at target 1x1 under PS3.3 C.11.2.1.3.2's identity window
    // (LINEAR_EXACT centre 127.5 width 255 maps every stored value to
    // itself). The display contract maps device (0, 0) to corner-origin
    // (1, 1): Linear blends all four display floats at index (0.5, 0.5),
    // weights 0.25 each, 138.75, one display byte round to 139, which is no
    // corner value and so rejects a CSS-only selector. The Nearest half
    // stays the native fixture's (texel (1, 1), 255): the committed Nearest
    // draws the source-size reply, whose backing here is the four stored
    // texels the identity window leaves unchanged.
    const ac1Folder = mkdtempSync(join(tmpdir(), "ocelli-f246-ac1-"));
    writeFileSync(join(ac1Folder, "f246-ac1.dcm"),
      part10("2.25.246141", "2.25.246105", "2.25.246106", 4, 1, 2, 2,
        (x, y) => [[0, 100], [200, 255]][y][x]));
    const ac1Page = await newRemoteObservationPage(browser, { viewport: { width: 800, height: 600 }, deviceScaleFactor: 1 });
    ac1Page.setDefaultTimeout(30000);
    try {
      await ac1Page.goto(server.url);
      await ac1Page.locator("#folder").setInputFiles(ac1Folder);
      await ac1Page.waitForFunction(() => activeViewport().imageWidth, null, { timeout: 20000 });
      await ac1Page.evaluate(() => {
        const vp = activeViewport();
        vp.zoomMode = "free";
        vp.scale = 0.5;
        layoutViewport(vp);
      });
      await ac1Page.evaluate(() => chooseWindow(activeViewport(),
        { override: { center: "127.5", width: "255", fn: "LINEAR_EXACT" } }));
      await waitSettled(ac1Page, 0);
      const nearestDraw = await ac1Page.evaluate(() => {
        const canvas = viewports[0].dom.canvas;
        const context = canvas.getContext("2d");
        return {
          backing: [canvas.width, canvas.height],
          pixels: [[0, 0], [1, 0], [0, 1], [1, 1]].map(([x, y]) => [...context.getImageData(x, y, 1, 1).data]),
        };
      });
      assert.deepEqual(nearestDraw.backing, [2, 2], "the Nearest draw is the source-size reply");
      assert.deepEqual(nearestDraw.pixels, [
        [0, 0, 0, 255], [100, 100, 100, 255], [200, 200, 200, 255], [255, 255, 255, 255],
      ], "the identity window leaves the four stored texels unchanged");
      await choose(ac1Page, 0, 1);
      await waitDisplayReply(ac1Page, 0);
      const linearDraw = await ac1Page.evaluate(() => {
        const canvas = viewports[0].dom.canvas;
        const context = canvas.getContext("2d");
        return { backing: [canvas.width, canvas.height], pixel: [...context.getImageData(0, 0, 1, 1).data] };
      });
      assert.deepEqual(linearDraw.backing, [1, 1], "the display target is 1x1 device pixels");
      assert.deepEqual(linearDraw.pixel, [139, 139, 139, 255],
        "the Linear blend 138.75 rounds once to 139 on the real canvas");
    } finally {
      await ac1Page.close();
      rmSync(ac1Folder, { recursive: true, force: true });
    }

    // D1, the lead ruling after review pass 11. The dispatch-order rows
    // above read the page's dispatch order through the route handler,
    // which is not the order the server admits requests: the visible draw
    // and its neighbours race across the browser's connections, so a
    // prefetch scheduled in the same task as the visible fetch put
    // neighbour renders on the wire that the server admitted first, and
    // about one change in five at a zoomed extent painted one render late.
    // This row observes the requests with no route interception, through
    // page.on("request") and "requestfinished" on its own page, so the
    // finish order it reads is the order the server's render gate answers
    // in. The extent is near 4800 square, where one display grey is about
    // 23 MB and the budget of 64 MiB holds the drawn grey and one
    // neighbour, so each invert toggle here sends the visible draw and one
    // neighbour. The row makes ten changes, invert toggles and a scroll
    // down and back, and on every one that sends the visible request
    // beside a neighbour asserts that the visible request finished before
    // any neighbour did. The ordering's deterministic weight sits in the
    // page-video.test.ts unit row, which holds the visible reply by hand
    // and pins the schedule case by case, so this probabilistic row stays
    // as the admission-order corroboration on the real wire.
    const orderPage = await newRemoteObservationPage(browser, { viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 });
    orderPage.setDefaultTimeout(30000);
    try {
      const orderLog = [];
      const orderT0 = Date.now();
      orderPage.on("request", (request) => {
        if (!request.url().endsWith("/preview")) return;
        const entry = {
          id: request.headers()["x-ocelli-file"] || null,
          finished: null,
          failed: false,
        };
        orderLog.push(entry);
        request._orderEntry = entry;
      });
      orderPage.on("requestfinished", (request) => {
        if (request._orderEntry) request._orderEntry.finished = Date.now() - orderT0;
      });
      orderPage.on("requestfailed", (request) => {
        if (request._orderEntry) {
          request._orderEntry.failed = true;
          request._orderEntry.finished = Date.now() - orderT0;
        }
      });
      await orderPage.goto(server.url);
      await orderPage.locator("#folder").setInputFiles(folder);
      await orderPage.waitForFunction(() => activeViewport().imageWidth, null, { timeout: 20000 });
      await viewerAction(orderPage.locator("#layout"), "click");
      await orderPage.locator('#layout-picker [data-columns="2"][data-rows="2"]').click();
      await orderPage.waitForFunction(() => Boolean(viewports[1] && viewports[1].imageWidth), null, { timeout: 20000 });
      await choose(orderPage, 0, 1);
      await waitDisplayReply(orderPage, 0);
      await waitSettled(orderPage, 0);
      await orderPage.evaluate(() => setActive(0));
      await waitGateIdle(orderPage);
      const orderZoom = await orderPage.evaluate(() => {
        const vp = viewports[0];
        const rect = vp.dom.canvas.getBoundingClientRect();
        const x = rect.left + rect.width / 2;
        const y = rect.top + rect.height / 2;
        zoomAt(vp, x, y, 4800 / (32 * vp.scale));
        return { scale: vp.scale };
      });
      const orderWant = Math.round(32 * orderZoom.scale);
      await waitBacking(orderPage, 0, [orderWant, orderWant]);
      await waitGateIdle(orderPage);
      const orderBudget = await orderPage.evaluate(() => CACHE_BYTE_BUDGET);
      assert.ok(Math.abs(orderWant - 4800) <= 40,
        "the pass 11 row zooms to an extent near 4800 square");
      assert.ok(orderWant * orderWant * 2 <= orderBudget && orderWant * orderWant * 4 > orderBudget,
        "the pass 11 extent's budget holds two display greys and not four");
      // The changes whose requests carry the finish-order assertion, so
      // the row can prove at the end that at least six of them ran.
      const orderChanges = [];
      const orderChange = async (name, act) => {
        const mark = orderLog.length;
        await act();
        for (let waited = 0; waited < 200; waited += 1) {
          const painted = await orderPage.evaluate(() => ({
            key: viewports[0].paintedKey === cacheKey(currentImage(viewports[0]), viewports[0]),
            busy: viewports[0].mainBusy || viewports[0].liveBusy,
          }));
          if (painted.key && !painted.busy) break;
          await orderPage.waitForTimeout(100);
        }
        await waitGateIdle(orderPage);
        for (let waited = 0; waited < 100
          && orderLog.slice(mark).some((entry) => entry.finished === null); waited += 1) {
          await orderPage.waitForTimeout(100);
        }
        const requests = orderLog.slice(mark);
        assert.ok(requests.every((entry) => entry.finished !== null),
          `${name}: every request the change sent finished`);
        const vis = await orderPage.evaluate(() => filePosts.get(currentImage(viewports[0]).file));
        const alive = requests.filter((entry) => !entry.failed);
        const visible = alive.find((entry) => entry.id === vis);
        const neighbours = alive.filter((entry) => entry.id !== vis);
        console.error("case measured:", name,
          JSON.stringify({ requests: alive.length, visible: Boolean(visible), neighbours: neighbours.length }));
        // A scroll onto the prefetched neighbour paints from the cache and
        // sends the next neighbour alone, and a scroll back sends the
        // visible request alone, so neither carries an order to assert.
        if (visible && neighbours.length > 0) {
          for (const neighbour of neighbours) {
            assert.ok(neighbour.finished > visible.finished,
              `${name}: the visible request finished before a neighbour did`);
          }
          orderChanges.push(name);
        }
      };
      for (let toggle = 0; toggle < 8; toggle += 1) {
        await orderChange(`invert ${toggle + 1}`, () => viewerAction(orderPage.locator("#invert"), "click"));
      }
      await orderChange("scroll down", () => orderPage.keyboard.press("ArrowDown"));
      await orderChange("scroll up", () => orderPage.keyboard.press("ArrowUp"));
      assert.ok(orderChanges.length >= 6,
        "at least six of the row's changes sent the visible request beside a neighbour and carried the finish order");
      await waitGateIdle(orderPage);
    } finally {
      await orderPage.close();
    }

    // D1, the lead ruling after review pass 12. A second zoom made while
    // the first zoom's visible draw still renders must not put the new
    // state's neighbour on the wire ahead of the new state's visible draw.
    // The pump schedules the neighbours from the visible reply, and only
    // while the viewport still names the state the request was sent under,
    // so the first zoom's stale reply schedules nothing and the first
    // request after the second zoom is the second zoom's own visible draw,
    // with its neighbours scheduled from that draw's reply. The row zooms
    // to near 4400 square, waits only for the first request's dispatch, and
    // then zooms to near 4800 square inside the same render: a display
    // reply at this extent takes about three seconds on this host, so the
    // second zoom, made within milliseconds of the first dispatch, cannot
    // be overtaken by the first reply. No route interception: the requests
    // are observed through page.on("request") and "requestfinished". The
    // page-video.test.ts unit row pins the ordering case by case with a
    // held reply stub, so this row is the real-wire corroboration of the
    // zoom-twice gesture.
    const rezoomPage = await newRemoteObservationPage(browser, { viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 });
    rezoomPage.setDefaultTimeout(30000);
    try {
      const rezoomLog = [];
      const rezoomT0 = Date.now();
      rezoomPage.on("request", (request) => {
        if (!request.url().endsWith("/preview")) return;
        const entry = {
          id: request.headers()["x-ocelli-file"] || null,
          width: request.headers()["x-ocelli-display-width"] || null,
          sent: Date.now() - rezoomT0,
          finished: null,
          failed: false,
        };
        rezoomLog.push(entry);
        request._rezoomEntry = entry;
      });
      rezoomPage.on("requestfinished", (request) => {
        if (request._rezoomEntry) request._rezoomEntry.finished = Date.now() - rezoomT0;
      });
      rezoomPage.on("requestfailed", (request) => {
        if (request._rezoomEntry) {
          request._rezoomEntry.failed = true;
          request._rezoomEntry.finished = Date.now() - rezoomT0;
        }
      });
      await rezoomPage.goto(server.url);
      await rezoomPage.locator("#folder").setInputFiles(folder);
      await rezoomPage.waitForFunction(() => activeViewport().imageWidth, null, { timeout: 20000 });
      await viewerAction(rezoomPage.locator("#layout"), "click");
      await rezoomPage.locator('#layout-picker [data-columns="2"][data-rows="2"]').click();
      await rezoomPage.waitForFunction(() => Boolean(viewports[1] && viewports[1].imageWidth), null, { timeout: 20000 });
      await choose(rezoomPage, 0, 1);
      await waitDisplayReply(rezoomPage, 0);
      await waitSettled(rezoomPage, 0);
      await rezoomPage.evaluate(() => setActive(0));
      await waitGateIdle(rezoomPage);
      const rezoomMark = rezoomLog.length;
      const rezoomZoom = (target) => rezoomPage.evaluate((target) => {
        const vp = viewports[0];
        const rect = vp.dom.canvas.getBoundingClientRect();
        zoomAt(vp, rect.left + rect.width / 2, rect.top + rect.height / 2, target / (32 * vp.scale));
        return { scale: vp.scale };
      }, target);
      const rezoomFirst = await rezoomZoom(4400);
      const rezoomWantFirst = Math.round(32 * rezoomFirst.scale);
      for (let waited = 0; rezoomLog.length === rezoomMark && waited < 200; waited += 1) {
        await rezoomPage.waitForTimeout(50);
      }
      assert.ok(rezoomLog.length > rezoomMark,
        "the first zoom's visible request was dispatched");
      assert.ok(rezoomLog[rezoomMark].finished === null,
        "the second zoom is made while the first zoom's visible draw renders");
      const rezoomSecond = await rezoomZoom(4800);
      const rezoomWantSecond = Math.round(32 * rezoomSecond.scale);
      assert.ok(Math.abs(rezoomWantFirst - 4400) <= 40,
        "the row's first zoom is near 4400 square");
      assert.ok(Math.abs(rezoomWantSecond - 4800) <= 40,
        "the row's second zoom is near 4800 square");
      await waitBacking(rezoomPage, 0, [rezoomWantSecond, rezoomWantSecond]);
      await waitSettled(rezoomPage, 0);
      await waitGateIdle(rezoomPage);
      const rezoomRequests = rezoomLog.slice(rezoomMark);
      assert.ok(rezoomRequests.every((entry) => entry.finished !== null),
        "every request the row sent finished");
      const rezoomVis = await rezoomPage.evaluate(() => filePosts.get(currentImage(viewports[0]).file));
      const rezoomAlive = rezoomRequests.filter((entry) => !entry.failed);
      const rezoomVisible = rezoomAlive.filter((entry) => entry.id === rezoomVis);
      const rezoomNeighbours = rezoomAlive.filter((entry) => entry.id !== rezoomVis);
      assert.ok(rezoomVisible.length >= 2,
        "the row sent the first zoom's visible draw and the second zoom's visible draw");
      const rezoomNew = rezoomVisible[rezoomVisible.length - 1];
      assert.ok(Math.abs(Number(rezoomNew.width) - rezoomWantSecond) <= 40,
        "the last visible request is the second zoom's own visible draw");
      assert.ok(rezoomNeighbours.length >= 1,
        "the second zoom's reply scheduled a neighbour, so the row exercises the ordering");
      for (const neighbour of rezoomNeighbours) {
        assert.ok(neighbour.sent > rezoomNew.sent,
          "no neighbour was dispatched before the new state's visible draw was");
        assert.ok(neighbour.finished > rezoomNew.finished,
          "the new state's visible draw finished before a neighbour did");
      }
      console.error("case measured:", "zoom 4400 then 4800 inside one render",
        JSON.stringify({
          requests: rezoomAlive.length,
          visible: rezoomVisible.length,
          neighbours: rezoomNeighbours.length,
          firstWant: rezoomWantFirst,
          secondWant: rezoomWantSecond,
        }));
    } finally {
      await rezoomPage.close();
    }
  } finally {
    stopByPid(server.pid);
  }
}

/** The stored ramp arrays the byte derivations read. */
function rampStored(k) {
  const stored = new Array(32 * 32);
  for (let y = 0; y < 32; y += 1) {
    for (let x = 0; x < 32; x += 1) stored[y * 32 + x] = rampA(x, y, k);
  }
  return stored;
}

function rampBStored() {
  const stored = new Array(32 * 32);
  for (let y = 0; y < 32; y += 1) {
    for (let x = 0; x < 32; x += 1) stored[y * 32 + x] = rampB(x, y);
  }
  return stored;
}

function rampD() {
  const stored = new Array(128 * 96);
  for (let y = 0; y < 96; y += 1) {
    for (let x = 0; x < 128; x += 1) stored[y * 128 + x] = 2 * x;
  }
  return stored;
}

/** The remote cell's committed selector state and the trials the page sent. */
function remoteCell(page) {
  return page.evaluate(() => ({
    select: activeViewport().dom.interpSelect.value,
    hidden: activeViewport().dom.interp.hidden,
    interpolation: activeViewport().interpolation,
    status: document.getElementById("status").textContent,
    trials: window.__f246Trials.slice(),
  }));
}

/** The remote canvas's geometry: the picture is the centred square of the
 * bound raster, the fit of a square image, so a device point inside it maps
 * to the source coordinate ((dx - left + 0.5) * 64 / side) per the display
 * contract. */
function remoteGeometry(page) {
  return page.evaluate(() => {
    const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
    const side = Math.min(canvas.width, canvas.height);
    return { width: canvas.width, height: canvas.height,
      left: (canvas.width - side) / 2, top: (canvas.height - side) / 2, side };
  });
}

/** The remote canvas's own bytes at absolute device points. */
function remoteBytes(page, points) {
  return page.evaluate((points) => {
    const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
    const copy = document.createElement("canvas");
    copy.width = canvas.width;
    copy.height = canvas.height;
    const ctx = copy.getContext("2d");
    ctx.drawImage(canvas, 0, 0);
    return points.map(([x, y]) => [...ctx.getImageData(x, y, 1, 1).data]);
  }, points);
}

/** A checksum of the remote canvas's whole backing, for change detection. */
function remoteChecksum(page) {
  return page.evaluate(() => {
    const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
    const copy = document.createElement("canvas");
    copy.width = canvas.width;
    copy.height = canvas.height;
    const ctx = copy.getContext("2d");
    ctx.drawImage(canvas, 0, 0);
    const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
    let sum = 0;
    for (let index = 0; index < data.length; index += 1) sum = (sum * 31 + data[index]) >>> 0;
    return { width: canvas.width, height: canvas.height, sum };
  });
}

/** The remote canvas's quadrant interiors have become the expected bytes. */
async function waitRemoteQuads(page, want) {
  await page.waitForFunction((want) => {
    const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
    if (!canvas || !canvas.width) return false;
    const copy = document.createElement("canvas");
    copy.width = canvas.width;
    copy.height = canvas.height;
    const ctx = copy.getContext("2d");
    ctx.drawImage(canvas, 0, 0);
    const side = Math.min(canvas.width, canvas.height);
    const left = (canvas.width - side) / 2;
    const top = (canvas.height - side) / 2;
    return [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]].every(([x, y], index) => {
      const pixel = [...ctx.getImageData(Math.floor(left + side * x), Math.floor(top + side * y), 1, 1).data];
      return want[index].every((value, c) => pixel[c] === value);
    });
  }, want, { timeout: 20000 });
}

/** The published border run is the blend ramp the Linear contract draws
 * between two constant quadrants: grey bytes only, monotone in the run's
 * own direction, every value strictly between the two quadrant display
 * bytes, and more than two distinct values. A Nearest step across the same
 * border draws only the two quadrant bytes themselves, so no monotone
 * intermediate run can be a nearest substitution. */
function assertBorderRamp(pixels, one, other, label) {
  const values = pixels.map((pixel) => {
    assert.ok(pixel[0] === pixel[1] && pixel[1] === pixel[2] && pixel[3] === 255,
      `${label}: the border draws grey bytes`);
    return pixel[0];
  });
  const low = Math.min(one, other);
  const high = Math.max(one, other);
  const descending = values[values.length - 1] < values[0];
  for (let index = 1; index < values.length; index += 1) {
    assert.ok(descending ? values[index] <= values[index - 1] : values[index] >= values[index - 1],
      `${label}: the border blends monotonically`);
  }
  for (const value of values) {
    assert.ok(value > low && value < high,
      `${label}: the border blends strictly between the quadrant bytes at ${value}`);
  }
  assert.ok(new Set(values).size >= 3,
    `${label}: the border blends at intermediate steps, not a nearest step`);
}

async function remoteInterpolationOwner(page, frame, mode) {
  const ready = await page.waitForFunction(({ frame, mode }) => {
    const vp = activeViewport(), owner = remoteOwnerAt(vp);
    const pair = owner && remotePairs.get(owner.spawn);
    const canvas = pair?.canvas;
    if (!owner || owner.sourceKind !== 0 || !vp.remoteDisplayed || vp.mprRemote ||
        owner.publishedFrame !== frame || Number(vp.dom.interpSelect.value) !== mode ||
        canvas !== vp.dom.remoteWrap.firstElementChild || !canvas?.checkVisibility()) return null;
    const { studyUid, seriesUid, instanceUid } = owner.identity;
    const stamp = owner.captureStamp;
    return { route: "dicomweb-render-canvas", viewport: vp.cell, generation: owner.renderGeneration,
      intent: owner.intent, frame: owner.publishedFrame, mode: Number(vp.dom.interpSelect.value),
      identity: [studyUid, seriesUid, instanceUid], stamp: stamp && {
        generation: stamp.generation, intent: stamp.intent, frame: stamp.frame, revision: stamp.revision,
      } };
  }, { frame, mode }, { timeout: 20000 });
  try { return await ready.jsonValue(); } finally { await ready.dispose(); }
}

async function addressedInterpolationRenderer(page, address) {
  if (!address) return null;
  const workers = page.workers().filter(worker => new URL(worker.url()).pathname === "/render-worker.js");
  if (workers.length !== 1) return null;
  return workers[0].evaluate(address =>
    globalThis.__f262InterpolationPublication?.(address) ?? null, address).catch(() => null);
}

/** AC9's remote halves and AC11's remote refusal, through the real worker
 * envelope and the real published canvas. */
async function runRemote(browser, binary, observations, receipt) {
  const nativePort = await freePort();
  const origin = `http://127.0.0.1:${nativePort}`;
  const upstream = await startSyntheticDicomweb({ origin, study: STUDY, series: SERIES,
    instances: [{ uid: MONO_UID, part10: monoEnhanced(MONO_UID, [QUADS_A, QUADS_B]) },
      { uid: COLOUR_UID, part10: colourPart10(COLOUR_UID) },
      { uid: WAVE_UID, part10: waveformPart10(WAVE_UID) }] });
  let viewer;
  let context;
  try {
    viewer = await startViewer(binary, { OCELLI_PORT: String(nativePort),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url, OCELLI_VIEWER_WADO_URI_URL: upstream.url + "/wado" });
    const named = await receipt?.bind(viewer.url, "dicomweb");
    context = await browser.newContext({ viewport: { width: 1100, height: 800 } });
    if (receipt) await context.route("**/render-worker.js", async route => {
      const response = await route.fetch();
      await route.fulfill({ response, body: receipt.workerSource(await response.text()) });
    });
    await hookWorkerTrials(context);
    const page = await newRemoteObservationPage(context);
    page.setDefaultTimeout(30000);
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await page.goto(origin);
    await page.locator("#source-synthetic").click();
    await page.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy, null, { timeout: 20000 });
    await page.locator("#source-dicomweb").click();
    await page.locator("#remote-list button", { hasText: STUDY }).click();
    await page.locator("#remote-list button", { hasText: SERIES }).click();

    // AC9, the monochrome frame. The settled default is the Nearest interior
    // bytes the window mirror derives, with the selector committed at 0.
    await page.locator("#remote-list button", { hasText: MONO_UID }).click();
    await remoteState(page, FETCHED, upstream);
    await page.locator("#remote-display").click();
    await remoteState(page, SHOWN, upstream);
    const quadsA = QUADS_A.map((value) => {
      const byte = windowByte(40, 400, value - 1024);
      return [byte, byte, byte, 255];
    });
    await waitRemoteQuads(page, quadsA);
    const settled = await remoteCell(page);
    assert.equal(settled.select, "0", "the remote cell commits Nearest by default");
    assert.equal(settled.hidden, false, "the selector is offered on the remote image cell");
    const nearestSum = await remoteChecksum(page);
    const nearestOwner = named && await remoteInterpolationOwner(page, 0, 0);
    await named?.reach(page);

    // The identical Linear choice: the trial rides a commands envelope, the
    // worker applies it, redraws and publishes once, and the interior bytes
    // stay the constants the blend of a constant region is while the
    // quadrant borders become the blend ramp the kernel owes. The camera's
    // own binary32 placement decides each border column's fraction, so the
    // run is asserted as the ramp the Linear contract draws, monotone and
    // strictly between the two quadrant display bytes, which a Nearest step
    // never produces: Nearest draws only the two quadrant bytes themselves.
    await choose(page, 0, 1);
    await page.waitForFunction(() => window.__f246Trials.length === 1
      && window.__f246Trials[0].interpolation === 1
      && window.__f246Trials[0].generation === 1, null, { timeout: 20000 });
    const geometry = await remoteGeometry(page);
    const borderY = geometry.top + Math.floor(geometry.side * 0.25);
    const centreX = geometry.left + geometry.side / 2;
    const borderX = [];
    for (let k = -3; k <= 3; k += 1) borderX.push(Math.round(centreX) + k);
    await page.waitForFunction((before) => {
      const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
      const copy = document.createElement("canvas");
      copy.width = canvas.width;
      copy.height = canvas.height;
      const ctx = copy.getContext("2d");
      ctx.drawImage(canvas, 0, 0);
      const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
      let sum = 0;
      for (let index = 0; index < data.length; index += 1) sum = (sum * 31 + data[index]) >>> 0;
      return sum !== before.sum;
    }, nearestSum, { timeout: 20000 });
    await waitRemoteQuads(page, quadsA);
    const borderGot = await remoteBytes(page, borderX.map((dx) => [dx, borderY]));
    assertBorderRamp(borderGot, windowByte(40, 400, QUADS_A[0] - 1024),
      windowByte(40, 400, QUADS_A[1] - 1024), "frame one");
    const linear = await remoteCell(page);
    assert.equal(linear.select, "1", "the selector follows the dispatched Linear intent");
    const linearSum = await remoteChecksum(page);
    let linearOwner, linearRenderer;
    if (named) {
      linearOwner = await remoteInterpolationOwner(page, 0, 1);
      // The public capture stamp may still name Nearest after the Linear
      // bitmap is visible. Ask the same render worker for the actual trial.
      if (nearestOwner.stamp) {
        const { generation, intent, frame, mode } = linearOwner;
        linearRenderer = await addressedInterpolationRenderer(page, {
          generation, intent, frame, mode, trial: 1, afterRevision: nearestOwner.stamp.revision,
        });
      }
      assert.deepEqual(await remoteChecksum(page), linearSum,
        "the checked Linear publication must retain the observed pixels");
    }
    observations.push({ case: "remote-linear", border: borderGot });
    console.error("case done:", "remote-linear");

    // Radix emits a change only for a new selection. Submit the identical
    // intent at the viewer entry point to check that the worker keeps the
    // canvas byte-identical even when it receives a second trial.
    await page.evaluate(() => chooseInterpolation(viewports[0], 1));
    await page.waitForFunction(() => window.__f246Trials.length === 2
      && window.__f246Trials[1].interpolation === 1
      && window.__f246Trials[1].generation === 2, null, { timeout: 20000 });
    await page.waitForTimeout(600);
    const repeatedSum = await remoteChecksum(page);
    assert.deepEqual(repeatedSum, linearSum, "the identical repeat republishes no pixel");
    const repeated = await remoteCell(page);
    assert.equal(repeated.select, "1", "the repeat keeps the committed mode");
    observations.push({ case: "remote-repeat" });
    console.error("case done:", "remote-repeat");

    // The next frame publishes its own blend under the still committed
    // Linear: the quadrant interiors carry frame two's own bytes and no new
    // trial was sent.
    await page.keyboard.press("ArrowDown");
    const quadsB = QUADS_B.map((value) => {
      const byte = windowByte(40, 400, value - 1024);
      return [byte, byte, byte, 255];
    });
    await waitRemoteQuads(page, quadsB);
    const framed = await remoteCell(page);
    assert.equal(framed.select, "1", "the mode survives the frame step");
    assert.equal(framed.trials.length, 2, "the frame step sends no interpolation trial");
    const frameBorderGot = await remoteBytes(page, borderX.map((dx) => [dx, borderY]));
    assertBorderRamp(frameBorderGot, windowByte(40, 400, QUADS_B[0] - 1024),
      windowByte(40, 400, QUADS_B[1] - 1024), "frame two");
    if (named) {
      const nextOwner = await remoteInterpolationOwner(page, 1, 1);
      await named.settle({ nearest: nearestOwner, linear: linearOwner, next: nextOwner, trials: framed.trials,
        pixels: { first: borderGot, second: frameBorderGot, nearestSum, linearSum, repeatedSum },
        renderer: { linear: linearRenderer, next: await addressedInterpolationRenderer(page, nextOwner.stamp) } });
    }
    observations.push({ case: "remote-frame" });
    console.error("case done:", "remote-frame");

    // AC11's remote refusal. Show local first: picking another instance
    // from the list happens from the local view, as the suite's own flow
    // does. The waveform cell keeps the selector offered, the choice
    // refuses by name, nothing is sent and the mode stays Nearest.
    await page.locator("#remote-local").click();
    await page.waitForFunction(() => remoteOwner === null, null, { timeout: 20000 });
    await page.locator("#remote-list button", { hasText: WAVE_UID }).click();
    await remoteState(page, FETCHED, upstream);
    await page.locator("#remote-display").click();
    await remoteState(page, WAVE_SHOWN, upstream);
    const waveCell = await remoteCell(page);
    assert.equal(waveCell.select, "0", "the new remote source starts at Nearest");
    await choose(page, 0, 1);
    await page.waitForFunction((sentence) => document.getElementById("status").textContent === sentence,
      WAVEFORM_REFUSAL, { timeout: 20000 });
    const refused = await remoteCell(page);
    assert.equal(refused.select, "0", "the waveform refusal keeps the committed Nearest");
    assert.equal(refused.trials.length, 2, "the refusal sends no worker trial");
    observations.push({ case: "remote-waveform-refusal" });
    console.error("case done:", "remote-waveform-refusal");

    // AC11's supported retry, which is also AC9's RGB half. Show local,
    // then pick the colour frame: it starts at Nearest and the choice
    // commits and publishes.
    await page.locator("#remote-local").click();
    await page.waitForFunction(() => remoteOwner === null, null, { timeout: 20000 });
    await page.locator("#remote-list button", { hasText: COLOUR_UID }).click();
    await remoteState(page, FETCHED, upstream);
    await page.locator("#remote-display").click();
    await remoteState(page, SHOWN, upstream);
    const colours = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [128, 64, 32, 255]];
    await waitRemoteQuads(page, colours);
    const colourNearestSum = await remoteChecksum(page);
    await choose(page, 0, 1);
    await page.waitForFunction(() => window.__f246Trials.length === 3
      && window.__f246Trials[2].interpolation === 1
      && window.__f246Trials[2].generation === 1, null, { timeout: 20000 });
    // The publish the trial owes changes the canvas: the border columns the
    // blend draws are not the nearest step's. The same sync the monochrome
    // leg waits for.
    await page.waitForFunction((before) => {
      const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
      const copy = document.createElement("canvas");
      copy.width = canvas.width; copy.height = canvas.height;
      const ctx = copy.getContext("2d");
      ctx.drawImage(canvas, 0, 0);
      const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
      let sum = 0;
      for (let index = 0; index < data.length; index += 1) sum = (sum * 31 + data[index]) >>> 0;
      return sum !== before.sum;
    }, colourNearestSum, { timeout: 20000 });
    await waitRemoteQuads(page, colours);
    const colourCell = await remoteCell(page);
    assert.equal(colourCell.select, "1", "the supported image retries and commits Linear");
    // AC9's RGB half detects a missing Linear. The colour fixture's red and
    // green quadrants meet at the picture's mid column, and a Linear draw
    // blends the two constant quadrants channel-wise across the columns the
    // camera's own binary32 placement places between source texels 31 and
    // 32, so the run's position in device columns is the camera's, not the
    // page's. A Nearest step across the same border draws only the two
    // quadrant colours themselves. The assertions are the properties the
    // blend contract derives, over a window wide enough for the placement:
    // the quadrants' own blue stays 0 through any channel-wise blend, the
    // channels move monotonically from red to green, and at least three
    // columns draw both channels strictly between the quadrant values,
    // which no nearest step produces.
    const colourGeometry = await remoteGeometry(page);
    const colourY = colourGeometry.top + Math.floor(colourGeometry.side * 0.25);
    const colourCentreX = colourGeometry.left + Math.floor(colourGeometry.side / 2);
    const colourRun = [];
    for (let k = -8; k <= 8; k += 1) colourRun.push([colourCentreX + k, colourY]);
    const colourBorder = await remoteBytes(page, colourRun);
    let blends = 0;
    let previousRed = null;
    for (const [index, pixel] of colourBorder.entries()) {
      assert.ok(pixel[3] === 255, `the RGB border draws opaque at ${index}`);
      assert.deepEqual(pixel[2], 0, `the RGB border keeps the quadrants' blue at ${index}`);
      assert.ok(pixel[0] >= 0 && pixel[0] <= 255 && pixel[1] >= 0 && pixel[1] <= 255,
        `the RGB border stays in the channels' range at ${index}`);
      const pure = (pixel[0] === 255 && pixel[1] === 0) || (pixel[0] === 0 && pixel[1] === 255);
      if (!pure) {
        assert.ok(pixel[0] > 0 && pixel[0] < 255 && pixel[1] > 0 && pixel[1] < 255,
          `the RGB border blends both channels at ${index}: ${pixel}`);
        blends += 1;
      }
      if (previousRed !== null) {
        assert.ok(pixel[0] <= previousRed, `the RGB border blends monotonically at ${index}`);
      }
      previousRed = pixel[0];
    }
    assert.ok(blends >= 3, `the RGB border blends at intermediate steps, not a nearest step: ${blends}`);
    assert.deepEqual(errors, [], "the remote page raised no page errors");
    observations.push({ case: "remote-colour" });
    console.error("case done:", "remote-colour");
  } finally {
    if (context) await context.close().catch(() => {});
    if (viewer) stopByPid(viewer.pid);
    await upstream.close();
  }
}

const isMain = process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1];
if (isMain) {
  main().then(() => process.exit(0), (error) => {
    console.error(error);
    process.exit(1);
  });
}
