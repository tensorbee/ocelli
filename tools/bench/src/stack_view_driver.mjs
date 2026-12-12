/* global WebAssembly */
// The stack_view subjects, F-301 AC24 and AC25 and F-305 AC6.
//
// The three runners wrap `packages/core/browser/stack.mjs` rather than
// carrying a second copy of its measurement. The driver owns the page, the
// synthetic series, the pacing and every clock. This module owns only what
// turns its output into a figure or refuses one:
//
//   refusal    a figure exists only from the operator's equipped Mac batch,
//              on the one tier the rows declare. A Linux run, a headless
//              browser or a debug module is a development diagnostic and is
//              refused before a browser starts
//   record     the driver prints one `OCELLI_STACK_JSON` line when
//              OCELLI_STACK_JSON is 1, and exactly one is required
//   fold       each runner turns one or more records into a value and a
//              detail block, and refuses a record the definition calls
//              invalid
//
// The tier is C on every host. Every frame draws on the CPU raster whatever
// tier the page resolves, which is why each row declares only C, and a row
// that came to declare another tier would describe a run this driver cannot
// make, so that is refused too.

import { spawn } from "node:child_process";
import { readFile } from "node:fs/promises";

import { loadRegistry } from "./registry.mjs";
import { isEntryPoint, repoPath } from "./paths.mjs";

/** The driver, its record prefix and the modules its page serves. */
export const DRIVER = repoPath("packages", "core", "browser", "stack.mjs");
export const RECORD_PREFIX = "OCELLI_STACK_JSON ";
export const MODULES = [
  repoPath("crates", "ocelli-wasm", "pkg", "ocelli_wasm_bg.wasm"),
  repoPath("crates", "ocelli-wasm", "pkg-decode", "ocelli_wasm_bg.wasm"),
];

/**
 * Why this host or row may not record a figure, or null when it may.
 *
 * The platform is the subject notes' rule: the figure is the operator's
 * equipped Mac batch and a Linux run is a development diagnostic. Any host
 * that is not darwin is refused, not only Linux, because no other host is
 * named as one that records.
 */
export function figureRefusal(subjectId, { platform, tiers }) {
  if (platform !== "darwin") {
    return `${subjectId} is recorded only in the operator's equipped Mac ` +
      `batch. A ${platform} run is a development diagnostic and never a ` +
      `figure. Run this runner directly with --diagnostic to see one.`;
  }
  if (!Array.isArray(tiers) || tiers.length !== 1 || tiers[0] !== "C") {
    return `${subjectId} declares tiers ${JSON.stringify(tiers)} and the ` +
      `driver draws every frame on the CPU raster, tier C only, so no run ` +
      `of it can stand for another tier.`;
  }
  return null;
}

/** The tiers subjects.json declares for one subject. */
export function subjectTiers(subjectId) {
  const row = loadRegistry().find((one) => one.subject.id === subjectId);
  if (!row) throw new Error(`subjects.json has no row ${subjectId}`);
  return row.subject.tiers;
}

/**
 * The one record the driver printed for `mode`.
 *
 * None, or more than one, is refused. A second line would mean the driver
 * ran the measurement twice in one process, and picking either would be a
 * choice the definition does not make.
 */
export function parseDriverRecord(stdout, mode) {
  const lines = stdout.split("\n").filter((line) => line.startsWith(RECORD_PREFIX));
  if (lines.length !== 1) {
    throw new Error(
      `the driver printed ${lines.length} ${RECORD_PREFIX.trim()} lines for ` +
        `${mode}, and exactly one is a record`,
    );
  }
  const record = JSON.parse(lines[0].slice(RECORD_PREFIX.length));
  if (record.mode !== mode) {
    throw new Error(`the driver's record is for ${record.mode}, not ${mode}`);
  }
  return record;
}

/**
 * Whether a module carries a `name` section, which a debug wasm-pack build
 * keeps and the release profile's strip removes.
 */
export function isDebugModule(bytes) {
  const module = new WebAssembly.Module(bytes);
  return WebAssembly.Module.customSections(module, "name").length > 0;
}

/** The served modules that are debug builds. */
export async function debugModules(paths = MODULES) {
  const found = [];
  for (const path of paths) {
    if (isDebugModule(await readFile(path))) found.push(path);
  }
  return found;
}

function command(file, args, env = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(file, args, {
      cwd: repoPath(),
      env: { ...process.env, ...env },
      stdio: ["ignore", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    child.stdout.on("data", (chunk) => { stdout += chunk; });
    child.stderr.on("data", (chunk) => { stderr += chunk; });
    child.on("error", reject);
    child.on("close", (code, signal) => {
      if (code === 0) resolve({ stdout, stderr });
      else {
        const observations = stdout.split("\n").filter((line) => line.startsWith(RECORD_PREFIX));
        reject(new Error(
          [`${file} ${args.join(" ")} exited ${code ?? signal}`, ...observations, stderr.slice(-4000)].join("\n"),
        ));
      }
    });
  });
}

/** The release builds the driver's header names. */
export async function buildArtefacts() {
  const ocelli = repoPath("bin", "ocelli.sh");
  await command(ocelli, ["wasm"]);
  await command(ocelli, ["wasm-decode"]);
  await command("npm", ["run", "build", "--workspace", "@ocelli/core"]);
}

/** One driver process for `mode`, its stdout and its record. */
export async function runDriver(mode, { headed, driver = DRIVER }) {
  const { stdout } = await command(process.execPath, [driver, mode], {
    OCELLI_STACK_JSON: "1",
    OCELLI_STACK_HEADED: headed ? "1" : "0",
  });
  return { stdout, record: parseDriverRecord(stdout, mode) };
}

/**
 * A figure for one subject, or a refusal.
 *
 * `fold` turns `runs` records into `{ value, detail }` and throws on a record
 * the definition calls invalid. The browser is headed, since a headless run is
 * a development diagnostic in docs/lld/benchmarks.md.
 */
export async function measureStackView(subjectId, mode, fold, {
  build = true, runs = 1, platform = process.platform,
  tiers = subjectTiers(subjectId),
} = {}) {
  const refusal = figureRefusal(subjectId, { platform, tiers });
  if (refusal !== null) throw new Error(`REFUSED: ${refusal}`);
  if (build) await buildArtefacts();
  const debug = await debugModules();
  if (debug.length > 0) {
    throw new Error(
      `REFUSED: ${debug.join(" and ")} carries a name section, a debug ` +
        `build, and a debug module refuses the observation`,
    );
  }
  const records = [];
  for (let run = 0; run < runs; run += 1) {
    records.push((await runDriver(mode, { headed: true })).record);
  }
  const chromium = records[0].chromium;
  if (records.some((record) => record.chromium !== chromium)) {
    throw new Error("the Chromium build changed between the driver's runs");
  }
  let figure;
  try {
    figure = fold(records);
  } catch (error) {
    const observations = records.map((record) => RECORD_PREFIX + JSON.stringify(record));
    throw new Error([error.message, ...observations].join("\n"), { cause: error });
  }
  return {
    value: figure.value,
    detail: {
      ...figure.detail,
      tier: "C",
      profile: build ? "release" : "pre-existing",
      headed: true,
      runs,
      driver: `node packages/core/browser/stack.mjs ${mode}`,
    },
    instrument: { chromium, tier: "C", driver: `stack.mjs ${mode}` },
  };
}

/**
 * One headless driver run on any host, with no figure.
 *
 * It builds nothing and never returns a value, so the harness cannot record
 * it. `check` is what the fold would have refused, or null.
 */
export async function diagnoseStackView(subjectId, mode, fold) {
  const { record } = await runDriver(mode, { headed: false });
  let check = null;
  try {
    fold([record]);
  } catch (error) {
    check = String(error?.message ?? error);
  }
  return {
    subject: subjectId,
    figure: null,
    diagnostic: `a headless ${process.platform} run of the driver, a ` +
      `development diagnostic and never a figure`,
    refusal: figureRefusal(subjectId, {
      platform: process.platform, tiers: subjectTiers(subjectId),
    }),
    check,
    record,
  };
}

/**
 * The direct invocation every stack_view runner shares. `--diagnostic` runs
 * `diagnose`, anything else runs `run` and prints its figure or its refusal.
 */
export function entryPoint(importMetaUrl, run, diagnose) {
  if (!isEntryPoint(importMetaUrl)) return;
  const argv = process.argv.slice(2);
  const task = argv.includes("--diagnostic")
    ? diagnose()
    : run({ build: !argv.includes("--no-build") });
  task.then(
    (result) => process.stdout.write(`${JSON.stringify(result, null, 2)}\n`),
    (error) => {
      process.stderr.write(`${String(error?.message ?? error)}\n`);
      process.exitCode = 1;
    },
  );
}
