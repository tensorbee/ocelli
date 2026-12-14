// Print one row per workload. Resource costs for cine cover both panels
// across the full playback, so report them once, separately from latency.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { processCost } from "./stack_single.mjs";
import { isEntryPoint } from "./paths.mjs";

function median(values) {
  assert.ok(values.length && values.every(Number.isFinite));
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return Number(((sorted[mid] + sorted[sorted.length - 1 - mid]) / 2).toFixed(2));
}

export function costs(rows) {
  const cpu = rows.map((r) => r.cpuMsPerFrame).filter((v) => v !== null);
  return { cpuSamples: cpu.length, cpuMsPerImage: cpu.length ? median(cpu) : "",
    rssMiB: median(rows.map((r) => r.rssKiB / 1024)),
    deltaMiB: median(rows.map((r) => r.rssDeltaKiB / 1024)) };
}

function summarize(out, mode, originals) {
  assert.ok(mode === "single" || mode === "full");
  const rows = [];
  function load(batch, label, series) {
    return [0, 1, 2].map((i) => JSON.parse(readFileSync(join(batch, label + "-" + series + "-" + i + ".json"), "utf8")));
  }
  for (const dpr of mode === "single" ? [1] : [1, 2]) {
    for (const series of ["CT", "PT"]) {
      for (const label of ["before", "after", "legacy"]) {
        const runs = load(join(out, "single" + dpr), label, series);
        for (const [i, action] of ["open", "next", "return"].entries()) {
          const steps = runs.map((r) => r.actions[i]);
          assert.ok(steps.every((a) => a.name === action));
          rows.push({ dpr, series, label, action, elapsedMs: median(steps.map((a) => a.elapsedMs)),
            requestMs: median(steps.map((a) => a.requestMs)), ...costs(steps) });
        }
      }
      if (mode === "single") continue;
      for (const label of ["before", "after", "legacy"]) {
        const batch = label === "before" ? originals[dpr - 1] : join(out, "cine" + dpr);
        const runs = load(batch, label === "legacy" ? "legacy" : "ocelli", series);
        assert.ok(runs.every((r) => r.dpr === dpr && r.second === series));
        const census = runs.every((r) => r.coldCounts.length === 200 && r.coldCounts.every((n) => n === 1));
        const common = { dpr, series: "CT/" + series, label };
        // Early baseline records have process snapshots but no derived costs.
        const playback = runs.map((r) => {
          const frames = r.views.reduce((sum, view) =>
            sum + view.rows.filter((frame) => frame.end >= r.start - 1000).length, 0);
          return processCost(r.before, r.after, frames);
        });
        rows.push({ ...common, action: "playback", ...costs(playback), census,
          indicatorsTotal: runs.every((r) => Array.isArray(r.indicators))
            ? runs.reduce((n, r) => n + r.indicators.length, 0) : "" });
        for (const action of ["cold", "resident"]) {
          for (const panel of [0, 1]) {
            const panels = runs.map((r) => r[action][panel]);
            const field = (key) => median(panels.map((r) => r[key]));
            rows.push({ ...common, action, panel, census: action === "cold" ? census : "", fps: field("count") / 10, p50Ms: field("p50"),
              p95Ms: field("p95"), stepP95Ms: field("stepP95"), gapP95Ms: panels.every((p) => Number.isFinite(p.gapP95)) ? field("gapP95") : "",
              skippedTotal: panels.reduce((n, r) => n + r.skipped, 0) });
          }
        }
      }
    }
  }
  const keys = [...new Set(rows.flatMap(Object.keys))];
  console.log(keys.join(","));
  for (const row of rows) console.log(keys.map((key) => row[key] ?? "").join(","));
}

if (isEntryPoint(import.meta.url)) summarize(process.argv[2], process.argv[3], process.argv.slice(4));
