// F-249, the Headers sheet in Chromium: the local half's AC1 to AC8, AC12 and
// AC15's browser rows, and the remote half's AC9 to AC12 and AC18, through
// the real page, the real workers and the release viewer.
//
// The folders hold synthetic 32 by 32 CT files written by this script into
// a temporary folder and removed afterwards. No corpus or patient bytes are
// read. Every expected row below is computed by hand from the F-249 plan and
// the standard, never from the walker:
//
//   AC1   rows at depth 0, item children at "(gggg,eeee)[i].(gggg,eeee)"
//         with 0-based ordinals, the File Meta Information section row
//         first, Pixel Data as a byte count, a kind on every row.
//   AC2   PS3.5 6.4 and 7.5. DS `0.5\1.25` is VM 2. OB of 4 bytes is VM 1,
//         `1\2\3\4`. LT holding a backslash is VM 1. A two-item SQ is VM 1,
//         `2 items`, a zero-item SQ VM 0, `0 items`. A present-empty PN is
//         VM 0 with an empty value, an absent element has no row. PS3.5
//         7.8.1: (0011,0010) is PrivateCreator `ACME`, (0011,1001) has no
//         keyword and the creator `ACME`, (6001,0010) is PrivateCreator and
//         never OverlayRows. A UN over 64 bytes is a byte note.
//   AC3   1024 characters keep no suffix, 1025 plus one pad keep 1024 and
//         ` [truncated]`, PS3.5 6.2 counts characters.
//   AC4   a ten-level content tree and a parse of exactly 64 open sequences
//         walk in full with no depth marker, the Tag cell indented by depth.
//         The depth marker is unreachable from a parse, so its row, with the
//         row-cap marker, is served to the real page by a routed reply built
//         from the plan's marker table, and found by the filter.
//   AC5   the page tells markers by kind. A file of more elements than the
//         cap paints 4096 rows and the row-cap marker as row 4097, once, as
//         one full-width cell, and the routed row-cap row paints the same.
//   AC6   `"`, `<`, `&`, `\` and a newline paint as text, no child element.
//   AC7   the filter over tag, VR, name, creator and value, the `k of n`
//         counter, Enter, Shift+Enter and the two controls, each stop
//         highlighted and scrolled into view. With no query or no match the
//         controls are disabled, and no match reads "no matches".
//   AC8   the reply's keys are the ten of the plan in order, the first four
//         being the original tag, vr, name and value.
//   AC12  the local half. With graphics APIs and the independent Checks
//         reader blocked, Headers still paints the same rows and starts
//         neither worker.
//   AC15  PS3.5 6.1.2. `Öhrström^Sven` stored as UTF-8 under ISO_IR 192 and
//         as ISO 8859-1 under ISO_IR 100, each with one 0x20 pad, shows the
//         same text. A nested unrecognised term gets one notice row at its
//         own path, an ISO 2022 multi-term set gets "code extensions not
//         applied", and an applied single set gets none. No notice echoes
//         the declared value.
//
// The remote half, after F-202, over the synthetic DICOMweb upstream of
// dicomweb.mjs, with the same synthetic bytes as a local copy beside it:
//
//   AC9   D opens the sheet over the displayed remote frame through exactly
//         one `metadata` message whose keys are the plan's envelope, the
//         reply echoes them with a live parse count of 1 after two opens,
//         no instance is fetched again, no /headers is posted, and the rows
//         and the painted table equal the local copy's.
//   AC10  not-staged, not-image and wrong-uid each show their registered
//         sentence, InvalidValue and a code named like an inherited property,
//         `constructor`, show the fallback "the rows could not be read.
//         Display again and reopen the sheet.". A reply whose id names no
//         pending request, or with a stale generation, decode generation or
//         UID, paints nothing, and one for a sheet token the page has moved
//         past paints nothing over the newer sheet. A reply for the pending
//         request with a wrong request token shows the fallback. A release
//         while the request is pending shows the fallback at once, and the
//         workers stay usable. The refusal and retry case runs once with a
//         remote draw still in flight and once after it settled, with the
//         same rows. The traps are real: F-202 AC25's panic-probe build of
//         the decode module, rebuilt every run and served at the decode
//         glue's URL to one trap context, traps once on a metadata walk while
//         the sheet waits and once on a second staged body. A trap releases
//         the remote cell, so Headers on that cell then paints its local
//         rows and posts nothing to the decode worker, local cell B still
//         paints its rows, and the next Display respawns and shows remote
//         rows. A trap after the rows painted, with the sheet still open,
//         replaces them with the fallback, and Checks and the badge return
//         to the cell's local file, and filter input keeps the sentence. A
//         trap on cell B's pair after B's sheet closed leaves cell A's open
//         local sheet and Checks as they were. The held draw must still be
//         outstanding when the in-flight run ends.
//   AC11  Checks reports the displayed instance's findings and the local
//         file's report and badge return on Show local.
//   AC12  the remote half. A browser with the 3D APIs disabled, and WebGPU
//         and WebGL2 taken away from the page, paints the same remote rows.
//         This claims nothing about the workers' tier.
//   AC18  the staged instance's Patient Name and Patient ID are sentinels,
//         which reach the rows and no console line, page error, window
//         error event or status line.
//
// It starts the viewer with OCELLI_PORT=0 for the local half and on a fixed
// free port for the remote half, whose upstream answers CORS for one origin,
// reads the URL it prints and stops it by its PID, through tools/bench's
// pinned Playwright. The trap probe module is built on every run into
// crates/ocelli-wasm/target/decode-trap-probe with `wasm-pack build
// crates/ocelli-wasm --target web --out-dir target/decode-trap-probe --
// --no-default-features --features decode-worker,panic-probe`, and the suite
// fails by name when it cannot be built.
// `bin/ocelli.sh gate viewer-browser` runs it before launcher.mjs.

/* global displayedImage, headerRows, getComputedStyle, Navigator, HTMLCanvasElement, navigator, closeModal, setLayout, loadSeries, setActive, headerToken, remoteHeaders, remoteRelease, remotePairs, remoteOwner, remoteEpoch */

import { viewerAction } from "./viewer-tool.mjs";
import { moreSummary } from "./more-summary.mjs";
import { Buffer } from "node:buffer";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { createChecksRun } from "./checks-case-receipts.mjs";
import { createHeadersReadRun, headersReadInvocation, headersSourceOwner, observeLocalHeadersRequest, summarizeMetadataOpen }
  from "./headers-read-case-receipts.mjs";
import { newRemoteObservationPage, startSyntheticDicomweb } from "./dicomweb.mjs";

const CT = "1.2.840.10008.5.1.4.1.1.2";
const EXPLICIT_LE = "1.2.840.10008.1.2.1";
const KEYS = ["tag", "vr", "name", "value", "vm", "depth", "creator", "clipped", "bulk", "kind"];
const KINDS = new Set(["element", "section", "depth-cap", "row-cap", "notice"]);
// The AC6 value. LT keeps a backslash as a character, PS3.5 6.2.
const MARKUP = 'say "hi" <b>bold</b> & <i>x</i> a\\b\nnext line';
const NAME = "Öhrström^Sven";

function text(value, encoding = "latin1") {
  const bytes = Buffer.from(value, encoding);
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

function f64(value) {
  const bytes = Buffer.alloc(8);
  bytes.writeDoubleLE(value);
  return bytes;
}

// PS3.5 7.5. One item of explicit length, and a sequence of explicit length
// holding the items, explicit VR little endian.
function item(elements) {
  const content = Buffer.concat(elements);
  return Buffer.concat([u16(0xfffe), u16(0xe000), u32(content.length), content]);
}

function sq(group, element, items) {
  return longEl(group, element, "SQ", Buffer.concat(items.map(item)));
}

// A Content Sequence nested `levels` deep. Every item but the innermost
// holds the next sequence, the innermost holds one Text Value.
function contentTree(levels, leaf, withCodes) {
  let inner = [
    ...(withCodes ? [shortEl(0x0040, 0xa010, "CS", text("CONTAINS")), shortEl(0x0040, 0xa040, "CS", text("TEXT"))] : []),
    longEl(0x0040, 0xa160, "UT", text(leaf)),
  ];
  for (let level = 0; level < levels; level += 1) {
    const sequence = sq(0x0040, 0xa730, [inner]);
    inner = level === levels - 1
      ? [sequence]
      : [
          ...(withCodes ? [shortEl(0x0040, 0xa010, "CS", text("CONTAINS")), shortEl(0x0040, 0xa040, "CS", text("CONTAINER"))] : []),
          sequence,
        ];
  }
  return inner[0];
}

/**
 * One drawable CT. `charset` is the stored (0008,0005) bytes or null,
 * `name` the stored (0010,0010) bytes, and `extra` the further data set
 * elements, each given with its tag so the set is written in tag order.
 * `ids` names the stored UID triple and the Patient ID of a remote copy,
 * and defaults to the local suite's own.
 */
function ctFile(instance, charset, name, extra, ids = {}) {
  const sop = ids.instance || `2.25.249${instance}`;
  const sopClass = ids.sopClass || CT;
  const frames = ids.frames || 1;
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(sopClass)),
    shortEl(0x0002, 0x0003, "UI", uid(sop)),
    shortEl(0x0002, 0x0010, "UI", uid(EXPLICIT_LE)),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.249")),
  ]);
  const pixels = Buffer.alloc(32 * 32 * 2 * frames);
  for (let at = 0; at < 32 * 32 * frames; at += 1) pixels.writeUInt16LE((at * 7) % 300, at * 2);
  const elements = [
    ...(charset ? [[0x00080005, shortEl(0x0008, 0x0005, "CS", charset)]] : []),
    [0x00080016, shortEl(0x0008, 0x0016, "UI", uid(sopClass))],
    [0x00080018, shortEl(0x0008, 0x0018, "UI", uid(sop))],
    [0x00080060, shortEl(0x0008, 0x0060, "CS", text("CT"))],
    [0x00100010, shortEl(0x0010, 0x0010, "PN", name)],
    [0x00100020, shortEl(0x0010, 0x0020, "LO", text(ids.patientId || "P1"))],
    [0x0020000d, shortEl(0x0020, 0x000d, "UI", uid(ids.study || "2.25.2491"))],
    [0x0020000e, shortEl(0x0020, 0x000e, "UI", uid(ids.series || `2.25.2492${instance}`))],
    [0x00200013, shortEl(0x0020, 0x0013, "IS", text("1"))],
    [0x00280002, shortEl(0x0028, 0x0002, "US", u16(1))],
    [0x00280004, shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2"))],
    ...(frames > 1 ? [[0x00280008, shortEl(0x0028, 0x0008, "IS", text(String(frames)))]] : []),
    [0x00280010, shortEl(0x0028, 0x0010, "US", u16(32))],
    [0x00280011, shortEl(0x0028, 0x0011, "US", u16(32))],
    [0x00280030, shortEl(0x0028, 0x0030, "DS", text("0.5\\1.25"))],
    [0x00280100, shortEl(0x0028, 0x0100, "US", u16(16))],
    [0x00280101, shortEl(0x0028, 0x0101, "US", u16(16))],
    [0x00280102, shortEl(0x0028, 0x0102, "US", u16(15))],
    [0x00280103, shortEl(0x0028, 0x0103, "US", u16(0))],
    [0x7fe00010, longEl(0x7fe0, 0x0010, "OW", pixels)],
    ...extra,
  ].sort((a, b) => a[0] - b[0]);
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    ...elements.map((entry) => entry[1]),
  ]);
}

// PS3.5 6.1.2. The UTF-8 bytes of the name and the ISO 8859-1 bytes, each
// with one 0x20 pad, as the plan's AC15 states them.
const NAME_UTF8 = Buffer.from([0xc3, 0x96, 0x68, 0x72, 0x73, 0x74, 0x72, 0xc3, 0xb6, 0x6d, 0x5e, 0x53, 0x76, 0x65, 0x6e, 0x20]);
const NAME_LATIN1 = Buffer.from([0xd6, 0x68, 0x72, 0x73, 0x74, 0x72, 0xf6, 0x6d, 0x5e, 0x53, 0x76, 0x65, 0x6e, 0x20]);

function mainFile(name = NAME_UTF8, ids = {}) {
  return ctFile(1, text("ISO_IR 192"), name, [
    [0x00080090, shortEl(0x0008, 0x0090, "PN", Buffer.alloc(0))],
    [0x00081115, longEl(0x0008, 0x1115, "SQ", Buffer.alloc(0))],
    [0x00081140, sq(0x0008, 0x1140, [
      [shortEl(0x0008, 0x1150, "UI", uid(CT)), shortEl(0x0008, 0x1155, "UI", uid("2.25.24901"))],
      [
        shortEl(0x0008, 0x0005, "CS", text("ISO_IR 999")),
        shortEl(0x0008, 0x1150, "UI", uid(CT)),
        shortEl(0x0008, 0x1155, "UI", uid("2.25.24902")),
      ],
    ])],
    [0x00110010, shortEl(0x0011, 0x0010, "LO", text("ACME"))],
    [0x00110011, shortEl(0x0011, 0x0011, "LO", text("BULKCO"))],
    [0x00111001, shortEl(0x0011, 0x1001, "LO", text("ZEBRA1"))],
    [0x00111101, longEl(0x0011, 0x1101, "OB", Buffer.from([1, 2, 3, 4]))],
    [0x00111102, longEl(0x0011, 0x1102, "UN", Buffer.alloc(66, 0x41))],
    [0x00111103, longEl(0x0011, 0x1103, "UT", Buffer.from("A".repeat(1025) + " ", "latin1"))],
    [0x00111104, longEl(0x0011, 0x1104, "UT", Buffer.from("B".repeat(1024), "latin1"))],
    [0x00180050, shortEl(0x0018, 0x0050, "DS", text("5"))],
    [0x00189306, shortEl(0x0018, 0x9306, "FD", f64(0.625))],
    [0x00204000, shortEl(0x0020, 0x4000, "LT", text(MARKUP))],
    [0x00400275, sq(0x0040, 0x0275, [[
      sq(0x0040, 0x0008, [[shortEl(0x0008, 0x0100, "SH", text("CODE1")), shortEl(0x0008, 0x0102, "SH", text("99X"))]]),
    ]])],
    [0x0040a730, contentTree(10, "LEAF", true)],
    [0x60010010, shortEl(0x6001, 0x0010, "LO", text("OVLCO"))],
    [0x60011010, shortEl(0x6001, 0x1010, "LO", text("X1"))],
  ], ids);
}

// More elements than the 4096-row cap: seventeen private creator blocks of
// group 0013, PS3.5 7.8.1, each reserving 256 elements, all written.
function capFile() {
  const extra = [];
  for (let block = 0x10; block <= 0x20; block += 1) {
    extra.push([0x00130000 + block, shortEl(0x0013, block, "LO", text(`BLK${block.toString(16)}`))]);
    for (let low = 0; low < 256; low += 1) {
      const element = (block << 8) | low;
      extra.push([0x00130000 + element, shortEl(0x0013, element, "LO", text("V"))]);
    }
  }
  return ctFile(5, null, text("Cap^Rows"), extra);
}

function writeFolders(folder) {
  const files = {
    cap: capFile(),
    main: mainFile(),
    latin1: ctFile(2, text("ISO_IR 100"), NAME_LATIN1, []),
    iso2022: ctFile(3, text("ISO 2022 IR 6\\ISO 2022 IR 100"), text("Test^Name"), []),
    deep64: ctFile(4, null, text("Deep^Tree"), [[0x0040a730, contentTree(64, "LEAF64", false)]]),
    // The local copy of the remote half's staged bytes.
    remote: remoteImageFile(),
  };
  for (const [name, bytes] of Object.entries(files)) {
    mkdirSync(join(folder, name));
    writeFileSync(join(folder, name, `${name}.dcm`), bytes);
  }
  // Two files in two series, X and Y, for the stale sentence case.
  mkdirSync(join(folder, "xy"));
  writeFileSync(join(folder, "xy", "x.dcm"), ctFile(6, null, text("X^File"), []));
  writeFileSync(join(folder, "xy", "y.dcm"), ctFile(7, null, text("Y^File"), []));
}

async function openFolder(browser, url, folder, setup) {
  const page = await newRemoteObservationPage(browser, { viewport: { width: 1400, height: 760 } });
  page.setDefaultTimeout(20000);
  const errors = [];
  page.on("pageerror", (error) => errors.push(String(error)));
  if (setup) await setup(page);
  await page.goto(url);
  await page.locator("#folder").setInputFiles(folder);
  await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("1 series."));
  await page.waitForFunction(() => {
    const node = document.querySelector('.cell[data-cell="0"] canvas.view');
    return node && node.width === 32 && displayedImage(activeViewport());
  });
  return { page, errors };
}

// Opens the sheet and answers the painted table and the reply's rows, as
// the page parsed them from the one `/headers` reply. The click empties
// `headerRows` before it asks, so the rows read here are this reply's.
async function openSheet(page) {
  await viewerAction(page.locator("#headers"), "click");
  await page.waitForFunction(() => headerRows.length > 0 && document.querySelectorAll("#header-rows tr[data-kind]").length > 0);
  const rows = await page.evaluate(() => headerRows);
  return { rows, table: await table(page) };
}

const table = (page) => page.evaluate(() => Array.from(document.querySelectorAll("#header-rows tr")).map((row) => ({
  kind: row.dataset.kind,
  depth: Number(row.dataset.depth),
  cells: Array.from(row.cells).map((cell) => cell.textContent),
  span: row.cells[0].colSpan,
  pad: parseFloat(getComputedStyle(row.cells[0]).paddingLeft),
  children: Array.from(row.cells).reduce((sum, cell) => sum + cell.children.length, 0),
  current: row.getAttribute("aria-current") === "true",
})));

function byTag(painted) {
  const map = new Map();
  for (const row of painted) if (row.kind === "element") map.set(row.cells[0], row);
  return map;
}

function expectRow(problems, rows, tag, expected) {
  const row = rows.get(tag);
  if (!row) {
    problems.push(`no row for ${tag}`);
    return;
  }
  const want = [tag, ...expected];
  if (JSON.stringify(row.cells) !== JSON.stringify(want)) problems.push(`${tag}: painted ${JSON.stringify(row.cells)}, expected ${JSON.stringify(want)}`);
}

async function filterTo(page, query) {
  await page.locator("#filter").fill(query);
  return page.evaluate(() => ({
    count: document.getElementById("filter-count").textContent,
    tags: Array.from(document.querySelectorAll("#header-rows tr")).map((row) => row.cells[0].textContent),
    current: Array.from(document.querySelectorAll("#header-rows tr")).findIndex((row) => row.getAttribute("aria-current") === "true"),
  }));
}

// The current stop, its index among the shown rows, and whether its whole
// box is inside the scrolling table below the sticky head.
const stop = (page) => page.evaluate(() => {
  const rows = Array.from(document.querySelectorAll("#header-rows tr"));
  const at = rows.findIndex((row) => row.getAttribute("aria-current") === "true");
  const wrap = document.querySelector(".table-wrap").getBoundingClientRect();
  const head = document.querySelector(".table-wrap thead").getBoundingClientRect();
  const box = at >= 0 ? rows[at].getBoundingClientRect() : null;
  return {
    at,
    marked: rows.filter((row) => row.classList.contains("current")).length,
    count: document.getElementById("filter-count").textContent,
    visible: Boolean(box) && box.top >= head.bottom - 1 && box.bottom <= wrap.bottom + 1,
    scrolled: document.querySelector(".table-wrap").scrollTop,
  };
});

function checkMain(problems, rows, painted) {
  // AC8. The keys, in order, and every kind one of the five.
  for (const row of rows) {
    if (JSON.stringify(Object.keys(row)) !== JSON.stringify(KEYS)) {
      problems.push(`AC8: a row's keys are ${JSON.stringify(Object.keys(row))}`);
      break;
    }
  }
  if (!rows.every((row) => KINDS.has(row.kind))) problems.push("AC1: a row has no known kind");
  if (painted.length !== rows.length) problems.push(`AC1: ${painted.length} rows painted for ${rows.length} rows`);
  if (!painted.every((row) => KINDS.has(row.kind))) problems.push("AC1: a painted row has no kind");

  // AC1. The section first, the file meta rows next.
  const first = painted[0];
  if (!first || first.kind !== "section" || first.span !== 5 || JSON.stringify(first.cells) !== '["File Meta Information"]') {
    problems.push(`AC1: the first row is ${JSON.stringify(first)}`);
  }
  const shown = byTag(painted);
  const metaEnd = painted.findIndex((row, index) => index > 0 && !row.cells[0].startsWith("(0002,"));
  if (!(metaEnd > 1)) problems.push("AC1: no file meta rows follow the section");
  expectRow(problems, shown, "(0002,0010)", ["UI", "TransferSyntaxUID", "1", EXPLICIT_LE]);
  expectRow(problems, shown, "(0008,1140)[0].(0008,1155)", ["UI", "ReferencedSOPInstanceUID", "1", "2.25.24901"]);
  expectRow(problems, shown, "(0008,1140)[1].(0008,1155)", ["UI", "ReferencedSOPInstanceUID", "1", "2.25.24902"]);
  expectRow(problems, shown, "(0040,0275)[0].(0040,0008)[0].(0008,0100)", ["SH", "CodeValue", "1", "CODE1"]);
  expectRow(problems, shown, "(7FE0,0010)", ["OW", "PixelData", "1", `${32 * 32 * 2} bytes`]);
  for (const [tag, depth] of [["(0008,0060)", 0], ["(0008,1140)[0].(0008,1155)", 1], ["(0040,0275)[0].(0040,0008)[0].(0008,0100)", 2]]) {
    if (shown.get(tag) && shown.get(tag).depth !== depth) problems.push(`AC1: ${tag} is at depth ${shown.get(tag).depth}, not ${depth}`);
  }

  // AC2, the browser rows.
  expectRow(problems, shown, "(0028,0030)", ["DS", "PixelSpacing", "2", "0.5\\1.25"]);
  expectRow(problems, shown, "(0011,1101)", ["OB", "BULKCO", "1", "1\\2\\3\\4"]);
  expectRow(problems, shown, "(0008,1140)", ["SQ", "ReferencedImageSequence", "1", "2 items"]);
  expectRow(problems, shown, "(0008,1115)", ["SQ", "ReferencedSeriesSequence", "0", "0 items"]);
  expectRow(problems, shown, "(0008,0090)", ["PN", "ReferringPhysicianName", "0", ""]);
  expectRow(problems, shown, "(0011,0010)", ["LO", "PrivateCreator", "1", "ACME"]);
  expectRow(problems, shown, "(0011,1001)", ["LO", "ACME", "1", "ZEBRA1"]);
  expectRow(problems, shown, "(6001,0010)", ["LO", "PrivateCreator", "1", "OVLCO"]);
  expectRow(problems, shown, "(6001,1010)", ["LO", "OVLCO", "1", "X1"]);
  expectRow(problems, shown, "(0011,1102)", ["UN", "BULKCO", "1", "66 bytes"]);
  expectRow(problems, shown, "(0018,9306)", ["FD", "SingleCollimationWidth", "1", "0.625"]);
  if (shown.has("(0008,0020)")) problems.push("AC2: an absent element has a row");
  // The Name cell shows the creator because the keyword is empty, per the
  // contract, and the reply keeps the two apart.
  const privateRow = rows.find((row) => row.tag === "(0011,1001)");
  if (!privateRow || privateRow.name !== "" || privateRow.creator !== "ACME") problems.push(`AC2: (0011,1001) replied ${JSON.stringify(privateRow)}`);

  // AC3.
  expectRow(problems, shown, "(0011,1103)", ["UT", "BULKCO", "1", "A".repeat(1024) + " [truncated]"]);
  expectRow(problems, shown, "(0011,1104)", ["UT", "BULKCO", "1", "B".repeat(1024)]);

  // AC4. Ten levels in full, no marker, and the Tag cell indented by depth.
  const leaf = "(0040,A730)[0].".repeat(10) + "(0040,A160)";
  expectRow(problems, shown, leaf, ["UT", "TextValue", "1", "LEAF"]);
  if (shown.get(leaf) && shown.get(leaf).depth !== 10) problems.push(`AC4: the leaf is at depth ${shown.get(leaf).depth}`);
  if (painted.some((row) => row.kind === "depth-cap" || row.kind === "row-cap")) problems.push("AC4: the main file painted a marker");
  checkIndent(problems, painted, "main");

  // AC6. Text, never markup, in every cell.
  expectRow(problems, shown, "(0020,4000)", ["LT", "ImageComments", "1", MARKUP]);
  const nested = painted.filter((row) => row.children > 0);
  if (nested.length) problems.push(`AC6: ${nested.length} rows hold a child element, ${JSON.stringify(nested[0])}`);

  // AC15. The UTF-8 name, and one notice after the nested unrecognised term.
  expectRow(problems, shown, "(0010,0010)", ["PN", "PatientName", "1", NAME]);
  const notices = painted.map((row, index) => [row, index]).filter(([row]) => row.kind === "notice");
  const declared = painted.findIndex((row) => row.kind === "element" && row.cells[0] === "(0008,1140)[1].(0008,0005)");
  if (notices.length !== 1) problems.push(`AC15: the main file painted ${notices.length} notices, ${JSON.stringify(notices.map(([row]) => row.cells))}`);
  else {
    const [notice, index] = notices[0];
    if (index !== declared + 1) problems.push(`AC15: the notice is row ${index}, the nested declaration row ${declared}`);
    if (notice.depth !== 1 || notice.span !== 5 || !notice.cells[0].startsWith("(0008,1140)[1].(0008,0005) ")) problems.push(`AC15: the nested notice is ${JSON.stringify(notice)}`);
    if (notice.cells[0].includes("999")) problems.push("AC15: the notice echoes the declared value");
  }
}

// PS3.5 7.5 nesting shown as indentation. Rows of one depth share one inset,
// and each deeper level is inset further by the same step.
function checkIndent(problems, painted, label) {
  const insets = new Map();
  for (const row of painted) {
    if (!insets.has(row.depth)) insets.set(row.depth, row.pad);
    else if (insets.get(row.depth) !== row.pad) problems.push(`AC4 ${label}: two rows at depth ${row.depth} are inset ${insets.get(row.depth)} and ${row.pad}`);
  }
  const base = insets.get(0);
  const step = insets.get(1) - base;
  if (!(step > 0)) problems.push(`AC4 ${label}: depth 1 is inset ${insets.get(1)} against ${base} at depth 0`);
  for (const [depth, pad] of insets) {
    if (Math.abs(pad - (base + depth * step)) > 0.01) problems.push(`AC4 ${label}: depth ${depth} is inset ${pad}, not ${base + depth * step}`);
  }
}

async function checkFilter(problems, page) {
  // AC7, one field at a time, each query held by exactly one field.
  const fields = [
    ["tag", "(0020,4000)", ["(0020,4000)"]],
    ["VR", "fd", ["(0018,9306)"]],
    ["name", "slicethickness", ["(0018,0050)"]],
    ["creator", "acme", ["(0011,0010)", "(0011,1001)"]],
    ["value", "zebra1", ["(0011,1001)"]],
  ];
  for (const [field, query, tags] of fields) {
    const found = await filterTo(page, query);
    if (JSON.stringify(found.tags) !== JSON.stringify(tags)) problems.push(`AC7 ${field}: "${query}" kept ${JSON.stringify(found.tags)}`);
    if (found.count !== `1 of ${tags.length}` || found.current !== 0) problems.push(`AC7 ${field}: the counter reads "${found.count}" on stop ${found.current}`);
  }
  const controls = () => page.evaluate(() => [document.getElementById("filter-prev").disabled, document.getElementById("filter-next").disabled].join(" "));
  const empty = await filterTo(page, "");
  if (empty.count !== "" || (await controls()) !== "true true") problems.push(`AC7: an empty query reads "${empty.count}" with controls disabled ${await controls()}`);
  const none = await filterTo(page, "no such text here");
  if (none.tags.length !== 0 || none.count !== "no matches") problems.push(`AC7: an unmatched query kept ${none.tags.length} rows, counter "${none.count}"`);
  if ((await controls()) !== "true true") problems.push(`AC7: with no match the controls are disabled ${await controls()}`);
  await page.locator("#filter").press("Enter");
  await page.locator("#filter").press("Shift+Enter");
  const stillNone = await stop(page);
  if (stillNone.count !== "no matches" || stillNone.marked !== 0) problems.push(`AC7: Enter with no match left "${stillNone.count}", ${stillNone.marked} marked`);
  await filterTo(page, "fd");
  if ((await controls()) !== "false false") problems.push(`AC7: with a match the controls are disabled ${await controls()}`);
  await page.locator("#filter").press("Enter");
  const oneNext = await stop(page);
  await page.locator("#filter").press("Shift+Enter");
  const oneBack = await stop(page);
  if (`${oneNext.at} ${oneNext.count} ${oneBack.at} ${oneBack.count}` !== "0 1 of 1 0 1 of 1") problems.push(`AC7: the one match walked to ${JSON.stringify([oneNext, oneBack])}`);

  // The same tag in two items is two stops.
  const twice = await filterTo(page, "(0008,1155)");
  const pair = ["(0008,1140)[0].(0008,1155)", "(0008,1140)[1].(0008,1155)"];
  if (JSON.stringify(twice.tags) !== JSON.stringify(pair)) problems.push(`AC7: "(0008,1155)" kept ${JSON.stringify(twice.tags)}`);
  const walk = [];
  await page.locator("#filter").press("Enter");
  walk.push(await stop(page));
  await page.locator("#filter").press("Enter");
  walk.push(await stop(page));
  await page.locator("#filter").press("Shift+Enter");
  walk.push(await stop(page));
  await page.locator("#filter-next").click();
  walk.push(await stop(page));
  await page.locator("#filter-prev").click();
  walk.push(await stop(page));
  const seen = walk.map((entry) => `${entry.at} ${entry.count} ${entry.marked}`).join(", ");
  if (seen !== "1 2 of 2 1, 0 1 of 2 1, 1 2 of 2 1, 0 1 of 2 1, 1 2 of 2 1") problems.push(`AC7: the walk over two items was ${seen}`);

  // Every match of the content tree in order, each stop in view. The tree
  // holds 10 sequence rows, 2 code rows in each of 9 items and 3 rows in
  // the innermost item, so 31 rows carry (0040,A730) in their path.
  const tree = await filterTo(page, "(0040,a730)");
  if (tree.tags.length !== 31 || tree.count !== "1 of 31") problems.push(`AC7: the tree query kept ${tree.tags.length} rows, counter "${tree.count}"`);
  const order = [];
  let hidden = 0;
  for (let index = 0; index < 31; index += 1) {
    const now = await stop(page);
    order.push(now.at);
    if (!now.visible) hidden += 1;
    await page.locator("#filter").press("Enter");
  }
  const back = await stop(page);
  if (JSON.stringify(order) !== JSON.stringify(Array.from({ length: 31 }, (_, index) => index))) problems.push(`AC7: Enter stopped at ${JSON.stringify(order)}`);
  if (hidden) problems.push(`AC7: ${hidden} stops were not scrolled into view`);
  if (back.at !== 0) problems.push(`AC7: Enter after the last stop went to ${back.at}`);
  await page.locator("#filter").press("Shift+Enter");
  const last = await stop(page);
  if (last.at !== 30 || !last.visible || !(last.scrolled > 0)) problems.push(`AC7: Shift+Enter from the first stop is ${JSON.stringify(last)}`);
  await page.locator("#filter").fill("");
  const cleared = await stop(page);
  if (cleared.count !== "" || cleared.marked !== 0) problems.push(`AC7: an empty filter leaves counter "${cleared.count}" and ${cleared.marked} marked`);
}

// The plan's marker table, served to the real page for the kinds a parse
// cannot reach. The depth-cap path has 64 `[0].` segments, as AC4 states.
function markerReply() {
  const empty = { vr: "", name: "", vm: null, creator: "", clipped: false, bulk: false };
  const deep = "(0040,A730)[0].".repeat(64) + "(0040,A730)";
  return [
    { tag: "", ...empty, value: "File Meta Information", depth: 0, kind: "section" },
    { tag: "(0008,0060)", vr: "CS", name: "Modality", value: "CT", vm: 1, depth: 0, creator: "", clipped: false, bulk: false, kind: "element" },
    { tag: deep, vr: "SQ", name: "ContentSequence", value: "1 items", vm: 1, depth: 64, creator: "", clipped: false, bulk: false, kind: "element" },
    { tag: deep, ...empty, value: "deeper elements omitted", depth: 64, kind: "depth-cap" },
    { tag: "", ...empty, value: "further elements omitted", depth: 0, kind: "row-cap" },
  ].map((row) => Object.fromEntries(KEYS.map((key) => [key, row[key]])));
}

async function observeReadSearch(page, receipt) {
  const control = await receipt.filter(page);
  const first = await filterTo(page, "(0008,1155)");
  await page.locator("#filter").press("Enter");
  const next = await stop(page);
  await page.locator("#filter").press("Shift+Enter");
  const previous = await stop(page);
  await page.locator("#filter").fill("");
  const cleared = await stop(page);
  const row = entry => [entry.at, entry.count, entry.visible && entry.marked === 1];
  return { control, first, next: row(next), previous: row(previous), cleared: [cleared.count, cleared.marked] };
}

export async function observeMetadata(url, chromium, folder, read = null) {
  const problems = [];
  const notes = [];
  const browser = await chromium.launch({ headless: true });
  try {
    const { page, errors } = await openFolder(browser, url, join(folder, "main"));
    const named = await read?.start("local", url);
    const control = await named?.reach(page);
    const previousOwner = named && await headersSourceOwner(page, "local");
    const opened = named ? await observeLocalHeadersRequest(page, url, () => openSheet(page)) : null;
    const { rows, table: painted } = opened ? opened.sheet : await openSheet(page);
    checkMain(problems, rows, painted);
    await checkFilter(problems, page);
    if (named) {
      const owner = await headersSourceOwner(page, "local");
      const search = await observeReadSearch(page, named);
      const route = { previousOwner, attempts: opened.attempts };
      await named.settle(control, { owner, after: await headersSourceOwner(page, "local"), route, search });
    }
    // Read after the filter walk, so a page error from Enter on no match
    // is seen here.
    if (errors.length) problems.push(`main: page errors ${JSON.stringify(errors)}`);
    notes.push(`main: ${rows.length} rows`);
    await page.close();

    // AC12. Headers must paint the same rows with graphics APIs and the
    // independent Checks reader unavailable.
    const flat = await chromium.launch({ headless: true, args: ["--disable-3d-apis", "--disable-gpu"] });
    try {
      const workers = [];
      const bare = await openFolder(flat, url, join(folder, "main"), async (target) => {
        await target.route("**/lib/ocelli-core/conformance.js", (route) => route.abort());
        target.on("request", (request) => {
          const path = new URL(request.url()).pathname;
          if (path.endsWith("/render-worker.js") || path.endsWith("/decode-worker.js")) workers.push(path);
        });
        return target.addInitScript(() => {
        Object.defineProperty(Navigator.prototype, "gpu", { get: () => undefined, configurable: true });
        const context = HTMLCanvasElement.prototype.getContext;
        HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
          return kind === "webgl2" || kind === "webgpu" ? null : context.call(this, kind, ...rest);
        };
        });
      });
      const again = await openSheet(bare.page);
      const gpu = await bare.page.evaluate(() => typeof navigator.gpu);
      if (gpu !== "undefined") problems.push(`AC12: navigator.gpu is ${gpu} on the bare page`);
      if (JSON.stringify(again.table) !== JSON.stringify(painted)) problems.push("AC12: the sheet painted other rows with no GPU");
      if (JSON.stringify(again.rows) !== JSON.stringify(rows)) problems.push("AC12: the reply differs with no GPU");
      if (bare.errors.length) problems.push(`AC12: page errors ${JSON.stringify(bare.errors)}`);
      if (workers.length) problems.push(`AC12: the local Headers path requested ${JSON.stringify(workers)}`);
      await bare.page.waitForFunction(() => document.getElementById("checks-message").textContent.includes("The checks need the library build."));
    } finally {
      await flat.close();
    }

    // AC15, ISO_IR 100: the same name, no notice.
    const latin = await openFolder(browser, url, join(folder, "latin1"));
    const latinSheet = await openSheet(latin.page);
    const latinRows = byTag(latinSheet.table);
    expectRow(problems, latinRows, "(0010,0010)", ["PN", "PatientName", "1", NAME]);
    if (latinSheet.table.some((row) => row.kind === "notice")) problems.push("AC15: an applied ISO_IR 100 painted a notice");
    await latin.page.close();

    // AC15, an ISO 2022 multi-term set.
    const extension = await openFolder(browser, url, join(folder, "iso2022"));
    const extensionSheet = await openSheet(extension.page);
    const at = extensionSheet.table.findIndex((row) => row.kind === "element" && row.cells[0] === "(0008,0005)");
    const notice = extensionSheet.table[at + 1];
    const others = extensionSheet.table.filter((row) => row.kind === "notice").length;
    if (!notice || notice.kind !== "notice" || notice.span !== 5 || notice.cells[0] !== "(0008,0005) code extensions not applied" || others !== 1) {
      problems.push(`AC15: after the ISO 2022 declaration ${JSON.stringify(notice)}, ${others} notices`);
    }
    await extension.page.close();

    // AC4, exactly 64 open sequences parse and walk with no marker.
    const deep = await openFolder(browser, url, join(folder, "deep64"));
    const deepSheet = await openSheet(deep.page);
    const deepLeaf = "(0040,A730)[0].".repeat(64) + "(0040,A160)";
    const deepRows = byTag(deepSheet.table);
    expectRow(problems, deepRows, deepLeaf, ["UT", "TextValue", "1", "LEAF64"]);
    if (deepRows.get(deepLeaf) && deepRows.get(deepLeaf).depth !== 64) problems.push(`AC4: the 64-deep leaf is at depth ${deepRows.get(deepLeaf).depth}`);
    if (deepSheet.table.some((row) => row.kind === "depth-cap")) problems.push("AC4: 64 open sequences painted a depth marker");
    checkIndent(problems, deepSheet.table, "deep64");
    notes.push(`deep64: ${deepSheet.table.length} rows`);
    await deep.page.close();

    // AC5, the row cap from a real parse: 4096 rows, then the marker once.
    const capped = await openFolder(browser, url, join(folder, "cap"));
    const capSheet = await openSheet(capped.page);
    const last = capSheet.table[capSheet.table.length - 1];
    const capMarkers = capSheet.table.filter((row) => row.kind === "row-cap").length;
    if (capSheet.table.length !== 4097 || capMarkers !== 1 || !last || last.kind !== "row-cap" || last.span !== 5 || JSON.stringify(last.cells) !== '["further elements omitted"]') {
      problems.push(`AC5: the capped file painted ${capSheet.table.length} rows, ${capMarkers} row-cap markers, last ${JSON.stringify(last)}`);
    }
    notes.push(`cap: ${capSheet.table.length} rows`);
    await capped.page.close();

    // AC4 and AC5, the markers a parse cannot reach, served by a route.
    const routed = await openFolder(browser, url, join(folder, "main"), (target) => target.route("**/headers", (route) => route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify(markerReply()),
    })));
    const markers = await openSheet(routed.page);
    const kinds = markers.table.map((row) => `${row.kind} ${row.span} ${row.cells.length}`).join(", ");
    if (kinds !== "section 5 1, element 1 5, element 1 5, depth-cap 5 1, row-cap 5 1") problems.push(`AC5: the marker rows painted as ${kinds}`);
    const cap = markers.table[3];
    if (cap && !(cap.cells[0].endsWith(" deeper elements omitted") && cap.cells[0].split("[0].").length - 1 === 64)) problems.push(`AC4: the depth marker reads ${cap.cells[0]}`);
    const found = await filterTo(routed.page, "deeper elements omitted");
    if (found.tags.length !== 1 || found.count !== "1 of 1") problems.push(`AC4: the filter found ${found.tags.length} depth markers, counter "${found.count}"`);
    await routed.page.close();

    // A refused /headers shows its sentence, and filter input keeps it.
    const LOCAL_REFUSAL = "synthetic refusal sentence";
    const refused = await openFolder(browser, url, join(folder, "main"), (target) => target.route("**/headers", (route) => route.fulfill({
      status: 422,
      contentType: "text/plain",
      body: LOCAL_REFUSAL,
    })));
    await viewerAction(refused.page.locator("#headers"), "click");
    const message = () => refused.page.evaluate(() => {
      const shown = Array.from(document.querySelectorAll("#header-rows tr"));
      return shown.length === 1 && !shown[0].dataset.kind ? shown[0].cells[0].textContent : `${shown.length} rows`;
    });
    await refused.page.waitForFunction((value) => document.querySelector("#header-rows tr td")?.textContent === value, LOCAL_REFUSAL);
    await refused.page.locator("#filter").fill("acme");
    const typed = await message();
    await refused.page.locator("#filter").fill("");
    const cleared = await message();
    if (typed !== LOCAL_REFUSAL || cleared !== LOCAL_REFUSAL) problems.push(`AC7: filter input over a refusal shows "${typed}" then "${cleared}"`);
    await refused.page.close();

    // File X's sheet is refused and closed. File Y's sheet then opens with
    // its reply held: the table is empty and shows no sentence while the
    // reply is pending, and a valid empty reply shows no X sentence either.
    const xy = await newRemoteObservationPage(browser, { viewport: { width: 1400, height: 760 } });
    xy.setDefaultTimeout(20000);
    const xyHeld = [];
    let xyRefuse = true;
    await xy.route("**/headers", (route) => {
      if (xyRefuse) return route.fulfill({ status: 422, contentType: "text/plain", body: LOCAL_REFUSAL });
      xyHeld.push(route);
      return undefined;
    });
    await xy.goto(url);
    await xy.locator("#folder").setInputFiles(join(folder, "xy"));
    await xy.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("2 series."));
    await xy.waitForFunction(() => displayedImage(activeViewport()));
    const fileX = await xy.evaluate(() => displayedImage(activeViewport()).file.name);
    await viewerAction(xy.locator("#headers"), "click");
    await xy.waitForFunction((value) => document.querySelector("#header-rows tr td")?.textContent === value, LOCAL_REFUSAL);
    await xy.evaluate(() => closeModal());
    xyRefuse = false;
    await xy.evaluate((name) => {
      const vp = activeViewport();
      const key = [...seriesByKey.keys()].find((candidate) => candidate !== vp.seriesKey);
      loadSeries(vp, key);
      return name;
    }, fileX);
    await xy.waitForFunction((name) => displayedImage(activeViewport())?.file.name !== name, fileX);
    await viewerAction(xy.locator("#headers"), "click");
    await xy.waitForFunction(() => !document.getElementById("modal").hidden);
    for (let wait = 0; wait < 100 && !xyHeld.length; wait += 1) await xy.waitForTimeout(50);
    if (!xyHeld.length) problems.push("AC7: Y's /headers request was never held");
    const xyRows = () => xy.evaluate(() => document.querySelectorAll("#header-rows tr").length);
    const xyPending = await xyRows();
    await xy.locator("#filter").fill("acme");
    const xyTyped = await xyRows();
    await xy.locator("#filter").fill("");
    for (const route of xyHeld.splice(0)) await route.fulfill({ status: 200, contentType: "application/json", body: "[]" });
    await xy.waitForTimeout(200);
    const xyEmpty = await xyRows();
    const xyText = await xy.evaluate(() => document.getElementById("header-rows").textContent);
    if (xyPending !== 0 || xyTyped !== 0) problems.push(`AC7: Y's pending sheet shows ${xyPending} rows, then ${xyTyped} under a filter, not an empty table`);
    if (xyEmpty !== 0 || xyText.includes(LOCAL_REFUSAL)) problems.push(`AC7: Y's empty reply shows ${xyEmpty} rows, the earlier sentence present: ${xyText.includes(LOCAL_REFUSAL)}`);
    // AC13. Read the same summary while allowing the separate workflow details.
    const more = await (await fetch(new URL("more", url))).text();
    const row = await moreSummary(xy, more, "F-249", "Metadata browser");
    await xy.close();
    if (row?.heading !== "Metadata browser" || row.reference !== "Metadata APIs. Browser UI belongs to the host" ||
        row.library !== "Typed metadata and row walk built" || row.label !== "Implemented" || row.status !== "done" ||
        !row.description.startsWith("The Headers sheet of a local file or of a displayed DICOMweb instance")) {
      problems.push("AC13: the served More matrix does not carry the metadata browser row");
    }
    if (more.includes("Recursive browsing, comparison and copy workflows remain")) problems.push("AC13: the More section keeps the partial sentence");
    if (more.includes("Over a DICOMweb frame the sheet is not available yet") || more.includes("The sheet over a DICOMweb frame remains")) problems.push("AC13: the More page still says the remote sheet is not available");
    if (!more.includes("Checks reads the same staged instance and shares its report across frames")) problems.push("AC13: the More section does not describe staged Checks");
    const readme = readFileSync(new URL("../../../../README.md", import.meta.url), "utf8");
    if (readme.includes("the sheet\n   is not available yet")) problems.push("AC13: the README still says the remote sheet is not available");
    return { problems, notes, chromium: browser.version() };
  } finally {
    await browser.close();
  }
}

// ---------------------------------------------------------------------------
// The remote half, over F-202's synthetic DICOMweb upstream. The viewer runs
// on a fixed free port, because the upstream answers CORS for one origin, as
// compare.mjs's AC9 does.

const REMOTE_STUDY = "2.25.24990";
const REMOTE_SERIES = "2.25.24991";
const REMOTE_IMAGE = "2.25.24992";
const REMOTE_WAVE = "2.25.24993";
const REMOTE_CHECKS_CASE = "2.25.26094";
// AC18's sentinels, planted as the staged instance's Patient Name and
// Patient ID. Each must reach the rows, and none may reach a console line,
// a page error or a status line.
const SENTINEL_NAME = "Zqsentinel^Vexpatient";
const SENTINEL_ID = "ZQ-SENTINEL-7731";
const SENTINELS = [SENTINEL_NAME, "Zqsentinel", SENTINEL_ID];
const FETCHED = "The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.";
const SHOWN = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";
const SHOWN_WAVE = "Showing the remote waveform. ECG controls change this remote view. Show local returns the local source.";
const IDLE = "The DICOMweb panel is idle.";
const FAILED = "The remote workers failed. Fetch the instance and display it again.";
// The plan's registered sentences, transcribed from its Scope and AC10 and
// AC11, never read from the page.
const NOT_STAGED = "no instance is staged in the decode worker";
const NOT_IMAGE = "the rows of a remote waveform are not available";
const WRONG_UID = "the staged instance is not the one displayed";
const UNREAD = "the rows could not be read. Display again and reopen the sheet.";
const CHECKS_UNAVAILABLE = "The staged image is unavailable for Checks. Display it again to retry.";
const CHECKS_WAVEFORM = "Checks are unavailable for this remote waveform because its staged parse has been released.";
// The lead amendment after the remote wasm slice: the request and the reply.
const ENVELOPE = ["kind", "id", "requestToken", "generation", "decodeGeneration", "study", "series", "instance"];
const REPLY = [...ENVELOPE, "parseCount", "rows"];
const REPO = fileURLToPath(new URL("../../../../", import.meta.url));
const PROBE = join(REPO, "crates/ocelli-wasm/target/decode-trap-probe");
const PROBE_BUILD = ["build", "crates/ocelli-wasm", "--target", "web", "--out-dir", "target/decode-trap-probe", "--",
  "--no-default-features", "--features", "decode-worker,panic-probe"];

// The staged image is the local main file's data set under the remote UID
// triple, with the sentinels as its patient values, so its rows hold every
// row kind the local half asserts.
function remoteImageFile() {
  return mainFile(text(SENTINEL_NAME), { study: REMOTE_STUDY, series: REMOTE_SERIES, instance: REMOTE_IMAGE, patientId: SENTINEL_ID });
}

// Secondary Capture is outside the scoped Presence modules. This image
// carries two independent PS3.5 6.2 violations: LO longer than 64 and AS
// without a D, W, M or Y suffix. The selected UID triple stays valid.
function remoteChecksFile() {
  return ctFile(1, null, text("Synthetic"), [
    [0x00080080, shortEl(0x0008, 0x0080, "LO", text("Q".repeat(66)))],
    [0x00101010, shortEl(0x0010, 0x1010, "AS", text("040 "))],
  ], { study: REMOTE_STUDY, series: REMOTE_SERIES, instance: REMOTE_CHECKS_CASE,
    sopClass: "1.2.840.10008.5.1.4.1.1.7.3", frames: 2 });
}

// A three-channel ECG, PS3.3 C.10.9, staged as a remote waveform, which
// keeps no parsed object, so its sheet is refused not-image.
function remoteWaveFile() {
  const sop = "1.2.840.10008.5.1.4.1.1.9.1.2";
  const channels = ["I", "II", "III"].map((label) => Buffer.concat([
    shortEl(0x003a, 0x0203, "SH", text(label)), shortEl(0x003a, 0x021a, "US", u16(16)),
    shortEl(0x003a, 0x0210, "DS", text("0.001")), shortEl(0x003a, 0x0212, "DS", text("1")),
    shortEl(0x003a, 0x0213, "DS", text("0")), shortEl(0x003a, 0x0214, "DS", text("0")),
    sq(0x003a, 0x0211, [[shortEl(0x0008, 0x0100, "SH", text("mV"))]]),
  ]));
  const samples = Buffer.alloc(501 * 3 * 2);
  for (let index = 0; index < 501; index += 1) for (let channel = 0; channel < 3; channel += 1) samples.writeInt16LE(500, (index * 3 + channel) * 2);
  const multiplex = [
    shortEl(0x003a, 0x0005, "US", u16(3)), shortEl(0x003a, 0x0010, "UL", u32(501)), shortEl(0x003a, 0x001a, "DS", text("500")),
    shortEl(0x003a, 0x0020, "SH", text("F249 synthetic")), sq(0x003a, 0x0200, channels.map((channel) => [channel])),
    shortEl(0x5400, 0x1004, "US", u16(16)), shortEl(0x5400, 0x1006, "CS", text("SS")), longEl(0x5400, 0x1010, "OW", samples),
  ];
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])), shortEl(0x0002, 0x0002, "UI", uid(sop)),
    shortEl(0x0002, 0x0003, "UI", uid(REMOTE_WAVE)), shortEl(0x0002, 0x0010, "UI", uid(EXPLICIT_LE)),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.249")),
  ]);
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(0x0002, 0x0000, "UL", u32(meta.length)), meta,
    shortEl(0x0008, 0x0016, "UI", uid(sop)), shortEl(0x0008, 0x0018, "UI", uid(REMOTE_WAVE)), shortEl(0x0008, 0x0060, "CS", text("ECG")),
    shortEl(0x0020, 0x000d, "UI", uid(REMOTE_STUDY)), shortEl(0x0020, 0x000e, "UI", uid(REMOTE_SERIES)),
    sq(0x5400, 0x0100, [multiplex]),
  ]);
}

async function freePort() {
  const server = createServer();
  await new Promise((resolve, reject) => { server.once("error", reject); server.listen(0, "127.0.0.1", resolve); });
  const port = server.address().port;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

// Runs in the page before its script. It records every `metadata` post to
// the decode worker and every reply the page receives from it, can rewrite
// one field of the next post, and can hold the next `metadata` reply so the
// suite delivers it, or a copy with one echoed field changed, by hand. Rows
// stay in page memory and are never logged.
function instrument({ bare, trapPlans }) {
  const meta = { posts: [], replies: [], hold: false, held: [], rewrite: null, errors: [], holdRender: false, renderHeld: [],
    checksPosts: [], checksReplies: [], checksRewrite: null, checksHold: false, checksHeld: null,
    openingPair: false, trapArms: [] };
  window.__meta = meta;
  window.addEventListener("error", (event) => meta.errors.push(String(event.message)));
  if (bare) {
    Object.defineProperty(Navigator.prototype, "gpu", { get: () => undefined, configurable: true });
    const context = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
      return kind === "webgl2" || kind === "webgpu" ? null : context.call(this, kind, ...rest);
    };
  }
  const Native = window.Worker;
  window.Worker = class extends Native {
    constructor(url, options) {
      const decodeSide = String(url).includes("decode-worker");
      if (decodeSide && meta.openingPair) {
        const plan = trapPlans[meta.trapArms.length];
        meta.trapArms.push(plan ? "armed" : "unarmed");
        if (plan) options = { ...options, name: "metadata-trap:" + JSON.stringify(plan) };
      }
      super(url, options);
      this.decodeSide = decodeSide;
      this.renderSide = String(url).includes("render-worker");
      this.checksIds = new Set();
    }
    postMessage(message, transfer) {
      if (this.decodeSide && message && message.kind === "metadata") {
        const rewrite = meta.rewrite;
        meta.rewrite = null;
        if (rewrite) message[rewrite.field] = rewrite.add === undefined ? rewrite.value : message[rewrite.field] + rewrite.add;
        meta.posts.push({ keys: Object.keys(message), ...message });
      }
      if (this.decodeSide && message?.kind === "checks-staged") {
        const rewrite = meta.checksRewrite;
        meta.checksRewrite = null;
        if (rewrite) message = { ...message, ...rewrite };
        this.checksIds.add(message.id);
        meta.checksPosts.push({ ...message });
      }
      return transfer === undefined ? super.postMessage(message) : super.postMessage(message, transfer);
    }
    set onmessage(handler) {
      if (this.renderSide && typeof handler === "function") {
        // A held render reply keeps the remote draw in flight.
        super.onmessage = (event) => {
          if (meta.holdRender) meta.renderHeld.push(() => handler(event));
          else handler(event);
        };
        return;
      }
      if (!this.decodeSide || typeof handler !== "function") {
        super.onmessage = handler;
        return;
      }
      super.onmessage = (event) => {
        const data = event.data;
        if (data && this.checksIds.has(data.id)) {
          this.checksIds.delete(data.id);
          const { report, ...shape } = data;
          meta.checksReplies.push({ ...shape, reportBytes: typeof report === "string" ? report.length : 0 });
          if (meta.checksHold && data.kind === "checks-staged") {
            meta.checksHold = false;
            meta.checksHeld = () => handler(event);
            return;
          }
        } else if (data && (data.kind === "metadata" || data.kind === "trap" || (data.kind === "status" && data.ok === false))) {
          meta.replies.push({ keys: Object.keys(data), ...data });
          if (data.kind === "metadata" && meta.hold) {
            meta.hold = false;
            meta.held.push({ handler, data });
            return;
          }
        }
        handler(event);
      };
    }
    get onmessage() {
      return super.onmessage;
    }
  };
  window.__releaseRender = () => {
    meta.holdRender = false;
    for (const deliver of meta.renderHeld.splice(0)) deliver();
  };
  window.__inject = (data) => {
    const held = meta.held[meta.held.length - 1];
    held.handler({ data: { ...data, id: held.data.id } });
  };
  window.__deliver = (field, add) => {
    const held = meta.held[meta.held.length - 1];
    const data = { ...held.data };
    if (field === "study" || field === "series" || field === "instance") data[field] = data[field] + ".9";
    else if (field) data[field] = data[field] + add;
    held.handler({ data });
  };
}

async function remotePage(context, origin, folder, bare, trapPlans = []) {
  const page = await newRemoteObservationPage(context, { viewport: { width: 1400, height: 760 } });
  page.setDefaultTimeout(30000);
  const lines = [];
  const errors = [];
  const headers = [], conformance = [];
  await page.route("**/conformance", (route) => route.abort());
  page.on("console", (message) => lines.push(message.text()));
  page.on("pageerror", (error) => errors.push(String(error)));
  page.on("request", (request) => {
    const { pathname } = new URL(request.url());
    if (pathname === "/headers") headers.push(request.url());
    if (pathname === "/conformance") conformance.push(pathname);
  });
  await page.addInitScript(instrument, { bare, trapPlans });
  await page.goto(`${origin}/`);
  if (trapPlans.length) {
    await page.evaluate(() => {
      const ensurePair = window.remotePairEnsure;
      window.remotePairEnsure = () => {
        window.__meta.openingPair = true;
        try { return ensurePair(); }
        finally { window.__meta.openingPair = false; }
      };
    });
  }
  await page.locator("#folder").setInputFiles(folder);
  await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("1 series."));
  await page.waitForFunction(() => {
    const node = document.querySelector('.cell[data-cell="0"] canvas.view');
    return node && node.width === 32 && displayedImage(activeViewport());
  });
  return { page, lines, errors, headers, conformance };
}

async function remoteState(page, expected) {
  await page.waitForFunction((value) => document.querySelector("#remote-state")?.textContent === value, expected, { timeout: 30000 });
}

async function browseRemote(page) {
  await page.click("#source-dicomweb");
  await page.locator("#remote-list button", { hasText: REMOTE_STUDY }).click();
  await page.locator("#remote-list button", { hasText: REMOTE_SERIES }).click();
  await page.locator("#remote-list button", { hasText: REMOTE_IMAGE }).waitFor();
}

async function displayRemote(page, instance, shown = SHOWN) {
  await page.evaluate(() => closeModal());
  await page.locator("#remote-list button", { hasText: instance }).click();
  await remoteState(page, FETCHED);
  await page.click("#remote-display");
  await remoteState(page, shown);
}

async function showLocal(page) {
  await page.evaluate(() => closeModal());
  await page.click("#remote-local");
  await remoteState(page, IDLE);
}

// The one message row the sheet shows when it paints no rows.
async function sheetMessage(page, expected) {
  await page.waitForFunction((value) => {
    const rows = document.querySelectorAll("#header-rows tr");
    return rows.length === 1 && !rows[0].dataset.kind && rows[0].cells[0].textContent === value;
  }, expected, { timeout: 15000 }).catch(() => {});
  return page.evaluate(() => {
    const rows = Array.from(document.querySelectorAll("#header-rows tr"));
    return rows.length === 1 && !rows[0].dataset.kind ? rows[0].cells[0].textContent : `${rows.length} rows`;
  });
}

const posts = (page) => page.evaluate(() => window.__meta.posts.length);
const painted = (page) => page.evaluate(() => document.querySelectorAll("#header-rows tr[data-kind]").length);

// Opens the sheet on the active cell, which must show the remote frame, and
// answers the rows, the painted table and the one post and reply it made.
async function openRemoteSheet(page, key) {
  const before = await posts(page);
  await page.evaluate(() => closeModal());
  if (key) await page.keyboard.press("d");
  else await viewerAction(page.locator("#headers"), "click");
  await page.waitForFunction(() => headerRows.length > 0 && document.querySelectorAll("#header-rows tr[data-kind]").length > 0);
  const result = await page.evaluate((from) => ({
    token: headerToken,
    epoch: remoteEpoch,
    decode: remoteOwner ? remoteOwner.decodeGeneration : null,
    rows: headerRows,
    sent: window.__meta.posts.slice(from),
    reply: window.__meta.replies.filter((reply) => reply.kind === "metadata").at(-1),
  }), before);
  return { ...result, table: await table(page) };
}

function checkEnvelope(problems, label, opened) {
  if (opened.sent.length !== 1) {
    problems.push(`AC9 ${label}: the open posted ${opened.sent.length} metadata messages`);
    return;
  }
  const post = opened.sent[0];
  if (JSON.stringify(post.keys) !== JSON.stringify(ENVELOPE)) problems.push(`AC9 ${label}: the post's keys are ${JSON.stringify(post.keys)}`);
  if (post.study !== REMOTE_STUDY || post.series !== REMOTE_SERIES || post.instance !== REMOTE_IMAGE) problems.push(`AC9 ${label}: the post names another triple`);
  if (post.generation !== opened.epoch || post.decodeGeneration !== opened.decode) problems.push(`AC9 ${label}: the post's generations are ${post.generation} and ${post.decodeGeneration}`);
  if (post.requestToken !== opened.token) problems.push(`AC9 ${label}: the post's requestToken is ${post.requestToken}, not the sheet token ${opened.token}`);
  const reply = opened.reply;
  if (!reply || JSON.stringify(reply.keys) !== JSON.stringify(REPLY)) problems.push(`AC9 ${label}: the reply's keys are ${JSON.stringify(reply && reply.keys)}`);
  else {
    if (reply.parseCount !== 1) problems.push(`AC9 ${label}: the live parse count is ${reply.parseCount}, not 1`);
    for (const key of ENVELOPE.slice(1)) if (reply[key] !== post[key]) problems.push(`AC9 ${label}: the reply's ${key} does not echo the post`);
  }
}

// AC18. No sentinel in a console line, a page error, a window error event
// or the status lines. The rows themselves must carry them, so the check is
// not vacuous.
async function noSentinel(problems, label, session, rows) {
  const surfaces = await session.page.evaluate(() => [
    ...window.__meta.errors,
    document.getElementById("status").textContent || "",
    document.getElementById("remote-state").textContent || "",
  ]);
  const seen = [...session.lines, ...session.errors, ...surfaces];
  for (const sentinel of SENTINELS) {
    if (seen.some((line) => line.includes(sentinel))) problems.push(`AC18 ${label}: a sentinel reached the console or an error surface`);
  }
  if (rows) {
    const values = rows.map((row) => row.value);
    if (!values.includes(SENTINEL_NAME) || !values.includes(SENTINEL_ID)) problems.push(`AC18 ${label}: the rows do not carry the planted sentinels`);
  }
}

async function checksState(page) {
  return page.evaluate(() => ({
    badge: document.getElementById("headers-badge").hidden,
    count: document.getElementById("headers-badge").textContent,
    message: document.getElementById("checks-message").textContent,
    wrap: document.getElementById("checks-wrap").hidden,
    rows: document.querySelectorAll("#checks-rows tr").length,
    findings: Array.from(document.querySelectorAll("#checks-rows tr"), (row) => Array.from(row.cells).slice(0, 4).map((cell) => cell.textContent)),
    modules: document.getElementById("checks-modules").textContent,
    section: document.getElementById("checks").textContent,
  }));
}

// Builds F-202 AC25's trap probe module on every run, so the trap evidence
// never runs on wasm older than the source, and fails by name when it
// cannot.
function ensureTrapProbe() {
  rmSync(PROBE, { recursive: true, force: true });
  const built = spawnSync("wasm-pack", PROBE_BUILD, { cwd: REPO, stdio: "inherit" });
  if (built.status !== 0 || !existsSync(join(PROBE, "ocelli_wasm_bg.wasm"))) {
    return `the decode trap probe module could not be built: wasm-pack ${PROBE_BUILD.join(" ")}`;
  }
  return null;
}

// The decode glue a trap context serves. It re-exports the probe build, whose
// `panic_probe_trigger` is a real wasm trap, and arms it on the `stage`th
// staged body or the `walk`th metadata walk of this one decode instance.
// The decode worker calls `panic_probe_trigger` after every `stage_body`, as
// F-202 AC25 arranges, so an unarmed stage is a no-op here.
function trapGlue() {
  return [
    'import * as probe from "./probe/ocelli_wasm.js";',
    'export * from "./probe/ocelli_wasm.js";',
    'export { default } from "./probe/ocelli_wasm.js";',
    'const prefix = "metadata-trap:";',
    'const plan = self.name.startsWith(prefix) ? JSON.parse(self.name.slice(prefix.length)) : {};',
    "let stages = 0;",
    "let walks = 0;",
    "export function panic_probe_trigger() { stages += 1; if (stages === plan.stage) probe.panic_probe_trigger(); }",
    "export function metadata(study, series, instance) { walks += 1; if (walks === plan.walk) probe.panic_probe_trigger(); return probe.metadata(study, series, instance); }",
  ].join("\n");
}

async function serveTrapModule(context) {
  await context.route(/\/lib\/ocelli-wasm-decode\//, async (route) => {
    const path = new URL(route.request().url()).pathname;
    if (path === "/lib/ocelli-wasm-decode/ocelli_wasm.js") {
      return route.fulfill({ status: 200, contentType: "text/javascript; charset=utf-8", body: trapGlue() });
    }
    if (path === "/lib/ocelli-wasm-decode/probe/ocelli_wasm.js") {
      return route.fulfill({ status: 200, contentType: "text/javascript; charset=utf-8", body: readFileSync(join(PROBE, "ocelli_wasm.js")) });
    }
    if (path === "/lib/ocelli-wasm-decode/probe/ocelli_wasm_bg.wasm") {
      return route.fulfill({ status: 200, contentType: "application/wasm", body: readFileSync(join(PROBE, "ocelli_wasm_bg.wasm")) });
    }
    return route.continue();
  });
}

// Asks the staged instance's walk again, straight to the decode worker, so
// an armed probe instance traps on it without the sheet asking.
async function walkAgain(page, id) {
  await page.evaluate((requestId) => {
    const owner = remoteOwner;
    remotePairs.get(owner.spawn).decode.postMessage({ kind: "metadata", id: requestId, requestToken: 0, generation: remoteEpoch,
      decodeGeneration: owner.decodeGeneration, study: owner.identity.studyUid, series: owner.identity.seriesUid, instance: owner.identity.instanceUid });
  }, id);
}

// One refusal and retry: the next post names another instance and is
// refused wrong-uid, then a plain open paints the rows.
async function refusalRetry(page) {
  await page.evaluate(() => { closeModal(); window.__meta.rewrite = { field: "instance", value: "2.25.249.9" }; });
  await viewerAction(page.locator("#headers"), "click");
  const refused = await sheetMessage(page, WRONG_UID);
  const retry = await openRemoteSheet(page, false);
  return { refused, rows: retry.rows };
}

async function observeStagedChecks(page, upstream, session, problems, notes, receipt) {
  const fetched = () => upstream.requests.filter((request) => request.path.includes(`/instances/${REMOTE_CHECKS_CASE}`)).length;
  const before = await page.evaluate(() => window.__meta.checksPosts.length);
  await page.evaluate(() => {
    window.__meta.checksRewrite = { decodeGeneration: 2147483647 };
  });
  await displayRemote(page, REMOTE_CHECKS_CASE);
  const canvas = page.locator('.cell[data-cell="1"] .remote-wrap canvas');
  const scrub = page.locator("#scrub");
  await scrub.focus();
  // Keep submitting actual remote frame selections across the original
  // 300 ms delay, settling each visible frame before the next key.
  for (const frame of [1, 0, 1, 0, 1, 0]) {
    await scrub.press(frame === 1 ? "End" : "Home");
    await page.waitForFunction((expected) => remoteOwner?.publishedFrame === expected, frame);
    await page.waitForTimeout(75);
  }
  await scrub.blur();
  if (await page.evaluate(() => window.__meta.checksPosts.length) !== before) {
    problems.push("f-260-staged: automatic Checks posted during the remote scroll burst");
  }
  const frame1 = await canvas.screenshot();
  await page.waitForFunction((from) => window.__meta.checksReplies.length > from, before);
  const stale = await page.evaluate(() => window.__meta.checksReplies.at(-1));
  if (stale.code !== "InvalidValue") problems.push(`f-260-staged: stale generation returned ${stale.code}`);

  await page.evaluate(() => { window.__meta.checksRewrite = { instance: "2.25.26095" }; });
  await openRemoteSheet(page, false);
  await page.waitForFunction(() => document.getElementById("checks-message").textContent !== "Checking.");
  const wrong = await page.evaluate(() => window.__meta.checksReplies.at(-1));
  if (wrong.code !== "wrong-uid" || (await checksState(page)).message !== CHECKS_UNAVAILABLE) {
    problems.push(`f-260-staged: changed identity returned ${wrong.code}`);
  }

  if (receipt) await receipt.reach(page);
  const cleanStart = receipt ? await page.evaluate(() => ({
    posts: window.__meta.checksPosts.length, replies: window.__meta.checksReplies.length,
  })) : null;
  const opened = await openRemoteSheet(page, false);
  await page.waitForFunction(() => document.getElementById("checks-message").textContent !== "Checking.");
  const report = await checksState(page);
  const cleanReply = receipt ? await page.evaluate(({ posts, replies }) => {
    const trace = window.__meta;
    const post = trace.checksPosts[posts], reply = trace.checksReplies[replies];
    return {
      request: post?.kind ?? null, reply: reply?.kind ?? null, requests: trace.checksPosts.length - posts,
      matchedReply: Boolean(reply?.reportBytes > 0 && post && trace.checksReplies.length - replies === 1
        && ["id", "decodeGeneration", "study", "series", "instance"].every(key => post[key] === reply[key])),
    };
  }, cleanStart) : null;
  const expected = [
    ["(0008,0080)", "InstitutionName", "VALUE-LENGTH", "PS3.5 6.2 Table 6.2-1"],
    ["(0010,1010)", "PatientAge", "AS-FORMAT", "PS3.5 6.2 Table 6.2-1"],
  ];
  if (report.message !== "2 findings." || JSON.stringify(report.findings) !== JSON.stringify(expected)
    || !report.modules.startsWith("Presence not checked") || report.section.includes("QQQQ") || report.section.includes("040")) {
    problems.push(`f-260-staged: unexpected finding rows or scope ${JSON.stringify(report.findings)}`);
  }
  const admitted = await page.evaluate(() => window.__meta.checksPosts.length);
  if (opened.reply?.parseCount !== 1 || fetched() !== 1 || admitted !== before + 3) {
    problems.push("f-260-staged: Checks used a new parse, fetch, or duplicate report request");
  }

  await page.evaluate(() => closeModal());
  if (!(await canvas.screenshot()).equals(frame1)) problems.push("f-260-staged: Checks changed the displayed canvas");
  await scrub.focus();
  await scrub.press("End");
  await scrub.blur();
  await page.waitForFunction(() => remoteOwner?.publishedFrame === 1);
  if ((await canvas.screenshot()).equals(frame1)) problems.push("f-260-staged: stepping frames did not change the displayed canvas");
  const moved = await openRemoteSheet(page, false);
  const reportReusedOnSecondFrame = (await checksState(page)).message === "2 findings."
    && moved.reply?.parseCount === 1 && fetched() === 1
    && await page.evaluate(() => window.__meta.checksPosts.length) === admitted;
  if (!reportReusedOnSecondFrame) {
    problems.push("f-260-staged: stepping to frame two changed the retained instance or rechecked its report");
  }

  const instanceFetches = fetched();

  // A new displayed owner starts with no report. Release the worker's held
  // parse before its quiet Checks request and observe the named refusal.
  await showLocal(page);
  await displayRemote(page, REMOTE_CHECKS_CASE);
  await page.evaluate(() => {
    const owner = remoteOwner;
    remotePairs.get(owner.spawn).decode.postMessage({ kind: "release", id: 999993, generation: owner.decodeGeneration });
  });
  await viewerAction(page.locator("#headers"), "click");
  await page.waitForFunction(() => document.getElementById("checks-message").textContent !== "Checking.");
  if ((await checksState(page)).message !== CHECKS_UNAVAILABLE) problems.push("f-260-staged: released stage did not refuse Checks");

  await showLocal(page);
  const localBefore = await checksState(page);
  await page.evaluate(() => { window.__meta.checksHold = true; });
  await displayRemote(page, REMOTE_CHECKS_CASE);
  await page.waitForFunction(() => window.__meta.checksHeld !== null);
  await showLocal(page);
  await page.evaluate(() => window.__meta.checksHeld());
  const localAfter = await checksState(page);
  if (localAfter.count !== localBefore.count || localAfter.badge !== localBefore.badge || session.conformance.length) {
    problems.push("f-260-staged: a retired report reached the local badge or the server endpoint");
  }
  if (receipt) receipt.settle({
    ...cleanReply, reportRows: report.rows, retainedParse: opened.reply?.parseCount ?? null,
    findings: report.findings.map(([tag, , rule]) => [tag, rule]),
    instanceFetches, reportReusedOnSecondFrame, serverChecksRequests: session.conformance.length,
  });
  notes.push("f-260-staged: two exact findings, two displayed frames, one retained staged parse");
}

export async function observeRemote(binary, chromium, folder, receipt = null, read = null) {
  const problems = [];
  const notes = [];
  const port = await freePort();
  const origin = `http://127.0.0.1:${port}`;
  const local = join(folder, "remote");
  const upstream = await startSyntheticDicomweb({
    origin,
    study: REMOTE_STUDY,
    series: REMOTE_SERIES,
    instances: [
      { uid: REMOTE_IMAGE, part10: remoteImageFile() }, { uid: REMOTE_WAVE, part10: remoteWaveFile() },
      { uid: REMOTE_CHECKS_CASE, part10: remoteChecksFile() },
    ],
  });
  const gets = () => upstream.requests.filter((request) => request.path.includes(`/instances/${REMOTE_IMAGE}`)).length;
  const probeProblem = ensureTrapProbe();
  if (probeProblem) problems.push(`AC10: ${probeProblem}`);
  let viewer = null;
  const browser = await chromium.launch({ headless: true });
  try {
    viewer = await startViewer(binary, { OCELLI_PORT: String(port), OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url, OCELLI_VIEWER_WADO_URI_URL: `${upstream.url}/wado` });
    if (receipt) await receipt.start(viewer.url);
    const context = await browser.newContext({ viewport: { width: 1400, height: 760 } });
    const session = await remotePage(context, origin, local, false);
    const { page } = session;

    // The local rows of the same bytes, from viewport 1, and its badge.
    const localSheet = await openSheet(page);
    const localChecks = await page.waitForFunction(() => {
      const message = document.getElementById("checks-message").textContent;
      return message && message !== "Checking." ? message : null;
    }).then((handle) => handle.jsonValue());
    const localBadge = await checksState(page);
    await page.evaluate(() => {
      closeModal();
      setLayout(2, 1);
      loadSeries(viewports[1], viewports[0].seriesKey);
      setActive(1);
    });
    await page.waitForFunction(() => displayedImage(viewports[1]));
    await browseRemote(page);
    await displayRemote(page, REMOTE_IMAGE);
    if (!(await page.evaluate(() => viewports[1].remoteDisplayed && !viewports[0].remoteDisplayed && activeCell === 1))) problems.push("AC9: the remote frame is not in the active viewport 2 alone");

    // The local fixture deliberately has checks to restore after Show local.
    if (localBadge.badge || !(Number(localBadge.count) > 0)) problems.push("AC11: the local file shows no findings");

    // AC9. D opens the sheet on the staged instance through exactly one
    // message, the rows match the local rows of the same bytes, and nothing
    // is fetched again.
    const fetched = gets();
    const headerPosts = session.headers.length;
    const first = await openRemoteSheet(page, true);
    checkEnvelope(problems, "first open", first);
    if (JSON.stringify(first.rows) !== JSON.stringify(localSheet.rows)) problems.push("AC9: the remote rows differ from the local rows of the same bytes");
    if (JSON.stringify(first.table) !== JSON.stringify(localSheet.table)) problems.push("AC9: the remote table paints otherwise than the local one");
    await page.waitForFunction(() => document.getElementById("checks-message").textContent !== "Checking.");
    const sheetChecks = await checksState(page);
    if (sheetChecks.message !== localChecks || sheetChecks.wrap || !sheetChecks.rows) {
      problems.push(`AC11: Checks on the staged copy reads "${sheetChecks.message}", expected "${localChecks}"`);
    }
    const named = await read?.start("dicomweb", viewer.url);
    if (named) await page.evaluate(() => closeModal());
    const control = await named?.reach(page);
    const second = await openRemoteSheet(page, false);
    checkEnvelope(problems, "second open", second);
    if (named) {
      const owner = await headersSourceOwner(page, "dicomweb");
      const search = await observeReadSearch(page, named);
      const route = { opens: [first, second].map(summarizeMetadataOpen), addedFetches: gets() - fetched,
        addedLocalRequests: session.headers.length - headerPosts };
      await named.settle(control, { owner, after: await headersSourceOwner(page, "dicomweb"), route, search });
    }
    if (second.token === first.token) problems.push("AC9: the two opens carried one sheet token");
    if (JSON.stringify(second.rows) !== JSON.stringify(first.rows)) problems.push("AC9: the second open painted other rows");
    if (gets() !== fetched) problems.push(`AC9: the sheet fetched the instance ${gets() - fetched} more times`);
    if (session.headers.length !== headerPosts) problems.push("AC9: the remote sheet posted a local /headers request");
    // AC6 on the remote path, the markup value painted as text.
    const markup = byTag(second.table).get("(0020,4000)");
    if (!markup || markup.cells[4] !== MARKUP || second.table.some((row) => row.children > 0)) problems.push("AC6: the remote rows built markup");
    await noSentinel(problems, "rows", session, second.rows);
    notes.push(`remote: ${first.rows.length} rows, parse count ${first.reply && first.reply.parseCount} after two opens ${second.reply && second.reply.parseCount}`);

    // AC10, the stale-reply drop. An id naming no pending request and each
    // stale echoed field alone are dropped and paint nothing, then the
    // genuine reply paints.
    await page.evaluate(() => { closeModal(); window.__meta.hold = true; });
    await viewerAction(page.locator("#headers"), "click");
    await page.waitForFunction(() => window.__meta.held.length === 1);
    for (const [field, add] of [["id", 2], ["generation", 1], ["decodeGeneration", 1], ["study"], ["series"], ["instance"]]) {
      await page.evaluate(([name, delta]) => window.__deliver(name, delta), [field, add]);
      await page.waitForTimeout(100);
      const count = await painted(page);
      if (count !== 0) problems.push(`AC10: a reply with a stale ${field} painted ${count} rows`);
    }
    await page.evaluate(() => window.__deliver(null));
    await page.waitForFunction(() => document.querySelectorAll("#header-rows tr[data-kind]").length > 0).catch(() => {});
    if ((await painted(page)) !== first.table.length) problems.push("AC10: the genuine reply did not paint after the stale ones");

    // AC10, a reply for the pending request whose request token alone is
    // wrong is corrupt, and the sheet says so rather than stay empty.
    await page.evaluate(() => { closeModal(); window.__meta.hold = true; });
    await viewerAction(page.locator("#headers"), "click");
    await page.waitForFunction(() => window.__meta.held.length === 2);
    await page.evaluate(() => window.__deliver("requestToken", -1));
    const corrupt = await sheetMessage(page, UNREAD);
    if (corrupt !== UNREAD) problems.push(`AC10: a wrong request token reads "${corrupt}"`);
    await page.evaluate(() => window.__deliver(null));
    await page.waitForTimeout(100);
    if ((await painted(page)) !== 0) problems.push("AC10: the reply after a corrupt one painted");

    // AC10, a refusal code named like an inherited property is not a
    // registered code and shows the fallback.
    await page.evaluate(() => { closeModal(); window.__meta.hold = true; });
    await viewerAction(page.locator("#headers"), "click");
    await page.waitForFunction(() => window.__meta.held.length === 3);
    await page.evaluate(() => window.__inject({ kind: "status", ok: false, code: "constructor" }));
    const inherited = await sheetMessage(page, UNREAD);
    if (inherited !== UNREAD) problems.push(`AC10: the code constructor reads "${inherited}"`);

    // AC10, the page-side token. A remote reply held while the sheet moves
    // on to local cell 1, whose own reply is held too, paints nothing over
    // the newer sheet, and the local reply then paints.
    await page.evaluate(() => { closeModal(); window.__meta.hold = true; });
    await viewerAction(page.locator("#headers"), "click");
    await page.waitForFunction(() => window.__meta.held.length === 4);
    const localHeld = [];
    await page.route("**/headers", (route) => { localHeld.push(route); });
    await page.evaluate(() => { closeModal(); setActive(0); });
    await viewerAction(page.locator("#headers"), "click");
    await page.waitForFunction(() => !document.getElementById("modal").hidden);
    await page.waitForTimeout(100);
    await page.evaluate(() => window.__deliver(null));
    await page.waitForTimeout(100);
    if ((await painted(page)) !== 0) problems.push("AC10: a remote reply for an earlier sheet painted over the local sheet");
    for (const route of localHeld) await route.continue();
    await page.unroute("**/headers");
    await page.waitForFunction(() => document.querySelectorAll("#header-rows tr[data-kind]").length > 0).catch(() => {});
    if ((await painted(page)) !== localSheet.table.length) problems.push("AC10: the local sheet did not paint after the dropped remote reply");
    await page.evaluate(() => { closeModal(); setActive(1); });

    // AC10, a reply for an earlier sheet token is dropped.
    await page.evaluate(() => { closeModal(); window.__meta.hold = true; });
    await viewerAction(page.locator("#headers"), "click");
    await page.waitForFunction(() => window.__meta.held.length === 5);
    await page.evaluate(() => { closeModal(); window.__meta.rewrite = { field: "instance", value: "2.25.249.9" }; });
    await viewerAction(page.locator("#headers"), "click");
    if ((await sheetMessage(page, WRONG_UID)) !== WRONG_UID) problems.push(`AC10: a different instance reads "${await sheetMessage(page, WRONG_UID)}"`);
    await page.evaluate(() => { const held = window.__meta.held[4]; held.handler({ data: held.data }); });
    await page.waitForTimeout(100);
    if ((await painted(page)) !== 0) problems.push("AC10: a reply for an earlier sheet token painted");

    // AC10, every other code shows the fallback: InvalidValue for a decode
    // generation the worker does not hold.
    await page.evaluate(() => { closeModal(); window.__meta.rewrite = { field: "decodeGeneration", add: 7 }; });
    await viewerAction(page.locator("#headers"), "click");
    const invalid = await sheetMessage(page, UNREAD);
    const invalidCode = await page.evaluate(() => window.__meta.replies.at(-1));
    if (invalid !== UNREAD || invalidCode.code !== "InvalidValue") problems.push(`AC10: code ${invalidCode.code} reads "${invalid}"`);

    // AC10, a remote sheet refused and closed, then the next remote sheet
    // opened with its reply held: the table is empty and shows no sentence
    // while it is pending, and a valid empty reply shows no earlier
    // sentence. Both opens are of the one staged instance.
    await page.evaluate(() => { closeModal(); window.__meta.rewrite = { field: "instance", value: "2.25.249.9" }; });
    await viewerAction(page.locator("#headers"), "click");
    if ((await sheetMessage(page, WRONG_UID)) !== WRONG_UID) problems.push("AC10: the first remote sheet was not refused");
    await page.evaluate(() => { closeModal(); window.__meta.hold = true; });
    await viewerAction(page.locator("#headers"), "click");
    await page.waitForFunction(() => window.__meta.held.length === 6);
    const rowCount = () => page.evaluate(() => document.querySelectorAll("#header-rows tr").length);
    const remotePending = await rowCount();
    await page.locator("#filter").fill("acme");
    const remoteTyped = await rowCount();
    await page.locator("#filter").fill("");
    await page.evaluate(() => { const held = window.__meta.held[5]; held.handler({ data: { ...held.data, rows: "[]" } }); });
    await page.waitForFunction(() => remoteHeaders === null);
    const remoteEmpty = await rowCount();
    const remoteText = await page.evaluate(() => document.getElementById("header-rows").textContent);
    if (remotePending !== 0 || remoteTyped !== 0) problems.push(`AC10: the pending remote sheet shows ${remotePending} rows, then ${remoteTyped} under a filter, not an empty table`);
    if (remoteEmpty !== 0 || remoteText.includes(WRONG_UID)) problems.push(`AC10: the empty remote reply shows ${remoteEmpty} rows, the earlier sentence present: ${remoteText.includes(WRONG_UID)}`);

    // AC10, the refusal and retry case with a remote draw still in flight
    // and again after it settled. Invert sends a new presentation, its
    // render replies are held so the draw stays outstanding, and both runs
    // must show the refusal and then the same rows.
    await page.evaluate(() => { closeModal(); window.__meta.holdRender = true; });
    await viewerAction(page.locator("#invert"), "click");
    await page.waitForFunction(() => window.__meta.renderHeld.length > 0);
    const drawing = () => page.evaluate(() => [...remotePairs.get(remoteOwner.spawn).pending.values()].some((entry) => entry.worker === "render" && (entry.kind === "commands" || entry.kind === "settle")));
    if (!(await drawing())) problems.push("AC10: no remote draw was in flight for the first refusal and retry run");
    const during = await refusalRetry(page);
    // The draw must still be outstanding when the run ends, so a hold that
    // stopped holding cannot pass the settled run off as the in-flight one.
    if (!(await drawing()) || !(await page.evaluate(() => window.__meta.renderHeld.length > 0))) problems.push("AC10: the remote draw settled during the in-flight refusal and retry run");
    await page.evaluate(() => { closeModal(); window.__releaseRender(); });
    await page.waitForFunction(() => ![...remotePairs.get(remoteOwner.spawn).pending.values()].some((entry) => entry.worker === "render" && (entry.kind === "commands" || entry.kind === "settle")));
    await remoteState(page, SHOWN);
    const settled = await refusalRetry(page);
    for (const [label, run] of [["in flight", during], ["settled", settled]]) {
      if (run.refused !== WRONG_UID) problems.push(`AC10: the refusal with a draw ${label} reads "${run.refused}"`);
      if (JSON.stringify(run.rows) !== JSON.stringify(first.rows)) problems.push(`AC10: the retry with a draw ${label} painted other rows`);
    }
    await page.evaluate(() => closeModal());
    await viewerAction(page.locator("#invert"), "click");
    await page.waitForFunction(() => ![...remotePairs.get(remoteOwner.spawn).pending.values()].some((entry) => entry.worker === "render" && (entry.kind === "commands" || entry.kind === "settle")));

    // AC10, release while the request is pending shows the sentence at once,
    // and the late reply never paints.
    await page.evaluate(() => { closeModal(); window.__meta.hold = true; });
    await viewerAction(page.locator("#headers"), "click");
    await page.waitForFunction(() => window.__meta.held.length === 7);
    await page.evaluate(() => remoteRelease());
    const released = await sheetMessage(page, UNREAD);
    if (released !== UNREAD) problems.push(`AC10: a release while pending reads "${released}"`);
    await page.evaluate(() => window.__deliver(null));
    await page.waitForTimeout(100);
    if ((await painted(page)) !== 0 || (await sheetMessage(page, UNREAD)) !== UNREAD) problems.push("AC10: the reply after a release painted");

    // AC11, back on the local file the badge and Checks return.
    await remoteState(page, IDLE);
    const back = await checksState(page);
    if (back.badge !== localBadge.badge || back.count !== localBadge.count) problems.push(`AC11: after Show local the badge reads ${JSON.stringify(back)}`);
    const backPosts = await posts(page);
    await page.evaluate(() => closeModal());
    const backSheet = await openSheet(page);
    if (JSON.stringify(backSheet.rows) !== JSON.stringify(localSheet.rows)) problems.push("AC11: the local rows did not return");
    const backChecks = await page.waitForFunction((expected) => document.getElementById("checks-message").textContent === expected, localChecks).then(() => true, () => false);
    if (!backChecks) problems.push("AC11: the local Checks did not return");
    if ((await posts(page)) !== backPosts) problems.push("AC10: the local sheet posted a metadata message");

    // AC10, not-staged: the decode generation released under a shown frame.
    await displayRemote(page, REMOTE_IMAGE);
    await page.evaluate(() => {
      const pair = remotePairs.get(remoteOwner.spawn);
      pair.decode.postMessage({ kind: "release", id: 999999, generation: remoteOwner.decodeGeneration });
    });
    await page.waitForTimeout(200);
    await viewerAction(page.locator("#headers"), "click");
    const unstaged = await sheetMessage(page, NOT_STAGED);
    if (unstaged !== NOT_STAGED) problems.push(`AC10: an unstaged worker reads "${unstaged}"`);
    await showLocal(page);

    // AC10, not-image over a staged remote waveform.
    await displayRemote(page, REMOTE_WAVE, SHOWN_WAVE);
    await viewerAction(page.locator("#headers"), "click");
    const wave = await sheetMessage(page, NOT_IMAGE);
    if (wave !== NOT_IMAGE) problems.push(`AC10: a remote waveform reads "${wave}"`);
    if ((await checksState(page)).message !== CHECKS_WAVEFORM) problems.push("F-260: the remote waveform lost its named Checks refusal");
    await showLocal(page);

    // AC10, the workers stay usable for a following valid display.
    await displayRemote(page, REMOTE_IMAGE);
    const after = await openRemoteSheet(page, false);
    if (JSON.stringify(after.rows) !== JSON.stringify(localSheet.rows) || !after.reply || after.reply.parseCount !== 1) problems.push("AC10: the display after the refusals did not show the rows");
    const codes = await page.evaluate(() => window.__meta.replies.filter((reply) => reply.kind === "status").map((reply) => `${reply.code} ${Object.keys(reply).join(",")}`));
    for (const code of codes) if (!code.endsWith(" keys,kind,ok,code,id")) problems.push(`AC10: a refusal reads ${code}`);
    notes.push(`refusals: ${codes.map((code) => code.split(" ")[0]).join(", ")}`);
    await noSentinel(problems, "refusals", session, after.rows);
    if (session.errors.length) problems.push(`remote: page errors ${JSON.stringify(session.errors)}`);
    await showLocal(page);
    await observeStagedChecks(page, upstream, session, problems, notes, receipt);
    await context.close();

    // AC12, the tier-variant case. A browser with the 3D APIs disabled and
    // WebGPU and WebGL2 taken away paints the same rows over the same frame.
    const flat = await chromium.launch({ headless: true, args: ["--disable-3d-apis", "--disable-gpu"] });
    try {
      const bareContext = await flat.newContext({ viewport: { width: 1400, height: 760 } });
      const bare = await remotePage(bareContext, origin, local, true);
      await browseRemote(bare.page);
      await displayRemote(bare.page, REMOTE_IMAGE);
      const gpu = await bare.page.evaluate(() => typeof navigator.gpu);
      const sheet = await openRemoteSheet(bare.page, false);
      if (gpu !== "undefined") problems.push(`AC12: navigator.gpu is ${gpu} on the bare page`);
      if (JSON.stringify(sheet.rows) !== JSON.stringify(first.rows) || JSON.stringify(sheet.table) !== JSON.stringify(first.table)) problems.push("AC12: the remote sheet differs with no GPU");
      if (bare.errors.length) problems.push(`AC12: page errors ${JSON.stringify(bare.errors)}`);
      await noSentinel(problems, "tier", bare, sheet.rows);
      await bareContext.close();
    } finally {
      await flat.close();
    }

    // AC10, the traps, over the real panic-probe build of the decode module.
    // The first decode instance traps on its first metadata walk while the
    // sheet's request is pending, the second on its second staged body.
    if (!probeProblem) {
      const trapContext = await browser.newContext({ viewport: { width: 1400, height: 760 } });
      await serveTrapModule(trapContext);
      const plans = [{ stage: 0, walk: 1 }, { stage: 2, walk: 0 }, { stage: 0, walk: 2 }, { stage: 0, walk: 2 }];
      const trap = await remotePage(trapContext, origin, local, false, plans);
      const tp = trap.page;
      await tp.evaluate(() => { setLayout(2, 1); loadSeries(viewports[1], viewports[0].seriesKey); setActive(1); });
      await tp.waitForFunction(() => displayedImage(viewports[1]));
      await browseRemote(tp);
      const beforeTrap = gets();
      await displayRemote(tp, REMOTE_IMAGE);
      const firstSpawn = await tp.evaluate(() => remoteOwner.spawn);
      await viewerAction(tp.locator("#headers"), "click");
      const trapped = await sheetMessage(tp, UNREAD);
      if (trapped !== UNREAD) problems.push(`AC10: a trap while pending reads "${trapped}"`);
      await remoteState(tp, FAILED);
      const trapReply = await tp.evaluate(() => window.__meta.replies.find((reply) => reply.kind === "trap"));
      // The armed reply carries what only a read record holds: the panic
      // record's own location line, posted as `recorded`. The fallback
      // reply, posted when the worker read no record, is the same code with
      // nothing read, so this field is the read-record evidence.
      if (!trapReply || JSON.stringify(trapReply.keys) !== '["kind","code","recorded"]'
        || !/lib\.rs:\d+:\d+$/.test(trapReply.recorded ?? "")) problems.push(`AC10: the trap reply is ${JSON.stringify(trapReply)}`);
      if ((await tp.evaluate(() => window.__meta.replies.some((reply) => reply.kind === "metadata")))) problems.push("AC10: a trapped walk answered rows");
      const trapPosts = await posts(tp);
      // The trap released the remote cell. Local cell B still asks for and
      // paints its own rows, and Headers on cell A paints A's local rows and
      // posts nothing to the decode worker.
      if (await tp.evaluate(() => viewports[1].remoteDisplayed)) problems.push("AC10: the trap left cell A remote");
      await tp.evaluate(() => { closeModal(); setActive(0); });
      const cellB = await openSheet(tp);
      if (JSON.stringify(cellB.rows) !== JSON.stringify(localSheet.rows)) problems.push("AC10: local cell B did not paint its rows after the trap");
      await tp.evaluate(() => { closeModal(); setActive(1); });
      const cellA = await openSheet(tp);
      if (JSON.stringify(cellA.rows) !== JSON.stringify(localSheet.rows)) problems.push("AC10: cell A did not paint its local rows after the trap");
      if ((await posts(tp)) !== trapPosts) problems.push("AC10: Headers posted to the decode worker after the trap");
      // The next Display respawns, fetches the instance once and restages,
      // and an older generation's trap state does not block its rows.
      await displayRemote(tp, REMOTE_IMAGE);
      if (gets() !== beforeTrap + 2) problems.push(`AC10: ${gets() - beforeTrap} instance fetches across the trap, not 2`);
      const secondSpawn = await tp.evaluate(() => remoteOwner.spawn);
      if (secondSpawn === firstSpawn) problems.push("AC10: the Display after the trap reused the poisoned pair");
      const respawned = await openRemoteSheet(tp, false);
      if (JSON.stringify(respawned.rows) !== JSON.stringify(localSheet.rows) || respawned.reply?.parseCount !== 1 || respawned.sent.length !== 1) problems.push("AC10: the respawned pair did not show the remote rows");
      // F-202 AC25's case: Display again with the trap armed after
      // stage_body, then Headers posts nothing, then the next Display shows
      // rows again.
      await showLocal(tp);
      await displayRemote(tp, REMOTE_IMAGE, FAILED).catch(() => problems.push("AC10: the armed stage did not report the trap"));
      const stagePosts = await posts(tp);
      await viewerAction(tp.locator("#headers"), "click");
      await tp.waitForTimeout(300);
      if ((await posts(tp)) !== stagePosts) problems.push("AC10: Headers posted after the stage trap");
      await displayRemote(tp, REMOTE_IMAGE);
      const recovered = await openRemoteSheet(tp, false);
      if (JSON.stringify(recovered.rows) !== JSON.stringify(localSheet.rows)) problems.push("AC10: the Display after the stage trap did not show the rows");
      // A trap after the rows painted, with the sheet still open: the third
      // instance traps on its second walk, asked for directly. The release
      // replaces the remote rows with the sentence, and Checks and the badge
      // return to the cell's local file.
      await tp.waitForFunction(() => document.getElementById("checks-message").textContent !== "Checking.");
      const remoteChecks = await checksState(tp);
      if (remoteChecks.message !== localChecks) problems.push(`AC11: the open remote sheet's Checks reads ${remoteChecks.message}`);
      const trapsBefore = await tp.evaluate(() => window.__meta.replies.filter((reply) => reply.kind === "trap").length);
      await walkAgain(tp, 999997);
      await remoteState(tp, FAILED);
      await tp.waitForFunction((count) => window.__meta.replies.filter((reply) => reply.kind === "trap").length > count, trapsBefore).catch(() => {});
      const lateTrap = await tp.evaluate((count) => window.__meta.replies.filter((reply) => reply.kind === "trap")[count], trapsBefore);
      // The same read-record evidence as the first trap reply above.
      if (!lateTrap || JSON.stringify(lateTrap.keys) !== '["kind","code","recorded"]'
        || !/lib\.rs:\d+:\d+$/.test(lateTrap.recorded ?? "")) problems.push(`AC10: the trap after the rows painted replied ${JSON.stringify(lateTrap)}`);
      const replaced = await sheetMessage(tp, UNREAD);
      if (replaced !== UNREAD) problems.push(`AC10: a trap after the rows painted reads "${replaced}"`);
      const returned = await tp.waitForFunction((expected) => document.getElementById("checks-message").textContent === expected, localChecks).then(() => true, () => false);
      if (!returned) problems.push(`AC11: after the trap the open sheet's Checks reads ${(await checksState(tp)).message}`);
      const badgeBack = await checksState(tp);
      if (badgeBack.badge !== localBadge.badge || badgeBack.count !== localBadge.count) problems.push(`AC11: after the trap the badge reads ${JSON.stringify(badgeBack)}`);
      await tp.locator("#filter").fill("(0010,0010)");
      if ((await painted(tp)) !== 0) problems.push("AC10: the filter brought the released remote rows back");
      if ((await sheetMessage(tp, UNREAD)) !== UNREAD) problems.push("AC10: filter input removed the remote sentence");
      await tp.locator("#filter").fill("");
      if ((await sheetMessage(tp, UNREAD)) !== UNREAD) problems.push("AC10: clearing the filter removed the remote sentence");

      // A stale sheet record. Cell B's remote sheet painted and closed, then
      // cell A's local sheet open while B's pair traps. A's local rows and
      // Checks stay as they are.
      await displayRemote(tp, REMOTE_IMAGE);
      await openRemoteSheet(tp, false);
      await tp.evaluate(() => { closeModal(); setActive(0); });
      const sheetA = await openSheet(tp);
      await tp.waitForFunction((expected) => document.getElementById("checks-message").textContent === expected, localChecks).catch(() => {});
      await walkAgain(tp, 999995);
      await remoteState(tp, FAILED);
      await tp.waitForTimeout(300);
      const afterA = await table(tp);
      const checksA = await checksState(tp);
      if (JSON.stringify(afterA) !== JSON.stringify(sheetA.table)) problems.push("AC10: a trap on cell B's pair changed cell A's open local sheet");
      if (checksA.message !== localChecks) problems.push(`AC11: a trap on cell B's pair changed cell A's Checks to ${checksA.message}`);
      const armed = await tp.evaluate(() => window.__meta.trapArms);
      if (JSON.stringify(armed) !== '["armed","armed","armed","armed"]') problems.push(`AC10: the remote decode workers were armed ${JSON.stringify(armed)}`);
      await noSentinel(problems, "trap", trap, recovered.rows);
      const trapErrors = trap.errors.filter((error) => !error.includes("RuntimeError"));
      if (trapErrors.length) problems.push(`AC10: page errors ${JSON.stringify(trapErrors)}`);
      notes.push(`traps: remote decode arms ${armed.join(", ")}, spawns ${firstSpawn} then ${secondSpawn}`);
      await trapContext.close();
    }
    if (receipt) await receipt.verify();
    return { problems, notes };
  } finally {
    await browser.close();
    if (viewer) await stopByPid(viewer.pid);
    await upstream.close();
  }
}

async function main() {
  const { chromium } = await loadPlaywright();
  const receipt = await createChecksRun(headersReadInvocation);
  if (receipt && process.argv.length !== 2) throw new Error("named metadata requires the registered default arguments");
  const binary = receipt?.binary ?? await ensureViewerBinary("release", true);
  const read = await createHeadersReadRun(binary);
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f249-"));
  const server = await startViewer(binary);
  let result;
  try {
    writeFolders(folder);
    result = await observeMetadata(server.url, chromium, folder, read);
    const remote = await observeRemote(binary, chromium, folder, receipt, read);
    result.problems.push(...remote.problems);
    result.notes.push(...remote.notes);
  } finally {
    await stopByPid(server.pid);
    rmSync(folder, { recursive: true, force: true });
  }
  console.log(`viewer ${server.url} pid ${server.pid}, Chromium ${result.chromium}`);
  for (const note of result.notes) console.log(note);
  if (result.problems.length) {
    for (const problem of result.problems) console.error(problem);
    process.exitCode = 1;
    return;
  }
  if (receipt) await receipt.finish(console.log);
  await read?.finish(console.log);
  console.log("the Headers sheet paints the walk's rows by kind, as text, indented, and its search walks every match");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
