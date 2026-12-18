// Build only the candidate in a new directory. The original trial needs
// its checked-in frontend, since its old local tarballs are not in Git.
//
// The pinned app revision records the local Ocelli packs at 0.1.0 while this
// checkout builds 0.1.1. The old local lock entries are removed so npm
// rebuilds them from the repacked tarballs, including a same-version repack
// whose bytes changed, and prunes dependencies only the old local core
// needed. Every surviving nonlocal entry must keep its version and integrity.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { isEntryPoint, repoPath } from "./paths.mjs";

const REVISION = "966ff9d808a030806c803f9397e9619b0977bb18";
const LOCAL_PACKS = ["wasm", "core", "react"];
const LOCAL_PREFIX = "file:.ocelli-packs/";

// npm names a tarball from the package name with the leading scope marker
// and the separating slash removed, then the version.
export function packFilename(name, version) {
  return name.replace(/^@/, "").replaceAll("/", "-") + "-" + version + ".tgz";
}

export function localPackTarget(name, version) {
  return LOCAL_PREFIX + packFilename(name, version);
}

function packPrefix(name) {
  return name.replace(/^@/, "").replaceAll("/", "-") + "-";
}

// A local pack is a tarball under .ocelli-packs for this package. A registry
// version, a link, or a path outside that directory is refused.
function assertLocalSource(name, source, where) {
  assert.equal(typeof source, "string", where + " has no source for " + name);
  assert.match(source, /^file:\.ocelli-packs\/[^/]+\.tgz$/,
    where + " is not a local pack for " + name + ": " + source);
  assert.ok(source.startsWith(LOCAL_PREFIX + packPrefix(name)),
    where + " names another package for " + name + ": " + source);
}

// The pinned revision's original source is the manifest's value, and the
// lock root and lock entry must agree with it before anything is rewritten.
export function assertOriginalLocalSource({ manifest, lock, name }) {
  const expected = manifest.dependencies?.[name];
  assertLocalSource(name, expected, "candidate manifest");
  assert.equal(lock.packages[""].dependencies?.[name], expected,
    "candidate lock root disagrees with the manifest for " + name);
  const entry = lock.packages["node_modules/" + name];
  assert.ok(entry, "candidate lock has no entry for " + name);
  assert.equal(entry.resolved, expected,
    "candidate lock entry for " + name + " disagrees with the manifest");
  return expected;
}

// Remove the old local entries so npm resolves them from the repacked
// tarballs and recomputes their integrity. Everything else is snapshotted so
// the resolved lock can be checked against it.
export function prepareCandidateLock(lock, packs) {
  const next = globalThis.structuredClone(lock);
  const root = next.packages[""];
  assert.ok(root, "candidate lock has no root package entry");
  const localPaths = packs.map((pack) => "node_modules/" + pack.name);
  const preserved = new Map([["", { version: root.version, integrity: root.integrity }]]);
  for (const [path, entry] of Object.entries(next.packages)) {
    if (path === "" || localPaths.includes(path)) continue;
    preserved.set(path, { version: entry.version, integrity: entry.integrity });
  }
  for (const path of localPaths) delete next.packages[path];
  return { lock: next, preserved };
}

// npm may prune an entry nothing needs any more. Any entry that survives
// resolution must keep the version and integrity it had before.
export function assertPreservedNonlocal(preserved, lock) {
  for (const [path, expected] of preserved) {
    const entry = lock.packages[path];
    if (!entry) continue;
    const label = path || "the root package";
    assert.equal(entry.version, expected.version,
      "resolution changed the version of " + label);
    assert.equal(entry.integrity, expected.integrity,
      "resolution changed the integrity of " + label);
  }
}

// After resolution the manifest, lock root and lock entry must all carry the
// built version, and the entry's integrity must match the repacked bytes.
export function assertResolvedPack({ manifest, lock, pack }) {
  const target = localPackTarget(pack.name, pack.version);
  assert.equal(manifest.dependencies?.[pack.name], target,
    "candidate manifest does not carry " + pack.name + " at " + target);
  assert.equal(lock.packages[""].dependencies?.[pack.name], target,
    "candidate lock root does not carry " + pack.name + " at " + target);
  const entry = lock.packages["node_modules/" + pack.name];
  assert.ok(entry, "candidate lock has no entry for " + pack.name);
  assert.equal(entry.resolved, target,
    "candidate lock entry for " + pack.name + " resolves elsewhere");
  assert.equal(entry.version, pack.version,
    "candidate lock entry for " + pack.name + " is not " + pack.version);
  const integrity = "sha512-" + createHash("sha512").update(pack.bytes).digest("base64");
  assert.equal(entry.integrity, integrity,
    "candidate lock integrity for " + pack.name + " does not match the repacked tarball");
}

export function buildCandidate(app, output) {
  assert.equal(
    execFileSync("git", ["-C", app, "rev-parse", "HEAD"], { encoding: "utf8" }).trim(),
    REVISION,
  );
  const root = resolve(output);
  mkdirSync(root);
  const cwd = join(root, "frontend");
  const packsDir = join(cwd, ".ocelli-packs");
  const archive = join(root, "frontend.tar");
  execFileSync("git", ["-C", app, "archive", "-o", archive, REVISION, "frontend"]);
  execFileSync("tar", ["-xf", archive, "-C", root]);
  mkdirSync(packsDir);
  const manifestPath = join(cwd, "package.json");
  const lockPath = join(cwd, "package-lock.json");
  const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
  const lock = JSON.parse(readFileSync(lockPath, "utf8"));
  const packs = [];
  for (const name of LOCAL_PACKS) {
    const dir = repoPath("packages", name);
    const metadata = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
    if (name !== "wasm") execFileSync("npm", ["run", "build"], { cwd: dir, stdio: "inherit" });
    execFileSync("npm", ["pack", "--pack-destination", packsDir], { cwd: dir, stdio: "inherit" });
    const filename = packFilename(metadata.name, metadata.version);
    assert.ok(existsSync(join(packsDir, filename)), "npm pack did not produce " + filename);
    packs.push({
      name: metadata.name,
      version: metadata.version,
      bytes: readFileSync(join(packsDir, filename)),
    });
  }
  for (const pack of packs) assertOriginalLocalSource({ manifest, lock, name: pack.name });
  const prepared = prepareCandidateLock(lock, packs);
  for (const pack of packs) manifest.dependencies[pack.name] = localPackTarget(pack.name, pack.version);
  writeFileSync(manifestPath, JSON.stringify(manifest, null, 2));
  writeFileSync(lockPath, JSON.stringify(prepared.lock, null, 2) + "\n");
  execFileSync("npm", ["install", "--offline", "--ignore-scripts", "--no-audit", "--package-lock-only"],
    { cwd, stdio: "inherit" });
  const resolvedManifest = JSON.parse(readFileSync(manifestPath, "utf8"));
  const resolvedLock = JSON.parse(readFileSync(lockPath, "utf8"));
  assertPreservedNonlocal(prepared.preserved, resolvedLock);
  for (const pack of packs) {
    assertResolvedPack({ manifest: resolvedManifest, lock: resolvedLock, pack });
  }
  execFileSync("npm", ["ci", "--ignore-scripts", "--no-audit"], { cwd, stdio: "inherit" });
  execFileSync("npm", ["run", "build"], { cwd, stdio: "inherit",
    env: { ...process.env, WORKSPACE_APP_OUT: join(root, "app_dist") } });
}

if (isEntryPoint(import.meta.url)) buildCandidate(process.argv[2], process.argv[3]);
