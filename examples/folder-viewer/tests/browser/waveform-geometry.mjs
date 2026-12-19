/* global seriesList, WheelEvent, structuredClone */
// F-265 AC15 and AC16 geometry on the local route, actual page canvas.
// Exact stroke widths from the real stroke commands plus device-pixel rows,
// time-grid columns at absolute record-origin multiples before and after a
// zoom and a pan, repeated reset geometry, one redraw per animation frame
// and other-cell isolation. No measurement, security or trap work.
import { viewerAction } from "./viewer-tool.mjs";
import assert from 'node:assert/strict';
import { createServer } from 'node:net';
import { Buffer } from 'node:buffer';
import { pathToFileURL, fileURLToPath } from 'node:url';
import { mkdtemp, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
const root = process.env.F265_REPO || fileURLToPath(new URL('../../../../', import.meta.url));
const { longEl, shortEl, startViewer, stopViewer } = await import(pathToFileURL(root + '/tools/bench/src/viewer_work.mjs'));
const { loadPlaywright } = await import(pathToFileURL(root + '/examples/folder-viewer/tests/browser/aspect.mjs'));
async function freePort() {
  const server = createServer();
  await new Promise((resolve, reject) => { server.once('error', reject); server.listen(0, '127.0.0.1', resolve); });
  const port = server.address().port;
  await new Promise(resolve => server.close(resolve));
  return port;
}
function text(value, nul = false) { return Buffer.from(value.length % 2 ? value + (nul ? '\0' : ' ') : value, 'ascii'); }
function u16(n) { const b = Buffer.alloc(2); b.writeUInt16LE(n); return b; }
function u32(n) { const b = Buffer.alloc(4); b.writeUInt32LE(n); return b; }
function el(g, e, vr, value) { return shortEl(g, e, vr, typeof value === 'string' ? text(value, vr === 'UI') : value); }
function sequence(g, e, items) {
  return longEl(g, e, 'SQ', Buffer.concat(items.map(bytes => {
    const h = Buffer.alloc(8); h.writeUInt16LE(0xfffe); h.writeUInt16LE(0xe000, 2); h.writeUInt32LE(bytes.length, 4);
    return Buffer.concat([h, bytes]);
  })));
}
function file(sop, uid, fields) {
  const meta = Buffer.concat([longEl(2, 1, 'OB', Buffer.from([0, 1])), el(2, 2, 'UI', sop), el(2, 3, 'UI', uid), el(2, 0x10, 'UI', '1.2.840.10008.1.2.1'), el(2, 0x12, 'UI', '2.25.265')]);
  return Buffer.concat([Buffer.alloc(128), Buffer.from('DICM'), el(2, 0, 'UL', u32(meta.length)), meta, el(8, 0x16, 'UI', sop), el(8, 0x18, 'UI', uid), el(0x20, 0xd, 'UI', '2.25.265901'), ...fields]);
}
// Three mV lanes, stored 0 at sample 0, 500 for the middle, 1000 at the
// last sample, sensitivity .001, 501 samples at 500 Hz: C.10.9 gives
// 0 / .5 / 1 mV, so each lane's group is [0, 1000] uV with the zero line at
// the lane bottom and the .5 mV plateau 0.4 of the lane above it.
function waveform() {
  const channels = ['I', 'II', 'III'].map(label => Buffer.concat([
    el(0x3a, 0x203, 'SH', label), el(0x3a, 0x21a, 'US', u16(16)),
    el(0x3a, 0x210, 'DS', '0.001'), el(0x3a, 0x212, 'DS', '1'), el(0x3a, 0x213, 'DS', '0'),
    sequence(0x3a, 0x211, [el(8, 0x100, 'SH', 'mV')])
  ]));
  const data = Buffer.alloc(501 * 3 * 2);
  for (let i = 0; i < 501; i++) for (let c = 0; c < 3; c++) data.writeInt16LE(i === 0 ? 0 : i === 500 ? 1000 : 500, (i * 3 + c) * 2);
  const group = Buffer.concat([el(0x3a, 5, 'US', u16(3)), el(0x3a, 0x10, 'UL', u32(501)), el(0x3a, 0x1a, 'DS', '500'), el(0x3a, 0x20, 'SH', 'synthetic'), sequence(0x3a, 0x200, channels), el(0x5400, 0x1004, 'US', u16(16)), el(0x5400, 0x1006, 'CS', 'SS'), longEl(0x5400, 0x1010, 'OW', data)]);
  return file('1.2.840.10008.5.1.4.1.1.9.1.2', '2.25.265903', [el(8, 0x60, 'CS', 'ECG'), el(8, 0x103e, 'LO', 'Geometry synthetic'), el(0x20, 0xe, 'UI', '2.25.265902'), sequence(0x5400, 0x100, [group])]);
}
function image(index) {
  const data = Buffer.alloc(32); for (let i = 0; i < 32; i += 2) data.writeUInt16LE(128, i);
  return file('1.2.840.10008.5.1.4.1.1.7', '2.25.26591' + index, [el(8, 0x60, 'CS', 'OT'), el(0x20, 0xe, 'UI', '2.25.265910'), el(0x20, 0x13, 'IS', String(index)), el(0x28, 2, 'US', u16(1)), el(0x28, 4, 'CS', 'MONOCHROME2'), el(0x28, 0x10, 'US', u16(4)), el(0x28, 0x11, 'US', u16(4)), el(0x28, 0x100, 'US', u16(16)), el(0x28, 0x101, 'US', u16(16)), el(0x28, 0x102, 'US', u16(15)), el(0x28, 0x103, 'US', u16(0)), el(0x28, 0x1050, 'DS', '127.5'), el(0x28, 0x1051, 'DS', '255'), el(0x28, 0x1056, 'CS', 'LINEAR_EXACT'), longEl(0x7fe0, 0x10, 'OW', data)]);
}
// Wait until the held local signal has drawn and has no pending frame.
async function settled(page) {
  await page.waitForFunction(() => {
    const vp = activeViewport(), owner = vp?.signal;
    return Boolean(owner && vp.signalDisplayed && !owner.raf && owner.readyDone);
  });
}
// The current view, the device extent and the strokes recorded since the
// last mark, grouped by the animation frame they were drawn in.
async function snapshot(page) {
  return page.evaluate(() => {
    const vp = activeViewport(), owner = vp.signal, g = window.__f265Geometry;
    const strokes = g.strokes.slice(g.mark);
    return { view: structuredClone(owner.view), width: owner.width, height: owner.height, canvasWidth: vp.dom.canvas.width,
      canvasHeight: vp.dom.canvas.height, frames: [...new Set(strokes.map(s => s.frame))].length, strokesInRaf: strokes.every(s => s.inRaf),
      widths: Object.fromEntries([...new Set(strokes.map(s => s.style))].sort().map(style => [style, [...new Set(strokes.filter(s => s.style === style).map(s => s.width))]])) };
  });
}
async function mark(page) { await page.evaluate(() => { window.__f265Geometry.mark = window.__f265Geometry.strokes.length; }); }
// Red-only device pixels in a column: a vertical grid line paints most of
// the column, a column off the time grid has red only on the horizontal
// amplitude rows. Labels sit in the first 130 px and the probes avoid them.
async function columnRedFractions(page, columns) {
  return page.evaluate(columns => {
    const canvas = activeViewport().dom.canvas, ctx = canvas.getContext('2d');
    return columns.map(x => {
      if (x < 0 || x >= canvas.width) return null;
      const data = ctx.getImageData(x, 0, 1, canvas.height).data; let red = 0;
      for (let i = 0; i < data.length; i += 4) if (data[i] > 0 && data[i + 1] === 0 && data[i + 2] === 0 && data[i + 3] === 255) red++;
      return red / canvas.height;
    });
  }, columns);
}
// Row classes down one interior column through lane 0: full white, partial
// white (antialiased edge), full brown baseline, partial brown.
async function laneRows(page, x) {
  return page.evaluate(x => {
    const canvas = activeViewport().dom.canvas, ctx = canvas.getContext('2d'), h = canvas.height / 3;
    const data = ctx.getImageData(x, 0, 1, Math.round(h) + 2).data, out = { whiteFull: 0, whitePartial: 0, brownFull: 0, brownPartial: 0, whitePartialValues: [] };
    for (let i = 0; i < data.length; i += 4) {
      const [r, g, b, a] = [data[i], data[i + 1], data[i + 2], data[i + 3]];
      if (a !== 255) continue;
      if (g > 0 && g === b && r >= g) { if (r === 255 && g === 255) out.whiteFull++; else { out.whitePartial++; out.whitePartialValues.push(g); } }
      // Baseline #7f4c00: red 127, green 76, no blue. A partial edge keeps
      // the 127:76 ratio under 1 and no blue, and is darker than the full.
      else if (b === 0 && g > 0 && r > g) { if (r === 127 && g === 76) out.brownFull++; else out.brownPartial++; }
    }
    return out;
  }, x);
}
function lineColumns(x) { const c = Math.floor(x); return [c, c + 1]; }
// Red-weighted column centre of one vertical grid line: the red-only sum of
// each of the four columns around x, minus the same sum of a control column
// that carries only the horizontal rows, weighted by the column centres.
async function columnRedCentres(page, lines) {
  return page.evaluate(lines => {
    const canvas = activeViewport().dom.canvas, ctx = canvas.getContext('2d');
    const redSum = x => { const d = ctx.getImageData(x, 0, 1, canvas.height).data; let s = 0; for (let i = 0; i < d.length; i += 4) if (d[i] > 0 && d[i + 1] === 0 && d[i + 2] === 0 && d[i + 3] === 255) s += d[i]; return s; };
    return lines.map(({ x, control }) => {
      const base = redSum(control), c0 = Math.floor(x) - 1; let weight = 0, moment = 0;
      for (let c = c0; c < c0 + 4; c++) { const r = Math.max(0, redSum(c) - base); weight += r; moment += r * (c + 0.5); }
      return weight > 0 ? moment / weight : NaN;
    });
  }, lines);
}
async function assertTimeGrid(page, view, width, label) {
  // Plan AC16 and SM4: majors at x = (k * 0.2 - timeStart) * deviceWidth / timeSpan from the
  // record's time origin, minors at 0.04 s, both on the 8 device pixel floor.
  const pxPerSecond = width / view.timeSpan;
  assert.ok(0.04 * pxPerSecond >= 8 && 0.2 * pxPerSecond >= 8, label + ': both time pitches clear the floor here, so both ladders must draw');
  const majors = [], minors = [];
  for (let k = Math.ceil(view.timeStart / 0.2); (k * 0.2 - view.timeStart) * pxPerSecond < width; k++) majors.push((k * 0.2 - view.timeStart) * pxPerSecond);
  for (let j = Math.ceil(view.timeStart / 0.04); (j * 0.04 - view.timeStart) * pxPerSecond < width; j++) if (j % 5 !== 0) minors.push((j * 0.04 - view.timeStart) * pxPerSecond);
  const inside = x => x >= 140 && x <= width - 3;
  const lines = [...majors, ...minors].filter(inside), controls = minors.filter(inside).map(x => x + 0.02 * pxPerSecond).filter(inside);
  assert.ok(lines.length >= 4 && controls.length >= 3, label + ': enough interior lines and controls to discriminate');
  const lineFractions = await columnRedFractions(page, lines.flatMap(lineColumns));
  const controlFractions = await columnRedFractions(page, controls.map(x => Math.floor(x)));
  // A one-device-pixel line at a fractional x antialiases over two columns,
  // so one of the two must carry the line. Horizontal grid rows alone never
  // reach half the column, so a control column stays under that.
  lines.forEach((x, i) => assert.ok(Math.max(lineFractions[2 * i], lineFractions[2 * i + 1]) > 0.5, label + ': vertical line at ' + x.toFixed(2) + ' ' + JSON.stringify(lineFractions.slice(2 * i, 2 * i + 2))));
  controls.forEach((x, i) => assert.ok(controlFractions[i] < 0.5, label + ': no vertical line at control ' + x.toFixed(2) + ' ' + controlFractions[i]));
  // Exact position. The painter strokes at the unrounded x, and coverage
  // antialiasing splits a one px line between two columns in proportion to
  // the overlap, so the red-weighted centre of the four columns around x,
  // after subtracting a control column's horizontal rows, is x itself. Each
  // column's red is 127 or 63 times a fixed coverage rounded to 8 bits, so
  // the centre can differ from x by at most 0.5 / 63 px, under 0.01 px.
  // 0.02 is that quantisation bound, not a geometric tolerance: a line one
  // column off, or snapped to a half pixel, misses by 0.5 px or more.
  const centres = await columnRedCentres(page, lines.map(x => ({ x, control: Math.floor(x) + 12 })));
  lines.forEach((x, i) => assert.ok(Math.abs(centres[i] - x) <= 0.02, label + ': grid line centre ' + centres[i].toFixed(3) + ' versus formula ' + x.toFixed(3)));
  return { majors: majors.map(x => +x.toFixed(2)), minorCount: minors.length, centres: centres.map(c => +c.toFixed(3)) };
}
async function main() {
  const binary = process.env.F265_VIEWER_BINARY;
  if (!binary) throw new Error('F265_VIEWER_BINARY must name a matched normal viewer build');
  let viewer, browser, directory;
  try {
    directory = await mkdtemp(join(tmpdir(), 'ocelli-f265-geometry-'));
    await writeFile(join(directory, 'geometry-ecg.dcm'), waveform());
    await writeFile(join(directory, 'geometry-image-1.dcm'), image(1));
    const port = await freePort();
    viewer = await startViewer(binary, { OCELLI_PORT: String(port) });
    const { chromium } = await loadPlaywright(); browser = await chromium.launch();
    const page = await browser.newPage({ viewport: { width: 1100, height: 800 }, deviceScaleFactor: 1 });
    page.setDefaultTimeout(30000);
    const errors = []; page.on('pageerror', error => errors.push(error.message));
    await page.addInitScript(() => {
      // Record every real stroke on a view canvas with its style, width and
      // the animation frame it ran in. Nothing is replaced or skipped.
      const g = window.__f265Geometry = { strokes: [], mark: 0, frame: null, inRaf: false };
      const stroke = CanvasRenderingContext2D.prototype.stroke;
      CanvasRenderingContext2D.prototype.stroke = function (...args) {
        if (this.canvas?.classList.contains('view')) g.strokes.push({ style: this.strokeStyle, width: this.lineWidth, frame: g.frame, inRaf: g.inRaf });
        return Reflect.apply(stroke, this, args);
      };
      const raf = window.requestAnimationFrame;
      window.requestAnimationFrame = callback => raf.call(window, timestamp => {
        g.frame = timestamp; g.inRaf = true;
        try { return callback(timestamp); } finally { g.inRaf = false; }
      });
    });
    await page.goto(viewer.url);
    await page.locator('#folder').setInputFiles(directory);
    await page.waitForFunction(() => seriesList.length === 2 && activeViewport()?.paintedImage);
    await page.locator('#series-list button', { hasText: 'Geometry synthetic' }).click();
    await settled(page);
    // Establish a 600 by 450 device canvas by ordinary viewport resizing, as
    // the reviewed readouts observer does for width, so lane height is 150
    // and the plan's rows are literal. Nothing is replaced to get there.
    // The cell does not track the viewport linearly when a scrollbar comes
    // or goes, so the residual is applied again, and the exact size is then
    // asserted rather than assumed.
    let viewport = { width: 1100, height: 800 };
    for (let attempt = 0; attempt < 4; attempt++) {
      const size = await page.evaluate(() => ({ w: activeViewport().dom.canvas.width, h: activeViewport().dom.canvas.height }));
      if (size.w === 600 && size.h === 450) break;
      viewport = { width: viewport.width + 600 - size.w, height: viewport.height + 450 - size.h };
      await page.setViewportSize(viewport);
      await page.waitForFunction(({ w, h }) => (activeViewport().dom.canvas.width !== w || activeViewport().dom.canvas.height !== h) && !activeViewport().signal.raf, size);
    }
    await page.waitForFunction(() => activeViewport().signal.width === 600 && activeViewport().signal.height === 450
      && activeViewport().dom.canvas.width === 600 && activeViewport().dom.canvas.height === 450 && !activeViewport().signal.raf);
    const base = await snapshot(page);
    assert.deepEqual([base.view.timeStart, base.view.timeSpan, base.view.amplitudeScale, base.view.amplitudeOffset, base.view.lineWidth, base.view.showGrid], [0, 1.002, 1, 0, 1, true]);
    // Interior probe column off the time grid: .45 of 1.002 s is .4509 s,
    // 23 ms from the nearest 0.04 s rung, so 13 device px clear of it.
    const probe = Math.floor(600 * .45);
    const rows = async () => { const r = await laneRows(page, probe); return { ...r, whitePartialValues: undefined, values: r.whitePartialValues.join(',') }; };
    const same = (actual, expected, message) => assert.deepEqual({ ...actual, values: undefined }, { ...expected, values: undefined }, message + ' partial values ' + actual.values);
    const thin = await rows();
    // Lane 0 zero line is the lane bottom at row 150, plateau at 150 - 500 * .12 = 90.
    // A one px stroke at an integer row covers two rows by half each, the
    // two px baseline at row 150 covers rows 149 and 150 fully. The one px
    // edge values are not pinned: Chromium modulates a one-device-pixel
    // line's coverage (observed 112 and 113 here), so they are reported.
    // The width 3 stroke's two edge rows are geometrically half covered and
    // read half of 255 under either rounding, 127 or 128, which a 2.5 or
    // 3.5 stroke, with quarter or three-quarter edges, cannot produce, and
    // a width 2 stroke at an integer row has no edge row at all.
    same(thin, { whiteFull: 0, whitePartial: 2, brownFull: 2, brownPartial: 0, whitePartialValues: undefined }, 'width 1 trace and width 2 baseline rows');
    const timeDefault = await assertTimeGrid(page, base.view, 600, 'default view');
    assert.deepEqual(timeDefault.majors, [0, 119.76, 239.52, 359.28, 479.04, 598.8]);
    // AC15 exact width: the real white strokes carry lineWidth 3, the brown
    // baseline stays 2 and both grids stay 1, and the plateau gains exactly
    // two fully covered rows while keeping its two antialiased edges.
    await mark(page);
    const width = page.locator('#ecg-controls').getByLabel('Waveform line width');
    await width.fill('3'); await width.dispatchEvent('change');
    await page.waitForFunction(() => activeViewport().signal.view.lineWidth === 3 && !activeViewport().signal.raf);
    const wide = await snapshot(page);
    assert.deepEqual(wide.widths, { '#3f0000': [1], '#7f0000': [1], '#7f4c00': [2], '#ffffff': [3] }, JSON.stringify(wide.widths));
    assert.equal(wide.frames, 1, 'one redraw for the width change');
    assert.equal(wide.strokesInRaf, true, 'every stroke ran inside an animation frame callback');
    const thick = await rows();
    same(thick, { whiteFull: 2, whitePartial: 2, brownFull: 2, brownPartial: 0, whitePartialValues: undefined }, 'width 3 trace rows');
    assert.ok(thick.values.split(',').every(v => v === '127' || v === '128'), 'the width 3 edge rows are exactly half covered, so the stroke is 3 and not 2.5 or 3.5, edges ' + thick.values);
    await width.fill('1'); await width.dispatchEvent('change');
    await page.waitForFunction(() => activeViewport().signal.view.lineWidth === 1 && !activeViewport().signal.raf);
    same(await rows(), thin, 'width 1 restores the exact rows');
    // Grid off removes both grid colours from the real strokes and every
    // red-only pixel from the canvas, and keeps the trace and baseline.
    await mark(page);
    await page.locator('#ecg-controls').getByLabel('Grid', { exact: true }).uncheck();
    await page.waitForFunction(() => activeViewport().signal.view.showGrid === false && !activeViewport().signal.raf);
    const gridOff = await snapshot(page);
    assert.deepEqual(Object.keys(gridOff.widths).sort(), ['#7f4c00', '#ffffff'], JSON.stringify(gridOff.widths));
    assert.equal(gridOff.strokesInRaf, true);
    assert.deepEqual(await columnRedFractions(page, [probe, 119, 120, 239, 240]), [0, 0, 0, 0, 0]);
    same(await rows(), thin, 'grid off keeps the trace and baseline rows');
    await page.locator('#ecg-controls').getByLabel('Grid', { exact: true }).check();
    await page.waitForFunction(() => activeViewport().signal.view.showGrid === true && !activeViewport().signal.raf);
    // Repeated reset: amplitude up then reset twice returns the identical
    // bitmap, so nothing accumulates across resets.
    const before = await page.evaluate(() => activeViewport().dom.canvas.toDataURL());
    for (let round = 0; round < 2; round++) {
      await page.locator('#ecg-controls').getByRole('button', { name: 'Amplitude +', exact: true }).click();
      await page.waitForFunction(() => activeViewport().signal.view.amplitudeScale === 2 && !activeViewport().signal.raf);
      assert.notEqual(await page.evaluate(() => activeViewport().dom.canvas.toDataURL()), before, 'amplitude 2 changes the picture');
      await page.locator('#ecg-controls').getByRole('button', { name: 'Amplitude reset', exact: true }).click();
      await page.waitForFunction(() => activeViewport().signal.view.amplitudeScale === 1 && activeViewport().signal.view.amplitudeOffset === 0 && !activeViewport().signal.raf);
      assert.equal(await page.evaluate(() => activeViewport().dom.canvas.toDataURL()), before, 'reset round ' + round + ' restores the exact bitmap');
    }
    // AC16 at the plan's own factor: one Control wheel of -400 at the centre
    // halves the span and moves the start by half the span removed, the
    // page's rule replicated in the same order. The composed view, one
    // redraw, unmoved lane rows and the absolute time-grid columns follow.
    const wheel = (count, deltaY) => page.evaluate(({ count, deltaY }) => {
      const vp = activeViewport(), owner = vp.signal, canvas = vp.dom.canvas, box = canvas.getBoundingClientRect();
      let span = owner.view.timeSpan, start = owner.view.timeStart;
      const x = (box.width / 2) * owner.width / box.width, factor = 2 ** (-deltaY / 400);
      for (let i = 0; i < count; i++) {
        canvas.dispatchEvent(new WheelEvent('wheel', { bubbles: true, cancelable: true, deltaY, ctrlKey: true,
          clientX: box.left + box.width / 2, clientY: box.top + box.height / 2 }));
        const next = span / factor; start += (x / owner.width) * (span - next); span = next;
      }
      return { span, start, rafPending: owner.raf !== 0, strokesSync: window.__f265Geometry.strokes.length - window.__f265Geometry.mark };
    }, { count, deltaY });
    await mark(page);
    const zoom = await wheel(1, -400);
    assert.equal(zoom.strokesSync, 0, 'no stroke runs synchronously in the event');
    assert.equal(zoom.rafPending, true, 'the redraw is queued for the next frame');
    await settled(page);
    const zoomed = await snapshot(page);
    assert.equal(zoomed.frames, 1); assert.equal(zoomed.strokesInRaf, true);
    assert.deepEqual([zoomed.view.timeSpan, zoomed.view.timeStart, zoomed.view.amplitudeScale], [zoom.span, zoom.start, 1]);
    assert.equal(zoomed.view.timeSpan, 0.501);
    // Lane geometry is fixed under a time zoom: same rows, same widths.
    same(await rows(), thin, 'zero line and plateau rows unmoved by the time zoom');
    const timeZoomed = await assertTimeGrid(page, zoomed.view, 600, 'zoomed view');
    assert.deepEqual(timeZoomed.majors, [179.04, 418.56], 'k = 2 and 3 majors at (0.2k - 0.2505) * 1197.6');
    // A 50 CSS px drag right moves the start by 50 * span / width and every
    // time line by exactly 50 device px (DPR 1), the amplitude untouched.
    const box = await page.locator('.cell.active canvas.view').boundingBox();
    await mark(page);
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.down(); await page.mouse.move(box.x + box.width / 2 + 50, box.y + box.height / 2); await page.mouse.up();
    await settled(page);
    const panned = await snapshot(page);
    // A drag is several pointer events across frames, so its redraw count is
    // not one. Every stroke still ran inside an animation frame.
    assert.equal(panned.strokesInRaf, true);
    assert.equal(panned.view.timeStart, zoomed.view.timeStart - 50 * zoomed.view.timeSpan / box.width);
    assert.equal(panned.view.amplitudeOffset, 0); assert.equal(panned.view.timeSpan, zoomed.view.timeSpan);
    const timePanned = await assertTimeGrid(page, panned.view, 600, 'panned view');
    assert.deepEqual(timePanned.majors, [229.04, 468.56], 'both majors moved right by exactly 50 device px');
    // One batched update per animation frame: three Control wheel events in
    // one task compose into one view and exactly one redraw.
    await mark(page);
    const batch = await wheel(3, -400);
    assert.equal(batch.strokesSync, 0, 'no stroke runs synchronously per event');
    assert.equal(batch.rafPending, true);
    await settled(page);
    const batched = await snapshot(page);
    assert.equal(batched.frames, 1, 'three same-task gestures redraw once');
    assert.deepEqual([batched.view.timeSpan, batched.view.timeStart, batched.view.amplitudeScale], [batch.span, batch.start, 1]);
    assert.equal(batched.view.timeSpan, 0.501 / 8);
    assert.equal(batched.strokesInRaf, true);
    same(await rows(), thin, 'rows unmoved by the batched time zoom');
    // Other viewports are untouched: a second cell holding the image keeps
    // its exact bitmap through an ECG control on the active cell.
    await viewerAction(page.locator('#layout'), "click");
    await page.locator('#layout-picker [data-columns="2"][data-rows="1"]').click();
    await page.locator('.cell[data-cell="1"]').click();
    await page.locator('#series-list button', { hasText: 'OT' }).click();
    await page.waitForFunction(() => activeViewport()?.cell === 1 && activeViewport().paintedImage?.info?.modality === 'OT' && !activeViewport().liveBusy);
    const otherBefore = await page.evaluate(() => viewports[1].dom.canvas.toDataURL());
    await page.locator('.cell[data-cell="0"]').click();
    await page.waitForFunction(() => activeViewport()?.cell === 0 && activeViewport().signalDisplayed && !activeViewport().signal.raf);
    // The ECG's own geometry after the layout change: the owner's extent is
    // the real canvas extent, the view in seconds persisted through the
    // resize, and the plateau still sits at .6 of the narrower lane.
    const relaid = await page.evaluate(() => {
      const vp = activeViewport(), owner = vp.signal, canvas = vp.dom.canvas, ctx = canvas.getContext('2d'), h = canvas.height / 3;
      const strip = ctx.getImageData(Math.floor(canvas.width * .45), Math.round(.6 * h) - 2, Math.max(1, Math.floor(canvas.width * .1)), 5).data;
      let trace = false; for (let i = 0; i < strip.length; i += 4) if (strip[i + 1] > 0 && strip[i + 1] === strip[i + 2] && strip[i] >= strip[i + 1] && strip[i + 3] === 255) trace = true;
      return { synced: owner.width === canvas.width && owner.height === canvas.height, narrower: canvas.width < 600, view: structuredClone(owner.view), trace };
    });
    assert.deepEqual([relaid.synced, relaid.narrower, relaid.trace], [true, true, true], JSON.stringify(relaid));
    assert.deepEqual(relaid.view, batched.view, 'the view in seconds persists through the layout change');
    await page.locator('#ecg-controls').getByRole('button', { name: 'Amplitude +', exact: true }).click();
    await page.waitForFunction(() => activeViewport().signal.view.amplitudeScale === 2 && !activeViewport().signal.raf);
    assert.equal(await page.evaluate(() => viewports[1].dom.canvas.toDataURL()), otherBefore, 'the other cell is untouched');
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ scope: 'local route AC15 and AC16 geometry on a 600x450 device canvas: exact stroke widths, grid off, repeated reset bitmap, absolute time-grid columns before and after zoom and pan, one redraw per frame, other-cell isolation',
      timeDefault, timeZoomed, timePanned, batchedSpan: batched.view.timeSpan, widths: wide.widths, edgeRows: { width1: thin.values, width3: thick.values } }));
  } finally {
    try { if (browser) await browser.close(); }
    finally {
      try { await stopViewer(viewer?.child); }
      finally { if (directory) await rm(directory, { recursive: true, force: true }); }
    }
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
