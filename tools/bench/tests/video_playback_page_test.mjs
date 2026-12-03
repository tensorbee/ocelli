import { test } from "node:test";
import assert from "node:assert/strict";
import vm from "node:vm";

import { presentedVideoIdentity } from "../src/video_playback_metrics.mjs";
import {
  observeVideoPage,
  videoDecode30,
  videoFirstFrameSample,
  videoInstallScript,
  videoReadIdentity,
  videoSeekBattery,
  videoSeekOne,
  videoCineSampleRun,
} from "../src/video_playback_page.mjs";

/** The page-side functions are serialised into the page, so their source
 * must compile on its own. `new Function` proves it without a browser. */
test("every page-side function compiles from its own source", () => {
  for (const fn of [observeVideoPage, videoReadIdentity, videoFirstFrameSample, videoCineSampleRun, videoSeekOne, videoSeekBattery, videoDecode30]) {
    assert.equal(typeof fn, "function");
    assert.doesNotThrow(() => new Function(`return (${fn.toString()});`), fn.name);
  }
});

test("the install script carries the accepted metric's own source, not a copy", () => {
  const script = videoInstallScript(presentedVideoIdentity.toString(), videoReadIdentity.toString());
  assert.ok(script.includes("window.__videoIdentity = (function presentedVideoIdentity"));
  assert.ok(script.includes("window.__videoReadIdentity = (function videoReadIdentity"));
  assert.ok(script.includes("window.__videoSeekOne = (function videoSeekOne"));
  assert.throws(() => videoInstallScript("function nope() {}", videoReadIdentity.toString()), /accepted metric/);
  // The script is syntactically whole.
  new Function(script);
});

// Every control below executes the module's actual serialised source in a
// labelled CPU realm whose only inputs are declared page globals. No browser,
// no real clock and no sampling runs here, and no result is a measurement.
// The labelled frame cost is 5 ms of fake clock per animation frame.

const FRAME_COST_MS = 5;

function fakeClockRealm() {
  const clock = { now: 0 };
  const pending = { frames: [], timers: [] };
  let framesRequested = 0;
  const globals = {
    performance: { now: () => clock.now },
    requestAnimationFrame: (cb) => {
      framesRequested += 1;
      pending.frames.push(cb);
      return framesRequested;
    },
    setTimeout: (cb, ms) => {
      pending.timers.push({ at: clock.now + ms, cb, cleared: false });
      return pending.timers.length;
    },
    clearTimeout: (handle) => {
      const timer = pending.timers[handle - 1];
      if (timer) timer.cleared = true;
    },
    window: { __videoReadIdentity: () => 0 },
    activeViewport: () => ({ labelled: "viewport" }),
    showIndex: async () => {},
  };
  const context = vm.createContext(globals);
  return {
    globals, clock, pending, context,
    framesRequested: () => framesRequested,
    run(source, arg) {
      return vm.runInContext(`(${source})(${JSON.stringify(arg ?? null)})`, context);
    },
    runScript(text) { return vm.runInContext(text, context); },
    async settle(turns = 600) {
      for (let turn = 0; turn < turns; turn += 1) {
        for (let microtask = 0; microtask < 25; microtask += 1) await Promise.resolve();
        const due = pending.timers.filter((timer) => !timer.cleared && timer.at <= clock.now);
        for (const timer of due) {
          timer.cleared = true;
          timer.cb();
        }
        const frames = pending.frames.splice(0);
        for (const frame of frames) {
          clock.now += FRAME_COST_MS;
          frame();
        }
      }
    },
    advance(ms) {
      clock.now += ms;
      const due = pending.timers.filter((timer) => !timer.cleared && timer.at <= clock.now);
      for (const timer of due) {
        timer.cleared = true;
        timer.cb();
      }
    },
  };
}

test("the serialised seek battery runs from the installed shared helper, with only declared page globals", async () => {
  // The former battery called the module-scope videoSeekOne after Playwright
  // serialised it into the page, where that binding does not exist. The
  // repaired battery runs here against the page's installed helper alone:
  // the realm has no module closure, so a regression to a free module
  // reference fails this control with a ReferenceError.
  const realm = fakeClockRealm();
  realm.globals.window.__seekCurrent = 0;
  realm.globals.showIndex = async (_vp, requested) => {
    realm.clock.now += 35;
    realm.globals.window.__seekCurrent = requested;
  };
  realm.runScript(videoInstallScript(presentedVideoIdentity.toString(), videoReadIdentity.toString()));
  assert.equal(typeof realm.globals.window.__videoSeekOne, "function");
  assert.equal(
    realm.globals.window.__videoSeekOne.toString(),
    videoSeekOne.toString(),
    "the installed helper is this module's own function source",
  );
  // The physical read is labelled: this control proves the seek path, and
  // the metric reader has its own controls below.
  realm.globals.window.__videoReadIdentity = () => realm.globals.window.__seekCurrent;
  const battery = realm.run(videoSeekBattery.toString(), { indices: [3, 3], timeoutMs: 1000 });
  await realm.settle(40);
  // Observations cross the realm boundary, so they are compared as plain
  // host data.
  assert.deepEqual(JSON.parse(JSON.stringify(await battery)), [
    { requested: 3, observed: 3, elapsed_ms: 35 + FRAME_COST_MS },
    { requested: 3, observed: 3, elapsed_ms: 35 + FRAME_COST_MS },
  ]);
});

test("a page that never received the shared helper refuses the serialised battery by name", async () => {
  const realm = fakeClockRealm();
  const refused = realm.run(videoSeekBattery.toString(), { indices: [1], timeoutMs: 1000 });
  await assert.rejects(refused, /shared seek helper/);
});

test("a seek's clock includes the actual show request: a labelled 35 ms show plus one 5 ms observation records 40", async () => {
  // The former seek started its clock only after awaiting showIndex, which
  // measured the following observation turn alone. The repaired clock starts
  // before the request, so the labelled control below must read the request
  // turn and the observation turn together.
  const realm = fakeClockRealm();
  realm.globals.showIndex = async () => { realm.clock.now += 35; };
  realm.globals.window.__videoReadIdentity = () => 29;
  const seek = realm.run(videoSeekOne.toString(), { requested: 29, timeoutMs: 1000 });
  await realm.settle(40);
  const observation = await seek;
  assert.equal(observation.elapsed_ms, 40);
  assert.equal(observation.observed, 29);
  assert.equal(realm.framesRequested(), 1, "exactly one observation turn followed the request");
});

test("a refused show request is a named refusal, and its rejection is owned", async () => {
  const unhandled = [];
  const onUnhandled = (reason) => unhandled.push(String(reason));
  process.on("unhandledRejection", onUnhandled);
  try {
    const realm = fakeClockRealm();
    realm.globals.showIndex = () => Promise.reject(new Error("labelled refusal"));
    const seek = realm.run(videoSeekOne.toString(), { requested: 29, timeoutMs: 1000 });
    await realm.settle(40);
    const observation = await seek;
    assert.equal(observation.refused, true);
    assert.equal(observation.observed, -1);
    assert.match(observation.error, /labelled refusal/);
    await new Promise((done) => setTimeout(done, 0));
    assert.deepEqual(unhandled, [], "the request's rejection never became unhandled");
  } finally {
    process.off("unhandledRejection", onUnhandled);
  }
});

test("a held show request hits the request's own bound and reports the timeout", async () => {
  const realm = fakeClockRealm();
  realm.globals.showIndex = () => new Promise(() => {});
  const seek = realm.run(videoSeekOne.toString(), { requested: 29, timeoutMs: 100 });
  await realm.advance(100);
  await realm.settle(40);
  const observation = await seek;
  assert.equal(observation.timeout, true);
  assert.equal(observation.observed, -1);
  assert.match(observation.error, /exceeded its 100 ms bound/);
  assert.equal(observation.elapsed_ms, 100);
});

test("an observation that never presents the request is a bounded miss recording what the canvas shows", async () => {
  const realm = fakeClockRealm();
  realm.globals.window.__videoReadIdentity = () => 7;
  const seek = realm.run(videoSeekOne.toString(), { requested: 29, timeoutMs: 100 });
  await realm.settle(200);
  const observation = await seek;
  assert.equal(observation.requested, 29);
  assert.equal(observation.observed, 7, "the wrong physical frame is the record, not a success");
  assert.ok(observation.elapsed_ms >= 100);
});

test("an identity read that refuses ends the seek with its cause", async () => {
  const realm = fakeClockRealm();
  realm.globals.window.__videoReadIdentity = () => {
    throw new Error("labelled blank canvas");
  };
  const seek = realm.run(videoSeekOne.toString(), { requested: 29, timeoutMs: 1000 });
  await realm.settle(40);
  const observation = await seek;
  assert.equal(observation.observed, -1);
  assert.match(observation.error, /labelled blank canvas/);
});

test("a page without the video cell client cannot establish a decode-30 repetition and never requests", async () => {
  const realm = fakeClockRealm();
  let requested = 0;
  realm.globals.showIndex = async () => { requested += 1; };
  realm.globals.window.__videoBench = { commitSequence: 4 };
  const observation = realm.run(videoDecode30.toString(), { target: 29, timeoutMs: 1000 });
  await realm.settle(40);
  const result = await observation;
  assert.equal(result.available, false);
  assert.match(result.reason, /no video cell client/);
  assert.equal(result.observed, -1);
  assert.equal(requested, 0, "the instrument never requests without the page's own release");
});

test("a retained physical 29 from the previous producer never satisfies a repetition", async () => {
  // The old canvas keeps presenting identity 29 and no new commit ever
  // lands. The repetition must poll to its bound and record that no fresh
  // commit qualified the frame, instead of returning the old raster.
  const realm = fakeClockRealm();
  const state = { commitSequence: 4 };
  realm.globals.window.__videoBench = state;
  realm.globals.window.videoClient = async () => ({ release: async () => {} });
  realm.globals.window.__videoReadIdentity = () => 29;
  realm.globals.showIndex = async () => {};
  const observation = realm.run(videoDecode30.toString(), { target: 29, timeoutMs: 100 });
  await realm.settle(200);
  const result = await observation;
  assert.equal(result.available, true);
  assert.equal(result.observed, 29, "the canvas does show the old frame");
  assert.equal(result.fresh_commit, false, "and no new commit ever qualified it");
  assert.ok(result.elapsed_ms >= 100, "the observation polled to its bound");
  assert.ok(realm.framesRequested() > 1, "the first old 29 did not end the observation");
});

test("a paint during release cannot qualify the timed cold seek", async () => {
  const realm = fakeClockRealm();
  const state = { commitSequence: 4 };
  realm.globals.window.__videoBench = state;
  realm.globals.window.videoClient = async () => ({
    release: async () => { state.commitSequence = 5; },
  });
  realm.globals.window.__videoReadIdentity = () => 29;
  const observation = realm.run(videoDecode30.toString(), { target: 29, timeoutMs: 100 });
  await realm.settle(200);
  const result = await observation;
  assert.equal(result.release_watermark, 5);
  assert.equal(result.fresh_commit, false);
});

test("a new physical commit presenting the target completes the repetition with its request in the clock", async () => {
  const realm = fakeClockRealm();
  const state = { commitSequence: 4 };
  realm.globals.window.__videoBench = state;
  realm.globals.window.videoClient = async () => ({ release: async () => {} });
  realm.globals.window.__videoReadIdentity = () => 29;
  realm.globals.showIndex = async () => {
    realm.clock.now += 35;
    state.commitSequence = 5;
  };
  const observation = realm.run(videoDecode30.toString(), { target: 29, timeoutMs: 1000 });
  await realm.settle(40);
  const result = await observation;
  assert.equal(result.available, true);
  assert.equal(result.observed, 29);
  assert.equal(result.fresh_commit, true);
  assert.equal(result.elapsed_ms, 40);
  assert.equal(result.commit_sequence, 5);
  assert.equal(result.release_watermark, 4);
});

test("a release refusal and a refused or held fresh turn are named unavailable causes", async () => {
  const refusedRelease = fakeClockRealm();
  refusedRelease.globals.window.__videoBench = { commitSequence: 1 };
  refusedRelease.globals.window.videoClient = async () => ({
    release: async () => { throw new Error("labelled"); },
  });
  const releaseObservation = refusedRelease.run(videoDecode30.toString(), { target: 29, timeoutMs: 1000 });
  await refusedRelease.settle(40);
  const released = await releaseObservation;
  assert.equal(released.available, false);
  assert.match(released.reason, /cell release refused/);

  const unhandled = [];
  const onUnhandled = (reason) => unhandled.push(String(reason));
  process.on("unhandledRejection", onUnhandled);
  try {
    const refusedTurn = fakeClockRealm();
    refusedTurn.globals.window.__videoBench = { commitSequence: 1 };
    refusedTurn.globals.window.videoClient = async () => ({ release: async () => {} });
    refusedTurn.globals.showIndex = () => Promise.reject(new Error("labelled turn"));
    const turnObservation = refusedTurn.run(videoDecode30.toString(), { target: 29, timeoutMs: 1000 });
    await refusedTurn.settle(40);
    const turned = await turnObservation;
    assert.equal(turned.available, false);
    assert.match(turned.reason, /showIndex turn refused/);
    await new Promise((done) => setTimeout(done, 0));
    assert.deepEqual(unhandled, [], "the fresh turn's rejection never became unhandled");
  } finally {
    process.off("unhandledRejection", onUnhandled);
  }

  const heldTurn = fakeClockRealm();
  heldTurn.globals.window.__videoBench = { commitSequence: 1 };
  heldTurn.globals.window.videoClient = async () => ({ release: async () => {} });
  heldTurn.globals.showIndex = () => new Promise(() => {});
  const heldObservation = heldTurn.run(videoDecode30.toString(), { target: 29, timeoutMs: 100 });
  // The release must resolve first: only then is the repetition's own bound
  // armed, at the clock the request started from.
  await heldTurn.settle(40);
  await heldTurn.advance(100);
  await heldTurn.settle(40);
  const held = await heldObservation;
  assert.equal(held.available, false);
  assert.match(held.reason, /exceeded its 100 ms bound/);
});

test("a page that never installed the commit observer is an unavailable cause", async () => {
  const realm = fakeClockRealm();
  const observation = realm.run(videoDecode30.toString(), { target: 29, timeoutMs: 1000 });
  await realm.settle(40);
  const result = await observation;
  assert.equal(result.available, false);
  assert.match(result.reason, /commit observer/);
});

/** A DOM surface for the geometry map: a 512 by 512 canvas showing a 512 by
 * 512 frame at device ratio 1, inside a cell it exactly fills. */
function fakeViewport() {
  const pixels = new Uint8ClampedArray(512 * 512 * 4).fill(130);
  for (let at = 3; at < pixels.length; at += 4) pixels[at] = 255;
  const canvas = {
    width: 512, height: 512,
    getBoundingClientRect: () => ({ left: 10, top: 10, width: 512, height: 512 }),
    getContext: () => ({
      getImageData: (left, top, width, height) => {
        const data = new Uint8ClampedArray(width * height * 4);
        for (let row = 0; row < height; row += 1) {
          for (let column = 0; column < width; column += 1) {
            for (let channel = 0; channel < 4; channel += 1) {
              data[(row * width + column) * 4 + channel] =
                pixels[((top + row) * 512 + left + column) * 4 + channel];
            }
          }
        }
        return { width, height, data };
      },
    }),
  };
  const cell = { getBoundingClientRect: () => ({ left: 10, top: 10, width: 512, height: 512 }) };
  const vp = {
    imageWidth: 512, imageHeight: 512,
    scale: 1, aspectX: 1, aspectY: 1,
    rotation: 0, flipH: false, flipV: false,
    panX: 0, panY: 0,
    dom: { cell },
  };
  return { canvas, vp, pixels };
}

/** The fixture's own marker pattern, painted into the fake canvas, with an
 * optional whole-picture shift that a pan must be followed by. */
function paintCode(pixels, code, shiftX = 0, shiftY = 0) {
  for (let y = 0; y < 32; y += 1) {
    for (let x = 0; x < 64; x += 1) {
      const place = Math.floor(y / 16) * 4 + Math.floor(x / 16);
      const grey = ((code >>> (14 - 2 * place)) & 3) * 85;
      const at = ((y + shiftY) * 512 + x + shiftX) * 4;
      pixels[at] = grey; pixels[at + 1] = grey; pixels[at + 2] = grey;
    }
  }
}

function installSurface(surface) {
  const previous = [globalThis.window, globalThis.document, globalThis.activeViewport];
  globalThis.window = { __videoIdentity: presentedVideoIdentity };
  globalThis.document = { querySelector: () => surface.canvas };
  globalThis.activeViewport = () => surface.vp;
  return () => {
    [globalThis.window, globalThis.document, globalThis.activeViewport] = previous;
  };
}

test("the geometry map reads the marker through the identity view, and a blank canvas never passes as identity 0", () => {
  const surface = fakeViewport();
  paintCode(surface.pixels, 0x0400);
  const restore = installSurface(surface);
  try {
    assert.equal(videoReadIdentity(), 0x0400);
    const blank = fakeViewport();
    for (let at = 0; at < blank.pixels.length; at += 4) {
      blank.pixels[at] = 0; blank.pixels[at + 1] = 0; blank.pixels[at + 2] = 0;
    }
    const restoreBlank = installSurface(blank);
    try {
      assert.throws(() => videoReadIdentity(), /neutral patch/);
    } finally { restoreBlank(); }
  } finally { restore(); }
});

test("the geometry map inverts the page's own clientToImage, pan included", () => {
  const surface = fakeViewport();
  // The picture is drawn shifted by the pan. A map that follows the live
  // viewport geometry reads the same code; a map that ignores the pan reads
  // the wrong blocks and decodes a different code.
  paintCode(surface.pixels, 0x0400, 7, -3);
  surface.vp.panX = 7;
  surface.vp.panY = -3;
  const restore = installSurface(surface);
  try {
    assert.equal(videoReadIdentity(), 0x0400);
    surface.vp.panX = 0;
    surface.vp.panY = 0;
    assert.notEqual(videoReadIdentity(), 0x0400);
  } finally { restore(); }
});
