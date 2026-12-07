// F-262's opt-in build only. run.mjs retains the incumbent profile.
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, realpath, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";

import { buildStableProfile, CODEC_WASM, PAGE_SOURCE, packageNameOf } from "./build-page.mjs";
import { isEntryPoint, oraclePath } from "./src/paths.mjs";

const PROFILE = "reference-5.28.0";
const LOCK_SHA256 = "bdf8aa00a4c13b7e73f94adf62db1fdbc31ab71ba88090e081a9218b118a3886";
const REGISTRY_HEAD = "ef81b5b0b3cdff1a59b234dedc19432fd26b33bf";
const CODECS = { ...CODEC_WASM, "jpegxlwasm_decode.wasm": "@cornerstonejs/codec-libjxl/decodewasm" };
const ASSET_SHA256 = {
  "charlswasm_decode.wasm": "7e3696ecffee534d7c188ff91790812710c0a267fcbf78620b19da6bc78979f4",
  "openjpegwasm_decode.wasm": "5aff4e65444480a402898fe7369a9d2bc77e8181f858fc0d10150b2dabf07dee",
  "libjpegturbowasm_decode.wasm": "572510e3f5b0f46a7b5e69e1c5260ea97b2fd59851c83d5e9d54e59775944b20",
  "openjphjs.wasm": "4f5d495f3eacd36a9e5e04c51dd94d48fdf2222120b28b9b006869478e757a39",
  "jpegxlwasm_decode.wasm": "bc37b0f5ed04beb177182a65480371b9ffb1946f59d2ffbe8ddc86f02d6b4dbe",
};
const LOADER = "@cornerstonejs/dicom-image-loader";
const WORKER = "decodeImageFrameWorker.js";
const LOSSLESS = "@cornerstonejs/jpeg-lossless-decoder-js";
const LOSSLESS_ESM = "release/lossless.js";
const LOSSLESS_SHA256 = "75f8964c354d0f787b8ebe8e812f5e87abc8df92c9d5f5fd1c2220f04b8e22d7";
const WORKER_SHA256 = "706849e428e75ea0205432a48b69116624cf1db92e475917377e5af9df706c71";
const ORACLE_SOURCE = [PAGE_SOURCE, oraclePath("src")];

function inside(root, path) {
  const part = relative(root, path);
  return part !== ".." && !part.startsWith(`..${sep}`) && !isAbsolute(part);
}

async function digest(path) {
  return createHash("sha256").update(await readFile(path)).digest("hex");
}

async function assertDigest(path, expected) {
  const actual = await digest(path);
  if (actual !== expected) throw new Error(`${PROFILE}: ${basename(path)} SHA-256 ${actual}, expected ${expected}`);
  return actual;
}

async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}

async function loadReference(install) {
  const root = await realpath(install);
  const lockPath = join(root, "package-lock.json");
  await assertDigest(lockPath, LOCK_SHA256);
  const { packages } = await readJson(lockPath);
  const manifestPath = join(root, "package.json");
  const declared = await readJson(manifestPath);
  const modules = join(root, "node_modules");
  const pins = { ...packages[""].dependencies, ...packages[""].devDependencies };
  const versions = { ...declared.dependencies, ...declared.devDependencies };
  if (Object.keys(pins).length !== Object.keys(versions).length
      || Object.entries(pins).some(([name, expected]) => versions[name] !== expected)) {
    throw new Error(`${PROFILE}: profile manifest disagrees with the approved lock`);
  }
  for (const [name, expected] of Object.entries(pins)) {
    const pkg = await realpath(join(modules, name));
    const actual = await readJson(join(pkg, "package.json"));
    if (!inside(modules, pkg) || actual.name !== name || actual.version !== expected) {
      throw new Error(`${PROFILE}: ${name} must be installed in this profile at ${expected}`);
    }
  }

  const requested = createRequire(manifestPath);
  const loader = dirname(requested.resolve(`${LOADER}/package.json`));
  const worker = join(loader, "dist", "esm", WORKER);
  const lossless = await realpath(join(modules, LOSSLESS, LOSSLESS_ESM));
  await assertDigest(worker, WORKER_SHA256);
  await assertDigest(lossless, LOSSLESS_SHA256);
  const assetPaths = {};
  for (const [file, specifier] of Object.entries(CODECS)) {
    const path = await realpath(requested.resolve(specifier));
    if (!inside(join(modules, packageNameOf(specifier)), path)) {
      throw new Error(`${PROFILE}: ${specifier} resolved outside its installed package`);
    }
    await assertDigest(path, ASSET_SHA256[file]);
    assetPaths[file] = relative(root, path);
  }

  return {
    root,
    versions,
    assetPaths,
    workerPath: relative(root, worker),
    losslessPath: relative(root, lossless),
    resolve: requested.resolve,
    esbuild: requested("esbuild"),
    codecs: CODECS,
    // Bare imports authored in this checkout enter the isolated profile.
    // Imports inside the installed packages keep esbuild's browser resolution.
    plugin: { name: "isolated-oracle-profile", setup(build) {
      build.onResolve({ filter: /^[^./]/ }, (args) => {
        if (!args.importer || !ORACLE_SOURCE.some((dir) => inside(dir, args.importer))) return;
        return build.resolve(args.path, { resolveDir: root, kind: args.kind });
      });
    } },
    async checkGraph(graph) {
      const observedPackages = new Set();
      for (const input of Object.keys(graph.inputs)) {
        if (input.startsWith("node-builtin-stub:")) continue;
        const path = await realpath(resolve(root, input));
        if (ORACLE_SOURCE.some((dir) => inside(dir, path)) && !path.includes(`${sep}node_modules${sep}`)) continue;
        if (!inside(modules, path)) throw new Error(`${PROFILE}: build input resolved outside the profile: ${input}`);
        const parts = relative(root, path).split(sep);
        const parent = parts.lastIndexOf("node_modules");
        const key = parts.slice(0, parent + (parts[parent + 1].startsWith("@") ? 3 : 2)).join("/");
        observedPackages.add(key);
      }
      for (const key of observedPackages) {
        const actual = await readJson(join(root, key, "package.json"));
        if (!packages[key]?.integrity || actual.version !== packages[key].version) {
          throw new Error(`${PROFILE}: bundle uses ${key} without its locked version`);
        }
      }
      const workerOutput = Object.entries(graph.outputs).find(([name]) => basename(name) === WORKER)?.[1];
      const workerInputs = new Set(Object.keys(workerOutput?.inputs ?? {}).map((name) => resolve(root, name)));
      const factories = Object.entries(CODECS).map(([file, specifier]) =>
        join(modules, packageNameOf(specifier), "dist", file.replace(/\.wasm$/, ".js")));
      if (!workerInputs.has(worker) || !workerInputs.has(lossless) || factories.some((file) => !workerInputs.has(file))) {
        throw new Error(`${PROFILE}: loader worker did not bundle the pinned decoder graph`);
      }
    },
  };
}

export async function buildStablePage(install, output = oraclePath("out")) {
  const reference = await loadReference(install);
  await mkdir(output, { recursive: true });
  const dist = await mkdtemp(join(await realpath(output), `${PROFILE}-`));
  await buildStableProfile(dist, reference);
  const workerSha256 = await digest(join(dist, WORKER));
  const codecWasm = {};
  for (const [file, installedPath] of Object.entries(reference.assetPaths)) {
    const sha256 = await assertDigest(join(dist, "wasm", file), ASSET_SHA256[file]);
    codecWasm[file] = { installedPath, sha256 };
  }
  const receipt = {
    profile: PROFILE,
    scope: "static-build-only",
    registryGitHead: REGISTRY_HEAD,
    lockSha256: LOCK_SHA256,
    installedVersions: reference.versions,
    tools: { node: process.version, esbuild: reference.esbuild.version },
    worker: { installedPath: reference.workerPath, installedSha256: WORKER_SHA256, builtSha256: workerSha256 },
    scopedLossless: { installedPath: reference.losslessPath, sha256: LOSSLESS_SHA256 },
    codecWasm,
  };
  await writeFile(join(dist, "reference-build.json"), `${JSON.stringify(receipt, null, 2)}\n`);
  return dist;
}

if (isEntryPoint(import.meta.url)) {
  const [install, ...extra] = process.argv.slice(2);
  if (!install || extra.length) {
    console.error("Usage: node tools/oracle/build-stable-page.mjs <approved-5.28.0-install>");
    process.exitCode = 1;
  } else {
    console.log(await buildStablePage(install));
  }
}
