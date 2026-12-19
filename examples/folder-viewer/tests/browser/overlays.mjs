// F-247 AC1 to AC5, AC7, AC9 to AC11, AC13 and AC23's local route, through
// the real page, the real viewer binary and real canvas bytes read through
// the page's own canvas. Synthetic bytes only.
// PS3.3 2026d C.9.2 is the overlay plane: the origin is 1\1 at the upper
// left image pixel, image = overlay + origin - 1, bits pack low bit first,
// row major, and a top-level overlay on a multi-frame image applies to all
// frames, C.9.2.1.4. C.7.6.11 is the geometric shutter and C.7.6.15 the
// bitmap shutter. HLD 18.3's LINEAR rows for centre 40, width 400 give the
// chain bytes 0, 64, 128, 255 for stored -160, -60, 40, 240.
// https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.9.2.html
// https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.6.11.html
// Literal bytes below are the approved plan's hand values, not viewer output.
import { viewerAction } from "./viewer-tool.mjs";
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { heldCleanup } from "./window.mjs";

/* global noteKey */

function u16(value) { const out = Buffer.alloc(2); out.writeUInt16LE(value); return out; }
function i16(value) { const out = Buffer.alloc(2); out.writeInt16LE(value); return out; }
function u32(value) { const out = Buffer.alloc(4); out.writeUInt32LE(value); return out; }
function padded(value, fill = 32) { const out = Buffer.from(value, "ascii"); return out.length % 2 ? Buffer.concat([out, Buffer.from([fill])]) : out; }
const text = (value) => padded(String(value));
const uid = (value) => padded(value, 0);
const grey = (byte) => [byte, byte, byte, 255];
function itemOf(body) {
  const head = Buffer.alloc(8);
  head.writeUInt16LE(0xfffe, 0); head.writeUInt16LE(0xe000, 2); head.writeUInt32LE(body.length, 4);
  return Buffer.concat([head, body]);
}
function sq(group, element, items) { return longEl(group, element, "SQ", Buffer.concat(items)); }

// PS3.10 file meta is Explicit VR LE, as is the native dataset. No patient
// attributes are generated. Each case has distinct SOP identities.
export function overlayFile(spec, index) {
  const sopClass = "1.2.840.10008.5.1.4.1.1.2";
  const sop = `2.25.240000${index}`;
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])), shortEl(2, 2, "UI", uid(sopClass)),
    shortEl(2, 3, "UI", uid(sop)), shortEl(2, 0x10, "UI", uid("1.2.840.10008.1.2.1")),
    shortEl(2, 0x12, "UI", uid("2.25.240")),
  ]);
  const pixels = Buffer.concat(spec.samples.map((value) => (spec.signed ? i16(value) : u16(value))));
  const elements = [
    shortEl(8, 0x16, "UI", uid(sopClass)), shortEl(8, 0x18, "UI", uid(sop)),
    shortEl(0x28, 2, "US", u16(1)),
    shortEl(0x28, 4, "CS", text(spec.mono1 ? "MONOCHROME1" : "MONOCHROME2")),
    ...(spec.frames ? [shortEl(0x28, 8, "IS", text(spec.frames))] : []),
    ...(spec.seriesNumber != null ? [shortEl(0x20, 0x11, "IS", text(String(spec.seriesNumber)))] : []),
    shortEl(0x28, 0x10, "US", u16(spec.rows)), shortEl(0x28, 0x11, "US", u16(spec.columns)),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(spec.signed ? 1 : 0)),
    shortEl(0x28, 0x1050, "DS", text("40")), shortEl(0x28, 0x1051, "DS", text("400")),
    shortEl(0x28, 0x1056, "CS", text("LINEAR")),
  ];
  // One top-level overlay group per entry, PS3.3 C.9.2.
  for (const group of spec.groups || []) {
    elements.push(
      shortEl(group.group, 0x10, "US", u16(group.rows)),
      shortEl(group.group, 0x11, "US", u16(group.columns)),
      shortEl(group.group, 0x40, "CS", text("G")),
      shortEl(group.group, 0x50, "SS", Buffer.concat([i16(group.origin[0]), i16(group.origin[1])])),
      shortEl(group.group, 0x100, "US", u16(1)),
      shortEl(group.group, 0x102, "US", u16(0)),
    );
    if (group.frames) elements.push(shortEl(group.group, 0x15, "IS", text(group.frames)));
    elements.push(longEl(group.group, 0x3000, "OB", Buffer.from(group.data)));
  }
  for (const element of spec.shutter || []) elements.push(element);
  if (spec.presentation != null) elements.push(shortEl(0x18, 0x1622, "US", u16(spec.presentation)));
  // AC11: an overlay group inside the requested frame's functional-groups
  // item, PS3.3 C.9.2's per-frame shape the reader refuses.
  if (spec.perFrameOverlay) {
    const overlayElement = longEl(0x6000, 0x3000, "OB", Buffer.from([0x01, 0x00]));
    elements.push(sq(0x5200, 0x9230, [itemOf(overlayElement)]));
  }
  elements.push(longEl(0x7fe0, 0x10, "OW", pixels));
  return Buffer.concat([Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", u32(meta.length)), meta, ...elements]);
}

const rectShutter = [
  shortEl(0x18, 0x1600, "CS", text("RECTANGULAR")),
  shortEl(0x18, 0x1602, "IS", text("2")), shortEl(0x18, 0x1604, "IS", text("4")),
  shortEl(0x18, 0x1606, "IS", text("1")), shortEl(0x18, 0x1608, "IS", text("4")),
];
export { rectShutter };

export const OVERLAY_CASES = [
  // AC1. Stored 40 at window 40 and 400 draws 128. Overlay pixel (1,1) is
  // set and origin 1\1 maps it to image (1,1), pixel index 0, which draws
  // the viewer's chosen maximum 255.
  { name: "overlay-hit", rows: 4, columns: 4, seriesNumber: 1, samples: Array(16).fill(40), groups: [{ group: 0x6000, rows: 2, columns: 2, origin: [1, 1], data: [0x01, 0x00] }], rgba: [grey(255), ...Array(15).fill(grey(128))], bits: "1", shutterState: "none" },
  // AC2. Origin 0\0 puts the set bit outside the image, so the canvas is
  // 128 everywhere and nothing wraps in.
  { name: "overlay-outside", rows: 4, columns: 4, samples: Array(16).fill(40), groups: [{ group: 0x6000, rows: 2, columns: 2, origin: [0, 0], data: [0x01, 0x00] }], rgba: Array(16).fill(grey(128)), bits: "0", shutterState: "none" },
  // AC3. The chain bytes are 0, 64, 128, 255 and column 1 alone is hidden
  // at 255, so the drawn bytes are 255, 64, 128, 255.
  { name: "shutter-rect", rows: 1, columns: 4, signed: true, samples: [-160, -60, 40, 240], shutter: rectShutter, presentation: 0xffff, rgba: [grey(255), grey(64), grey(128), grey(255)], bits: "0", shutterState: "applied" },
  // AC4. Combined shapes show the least image. The one Shutter Shape
  // attribute names both values, C.7.6.11, and the rect edges and the
  // circle centre and radius follow. Hidden at 255: all of column 1, and
  // (4,2) and (4,4), whose squared distances are 5.
  { name: "shutter-combined", rows: 4, columns: 4, samples: Array(16).fill(40), shutter: [shortEl(0x18, 0x1600, "CS", text("RECTANGULAR\\CIRCULAR")), shortEl(0x18, 0x1602, "IS", text("2")), shortEl(0x18, 0x1604, "IS", text("4")), shortEl(0x18, 0x1606, "IS", text("1")), shortEl(0x18, 0x1608, "IS", text("4")), shortEl(0x18, 0x1610, "IS", text("2\\3")), shortEl(0x18, 0x1612, "IS", text("2"))], presentation: 0xffff, rgba: [grey(255), grey(128), grey(128), grey(128), grey(255), grey(128), grey(128), grey(128), grey(255), grey(128), grey(128), grey(128), grey(255), grey(255), grey(128), grey(255)], bits: "0", shutterState: "applied" },
  // AC5. The bitmap group 6000 is the shutter and is not also a graphic
  // plane, so the overlay count is the real plane's one bit at (2,2). The
  // shutter value 0 wins at (1,1) and the overlay draws 255 at (2,2).
  { name: "shutter-bitmap-plane", rows: 4, columns: 4, samples: Array(16).fill(40), groups: [{ group: 0x6000, rows: 4, columns: 4, origin: [1, 1], data: [0x01, 0x00] }, { group: 0x6002, rows: 4, columns: 4, origin: [1, 1], data: [0x20, 0x00] }], shutter: [shortEl(0x18, 0x1600, "CS", text("BITMAP")), shortEl(0x18, 0x1623, "US", u16(0x6000))], presentation: 0, rgba: [grey(0), grey(128), grey(128), grey(128), grey(128), grey(255), ...Array(10).fill(grey(128))], bits: "1", shutterState: "applied" },
  // AC7. A shutter with no presentation value neutralizes nothing, the
  // image draws unchanged, and the corner names the absent value.
  { name: "shutter-absent", rows: 4, columns: 4, samples: Array(16).fill(40), shutter: rectShutter, rgba: Array(16).fill(grey(128)), bits: "0", shutterState: "absent-value", notice: "The shutter presentation value is absent." },
  // AC9. Number of Frames in Overlay 2, no Image Frame Origin, each plane
  // 1 by 2, data 0x09 0x01. The planes' bits are contiguous: frame 0 sets
  // (1,1) at bit 0 and frame 1 sets (1,2) at bit 3, so frame 0 draws 255,
  // 128 and frame 1 draws 128, 255. A byte-padded offset would light frame
  // 1 at (1,1) from byte 1's bit 0. Four samples carry both frames' pixels,
  // two per frame at 16 bits, which the codec's frame index requires.
  { name: "overlay-multiframe", rows: 1, columns: 2, frames: 2, samples: [40, 40, 40, 40], groups: [{ group: 0x6000, rows: 1, columns: 2, origin: [1, 1], frames: 2, data: [0x09, 0x01] }], rgba: [grey(255), grey(128)], frame1: [grey(128), grey(255)], bits: "1", shutterState: "none" },
  // AC10. A top-level overlay with neither 60xx,0015 nor 60xx,0051 applies
  // to every frame, C.9.2.1.4, so both frames draw 255, 128. Four samples
  // carry both frames' pixels, two per frame at 16 bits.
  { name: "overlay-toplevel", rows: 1, columns: 2, frames: 2, samples: [40, 40, 40, 40], groups: [{ group: 0x6000, rows: 1, columns: 2, origin: [1, 1], data: [0x01, 0x00] }], rgba: [grey(255), grey(128)], frame1: [grey(255), grey(128)], bits: "1", shutterState: "none" },
  // AC11. A per-frame overlay group is refused by name, the frame draws
  // unmasked, and the corner names the token.
  { name: "per-frame-refusal", rows: 4, columns: 4, samples: Array(16).fill(40), perFrameOverlay: true, rgba: Array(16).fill(grey(128)), bits: "0", shutterState: "refused-frame-overlay-unsupported", notice: "The overlay and shutter could not be read: frame-overlay-unsupported." },
  // AC23's local route. MONOCHROME1 draws 255, 191, 127, 0 through its own
  // inversion, column 1 stays at the un-inverted mask byte 128, and with
  // the user's invert on the visible columns flip while column 1 stays 128.
  { name: "mono1-invert", rows: 1, columns: 4, signed: true, mono1: true, samples: [-160, -60, 40, 240], shutter: rectShutter, presentation: 0x8000, rgba: [grey(128), grey(191), grey(127), grey(0)], bits: "0", shutterState: "applied" },
];

export function makeOverlayFixtures(scratch) {
  return OVERLAY_CASES.map((spec, index) => {
    const directory = join(scratch, spec.name);
    mkdirSync(directory);
    const path = join(directory, `${spec.name}.dcm`);
    writeFileSync(path, overlayFile(spec, index + 1));
    const fixture = { ...spec, path, directory };
    // AC13's tile leg asserts every shown cell, and a folder with one file
    // leaves cell 1 empty, where any behaviour passes. The hit case ships a
    // second file, its own series and the same pixels, so the 2 by 1 layout
    // shows the same case in cell 1. The series numbers order the two
    // series deterministically, the hit case first.
    if (spec.name === "overlay-hit") {
      const tilePath = join(directory, "overlay-hit2.dcm");
      writeFileSync(tilePath, overlayFile({ ...spec, seriesNumber: 2 }, 40 + index));
      fixture.tile = { ...spec, name: "overlay-hit2", seriesNumber: 2 };
    }
    return fixture;
  });
}

function instrument(named) {
  window.__overlays = { requests: [], paints: [], serial: 0 };
  const fetchOriginal = window.fetch.bind(window);
  window.fetch = async function (input, init) {
    const path = new URL(typeof input === "string" ? input : input.url, location.href).pathname;
    if (path !== "/preview") return fetchOriginal(input, init);
    const headers = new Headers(init?.headers);
    const request = { sequence: window.__overlays.requests.length, generation: currentGeneration, id: headers.get("X-Ocelli-File"), frame: headers.get("X-Ocelli-Frame") || "0", overlays: headers.get("X-Ocelli-Overlays") || "1" };
    if (named) Object.assign(request, { method: init?.method, invert: headers.get("X-Ocelli-Invert") || "0" });
    window.__overlays.requests.push(request);
    const response = await fetchOriginal(input, init);
    request.status = response.status;
    if (named) Object.assign(request, {
      responseFrame: response.headers.get("X-Ocelli-Frame"), channels: response.headers.get("X-Ocelli-Channels"),
      responseInvert: response.headers.get("X-Ocelli-Invert"),
    });
    request.bits = response.headers.get("X-Ocelli-Overlay-Bits");
    request.shutter = response.headers.get("X-Ocelli-Shutter");
    const arrayBuffer = response.arrayBuffer.bind(response);
    response.arrayBuffer = async () => {
      const result = await arrayBuffer();
      request.bytes = Array.from(new Uint8Array(result));
      return result;
    };
    return response;
  };
  const put = CanvasRenderingContext2D.prototype.putImageData;
  CanvasRenderingContext2D.prototype.putImageData = function (...args) {
    const result = put.apply(this, args);
    if (this.canvas.matches(".cell canvas.view")) {
      window.__overlays.paints.push({ serial: ++window.__overlays.serial, cell: Number(this.canvas.closest(".cell").dataset.cell) });
    }
    return result;
  };
}

async function canvasPixels(page, cell = 0) {
  return page.locator(`.cell[data-cell="${cell}"] canvas.view`).evaluate((canvas) => ({ width: canvas.width, height: canvas.height, rgba: Array.from(canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data) }));
}

async function paintCheckpoint(page) { return page.evaluate(() => window.__overlays.serial); }

function lastAnsweredRequest(page, want) {
  return page.evaluate((need) => {
    const vp = viewports[need.cell];
    const image = currentImage(vp);
    if (!image || image.file.name !== need.name || String(image.frame) !== need.frame) return null;
    const id = filePosts.get(image.file);
    const answered = window.__overlays.requests.filter((request) => request.generation === currentGeneration && request.id === id && request.frame === need.frame && request.overlays === need.overlays && request.bytes);
    return answered.length ? answered[answered.length - 1] : null;
  }, want);
}

// The wait's terminal state is the drawn frame the plan promises, not a
// fresh request after the action. The page's grey cache keys on the file
// serial, frame, window, invert and overlays flag, so a step, a toggle or
// an invert that returns to a state whose grey the page already holds, the
// prefetch premise, paints from the cache and answers no new request, and
// a wait keyed on a sequence after the action's checkpoint can never be
// satisfied. The wait therefore needs the image on the wanted file and
// frame, the last answered request for that id and frame whatever its
// sequence, the page's own drawn marker for that frame, and a paint on the
// cell after the action's floor. The plan states no request count for the
// step, toggle and invert cases, so none is asserted.
async function waitOverlayPaint(page, spec, floor, { frame = 0, overlays = "1", cell = 0 } = {}) {
  const want = { name: `${spec.name}.dcm`, frame: String(frame), overlays, cell, floor };
  await page.waitForFunction((need) => {
    const vp = viewports[need.cell];
    const image = currentImage(vp);
    if (!image || image.file.name !== need.name || String(image.frame) !== need.frame) return false;
    const id = filePosts.get(image.file);
    const answered = window.__overlays.requests.some((request) => request.generation === currentGeneration && request.id === id && request.frame === need.frame && request.overlays === need.overlays && request.bytes);
    return (answered && vp.drawnKey === noteKey(image) && window.__overlays.paints.some((paint) => paint.cell === need.cell && paint.serial > need.floor)) || Boolean(vp.dom.fault && !vp.dom.fault.hidden);
  }, want);
  const response = await lastAnsweredRequest(page, want);
  assert(response, `${spec.name}: no successful consumed preview`);
  assert.equal(response.status, 200, `${spec.name}: preview status`);
  // AC13. A hidden reply builds no mask, so its own outcome names no
  // overlay and no shutter, and it is never the other state's reply.
  if (overlays === "0") {
    assert.equal(response.bits, "0", `${spec.name}: hidden X-Ocelli-Overlay-Bits`);
    assert.equal(response.shutter, "none", `${spec.name}: hidden X-Ocelli-Shutter`);
  } else {
    assert.equal(response.bits, spec.bits, `${spec.name}: X-Ocelli-Overlay-Bits`);
    assert.equal(response.shutter, spec.shutterState, `${spec.name}: X-Ocelli-Shutter`);
  }
  return response;
}

async function openFixture(page, spec) {
  const floor = await paintCheckpoint(page);
  await page.locator("#folder").setInputFiles(spec.directory);
  await waitOverlayPaint(page, spec, floor);
  await page.waitForFunction(() => activeViewport().scale > 0);
  return assertCanvas(page, spec, spec.rgba);
}

async function assertCanvas(page, spec, expected, cell = 0) {
  const canvas = await canvasPixels(page, cell);
  // The canvas reads back as flat bytes, four per pixel, the shape
  // colour.mjs compares. The cases write per-pixel quads, so the comparison
  // flattens them. The overlay-hit failure was this shape, the drawn bytes
  // themselves being AC1's own values.
  assert.deepEqual(canvas, { width: spec.columns, height: spec.rows, rgba: expected.flat() }, `${spec.name}: canvas bytes`);
  return canvas;
}

async function stepFrame(page, spec, floor, expected) {
  await page.keyboard.press("ArrowRight");
  await waitOverlayPaint(page, spec, floor, { frame: 1 });
  return assertCanvas(page, spec, expected);
}

async function toggleOverlays(page, spec, floor, overlays, expected) {
  await viewerAction(page.locator("#toggle-overlays"), "click");
  await waitOverlayPaint(page, spec, floor, { overlays });
  return assertCanvas(page, spec, expected);
}

async function readNamedMaskPaint(page, { overlays = "1", invert = "0" } = {}) {
  return page.evaluate(({ overlays, invert }) => {
    const vp = viewports[0], image = currentImage(vp);
    const canvas = vp.dom.cell.querySelector("canvas.view");
    const file = filePosts.get(image.file);
    const request = window.__overlays.requests.findLast(value => value.generation === currentGeneration &&
      value.id === file && value.frame === String(image.frame) && value.overlays === overlays &&
      value.invert === invert && value.bytes);
    const paint = window.__overlays.paints.findLast(value => value.cell === vp.cell);
    const ctx = canvas.getContext("2d");
    return {
      source: !vp.remoteDisplayed && vp.mprMode === null && image.file instanceof window.File ? "local" : "other",
      visible: canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }),
      settled: vp.paintedImage === image && vp.drawnKey === noteKey(image) && vp.paintedKey === cacheKey(image, vp),
      marker: document.getElementById("toggle-overlays").classList.contains("active"),
      viewport: vp.cell, generation: currentGeneration, file, filename: image.file.name, frame: image.frame,
      serial: paint?.serial, extent: [canvas.width, canvas.height], bits: vp.overlayBits, shutter: vp.shutterState,
      request: request ?? null, route: ctx ? "native-preview-canvas-2d" : "other",
      rgba: Array.from(ctx.getImageData(0, 0, canvas.width, canvas.height).data),
    };
  }, { overlays, invert });
}

export async function observeOverlays(url, chromium, fixtures, receipts = null) {
  const browser = await chromium.launch({ headless: true });
  let primary = null;
  try {
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    page.setDefaultTimeout(20000);
    await page.addInitScript(instrument, Boolean(receipts));
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await page.goto(url);
    const byName = (name) => fixtures.find((entry) => entry.name === name);

    // AC1, AC2, AC3, AC4 and AC5, the drawn bytes and the reply headers.
    for (const spec of fixtures) {
      await openFixture(page, spec);
      const corner = await page.locator(".cell.active .overlay.br").textContent();
      assert.equal(corner.includes("The shutter presentation value is absent."), Boolean(spec.notice && spec.notice.startsWith("The shutter")), `${spec.name}: absent-value notice`);
      assert.equal(corner.includes("could not be read"), Boolean(spec.notice && spec.notice.startsWith("The overlay")), `${spec.name}: refusal notice`);
      // AC11's row names the reason, so the corner assertion carries the
      // token the whole notice ends with, not only the lead words.
      if (spec.notice?.startsWith("The overlay")) {
        assert.ok(corner.includes(spec.notice), `${spec.name}: refusal notice names the reason`);
      }
    }

    // AC7. The absent value drew the image unchanged and named the
    // condition, asserted above through the corner text and the bytes.

    // AC9 and AC10. Stepping frames updates the mask, and the top-level
    // overlay draws on every frame. Each step needs its own object open:
    // the loop above leaves the last fixture active, and the page's
    // ArrowRight steps the open series only, wrapping at its last frame,
    // so a step without the drop lands on the wrong file and the wanted
    // frame request never appears.
    const multiframe = byName("overlay-multiframe");
    await openFixture(page, multiframe);
    const first = receipts && await readNamedMaskPaint(page);
    let floor = await paintCheckpoint(page);
    await stepFrame(page, multiframe, floor, multiframe.frame1);
    const second = receipts && await readNamedMaskPaint(page);
    const toplevel = byName("overlay-toplevel");
    await openFixture(page, toplevel);
    floor = await paintCheckpoint(page);
    await stepFrame(page, toplevel, floor, toplevel.frame1);

    // AC13. The toggle draws and undraws, and the cache key distinguishes
    // the two states, so the served reply always matches the request.
    const hit = byName("overlay-hit");
    await openFixture(page, hit);
    const marked = receipts && await readNamedMaskPaint(page);
    await receipts?.reach(page, "overlay");
    floor = await paintCheckpoint(page);
    await toggleOverlays(page, hit, floor, "0", Array(16).fill(grey(128)));
    const unmarked = receipts && await readNamedMaskPaint(page, { overlays: "0" });
    floor = await paintCheckpoint(page);
    await toggleOverlays(page, hit, floor, "1", hit.rgba);
    if (receipts) receipts.settle("overlay", { first, second, marked, unmarked, restored: await readNamedMaskPaint(page) });
    // Tile mode: the one page flag re-requests both shown viewports, and
    // the leg asserts both cells. Cell 1 shows the hit case's second file,
    // so a cell that ignored the page-wide toggle keeps the other state's
    // bytes and fails here.
    await viewerAction(page.locator("#layout"), "click");
    await page.locator('#layout-picker [data-columns="2"][data-rows="1"]').click();
    floor = await paintCheckpoint(page);
    await viewerAction(page.locator("#toggle-overlays"), "click");
    await waitOverlayPaint(page, hit, floor, { overlays: "0", cell: 0 });
    await waitOverlayPaint(page, hit.tile, floor, { overlays: "0", cell: 1 });
    await assertCanvas(page, hit, Array(16).fill(grey(128)), 0);
    await assertCanvas(page, hit.tile, Array(16).fill(grey(128)), 1);
    floor = await paintCheckpoint(page);
    await viewerAction(page.locator("#toggle-overlays"), "click");
    await waitOverlayPaint(page, hit, floor, { overlays: "1", cell: 0 });
    await waitOverlayPaint(page, hit.tile, floor, { overlays: "1", cell: 1 });
    await assertCanvas(page, hit, hit.rgba, 0);
    await assertCanvas(page, hit.tile, hit.tile.rgba, 1);
    await viewerAction(page.locator("#layout"), "click");
    await page.locator('#layout-picker [data-columns="1"][data-rows="1"]').click();

    // AC23's local route. The user's invert toggle flips the image bytes
    // and never the mask byte.
    const mono1 = byName("mono1-invert");
    await openFixture(page, mono1);
    const masked = receipts && await readNamedMaskPaint(page);
    floor = await paintCheckpoint(page);
    await viewerAction(page.locator("#invert"), "click");
    await waitOverlayPaint(page, mono1, floor);
    await assertCanvas(page, mono1, [grey(128), grey(64), grey(128), grey(255)]);
    const inverse = receipts && await readNamedMaskPaint(page, { invert: "1" });
    floor = await paintCheckpoint(page);
    await viewerAction(page.locator("#invert"), "click");
    await waitOverlayPaint(page, mono1, floor);
    await assertCanvas(page, mono1, mono1.rgba);
    if (receipts) {
      const beforeToggle = await readNamedMaskPaint(page);
      await receipts.reach(page, "shutter");
      floor = await paintCheckpoint(page);
      await toggleOverlays(page, mono1, floor, "0", [grey(255), grey(191), grey(127), grey(0)]);
      const unmasked = await readNamedMaskPaint(page, { overlays: "0" });
      floor = await paintCheckpoint(page);
      await toggleOverlays(page, mono1, floor, "1", mono1.rgba);
      receipts.settle("shutter", { masked, inverse, beforeToggle, unmasked, restored: await readNamedMaskPaint(page) });
    }

    assert.deepEqual(errors, [], "browser page errors");
    await receipts?.finish();
    return { chromium: browser.version(), fixtures: fixtures.length };
  } catch (error) { primary = error; throw error; }
  finally {
    await heldCleanup([() => browser.close()], primary === null ? null : { error: primary });
  }
}

async function main() {
  const scratch = mkdtempSync(join(tmpdir(), "ocelli-overlays-"));
  let server;
  try {
    const fixtures = makeOverlayFixtures(scratch);
    const { chromium } = await loadPlaywright();
    const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
    const pinned = process.env.OCELLI_MASK_RECEIPT_BINARY;
    if (runId) assert(pinned && process.argv.length === 2, "mask receipt needs its pinned binary and ordinary selector");
    const binary = runId ? pinned : await ensureViewerBinary("release", true);
    server = await startViewer(binary);
    let receipts = null;
    if (runId) {
      const { createMaskObserver } = await import("./mask-case-receipts.mjs");
      const { observeImagesControl } = await import("./rendered-workflows.mjs");
      const assets = JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
      receipts = await createMaskObserver({ runId, binary, viewerUrl: server.url, assets, observeControl: observeImagesControl });
    }
    const seen = await observeOverlays(server.url, chromium, fixtures, receipts);
    console.log(JSON.stringify(seen));
  } finally {
    if (server) await stopByPid(server.pid);
    rmSync(scratch, { recursive: true, force: true });
  }
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main().catch((error) => { console.error(error.stack || error.message); process.exitCode = 1; });
