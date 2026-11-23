/* global seriesList */
// F-265 AC6/7/10/14. Synthetic ordinary format refusals through the real viewer.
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

function waveform(index, title, options = {}) {
  const sop = options.sop || '1.2.840.10008.5.1.4.1.1.9.1.2';
  const uid = '2.25.265600' + index;
  const meta = Buffer.concat([longEl(2, 1, 'OB', Buffer.from([0, 1])), el(2, 2, 'UI', sop),
    el(2, 3, 'UI', uid), el(2, 0x10, 'UI', '1.2.840.10008.1.2.1'), el(2, 0x12, 'UI', '2.25.265')]);
  const definitions = ['I', 'II', 'III'].map(label => Buffer.concat([
    el(0x3a, 0x203, 'SH', label), el(0x3a, 0x21a, 'US', u16(options.bits || 16)),
    el(0x3a, 0x210, 'DS', '0.001'), el(0x3a, 0x212, 'DS', '1'), el(0x3a, 0x213, 'DS', '0'),
    sequence(0x3a, 0x211, [Buffer.concat([el(8, 0x100, 'SH', 'mV'), el(8, 0x102, 'SH', 'UCUM'), el(8, 0x104, 'LO', 'millivolt')])]),
    ...(options.bothSkews ? [el(0x3a, 0x214, 'DS', '0'), el(0x3a, 0x215, 'DS', '0')] : [])
  ]));
  // PS3.3 C.10.9.1.7: 501 samples, 3 channels, one SS16 word each.
  // Required length = 501 * 3 * 2 = 3006 bytes. Keep malformed OW even.
  const data = Buffer.alloc(3006 + (options.extraBytes || 0));
  for (let sample = 0; sample < 501; sample++) for (let lane = 0; lane < 3; lane++) {
    const offset = 2 * (sample * 3 + lane);
    if (offset + 2 <= data.length) data.writeInt16LE(sample === 0 ? 0 : sample === 500 ? 1000 : 500, offset);
  }
  const group = Buffer.concat([el(0x3a, 5, 'US', u16(3)), el(0x3a, 0x10, 'UL', u32(501)),
    el(0x3a, 0x1a, 'DS', '500'), sequence(0x3a, 0x200, definitions),
    el(0x5400, 0x1004, 'US', u16(options.bits || 16)), el(0x5400, 0x1006, 'CS', 'SS'),
    longEl(0x5400, 0x1010, 'OW', data)]);
  return Buffer.concat([Buffer.alloc(128), Buffer.from('DICM'), el(2, 0, 'UL', u32(meta.length)), meta,
    el(8, 0x16, 'UI', sop), el(8, 0x18, 'UI', uid), el(8, 0x60, 'CS', 'ECG'), el(8, 0x103e, 'LO', title),
    el(0x20, 0xd, 'UI', '2.25.265600'), el(0x20, 0xe, 'UI', '2.25.265610' + index),
    sequence(0x5400, 0x100, Array.from({ length: options.groups ?? 1 }, () => group))]);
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
  const cases = [
    { title: 'Truncated samples', code: 'waveform-truncated', options: { extraBytes: -2 } },
    { title: 'Extra samples', code: 'waveform-extra', options: { extraBytes: 2 } },
    { title: 'Zero groups', code: 'waveform-groups', options: { groups: 0 } },
    { title: 'Two groups', code: 'waveform-groups', options: { groups: 2 } },
    { title: 'Both skew forms', code: 'waveform-skew', options: { bothSkews: true } },
    { title: 'Respiratory class', code: 'waveform-class', options: { sop: '1.2.840.10008.5.1.4.1.1.9.6.1' } },
    { title: 'General thirty two bit class', code: 'waveform-class', options: { sop: '1.2.840.10008.5.1.4.1.1.9.1.4' } },
    { title: 'Unsupported sample width', code: 'waveform-interpretation', options: { bits: 32 } }
  ];
  let directory, viewer, browser;
  try {
    directory = await mkdtemp(join(tmpdir(), 'ocelli-f265-format-refusals-'));
    await writeFile(join(directory, 'valid.dcm'), waveform(0, 'Valid recovery', { sop: '1.2.840.10008.5.1.4.1.1.9.1.1' }));
    for (const [index, entry] of cases.entries()) {
      entry.filename = 'refusal-' + index + '.dcm';
      await writeFile(join(directory, entry.filename), waveform(index + 1, entry.title, entry.options));
    }
    viewer = await startViewer(binary, { OCELLI_PORT: String(await freePort()) });
    const { chromium } = await loadPlaywright();
    browser = await chromium.launch();
    const page = await browser.newPage({ viewport: { width: 1100, height: 800 }, deviceScaleFactor: 1 });
    page.setDefaultTimeout(30000);
    const errors = [], requests = [], replies = [], observations = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('request', request => {
      if (new URL(request.url()).pathname === '/waveform') requests.push(request.headers()['x-ocelli-file'] || '');
    });
    page.on('response', response => {
      if (new URL(response.url()).pathname === '/waveform') replies.push({ id: response.request().headers()['x-ocelli-file'] || '',
        status: response.status(), code: response.headers()['x-ocelli-error'] || '' });
    });
    await page.goto(viewer.url);
    await page.locator('#folder').setInputFiles(directory);
    await page.waitForFunction(count => seriesList.length === count, cases.length + 1);
    const ids = await page.evaluate(() => Object.fromEntries(seriesList.map(series => {
      const file = series.images[0].file;
      return [file.name, filePosts.get(file)];
    })));
    assert.ok(Object.values(ids).every(id => typeof id === 'string' && id.length > 0));
    async function recover() {
      await page.locator('#series-list button', { hasText: 'Valid recovery' }).click();
      await page.waitForFunction(() => {
        const vp = activeViewport(), owner = vp?.signal, canvas = vp?.dom.canvas;
        if (!owner || !vp.signalDisplayed || owner.image.file.name !== 'valid.dcm' || owner.raf
          || vp.signalRequest || !vp.dom.fault.hidden || vp.dom.fault.textContent !== '') return false;
        const context = canvas.getContext('2d'), h = canvas.height / 3;
        // C.10.9 calibration gives .5mV at the middle plateau. The plan's
        // 1000uV range and 1.25 headroom place it at laneTop + .6h.
        return [0, 1, 2].every(lane => {
          const bytes = context.getImageData(Math.floor(canvas.width * .45), Math.round((lane + .6) * h) - 2, 1, 5).data;
          for (let i = 0; i < bytes.length; i += 4) if (bytes[i + 1] > 0 && bytes[i + 1] === bytes[i + 2]
            && bytes[i] >= bytes[i + 1] && bytes[i + 3] === 255) return true;
          return false;
        });
      });
    }
    await recover();
    for (const entry of cases) {
      const before = requests.length, responseBefore = replies.length;
      await page.locator('#series-list button', { hasText: entry.title, exact: false }).click();
      await page.waitForFunction(({ filename, code }) => {
        const vp = activeViewport();
        return vp && currentImage(vp)?.file.name === filename && !vp.signalRequest && !vp.signal
          && vp.signalDisplayed === false && !vp.dom.fault.hidden && vp.dom.fault.textContent === code
          && vp.dom.stage.hidden && vp.dom.frame.hidden;
      }, { filename: entry.filename, code: entry.code });
      assert.deepEqual(requests.slice(before), [ids[entry.filename]], 'the selected malformed file is the only waveform request');
      const response = replies.slice(responseBefore);
      assert.equal(response.length, 1);
      assert.equal(response[0].id, ids[entry.filename]);
      assert.equal(response[0].status, 400);
      assert.equal(response[0].code, entry.code);
      observations.push({ title: entry.title, code: entry.code, response: response[0] });
      await recover();
    }
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ scope: 'synthetic ordinary waveform format refusals and real trace recovery', observations }));
  } finally {
    try { if (browser) await browser.close(); }
    finally {
      try { await stopViewer(viewer?.child); }
      finally { if (directory) await rm(directory, { recursive: true, force: true }); }
    }
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
