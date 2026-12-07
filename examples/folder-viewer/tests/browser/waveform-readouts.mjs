/* global seriesList, signalCurrent */
// F-265 AC10/11/12/13/19. Synthetic exact sample readouts through the real viewer.
import assert from 'node:assert/strict';
import { Buffer } from 'node:buffer';
import { createServer } from 'node:net';
import { mkdtemp, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';
import { createHoverReceipt, waveformReadoutOutput } from './waveform-hover-receipts.mjs';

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

function waveform(index, title, channels, samples, values, padding) {
  const sop = '1.2.840.10008.5.1.4.1.1.9.1.2', uid = '2.25.265700' + index;
  const meta = Buffer.concat([longEl(2, 1, 'OB', Buffer.from([0, 1])), el(2, 2, 'UI', sop),
    el(2, 3, 'UI', uid), el(2, 0x10, 'UI', '1.2.840.10008.1.2.1'), el(2, 0x12, 'UI', '2.25.265')]);
  const data = Buffer.alloc(samples * channels.length * 2);
  for (let sample = 0; sample < samples; sample++) for (let lane = 0; lane < channels.length; lane++) {
    data.writeUInt16LE(values(sample, lane) & 0xffff, (sample * channels.length + lane) * 2);
  }
  const group = Buffer.concat([el(0x3a, 5, 'US', u16(channels.length)), el(0x3a, 0x10, 'UL', u32(samples)),
    el(0x3a, 0x1a, 'DS', '500'), sequence(0x3a, 0x200, channels),
    el(0x5400, 0x1004, 'US', u16(16)), el(0x5400, 0x1006, 'CS', 'SS'),
    ...(padding === undefined ? [] : [longEl(0x5400, 0x100a, 'OW', u16(padding))]),
    longEl(0x5400, 0x1010, 'OW', data)]);
  return Buffer.concat([Buffer.alloc(128), Buffer.from('DICM'), el(2, 0, 'UL', u32(meta.length)), meta,
    el(8, 0x16, 'UI', sop), el(8, 0x18, 'UI', uid), el(8, 0x60, 'CS', 'ECG'), el(8, 0x103e, 'LO', title),
    el(0x20, 0xd, 'UI', '2.25.265700'), el(0x20, 0xe, 'UI', '2.25.265710' + index),
    sequence(0x5400, 0x100, [group])]);
}
function channel({ label, source, unit, status, skew = false, bits = 16 } = {}) {
  return Buffer.concat([
    ...(label ? [el(0x3a, 0x203, 'SH', label)] : []),
    ...(source ? [sequence(0x3a, 0x208, [Buffer.concat([el(8, 0x100, 'SH', 'SYN'),
      el(8, 0x102, 'SH', '99OCELLI'), el(8, 0x104, 'LO', source)])])] : []),
    el(0x3a, 0x21a, 'US', u16(bits)),
    ...(unit ? [el(0x3a, 0x210, 'DS', '0.001'), el(0x3a, 0x212, 'DS', '2'), el(0x3a, 0x213, 'DS', '-1.5'),
      sequence(0x3a, 0x211, [Buffer.concat([el(8, 0x100, 'SH', unit), el(8, 0x102, 'SH', 'UCUM'), el(8, 0x104, 'LO', 'millivolt')])])] : []),
    ...(status ? [el(0x3a, 0x205, 'CS', status)] : []),
    ...(skew ? [el(0x3a, 0x215, 'DS', '10'), el(0x3a, 0x218, 'DS', '0.005')] : [])
  ]);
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
    directory = await mkdtemp(join(tmpdir(), 'ocelli-f265-sample-readouts-'));
    // PS3.3 C.10.9.1.4.2 and approved AC19: 10/500 + .005 = .025s.
    // At actual device x368/600, t=368*.855/600=.5244s. Relative index
    // (.5244-.025)*500=249.7 rounds250, not249. Sample250 time=.525s,
    // value1000*.001*2-1.5=.5mV. The adjacent sample249 is -1.5mV.
    await writeFile(join(directory, 'skew.dcm'), waveform(1, 'Exact skew',
      [channel({ label: 'Explicit', unit: 'mV' }), channel({ source: 'Source fallback', unit: 'mV', skew: true })],
      415, sample => sample === 250 ? 1000 : sample === 0 ? -500 : 0));
    await writeFile(join(directory, 'unskewed.dcm'), waveform(2, 'Zero skew',
      [channel({ label: 'Explicit', unit: 'mV' }), channel({ source: 'Source fallback', unit: 'mV' })],
      415, sample => sample === 250 ? 1000 : sample === 0 ? -500 : 0));
    // AC11/13: present calibration must not change UNCALIBRATED raw values
    // or invent a unit. Missing label/source falls back to Channel 1.
    await writeFile(join(directory, 'raw.dcm'), waveform(3, 'Marked raw',
      [channel({ unit: 'mV', status: 'UNCALIBRATED' })], 501, () => 1000));
    // C.10.9.1.6: padding is tested as the raw word before sign extension.
    // 0x0800 is not a valid sign-extended SS12 word but is valid padding.
    // Keep white plateau segments on BOTH sides so a blank image cannot pass.
    await writeFile(join(directory, 'gap.dcm'), waveform(4, 'Padding gap',
      [channel({ label: 'Gap', bits: 12 })], 501, sample => sample >= 200 && sample <= 300 ? 0x0800 : 1000, 0x0800));
    viewer = await startViewer(binary, { OCELLI_PORT: String(await freePort()) });
    const receipt = await createHoverReceipt("waveform-readouts/default", viewer.url, binary);
    const { chromium } = await loadPlaywright(); browser = await chromium.launch();
    const page = await browser.newPage({ viewport: { width: 1100, height: 800 }, deviceScaleFactor: 1 });
    page.setDefaultTimeout(30000);
    const errors = [], requests = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('request', request => { if (new URL(request.url()).pathname === '/waveform') requests.push(request.headers()['x-ocelli-file'] || ''); });
    await page.addInitScript(() => {
      window.__f265ReadoutLabels = [];
      const original = CanvasRenderingContext2D.prototype.fillText;
      CanvasRenderingContext2D.prototype.fillText = function(...args) {
        if (this.canvas.classList.contains('view')) window.__f265ReadoutLabels.push({ canvas: this.canvas, text: args[0] });
        return Reflect.apply(original, this, args);
      };
    });
    await page.goto(viewer.url);
    await page.locator('#folder').setInputFiles(directory);
    await page.waitForFunction(() => seriesList.length === 4);
    // Folder opening may already select a waveform. Settle that real load
    // before counting explicit cases, so startup speed cannot alter the gold.
    await page.waitForFunction(() => activeViewport()?.signalDisplayed && !activeViewport().signalRequest && !activeViewport().signal.raf);
    const ids = await page.evaluate(() => Object.fromEntries(seriesList.map(series => {
      const file = series.images[0].file; return [file.name, filePosts.get(file)];
    })));
    let settledRequestCount = requests.length;
    async function select(title, filename) {
      assert.equal(requests.length, settledRequestCount, 'readouts and geometry changes do not fetch another record');
      const alreadyShown = await page.evaluate(filename => activeViewport()?.signalDisplayed
        && activeViewport().signal?.image.file.name === filename && !activeViewport().signalRequest, filename);
      if (!alreadyShown) await page.locator('#series-list button', { hasText: title }).click();
      await page.waitForFunction(filename => {
        const vp = activeViewport(), owner = vp?.signal;
        return owner && vp.signalDisplayed && owner.image.file.name === filename && !owner.raf
          && !vp.signalRequest && vp.dom.fault.hidden && vp.dom.fault.textContent === '';
      }, filename);
      assert.deepEqual(requests.slice(settledRequestCount), alreadyShown ? [] : [ids[filename]], 'only the explicitly selected new file is fetched');
      settledRequestCount = requests.length;
    }
    await select('Exact skew', 'skew.dcm');
    // Establish the plan's actual 600-device-pixel canvas using only normal
    // browser geometry. No canvas/header/view is replaced to manufacture golds.
    const width = await page.evaluate(() => activeViewport().dom.canvas.width);
    await page.setViewportSize({ width: 1100 + 600 - width, height: 800 });
    await page.waitForFunction(() => activeViewport().signal.width === 600 && activeViewport().dom.canvas.width === 600 && !activeViewport().signal.raf);
    const skew = await page.evaluate(() => ({ width: activeViewport().dom.canvas.width,
      span: activeViewport().signal.view.timeSpan, channels: activeViewport().signal.record.header.channels }));
    assert.equal(skew.width, 600); assert.equal(skew.span, .855);
    assert.deepEqual(skew.channels.map(c => [c.label, c.unit, c.timeOffsetSeconds]), [['Explicit', 'mV', 0], ['Source fallback', 'mV', .025]]);
    async function shiftedPicture() {
      return page.evaluate(() => {
        const canvas = activeViewport().dom.canvas, context = canvas.getContext('2d'), h = canvas.height / 2;
        const white = (x, lane) => {
          // Both lanes have [-2.5,.5]mV range. Plan S8 zero is h/3,
          // so the -1.5mV plateau is h/3 + .4h = 11h/15.
          const bytes = context.getImageData(x, Math.round((lane + 11 / 15) * h) - 2, 1, 5).data;
          for (let i = 0; i < bytes.length; i += 4) if (bytes[i + 1] > 0 && bytes[i + 1] === bytes[i + 2]
            && bytes[i] >= bytes[i + 1] && bytes[i + 3] === 255) return true;
          return false;
        };
        return { firstAt8: white(8, 0), secondAt8: white(8, 1), secondAt30: white(30, 1) };
      });
    }
    assert.deepEqual(await shiftedPicture(), { firstAt8: true, secondAt8: false, secondAt30: true });
    async function point(x, lane, count) {
      const box = await page.locator('.cell:not([hidden]) canvas.view').boundingBox();
      assert.ok(box);
      await page.mouse.move(box.x + x * box.width / 600, box.y + (lane + .5) * box.height / count);
      return page.locator('#ecg-readout').textContent();
    }
    const currentOwner = () => page.evaluate(selector => {
      const vp = activeViewport(), signal = vp.signal;
      return { current: vp.signalDisplayed && !vp.signalRequest && signalCurrent(vp, signal) &&
        signal.ui.readout === document.querySelector(selector), viewport: vp.cell, load: signal.load,
        file: signal.image.file.name, sop: signal.image.info.sopInstanceUid, frame: signal.image.frame,
        held: signal.fileId, deviceWidth: signal.width };
    }, waveformReadoutOutput);
    const before = receipt && await currentOwner();
    const countBeforeHover = requests.length;
    const hoverText = await point(368, 1, 2);
    assert.equal(hoverText, 'Source fallback: 0.525 s, 0.5 mV');
    if (receipt) {
      const control = page.locator(receipt.control), output = page.locator(waveformReadoutOutput);
      await receipt.finish({ before, after: await currentOwner(), text: hoverText,
        reads: { before: countBeforeHover, after: requests.length },
        control: { selector: receipt.control, visible: await control.isVisible(), enabled: await control.isEnabled() },
        output: { selector: waveformReadoutOutput, visible: await output.isVisible(), owned: before.current } });
    }
    // Neither skew element: sample250 still appears at 250/500=.5s.
    await select('Zero skew', 'unskewed.dcm');
    const zero = await page.evaluate(() => ({ span: activeViewport().signal.view.timeSpan,
      offsets: activeViewport().signal.record.header.channels.map(c => c.timeOffsetSeconds) }));
    assert.equal(zero.span, .83); assert.deepEqual(zero.offsets, [0, 0]);
    assert.deepEqual(await shiftedPicture(), { firstAt8: true, secondAt8: true, secondAt30: true });
    assert.equal(await point(600 * .5 / .83, 1, 2), 'Source fallback: 0.5 s, 0.5 mV');
    await select('Marked raw', 'raw.dcm');
    const raw = await page.evaluate(() => ({ channels: activeViewport().signal.record.header.channels,
      labels: window.__f265ReadoutLabels.filter(entry => entry.canvas === activeViewport().dom.canvas).map(entry => entry.text) }));
    assert.deepEqual(raw.channels.map(c => [c.label, c.unit, c.status]), [['Channel 1', '', 'UNCALIBRATED']]);
    assert.ok(raw.labels.some(label => label.includes('Channel 1') && label.includes('UNCALIBRATED')));
    assert.equal(await point(300, 0, 1), 'Channel 1: 0.502 s, 1000');
    await select('Padding gap', 'gap.dcm');
    const gap = await page.evaluate(() => {
      const vp = activeViewport(), canvas = vp.dom.canvas, context = canvas.getContext('2d');
      const whiteAt = x => {
        const bytes = context.getImageData(x, Math.round(canvas.height * .2) - 2, 1, 5).data;
        for (let i = 0; i < bytes.length; i += 4) if (bytes[i + 1] > 0 && bytes[i + 1] === bytes[i + 2]
          && bytes[i] >= bytes[i + 1] && bytes[i + 3] === 255) return true;
        return false;
      };
      return { width: canvas.width, before: whiteAt(180), gap: whiteAt(300), after: whiteAt(420),
        padding: vp.signal.record.header.paddingValue };
    });
    assert.deepEqual(gap, { width: 600, before: true, gap: false, after: true, padding: 0x0800 });
    assert.equal(await point(300, 0, 1), 'no sample');
    assert.equal(await point(180, 0, 1), 'Gap: 0.3 s, 1000');
    assert.deepEqual(errors, []);
    assert.equal(requests.length, settledRequestCount, 'final readouts reuse the held record');
    console.log(JSON.stringify({ scope: 'exact skew/nearest sample text, zero skew, raw status and padding gap', skew, zero, raw, gap }));
  } finally {
    try { if (browser) await browser.close(); }
    finally {
      try { await stopViewer(viewer?.child); }
      finally { if (directory) await rm(directory, { recursive: true, force: true }); }
    }
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });

