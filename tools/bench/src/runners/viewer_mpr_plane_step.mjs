import { isEntryPoint } from "../paths.mjs";
import { measureMprPlaneStep } from "../viewer_mpr_work.mjs";

export const id = "viewer.mpr_plane_step";

export async function run(options = {}) {
  return measureMprPlaneStep(options);
}

// The self test proves one serial step reaches its matching facts reply on
// this host and records no figure. Run it directly:
// node src/runners/viewer_mpr_plane_step.mjs
if (isEntryPoint(import.meta.url)) {
  run({ selfTest: true }).then(
    (result) => {
      process.stdout.write(`${JSON.stringify(result, null, 2)}\n`);
    },
    (error) => {
      process.stderr.write(`self test failed: ${String(error?.message ?? error)}\n`);
      process.exitCode = 1;
    },
  );
}
