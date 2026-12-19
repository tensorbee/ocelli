#!/usr/bin/env node
/* global seriesList */
// Supplemental 192 by 192 HEVC product demonstration.
//
// The four approved corpus clips are unchanged. This script exists because
// the NVIDIA HEVC VLD driver refuses 64 by 64 pictures, so the corpus HEVC
// cases cannot paint natively on this host. It drives the actual folder page
// against a generated 192 by 192 synthetic DICOM, checks that the source is
// the native producer, and verifies every frame's identity from the painted
// canvas. It is a demonstration, not a corpus gate.
//
// Usage, under the device lock and the qualified VA environment:
//   node examples/folder-viewer/tests/browser/native-video-supplemental.mjs \
//     target/release/ocelli-folder-viewer \
//     /tmp/ocelli-f311-supplemental/synthetic/video_hevc_supplemental_192.dcm \
//     192 192 60
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { copyFile, mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { resolveNativeVideo } from "./native-video-capability.mjs";

const binary = process.argv[2];
const dicom = process.argv[3];
const width = Number(process.argv[4] ?? 192);
const height = Number(process.argv[5] ?? 192);
const frames = Number(process.argv[6] ?? 60);
assert(binary && dicom, "usage: native-video-supplemental.mjs <binary> <dicom> [width] [height] [frames]");
assert(Number.isInteger(width) && width >= 144, "the supplemental width must be at least the HEVC driver minimum");
assert(Number.isInteger(height) && height >= 144, "the supplemental height must be at least the HEVC driver minimum");
assert(Number.isInteger(frames) && frames > 0, "the supplemental frame count must be positive");

function digest(bytes) { return createHash("sha256").update(bytes).digest("hex"); }

// The page's documented sixteen-bit marker. The same reader the corpus
// Scrubber uses, so a wrong frame cannot pass by being close.
function identity(witness) {
  assert.equal(witness.blocks.length, 8);
  assert.equal(witness.opaque, true, "a transparent bitmap is not a frame");
  assert.ok(witness.neutral > 64 && witness.neutral < 192, "neutral source patch was not painted");
  let code = 0;
  for (const value of witness.blocks) {
    const pair = [0, 85, 170, 255].reduce((best, level, at, levels) =>
      Math.abs(value - level) < Math.abs(value - levels[best]) ? at : best, 0);
    code = code * 4 + pair;
  }
  return code;
}

async function witness(page) {
  return await page.evaluate(async () => {
    const vp = viewports[0], canvas = vp.dom.canvas, rect = canvas.getBoundingClientRect();
    const bytes = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data;
    const mean = (x0, y0, x1, y1) => {
      let total = 0, count = 0;
      for (let y = y0; y < y1; y += 1) for (let x = x0; x < x1; x += 1) {
        const at = (y * canvas.width + x) * 4;
        total += (bytes[at] + bytes[at + 1] + bytes[at + 2]) / 3;
        count += 1;
      }
      return total / count;
    };
    const blocks = [];
    for (let row = 0; row < 2; row += 1) for (let column = 0; column < 4; column += 1) {
      blocks.push(mean(column * 16 + 4, row * 16 + 4, column * 16 + 12, row * 16 + 12));
    }
    let opaque = true;
    for (let at = 3; at < bytes.length; at += 4) if (bytes[at] !== 255) opaque = false;
    const rgb = new Uint8Array(bytes.length / 4 * 3);
    for (let source = 0, target = 0; source < bytes.length; source += 4, target += 3) {
      rgb[target] = bytes[source];
      rgb[target + 1] = bytes[source + 1];
      rgb[target + 2] = bytes[source + 2];
    }
    const sha = await crypto.subtle.digest("SHA-256", rgb);
    return { blocks, neutral: mean(24, 48, 40, 56), opaque,
      rgbSha256: Array.from(new Uint8Array(sha), value => value.toString(16).padStart(2, "0")).join(""),
      width: canvas.width, height: canvas.height,
      visible: !vp.dom.stage.hidden && !vp.dom.cell.hidden && rect.width > 0 && rect.height > 0,
      frame: vp.paintedImage?.frame ?? null, counter: document.getElementById("counter").textContent };
  });
}

async function state(page) {
  return await page.evaluate(() => {
    const vp = viewports[0], image = currentImage(vp);
    return { painted: vp.paintedImage?.frame ?? null, notice: vp.videoNotice,
      samples: image?.video?.source?.samples ?? null, source: image?.video?.source ?? null,
      error: image?.video?.error?.message ?? null, http: window.__f311?.http ?? [] };
  });
}

const capability = resolveNativeVideo(binary);
assert.equal(capability.state, "available",
  `the supplemental demonstration needs an available native backend, the viewer reports ${capability.backend}`);

const scratch = await mkdtemp(join(tmpdir(), "ocelli-f311-supplemental-"));
const viewer = await startViewer(binary);
let browser;
try {
  await copyFile(dicom, join(scratch, "supplemental.dcm"));
  const { chromium } = await loadPlaywright();
  browser = await chromium.launch({ channel: "chrome", headless: true });
  const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
  page.setDefaultTimeout(60_000);
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.addInitScript(() => {
    const seen = window.__f311 = { http: [] };
    const nativeFetch = window.fetch;
    window.fetch = function(input, init) {
      const headers = new Headers(init?.headers);
      const record = { path: String(input), file: headers.get("X-Ocelli-File"),
        sample: headers.get("X-Ocelli-Frame"), slot: headers.get("X-Ocelli-Video-Slot"),
        issue: headers.get("X-Ocelli-Video-Issue"), epoch: headers.get("X-Ocelli-Video-Epoch") };
      seen.http.push(record);
      const pending = Reflect.apply(nativeFetch, this, arguments);
      pending.then(async response => {
        record.status = response.status;
        if (!response.ok) return;
        if (record.path === "/video-want") record.acknowledgement = await response.clone().json();
        if (record.path === "/preview") {
          record.preview = { frame: response.headers.get("X-Ocelli-Frame"),
            width: Number(response.headers.get("X-Ocelli-Width")),
            height: Number(response.headers.get("X-Ocelli-Height")),
            source: response.headers.get("X-Ocelli-Source") };
        }
      }).catch(error => { record.observerError = String(error).slice(0, 240); });
      return pending;
    };
  });
  await page.goto(viewer.url);
  await page.locator("#folder").setInputFiles(scratch);
  await page.waitForFunction(() => seriesList.length > 0
    && (activeViewport().paintedImage || activeViewport().videoNotice), null, { timeout: 60_000 });
  const initial = await state(page);
  assert.equal(initial.notice, "", `the supplemental source was refused: ${initial.notice}`);
  assert.equal(initial.source?.producer, "native", "the supplemental source must use the native producer");
  assert.deepEqual(initial.source?.visibleSize, { width, height });
  assert.equal(initial.source?.samples, frames);
  assert.match(initial.source?.codec ?? "", /^(?:hvc1|hev1|avc1)\./u);
  const rows = [];
  for (let frame = 0; frame < frames; frame += 1) {
    const accepted = await page.evaluate(async frame => await showIndex(viewports[0], frame), frame);
    assert.equal(accepted, true, `frame ${frame} was not accepted`);
    await page.waitForFunction(frame => viewports[0]?.paintedImage?.frame === frame, frame, { timeout: 60_000 });
    const seen = await witness(page);
    assert.equal(seen.visible, true, `frame ${frame} canvas is not visible`);
    assert.equal(seen.width, width, `frame ${frame} canvas width`);
    assert.equal(seen.height, height, `frame ${frame} canvas height`);
    assert.equal(identity(seen), frame, `frame ${frame} pixels disagree with the synthetic identity`);
    rows.push({ frame, counter: seen.counter, rgbSha256: seen.rgbSha256 });
  }
  const final = await state(page);
  const wants = final.http.filter(row => row.path === "/video-want" && row.sample === String(frames - 1));
  assert.equal(wants.length, 1, "the last frame needs one native want");
  assert.equal(wants[0].acknowledgement?.hit, true, "the native producer must materialize the last frame");

  // The backward seek sequence crosses every GOP boundary in both
  // directions. Each target must repaint the exact RGB the initial pass
  // recorded, not merely the right identity marker.
  const httpFloor = final.http.length;
  const seekTargets = [59, 11, 47, 0];
  const seeks = [];
  for (const target of seekTargets) {
    const accepted = await page.evaluate(async frame => await showIndex(viewports[0], frame), target);
    assert.equal(accepted, true, `seek frame ${target} was not accepted`);
    await page.waitForFunction(frame => viewports[0]?.paintedImage?.frame === frame, target, { timeout: 60_000 });
    const seen = await witness(page);
    assert.equal(seen.visible, true, `seek frame ${target} canvas is not visible`);
    assert.equal(identity(seen), target, `seek frame ${target} pixels disagree with the synthetic identity`);
    assert.equal(seen.rgbSha256, rows[target].rgbSha256,
      `seek frame ${target} RGB differs from the initial pass`);
    seeks.push({ frame: target, counter: seen.counter, rgbSha256: seen.rgbSha256 });
  }
  const afterSeeks = await state(page);
  const seekWants = afterSeeks.http.slice(httpFloor)
    .filter(row => row.path === "/video-want" && row.sample === String(seekTargets.at(-1)));
  assert.ok(seekWants.length > 0, "the last seek needs a native want");
  assert.equal(seekWants.at(-1).acknowledgement?.hit, true,
    "the native producer must materialize the last seek");
  assert.deepEqual(errors, [], "the page raised an error");
  const report = { schema: "ocelli-native-video-supplemental-record-v1",
    binarySha256: digest(await readFile(binary)),
    dicomSha256: digest(await readFile(dicom)),
    capability, source: initial.source, frames: rows.length,
    first: rows[0], last: rows[rows.length - 1],
    identities: rows.map(row => row.frame), wantHit: wants[0].acknowledgement.hit,
    seekTargets, seeks, seekWantHit: seekWants.at(-1).acknowledgement.hit };
  console.log(JSON.stringify(report));
} finally {
  if (browser) await browser.close();
  await stopViewer(viewer.child);
  await rm(scratch, { recursive: true, force: true });
}
