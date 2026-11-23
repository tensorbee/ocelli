// The actual reference bundle proof, F-241 AC25.
//
// The comparison's reference page is only real if the pinned
// @cornerstonejs/core install actually bundles it. These checks run the
// installed esbuild on CPU, exactly as buildVideoComparisonPage does in a
// run: the positive check bundles the tracked page and asserts the pinned
// implementation and the page's grounded viewport type are in the output,
// and the negative control proves the same bundler refuses an invented
// export, which is how the checkpoint's `Constants` import would have
// failed. No module stub stands in for this proof and no browser runs.

import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

import { buildVideoComparisonPage, NODE_BUILTIN_STUB } from "../src/comparison_video.mjs";
import { repoPath } from "../src/paths.mjs";

const oracleRequire = createRequire(
  pathToFileURL(repoPath("tools", "oracle", "package.json")),
);

test("the tracked reference page bundles from the pinned install with the established browser shims", async () => {
  const dist = await mkdtemp(join(tmpdir(), "f241-video-bundle-"));
  try {
    await buildVideoComparisonPage(dist);
    const bundle = await readFile(join(dist, "video-cornerstone.js"), "utf8");
    // The pinned VideoViewport implementation is really in the bundle, its
    // own setVideoURL route with it, and the page's viewport type is the
    // pinned Enums export, not an invented Constants spelling.
    assert.match(bundle, /VideoViewport\s*=\s*class/);
    assert.match(bundle, /setVideoURL/);
    assert.match(bundle, /ViewportType\.VIDEO/);
    assert.ok(!bundle.includes("Constants.ViewportType"));
    // The established events shim is in the graph: xmlbuilder2 extends
    // EventEmitter at module scope, so an empty stub cannot bundle.
    assert.match(bundle, /EventEmitter\s*=\s*class/);
    const html = await readFile(join(dist, "video-cornerstone.html"), "utf8");
    assert.match(html, /video-cornerstone\.js/);
  } finally { await rm(dist, { recursive: true, force: true }); }
});

test("the same bundler refuses an invented export from the pinned install", async () => {
  const dir = await mkdtemp(join(tmpdir(), "f241-video-bundle-negative-"));
  try {
    await writeFile(
      join(dir, "invented.mjs"),
      'import { Constants } from "@cornerstonejs/core";\nexport const used = Constants.ViewportType.VIDEO;\n',
    );
    const esbuild = oracleRequire("esbuild");
    await assert.rejects(
      esbuild.build({
        entryPoints: [join(dir, "invented.mjs")],
        bundle: true,
        format: "esm",
        platform: "browser",
        outfile: join(dir, "invented.js"),
        absWorkingDir: dir,
        nodePaths: [repoPath("tools", "oracle", "node_modules")],
        plugins: [NODE_BUILTIN_STUB],
        logLevel: "silent",
      }),
      /No matching export/,
    );
  } finally { await rm(dir, { recursive: true, force: true }); }
});
