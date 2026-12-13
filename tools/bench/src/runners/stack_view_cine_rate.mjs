// The stack_view.cine_rate runner, F-301 AC24.
//
// The driver is `node packages/core/browser/stack.mjs --cine`, which runs two
// 512 by 512 CSS views at ratio 2 four times: series 1 in both views and
// series 1 beside series 2, each resident and cold with prefetch. This
// runner takes three driver runs, the definition's median of three, and
// refuses the observation when any run's document was hidden or any timed
// show in a resident run did not resolve resident.
//
// The recorded value is the lowest per-view median of presented shows per
// second over the four runs, the view the AC24 threshold of 29.5 per second
// is decided by. The per-view medians, the 50th and 95th percentile latency
// and the long task counts are the detail. The threshold itself is not
// checked here, since subjects.json keeps it out of the baseline.
//
// A figure exists only from the operator's equipped Mac batch. On any other
// host `run` refuses before a browser starts. Run it directly with
// --diagnostic for one headless development run that records nothing:
// node tools/bench/src/runners/stack_view_cine_rate.mjs --diagnostic

import { atClockPrecision, median } from "./wasm_cold_start.mjs";
import { diagnoseStackView, entryPoint, measureStackView } from "../stack_view_driver.mjs";

export const id = "stack_view.cine_rate";
export const MODE = "--cine";
export const RUNS = 3;

/** The driver's run labels, as the definition's two series pairings. */
export const SERIES = { split: "series 1 in both views", mixed: "series 1 and series 2" };

/** The median of three driver records, or a refusal. */
export function foldCine(records) {
  const cells = new Map();
  for (const record of records) {
    if (!Array.isArray(record.runs) || record.runs.length !== 4) {
      throw new Error("a cine record carries four runs, two pairings by resident and cold");
    }
    for (const run of record.runs) {
      if (!Object.hasOwn(SERIES, run.series)) throw new Error(`unknown cine pairing ${run.series}`);
      if (run.hidden !== false) {
        throw new Error("REFUSED: the document was hidden during a timed run, which refuses the observation");
      }
      if (run.unfocused !== false) {
        throw new Error("REFUSED: the page lost focus during a timed run, which refuses the observation");
      }
      if (!Array.isArray(run.views) || run.views.length !== 2) {
        throw new Error("a cine run carries two views");
      }
      for (const view of run.views) {
        if (run.cold && (view.coldFetches?.before !== 0 || view.coldFetches.missing !== 0 || view.coldFetches.repeated !== 0)) {
          throw new Error(`REFUSED: cold ${run.series} ${view.name} must fetch every index once from an empty cache: ${JSON.stringify(view.coldFetches)}`);
        }
        if (!run.cold && view.resident !== view.presented) {
          throw new Error(
            `REFUSED: ${view.resident} of ${view.presented} timed shows in the resident ` +
              `${run.series} run on ${view.name} resolved resident, which invalidates the run`,
          );
        }
        if (!(view.presented > 0) || view.p50 === null || view.p95 === null) {
          throw new Error(`the ${run.series} run on ${view.name} timed no show`);
        }
        const key = `${run.series}|${run.cold}|${view.name}`;
        const cell = cells.get(key) ?? {
          series: SERIES[run.series], cold: run.cold, view: view.name,
          perSecond: [], p50: [], p95: [], longTasks: [], coldFetches: [],
        };
        cell.perSecond.push(view.perSecond);
        cell.p50.push(view.p50);
        cell.p95.push(view.p95);
        cell.longTasks.push(run.longTasks);
        if (run.cold) cell.coldFetches.push(view.coldFetches);
        cells.set(key, cell);
      }
    }
  }
  const views = [...cells.values()].map((cell) => {
    if (cell.perSecond.length !== records.length) {
      throw new Error(`the ${cell.series} run on ${cell.view} is absent from a record`);
    }
    return {
      series: cell.series,
      run: cell.cold ? "cold with prefetch" : "resident",
      view: cell.view,
      per_second: median(cell.perSecond),
      p50_ms: atClockPrecision(median(cell.p50)),
      p95_ms: atClockPrecision(median(cell.p95)),
      long_tasks: median(cell.longTasks),
      samples_per_second: cell.perSecond,
      ...(cell.cold ? { cold_fetches: cell.coldFetches } : {}),
    };
  });
  return {
    value: Math.min(...views.map((view) => view.per_second)),
    detail: {
      statistic: "the lowest per-view median of three runs of presented shows per second",
      window_s: records[0].seconds,
      views,
    },
  };
}

export async function run(options = {}) {
  return measureStackView(id, MODE, foldCine, { runs: RUNS, ...options });
}

export async function diagnose() {
  return diagnoseStackView(id, MODE, foldCine);
}

entryPoint(import.meta.url, run, diagnose);
