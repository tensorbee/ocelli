// F-242 AC17 and AC18, through the built video worker and pinned viewport.
import { once } from "node:events";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join, resolve } from "node:path";
import { URL } from "node:url";

import { repoPath } from "./paths.mjs";
import { buildVideoComparisonPage, launchVideoSide, videoCornerstoneCineRun } from "./comparison_video.mjs";
import { foldVideoCine, presentedVideoIdentity } from "./video_playback_metrics.mjs";

const FRAMES = 300;
const CINE_MS = 10_000;
const HTML = '<!doctype html><meta charset="utf-8"><title>MPEG-2 worker benchmark</title>';
const TYPES = {
  ".html": "text/html", ".mjs": "text/javascript", ".js": "text/javascript",
  ".wasm": "application/wasm", ".ts": "video/mp2t",
};

async function serve(referenceDir, fixture) {
  const mounts = {
    "/lib/": repoPath("packages", "core", "dist"),
    "/video/": repoPath("crates", "ocelli-wasm", "pkg-video"),
    "/mpeg2/": repoPath("crates", "ocelli-wasm", "pkg-mpeg2"),
  };
  const files = new Map([
    ["/video-cornerstone.html", join(referenceDir, "video-cornerstone.html")],
    ["/video-cornerstone.js", join(referenceDir, "video-cornerstone.js")],
    ["/fixture.ts", fixture.stream],
  ]);
  const server = createServer(async (request, response) => {
    try {
      const path = new URL(request.url, "http://localhost").pathname;
      if (path === "/") {
        response.writeHead(200, { "content-type": "text/html" }).end(HTML);
        return;
      }
      const mount = Object.entries(mounts).find(([prefix]) => path.startsWith(prefix));
      const file = files.get(path) ?? (mount && join(mount[1], path.slice(mount[0].length)));
      const type = TYPES[extname(path)];
      if (!file || !type) { response.writeHead(404).end(); return; }
      const body = await readFile(file);
      response.writeHead(200, { "content-type": type, "content-length": body.length }).end(body);
    } catch {
      response.writeHead(404).end();
    }
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  return {
    url: `http://127.0.0.1:${server.address().port}`,
    close: () => new Promise((done, fail) => {
      server.close((error) => error ? fail(error) : done());
      server.closeAllConnections();
    }),
  };
}

function shuffledIdentityOrder() {
  const order = Array.from({ length: FRAMES }, (_, index) => index);
  let seed = 0x242;
  for (let index = order.length - 1; index > 0; index--) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    const other = seed % (index + 1);
    [order[index], order[other]] = [order[other], order[index]];
  }
  return order;
}

/** Count the actual bitmap sequence from seeded zero. A missed publication
 * must remain visible and makes a speed observation ineligible.
 */
export function qualifyLibraryCine(sample, rate) {
  const { at, end, presented, late } = sample;
  if (end !== at + CINE_MS || !Number.isSafeInteger(late) || late < 0 ||
      presented[0]?.identity !== 0 || presented[0].at >= at) {
    throw new Error("MPEG-2 library cine did not establish its seed and fixed interval");
  }
  const result = foldVideoCine(presented.map(row => ({ ...row, at: row.at - at })), 0, CINE_MS, rate);
  let prior = 0;
  const misses = [];
  for (const row of presented) {
    if (row.at < at || row.at > end || row.identity === prior) continue;
    const expected = (prior + 1) % FRAMES;
    if (row.identity !== expected) misses.push({ at: row.at, expected, observed: row.identity });
    prior = row.identity;
  }
  return { ...result, late, misses, presented, qualified: misses.length === 0 && result.presented_changes > 0 };
}

/** Diagnostic only. Keep the real worker and its message objects unchanged.
 * Roundtrip includes worker decode, conversion, publication and messaging.
 * Idle is the main-realm gap after the prior reply, not a Rust timing.
 * Refused and unfinished shows remain in the trace as such.
 */
export function profileVideoWorker(worker, clock = () => globalThis.performance.now()) {
  const rows = [];
  const pending = new Map();
  const originalPost = worker.postMessage;
  let previousReply = null;
  worker.postMessage = function (...args) {
    const message = args[0];
    if (message.type === "show") {
      const at = clock();
      const row = {
        id: message.id, index: message.index, issued_at: at, settled_at: null,
        worker_roundtrip_ms: null,
        idle_after_previous_ms: previousReply === null ? null : at - previousReply,
        ok: null, presented_index: null,
      };
      pending.set(message.id, row);
      rows.push(row);
    }
    return originalPost.apply(worker, args);
  };
  const onMessage = ({ data }) => {
    if (data.type !== "shown") return;
    const row = pending.get(data.id);
    if (!row) return;
    const at = clock();
    row.settled_at = at;
    row.worker_roundtrip_ms = at - row.issued_at;
    row.ok = data.ok;
    row.presented_index = data.presentedIndex;
    previousReply = at;
    pending.delete(data.id);
  };
  worker.addEventListener("message", onMessage);
  return {
    rows,
    stop() {
      worker.postMessage = originalPost;
      worker.removeEventListener("message", onMessage);
    },
  };
}

// This function is serialised into the browser. The DOM canvas is the
// publication witness. The read surface is only the 64x64 marker region.
function libraryPage() {
  const window = globalThis.window;
  const document = globalThis.document;
  window.mpeg2Bench = async ({ width, height, syntax, order, profile }) => {
    const module = await import("/lib/video.js");
    const response = await globalThis.fetch("/fixture.ts");
    if (!response.ok) throw new Error("MPEG-2 fixture was not served");
    const bytes = await response.arrayBuffer();
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    document.body.appendChild(canvas);
    const readback = document.createElement("canvas");
    readback.width = 64;
    readback.height = 64;
    const context = readback.getContext("2d", { willReadFrequently: true });
    const physical = () => {
      context.clearRect(0, 0, 64, 64);
      context.drawImage(canvas, 0, 0, 64, 64, 0, 0, 64, 64);
      const rgba = context.getImageData(0, 0, 64, 64).data;
      return window.mpeg2Identity((x, y) => {
        const index = (y * 64 + x) * 4;
        return [rgba[index], rgba[index + 1], rgba[index + 2], rgba[index + 3]];
      });
    };
    const raf = () => new Promise((done) => window.requestAnimationFrame(done));
    function observed() {
      try { return physical(); }
      catch { return null; }
    }
    const worker = profile ? new window.Worker("/lib/video.worker.js", { type: "module" }) : null;
    const timing = worker ? window.profileMpeg2VideoWorker(worker) : null;
    let source;
    try {
      source = await module.loadVideo({
        canvas,
        moduleUrl: "/video/ocelli_wasm.js",
        mpeg2ModuleUrl: "/mpeg2/ocelli_wasm.js",
        stream: { uid: syntax, bitsStored: 8, bytes },
        ...(worker ? { worker: () => worker } : {}),
      });
      if (source.samples !== 300) throw new Error("MPEG-2 worker reports the wrong frame count");
      async function show(index) {
        await source.setFrame(index);
        const until = window.performance.now() + 1000;
        let identity;
        while ((identity = observed()) !== index && window.performance.now() < until) {
          await raf();
        }
        if (identity !== index) throw new Error(`MPEG-2 worker did not publish requested picture ${index}`);
        return identity;
      }
      if (order) {
        const rows = [];
        for (const index of order) rows.push({ requested: index, observed: await show(index) });
        return rows;
      }
      await show(0);
      const seedAt = window.performance.now();
      const lateAt = source.lateFrames;
      source.setLoop(true);
      await raf();
      const at = window.performance.now();
      const end = at + 10_000;
      const presented = [{ at: seedAt, identity: 0 }];
      source.play();
      try {
        for (;;) {
          await raf();
          const now = window.performance.now();
          if (now > end) break;
          const identity = observed();
          if (identity === null) throw new Error("MPEG-2 cine lost its physical canvas");
          presented.push({ at: now, identity });
        }
        return { at, end, presented, late: source.lateFrames - lateAt,
          ...(timing ? { worker_profile: timing.rows } : {}) };
      } finally {
        source.pause();
      }
    } finally {
      source?.close();
      timing?.stop();
      worker?.terminate();
    }
  };
}

async function libraryObservation(chromium, site, workload, measure, profile = false) {
  const browser = await chromium.launch({ channel: "chrome", headless: true });
  try {
    const order = measure ? shuffledIdentityOrder() : [0, 299, 257, 1];
    const run = async (selection) => {
      const page = await browser.newPage({ viewport: {
        width: workload.width + 16, height: workload.height + 16,
      }, deviceScaleFactor: 1 });
      try {
        await page.addInitScript(`globalThis.mpeg2Identity = (${presentedVideoIdentity.toString()})`);
        if (profile) {
          await page.addInitScript(`globalThis.profileMpeg2VideoWorker = (${profileVideoWorker.toString()})`);
        }
        await page.addInitScript(libraryPage);
        await page.goto(site.url);
        return await page.evaluate(input => globalThis.window.mpeg2Bench(input), { ...workload, order: selection, profile });
      } finally {
        await page.close();
      }
    };
    const identity = await run(order);
    if (identity.length !== order.length ||
        identity.some((row, index) => row.requested !== order[index] || row.observed !== order[index])) {
      throw new Error("MPEG-2 library shuffled bitmap verification did not qualify");
    }
    const sample = measure ? await run(null) : null;
    const cine = sample ? qualifyLibraryCine(sample, workload.rate) : null;
    if (profile && sample) cine.worker_profile = sample.worker_profile;
    return { browser: browser.version(), identity, cine };
  } finally {
    await browser.close();
  }
}

/** A separate diagnostic acquisition, never an AC17 speed receipt. */
export async function profileMpeg2Library(fixture, workload) {
  const { chromium } = await import("playwright");
  const site = await serve(repoPath("target"), fixture);
  try {
    return await libraryObservation(chromium, site, workload, true, true);
  } finally {
    await site.close();
  }
}

async function referenceObservation(chromium, site, input, rate, frames, measure) {
  const actor = await launchVideoSide("cornerstone", {
    chromium, origin: site.url, headed: false,
  });
  try {
    await actor.page.locator("#local-video").setInputFiles(input);
    const opened = await actor.page.evaluate(({ rate, frames }) =>
      globalThis.window.__videoBench.openLocal(rate, frames, 10_000), { rate, frames });
    if (opened.kind === "media-error" && opened.code > 0 && opened.publications === 0) {
      return { state: "media-refusal", browser: actor.version, ...opened };
    }
    if (opened.kind !== "opened") return { state: "incomplete", browser: actor.version, ...opened };
    await actor.page.waitForFunction(() => {
      try { return globalThis.window.__videoBench.presentedIdentity() === 0; }
      catch { return false; }
    }, undefined, { timeout: 10_000 });
    if (!measure) return { state: "played", browser: actor.version, first_identity: 0 };
    const samples = await actor.page.evaluate(videoCornerstoneCineRun, CINE_MS);
    if (samples.failure) return { state: "incomplete", browser: actor.version, failure: samples.failure };
    return { state: "played", browser: actor.version, first_identity: 0,
      cine: foldVideoCine(samples.samples, samples.startedAt, samples.endedAt, rate) };
  } finally {
    try { await actor.page.evaluate(() => globalThis.window.__videoBench.releaseLocal()); }
    finally { await actor.close(); }
  }
}

export async function buildMpeg2Reference(outDir) {
  const referenceDir = resolve(outDir, "mpeg2-reference");
  await buildVideoComparisonPage(referenceDir);
  return referenceDir;
}

export async function observeMpeg2Browser(referenceDir, fixture, workload, checkControl, { measure = true } = {}) {
  const { chromium } = await import("playwright");
  const site = await serve(referenceDir, fixture);
  try {
    let positive;
    if (checkControl) {
      const control = repoPath("crates", "ocelli-codec", "tests", "fixtures", "video", "identity", "identity.mp4");
      positive = await referenceObservation(chromium, site, control, 25, 60, false);
      if (positive.state !== "played") throw new Error("pinned video reference could not play its local H.264 positive control");
    }
    const reference = await referenceObservation(chromium, site, fixture.stream, workload.rate, FRAMES, measure);
    const library = await libraryObservation(chromium, site, workload, measure);
    if (reference.browser !== library.browser) throw new Error("MPEG-2 comparison browser versions differ");
    return { positive, reference, library, browser: library.browser };
  } finally {
    await site.close();
  }
}
