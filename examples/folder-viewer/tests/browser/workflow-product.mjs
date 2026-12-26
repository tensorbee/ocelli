import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { realpath, stat } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const viewer = "examples/folder-viewer";
const packageFiles = ["ocelli_wasm.js", "ocelli_wasm_bg.wasm"];
const hashJson = value => createHash("sha256").update(JSON.stringify(value)).digest("hex");

async function fileHash(path) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest("hex");
}

function assetsFor(profile) {
  // F-310. `equipped` serves the portable asset set, because it runs no
  // native Scrubber and so loads no video route.
  assert(["portable", "equipped", "equipped-native"].includes(profile), "unknown viewer workflow profile");
  const paths = [
    ["/", `${viewer}/src/page.html`],
    ["/more", `${viewer}/src/more.html`],
    ["/use", `${viewer}/src/use.html`],
    ["/annotation-correlation.js", `${viewer}/src/annotation-correlation.js`],
    ["/study-sources.js", `${viewer}/src/study-sources.js`],
    ...["decode", "render", "volume"].map(name => [`/${name}-worker.js`, `${viewer}/src/${name}-worker.js`]),
    ...["viewer-select", "rendered-capture", "gpu-inference", "display-window"].map(name => [`/lib/${name}.js`, `${viewer}/dist/${name}.js`]),
    ...["ort.webgpu.min.mjs", "ort-wasm-simd-threaded.asyncify.mjs", "ort-wasm-simd-threaded.asyncify.wasm", "LICENSE"]
      .map(name => [`/lib/onnxruntime-web/${name}`, `${viewer}/dist/onnxruntime-web/${name}`]),
    ...["index", "dicomweb-viewer", "conformance", "conformance.generated", "bulk", "commands",
      "ocelli-error", "options", "generated", "document-codec", "generated/document-wasm",
    ].map(name => [`/lib/ocelli-core/${name}.js`, `packages/core/dist/${name}.js`]),
  ];
  const packages = [["ocelli-wasm", "pkg"], ["ocelli-wasm-decode", "pkg-decode"],
    ["ocelli-volume", "pkg-volume"], ["ocelli-wasm-checks", "pkg-checks"],
    ["ocelli-presentation", "pkg-presentation"]];
  if (profile === "equipped-native") {
    for (const name of ["video.worker", "video-folder-page", "video-folder", "video-folder.worker",
      "video-protocol", "video-outcome", "video-query", "viewport", "dicomweb"]) {
      paths.push([`/lib/ocelli-core/${name}.js`, `packages/core/dist/${name}.js`]);
    }
    packages.push(["ocelli-video", "pkg-video"]);
  }
  for (const [route, directory] of packages) {
    for (const name of packageFiles) {
      paths.push([`/lib/${route}/${name}`, `crates/ocelli-wasm/${directory}/${name}`]);
    }
  }
  return paths.sort(([left], [right]) => left.localeCompare(right, "en"));
}

export function workflowAssetRoutes(profile) {
  return assetsFor(profile).map(([route]) => route);
}

export async function bindWorkflowProduct(repo, tree, binary, profile) {
  assert.match(tree, /^[0-9a-f]{40}$/u, "expected an exact staged tree");
  function checkTree() {
    const git = (...args) => execFileSync("git", ["--no-optional-locks", ...args], { cwd: repo });
    assert.equal(git("cat-file", "-t", tree).toString().trim(), "tree");
    git("diff", "--cached", "--quiet", tree, "--");
    git("diff", "--quiet", "--");
    assert.equal(git("ls-files", "--others", "--exclude-standard").length, 0,
      "stage the product and workflow sources before binding");
  }

  checkTree();
  assert((await stat(binary)).mode & 0o111, "expected an executable release viewer");
  const rows = await Promise.all(assetsFor(profile).map(async ([route, relative]) =>
    [route, await fileHash(resolve(repo, relative))]));
  const waveform = [
    ["/lib/ocelli-core/waveform.js", "packages/core/dist/waveform.js"],
    ...packageFiles.map(name => [`/lib/ocelli-wasm-waveform/${name}`, `crates/ocelli-wasm/pkg-waveform/${name}`]),
  ];
  const mpeg2 = ["video-folder", "video-folder-page", "video-protocol"].map(name =>
    [`/lib/ocelli-core/${name}.js`, `packages/core/dist/${name}.js`]);
  async function hashes(paths) {
    return Object.fromEntries(await Promise.all(paths.map(async ([route, relative]) =>
      [route, await fileHash(resolve(repo, relative))])));
  }
  const [waveformAssets, mpeg2Assets, binarySha256] = await Promise.all([
    hashes(waveform), hashes(mpeg2), fileHash(binary),
  ]);
  checkTree();
  const servedAssetsSha256 = hashJson(rows);
  const productIdentity = { schema: "f262-named-product-v1", tree, binarySha256, servedAssetsSha256 };
  const binding = { tree, binarySha256, servedAssetsSha256, artifactDigest: hashJson(productIdentity) };
  return { binding, productIdentity, assets: Object.fromEntries(rows), waveformAssets, mpeg2Assets };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [tree, binary, profile = "portable", ...extra] = process.argv.slice(2);
  assert(tree && binary && extra.length === 0, "usage: node workflow-product.mjs TREE VIEWER [PROFILE]");
  const product = await bindWorkflowProduct(process.cwd(), tree, await realpath(binary), profile);
  process.stdout.write(JSON.stringify(product, null, 2) + "\n");
}
