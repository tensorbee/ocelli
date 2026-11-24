/* global seriesList */
// F-265 AC6/7/10/14. Synthetic ordinary format refusals through the real viewer.
import assert from 'node:assert/strict';
import { createServer } from 'node:net';
import { mkdtemp, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';

const root = process.env.F265_REPO || fileURLToPath(new URL('../../../../', import.meta.url));
const { startViewer, stopViewer } = await import(pathToFileURL(root + '/tools/bench/src/viewer_work.mjs'));
const { loadPlaywright } = await import(pathToFileURL(root + '/examples/folder-viewer/tests/browser/aspect.mjs'));
import { waveform, refusalCases } from './waveform-records.mjs';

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
  const cases = refusalCases;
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
