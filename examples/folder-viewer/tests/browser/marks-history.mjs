// F-284 slice B's browser half in headless Chromium, against the synthetic
// study, 128 columns by 96 rows, Pixel Spacing "0.7\0.5" row then column,
// PS3.3 10.7.1.3 through C.7.6.2. The synthetic is anisotropic, so every
// sculptor push here runs on a non-square aspect, AC2's aspect case.
//
//   eraser    AC1. A length and a rectangle: a press 8 client px from the
//             rectangle's edge, off its six screen pixel hit stroke and
//             inside the 10 px radius, erases it through the off-mark route
//             in onPointerDown, and one Ctrl+Z restores it exactly. A
//             second click within 10 px of both the length and a second
//             rectangle removes both in one undo step, and one Ctrl+Z
//             restores both. A probe on the next image is not erased, a
//             click near nothing commits no entry, and a press on the
//             rectangle's own hit stroke erases through bindShape.
//   sculptor  AC2. A freeform loop pushed from just inside its edge grows
//             outward there, the other marks keep their labels with no new
//             /measure request, and one Ctrl+Z restores the drawn contour.
//             A spline push moves the control points on the non-square
//             aspect with one request. A contour pushed clockwise, one
//             pushed counter-clockwise and one pushed after Flip H all
//             come back with their drawn first point first, neither
//             flipped by the clockwise normalisation. A press with no
//             freehand or spline mark within the cursor radius commits no
//             entry.
//   undo      AC3 and AC7. Draw a length, draw a rectangle, move the
//             length's handle, erase the rectangle: Ctrl+Z twice restores
//             the rectangle and the unmoved handle, Ctrl+Shift+Z once
//             re-applies the handle move. The buttons mirror the stacks
//             and do nothing while a draft or a live drag is open.
//             Opening the synthetic again leaves Ctrl+Z doing nothing and
//             both buttons disabled, the folder open reset.
//   cap       AC4. 51 probe clicks hold exactly 50 entries, the oldest
//             dropped, and undo from the top walks the newest 50, back to
//             the first probe.
//   kinds     AC5. An angle, a Catmull-Rom spline, a Cardinal spline with
//             the scale input at 0.7, a livewire, a rectangle drawn from
//             its lower right corner, a length, a bidirectional, a height,
//             a probe and a text mark: undo over the kinds' entries and
//             redo them back, and every kind comes back with its drawn
//             points exactly, its colour, size, text, spline type token
//             and anchors. The livewire compares by its anchors, because
//             its searched path is the reply's, which the record never
//             carries. The ETDRS grid is absent here because the synthetic
//             is anisotropic and the grid refuses it, the same fixture
//             limit F-263 phase 1 recorded, and the builder round trips it
//             in the unit suite beside the store's own tests. The store's
//             cap, sharing, freeze and the AC6 bound are unit evidence,
//             packages/core/src/annotation-state.test.ts.
//   absent    AC8. With /lib/ocelli-core/index.js and /mark-documents.mjs
//             refused, the drawn length still draws and measures, and
//             Ctrl+Z, both buttons, an eraser click and a sculptor press
//             each report their named unavailable sentence and change
//             nothing.
//   remote    SH1. With the remote frame shown, the eraser and the
//             sculptor buttons and the undo and redo controls refuse by
//             name on #remote-state, and the local marks are unchanged.
//   image     SH2. The drawn grey bytes are identical before and after
//             the erase and push rows, and
//             grep -c "requestAdapter" page.html stays 0.
//
// Every expected geometry value in the assertions is read from the store
// and the notes before the change under test, never derived from the
// page's own output, and the client distances come from the viewport's own
// image-to-client factors read once. The suite starts the viewer with
// OCELLI_PORT=0, reads the URL it prints and stops it by its PID, through
// tools/bench's pinned Playwright, like the other suites.

import { fileURLToPath } from "node:url";

import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Buffer } from "node:buffer";
import { createServer } from "node:net";

import { ensureViewerBinary, longEl, shortEl, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { startSyntheticDicomweb } from "./dicomweb.mjs";

export const SYNTHETIC_STATUS = "Synthetic study, not a patient. 1 series.";

const UNDO_MISSING = "Undo needs the library build. Run npm run build in the repository, then start the viewer again.";
const REDO_MISSING = "Redo needs the library build. Run npm run build in the repository, then start the viewer again.";
const ERASER_MISSING = "The eraser needs the library build. Run npm run build in the repository, then start the viewer again.";
const SCULPT_MISSING = "The sculptor needs the library build. Run npm run build in the repository, then start the viewer again.";
const REMOTE_SHOWN = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";
const REMOTE_UNDO = "Undo is unavailable on the remote frame.";
const REMOTE_REDO = "Redo is unavailable on the remote frame.";
const REMOTE_STUDY = "2.25.202001";
const REMOTE_SERIES = "2.25.202002";
const REMOTE_INSTANCE = "2.25.202003";

function text(value, nul = false) {
  return Buffer.from(value.length % 2 ? value + (nul ? "\0" : " ") : value, "ascii");
}
function u16(value) { const out = Buffer.alloc(2); out.writeUInt16LE(value); return out; }

/** One grey 64 by 64 OT instance, wholly synthetic, for the remote row. */
function remoteImage(uid) {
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
    pixels.writeUInt16LE(128, (y * 64 + x) * 2);
  }
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", groupLength), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uid, true)),
    shortEl(8, 0x60, "CS", text("OT")),
    shortEl(0x20, 0xd, "UI", text(REMOTE_STUDY, true)), shortEl(0x20, 0xe, "UI", text(REMOTE_SERIES, true)),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text("MONOCHROME2")),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(64)),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1050, "DS", text("127.5")), shortEl(0x28, 0x1051, "DS", text("255")),
    shortEl(0x28, 0x1056, "CS", text("LINEAR_EXACT")), longEl(0x7fe0, 0x10, "OW", pixels)
  ]);
}

function freePort() {
  return new Promise((resolve, reject) => {
    const probe = createServer();
    probe.once("error", reject);
    probe.listen(0, "127.0.0.1", () => {
      const address = probe.address();
      const port = typeof address === "object" && address !== null ? address.port : 0;
      probe.close(() => resolve(port));
    });
  });
}

async function client(page, x, y) {
  return page.evaluate(([px, py]) => {
    const at = imageToClient(activeViewport(), { x: px, y: py });
    return [at.x, at.y];
  }, [x, y]);
}

/** The image-space extent of one client px on each axis, read once. */
async function factors(page) {
  return page.evaluate(() => {
    const vp = activeViewport();
    return { x: vp.scale * vp.aspectX, y: vp.scale * vp.aspectY };
  });
}

async function drag(page, from, to) {
  const [x0, y0] = await client(page, from[0], from[1]);
  const [x1, y1] = await client(page, to[0], to[1]);
  await page.mouse.move(x0, y0);
  await page.mouse.down();
  await page.mouse.move((x0 + x1) / 2, (y0 + y1) / 2, { steps: 6 });
  await page.mouse.move(x1, y1, { steps: 6 });
  await page.mouse.up();
}

async function click(page, at) {
  const [x, y] = await client(page, at[0], at[1]);
  await page.mouse.click(x, y);
}

/** A press, a short two-step move and a release, the sculptor's drag. */
async function nudge(page, at, by) {
  const [x0, y0] = await client(page, at[0], at[1]);
  const [x1, y1] = await client(page, at[0] + by[0], at[1] + by[1]);
  await page.mouse.move(x0, y0);
  await page.mouse.down();
  await page.mouse.move(x1, y1, { steps: 2 });
  await page.mouse.up();
}

/** The drawn ring's image-space area, the test's own shoelace over the stored points. */
async function shoelace(page, points) {
  return page.evaluate((ring) => {
    let twice = 0;
    for (let index = 0; index < ring.length; index += 1) {
      const a = ring[index], b = ring[(index + 1) % ring.length];
      twice += a.x * b.y - b.x * a.y;
    }
    return Math.abs(twice) / 2;
  }, points);
}

async function settled(page) {
  await page.waitForFunction(() => {
    for (const [, list] of notes) for (const note of list) if (note.pending) return false;
    return true;
  });
}

async function notesCount(page) {
  return page.evaluate(() => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count;
  });
}

async function depth(page) {
  return page.evaluate(() => annState.undo.length);
}

/** Every note's drawn state, the snapshot the kind round trip compares. */
async function snapshot(page) {
  return page.evaluate(() => {
    const found = [];
    for (const [, list] of notes) {
      for (const note of list) {
        found.push({
          type: note.type,
          points: note.points.map((point) => ({ x: point.x, y: point.y })),
          color: note.color || null,
          size: note.size || null,
          text: note.text || null,
          splineType: note.splineType || null,
          anchors: note.anchors ? note.anchors.map((point) => ({ x: point.x, y: point.y })) : null
        });
      }
    }
    return found;
  });
}

async function notesOf(page, type) {
  return page.evaluate((kind) => {
    const found = [];
    for (const [, list] of notes) for (const note of list) if (note.type === kind) found.push(note);
    return found.map((note) => ({
      id: note.id,
      points: note.points.map((point) => ({ x: point.x, y: point.y })),
      text: note.text || "",
      revision: note.revision || 0
    }));
  }, type);
}

async function undoKey(page) {
  const chord = process.platform === "darwin" ? "Meta" : "Control";
  await page.keyboard.press(chord + "+z");
}

async function redoKey(page) {
  const chord = process.platform === "darwin" ? "Meta" : "Control";
  await page.keyboard.press(chord + "+Shift+z");
}

async function openSynthetic(page) {
  await page.locator("#source-synthetic").click();
  await page.waitForFunction(
    (want) => (document.getElementById("status").textContent || "").startsWith(want),
    SYNTHETIC_STATUS,
  );
  await page.waitForFunction(() => {
    const vp = activeViewport();
    return Boolean(vp && vp.imageWidth && vp.scale);
  });
}

async function trackMeasure(page) {
  await page.evaluate(() => { window.__measurePosts = 0; });
  page.on("request", (request) => {
    if (request.url().includes("/measure")) {
      page.evaluate(() => { window.__measurePosts += 1; }).catch(() => {});
    }
  });
}

async function measurePosts(page) {
  return page.evaluate(() => window.__measurePosts || 0);
}

async function canvasBytes(page) {
  // Test-only canvas observation, the remote suite's pattern: the drawn
  // grey bytes read through a 2d copy at fixed interior points.
  return page.evaluate(() => {
    const canvas = document.querySelector('.cell[data-cell="0"] canvas.view');
    const copy = document.createElement("canvas");
    copy.width = canvas.width; copy.height = canvas.height;
    const ctx = copy.getContext("2d");
    ctx.drawImage(canvas, 0, 0);
    const samples = [];
    for (const [fx, fy] of [[0.3, 0.3], [0.6, 0.3], [0.3, 0.6], [0.6, 0.6], [0.5, 0.5]]) {
      samples.push(Array.from(ctx.getImageData(Math.floor(canvas.width * fx), Math.floor(canvas.height * fy), 1, 1).data));
    }
    return JSON.stringify({ size: [canvas.width, canvas.height], samples });
  });
}

// AC1. The eraser.
export async function observeEraser(page, seen) {
  const f = await factors(page);
  await page.locator("#tool-length").click();
  await drag(page, [20, 20], [40, 20]);
  await settled(page);
  await page.locator("#tool-rect").click();
  await drag(page, [60, 60], [70, 70]);
  await settled(page);
  const afterDraws = {
    notes: await notesCount(page),
    undo: await depth(page),
    rects: await notesOf(page, "rect")
  };
  // The press 8 client px left of the rectangle's left edge: 8 client px
  // is 8 / f.x image px, past the six screen pixel band, 6 client px, and
  // inside the 10 px radius, so it routes through onPointerDown, not
  // through bindShape, AC1's fourth case.
  const edge = 60 - 8 / f.x;
  await page.locator("#tool-eraser").click();
  await click(page, [edge, 65]);
  await page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, afterDraws.notes - 1);
  const afterErase = { notes: await notesCount(page), undo: await depth(page), rects: await notesOf(page, "rect") };
  if (afterErase.notes !== afterDraws.notes - 1) throw new Error("the off-band press took " + (afterDraws.notes - afterErase.notes) + " marks");
  if (afterErase.rects.length !== afterDraws.rects.length - 1) throw new Error("the rectangle did not go alone");
  if (afterErase.undo !== afterDraws.undo + 1) throw new Error("the erase was not one history entry: " + afterErase.undo + " after " + afterDraws.undo);
  seen.push("off-band erase " + afterErase.notes + " marks, depth " + afterErase.undo);
  await undoKey(page);
  await page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, afterDraws.notes);
  const restored = await notesOf(page, "rect");
  const drawnRect = afterDraws.rects[afterDraws.rects.length - 1];
  if (JSON.stringify(restored[0].points) !== JSON.stringify(drawnRect.points)) {
    throw new Error("the undo did not restore the drawn rectangle exactly");
  }
  // AC1's second case: one click within 10 px of both the length and a
  // second rectangle removes both, and one Ctrl+Z restores both. The click
  // sits 7.4 client px under the length's line y = 20, read off the
  // viewport's own y factor, and 2 * f.y - 7.4 = 7.4 client px under the
  // rectangle's bottom edge y = 18. Both inside the 10 px radius and both
  // off the six pixel hit stroke.
  await page.locator("#tool-rect").click();
  await drag(page, [30, 15], [35, 18]);
  await settled(page);
  const beforePair = { notes: await notesCount(page), undo: await depth(page) };
  await page.locator("#tool-eraser").click();
  await click(page, [32, 20 - 7.4 / f.y]);
  await page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, beforePair.notes - 2);
  const afterPair = { notes: await notesCount(page), undo: await depth(page) };
  if (afterPair.notes !== beforePair.notes - 2) throw new Error("the paired click took " + (beforePair.notes - afterPair.notes) + " marks");
  if (afterPair.undo !== beforePair.undo + 1) throw new Error("the paired erase was not one entry: " + afterPair.undo + " after " + beforePair.undo);
  await undoKey(page);
  await page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, beforePair.notes);
  // AC1's third case: a probe on the next image is not erased, and a
  // click near nothing commits no entry.
  await page.locator("#tool-probe").click();
  await page.keyboard.press("ArrowDown");
  await page.waitForFunction(() => activeViewport().viewIndex === 1);
  await click(page, [20, 70]);
  await settled(page);
  const otherCount = await notesCount(page);
  const afterProbe = await depth(page);
  await page.keyboard.press("ArrowUp");
  await page.waitForFunction(() => activeViewport().viewIndex === 0);
  await page.locator("#tool-eraser").click();
  await click(page, [20, 70]);
  await page.waitForTimeout(200);
  const pairUndo = await depth(page);
  await page.keyboard.press("ArrowDown");
  await page.waitForFunction(() => activeViewport().viewIndex === 1);
  const otherAfter = await notesCount(page);
  if (otherAfter !== otherCount) throw new Error("the other image's mark was erased: " + otherAfter + " after " + otherCount);
  if ((await notesCount(page)) !== otherCount) throw new Error("the near-nothing click changed the marks");
  if (pairUndo !== afterProbe) throw new Error("the near-nothing click committed an entry: " + pairUndo + " after " + afterProbe);
  await page.keyboard.press("ArrowUp");
  await page.waitForFunction(() => activeViewport().viewIndex === 0);
  // AC1's band case: a press on the rectangle's own hit stroke erases
  // through bindShape. The probe on the other image rides the total, so
  // the expected count is the pre-pair count with the probe still on it.
  await page.locator("#tool-eraser").click();
  await click(page, [60.4, 65]);
  await page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, beforePair.notes);
  if ((await depth(page)) !== afterProbe + 1) throw new Error("the band press was not one entry");
  await undoKey(page);
  await page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, beforePair.notes + 1);
}

// AC2. The sculptor.
export async function observeSculptor(page, seen) {
  await trackMeasure(page);
  await page.locator("#tool-contour").click();
  // A closed loop drawn clockwise: down, three corners, back to the start.
  const [ax, ay] = await client(page, 25, 60);
  await page.mouse.move(ax, ay);
  await page.mouse.down();
  for (const at of [[35, 60], [35, 70], [25, 70], [25, 60]]) {
    const [x, y] = await client(page, at[0], at[1]);
    await page.mouse.move(x, y, { steps: 4 });
  }
  await page.mouse.up();
  await settled(page);
  const contourBefore = (await notesOf(page, "contour"))[0];
  if (!contourBefore) throw new Error("the freeform did not draw");
  const minBefore = Math.min(...contourBefore.points.map((point) => point.y));
  const lengthsBefore = await notesOf(page, "length");
  const rectsBefore = await notesOf(page, "rect");
  const postsBefore = await measurePosts(page);
  // The press one image px inside the loop's top edge, on the mark's hit
  // band: the press is internal, the boundary is pushed outward there and
  // the region grows, AC2's internal case. The press sits at (30.6, 61),
  // off the sampled vertex (30, 60), so the cursor circle, whose radius is
  // the distance to that vertex, crosses the top edge instead of only
  // touching it.
  await page.locator("#tool-sculpt").click();
  // The nudge carries the cursor toward the edge, so the fixed press
  // radius keeps crossing the contour through the drag.
  await nudge(page, [30.6, 61], [0.4, -0.4]);
  await settled(page);
  const contourAfter = (await notesOf(page, "contour"))[0];
  if (!contourAfter) throw new Error("the freeform vanished");
  if (JSON.stringify(contourAfter.points) === JSON.stringify(contourBefore.points)) {
    throw new Error("the internal push moved nothing");
  }
  const minAfter = Math.min(...contourAfter.points.map((point) => point.y));
  if (!(minAfter < minBefore - 0.03)) {
    throw new Error("the internal push did not grow the region outward: min y " + minAfter + " after " + minBefore);
  }
  // The rebuilt note carries a fresh revision from the page-wide counter,
  // and the remeasure request count is asserted below: the area text can
  // round to the same words for a small push, so the revision is the
  // observable here.
  if (!(contourAfter.revision > contourBefore.revision)) {
    throw new Error("the pushed contour was not remeasured: revision " + contourAfter.revision + " after " + contourBefore.revision);
  }
  const postsAfter = await measurePosts(page);
  if (postsAfter - postsBefore !== 1) throw new Error("the push sent " + (postsAfter - postsBefore) + " /measure requests, not one");
  const lengthsAfter = await notesOf(page, "length");
  if (JSON.stringify(lengthsAfter) !== JSON.stringify(lengthsBefore)) throw new Error("the length was re-measured by the push");
  const rectsNow = await notesOf(page, "rect");
  if (JSON.stringify(rectsNow.map((one) => one.revision)) !== JSON.stringify(rectsBefore.map((one) => one.revision))) {
    throw new Error("a rectangle was re-measured by the push");
  }
  const undoAfterPush = await depth(page);
  await undoKey(page);
  await settled(page);
  const contourUndone = (await notesOf(page, "contour"))[0];
  if (JSON.stringify(contourUndone.points) !== JSON.stringify(contourBefore.points)) {
    throw new Error("the undo did not restore the drawn contour");
  }
  if ((await depth(page)) !== undoAfterPush - 1) throw new Error("the push was not one entry");
  seen.push("sculptor internal push, boundary out from y " + minBefore + " to " + minAfter);
  // The spline push moves the control points on the non-square aspect,
  // AC2's spline case, and the other marks keep with one new request.
  await page.locator("#tool-spline").click();
  for (const at of [[50, 30], [60, 30], [60, 40], [50, 40]]) await click(page, at);
  await page.keyboard.press("Enter");
  await settled(page);
  const splineBefore = (await notesOf(page, "spline"))[0];
  const contourKeep = (await notesOf(page, "contour"))[0];
  const postsBeforeSpline = await measurePosts(page);
  await page.locator("#tool-sculpt").click();
  // The press two image px under the control point (60, 30), inside the
  // cursor circle whose radius is the distance to that point, and the
  // nudge carries the cursor toward it, so the fixed press radius
  // engulfs the control point and the walk sees the crossing, the
  // reference's per-vertex rule.
  await nudge(page, [60, 32], [0, -0.5]);
  await settled(page);
  const splineAfter = (await notesOf(page, "spline"))[0];
  if (JSON.stringify(splineAfter.points) === JSON.stringify(splineBefore.points)) {
    throw new Error("the spline push moved no control point");
  }
  const postsAfterSpline = await measurePosts(page);
  if (postsAfterSpline - postsBeforeSpline !== 1) throw new Error("the spline push sent " + (postsAfterSpline - postsBeforeSpline) + " /measure requests");
  const contourKeepAfter = (await notesOf(page, "contour"))[0];
  if (JSON.stringify(contourKeepAfter.points) !== JSON.stringify(contourKeep.points)) throw new Error("the spline push moved the freeform");
  await undoKey(page);
  await settled(page);
  const splineUndone = (await notesOf(page, "spline"))[0];
  if (JSON.stringify(splineUndone.points) !== JSON.stringify(splineBefore.points)) {
    throw new Error("the undo did not restore the drawn spline");
  }
  // Both orientations come back as drawn, and the push after Flip H too:
  // the press sits outside the loop, so the push is external and bites
  // area out of the region, and the drawn first point survives as a kept
  // corner. Without the clockwise normalisation the walk on a reversed
  // ring takes the cursor circle's far side and the region would grow
  // instead, the failure slice A's reversed-ring fixture pins in the unit
  // suite.
  const loops = [
    { name: "clockwise", down: [70, 60], loop: [[80, 60], [80, 70], [70, 70], [70, 60]], flip: false, vertexIndex: 1 },
    { name: "counter-clockwise", down: [80, 60], loop: [[70, 60], [70, 70], [80, 70], [80, 60]], flip: false, vertexIndex: 2 },
    { name: "after Flip H", down: [70, 60], loop: [[80, 60], [80, 70], [70, 70], [70, 60]], flip: true, vertexIndex: 1 }
  ];
  for (const path of loops) {
    if (path.flip) await page.locator("#flip-h").click();
    await page.locator("#tool-contour").click();
    const [sx, sy] = await client(page, path.down[0], path.down[1]);
    await page.mouse.move(sx, sy);
    await page.mouse.down();
    for (const at of path.loop) {
      const [x, y] = await client(page, at[0], at[1]);
      await page.mouse.move(x, y, { steps: 4 });
    }
    await page.mouse.up();
    await settled(page);
    const drawn = (await notesOf(page, "contour")).at(-1);
    const drawnArea = await shoelace(page, drawn.points);
    await page.locator("#tool-sculpt").click();
    // The press off a drawn vertex away from the ring's first point, so
    // the push engulfs the pressed vertex and not the first one, outside
    // the loop above its top edge, inside the cursor circle whose radius
    // is the distance to that vertex.
    const vertex = drawn.points[path.vertexIndex] || drawn.points[0];
    // The nudge carries the cursor toward the vertex, so the fixed press
    // radius, the distance to that vertex at the press, engulfs it and the
    // walk sees the crossing.
    await nudge(page, [vertex.x + 0.6, vertex.y - 1.3], [0, 0.4]);
    await settled(page);
    const pushed = (await notesOf(page, "contour")).at(-1);
    if (JSON.stringify(pushed.points) === JSON.stringify(drawn.points)) {
      throw new Error("the " + path.name + " push moved nothing");
    }
    const pushedArea = await shoelace(page, pushed.points);
    if (!(pushedArea < drawnArea)) {
      throw new Error("the " + path.name + " push grew the region: area " + pushedArea + " after " + drawnArea);
    }
    const first = drawn.points[0];
    const kept = pushed.points.find((point) => Math.abs(point.x - first.x) <= 1e-6 && Math.abs(point.y - first.y) <= 1e-6);
    if (!kept) throw new Error("the " + path.name + " ring lost its drawn first point");
    await undoKey(page);
    await settled(page);
    if (path.flip) await page.locator("#flip-h").click();
  }
  seen.push("sculptor orientations came back as drawn");
  // A press with no freehand or spline mark within the cursor radius does
  // nothing and commits no entry.
  const quietUndo = await depth(page);
  const quietNotes = await notesCount(page);
  await click(page, [110, 20]);
  await page.waitForTimeout(200);
  if ((await depth(page)) !== quietUndo) throw new Error("the empty press committed an entry");
  if ((await notesCount(page)) !== quietNotes) throw new Error("the empty press changed the marks");
}

// AC3 and AC7. The undo and redo walk, the guards, and the buttons.
export async function observeUndoRedo(page, seen) {
  const enabled = await page.evaluate(() => ({
    undo: !document.getElementById("undo-button").disabled,
    redo: !document.getElementById("redo-button").disabled
  }));
  if (!enabled.undo) throw new Error("the undo button sat disabled on a non-empty stack");
  // A draft blocks undo: the spline draft is open after its first click.
  const before = { undo: await depth(page), notes: await notesCount(page) };
  await page.locator("#tool-spline").click();
  await click(page, [90, 30]);
  await page.locator("#undo-button").click();
  await page.waitForTimeout(150);
  if ((await depth(page)) !== before.undo) throw new Error("undo ran while a draft was open");
  await page.keyboard.press("Escape");
  // A live drag blocks the key: hold a pan press, press the chord, release.
  await page.locator("#tool-pan").click();
  const [px, py] = await client(page, 90, 80);
  await page.mouse.move(px, py);
  await page.mouse.down();
  await page.mouse.move(px + 30, py, { steps: 3 });
  await undoKey(page);
  await page.mouse.up();
  await page.waitForTimeout(150);
  if ((await depth(page)) !== before.undo) throw new Error("undo ran during a live drag");
  // AC3's walk: draw a length, draw a rectangle, move the length's
  // handle, erase the rectangle.
  await page.locator("#tool-length").click();
  await drag(page, [15, 30], [15, 45]);
  await settled(page);
  await page.locator("#tool-rect").click();
  await drag(page, [100, 60], [110, 70]);
  await settled(page);
  const lengthDrawn = (await notesOf(page, "length")).find((note) => Math.abs(note.points[0].x - 15) < 1);
  const rectDrawn = (await notesOf(page, "rect")).at(-1);
  // Select the length by clicking its band, then drag its end handle.
  await click(page, [15, 37]);
  const [hx, hy] = await client(page, 15, 45);
  await page.mouse.move(hx, hy);
  await page.mouse.down();
  const [tx, ty] = await client(page, 20, 45);
  await page.mouse.move(tx, ty, { steps: 5 });
  await page.mouse.up();
  await settled(page);
  const lengthMoved = (await notesOf(page, "length")).find((note) => Math.abs(note.points[0].x - 15) < 1);
  if (JSON.stringify(lengthMoved.points) === JSON.stringify(lengthDrawn.points)) throw new Error("the handle did not move");
  await page.locator("#tool-eraser").click();
  // The press 1.5 image px right of the rectangle's right edge, 7.9 client
  // px, inside the 10 px radius and off the six pixel hit stroke.
  await click(page, [111.5, 65]);
  await page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, before.notes + 1);
  const afterErase = await depth(page);
  await undoKey(page);
  await settled(page);
  const rectBack = (await notesOf(page, "rect")).at(-1);
  if (JSON.stringify(rectBack.points) !== JSON.stringify(rectDrawn.points)) throw new Error("the first undo did not restore the rectangle");
  await undoKey(page);
  await settled(page);
  const lengthBack = (await notesOf(page, "length")).find((note) => Math.abs(note.points[0].x - 15) < 1);
  if (JSON.stringify(lengthBack.points) !== JSON.stringify(lengthDrawn.points)) throw new Error("the second undo did not restore the unmoved handle");
  if ((await depth(page)) !== afterErase - 2) throw new Error("the two undos did not walk two entries");
  await redoKey(page);
  await settled(page);
  const lengthReapplied = (await notesOf(page, "length")).find((note) => Math.abs(note.points[0].x - 15) < 1);
  if (JSON.stringify(lengthReapplied.points) !== JSON.stringify(lengthMoved.points)) throw new Error("the redo did not re-apply the handle move");
  const stack = await page.evaluate(() => ({ undo: annState.undo.length, redo: annState.redo.length }));
  if (stack.redo !== 1) throw new Error("the redo stack held " + stack.redo + ", not 1");
  if (await page.evaluate(() => document.getElementById("redo-button").disabled)) throw new Error("the redo button sat disabled on a non-empty stack");
  seen.push("undo walk restored " + JSON.stringify(rectDrawn.points));
  // Opening the synthetic again resets the store: Ctrl+Z does nothing and
  // both buttons sit disabled on the empty stack.
  await openSynthetic(page);
  const fresh = await page.evaluate(() => ({
    undo: annState.undo.length,
    notes: (() => { let count = 0; for (const [, list] of notes) count += list.length; return count; })()
  }));
  if (fresh.undo !== 0) throw new Error("the folder open kept history: " + fresh.undo);
  if (fresh.notes !== 0) throw new Error("the folder open kept marks: " + fresh.notes);
  const disabled = await page.evaluate(() => ({
    undo: document.getElementById("undo-button").disabled,
    redo: document.getElementById("redo-button").disabled
  }));
  if (!disabled.undo) throw new Error("the undo button sat enabled on an empty stack");
  if (!disabled.redo) throw new Error("the redo button sat enabled on an empty stack");
  const depthBefore = await depth(page);
  await undoKey(page);
  if ((await depth(page)) !== depthBefore) throw new Error("Ctrl+Z did something on the fresh store");
}

// AC4. The history cap.
export async function observeCap(page, seen) {
  await page.locator("#tool-probe").click();
  for (let index = 0; index < 51; index += 1) {
    await click(page, [6 + (index % 17) * 2, 2 + Math.floor(index / 17) * 3]);
  }
  await page.waitForFunction(() => annState.undo.length === 50);
  const capped = await depth(page);
  if (capped !== 50) throw new Error("51 changes held " + capped + " entries");
  for (let index = 0; index < 50; index += 1) {
    await undoKey(page);
  }
  await page.waitForFunction(() => annState.undo.length === 0);
  const left = await notesCount(page);
  // The oldest entry, the state after the first click's predecessors, was
  // dropped, so the walk stops at the first probe.
  if (left !== 1) throw new Error("the capped walk left " + left + " marks, not the first probe");
  seen.push("cap held 50 of 51");
  for (let index = 0; index < 50; index += 1) {
    await redoKey(page);
  }
  await page.waitForFunction(() => annState.redo.length === 0);
  // Drain the stack again, so the kinds row starts from a shallow history
  // and its own entries are the depth the row reads.
  for (let index = 0; index < 50; index += 1) {
    await undoKey(page);
  }
  await page.waitForFunction(() => annState.undo.length === 0);
}

// AC5. The undo record round-trips every page kind this fixture can draw.
export async function observeKinds(page, seen) {
  const depthBefore = await depth(page);
  const countAtStart = await notesCount(page);
  await page.locator("#tool-angle").click();
  await drag(page, [70, 30], [80, 30]);
  await click(page, [80, 40]);
  await settled(page);
  await page.locator("#tool-spline").click();
  for (const at of [[30, 50], [40, 50], [40, 60], [30, 60]]) await click(page, at);
  await page.keyboard.press("Enter");
  await settled(page);
  await page.evaluate(() => {
    document.getElementById("spline-type").value = "cardinal";
    document.getElementById("spline-scale").value = "0.7";
  });
  for (const at of [[45, 50], [55, 50], [55, 60], [45, 60]]) await click(page, at);
  await page.keyboard.press("Enter");
  await settled(page);
  await page.evaluate(() => { document.getElementById("spline-type").value = "catmullrom"; });
  await page.locator("#tool-livewire").click();
  await click(page, [60, 75]);
  await click(page, [70, 80]);
  await page.keyboard.press("Enter");
  await settled(page);
  await page.locator("#tool-rect").click();
  await drag(page, [80, 20], [90, 12]);
  await settled(page);
  await page.locator("#tool-length").click();
  await drag(page, [90, 30], [100, 30]);
  await settled(page);
  await page.locator("#tool-bidirectional").click();
  await drag(page, [20, 80], [40, 80]);
  await settled(page);
  await page.locator("#tool-height").click();
  await drag(page, [45, 75], [45, 82]);
  await settled(page);
  await page.locator("#tool-text").click();
  await click(page, [15, 88]);
  await page.keyboard.type("liver");
  await page.keyboard.press("Enter");
  await settled(page);
  const drawn = await snapshot(page);
  // The cap row's probes ride the store, so the kinds check reads only the
  // marks this row drew.
  const kinds = drawn.map((note) => note.type).filter((type) => type !== "probe").sort();
  const want = ["angle", "bidirectional", "height", "length", "livewire", "rect", "spline", "spline", "text"].sort();
  if (JSON.stringify(kinds) !== JSON.stringify(want)) throw new Error("the kinds drew " + JSON.stringify(kinds));
  const cardinal = drawn.find((note) => note.type === "spline" && note.splineType === "cardinal:0.7");
  if (!cardinal) throw new Error("the Cardinal 0.7 spline did not draw");
  // The kinds row's own entries: the depth this row grew, not the whole
  // stack the cap row's drain left.
  const entries = (await depth(page)) - depthBefore;
  // Undo over the kinds' entries. The store still holds the cap row's
  // probe, so the walk ends at that baseline, not at an empty store.
  const baseline = countAtStart;
  for (let index = 0; index < entries; index += 1) await undoKey(page);
  try {
    await page.waitForFunction((want) => {
      let count = 0;
      for (const [, list] of notes) count += list.length;
      return count === want;
    }, baseline);
  } catch {
    const dump = await page.evaluate(() => {
      let count = 0;
      const types = {};
      for (const [, list] of notes) for (const note of list) { count += 1; types[note.type] = (types[note.type] || 0) + 1; }
      return { count, types, undo: annState.undo.length, redo: annState.redo.length };
    });
    throw new Error("the kinds walk stalled at " + JSON.stringify(dump) + ", wanted " + baseline + " over " + entries + " entries");
  }
  if ((await depth(page)) !== depthBefore) throw new Error("the walk over the kinds left entries");
  for (let index = 0; index < entries; index += 1) await redoKey(page);
  await page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, drawn.length);
  const restored = await snapshot(page);
  if (restored.length !== drawn.length) throw new Error("the redo restored " + restored.length + " of " + drawn.length);
  for (const note of drawn) {
    let back = null;
    if (note.type === "livewire") {
      back = restored.find((one) => one.type === "livewire"
        && JSON.stringify(one.anchors) === JSON.stringify(note.anchors));
    } else {
      back = restored.find((one) => one.type === note.type && JSON.stringify(one.points) === JSON.stringify(note.points));
    }
    if (!back) throw new Error("the " + note.type + " did not come back with its drawn geometry: " + JSON.stringify(note.points) + " " + JSON.stringify(note.anchors));
    if (note.text && back.text !== note.text) throw new Error("the " + note.type + " lost its text");
    if (note.color && back.color !== note.color) throw new Error("the " + note.type + " lost its colour");
    if (note.size && back.size !== note.size) throw new Error("the " + note.type + " lost its size");
    if (note.splineType && back.splineType !== note.splineType) throw new Error("the spline lost its type token");
  }
  seen.push("kinds round tripped " + drawn.length + " marks over " + entries + " entries");
}

/** One grey 64 by 64 OT instance with isotropic 0.5 mm Pixel Spacing, whole
 * and synthetic, for the ETDRS row. The grid needs Pixel Spacing with the
 * row and the column spacing equal, PS3.3 2026d C.7.6.2, and the synthetic
 * study's 0.7\0.5 is anisotropic, so this row carries its own calibrated
 * fixture. */
function isotropicImage(uid, study, series) {
  const sop = "1.2.840.10008.5.1.4.1.1.7";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)),
    shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)),
    shortEl(2, 0x12, "UI", text("2.25.284", true))
  ]);
  const groupLength = Buffer.alloc(4); groupLength.writeUInt32LE(meta.length);
  const pixels = Buffer.alloc(64 * 64 * 2);
  for (let y = 0; y < 64; y++) for (let x = 0; x < 64; x++) {
    pixels.writeUInt16LE(128, (y * 64 + x) * 2);
  }
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", groupLength), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uid, true)),
    shortEl(8, 0x60, "CS", text("OT")),
    shortEl(0x20, 0xd, "UI", text(study, true)), shortEl(0x20, 0xe, "UI", text(series, true)),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text("MONOCHROME2")),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(64)),
    shortEl(0x28, 0x30, "DS", text("0.5\\0.5")),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1050, "DS", text("127.5")), shortEl(0x28, 0x1051, "DS", text("255")),
    shortEl(0x28, 0x1056, "CS", text("LINEAR_EXACT")), longEl(0x7fe0, 0x10, "OW", pixels)
  ]);
}

// F-284 review pass 1, D1. The ETDRS placement carries the row spacing it
// read into the note, so the record builder accepts the image's record and
// the history continues on that image: a grid and a rectangle drawn after a
// length hold two entries, and one Ctrl+Z removes the rectangle while the
// grid stays with its rings, PS3.16 TID 1410's row spacing item through
// packages/core/src/marks.ts' ring constants.
export async function observeEtdrsHistory(page, seen) {
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f284-"));
  try {
    writeFileSync(join(folder, "isotropic.dcm"), isotropicImage("2.25.2841", "2.25.2840", "2.25.2842"));
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(
      (want) => (document.getElementById("status").textContent || "").startsWith(want),
      "1 series.",
    );
    await page.waitForFunction(() => {
      const vp = activeViewport();
      return Boolean(vp && vp.imageWidth && vp.scale);
    });
    await page.locator("#tool-length").click();
    await drag(page, [10, 10], [10, 24]);
    await settled(page);
    const depthAfterLength = await depth(page);
    if (depthAfterLength !== 1) throw new Error("the length did not commit: depth " + depthAfterLength);
    await page.locator("#tool-etdrs").click();
    await click(page, [32, 32]);
    await settled(page);
    const grids = await page.evaluate(() => {
      const found = [];
      for (const [, list] of notes) for (const note of list) if (note.type === "etdrs") {
        found.push({
          rowSpacing: note.rowSpacing || null,
          rings: (note.marks || []).map((ring) => ring.map((point) => ({ x: point.x, y: point.y })))
        });
      }
      return found;
    });
    if (grids.length !== 1) throw new Error("the ETDRS grid did not place: " + grids.length + " grids");
    if (grids[0].rowSpacing !== 0.5) throw new Error("the grid's row spacing read " + grids[0].rowSpacing + ", not 0.5");
    const depthAfterGrid = await depth(page);
    if (depthAfterGrid !== 2) throw new Error("the grid did not commit: depth " + depthAfterGrid);
    await page.locator("#tool-rect").click();
    await drag(page, [40, 10], [50, 16]);
    await settled(page);
    const depthAfterRect = await depth(page);
    if (depthAfterRect !== 3) throw new Error("the rectangle did not commit: depth " + depthAfterRect);
    await undoKey(page);
    await settled(page);
    const after = await page.evaluate(() => {
      const found = { etdrsRings: [], rect: 0, length: 0, undo: annState.undo.length };
      for (const [, list] of notes) for (const note of list) {
        if (note.type === "etdrs") found.etdrsRings.push((note.marks || []).map((ring) => ring.map((point) => ({ x: point.x, y: point.y }))));
        else if (note.type === "rect") found.rect += 1;
        else if (note.type === "length") found.length += 1;
      }
      return found;
    });
    if (after.undo !== 2) throw new Error("one undo left " + after.undo + " entries, not 2");
    if (after.length !== 1) throw new Error("the length did not survive the undo");
    if (after.rect !== 0) throw new Error("the rectangle survived the undo");
    if (after.etdrsRings.length !== 1) throw new Error("the grid did not stay through the undo");
    if (JSON.stringify(after.etdrsRings[0]) !== JSON.stringify(grids[0].rings)) throw new Error("the rebuilt grid lost its rings");
    seen.push("etdrs history kept the grid through one undo at row spacing " + grids[0].rowSpacing);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

// F-284 review pass 1, D2. The save's refresh keeps every kind the store
// holds, so a kind the save does not write, named to the user in the
// status line, survives the rebuild that a later commit on another image
// runs. The angle is not saved, OQ1, and the save says so by name.
export async function observeUnsavedKind(page, seen) {
  await openSynthetic(page);
  await page.locator("#tool-angle").click();
  await drag(page, [60, 20], [70, 20]);
  await click(page, [70, 30]);
  await settled(page);
  await page.locator("#tool-length").click();
  await drag(page, [10, 40], [10, 55]);
  await settled(page);
  const before = await page.evaluate(() => {
    const found = { angle: null, count: 0 };
    for (const [, list] of notes) for (const note of list) {
      found.count += 1;
      if (note.type === "angle") found.angle = note.points.map((point) => ({ x: point.x, y: point.y }));
    }
    return found;
  });
  if (!before.angle || before.count !== 2) throw new Error("the angle and the length did not draw: " + JSON.stringify(before));
  await page.locator("#save-marks").click();
  await page.waitForFunction(() => /^(Saved|Nothing|There)/u.test(document.getElementById("status").textContent || ""));
  const saved = await page.evaluate(() => document.getElementById("status").textContent);
  if (!saved.includes("1 angle mark was not saved")) throw new Error("the save did not name the unsaved angle: " + JSON.stringify(saved));
  // The probe on the next slice commits there and rebuilds every image's
  // notes from the store, which is where the unsaved kind used to drop.
  await page.keyboard.press("ArrowDown");
  await page.waitForFunction(() => Boolean(activeViewport() && activeViewport().viewIndex === 1));
  await page.locator("#tool-probe").click();
  await click(page, [20, 60]);
  await settled(page);
  const after = await page.evaluate(() => {
    let count = 0;
    let angle = null;
    for (const [, list] of notes) for (const note of list) {
      count += 1;
      if (note.type === "angle") angle = note.points.map((point) => ({ x: point.x, y: point.y }));
    }
    return { count, angle };
  });
  if (after.count !== 3) throw new Error("the rebuild left " + after.count + " marks, not the angle, the length and the probe");
  if (JSON.stringify(after.angle) !== JSON.stringify(before.angle)) throw new Error("the unsaved angle did not survive the save and the rebuild: " + JSON.stringify(after.angle));
  seen.push("unsaved angle survived a save and a rebuild at " + JSON.stringify(after.angle));
}

// F-284 review pass 1, D5. Before any folder opens neither module has
// loaded, so the build is not known to be absent: both buttons sit
// disabled on the empty stack, and Ctrl+Z says nothing false. AC8's named
// sentence is for a build the page cannot load, which the absent build row
// drives after a folder opened.
export async function observeBeforeOpen(page, seen) {
  const disabled = await page.evaluate(() => ({
    undo: document.getElementById("undo-button").disabled,
    redo: document.getElementById("redo-button").disabled
  }));
  if (!disabled.undo) throw new Error("the undo button sat enabled before any folder opened");
  if (!disabled.redo) throw new Error("the redo button sat enabled before any folder opened");
  const before = await page.evaluate(() => document.getElementById("status").textContent || "");
  await undoKey(page);
  await page.waitForTimeout(300);
  const after = await page.evaluate(() => document.getElementById("status").textContent || "");
  if (after !== before) throw new Error("Ctrl+Z before any folder opened said " + JSON.stringify(after) + ", not " + JSON.stringify(before));
  seen.push("empty page history disabled and silent");
}

// AC8. The named unavailable sentences without the library build.
export async function observeAbsentBuild(url, chromium, seen) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(30000);
    await page.route("**/lib/ocelli-core/index.js", (route) => route.abort());
    await page.route("**/mark-documents.mjs", (route) => route.abort());
    await page.goto(url);
    await openSynthetic(page);
    await page.locator("#tool-length").click();
    await drag(page, [20, 20], [40, 20]);
    await settled(page);
    if ((await notesCount(page)) !== 1) throw new Error("the mark did not draw without the library build");
    // The length's measurement rides the drawn label, which the reply
    // paints, not a note text field.
    const label = await page.evaluate(() => {
      const node = document.querySelector('.cell[data-cell="0"] svg g[data-id] text');
      return node ? node.textContent : "";
    });
    if (!/mm|px/u.test(label)) throw new Error("the mark did not measure without the library build: " + JSON.stringify(label));
    await undoKey(page);
    await page.waitForFunction((want) => (document.getElementById("status").textContent || "").includes(want), UNDO_MISSING);
    if ((await notesCount(page)) !== 1) throw new Error("Ctrl+Z changed the marks without the build");
    await page.locator("#undo-button").click();
    await page.waitForFunction((want) => (document.getElementById("status").textContent || "").includes(want), UNDO_MISSING);
    await page.locator("#redo-button").click();
    await page.waitForFunction((want) => (document.getElementById("status").textContent || "").includes(want), REDO_MISSING);
    await page.locator("#tool-eraser").click();
    await click(page, [30, 20]);
    await page.waitForFunction((want) => (document.getElementById("status").textContent || "").includes(want), ERASER_MISSING);
    await page.locator("#tool-sculpt").click();
    await click(page, [30, 20]);
    await page.waitForFunction((want) => (document.getElementById("status").textContent || "").includes(want), SCULPT_MISSING);
    if ((await notesCount(page)) !== 1) throw new Error("the absent-build controls changed the marks");
    seen.push("absent build sentences named");
  } finally {
    await browser.close();
  }
}

// SH1. The remote frame refuses every new control by name.
export async function observeRemote(chromium, binary, seen) {
  const browser = await chromium.launch({ headless: true });
  let server;
  let upstream;
  try {
    // The port is chosen first, so the upstream can allow this viewer's
    // own origin and the page's DICOMweb requests pass the browser's CORS
    // check, and the viewer starts once.
    const port = await freePort();
    const origin = `http://127.0.0.1:${port}`;
    upstream = await startSyntheticDicomweb({
      origin,
      study: REMOTE_STUDY,
      series: REMOTE_SERIES,
      instances: [{ uid: REMOTE_INSTANCE, part10: remoteImage(REMOTE_INSTANCE) }]
    });
    server = await startViewer(binary, {
      OCELLI_PORT: String(port),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url,
      OCELLI_VIEWER_WADO_URI_URL: `${upstream.url}/wado`,
    });
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(30000);
    await page.goto(server.url);
    await openSynthetic(page);
    await page.locator("#tool-probe").click();
    await click(page, [64, 48]);
    await settled(page);
    const localMarks = await notesCount(page);
    if (localMarks !== 1) throw new Error("the local probe did not draw: " + localMarks);
    await page.locator("#source-dicomweb").click();
    await page.locator("#remote-list button", { hasText: REMOTE_STUDY }).click();
    await page.locator("#remote-list button", { hasText: REMOTE_SERIES }).click();
    await page.locator("#remote-list button", { hasText: REMOTE_INSTANCE }).click();
    await page.waitForFunction(() => (document.getElementById("remote-state").textContent || "").includes("fetched and validated"));
    await page.locator("#remote-display").click();
    await page.waitForFunction((want) => (document.getElementById("remote-state").textContent || "") === want, REMOTE_SHOWN);
    await page.locator("#tool-eraser").click();
    await page.waitForFunction((want) => (document.getElementById("remote-state").textContent || "").includes(want), "eraser");
    await page.locator("#tool-sculpt").click();
    await page.waitForFunction((want) => (document.getElementById("remote-state").textContent || "").includes(want), "sculpt");
    await undoKey(page);
    try {
      await page.waitForFunction((want) => (document.getElementById("remote-state").textContent || "").includes(want), REMOTE_UNDO);
    } catch {
      const dump = await page.evaluate(() => ({
        remote: document.getElementById("remote-state").textContent,
        owns: remoteOwns(activeViewport()),
        status: document.getElementById("status").textContent.slice(0, 60)
      }));
      throw new Error("the remote undo key stalled at " + JSON.stringify(dump));
    }
    await page.locator("#undo-button").click();
    await page.waitForFunction((want) => (document.getElementById("remote-state").textContent || "").includes(want), REMOTE_UNDO);
    // The redo button sits disabled on the empty redo stack, lead ruling 4,
    // so the redo refusal rides the chord, which no stack can disable.
    await redoKey(page);
    await page.waitForFunction((want) => (document.getElementById("remote-state").textContent || "").includes(want), REMOTE_REDO);
    await page.locator("#remote-local").click();
    await page.waitForFunction(() => (document.getElementById("remote-state").textContent || "").includes("idle"));
    const afterMarks = await notesCount(page);
    if (afterMarks !== localMarks) throw new Error("the remote refusals changed the local marks");
    seen.push("remote refusals named, local marks kept");
  } finally {
    await browser.close();
    if (server) await stopViewer(server);
    if (upstream) await upstream.close();
  }
}

async function problemsOf(seen) {
  const problems = [];
  // SH2's grep: the page resolves no adapter.
  const html = readFileSync(new URL("../../src/page.html", import.meta.url), "utf8");
  const adapters = (html.match(/requestAdapter/gu) || []).length;
  if (adapters !== 0) problems.push("page.html carries " + adapters + " requestAdapter reads");
  if (!seen.some((line) => line.startsWith("off-band erase"))) problems.push("the eraser row did not run");
  if (!seen.some((line) => line.startsWith("sculptor internal push"))) problems.push("the sculptor row did not run");
  if (!seen.some((line) => line.startsWith("sculptor orientations"))) problems.push("the orientation row did not run");
  if (!seen.some((line) => line.startsWith("undo walk"))) problems.push("the undo row did not run");
  if (!seen.some((line) => line.startsWith("cap held"))) problems.push("the cap row did not run");
  if (!seen.some((line) => line.startsWith("kinds round tripped"))) problems.push("the kinds row did not run");
  if (!seen.some((line) => line.startsWith("etdrs history kept"))) problems.push("the etdrs history row did not run");
  if (!seen.some((line) => line.startsWith("unsaved angle survived"))) problems.push("the unsaved kind row did not run");
  if (!seen.some((line) => line.startsWith("empty page history"))) problems.push("the before-open row did not run");
  if (!seen.some((line) => line.startsWith("absent build"))) problems.push("the absent build row did not run");
  if (!seen.some((line) => line.startsWith("remote refusals"))) problems.push("the remote row did not run");
  return problems;
}

// The gate reads this suite's exit code, so the process always leaves with
// the recorded one. The residual idle handles the runs leave, the keep-alive
// sockets of the fetches and the viewer mid-kill, would otherwise hold node
// open long after the verdict is known.
async function main() {
  const { chromium } = await loadPlaywright();
  const binary = await ensureViewerBinary("release", true);
  const server = await startViewer(binary);
  const seen = [];
  let failed = false;
  try {
    const browser = await chromium.launch({ headless: true });
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(30000);
    await page.goto(server.url);
    await observeBeforeOpen(page, seen);
    await openSynthetic(page);
    const served = await page.evaluate(async () => (await window.fetch("/lib/ocelli-core/index.js")).ok);
    if (!served) throw new Error("the library build was absent for the main flow");
    // SH2's grey bytes, read before any new control acts.
    const before = await canvasBytes(page);
    await observeEraser(page, seen);
    await observeSculptor(page, seen);
    const after = await canvasBytes(page);
    if (before !== after) throw new Error("the drawn grey bytes changed across the erase and the push");
    await observeUndoRedo(page, seen);
    await observeCap(page, seen);
    await observeKinds(page, seen);
    await observeEtdrsHistory(page, seen);
    await observeUnsavedKind(page, seen);
    await browser.close();
    await observeAbsentBuild(server.url, chromium, seen);
    await observeRemote(chromium, binary, seen);
    const problems = await problemsOf(seen);
    if (problems.length) {
      for (const problem of problems) console.error(problem);
      failed = true;
    } else {
      for (const line of seen) console.log(line);
      console.log("the eraser, the sculptor, the undo and redo controls, the cap, the kind round trip, the etdrs history, the absent build and the remote refusals all behave as the plan states, and the drawn grey bytes are unchanged");
    }
  } catch (error) {
    console.error(error);
    failed = true;
  } finally {
    await stopByPid(server.pid);
  }
  process.exit(failed ? 1 : 0);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
