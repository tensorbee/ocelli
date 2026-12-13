// The stack_view runners, F-301 AC24 and AC25 and F-305 AC6. Every expected
// value here comes from the subject definitions in tools/bench/subjects.json
// and the notes beside them, never from a measurement.

import assert from "node:assert/strict";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import {
  figureRefusal,
  isDebugModule,
  parseDriverRecord,
  RECORD_PREFIX,
  runDriver,
  subjectTiers,
} from "../src/stack_view_driver.mjs";
import * as cine from "../src/runners/stack_view_cine_rate.mjs";
import * as memory from "../src/runners/stack_view_worker_memory.mjs";
import * as skew from "../src/runners/stack_view_overlay_skew.mjs";

const RUNNERS = [
  [cine, "stack_view.cine_rate", "--cine"],
  [memory, "stack_view.worker_memory", "--memory"],
  [skew, "stack_view.overlay_skew", "--overlay-skew"],
];

test("each runner names its subject and its driver mode", () => {
  for (const [module, id, mode] of RUNNERS) {
    assert.equal(module.id, id);
    assert.equal(module.MODE, mode);
    assert.equal(typeof module.run, "function");
    assert.equal(typeof module.diagnose, "function");
    assert.deepEqual(subjectTiers(id), ["C"]);
  }
});

const equipped = {
  OCELLI_F262_EQUIPPED: "1",
  OCELLI_F262_CHROME_VERSION: "123.0.4567.89",
};

test("each Linux stack runner refuses an unqualified figure before building", async () => {
  for (const [module, id] of RUNNERS) {
    assert.equal(figureRefusal(id, { platform: "linux", tiers: ["C"], env: equipped }), null);
    for (const env of [
      {},
      { ...equipped, OCELLI_F262_EQUIPPED: "0" },
      { ...equipped, OCELLI_F262_CHROME_VERSION: "" },
      { ...equipped, OCELLI_F262_CHROME_VERSION: "stable" },
    ]) {
      await assert.rejects(
        () => module.run({ platform: "linux", build: true, env }),
        /^Error: REFUSED: .*requires equipped macOS or Linux/,
      );
    }
  }
});

test("figures use tier C on qualified systems", () => {
  assert.equal(figureRefusal("x", { platform: "darwin", tiers: ["C"] }), null);
  assert.match(figureRefusal("x", { platform: "win32", tiers: ["C"], env: equipped }), /requires equipped macOS or Linux/);
  assert.match(figureRefusal("x", { platform: "darwin", tiers: ["A"] }), /CPU raster/);
  assert.match(figureRefusal("x", { platform: "linux", tiers: ["A", "C"], env: equipped }), /CPU raster/);
});

test("exactly one record line for the requested mode", () => {
  const line = `${RECORD_PREFIX}${JSON.stringify({ mode: "--memory", budget: 1 })}`;
  assert.equal(parseDriverRecord(`noise\n${line}\nmore\n`, "--memory").budget, 1);
  assert.throws(() => parseDriverRecord("noise\n", "--memory"), /0 OCELLI_STACK_JSON lines/);
  assert.throws(() => parseDriverRecord(`${line}\n${line}\n`, "--memory"), /2 OCELLI_STACK_JSON lines/);
  assert.throws(() => parseDriverRecord(line, "--cine"), /not --cine/);
});

test("the driver receives the approved Chrome version for a headed run", async () => {
  const root = await mkdtemp(join(tmpdir(), "ocelli-stack-runner-"));
  try {
    const driver = join(root, "driver.mjs");
    await writeFile(driver, `console.log(${JSON.stringify(RECORD_PREFIX)} + JSON.stringify({
      mode: "--memory", chromium: process.env.OCELLI_F262_CHROME_VERSION,
      headed: process.env.OCELLI_STACK_HEADED,
    }));\n`);
    const { record } = await runDriver("--memory", { headed: true, driver, env: equipped });
    assert.deepEqual(record, { mode: "--memory", chromium: equipped.OCELLI_F262_CHROME_VERSION, headed: "1" });
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("a failed driver leaves its emitted measurement on the refusal", async () => {
  const root = await mkdtemp(join(tmpdir(), "ocelli-stack-runner-"));
  try {
    const line = RECORD_PREFIX + JSON.stringify({ mode: "--memory", atHundred: 0, atTwoHundred: 65536 });
    const driver = join(root, "driver.mjs");
    await writeFile(driver, `console.log(${JSON.stringify(line)}); process.exitCode = 1;\n`);
    await assert.rejects(runDriver("--memory", { headed: true, driver }), (error) => {
      assert.match(error.message, /exited 1/u);
      assert.ok(error.message.includes(line));
      return true;
    });
  } finally {
    await rm(root, { recursive: true });
  }
});

test("a module with a name section is a debug build", () => {
  const header = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
  // Custom section 0, payload 5 bytes: name length 4, then "name".
  const named = [...header, 0x00, 0x05, 0x04, 0x6e, 0x61, 0x6d, 0x65];
  assert.equal(isDebugModule(new Uint8Array(header)), false);
  assert.equal(isDebugModule(new Uint8Array(named)), true);
});

function cineView(name, perSecond, { resident = perSecond * 10, p50 = 5, p95 = 9 } = {}) {
  return { name, presented: perSecond * 10, perSecond, p50, p95, resident,
    coldFetches: { before: 0, missing: 0, repeated: 0 } };
}
function cineRecord(rates, overrides = {}) {
  const runs = [];
  for (const series of ["split", "mixed"]) {
    for (const cold of [false, true]) {
      runs.push({
        series, cold, hidden: false, unfocused: false, longTasks: 1,
        views: [cineView("left", rates.left), cineView("right", rates.right)],
        ...(overrides[`${series}|${cold}`] ?? {}),
      });
    }
  }
  return { mode: "--cine", seconds: 10, runs };
}

test("cine takes the median of three runs and records the lowest view", () => {
  const records = [cineRecord({ left: 30, right: 29 }), cineRecord({ left: 28, right: 30 }), cineRecord({ left: 30, right: 30 })];
  const folded = cine.foldCine(records);
  // left medians 30, right medians 30 in every cell, so the lowest is 30.
  assert.equal(folded.value, 30);
  assert.equal(folded.detail.views.length, 8);
  const slower = cine.foldCine([cineRecord({ left: 29, right: 30 }), cineRecord({ left: 29, right: 30 }), cineRecord({ left: 30, right: 30 })]);
  assert.equal(slower.value, 29);
});

test("a hidden document refuses the cine observation", () => {
  const hidden = cineRecord({ left: 30, right: 30 }, { "mixed|true": { hidden: true } });
  assert.throws(() => cine.foldCine([hidden]), /REFUSED: the document was hidden/);
});

test("a loss of focus refuses an otherwise valid cine observation", () => {
  const unfocused = cineRecord({ left: 30, right: 30 }, { "mixed|true": { unfocused: true } });
  assert.throws(() => cine.foldCine([unfocused]), /REFUSED: the page lost focus/);
});

test("both cold cine views must start empty and fetch every index once", () => {
  for (const field of ["before", "missing", "repeated"]) {
    const record = cineRecord({ left: 30, right: 30 });
    const view = record.runs.find((run) => run.series === "split" && run.cold).views[1];
    view.coldFetches[field] = 1;
    assert.throws(() => cine.foldCine([record]), /REFUSED: cold split right must fetch every index once/);
  }
});

test("a non-resident timed show in the resident run refuses the cine observation", () => {
  const record = cineRecord({ left: 30, right: 30 }, {
    "split|false": { views: [cineView("left", 30, { resident: 299 }), cineView("right", 30)] },
  });
  assert.throws(() => cine.foldCine([record]), /REFUSED: 299 of 300 timed shows/);
  // The cold run is expected to fetch, so the same count there is not refused.
  const cold = cineRecord({ left: 30, right: 30 }, {
    "split|true": { views: [cineView("left", 30, { resident: 0 }), cineView("right", 30)] },
  });
  assert.equal(cine.foldCine([cold]).value, 30);
});

const MEMORY = { mode: "--memory", frameBytes: 16384, budget: 131072, readings: 40, maxUsed: 131072, atHundred: 2097152, atTwoHundred: 2097152 };

test("worker memory records the largest cache use, with the render worker growth beside it", () => {
  const folded = memory.foldMemory([MEMORY]);
  assert.equal(folded.value, 131072);
  assert.equal(folded.detail.render_memory_growth_bytes, 0);
  assert.equal(folded.detail.budget_bytes, 131072);
});

test("worker memory refuses a reading over budget, no reading and a non-integer", () => {
  assert.throws(() => memory.foldMemory([{ ...MEMORY, maxUsed: 131073 }]), /exceeds the budget/);
  assert.throws(() => memory.foldMemory([{ ...MEMORY, readings: 0, maxUsed: 0 }]), /no cache.pressure reading/);
  assert.throws(() => memory.foldMemory([{ ...MEMORY, atHundred: null }]), /atHundred/);
  assert.throws(() => memory.foldMemory([{ ...MEMORY, atTwoHundred: MEMORY.atHundred + MEMORY.frameBytes + 1 }]), /over the 16384-byte bound/);
});

const SKEW = { mode: "--overlay-skew", ratio: 2, captured: 50, over: 3, ahead: 2, lead: 4, lag: 2, settleMs: 20, captureRequestMs: 100.1, settled: 0.5, settledSigned: -0.5 };

test("overlay skew records the largest absolute drag offset with the settle beside it", () => {
  // The value is max(|largest lead|, |largest lag|). A lead of 4 and a lag
  // of 2 records 4, a lead of 2 and a lag of 6 records 6.
  const folded = skew.foldOverlaySkew([SKEW]);
  assert.equal(folded.value, 4);
  assert.equal(skew.foldOverlaySkew([{ ...SKEW, lead: 2, lag: 6 }]).value, 6);
  assert.equal(folded.detail.settled_device_px, 0.5);
  assert.equal(folded.detail.capture_request_after_on_view_ms, 100.1);
  assert.equal(folded.detail.frames_over_one_ahead, 2);
});

test("overlay skew refuses a settled offset over one device pixel and keeps one at it", () => {
  // F-305 AC6: at most one device pixel 100 ms after the last change.
  assert.throws(() => skew.foldOverlaySkew([{ ...SKEW, settled: 1.01 }]), /REFUSED: .* 1.01 device px/);
  assert.equal(skew.foldOverlaySkew([{ ...SKEW, settled: 1 }]).value, 4);
});

test("overlay skew refuses an unmeasured settle and an empty screencast", () => {
  assert.throws(() => skew.foldOverlaySkew([{ ...SKEW, settled: null }]), /no offset was measured/);
  assert.throws(() => skew.foldOverlaySkew([{ ...SKEW, captured: 0 }]), /captured no measurable frame/);
});

test("overlay skew refuses a missed sampling deadline even when the late image is aligned", () => {
  assert.throws(() => skew.foldOverlaySkew([{ ...SKEW, captureRequestMs: 400, settled: 0 }]), /outside the first 60 Hz frame/);
  assert.throws(() => skew.foldOverlaySkew([{ ...SKEW, captureRequestMs: 99.9 }]), /outside the first 60 Hz frame/);
  assert.equal(skew.foldOverlaySkew([{ ...SKEW, captureRequestMs: 100 }]).value, 4);
});
