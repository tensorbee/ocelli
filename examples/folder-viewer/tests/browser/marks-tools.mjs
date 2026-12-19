// F-263 phase 1's browser half in headless Chromium, against the synthetic
// study, 128 columns by 96 rows, Pixel Spacing "0.7\0.5" row then column,
// stored Hounsfield units with intercept -1024, window centre 40 and width
// 400 LINEAR, PS3.3 10.7.1.3 through C.7.6.2 and C.11.1.
//
//   buttons  the six new DRAW controls exist, carry no data-key until OQ3
//            is answered, and each names its sentence on the sentence line.
//   circle   a circle from the centre (64,48) to the rim (67,48): the world
//            radius is 3 columns * 0.5 mm = 1.5 mm, the area PI * 2.25 =
//            7.0685834705770345 mm2, and every sample inside is body at
//            40 HU, so the label reads the radius, the area and the
//            statistics in the reference's order. The drawn ellipse is the
//            reply's index-space ellipse, rx = 1.5 / 0.5 = 3 and
//            ry = 1.5 / 0.7 = 2.142857142857143.
//   height   (64,40) to (64,44) spans 4 rows of 0.7 mm, 2.8 mm, and the
//            diagonal pair (80,36) to (84,40) spans 4 rows too, so it
//            still answers 2.8 mm and not the length tool's hypot answer,
//            hypot(4 * 0.5, 4 * 0.7) = 3.44 mm, P1-AC2. The diagonal starts
//            away from the vertical height's grips at (64,40) and (64,44),
//            from the circle's centre and rim grips at (64,48) and (67,48),
//            from the circle's own ellipse and from the first height's
//            label. The label sits at the mark's midpoint plus 8 screen
//            px, so at this scale its glyphs span about x 65.5 to 75.5 and
//            y 38.2 to 41.4, and the old start (72,40) pressed the label,
//            whose group moves the mark on a draw tool. The observed run
//            confirms it: the vertical height ended at (68,44) to (68,48),
//            exactly the old drag's (+4,+4).
//   spline   four control points in a square, then Enter: the Catmull-Rom
//            ring is a closed polygon of 84 vertices, and its area is the
//            plan's 136.55335654039897 index pixels times 0.5 * 0.7 =
//            47.79367478913964 mm2, text 47.79 mm2. With the picker on
//            Linear the ring is the 4 control points and the area is
//            exactly 100 * 0.35 = 35 mm2.
//   gestures Shift click on the ring adds a control point and the
//            platform's delete chord, Cmd on macOS, N10, removes one, the
//            ring and statistics re-measured after each, P1-AC13.
//   livewire two anchors and Enter: the note holds the searched path and
//            its two anchors, and the drawn polygon closes last to first,
//            the straight closing chord, P1-AC16. The browser half reads
//            the drawn path's last point against the reply's own last
//            snapped anchor, so no searched cell follows it. The route
//            half pins the three-anchor path-mode request whose searched
//            route bends around an edge on the step-edge fixture,
//            examples/folder-viewer/tests/measure.rs, D8. The bend case's
//            own browser fixture stays with the coordinator's fixture
//            work.
//   etdrs    the anisotropic route study refuses with the plan's
//            anisotropic-pair reason, P1-AC5's refusal case. The
//            placement case, F-283 slice C, runs over an isotropic
//            0.5 mm synthetic built in the test and opened through the
//            local folder route: the circles are 1, 3 and 6 px in
//            radius, the spokes the diagonals from the central 0.5 mm
//            circle to the 3 mm circle, and the readout names central,
//            outer superior and outside, and the nasal or temporal side
//            from Image Laterality (0020,0062) first and Laterality
//            (0020,0060) second, PS3.3 C.7.6.1 and C.7.3.1, with
//            temporal at +x for L and -x for R, the face-on fundus
//            convention packages/core/src/marks.test.ts pins. The grid
//            refuses the detector-spaced and anisotropic fixtures.
//   probe    a press and drag shows the column and row, counted from 1,
//            with the modality value, and releases with no mark and no
//            ink, P1-AC6.
//   save     with the library build, a study holding an angle and a circle
//            saves the circle and names the angle's refusal, P1-AC8's
//            not-saved sentence. Without the library build the save says
//            so and keeps the marks, the F-213 pattern.
//
// The synthetic study is not a patient. The suite starts the viewer with
// OCELLI_PORT=0, reads the URL it prints and stops it by its PID, through
// tools/bench's pinned Playwright. `bin/ocelli.sh gate viewer-browser` runs
// it beside the other suites.

import { viewerAction } from "./viewer-tool.mjs";
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";

// The placement case reads the page's placed grid through the page's own
// bindings, inside page.evaluate callbacks, as its neighbours do.
/* global displayedImage, noteKey */
import { folderDragProbePacket, observeFolderDragProbe } from "./drag-probe-case-receipts.mjs";

export const SYNTHETIC_STATUS = "Synthetic study, not a patient. 1 series.";
// The angle refusal's words are the plan's own prescription: the not-saved
// sentence names the angle with the reason that no cited plain angle code
// exists (P1-AC8, OQ1), which the page renders as this sentence.
export const ANGLE_REFUSAL = "1 angle mark was not saved, because no cited plain angle measurement code exists.";
export const CIRCLE_SENTENCE = "Two points, centre then rim.";
// P1-AC6's readout: the column and row counted from 1 and the modality
// value with its unit. The page writes the "C n  R n" base the moment the
// move lands and appends the value when the batched /value reply arrives.
// The value rides `/value`'s "text", `format!("{value}")` on an f32,
// whose Display is the shortest round-trip text and never uses an
// exponent, so a frame whose slope is not 1 reads "40.5 HU" and the
// fraction is optional, review N4.
export const PROBE_READOUT = /^C \d+\s+R \d+\s+-?\d+(\.\d+)? HU\s*$/u;

function toolsProblems(seen) {
  const problems = [];
  for (const tool of ["circle", "height", "spline", "livewire", "etdrs", "dragprobe"]) {
    const button = seen.buttons.find((one) => one.id === "tool-" + tool);
    if (!button) problems.push(`no tool-${tool} button`);
    else if (button.dataKey !== null) problems.push(`tool-${tool} carries a data-key, ${button.dataKey}`);
    const sentence = seen.sentences[tool];
    if (!sentence || sentence.length < 20) problems.push(`tool-${tool} has no sentence`);
  }
  if (!String(seen.sentences.circle).includes("index-space ellipse")) problems.push("the circle sentence does not name the index-space ellipse");
  return problems;
}

function marksProblems(seen) {
  const problems = [];
  const circle = seen.held.find((mark) => mark.type === "circle");
  if (!circle) problems.push("no circle was drawn");
  else {
    if (!String(circle.text).startsWith("1.5 mm, 7.07 mm², mean 40.0 HU")) {
      problems.push(`the circle label reads ${JSON.stringify(circle.text)}`);
    }
    // The circle's radius does not snap. The plan attributes a snap to the
    // livewire click alone ("Click snaps, move preview does not snap", the
    // findMinNearby formula, D14) and builds the circle from "the world
    // radius is ocelli_geom::circle on the millimetre points" of the two
    // pointer points as clicked, and the base page's pointer image points
    // are equally unsnapped (its length drag records 10.000002479284205 to
    // 12.999997520715802). So the gold is compared within the client round
    // trip's bound: the drag's client coordinate passes through the
    // browser's single-precision event position, whose error is at most
    // half the f32 ulp there. Every client coordinate this suite uses lies
    // in [256, 1024), whose widest f32 band [512, 1024) has ulp 2^-14, so
    // |delta client| <= 2^-14 / 2 = 3.0517578125e-5 client px, and at the
    // viewport scale 5.2752976190476195 (1400 by 900) |delta image| <=
    // 3.0517578125e-5 / 5.2752976190476195 = 5.785e-6 image px. rx is the
    // column span itself, radius_mm = columns * 0.5 and rx = radius_mm /
    // 0.5, so |rx - 3| <= 5.785e-6, and ry repeats it through the 0.5/0.7
    // mm ratio, so |ry - 2.142857142857143| <= 4.132e-6. Both sit under the
    // 1e-5 this assertion uses, and the observed 4.959e-6 and 3.542e-6 sit
    // under their bounds. The same decision governs the rest of the suite:
    // a height's row span moves 2 * 5.785e-6 rows * 0.7 mm = 8.1e-6 mm,
    // which the "2.8 mm" text gold absorbs, and the spline and livewire
    // rows assert counts, whose 6 px gesture distances absorb it whole.
    if (!circle.rx || Math.abs(circle.rx - 3) > 1e-5 || Math.abs(circle.ry - 2.142857142857143) > 1e-5) {
      problems.push(`the circle drew rx ${circle.rx} ry ${circle.ry}, not the index ellipse 3 by 2.142857142857143`);
    }
  }
  const heights = seen.held.filter((mark) => mark.type === "height");
  if (heights.length !== 2) problems.push(`two heights were expected, ${heights.length} drawn`);
  for (const height of heights) {
    if (!String(height.text).startsWith("2.8 mm")) problems.push(`a height read ${JSON.stringify(height.text)}, not the row span 2.8 mm`);
  }
  const spline = seen.held.filter((mark) => mark.type === "spline");
  if (spline.length < 2) problems.push("the spline and the linear spline were not both drawn");
  else {
    if (!String(spline[0].text).includes("47.79 mm²")) problems.push(`the Catmull-Rom square read ${JSON.stringify(spline[0].text)}`);
    if (!String(spline[1].text).includes("35.00 mm²")) problems.push(`the Linear square read ${JSON.stringify(spline[1].text)}`);
    if (spline[0].ringLength !== 84) problems.push(`the Catmull-Rom ring drew ${spline[0].ringLength} vertices, not 84`);
    if (spline[1].ringLength !== 4) problems.push(`the Linear ring drew ${spline[1].ringLength} vertices, not the 4 control points`);
  }
  const gestures = seen.gestures;
  if (!gestures) problems.push("the spline gestures were not observed");
  else {
    if (gestures.afterAdd !== 5) problems.push(`the Shift click added nothing: ${gestures.afterAdd} control points`);
    if (gestures.afterDelete !== 4) problems.push(`the delete chord deleted nothing: ${gestures.afterDelete} control points`);
    // Review S3. The count alone is satisfied by an insertion into the
    // wrong segment, so the inserted point's index is asserted: the
    // click (35, 28.75) is the Catmull-Rom top segment's midpoint, the
    // evaluated segment between the control points (30,30) and (40,30),
    // so the insertion index is that segment plus one, 1, and the
    // inserted point is the click's own image point. The neighbours at
    // index 0 and 2 are the segment's own control points, so an
    // insertion at any other index moves one of them or the added point
    // away from the click. The tolerance is the client round trip's
    // bound derived at the circle row above, 5.785e-6 image px at this
    // scale, widened to 1e-4, still a ten-thousandth of the six screen
    // pixel acceptance and far under the one image px that separates
    // ring vertices.
    const near = (got, want) => Boolean(got) && Math.abs(got.x - want[0]) <= 1e-4 && Math.abs(got.y - want[1]) <= 1e-4;
    if (!near(gestures.added, [35, 28.75])) {
      problems.push(`the Shift click inserted ${JSON.stringify(gestures.added)} at index 1, not the clicked segment's midpoint (35, 28.75)`);
    }
    if (!near(gestures.before, [30, 30]) || !near(gestures.after, [40, 30])) {
      problems.push(`the inserted point's neighbours are ${JSON.stringify(gestures.before)} and ${JSON.stringify(gestures.after)}, not the clicked top segment's control points (30,30) and (40,30)`);
    }
    // The ring and statistics re-measure after each gesture, P1-AC13:
    // five control segments at 21 vertices, then four again.
    if (gestures.ringAfterAdd !== 105) problems.push(`the ring drew ${gestures.ringAfterAdd} vertices after the add, not the re-evaluated 105`);
    if (gestures.ringAfterDelete !== 84) problems.push(`the ring drew ${gestures.ringAfterDelete} vertices after the delete, not the re-evaluated 84`);
  }
  const livewire = seen.held.find((mark) => mark.type === "livewire");
  if (!livewire) problems.push("no livewire was drawn");
  else {
    if (livewire.points.length < 2) problems.push("the livewire path holds fewer than two points");
    // The note stores its anchors as the array finishClickDraft built,
    // page.html's "The livewire note carries its anchors", so the count
    // reads note.anchors.length, which marksOf records as anchors. The
    // anchorCount name this assertion once read exists nowhere.
    if (livewire.anchors !== 2) problems.push(`the livewire holds ${livewire.anchors} anchors, not 2`);
    // P1-AC16, D8's browser half: the drawn path ends at the reply's own
    // last snapped anchor, with no searched cell after it, so the ring
    // closes last to first along the straight chord the page draws.
    const last = livewire.points[livewire.points.length - 1];
    const lastAnchor = livewire.lastReplyAnchor;
    if (!lastAnchor) problems.push("the livewire reply names no anchors");
    else if (last.x !== lastAnchor.x || last.y !== lastAnchor.y) {
      problems.push(`the livewire path ends at (${last.x},${last.y}), not the last anchor's cell (${lastAnchor.x},${lastAnchor.y})`);
    }
  }
  // The plan prescribes the refusal's condition, "on an anisotropic pair"
  // (P1-AC5), and no sentence text, so the pin is the plan's own words in
  // the status, the spacing pair and the anisotropic reason, not the page's
  // full sentence.
  if (!/anisotropic/u.test(seen.etdrs) || !/spacing/u.test(seen.etdrs)) problems.push(`the ETDRS grid on the anisotropic synthetic said ${JSON.stringify(seen.etdrs)}`);
  const probe = seen.probe;
  if (!probe) problems.push("the drag probe was not observed");
  else {
    // P1-AC6's readout carries the index counted from 1 and the modality
    // value with its unit, so the HU value and its unit are part of the pin
    // beside the column and row.
    if (!PROBE_READOUT.test(probe.readout)) problems.push(`the drag probe readout read ${JSON.stringify(probe.readout)}`);
    if (probe.marksAfter !== probe.marksBefore) problems.push(`the drag probe kept a mark: ${probe.marksAfter} after ${probe.marksBefore} before`);
  }
  return problems;
}

function saveProblems(seen) {
  const problems = [];
  if (!seen.served) {
    if (!String(seen.saved).includes("library build")) problems.push(`without the library the save said ${JSON.stringify(seen.saved)}`);
    return problems;
  }
  // P1-AC8's save holds one of each new kind. This study holds one circle
  // and one angle, so exactly the circle is saved and the not-saved
  // sentence names only the angle, with the reason the plan prescribes
  // (OQ1) and the page renders as ANGLE_REFUSAL. The "Saved ... and ...
  // in ... file." grammar around those two facts is the status line's own.
  if (!String(seen.saved).startsWith("Saved 1 mark")) problems.push(`the save said ${JSON.stringify(seen.saved)}`);
  if (!String(seen.saved).includes(ANGLE_REFUSAL)) problems.push(`the save did not name the angle's refusal: ${JSON.stringify(seen.saved)}`);
  return problems;
}

function marksOf(page) {
  return page.evaluate(() => {
    const found = [];
    const ink = activeViewport().dom.ink;
    for (const [, list] of notes) {
      for (const note of list) {
        const group = ink.querySelector('g[data-id="' + note.id + '"]');
        const label = group ? group.querySelector("text.label") : null;
        const mark = {
          type: note.type,
          text: label ? label.textContent : "",
          points: note.points.map((point) => ({ x: point.x, y: point.y })),
          anchors: note.anchors ? note.anchors.length : null,
          // The reply's own anchors are flat page pixels, the snapped
          // cells. The last pair is the last anchor, which the D8 browser
          // half reads the last path point against.
          lastReplyAnchor: note.result && Array.isArray(note.result.anchors) && note.result.anchors.length >= 2
            ? {
                x: note.result.anchors[note.result.anchors.length - 2],
                y: note.result.anchors[note.result.anchors.length - 1],
              }
            : null,
          rx: null,
          ry: null,
          ringLength: null
        };
        // The ring a spline draws is the polygon inside its own group:
        // the reply's evaluated ring, the control polygon itself for
        // Linear. One ink-wide query reads the first spline's polygon
        // twice and leaves the second spline's count null.
        if (note.type === "spline" && group) {
          const polygon = group.querySelector("polygon");
          if (polygon) mark.ringLength = polygon.getAttribute("points").split(" ").length;
        }
        found.push(mark);
      }
    }
    const circle = ink.querySelector('g[data-id] ellipse');
    if (circle) {
      const drawn = found.find((mark) => mark.type === "circle");
      if (drawn) {
        drawn.rx = Number(circle.getAttribute("rx"));
        drawn.ry = Number(circle.getAttribute("ry"));
      }
    }
    const polygon = ink.querySelector('g[data-id] polygon');
    if (polygon) {
      const drawn = found.find((mark) => mark.type === "spline");
      if (drawn) drawn.ringLength = polygon.getAttribute("points").split(" ").length;
    }
    return found;
  });
}

async function client(page, x, y) {
  return page.evaluate(([px, py]) => {
    const at = imageToClient(activeViewport(), { x: px, y: py });
    return [at.x, at.y];
  }, [x, y]);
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

async function settled(page) {
  await page.waitForFunction(() => {
    for (const [, list] of notes) for (const note of list) if (note.pending) return false;
    return true;
  });
}

async function splinePoints(page) {
  return page.evaluate(() => {
    const found = [];
    for (const [, list] of notes) for (const note of list) if (note.type === "spline") found.push(note);
    return found[found.length - 1]?.points.length || 0;
  });
}

// The last spline note's control points and its drawn ring, the state
// the gesture assertions read: the count alone cannot tell an insertion
// into the clicked segment from one into any other, review S3.
async function splineState(page) {
  return page.evaluate(() => {
    const found = [];
    for (const [, list] of notes) for (const note of list) if (note.type === "spline") found.push(note);
    const note = found[found.length - 1];
    if (!note) return null;
    const group = activeViewport().dom.ink.querySelector('g[data-id="' + note.id + '"]');
    const polygon = group ? group.querySelector("polygon") : null;
    return {
      count: note.points.length,
      points: note.points.map((point) => ({ x: point.x, y: point.y })),
      ringLength: polygon ? polygon.getAttribute("points").split(" ").length : null,
    };
  });
}

async function openSynthetic(page) {
  await page.locator("#source-synthetic").click();
  await page.waitForFunction(
    (text) => (document.getElementById("status").textContent || "").startsWith(text),
    SYNTHETIC_STATUS,
  );
  await page.waitForFunction(() => {
    const vp = activeViewport();
    return Boolean(vp && vp.imageWidth && vp.scale);
  });
}

export async function observeTools(url, chromium) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(30000);
    await page.goto(url);
    await openSynthetic(page);
    const served = await page.evaluate(async () => (await window.fetch("/lib/ocelli-core/index.js")).ok);
    const buttons = await page.evaluate(() =>
      ["circle", "height", "spline", "livewire", "etdrs", "dragprobe"].map((tool) => {
        const button = document.getElementById("tool-" + tool);
        return { id: "tool-" + tool, dataKey: button ? button.getAttribute("data-key") : "missing" };
      }),
    );
    const seen = { served, buttons, sentences: {}, held: [] };
    for (const tool of ["circle", "height", "spline", "livewire", "etdrs", "dragprobe"]) {
      await viewerAction(page.locator("#tool-" + tool), "hover");
      seen.sentences[tool] = (await page.locator("#sentence").textContent()) || "";
    }
    // The circle.
    await viewerAction(page.locator("#tool-circle"), "click");
    await drag(page, [64, 48], [67, 48]);
    // The two heights, the vertical then the diagonal. The diagonal starts
    // at (80,36), away from the vertical height's grips, the circle's
    // grips and ellipse, and from the vertical height's own label, whose
    // glyphs span about x 65.5 to 75.5 and y 38.2 to 41.4 at this scale
    // (the header comment carries the derivation), so it draws a second
    // height instead of pressing the label and moving the first mark.
    await viewerAction(page.locator("#tool-height"), "click");
    await drag(page, [64, 40], [64, 44]);
    await drag(page, [80, 36], [84, 40]);
    // The Catmull-Rom square, then Enter.
    await viewerAction(page.locator("#tool-spline"), "click");
    for (const at of [[30, 30], [40, 30], [40, 40], [30, 40]]) await click(page, at);
    await page.keyboard.press("Enter");
    await settled(page);
    // The spline gestures on the one spline so far: a Shift click on the
    // ring between two control points adds one, and the platform's delete
    // chord, N10, on a control point removes it, the ring and statistics
    // re-measured after each, P1-AC13. The click must lie on the ring
    // within the gesture's acceptance, six screen pixels, which at this
    // scale is 6 / 5.2752976190476195 = 1.1374 image px. The Catmull-Rom
    // top segment bows above the control polygon: its midpoint is
    // (35, 28.75), so the old click (35,30) sat 1.25 image px, 6.59 screen
    // px, off the ring, and 1.2822 image px from the nearest ring vertex,
    // past the acceptance, and added nothing. The click at the midpoint
    // itself is 0.2975 image px, 1.57 screen px, from the nearest ring
    // vertex, inside the acceptance. It is also inside the mark's own hit
    // band, so the chord press reaches the gesture through the mark's
    // group, the path the page hands over.
    const splineCount = await splinePoints(page);
    if (splineCount > 0) {
      await page.keyboard.down("Shift");
      await click(page, [35, 28.75]);
      await page.keyboard.up("Shift");
      await settled(page);
      const afterAdd = await splineState(page);
      // N10: the delete chord is Cmd on macOS and Ctrl on Windows and
      // Linux, because macOS Ctrl click opens the context menu, and this
      // page maps Ctrl left to pan. The chord click removes the added
      // control point, so it is the added point (35, 28.75) itself:
      // distance 0 image px from it, inside the acceptance 6 /
      // 5.2752976190476195 = 1.1374 image px, and inside the radius
      // 3.5 screen px grip the selection paints over the added point
      // once the add re-renders the ink. The corner (30, 40) is also a
      // control point at distance 0, but deleting it leaves the ring
      // through (30,30), (35,28.75), (40,30), (40,40), which re-measures
      // 76.81126305397443 index px2 * 0.5 * 0.7 = 26.88 mm2, not the
      // 47.79 mm2 gold below, so the added point is the click. The area
      // is the exact rational 19917775/259308, the shoelace over the
      // four-point Catmull-Rom ring at 21 chords per segment, 84
      // vertices, recomputed by hand from the plan's transcribed bases.
      const deleteChord = process.platform === "darwin" ? "Meta" : "Control";
      await page.keyboard.down(deleteChord);
      await click(page, [35, 28.75]);
      await page.keyboard.up(deleteChord);
      await settled(page);
      const afterDelete = await splineState(page);
      seen.gestures = {
        afterAdd: afterAdd ? afterAdd.count : 0,
        afterDelete: afterDelete ? afterDelete.count : 0,
        // Review S3: the inserted point's index and position, and the
        // drawn ring's re-evaluation after each gesture.
        added: afterAdd && afterAdd.points[1] ? afterAdd.points[1] : null,
        before: afterAdd && afterAdd.points[0] ? afterAdd.points[0] : null,
        after: afterAdd && afterAdd.points[2] ? afterAdd.points[2] : null,
        ringAfterAdd: afterAdd ? afterAdd.ringLength : null,
        ringAfterDelete: afterDelete ? afterDelete.ringLength : null,
      };
    }
    // The Linear square through the picker: the ring is the 4 control
    // points and the area is the control polygon's.
    await page.evaluate(() => { document.getElementById("spline-type").value = "linear"; });
    for (const at of [[50, 30], [60, 30], [60, 40], [50, 40]]) await click(page, at);
    await page.keyboard.press("Enter");
    await settled(page);
    // The livewire, two anchors and Enter.
    await viewerAction(page.locator("#tool-livewire"), "click");
    await click(page, [60, 60]);
    await click(page, [70, 70]);
    await page.keyboard.press("Enter");
    await settled(page);
    seen.held = await marksOf(page);
    // The ETDRS refusal on the anisotropic synthetic.
    await viewerAction(page.locator("#tool-etdrs"), "click");
    await click(page, [64, 48]);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").length > 0);
    seen.etdrs = await page.evaluate(() => document.getElementById("status").textContent);
    // The drag probe: press, move, read, release.
    await viewerAction(page.locator("#tool-dragprobe"), "click");
    const [px, py] = await client(page, 69, 48);
    const marksBefore = (await marksOf(page)).length;
    await page.mouse.move(px, py);
    await page.mouse.down();
    await page.mouse.move(px + 20, py, { steps: 4 });
    // The page writes the "C n  R n" base into #cross-read, the element
    // the readout rides, the moment the move lands, and appends the HU
    // value when the batched /value reply arrives, so the read waits for
    // the reply instead of racing it, P1-AC6. The pattern is inlined
    // because waitForFunction's callback runs in the page, and mirrors
    // PROBE_READOUT above with the fraction admitted, review N4.
    await page.waitForFunction(() =>
      /^C \d+\s+R \d+\s+-?\d+(\.\d+)? HU\s*$/u.test(document.getElementById("cross-read").textContent || ""),
    );
    const probe = await page.evaluate(() => ({
      readout: document.getElementById("cross-read").textContent || "",
      marksBefore: 0,
      marksAfter: 0
    }));
    probe.marksBefore = marksBefore;
    await page.mouse.up();
    probe.marksAfter = (await marksOf(page)).length;
    seen.probe = probe;
    return seen;
  } finally {
    await browser.close();
  }
}

export async function observeSave(url, chromium) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, acceptDownloads: true });
    page.setDefaultTimeout(30000);
    page.on("download", (download) => { download.cancel().catch(() => {}); });
    await page.goto(url);
    await openSynthetic(page);
    const served = await page.evaluate(async () => (await window.fetch("/lib/ocelli-core/index.js")).ok);
    await viewerAction(page.locator("#tool-angle"), "click");
    await drag(page, [70, 30], [80, 30]);
    await click(page, [80, 40]);
    await viewerAction(page.locator("#tool-circle"), "click");
    await drag(page, [20, 60], [23, 60]);
    await viewerAction(page.locator("#save-marks"), "click");
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").match(/^(Saved|Saving|Nothing)/u));
    const saved = await page.evaluate(() => document.getElementById("status").textContent);
    return { served, saved };
  } finally {
    await browser.close();
  }
}

// ---------------------------------------------------------------------------
// F-283 slice C, AC10 and AC12. The isotropic placement fixture, built in
// the test and written to a scratch directory, never corpus data in git.
// Each case is one MONOCHROME2 Secondary Capture in a one-image series of
// its own, 64 columns by 48 rows, an ophthalmic-shaped landscape frame
// large enough that every offset the case reads at stays on the image.
// The isotropic cases carry Pixel Spacing "0.5\0.5", row spacing then
// column spacing, PS3.3 C.7.6.2, so the grid's circles are the
// reference's 1, 3 and 6 mm diameters at 0.5 / 0.5 = 1, 1.5 / 0.5 = 3 and
// 3 / 0.5 = 6 image px in radius. The laterality reading has three
// variants, Image Laterality (0020,0062) "L", Laterality (0020,0060) "R"
// with no (0020,0062), and neither, PS3.3 C.7.6.1 and C.7.3.1. The
// detector case carries Imager Pixel Spacing (0018,1164) alone, PS3.3
// C.7.6.16, which the calibration table answers with its detector row,
// and the anisotropic case carries Pixel Spacing "0.5\0.7".
const ETDRS_SOP_CLASS = "1.2.840.10008.5.1.4.1.1.7";

function etdrsU16(value) { const out = Buffer.alloc(2); out.writeUInt16LE(value); return out; }
function etdrsU32(value) { const out = Buffer.alloc(4); out.writeUInt32LE(value); return out; }
function etdrsText(value) {
  const bytes = Buffer.from(value, "ascii");
  return bytes.length % 2 ? Buffer.concat([bytes, Buffer.from(" ")]) : bytes;
}
function etdrsUid(value) {
  const bytes = Buffer.from(value, "ascii");
  return bytes.length % 2 ? Buffer.concat([bytes, Buffer.from([0])]) : bytes;
}

function etdrsSlice(spec) {
  const columns = 64, rows = 48;
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", etdrsUid(ETDRS_SOP_CLASS)),
    shortEl(2, 3, "UI", etdrsUid(spec.sop)),
    shortEl(2, 0x10, "UI", etdrsUid("1.2.840.10008.1.2.1")),
    shortEl(2, 0x12, "UI", etdrsUid("2.25.283")),
  ]);
  // Two stored values in row bands, so the automatic window has a span to
  // pool and the drawn frame is never a question in the placement case.
  const pixels = Buffer.alloc(columns * rows * 2);
  for (let y = 0; y < rows; y += 1) for (let x = 0; x < columns; x += 1) {
    pixels.writeUInt16LE(y < 24 ? 40 : 200, (y * columns + x) * 2);
  }
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", etdrsU32(meta.length)), meta,
    shortEl(8, 0x16, "UI", etdrsUid(ETDRS_SOP_CLASS)), shortEl(8, 0x18, "UI", etdrsUid(spec.sop)),
    shortEl(8, 0x60, "CS", etdrsText("OT")),
    shortEl(8, 0x103e, "LO", etdrsText(spec.name)),
    ...(spec.imagerSpacing ? [shortEl(0x18, 0x1164, "DS", etdrsText(spec.imagerSpacing))] : []),
    shortEl(0x20, 0xe, "UI", etdrsUid(spec.series)),
    shortEl(0x20, 0x11, "IS", etdrsText("1")), shortEl(0x20, 0x13, "IS", etdrsText("1")),
    ...(spec.laterality ? [shortEl(0x20, 0x60, "CS", etdrsText(spec.laterality))] : []),
    ...(spec.imageLaterality ? [shortEl(0x20, 0x62, "CS", etdrsText(spec.imageLaterality))] : []),
    shortEl(0x28, 2, "US", etdrsU16(1)), shortEl(0x28, 4, "CS", etdrsText("MONOCHROME2")),
    shortEl(0x28, 0x10, "US", etdrsU16(rows)), shortEl(0x28, 0x11, "US", etdrsU16(columns)),
    ...(spec.pixelSpacing ? [shortEl(0x28, 0x30, "DS", etdrsText(spec.pixelSpacing))] : []),
    shortEl(0x28, 0x100, "US", etdrsU16(16)), shortEl(0x28, 0x101, "US", etdrsU16(16)),
    shortEl(0x28, 0x102, "US", etdrsU16(15)), shortEl(0x28, 0x103, "US", etdrsU16(0)),
    shortEl(0x28, 0x1052, "DS", etdrsText("0")), shortEl(0x28, 0x1053, "DS", etdrsText("1")),
    longEl(0x7fe0, 0x10, "OW", pixels),
  ]);
}

// Five cases, five one-image series. The series description is the strip
// row's text the observer clicks, and it is also what the wait reads off
// the shown image's inspect info.
function writeEtdrsFixtures(scratch) {
  const cases = [
    { name: "etdrs-l", imageLaterality: "L", pixelSpacing: "0.5\\0.5" },
    { name: "etdrs-60-r", laterality: "R", pixelSpacing: "0.5\\0.5" },
    { name: "etdrs-no-side", pixelSpacing: "0.5\\0.5" },
    { name: "etdrs-detector", imagerSpacing: "0.5\\0.5" },
    { name: "etdrs-anisotropic", pixelSpacing: "0.5\\0.7" },
  ];
  cases.forEach((spec, index) => {
    writeFileSync(join(scratch, `${spec.name}.dcm`), etdrsSlice({
      sop: `2.25.28301${index}`, series: `2.25.28302${index}`, imageLaterality: spec.imageLaterality,
      laterality: spec.laterality, pixelSpacing: spec.pixelSpacing, imagerSpacing: spec.imagerSpacing,
      name: spec.name,
    }));
  });
  return scratch;
}

// The readout one image-space point names. The base "C n  R n" with the
// region is written synchronously on the move, the modality value rides a
// later reply, so the read returns the whole line and the assertions
// compare substrings.
async function etdrsReadout(page, at) {
  const [x, y] = await client(page, at[0], at[1]);
  await page.mouse.move(x, y);
  await page.waitForFunction(() => /^C \d+\s+R \d+/u.test(document.getElementById("cross-read").textContent || ""));
  return page.evaluate(() => (document.getElementById("cross-read").textContent || "").trim());
}

// One series' single image, opened through its strip row and waited for
// until it is the drawn image, so the placement below reads the facts of
// this image and never of the previous one.
async function openEtdrsSeries(page, name) {
  await page.locator("#series-list button").filter({ has: page.getByText(name, { exact: true }) }).click();
  await page.waitForFunction((want) => {
    const vp = activeViewport();
    const image = currentImage(vp);
    return Boolean(image && image.info && image.info.seriesDescription === want && vp.drawnKey === noteKey(image));
  }, name);
}

// The placed grid of the shown image, or null. The note holds the clicked
// centre and the library's display marks in image px.
async function etdrsGrid(page) {
  return page.evaluate(() => {
    const key = noteKey(displayedImage(activeViewport()));
    const grid = (notes.get(key) || []).find((note) => note.type === "etdrs");
    return grid ? {
      centre: { x: grid.points[0].x, y: grid.points[0].y },
      laterality: grid.laterality,
      marks: grid.marks,
    } : null;
  });
}

async function etdrsNotePlaced(page) {
  return page.evaluate(() => {
    const key = noteKey(displayedImage(activeViewport()));
    return (notes.get(key) || []).some((note) => note.type === "etdrs");
  });
}

async function placeEtdrsGrid(page, at) {
  await viewerAction(page.locator("#tool-etdrs"), "click");
  await click(page, at);
  await page.waitForFunction(() => {
    const key = noteKey(displayedImage(activeViewport()));
    return (notes.get(key) || []).some((note) => note.type === "etdrs");
  });
}

async function etdrsRefusal(page, at) {
  const before = await page.evaluate(() => document.getElementById("status").textContent);
  await viewerAction(page.locator("#tool-etdrs"), "click");
  await click(page, at);
  // A named wait: a grid that is not refused leaves the status unchanged,
  // so the row fails by its own name rather than through a bare timeout.
  const changed = await page.waitForFunction((previous) => document.getElementById("status").textContent !== previous,
    before, { timeout: 5000 }).then(() => true, () => false);
  if (!changed) throw new Error("the ETDRS grid was not refused: the status did not change");
  return page.evaluate(() => document.getElementById("status").textContent);
}

// The drawn marks against the hand computation. The grid is three closed
// circles and four diagonal spokes, the reference's 1, 3 and 6 mm
// diameters and 45, 135, 225 and 315 degree spokes from the central
// 0.5 mm circle's rim to the 3 mm circle's rim, F-263's N3. At 0.5 mm per
// px the radii are 1, 3 and 6 px, and the diagonal's unit is
// 0.7071067811865476, so each spoke runs from the centre plus or minus
// 0.7071067811865476 px to the centre plus or minus 6 * 0.7071067811865476
// = 4.242640687119286 px along both axes at once, in the image's own
// space with rows growing downward. A circle runs 32 chords and closes on
// its start, 33 points, the first at the centre plus its radius along x.
// The degree-derived cos and sin differ from Math.SQRT1_2 by at most one
// ulp, under 1e-15 even at radius 6, so the 1e-9 bound below leaves six
// orders of margin.
function etdrsGeometryProblems(grid) {
  if (!grid) return ["no grid was placed on the Image Laterality L image"];
  const problems = [];
  const centre = grid.centre;
  const at = (point, x, y, what) => {
    if (Math.abs(point.x - x) > 1e-9 || Math.abs(point.y - y) > 1e-9) {
      problems.push(`${what} drew (${point.x}, ${point.y}), not (${x}, ${y})`);
    }
  };
  if (!Array.isArray(grid.marks) || grid.marks.length !== 7) {
    return [`the grid drew ${JSON.stringify(grid.marks && grid.marks.length)} marks, not 3 circles and 4 spokes`];
  }
  [1, 3, 6].forEach((radius, index) => {
    const circle = grid.marks[index];
    if (!Array.isArray(circle) || circle.length !== 33) {
      problems.push(`the ${radius} px circle drew ${JSON.stringify(circle && circle.length)} points, not 33`);
      return;
    }
    for (const point of circle) {
      if (Math.abs(Math.hypot(point.x - centre.x, point.y - centre.y) - radius) > 1e-9) {
        problems.push(`the ${radius} px circle drew a point ${(Math.hypot(point.x - centre.x, point.y - centre.y)).toPrecision(12)} px from the centre`);
        break;
      }
    }
    at(circle[0], centre.x + radius, centre.y, `the ${radius} px circle's start`);
    const last = circle[circle.length - 1];
    if (last.x !== circle[0].x || last.y !== circle[0].y) problems.push(`the ${radius} px circle does not close on its start`);
  });
  const unit = Math.SQRT1_2;
  const spokes = [
    [[unit, unit], [6 * unit, 6 * unit]],
    [[-unit, unit], [-6 * unit, 6 * unit]],
    [[-unit, -unit], [-6 * unit, -6 * unit]],
    [[unit, -unit], [6 * unit, -6 * unit]],
  ];
  spokes.forEach(([inner, outer], index) => {
    const spoke = grid.marks[3 + index];
    if (!Array.isArray(spoke) || spoke.length !== 2) {
      problems.push(`spoke ${index} drew ${JSON.stringify(spoke && spoke.length)} points, not the rim to rim pair`);
      return;
    }
    at(spoke[0], centre.x + inner[0], centre.y + inner[1], `spoke ${index}'s inner end`);
    at(spoke[1], centre.x + outer[0], centre.y + outer[1], `spoke ${index}'s outer end`);
  });
  return problems;
}

// F-283 slice C, AC10 and AC12. The placement case: the grid places at
// 0.5 mm per pixel on the local folder route, the drawn marks are the
// reference's circles and diagonal spokes, the readout names central,
// outer superior and outside, and the nasal or temporal side names from
// Image Laterality (0020,0062) first and Laterality (0020,0060) second.
// The readout offsets, each a hand computation at 0.5 mm per px with the
// page's row-sign flip, F-263's N3, the page handing etdrsRegion -dyMm so
// a point above the centre reads superior, all from the centre placed at
// the image point (32, 24):
//   (32.8, 24) is 0.8 px = 0.4 mm right, radius 0.4 mm < 0.5 mm, central.
//   (32, 20) is 4 px = 2.0 mm up, dyMm -2.0 flips to +2.0, radius 2.0 mm
//     in [1.5, 3), outer superior.
//   (46, 24) is 14 px = 7 mm right, radius 7 mm >= 3 mm, outside.
//   (36, 24) is 4 px = 2.0 mm right, radius 2.0 mm in [1.5, 3) with
//     |dy| < |dx|, so the side names, outer temporal for L, outer nasal
//     for R, and the no-side refusal for neither.
async function observeEtdrsPlacement(url, chromium, directory, receipt) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(30000);
    await page.goto(url);
    const served = await page.evaluate(async () => (await window.fetch("/lib/ocelli-core/index.js")).ok);
    await page.locator("#folder").setInputFiles(directory);
    await page.waitForFunction(() => Boolean(activeViewport() && activeViewport().scale > 0));
    // The region readout rides the crosshair, so the toggle is switched on
    // once and stays on for every readout below.
    await viewerAction(page.locator("#toggle-cross"), "click");
    const centre = [32, 24];
    const seen = { served, cases: {} };
    const read = async (kind, label, at) => {
      const value = await etdrsReadout(page, at);
      if (receipt) await receipt.read(page, kind, label);
      return value;
    };
    await openEtdrsSeries(page, "etdrs-l");
    if (receipt) await receipt.before(page, "l");
    await placeEtdrsGrid(page, centre);
    seen.cases.l = {
      grid: await etdrsGrid(page),
      readouts: {
        central: await read("l", "central", [32.8, 24]),
        outerSuperior: await read("l", "outerSuperior", [32, 20]),
        outside: await read("l", "outside", [46, 24]),
        side: await read("l", "side", [36, 24]),
      },
    };
    if (receipt) await receipt.after(page, "l");
    await openEtdrsSeries(page, "etdrs-60-r");
    if (receipt) await receipt.before(page, "r");
    await placeEtdrsGrid(page, centre);
    seen.cases.r = { grid: await etdrsGrid(page), readouts: { side: await read("r", "side", [36, 24]) } };
    if (receipt) await receipt.after(page, "r");
    await openEtdrsSeries(page, "etdrs-no-side");
    if (receipt) await receipt.before(page, "none");
    await placeEtdrsGrid(page, centre);
    seen.cases.none = { grid: await etdrsGrid(page), readouts: { side: await read("none", "side", [36, 24]) } };
    if (receipt) await receipt.after(page, "none");
    await openEtdrsSeries(page, "etdrs-detector");
    if (receipt) await receipt.before(page, "detector");
    seen.cases.detector = { said: await etdrsRefusal(page, centre), gridPlaced: await etdrsNotePlaced(page) };
    if (receipt) await receipt.after(page, "detector");
    await openEtdrsSeries(page, "etdrs-anisotropic");
    if (receipt) await receipt.before(page, "anisotropic");
    seen.cases.anisotropic = { said: await etdrsRefusal(page, centre), gridPlaced: await etdrsNotePlaced(page) };
    if (receipt) await receipt.after(page, "anisotropic");
    return seen;
  } finally {
    await browser.close();
  }
}

export function etdrsPlacementProblems(seen) {
  if (!seen.served) return ["the library build was not served, so the grid cannot place"];
  const problems = [];
  const l = seen.cases.l, r = seen.cases.r, none = seen.cases.none;
  problems.push(...etdrsGeometryProblems(l.grid));
  // The stored laterality pins the read-second rule's page half: L from
  // (0020,0062), R from (0020,0060) when (0020,0062) is absent, and no
  // side when neither is present.
  for (const [name, grid, want] of [["Image Laterality L", l.grid, "L"], ["Laterality 0060 R", r.grid, "R"], ["no laterality tag", none.grid, ""]]) {
    if (!grid) problems.push(`no grid was placed on the ${name} image`);
    else if (grid.laterality !== want) problems.push(`the ${name} image stored laterality ${JSON.stringify(grid.laterality)}, not ${JSON.stringify(want)}`);
  }
  const readouts = [
    ["l", { central: "central", outerSuperior: "outer superior", outside: "outside", side: "outer temporal" }],
    ["r", { side: "outer nasal" }],
    ["none", { side: "outer, no nasal or temporal name without Image Laterality or Laterality" }],
  ];
  for (const [name, wants] of readouts) {
    for (const [key, want] of Object.entries(wants)) {
      const got = seen.cases[name].readouts[key];
      if (!got || !got.includes(want)) problems.push(`the ${name} readout ${key} read ${JSON.stringify(got)}, not ${JSON.stringify(want)}`);
    }
  }
  for (const [name, parts] of [["detector", ["uncalibrated", "detector"]], ["anisotropic", ["anisotropic", "spacing"]]]) {
    const said = seen.cases[name].said;
    for (const part of parts) {
      if (!said || !said.includes(part)) problems.push(`the ${name} case said ${JSON.stringify(said)}, not naming ${JSON.stringify(part)}`);
    }
    if (seen.cases[name].gridPlaced) problems.push(`the ${name} case placed a grid`);
  }
  return problems;
}

// A separate named page reuses the existing 64×48 isotropic etdrs-l file.
async function observeCircleRoi(url, chromium, folder, receipt) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(30000);
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await openEtdrsSeries(page, "etdrs-l");
    const readOwner = () => page.evaluate(() => {
      const vp = activeViewport(), image = currentImage(vp), canvas = vp.dom.cell.querySelector("canvas.view");
      return { source: !vp.remoteDisplayed && vp.mprMode === null && image.file instanceof window.File ? "local" : "other",
        file: filePosts.get(image.file), filename: image.file.name, generation: currentGeneration, viewport: vp.cell,
        frame: image.frame, series: image.info.seriesUid, shown: vp.paintedImage === image && vp.drawnKey === noteKey(image),
        visibleCanvas2d: canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) && Boolean(canvas.getContext("2d")),
        extent: [canvas.width, canvas.height] };
    });
    const before = await readOwner();
    await receipt.reach(page);
    await viewerAction(page.locator("#tool-circle"), "click");
    assert.equal(await page.locator("#tool-circle").evaluate(button => button.classList.contains("active")), true);
    const response = page.waitForResponse(reply => {
      const request = reply.request(), headers = request.headers();
      return reply.url() === new URL("/measure", url).href && request.method() === "POST" &&
        headers["x-ocelli-shape"] === "circle" && headers["x-ocelli-file"] === before.file;
    });
    const [reply] = await Promise.all([response, drag(page, [32, 24], [35, 24])]);
    await settled(page);
    const request = reply.request(), headers = request.headers();
    const native = { method: request.method(), path: new URL(reply.url()).pathname, status: reply.status(),
      file: headers["x-ocelli-file"], frame: headers["x-ocelli-frame"], shape: headers["x-ocelli-shape"],
      source: (await reply.allHeaders())["x-ocelli-source"], points: request.postData(), result: await reply.json() };
    const mark = await page.evaluate(() => {
      const vp = activeViewport(), image = displayedImage(vp);
      const list = notes.get(noteKey(image)) ?? [];
      const note = list.find(item => item.type === "circle");
      const group = note && vp.dom.ink.querySelector('g[data-id="' + note.id + '"]');
      const ellipse = group?.querySelector("ellipse");
      const label = group?.querySelector("text.label");
      return { count: list.length, type: note?.type, pending: Boolean(note?.pending), error: note?.error || "",
        visible: Boolean(ellipse?.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) &&
          label?.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) &&
          ellipse.getBoundingClientRect().width > 0 && ellipse.getBoundingClientRect().height > 0),
        ellipse: ellipse ? ["cx", "cy", "rx", "ry"].map(key => Number(ellipse.getAttribute(key))) : null,
        label: label?.textContent, result: note?.result };
    });
    receipt.settle({ before, after: await readOwner(), native, mark });
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
}

async function main() {
  const { chromium } = await loadPlaywright();
  const probeRun = process.env.OCELLI_WORKFLOW_DRAG_PROBE_RUN;
  const runId = process.env.OCELLI_WORKFLOW_ETDRS_RUN;
  const circleRun = process.env.OCELLI_WORKFLOW_CIRCLE_ROI_RUN;
  const namedRun = probeRun || runId || circleRun;
  const binary = namedRun ? process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY : await ensureViewerBinary("release", true);
  if (namedRun && (!binary || process.argv.length !== 2)) throw new Error("named measurements need the pinned standing viewer");
  const named = runId && await import("./etdrs-case-receipts.mjs");
  const server = await startViewer(binary);
  const scratch = mkdtempSync(join(tmpdir(), "ocelli-etdrs-"));
  try {
    const seen = await observeTools(server.url, chromium);
    const saving = await observeSave(server.url, chromium);
    const folder = writeEtdrsFixtures(scratch);
    const receipt = named && await named.createEtdrsReceipt({ runId, viewerUrl: server.url, binary,
      assets: JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) });
    const placement = await observeEtdrsPlacement(server.url, chromium, folder, receipt);
    console.log(`viewer ${server.url} pid ${server.pid}, library ${seen.served ? "served" : "not built"}`);
    console.log(`held ${JSON.stringify(seen.held)}`);
    console.log(`etdrs ${JSON.stringify(seen.etdrs)}`);
    console.log(`probe ${JSON.stringify(seen.probe)}`);
    console.log(`save ${JSON.stringify(saving.saved)}`);
    console.log(`etdrs Image Laterality L read ${JSON.stringify(placement.cases.l.readouts)}`);
    console.log(`etdrs Laterality 0060 R read ${JSON.stringify(placement.cases.r.readouts)}`);
    console.log(`etdrs no side read ${JSON.stringify(placement.cases.none.readouts)}`);
    console.log(`etdrs detector said ${JSON.stringify(placement.cases.detector.said)}, anisotropic said ${JSON.stringify(placement.cases.anisotropic.said)}`);
    const problems = toolsProblems(seen).concat(marksProblems(seen), saveProblems(saving), etdrsPlacementProblems(placement));
    if (problems.length) {
      for (const problem of problems) console.error(problem);
      process.exitCode = 1;
      return;
    }
    if (probeRun) {
      const browser = await chromium.launch({ headless: true });
      try {
        const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
        await page.goto(server.url);
        const [chooser] = await Promise.all([page.waitForEvent("filechooser"), page.locator("#source-folder").click()]);
        await chooser.setFiles(folder);
        await page.waitForFunction(() => document.querySelector("#series-list button") !== null);
        await openEtdrsSeries(page, "etdrs-l");
        const witness = await observeFolderDragProbe({ page, url: server.url, client });
        console.log(await folderDragProbePacket({ witness, binary, url: server.url, runId: probeRun }));
      } finally {
        await browser.close();
      }
    }
    if (circleRun) {
      const { createCircleRoiObserver } = await import("./circle-roi-case-receipts.mjs");
      const assets = JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
      const receipt = await createCircleRoiObserver({ runId: circleRun, binary, viewerUrl: server.url, assets });
      await observeCircleRoi(server.url, chromium, folder, receipt);
      await receipt.finish();
    }
    console.log("the six new controls place their marks, the spline gestures work, the drag probe keeps nothing, the ETDRS grid refuses the anisotropic synthetic, places on the isotropic fixture with the reference's circles, spokes and readouts, refuses the detector and anisotropic fixtures, and the save names the angle's refusal");
    if (receipt) await receipt.finish(placement);
  } finally {
    await stopByPid(server.pid);
    rmSync(scratch, { recursive: true, force: true });
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
