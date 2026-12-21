/* global remoteChooseWindow, remoteViewAction, openFiles, remoteDisplayBusy, remoteOwner, remotePairs, fileSerial, requestAnimationFrame, structuredClone, remoteFlushBatch, self, MessagePort, MessageChannel, OffscreenCanvas, PointerEvent */
// F-202 normal-worker single and multiframe controls. Synthetic files remain in memory.
// PS3.3 C.11.2.1.3.2: LINEAR_EXACT centre127.5/width255 maps stored
// 0,64,128,255 to the same display bytes. Large quadrant interiors avoid
// interpolation at boundaries. MONOCHROME1 reverses those bytes once.
// This script acquires no performance, security or actual trap evidence.
import { chooseFilterControl, observeFilter } from "./filter-case-receipts.mjs";
import { viewerAction } from "./viewer-tool.mjs";
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createServer } from "node:net";
import { readFile } from "node:fs/promises";
import http from "node:http";
import { longEl, shortEl, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { newRemoteObservationPage, startSyntheticDicomweb } from "./dicomweb.mjs";
import { ensureTrapProbe } from "./trap-probe.mjs";
import { imageTransferTrace } from "./remote-transfer-observer.mjs";

const STUDY = "2.25.202001";
const SERIES = "2.25.202002";
const A = "2.25.202003";
const B = "2.25.202004";
const C = "2.25.202005";
const FILTER_IMPULSE = "2.25.131001";
const D = "2.25.202006";
const E = "2.25.202007";
const WF = "2.25.202008";
const FETCHED = "The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.";
const SHOWN = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";
const IDLE = "The DICOMweb panel is idle.";

function text(value, nul = false) {
  return Buffer.from(value.length % 2 ? value + (nul ? "\0" : " ") : value, "ascii");
}
function u16(value) { const out = Buffer.alloc(2); out.writeUInt16LE(value); return out; }

function image(uid, inverse) {
  const sop = "1.2.840.10008.5.1.4.1.1.7";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)),
    shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)),
    shortEl(2, 0x12, "UI", text("2.25.202", true))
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
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text(inverse ? "MONOCHROME1" : "MONOCHROME2")),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(64)),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1050, "DS", text("127.5")), shortEl(0x28, 0x1051, "DS", text("255")),
    shortEl(0x28, 0x1056, "CS", text("LINEAR_EXACT")), longEl(0x7fe0, 0x10, "OW", pixels)
  ]);
}

// F-265 AC27, PS3.3 C.10.9.1.4.2/.7. The existing explicit-VR builders
// write channel-fastest signed16 samples, with no pixel module or fake facts.
// ---- F-202 slice V fixtures. Each mirrors a hand-computed fixture of
// crates/ocelli-wasm/tests/remote_independent.rs, carries the same stored
// values, and is cited by the acceptance row that reads it. All are
// explicit VR little endian under the Secondary Capture SOP class, the
// shape image() already stages successfully.
const SC_SOP = "1.2.840.10008.5.1.4.1.1.7";

function usWords(element, words) {
  const out = Buffer.alloc(words.length * 2);
  words.forEach((word, at) => out.writeUInt16LE(word, at * 2));
  return shortEl(0x28, element, "US", out);
}

function flatInstance(uid, dataset) {
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(SC_SOP, true)),
    shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)),
    shortEl(2, 0x12, "UI", text("2.25.202099", true))
  ]);
  const groupLength = Buffer.alloc(4); groupLength.writeUInt32LE(meta.length);
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", groupLength), meta, ...dataset
  ]);
}

// The monochrome image pixel head, PS3.3 C.7.6.3, in the element order the
// Rust fixtures use: window pair, then rescale pair, then VOI LUT Function.
function monoHead({ uid, photometric, columns, rows, representation, slope, intercept, center, width, fn, shutter = [] }) {
  const parts = [
    shortEl(8, 0x16, "UI", text(SC_SOP, true)), shortEl(8, 0x18, "UI", text(uid, true)),
    shortEl(8, 0x60, "CS", text("OT")),
    ...shutter,
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text(photometric)),
    shortEl(0x28, 8, "IS", text("1")),
    shortEl(0x28, 0x10, "US", u16(rows)), shortEl(0x28, 0x11, "US", u16(columns)),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(representation))
  ];
  if (center !== null) parts.push(shortEl(0x28, 0x1050, "DS", text(center)));
  if (width !== null) parts.push(shortEl(0x28, 0x1051, "DS", text(width)));
  parts.push(shortEl(0x28, 0x1052, "DS", text(intercept)), shortEl(0x28, 0x1053, "DS", text(slope)));
  if (fn !== null) parts.push(shortEl(0x28, 0x1056, "CS", text(fn)));
  return parts;
}

// PS3.3 C.7.6.11: the one-based inclusive rectangle stays visible. A
// presentation value of 0x8000 gives round(32768 * 255 / 65535) = 128.
function rectangularShutter(left, right, top, bottom) {
  return [
    shortEl(0x18, 0x1600, "CS", text("RECTANGULAR")),
    shortEl(0x18, 0x1602, "IS", text(String(left))),
    shortEl(0x18, 0x1604, "IS", text(String(right))),
    shortEl(0x18, 0x1606, "IS", text(String(top))),
    shortEl(0x18, 0x1608, "IS", text(String(bottom))),
    shortEl(0x18, 0x1622, "US", u16(0x8000))
  ];
}

// AC20's base frame at AC1's inputs, HLD 18.2 and 18.3, PS3.3 C.11.1 and
// C.11.2.1.2: columns 4, rows 1, 16-bit words, Pixel Representation 1,
// stored -160, -60, 40, 240, rescale 1 and 0, window 40/400, no VOI LUT
// Function, so C.11.2.1.2.2's LINEAR default stands.
function windowedMonoInstance(uid, photometric, shutter = []) {
  const stored = Buffer.alloc(8);
  [-160, -60, 40, 240].forEach((value, at) => stored.writeInt16LE(value, at * 2));
  return flatInstance(uid, [
    ...monoHead({ uid, photometric, columns: 4, rows: 1, representation: 1, slope: "1", intercept: "0", center: "40", width: "400", fn: null, shutter }),
    longEl(0x7fe0, 0x10, "OW", stored)
  ]);
}

// AC2, PS3.3 C.11.1 and C.11.2.1.2. A 2 by 1 unsigned instance stores 20
// and 40, rescale slope 2 and intercept 0, so the modality values are 40
// and 80, both exact in f32, and the same centre 40, width 400 LINEAR pair
// draws them, hand-computed through C.11.2.1.2.1 as AC1's row:
// ((80 - 39.5) / 399 + 0.5) * 255 = 153.383, drawn 153, and
// ((40 - 39.5) / 399 + 0.5) * 255 = 127.819, drawn 128. Skipping the
// rescale draws 115 and 128, a slope of 0.5 draws 109 and 115 and an
// inverted slope draws 77 and 51, each distinct at the same positions.
function slopeTwoInstance(uid) {
  const stored = Buffer.alloc(4);
  [20, 40].forEach((value, at) => stored.writeUInt16LE(value, at * 2));
  return flatInstance(uid, [
    ...monoHead({ uid, photometric: "MONOCHROME2", columns: 2, rows: 1, representation: 0, slope: "2", intercept: "0", center: "40", width: "400", fn: null }),
    longEl(0x7fe0, 0x10, "OW", stored)
  ]);
}

// AC3's invalid codestream, PS3.5 Annex A's 1.2.840.10008.1.2.5 and G.5.
// A 1 by 2 8-bit MONOCHROME2 instance under RLE Lossless whose one
// fragment is 28 bytes, shorter than the 64-byte RLE header, so the
// bounded parse and the stage's registry lookup accept the body
// and only the frame decode reads the codestream. The armed wrong-uid case
// stages it: the identity triple check refuses `wrong-uid` before any
// decode, and an implementation that decoded first would answer `decode`,
// never `wrong-uid`. Mirrors the broken RLE fixture of
// crates/ocelli-wasm/tests/remote_independent.rs.
function brokenRleInstance(uid) {
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(SC_SOP, true)),
    shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.5", true)),
    shortEl(2, 0x12, "UI", text("2.25.202099", true))
  ]);
  const groupLength = Buffer.alloc(4); groupLength.writeUInt32LE(meta.length);
  const item = (bytes) => {
    const header = Buffer.alloc(8);
    header.writeUInt16LE(0xfffe, 0); header.writeUInt16LE(0xe000, 2);
    header.writeUInt32LE(bytes.length, 4);
    return Buffer.concat([header, bytes]);
  };
  const fragment = Buffer.alloc(28); fragment.writeUInt32LE(7);
  const pixel = Buffer.concat([
    Buffer.from([0xe0, 0x7f, 0x10, 0x00]), Buffer.from("OB"), Buffer.from([0, 0]),
    Buffer.from([0xff, 0xff, 0xff, 0xff]),
    item(Buffer.alloc(0)), item(fragment),
    Buffer.from([0xfe, 0xff, 0xdd, 0xe0, 0, 0, 0, 0])
  ]);
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", groupLength), meta,
    shortEl(8, 0x16, "UI", text(SC_SOP, true)), shortEl(8, 0x18, "UI", text(uid, true)),
    shortEl(8, 0x60, "CS", text("OT")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text("MONOCHROME2")),
    shortEl(0x28, 8, "IS", text("1")),
    shortEl(0x28, 0x10, "US", u16(1)), shortEl(0x28, 0x11, "US", u16(2)),
    shortEl(0x28, 0x100, "US", u16(8)), shortEl(0x28, 0x101, "US", u16(8)),
    shortEl(0x28, 0x102, "US", u16(7)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1050, "DS", text("10")), shortEl(0x28, 0x1051, "DS", text("20")),
    shortEl(0x28, 0x1052, "DS", text("0")), shortEl(0x28, 0x1053, "DS", text("1")),
    shortEl(0x28, 0x1056, "CS", text("LINEAR_EXACT")),
    pixel
  ]);
}

// AC18, PS3.3 C.11.2.1.2.1 and C.11.2.1.3.2: AC1's four inputs plus 140,
// the input that separates the two linear functions through the 1024-wide
// ramp, LINEAR displaying 191.729 and drawing 192, LINEAR_EXACT displaying
// 191.250 and drawing 191.
function linearExactInstance(uid) {
  const stored = Buffer.alloc(10);
  [-160, -60, 40, 240, 140].forEach((value, at) => stored.writeInt16LE(value, at * 2));
  return flatInstance(uid, [
    ...monoHead({ uid, photometric: "MONOCHROME2", columns: 5, rows: 1, representation: 1, slope: "1", intercept: "0", center: "40", width: "400", fn: "LINEAR_EXACT" }),
    longEl(0x7fe0, 0x10, "OW", stored)
  ]);
}

// AC19, PS3.3 C.11.2.1.3.1: the 18.3 inputs over 2 by 2 pixels, row major
// -160, 40, -60, 240, window 40/400, VOI LUT Function SIGMOID, drawn
// 30, 128, 225, 69 through display_index's largest-code-not-past-half rule.
function sigmoidInstance(uid) {
  const stored = Buffer.alloc(8);
  [-160, 40, -60, 240].forEach((value, at) => stored.writeInt16LE(value, at * 2));
  return flatInstance(uid, [
    ...monoHead({ uid, photometric: "MONOCHROME2", columns: 2, rows: 2, representation: 1, slope: "1", intercept: "0", center: "40", width: "400", fn: "SIGMOID" }),
    longEl(0x7fe0, 0x10, "OW", stored)
  ]);
}

// AC16, PS3.3 C.11.2.1.3.2: stored 0 to 99 over 10 by 10 unsigned, no
// Window Center, no Window Width, no VOI LUT Sequence, rescale 1 and 0, so
// the decode carries the automatic window over the 99 counted values and
// the drawn bytes at stored 0, 16, 49, 82 and 98 are 0, 39, 125, 211, 253.
function autoWindowInstance(uid) {
  const stored = Buffer.alloc(200);
  for (let value = 0; value < 100; value++) stored.writeUInt16LE(value, value * 2);
  return flatInstance(uid, [
    ...monoHead({ uid, photometric: "MONOCHROME2", columns: 10, rows: 10, representation: 0, slope: "1", intercept: "0", center: null, width: null, fn: null }),
    longEl(0x7fe0, 0x10, "OW", stored)
  ]);
}

// AC21, PS3.3 C.7.6.3.1.5's descriptor rule: 8-bit palette indices 2 and 5
// over 1 by 2, twelve 8-bit entries, first mapped input 0, entry 2
// (200, 100, 0) and entry 5 (0, 50, 250), every other entry black,
// including the decoy entries 4 and 10 that a modality index would read
// through the fixture's rescale slope 2.
function paletteInstance(uid, shutter = []) {
  const red = [0, 0, 200, 0, 0, 0, 0, 0, 0, 0, 0, 0];
  const green = [0, 0, 100, 0, 0, 50, 0, 0, 0, 0, 0, 0];
  const blue = [0, 0, 0, 0, 0, 250, 0, 0, 0, 0, 0, 0];
  return flatInstance(uid, [
    shortEl(8, 0x16, "UI", text(SC_SOP, true)), shortEl(8, 0x18, "UI", text(uid, true)),
    shortEl(8, 0x60, "CS", text("OT")),
    ...shutter,
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text("PALETTE COLOR")),
    shortEl(0x28, 8, "IS", text("1")),
    shortEl(0x28, 0x10, "US", u16(2)), shortEl(0x28, 0x11, "US", u16(1)),
    shortEl(0x28, 0x100, "US", u16(8)), shortEl(0x28, 0x101, "US", u16(8)),
    shortEl(0x28, 0x102, "US", u16(7)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1052, "DS", text("0")), shortEl(0x28, 0x1053, "DS", text("2")),
    usWords(0x1101, [12, 0, 8]),
    usWords(0x1102, [12, 0, 8]),
    usWords(0x1103, [12, 0, 8]),
    longEl(0x28, 0x1201, "OW", Buffer.from(red)),
    longEl(0x28, 0x1202, "OW", Buffer.from(green)),
    longEl(0x28, 0x1203, "OW", Buffer.from(blue)),
    longEl(0x7fe0, 0x10, "OB", Buffer.from([2, 5]))
  ]);
}

// AC17, PS3.3 C.11.2.1.2.2 and C.7.6.16.2.10: Window Center "10\40" and
// Window Width "\400", so slot 0 holds a centre and no width and the first
// usable slot is index 1, which the record's window_index names.
function multiValuedWindowInstance(uid) {
  const stored = Buffer.alloc(2); stored.writeUInt16LE(0);
  return flatInstance(uid, [
    ...monoHead({ uid, photometric: "MONOCHROME2", columns: 1, rows: 1, representation: 0, slope: "1", intercept: "0", center: "10\\40", width: "\\400", fn: null }),
    longEl(0x7fe0, 0x10, "OW", stored)
  ]);
}

// F-300 AC3 and AC19, PS3.3 C.7.5.1.1.2, C.11.1 and C.11.2.1.3.2. A 10 by
// 15 unsigned MONOCHROME2 instance storing 0 to 149 in row-major order,
// rescale 1 and 0, no window pair, and a Pixel Padding Range Limit with no
// Pixel Padding Value, so the padding range cannot be read and the
// automatic window refuses. The frame falls back to the range window,
// centre 74.5 and width 149, LINEAR_EXACT: 0 takes ymin, and otherwise
// y = ((x - 74.5) / 149 + 0.5) * 255 = x * 255 / 149, so 38 draws 65.03,
// 73 draws 124.93, 100 draws 171.14 and 149 draws 255. Mirrors
// `padding_limit_without_value_instance` of remote_independent.rs.
function rangeWindowInstance(uid) {
  const stored = Buffer.alloc(300);
  for (let value = 0; value < 150; value++) stored.writeUInt16LE(value, value * 2);
  const head = monoHead({ uid, photometric: "MONOCHROME2", columns: 10, rows: 15, representation: 0, slope: "1", intercept: "0", center: null, width: null, fn: null });
  // Pixel Padding Range Limit (0028,0121) sits after Pixel Representation
  // (0028,0103) and before the rescale pair, in ascending tag order.
  head.splice(14, 0, shortEl(0x28, 0x121, "US", u16(149)));
  return flatInstance(uid, [...head, longEl(0x7fe0, 0x10, "OW", stored)]);
}

// F-300 AC5 and AC19, PS3.3 C.11.1 and C.11.1.1.1. A 5 by 1 unsigned
// instance storing 0, 2, 3, 5, 7 with a Modality LUT Sequence item, 16-bit
// entries, first mapped 2, data 10, 20, 30, 40, so the modality values are
// 10, 10, 20, 40, 40. Rescale slope 2 and intercept 7 sit beside it and
// are ignored, HLD 18.1. Window 25/30 LINEAR_EXACT, PS3.3 C.11.2.1.3.2:
// 10 <= 25 - 15 takes ymin 0, 20 draws ((20 - 25) / 30 + 0.5) * 255 = 85
// and 40 draws (15 / 30 + 0.5) * 255 = 255. Indexing without subtracting
// the first mapped value gives 10, 30, 40, 40, 40 and draws 0, 170, 255.
function modalityLutInstance(uid) {
  const stored = Buffer.alloc(10);
  [0, 2, 3, 5, 7].forEach((value, at) => stored.writeUInt16LE(value, at * 2));
  const item = (bytes) => {
    const header = Buffer.alloc(8);
    header.writeUInt16LE(0xfffe, 0); header.writeUInt16LE(0xe000, 2); header.writeUInt32LE(bytes.length, 4);
    return Buffer.concat([header, bytes]);
  };
  return flatInstance(uid, [
    ...monoHead({ uid, photometric: "MONOCHROME2", columns: 5, rows: 1, representation: 0, slope: "2", intercept: "7", center: "25", width: "30", fn: "LINEAR_EXACT" }),
    longEl(0x28, 0x3000, "SQ", item(Buffer.concat([usWords(0x3002, [4, 2, 16]), usWords(0x3006, [10, 20, 30, 40])]))),
    longEl(0x7fe0, 0x10, "OW", stored)
  ]);
}

// F-300 AC6, AC9 and AC19, PS3.3 C.11.2.1.1, C.11.2.1.2 and C.11.6. A 6 by 1
// signed instance storing -3, -2, -1, 0, 1, 2, rescale 1 and 0, Window
// 40/400 AND a VOI LUT Sequence item, 8-bit entries, first mapped -2 (the
// SS word 0xFFFE), data 0, 85, 170, 255. The decode module chooses the item
// over the pair, an alternative C.11.2.1.2.2 permits, so it records window
// source 5 and the render session draws the frame through the table. An
// input below the first mapped value takes the first entry and one above the last mapped value takes the last, so the
// modality values -3, -2, -1, 0, 1, 2 map to 0, 0, 85, 170, 255, 255. The
// declared output range is 0 to 2^8 - 1, so round(v * 255 / 255) leaves
// each byte at v, and the presentation stage is IDENTITY for MONOCHROME2,
// PS3.3 C.11.6, so the drawn bytes are those values. The pair beside the
// item through LINEAR, C.11.2.1.2, would draw about 100 to 104 instead.
// Mirrors `voi_lut_instance` of remote_independent.rs.
function voiLutInstance(uid) {
  const stored = Buffer.alloc(12);
  [-3, -2, -1, 0, 1, 2].forEach((value, at) => stored.writeInt16LE(value, at * 2));
  const item = (bytes) => {
    const header = Buffer.alloc(8);
    header.writeUInt16LE(0xfffe, 0); header.writeUInt16LE(0xe000, 2); header.writeUInt32LE(bytes.length, 4);
    return Buffer.concat([header, bytes]);
  };
  return flatInstance(uid, [
    ...monoHead({ uid, photometric: "MONOCHROME2", columns: 6, rows: 1, representation: 1, slope: "1", intercept: "0", center: "40", width: "400", fn: null }),
    longEl(0x28, 0x3010, "SQ", item(Buffer.concat([usWords(0x3002, [4, 0xfffe, 8]), usWords(0x3006, [0, 85, 170, 255])]))),
    longEl(0x7fe0, 0x10, "OW", stored)
  ]);
}

const RANGEWIN = "2.25.202112";
const MODLUT = "2.25.202113";
const VOILUT = "2.25.202114";

const AUTOWIN = "2.25.202101";
const MULTIVAL = "2.25.202102";
const LEXACT = "2.25.202103";
const SIGMOID = "2.25.202104";
const MONO1 = "2.25.202105";
const PALETTE = "2.25.202106";
const MONO2 = "2.25.202107";
const SLOPE2 = "2.25.202108";
const BROKEN_RLE = "2.25.202109";
const SHUTTER_MONO1 = "2.25.202110";
const SHUTTER_PALETTE = "2.25.202111";

function waveformImage(uid) {
  const sop = "1.2.840.10008.5.1.4.1.1.9.1.2";
  const sequence = (group, element, items) => longEl(group, element, "SQ", Buffer.concat(items.map(bytes => {
    const header = Buffer.alloc(8); header.writeUInt16LE(0xfffe); header.writeUInt16LE(0xe000, 2); header.writeUInt32LE(bytes.length, 4);
    return Buffer.concat([header, bytes]);
  })));
  const channels = ["I", "II", "III"].map(label => Buffer.concat([
    shortEl(0x3a, 0x203, "SH", text(label)), shortEl(0x3a, 0x21a, "US", u16(16)),
    shortEl(0x3a, 0x210, "DS", text("0.001")), shortEl(0x3a, 0x212, "DS", text("1")),
    shortEl(0x3a, 0x213, "DS", text("0")), shortEl(0x3a, 0x214, "DS", text("0")),
    sequence(0x3a, 0x211, [shortEl(8, 0x100, "SH", text("mV"))])
  ]));
  // Each lane spans0..1mV (0..1000uV). At lane height h the own baseline
  // is the lane bottom; the .5mV plateau moves500*h/(1000*1.25)=.4h
  // upwards. Its independent expected row is therefore laneTop+.6h.
  const samples = Buffer.alloc(501 * 3 * 2);
  for (let index = 0; index < 501; index++) for (let channel = 0; channel < 3; channel++) {
    samples.writeInt16LE(index === 0 ? 0 : index === 500 ? 1000 : 500, (index * 3 + channel) * 2);
  }
  const count = Buffer.alloc(4); count.writeUInt32LE(501);
  const multiplex = Buffer.concat([
    shortEl(0x3a, 5, "US", u16(3)), shortEl(0x3a, 0x10, "UL", count), shortEl(0x3a, 0x1a, "DS", text("500")),
    shortEl(0x3a, 0x20, "SH", text("AC27 synthetic")), sequence(0x3a, 0x200, channels),
    shortEl(0x5400, 0x1004, "US", u16(16)), shortEl(0x5400, 0x1006, "CS", text("SS")),
    longEl(0x5400, 0x1010, "OW", samples)
  ]);
  const meta = Buffer.concat([longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)), shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)), shortEl(2, 0x12, "UI", text("2.25.202", true))]);
  const length = Buffer.alloc(4); length.writeUInt32LE(meta.length);
  return Buffer.concat([Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", length), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uid, true)), shortEl(8, 0x60, "CS", text("ECG")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)), sequence(0x5400, 0x100, [multiplex])]);
}

// PS3.3 C.7.6.3: interleaved RGB, unsigned8 bits, no window or ICC.
// Four constant quadrant interiors directly specify the rendered colours.
function colourImage(uid) {
  const sop="1.2.840.10008.5.1.4.1.1.7";
  const meta=Buffer.concat([longEl(2,1,"OB",Buffer.from([0,1])),
    shortEl(2,2,"UI",text(sop,true)),shortEl(2,3,"UI",text(uid,true)),
    shortEl(2,0x10,"UI",text("1.2.840.10008.1.2.1",true)),shortEl(2,0x12,"UI",text("2.25.202",true))]);
  const length=Buffer.alloc(4);length.writeUInt32LE(meta.length);
  const bytes=Buffer.alloc(64*64*3),colours=[[255,0,0],[0,255,0],[0,0,255],[128,64,32]];
  for(let y=0;y<64;y++)for(let x=0;x<64;x++){
    const rgb=colours[(y>=32?2:0)+(x>=32?1:0)];
    for(let c=0;c<3;c++)bytes[(y*64+x)*3+c]=rgb[c];
  }
  return Buffer.concat([Buffer.alloc(128),Buffer.from("DICM"),shortEl(2,0,"UL",length),meta,
    shortEl(8,0x16,"UI",text(sop,true)),shortEl(8,0x18,"UI",text(uid,true)),shortEl(8,0x60,"CS",text("OT")),
    shortEl(0x20,0xd,"UI",text(STUDY,true)),shortEl(0x20,0xe,"UI",text(SERIES,true)),
    shortEl(0x28,2,"US",u16(3)),shortEl(0x28,4,"CS",text("RGB")),shortEl(0x28,6,"US",u16(0)),
    shortEl(0x28,0x10,"US",u16(64)),shortEl(0x28,0x11,"US",u16(64)),
    shortEl(0x28,0x100,"US",u16(8)),shortEl(0x28,0x101,"US",u16(8)),shortEl(0x28,0x102,"US",u16(7)),
    shortEl(0x28,0x103,"US",u16(0)),longEl(0x7fe0,0x10,"OB",bytes)]);
}

// Enhanced CT per-frame transformations, PS3.3 C.7.6.16.2.9/.10.
// Both stored frames are identical. Only the resolved frame facts can
// distinguish the images. Top-level rescale 3/0 is a deliberate wrong fallback.
function enhancedImage(uid = C, aspect = false, impulse = false) {
  const sop = "1.2.840.10008.5.1.4.1.1.2.1";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)), shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)),
    shortEl(2, 0x12, "UI", text("2.25.202", true))
  ]);
  const groupLength = Buffer.alloc(4); groupLength.writeUInt32LE(meta.length);
  const item = bytes => {
    const header = Buffer.alloc(8);
    header.writeUInt16LE(0xfffe, 0); header.writeUInt16LE(0xe000, 2);
    header.writeUInt32LE(bytes.length, 4);
    return Buffer.concat([header, bytes]);
  };
  const frame = (slope, intercept, center, spacing) => item(Buffer.concat([
    ...(spacing ? [longEl(0x28, 0x9110, "SQ", item(shortEl(0x28, 0x30, "DS",
      text(String(spacing[0]) + String.fromCharCode(92) + String(spacing[1])))))] : []),
    longEl(0x28, 0x9132, "SQ", item(Buffer.concat([
      shortEl(0x28, 0x1050, "DS", text(String(center))),
      shortEl(0x28, 0x1051, "DS", text("400")),
      shortEl(0x28, 0x1056, "CS", text("LINEAR"))
    ]))),
    longEl(0x28, 0x9145, "SQ", item(Buffer.concat([
      shortEl(0x28, 0x1052, "DS", text(String(intercept))),
      shortEl(0x28, 0x1053, "DS", text(String(slope))),
      shortEl(0x28, 0x1054, "LO", text("HU"))
    ])))
  ]));
  const pixels = Buffer.alloc(2 * 64 * 64 * 2);
  for (let offset = 0; offset < pixels.length; offset += 2) {
    // PS3.3 C.11.1 and C.11.2.1.2 at the first frame's slope/intercept
    // and LINEAR window give display 0 for stored 864, and 160 for 1114.
    pixels.writeUInt16LE(impulse ? (offset / 2 === 32 * 64 + 32 ? 1114 : 864) : 1000, offset);
  }
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", groupLength), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uid, true)),
    shortEl(8, 0x60, "CS", text("CT")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text("MONOCHROME2")),
    shortEl(0x28, 8, "IS", text("2")),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(64)),
    ...(aspect ? [shortEl(0x28, 0x30, "DS", text("9" + String.fromCharCode(92) + "9"))] : []),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1052, "DS", text("0")), shortEl(0x28, 0x1053, "DS", text("3")),
    longEl(0x5200, 0x9230, "SQ", Buffer.concat([frame(1, -1024, 40, aspect ? [2, 1] : null), frame(2, 0, 2000, aspect ? [1, 2] : null)])),
    longEl(0x7fe0, 0x10, "OW", pixels)
  ]);
}

async function freePort() {
  const server = createServer();
  await new Promise((resolve, reject) => { server.once("error", reject); server.listen(0, "127.0.0.1", resolve); });
  const port = server.address().port;
  await new Promise(resolve => server.close(resolve));
  return port;
}

// A test-only relay holds the actual normal renderer asset request. Browser
// routing did not observe worker fetches on this host, so its counter could
// not prove the intended hold. All other bytes pass through unchanged.
async function relay(port, nativePort) {
  let gate = null, heldResolve = null, count = 0;
  const server = http.createServer(async (req, res) => {
    if (gate && req.url === "/lib/ocelli-wasm/ocelli_wasm_bg.wasm") {
      count++; heldResolve(); await gate;
    }
    const request = http.request({ hostname: "127.0.0.1", port: nativePort,
      path: req.url, method: req.method, headers: req.headers }, response => {
      res.writeHead(response.statusCode, response.headers); response.pipe(res);
    });
    request.on("error", () => { res.writeHead(502); res.end(); });
    req.pipe(request);
  });
  await new Promise((resolve, reject) => { server.once("error", reject); server.listen(port, "127.0.0.1", resolve); });
  return {
    hold() {
      let release;
      gate = new Promise(resolve => { release = resolve; });
      const held = new Promise(resolve => { heldResolve = resolve; });
      return { held, release() { release(); gate = null; }, count: () => count };
    },
    close: () => new Promise(resolve => server.close(resolve))
  };
}

async function state(page, expected) {
  try {
    await page.waitForFunction(value => document.querySelector("#remote-state")?.textContent === value, expected);
  } catch (error) {
    console.error("synthetic controller state", await page.evaluate(() => ({
      state: document.querySelector("#remote-state")?.textContent,
      busy: remoteDisplayBusy, owner: remoteOwner ? { frame: remoteOwner.frame,
        decodeGeneration: remoteOwner.decodeGeneration, renderGeneration: remoteOwner.renderGeneration,
        intent: remoteOwner.intent, done: remoteOwner.done } : null,
      pairs: [...remotePairs.values()].map(p => ({ dead: p.dead, pending: [...p.pending.values()].map(e => e.kind) }))
    })));
    throw error;
  }
}

async function localState(page) {
  return page.evaluate(() => {
    const vp = activeViewport();
    return { seriesKey: vp.seriesKey, viewIndex: vp.viewIndex, scale: vp.scale,
      panX: vp.panX, panY: vp.panY, rotation: vp.rotation, flipH: vp.flipH, flipV: vp.flipV,
      zoomMode: vp.zoomMode, invert: vp.invert, activePreset: vp.activePreset, windowIndex: vp.windowIndex,
      overrideWindow: vp.overrideWindow, shownWindow: vp.shownWindow,
      painted: fileSerial(vp.paintedImage.file), notes: JSON.stringify([...notes]),
      keys: keyImages.size, documents: sessionDocuments.size };
  });
}

async function pixels(page) {
  return page.evaluate(() => {
    const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
    // Test-only canvas observation. Production pixels stay in the worker.
    const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
    const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
    const side = Math.min(canvas.width, canvas.height);
    const left = (canvas.width - side) / 2, top = (canvas.height - side) / 2;
    const values = [[.25, .25], [.75, .25], [.25, .75], [.75, .75]].map(([x, y]) =>
      [...ctx.getImageData(Math.floor(left + side * x), Math.floor(top + side * y), 1, 1).data]);
    return { width: canvas.width, height: canvas.height, values };
  });
}

// Physical bounds derive only from the literal64x64 PixelSpacing(2,1)
// fixture and requested input actions, never from the desired/native camera.
async function cameraBounds(page, {quarter, fitQuarter = false, zoom = 1}) {
  await page.waitForFunction(({quarter, fitQuarter, zoom}) => {
    const owner = remoteOwner, canvas = owner && remotePairs.get(owner.spawn)?.canvas;
    if (!canvas || owner.publishedFrame !== 0 || owner.frameFailed || owner.vp.dom.remoteWrap.hidden
      || owner.vp.dom.remoteWrap.firstElementChild !== canvas) return false;
    const w = canvas.width, h = canvas.height;
    const scale = Math.min(w / (fitQuarter ? 128 : 64), h / (fitQuarter ? 64 : 128)) * zoom;
    const drawW = (quarter ? 128 : 64) * scale, drawH = (quarter ? 64 : 128) * scale;
    const left = (w - drawW) / 2, top = (h - drawH) / 2;
    const scratch = document.createElement("canvas"); scratch.width = w; scratch.height = h;
    const ctx = scratch.getContext("2d"); ctx.drawImage(canvas, 0, 0);
    const sample = (x, y) => Array.from(ctx.getImageData(Math.floor(x), Math.floor(y), 1, 1).data);
    const inside = [sample(Math.max(2, left + drawW * .025), h / 2), sample(w / 2, Math.max(2, top + drawH * .025))];
    const outside = left > 4 ? sample(left / 2, h / 2) : sample(w / 2, top / 2);
    return inside.every(p => p[0] === 87 && p[1] === 87 && p[2] === 87 && p[3] === 255)
      && outside.every((v, i) => v === (i === 3 ? 255 : 0));
  }, {quarter, fitQuarter, zoom});
}
async function cameraQuadrants(page, values) {
  await page.waitForFunction(values => {
    const owner = remoteOwner, canvas = owner && remotePairs.get(owner.spawn)?.canvas;
    if (!canvas || owner.publishedFrame !== 0 || owner.frameFailed || owner.vp.dom.remoteWrap.hidden
      || owner.vp.dom.remoteWrap.firstElementChild !== canvas) return false;
    const scratch = document.createElement("canvas"); scratch.width = canvas.width; scratch.height = canvas.height;
    const ctx = scratch.getContext("2d"); ctx.drawImage(canvas, 0, 0);
    return [[.25,.25],[.75,.25],[.25,.75],[.75,.75]].every(([x,y], i) => {
      const p = ctx.getImageData(Math.floor(x * canvas.width), Math.floor(y * canvas.height), 1, 1).data;
      return p[0] === values[i] && p[1] === values[i] && p[2] === values[i] && p[3] === 255;
    });
  }, values);
  assert.deepEqual((await pixels(page)).values, values.map(v => [v,v,v,255]));
}

async function pointerPixels(page, points) {
  await page.waitForFunction(points => {
    const owner = remoteOwner, canvas = owner && remotePairs.get(owner.spawn)?.canvas;
    if (!canvas || owner.publishedFrame !== 0 || owner.frameFailed || owner.vp.dom.remoteWrap.hidden
      || owner.vp.dom.remoteWrap.firstElementChild !== canvas) return false;
    const scratch = document.createElement("canvas"); scratch.width = canvas.width; scratch.height = canvas.height;
    const ctx = scratch.getContext("2d"); ctx.drawImage(canvas, 0, 0);
    return points.every(([x,y,grey]) => {
      const p = ctx.getImageData(Math.floor(x), Math.floor(y), 1, 1).data;
      return p[0] === grey && p[1] === grey && p[2] === grey && p[3] === 255;
    });
  }, points);
}

async function waitUniformPixels(page,grey) {
  await page.waitForFunction(expected => {
    const canvas=activeViewport().dom.remoteWrap.querySelector("canvas");
    const copy=document.createElement("canvas");copy.width=canvas.width;copy.height=canvas.height;
    const ctx=copy.getContext("2d");ctx.drawImage(canvas,0,0);
    const v=ctx.getImageData(Math.floor(canvas.width/2),Math.floor(canvas.height/2),1,1).data;
    return v[0]===expected&&v[1]===expected&&v[2]===expected&&v[3]===255;
  },grey);
  assert.deepEqual((await pixels(page)).values,Array.from({length:4},()=>[grey,grey,grey,255]));
}

async function handbackImagePixels(page, uid, start, bands = null) {
  const observed = await page.waitForFunction(({uid, start, bands, study, series}) => {
    const owner = remoteOwner, held = window.__f265Handback, pair = owner && remotePairs.get(owner.spawn);
    if (!owner || !held || !pair || pair.dead || remoteDisplayBusy || pair !== held.pair || pair.canvas !== held.canvas || pair.decode !== held.decode || pair.render !== held.render
      || owner.spawn !== held.spawn || owner.identity.instanceUid !== uid || owner.identity.studyUid !== study || owner.identity.seriesUid !== series || owner.sourceKind !== 0 || owner.cancelled || owner.frameFailed
      || owner.vp !== activeViewport() || owner.vp.loadToken !== owner.loadToken || !owner.done || !owner.vp.remoteDisplayed
      || owner.publishedFacts?.kind !== 0 || owner.publishedFacts?.columns !== 64 || owner.publishedFacts?.rows !== 64
      || owner.publishedFrame !== 0 || owner.frame !== 0 || owner.intent !== pair.renderIntent
      || owner.renderGeneration !== pair.renderGeneration || owner.decodeGeneration !== pair.decodeGeneration
      || owner.vp.dom.remoteWrap.hidden || owner.vp.dom.remoteWrap.firstElementChild !== pair.canvas) return false;
    const posts = window.__f265HandbackPosts.slice(start), replies = window.__f265HandbackReplies;
    const stage = posts.findLast(p => p.worker === pair.decode && p.kind === "stage" && p.instance === uid && p.study === study && p.series === series);
    const staged = stage && replies.find(r => r.worker === pair.decode && r.id === stage.id && r.kind === "status" && r.ok === true
      && r.staged === true && r.sourceKind === 0 && r.generation === owner.decodeGeneration);
    const renderStage = posts.findLast(p => p.worker === pair.render && p.kind === "stage" && p.sourceKind === 0 && p.decode === owner.decodeGeneration);
    const renderStaged = renderStage && replies.find(r => r.worker === pair.render && r.kind === "status" && r.id === renderStage.id
      && r.ok === true && r.bound === true && r.staged === true && r.generation === owner.renderGeneration);
    const show = posts.findLast(p => p.worker === pair.render && p.kind === "show" && p.id === owner.showId && p.generation === owner.renderGeneration && p.frame === 0);
    const decode = posts.findLast(p => p.worker === pair.decode && p.kind === "decode" && p.instance === uid && p.study === study && p.series === series && p.generation === owner.decodeGeneration && p.frame === 0);
    const facts = replies.find(r => r.worker === pair.render && r.kind === "facts" && r.id === owner.showId && r.frame === 0
      && r.generation === owner.renderGeneration && r.intent === owner.intent && r.via === "decode");
    const settle = posts.findLast(p => p.worker === pair.render && p.kind === "settle" && p.frame === 0 && p.intent === owner.intent);
    const settled = settle && replies.find(r => r.worker === pair.render && r.kind === "status" && r.id === settle.id && r.ok === true
      && r.published === 0 && r.generation === owner.renderGeneration && r.intent === owner.intent);
    if (!stage || !staged || !renderStaged || !show || !decode || decode.id !== 2 * owner.intent + 1 || !facts || !settled) return false;
    const canvas = pair.canvas, width = canvas.width, height = canvas.height;
    if (!(width > 0 && height > 0) || (bands && (width !== bands.width || height !== bands.height))) return false;
    // Literal64x64 unit-spacing source at Fit, no prior rotation/flip/pan.
    const scale = Math.min(width / 64, height / 64), side = 64 * scale;
    const left = (width - side) / 2, top = (height - side) / 2;
    const scratch = document.createElement("canvas"); scratch.width = width; scratch.height = height;
    const context = scratch.getContext("2d"); context.drawImage(canvas, 0, 0);
    const quad = [[.25,.25],[.75,.25],[.25,.75],[.75,.75]].map(([x,y]) =>
      Array.from(context.getImageData(Math.floor(left + side*x), Math.floor(top + side*y), 1, 1).data));
    if (!quad.every((pixel,i) => pixel.every((value,c) => value === (c === 3 ? 255 : [0,64,128,255][i])))) return false;
    const oldBands = bands ? bands.rows.map(y => Array.from(context.getImageData(bands.column, y-2, 1, 5).data)) : [];
    if (!oldBands.every(strip => strip.every((value,i) => value === (i%4 === 3 ? 255 : 0)))) return false;
    return {uid,spawn:owner.spawn,showId:owner.showId,decodeGeneration:owner.decodeGeneration,renderGeneration:owner.renderGeneration,
      intent:owner.intent,width,height,quad,left,top,side,oldBands,via:facts.via,decodeId:decode.id,settleId:settle.id};
  }, {uid,start,bands,study:STUDY,series:SERIES});
  try { return await observed.jsonValue(); } finally { await observed.dispose(); }
}

async function handbackWaveformPixels(page, uid, start, bands) {
  const observed = await page.waitForFunction(({uid,start,bands,study,series}) => {
    const owner = remoteOwner, held = window.__f265Handback, pair = owner && remotePairs.get(owner.spawn);
    if (!owner || !held || !pair || pair.dead || remoteDisplayBusy || pair !== held.pair || pair.canvas !== held.canvas || pair.decode !== held.decode || pair.render !== held.render
      || owner.spawn !== held.spawn || owner.identity.instanceUid !== uid || owner.identity.studyUid !== study || owner.identity.seriesUid !== series || owner.sourceKind !== 1 || owner.cancelled || owner.frameFailed
      || owner.vp !== activeViewport() || owner.vp.loadToken !== owner.loadToken || !owner.done || !owner.vp.remoteDisplayed || !owner.waveformPublished
      || owner.publishedFrame !== 0 || owner.frame !== 0 || owner.intent !== pair.renderIntent
      || owner.renderGeneration !== pair.renderGeneration || owner.decodeGeneration !== pair.decodeGeneration
      || owner.vp.dom.remoteWrap.hidden || owner.vp.dom.remoteWrap.firstElementChild !== pair.canvas
      || !owner.waveform || owner.waveform.geometryPending || pair.raf || pair.batch
      || [...pair.pending.values()].some(entry=>entry.owner===owner&&["show","frame","ecg-view","resize"].includes(entry.kind))) return false;
    const posts = window.__f265HandbackPosts.slice(start), replies = window.__f265HandbackReplies;
    const stage = posts.findLast(p => p.worker === pair.decode && p.kind === "stage" && p.instance === uid && p.study === study && p.series === series);
    const staged = stage && replies.find(r => r.worker === pair.decode && r.id === stage.id && r.kind === "status" && r.ok === true
      && r.staged === true && r.sourceKind === 1 && r.generation === owner.decodeGeneration);
    const renderStage = posts.findLast(p => p.worker === pair.render && p.kind === "stage" && p.sourceKind === 1 && p.decode === owner.decodeGeneration);
    const renderStaged = renderStage && replies.find(r => r.worker === pair.render && r.kind === "status" && r.id === renderStage.id
      && r.ok === true && r.bound === true && r.staged === true && r.generation === owner.renderGeneration);
    const decodes = posts.filter(p => p.worker === pair.decode && p.kind === "decode" && p.instance === uid && p.study === study && p.series === series
      && p.generation === owner.decodeGeneration && p.frame === 0 && p.id === 2 * owner.intent + 1);
    const ready = replies.findLast(r => r.worker === pair.render && r.kind === "waveform" && r.id === owner.showId && r.frame === 0
      && r.generation === owner.renderGeneration && r.decodeGeneration === owner.decodeGeneration && r.intent === owner.intent);
    const draw = posts.findLast(p => p.worker === pair.render && p.kind === "ecg-view" && p.generation === owner.renderGeneration && p.intent === owner.intent && p.frame === 0);
    const drawn = draw && replies.find(r => r.worker === pair.render && r.kind === "ecg-view" && r.id === draw.id && r.ok === true && r.drawn === true
      && r.generation === owner.renderGeneration && r.intent === owner.intent && r.frame === 0);
    const canvas = pair.canvas, waveform = owner.waveform, view = waveform?.view;
    if (!stage || !staged || !renderStaged || decodes.length !== 1 || !ready || !drawn || !waveform || !view || owner.facts !== null || owner.publishedFacts !== null
      || canvas.width !== bands.width || canvas.height !== bands.height || waveform.deviceWidth !== canvas.width || waveform.deviceHeight !== canvas.height
      || ready.deviceWidth !== canvas.width || ready.deviceHeight !== canvas.height
      || view.timeStart !== 0 || view.timeSpan !== 1.002 || view.amplitudeScale !== 1 || view.amplitudeOffset !== 0
      || view.showGrid !== true || view.lineWidth !== 1 || view.visible.length !== 3 || !view.visible.every(v=>v===true)) return false;
    const scratch = document.createElement("canvas"); scratch.width = canvas.width; scratch.height = canvas.height;
    const context = scratch.getContext("2d"); context.drawImage(canvas, 0, 0);
    const strips = bands.rows.map(y => Array.from(context.getImageData(bands.column,y-2,1,5).data));
    // Accepted trace discriminator: white/AA over red has equal positiveG/B
    // and R>=G. Red grids/brown baselines/yellow labels have zero blue.
    const traces = strips.map(strip => {
      for (let i=0;i<strip.length;i+=4) if (strip[i+1]>0 && strip[i+1]===strip[i+2] && strip[i]>=strip[i+1] && strip[i+3]===255) return true;
      return false;
    });
    if (!traces.every(Boolean)) return false;
    return {uid,spawn:owner.spawn,showId:owner.showId,decodeGeneration:owner.decodeGeneration,renderGeneration:owner.renderGeneration,intent:owner.intent,
      width:canvas.width,height:canvas.height,column:bands.column,rows:bands.rows,traces,strips,metadata:ready.metadata,readyKeys:ready.keys,
      view:ready.view,drawId:draw.id,decodeId:decodes[0].id,forbidden:posts.filter(p=>p.worker===pair.render&&(p.kind==="commands"||p.kind==="settle")).map(p=>p.kind)};
  }, {uid,start,bands,study:STUDY,series:SERIES});
  try { return await observed.jsonValue(); } finally { await observed.dispose(); }
}

async function fallbackImpulse(page) {
  await page.click("#remote-local");
  await state(page, IDLE);
  await page.locator("#remote-list button", { hasText: FILTER_IMPULSE }).click();
  await state(page, FETCHED);
  await page.click("#remote-display");
  await state(page, SHOWN);
  await page.waitForFunction(uid => remoteOwner?.identity.instanceUid === uid &&
    remoteOwner.publishedFrame === 0 && remoteOwner.paintedFilter === 0, FILTER_IMPULSE);
  const read = async (code) => {
    await page.waitForFunction(code => remoteOwner?.publishedFrame === 0 && remoteOwner.paintedFilter === code, code);
    return page.evaluate(() => {
      const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
      if (!canvas?.checkVisibility()) throw new Error("the remote fallback canvas is hidden");
      const copy = document.createElement("canvas");
      copy.width = canvas.width;
      copy.height = canvas.height;
      const ctx = copy.getContext("2d");
      ctx.drawImage(canvas, 0, 0);
      const scale = Math.min(copy.width, copy.height) / 64;
      const left = (copy.width - 64 * scale) / 2;
      const top = (copy.height - 64 * scale) / 2;
      return [32.5, 33.5].map(x => [...ctx.getImageData(
        Math.floor(left + x * scale), Math.floor(top + 32.5 * scale), 1, 1,
      ).data]);
    });
  };
  const grey = row => row.map(v => [v, v, v, 255]);
  assert.deepEqual(await read(0), grey([160, 0]));
  // Centre and right neighbour. Median removes the impulse, Gaussian
  // contributes 4/16 and 2/16; the unsharp and Sobel controls distinguish
  // clipping and signed neighbour handling. Strength blends the old view.
  for (const [kind, full, half] of [
    [1, [0, 0], [80, 0]], [2, [40, 20], [100, 10]],
    [3, [255, 0], [208, 0]], [4, [0, 80], [80, 40]],
  ]) {
    await chooseFilterControl(page, "image-filter", kind);
    assert.deepEqual(await read(kind * 256 + 100), grey(full));
    await chooseFilterControl(page, "filter-strength", 50);
    assert.deepEqual(await read(kind * 256 + 50), grey(half));
    await chooseFilterControl(page, "image-filter", 0);
    assert.deepEqual(await read(0), grey([160, 0]));
  }
}

async function remoteWindowFrames(multiframeContext, origin, receipt, filterBinary) {
  await multiframeContext.addInitScript(() => {
    window.__f202DecodeFrames = [];
    const OriginalWorker = window.Worker;
    window.Worker = class extends OriginalWorker {
      constructor(url, options) {
        super(url, options);
        this.__f202Decode = new URL(String(url), location.href).pathname === "/decode-worker.js";
      }
      postMessage(...args) {
        const message = args[0];
        if (this.__f202Decode && message?.kind === "decode") window.__f202DecodeFrames.push(message.frame);
        return Reflect.apply(OriginalWorker.prototype.postMessage, this, args);
      }
    };
  });
  const multi = await newRemoteObservationPage(multiframeContext); multi.setDefaultTimeout(30000);
  receipt?.listen(multi);
  const multiErrors = []; multi.on("pageerror", error => multiErrors.push(error.message));
  await multi.goto(origin); await multi.click("#source-synthetic");
  await multi.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
  if (filterBinary) {
    await chooseFilterControl(multi, "image-filter", 2);
    await multi.waitForFunction(() => activeViewport().grey?.filterCode === 612);
  }
  await multi.click("#source-dicomweb");
  await multi.locator("#remote-list button", { hasText: STUDY }).click();
  await multi.locator("#remote-list button", { hasText: SERIES }).click();
  await multi.locator("#remote-list button", { hasText: C }).click(); await state(multi, FETCHED);
  if (receipt) await receipt.reachDisplay(multi);
  await multi.click("#remote-display");
  if (filterBinary) {
    await multi.waitForFunction(() => remoteOwner?.publishedFrame === 0);
    const frames = [(await pixels(multi)).values];
    assert.equal(await multi.inputValue("#image-filter"), "0");
    const recordFilters = await observeFilter(multi, origin, "dicomweb", filterBinary);
    const capture = async (frame, code) => {
      await multi.waitForFunction(([frame, code]) => remoteOwner.publishedFrame === frame &&
        remoteOwner.paintedFilter === code, [frame, code]);
      frames.push((await pixels(multi)).values);
    };
    await chooseFilterControl(multi, "image-filter", 4, true);
    await capture(0, 1124);
    await chooseFilterControl(multi, "filter-strength", 50);
    await capture(0, 1074);
    assert.deepEqual(await multi.evaluate(() => window.__f202DecodeFrames), [0]);
    await multi.locator("#scrub").press("End");
    await capture(1, 1074);
    await multi.locator("#scrub").blur();
    await multi.keyboard.press("ArrowLeft");
    await capture(0, 1074);
    await chooseFilterControl(multi, "image-filter", 0);
    await capture(0, 0);
    assert.deepEqual(await multi.evaluate(() => window.__f202DecodeFrames), [0,1]);
    await fallbackImpulse(multi);
    await multi.click("#remote-local");
    await state(multi, IDLE);
    await multi.waitForFunction(() => activeViewport().grey?.filterCode === 612 && !activeViewport().mainBusy);
    assert.equal(await multi.inputValue("#image-filter"), "2");
    assert.deepEqual(multiErrors, []);
    await recordFilters(frames);
    return;
  }
  // C.11.2 LINEAR: ((x-(c-0.5))/399+0.5)*255.
  // Stored1000 -> -24 at c40: 86.917... ->87. Frame1 ->2000
  // at c2000:127.819... ->128. Reusing frame1's window on resident0
  // would paint black, so the final87 also challenges cache-hit facts.
  const frames = [];
  const gestures = {};
  for (const [frame, center, grey] of [[0, 40, 87], [1, 2000, 128], [0, 40, 87]]) {
    if (frames.length === 1) {
      if (receipt) await receipt.reach(multi);
      await multi.locator("#scrub").focus();
      if (receipt) gestures.endFocused = await multi.locator("#scrub").evaluate(node => node === document.activeElement);
      await multi.locator("#scrub").press("End");
    } else if (frames.length === 2) {
      await multi.locator("#scrub").blur();
      if (receipt) gestures.returnReleased = await multi.locator("#scrub").evaluate(node => node !== document.activeElement);
      await multi.keyboard.press("ArrowLeft");
    }
    await multi.waitForFunction(({frame, center}) => remoteOwner?.remoteWindow?.center === center
      && remoteOwner.remoteWindow.width === 400 && remoteOwner.remoteWindow.fn === "linear"
      && remoteOwner.publishedFrame === frame && remoteOwner.publishedFacts?.parseCount === 1,
    {frame, center});
    const owned = await multi.evaluate(() => ({ frame: remoteOwner.publishedFrame,
      frames: remoteOwner.frames, window: remoteOwner.remoteWindow,
      parseCount: remoteOwner.publishedFacts.parseCount, counter: document.querySelector("#counter").textContent,
      decodes: [...window.__f202DecodeFrames] }));
    assert.equal(owned.frames, 2); assert.equal(owned.parseCount, 1);
    assert.equal(owned.counter, `${frame + 1} / 2 remote`);
    assert.deepEqual(owned.decodes, frames.length === 0 ? [0] : [0, 1], "resident revisit must not decode again");
    const observed = await pixels(multi);
    assert.deepEqual(observed.values, Array.from({length: 4}, () => [grey, grey, grey, 255]),
      "per-frame modality and VOI must reach the actual remote canvas");
    const physical = { ...owned, ...observed };
    frames.push(physical);
    if (receipt) await receipt.observe(multi, physical);
  }
  return { multi, multiErrors, frames, gestures };
}

async function main() {
  const binary = process.env.F202_VIEWER_BINARY;
  if (!binary) throw new Error("F202_VIEWER_BINARY must name the separately built normal viewer");
  const maskRun = process.env.OCELLI_WORKFLOW_REMOTE_MASK_RUN;
  if (maskRun) assert.equal(binary, process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY);
  const masks = maskRun && await import("./remote-mask-case-receipts.mjs");
  const runId = process.env.OCELLI_WORKFLOW_REMOTE_WINDOW_RUN;
  const pilot = process.env.OCELLI_WORKFLOW_REMOTE_WINDOW_PILOT === "1";
  if (runId) assert.equal(binary, process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY);
  if (pilot) assert(runId, "the focused window policy requires an exact named product binding");
  const named = runId && await import("./remote-window-case-receipts.mjs");
  const port = await freePort(), origin = `http://127.0.0.1:${port}`;
  // The armed page origin is allocated before the upstream, whose CORS
  // answers both relay origins.
  const armedRelayPort = await freePort(), armedOrigin = `http://127.0.0.1:${armedRelayPort}`;
  const upstream = await startSyntheticDicomweb({ origin, origins: [origin, armedOrigin], study: STUDY, series: SERIES,
    instances: [{ uid: A, part10: image(A, true) }, { uid: B, part10: image(B, false) }, { uid: C, part10: enhancedImage() }, { uid: D, part10: enhancedImage(D, true) }, { uid: FILTER_IMPULSE, part10: enhancedImage(FILTER_IMPULSE, false, true) }, { uid: E, part10: colourImage(E) }, { uid: WF, part10: waveformImage(WF) },
      { uid: AUTOWIN, part10: autoWindowInstance(AUTOWIN) }, { uid: MULTIVAL, part10: multiValuedWindowInstance(MULTIVAL) },
      { uid: LEXACT, part10: linearExactInstance(LEXACT) }, { uid: SIGMOID, part10: sigmoidInstance(SIGMOID) },
      { uid: MONO1, part10: windowedMonoInstance(MONO1, "MONOCHROME1") }, { uid: PALETTE, part10: paletteInstance(PALETTE) },
      { uid: MONO2, part10: windowedMonoInstance(MONO2, "MONOCHROME2") }, { uid: SLOPE2, part10: slopeTwoInstance(SLOPE2) },
      { uid: BROKEN_RLE, part10: brokenRleInstance(BROKEN_RLE) },
      { uid: SHUTTER_MONO1, part10: windowedMonoInstance(SHUTTER_MONO1, "MONOCHROME1", rectangularShutter(2, 4, 1, 1)) },
      { uid: SHUTTER_PALETTE, part10: paletteInstance(SHUTTER_PALETTE, rectangularShutter(1, 1, 2, 2)) },
      { uid: RANGEWIN, part10: rangeWindowInstance(RANGEWIN) }, { uid: MODLUT, part10: modalityLutInstance(MODLUT) },
      { uid: VOILUT, part10: voiLutInstance(VOILUT) }] });
  const nativePort = await freePort();
  let viewer, browser, proxy;
  const observations = [];
  try {
    viewer = await startViewer(binary, { OCELLI_PORT: String(nativePort),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url, OCELLI_VIEWER_WADO_URI_URL: upstream.url + "/wado" });
    proxy = await relay(port, nativePort);
    const receipt = named && await named.createRemoteWindowReceipt({ runId, binary, viewerUrl: origin, pilot,
      assets: JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) });
    const maskReceipt = masks && await masks.createRemoteMaskObserver({ runId: maskRun, invocation: "remote-display/default",
      viewerUrl: origin, binary, assets: JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) });
    const { chromium } = await loadPlaywright(); browser = await chromium.launch();
    if (pilot) {
      const context = await browser.newContext({ viewport: { width: 1100, height: 800 } });
      try {
        const { multiErrors, gestures } = await remoteWindowFrames(context, origin, receipt);
        assert.deepEqual(multiErrors, []);
        await receipt.finish(gestures, upstream.requests);
        return;
      } finally { await context.close(); }
    }
    let windowGestures;
    const page = await newRemoteObservationPage(browser, { viewport: { width: 1100, height: 800 } });
    page.setDefaultTimeout(30000);
    const errors = []; page.on("pageerror", error => { errors.push(error.message); console.error("page error", error.message); });
    page.on("worker", worker => worker.on("close", () => console.error("worker closed", new URL(worker.url()).pathname)));
    await page.goto(origin); await page.click("#source-synthetic");
    await page.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
    await viewerAction(page.locator("#rotate"), "click"); await viewerAction(page.locator("#flip-h"), "click"); await viewerAction(page.locator("#flip-v"), "click");
    const before = await localState(page);
    assert.equal(before.rotation, 90); assert.equal(before.flipH, true); assert.equal(before.flipV, true);
    if (receipt) await receipt.captureLocalBefore(page);
    await page.click("#source-dicomweb");
    await page.locator("#remote-list button", { hasText: STUDY }).click();
    await page.locator("#remote-list button", { hasText: SERIES }).click();
    let spawn;
    for (const [uid, expected] of [[A, [255, 191, 127, 0]], [B, [0, 64, 128, 255]]]) {
      await page.locator("#remote-list button", { hasText: uid }).click(); await state(page, FETCHED);
      assert.deepEqual(await localState(page), before, "fetch changed the local model");
      await page.click("#remote-display"); await state(page, SHOWN);
      const observed = await pixels(page);
      assert.deepEqual(observed.values, expected.map(v => [v, v, v, 255]), "normal worker quadrant pixels");
      if (uid === A) {
        const editor = page.locator("#seg-editor");
        await viewerAction(editor.locator("summary"), "click");
        assert.equal(await editor.locator("#seg-edit-tool").isEnabled(), false);
        assert.equal(await editor.locator("#seg-editor-limit").textContent(),
          "Segmentation editing is unavailable on DICOMweb frames.");
        await viewerAction(editor.locator("summary"), "click");
      }
      const ownership = await page.evaluate(() => ({ spawn: remoteOwner.spawn, decoder: remoteOwner.decodeGeneration,
        renderer: remoteOwner.renderGeneration,
        hiddenCorners: ["tl", "tr", "bl"].every(k => activeViewport().dom.corners[k].hidden),
        notice: { hidden: activeViewport().dom.corners.br.hidden, text: activeViewport().dom.corners.br.textContent } }));
      // No local label is left over a remote frame. The bottom-right corner
      // carries only the remote display's own presentation notice. F-247's
      // remote half now applies the drawn frame's presentation mask, and
      // these quadrant instances carry no overlay and no shutter, so the
      // corner is the empty notice where it used to name the unapplied
      // mask.
      assert.equal(ownership.hiddenCorners, true);
      assert.deepEqual(ownership.notice, { hidden: false, text: "" });
      if (spawn !== undefined) assert.equal(ownership.spawn, spawn, "Show local should preserve the cohort");
      spawn = ownership.spawn;
      assert.deepEqual(await localState(page), before, "Display changed committed local state");
      if (uid === A && receipt) await receipt.reachShowLocal(page, observed);
      await page.click("#remote-local"); await state(page, "The DICOMweb panel is idle.");
      assert.equal(await page.evaluate(() => activeViewport().remoteDisplayed), false);
      if (uid === A && receipt) await receipt.captureLocalAfter(page);
      if (uid === A) assert.equal(await page.locator("#seg-edit-tool").isEnabled(), true);
      assert.deepEqual(await localState(page), before, "Show local changed committed local state");
      observations.push({ uid, ...observed, ...ownership });
    }
    assert.deepEqual(errors, []);

    // Hold this exact renderer WASM request on a fresh page. Decoder A has
    // acquired ownership before cancellation, while renderer A is awaiting
    // instantiation. B acquires a newer decoder before A's renderer replies.
    const race = await newRemoteObservationPage(browser, { viewport: { width: 1100, height: 800 } });
    race.setDefaultTimeout(30000);
    const raceErrors = []; race.on("pageerror", error => raceErrors.push(error.message));
    await race.goto(origin); await race.click("#source-synthetic");
    await race.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
    await race.click("#source-dicomweb");
    await race.locator("#remote-list button", { hasText: STUDY }).click();
    await race.locator("#remote-list button", { hasText: SERIES }).click();
    const wasmHold = proxy.hold();
    try {
      await race.locator("#remote-list button", { hasText: A }).click(); await state(race, FETCHED);
      await race.click("#remote-display");
      let holdTimer;
      try {
        await Promise.race([wasmHold.held, new Promise((_, reject) => { holdTimer = setTimeout(() => reject(new Error("exact render WASM request was not held")), 30000); })]);
      } catch (error) {
        console.error("race state", await race.evaluate(() => ({ status: document.querySelector("#remote-state").textContent,
          owner: remoteOwner ? { decode: remoteOwner.decodeGeneration, render: remoteOwner.renderGeneration } : null })));
        throw error;
      } finally { clearTimeout(holdTimer); }
      assert.equal(wasmHold.count(), 1);
      const firstGeneration = await race.evaluate(() => remoteOwner.decodeGeneration);
      assert.equal(firstGeneration, 1);
      await race.click("#remote-local"); await state(race, "The DICOMweb panel is idle.");
      await race.locator("#remote-list button", { hasText: B }).click(); await state(race, FETCHED);
      await race.click("#remote-display");
      await race.waitForFunction(() => remoteOwner?.decodeGeneration === 2);
      wasmHold.release(); await state(race, SHOWN);
      const observed = await pixels(race);
      assert.deepEqual(observed.values, [0, 64, 128, 255].map(v => [v, v, v, 255]), "cancelled A cleanup freed or painted over B");
      const owned = await race.evaluate(() => ({ decoder: remoteOwner.decodeGeneration, renderer: remoteOwner.renderGeneration }));
      assert.deepEqual(owned, { decoder: 2, renderer: 2 });
      assert.deepEqual(raceErrors, []);
      observations.push({ case: "cancelled-render-stage-versus-new-decode", heldCount: wasmHold.count(), ...observed, ...owned });
    } finally { wasmHold.release(); await race.close(); }
    // A fresh context proves a single parse and cold decodes 0,1 followed by
    // a resident 0 revisit. Observe page-to-worker traffic without replacing
    // messages, callbacks or transfer lists. Pixels are read only from the
    // real transferred canvas through the existing scratch observation.
    const multiframeContext = await browser.newContext({ viewport: { width: 1100, height: 800 } });
    try {
      const { multi, multiErrors, frames, gestures } = await remoteWindowFrames(multiframeContext, origin, receipt);
      windowGestures = gestures;
      // Test-only one-shot native command mutation. LINEAR width0.5 is
      // invalid (minimum1). The normal native command transaction must refuse
      // the whole presentation batch. No worker reply or pixel is injected.
      await multi.evaluate(() => {
        const owner = remoteOwner, original = owner.core;
        window.__f202PresentationMutation = { count: 0, restore: () => { owner.core = original; } };
        owner.core = { ...original, packCommands(...args) {
          const [viewport, commands] = args;
          if (owner.frame === 1 && window.__f202PresentationMutation.count === 0
            && commands.some(command => command.kind === "SetWindow")) {
            window.__f202PresentationMutation.count++;
            const invalid = commands.map(command => command.kind === "SetWindow"
              ? { ...command, width: 0.5, function: "linear" } : command);
            return Reflect.apply(original.packCommands, original, [viewport, invalid]);
          }
          return Reflect.apply(original.packCommands, original, args);
        } };
      });
      try {
        await multi.locator("#scrub").focus(); await multi.locator("#scrub").press("End");
        await state(multi, "The remote presentation could not be applied.");
        await multi.waitForFunction(() => {
          const owner = remoteOwner, pair = remotePairs.get(owner?.spawn);
          return owner?.frameFailed && pair && !pair.raf && !pair.showBusy && pair.pending.size === 0;
        });
        const refused = await multi.evaluate(() => ({ published: remoteOwner.publishedFrame,
          frame: remoteOwner.frame, window: remoteOwner.remoteWindow,
          counter: document.querySelector("#counter").textContent,
          status: document.querySelector("#remote-state").textContent,
          decodes: [...window.__f202DecodeFrames], mutations: window.__f202PresentationMutation.count }));
        assert.equal(refused.mutations, 1);
        assert.equal(refused.frame, 1); assert.equal(refused.published, 0);
        assert.deepEqual(refused.window, {center: 2000, width: 400, fn: "linear"}, "logical window commits at send despite refusal");
        assert.equal(refused.counter, "1 / 2 remote");
        assert.equal(refused.status, "The remote presentation could not be applied.");
        assert.deepEqual(refused.decodes, [0, 1]);
        const retained = await pixels(multi);
        assert.deepEqual(retained.values, Array.from({length: 4}, () => [87, 87, 87, 255]),
          "refused presentation must retain the last published canvas, never settle frame1 under window40");
        observations.push({case: "native-invalid-LINEAR-width-0.5-retains-publication", ...refused, ...retained});
      } finally {
        await multi.evaluate(() => window.__f202PresentationMutation.restore());
      }
      // Same-target ArrowRight clamps to1. The failed selection is retryable,
      // and both frames remain resident throughout refusal and valid retry.
      await multi.locator("#scrub").blur(); await multi.keyboard.press("ArrowRight");
      for (const [frame, center, grey] of [[1, 2000, 128], [0, 40, 87]]) {
        if (frame === 0) await multi.keyboard.press("ArrowLeft");
        await multi.waitForFunction(({frame, center}) => remoteOwner?.publishedFrame === frame
          && !remoteOwner.frameFailed && remoteOwner.remoteWindow?.center === center
          && remoteOwner.publishedFacts?.parseCount === 1, {frame, center});
        const receipt = await multi.evaluate(() => ({ published: remoteOwner.publishedFrame,
          window: remoteOwner.remoteWindow, counter: document.querySelector("#counter").textContent,
          parseCount: remoteOwner.publishedFacts.parseCount, decodes: [...window.__f202DecodeFrames] }));
        assert.equal(receipt.counter, `${frame + 1} / 2 remote`);
        assert.deepEqual(receipt.decodes, [0, 1], "valid cached retry must not decode either resident frame");
        const observed = await pixels(multi);
        assert.deepEqual(observed.values, Array.from({length: 4}, () => [grey, grey, grey, 255]));
        observations.push({case: "valid-resident-retry-after-native-presentation-refusal", frame, ...receipt, ...observed});
      }
      // Native CT catalogue values are the approved HLD/plan windows.
      // PS3.3 C.11.2 LINEAR for modality -24 gives rounded bytes
      // 87 at40/400, 226 at-600/1500 and73 at300/1500 after the pinned1024-entry grey ramp.
      // Real button/keyboard actions must reach the published canvas.
      const controlsBefore = await localState(multi);
      const presetLabels = await multi.locator("#remote-presets button").allTextContents();
      assert.deepEqual(presetLabels,["1 Soft tissue","2 Lung","3 Bone"]);
      for (const [input,grey] of [["lung",226],["bone",73],["soft",87]]) {
        if(input==="lung") await multi.locator("#remote-presets button",{hasText:"2 Lung"}).click();
        else { await multi.locator("#remote-presets button").first().blur(); await multi.keyboard.press(input==="bone"?"3":"1"); }
        await waitUniformPixels(multi,grey);
        assert.deepEqual(await localState(multi),controlsBefore,"remote preset must preserve local state");
        observations.push({case:"actual-native-preset-"+input,grey,...await pixels(multi)});
      }
      await viewerAction(multi.locator("#invert"), "click"); await waitUniformPixels(multi,168);
      await viewerAction(multi.locator("#reset"), "click"); await waitUniformPixels(multi,87);
      for(const [button,sentence] of [["#one-to-one","1:1 is not available on the remote frame."],["#play","Cine play is not available on the remote frame."]]) {
        await viewerAction(multi.locator(button), "click"); await state(multi,sentence); await waitUniformPixels(multi,87);
      }
      assert.deepEqual(await localState(multi),controlsBefore);
      assert.deepEqual(await multi.evaluate(()=>[...window.__f202DecodeFrames]),[0,1],"preset/invert/refusals cannot decode resident frames");
      assert.deepEqual(multiErrors, []);
      observations.push({case: "enhanced-CT-cold-0-cold-1-resident-0", frames});
    } finally { await multiframeContext.close(); }
    // PS3.3 10.7.1.3: spacing is row then column. Deliberately wrong
    // top-level9/9 must lose to actual per-frame2/1 and1/2. A fresh bind
    // keeps resize/rebinding outside this physical-aspect observation.
    const aspectContext = await browser.newContext({ viewport: { width: 1100, height: 800 }, deviceScaleFactor: 1 });
    try {
      await aspectContext.addInitScript(() => {
        window.__f202AspectDecodes = [];
        window.__f202AspectCommands = 0;
        window.__f265HandbackPosts = []; window.__f265HandbackReplies = [];
        const OriginalWorker = window.Worker;
        window.Worker = class extends OriginalWorker {
          constructor(url, options) {
            super(url, options);
            const path = new URL(String(url), location.href).pathname;
            this.__decode = path === "/decode-worker.js"; this.__render = path === "/render-worker.js";
            if (this.__decode || this.__render) this.addEventListener("message", ({data}) => {
              if (!data || typeof data !== "object") return;
              // Observe actual messages, never replace/inject replies or retain buffers.
              const reply = { worker: this, role: this.__decode ? "decode" : "render", kind: data.kind, id: data.id,
                generation: data.generation, decodeGeneration: data.decodeGeneration, intent: data.intent, frame: data.frame,
                ok: data.ok, staged: data.staged, bound: data.bound, sourceKind: data.sourceKind, resident: data.resident,
                published: data.published, drawn: data.drawn, deviceWidth: data.deviceWidth, deviceHeight: data.deviceHeight,
                via: data.via, parseCount: data.facts?.parseCount, keys: Object.keys(data).sort() };
              if (data.kind === "waveform") { reply.metadata = structuredClone(data.metadata); reply.view = structuredClone(data.view); }
              window.__f265HandbackReplies.push(reply);
            });
          }
          postMessage(...args) {
            if (this.__decode && args[0]?.kind === "decode") window.__f202AspectDecodes.push(args[0].frame);
            if (!this.__decode && args[0]?.kind === "commands") window.__f202AspectCommands++;
            if (this.__decode || this.__render) {
              const data = args[0];
              const post = { worker: this, role: this.__decode ? "decode" : "render", kind: data?.kind, id: data?.id,
                generation: data?.generation, intent: data?.intent, frame: data?.frame, decode: data?.decode,
                sourceKind: data?.sourceKind, instance: data?.instance, study: data?.study, series: data?.series,
                hasCanvas: Boolean(data && Object.hasOwn(data, "canvas")) };
              if (data?.kind === "ecg-view") post.view = structuredClone(data.view);
              window.__f265HandbackPosts.push(post);
            }
            return Reflect.apply(OriginalWorker.prototype.postMessage, this, args);
          }
        };
      });
      const aspectPage = await newRemoteObservationPage(aspectContext); aspectPage.setDefaultTimeout(30000);
      const errors = []; aspectPage.on("pageerror", error => errors.push(error.message));
      await aspectPage.goto(origin); await aspectPage.click("#source-synthetic");
      await aspectPage.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
      await aspectPage.click("#source-dicomweb");
      await aspectPage.locator("#remote-list button", {hasText: STUDY}).click();
      await aspectPage.locator("#remote-list button", {hasText: SERIES}).click();
      await aspectPage.locator("#remote-list button", {hasText: D}).click(); await state(aspectPage, FETCHED);
      await aspectPage.click("#remote-display"); await state(aspectPage, SHOWN);
      const frames = [];
      for (const [index, grey] of [[0, 87], [1, 128], [0, 87]]) {
        if (frames.length === 1) { await aspectPage.locator("#scrub").focus(); await aspectPage.locator("#scrub").press("End"); }
        if (frames.length === 2) { await aspectPage.locator("#scrub").blur(); await aspectPage.keyboard.press("ArrowLeft"); }
        await aspectPage.waitForFunction(frame => remoteOwner?.publishedFrame === frame && !remoteOwner.frameFailed, index);
        const observed = await aspectPage.evaluate(({index, grey}) => {
          const owner = remoteOwner, canvas = remotePairs.get(owner.spawn).canvas;
          const width = canvas.width, height = canvas.height;
          const scratch = document.createElement("canvas"); scratch.width = width; scratch.height = height;
          const context = scratch.getContext("2d"); context.drawImage(canvas, 0, 0);
          // Literal source extents:64 columns x64rows. Physical64x128 then
          //128x64. Expected Fit is derived from input, not worker aspect.
          const physicalW = index === 0 ? 64 : 128, physicalH = index === 0 ? 128 : 64;
          const fit = Math.min(width / physicalW, height / physicalH);
          const drawW = physicalW * fit, drawH = physicalH * fit;
          const left = (width - drawW) / 2, top = (height - drawH) / 2;
          const sample = (x, y) => [...context.getImageData(Math.floor(x), Math.floor(y), 1, 1).data];
          const inside = [sample(width / 2, height / 2), sample(left + drawW / 4, top + drawH / 4)];
          const outside = left > 4 ? sample(left / 2, height / 2) : sample(width / 2, top / 2);
          return {width, height, cssWidth: owner.vp.dom.cell.clientWidth, cssHeight: owner.vp.dom.cell.clientHeight,
            dpr: window.devicePixelRatio, left, top, drawW, drawH, inside, outside, grey,
            parseCount: owner.publishedFacts.parseCount, decodes: [...window.__f202AspectDecodes]};
        }, {index, grey});
        assert.equal(observed.dpr, 1);
        assert.equal(observed.width, observed.cssWidth); assert.equal(observed.height, observed.cssHeight);
        assert.ok(index === 0 ? observed.left > 4 : observed.top > 4, "fixture must contain its discriminating letterbox margin");
        assert.deepEqual(observed.inside, Array.from({length: 2}, () => [grey, grey, grey, 255]));
        assert.deepEqual(observed.outside, [0, 0, 0, 255], "unit or preceding-frame aspect paints into the expected margin");
        assert.equal(observed.parseCount, 1);
        assert.deepEqual(observed.decodes, frames.length === 0 ? [0] : [0, 1], "resident aspect return must not decode again");
        frames.push({index, ...observed});
      }
      assert.deepEqual(errors, []);
      observations.push({case: "actual-per-frame-physical-aspect-cold0-cold1-resident0", frames});
      const controlsDecodes = await aspectPage.evaluate(() => [...window.__f202AspectDecodes]);
      await viewerAction(aspectPage.locator("#rotate"), "click");
      await cameraBounds(aspectPage, {quarter: true});
      // A quarter turn preserves the previous Fit scale. Re-Fitting at90
      // would fill the width and wrongly erase its29.5CSSpx side margins.
      await viewerAction(aspectPage.locator("#fit"), "click");
      await cameraBounds(aspectPage, {quarter: true, fitQuarter: true});
      await aspectPage.keyboard.press("=");
      await cameraBounds(aspectPage, {quarter: true, fitQuarter: true, zoom: Math.exp(.1)});
      await viewerAction(aspectPage.locator("#reset"), "click");
      await cameraBounds(aspectPage, {quarter: false});
      assert.deepEqual(await aspectPage.evaluate(() => [...window.__f202AspectDecodes]), controlsDecodes,
        "geometry controls must not decode or request new frame facts");
      const reusedSpawn = await aspectPage.evaluate(() => remoteOwner.spawn);
      await aspectPage.click("#remote-local"); await state(aspectPage, "The DICOMweb panel is idle.");
      await aspectPage.locator("#remote-list button", {hasText: A}).click(); await state(aspectPage, FETCHED);
      await aspectPage.click("#remote-display"); await state(aspectPage, SHOWN);
      await cameraQuadrants(aspectPage, [255,191,127,0]);
      await viewerAction(aspectPage.locator("#rotate"), "click");
      // Canvas positive quarter turn: original bottom-left becomes top-left.
      await cameraQuadrants(aspectPage, [127,255,0,191]);
      await viewerAction(aspectPage.locator("#flip-h"), "click"); await viewerAction(aspectPage.locator("#flip-v"), "click");
      // Both flips add a half turn, giving a net three-quarter turn.
      await cameraQuadrants(aspectPage, [191,0,255,127]);
      await aspectPage.click("#remote-local"); await state(aspectPage, "The DICOMweb panel is idle.");
      await aspectPage.locator("#remote-list button", {hasText: B}).click(); await state(aspectPage, FETCHED);
      await aspectPage.click("#remote-display"); await state(aspectPage, SHOWN);
      await cameraQuadrants(aspectPage, [0,64,128,255]);
      assert.equal(await aspectPage.evaluate(() => remoteOwner.spawn), reusedSpawn);
      assert.deepEqual(errors, []);
      observations.push({case: "actual-camera-fit-basis-zoom-reset-flips-and-source-reuse", controlsDecodes, reusedSpawn});
      const pointerDecodes = await aspectPage.evaluate(() => [...window.__f202AspectDecodes]);
      const pointerBox = await aspectPage.locator(".cell.active").boundingBox();
      assert.ok(pointerBox);
      const pointerExtent = await aspectPage.evaluate(() => {
        const canvas = remotePairs.get(remoteOwner.spawn).canvas;
        return {w:canvas.width,h:canvas.height};
      });
      assert.equal(pointerBox.width, pointerExtent.w); assert.equal(pointerBox.height, pointerExtent.h);
      const side = Math.min(pointerExtent.w,pointerExtent.h), left = (pointerExtent.w-side)/2;
      assert.ok(left > 8 && left < 50, "square source has a discriminating side margin");
      await viewerAction(aspectPage.locator("#tool-pan"), "click");
      await aspectPage.mouse.move(pointerBox.x + pointerBox.width/2, pointerBox.y + pointerBox.height/2);
      await aspectPage.mouse.down();
      await aspectPage.mouse.move(pointerBox.x + pointerBox.width/2 + 50, pointerBox.y + pointerBox.height/2 + 20);
      await aspectPage.mouse.up();
      // Actual +50/+20 pan moves old left/bottom128 and top/right64 into
      // opposite opaque-black margins, and fills the former right margin.
      await pointerPixels(aspectPage, [[left+25,pointerExtent.h*.75,0],
        [(pointerExtent.w+side)/4 + pointerExtent.w/2,pointerExtent.h*.25,64],
        [pointerExtent.w*.75,10,0]]);
      await aspectPage.mouse.move(pointerBox.x + pointerBox.width/4, pointerBox.y + pointerBox.height/4);
      await aspectPage.keyboard.down("Control");
      try { for (let i=0;i<3;i++) await aspectPage.mouse.wheel(0,-10); }
      finally { await aspectPage.keyboard.up("Control"); }
      const k = Math.exp(.1) ** 3;
      const panX = 50 + (1-k) * (pointerExtent.w/4 - pointerExtent.w/2 - 50);
      const zoomLeft = (pointerExtent.w-side*k)/2 + panX;
      assert.ok(zoomLeft > 8 && left+50-zoomLeft > side*k/32,
        "anchor probes must be inside the new picture and outside the old pan");
      // The first probe rejects a missing zoom. The second rejects zooming
      // around the cell centre instead of preserving the quarter-point.
      await pointerPixels(aspectPage, [[(zoomLeft+left+50)/2,pointerExtent.h*.75,128],
        [zoomLeft/2,pointerExtent.h*.75,0]]);
      await viewerAction(aspectPage.locator("#reset"), "click"); await cameraQuadrants(aspectPage,[0,64,128,255]);
      await pointerPixels(aspectPage, [[(pointerExtent.w+side)/4 + pointerExtent.w/2,pointerExtent.h*.25,0]]);
      assert.deepEqual(await aspectPage.evaluate(() => [...window.__f202AspectDecodes]),pointerDecodes);
      assert.deepEqual(errors,[]);
      observations.push({case:"actual-pointer-pan-and-quarter-point-Ctrl-wheel",pointerExtent,zoomLeft,pointerDecodes});
      const wlLocalBefore=await localState(aspectPage);
      await viewerAction(aspectPage.locator("#tool-wl"), "click");
      await aspectPage.mouse.move(pointerBox.x+pointerBox.width/2,pointerBox.y+pointerBox.height/2);
      await aspectPage.mouse.down();
      await aspectPage.mouse.move(pointerBox.x+pointerBox.width/2+40,pointerBox.y+pointerBox.height/2-20);
      await aspectPage.mouse.up();
      // LINEAR_EXACT, origin127.5/255, speed255/200=1.275,
      // dx40/dy-20 gives centre153/width306. Rounded bytes0/53/107/213.
      await aspectPage.waitForFunction(()=>remoteOwner.remoteWindow.center===153&&remoteOwner.remoteWindow.width===306);
      await aspectPage.waitForFunction(()=>{
        const c=remotePairs.get(remoteOwner.spawn).canvas;
        const t=document.createElement("canvas");t.width=c.width;t.height=c.height;
        const x=t.getContext("2d");x.drawImage(c,0,0);
        return x.getImageData(Math.floor(c.width*.7),Math.floor(c.height*.75),1,1).data[0]===213;
      });
      assert.deepEqual((await pixels(aspectPage)).values,[0,53,107,213].map(v=>[v,v,v,255]));
      assert.deepEqual(await localState(aspectPage),wlLocalBefore);
      await viewerAction(aspectPage.locator("#invert"), "click");
      await aspectPage.waitForFunction(()=>remoteOwner.remoteInvert===true);
      // Wait for published pixel change, not merely the sent logical invert.
      await aspectPage.waitForFunction(()=>{
        const c=remotePairs.get(remoteOwner.spawn).canvas;
        const t=document.createElement("canvas");t.width=c.width;t.height=c.height;
        const x=t.getContext("2d");x.drawImage(c,0,0);
        return x.getImageData(Math.floor(c.width*.3),Math.floor(c.height*.25),1,1).data[0]===255;
      });
      assert.deepEqual((await pixels(aspectPage)).values,[255,202,148,42].map(v=>[v,v,v,255]));
      await viewerAction(aspectPage.locator("#reset"), "click");await cameraQuadrants(aspectPage,[0,64,128,255]);
      assert.deepEqual(await aspectPage.evaluate(()=>[...window.__f202AspectDecodes]),pointerDecodes);
      assert.deepEqual(await localState(aspectPage),wlLocalBefore);
      assert.deepEqual(errors,[]);
      observations.push({case:"actual-mono-WL-drag-and-invert",centre:153,width:306,bytes:[0,53,107,213]});
      const preColourDecodes=await aspectPage.evaluate(()=>[...window.__f202AspectDecodes]);
      await aspectPage.click("#remote-local");await state(aspectPage,"The DICOMweb panel is idle.");
      await aspectPage.locator("#remote-list button",{hasText:E}).click();await state(aspectPage,FETCHED);
      await aspectPage.click("#remote-display");await state(aspectPage,SHOWN);
      const rgbGold=[[255,0,0,255],[0,255,0,255],[0,0,255,255],[128,64,32,255]];
      assert.deepEqual((await pixels(aspectPage)).values,rgbGold,"literal RGB source pixels");
      const colourLocalBefore=await localState(aspectPage);
      const colourCommands=await aspectPage.evaluate(()=>window.__f202AspectCommands);
      await viewerAction(aspectPage.locator("#tool-wl"), "click");await state(aspectPage,"Colour W/L is unavailable on the remote frame.");
      await aspectPage.locator("#tool-wl").blur();await aspectPage.keyboard.press("1");
      await state(aspectPage,"Colour presets are unavailable on the remote frame.");
      await viewerAction(aspectPage.locator("#invert"), "click");await state(aspectPage,"Colour invert is unavailable on the remote frame.");
      await aspectPage.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
      assert.equal(await aspectPage.evaluate(()=>window.__f202AspectCommands),colourCommands,"refused colour controls post no commands");
      assert.equal(await aspectPage.locator("#remote-presets").isHidden(),true);
      assert.deepEqual((await pixels(aspectPage)).values,rgbGold,"colour refusals retain the published bitmap");
      assert.deepEqual(await localState(aspectPage),colourLocalBefore);
      assert.deepEqual(await aspectPage.evaluate(()=>[...window.__f202AspectDecodes]),[...preColourDecodes,0]);
      assert.deepEqual(errors,[]);
      observations.push({case:"actual-colour-WL-preset-invert-refusals",rgbGold,colourCommands});
      // AC27: refetch B, then waveform, then the SAME B through the normal
      // commit path on one physical paired canvas. No reply/pixel injection.
      const handbackLocal = await localState(aspectPage);
      await aspectPage.evaluate(() => {
        const vp=activeViewport(),pair=remotePairs.get(remoteOwner.spawn),canvas=vp.dom.canvas;
        if(!vp.paintedImage || !(canvas.width>0&&canvas.height>0))throw new Error("held local image must have a real bitmap");
        window.__f265Handback={pair,canvas:pair.canvas,decode:pair.decode,render:pair.render,spawn:remoteOwner.spawn,
          localImage:vp.paintedImage,localCurrent:currentImage(vp),localSeries:vp.seriesKey,
          localWidth:canvas.width,localHeight:canvas.height,
          localPixels:canvas.getContext("2d").getImageData(0,0,canvas.width,canvas.height).data};
      });
      const getCount=uid=>upstream.requests.filter(r=>r.method==="GET"&&r.path.split("?")[0]===`/dicom-web/studies/${STUDY}/series/${SERIES}/instances/${uid}`).length;
      const restoreLocal=async()=>{
        await aspectPage.click("#remote-local");await state(aspectPage,"The DICOMweb panel is idle.");
        await aspectPage.waitForFunction(()=>{
          const vp=activeViewport(),held=window.__f265Handback,canvas=vp.dom.canvas;
          if(vp.remoteDisplayed||vp.liveBusy||vp.paintedImage!==held.localImage||currentImage(vp)!==held.localCurrent||vp.seriesKey!==held.localSeries
            ||canvas.width!==held.localWidth||canvas.height!==held.localHeight)return false;
          const bytes=canvas.getContext("2d").getImageData(0,0,canvas.width,canvas.height).data;
          return bytes.length===held.localPixels.length&&bytes.every((v,i)=>v===held.localPixels[i]);
        });
        assert.deepEqual(await localState(aspectPage),handbackLocal,"remote handback must preserve the exact held local state");
      };
      const refetch=async uid=>{
        const before=getCount(uid),start=await aspectPage.evaluate(()=>window.__f265HandbackPosts.length);
        await aspectPage.locator("#remote-list button",{hasText:uid}).click();await state(aspectPage,FETCHED);
        assert.equal(getCount(uid),before+1,"each handback source must be genuinely fetched again");
        await aspectPage.click("#remote-display");return start;
      };
      await restoreLocal();
      const firstStart=await refetch(B);const firstImage=await handbackImagePixels(aspectPage,B,firstStart);
      // A square64x64 fit has side=min(W,H), not the preceding D aspect.
      // Select a column strictly inside its LEFT black letterbox and within
      // the waveform's constant sample1..499 plateau, away from endpoints.
      const handbackLeft=(firstImage.width-Math.min(firstImage.width,firstImage.height))/2;
      const column=Math.floor(handbackLeft/2),rows=[0,1,2].map(lane=>Math.round((lane+.6)*firstImage.height/3));
      assert.ok(handbackLeft>0&&column<handbackLeft&&column>firstImage.width/501&&column<firstImage.width*499/501,"actual fitted image must provide the discriminating black/plateau column");
      assert.ok(rows.every(y=>y>=2&&y+2<firstImage.height));
      const bands={width:firstImage.width,height:firstImage.height,column,rows};
      const imageBefore=await handbackImagePixels(aspectPage,B,firstStart,bands);
      await restoreLocal();
      const waveformStart=await refetch(WF);const waveform=await handbackWaveformPixels(aspectPage,WF,waveformStart,bands);
      assert.deepEqual(waveform.traces,[true,true,true]);assert.deepEqual(waveform.forbidden,[]);
      assert.deepEqual(waveform.metadata,{channels:[{label:"I",unit:"mV",status:null},{label:"II",unit:"mV",status:null},{label:"III",unit:"mV",status:null}],parseCount:1});
      assert.deepEqual(waveform.readyKeys,["decodeGeneration","deviceHeight","deviceWidth","frame","generation","id","intent","kind","metadata","view"]);
      await restoreLocal();
      const returnStart=await refetch(B);const imageReturned=await handbackImagePixels(aspectPage,B,returnStart,bands);
      assert.equal(imageBefore.spawn,reusedSpawn);assert.equal(waveform.spawn,reusedSpawn);assert.equal(imageReturned.spawn,reusedSpawn);
      assert.deepEqual(imageReturned.quad,[0,64,128,255].map(v=>[v,v,v,255]));
      assert.deepEqual(await localState(aspectPage),handbackLocal);
      assert.equal(await aspectPage.evaluate(()=>window.__f265HandbackPosts.filter(p=>p.worker===window.__f265Handback.render&&p.kind==="stage"&&p.hasCanvas).length),1,"one physical canvas binds once across every source");
      await restoreLocal();assert.deepEqual(errors,[]);
      observations.push({case:"AC27-image-waveform-same-image-handback",bands,imageBefore,waveform,imageReturned,localRestored:true});
    } finally { await aspectContext.close(); }
    // ------------------------------------------------------------------
    // F-202 slice V, the browser half of the open acceptance rows. One
    // fresh context carries its own observation wraps, so every count
    // below is exact and no earlier section's state leaks in. Pixels are
    // read only from the real transferred canvas through a scratch copy,
    // the pattern the sections above use, and the expected bytes are the
    // rows' hand values and the V1 Rust fixtures' hand values, never a
    // reading of the draw.
    const sliceV = await browser.newContext({ viewport: { width: 1100, height: 800 } });
    try {
      await sliceV.addInitScript(() => {
        window.__f202V = { outbound: [], inbound: [], sequence: [], releases: [],
          publishes: 0, decodeFrames: [], portPosts: [], portWrapLive: false, terminated: [] };
        const kindOf = (value) => value instanceof ArrayBuffer ? "ArrayBuffer"
          : value instanceof MessagePort ? "MessagePort"
          : value instanceof OffscreenCanvas ? "OffscreenCanvas" : typeof value;
        const hasArrayBuffer = (value, depth) => {
          if (depth > 8 || value === null || typeof value !== "object") return false;
          if (value instanceof ArrayBuffer) return true;
          // A typed array or a DataView is a view of its buffer, so a pixel
          // export riding a message as a Uint8Array is caught here and not
          // only as its numeric elements (review pass 1, D3).
          if (ArrayBuffer.isView(value)) return true;
          if (Array.isArray(value)) return value.some((entry) => hasArrayBuffer(entry, depth + 1));
          return Object.values(value).some((entry) => hasArrayBuffer(entry, depth + 1));
        };
        const OriginalWorker = window.Worker;
        let nextWorker = 0;
        window.Worker = class extends OriginalWorker {
          constructor(url, options) {
            super(url, options);
            this.__f202Worker = ++nextWorker;
            this.__role = new URL(String(url), location.href).pathname === "/decode-worker.js" ? "decode" : "render";
            this.addEventListener("message", (event) => {
              const data = event.data;
              const facts = data && typeof data === "object" ? data.facts : undefined;
              const entry = { role: this.__role, kind: data?.kind ?? null, via: data?.via ?? null,
                resident: typeof data?.resident === "boolean" ? data.resident : null,
                published: typeof data?.published === "number" ? data.published : null,
                released: typeof data?.released === "boolean" ? data.released : null,
                buffer: hasArrayBuffer(data, 0),
                windowIndex: typeof facts?.windowIndex === "number" ? facts.windowIndex : null,
                windowSource: typeof facts?.windowSource === "number" ? facts.windowSource : null,
                parseCount: typeof facts?.parseCount === "number" ? facts.parseCount : null,
                frame: typeof data?.frame === "number" ? data.frame : null };
              window.__f202V.inbound.push(entry);
              if (entry.kind === "facts") {
                window.__f202V.sequence.push({ dir: "in", kind: "facts", via: entry.via, frame: entry.frame });
              }
              if (entry.kind === "status" && entry.resident !== null) {
                window.__f202V.sequence.push({ dir: "in", kind: "status", resident: entry.resident, frame: entry.frame });
              }
              if (entry.kind === "status" && entry.published !== null) {
                window.__f202V.publishes += 1;
                window.__f202V.sequence.push({ dir: "in", kind: "publish" });
              }
              if (entry.kind === "status" && entry.released !== null && this.__role === "decode") {
                window.__f202V.releases.push({ released: entry.released });
              }
            });
          }
          postMessage(...args) {
            const message = args[0];
            const transfer = Array.isArray(args[1]) ? args[1] : [];
            const imagePair = [...remotePairs.values()].some(pair => pair.decode === this || pair.render === this);
            let localChecks = false;
            if (!imagePair && this.__role === "decode" && message?.kind === "checks-part10") {
              const file = checks.job?.target;
              const body = message.body;
              localChecks = file instanceof window.File && openFiles.has(file) && body instanceof ArrayBuffer &&
                body.byteLength === file.size && body.byteLength >= 132 && transfer.length === 1 && transfer[0] === body &&
                Number.isSafeInteger(message.id) && message.id > 0 && Object.keys(message).length === 3 &&
                new Uint8Array(body, 128, 4).every((value, index) => value === [68, 73, 67, 77][index]);
            }
            window.__f202V.outbound.push({ role: this.__role, kind: message?.kind ?? null,
              transfers: transfer.map(kindOf), worker: this.__f202Worker, imagePair, localChecks });
            if (this.__role === "decode" && message?.kind === "decode") {
              window.__f202V.decodeFrames.push(message.frame);
            }
            if (this.__role === "render" && message?.kind === "commands") {
              window.__f202V.sequence.push({ dir: "out", kind: "commands" });
            }
            if (this.__role === "render" && message?.kind === "show") {
              window.__f202V.sequence.push({ dir: "out", kind: "show" });
            }
            return Reflect.apply(OriginalWorker.prototype.postMessage, this, args);
          }
          terminate() {
            const result = super.terminate();
            window.__f202V.terminated.push(this.__f202Worker);
            return result;
          }
        };
        // AC12's port half. The row's init script wraps MessagePort too, so
        // a page-relayed frame over a channel port is observed and not only
        // the Worker posts (review pass 1, D3). The probe message proves
        // the wrap is live on this page, so an empty record reads as an
        // observed empty record and never as a dead wrap.
        const OriginalPortPost = MessagePort.prototype.postMessage;
        MessagePort.prototype.postMessage = function (...args) {
          const transfer = Array.isArray(args[1]) ? args[1] : [];
          window.__f202V.portPosts.push({ kind: args[0]?.kind ?? null, transfers: transfer.map(kindOf) });
          return Reflect.apply(OriginalPortPost, this, args);
        };
        const probeChannel = new MessageChannel();
        // The onmessage assignment is what enables a MessagePort's queue,
        // so the probe's own reply proves both halves of the wrap.
        probeChannel.port2.onmessage = () => { window.__f202V.portWrapLive = true; };
        probeChannel.port1.postMessage({ kind: "wrap-probe" });
      });
      const vpage = await newRemoteObservationPage(sliceV);
      vpage.setDefaultTimeout(30000);
      const vErrors = [];
      vpage.on("pageerror", (error) => { vErrors.push(error.message); console.error("page error", error.message); });
      // AC30's network log: every /lib/ocelli-wasm-decode request this
      // context issues, in order.
      const decodeRequests = [];
      vpage.on("request", (request) => {
        const path = new URL(request.url()).pathname;
        if (path.startsWith("/lib/ocelli-wasm-decode")) decodeRequests.push(path);
      });
      maskReceipt?.listen(vpage);
      await vpage.goto(origin);
      // AC30, first clause: no decode module request before the first
      // Display, neither at load nor on the local route.
      assert.equal(decodeRequests.length, 0, "the decode module loaded before the first Display");
      await vpage.click("#source-synthetic");
      await vpage.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
      assert.equal(decodeRequests.length, 0, "the decode module loaded on the local route");
      const show = async (uid) => {
        // The release button exists only while a remote frame is shown, so
        // the first display of this context starts from the idle panel.
        if (await vpage.evaluate(() => remoteOwner !== null && remoteOwner !== undefined)) {
          await vpage.click("#remote-local");
        }
        await state(vpage, IDLE);
        const button = vpage.locator("#remote-list button", { hasText: uid });
        if (await button.count() === 0) {
          await vpage.locator("#remote-list button", { hasText: STUDY }).click();
          await vpage.locator("#remote-list button", { hasText: SERIES }).click();
        }
        await button.click();
        await state(vpage, FETCHED);
        await vpage.click("#remote-display");
        await state(vpage, SHOWN);
        await vpage.waitForFunction(() => remoteOwner?.publishedFrame === 0
          && remoteOwner?.publishedFacts !== null && remoteOwner?.publishedFacts !== undefined);
      };
      // The drawn bytes of a non-square frame at named source pixels, read
      // through a scratch canvas over the real transferred canvas. The
      // drawn extent is the fit of the frame's columns and rows, centred.
      const readGrid = (columns, rows, points) => vpage.evaluate(([columns, rows, marks]) => {
        const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
        const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
        const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
        const scale = Math.min(canvas.width / columns, canvas.height / rows);
        const width = columns * scale, height = rows * scale;
        const left = (canvas.width - width) / 2, top = (canvas.height - height) / 2;
        return marks.map(([x, y]) => [...ctx.getImageData(
          Math.floor(left + (x + 0.5) * scale), Math.floor(top + (y + 0.5) * scale), 1, 1).data]);
      }, [columns, rows, points]);
      const waitByte = (columns, rows, point, expected) => vpage.waitForFunction(
        ([columns, rows, point, expected]) => {
          const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
          const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
          const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
          const scale = Math.min(canvas.width / columns, canvas.height / rows);
          const width = columns * scale, height = rows * scale;
          const left = (canvas.width - width) / 2, top = (canvas.height - height) / 2;
          return ctx.getImageData(Math.floor(left + (point[0] + 0.5) * scale),
            Math.floor(top + (point[1] + 0.5) * scale), 1, 1).data[0] === expected;
        }, [columns, rows, point, expected], { timeout: 30000 });
      // The same grid read against the pair's own canvas object, which
      // exists from the bind onward, before the activation puts it in the
      // wrapper. The bytes are the real transferred canvas's, never a stub.
      const readPairGrid = (columns, rows, points) => vpage.evaluate(([columns, rows, marks]) => {
        const canvas = remotePairs.get(remoteOwner.spawn).canvas;
        const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
        const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
        const scale = Math.min(canvas.width / columns, canvas.height / rows);
        const width = columns * scale, height = rows * scale;
        const left = (canvas.width - width) / 2, top = (canvas.height - height) / 2;
        return marks.map(([x, y]) => [...ctx.getImageData(
          Math.floor(left + (x + 0.5) * scale), Math.floor(top + (y + 0.5) * scale), 1, 1).data]);
      }, [columns, rows, points]);
      // AC16 and AC20's settle hold, the way AC5 holds the flush. Only a
      // flush that carries a prepared batch is held: the queued-frame flush
      // that dispatches the show request passes through, so the display
      // proceeds and the settle batch it schedules is the batch captured.
      const holdSettle = () => vpage.evaluate(() => {
        window.__f202VHold = { holding: true, held: false, pair: null };
        if (!window.__f202VOriginalFlush) window.__f202VOriginalFlush = remoteFlushBatch;
        window.remoteFlushBatch = (pair) => {
          if (window.__f202VHold.holding && pair && pair.batch) {
            window.__f202VHold.held = true;
            window.__f202VHold.pair = pair;
            return undefined;
          }
          return window.__f202VOriginalFlush(pair);
        };
      });
      const releaseSettle = () => vpage.evaluate(() => {
        window.__f202VHold.holding = false;
        const heldPair = window.__f202VHold.pair;
        window.remoteFlushBatch = window.__f202VOriginalFlush;
        if (heldPair) remoteFlushBatch(heldPair);
      });

      // AC16, PS3.3 C.11.2.1.3.2. The windowless frame's first publish
      // already carries the automatic window: the record's window_source is
      // 1 and the settle batch precedes the first publish, so no
      // unwindowed frame is ever drawn. The settle batch is held the way
      // AC5 holds the flush, and the real canvas is read while it is held,
      // so the observation is the publish itself and not the status
      // sequence (review pass 1, D4). The drawn bytes at stored 0, 16,
      // 49, 82 and 98 are the hand values 0, 39, 125, 211, 253 through the
      // 1024-wide ramp.
      {
        await vpage.click("#source-dicomweb");
        await vpage.locator("#remote-list button", { hasText: STUDY }).click();
        await vpage.locator("#remote-list button", { hasText: SERIES }).click();
        await vpage.locator("#remote-list button", { hasText: AUTOWIN }).click();
        await state(vpage, FETCHED);
        const seqMark = await vpage.evaluate(() => window.__f202V.sequence.length);
        await holdSettle();
        await vpage.click("#remote-display");
        // The record's arrival means the commit ran. The settle batch it
        // scheduled is still held on the page, so no settle can have
        // published.
        await vpage.waitForFunction((mark) => window.__f202V.sequence.slice(mark)
          .some((e) => e.dir === "in" && e.kind === "facts"), seqMark, { timeout: 30000 });
        await vpage.waitForFunction(() => window.__f202VHold.held && window.__f202VHold.pair !== null,
          null, { timeout: 8000 });
        const untouched = await readPairGrid(10, 10, [[0, 0], [6, 1], [9, 4], [2, 8], [8, 9]]);
        assert.ok(untouched.every((rgba) => rgba[3] === 0),
          `a frame was drawn before the settle batch left the page: ${JSON.stringify(untouched)}`);
        await releaseSettle();
        // The canvas publish rides the settle batch's reply, so the slice
        // below is read only once that reply has landed.
        await vpage.waitForFunction((mark) => window.__f202V.sequence.slice(mark)
          .some((e) => e.dir === "in" && e.kind === "publish"), seqMark, { timeout: 30000 });
        const windowed = await vpage.evaluate(() => ({ source: remoteOwner.publishedFacts.windowSource,
          center: remoteOwner.remoteWindow?.center, width: remoteOwner.remoteWindow?.width }));
        assert.equal(windowed.source, 1, "the first publish's record carries the automatic window source");
        assert.equal(windowed.center, 49.99993896484375, "the automatic window's centre is not the counted-zero centre");
        assert.equal(windowed.width, 97.9998779296875, "the automatic window's width is the margined percentile span");
        const steps = await vpage.evaluate((mark) => window.__f202V.sequence.slice(mark)
          .map((e) => e.dir + ":" + e.kind + (e.via ? ":" + e.via : "")), seqMark);
        try {
          const factsAt = steps.indexOf("in:facts:decode");
          const publishAt = steps.indexOf("in:publish");
          assert.ok(factsAt >= 0, `the first frame's record arrived through the decode route, steps ${JSON.stringify(steps)}`);
          assert.ok(publishAt > factsAt, `the first publish preceded the record, steps ${JSON.stringify(steps)}`);
          assert.ok(steps.slice(factsAt, publishAt).includes("out:commands"),
            `no settle batch ran between the record and the first publish, steps ${JSON.stringify(steps)}`);
          assert.equal(steps.slice(0, publishAt).filter((step) => step === "in:publish").length, 0,
            "a windowless frame was drawn unwindowed before the window command");
        } catch (error) { console.error("AC16 steps", JSON.stringify(steps)); throw error; }
        const bytes = await readGrid(10, 10, [[0, 0], [6, 1], [9, 4], [2, 8], [8, 9]]);
        assert.deepEqual(bytes, [0, 39, 125, 211, 253].map((v) => [v, v, v, 255]),
          "the automatic window's drawn bytes at stored 0, 16, 49, 82, 98");
        console.log("AC16: the windowless frame's first publish carries the automatic window, 0, 39, 125, 211, 253");
      }

      // AC1 and AC2, HLD 18.2 and 18.3, PS3.3 C.11, C.11.1 and
      // C.11.2.1.2, on their own page so the six-display counts the rows
      // below assert for this context stay six. The same scratch-canvas
      // read over the real transferred canvas, the pattern of readGrid.
      {
        const wpage = await newRemoteObservationPage(sliceV);
        wpage.setDefaultTimeout(30000);
        const showOn = async (page, uid) => {
          if (await page.evaluate(() => remoteOwner !== null && remoteOwner !== undefined)) {
            await page.click("#remote-local");
            await state(page, IDLE);
          }
          const button = page.locator("#remote-list button", { hasText: uid });
          if (await button.count() === 0) {
            await page.locator("#remote-list button", { hasText: STUDY }).click();
            await page.locator("#remote-list button", { hasText: SERIES }).click();
          }
          await button.click();
          await state(page, FETCHED);
          await page.click("#remote-display");
          await state(page, SHOWN);
          await page.waitForFunction(() => remoteOwner?.publishedFrame === 0
            && remoteOwner?.publishedFacts !== null && remoteOwner?.publishedFacts !== undefined);
        };
        const gridOn = (page, columns, rows, points) => page.evaluate(([columns, rows, marks]) => {
          const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
          const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
          const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
          const scale = Math.min(canvas.width / columns, canvas.height / rows);
          const width = columns * scale, height = rows * scale;
          const left = (canvas.width - width) / 2, top = (canvas.height - height) / 2;
          return marks.map(([x, y]) => [...ctx.getImageData(
            Math.floor(left + (x + 0.5) * scale), Math.floor(top + (y + 0.5) * scale), 1, 1).data]);
        }, [columns, rows, points]);
        await wpage.goto(origin);
        await wpage.click("#source-dicomweb");
        // AC1: the MONOCHROME2 4 by 1 instance at the stored values -160,
        // -60, 40, 240, rescale 1 and 0, window 40/400 LINEAR draws the
        // four LINEAR rows of HLD 18.3 through the 1024-wide ramp: the
        // hand values 0, 64, 128, 255 of V1's Rust fixture, read in the
        // browser off the real transferred canvas. A decode route that
        // also applied the file window would draw 102, 143, 184, 255 at
        // the same positions.
        await showOn(wpage, MONO2);
        const mono = await gridOn(wpage, 4, 1, [[0, 0], [1, 0], [2, 0], [3, 0]]);
        assert.deepEqual(mono.map((rgba) => rgba[0]), [0, 64, 128, 255],
          "the MONOCHROME2 LINEAR bytes at -160, -60, 40, 240");
        console.log("AC1: the MONOCHROME2 instance draws the hand LINEAR bytes 0, 64, 128, 255, read in the browser");
        // AC2: the slope 2 instance's stored values 20 and 40 reach the
        // modality values 40 and 80 through the rescale and draw 128 and
        // 153 through the same window pair, the hand values of V1's Rust
        // fixture, read in the browser. Skipping the rescale draws 115
        // and 128 at the same positions.
        await showOn(wpage, SLOPE2);
        const slope = await gridOn(wpage, 2, 1, [[0, 0], [1, 0]]);
        assert.deepEqual(slope.map((rgba) => rgba[0]), [128, 153],
          "the slope 2 modality values 40 and 80 draw 128 and 153");
        console.log("AC2: the slope 2 instance draws 128 and 153 through the rescale, read in the browser");
        // F-300 AC19. The folder viewer's workers admit window source 3
        // and draw the range window's hand bytes.
        await showOn(wpage, RANGEWIN);
        assert.equal(await wpage.evaluate(() => remoteOwner.publishedFacts.windowSource), 3,
          "the refused automatic window records the range window");
        const ranged = await gridOn(wpage, 10, 15, [[0, 0], [8, 3], [3, 7], [0, 10], [9, 14]]);
        assert.deepEqual(ranged.map((rgba) => rgba[0]), [0, 65, 125, 171, 255],
          "the range window's LINEAR_EXACT bytes at stored 0, 38, 73, 100, 149");
        console.log("F-300 AC19: the range window frame draws 0, 65, 125, 171, 255, read in the browser");
        // A Modality LUT Sequence is stage 1 on the decode route.
        await showOn(wpage, MODLUT);
        const lutted = await gridOn(wpage, 5, 1, [[0, 0], [1, 0], [2, 0], [3, 0], [4, 0]]);
        assert.deepEqual(lutted.map((rgba) => rgba[0]), [0, 0, 85, 255, 255],
          "the Modality LUT values 10, 10, 20, 40, 40 through window 25/30 LINEAR_EXACT");
        console.log("F-300 AC19: the Modality LUT frame draws 0, 0, 85, 255, 255, read in the browser");
        // The folder viewer draws a VOI LUT Sequence item through the
        // session's table rather than the pair beside it, an alternative
        // PS3.3 C.11.2.1.2.2 permits. The bytes follow C.11.2.1.1 and C.11.6.
        await showOn(wpage, VOILUT);
        assert.equal(await wpage.evaluate(() => remoteOwner.publishedFacts.windowSource), 5,
          "the item's record is window source 5");
        const tabled = await gridOn(wpage, 6, 1, [[0, 0], [1, 0], [2, 0], [3, 0], [4, 0], [5, 0]]);
        assert.deepEqual(tabled.map((rgba) => rgba[0]), [0, 0, 85, 170, 255, 255],
          "the VOI LUT item's bytes at -3, -2, -1, 0, 1, 2");
        // Window controls are refused by name while the table is stage 2:
        // the W/L tool, a preset key and a window override.
        const VOI_ACTIVE = "The remote frame draws through its own VOI LUT, so window and preset changes are unavailable on it. Code voi-lut-active.";
        await viewerAction(wpage.locator("#tool-wl"), "click");
        await state(wpage, VOI_ACTIVE);
        await wpage.evaluate(() => { document.getElementById("remote-state").textContent = ""; });
        await wpage.keyboard.press("1");
        await state(wpage, VOI_ACTIVE);
        await wpage.evaluate(() => { document.getElementById("remote-state").textContent = ""; });
        assert.equal(await wpage.evaluate(() => remoteChooseWindow(activeViewport(), { override: { center: 0, width: 10, fn: "linear" } })), false);
        await state(wpage, VOI_ACTIVE);
        assert.deepEqual((await gridOn(wpage, 6, 1, [[0, 0], [2, 0], [3, 0], [5, 0]])).map((rgba) => rgba[0]),
          [0, 85, 170, 255], "the refused controls left the table's bytes");
        // The camera still moves under the installed table. The probe sits
        // inside pixel 3 horizontally and a quarter of the canvas width
        // below its centre. At fit the 6 by 1 frame is W / 6 tall, so the
        // probe is in the margin, and at zoom 4 the frame is W * 2 / 3 tall
        // and the probe reads pixel 3's table byte, 170.
        // Functions, never strings: the page's CSP forbids string evaluation.
        const probe = (want = null) => {
          const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
          const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
          const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
          const w = canvas.width, h = canvas.height;
          const below = Math.min(w / 4, h / 2 - 2);
          const byte = ctx.getImageData(Math.floor(w / 2 + w / 48), Math.floor(h / 2 + below), 1, 1).data[0];
          return want === null ? byte : byte === want;
        };
        assert.equal(await wpage.evaluate(probe), 0, "the probe is in the margin at fit");
        assert.equal(await wpage.evaluate(() => {
          remoteViewAction(activeViewport(), "zoom", 4);
          return remoteOwner.camera.zoom;
        }), 4, "the zoom applies under the installed table");
        await wpage.waitForFunction(probe, 170);
        // A pointer pan of a twelfth of the cell to the right moves pixel 2,
        // the table's 85, under the same probe.
        await viewerAction(wpage.locator("#tool-pan"), "click");
        const cell = await wpage.locator(".cell.active").boundingBox();
        assert.ok(cell);
        await wpage.mouse.move(cell.x + cell.width / 2, cell.y + cell.height / 2);
        await wpage.mouse.down();
        await wpage.mouse.move(cell.x + cell.width / 2 + cell.width / 12, cell.y + cell.height / 2, { steps: 4 });
        await wpage.mouse.up();
        await wpage.waitForFunction(probe, 85);
        assert.equal(await wpage.evaluate(() => remoteOwner.frameFailed), false, "the camera batches were not refused");
        console.log("F-300 AC19: the VOI LUT frame draws 0, 0, 85, 170, 255, 255, refuses window controls by name, zooms and pans");
        // Show local and Display replace the source, and the next frame
        // without an item draws through its own stage 2, so the table does
        // not survive a source change. The within-source commit drop is
        // session.rs's `a_voi_lut_belongs_to_its_frame_across_commits_and_resident_shows`.
        await showOn(wpage, MODLUT);
        const after = await gridOn(wpage, 5, 1, [[0, 0], [1, 0], [2, 0], [3, 0], [4, 0]]);
        assert.deepEqual(after.map((rgba) => rgba[0]), [0, 0, 85, 255, 255],
          "the Modality LUT frame after the VOI LUT frame draws its own window");
        console.log("F-300 AC19: a Modality LUT frame after the VOI LUT frame draws 0, 0, 85, 255, 255");
        await wpage.close();
      }

      // AC17, PS3.3 C.11.2.1.2.2 and C.7.6.16.2.10. The multi-valued window
      // with an empty first width slot applies slot 1, and the decode
      // route's record names it: the browser reads window_index 1 off the
      // relayed facts.
      {
        const inboundMark = await vpage.evaluate(() => window.__f202V.inbound.length);
        await show(MULTIVAL);
        const read = await vpage.evaluate(() => ({ index: remoteOwner.publishedFacts.windowIndex,
          center: remoteOwner.remoteWindow?.center, width: remoteOwner.remoteWindow?.width }));
        assert.equal(read.index, 1, "the record's window_index is not the first slot");
        assert.equal(read.center, 40, "the applied centre is the second slot's");
        assert.equal(read.width, 400, "the applied width is the second slot's");
        const indexes = (await vpage.evaluate((mark) => window.__f202V.inbound.slice(mark), inboundMark))
          .filter((entry) => entry.kind === "facts" && entry.windowIndex !== null)
          .map((entry) => entry.windowIndex);
        assert.ok(indexes.length > 0 && indexes.every((index) => index === 1),
          `every relayed record names window_index 1, got ${JSON.stringify(indexes)}`);
        console.log("AC17: the decode route's window_index names the first usable slot, read in the browser");
      }

      // AC18, PS3.3 C.11.2.1.2.1 and C.11.2.1.3.2. LINEAR_EXACT draws
      // 0, 64, 128, 255, 191 at the 18.3 rows plus 140, where LINEAR would
      // draw 192 at input 140 through the same ramp.
      {
        await show(LEXACT);
        const bytes = await readGrid(5, 1, [[0, 0], [1, 0], [2, 0], [3, 0], [4, 0]]);
        assert.deepEqual(bytes.map((rgba) => rgba[0]), [0, 64, 128, 255, 191],
          "LINEAR_EXACT's drawn bytes at -160, -60, 40, 240, 140");
        assert.deepEqual(await vpage.evaluate(() => remoteOwner.remoteWindow?.fn), "linear_exact",
          "the session's window function is LINEAR_EXACT");
        console.log("AC18: LINEAR_EXACT draws 191 at input 140, read in the browser");
      }

      // AC19, PS3.3 C.11.2.1.3.1. SIGMOID is not the ramp: the bytes are
      // 30, 128, 225, 69 at the row-major inputs -160, 40, -60, 240,
      // distinct from the LINEAR bytes 0, 64, 128, 255.
      {
        await show(SIGMOID);
        const bytes = await readGrid(2, 2, [[0, 0], [1, 0], [0, 1], [1, 1]]);
        assert.deepEqual(bytes.map((rgba) => rgba[0]), [30, 128, 69, 225],
          "SIGMOID's drawn bytes at the row-major pixels -160, 40, -60, 240");
        assert.deepEqual(await vpage.evaluate(() => remoteOwner.remoteWindow?.fn), "sigmoid",
          "the session's window function is SIGMOID");
        console.log("AC19: SIGMOID draws 30, 128, 225, 69, read in the browser");
      }

      // AC20, PS3.3 C.11.6 and C.7.6.3.1.2. The MONOCHROME1 frame at AC1's
      // inputs draws inverted first, 255, 191, 127, 0, and the user's
      // invert toggle replaces the explicit shape: toggle-off draws the
      // LINEAR bytes 0, 64, 128, 255 and toggle-on restores 255, 191, 127,
      // 0, one inverse in the chain each time. The settle hold reads the
      // canvas before the first settle batch leaves, so a publish before
      // the batch that carries KIND_SET_INVERT(true) is caught on the
      // canvas itself (review pass 1, D4).
      {
        // The pair canvas still carries the previous display's published
        // bytes here, which is exactly the baseline the hold compares
        // against. Both reads target the pair's own canvas, because the
        // release empties the wrapper and the activation repopulates it
        // only at the settle reply.
        const before = await readPairGrid(4, 1, [[0, 0], [1, 0], [2, 0], [3, 0]]);
        if (await vpage.evaluate(() => remoteOwner !== null && remoteOwner !== undefined)) {
          await vpage.click("#remote-local");
        }
        await state(vpage, IDLE);
        await vpage.locator("#remote-list button", { hasText: MONO1 }).click();
        await state(vpage, FETCHED);
        const seqMark = await vpage.evaluate(() => window.__f202V.sequence.length);
        await holdSettle();
        await vpage.click("#remote-display");
        await vpage.waitForFunction((mark) => window.__f202V.sequence.slice(mark)
          .some((e) => e.dir === "in" && e.kind === "facts"), seqMark, { timeout: 30000 });
        await vpage.waitForFunction(() => window.__f202VHold.held && window.__f202VHold.pair !== null,
          null, { timeout: 8000 });
        const during = await readPairGrid(4, 1, [[0, 0], [1, 0], [2, 0], [3, 0]]);
        assert.deepEqual(during, before,
          "a frame was published before the settle batch that carries KIND_SET_INVERT(true)");
        await releaseSettle();
        await vpage.waitForFunction((mark) => window.__f202V.sequence.slice(mark)
          .some((e) => e.dir === "in" && e.kind === "publish"), seqMark, { timeout: 30000 });
        assert.equal(await vpage.evaluate(() => remoteOwner.remoteInvert), true,
          "the record's inversion opened the remote session inverted");
        assert.deepEqual((await readGrid(4, 1, [[0, 0], [1, 0], [2, 0], [3, 0]])).map((rgba) => rgba[0]),
          [255, 191, 127, 0], "the initial draw is inverted");
        await viewerAction(vpage.locator("#invert"), "click");
        await waitByte(4, 1, [0, 0], 0);
        assert.equal(await vpage.evaluate(() => remoteOwner.remoteInvert), false);
        assert.deepEqual((await readGrid(4, 1, [[0, 0], [1, 0], [2, 0], [3, 0]])).map((rgba) => rgba[0]),
          [0, 64, 128, 255], "toggle-off draws the LINEAR bytes");
        await viewerAction(vpage.locator("#invert"), "click");
        await waitByte(4, 1, [0, 0], 255);
        assert.equal(await vpage.evaluate(() => remoteOwner.remoteInvert), true);
        assert.deepEqual((await readGrid(4, 1, [[0, 0], [1, 0], [2, 0], [3, 0]])).map((rgba) => rgba[0]),
          [255, 191, 127, 0], "toggle-on restores the inverse bytes");
        console.log("AC20: MONOCHROME1 opens inverted and the toggle replaces the explicit shape both ways");
      }

      // AC21, PS3.3 C.7.6.3.1.5. The STORED index maps through the palette
      // decode side: entries (200, 100, 0) and (0, 50, 250) at indices 2
      // and 5, while the rescale slope 2 would send a modality index to the
      // black entries 4 and 10.
      {
        await show(PALETTE);
        const bytes = await readGrid(1, 2, [[0, 0], [0, 1]]);
        assert.deepEqual(bytes, [[200, 100, 0, 255], [0, 50, 250, 255]],
          "the palette entries at the stored indices 2 and 5");
        console.log("AC21: the palette maps the stored index, (200, 100, 0) and (0, 50, 250)");
      }

      // AC14, the image route's zero counters, read directly in the render
      // worker through its named probe while the drawn bytes are on screen.
      {
        const renderWorker = vpage.workers().find((worker) =>
          new URL(worker.url()).pathname === "/render-worker.js");
        assert.ok(renderWorker, "the image route's render worker is observable");
        const counters = await renderWorker.evaluate(() => self.__ocelliWorkerCounters());
        assert.deepEqual(counters, { adapterRequests: 0, webglContextAttempts: 0 },
          "the image route's render worker requests no adapter and attempts no WebGL2 context");
        // AC14, the declared source check: the worker script names
        // requestAdapter only inside the counted wrapper, once in its
        // comment and once as the counted call inside countedRequestAdapter.
        {
          const { readFileSync } = await import("node:fs");
          const lines = readFileSync(new URL("../../src/render-worker.js", import.meta.url), "utf8").split("\n");
          const sites = lines.map((line, at) => [at + 1, line])
            .filter(([, line]) => line.includes("requestAdapter"));
          assert.equal(sites.length, 2,
            `requestAdapter is named ${sites.length} times, not in one counted wrapper and its comment`);
          const wrapper = lines.findIndex((line) => line.includes("function countedRequestAdapter"));
          const counted = sites.find(([, line]) => line.includes("return navigator.gpu.requestAdapter"));
          assert.ok(wrapper >= 0 && counted && counted[0] > wrapper && counted[0] - wrapper <= 4,
            "the requestAdapter call site sits outside the counted wrapper");
        }
        console.log("AC14: the image route's render worker counters read zero in the worker");
      }

      // AC12's driver pin: five pointer events in one task join one batch,
      // and the batch leaves the page as one packed buffer, one commands
      // post, never one post per event.
      {
        await vpage.keyboard.press("w");
        const commandsBefore = await vpage.evaluate(() =>
          window.__f202V.outbound.filter((post) => post.kind === "commands").length);
        await vpage.evaluate(() => {
          const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
          const box = canvas.getBoundingClientRect();
          const x = box.left + box.width / 2, y = box.top + box.height / 2;
          const event = (type, dx, dy) => canvas.dispatchEvent(new PointerEvent(type, {
            bubbles: true, cancelable: true, pointerId: 1, isPrimary: true,
            clientX: x + dx, clientY: y + dy, buttons: type === "pointerup" ? 0 : 1 }));
          event("pointerdown", 0, 0);
          event("pointermove", 10, 0);
          event("pointermove", 20, 0);
          event("pointermove", 30, 0);
          event("pointerup", 30, 0);
        });
        await vpage.waitForFunction((before) =>
          window.__f202V.outbound.filter((post) => post.kind === "commands").length > before,
        commandsBefore, { timeout: 30000 });
        const commands = await vpage.evaluate((before) =>
          window.__f202V.outbound.filter((post) => post.kind === "commands").slice(before), commandsBefore);
        assert.equal(commands.length, 1,
          `five pointer events produced ${commands.length} command batches, not one`);
        assert.deepEqual(commands[0].transfers, ["ArrayBuffer"],
          "the batch left the page as one packed buffer, not a copy");
        console.log("AC12: five pointer events left the page as one packed command buffer");
      }

      // AC5: a command batch prepared before a close is not posted after
      // it. The page's own flush is held while a window batch is queued,
      // the display is closed, and the held batch is then offered to the
      // flush: no commands post and no publish may follow the close.
      {
        const commandsBefore = await vpage.evaluate(() =>
          window.__f202V.outbound.filter((post) => post.kind === "commands").length);
        await vpage.evaluate(() => {
          window.__f202V5 = { holding: false, pending: false, pair: null };
          const actual = remoteFlushBatch;
          window.remoteFlushBatch = (pair) => {
            if (!window.__f202V5.holding) return actual(pair);
            window.__f202V5.pending = true;
            if (pair.batch) window.__f202V5.pair = pair;
            return undefined;
          };
          window.__f202V5.holding = true;
        });
        const at = await vpage.locator(".cell.active .remote-wrap canvas").boundingBox();
        assert.ok(at, "the remote cell has a canvas to drag");
        await vpage.mouse.move(at.x + at.width / 2, at.y + at.height / 2);
        await vpage.mouse.down();
        await vpage.mouse.move(at.x + at.width / 2 + 40, at.y + at.height / 2 - 30, { steps: 4 });
        await vpage.mouse.up();
        await vpage.waitForFunction(() => window.__f202V5.pair !== null, null, { timeout: 8000 });
        const publishesBefore = await vpage.evaluate(() => window.__f202V.publishes);
        await vpage.click("#remote-local");
        await state(vpage, IDLE);
        await vpage.evaluate(() => { window.__f202V5.holding = false; });
        await vpage.evaluate(() => {
          if (window.__f202V5.pair) remoteFlushBatch(window.__f202V5.pair);
        });
        await vpage.evaluate(() => new Promise((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(resolve))));
        const after = await vpage.evaluate(() => ({
          publishes: window.__f202V.publishes,
          commands: window.__f202V.outbound.filter((post) => post.kind === "commands").length,
          owner: remoteOwner === null || remoteOwner === undefined ? null : remoteOwner.spawn
        }));
        assert.equal(after.commands, commandsBefore, "a held batch was posted after the close");
        assert.equal(after.publishes, publishesBefore, "a held batch published after the close");
        assert.equal(after.owner, null, "the close left an owner behind");
        console.log("AC5: the batch held across the close was neither posted nor published");
      }

      // AC30, later clauses: the lazy load happens at the first Display
      // only, as the glue script and the module it fetches, and no display
      // re-fetches either one.
      assert.equal(decodeRequests.length, 2,
        `the decode module was requested ${decodeRequests.length} times over six displays, not exactly the lazy glue and module pair`);
      assert.deepEqual([...new Set(decodeRequests)].sort(),
        ["/lib/ocelli-wasm-decode/ocelli_wasm.js", "/lib/ocelli-wasm-decode/ocelli_wasm_bg.wasm"],
        `the lazy load fetched ${JSON.stringify(decodeRequests)}`);
      assert.deepEqual(await vpage.evaluate(() => [...window.__f202V.decodeFrames]),
        [0, 0, 0, 0, 0, 0], "each display decoded its own first frame");

      // AC12, the exact outbound transfer set over the whole image route.
      {
        const snapshot = await vpage.waitForFunction(() => {
          const { outbound, terminated } = window.__f202V;
          return outbound.every(post => !post.localChecks || terminated.includes(post.worker)) &&
            { outbound, terminated };
        });
        let outbound;
        try { outbound = imageTransferTrace(await snapshot.jsonValue()); }
        finally { await snapshot.dispose(); }
        const decodeStages = outbound.filter((post) => post.role === "decode" && post.kind === "stage");
        const renderStages = outbound.filter((post) => post.role === "render" && post.kind === "stage");
        const commands = outbound.filter((post) => post.kind === "commands");
        assert.equal(decodeStages.length, 6, "one body stage per display");
        decodeStages.forEach((post, at) => {
          assert.deepEqual(post.transfers, at === 0 ? ["ArrayBuffer", "MessagePort"] : ["ArrayBuffer"],
            `decode stage ${at} transfers ${JSON.stringify(post.transfers)}`);
        });
        assert.equal(renderStages.length, 6, "one render stage per display");
        renderStages.forEach((post, at) => {
          assert.deepEqual(post.transfers, at === 0 ? ["OffscreenCanvas", "MessagePort"] : [],
            `render stage ${at} transfers ${JSON.stringify(post.transfers)}`);
        });
        assert.equal(outbound.filter((post) => post.transfers.includes("MessagePort")).length, 2,
          "exactly one MessagePort per worker end left the page");
        assert.equal(outbound.filter((post) => post.transfers.includes("OffscreenCanvas")).length, 1,
          "exactly one OffscreenCanvas left the page");
        assert.ok(commands.length > 0, "the route posted command batches");
        commands.forEach((post) => {
          assert.deepEqual(post.transfers, ["ArrayBuffer"],
            `a command batch transferred ${JSON.stringify(post.transfers)}`);
        });
        const other = outbound.filter((post) => post.kind !== "stage" && post.kind !== "commands"
          && post.transfers.length > 0);
        assert.deepEqual(other, [], "no other outbound post carried a transfer");
        const inboundBuffers = (await vpage.evaluate(() => window.__f202V.inbound))
          .filter((entry) => entry.buffer);
        assert.deepEqual(inboundBuffers, [], "an inbound message carried an ArrayBuffer or a view of one");
        // The port wrap's own half: the wrap is live, and no page-side port
        // post carried a transfer, so a frame relayed over a channel port
        // is impossible to miss here.
        const ports = await vpage.evaluate(() => ({ live: window.__f202V.portWrapLive,
          posts: window.__f202V.portPosts }));
        assert.equal(ports.live, true, "the MessagePort postMessage wrap never ran on this page");
        assert.ok(ports.posts.length >= 1 && ports.posts.every((post) => post.transfers.length === 0),
          `a page-side port post carried a transfer: ${JSON.stringify(ports.posts)}`);
        console.log(`AC12: the image route's outbound set is exact over ${decodeStages.length} stages and ${commands.length} batches`);
      }

      // F-247 AC22. The shutter covers the top row after palette lookup.
      // C.7.9 maps the visible index 5 to RGB 0, 50, 250, while the top
      // row receives the C.7.6.11 presentation value mapped to grey 128.
      {
        await show(SHUTTER_PALETTE);
        assert.deepEqual(await readGrid(1, 2, [[0, 0], [0, 1]]),
          [[128, 128, 128, 255], [0, 50, 250, 255]],
          "F-247 AC22: the remote shutter replaces the palette colour");
        console.log("F-247 AC22: the remote palette shutter draws grey 128");
      }

      // F-247 AC23. The MONOCHROME1 frame's left column is outside the
      // C.7.6.11 rectangle. The visible columns use AC20's LINEAR bytes.
      // Wait on a visible column so the assertion checks the mask after
      // the requested draw rather than waiting for it to become correct.
      {
        const points = [[0, 0], [1, 0], [2, 0], [3, 0]];
        await show(SHUTTER_MONO1);
        assert.deepEqual((await readGrid(4, 1, points)).map((rgba) => rgba[0]),
          [128, 191, 127, 0], "F-247 AC23: the shutter on the initial inverse draw");
        await maskReceipt?.paint(vpage);
        await viewerAction(vpage.locator("#invert"), "click");
        await waitByte(4, 1, [1, 0], 64);
        assert.deepEqual((await readGrid(4, 1, points)).map((rgba) => rgba[0]),
          [128, 64, 128, 255], "F-247 AC23: the shutter keeps its value after inversion is turned off");
        await maskReceipt?.paint(vpage);
        await viewerAction(vpage.locator("#invert"), "click");
        await waitByte(4, 1, [1, 0], 191);
        assert.deepEqual((await readGrid(4, 1, points)).map((rgba) => rgba[0]),
          [128, 191, 127, 0], "F-247 AC23: the shutter keeps its value after inversion is restored");
        await maskReceipt?.paint(vpage);
        if (maskReceipt) {
          await maskReceipt.reach(vpage);
          await viewerAction(vpage.locator("#toggle-overlays"), "click");
          await waitByte(4, 1, [0, 0], 255);
          await maskReceipt.paint(vpage);
          await viewerAction(vpage.locator("#toggle-overlays"), "click");
          await waitByte(4, 1, [0, 0], 128);
          await maskReceipt.paint(vpage);
        }
        console.log("F-247 AC23: the remote shutter keeps grey 128 across both inversion changes");
      }

      assert.deepEqual(vErrors, []);
      console.log("AC30: /lib/ocelli-wasm-decode loaded lazily, exactly once, with no re-fetch");
    } finally { await sliceV.close(); }

    // The unarmed page ignores the wrong-uid query flag: no arming
    // bootstrap, no flag list, so the query string arms nothing. The same
    // holds for the probe-adapter flag (review pass 1, N2): the unarmed
    // page displays a frame and the render worker's own counters still
    // read zero, so the flag armed no counted attempt.
    {
      const unarmedFlag = await newRemoteObservationPage(browser, { viewport: { width: 1100, height: 800 } });
      try {
        await unarmedFlag.goto(origin + "/?ocelli-test-wrong-uid");
        assert.equal(await unarmedFlag.evaluate(() =>
          window.__ocelliTestArming === undefined && window.__ocelliTestFlags === undefined), true,
          "the unarmed page armed from the wrong-uid query flag");
      } finally { await unarmedFlag.close(); }
      const unarmedProbe = await newRemoteObservationPage(browser, { viewport: { width: 1100, height: 800 } });
      try {
        await unarmedProbe.goto(origin + "/?ocelli-test-probe-adapter");
        assert.equal(await unarmedProbe.evaluate(() =>
          window.__ocelliTestArming === undefined && window.__ocelliTestFlags === undefined), true,
          "the unarmed page armed from the probe-adapter query flag");
        await unarmedProbe.click("#source-synthetic");
        await unarmedProbe.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
        await unarmedProbe.click("#source-dicomweb");
        await unarmedProbe.locator("#remote-list button", { hasText: STUDY }).click();
        await unarmedProbe.locator("#remote-list button", { hasText: SERIES }).click();
        await unarmedProbe.locator("#remote-list button", { hasText: A }).click();
        await state(unarmedProbe, FETCHED);
        await unarmedProbe.click("#remote-display");
        await state(unarmedProbe, SHOWN);
        await unarmedProbe.waitForFunction(() => remoteOwner?.publishedFrame === 0
          && remoteOwner?.publishedFacts !== null && remoteOwner?.publishedFacts !== undefined);
        const probeWorker = unarmedProbe.workers().find((worker) =>
          new URL(worker.url()).pathname === "/render-worker.js");
        assert.ok(probeWorker, "the unarmed probe page's render worker is observable");
        const counters = await probeWorker.evaluate(() => self.__ocelliWorkerCounters());
        assert.deepEqual(counters, { adapterRequests: 0, webglContextAttempts: 0 },
          `the unarmed probe page's counters read ${JSON.stringify(counters)}, not zero`);
      } finally { await unarmedProbe.close(); }
    }

    // AC3 and AC14's positive controls, over the same release binary with
    // the arming setting on its own relay, the way worker.mjs's trap cases
    // arm their page.
    // The armed server serves the trap-probe builds, not pkg-decode, so a
    // stale probe would judge older wasm: rebuild it the way worker.mjs does.
    for (const which of ["decode", "render"]) {
      const problem = ensureTrapProbe(which);
      if (problem) throw new Error(problem);
    }
    const armedNativePort = await freePort();
    const armedViewer = await startViewer(binary, { OCELLI_PORT: String(armedNativePort),
      OCELLI_TEST_ARMING: "1",
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url, OCELLI_VIEWER_WADO_URI_URL: upstream.url + "/wado" });
    const armedProxy = await relay(armedRelayPort, armedNativePort);
    let armedBrowser;
    try {
      const { chromium } = await loadPlaywright();
      armedBrowser = await chromium.launch();
      // AC3. The one-shot wrong-uid flag replaces the expected instance UID
      // in the stage arguments only, so the provider's receipt and the
      // native validation pass, and the decode route's triple check refuses
      // wrong-uid before decode. The staged body is the broken RLE
      // instance, whose codestream cannot decode, so an implementation that
      // decoded first would answer `decode`, never `wrong-uid`: the stage
      // sentence below pins the refusal before decode and the body that
      // fails decode is not what answers. The status names the code and the
      // previously drawn local frame is retained byte-identically. The flag
      // is one shot: the next Display stages the valid pair and shows it.
      const wrongPage = await newRemoteObservationPage(armedBrowser, { viewport: { width: 1100, height: 800 } });
      wrongPage.setDefaultTimeout(30000);
      const wrongErrors = [];
      wrongPage.on("pageerror", (error) => { wrongErrors.push(error.message); console.error("page error", error.message); });
      await wrongPage.goto(armedOrigin + "/?ocelli-test-wrong-uid");
      assert.equal(await wrongPage.evaluate(() => window.__ocelliTestArming === true
        && Array.isArray(window.__ocelliTestFlags)
        && window.__ocelliTestFlags.includes("ocelli-test-wrong-uid")), true,
        "the armed page did not take the wrong-uid flag");
      await wrongPage.click("#source-synthetic");
      await wrongPage.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
      const localSnapshot = () => wrongPage.evaluate(() => {
        const canvas = document.querySelector(".cell.active canvas.view");
        const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
        const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
        return [...ctx.getImageData(0, 0, canvas.width, canvas.height).data];
      });
      const localBefore = await localSnapshot();
      await wrongPage.click("#source-dicomweb");
      await wrongPage.locator("#remote-list button", { hasText: STUDY }).click();
      await wrongPage.locator("#remote-list button", { hasText: SERIES }).click();
      await wrongPage.locator("#remote-list button", { hasText: BROKEN_RLE }).click();
      await state(wrongPage, FETCHED);
      await wrongPage.click("#remote-display");
      // The stage refusal is the stage sentence, not the decode sentence:
      // an implementation that decoded first would answer through
      // "The remote frame could not be decoded. Code ...", so the stage
      // sentence is what pins the refusal before decode. The sentence now
      // names the decode route's own refusal code (review pass 1, D1), so
      // the case asserts `wrong-uid` by name and a malformed UID the
      // worker refuses under another name cannot pass for it.
      await state(wrongPage, "The remote instance could not be staged. wrong-uid.");
      assert.equal(await wrongPage.evaluate(() => activeViewport().remoteDisplayed), false,
        "the wrong-uid refusal left the cell remote");
      assert.deepEqual(await localSnapshot(), localBefore,
        "the wrong-uid refusal did not retain the previously drawn frame");
      // One shot: the flag is consumed, so the retry stages the real UID.
      await wrongPage.locator("#remote-list button", { hasText: B }).click();
      await state(wrongPage, FETCHED);
      await wrongPage.click("#remote-display");
      await state(wrongPage, SHOWN);
      assert.deepEqual(await wrongPage.evaluate(() => remoteOwner.publishedFacts.parseCount), 1);
      assert.deepEqual(wrongErrors, []);
      await wrongPage.close();
      console.log("AC3: the armed wrong-uid flag is refused at the stage, before decode, and retains the drawn frame");

      // AC14's positive control. The armed page sends probeAdapter once on
      // the render stage, the counted wrapper makes one real attempt, and
      // the worker's own counters read 1 and 0. The control does not need
      // an adapter to resolve.
      const probePage = await newRemoteObservationPage(armedBrowser, { viewport: { width: 1100, height: 800 } });
      probePage.setDefaultTimeout(30000);
      await probePage.goto(armedOrigin + "/?ocelli-test-probe-adapter");
      assert.equal(await probePage.evaluate(() => window.__ocelliTestArming === true
        && Array.isArray(window.__ocelliTestFlags)
        && window.__ocelliTestFlags.includes("ocelli-test-probe-adapter")), true,
        "the armed page did not take the probe-adapter flag");
      await probePage.click("#source-synthetic");
      await probePage.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
      await probePage.click("#source-dicomweb");
      await probePage.locator("#remote-list button", { hasText: STUDY }).click();
      await probePage.locator("#remote-list button", { hasText: SERIES }).click();
      await probePage.locator("#remote-list button", { hasText: A }).click();
      await state(probePage, FETCHED);
      await probePage.click("#remote-display");
      await state(probePage, SHOWN);
      await probePage.waitForFunction(() => remoteOwner?.publishedFrame === 0
        && remoteOwner?.publishedFacts !== null && remoteOwner?.publishedFacts !== undefined);
      const probeWorker = probePage.workers().find((worker) =>
        new URL(worker.url()).pathname === "/render-worker.js");
      assert.ok(probeWorker, "the armed route's render worker is observable");
      const counters = await probeWorker.evaluate(() => self.__ocelliWorkerCounters());
      assert.deepEqual(counters, { adapterRequests: 1, webglContextAttempts: 0 },
        `the armed probe's counters read ${JSON.stringify(counters)}, not one counted adapter attempt`);
      await probePage.close();
      console.log("AC14: the armed adapter probe moved one counted requestAdapter attempt");
    } finally {
      try { if (armedBrowser) await armedBrowser.close(); }
      finally {
        try { await armedProxy.close(); }
        finally { await stopViewer(armedViewer.child); }
      }
    }
    const summary = JSON.stringify({ scope: "actual normal workers and WASM, CPU canvas single and multiframe controls", observations });
    if (receipt) await receipt.finish(windowGestures, upstream.requests, summary);
    await maskReceipt?.finish(upstream.requests);
    const filterContext = await browser.newContext({ viewport: { width: 1440, height: 960 } });
    try { await remoteWindowFrames(filterContext, origin, null, binary); }
    finally { await filterContext.close(); }
    console.log(summary);
  } finally {
    try { if (browser) await browser.close(); }
    finally {
      try { if (proxy) await proxy.close(); }
      finally {
        try { if (viewer) await stopViewer(viewer.child); }
        finally { await upstream.close(); }
      }
    }
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
