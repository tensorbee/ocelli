// F-295 synthetic-only process footprint receipts. No equipped-study selection.
import { FOOTPRINT_PERIOD, memoryFigures, summarise } from "./comparison.mjs";

const PHASES = ["baseline", "first-paint", "scroll", "windows", "released"];
const finite = value => Number.isFinite(value) && value >= 0;
const pid = value => Number.isSafeInteger(value) && value > 0;

export const MEMORY_MARKER_POINTS = Array.from({ length: 13 }, (_, cell) => [24 + cell * 32, 24]);

/** Marker arithmetic derives from PS3.3 C.11.2.1.2.1, LINEAR, w400.
 * The existing monochrome1-LSB bound in HLD25.1 covers raster quantisation.
 * This is an instrument witness, not a second product LUT implementation.
 */
export function qualifyMemoryWitness(witness, index, center) {
  if (!Number.isSafeInteger(index) || index < 0 || index >= 1693 || !Number.isFinite(center) ||
      !witness || witness.index !== index || witness.requested_index !== index ||
      witness.name !== `ct-${String(index).padStart(4, "0")}.dcm` ||
      !Number.isSafeInteger(witness.size) || witness.size <= 0 ||
      witness.rows !== 512 || witness.columns !== 512) {
    throw new Error("synthetic memory frame identity did not settle");
  }
  if (!Array.isArray(witness.samples) || witness.samples.length !== 13) throw new Error("synthetic memory marker was not observed");
  for (let cell = 0; cell < 13; cell += 1) {
    const stored = cell === 0 || (cell < 12 && ((index >>> (cell - 1)) & 1)) ? 240 : 0;
    const expected = Math.round(Math.min(255, Math.max(0, ((stored - (center - 0.5)) / 399 + 0.5) * 255)));
    const rgba = witness.samples[cell];
    if (!Array.isArray(rgba) || rgba.length !== 4 || rgba[3] !== 255 ||
        rgba.slice(0, 3).some(value => !Number.isInteger(value) || value < 0 || value > 255 || Math.abs(value - expected) > 1)) {
      throw new Error("synthetic memory marker pixels identify a different frame or window");
    }
  }
}

export function qualifyMemoryScroll(scroll) {
  if (!scroll || !Number.isInteger(scroll.keys) || scroll.keys < 120 || scroll.keys > 150 ||
      !Number.isInteger(scroll.frames) || scroll.frames <= 0 || scroll.blank !== 0 ||
      !Array.isArray(scroll.presented_indices) || scroll.presented_indices[0] !== 0 ||
      scroll.presented_indices.length !== scroll.frames + 1 ||
      scroll.presented_indices.some((value, index, rows) => !Number.isInteger(value) ||
        value < 0 || value > scroll.keys || (index > 0 && value <= rows[index - 1]))) {
    throw new Error("synthetic memory scroll did not present its workload");
  }
}

/** A phase is measured only by a complete process sample inside its interval.
 * Owner counters remain separate attribution and never replace process bytes.
 */
export function qualifyMemorySession(session) {
  const { side, browser_root_pid: root, native_pid: native, samples, inventories,
    sample_times_ms: times, sample_start_times_ms: starts, phases, interval_ms: interval } = session;
  if (!["ocelli", "cornerstone"].includes(side) || !pid(root) ||
      (side === "ocelli" ? !pid(native) || native === root : native !== null)) {
    throw new Error("synthetic memory has an invalid product cohort");
  }
  if (interval !== FOOTPRINT_PERIOD) throw new Error("synthetic memory has an invalid sampler interval");
  if (!Array.isArray(samples) || !samples.length || !Array.isArray(inventories) ||
      inventories.length !== samples.length || !Array.isArray(times) || times.length !== samples.length ||
      !Array.isArray(starts) || starts.length !== samples.length) {
    throw new Error("synthetic memory lacks complete cohort samples");
  }
  const maps = samples.map((rows, index) => {
    const requested = inventories[index];
    if (!finite(times[index]) || !finite(starts[index]) || starts[index] > times[index] ||
        (index && starts[index] - times[index - 1] < interval) ||
        !Array.isArray(requested) || requested.some(value => !pid(value)) ||
        new Set(requested).size !== requested.length || !requested.includes(root) ||
        (native !== null && !requested.includes(native)) || !Array.isArray(rows) ||
        rows.length !== requested.length || rows.some(row => !Array.isArray(row) || row.length !== 2)) {
      throw new Error("synthetic memory has an incomplete product cohort");
    }
    const map = new Map(rows);
    if (map.size !== requested.length || requested.some(value => !map.has(value)) ||
        [...map].some(([key, value]) => !pid(key) || !Number.isSafeInteger(value?.footprint) ||
          value.footprint <= 0 || !Number.isSafeInteger(value?.peak) || value.peak < value.footprint)) {
      throw new Error("synthetic memory has an incomplete product cohort");
    }
    return map;
  });
  if (!Array.isArray(phases) || phases.length !== PHASES.length) {
    throw new Error("synthetic memory is missing a workload phase");
  }
  const phaseBytes = {};
  for (let index = 0; index < PHASES.length; index += 1) {
    const phase = phases[index];
    if (phase?.name !== PHASES[index] || !finite(phase.start_ms) || !finite(phase.end_ms) ||
        phase.end_ms < phase.start_ms || (index && phase.start_ms < phases[index - 1].end_ms)) {
      throw new Error("synthetic memory has an invalid workload phase");
    }
    const selected = maps.filter((_, i) => starts[i] >= phase.start_ms && times[i] <= phase.end_ms);
    if (!selected.length) throw new Error("synthetic memory phase has no complete product sample");
    phaseBytes[phase.name] = memoryFigures(selected).sampled_peak;
  }
  if (typeof session.browser_version !== "string" || !session.browser_version ||
      typeof session.renderer !== "string" || !session.renderer || session.attribution?.released !== true) {
    throw new Error("synthetic memory lacks environment or release evidence");
  }
  const scroll = session.attribution.scroll;
  qualifyMemoryScroll(scroll);
  qualifyMemoryWitness(session.attribution.first_paint?.witness, 0, 40);
  qualifyMemoryWitness(scroll.witness, scroll.keys, 40);
  qualifyMemoryWitness(session.attribution.windows?.witness, scroll.keys, 48);
  return { ...session, figures: memoryFigures(maps), phase_bytes: phaseBytes };
}

/** Each call must own fresh product processes. No failed trial is retried. */
export async function collectMemoryPairs(measure, { version, renderer }) {
  const sessions = [];
  let workload;
  for (let trial = 1; trial <= 3; trial += 1) {
    const sides = trial % 2 ? ["ocelli", "cornerstone"] : ["cornerstone", "ocelli"];
    for (const side of sides) {
      const session = qualifyMemorySession(await measure(side, trial));
      if (session.side !== side) throw new Error("synthetic memory measured a different product cohort");
      if (session.browser_version !== version || session.renderer !== renderer) {
        throw new Error("synthetic memory environment changed since the pixel precheck");
      }
      const actualWorkload = JSON.stringify([session.attribution.scroll.keys,
        ...[session.attribution.first_paint.witness, session.attribution.scroll.witness, session.attribution.windows.witness]
          .map(({ name, size, rows, columns, index }) => ({ name, size, rows, columns, index }))]);
      workload ??= actualWorkload;
      if (actualWorkload !== workload) throw new Error("synthetic memory workload changed between sessions");
      sessions.push({ ...session, trial });
    }
  }
  const summary = {};
  for (const side of ["ocelli", "cornerstone"]) {
    const own = sessions.filter(session => session.side === side);
    summary[side] = {
      sampled_peak_bytes: summarise(own.map(session => session.figures.sampled_peak), 3),
      sum_of_process_peaks_bytes: summarise(own.map(session => session.figures.sum_of_peaks), 3),
      phases: Object.fromEntries(PHASES.map(name => [name, summarise(own.map(session => session.phase_bytes[name]), 3)])),
    };
  }
  return { sessions, summary };
}

export function renderMemorySummary(record) {
  const lines = ["# Synthetic viewer memory observation", "",
    "Generated CT only. The equipped comparison remains held. Figures are process footprint observations in bytes.",
    "Internal owner counters are separate attribution and are not summed into process footprint.", "",
    `State: ${record.state}.`, ""];
  if (record.reason) lines.push(record.reason, "");
  if (record.summary) {
    lines.push("| Side | Baseline | First paint | Scroll | Window sequence | After release | Sampled peak |",
      "|------|----------|-------------|--------|-----------------|---------------|--------------|");
    for (const side of ["ocelli", "cornerstone"]) {
      const summary = record.summary[side];
      lines.push(`| ${side} | ${PHASES.map(name => summary.phases[name].median).join(" | ")} | ${summary.sampled_peak_bytes.median} |`);
    }
    lines.push("", "Each cell is the median of three complete sessions. Raw phases, process cohorts and attribution are in the JSON record.", "");
  }
  return lines.join("\n");
}
