// F-241 AC16. Functional colour divergence, never a performance observation.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { finishVideoRun, identity } from "./video.mjs";

function digest(bytes) { return createHash("sha256").update(bytes).digest("hex"); }

/** Absolute byte differences, separate per channel, with no acceptance limit. */
export function colourDifference(candidate, reference) {
  assert.ok(candidate.length > 0 && candidate.length % 4 === 0);
  assert.equal(candidate.length, reference.length);
  const totals = [0, 0, 0], largest = [0, 0, 0];
  for (let at = 0; at < candidate.length; at += 4) {
    assert.equal(candidate[at + 3], 255); assert.equal(reference[at + 3], 255);
    for (let channel = 0; channel < 3; channel += 1) {
      const a = candidate[at + channel], b = reference[at + channel];
      assert.ok(Number.isInteger(a) && a >= 0 && a <= 255);
      assert.ok(Number.isInteger(b) && b >= 0 && b <= 255);
      const difference = Math.abs(a - b);
      totals[channel] += difference;
      largest[channel] = Math.max(largest[channel], difference);
    }
  }
  return { pixels: candidate.length / 4, totals, largest };
}

function frameIdentity(bytes) {
  assert.equal(bytes.length, 64 * 64 * 4);
  const mean = (x0, y0, x1, y1) => {
    let sum = 0, count = 0;
    for (let y = y0; y < y1; y += 1) for (let x = x0; x < x1; x += 1) {
      const at = (y * 64 + x) * 4;
      sum += (bytes[at] + bytes[at + 1] + bytes[at + 2]) / 3; count += 1;
    }
    return sum / count;
  };
  const blocks = [];
  for (let row = 0; row < 2; row += 1) for (let column = 0; column < 4; column += 1) {
    blocks.push(mean(column * 16 + 4, row * 16 + 4, column * 16 + 12, row * 16 + 12));
  }
  return identity({ blocks, neutral: mean(24, 48, 40, 56),
    opaque: bytes.every((value, at) => at % 4 !== 3 || value === 255) });
}

export async function observeColour({ binary, corpus, output }) {
  assert.ok(binary && corpus, "explicit matched viewer binary and synthetic corpus are required");
  const scratch = await mkdtemp(join(tmpdir(), "ocelli-f241-colour-"));
  let server, browser, referencePage, primary = null;
  const result = { scope: "AC16 actual Folder versus Chrome video colour only, unscored", frames: [],
    timingAcquired: false, fullFeatureAcceptance: false };
  try {
    const name = "video_h264_mp4", source = join(corpus, "synthetic", name + ".dcm");
    const clip = await readFile(join(corpus, "video_streams", name + ".bin"));
    const instance = await readFile(source);
    const gold = JSON.parse(await readFile(join(corpus, "video_streams", name + ".gold.json"), "utf8"));
    const audit = JSON.parse(await readFile(join(corpus, "video_streams", name + ".audit.json"), "utf8"));
    assert.equal(digest(instance), gold.part10_sha256); assert.equal(digest(clip), gold.clip_sha256);
    assert.equal(audit.native_facts.inputSha256, digest(instance));
    assert.equal(audit.native_facts.streamSha256, digest(clip));
    assert.equal(gold.case.frames, 60); assert.equal(gold.case.rate, 25);
    const folder = join(scratch, "dicom"); await mkdir(folder); await copyFile(source, join(folder, name + ".dcm"));
    result.input = { part10Sha256: digest(instance), streamSha256: digest(clip), nativeProducerSha256: audit.producer_sha256,
      nativeStreamColour: null, sourceFrames: 60, sourceRate: 25 };
    result.harnessSha256 = digest(await readFile(fileURLToPath(import.meta.url)));
    server = await startViewer(binary);
    const { chromium } = await loadPlaywright(); browser = await chromium.launch({ channel: "chrome", headless: true });
    result.browserVersion = browser.version();
    const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
    const errors = []; page.on("pageerror", error => errors.push(error.message));
    await page.goto(server.url); await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => activeViewport().paintedImage !== null, null, { timeout: 60_000 });
    result.input.nativeStreamColour = await page.evaluate(() => currentImage(activeViewport()).video.source.colour);
    // The reference owns a separate blank page and an exact-byte Blob.
    // The product page remains the actual unchanged Folder route.
    referencePage = await browser.newPage();
    await referencePage.evaluate(async encoded => {
      window.__f241ColourUrl = URL.createObjectURL(new window.Blob([new Uint8Array(encoded)], { type: "video/mp4" }));
      const video = document.createElement("video"); video.muted = true; video.preload = "auto";
      video.width = 64; video.height = 64; video.setAttribute("aria-label", "Synthetic Chrome colour reference");
      document.body.append(video); window.__f241ColourVideo = video;
      await new Promise((resolve, reject) => {
        const timeout = setTimeout(() => reject(new Error("reference video did not load")), 60_000);
        const loaded = () => { clearTimeout(timeout); resolve(); };
        video.addEventListener("loadeddata", loaded, { once: true });
        video.addEventListener("error", () => { clearTimeout(timeout); reject(new Error("reference video decode refused")); }, { once: true });
        video.src = window.__f241ColourUrl; video.load();
      });
    }, Array.from(clip));
    const totals = [0, 0, 0], largest = [0, 0, 0]; let pixels = 0;
    for (let index = 0; index < 60; index += 1) {
      const candidate = await page.evaluate(async index => {
        const vp = activeViewport();
        if (index !== 0) {
          const accepted = await showIndex(vp, index);
          if (accepted !== true) throw new Error("Folder colour frame was not published");
        }
        const canvas = vp.dom.canvas, box = canvas.getBoundingClientRect();
        if (vp.dom.stage.hidden || box.width <= 0 || box.height <= 0 || canvas.width !== 64 || canvas.height !== 64) {
          throw new Error("the actual Folder colour canvas is not visible64x64");
        }
        if (vp.paintedImage.frame !== index) throw new Error("Folder colour image identity is stale");
        return Array.from(canvas.getContext("2d").getImageData(0, 0, 64, 64).data);
      }, index);
      const reference = await referencePage.evaluate(async index => {
        const video = window.__f241ColourVideo;
        await new Promise((resolve, reject) => {
          const timeout = setTimeout(() => reject(new Error("reference video seek did not settle")), 60_000);
          video.addEventListener("seeked", () => { clearTimeout(timeout); resolve(); }, { once: true });
          // This is only a seek stimulus. The embedded code below decides
          // which frame actually arrived, never currentTime times rate.
          video.currentTime = (index + 0.25) / 25;
        });
        const reference = document.createElement("canvas"); reference.width = 64; reference.height = 64;
        const context = reference.getContext("2d"); context.drawImage(video, 0, 0, 64, 64);
        return Array.from(context.getImageData(0, 0, 64, 64).data);
      }, index);
      assert.equal(frameIdentity(candidate), index, "the actual Folder pixels identify another frame");
      assert.equal(frameIdentity(reference), index, "the actual Chrome video pixels identify another frame");
      const difference = colourDifference(candidate, reference);
      for (let channel = 0; channel < 3; channel += 1) {
        totals[channel] += difference.totals[channel]; largest[channel] = Math.max(largest[channel], difference.largest[channel]);
      }
      pixels += difference.pixels; result.frames.push({ index, ...difference });
    }
    assert.deepEqual(errors, []);
    await referencePage.evaluate(() => URL.revokeObjectURL(window.__f241ColourUrl));
    await referencePage.close(); referencePage = null;
    result.channels = ["r", "g", "b"].map((name, channel) => ({ name, largest: largest[channel], mean: totals[channel] / pixels }));
    result.pixels = pixels; result.controlsPassed = true;
    return result;
  } catch (error) { primary = error; result.controlsPassed = false; result.failure = String(error?.stack ?? error); throw error; }
  finally {
    await finishVideoRun([
      ["browser", async () => { if (browser) await browser.close(); }],
      ["viewer", async () => { if (server) await stopViewer(server.child); }],
      ["scratch", async () => { await rm(scratch, { recursive: true, force: true }); }],
    ], result, output ? async () => { await writeFile(output, JSON.stringify(result, null, 2) + "\n"); } : null, primary);
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.includes("--self-test")) {
    const result = colourDifference([0, 10, 20, 255, 30, 40, 50, 255], [5, 10, 10, 255, 20, 60, 55, 255]);
    assert.deepEqual(result, { pixels: 2, totals: [15, 20, 15], largest: [10, 20, 10] });
    assert.throws(() => colourDifference([0, 0, 0, 0], [0, 0, 0, 255]));
    console.log("AC16 labelled CPU colour-difference control passed, no browser started");
  } else {
    assert.ok(process.env.OCELLI_VIDEO_COLOUR_REPORT, "set OCELLI_VIDEO_COLOUR_REPORT to retain the actual AC16 figures");
    await observeColour({ binary: process.env.OCELLI_VIEWER_BINARY, corpus: process.env.OCELLI_VIDEO_CORPUS,
      output: process.env.OCELLI_VIDEO_COLOUR_REPORT });
  }
}
