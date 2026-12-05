// The video comparison mode, F-241 AC25.
//
// `bin/ocelli.sh bench --compare-cornerstone --video` plays the corpus
// producer's synthetic clips on both sides of the F-223 comparison route:
// the Ocelli folder viewer, and a bare cornerstone3D 5.8.2 page whose
// VideoViewport plays the same clip from a rendered URL the harness serves.
// The definitions live in comparison_video.json and the vocabulary here, in
// the same arrangement as comparison.mjs, and `loadVideoComparison` holds
// the file to the constants so the two cannot drift apart unseen.
//
// Frame identity on both sides is the embedded code of the frame each
// side's visible canvas actually shows, read from canvas pixels: the Ocelli
// side through the folder page's geometry map, the cornerstone side through
// its own viewport canvas. Neither side's currentTime, reported index or
// hidden video element is trusted. The mode records a miss with its cause
// rather than scoring anything, and it defines no threshold.
//
// Nothing in this file times anything on its own. The page work it
// describes runs only when an authorized acquisition owns the browser and
// the host, and the CPU controls inject every service.

import { copyFile, mkdir } from "node:fs/promises";
import { builtinModules, createRequire } from "node:module";
import os from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

import { benchPath, repoPath } from "./paths.mjs";
import { hostClass } from "./hostclass.mjs";
import { startViewer, stopViewer } from "./viewer_work.mjs";
import {
  foldVideoCine,
  foldVideoSeeks,
  presentedVideoIdentity,
  videoSeekIndices,
} from "./video_playback_metrics.mjs";
import { validateVideoFixture, VIDEO_WORKLOAD_IDS } from "./video_playback_fixture.mjs";
import {
  observeVideoPage,
  videoInstallScript,
  videoReadIdentity,
  videoFirstFrameSample,
  videoCineSampleRun,
  videoSeekBattery,
} from "./video_playback_page.mjs";
import { startVideoRss } from "./video_playback_rss.mjs";
import { browserRootPid } from "./comparison_run.mjs";
import {
  SIDES,
  summarise,
  inputIdentity,
  trialOrder,
} from "./comparison.mjs";

const oracleRequire = createRequire(pathToFileURL(repoPath("tools", "oracle", "package.json")));

/** The two clip workloads, in definition order. */
export const VIDEO_WORKLOAD_LABELS = ["video-hd", "video-sd"];

/** The label of the memory session, as comparison.json's session is. */
export const VIDEO_SESSION_WORKLOAD = "session";

/** Every workload label a video metric may name. */
export const VIDEO_WORKLOAD_ALL = [...VIDEO_WORKLOAD_LABELS, VIDEO_SESSION_WORKLOAD];

/** The four metrics, in definition order. */
export const VIDEO_METRIC_IDS = ["first_frame", "presented_fps", "peak_memory", "frame_identity"];

/** The unit per metric, held against comparison_video.json. */
export const VIDEO_METRIC_UNITS = {
  first_frame: "ms",
  presented_fps: "frames_per_second",
  peak_memory: "bytes",
  frame_identity: "identity_misses",
};

/** The clip each workload label names. */
export function videoWorkloadId(label) {
  if (label === "video-hd") return "hd";
  if (label === "video-sd") return "sd";
  throw new Error(`unknown video workload label ${JSON.stringify(label)}`);
}

/**
 * Parse and validate comparison_video.json, against the same shape of rules
 * loadComparison applies to comparison.json.
 */
export function loadVideoComparison(text) {
  let parsed;
  try {
    parsed = JSON.parse(text);
  } catch (error) {
    throw new Error(`comparison_video.json is not valid JSON: ${error.message}`);
  }
  if (parsed === null || typeof parsed !== "object" || Array.isArray(parsed)) {
    throw new Error("comparison_video.json is not an object");
  }
  if (!Array.isArray(parsed.sides) || parsed.sides.join("\u0000") !== SIDES.join("\u0000")) {
    throw new Error(
      `comparison_video.json must carry exactly the two sides [${SIDES.join(", ")}] ` +
        `in trial order, got ${JSON.stringify(parsed.sides)}`,
    );
  }
  const rules = [
    ["video-hd", "the corpus producer's hd benchmark clip: 1920 by 1080 H.264 High 4.1, 300 frames at 30 per second, group of 30"],
    ["video-sd", "the corpus producer's sd benchmark clip: 720 by 576, 250 frames at 25 per second, group of 30"],
  ];
  const workloads = parsed.workloads;
  if (!Array.isArray(workloads) || workloads.length !== rules.length ||
      rules.some(([id, rule], index) => workloads[index]?.id !== id || workloads[index]?.rule !== rule)) {
    throw new Error(
      "comparison_video.json must define exactly the two clip workloads the code " +
        "selects, with the rule sentences the plan fixed. The rules live in both " +
        "places on purpose, and a change to one is a change to both.",
    );
  }
  if (!Array.isArray(parsed.metrics)) {
    throw new Error("comparison_video.json carries no metrics array");
  }
  const ids = parsed.metrics.map((metric) => metric?.id);
  if (new Set(ids).size !== ids.length || ids.length !== VIDEO_METRIC_IDS.length ||
      ids.some((id) => !VIDEO_METRIC_IDS.includes(id))) {
    throw new Error(
      `comparison_video.json must define exactly the metrics the code knows: ` +
        `${VIDEO_METRIC_IDS.join(", ")}`,
    );
  }
  const metrics = parsed.metrics.map((metric) => {
    const { id } = metric;
    if (metric.mirrors !== "viewer.video_playback") {
      throw new Error(`the ${id} metric must mirror the viewer.video_playback subject`);
    }
    if (metric.unit !== VIDEO_METRIC_UNITS[id]) {
      throw new Error(
        `the ${id} metric's unit is ${JSON.stringify(metric.unit)} and the code ` +
          `renders ${JSON.stringify(VIDEO_METRIC_UNITS[id])}`,
      );
    }
    if (!Number.isInteger(metric.n) || metric.n < 1) {
      throw new Error(`the ${id} metric's declared N must be a whole count of trials`);
    }
    const labels = metric.workloads;
    if (!Array.isArray(labels) || new Set(labels).size !== labels.length ||
        labels.some((label) => !VIDEO_WORKLOAD_ALL.includes(label))) {
      throw new Error(`the ${id} metric names an unknown workload label`);
    }
    for (const kind of ["cold", "warm"]) {
      const state = metric[kind]?.state;
      const allowed = kind === "cold" ? ["yes", "unavailable"] : ["yes", "n/a", "unavailable"];
      if (!allowed.includes(state)) {
        throw new Error(`the ${id} metric's ${kind} state must be one of ${allowed.join(", ")}`);
      }
      if (state === "unavailable" && typeof metric[kind].reason !== "string") {
        throw new Error(`the ${id} metric's ${kind} is unavailable and names no reason`);
      }
    }
    for (const endpoint of ["start", "end"]) {
      if (typeof metric[endpoint] !== "string" || metric[endpoint].length === 0) {
        throw new Error(`the ${id} metric's ${endpoint} is missing`);
      }
    }
    return { ...metric };
  });
  return { sides: [...SIDES], workloads: workloads.map((one) => ({ ...one })), metrics };
}

/**
 * Validate both clips under the video fixture root, through the fixture
 * module's contract. The combined identity digests both gold records and
 * both clip digests, and reveals nothing else about the inputs.
 */
export async function readVideoComparisonInput(root, io) {
  const fixtures = {};
  const digests = [];
  for (const workloadId of VIDEO_WORKLOAD_IDS) {
    const fixture = await validateVideoFixture(root, workloadId, io);
    fixtures[workloadId] = fixture;
    digests.push(fixture.identity.clip_sha256, fixture.identity.gold_sha256);
  }
  return { fixtures, identity: inputIdentity(digests) };
}

/**
 * Build the comparison's cornerstone video page into the built page
 * directory, bundling the pinned @cornerstonejs/core install exactly as the
 * oracle's build-page bundles bench.mjs: browser platform, the same Chrome
 * target, the same NODE_ENV definition, and the same node-builtin stubs.
 * The stubs are the established same-version browser shims, not new globals:
 * vtk.js's dependency graph names `url` and `events`, and `events` cannot be
 * an empty stub because xmlbuilder2 extends EventEmitter at module scope,
 * so it carries the oracle's own small EventEmitter and the rest empty. A
 * bundle that fails still fails on its real first cause, so an invented
 * export or a missing helper graph is refused here, before any browser.
 * The clips themselves are copied in by the run, so a fixture generated
 * after the build is still served.
 */
const EMPTY_STUB = "module.exports = {};";

const EVENT_EMITTER_STUB = `
class EventEmitter {
  constructor() { this._listeners = new Map(); }
  on(name, listener) {
    const existing = this._listeners.get(name) ?? [];
    existing.push(listener);
    this._listeners.set(name, existing);
    return this;
  }
  once(name, listener) {
    const wrapper = (...args) => { this.off(name, wrapper); listener(...args); };
    return this.on(name, wrapper);
  }
  off(name, listener) {
    const existing = this._listeners.get(name) ?? [];
    const at = existing.indexOf(listener);
    if (at >= 0) { existing.splice(at, 1); }
    return this;
  }
  removeListener(name, listener) { return this.off(name, listener); }
  removeAllListeners(name) {
    if (name === undefined) { this._listeners.clear(); } else { this._listeners.delete(name); }
    return this;
  }
  listeners(name) { return [...(this._listeners.get(name) ?? [])]; }
  emit(name, ...args) {
    const existing = this._listeners.get(name) ?? [];
    for (const listener of [...existing]) { listener(...args); }
    return existing.length > 0;
  }
}
module.exports = EventEmitter;
module.exports.EventEmitter = EventEmitter;
module.exports.default = EventEmitter;
`;
const STUB_CONTENTS = { events: EVENT_EMITTER_STUB };

/** The established same-version browser shim plugin, exported for the
 * bundle proof's negative control so the proof and the build cannot drift. */
export const NODE_BUILTIN_STUB = {
  name: "node-builtin-stub",
  setup(build) {
    const names = builtinModules
      .filter((name) => !name.startsWith("_"))
      .map((name) => name.replace(/[.\\+*?[^\]$(){}=!<>|:-]/g, "\\$&"));
    const filter = new RegExp(`^(node:)?(${names.join("|")})$`);
    build.onResolve({ filter }, (args) => ({
      path: args.path,
      namespace: "node-builtin-stub",
    }));
    build.onLoad({ filter: /.*/, namespace: "node-builtin-stub" }, (args) => ({
      contents: STUB_CONTENTS[args.path.replace(/^node:/, "")] ?? EMPTY_STUB,
      loader: "js",
    }));
  },
};

export async function buildVideoComparisonPage(dist) {
  const esbuild = oracleRequire("esbuild");
  await mkdir(join(dist, "fixtures"), { recursive: true });
  await esbuild.build({
    entryPoints: [benchPath("page", "video-cornerstone.mjs")],
    bundle: true,
    format: "esm",
    platform: "browser",
    target: "chrome120",
    outfile: join(dist, "video-cornerstone.js"),
    absWorkingDir: benchPath("page"),
    nodePaths: [repoPath("tools", "oracle", "node_modules")],
    define: { "process.env.NODE_ENV": '"production"' },
    plugins: [NODE_BUILTIN_STUB],
    logLevel: "silent",
  });
  await copyFile(
    benchPath("page", "video-cornerstone.html"),
    join(dist, "video-cornerstone.html"),
  );
}

/** The scripts every Ocelli video page installs before navigation. */
export function videoInitScripts() {
  return [
    observeVideoPage,
    videoInstallScript(presentedVideoIdentity.toString(), videoReadIdentity.toString()),
  ];
}

/**
 * Launch one side's video actor. The Ocelli side starts the release viewer
 * and installs the video observation beside the image observer. The
 * cornerstone side navigates to the comparison's video page with the
 * accepted identity reader installed before any page script runs. Both
 * sides launch Google Chrome's stable channel, the channel the evidence
 * decision requires because the bundled Chromium carries no H.264, and the
 * actor records the actual browser version it ran under. No hardware
 * decoder behaviour is claimed from any of it.
 *
 * The actor registers itself in context.actors before anything is acquired,
 * so an interrupted or partially failed startup still reaches every owned
 * resource through the context. A failure anywhere in the startup sequence
 * attempts every owned cleanup through the actor's own close, preserves the
 * primary error, and marks the context when cleanup itself fails rather
 * than swallowing that failure.
 */
export async function launchVideoSide(side, context) {
  if (context.interrupted) throw new Error("comparison interrupted");
  const actor = {
    side, browser: null, page: null, server: null,
    nativeBudgetBytes: null, version: null, open: null,
  };
  let closing = null;
  actor.close = () => {
    closing ||= (async () => {
      try { if (actor.browser) await actor.browser.close(); }
      finally {
        try { if (actor.server) await stopViewer(actor.server.child); }
        finally { context.actors?.delete(actor); }
      }
    })().catch((error) => { context.cleanupFailed = true; throw error; });
    return closing;
  };
  context.actors?.add(actor);
  try {
    if (side === "cornerstone") {
      actor.browser = await context.chromium.launch({
        channel: "chrome", headless: !context.headed,
        args: ["--force-device-scale-factor=1"],
      });
      actor.version = await actor.browser.version();
      actor.page = await actor.browser.newPage({
        viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1,
      });
      actor.page.setDefaultTimeout(120000);
      await actor.page.addInitScript(videoInstallScript(
        presentedVideoIdentity.toString(), videoReadIdentity.toString(),
      ));
      await actor.page.goto(`${context.origin}/video-cornerstone.html`);
      await actor.page.waitForFunction(
        () => globalThis.window.__videoBenchLoaded === true,
      );
      await actor.page.evaluate(() => globalThis.window.__videoBench.ready());
      actor.open = (url, fps, frames) => actor.page.evaluate(
        (request) => globalThis.window.__videoBench.open(request.url, request.fps, request.frames),
        { url, fps, frames },
      );
      return actor;
    }
    actor.server = await startViewer(context.binary);
    actor.browser = await context.chromium.launch({
      channel: "chrome", headless: !context.headed,
      args: ["--force-device-scale-factor=1"],
    });
    actor.version = await actor.browser.version();
    actor.page = await actor.browser.newPage({
      viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1,
    });
    actor.page.setDefaultTimeout(120000);
    await actor.page.addInitScript(observeVideoPage);
    await actor.page.addInitScript(videoInstallScript(
      presentedVideoIdentity.toString(), videoReadIdentity.toString(),
    ));
    await actor.page.goto(actor.server.url);
    return actor;
  } catch (error) {
    // The primary error is preserved. A failing rollback has already marked
    // the context through close, so a launch failure can never read green.
    try { await actor.close(); } catch { /* marked on the context */ }
    throw error;
  }
}

/**
 * Open one clip on one side and observe the first frame, through each
 * side's own first-frame endpoint. The Ocelli side opens the staged folder;
 * the cornerstone side plays the rendered URL the harness serves and waits
 * for the current open's first physical paint before it reads, so the
 * figure never races the viewport's own seeked render.
 */
export async function openClipFirstFrame(actor, request) {
  if (actor.side === "cornerstone") {
    const opened = await actor.open(request.mp4Url, request.rate, request.frames);
    await actor.page.waitForFunction(() => {
      const snapshot = globalThis.window.__videoBench.snapshot();
      return snapshot.firstPaintAt !== null &&
        snapshot.firstPaintAt >= snapshot.openStartedAt;
    }, undefined, { timeout: 120000 });
    const first = await actor.page.evaluate(() => {
      const bench = globalThis.window.__videoBench;
      const identity = bench.presentedIdentity();
      return { identity, snapshot: bench.snapshot() };
    });
    const started = first.snapshot.openStartedAt;
    const painted = first.snapshot.firstPaintAt;
    if (!Number.isFinite(started) || !Number.isFinite(painted)) {
      throw new Error("the video page recorded no src assignment or no physical paint");
    }
    if (painted < started) {
      throw new Error("the video page recorded a paint before its src assignment");
    }
    return {
      first_frame_ms: painted - started,
      identity: first.identity,
      open: opened,
    };
  }
  const page = actor.page;
  const opening = await page.evaluate(() => {
    const state = globalThis.window.__videoBench;
    return { filePostIndex: state.filePosts.length, commitSequence: state.commitSequence };
  });
  const listWait = page.waitForFunction(() => /\d+ series\./.test(globalThis.document.querySelector("#status")?.textContent || ""));
  await page.locator("#folder").setInputFiles(request.folder);
  await listWait;
  // Listing precedes asynchronous viewport startup. Only this opening's
  // own file post followed by a new physical commit is the endpoint.
  await page.waitForFunction(opening => {
    try { globalThis.window.__videoFirstFrameSample(opening); return true; }
    catch { return false; }
  }, opening);
  const first = await page.evaluate(videoFirstFrameSample, opening);
  return { first_frame_ms: first.first_frame_ms, identity: first.identity, open: null, producer: first.producer };
}

/**
 * One side's ten-second cine over its own play entry. The page's
 * play/pause contract is the same pair of calls the Ocelli side's
 * togglePlay makes: play starts the viewport's actual playback and fails
 * when the video element does not start, the driver samples the visible
 * canvas identity every animation frame in between, and pause stops it.
 * The fold counts physical frame changes, never redraws or commands.
 * Self-contained for Playwright serialisation.
 */
export function videoCornerstoneCineRun(seconds) {
  return (async (seconds) => {
    const bench = globalThis.window.__videoBench;
    await bench.play();
    const samples = [];
    let failure = null;
    const startedAt = globalThis.performance.now();
    const endAt = startedAt + seconds;
    await new Promise((done) => {
      function frame() {
        const at = globalThis.performance.now();
        if (at >= endAt || failure) {
          done();
          return;
        }
        try {
          samples.push({ at, identity: bench.presentedIdentity() });
        } catch (error) {
          failure = String(error?.message ?? error);
          done();
          return;
        }
        globalThis.requestAnimationFrame(frame);
      }
      globalThis.requestAnimationFrame(frame);
    });
    bench.pause();
    const endedAt = globalThis.performance.now();
    return { samples, startedAt, endedAt, failure };
  })(seconds);
}

/** One side's ten-second cine over its own play entry. */
export async function measureCine(actor, seconds) {
  if (actor.side === "cornerstone") {
    return actor.page.evaluate(videoCornerstoneCineRun, seconds);
  }
  return actor.page.evaluate(videoCineSampleRun, seconds);
}

/** One side's fifty-seek identity battery. */
export async function measureSeekBattery(actor, seekIndices, timeoutMs) {
  if (actor.side === "cornerstone") {
    return actor.page.evaluate((request) => (async ({ indices, timeoutMs }) => {
      const observations = [];
      for (const requested of indices) {
        const observation = await globalThis.window.__videoBench.seek(requested, timeoutMs);
        observations.push({ requested, ...observation });
      }
      return observations;
    })(request), { indices: seekIndices, timeoutMs });
  }
  return actor.page.evaluate(videoSeekBattery, { indices: seekIndices, timeoutMs });
}

/**
 * One memory session per side, over both clips in one page, with the
 * accepted ps RSS sampler over the owned process family. The window covers
 * this session's own trials only.
 */
export async function measureVideoMemorySession(side, context, request) {
  if (process.platform !== "darwin") {
    return { state: "unavailable", reason: `no collector for ${process.platform}` };
  }
  let sampler = null;
  let actor = null;
  try {
    actor = await launchVideoSide(side, context);
    sampler = startVideoRss(actor.browser, actor.server?.pid ?? null, { rootPid: await browserRootPid(actor.browser) });
    for (const clip of request.clips) {
      await openClipFirstFrame(actor, clip);
      await measureCine(actor, request.cineSeconds);
      await measureSeekBattery(actor, clip.seekIndices, request.timeoutMs);
    }
    const rss = await sampler.stop();
    sampler = null;
    return { state: "measured", ...rss };
  } catch (error) {
    return { state: "unavailable", reason: String(error?.message ?? error) };
  } finally {
    try { if (sampler) await sampler.stop().catch(() => {}); } finally {
      if (actor) await actor.close().catch(() => {});
    }
  }
}

/**
 * Collect the video comparison over validated fixtures. N is per side
 * everywhere, exactly as the image collector reads it: first-frame trials
 * and memory sessions alternate over 2N balanced visits, and every owned
 * actor is closed before the record is built. A trial that does not
 * complete, or whose presented identity does not qualify, becomes a miss
 * row with its cause and an invalid summary cell, never a value.
 * `context` carries the built page origin, the release binary and the
 * pinned chromium, as prepareBuild returned it.
 */
export async function collectPreparedVideoComparison(input, context, definition, services = {}) {
  const launch = services.launchSide ?? launchVideoSide;
  const open = services.openClip ?? openClipFirstFrame;
  const cine = services.cine ?? measureCine;
  const seeks = services.seeks ?? measureSeekBattery;
  const memorySession = services.memorySession ?? measureVideoMemorySession;
  const trials = [];
  const sessions = [];
  const misses = [];
  const versions = { ocelli: null, cornerstone: null };
  const ocelliProducers = new Set();

  // The actual browser version one side ran under, from the first actor
  // that reports one. An injected control that reports none stays null,
  // and the record says so rather than inventing a version.
  const noteVersion = (side, actor) => {
    if (versions[side] === null && typeof actor?.version === "string" && actor.version) {
      versions[side] = actor.version;
    }
  };

  const clipRequest = (label) => {
    const workloadId = videoWorkloadId(label);
    const fixture = input.fixtures[workloadId];
    return {
      folder: context.dicomFolders[workloadId],
      mp4Url: context.mp4Urls[workloadId],
      rate: fixture.gold.rate,
      frames: fixture.gold.frames,
    };
  };

  for (const metric of definition.metrics) {
    if (metric.id === "peak_memory") {
      const clips = metric.workloads.includes(VIDEO_SESSION_WORKLOAD)
        ? VIDEO_WORKLOAD_LABELS.map((label) => ({ ...clipRequest(label), seekIndices: videoSeekIndices(input.fixtures[videoWorkloadId(label)].gold.frames) }))
        : [];
      // The declared N is per side: 2N balanced alternating sessions, each
      // side keeping all N of its own, and a session that cannot measure
      // keeps its own cause.
      for (const side of trialOrder(SIDES, metric.n * 2, SIDES[0])) {
        const trial = sessions.filter((row) => row.side === side).length + 1;
        const result = await memorySession(side, context, {
          clips, cineSeconds: 10000, timeoutMs: 30000,
        });
        sessions.push({ side, trial, ...result });
        if (result?.state !== "measured") {
          misses.push({
            metric: metric.id, workload: VIDEO_SESSION_WORKLOAD, side,
            cause: result?.reason ?? "the memory session did not measure",
          });
        }
      }
      continue;
    }
    for (const label of metric.workloads) {
      const workloadId = videoWorkloadId(label);
      const fixture = input.fixtures[workloadId];
      const request = clipRequest(label);
      const seekIndices = videoSeekIndices(fixture.gold.frames);
      const retained = {};
      try {
        if (metric.id !== "first_frame") {
          for (const side of SIDES) {
            retained[side] = await launch(side, context);
            noteVersion(side, retained[side]);
            await open(retained[side], request);
          }
        }
        for (let index = 0; index < metric.n; index += 1) {
          const order = index % 2 ? [...SIDES].reverse() : SIDES;
          for (const side of order) {
            const actor = metric.id === "first_frame"
              ? await launch(side, context)
              : retained[side];
            if (metric.id === "first_frame") noteVersion(side, actor);
            try {
              if (metric.id === "first_frame") {
                // The real first-frame helpers return first_frame_ms and
                // the presented frame's own identity. The value is the
                // figure only when that identity qualified: a failed read
                // or a missing identity is a miss with its cause, never a
                // faster success.
                let observation = null, openFailure = null;
                try { observation = await open(actor, request); }
                catch (error) { openFailure = String(error?.message ?? error); }
                const value = observation?.first_frame_ms;
                const identity = observation?.identity;
                if (openFailure !== null) {
                  trials.push({ metric: metric.id, workload: label, side, trial: index + 1, error: openFailure });
                  misses.push({ metric: metric.id, workload: label, side, cause: openFailure });
                } else if (!Number.isFinite(value) || value < 0 || identity !== 0) {
                  const cause = "the first-frame observation did not qualify identity 0 and nonnegative elapsed time";
                  trials.push({ metric: metric.id, workload: label, side, trial: index + 1,
                    ...(Number.isSafeInteger(identity) ? { identity } : {}), error: cause });
                  misses.push({ metric: metric.id, workload: label, side, cause });
                } else {
                  const producer = observation?.producer;
                  const observedProducer = side === "ocelli" && (producer === "native" || producer === "webcodecs");
                  if (observedProducer) ocelliProducers.add(producer);
                  trials.push({ metric: metric.id, workload: label, side, trial: index + 1, value, identity,
                    ...(observedProducer ? { producer } : {}) });
                }
              } else if (metric.id === "presented_fps") {
                let folded;
                try {
                  const samples = await cine(actor, 10000);
                  folded = samples.failure == null
                    ? foldVideoCine(
                      samples.samples.map((row) => ({ at: row.at, identity: row.identity })),
                      samples.startedAt, samples.endedAt, fixture.gold.rate,
                    )
                    : { status: "unavailable", reason: samples.failure };
                } catch (error) {
                  folded = { status: "unavailable", reason: String(error?.message ?? error) };
                }
                if (Number.isFinite(folded?.presented_fps)) {
                  trials.push({ metric: metric.id, workload: label, side, trial: index + 1, value: folded.presented_fps, folded });
                } else {
                  trials.push({ metric: metric.id, workload: label, side, trial: index + 1, error: "the cine observation did not complete" });
                  misses.push({ metric: metric.id, workload: label, side, cause: folded?.reason ?? "the cine observation did not complete" });
                }
              } else if (metric.id === "frame_identity") {
                let folded;
                try {
                  folded = foldVideoSeeks(await seeks(actor, seekIndices, 30000));
                } catch (error) {
                  folded = { status: "unavailable", reason: String(error?.message ?? error) };
                }
                if (Array.isArray(folded?.misses)) {
                  trials.push({ metric: metric.id, workload: label, side, trial: index + 1, value: folded.misses.length, folded });
                  for (const miss of folded.misses) {
                    misses.push({ metric: metric.id, workload: label, side, requested: miss.requested, observed: miss.observed, cause: miss.reason });
                  }
                } else {
                  trials.push({ metric: metric.id, workload: label, side, trial: index + 1, error: "the seek battery did not complete" });
                  misses.push({ metric: metric.id, workload: label, side, cause: folded?.reason ?? "the seek battery did not complete" });
                }
              }
            } finally {
              if (metric.id === "first_frame") await actor.close().catch(() => {});
            }
          }
        }
      } finally {
        for (const actor of Object.values(retained)) {
          await actor.close().catch(() => {});
        }
      }
    }
  }

  const summary = {};
  for (const side of SIDES) {
    summary[side] = {};
    for (const metric of definition.metrics) {
      if (metric.id === "peak_memory") {
        const own = sessions.filter((session) => session.side === side);
        summary[side][metric.id] = {
          [VIDEO_SESSION_WORKLOAD]: summarise(
            own.filter((session) => session.state === "measured").map((session) => session.sampled_peak_bytes),
            metric.n,
          ),
        };
        continue;
      }
      const own = trials.filter((trial) => trial.metric === metric.id && trial.side === side);
      summary[side][metric.id] = Object.fromEntries(
        VIDEO_WORKLOAD_ALL.filter((label) => metric.workloads.includes(label)).map((label) => [
          label,
          summarise(
            own.filter((trial) => trial.workload === label && Number.isFinite(trial.value))
              .map((trial) => trial.value),
            metric.n,
          ),
        ]),
      );
    }
  }

  const record = {
    format: "ocelli-video-comparison-1",
    machine: hostClass(os),
    started: context.startedAt ?? new Date().toISOString(),
    input_identity: input.identity,
    architecture: ocelliProducers.has("native")
      ? ocelliProducers.has("webcodecs") ? VIDEO_NATIVE_ARCHITECTURE + " " + VIDEO_ARCHITECTURE : VIDEO_NATIVE_ARCHITECTURE
      : VIDEO_ARCHITECTURE,
    not_shown: VIDEO_NOT_SHOWN,
    browser: {
      channel: "chrome",
      headed: context.headed === true,
      versions: { ocelli: versions.ocelli, cornerstone: versions.cornerstone },
    },
    trials,
    sessions,
    misses,
    summary,
    hardware_decode_claim: "none",
  };
  const text = renderVideoSummary(record, definition);
  return { record, text };
}

/** The video mode's fixed architecture sentence, carried in every record.
 * It names each stage's actual owner on the Folder route: the page worker
 * demuxes and decodes, the native process converts and returns the preview
 * raster, and the page draws it. */
export const VIDEO_ARCHITECTURE =
  "The two sides do different work in different places. The Ocelli folder " +
  "viewer demuxes the stream in a page worker through its Rust module and " +
  "decodes it with the browser's WebCodecs decoder in that worker, and each " +
  "decoded frame's planes are uploaded to the native process, which " +
  "converts the colour once and returns the preview raster the page draws " +
  "on its 2D canvas. The cornerstone3D page plays the same clip through " +
  "VideoViewport, which hands the URL to an HTML video element and paints " +
  "it onto its canvas with drawImage. Memory is counted over every process " +
  "each side runs, sampled with ps every 20 ms. Frame identity on both " +
  "sides is the embedded code of the frame the visible canvas shows, never " +
  "a reported index. This is a measurement, not a ranking.";

/** Architecture recorded when an accepted first paint used the macOS producer. */
export const VIDEO_NATIVE_ARCHITECTURE =
  "The Ocelli folder viewer admits eligible sources to the macOS VideoToolbox " +
  "decoder. Its launcher attempts to prime that decoder with an independent " +
  "synthetic clip before reporting readiness. After the file post, the " +
  "local process demuxes, decodes and converts the colour once before " +
  "returning the preview raster. Cornerstone3D plays the matching clip " +
  "through the VideoViewport HTML video element. Both sides count process " +
  "memory and read frame identity from the visible canvas.";

/** What the video comparison does not show, fixed, rendered in full. */
export const VIDEO_NOT_SHOWN = [
  "one machine and one browser build",
  "loopback only and no network",
  "a warm operating system file cache",
  "a comparator page written for this measurement rather than an application such as OHIF",
  "synthetic clips only, so no real stream variation",
  "no hardware decode is claimed from any hint on either side",
  "the Ocelli side converts colour on the CPU and the cornerstone side draws the browser's own conversion",
];

/** The tracked summary's renderer. A miss is stated with its cause. */
export function renderVideoSummary(record, definition) {
  const lines = [
    "# Video playback comparison, F-241 AC25", "",
    record.architecture ?? VIDEO_ARCHITECTURE, "",
    "cornerstone3D 5.8.2 is the reference this project learns from and validates against.",
    "Both sides play the same clips from the corpus producer's fixtures. No threshold applies, and a miss is recorded with its cause.", "",
  ];
  for (const metric of definition.metrics) {
    lines.push(`## ${metric.id} (${metric.unit})`, "");
    lines.push("| Workload | Side | State | Median |", "|---|---|---|---:|");
    for (const label of metric.workloads) {
      for (const side of SIDES) {
        const cell = record.summary[side][metric.id][label];
        const state = cell.state === "measured" ? `${cell.n} of ${metric.n}` : cell.state;
        const value = cell.state === "measured" ? cell.median : "";
        lines.push(`| ${label} | ${side} | ${state} | ${value} |`);
      }
    }
    lines.push("");
  }
  lines.push("## What this comparison does not show", "");
  for (const sentence of record.not_shown) lines.push(`- ${sentence}`);
  lines.push("");
  if (record.misses.length > 0) {
    lines.push("## Misses and unavailable rows", "");
    for (const miss of record.misses) {
      const cause = typeof miss === "string" ? miss : miss.cause ?? "the trial did not complete";
      lines.push(`- ${miss.metric} ${miss.workload} ${miss.side}: ${cause}`);
    }
    lines.push("");
  }
  lines.push("Trials, sessions and every miss row are in the accompanying JSON.", "");
  return lines.join("\n");
}
