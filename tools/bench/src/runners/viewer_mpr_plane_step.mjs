import { isEntryPoint } from "../paths.mjs";
import { measureMprPlaneStep } from "../viewer_mpr_work.mjs";

export const id = "viewer.mpr_plane_step";

export async function run(options = {}) {
  return measureMprPlaneStep(options);
}

// The self test proves one serial step reaches its matching facts reply on
// this host and records no figure. Run it directly:
// node tools/bench/src/runners/viewer_mpr_plane_step.mjs
// The explicit paired acquisition reports separate mode 0 and mode 5 runs:
// node tools/bench/src/runners/viewer_mpr_plane_step.mjs --between-slices
if (isEntryPoint(import.meta.url)) {
  const paired = process.argv.includes("--between-slices");
  run(paired ? { variant: "between-slices", profile: "release" } : { selfTest: true }).then(
    (result) => {
      process.stdout.write(`${JSON.stringify(result, null, 2)}\n`);
    },
    (error) => {
      const operation = paired ? "between-slices acquisition" : "self test";
      process.stderr.write(`${operation} failed: ${String(error?.message ?? error)}\n`);
      process.exitCode = 1;
    },
  );
}
