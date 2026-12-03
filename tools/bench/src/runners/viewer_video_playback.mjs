/* global window, document */
// The viewer.video_playback runner, F-241 AC23 and AC24.
//
// One subject, two synthetic clips, one real folder viewer process and one
// real Google Chrome per clip. The clip fixtures come from the stable corpus
// producer contract validated in video_playback_fixture.mjs, and no figure
// exists for a clip whose gold record does not assert every decoded identity.
//
// What is timed, and where each clock starts and stops, is fixed in
// subjects.json's definition row. In short:
//
//   first frame   the page's first POST /file of the clip to the first
//                 physical commit on the active viewport's visible canvas
//   cine          ten seconds of the page's own play loop, counted as
//                 physical frame changes on the canvas, against the stream's
//                 rate and the page's own late sentence
//   seeks         fifty seeded showIndex calls, each waiting for the visible
//                 canvas to present the requested embedded identity
//   rss           ps -o rss= every 20 ms over the owned process family
//   decode30      AC24: a fresh producer decoding one group of pictures from
//                 its random access point to frame 29, proved from the
//                 worker's actual VideoDecoder traffic
//
// The recorded value is the median of the HD clip's five first-frame
// samples. Everything else is detail. There is no threshold on this row and
// this runner checks none. Measurements are taken only when an authorized
// run owns the browser and the host: this file's controls run with labelled
// injected services, and no injected result is a measurement.

import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { copyFile, mkdir, readFile, rm, stat } from "node:fs/promises";
import { join } from "node:path";

import { repoPath } from "../paths.mjs";
import { ensureReleaseBinary, median, reportedBuild, startViewer, stopViewer } from "../viewer_work.mjs";
import {
  foldVideoCine,
  foldVideoSeeks,
  presentedVideoIdentity,
  videoSeekIndices,
} from "../video_playback_metrics.mjs";
import {
  ensureVideoFixture,
  VIDEO_WORKLOAD_IDS,
  videoFixtureCommand,
} from "../video_playback_fixture.mjs";
import {
  observeVideoPage,
  videoDecode30,
  videoFirstFrameSample,
  videoInstallScript,
  videoReadIdentity,
  videoSeekBattery,
  videoCineSampleRun,
} from "../video_playback_page.mjs";
import { attachDecodeProbe, foldDecode30, foldDecode30Trial } from "../video_playback_decode.mjs";
import { startVideoRss } from "../video_playback_rss.mjs";
import { browserRootPid } from "../comparison_run.mjs";

const exec = promisify(execFile);

/** Trial counts and windows, fixed here because subjects.json names them. */
export const FIRST_FRAME_SAMPLES = 5;
export const CINE_MS = 10000;
export const SEEK_TIMEOUT_MS = 30000;
export const DECODE_REPETITIONS = 5;
export const DECODE_TARGET = 29;

/** The browser renderer string, named so a run cannot hide the adapter. */
export function browserRendererScript() {
  return (() => {
    const canvas = document.createElement("canvas");
    const gl = canvas.getContext("webgl2") || canvas.getContext("webgl");
    const extension = gl?.getExtension("WEBGL_debug_renderer_info");
    return extension ? gl.getParameter(extension.UNMASKED_RENDERER_WEBGL) : null;
  }).toString();
}

/** Page side: wait for the series sentence the open writes. */
function videoListedPredicate() {
  return /\d+ series\./.test(document.querySelector("#status")?.textContent || "");
}

/**
 * Page side: the page's own readiness sentence, before any folder exists.
 * The open waits for this first, because the series sentence cannot appear
 * before a folder is supplied and waiting for it first deadlocks before the
 * file input.
 */
function videoReadyPredicate() {
  return /Choose Synthetic study or Folder\./.test(
    document.querySelector("#status")?.textContent || "",
  );
}

/** Page side: the physical commit watermark of everything presented so far. */
function videoCommitWatermark() {
  return window.__videoBench ? window.__videoBench.commitSequence : 0;
}

/** Page side: a physical commit past the watermark the new opening must
 * move. Listing alone is not the physical-first-frame endpoint, and a
 * retained frame from an earlier opening never satisfies this. */
function videoCommitAfterPredicate(mark) {
  const state = window.__videoBench;
  return Boolean(state) && state.commitSequence > mark;
}

/** The sha256 of a file, streamed, for the binary provenance record. */
async function fileDigest(path) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest("hex");
}

/**
 * Fold one clip's raw observations into its detail block. Pure, so the
 * controls can run it against labelled observations and a wrong observation
 * cannot become a figure.
 */
export function foldClipSession({ workload, firstFrames, cine, seeks, rss, decode30 }) {
  const firstValid = firstFrames.filter((row) =>
    row.identity === 0 && Number.isFinite(row.first_frame_ms) && row.first_frame_ms >= 0);
  const firstInvalid = firstFrames.length - firstValid.length;
  const first = firstValid.length > 0
    ? { median_ms: median(firstValid.map((row) => row.first_frame_ms)), samples: firstFrames }
    : { median_ms: null, samples: firstFrames };
  const cineResult = cine.failure === null
    ? foldVideoCine(
      cine.samples.map((row) => ({ at: row.at, identity: row.identity })),
      cine.startedAt, cine.endedAt, workload.rate,
    )
    : {
      status: "unavailable", reason: cine.failure,
      presented_changes: null, presented_fps: null, stream_fps: workload.rate,
    };
  const lateSamples = cine.samples.filter((row) => row.late).length;
  const seekResult = foldVideoSeeks(seeks);
  return {
    first_frame: { ...first, invalid_samples: firstInvalid, declared_samples: firstFrames.length },
    cine: { ...cineResult, expected_rate: workload.rate, late_signal_samples: lateSamples },
    seeks: seekResult,
    rss,
    decode30,
  };
}

/**
 * The default services. Every one is replaced by a labelled fake in the
 * controls, and none of them runs during a test.
 */
function defaultServices() {
  const io = {
    stat: (path) => stat(path),
    read: (path) => readFile(path, "utf8"),
    digest: fileDigest,
  };
  return {
    io,
    fixture: (root, workloadId) => ensureVideoFixture(root, workloadId, {
      io,
      generate: async (out, id) => {
        const { command, args } = videoFixtureCommand(id, out);
        await exec(command, args, { cwd: repoPath(), maxBuffer: 8 * 1024 * 1024 });
      },
    }),
    binary: (build) => ensureReleaseBinary(build),
    startViewer,
    stopViewer,
    reportedBuild,
    launchBrowser: async () => {
      const { chromium } = await import("playwright");
      const browser = await chromium.launch({
        channel: "chrome", headless: true,
        args: ["--force-device-scale-factor=1"],
      });
      return { browser, version: browser.version(), channel: "chrome" };
    },
    sampler: startVideoRss,
    browserRootPid: (browser) => browserRootPid(browser),
    probe: (page) => attachDecodeProbe(page),
    setFolderInput: (page, dir) => page.locator("#folder").setInputFiles(dir),
  };
}

/**
 * Close an owned page. A close refusal is returned, so a caller can
 * invalidate its own observations over a leaked page instead of reporting a
 * figure over it, without masking a primary failure it already carries.
 */
async function closePageOf(page) {
  try {
    await page.close();
    return null;
  } catch (error) {
    return new Error(
      `a video session page could not be closed: ${String(error?.message ?? error)}`,
    );
  }
}

/**
 * One clip's whole observation session. Every page the clip opens installs
 * the commit observer and the identity reader before navigation, opens in
 * the page's own order (readiness, then folder, then listing, then the first
 * physical commit past the pre-input watermark), and the sampler stops even
 * when an observation throws.
 */
export async function measureClip(clip, context, services) {
  const { browser, server, outDir, seekIndices } = context;
  const staged = join(outDir, `video-folder-${clip.workload}`);
  await rm(staged, { recursive: true, force: true });
  await mkdir(staged, { recursive: true });
  await copyFile(clip.dicomPath, join(staged, `video_${clip.workload}.dcm`));

  const openVideoPage = async () => {
    const page = await browser.newPage({
      viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1,
    });
    page.setDefaultTimeout(180000);
    await page.addInitScript(observeVideoPage);
    await page.addInitScript(videoInstallScript(
      presentedVideoIdentity.toString(), videoReadIdentity.toString(),
    ));
    await page.goto(server.url);
    // The page's own initial readiness, before any folder: the series
    // sentence does not exist yet, so waiting for it here would deadlock
    // before the file input.
    await page.waitForFunction(videoReadyPredicate);
    // The watermark the new opening must move past, so a retained frame
    // from an earlier opening can never satisfy this one.
    const watermark = await page.evaluate(videoCommitWatermark);
    await services.setFolderInput(page, staged);
    await page.waitForFunction(videoListedPredicate);
    await page.waitForFunction(videoCommitAfterPredicate, watermark);
    return page;
  };

  const firstFrames = [];
  let cine = null;
  let seeks = null;
  let decode30 = null;
  let rss = null;
  const sampler = services.sampler(browser, server.pid, { rootPid: await services.browserRootPid(browser) });
  try {
    for (let index = 0; index < FIRST_FRAME_SAMPLES; index += 1) {
      const page = await openVideoPage();
      let readFailure = null;
      try {
        firstFrames.push(await page.evaluate(videoFirstFrameSample));
      } catch (error) {
        readFailure = error;
      }
      // A page that cannot be closed invalidates the samples taken over it.
      const closed = await closePageOf(page);
      if (readFailure !== null) throw readFailure;
      if (closed !== null) throw closed;
    }

    const page = await openVideoPage();
    let probe = null;
    let sessionFailure = null;
    try {
      probe = await services.probe(page);
      // Warm the picture once, so cine and the seeks observe a presented
      // frame and their clocks do not include the folder open.
      await page.evaluate(videoFirstFrameSample);
      cine = await page.evaluate(videoCineSampleRun, CINE_MS);
      seeks = await page.evaluate(videoSeekBattery, { indices: seekIndices, timeoutMs: SEEK_TIMEOUT_MS });
      // The producer scopes that exist before the repetitions belong to the
      // warm-up. A repetition's counts bind only to a scope started after
      // that repetition's own release.
      let seenScopes = (await probe.countsByScope()).scopes.length;
      const repetitions = [];
      for (let index = 0; index < DECODE_REPETITIONS; index += 1) {
        const observation = await page.evaluate(
          videoDecode30, { target: DECODE_TARGET, timeoutMs: SEEK_TIMEOUT_MS },
        );
        const report = await probe.countsByScope();
        const fresh = report.scopes.length > seenScopes ? report.scopes.at(-1) : null;
        seenScopes = Math.max(seenScopes, report.scopes.length);
        repetitions.push({
          ...observation,
          counts: fresh?.counts ?? null,
          scope_index: fresh?.index ?? null,
          fold: observation.available === false
            ? { status: "unavailable", reason: observation.reason, inputs: null, outputs: null }
            : foldDecode30({
              counts: fresh?.counts ?? null,
              presentedIdentity: observation.observed,
              elapsedMs: observation.elapsed_ms,
              freshScope: fresh !== null,
              newCommit: observation.fresh_commit === true,
            }),
        });
      }
      // The repetition rows travel with the trial: each repetition's own
      // observation, its bound counts and its verdict are detail.
      decode30 = { repetitions: repetitions.length, rows: repetitions, ...foldDecode30Trial(repetitions) };
    } catch (error) {
      sessionFailure = error;
    }
    let cleanupFailure = null;
    try {
      const closed = await closePageOf(page);
      if (closed !== null) cleanupFailure = closed;
    } finally {
      try {
        await probe?.dispose?.();
      } catch (error) {
        cleanupFailure = cleanupFailure ?? new Error(
          `the video decode probe could not be disposed: ${String(error?.message ?? error)}`,
        );
      }
    }
    if (sessionFailure !== null) throw sessionFailure;
    if (cleanupFailure !== null) throw cleanupFailure;
  } finally {
    rss = await sampler.stop();
  }

  return foldClipSession({
    workload: clip.gold, firstFrames, cine, seeks, rss, decode30,
  });
}

/**
 * The subject's run. The value is the median of the HD clip's first-frame
 * samples. Every other figure is detail. A clip whose fixture refuses, a
 * browser that will not launch, a viewer that does not report release, an
 * RSS sampler that could not read the owned family, or a session whose
 * observation throws all make the run unavailable through the harness's
 * runner_failed state, never a partial number.
 */
export async function run(options, services = defaultServices()) {
  const outDir = options.outDir;
  const build = options.build;
  const binary = await services.binary(build);
  const binarySha256 = await fileDigest(binary);
  const fixtures = {};
  for (const workloadId of VIDEO_WORKLOAD_IDS) {
    fixtures[workloadId] = await services.fixture(outDir, workloadId);
  }

  const details = {};
  let value = null;
  for (const workloadId of VIDEO_WORKLOAD_IDS) {
    const clip = fixtures[workloadId];
    const server = await services.startViewer(binary);
    let browser = null;
    let primaryFailed = false;
    let primaryError;
    try {
      const reported = await services.reportedBuild(server.url);
      if (reported !== "release") {
        throw new Error(`the video subject requires a release viewer, got ${reported}`);
      }
      const launched = await services.launchBrowser();
      browser = launched.browser;
      const seekIndices = videoSeekIndices(clip.gold.frames);
      const detail = await measureClip(clip, { browser, server, outDir, seekIndices }, services);
      const rendererPage = await browser.newPage();
      let rendererFailed = false;
      let rendererError;
      try {
        detail.renderer = await rendererPage.evaluate(browserRendererScript());
      } catch (error) {
        rendererFailed = true;
        rendererError = error;
      }
      const rendererCloseProblem = await closePageOf(rendererPage);
      if (rendererFailed) {
        if (rendererCloseProblem !== null) console.error("the video renderer page cleanup also failed");
        throw rendererError;
      }
      if (rendererCloseProblem !== null) throw rendererCloseProblem;
      details[workloadId] = {
        workload: workloadId,
        identity: clip.identity,
        stream_rate: clip.gold.rate,
        frames: clip.gold.frames,
        gop: clip.gold.gop,
        browser_version: launched.version,
        browser_channel: launched.channel,
        ...detail,
      };
      if (workloadId === "hd") {
        if (detail.first_frame.median_ms === null) {
          throw new Error("no HD clip first-frame sample presented identity 0, so the subject has no value");
        }
        value = detail.first_frame.median_ms;
      }
    } catch (error) {
      primaryFailed = true;
      primaryError = error;
    }
    const cleanup = await Promise.allSettled([
      Promise.resolve().then(() => browser?.close()),
      Promise.resolve().then(() => services.stopViewer(server.child)),
    ]);
    const failures = cleanup.filter(result => result.status === "rejected").map(result => result.reason);
    if (primaryFailed) {
      if (failures.length > 0) console.error("the video subject cleanup also failed");
      throw primaryError;
    }
    if (failures.length === 1) throw failures[0];
    if (failures.length > 1) throw new AggregateError(failures, "owned video subject cleanup failed");
  }

  return {
    value,
    detail: {
      profile: "release",
      binary_sha256: binarySha256,
      // The sampled RSS window of each clip covers this run's own trials
      // only. It is a sampling window, never a whole-lifetime high-water
      // mark, and the sample count travels with it.
      clips: details,
      hardware_decode_claim: "none",
      deferred: "measurements are taken only by an authorized acquisition run",
    },
    instrument: {
      chromium: details.hd?.browser_version ?? null,
      channel: details.hd?.browser_channel ?? "chrome",
    },
  };
}
