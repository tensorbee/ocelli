import assert from "node:assert/strict";
import test from "node:test";
import { costs } from "../src/stack_summary.mjs";
import { processCost } from "../src/stack_single.mjs";
import { measure, pixelDifference, summarize, validColdCensus } from "../src/stack_trial.mjs";

test("a slow view cannot be hidden by its partner or one fast run", () => {
  const rows = [300, 294, 293].map((count) => ({ count, p50: 10, p95: 20, stepP50: 12, stepP95: 23 }));
  assert.equal(summarize(rows).pass, false);
  rows[1].count = 295;
  assert.equal(summarize(rows).pass, true);
  rows[1].p95 = rows[2].p95 = 33.5;
  assert.equal(summarize(rows).pass, false);
  assert.throws(() => summarize(rows.slice(1)));
});

test("only completed presentations inside the window qualify", () => {
  const rows = [98, 99, 0, 1].map((index, i) => ({ index, step: 98 + i, advanced: i * 5000 - 3, start: i * 5000 - 2, end: i * 5000, resident: true }));
  const view = { width: 512, height: 512, rows };
  assert.deepEqual(measure(view, 5000, true), { skipped: 0, gapP95: 5000, maxGap: 5000, count: 2, stepP50: 3, stepP95: 3, p50: 2, p95: 2 });
  rows[2].resident = false;
  assert.throws(() => measure(view, 5000, true), /resident miss/);
  rows[2].index = 99;
  assert.throws(() => measure(view, 5000, false), /shared cine index/);
  rows[2].step = 99;
  assert.throws(() => measure(view, 5000, false), /duplicate/);
});

test("both views must fetch every index exactly once", () => {
  const counts = Array(200).fill(1);
  assert.ok(validColdCensus(counts));
  assert.equal(validColdCensus(counts.slice(1)), false);
  counts[101] = 0;
  counts[115] = 2;
  assert.equal(validColdCensus(counts), false);
});

test("one changed pixel counts once across all four channels", () => {
  const pixels = [1, 2, 3, 255, 23, 24, 25, 255];
  assert.deepEqual(pixelDifference(pixels, [1, 2, 3, 255, 20, 26, 25, 255]), { different: 1, maximum: 3 });
  assert.throws(() => pixelDifference(pixels, pixels.slice(1)));
});

test("a prefetch wait cannot disappear from the trial latency gate", () => {
  const rows = Array.from({ length: 300 }, (_, i) => {
    const end = 50 + 33 * i;
    return { index: (i + 1) % 100, step: i + 1, start: end - 5, end, advanced: end - (i < 17 ? 42 : 32) };
  });
  const cell = measure({ rows, width: 512, height: 512 }, 0, false);
  assert.equal(cell.p95, 5);
  assert.equal(cell.stepP95, 42);
  assert.equal(summarize([cell, cell, cell]).pass, false);
});

test("CPU deltas need the same processes and RSS stays a separate observation", () => {
  const sample = (id, cpuTime, rssKiB) => ({ processes: [{ id, type: "renderer", cpuTime, rssKiB }] });
  const start = sample(1, 1, 100);
  assert.deepEqual(processCost(start, sample(1, 1.5, 125), 2), {
    cpuSeconds: 0.5, cpuMsPerFrame: 250, rssKiB: 125, rssDeltaKiB: 25,
  });
  const changed = processCost(start, sample(2, 1.5, 95), 1);
  assert.equal(changed.cpuSeconds, null);
  assert.equal(changed.cpuMsPerFrame, null);
  assert.equal(changed.rssDeltaKiB, -5);
  assert.throws(() => processCost(start, sample(1, 0.5, 100), 1));
  assert.throws(() => processCost(start, start, 0));
});

test("missing Chrome processes reduce the CPU sample count without removing RSS", () => {
  const rows = [12, null, 16].map((cpuMsPerFrame, i) =>
    ({ cpuMsPerFrame, rssKiB: 1024 * (i + 1), rssDeltaKiB: -512 }));
  assert.deepEqual(costs(rows), { cpuSamples: 2, cpuMsPerImage: 14, rssMiB: 2, deltaMiB: -0.5 });
  assert.equal(costs([rows[1]]).cpuMsPerImage, "");
  assert.throws(() => costs([]));
});
