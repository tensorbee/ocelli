/* global seriesList, WheelEvent, requestAnimationFrame, remoteOwner, remotePairs, signalCurrent */
// Synthetic local waveform page control. No measurement, security or trap work.
// Extra real-pan and resize draft, pending independent preflight.
import { viewerAction } from "./viewer-tool.mjs";
import { newRemoteObservationPage } from "./dicomweb.mjs";
import assert from 'node:assert/strict';
import {createServer} from 'node:net';
import { Buffer } from 'node:buffer';
import { pathToFileURL, fileURLToPath } from 'node:url';
import { mkdtemp, readFile, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
const root = process.env.F265_REPO || fileURLToPath(new URL('../../../../', import.meta.url));
const { startViewer, stopViewer } = await import(pathToFileURL(root + '/tools/bench/src/viewer_work.mjs'));
const {loadPlaywright} = await import(pathToFileURL(root + '/examples/folder-viewer/tests/browser/aspect.mjs'));
const {startSyntheticDicomweb} = await import(pathToFileURL(root + '/examples/folder-viewer/tests/browser/dicomweb.mjs'));
import { file, traceWaveform, u16, u32, el, sequence, longEl } from './waveform-records.mjs';
import { createWaveformObserver, observeNativeEcg } from './waveform-case-receipts.mjs';
async function freePort() {
  const server = createServer();
  await new Promise((resolve, reject) => {server.once('error', reject); server.listen(0, '127.0.0.1', resolve);});
  const port = server.address().port;
  await new Promise(resolve => server.close(resolve));
  return port;
}
function image(index) {
  const data = Buffer.alloc(32); for (let i = 0; i < 32; i += 2) data.writeUInt16LE(128, i);
  return file('1.2.840.10008.5.1.4.1.1.7', '2.25.26501' + index, [el(8, 0x60, 'CS', 'OT'), el(0x20, 0xe, 'UI', '2.25.265010'), el(0x20, 0x13, 'IS', String(index)), el(0x28, 2, 'US', u16(1)), el(0x28, 4, 'CS', 'MONOCHROME2'), el(0x28, 0x10, 'US', u16(4)), el(0x28, 0x11, 'US', u16(4)), el(0x28, 0x100, 'US', u16(16)), el(0x28, 0x101, 'US', u16(16)), el(0x28, 0x102, 'US', u16(15)), el(0x28, 0x103, 'US', u16(0)), el(0x28, 0x1050, 'DS', '127.5'), el(0x28, 0x1051, 'DS', '255'), el(0x28, 0x1056, 'CS', 'LINEAR_EXACT'), longEl(0x7fe0, 0x10, 'OW', data)]);
}
async function main() {
  const binary = process.env.F265_VIEWER_BINARY;
  if (!binary) throw new Error('F265_VIEWER_BINARY must name a matched normal viewer build');
  let viewer, browser, directory, upstream;
  try {
    directory = await mkdtemp(join(tmpdir(), 'ocelli-f265-synthetic-'));
    await writeFile(join(directory, 'synthetic-ecg.dcm'), traceWaveform());
    await writeFile(join(directory, 'synthetic-caliper.dcm'), traceWaveform(true));
    for (const index of [1, 2]) await writeFile(join(directory, 'synthetic-image-' + index + '.dcm'), image(index));
    const port = await freePort();
    upstream = await startSyntheticDicomweb({origin: 'http://127.0.0.1:' + port,
      study: '2.25.265001', series: '2.25.265010', instances: [{uid: '2.25.265011', part10: image(1)}]});
    viewer = await startViewer(binary, {OCELLI_PORT: String(port),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url, OCELLI_VIEWER_WADO_URI_URL: upstream.url + '/wado'});
    const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
    const receipt = runId ? await createWaveformObserver({ runId, binary, viewerUrl: viewer.url,
      assets: JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, 'utf8')),
      waveformSha256: process.env.OCELLI_WAVEFORM_CASE_SHA256 }) : null;
    const caliperRunId = process.env.OCELLI_WORKFLOW_LOCAL_CALIPER_RUN;
    if (caliperRunId) assert.equal(binary, process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY);
    const caliperObserver = caliperRunId && await import("./local-caliper-case-receipts.mjs");
    const caliperReceipt = caliperObserver && await caliperObserver.createLocalCaliperObserver({
      runId: caliperRunId, binary, viewerUrl: viewer.url,
      assets: JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, 'utf8')),
      waveformSha256: process.env.OCELLI_WAVEFORM_CASE_SHA256,
    });
    const {chromium} = await loadPlaywright(); browser = await chromium.launch();
    const page = await newRemoteObservationPage(browser, {viewport: {width: 1100, height: 800}, deviceScaleFactor: 1});
    page.setDefaultTimeout(30000);
    const errors = [], requests = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('request', request => requests.push({path: new URL(request.url()).pathname, id: request.headers()['x-ocelli-file'] || ''}));
    await page.addInitScript(({ omitTrace }) => {
      window.__f265ThumbText = [];
      const original = CanvasRenderingContext2D.prototype.fillText;
      CanvasRenderingContext2D.prototype.fillText = function(...args) {
        if (this.canvas.classList.contains('thumb')) window.__f265ThumbText.push({canvas: this.canvas, text: args[0]});
        return Reflect.apply(original, this, args);
      };
      // Instrument sensitivity only: skip actual white trace strokes while
      // retaining the native canvas grid, baselines and label rendering.
      if (omitTrace) {
        const stroke = CanvasRenderingContext2D.prototype.stroke;
        CanvasRenderingContext2D.prototype.stroke = function(...args) {
          if (this.canvas.classList.contains('view') && this.strokeStyle === '#ffffff') return;
          return Reflect.apply(stroke, this, args);
        };
      }
    }, {omitTrace: process.env.F265_SKIP_WHITE_TRACE === '1'});
    await page.goto(viewer.url);
    // The installed Playwright requires a real directory for webkitdirectory.
    // Only generated synthetic files exist here, removed in finally.
    await page.locator('#folder').setInputFiles(directory);
    await page.waitForFunction(() => seriesList.length === 3 && activeViewport()?.paintedImage);
    const ecgId = await page.evaluate(() => {
      const file = seriesList.find(series => series.images[0]?.file.name === 'synthetic-ecg.dcm')?.images[0]?.file;
      return file ? filePosts.get(file) : null;
    });
    assert.ok(ecgId, 'waveform file must actually be held');
    const ecgButton = page.locator('#series-list button', {hasText: 'Trace synthetic'});
    const thumbnail = await ecgButton.locator('canvas').evaluate(canvas => {
      const data = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
      let ink = false;
      for (let i = 0; i < data.length; i += 4) if (data[i] || data[i + 1] || data[i + 2]) ink = true;
      return {ink, text: window.__f265ThumbText.filter(entry => entry.canvas === canvas).map(entry => entry.text)};
    });
    assert.equal(thumbnail.ink, true);
    assert.deepEqual(thumbnail.text, ['ECG']);
    assert.equal(requests.filter(r => r.path === '/waveform').length, 0, 'thumbnail must not request record');
    assert.equal(requests.filter(r => r.path === '/preview' && r.id === ecgId).length, 0, 'thumbnail must not preview waveform');
    await receipt?.reach(page);
    const recordReply = receipt && page.waitForResponse(response => new URL(response.url()).origin === new URL(viewer.url).origin &&
      new URL(response.url()).pathname === '/waveform' && response.request().method() === 'POST' &&
      response.request().headers()['x-ocelli-file'] === ecgId);
    await ecgButton.click();
    await page.waitForFunction(() => activeViewport()?.signalDisplayed === true);
    const picture = await page.evaluate(observe => {
      const vp = activeViewport(), canvas = vp.dom.canvas;
      const ctx = canvas.getContext('2d'), h = canvas.height / 3;
      const lanes = [0, 1, 2].map(lane => {
        let trace = false, label = false, background = true;
        const y = Math.round((lane + .6) * h);
        const strip = ctx.getImageData(Math.floor(canvas.width * .45), Math.max(0, y - 2), Math.max(1, Math.floor(canvas.width * .1)), 5).data;
        // White trace antialiasing adds green and blue. Red grids and the
        // brown baseline have no blue, and yellow labels are outside this strip.
        // This avoids requiring grayscale white over a coincident red grid.
        for (let i = 0; i < strip.length; i += 4) if (strip[i + 1] > 0 && strip[i + 1] === strip[i + 2] && strip[i] >= strip[i + 1] && strip[i + 3] === 255) trace = true;
        // A separate hand-derived off-trace band rejects a grid/label-only
        // picture being counted as a waveform. The only mid-duration trace
        // is the .5mV plateau at .6h, not this .4h band.
        const off = ctx.getImageData(Math.floor(canvas.width * .45), Math.max(0, Math.round((lane + .4) * h) - 2), Math.max(1, Math.floor(canvas.width * .1)), 5).data;
        for (let i = 0; i < off.length; i += 4) if (off[i + 2] > 0) background = false;
        const text = ctx.getImageData(5, Math.floor(lane * h), Math.min(120, canvas.width - 5), 18).data;
        for (let i = 0; i < text.length; i += 4) if (text[i] > 0 && text[i] === text[i + 1] && text[i + 2] === 0) label = true;
        return {trace, label, background};
      });
      const picture = {width: canvas.width, height: canvas.height, lanes, fault: vp.dom.fault.textContent};
      if (!observe) return picture;
      const signal = vp.signal;
      return { ...picture, owner: { source: signalCurrent(vp, signal) && signal.context === ctx ? 'local-current-waveform' : '',
        viewport: vp.cell, load: signal.load, file: signal.image.file.name, held: signal.fileId,
        sop: signal.image.info.sopInstanceUid, frame: signal.image.frame, samples: signal.record.samples.length,
        visible: canvas.checkVisibility({checkOpacity: true, checkVisibilityCSS: true}) } };
    }, Boolean(receipt));
    assert.ok(picture.width > 0 && picture.height >= 60);
    assert.deepEqual(picture.lanes, Array.from({length: 3}, () => ({trace: true, label: true, background: true})));
    assert.equal(picture.fault, '');
    assert.equal(requests.filter(r => r.path === '/waveform').length, 1);
    if (receipt) {
      const { owner, ...bitmap } = picture;
      receipt.settle({ owner, picture: bitmap, native: await observeNativeEcg(await recordReply),
        recordRequests: requests.filter(request => request.path === '/waveform').map(request => request.id) });
    }
    await page.waitForFunction(() => !document.getElementById('ecg-controls').hidden);
    const requestsBeforeControls = requests.filter(r => r.path === '/waveform').length;
    const controls = page.locator('#ecg-controls');
    const channel = controls.locator('label').filter({hasText: /^I$/}).locator('input');
    await channel.uncheck();
    await page.waitForFunction(() => activeViewport().signal.view.visible[0] === false && !activeViewport().signal.raf);
    await channel.check();
    await controls.getByLabel('Grid', {exact: true}).uncheck();
    await page.waitForFunction(() => activeViewport().signal.view.showGrid === false && !activeViewport().signal.raf);
    await controls.getByLabel('Grid', {exact: true}).check();
    const width = controls.getByLabel('Waveform line width');
    await width.fill('2.5'); await width.dispatchEvent('change');
    await page.waitForFunction(() => activeViewport().signal.view.lineWidth === 2.5 && !activeViewport().signal.raf);
    await controls.getByRole('button', {name: 'Amplitude +', exact: true}).click();
    await page.waitForFunction(() => activeViewport().signal.view.amplitudeScale === 2 && !activeViewport().signal.raf);
    await controls.getByRole('button', {name: 'Amplitude reset', exact: true}).click();
    const zoom = await page.evaluate(async () => {
      const vp = activeViewport(), owner = vp.signal, canvas = vp.dom.canvas, box = canvas.getBoundingClientRect();
      const event = fields => new WheelEvent('wheel', {bubbles: true, cancelable: true,
        clientX: box.left + box.width / 2, clientY: box.top + box.height / 2, deltaY: -400, ...fields});
      const originalSpan = owner.view.timeSpan;
      canvas.dispatchEvent(event({ctrlKey: true}));
      const time = {span: owner.view.timeSpan, scale: owner.view.amplitudeScale};
      canvas.dispatchEvent(event({shiftKey: true}));
      const amplitude = {span: owner.view.timeSpan, scale: owner.view.amplitudeScale};
      canvas.dispatchEvent(event({}));
      const uniform = {span: owner.view.timeSpan, scale: owner.view.amplitudeScale};
      canvas.dispatchEvent(event({deltaY: -1}));
      await new Promise(requestAnimationFrame);
      return {originalSpan, time, amplitude, uniform, small: {span: owner.view.timeSpan, scale: owner.view.amplitudeScale}};
    });
    assert.equal(zoom.time.span, zoom.originalSpan / 2); assert.equal(zoom.time.scale, 1);
    assert.equal(zoom.amplitude.span, zoom.time.span); assert.equal(zoom.amplitude.scale, 2);
    assert.equal(zoom.uniform.span, zoom.originalSpan / 4); assert.equal(zoom.uniform.scale, 4);
    assert.equal(zoom.small.span, zoom.uniform.span / 1.001734370234696);
    assert.equal(zoom.small.scale, zoom.uniform.scale * 1.001734370234696);
    assert.equal(requests.filter(r => r.path === '/waveform').length, requestsBeforeControls);
    // An actual captured pan moves the held signal without another record.
    const panBefore = await page.evaluate(() => {
      const vp = activeViewport(), owner = vp.signal, box = vp.dom.canvas.getBoundingClientRect();
      return {start: owner.view.timeStart, span: owner.view.timeSpan, offset: owner.view.amplitudeOffset,
        width: owner.width, height: owner.height, box: {x: box.x, y: box.y, width: box.width, height: box.height}};
    });
    const panX = panBefore.box.x + panBefore.box.width / 2, panY = panBefore.box.y + panBefore.box.height / 2;
    await page.mouse.move(panX, panY);
    assert.match(await page.locator('#ecg-readout').textContent(), /^II: /, 'pan starts with an actual channel readout');
    await page.mouse.down();
    await page.mouse.move(panX + 50, panY + 20); await page.mouse.up();
    const panAfter = await page.evaluate(() => ({start: activeViewport().signal.view.timeStart,
      offset: activeViewport().signal.view.amplitudeOffset, readout: document.getElementById('ecg-readout').textContent}));
    assert.equal(panAfter.start, panBefore.start - 50 * panBefore.span / panBefore.box.width);
    assert.equal(panAfter.offset, panBefore.offset - 20 * panBefore.height / panBefore.box.height);
    assert.equal(panAfter.readout, '', 'pan must retire the old-view point text');
    assert.equal(requests.filter(r => r.path === '/waveform').length, requestsBeforeControls);
    // AC20 diagnostic: actual visible image controls must refuse afresh.
    await page.waitForFunction(() => {
      const vp = activeViewport(), owner = vp?.signal;
      return owner && vp.signalDisplayed && !owner.raf && !owner.gesture && signalCurrent(vp, owner);
    });
    await page.evaluate(() => {
      const vp = activeViewport(); window.__f265RefusalOwner = vp.signal;
      window.__f265RefusalView = JSON.stringify(vp.signal.view);
      window.__f265RefusalImageState = JSON.stringify([vp.rotation, vp.flipH, vp.flipV, vp.invert, vp.windowChoice, vp.zoomMode, vp.scale, vp.panX, vp.panY, vp.overrideWindow, vp.draftWindow, vp.activePreset, vp.windowIndex]);
      window.__f265RefusalBitmap = vp.dom.canvas.toDataURL();
    });
    const refusedControls = ['reset', 'fit', 'invert', 'rotate', 'flip-h', 'flip-v', 'one-to-one', 'play',
      'tool-wl', 'tool-wlregion', 'tool-length', 'tool-rect', 'tool-text', 'key-image'];
    for (const id of refusedControls) {
      await page.evaluate(() => {document.getElementById('status').textContent = '';});
      await viewerAction(page.locator('#' + id), 'click');
      const refusal = await page.evaluate(async () => {
        await new Promise(requestAnimationFrame);
        const vp = activeViewport();
        return {text: document.getElementById('status').textContent,
          owner: vp.signal === window.__f265RefusalOwner,
          view: JSON.stringify(vp.signal.view) === window.__f265RefusalView,
          image: JSON.stringify([vp.rotation, vp.flipH, vp.flipV, vp.invert, vp.windowChoice, vp.zoomMode, vp.scale, vp.panX, vp.panY, vp.overrideWindow, vp.draftWindow, vp.activePreset, vp.windowIndex]) === window.__f265RefusalImageState,
          pixels: vp.dom.canvas.toDataURL() === window.__f265RefusalBitmap};
      });
      assert.deepEqual(refusal, {text: 'Not available on a waveform.', owner: true, view: true, image: true, pixels: true}, id + ' waveform refusal');
    }
    assert.equal(requests.filter(r => r.path === '/waveform').length, requestsBeforeControls);
    const caliperRequestStart = requests.filter(request => request.path === '/waveform').length;
    const caliperId = caliperReceipt && await page.evaluate(() => {
      const file = seriesList.find(series => series.images[0]?.file.name === 'synthetic-caliper.dcm')?.images[0]?.file;
      return file && filePosts.get(file);
    });
    if (caliperReceipt) assert(caliperId, 'the Caliper synthetic file was not held');
    const caliperRecord = caliperReceipt && page.waitForResponse(response => new URL(response.url()).origin === new URL(viewer.url).origin &&
      new URL(response.url()).pathname === '/waveform' && response.request().method() === 'POST' &&
      response.request().headers()['x-ocelli-file'] === caliperId);
    await page.locator('#series-list button', {hasText: 'Caliper synthetic'}).click();
    await page.waitForFunction(() => activeViewport()?.signalDisplayed && activeViewport().signal.image.file.name === 'synthetic-caliper.dcm'
      && !document.getElementById('ecg-controls').hidden);
    await page.locator('#ecg-controls').getByRole('button', {name: 'Amplitude −', exact: true}).click();
    await page.waitForFunction(() => activeViewport().signal.view.amplitudeScale === .5 && !activeViewport().signal.raf);
    const pinnedCaliper = caliperObserver && await caliperObserver.pinLocalCaliper(page);
    const caliperInitial = caliperObserver && await caliperObserver.captureLocalCaliper(page, pinnedCaliper);
    const caliperControl = caliperReceipt && await caliperReceipt.reach(page);
    const caliperButton = page.locator('#ecg-controls').getByRole('button', {name: 'Caliper', exact: true});
    await caliperButton.click();
    const caliperArmed = caliperReceipt && await caliperButton.getAttribute('aria-pressed');
    const caliperBox = await page.locator('.cell.active canvas.view').boundingBox();
    assert.ok(caliperBox);
    // Shared native calibration: stored1000*.002-1.5=.5mV;
    // stored0*.002-1.5=-1.5mV at sample500, 500Hz =>1s and2mV.
    await page.mouse.move(caliperBox.x, caliperBox.y + caliperBox.height * .1);
    await page.mouse.down();
    await page.mouse.move(caliperBox.x + caliperBox.width * 500 / 501, caliperBox.y + caliperBox.height * .8);
    await page.mouse.up();
    assert.equal(await page.locator('#ecg-caliper-readout').textContent(), '1 s, 2 mV');
    const caliperGesture = caliperObserver && await caliperObserver.captureLocalCaliper(page, pinnedCaliper);
    const resizeBefore = await page.evaluate(() => {
      window.__f265ResizeOwner = activeViewport().signal;
      const owner = activeViewport().signal;
      return {width: owner.width, height: owner.height, view: JSON.stringify(owner.view)};
    });
    const beforeResizeRequests = requests.filter(r => r.path === '/waveform').length;
    await page.setViewportSize({width: 1180, height: 860});
    await page.waitForFunction(({width, height}) => {
      const vp = activeViewport(), owner = vp.signal;
      return owner === window.__f265ResizeOwner && !owner.raf && (owner.width !== width || owner.height !== height);
    }, resizeBefore);
    const resizeAfter = await page.evaluate(() => {
      const vp = activeViewport(), owner = vp.signal, canvas = vp.dom.canvas, ctx = canvas.getContext('2d');
      const h = canvas.height / 3;
      // At500Hz the samples after index0 are -1.5mV, group[-1.5,.5].
      // Baseline is .4h from minimum-1.5, range2 and factor1.25.
      // Half amplitude adds .3h, placing that plateau safely inside at .7h.
      const traces = [0, 1, 2].map(lane => {
        const data = ctx.getImageData(Math.floor(canvas.width * .45), Math.round((lane + .7) * h) - 2,
          Math.max(1, Math.floor(canvas.width * .1)), 5).data;
        for (let i = 0; i < data.length; i += 4) if (data[i + 1] > 0 && data[i + 1] === data[i + 2] && data[i] >= data[i + 1] && data[i + 3] === 255) return true;
        return false;
      });
      return {same: owner === window.__f265ResizeOwner, view: JSON.stringify(owner.view), traces,
        readout: document.getElementById('ecg-readout').textContent,
        caliper: document.getElementById('ecg-caliper-readout').textContent};
    });
    assert.equal(resizeAfter.same, true); assert.equal(resizeAfter.view, resizeBefore.view);
    assert.deepEqual(resizeAfter.traces, [true, true, true]);
    assert.equal(resizeAfter.readout, ''); assert.equal(resizeAfter.caliper, '');
    assert.equal(requests.filter(r => r.path === '/waveform').length, beforeResizeRequests);
    const caliperResize = caliperObserver && await caliperObserver.captureLocalCaliper(page, pinnedCaliper);
    if (pinnedCaliper) await pinnedCaliper.dispose();
    await page.keyboard.press('Escape');
    assert.equal(await page.locator('#ecg-caliper-readout').textContent(), '');
    assert.equal(await page.locator('#ecg-controls').getByRole('button', {name: 'Caliper', exact: true}).getAttribute('aria-pressed'), 'false');
    const caliperWitness = caliperReceipt && {
      control: caliperControl, initial: caliperInitial, gesture: caliperGesture, resize: caliperResize, traces: resizeAfter.traces,
      pressed: { armed: caliperArmed, cleared: await caliperButton.getAttribute('aria-pressed') },
      native: await observeNativeEcg(await caliperRecord),
      recordRequests: requests.filter(request => request.path === '/waveform').slice(caliperRequestStart).map(request => request.id),
    };
    const localBeforeRemote = await page.evaluate(() => {
      const vp = activeViewport(), owner = vp.signal;
      window.__f265BeforeRemoteOwner = owner;
      window.__f265BeforeRemoteRecord = owner.record;
      window.__f265OldAmplitudeButton = Array.from(document.querySelectorAll('#ecg-controls button')).find(n => n.textContent === 'Amplitude +');
      return {view: JSON.stringify(owner.view), load: vp.loadToken, requests: owner.image.file.name};
    });
    const beforeRemoteRequests = requests.filter(r => r.path === '/waveform').length;
    await page.click('#source-dicomweb');
    await page.locator('#remote-list button', {hasText: '2.25.265001'}).click();
    await page.locator('#remote-list button', {hasText: '2.25.265010'}).click();
    await page.locator('#remote-list button', {hasText: '2.25.265011'}).click();
    await page.waitForFunction(() => document.getElementById('remote-state').textContent ===
      'The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.');
    await page.click('#remote-display');
    await page.waitForFunction(() => activeViewport().remoteDisplayed && remoteOwner?.publishedFrame === 0);
    const remoteShown = await page.evaluate(() => {
      const vp = activeViewport(), canvas = remotePairs.get(remoteOwner.spawn).canvas;
      const scratch = document.createElement('canvas'); scratch.width = canvas.width; scratch.height = canvas.height;
      const ctx = scratch.getContext('2d'); ctx.drawImage(canvas, 0, 0);
      window.__f265OldAmplitudeButton.click();
      return {pixel: Array.from(ctx.getImageData(Math.floor(canvas.width / 2), Math.floor(canvas.height / 2), 1, 1).data),
        same: vp.signal === window.__f265BeforeRemoteOwner && vp.signal.record === window.__f265BeforeRemoteRecord,
        view: JSON.stringify(vp.signal.view), load: vp.loadToken, controlsHidden: document.getElementById('ecg-controls').hidden,
        visible: vp.dom.remoteWrap.hidden === false && vp.dom.remoteWrap.firstElementChild === canvas};
    });
    assert.deepEqual(remoteShown.pixel, [128, 128, 128, 255]);
    assert.equal(remoteShown.same, true); assert.equal(remoteShown.view, localBeforeRemote.view);
    assert.equal(remoteShown.load, localBeforeRemote.load); assert.equal(remoteShown.controlsHidden, true);
    assert.equal(remoteShown.visible, true, 'the sampled remote canvas must actually own the visible wrapper');
    await page.click('#remote-local');
    await page.waitForFunction(() => !activeViewport().remoteDisplayed && activeViewport().signalDisplayed
      && !document.getElementById('ecg-controls').hidden && !activeViewport().signal.raf);
    const localAfterRemote = await page.evaluate(() => {
      const vp = activeViewport(), owner = vp.signal;
      window.__f265OldAmplitudeButton.click();
      const canvas = vp.dom.canvas, ctx = canvas.getContext('2d'), h = canvas.height / 3;
      const traces = [0, 1, 2].map(lane => {
        const data = ctx.getImageData(Math.floor(canvas.width * .45), Math.round((lane + .7) * h) - 2,
          Math.max(1, Math.floor(canvas.width * .1)), 5).data;
        for (let i = 0; i < data.length; i += 4) if (data[i + 1] > 0 && data[i + 1] === data[i + 2] && data[i] >= data[i + 1] && data[i + 3] === 255) return true;
        return false;
      });
      return {same: owner === window.__f265BeforeRemoteOwner && owner.record === window.__f265BeforeRemoteRecord,
        view: JSON.stringify(owner.view), load: vp.loadToken, traces,
        remoteGone: vp.dom.remoteWrap.hidden && vp.dom.remoteWrap.childElementCount === 0};
    });
    assert.equal(localAfterRemote.same, true); assert.equal(localAfterRemote.view, localBeforeRemote.view);
    assert.equal(localAfterRemote.load, localBeforeRemote.load);
    assert.deepEqual(localAfterRemote.traces, [true, true, true]);
    assert.equal(localAfterRemote.remoteGone, true);
    assert.equal(requests.filter(r => r.path === '/waveform').length, beforeRemoteRequests);
    // Actual committed cell hide/reveal keeps its held record without a refetch.
    await page.click('#source-dicomweb');
    await page.waitForFunction(() => document.getElementById('remote').hidden);
    await viewerAction(page.locator('#layout'), "click");
    await page.locator('#layout-picker [data-columns="2"][data-rows="1"]').click();
    await page.locator('.cell[data-cell="1"]').click();
    await page.locator('#series-list button', {hasText: 'Caliper synthetic'}).click();
    await page.waitForFunction(() => activeViewport()?.cell === 1 && activeViewport().signalDisplayed
      && activeViewport().signal?.image.file.name === 'synthetic-caliper.dcm' && !activeViewport().signal.raf);
    await page.locator('#ecg-controls').getByRole('button', {name: 'Amplitude −', exact: true}).click();
    await page.waitForFunction(() => activeViewport().signal.view.amplitudeScale === .5 && !activeViewport().signal.raf);
    const layoutBefore = await page.evaluate(() => {
      const vp = activeViewport(), owner = vp.signal;
      window.__f265LayoutOwner = owner; window.__f265LayoutRecord = owner.record;
      window.__f265LayoutOldButton = Array.from(document.querySelectorAll('#ecg-controls button')).find(n => n.textContent === 'Amplitude +');
      return {view: JSON.stringify(owner.view), load: vp.loadToken};
    });
    const beforeHideRequests = requests.filter(r => r.path === '/waveform').length;
    await viewerAction(page.locator('#layout'), "click");
    await page.locator('#layout-picker [data-columns="1"][data-rows="1"]').click();
    const hiddenSignal = await page.evaluate(() => {
      const vp = viewports[1], owner = vp.signal; window.__f265LayoutOldButton.click();
      return {hidden: vp.dom.cell.hidden, owner: owner === window.__f265LayoutOwner,
        record: owner.record === window.__f265LayoutRecord, view: JSON.stringify(owner.view),
        notEligible: !signalCurrent(vp, owner), retired: owner.ui === null && !owner.raf && owner.readyDone};
    });
    assert.equal(hiddenSignal.hidden, true); assert.equal(hiddenSignal.owner, true); assert.equal(hiddenSignal.record, true);
    assert.equal(hiddenSignal.view, layoutBefore.view); assert.equal(hiddenSignal.notEligible, true); assert.equal(hiddenSignal.retired, true);
    await viewerAction(page.locator('#layout'), "click");
    await page.locator('#layout-picker [data-columns="2"][data-rows="1"]').click();
    await page.waitForFunction(() => !viewports[1].dom.cell.hidden && viewports[1].signalDisplayed && !viewports[1].signal.raf);
    await page.locator('.cell[data-cell="1"]').click();
    const revealedSignal = await page.evaluate(() => {
      const vp = viewports[1], owner = vp.signal; window.__f265LayoutOldButton.click();
      const canvas = vp.dom.canvas, ctx = canvas.getContext('2d'), h = canvas.height / 3;
      const traces = [0, 1, 2].map(lane => {
        const data = ctx.getImageData(Math.floor(canvas.width * .45), Math.round((lane + .7) * h) - 2,
          Math.max(1, Math.floor(canvas.width * .1)), 5).data;
        for (let i = 0; i < data.length; i += 4) if (data[i + 1] > 0 && data[i + 1] === data[i + 2] && data[i] >= data[i + 1] && data[i + 3] === 255) return true;
        return false;
      });
      return {same: owner === window.__f265LayoutOwner && owner.record === window.__f265LayoutRecord,
        view: JSON.stringify(owner.view), qualified: signalCurrent(vp, owner), load: vp.loadToken, traces};
    });
    assert.equal(revealedSignal.same, true); assert.equal(revealedSignal.view, layoutBefore.view);
    assert.equal(revealedSignal.qualified, true); assert.ok(revealedSignal.load > layoutBefore.load);
    assert.deepEqual(revealedSignal.traces, [true, true, true]);
    assert.equal(requests.filter(r => r.path === '/waveform').length, beforeHideRequests);
    await viewerAction(page.locator('#layout'), "click");
    await page.locator('#layout-picker [data-columns="1"][data-rows="1"]').click();
    await page.locator('#series-list button', {hasText: 'OT'}).click();
    await page.waitForFunction(() => {
      const vp = activeViewport(), canvas = vp?.dom.canvas;
      if (!vp || vp.signalDisplayed || vp.signal || vp.paintedImage?.info?.modality !== 'OT'
        || canvas.width !== 4 || canvas.height !== 4) return false;
      const pixel = canvas.getContext('2d').getImageData(1, 1, 1, 1).data;
      return pixel[0] === 128 && pixel[1] === 128 && pixel[2] === 128 && pixel[3] === 255;
    });
    assert.deepEqual(errors, []);
    // F-265 AC29 appended normal-UI scenarios: the mixed-unit paper grid on
    // real committed canvas pixels. They run on the already-running ordinary
    // page and viewer, upload a second ordinary temporary folder through the
    // ordinary #folder input (page readFolder resets seriesList on a second
    // upload), select series through the ordinary series buttons, and start
    // no browser, viewer, build or measurement. Every gold below is computed
    // here from the fixture values and the plan's rules, never read from the
    // product's painter, paperGridPx or a prepared draw.
    {
      const directory2 = await mkdtemp(join(tmpdir(), 'ocelli-f265-grid-'));
      try {
        // PS3.3 C.10.9 fixtures. Four-channel General ECG Waveform Storage
        // 1.2.840.10008.5.1.4.1.1.9.1.2, SS 16 bit, 501 samples at 500 Hz.
        // (1.2.840.10008.5.1.4.1.1.9.1.1 is 12-lead ECG Waveform Storage, so
        // the General ECG UID .9.1.2 is the one that makes this comment
        // true.) The Type 1 Waveform Originality (003A,0004) sits at the
        // multiplex group level and every channel item carries a Type 1
        // Channel Source Sequence (003A,0208).
        // Each lane's first sample is its minimum, its last its maximum, and
        // the constant middle plateau sits between that lane's horizontal
        // grid lines so the white trace never covers a probed grid row.
        // Approved interpretation: value = stored * sensitivity * correction
        // + baseline, with correction 1 and baseline 0 everywhere, except
        // the UNCALIBRATED lane, which is carried raw: its sensitivity 0.5
        // never applies, so a reader that applied the calibration would
        // read 500 where the raw value is 1000.
        function gridChannel(label, unit, status, sensitivity) {
          // Channel item elements in ascending tag order per PS3.5 7.1:
          // (003A,0203), (003A,0205) when present, (003A,0208), (003A,0210),
          // (003A,0211), (003A,0212), (003A,0213), (003A,021A). The Channel
          // Source item carries a code value, a coding scheme designator and
          // a code meaning, the Type 1 contents of C.10.9's Channel Source
          // Sequence, its designator 99OCELLI a private scheme under PS3.3
          // section 8.2's reserved 99 prefix. The viewer's label chain reads
          // Channel Label first, so the AC11 label order is unchanged.
          return Buffer.concat([
            el(0x3a, 0x203, 'SH', label),
            ...(status ? [el(0x3a, 0x205, 'CS', status)] : []),
            sequence(0x3a, 0x208, [Buffer.concat([el(8, 0x100, 'SH', label), el(8, 0x102, 'SH', '99OCELLI'),
              el(8, 0x104, 'LO', label + ' synthetic channel')])]),
            el(0x3a, 0x210, 'DS', sensitivity),
            sequence(0x3a, 0x211, [Buffer.concat([el(8, 0x100, 'SH', unit), el(8, 0x102, 'SH', 'UCUM'),
              el(8, 0x104, 'LO', unit === 'uV' ? 'microvolt' : unit === 'mV' ? 'millivolt' : 'millimeter of mercury')])]),
            el(0x3a, 0x212, 'DS', '1'), el(0x3a, 0x213, 'DS', '0'),
            el(0x3a, 0x21a, 'US', u16(16)),
          ]);
        }
        function gridWaveform(index, title, channels, valueAt) {
          const data = Buffer.alloc(501 * 4 * 2);
          for (let i = 0; i < 501; i++) for (let c = 0; c < 4; c++) data.writeInt16LE(valueAt(i, c), (i * 4 + c) * 2);
          const group = Buffer.concat([el(0x3a, 4, 'CS', 'ORIGINAL'), el(0x3a, 5, 'US', u16(4)), el(0x3a, 0x10, 'UL', u32(501)),
            el(0x3a, 0x1a, 'DS', '500'), el(0x3a, 0x20, 'SH', 'synthetic'), sequence(0x3a, 0x200, channels),
            el(0x5400, 0x1004, 'US', u16(16)), el(0x5400, 0x1006, 'CS', 'SS'), longEl(0x5400, 0x1010, 'OW', data)]);
          return file('1.2.840.10008.5.1.4.1.1.9.1.2', '2.25.26580' + index,
            [el(8, 0x60, 'CS', 'ECG'), el(8, 0x103e, 'LO', title), el(0x20, 0xe, 'UI', '2.25.26581' + index),
              sequence(0x5400, 0x100, [group])]);
        }
        await writeFile(join(directory2, 'grid-mixed.dcm'), gridWaveform(1, 'Grid mixed units', [
          gridChannel('V1', 'uV', null, '1'), gridChannel('V2', 'mV', null, '0.001'),
          gridChannel('P1', 'mm[Hg]', null, '1'), gridChannel('R1', 'uV', 'UNCALIBRATED', '0.5')],
          (i, c) => [[-500, 250, 500], [-100, 250, 300], [0, 25, 200], [-3000, 1000, 3000]][c][i === 0 ? 0 : i === 500 ? 2 : 1]));
        await writeFile(join(directory2, 'grid-mv-first.dcm'), gridWaveform(2, 'Grid mV first', [
          gridChannel('M1', 'mV', null, '0.001'), gridChannel('V2', 'uV', null, '1'),
          gridChannel('P1', 'mm[Hg]', null, '1'), gridChannel('R1', 'uV', 'UNCALIBRATED', '0.5')],
          (i, c) => [[-100, 250, 300], [-300, 0, 300], [0, 25, 200], [-3000, 1000, 3000]][c][i === 0 ? 0 : i === 500 ? 2 : 1]));
        await writeFile(join(directory2, 'grid-floor.dcm'), gridWaveform(3, 'Grid below floor', [
          gridChannel('C1', 'uV', null, '1'), gridChannel('C2', 'uV', null, '1'),
          gridChannel('C3', 'uV', null, '1'), gridChannel('C4', 'uV', null, '1')],
          (i, c) => [[-1000, 0, 1000], [-500, 100, 500], [-500, 100, 500], [-500, 100, 500]][c][i === 0 ? 0 : i === 500 ? 2 : 1]));
        await writeFile(join(directory2, 'grid-nohgrid.dcm'), gridWaveform(4, 'Grid no hgrid', [
          gridChannel('D1', 'uV', null, '1'), gridChannel('D2', 'uV', null, '1'),
          gridChannel('D3', 'uV', null, '1'), gridChannel('D4', 'uV', null, '1')],
          (i) => [-4000, 0, 4000][i === 0 ? 0 : i === 500 ? 2 : 1]));
        // The plan's rules restated as arithmetic. laneH = height /
        // visibleCount, basePxPerUnit = laneH / (groupRange * 1.25), the zero
        // baseline = laneBottom + ownFixedUnitMin * basePxPerUnit -
        // amplitudeOffset (with the UNSCALED fit in the px-per-unit term, so
        // amplitude zoom never relocates the zero line while an accumulated
        // vertical pan offset moves every lane's zero line and lattice with
        // it), paper lines laid out from each lane's own zero line at absolute
        // rows y = baseline + k * pitch clipped to [laneTop, laneBottom],
        // majors every fifth minor, uV groups at fixed 100 uV minors and 500
        // uV majors, every other group at the adaptive 100-unit rule doubled
        // in pixel pitch until it clears the 8 device pixel floor, and the
        // view's amplitudeScale multiplying pitches and trace y only.
        const LANE_FACTOR = 1.25, GRID_FLOOR = 8;
        function paperPitches(laneH, range, unit, scale) {
          const pxPerUnit = (laneH / (range * LANE_FACTOR)) * scale;
          if (unit === 'uV') {
            const minor = 100 * pxPerUnit, major = 500 * pxPerUnit;
            return {minor: minor >= GRID_FLOOR ? minor : null, major: major >= GRID_FLOOR ? major : null};
          }
          let step = 100 * pxPerUnit;
          while (step < GRID_FLOOR) step *= 2;
          return {minor: step, major: 5 * step};
        }
        function gridGolds(lanes, laneH, scale, offset = 0) {
          const height = laneH * lanes.filter(lane => !lane.hidden).length, ranges = new Map();
          for (const lane of lanes) {
            // Closed conversion uV, mV, V to uV by 1, 1000, 1000000. Other
            // calibrated codes form exact-code groups. Empty units and
            // status containing UNCALIBRATED share one raw group, so the
            // raw lane never joins the voltage union.
            const conv = lane.group === 'uV' ? (lane.unit === 'mV' ? 1000 : lane.unit === 'V' ? 1000000 : 1) : 1;
            // The raw group is carried raw: the stored value grids and reads
            // as-is and the channel's own sensitivity never applies, so the
            // UNCALIBRATED lane at sensitivity 0.5 keeps every grid gold.
            lane.cal = lane.group === '' ? lane.raw.slice() : lane.raw.map(value => value * lane.sens * conv);
            const range = ranges.get(lane.group) ?? [Infinity, -Infinity];
            range[0] = Math.min(range[0], lane.cal[0], 0);
            range[1] = Math.max(range[1], lane.cal[2], 0);
            ranges.set(lane.group, range);
          }
          const red = new Set(), brown = new Set(), traceRows = new Set(), zeroRows = new Set(), prepared = [];
          let visibleIndex = -1;
          lanes.forEach(lane => {
            // Hidden channels keep their extrema in the group union above
            // but draw nothing and take no lane row.
            if (lane.hidden) return;
            visibleIndex += 1;
            const [groupMin, groupMax] = ranges.get(lane.group);
            const range = Math.max(1, groupMax - groupMin);
            const fit = laneH / (range * LANE_FACTOR), top = visibleIndex * laneH, bottom = top + laneH;
            const baseline = bottom + lane.cal[0] * fit - offset;
            const pitches = paperPitches(laneH, range, lane.group, scale);
            const pitch = pitches.minor ?? pitches.major;
            // Lines laid out from the lane's zero line at absolute rows
            // baseline + k * pitch clipped to [laneTop, laneBottom], each
            // tagged with whether it is a major, a multiple of the major
            // pitch (majors every fifth minor as cornerstone's ratio).
            const lines = [];
            if (pitch !== null) {
              const kMin = Math.ceil((top - baseline) / pitch), kMax = Math.floor((bottom - baseline) / pitch);
              const majorEvery = pitches.major === null ? 0 : Math.round(pitches.major / pitch);
              for (let k = kMin; k <= kMax; k += 1) {
                lines.push({y: baseline + k * pitch, major: majorEvery > 0 && k % majorEvery === 0});
              }
            }
            const traceY = baseline - lane.cal[1] * fit * scale;
            prepared.push({label: lane.label, group: lane.group, range, fit, baseline, pitch,
              majorPitch: pitches.major, lines, traceY});
            for (const line of lines) for (const row of [Math.round(line.y) - 1, Math.round(line.y)]) {
              if (row >= 0 && row < height) red.add(row);
            }
            // The 2 device pixel brown zero baseline overpaints the grid
            // line at the zero row. Every visible lane's zero rows land in
            // one shared set, deleted from the red set once after the loop
            // and reused by the observability rule below, because a brown
            // stroke that lands in another lane, as V2's does at 308 under
            // the offset, overpaints whatever lane's line is there.
            zeroRows.add(Math.round(baseline));
            zeroRows.add(Math.round(baseline) - 1);
            for (const row of [Math.round(traceY) - 1, Math.round(traceY)]) {
              if (row >= 0 && row < height) traceRows.add(row);
            }
            // A white plateau trace off the zero line leaves the baseline
            // rows exactly #7f4c00. A trace on it half-covers both rows.
            if (Number.isInteger(baseline) && Math.round(traceY) !== Math.round(baseline)) {
              brown.add(Math.round(baseline) - 1);
              brown.add(Math.round(baseline));
            }
          });
          // One set of all visible lanes' zero rows deletes the red rows
          // under every lane's brown stroke, so a lattice line under
          // another lane's stroke is excluded by the observability rule
          // below rather than declared observable and failed spuriously.
          for (const row of zeroRows) red.delete(row);
          // The white plateau trace overpaints any grid line beneath it.
          for (const row of traceRows) red.delete(row);
          // Observability, decided here against the gold's own deletions and
          // bounds, never against the observed column. A line is excluded
          // with its reason when no honest two-row red sum exists for it,
          // and assertLattice asserts both rows of every remaining line red
          // before classifying, so the classifier stands without the exact
          // set running first.
          const pairs = [];
          for (const lane of prepared) for (const line of lane.lines) {
            pairs.push({lane, line, rows: [Math.round(line.y) - 1, Math.round(line.y)]});
          }
          for (const entry of pairs) {
            entry.line.reason = Math.round(entry.line.y) === 0
              ? 'single-row edge line at y = 0'
              : Math.round(entry.line.y) === height
                ? 'single-row edge line at the canvas bottom'
                : entry.rows.some(row => zeroRows.has(row))
                  ? 'brown zero line overpaint'
                  : entry.rows.some(row => traceRows.has(row))
                    ? 'trace overpaint'
                    : pairs.some(other => other !== entry && other.lane !== entry.lane
                      && other.rows.some(row => entry.rows.includes(row)))
                      ? 'lane boundary shared row'
                      : null;
            entry.line.observable = entry.line.reason === null;
          }
          // A row pair shared by two lanes' lines reads a two-line composite,
          // about 188 to 190 for two majors and about 94 for two minors, so a
          // shared minor row would classify as a major and fail spuriously.
          // No fixture in this file produces one, and the golds assert it so a
          // future fixture cannot trip the classifier silently.
          for (const a of pairs) for (const b of pairs) {
            if (a === b || a.lane === b.lane) continue;
            if (a.rows.some(row => b.rows.includes(row))) {
              assert.ok(a.line.major && b.line.major, 'shared lattice row pair between lanes '
                + a.lane.label + ' at ' + a.line.y + ' and ' + b.lane.label + ' at ' + b.line.y
                + ' must be two majors, not a minor composite');
            }
          }
          return {lanes: prepared, height, red: [...red].sort((a, b) => a - b),
            brown: [...brown].sort((a, b) => a - b)};
        }
        // Fixture lane tables. group '' is the one raw group. Controls are
        // hand-picked rows between the expected lines, each clear of the
        // white plateau trace rows, the 2 px brown baseline rows and the
        // label box, chosen so the plan's named wrong implementations paint
        // at least one of them red. Every control-row assertion runs before
        // the exact-set deepEqual of the same column, so a control failing
        // is reported as a control failure and names the wrong
        // implementation instead of a row-set mismatch.
        const gridFixtures = [
          { title: 'Grid mixed units', file: 'grid-mixed.dcm', scale: 1,
            channels: [['V1', 'uV', null], ['V2', 'mV', null], ['P1', 'mm[Hg]', null], ['R1', '', 'UNCALIBRATED']],
            labels: ['P1 (mm[Hg])', 'R1 (UNCALIBRATED)', 'V1 (uV)', 'V2 (mV)'],
            lanes: [
              { label: 'V1', unit: 'uV', group: 'uV', sens: 1, raw: [-500, 250, 500] },
              { label: 'V2', unit: 'mV', group: 'uV', sens: 0.001, raw: [-100, 250, 300] },
              { label: 'P1', unit: 'mm[Hg]', group: 'mm[Hg]', sens: 1, raw: [0, 25, 200] },
              { label: 'R1', unit: 'uV', group: '', sens: 0.5, raw: [-3000, 1000, 3000] },
            ],
            // V1: rows between the 12 px lines through zero line 90. A
            // 6 px minor lattice, the 8 px floor ignored, paints every one.
            controls: [
              [12, 24, 36, 48, 72, 84, 96, 108, 120, 132, 144],
              // V2: same 12 px pitch, zero line 288 not 300.
              [162, 174, 186, 198, 210, 222, 234, 246, 270, 282, 294],
              // P1: one global scale would fit 0.12 px per unit and paint a
              // 12 px lattice through 450, hitting every row here.
              [342, 354, 366, 378],
              // R1: a bottom-anchored lattice through 600 would paint the
              // rows congruent 0 mod 8 instead of 4 mod 8.
              [456, 472, 488, 504, 528, 536, 552, 568, 584, 600],
            ],
            zoomControls: [
              // Scale 2: a grid left unzoomed paints every lane 0 and lane 1
              // control and lane 2's 390 row, so the exact red row set and
              // these controls reject it together.
              [6, 54, 78, 102, 126, 150],
              [156, 180, 204, 252, 276, 300],
              [342, 354, 366, 378, 390],
              [456, 472, 488, 504, 528, 536, 552, 568, 584, 600],
            ] },
          { title: 'Grid mV first', file: 'grid-mv-first.dcm', scale: 1,
            channels: [['M1', 'mV', null], ['V2', 'uV', null], ['P1', 'mm[Hg]', null], ['R1', '', 'UNCALIBRATED']],
            labels: ['M1 (mV)', 'P1 (mm[Hg])', 'R1 (UNCALIBRATED)', 'V2 (uV)'],
            lanes: [
              { label: 'M1', unit: 'mV', group: 'uV', sens: 0.001, raw: [-100, 250, 300] },
              { label: 'V2', unit: 'uV', group: 'uV', sens: 1, raw: [-300, 0, 300] },
              { label: 'P1', unit: 'mm[Hg]', group: 'mm[Hg]', sens: 1, raw: [0, 25, 200] },
              { label: 'R1', unit: 'uV', group: '', sens: 0.5, raw: [-3000, 1000, 3000] },
            ],
            // M1: the uV-normalised 20 and 100 px spacing with zero line
            // 130. Scaling mV separately fits the lane alone to its 400 uV
            // range, 30 px minors through zero line 120, painting controls
            // 60 and 120 red. The floor applied in mV clamps the 0.6 mV
            // union to 1 mV and draws 12 px minors through zero line 138,
            // which these controls miss: the exact red row set and the
            // brown zero row staying at 130 reject it instead.
            controls: [
              [20, 40, 60, 100, 120, 140],
              [170, 190, 210, 230, 250, 270, 290],
              [342, 354, 366, 378],
              [456, 472, 488, 504, 528, 536, 552, 568, 584, 600],
            ] },
          { title: 'Grid below floor', file: 'grid-floor.dcm', scale: 1,
            channels: [['C1', 'uV', null], ['C2', 'uV', null], ['C3', 'uV', null], ['C4', 'uV', null]],
            labels: ['C1 (uV)', 'C2 (uV)', 'C3 (uV)', 'C4 (uV)'],
            lanes: [
              { label: 'C1', unit: 'uV', group: 'uV', sens: 1, raw: [-1000, 0, 1000] },
              { label: 'C2', unit: 'uV', group: 'uV', sens: 1, raw: [-500, 100, 500] },
              { label: 'C3', unit: 'uV', group: 'uV', sens: 1, raw: [-500, 100, 500] },
              { label: 'C4', unit: 'uV', group: 'uV', sens: 1, raw: [-500, 100, 500] },
            ],
            // The union 2000 uV fits 0.06 px per uV, the 100 uV minor is
            // 6 px, below the 8 px floor, and is skipped. Every control row
            // is a would-be 6 px minor row, congruent 0 mod 6 but not a
            // 30 px major row, minus the white plateau trace rows 89, 263,
            // 413 and 563 and the 2 px brown baseline rows 89 through 90,
            // 269 through 270, 419 through 420 and 569 through 570.
            controls: [
              [6, 12, 18, 24, 36, 42, 48, 54, 66, 72, 78, 84, 96, 102, 108, 114, 126, 132, 138, 144],
              [156, 162, 168, 174, 186, 192, 198, 204, 216, 222, 228, 234, 246, 252, 258, 276, 282, 288, 294],
              [306, 312, 318, 324, 336, 342, 348, 354, 366, 372, 378, 384, 396, 402, 408, 426, 432, 438, 444],
              [456, 462, 468, 474, 486, 492, 498, 504, 516, 522, 528, 534, 546, 552, 558, 576, 582, 588, 594],
            ] },
          { title: 'Grid no hgrid', file: 'grid-nohgrid.dcm', scale: 1,
            channels: [['D1', 'uV', null], ['D2', 'uV', null], ['D3', 'uV', null], ['D4', 'uV', null]],
            labels: ['D1 (uV)', 'D2 (uV)', 'D3 (uV)', 'D4 (uV)'],
            lanes: [
              { label: 'D1', unit: 'uV', group: 'uV', sens: 1, raw: [-4000, 0, 4000] },
              { label: 'D2', unit: 'uV', group: 'uV', sens: 1, raw: [-4000, 0, 4000] },
              { label: 'D3', unit: 'uV', group: 'uV', sens: 1, raw: [-4000, 0, 4000] },
              { label: 'D4', unit: 'uV', group: 'uV', sens: 1, raw: [-4000, 0, 4000] },
            ],
            // The union 8000 uV fits 0.015 px per uV, the 500 uV major is
            // 7.5 px, below the floor, and the lane draws no horizontal
            // grid at all. The whole column is the control.
            controls: [[], [], [], []] },
        ];
        async function settleOn(title, filename) {
          const shown = await page.evaluate(name => {
            const vp = activeViewport(), owner = vp && vp.signal;
            return !!(owner && vp.signalDisplayed && owner.image.file.name === name && !vp.signalRequest);
          }, filename);
          if (!shown) await page.locator('#series-list button', {hasText: title}).click();
          await page.waitForFunction(name => {
            const vp = activeViewport(), owner = vp && vp.signal;
            return owner && vp.signalDisplayed && !vp.signalRequest && !owner.raf
              && owner.image.file.name === name && vp.dom.fault.hidden && vp.dom.fault.textContent === '';
          }, filename);
        }
        // Capture the lane labels drawn on the view canvas from here on.
        await page.evaluate(() => {
          window.__f265GridLabels = [];
          const original = CanvasRenderingContext2D.prototype.fillText;
          CanvasRenderingContext2D.prototype.fillText = function (...args) {
            if (this.canvas.classList.contains('view')) window.__f265GridLabels.push({canvas: this.canvas, text: args[0]});
            return Reflect.apply(original, this, args);
          };
        });
        await page.locator('#folder').setInputFiles(directory2);
        await page.waitForFunction(() => seriesList.length === 4);
        // Establish the plan's literal laneH 150 by ordinary viewport
        // resizing, the way the reviewed readouts case establishes width
        // 600: read the actual canvas height, move the viewport by the
        // difference, and wait for the owner's height with no pending raf.
        // The established height is then asserted, not derived from any
        // other laneH.
        await settleOn('Grid mixed units', 'grid-mixed.dcm');
        for (let attempt = 0; attempt < 3; attempt += 1) {
          const h = await page.evaluate(() => activeViewport().dom.canvas.height);
          if (h === 600) break;
          const size = page.viewportSize();
          await page.setViewportSize({width: size.width, height: size.height + 600 - h});
          try {
            await page.waitForFunction(() => activeViewport().signal.height === 600
              && activeViewport().dom.canvas.height === 600 && !activeViewport().signal.raf, undefined, {timeout: 8000});
          } catch { /* retry from the fresh difference */ }
        }
        async function readColumn(x, height) {
          return page.evaluate(({x, height}) => {
            const data = activeViewport().dom.canvas.getContext('2d').getImageData(x, 0, 1, height).data;
            const red = [], brown = [], intensity = [];
            for (let y = 0; y < height; y += 1) {
              const i = y * 4, r = data[i], g = data[i + 1], b = data[i + 2], a = data[i + 3];
              intensity.push(r);
              // A red grid pixel is R > 0 with G = 0 and B = 0, opaque. A 1 px
              // line at integer y half-covers rows y-1 and y, so either row
              // can carry it. The brown zero baseline is exactly #7f4c00.
              if (a === 255 && g === 0 && b === 0 && r > 0) red.push(y);
              if (a === 255 && r === 127 && g === 76 && b === 0) brown.push(y);
            }
            return {red, brown, intensity};
          }, {x, height});
        }
        // D1: the major lattice must be observed. Scope item 8 lays the
        // lines out from each lane's zero line, majors every fifth minor,
        // and the AC29 row's 500 uV majors every 60 px. Grid lines are one
        // device pixel wide, minor #3f0000 (red 63) and major #7f0000
        // (red 127). At laneH 150 every lattice line lands on an integer
        // row, so it antialiases over the two rows y-1 and y. Classify each
        // expected lattice line by the SUM of the red channel over those two
        // rows at the probe column. A half-covered minor row pair sums to
        // 62 or 63 and a major to 126 or 127, for every coverage split and
        // under either per-row rounding, so the class boundary is 90 with
        // 27 of margin on each side. This rejects majors anchored at the
        // lane top (V1's majors at 6, 66 and 126 instead of 30, 90 and
        // 150), every line drawn at one intensity, and a minor class off by
        // one (a major at 42 and a minor at 30). The boundary arithmetic is
        // a single-line read, so a row pair shared by two lanes' lines is
        // excluded from classification: two majors there composite to about
        // 188 to 190, which would still read as a major, but two minors
        // would composite to about 94 and misclassify, and the golds assert
        // above that no fixture produces a shared minor row. The remaining
        // exclusions, each decided in the golds with its reason, are the
        // brown baseline rows, the white trace rows, and the single-row
        // edge lines at y = 0 and at the canvas bottom, whose missing row
        // carries no two-row sum.
        const LATTICE_BOUNDARY = 90;
        function assertLattice(column, golds, label) {
          return golds.lanes.map(lane => {
            const majorSums = [], minorSums = [], excluded = [];
            for (const line of lane.lines) {
              if (!line.observable) {
                excluded.push({y: line.y, reason: line.reason});
                continue;
              }
              const rows = [Math.round(line.y) - 1, Math.round(line.y)];
              for (const row of rows) {
                assert.ok(row >= 0 && row < golds.height && column.red.includes(row), label
                  + ' lane ' + lane.label + ' ' + (line.major ? 'major' : 'minor') + ' line at '
                  + line.y + ' expects both its rows red, row ' + row + ' is not');
              }
              const sum = rows.reduce((total, row) => total + column.intensity[row], 0);
              if (line.major) {
                assert.ok(sum >= LATTICE_BOUNDARY, label + ' lane ' + lane.label
                  + ' major line at ' + line.y + ' reads red sum ' + sum + ', below the boundary ' + LATTICE_BOUNDARY);
                majorSums.push(sum);
              } else {
                assert.ok(sum < LATTICE_BOUNDARY, label + ' lane ' + lane.label
                  + ' minor line at ' + line.y + ' reads red sum ' + sum + ', at or above the boundary ' + LATTICE_BOUNDARY);
                minorSums.push(sum);
              }
            }
            return {label: lane.label, majorSums, minorSums, excluded};
          });
        }
        async function gridLabels() {
          // Two ordinary Grid-toggle redraws of this fixture only, then the
          // captured lane label texts, deduplicated and sorted. Labels draw
          // regardless of showGrid.
          await page.evaluate(() => { window.__f265GridLabels.length = 0; });
          const grid = page.locator('#ecg-controls').getByLabel('Grid', {exact: true});
          await grid.uncheck();
          await page.waitForFunction(() => activeViewport().signal.view.showGrid === false && !activeViewport().signal.raf);
          await grid.check();
          await page.waitForFunction(() => activeViewport().signal.view.showGrid === true && !activeViewport().signal.raf);
          const texts = await page.evaluate(() => window.__f265GridLabels
            .filter(entry => entry.canvas === activeViewport().dom.canvas).map(entry => entry.text));
          return [...new Set(texts)].sort();
        }
        const gridState = await page.evaluate(() => ({width: activeViewport().dom.canvas.width,
          height: activeViewport().dom.canvas.height, span: activeViewport().signal.view.timeSpan}));
        assert.equal(gridState.span, 1.002, '501 samples at 500 Hz span the default full fit');
        assert.equal(gridState.height, 600, 'the resize loop established canvas height 600');
        const laneH = gridState.height / 4;
        const gridEvidence = {};
        for (const fixture of gridFixtures) {
          await settleOn(fixture.title, fixture.file);
          const geometry = await page.evaluate(() => ({width: activeViewport().dom.canvas.width,
            height: activeViewport().dom.canvas.height, span: activeViewport().signal.view.timeSpan}));
          assert.equal(geometry.width, gridState.width, fixture.title + ' keeps the canvas width');
          assert.equal(geometry.height, gridState.height, fixture.title + ' keeps the canvas height');
          const golds = gridGolds(fixture.lanes, laneH, fixture.scale);
          // Probe one interior column off the 0.04 s time ladder: fraction
          // .45 of the width is .4509 s at the default 1.002 s span, away
          // from the 0.44 s and 0.48 s time rows by more than 2 px, and
          // right of the widest lane label box.
          const gridX = Math.round(geometry.width * 0.45);
          assert.ok(gridX > 200, fixture.title + ' probe column clears the label boxes');
          let nearest = Infinity;
          for (let k = 0; k <= 25; k += 1) nearest = Math.min(nearest, Math.abs(gridX - 0.04 * k * geometry.width / geometry.span));
          assert.ok(nearest > 2, fixture.title + ' probe column clears every time grid line');
          const column = await readColumn(gridX, gridState.height);
          const controlsChecked = fixture.controls.flat().length;
          fixture.controls.forEach((rows, lane) => {
            for (const row of rows) {
              assert.ok(!column.red.includes(row), fixture.title + ' lane ' + lane + ' control row ' + row + ' must carry no red');
            }
          });
          assert.deepEqual(column.red, golds.red, fixture.title + ' red grid rows at every probed position');
          assert.deepEqual(column.brown, golds.brown, fixture.title + ' brown zero rows');
          const lattice = assertLattice(column, golds, fixture.title + ' scale ' + fixture.scale);
          assert.deepEqual(await gridLabels(), fixture.labels, fixture.title + ' lane label texts');
          const channels = await page.evaluate(() => activeViewport().signal.record.header.channels
            .map(c => [c.label, c.unit, c.status]));
          assert.deepEqual(channels, fixture.channels, fixture.title + ' header channel labels, units and status');
          gridEvidence[fixture.title] = {probeX: gridX, width: geometry.width, height: geometry.height, laneH,
            lanes: golds.lanes.map(l => ({label: l.label, group: l.group, unionRange: l.range,
              pxPerUnit: +(l.fit.toFixed(6)), baseline: l.baseline, minorPx: l.pitch, majorPx: l.majorPitch,
              traceY: l.traceY})),
            lattice, redRowCount: golds.red.length, brownRows: golds.brown, controlsChecked};
          if (fixture.title !== 'Grid mixed units') continue;
          // Cheap readout check: the pointer at fraction .4491 lands on the
          // plateau sample 225 (0.4491 * 501 = 224.9991, which rounds to
          // 225), clear of the rounding boundary that fraction .45 sits
          // near, and each channel keeps its OWN unit, empty for the
          // UNCALIBRATED raw lane.
          const box = await page.locator('.cell:not([hidden]) canvas.view').boundingBox();
          assert.ok(box);
          const gridReadouts = [];
          for (let lane = 0; lane < 4; lane += 1) {
            await page.mouse.move(box.x + box.width * 0.4491, box.y + box.height * (lane + 0.5) / 4);
            gridReadouts.push(await page.locator('#ecg-readout').textContent());
          }
          const gridIndex = Math.round((0 + 0.4491 * geometry.span) * 500);
          assert.deepEqual(gridReadouts, fixture.lanes.map(lane => {
            // Calibrated lanes read stored * sensitivity in their own unit.
            // The UNCALIBRATED lane reads the raw stored value with no unit:
            // a reader that applied its 0.5 sensitivity would show 500
            // where the raw value is 1000.
            const value = lane.group ? lane.raw[1] * lane.sens : lane.raw[1];
            return lane.label + ': ' + (gridIndex / 500) + ' s, ' + value + (lane.group ? ' ' + lane.unit : '');
          }), 'mixed fixture readouts keep per channel units');
          // Plan lifecycle: the amplitude offset term of the zero baseline,
          // laneBottom + ownFixedUnitMin * basePxPerUnit - amplitudeOffset.
          // An actual 20 CSS px downward drag at the canvas centre pans the
          // amplitude only, with no horizontal component, so every lane's
          // zero line, lattice and trace rows move down 20 while the time
          // grid stays put. At offset -20 V1's zero line moves from 90 to
          // 110, its lattice to 2 to 146 every 12 with majors at 50 and 110
          // and the 150 line clipped at the lane bottom, V2's zero line from
          // 288 to 308, P1's from 450 to 470 and R1's from 540 to 560. A
          // baseline-moves-grid-stays implementation, or a lattice that
          // follows the offset without the baseline, must fail the exact
          // set, the brown rows or the lattice classes below.
          const offsetBox = await page.locator('.cell:not([hidden]) canvas.view').boundingBox();
          assert.ok(offsetBox, 'the offset pan needs the active canvas box');
          const offsetX = offsetBox.x + offsetBox.width / 2, offsetTopY = offsetBox.y + offsetBox.height / 2;
          await page.mouse.move(offsetX, offsetTopY);
          await page.mouse.down();
          await page.mouse.move(offsetX, offsetTopY + 20);
          await page.mouse.up();
          await page.waitForFunction(() => activeViewport().signal.view.amplitudeOffset === -20
            && activeViewport().signal.view.timeStart === 0 && !activeViewport().signal.raf);
          const offsetGolds = gridGolds(fixture.lanes, laneH, 1, -20);
          const offsetColumn = await readColumn(gridX, gridState.height);
          assert.deepEqual(offsetColumn.red, offsetGolds.red, 'amplitudeOffset -20 red grid rows');
          assert.deepEqual(offsetColumn.brown, offsetGolds.brown, 'amplitudeOffset -20 brown zero rows');
          gridEvidence.amplitudeOffset20 = {offset: -20, redRowCount: offsetGolds.red.length,
            brownRows: offsetGolds.brown,
            lanes: offsetGolds.lanes.map(l => ({label: l.label, baseline: l.baseline,
              minorPx: l.pitch, majorPx: l.majorPitch, traceY: l.traceY})),
            lattice: assertLattice(offsetColumn, offsetGolds, 'amplitudeOffset -20')};
          // Plan lifecycle: the view is per record. page.html builds it with
          // core.defaultWaveformView(record.header) inside the install path,
          // so a record switch starts the next record at offset 0, scale 1
          // and a fresh time grid, and returning to a record starts it clean
          // however the previous record's view was left. With the offset -20
          // still live, load fixture (b) and assert its offset 0 golds, then
          // return to fixture (a) and assert its clean scale 1 golds, all
          // before the reset step below.
          await settleOn('Grid mV first', 'grid-mv-first.dcm');
          await page.waitForFunction(() => activeViewport().signal.view.amplitudeOffset === 0
            && activeViewport().signal.view.amplitudeScale === 1
            && activeViewport().signal.view.timeStart === 0 && !activeViewport().signal.raf);
          const recordSwitchGolds = gridGolds(gridFixtures[1].lanes, laneH, 1);
          const recordSwitchColumn = await readColumn(gridX, gridState.height);
          assert.deepEqual(recordSwitchColumn.red, recordSwitchGolds.red, 'fixture (b) loads at offset 0 while fixture (a) offset -20 is live');
          assert.deepEqual(recordSwitchColumn.brown, recordSwitchGolds.brown, 'fixture (b) loads with the offset 0 brown zero rows');
          const recordSwitchLattice = assertLattice(recordSwitchColumn, recordSwitchGolds, 'fixture (b) record switch with offset -20 live');
          await settleOn('Grid mixed units', 'grid-mixed.dcm');
          await page.waitForFunction(() => activeViewport().signal.view.amplitudeOffset === 0
            && activeViewport().signal.view.amplitudeScale === 1
            && activeViewport().signal.view.timeStart === 0 && !activeViewport().signal.raf);
          const returnColumn = await readColumn(gridX, gridState.height);
          assert.deepEqual(returnColumn.red, golds.red, 'returning to fixture (a) shows its clean scale 1 red rows without a reset');
          assert.deepEqual(returnColumn.brown, golds.brown, 'returning to fixture (a) shows its clean scale 1 brown zero rows');
          gridEvidence.recordSwitch = {fixtureB: {redRowCount: recordSwitchGolds.red.length,
            brownRows: recordSwitchGolds.brown, lattice: recordSwitchLattice},
            fixtureAReturnRedRowCount: golds.red.length};
          // Plan combination: amplitude scale 2 on top of a live offset -20,
          // the two sentences meeting. The zero lines stay at the offset
          // baselines, the scale multiplies only the pitches and the trace
          // y, so the voltage lanes pitch 24 px minors and 120 px majors
          // from their unmoved zero lines.
          await page.mouse.move(offsetX, offsetTopY);
          await page.mouse.down();
          await page.mouse.move(offsetX, offsetTopY + 20);
          await page.mouse.up();
          await page.waitForFunction(() => activeViewport().signal.view.amplitudeOffset === -20
            && activeViewport().signal.view.timeStart === 0 && !activeViewport().signal.raf);
          await page.locator('#ecg-controls').getByRole('button', {name: 'Amplitude +', exact: true}).click();
          await page.waitForFunction(() => activeViewport().signal.view.amplitudeOffset === -20
            && activeViewport().signal.view.amplitudeScale === 2 && !activeViewport().signal.raf);
          const zoomOffsetGolds = gridGolds(fixture.lanes, laneH, 2, -20);
          assert.deepEqual(zoomOffsetGolds.lanes.map(l => l.baseline), offsetGolds.lanes.map(l => l.baseline),
            'amplitude scale 2 does not relocate the offset zero lines');
          assert.deepEqual(zoomOffsetGolds.lanes.map(l => [l.pitch, l.majorPitch]),
            [[24, 120], [24, 120], [120, 600], [8, 40]],
            'scale 2 pitches 24 and 120 px for the voltage lanes, 120 and 600 for mm[Hg], 8 and 40 for the raw lane');
          const zoomOffsetColumn = await readColumn(gridX, gridState.height);
          assert.deepEqual(zoomOffsetColumn.red, zoomOffsetGolds.red, 'amplitudeScale 2 at offset -20 red grid rows');
          assert.deepEqual(zoomOffsetColumn.brown, zoomOffsetGolds.brown, 'amplitudeScale 2 at offset -20 brown zero rows');
          gridEvidence.scale2AtOffset20 = {offset: -20, scale: 2, redRowCount: zoomOffsetGolds.red.length,
            brownRows: zoomOffsetGolds.brown,
            lanes: zoomOffsetGolds.lanes.map(l => ({label: l.label, baseline: l.baseline,
              minorPx: l.pitch, majorPx: l.majorPitch, traceY: l.traceY})),
            lattice: assertLattice(zoomOffsetColumn, zoomOffsetGolds, 'amplitudeScale 2 at offset -20')};
          await page.locator('#ecg-controls').getByRole('button', {name: 'Amplitude reset', exact: true}).click();
          await page.waitForFunction(() => activeViewport().signal.view.amplitudeOffset === 0
            && activeViewport().signal.view.amplitudeScale === 1 && !activeViewport().signal.raf);
          const offsetResetColumn = await readColumn(gridX, gridState.height);
          assert.deepEqual(offsetResetColumn.red, golds.red, 'amplitude reset restores the exact scale 1 red row set after the offset pan');
          assert.deepEqual(offsetResetColumn.brown, golds.brown, 'amplitude reset restores the scale 1 brown zero rows');
          // Plan clarification: all channels participate in group fitting,
          // including hidden channels. On this fixture, uncheck lane V1
          // through its toolbar checkbox, wait for the view and no pending
          // frame, and read the probe column again. With three visible
          // lanes laneH is 200. The voltage union is still 1000 uV with V1's
          // hidden extrema, so V2 fits 200 / (1000 * 1.25) = 0.16 px per
          // uV, minors every 16 px and majors every 80 px, and its zero
          // line is at 200 - 100 * 0.16 = 184 from the canvas top as the
          // first visible lane. A visible-only fit would give 0.4 px per
          // uV, 40 px minors and a zero line at 160. The full expected row
          // set for V2, P1 and R1 at laneH 200 from the same rules is
          // asserted exactly.
          const v1Channel = page.locator('#ecg-controls label').filter({hasText: /^V1$/}).locator('input');
          await v1Channel.uncheck();
          await page.waitForFunction(() => activeViewport().signal.view.visible[0] === false
            && !activeViewport().signal.raf);
          const hiddenGolds = gridGolds(fixture.lanes.map((lane, index) => index === 0 ? {...lane, hidden: true} : lane), 200, 1);
          const [v2Gold] = hiddenGolds.lanes;
          assert.equal(v2Gold.label, 'V2');
          // Model self-checks of gridGolds's arithmetic against the plan's
          // literals. They pass on a blank canvas, the canvas observations
          // are the row sets and the lattice classification below.
          assert.equal(v2Gold.baseline, 184, 'model self-check, V2 zero line at 200 - 100 * 0.16 with hidden V1 in the union');
          assert.equal(v2Gold.pitch, 16, 'model self-check, V2 minors every 16 px with hidden V1 in the union');
          assert.equal(v2Gold.majorPitch, 80, 'model self-check, V2 majors every 80 px with hidden V1 in the union');
          const hiddenColumn = await readColumn(gridX, gridState.height);
          assert.deepEqual(hiddenColumn.red, hiddenGolds.red, 'hidden V1 red grid rows at laneH 200');
          assert.deepEqual(hiddenColumn.brown, hiddenGolds.brown, 'hidden V1 brown zero rows at laneH 200');
          const hiddenLattice = assertLattice(hiddenColumn, hiddenGolds, 'hidden V1 laneH 200');
          gridEvidence.hiddenChannel = {laneH: 200, redRowCount: hiddenGolds.red.length,
            brownRows: hiddenGolds.brown, lattice: hiddenLattice,
            lanes: hiddenGolds.lanes.map(l => ({label: l.label, group: l.group, unionRange: l.range,
              pxPerUnit: +(l.fit.toFixed(6)), baseline: l.baseline, minorPx: l.pitch, majorPx: l.majorPitch,
              traceY: l.traceY}))};
          await v1Channel.check();
          await page.waitForFunction(() => activeViewport().signal.view.visible[0] === true
            && !activeViewport().signal.raf);
          // Plan amplitudeScale 2 case: the voltage pitches double to 24 and
          // 120 px, the adaptive groups refit from the doubled pixel pitch,
          // and the zero lines do not move.
          await page.locator('#ecg-controls').getByRole('button', {name: 'Amplitude +', exact: true}).click();
          await page.waitForFunction(() => activeViewport().signal.view.amplitudeScale === 2 && !activeViewport().signal.raf);
          const zoomGolds = gridGolds(fixture.lanes, laneH, 2);
          const zoomColumn = await readColumn(gridX, gridState.height);
          fixture.zoomControls.forEach((rows, lane) => {
            for (const row of rows) {
              assert.ok(!zoomColumn.red.includes(row), 'amplitudeScale 2 lane ' + lane + ' control row ' + row + ' must carry no red');
            }
          });
          assert.deepEqual(zoomColumn.red, zoomGolds.red, 'amplitudeScale 2 red grid rows');
          assert.deepEqual(zoomColumn.brown, zoomGolds.brown, 'amplitudeScale 2 zero rows do not move');
          gridEvidence.amplitudeScale2 = {lanes: zoomGolds.lanes.map(l => ({label: l.label, baseline: l.baseline,
            minorPx: l.pitch, majorPx: l.majorPitch, traceY: l.traceY})), lattice: assertLattice(zoomColumn, zoomGolds, 'amplitudeScale 2'),
            redRowCount: zoomGolds.red.length};
          await page.locator('#ecg-controls').getByRole('button', {name: 'Amplitude reset', exact: true}).click();
          await page.waitForFunction(() => activeViewport().signal.view.amplitudeScale === 1 && !activeViewport().signal.raf);
          const resetColumn = await readColumn(gridX, gridState.height);
          // The reset check reads the exact reset row set, not one or two
          // sentinel rows: the scale 1 set restored in full.
          assert.deepEqual(resetColumn.red, golds.red, 'reset restores the exact scale 1 red row set');
        }
        // Fixture (d) must not be satisfied by a blank canvas: the vertical
        // time grid still exists, a time major column carries red down the
        // whole canvas. The major is chosen by rule, not by assuming k = 1:
        // the smallest k with x_k = k * 0.2 * width / span greater than 160
        // and less than width - 3, and such a k must exist.
        await settleOn('Grid no hgrid', 'grid-nohgrid.dcm');
        let timeMajorK = null, timeMajorX = null;
        for (let k = 1; k * 0.2 * gridState.width / gridState.span < gridState.width - 3; k += 1) {
          const x = k * 0.2 * gridState.width / gridState.span;
          if (x > 160) { timeMajorK = k; timeMajorX = x; break; }
        }
        assert.ok(timeMajorK !== null, 'a time major clears the label boxes and the right edge');
        const timeMajorRed = await page.evaluate(({x, height}) => {
          const data = activeViewport().dom.canvas.getContext('2d').getImageData(Math.floor(x), 0, 2, height).data;
          const rows = [];
          for (let y = 0; y < height; y += 1) for (let c = 0; c < 2; c += 1) {
            const i = (y * 2 + c) * 4;
            if (data[i + 3] === 255 && data[i + 1] === 0 && data[i + 2] === 0 && data[i] > 0) { rows.push(y); break; }
          }
          return rows;
        }, {x: timeMajorX, height: gridState.height});
        for (const row of [30, 130, 330, 470, 590]) {
          assert.ok(timeMajorRed.includes(row), 'time major carries red at row ' + row);
        }
        gridEvidence.timeMajorK = timeMajorK;
        gridEvidence.timeMajorX = Math.round(timeMajorX * 1000) / 1000;
        assert.deepEqual(errors, []);
        console.log(JSON.stringify({scope: 'AC29 mixed-unit paper grid device rows, mV-first order, below-floor minors and no-grid union',
          ...gridEvidence}));
      } finally {
        await rm(directory2, {recursive: true, force: true});
      }
    }
    await receipt?.finish();
    if (caliperReceipt) await caliperReceipt.finish(caliperWitness);
    const { owner: chartOwner, ...bitmap } = picture;
    console.log(JSON.stringify({scope: 'synthetic local waveform first draw, held controls, calibrated caliper and image return', thumbnail,
      picture: chartOwner ? bitmap : picture, waveformRequests: requests.filter(r => r.path === '/waveform').length}));
  } finally {
    try { if (browser) await browser.close(); }
    finally {
      try { await stopViewer(viewer?.child); }
      finally {
        try { if (upstream) await upstream.close(); }
        finally { if (directory) await rm(directory, {recursive: true, force: true}); }
      }
    }
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
