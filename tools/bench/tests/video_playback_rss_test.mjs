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

test("RSS parses KiB and an exited owned pid comes back missing, never a value", () => {
  const owned = new Set([101, 102, 201]);
  // Hand-computed: ps rss is KiB on the equipped host, so 10 KiB is
  // 10 * 1024 = 10240 bytes, 20 KiB is 20480 and 30 KiB is 30720.
  const full = parseVideoRss("101 10\n102 20\n201 30\n", owned);
  assert.deepEqual([...full.values], [[101, 10240], [102, 20480], [201, 30720]]);
  assert.deepEqual(full.missing, []);
  // 102 exited between the inventory and the read: the survivors stand and
  // the exited pid is named as missing instead of refusing the sample.
  const partial = parseVideoRss("101 10\n201 30\n", owned);
  assert.deepEqual([...partial.values], [[101, 10240], [201, 30720]]);
  assert.deepEqual(partial.missing, [102]);
  // An exited child that ps has not reaped yet is reported as a row with
  // RSS 0, with ps exit 0. There is no resident memory left to count, so
  // the row is the same event as an absent one: the pid comes back named
  // in missing, never as a reading and never as a refusal.
  const unreaped = parseVideoRss("101 10\n102 0\n201 30\n", owned);
  assert.deepEqual([...unreaped.values], [[101, 10240], [201, 30720]]);
  assert.deepEqual(unreaped.missing, [102]);
  assert.deepEqual(parseVideoRss("", owned).missing, [101, 102, 201]);
  assert.throws(() => parseVideoRss("101 10\n102 20\n201 30\n999 100\n", owned), /invalid/);
  assert.throws(() => parseVideoRss("101 10\n102 20\n201 30\n101 10\n", owned), /invalid/);
  assert.throws(() => parseVideoRss("101 10\n102 x\n", owned), /row/);
});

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

test("a read that lacks the root browser process still fails the run, even with stop already requested", async () => {
  let reads = 0, stopPromise = null, reportStop, release, sampler;
  const handed = new Promise((resolve) => { reportStop = resolve; });
  const held = new Promise((resolve) => { release = resolve; });
  sampler = startVideoRss({}, 201, {
    rootPid: 101,
    clock: () => 0,
    inventory: async () => new Set([101, 102, 201]),
    read: async () => {
      reads += 1;
      if (reads === 1) return "101 10\n102 20\n201 30\n";
      // The root browser process has died: its row and the child's come
      // back with RSS 0, exited but not yet reaped, while the viewer
      // server pid (201) survives. Stop is requested while this read is
      // still in flight. Survivors without the root cannot carry the
      // sample: a dead browser beside a living viewer server must fail
      // the run, never pass as a low reading.
      stopPromise = sampler.stop();
      reportStop();
      return held;
    },
    wait: async () => {},
  });
  await handed;
  release("101 0\n102 0\n201 30\n");
  await assert.rejects(stopPromise, /collection failed/);
});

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
