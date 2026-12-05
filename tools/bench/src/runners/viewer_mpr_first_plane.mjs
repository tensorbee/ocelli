import { isEntryPoint } from "../paths.mjs";
import { measureMprFirstPlane } from "../viewer_mpr_work.mjs";

export const id = "viewer.mpr_first_plane";

export async function run(options = {}) {
  return measureMprFirstPlane(options);
}

// The self test proves the page reaches a matching facts reply on this host
// and records no figure. Run it directly: node src/runners/viewer_mpr_first_plane.mjs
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
