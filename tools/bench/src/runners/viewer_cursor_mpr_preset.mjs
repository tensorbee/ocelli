import { isEntryPoint } from "../paths.mjs";
import { measureCursorMprPreset } from "../viewer_cursor_work.mjs";

export const id = "viewer.cursor_mpr_preset";

export async function run(options = {}) {
  return measureCursorMprPreset(options);
}

// The self test proves one page's MPR exchanges complete, classify valid
// and read the page's volume worker tier on this host, and records no
// figure. Run it directly:
// node src/runners/viewer_cursor_mpr_preset.mjs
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
