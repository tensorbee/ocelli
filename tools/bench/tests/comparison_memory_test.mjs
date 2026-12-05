// F-295: a memory figure needs complete product cohorts in every declared phase.
import assert from "node:assert/strict";
import test from "node:test";
import { parseArgs } from "../run.mjs";
import { qualifyMemorySession, collectMemoryPairs } from "../src/comparison_memory.mjs";
import { runComparison } from "../src/comparison_run.mjs";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { memoryFramePixels } from "../src/viewer_work.mjs";

test("synthetic memory is explicit and cannot select equipped inputs or publication", () => {
  const options = parseArgs(["--compare-cornerstone", "--synthetic-memory"]);
  assert.equal(options.syntheticMemory, true);
  for (const extra of [["--pseudo", "/held"], ["--publish"], ["--colour-case", "rgb8"], ["--video", "--video-dir", "/clips"]]) {
    assert.throws(() => parseArgs(["--compare-cornerstone", "--synthetic-memory", ...extra]));
  }
  assert.throws(() => parseArgs(["--synthetic-memory"]));
});

test("synthetic memory refuses held environment inputs before reading or building", async () => {
  await assert.rejects(runComparison({ syntheticMemory: true,
    environment: { OCELLI_PSEUDO_DIR: "/held" } }), /equipped inputs/);
});

const PHASE_NAMES = ["baseline", "first-paint", "scroll", "windows", "released"];
function receipt(side = "ocelli") {
  const pids = side === "ocelli" ? [11, 12, 13, 14] : [11, 12, 13];
  return { side, browser_root_pid: 11, native_pid: side === "ocelli" ? 14 : null,
    interval_ms: 250, browser_version: "fixture", renderer: "fixture",
    sample_times_ms: [0, 260, 520, 780, 1040],
    sample_start_times_ms: [0, 260, 520, 780, 1040],
    inventories: PHASE_NAMES.map(() => [...pids]),
    samples: PHASE_NAMES.map(() => pids.map(pid => [pid, { footprint: 100, peak: 100 }])),
    phases: PHASE_NAMES.map((name, index) => ({ name, start_ms: index * 260, end_ms: index * 260 + 10 })),
    // PS3.3 C.11.2.1.2.1, stored0/240 with slope1/intercept0:
    // c40/w400 gives rounded102/255; c48/w400 gives97/251.
    // Frame150 is 128+16+4+2, so bits1,2,4,7 are high.
    attribution: { released: true,
      scroll: { keys: 150, frames: 2, blank: 0, presented_indices: [0, 75, 150],
        witness: { index: 150, requested_index: 150, name: "ct-0150.dcm", size: 525000, rows: 512, columns: 512,
          samples: Array.from({ length: 13 }, (_, index) => [0, 2, 3, 5, 8].includes(index) ? [255, 255, 255, 255] : [102, 102, 102, 255]) } },
      first_paint: { witness: { index: 0, requested_index: 0, name: "ct-0000.dcm", size: 525000, rows: 512, columns: 512,
        samples: Array.from({ length: 13 }, (_, index) => [index === 0 ? 255 : 102, index === 0 ? 255 : 102, index === 0 ? 255 : 102, 255]) } },
      windows: { witness: { index: 150, requested_index: 150, name: "ct-0150.dcm", size: 525000, rows: 512, columns: 512,
        samples: Array.from({ length: 13 }, (_, index) => [0, 2, 3, 5, 8].includes(index) ? [251, 251, 251, 255] : [97, 97, 97, 255]) } },
    },
  };
}

test("phase coverage rejects missing GPU/native bytes and a release sampled too early", () => {
  assert.equal(qualifyMemorySession(receipt()).figures.sampled_peak, 400);
  const missing = receipt(); missing.samples[2].pop();
  assert.throws(() => qualifyMemorySession(missing), /cohort/);
  const missingRoot = receipt(); missingRoot.inventories[1].shift(); missingRoot.samples[1].shift();
  assert.throws(() => qualifyMemorySession(missingRoot), /cohort/);
  const early = receipt(); early.phases[4].start_ms = 1041;
  assert.throws(() => qualifyMemorySession(early), /phase/);
  const inFlight = receipt(); inFlight.sample_start_times_ms[4] = 1035;
  assert.throws(() => qualifyMemorySession(inFlight), /phase/);
  const overlapping = receipt(); overlapping.phases[1].start_ms = 5;
  assert.throws(() => qualifyMemorySession(overlapping), /phase/);
  const dropped = receipt(); dropped.phases.pop();
  assert.throws(() => qualifyMemorySession(dropped), /phase/);
  const changedCollector = receipt(); changedCollector.interval_ms = 1;
  assert.throws(() => qualifyMemorySession(changedCollector), /interval/);
});

test("key dispatch alone and another slice's pixels cannot qualify the memory workload", () => {
  const noMovement = receipt();
  noMovement.attribution.scroll = { keys: 150, frames: 0, blank: 0, presented_indices: [0] };
  assert.throws(() => qualifyMemorySession(noMovement), /scroll/);
  const stale = receipt();
  stale.attribution.windows.witness.samples[2] = [97, 97, 97, 255];
  assert.throws(() => qualifyMemorySession(stale), /marker/);
  const unsatisfied = receipt(); unsatisfied.attribution.windows.witness.requested_index = 151;
  assert.throws(() => qualifyMemorySession(unsatisfied), /identity/);
});

test("a valid window redraw cannot hide a missing or stale terminal scroll bitmap", () => {
  const missing = receipt();
  delete missing.attribution.scroll.witness;
  assert.throws(() => qualifyMemorySession(missing), /identity/);

  const stale = receipt();
  stale.attribution.scroll.witness.samples = stale.attribution.first_paint.witness.samples.map(rgba => [...rgba]);
  assert.throws(() => qualifyMemorySession(stale), /marker/);
});

test("the private physical marker has hand-derived guard cells and binary513", () => {
  const pixels = memoryFramePixels(513);
  // 513=512+1, so only bits0 and9 are high. Cell0 is the high guard,
  // cells1..11 hold bits0..10 and cell12 is the low guard.
  const samples = Array.from({ length: 13 }, (_, cell) => pixels.readUInt16LE((24 * 512 + 24 + cell * 32) * 2));
  assert.deepEqual(samples, [240, 240, 0, 0, 0, 0, 0, 0, 0, 0, 240, 0, 0]);
  assert.equal(pixels.readUInt16LE(0), 50);
  assert.throws(() => memoryFramePixels(-1), /frame index/);
  assert.throws(() => memoryFramePixels(1693), /frame index/);
});

test("three complete pairs alternate and cannot qualify a different browser or partial run", async () => {
  const calls = [];
  const environment = { version: "fixture", renderer: "fixture" };
  const observed = await collectMemoryPairs(async (side, trial) => {
    calls.push([side, trial]); return receipt(side);
  }, environment);
  assert.equal(observed.sessions.length, 6);
  assert.deepEqual(calls, [
    ["ocelli", 1], ["cornerstone", 1], ["cornerstone", 2],
    ["ocelli", 2], ["ocelli", 3], ["cornerstone", 3],
  ]);
  let index = 0;
  await assert.rejects(collectMemoryPairs(async side => {
    const value = receipt(side); if (++index === 6) value.browser_version = "other"; return value;
  }, environment), /environment/);
  await assert.rejects(collectMemoryPairs(async side => {
    const value = receipt(side); value.phases = []; return value;
  }, environment), /phase/);
});

test("synthetic controller owns only its reports and refuses pixel failure before measurement", async () => {
  const out = await mkdtemp(join(tmpdir(), "memory-controller-"));
  const context = { syntheticMemory: true, environment: {}, build: false, out };
  let measurements = 0;
  const prepare = async () => ({ directories: { "synthetic-ct": "/generated" },
    denySet: {}, selections: {}, count: 1693, identity: "a".repeat(64) });
  const metadata = [{ version: "fixture", renderer: "fixture", defaults: {} },
    { version: "fixture", renderer: "fixture", defaults: {} }];
  const services = { exclusive: async () => {}, prepare, build: async () => ({}),
    checkPixels: async () => ({ metadata, verdict: { passes: true, low_information: false } }),
    measureMemory: async (_measure, environment) => {
      measurements += 1;
      return collectMemoryPairs(async side => receipt(side), environment);
    } };
  try {
    await writeFile(join(out, "comparison.json"), "standing equipped record");
    const result = await runComparison(context, services);
    assert.equal(result.record.scope, "generated-ct-only");
    assert.equal(result.record.sessions.length, 6);
    assert.equal(measurements, 1);
    assert.equal(await readFile(join(out, "comparison.json"), "utf8"), "standing equipped record");
    await assert.rejects(runComparison(context, { ...services,
      checkPixels: async () => ({ metadata: metadata.map(entry => ({ ...entry, renderer: "other renderer" })),
        verdict: { passes: true, low_information: false } }),
    }), /comparison could not complete/);
    assert.equal(measurements, 2);
    await assert.rejects(readFile(join(out, "synthetic-memory.json"), "utf8"), { code: "ENOENT" });
    const refused = await runComparison(context, { ...services,
      checkPixels: async () => ({ metadata, verdict: { passes: false, low_information: true } }),
    });
    assert.equal(refused.state, "refused_pixels");
    assert.equal(measurements, 2);
    assert.equal(JSON.parse(await readFile(join(out, "synthetic-memory.json"), "utf8")).state, "refused_pixels");
    assert.equal(await readFile(join(out, "comparison.json"), "utf8"), "standing equipped record");
    const environment = await runComparison(context, { ...services,
      checkPixels: async () => ({ metadata, environmentRefusal: "environment_mismatch" }),
    }).catch(error => error);
    assert.match(environment.message, /different versions or renderers/);
    assert.equal(measurements, 2);
    assert.equal(await readFile(join(out, "comparison.json"), "utf8"), "standing equipped record");
  } finally { await rm(out, { recursive: true, force: true }); }
});
