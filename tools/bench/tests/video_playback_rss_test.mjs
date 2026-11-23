import { test } from "node:test";
import assert from "node:assert/strict";
import { parseVideoRss, startVideoRss } from "../src/video_playback_rss.mjs";

// Every service below is labelled injected data. No process inventory, RSS,
// performance clock, browser or real sampler timer is run by these controls.
test("RSS parses KiB and requires the browser decoder and native process", () => {
  const owned = new Set([101, 102, 201]);
  assert.deepEqual([...parseVideoRss("101 10\n102 20\n201 30\n", owned)], [[101, 10240], [102, 20480], [201, 30720]]);
  assert.throws(() => parseVideoRss("101 10\n201 30\n", owned), /omitted/);
  assert.throws(() => parseVideoRss("101 10\n102 20\n201 30\n999 100\n", owned), /invalid/);
  assert.throws(() => parseVideoRss("101 10\n102 20\n201 30\n101 10\n", owned), /invalid/);
});

test("the sampler keeps the whole owned scope and stop aborts its20ms wait once", async () => {
  let waited, calls = 0;
  const ready = new Promise((resolve) => { waited = resolve; });
  const browser = { labelled: true };
  const sampler = startVideoRss(browser, 201, {
    clock: () => 100,
    inventory: async (actualBrowser, native) => {
      assert.equal(actualBrowser, browser); assert.equal(native, 201);
      return new Set([101, 102, 201]);
    },
    read: async (pids) => { assert.deepEqual([...pids], [101, 102, 201]); calls++; return "101 10\n102 20\n201 30\n"; },
    wait: (ms, signal) => {
      assert.equal(ms, 20); waited();
      return new Promise((_, reject) => signal.addEventListener("abort", () => reject(new Error("labelled stop")), { once: true }));
    },
  });
  await ready;
  const first = sampler.stop(), second = sampler.stop();
  assert.equal(first, second);
  const result = await first;
  assert.equal(calls, 1);
  assert.equal(result.sampled_peak_bytes, 60 * 1024);
  assert.equal(result.samples.length, 1);
  assert.equal(result.scope, "owned-browser-family-plus-native");
});

test("a missing decoder process is a refused measurement, never a smaller peak", async () => {
  let attempted;
  const ready = new Promise((resolve) => { attempted = resolve; });
  const sampler = startVideoRss({}, 201, {
    clock: () => 0,
    inventory: async () => new Set([101, 102, 201]),
    read: async () => { attempted(); return "101 10\n201 30\n"; },
    wait: async () => { throw new Error("must not wait after malformed reading"); },
  });
  await ready;
  // Let the actual validation reach its refusal before requesting stop.
  await Promise.resolve(); await Promise.resolve();
  await assert.rejects(sampler.stop(), /collection failed|no process sample/);
});

test("stop during an in-flight second reading cannot hide an omitted process behind the first peak", async () => {
  let entered, release;
  const reading = new Promise((resolve) => { entered = resolve; });
  const held = new Promise((resolve) => { release = resolve; });
  let reads = 0;
  const sampler = startVideoRss({}, 201, {
    clock: () => 0,
    inventory: async () => new Set([101, 102, 201]),
    read: async () => {
      if (++reads === 1) return "101 10\n102 20\n201 30\n";
      entered(); return held;
    },
    wait: async () => {},
  });
  await reading;
  const stopped = sampler.stop();
  release("101 10\n201 30\n");
  await assert.rejects(stopped, /collection failed/);
});


test("the20ms target cadence includes collection work instead of adding20ms after it", async () => {
  let entered;
  const ready = new Promise((resolve) => { entered = resolve; });
  const times = [0, 7, 7];
  const sampler = startVideoRss({}, null, {
    clock: () => times.shift(),
    inventory: async () => new Set([101]),
    read: async () => "101 10\n",
    wait: (ms, signal) => {
      assert.equal(ms, 13); entered();
      return new Promise((_, reject) => signal.addEventListener("abort", () => reject(new Error("labelled stop")), { once: true }));
    },
  });
  await ready;
  const result = await sampler.stop();
  assert.equal(result.samples[0].at_ms, 7);
  assert.equal(result.sample_period_ms, 20);
});
