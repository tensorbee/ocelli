/* global seriesList, remoteOwner, remotePairs, remoteDisplayBusy, requestAnimationFrame */
// F-265 AC21 on both routes with the load held past the switch. A test-only
// relay in front of the real viewer holds one exact request, the local
// waveform POST or the render worker's WASM asset, while the page switches
// away. The late reply must be discarded with no trace, label or readout
// published, release then reopen must draw again, and a duplicate release
// must change nothing. No measurement, security or trap work.
import { newRemoteObservationPage } from "./dicomweb.mjs";
import assert from 'node:assert/strict';
import http from 'node:http';
import { createServer } from 'node:net';
import { Buffer } from 'node:buffer';
import { pathToFileURL, fileURLToPath } from 'node:url';
import { mkdtemp, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
const root = process.env.F265_REPO || fileURLToPath(new URL('../../../../', import.meta.url));
const { longEl, shortEl, startViewer, stopViewer } = await import(pathToFileURL(root + '/tools/bench/src/viewer_work.mjs'));
const { loadPlaywright } = await import(pathToFileURL(root + '/examples/folder-viewer/tests/browser/aspect.mjs'));
const { startSyntheticDicomweb } = await import(pathToFileURL(root + '/examples/folder-viewer/tests/browser/dicomweb.mjs'));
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
  return Buffer.concat([Buffer.alloc(128), Buffer.from('DICM'), el(2, 0, 'UL', u32(meta.length)), meta, el(8, 0x16, 'UI', sop), el(8, 0x18, 'UI', uid), el(0x20, 0xd, 'UI', '2.25.265971'), ...fields]);
}
function waveform(uid = '2.25.265973', series = '2.25.265972', title = 'Lifecycle ECG') {
  const channels = ['I', 'II', 'III'].map(label => Buffer.concat([
    el(0x3a, 0x203, 'SH', label), el(0x3a, 0x21a, 'US', u16(16)),
    el(0x3a, 0x210, 'DS', '0.001'), el(0x3a, 0x212, 'DS', '1'), el(0x3a, 0x213, 'DS', '0'),
    sequence(0x3a, 0x211, [el(8, 0x100, 'SH', 'mV')])
  ]));
  const data = Buffer.alloc(501 * 3 * 2);
  for (let i = 0; i < 501; i++) for (let c = 0; c < 3; c++) data.writeInt16LE(i === 0 ? 0 : i === 500 ? 1000 : 500, (i * 3 + c) * 2);
  const group = Buffer.concat([el(0x3a, 5, 'US', u16(3)), el(0x3a, 0x10, 'UL', u32(501)), el(0x3a, 0x1a, 'DS', '500'), el(0x3a, 0x20, 'SH', 'synthetic'), sequence(0x3a, 0x200, channels), el(0x5400, 0x1004, 'US', u16(16)), el(0x5400, 0x1006, 'CS', 'SS'), longEl(0x5400, 0x1010, 'OW', data)]);
  return file('1.2.840.10008.5.1.4.1.1.9.1.2', uid, [el(8, 0x60, 'CS', 'ECG'), el(8, 0x103e, 'LO', title), el(0x20, 0xe, 'UI', series), sequence(0x5400, 0x100, [group])]);
}
function image() {
  const data = Buffer.alloc(32); for (let i = 0; i < 32; i += 2) data.writeUInt16LE(128, i);
  return file('1.2.840.10008.5.1.4.1.1.7', '2.25.265975', [el(8, 0x60, 'CS', 'OT'), el(8, 0x103e, 'LO', 'Lifecycle image'), el(0x20, 0xe, 'UI', '2.25.265974'), el(0x20, 0x13, 'IS', '1'), el(0x28, 2, 'US', u16(1)), el(0x28, 4, 'CS', 'MONOCHROME2'), el(0x28, 0x10, 'US', u16(4)), el(0x28, 0x11, 'US', u16(4)), el(0x28, 0x100, 'US', u16(16)), el(0x28, 0x101, 'US', u16(16)), el(0x28, 0x102, 'US', u16(15)), el(0x28, 0x103, 'US', u16(0)), el(0x28, 0x1050, 'DS', '127.5'), el(0x28, 0x1051, 'DS', '255'), el(0x28, 0x1056, 'CS', 'LINEAR_EXACT'), longEl(0x7fe0, 0x10, 'OW', data)]);
}
// The relay holds the first request matching the armed predicate until
// released, and passes every other byte through unchanged. Reused shape of
// the reviewed remote-display relay, with the held path chosen per hold.
async function relay(port, nativePort) {
  let armed = null;
  const server = http.createServer(async (req, res) => {
    if (armed && armed.match(req)) {
      const hold = armed; armed = null; hold.count++;
      // A client that gives up while held closes its connection before the
      // gate opens. That is the observable of an aborted fetch.
      res.on('close', () => { if (!hold.released) hold.clientAborted = true; });
      hold.heldResolve(); await hold.gate;
    }
    const request = http.request({ hostname: '127.0.0.1', port: nativePort, path: req.url, method: req.method, headers: req.headers }, response => {
      res.writeHead(response.statusCode, response.headers); response.pipe(res);
    });
    request.on('error', error => { console.error('relay error', req.method, req.url, error.message); res.writeHead(502); res.end(); });
    req.pipe(request);
  });
  await new Promise((resolve, reject) => { server.once('error', reject); server.listen(port, '127.0.0.1', resolve); });
  return {
    hold(match) {
      let release, heldResolve;
      const hold = { match, count: 0, released: false, clientAborted: false, gate: new Promise(resolve => { release = resolve; }), heldResolve: null };
      hold.held = new Promise(resolve => { heldResolve = resolve; }); hold.heldResolve = heldResolve;
      armed = hold;
      return { held: hold.held, release: () => { hold.released = true; release(); }, count: () => hold.count, clientAborted: () => hold.clientAborted, disarm: () => { if (armed === hold) armed = null; } };
    },
    close: () => new Promise(resolve => server.close(resolve))
  };
}
async function heldWithin(hold, label) {
  let timer;
  await Promise.race([hold.held, new Promise((_, reject) => { timer = setTimeout(() => reject(new Error(label + ' was not held')), 30000); })]);
  clearTimeout(timer);
}
async function imageShown(page) {
  return page.evaluate(() => {
    const vp = activeViewport(), canvas = vp.dom.canvas;
    const pixel = canvas.getContext('2d').getImageData(1, 1, 1, 1).data;
    return { modality: vp.paintedImage?.info?.modality ?? null, signal: Boolean(vp.signal || vp.signalRequest || vp.signalDisplayed),
      size: [canvas.width, canvas.height], pixel: Array.from(pixel), fault: vp.dom.fault.textContent, controlsHidden: document.getElementById('ecg-controls').hidden,
      readout: document.getElementById('ecg-readout')?.textContent ?? null, remote: Boolean(vp.remoteDisplayed), wrap: vp.dom.remoteWrap ? [vp.dom.remoteWrap.hidden, vp.dom.remoteWrap.childElementCount] : null };
  });
}
async function ecgDrawn(page, filename) {
  await page.waitForFunction(filename => {
    const vp = activeViewport(), owner = vp?.signal;
    return Boolean(owner && vp.signalDisplayed && owner.readyDone && !owner.raf && owner.image.file.name === filename && !vp.signalRequest);
  }, filename);
  return page.evaluate(() => {
    const canvas = activeViewport().dom.canvas, ctx = canvas.getContext('2d'), h = canvas.height / 3;
    return [0, 1, 2].map(lane => {
      const strip = ctx.getImageData(Math.floor(canvas.width * .45), Math.max(0, Math.round((lane + .6) * h) - 2), Math.max(1, Math.floor(canvas.width * .1)), 5).data;
      for (let i = 0; i < strip.length; i += 4) if (strip[i + 1] > 0 && strip[i + 1] === strip[i + 2] && strip[i] >= strip[i + 1] && strip[i + 3] === 255) return true;
      return false;
    });
  });
}
async function currentPairActors(page) {
  const actors = await page.evaluate(() => {
    const pair = remoteOwner && remotePairs.get(remoteOwner.spawn);
    const ids = window.__f265Life.actors;
    return pair ? { render: ids.get(pair.render), decode: ids.get(pair.decode) } : null;
  });
  assert.ok(Number.isSafeInteger(actors?.render) && Number.isSafeInteger(actors?.decode)
    && actors.render !== actors.decode, 'the active remote owner has two distinct observed workers');
  return actors;
}
async function pairTrace(page, actors) {
  return page.evaluate(({ render, decode }) => {
    const { posts, inbound } = window.__f265Life;
    return {
      posts: { render: posts.filter(p => p.actor === render).map(p => p.kind), decode: posts.filter(p => p.actor === decode).map(p => p.kind) },
      renderReplied: inbound.some(m => m.actor === render),
      published: inbound.filter(m => (m.actor === render || m.actor === decode)
        && (m.kind === 'waveform' || m.kind === 'ecg-view')).map(m => m.kind),
      pairs: remotePairs.size, pairsDead: [...remotePairs.values()].filter(p => p.dead).length
    };
  }, actors);
}
const STUDY = '2.25.265971', SERIES = '2.25.265972', INSTANCE = '2.25.265973';
const FETCHED = 'The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.';
const IDLE = 'The DICOMweb panel is idle.';
async function main() {
  const binary = process.env.F265_VIEWER_BINARY;
  if (!binary) throw new Error('F265_VIEWER_BINARY must name a matched normal viewer build');
  let viewer, browser, directory, upstream, proxy;
  try {
    directory = await mkdtemp(join(tmpdir(), 'ocelli-f265-lifecycle-'));
    await writeFile(join(directory, 'lifecycle-ecg.dcm'), waveform());
    await writeFile(join(directory, 'lifecycle-image.dcm'), image());
    const nativePort = await freePort(), port = await freePort();
    upstream = await startSyntheticDicomweb({ origin: 'http://127.0.0.1:' + port, study: STUDY, series: SERIES, instances: [{ uid: INSTANCE, part10: waveform() }] });
    viewer = await startViewer(binary, { OCELLI_PORT: String(nativePort), OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url, OCELLI_VIEWER_WADO_URI_URL: upstream.url + '/wado' });
    proxy = await relay(port, nativePort);
    const origin = 'http://127.0.0.1:' + port + '/';
    const { chromium } = await loadPlaywright(); browser = await chromium.launch();
    const page = await newRemoteObservationPage(browser, { viewport: { width: 1100, height: 800 }, deviceScaleFactor: 1 });
    page.setDefaultTimeout(30000);
    const errors = [], closedWorkers = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('worker', worker => worker.on('close', () => closedWorkers.push(new URL(worker.url()).pathname)));
    await page.addInitScript(() => {
      const actors = new WeakMap(), posts = [], inbound = [];
      let nextActor = 1;
      window.__f265Life = { actors, posts, inbound };
      const Original = window.Worker;
      window.Worker = class extends Original {
        constructor(url, options) {
          super(url, options);
          const actor = nextActor++;
          actors.set(this, actor);
          this.addEventListener('message', ({ data }) => inbound.push({ actor, kind: data?.kind }));
        }
        postMessage(...args) {
          posts.push({ actor: actors.get(this), kind: args[0]?.kind });
          return Reflect.apply(Original.prototype.postMessage, this, args);
        }
      };
    });
    await page.goto(origin);
    await page.locator('#folder').setInputFiles(directory);
    try {
      // The ECG sorts first and is auto-selected, so only the count is awaited here.
      await page.waitForFunction(() => seriesList.length === 2);
    } catch (error) {
      console.error('folder diagnostics', await page.evaluate(() => ({ series: seriesList.map(s => [s.description, s.images.length]), painted: Boolean(activeViewport()?.paintedImage),
        status: document.getElementById('status').textContent, fault: activeViewport()?.dom.fault.textContent })));
      throw error;
    }
    await page.locator('#series-list button', { hasText: 'Lifecycle image' }).click();
    await page.waitForFunction(() => activeViewport()?.paintedImage?.info?.modality === 'OT' && !activeViewport().liveBusy);
    const localBefore = await imageShown(page);
    assert.deepEqual([localBefore.modality, localBefore.signal, localBefore.pixel], ['OT', false, [128, 128, 128, 255]]);
    // Remote route, load held past the switch. The render worker's WASM
    // asset is held at the relay so the first Display stays pending, Show
    // local is pressed while it is pending, then the hold is released. The
    // late reply must not publish: no ecg-view batch, no remote wrapper, the
    // local image untouched, the panel idle.
    await page.click('#source-dicomweb');
    await page.locator('#remote-list button', { hasText: STUDY }).click();
    await page.locator('#remote-list button', { hasText: SERIES }).click();
    await page.locator('#remote-list button', { hasText: INSTANCE }).click();
    await page.waitForFunction(expected => document.querySelector('#remote-state').textContent === expected, FETCHED);
    const wasmHold = proxy.hold(req => req.url === '/lib/ocelli-wasm/ocelli_wasm_bg.wasm');
    await page.click('#remote-display');
    await heldWithin(wasmHold, 'the render WASM request');
    assert.equal(await page.evaluate(() => remoteDisplayBusy && !activeViewport().remoteDisplayed && !document.getElementById('remote-local').hidden), true, 'Display is pending and Show local is offered');
    const heldActors = await currentPairActors(page);
    await page.click('#remote-local');
    await page.waitForFunction(expected => document.querySelector('#remote-state').textContent === expected && !remoteDisplayBusy && remoteOwner === null, IDLE);
    // The decision point. The decode stage had already replied, so its
    // release goes out now. The render stage is still queued behind the held
    // asset, and remoteShutdownOwner keeps that pending entry so the reply's
    // finalizer releases the generation it actually acquired when it lands
    // (page.html, the cohort shutdown comment). No show and no ecg-view.
    assert.deepEqual((await pairTrace(page, heldActors)).posts,
      { render: ['stage'], decode: ['stage', 'release'] }, 'Show local during the held load releases the staged decode now and defers the render release to its stage reply');
    // Display again on the same live pair while the first load is still
    // held, so two stages queue in one serial worker. The first attempt's
    // release must not poison the pair and the second display must draw,
    // with exactly one readiness and one draw ever published.
    await page.locator('#remote-list button', { hasText: INSTANCE }).click();
    await page.waitForFunction(expected => document.querySelector('#remote-state').textContent === expected, FETCHED);
    await page.click('#remote-display');
    await page.waitForFunction(() => remoteDisplayBusy === true);
    const pairsBeforeRelease = await page.evaluate(() => remotePairs.size);
    wasmHold.release();
    await page.waitForFunction(() => activeViewport()?.remoteDisplayed === true && remoteOwner?.sourceKind === 1 && remoteOwner.waveformPublished === true);
    assert.deepEqual(await currentPairActors(page), heldActors, 'both attempts used the same actual workers');
    const discarded = await pairTrace(page, heldActors);
    const { renderReplied, pairs, pairsDead } = discarded;
    const lateReply = { renderReplied, pairs, pairsDead };
    assert.deepEqual([renderReplied, pairs, pairsDead, pairsBeforeRelease], [true, 1, 0, 1], 'one live pair served both attempts');
    // The second stage was posted while the first was still held, so the
    // serial worker answers the first stage, whose finalizer releases
    // generation 1, then the second, whose reply leads to show and the draw.
    assert.deepEqual(discarded.posts, { render: ['stage', 'stage', 'release', 'show', 'ecg-view'], decode: ['stage', 'release', 'stage', 'decode'] }, 'the first attempt never reached show, its deferred release landed, the second staged, showed and drew');
    assert.deepEqual(discarded.published, ['waveform', 'ecg-view'], 'exactly one readiness and one draw were published, both for the second attempt');
    const remoteLanesHeld = await page.evaluate(() => {
      const canvas = remotePairs.get(remoteOwner.spawn).canvas, copy = document.createElement('canvas');
      copy.width = canvas.width; copy.height = canvas.height; const ctx = copy.getContext('2d'); ctx.drawImage(canvas, 0, 0); const h = canvas.height / 3;
      return [0, 1, 2].map(lane => {
        const strip = ctx.getImageData(Math.floor(canvas.width * .45), Math.max(0, Math.round((lane + .6) * h) - 2), Math.max(1, Math.floor(canvas.width * .1)), 5).data;
        for (let i = 0; i < strip.length; i += 4) if (strip[i + 1] > 0 && strip[i + 1] === strip[i + 2] && strip[i] >= strip[i + 1] && strip[i + 3] === 255) return true;
        return false;
      });
    });
    assert.deepEqual(remoteLanesHeld, [true, true, true], 'the second display on the same pair draws');
    assert.equal(wasmHold.count(), 1, 'the asset was fetched once for the one worker');
    await page.click('#remote-local');
    await page.waitForFunction(expected => document.querySelector('#remote-state').textContent === expected && remoteOwner === null, IDLE);
    const localAfterDiscard = await imageShown(page);
    assert.deepEqual([localAfterDiscard.modality, localAfterDiscard.signal, localAfterDiscard.pixel, localAfterDiscard.remote, localAfterDiscard.controlsHidden], ['OT', false, [128, 128, 128, 255], false, true]);
    // Duplicate release: a second real click on the Show local button when
    // nothing is owned changes nothing and posts nothing.
    const beforeDuplicate = await pairTrace(page, heldActors);
    await page.locator('#remote-local').dispatchEvent('click');
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(resolve)));
    const afterDuplicate = await pairTrace(page, heldActors);
    assert.deepEqual([afterDuplicate.posts, afterDuplicate.pairs, afterDuplicate.pairsDead],
      [beforeDuplicate.posts, beforeDuplicate.pairs, beforeDuplicate.pairsDead], 'a duplicate release sends nothing and leaves the remote pair intact');
    assert.deepEqual(await page.evaluate(() => [remoteOwner, remoteDisplayBusy, document.querySelector('#remote-state').textContent]), [null, false, IDLE], 'a duplicate release leaves the panel idle');
    // Release then reopen draws again on the remote route.
    await page.locator('#remote-list button', { hasText: INSTANCE }).click();
    await page.waitForFunction(expected => document.querySelector('#remote-state').textContent === expected, FETCHED);
    await page.click('#remote-display');
    await page.waitForFunction(() => activeViewport()?.remoteDisplayed === true && remoteOwner?.sourceKind === 1 && remoteOwner.waveformPublished === true);
    const remoteLanes = await page.evaluate(() => {
      const canvas = remotePairs.get(remoteOwner.spawn).canvas, copy = document.createElement('canvas');
      copy.width = canvas.width; copy.height = canvas.height; const ctx = copy.getContext('2d'); ctx.drawImage(canvas, 0, 0); const h = canvas.height / 3;
      return [0, 1, 2].map(lane => {
        const strip = ctx.getImageData(Math.floor(canvas.width * .45), Math.max(0, Math.round((lane + .6) * h) - 2), Math.max(1, Math.floor(canvas.width * .1)), 5).data;
        for (let i = 0; i < strip.length; i += 4) if (strip[i + 1] > 0 && strip[i + 1] === strip[i + 2] && strip[i] >= strip[i + 1] && strip[i + 3] === 255) return true;
        return false;
      });
    });
    assert.deepEqual(remoteLanes, [true, true, true], 'the reopened remote ECG draws');
    await page.click('#remote-local');
    await page.waitForFunction(expected => document.querySelector('#remote-state').textContent === expected && remoteOwner === null, IDLE);
    await page.click('#source-dicomweb');
    await page.waitForFunction(() => document.getElementById('remote').hidden);
    assert.deepEqual((await imageShown(page)).pixel, [128, 128, 128, 255], 'the local image returns after the remote release');
    // Local route, load held past the switch. The waveform POST is held at
    // the relay, the series switches back to the image while it is pending,
    // then the hold is released. The late record must not install: no
    // signal, no controls, no readout, the image pixels intact.
    const waveformHold = proxy.hold(req => req.url === '/waveform' && req.method === 'POST');
    await page.locator('#series-list button', { hasText: 'Lifecycle ECG' }).click();
    await heldWithin(waveformHold, 'the local waveform request');
    assert.equal(await page.evaluate(() => Boolean(activeViewport().signalRequest) && !activeViewport().signalDisplayed), true, 'the local load is pending');
    await page.locator('#series-list button', { hasText: 'Lifecycle image' }).click();
    await page.waitForFunction(() => activeViewport()?.paintedImage?.info?.modality === 'OT' && !activeViewport().liveBusy && !activeViewport().signalRequest);
    // The mechanism on the local route is the abort: showing the image
    // retires the pending signal and aborts its fetch, so the relay sees the
    // client close its connection while the request is still held. The
    // reply then has no page to land on, which is the discard.
    let aborted = false;
    for (let i = 0; i < 100 && !aborted; i++) { aborted = waveformHold.clientAborted(); if (!aborted) await new Promise(resolve => setTimeout(resolve, 50)); }
    assert.equal(aborted, true, 'the page aborted the held waveform request when the image replaced it');
    waveformHold.release();
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    const localDiscard = await imageShown(page);
    assert.deepEqual([localDiscard.modality, localDiscard.signal, localDiscard.pixel, localDiscard.fault, localDiscard.controlsHidden], ['OT', false, [128, 128, 128, 255], '', true], 'no late local record installs');
    assert.equal(waveformHold.count(), 1);
    // Release then reopen draws again on the local route, twice.
    for (let round = 0; round < 2; round++) {
      await page.locator('#series-list button', { hasText: 'Lifecycle ECG' }).click();
      assert.deepEqual(await ecgDrawn(page, 'lifecycle-ecg.dcm'), [true, true, true], 'reopen round ' + round + ' draws');
      assert.equal(await page.evaluate(() => document.getElementById('ecg-controls').hidden), false);
      await page.locator('#series-list button', { hasText: 'Lifecycle image' }).click();
      await page.waitForFunction(() => activeViewport()?.paintedImage?.info?.modality === 'OT' && !activeViewport().liveBusy && !activeViewport().signal && !activeViewport().signalDisplayed);
      const back = await imageShown(page);
      assert.deepEqual([back.signal, back.pixel, back.controlsHidden, back.readout], [false, [128, 128, 128, 255], true, null], 'release round ' + round + ' returns the image with no stale readout');
    }
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ scope: 'AC21 both routes: held render WASM, Show local then Display again on the same pair before release, one live pair, one publication, duplicate release inert, remote reopen draws, held waveform POST aborted by the series switch, local reopen draws twice',
      closedWorkers, lateReply, heldCounts: { wasm: wasmHold.count(), waveform: waveformHold.count() }, localAbortObserved: aborted }));
  } finally {
    try { if (browser) await browser.close(); }
    finally {
      try { if (proxy) await proxy.close(); }
      finally {
        try { await stopViewer(viewer?.child); }
        finally {
          try { if (upstream) await upstream.close(); }
          finally { if (directory) await rm(directory, { recursive: true, force: true }); }
        }
      }
    }
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
