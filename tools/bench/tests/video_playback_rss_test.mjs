import { test } from "node:test";
import assert from "node:assert/strict";
import { parseVideoRss, startVideoRss } from "../src/video_playback_rss.mjs";

// Every service below is labelled injected data. No process inventory, RSS,
// performance clock, browser or real sampler timer is run by these controls.
// The bound below exists so a mutation that starves a handoff turns the test
// red instead of hanging the suite: on the green path it never fires.
function withinBound(promise) {
  let timer;
  return Promise.race([
    promise,
    new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error("labelled sampler handoff bound exceeded")), 1000);
    }),
  ]).finally(() => clearTimeout(timer));
}

test("RSS requires every owned process without a qualified browser root", () => {
  const owned = new Set([101, 102, 201]);
  assert.deepEqual([...parseVideoRss("101 10\n102 20\n201 30\n", owned)],
    [[101, 10240], [102, 20480], [201, 30720]]);
  assert.throws(() => parseVideoRss("101 10\n201 30\n", owned),
    { message: "video RSS sample omitted an owned process" });
  assert.throws(() => parseVideoRss("101 10\n102 0\n201 30\n", owned),
    { message: "video RSS sample has an invalid process value" });
});

test("RSS skips exited browser children when the qualified root is still alive", () => {
  const owned = new Set([101, 102, 201]);
  const survivors = [[101, 10240], [201, 30720]];
  // Both successful ps outputs describe the same exit, before and after reaping.
  assert.deepEqual([...parseVideoRss("101 10\n201 30\n", owned, 101)], survivors);
  assert.deepEqual([...parseVideoRss("101 10\n102 0\n201 30\n", owned, 101)], survivors);
  assert.throws(() => parseVideoRss("102 20\n201 30\n", owned, 101),
    { message: "the root browser process is missing from the RSS sample" });
  assert.throws(() => parseVideoRss("101 0\n102 20\n201 30\n", owned, 101),
    { message: "the root browser process is missing from the RSS sample" });
  assert.throws(() => parseVideoRss("101 10\n102 20\n201 30\n999 100\n", owned, 101), /invalid/);
  assert.throws(() => parseVideoRss("101 10\n102 20\n201 30\n101 10\n", owned, 101), /invalid/);
  assert.throws(() => parseVideoRss("101 10\n102 x\n", owned, 101), /row/);
});

// One ps read may name an owned PID only once, even when a row reports exit.
for (const [first, second] of [[0, 20], [20, 0], [0, 0]]) {
  test(`RSS rejects duplicate PID rows reporting ${first} then ${second} KiB`, () => {
    const owned = new Set([101, 102, 201]);
    assert.throws(() => parseVideoRss(`101 10\n102 ${first}\n102 ${second}\n201 30\n`, owned, 101),
      { message: "video RSS sample has an invalid process value" });
  });
}

test("the sampler keeps the whole owned scope and stop aborts its20ms wait once", async () => {
  let waited, calls = 0;
  const ready = new Promise((resolve) => { waited = resolve; });
  const browser = { labelled: true };
  const sampler = startVideoRss(browser, 201, {
    rootPid: 101,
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

test("a child that exits between inventory and read is skipped for that sample and the survivors carry it", async () => {
  let reads = 0, waits = 0, stopPromise = null, reportStop, sampler;
  const handed = new Promise((resolve) => { reportStop = resolve; });
  sampler = startVideoRss({}, 201, {
    rootPid: 101,
    clock: () => 0,
    inventory: async () => new Set([101, 102, 201]),
    read: async () => {
      reads += 1;
      // 102 exited between this sample's inventory and its read, which ps
      // answers by reporting the survivors only, with exit code 0.
      return reads === 1 ? "101 10\n102 20\n201 30\n" : "101 10\n201 30\n";
    },
    wait: async () => {
      waits += 1;
      // The second wait happens only after the survivor sample was pushed,
      // so stopping here leaves exactly the two samples this test asserts.
      if (waits === 2) { stopPromise = sampler.stop(); reportStop(); }
    },
  });
  await withinBound(handed);
  const result = await stopPromise;
  // Hand-computed sample totals: 10 + 20 + 30 = 60 KiB = 61440 bytes for the
  // first sample, then the survivors 10 + 30 = 40 KiB = 40960 bytes.
  assert.deepEqual(result.samples.map((row) => row.total_bytes), [61440, 40960]);
  assert.deepEqual(result.samples[1].processes, [[101, 10240], [201, 30720]]);
  assert.equal(result.sampled_peak_bytes, 61440);
});

for (const [owner, secondSample] of [
  ["browser root", "101 0\n102 0\n201 30\n"],
  ["native viewer", "101 10\n102 20\n201 0\n"],
]) {
  test(`a read without the ${owner} fails the run even if stop is already requested`, async () => {
    let reads = 0, stopPromise = null, reportStop, release, sampler;
    const handed = new Promise((resolve) => { reportStop = resolve; });
    const held = new Promise((resolve) => { release = resolve; });
    sampler = startVideoRss({}, 201, {
      rootPid: 101,
      clock: () => 0,
      inventory: async () => new Set([101, 102, 201]),
      read: async () => {
        if (++reads === 1) return "101 10\n102 20\n201 30\n";
        stopPromise = sampler.stop();
        reportStop();
        return held;
      },
      wait: async () => {},
    });
    await withinBound(handed);
    release(secondSample);
    await assert.rejects(stopPromise, /collection failed/);
  });
}

test("a read that fails outright still fails the run", async () => {
  let reads = 0, stopPromise = null, reportStop, sampler;
  const handed = new Promise((resolve) => { reportStop = resolve; });
  sampler = startVideoRss({}, 201, {
    rootPid: 101,
    clock: () => 0,
    inventory: async () => new Set([101, 201]),
    read: async () => {
      reads += 1;
      if (reads > 1) {
        // Stop is requested first so the run ends through the failure path
        // the refusal produces, not through an already-stopped clean exit.
        stopPromise = sampler.stop();
        reportStop();
        throw new Error("labelled ps refusal");
      }
      return "101 10\n201 30\n";
    },
    wait: async () => {},
  });
  await handed;
  await assert.rejects(stopPromise, /collection failed/);
});

test("an inventory failure after a good sample still fails the run", async () => {
  let inventories = 0, stopPromise = null, reportStop, sampler;
  const handed = new Promise((resolve) => { reportStop = resolve; });
  sampler = startVideoRss({}, 201, {
    rootPid: 101,
    clock: () => 0,
    inventory: async () => {
      inventories += 1;
      if (inventories > 1) {
        stopPromise = sampler.stop();
        reportStop();
        throw new Error("labelled inventory refusal");
      }
      return new Set([101, 201]);
    },
    read: async () => "101 10\n201 30\n",
    wait: async () => {},
  });
  await handed;
  await assert.rejects(stopPromise, /collection failed/);
});

test("no owned process at all is refused before any read", async () => {
  let reads = 0;
  const sampler = startVideoRss({}, null, {
    rootPid: 101,
    clock: () => 0,
    inventory: async () => new Set(),
    read: async () => { reads += 1; throw new Error("must not read an empty inventory"); },
    wait: async () => {},
  });
  await assert.rejects(sampler.stop(), /collection failed/);
  // Refused by the inventory's own size guard, so no read ran: an empty
  // inventory has no family to read and the guard is the only pre-read
  // check this shape reaches.
  assert.equal(reads, 0);
});

test("an invalid root process pid is refused before any read", async () => {
  let reads = 0;
  const sampler = startVideoRss({}, null, {
    rootPid: 0,
    clock: () => 0,
    inventory: async () => { reads += 1; return new Set([101]); },
    read: async () => "101 10\n",
    wait: async () => {},
  });
  await assert.rejects(sampler.stop(), /collection failed/);
  assert.equal(reads, 0);
});

test("the20ms target cadence includes collection work instead of adding20ms after it", async () => {
  let entered;
  const ready = new Promise((resolve) => { entered = resolve; });
  const times = [0, 7, 7];
  const sampler = startVideoRss({}, null, {
    rootPid: 101,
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
