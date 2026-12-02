import { isEntryPoint } from "../paths.mjs";
import { measureSlabStep } from "../viewer_mpr_work.mjs";

export const id = "viewer.slab_step";

export async function run(options = {}) {
  return measureSlabStep(options);
}

// On a host whose tier draws slabs, the self test proves one serial slab
// step at the held thickness reaches its matching slabFacts reply and
// records no figure. On a tier C host, which refuses every slab, it proves
// the commit is refused tier-c-unavailable and reports the named
// does-not-apply outcome, also with no figure. Run it directly:
// node src/runners/viewer_slab_step.mjs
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
