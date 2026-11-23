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
//            work, like the ETDRS isotropic placement.
//   etdrs    the synthetic is anisotropic, so the grid refuses with the
//            plan's anisotropic-pair reason, P1-AC5's refusal case. The
//            isotropic placement (D9) needs a second study the /synthetic
//            dispatch cannot serve: the route's one-study grammar serves
//            slice(index) of the fixed anisotropic series alone, and
//            serve.rs is outside this slice's allowance beyond the
//            /measure dispatch, so the missing provider is a second-study
//            arm in that dispatch, for example an isotropic series under
//            its own path, with the amendment the plan's write-set rule
//            requires. The readout's laterality refusal needs an Image
//            Laterality (0020,0062) header provider in preview.rs or
//            serve.rs, the same class of amendment. Both stay open with
//            the coordinator's fixture work.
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

import { fileURLToPath } from "node:url";

import { ensureViewerBinary, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";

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
      await page.locator("#tool-" + tool).hover();
      seen.sentences[tool] = (await page.locator("#sentence").textContent()) || "";
    }
    // The circle.
    await page.locator("#tool-circle").click();
    await drag(page, [64, 48], [67, 48]);
    // The two heights, the vertical then the diagonal. The diagonal starts
    // at (80,36), away from the vertical height's grips, the circle's
    // grips and ellipse, and from the vertical height's own label, whose
    // glyphs span about x 65.5 to 75.5 and y 38.2 to 41.4 at this scale
    // (the header comment carries the derivation), so it draws a second
    // height instead of pressing the label and moving the first mark.
    await page.locator("#tool-height").click();
    await drag(page, [64, 40], [64, 44]);
    await drag(page, [80, 36], [84, 40]);
    // The Catmull-Rom square, then Enter.
    await page.locator("#tool-spline").click();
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
    await page.locator("#tool-livewire").click();
    await click(page, [60, 60]);
    await click(page, [70, 70]);
    await page.keyboard.press("Enter");
    await settled(page);
    seen.held = await marksOf(page);
    // The ETDRS refusal on the anisotropic synthetic.
    await page.locator("#tool-etdrs").click();
    await click(page, [64, 48]);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").length > 0);
    seen.etdrs = await page.evaluate(() => document.getElementById("status").textContent);
    // The drag probe: press, move, read, release.
    await page.locator("#tool-dragprobe").click();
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
    await page.locator("#tool-angle").click();
    await drag(page, [70, 30], [80, 30]);
    await click(page, [80, 40]);
    await page.locator("#tool-circle").click();
    await drag(page, [20, 60], [23, 60]);
    await page.locator("#save-marks").click();
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").match(/^(Saved|Saving|Nothing)/u));
    const saved = await page.evaluate(() => document.getElementById("status").textContent);
    return { served, saved };
  } finally {
    await browser.close();
  }
}

async function main() {
  const { chromium } = await loadPlaywright();
  const binary = await ensureViewerBinary("release", true);
  const server = await startViewer(binary);
  try {
    const seen = await observeTools(server.url, chromium);
    const saving = await observeSave(server.url, chromium);
    console.log(`viewer ${server.url} pid ${server.pid}, library ${seen.served ? "served" : "not built"}`);
    console.log(`held ${JSON.stringify(seen.held)}`);
    console.log(`etdrs ${JSON.stringify(seen.etdrs)}`);
    console.log(`probe ${JSON.stringify(seen.probe)}`);
    console.log(`save ${JSON.stringify(saving.saved)}`);
    const problems = toolsProblems(seen).concat(marksProblems(seen), saveProblems(saving));
    if (problems.length) {
      for (const problem of problems) console.error(problem);
      process.exitCode = 1;
      return;
    }
    console.log("the six new controls place their marks, the spline gestures work, the drag probe keeps nothing, the ETDRS grid refuses the anisotropic synthetic, and the save names the angle's refusal");
  } finally {
    await stopByPid(server.pid);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
