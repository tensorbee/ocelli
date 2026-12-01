import { isEntryPoint } from "../paths.mjs";
import { measureCursorSync } from "../viewer_cursor_work.mjs";

export const id = "viewer.cursor_sync";

export async function run(options = {}) {
  return measureCursorSync(options);
}

// The self test proves one page per configuration completes its exchanges
// and classifies them valid on this host, and records no figure. Run it
// directly:
// node src/runners/viewer_cursor_sync.mjs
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
