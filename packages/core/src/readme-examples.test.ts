// F-294. Exercise the floor-safe command used on the installed README.

import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execPath } from "node:process";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";

const runner = fileURLToPath(new URL("../browser/readme.mjs", import.meta.url));

function checkReadme(main: string) {
  const consumer = mkdtempSync(join(tmpdir(), "ocelli-readme-import-test-"));
  try {
    const core = join(consumer, "node_modules", "@ocelli", "core");
    mkdirSync(core, { recursive: true });
    writeFileSync(join(consumer, "package.json"), '{"type":"module"}');
    const readme = [
      ["index.html", "html", '<script type="module" src="/main.js"></script>'],
      ["main.js", "js", main],
      ["ocelli-worker.js", "js", "void 0;"],
      ["qido.js", "js", "void 0;"],
    ].map(([file, language, body]) =>
      [`<!-- example: ${file} -->`, "```" + language, body, "```"].join("\n"),
    ).join("\n\n");
    writeFileSync(join(core, "README.md"), readme);
    return spawnSync(execPath, [runner, "--check", consumer], { encoding: "utf8" });
  } finally {
    rmSync(consumer, { recursive: true, force: true });
  }
}

it("refuses dynamic imports inside the packed README application", () => {
  const result = checkReadme('if (true) { void import("@ocelli/wasm/dist/ocelli_wasm.js"); }');
  expect(result.status).toBe(1);
  expect(result.stderr).toContain("Dynamic import in main.js");
});

it("refuses a re-export from a private package path", () => {
  const result = checkReadme('export { default } from "@ocelli/wasm/dist/ocelli_wasm.js";');
  expect(result.status).toBe(1);
  expect(result.stderr).toContain("Non-public import in main.js");
});

it("allows literal text resembling an import in a JavaScript example", () => {
  const result = checkReadme('void \'import("@ocelli/wasm/dist/ocelli_wasm.js")\';');
  expect(result.status).toBe(0);
});
