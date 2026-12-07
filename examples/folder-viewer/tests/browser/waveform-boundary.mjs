/* global remoteOwner, remotePairs, requestAnimationFrame, WheelEvent, MessageChannel, self, structuredClone, navigator */
// F-265 AC23. The remote ECG route holds the boundary. Observational only:
// the page's real workers are wrapped, never replaced, and no reply is
// injected. No measurement, security or trap work. The AC14 arming positive
// control runs once at the end, through the page's real worker message
// path: the worker's counted adapter wrapper moves one real attempt, so
// every zero counter read in this file is a count that could have gone
// red. This file adds its own observational wrapper on the worker's
// `navigator.gpu` so a request from any call site, wasm glue included,
// would be counted, and it reports whether that wrapper was installed
// before the worker replied.
import { newRemoteObservationPage } from "./dicomweb.mjs";
import assert from 'node:assert/strict';
import { createServer } from 'node:net';
import { Buffer } from 'node:buffer';
import { pathToFileURL, fileURLToPath } from 'node:url';
import { installPagePortObserver } from './page-port-observer.mjs';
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
// The same three-lane C.10.9 fixture the reviewed remote observer uses:
// stored 0/500/1000 at sensitivity .001 gives the .5 mV plateau at .6 of
// each default-fit lane. Only the boundary is new here, not the pixels.
function waveform() {
  const sop = '1.2.840.10008.5.1.4.1.1.9.1.2', uid = '2.25.265803';
  const channels = ['I', 'II', 'III'].map(label => Buffer.concat([
    el(0x3a, 0x203, 'SH', label), el(0x3a, 0x21a, 'US', u16(16)),
    el(0x3a, 0x210, 'DS', '0.001'), el(0x3a, 0x212, 'DS', '1'), el(0x3a, 0x213, 'DS', '0'),
    sequence(0x3a, 0x211, [el(8, 0x100, 'SH', 'mV')])
  ]));
  const data = Buffer.alloc(501 * 3 * 2);
  for (let i = 0; i < 501; i++) for (let c = 0; c < 3; c++) data.writeInt16LE(i === 0 ? 0 : i === 500 ? 1000 : 500, (i * 3 + c) * 2);
  const group = Buffer.concat([el(0x3a, 5, 'US', u16(3)), el(0x3a, 0x10, 'UL', u32(501)), el(0x3a, 0x1a, 'DS', '500'),
    el(0x3a, 0x20, 'SH', 'synthetic'), sequence(0x3a, 0x200, channels), el(0x5400, 0x1004, 'US', u16(16)),
    el(0x5400, 0x1006, 'CS', 'SS'), longEl(0x5400, 0x1010, 'OW', data)]);
  const meta = Buffer.concat([longEl(2, 1, 'OB', Buffer.from([0, 1])), el(2, 2, 'UI', sop), el(2, 3, 'UI', uid),
    el(2, 0x10, 'UI', '1.2.840.10008.1.2.1'), el(2, 0x12, 'UI', '2.25.265')]);
  return Buffer.concat([Buffer.alloc(128), Buffer.from('DICM'), el(2, 0, 'UL', u32(meta.length)), meta,
    el(8, 0x16, 'UI', sop), el(8, 0x18, 'UI', uid), el(0x20, 0xd, 'UI', '2.25.265801'), el(8, 0x60, 'CS', 'ECG'),
    el(8, 0x103e, 'LO', 'Boundary synthetic'), el(0x20, 0xe, 'UI', '2.25.265802'), sequence(0x5400, 0x100, [group])]);
}
const STUDY = '2.25.265801', SERIES = '2.25.265802', INSTANCE = '2.25.265803';
const FETCHED = 'The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.';
// Plan defaults for this fixture: timeStart 0, timeSpan 501 / 500 = 1.002 s.
// Three Control wheels of -400 at the centre each halve the span and move
// the start by half the span removed: 1.002 -> .501 -> .2505 -> .12525 and
// 0 + .2505 + .12525 + .062625.
const DEFAULT_VIEW = { timeStart: 0, timeSpan: 1.002, amplitudeScale: 1 };
const BATCHED_VIEW = { timeSpan: 0.12525, timeStart: 0.2505 + 0.12525 + 0.062625, amplitudeScale: 1 };

// The last ecg-view post must have a successful drawn ACK for the same id,
// and the posted view must carry the expected fields exactly.
async function waitView(page, fields) {
  await page.waitForFunction(expected => {
    const b = window.__f265Boundary, post = b.posts.filter(p => p.kind === 'ecg-view').at(-1);
    const ack = post && b.inbound.find(m => m.role === 'render' && m.kind === 'ecg-view' && m.id === post.id);
    return Boolean(ack?.ok === true && ack.drawn === true
      && Object.entries(expected).every(([k, v]) => JSON.stringify(post.view[k]) === JSON.stringify(v)));
  }, fields);
}
async function lanes(page) {
  return page.evaluate(() => {
    const canvas = remotePairs.get(remoteOwner.spawn).canvas, copy = document.createElement('canvas');
    copy.width = canvas.width; copy.height = canvas.height;
    const ctx = copy.getContext('2d'); ctx.drawImage(canvas, 0, 0); const h = canvas.height / 3;
    return [0, 1, 2].map(lane => {
      const y = Math.round((lane + .6) * h);
      const strip = ctx.getImageData(Math.floor(canvas.width * .45), Math.max(0, y - 2), Math.max(1, Math.floor(canvas.width * .1)), 5).data;
      for (let i = 0; i < strip.length; i += 4) if (strip[i + 1] > 0 && strip[i + 1] === strip[i + 2] && strip[i] >= strip[i + 1] && strip[i + 3] === 255) return true;
      return false;
    });
  });
}
async function record(page) {
  return page.evaluate(() => {
    const { posts, inbound } = window.__f265Boundary;
    return { posts, inbound, portPosts: window.__ocelliPagePortPosts() };
  });
}
const kinds = (list, role) => list.filter(p => p.role === role).map(p => p.kind);
const outbound = (posts, role) => posts.filter(p => p.role === role).map(p => [p.kind, p.transfer.join('+')]);
async function displayRemote(page) {
  await page.click('#remote-display');
  await page.waitForFunction(() => activeViewport()?.remoteDisplayed === true && remoteOwner?.sourceKind === 1
    && remoteOwner.waveformPublished === true && remoteOwner.publishedFrame === 0);
  assert.equal(await page.evaluate(() => window.__f265Boundary.bindPair(remotePairs.get(remoteOwner.spawn))), true,
    'both displays must use the same actual decode and render workers');
  assert.deepEqual(await lanes(page), [true, true, true], 'the remote ECG is actually drawn');
}
async function main() {
  const binary = process.env.F265_VIEWER_BINARY;
  if (!binary) throw new Error('F265_VIEWER_BINARY must name a matched normal viewer build');
  let viewer, browser, upstream;
  try {
    const port = await freePort();
    upstream = await startSyntheticDicomweb({ origin: 'http://127.0.0.1:' + port, study: STUDY, series: SERIES,
      instances: [{ uid: INSTANCE, part10: waveform() }] });
    viewer = await startViewer(binary, { OCELLI_PORT: String(port),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url, OCELLI_VIEWER_WADO_URI_URL: upstream.url + '/wado' });
    const { chromium } = await loadPlaywright(); browser = await chromium.launch();
    const page = await newRemoteObservationPage(browser, { viewport: { width: 1100, height: 800 }, deviceScaleFactor: 1 });
    page.setDefaultTimeout(30000);
    const errors = [], workers = [], adapterWraps = [];
    page.on('pageerror', error => errors.push(error.message));
    // The worker's own counter sees JavaScript calls through its counted
    // wrapper only. This observational wrapper sits on the worker realm's
    // `navigator.gpu` object itself, so a request from any call site in that
    // realm, wasm glue included, increments it. It is installed as soon as
    // Playwright surfaces the worker, and the number of render replies the
    // page had already received at that moment is recorded, so a late
    // install is reported rather than hidden.
    page.on('worker', worker => {
      workers.push(worker);
      if (new URL(worker.url()).pathname !== '/render-worker.js') return;
      adapterWraps.push(worker.evaluate(() => {
        const gpu = navigator.gpu;
        self.__f265AdapterCalls = 0;
        if (!gpu) return { gpu: false };
        const original = gpu.requestAdapter;
        Object.defineProperty(gpu, 'requestAdapter', { configurable: true, writable: true, value: function (...args) {
          self.__f265AdapterCalls += 1; return original.apply(this, args);
        } });
        return { gpu: true };
      }).then(async result => ({ ...result, renderRepliesBeforeInstall: await page.evaluate(() => window.__f265Boundary.inbound.filter(m => m.role === 'render').length) }),
      error => ({ error: String(error) })));
    });
    const installBoundaryObserver = () => {
      const actors = new WeakMap(), posts = [], inbound = [];
      let nextActor = 1, members = null;
      const belongs = entry => members === null || entry.actor === members.decode || entry.actor === members.render;
      const b = window.__f265Boundary = {
        get posts() { return posts.filter(belongs); },
        get inbound() { return inbound.filter(belongs); },
        bindPair(pair) {
          const decode = actors.get(pair?.decode), render = actors.get(pair?.render);
          if (!decode || !render || decode === render) return false;
          if (members === null) members = { decode, render };
          return members.decode === decode && members.render === render;
        },
        rafNow: null, inRaf: false
      };
      // Recursive walk over a structured-clone payload with a plain-object
      // allowlist: only null, primitives, plain objects and arrays pass
      // silently. Anything else, a buffer, a typed view, a DataView, a port,
      // a canvas, a bitmap, ImageData, a Blob, a Map or Set or any other
      // class instance, is named with its path. Map and Set entries are
      // walked too, and a payload deeper than the bound is reported rather
      // than silently accepted.
      const binaries = value => {
        const found = [], seen = new Set();
        const walk = (v, path, depth) => {
          if (v === null || typeof v !== 'object') return;
          if (seen.has(v)) return;
          seen.add(v);
          if (depth > 12) { found.push(path + ':depth-cutoff'); return; }
          const proto = Object.getPrototypeOf(v);
          if (Array.isArray(v)) { v.forEach((item, i) => walk(item, path + '[' + i + ']', depth + 1)); return; }
          if (proto === Object.prototype || proto === null) { for (const key of Object.keys(v)) walk(v[key], path + '.' + key, depth + 1); return; }
          found.push(path + ':' + (v.constructor?.name ?? 'object'));
          if (v instanceof Map) { let i = 0; for (const [k, item] of v) { walk(k, path + '.key' + i, depth + 1); walk(item, path + '.get(' + i + ')', depth + 1); i++; } }
          else if (v instanceof Set) { let i = 0; for (const item of v) walk(item, path + '.has(' + i++ + ')', depth + 1); }
        };
        walk(value, '$', 0);
        return found;
      };
      window.__f265BoundaryDetect = binaries;
      const transferOf = arg => Array.isArray(arg) ? arg : Array.isArray(arg?.transfer) ? arg.transfer : [];
      const OriginalWorker = window.Worker;
      window.Worker = class extends OriginalWorker {
        constructor(url, options) {
          super(url, options);
          const path = new URL(String(url), location.href).pathname;
          this.__role = path === '/decode-worker.js' ? 'decode' : path === '/render-worker.js' ? 'render' : path;
          const actor = nextActor++;
          actors.set(this, actor);
          this.addEventListener('message', event => {
            const data = event.data;
            inbound.push({ actor, role: this.__role, kind: data?.kind, id: data?.id, ok: data?.ok, drawn: data?.drawn,
              ports: event.ports.length, binaries: binaries(data),
              readout: data?.kind === 'ecg-view' ? structuredClone(data.readout) : undefined });
          });
        }
        postMessage(...args) {
          const data = args[0];
          const entry = { actor: actors.get(this), role: this.__role, kind: data?.kind, id: data?.id, rafNow: b.rafNow, inRaf: b.inRaf,
            transfer: transferOf(args[1]).map(t => t?.constructor?.name ?? typeof t), binaries: binaries(data) };
          if (data?.kind === 'ecg-view') { entry.view = structuredClone(data.view); entry.readout = structuredClone(data.readout); }
          posts.push(entry);
          return Reflect.apply(OriginalWorker.prototype.postMessage, this, args);
        }
      };
      // Tag every animation-frame callback with its timestamp, so two batch
      // posts inside one frame share rafNow and are caught as one frame. The
      // handle returned to the page is the browser's own, so cancellation
      // behaves exactly as before.
      const originalRaf = window.requestAnimationFrame;
      window.requestAnimationFrame = callback => originalRaf.call(window, timestamp => {
        b.rafNow = timestamp; b.inRaf = true;
        try { return callback(timestamp); } finally { b.inRaf = false; }
      });
    };
    await page.addInitScript(`(${installPagePortObserver})(); (${installBoundaryObserver})();`);
    await page.goto(viewer.url);
    // Detector liveness: the walk names a nested buffer, a typed view, a
    // DataView, a port, a Map value and a class instance, so an empty result
    // on the real traffic is a finding and not a no-op.
    assert.deepEqual(await page.evaluate(() => {
      const port = new MessageChannel().port1;
      class Facts { constructor() { this.n = 1; } }
      return window.__f265BoundaryDetect({ kind: 'x', facts: { samples: new Float32Array(2) }, list: [1, { deep: new ArrayBuffer(4) }], port,
        view: new DataView(new ArrayBuffer(2)), map: new Map([[0, new Uint8Array(1)]]), record: new Facts() });
    }), ['$.facts.samples:Float32Array', '$.list[1].deep:ArrayBuffer', '$.port:MessagePort', '$.view:DataView', '$.map:Map', '$.map.get(0):Uint8Array', '$.record:Facts']);
    await page.click('#source-synthetic');
    await page.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
    await page.click('#source-dicomweb');
    await page.locator('#remote-list button', { hasText: STUDY }).click();
    await page.locator('#remote-list button', { hasText: SERIES }).click();
    await page.locator('#remote-list button', { hasText: INSTANCE }).click();
    await page.waitForFunction(expected => document.querySelector('#remote-state').textContent === expected, FETCHED);
    await displayRemote(page);
    const [render] = workers.filter(w => new URL(w.url()).pathname === '/render-worker.js');
    assert.ok(render && workers.some(w => new URL(w.url()).pathname === '/decode-worker.js'),
      'both worker script endpoints must be observable through Playwright');
    assert.equal(adapterWraps.length, 1);
    const wrap = await adapterWraps[0];
    assert.deepEqual(wrap, { gpu: wrap.gpu, renderRepliesBeforeInstall: 0 }, 'the navigator.gpu wrapper installed without error before any render reply ' + JSON.stringify(wrap));
    assert.equal(typeof wrap.gpu, 'boolean');
    // AC14 pattern, read directly inside the worker, not through status text.
    const readCounters = () => render.evaluate(() => ({ ...self.__ocelliWorkerCounters(), observed: self.__f265AdapterCalls }));
    const counters = await readCounters();
    assert.deepEqual(counters, { adapterRequests: 0, webglContextAttempts: 0, observed: 0 });
    const first = await record(page);
    // Exact outbound inventory for one ECG display: decode gets the body and
    // the channel's decode end on the first stage, render gets the canvas and
    // the other end, and nothing else carries a transfer list. No commands
    // buffer exists on the ECG route. F-202 AC12's set, restricted to it.
    assert.deepEqual(outbound(first.posts, 'decode'), [['stage', 'ArrayBuffer+MessagePort'], ['decode', '']]);
    assert.deepEqual(outbound(first.posts, 'render'), [['stage', 'OffscreenCanvas+MessagePort'], ['show', ''], ['ecg-view', '']]);
    assert.equal(first.portPosts, 0, 'the page sent a port payload or posted on a worker port');
    assert.deepEqual(first.posts.filter(p => p.kind !== 'stage').flatMap(p => p.binaries.map(x => p.role + '/' + p.kind + x)), [], 'only the stage payloads carry binaries, and those are the transferred ones');
    assert.deepEqual(first.posts.find(p => p.role === 'decode' && p.kind === 'stage').binaries, ['$.body:ArrayBuffer', '$.port:MessagePort']);
    assert.deepEqual(first.posts.find(p => p.role === 'render' && p.kind === 'stage').binaries, ['$.canvas:OffscreenCanvas', '$.port:MessagePort']);
    // Inbound: the complete reply sequences, with no binary, class instance
    // or transferred port in any of them. The decode worker answers its
    // stage with status and answers the ECG decode over the channel alone,
    // so the page sees nothing for it (decode-worker.js, the sourceKind 1
    // branch of runDecode posts on the port and returns). The render worker
    // answers stage and show with status, publishes readiness as waveform
    // and the draw as ecg-view.
    assert.deepEqual(kinds(first.inbound, 'decode'), ['status']);
    assert.deepEqual(kinds(first.inbound, 'render'), ['status', 'status', 'waveform', 'ecg-view']);
    assert.deepEqual(first.inbound.flatMap(m => m.binaries), []);
    assert.deepEqual(first.inbound.map(m => m.ports), first.inbound.map(() => 0));
    const firstBatch = first.posts.find(p => p.kind === 'ecg-view');
    assert.equal(firstBatch.inRaf, true, 'the ecg-view batch is posted from an animation frame');
    assert.equal(firstBatch.readout, null);
    assert.deepEqual([firstBatch.view.timeStart, firstBatch.view.timeSpan, firstBatch.view.amplitudeScale], [DEFAULT_VIEW.timeStart, DEFAULT_VIEW.timeSpan, DEFAULT_VIEW.amplitudeScale], 'the first batch carries the plan default fit');
    // The readout request rides the batch as plain fields, and the reply's
    // readout is a plain object, no transfer in either direction (S4, N7).
    const box = await page.evaluate(() => {
      const r = remotePairs.get(remoteOwner.spawn).canvas.getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height };
    });
    const beforeReadout = first.posts.length;
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.waitForFunction(count => {
      const b = window.__f265Boundary, post = b.posts.at(-1);
      const ack = post && b.inbound.find(m => m.role === 'render' && m.kind === 'ecg-view' && m.id === post.id);
      return b.posts.length === count + 1 && post.kind === 'ecg-view' && post.readout !== null && ack?.ok === true && ack.drawn === true;
    }, beforeReadout);
    const readout = await page.evaluate(() => {
      const b = window.__f265Boundary, post = b.posts.at(-1);
      const ack = b.inbound.find(m => m.role === 'render' && m.kind === 'ecg-view' && m.id === post.id);
      return { request: post.readout, transfer: post.transfer, requestBinaries: post.binaries, reply: ack.readout, replyBinaries: ack.binaries,
        text: document.getElementById('ecg-readout').textContent };
    });
    assert.equal(typeof readout.request.x, 'number'); assert.equal(typeof readout.request.y, 'number');
    assert.deepEqual(readout.transfer, []); assert.deepEqual(readout.requestBinaries, []); assert.deepEqual(readout.replyBinaries, []);
    assert.equal(readout.reply !== null && typeof readout.reply === 'object', true, 'the reply carries a plain readout object');
    assert.match(readout.text, /^II: /, 'the plain readout reaches the toolbar text');
    // Several gestures in one task coalesce into ONE post of any kind on the
    // next animation frame, carrying the composed view, the plan's numbers
    // from the default fit. No post of any kind leaves synchronously.
    const batching = await page.evaluate(() => {
      const b = window.__f265Boundary, canvas = remotePairs.get(remoteOwner.spawn).canvas, box = canvas.getBoundingClientRect();
      const posted = b.posts.length, view = structuredClone(remoteOwner.waveform.view);
      for (let i = 0; i < 3; i++) {
        canvas.dispatchEvent(new WheelEvent('wheel', { bubbles: true, cancelable: true, deltaY: -400, ctrlKey: true,
          clientX: box.left + box.width / 2, clientY: box.top + box.height / 2 }));
      }
      return { posted, before: view, postedAfterSync: b.posts.length };
    });
    assert.deepEqual([batching.before.timeStart, batching.before.timeSpan, batching.before.amplitudeScale], [DEFAULT_VIEW.timeStart, DEFAULT_VIEW.timeSpan, DEFAULT_VIEW.amplitudeScale], 'the gestures start from the default fit');
    assert.equal(batching.postedAfterSync, batching.posted, 'no post of any kind leaves synchronously per event');
    await waitView(page, BATCHED_VIEW);
    const after = await record(page);
    assert.equal(after.posts.length, batching.posted + 1, 'three same-task gestures produce exactly one post, the ecg-view batch');
    const views = after.posts.filter(p => p.kind === 'ecg-view');
    assert.deepEqual(views.map(p => p.inRaf), views.map(() => true));
    assert.equal(new Set(views.map(p => p.rafNow)).size, views.length, 'no two ecg-view batches share an animation frame');
    assert.deepEqual(await lanes(page), [true, true, true], 'the traces are still drawn after the batched time zoom');
    // Counter liveness. The same three gestures separated by an animation
    // frame each produce their own batch, so the one-batch count above is
    // the coalescing and not a counter that cannot see a second post.
    const separated = await page.evaluate(async () => {
      const b = window.__f265Boundary, canvas = remotePairs.get(remoteOwner.spawn).canvas, box = canvas.getBoundingClientRect();
      const posted = b.posts.length;
      for (let i = 0; i < 3; i++) {
        canvas.dispatchEvent(new WheelEvent('wheel', { bubbles: true, cancelable: true, deltaY: 400, ctrlKey: true,
          clientX: box.left + box.width / 2, clientY: box.top + box.height / 2 }));
        await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      }
      return { posted, after: b.posts.length, kinds: b.posts.slice(posted).map(p => p.kind) };
    });
    assert.deepEqual(separated.kinds, ['ecg-view', 'ecg-view', 'ecg-view'], 'gestures in separate frames are separate batches and nothing else');
    // Doubling a span is exact in binary, the three subtractions on the
    // start are not, so only the span and the scale are pinned here.
    await waitView(page, { timeSpan: DEFAULT_VIEW.timeSpan, amplitudeScale: 1 });
    // The one message kind the ECG route adds beyond waveform and ecg-view: a
    // viewport change sends a resize as a plain message, no transfer, and
    // the acknowledgement carries no binary either.
    const beforeResize = await page.evaluate(() => window.__f265Boundary.posts.length);
    await page.setViewportSize({ width: 960, height: 700 });
    await page.waitForFunction(count => {
      const b = window.__f265Boundary, post = b.posts.slice(count).find(p => p.kind === 'resize');
      return Boolean(post && b.inbound.find(m => m.role === 'render' && m.kind === 'resize' && m.id === post.id && m.ok === true && m.drawn === true));
    }, beforeResize);
    const resized = await record(page);
    const resizePost = resized.posts.slice(beforeResize).find(p => p.kind === 'resize');
    assert.deepEqual(resized.posts.slice(beforeResize).map(p => [p.role, p.kind, p.transfer.join('+')]), [['render', 'resize', '']], 'the viewport change posts exactly one plain resize');
    assert.deepEqual(resizePost.binaries, []);
    assert.deepEqual(resized.inbound.find(m => m.kind === 'resize' && m.id === resizePost.id).binaries, []);
    assert.deepEqual(await lanes(page), [true, true, true], 'the traces are drawn at the new extent');
    // Lifecycle: Show local then Display again on the same live pair. The
    // release of the held record goes to both workers as plain messages, the
    // second stage carries one more body and no port or canvas because both
    // ends and the canvas are already bound, and the traces draw again.
    // AC22's one body transfer per stage.
    await page.click('#remote-local');
    await page.waitForFunction(() => !activeViewport().remoteDisplayed && remoteOwner === null);
    const released = await record(page);
    assert.deepEqual(outbound(released.posts, 'decode').slice(2), [['release', '']]);
    assert.deepEqual(outbound(released.posts, 'render').slice(-1), [['release', '']]);
    await page.waitForFunction(() => document.querySelector('#remote-state').textContent === 'The DICOMweb panel is idle.');
    // Show local forgets the staged metadata, so the instance is chosen and
    // fetched again before the second Display, on the pair still alive.
    await page.locator('#remote-list button', { hasText: INSTANCE }).click();
    await page.waitForFunction(expected => document.querySelector('#remote-state').textContent === expected, FETCHED);
    await displayRemote(page);
    const again = await record(page);
    assert.deepEqual(outbound(again.posts, 'decode').slice(3), [['stage', 'ArrayBuffer'], ['decode', '']], 'the second stage carries the body alone');
    assert.deepEqual(outbound(again.posts, 'render').slice(outbound(released.posts, 'render').length), [['stage', ''], ['show', ''], ['ecg-view', '']], 'the second render stage transfers nothing new');
    assert.deepEqual(again.posts.find(p => p.role === 'decode' && p.kind === 'stage' && p.transfer.length === 1).binaries, ['$.body:ArrayBuffer']);
    assert.deepEqual(kinds(again.inbound, 'decode'), ['status', 'status', 'status'], 'stage, release and stage replies, both decodes answered on the channel');
    assert.deepEqual(kinds(again.inbound, 'render').filter(k => k !== 'ecg-view'), ['status', 'status', 'waveform', 'resize', 'status', 'status', 'status', 'waveform']);
    assert.deepEqual(outbound(again.posts, 'render').filter(([k]) => k !== 'ecg-view'), [['stage', 'OffscreenCanvas+MessagePort'], ['show', ''], ['resize', ''], ['release', ''], ['stage', ''], ['show', '']]);
    // Whole-run invariants: the complete transfer multiset, no port post, no
    // inbound binary or transferred port, the counters still zero, and both
    // workers are the same instances that served the first display.
    assert.deepEqual(again.posts.flatMap(p => p.transfer).sort(), ['ArrayBuffer', 'ArrayBuffer', 'MessagePort', 'MessagePort', 'OffscreenCanvas']);
    assert.equal(again.portPosts, 0); assert.deepEqual(again.inbound.flatMap(m => m.binaries), []);
    assert.equal(again.inbound.reduce((n, m) => n + m.ports, 0), 0);
    assert.equal(workers.filter(w => new URL(w.url()).pathname === '/render-worker.js').length, 1,
      'no additional render worker was spawned during either display');
    assert.equal(await page.evaluate(() => remotePairs.size), 1, 'only one remote pair served both displays');
    assert.deepEqual(await readCounters(), { adapterRequests: 0, webglContextAttempts: 0, observed: 0 });
    assert.deepEqual(errors, []);
    // The positive control, after every observation above. The page posts
    // the stage the worker's arming field names (render-worker.js
    // `probeAdapter`), over the same worker message path every real stage
    // takes, so the counted adapter wrapper runs one real attempt. The
    // worker's own counter must move, which is what lets every zero read
    // above fail: a guard removed on the ECG route would surface as a
    // nonzero count there and not as a green file. When the realm exposes
    // navigator.gpu, the observational wrapper must move with it, because
    // it sits on the real requestAdapter and not beside it. The unsolicited
    // stage reply carries an id the page never issued, and the page's reply
    // handlers drop it.
    await page.evaluate(() => {
      const pair = remotePairs.get(remoteOwner.spawn);
      pair.render.postMessage({ kind: 'stage', id: 900001, probeAdapter: true,
        sourceKind: remoteOwner.sourceKind, decode: pair.decodeGeneration });
    });
    let probe = null;
    for (let attempt = 0; attempt < 50 && !probe; attempt += 1) {
      await new Promise(resolve => setTimeout(resolve, 100));
      const counters = await readCounters();
      if (counters.adapterRequests !== 0) probe = counters;
    }
    assert.ok(probe, 'the arming stage must move the worker adapter counter');
    assert.equal(probe.adapterRequests, 1, 'exactly one counted adapter attempt');
    assert.equal(probe.webglContextAttempts, 0);
    if (wrap.gpu === true) {
      assert.equal(probe.observed, 1, 'the observational wrapper sits on the real requestAdapter');
    } else {
      assert.equal(await render.evaluate(() => navigator.gpu), undefined, 'the realm reports no gpu, so the wrapper had none to sit on');
    }
    console.log(JSON.stringify({ scope: 'AC23 actual normal workers: exact outbound transfer inventory, plain-object inbound walk, worker counter and navigator.gpu wrapper reads, plain readout fields, same-frame batching from the default fit, release and redisplay on the same pair',
      counters, adapterWrapper: wrap, outbound: { decode: outbound(again.posts, 'decode'), render: outbound(again.posts, 'render') },
      inbound: { decode: kinds(again.inbound, 'decode'), render: kinds(again.inbound, 'render') },
      armedAdapterPositiveControl: 'run once after every zero read, through the real worker message path: the worker counter moved one counted attempt' + (wrap.gpu === true ? ' and the observational wrapper moved with it' : ' and the realm exposes no navigator.gpu, so the observational wrapper had none to sit on') }));
  } finally {
    try { if (browser) await browser.close(); }
    finally {
      try { await stopViewer(viewer?.child); }
      finally { if (upstream) await upstream.close(); }
    }
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
