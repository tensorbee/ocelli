import { isEntryPoint } from "../paths.mjs";
import { measureCursorStackPair } from "../viewer_cursor_work.mjs";

export const id = "viewer.cursor_stack_pair";

export async function run(options = {}) {
  return measureCursorStackPair(options);
}

// The self test proves one page's stack exchanges complete, classify valid
// and read the stack route's own tier on this host, and records no figure.
// Run it directly:
// node src/runners/viewer_cursor_stack_pair.mjs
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
