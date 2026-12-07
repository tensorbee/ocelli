// Build the static reference page from the installed cornerstone3D packages.
//
// The plan's step 2 says the render page is static. It is built here, once per
// run, rather than served by a dev server, so the bytes the browser executes
// are a file on disk that can be inspected after a divergence.
//
// Three kinds of thing have to end up in `page/dist`, beside the four HTML
// documents that load them:
//
// 1. `app.js`, the bundled stack page entry, and `volume.js`, the bundled
//    volume and MPR page entry (F-X007), plus `bench.js` (F-223) and
//    `ecg.js`, the bundled ECG comparison page entry (F-288). Four pages
//    and separate bench bundling: the
//    volume pass loads its own page after the stack page has been closed, so
//    the stack render is provably the same program it was.
// 2. `decodeImageFrameWorker.js`, under exactly that name and beside `app.js`.
//    `@cornerstonejs/dicom-image-loader`'s `init` starts its decode worker with
//    `new Worker(new URL('./decodeImageFrameWorker.js', import.meta.url))`, and
//    `import.meta.url` inside the bundle is the bundle's own URL.
// 3. The four codec `.wasm` binaries, under the names the decoders ask
//    `locateFile` for. The decoders resolve them against the `wasmBasePath`
//    the page passes to `init`, so they are looked up by name and not by the
//    bare-specifier `new URL` the sources fall back to.
//
// Nothing here is committed: `.gitignore`'s `dist/` rule matches at any depth,
// so `tools/oracle/page/dist` is ignored, and the whole tree is rebuilt from
// `node_modules` on every run.

import { mkdir, rm, copyFile, readFile, readdir, writeFile } from "node:fs/promises";
import { builtinModules, createRequire } from "node:module";
import { dirname, join, relative } from "node:path";
import { createHash } from "node:crypto";

import * as esbuild from "esbuild";

import { isEntryPoint, oraclePath } from "./src/paths.mjs";

const require = createRequire(import.meta.url);

export const PAGE_SOURCE = oraclePath("page");
export const PAGE_DIST = oraclePath("page", "dist");

/**
 * The render and comparison pages, each loading its own bundle.
 *
 * `index.html` is the stack render, `volume.html` is the volume and MPR
 * render, and `ecg.html` is the ECG waveform comparison (F-288). They are
 * separate documents in separate browser contexts rather than two viewports
 * in one, so a change to the volume pass cannot move a stack frame. That is a
 * property F-011 depends on while both stories are in flight.
 */
export const PAGE_HTML = ["index.html", "volume.html", "bench.html", "ecg.html"];

/**
 * Codec wasm binaries, keyed by the file name `locateFile` is asked for.
 *
 * These binaries decide the decoded pixels for every JPEG, JPEG-LS, JPEG 2000
 * and HTJ2K row. `run.mjs` pins the four packages by version in
 * `PINNED_CODECS`, which is a second list of the same four things, so
 * `checkPins` compares the two: a codec copied into the page and not pinned,
 * or pinned and not copied, is refused. `codecPackages` below is what makes
 * the comparison possible, by reducing each subpath specifier to its package
 * name.
 */
export const CODEC_WASM = {
  "charlswasm_decode.wasm": "@cornerstonejs/codec-charls/decodewasm",
  "openjpegwasm_decode.wasm": "@cornerstonejs/codec-openjpeg/decodewasm",
  "libjpegturbowasm_decode.wasm": "@cornerstonejs/codec-libjpeg-turbo-8bit/decodewasm",
  "openjphjs.wasm": "@cornerstonejs/codec-openjph/wasm",
};

/**
 * The four codec package names, from the specifiers above.
 *
 * A scoped subpath specifier is `@scope/name/subpath`, so the package name is
 * the first TWO segments. An unscoped one is `name/subpath`, so it is the
 * first. Taking two unconditionally would fail closed, because the resulting
 * non-existent name matches no pin, but the refusal would then name a package
 * that does not exist. Derived rather than written down again, because a third
 * hand-maintained list of the same four packages is what this exists to
 * prevent.
 */
export function packageNameOf(specifier) {
  const segments = specifier.split("/");
  return segments.slice(0, segments[0].startsWith("@") ? 2 : 1).join("/");
}

export function codecPackages() {
  return Object.values(CODEC_WASM).map(packageNameOf).sort();
}

// The loader's `init` starts its worker with
// `new Worker(new URL('./decodeImageFrameWorker.js', import.meta.url))`, so
// the built worker has to carry exactly that name beside `app.js`. The source
// is not one of the ten subpaths the package exports, so it is reached through
// the one of them that locates the package root, `./package.json`.
const WORKER_ENTRY = join(
  dirname(require.resolve("@cornerstonejs/dicom-image-loader/package.json")),
  "dist",
  "esm",
  "decodeImageFrameWorker.js",
);

const COMMON_PAGE_ENTRIES = [
  { in: join(PAGE_SOURCE, "app.mjs"), out: "app" },
  { in: join(PAGE_SOURCE, "volume.mjs"), out: "volume" },
  { in: join(PAGE_SOURCE, "ecg.mjs"), out: "ecg" },
  { in: WORKER_ENTRY, out: "decodeImageFrameWorker" },
];

const BENCH_PAGE_ENTRY = { in: join(PAGE_SOURCE, "bench.mjs"), out: "bench" };

export const VARIANT_ASSET_NAMES = Object.freeze([
  ...PAGE_HTML,
  ...[...COMMON_PAGE_ENTRIES, BENCH_PAGE_ENTRY].map(({ out }) => `${out}.js`),
  ...Object.keys(CODEC_WASM).map((name) => `wasm/${name}`),
].sort());

// The four codec glue files are Emscripten output built for both node and the
// browser. Their node branch is dead here, but it still names `fs`, `path` and
// friends, and esbuild resolves an import before it works out that nothing
// reaches it. Stubbing them empties the dead branch rather than shipping a
// polyfill for a code path the browser never enters. If one of these ever IS
// entered, the failure is an immediate `undefined is not a function` at the
// call site, not a silently wrong pixel.
const EMPTY_STUB = "module.exports = {};";

// `events` is the one that cannot be empty. `xmlbuilder2`, which vtk.js pulls
// in, does `class XMLBuilderCBImpl extends EventEmitter` at module scope, and
// extending `undefined` throws while the bundle is still evaluating, before
// anything of ours runs. So this one gets a real, small EventEmitter. It is
// never used: the class that extends it is on a code path the reference render
// does not enter.
const EVENT_EMITTER_STUB = `
class EventEmitter {
  constructor() { this._listeners = new Map(); }
  on(name, listener) {
    const existing = this._listeners.get(name) ?? [];
    existing.push(listener);
    this._listeners.set(name, existing);
    return this;
  }
  once(name, listener) {
    const wrapper = (...args) => { this.off(name, wrapper); listener(...args); };
    return this.on(name, wrapper);
  }
  off(name, listener) {
    const existing = this._listeners.get(name) ?? [];
    const at = existing.indexOf(listener);
    if (at >= 0) { existing.splice(at, 1); }
    return this;
  }
  removeListener(name, listener) { return this.off(name, listener); }
  removeAllListeners(name) {
    if (name === undefined) { this._listeners.clear(); } else { this._listeners.delete(name); }
    return this;
  }
  listeners(name) { return [...(this._listeners.get(name) ?? [])]; }
  emit(name, ...args) {
    const existing = this._listeners.get(name) ?? [];
    for (const listener of [...existing]) { listener(...args); }
    return existing.length > 0;
  }
}
module.exports = EventEmitter;
module.exports.EventEmitter = EventEmitter;
module.exports.default = EventEmitter;
`;

const STUB_CONTENTS = { events: EVENT_EMITTER_STUB };

const NODE_BUILTIN_STUB = {
  name: "node-builtin-stub",
  setup(build) {
    const names = builtinModules
      .filter((name) => !name.startsWith("_"))
      .map((name) => name.replace(/[.\\+*?[^\]$(){}=!<>|:-]/g, "\\$&"));
    const filter = new RegExp(`^(node:)?(${names.join("|")})$`);
    build.onResolve({ filter }, (args) => ({
      path: args.path,
      namespace: "node-builtin-stub",
    }));
    build.onLoad({ filter: /.*/, namespace: "node-builtin-stub" }, (args) => ({
      contents: STUB_CONTENTS[args.path.replace(/^node:/, "")] ?? EMPTY_STUB,
      loader: "js",
    }));
  },
};

function bundleOptions(dist) {
  return {
    outdir: dist,
    bundle: true,
    format: "esm",
    platform: "browser",
    target: "chrome120",
    // Read at a divergence, so it stays readable. Size is not a budget here,
    // this bundle never ships.
    minify: false,
    sourcemap: false,
    logLevel: "warning",
    define: { "process.env.NODE_ENV": '"production"' },
    plugins: [NODE_BUILTIN_STUB],
  };
}

export async function buildPage({ dist = PAGE_DIST, variant = "stock" } = {}) {
  // Refused before any filesystem work, so a bad variant cannot rm the dist.
  if (variant !== "stock" && variant !== "reference") {
    throw new Error('buildPage: variant must be "stock" or "reference"');
  }

  await rm(dist, { recursive: true, force: true });
  await mkdir(join(dist, "wasm"), { recursive: true });

  const shared = bundleOptions(dist);

  await esbuild.build({
    ...shared,
    entryPoints: COMMON_PAGE_ENTRIES,
  });

  // The variant is baked as an immutable constant into the bench entry only.
  // app, volume and the worker come from the call above with no variant
  // define, so the ECG page, app, volume and worker have the same bytes in both variants.
  await esbuild.build({
    ...shared,
    entryPoints: [BENCH_PAGE_ENTRY],
    define: {
      ...shared.define,
      // Boolean literal, not a string: esbuild folds `if (false)` and drops
      // the dead branch together with its dynamic import, so the stock bench
      // bundle carries no reference helper code, without minify.
      "window.__OCELLI_BENCH_REFERENCE__": variant === "reference" ? "true" : "false",
    },
  });

  for (const [name, specifier] of Object.entries(CODEC_WASM)) {
    await copyFile(require.resolve(specifier), join(dist, "wasm", name));
  }

  for (const name of PAGE_HTML) {
    await copyFile(join(PAGE_SOURCE, name), join(dist, name));
  }

  // F-273: a closed variant manifest, written only after every asset exists.
  // It carries the variant, the route version and the asset bindings, and no
  // digest of itself. manifest_sha256 lives outside the file.
  const route_version = variant === "reference" ? "f273-reference-v1" : "stock-5.8.2";
  const assets = [];
  const entries = await readdir(dist, { recursive: true, withFileTypes: true });
  const names = entries
    .filter((entry) => entry.isFile())
    .map((entry) => relative(dist, join(entry.parentPath, entry.name)).split("\\").join("/"))
    .sort();
  if (names.length !== VARIANT_ASSET_NAMES.length ||
      names.some((name, index) => name !== VARIANT_ASSET_NAMES[index])) {
    throw new Error("buildPage: emitted assets differ from declared assets");
  }
  for (const name of names) {
    assets.push({
      name,
      sha256: createHash("sha256").update(await readFile(join(dist, name))).digest("hex"),
    });
  }
  await writeFile(
    join(dist, "variant-manifest.json"),
    JSON.stringify({ variant, route_version, assets }, null, 2) + "\n",
  );

  return dist;
}

// The explicit stable builder supplies a fresh output and its verified
// isolated package resolver. The stock and F-273 variant paths stay above.
export async function buildStableProfile(dist, reference) {
  const worker = join(dirname(reference.resolve("@cornerstonejs/dicom-image-loader/package.json")),
    "dist", "esm", "decodeImageFrameWorker.js");
  await mkdir(join(dist, "wasm"));
  const options = bundleOptions(dist);
  const built = await reference.esbuild.build({
    ...options,
    absWorkingDir: reference.root,
    metafile: true,
    entryPoints: [...COMMON_PAGE_ENTRIES.slice(0, -1),
      { in: worker, out: "decodeImageFrameWorker" }, BENCH_PAGE_ENTRY],
    define: { ...options.define, "window.__OCELLI_BENCH_REFERENCE__": "false" },
    plugins: [...options.plugins, reference.plugin],
  });
  await reference.checkGraph(built.metafile);
  for (const [name, specifier] of Object.entries(reference.codecs)) {
    await copyFile(reference.resolve(specifier), join(dist, "wasm", name));
  }
  for (const name of PAGE_HTML) {
    await copyFile(join(PAGE_SOURCE, name), join(dist, name));
  }
}

if (isEntryPoint(import.meta.url)) {
  const dist = await buildPage();
  let bytes = 0;
  for (const name of PAGE_HTML) {
    bytes += (await readFile(join(dist, name), "utf8")).length;
  }
  process.stdout.write(
    `built ${dist} (${PAGE_HTML.length} pages, ${bytes} bytes of html)\n`,
  );
}
