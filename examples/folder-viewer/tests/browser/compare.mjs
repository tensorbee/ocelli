// F-250, the Headers sheet's Compare section in Chromium: AC2 to AC9 and
// the browser half of AC1, through the real page and the release viewer.
//
// The folders hold synthetic 32 by 32 CT files written by this script into
// a temporary folder and removed afterwards. No corpus or patient bytes are
// read. Every expected row below is derived by hand from the F-250 plan and
// the standard, never from the comparison's output:
//
//   AC1   a.dcm against b.dcm. Modality CT both sides is equal. Window
//         Center DS 40 against 60 is changed. Institution Name in a only is
//         absent-b. Referring Physician's Name present and empty on both is
//         equal and shows as empty on both sides. Pixel Spacing 0.7\0.5
//         against 0.7\0.6 is changed. Window Width `400 ` against `400   `
//         is equal, PS3.5 6.2 drops the trailing pad of DS. Referenced Study
//         Sequence of two items against one is changed, its second item's
//         rows are absent-b, and its first item's Referenced SOP Class UID
//         differs at `(0008,1110)[0].(0008,1150)`. An LT of 1025 characters
//         differing at character 1025 is changed although both cells show
//         the same 1024 characters and ` [truncated]`. An OB of 66 bytes
//         differing at one byte is changed although both show `66 bytes`.
//         The creators ACME and BULKCO reserve swapped blocks, PS3.5 7.8.1,
//         and the ACME payload reads equal at a's raw path. Pixel Data shows
//         both byte counts and `not compared`. b against a reverses absent-a
//         and absent-b and keeps every equal and changed.
//   AC2   with clipboard-read and clipboard-write granted, the four copy
//         controls write the tag, the A value, the B value and the TSV of
//         the plan, read back from the real clipboard. The TSV is path,
//         result, A value, B value under a header naming each file, with a
//         backslash escaped first, then tab, CR and LF.
//   AC3   a held reply for an earlier selection never paints. A disabled
//         Copy comparison leaves the clipboard sentinel. A write issued and
//         then outlived by a selection change lands, and writes no status.
//         With clipboard-write denied through CDP the status names the
//         denial, and with no clipboard it names that.
//   AC4   a reopen on another image re-defaults A and clears B. Two clicks
//         write twice with the same text. A folder replacement clears the
//         table and the copy controls and a held reply paints nothing.
//   AC5   the headers table still paints with the Compare section present.
//   AC6   the Compare script names no tier, and a page with WebGPU and
//         WebGL2 taken away answers the same rows.
//   AC8   the comparison runs on an explicit selection, never in a frame.
//   AC9   a remote frame shown in another viewport is offered by name and
//         refused by name with no compare request, the local Headers rows
//         still paint, and a viewport source change drops a held reply.
//   AC10  no planted sentinel reaches the console, a page error or the
//         status line.
//
// The local suite starts the viewer with OCELLI_PORT=0. The remote case
// needs a fixed origin for the synthetic DICOMweb upstream's CORS answer,
// so it starts a second viewer on a port chosen free, as remote-display.mjs
// does. Both are stopped by PID, through tools/bench's pinned Playwright.
// `bin/ocelli.sh gate viewer-browser` runs it before launcher.mjs.

/* global Response, allImages, histogram, PAGE_TOKEN, probeActive, changedFiles, displayedImage, compareState, setActive, setLayout, loadSeries, remoteRelease, closeModal, headerRows, Clipboard, Navigator, HTMLCanvasElement, navigator, compareChoiceList, compareSourceKey, compareSame, compareChoice, fillCompareSelect, fillComparePickers, retireCompare, compareStatus, openCompare, closeCompare, resetCompare, compareSourceChanged, compareSelectionChanged, sendCompare, compareIds, compareRefusal, fetchCompare, compareResultText, compareCell, paintCompareRows, selectCompareRow, syncCopyControls, compareTsv, copyCompare */

import { viewerAction } from "./viewer-tool.mjs";
import { choosePicker } from "./select-picker.mjs";
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { armPassthroughRoute } from "./window.mjs";
import { startSyntheticDicomweb } from "./dicomweb.mjs";

const CT = "1.2.840.10008.5.1.4.1.1.2";
const MR = "1.2.840.10008.5.1.4.1.1.4";
const EXPLICIT_LE = "1.2.840.10008.1.2.1";
const SERIES = "2.25.25020";
const SENTINELS = ["SENTINEL^ALPHA", "SENTINEL^BRAVO", "SENTINEL^CHARLIE", "SENTINEL-INSTITUTION"];
// AC2's planted escapes, an ST value holding a backslash, a tab, a CR and an
// LF. ST keeps all four, PS3.5 6.1.3 and 6.2.
const ESCAPED = "a\\b\tc\r\nd";
// AC6 of F-249 carried into the comparison: markup is text.
const MARKUP = "<i>Head</i> & neck";
const LT_HEAD = "L".repeat(1024);

// The page's fixed sentences, which name no value.
const PICK_B = "Choose a second file to compare.";
const SHOWN = "The comparison is shown. Select a row to copy its tag or a value.";
const INCOMPLETE = "The comparison is refused because the metadata of a file is not shown in full. Headers shows the notice or limit.";
const NOT_PART10 = "The comparison is refused because a file is not a DICOM Part 10 file this viewer can read.";
const GONE = "The comparison is refused because a file is no longer held by this process. Open the folder again to retry.";
const BUSY = "The comparison is refused because this process is serving its connection limit. Try again.";
const REMOTE = "A remote frame cannot be compared. Compare reads only files this process holds.";
const COPIED = { tag: "The tag is copied.", a: "The A value is copied.", b: "The B value is copied.", comparison: "The comparison is copied." };
// The page's FILE_CHANGED sentence, as changed.mjs states it.
const CHANGED = "This file changed or was removed on disk after the folder was opened. Open the folder again to see it.";
const DENIED = "The clipboard refused the copy, so nothing is copied.";
const UNAVAILABLE = "No clipboard is available on this page, so nothing is copied.";
const FIXED = new Set(["", "Choose two files to compare.", PICK_B, "Comparing the two files.", SHOWN, INCOMPLETE, NOT_PART10, GONE, BUSY, REMOTE,
  "The comparison could not be read.", "The comparison is refused because a file is not held by this process.", DENIED, UNAVAILABLE,
  CHANGED, ...Object.values(COPIED)]);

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

// PS3.5 7.5. Items of explicit length inside a sequence of explicit length.
function item(elements) {
  const content = Buffer.concat(elements);
  return Buffer.concat([u16(0xfffe), u16(0xe000), u32(content.length), content]);
}

function sq(group, element, items) {
  return longEl(group, element, "SQ", Buffer.concat(items.map(item)));
}

function studyItem(sopClass, instance) {
  return [shortEl(0x0008, 0x1150, "UI", uid(sopClass)), shortEl(0x0008, 0x1155, "UI", uid(instance))];
}

/**
 * One drawable CT of the comparison series. `charset` is the stored
 * (0008,0005) text, `frames` the frame count, and `extra` the further
 * elements with their tags, so the set is written in tag order.
 */
function ctFile(instance, { charset = "ISO_IR 192", frames = 1, extra = [] } = {}) {
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(CT)),
    shortEl(0x0002, 0x0003, "UI", uid(`2.25.2501${instance}`)),
    shortEl(0x0002, 0x0010, "UI", uid(EXPLICIT_LE)),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.250")),
  ]);
  const pixels = Buffer.alloc(32 * 32 * 2 * frames);
  for (let at = 0; at < 32 * 32 * frames; at += 1) pixels.writeUInt16LE((at * 7) % 300, at * 2);
  const elements = [
    [0x00080005, shortEl(0x0008, 0x0005, "CS", text(charset))],
    [0x00080016, shortEl(0x0008, 0x0016, "UI", uid(CT))],
    [0x00080018, shortEl(0x0008, 0x0018, "UI", uid(`2.25.2501${instance}`))],
    [0x00080060, shortEl(0x0008, 0x0060, "CS", text("CT"))],
    [0x00081030, shortEl(0x0008, 0x1030, "LO", text(MARKUP))],
    [0x0020000d, shortEl(0x0020, 0x000d, "UI", uid("2.25.2502"))],
    [0x0020000e, shortEl(0x0020, 0x000e, "UI", uid(SERIES))],
    [0x00200013, shortEl(0x0020, 0x0013, "IS", text(String(instance)))],
    [0x00280002, shortEl(0x0028, 0x0002, "US", u16(1))],
    [0x00280004, shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2"))],
    ...(frames > 1 ? [[0x00280008, shortEl(0x0028, 0x0008, "IS", text(String(frames)))]] : []),
    [0x00280010, shortEl(0x0028, 0x0010, "US", u16(32))],
    [0x00280011, shortEl(0x0028, 0x0011, "US", u16(32))],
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

// The 66-byte OB of AC1, and the same length with its last byte changed.
const BULK = Buffer.alloc(66, 0x41);
const BULK_CHANGED = Buffer.concat([Buffer.alloc(65, 0x41), Buffer.from([0x42])]);

// a.dcm. ACME reserves block 0x10 and BULKCO block 0x11, PS3.5 7.8.1.
function fileA(centre = "40") {
  return [
    [0x00080080, shortEl(0x0008, 0x0080, "LO", text("SENTINEL-INSTITUTION"))],
    [0x00080081, shortEl(0x0008, 0x0081, "ST", text(ESCAPED))],
    [0x00080090, shortEl(0x0008, 0x0090, "PN", Buffer.alloc(0))],
    [0x00081110, sq(0x0008, 0x1110, [studyItem(CT, "2.25.25031"), studyItem(CT, "2.25.25032")])],
    [0x00100010, shortEl(0x0010, 0x0010, "PN", text("SENTINEL^ALPHA"))],
    [0x00110010, shortEl(0x0011, 0x0010, "LO", text("ACME"))],
    [0x00110011, shortEl(0x0011, 0x0011, "LO", text("BULKCO"))],
    [0x00111001, shortEl(0x0011, 0x1001, "LO", text("ZEBRA1"))],
    [0x00111101, longEl(0x0011, 0x1101, "OB", BULK)],
    [0x00204000, shortEl(0x0020, 0x4000, "LT", Buffer.from(LT_HEAD + "X ", "latin1"))],
    [0x00280030, shortEl(0x0028, 0x0030, "DS", text("0.7\\0.5"))],
    [0x00281050, shortEl(0x0028, 0x1050, "DS", text(centre))],
    [0x00281051, shortEl(0x0028, 0x1051, "DS", Buffer.from("400 ", "latin1"))],
  ];
}

// b.dcm. BULKCO reserves block 0x10 and ACME block 0x11, the swap.
function fileB() {
  return [
    [0x00080081, shortEl(0x0008, 0x0081, "ST", text("q"))],
    [0x00080090, shortEl(0x0008, 0x0090, "PN", Buffer.alloc(0))],
    [0x00081110, sq(0x0008, 0x1110, [studyItem(MR, "2.25.25031")])],
    [0x00100010, shortEl(0x0010, 0x0010, "PN", text("SENTINEL^BRAVO"))],
    [0x00110010, shortEl(0x0011, 0x0010, "LO", text("BULKCO"))],
    [0x00110011, shortEl(0x0011, 0x0011, "LO", text("ACME"))],
    [0x00111001, longEl(0x0011, 0x1001, "OB", BULK_CHANGED)],
    [0x00111101, shortEl(0x0011, 0x1101, "LO", text("ZEBRA1"))],
    [0x00204000, shortEl(0x0020, 0x4000, "LT", Buffer.from(LT_HEAD + "Y ", "latin1"))],
    [0x00280030, shortEl(0x0028, 0x0030, "DS", text("0.7\\0.6"))],
    [0x00281050, shortEl(0x0028, 0x1050, "DS", text("60"))],
    [0x00281051, shortEl(0x0028, 0x1051, "DS", Buffer.from("400   ", "latin1"))],
  ];
}

function writeFolders(root) {
  const pair = join(root, "pair");
  mkdirSync(pair);
  writeFileSync(join(pair, "a.dcm"), ctFile(1, { extra: fileA() }));
  writeFileSync(join(pair, "b.dcm"), ctFile(2, { extra: fileB() }));
  // c.dcm is a.dcm with Window Center 50 and Patient's Name CHARLIE.
  writeFileSync(join(pair, "c.dcm"), ctFile(3, { extra: fileA("50").map((entry) => entry[0] === 0x00100010
    ? [0x00100010, shortEl(0x0010, 0x0010, "PN", text("SENTINEL^CHARLIE"))] : entry) }));
  // d.dcm holds two frames, one choice. e.dcm declares an ISO 2022
  // multi-term set, whose code extensions F-249's walk reports by a notice.
  writeFileSync(join(pair, "d.dcm"), ctFile(4, { frames: 2 }));
  writeFileSync(join(pair, "e.dcm"), ctFile(5, { charset: "ISO 2022 IR 6\\ISO 2022 IR 100" }));
  // Copies for AC11's changed case, whose b.dcm is rewritten on disk.
  const changed = join(root, "changed");
  mkdirSync(changed);
  for (const name of ["a.dcm", "b.dcm"]) writeFileSync(join(changed, name), readFileSync(join(pair, name)));
  const other = join(root, "other");
  mkdirSync(other);
  writeFileSync(join(other, "x.dcm"), ctFile(7, { extra: fileB() }));
}

// The plan's TSV rule, written here from the plan rather than read from the
// page: a backslash first, then tab, CR and LF.
function tsvField(value) {
  return String(value).replace(/\\/g, "\\\\").replace(/\t/g, "\\t").replace(/\r/g, "\\r").replace(/\n/g, "\\n");
}

function expectedTsv(rows, nameA, nameB) {
  const lines = [["path", "result", `A ${nameA}`, `B ${nameB}`]];
  for (const row of rows) lines.push([row.tag, row.result === null ? "not compared" : row.result, row.a ? row.a.value : "", row.b ? row.b.value : ""]);
  return lines.map((fields) => fields.map(tsvField).join("\t")).join("\n");
}

// A Clipboard.writeText wrapper that counts calls and calls through to the
// real API. With `hold` set it defers the real call until `release`, never
// resolving a stub.
function clipboardProbe() {
  // The first Response.json after `__jsonHold` is set waits for
  // `__jsonRelease`, a reply body that arrives slowly.
  const json = Response.prototype.json;
  window.__jsonHold = false;
  window.__jsonHeld = null;
  Response.prototype.json = function () {
    if (!window.__jsonHold || !new URL(this.url).pathname.endsWith("/metadata/compare")) return json.call(this);
    window.__jsonHold = false;
    return new Promise((resolve, reject) => {
      window.__jsonHeld = () => json.call(this).then(resolve, reject);
    });
  };
  const real = Clipboard.prototype.writeText;
  window.__writes = [];
  window.__hold = false;
  window.__held = [];
  Clipboard.prototype.writeText = function (value) {
    window.__writes.push(value);
    if (!window.__hold) return real.call(this, value);
    return new Promise((resolve, reject) => {
      window.__held.push(() => real.call(this, value).then(resolve, reject));
    });
  };
}

async function openFolder(context, url, folder, { setup, wait = "1 series." } = {}) {
  const page = await context.newPage();
  await armPassthroughRoute(page);
  page.setDefaultTimeout(20000);
  const surfaces = [];
  page.on("pageerror", (error) => surfaces.push(`pageerror ${String(error)}`));
  page.on("console", (message) => surfaces.push(`console ${message.text()}`));
  const compares = [];
  page.on("request", (request) => {
    if (new URL(request.url()).pathname === "/metadata/compare") compares.push(request.postData() || "");
  });
  // F-310 amendment. Every answer on the compare's hold route, read from the
  // headers so a body the page cancels is still counted.
  const route = [];
  page.on("response", (response) => {
    const request = response.request();
    const path = new URL(request.url()).pathname;
    if (!["/compare-hold", "/file", "/metadata/compare"].includes(path)) return;
    const sent = request.headers();
    route.push({ path, status: response.status(), hold: sent["x-ocelli-hold"] ?? null, page: sent["x-ocelli-page"] ?? null,
      file: sent["x-ocelli-file"] ?? null, error: response.headers()["x-ocelli-error"] ?? null });
  });
  if (setup) await setup(page);
  await page.goto(url);
  await page.locator("#folder").setInputFiles(folder);
  await page.waitForFunction((head) => (document.getElementById("status").textContent || "").startsWith(head), wait);
  await page.waitForFunction(() => {
    const node = document.querySelector('.cell[data-cell="0"] canvas.view');
    return node && node.width === 32 && displayedImage(activeViewport());
  });
  return { page, surfaces, compares, route };
}

// The recorded answers to the compares in `route` from index `from`, once
// there are `count`. A response event can trail the page's own read of the
// reply, so this reads the live array.
async function compareAnswers(route, from, count) {
  const deadline = Date.now() + 5000;
  for (;;) {
    const answered = route.slice(from).filter((entry) => entry.path === "/metadata/compare");
    if (answered.length >= count) return answered;
    if (Date.now() > deadline) throw new Error("a compare request had no recorded answer");
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
}

// The ids this page holds for a.dcm and b.dcm, in that order.
const pairIds = (page) => page.evaluate(() => ["a.dcm", "b.dcm"].map((name) => {
  const image = allImages().find((item) => item.file.name === name);
  return image ? filePosts.get(image.file) ?? null : null;
}));

// Waits until the histogram panel has committed its ask for the id this page
// holds for a.dcm. That ask is a decode of the held id, and a completed
// decode retires the posted bytes when no hold names the id.
const histogramRetiresA = (page) => page.waitForFunction(() => {
  const image = allImages().find((item) => item.file.name === "a.dcm");
  const id = image && filePosts.get(image.file);
  return Boolean(id && histogram.committed && histogram.committed.startsWith(id + "\0"));
});

// The held route of one pick, from the compares and route answers recorded
// from index `from` and the ids the page held before it. F-310 amendment: the
// sheet places the compare's hold, `compare-<n>`, on every id the compare
// names before sending it. `/compare-hold` renews an id still held, and a
// 410 `file-gone` there means the posted bytes left, so the file is posted
// again carrying the hold. `gone` is the `/compare-hold` answer for each
// prior id. `oneHold` reads true when every hold request, every post the
// pick made and every compare carry one well-formed hold and this page's
// token, every 410 is `file-gone`, every post and the last compare answer
// 200, and the posts number the files the route found gone.
async function holdRoute(page, live, from, compares, prior) {
  await compareAnswers(live, from, compares.length);
  const route = live.slice(from);
  const token = await page.evaluate(() => PAGE_TOKEN);
  const sent = compares.map((body) => JSON.parse(body));
  const holds = route.filter((entry) => entry.path === "/compare-hold");
  const posts = route.filter((entry) => entry.path === "/file");
  const asked = route.filter((entry) => entry.path === "/metadata/compare");
  const hold = asked[0]?.hold ?? null;
  const gone = prior.map((id) => holds.find((entry) => entry.file === id)?.status ?? null);
  const last = sent.at(-1) ?? {};
  return {
    count: sent.length,
    changedA: last.a !== prior[0],
    changedB: last.b !== prior[1],
    gone,
    oneHold: /^compare-[1-9][0-9]*$/u.test(hold ?? "") &&
      [...holds, ...posts, ...asked].every((entry) => entry.hold === hold && entry.page === token) &&
      holds.every((entry) => entry.status === 200 || (entry.status === 410 && entry.error === "file-gone")) &&
      posts.every((entry) => entry.status === 200) && asked.at(-1)?.status === 200 &&
      posts.length === holds.filter((entry) => entry.status === 410).length,
  };
}

// The route both files take when the page holds neither any more: one
// compare, both prior ids answered 410 at `/compare-hold`, both files posted
// again under the compare's own hold.
const REHELD = JSON.stringify({ count: 1, changedA: true, changedB: true, gone: [410, 410], oneHold: true });

// Opens the sheet, then the Compare section, which starts collapsed so the
// headers table keeps its room.
async function openSheet(page) {
  await viewerAction(page.locator("#headers"), "click");
  await page.waitForFunction(() => headerRows.length > 0 && document.querySelectorAll("#header-rows tr[data-kind]").length > 0);
  if (!(await page.evaluate(() => document.getElementById("compare").open))) await page.locator("#compare summary").click();
}

const statusText = (page) => page.evaluate(() => document.getElementById("compare-status").textContent);

async function waitStatus(page, sentence) {
  try {
    await page.waitForFunction((want) => document.getElementById("compare-status").textContent === want, sentence, { timeout: 15000 });
  } catch {
    throw new Error(`the status reads "${await statusText(page)}", not "${sentence}"`);
  }
}

// Chooses a side by the option's label, the visible text the user picks.
async function choose(page, side, label) {
  const listed = await options(page, side);
  if (label !== "" && !listed.includes(label)) {
    const held = await page.evaluate(() => allImages().map((image) => `${image.file.webkitRelativePath || image.file.name}:${image.frame}`));
    throw new Error(`#compare-${side} offers ${JSON.stringify(listed)}, not ${JSON.stringify(label)}, over ${JSON.stringify(held)}, A ${JSON.stringify(await options(page, "a"))}`);
  }
  await choosePicker(page, page.locator(`#compare-${side}`), label === "" ? { value: "" } : { label });
}

const options = (page, side) => page.evaluate((id) => Array.from(document.getElementById(id).options).map((option) => option.textContent), `compare-${side}`);
const chosenLabel = (page, side) => page.evaluate((id) => {
  const select = document.getElementById(id);
  return select.selectedIndex >= 0 ? select.options[select.selectedIndex].textContent : null;
}, `compare-${side}`);

const painted = (page) => page.evaluate(() => Array.from(document.querySelectorAll("#compare-rows tr")).map((row) => ({
  result: row.dataset.result,
  cells: Array.from(row.cells).map((cell) => cell.textContent),
  classes: Array.from(row.cells).map((cell) => cell.className),
  children: Array.from(row.cells).reduce((sum, cell) => sum + cell.children.length, 0),
})));

const copyState = (page) => page.evaluate(() => ["copy-tag", "copy-a", "copy-b", "copy-comparison"].map((id) => document.getElementById(id).disabled));

function byTag(rows) {
  const map = new Map();
  for (const row of rows) map.set(row.cells[0], row);
  return map;
}

// One expected painted row: Tag, Name, Result, A VR, A value, B VR, B value,
// with null for an absent side.
function expectRow(problems, label, rows, tag, name, result, a, b) {
  const row = rows.get(tag);
  if (!row) {
    problems.push(`${label}: no row for ${tag}`);
    return;
  }
  const want = [tag, name, result, a ? a[0] : "", a ? a[1] : "", b ? b[0] : "", b ? b[1] : ""];
  if (JSON.stringify(row.cells) !== JSON.stringify(want)) problems.push(`${label} ${tag}: painted ${JSON.stringify(row.cells)}, expected ${JSON.stringify(want)}`);
  const dataResult = result === "not compared" ? "not-compared" : result;
  if (row.result !== dataResult) problems.push(`${label} ${tag}: data-result ${row.result}, expected ${dataResult}`);
  for (const [at, side] of [[3, a], [5, b]]) {
    const wantClass = side ? (side[1] === "" ? "empty" : "") : "absent";
    if (row.classes[at + 1] !== wantClass) problems.push(`${label} ${tag}: value cell ${at + 1} class "${row.classes[at + 1]}", expected "${wantClass}"`);
  }
}

// AC1 a against b, and the swap.
function checkPair(problems, label, rows, swapped) {
  const shown = byTag(rows);
  const absentInSecond = swapped ? "absent-a" : "absent-b";
  const side = (left, right) => (swapped ? [right, left] : [left, right]);
  const ab = (tag, name, result, left, right) => expectRow(problems, label, shown, tag, name, result, ...side(left, right));
  ab("(0008,0060)", "Modality", "equal", ["CS", "CT"], ["CS", "CT"]);
  ab("(0028,1050)", "WindowCenter", "changed", ["DS", "40"], ["DS", "60"]);
  ab("(0008,0080)", "InstitutionName", absentInSecond, ["LO", "SENTINEL-INSTITUTION"], null);
  ab("(0008,0090)", "ReferringPhysicianName", "equal", ["PN", ""], ["PN", ""]);
  ab("(0028,0030)", "PixelSpacing", "changed", ["DS", "0.7\\0.5"], ["DS", "0.7\\0.6"]);
  ab("(0028,1051)", "WindowWidth", "equal", ["DS", "400"], ["DS", "400"]);
  ab("(0008,1110)", "ReferencedStudySequence", "changed", ["SQ", "2 items"], ["SQ", "1 items"]);
  ab("(0008,1110)[0].(0008,1150)", "ReferencedSOPClassUID", "changed", ["UI", CT], ["UI", MR]);
  ab("(0008,1110)[0].(0008,1155)", "ReferencedSOPInstanceUID", "equal", ["UI", "2.25.25031"], ["UI", "2.25.25031"]);
  ab("(0008,1110)[1].(0008,1150)", "ReferencedSOPClassUID", absentInSecond, ["UI", CT], null);
  ab("(0008,1110)[1].(0008,1155)", "ReferencedSOPInstanceUID", absentInSecond, ["UI", "2.25.25032"], null);
  ab("(0020,4000)", "ImageComments", "changed", ["LT", LT_HEAD + " [truncated]"], ["LT", LT_HEAD + " [truncated]"]);
  ab("(0008,1030)", "StudyDescription", "equal", ["LO", MARKUP], ["LO", MARKUP]);
  ab("(0008,0081)", "InstitutionAddress", "changed", ["ST", ESCAPED], ["ST", "q"]);
  ab("(7FE0,0010)", "PixelData", "not compared", ["OW", `${32 * 32 * 2} bytes`], ["OW", `${32 * 32 * 2} bytes`]);
  // The left side's raw path is shown, PS3.5 7.8.1 keys a payload by its
  // creator, so the swapped blocks align. A private payload has no keyword.
  const acme = swapped ? "(0011,1101)" : "(0011,1001)";
  const bulk = swapped ? "(0011,1001)" : "(0011,1101)";
  expectRow(problems, label, shown, acme, "", "equal", ["LO", "ZEBRA1"], ["LO", "ZEBRA1"]);
  expectRow(problems, label, shown, bulk, "", "changed", ["OB", "66 bytes"], ["OB", "66 bytes"]);
  if ([...shown.keys()].some((tag) => tag.startsWith("(0002,"))) problems.push(`${label}: a file meta row is compared`);
  const nested = rows.filter((row) => row.children > 0);
  if (nested.length) problems.push(`${label}: ${nested.length} rows hold a child element, ${JSON.stringify(nested[0].cells)}`);
}

async function readClipboard(page) {
  return page.evaluate(() => navigator.clipboard.readText());
}

async function selectRow(page, tag) {
  const at = await page.evaluate((wanted) => Array.from(document.querySelectorAll("#compare-rows tr")).findIndex((row) => row.cells[0].textContent === wanted), tag);
  if (at < 0) throw new Error(`no compare row ${tag} to select`);
  await page.locator("#compare-rows tr").nth(at).click();
  const current = await page.evaluate(() => Array.from(document.querySelectorAll('#compare-rows tr[aria-current="true"]')).map((row) => row.cells[0].textContent));
  if (JSON.stringify(current) !== JSON.stringify([tag])) throw new Error(`after selecting ${tag} the rows marked current are ${JSON.stringify(current)}`);
}

function noSentinel(problems, label, surfaces) {
  for (const line of surfaces) {
    if (SENTINELS.some((value) => line.includes(value))) problems.push(`AC10 ${label}: a planted value reached ${line.slice(0, 40)}`);
  }
}

async function fixedStatus(problems, page, label) {
  const sentence = await statusText(page);
  if (!FIXED.has(sentence)) problems.push(`${label}: the status line reads a sentence that is not fixed`);
}

// Holds the first compare request until `release` fulfils it with the body
// given then. Later requests continue to the viewer.
// `aborted` reads true when the page aborted the held request, seen as a
// failed request with net::ERR_ABORTED or as a fulfil that rejects.
async function holdFirstCompare(page) {
  let held = null;
  let heldResolve;
  let failed = false;
  let rejected = false;
  const arrived = new Promise((resolve) => { heldResolve = resolve; });
  const onFailed = (request) => {
    if (request === held?.request() && (request.failure()?.errorText || "").includes("ERR_ABORTED")) failed = true;
  };
  page.on("requestfailed", onFailed);
  const handler = async (route) => {
    if (held) return route.continue();
    held = route;
    heldResolve();
    return undefined;
  };
  await page.route("**/metadata/compare", handler);
  return {
    arrived,
    aborted: () => failed || rejected,
    async release(body) {
      // The fulfil can itself trigger a refetch, which must reach the server
      // rather than this handler. Registering the pass-through first keeps a
      // route on the page, so interception stays on and the held request is
      // still ours to fulfil. Unrouting every
      // handler instead would hand the held request to the server, and the
      // fulfil would then fail as already handled.
      await page.route("**/metadata/compare", (route) => route.continue());
      await page.unroute("**/metadata/compare", handler);
      await held.fulfill({ status: 200, contentType: "application/json", body }).catch((error) => {
        if (String(error).includes("already handled")) throw new Error(`the held compare request was handled before release: ${error}`);
        rejected = true;
      });
      page.off("requestfailed", onFailed);
    },
  };
}

const STALE = JSON.stringify([{ tag: "(0009,0001)", name: "StaleRow", result: "equal", a: { vr: "LO", value: "STALE" }, b: { vr: "LO", value: "STALE" } }]);

async function local(problems, notes, url, chromium, root, named) {
  const browser = await chromium.launch({ headless: true });
  try {
    const origin = new URL(url).origin;
    const context = await browser.newContext({ viewport: { width: 1400, height: 900 } });
    await context.grantPermissions(["clipboard-read", "clipboard-write"], { origin });
    await context.addInitScript(clipboardProbe);
    const { page, surfaces, compares, route } = await openFolder(context, url, join(root, "pair"));
    await openSheet(page);

    // AC5. The headers table paints beside the Compare section.
    const headerCount = await page.evaluate(() => document.querySelectorAll("#header-rows tr[data-kind]").length);
    if (!(headerCount > 0)) problems.push("AC5: the headers table painted no rows");

    // The picker, one choice per File. a.dcm is the sheet's file.
    const labels = ["pair/a.dcm", "pair/b.dcm", "pair/c.dcm", "pair/d.dcm, 2 frames", "pair/e.dcm"];
    const listA = await options(page, "a");
    const listB = await options(page, "b");
    if (JSON.stringify(listA) !== JSON.stringify(["Choose a file", ...labels])) problems.push(`picker A lists ${JSON.stringify(listA)}`);
    if (JSON.stringify(listB) !== JSON.stringify(["Choose a file", ...labels.slice(1)])) problems.push(`picker B lists ${JSON.stringify(listB)}`);
    if ((await chosenLabel(page, "a")) !== labels[0] || (await chosenLabel(page, "b")) !== "Choose a file") problems.push("the sheet's file is not side A with B cleared");
    if ((await statusText(page)) !== PICK_B) problems.push(`the opened sheet reads "${await statusText(page)}"`);
    if (JSON.stringify(await copyState(page)) !== "[true,true,true,true]") problems.push("copy controls are enabled before a comparison");
    if (compares.length) problems.push("a compare request was sent before B was chosen");

    // AC1, a against b, on the held route of the F-310 amendment. b.dcm's
    // frame is decoded by the prefetch after the open, and the histogram
    // panel's ask decodes a.dcm's held id after its settle delay. A
    // completed decode retires the posted bytes when no hold names the id,
    // so waiting for that ask to commit fixes the order: both prior ids
    // answer 410 at `/compare-hold`, both files are posted again under the
    // compare's hold, and the one compare names the new pair and answers
    // 200. Before F-310 the compare itself answered 410 and one retry held
    // both files again, two requests.
    await histogramRetiresA(page);
    const firstBefore = compares.length;
    const firstRouteBefore = route.length;
    const firstPrior = await pairIds(page);
    await named?.reach(page, "compare");
    await choose(page, "b", labels[1]);
    await waitStatus(page, SHOWN);
    const firstPair = compares.slice(firstBefore).map((body) => JSON.parse(body));
    const firstRoute = await holdRoute(page, route, firstRouteBefore, compares.slice(firstBefore), firstPrior);
    if (JSON.stringify(firstRoute) !== REHELD) problems.push(`AC1: the first pair did not hold both files again under its hold, ${JSON.stringify(firstRoute)}`);
    const ab = await painted(page);
    checkPair(problems, "AC1 a-b", ab, false);
    const abRows = await page.evaluate(() => compareState.rows);
    notes.push(`a against b: ${ab.length} rows`);
    if ((await options(page, "a")).includes(labels[1])) problems.push("A offers the file B holds");
    if (JSON.stringify(await copyState(page)) !== "[true,true,true,false]") problems.push(`with no row selected the copy controls are ${JSON.stringify(await copyState(page))}`);

    // AC2. The real clipboard read back after each control.
    await page.evaluate(() => navigator.clipboard.writeText("CLIPBOARD-SENTINEL"));
    await selectRow(page, "(0028,1050)");
    const writesBefore = await page.evaluate(() => window.__writes.length);
    for (const [control, kind, want] of [["#copy-tag", "tag", "(0028,1050)"], ["#copy-a", "a", "40"], ["#copy-b", "b", "60"]]) {
      await page.locator(control).click();
      await waitStatus(page, COPIED[kind]);
      const got = await readClipboard(page);
      if (got !== want) problems.push(`AC2 ${kind}: the clipboard holds ${JSON.stringify(got)}, expected ${JSON.stringify(want)}`);
    }
    const precedingWrites = named && await page.evaluate(index => window.__writes.length - index, writesBefore);
    await named?.reach(page, "copy");
    await page.locator("#copy-comparison").click();
    await waitStatus(page, COPIED.comparison);
    const tsv = await readClipboard(page);
    const wantTsv = expectedTsv(abRows, labels[0], labels[1]);
    if (tsv !== wantTsv) problems.push("AC2: the copied comparison is not the plan's TSV of the reply");
    const tsvLines = tsv.split("\n");
    if (tsvLines[0] !== "path\tresult\tA pair/a.dcm\tB pair/b.dcm") problems.push(`AC2: the TSV header is ${JSON.stringify(tsvLines[0])}`);
    if (!tsvLines.includes("(0008,0081)\tchanged\ta\\\\b\\tc\\r\\nd\tq")) problems.push("AC2: the TSV does not carry the escaped ST row");
    if (!tsvLines.includes("(7FE0,0010)\tnot compared\t2048 bytes\t2048 bytes")) problems.push("AC2: the TSV does not carry Pixel Data as not compared");
    if (!tsvLines.includes("(0008,0080)\tabsent-b\tSENTINEL-INSTITUTION\t")) problems.push("AC2: the TSV does not carry the absent-b row");
    if (tsvLines.length !== abRows.length + 1 || tsvLines.some((line) => line.split("\t").length !== 4)) problems.push("AC2: the TSV is not one line of four fields per row");
    if (named) {
      const { createHash } = await import("node:crypto");
      const sha256 = value => createHash("sha256").update(value).digest("hex");
      named.settle({
        detailsOpen: await page.locator("#compare").evaluate(node => node.open),
        headerCount, paintedCount: ab.length,
        files: [await chosenLabel(page, "a"), await chosenLabel(page, "b")],
        changedCenter: byTag(ab).get("(0028,1050)")?.cells,
        requests: firstRoute,
        clipboard: { precedingWrites,
          writes: await page.evaluate(index => window.__writes.length - index, writesBefore),
          lines: tsvLines.length, fourFields: tsvLines.every(line => line.split("\t").length === 4),
          header: tsvLines[0], sha256: sha256(tsv), expectedSha256: sha256(wantTsv) },
      });
    }
    // An absent side has nothing to copy.
    await selectRow(page, "(0008,0080)");
    if (JSON.stringify(await copyState(page)) !== "[false,false,true,false]") problems.push(`AC2: on an absent-b row the copy controls are ${JSON.stringify(await copyState(page))}`);

    // AC4. Two clicks, two writes, the same text.
    await selectRow(page, "(0028,0030)");
    const countBefore = await page.evaluate(() => window.__writes.length);
    await page.locator("#copy-a").click();
    await waitStatus(page, COPIED.a);
    await page.locator("#copy-a").click();
    await waitStatus(page, COPIED.a);
    const twice = await page.evaluate((from) => window.__writes.slice(from), countBefore);
    if (JSON.stringify(twice) !== JSON.stringify(["0.7\\0.5", "0.7\\0.5"])) problems.push(`AC4: two clicks wrote ${JSON.stringify(twice)}`);
    if ((await readClipboard(page)) !== "0.7\\0.5") problems.push("AC4: the twice-copied value is not on the clipboard");
    notes.push(`clipboard writes: ${(await page.evaluate(() => window.__writes.length)) - writesBefore}`);
    await fixedStatus(problems, page, "AC2");

    // The success path with no retry. A held id answers 410 once its file's
    // frames are all decoded and stored, because held.rs retires the
    // encoded bytes through take_encoded_if_ready. The first pair held
    // b.dcm again and nothing decodes it since, and d.dcm's second frame is
    // never decoded here, so b against d takes exactly one request.
    await choose(page, "b", "");
    await choose(page, "a", labels[1]);
    const directBefore = compares.length;
    await choose(page, "b", labels[3]);
    await waitStatus(page, SHOWN);
    const direct = compares.slice(directBefore).map((body) => JSON.parse(body));
    if (direct.length !== 1) problems.push(`AC11: b against d took ${direct.length} compare requests, not one`);
    else if (direct[0].a !== firstPair.at(-1)?.b) problems.push("AC11: b against d did not use the id the first pair held");

    // AC1, the swap, b.dcm against a.dcm. b.dcm's id is still held from b
    // against d. a.dcm is the displayed file, and the histogram panel
    // decodes it again under the id the first pair gave it after its settle
    // delay, so this pick can race that decode. The F-310 amendment's hold
    // settles the race either way: a renewal before the decode completes
    // answers 200 and the server keeps the bytes through it, and one after
    // answers 410 `file-gone` and a.dcm is posted again under the compare's
    // hold. Each prior id answers 200 or 410 at `/compare-hold`, a side
    // changes id exactly when its id answered 410, and the swap sends one
    // compare that answers 200. A compare 410 and a retry is the defect
    // F-310 fixes, and is refused.
    await choose(page, "b", "");
    const swapPrior = (await pairIds(page)).reverse();
    const swapBefore = compares.length;
    const swapRouteBefore = route.length;
    await choose(page, "b", labels[0]);
    await waitStatus(page, SHOWN);
    checkPair(problems, "AC1 b-a", await painted(page), true);
    const swapRoute = await holdRoute(page, route, swapRouteBefore, compares.slice(swapBefore), swapPrior);
    const swapAnswers = route.slice(swapRouteBefore).filter((entry) => entry.path === "/metadata/compare").map((entry) => entry.status);
    notes.push(`swap: ${swapRoute.count} compare requests, hold answers ${JSON.stringify(swapRoute.gone)}`);
    if (swapRoute.count !== 1 || JSON.stringify(swapAnswers) !== "[200]" || !swapRoute.oneHold ||
        !swapRoute.gone.every((status) => status === 200 || status === 410) ||
        swapRoute.changedA !== (swapRoute.gone[0] === 410) || swapRoute.changedB !== (swapRoute.gone[1] === 410)) {
      problems.push(`AC1: the swap did not compare once under its hold, ${JSON.stringify({ ...swapRoute, answers: swapAnswers })}`);
    }

    // AC3 (a). A held reply for b is outlived by c, and never paints.
    await choose(page, "b", "");
    await choose(page, "a", labels[0]);
    const hold = await holdFirstCompare(page);
    await choose(page, "b", labels[1]);
    await hold.arrived;
    await choose(page, "b", labels[2]);
    await waitStatus(page, SHOWN);
    await hold.release(STALE);
    await page.waitForTimeout(300);
    const ac = byTag(await painted(page));
    if (ac.has("(0009,0001)")) problems.push("AC3: the held reply for an earlier selection painted");
    expectRow(problems, "AC3 a-c", ac, "(0028,1050)", "WindowCenter", "changed", ["DS", "40"], ["DS", "50"]);
    expectRow(problems, "AC3 a-c", ac, "(0028,0030)", "PixelSpacing", "equal", ["DS", "0.7\\0.5"], ["DS", "0.7\\0.5"]);
    if ((await statusText(page)) !== SHOWN) problems.push("AC3: the stale reply moved the status line");

    // AC3 (b). B changes with the reply held: the table clears, Copy
    // comparison is disabled and a click leaves the clipboard sentinel.
    await page.evaluate(() => navigator.clipboard.writeText("CLIPBOARD-SENTINEL"));
    const hold2 = await holdFirstCompare(page);
    await choose(page, "b", labels[1]);
    await hold2.arrived;
    const cleared = await page.evaluate(() => document.querySelectorAll("#compare-rows tr").length);
    if (cleared !== 0 || JSON.stringify(await copyState(page)) !== "[true,true,true,true]") problems.push(`AC3: with the reply held ${cleared} rows show and copy is ${JSON.stringify(await copyState(page))}`);
    await page.locator("#copy-comparison").click({ force: true });
    await page.waitForTimeout(100);
    if ((await readClipboard(page)) !== "CLIPBOARD-SENTINEL") problems.push("AC3: a disabled Copy comparison changed the clipboard");
    await hold2.release(STALE);
    // The released STALE reply is this selection's own reply, so it paints.
    await waitStatus(page, SHOWN);
    if (!byTag(await painted(page)).has("(0009,0001)")) problems.push("AC3: the released held reply for the current selection did not paint");

    // AC3 (b), a write outlived by a selection change lands and writes no
    // status. The deferred wrapper calls through to the real API.
    await choose(page, "b", labels[2]);
    await waitStatus(page, SHOWN);
    await selectRow(page, "(0028,1050)");
    await page.evaluate(() => { window.__hold = true; });
    await page.locator("#copy-b").click();
    await page.waitForFunction(() => window.__held.length === 1);
    await choose(page, "b", "");
    await page.evaluate(() => { window.__hold = false; return Promise.all(window.__held.splice(0).map((go) => go())); });
    await page.waitForTimeout(100);
    if ((await readClipboard(page)) !== "50") problems.push("AC3: the write issued before the selection change did not land");
    if ((await statusText(page)) !== PICK_B) problems.push(`AC3: the stale write wrote the status "${await statusText(page)}"`);

    // The refusals by name. e.dcm carries a notice, so the real route
    // refuses it as incomplete, with no row and no copy target.
    await choose(page, "b", labels[4]);
    await waitStatus(page, INCOMPLETE);
    if ((await page.evaluate(() => document.querySelectorAll("#compare-rows tr").length)) !== 0 || JSON.stringify(await copyState(page)) !== "[true,true,true,true]") {
      problems.push("compare-incomplete left a row or a copy target");
    }
    for (const [status, code, sentence] of [[400, "not-part10", NOT_PART10], [503, "busy", BUSY]]) {
      await choose(page, "b", "");
      await page.route("**/metadata/compare", (route) => route.fulfill({ status, headers: { "X-Ocelli-Error": code, "Content-Type": "text/plain" }, body: "refused" }));
      await choose(page, "b", labels[1]);
      await waitStatus(page, sentence);
      await page.unroute("**/metadata/compare");
      if ((await page.evaluate(() => document.querySelectorAll("#compare-rows tr").length)) !== 0) problems.push(`${code} left rows painted`);
    }

    // Both held ids forgotten before the pick. The F-310 amendment's hold
    // finds both gone at `/compare-hold`, both files are held again under
    // new ids and the compare's hold, and the pair compares in one request.
    await choose(page, "b", "");
    const old = await pairIds(page);
    if (new Set(old).size !== 2 || old.includes(null)) problems.push(`AC11: the page does not hold a.dcm and b.dcm under two ids, ${JSON.stringify(old)}`);
    await page.evaluate((ids) => fetch("/forget", { method: "POST", body: ids.join("\n") }).then((response) => response.arrayBuffer()), old);
    const forgetBefore = compares.length;
    const forgetRouteBefore = route.length;
    await choose(page, "b", labels[1]);
    await waitStatus(page, SHOWN);
    const forgetRoute = await holdRoute(page, route, forgetRouteBefore, compares.slice(forgetBefore), old);
    if (JSON.stringify(forgetRoute) !== REHELD) problems.push(`AC11: a pair forgotten before the pick did not hold both files again, ${JSON.stringify(forgetRoute)}`);
    checkPair(problems, "AC11 held again", await painted(page), false);

    // The 410 retry. Both held ids are forgotten while the compare is in
    // flight, after the hold was placed, so the server's compare answers
    // 410 `file-gone`. One 410 forgets both, both files are held again
    // under new ids and the same hold, and the pair compares. A second 410
    // is refused by name.
    await choose(page, "b", "");
    let inFlight = null;
    await page.route("**/metadata/compare", async (intercepted) => {
      if (inFlight) return intercepted.continue();
      const body = JSON.parse(intercepted.request().postData() || "{}");
      inFlight = [body.a, body.b];
      await page.evaluate((ids) => fetch("/forget", { method: "POST", body: ids.join("\n") }).then((response) => response.arrayBuffer()), inFlight);
      return intercepted.continue();
    });
    const sentBefore = compares.length;
    const sentRouteBefore = route.length;
    await choose(page, "b", labels[1]);
    await waitStatus(page, SHOWN);
    await page.unroute("**/metadata/compare");
    const retried = compares.slice(sentBefore).map((body) => JSON.parse(body));
    const answered = await compareAnswers(route, sentRouteBefore, retried.length);
    if (retried.length !== 2) problems.push(`AC11: the 410 retry sent ${retried.length} compare requests`);
    else {
      if (retried[0].a !== inFlight?.[0] || retried[0].b !== inFlight?.[1]) problems.push("AC11: the first request did not name the held pair");
      if ([retried[1].a, retried[1].b].some((id) => inFlight.includes(id))) problems.push("AC11: the retry reused an old id");
      const answers = answered.map((entry) => [entry.status, entry.error]);
      if (JSON.stringify(answers) !== JSON.stringify([[410, "file-gone"], [200, null]])) problems.push(`AC11: the compare and its retry answered ${JSON.stringify(answers)}`);
      if (answered.length !== 2 || answered[1].hold !== answered[0].hold) problems.push("AC11: the retry did not carry the compare's own hold");
      // Every post of the pick carries the compare's hold, and the retry
      // posts both files again after the 410.
      const picked = route.slice(sentRouteBefore);
      const posts = picked.filter((entry) => entry.path === "/file");
      const reposts = picked.slice(picked.indexOf(answered[0])).filter((entry) => entry.path === "/file");
      const token = await page.evaluate(() => PAGE_TOKEN);
      if (reposts.length !== 2 || posts.some((entry) => entry.status !== 200 || entry.hold !== answered[0].hold || entry.page !== token)) {
        problems.push(`AC11: the retry did not post both files again under the compare's hold, ${JSON.stringify(posts)}`);
      }
    }
    checkPair(problems, "AC11 retried", await painted(page), false);
    await choose(page, "b", "");
    await page.route("**/metadata/compare", (route) => route.fulfill({ status: 410, headers: { "X-Ocelli-Error": "file-gone", "Content-Type": "text/plain" }, body: "gone" }));
    const goneBefore = compares.length;
    await choose(page, "b", labels[1]);
    await waitStatus(page, GONE);
    await page.unroute("**/metadata/compare");
    if (compares.length - goneBefore !== 2) problems.push(`AC11: a repeated 410 sent ${compares.length - goneBefore} requests`);
    if (JSON.stringify(await copyState(page)) !== "[true,true,true,true]") problems.push("AC11: a repeated 410 left a copy control enabled");

    // A slow reply body for b is outlived by c. Its rows never paint and
    // its status never lands.
    await choose(page, "b", "");
    await page.evaluate(() => { window.__jsonHold = true; });
    await choose(page, "b", labels[1]);
    await page.waitForFunction(() => window.__jsonHeld !== null);
    await choose(page, "b", labels[2]);
    await waitStatus(page, SHOWN);
    await page.evaluate(() => window.__jsonHeld());
    await page.waitForTimeout(300);
    const slow = byTag(await painted(page));
    expectRow(problems, "slow body a-c", slow, "(0028,1050)", "WindowCenter", "changed", ["DS", "40"], ["DS", "50"]);
    if ((await statusText(page)) !== SHOWN) problems.push(`the slow body's stale path wrote the status "${await statusText(page)}"`);
    await page.evaluate(() => { window.__jsonHeld = null; });

    // A 410 whose retry is outlived while it holds the files again. The
    // first compare answers 410 and the retry's first /file post is held.
    // B is cleared meanwhile, then the post is released. The stale path
    // writes no status and sends no second compare request.
    await choose(page, "b", "");
    let fileHeld = null;
    let fileArrived;
    const filePosted = new Promise((resolve) => { fileArrived = resolve; });
    let answered410 = false;
    await page.route("**/metadata/compare", (route) => {
      if (answered410) return route.continue();
      answered410 = true;
      return route.fulfill({ status: 410, headers: { "X-Ocelli-Error": "file-gone", "Content-Type": "text/plain" }, body: "gone" });
    });
    await page.route("**/file", (route) => {
      if (fileHeld) return route.continue();
      fileHeld = route;
      fileArrived();
      return undefined;
    });
    const retryBefore = compares.length;
    await choose(page, "b", labels[1]);
    await filePosted;
    await choose(page, "b", "");
    await waitStatus(page, PICK_B);
    await fileHeld.continue();
    await page.waitForTimeout(500);
    if ((await statusText(page)) !== PICK_B) problems.push(`AC11: a retry outlived while holding the files wrote the status "${await statusText(page)}"`);
    if (compares.length - retryBefore !== 1) problems.push(`AC11: a retry outlived while holding the files sent ${compares.length - retryBefore} compare requests`);
    await page.unroute("**/file");
    await page.unroute("**/metadata/compare");

    // AC4. A reply held while the sheet closes paints nothing and writes
    // no status, read before the sheet opens again.
    await choose(page, "b", "");
    const held = await holdFirstCompare(page);
    await choose(page, "b", labels[1]);
    await held.arrived;
    await page.locator("#close-headers").click();
    await held.release(STALE);
    await page.waitForTimeout(300);
    const closed = await page.evaluate(() => ({ rows: document.querySelectorAll("#compare-rows tr").length, status: document.getElementById("compare-status").textContent }));
    if (closed.rows !== 0 || closed.status !== "") problems.push(`AC4: a reply released after close left ${JSON.stringify(closed)}`);
    await openSheet(page);

    // AC4. Close, step to c.dcm and reopen. A is c, B is cleared, no row
    // survives.
    await choose(page, "b", labels[1]);
    await waitStatus(page, SHOWN);
    await page.locator("#close-headers").click();
    await page.evaluate(() => showIndex(activeViewport(), 2));
    await page.waitForFunction(() => displayedImage(activeViewport())?.file.name === "c.dcm");
    await openSheet(page);
    if ((await chosenLabel(page, "a")) !== labels[2] || (await chosenLabel(page, "b")) !== "Choose a file") problems.push("AC4: the reopened sheet did not default A to c.dcm with B cleared");
    if ((await page.evaluate(() => document.querySelectorAll("#compare-rows tr").length)) !== 0 || !(await page.evaluate(() => document.getElementById("compare-wrap").hidden))) problems.push("AC4: rows of the earlier open survived");

    // AC4. A folder replacement while a reply is held clears the table and
    // the copy controls, and the held reply paints nothing.
    const hold3 = await holdFirstCompare(page);
    await choose(page, "b", labels[0]);
    await hold3.arrived;
    // The new folder's /file post is held, so the sheet is read while the
    // folder is still being read: no choice and the request for two files.
    let readHeld = null;
    let readArrived;
    const reading = new Promise((resolve) => { readArrived = resolve; });
    await page.route("**/file", (route) => {
      if (readHeld) return route.continue();
      readHeld = route;
      readArrived();
      return undefined;
    });
    await page.locator("#folder").setInputFiles(join(root, "other"));
    await reading;
    const during = await page.evaluate(() => ({ status: document.getElementById("compare-status").textContent,
      options: document.getElementById("compare-a").options.length + document.getElementById("compare-b").options.length }));
    if (during.status !== "Choose two files to compare." || during.options !== 0) problems.push(`AC4: while the new folder is read the sheet shows ${JSON.stringify(during)}`);
    await readHeld.continue();
    await page.unroute("**/file");
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("1 series.") && allImages().some((image) => image.file.name === "x.dcm"));
    await hold3.release(STALE);
    await page.waitForTimeout(300);
    if (!hold3.aborted()) problems.push("AC4: the folder replacement did not abort the compare request in flight");
    if ((await statusText(page)) !== "Choose two files to compare.") problems.push(`AC4: after the folder replacement the status reads "${await statusText(page)}"`);
    // The new folder's one file is offered on both sides, neither chosen.
    const replaced = await page.evaluate(() => ({ rows: document.querySelectorAll("#compare-rows tr").length,
      a: Array.from(document.getElementById("compare-a").options).map((option) => option.textContent),
      b: Array.from(document.getElementById("compare-b").options).map((option) => option.textContent),
      chosen: [document.getElementById("compare-a").value, document.getElementById("compare-b").value] }));
    const refilled = ["Choose a file", "other/x.dcm"];
    if (replaced.rows !== 0 || JSON.stringify(replaced.a) !== JSON.stringify(refilled) || JSON.stringify(replaced.b) !== JSON.stringify(refilled) || JSON.stringify(replaced.chosen) !== '["",""]') {
      problems.push(`AC4: after the folder replacement ${JSON.stringify(replaced)}`);
    }
    if (JSON.stringify(await copyState(page)) !== "[true,true,true,true]") problems.push("AC4: a copy control is enabled after the folder replacement");

    // AC6. No tier, Caps or GPU name in the Compare script.
    const source = await page.evaluate(() => [compareChoiceList, compareSourceKey, compareSame, compareChoice, fillCompareSelect, fillComparePickers, retireCompare, compareStatus,
      openCompare, closeCompare, resetCompare, compareSourceChanged, compareSelectionChanged, sendCompare, compareIds, compareRefusal, fetchCompare,
      compareResultText, compareCell, paintCompareRows, selectCompareRow, syncCopyControls, tsvField, compareTsv, copyCompare].map((fn) => fn.toString()).join("\n"));
    if (/tier|caps|gpu|webgl|adapter/i.test(source)) problems.push("AC6: the Compare script names a tier, Caps or a GPU API");
    noSentinel(problems, "local", surfaces);
    await page.close();
    await context.close();

    // AC11. One side answered X-Ocelli-Held: 0 when the folder was read.
    // Its id is empty, so the pair is refused by name before any compare
    // request. The real reply's body is kept and only the header changes.
    const unheldContext = await browser.newContext({ viewport: { width: 1400, height: 900 } });
    const bBytes = readFileSync(join(root, "pair", "b.dcm"));
    const unheld = await openFolder(unheldContext, url, join(root, "pair"), { setup: (target) => target.route("**/file", async (route) => {
      const body = route.request().postDataBuffer();
      const response = await route.fetch();
      if (!body || !body.equals(bBytes)) return route.fulfill({ response });
      return route.fulfill({ response, headers: { ...response.headers(), "x-ocelli-held": "0" } });
    }) });
    if (await unheld.page.evaluate(() => filePosts.get(allImages().find((image) => image.file.name === "b.dcm").file) !== "")) problems.push("AC11: the route did not leave b.dcm unheld");
    await openSheet(unheld.page);
    const unheldBefore = unheld.compares.length;
    await choose(unheld.page, "b", labels[1]);
    await waitStatus(unheld.page, "The comparison is refused because a file is not held by this process.");
    await unheld.page.waitForTimeout(200);
    if (unheld.compares.length !== unheldBefore) problems.push("AC11: an unheld side sent a compare request");
    if ((await unheld.page.evaluate(() => document.querySelectorAll("#compare-rows tr").length)) !== 0 || JSON.stringify(await copyState(unheld.page)) !== "[true,true,true,true]") problems.push("AC11: an unheld side left rows or a copy control");
    noSentinel(problems, "unheld", unheld.surfaces);
    await unheldContext.close();

    // AC11. b.dcm is rewritten on disk after the open, so its File no
    // longer reads, as changed.mjs does. The page's own probe marks it
    // changed, and the pair is refused with FILE_CHANGED before any compare
    // request.
    const changedContext = await browser.newContext({ viewport: { width: 1400, height: 900 } });
    const changedRun = await openFolder(changedContext, url, join(root, "changed"));
    const rewritten = join(root, "changed", "b.dcm");
    writeFileSync(rewritten, Buffer.concat([readFileSync(rewritten), Buffer.alloc(2)]));
    utimesSync(rewritten, new Date(Date.now() + 60000), new Date(Date.now() + 60000));
    await changedRun.page.evaluate(() => probeActive());
    await changedRun.page.waitForFunction(() => allImages().some((image) => image.file.name === "b.dcm" && changedFiles.has(image.file)));
    await openSheet(changedRun.page);
    const changedBefore = changedRun.compares.length;
    await choose(changedRun.page, "b", "changed/b.dcm");
    await waitStatus(changedRun.page, CHANGED);
    await changedRun.page.waitForTimeout(200);
    if (changedRun.compares.length !== changedBefore) problems.push("AC11: a changed side sent a compare request");
    if ((await changedRun.page.evaluate(() => document.querySelectorAll("#compare-rows tr").length)) !== 0 || JSON.stringify(await copyState(changedRun.page)) !== "[true,true,true,true]") problems.push("AC11: a changed side left rows or a copy control");
    await changedContext.close();

    // AC3 (c). clipboard-write denied explicitly through CDP, then no
    // clipboard at all.
    const denied = await browser.newContext({ viewport: { width: 1400, height: 900 } });
    const deniedRun = await openFolder(denied, url, join(root, "pair"));
    const cdp = await browser.newBrowserCDPSession();
    const contexts = await cdp.send("Target.getBrowserContexts");
    for (const browserContextId of contexts.browserContextIds) {
      await cdp.send("Browser.setPermission", { permission: { name: "clipboard-write" }, setting: "denied", origin, browserContextId });
      await cdp.send("Browser.setPermission", { permission: { name: "clipboard-sanitized-write" }, setting: "denied", origin, browserContextId }).catch(() => {});
    }
    await openSheet(deniedRun.page);
    await choose(deniedRun.page, "b", labels[1]);
    await waitStatus(deniedRun.page, SHOWN);
    await selectRow(deniedRun.page, "(0028,1050)");
    await deniedRun.page.locator("#copy-a").click();
    await waitStatus(deniedRun.page, DENIED);
    await deniedRun.page.evaluate(() => Object.defineProperty(Navigator.prototype, "clipboard", { get: () => undefined, configurable: true }));
    await deniedRun.page.locator("#copy-a").click();
    await waitStatus(deniedRun.page, UNAVAILABLE);
    noSentinel(problems, "denied", deniedRun.surfaces);
    await denied.close();

    // AC6. WebGPU and WebGL2 taken away before the page script runs: the
    // same comparison.
    const flat = await chromium.launch({ headless: true, args: ["--disable-3d-apis", "--disable-gpu"] });
    try {
      const bare = await flat.newContext({ viewport: { width: 1400, height: 900 } });
      const run = await openFolder(bare, url, join(root, "pair"), { setup: (target) => target.addInitScript(() => {
        Object.defineProperty(Navigator.prototype, "gpu", { get: () => undefined, configurable: true });
        const context = HTMLCanvasElement.prototype.getContext;
        HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
          return kind === "webgl2" || kind === "webgpu" ? null : context.call(this, kind, ...rest);
        };
      }) });
      await openSheet(run.page);
      await choose(run.page, "b", labels[1]);
      await waitStatus(run.page, SHOWN);
      if (JSON.stringify(await painted(run.page)) !== JSON.stringify(ab)) problems.push("AC6: the comparison differs with no GPU");
      await bare.close();
    } finally {
      await flat.close();
    }
    return browser.version();
  } finally {
    await browser.close();
  }
}

async function freePort() {
  const server = createServer();
  await new Promise((resolve, reject) => { server.once("error", reject); server.listen(0, "127.0.0.1", resolve); });
  const port = server.address().port;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

// A 64 by 64 secondary capture for the synthetic upstream, PS3.3 C.7.6.3.
function remoteImage(instance) {
  const sop = "1.2.840.10008.5.1.4.1.1.7";
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(sop)),
    shortEl(0x0002, 0x0003, "UI", uid(instance)),
    shortEl(0x0002, 0x0010, "UI", uid(EXPLICIT_LE)),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.250")),
  ]);
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(0x0002, 0x0000, "UL", u32(meta.length)), meta,
    shortEl(0x0008, 0x0016, "UI", uid(sop)), shortEl(0x0008, 0x0018, "UI", uid(instance)),
    shortEl(0x0008, 0x0060, "CS", text("OT")),
    shortEl(0x0020, 0x000d, "UI", uid("2.25.25040")), shortEl(0x0020, 0x000e, "UI", uid("2.25.25041")),
    shortEl(0x0028, 0x0002, "US", u16(1)), shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2")),
    shortEl(0x0028, 0x0010, "US", u16(64)), shortEl(0x0028, 0x0011, "US", u16(64)),
    shortEl(0x0028, 0x0100, "US", u16(16)), shortEl(0x0028, 0x0101, "US", u16(16)),
    shortEl(0x0028, 0x0102, "US", u16(15)), shortEl(0x0028, 0x0103, "US", u16(0)),
    shortEl(0x0028, 0x1050, "DS", text("127.5")), shortEl(0x0028, 0x1051, "DS", text("255")),
    longEl(0x7fe0, 0x0010, "OW", Buffer.alloc(64 * 64 * 2)),
  ]);
}

const FETCHED = "The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.";
const DISPLAYED = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";

async function remoteState(page, expected) {
  await page.waitForFunction((value) => document.querySelector("#remote-state")?.textContent === value, expected, { timeout: 30000 });
}

// AC9. A remote frame in viewport 2 is a choice refused by name, and its
// release is a viewport source change that drops a held reply.
async function remote(problems, notes, binary, chromium, root) {
  const study = "2.25.25040", series = "2.25.25041", instance = "2.25.25042";
  const port = await freePort();
  const origin = `http://127.0.0.1:${port}`;
  const upstream = await startSyntheticDicomweb({ origin, study, series, instances: [{ uid: instance, part10: remoteImage(instance) }] });
  let viewer = null;
  const browser = await chromium.launch({ headless: true });
  try {
    viewer = await startViewer(binary, { OCELLI_PORT: String(port), OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url, OCELLI_VIEWER_WADO_URI_URL: `${upstream.url}/wado` });
    const context = await browser.newContext({ viewport: { width: 1400, height: 900 } });
    const { page, surfaces, compares, route } = await openFolder(context, `${origin}/`, join(root, "pair"));
    await page.evaluate(() => { setLayout(2, 1); loadSeries(viewports[1], viewports[0].seriesKey); setActive(1); });
    await page.click("#source-dicomweb");
    await page.locator("#remote-list button", { hasText: study }).click();
    await page.locator("#remote-list button", { hasText: series }).click();
    await page.locator("#remote-list button", { hasText: instance }).click();
    await remoteState(page, FETCHED);
    await page.click("#remote-display");
    await remoteState(page, DISPLAYED);
    if (!(await page.evaluate(() => viewports[1].remoteDisplayed && !viewports[0].remoteDisplayed))) problems.push("AC9: the remote frame is not in viewport 2 alone");
    await page.evaluate(() => setActive(0));
    await openSheet(page);
    const headerCount = await page.evaluate(() => document.querySelectorAll("#header-rows tr[data-kind]").length);
    if (!(headerCount > 0)) problems.push("AC9: the local Headers rows did not paint beside a remote frame");
    const listed = await options(page, "b");
    if (!listed.includes("Remote frame in viewport 2")) problems.push(`AC9: B lists ${JSON.stringify(listed)}`);
    const before = compares.length;
    await choose(page, "b", "Remote frame in viewport 2");
    await waitStatus(page, REMOTE);
    await page.waitForTimeout(200);
    if (compares.length !== before) problems.push("AC9: a remote side sent a compare request");
    if ((await page.evaluate(() => document.querySelectorAll("#compare-rows tr").length)) !== 0) problems.push("AC9: a remote side painted rows");
    // The composed pair below needs a.dcm's id retired, the same order the
    // local first pair waits for, rather than time passing.
    await histogramRetiresA(page);

    // The composed entry point, F-249's sheet opened on the remote-owned
    // cell itself. The remote rows paint, A starts unset and both pickers
    // list the local files and the remote frame, the remote frame refuses
    // by name with no compare request, and two local files chosen in that
    // sheet still compare.
    await page.evaluate(() => closeModal());
    await page.evaluate(() => setActive(1));
    await openSheet(page);
    const composedHeaderCount = await page.evaluate(() => document.querySelectorAll("#header-rows tr[data-kind]").length);
    if (!(composedHeaderCount > 0)) problems.push("AC9: the remote Headers rows did not paint over the remote-owned cell");
    const composedA = await chosenLabel(page, "a");
    if (composedA !== "Choose a file") problems.push(`AC9: A is not unset in the sheet over the remote-owned cell, it reads ${JSON.stringify(composedA)}`);
    const composedListed = await options(page, "a");
    if (!composedListed.includes("Remote frame in viewport 2") || !composedListed.includes("pair/a.dcm")) problems.push(`AC9: A over the remote-owned cell lists ${JSON.stringify(composedListed)}`);
    const composedBefore = compares.length;
    await choose(page, "b", "Remote frame in viewport 2");
    await choose(page, "a", "pair/a.dcm");
    await waitStatus(page, REMOTE);
    await page.waitForTimeout(200);
    if (compares.length !== composedBefore) problems.push("AC9: the sheet over the remote-owned cell sent a compare request for a remote frame");
    // Both sides carry the ids the folder open held, and both files have
    // had their frames decoded since, the displayed a.dcm and the
    // prefetched b.dcm, so held.rs retired the encoded bytes. The F-310
    // amendment's hold finds both gone at `/compare-hold`, posts both files
    // again under the compare's hold, and the pick sends one compare.
    const composedPrior = await pairIds(page);
    const composedRouteBefore = route.length;
    await choose(page, "b", "pair/b.dcm");
    await waitStatus(page, SHOWN);
    const composedRoute = await holdRoute(page, route, composedRouteBefore, compares.slice(composedBefore), composedPrior);
    if (JSON.stringify(composedRoute) !== REHELD) problems.push(`AC9: the local pair in the sheet over the remote-owned cell did not hold both files again under its hold, ${JSON.stringify(composedRoute)}`);
    await choose(page, "b", "Remote frame in viewport 2");
    await waitStatus(page, REMOTE);
    await page.evaluate(() => setActive(0));

    // A viewport source change with a reply held: the remote frame is
    // released, the held reply never paints and the pair compares again.
    const hold = await holdFirstCompare(page);
    await choose(page, "b", "pair/b.dcm");
    await hold.arrived;
    await page.evaluate(() => remoteRelease());
    await hold.release(STALE);
    await waitStatus(page, SHOWN);
    await page.waitForTimeout(300);
    const rows = byTag(await painted(page));
    if (rows.has("(0009,0001)")) problems.push("AC4: a reply held across a viewport source change painted");
    expectRow(problems, "AC4 source change", rows, "(0028,1050)", "WindowCenter", "changed", ["DS", "40"], ["DS", "60"]);
    if ((await options(page, "b")).includes("Remote frame in viewport 2")) problems.push("AC9: the released remote frame is still offered");
    noSentinel(problems, "remote", surfaces);
    notes.push(`remote: ${compares.length} compare requests`);
    await context.close();
  } finally {
    await browser.close();
    if (viewer) await stopByPid(viewer.pid);
    await upstream.close();
  }
}

async function main() {
  const { chromium } = await loadPlaywright();
  const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  const binary = runId ? process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY : await ensureViewerBinary("release", true);
  assert(binary, "named Compare requires its frozen viewer");
  const root = mkdtempSync(join(tmpdir(), "ocelli-f250-"));
  const problems = [];
  const notes = [];
  let version = "", compareReceiptObserver, namedReceipt;
  const server = await startViewer(binary);
  try {
    if (runId) {
      const { createHeaderCompareObserver } = await import("./header-compare-case-receipts.mjs");
      const { observeImagesControl } = await import("./rendered-workflows.mjs");
      const assets = JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
      compareReceiptObserver = await createHeaderCompareObserver({ runId, binary, viewerUrl: server.url, assets, observeControl: observeImagesControl });
    }
    writeFolders(root);
    version = await local(problems, notes, server.url, chromium, root, compareReceiptObserver);
    await remote(problems, notes, binary, chromium, root);
    if (compareReceiptObserver && problems.length === 0) namedReceipt = await compareReceiptObserver.finish();
  } finally {
    await stopByPid(server.pid);
    rmSync(root, { recursive: true, force: true });
  }
  // AC8. fetchCompare has one textual caller, compareSelectionChanged.
  // compareSelectionChanged and compareSourceChanged are named only by the
  // two select change listeners, live() and each other, so no frame
  // callback reaches a fetch.
  const page = readFileSync(new URL("../../src/page.html", import.meta.url), "utf8");
  const lines = page.split("\n");
  const calls = lines.filter((line) => /fetchCompare\(/.test(line) && !/^async function fetchCompare/.test(line));
  assert.equal(calls.length, 1, "fetchCompare has one textual caller");
  const callerAt = lines.findIndex((line) => line.includes("fetchCompare(compareState.token, a, b)"));
  const enclosing = lines.slice(0, callerAt + 1).reverse().find((line) => /^(async )?function /.test(line)) || "";
  if (!enclosing.startsWith("function compareSelectionChanged(")) problems.push(`AC8: fetchCompare is called from ${enclosing}`);
  const allowed = new Map([
    ['compareASelect.addEventListener("change", compareSelectionChanged);', "listener"],
    ['compareBSelect.addEventListener("change", compareSelectionChanged);', "listener"],
    ["function compareSourceChanged() {", "definition"],
    ["function compareSelectionChanged() {", "definition"],
  ]);
  const named = lines.map((line, at) => [line.trim(), at]).filter(([line]) => /compareSelectionChanged|compareSourceChanged/.test(line));
  const seen = [];
  for (const [line, at] of named) {
    if (allowed.has(line)) {
      seen.push(allowed.get(line));
      continue;
    }
    const inside = lines.slice(0, at).reverse().find((text) => /^(async )?function |^ {2}const live = /.test(text)) || "";
    const owner = /^ {2}const live = /.test(inside) ? "live" : (inside.match(/^(?:async )?function (\w+)/) || [])[1];
    if (line === "compareSourceChanged();" && (owner === "live" || owner === "compareSelectionChanged")) seen.push(owner);
    else if (line === "compareSelectionChanged();" && owner === "compareSourceChanged") seen.push(owner);
    else problems.push(`AC8: ${line} is named in ${owner || "top-level code"}`);
  }
  if (JSON.stringify(seen.sort()) !== JSON.stringify(["compareSelectionChanged", "compareSourceChanged", "definition", "definition", "listener", "listener", "live"])) problems.push(`AC8: the two handlers are named at ${JSON.stringify(seen)}`);
  console.log(`viewer ${server.url} pid ${server.pid}, Chromium ${version}`);
  for (const note of notes) console.log(note);
  if (problems.length) {
    for (const problem of problems) console.error(problem);
    process.exitCode = 1;
    return;
  }
  if (namedReceipt) console.log(namedReceipt);
  console.log("the Compare section compares two held files by the plan's rule, copies the shown text and refuses by name");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
