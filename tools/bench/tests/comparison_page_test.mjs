// Opted-in real-browser control of the comparison page's presentation state.
// The ordinary bench gate registers this suite and reports the explicit skip.
import assert from "node:assert/strict";
import test from "node:test";
import { Buffer } from "node:buffer";
import { createRequire } from "node:module";
import { mkdtemp, mkdir, writeFile, readFile, rm, cp, realpath, symlink } from "node:fs/promises";
import { tmpdir } from "node:os";
import { pathToFileURL } from "node:url";
import { runInNewContext } from "node:vm";
import { basename, join, relative } from "node:path";
import { longEl, mono16Part10, memoryFramePixels, shortEl } from "../src/viewer_work.mjs";
import { rgbStored, writeColourFrameFixtures } from "../src/viewer_colour_frame_fixture.mjs";
import { launchSide, openFolder, scroll, prepareInputs, windowStep, pixelPrecheck, measureAll, runComparison, syntheticMemoryAttribution, releaseSyntheticMemory, syntheticMemoryWitness } from "../src/comparison_run.mjs";
import { qualifyMemoryScroll } from "../src/comparison_memory.mjs";
import { repoPath } from "../src/paths.mjs";
import { CODEC_WASM, VARIANT_ASSET_NAMES, buildPage } from "../../oracle/build-page.mjs";
import { createHash } from "node:crypto";
import { serveDirectory } from "../../oracle/src/server.mjs";

/** These assertions use the visible canvas, independently of the page's flag. */
export async function assertCommittedPageState(actor) {
  const seen = await actor.page.evaluate(() => {
    const canvas = document.querySelector("#view canvas");
    const before = Array.from(canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data);
    const old = window.__bench.snapshot();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    const pending = window.__bench.snapshot();
    const after = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data;
    return { old, pending, samePixels: before.every((value, at) => value === after[at]),
      canvasVisible: canvas.width > 0 && canvas.height > 0 && window.getComputedStyle(canvas).visibility === "visible",
      beforeEdge: before.slice((Math.floor(canvas.height / 2) * canvas.width + Math.floor(canvas.width / 4)) * 4,
        (Math.floor(canvas.height / 2) * canvas.width + Math.floor(canvas.width / 4)) * 4 + 64) };
  });
  assert.equal(seen.samePixels, true);
  assert.equal(seen.canvasVisible, true);
  assert.equal(seen.old.commitSequence, seen.pending.commitSequence);
  assert.equal(seen.pending.blank, false, "pending work retains visible pixels");
  assert.equal(seen.pending.index, seen.old.index, "presented index waits for a real commit");
  await actor.page.waitForFunction((old) => {
    const now = window.__bench.snapshot();
    return now.commitSequence > old.commitSequence && now.index === 1 && !now.blank;
  }, seen.old, { timeout: 30000 });
  const displayed = await actor.page.evaluate(() => {
    const canvas = document.querySelector("#view canvas");
    const edge = Array.from(canvas.getContext("2d").getImageData(Math.floor(canvas.width / 4), Math.floor(canvas.height / 2), 16, 1).data);
    canvas.hidden = true;
    const hidden = window.__bench.snapshot();
    canvas.hidden = false;
    return { edge, hidden, visible: window.__bench.snapshot() };
  });
  assert.notDeepEqual(displayed.edge, seen.beforeEdge, "the opposite ramp really reached the canvas");
  assert.equal(displayed.hidden.blank, true, "an actually hidden canvas is blank");
  assert.equal(displayed.visible.blank, false);
}

test("actual presented frames stay distinct from pending work and hidden stages", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
}, async () => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-page-contract-"));
  const context = { actors: new Set(), headed: false, binary: repoPath("target", "release", "ocelli-folder-viewer") };
  let server;
  try {
    const directory = join(temp, "ct"); await mkdir(directory);
    for (const index of [0, 1]) {
      const pixels = Buffer.alloc(512 * 512 * 2);
      for (let at = 0; at < 512 * 512; at += 1) pixels.writeUInt16LE(index ? 511 - at % 512 : at % 512, at * 2);
      await writeFile(join(directory, `${index}.dcm`), mono16Part10({ rows: 512, columns: 512, pixels,
        instanceNumber: String(index + 1), sopClass: "1.2.840.10008.5.1.4.1.1.2",
        sopUid: `2.25.223301${index}`, seriesUid: "2.25.223300", modality: "CT" }));
    }
    const dist = join(temp, "page"); await buildPage({ dist });
    server = await serveDirectory(dist); context.origin = server.origin;
    const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
    context.chromium = require("playwright").chromium;
    const comparator = await launchSide("cornerstone", context);
    await openFolder(comparator, directory);
    await assertCommittedPageState(comparator);
    const referenceHeld = await syntheticMemoryAttribution(comparator);
    assert(referenceHeld.image_cache_bytes > 0);
    assert(referenceHeld.dataset_count > 0);
    await releaseSyntheticMemory(comparator);
    await releaseSyntheticMemory(comparator);
    assert.deepEqual(await syntheticMemoryAttribution(comparator), {
      image_cache_bytes: 0, dataset_cache_bytes: 0, dataset_count: 0, selected_files: 0,
    });
    assert.equal(await comparator.page.evaluate(() => window.__bench.snapshot().blank), true);
    await comparator.page.evaluate(() => {
      window.__bench.releaseMemory = async () => ({ image_cache_bytes: 1,
        dataset_cache_bytes: 0, dataset_count: 0, selected_files: 0 });
    });
    await assert.rejects(releaseSyntheticMemory(comparator), /retained its released caches/);
    await comparator.close();
    const native = await launchSide("ocelli", context);
    await openFolder(native, directory);
    await native.page.evaluate(() => { document.querySelector(".cell.active .stage").hidden = true; });
    const delivery = await scroll(native);
    assert(delivery.blank > 0, "the actual hidden native stage is sampled");
    const nativeHeld = await syntheticMemoryAttribution(native);
    assert(nativeHeld.native.frames > 0, "the viewer holds decoded native frames before release");
    assert(nativeHeld.page.file_count > 0, "the page holds the open file references before release");
    assert(nativeHeld.page.grey_cache_bytes > 0, "the page holds display pixels before release");
    await releaseSyntheticMemory(native);
    await releaseSyntheticMemory(native);
    const released = await syntheticMemoryAttribution(native);
    assert.equal(released.native.files, 0);
    assert.equal(released.native.frames, 0);
    assert.equal(released.native.inflight, 0);
    assert.equal(released.page.grey_cache_bytes, 0);
    assert.equal(released.page.file_count, 0);
    await native.close();
  } finally {
    await Promise.allSettled([...context.actors].map(actor => actor.close()));
    if (server) await server.close();
    await rm(temp, { recursive: true, force: true });
  }
});


test("memory witnesses distinguish physical slices, windows and ignored scroll keys", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
}, async () => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-memory-witness-"));
  const context = { actors: new Set(), headed: false, binary: repoPath("target", "release", "ocelli-folder-viewer") };
  let server;
  try {
    const directory = join(temp, "ct"); await mkdir(directory);
    for (const index of [0, 1]) {
      await writeFile(join(directory, `ct-${String(index).padStart(4, "0")}.dcm`), mono16Part10({
        rows: 512, columns: 512, pixels: memoryFramePixels(index), instanceNumber: String(index + 1),
        sopClass: "1.2.840.10008.5.1.4.1.1.2", sopUid: `2.25.29501${index}`,
        seriesUid: "2.25.295010", modality: "CT",
      }));
    }
    const dist = join(temp, "page"); await buildPage({ dist });
    server = await serveDirectory(dist); context.origin = server.origin;
    const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
    context.chromium = require("playwright").chromium;
    for (const side of ["ocelli", "cornerstone"]) {
      const actor = await launchSide(side, context);
      await openFolder(actor, directory);
      const first = await syntheticMemoryWitness(actor, 0, 40);
      assert.equal(first.index, 0);
      await assert.rejects(syntheticMemoryWitness(actor, 0, 48), /marker/);
      const canvasSelector = side === "ocelli" ? ".cell.active canvas.view" : "#view canvas";
      await actor.page.evaluate(selector => {
        const canvas = document.querySelector(selector);
        window.__firstMemoryBitmap = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height);
        window.__ignoreMemoryKeys = event => { if (event.key === "ArrowDown") event.stopImmediatePropagation(); };
        window.addEventListener("keydown", window.__ignoreMemoryKeys, true);
      }, canvasSelector);
      const ignored = await scroll(actor);
      assert(ignored.keys >= 120);
      assert.equal(ignored.frames, 0);
      assert.throws(() => qualifyMemoryScroll(ignored), /scroll/);
      await actor.page.evaluate(() => {
        window.removeEventListener("keydown", window.__ignoreMemoryKeys, true);
        document.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
      });
      const next = await syntheticMemoryWitness(actor, 1, 40);
      assert.notDeepEqual(next.samples, first.samples);
      await actor.page.evaluate(selector => {
        const canvas = document.querySelector(selector);
        canvas.getContext("2d").putImageData(window.__firstMemoryBitmap, 0, 0);
        delete window.__firstMemoryBitmap;
      }, canvasSelector);
      await assert.rejects(syntheticMemoryWitness(actor, 1, 40), /marker/);
      for (let index = 0; index < 9; index += 1) await windowStep(actor, 40 + index);
      const windowed = await syntheticMemoryWitness(actor, 1, 48);
      assert.notDeepEqual(windowed.samples, next.samples);
      await releaseSyntheticMemory(actor);
      await actor.close();
    }
  } finally {
    await Promise.allSettled([...context.actors].map(actor => actor.close()));
    if (server) await server.close();
    await rm(temp, { recursive: true, force: true });
  }
});

// Exercise the actual prepared subset, rather than the regular-file source
// directory used by the presentation-state control above.
test("prepared CT subset reaches both real folder consumers with the declared pixels", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
}, async () => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-prepared-browser-"));
  const context = { actors: new Set(), headed: false, binary: repoPath("target", "release", "ocelli-folder-viewer"),
    comparator: repoPath("target", "release", "ocelli-compare") };
  let server;
  try {
    const input = join(temp, "input"), prepared = join(temp, "prepared");
    await mkdir(input); await mkdir(prepared);
    const pixels = Buffer.alloc(512 * 512 * 2);
    for (let at = 0; at < 512 * 512; at += 1) pixels.writeUInt16LE(at % 512, at * 2);
    await writeFile(join(input, "own-ramp.dcm"), mono16Part10({ rows: 512, columns: 512, pixels,
      instanceNumber: "1", sopClass: "1.2.840.10008.5.1.4.1.1.2",
      sopUid: "2.25.223501", seriesUid: "2.25.223500", modality: "CT" }));
    const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
    const inputs = await prepareInputs(input, prepared, require("dicom-parser"), false);
    assert.equal(inputs.selections["pseudo-ct"].count, 1);
    const dist = join(temp, "page"); await buildPage({ dist });
    server = await serveDirectory(dist); context.origin = server.origin;
    context.chromium = require("playwright").chromium;
    for (const side of ["ocelli", "cornerstone"]) {
      const actor = await launchSide(side, context);
      await actor.page.evaluate(() => {
        window.__preparedUploadCount = null;
        document.addEventListener("change", (event) => {
          if (event.target?.id === "folder") window.__preparedUploadCount = event.target.files.length;
        }, true);
      });
      const opening = openFolder(actor, inputs.directories["pseudo-ct"]);
      opening.catch(() => {}); // The browser closes in finally if the upload assertion fails.
      await actor.page.waitForFunction(() => window.__preparedUploadCount !== null);
      assert.equal(await actor.page.evaluate(() => window.__preparedUploadCount), 1, `${side} must receive the selected file`);
      await opening;
      if (side === "ocelli") await windowStep(actor, 40, 400);
      const observed = await actor.page.evaluate(async (side) => {
        if (side === "cornerstone") await window.__bench.capture({ center: 40, width: 400, function: "LINEAR" });
        const canvas = document.querySelector(side === "ocelli" ? ".cell.active canvas.view" : "#view canvas");
        const image = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height);
        const samples = [0, 128, 511].map((x) => Array.from(image.data.slice((256 * canvas.width + x) * 4, (256 * canvas.width + x) * 4 + 4)));
        return { width: canvas.width, height: canvas.height, samples };
      }, side);
      assert.equal(observed.width, 512); assert.equal(observed.height, 512);
      // PS3.3 C.11.2.1.2.2, LINEAR c40/w400. Inputs0 and128 give
      // 40800/399 and73440/399, rounding to102 and184. Input511 clamps255.
      assert.deepEqual(observed.samples, [[102, 102, 102, 255], [184, 184, 184, 255], [255, 255, 255, 255]]);
      await actor.close();
    }
    // This is the real precheck/capture caller and release comparator. Manual
    // page captures above alone would miss a broken controller callback.
    let checked = await pixelPrecheck(context, inputs, temp);
    if (checked.needsHeaded) {
      context.headed = true;
      checked = await pixelPrecheck(context, inputs, temp);
    }
    assert.ok(checked.verdict, "the actual precheck must produce a comparator verdict");
    assert.equal(checked.verdict.passes, true);
    assert.equal(checked.verdict.low_information, false);
  } finally {
    await Promise.allSettled([...context.actors].map(actor => actor.close()));
    if (server) await server.close();
    await rm(temp, { recursive: true, force: true });
  }
});


test("F273 reference midpoint precheck captures the fixed same-stack frame", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
}, async () => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-midpoint-browser-"));
  const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
  const input = join(temp, "input"), prepared = join(temp, "prepared");
  const context = { actors: new Set(), headed: false, chromium: require("playwright").chromium,
    binary: repoPath("target", "release", "ocelli-folder-viewer"),
    comparator: repoPath("target", "release", "ocelli-compare") };
  let server;
  try {
    await mkdir(input); await mkdir(prepared);
    const pixels = Buffer.alloc(512 * 512 * 2);
    const clipped = Buffer.alloc(pixels.length);
    for (let pixel = 0; pixel < 512 * 512; pixel += 1) {
      pixels.writeInt16LE(pixel % 512, pixel * 2);
      clipped.writeInt16LE(-500, pixel * 2);
    }
    // Four source members force the lower middle decision. The first frame
    // and the other central frame both clip to black in the fixed window.
    for (const [index, name] of ["z", "c", "a", "b"].entries()) {
      await writeFile(join(input, name + ".dcm"), mono16Part10({
        rows: 512, columns: 512, signed: true, modality: "CT",
        sopClass: "1.2.840.10008.5.1.4.1.1.2",
        seriesUid: "2.25.273800", sopUid: "2.25." + (273801 + index),
        instanceNumber: String(index + 1), pixels: index === 1 ? pixels : clipped,
      }));
    }
    await writeFile(join(input, "own-dx.dcm"), mono16Part10({
      rows: 8, columns: 8, modality: "DX", sopClass: "1.2.840.10008.5.1.4.1.1.1.1",
      seriesUid: "2.25.273810", sopUid: "2.25.273811", instanceNumber: "1",
      pixels: Buffer.alloc(8 * 8 * 2),
    }));
    const inputs = await prepareInputs(input, prepared, require("dicom-parser"), true);
    for (const variant of ["stock", "reference"]) {
      const dist = await buildPage({ dist: join(temp, "page-" + variant), variant });
      server = await serveDirectory(dist);
      context.origin = server.origin;
      context.scalarReferenceVariant = variant;
      context.routeObservations = [];
      // Exercise stock against this same prepared pseudo CT. Its real
      // synthetic CT priority is covered by the controller tests.
      const stockDirectories = { ...inputs.directories };
      delete stockDirectories["synthetic-ct"];
      let checked = await pixelPrecheck(context, variant === "stock"
        ? { ...inputs, directories: stockDirectories } : inputs, temp);
      if (checked.needsHeaded) {
        context.headed = true;
        checked = await pixelPrecheck(context, variant === "stock"
          ? { ...inputs, directories: stockDirectories } : inputs, temp);
      }
      const reference = variant === "reference";
      assert.equal(checked.verdict.passes, reference);
      assert.equal(checked.verdict.low_information, !reference);
      assert.equal(context.routeObservations.length, 1);
      assert.deepEqual(context.calibrationFrame, reference ? {
        policy: "lower_midpoint", stack_length: 4, index: 1, matched: true,
      } : undefined);
      const raw = await readFile(join(temp, "reference.raw"));
      assert.equal(raw.length, 512 * 512 * 4);
      const rgba = [0, 128, 511].map(x => [...raw.subarray(x * 4, x * 4 + 4)]);
      assert.deepEqual(rgba, reference ? [[102, 102, 102, 255], [184, 184, 184, 255], [255, 255, 255, 255]]
        : Array.from({ length: 3 }, () => [0, 0, 0, 255]));
      await server.close();
      server = undefined;
    }
  } finally {
    await Promise.allSettled([...context.actors].map(actor => actor.close()));
    if (server) await server.close();
    await rm(temp, { recursive: true, force: true });
  }
});

test("actual warm orchestration retains one page and recovers after a trial input error", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
}, async () => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-warm-owner-"));
  const context = { actors: new Set(), headed: false, binary: repoPath("target", "release", "ocelli-folder-viewer") };
  const observed = [];
  let server;
  try {
    const input = join(temp, "input"), prepared = join(temp, "prepared");
    await mkdir(input); await mkdir(prepared);
    const pixels = Buffer.alloc(512 * 512 * 2);
    for (let at = 0; at < 512 * 512; at += 1) pixels.writeUInt16LE(at % 512, at * 2);
    await writeFile(join(input, "own-ramp.dcm"), mono16Part10({ rows: 512, columns: 512, pixels,
      instanceNumber: "1", sopClass: "1.2.840.10008.5.1.4.1.1.2",
      sopUid: "2.25.223601", seriesUid: "2.25.223600", modality: "CT" }));
    const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
    const inputs = await prepareInputs(input, prepared, require("dicom-parser"), false);
    const selected = inputs.directories["pseudo-ct"];
    const dist = join(temp, "page"); await buildPage({ dist });
    server = await serveDirectory(dist); context.origin = server.origin;
    const chromium = require("playwright").chromium;
    context.chromium = { async launch(options) {
      const browser = await chromium.launch(options);
      const state = { browser, before: [], after: [], pages: [] };
      const actorIndex = observed.length;
      observed.push(state);
      const newPage = browser.newPage.bind(browser);
      browser.newPage = async (...args) => {
        state.before.push(browser.contexts().length);
        const page = await newPage(...args);
        state.pages.push(page); state.after.push(browser.contexts().length);
        // A real missing-directory upload on the first actor's second
        // measured trial. Following trials restore the exact selected input.
        inputs.directories["pseudo-ct"] = actorIndex === 0 && state.pages.length === 3
          ? join(temp, "missing-input") : selected;
        return page;
      };
      return browser;
    } };
    // Three trials per side are a lifecycle fixture, not a change to the
    // production comparison.json counts or a performance observation.
    const definition = { metrics: [{ id: "open", n: 3, workloads: ["pseudo-ct"],
      cold: { state: "no", reason: "warm ownership fixture" }, warm: { state: "yes" } }] };
    const result = await measureAll(context, inputs, definition);
    const trials = result.raw.find((row) => row.metric === "open" && row.condition === "warm").trials;
    assert.equal(trials.filter((trial) => trial.error).length, 1);
    assert.equal(trials.find((trial) => trial.error).side, "ocelli");
    assert.equal(result.metrics.open["pseudo-ct/warm"].ocelli.state, "invalid");
    assert.equal(result.metrics.open["pseudo-ct/warm"].cornerstone.state, "measured");
    assert.equal(context.actors.size, 0);
    assert.equal(observed.length, 2);
    for (const state of observed) {
      assert.equal(state.pages.length, 4, "one priming page and three actual trial pages");
      assert(state.before.every((count) => count === 0), "the prior page and its owned context must close before creating the next");
      assert(state.after.every((count) => count === 1));
      assert(state.pages.every((page) => page.isClosed()), "including the page whose trial failed");
      assert.equal(state.browser.isConnected(), false);
    }
  } finally {
    await Promise.allSettled([...context.actors].map(actor => actor.close()));
    if (server) await server.close();
    await rm(temp, { recursive: true, force: true });
  }
});


// Drive the real metadata provider through pixelPrecheck and the controller.
// Only the public version string of one real browser is deliberately changed.
test("actual precheck environment mismatch retains a private refusal after closing both browsers", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
}, async () => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-environment-browser-"));
  const observed = []; let server, trials = 0, infrastructureClosed = false;
  try {
    const input = join(temp, "input"); await mkdir(input);
    const pixels = Buffer.alloc(512 * 512 * 2);
    for (let at = 0; at < 512 * 512; at += 1) pixels.writeUInt16LE(at % 512, at * 2);
    await writeFile(join(input, "own-ramp.dcm"), mono16Part10({ rows: 512, columns: 512, pixels,
      instanceNumber: "1", sopClass: "1.2.840.10008.5.1.4.1.1.2",
      sopUid: "2.25.223701", seriesUid: "2.25.223700", modality: "CT" }));
    const dist = join(temp, "page"); await buildPage({ dist });
    const { collectProvenanceParts } = await import("../src/comparison_run.mjs");
    const { execFileSync } = createRequire(import.meta.url)("node:child_process");
    const git = args => execFileSync("git", args, { cwd: repoPath(), encoding: "utf8" }).trim();
    const binary = repoPath("target", "release", "ocelli-folder-viewer");
    const comparator = repoPath("target", "release", "ocelli-compare");
    const binaryDigest = async path => createHash("sha256").update(await readFile(path)).digest("hex");
    const source = { head: git(["rev-parse", "HEAD"]), index_tree: git(["write-tree"]),
      binary_sha256: await binaryDigest(binary), comparator_sha256: await binaryDigest(comparator) };
    const provenanceParts = await collectProvenanceParts("stock", source, dist, VARIANT_ASSET_NAMES);
    server = await serveDirectory(dist);
    const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
    const chromium = require("playwright").chromium;
    const versions = [];
    const wrapped = { async launch(options) {
      const browser = await chromium.launch(options);
      const reported = observed.length === 0 ? browser.version() : "controlled-mismatched-browser";
      versions.push(reported); browser.version = () => reported;
      observed.push(browser); return browser;
    } };
    const out = join(temp, "out");
    await assert.rejects(runComparison({ pseudo: input, out, build: false }, {
      prepare: async (directory, prepared) => prepareInputs(directory, prepared, require("dicom-parser"), false),
      exclusive: async () => {},
      build: async () => ({ actors: new Set(), chromium: wrapped, origin: server.origin,
        binary, comparator, source, provenanceParts, assetNames: VARIANT_ASSET_NAMES,
        close: async () => { await server.close(); infrastructureClosed = true; } }),
      measure: async () => { trials += 1; throw new Error("environment refusal must not reach measurement"); },
    }), (error) => { assert.equal(error.exitCode, 2); assert(infrastructureClosed); return true; });
    assert.equal(trials, 0); assert.equal(observed.length, 2);
    assert(observed.every((browser) => !browser.isConnected()));
    const record = JSON.parse(await readFile(join(out, "comparison.json"), "utf8"));
    assert.equal(record.state, "refused_environment"); assert.deepEqual(record.metrics, {});
    assert.equal(record.format, "f273-comparison-v1");
    assert.equal(record.run_provenance.manifest_sha256, provenanceParts.manifest_sha256);
    assert.equal(Object.hasOwn(record, "pair_verdict"), false);
    assert.equal(record.versions["Ocelli Chromium"], versions[0]);
    assert.equal(record.versions["cornerstone3D Chromium"], versions[1]);
    assert(record.versions["Ocelli renderer"].length > 0);
    assert(record.versions["cornerstone3D renderer"].length > 0);
    const text = await readFile(join(out, "comparison.txt"), "utf8");
    for (const value of Object.values(record.versions)) assert(text.includes(value));
    await assert.rejects(readFile(join(out, "lock")), { code: "ENOENT" });
  } finally {
    await Promise.allSettled(observed.map((browser) => browser.close()));
    if (server) await server.close();
    await rm(temp, { recursive: true, force: true });
  }
});


test("F273 synthetic palette console boundary preserves pixels", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
  timeout: 150000,
}, async (t) => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-page-palette-"));
  const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
  let server, baselineBrowser = null, baselineVersion = null;
const context = { actors: new Set(), headed: false, binary: repoPath("target", "release", "ocelli-folder-viewer"), chromium: require("playwright").chromium };
  try {
    const generated = join(temp, "generated");
    const fixtures = await writeColourFrameFixtures(generated, 8);
    const paletteOnly = join(temp, "palette");
    await mkdir(paletteOnly);
    await writeFile(join(paletteOnly, "palette.dcm"), await readFile(fixtures.palette16.path));
    const dist = join(temp, "page");
    await buildPage({ dist });
    server = await serveDirectory(dist);
    context.origin = server.origin;
    const request = { center: 128, width: 256, function: "LINEAR" };

    baselineBrowser = await require("playwright").chromium.launch({ channel: "chromium", headless: true, args: ["--force-device-scale-factor=1"] });
    const baselinePage = await baselineBrowser.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 });
    baselinePage.setDefaultTimeout(120000);
    let branchEvents = 0;
    const pendingChecks = [];
    baselinePage.on("console", (message) => {
      if (message.type() !== "log") return;
      pendingChecks.push(message.args()[0].jsonValue().then((first) => {
        if (first === "[createImage] PALETTE COLOR before convertColorSpace") branchEvents += 1;
      }).catch(() => {}));
    });
    await baselinePage.goto(`${server.origin}/bench.html`);
    await baselinePage.waitForFunction(() => window.__benchLoaded);
    await baselinePage.evaluate(() => window.__bench.ready());
    await baselinePage.locator("#folder").setInputFiles(paletteOnly);
    await baselinePage.evaluate(() => window.__bench.open());
    const baseline = await baselinePage.evaluate(async (frameRequest) => window.__bench.capture(frameRequest), request);
    await Promise.all(pendingChecks);
    assert(branchEvents > 0, "the pinned createImage PALETTE COLOR console branch did not execute");
    baselineVersion = baselineBrowser.version();
    await baselineBrowser.close();
    baselineBrowser = null;

    const actor = await launchSide("cornerstone", context);
    try {
      let protectedEvents = 0;
      actor.page.on("console", () => { protectedEvents += 1; });
      await openFolder(actor, paletteOnly);
      const guarded = await actor.page.evaluate(async (frameRequest) => window.__bench.capture(frameRequest), request);
      const selectedNow = await actor.page.evaluate(() => window.__bench.selected());
      assert.equal(protectedEvents, 0, "the guarded launchSide actor emitted console events");
      assert.equal(guarded.width, 8);
      assert.equal(guarded.height, 8);
      assert(Buffer.from(guarded.rgba_base64, "base64").equals(Buffer.from(baseline.rgba_base64, "base64")), "the captured RGBA differs between the unprotected and guarded contexts");
      assert.equal(selectedNow.columns, 8);
      assert.equal(selectedNow.rows, 8);
      const baselineRgba = Buffer.from(baseline.rgba_base64, "base64");
      assert.equal(baselineRgba.length, 8 * 8 * 4, "the decoded baseline capture is not 8x8 RGBA");
      const rgbTuples = new Set();
      for (let offset = 0; offset < baselineRgba.length; offset += 4) {
        rgbTuples.add(`${baselineRgba[offset]},${baselineRgba[offset + 1]},${baselineRgba[offset + 2]}`);
      }
      assert(rgbTuples.size >= 2, "the decoded baseline capture does not contain at least two distinct RGB tuples");
      const decoded = Buffer.from(guarded.rgba_base64, "base64").length;
      t.diagnostic(JSON.stringify({ browser: baselineVersion, branch_events: branchEvents, protected_events: protectedEvents, rgba_bytes: decoded, width: guarded.width, height: guarded.height }));
    } finally {
      await actor.close();
      assert.equal(actor.browser.isConnected(), false, "the guarded actor browser was not closed");
    }
    assert.equal(context.actors.size, 0, "the guarded actor was not removed from the context");
    assert.equal(baselineBrowser, null, "the baseline browser was not closed");
  } finally {
    if (baselineBrowser) await baselineBrowser.close().catch(() => {});
    await Promise.allSettled([...context.actors].map(actor => actor.close()));
    if (server) await server.close();
    await rm(temp, { recursive: true, force: true });
  }
});


test("F273 early inline console call runs on fresh and recreated guarded pages", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
  timeout: 150000,
}, async () => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-page-f273-early-"));
  const invalidFolder = join(temp, "invalid");
  const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
  const context = { actors: new Set(), headed: false, binary: repoPath("target", "release", "ocelli-folder-viewer"), chromium: require("playwright").chromium };
  let server = null, baselineBrowser = null, actor = null;
  const attach = (page) => { let events = 0; page.on("console", () => { events += 1; }); return () => events; };
  const hashAssets = async (dist) => {
    const names = ["app.js", "volume.js", "bench.js", "ecg.js", "decodeImageFrameWorker.js", ...Object.keys(CODEC_WASM).map((name) => `wasm/${name}`)];
    const entries = [];
    for (const name of names) entries.push([name, createHash("sha256").update(await readFile(join(dist, name))).digest("hex")]);
    return Object.fromEntries(entries);
  };
const earlyCheck = async (page) => {
  const rejected = await page.evaluate(async () => {
    try { await window.__bench.open(); return false; }
    catch (err) { return err && err.message === "open: no folder open is in progress"; }
  });
  assert.strictEqual(
    rejected,
    true,
    'window.__bench.open() must reject with "open: no folder open is in progress" before any input'
  );
  await page.locator("#folder").setInputFiles(invalidFolder);
  await page.evaluate(() => window.__bench.open());
  const status = await page.locator("#status").textContent();
  assert.ok(
    status === "No DICOM series in that folder." ||
      status === "No DICOM series in that folder. 1 file could not be read.",
    'folder status must be one of the two approved no-DICOM-series source strings'
  );
  return status;
};
  try {
    await mkdir(invalidFolder, { recursive: true });
    await writeFile(join(invalidFolder, "invalid.bin"), Buffer.from([0]));
    const dist = join(temp, "page");
    await buildPage({ dist });
    const before = await hashAssets(dist);
    const htmlPath = join(dist, "bench.html");
    const html = await readFile(htmlPath, "utf8");
    const head = html.indexOf("<head>");
    assert(head !== -1, "built bench.html did not contain an exact head tag");
    await writeFile(htmlPath, html.slice(0, head + 6) + '<link rel="icon" href="data:image/svg+xml,%3Csvg%20xmlns%3D%27http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%27%20viewBox%3D%270%200%2016%2016%27%3E%3Crect%20width%3D%2716%27%20height%3D%2716%27%20fill%3D%27%232563eb%27%2F%3E%3C%2Fsvg%3E">' + '<script>window.__f273Early=true;console.log("F273 own synthetic early");</script>' + html.slice(head + 6));
    server = await serveDirectory(dist);
    context.origin = server.origin;
    assert.deepEqual(await hashAssets(dist), before, "the JS/WASM asset bytes changed after document instrumentation");

    baselineBrowser = await require("playwright").chromium.launch({ channel: "chromium", headless: true, args: ["--force-device-scale-factor=1"] });
    const baselinePage = await baselineBrowser.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 });
    baselinePage.setDefaultTimeout(120000);
    let baselineEvents = 0;
    baselinePage.on("console", () => { baselineEvents += 1; });
    await baselinePage.goto(`${server.origin}/bench.html`);
    await baselinePage.waitForFunction(() => window.__benchLoaded);
    await baselinePage.evaluate(() => window.__bench.ready());
    assert.equal(await baselinePage.evaluate(() => window.__f273Early), true, "the unprotected page did not execute the synthetic early inline script");
    assert(baselineEvents > 0, "the unprotected page emitted no console events");
    await baselineBrowser.close();
    baselineBrowser = null;

    actor = await launchSide("cornerstone", context, false);
    let count = attach(actor.page);
    await actor.navigate();
    assert.equal(await actor.page.evaluate(() => window.__f273Early), true, "the guarded page did not execute the synthetic early inline script");
    assert.equal(count(), 0, "the guarded page emitted console events");
    await earlyCheck(actor.page);
    assert.equal(count(), 0, "the guarded page emitted console events");

    const oldPage = actor.page;
    await actor.newPage(false);
    assert.equal(oldPage.isClosed(), true, "the recreated page did not close the previous trial page");
    count = attach(actor.page);
    await actor.navigate();
    assert.equal(await actor.page.evaluate(() => window.__f273Early), true, "the recreated page did not execute the synthetic early inline script");
    assert.equal(count(), 0, "the recreated page emitted console events");
    await earlyCheck(actor.page);
    assert.equal(count(), 0, "the recreated page emitted console events");

    await actor.close();
    assert.equal(context.actors.size, 0, "the guarded actor was not removed from the context");
    assert.equal(actor.browser.isConnected(), false, "the guarded actor browser was not closed");
    assert.deepEqual(await hashAssets(dist), before, "the JS/WASM asset bytes changed during the run");
  } finally {
    if (baselineBrowser) await baselineBrowser.close().catch(() => {});
    await Promise.allSettled([...context.actors].map((a) => a.close()));
    if (server) await server.close();
    await rm(temp, { recursive: true, force: true });
  }
});


test("F273 browser setup refuses input", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
  timeout: 150000,
}, async () => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-page-refusal-"));
  const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
  let server = null;
  const context = { actors: new Set(), headed: false, binary: repoPath("target", "release", "ocelli-folder-viewer") };
  try {
    const dist = join(temp, "page");
    await buildPage({ dist });
    server = await serveDirectory(dist);
    context.origin = server.origin;
    const syntheticDir = join(temp, "synthetic");
    await mkdir(syntheticDir);

    const run = async (mode) => {
      let setInputFilesCalls = 0;
      let pageErrors = 0;
      let actorReturned = 0;
      let browser = null;
      const pages = [];
      const chromium = {
        launch: async (options) => {
          browser = await require("playwright").chromium.launch(options);
          const newPage = browser.newPage.bind(browser);
          browser.newPage = async (...args) => {
            const page = await newPage(...args);
            pages.push(page);
            if (mode === "locked") page.on("pageerror", () => { pageErrors += 1; });
            const addInitScript = page.addInitScript.bind(page);
            page.addInitScript = async (fn, arg) => {
              if (typeof fn === "function" && fn.name === "installConsoleBoundary") {
                if (mode === "missing") return;
                return addInitScript(
                  `Object.defineProperty(console, "log", { value: console.log, writable: false, configurable: false });\n(${fn.toString()})();`,
                );
              }
              return addInitScript(fn, arg);
            };
            const locator = page.locator.bind(page);
            page.locator = (selector, ...rest) => {
              const found = locator(selector, ...rest);
              if (selector === "#folder") {
                const setInputFiles = found.setInputFiles.bind(found);
                found.setInputFiles = async (...setArgs) => {
                  setInputFilesCalls += 1;
                  return setInputFiles(...setArgs);
                };
              }
              return found;
            };
            return page;
          };
          return browser;
        },
      };
      const scoped = { ...context, chromium };
      try {
        await assert.rejects(
        (async () => {
          const actor = await launchSide("cornerstone", scoped);
          actorReturned += 1;
          await openFolder(actor, syntheticDir);
        })(),
        (error) => error.message === "the browser console boundary was not verified in the page" && error.cause?.exitCode === 2,
      );
      assert.equal(actorReturned, 0, "the actor was returned despite the refused setup");
        assert.equal(setInputFilesCalls, 0, "the folder input was driven despite the refused setup");
        assert.equal(scoped.actors.size, 0, "the refused actor was not removed from the context");
        if (mode === "locked") assert.ok(pageErrors >= 1, "the locked console.log init produced no pageerror witness");
        assert.equal(browser.isConnected(), false, "the refused browser was not disconnected");
        for (const page of pages) assert.ok(page.isClosed(), "a refused page was not closed");
      } finally {
        await Promise.allSettled([...scoped.actors].map((actor) => actor.close()));
        if (browser) await browser.close();
      }
    };

    await run("missing");
    await run("locked");
  } finally {
    await Promise.allSettled([...context.actors].map((actor) => actor.close()));
    if (server) await server.close();
    await rm(temp, { recursive: true, force: true });
  }
});

test('F273 buildPage refuses an unknown variant before touching an existing dist', async () => {
  const dir = await mkdtemp(join(tmpdir(), "f273-refuse-"));
  try {
    const dist = join(dir, "dist");
    await mkdir(dist, { recursive: true });
    const sentinel = join(dist, "sentinel.txt");
    const sentinelBytes = Buffer.from("sentinel bytes");
    await writeFile(sentinel, sentinelBytes);
    for (const variant of ["Reference", "", "colour", null]) {
      await assert.rejects(
        buildPage({ dist, variant }),
        { message: 'buildPage: variant must be "stock" or "reference"' },
      );
    }
    assert.deepEqual(await readFile(sentinel), sentinelBytes);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test('F273 stock and reference builds differ only in the bench reference branch', async () => {
  const dir = await mkdtemp(join(tmpdir(), "f273-variants-"));
  try {
    const dists = {
      default: join(dir, "dist-default"),
      stock: join(dir, "dist-stock"),
      reference: join(dir, "dist-reference"),
    };
    await buildPage({ dist: dists.default });
    await buildPage({ dist: dists.stock, variant: "stock" });
    await buildPage({ dist: dists.reference, variant: "reference" });

    const identicalNames = [
      "app.js",
      "volume.js",
      "ecg.js",
      "decodeImageFrameWorker.js",
      "bench.html",
      ...Object.keys(CODEC_WASM).map((name) => join("wasm", name)),
    ];
    for (const name of identicalNames) {
      const [a, b, c] = await Promise.all(
        ["default", "stock", "reference"].map((key) =>
          readFile(join(dists[key], name)),
        ),
      );
      assert.deepEqual(a, b, `${name} differs between default and stock`);
      assert.deepEqual(b, c, `${name} differs between stock and reference`);
    }

    const defaultBench = await readFile(join(dists.default, "bench.js"), "utf8");
    const stockBench = await readFile(join(dists.stock, "bench.js"), "utf8");
    const referenceBench = await readFile(join(dists.reference, "bench.js"), "utf8");

    assert.equal(defaultBench, stockBench);

    assert.ok(!stockBench.includes("readRescalePair"));
    assert.ok(!stockBench.includes("reference_loader"));
    assert.ok(referenceBench.includes("readRescalePair"));
    assert.ok(referenceBench.includes("installReferenceLoader"));

    assert.ok(stockBench.includes("if (false)"));
    assert.ok(referenceBench.includes("if (true)"));
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

// These are build-content facts about the produced bundles only. They do not
// prove anything about browser behaviour or install order.

test("F273 scalar reference observer reports route and current facts on the displayed image", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
}, async () => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-f273-browser-"));
  const context = { actors: new Set(), headed: false, binary: repoPath("target", "release", "ocelli-folder-viewer"),
    comparator: repoPath("target", "release", "ocelli-compare") };
  let server;
  try {
    const input = join(temp, "input"), prepared = join(temp, "prepared");
    await mkdir(input); await mkdir(prepared);
    const pixels = Buffer.alloc(512 * 512 * 2);
    for (let at = 0; at < 512 * 512; at += 1) pixels.writeUInt16LE(at % 512, at * 2);
    await writeFile(join(input, "own-ramp.dcm"), mono16Part10({ rows: 512, columns: 512, pixels,
      instanceNumber: "1", sopClass: "1.2.840.10008.5.1.4.1.1.2",
      sopUid: "2.25.223501", seriesUid: "2.25.223500", modality: "CT" }));
    const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
    const inputs = await prepareInputs(input, prepared, require("dicom-parser"), false);
    assert.equal(inputs.selections["pseudo-ct"].count, 1);
    for (const variant of ["stock", "reference"]) {
      const dist = join(temp, "page-" + variant);
      await buildPage({ dist, variant });
      server = await serveDirectory(dist); context.origin = server.origin;
      context.chromium = require("playwright").chromium;
      const actor = await launchSide("cornerstone", context);
      try {
        const ready = await actor.page.evaluate(() => window.__bench.scalarReferenceState());
        assert.equal(ready.phase, "ready");
        assert.equal(ready.current, null);
        if (variant === "stock") {
          assert.deepEqual(ready.installed_route, { route_version: "stock-5.8.2", installed: false,
            requested_target: null, requested_pre_scale: null });
        } else {
          assert.deepEqual(ready.installed_route, { route_version: "f273-reference-v1", installed: true,
            requested_target: "Float32Array", requested_pre_scale: false });
        }
        assert.deepEqual(Object.keys(await actor.page.evaluate(() => window.__bench.metadata())),
          ["core_version", "renderer", "cache_bytes", "workers", "hardware_concurrency"]);
        await openFolder(actor, inputs.directories["pseudo-ct"]);
        const state = await actor.page.evaluate(() => window.__bench.scalarReferenceState());
        assert.equal(state.phase, "committed");
        assert.notEqual(state.current, null);
        assert.equal(state.current.rows, 512);
        assert.equal(state.current.columns, 512);
        assert.equal(state.current.components, 1);
        assert.equal(state.current.storage, "unobserved");
        if (variant === "stock") {
          assert.equal(state.current.success, false);
          assert.equal(state.current.applied_count, 0);
          assert.equal(state.current.byte_size, 512 * 512 * globalThis[state.current.dtype].BYTES_PER_ELEMENT);
        } else {
          assert.equal(state.current.dtype, "Float32Array");
          assert.equal(state.current.success, true);
          assert.equal(state.current.applied_count, 1);
          assert.equal(state.current.byte_size, 512 * 512 * 4);
          assert.deepEqual(state.current.image_flags, { enabled: true, scaled: true });
          assert.deepEqual(state.current.frame_flags, { enabled: true, scaled: true });
        }
        await actor.page.evaluate(async () => {
          await window.__bench.capture({ center: 40, width: 400, function: "LINEAR" });
        });
        const observed = await actor.page.evaluate(() => {
          const canvas = document.querySelector("#view canvas");
          const image = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height);
          const samples = [0, 128, 511].map((x) => Array.from(image.data.slice((256 * canvas.width + x) * 4, (256 * canvas.width + x) * 4 + 4)));
          return { width: canvas.width, height: canvas.height, samples };
        });
        assert.equal(observed.width, 512); assert.equal(observed.height, 512);
        // PS3.3 C.11.2.1.2.2, LINEAR c40/w400. Inputs 0 and 128 give
        // 40800/399 and 73440/399, rounding to 102 and 184. Input 511 clamps 255.
        assert.deepEqual(observed.samples, [[102, 102, 102, 255], [184, 184, 184, 255], [255, 255, 255, 255]]);
      } finally {
        await actor.close();
        if (server) await server.close();
        server = undefined;
      }
    }
  } finally {
    await Promise.allSettled([...context.actors].map(actor => actor.close()));
    if (server) await server.close();
    await rm(temp, { recursive: true, force: true });
  }
});

const MATRIX_CT = "1.2.840.10008.5.1.4.1.1.2";
const MATRIX_DX = "1.2.840.10008.5.1.4.1.1.1.1";
const MATRIX_MF_WORD = "1.2.840.10008.5.1.4.1.1.7.3";

const AC7_AFFINE_TWIN = { raw: [-3, 1, 3, 6], affine: [2, -1], window: [3, 15], gold: [0, 100, 173, 255] };

// Each 4x4 frame repeats one independently chosen row across all four rows.
const REFERENCE_MATRIX = [
  { id: "BR-DS signed16-extrema", raw: [-32768, -32767, -32766, 32767], window: [-32766, 5], gold: [32, 96, 159, 255] },
  { id: "BR-DS signed16-interior", raw: [-32768, -32, 17, 32767], window: [0, 101], gold: [0, 47, 172, 255] },
  { id: "BR-DS signed12", raw: [-2048, -2047, -2046, 2047], bits: 12, window: [-2046, 5], gold: [32, 96, 159, 255] },
  { id: "BR-DS unsigned16", raw: [0, 65532, 65533, 65535], signed: false, window: [65534, 5], gold: [0, 32, 96, 223] },
  { id: "BR-DS DX unsigned12 extrema", raw: [0, 2047, 2048, 4095],
    modality: "DX", sopClass: MATRIX_DX, bits: 12, signed: false,
    window: [2050, 26], gold: [0, 102, 112, 255] },
  { id: "BR-DS DX unsigned12 unused bits", raw: [0, 1, 4094, 4095],
    words: [0xf000, 0xa001, 0x5ffe, 0xffff], modality: "DX", sopClass: MATRIX_DX,
    bits: 12, signed: false, window: [8, 16], gold: [0, 17, 255, 255] },
  { id: "BR-TX mono1-invert", raw: [-6, 1, 3, 8], photometric: "MONOCHROME1", window: [1, 12], gold: [255, 116, 70, 0] },
  { id: "BR-TX tx-positive", ...AC7_AFFINE_TWIN },
  { id: "BR-TX tx-negative", raw: [-3, 1, 3, 6], affine: [-2, 1], window: [0, 16], gold: [255, 119, 51, 0] },
  { id: "BR-TX tx-fractional", raw: [0, 1, 2, 4], affine: [0.5, 0], window: [2, 3], gold: [0, 0, 64, 191] },
  { id: "BR-TX tx-nonbinary", raw: [0, 1, 3, 9], affine: [0.2, -0.1], window: [2, 3], gold: [0, 0, 0, 153] },
  { id: "BR-TX tx-identity", raw: [0, 1, 3, 10], window: [4, 15], gold: [64, 82, 118, 246] },
  { id: "BR-TX tx-default", raw: [0, 1, 3, 10], affine: null, window: [4, 15], gold: [64, 82, 118, 246] },
  { id: "BR-TX tx-valid-implicit", raw: [0, 1, 3, 10], implicit: true, affine: [2, -1], window: [4, 16], gold: [51, 85, 153, 255] },
  { id: "BR-RAW classicmf-top-transform", raw: [0, 1, 3, 10],
    next: [10, 3, 1, 0], modality: "DX", sopClass: MATRIX_MF_WORD, signed: false,
    affine: [2, -1], window: [4, 16], gold: [51, 85, 153, 255] },
  { id: "BR-DS 8bit-refusal", raw: [0, 1, 3, 10], alloc: 8, signed: false, refuse: true },
  { id: "BR-DS non-DX unsigned12 refusal", bits: 12, signed: false, refuse: true },
  { id: "BR-DS DX unsigned14 refusal", modality: "DX", sopClass: MATRIX_DX,
    bits: 14, signed: false, refuse: true },
  { id: "BR-DS DX unsigned12 wrong High Bit refusal", modality: "DX", sopClass: MATRIX_DX,
    bits: 12, highBit: 12, signed: false, refuse: true },
  { id: "BR-TX tx-zero-refusal", affine: [0, 1], refuse: true },
  { id: "BR-TX tx-partial-refusal", affine: [2, null], refuse: true },
  { id: "BR-TX tx-nonfinite-refusal", affine: ["1e999", 0], refuse: true },
  { id: "BR-TX tx-lexical-refusal", affine: ["1X", 0], refuse: true },
  { id: "BR-TX tx-vm-refusal", affine: ["1\\2", 0], refuse: true },
  { id: "BR-RAW raw-modality-lut", sequence: 0x3000, affine: null, refuse: true },
  { id: "BR-RAW raw-voi-lut", sequence: 0x3010, refuse: true },
  { id: "BR-RAW both-lut-rescale-before-affine", sequence: 0x3000, affine: [3, 2], refuse: true },
  { id: "BR-RAW raw-present-empty Modality LUT", ...AC7_AFFINE_TWIN, emptySequence: 0x3000, refuse: true },
  { id: "BR-RAW raw-present-empty VOI LUT", ...AC7_AFFINE_TWIN, emptySequence: 0x3010, refuse: true },
  { id: "BR-RAW fg-shared-refusal", group: 0x9229, refuse: true },
  { id: "BR-RAW fg-perframe-refusal", group: 0x9230, refuse: true },
  { id: "BR-REF pt-refusal", modality: "PT", sopClass: "1.2.840.10008.5.1.4.1.1.128", refuse: true },
  { id: "BR-REF dose-refusal", modality: "RTDOSE", sopClass: "1.2.840.10008.5.1.4.1.1.481.2", signed: false, refuse: true },
  { id: "BR-REF windowless-refusal", window: null, refuse: true },
  { id: "BR-REF linear-exact-refusal", voi: "LINEAR_EXACT", refuse: true },
  { id: "BR-REF sigmoid-refusal", voi: "SIGMOID", refuse: true },
];

function referenceMatrixPart10(row, ordinal) {
  const {
    raw = [0, 1, 3, 10], affine = [1, 0], window = [4, 15], next,
    alloc = 16, bits = alloc, signed = true, modality = "CT",
    sopClass = MATRIX_CT, photometric = "MONOCHROME2", voi = "LINEAR",
  } = row;
  const u16 = (...values) => {
    const bytes = Buffer.alloc(2 * values.length);
    values.forEach((value, index) => bytes.writeUInt16LE(value, 2 * index));
    return bytes;
  };
  const pad = (value, fill = 32) => {
    const bytes = Buffer.from(String(value), "ascii");
    return bytes.length % 2 ? Buffer.concat([bytes, Buffer.from([fill])]) : bytes;
  };
  const uint = (group, tag, value) => shortEl(group, tag, "US", u16(value));
  const txt = (group, tag, vr, value) => shortEl(group, tag, vr, pad(value, vr === "UI" ? 0 : 32));
  const item = (...elements) => {
    const payload = Buffer.concat(elements);
    const head = Buffer.alloc(8);
    head.writeUInt16LE(0xfffe, 0);
    head.writeUInt16LE(0xe000, 2);
    head.writeUInt32LE(payload.length, 4);
    return Buffer.concat([head, payload]);
  };
  const slope = affine?.[0];
  const intercept = affine?.[1];
  const transforms = [
    ...(intercept != null ? [txt(0x0028, 0x1052, "DS", intercept)] : []),
    ...(slope != null ? [txt(0x0028, 0x1053, "DS", slope)] : []),
  ];
  const fileSop = row.group ? "1.2.840.10008.5.1.4.1.1.2.1" : sopClass;
  const sopUid = `2.25.27399${ordinal + 100}`;
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    txt(2, 2, "UI", fileSop),
    txt(2, 3, "UI", sopUid),
    txt(2, 0x0010, "UI", row.implicit ? "1.2.840.10008.1.2" : "1.2.840.10008.1.2.1"),
    txt(2, 0x0012, "UI", "2.25.216"),
  ]);
  const metaSize = Buffer.alloc(4);
  metaSize.writeUInt32LE(meta.length);
  const encoded = [row.words ?? raw.map(value => value & ((1 << bits) - 1))];
  if (next) encoded.push(next.map(value => value & ((1 << bits) - 1)));
  const pixels = Buffer.alloc(encoded.length * 16 * (alloc / 8));
  let at = 0;
  for (const values of encoded) {
    for (let y = 0; y < 4; y += 1) {
      for (const value of values) {
        if (alloc === 8) pixels.writeUInt8(value, at);
        else pixels.writeUInt16LE(value, at);
        at += alloc / 8;
      }
    }
  }
  const elements = [
    txt(8, 0x0016, "UI", fileSop),
    txt(8, 0x0018, "UI", sopUid),
    txt(8, 0x0060, "CS", modality),
    txt(0x0010, 0x0010, "PN", "SYNTHETIC"),
    ...(next ? [txt(0x0018, 0x1063, "DS", 1)] : []),
    txt(0x0020, 0x000e, "UI", `2.25.27398${ordinal + 100}`),
    txt(0x0020, 0x0011, "IS", 1),
    txt(0x0020, 0x0013, "IS", 1),
    uint(0x0028, 2, 1),
    txt(0x0028, 4, "CS", photometric),
    ...(next || row.group ? [txt(0x0028, 8, "IS", encoded.length)] : []),
    ...(next ? [shortEl(0x0028, 9, "AT", u16(0x0018, 0x1063))] : []),
    uint(0x0028, 0x0010, 4),
    uint(0x0028, 0x0011, 4),
    uint(0x0028, 0x0100, alloc),
    uint(0x0028, 0x0101, bits),
    uint(0x0028, 0x0102, row.highBit ?? bits - 1),
    uint(0x0028, 0x0103, signed ? 1 : 0),
    ...(window ? [txt(0x0028, 0x1050, "DS", window[0]), txt(0x0028, 0x1051, "DS", window[1])] : []),
    ...transforms,
    ...(window ? [txt(0x0028, 0x1056, "CS", voi)] : []),
    ...(row.sequence ? [longEl(0x0028, row.sequence, "SQ", item(
      shortEl(0x0028, 0x3002, "US", u16(4, 0, 16)),
      ...(row.sequence === 0x3000 ? [txt(0x0028, 0x3004, "LO", "US")] : []),
      longEl(0x0028, 0x3006, "OW", u16(16, 32, 48, 64)),
    ))] : []),
    ...(row.emptySequence ? [longEl(0x0028, row.emptySequence, "SQ", Buffer.alloc(0))] : []),
    ...(modality === "RTDOSE" ? [
      txt(0x3004, 2, "CS", "GY"), txt(0x3004, 4, "CS", "PHYSICAL"),
      txt(0x3004, 0x000a, "CS", "PLAN"), txt(0x3004, 0x000e, "DS", 1),
    ] : []),
    ...(row.group ? [longEl(0x5200, row.group, "SQ", item(
      longEl(0x0028, 0x9145, "SQ", item(
        txt(0x0028, 0x1052, "DS", 0), txt(0x0028, 0x1053, "DS", 2),
        txt(0x0028, 0x1054, "LO", "HU"),
      )),
    ))] : []),
    longEl(0x7fe0, 0x0010, alloc === 8 ? "OB" : "OW", pixels),
  ];
  // The implicit row has no sequences. Convert only its ordinary dataset
  // headers, keeping the explicit File Meta Information unchanged.
  const dataset = row.implicit ? elements.map((element) => {
    const payload = element.subarray(element.toString("ascii", 4, 6) === "OW" ? 12 : 8);
    const head = Buffer.alloc(8);
    element.copy(head, 0, 0, 4);
    head.writeUInt32LE(payload.length, 4);
    return Buffer.concat([head, payload]);
  }) : elements;
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", metaSize), meta, ...dataset,
  ]);
}

function referenceMatrixGold(row, raw = row.raw) {
  const [slope, intercept] = row.affine ?? [1, 0];
  const [center, width] = row.window;
  // Independent PS3.3 C.11.2.1.2 LINEAR, written as normalized distance
  // from the lower endpoint. The selected rows stay away from half-byte ties.
  const lower = center - 0.5 - (width - 1) / 2;
  return raw.map(value => {
    const intensity = Math.round(Math.max(0, Math.min(1, (value * slope + intercept - lower) / (width - 1))) * 255);
    return row.photometric === "MONOCHROME1" ? 255 - intensity : intensity;
  });
}

test("F273 domain matrix encodes the declared stored samples, VR and transforms", () => {
  const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
  const parser = require("dicom-parser");
  for (const [index, row] of REFERENCE_MATRIX.entries()) {
    const data = parser.parseDicom(referenceMatrixPart10(row, index));
    assert.equal(data.string("x00020010"), row.implicit ? "1.2.840.10008.1.2" : "1.2.840.10008.1.2.1", row.id);
    assert.equal(data.uint16("x00280100"), row.alloc ?? 16, row.id);
    assert.equal(data.uint16("x00280101"), row.bits ?? row.alloc ?? 16, row.id);
    assert.equal(data.uint16("x00280102"), row.highBit ?? (row.bits ?? row.alloc ?? 16) - 1, row.id);
    assert.equal(data.uint16("x00280103"), row.signed === false ? 0 : 1, row.id);
    assert.equal(data.string("x00080060"), row.modality ?? "CT", row.id);
    assert.equal(data.string("x00280004"), row.photometric ?? "MONOCHROME2", row.id);
    const [slope, intercept] = row.affine === null ? [] : row.affine ?? [1, 0];
    assert.equal(data.string("x00281053"), slope != null ? String(slope) : undefined, row.id);
    assert.equal(data.string("x00281052"), intercept != null ? String(intercept) : undefined, row.id);
    if (row.sequence) assert.equal(data.elements[`x0028${row.sequence.toString(16)}`].items.length, 1, row.id);
    if (row.emptySequence) {
      const sequence = data.elements[`x0028${row.emptySequence.toString(16)}`];
      assert.equal(sequence.vr, "SQ", row.id);
      assert.equal(sequence.length, 0, row.id);
      assert.deepEqual(sequence.items, [], row.id);
    }
    if (row.group) assert.equal(data.elements[`x5200${row.group.toString(16)}`].items.length, 1, row.id);
    const dataStart = data.elements.x7fe00010.dataOffset;
    const bytes = Buffer.from(data.byteArray.buffer, data.byteArray.byteOffset, data.byteArray.byteLength);
    for (const [frame, samples] of [row.raw ?? [0, 1, 3, 10], ...(row.next ? [row.next] : [])].entries()) {
      for (const [column, sample] of samples.entries()) {
        const bits = row.bits ?? row.alloc ?? 16;
        const i = frame * 16 + column;
        const stored = row.alloc === 8 ? bytes.readUInt8(dataStart + i) : bytes.readUInt16LE(dataStart + 2 * i);
        assert.equal(stored, row.words?.[column] ?? (sample & ((1 << bits) - 1)), row.id);
        assert.equal(stored & ((1 << bits) - 1), sample & ((1 << bits) - 1), row.id);
      }
    }
    if (!row.refuse) assert.deepEqual(referenceMatrixGold(row), row.gold, row.id);
    if (row.words) assert.notDeepEqual(referenceMatrixGold(row, row.words), row.gold, row.id);
    if (row.id === "BR-TX tx-fractional") {
      const [slope, intercept] = row.affine;
      assert.notDeepEqual(referenceMatrixGold({ ...row, affine: null }), row.gold);
      assert.notDeepEqual(referenceMatrixGold({
        ...row, affine: [slope * slope, intercept * slope + intercept],
      }), row.gold);
    }
  }
});

test("F273 strict affine fixtures avoid the pinned byte lookup rounding boundary", () => {
  // vtk.js 36.4.1 AbstractImageMapper and OpenGL ImageMapper use 1024
  // entries, endpoint sampling into Float32, then an 8-bit clamped table.
  const entries = 1024;
  const texel = index => Math.max(0, Math.min(entries - 1, index));
  const lookupByte = index => new Uint8ClampedArray([
    255 * Math.fround(texel(index) / (entries - 1)),
  ])[0];
  const oldNormalized = 2.5 / 14;
  assert.equal(Math.round(255 * oldNormalized), 46);
  assert.equal(lookupByte(Math.floor(entries * oldNormalized)), 45);

  for (const id of ["BR-TX tx-negative", "BR-TX tx-valid-implicit", "BR-RAW classicmf-top-transform"]) {
    const row = REFERENCE_MATRIX.find(candidate => candidate.id === id);
    const [center, width] = row.window;
    const [slope, intercept] = row.affine;
    const span = width - 1;
    const lower = center - 0.5 - span / 2;
    for (const raw of [row.raw, ...(row.next ? [row.next] : [])]) {
      const expected = referenceMatrixGold(row, raw);
      for (const [column, value] of raw.entries()) {
        const nearest = texel(Math.floor(entries * ((value * slope + intercept - lower) / span)));
        // The expected quantized byte is identical on either neighboring
        // texel, so it is stable across exact texel selection or filtering.
        for (const offset of [-1, 0, 1]) {
          assert.equal(lookupByte(nearest + offset), expected[column], id);
        }
      }
    }
  }
});

test("F273 reference domain matrix uses the actual displayed bitmap", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
  timeout: 150000,
}, async (t) => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-f273-domain-"));
  const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
  const context = { actors: new Set(), headed: false, chromium: require("playwright").chromium,
    scalarReferenceVariant: "reference" };
  let server;
  try {
    const dist = await buildPage({ dist: join(temp, "page"), variant: "reference" });
    server = await serveDirectory(dist);
    context.origin = server.origin;
    const actor = await launchSide("cornerstone", context);
    for (const [index, row] of REFERENCE_MATRIX.entries()) {
      await t.test(row.id, async () => {
        const directory = join(temp, String(index));
        await mkdir(directory);
        await writeFile(join(directory, "synthetic.dcm"), referenceMatrixPart10(row, index));
        if (row.refuse) {
          await actor.newPage();
          await assert.rejects(openFolder(actor, directory), error =>
            error.message === "the selected scalar reference route did not establish the required displayed image" &&
            error.cause?.exitCode === 2);
          const refused = await actor.page.evaluate(() => ({
            text: document.getElementById("status").textContent,
            index: window.__bench.snapshot().index,
            current: window.__bench.scalarReferenceState().current,
          }));
          assert.deepEqual(refused, { text: "The selected series could not be displayed.", index: -1, current: null });
          return;
        }
        await openFolder(actor, directory);
        const check = async (index, expected) => {
          const actual = await actor.page.evaluate(async ({ center, width }) => ({
            capture: await window.__bench.capture({ center, width, function: "LINEAR" }),
            snapshot: window.__bench.snapshot(),
            current: window.__bench.scalarReferenceState().current,
          }), { center: row.window[0], width: row.window[1] });
          assert.equal(actual.snapshot.index, index);
          assert.equal(actual.snapshot.blank, false);
          assert.equal(actual.current.dtype, "Float32Array");
          assert.equal(actual.current.applied_count, 1);
          assert.equal(actual.current.success, true);
          assert.equal(actual.capture.width, 4);
          assert.equal(actual.capture.height, 4);
          const rgba = Buffer.from(expected.flatMap(byte => [byte, byte, byte, 255]));
          assert.deepEqual(Buffer.from(actual.capture.rgba_base64, "base64"),
            Buffer.concat([rgba, rgba, rgba, rgba]));
          return actual.snapshot.generation;
        };
        const generation = await check(0, row.gold);
        if (row.next) {
          await actor.page.evaluate(() => {
            document.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
          });
          await actor.page.waitForFunction(() => window.__bench.snapshot().index === 1, null, { timeout: 10000 });
          assert.equal(await check(1, referenceMatrixGold(row, row.next)), generation);
        }
      });
    }
  } finally {
    await Promise.allSettled([...context.actors].map(actor => actor.close()));
    if (server) await server.close();
    await rm(temp, { recursive: true, force: true });
  }
});

function installFixtureCoreCacheWitness({ cache, core, dicomImageLoader, state, reference }) {
  const { imageLoader, eventTarget, Enums } = core;
  const wadouri = dicomImageLoader.wadouri;
  const delegate = wadouri.loadImageFromNaturalizedMetadata;
  let mode = "ordinary";
  let requests = 0;
  let freshDecodes = 0;
  let held;
  let gated;
  let failed;
  let originalWidth;
  let failedRaw;

  // Observe the public delegate without replacing any codec, Core cache, or
  // renderer. The two special outcomes belong only to this synthetic page.
  wadouri.loadImageFromNaturalizedMetadata = (imageId, options) => {
    requests += 1;
    const step = mode;
    if (step === "replay") return { promise: Promise.resolve(failed) };
    const load = delegate(imageId, options);
    return {
      ...load,
      promise: load.promise.then(async (image) => {
        freshDecodes += 1;
        if (step === "hold") {
          held.resolve(image);
          await gated.promise;
        } else if (step === "disagree") {
          failed = image;
          failedRaw = Array.from(image.getPixelData().slice(0, 4));
          originalWidth = image.windowWidth;
          image.windowWidth = originalWidth + 1;
        }
        return image;
      }),
    };
  };
  const deferred = () => {
    let resolve;
    const promise = new Promise(done => { resolve = done; });
    return { promise, resolve };
  };
  const rejection = async (imageId) => {
    try {
      await imageLoader.loadImage(imageId, { ignoreCache: true });
      return null;
    } catch (error) {
      return error.message;
    }
  };

  window.__f273FixtureCoreCache = async (otherBytes) => {
    const facts = image => reference().getSuccessfulFacts(image);
    const viewport = state.viewport;
    const original = viewport.getCornerstoneImage();
    const firstId = original.imageId;
    const otherId = wadouri.fileManager.add(new globalThis.File([new Uint8Array(otherBytes)], "other.dcm"));
    const uri = wadouri.parseImageId(otherId).url;
    await wadouri.dataSetCacheManager.load(uri, wadouri.loadFileRequest, otherId);
    const originalLimit = cache.getMaxCacheSize();
    const removed = new Set();
    const onRemove = event => removed.add(event.detail.imageId);
    eventTarget.addEventListener(Enums.Events.IMAGE_CACHE_IMAGE_REMOVED, onRemove);
    const before = { requests, freshDecodes };
    const witness = {
      originalLoaded: cache.isLoaded(firstId) && cache.getImage(firstId) === original,
      originalFacts: facts(original)?.applied_count,
    };
    try {
      cache.setMaxCacheSize(original.sizeInBytes);
      held = deferred();
      gated = deferred();
      mode = "hold";
      const firstLoad = imageLoader.loadAndCacheImage(otherId);
      const duplicateLoad = imageLoader.loadAndCacheImage(otherId);
      const raw = await Promise.race([held.promise, firstLoad]);
      witness.inflight = {
        samePromise: firstLoad === duplicateLoad && cache.getImageLoadObject(otherId)?.promise === firstLoad,
        beforeCommit: !cache.isLoaded(otherId) && facts(raw) === undefined,
        requests: requests - before.requests,
        freshDecodes: freshDecodes - before.freshDecodes,
        originalHeld: viewport.getCornerstoneImage() === original,
      };
      gated.resolve();
      const [other, duplicate] = await Promise.all([firstLoad, duplicateLoad]);
      mode = "ordinary";
      const hit = imageLoader.loadAndCacheImage(otherId);
      witness.hit = {
        sameObject: await hit === other && duplicate === other && cache.getImage(otherId) === other,
        samePromise: hit === firstLoad,
        requests: requests - before.requests,
        facts: facts(other)?.applied_count,
        scaled: Array.from(other.getPixelData().slice(0, 4)),
      };
      witness.eviction = {
        originalRemoved: removed.has(firstId) && cache.getImageLoadObject(firstId) === undefined,
        chargedBytes: cache.getCacheSize(),
        shownUnchanged: viewport.getCornerstoneImage() === original,
      };

      const reloaded = await imageLoader.loadAndCacheImage(firstId);
      witness.reload = {
        sameId: reloaded.imageId === firstId,
        newObject: reloaded !== original && cache.getImage(firstId) === reloaded,
        distinctFromRendered: viewport.getCornerstoneImage() === original,
        requests: requests - before.requests,
        freshDecodes: freshDecodes - before.freshDecodes,
        facts: facts(reloaded)?.applied_count,
      };

      mode = "disagree";
      const firstFailure = await rejection(otherId);
      failed.windowWidth = originalWidth;
      mode = "replay";
      const secondFailure = await rejection(otherId);
      witness.failedClaim = {
        firstFailure, secondFailure,
        repaired: failed.windowWidth === originalWidth,
        sameRaw: Array.from(failed.getPixelData().slice(0, 4)).every((value, index) => value === failedRaw[index]),
        noFacts: facts(failed) === undefined,
        stillUncached: cache.getImageLoadObject(otherId) === undefined,
        requests: requests - before.requests,
        freshDecodes: freshDecodes - before.freshDecodes,
      };

      mode = "ordinary";
      const recovered = await imageLoader.loadAndCacheImage(otherId);
      witness.freshRetry = {
        sameId: recovered.imageId === otherId,
        newObject: recovered !== failed && recovered !== other,
        loaded: cache.isLoaded(otherId) && cache.getImage(otherId) === recovered,
        facts: facts(recovered)?.applied_count,
        scaled: Array.from(recovered.getPixelData().slice(0, 4)),
        failedStillUncertified: facts(failed) === undefined,
        originalStillShown: viewport.getCornerstoneImage() === original,
        requests: requests - before.requests,
        freshDecodes: freshDecodes - before.freshDecodes,
      };
      return witness;
    } finally {
      mode = "ordinary";
      gated?.resolve();
      cache.setMaxCacheSize(originalLimit);
      eventTarget.removeEventListener(Enums.Events.IMAGE_CACHE_IMAGE_REMOVED, onRemove);
    }
  };
}

async function buildFixtureCoreCachePage(root, compareBuilds = false) {
  const oracle = new URL("../../oracle/", import.meta.url);
  const local = join(root, "oracle");
  await mkdir(local);
  await cp(new URL("build-page.mjs", oracle), join(local, "build-page.mjs"));
  await cp(new URL("src", oracle), join(local, "src"), { recursive: true });
  await cp(new URL("page", oracle), join(local, "page"), {
    recursive: true, filter: source => basename(source) !== "dist",
  });
  await symlink(await realpath(new URL("node_modules", oracle)), join(local, "node_modules"));
  const { buildPage: buildFixture } = await import(pathToFileURL(join(local, "build-page.mjs")).href);
  // Build both from this exact source directory so esbuild's source comments
  // cannot make a same-source bundle appear to have changed.
  const ordinary = compareBuilds
    ? await buildFixture({ dist: join(root, "ordinary"), variant: "reference" })
    : null;
  const bench = join(local, "page", "bench.mjs");
  const source = await readFile(bench, "utf8");
  await writeFile(bench, source + `\n(${installFixtureCoreCacheWitness.toString()})({
    cache, core, dicomImageLoader, state, reference: () => referenceRuntime,
  });\n`);
  const instrumented = await buildFixture({ dist: join(root, "instrumented"), variant: "reference" });
  return { ordinary, instrumented };
}

test("F273 Core cache fixture instruments only its isolated bench entry", async () => {
  const root = await mkdtemp(join(tmpdir(), "comparison-f273-cache-build-"));
  try {
    const { ordinary, instrumented } = await buildFixtureCoreCachePage(root, true);
    const manifest = async dir => JSON.parse(await readFile(join(dir, "variant-manifest.json"), "utf8"));
    const initial = await manifest(ordinary);
    const probed = await manifest(instrumented);
    assert.equal(probed.variant, "reference");
    assert.equal(probed.route_version, initial.route_version);
    assert.deepEqual(probed.assets.map(asset => asset.name), VARIANT_ASSET_NAMES);
    assert.deepEqual(probed.assets.filter((asset, i) => asset.sha256 !== initial.assets[i].sha256).map(asset => asset.name), ["bench.js"]);
    assert.match(await readFile(join(instrumented, "bench.js"), "utf8"), /window\.__f273FixtureCoreCache =/);
    assert.doesNotMatch(await readFile(join(ordinary, "bench.js"), "utf8"), /__f273FixtureCoreCache/);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("F273 Core owns cache reuse and a failed reference claim needs a fresh object", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
  timeout: 60000,
}, async () => {
  const tmp = await mkdtemp(join(tmpdir(), "comparison-f273-cache-"));
  const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
  const context = { actors: new Set(), headed: false, chromium: require("playwright").chromium };
  let server;
  try {
    const input = join(tmp, "input");
    await mkdir(input);
    const first = { raw: [0, 1, 2, 4], affine: [0.5, 0], window: [2, 3] };
    const extra = { raw: [0, 1, 3, 10], affine: [2, -1], window: [4, 16] };
    await writeFile(join(input, "first.dcm"), referenceMatrixPart10(first, 200));
    const { instrumented } = await buildFixtureCoreCachePage(tmp);
    server = await serveDirectory(instrumented);
    context.origin = server.origin;
    const actor = await launchSide("cornerstone", context);
    await openFolder(actor, input);
    const capture = () => actor.page.evaluate(async () => ({
      capture: await window.__bench.capture({ center: 2, width: 3, function: "LINEAR" }),
      frame: window.__bench.snapshot(),
      route: window.__bench.scalarReferenceState(),
      refused: document.getElementById("status").hasAttribute("data-reference-refused"),
    }));
    const before = await capture();
    const rgba = Buffer.from([0, 0, 64, 191].flatMap(byte => [byte, byte, byte, 255]));
    assert.deepEqual(Buffer.from(before.capture.rgba_base64, "base64"), Buffer.concat([rgba, rgba, rgba, rgba]));
    assert.equal(before.frame.index, 0);
    assert.equal(before.refused, false);
    const result = await actor.page.evaluate(bytes => window.__f273FixtureCoreCache(bytes),
      Array.from(referenceMatrixPart10(extra, 201)));
    assert.deepEqual(result, {
      originalLoaded: true, originalFacts: 1,
      inflight: { samePromise: true, beforeCommit: true, requests: 1, freshDecodes: 1, originalHeld: true },
      hit: { sameObject: true, samePromise: true, requests: 1, facts: 1, scaled: [-1, 1, 5, 19] },
      eviction: { originalRemoved: true, chargedBytes: 4 * 4 * 4, shownUnchanged: true },
      reload: { sameId: true, newObject: true, distinctFromRendered: true, requests: 2, freshDecodes: 2, facts: 1 },
      failedClaim: { firstFailure: "Reference image refused", secondFailure: "Reference image refused",
        repaired: true, sameRaw: true, noFacts: true, stillUncached: true, requests: 4, freshDecodes: 3 },
      freshRetry: { sameId: true, newObject: true, loaded: true, facts: 1, scaled: [-1, 1, 5, 19],
        failedStillUncertified: true, originalStillShown: true, requests: 5, freshDecodes: 4 },
    });
    const after = await capture();
    assert.equal(after.frame.index, before.frame.index);
    assert.equal(after.frame.generation, before.frame.generation);
    assert.deepEqual(after.route, before.route);
    assert.deepEqual(after.capture, before.capture);
    assert.equal(after.refused, false);
  } finally {
    await Promise.allSettled([...context.actors].map(actor => actor.close()));
    if (server) await server.close();
    await rm(tmp, { recursive: true, force: true });
  }
});

test("F273 stock facts use the actual subview and refuse inconsistent voxel shape", async () => {
  const source = await readFile(new URL("../../oracle/page/bench.mjs", import.meta.url), "utf8");
  const functionSource = source.slice(source.indexOf("function stockImageFacts("),
    source.indexOf("function scalarReferenceState("));
  const observe = runInNewContext(`${functionSource}\nstockImageFacts`, {});
  const view = new Uint8Array(new ArrayBuffer(64), 7, 12);
  const image = {
    rows: 2, columns: 2, numberOfComponents: 3,
    getPixelData: () => view,
    voxelManager: { numberOfComponents: 3, getScalarData: () => view },
  };
  const facts = observe(image);
  assert.equal(facts.dtype, "Uint8Array");
  assert.equal(facts.components, 3);
  assert.equal(facts.byte_size, 12);
  assert.equal(facts.success, false);
  assert.equal(view.buffer.byteLength, 64);
  assert.equal(observe({ ...image, rows: 0 }), null);
  assert.equal(observe({ ...image, getPixelData: () => new Uint8Array(13) }), null);
  assert.equal(observe({ ...image, getPixelData: () => new DataView(view.buffer, 7, 12) }), null);
  for (const voxelManager of [
    undefined,
    { numberOfComponents: 4, getScalarData: () => view },
    { numberOfComponents: 3, getScalarData: () => new Uint8Array(11) },
  ]) {
    assert.equal(observe({ ...image, voxelManager }), null);
  }

  for (const view of [new Int16Array(4), new Float64Array(4), new Uint8ClampedArray(16)]) {
    const components = view.length / 4;
    const facts = observe({
      ...image, numberOfComponents: components, getPixelData: () => view,
      voxelManager: { numberOfComponents: components, getScalarData: () => view },
    });
    assert.equal(facts.dtype, view.constructor.name);
    assert.equal(facts.byte_size, view.byteLength);
    assert.equal(facts.components, components);
  }
});

test("stock scalar comparison preserves RGB-first mixed pseudo-full", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
}, async () => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-f273-mixed-stock-"));
  const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
  const context = { actors: new Set(), headed: false, chromium: require("playwright").chromium };
  let server;
  try {
    const input = join(temp, "mixed");
    const prepared = join(temp, "prepared");
    await mkdir(input);
    await mkdir(prepared);
    const edge = 2;
    const fixtures = await writeColourFrameFixtures(join(temp, "colour"), edge);
    await cp(fixtures.rgb8.path, join(input, "first.dcm"));
    const monoPixels = Buffer.alloc(512 * 512 * 2);
    for (let at = 0; at < 512 * 512; at += 1) monoPixels.writeUInt16LE(at % 512, at * 2);
    await writeFile(join(input, "calibration.dcm"), mono16Part10({
      rows: 512, columns: 512, pixels: monoPixels, instanceNumber: "1",
      sopClass: "1.2.840.10008.5.1.4.1.1.2",
      sopUid: "2.25.273121", seriesUid: "2.25.273120", modality: "CT",
    }));
    const inputs = await prepareInputs(input, prepared, require("dicom-parser"), false);
    assert.equal(inputs.selections["pseudo-full"].count, 2);
    assert.equal(inputs.selections["pseudo-ct"].count, 1);

    const stockDist = await buildPage({ dist: join(temp, "stock") });
    server = await serveDirectory(stockDist);
    context.origin = server.origin;
    context.scalarReferenceVariant = "stock";
    const stock = await launchSide("cornerstone", context);
    await openFolder(stock, inputs.directories["pseudo-full"]);
    assert.deepEqual(Object.keys(await stock.page.evaluate(() => window.__bench.metadata())),
      ["core_version", "renderer", "cache_bytes", "workers", "hardware_concurrency"]);
    const snapshot = () => stock.page.evaluate(() => window.__bench.snapshot());
    const observe = () => stock.page.evaluate(() => window.__bench.scalarReferenceState());
    const identityWindow = { center: 128, width: 256, function: "LINEAR" };
    const captureIdentity = () => stock.page.evaluate(request => window.__bench.capture(request), identityWindow);
    const state = await observe();
    assert.equal(state.phase, "committed");
    assert.deepEqual(state.installed_route, { route_version: "stock-5.8.2", installed: false,
      requested_target: null, requested_pre_scale: null });
    assert.equal(state.current.components, 3);
    assert.equal(state.current.rows, edge);
    assert.equal(state.current.columns, edge);
    assert.ok(["Uint8Array", "Uint8ClampedArray"].includes(state.current.dtype));
    assert.equal(state.current.byte_size, edge * edge * 3);
    assert.equal(state.current.success, false);
    const rgb = await captureIdentity();
    assert.equal(rgb.name, "first.dcm");
    assert.equal(rgb.width, edge);
    assert.equal(rgb.height, edge);
    const gold = [];
    for (let y = 0; y < edge; y += 1) {
      for (let x = 0; x < edge; x += 1) gold.push(...rgbStored(x, y), 255);
    }
    assert.deepEqual(Buffer.from(rgb.rgba_base64, "base64"), Buffer.from(gold));

    const beforeWindow = await snapshot();
    await windowStep(stock, 1, 2);
    const afterWindow = await snapshot();
    assert.ok(afterWindow.commitSequence > beforeWindow.commitSequence);
    assert.equal(afterWindow.generation, beforeWindow.generation);
    assert.equal(afterWindow.index, beforeWindow.index);
    assert.equal(afterWindow.blank, false);
    assert.deepEqual(await observe(), state);
    assert.deepEqual(await captureIdentity(), rgb);
    await stock.close();
    await server.close();

    const referenceDist = await buildPage({ dist: join(temp, "reference"), variant: "reference" });
    server = await serveDirectory(referenceDist);
    context.origin = server.origin;
    context.scalarReferenceVariant = "reference";
    const reference = await launchSide("cornerstone", context);
    await assert.rejects(openFolder(reference, inputs.directories["pseudo-full"]), error =>
      error.message === "the selected scalar reference route did not establish the required displayed image" &&
      error.cause?.exitCode === 2);
    assert.equal(await reference.page.locator("#status").textContent(),
      "The selected series could not be displayed.");
    const refused = await reference.page.evaluate(() => ({
      frame: window.__bench.snapshot(), route: window.__bench.scalarReferenceState(),
    }));
    assert.equal(refused.frame.index, -1);
    assert.equal(refused.route.current, null);
  } finally {
    await Promise.allSettled([...context.actors].map(actor => actor.close()));
    if (server) await server.close();
    await rm(temp, { recursive: true, force: true });
  }
});

test("F273 facts require the image ID at the last presented index", async () => {
  const source = await readFile(new URL("../../oracle/page/bench.mjs", import.meta.url), "utf8");
  const observer = source.slice(source.indexOf("function scalarReferenceState("),
    source.indexOf("window.__bench ="));
  const first = { imageId: "dicomfile:4" };
  const second = { imageId: "dicomfile:5" };
  const facts = new WeakMap([[first, { components: 1 }], [second, { components: 3 }]]);
  let loaded = first;
  const context = {
    presentedIndex: 0,
    state: { imageIds: [first.imageId, second.imageId],
      viewport: { getCornerstoneImage: () => loaded } },
    referenceRuntime: {
      describeReferenceRuntime: () => ({ route_version: "f273-reference-v1" }),
      getSuccessfulFacts: image => facts.get(image),
    },
    stockImageFacts: image => facts.get(image),
  };
  const observe = runInNewContext(`${observer}\nscalarReferenceState`, context);
  for (const route of [context.referenceRuntime, null]) {
    context.referenceRuntime = route;
    loaded = first;
    context.presentedIndex = 0;
    assert.equal(observe().current, facts.get(first));
    loaded = second;
    assert.equal(observe().phase, "committed");
    assert.equal(observe().current, null, "loaded B is not presented A");
    context.presentedIndex = 1;
    assert.equal(observe().current, facts.get(second));
    context.presentedIndex = -1;
    assert.equal(observe().phase, "ready");
    assert.equal(observe().current, null);
  }
});

test("F273 selected refusal observer ignores unselected and retired image IDs", async () => {
  const source = await readFile(new URL("../../oracle/page/bench.mjs", import.meta.url), "utf8");
  const handler = source.slice(source.indexOf("function showDisplayRefusal("),
    source.indexOf("// The harness drives scroll"));
  const attributes = new Map();
  const statusElement = {
    textContent: "1 series.",
    setAttribute: (name, value) => attributes.set(name, value),
  };
  const state = { imageIds: ["dicomfile:7", "dicomfile:8", "dicomfile:9"] };
  const context = { state, index: 1, statusElement, referenceRuntime: {},
    DISPLAY_REFUSAL: "The selected series could not be displayed." };
  const observe = runInNewContext(`${handler}\nonSelectedReferenceLoadError`, context);
  observe({ detail: { imageId: "dicomfile:9", imageIdIndex: 2 } });
  observe({ detail: { imageId: "dicomfile:8", imageIdIndex: 0 } });
  observe({ detail: { imageIdIndex: 1 } });
  assert.equal(statusElement.textContent, "1 series.");
  assert.equal(attributes.has("data-reference-refused"), false);
  observe({ detail: { imageId: "dicomfile:8", imageIdIndex: 1 } });
  assert.equal(statusElement.textContent, context.DISPLAY_REFUSAL);
  assert.equal(attributes.get("data-reference-refused"), "");

  // An ordinary fresh open keeps file-manager IDs unique and resets the
  // status sentence. A late prior-generation viewport error must stay inert.
  state.imageIds = ["dicomfile:10", "dicomfile:11"];
  statusElement.textContent = "1 series.";
  observe({ detail: { imageId: "dicomfile:8", imageIdIndex: 1 } });
  observe({ detail: [{ imageId: "dicomfile:11", imageIdIndex: 1 }] });
  assert.equal(statusElement.textContent, "1 series.");
  assert.equal(attributes.get("data-reference-refused"), "");
  observe({ detail: { imageId: "dicomfile:11", imageIdIndex: 1 } });
  assert.equal(statusElement.textContent, context.DISPLAY_REFUSAL);
});

test("F273 selected reference refusal retains the committed image until ordinary navigation", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
}, async () => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-f273-refusal-"));
  const context = { actors: new Set(), headed: false };
  let server;
  try {
    const input = join(temp, "input");
    const repeat = join(temp, "repeat");
    await mkdir(input);
    for (let i = 0; i < 3; i += 1) {
      const pixels = Buffer.alloc(128 * 128 * 2);
      for (let at = 0; at < 128 * 128; at += 1) {
        pixels.writeUInt16LE((at % 128) + 128 * i, at * 2);
      }
      await writeFile(join(input, `ramp-${i}.dcm`), mono16Part10({
        rows: 128, columns: 128, pixels, instanceNumber: String(i + 1),
        sopClass: "1.2.840.10008.5.1.4.1.1.2",
        sopUid: `2.25.27308${i}`, seriesUid: "2.25.273089", modality: "CT",
        // Ordinary CT can omit VOI; the selected reference route requires it.
        window: i === 1 ? null : undefined,
      }));
    }
    await cp(input, repeat, { recursive: true });
    const require = createRequire(new URL("../../oracle/package.json", import.meta.url));
    const dist = await buildPage({ dist: join(temp, "page"), variant: "reference" });
    server = await serveDirectory(dist);
    context.origin = server.origin;
    context.chromium = require("playwright").chromium;
    const actor = await launchSide("cornerstone", context);
    await openFolder(actor, input);
    const advance = () => actor.page.evaluate(() => {
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    });
    const witness = () => actor.page.evaluate(() => {
      const canvas = document.querySelector("#view canvas");
      const pixels = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data;
      return {
        frame: window.__bench.snapshot(),
        current: window.__bench.scalarReferenceState().current,
        samples: [0.25, 0.5, 0.75].map(x => pixels[(Math.floor(canvas.height / 2) * canvas.width + Math.floor(canvas.width * x)) * 4]),
        text: document.getElementById("status").textContent,
      };
    });
    const routeFailed = () => actor.page.evaluate(() =>
      document.getElementById("status").hasAttribute("data-reference-refused"));
    const first = await witness();
    assert.equal(await routeFailed(), false);
    assert.equal(first.frame.index, 0);
    assert.equal(first.current.success, true);
    assert.ok(new Set(first.samples).size > 1);
    assert.equal(first.text, "1 series.");
    const refused = "The selected series could not be displayed.";
    await advance();
    await actor.page.waitForFunction(text => document.getElementById("status").textContent === text, refused);
    assert.deepEqual(await witness(), { ...first, text: refused });
    assert.equal(await routeFailed(), true);

    await advance();
    await actor.page.waitForFunction(() => window.__bench.snapshot().index === 2);
    const last = await witness();
    assert.equal(last.current.success, true);
    assert.notDeepEqual(last.samples, first.samples);
    assert.equal(last.text, refused);

    await openFolder(actor, repeat);
    const reopened = await witness();
    assert.equal(reopened.frame.index, 0);
    assert.ok(reopened.frame.generation > last.frame.generation);
    assert.deepEqual(reopened.samples, first.samples);
    assert.equal(reopened.text, "1 series.");
    assert.equal(await routeFailed(), true);

    await actor.newPage();
    assert.equal(await routeFailed(), false);
    assert.equal((await actor.page.evaluate(() => window.__bench.scalarReferenceState())).phase, "ready");
  } finally {
    await Promise.allSettled([...context.actors].map(actor => actor.close()));
    if (server) await server.close();
    await rm(temp, { recursive: true, force: true });
  }
});

test("F273 buildPage writes a closed variant manifest after asset hashing", async () => {
  const fsx = createRequire(import.meta.url)("node:fs/promises");
  const root = await mkdtemp(join(tmpdir(), "f273-manifest-"));
  try {
    const dists = { stock: join(root, "stock"), reference: join(root, "reference") };
    const manifests = {};
    for (const [variant, dist] of Object.entries(dists)) {
      await buildPage({ dist, variant });
      const manifest = JSON.parse(await readFile(join(dist, "variant-manifest.json"), "utf8"));
      manifests[variant] = manifest;
      assert.deepEqual(Object.keys(manifest), ["variant", "route_version", "assets"]);
      assert.equal(manifest.variant, variant);
      assert.equal(manifest.route_version, variant === "reference" ? "f273-reference-v1" : "stock-5.8.2");
      const names = (await fsx.readdir(dist, { recursive: true, withFileTypes: true }))
        .filter((entry) => entry.isFile())
        .map((entry) => relative(dist, join(entry.parentPath, entry.name)).split("\\").join("/"))
        .filter((n) => n !== "variant-manifest.json")
        .sort();
      assert.deepEqual(manifest.assets.map((a) => a.name), names);
      for (const entry of manifest.assets) {
        assert.ok(entry.name !== "variant-manifest.json");
        const bytes = await readFile(join(dist, entry.name));
        assert.equal(entry.sha256, createHash("sha256").update(bytes).digest("hex"));
      }
    }
    const stock = manifests.stock;
    const reference = manifests.reference;
    assert.deepEqual(stock.assets.map(({ name }) => name), VARIANT_ASSET_NAMES);
    assert.deepEqual(reference.assets.map(({ name }) => name), VARIANT_ASSET_NAMES);
    let differing = 0;
    for (let i = 0; i < stock.assets.length; i++) {
      const a = stock.assets[i];
      const b = reference.assets[i];
      assert.equal(a.name, b.name);
      if (a.sha256 !== b.sha256) {
        differing += 1;
        assert.equal(a.name, "bench.js");
      }
    }
    assert.equal(differing, 1);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("F273 provenance parts bind the real build and repository", async () => {
  const { collectProvenanceParts } = await import("../src/comparison_run.mjs");
  const dist = await mkdtemp(join(tmpdir(), "f273-provenance-"));
  try {
    await buildPage({ dist, variant: "reference" });
    const sha256Hex = (bytes) => createHash("sha256").update(bytes).digest("hex");
    const { spawnSync } = createRequire(import.meta.url)("node:child_process");
    const git = (args) => spawnSync("git", args, { cwd: repoPath(), encoding: "buffer" });
    const source = {
      head: git(["rev-parse", "HEAD"]).stdout.toString("ascii").trim(),
      index_tree: git(["write-tree"]).stdout.toString("ascii").trim(),
      binary_sha256: "a".repeat(64),
      comparator_sha256: "b".repeat(64),
    };
    const parts = await collectProvenanceParts("reference", source, dist, VARIANT_ASSET_NAMES);
    const manifestBytes = await readFile(join(dist, "variant-manifest.json"));
    const manifest = JSON.parse(manifestBytes.toString("utf8"));
    assert.equal(parts.manifest_sha256, sha256Hex(manifestBytes));
    assert.deepEqual(parts.assets, manifest.assets.map((asset) => ({ name: asset.name, sha256: asset.sha256 })));
    assert.equal(parts.provider_source_sha256, sha256Hex(await readFile(repoPath("tools", "oracle", "page", "reference_loader.mjs"))));
    assert.equal(parts.package_lock_sha256, sha256Hex(await readFile(repoPath("tools", "oracle", "package-lock.json"))));
    assert.equal(parts.working_sha256, sha256Hex(git(["ls-files", "-s", "-z"]).stdout));
    assert.equal(parts.source_head, source.head);
    assert.equal(parts.index_tree, source.index_tree);
    const verify = () => collectProvenanceParts("reference", source, dist, VARIANT_ASSET_NAMES);
    const mismatchedBuild = (error) => {
      assert.equal(error.message, "the comparison variant manifest or deployed assets did not match the requested build");
      assert.equal(error.cause.exitCode, 2);
      return true;
    };
    const ecg = join(dist, "ecg.js");
    const ecgBytes = await readFile(ecg);
    await writeFile(ecg, Buffer.concat([ecgBytes, Buffer.from("\n")]));
    await assert.rejects(verify, mismatchedBuild);
    await writeFile(ecg, ecgBytes);
    assert.deepEqual(await verify(), parts);

    await rm(join(dist, "variant-manifest.json"));
    await assert.rejects(verify, mismatchedBuild);
  } finally {
    await rm(dist, { recursive: true, force: true });
  }
});

function installSyntheticContextWitness(module, core, dicomImageLoader) {
  const delegate = dicomImageLoader.wadouri.loadImageFromNaturalizedMetadata;
  const witness = { installs: [], calls: [], uploads: [] };
  const byView = new WeakMap();
  const byId = new Map();
  window.__f273ContextWitness = witness;
  for (const method of ["texImage2D", "texSubImage2D"]) {
    const proto = window.WebGL2RenderingContext.prototype;
    const actual = proto[method];
    proto[method] = function (...args) {
      const samples = args[8];
      const width = args[method === "texImage2D" ? 3 : 4];
      const height = args[method === "texImage2D" ? 4 : 5];
      if (width === 4 && height === 4 && ArrayBuffer.isView(samples)) {
        witness.uploads.push({ method, dtype: samples.constructor.name, count: samples.length,
          type: args[7], samples: [...samples] });
      }
      return actual.apply(this, args);
    };
  }
  dicomImageLoader.wadouri.loadImageFromNaturalizedMetadata = (id, options) => {
    const result = delegate(id, options);
    const record = { target: options.targetBuffer?.type, requestedScale: options.preScale?.enabled, scales: [] };
    const token = {};
    const wrapped = { ...result, fixtureToken: token, promise: result.promise.then(image => {
      const view = image.getPixelData();
      byView.set(view, record);
      record.before = { samples: [...view], dtype: view.constructor.name,
        sameView: view === image.imageFrame.pixelData && view === image.voxelManager.getScalarData(),
        alreadyScaled: Boolean(image.preScale?.scaled || image.imageFrame.preScale?.scaled),
        affine: [image.slope, image.intercept, image.windowCenter, image.windowWidth] };
      return image;
    }) };
    byId.set(id, { record, wrapped });
    witness.calls.push(record);
    return wrapped;
  };
  const imageLoader = { ...core.imageLoader, registerImageLoader(scheme, handler) {
    witness.installs.push(scheme);
    return core.imageLoader.registerImageLoader(scheme, (id, options) => {
      const result = handler(id, options);
      const { record, wrapped } = byId.get(id);
      record.fields = result.fixtureToken === wrapped.fixtureToken && result.cancelFn === wrapped.cancelFn &&
        result.decache === wrapped.decache && result.promise !== wrapped.promise;
      return { ...result, promise: result.promise.then(image => {
        record.after = { samples: [...image.getPixelData()],
          imageFlags: [image.preScale.enabled, image.preScale.scaled],
          frameFlags: [image.imageFrame.preScale.enabled, image.imageFrame.preScale.scaled],
          affine: [image.slope, image.intercept, image.windowCenter, image.windowWidth],
          extrema: [image.minPixelValue, image.maxPixelValue,
            image.imageFrame.smallestPixelValue, image.imageFrame.largestPixelValue],
          facts: module.getSuccessfulFacts(image) };
        return image;
      }) };
    });
  } };
  const utilities = { ...core.utilities, scaleArray(view, parameters) {
    byView.get(view)?.scales.push({ ...parameters });
    return core.utilities.scaleArray(view, parameters);
  } };
  module.installReferenceLoader({ core: { ...core, utilities, imageLoader }, dicomImageLoader });
}

test("F273 synthetic context binds exact delegate, affine and WebGL upload", {
  skip: process.env.OCELLI_COMPARISON_BROWSER !== "1",
}, async () => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-context-browser-"));
  const oracle = new URL("../../oracle/", import.meta.url);
  const local = join(temp, "oracle");
  const context = { actors: new Set(), headed: false, scalarReferenceVariant: "reference",
    chromium: createRequire(new URL("../../oracle/package.json", import.meta.url))("playwright").chromium };
  let server;
  try {
    await mkdir(local);
    for (const component of ["build-page.mjs", "src", "page"]) {
      await cp(new URL(component, oracle), join(local, component), {
        recursive: true, filter: source => basename(source) !== "dist",
      });
    }
    await symlink(await realpath(new URL("node_modules", oracle)), join(local, "node_modules"));
    const entry = join(local, "page", "bench.mjs");
    const source = await readFile(entry, "utf8");
    const install = "referenceModule.installReferenceLoader({ core, dicomImageLoader });";
    assert.equal(source.split(install).length, 2);
    await writeFile(entry, source.replace(install,
      `(${installSyntheticContextWitness.toString()})(referenceModule, core, dicomImageLoader);`));
    const { buildPage: buildWitness } = await import(pathToFileURL(join(local, "build-page.mjs")).href);
    const dist = await buildWitness({ dist: join(temp, "dist"), variant: "reference" });
    server = await serveDirectory(dist);
    context.origin = server.origin;
    const folder = join(temp, "input");
    await mkdir(folder);
    const row = REFERENCE_MATRIX.find(candidate => candidate.id === "BR-TX tx-fractional");
    await writeFile(join(folder, "context.dcm"), referenceMatrixPart10(row, 0));
    const actor = await launchSide("cornerstone", context);
    await openFolder(actor, folder);
    const result = await actor.page.evaluate(async () => {
      const response = await window.__bench.capture({ center: 2, width: 3, function: "LINEAR" });
      return { response, ...window.__f273ContextWitness };
    });
    assert.deepEqual(result.installs, ["dicomfile"]);
    const completed = result.calls.filter(call => call.after?.facts?.success);
    assert(completed.length >= 1);
    const repeat = row => Array.from({ length: 4 }, () => row).flat();
    for (const call of completed) {
      assert.equal(call.fields, true);
      assert.equal(call.target, "Float32Array");
      assert.equal(call.requestedScale, false);
      assert.deepEqual(call.before, { samples: repeat([0, 1, 2, 4]), dtype: "Float32Array",
        sameView: true, alreadyScaled: false, affine: [0.5, 0, 2, 3] });
      assert.deepEqual(call.scales, [{ modality: "CT", rescaleSlope: 0.5, rescaleIntercept: 0 }]);
      assert.deepEqual(call.after.samples, repeat([0, 0.5, 1, 2]));
      assert.deepEqual(call.after.extrema, [0, 2, 0, 2]);
      assert.deepEqual(call.after.imageFlags, [true, true]);
      assert.deepEqual(call.after.frameFlags, [true, true]);
      assert.deepEqual(call.after.affine, call.before.affine);
    }
    const pixel = Buffer.from(repeat(row.gold.flatMap(value => [value, value, value, 255])));
    assert.deepEqual(Buffer.from(result.response.rgba_base64, "base64"), pixel);
    assert(result.uploads.some(({ dtype, count, type, samples }) =>
      dtype === "Float32Array" && count === 16 && type === 0x1406 &&
      samples.every((sample, index) => sample === [0, 0.5, 1, 2][index % 4])),
    "WebGL must receive the once-scaled synthetic Float32 view");

    const before = await actor.page.evaluate(() => window.__bench.snapshot());
    await windowStep(actor, -10, 2);
    const windowed = await actor.page.evaluate(() => {
      const canvas = document.querySelector("#view canvas");
      const context = canvas.getContext("2d");
      return {
        snapshot: window.__bench.snapshot(), current: window.__bench.scalarReferenceState().current,
        width: canvas.width, height: canvas.height,
        white: context.getImageData(0, 0, canvas.width, canvas.height).data.every(value => value === 255),
      };
    });
    assert.equal(windowed.snapshot.generation, before.generation);
    assert.equal(windowed.snapshot.index, before.index);
    assert(windowed.snapshot.commitSequence > before.commitSequence);
    assert.equal(windowed.current.success, true);
    assert.deepEqual([windowed.width, windowed.height, windowed.white], [4, 4, true]);

    const conflicting = REFERENCE_MATRIX.find(candidate =>
      candidate.id === "BR-RAW both-lut-rescale-before-affine");
    const lutFolder = join(temp, "conflicting-lut");
    await mkdir(lutFolder);
    await writeFile(join(lutFolder, "conflict.dcm"), referenceMatrixPart10(conflicting, 1));
    await actor.newPage();
    await assert.rejects(openFolder(actor, lutFolder), error =>
      error.message === "the selected scalar reference route did not establish the required displayed image" &&
      error.cause?.exitCode === 2);
    const refusal = await actor.page.evaluate(() => ({
      calls: window.__f273ContextWitness.calls,
      current: window.__bench.scalarReferenceState().current,
    }));
    assert(refusal.calls.some(call => call.before), "the naturalized delegate must reach the reference wrapper");
    assert(refusal.calls.every(call => call.scales.length === 0 && call.after === undefined),
      "a conflicting raw LUT must refuse before the public affine call");
    assert.equal(refusal.current, null);
  } finally {
    await Promise.allSettled([...context.actors].map(actor => actor.close()));
    if (server) await server.close();
    await rm(temp, { recursive: true, force: true });
  }
});
