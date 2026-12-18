// The candidate packaging fix, against hand-built fixtures of the pinned app
// revision. The pinned lock records the local Ocelli packs at 0.1.0 while this
// checkout builds 0.1.1. npm performs the resolution, so the expected outcome
// is written out here rather than computed by a resolver, per HLD 27.2 R2.

import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash } from "node:crypto";
import test from "node:test";

import {
  assertOriginalLocalSource,
  assertPreservedNonlocal,
  assertResolvedPack,
  localPackTarget,
  prepareCandidateLock,
} from "../src/build_stack_trial.mjs";

const hash = (bytes) => "sha512-" + createHash("sha512").update(bytes).digest("base64");

const local = (name, version) => ({
  version,
  resolved: "file:.ocelli-packs/" + name + "-" + version + ".tgz",
  integrity: "sha512-locked-" + name + "-" + version,
  license: "MIT OR Apache-2.0",
});

const registry = (name, version, extra = {}) => ({
  version,
  resolved: "https://registry.npmjs.org/" + name + "/-/" + name + "-" + version + ".tgz",
  integrity: "sha512-registry-" + name + "-" + version,
  ...extra,
});

function fixture(version = "0.1.0") {
  const targets = {};
  for (const name of ["core", "react", "wasm"]) {
    targets["@ocelli/" + name] = "file:.ocelli-packs/ocelli-" + name + "-" + version + ".tgz";
  }
  return {
    manifest: { dependencies: { ...targets, "chart-tool": "1.0.0" } },
    lock: {
      name: "workspace-frontend",
      version: "0.1.0",
      packages: {
        "": { name: "workspace-frontend", version: "0.1.0",
          dependencies: { ...targets, "chart-tool": "1.0.0" } },
        "node_modules/@ocelli/core": { ...local("ocelli-core", version),
          dependencies: { dcmjs: "0.52.2", pako: "2.1.0" },
          peerDependencies: { "@ocelli/wasm": version } },
        "node_modules/@ocelli/react": { ...local("ocelli-react", version),
          dependencies: { "@ocelli/core": version },
          peerDependencies: { react: ">=18", "react-dom": ">=18" } },
        "node_modules/@ocelli/wasm": local("ocelli-wasm", version),
        "node_modules/chart-tool": registry("chart-tool", "1.0.0",
          { dependencies: { pako: "2.1.0" } }),
        "node_modules/dcmjs": registry("dcmjs", "0.52.2",
          { dependencies: { "lodash.clonedeep": "4.5.0" } }),
        "node_modules/lodash.clonedeep": registry("lodash.clonedeep", "4.5.0"),
        "node_modules/pako": registry("pako", "2.1.0"),
        "node_modules/react": registry("react", "18.3.1"),
      },
    },
  };
}

const packs = (version) => ["@ocelli/core", "@ocelli/react", "@ocelli/wasm"]
  .map((name) => ({ name, version }));

// The outcome npm writes from the repacked tarballs: local targets at the
// built version, Ocelli edges moved with them, and the old core's dcmjs chain
// pruned because nothing else needs it. pako stays for chart-tool.
function resolve(f, version, integrity) {
  const manifest = globalThis.structuredClone(f.manifest);
  const lock = globalThis.structuredClone(f.lock);
  for (const name of ["@ocelli/core", "@ocelli/react", "@ocelli/wasm"]) {
    const target = localPackTarget(name, version);
    manifest.dependencies[name] = target;
    lock.packages["node_modules/" + name] = { version, resolved: target, integrity,
      license: "MIT OR Apache-2.0" };
    lock.packages[""].dependencies[name] = target;
  }
  lock.packages["node_modules/@ocelli/core"].peerDependencies = { "@ocelli/wasm": version };
  lock.packages["node_modules/@ocelli/react"].dependencies = { "@ocelli/core": version };
  delete lock.packages["node_modules/dcmjs"];
  delete lock.packages["node_modules/lodash.clonedeep"];
  return { manifest, lock };
}

test("the original local source comes from the manifest and must agree in root and lock", () => {
  const f = fixture();
  assert.equal(assertOriginalLocalSource({ ...f, name: "@ocelli/core" }),
    "file:.ocelli-packs/ocelli-core-0.1.0.tgz");

  const refuses = (mutate, pattern) => {
    const bad = globalThis.structuredClone(f);
    mutate(bad);
    assert.throws(() => assertOriginalLocalSource({ ...bad, name: "@ocelli/core" }), pattern);
  };
  refuses((bad) => { bad.manifest.dependencies["@ocelli/core"] = "0.1.0"; },
    /candidate manifest is not a local pack/);
  refuses((bad) => { bad.manifest.dependencies["@ocelli/core"] = "file:../ocelli-core-0.1.0.tgz"; },
    /candidate manifest is not a local pack/);
  refuses((bad) => {
    bad.lock.packages[""].dependencies["@ocelli/core"] =
      "file:.ocelli-packs/ocelli-core-0.1.1.tgz";
  }, /candidate lock root disagrees with the manifest/);
  refuses((bad) => {
    bad.lock.packages["node_modules/@ocelli/core"].resolved =
      "https://registry.npmjs.org/@ocelli/core/-/core-0.1.0.tgz";
  }, /candidate lock entry for @ocelli\/core disagrees with the manifest/);
});

test("differing local versions replace only the local entries before npm resolves", () => {
  const f = fixture();
  const pinned = globalThis.structuredClone(f.lock);
  const bytes = Buffer.from("repacked at 0.1.1");
  const next = packs("0.1.1").map((pack) => ({ ...pack, bytes }));
  const prepared = prepareCandidateLock(f.lock, next);

  for (const pack of next) {
    assert.equal(Object.hasOwn(prepared.lock.packages, "node_modules/" + pack.name), false);
    assert.equal(prepared.preserved.has("node_modules/" + pack.name), false);
  }
  assert.deepEqual(prepared.preserved.get("node_modules/dcmjs"),
    { version: "0.52.2", integrity: "sha512-registry-dcmjs-0.52.2" });
  assert.deepEqual(prepared.lock.packages["node_modules/dcmjs"],
    pinned.packages["node_modules/dcmjs"]);
  assert.deepEqual(f.lock, pinned, "the pinned lock is not mutated in place");

  const after = resolve(f, "0.1.1", hash(bytes));
  assertPreservedNonlocal(prepared.preserved, after.lock);
  for (const pack of next) assertResolvedPack({ ...after, pack });
  assert.equal(Object.hasOwn(after.lock.packages, "node_modules/dcmjs"), false);
  assert.deepEqual(after.lock.packages["node_modules/pako"],
    pinned.packages["node_modules/pako"]);
});

test("a same-version repack takes the new integrity and resolution preserves nonlocal entries", () => {
  const f = fixture();
  const bytes = Buffer.from("repacked at the same version");
  const next = packs("0.1.0").map((pack) => ({ ...pack, bytes }));
  const prepared = prepareCandidateLock(f.lock, next);
  const after = resolve(f, "0.1.0", hash(bytes));

  assertPreservedNonlocal(prepared.preserved, after.lock);
  for (const pack of next) assertResolvedPack({ ...after, pack });

  const core = next.find((pack) => pack.name === "@ocelli/core");
  const stale = globalThis.structuredClone(after.lock);
  stale.packages["node_modules/@ocelli/core"].integrity = "sha512-locked-ocelli-core-0.1.0";
  assert.throws(() => assertResolvedPack({ manifest: after.manifest, lock: stale, pack: core }),
    /does not match the repacked tarball/);

  const bumped = globalThis.structuredClone(after.lock);
  bumped.packages["node_modules/pako"].version = "2.2.0";
  assert.throws(() => assertPreservedNonlocal(prepared.preserved, bumped),
    /changed the version of node_modules\/pako/);

  const rehashed = globalThis.structuredClone(after.lock);
  rehashed.packages["node_modules/react"].integrity = "sha512-other";
  assert.throws(() => assertPreservedNonlocal(prepared.preserved, rehashed),
    /changed the integrity of node_modules\/react/);
});
