// F-274, window link sends the numeric window. Desired-contract controls on
// synthetic bytes only, no patient attributes anywhere.
//
//   The floor is cornerstone3D 5.8.2's VOI synchronizer, which sends the
//   source's numeric range and never a place in a window list
//   (voiSyncCallback, `voiRange: range`). The pair is Window Center
//   (0028,1050) and Window Width (0028,1051), multi-valued, travelling in
//   file order, and the VOI LUT Function is (0028,1056). PS3.3
//   C.11.2.1.2 puts the window after any Modality LUT or Rescale, so the
//   copied pair names modality values and no rescale check belongs in the
//   copy. C.11.2.1.3.2 names LINEAR_EXACT. An automatic window is checked
//   under LINEAR_EXACT, which is the function the process applies to an
//   automatic window unless a request names another.
//   https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.2.html
//
//   The copy must never sync invert or geometry: the floor's stack viewports
//   report no invert change and carry no invert in the event, so a target
//   the user inverted keeps it, and rotation, flips and pan are not copied.
//
// Two arms live in this file.
//
//   Default, `node window-link.mjs`. A pure CPU selftest. It extracts the
//   actual `copyWindow` and `fileWindowNumbers` sources from the page in
//   this tree, runs them with the page's own helper functions in a `node:vm`
//   sandbox over controlled records, and derives every expectation from the
//   contract above, never from reading the implementation. Under F-280 the
//   copy routes through the one window-change entry point, so the contract
//   observes the per-target choices the copy builds for it, with the
//   entry-point call spied, and the source pins require the routed shape
//   (F-280 AC18). It also embeds
//   the pre-F-274 `copyWindow` body verbatim and shows it failing the same
//   contract semantically, which a missing-helper compile error could never
//   show, and it applies controlled wrong-index and wrong-function
//   mutations to the actual new source, watches each fail the named
//   control, and watches the restored source pass. This arm builds nothing,
//   launches nothing and acquires nothing.
//
//   Functional, `node window-link.mjs --browser --viewer /path/to/viewer`. Writes its
//   own folder of synthetic series, starts that explicitly supplied matched
//   binary with OCELLI_PORT=0, and observes real request and reply headers,
//   corner lines, viewport records and canvas pixels through a route journal
//   that records file/frame headers and can hold all preview, inspect and
//   region requests. Every viewer,
//   browser and route is released in a `finally` of its own.
//
// CPU controls qualify pure copy logic. Functional acceptance separately
// requires the actual native provider's frame-resolved fn in scan and inspect
// rows and an explicitly supplied matching release viewer. Unknown functions
// keep their pair rows with an empty fn, so the page refuses their copy.
// The remote-owner control is the one F-202 interaction this suite
// exercises, through a sandbox `remoteOwns`.

import { viewerAction } from "./viewer-tool.mjs";
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { accessSync, constants, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import vm from "node:vm";

import { startViewer, stopViewer, shortEl, longEl } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";

// The page's own top-level bindings read inside `page.evaluate` bodies,
// which run in the page and not in Node. The ones the shared ESLint block
// already grants are not relisted here.
/* global setLayout, setLink, seriesWindows */

// ---------------------------------------------------------------------------
// Synthetics.
// ---------------------------------------------------------------------------

function text(value) {
  const bytes = Buffer.from(String(value), "latin1");
  return bytes.length % 2 ? Buffer.concat([bytes, Buffer.from(" ")]) : bytes;
}

function uid(value) {
  const bytes = Buffer.from(String(value), "latin1");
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

function words(values) {
  return Buffer.concat(values.map(u16));
}

function item(content) {
  return Buffer.concat([u16(0xfffe), u16(0xe000), u32(content.length), content]);
}

function meta(sopClass, sop) {
  return Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(sopClass)),
    shortEl(0x0002, 0x0003, "UI", uid(sop)),
    shortEl(0x0002, 0x0010, "UI", uid("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.274")),
  ]);
}

function preamble(metaBody) {
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(metaBody.length)),
    metaBody,
  ]);
}

const CT_SOP = "1.2.840.10008.5.1.4.1.1.2";
const OT_SOP = "1.2.840.10008.5.1.4.1.1.7";
const ENHANCED_CT_SOP = "1.2.840.10008.5.1.4.1.1.2.1";

// Stored = HU + 1024: 224 is HU -800 and 1064 is HU 40, the window.mjs
// pattern, so a copied pair is checkable against its own modality values.
const MONO_PIXELS = (() => {
  const pixels = Buffer.alloc(32 * 32 * 2);
  for (let at = 0; at < 32 * 32; at += 1) pixels.writeUInt16LE(at % 32 < 16 ? 224 : 1064, at * 2);
  return pixels;
})();

/**
 * One 32 by 32 mono16 slice, explicit VR little endian. `centers` and
 * `widths` write the multi-valued Window Center and Width, `fn` the VOI LUT
 * Function, and `voiLut` a top-level VOI LUT Sequence instead of a window,
 * the plan's fixture D.
 */
function sliceFile({ sop, series, instance, modality, description, centers = null, widths = null, fn = null, voiLut = false }) {
  const sopClass = modality === "CT" ? CT_SOP : OT_SOP;
  const elements = [
    shortEl(0x0008, 0x0016, "UI", uid(sopClass)),
    shortEl(0x0008, 0x0018, "UI", uid(sop)),
    shortEl(0x0008, 0x0060, "CS", text(modality)),
    shortEl(0x0008, 0x103e, "LO", text(description)),
    shortEl(0x0020, 0x000e, "UI", uid(series)),
    shortEl(0x0020, 0x0011, "IS", text("1")),
    shortEl(0x0020, 0x0013, "IS", text(String(instance))),
    shortEl(0x0028, 0x0002, "US", u16(1)),
    shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2")),
    shortEl(0x0028, 0x0010, "US", u16(32)),
    shortEl(0x0028, 0x0011, "US", u16(32)),
    shortEl(0x0028, 0x0100, "US", u16(16)),
    shortEl(0x0028, 0x0101, "US", u16(16)),
    shortEl(0x0028, 0x0102, "US", u16(15)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
  ];
  if (centers != null && widths != null) {
    elements.push(shortEl(0x0028, 0x1050, "DS", text(centers)));
    elements.push(shortEl(0x0028, 0x1051, "DS", text(widths)));
    elements.push(shortEl(0x0028, 0x1052, "DS", text("-1024")));
    elements.push(shortEl(0x0028, 0x1053, "DS", text("1")));
  } else {
    elements.push(shortEl(0x0028, 0x1052, "DS", text("-1024")));
    elements.push(shortEl(0x0028, 0x1053, "DS", text("1")));
  }
  if (fn != null) elements.push(shortEl(0x0028, 0x1056, "CS", text(fn)));
  if (voiLut) {
    // PS3.3 C.11.2.1.1: one item, LUT Descriptor US 3, LUT Explanation LO,
    // LUT Data OW. Content is irrelevant to the copy, which must refuse
    // here because the record names no numeric pair.
    const lut = item(Buffer.concat([
      shortEl(0x0028, 0x3002, "US", words([2, 0, 16])),
      shortEl(0x0028, 0x3003, "LO", text("SYNTH")),
      longEl(0x0028, 0x3006, "OW", words([0, 65535])),
    ]));
    elements.push(longEl(0x0028, 0x3010, "SQ", lut));
  }
  elements.push(longEl(0x7fe0, 0x0010, "OW", MONO_PIXELS));
  return Buffer.concat([preamble(meta(sopClass, sop)), ...elements]);
}

/**
 * One enhanced CT multiframe with per-frame windows and a per-frame VOI LUT
 * Function inside each (0028,9132) item, and no top-level window and no
 * top-level (0028,1056), the plan's fixture P.
 */
function enhancedFile({ sop, series, frames }) {
  const shared = item(longEl(0x0028, 0x9145, "SQ", item(Buffer.concat([
    shortEl(0x0028, 0x1052, "DS", text("-1024")),
    shortEl(0x0028, 0x1053, "DS", text("1")),
  ]))));
  const perFrame = Buffer.concat(frames.map((win) => item(longEl(0x0028, 0x9132, "SQ", item(Buffer.concat([
    shortEl(0x0028, 0x1050, "DS", text(win.centers)),
    shortEl(0x0028, 0x1051, "DS", text(win.widths)),
    shortEl(0x0028, 0x1055, "LO", text(win.explanation)),
    shortEl(0x0028, 0x1056, "CS", text(win.fn)),
  ]))))));
  const elements = [
    shortEl(0x0008, 0x0016, "UI", uid(ENHANCED_CT_SOP)),
    shortEl(0x0008, 0x0018, "UI", uid(sop)),
    shortEl(0x0008, 0x0060, "CS", text("CT")),
    shortEl(0x0008, 0x103e, "LO", text("WL-P")),
    shortEl(0x0020, 0x000e, "UI", uid(series)),
    shortEl(0x0020, 0x0011, "IS", text("1")),
    shortEl(0x0020, 0x0013, "IS", text("1")),
    shortEl(0x0028, 0x0002, "US", u16(1)),
    shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2")),
    shortEl(0x0028, 0x0008, "IS", text(String(frames.length))),
    shortEl(0x0028, 0x0010, "US", u16(32)),
    shortEl(0x0028, 0x0011, "US", u16(32)),
    shortEl(0x0028, 0x0100, "US", u16(16)),
    shortEl(0x0028, 0x0101, "US", u16(16)),
    shortEl(0x0028, 0x0102, "US", u16(15)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
    longEl(0x5200, 0x9229, "SQ", shared),
    longEl(0x5200, 0x9230, "SQ", perFrame),
    longEl(0x7fe0, 0x0010, "OW", Buffer.concat(frames.map(() => MONO_PIXELS))),
  ];
  return Buffer.concat([preamble(meta(ENHANCED_CT_SOP, sop)), ...elements]);
}

/** One RGB interleaved file, in the style of colour.mjs's rgb-interleaved. */
function rgbFile({ sop, series }) {
  const elements = [
    shortEl(0x0008, 0x0016, "UI", uid(OT_SOP)),
    shortEl(0x0008, 0x0018, "UI", uid(sop)),
    shortEl(0x0008, 0x0060, "CS", text("OT")),
    shortEl(0x0008, 0x103e, "LO", text("WL-R")),
    shortEl(0x0020, 0x000e, "UI", uid(series)),
    shortEl(0x0020, 0x0011, "IS", text("1")),
    shortEl(0x0020, 0x0013, "IS", text("1")),
    shortEl(0x0028, 0x0002, "US", u16(3)),
    shortEl(0x0028, 0x0004, "CS", text("RGB")),
    shortEl(0x0028, 0x0006, "US", u16(0)),
    shortEl(0x0028, 0x0010, "US", u16(1)),
    shortEl(0x0028, 0x0011, "US", u16(2)),
    shortEl(0x0028, 0x0100, "US", u16(8)),
    shortEl(0x0028, 0x0101, "US", u16(8)),
    shortEl(0x0028, 0x0102, "US", u16(7)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
    // Deliberately nonsensical colour VOI, ignored at initial display.
    shortEl(0x0028, 0x1050, "DS", text("500")),
    shortEl(0x0028, 0x1051, "DS", text("10")),
    shortEl(0x0028, 0x1056, "CS", text("SIGMOID")),
    longEl(0x7fe0, 0x0010, "OB", Buffer.from([10, 20, 30, 200, 100, 50])),
  ];
  return Buffer.concat([preamble(meta(OT_SOP, sop)), ...elements]);
}

const A_WINDOWS = [
  { center: 40, width: 400, label: "Window 1", fn: "LINEAR_EXACT" },
  { center: 200, width: 1000, label: "Window 2", fn: "LINEAR_EXACT" },
];
const B_WINDOWS = [
  { center: 100, width: 300, label: "Window 1", fn: "SIGMOID" },
  { center: 30, width: 80, label: "Window 2", fn: "SIGMOID" },
];

/** The fixture series of the plan, one file per series, one folder per case. */
export function fixtureFolders(scratch) {
  const folders = {};
  const make = (name, entries) => {
    const directory = join(scratch, name);
    mkdirSync(directory);
    entries.forEach((entry, index) => writeFileSync(join(directory, `${entry.name}.dcm`), entry.bytes(index)));
    folders[name] = directory;
  };
  make("pair", [
    { name: "WL-A", bytes: () => sliceFile({ sop: "2.25.27401", series: "2.25.274101", instance: 1, modality: "CT", description: "WL-A", centers: "40\\200", widths: "400\\1000", fn: "LINEAR_EXACT" }) },
    { name: "WL-B", bytes: () => sliceFile({ sop: "2.25.27402", series: "2.25.274102", instance: 1, modality: "CT", description: "WL-B", centers: "100\\30", widths: "300\\80", fn: "SIGMOID" }) },
  ]);
  make("resetHeld", [
    // F-280 round-2 ruling D9's named synthetic: one series whose slices
    // carry LINEAR 40 over 400 and SIGMOID 100 over 300, so a Reset trial
    // held across the image move commits on the moved image and the copy
    // reads the new image's file pair and function.
    { name: "WL-R0", bytes: () => sliceFile({ sop: "2.25.27407", series: "2.25.274107", instance: 1, modality: "CT", description: "WL-R", centers: "40", widths: "400", fn: "LINEAR" }) },
    { name: "WL-R1", bytes: () => sliceFile({ sop: "2.25.27408", series: "2.25.274107", instance: 2, modality: "CT", description: "WL-R", centers: "100", widths: "300", fn: "SIGMOID" }) },
  ]);
  make("auto", [
    { name: "WL-A2", bytes: () => sliceFile({ sop: "2.25.27403", series: "2.25.274103", instance: 1, modality: "MR", description: "WL-A2" }) },
    { name: "WL-B", bytes: () => sliceFile({ sop: "2.25.27402", series: "2.25.274102", instance: 1, modality: "CT", description: "WL-B", centers: "100\\30", widths: "300\\80", fn: "SIGMOID" }) },
  ]);
  make("cross", [
    { name: "WL-A", bytes: () => sliceFile({ sop: "2.25.27401", series: "2.25.274101", instance: 1, modality: "CT", description: "WL-A", centers: "40\\200", widths: "400\\1000", fn: "LINEAR_EXACT" }) },
    { name: "WL-C", bytes: () => sliceFile({ sop: "2.25.27404", series: "2.25.274104", instance: 1, modality: "MR", description: "WL-C", centers: "500", widths: "1000" }) },
    { name: "WL-D", bytes: () => sliceFile({ sop: "2.25.27405", series: "2.25.274105", instance: 1, modality: "CT", description: "WL-D", voiLut: true }) },
    { name: "WL-P", bytes: () => enhancedFile({
      sop: "2.25.27406",
      series: "2.25.274106",
      frames: [
        { centers: "40", widths: "400", explanation: "F0", fn: "LINEAR_EXACT" },
        { centers: "200", widths: "1000", explanation: "F1", fn: "SIGMOID" },
      ],
    }) },
  ]);
  make("kind", [
    { name: "WL-A", bytes: () => sliceFile({ sop: "2.25.27401", series: "2.25.274101", instance: 1, modality: "CT", description: "WL-A", centers: "40\\200", widths: "400\\1000", fn: "LINEAR_EXACT" }) },
    { name: "WL-R", bytes: () => rgbFile({ sop: "2.25.27407", series: "2.25.274107" }) },
  ]);
  make("preset", [
    { name: "WL-A", bytes: () => sliceFile({ sop: "2.25.27401", series: "2.25.274101", instance: 1, modality: "CT", description: "WL-A", centers: "40\\200", widths: "400\\1000", fn: "LINEAR_EXACT" }) },
    { name: "WL-B", bytes: () => sliceFile({ sop: "2.25.27402", series: "2.25.274102", instance: 1, modality: "CT", description: "WL-B", centers: "100\\30", widths: "300\\80", fn: "SIGMOID" }) },
    { name: "WL-C", bytes: () => sliceFile({ sop: "2.25.27404", series: "2.25.274104", instance: 1, modality: "MR", description: "WL-C", centers: "500", widths: "1000" }) },
  ]);
  make("refuse", [
    { name: "WL-A", bytes: () => sliceFile({ sop: "2.25.27401", series: "2.25.274101", instance: 1, modality: "CT", description: "WL-A", centers: "40\\200", widths: "400\\1000", fn: "LINEAR_EXACT" }) },
    { name: "WL-D", bytes: () => sliceFile({ sop: "2.25.27405", series: "2.25.274105", instance: 1, modality: "CT", description: "WL-D", voiLut: true }) },
  ]);
  make("frame", [
    { name: "WL-P", bytes: () => enhancedFile({
      sop: "2.25.27406",
      series: "2.25.274106",
      frames: [
        { centers: "40", widths: "400", explanation: "F0", fn: "LINEAR_EXACT" },
        { centers: "200", widths: "1000", explanation: "F1", fn: "SIGMOID" },
      ],
    }) },
    { name: "WL-A", bytes: () => sliceFile({ sop: "2.25.27401", series: "2.25.274101", instance: 1, modality: "CT", description: "WL-A", centers: "40\\200", widths: "400\\1000", fn: "LINEAR_EXACT" }) },
  ]);
  return folders;
}

// ---------------------------------------------------------------------------
// Synthetic verification, pure CPU. The bytes are parsed back here, so the
// fixtures are checked against what this suite intended to write and not
// against what a viewer later makes of them.
// ---------------------------------------------------------------------------

const LONG_VRS = new Set(["OB", "OW", "OF", "SQ", "UT", "UN"]);

function* elements(bytes, start, end) {
  let at = start;
  while (at + 8 <= end) {
    const group = bytes.readUInt16LE(at);
    const element = bytes.readUInt16LE(at + 2);
    const vr = bytes.toString("ascii", at + 4, at + 6);
    let value;
    let next;
    if (LONG_VRS.has(vr)) {
      const length = bytes.readUInt32LE(at + 8);
      value = bytes.subarray(at + 12, at + 12 + length);
      next = at + 12 + length;
    } else {
      const length = bytes.readUInt16LE(at + 6);
      value = bytes.subarray(at + 8, at + 8 + length);
      next = at + 8 + length;
    }
    yield { group, element, vr, value };
    at = next;
  }
}

function datasetOf(bytes) {
  if (bytes.toString("ascii", 128, 132) !== "DICM") throw new Error("synthetic has no DICM preamble");
  const metaLength = bytes.readUInt32LE(132 + 8);
  return { start: 132 + 12 + metaLength, end: bytes.length };
}

function topElements(bytes) {
  const { start, end } = datasetOf(bytes);
  return Array.from(elements(bytes, start, end));
}

function valueText(value) {
  return value.toString("latin1").replace(/[ \0]+$/, "");
}

function sqItems(value) {
  const items = [];
  let at = 0;
  while (at + 8 <= value.length) {
    if (value.readUInt16LE(at) !== 0xfffe || value.readUInt16LE(at + 2) !== 0xe000) throw new Error("synthetic sequence is not item encoded");
    const length = value.readUInt32LE(at + 4);
    items.push(value.subarray(at + 8, at + 8 + length));
    at = at + 8 + length;
  }
  return items;
}

function byTag(list, group, element) {
  return list.find((entry) => entry.group === group && entry.element === element) || null;
}

/** Every structural claim the fixtures must satisfy, as problems. */
export function fixtureProblems(folders, scratch) {
  const problems = [];
  const read = (folder, name) => readFileSync(join(scratch, folder, `${name}.dcm`));
  const want = (where, got, expected) => {
    if (got !== expected) problems.push(`${where}: read ${JSON.stringify(got)}, wanted ${JSON.stringify(expected)}`);
  };
  // File meta and dataset must name the same synthetic storage class.
  for (const [folder, names] of Object.entries({ pair: ["WL-A", "WL-B"], auto: ["WL-A2", "WL-B"], cross: ["WL-A", "WL-C", "WL-D", "WL-P"], kind: ["WL-A", "WL-R"], preset: ["WL-A", "WL-B", "WL-C"], refuse: ["WL-A", "WL-D"], frame: ["WL-P", "WL-A"] })) {
    for (const name of names) {
      const bytes = read(folder, name);
      const all = Array.from(elements(bytes, 132, bytes.length));
      want(`${folder}/${name} SOP class identity`, valueText(byTag(all, 0x0002, 0x0002).value), valueText(byTag(all, 0x0008, 0x0016).value));
    }
  }
  const a = topElements(read("pair", "WL-A"));
  want("WL-A center", valueText(byTag(a, 0x0028, 0x1050).value), "40\\200");
  want("WL-A width", valueText(byTag(a, 0x0028, 0x1051).value), "400\\1000");
  want("WL-A fn", valueText(byTag(a, 0x0028, 0x1056).value), "LINEAR_EXACT");
  if (byTag(a, 0x0028, 0x1055)) problems.push("WL-A: carries an explanation, wanted plain Window 1 and Window 2 labels");
  const b = topElements(read("pair", "WL-B"));
  want("WL-B fn", valueText(byTag(b, 0x0028, 0x1056).value), "SIGMOID");
  const a2 = topElements(read("auto", "WL-A2"));
  if (byTag(a2, 0x0028, 0x1050) || byTag(a2, 0x0028, 0x1056) || byTag(a2, 0x0028, 0x3010)) {
    problems.push("WL-A2: carries a window, a function or a VOI LUT Sequence, wanted auto eligible");
  }
  const c = topElements(read("cross", "WL-C"));
  want("WL-C center", valueText(byTag(c, 0x0028, 0x1050).value), "500");
  want("WL-C width", valueText(byTag(c, 0x0028, 0x1051).value), "1000");
  if (byTag(c, 0x0028, 0x1056)) problems.push("WL-C: carries a VOI LUT Function, wanted none");
  const d = topElements(read("cross", "WL-D"));
  if (byTag(d, 0x0028, 0x1050)) problems.push("WL-D: carries a Window Center, wanted a VOI LUT Sequence only");
  const lut = byTag(d, 0x0028, 0x3010);
  if (!lut) problems.push("WL-D: no top-level VOI LUT Sequence");
  else {
    const items = sqItems(lut.value);
    if (items.length !== 1) problems.push(`WL-D: the VOI LUT Sequence has ${items.length} items, wanted 1`);
    else {
      const entry = Array.from(elements(items[0], 0, items[0].length));
      const descriptor = byTag(entry, 0x0028, 0x3002);
      if (!descriptor) problems.push("WL-D: the VOI LUT item has no LUT Descriptor");
      else want("WL-D descriptor", Array.from({ length: descriptor.value.length / 2 }, (_, at) => descriptor.value.readUInt16LE(at * 2)).join(","), "2,0,16");
    }
  }
  const p = topElements(read("cross", "WL-P"));
  if (byTag(p, 0x0028, 0x1050) || byTag(p, 0x0028, 0x1056)) problems.push("WL-P: carries a top-level window or function, wanted per frame only");
  want("WL-P frames", valueText(byTag(p, 0x0028, 0x0008).value), "2");
  const functional = byTag(p, 0x5200, 0x9230);
  if (!functional) problems.push("WL-P: no per-frame functional groups sequence");
  else {
    const frames = sqItems(functional.value);
    if (frames.length !== 2) problems.push(`WL-P: ${frames.length} per-frame items, wanted 2`);
    const wantFrame = (at, centers, fn) => {
      if (frames.length <= at) return;
      const groups = Array.from(elements(frames[at], 0, frames[at].length));
      const item9132 = byTag(groups, 0x0028, 0x9132);
      if (!item9132) {
        problems.push(`WL-P frame ${at}: no (0028,9132) item`);
        return;
      }
      const rows = sqItems(item9132.value);
      if (rows.length !== 1) {
        problems.push(`WL-P frame ${at}: ${rows.length} window rows, wanted 1`);
        return;
      }
      const fields = Array.from(elements(rows[0], 0, rows[0].length));
      want(`WL-P frame ${at} center`, valueText(byTag(fields, 0x0028, 0x1050).value), centers);
      want(`WL-P frame ${at} fn`, valueText(byTag(fields, 0x0028, 0x1056).value), fn);
    };
    wantFrame(0, "40", "LINEAR_EXACT");
    wantFrame(1, "200", "SIGMOID");
  }
  const r = topElements(read("kind", "WL-R"));
  want("WL-R samples", String(r ? byTag(r, 0x0028, 0x0002).value.readUInt16LE(0) : -1), "3");
  want("WL-R columns", String(r ? byTag(r, 0x0028, 0x0011).value.readUInt16LE(0) : -1), "2");
  return problems;
}

// ---------------------------------------------------------------------------
// CPU selftest: the page's own functions against the desired contract.
// ---------------------------------------------------------------------------

const PAGE_PATH = fileURLToPath(new URL("../../src/page.html", import.meta.url));

function extractFunction(pageText, name) {
  const marker = `function ${name}(`;
  const at = pageText.indexOf(marker);
  if (at < 0) throw new Error(`page.html has no function ${name}`);
  let depth = 0;
  let started = false;
  for (let cursor = pageText.indexOf("{", at); cursor < pageText.length; cursor += 1) {
    const character = pageText[cursor];
    if (character === "{") {
      depth += 1;
      started = true;
    } else if (character === "}") {
      depth -= 1;
      if (started && depth === 0) return pageText.slice(at, cursor + 1);
    }
  }
  throw new Error(`function ${name} never closes`);
}

// The pre-F-274 `copyWindow` executable statements from the reviewed base
// tree, with comments omitted, so the semantic RED below runs the code that actually
// shipped and not a paraphrase of it.
const OLD_COPY_WINDOW = `function copyWindow(source) {
  if (!links.window || source.cell !== activeCell) return;
  const image = currentImage(source);
  if (!image || !drawable(image.info)) return;
  const win = source.overrideWindow;
  const preset = win ? null : source.activePreset;
  const index = win || preset ? 0 : (source.windowIndex || 0);
  for (const vp of shownViewports()) {
    if (vp === source) continue;
    const target = currentImage(vp);
    if (!target || !drawable(target.info) || Boolean(target.info.colour) !== Boolean(image.info.colour)) continue;
    if (preset && !presetOffered(target, preset)) continue;
    vp.overrideWindow = win ? { center: win.center, width: win.width, fn: win.fn, from: win.from } : null;
    vp.activePreset = preset;
    vp.windowIndex = index;
    vp.windowChoice = (vp.windowChoice || 0) + 1;
    vp.draftWindow = null;
    showIndex(vp, vp.viewIndex);
  }
}`;

const HELPERS = ["drawable", "windowInfo", "windowsKnown", "effectiveIndex", "autoEligible", "presetOffered", "knownFunction"];

/** Build the page's own functions in a sandbox over the given page state. */
function makeFunctions(pageText, copySource, fileSource) {
  const state = {
    viewports: [],
    images: new Map(),
    seriesWindows: new Map(),
    calls: [],
    // F-280. The routed copy commits each target through the entry point,
    // so the contract observes the calls the copy builds, never a written
    // field. `calls` stays the showIndex spy the pre-F-280 body uses.
    copied: [],
    remote: new Set(),
  };
  const sandbox = {
    links: { window: true },
    activeCell: 0,
    viewports: state.viewports,
    seriesWindows: state.seriesWindows,
    currentImage: (vp) => state.images.get(vp.seriesKey) || null,
    // F-202. The page refuses a copy to or from a cell a remote frame owns.
    // A case marks a cell remote through state.remote.
    remoteOwns: (vp) => state.remote.has(vp.cell),
    shownViewports: () => state.viewports,
    showIndex: (vp, next) => state.calls.push({ cell: vp.cell, next }),
    // F-280 AC18. The routed per-target commit. The spy records and does
    // not execute the entry point, whose own commit rule the window suite
    // holds; this contract owns what the copy BUILDS per target.
    chooseWindow: (vp, next, options) => state.copied.push({ cell: vp.cell, next, options }),
  };
  const body = HELPERS.map((name) => extractFunction(pageText, name)).join("\n\n")
    + "\n\n" + fileSource + "\n\n" + copySource + "\n\n({ copyWindow, fileWindowNumbers });";
  const fns = vm.runInNewContext(body, sandbox, { filename: "page.html[extracted functions]" });
  return { state, fns };
}

function viewportRecord(cell, seriesKey, extra = {}) {
  return {
    cell,
    seriesKey,
    viewIndex: 0,
    overrideWindow: null,
    activePreset: null,
    windowIndex: 0,
    invert: false,
    rotation: 0,
    flipH: false,
    flipV: false,
    panX: 0,
    panY: 0,
    draftWindow: null,
    windowChoice: 0,
    shownWindow: null,
    ...extra,
  };
}

function monoInfo(spec = {}) {
  return {
    monochrome: true,
    colour: false,
    windows: spec.windows || [],
    presets: spec.presets || [],
    voiLuts: spec.voiLuts || [],
    windowsPerFrame: Boolean(spec.windowsPerFrame),
    // The scan's top-level attribute. The copy must read the row's fn, never
    // this, so the fixture carries a decoy that would make a wrong reader pass.
    windowFunction: spec.topFunction || "",
  };
}

function pair(center, width, fn, from) {
  return { center, width, fn, from };
}

const PRIOR_OVERRIDE = pair(11, 22, "LINEAR", "manual");

/**
 * Every desired-contract control. Each names the wrong implementation it
 * rejects, and every expectation is written from the plan's oracle and
 * PS3.3, never from the current page.
 */
function contractProblems(fns, state) {
  const problems = [];
  const fail = (id, message) => problems.push({ id, message });
  const target = () => state.viewports[1];
  const source = () => state.viewports[0];
  // F-280. The routed copy writes no window field of its own, so the
  // contract observes the per-target calls the copy builds for the entry
  // point. Each names the wrong implementation it rejects.
  const copiesTo = (cell) => state.copied.filter((call) => call.cell === cell);
  const oneCopy = (id, cell) => {
    const sent = copiesTo(cell);
    if (sent.length !== 1) {
      fail(id, `the copy made ${sent.length} entry-point calls for cell ${cell}, wanted exactly one: ${JSON.stringify(sent)}`);
      return null;
    }
    return sent[0];
  };
  // A routed override copy carries the source's pair and function verbatim
  // with F-279's from manual, and nothing beside the window (D7).
  const isManualOverride = (next, center, width, fn) => Boolean(next && next.override
    && next.override.center === center && next.override.width === width
    && next.override.fn === fn && next.override.from === "manual"
    && next.preset === undefined && next.index === undefined);
  const fresh = (spec, other = "B") => {
    state.viewports.length = 0;
    state.images.clear();
    state.seriesWindows.clear();
    state.calls.length = 0;
    state.copied.length = 0;
    state.remote.clear();
    state.images.set("A", { seriesKey: "A", frame: spec.frame || 0, info: spec.info || monoInfo({ windows: A_WINDOWS }), frameWindows: spec.frameWindows || null });
    state.images.set(other, { seriesKey: other, frame: 0, info: monoInfo({ windows: spec.otherWindows == null ? B_WINDOWS : spec.otherWindows }), frameWindows: null });
    state.viewports.push(viewportRecord(0, "A", spec.source || {}), viewportRecord(1, other, spec.other || {}));
    if (spec.seriesEntry) state.seriesWindows.set("A", spec.seriesEntry);
    return { source: state.viewports[0], target: state.viewports[1] };
  };

  // Different stored pair lists, and the selected nonzero source pair.
  // Wrong implementation rejected: the index copy, which sends a place in
  // the list and makes the target read its own slot, so linked series whose
  // files carry different windows show different values.
  {
    // fresh(), like every block below. contractProblems runs again over the
    // same state object in the selftest's restored check, and this block's
    // manual setup left the previous run's viewports and recorded calls in
    // place, so the rerun counted leftovers as page defects.
    fresh({});
    fns.copyWindow(source());
    const call = oneCopy("numeric-pair", 1);
    if (call) {
      if (!isManualOverride(call.next, 40, 400, "LINEAR_EXACT")) {
        fail("numeric-pair", `the file state copy built ${JSON.stringify(call.next)}, wanted the source's pair 40 over 400 LINEAR_EXACT with from manual`);
      }
      if (call.options && call.options.propagate !== false) {
        fail("numeric-pair", "the per-target call did not pass propagate: false, so the copy could recurse");
      }
    }
    if (target().overrideWindow !== null || target().activePreset !== null || target().windowIndex !== 0 || target().windowChoice !== 0) {
      fail("numeric-pair", `the routed body wrote window state directly: ${JSON.stringify({ override: target().overrideWindow, preset: target().activePreset, index: target().windowIndex, choice: target().windowChoice })}`);
    }
    state.copied.length = 0;
    source().windowIndex = 1;
    fns.copyWindow(source());
    const selected = oneCopy("numeric-pair", 1);
    if (selected && !isManualOverride(selected.next, 200, 1000, "LINEAR_EXACT")) {
      fail("numeric-pair", `the selected nonzero pair copied ${JSON.stringify(selected.next)}, wanted centre 200 width 1000`);
    }
    // AC18, D10. The captured active cell is the copy's guard: a false
    // capture, as a focus change between gesture and reply produces, sends
    // nothing.
    state.copied.length = 0;
    fns.copyWindow(source(), false);
    if (copiesTo(1).length) fail("numeric-pair", "a copy ran although the captured active cell was false");
  }

  // LINEAR_EXACT pooled auto strings. Wrong implementation rejected: an
  // index copy, which leaves the target in its own file window state, and a
  // Number round-trip, which would not travel the text verbatim.
  {
    const views = fresh({ info: monoInfo({}), seriesEntry: { center: "37.5", width: "320" } });
    views.source.seriesKey = "A";
    fns.copyWindow(views.source);
    const call = oneCopy("auto-row", 1);
    if (call && !isManualOverride(call.next, "37.5", "320", "LINEAR_EXACT")) {
      fail("auto-row", `the auto copy built ${JSON.stringify(call.next)}, wanted the series entry text verbatim under LINEAR_EXACT`);
    }
  }

  // The record's function, not the drawn one. Wrong implementation
  // rejected: a copy that reads shownWindow, which under a dropped cache
  // still carries the previous state's function, here a preset's LINEAR
  // against the file's LINEAR_EXACT.
  {
    const views = fresh({ info: monoInfo({ windows: [{ center: 40, width: 400, label: "Window 1", fn: "LINEAR_EXACT" }] }), source: { shownWindow: { center: 40, width: 400, fn: "LINEAR", auto: "none" } } });
    fns.copyWindow(views.source);
    const call = oneCopy("record-not-drawn", 1);
    // Review pass 2, N5. The sibling blocks require the whole manual
    // override shape, so a copy that sent an index or a preset fails here
    // too, not only one with the wrong function.
    if (call && !isManualOverride(call.next, 40, 400, "LINEAR_EXACT")) {
      fail("record-not-drawn", `the copy built ${JSON.stringify(call.next)}, wanted the record's pair 40 over 400 LINEAR_EXACT with from manual, not the drawn LINEAR`);
    }
  }

  // The per-frame row's pair and function. Wrong implementation rejected:
  // reading the scan's top-level (0028,1056) attribute, which the fixture
  // carries as a decoy, or frame 0's entry, or an index.
  {
    const views = fresh({
      frame: 1,
      windowsPerFrame: true,
      topFunction: "LINEAR_EXACT",
      info: monoInfo({ windowsPerFrame: true, topFunction: "LINEAR_EXACT", windows: [{ center: 40, width: 400, label: "Window 1", fn: "LINEAR_EXACT" }] }),
      frameWindows: { windows: [{ center: 200, width: 1000, label: "Window 1", fn: "SIGMOID" }], voiLuts: [] },
    });
    fns.copyWindow(views.source);
    const call = oneCopy("per-frame-row", 1);
    if (call && !isManualOverride(call.next, 200, 1000, "SIGMOID")) {
      fail("per-frame-row", `the per-frame copy built ${JSON.stringify(call.next)}, wanted frame 1's centre 200 width 1000 SIGMOID from the rows`);
    }
  }

  // A record that names no pair sends nothing. Wrong implementation
  // rejected: sending the source's last drawn window, or an index, or
  // clearing the target's copied override.
  for (const [why, spec] of [
    ["a VOI LUT Sequence with no Window Center", { info: monoInfo({ voiLuts: [{ label: "LUT" }] }) }],
    ["an auto eligible image with no series entry", { info: monoInfo({}) }],
    ["a per-frame frame whose list has not answered", { frame: 1, windowsPerFrame: true, info: monoInfo({ windowsPerFrame: true }) }],
  ]) {
    const views = fresh({ ...spec, other: { overrideWindow: PRIOR_OVERRIDE, windowChoice: 5 } });
    fns.copyWindow(views.source);
    if (copiesTo(1).length) {
      fail("refuse-preserves", `a source that cannot name a pair (${why}) made ${copiesTo(1).length} entry-point calls: ${JSON.stringify(copiesTo(1))}`);
    }
    const after = views.target.overrideWindow;
    if (!after || after.center !== PRIOR_OVERRIDE.center || after.width !== PRIOR_OVERRIDE.width || after.fn !== PRIOR_OVERRIDE.fn) {
      fail("refuse-preserves", `a source that cannot name a pair (${why}) left the target at ${JSON.stringify(after)}, wanted its prior window kept`);
    }
    if (views.target.windowChoice !== 5) {
      fail("refuse-preserves", `a skipped copy (${why}) moved the target's windowChoice`);
    }
    if (why === "an auto eligible image with no series entry" && fns.fileWindowNumbers) {
      const image = state.images.get("A");
      if (fns.fileWindowNumbers(image, views.source) !== null) {
        fail("refuse-preserves", "fileWindowNumbers named a pair for an auto image with no series entry");
      }
    }
  }

  // An unknown (0028,1056) arrives as an empty fn. Wrong implementation
  // rejected: resolving the empty fn through knownFunction and sending
  // LINEAR for a source the process itself refuses at draw.
  {
    const views = fresh({ info: monoInfo({ windows: [{ center: 40, width: 400, label: "Window 1", fn: "" }] }) });
    const image = state.images.get("A");
    if (fns.fileWindowNumbers(image, views.source) !== null) {
      fail("empty-fn-refused", "fileWindowNumbers named a pair for a row whose fn is empty");
    }
    fns.copyWindow(views.source);
    if (copiesTo(1).length) {
      fail("empty-fn-refused", `the copy called the entry point for an unknown function: ${JSON.stringify(copiesTo(1))}`);
    }
  }

  // A colour source in the file state copies the state, so a Reset clears a
  // copied drag override. Wrong implementation rejected: a refuse branch
  // that absorbs the colour state copy, which leaves the drag override
  // standing after a colour Reset.
  {
    const colourInfo = { monochrome: false, colour: true, windows: [], presets: [], voiLuts: [] };
    const views = fresh({ info: colourInfo, other: { overrideWindow: PRIOR_OVERRIDE } });
    state.images.get("B").info = colourInfo;
    fns.copyWindow(views.source);
    const call = oneCopy("colour-state-copy", 1);
    if (call && (call.next.index !== 0 || call.next.override !== undefined || call.next.preset !== undefined)) {
      fail("colour-state-copy", `the colour state copy built ${JSON.stringify(call.next)}, wanted the { index: 0 } state copy`);
    }
  }

  // The kind guard. Wrong implementation rejected: dropping the same kind
  // guard, or a modality check in its place.
  {
    const colourInfo = { monochrome: false, colour: true, windows: [], presets: [], voiLuts: [] };
    const views = fresh({ other: { overrideWindow: PRIOR_OVERRIDE, windowChoice: 3 } });
    state.images.get("B").info = colourInfo;
    fns.copyWindow(views.source);
    if (copiesTo(1).length) fail("kind-guard", "a monochrome source copied into a colour target");
    if (views.target.windowChoice !== 3) fail("kind-guard", "a skipped target's windowChoice moved");
  }

  // Preset availability. Wrong implementation rejected: sending the preset
  // token where the local process does not offer it, or a numeric preset
  // copy that bypasses the offered gate. The routed copy of a preset source
  // sends the token itself (F-280 AC18), never numbers.
  {
    const views = fresh({
      info: monoInfo({ windows: A_WINDOWS, presets: [{ token: "lung", name: "Lung", center: -600, width: 1500 }] }),
      source: { activePreset: "lung" },
      otherWindows: B_WINDOWS,
    });
    state.images.get("B").info.presets = [{ token: "lung", name: "Lung", center: -600, width: 1500 }];
    fns.copyWindow(views.source);
    const call = oneCopy("preset-gate", 1);
    if (call && (call.next.preset !== "lung" || call.next.override !== undefined || call.next.index !== undefined)) {
      fail("preset-gate", `the offered target was sent ${JSON.stringify(call.next)}, wanted the preset token`);
    }
    state.images.get("B").info.presets = [];
    state.copied.length = 0;
    views.target.windowChoice = 7;
    fns.copyWindow(views.source);
    if (copiesTo(1).length || views.target.windowChoice !== 7) {
      fail("preset-gate", "a preset was sent where the local process does not offer it");
    }
  }

  // F-202. A remote frame owning the source or a target keeps the window
  // link away from that cell. Wrong implementation rejected: a copy that
  // reaches a remote-owned target, or one that reads a remote-owned source.
  {
    const spec = { source: { overrideWindow: PRIOR_OVERRIDE }, other: { overrideWindow: pair(1, 2, "LINEAR", "manual"), windowChoice: 3 } };
    const views = fresh(spec);
    state.remote.add(views.target.cell);
    fns.copyWindow(views.source);
    const kept = views.target.overrideWindow;
    if (!kept || kept.center !== 1 || kept.width !== 2 || views.target.windowChoice !== 3 || copiesTo(1).length) {
      fail("remote-owner", `a remote-owned target was reached: ${JSON.stringify({ kept, choice: views.target.windowChoice, calls: copiesTo(1).length })}`);
    }
    const again = fresh(spec);
    state.remote.add(again.source.cell);
    fns.copyWindow(again.source);
    const keptTarget = again.target.overrideWindow;
    if (!keptTarget || keptTarget.center !== 1 || keptTarget.width !== 2 || again.target.windowChoice !== 3 || copiesTo(1).length) {
      fail("remote-owner", `a remote-owned source was copied from: ${JSON.stringify({ kept: keptTarget, choice: again.target.windowChoice, calls: copiesTo(1).length })}`);
    }
    state.remote.clear();
  }

  // The override copy. The pair and function travel verbatim and F-279
  // AC1 names the origin. Wrong implementation rejected: dropping the
  // override copy, carrying the source's own `from`, or inventing another.
  {
    const views = fresh({ source: { overrideWindow: pair(7, 9, "LINEAR", "region") } });
    fns.copyWindow(views.source);
    const call = oneCopy("override-copy", 1);
    // The pair and function travel verbatim. The origin does not: F-279 AC1
    // has the receiving viewport read `manual`, because the region was the
    // source's gesture and the target's own corner word must not claim it.
    if (call && !isManualOverride(call.next, 7, 9, "LINEAR")) {
      fail("override-copy", `the override copy built ${JSON.stringify(call.next)}, wanted the source's pair and function verbatim with from manual`);
    }
  }

  // No invert and no geometry travels. Wrong implementation rejected: any
  // invert or geometry write in the copy.
  {
    const views = fresh({ other: { invert: true, rotation: 1, flipH: true, flipV: true, panX: 3, panY: 4, overrideWindow: PRIOR_OVERRIDE } });
    fns.copyWindow(views.source);
    const call = oneCopy("invert-geometry", 1);
    if (call && !isManualOverride(call.next, 40, 400, "LINEAR_EXACT")) {
      fail("invert-geometry", "the copy itself did not arrive while invert was preserved");
    }
    const sent = views.target;
    if (!sent.invert || sent.rotation !== 1 || !sent.flipH || !sent.flipV || sent.panX !== 3 || sent.panY !== 4) {
      fail("invert-geometry", `the copy moved the target's invert or geometry to ${JSON.stringify({ invert: sent.invert, rotation: sent.rotation, flipH: sent.flipH, flipV: sent.flipV, panX: sent.panX, panY: sent.panY })}`);
    }
  }
  return problems;
}

function mutate(base, from, to, label) {
  if (!base.includes(from)) throw new Error(`mutation ${label}: its source text is not in the extracted function`);
  return base.split(from).join(to);
}

const CONTROLS = ["numeric-pair", "auto-row", "record-not-drawn", "per-frame-row", "refuse-preserves", "empty-fn-refused", "colour-state-copy", "kind-guard", "preset-gate", "remote-owner", "override-copy", "invert-geometry"];

function problemIds(problems) {
  return [...new Set(problems.map((problem) => problem.id))].sort();
}

function assertRed(problems, wanted, label) {
  const got = problemIds(problems);
  assert.deepEqual(got, wanted, `${label}: wanted red ${JSON.stringify(wanted)}, got red ${JSON.stringify(got)} (${JSON.stringify(problems)})`);
}

/** The whole CPU selftest. Throws on any failed expectation. */
export function selftest(pageText) {
  const copySource = extractFunction(pageText, "copyWindow");
  const fileSource = extractFunction(pageText, "fileWindowNumbers");
  // Page pins, at source level, of the shape the contract needs. F-280
  // rewrote them to the routed shape: the copy builds per-target choices
  // for the entry point and writes no window field of its own.
  assert(copySource.includes("fileWindowNumbers(image, source)"), "copyWindow must read the source's record through fileWindowNumbers(image, source)");
  assert(!/vp\.windowIndex\s*=\s*index/.test(copySource), "copyWindow must not copy a window index");
  assert(copySource.includes("{ propagate: false }"), "copyWindow must commit each target through the entry point with propagate: false (F-280 AC18)");
  assert(copySource.includes("signalDisplayed"), "copyWindow must skip a displayed waveform beside F-202's remote skip (F-280 AC18)");
  assert(copySource.includes("wasActive"), "copyWindow must guard on the gesture-time captured active cell (F-280 AC18, D10)");
  assert(!/vp\.(overrideWindow|activePreset|windowIndex|windowChoice|draftWindow)\s*=/.test(copySource), "the routed copyWindow writes no window field of its own (F-280 AC18)");
  assert(!copySource.includes("showIndex("), "the routed copyWindow draws nothing itself; the entry point commits and draws");
  assert(fileSource.includes("seriesWindows.get(image.seriesKey)"), "fileWindowNumbers must read the series map inside itself");
  assert(fileSource.includes("if (!entry.fn) return null;"), "fileWindowNumbers must refuse a row whose fn is empty");

  // The actual new source passes every control.
  const { fns, state } = makeFunctions(pageText, copySource, fileSource);
  const own = contractProblems(fns, state);
  assert.deepEqual(own, [], `the page's own functions fail the desired contract: ${JSON.stringify(own)}`);

  // Semantic RED against the old executable body: it runs with working helpers
  // and lands in the wrong state, which a missing-helper error never shows.
  // Under the routed contract the old body is red wherever the contract
  // observes the entry-point calls it never made, and where it wrote a
  // field or cleared a prior window the routed body keeps.
  const old = makeFunctions(pageText, OLD_COPY_WINDOW, fileSource);
  const oldProblems = contractProblems(old.fns, old.state);
  assertRed(oldProblems, ["auto-row", "colour-state-copy", "invert-geometry", "numeric-pair", "override-copy", "per-frame-row", "preset-gate", "record-not-drawn", "refuse-preserves", "remote-owner"], "the old copyWindow");

  // Controlled mutations of the actual new source, each watched red, each
  // restored source watched green.
  const wrongIndex = mutate(
    copySource,
    "fileWindowNumbers(image, source)",
    "fileWindowNumbers(image, { windowIndex: 1 })",
    "wrong-index",
  );
  const wrongFunction = mutate(
    copySource,
    'fn: shown.fn, from: "manual" }',
    'fn: source.shownWindow ? source.shownWindow.fn : shown.fn, from: "manual" }',
    "wrong-function",
  );
  const convertedEmptyFn = mutate(
    fileSource,
    "if (!entry.fn) return null;",
    'entry.fn = entry.fn || "LINEAR";',
    "converted-empty-fn",
  );
  const mutations = [
    ["wrong-index", wrongIndex, fileSource, ["invert-geometry", "numeric-pair"]],
    ["wrong-function", wrongFunction, fileSource, ["record-not-drawn"]],
    ["converted-empty-fn", copySource, convertedEmptyFn, ["empty-fn-refused"]],
  ];
  for (const [label, mutatedCopy, mutatedFile, wanted] of mutations) {
    const mutated = makeFunctions(pageText, mutatedCopy, mutatedFile);
    const mutatedProblems = contractProblems(mutated.fns, mutated.state);
    assertRed(mutatedProblems, wanted, `mutation ${label}`);
    const restored = contractProblems(fns, state);
    assert.deepEqual(restored, [], `restoring the source left ${label} red: ${JSON.stringify(restored)}`);
  }
  return { controls: CONTROLS.length, problems: own, oldRed: problemIds(oldProblems) };
}

// ---------------------------------------------------------------------------
// Functional arm using the explicitly supplied matching release viewer.
// ---------------------------------------------------------------------------

/** A route journal over /preview, /inspect and /region, with hold and release. */
/** Attempt every owned cleanup, preserving the original primary failure. */
async function cleanupOwned(actions, primary = null) {
  const failures = [];
  for (const action of actions) {
    try { await action(); } catch (error) { failures.push(error); }
  }
  if (primary !== null) {
    for (const failure of failures) console.error("secondary cleanup failure:", failure);
    throw primary.error;
  }
  if (failures.length) throw new AggregateError(failures, "owned window-link cleanup failed");
}

function journal(page, shouldCapture) {
  const entries = [];
  const held = [];
  let open = true;
  const pass = async (route, entry) => {
    const response = await route.fetch();
    entry.status = response.status();
    entry.reply = {};
    for (const [name, value] of Object.entries(response.headers())) {
      if (name.toLowerCase().startsWith("x-ocelli")) entry.reply[name] = value;
    }
    if (response.ok() && shouldCapture?.(entry)) {
      const header = name => entry.headers["x-ocelli-window-" + name];
      const reply = name => entry.reply["x-ocelli-" + name];
      const bytes = await response.body();
      entry.raster = { path: route.request().method() + " /preview", file: entry.headers["x-ocelli-file"],
        frame: entry.headers["x-ocelli-frame"], requested: [header("center"), header("width"), header("function")],
        status: entry.status, mime: response.headers()["content-type"],
        shape: ["width", "height", "channels"].map(name => Number(reply(name))), length: bytes.length,
        responseFrame: reply("frame"), responded: ["center", "width", "function"].map(name => reply("window-" + name)),
        pixels: [bytes[16 * 32 + 8], bytes[16 * 32 + 24]], indexed: header("index") != null, preset: header("preset") != null };
    }
    await route.fulfill({ response });
  };
  const handle = async (route) => {
    const path = new URL(route.request().url()).pathname;
    if (path !== "/preview" && path !== "/inspect" && path !== "/region") {
      await route.continue();
      return;
    }
    const entry = {
      kind: path === "/preview" ? "preview" : path === "/region" ? "region" : "inspect",
      headers: route.request().headers(),
    };
    entries.push(entry);
    if (!open) {
      held.push({ route, entry });
      return;
    }
    await pass(route, entry);
  };
  return {
    entries,
    async attach() {
      await page.route("**/preview", handle);
      await page.route("**/inspect", handle);
      await page.route("**/region", handle);
    },
    async hold() {
      open = false;
    },
    async release() {
      open = true;
      const pending = held.splice(0);
      await cleanupOwned(pending.map(({ route, entry }) => () => pass(route, entry)));
      return pending.length;
    },
    async dispose() {
      open = true;
      await cleanupOwned([
        ...held.splice(0).map(({ route, entry }) => () => pass(route, entry)),
        () => page.unroute("**/preview", handle),
        () => page.unroute("**/inspect", handle),
        () => page.unroute("**/region", handle),
      ]);
    },
  };
}

async function cornerLine(page, cell) {
  return page.evaluate((target) => (viewports[target].dom.cell.querySelector(".overlay.br").textContent || "").split("\n")[0], cell);
}

async function cellRecord(page, cell) {
  return page.evaluate((target) => {
    const vp = viewports[target];
    return { overrideWindow: vp.overrideWindow, activePreset: vp.activePreset, windowIndex: vp.windowIndex, invert: vp.invert };
  }, cell);
}

async function canvasPixels(page, cell) {
  return page.locator(`.cell[data-cell="${cell}"] canvas.view`).evaluate((canvas) => Array.from(canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data));
}

async function cellFault(page, cell) {
  return page.evaluate((target) => {
    const fault = viewports[target].dom.cell.querySelector(".fault");
    return fault && !fault.hidden ? fault.textContent : "";
  }, cell);
}

async function fileId(page, name) {
  return page.evaluate((wanted) => {
    const series = Array.from(seriesByKey.values()).find((row) => row.images.some((image) => image.file.name === `${wanted}.dcm`));
    return series ? filePosts.get(series.images[0].file) : null;
  }, name);
}

/** Wait for the cell to be idle and, when given, for its corner line. */
async function settle(page, want) {
  await page.waitForFunction(({ cell, prefix, suffix }) => {
    const vp = viewports[cell];
    if (!vp || vp.mainBusy || inflight.size !== 0) return false;
    const line = (vp.dom.cell.querySelector(".overlay.br").textContent || "").split("\n")[0];
    if (prefix != null && !line.startsWith(prefix)) return false;
    if (suffix != null && !line.endsWith(suffix)) return false;
    return true;
  }, want, { timeout: 20000 });
  await page.waitForTimeout(150);
}

async function openCase(page, folders, which, cells, layout, receipt) {
  await page.reload();
  await page.locator("#folder").setInputFiles(folders[which]);
  await page.waitForFunction(() => /\d+ series\./.test(document.getElementById("status").textContent || ""));
  if (layout) await page.evaluate(([columns, rows]) => setLayout(columns, rows), layout);
  await page.evaluate(() => setLink("window", false));
  for (const { cell, name } of cells) {
    await page.locator(`.cell[data-cell="${cell}"]`).click();
    await page.locator("#series-list button").filter({ has: page.getByText(name, { exact: true }) }).click();
    await settle(page, { cell, prefix: null, suffix: null });
  }
  await page.locator(`.cell[data-cell="${cells[0].cell}"]`).click();
  assert.equal(await page.evaluate(() => activeCell), cells[0].cell, "setup selects the declared source cell");
  if (receipt) await receipt.reach(page);
  else await page.evaluate(() => setLink("window", true));
  assert.equal(await page.locator("#link-window").getAttribute("aria-checked"), "true", "window link enabled");
}

function previewSince(ctx, mark, id) {
  return ctx.journal.entries.slice(mark).filter((entry) => entry.kind === "preview" && entry.headers["x-ocelli-file"] === id);
}

// One case per contract row. Each returns its observation, its problems
// come from a separate function, and no expectation is derived from the
// current implementation.
const CASES = [
  {
    name: "reset-pair-and-function",
    folder: "pair",
    cells: [{ cell: 0, name: "WL-A" }, { cell: 1, name: "WL-B" }],
    layout: [2, 1],
    async run(page, ctx) {
      const mark = ctx.journal.entries.length;
      await viewerAction(page.locator("#reset"), "click");
      await settle(page, { cell: 1, prefix: "WW 400  WL 40  manual" });
      const id = await fileId(page, "WL-B");
      const sent = previewSince(ctx, mark, id);
      return {
        request: sent.length ? sent[sent.length - 1].headers : null,
        reply: sent.length ? sent[sent.length - 1].reply : null,
        status: sent.length ? sent[sent.length - 1].status : null,
        corner: await cornerLine(page, 1),
        record: await cellRecord(page, 1),
      };
    },
    problems(obs) {
      const problems = [];
      if (!obs.request) return ["AC1: no /preview request left cell 1 after the Reset in cell 0"];
      const headers = obs.request;
      if (headers["x-ocelli-window-center"] !== "40" || headers["x-ocelli-window-width"] !== "400") {
        problems.push(`AC1: the copied request carried ${JSON.stringify(headers["x-ocelli-window-center"])} over ${JSON.stringify(headers["x-ocelli-window-width"])}, wanted 40 over 400`);
      }
      if (headers["x-ocelli-window-function"] !== "LINEAR_EXACT") {
        problems.push(`AC9: the copied request carried function ${JSON.stringify(headers["x-ocelli-window-function"])}, wanted the source file's LINEAR_EXACT`);
      }
      if (headers["x-ocelli-window-index"] != null) problems.push("AC1: the copied request carried a window index");
      if (headers["x-ocelli-window-preset"] != null) problems.push("AC1: the copied request carried a preset");
      if (obs.reply) {
        if (obs.reply["x-ocelli-window-function"] !== "LINEAR_EXACT") {
          problems.push(`AC9: reply function is ${JSON.stringify(obs.reply["x-ocelli-window-function"])}, wanted LINEAR_EXACT`);
        }
        if (obs.reply["x-ocelli-window-center"] !== "40" || obs.reply["x-ocelli-window-width"] !== "400") {
          problems.push(`AC2: the reply named ${JSON.stringify(obs.reply["x-ocelli-window-center"])} over ${JSON.stringify(obs.reply["x-ocelli-window-width"])}, wanted 40 over 400`);
        }
      } else problems.push("AC2: no reply headers observed for the copied request");
      if (obs.corner !== "WW 400  WL 40  manual") {
        problems.push(`AC2: cell 1 reads ${JSON.stringify(obs.corner)}, wanted "WW 400  WL 40  manual", not its own "WW 300  WL 100  Window 1"`);
      }
      if (JSON.stringify(obs.record.overrideWindow) !== JSON.stringify({ center: 40, width: 400, fn: "LINEAR_EXACT", from: "manual" })) {
        problems.push(`AC1: cell 1's record is ${JSON.stringify(obs.record.overrideWindow)}`);
      }
      return problems;
    },
  },
  {
    name: "file-row-pair",
    folder: "pair",
    cells: [{ cell: 0, name: "WL-A" }, { cell: 1, name: "WL-B" }],
    layout: [2, 1],
    async run(page, ctx) {
      await page.locator('.cell[data-cell="0"]').click();
      const initial = ctx.receipt && await ctx.captureFrames(page);
      const mark = ctx.journal.entries.length;
      await page.keyboard.press("5");
      await settle(page, { cell: 1, prefix: "WW 1000  WL 200  manual" });
      const id = await fileId(page, "WL-B");
      const sent = previewSince(ctx, mark, id);
      const last = sent.at(-1);
      const corner = await cornerLine(page, 1);
      if (ctx.receipt) {
        ctx.receipt.settle({ initial, latest: await ctx.captureFrames(page), target: last?.raster,
          sourceFocus: await page.evaluate(() => activeCell), targetCorner: corner });
      }
      return {
        request: last?.headers ?? null,
        corner,
      };
    },
    problems(obs) {
      const problems = [];
      if (!obs.request) return ["AC3: no /preview request left cell 1 after key 5 in cell 0"];
      if (obs.request["x-ocelli-window-center"] !== "200" || obs.request["x-ocelli-window-width"] !== "1000") {
        problems.push(`AC3: the row copy carried ${JSON.stringify(obs.request["x-ocelli-window-center"])} over ${JSON.stringify(obs.request["x-ocelli-window-width"])}, wanted 200 over 1000, not the target's own slot 30 over 80`);
      }
      if (obs.request["x-ocelli-window-index"] != null) problems.push("AC3: the row copy carried a window index");
      if (obs.corner !== "WW 1000  WL 200  manual") problems.push(`AC3: cell 1 reads ${JSON.stringify(obs.corner)}, wanted "WW 1000  WL 200  manual"`);
      return problems;
    },
  },
  {
    name: "drag-override",
    folder: "pair",
    cells: [{ cell: 0, name: "WL-A" }, { cell: 1, name: "WL-B" }],
    layout: [2, 1],
    async run(page, ctx) {
      await viewerAction(page.locator("#tool-wl"), "click");
      const box = await page.locator('.cell[data-cell="0"] canvas.view').boundingBox();
      const x = box.x + box.width / 2;
      const y = box.y + box.height / 2;
      const mark = ctx.journal.entries.length;
      await ctx.journal.hold();
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.mouse.move(x - 40, y - 30, { steps: 4 });
      const id = await fileId(page, "WL-B");
      const mid = previewSince(ctx, mark, id).length;
      await page.mouse.move(x - 80, y - 60, { steps: 4 });
      await page.mouse.up();
      const released = await ctx.journal.release();
      await settle(page, { cell: 1, suffix: "  manual" });
      const sent = previewSince(ctx, mark, id);
      return {
        mid,
        released,
        source: await cellRecord(page, 0),
        sourceCorner: await cornerLine(page, 0),
        request: sent.length ? sent[sent.length - 1].headers : null,
        corner: await cornerLine(page, 1),
      };
    },
    problems(obs) {
      const problems = [];
      if (obs.mid !== 0) problems.push(`AC4: ${obs.mid} requests left cell 1 while the drag moved, wanted none until release`);
      if (!obs.released) problems.push("AC4: the held requests were never released");
      if (!obs.request) return problems.concat(["AC4: no /preview request left cell 1 after the drag release"]);
      const override = obs.source.overrideWindow;
      if (!override) return problems.concat(["AC4: the dragged cell held no override after release"]);
      if (String(override.center) !== obs.request["x-ocelli-window-center"] || String(override.width) !== obs.request["x-ocelli-window-width"]) {
        problems.push(`AC4: the copied request carried ${JSON.stringify(obs.request["x-ocelli-window-center"])} over ${JSON.stringify(obs.request["x-ocelli-window-width"])}, wanted the dragged ${override.center} over ${override.width}`);
      }
      const wanted = `WW ${override.width}  WL ${override.center}  manual`;
      if (obs.corner !== wanted) problems.push(`AC4: cell 1 reads ${JSON.stringify(obs.corner)}, wanted ${JSON.stringify(wanted)}`);
      if (obs.sourceCorner !== wanted) problems.push(`AC4: source reads ${JSON.stringify(obs.sourceCorner)}, wanted ${JSON.stringify(wanted)}`);
      return problems;
    },
  },
  {
    // S48 whole-sprint review, D3. The region setter is the one window
    // setter that reaches chooseWindow only after awaits, so its
    // gesture-time active-cell capture must travel with it. F-280 round 2
    // ruling D10 and the entry point's own comment say a focus change
    // between the gesture and the reply cannot drop the copy, and the drag
    // case above covers the setter that commits synchronously.
    name: "region-focus-change",
    folder: "pair",
    cells: [{ cell: 0, name: "WL-A" }, { cell: 1, name: "WL-B" }],
    layout: [2, 1],
    async run(page, ctx) {
      await viewerAction(page.locator("#tool-wlregion"), "click");
      const box = await page.locator('.cell[data-cell="0"] canvas.view').boundingBox();
      const x = box.x + box.width / 2;
      const y = box.y + box.height / 2;
      const mark = ctx.journal.entries.length;
      // The /region round trip is held, so the reply lands after the focus
      // has moved: applyRegion hangs inside its own await while the focus
      // change runs, and the release lets it commit under the new focus.
      await ctx.journal.hold();
      await page.mouse.move(x - 20, y - 20);
      await page.mouse.down();
      await page.mouse.move(x + 20, y + 20, { steps: 4 });
      await page.mouse.up();
      for (let tick = 0; tick < 100 && !ctx.journal.entries.slice(mark).some((entry) => entry.kind === "region"); tick += 1) {
        await page.waitForTimeout(50);
      }
      const held = ctx.journal.entries.slice(mark).some((entry) => entry.kind === "region");
      await page.locator('.cell[data-cell="1"]').click();
      const released = await ctx.journal.release();
      await settle(page, { cell: 1, suffix: "  manual" });
      const id = await fileId(page, "WL-B");
      const sent = previewSince(ctx, mark, id);
      return {
        held,
        released,
        source: await cellRecord(page, 0),
        request: sent.length ? sent[sent.length - 1].headers : null,
        corner: await cornerLine(page, 1),
      };
    },
    problems(obs) {
      const problems = [];
      if (!obs.held) return ["D10: the /region request was never held, so the case did not race the focus change"];
      if (!obs.released) return problems.concat(["D10: the held /region request was never released"]);
      const override = obs.source.overrideWindow;
      if (!override) return problems.concat(["D10: cell 0 committed no region window after the release"]);
      if (override.from !== "region") problems.push(`D10: cell 0's override reads from ${JSON.stringify(override.from)}, wanted "region"`);
      if (!obs.request) return problems.concat(["D10: no /preview request left cell 1 after the region release"]);
      if (String(override.center) !== obs.request["x-ocelli-window-center"] || String(override.width) !== obs.request["x-ocelli-window-width"]) {
        problems.push(`D10: the copied request carried ${JSON.stringify(obs.request["x-ocelli-window-center"])} over ${JSON.stringify(obs.request["x-ocelli-window-width"])}, wanted the region's ${override.center} over ${override.width}`);
      }
      if (obs.request["x-ocelli-window-preset"] != null) problems.push("D10: the copied request carried a preset");
      const wanted = `WW ${override.width}  WL ${override.center}  manual`;
      if (obs.corner !== wanted) problems.push(`D10: cell 1 reads ${JSON.stringify(obs.corner)}, wanted ${JSON.stringify(wanted)}`);
      return problems;
    },
  },
  {
    name: "preset-availability",
    folder: "preset",
    cells: [{ cell: 0, name: "WL-A" }, { cell: 1, name: "WL-B" }, { cell: 2, name: "WL-C" }],
    layout: [2, 2],
    async run(page, ctx) {
      await page.locator('.cell[data-cell="0"]').click();
      const mark = ctx.journal.entries.length;
      await page.keyboard.press("2");
      await settle(page, { cell: 1, suffix: "  Lung" });
      const [bId, cId] = await Promise.all([fileId(page, "WL-B"), fileId(page, "WL-C")]);
      return {
        bRequest: previewSince(ctx, mark, bId).length ? previewSince(ctx, mark, bId)[0].headers : null,
        bCorner: await cornerLine(page, 1),
        cRequests: previewSince(ctx, mark, cId).length,
        cRecord: await cellRecord(page, 2),
        cCorner: await cornerLine(page, 2),
        cFault: await cellFault(page, 2),
      };
    },
    problems(obs) {
      const problems = [];
      if (!obs.bRequest || obs.bRequest["x-ocelli-window-preset"] !== "lung") {
        problems.push(`AC5: cell 1's request carried ${JSON.stringify(obs.bRequest && obs.bRequest["x-ocelli-window-preset"])}, wanted the lung preset token`);
      }
      if (!obs.bCorner.includes("Lung")) problems.push(`AC5: cell 1 reads ${JSON.stringify(obs.bCorner)}, wanted the preset named`);
      if (obs.cRequests !== 0) problems.push(`AC5: cell 2 made ${obs.cRequests} requests for a preset it is not offered, wanted none`);
      if (obs.cFault !== "") problems.push(`AC5: skipped target has a fault: ${JSON.stringify(obs.cFault)}`);
      if (obs.cRecord.overrideWindow !== null || obs.cRecord.activePreset !== null) {
        problems.push(`AC5: cell 2's record moved to ${JSON.stringify(obs.cRecord)}`);
      }
      if (!obs.cCorner.startsWith("WW 1000  WL 500")) problems.push(`AC5: cell 2's corner moved to ${JSON.stringify(obs.cCorner)}`);
      return problems;
    },
  },
  {
    name: "auto-row",
    folder: "auto",
    cells: [{ cell: 0, name: "WL-A2" }, { cell: 1, name: "WL-B" }],
    layout: [2, 1],
    async run(page, ctx) {
      await settle(page, { cell: 0, suffix: "  Auto window" });
      const entry = await page.evaluate(() => {
        const own = seriesWindows.get(viewports[0].seriesKey);
        return own ? { center: String(own.center), width: String(own.width) } : null;
      });
      const sourceId = await fileId(page, "WL-A2");
      const sourceSeries = ctx.journal.entries.find((item) => item.kind === "preview" && item.headers["x-ocelli-file"] === sourceId && item.headers["x-ocelli-series-window"]);
      const mark = ctx.journal.entries.length;
      await viewerAction(page.locator("#reset"), "click");
      await settle(page, { cell: 1, prefix: `WW ${entry ? entry.width : ""}  WL ${entry ? entry.center : ""}  manual` });
      const id = await fileId(page, "WL-B");
      const sent = previewSince(ctx, mark, id);
      return {
        entry,
        sourceSeries: sourceSeries ? sourceSeries.headers["x-ocelli-series-window"] : null,
        request: sent.length ? sent[sent.length - 1].headers : null,
        corner: await cornerLine(page, 1),
      };
    },
    problems(obs) {
      const problems = [];
      if (!obs.entry) return ["AC6: the source's series window never resolved"];
      if (!obs.request) return problems.concat(["AC6: no /preview request left cell 1 after the Reset in cell 0"]);
      const sent = `${obs.request["x-ocelli-window-center"] || ""} ${obs.request["x-ocelli-window-width"] || ""}`;
      if (!obs.sourceSeries || sent !== obs.sourceSeries.trim()) {
        problems.push(`AC6: the copied pair text ${JSON.stringify(sent)} does not match the source's own series window text ${JSON.stringify(obs.sourceSeries)}`);
      }
      if (obs.request["x-ocelli-window-function"] !== "LINEAR_EXACT") {
        problems.push(`AC6: the auto copy carried function ${JSON.stringify(obs.request["x-ocelli-window-function"])}, wanted LINEAR_EXACT`);
      }
      if (obs.request["x-ocelli-window-index"] != null) problems.push("AC6: the auto copy carried a window index");
      const wanted = `WW ${obs.entry.width}  WL ${obs.entry.center}  manual`;
      if (obs.corner !== wanted) problems.push(`AC6: cell 1 reads ${JSON.stringify(obs.corner)}, wanted ${JSON.stringify(wanted)}`);
      return problems;
    },
  },
  {
    name: "refuse-keeps-prior",
    folder: "refuse",
    cells: [{ cell: 0, name: "WL-A" }, { cell: 1, name: "WL-D" }],
    layout: [2, 1],
    async run(page, ctx) {
      const mark = ctx.journal.entries.length;
      await viewerAction(page.locator("#reset"), "click");
      await settle(page, { cell: 1, prefix: "WW 400  WL 40  manual" });
      const dId = await fileId(page, "WL-D");
      const copied = previewSince(ctx, mark, dId);
      const before = {
        record: await cellRecord(page, 0),
        corner: await cornerLine(page, 0),
        pixels: await canvasPixels(page, 0),
      };
      await page.locator('.cell[data-cell="1"]').click();
      const second = ctx.journal.entries.length;
      await viewerAction(page.locator("#reset"), "click");
      await settle(page, { cell: 0 });
      const aId = await fileId(page, "WL-A");
      return {
        copied: copied.length ? copied[copied.length - 1].headers : null,
        dStatus: copied.length ? copied[copied.length - 1].status : null,
        before,
        after: {
          record: await cellRecord(page, 0),
          corner: await cornerLine(page, 0),
          pixels: await canvasPixels(page, 0),
        },
        aRequests: previewSince(ctx, second, aId).length,
      };
    },
    problems(obs) {
      const problems = [];
      if (!obs.copied || obs.copied["x-ocelli-window-center"] !== "40") {
        problems.push(`AC7 step 1: cell 1's copy carried ${JSON.stringify(obs.copied && obs.copied["x-ocelli-window-center"])}, wanted 40 over 400, drawn despite the VOI LUT Sequence`);
      }
      if (obs.dStatus !== 200) problems.push(`AC7 step 1: cell 1's copied request answered ${obs.dStatus}, wanted 200`);
      if (obs.aRequests !== 0) problems.push(`AC7 step 2: the refused Reset sent ${obs.aRequests} requests for cell 0, wanted none`);
      if (JSON.stringify(obs.before) !== JSON.stringify(obs.after)) {
        problems.push("AC7 step 2: cell 0's record, corner or pixels moved while its copy was refused");
      }
      return problems;
    },
  },
  {
    name: "kind-guard",
    folder: "kind",
    cells: [{ cell: 0, name: "WL-A" }, { cell: 1, name: "WL-R" }],
    layout: [2, 1],
    async run(page, ctx) {
      const before = {
        record: await cellRecord(page, 1),
        pixels: await canvasPixels(page, 1),
        corner: await cornerLine(page, 1),
      };
      const mark = ctx.journal.entries.length;
      await viewerAction(page.locator("#reset"), "click");
      await settle(page, { cell: 0 });
      const rId = await fileId(page, "WL-R");
      return {
        before,
        after: {
          record: await cellRecord(page, 1),
          pixels: await canvasPixels(page, 1),
          corner: await cornerLine(page, 1),
        },
        rRequests: previewSince(ctx, mark, rId).length,
      };
    },
    problems(obs) {
      const problems = [];
      if (obs.rRequests !== 0) problems.push(`AC8: the colour target made ${obs.rRequests} requests from a monochrome copy, wanted none`);
      if (JSON.stringify(obs.before) !== JSON.stringify(obs.after)) {
        problems.push("AC8: the colour target's record, pixels or corner moved under a monochrome copy");
      }
      return problems;
    },
  },
  {
    name: "cross-kind-and-frames",
    folder: "cross",
    cells: [{ cell: 0, name: "WL-A" }, { cell: 1, name: "WL-C" }, { cell: 2, name: "WL-D" }, { cell: 3, name: "WL-P" }],
    layout: [2, 2],
    async run(page, ctx) {
      const mark = ctx.journal.entries.length;
      await viewerAction(page.locator("#reset"), "click");
      await settle(page, { cell: 1, prefix: "WW 400  WL 40  manual" });
      await settle(page, { cell: 2, prefix: "WW 400  WL 40  manual" });
      await settle(page, { cell: 3, prefix: "WW 400  WL 40  manual" });
      const ids = await Promise.all([fileId(page, "WL-C"), fileId(page, "WL-D"), fileId(page, "WL-P")]);
      const sent = (id) => {
        const list = previewSince(ctx, mark, id);
        return list.length ? list[list.length - 1].headers : null;
      };
      return {
        c: sent(ids[0]),
        d: sent(ids[1]),
        p: sent(ids[2]),
        faults: await Promise.all([0, 1, 2, 3].map((cell) => cellFault(page, cell))),
      };
    },
    problems(obs) {
      const problems = [];
      const wanted = { center: "40", width: "400" };
      for (const [name, request] of [["C", obs.c], ["D", obs.d], ["P", obs.p]]) {
        if (!request) {
          problems.push(`AC14: cell for ${name} made no request`);
          continue;
        }
        if (request["x-ocelli-window-center"] !== wanted.center || request["x-ocelli-window-width"] !== wanted.width) {
          problems.push(`AC14: ${name}'s request carried ${JSON.stringify(request["x-ocelli-window-center"])} over ${JSON.stringify(request["x-ocelli-window-width"])}, wanted the CT source's pair`);
        }
        if (request["x-ocelli-window-index"] != null) problems.push(`AC14: ${name}'s request carried a window index`);
      }
      if (obs.p && obs.p["x-ocelli-window-function"] !== "LINEAR_EXACT") {
        problems.push(`AC14: the per-frame target's request carried function ${JSON.stringify(obs.p["x-ocelli-window-function"])}, wanted the frame's LINEAR_EXACT`);
      }
      if (obs.c && obs.c["x-ocelli-window-preset"] != null) problems.push("AC14: the MR target's request carried a preset");
      if (!Array.isArray(obs.faults) || obs.faults.length !== 4 || obs.faults.some((fault) => fault !== "")) {
        problems.push(`AC14: fault observations are missing or nonempty: ${JSON.stringify(obs.faults)}`);
      }
      return problems;
    },
  },
  {
    name: "recovery",
    folder: "pair",
    cells: [{ cell: 0, name: "WL-A" }, { cell: 1, name: "WL-B" }],
    layout: [2, 1],
    async run(page, ctx) {
      await viewerAction(page.locator("#reset"), "click");
      await settle(page, { cell: 1, prefix: "WW 400  WL 40  manual" });
      await page.locator('.cell[data-cell="1"]').click();
      await page.evaluate(() => dropCache());
      const mark = ctx.journal.entries.length;
      await viewerAction(page.locator("#reset"), "click");
      await settle(page, { cell: 1, prefix: "WW 300  WL 100  Window 1" });
      const [aId, bId] = await Promise.all([fileId(page, "WL-A"), fileId(page, "WL-B")]);
      const own = previewSince(ctx, mark, bId);
      const copied = previewSince(ctx, mark, aId);
      return {
        own: own.length ? own[own.length - 1].headers : null,
        copied: copied.length ? copied[copied.length - 1].headers : null,
        bCorner: await cornerLine(page, 1),
        aCorner: await cornerLine(page, 0),
        bRow: await page.evaluate(() => {
          const active = document.querySelector("#window-list button.active .window-label");
          return active ? active.textContent : "";
        }),
      };
    },
    problems(obs) {
      const problems = [];
      if (!obs.own) problems.push("AC10: the source's own file-state request was not seen after its Reset");
      else if (obs.own["x-ocelli-window-center"] != null || obs.own["x-ocelli-window-preset"] != null) {
        problems.push("AC10: the source's own request carried window headers, wanted its own file state");
      }
      if (!obs.copied || obs.copied["x-ocelli-window-center"] !== "100" || obs.copied["x-ocelli-window-width"] !== "300") {
        problems.push(`AC10: cell 0's copied request carried ${JSON.stringify(obs.copied && [obs.copied["x-ocelli-window-center"], obs.copied["x-ocelli-window-width"]])}, wanted 100 over 300`);
      }
      if (obs.copied && obs.copied["x-ocelli-window-function"] !== "SIGMOID") {
        problems.push(`AC10: cell 0's copied request carried function ${JSON.stringify(obs.copied["x-ocelli-window-function"])}, wanted B's own SIGMOID`);
      }
      if (obs.bCorner !== "WW 300  WL 100  Window 1") problems.push(`AC10: cell 1 reads ${JSON.stringify(obs.bCorner)}, wanted its own "WW 300  WL 100  Window 1"`);
      if (obs.aCorner !== "WW 300  WL 100  manual") problems.push(`AC10: cell 0 reads ${JSON.stringify(obs.aCorner)}, wanted the copied pair with manual`);
      if (obs.bRow !== "Window 1") problems.push(`AC10: cell 1's highlighted row is ${JSON.stringify(obs.bRow)}, wanted Window 1`);
      return problems;
    },
  },
  {
    name: "preset-then-reset",
    folder: "pair",
    cells: [{ cell: 0, name: "WL-A" }, { cell: 1, name: "WL-B" }],
    layout: [2, 1],
    async run(page, ctx) {
      await page.locator('.cell[data-cell="0"]').click();
      await page.keyboard.press("2");
      await settle(page, { cell: 1, suffix: "  Lung" });
      await page.evaluate(() => dropCache());
      const mark = ctx.journal.entries.length;
      await viewerAction(page.locator("#reset"), "click");
      await settle(page, { cell: 1, prefix: "WW 400  WL 40  manual" });
      const [aId, bId] = await Promise.all([fileId(page, "WL-A"), fileId(page, "WL-B")]);
      const own = previewSince(ctx, mark, aId);
      const copied = previewSince(ctx, mark, bId);
      return {
        own: own.length ? own[own.length - 1].headers : null,
        copied: copied.length ? copied[copied.length - 1].headers : null,
      };
    },
    problems(obs) {
      const problems = [];
      if (!obs.own) problems.push("AC16: the source's own file-state request was not seen after the Reset");
      else if (obs.own["x-ocelli-window-preset"] != null || obs.own["x-ocelli-window-center"] != null) {
        problems.push("AC16: the source's own request carried window headers, wanted its own file state");
      }
      if (!obs.copied) return problems.concat(["AC16: no copied request left cell 1"]);
      if (obs.copied["x-ocelli-window-center"] !== "40" || obs.copied["x-ocelli-window-width"] !== "400") {
        problems.push("AC16: the copied request did not carry the file's pair 40 over 400");
      }
      if (obs.copied["x-ocelli-window-function"] !== "LINEAR_EXACT") {
        problems.push(`AC16: the copied request carried function ${JSON.stringify(obs.copied["x-ocelli-window-function"])}, wanted the file's LINEAR_EXACT, not the preset's LINEAR`);
      }
      return problems;
    },
  },
  {
    name: "per-frame-source",
    folder: "frame",
    cells: [{ cell: 0, name: "WL-P" }, { cell: 1, name: "WL-A" }],
    layout: [2, 1],
    async run(page, ctx) {
      await page.keyboard.press("ArrowDown");
      await page.waitForFunction(() => {
        const image = currentImage(viewports[0]);
        return Boolean(image && image.frame === 1 && image.frameWindows && !viewports[0].mainBusy && inflight.size === 0);
      });
      await page.evaluate(() => dropCache());
      const mark = ctx.journal.entries.length;
      await viewerAction(page.locator("#reset"), "click");
      await settle(page, { cell: 1, prefix: "WW 1000  WL 200  manual" });
      const [pId, aId] = await Promise.all([fileId(page, "WL-P"), fileId(page, "WL-A")]);
      const own = previewSince(ctx, mark, pId);
      const copied = previewSince(ctx, mark, aId);
      return {
        own: own.length ? own[own.length - 1].headers : null,
        copied: copied.length ? copied[copied.length - 1].headers : null,
        aCorner: await cornerLine(page, 1),
      };
    },
    problems(obs) {
      const problems = [];
      if (!obs.copied) return ["AC17: no copied request left cell 1 after the Reset in the per-frame source"];
      if (obs.copied["x-ocelli-window-center"] !== "200" || obs.copied["x-ocelli-window-width"] !== "1000") {
        problems.push(`AC17: the copied request carried ${JSON.stringify([obs.copied["x-ocelli-window-center"], obs.copied["x-ocelli-window-width"]])}, wanted frame 1's 200 over 1000`);
      }
      if (obs.copied["x-ocelli-window-function"] !== "SIGMOID") {
        problems.push(`AC17: the copied request carried function ${JSON.stringify(obs.copied["x-ocelli-window-function"])}, wanted frame 1's SIGMOID from the rows`);
      }
      if (obs.copied["x-ocelli-window-index"] != null) problems.push("AC17: the copied request carried a window index");
      if (!obs.own) problems.push("AC17: the per-frame source's own file-state request was not seen after its Reset");
      if (obs.aCorner !== "WW 1000  WL 200  manual") problems.push(`AC17: cell 1 reads ${JSON.stringify(obs.aCorner)}, wanted "WW 1000  WL 200  manual"`);
      return problems;
    },
  },
  {
    name: "target-invert-preserved",
    folder: "pair",
    cells: [{ cell: 0, name: "WL-A" }, { cell: 1, name: "WL-B" }],
    layout: [2, 1],
    async run(page, ctx) {
      await viewerAction(page.locator("#reset"), "click");
      await settle(page, { cell: 1, prefix: "WW 400  WL 40  manual" });
      await page.locator('.cell[data-cell="1"]').click();
      await viewerAction(page.locator("#invert"), "click");
      await page.waitForFunction(() => viewports[1].invert === true);
      await settle(page, { cell: 1, prefix: "WW 400  WL 40  manual" });
      await page.locator('.cell[data-cell="0"]').click();
      await page.evaluate(() => dropCache());
      const mark = ctx.journal.entries.length;
      await viewerAction(page.locator("#reset"), "click");
      await settle(page, { cell: 1, prefix: "WW 400  WL 40  manual" });
      const id = await fileId(page, "WL-B");
      const sent = previewSince(ctx, mark, id);
      return {
        invert: await page.evaluate(() => viewports[1].invert),
        request: sent.length ? sent[sent.length - 1].headers : null,
      };
    },
    problems(obs) {
      const problems = [];
      if (obs.invert !== true) problems.push("target invert preserved: the copy cleared the target's own invert");
      if (!obs.request) return problems.concat(["target invert preserved: no request observed for the copied target"]);
      if (obs.request["x-ocelli-invert"] !== "1") {
        problems.push(`target invert preserved: the copied target's request carried invert ${JSON.stringify(obs.request["x-ocelli-invert"])}, wanted its own 1`);
      }
      return problems;
    },
  },
  {
    // F-280 round-2 ruling D9, replacing F-274's AC10 and AC16
    // drawn-function mutation. The copy fires at the commit, so a Reset
    // trial held across an image move copies the moved image's file pair
    // and function. A copy that fires at the gesture reads the pre-Reset
    // drawn window, the first slice's 40 over 400 LINEAR, and goes red on
    // the request assertion.
    name: "held-reset-copy-at-commit",
    folder: "resetHeld",
    cells: [{ cell: 0, name: "WL-R" }, { cell: 1, name: "WL-R" }],
    layout: [2, 1],
    async run(page, ctx) {
      const mark = ctx.journal.entries.length;
      // The first slice's grey is cached from the open, so the reset trial
      // would be a hit and no request would fire (D8).
      await page.evaluate(() => dropCache());
      await ctx.journal.hold();
      await viewerAction(page.locator("#reset"), "click");
      // The reset trial for the first slice is held. The image move lands
      // while it is held, and the D1 commit rule keeps the choice across it.
      // The WL-R1 wait stays as the move's precondition. The pump's
      // !mainBusy half is reached only after the release, because the
      // journal holds the moved image's own preview, and the settle below
      // already waits on it at the copied corner.
      await page.keyboard.press("ArrowDown");
      await page.waitForFunction(() => {
        const image = currentImage(viewports[0]);
        return Boolean(image && image.file.name === "WL-R1.dcm");
      }, null, { timeout: 20000 });
      // The release's gate is Node-side, the journal holding at least one
      // entry since mark, the AC11 shape (review pass 3, S1), never a sleep:
      // a late trial request must be caught by the hold, not met by an open
      // journal.
      const heldDeadline = Date.now() + 20000;
      while (ctx.journal.entries.length <= mark) {
        if (Date.now() > heldDeadline) throw new Error("the journal never held a request since the mark");
        await page.waitForTimeout(50);
      }
      const heldCount = await ctx.journal.release();
      await settle(page, { cell: 0, prefix: "WW 300  WL 100" });
      // The resetHeld fixture's files are WL-R0.dcm and WL-R1.dcm, so the
      // linked target's file id is the first slice's, not a "WL-R.dcm" name
      // no file in this folder carries.
      const id = await fileId(page, "WL-R0");
      const copied = previewSince(ctx, mark, id)
        .filter((entry) => entry.headers["x-ocelli-frame"] === "0" && entry.headers["x-ocelli-window-center"] !== undefined);
      return {
        heldCount,
        copied: copied.map((entry) => entry.headers),
        sourceCorner: await cornerLine(page, 0),
        corner: await cornerLine(page, 1),
        record: await cellRecord(page, 1),
      };
    },
    problems(obs) {
      const problems = [];
      if (obs.heldCount < 1) problems.push(`D9: the hold released ${obs.heldCount} requests, wanted at least the held reset trial`);
      if (!obs.copied.length) problems.push("D9: no copied request reached the linked target after the commit");
      for (const headers of obs.copied) {
        if (headers["x-ocelli-window-center"] !== "100" || headers["x-ocelli-window-width"] !== "300") {
          problems.push(`D9: a copied request carried ${JSON.stringify(headers["x-ocelli-window-center"])} over ${JSON.stringify(headers["x-ocelli-window-width"])}, wanted the moved image's file pair 100 over 300, not the pre-Reset drawn 40 over 400`);
        }
        if (headers["x-ocelli-window-function"] !== "SIGMOID") {
          problems.push(`D9: a copied request carried function ${JSON.stringify(headers["x-ocelli-window-function"])}, wanted the moved image's SIGMOID`);
        }
      }
      if (obs.sourceCorner && !obs.sourceCorner.startsWith("WW 300  WL 100")) {
        problems.push(`D9: the source reads ${JSON.stringify(obs.sourceCorner)}, wanted the reset window drawn on the moved image`);
      }
      if (obs.corner !== "WW 300  WL 100  manual") {
        problems.push(`D9: the target reads ${JSON.stringify(obs.corner)}, wanted the copied pair named manual`);
      }
      if (!obs.record.overrideWindow || obs.record.overrideWindow.center !== 100 || obs.record.overrideWindow.width !== 300
        || obs.record.overrideWindow.fn !== "SIGMOID" || obs.record.overrideWindow.from !== "manual") {
        problems.push(`D9: the target's record is ${JSON.stringify(obs.record)}, wanted the copied 100 over 300 SIGMOID manual`);
      }
      return problems;
    },
  },
];

async function observeAll(page, folders, named, receipt) {
  const ctx = { journal: journal(page, entry => ctx.receipt && entry.kind === "preview" && named.isNumericWindowRequest(entry.headers)),
    captureFrames: named?.captureNumericWindowFrames };
  const seen = [];
  let primary = null;
  try {
    await ctx.journal.attach();
    for (const item of CASES) {
      try {
        ctx.receipt = item.name === "file-row-pair" ? receipt : undefined;
        await openCase(page, folders, item.folder, item.cells, item.layout, ctx.receipt);
        const observation = await item.run(page, ctx);
        seen.push({ name: item.name, observation, problems: item.problems(observation) });
      } catch (error) {
        seen.push({ name: item.name, problems: [`${item.name} threw: ${error.stack || error.message}`] });
      } finally {
        try { await ctx.journal.release(); }
        catch (error) { seen[seen.length - 1].problems.push(`route cleanup failed: ${error.message}`); }
      }
      const last = seen[seen.length - 1];
      console.log(`${last.name}: ${last.problems.length ? "failed" : "passed"}`);
    }
  } catch (error) { primary = { error }; }
  await cleanupOwned([() => ctx.journal.dispose()], primary);
  return seen;
}

async function functional(viewer) {
  if (!statSync(viewer).isFile()) throw new Error("the supplied viewer is not a file");
  accessSync(viewer, constants.X_OK);
  const scratch = mkdtempSync(join(tmpdir(), "ocelli-window-link-"));
  let server = null;
  let browser = null;
  let result;
  let primary = null;
  try {
    const folders = fixtureFolders(scratch);
    const structural = fixtureProblems(folders, scratch);
    if (structural.length) throw new Error(`synthetic fixtures failed their own check: ${structural.join("; ")}`);
    const { chromium } = await loadPlaywright();
    server = await startViewer(viewer, { OCELLI_PORT: "0" });
    const runId = process.env.OCELLI_WORKFLOW_NUMERIC_WINDOW_LINK_RUN;
    const named = runId ? await import("./numeric-window-link-case-receipts.mjs") : undefined;
    const receipt = named && await named.createNumericWindowLinkObserver({ runId, viewerUrl: server.url, binary: viewer,
      assets: JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) });
    browser = await chromium.launch({ headless: true });
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    page.setDefaultTimeout(20000);
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await page.goto(server.url);
    const seen = await observeAll(page, folders, named, receipt);
    const problems = seen.flatMap((entry) => entry.problems);
    if (errors.length) problems.push(...errors.map((error) => `browser page error: ${error}`));
    for (const entry of seen) {
      console.log(`${entry.name}: ${entry.problems.length ? `RED (${entry.problems.length})` : "green"}`);
      for (const problem of entry.problems) console.error(`  ${problem}`);
    }
    result = { cases: seen.length, problems, namedResult: receipt && !problems.length ? await receipt.finish() : undefined };
  } catch (error) { primary = { error }; }
  await cleanupOwned([
    async () => { if (browser) await browser.close(); },
    async () => { if (server) await stopViewer(server.child); },
    () => rmSync(scratch, { recursive: true, force: true }),
  ], primary);
  return result;
}

/** Explicit functional mode cannot fall back to a CPU-only success. */
function cliOptions(args, env) {
  let browser = false, viewer = null;
  for (let at = 0; at < args.length; at += 1) {
    const arg = args[at];
    if (arg === "--browser" && !browser) browser = true;
    else if (arg === "--viewer" && viewer === null && args[at + 1] && !args[at + 1].startsWith("--")) viewer = args[++at];
    else throw new Error(`unknown, duplicate or incomplete option: ${arg}`);
  }
  if (!browser && viewer !== null) throw new Error("--viewer requires explicit --browser functional mode");
  if (browser) {
    viewer = viewer ?? env.OCELLI_WINDOW_LINK_VIEWER;
    if (!viewer) throw new Error("--browser requires --viewer /path/to/matched/release/binary or OCELLI_WINDOW_LINK_VIEWER");
  }
  return { browser, viewer };
}

async function cpuOwnershipControls() {
  assert.throws(() => cliOptions(["--viewer", "labelled"], {}), /requires explicit/);
  assert.throws(() => cliOptions(["--browser"], {}), /requires --viewer/);
  assert.deepEqual(cliOptions(["--browser", "--viewer", "labelled"], {}), { browser: true, viewer: "labelled" });
  assert.throws(() => cliOptions(["--browser", "--viewer"], {}), /incomplete option/);
  const calls = [], primary = new Error("labelled primary");
  const actions = [async () => { calls.push("browser"); throw new Error("labelled close failure"); }, async () => { calls.push("server"); }];
  await assert.rejects(cleanupOwned(actions), AggregateError);
  assert.deepEqual(calls, ["browser", "server"]);
  calls.length = 0;
  await assert.rejects(cleanupOwned(actions, { error: primary }), error => error === primary);
  assert.deepEqual(calls, ["browser", "server"]);
}

function browserConsumerControls() {
  const check = (name, observation) => CASES.find((item) => item.name === name).problems(observation);
  const request = { "x-ocelli-window-center": "40", "x-ocelli-window-width": "400", "x-ocelli-window-function": "LINEAR_EXACT" };
  const reset = { request, reply: { ...request }, corner: "WW 400  WL 40  manual",
    record: { overrideWindow: { center: 40, width: 400, fn: "LINEAR_EXACT", from: "manual" } } };
  assert.deepEqual(check("reset-pair-and-function", reset), []);
  assert(check("reset-pair-and-function", { ...reset, reply: { ...request, "x-ocelli-window-function": "SIGMOID" } }).some((line) => line.startsWith("AC9:")), "wrong reply function must fail");
  const cross = { c: request, d: request, p: request, faults: ["", "", "", ""] };
  assert.deepEqual(check("cross-kind-and-frames", cross), []);
  for (const faults of [undefined, Promise.resolve([]), ["", "fault", "", ""]]) {
    assert(check("cross-kind-and-frames", { ...cross, faults }).some((line) => line.startsWith("AC14:")), "missing, unsettled or nonempty fault observations must fail");
  }
  const drag = { mid: 0, released: 1, request, source: reset.record, corner: reset.corner, sourceCorner: reset.corner };
  assert.deepEqual(check("drag-override", drag), []);
  assert(check("drag-override", { ...drag, sourceCorner: "stale" }).some((line) => line.startsWith("AC4:")), "stale source corner must fail");
  const preset = { bRequest: { "x-ocelli-window-preset": "lung" }, bCorner: "Lung", cRequests: 0,
    cRecord: { overrideWindow: null, activePreset: null }, cCorner: "WW 1000  WL 500", cFault: "" };
  assert.deepEqual(check("preset-availability", preset), []);
  assert(check("preset-availability", { ...preset, cFault: "fault" }).some((line) => line.startsWith("AC5:")), "skipped target fault must fail");
  const region = {
    held: 1, released: 1,
    source: { overrideWindow: { center: 40, width: 400, fn: "LINEAR_EXACT", from: "region" } },
    request, corner: reset.corner,
  };
  assert.deepEqual(check("region-focus-change", region), []);
  assert(check("region-focus-change", { ...region, held: 0 }).some((line) => line.startsWith("D10:")), "an unheld region round trip must fail");
  assert(check("region-focus-change", { ...region, corner: "WW 300  WL 100  Window 1" }).some((line) => line.startsWith("D10:")), "an uncopied target corner must fail");
  assert(check("region-focus-change", { ...region, request: null }).some((line) => line.startsWith("D10:")), "a dropped copy request must fail");
}

async function main() {
  const options = cliOptions(process.argv.slice(2), process.env);
  if (!options.browser) {
    const pageText = readFileSync(PAGE_PATH, "utf8");
    const seen = selftest(pageText);
    browserConsumerControls();
    await cpuOwnershipControls();
    const scratch = mkdtempSync(join(tmpdir(), "ocelli-window-link-cpu-"));
    let primary = null;
    try { assert.deepEqual(fixtureProblems(fixtureFolders(scratch), scratch), []); }
    catch (error) { primary = { error }; }
    await cleanupOwned([() => rmSync(scratch, { recursive: true, force: true })], primary);
    console.log(`selftest: ${seen.controls} controls green, old copyWindow red at ${JSON.stringify(seen.oldRed)}, CLI/cleanup/fixture controls green`);
    return;
  }
  const seen = await functional(options.viewer);
  if (seen.problems.length) {
    console.error(`window-link: ${seen.problems.length} problems`);
    process.exitCode = 1;
    return;
  }
  console.log("window link sends the numeric window: all observed cases green");
  if (seen.namedResult) console.log(seen.namedResult);
}

if (process.argv[1] && import.meta.url === (await import("node:url")).pathToFileURL(process.argv[1]).href) {
  main().catch((error) => {
    console.error(error.stack || error.message);
    process.exitCode = 1;
  });
}
