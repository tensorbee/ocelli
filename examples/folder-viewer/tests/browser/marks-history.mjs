// F-284 slice B's browser half in headless Chromium, against the synthetic
// study, 128 columns by 96 rows, Pixel Spacing "0.7\0.5" row then column,
// PS3.3 10.7.1.3 through C.7.6.2. The synthetic is anisotropic, so every
// sculptor push here runs on a non-square aspect, AC2's aspect case.
//
// The pass 8 rows read the page's selection, its grip drag and the notes'
// key and image through the page's own functions, the same page globals
// histogram.mjs names.
/* global findNote, grip, move, noteKey, displayedImage, tool, prefs, modal, noteInput, etdrsReadout */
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
//             outward there, the pushed boundary rides the cursor circle's
//             edge with the stated arc rule and the label is the new
//             contour's own area, the other marks keep their labels with
//             no new /measure request, and one Ctrl+Z restores the drawn
//             contour. A spline push moves the control points on the
//             non-square aspect with one request, and its undo one more,
//             the spline's own. A contour pushed clockwise, one pushed
//             counter-clockwise and one pushed after Flip H all keep
//             their drawn first point as a kept corner, their drawn
//             winding and their drawn vertex order, neither flipped by
//             the clockwise normalisation nor returned reversed. A push
//             toward the right edge of the 128 column picture clamps
//             every pushed point to the extent and the label measures the
//             clamped ring only. A Control wheel zoom and a plain wheel
//             step mid-drag leave the view and the pushed ring alone, the
//             drag holding the view as a move drag does. A press with no
//             freehand or
//             spline mark within the cursor radius commits no entry, a
//             push after Save marks re-measures only the pushed mark, and
//             a press outside the picture is judged from the press point.
//             A second pointer pressing the other cell mid-drag, and a
//             second press on the drag's own cell, with or without
//             Control held or button 2, change nothing, and a capture
//             lost without a pointerup ends the drag, commits its push
//             and hands the keys back.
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
//   kinds     AC5. An angle, a B-spline with a moved control point, a
//             Cardinal spline with the scale input at 0.7 and a moved
//             control point, a livewire with three anchors, a rectangle
//             drawn from its lower right corner, a length and a
//             bidirectional each undone and redone before their /measure
//             reply lands, a height, a probe and a text mark at the XL
//             size, in two colours: undo to empty, redo to full, and
//             every kind comes back with its drawn points exactly, its
//             colour, size, text, spline type token and anchors, and a
//             recolour of a selected mark commits one entry and undoes.
//             Then the
//             marks save, undo to empty, redo to full, and the saved
//             document loads over the page with no duplicate mark. The
//             livewire compares by its anchors, because its searched path
//             is the reply's, which the record never carries. The ETDRS
//             grid has its own row on an isotropic fixture, and so do the
//             two no-UID images. The store's cap, sharing, freeze and the
//             AC6 bound are unit evidence,
//             packages/core/src/annotation-state.test.ts.
//   replaced  review pass 2, S4. The replacement filter's batch put
//             touches every image it changed, so a partly replaced image,
//             one holding a drawn length without a report and a loaded
//             report's rectangle, re-puts its record when the report's
//             successor drops the rectangle, and the load's redo does not
//             resurrect the replaced rectangle through the rebuild.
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
//   history   N3. Two studies save one file each, and a probe drawn and
//             undone on the first study leaves the second study's
//             document alone: the next save writes one file.
//   laterality S1, the completion audit. A grid on an image whose Image
//             Laterality is L, undone and redone, keeps the stored L side
//             through the rebuild and the readout still names the temporal
//             side, red with the rebuild's side dropped.
//   rebuildside N1, completion audit 2. The folder holds one series of an
//             L image and an R image, the grid is placed on the L image and
//             the R image is shown, and the undo and redo rebuild the L
//             image's grid while the R image is displayed, so the rebuilt
//             side must still be L, red when the rebuild reads the
//             displayed image instead of the record's own.
//   entries   AC3 (c), the completion audit. The Delete key, the Remove
//             button, a text size change and a spline control point add
//             and delete each push exactly one history entry, read at the
//             depth around each gesture.
//   guards    AC3 (e), the completion audit. The chord and the button do
//             nothing while the headers modal, the note input or an
//             in-flight handle move is open, and the move's release
//             commits exactly one entry.
//   load      AC3 (b) and (d), the completion audit. A save carrying marks
//             on two images and a key image loads as one entry through the
//             batch put, and its undo restores the pre-load records while
//             the key-image list stays.
//   inflight  AC3 (a), the completion audit. The second /measure post of
//             each case is held three seconds through a Playwright route:
//             the undo while a reply is in flight, the draw, move, erase,
//             undo, move case, and the move twice, erase, undo case with
//             the rebuilt note's fresh id, each drop the late reply and
//             keep the mark's own measurement.
//
// Every expected geometry value in the assertions is read from the store
// and the notes before the change under test, never derived from the
// page's own output, and the client distances come from the viewport's own
// image-to-client factors read once. The suite starts the viewer with
// OCELLI_PORT=0, reads the URL it prints and stops it by its PID, through
// tools/bench's pinned Playwright, like the other suites.

import { viewerAction } from "./viewer-tool.mjs";
import { fileURLToPath } from "node:url";

import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Buffer } from "node:buffer";
import { createServer } from "node:net";

import { ensureViewerBinary, longEl, shortEl, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { startSyntheticDicomweb } from "./dicomweb.mjs";
import { createUndoRedoReceipt, observeUndoRedoState, undoControl, redoControl, eraseControl } from "./undo-redo-case-receipts.mjs";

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

/** The ring's signed shoelace over the stored image-space points, the winding's arbiter. */
async function signedShoelace(page, points) {
  return page.evaluate((ring) => {
    let twice = 0;
    for (let index = 0; index < ring.length; index += 1) {
      const a = ring[index], b = ring[(index + 1) % ring.length];
      twice += a.x * b.y - b.x * a.y;
    }
    return twice / 2;
  }, points);
}

/**
 * F-284 review pass 2, N2. Bound a wait for a page state, so a premise the
 * flow broke is a red row named by `name` and never an unnamed Playwright
 * timeout. The losing promise's rejection is drained, because a race leaves
 * it unobserved and Node treats an unhandled rejection as a crash.
 * F-284 review pass 3, N1. The error is built before the wait, not in the
 * timer callback, so its stack holds the call site and not the timer alone,
 * and each name states its own wait's premise.
 */
async function bounded(name, promise, ms = 15000) {
  const failure = new Error(name);
  let timer;
  const deadline = new Promise((_, reject) => { timer = setTimeout(() => reject(failure), ms); });
  promise.catch(() => {});
  try {
    return await Promise.race([promise, deadline]);
  } finally {
    clearTimeout(timer);
  }
}

async function settled(page) {
  await bounded("a pending /measure reply never settled", page.waitForFunction(() => {
    for (const [, list] of notes) for (const note of list) if (note.pending) return false;
    return true;
  }));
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
  await bounded("the synthetic folder never opened", page.waitForFunction(
    (want) => (document.getElementById("status").textContent || "").startsWith(want),
    SYNTHETIC_STATUS,
  ));
  await bounded("the first image never displayed", page.waitForFunction(() => {
    const vp = activeViewport();
    return Boolean(vp && vp.imageWidth && vp.scale);
  }));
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
  await viewerAction(page.locator("#tool-length"), "click");
  await drag(page, [20, 20], [40, 20]);
  await settled(page);
  await viewerAction(page.locator("#tool-rect"), "click");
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
  // AC1's open clause, the completion audit: the rectangle's measured label.
  // The label is read before the erase, once the rectangle's own reply has
  // settled, and the undo's rebuilt note re-measures the same geometry, so
  // the restored label must equal it. The rectangle spans 10 columns by 10
  // rows, and the synthetic's Pixel Spacing "0.7\0.5" is row 0.7 mm then
  // column 0.5 mm, PS3.3 C.7.6.2, so the millimetre box is 5 by 7 mm and
  // its area is 35.00 mm2, the label's first line from the viewer's
  // rectangle arm, examples/folder-viewer/src/measure.rs.
  const labelBefore = await page.evaluate(() => {
    for (const [, list] of notes) for (const note of list) if (note.type === "rect") return noteText(note);
    return "";
  });
  if (!labelBefore.startsWith("35.00 mm")) {
    throw new Error("the rectangle's label before the erase read " + JSON.stringify(labelBefore));
  }
  await viewerAction(page.locator("#tool-eraser"), "click");
  await click(page, [edge, 65]);
  await bounded("the off-band erase never took the rectangle", page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, afterDraws.notes - 1));
  const afterErase = { notes: await notesCount(page), undo: await depth(page), rects: await notesOf(page, "rect") };
  if (afterErase.notes !== afterDraws.notes - 1) throw new Error("the off-band press took " + (afterDraws.notes - afterErase.notes) + " marks");
  if (afterErase.rects.length !== afterDraws.rects.length - 1) throw new Error("the rectangle did not go alone");
  if (afterErase.undo !== afterDraws.undo + 1) throw new Error("the erase was not one history entry: " + afterErase.undo + " after " + afterDraws.undo);
  seen.push("off-band erase " + afterErase.notes + " marks, depth " + afterErase.undo);
  await undoKey(page);
  await bounded("the off-band erase's undo never restored the rectangle", page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, afterDraws.notes));
  const restored = await notesOf(page, "rect");
  const drawnRect = afterDraws.rects[afterDraws.rects.length - 1];
  if (JSON.stringify(restored[0].points) !== JSON.stringify(drawnRect.points)) {
    throw new Error("the undo did not restore the drawn rectangle exactly");
  }
  await settled(page);
  const labelAfter = await page.evaluate(() => {
    for (const [, list] of notes) for (const note of list) if (note.type === "rect") return noteText(note);
    return "";
  });
  if (labelAfter !== labelBefore) {
    throw new Error("the restored rectangle's label " + JSON.stringify(labelAfter) + " is not the label before the erase " + JSON.stringify(labelBefore));
  }
  // AC1's second case: one click within 10 px of both the length and a
  // second rectangle removes both, and one Ctrl+Z restores both. The click
  // sits 7.4 client px under the length's line y = 20, read off the
  // viewport's own y factor, and 2 * f.y - 7.4 = 7.4 client px under the
  // rectangle's bottom edge y = 18. Both inside the 10 px radius and both
  // off the six pixel hit stroke.
  await viewerAction(page.locator("#tool-rect"), "click");
  await drag(page, [30, 15], [35, 18]);
  await settled(page);
  const beforePair = { notes: await notesCount(page), undo: await depth(page) };
  await viewerAction(page.locator("#tool-eraser"), "click");
  await click(page, [32, 20 - 7.4 / f.y]);
  await bounded("the paired click never took both marks", page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, beforePair.notes - 2));
  const afterPair = { notes: await notesCount(page), undo: await depth(page) };
  if (afterPair.notes !== beforePair.notes - 2) throw new Error("the paired click took " + (beforePair.notes - afterPair.notes) + " marks");
  if (afterPair.undo !== beforePair.undo + 1) throw new Error("the paired erase was not one entry: " + afterPair.undo + " after " + beforePair.undo);
  await undoKey(page);
  await bounded("the paired erase's undo never restored both marks", page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, beforePair.notes));
  // AC1's third case: a probe on the next image is not erased, and a
  // click near nothing commits no entry.
  await viewerAction(page.locator("#tool-probe"), "click");
  await page.keyboard.press("ArrowDown");
  await bounded("the next image never showed", page.waitForFunction(() => activeViewport().viewIndex === 1));
  await click(page, [20, 70]);
  await settled(page);
  const otherCount = await notesCount(page);
  const afterProbe = await depth(page);
  await page.keyboard.press("ArrowUp");
  await bounded("the first image never showed", page.waitForFunction(() => activeViewport().viewIndex === 0));
  await viewerAction(page.locator("#tool-eraser"), "click");
  await click(page, [20, 70]);
  await page.waitForTimeout(200);
  const pairUndo = await depth(page);
  await page.keyboard.press("ArrowDown");
  await bounded("the next image never showed", page.waitForFunction(() => activeViewport().viewIndex === 1));
  const otherAfter = await notesCount(page);
  if (otherAfter !== otherCount) throw new Error("the other image's mark was erased: " + otherAfter + " after " + otherCount);
  if ((await notesCount(page)) !== otherCount) throw new Error("the near-nothing click changed the marks");
  if (pairUndo !== afterProbe) throw new Error("the near-nothing click committed an entry: " + pairUndo + " after " + afterProbe);
  await page.keyboard.press("ArrowUp");
  await bounded("the first image never showed", page.waitForFunction(() => activeViewport().viewIndex === 0));
  // AC1's band case: a press on the rectangle's own hit stroke erases
  // through bindShape. The probe on the other image rides the total, so
  // the expected count is the pre-pair count with the probe still on it.
  await viewerAction(page.locator("#tool-eraser"), "click");
  await click(page, [60.4, 65]);
  await bounded("the band press never erased through the hit stroke", page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, beforePair.notes));
  if ((await depth(page)) !== afterProbe + 1) throw new Error("the band press was not one entry");
  await undoKey(page);
  await bounded("the band erase's undo never restored the rectangle", page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, beforePair.notes + 1));
  // F-284 review pass 2, S6. A press outside the picture is judged from
  // the press point, not from the nearest edge point the clamp would
  // give. The rectangle's right edge sits one image px inside the
  // picture's right edge, so the clamped read of a press two image px
  // past that edge sits one image px, about 7 client px, from the
  // rectangle's edge, inside the 10 client px radius, while the press
  // point itself sits about 15 client px from it, outside. The rectangle
  // stands, and the press commits no entry.
  await viewerAction(page.locator("#tool-rect"), "click");
  await drag(page, [120, 60], [127, 70]);
  await settled(page);
  const outsideRect = (await notesOf(page, "rect")).at(-1);
  const beforeOutside = { notes: await notesCount(page), undo: await depth(page) };
  await viewerAction(page.locator("#tool-eraser"), "click");
  await click(page, [129, 65]);
  await page.waitForTimeout(200);
  const afterOutside = { notes: await notesCount(page), undo: await depth(page) };
  if (afterOutside.notes !== beforeOutside.notes) throw new Error("the press outside the picture erased from the clamped edge point");
  if (afterOutside.undo !== beforeOutside.undo) throw new Error("the press outside the picture committed an entry");
  const keptRect = (await notesOf(page, "rect")).find((note) => note.id === outsideRect.id);
  if (!keptRect || JSON.stringify(keptRect.points) !== JSON.stringify(outsideRect.points)) {
    throw new Error("the outside press disturbed the rectangle by the edge");
  }
}

// AC2. The sculptor.
export async function observeSculptor(page, seen) {
  await trackMeasure(page);
  await viewerAction(page.locator("#tool-contour"), "click");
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
  // The press one image px inside the loop's top edge, past the six screen
  // pixel hit stroke, so the press reaches the push only through the
  // onPointerDown route, not through bindShape, and it is internal: the
  // boundary is pushed outward there and the region grows, AC2's internal
  // case. The press sits at (30.6, 61), off the sampled vertex (30, 60),
  // so the cursor circle, whose radius is the distance to that vertex,
  // crosses the top edge instead of only touching it.
  await viewerAction(page.locator("#tool-sculpt"), "click");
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
  // F-284 review pass 2, S2. The pushed boundary rides the cursor
  // circle's edge and the inserted points follow the stated arc rule, the
  // strictly-below-0.25 rad divided step of packages/core/src/sculpt.ts'
  // ARC_STEP_RAD, and the label is the new contour's own area, the reply's
  // two-decimal mm² read against the test's own shoelace over the pushed
  // ring at the synthetic's 0.7 by 0.5 mm Pixel Spacing. The cursor
  // centre is the drag's end and the radius the page fixes at the press,
  // the smaller client side over 24 shrunk to the nearest drawn point.
  const geom = await page.evaluate(({ drawnPoints, pushedPoints }) => {
    const vp = activeViewport();
    const rect = vp.dom.cell.getBoundingClientRect();
    return {
      max: Math.min(rect.width, rect.height) / 24,
      fx: vp.scale * vp.aspectX,
      fy: vp.scale * vp.aspectY,
      drawnClient: drawnPoints.map((point) => imageToClient(vp, point)),
      pushedClient: pushedPoints.map((point) => imageToClient(vp, point)),
      press: imageToClient(vp, { x: 30.6, y: 61 }),
      end: imageToClient(vp, { x: 31, y: 60.6 })
    };
  }, { drawnPoints: contourBefore.points, pushedPoints: contourAfter.points });
  const circleRadius = Math.min(geom.max, Math.min(...geom.drawnClient.map((point) => Math.hypot(point.x - geom.press.x, point.y - geom.press.y))));
  const inserted = geom.pushedClient.filter((point) => !geom.drawnClient.some((drawn) => Math.hypot(point.x - drawn.x, point.y - drawn.y) <= 1e-6));
  if (inserted.length < 2) throw new Error("the push inserted " + inserted.length + " boundary points, not an arc");
  // The contour moves to the cursor circle's edge: the pushed boundary's
  // closest approach to the cursor is the radius itself, and the inserted
  // points that ride the circle step by the stated divided arc step, whose
  // gap stays strictly below the 0.25 rad of packages/core/src/sculpt.ts'
  // ARC_STEP_RAD, so an exact 0.25 rad stepping, which AC2 rejects, fails
  // here too and not only in sculpt.test.ts. The drag chains pushes, so a
  // kept sample of an earlier arc of the same drag may survive off the
  // circle and is not counted.
  const nearestPushed = Math.min(...geom.pushedClient.map((point) => Math.hypot(point.x - geom.end.x, point.y - geom.end.y)));
  if (Math.abs(nearestPushed - circleRadius) > 1e-4) {
    throw new Error("the pushed boundary nearest the cursor sits " + nearestPushed + " client px away, not on the " + circleRadius + " px circle");
  }
  const onCircle = inserted.filter((point) => Math.abs(Math.hypot(point.x - geom.end.x, point.y - geom.end.y) - circleRadius) <= 1e-4);
  if (onCircle.length < 2) throw new Error("the push put " + onCircle.length + " inserted points on the cursor circle, not an arc");
  const arcAngles = onCircle.map((point) => Math.atan2(point.y - geom.end.y, point.x - geom.end.x)).sort((a, b) => a - b);
  for (let index = 0; index < arcAngles.length - 1; index += 1) {
    const gap = arcAngles[index + 1] - arcAngles[index];
    // Strictly below: the divided step span / ceil(span / ARC_STEP_RAD)
    // reaches 0.25 only when the span is an exact multiple of it, and an
    // exact 0.25 rad step is AC2's rejected shape. The equality case is
    // rejected here, not accepted with a tolerance.
    if (gap <= 0 || gap >= 0.25) throw new Error("an arc gap measured " + gap + " rad, not the stated strictly-below-0.25 rad step");
  }
  const pushedArea = await shoelace(page, contourAfter.points);
  const labelText = await page.evaluate((id) => {
    for (const [, list] of notes) for (const note of list) if (note.id === id) return noteText(note);
    return null;
  }, contourAfter.id);
  const labelled = parseFloat(labelText || "");
  const expectedArea = pushedArea * 0.35;
  if (!Number.isFinite(labelled) || Math.abs(labelled - expectedArea) > 0.01) {
    throw new Error("the label read " + JSON.stringify(labelText) + ", not the pushed contour's " + expectedArea.toFixed(2) + " mm2");
  }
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
  await viewerAction(page.locator("#tool-spline"), "click");
  for (const at of [[50, 30], [60, 30], [60, 40], [50, 40]]) await click(page, at);
  await page.keyboard.press("Enter");
  await settled(page);
  const splineBefore = (await notesOf(page, "spline"))[0];
  const contourKeep = (await notesOf(page, "contour"))[0];
  const postsBeforeSpline = await measurePosts(page);
  await viewerAction(page.locator("#tool-sculpt"), "click");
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
  // F-284 review pass 2, S2. The undo's rebuild re-measures the restored
  // spline, whose record carries no measurement, and no other mark: the
  // changed-group rebuild leaves the freeform's note, revision included,
  // alone.
  const postsAfterSplineUndo = await measurePosts(page);
  if (postsAfterSplineUndo - postsAfterSpline !== 1) {
    throw new Error("the spline undo sent " + (postsAfterSplineUndo - postsAfterSpline) + " /measure requests, not the spline's own one");
  }
  const contourKeepAfterUndo = (await notesOf(page, "contour"))[0];
  if (contourKeepAfterUndo.revision !== contourKeep.revision) throw new Error("the spline undo re-measured the freeform");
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
  const measuredAreas = [];
  for (const path of loops) {
    if (path.flip) await viewerAction(page.locator("#flip-h"), "click");
    await viewerAction(page.locator("#tool-contour"), "click");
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
    await viewerAction(page.locator("#tool-sculpt"), "click");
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
    // F-284 review pass 2, S2. The plan does not say the external push
    // shrinks the region: under the reference's midpoint rule the area
    // can grow on an external push, so the assertions here are only that
    // the push left a closed ring and kept the drawn first point as a
    // kept corner, checked over the ring without its closing duplicate,
    // which is a copy of the first point and cannot satisfy the check by
    // itself.
    const closedArea = await shoelace(page, pushed.points);
    if (!(closedArea > 0)) throw new Error("the " + path.name + " push left an open ring");
    if (path.name !== "clockwise") {
      // F-284 review pass 2, S2. These are the two cases the clockwise
      // normalisation acts on, the drawn ring whose client winding the
      // draw order or the flip reversed, and this is the pin on it: the
      // plan rejects an arc taken the other way round the circle, and on
      // this loop the stated arc bites area out of the region, measured
      // at 99.31 against the drawn 100.00, while the far-side arc the
      // un-normalised walk takes adds area instead. The direction is the
      // observable that separates the two on this fixture, not a general
      // claim about external pushes.
      const drawnArea = await shoelace(page, drawn.points);
      if (!(closedArea < drawnArea)) {
        throw new Error("the " + path.name + " push grew the region from " + drawnArea + " to " + closedArea + ", the far-side arc of an un-normalised ring");
      }
      measuredAreas.push(path.name + " " + closedArea.toFixed(2) + " against " + drawnArea.toFixed(2));
    }
    const first = drawn.points[0];
    const closing = pushed.points.at(-1);
    const body = closing && Math.abs(closing.x - first.x) <= 1e-6 && Math.abs(closing.y - first.y) <= 1e-6
      ? pushed.points.slice(0, -1)
      : pushed.points;
    const kept = body.find((point) => Math.abs(point.x - first.x) <= 1e-6 && Math.abs(point.y - first.y) <= 1e-6);
    if (!kept) throw new Error("the " + path.name + " ring lost its drawn first point");
    // F-284 review pass 2, S2. As drawn means the winding too: the pushed
    // ring's signed area sign matches the drawn ring's, so the clockwise
    // normalisation is undone before the store takes the points, and the
    // drawn vertices the push keeps keep their drawn cyclic order, so
    // skipping the reverse-back fails here and not only in
    // packages/core/src/sculpt.test.ts.
    const drawnSign = Math.sign(await signedShoelace(page, drawn.points));
    const pushedSign = Math.sign(await signedShoelace(page, pushed.points));
    if (drawnSign !== pushedSign) {
      throw new Error("the " + path.name + " push returned the ring wound the other way: drawn sign " + drawnSign + ", pushed sign " + pushedSign);
    }
    const keptIndices = body
      .map((point) => drawn.points.findIndex((drawnPoint) => Math.abs(point.x - drawnPoint.x) <= 1e-6 && Math.abs(point.y - drawnPoint.y) <= 1e-6))
      .filter((index) => index >= 0);
    const start = keptIndices.indexOf(Math.min(...keptIndices));
    for (let index = 1; index < keptIndices.length; index += 1) {
      const current = keptIndices[(start + index) % keptIndices.length];
      const previous = keptIndices[(start + index - 1) % keptIndices.length];
      if (current <= previous) {
        throw new Error("the " + path.name + " ring did not keep the drawn vertex order: " + JSON.stringify(keptIndices));
      }
    }
    await undoKey(page);
    await settled(page);
    if (path.flip) await viewerAction(page.locator("#flip-h"), "click");
  }
  seen.push("sculptor orientations came back as drawn" + (measuredAreas.length ? ", area " + measuredAreas.join(", ") : ""));
  // A press with no freehand or spline mark within the cursor radius does
  // nothing and commits no entry.
  const quietUndo = await depth(page);
  const quietNotes = await notesCount(page);
  await click(page, [110, 20]);
  await page.waitForTimeout(200);
  if ((await depth(page)) !== quietUndo) throw new Error("the empty press committed an entry");
  if ((await notesCount(page)) !== quietNotes) throw new Error("the empty press changed the marks");
  // F-284 review pass 2, S7, the ruling. A sculpt drag that starts with no
  // freehand or spline within the cursor radius does nothing, even when
  // the drag moves onto a contour's vertex. The press starts past the
  // cursor circle's largest radius, the element's smaller client side
  // over 24 read off the viewport, so the reference's
  // nearest-mark-at-any-distance rule would take the freeform, and the
  // drag moves onto its corner and stalls two image px above it, inside
  // the radius the press would have fixed. Nothing moves and no entry
  // lands.
  const cellBox = await page.evaluate(() => {
    const vp = activeViewport();
    const rect = vp.dom.cell.getBoundingClientRect();
    return { max: Math.min(rect.width, rect.height) / 24, fx: vp.scale * vp.aspectX, fy: vp.scale * vp.aspectY };
  });
  const farContour = (await notesOf(page, "contour"))[0];
  const corner = farContour.points.find((point) => Math.abs(point.x - 35) < 0.01 && Math.abs(point.y - 60) < 0.01);
  if (!corner) throw new Error("the freeform's upper right corner is missing: " + JSON.stringify(farContour.points));
  const maxImageX = cellBox.max / cellBox.fx;
  const startY = corner.y - (maxImageX + 2);
  const pressAway = (corner.y - startY) * cellBox.fy;
  if (pressAway <= cellBox.max) throw new Error("the far drag's press is not past the cursor radius: " + pressAway + " against " + cellBox.max);
  const farUndo = await depth(page);
  const farNotes = await notesCount(page);
  const [fsx, fsy] = await client(page, corner.x, startY);
  const [fex, fey] = await client(page, corner.x, corner.y - 2);
  await page.mouse.move(fsx, fsy);
  await page.mouse.down();
  await page.mouse.move(fex, fey, { steps: 4 });
  await page.mouse.up();
  await page.waitForTimeout(200);
  const farAfter = (await notesOf(page, "contour"))[0];
  if (JSON.stringify(farAfter.points) !== JSON.stringify(farContour.points)) {
    throw new Error("the far drag pushed the contour: the sculptor took the nearest mark at any distance");
  }
  if ((await depth(page)) !== farUndo) throw new Error("the far drag committed an entry");
  if ((await notesCount(page)) !== farNotes) throw new Error("the far drag changed the marks");
  // F-284 review pass 2, S6. A sculpt press outside the picture is judged
  // from the press point, not from the clamped edge point. The loop's
  // right edge sits one image px inside the picture's right edge, so the
  // clamped read of a press past that edge sits within the cursor radius
  // of the loop and the nearest rule would take it, the circle crossing
  // the edge as the drag carries the clamped cursor along it, while the
  // press point sits past the cursor circle's largest radius from every
  // drawn point. The loop stands and no entry lands.
  await viewerAction(page.locator("#tool-contour"), "click");
  const [ex0, ey0] = await client(page, 124, 44);
  await page.mouse.move(ex0, ey0);
  await page.mouse.down();
  for (const at of [[127, 44], [127, 48], [124, 48], [124, 44]]) {
    const [x, y] = await client(page, at[0], at[1]);
    await page.mouse.move(x, y, { steps: 4 });
  }
  await page.mouse.up();
  await settled(page);
  const edgeLoop = (await notesOf(page, "contour")).at(-1);
  const everyDrawn = [];
  for (const note of await page.evaluate(() => {
    const found = [];
    for (const [, list] of notes) for (const note of list) {
      if (note.type === "contour" || note.type === "spline") found.push(note.points.map((point) => ({ x: point.x, y: point.y })));
    }
    return found;
  })) everyDrawn.push(...note);
  const clampedAway = Math.min(...everyDrawn.map((point) => Math.hypot(point.x - 128, point.y - 45) * cellBox.fx));
  const pressAwayEdge = Math.min(...everyDrawn.map((point) => Math.hypot(point.x - 133.5, point.y - 45) * cellBox.fx));
  if (clampedAway > cellBox.max) throw new Error("the clamped edge read is not inside the cursor radius: " + clampedAway + " against " + cellBox.max);
  if (pressAwayEdge <= cellBox.max) throw new Error("the outside press is not past the cursor radius: " + pressAwayEdge + " against " + cellBox.max);
  const edgeUndo = await depth(page);
  const edgeNotes = await notesCount(page);
  await viewerAction(page.locator("#tool-sculpt"), "click");
  await nudge(page, [133.5, 45], [0.4, -0.4]);
  await page.waitForTimeout(200);
  const edgeAfter = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(edgeAfter.points) !== JSON.stringify(edgeLoop.points)) {
    throw new Error("the press outside the picture sculpted from the clamped edge point");
  }
  if ((await depth(page)) !== edgeUndo) throw new Error("the outside press committed an entry");
  if ((await notesCount(page)) !== edgeNotes) throw new Error("the outside press changed the marks");
  // F-284 review pass 2, S2. AC2's save-then-push case: the save's
  // refresh moves the view's baseline record list, so the push after it
  // re-measures only the pushed contour, one request, and the spline's
  // revision stands.
  await viewerAction(page.locator("#save-marks"), "click");
  await bounded("the save before the pushed contour never settled", page.waitForFunction(() => /^(Saved|Nothing|There)/u.test(document.getElementById("status").textContent || "")));
  const savedSpline = (await notesOf(page, "spline"))[0];
  const savedContour = (await notesOf(page, "contour"))[0];
  const postsBeforeSavedPush = await measurePosts(page);
  await viewerAction(page.locator("#tool-sculpt"), "click");
  await nudge(page, [30.6, 61], [0.4, -0.4]);
  await settled(page);
  const pushedAfterSave = (await notesOf(page, "contour"))[0];
  if (JSON.stringify(pushedAfterSave.points) === JSON.stringify(savedContour.points)) {
    throw new Error("the push after the save moved nothing");
  }
  const postsAfterSavedPush = await measurePosts(page);
  if (postsAfterSavedPush - postsBeforeSavedPush !== 1) {
    throw new Error("the push after the save sent " + (postsAfterSavedPush - postsBeforeSavedPush) + " /measure requests, not the pushed contour's one");
  }
  const savedSplineAfter = (await notesOf(page, "spline"))[0];
  if (savedSplineAfter.revision !== savedSpline.revision) throw new Error("the push after the save re-measured the spline");
  // F-284 review pass 2, S5, the lead ruling. The sculptor keeps the
  // contour inside the image: every pushed point is clamped to the image
  // extent, columns 0 to the column count and rows 0 to the row count, so
  // the area label measures only image, and a contour drawn wholly inside
  // the picture never gains a point outside it. The loop stands two
  // columns from the right edge of the 128 column synthetic, the press
  // inside it one column from that edge carries the cursor past the edge,
  // and the chained pushes carry the boundary with it. The pushed ring
  // must hold no point past column 128, Columns (0028,0011), PS3.3
  // C.7.6.3, and the label must equal the clamped ring's own shoelace
  // area at the 0.7 by 0.5 mm row then column Pixel Spacing, PS3.3
  // 10.7.1.3, the test clamping the read ring by hand as the ruling
  // states it. Without the clamp the push lands points past the edge and
  // the label counts area outside the picture.
  await viewerAction(page.locator("#tool-contour"), "click");
  const [gx0, gy0] = await client(page, 118, 20);
  await page.mouse.move(gx0, gy0);
  await page.mouse.down();
  for (const at of [[126, 20], [126, 28], [118, 28], [118, 20]]) {
    const [x, y] = await client(page, at[0], at[1]);
    await page.mouse.move(x, y, { steps: 4 });
  }
  await page.mouse.up();
  await settled(page);
  const edgeRingBefore = (await notesOf(page, "contour")).at(-1);
  await viewerAction(page.locator("#tool-sculpt"), "click");
  // The drag sweeps the cursor past the ring's right edge in single steps
  // and reads the ring after each, because the chained pushes only bite
  // while the fixed press circle crosses the boundary, and a two step move
  // would jump that window. F-284 review pass 3, D1, the lead ruling, each
  // step read for what the sculpt.test.ts row asserts in client px: no
  // point outside the picture, Columns (0028,0011) and Rows (0028,0010) of
  // PS3.3 C.7.6.3, no two neighbouring points under the 1 client px
  // spacing, and no notch, the region never shrinking while the drag
  // pushes outward, the side the press fixed kept for the whole drag. The
  // spacing is read in client px through the page's own imageToClient, the
  // space the rule's spacing pass runs in, and the wrap pair is not read,
  // because the pass is linear over the indices and the first point has no
  // predecessor in it. The notch guard is a measured tolerance on this
  // drag, not a bound derived from the rule, the lead ruling after review
  // pass 4, S2: 1 client px2 carried into image px2 through the
  // viewport's own factors, against the seam's worst one-step dip
  // measured 0.6054 client px2 across this drag with the dist build,
  // review pass 4, the seam being a crossing midpoint sample landing
  // just inside the edge, while the per-move containment this row
  // refuses bites far past it.
  const f = await factors(page);
  const edgeGuard = 1 / (f.x * f.y);
  const [sx0, sy0] = await client(page, 125, 24);
  const [sx1, sy1] = await client(page, 140, 24);
  await page.mouse.move(sx0, sy0);
  await page.mouse.down();
  let edgeArea = await shoelace(page, edgeRingBefore.points);
  let edgeGrew = false;
  for (let step = 0; step <= 30; step += 1) {
    await page.mouse.move(sx0 + ((sx1 - sx0) * step) / 30, sy0 + ((sy1 - sy0) * step) / 30);
    const edgeRing = (await notesOf(page, "contour")).at(-1);
    const read = await page.evaluate((points) => {
      const vp = activeViewport();
      let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
      let closest = Infinity;
      for (let index = 0; index < points.length; index += 1) {
        const point = points[index];
        minX = Math.min(minX, point.x);
        maxX = Math.max(maxX, point.x);
        minY = Math.min(minY, point.y);
        maxY = Math.max(maxY, point.y);
        if (index + 1 < points.length) {
          const a = imageToClient(vp, point);
          const b = imageToClient(vp, points[index + 1]);
          closest = Math.min(closest, Math.hypot(b.x - a.x, b.y - a.y));
        }
      }
      let twice = 0;
      for (let index = 0; index < points.length; index += 1) {
        const a = points[index], b = points[(index + 1) % points.length];
        twice += a.x * b.y - b.x * a.y;
      }
      return { minX, maxX, minY, maxY, closest, area: Math.abs(twice) / 2 };
    }, edgeRing.points);
    if (read.maxX > 128 || read.minX < 0 || read.maxY > 96 || read.minY < 0) {
      throw new Error("drag step " + step + " left the picture: x runs " + read.minX + " to " + read.maxX + ", y runs " + read.minY + " to " + read.maxY);
    }
    if (read.closest < 1) {
      throw new Error("drag step " + step + " left two neighbouring points " + read.closest + " client px apart, under the 1 px spacing");
    }
    if (read.area < edgeArea - edgeGuard) {
      throw new Error("drag step " + step + " shrank the region from " + edgeArea + " to " + read.area + " image px2, past the seam's measured wobble " + edgeGuard);
    }
    if (read.area > edgeArea) edgeGrew = true;
    edgeArea = read.area;
  }
  await page.mouse.up();
  await settled(page);
  const edgeRingAfter = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(edgeRingAfter.points) === JSON.stringify(edgeRingBefore.points)) {
    throw new Error("the push toward the right edge moved nothing");
  }
  if (!edgeGrew) {
    throw new Error("the drag never grew the region, so the row proves nothing");
  }
  const edgeMax = Math.max(...edgeRingAfter.points.map((point) => point.x));
  const edgeMin = Math.min(...edgeRingAfter.points.map((point) => point.x));
  if (edgeMax > 128 || edgeMin < 0) {
    throw new Error("the push left the picture: x runs " + edgeMin + " to " + edgeMax + " against the 128 column extent");
  }
  if (!(edgeMax >= 127.5)) {
    throw new Error("the push never reached the clamped edge: the largest x is " + edgeMax + ", so the row proves nothing");
  }
  const clampedRing = edgeRingAfter.points.map((point) => ({ x: Math.min(Math.max(point.x, 0), 128), y: Math.min(Math.max(point.y, 0), 96) }));
  const clampedArea = await shoelace(page, clampedRing);
  const edgeLabelText = await page.evaluate((id) => {
    for (const [, list] of notes) for (const note of list) if (note.id === id) return noteText(note);
    return null;
  }, edgeRingAfter.id);
  const edgeLabelled = parseFloat(edgeLabelText || "");
  const edgeExpected = clampedArea * 0.35;
  if (!Number.isFinite(edgeLabelled) || Math.abs(edgeLabelled - edgeExpected) > 0.01) {
    throw new Error("the label read " + JSON.stringify(edgeLabelText) + ", not the clamped ring's " + edgeExpected.toFixed(2) + " mm2");
  }
  await undoKey(page);
  await settled(page);
  const edgeRingUndone = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(edgeRingUndone.points) !== JSON.stringify(edgeRingBefore.points)) {
    throw new Error("the clamped push's undo did not restore the drawn ring");
  }
  // F-284 review pass 4, D2, the lead ruling, reworked on the pass 5
  // rulings for D1, D2 and S1 and on the pass 6 rulings for D1 and S1.
  // A sculpt drag holds the view and the image for every input, as a
  // move drag does for the wheel: the wheel's held set, the Ctrl+wheel
  // zoom guard and the keyboard's view guard include the sculpt drag,
  // so the extent captured at the press stays the image's extent for the
  // whole drag and no wheel or view key during the drag
  // changes anything. The row runs in a two cell layout, draws a contour
  // whose right side stands two columns from the picture's right edge on
  // the 128 column synthetic, presses one column inside that side, and
  // mid-drag wheels over the other cell, zooms out with two Control
  // wheels, steps the slice with two plain wheels, presses - and
  // ArrowDown, then drives the cursor toward and past the right edge in
  // the current view in half column steps and reads the ring after each
  // step: the client mapping of the image's corners, the shown image and
  // its index and the active cell are the press's, and no pushed point
  // leaves the picture, Columns (0028,0011) and Rows (0028,0010) of
  // PS3.3 C.7.6.3. With a guard blind to the sculpt drag the Control
  // wheel or the - key zooms out mid-drag, the captured extent goes
  // stale against the shrunken image, the cursor driven toward the edge
  // in the shrunken view lands its push past the edge and the point
  // check fails on its own, a plain wheel or ArrowDown moves the drag
  // onto an image no longer shown, and the wheel over the other cell
  // makes that cell active and stalls the push. The wheel over the other
  // cell rides the captured pointer there in one jump, a position the
  // fixed press circle cannot reach from the ring, so the ring read
  // either side of that wheel is the wheel's own doing and nothing else.
  // The commit selects the drawn mark and the selection paints a grip
  // handle on every sampled vertex of the drag's path, so a sculpt press
  // near the path would grab a handle and move one vertex instead of
  // pushing the ring: a pan click on empty canvas clears the selection
  // first, the fitted view unmoved.
  await viewerAction(page.locator("#layout"), "click");
  await page.locator('#layout-picker [data-columns="2"][data-rows="1"]').click();
  await page.waitForTimeout(200);
  await viewerAction(page.locator("#tool-contour"), "click");
  const [holdStartX, holdStartY] = await client(page, 118, 60);
  await page.mouse.move(holdStartX, holdStartY);
  await page.mouse.down();
  for (const at of [[126, 60], [126, 68], [118, 68], [118, 60]]) {
    const [x, y] = await client(page, at[0], at[1]);
    await page.mouse.move(x, y, { steps: 4 });
  }
  await page.mouse.up();
  await settled(page);
  const holdRingBefore = (await notesOf(page, "contour")).at(-1);
  await viewerAction(page.locator("#tool-pan"), "click");
  await click(page, [60, 12]);
  await viewerAction(page.locator("#tool-sculpt"), "click");
  const readView = () => page.evaluate(() => {
    const vp = activeViewport();
    const image = typeof globalThis.displayedImage === "function" ? globalThis.displayedImage(vp) : null;
    return {
      origin: imageToClient(vp, { x: 0, y: 0 }),
      far: imageToClient(vp, { x: 128, y: 96 }),
      key: image && typeof globalThis.noteKey === "function" ? globalThis.noteKey(image) : null,
      index: vp.viewIndex
    };
  });
  // The drive steps the cursor toward and past the right edge in the
  // current view, half a column at a time as the S5 edge row does, and
  // reads the ring after each step, because the chained pushes only bite
  // while the fixed press circle crosses the boundary. Every read ring
  // must hold no point outside the picture in image px.
  const holdDrive = async (from, to) => {
    for (let step = from; step <= to; step += 1) {
      const [x, y] = await client(page, 125 + step * 0.5, 64);
      await page.mouse.move(x, y);
      const ring = (await notesOf(page, "contour")).at(-1);
      for (const point of ring.points) {
        if (point.x < 0 || point.x > 128 || point.y < 0 || point.y > 96) {
          throw new Error("drive step " + step + " let a push leave the picture: a point reads " + JSON.stringify(point));
        }
      }
    }
  };
  // The lead ruling after review pass 6, S1: the sculpt ends and commits
  // when the capture is lost without a pointerup, as on pointerup, so the
  // keyboard is never left held. The row presses the drag on the drawn
  // ring, releases the capture through releasePointerCapture alone, and
  // reads the drag ended, the push committed as its one history entry,
  // and a slice key acting again. The pressed button then lifts, its
  // pointerup ending nothing because the drag already ended, and one
  // undo restores the drawn ring, so the hold row below starts from the
  // ring it reads. Columns (0028,0011) and Rows (0028,0010) of PS3.3
  // C.7.6.3 fix the picture the push is clamped to.
  const s1DepthBefore = await depth(page);
  const s1RingBefore = (await notesOf(page, "contour")).at(-1);
  const [s1X, s1Y] = await client(page, 125, 64);
  await page.mouse.move(s1X, s1Y);
  await page.mouse.down();
  await holdDrive(0, 4);
  const s1Pointer = await page.evaluate(() => (sculpt ? sculpt.pointer : null));
  if (s1Pointer === null) throw new Error("the capture loss row's press never held a sculpt drag");
  await page.evaluate((pointer) => { wrap.releasePointerCapture(pointer); }, s1Pointer);
  await page.mouse.move(s1X, s1Y);
  if (await page.evaluate(() => sculpt !== null)) {
    throw new Error("releasing the capture without a pointerup left the sculpt drag held");
  }
  await settled(page);
  if ((await depth(page)) !== s1DepthBefore + 1) {
    throw new Error("the capture loss commit added " + ((await depth(page)) - s1DepthBefore) + " history entries, not one");
  }
  const s1IndexBefore = await page.evaluate(() => activeViewport().viewIndex);
  await page.keyboard.press("ArrowDown");
  if ((await page.evaluate(() => activeViewport().viewIndex)) === s1IndexBefore) {
    throw new Error("a key still did nothing after the capture loss ended the sculpt drag");
  }
  await page.keyboard.press("ArrowUp");
  if ((await page.evaluate(() => activeViewport().viewIndex)) !== s1IndexBefore) {
    throw new Error("the slice step back after the capture loss did not restore the index");
  }
  await page.mouse.up();
  await undoKey(page);
  await settled(page);
  const s1RingUndone = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(s1RingUndone.points) !== JSON.stringify(s1RingBefore.points)) {
    throw new Error("the capture loss commit's undo did not restore the drawn ring");
  }
  await viewerAction(page.locator("#tool-pan"), "click");
  await click(page, [60, 12]);
  await viewerAction(page.locator("#tool-sculpt"), "click");
  const [holdX, holdY] = await client(page, 125, 64);
  await page.mouse.move(holdX, holdY);
  const holdDepthBefore = await depth(page);
  await page.mouse.down();
  await holdDrive(0, 5);
  const holdViewBefore = await readView();
  // The lead ruling after review pass 6, D1: a held sculpt owns the
  // pointer. A second pointer pressing the other cell mid-drag neither
  // makes that cell active nor touches the held drag, and a second press
  // on the drag's own cell neither replaces the held drag nor takes the
  // commit its pointerup owes it. The other cell's centre sits clear of
  // every mark, and the held drag's state and the ring read the same
  // either side of both presses.
  const holdSculptBefore = await page.evaluate(() => (sculpt ? {
    pointer: sculpt.pointer, cell: sculpt.cell, key: sculpt.key, tracking: sculpt.tracking
  } : null));
  if (!holdSculptBefore) throw new Error("the hold row's press never held a sculpt drag");
  const holdRingAtSecond = (await notesOf(page, "contour")).at(-1);
  const holdCellAtSecond = await page.evaluate(() => activeCell);
  const [holdSecondX, holdSecondY] = await page.evaluate(() => {
    const box = document.querySelector('.cell[data-cell="1"]').getBoundingClientRect();
    return [box.left + box.width / 2, box.top + box.height / 2];
  });
  await page.evaluate(([x, y]) => {
    const cell = document.querySelector('.cell[data-cell="1"]');
    const base = { bubbles: true, cancelable: true, pointerId: 7, pointerType: "touch", isPrimary: false };
    cell.dispatchEvent(new window.PointerEvent("pointerdown", { ...base, button: 0, buttons: 1, clientX: x, clientY: y }));
    // The lead ruling after review pass 8, S1: each second pointer moves
    // after its press, so a route that took the press would also be driven
    // across the cell and the reads below could not sit on a press that
    // changed nothing.
    cell.dispatchEvent(new window.PointerEvent("pointermove", { ...base, buttons: 1, clientX: x - 200, clientY: y }));
    cell.dispatchEvent(new window.PointerEvent("pointerup", { ...base, button: 0, buttons: 0, clientX: x - 200, clientY: y }));
  }, [holdSecondX, holdSecondY]);
  if ((await page.evaluate(() => activeCell)) !== holdCellAtSecond) {
    throw new Error("a second pointer's press on the other cell during the sculpt drag made that cell active");
  }
  const holdSculptAtSecond = await page.evaluate(() => (sculpt ? {
    pointer: sculpt.pointer, cell: sculpt.cell, key: sculpt.key, tracking: sculpt.tracking
  } : null));
  if (JSON.stringify(holdSculptAtSecond) !== JSON.stringify(holdSculptBefore)) {
    throw new Error("a second pointer's press on the other cell changed the held sculpt drag: " + JSON.stringify(holdSculptAtSecond) + " after " + JSON.stringify(holdSculptBefore));
  }
  const holdRingAfterSecond = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(holdRingAfterSecond.points) !== JSON.stringify(holdRingAtSecond.points)) {
    throw new Error("a second pointer's press on the other cell changed the ring");
  }
  const [holdAgainX, holdAgainY] = await client(page, 127.5, 64);
  await page.evaluate(([x, y]) => {
    const cell = document.querySelector('.cell[data-cell="' + activeCell + '"]');
    try {
      cell.dispatchEvent(new window.PointerEvent("pointerdown", {
        bubbles: true, cancelable: true, pointerId: 8, pointerType: "pen", isPrimary: false,
        button: 0, buttons: 1, clientX: x, clientY: y
      }));
    } catch {
      // A press that replaced the held drag would take the capture of a
      // pointer the page has never seen and throw here. The state read
      // after this one catches the replacement either way.
    }
    cell.dispatchEvent(new window.PointerEvent("pointermove", {
      bubbles: true, cancelable: true, pointerId: 8, pointerType: "pen", isPrimary: false,
      buttons: 1, clientX: x - 200, clientY: y
    }));
  }, [holdAgainX, holdAgainY]);
  const holdSculptAtAgain = await page.evaluate(() => (sculpt ? {
    pointer: sculpt.pointer, cell: sculpt.cell, key: sculpt.key, tracking: sculpt.tracking
  } : null));
  if (JSON.stringify(holdSculptAtAgain) !== JSON.stringify(holdSculptBefore)) {
    throw new Error("a second pointer's press on the drag's own cell replaced the held sculpt drag: " + JSON.stringify(holdSculptAtAgain) + " after " + JSON.stringify(holdSculptBefore));
  }
  // The lead ruling after review pass 7, D1: while a sculpt is held,
  // onPointerDown refuses every further press, so a second pointer's
  // press on the drag's own cell with Control held, or with button 2,
  // starts no pan, zoom or window drag, the view does not move and no
  // pushed point leaves the picture. Control turns a left press into the
  // pan mode and button 2 takes the profile's right mode, the default
  // profile's pan, so either one would build a generic drag under the
  // held sculpt if the guard were missing. The lead ruling after review
  // pass 8, S1: each second pointer then moves 200 client px left across
  // the cell after its press, and the held sculpt drives toward the
  // picture's edge before the view and the ring are read, so a route that
  // took the press without setting drag, or a view that moved under the
  // drag, cannot hide: the pan moves the view the reads can see and the
  // pushes map back through the moved view and leave the picture.
  // Columns (0028,0011) and Rows (0028,0010) of PS3.3 C.7.6.3 fix the
  // picture the push is clamped to.
  const [holdCtrlX, holdCtrlY] = await client(page, 127.5, 64);
  const holdViewAtCtrl = await readView();
  await page.evaluate(([x, y]) => {
    const cell = document.querySelector('.cell[data-cell="' + activeCell + '"]');
    try {
      cell.dispatchEvent(new window.PointerEvent("pointerdown", {
        bubbles: true, cancelable: true, pointerId: 9, pointerType: "touch", isPrimary: false,
        button: 0, buttons: 1, ctrlKey: true, clientX: x, clientY: y
      }));
    } catch {
      // A press that started a drag would take the capture of a pointer
      // the page has never seen and throw here. The state read after
      // this one catches the drag either way.
    }
    cell.dispatchEvent(new window.PointerEvent("pointermove", {
      bubbles: true, cancelable: true, pointerId: 9, pointerType: "touch", isPrimary: false,
      buttons: 1, clientX: x - 200, clientY: y
    }));
  }, [holdCtrlX, holdCtrlY]);
  if (await page.evaluate(() => drag !== null)) {
    throw new Error("a second pointer's Control press on the drag's own cell started a drag under the held sculpt");
  }
  await page.evaluate(([x, y]) => {
    const cell = document.querySelector('.cell[data-cell="' + activeCell + '"]');
    try {
      cell.dispatchEvent(new window.PointerEvent("pointerdown", {
        bubbles: true, cancelable: true, pointerId: 10, pointerType: "mouse", isPrimary: false,
        button: 2, buttons: 2, clientX: x, clientY: y
      }));
    } catch {
      // As above, the state read after this one catches the drag either way.
    }
    cell.dispatchEvent(new window.PointerEvent("pointermove", {
      bubbles: true, cancelable: true, pointerId: 10, pointerType: "mouse", isPrimary: false,
      buttons: 2, clientX: x - 200, clientY: y
    }));
  }, [holdCtrlX, holdCtrlY]);
  if (await page.evaluate(() => drag !== null)) {
    throw new Error("a second pointer's button 2 press on the drag's own cell started a drag under the held sculpt");
  }
  const holdSculptAtButtons = await page.evaluate(() => (sculpt ? {
    pointer: sculpt.pointer, cell: sculpt.cell, key: sculpt.key, tracking: sculpt.tracking
  } : null));
  if (JSON.stringify(holdSculptAtButtons) !== JSON.stringify(holdSculptBefore)) {
    throw new Error("a second pointer's Control or button 2 press on the drag's own cell changed the held sculpt drag: " + JSON.stringify(holdSculptAtButtons) + " after " + JSON.stringify(holdSculptBefore));
  }
  // F-284 fix round 11: each refused press then lifts, as a real pointer
  // always does, so the gate's memory of a refused press ends with the
  // pointer and the hold class lifts with the sculpt.
  await page.evaluate(() => {
    const cell = document.querySelector('.cell[data-cell="' + activeCell + '"]');
    const base = { bubbles: true, cancelable: true, isPrimary: false, button: 0, buttons: 0, clientX: 0, clientY: 0 };
    cell.dispatchEvent(new window.PointerEvent("pointerup", { ...base, pointerId: 8, pointerType: "pen" }));
    cell.dispatchEvent(new window.PointerEvent("pointerup", { ...base, pointerId: 9, pointerType: "touch" }));
    cell.dispatchEvent(new window.PointerEvent("pointerup", { ...base, pointerId: 10, pointerType: "mouse" }));
  });
  // The held sculpt drives toward the picture's edge before the view and
  // the ring are read, the lead ruling after review pass 8, S1, so the
  // view check and the bounds check each go red on their own when the
  // press guard is gone: a view the second pointers moved makes the
  // chained pushes map back through the moved view and leave the picture.
  await holdDrive(6, 12);
  const holdViewAtButtons = await readView();
  if (JSON.stringify(holdViewAtButtons) !== JSON.stringify(holdViewAtCtrl)) {
    throw new Error("a second pointer's Control or button 2 press on the drag's own cell moved the view: before " + JSON.stringify(holdViewAtCtrl) + ", after " + JSON.stringify(holdViewAtButtons));
  }
  const holdRingAtButtons = (await notesOf(page, "contour")).at(-1);
  for (const point of holdRingAtButtons.points) {
    if (point.x < 0 || point.x > 128 || point.y < 0 || point.y > 96) {
      throw new Error("a press under the held sculpt left a point outside the picture: " + JSON.stringify(point));
    }
  }
  // The wheel's held set includes the sculpt drag, the pass 5 S1 ruling:
  // a wheel over the other cell mid-drag neither makes that cell active
  // nor touches the drag.
  const holdCellBefore = await page.evaluate(() => activeCell);
  const [otherX, otherY] = await page.evaluate(() => {
    const box = document.querySelector('.cell[data-cell="1"]').getBoundingClientRect();
    return [box.left + box.width / 2, box.top + box.height / 2];
  });
  await page.mouse.move(otherX, otherY);
  const holdRingAtWheel = (await notesOf(page, "contour")).at(-1);
  await page.mouse.wheel(0, -160);
  if ((await page.evaluate(() => activeCell)) !== holdCellBefore) {
    throw new Error("a wheel over the other cell during the sculpt drag made that cell active");
  }
  const holdRingAfterWheel = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(holdRingAfterWheel.points) !== JSON.stringify(holdRingAtWheel.points)) {
    throw new Error("a wheel over the other cell during the sculpt drag changed the ring");
  }
  const [holdBackX, holdBackY] = await client(page, 127.5, 64);
  await page.mouse.move(holdBackX, holdBackY);
  await page.keyboard.down("Control");
  await page.mouse.wheel(0, 240);
  await page.mouse.wheel(0, 240);
  await page.keyboard.up("Control");
  await page.mouse.wheel(0, 160);
  await page.mouse.wheel(0, 160);
  await page.keyboard.press("-");
  await page.keyboard.press("ArrowDown");
  const holdViewAfter = await readView();
  if (JSON.stringify(holdViewAfter) !== JSON.stringify(holdViewBefore)) {
    throw new Error("a wheel or a view key during the sculpt drag moved the view: before " + JSON.stringify(holdViewBefore) + ", after " + JSON.stringify(holdViewAfter));
  }
  await holdDrive(13, 30);
  await page.mouse.up();
  await settled(page);
  const holdRingAfter = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(holdRingAfter.points) === JSON.stringify(holdRingBefore.points)) {
    throw new Error("the drag with the wheels and the keys moved nothing, so the row proves nothing");
  }
  // The lead ruling after review pass 6, D1: the first mark's history
  // entry is unchanged by the second pointer's presses. The drag commits
  // exactly one entry, one undo restores the drawn ring and one redo
  // re-applies the push, so the row leaves the stacks as it found them.
  const holdDepthAfter = await depth(page);
  if (holdDepthAfter !== holdDepthBefore + 1) {
    throw new Error("the sculpt drag committed " + (holdDepthAfter - holdDepthBefore) + " history entries, not one");
  }
  await undoKey(page);
  await settled(page);
  const holdRingUndone = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(holdRingUndone.points) !== JSON.stringify(holdRingBefore.points)) {
    throw new Error("the sculpt drag's history entry did not restore the drawn ring");
  }
  await redoKey(page);
  await settled(page);
  const holdRingRedone = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(holdRingRedone.points) !== JSON.stringify(holdRingAfter.points)) {
    throw new Error("the sculpt drag's redo did not re-apply the pushed ring");
  }
  await viewerAction(page.locator("#layout"), "click");
  await page.locator('#layout-picker [data-columns="1"][data-rows="1"]').click();
  await page.waitForTimeout(200);
  // The lead ruling after review pass 8, D1. The ring is selected before
  // the sculptor is chosen, so its grip handles are on screen under the
  // held sculpt, and a second pointer then presses one of those handles
  // mid-sculpt: beginGrip refuses while a sculpt is held, before its
  // stopPropagation hands the press past onPointerDown's own refusal, so
  // no grip starts, the ring's points stay only the sculpt's and the
  // sculpt drag still commits exactly one history entry. The reverse
  // holds too: with a grip held and no sculpt, the sculptor press on the
  // ring's band finds sculptBegin refusing while a grip, a move or a drag
  // is held, so no two edits of a mark run at once. The press points are
  // read from the page's own geometry, the stored ring put through the
  // page's own client mapping against the painted handles, and the row
  // names its failure when no gap between two adjacent handles leaves
  // both points clear of every handle's three and a half screen pixel
  // hit, so a denser ring is a named red and never a silent pass. The
  // cursor circle's largest radius is the page's own smaller client side
  // over 24. Columns (0028,0011) and Rows (0028,0010) of PS3.3 C.7.6.3
  // fix the picture the push is clamped to.
  const d1Geometry = (ringId) => page.evaluate((id) => {
    const vp = activeViewport();
    const note = (notes.get(noteKey(displayedImage(vp))) || []).find((item) => item.id === id);
    if (!note) return null;
    // The measure reply can rebuild the note after the chrome was painted,
    // so the read repaints the selection from the live note first and the
    // handles always match the points below.
    paintSelection(vp);
    const cell = vp.dom.cell.getBoundingClientRect();
    const maxRadius = Math.min(cell.width, cell.height) / 24;
    const centroid = {
      x: note.points.reduce((sum, point) => sum + point.x, 0) / note.points.length,
      y: note.points.reduce((sum, point) => sum + point.y, 0) / note.points.length
    };
    const clients = note.points.map((point) => imageToClient(vp, point));
    // The handles of the active cell's own ink only, and only the
    // selection's own chrome: a length's painted end circles share the
    // handle class without being grip targets, and a stale chrome in a
    // cell the layout left behind must never enter the press points or
    // the count.
    const handles = [...vp.dom.ink.querySelectorAll('ellipse.handle[data-chrome="1"]')].map((node) => {
      const box = node.getBoundingClientRect();
      return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
    });
    const nearestHandle = (point) => handles.length
      ? Math.min(...handles.map((handle) => Math.hypot(handle.x - point.x, handle.y - point.y)))
      : Infinity;
    let best = null;
    for (let index = 0; index + 1 < note.points.length; index += 1) {
      const a = note.points[index], b = note.points[index + 1];
      const span = Math.hypot(clients[index + 1].x - clients[index].x, clients[index + 1].y - clients[index].y);
      if (span < 12) continue;
      const midImage = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
      const away = Math.hypot(centroid.x - midImage.x, centroid.y - midImage.y);
      if (!away) continue;
      // The press sits one image px inside the ring from the gap's
      // midpoint, so the cursor is internal and its circle crosses the
      // boundary the push follows.
      const pressImage = {
        x: midImage.x + (centroid.x - midImage.x) / away,
        y: midImage.y + (centroid.y - midImage.y) / away
      };
      const mid = imageToClient(vp, midImage);
      const press = imageToClient(vp, pressImage);
      if (!mid || !press) continue;
      const midClear = nearestHandle(mid);
      const pressClear = nearestHandle(press);
      let reach = Infinity;
      for (const point of clients) {
        const distance = Math.hypot(point.x - press.x, point.y - press.y);
        if (distance < reach) reach = distance;
      }
      if (midClear < 6 || pressClear < 7 || reach > maxRadius - 1) continue;
      if (!best || pressClear > best.pressClear) {
        best = { mid, press, midClear, pressClear, reach, maxRadius, span };
      }
    }
    return { best, handleCount: handles.length, pointCount: note.points.length,
      diag: {
        selected,
        selectedType: (findNote(selected) || {}).type || null,
        selectedPoints: (findNote(selected) || { points: [] }).points.length,
        noteId: note.id,
        livePoints: (notes.get(noteKey(displayedImage(vp))) || []).filter((item) => item.type === "contour").map((item) => ({ id: item.id, points: item.points.length }))
      } };
  }, ringId);
  await viewerAction(page.locator("#tool-contour"), "click");
  // The ring sits at (44,62)-(58,74), clear of every mark the earlier rows
  // left and of everything the undo and redo walk draws after this row,
  // whose length at (15,30)-(15,45) and clicks at (15,37) and (20,45) a
  // ring over the image's left edge would swallow, and clear of the
  // nearest earlier contour by more than the sculptor's reach.
  const [d1x0, d1y0] = await client(page, 44, 62);
  await page.mouse.move(d1x0, d1y0);
  await page.mouse.down();
  for (const at of [[58, 62], [58, 74], [44, 74], [44, 62]]) {
    const [x, y] = await client(page, at[0], at[1]);
    await page.mouse.move(x, y, { steps: 3 });
  }
  await page.mouse.up();
  await settled(page);
  const d1Drawn = (await notesOf(page, "contour")).at(-1);
  if (!d1Drawn) throw new Error("the selected ring row's freeform did not draw");
  // The draw already selects the mark, and the pan click on the band
  // re-selects it through the route the pass 8 probe used, so the row's
  // selection is the reader's own act, not the draw's side effect.
  await viewerAction(page.locator("#tool-pan"), "click");
  let d1Geom = await d1Geometry(d1Drawn.id);
  if (!d1Geom || !d1Geom.best) {
    throw new Error("the selected ring row found no handle gap for its press points: " + JSON.stringify(d1Geom));
  }
  if (d1Geom.handleCount !== d1Geom.pointCount || d1Geom.handleCount < 8) {
    throw new Error("the selected ring row's handles are not one per ring point: " + d1Geom.handleCount + " handles over " + d1Geom.pointCount + " points, state " + JSON.stringify(d1Geom.diag));
  }
  await page.mouse.click(d1Geom.best.mid.x, d1Geom.best.mid.y);
  if ((await page.evaluate(() => selected)) !== d1Drawn.id) {
    throw new Error("the pan click on the ring's band did not select the ring before the sculptor was chosen");
  }
  await viewerAction(page.locator("#tool-sculpt"), "click");
  const d1PressX = d1Geom.best.press.x, d1PressY = d1Geom.best.press.y;
  const d1Span = Math.hypot(d1Geom.best.mid.x - d1Geom.best.press.x, d1Geom.best.mid.y - d1Geom.best.press.y);
  const d1Outward = { x: (d1Geom.best.mid.x - d1Geom.best.press.x) / d1Span, y: (d1Geom.best.mid.y - d1Geom.best.press.y) / d1Span };
  const d1DepthBefore = await depth(page);
  await page.mouse.move(d1PressX, d1PressY);
  await page.mouse.down();
  if (await page.evaluate(() => sculpt === null)) {
    throw new Error("the selected ring row's press never held a sculpt drag");
  }
  // The held sculpt drives outward from its press, so the ring's changes
  // below are the sculpt's own pushes and the handle touch is read on a
  // moving drag, not a still one.
  for (const step of [1, 2, 3]) {
    await page.mouse.move(d1PressX + d1Outward.x * 3 * step, d1PressY + d1Outward.y * 3 * step);
  }
  const d1Pushed = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(d1Pushed.points) === JSON.stringify(d1Drawn.points)) {
    throw new Error("the sculpt drag on the selected ring moved nothing, so the row proves nothing");
  }
  const d1SculptAtTouch = await page.evaluate(() => (sculpt ? {
    pointer: sculpt.pointer, cell: sculpt.cell, key: sculpt.key, tracking: sculpt.tracking
  } : null));
  const d1RingAtTouch = (await notesOf(page, "contour")).at(-1);
  const d1Handle = await page.evaluate(([px, py]) => {
    const handles = [...activeViewport().dom.ink.querySelectorAll('ellipse.handle[data-chrome="1"]')].map((node) => {
      const box = node.getBoundingClientRect();
      return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
    });
    if (!handles.length) return null;
    let far = null;
    handles.forEach((handle, index) => {
      const distance = Math.hypot(handle.x - px, handle.y - py);
      if (!far || distance > far.distance) far = { index, x: handle.x, y: handle.y };
    });
    return far;
  }, [d1PressX, d1PressY]);
  if (!d1Handle) throw new Error("the selected ring row found no painted handle to touch");
  await page.evaluate((handle) => {
    const handles = activeViewport().dom.ink.querySelectorAll('ellipse.handle[data-chrome="1"]');
    try {
      handles[handle.index].dispatchEvent(new window.PointerEvent("pointerdown", {
        bubbles: true, cancelable: true, pointerId: 11, pointerType: "touch", isPrimary: false,
        button: 0, buttons: 1, clientX: handle.x, clientY: handle.y
      }));
    } catch {
      // A press that started a grip would take the capture of a pointer
      // the page has never seen and throw here. The reads after this one
      // catch the grip either way.
    }
  }, d1Handle);
  if (await page.evaluate(() => grip !== null)) {
    throw new Error("a second pointer's press on the selected ring's handle started a grip drag under the held sculpt");
  }
  const d1SculptAfterTouch = await page.evaluate(() => (sculpt ? {
    pointer: sculpt.pointer, cell: sculpt.cell, key: sculpt.key, tracking: sculpt.tracking
  } : null));
  if (JSON.stringify(d1SculptAfterTouch) !== JSON.stringify(d1SculptAtTouch)) {
    throw new Error("a second pointer's handle press changed the held sculpt drag: " + JSON.stringify(d1SculptAfterTouch) + " after " + JSON.stringify(d1SculptAtTouch));
  }
  // The lead ruling after review pass 8, S1: the second pointer moves
  // after its press, and the release re-queries the handle, because a
  // grip's own move repaints the chrome and detaches the pressed node.
  await page.evaluate((handle) => {
    const handles = activeViewport().dom.ink.querySelectorAll('ellipse.handle[data-chrome="1"]');
    const base = { bubbles: true, cancelable: true, pointerId: 11, pointerType: "touch", isPrimary: false };
    handles[handle.index].dispatchEvent(new window.PointerEvent("pointermove", {
      ...base, buttons: 1, clientX: handle.x - 60, clientY: handle.y
    }));
    handles[handle.index].dispatchEvent(new window.PointerEvent("pointerup", {
      ...base, button: 0, buttons: 0, clientX: handle.x - 60, clientY: handle.y
    }));
  }, d1Handle);
  const d1RingAfterTouch = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(d1RingAfterTouch.points) !== JSON.stringify(d1RingAtTouch.points)) {
    throw new Error("a second pointer's handle press moved the ring's points under the held sculpt, whose pushes alone may");
  }
  await page.mouse.up();
  await settled(page);
  const d1DepthAfter = await depth(page);
  if (d1DepthAfter !== d1DepthBefore + 1) {
    throw new Error("the sculpt drag with the handle touch committed " + (d1DepthAfter - d1DepthBefore) + " history entries, not one");
  }
  await undoKey(page);
  await settled(page);
  const d1RingUndone = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(d1RingUndone.points) !== JSON.stringify(d1Drawn.points)) {
    throw new Error("the selected ring row's sculpt undo did not restore the drawn ring");
  }
  // The reverse, the same ruling: with a grip held and no sculpt, the
  // sculptor press on the ring's band finds sculptBegin refusing while a
  // grip, a move or a drag is held, so the second pointer starts nothing.
  // The undo's rebuild gives the note a fresh id, so the geometry reads
  // the restored ring's own id, not the drawn one.
  await viewerAction(page.locator("#tool-pan"), "click");
  d1Geom = await d1Geometry(d1RingUndone.id);
  if (!d1Geom || !d1Geom.best) {
    throw new Error("the selected ring row lost its handle gap after the undo: " + JSON.stringify(d1Geom && d1Geom.diag));
  }
  await page.mouse.click(d1Geom.best.mid.x, d1Geom.best.mid.y);
  if ((await page.evaluate(() => selected)) !== d1RingUndone.id) {
    throw new Error("the pan click after the undo did not re-select the ring");
  }
  await viewerAction(page.locator("#tool-sculpt"), "click");
  const d1GripHandle = await page.evaluate(([mx, my]) => {
    const handles = [...activeViewport().dom.ink.querySelectorAll('ellipse.handle[data-chrome="1"]')].map((node) => {
      const box = node.getBoundingClientRect();
      return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
    });
    if (!handles.length) return null;
    let far = null;
    handles.forEach((handle, index) => {
      const distance = Math.hypot(handle.x - mx, handle.y - my);
      if (!far || distance > far.distance) far = { index, x: handle.x, y: handle.y };
    });
    return far;
  }, [d1Geom.best.mid.x, d1Geom.best.mid.y]);
  if (!d1GripHandle) throw new Error("the selected ring row found no painted handle for the grip");
  const d1DepthAtGrip = await depth(page);
  await page.mouse.move(d1GripHandle.x, d1GripHandle.y);
  await page.mouse.down();
  if (await page.evaluate(() => grip === null)) {
    throw new Error("the mouse press on the selected ring's handle never held a grip drag");
  }
  await page.evaluate((point) => {
    const cell = document.querySelector('.cell[data-cell="' + activeCell + '"]');
    try {
      cell.dispatchEvent(new window.PointerEvent("pointerdown", {
        bubbles: true, cancelable: true, pointerId: 12, pointerType: "touch", isPrimary: false,
        button: 0, buttons: 1, clientX: point.x, clientY: point.y
      }));
    } catch {
      // A press that started a sculpt would take the capture of a pointer
      // the page has never seen and throw here. The read after this one
      // catches the sculpt either way.
    }
  }, d1Geom.best.press);
  if (!(await page.evaluate(() => sculpt === null))) {
    throw new Error("a second pointer's sculptor press on the ring's band started a sculpt under the held grip");
  }
  await page.evaluate((point) => {
    const cell = document.querySelector('.cell[data-cell="' + activeCell + '"]');
    const base = { bubbles: true, cancelable: true, pointerId: 12, pointerType: "touch", isPrimary: false };
    cell.dispatchEvent(new window.PointerEvent("pointermove", {
      ...base, buttons: 1, clientX: point.x - 60, clientY: point.y
    }));
    cell.dispatchEvent(new window.PointerEvent("pointerup", {
      ...base, button: 0, buttons: 0, clientX: point.x - 60, clientY: point.y
    }));
  }, d1Geom.best.press);
  await page.mouse.up();
  await settled(page);
  if ((await depth(page)) !== d1DepthAtGrip) {
    throw new Error("the unmoved grip drag or the refused sculptor press committed a history entry");
  }
  // A pan click on empty canvas clears the selection the row leaves, the
  // fitted view unmoved, so the undo and redo walk after this row starts
  // from no selection.
  await viewerAction(page.locator("#tool-pan"), "click");
  await click(page, [60, 12]);
  if (await page.evaluate(() => grip !== null || sculpt !== null || drag !== null)) {
    throw new Error("the selected ring row left a drag held");
  }
  // The lead ruling after review pass 9, D1: a held sculpt owns the page's
  // pointer input through one document-level capture-phase choke point, so
  // a second pointer's tap on a tool button, on the one-to-one view button
  // or on Remove mid-sculpt neither changes the tool, the view or the
  // marks, starts no drag or move, and the held drag still commits exactly
  // one history entry with no point outside the picture. The ring is
  // selected again by the reader's own pan click, so Remove has a mark to
  // refuse, and each tap rides a pointerdown and the click it would
  // produce from a pointer the page has never held. Columns (0028,0011)
  // and Rows (0028,0010) of PS3.3 C.7.6.3 fix the picture the push is
  // clamped to.
  await page.mouse.click(d1Geom.best.mid.x, d1Geom.best.mid.y);
  if ((await page.evaluate(() => selected)) !== d1RingUndone.id) {
    throw new Error("the toolbar row's pan click did not re-select the ring");
  }
  await viewerAction(page.locator("#tool-sculpt"), "click");
  const d1ToolDepthBefore = await depth(page);
  const d1ToolNotesBefore = await notesCount(page);
  await page.mouse.move(d1Geom.best.press.x, d1Geom.best.press.y);
  await page.mouse.down();
  const d1ToolSculpt = await page.evaluate(() => (sculpt ? { pointer: sculpt.pointer, tracking: sculpt.tracking } : null));
  if (!d1ToolSculpt) throw new Error("the toolbar row's press never held a sculpt drag");
  const d1ToolSpan = Math.hypot(d1Geom.best.mid.x - d1Geom.best.press.x, d1Geom.best.mid.y - d1Geom.best.press.y);
  const d1ToolOut = { x: (d1Geom.best.mid.x - d1Geom.best.press.x) / d1ToolSpan, y: (d1Geom.best.mid.y - d1Geom.best.press.y) / d1ToolSpan };
  for (const step of [1, 2, 3]) {
    await page.mouse.move(d1Geom.best.press.x + d1ToolOut.x * 3 * step, d1Geom.best.press.y + d1ToolOut.y * 3 * step);
  }
  const d1ToolView = await readView();
  const d1ToolTap = async (selector) => {
    await page.evaluate((name) => {
      const button = document.querySelector(name);
      const base = { bubbles: true, cancelable: true, pointerId: 13, pointerType: "touch", isPrimary: false };
      button.dispatchEvent(new window.PointerEvent("pointerdown", { ...base, button: 0, buttons: 1 }));
      button.dispatchEvent(new window.PointerEvent("pointerup", { ...base, button: 0, buttons: 0 }));
      button.dispatchEvent(new window.MouseEvent("click", { bubbles: true, cancelable: true }));
    }, selector);
  };
  await d1ToolTap("#tool-length");
  if ((await page.evaluate(() => tool)) !== "sculpt") {
    throw new Error("a second pointer's tap on a tool button changed the tool under the held sculpt");
  }
  await d1ToolTap("#one-to-one");
  if (JSON.stringify(await readView()) !== JSON.stringify(d1ToolView)) {
    throw new Error("a second pointer's tap on the one-to-one button moved the view under the held sculpt");
  }
  await d1ToolTap("#remove");
  if ((await notesCount(page)) !== d1ToolNotesBefore || (await page.evaluate(() => selected)) !== d1RingUndone.id) {
    throw new Error("a second pointer's tap on Remove changed the marks under the held sculpt");
  }
  if (await page.evaluate(() => drag !== null || move !== null)) {
    throw new Error("a second pointer's toolbar tap started a drag or a move under the held sculpt");
  }
  // The taps refused, the second pointer then presses the ring's band and
  // moves, and neither the held sculpt nor the marks read it.
  await page.evaluate(([x, y]) => {
    const cell = document.querySelector('.cell[data-cell="' + activeCell + '"]');
    const base = { bubbles: true, cancelable: true, pointerId: 14, pointerType: "touch", isPrimary: false };
    try {
      cell.dispatchEvent(new window.PointerEvent("pointerdown", { ...base, button: 0, buttons: 1, clientX: x, clientY: y }));
    } catch {
      // A press that replaced the held drag would take the capture of a
      // pointer the page has never seen and throw here. The reads after
      // this one catch the replacement either way.
    }
    cell.dispatchEvent(new window.PointerEvent("pointermove", { ...base, buttons: 1, clientX: x - 60, clientY: y }));
    cell.dispatchEvent(new window.PointerEvent("pointerup", { ...base, button: 0, buttons: 0, clientX: x - 60, clientY: y }));
  }, [d1Geom.best.press.x, d1Geom.best.press.y]);
  const d1ToolSculptAfter = await page.evaluate(() => (sculpt ? { pointer: sculpt.pointer, tracking: sculpt.tracking } : null));
  if (JSON.stringify(d1ToolSculptAfter) !== JSON.stringify(d1ToolSculpt)) {
    throw new Error("a second pointer's band press changed the held sculpt drag: " + JSON.stringify(d1ToolSculptAfter) + " after " + JSON.stringify(d1ToolSculpt));
  }
  if (await page.evaluate(() => drag !== null || move !== null)) {
    throw new Error("a second pointer's band press under the held sculpt started a drag or a move");
  }
  for (const step of [4, 5, 6]) {
    await page.mouse.move(d1Geom.best.press.x + d1ToolOut.x * 3 * step, d1Geom.best.press.y + d1ToolOut.y * 3 * step);
  }
  // The lead ruling after review pass 10, D1: a tap that starts under the
  // sculpt runs its click if the sculpt lifts first, because a touch's
  // click is dispatched at its touchend. The gate remembers each pointer
  // whose press it refused and refuses that pointer's pointerup and click
  // until its press resolves, whether or not the sculpt is still held by
  // then. Two touches press a tool button and the rotate button under the
  // still held sculpt, the sculpting mouse then lifts, and each touch then
  // lifts and clicks on its own button, which changes neither the tool,
  // the view, the marks nor the selection. Chrome's click is a PointerEvent
  // that carries the tapping pointer's id, so the refusal needs no
  // guessing. The ring's geometry reads against Columns (0028,0011) and
  // Rows (0028,0010) of PS3.3 C.7.6.3, the picture the pushes clamp to.
  const d1LiftView = await readView();
  await page.evaluate(() => {
    const base = { bubbles: true, cancelable: true, pointerType: "touch", isPrimary: false, button: 0, buttons: 1 };
    document.getElementById("tool-length").dispatchEvent(new window.PointerEvent("pointerdown", { ...base, pointerId: 20 }));
    document.getElementById("rotate").dispatchEvent(new window.PointerEvent("pointerdown", { ...base, pointerId: 21 }));
  });
  await page.mouse.up();
  await settled(page);
  // The commit the sculpt's own lift owes has landed, so the baseline the
  // lifts are judged against is read here, after the sculpt ended and
  // before either refused touch lifts.
  const d1LiftNotes = await notesCount(page);
  const d1LiftSelected = await page.evaluate(() => selected);
  await page.evaluate(() => {
    const base = { bubbles: true, cancelable: true, pointerType: "touch", isPrimary: false, button: 0, buttons: 0 };
    const length = document.getElementById("tool-length");
    length.dispatchEvent(new window.PointerEvent("pointerup", { ...base, pointerId: 20 }));
    length.dispatchEvent(new window.PointerEvent("click", { ...base, pointerId: 20 }));
  });
  if ((await page.evaluate(() => tool)) !== "sculpt") {
    throw new Error("a refused touch's click ran after the sculpt lifted first");
  }
  await page.evaluate(() => {
    const base = { bubbles: true, cancelable: true, pointerType: "touch", isPrimary: false, button: 0, buttons: 0 };
    const rotate = document.getElementById("rotate");
    rotate.dispatchEvent(new window.PointerEvent("pointerup", { ...base, pointerId: 21 }));
    rotate.dispatchEvent(new window.PointerEvent("click", { ...base, pointerId: 21 }));
  });
  if (JSON.stringify(await readView()) !== JSON.stringify(d1LiftView)) {
    throw new Error("a refused touch's click on rotate turned the view after the sculpt lifted first");
  }
  if ((await notesCount(page)) !== d1LiftNotes || (await page.evaluate(() => selected)) !== d1LiftSelected) {
    throw new Error("a refused touch's lift after the sculpt changed the marks or the selection");
  }
  await settled(page);
  const d1ToolDepthAfter = await depth(page);
  if (d1ToolDepthAfter !== d1ToolDepthBefore + 1) {
    throw new Error("the toolbar row's sculpt drag committed " + (d1ToolDepthAfter - d1ToolDepthBefore) + " history entries, not one");
  }
  const d1ToolRing = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(d1ToolRing.points) === JSON.stringify(d1RingUndone.points)) {
    throw new Error("the toolbar row's sculpt drag moved nothing, so the row proves nothing");
  }
  for (const point of d1ToolRing.points) {
    if (point.x < 0 || point.x > 128 || point.y < 0 || point.y > 96) {
      throw new Error("the toolbar row's sculpt drag left a point outside the picture: " + JSON.stringify(point));
    }
  }
  // The lead ruling after review pass 10, D2: while a sculpt is held the
  // page's controls outside the sculpting viewport take no pointer input
  // at all. A class on the document root sets pointer-events none on the
  // toolbar, the panels and every form control, so the frame scrubber's
  // range drag, which is the element's default action and which neither a
  // refused pointerdown nor a refused click cancels, cannot start. The
  // lead ruling after review pass 11, D1: the class is tied to the held
  // sculpt alone, so it lifts when the sculpt ends, whatever refused
  // pointers remain down. The scrubber's and the frame rate's input
  // handlers also
  // refuse a change while a sculpt is held, snapping the value back to the
  // displayed index and the saved play rate, as defence in depth. The row
  // holds a sculpt, touch-drags the scrubber through a real touch
  // sequence, then feeds both inputs a changed value, and reads the frame,
  // the selection, the committed ring and the history unchanged, and the
  // class on while the sculpt holds and off once the sculpt ends, even
  // with the refused touch still down. Columns (0028,0011) and Rows
  // (0028,0010) of PS3.3 C.7.6.3 fix the picture the ring's points are
  // read against.
  const d2HoldNotes = await notesCount(page);
  const d2HoldSelected = await page.evaluate(() => selected);
  const d2HoldRing = (await notesOf(page, "contour")).at(-1);
  const d2HoldDepth = await depth(page);
  const d2HoldFrame = await page.evaluate(() => activeViewport().viewIndex);
  const d2HoldPress = await page.evaluate(() => {
    const vp = activeViewport();
    const ring = (notes.get(noteKey(displayedImage(vp))) || []).find((item) => item.type === "contour");
    if (!ring) return null;
    const centroid = {
      x: ring.points.reduce((sum, point) => sum + point.x, 0) / ring.points.length,
      y: ring.points.reduce((sum, point) => sum + point.y, 0) / ring.points.length
    };
    let far = null;
    for (const point of ring.points) {
      const away = Math.hypot(point.x - centroid.x, point.y - centroid.y);
      if (away && (!far || away > far.away)) far = { point, away };
    }
    if (!far) return null;
    const press = imageToClient(vp, {
      x: far.point.x + (centroid.x - far.point.x) / far.away,
      y: far.point.y + (centroid.y - far.point.y) / far.away
    });
    return press ? [press.x, press.y] : null;
  });
  if (!d2HoldPress) throw new Error("the hold class row found no press point on the ring");
  await page.mouse.move(d2HoldPress[0], d2HoldPress[1]);
  await page.mouse.down();
  if (!(await page.evaluate(() => Boolean(sculpt)))) {
    throw new Error("the hold class row's press never held a sculpt drag");
  }
  const d2HoldScrub = await page.evaluate(() => {
    const node = document.getElementById("scrub");
    const rect = node.getBoundingClientRect();
    return { left: rect.left, right: rect.right, y: rect.top + rect.height / 2, max: Number(node.max) || 0 };
  });
  const d2HoldSession = await page.context().newCDPSession(page);
  const d2HoldRight = d2HoldFrame < d2HoldScrub.max;
  const d2HoldFrom = d2HoldRight ? d2HoldScrub.left + 4 : d2HoldScrub.right - 4;
  const d2HoldTo = d2HoldRight ? d2HoldScrub.right - 4 : d2HoldScrub.left + 4;
  await d2HoldSession.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x: d2HoldFrom, y: d2HoldScrub.y }] });
  for (let step = 1; step <= 6; step += 1) {
    await d2HoldSession.send("Input.dispatchTouchEvent", {
      type: "touchMove",
      touchPoints: [{ x: d2HoldFrom + ((d2HoldTo - d2HoldFrom) * step) / 6, y: d2HoldScrub.y }]
    });
  }
  await d2HoldSession.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  await settled(page);
  if ((await page.evaluate(() => activeViewport().viewIndex)) !== d2HoldFrame) {
    throw new Error("a touch drag across the scrubber changed the frame under the held sculpt");
  }
  if ((await page.evaluate(() => document.getElementById("scrub").value)) !== String(d2HoldFrame)) {
    throw new Error("the scrubber's value did not sit at the displayed frame after the refused drag");
  }
  await page.evaluate(() => {
    const node = document.getElementById("scrub");
    node.value = String(activeViewport().viewIndex) === node.max ? "0" : node.max;
    node.dispatchEvent(new Event("input", { bubbles: true }));
  });
  if ((await page.evaluate(() => activeViewport().viewIndex)) !== d2HoldFrame) {
    throw new Error("the scrubber's input handler changed the frame while a sculpt was held");
  }
  if ((await page.evaluate(() => document.getElementById("scrub").value)) !== String(d2HoldFrame)) {
    throw new Error("the scrubber's input handler did not snap its value back to the displayed frame");
  }
  await page.evaluate(() => {
    const node = document.getElementById("fps");
    node.value = "30";
    node.dispatchEvent(new Event("input", { bubbles: true }));
  });
  const d2HoldFps = await page.evaluate(() => ({ value: document.getElementById("fps").value, saved: String(prefs.values.cineFps) }));
  if (d2HoldFps.value !== d2HoldFps.saved) {
    throw new Error("the frame rate's input handler did not snap its value back while a sculpt was held: " + JSON.stringify(d2HoldFps));
  }
  if (!(await page.evaluate(() => document.documentElement.classList.contains("sculpt-hold")))) {
    throw new Error("a held sculpt put no hold class on the document root");
  }
  await page.evaluate(() => {
    document.querySelector(".toolbar").dispatchEvent(new window.PointerEvent("pointerdown", {
      bubbles: true, cancelable: true, pointerId: 22, pointerType: "touch", isPrimary: false,
      button: 0, buttons: 1
    }));
  });
  await page.mouse.up();
  await settled(page);
  // The lead ruling after review pass 11, D1: the class is tied to the
  // held sculpt alone, so it lifted when the sculpt ended, even though the
  // refused touch is still down. The touch's late pointerup is still
  // refused by the gate's memory and the class stays off.
  if (await page.evaluate(() => document.documentElement.classList.contains("sculpt-hold"))) {
    throw new Error("the hold class stayed on after the sculpt ended, with a refused pointer still down");
  }
  await page.evaluate(() => {
    document.querySelector(".toolbar").dispatchEvent(new window.PointerEvent("pointerup", {
      bubbles: true, cancelable: true, pointerId: 22, pointerType: "touch", isPrimary: false,
      button: 0, buttons: 0
    }));
  });
  if (await page.evaluate(() => document.documentElement.classList.contains("sculpt-hold"))) {
    throw new Error("the hold class came back after the refused pointer lifted");
  }
  if ((await depth(page)) !== d2HoldDepth) {
    throw new Error("the hold class row committed a history entry");
  }
  if ((await notesCount(page)) !== d2HoldNotes || (await page.evaluate(() => selected)) !== d2HoldSelected) {
    throw new Error("the hold class row changed the marks or the selection");
  }
  const d2HoldRingAfter = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(d2HoldRingAfter.points) !== JSON.stringify(d2HoldRing.points)) {
    throw new Error("the hold class row changed the ring's points");
  }
  // The lead ruling after review pass 11, D1, row one, as amended by the
  // lead ruling after review pass 12, S1: a refused mouse press that never
  // lifts, then the sculpt ends, then a mouse press and lift on a tool
  // button with no move first acts. The sculpt is held by a CDP touch
  // pressed one image px inside the pushed ring's farthest vertex from its
  // centroid, the press point the held drag starts from. A synthetic mouse
  // pointerdown on the toolbar is refused and its pointerup never arrives,
  // then the touch lifts and the sculpt ends. The hold class lifts with the
  // sculpt even though the refused mouse press never lifted. The real
  // mouse was moved over the length tool before the refused press, so the
  // later press and lift dispatch no move, and no buttons 0 pointermove
  // can clear the gate's memory: the only path that lets the click act is
  // the fresh press clear, a new pointerdown from the same pointer with no
  // sculpt held. Columns (0028,0011) and Rows (0028,0010) of PS3.3 C.7.6.3
  // fix the picture the press point is read against.
  const r12Session = await page.context().newCDPSession(page);
  const r12Press = await page.evaluate(() => {
    const vp = activeViewport();
    const ring = (notes.get(noteKey(displayedImage(vp))) || []).find((item) => item.type === "contour");
    if (!ring) return null;
    const centroid = {
      x: ring.points.reduce((sum, point) => sum + point.x, 0) / ring.points.length,
      y: ring.points.reduce((sum, point) => sum + point.y, 0) / ring.points.length
    };
    let far = null;
    for (const point of ring.points) {
      const away = Math.hypot(point.x - centroid.x, point.y - centroid.y);
      if (away && (!far || away > far.away)) far = { point, away };
    }
    if (!far) return null;
    const press = imageToClient(vp, {
      x: far.point.x + (centroid.x - far.point.x) / far.away,
      y: far.point.y + (centroid.y - far.point.y) / far.away
    });
    return press ? [press.x, press.y] : null;
  });
  if (!r12Press) throw new Error("the pass 11 ruling rows found no press point on the ring");
  const r12LengthBox = await page.locator("#tool-length").boundingBox();
  const r12LengthCentre = [r12LengthBox.x + r12LengthBox.width / 2, r12LengthBox.y + r12LengthBox.height / 2];
  // The mouse sits over the length tool before the refused press, so the
  // later press and lift need no move and cannot reach the buttons 0
  // clearing clause.
  await page.mouse.move(r12LengthCentre[0], r12LengthCentre[1]);
  await r12Session.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x: r12Press[0], y: r12Press[1], id: 7 }] });
  if (!(await page.evaluate(() => Boolean(sculpt) && document.documentElement.classList.contains("sculpt-hold")))) {
    throw new Error("the pass 11 first row's touch press never held a sculpt drag");
  }
  await page.evaluate(() => {
    document.querySelector(".toolbar").dispatchEvent(new window.PointerEvent("pointerdown", {
      bubbles: true, cancelable: true, pointerId: 1, pointerType: "mouse", isPrimary: true,
      button: 0, buttons: 1
    }));
  });
  await r12Session.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  await settled(page);
  if (await page.evaluate(() => document.documentElement.classList.contains("sculpt-hold"))) {
    throw new Error("the hold class stayed on after the sculpt ended, with a refused mouse press that never lifted");
  }
  // A mouse press and lift with no move first: no buttons 0 pointermove
  // runs before the press, so only the fresh press clear can let the
  // click act.
  await page.mouse.down();
  await page.mouse.up();
  if ((await page.evaluate(() => tool)) !== "length") {
    throw new Error("a mouse press and lift on the length tool did not act after the sculpt ended with a refused mouse press that never lifted");
  }
  await viewerAction(page.locator("#tool-sculpt"), "click");
  if ((await page.evaluate(() => tool)) !== "sculpt") {
    throw new Error("the pass 11 first row could not restore the sculptor tool");
  }
  // The lead ruling after review pass 11, D1, row two: a refused touch
  // that never lifts, then the sculpt ends, then the class is off and a
  // mouse click acts. The refused touch's pointer id never returns, so no
  // fresh press from that pointer ever proves the press over, and the
  // class being tied to the held sculpt alone is what leaves the controls
  // working. The touch sculpt is held as in the first row, the synthetic
  // touch pointerdown on the toolbar is refused and never lifted, the
  // touch lifts and the sculpt ends, the class is off, and a real mouse
  // click on the length tool acts. Columns (0028,0011) and Rows
  // (0028,0010) of PS3.3 C.7.6.3 fix the picture the press point is read
  // against.
  await r12Session.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x: r12Press[0], y: r12Press[1], id: 7 }] });
  if (!(await page.evaluate(() => Boolean(sculpt) && document.documentElement.classList.contains("sculpt-hold")))) {
    throw new Error("the pass 11 second row's touch press never held a sculpt drag");
  }
  await page.evaluate(() => {
    document.querySelector(".toolbar").dispatchEvent(new window.PointerEvent("pointerdown", {
      bubbles: true, cancelable: true, pointerId: 23, pointerType: "touch", isPrimary: false,
      button: 0, buttons: 1
    }));
  });
  await r12Session.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  await settled(page);
  if (await page.evaluate(() => document.documentElement.classList.contains("sculpt-hold"))) {
    throw new Error("the hold class stayed on after the sculpt ended, with a refused touch that never lifted");
  }
  await page.mouse.click(r12LengthCentre[0], r12LengthCentre[1]);
  if ((await page.evaluate(() => tool)) !== "length") {
    throw new Error("a mouse click on the length tool did not act after the sculpt ended with a refused touch that never lifted");
  }
  await viewerAction(page.locator("#tool-sculpt"), "click");
  if ((await page.evaluate(() => tool)) !== "sculpt") {
    throw new Error("the pass 11 second row could not restore the sculptor tool");
  }
  // The lead ruling after review pass 9, S1: the drag term of
  // sculptBegin's guard has its own row. Under the sculptor a mouse
  // button 2 press on empty canvas holds the profile's right mode, the
  // default profile's pan, and drives the view a short pan, and a second
  // pointer's sculptor press then reaches sculptBegin through
  // onPointerDown, whose guard refuses while a drag is held, so no sculpt
  // starts beside the held pan and the second pointer's press and move
  // move the view no further. The press point is read from the pushed
  // ring after the pan, one image px inside its farthest vertex from the
  // centroid, so a trimmed guard would find a target and start the
  // sculpt. Columns (0028,0011) and Rows (0028,0010) of PS3.3 C.7.6.3 fix
  // the picture the push is clamped to.
  const [d1DragX, d1DragY] = await client(page, 64, 48);
  await page.mouse.move(d1DragX, d1DragY);
  await page.mouse.down({ button: "right" });
  const d1DragHeld = await page.evaluate(() => (drag ? { id: drag.id, mode: drag.mode } : null));
  if (!d1DragHeld || d1DragHeld.mode !== "pan") {
    throw new Error("the drag term row's button 2 press never held a pan drag: " + JSON.stringify(d1DragHeld));
  }
  const d1DragViewHeld = await readView();
  await page.mouse.move(d1DragX - 12, d1DragY, { steps: 2 });
  const d1DragViewPanned = await readView();
  if (JSON.stringify(d1DragViewPanned) === JSON.stringify(d1DragViewHeld)) {
    throw new Error("the held pan drag moved the view not at all, so the row proves nothing");
  }
  const d1DragPress = await page.evaluate(() => {
    const vp = activeViewport();
    const ring = (notes.get(noteKey(displayedImage(vp))) || []).find((item) => item.type === "contour");
    if (!ring) return null;
    const centroid = {
      x: ring.points.reduce((sum, point) => sum + point.x, 0) / ring.points.length,
      y: ring.points.reduce((sum, point) => sum + point.y, 0) / ring.points.length
    };
    let far = null;
    for (const point of ring.points) {
      const away = Math.hypot(point.x - centroid.x, point.y - centroid.y);
      if (away && (!far || away > far.away)) far = { point, away };
    }
    if (!far) return null;
    const press = imageToClient(vp, {
      x: far.point.x + (centroid.x - far.point.x) / far.away,
      y: far.point.y + (centroid.y - far.point.y) / far.away
    });
    return press ? [press.x, press.y] : null;
  });
  if (!d1DragPress) throw new Error("the drag term row found no press point on the pushed ring");
  const d1DragDepthBefore = await depth(page);
  await page.evaluate(([x, y]) => {
    const cell = document.querySelector('.cell[data-cell="' + activeCell + '"]');
    try {
      cell.dispatchEvent(new window.PointerEvent("pointerdown", {
        bubbles: true, cancelable: true, pointerId: 15, pointerType: "touch", isPrimary: false,
        button: 0, buttons: 1, clientX: x, clientY: y
      }));
    } catch {
      // A press that started a sculpt would take the capture of a pointer
      // the page has never seen and throw here. The read after this one
      // catches the sculpt either way.
    }
  }, d1DragPress);
  if (!(await page.evaluate(() => sculpt === null))) {
    throw new Error("a second pointer's sculptor press started a sculpt under the held pan drag");
  }
  await page.evaluate(([x, y]) => {
    const cell = document.querySelector('.cell[data-cell="' + activeCell + '"]');
    const base = { bubbles: true, cancelable: true, pointerId: 15, pointerType: "touch", isPrimary: false };
    cell.dispatchEvent(new window.PointerEvent("pointermove", {
      ...base, buttons: 1, clientX: x - 60, clientY: y
    }));
    cell.dispatchEvent(new window.PointerEvent("pointerup", {
      ...base, button: 0, buttons: 0, clientX: x - 60, clientY: y
    }));
  }, d1DragPress);
  if (JSON.stringify(await readView()) !== JSON.stringify(d1DragViewPanned)) {
    throw new Error("a second pointer's press and move under the held pan drag moved the view");
  }
  await page.mouse.up({ button: "right" });
  if ((await depth(page)) !== d1DragDepthBefore) {
    throw new Error("the held pan drag or the refused sculptor press committed a history entry");
  }
  await viewerAction(page.locator("#reset"), "click");
  if (JSON.stringify(await readView()) !== JSON.stringify(d1DragViewHeld)) {
    throw new Error("the reset after the drag term row's pan did not restore the view it held");
  }
  // The lead ruling after review pass 9, S1: the move term gets its row
  // the same way. With a draw tool chosen, a second pointer's press on the
  // ring's band holds a move through bindShape, the tool then switches to
  // the sculptor through the toolbar, which no hold refuses because no
  // sculpt is held, and a third pointer's sculptor press on the band
  // reaches sculptBegin through bindShape, whose guard refuses while a
  // move is held, so no sculpt starts beside the held move, the ring's
  // points stay and nothing commits.
  const d1MoveDepthBefore = await depth(page);
  const d1MoveRing = (await notesOf(page, "contour")).at(-1);
  await viewerAction(page.locator("#tool-contour"), "click");
  await page.evaluate(([id, x, y]) => {
    const node = activeViewport().dom.ink.querySelector('[data-id="' + id + '"]');
    if (!node) throw new Error("the move term row found no ink node for the ring");
    try {
      node.dispatchEvent(new window.PointerEvent("pointerdown", {
        bubbles: true, cancelable: true, pointerId: 16, pointerType: "touch", isPrimary: false,
        button: 0, buttons: 1, clientX: x, clientY: y
      }));
    } catch {
      // A move takes the mark node's capture of a pointer the page has
      // never seen and throws here. The read after this one catches the
      // move either way.
    }
  }, [d1MoveRing.id, d1DragPress[0], d1DragPress[1]]);
  if (await page.evaluate(() => move === null)) {
    throw new Error("the move term row's band press never held a move");
  }
  await viewerAction(page.locator("#tool-sculpt"), "click");
  if ((await page.evaluate(() => tool)) !== "sculpt" || (await page.evaluate(() => move === null))) {
    throw new Error("the tool switch to the sculptor disturbed the held move");
  }
  await page.evaluate(([id, x, y]) => {
    const node = activeViewport().dom.ink.querySelector('[data-id="' + id + '"]');
    try {
      node.dispatchEvent(new window.PointerEvent("pointerdown", {
        bubbles: true, cancelable: true, pointerId: 17, pointerType: "touch", isPrimary: false,
        button: 0, buttons: 1, clientX: x, clientY: y
      }));
    } catch {
      // A press that started a sculpt would take the wrap's capture of a
      // pointer the page has never seen and throw here. The read after
      // this one catches the sculpt either way.
    }
  }, [d1MoveRing.id, d1DragPress[0], d1DragPress[1]]);
  if (!(await page.evaluate(() => sculpt === null))) {
    throw new Error("a second pointer's sculptor press on the band started a sculpt under the held move");
  }
  await page.evaluate(([id, x, y]) => {
    const node = activeViewport().dom.ink.querySelector('[data-id="' + id + '"]');
    const base = { bubbles: true, cancelable: true, pointerId: 17, pointerType: "touch", isPrimary: false };
    node.dispatchEvent(new window.PointerEvent("pointermove", { ...base, buttons: 1, clientX: x - 60, clientY: y }));
    node.dispatchEvent(new window.PointerEvent("pointerup", { ...base, button: 0, buttons: 0, clientX: x - 60, clientY: y }));
  }, [d1MoveRing.id, d1DragPress[0], d1DragPress[1]]);
  if (await page.evaluate(() => move === null)) {
    throw new Error("a second pointer's sculptor press on the band cleared the held move");
  }
  const d1MoveRingAfter = (await notesOf(page, "contour")).at(-1);
  if (JSON.stringify(d1MoveRingAfter.points) !== JSON.stringify(d1MoveRing.points)) {
    throw new Error("the held move or the refused sculptor press changed the ring's points");
  }
  // The move's own pointer lifts without having moved, and the unmoved
  // move and the refused sculptor press commit no history entry.
  await page.evaluate((id) => {
    const node = activeViewport().dom.ink.querySelector('[data-id="' + id + '"]');
    node.dispatchEvent(new window.PointerEvent("pointerup", {
      bubbles: true, cancelable: true, pointerId: 16, pointerType: "touch", isPrimary: false,
      button: 0, buttons: 0
    }));
  }, d1MoveRing.id);
  if ((await depth(page)) !== d1MoveDepthBefore) {
    throw new Error("the held move or the refused sculptor press committed a history entry");
  }
  // A pan click on empty canvas clears the selection these rows leave, the
  // fitted view restored, so the undo and redo walk after them starts from
  // no selection.
  await viewerAction(page.locator("#tool-pan"), "click");
  await click(page, [60, 12]);
  if (await page.evaluate(() => grip !== null || sculpt !== null || drag !== null || move !== null)) {
    throw new Error("the toolbar rows left a drag held");
  }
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
  await viewerAction(page.locator("#tool-spline"), "click");
  await click(page, [90, 30]);
  await viewerAction(page.locator("#undo-button"), "click");
  await page.waitForTimeout(150);
  if ((await depth(page)) !== before.undo) throw new Error("undo ran while a draft was open");
  await page.keyboard.press("Escape");
  // A live drag blocks the key and the button: hold a pan press, press
  // the chord, activate the undo button, release. F-284 review pass 2, S3:
  // the button press is the AC7 case, not only the chord. F-284 review
  // pass 2, S1: a pointer click on the button cannot observe the guard,
  // because the pan press captures the pointer and the click event fires
  // on the canvas, never on the button, so the row activates the button
  // through the keyboard, whose Enter fires the click event on the button
  // itself while the drag is open. Cutting the button handler's guard down
  // to the draft alone makes this red.
  await viewerAction(page.locator("#tool-pan"), "click");
  const [px, py] = await client(page, 90, 80);
  await page.mouse.move(px, py);
  await page.mouse.down();
  await page.mouse.move(px + 30, py, { steps: 3 });
  await undoKey(page);
  await viewerAction(page.locator("#undo-button"), "focus");
  await page.keyboard.press("Enter");
  await page.mouse.up();
  await page.waitForTimeout(150);
  if ((await depth(page)) !== before.undo) throw new Error("undo ran during a live drag");
  // The walk to the button panned the picture, the pan drag riding the
  // pointer the whole way, so Reset puts the fitted view back before the
  // walk draws.
  await viewerAction(page.locator("#reset"), "click");
  await page.waitForTimeout(150);
  // AC3's walk: draw a length, draw a rectangle, move the length's
  // handle, erase the rectangle.
  await viewerAction(page.locator("#tool-length"), "click");
  await drag(page, [15, 30], [15, 45]);
  await settled(page);
  await viewerAction(page.locator("#tool-rect"), "click");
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
  await viewerAction(page.locator("#tool-eraser"), "click");
  // The press 1.5 image px right of the rectangle's right edge, 7.9 client
  // px, inside the 10 px radius and off the six pixel hit stroke.
  await click(page, [111.5, 65]);
  await bounded("the AC3 walk's erase never took the rectangle", page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, before.notes + 1));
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
  // AC7, F-284 review pass 2, S3: the buttons undo and redo like the keys.
  // The undo button takes the re-applied handle move back to the drawn
  // points, the redo button re-applies it, both without a chord.
  await viewerAction(page.locator("#undo-button"), "click");
  await settled(page);
  const lengthUnbuttoned = (await notesOf(page, "length")).find((note) => Math.abs(note.points[0].x - 15) < 1);
  if (JSON.stringify(lengthUnbuttoned.points) !== JSON.stringify(lengthDrawn.points)) {
    throw new Error("the undo button did not undo like the key: " + JSON.stringify(lengthUnbuttoned.points));
  }
  await viewerAction(page.locator("#redo-button"), "click");
  await settled(page);
  const lengthRebuttoned = (await notesOf(page, "length")).find((note) => Math.abs(note.points[0].x - 15) < 1);
  if (JSON.stringify(lengthRebuttoned.points) !== JSON.stringify(lengthMoved.points)) {
    throw new Error("the redo button did not redo like the key: " + JSON.stringify(lengthRebuttoned.points));
  }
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
  await viewerAction(page.locator("#tool-probe"), "click");
  for (let index = 0; index < 51; index += 1) {
    await click(page, [6 + (index % 17) * 2, 2 + Math.floor(index / 17) * 3]);
  }
  await bounded("the cap walk never filled 50 entries", page.waitForFunction(() => annState.undo.length === 50));
  const capped = await depth(page);
  if (capped !== 50) throw new Error("51 changes held " + capped + " entries");
  for (let index = 0; index < 50; index += 1) {
    await undoKey(page);
  }
  await bounded("the undo walk never drained the stack", page.waitForFunction(() => annState.undo.length === 0));
  const left = await notesCount(page);
  // The oldest entry, the state after the first click's predecessors, was
  // dropped, so the walk stops at the first probe.
  if (left !== 1) throw new Error("the capped walk left " + left + " marks, not the first probe");
  seen.push("cap held 50 of 51");
  for (let index = 0; index < 50; index += 1) {
    await redoKey(page);
  }
  await bounded("the redo walk never drained the stack", page.waitForFunction(() => annState.redo.length === 0));
  // Drain the stack again, so the kinds row starts from a shallow history
  // and its own entries are the depth the row reads.
  for (let index = 0; index < 50; index += 1) {
    await undoKey(page);
  }
  await bounded("the undo walk never drained the stack", page.waitForFunction(() => annState.undo.length === 0));
}

// AC5. The undo record round-trips every page kind this fixture can draw.
export async function observeKinds(page, seen) {
  // A fresh open gives the walk an empty store, so undo reaches zero marks
  // and redo the full set, AC5's undo to empty and redo to full.
  await openSynthetic(page);
  const depthBefore = await depth(page);
  const countAtStart = await notesCount(page);
  await viewerAction(page.locator("#tool-angle"), "click");
  await drag(page, [70, 30], [80, 30]);
  await click(page, [80, 40]);
  await settled(page);
  // The first spline is a B-spline, the type input's own kind, with its
  // control points moved after the draw.
  await viewerAction(page.locator("#tool-spline"), "click");
  await page.evaluate(() => { document.getElementById("spline-type").value = "bspline"; });
  for (const at of [[30, 50], [40, 50], [40, 60], [30, 60]]) await click(page, at);
  await page.keyboard.press("Enter");
  await settled(page);
  await page.evaluate(() => { document.getElementById("spline-type").value = "cardinal"; document.getElementById("spline-scale").value = "0.7"; });
  for (const at of [[45, 50], [55, 50], [55, 60], [45, 60]]) await click(page, at);
  await page.keyboard.press("Enter");
  await settled(page);
  await page.evaluate(() => { document.getElementById("spline-type").value = "catmullrom"; });
  // The second colour takes the rectangle, the fourth the livewire.
  await viewerAction(page.locator('#swatches button[data-color="#3ee06a"]'), "click");
  await viewerAction(page.locator("#tool-rect"), "click");
  // The drag starts at the rectangle's lower right corner, so the stored
  // points run lower right to upper left, AC5's drawn order.
  await drag(page, [95, 45], [85, 35]);
  await settled(page);
  // The drawn state read back before the walk, so the round trip's
  // colour and size checks compare against a drawn note the commit
  // rebuild has already carried once.
  const drawnRectColour = await page.evaluate(() => {
    for (const [, list] of notes) for (const note of list) if (note.type === "rect") return note.color || null;
    return null;
  });
  if (drawnRectColour !== "#3ee06a") {
    throw new Error("the rectangle did not draw in the chosen colour: " + JSON.stringify(drawnRectColour));
  }
  await viewerAction(page.locator('#swatches button[data-color="#ff4fd8"]'), "click");
  await viewerAction(page.locator("#tool-livewire"), "click");
  await click(page, [60, 75]);
  await click(page, [70, 80]);
  await click(page, [65, 68]);
  await page.keyboard.press("Enter");
  await settled(page);
  await viewerAction(page.locator("#tool-length"), "click");
  await drag(page, [90, 30], [100, 30]);
  // The undo and the redo land before the /measure reply, AC5's length
  // read pre-reply, and the restored mark re-measures with its own reply.
  await undoKey(page);
  await redoKey(page);
  await settled(page);
  await viewerAction(page.locator("#tool-bidirectional"), "click");
  await drag(page, [20, 80], [40, 80]);
  await undoKey(page);
  await redoKey(page);
  await settled(page);
  await viewerAction(page.locator("#tool-height"), "click");
  await drag(page, [45, 75], [45, 82]);
  await settled(page);
  await viewerAction(page.locator("#tool-text"), "click");
  await viewerAction(page.locator('#size-row button[data-size="28"]'), "click");
  await click(page, [15, 88]);
  await page.keyboard.type("liver");
  await page.keyboard.press("Enter");
  await settled(page);
  const drawnTextSize = await page.evaluate(() => {
    for (const [, list] of notes) for (const note of list) if (note.type === "text") return note.size || null;
    return null;
  });
  if (drawnTextSize !== 28) {
    throw new Error("the text mark did not draw at the XL size: " + JSON.stringify(drawnTextSize));
  }
  // The splines' control points move after the draw, through the selection
  // grip with the length tool, so the moved points are what the round trip
  // must restore. The B-spline's ring runs inside its control polygon, so
  // the selection click reads a point off the drawn ring itself.
  await viewerAction(page.locator("#tool-length"), "click");
  const ringPoint = await page.evaluate(() => {
    for (const [, list] of notes) for (const note of list) {
      if (note.type === "spline" && note.splineType === "bspline" && note.result && Array.isArray(note.result.ring) && note.result.ring.length >= 2) {
        return { x: note.result.ring[0], y: note.result.ring[1] };
      }
    }
    return null;
  });
  if (!ringPoint) throw new Error("the B-spline's drawn ring was not readable for the selection click");
  await click(page, [ringPoint.x, ringPoint.y]);
  const [g1x, g1y] = await client(page, 40, 50);
  await page.mouse.move(g1x, g1y);
  await page.mouse.down();
  const [m1x, m1y] = await client(page, 43, 47);
  await page.mouse.move(m1x, m1y, { steps: 5 });
  await page.mouse.up();
  await settled(page);
  await click(page, [55, 50]);
  const [g2x, g2y] = await client(page, 55, 50);
  await page.mouse.move(g2x, g2y);
  await page.mouse.down();
  const [m2x, m2y] = await client(page, 52, 47);
  await page.mouse.move(m2x, m2y, { steps: 5 });
  await page.mouse.up();
  await settled(page);
  const drawn = await snapshot(page);
  const kinds = drawn.map((note) => note.type).sort();
  const want = ["angle", "bidirectional", "height", "length", "livewire", "rect", "spline", "spline", "text"].sort();
  if (JSON.stringify(kinds) !== JSON.stringify(want)) throw new Error("the kinds drew " + JSON.stringify(kinds));
  const cardinal = drawn.find((note) => note.type === "spline" && note.splineType === "cardinal:0.7");
  if (!cardinal) throw new Error("the Cardinal 0.7 spline did not draw");
  const bspline = drawn.find((note) => note.type === "spline" && note.splineType === "bspline");
  if (!bspline) throw new Error("the B-spline did not draw");
  // The control points moved: neither spline's ring is its drawn square.
  if (bspline.points.every((point, index) => point.x === [[30, 50], [40, 50], [40, 60], [30, 60]][index][0] && point.y === [[30, 50], [40, 50], [40, 60], [30, 60]][index][1])) {
    throw new Error("the B-spline's control points did not move");
  }
  const rect = drawn.find((note) => note.type === "rect");
  // The drag started at the lower right corner, and the page's own rect
  // draw stores the normalised box, finishDraft's normalBox, so the
  // record's as-drawn points are that box at full doubles, not the
  // document path's fround of it.
  if (!rect || !(rect.points[0].x < rect.points[1].x && rect.points[0].y < rect.points[1].y)) {
    throw new Error("the rectangle did not store its drawn box: " + JSON.stringify(rect && rect.points));
  }
  if (Math.abs(rect.points[0].x - 85) > 0.01 || Math.abs(rect.points[1].x - 95) > 0.01) {
    throw new Error("the rectangle's box is not the drag's: " + JSON.stringify(rect.points));
  }
  const livewire = drawn.find((note) => note.type === "livewire");
  if (!livewire || livewire.anchors.length !== 3) throw new Error("the livewire did not hold three anchors: " + JSON.stringify(livewire && livewire.anchors));
  const entries = await depth(page);
  if (countAtStart !== 0 || depthBefore !== 0) throw new Error("the kinds row did not start from an empty store");
  // Undo to empty: the walk takes every entry and leaves zero marks, and
  // the stack empties with them, AC5's undo to empty.
  for (let index = 0; index < entries; index += 1) await undoKey(page);
  try {
    await bounded("the kinds undo walk never emptied the marks", page.waitForFunction(() => {
      let count = 0;
      for (const [, list] of notes) count += list.length;
      return count === 0;
    }));
  } catch {
    const dump = await page.evaluate(() => {
      let count = 0;
      const types = {};
      for (const [, list] of notes) for (const note of list) { count += 1; types[note.type] = (types[note.type] || 0) + 1; }
      return { count, types, undo: annState.undo.length, redo: annState.redo.length };
    });
    throw new Error("the kinds walk stalled at " + JSON.stringify(dump) + ", wanted empty over " + entries + " entries");
  }
  if ((await depth(page)) !== 0) throw new Error("the walk to empty left entries");
  // Redo to full: every kind back, then the save case.
  for (let index = 0; index < entries; index += 1) await redoKey(page);
  await bounded("the kinds redo never rebuilt the drawn marks", page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, drawn.length));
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
  // AC5's save case: save the marks, undo to empty, redo to full, then
  // load the saved document over the page. The rebuilt notes keep the
  // saved report through the walk, so Load marks' replacement filter
  // recognises the page's own marks and no duplicate appears.
  const downloads = [];
  const onDownload = (download) => {
    const path = join(tmpdir(), "ocelli-f284-load-" + download.suggestedFilename());
    downloads.push(download.saveAs(path).then(() => path));
  };
  page.on("download", onDownload);
  await viewerAction(page.locator("#save-marks"), "click");
  await bounded("the kinds save never settled", page.waitForFunction(() => /^(Saved|Nothing|There)/u.test(document.getElementById("status").textContent || "")));
  const saved = await page.evaluate(() => document.getElementById("status").textContent);
  page.off("download", onDownload);
  if (!saved.startsWith("Saved")) throw new Error("the kinds save said " + JSON.stringify(saved));
  const paths = await Promise.all(downloads);
  if (!paths.length) throw new Error("the kinds save wrote no file");
  for (let index = 0; index < entries; index += 1) await undoKey(page);
  await bounded("the walk after the kinds save never emptied the marks", page.waitForFunction(() => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === 0;
  }));
  for (let index = 0; index < entries; index += 1) await redoKey(page);
  await bounded("the redo after the kinds save never rebuilt the drawn marks", page.waitForFunction((want) => {
    let count = 0;
    for (const [, list] of notes) count += list.length;
    return count === want;
  }, drawn.length));
  await page.locator("#marks-file").setInputFiles(paths);
  await bounded("the load's status line never settled", page.waitForFunction(() => /^(Read|Nothing|There|Open)/u.test(document.getElementById("status").textContent || "")));
  const afterLoad = await notesCount(page);
  if (afterLoad !== drawn.length) {
    throw new Error("the loaded document left " + afterLoad + " marks against the walked " + drawn.length + ", a duplicate");
  }
  seen.push("save, undo, redo and load left " + afterLoad + " marks with no duplicate");
  // F-284 review pass 2, S3. A recolour of a selected mark commits one
  // entry, AC3's recolour entry: the recolour undoes back to the loaded
  // colour and redoes to the chosen one, and the depth grows by exactly
  // one. Removing commitMarks from chooseColor leaves the recolour out of
  // the history and this fails at the depth.
  const rectNow = (await snapshot(page)).find((note) => note.type === "rect");
  if (!rectNow) throw new Error("the rectangle is not on the page for the recolour");
  const recolourDepth = await depth(page);
  await click(page, [90, 35]);
  await viewerAction(page.locator('#swatches button[data-color="#fff04d"]'), "click");
  await settled(page);
  const recoloured = (await snapshot(page)).find((note) => note.type === "rect");
  if (!recoloured || recoloured.color !== "#fff04d") {
    throw new Error("the selected rectangle did not take the chosen colour: " + JSON.stringify(recoloured && recoloured.color));
  }
  if ((await depth(page)) !== recolourDepth + 1) throw new Error("the recolour committed " + ((await depth(page)) - recolourDepth) + " entries, not one");
  await undoKey(page);
  await settled(page);
  const recolourUndone = (await snapshot(page)).find((note) => note.type === "rect");
  if (!recolourUndone || recolourUndone.color !== rectNow.color) {
    throw new Error("the recolour's undo did not restore the loaded colour: " + JSON.stringify(recolourUndone && recolourUndone.color));
  }
  await redoKey(page);
  await settled(page);
  const recolourRedone = (await snapshot(page)).find((note) => note.type === "rect");
  if (!recolourRedone || recolourRedone.color !== "#fff04d") {
    throw new Error("the recolour's redo did not re-apply the chosen colour: " + JSON.stringify(recolourRedone && recolourRedone.color));
  }
  seen.push("recolour committed one entry and undid to " + rectNow.color);
}

/** One grey 64 by 64 OT instance with isotropic Pixel Spacing, whole and
 * synthetic, for the ETDRS and history rows. `spacing` is the row and
 * column spacing pair, `omit` drops the SOP Class UID ("sopClass") or
 * both SOP Instance UIDs ("sopInstance") for the no-UID images AC5's round
 * trip rides, and `laterality` writes Image Laterality (0020,0062) CS, the
 * Image Plane module's side attribute, PS3.3 C.7.6.1, for the S1 row.
 * PS3.3 2026d C.7.6.2 for Pixel Spacing. */
function isotropicImage(uid, study, series, spacing = "0.5", omit = [], laterality = "") {
  const sop = "1.2.840.10008.5.1.4.1.1.7";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)),
    ...(omit.includes("sopInstance") ? [] : [shortEl(2, 3, "UI", text(uid, true))]),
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
    ...(omit.includes("sopClass") ? [] : [shortEl(8, 0x16, "UI", text(sop, true))]),
    ...(omit.includes("sopInstance") ? [] : [shortEl(8, 0x18, "UI", text(uid, true))]),
    shortEl(8, 0x60, "CS", text("OT")),
    shortEl(0x20, 0xd, "UI", text(study, true)), shortEl(0x20, 0xe, "UI", text(series, true)),
    ...(laterality ? [shortEl(0x20, 0x62, "CS", text(laterality, true))] : []),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text("MONOCHROME2")),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(64)),
    shortEl(0x28, 0x30, "DS", text(spacing + "\\" + spacing)),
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
    // Another series with its own isotropic spacing t, so the undo's
    // rebuilt grid can be read against a displayed image whose spacing
    // differs from the placement's s.
    writeFileSync(join(folder, "coarse.dcm"), isotropicImage("2.25.2843", "2.25.2844", "2.25.2845", "0.9"));
    await page.locator("#folder").setInputFiles(folder);
    await bounded("the folder never opened", page.waitForFunction(
      (want) => (document.getElementById("status").textContent || "").startsWith(want),
      "2 series.",
    ));
    await bounded("the first image never displayed", page.waitForFunction(() => {
      const vp = activeViewport();
      return Boolean(vp && vp.imageWidth && vp.scale);
    }));
    await viewerAction(page.locator("#tool-length"), "click");
    await drag(page, [10, 10], [10, 24]);
    await settled(page);
    const depthAfterLength = await depth(page);
    if (depthAfterLength !== 1) throw new Error("the length did not commit: depth " + depthAfterLength);
    await viewerAction(page.locator("#tool-etdrs"), "click");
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
    await viewerAction(page.locator("#tool-rect"), "click");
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
    // AC5's ETDRS round trip: one more undo leaves no grid, and the redo
    // brings it back with its rings and its stored row spacing.
    await undoKey(page);
    await settled(page);
    const emptied = await page.evaluate(() => {
      let grids = 0;
      let length = 0;
      for (const [, list] of notes) for (const note of list) {
        if (note.type === "etdrs") grids += 1;
        else if (note.type === "length") length += 1;
      }
      return { grids, length, undo: annState.undo.length };
    });
    if (emptied.grids !== 0 || emptied.length !== 1) throw new Error("the second undo left " + JSON.stringify(emptied));
    await redoKey(page);
    await settled(page);
    const roundTrip = await page.evaluate(() => {
      const found = [];
      for (const [, list] of notes) for (const note of list) if (note.type === "etdrs") {
        found.push({
          rowSpacing: note.rowSpacing || null,
          rings: (note.marks || []).map((ring) => ring.map((point) => ({ x: point.x, y: point.y })))
        });
      }
      return found;
    });
    if (roundTrip.length !== 1) throw new Error("the redo did not bring the grid back: " + roundTrip.length);
    if (roundTrip[0].rowSpacing !== 0.5) throw new Error("the round trip lost the row spacing: " + roundTrip[0].rowSpacing);
    if (JSON.stringify(roundTrip[0].rings) !== JSON.stringify(grids[0].rings)) throw new Error("the round trip lost the rings");
    // AC5's spacing case: erase the grid on the image with row spacing
    // s, show the other series' image with spacing t, and press Ctrl+Z.
    // The rebuilt rings come from the record's stored ETDRS ROW SPACING,
    // not from the displayed image.
    await redoKey(page);
    await settled(page);
    await viewerAction(page.locator("#tool-eraser"), "click");
    // The 3 mm ring at 0.5 mm per image px sits six image px right of the
    // centre, under the click.
    await click(page, [38, 32]);
    await bounded("the etdrs undo never emptied the grids", page.waitForFunction(() => {
      let grids = 0;
      for (const [, list] of notes) for (const note of list) if (note.type === "etdrs") grids += 1;
      return grids === 0;
    }));
    await page.locator("#series-list button").nth(1).click();
    await bounded("the study's image never showed", page.waitForFunction((want) => {
      const vp = activeViewport();
      const image = vp && typeof globalThis.displayedImage === "function" ? globalThis.displayedImage(vp) : null;
      return Boolean(vp && vp.imageWidth && vp.scale && image && (image.info || {}).studyUid === want);
    }, "2.25.2844"));
    await settled(page);
    await undoKey(page);
    await settled(page);
    const across = await page.evaluate(() => {
      const found = [];
      for (const [, list] of notes) for (const note of list) if (note.type === "etdrs") {
        found.push({
          rowSpacing: note.rowSpacing || null,
          rings: (note.marks || []).map((ring) => ring.map((point) => ({ x: point.x, y: point.y })))
        });
      }
      return found;
    });
    if (across.length !== 1) throw new Error("the undo across series did not restore the grid: " + across.length);
    if (across[0].rowSpacing !== 0.5) throw new Error("the rebuilt grid read the displayed image's spacing: " + across[0].rowSpacing);
    if (JSON.stringify(across[0].rings) !== JSON.stringify(grids[0].rings)) throw new Error("the rebuilt grid's rings differ from the placement's");
    seen.push("etdrs history kept the grid through one undo at row spacing " + grids[0].rowSpacing + ", round tripped it, and rebuilt it against a 0.9 mm display from its stored spacing");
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
  await viewerAction(page.locator("#tool-angle"), "click");
  await drag(page, [60, 20], [70, 20]);
  await click(page, [70, 30]);
  await settled(page);
  await viewerAction(page.locator("#tool-length"), "click");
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
  await viewerAction(page.locator("#save-marks"), "click");
  await bounded("the unsaved kind's save never settled", page.waitForFunction(() => /^(Saved|Nothing|There)/u.test(document.getElementById("status").textContent || "")));
  const saved = await page.evaluate(() => document.getElementById("status").textContent);
  if (!saved.includes("1 angle mark was not saved")) throw new Error("the save did not name the unsaved angle: " + JSON.stringify(saved));
  // The probe on the next slice commits there and rebuilds every image's
  // notes from the store, which is where the unsaved kind used to drop.
  await page.keyboard.press("ArrowDown");
  await bounded("the next image never showed", page.waitForFunction(() => Boolean(activeViewport() && activeViewport().viewIndex === 1)));
  await viewerAction(page.locator("#tool-probe"), "click");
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

// F-284 review pass 2, N3. An undo marks only the studies whose records
// the entry actually changed, so the next Save rewrites only those: two
// studies each save one file, a probe drawn and undone on the first study
// leaves the second study's document alone, and the second save writes
// one file. Marking every record's study would rewrite both.
export async function observeHistoryStudy(page, seen) {
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f284-"));
  try {
    writeFileSync(join(folder, "a1.dcm"), isotropicImage("2.25.2861", "2.25.2860", "2.25.2862"));
    writeFileSync(join(folder, "a2.dcm"), isotropicImage("2.25.2863", "2.25.2860", "2.25.2862"));
    writeFileSync(join(folder, "b1.dcm"), isotropicImage("2.25.2871", "2.25.2870", "2.25.2872"));
    writeFileSync(join(folder, "b2.dcm"), isotropicImage("2.25.2873", "2.25.2870", "2.25.2872"));
    await page.locator("#folder").setInputFiles(folder);
    await bounded("the folder never opened", page.waitForFunction(
      (want) => (document.getElementById("status").textContent || "").startsWith(want),
      "2 series.",
    ));
    await bounded("the first image never displayed", page.waitForFunction(() => {
      const vp = activeViewport();
      return Boolean(vp && vp.imageWidth && vp.scale);
    }));
    await viewerAction(page.locator("#tool-probe"), "click");
    await click(page, [20, 60]);
    await settled(page);
    await page.locator("#series-list button").nth(1).click();
    await bounded("the study's image never showed", page.waitForFunction((want) => {
      const vp = activeViewport();
      const image = vp && typeof globalThis.displayedImage === "function" ? globalThis.displayedImage(vp) : null;
      return Boolean(vp && vp.imageWidth && vp.scale && image && (image.info || {}).studyUid === want);
    }, "2.25.2870"));
    await settled(page);
    await click(page, [20, 60]);
    await settled(page);
    await viewerAction(page.locator("#save-marks"), "click");
    await bounded("the two study save never settled", page.waitForFunction(() => /^(Saved|Nothing|There)/u.test(document.getElementById("status").textContent || "")));
    const first = await page.evaluate(() => document.getElementById("status").textContent);
    if (!first.includes("in 2 files.")) throw new Error("the first save wrote " + JSON.stringify(first) + ", not one file per study");
    await page.locator("#series-list button").nth(0).click();
    await bounded("the study's image never showed", page.waitForFunction((want) => {
      const vp = activeViewport();
      const image = vp && typeof globalThis.displayedImage === "function" ? globalThis.displayedImage(vp) : null;
      return Boolean(vp && vp.imageWidth && vp.scale && image && (image.info || {}).studyUid === want);
    }, "2.25.2860"));
    await settled(page);
    await click(page, [40, 60]);
    await settled(page);
    const depthBefore = await depth(page);
    await undoKey(page);
    await settled(page);
    if ((await depth(page)) !== depthBefore - 1) throw new Error("the probe's undo did not walk one entry");
    await viewerAction(page.locator("#save-marks"), "click");
    await bounded("the save after the probe's undo never settled", page.waitForFunction(() => /^(Saved|Nothing|There)/u.test(document.getElementById("status").textContent || "")));
    const second = await page.evaluate(() => document.getElementById("status").textContent);
    if (!second.includes("in 1 file.")) throw new Error("the save after the undo wrote " + JSON.stringify(second) + ", not only the touched study's file");
    seen.push("history saved one study: " + JSON.stringify(second));
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

// F-284 review pass 2, S4, round 1's Load marks fix in readDocuments. The
// replacement filter's batch put touches every image it changed, emptied
// or partly emptied, so a partly replaced image's record is re-put with
// the replaced groups gone and no later rebuild resurrects them. One image
// holds a drawn length with no report and a loaded report's rectangle:
// loading the report's successor drops the rectangle and keeps the length,
// a part change, the load's undo restores both, and its redo must leave
// the length alone. Reverting the touched set to the emptied images only
// leaves the partly changed image's record stale, and the load's own
// rebuild then brings the replaced rectangle back, so the row goes red one
// step earlier than the redo, at the replacement's own check, the
// replacement did not drop the rectangle alone.
export async function observeReplacedPart(page, seen) {
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f284-"));
  const downloads = [];
  const onDownload = (download) => {
    const path = join(folder, "save-" + downloads.length + "-" + download.suggestedFilename());
    downloads.push(download.saveAs(path).then(() => path));
  };
  try {
    writeFileSync(join(folder, "a1.dcm"), isotropicImage("2.25.2881", "2.25.2880", "2.25.2882"));
    writeFileSync(join(folder, "a2.dcm"), isotropicImage("2.25.2883", "2.25.2880", "2.25.2882"));
    await page.locator("#folder").setInputFiles(folder);
    await bounded("the folder never opened", page.waitForFunction(
      (want) => (document.getElementById("status").textContent || "").startsWith(want),
      "1 series.",
    ));
    await bounded("the first image never displayed", page.waitForFunction(() => {
      const vp = activeViewport();
      return Boolean(vp && vp.imageWidth && vp.scale);
    }));
    // The rectangle is report P: drawn, saved, and undone away, so the
    // saved document holds it alone.
    await viewerAction(page.locator("#tool-rect"), "click");
    await drag(page, [10, 10], [20, 20]);
    await settled(page);
    page.on("download", onDownload);
    await viewerAction(page.locator("#save-marks"), "click");
    await bounded("the rectangle report's save never settled", page.waitForFunction(() => /^(Saved|Nothing|There)/u.test(document.getElementById("status").textContent || "")));
    await undoKey(page);
    await settled(page);
    // The probe is report Q's whole content: drawn on the second image and
    // saved, which names P as replaced.
    await page.keyboard.press("ArrowDown");
    await bounded("the next image never showed", page.waitForFunction(() => Boolean(activeViewport() && activeViewport().viewIndex === 1)));
    await viewerAction(page.locator("#tool-probe"), "click");
    await click(page, [20, 60]);
    await settled(page);
    await viewerAction(page.locator("#save-marks"), "click");
    await bounded("the probe report's save never settled", page.waitForFunction(() => /^(Saved|Nothing|There)/u.test(document.getElementById("status").textContent || "")));
    await undoKey(page);
    await settled(page);
    page.off("download", onDownload);
    const documents = await Promise.all(downloads);
    if (documents.length !== 2) throw new Error("the two saves wrote " + documents.length + " files, not 2");
    // Back on the first image, where the rectangle's report placed.
    await page.keyboard.press("ArrowUp");
    await bounded("the first image never showed", page.waitForFunction(() => Boolean(activeViewport() && activeViewport().viewIndex === 0)));
    // The drawn length has no report, so the replacement filter keeps it
    // while P's rectangle goes.
    await viewerAction(page.locator("#tool-length"), "click");
    await drag(page, [40, 20], [40, 35]);
    await settled(page);
    await page.locator("#marks-file").setInputFiles([documents[0]]);
    await bounded("the load's status line never settled", page.waitForFunction(() => /^(Read|Nothing|There|Open)/u.test(document.getElementById("status").textContent || "")));
    const withReport = await snapshot(page);
    if (withReport.length !== 2) throw new Error("the report load left " + withReport.length + " marks, not the length and the rectangle");
    const loadDepth = await depth(page);
    await page.locator("#marks-file").setInputFiles([documents[1]]);
    await bounded("the load's status line never settled", page.waitForFunction(() => /^(Read|Nothing|There|Open)/u.test(document.getElementById("status").textContent || "")));
    const partly = await snapshot(page);
    if (partly.length !== 2 || partly.some((note) => note.type === "rect")) {
      throw new Error("the replacement did not drop the rectangle alone: " + JSON.stringify(partly));
    }
    if ((await depth(page)) !== loadDepth + 1) throw new Error("the replacing load was not one entry");
    await undoKey(page);
    await settled(page);
    const restored = await snapshot(page);
    if (restored.length !== 2 || !restored.some((note) => note.type === "rect")) {
      throw new Error("the replacing load's undo did not restore the rectangle: " + JSON.stringify(restored));
    }
    await redoKey(page);
    await settled(page);
    const redone = await snapshot(page);
    if (redone.length !== 2 || redone.some((note) => note.type === "rect")) {
      throw new Error("the redo's rebuild resurrected the replaced rectangle: " + JSON.stringify(redone));
    }
    seen.push("partly replaced image kept the drawn length through the redo");
  } finally {
    page.off("download", onDownload);
    rmSync(folder, { recursive: true, force: true });
  }
}

// F-284 review pass 2, S1, AC5's two no-UID images. A mark on an image
// with no SOP Instance UID and no (0020,0052), and a mark on an image with
// a SOP Instance UID but no SOP Class UID, each draws, undoes and redoes
// with its drawn geometry, and the record's IMAGE child is omitted without
// either UID pair.
export async function observeNoUid(page, seen) {
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f284-"));
  try {
    writeFileSync(join(folder, "noinstance.dcm"), isotropicImage("", "2.25.2880", "2.25.2881", "0.5", ["sopInstance"]));
    writeFileSync(join(folder, "noclass.dcm"), isotropicImage("2.25.2883", "2.25.2880", "2.25.2881", "0.5", ["sopClass"]));
    await page.locator("#folder").setInputFiles(folder);
    await bounded("the folder never opened", page.waitForFunction(
      (want) => (document.getElementById("status").textContent || "").startsWith(want),
      "1 series.",
    ));
    await bounded("the first image never displayed", page.waitForFunction(() => {
      const vp = activeViewport();
      return Boolean(vp && vp.imageWidth && vp.scale);
    }));
    for (const [index, name, at] of [[0, "no SOP Instance UID", [14, 44]], [1, "no SOP Class UID", [30, 44]]]) {
      if (index > 0) {
        await page.keyboard.press("ArrowDown");
        await bounded("the next image never showed", page.waitForFunction(() => Boolean(activeViewport() && activeViewport().viewIndex === 1)));
      }
      await viewerAction(page.locator("#tool-length"), "click");
      await drag(page, [at[0] - 0, 30], at);
      await settled(page);
      const drawn = (await notesOf(page, "length")).find((note) => Math.abs(note.points[0].x - at[0]) < 0.01);
      if (!drawn) throw new Error("the length did not draw on the " + name + " image");
      await undoKey(page);
      await settled(page);
      const gone = (await notesOf(page, "length")).filter((note) => JSON.stringify(note.points) === JSON.stringify(drawn.points));
      if (gone.length) throw new Error("the undo left the length on the " + name + " image");
      await redoKey(page);
      await settled(page);
      const back = (await notesOf(page, "length")).find((note) => JSON.stringify(note.points) === JSON.stringify(drawn.points));
      if (!back) throw new Error("the redo did not restore the length on the " + name + " image");
    }
    seen.push("no-UID images round tripped their marks");
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

// F-284 completion audit S1. The history rebuild of a grid on an image that
// names a side keeps the side. The fixture writes Image Laterality (0020,0062)
// "L", PS3.3 C.7.6.1, on an isotropic 0.5 mm image, and the row undoes the
// grid away and redoes it, so the rebuilt note runs through the page's
// rebuild path, noteFromGroup. The rebuilt note's stored side must still be
// L and the readout must still name the temporal side: the readout point is
// 4 image px right of the centre, 4 * 0.5 mm = 2.0 mm out, which lies
// between the 1.5 mm inner and 3 mm outer rings, packages/core/src/marks.ts'
// ring constants through F-078, and Image Laterality L makes positive x the
// temporal side, marks.ts quadrantOf, so the region reads "outer temporal".
// Red if the rebuild drops the side: the readout then names the region
// without the nasal or temporal word, page.html's etdrsReadout refusal.
export async function observeEtdrsLaterality(page, seen) {
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f284-"));
  try {
    writeFileSync(join(folder, "left.dcm"), isotropicImage("2.25.2891", "2.25.2890", "2.25.2892", "0.5", [], "L"));
    await page.locator("#folder").setInputFiles(folder);
    await bounded("the laterality folder never opened", page.waitForFunction(
      (want) => (document.getElementById("status").textContent || "").startsWith(want),
      "1 series.",
    ));
    await bounded("the first image never displayed", page.waitForFunction(() => {
      const vp = activeViewport();
      return Boolean(vp && vp.imageWidth && vp.scale);
    }));
    await viewerAction(page.locator("#tool-etdrs"), "click");
    await click(page, [32, 32]);
    await settled(page);
    const placed = await page.evaluate(() => {
      for (const [, list] of notes) for (const note of list) if (note.type === "etdrs") {
        return { laterality: note.laterality || "", rings: note.marks ? note.marks.length : 0 };
      }
      return null;
    });
    if (!placed) throw new Error("the grid did not place on the L image");
    if (placed.laterality !== "L") throw new Error("the placed grid's side read " + JSON.stringify(placed.laterality) + ", not L");
    const before = await page.evaluate(() => etdrsReadout(activeViewport(), { x: 36, y: 32 }));
    if (before !== "outer temporal") throw new Error("the placed grid's readout read " + JSON.stringify(before) + ", not outer temporal");
    await undoKey(page);
    await settled(page);
    const undone = await page.evaluate(() => {
      let grids = 0;
      for (const [, list] of notes) for (const note of list) if (note.type === "etdrs") grids += 1;
      return grids;
    });
    if (undone !== 0) throw new Error("the undo left " + undone + " grids");
    await redoKey(page);
    await settled(page);
    const rebuilt = await page.evaluate(() => {
      for (const [, list] of notes) for (const note of list) if (note.type === "etdrs") {
        return { laterality: note.laterality || "", rings: note.marks ? note.marks.length : 0 };
      }
      return null;
    });
    if (!rebuilt) throw new Error("the redo did not rebuild the grid");
    if (rebuilt.laterality !== "L") throw new Error("the rebuilt grid's side read " + JSON.stringify(rebuilt.laterality) + ", not L");
    if (rebuilt.rings !== placed.rings) throw new Error("the rebuilt grid held " + rebuilt.rings + " rings, not " + placed.rings);
    const after = await page.evaluate(() => etdrsReadout(activeViewport(), { x: 36, y: 32 }));
    if (after !== "outer temporal") throw new Error("the rebuilt grid's readout read " + JSON.stringify(after) + ", not outer temporal");
    seen.push("etdrs rebuild kept the L side and named the temporal side");
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

// F-284 completion audit 2, N1. The rebuild reads the record's own image
// through imageForKey(key), never the displayed one, the property the
// dd1f9a1a fix established and the laterality row above cannot reach, that
// row displaying only the L image. The folder holds one series of two
// images, the first naming Image Laterality L, PS3.3 C.7.6.1, and the
// second R. The row places the grid on the L image, shows the R image in
// the cell, then undoes and redoes, so the history rebuilds the L image's
// grid while the R image is displayed. A rebuild that read the displayed
// image would rebuild the grid with the R side, and the stored side
// assertion below goes red.
export async function observeEtdrsRebuildSide(page, seen) {
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f284-"));
  try {
    writeFileSync(join(folder, "left.dcm"), isotropicImage("2.25.2901", "2.25.2900", "2.25.2902", "0.5", [], "L"));
    writeFileSync(join(folder, "right.dcm"), isotropicImage("2.25.2903", "2.25.2900", "2.25.2902", "0.5", [], "R"));
    await page.locator("#folder").setInputFiles(folder);
    await bounded("the two-side folder never opened", page.waitForFunction(
      (want) => (document.getElementById("status").textContent || "").startsWith(want),
      "1 series.",
    ));
    await bounded("the first image never displayed", page.waitForFunction(() => {
      const vp = activeViewport();
      return Boolean(vp && vp.imageWidth && vp.scale);
    }));
    await viewerAction(page.locator("#tool-etdrs"), "click");
    await click(page, [32, 32]);
    await settled(page);
    const placed = await page.evaluate(() => {
      for (const [, list] of notes) for (const note of list) if (note.type === "etdrs") {
        return { laterality: note.laterality || "" };
      }
      return null;
    });
    if (!placed) throw new Error("the grid did not place on the L image");
    if (placed.laterality !== "L") throw new Error("the placed grid's side read " + JSON.stringify(placed.laterality) + ", not L");
    // Show the R image, then rebuild the L image's grid under it.
    await page.keyboard.press("ArrowDown");
    await bounded("the R image never showed", page.waitForFunction(() => Boolean(activeViewport() && activeViewport().viewIndex === 1)));
    const shownSide = await page.evaluate(() => {
      const image = displayedImage(activeViewport());
      return image && image.info ? image.info.laterality : "";
    });
    if (shownSide !== "R") throw new Error("the displayed image's side read " + JSON.stringify(shownSide) + ", not R");
    await undoKey(page);
    await settled(page);
    const undone = await page.evaluate(() => {
      let grids = 0;
      for (const [, list] of notes) for (const note of list) if (note.type === "etdrs") grids += 1;
      return grids;
    });
    if (undone !== 0) throw new Error("the undo left " + undone + " grids");
    await redoKey(page);
    await settled(page);
    const rebuilt = await page.evaluate(() => {
      for (const [, list] of notes) for (const note of list) if (note.type === "etdrs") {
        return { laterality: note.laterality || "" };
      }
      return null;
    });
    if (!rebuilt) throw new Error("the redo did not rebuild the grid");
    if (rebuilt.laterality !== "L") throw new Error("the rebuilt grid's side read " + JSON.stringify(rebuilt.laterality) + ", not L, with the R image displayed");
    seen.push("etdrs rebuild read the record's own image, the L side kept with the R image displayed");
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

// F-284 completion audit AC3 (c). The Delete key, the Remove button, a text
// size change and a spline control point add and delete each push exactly
// one history entry. Every gesture's depth is read before and after, so a
// gesture that commits nothing or commits twice is red at its own delta.
export async function observeEntryKinds(page, seen) {
  await openSynthetic(page);
  // The Delete key. The drawn length selects itself, addNote's selection,
  // and Delete removes it through one entry, deleteSelected's commit.
  await viewerAction(page.locator("#tool-length"), "click");
  await drag(page, [50, 20], [50, 35]);
  await settled(page);
  const drawnPoints = (await notesOf(page, "length")).at(-1).points;
  const beforeDelete = await depth(page);
  await page.keyboard.press("Delete");
  await settled(page);
  if ((await depth(page)) !== beforeDelete + 1) throw new Error("the Delete key committed " + ((await depth(page)) - beforeDelete) + " entries, not one");
  if ((await notesOf(page, "length")).length) throw new Error("the Delete key left the length");
  await undoKey(page);
  await settled(page);
  const undeleted = (await notesOf(page, "length")).at(-1);
  if (!undeleted || JSON.stringify(undeleted.points) !== JSON.stringify(drawnPoints)) throw new Error("the Delete's undo did not restore the length");
  // The Remove button. The restored length is selected again through its
  // band, and the inspector's Remove button commits one entry.
  await click(page, [50, 27]);
  const beforeRemove = await depth(page);
  await viewerAction(page.locator("#remove"), "click");
  await settled(page);
  if ((await depth(page)) !== beforeRemove + 1) throw new Error("the Remove button committed " + ((await depth(page)) - beforeRemove) + " entries, not one");
  if ((await notesOf(page, "length")).length) throw new Error("the Remove button left the length");
  await undoKey(page);
  await settled(page);
  // The text size change. The drawn text mark keeps the selection, and
  // chooseSize's commit on a selected text mark is one entry. The size is
  // set to 15 first, because earlier rows leave the page's current size at
  // their own choice and the draw must store a known size. The size row
  // shows with the text tool active.
  await viewerAction(page.locator("#tool-text"), "click");
  await viewerAction(page.locator('#size-row button[data-size="15"]'), "click");
  await click(page, [15, 88]);
  await page.keyboard.type("spleen");
  await page.keyboard.press("Enter");
  await settled(page);
  const textDrawn = (await snapshot(page)).find((note) => note.type === "text");
  if (!textDrawn || textDrawn.size !== 15) throw new Error("the text mark did not draw at size 15: " + JSON.stringify(textDrawn && textDrawn.size));
  const beforeSize = await depth(page);
  await viewerAction(page.locator('#size-row button[data-size="28"]'), "click");
  await settled(page);
  const sized = (await snapshot(page)).find((note) => note.type === "text");
  if (!sized || sized.size !== 28) throw new Error("the text size change did not take: " + JSON.stringify(sized && sized.size));
  if ((await depth(page)) !== beforeSize + 1) throw new Error("the text size change committed " + ((await depth(page)) - beforeSize) + " entries, not one");
  await undoKey(page);
  await settled(page);
  const unsized = (await snapshot(page)).find((note) => note.type === "text");
  if (!unsized || unsized.size !== textDrawn.size) throw new Error("the size change's undo did not restore " + textDrawn.size + ": " + JSON.stringify(unsized && unsized.size));
  // The spline control point add and delete. The Catmull-Rom square's
  // evaluated ring bows above the control polygon and its top segment's
  // midpoint is (35, 28.75), the marks-tools suite's hand-computed click,
  // 1.57 screen px from the nearest ring vertex at this viewport's scale,
  // inside the gesture's six screen pixel acceptance,
  // packages/core/src/marks.ts' SPLINE_ADD_DISTANCE_PX.
  await viewerAction(page.locator("#tool-spline"), "click");
  await page.evaluate(() => { document.getElementById("spline-type").value = "catmullrom"; });
  for (const at of [[30, 30], [40, 30], [40, 40], [30, 40]]) await click(page, at);
  await page.keyboard.press("Enter");
  await settled(page);
  const splineBefore = (await notesOf(page, "spline")).at(-1);
  if (!splineBefore || splineBefore.points.length !== 4) throw new Error("the spline did not draw four control points: " + JSON.stringify(splineBefore && splineBefore.points.length));
  const beforeAdd = await depth(page);
  await page.keyboard.down("Shift");
  await click(page, [35, 28.75]);
  await page.keyboard.up("Shift");
  await settled(page);
  const added = (await notesOf(page, "spline")).at(-1);
  if (!added || added.points.length !== 5) throw new Error("the Shift click did not add a control point: " + JSON.stringify(added && added.points.length));
  if ((await depth(page)) !== beforeAdd + 1) throw new Error("the control point add committed " + ((await depth(page)) - beforeAdd) + " entries, not one");
  const beforeRemovePoint = await depth(page);
  const deleteChord = process.platform === "darwin" ? "Meta" : "Control";
  await page.keyboard.down(deleteChord);
  await click(page, [35, 28.75]);
  await page.keyboard.up(deleteChord);
  await settled(page);
  const removed = (await notesOf(page, "spline")).at(-1);
  if (!removed || removed.points.length !== 4) throw new Error("the chord click did not delete the control point: " + JSON.stringify(removed && removed.points.length));
  if ((await depth(page)) !== beforeRemovePoint + 1) throw new Error("the control point delete committed " + ((await depth(page)) - beforeRemovePoint) + " entries, not one");
  seen.push("entry kinds pushed one entry each for Delete, Remove, the text size change and the spline control point add and delete");
}

// F-284 completion audit AC3 (e). The history key and button sit behind the
// modal, the note input and the in-flight handle move guards. The walk is
// read at the depth, so an undo that ran behind a guard moves the depth and
// is red, and the handle move's own commit afterwards is exactly one entry.
export async function observeHistoryGuards(page, seen) {
  await openSynthetic(page);
  await viewerAction(page.locator("#tool-length"), "click");
  await drag(page, [50, 20], [50, 35]);
  await settled(page);
  const before = await depth(page);
  // The modal guard: the headers modal is open, so the chord does nothing.
  await viewerAction(page.locator("#headers"), "click");
  await bounded("the headers modal never opened", page.waitForFunction(() => !modal.hidden));
  await undoKey(page);
  await page.waitForTimeout(150);
  if ((await depth(page)) !== before) throw new Error("undo ran while the modal was open");
  await page.keyboard.press("Escape");
  await bounded("the headers modal never closed", page.waitForFunction(() => modal.hidden));
  // The note input guard: the text tool's input is open, so the chord does
  // nothing. The button is not driven here, because clicking it blurs the
  // input and the blur commits the typed note first, which is the commit
  // path and not the guard.
  await viewerAction(page.locator("#tool-text"), "click");
  await click(page, [15, 88]);
  await bounded("the note input never opened", page.waitForFunction(() => !noteInput.hidden));
  await undoKey(page);
  await page.waitForTimeout(150);
  if ((await depth(page)) !== before) throw new Error("undo ran while the note input was open");
  await page.keyboard.press("Escape");
  await bounded("the note input never closed", page.waitForFunction(() => noteInput.hidden));
  // The in-flight handle move guard: the length's end handle is held, so
  // the chord and the button do nothing until the release, and the release
  // commits exactly the move's one entry.
  await viewerAction(page.locator("#tool-length"), "click");
  await click(page, [50, 27]);
  const [hx, hy] = await client(page, 50, 35);
  await page.mouse.move(hx, hy);
  await page.mouse.down();
  const [tx, ty] = await client(page, 56, 35);
  await page.mouse.move(tx, ty, { steps: 4 });
  await undoKey(page);
  await viewerAction(page.locator("#undo-button"), "focus");
  await page.keyboard.press("Enter");
  await page.waitForTimeout(150);
  if ((await depth(page)) !== before) throw new Error("undo ran while a handle move was in flight");
  await page.mouse.up();
  await settled(page);
  if ((await depth(page)) !== before + 1) throw new Error("the handle move committed " + ((await depth(page)) - before) + " entries, not one");
  seen.push("history guards held the modal, the note input and the handle move");
}

// F-284 completion audit AC3 (b) and (d). A save that carries marks on two
// images and a key image loads as exactly one history entry through the
// batch put, and undoing that load restores the pre-load records while the
// key-image list stays, because the undo reverts records and never the
// page's own key-image set.
export async function observeLoadEntry(page, seen) {
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f284-"));
  const downloads = [];
  const onDownload = (download) => {
    const path = join(folder, "save-" + downloads.length + "-" + download.suggestedFilename());
    downloads.push(download.saveAs(path).then(() => path));
  };
  try {
    await openSynthetic(page);
    await viewerAction(page.locator("#tool-rect"), "click");
    await drag(page, [10, 10], [20, 20]);
    await settled(page);
    await page.keyboard.press("ArrowDown");
    await bounded("the next image never showed", page.waitForFunction(() => Boolean(activeViewport() && activeViewport().viewIndex === 1)));
    await viewerAction(page.locator("#tool-length"), "click");
    await drag(page, [10, 40], [10, 55]);
    await settled(page);
    // The key image flags the second image, so the save writes a Key
    // Object Selection beside the study's measurement document.
    await viewerAction(page.locator("#key-image"), "click");
    page.on("download", onDownload);
    await viewerAction(page.locator("#save-marks"), "click");
    await bounded("the two-image save never settled", page.waitForFunction(() => /^(Saved|Nothing|There)/u.test(document.getElementById("status").textContent || "")));
    const saved = await page.evaluate(() => document.getElementById("status").textContent);
    if (!saved.startsWith("Saved")) throw new Error("the two-image save said " + JSON.stringify(saved));
    // Undo the draws away and unflag the key image, so the load places
    // both marks and the key image into an empty page. Which assertion
    // carries the weight: the unflag premise below only runs its click
    // when the two undos left the flag standing, the real store's
    // behaviour, so a history apply that clears the key set skips the
    // click and reaches the load with an empty key set. The load's undo
    // assertion at the end is then the line that catches it, the key set
    // read right after that undo with the flag set by the load alone.
    await undoKey(page);
    await settled(page);
    await undoKey(page);
    await settled(page);
    const emptied = await notesCount(page);
    if (emptied !== 0) throw new Error("the two undos left " + emptied + " marks");
    if ((await page.evaluate(() => keyImages.size)) === 1) {
      await viewerAction(page.locator("#key-image"), "click");
    }
    const flagged = await page.evaluate(() => keyImages.size);
    if (flagged !== 0) throw new Error("the unflag left " + flagged + " key images");
    page.off("download", onDownload);
    const documents = await Promise.all(downloads);
    if (documents.length !== 2) throw new Error("the save wrote " + documents.length + " files, not the document and the key object selection");
    // The load: both images' records go into one batch put, one entry.
    const loadDepth = await depth(page);
    await page.locator("#marks-file").setInputFiles(documents);
    await bounded("the load's status line never settled", page.waitForFunction(() => /^(Read|Nothing|There|Open)/u.test(document.getElementById("status").textContent || "")));
    const loaded = await page.evaluate(() => {
      let marks = 0;
      for (const [, list] of notes) marks += list.length;
      return { marks, keys: keyImages.size };
    });
    if (loaded.marks !== 2) throw new Error("the load left " + loaded.marks + " marks, not the rectangle and the length");
    if (loaded.keys !== 1) throw new Error("the load left " + loaded.keys + " key images, not the flagged image");
    if ((await depth(page)) !== loadDepth + 1) throw new Error("the two-image load committed " + ((await depth(page)) - loadDepth) + " entries, not one");
    // The undo: the records go back to the pre-load emptiness, and the
    // key-image list stays.
    await undoKey(page);
    await settled(page);
    const undone = await page.evaluate(() => {
      let marks = 0;
      for (const [, list] of notes) marks += list.length;
      return { marks, keys: keyImages.size };
    });
    if (undone.marks !== 0) throw new Error("the load's undo left " + undone.marks + " marks");
    if (undone.keys !== 1) throw new Error("the load's undo reverted the key-image list: " + undone.keys);
    seen.push("load committed one entry over two images and the undo kept the key image");
  } finally {
    page.off("download", onDownload);
    rmSync(folder, { recursive: true, force: true });
  }
}

// F-284 completion audit AC3 (a). The three in-flight /measure reply cases.
// The suite holds the second /measure post of each case for three seconds
// through a Playwright route, so the first move's reply is still in flight
// across the erase and the undo: an erase aborts only the video requests,
// page.html's deleteSelected cancelling the video measurement alone. The
// late reply is addressed to the note id and revision the move's rebuild
// gave it, and the rebuilt notes of the undo take fresh ids from nextNote
// and revisions from the page-wide counter, so the late reply cannot match
// and the mark keeps its own measurement. The length golds are hand
// computed from the synthetic's Pixel Spacing "0.7\0.5", row 0.7 mm then
// column 0.5 mm, PS3.3 C.7.6.2: 15 rows is 10.5 mm, the move to five
// columns out is hypot(2.5, 10.5) = 10.79 mm and reads 10.8 mm, and five
// columns alone is 2.5 mm.
const MEASURE_LATE_MS = 3000;
const MEASURE_QUICK_MS = 150;

/** Hold the `late`th /measure post for MEASURE_LATE_MS, the rest for 150 ms. */
async function holdMeasure(page, late) {
  let count = 0;
  await page.route("**/measure", async (route) => {
    count += 1;
    await new Promise((resolve) => setTimeout(resolve, count === late ? MEASURE_LATE_MS : MEASURE_QUICK_MS));
    await route.continue();
  });
}

async function dropMeasure(page) {
  await page.unroute("**/measure");
}

export async function observeInflightReplies(page, seen) {
  await openSynthetic(page);
  /** The length notes whose first point sits within one image px of `x`. */
  const nearLengths = (x) => page.evaluate((want) => {
    const found = [];
    for (const [, list] of notes) for (const note of list) if (note.type === "length") {
      if (Math.abs(note.points[0].x - want) < 1) {
        found.push({
          id: note.id,
          points: note.points.map((point) => ({ x: point.x, y: point.y })),
          label: noteText(note)
        });
      }
    }
    return found;
  }, x);
  // Case 1: the undo while a reply is in flight. The route is installed
  // before the draw, so the held second post is the move's reply. The undo
  // restores the drawn geometry, and the restored mark shows its own
  // 10.5 mm, not the held move's 10.8 mm.
  await holdMeasure(page, 2);
  await viewerAction(page.locator("#tool-length"), "click");
  await drag(page, [15, 30], [15, 45]);
  try {
    await settled(page);
    const drawn = (await nearLengths(15)).at(-1);
    if (drawn.label !== "10.5 mm") throw new Error("the drawn length read " + JSON.stringify(drawn.label) + ", not 10.5 mm");
    const [hx, hy] = await client(page, 15, 45);
    const [tx, ty] = await client(page, 20, 45);
    await page.mouse.move(hx, hy);
    await page.mouse.down();
    await page.mouse.move(tx, ty, { steps: 4 });
    await page.mouse.up();
    await undoKey(page);
    await settled(page);
    const restored = (await nearLengths(15)).at(-1);
    if (!restored || JSON.stringify(restored.points) !== JSON.stringify(drawn.points)) {
      throw new Error("the undo during the in-flight reply did not restore the drawn length");
    }
    if (restored.label !== "10.5 mm") throw new Error("the restored mark showed " + JSON.stringify(restored.label) + ", not its own 10.5 mm");
    // Wait past the held reply's landing and read again: the dropped reply
    // must have left the label alone.
    await page.waitForTimeout(MEASURE_LATE_MS);
    const afterLate = (await nearLengths(15)).at(-1);
    if (!afterLate || afterLate.label !== "10.5 mm") throw new Error("the late reply moved the label to " + JSON.stringify(afterLate && afterLate.label));
    seen.push("in-flight reply dropped for the undo's restored mark");
  } finally {
    await dropMeasure(page);
  }
  // Case 2: draw, move, erase, undo, move again. The first move's reply is
  // held across the erase and the undo, and the second move's own reply is
  // correct, so the mark shows 2.5 mm and keeps it when the held reply
  // lands. The erase click sits 0.8 image px off the moved length's line,
  // about 4 client px, inside the ten screen pixel radius, AC1's route.
  await holdMeasure(page, 2);
  await viewerAction(page.locator("#tool-length"), "click");
  await drag(page, [40, 30], [40, 45]);
  try {
    await settled(page);
    const [hx, hy] = await client(page, 40, 45);
    const [m1x, m1y] = await client(page, 45, 45);
    await page.mouse.move(hx, hy);
    await page.mouse.down();
    await page.mouse.move(m1x, m1y, { steps: 4 });
    await page.mouse.up();
    // The erase while the move's reply is in flight.
    await viewerAction(page.locator("#tool-eraser"), "click");
    await click(page, [41.5, 37]);
    await bounded("the erase during the in-flight reply never took the length", page.waitForFunction(() => {
      let count = 0;
      for (const [, list] of notes) for (const note of list) if (note.type === "length" && Math.abs(note.points[0].x - 40) < 1) count += 1;
      return count === 0;
    }));
    await undoKey(page);
    await settled(page);
    // The undo restores the moved geometry, the case's premise.
    const restored = (await nearLengths(40)).at(-1);
    if (!restored || restored.label !== "10.8 mm") {
      throw new Error("the undo did not restore the moved length at 10.8 mm: " + JSON.stringify(restored && restored.label));
    }
    // Move it again.
    await viewerAction(page.locator("#tool-length"), "click");
    await click(page, [42, 37]);
    const [h2x, h2y] = await client(page, 45, 45);
    const [m2x, m2y] = await client(page, 45, 30);
    await page.mouse.move(h2x, h2y);
    await page.mouse.down();
    await page.mouse.move(m2x, m2y, { steps: 4 });
    await page.mouse.up();
    await settled(page);
    const moved = (await nearLengths(40)).at(-1);
    if (!moved || moved.label !== "2.5 mm") throw new Error("the second move read " + JSON.stringify(moved && moved.label) + ", not 2.5 mm");
    await page.waitForTimeout(MEASURE_LATE_MS);
    const afterLate = (await nearLengths(40)).at(-1);
    if (!afterLate || afterLate.label !== "2.5 mm") throw new Error("the first move's late reply moved the label to " + JSON.stringify(afterLate && afterLate.label));
    seen.push("in-flight reply dropped across the erase, the undo and the second move");
  } finally {
    await dropMeasure(page);
  }
  // Case 3: move the same length twice, erase it and undo. The rebuilt
  // note takes a fresh id from nextNote, its own reply lands first and is
  // correct, and the first move's stale reply, addressed to the erased
  // note's id, cannot match and is dropped.
  await holdMeasure(page, 2);
  await viewerAction(page.locator("#tool-length"), "click");
  await drag(page, [70, 30], [70, 45]);
  try {
    await settled(page);
    const [hx, hy] = await client(page, 70, 45);
    const [m1x, m1y] = await client(page, 75, 45);
    await page.mouse.move(hx, hy);
    await page.mouse.down();
    await page.mouse.move(m1x, m1y, { steps: 4 });
    await page.mouse.up();
    // The second press at the moved handle, which the first move's rebuild
    // still owns at the same geometry, then the move to (75, 30). No
    // settle between the moves: the first move's reply stays in flight.
    const [h2x, h2y] = await client(page, 75, 45);
    await page.mouse.move(h2x, h2y);
    await page.mouse.down();
    const [m2x, m2y] = await client(page, 75, 30);
    await page.mouse.move(m2x, m2y, { steps: 4 });
    await page.mouse.up();
    await settled(page);
    const erased = (await nearLengths(70)).at(-1);
    if (!erased || erased.label !== "2.5 mm") throw new Error("the twice moved length read " + JSON.stringify(erased && erased.label) + ", not 2.5 mm");
    await viewerAction(page.locator("#tool-eraser"), "click");
    await click(page, [72, 31]);
    await bounded("the erase never took the twice moved length", page.waitForFunction(() => {
      let count = 0;
      for (const [, list] of notes) for (const note of list) if (note.type === "length" && Math.abs(note.points[0].x - 70) < 1) count += 1;
      return count === 0;
    }));
    await undoKey(page);
    await settled(page);
    const rebuilt = (await nearLengths(70)).at(-1);
    if (!rebuilt || JSON.stringify(rebuilt.points) !== JSON.stringify(erased.points)) {
      throw new Error("the undo did not rebuild the twice moved length");
    }
    if (rebuilt.id === erased.id) throw new Error("the rebuilt note reused the erased note's id " + erased.id);
    if (rebuilt.label !== "2.5 mm") throw new Error("the rebuilt note showed " + JSON.stringify(rebuilt.label) + ", not its own 2.5 mm");
    await page.waitForTimeout(MEASURE_LATE_MS);
    const afterLate = (await nearLengths(70)).at(-1);
    if (!afterLate || afterLate.label !== "2.5 mm") throw new Error("the first move's stale reply moved the label to " + JSON.stringify(afterLate && afterLate.label));
    if (JSON.stringify(afterLate.points) !== JSON.stringify(erased.points)) throw new Error("the stale reply moved the points");
    seen.push("in-flight stale reply dropped for the rebuilt note's fresh id");
  } finally {
    await dropMeasure(page);
  }
  seen.push("in-flight replies dropped for the undo, the second move and the fresh id");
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
    await viewerAction(page.locator("#tool-length"), "click");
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
    await bounded("the chord undo refusal without the build never appeared", page.waitForFunction((want) => (document.getElementById("status").textContent || "").includes(want), UNDO_MISSING));
    if ((await notesCount(page)) !== 1) throw new Error("Ctrl+Z changed the marks without the build");
    await viewerAction(page.locator("#undo-button"), "click");
    await bounded("the button undo refusal without the build never appeared", page.waitForFunction((want) => (document.getElementById("status").textContent || "").includes(want), UNDO_MISSING));
    await viewerAction(page.locator("#redo-button"), "click");
    await bounded("the redo refusal without the build never appeared", page.waitForFunction((want) => (document.getElementById("status").textContent || "").includes(want), REDO_MISSING));
    await viewerAction(page.locator("#tool-eraser"), "click");
    await click(page, [30, 20]);
    await bounded("the eraser refusal without the build never appeared", page.waitForFunction((want) => (document.getElementById("status").textContent || "").includes(want), ERASER_MISSING));
    await viewerAction(page.locator("#tool-sculpt"), "click");
    await click(page, [30, 20]);
    await bounded("the sculptor refusal without the build never appeared", page.waitForFunction((want) => (document.getElementById("status").textContent || "").includes(want), SCULPT_MISSING));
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
    await viewerAction(page.locator("#tool-probe"), "click");
    await click(page, [64, 48]);
    await settled(page);
    const localMarks = await notesCount(page);
    if (localMarks !== 1) throw new Error("the local probe did not draw: " + localMarks);
    await page.locator("#source-dicomweb").click();
    await page.locator("#remote-list button", { hasText: REMOTE_STUDY }).click();
    await page.locator("#remote-list button", { hasText: REMOTE_SERIES }).click();
    await page.locator("#remote-list button", { hasText: REMOTE_INSTANCE }).click();
    await bounded("the remote fetch never validated", page.waitForFunction(() => (document.getElementById("remote-state").textContent || "").includes("fetched and validated")));
    await page.locator("#remote-display").click();
    await bounded("the remote display never showed", page.waitForFunction((want) => (document.getElementById("remote-state").textContent || "") === want, REMOTE_SHOWN));
    const seriesButton = page.locator("#series-list button").first();
    const seriesToggle = page.locator("#toggle-series");
    await seriesButton.press("[");
    if (await seriesButton.isVisible()) throw new Error("the local series list did not close");
    if (!(await seriesToggle.evaluate(node => node === document.activeElement))) {
      throw new Error("closing the local series list lost keyboard focus");
    }
    await seriesToggle.press("[");

    const browse = page.locator("#remote-browse-studies");
    await browse.press("[");
    if (await seriesButton.isVisible() ||
        !(await browse.evaluate(node => node === document.activeElement))) {
      throw new Error("closing the local series list moved focus from DICOMweb");
    }
    await browse.press("[");
    if (!(await seriesButton.isVisible())) throw new Error("the local series list did not reopen");

    const viewport = page.viewportSize();
    await page.setViewportSize({ ...viewport, width: 800 });
    if (!(await page.locator("#remote").isVisible())) throw new Error("the remote source panel is not visible");
    const canvasHit = await page.locator(".cell.active .remote-wrap canvas").evaluate((canvas) => {
      const { left, top, width, height } = canvas.getBoundingClientRect();
      return document.elementFromPoint(left + width / 2, top + height / 2) === canvas;
    });
    if (!canvasHit) throw new Error("the open remote source panel blocks the remote canvas center");
    await viewerAction(page.locator("#tool-eraser"), "click");
    await bounded("the remote eraser refusal never appeared", page.waitForFunction((want) => (document.getElementById("remote-state").textContent || "").includes(want), "eraser"));
    await page.setViewportSize(viewport);
    await viewerAction(page.locator("#tool-sculpt"), "click");
    await bounded("the remote sculptor refusal never appeared", page.waitForFunction((want) => (document.getElementById("remote-state").textContent || "").includes(want), "sculpt"));
    await undoKey(page);
    try {
      await bounded("the remote undo refusal never appeared", page.waitForFunction((want) => (document.getElementById("remote-state").textContent || "").includes(want), REMOTE_UNDO));
    } catch {
      const dump = await page.evaluate(() => ({
        remote: document.getElementById("remote-state").textContent,
        owns: remoteOwns(activeViewport()),
        status: document.getElementById("status").textContent.slice(0, 60)
      }));
      throw new Error("the remote undo key stalled at " + JSON.stringify(dump));
    }
    await viewerAction(page.locator("#undo-button"), "click");
    await bounded("the remote undo refusal never appeared", page.waitForFunction((want) => (document.getElementById("remote-state").textContent || "").includes(want), REMOTE_UNDO));
    // The redo button sits disabled on the empty redo stack, lead ruling 4,
    // so the redo refusal rides the chord, which no stack can disable.
    await redoKey(page);
    await bounded("the remote redo refusal never appeared", page.waitForFunction((want) => (document.getElementById("remote-state").textContent || "").includes(want), REMOTE_REDO));
    await page.locator("#remote-local").click();
    await bounded("the remote return never went idle", page.waitForFunction(() => (document.getElementById("remote-state").textContent || "").includes("idle")));
    const afterMarks = await notesCount(page);
    if (afterMarks !== localMarks) throw new Error("the remote refusals changed the local marks");
    seen.push("remote refusals named, local marks kept");
  } finally {
    await browser.close();
    if (server) await stopViewer(server.child);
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
  if (!seen.some((line) => line.startsWith("history saved one study"))) problems.push("the history study row did not run");
  if (!seen.some((line) => line.startsWith("partly replaced image kept"))) problems.push("the partly replaced row did not run");
  if (!seen.some((line) => line.startsWith("no-UID images round tripped"))) problems.push("the no-UID row did not run");
  if (!seen.some((line) => line.startsWith("etdrs rebuild kept"))) problems.push("the etdrs laterality row did not run");
  if (!seen.some((line) => line.startsWith("entry kinds pushed"))) problems.push("the entry kinds row did not run");
  if (!seen.some((line) => line.startsWith("history guards held"))) problems.push("the history guards row did not run");
  if (!seen.some((line) => line.startsWith("load committed one entry"))) problems.push("the load entry row did not run");
  if (!seen.some((line) => line.startsWith("in-flight reply dropped"))) problems.push("the in-flight undo and second move rows did not run");
  if (!seen.some((line) => line.startsWith("in-flight stale reply dropped"))) problems.push("the in-flight fresh id row did not run");
  if (!seen.some((line) => line.startsWith("in-flight replies dropped"))) problems.push("the in-flight row did not run");
  if (!seen.some((line) => line.startsWith("empty page history"))) problems.push("the before-open row did not run");
  if (!seen.some((line) => line.startsWith("absent build"))) problems.push("the absent build row did not run");
  if (!seen.some((line) => line.startsWith("remote refusals"))) problems.push("the remote row did not run");
  return problems;
}

// The gate reads this suite's exit code, so the process always leaves with
// the recorded one. The residual idle handles the runs leave, the keep-alive
// sockets of the fetches and the viewer mid-kill, would otherwise hold node
// open long after the verdict is known.
async function observeFolderUndoRedo(browser, server, receipt) {
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f284-folder-history-"));
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
  page.setDefaultTimeout(30000);
  try {
    writeFileSync(join(folder, "history.dcm"), isotropicImage("2.25.2861", "2.25.2860", "2.25.2862"));
    await page.goto(server.url);
    const [chooser] = await Promise.all([page.waitForEvent("filechooser"), page.locator("#source-folder").click()]);
    await chooser.setFiles(folder);
    await page.waitForFunction(() => {
      const vp = activeViewport(), image = vp?.paintedImage;
      return image?.file.name === "history.dcm" && vp.paintedRaster && annState && !annState.undo.length;
    });
    const states = [];
    const record = async name => {
      await settled(page);
      states.push(await observeUndoRedoState(page, name));
    };
    await record("open");
    await viewerAction(page.locator("#tool-length"), "click");
    await drag(page, [15, 20], [15, 37]);
    await record("length");
    await viewerAction(page.locator("#tool-rect"), "click");
    await drag(page, [41, 24], [52, 37]);
    await record("region");
    await click(page, [15, 28]);
    await drag(page, [15, 37], [23, 37]);
    await record("move");
    const eraser = await receipt.reach(page, eraseControl);
    await page.locator(eraseControl).click();
    await click(page, [52, 30]);
    await record("erase");
    await undoKey(page);
    await record("undo-erase-key");
    await undoKey(page);
    await record("undo-move-key");
    await redoKey(page);
    await record("redo-move-key");
    const undo = await receipt.reach(page, undoControl);
    await page.locator(undoControl).click();
    await record("undo-button");
    const redo = await receipt.reach(page, redoControl);
    await page.locator(redoControl).click();
    await record("redo-button");
    return receipt.packet({ actions: [undo, redo], states }, eraser);
  } finally {
    await page.close();
    rmSync(folder, { recursive: true, force: true });
  }
}

async function observeFolderSculpt(browser, server, runId, binary) {
  const { createFolderSculptReceipt, observeSculptMeasure, observeSculptState, sculptControl } = await import("./folder-sculpt-case-receipts.mjs");
  const folder = mkdtempSync(join(tmpdir(), "ocelli-f284-folder-sculpt-"));
  let page;
  try {
    writeFileSync(join(folder, "history.dcm"), isotropicImage("2.25.2861", "2.25.2860", "2.25.2862"));
    const receipt = await createFolderSculptReceipt(runId, binary, server.url);
    page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(30000);
    await page.goto(server.url);
    const folderAction = await receipt.reach(page, "#source-folder");
    const [chooser] = await Promise.all([page.waitForEvent("filechooser"), page.locator("#source-folder").click()]);
    await chooser.setFiles(folder);
    await page.waitForFunction(() => {
      const vp = activeViewport();
      return vp?.paintedImage?.file.name === "history.dcm" && vp.paintedRaster && annState && !annState.undo.length;
    });

    await viewerAction(page.locator("#tool-contour"), "click");
    const [x, y] = await client(page, 24, 24);
    await page.mouse.move(x, y);
    await page.mouse.down();
    for (const [a, b] of [[36, 24], [36, 36], [24, 36], [24, 24]]) {
      const point = await client(page, a, b);
      await page.mouse.move(...point, { steps: 4 });
    }
    await page.mouse.up();
    await settled(page);
    const before = await observeSculptState(page);
    const rasterBefore = JSON.parse(await canvasBytes(page));
    const action = await receipt.reach(page, sculptControl);
    await page.locator(sculptControl).click();

    // Start just inside the upper left corner and move across its top edge.
    // Base the press on the actual drawn vertex after browser rounding.
    const [left, top] = before.points[0];
    const measureUrl = new URL("/measure", server.url).href;
    const measured = page.waitForResponse(response => {
      if (response.url() !== measureUrl) return false;
      const measure = observeSculptMeasure(response, server.url);
      return measure.sameOrigin && measure.path === "/measure" && measure.method === "POST" &&
        measure.status === 200 && measure.held === before.owner.held && measure.frame === String(before.owner.frame) &&
        measure.shape === "freeform";
    });
    const [measure] = await Promise.all([measured, nudge(page, [left + 0.75, top + 1.5], [0, -1.4])]);
    await settled(page);
    const pushed = await observeSculptState(page);
    const rasterAfter = JSON.parse(await canvasBytes(page));
    await undoKey(page);
    await settled(page);
    const undone = await observeSculptState(page);
    await redoKey(page);
    await settled(page);
    const redone = await observeSculptState(page);
    await receipt.finish({ folderAction, action, before, pushed, undone, redone, rasterBefore, rasterAfter,
      measure: observeSculptMeasure(measure, server.url) });
  } finally {
    try { await page?.close(); }
    finally { rmSync(folder, { recursive: true, force: true }); }
  }
}

async function main() {
  const { chromium } = await loadPlaywright();
  const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  const binary = runId ? process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY : await ensureViewerBinary("release", true);
  if (runId && (!binary || process.argv.length !== 2)) throw new Error("named history needs the fixed default invocation");
  const server = await startViewer(binary);
  const seen = [];
  let packet;
  let failed = false;
  try {
    const browser = await chromium.launch({ headless: true });
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, acceptDownloads: true });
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
    await observeHistoryStudy(page, seen);
    await observeReplacedPart(page, seen);
    await observeNoUid(page, seen);
    await observeEtdrsLaterality(page, seen);
    await observeEtdrsRebuildSide(page, seen);
    await observeEntryKinds(page, seen);
    await observeHistoryGuards(page, seen);
    await observeLoadEntry(page, seen);
    await observeInflightReplies(page, seen);
    try {
      if (runId) {
        const receipt = await createUndoRedoReceipt(runId, binary, server.url);
        packet = await observeFolderUndoRedo(browser, server, receipt);
        await observeFolderSculpt(browser, server, runId, binary);
      }
    } finally {
      await browser.close();
    }
    await observeAbsentBuild(server.url, chromium, seen);
    await observeRemote(chromium, binary, seen);
    const problems = await problemsOf(seen);
    if (problems.length) {
      for (const problem of problems) console.error(problem);
      failed = true;
    } else {
      for (const line of seen) console.log(line);
      if (packet) console.log(packet);
      console.log("the eraser with its restored label, the sculptor, the undo and redo controls, the cap, the kind round trip with the save, load and recolour, the etdrs history and spacing, the unsaved kind, the history's study scope, the partly replaced load, the no-UID images, the etdrs laterality rebuild, the etdrs rebuild's own image, the entry kinds, the history guards, the one-entry load with its key images, the in-flight reply drops, the absent build and the remote refusals all behave as the plan states, and the drawn grey bytes are unchanged");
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
