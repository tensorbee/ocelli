/* global seriesList, getComputedStyle, requestAnimationFrame */
// F-265 AC20 on the local route. While a waveform is displayed no painter
// writes over the traces and the preset and number-key routes refuse with
// the named sentence, and showing an image in the same cell restores every
// painter to exactly what it showed before. No measurement, security or
// trap work.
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
  return Buffer.concat([Buffer.alloc(128), Buffer.from('DICM'), el(2, 0, 'UL', u32(meta.length)), meta, el(8, 0x16, 'UI', sop), el(8, 0x18, 'UI', uid),
    el(8, 0x20, 'DA', '20240102'), el(8, 0x30, 'TM', '101500'), el(0x10, 0x10, 'PN', 'Painter^Synthetic'), el(0x10, 0x20, 'LO', 'P265'), el(0x20, 0xd, 'UI', '2.25.265951'), ...fields]);
}
function waveform() {
  const channels = ['I', 'II', 'III'].map(label => Buffer.concat([
    el(0x3a, 0x203, 'SH', label), el(0x3a, 0x21a, 'US', u16(16)),
    el(0x3a, 0x210, 'DS', '0.001'), el(0x3a, 0x212, 'DS', '1'), el(0x3a, 0x213, 'DS', '0'),
    sequence(0x3a, 0x211, [el(8, 0x100, 'SH', 'mV')])
  ]));
  const data = Buffer.alloc(501 * 3 * 2);
  for (let i = 0; i < 501; i++) for (let c = 0; c < 3; c++) data.writeInt16LE(i === 0 ? 0 : i === 500 ? 1000 : 500, (i * 3 + c) * 2);
  const group = Buffer.concat([el(0x3a, 5, 'US', u16(3)), el(0x3a, 0x10, 'UL', u32(501)), el(0x3a, 0x1a, 'DS', '500'), el(0x3a, 0x20, 'SH', 'synthetic'), sequence(0x3a, 0x200, channels), el(0x5400, 0x1004, 'US', u16(16)), el(0x5400, 0x1006, 'CS', 'SS'), longEl(0x5400, 0x1010, 'OW', data)]);
  return file('1.2.840.10008.5.1.4.1.1.9.1.2', '2.25.265953', [el(8, 0x60, 'CS', 'ECG'), el(8, 0x103e, 'LO', 'Painter ECG'), el(0x20, 0xe, 'UI', '2.25.265952'), sequence(0x5400, 0x100, [group])]);
}
// An oriented, spaced CT slice so the corners, edge letters and scale bar
// all have something to show, with a file window and the modality presets.
function image() {
  const data = Buffer.alloc(32); for (let i = 0; i < 32; i += 2) data.writeUInt16LE(128, i);
  return file('1.2.840.10008.5.1.4.1.1.2', '2.25.265955', [el(8, 0x60, 'CS', 'CT'), el(8, 0x103e, 'LO', 'Painter CT'), el(0x20, 0xe, 'UI', '2.25.265954'),
    el(0x20, 0x13, 'IS', '1'), el(0x20, 0x32, 'DS', '0\\0\\0'), el(0x20, 0x37, 'DS', '1\\0\\0\\0\\1\\0'), el(0x20, 0x52, 'UI', '2.25.265956'),
    el(0x28, 2, 'US', u16(1)), el(0x28, 4, 'CS', 'MONOCHROME2'), el(0x28, 0x10, 'US', u16(4)), el(0x28, 0x11, 'US', u16(4)), el(0x28, 0x30, 'DS', '1\\1'),
    el(0x28, 0x100, 'US', u16(16)), el(0x28, 0x101, 'US', u16(16)), el(0x28, 0x102, 'US', u16(15)), el(0x28, 0x103, 'US', u16(0)),
    el(0x28, 0x1050, 'DS', '127.5'), el(0x28, 0x1051, 'DS', '255'), el(0x28, 0x1056, 'CS', 'LINEAR_EXACT'), longEl(0x7fe0, 0x10, 'OW', data)]);
}
// Every painter's computed state in the active cell, plus the window list.
async function painters(page) {
  return page.evaluate(() => {
    const vp = activeViewport(), dom = vp.dom, box = node => ({ hidden: node.hidden, text: node.textContent, display: getComputedStyle(node).display });
    return {
      corners: Object.fromEntries(['tl', 'tr', 'bl', 'br'].map(k => [k, box(dom.corners[k])])),
      edges: Object.fromEntries(['left', 'right', 'top', 'bottom'].map(k => [k, box(dom.edges[k])])),
      scale: { hidden: dom.scale.hidden, label: dom.scaleLabel.textContent, display: getComputedStyle(dom.scale).display },
      ink: dom.ink.childElementCount, refs: dom.refs.style.display,
      windows: Array.from(document.querySelectorAll('#window-list button')).map(b => [b.textContent, b.disabled, b.className]),
      toggles: ['toggle-corners', 'toggle-letters'].map(id => document.getElementById(id).classList.contains('active')),
      state: JSON.stringify([vp.windowChoice, vp.activePreset, vp.windowIndex, vp.overrideWindow, vp.rotation, vp.flipH, vp.flipV, vp.invert])
    };
  });
}
async function main() {
  const binary = process.env.F265_VIEWER_BINARY;
  if (!binary) throw new Error('F265_VIEWER_BINARY must name a matched normal viewer build');
  let viewer, browser, directory;
  try {
    directory = await mkdtemp(join(tmpdir(), 'ocelli-f265-painters-'));
    await writeFile(join(directory, 'painter-ecg.dcm'), waveform());
    await writeFile(join(directory, 'painter-ct.dcm'), image());
    const port = await freePort();
    viewer = await startViewer(binary, { OCELLI_PORT: String(port) });
    const { chromium } = await loadPlaywright(); browser = await chromium.launch();
    const page = await browser.newPage({ viewport: { width: 1100, height: 800 }, deviceScaleFactor: 1 });
    page.setDefaultTimeout(30000);
    const errors = []; page.on('pageerror', error => errors.push(error.message));
    await page.goto(viewer.url);
    await page.locator('#folder').setInputFiles(directory);
    await page.waitForFunction(() => seriesList.length === 2 && activeViewport()?.paintedImage);
    await page.locator('#series-list button', { hasText: 'Painter CT' }).click();
    await page.waitForFunction(() => activeViewport()?.paintedImage?.info?.modality === 'CT' && !activeViewport().liveBusy && !activeViewport().signalDisplayed);
    const before = await painters(page);
    // The image really drives the painters, so their later absence under the
    // waveform is a guard and not an image with nothing to show.
    assert.equal(before.corners.tl.hidden, false); assert.match(before.corners.tl.text, /Painter/);
    assert.match(before.corners.tr.text, /CT Painter CT/);
    assert.equal(before.edges.left.hidden, false); assert.ok(before.edges.left.text.length > 0, 'edge letters from the orientation');
    assert.ok(before.windows.length >= 2, 'the window list offers the file window and presets');
    assert.ok(before.windows.some(([, disabled]) => !disabled), 'at least one enabled window row on the image');
    await page.locator('#series-list button', { hasText: 'Painter ECG' }).click();
    await page.waitForFunction(() => activeViewport()?.signalDisplayed === true && !activeViewport().signal.raf && activeViewport().signal.readyDone);
    const during = await painters(page);
    for (const k of ['tl', 'tr', 'bl', 'br']) assert.deepEqual([during.corners[k].hidden, during.corners[k].text], [true, ''], 'corner ' + k + ' is not written over the traces');
    for (const k of ['left', 'right', 'top', 'bottom']) assert.deepEqual([during.edges[k].hidden, during.edges[k].text], [true, ''], 'edge ' + k + ' is not written');
    assert.equal(during.scale.hidden, true); assert.equal(during.scale.display, 'none');
    assert.equal(during.ink, 0); assert.equal(during.refs, 'none');
    // Toggling the overlay buttons while the waveform shows must not bring a
    // painter back, and the toggles are returned to their original state.
    assert.deepEqual(before.toggles, [true, true], 'both overlay toggles start active, so each first click deactivates and each second click reactivates');
    for (const id of ['toggle-corners', 'toggle-letters']) {
      for (const step of ['deactivate', 'reactivate']) {
        await page.click('#' + id);
        const again = await painters(page);
        assert.deepEqual([again.corners.tl.hidden, again.edges.left.hidden, again.scale.hidden, again.ink], [true, true, true, 0], id + ' ' + step + ' leaves every painter off');
      }
    }
    assert.deepEqual((await painters(page)).toggles, before.toggles);
    // Preset entry points. The window list offers no row at all over a
    // waveform and its note carries the named sentence, so no preset button
    // exists to press, and the number keys, the other preset route, refuse
    // with the named sentence and change neither the signal, its view, the
    // image state nor a pixel. Key 0 is the fit route, refused the same way.
    assert.deepEqual(during.windows, [], 'no window row is offered over a waveform');
    const note = await page.locator('#window-note').textContent();
    assert.equal(note, 'Not available on a waveform.', 'the window list carries the one named sentence, coordinator clarification of the AC20 window-list clause');
    const held = await page.evaluate(() => {
      const vp = activeViewport(); window.__f265PaintOwner = vp.signal;
      return { view: JSON.stringify(vp.signal.view), bitmap: vp.dom.canvas.toDataURL() };
    });
    const refusals = [];
    for (const [label, act] of [
      ['number key 1', async () => { const b = await page.locator('.cell.active canvas.view').boundingBox(); await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2); await page.keyboard.press('1'); }],
      ['number key 0, the fit route', () => page.keyboard.press('0')]]) {
      await page.evaluate(() => { document.getElementById('status').textContent = ''; });
      await act();
      const r = await page.evaluate(async () => {
        await new Promise(requestAnimationFrame);
        const vp = activeViewport();
        return { text: document.getElementById('status').textContent, owner: vp.signal === window.__f265PaintOwner,
          view: JSON.stringify(vp.signal.view), bitmap: vp.dom.canvas.toDataURL(), displayed: vp.signalDisplayed,
          state: JSON.stringify([vp.windowChoice, vp.activePreset, vp.windowIndex, vp.overrideWindow, vp.rotation, vp.flipH, vp.flipV, vp.invert]) };
      });
      refusals.push([label, r.text]);
      assert.deepEqual([r.text, r.owner, r.view === held.view, r.bitmap === held.bitmap, r.displayed, r.state === during.state],
        ['Not available on a waveform.', true, true, true, true, true], label + ' refusal');
    }
    // Showing the image in the same cell restores every painter exactly.
    await page.locator('#series-list button', { hasText: 'Painter CT' }).click();
    await page.waitForFunction(() => {
      const vp = activeViewport();
      return vp.paintedImage?.info?.modality === 'CT' && !vp.liveBusy && !vp.signalDisplayed && !vp.signal;
    });
    const after = await painters(page);
    assert.deepEqual(after, before, 'every painter and the window list return to their pre-waveform state');
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ scope: 'AC20 local route: painters off under the waveform, toggles inert, preset and number-key refusals with held signal and pixels, exact painter restoration on the image', refusals, windowNoteOverWaveform: note,
      restored: { corners: after.corners.tl.text.split('\n')[0], edges: Object.values(after.edges).map(e => e.text), scale: after.scale } }));
  } finally {
    try { if (browser) await browser.close(); }
    finally {
      try { await stopViewer(viewer?.child); }
      finally { if (directory) await rm(directory, { recursive: true, force: true }); }
    }
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
