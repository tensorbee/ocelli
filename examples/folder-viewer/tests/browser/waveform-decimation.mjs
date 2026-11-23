/* global seriesList */
// F-265 AC18. Synthetic spike-preserving draw decimation through the real viewer.
import assert from 'node:assert/strict';
import { Buffer } from 'node:buffer';
import { createServer } from 'node:net';
import { mkdtemp, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';

const root = process.env.F265_REPO || fileURLToPath(new URL('../../../../', import.meta.url));
const { longEl, shortEl, startViewer, stopViewer } = await import(pathToFileURL(root + '/tools/bench/src/viewer_work.mjs'));
const { loadPlaywright } = await import(pathToFileURL(root + '/examples/folder-viewer/tests/browser/aspect.mjs'));

function text(value, nul = false) {
  return Buffer.from(value.length % 2 ? value + (nul ? '\0' : ' ') : value, 'ascii');
}
function u16(value) { const bytes = Buffer.alloc(2); bytes.writeUInt16LE(value); return bytes; }
function u32(value) { const bytes = Buffer.alloc(4); bytes.writeUInt32LE(value); return bytes; }
function el(group, element, vr, value) {
  return shortEl(group, element, vr, typeof value === 'string' ? text(value, vr === 'UI') : value);
}
function sequence(group, element, items) {
  return longEl(group, element, 'SQ', Buffer.concat(items.map(value => {
    const header = Buffer.alloc(8);
    header.writeUInt16LE(0xfffe); header.writeUInt16LE(0xe000, 2); header.writeUInt32LE(value.length, 4);
    return Buffer.concat([header, value]);
  })));
}

function waveform() {
  const sop = '1.2.840.10008.5.1.4.1.1.9.1.2', uid = '2.25.2658001';
  const meta = Buffer.concat([longEl(2, 1, 'OB', Buffer.from([0, 1])), el(2, 2, 'UI', sop),
    el(2, 3, 'UI', uid), el(2, 0x10, 'UI', '1.2.840.10008.1.2.1'), el(2, 0x12, 'UI', '2.25.265')]);
  // AC18: 1000 samples at1000Hz across100 device columns. Column3 holds
  // samples30..39. Its maximum is +1 at30, minimum -9 at35. A stride10
  // visits only even indices and loses the spike. C.10.9.1.7 SS16 LE.
  const data = Buffer.alloc(2000);
  for (let sample = 0; sample < 1000; sample++) data.writeInt16LE(sample === 35 ? -9 : sample % 2 === 0 ? 1 : -1, sample * 2);
  const group = Buffer.concat([el(0x3a, 5, 'US', u16(1)), el(0x3a, 0x10, 'UL', u32(1000)),
    el(0x3a, 0x1a, 'DS', '1000'), sequence(0x3a, 0x200, [Buffer.concat([el(0x3a, 0x203, 'SH', 'Spike'), el(0x3a, 0x21a, 'US', u16(16))])]),
    el(0x5400, 0x1004, 'US', u16(16)), el(0x5400, 0x1006, 'CS', 'SS'), longEl(0x5400, 0x1010, 'OW', data)]);
  return Buffer.concat([Buffer.alloc(128), Buffer.from('DICM'), el(2, 0, 'UL', u32(meta.length)), meta,
    el(8, 0x16, 'UI', sop), el(8, 0x18, 'UI', uid), el(8, 0x60, 'CS', 'ECG'), el(8, 0x103e, 'LO', 'Decimated spike'),
    el(0x20, 0xd, 'UI', '2.25.265800'), el(0x20, 0xe, 'UI', '2.25.265810'), sequence(0x5400, 0x100, [group])]);
}
async function freePort() {
  const server = createServer();
  await new Promise((resolve, reject) => { server.once('error', reject); server.listen(0, '127.0.0.1', resolve); });
  const port = server.address().port;
  await new Promise(resolve => server.close(resolve));
  return port;
}
async function main() {
  const binary = process.env.F265_VIEWER_BINARY;
  if (!binary) throw new Error('F265_VIEWER_BINARY must name a matched normal viewer build');
  let directory, viewer, browser;
  try {
    directory = await mkdtemp(join(tmpdir(), 'ocelli-f265-decimation-'));
    await writeFile(join(directory, 'spike.dcm'), waveform());
    viewer = await startViewer(binary, { OCELLI_PORT: String(await freePort()) });
    const { chromium } = await loadPlaywright(); browser = await chromium.launch();
    const page = await browser.newPage({ viewport: { width: 1100, height: 800 }, deviceScaleFactor: 1 });
    page.setDefaultTimeout(30000);
    const errors = [], requests = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('request', request => { if (new URL(request.url()).pathname === '/waveform') requests.push(request.url()); });
    // Observation only. Every call still reaches the real browser context.
    await page.addInitScript(() => {
      window.__f265Draws = [];
      const prototype = CanvasRenderingContext2D.prototype;
      const begin = prototype.beginPath, move = prototype.moveTo, line = prototype.lineTo, stroke = prototype.stroke, fill = prototype.fillRect;
      prototype.fillRect = function(...args) {
        if (this.canvas.classList.contains('view') && this.fillStyle === '#000000'
          && args[0] === 0 && args[1] === 0 && args[2] === this.canvas.width && args[3] === this.canvas.height) {
          this.__f265Draw = { canvas: this.canvas, width: this.canvas.width, strokes: [] };
          window.__f265Draws.push(this.__f265Draw);
        }
        return Reflect.apply(fill, this, args);
      };
      prototype.beginPath = function(...args) { this.__f265Path = []; return Reflect.apply(begin, this, args); };
      prototype.moveTo = function(...args) { this.__f265Path?.push(['move', ...args]); return Reflect.apply(move, this, args); };
      prototype.lineTo = function(...args) { this.__f265Path?.push(['line', ...args]); return Reflect.apply(line, this, args); };
      prototype.stroke = function(...args) {
        if (this.canvas.classList.contains('view') && this.strokeStyle === '#ffffff') {
          this.__f265Draw?.strokes.push(this.__f265Path?.slice() || []);
        }
        return Reflect.apply(stroke, this, args);
      };
    });
    await page.goto(viewer.url);
    await page.locator('#folder').setInputFiles(directory);
    await page.waitForFunction(() => seriesList.length === 1);
    // The single offered series is selected by folder opening. A second
    // click would deliberately reload it and confound the no-refetch count.
    await page.waitForFunction(() => activeViewport()?.signalDisplayed && !activeViewport().signal.raf && !activeViewport().signalRequest);
    const initialWidth = await page.evaluate(() => activeViewport().dom.canvas.width);
    await page.setViewportSize({ width: 1100 + 100 - initialWidth, height: 800 });
    await page.waitForFunction(() => activeViewport().dom.canvas.width === 100 && !activeViewport().signal.raf);
    const observation = await page.evaluate(() => {
      const vp = activeViewport(), canvas = vp.dom.canvas, context = canvas.getContext('2d');
      const draw = window.__f265Draws.filter(entry => entry.canvas === canvas && entry.width === 100).at(-1);
      const white = x => {
        const bytes = context.getImageData(x, canvas.height - 4, 1, 4).data;
        for (let i = 0; i < bytes.length; i += 4) if (bytes[i + 1] > 0 && bytes[i + 1] === bytes[i + 2]
          && bytes[i] >= bytes[i + 1] && bytes[i + 3] === 255) return true;
        return false;
      };
      // Range10, headroom1.25, gain h/12.5, zero h-9h/12.5=.28h.
      // The -9 spike reaches .28h+9h/12.5=h at x35/1000*100=3.5,
      // so its antialiased stroke must cover a bottom pixel at column3/4.
      return { width: canvas.width, height: canvas.height, span: vp.signal.view.timeSpan,
        fault: vp.dom.fault.textContent, strokes: draw?.strokes, spike: white(3) || white(4), offSpike: white(70) };
    });
    assert.equal(observation.width, 100); assert.equal(observation.span, 1); assert.equal(observation.fault, '');
    assert.ok(observation.strokes?.length > 0, 'the actual redraw contains trace strokes');
    const points = observation.strokes.flat();
    assert.ok(points.length > 0 && points.length <= 200, 'at most two trace path commands per device column across the whole redraw');
    for (const stroke of observation.strokes) {
      assert.equal(stroke[0][0], 'move');
      assert.ok(stroke.slice(1).every(point => point[0] === 'line'));
    }
    assert.ok(points.every((point, index) => index === 0 || point[1] >= points[index - 1][1]), 'extrema stay in original time order');
    const columnThree = points.filter(point => Math.floor(point[1]) === 3);
    assert.equal(columnThree.length, 2);
    assert.equal(columnThree[0][1], 30 / 1000 * 100, 'sample30 maps to device x3');
    assert.equal(columnThree[1][1], 35 / 1000 * 100, 'sample35 maps to device x3.5');
    assert.equal(Math.round(columnThree[0][2]), Math.round(observation.height / 5), 'sample30 maximum precedes the sample35 minimum at its device pixel');
    assert.equal(Math.round(columnThree[1][2]), observation.height, 'sample35 minimum is retained at the lane bottom device pixel');
    for (let column = 0; column < 100; column++) assert.ok(points.filter(point => Math.floor(point[1]) === column).length <= 2);
    assert.equal(observation.spike, true); assert.equal(observation.offSpike, false);
    assert.equal(requests.length, 1); assert.deepEqual(errors, []);
    console.log(JSON.stringify({ scope: 'actual 100-column decimation command bound, chronology and spike pixels', ...observation }));
  } finally {
    try { if (browser) await browser.close(); }
    finally {
      try { await stopViewer(viewer?.child); }
      finally { if (directory) await rm(directory, { recursive: true, force: true }); }
    }
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });

