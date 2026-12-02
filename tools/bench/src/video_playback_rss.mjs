// F-241 AC23's ps RSS instrument. Importing this module takes no sample.
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { performance } from "node:perf_hooks";
import { setTimeout } from "node:timers/promises";
import { processInventory } from "./comparison_run.mjs";

const exec = promisify(execFile);
export const VIDEO_RSS_PERIOD_MS = 20;

/** A complete owned-process reading. ps rss is KiB on the equipped host. An
 * owned pid absent from a successful ps read exited between the inventory
 * and the read, which Chrome children do as a matter of course, so it comes
 * back named in missing rather than as a refusal. */
export function parseVideoRss(text, expected) {
  const values = new Map();
  for (const line of text.split("\n")) {
    if (!line.trim()) continue;
    const row = /^\s*(\d+)\s+(\d+)\s*$/.exec(line);
    if (!row) throw new Error("video RSS sample has an invalid process row");
    const pid = Number(row[1]), bytes = Number(row[2]) * 1024;
    if (!expected.has(pid) || values.has(pid) || !Number.isSafeInteger(bytes) || bytes <= 0) throw new Error("video RSS sample has an invalid process value");
    values.set(pid, bytes);
  }
  const missing = [...expected].filter((pid) => !values.has(pid));
  return { values, missing };
}

async function readProcessRss(pids) {
  const { stdout } = await exec("ps", ["-o", "pid=,rss=", "-p", [...pids].join(",")], { maxBuffer: 1024 * 1024 });
  return stdout;
}

/** Start only inside an explicitly authorized acquisition window.
 * Inventory reuses F-223's actual owned browser family, including its decoder
 * and GPU processes, plus the Ocelli native PID when present. No global RSS
 * total or unrelated browser is included. Injected services are functional
 * controls, never acquisition results.
 */
export function startVideoRss(browser, nativePid = null, services = {}) {
  const inventory = services.inventory ?? processInventory;
  const read = services.read ?? readProcessRss;
  const clock = services.clock ?? (() => performance.now());
  const wait = services.wait ?? ((ms, signal) => setTimeout(ms, undefined, { signal }));
  const abort = new globalThis.AbortController(), samples = [];
  let stopped = false, failure = null, stopping = null;
  const start = clock();
  let nextAt = start;
  const running = (async () => {
    try {
      while (!stopped) {
        const pids = await inventory(browser, nativePid);
        if (!(pids instanceof Set) || !pids.size || [...pids].some((pid) => !Number.isSafeInteger(pid) || pid <= 0) ||
            (nativePid !== null && !pids.has(nativePid))) throw new Error("invalid owned process inventory");
        const { values, missing } = parseVideoRss(await read(pids), pids);
        // A Chrome child that exits between the inventory and the read is
        // normal: the sample counts the survivors and skips the missing
        // pids. A read that reports none of the owned family is the root
        // browser process gone, because its death takes the family with it,
        // and that stays a failure, as does the next inventory's CDP session
        // once the root has died.
        if (missing.length === pids.size) throw new Error("the owned browser process family is gone");
        if (stopped) break;
        const total = [...values.values()].reduce((sum, bytes) => sum + bytes, 0);
        if (!Number.isSafeInteger(total)) throw new Error("invalid owned RSS total");
        const at = clock() - start;
        if (!Number.isFinite(at) || at < 0 || at < (samples.at(-1)?.at_ms ?? 0)) throw new Error("invalid RSS sample clock");
        samples.push({ at_ms: at, total_bytes: total, processes: [...values] });
        if (!stopped) {
          const now = clock();
          nextAt = Math.max(nextAt + VIDEO_RSS_PERIOD_MS, now);
          try { await wait(Math.max(0, nextAt - now), abort.signal); }
          catch (error) { if (!stopped || !abort.signal.aborted) throw error; }
        }
      }
    } catch {
      // Do not disclose subprocess arguments or stderr through result records.
      // An in-flight inventory/read failure remains a failure after stop.
      failure = "video RSS collection failed";
    }
  })();
  return {
    stop() {
      stopping ??= (async () => {
        stopped = true;
        abort.abort();
        await running;
        if (failure || !samples.length) throw new Error(failure ?? "video RSS collection observed no process sample");
        return { sample_period_ms: VIDEO_RSS_PERIOD_MS, scope: "owned-browser-family-plus-native",
          sampled_peak_bytes: Math.max(...samples.map((sample) => sample.total_bytes)), samples };
      })();
      return stopping;
    },
  };
}
