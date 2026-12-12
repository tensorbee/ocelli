// The stack_view.worker_memory runner, F-301 AC25.
//
// The driver is `node packages/core/browser/stack.mjs --memory`, which shows
// a 17 frame synthetic stack 200 times in one view under a budget of eight
// 64 by 64 frames, reads every cache.pressure event on the host, and reads
// the render worker's memory.buffer.byteLength after show 100 and show 200.
// The driver asserts both halves of the criterion and exits non-zero when
// either fails. The refusal includes any recorded failing observation.
//
// The recorded value is the largest cache `used` across the pressure
// readings, in bytes. The render worker's two readings and their growth are
// the detail. The growth is not the value because it is zero whenever the
// render module does not grow, and a zero baseline cannot carry the
// fractional tolerance ci/bench-baseline.json compares against.
//
// A figure exists only from the operator's equipped Mac batch. On any other
// host `run` refuses before a browser starts. Run it directly with
// --diagnostic for one headless development run that records nothing:
// node tools/bench/src/runners/stack_view_worker_memory.mjs --diagnostic

import { diagnoseStackView, entryPoint, measureStackView } from "../stack_view_driver.mjs";

export const id = "stack_view.worker_memory";
export const MODE = "--memory";

/** One driver record as a value and its detail, or a refusal. */
export function foldMemory(records) {
  if (records.length !== 1) throw new Error("the memory subject takes one driver run");
  const [record] = records;
  for (const field of ["frameBytes", "budget", "readings", "maxUsed", "atHundred", "atTwoHundred"]) {
    if (!Number.isInteger(record[field])) {
      throw new Error(`the memory record's ${field} is ${JSON.stringify(record[field])}, not an integer`);
    }
  }
  if (record.readings < 1 || record.maxUsed < 1) {
    throw new Error("the memory run heard no cache.pressure reading, so it observed no cache use");
  }
  if (record.maxUsed > record.budget) {
    throw new Error(`REFUSED: cache used ${record.maxUsed} exceeds the budget ${record.budget}`);
  }
  const growth = record.atTwoHundred - record.atHundred;
  if (growth > record.frameBytes) {
    throw new Error(`REFUSED: render worker memory grew by ${growth} bytes, over the ${record.frameBytes}-byte bound`);
  }
  return {
    value: record.maxUsed,
    detail: {
      statistic: "the largest cache used across every cache.pressure reading over 200 shows",
      budget_bytes: record.budget,
      frame_bytes: record.frameBytes,
      pressure_readings: record.readings,
      render_memory_after_100_bytes: record.atHundred,
      render_memory_after_200_bytes: record.atTwoHundred,
      render_memory_growth_bytes: growth,
    },
  };
}

export async function run(options = {}) {
  return measureStackView(id, MODE, foldMemory, options);
}

export async function diagnose() {
  return diagnoseStackView(id, MODE, foldMemory);
}

entryPoint(import.meta.url, run, diagnose);
