// Labelled CPU compositions only. No browser, process or sampler is acquired.
import { test } from "node:test";
import assert from "node:assert/strict";
import vm from "node:vm";
import { mkdtemp, writeFile, rm } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { run } from "../src/runners/viewer_video_playback.mjs";
import { attachDecodeProbe } from "../src/video_playback_decode.mjs";
import { openClipFirstFrame } from "../src/comparison_video.mjs";
import { videoInstallScript, videoReadIdentity } from "../src/video_playback_page.mjs";
import { presentedVideoIdentity } from "../src/video_playback_metrics.mjs";

class LabelledPage {
  constructor() {
    this.state = { filePosts: [], commits: [], commitSequence: 0 };
    this.status = "Choose Synthetic study or Folder.";
    this.pending = null;
    this.now = 0;
    this.identity = 0;
    this.realm = vm.createContext({
      window: { __videoBench: this.state, __videoReadIdentity: () => this.identity },
      document: { querySelector: () => ({ textContent: this.status }) },
      performance: { now: () => this.now },
    });
    // Execute the actual installed script, then supply only the labelled
    // physical-pixel read. The installed first-frame helper remains actual.
    vm.runInContext(videoInstallScript(presentedVideoIdentity.toString(), videoReadIdentity.toString()), this.realm);
    this.realm.window.__videoReadIdentity = () => this.identity;
  }
  on() {}
  off() {}
  setDefaultTimeout() {}
  async addInitScript() {}
  async goto() {}
  locator() { return { setInputFiles: async () => {
    this.now += 100;
    this.state.filePosts.push({ at: this.now });
    this.status = "1 series.";
    this.pending = () => {
      this.now += this.state.filePosts.length === 1 ? 10 : 35;
      this.state.commitSequence += 1;
      this.state.commits.push({ sequence: this.state.commitSequence, at: this.now });
      this.identity = this.state.filePosts.length - 1;
      this.pending = null;
    };
  } }; }
  async waitForFunction(fn, arg) {
    this.realm.arg = arg;
    const evaluate = () => vm.runInContext(`(${fn.toString()})(arg)`, this.realm);
    if (evaluate()) return;
    await Promise.resolve();
    if (evaluate()) return;
    if (this.pending) this.pending();
    assert.ok(evaluate(), "the actual predicate must become true after the held physical commit");
  }
  async evaluate(fn, arg) {
    if (typeof fn === "string") return "labelled renderer";
    if (fn.name === "videoCineSampleRun") return { samples: [], startedAt: 0, endedAt: 10000, failure: null };
    if (fn.name === "videoSeekBattery") return arg.indices.map((requested) => ({ requested, observed: requested, elapsed_ms: 1 }));
    if (fn.name === "videoDecode30") return { available: false, reason: "labelled no worker", observed: -1 };
    this.realm.arg = arg;
    return vm.runInContext(`(${fn.toString()})(arg)`, this.realm);
  }
  async close() {}
}

async function subjectCase(body) {
  const root = await mkdtemp(join(tmpdir(), "ocelli-video-composition-"));
  try {
    const binary = join(root, "labelled-binary");
    await writeFile(binary, "labelled fake binary");
    const dicom = join(root, "labelled-input");
    await writeFile(dicom, "labelled fake input");
    const calls = { browser: 0, native: 0 };
    const services = {
      binary: async () => binary,
      fixture: async (_out, workload) => ({ workload, dicomPath: dicom, gold: { frames: 300, rate: 30, gop: 30 }, identity: {} }),
      startViewer: async () => ({ child: {}, pid: 1, url: "http://labelled.invalid" }),
      stopViewer: async () => { calls.native += 1; },
      reportedBuild: async () => "release",
      launchBrowser: async () => ({ browser: { newPage: async () => new LabelledPage(), close: async () => { calls.browser += 1; } }, version: "labelled", channel: "chrome" }),
      sampler: () => ({ stop: async () => ({ sampled_peak_bytes: 1, samples: [] }) }),
      browserRootPid: async () => 4245,
      probe: () => ({ countsByScope: async () => ({ scopes: [], failures: [] }), dispose() {} }),
      setFolderInput: async (page) => page.locator().setInputFiles(),
    };
    await body({ services, calls, options: { outDir: root, build: "release" } });
  } finally { await rm(root, { recursive: true, force: true }); }
}

test("CPU the actual async decode probe composes with subject orchestration", async () => {
  await subjectCase(async ({ services, calls, options }) => {
    services.probe = attachDecodeProbe;
    const result = await run(options, services);
    assert.equal(result.detail.clips.hd.decode30.status, "unavailable");
    assert.equal(calls.native, 2);
  });
});

test("CPU browser close refusal still attempts native cleanup", async () => {
  await subjectCase(async ({ services, calls, options }) => {
    services.launchBrowser = async () => ({ browser: { newPage: async () => new LabelledPage(), close: async () => { calls.browser += 1; throw new Error("labelled browser cleanup"); } } });
    await assert.rejects(run(options, services), /labelled browser cleanup/);
    assert.equal(calls.browser, 1);
    assert.equal(calls.native, 1);
  });
});

test("CPU native stop refusal invalidates otherwise green subject", async () => {
  await subjectCase(async ({ services, calls, options }) => {
    services.stopViewer = async () => { calls.native += 1; throw new Error("labelled native cleanup"); };
    await assert.rejects(run(options, services), /labelled native cleanup/);
    assert.equal(calls.browser, 1);
    assert.equal(calls.native, 1);
  });
});

test("CPU primary failure survives a native cleanup failure", async () => {
  await subjectCase(async ({ services, calls, options }) => {
    const primary = new Error("labelled primary failure");
    services.reportedBuild = async () => { throw primary; };
    services.stopViewer = async () => { calls.native += 1; throw new Error("labelled secondary cleanup"); };
    await assert.rejects(run(options, services), (error) => error === primary);
    assert.equal(calls.native, 1);
  });
});

test("CPU comparison waits beyond listing for its first physical commit", async () => {
  const page = new LabelledPage();
  const first = await openClipFirstFrame({ side: "ocelli", page }, { folder: "labelled" });
  assert.equal(first.first_frame_ms, 10);
  assert.equal(first.identity, 0);
  assert.equal(page.pending, null);
});

test("CPU second comparison opening cannot reuse the preceding post or commit", async () => {
  const page = new LabelledPage();
  await page.locator().setInputFiles();
  page.pending();
  const second = await openClipFirstFrame({ side: "ocelli", page }, { folder: "labelled second" });
  assert.equal(second.first_frame_ms, 35);
  assert.equal(second.identity, 1);
  assert.equal(page.state.commitSequence, 2);
  assert.equal(page.pending, null);
});
