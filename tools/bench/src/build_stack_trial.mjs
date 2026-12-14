// Build only the candidate in a new directory. The original trial needs
// its checked-in frontend, since its old local tarballs are not in Git.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { repoPath } from "./paths.mjs";

const [app, output] = process.argv.slice(2);
const revision = "966ff9d808a030806c803f9397e9619b0977bb18";
assert.equal(execFileSync("git", ["-C", app, "rev-parse", "HEAD"], { encoding: "utf8" }).trim(), revision);
const root = resolve(output);
mkdirSync(root);
const cwd = join(root, "frontend");
const packs = join(cwd, ".ocelli-packs");
const archive = join(root, "frontend.tar");
execFileSync("git", ["-C", app, "archive", "-o", archive, revision, "frontend"]);
execFileSync("tar", ["-xf", archive, "-C", root]);
mkdirSync(packs);
const lockPath = join(cwd, "package-lock.json");
const lock = JSON.parse(readFileSync(lockPath, "utf8"));
for (const name of ["wasm", "core", "react"]) {
  const dir = repoPath("packages", name);
  if (name !== "wasm") execFileSync("npm", ["run", "build"], { cwd: dir, stdio: "inherit" });
  execFileSync("npm", ["pack", "--pack-destination", packs], { cwd: dir, stdio: "inherit" });
  const entry = lock.packages["node_modules/@ocelli/" + name];
  const filename = "ocelli-" + name + "-" + entry.version + ".tgz";
  assert.equal(entry.resolved, "file:.ocelli-packs/" + filename);
  const bytes = readFileSync(join(packs, filename));
  entry.integrity = "sha512-" + createHash("sha512").update(bytes).digest("base64");
}
writeFileSync(lockPath, JSON.stringify(lock, null, 2) + "\n");
execFileSync("npm", ["ci", "--ignore-scripts", "--no-audit"], { cwd, stdio: "inherit" });
execFileSync("npm", ["run", "build"], { cwd, stdio: "inherit",
  env: { ...process.env, WORKSPACE_APP_OUT: join(root, "app_dist") } });
