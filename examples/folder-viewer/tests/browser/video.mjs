// F-241 functional Folder controls. No clock, memory or benchmark observations.
// Run against an explicitly built matched viewer. Synthetic inputs only.
/* global seriesList, openHeaders, modal, stepInterval, cineText, displayedImage,
  askMeasure, requestValue, valueState, setLayout, loadSeries, resetViewports,
  folderVideoClosed, dropFileGrey, requestGrey */
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { runInNewContext } from "node:vm";
import { startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets } from "./workflow-case-receipts.mjs";
import { resolveNativeVideo } from "./native-video-capability.mjs";

const CASES = [
  ["video_h264_mp4", "h264", 8], ["video_h264_ts", "h264", 8],
  ["video_hevc_main_mp4", "hevc", 8], ["video_hevc_main_ts", "hevc", 8],
  ["video_hevc_main10_mp4", "hevc", 10], ["video_hevc_main10_ts", "hevc", 10],
  ["video_mpeg2_es", "mpeg2", 8], ["video_mpeg2_ts", "mpeg2", 8],
];
const SCRUB_CASES = [
  ["video_h264_mp4", /^avc1\./u, "Mp4", "1.2.840.10008.1.2.4.102",
    "1175dac2b126b5baab02121eaa3ff67827e76dea5c007b3e1ac045c8272d1887"],
  ["video_h264_ts", /^avc1\./u, "MpegTs", "1.2.840.10008.1.2.4.102.1",
    "255eaf9935cbae9f91e744be37255db70b262a485a970fec681a1d76ebbb8f2f"],
  ["video_hevc_main_mp4", /^(?:hvc1|hev1)\./u, "Mp4", "1.2.840.10008.1.2.4.107",
    "be78a770b09659ceb66ba58621d0c5feda0e63f55deddf76a14d292dcdb25233"],
  ["video_hevc_main_ts", /^(?:hvc1|hev1)\./u, "MpegTs", "1.2.840.10008.1.2.4.107",
    "8e1e2546babf8c9ed160900ffa9f22891829ff66f3aab52ce47e1630f1229c28"],
];
const DEADLINE = 60_000;

/** The documented sixteen-bit marker, with a separate opaque neutral witness. */
export function identity(witness) {
  assert.equal(witness.blocks.length, 8);
  assert.equal(witness.opaque, true, "a transparent bitmap is not frame0");
  assert.ok(witness.neutral > 64 && witness.neutral < 192, "neutral source patch was not painted");
  let code = 0;
  for (const value of witness.blocks) {
    assert.ok(Number.isFinite(value));
    const pair = [0, 85, 170, 255].reduce((best, level, at, levels) =>
      Math.abs(value - level) < Math.abs(value - levels[best]) ? at : best, 0);
    code = code * 4 + pair;
  }
  return code;
}

export function shuffled(count) {
  const values = Array.from({ length: count }, (_, index) => index);
  let state = 0x241c0de;
  for (let at = count - 1; at > 0; at -= 1) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    const other = state % (at + 1);
    [values[at], values[other]] = [values[other], values[at]];
  }
  return values;
}

function digest(bytes) { return createHash("sha256").update(bytes).digest("hex"); }

// Installed inside the actual worker before its original entry module.
// Deliberately preserves the native fetch receiver. A copy hold delays the
// same real copyTo promise, never supplies substitute planes or decoder data.
const WORKER_TAP = String.raw`
(() => {
  const emit = value => self.postMessage({ __f241: true, ...value });
  const nativeFetch = self.fetch;
  self.fetch = function(input, init) {
    const headers = new Headers(init?.headers);
    emit({ kind: "http", path: String(input), file: headers.get("X-Ocelli-File"),
      slot: headers.get("X-Ocelli-Video-Slot"), issue: headers.get("X-Ocelli-Video-Issue"),
      sample: headers.get("X-Ocelli-Frame"), epoch: headers.get("X-Ocelli-Video-Epoch"),
      bodyBytes: init?.body?.byteLength ?? null });
    return Reflect.apply(nativeFetch, this, arguments);
  };
  let arm = null, requested = null, held = null;
  self.addEventListener("message", event => {
    if (event.data?.type === "folderShow" && requested &&
        event.data.want.slot === requested.slot && event.data.want.sample === requested.sample) {
      arm = event.data.want; requested = null;
    }
    if (!event.data?.__f241Control) return;
    event.stopImmediatePropagation();
    if (event.data.kind === "arm-copy") { requested = event.data.want; emit({ kind: "copy-armed" }); }
    if (event.data.kind === "release-copy") {
      const release = held; held = null;
      if (release) release();
      emit({ kind: "copy-released", hadHold: release !== null });
    }
  });
  const nativeCopy = VideoFrame.prototype.copyTo, nativeClose = VideoFrame.prototype.close;
  const copied = new WeakSet();
  VideoFrame.prototype.copyTo = function() {
    copied.add(this);
    const result = Reflect.apply(nativeCopy, this, arguments);
    if (!arm) return result;
    const want = arm; arm = null;
    return Promise.resolve(result).then(layout => new Promise(resolve => {
      held = () => resolve(layout);
      emit({ kind: "copy-held", want, format: this.format, width: this.codedWidth, height: this.codedHeight });
    }));
  };
  VideoFrame.prototype.close = function() {
    const result = Reflect.apply(nativeClose, this, arguments);
    if (copied.has(this)) {
      copied.delete(this);
      emit({ kind: "frame-closed", format: this.format, width: this.codedWidth, height: this.codedHeight });
    }
    return result;
  };
})();
`;

async function instrument(page, expectedWorkerSha) {
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.route("**/lib/ocelli-core/video.worker.js", async route => {
    const response = await route.fetch();
    assert.equal(response.status(), 200, "the matched real worker must be served");
    const bytes = await response.text();
    if (expectedWorkerSha) assert.equal(digest(bytes), expectedWorkerSha, "the instrumented worker did not come from the sealed build");
    await route.fulfill({ response, body: WORKER_TAP + "\n" + bytes });
  });
  await page.addInitScript(observeScrub => {
    const seen = window.__f241 = { http: [], workers: [], forbidden: [] };
    function forbidden(value) {
      if (typeof window.VideoFrame !== "undefined" && value instanceof window.VideoFrame) return true;
      if (typeof window.ImageBitmap !== "undefined" && value instanceof window.ImageBitmap) return true;
      if (!value || typeof value !== "object" || value instanceof ArrayBuffer || ArrayBuffer.isView(value)) return false;
      return Object.values(value).some(forbidden);
    }
    const nativeFetch = window.fetch;
    window.fetch = function(input, init) {
      const headers = new Headers(init?.headers);
      const record = { path: String(input), file: headers.get("X-Ocelli-File"),
        sample: headers.get("X-Ocelli-Frame"), slot: headers.get("X-Ocelli-Video-Slot"),
        issue: headers.get("X-Ocelli-Video-Issue"), epoch: headers.get("X-Ocelli-Video-Epoch"),
        shape: headers.get("X-Ocelli-Shape") };
      seen.http.push(record);
      const pending = Reflect.apply(nativeFetch, this, arguments);
      if (observeScrub && (record.path === "/video-want" || record.path === "/preview")) {
        record.method = init?.method || "GET";
        record.page = headers.get("X-Ocelli-Page");
        pending.then(async response => {
          record.status = response.status;
          if (!response.ok) return;
          if (record.path === "/video-want") record.acknowledgement = await response.clone().json();
          else if (record.sample === "59") {
            const body = await response.clone().arrayBuffer();
            const sha = await crypto.subtle.digest("SHA-256", body);
            record.preview = { frame: response.headers.get("X-Ocelli-Frame"),
              shape: ["width", "height", "channels"].map(name => Number(response.headers.get("X-Ocelli-" + name))),
              length: body.byteLength,
              sha256: Array.from(new Uint8Array(sha), value => value.toString(16).padStart(2, "0")).join("") };
          }
        }).catch(error => { record.observerError = String(error).slice(0, 240); });
      }
      return pending;
    };
    const NativeWorker = window.Worker;
    window.Worker = class extends NativeWorker {
      constructor(...args) {
        super(...args);
        const record = { worker: this, url: String(args[0]), commands: [], replies: [], tap: [], terminated: 0 };
        seen.workers.push(record);
        this.addEventListener("message", event => {
          if (forbidden(event.data)) seen.forbidden.push("message");
          if (event.data?.__f241) { record.tap.push(event.data); event.stopImmediatePropagation(); return; }
          const data = event.data;
          record.replies.push({ type: data?.type, id: data?.id, ok: data?.ok, code: data?.code,
            error: data?.error, want: data?.want, destination: data?.destination, epoch: data?.epoch });
        });
        const nativePost = this.postMessage;
        this.postMessage = function(message, transfer) {
          if (forbidden(message) || forbidden(transfer)) seen.forbidden.push("transfer");
          record.commands.push({ type: message?.type, id: message?.id, want: message?.want, destination: message?.destination });
          return Reflect.apply(nativePost, this, arguments);
        };
        const nativeTerminate = this.terminate;
        this.terminate = function() { record.terminated += 1; return Reflect.apply(nativeTerminate, this, arguments); };
      }
    };
  }, Boolean(expectedWorkerSha));
  return errors;
}

async function witness(page, cell = 0, captureRgb = false) {
  return await page.evaluate(async ({ cell, captureRgb }) => {
    const vp = viewports[cell], canvas = vp.dom.canvas, rect = canvas.getBoundingClientRect();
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
    let rgbSha256;
    if (captureRgb) {
      const rgb = new Uint8Array(bytes.length / 4 * 3);
      for (let source = 0, target = 0; source < bytes.length; source += 4, target += 3) {
        rgb[target] = bytes[source];
        rgb[target + 1] = bytes[source + 1];
        rgb[target + 2] = bytes[source + 2];
      }
      const sha = await crypto.subtle.digest("SHA-256", rgb);
      rgbSha256 = Array.from(new Uint8Array(sha), value => value.toString(16).padStart(2, "0")).join("");
    }
    return { blocks, neutral: mean(24, 48, 40, 56), opaque, ...(captureRgb ? { rgbSha256 } : {}),
      width: canvas.width, height: canvas.height, visible: !vp.dom.stage.hidden && !vp.dom.cell.hidden && rect.width > 0 && rect.height > 0,
      frame: vp.paintedImage?.frame ?? null, wanted: vp.viewIndex, file: vp.paintedFile?.name ?? null,
      counter: document.getElementById("counter").textContent,
      point: Array.from(bytes.slice((24 * canvas.width + 56) * 4, (24 * canvas.width + 56) * 4 + 4)) };
  }, { cell, captureRgb });
}

async function state(page, cell = 0) {
  return await page.evaluate(cell => {
    const vp = viewports[cell], image = currentImage(vp);
    return { painted: vp.paintedImage?.frame ?? null, notice: vp.videoNotice,
      samples: image?.video?.source?.samples ?? null, source: image?.video?.source ?? null,
      error: image?.video?.error?.message ?? null, series: seriesOf(vp)?.images.length ?? 0,
      workers: window.__f241.workers.map(row => ({ commands: row.commands, replies: row.replies, tap: row.tap, terminated: row.terminated })),
      http: window.__f241.http, forbidden: window.__f241.forbidden };
  }, cell);
}

async function waitFrame(page, frame, cell = 0, size = { width: 64, height: 64 }, captureRgb = false) {
  await page.waitForFunction(({ frame, cell }) => viewports[cell]?.paintedImage?.frame === frame,
    { frame, cell }, { timeout: DEADLINE });
  const actual = await witness(page, cell, captureRgb);
  assert.equal(actual.visible, true, "physical primary canvas is not visible");
  assert.equal(actual.width, size.width); assert.equal(actual.height, size.height);
  assert.equal(identity(actual), frame, "actual pixels disagree with selected sample");
  return actual;
}

async function show(page, frame, cell = 0, size = { width: 64, height: 64 }) {
  const accepted = await page.evaluate(async ({ frame, cell }) => await showIndex(viewports[cell], frame), { frame, cell });
  assert.equal(accepted, true, "the actual page did not acknowledge publication");
  return await waitFrame(page, frame, cell, size);
}

async function newCase(browser, url, folder, expectedWorkerSha) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
  page.setDefaultTimeout(DEADLINE);
  const errors = await instrument(page, expectedWorkerSha);
  await page.goto(url);
  await page.locator("#folder").setInputFiles(folder);
  await page.waitForFunction(() => seriesList.length > 0 && (activeViewport().paintedImage || activeViewport().videoNotice), null, { timeout: DEADLINE });
  return { page, errors };
}

function checkNoPixelMessages(observed) {
  assert.deepEqual(observed.forbidden, [], "a decoded frame or bitmap crossed to the page");
  for (const worker of observed.workers) for (const notice of worker.tap.filter(item => item.kind === "frame-closed")) {
    assert.deepEqual([notice.format, notice.width, notice.height], [null, 0, 0], "copied frame was not actually closed");
  }
}

async function codecCase(browser, url, folder, name, codec, depth) {
  const { page, errors } = await newCase(browser, url, folder);
  try {
    const initial = await state(page);
    if (initial.painted === null) {
      assert.ok(initial.notice, "an unavailable stream needs a named sentence");
      assert.notEqual(codec, "mpeg2", "an MPEG-2 corpus row plays natively and must paint");
      assert.equal(codec, "hevc", "H.264 is required on the selected Chrome host");
      const refusals = initial.workers.flatMap(worker => worker.replies).filter(reply => reply.ok === false);
      const refusalFacts = {
        name, notice: initial.notice, errors,
        replies: initial.workers.flatMap(worker => worker.replies),
        nativeError: initial.error,
      };
      // The video refusal protocol pins Format to 7 and Unsupported to 8.
      assert.ok(refusals.some(reply => [7, 8].includes(reply.code)),
        `refusal is not codec support or pixel format: ${JSON.stringify(refusalFacts)}`);
      assert.match(initial.notice, /support|format|decode/i);
      checkNoPixelMessages(initial); assert.deepEqual(errors, []);
      return { name, depth, disposition: "named-refusal", framesChecked: 0, notice: initial.notice };
    }
    // The MPEG-2 corpus rows play natively: 60 frames of 720 by 576, the
    // identity marker in the top-left 64 by 64 block the local process
    // serves, the stream's display extension naming matrix 5.
    const size = codec === "mpeg2" ? { width: 720, height: 576 } : { width: 64, height: 64 };
    assert.equal(initial.samples, 60); assert.equal(initial.series, 60);
    assert.equal(initial.source.diagnostics.declaredFrames, 60);
    assert.deepEqual(initial.source.visibleSize, size);
    assert.equal(initial.source.bitsStored, depth);
    const order = shuffled(60);
    for (const frame of order) {
      const current = await show(page, frame, 0, size);
      assert.equal(current.counter, `${frame + 1} / 60`);
    }
    await page.evaluate(() => openHeaders());
    const facts = await page.locator("#video-source-facts").textContent();
    assert.match(facts, /60 samples/); assert.match(facts, /DICOM declarations: 60 frames/);
    assert.match(facts, codec === "mpeg2" ? /applied BT\.601 matrix/ : /applied BT\.709 matrix/);
    assert.match(facts, /limited range/);
    await page.evaluate(() => { modal.hidden = true; });
    const final = await state(page); checkNoPixelMessages(final); assert.deepEqual(errors, []);
    return { name, depth, disposition: "all-samples-painted", framesChecked: order.length, order };
  } finally { await page.close(); }
}

// The corpus MONOCHROME2 MPEG-2 clip plays through the native luma route:
// the page marks the row monochrome and not colour, adopts the local
// process's one-channel reply, and paints the Y plane through the
// monochrome chain, so the painted cell is the reply's own windowing of
// the stored samples. At the identity window, LINEAR with center 128 and
// width 256, which PS3.3 C.11.2.1.2.1 maps to the stored value itself,
// the reply's bytes must hash to the corpus gold's stored Y plane, and
// the header sheet must name the chroma the stream carried and the page
// never drew.
async function monochrome2Case(browser, url, folder, goldFrames) {
  const { page, errors } = await newCase(browser, url, folder);
  const identityWindow = { center: 128, width: 256, fn: "LINEAR" };
  try {
    const size = { width: 720, height: 576 };
    const shown = [];
    for (const frame of [0, 7, 31]) {
      if (frame !== 0) {
        const accepted = await page.evaluate(async frame => await showIndex(viewports[0], frame), frame);
        assert.equal(accepted, true, "the actual page did not acknowledge publication");
        await page.waitForFunction(frame => viewports[0]?.paintedImage?.frame === frame, frame, { timeout: DEADLINE });
      }
      const row = await page.evaluate(async wanted => {
        const vp = viewports[0], image = currentImage(vp);
        const canvas = vp.dom.canvas;
        const pixels = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data;
        const luma = new Uint8Array(pixels.length / 4);
        let grey = true;
        for (let at = 0; at < luma.length; at += 1) {
          luma[at] = pixels[at * 4];
          if (pixels[at * 4] !== pixels[at * 4 + 1] || pixels[at * 4] !== pixels[at * 4 + 2] ||
              pixels[at * 4 + 3] !== 255) grey = false;
        }
        const hex = async bytes => Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)))
          .map(value => value.toString(16).padStart(2, "0")).join("");
        const reply = await requestGrey(image, { view: vp });
        let canvasIsReply = reply.channels === 1 && reply.bytes.length === luma.length;
        if (canvasIsReply) for (let at = 0; at < luma.length; at += 1) if (luma[at] !== reply.bytes[at]) { canvasIsReply = false; break; }
        const identity = await requestGrey(image, { view: vp, window: wanted });
        return { frame: vp.paintedImage?.frame, monochrome: image.info.monochrome === true && image.info.colour === false,
          photometric: image.video?.source?.photometric ?? null, canvas: [canvas.width, canvas.height], grey,
          canvasIsReply, replyChannels: reply.channels, replyFn: reply.fn,
          identityChannels: identity.channels, identityFn: identity.fn, identityCenter: identity.center,
          identityWidthText: identity.widthText, identitySha: await hex(identity.bytes) };
      }, identityWindow);
      assert.equal(row.frame, frame);
      assert.equal(row.monochrome, true, "the row is not the page's monochrome video row");
      assert.equal(row.photometric, "MONOCHROME2");
      assert.deepEqual(row.canvas, [size.width, size.height]);
      assert.equal(row.grey, true, "a one-channel reply did not paint grey");
      assert.equal(row.replyChannels, 1, "the adopted reply is not one channel");
      assert.equal(row.canvasIsReply, true, "the painted cell is not the adopted reply");
      assert.equal(row.identityChannels, 1);
      assert.equal(row.identityFn, "LINEAR"); assert.equal(row.identityCenter, "128");
      assert.equal(row.identityWidthText, "256");
      assert.equal(row.identitySha, goldFrames[frame].y,
        `frame ${frame}'s identity-window reply is not the corpus gold's stored Y plane`);
      shown.push(frame);
    }
    await page.evaluate(() => openHeaders());
    const facts = await page.locator("#video-source-facts").textContent();
    assert.match(facts, /60 samples/);
    assert.match(facts, /MONOCHROME2: the Y plane is drawn through the monochrome chain, and the stream's chroma was decoded and not drawn/);
    checkNoPixelMessages(await state(page)); assert.deepEqual(errors, []);
    return { name: "video_mpeg2_es_mono2", disposition: "monochrome2-painted", framesChecked: shown.length, shown, facts };
  } finally { await page.close(); }
}

async function declarationsCase(browser, url, folder) {
  const { page, errors } = await newCase(browser, url, folder);
  try {
    const observed = await state(page);
    assert.equal(observed.samples, 60); assert.equal(observed.series, 60);
    assert.equal(observed.source.diagnostics.declaredFrames, 1);
    assert.equal(observed.source.diagnostics.frameCountDisagrees, true);
    // Derived PTS policy only. No elapsed time or playback rate is acquired.
    const timing = await page.evaluate(() => {
      const vp = activeViewport(), series = seriesOf(vp);
      return { declared: currentImage(vp).video.declared.frames,
        interval: stepInterval(series.images[0], series.images[1]),
        line: cineText(series.images[0], series.images[1]) };
    });
    assert.equal(timing.declared, 1); assert.equal(timing.interval, 40);
    assert.match(timing.line, /Video stream interval 40 ms/);
    const order = shuffled(60);
    for (const frame of order) await show(page, frame);
    await page.evaluate(() => openHeaders());
    const facts = await page.locator("#video-source-facts").textContent();
    assert.match(facts, /Video stream: 60 samples/);
    assert.match(facts, /DICOM declarations: 1 frames/);
    assert.match(facts, /applied BT\.601 matrix from PS3\.3 default \(no stream colour description\)/);
    assert.match(facts, /limited range from PS3\.3 default/);
    checkNoPixelMessages(await state(page)); assert.deepEqual(errors, []);
    return { declaredFrames: 1, declaredRate: 7, sourceSamples: 60, derivedIntervalMs: timing.interval,
      framesChecked: order.length, facts };
  } finally { await page.close(); }
}

async function negativeCase(browser, url, folder, matrix) {
  const { page, errors } = await newCase(browser, url, folder);
  try {
    const observed = await state(page);
    assert.equal(observed.painted, null);
    assert.match(observed.notice, new RegExp(`matrix_coefficients ${matrix} is unsupported`));
    assert.equal(observed.samples, null);
    assert.equal(observed.workers.length, 0, "unsupported native colour must not create a decoder");
    assert.deepEqual(errors, []);
    return { matrix, disposition: "named-refusal", notice: observed.notice };
  } finally { await page.close(); }
}

async function colourConsumers(browser, url, folder) {
  const { page, errors } = await newCase(browser, url, folder);
  try {
    await show(page, 1);
    const raw = await page.evaluate(async () => {
      const vp = activeViewport(), image = displayedImage(vp);
      const result = await askMeasure("probe", [{ x: 56, y: 24 }], image, { owner: vp, current: () => displayedImage(vp) === image });
      return result;
    });
    assert.equal(raw.error, ""); assert.equal(raw.result.padding, false);
    assert.equal(raw.result.rgb.length, 3); assert.ok(raw.result.rgb.every(Number.isFinite));
    const roi = await page.evaluate(async () => {
      const vp = activeViewport(), image = displayedImage(vp);
      return await askMeasure("rect", [{ x: 56, y: 24 }, { x: 57, y: 25 }], image,
        { owner: vp, current: () => displayedImage(vp) === image });
    });
    assert.equal(roi.error, ""); assert.equal(roi.result.stats.count, 1);
    const measured = (await state(page)).http.findLast(row => row.path === "/measure");
    assert.equal(measured.shape, "rectangle", "the page tool name did not reach its native token");
    assert.equal(measured.sample, "1");
    for (const [at, name] of ["r", "g", "b"].entries()) {
      // Native point components are f32. A one-sample f64 accumulator
      // contains exactly that f32, despite JSON's shortest-number spelling.
      assert.equal(Math.fround(roi.result.stats.channels[name].mean), Math.fround(raw.result.rgb[at]));
      assert.equal(roi.result.stats.channels[name].sd, 0);
    }
    await page.evaluate(() => {
      const vp = activeViewport(); requestValue(vp, { x: 56, y: 24 }, 56, 24);
    });
    await page.waitForFunction(() => valueState.shown !== "" && !valueState.busy);
    assert.match(await page.locator("#cross-read").textContent(), /R .* G .* B /);
    const accepted = await page.evaluate(async () => await chooseWindow(activeViewport(), { override: { center: 128, width: 128, fn: "LINEAR" } }));
    assert.equal(accepted, true);
    const afterWindow = await witness(page);
    // PS3.3 C.11.2.1.2 LINEAR, applied to each already converted channel.
    // This consumer control checks display ownership, not conversion accuracy.
    const map = value => value <= 64 ? 0 : value > 191 ? 255 : Math.round(((value - 127.5) / 127 + 0.5) * 255);
    assert.deepEqual(afterWindow.point, [...raw.result.rgb.map(map), 255]);
    const rawAfter = await page.evaluate(async () => {
      const vp = activeViewport(), image = displayedImage(vp);
      return await askMeasure("probe", [{ x: 56, y: 24 }], image, { owner: vp, current: () => displayedImage(vp) === image });
    });
    assert.deepEqual(rawAfter, raw, "windowing changed the underlying converted values");
    await page.evaluate(async () => { const vp = activeViewport(); vp.invert = !vp.invert; await showIndex(vp, vp.viewIndex); });
    const inverted = await witness(page);
    assert.deepEqual(inverted.point, afterWindow.point.map((value, at) => at === 3 ? 255 : 255 - value));
    checkNoPixelMessages(await state(page)); assert.deepEqual(errors, []);
    return { pointRgb: raw.result.rgb, singleSampleRoi: true, windowBytes: afterWindow.point, invertedBytes: inverted.point };
  } finally { await page.close(); }
}

async function twoCellsAndLateCopy(browser, url, folder) {
  const { page, errors } = await newCase(browser, url, folder);
  try {
    await waitFrame(page, 0);
    await page.evaluate(() => { setLayout(2, 1); loadSeries(viewports[1], viewports[0].seriesKey); });
    await waitFrame(page, 0, 1);
    await show(page, 3, 0); await show(page, 17, 1);
    assert.equal(identity(await witness(page, 0)), 3);
    assert.equal(identity(await witness(page, 1)), 17);
    const observed = await state(page);
    const liveSlots = new Set(observed.workers.flatMap(worker => worker.commands).filter(row => row.want).map(row => row.want.slot));
    assert.ok(liveSlots.has(0) && liveSlots.has(1), "both cells need actual owned producer tuples");
    // Hold cell0's real copyTo for a sample not requested by initial prefetch.
    await page.evaluate(() => {
      const row = window.__f241.workers.findLast(row => !row.terminated && row.commands.some(command => command.want?.slot === 0));
      row.worker.postMessage({ __f241Control: true, kind: "arm-copy", want: { slot: 0, sample: 47 } });
    });
    await page.waitForFunction(() => window.__f241.workers.some(row => row.tap.some(item => item.kind === "copy-armed")));
    await page.evaluate(() => {
      window.__f241Old = showIndex(viewports[0], 47).then(value => ({ value }), error => ({ error: error.name }));
    });
    await page.waitForFunction(() => window.__f241.workers.some(row => row.tap.some(item => item.kind === "copy-held")), null, { timeout: DEADLINE });
    assert.equal(identity(await witness(page, 0)), 3, "a pending copy replaced the prior bitmap");
    assert.equal(identity(await witness(page, 1)), 17, "another cell's pending copy changed this cell");
    await page.evaluate(() => { window.__f241New = showIndex(viewports[0], 48); });
    // Establish the successor in the owned worker before releasing the old
    // copy. A new page intention alone is not an acknowledged retarget.
    await page.waitForFunction(() => window.__f241.workers.some(row => {
      if (!row.tap.some(item => item.kind === "copy-held")) return false;
      const command = row.commands.findLast(item => item.type === "folderRetarget" && item.want.slot === 0 && item.want.sample === 48);
      return command && row.replies.some(reply => reply.type === "folderRetargeted" && reply.id === command.id && reply.ok === true &&
        ["file", "page", "slot", "sample", "issue", "epoch"].every(key => reply.want[key] === command.want[key]));
    }), null, { timeout: DEADLINE });
    // Release the exact held real copy. Its old tuple must not upload or paint.
    const ownership = await page.evaluate(() => {
      const row = window.__f241.workers.find(row => row.tap.some(item => item.kind === "copy-held"));
      const old = row.tap.findLast(item => item.kind === "copy-held").want;
      const command = row.commands.findLast(item => item.type === "folderRetarget" && item.want.slot === 0 && item.want.sample === 48);
      const reply = row.replies.find(item => item.type === "folderRetargeted" && item.id === command.id);
      row.worker.postMessage({ __f241Control: true, kind: "release-copy" });
      return { old, successorRetarget: { command, reply } };
    });
    const oldTuple = ownership.old;
    await page.evaluate(async () => { await window.__f241Old; await window.__f241New; });
    await waitFrame(page, 48, 0); assert.equal(identity(await witness(page, 1)), 17);
    const final = await state(page);
    const uploads = final.workers.flatMap(worker => worker.tap).filter(item => item.kind === "http" && item.path === "/video-frame");
    assert.equal(uploads.some(item => item.file === oldTuple.file && Number(item.slot) === oldTuple.slot &&
      Number(item.sample) === oldTuple.sample && Number(item.issue) === oldTuple.issue && Number(item.epoch) === oldTuple.epoch), false,
    "the late old copy was uploaded under its retired tuple");
    checkNoPixelMessages(final); assert.deepEqual(errors, []);
    return { independentCells: [3, 17], lateCopyRetired: oldTuple, successorRetarget: ownership.successorRetarget, finalFrames: [48, 17] };
  } finally { await page.close(); }
}

async function cacheConsumers(browser, url, folder) {
  const { page, errors } = await newCase(browser, url, folder);
  const counts = async () => await page.evaluate(() => ({
    wants: window.__f241.http.filter(row => row.path === "/video-want" && row.sample === "47").length,
    previews: window.__f241.http.filter(row => row.path.startsWith("/preview") && row.sample === "47").length,
    shows: window.__f241.workers.flatMap(row => row.commands).filter(row => row.type === "folderShow" && row.want.sample === 47).length,
    uploads: window.__f241.workers.flatMap(row => row.tap).filter(row => row.path === "/video-frame" && row.sample === "47").length,
  }));
  try {
    await show(page, 47);
    const first = await counts();
    assert.ok(first.shows > 0 && first.uploads > 0, "an unseen sample never reached the real miss/upload path");
    await show(page, 48); await show(page, 47);
    const cached = await counts();
    assert.ok(cached.wants > first.wants, "a completed grey hit did not restore its native want");
    assert.equal(cached.previews, first.previews, "a completed grey hit fetched another raster");
    assert.equal(cached.shows, first.shows, "a native hit decoded the sample again");
    await page.evaluate(() => { dropFileGrey(currentImage(activeViewport()).file); });
    await show(page, 47);
    const raw = await counts();
    assert.ok(raw.previews > cached.previews, "removing only the grey did not request the real native preview");
    assert.equal(raw.shows, cached.shows, "a retained native RGB frame decoded again");
    assert.deepEqual(errors, []); checkNoPixelMessages(await state(page));
    return { first, cached, raw };
  } finally { await page.close(); }
}

async function heldExactPreview(browser, url, folder) {
  const { page, errors } = await newCase(browser, url, folder);
  let release = () => {}, notify = () => {};
  const reached = new Promise(resolve => { notify = resolve; });
  const gate = new Promise(resolve => { release = resolve; });
  let held = false;
  try {
    await show(page, 3);
    const file = await page.evaluate(() => filePosts.get(currentImage(activeViewport()).file));
    await page.route("**/preview**", async route => {
      const request = route.request(), headers = request.headers();
      if (held || request.method() !== "POST" || new URL(request.url()).pathname !== "/preview" ||
          headers["x-ocelli-file"] !== file || headers["x-ocelli-frame"] !== "47") { await route.continue(); return; }
      held = true;
      const response = await route.fetch();
      assert.equal(response.status(), 200, "the held request did not produce its own native raster");
      notify({ file, frame: 47, status: response.status() });
      await gate;
      try { await route.fulfill({ response }); }
      catch (error) {
        // showIndex aborts this exact retired request. It can no longer
        // receive a body, which is the expected transport disposition.
        if (!/closed|cancel|abort|disposed|not found|not intercept/i.test(String(error))) throw error;
      }
    });
    await page.evaluate(() => { window.__f241HeldPreview = showIndex(activeViewport(), 47); });
    let timer;
    const request = await Promise.race([reached, new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error("the exact file/frame47 preview was never held")), DEADLINE);
    })]).finally(() => clearTimeout(timer));
    assert.equal(identity(await witness(page)), 3);
    assert.equal((await witness(page)).counter, "4 / 60", "pending navigation moved the physical label");
    await page.evaluate(() => { window.__f241Successor = showIndex(activeViewport(), 48); });
    await waitFrame(page, 48);
    release();
    await page.evaluate(async () => { await window.__f241HeldPreview; await window.__f241Successor; });
    await waitFrame(page, 48);
    checkNoPixelMessages(await state(page)); assert.deepEqual(errors, []);
    return { request, successor: 48, lateOldBodyNotAdopted: true };
  } finally { release(); await page.close(); }
}

async function releaseLifetimes(browser, url, folder) {
  const { page, errors } = await newCase(browser, url, folder);
  try {
    await waitFrame(page, 0);
    await page.evaluate(() => { setLayout(2, 1); loadSeries(viewports[1], viewports[0].seriesKey); });
    await waitFrame(page, 0, 1); await show(page, 19, 1);
    const before = await state(page);
    const issueBefore = Math.max(...before.workers.flatMap(worker => worker.commands).filter(row => row.want?.slot === 1).map(row => row.want.issue));
    await page.evaluate(() => setLayout(1, 1));
    await page.waitForFunction(() => window.__f241.http.some(row => row.path === "/video-release" && row.slot === "1"));
    await page.evaluate(() => { setLayout(2, 1); loadSeries(viewports[1], viewports[0].seriesKey); });
    await show(page, 19, 1);
    const after = await state(page);
    const issueAfter = Math.max(...after.workers.flatMap(worker => worker.commands).filter(row => row.want?.slot === 1).map(row => row.want.issue));
    assert.ok(issueAfter > issueBefore, "hidden/recreated cell reused an old issue");
    await page.evaluate(() => {
      const key = viewports[0].seriesKey;
      resetViewports(); loadSeries(viewports[0], key);
    });
    await page.waitForFunction(() => viewports[0].paintedImage !== null);
    await page.evaluate(() => {
      Object.defineProperty(document, "visibilityState", { configurable: true, value: "hidden" });
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await page.waitForFunction(() => window.__f241.workers.every(row => row.terminated > 0));
    const hidden = await state(page);
    assert.ok(hidden.http.some(row => row.path === "/video-release"));
    checkNoPixelMessages(hidden);
    await page.evaluate(() => {
      delete document.visibilityState;
      window.dispatchEvent(new Event("pagehide"));
    });
    const closed = await page.evaluate(() => ({ closed: folderVideoClosed, owners: viewports.map(vp => vp.videoBodies.size) }));
    assert.equal(closed.closed, true); assert.ok(closed.owners.every(count => count === 0));
    assert.deepEqual(errors, []);
    return { issueBefore, issueAfter, hiddenWorkersTerminated: true, resetAndPagehide: true,
      visibilityTrigger: "synthetic visibilitychange through actual document listener" };
  } finally { await page.close(); }
}

/** Attempt every owned cleanup and keep an earlier failure authoritative. */
export async function finishVideoRun(actions, result, writeReport, primary = null) {
  const outcomes = await Promise.allSettled(actions.map(([, action]) => Promise.resolve().then(action)));
  const failures = [];
  result.cleanup = outcomes.map((outcome, at) => {
    const resource = actions[at][0];
    if (outcome.status === "fulfilled") return { resource, status: "fulfilled" };
    const message = `${resource}: ${String(outcome.reason)}`;
    failures.push(new Error(message));
    return { resource, status: "rejected", message };
  });
  if (failures.length) result.controlsPassed = false;
  if (writeReport) {
    try { await writeReport(); }
    catch (error) {
      failures.push(new Error(`report: ${String(error)}`)); result.controlsPassed = false;
    }
  }
  if (failures.length && primary === null) throw new AggregateError(failures, "owned Folder browser cleanup failed");
}

export async function runVideoControls({ url, binary, corpus, negative, output }) {
  assert.ok(url || binary, "set OCELLI_VIEWER_URL or OCELLI_VIEWER_BINARY to a matched build");
  assert.ok(corpus, "set OCELLI_VIDEO_CORPUS to the synthetic eight-case corpus root");
  assert.ok(negative, "set OCELLI_VIDEO_NEGATIVE_FIXTURES to the small matrix refusal fixture directory");
  const scratch = await mkdtemp(join(tmpdir(), "ocelli-f241-browser-"));
  const inputs = [];
  let server, browser, primary = null;
  const result = { scope: "functional real Folder browser controls, no performance acquisition", cases: [], controls: {} };
  try {
    for (const [name] of CASES) {
      const source = join(corpus, "synthetic", name + ".dcm"), bytes = await readFile(source);
      const folder = join(scratch, name); await mkdir(folder); await copyFile(source, join(folder, name + ".dcm"));
      inputs.push({ name, folder, sha256: digest(bytes) });
    }
    for (const matrix of [9, 65535]) {
      const name = `video_matrix_${matrix}`, source = join(negative, name + ".dcm"), bytes = await readFile(source);
      const folder = join(scratch, name); await mkdir(folder); await copyFile(source, join(folder, name + ".dcm"));
      inputs.push({ name, folder, sha256: digest(bytes) });
    }
    const declaredSource = join(negative, "video_declared_1.dcm"), declaredBytes = await readFile(declaredSource);
    const declaredFolder = join(scratch, "video_declared_1"); await mkdir(declaredFolder);
    await copyFile(declaredSource, join(declaredFolder, "video_declared_1.dcm"));
    inputs.push({ name: "video_declared_1", folder: declaredFolder, sha256: digest(declaredBytes) });
    const monoName = "video_mpeg2_es_mono2", monoSource = join(corpus, "synthetic", monoName + ".dcm");
    const monoBytes = await readFile(monoSource);
    const monoGold = JSON.parse(await readFile(join(corpus, "video_streams", monoName + ".gold.json"), "utf8"));
    assert.equal(digest(monoBytes), monoGold.part10_sha256, "the mono gold does not describe this clip");
    const monoFolder = join(scratch, monoName); await mkdir(monoFolder);
    await copyFile(monoSource, join(monoFolder, monoName + ".dcm"));
    inputs.push({ name: monoName, folder: monoFolder, sha256: digest(monoBytes) });
    if (!url) { server = await startViewer(binary); url = server.url; }
    const { chromium } = await loadPlaywright();
    browser = await chromium.launch({ channel: "chrome", headless: true });
    result.browserVersion = browser.version();
    result.harnessSha256 = digest(await readFile(fileURLToPath(import.meta.url)));
    result.inputHashes = inputs.map(({ name, sha256 }) => ({ name, sha256 }));
    for (const [name, codec, depth] of CASES) {
      const row = await codecCase(browser, url, inputs.find(input => input.name === name).folder, name, codec, depth);
      result.cases.push(row); console.log(`${name}: ${row.disposition}, ${row.framesChecked}/60 physical identities`);
    }
    for (const matrix of [9, 65535]) result.cases.push(await negativeCase(browser, url, inputs.find(input => input.name === `video_matrix_${matrix}`).folder, matrix));
    result.cases.push(await monochrome2Case(browser, url, inputs.find(input => input.name === "video_mpeg2_es_mono2").folder, monoGold.decoded_frames));
    console.log("video_mpeg2_es_mono2: monochrome2-painted, one-channel replies at frames 0, 7 and 31");
    const folder = inputs.find(input => input.name === "video_h264_mp4").folder;
    result.controls.declarations = await declarationsCase(browser, url, declaredFolder);
    result.controls.colour = await colourConsumers(browser, url, folder);
    result.controls.cacheConsumers = await cacheConsumers(browser, url, folder);
    result.controls.heldExactPreview = await heldExactPreview(browser, url, folder);
    result.controls.twoCellsAndLateCopy = await twoCellsAndLateCopy(browser, url, folder);
    result.controls.releaseLifetimes = await releaseLifetimes(browser, url, folder);
    result.controlsPassed = true;
    result.frameCoverageComplete = CASES.filter(([, codec]) => codec !== "mpeg2")
      .every(([name]) => result.cases.find(row => row.name === name)?.framesChecked === 60);
    result.fullFeatureAcceptance = false;
    return result;
  } catch (error) {
    primary = error; result.controlsPassed = false; result.failure = String(error?.stack ?? error); throw error;
  } finally {
    await finishVideoRun([
      ["browser", async () => { if (browser) await browser.close(); }],
      ["viewer", async () => { if (server) await stopViewer(server.child); }],
      ["scratch", async () => { await rm(scratch, { recursive: true, force: true }); }],
    ], result, output ? async () => { await writeFile(output, JSON.stringify(result, null, 2) + "\n"); } : null, primary);
  }
}

export async function verifyVideoScrubberInputs(corpus, manifestPath) {
  const manifest = (await readFile(manifestPath, "utf8")).trimEnd().split("\n").map(line => line.split("\t"));
  return Promise.all(SCRUB_CASES.map(async ([name, , , syntax, approvedSha]) => {
    const relative = `synthetic/${name}.dcm`;
    const rows = manifest.filter(row => row[0] === relative);
    assert.equal(rows.length, 1, `expected one approved synthetic manifest row for ${name}`);
    const [, , transferSyntax, kind, provenance, license, , sha256] = rows[0];
    assert.equal(transferSyntax, syntax);
    assert(kind.startsWith("synthetic, colour, video, ") && kind.endsWith("-8bit"));
    assert.equal(provenance, "Ocelli synthetic, scripts/corpus_synth.py");
    assert.equal(license, "MIT OR Apache-2.0");
    assert.equal(sha256, approvedSha, `approved manifest digest drifted for ${name}`);
    const bytes = await readFile(join(corpus, relative));
    assert.equal(digest(bytes), sha256, `approved fixture bytes drifted for ${name}`);
    return { name, transferSyntax, license, sha256, bytes };
  }));
}

export function verifyVideoScrubber(row) {
  const definition = SCRUB_CASES.find(([name]) => row.name === name);
  assert(definition, "unexpected video fixture outside the supplemental 8-bit set");
  const [, codec, container, syntax] = definition;
  assert.match(row.sha256, /^[0-9a-f]{64}$/u);
  assert.equal(row.transferSyntax, syntax);
  const { source, control, seed, selected, transport } = row;
  assert.deepEqual([source.container, source.bitsStored, source.samples, source.visibleSize],
    [container, 8, 60, { width: 64, height: 64 }]);
  assert.match(source.codec, codec);
  assert.deepEqual(control, { selector: "#scrub", visible: true, enabled: true });
  assert.deepEqual([row.min, row.max, row.previousValue, row.value, row.key, row.focused],
    ["0", "59", "0", "59", "End", true]);
  for (const [physical, frame] of [[seed, 0], [selected, 59]]) {
    assert.deepEqual([physical.frame, physical.wanted, physical.file, physical.visible, physical.width, physical.height, physical.counter],
      [frame, frame, row.name + ".dcm", true, 64, 64, `${frame + 1} / 60`]);
    assert.equal(identity(physical), frame);
  }
  const { http, raster, worker } = transport;
  const { acknowledgement: want } = http;
  assert.deepEqual([http.method, http.path, http.status, http.file, http.page, http.sample],
    ["POST", "/video-want", 200, source.file, source.page, "59"]);
  assert.deepEqual([want.file, want.page, want.sample, want.slot, want.issue, want.epoch],
    [http.file, http.page, 59, Number(http.slot), Number(http.issue), Number(http.epoch)]);
  assert(typeof want.file === "string" && want.file.length > 0 && typeof want.page === "string" && want.page.length > 0);
  assert.equal(want.slot, 0);
  assert(Number.isSafeInteger(want.issue) && want.issue > 0 && Number.isSafeInteger(want.epoch) && want.epoch > 0);
  assert.deepEqual([raster.method, raster.path, raster.status, raster.file, raster.sample],
    ["POST", "/preview", 200, want.file, "59"]);
  assert.match(selected.rgbSha256, /^[0-9a-f]{64}$/u);
  assert.deepEqual(raster.preview, { frame: "59", shape: [64, 64, 3], length: 64 * 64 * 3, sha256: selected.rgbSha256 });
  if (source.producer === "native") {
    assert.equal(row.route, "native-platform");
    assert.equal(want.hit, true, "native producer must acknowledge materialized pixels");
    assert.equal(want.epoch, 1);
    assert.deepEqual(worker, { retargets: [], shows: [], uploads: [] }, "native publication unexpectedly borrowed worker evidence");
  } else {
    assert.equal(source.producer, "webcodecs");
    assert.equal(row.route, want.hit ? "webcodecs-resident" : "webcodecs-worker-upload");
    assert.deepEqual([typeof want.hit, worker.retargets.length], ["boolean", 1]);
    const { hit, ...expected } = want;
    const match = ({ command, replies }, type, result) => {
      assert.equal(command.type, type);
      assert(Number.isSafeInteger(command.id) && command.id > 0);
      assert.deepEqual(command.want, expected);
      assert.equal(replies.length, 1);
      const [reply] = replies;
      assert.deepEqual({ type: reply.type, ok: reply.ok, id: reply.id, code: reply.code, want: reply.want },
        { type: result, ok: true, id: command.id, code: 0, want: expected });
    };
    match(worker.retargets[0], "folderRetarget", "folderRetargeted");
    assert.deepEqual([worker.shows.length, worker.uploads.length], hit ? [0, 0] : [1, 1]);
    if (!hit) {
      match(worker.shows[0], "folderShow", "folderShown");
      const [upload] = worker.uploads;
      assert.deepEqual([upload.kind, upload.path, upload.file, upload.slot, upload.issue, upload.sample, upload.epoch],
        ["http", "/video-frame", want.file, String(want.slot), String(want.issue), "59", String(want.epoch)]);
    }
  }
}

async function scrubberCase(browser, url, folder, input, workerSha) {
  const { page, errors } = await newCase(browser, url, folder, workerSha);
  try {
    const initial = await state(page);
    const { name, sha256, transferSyntax } = input;
    if (initial.painted === null) {
      assert(name.startsWith("video_hevc_main_") && /support|format|decode/iu.test(initial.notice),
        "the standing AVC positive is required on this Chrome host");
      const replies = initial.workers.flatMap(worker => worker.replies).filter(reply => reply.ok === false);
      assert(replies.some(reply => [7, 8].includes(reply.code)), "missing named HEVC browser support or format refusal");
      checkNoPixelMessages(initial);
      assert.deepEqual(errors, []);
      return { name, sha256, transferSyntax, disposition: "named-host-refusal", notice: initial.notice, replies };
    }
    const seed = await waitFrame(page, 0);
    const scrub = page.locator("#scrub");
    const control = await observeImagesControl(page, url, page, "#scrub");
    const [min, max, previousValue] = await Promise.all([scrub.getAttribute("min"), scrub.getAttribute("max"), scrub.inputValue()]);
    await scrub.focus();
    const focused = await scrub.evaluate(node => node === document.activeElement);
    const floors = initial.workers.map(worker => ({ commands: worker.commands.length, replies: worker.replies.length, tap: worker.tap.length }));
    const key = "End";
    await scrub.press(key);
    const selected = await waitFrame(page, 59, 0, { width: 64, height: 64 }, true);
    const httpFloor = initial.http.length;
    const done = await page.waitForFunction(({ file, floor }) => {
      const rows = window.__f241.http.slice(floor).filter(row => row.file === file && row.sample === "59");
      return rows.some(row => row.observerError) ||
        (rows.some(row => row.acknowledgement) && rows.some(row => row.preview));
    }, { file: initial.source.file, floor: httpFloor });
    await done.dispose();
    const final = await state(page);
    checkNoPixelMessages(final);
    assert.deepEqual(errors, []);
    const scoped = final.http.slice(httpFloor).filter(row => row.file === initial.source.file && row.sample === "59");
    const wants = scoped.filter(row => row.path === "/video-want" && row.acknowledgement);
    const previews = scoped.filter(row => row.path === "/preview" && row.preview);
    assert.deepEqual([wants.length, previews.length], [1, 1],
      `Scrubber must have one addressed video want and one pixel response: ${JSON.stringify(
        scoped.map(({ path, status, observerError }) => ({ path, status, observerError })))}`);
    const [http] = wants, [raster] = previews;
    const owned = final.workers.map((worker, at) => ({
      commands: worker.commands.slice(floors[at]?.commands ?? 0).filter(command => command.want?.sample === 59),
      replies: worker.replies.slice(floors[at]?.replies ?? 0),
      tap: worker.tap.slice(floors[at]?.tap ?? 0),
    }));
    const matchCommands = (type, replyType) => owned.flatMap(worker => worker.commands
      .filter(command => command.type === type).map(command => ({ command,
        replies: worker.replies.filter(reply => reply.type === replyType && reply.id === command.id) })));
    const worker = { retargets: matchCommands("folderRetarget", "folderRetargeted"),
      shows: matchCommands("folderShow", "folderShown"), uploads: owned.flatMap(row => row.tap)
        .filter(event => event.path === "/video-frame" && event.sample === "59") };
    const route = initial.source.producer === "native" ? "native-platform" :
      http.acknowledgement.hit ? "webcodecs-resident" : "webcodecs-worker-upload";
    const row = { name, sha256, transferSyntax, disposition: "scrubber-painted", route, control, seed, selected, key, focused,
      min, max, previousValue, value: await scrub.inputValue(), source: initial.source, transport: { http, raster, worker } };
    verifyVideoScrubber(row);
    return row;
  } finally { await page.close(); }
}

export function verifyNativeVideoScrubber(row) {
  assert.equal(row.disposition, "scrubber-painted", "the equipped native scrubber must paint the expected frame");
  assert.equal(row.route, "native-platform", "the equipped native scrubber needs a native publication");
  assert.equal(row.source?.producer, "native");
  verifyVideoScrubber(row);
  assert.equal(row.sha256, SCRUB_CASES.find(([name]) => name === row.name)[4], "wrong approved native fixture digest");
}

function equippedTree() {
  const cwd = fileURLToPath(new URL("../../../../", import.meta.url));
  execFileSync("git", ["diff", "--quiet", "--"], { cwd });
  return execFileSync("git", ["write-tree"], { cwd, encoding: "utf8" }).trim();
}

export async function runVideoScrubber({ binary, corpus, manifest, assetManifest, output, nativeOnly = false }) {
  assert(binary && corpus && manifest && assetManifest && output, "the Scrubber needs bound product, corpus, assets and output");
  if (nativeOnly) {
    const capability = resolveNativeVideo(binary);
    assert.equal(capability.state, "available",
      `the equipped native Scrubber requires an available native video backend, the viewer reports ${capability.backend} on ${capability.host}`);
  }
  const tree = nativeOnly ? equippedTree() : undefined;
  const manifestSha256 = digest(await readFile(manifest));
  const assetManifestSha256 = digest(await readFile(assetManifest));
  const inputs = await verifyVideoScrubberInputs(corpus, manifest);
  const assets = JSON.parse(await readFile(assetManifest, "utf8"));
  const workerSha = assets["/lib/ocelli-core/video.worker.js"];
  assert.match(workerSha, /^[0-9a-f]{64}$/u);
  for (const asset of ["ocelli_wasm.js", "ocelli_wasm_bg.wasm"]) assert.match(assets[`/lib/ocelli-video/${asset}`], /^[0-9a-f]{64}$/u);
  const scratch = await mkdtemp(join(tmpdir(), "ocelli-f262-scrubber-"));
  const scope = nativeOnly ? "equipped native Folder Scrubber" : "supplemental Folder Scrubber through native-platform or Chrome WebCodecs";
  const result = { scope, tree, cases: [], inputHashes: [], manifestSha256, assetManifestSha256,
    binarySha256: digest(await readFile(binary)), workerSha };
  let server, browser, primary = null;
  try {
    server = await startViewer(binary);
    result.servedAssetsSha256 = await observeServedAssets(server.url, assets);
    const { chromium } = await loadPlaywright();
    browser = await chromium.launch({ channel: "chrome", headless: true });
    result.browserVersion = browser.version();
    for (const input of inputs) {
      const { name, sha256, transferSyntax, license, bytes } = input;
      result.inputHashes.push({ name, sha256, transferSyntax, license });
      const folder = join(scratch, name);
      await mkdir(folder);
      await writeFile(join(folder, name + ".dcm"), bytes);
      const row = await scrubberCase(browser, server.url, folder, input, workerSha);
      result.cases.push(row);
      if (nativeOnly) verifyNativeVideoScrubber(row);
      console.log([name, row.disposition, row.route].filter(Boolean).join(" · "));
    }
    assert.equal(await observeServedAssets(server.url, assets), result.servedAssetsSha256);
    assert.equal(digest(await readFile(binary)), result.binarySha256);
    assert.equal(digest(await readFile(manifest)), manifestSha256);
    assert.equal(digest(await readFile(assetManifest)), assetManifestSha256);
    if (nativeOnly) assert.equal(equippedTree(), tree, "staged tree changed during equipped native Scrubber");
    const verified = await verifyVideoScrubberInputs(corpus, manifest);
    assert.deepEqual(verified.map(({ sha256 }) => sha256), inputs.map(({ sha256 }) => sha256));
    result.controlsPassed = true;
  } catch (error) {
    primary = error;
    result.controlsPassed = false;
    result.failure = String(error?.stack ?? error);
    throw error;
  } finally {
    await finishVideoRun([
      ["browser", async () => { if (browser) await browser.close(); }],
      ["viewer", async () => { if (server) await stopViewer(server.child); }],
      ["scratch", async () => { await rm(scratch, { recursive: true, force: true }); }],
    ], result, () => writeFile(output, JSON.stringify(result, null, 2) + "\n", { flag: "wx" }), primary);
  }
}

async function selfTest() {
  for (const code of [0, 1, 255, 256, 299, 65535]) {
    const pairs = Array.from({ length: 8 }, (_, at) => (code >>> (2 * (7 - at))) & 3);
    assert.equal(identity({ blocks: pairs.map(pair => pair * 85), opaque: true, neutral: 130 }), code);
  }
  assert.throws(() => identity({ blocks: Array(8).fill(0), opaque: false, neutral: 130 }));
  assert.throws(() => identity({ blocks: Array(8).fill(0), opaque: true, neutral: 0 }));
  assert.deepEqual([...shuffled(60)].sort((a, b) => a - b), Array.from({ length: 60 }, (_, at) => at));
  assert.notDeepEqual(shuffled(60), Array.from({ length: 60 }, (_, at) => at));
  // A labelled CPU-only frame stand-in executes the actual tap source.
  // The held real-copy path must preserve its original PlaneLayout[] value.
  const layouts = [{ offset: 0, stride: 64 }], notices = [];
  let receive;
  class CpuFrame {
    format = "I420"; codedWidth = 64; codedHeight = 64;
    copyTo() { return Promise.resolve(layouts); }
    close() { this.format = null; this.codedWidth = 0; this.codedHeight = 0; }
  }
  const self = { fetch() {}, postMessage: value => notices.push(value),
    addEventListener: (_type, listener) => { receive = listener; } };
  runInNewContext(WORKER_TAP, { self, VideoFrame: CpuFrame, Headers, Promise });
  const send = data => receive({ data, stopImmediatePropagation() {} });
  send({ __f241Control: true, kind: "arm-copy", want: { slot: 0, sample: 47 } });
  send({ type: "folderShow", want: { slot: 0, sample: 47, issue: 9, epoch: 2 } });
  const frame = new CpuFrame(); let settled = false;
  const pending = frame.copyTo().then(value => { settled = true; return value; });
  await Promise.resolve(); await Promise.resolve();
  assert.equal(settled, false); assert.ok(notices.some(row => row.kind === "copy-held"));
  send({ __f241Control: true, kind: "release-copy" });
  assert.equal(await pending, layouts, "the hold lost the original native copy layout");
  frame.close();
  const closed = notices.find(row => row.kind === "frame-closed");
  assert.deepEqual([closed.format, closed.width, closed.height], [null, 0, 0]);
  const cleaned = [], prior = new Error("labelled primary failure"), failed = { controlsPassed: true };
  let reportSaw;
  await finishVideoRun([
    ["browser", async () => { cleaned.push("browser"); throw new Error("labelled close failure"); }],
    ["viewer", async () => { cleaned.push("viewer"); }],
    ["scratch", async () => { cleaned.push("scratch"); }],
  ], failed, async () => { cleaned.push("report"); reportSaw = failed.controlsPassed; }, prior);
  assert.equal(reportSaw, false, "the report retained a green result after cleanup failed");
  assert.deepEqual(cleaned.sort(), ["browser", "report", "scratch", "viewer"]);
  assert.equal(failed.cleanup.find(row => row.resource === "browser").status, "rejected");
  await assert.rejects(finishVideoRun([["browser", async () => { throw new Error("labelled close failure"); }]],
    { controlsPassed: true }, null), /owned Folder browser cleanup failed/);
  console.log("F-241 browser harness CPU controls passed, no browser was started");
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.includes("--self-test")) await selfTest();
  else if (process.argv[2] === "--scrubber-only" || process.argv[2] === "--native-scrubber") {
    assert.equal(process.argv.length, 3, "Scrubber commands accept no further options");
    await runVideoScrubber({
      binary: process.env.OCELLI_VIEWER_BINARY, corpus: process.env.OCELLI_VIDEO_CORPUS,
      manifest: process.env.OCELLI_VIDEO_MANIFEST, assetManifest: process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS,
      output: process.env.OCELLI_VIDEO_BROWSER_REPORT,
      nativeOnly: process.argv[2] === "--native-scrubber",
    });
  } else await runVideoControls({ url: process.env.OCELLI_VIEWER_URL, binary: process.env.OCELLI_VIEWER_BINARY,
    corpus: process.env.OCELLI_VIDEO_CORPUS, negative: process.env.OCELLI_VIDEO_NEGATIVE_FIXTURES,
    output: process.env.OCELLI_VIDEO_BROWSER_REPORT });
}
