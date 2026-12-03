import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, writeFile, rm } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";

import {
  foldClipSession,
  run,
  FIRST_FRAME_SAMPLES,
  DECODE_REPETITIONS,
} from "../src/runners/viewer_video_playback.mjs";
import { coldSeekCounts } from "./helpers/decode_counts.mjs";

// Every service below is labelled injected data. No browser, no viewer
// process, no RSS reading and no fixture generation runs in these controls,
// and no result any of them returns is a measurement.

const WORKLOADS = {
  hd: { rate: 30, frames: 300, gop: 30 },
  sd: { rate: 25, frames: 250, gop: 30 },
};

const INITIAL_STATUS = "Choose Synthetic study or Folder.";

class Script {
  constructor() {
    this.firstIdentity = 0;
    this.firstFrameMs = 10;
    this.seekObservations = null;
    this.decodeCounts = () => coldSeekCounts();
    this.decodeObserved = 29;
    this.decode30Unavailable = null;
    this.decode30StartsFreshWorker = true;
    this.decodeProbeFails = false;
    this.decode30Calls = 0;
    this.pageCloseFails = false;
    this.rss = { sample_period_ms: 20, scope: "owned-browser-family-plus-native", sampled_peak_bytes: 1024, samples: [{ at_ms: 0, total_bytes: 1024 }] };
    this.cine = null;
    this.browserCloseFails = false;
    this.pages = [];
    this.initScripts = 0;
  }

  cineObservations() {
    if (this.cine) return this.cine;
    return {
      samples: [
        { at: -1, identity: 0, late: false },
        { at: 0, identity: 0, late: false },
        { at: 500, identity: 1, late: true },
        { at: 1000, identity: 2, late: false },
        { at: 10001, identity: 3, late: false },
      ],
      startedAt: 0,
      endedAt: 10001,
      failure: null,
    };
  }

  seekObservationsFor(frames) {
    if (this.seekObservations) return this.seekObservations;
    return Array.from({ length: 50 }, (_, n) => ({
      requested: n % frames, observed: n % frames, elapsed_ms: 5,
    }));
  }
}

class FakePage {
  constructor(script) {
    this.script = script;
    this.inits = [];
    this.waits = [];
    this.inputs = 0;
    this.coldSeeks = 0;
    this.closed = false;
    // The page's own lifecycle: the initial readiness sentence is up, no
    // series is listed and no physical commit has happened yet.
    this.status = INITIAL_STATUS;
    this.commitSequence = 0;
  }
  async addInitScript(fnOrString) { this.inits.push(typeof fnOrString === "string" ? fnOrString : fnOrString.name); }
  setDefaultTimeout() {}
  async goto() {}
  async waitForFunction(fn, arg) {
    this.waits.push({ name: fn.name, arg });
    if (fn.name === "videoReadyPredicate") {
      // The page's own initial sentence is up before any folder exists.
      if (this.status === INITIAL_STATUS) return null;
      throw new Error("labelled: the initial readiness sentence is gone");
    }
    if (fn.name === "videoListedPredicate") {
      if (!this.inputs) {
        throw new Error("labelled deadlock: the series sentence was awaited before any folder was supplied");
      }
      return null;
    }
    if (fn.name === "videoCommitAfterPredicate") {
      if (!this.inputs || !(this.commitSequence > arg)) {
        throw new Error("labelled deadlock: the first physical commit was awaited without a fresh opening");
      }
      return null;
    }
    throw new Error(`the fake page cannot wait for ${fn.name || "an anonymous predicate"}`);
  }
  locator(selector) {
    assert.equal(selector, "#folder");
    return { setInputFiles: async () => {
      this.inputs += 1;
      // The opened clip's first frame paints physically.
      this.status = "1 series.";
      this.commitSequence = 1;
    } };
  }
  async evaluate(fn, arg) {
    switch (fn.name) {
      case "videoFirstFrameSample":
        return { first_frame_ms: this.script.firstFrameMs, identity: this.script.firstIdentity, file_posts: 1 };
      case "videoCommitWatermark":
        return this.commitSequence;
      case "videoCineSampleRun":
        return this.script.cineObservations();
      case "videoSeekBattery":
        return this.script.seekObservationsFor(arg.indices.length === 50 ? 300 : 250);
      case "videoDecode30": {
        this.coldSeeks += 1;
        // A repetition that releases its cell starts a fresh worker.
        if (this.script.decode30StartsFreshWorker) this.script.decode30Calls += 1;
        if (this.script.decode30Unavailable !== null) {
          return {
            available: false, reason: this.script.decode30Unavailable,
            elapsed_ms: null, observed: -1, error: this.script.decode30Unavailable,
            fresh_commit: false, commit_sequence: null,
          };
        }
        return {
          available: true, elapsed_ms: 40, observed: this.script.decodeObserved,
          error: null, fresh_commit: true,
          commit_sequence: this.script.decode30Calls, release_watermark: 0,
        };
      }
      default:
        if (typeof fn === "string") return "labelled renderer";
        throw new Error(`the fake page cannot answer ${fn.name ?? "an anonymous evaluation"}`);
    }
  }
  on() {}
  workers() { return []; }
  async close() {
    this.closed = true;
    if (this.script.pageCloseFails || this.script.browserCloseFails) {
      throw new Error("labelled close refusal");
    }
  }
}

function fakeServices(script, root) {
  const pages = [];
  let disposedProbes = 0;
  return {
    io: {},
    fixture: async (outDir, workloadId) => {
      const dicomPath = join(root, `video_${workloadId}.dcm`);
      await writeFile(dicomPath, "synthetic");
      return {
        workload: workloadId,
        dicomPath,
        mp4Path: join(root, `video_${workloadId}.mp4`),
        gold: { ...WORKLOADS[workloadId] },
        identity: {
          clip_sha256: "a".repeat(64), gold_sha256: "b".repeat(64),
          dicom_sha256: "c".repeat(64), dicom_bytes: 9, generator: "labelled",
          generator_sha256: "d".repeat(64),
        },
      };
    },
    binary: async () => join(root, "labelled-viewer-binary"),
    startViewer: async () => ({ child: { labelled: true }, pid: 4242, url: "http://127.0.0.1:9/" }),
    stopViewer: async () => {},
    reportedBuild: async () => "release",
    launchBrowser: async () => ({
      browser: {
        version: () => "labelled-chrome",
        newPage: async () => { const page = new FakePage(script); pages.push(page); return page; },
        close: async () => { if (script.browserCloseFails) throw new Error("labelled close refusal"); },
      },
      version: "labelled-chrome",
      channel: "chrome",
    }),
    sampler: () => ({
      stop: async () => {
        if (script.rss === null) throw new Error("video RSS collection failed");
        return script.rss;
      },
    }),
    browserRootPid: async () => 4244,
    probe: (page) => {
      const before = script.decode30Calls;
      return {
        countsByScope: async () => ({
          scopes: Array.from(
            { length: script.decode30Calls - before },
            (_, index) => ({ index, counts: script.decodeCounts() }),
          ),
          failures: script.decodeProbeFails ? ["labelled worker to read"] : [],
        }),
        dispose: () => {
          assert.equal(page.closed, false);
          disposedProbes += 1;
        },
      };
    },
    setFolderInput: async (page, dir) => page.locator("#folder").setInputFiles(dir),
    disposedProbes: () => disposedProbes,
    pages,
  };
}

const CINE = {
  samples: [
    { at: -1, identity: 0, late: false },
    { at: 0, identity: 0, late: false },
    { at: 500, identity: 1, late: true },
    { at: 1000, identity: 2, late: false },
    { at: 10001, identity: 3, late: false },
  ],
  startedAt: 0,
  endedAt: 10001,
  failure: null,
};

test("foldClipSession turns valid observations into figures and a wrong frame into a named miss", () => {
  const firstFrames = Array.from({ length: FIRST_FRAME_SAMPLES }, (_, n) => ({
    first_frame_ms: 10 + n, identity: 0, file_posts: 1,
  }));
  const seeks = Array.from({ length: 50 }, (_, n) => ({ requested: n, observed: n, elapsed_ms: 50 - n }));
  const folded = foldClipSession({
    workload: { rate: 30 },
    firstFrames,
    cine: CINE,
    seeks,
    rss: { sample_period_ms: 20, sampled_peak_bytes: 1024, samples: [] },
    decode30: { status: "observed", median_ms: 40, repetitions: 5 },
  });
  assert.equal(folded.first_frame.median_ms, 12);
  assert.equal(folded.cine.presented_changes, 3);
  assert.equal(folded.cine.expected_rate, 30);
  assert.equal(folded.cine.late_signal_samples, 1);
  assert.equal(folded.seeks.status, "observed");
  assert.equal(folded.seeks.median_ms, 25.5);
  assert.equal(folded.decode30.status, "observed");
});

test("foldClipSession keeps an invalid first frame and a wrong seek identity out of the figures", () => {
  const firstFrames = [
    { first_frame_ms: 10, identity: 0, file_posts: 1 },
    { first_frame_ms: 99, identity: 7, file_posts: 1 },
  ];
  const seeks = Array.from({ length: 50 }, (_, n) => ({ requested: n, observed: n === 3 ? 9 : n, elapsed_ms: 5 }));
  const folded = foldClipSession({
    workload: { rate: 30 }, firstFrames, cine: CINE, seeks,
    rss: { sample_period_ms: 20, sampled_peak_bytes: 1024, samples: [] },
    decode30: { status: "unavailable", reason: "labelled", median_ms: null },
  });
  assert.equal(folded.first_frame.invalid_samples, 1);
  assert.equal(folded.first_frame.median_ms, 10);
  assert.equal(folded.seeks.status, "identity-miss");
  assert.equal(folded.seeks.median_ms, null);
  assert.equal(folded.seeks.misses[0].requested, 3);
  assert.equal(folded.seeks.misses[0].observed, 9);
});

test("the runner records the whole clip session with labelled services, and never a threshold", async () => {
  const root = await mkdtemp(join(tmpdir(), "ocelli-video-runner-"));
  try {
    await writeFile(join(root, "labelled-viewer-binary"), "binary");
    const script = new Script();
    script.cine = CINE;
    const services = fakeServices(script, root);
    const result = await run({ outDir: root, build: true }, services);
    assert.equal(result.value, script.firstFrameMs);
    assert.equal(result.detail.profile, "release");
    assert.equal(result.instrument.channel, "chrome");
    for (const workload of ["hd", "sd"]) {
      const clip = result.detail.clips[workload];
      assert.equal(clip.frames, WORKLOADS[workload].frames);
      assert.equal(clip.first_frame.declared_samples, FIRST_FRAME_SAMPLES);
      assert.equal(clip.cine.stream_fps, WORKLOADS[workload].rate);
      assert.equal(clip.seeks.status, "observed");
      assert.equal(clip.rss.sample_period_ms, 20);
      assert.equal(clip.decode30.status, "observed");
      assert.equal(clip.decode30.repetitions, DECODE_REPETITIONS);
      assert.equal(clip.identity.clip_sha256, "a".repeat(64));
      assert.equal(clip.identity.dicom_sha256, "c".repeat(64));
    }
    assert.equal(result.detail.hardware_decode_claim, "none");
    // Every repetition bound its counts to its own fresh worker scope.
    for (const repetition of result.detail.clips.hd.decode30.rows) {
      assert.equal(repetition.fold.status, "observed");
      assert.equal(repetition.scope_index, 0, "the only new worker on the fresh page");
      assert.notEqual(repetition.counts, null);
    }
    assert.equal(services.disposedProbes(), 2 * DECODE_REPETITIONS);
    const coldPages = services.pages.filter((page) => page.coldSeeks > 0);
    assert.equal(coldPages.length, 2 * DECODE_REPETITIONS);
    assert.ok(coldPages.every((page) => page.inputs === 1 && page.coldSeeks === 1),
      "each repetition posted the clip on a fresh page");
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("the open waits for the page's readiness before the folder, then requires the first physical commit", async () => {
  const root = await mkdtemp(join(tmpdir(), "ocelli-video-runner-"));
  try {
    await writeFile(join(root, "labelled-viewer-binary"), "binary");
    const script = new Script();
    script.cine = CINE;
    const services = fakeServices(script, root);
    await run({ outDir: root, build: true }, services);
    const page = services.pages[0];
    assert.deepEqual(page.waits.map((wait) => wait.name), [
      "videoReadyPredicate", "videoListedPredicate", "videoCommitAfterPredicate",
    ]);
    assert.equal(page.waits[0].arg, undefined, "readiness needs no folder");
    assert.equal(page.waits[2].arg, 0, "the commit wait carries the pre-input watermark");
    assert.equal(page.inputs, 1, "the folder was supplied between readiness and the listing");
    // The former open waited for the series sentence before supplying the
    // folder, which deadlocks the real page: on a page with no folder yet
    // the fake refuses that order by name, so the wrong branch can never
    // pass this control silently.
    const videoListedPredicate = () => true;
    const untouched = new FakePage(script);
    await assert.rejects(
      untouched.waitForFunction(videoListedPredicate),
      /awaited before any folder was supplied/,
    );
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("a wrong presented first frame is a refusal, never the subject's value", async () => {
  const root = await mkdtemp(join(tmpdir(), "ocelli-video-runner-"));
  try {
    await writeFile(join(root, "labelled-viewer-binary"), "binary");
    const script = new Script();
    script.cine = CINE;
    script.firstIdentity = 5;
    await assert.rejects(
      run({ outDir: root, build: true }, fakeServices(script, root)),
      /no HD clip first-frame sample presented identity 0/,
    );
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("a seek battery that presents the wrong physical frames records misses with their cause", async () => {
  const root = await mkdtemp(join(tmpdir(), "ocelli-video-runner-"));
  try {
    await writeFile(join(root, "labelled-viewer-binary"), "binary");
    const script = new Script();
    script.cine = CINE;
    script.seekObservations = Array.from({ length: 50 }, (_, n) => ({
      requested: n % 300, observed: n % 300 === 4 ? 40 : n % 300, elapsed_ms: 5,
    }));
    const result = await run({ outDir: root, build: true }, fakeServices(script, root));
    const seeks = result.detail.clips.hd.seeks;
    assert.equal(seeks.status, "identity-miss");
    assert.equal(seeks.misses[0].requested, 4);
    assert.equal(seeks.misses[0].observed, 40);
    assert.equal(seeks.misses[0].reason, "presented-frame-mismatch");
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("a decode-30 repetition without the exact count is an unavailable cause, and no median appears", async () => {
  const root = await mkdtemp(join(tmpdir(), "ocelli-video-runner-"));
  try {
    await writeFile(join(root, "labelled-viewer-binary"), "binary");
    const script = new Script();
    script.cine = CINE;
    script.decodeCounts = () => {
      const counts = coldSeekCounts();
      counts.decode_calls.pop();
      return counts;
    };
    const result = await run({ outDir: root, build: true }, fakeServices(script, root));
    const decode30 = result.detail.clips.hd.decode30;
    assert.equal(decode30.status, "unavailable");
    assert.equal(decode30.median_ms, null);
    assert.match(decode30.reason, /30 inputs/);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("a repetition the page cannot establish is unavailable with the page's own cause", async () => {
  const root = await mkdtemp(join(tmpdir(), "ocelli-video-runner-"));
  try {
    await writeFile(join(root, "labelled-viewer-binary"), "binary");
    const script = new Script();
    script.cine = CINE;
    script.decode30Unavailable = "labelled: the page exposes no video cell client";
    script.decode30StartsFreshWorker = false;
    const result = await run({ outDir: root, build: true }, fakeServices(script, root));
    const decode30 = result.detail.clips.hd.decode30;
    assert.equal(decode30.status, "unavailable");
    assert.equal(decode30.median_ms, null);
    assert.match(decode30.reason, /no video cell client/);
    assert.equal(decode30.rows[0].counts, null, "no counts are attributed to an unestablished repetition");
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("a probe read failure cannot publish a cold-seek figure from its counts", async () => {
  const root = await mkdtemp(join(tmpdir(), "ocelli-video-runner-"));
  try {
    await writeFile(join(root, "labelled-viewer-binary"), "binary");
    const script = new Script();
    script.cine = CINE;
    script.decodeProbeFails = true;
    const result = await run({ outDir: root, build: true }, fakeServices(script, root));
    const cold = result.detail.clips.hd.decode30;
    assert.equal(cold.status, "unavailable");
    assert.equal(cold.median_ms, null);
    assert.match(cold.reason, /worker probe failed/);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("counts are refused when no repetition started a fresh worker scope", async () => {
  const root = await mkdtemp(join(tmpdir(), "ocelli-video-runner-"));
  try {
    await writeFile(join(root, "labelled-viewer-binary"), "binary");
    const script = new Script();
    script.cine = CINE;
    script.decode30StartsFreshWorker = false;
    const result = await run({ outDir: root, build: true }, fakeServices(script, root));
    const decode30 = result.detail.clips.hd.decode30;
    assert.equal(decode30.status, "unavailable");
    assert.equal(decode30.median_ms, null);
    assert.match(decode30.reason, /fresh worker scope/);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("a missing owned process refuses the run instead of a smaller peak", async () => {
  const root = await mkdtemp(join(tmpdir(), "ocelli-video-runner-"));
  try {
    await writeFile(join(root, "labelled-viewer-binary"), "binary");
    const script = new Script();
    script.cine = CINE;
    script.rss = null;
    await assert.rejects(
      run({ outDir: root, build: true }, fakeServices(script, root)),
      /video RSS collection failed/,
    );
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("a cleanup refusal fails the run rather than reporting a figure over leaked resources", async () => {
  const root = await mkdtemp(join(tmpdir(), "ocelli-video-runner-"));
  try {
    await writeFile(join(root, "labelled-viewer-binary"), "binary");
    const script = new Script();
    script.cine = CINE;
    script.browserCloseFails = true;
    await assert.rejects(
      run({ outDir: root, build: true }, fakeServices(script, root)),
      /labelled close refusal/,
    );
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("a page that cannot be closed inside the sampling loop invalidates its green observations", async () => {
  const root = await mkdtemp(join(tmpdir(), "ocelli-video-runner-"));
  try {
    await writeFile(join(root, "labelled-viewer-binary"), "binary");
    const script = new Script();
    script.cine = CINE;
    script.pageCloseFails = true;
    await assert.rejects(
      run({ outDir: root, build: true }, fakeServices(script, root)),
      /page could not be closed/,
    );
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("a viewer that does not report release is refused before any page opens", async () => {
  const root = await mkdtemp(join(tmpdir(), "ocelli-video-runner-"));
  try {
    await writeFile(join(root, "labelled-viewer-binary"), "binary");
    const script = new Script();
    script.cine = CINE;
    const services = fakeServices(script, root);
    services.reportedBuild = async () => "debug";
    await assert.rejects(
      run({ outDir: root, build: true }, services),
      /requires a release viewer/,
    );
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
