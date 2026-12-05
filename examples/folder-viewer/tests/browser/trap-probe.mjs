// F-202. The trap-probe builds both browser suites arm their pages with,
// and the staleness rebuild that keeps a local run from trapping on a probe
// compiled from older sources. worker.mjs and remote-display.mjs import it,
// so the two suites cannot drift on which build they serve.
import { existsSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";

export const REPO = fileURLToPath(new URL("../../../../", import.meta.url));
export const TRAP_BUILDS = {
  decode: {
    dir: "crates/ocelli-wasm/target/decode-trap-probe",
    args: ["build", "crates/ocelli-wasm", "--target", "web", "--out-dir", "target/decode-trap-probe",
      "--", "--no-default-features", "--features", "decode-worker,panic-probe"],
  },
  render: {
    dir: "crates/ocelli-wasm/target/render-trap-probe",
    args: ["build", "crates/ocelli-wasm", "--target", "web", "--out-dir", "target/render-trap-probe",
      "--", "--features", "panic-probe"],
  },
};

// The newest mtime under the wasm crate's sources and its Cargo.toml. It
// does not walk the crates ocelli-wasm depends on, so a local run after an
// edit to one of those alone keeps the older probe. The gate rebuilds both
// probes before the suites, so the gate path is unaffected.
function wasmSourcesMtime() {
  const crate = join(REPO, "crates/ocelli-wasm");
  let newest = statSync(join(crate, "Cargo.toml")).mtimeMs;
  const walk = (dir) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) walk(path);
      else newest = Math.max(newest, statSync(path).mtimeMs);
    }
  };
  walk(join(crate, "src"));
  return newest;
}

// Builds one trap probe module when the viewer-browser arm has not, or when
// the build on disk is older than the wasm crate's sources, and fails by
// name when it cannot, the way scripts/panic_probe.mjs reports a missing
// probe module. Both the glue and the binary must exist: a build that left
// one behind is not a build. The gate path rebuilds both probes before the
// suites, so this staleness rebuild only guards a local run against
// trapping on a probe compiled from older sources.
export function ensureTrapProbe(which) {
  const build = TRAP_BUILDS[which];
  const wasm = join(REPO, build.dir, "ocelli_wasm_bg.wasm");
  const glue = join(REPO, build.dir, "ocelli_wasm.js");
  const stale = !existsSync(wasm) || !existsSync(glue)
    || statSync(wasm).mtimeMs < wasmSourcesMtime();
  if (!stale) return null;
  const built = spawnSync("wasm-pack", build.args, { cwd: REPO, stdio: "inherit" });
  if (built.status !== 0 || !existsSync(wasm) || !existsSync(glue)) {
    return `the ${which} trap probe module could not be built: wasm-pack ${build.args.join(" ")}`;
  }
  return null;
}
