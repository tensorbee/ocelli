#!/usr/bin/env node
// The benchmark harness. HLD section 26: "Measure with the benchmark harness
// before optimising anything." This is the harness that sentence names.
//
// It is an INSTRUMENT, not a report. `--list` prints each subject's blocking
// story and that story's backlog status. A count written here goes stale the
// first time a story lands. The harness names the story a reader should go and
// read, substitutes no proxy workload, times no stub and invents no number.
//
// The HLD states no performance target of any kind. Not a millisecond, not a
// frame rate, not a latency budget. `docs/hld/` was searched for it. The only
// budget-setting method written down in this repository is spike gate A7.3's,
// which is relative to the incumbent viewer and says in terms "Do not invent a
// number." So this harness compares a figure against a figure IT RECORDED, on
// the machine that recorded it, and against nothing else.
//
//   bin/ocelli.sh bench             run what can be run, write the record
//   bin/ocelli.sh bench --compare   compare against ci/bench-baseline.json
//   bin/ocelli.sh bench --accept    re-baseline, with a story and a reason
//   bin/ocelli.sh gate bench        the instrument's own integrity. No duration

import { existsSync } from "node:fs";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import os from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

import {
  BASELINE_PATH,
  DEFAULT_OUT,
  isEntryPoint,
  runnerBasename,
  runnerPath,
} from "./src/paths.mjs";
import { INPUT_CLASSES } from "./src/comparison.mjs";
import { COLOUR_CASE_IDS } from "./src/comparison_colour.mjs";
import { loadRegistry } from "./src/registry.mjs";
import { INCOMPARABLE, MEASURED, subjectState } from "./src/state.mjs";
import { conditions, hostClass, hostClassKey } from "./src/hostclass.mjs";
import {
  acceptRecord,
  compareRecord,
  emptyBaseline,
  movedSubjects,
} from "./src/record.mjs";

const require = createRequire(import.meta.url);

export const USAGE = `bin/ocelli.sh bench [options]

  --compare-cornerstone  compare both local viewers, requires --pseudo or OCELLI_PSEUDO_DIR
  --pseudo <dir>         local comparison input root, never written to reports
  --synthetic-memory     three paired memory sessions using generated CT only,
                         mutually exclusive with equipped inputs and publication
  --video                the video comparison mode of --compare-cornerstone, requires
                         --video-dir or OCELLI_VIDEO_DIR, runs the corpus producer's
                         clips on both sides through each side's real video route
  --video-dir <dir>      the video fixture root the corpus producer wrote, never
                         written to reports
  --colour-case <id>     supplemental controlled colour case, never published
  --variant <label>      stock or reference for scalar image comparison
                         (default stock)
  --input-class <class>  synthetic-controlled or operator-study for scalar comparison.
                         Required with --publish
  --publish              write the generated tracked comparison pair
  --software             permit and name SwiftShader for comparison
  --list                 print each subject with its definition, the story that
                         gives it a subject and that story's backlog status,
                         then stop. It resolves no state and runs nothing
  --compare              compare the run against ci/bench-baseline.json for
                         this host class. Reports incomparable, never a guess,
                         on a machine that did not record the baseline
  --accept               re-baseline from this run. Needs --story and --why
  --subject <id>         restrict --accept to one subject
  <subject-id>...        run only these subjects. The default is every subject
                         that has a runner
  --story <F-ID>         the story a re-baseline belongs to
  --why <text>           what moved, and why. Required, and not decoration
  --tolerance <fraction> the tolerance to record with a new baseline entry, for
                         every subject no per-subject form names. Once only
  --tolerance <subject id>=<fraction>
                         the tolerance for that one subject. Repeatable, once
                         per subject. The subject must be in this run and,
                         with --subject, be that subject
  --tolerance-why <text> where those tolerances came from. Required with either
                         form, in the shape ci/tier-thresholds.json states per
                         figure: measured, derived from something named, or
                         absent
  --out <dir>            where the run record goes (default tools/bench/out)
  --no-build             do not rebuild the wasm artefact first. The record is
                         then marked pre-existing and --accept refuses it

The comparison is deliberately NOT in gate --floor or gate --sprint. A duration
comparison on a machine that did not record the baseline is either noise or a
skip, and a skipped gate is not a pass here.
`;

export function parseArgs(argv) {
  const options = {
    compareCornerstone: false,
    syntheticMemory: false,
    colourCase: null,
    pseudo: null,
    video: false,
    videoDir: null,
    publish: false,
    inputClass: null,
    software: false,
    list: false,
    compare: false,
    accept: false,
    subject: null,
    story: null,
    why: null,
    tolerance: null,
    tolerances: {},
    toleranceWhy: null,
    out: DEFAULT_OUT,
    build: true,
    help: false,
    only: [],
  };
  const value = (index, flag) => {
    if (index >= argv.length || argv[index] === "" ||
        argv[index].startsWith("--")) {
      throw new Error(`${flag} needs a value. Try --help.`);
    }
    return argv[index];
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    switch (arg) {
      case "--compare-cornerstone": options.compareCornerstone = true; break;
      case "--synthetic-memory": options.syntheticMemory = true; break;
      case "--video": options.video = true; break;
      case "--video-dir": options.videoDir = value(++index, arg); break;
      case "--colour-case": options.colourCase = value(++index, arg); break;
      case "--variant": options.variant = value(++index, arg); break;
      case "--input-class": {
        const declared = value(++index, arg);
        if (!INPUT_CLASSES.includes(declared)) {
          throw new Error(`--input-class names no declared input class. Declare ${INPUT_CLASSES.join(" or ")}.`);
        }
        options.inputClass = declared;
        break;
      }
      case "--pseudo": options.pseudo = value(++index, arg); break;
      case "--publish": options.publish = true; break;
      case "--software": options.software = true; break;
      case "--list": options.list = true; break;
      case "--compare": options.compare = true; break;
      case "--accept": options.accept = true; break;
      case "--subject": options.subject = value(++index, arg); break;
      case "--story": options.story = value(++index, arg); break;
      case "--why": options.why = value(++index, arg); break;
      case "--tolerance": {
        const raw = value(++index, arg);
        // `<subject id>=<fraction>` names one subject. A bare fraction is for
        // every subject no per-subject form names. Subject ids carry no `=`.
        const equals = raw.indexOf("=");
        const subjectId = equals === -1 ? null : raw.slice(0, equals);
        const fraction = equals === -1 ? raw : raw.slice(equals + 1);
        if (subjectId === "") {
          throw new Error(
            `--tolerance ${JSON.stringify(raw)} names no subject. The ` +
              "per-subject form is <subject id>=<fraction>.",
          );
        }
        const parsed = fraction === "" ? Number.NaN : Number(fraction);
        if (!Number.isFinite(parsed) || parsed <= 0 || parsed > 1) {
          throw new Error(
            `--tolerance takes a fraction above 0 and at most 1, not ` +
              `${JSON.stringify(raw)}`,
          );
        }
        if (subjectId === null) {
          if (options.tolerance !== null) {
            throw new Error(
              "--tolerance takes one bare fraction. A second would silently " +
                "replace the first. Name a subject with " +
                "--tolerance <subject id>=<fraction> instead.",
            );
          }
          options.tolerance = parsed;
        } else {
          if (Object.hasOwn(options.tolerances, subjectId)) {
            throw new Error(
              `--tolerance names ${subjectId} twice. A second would silently ` +
                "replace the first.",
            );
          }
          options.tolerances[subjectId] = parsed;
        }
        break;
      }
      case "--tolerance-why": options.toleranceWhy = value(++index, arg); break;
      case "--out": options.out = value(++index, arg); break;
      case "--no-build": options.build = false; break;
      case "--help": case "-h": options.help = true; break;
      default:
        if (arg.startsWith("-")) {
          throw new Error(`unknown argument ${arg}. Try --help.`);
        }
        options.only.push(arg);
        break;
    }
  }
  if (options.colourCase !== null && !COLOUR_CASE_IDS.includes(options.colourCase)) throw new Error("--colour-case needs a supported controlled case");
  const scalarComparison = options.compareCornerstone && options.colourCase === null &&
    !options.video && !options.syntheticMemory;
  if (options.variant !== undefined) {
    if (options.variant !== "stock" && options.variant !== "reference") {
      throw new Error("--variant takes exactly stock or reference, no other label");
    }
    if (!scalarComparison) throw new Error("--variant belongs only to the scalar --compare-cornerstone mode");
  }
  if (scalarComparison) options.variant ??= "stock";
  if (options.compareCornerstone) {
    if (options.compare || options.accept || options.subject || options.story || options.why || options.list || options.only.length || options.tolerance !== null || Object.keys(options.tolerances).length || options.toleranceWhy) {
      throw new Error("--compare-cornerstone refuses baseline and subject comparison options");
    }
    if (options.syntheticMemory && (options.pseudo !== null || options.publish || options.colourCase || options.video || options.videoDir !== null)) {
      throw new Error("--synthetic-memory refuses equipped inputs, video, colour cases and publication");
    }
    if (options.video) {
      if (options.publish || options.colourCase || options.pseudo !== null || options.software) {
        throw new Error("--video refuses the image and colour comparison options. The video mode runs the corpus producer's clips and no image workload");
      }
      options.videoDir ??= process.env.OCELLI_VIDEO_DIR ?? null;
      if (!options.videoDir) {
        throw new Error("--video needs --video-dir or OCELLI_VIDEO_DIR, the root the corpus producer's benchmark-video command wrote");
      }
    }
    if (options.publish && options.colourCase) throw new Error("--publish refuses supplemental colour cases");
    if (options.publish && !options.build) throw new Error("--publish refuses --no-build for a comparison");
    if (options.inputClass !== null && options.colourCase !== null) {
      throw new Error("--input-class belongs to the scalar comparison, which a supplemental colour case is not");
    }
    if (options.inputClass !== null && !scalarComparison) {
      throw new Error("--input-class belongs only to the scalar comparison, outside video and synthetic memory modes");
    }
    if (options.publish && options.inputClass === null) {
      throw new Error(
        "--publish names no input class, and the published page states the class its observation was. Declare " +
        "--input-class synthetic-controlled or --input-class operator-study.",
      );
    }
    if (options.inputClass === "operator-study") {
      if (options.variant !== "reference") {
        throw new Error("--input-class operator-study names the selected-reference route and needs --variant reference, which measures the reference side");
      }
      if (options.software) {
        throw new Error("--input-class operator-study refuses --software, the selected-reference route is not a software run");
      }
    }
    if (!argv.includes("--out")) options.out = join(DEFAULT_OUT, "compare");
  } else if (options.pseudo !== null || options.publish || options.software || options.colourCase !== null || options.video || options.videoDir !== null || options.syntheticMemory || options.inputClass !== null) {
    throw new Error("--pseudo, --video, --video-dir, --publish, --software, --colour-case and --input-class require --compare-cornerstone");
  }
  if (options.accept && (!options.story || !options.why)) {
    throw new Error(
      "--accept needs --story and --why. ci/wasm-size-budget.json carries " +
        "the attribution for its one re-baseline and that is what makes the " +
        "number readable a year later.",
    );
  }
  const anyTolerance = options.tolerance !== null ||
    Object.keys(options.tolerances).length > 0;
  if (anyTolerance && !options.toleranceWhy) {
    throw new Error(
      "--tolerance needs --tolerance-why. A tolerance is a derived figure " +
        "and ci/tier-thresholds.json states the provenance of each figure " +
        "separately for exactly this reason.",
    );
  }
  if (options.toleranceWhy && !anyTolerance) {
    throw new Error("--tolerance-why only means something with --tolerance");
  }
  if (options.accept && !options.build) {
    throw new Error(
      "--accept refuses --no-build. A baseline recorded against an artefact " +
        "this run did not build is a number about whatever happened to be in " +
        "crates/ocelli-wasm/pkg.",
    );
  }
  if (options.subject && !options.accept) {
    throw new Error("--subject only means something with --accept");
  }
  return options;
}

/**
 * The registry rows this run will take, refused before anything runs.
 *
 * A per-subject tolerance must name a subject the run records. One naming a
 * subject outside it, or outside `--subject`, would be accepted and silently
 * applied to nothing.
 */
export function resolveRun(loaded, options) {
  let resolved = loaded;
  if (options.only.length > 0) {
    const known = new Set(loaded.map((row) => row.subject.id));
    const missing = options.only.filter((id) => !known.has(id));
    if (missing.length > 0) {
      throw new Error(`unknown subject ${missing.join(", ")}`);
    }
    const wanted = new Set(options.only);
    resolved = loaded.filter((row) => wanted.has(row.subject.id));
  }
  const inRun = new Set(resolved.map((row) => row.subject.id));
  for (const id of Object.keys(options.tolerances)) {
    if (!inRun.has(id)) {
      throw new Error(
        `--tolerance names ${id}, which is not in this run, so the ` +
          "tolerance would be recorded against nothing.",
      );
    }
    if (options.subject !== null && id !== options.subject) {
      throw new Error(
        `--tolerance names ${id}, which is outside --subject ` +
          `${options.subject}, so --accept would record it against nothing.`,
      );
    }
  }
  return resolved;
}

/** The tools the figures were taken with, compared alongside the host class. */
function instrument() {
  let playwright = null;
  try {
    playwright = require("playwright/package.json").version;
  } catch {
    // Absent. The record says so rather than claiming a version.
  }
  return { node: process.version, playwright, chromium: null };
}

/**
 * Run every subject that has a subject and a runner.
 *
 * A runner file for a pending, archived or superseded subject is REFUSED here
 * as well as by `scripts/bench_check.py`. In-progress is measurable so review
 * can inspect the real implementation before completion. The gate keeps a
 * premature runner out of the tracked tree and this keeps a local one from
 * producing a record.
 */
export async function runSubjects(resolved, options) {
  const entries = [];
  const collected = { chromium: null };
  for (const row of resolved) {
    const hasRunner = existsSync(runnerPath(row.subject.id));
    if (hasRunner && !row.subjectExists) {
      throw new Error(
        `REFUSED: ${runnerBasename(row.subject.id)}.mjs exists and ` +
          `${row.subject.id}'s subject story ${row.subject.subject_story} is ` +
          `${row.storyStatus} rather than in-progress or done. A runner for ` +
          `a subject that does not exist can only be timing a stub.`,
      );
    }
    if (!hasRunner || !row.subjectExists) {
      entries.push(subjectState(row, { hasRunner, value: null }));
      continue;
    }
    let outcome;
    try {
      const module = await import(
        pathToFileURL(runnerPath(row.subject.id)).href
      );
      const result = await module.run({
        outDir: options.out,
        build: options.build,
      });
      if (result.instrument?.chromium) {
        collected.chromium = result.instrument.chromium;
      }
      outcome = { hasRunner, value: result.value, detail: result.detail };
    } catch (error) {
      outcome = {
        hasRunner,
        value: null,
        error: String(error?.stack ?? error?.message ?? error),
      };
    }
    entries.push(subjectState(row, outcome));
  }
  return { entries, collected };
}

function print(record) {
  const width = Math.max(...record.subjects.map((one) => one.id.length));
  for (const entry of record.subjects) {
    const name = entry.id.padEnd(width);
    if (entry.state === MEASURED || entry.state === INCOMPARABLE) {
      const comparison = entry.comparison
        ? `  ${entry.comparison.verdict}`
        : "";
      process.stdout.write(
        `  ${name}  ${entry.state}  ${entry.value} ${entry.unit}` +
          `${comparison}\n`,
      );
      continue;
    }
    const because = entry.blocking_story
      ? `blocked on ${entry.blocking_story} (${entry.blocking_story_status})`
      : entry.reason;
    process.stdout.write(`  ${name}  ${entry.state}  ${because}\n`);
  }
}

export async function main(argv) {
  let options;
  try {
    options = parseArgs(argv);
  } catch (error) {
    process.stderr.write(`${String(error?.message ?? error)}\n`);
    return 2;
  }
  if (options.help) {
    process.stdout.write(USAGE);
    return 0;
  }

  if (options.compareCornerstone) {
    try {
      const { runComparison } = await import("./src/comparison_run.mjs");
      const result = await runComparison(options);
      process.stdout.write(`comparison ${result.state}\n`);
      return result.state === "measured" ? 0 : 1;
    } catch (error) {
      process.stderr.write(`${error?.safeMessage || "comparison refused before publication"}\n`);
      return error?.exitCode || 2;
    }
  }

  // Outside the try, so a registry the loader refuses still rejects main and
  // exits 1 with its stack rather than reading as an argument refusal.
  const loaded = loadRegistry();
  let resolved;
  try {
    resolved = resolveRun(loaded, options);
  } catch (error) {
    process.stderr.write(`${String(error?.message ?? error)}\n`);
    return 2;
  }

  if (options.list) {
    for (const row of resolved) {
      const where = row.subject.subject_story === null
        ? "subject exists today"
        : `${row.subject.subject_story} (${row.storyStatus})`;
      process.stdout.write(
        `  ${row.subject.id}\n    ${row.subject.title}\n` +
          `    ${row.subject.definition_hld}\n    ${where}\n`,
      );
    }
    return 0;
  }

  const { entries, collected } = await runSubjects(resolved, options);
  const record = {
    tool: "tools/bench/run.mjs",
    story: "F-006",
    started: new Date().toISOString(),
    artefact_provenance: options.build ? "built by this run" : "pre-existing",
    host_class: hostClass(os),
    host_class_key: hostClassKey(hostClass(os)),
    conditions: conditions(os),
    instrument: { ...instrument(), chromium: collected.chromium },
    subjects: entries,
  };

  let baseline = emptyBaseline();
  if (existsSync(BASELINE_PATH)) {
    baseline = JSON.parse(await readFile(BASELINE_PATH, "utf8"));
  }

  let final = record;
  if (options.compare) {
    final = compareRecord(record, baseline);
  }

  await mkdir(options.out, { recursive: true });
  await writeFile(
    join(options.out, "run.json"),
    `${JSON.stringify(final, null, 2)}\n`,
    "utf8",
  );

  print(final);
  const measured = final.subjects.filter((one) => one.state === MEASURED);
  const unavailable = final.subjects.filter((one) => one.state !== MEASURED &&
    one.state !== INCOMPARABLE);
  process.stdout.write(
    `\n  ${measured.length} measured, ${unavailable.length} unavailable, ` +
      `record in ${join(options.out, "run.json")}\n`,
  );

  // BEFORE --accept, deliberately. A run in which one runner threw and another
  // measured must not write a baseline and exit 0 with the failure visible only
  // in `out/run.json`. With two runners from F-024 onward, a failure in one
  // must prevent accepting the successful result from the other.
  const failedRunners = final.subjects.filter((one) => one.reason ===
    "runner_failed");
  if (failedRunners.length > 0) {
    process.stderr.write(
      `\nFAILED: ${failedRunners.map((one) => one.id).join(", ")}\n`,
    );
    for (const entry of failedRunners) {
      process.stderr.write(`  ${entry.id}: ${entry.error}\n`);
    }
    if (options.accept) {
      process.stderr.write(
        "  Nothing was re-baselined. A run that could not take every figure " +
          "it has a runner for is not the run to record from.\n",
      );
    }
    return 1;
  }

  if (options.accept) {
    const next = acceptRecord(baseline, record, {
      subjectId: options.subject,
      story: options.story,
      why: options.why,
      tolerance: options.tolerance,
      tolerances: options.tolerances,
      toleranceWhy: options.toleranceWhy,
      today: new Date().toISOString().slice(0, 10),
    });
    await writeFile(
      BASELINE_PATH,
      `${JSON.stringify(next, null, 2)}\n`,
      "utf8",
    );
    process.stdout.write(`  re-baselined into ci/bench-baseline.json\n`);
    return 0;
  }

  if (options.compare) {
    const moved = movedSubjects(final);
    if (moved.length > 0) {
      process.stderr.write(
        `\nMOVED: ${moved.map((one) => `${one.id} ` +
          `${(one.comparison.delta_fraction * 100).toFixed(1)}% ` +
          `${one.comparison.direction} (${one.comparison.sense})`)
          .join(", ")}\n`,
      );
      process.stderr.write(
        "A figure that moved outside its tolerance is not automatically a " +
          "defect. It is a change that was not declared. Re-baseline with " +
          "--accept --story --why, or find what moved.\n",
      );
      return 1;
    }
  }
  return 0;
}

if (isEntryPoint(import.meta.url)) {
  main(process.argv.slice(2)).then(
    (code) => { process.exitCode = code; },
    (error) => {
      process.stderr.write(`${String(error?.stack ?? error)}\n`);
      process.exitCode = 1;
    },
  );
}
