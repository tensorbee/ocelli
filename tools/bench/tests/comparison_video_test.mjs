import { test } from "node:test";
import assert from "node:assert/strict";
import { readFile, writeFile, mkdir, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { runInNewContext } from "node:vm";

import { parseArgs } from "../run.mjs";
import {
  collectPreparedVideoComparison,
  launchVideoSide,
  loadVideoComparison,
  openClipFirstFrame,
  readVideoComparisonInput,
  renderVideoSummary,
  videoCornerstoneCineRun,
  VIDEO_ARCHITECTURE,
  VIDEO_NATIVE_ARCHITECTURE,
  VIDEO_METRIC_IDS,
  VIDEO_METRIC_UNITS,
  VIDEO_NOT_SHOWN,
  videoWorkloadId,
  VIDEO_WORKLOAD_LABELS,
} from "../src/comparison_video.mjs";
import { runComparison } from "../src/comparison_run.mjs";
import { presentedVideoIdentity, foldVideoCine } from "../src/video_playback_metrics.mjs";
import { videoInstallScript, videoReadIdentity } from "../src/video_playback_page.mjs";
import { VIDEO_WORKLOADS } from "../src/video_playback_fixture.mjs";

const tracked = async () => readFile(new URL("../comparison_video.json", import.meta.url), "utf8");

test("the tracked comparison_video.json matches the code's vocabulary exactly", async () => {
  const definition = loadVideoComparison(await tracked());
  assert.deepEqual(definition.sides, ["ocelli", "cornerstone"]);
  assert.deepEqual(definition.metrics.map((metric) => metric.id), VIDEO_METRIC_IDS);
  for (const metric of definition.metrics) {
    assert.equal(metric.mirrors, "viewer.video_playback");
    assert.equal(metric.unit, VIDEO_METRIC_UNITS[metric.id]);
  }
});

test("definitions that drift from the code are refused, not half-honoured", async () => {
  const base = JSON.parse(await tracked());
  const cases = [
    ["unit", (text) => {
      const parsed = JSON.parse(text);
      parsed.metrics[0].unit = "seconds";
      return JSON.stringify(parsed);
    }, /unit is/],
    ["mirror", (text) => {
      const parsed = JSON.parse(text);
      parsed.metrics[1].mirrors = "viewer.open";
      return JSON.stringify(parsed);
    }, /mirror/],
    ["workload rule", (text) => {
      const parsed = JSON.parse(text);
      parsed.workloads[0].rule = "a different clip";
      return JSON.stringify(parsed);
    }, /rule sentences/],
    ["extra metric", (text) => {
      const parsed = JSON.parse(text);
      parsed.metrics.push({ ...parsed.metrics[0], id: "extra" });
      return JSON.stringify(parsed);
    }, /exactly the metrics/],
    ["unavailable without reason", (text) => {
      const parsed = JSON.parse(text);
      parsed.metrics[0].cold = { state: "unavailable" };
      return JSON.stringify(parsed);
    }, /names no reason/],
    ["one side", (text) => {
      const parsed = JSON.parse(text);
      parsed.sides = ["ocelli"];
      return JSON.stringify(parsed);
    }, /two sides/],
  ];
  const text = JSON.stringify(base);
  for (const [name, mutate, expectation] of cases) {
    assert.throws(() => loadVideoComparison(mutate(text)), expectation, name);
  }
  assert.throws(() => loadVideoComparison("not json"), /not valid JSON/);
});

test("the video workload labels map to the corpus producer's workload ids", () => {
  assert.deepEqual(VIDEO_WORKLOAD_LABELS, ["video-hd", "video-sd"]);
  assert.equal(videoWorkloadId("video-hd"), "hd");
  assert.equal(videoWorkloadId("video-sd"), "sd");
  assert.throws(() => videoWorkloadId("video-uhd"), /unknown video workload label/);
});

test("the comparison validates both fixtures and combines only their digests", async () => {
  const gold = (workload) => {
    const definition = VIDEO_WORKLOADS[workload];
    return JSON.stringify({
      workload,
      ...definition,
      codec: "h264", profile: "High", level: "4.1", container: "mp4",
      ffmpeg: "labelled",
      clip_sha256: workload === "hd" ? "a".repeat(64) : "b".repeat(64),
      dicom_sha256: workload === "hd" ? "c".repeat(64) : "d".repeat(64),
      observed: {
        frames: definition.frames,
        random_access: Array.from({ length: Math.ceil(definition.frames / definition.gop) }, (_, n) => n * definition.gop),
      },
      decoded_frames: Array.from({ length: definition.frames }, (_, n) => ({
        n, identity: n, y: "a".repeat(64), cb: "b".repeat(64), cr: "c".repeat(64),
      })),
    });
  };
  const files = {};
  for (const workload of ["hd", "sd"]) {
    files[`root/stream/video_${workload}_gold.json`] = gold(workload);
    files[`root/stream/video_${workload}.mp4#digest`] = workload === "hd" ? "a".repeat(64) : "b".repeat(64);
    files[`root/stream/video_${workload}.mp4`] = "mp4";
    files[`root/dicom/video_${workload}.dcm`] = "dicom";
    files[`root/dicom/video_${workload}.dcm#digest`] = workload === "hd" ? "c".repeat(64) : "d".repeat(64);
  }
  const io = {
    stat: async (path) => {
      if (!(path in files)) throw new Error(`absent ${path}`);
      return { size: 1 };
    },
    read: async (path) => {
      if (!(path in files)) throw new Error(`absent ${path}`);
      return files[path];
    },
    digest: async (path) => files[`${path}#digest`],
  };
  const input = await readVideoComparisonInput("root", io);
  assert.equal(input.fixtures.hd.gold.rate, 30);
  assert.equal(input.fixtures.sd.gold.rate, 25);
  assert.match(input.identity, /^[a-f0-9]{64}$/);
  // A missing sd fixture refuses the whole input: one clip's absence is not
  // a comparison over the other clip alone.
  const incomplete = { ...io, read: async (path) => {
    if (path.includes("video_sd_gold")) throw new Error("absent");
    return files[path];
  } };
  await assert.rejects(readVideoComparisonInput("root", incomplete), /no gold record/);
});

test("the record renderer states the architecture, the no-threshold rule and every miss with its cause", () => {
  const definition = {
    metrics: [
      { id: "first_frame", unit: "ms", n: 1, workloads: ["video-hd"] },
    ],
  };
  const record = {
    architecture: VIDEO_ARCHITECTURE,
    not_shown: VIDEO_NOT_SHOWN,
    summary: {
      ocelli: { first_frame: { "video-hd": { state: "measured", n: 1, median: 12 } } },
      cornerstone: { first_frame: { "video-hd": { state: "invalid", n: 0 } } },
    },
    misses: [{ metric: "first_frame", workload: "video-hd", side: "cornerstone", cause: "the video element never painted" }],
  };
  const text = renderVideoSummary(record, definition);
  assert.ok(text.includes(VIDEO_ARCHITECTURE));
  assert.ok(text.includes("No threshold applies"));
  assert.ok(text.includes("first_frame video-hd cornerstone: the video element never painted"));
  assert.ok(text.includes(VIDEO_NOT_SHOWN[5]));
});

test("the cornerstone cine page function reads canvas identities and never currentTime", () => {
  assert.doesNotThrow(() => new Function(`return (${videoCornerstoneCineRun.toString()});`));
  const source = videoCornerstoneCineRun.toString();
  assert.ok(source.includes("presentedIdentity"));
  assert.ok(!source.includes("currentTime"), "the comparison must never trust currentTime");
});

test("collectPreparedVideoComparison alternates sides, keeps misses with causes, and closes actors", async () => {
  // A labelled fake context with injected page measures. No browser, no
  // viewer and no fixture bytes take part, and nothing here is a measurement.
  const definition = loadVideoComparison(await tracked());
  const input = {
    identity: "c".repeat(64),
    fixtures: {
      hd: { gold: { rate: 30, frames: 300 } },
      sd: { gold: { rate: 25, frames: 250 } },
    },
  };
  const context = {
    origin: "http://127.0.0.1:9/",
    dicomFolders: { hd: "/labelled/hd", sd: "/labelled/sd" },
    mp4Urls: { hd: "http://labelled/hd.mp4", sd: "http://labelled/sd.mp4" },
  };
  let launches = 0, closes = 0, cineRuns = 0, seekRuns = 0, sessions = 0;
  const openSides = [];
  const actor = (side) => ({ side, close: async () => { closes += 1; } });
  const services = {
    launchSide: async (side) => { launches += 1; openSides.push(side); return actor(side); },
    openClip: async (opened, request) => {
      assert.ok(request.mp4Url.startsWith("http://labelled/"));
      return { first_frame_ms: 10, identity: 0,
        producer: opened.side === "ocelli" ? "native" : undefined };
    },
    cine: async () => {
      cineRuns += 1;
      // One labelled cine whose window is short: a wrong observation is an
      // unavailable cause, never a presented rate.
      return cineRuns === 1
        ? { samples: [{ at: 0, identity: 0 }], startedAt: 0, endedAt: 10001, failure: null }
        : { samples: [], startedAt: 0, endedAt: 5, failure: "labelled cine fault" };
    },
    seeks: async (opened) => {
      seekRuns += 1;
      // One labelled miss on the cornerstone side: a wrong physical frame
      // is recorded with its cause, never folded into a faster median.
      return Array.from({ length: 50 }, (_, n) => ({
        requested: n, observed: opened.side === "cornerstone" && n === 4 ? 40 : n,
        elapsed_ms: 5,
      }));
    },
    memorySession: async () => {
      sessions += 1;
      return { state: "measured", sample_period_ms: 20, sampled_peak_bytes: 1024, samples: [] };
    },
  };
  const collected = await collectPreparedVideoComparison(input, context, definition, services);
  assert.equal(collected.record.format, "ocelli-video-comparison-1");
  assert.equal(collected.record.input_identity, "c".repeat(64));
  assert.equal(collected.record.hardware_decode_claim, "none");
  assert.equal(collected.record.architecture, VIDEO_NATIVE_ARCHITECTURE);
  assert.ok(collected.text.includes(VIDEO_NATIVE_ARCHITECTURE));
  assert.ok(collected.record.trials.some(row => row.side === "ocelli" && row.producer === "native"));
  assert.equal(collected.record.browser.channel, "chrome");
  // Injected actors report no version, so the record says so rather than
  // inventing one.
  assert.equal(collected.record.browser.versions.ocelli, null);
  // first_frame launches five fresh actors per side per clip, and the warm
  // metrics launch two retained actors per clip. Every actor is closed.
  assert.equal(launches, 5 * 2 * 2 + 2 * 2 + 2 * 2);
  assert.equal(closes, launches);
  assert.ok(cineRuns >= 1);
  assert.ok(seekRuns >= 1);
  // N is per side: three memory sessions for each side, never three in
  // total shared between them.
  assert.equal(sessions, 6);
  assert.equal(collected.record.sessions.filter((row) => row.side === "ocelli").length, 3);
  assert.equal(collected.record.sessions.filter((row) => row.side === "cornerstone").length, 3);
  const identityMiss = collected.record.misses.find((miss) =>
    miss.metric === "frame_identity" && miss.side === "cornerstone" && miss.requested === 4);
  assert.ok(identityMiss, "the wrong presented frame is recorded with its cause");
  assert.equal(identityMiss.observed, 40);
  const cineMiss = collected.record.misses.find((miss) =>
    miss.metric === "presented_fps" && miss.side === "cornerstone");
  assert.ok(cineMiss, "the short labelled cine is an unavailable cause, never a rate");
  assert.match(cineMiss.cause, /labelled cine fault/);
  // The first-frame medians exist per side, and the raw trial retains the
  // presented identity beside its figure.
  const firstTrial = collected.record.trials.find((trial) => trial.metric === "first_frame");
  assert.equal(firstTrial.value, 10);
  assert.equal(firstTrial.identity, 0);
  const identitySummary = collected.record.summary.ocelli.frame_identity["video-hd"];
  assert.equal(identitySummary.state, "measured");
  assert.equal(identitySummary.median, 0);
  const cornerstoneIdentity = collected.record.summary.cornerstone.frame_identity["video-hd"];
  assert.equal(cornerstoneIdentity.median >= 1, true);
  assert.ok(collected.text.includes("No threshold applies"));
  assert.ok(collected.text.includes("labelled cine fault"));
});


test("the --video flag is a mode of the existing comparison route and refuses the image options", () => {
  assert.deepEqual(parseArgs(["--compare-cornerstone", "--video", "--video-dir", "/fixtures"]).video, true);
  assert.throws(() => parseArgs(["--video"]), /require --compare-cornerstone/);
  assert.throws(() => parseArgs(["--compare-cornerstone", "--video"]), /needs --video-dir/);
  assert.throws(() => parseArgs(["--compare-cornerstone", "--video", "--video-dir", "/f", "--publish"]), /refuses the image and colour comparison options/);
  assert.throws(() => parseArgs(["--compare-cornerstone", "--video", "--video-dir", "/f", "--colour-case", "rgb8"]), /refuses the image and colour comparison options/);
  assert.throws(() => parseArgs(["--compare-cornerstone", "--video", "--video-dir", "/f", "--pseudo", "/p"]), /refuses the image and colour comparison options/);
  assert.throws(() => parseArgs(["--video-dir", "/f"]), /require --compare-cornerstone/);
  // The env fallback is the test's own controlled value, never whatever the
  // host happens to carry.
  const previous = process.env.OCELLI_VIDEO_DIR;
  delete process.env.OCELLI_VIDEO_DIR;
  try {
    assert.throws(() => parseArgs(["--compare-cornerstone", "--video"]), /needs --video-dir/);
    process.env.OCELLI_VIDEO_DIR = "/labelled";
    const withEnv = parseArgs(["--compare-cornerstone", "--video"]);
    assert.equal(withEnv.videoDir, "/labelled");
  } finally {
    if (previous === undefined) delete process.env.OCELLI_VIDEO_DIR;
    else process.env.OCELLI_VIDEO_DIR = previous;
  }
});

// ---------------------------------------------------------------------------
// CPU composition controls. They run the actual serialized page-side code in
// a labelled realm with injected clocks and fake viewport surfaces, through
// the real orchestration entry where the claim is about orchestration. No
// browser, viewer, fixture generation or sampler takes part, and nothing
// here is a measurement.
// ---------------------------------------------------------------------------

const collectInput = () => ({
  identity: "a".repeat(64),
  fixtures: {
    hd: { gold: { rate: 30, frames: 300 } },
    sd: { gold: { rate: 25, frames: 250 } },
  },
});

/** Labelled stand-in fixture files for the orchestration's own copies. */
async function fakeVideoInput(out) {
  await mkdir(join(out, "page", "fixtures"), { recursive: true });
  const clip = join(out, "labelled.mp4"), dicom = join(out, "labelled.dcm");
  await writeFile(clip, "labelled encoded bytes");
  await writeFile(dicom, "labelled Part 10 stand-in");
  return {
    identity: "a".repeat(64),
    fixtures: Object.fromEntries(["hd", "sd"].map((id) => [id, {
      mp4Path: clip, dicomPath: dicom,
      gold: id === "hd" ? { rate: 30, frames: 300 } : { rate: 25, frames: 250 },
    }])),
  };
}

/** A fake Ocelli page whose evaluate runs the actual serialized page-side
 * function in a realm holding only the declared page globals. */
function ocelliVideoPage({ identity = () => 7 } = {}) {
  const window = {
    __videoBench: { filePosts: [{ at: 0 }], commits: [{ at: 10, sequence: 1 }] },
    __videoReadIdentity: identity,
  };
  return {
    waitForFunction: async () => {},
    locator: () => ({ setInputFiles: async () => {} }),
    evaluate: async (fn) => runInNewContext(`(${fn.toString()})()`, { window }),
  };
}

const firstFrameDefinition = () => ({ metrics: [{ id: "first_frame", unit: "ms", n: 1, workloads: ["video-hd"] }] });

test("CPU the real first-frame helper shape survives collection with its identity", async () => {
  const context = { dicomFolders: { hd: "/labelled/hd" }, mp4Urls: { hd: "http://labelled/hd.mp4" } };
  const actors = {
    ocelli: { side: "ocelli", page: ocelliVideoPage({ identity: () => 0 }), close: async () => {} },
    // The cornerstone branch's own endpoint math runs on the real shape.
    cornerstone: {
      side: "cornerstone", close: async () => {},
      open: async () => ({ videoWidth: 64, videoHeight: 64 }),
      page: {
        waitForFunction: async () => {},
        evaluate: async () => ({ identity: 0, snapshot: { openStartedAt: 0, firstPaintAt: 12 } }),
      },
    },
  };
  const services = {
    launchSide: async (side) => actors[side],
    openClip: openClipFirstFrame,
    memorySession: async () => ({ state: "measured", sampled_peak_bytes: 1024, samples: [] }),
  };
  const collected = await collectPreparedVideoComparison(collectInput(), context, firstFrameDefinition(), services);
  assert.equal(collected.record.summary.ocelli.first_frame["video-hd"].median, 10);
  assert.equal(collected.record.summary.cornerstone.first_frame["video-hd"].median, 12);
  const ocelliTrial = collected.record.trials.find((row) => row.side === "ocelli");
  assert.equal(ocelliTrial.value, 10);
  assert.equal(ocelliTrial.identity, 0);
  const cornerstoneTrial = collected.record.trials.find((row) => row.side === "cornerstone");
  assert.equal(cornerstoneTrial.value, 12);
  assert.equal(cornerstoneTrial.identity, 0);
});

test("CPU a first-frame identity that refuses is a miss with its cause, never a faster success", async () => {
  const context = { dicomFolders: { hd: "/labelled/hd" }, mp4Urls: { hd: "http://labelled/hd.mp4" } };
  const actors = {
    ocelli: { side: "ocelli", page: ocelliVideoPage({ identity: () => { throw new Error("video identity neutral patch is absent"); } }), close: async () => {} },
    cornerstone: { side: "cornerstone", close: async () => {}, open: async () => ({}), page: { waitForFunction: async () => {}, evaluate: async () => ({ identity: 0, snapshot: { openStartedAt: 0, firstPaintAt: 5 } }) } },
  };
  const services = {
    launchSide: async (side) => actors[side],
    openClip: openClipFirstFrame,
    memorySession: async () => ({ state: "measured", sampled_peak_bytes: 1024, samples: [] }),
  };
  const collected = await collectPreparedVideoComparison(collectInput(), context, firstFrameDefinition(), services);
  assert.equal(collected.record.summary.ocelli.first_frame["video-hd"].state, "invalid");
  const trial = collected.record.trials.find((row) => row.side === "ocelli");
  assert.match(trial.error, /neutral patch is absent/);
  const miss = collected.record.misses.find((row) => row.side === "ocelli");
  assert.match(miss.cause, /neutral patch is absent/);
  // The other side's qualifying trial keeps its value: one refused
  // identity is that side's miss, not a whole-mode refusal.
  assert.equal(collected.record.summary.cornerstone.first_frame["video-hd"].state, "measured");
});

test("CPU a first-frame observation without a qualifying identity shape records no value", async () => {
  const context = { dicomFolders: { hd: "/labelled/hd" }, mp4Urls: { hd: "http://labelled/hd.mp4" } };
  const services = {
    launchSide: async (side) => ({ side, close: async () => {} }),
    // A mock must not supply fields the real helpers never return: no
    // identity, no value.
    openClip: async () => ({ first_frame_ms: 5 }),
    memorySession: async () => ({ state: "measured", sampled_peak_bytes: 1024, samples: [] }),
  };
  const collected = await collectPreparedVideoComparison(collectInput(), context, firstFrameDefinition(), services);
  assert.equal(collected.record.summary.ocelli.first_frame["video-hd"].state, "invalid");
  assert.equal(collected.record.misses[0].cause, "the first-frame observation did not qualify identity 0 and nonnegative elapsed time");
  assert.equal(collected.record.trials[0].value, undefined);
});

test("CPU peak memory sessions are N per side and an unavailable session keeps its own cause", async () => {
  const definition = { metrics: [{ id: "peak_memory", unit: "bytes", n: 3, workloads: ["session"] }] };
  let calls = 0;
  const services = {
    memorySession: async () => {
      calls += 1;
      return calls === 2
        ? { state: "unavailable", reason: "labelled sampler refusal" }
        : { state: "measured", sample_period_ms: 20, sampled_peak_bytes: 1024, samples: [] };
    },
  };
  const collected = await collectPreparedVideoComparison(collectInput(), { dicomFolders: {}, mp4Urls: {} }, definition, services);
  assert.equal(calls, 6);
  assert.equal(collected.record.sessions.filter((row) => row.side === "ocelli").length, 3);
  assert.equal(collected.record.sessions.filter((row) => row.side === "cornerstone").length, 3);
  const miss = collected.record.misses.find((row) => row.metric === "peak_memory");
  assert.ok(miss, "the unavailable session is a miss with its own cause");
  assert.equal(miss.cause, "labelled sampler refusal");
  assert.equal(collected.record.summary.ocelli.peak_memory.session.state, "measured");
  assert.equal(collected.record.summary.cornerstone.peak_memory.session.state, "invalid");
});

/** A minimal record in the collector's own shape, for the orchestration's
 * renderer over the real tracked definition. */
function videoRecordShape(definition, input) {
  const summary = {};
  for (const side of ["ocelli", "cornerstone"]) {
    summary[side] = {};
    for (const metric of definition.metrics) {
      summary[side][metric.id] = {};
      for (const label of metric.workloads) summary[side][metric.id][label] = { state: "invalid", n: 0 };
    }
  }
  return {
    format: "ocelli-video-comparison-1",
    input_identity: input.identity,
    architecture: VIDEO_ARCHITECTURE,
    not_shown: VIDEO_NOT_SHOWN,
    browser: { channel: "chrome", headed: false, versions: { ocelli: null, cornerstone: null } },
    trials: [], sessions: [], misses: [], summary,
    hardware_decode_claim: "none",
  };
}

test("CPU the real video orchestration builds one context, renders the video summary and writes only the video pair", async () => {
  const out = await mkdtemp(join(tmpdir(), "f241-video-run-"));
  try {
    const data = await fakeVideoInput(out);
    let seen = null;
    const services = {
      exclusive: async () => {},
      videoInput: async () => data,
      build: async () => ({ origin: "http://labelled", binary_sha256: "b".repeat(64) }),
      videoPage: async () => {},
      collectVideo: async (input, context, definition) => {
        seen = { input, context, definition };
        return { record: videoRecordShape(definition, input), text: "the collector text is not the published text" };
      },
    };
    const result = await runComparison({ video: true, videoDir: "labelled", out }, services);
    assert.equal(result.state, "measured");
    // The collector received the one real context, not a forwarded holder.
    assert.equal(seen.context.origin, "http://labelled");
    assert.equal(seen.context.mp4Urls.hd, "http://labelled/fixtures/video_hd.mp4");
    assert.equal(seen.context.mp4Urls.sd, "http://labelled/fixtures/video_sd.mp4");
    assert.ok(seen.context.dicomFolders.hd.endsWith(join("dicom-folder", "hd")));
    assert.ok(seen.context.actors instanceof Set);
    assert.equal(seen.context.interrupted, false);
    assert.equal(typeof seen.context.startedAt, "string");
    assert.deepEqual(seen.definition.metrics.map((metric) => metric.id), VIDEO_METRIC_IDS);
    const record = JSON.parse(await readFile(join(out, "video-comparison.json"), "utf8"));
    assert.equal(record.binary_sha256, "b".repeat(64));
    assert.equal(record.versions.playwright, "injected");
    assert.equal(record.browser.channel, "chrome");
    assert.equal(record.input_identity, "a".repeat(64));
    // The published text is the video record's own renderer's output, with
    // the video tables in it, not the image report's.
    const text = await readFile(join(out, "video-comparison.txt"), "utf8");
    assert.match(text, /## first_frame \(ms\)/);
    assert.match(text, /\| video-hd \| ocelli \|/);
    assert.match(text, /## peak_memory \(bytes\)/);
    assert.ok(!text.includes("the collector text is not the published text"));
    // The video mode owns only its own pair: no image record appears.
    await assert.rejects(readFile(join(out, "comparison.json"), "utf8"), /ENOENT/);
  } finally { await rm(out, { recursive: true, force: true }); }
});

test("CPU a failed video attempt removes only the video artifacts and keeps the image and colour reports", async () => {
  const out = await mkdtemp(join(tmpdir(), "f241-video-keep-"));
  try {
    await writeFile(join(out, "comparison.json"), "previous image evidence");
    await writeFile(join(out, "colour-comparison.md"), "previous colour evidence");
    await writeFile(join(out, "video-comparison.json"), "stale video evidence");
    const data = await fakeVideoInput(out);
    await assert.rejects(runComparison({ video: true, videoDir: "labelled", out }, {
      exclusive: async () => {},
      videoInput: async () => data,
      build: async () => { throw new Error("labelled build refusal"); },
    }), /comparison could not complete/);
    assert.equal(await readFile(join(out, "comparison.json"), "utf8"), "previous image evidence");
    assert.equal(await readFile(join(out, "colour-comparison.md"), "utf8"), "previous colour evidence");
    await assert.rejects(readFile(join(out, "video-comparison.json"), "utf8"), /ENOENT/);
  } finally { await rm(out, { recursive: true, force: true }); }
});

function fakeBrowserWorld({ gotoError = null, closeError = null } = {}) {
  const world = { launches: [], closes: 0 };
  const page = {
    setDefaultTimeout() {},
    addInitScript: async () => {},
    goto: async () => { if (gotoError) throw gotoError; },
    waitForFunction: async () => {},
    evaluate: async () => ({}),
  };
  const browser = {
    version: () => "labelled chrome 137",
    newPage: async () => page,
    close: async () => { world.closes += 1; if (closeError) throw closeError; },
  };
  world.context = {
    origin: "http://labelled", headed: false, interrupted: false,
    actors: new Set(),
    chromium: { launch: async (options) => { world.launches.push(options); return browser; } },
  };
  return world;
}

test("CPU the video launch selects Chrome stable, records its version and owns its actor", async () => {
  const world = fakeBrowserWorld();
  const actor = await launchVideoSide("cornerstone", world.context);
  assert.equal(world.launches[0].channel, "chrome");
  assert.equal(actor.version, "labelled chrome 137");
  assert.ok(world.context.actors.has(actor), "the actor is registered while it owns resources");
  await actor.close();
  assert.equal(world.closes, 1);
  assert.equal(world.context.actors.has(actor), false);
});

test("CPU a failed video launch rolls its browser back and preserves the primary error", async () => {
  const world = fakeBrowserWorld({ gotoError: new Error("labelled navigation refusal") });
  await assert.rejects(launchVideoSide("cornerstone", world.context), /labelled navigation refusal/);
  assert.equal(world.closes, 1);
  assert.equal(world.context.actors.size, 0);
  assert.notEqual(world.context.cleanupFailed, true);
});

test("CPU a failing video launch rollback marks the context without swallowing the primary error", async () => {
  const world = fakeBrowserWorld({ gotoError: new Error("labelled navigation refusal"), closeError: new Error("labelled close refusal") });
  await assert.rejects(launchVideoSide("cornerstone", world.context), /labelled navigation refusal/);
  assert.equal(world.closes, 1);
  assert.equal(world.context.cleanupFailed, true);
});

/** The actual reference page's source in a labelled realm. The fake
 * viewport carries the installed 5.8.2 method surface the page grounds
 * itself in, the canvas is the video's own pixel grid, and one animation
 * frame advances the fake clock and presents the next physical frame's
 * marker pixels. */
const REFERENCE_PAGE_SOURCE = (await readFile(
  new URL("../page/video-cornerstone.mjs", import.meta.url), "utf8",
)).replace(/^import .*$/m, "");

function referenceRealm({ animate = true } = {}) {
  let clock = 0, frameValue = 0;
  const pixels = new Uint8Array(64 * 64 * 4);
  const paint = (grey) => {
    for (let at = 0; at < pixels.length; at += 4) {
      const y = Math.floor(at / 4 / 64);
      const value = y < 32 ? grey : 128;
      pixels[at] = pixels[at + 1] = pixels[at + 2] = value;
      pixels[at + 3] = 255;
    }
  };
  paint(0);
  const canvas = {
    width: 64, height: 64, style: {},
    getContext: () => ({
      getImageData: (_x, _y, w, h) => ({ width: w, height: h, data: pixels.slice(0, w * h * 4) }),
    }),
  };
  const calls = { plays: 0, pauses: 0, frameNumbers: [] };
  const viewport = {
    canvas, videoWidth: 64, videoHeight: 64, fps: 30, isPlaying: false,
    videoElement: { paused: true, readyState: 2 },
    setVideoURL: async () => {},
    setProperties() {},
    setFrameRange() {},
    resize() {},
    pause() {
      calls.pauses += 1;
      viewport.isPlaying = false;
      viewport.videoElement.paused = true;
    },
    async play() {
      calls.plays += 1;
      viewport.isPlaying = true;
      viewport.videoElement.paused = false;
    },
    async setFrameNumber(n) { calls.frameNumbers.push(n); },
  };
  const sandbox = {
    window: {},
    document: { getElementById: () => ({}) },
    performance: { now: () => clock },
    RenderingEngine: class {
      enableElement() {}
      getViewport() { return viewport; }
    },
    Enums: { ViewportType: { VIDEO: "video" } },
    coreInit: async () => {},
    CanvasRenderingContext2D: class { drawImage() {} },
    requestAnimationFrame: (cb) => {
      clock += 2500;
      if (animate) {
        frameValue = (frameValue + 85) % 256;
        paint(frameValue);
      }
      Promise.resolve().then(cb);
      return 0;
    },
  };
  runInNewContext(REFERENCE_PAGE_SOURCE, sandbox);
  return { sandbox, viewport, calls };
}

test("reference local-file input refuses when no File was selected", async () => {
  const { sandbox } = referenceRealm();
  sandbox.document.getElementById = () => ({ files: [] });
  await assert.rejects(sandbox.window.__videoBench.openLocal(25, 300, 1000), /no selected File/);
});

test("reference observes the actual local media error before pinned open can hang", async () => {
  const { sandbox, viewport } = referenceRealm();
  const selected = {};
  const revoked = [];
  const listeners = new Map();
  sandbox.document.getElementById = () => ({ files: [selected] });
  sandbox.URL = {
    createObjectURL: (file) => { assert.equal(file, selected); return "blob:fixture"; },
    revokeObjectURL: (url) => revoked.push(url),
  };
  sandbox.setTimeout = (callback) => { void callback; return 1; };
  sandbox.clearTimeout = () => {};
  viewport.videoElement.addEventListener = (event, listener) => listeners.set(event, listener);
  viewport.videoElement.removeEventListener = (event, listener) => {
    assert.equal(listeners.get(event), listener);
    listeners.delete(event);
  };
  viewport.setVideoURL = (url) => {
    assert.equal(url, "blob:fixture");
    viewport.videoElement.error = { code: 4 };
    viewport.videoElement.readyState = 0;
    listeners.get("error")();
    return new Promise(() => {});
  };
  const outcome = await sandbox.window.__videoBench.openLocal(25, 300, 1000);
  assert.deepEqual({ ...outcome }, { kind: "media-error", code: 4, readyState: 0, publications: 0 });
  assert.deepEqual(revoked, ["blob:fixture"]);
  assert.equal(listeners.size, 0);
});

function installAcceptedReader(sandbox) {
  runInNewContext(
    videoInstallScript(presentedVideoIdentity.toString(), videoReadIdentity.toString()),
    sandbox,
  );
}

test("CPU the reference page installs the accepted reader and reads the neutral witness at48,48", async () => {
  const realm = referenceRealm();
  await realm.sandbox.window.__videoBench.open("http://labelled/hd.mp4", 30, 300);
  // Without the accepted reader installed, exactly as the launch would
  // install it before any page script, the page refuses rather than
  // decoding with a copy.
  assert.throws(
    () => realm.sandbox.window.__videoBench.presentedIdentity(),
    /never received the accepted identity reader/,
  );
  installAcceptedReader(realm.sandbox);
  assert.equal(typeof realm.sandbox.window.__videoIdentity, "function");
  // Identity 0 decodes only because the read covers the neutral witness at
  // (48, 48): a 64 by 32 box would sample it from outside its own data.
  assert.equal(realm.sandbox.window.__videoBench.presentedIdentity(), 0);
});

test("CPU the actual reference driver and page satisfy one play/pause contract", async () => {
  const realm = referenceRealm();
  installAcceptedReader(realm.sandbox);
  await realm.sandbox.window.__videoBench.open("http://labelled/hd.mp4", 30, 300);
  const run = runInNewContext(`(${videoCornerstoneCineRun.toString()})`, realm.sandbox);
  const result = await run(10000);
  assert.equal(result.failure, null);
  assert.equal(realm.calls.plays, 1, "one play starts the window");
  assert.equal(realm.calls.pauses, 2, "open pauses once and the driver pauses once");
  assert.ok(result.samples.length >= 2, "the driver sampled its own window");
  const identities = new Set(result.samples.map((row) => row.identity));
  assert.ok(identities.size >= 2, "physical frame changes, not redraws, are what the samples carry");
  const fold = foldVideoCine(result.samples, result.startedAt, result.endedAt, 30);
  assert.ok(fold.presented_changes >= 1);
});

test("CPU a newly painted wrong seek is an observed miss while an undrawn seek waits", async () => {
  for (const draw of [false, true]) {
    const realm = referenceRealm({ animate: false });
    installAcceptedReader(realm.sandbox);
    const media = Object.assign(new globalThis.EventTarget(), { paused: true, readyState: 2 });
    realm.viewport.videoElement = media;
    const bench = realm.sandbox.window.__videoBench;
    await bench.open("http://labelled/hd.mp4", 30, 300);
    const context = new realm.sandbox.CanvasRenderingContext2D();
    context.canvas = realm.viewport.canvas;
    realm.viewport.setFrameNumber = async (frame) => {
      realm.calls.frameNumbers.push(frame);
      if (!draw) context.drawImage(media);
      media.dispatchEvent(new globalThis.Event("seeked"));
      if (draw) context.drawImage(media);
    };

    const result = await bench.seek(17, 30000);
    assert.deepEqual(realm.calls.frameNumbers, [1, 18]);
    if (draw) {
      assert.equal(result.observed, 0, "the newly drawn marker is the actual wrong frame");
      assert.equal(result.elapsed_ms, 0, "the fresh canvas is a decisive miss");
    } else {
      assert.equal(result.elapsed_ms, 30000, "a paint before seeked cannot establish the result");
    }
  }
});

test("CPU a page play whose video element never starts fails the window instead of timing out", async () => {
  const realm = referenceRealm();
  installAcceptedReader(realm.sandbox);
  realm.viewport.videoElement.paused = true;
  realm.viewport.play = async () => {
    realm.calls.plays += 1;
    realm.viewport.isPlaying = true;
    // The 5.8.2 viewport swallows the element's own rejection, so the
    // page's contract checks the element's actual state instead.
  };
  await realm.sandbox.window.__videoBench.open("http://labelled/hd.mp4", 30, 300);
  await assert.rejects(
    realm.sandbox.window.__videoBench.play(),
    /did not start playing/,
  );
});


test("CPU an initial physical identity11 is a recorded miss, never a first-frame figure", async () => {
  const input = { identity: "labelled prepared input", fixtures: { hd: { gold: { frames: 300, rate: 30 } } } };
  const context = { dicomFolders: { hd: "labelled" }, mp4Urls: { hd: "labelled" } };
  const definition = { metrics: [{ id: "first_frame", workloads: ["video-hd"], n: 1, unit: "ms" }] };
  const result = await collectPreparedVideoComparison(input, context, definition, {
    launchSide: async () => ({ close: async () => {} }),
    // Labelled test inputs, not a duration observation or real pixel sample.
    openClip: async () => ({ first_frame_ms: 7, identity: 11 }),
  });
  assert.equal(result.record.misses.length, 2);
  for (const trial of result.record.trials) {
    assert.equal(trial.identity, 11);
    assert.equal(trial.value, undefined);
    assert.match(trial.error, /identity 0/);
  }
  for (const side of ["ocelli", "cornerstone"]) {
    assert.equal(result.record.summary[side].first_frame["video-hd"].state, "invalid");
  }
});
