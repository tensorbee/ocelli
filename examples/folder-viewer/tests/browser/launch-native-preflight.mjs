import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { constants, createReadStream } from "node:fs";
import { access, readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { dirname, isAbsolute, join } from "node:path";
import { pathToFileURL } from "node:url";

const script = "examples/folder-viewer/tests/browser/video.mjs";
const args = ["--native-scrubber"];
const approvedInputs = [
  ["video_h264_mp4", "1.2.840.10008.1.2.4.102"], ["video_h264_ts", "1.2.840.10008.1.2.4.102.1"],
  ["video_hevc_main_mp4", "1.2.840.10008.1.2.4.107"], ["video_hevc_main_ts", "1.2.840.10008.1.2.4.107"],
];
const sha = /^[0-9a-f]{64}$/u;
const treeId = /^[0-9a-f]{40}$/u;
const chromeRelease = /^\d+\.\d+\.\d+\.\d+$/u;
const fixedManifest = "corpus/manifest.tsv";

async function fileHash(path) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest("hex");
}

function hashJson(value) {
  return createHash("sha256").update(JSON.stringify(value)).digest("hex");
}

function verifiedRequest(request, chromeVersion) {
  assert.match(chromeVersion, chromeRelease, "expected the approved Chrome stable version");
  for (const key of ["repo", "viewer", "corpus"]) {
    assert(isAbsolute(request[key]), `expected recorder-owned absolute ${key}`);
  }
  assert.match(request.tree, treeId);
  for (const key of ["nodeSha256", "scriptSha256"]) assert.match(request[key], sha);
  const { productIdentity, artifactDigest, assets } = request.product;
  const routes = Object.entries(assets).sort(([left], [right]) => left.localeCompare(right, "en"));
  assert.equal(routes.length, 37, "native preflight needs the equipped common routes");
  assert(routes.every(([route, digest]) => route.startsWith("/") && sha.test(digest)));
  for (const route of ["/", "/more", "/use", "/lib/ocelli-core/video.worker.js",
    "/lib/ocelli-video/ocelli_wasm.js", "/lib/ocelli-video/ocelli_wasm_bg.wasm"]) {
    assert.match(assets[route], sha, `missing native preflight route ${route}`);
  }
  const { binarySha256 } = productIdentity;
  assert.match(binarySha256, sha);
  assert.deepEqual(productIdentity, { schema: "f262-named-product-v1", tree: request.tree, binarySha256,
    servedAssetsSha256: hashJson(routes) });
  assert.equal(artifactDigest, hashJson(productIdentity));
}

function lockVersion(lock, packageName) {
  const root = lock.packages?.[""];
  const version = root?.dependencies?.[packageName] ?? root?.devDependencies?.[packageName];
  assert.match(version, /^\d+\.\d+\.\d+$/u, `expected an exact locked ${packageName} version`);
  assert.equal(lock.packages[`node_modules/${packageName}`]?.version, version);
  return version;
}

async function browserIdentity(repo, chromeVersion) {
  const benchLockPath = join(repo, "tools/bench/package-lock.json");
  const oracleLockPath = join(repo, "tools/oracle/package-lock.json");
  const [benchLock, oracleLock] = await Promise.all([benchLockPath, oracleLockPath]
    .map(async path => JSON.parse(await readFile(path, "utf8"))));
  const playwright = lockVersion(benchLock, "playwright");
  assert.equal(lockVersion(oracleLock, "playwright"), playwright);
  const require = createRequire(join(repo, "tools/bench/package.json"));
  assert.equal(require("playwright/package.json").version, playwright, "installed Playwright differs from the lock");
  const core = benchLock.packages["node_modules/playwright-core"]?.version;
  assert.equal(benchLock.packages["node_modules/playwright"].dependencies["playwright-core"], core);
  assert.equal(oracleLock.packages["node_modules/playwright-core"]?.version, core);
  assert.equal(require("playwright-core/package.json").version, core, "installed Playwright Core differs from the lock");
  const { registry } = require("playwright-core/lib/coreBundle");
  const launcher = registry.registry.findExecutable("chrome").executablePath("javascript");
  assert(launcher && isAbsolute(launcher), "the locked Playwright Chrome channel cannot be resolved");
  await access(launcher, constants.X_OK);
  const contents = dirname(dirname(launcher));
  const info = join(contents, "Info.plist");
  const installed = execFileSync("/usr/libexec/PlistBuddy", ["-c", "Print :CFBundleShortVersionString", info],
    { encoding: "utf8" }).trim();
  assert.equal(installed, chromeVersion, "Chrome stable differs from the approved recording version");
  const framework = join(contents, "Frameworks/Google Chrome Framework.framework/Versions/Current/Google Chrome Framework");
  const [chromeLauncherSha256, chromeFrameworkSha256] = await Promise.all([fileHash(launcher), fileHash(framework)]);
  return { playwright, chrome: installed, chromeLauncherSha256, chromeFrameworkSha256 };
}

export function verifyNativePreflightProof(request, chromeVersion, proof) {
  verifiedRequest(request, chromeVersion);
  for (const field of ["productIdentity", "artifactDigest", "assets"]) {
    assert.deepEqual(proof[field], request.product[field], "native preflight product differs from the recorder");
  }
  const { acquisition, inputs } = proof;
  assert.deepEqual([acquisition.harnessTree, acquisition.script, acquisition.args,
    acquisition.node, acquisition.scriptSha256, acquisition.chrome],
  [request.tree, script, args, request.nodeSha256, request.scriptSha256, chromeVersion]);
  for (const field of ["rootLock", "benchLock", "corpusManifest", "chromeLauncherSha256", "chromeFrameworkSha256"]) {
    assert.match(acquisition[field], sha);
  }
  assert.match(acquisition.playwright, /^\d+\.\d+\.\d+$/u);
  assert.deepEqual(inputs.map(({ name, transferSyntax }) => [name, transferSyntax]), approvedInputs);
  for (const { license, sha256 } of inputs) {
    assert.equal(license, "MIT OR Apache-2.0");
    assert.match(sha256, sha);
  }
  return proof;
}

async function inspect(request, chromeVersion) {
  verifiedRequest(request, chromeVersion);
  assert.equal(process.platform, "darwin", "the equipped native preflight requires macOS");
  const { repo, tree, viewer, corpus } = request;
  const importer = relative => import(pathToFileURL(join(repo, relative)).href);
  const manifest = join(repo, fixedManifest);
  const [{ bindWorkflowProduct }, { verifyVideoScrubberInputs }] = await Promise.all([
    importer("examples/folder-viewer/tests/browser/workflow-product.mjs"), importer(script),
  ]);
  const [product, chrome, inputs, scriptSha256, rootLock, benchLock, corpusManifest, node] = await Promise.all([
    bindWorkflowProduct(repo, tree, viewer, "equipped-native"),
    browserIdentity(repo, chromeVersion),
    verifyVideoScrubberInputs(corpus, manifest),
    fileHash(join(repo, script)), fileHash(join(repo, "package-lock.json")),
    fileHash(join(repo, "tools/bench/package-lock.json")), fileHash(manifest), fileHash(process.execPath),
  ]);
  const { productIdentity, assets } = product;
  const acquisition = { harnessTree: tree, script, args, scriptSha256, rootLock, benchLock, corpusManifest, node, ...chrome };
  return verifyNativePreflightProof(request, chromeVersion, { productIdentity, artifactDigest: product.binding.artifactDigest,
    acquisition, assets, inputs: inputs.map(({ name, transferSyntax, license, sha256 }) => ({ name, transferSyntax, license, sha256 })) });
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [mode, option, chromeVersion, ...extra] = process.argv.slice(2);
  assert(mode === "--verify-only" && option === "--chrome-version" && chromeVersion && !extra.length,
    "usage: node launch-native.mjs --verify-only --chrome-version VERSION < recorder-request.json");
  let body = "";
  process.stdin.setEncoding("utf8");
  for await (const piece of process.stdin) body += piece;
  const result = await inspect(JSON.parse(body), chromeVersion);
  process.stdout.write(JSON.stringify(result, null, 2) + "\n");
}
