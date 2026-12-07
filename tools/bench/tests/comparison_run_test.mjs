// F223 consumer boundaries. These fixtures name fake inputs and clocks only.
import assert from "node:assert/strict";
import test from "node:test";
import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { createHash } from "node:crypto";
import { mono16Part10, filledPixels } from "../src/viewer_work.mjs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { mkdtemp, rm, writeFile, readFile, mkdir, readdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { readyDuration, writePair, runComparison, collectTrialSamples, readHeaders, safeColourOutputs, publishComparison, prepareInputs, readPairVerdict, runPairComparator, launchSide, openFolder, collectProvenanceParts } from "../src/comparison_run.mjs";

import vm from "node:vm";
import { SESSION_WORKLOAD, WORKLOAD_IDS } from "../src/comparison.mjs";
import { VARIANT_ASSET_NAMES } from "../../oracle/build-page.mjs";

const fixtureHash = "a".repeat(64);
const stockState = {
  phase: "committed",
  installed_route: { route_version: "stock-5.8.2", installed: false, requested_target: null, requested_pre_scale: null },
  current: { dtype: "Int16Array", rows: 2, columns: 2, byte_size: 8, components: 1, applied_count: 0,
    success: false, image_flags: { enabled: null, scaled: null }, frame_flags: { enabled: null, scaled: null }, storage: "unobserved" },
};
const referenceState = {
  ...stockState,
  installed_route: { route_version: "f273-reference-v1", installed: true, requested_target: "Float32Array", requested_pre_scale: false },
  current: { ...stockState.current, dtype: "Float32Array", byte_size: 16, applied_count: 1,
    success: true, image_flags: { enabled: true, scaled: true }, frame_flags: { enabled: true, scaled: true } },
};

function fixtureScalarBuild(extra = {}, variant = "stock") {
  return {
    provenanceParts: {
      variant, source_head: "a".repeat(40), index_tree: "b".repeat(40),
      working_sha256: fixtureHash, provider_source_sha256: fixtureHash, package_lock_sha256: fixtureHash,
      viewer_binary_sha256: fixtureHash, comparator_binary_sha256: fixtureHash, manifest_sha256: fixtureHash,
      assets: VARIANT_ASSET_NAMES.map(name => ({ name, sha256: fixtureHash })),
    },
    assetNames: VARIANT_ASSET_NAMES, binary_sha256: fixtureHash, ...extra,
  };
}

function fixtureRoute(context, metric = "pixel_precheck", workload = "pseudo-ct", condition = "precheck", trial_index = 0) {
  context.routeObservations.push({ side: "cornerstone", metric, workload, condition, trial_index,
    reference_state: metric === "page_ready" ? { ...stockState, phase: "ready", current: null } : stockState });
}

function fixtureMeasured(context, _inputs, definition) {
  const metrics = {};
  for (const metric of definition.metrics) {
    for (const workload of metric.workloads.length ? metric.workloads : [SESSION_WORKLOAD]) {
      for (const condition of ["cold", "warm"]) {
        const applies = metric[condition].state === "yes" && (workload !== SESSION_WORKLOAD ||
          metric.id === "page_ready" || context.host.platform === "darwin");
        const measure = { state: "measured", n: metric.n, median: 5, p25: 3, p75: 7, min: 1, max: 9 };
        const cell = applies ? { ...measure, ...(metric.id === "peak_memory" ? { upper_bound: { ...measure } } : {}) }
          : { state: "unavailable", n: 0, reason: "fixture unavailable" };
        (metrics[metric.id] ||= {})[`${workload}/${condition}`] = { ocelli: cell, cornerstone: cell };
        if (applies && metric.id !== "session_cpu") {
          for (let index = 0; index < metric.n; index += 1) fixtureRoute(context, metric.id, workload, condition, index);
        }
      }
    }
  }
  return { metrics, raw: [] };
}

const METHODS = ["log", "info", "debug", "warn", "error", "trace", "dir", "dirxml", "table", "assert", "group", "groupCollapsed"];

function makeCountedConsole() {
  const box = { __total: 0, toStringCalls: 0 };
  box.toString = function () { this.toStringCalls++; return "console"; };
  for (const m of METHODS) box[m] = function (...discarded) { void discarded; box.__total++; };
  return box;
}

class FakePage {
  constructor(options = {}) {
    this.inits = [];
    this.closed = false;
    this.sandbox = null;
    this.vmContext = null;
    this.initFailures = 0;
    this.gotoCount = 0;
    this.skipConsoleBoundary = options.skipConsoleBoundary === true;
    this.rejectConsoleBoundary = options.rejectConsoleBoundary === true;
    this.lockLog = options.lockLog === true;
  }
  setDefaultTimeout() {}
  async addInitScript(fn, arg) {
    if (fn.name === "installConsoleBoundary") {
      if (this.rejectConsoleBoundary) throw new Error("SYNTHETIC-CONSOLE-REGISTRATION-DETAIL");
      if (this.skipConsoleBoundary) return;
    }
    this.inits.push({ fn, arg });
  }
  buildSandbox() {
    if (this.sandbox) return;
    const sandbox = {
      performance: { timeOrigin: Date.now(), now: () => 1 },
      document: { getElementById: () => null, addEventListener: () => {} },
      requestAnimationFrame: () => 0,
      addEventListener: () => {},
      CanvasRenderingContext2D: class { putImageData() {} },
    };
    sandbox.__bench = { ready: async () => {} };
    sandbox.window = sandbox;
    sandbox.console = makeCountedConsole();
    this.sandbox = sandbox;
    this.vmContext = vm.createContext(sandbox);
  }
  async runInit({ fn, arg }) {
    this.sandbox.initArgs = [arg];
    vm.runInContext(`(${fn.toString()})(...initArgs)`, this.vmContext);
  }
  async goto() {
    this.buildSandbox();
    if (this.lockLog) {
      const sandboxConsole = this.sandbox.console;
      Object.defineProperty(sandboxConsole, "log", {
        value: sandboxConsole.log,
        writable: false,
        configurable: false,
        enumerable: true,
      });
    }
    for (const init of this.inits) {
      try {
        await this.runInit(init);
      } catch {
        this.initFailures += 1;
      }
    }
    this.sandbox.__comparisonClock = { ready: { timeOrigin: Date.now(), now: 1 } };
    this.gotoCount += 1;
  }
  async evaluate(fn, arg) {
    this.buildSandbox();
    this.sandbox.__evalArg = arg;
    return vm.runInContext(`(${fn.toString()})(__evalArg)`, this.vmContext);
  }
  async waitForFunction(fn) {
    const ok = await this.evaluate(fn);
    if (!ok) throw new Error("waitForFunction predicate was false");
  }
  async close() { this.closed = true; }
}

class FakeBrowser {
  constructor(options = {}) {
    this.pages = [];
    this.closed = false;
    this.skipConsoleBoundary = options.skipConsoleBoundary === true;
    this.rejectConsoleBoundary = options.rejectConsoleBoundary === true;
    this.lockLog = options.lockLog === true;
  }
newPage() {
  const page = new FakePage(this);
  this.pages.push(page);
  return page;
}
  async close() { this.closed = true; }
}

function makeControlledContext(options = {}) {
  const controlledOptions = {
    skipConsoleBoundary: options.skipConsoleBoundary === true,
    rejectConsoleBoundary: options.rejectConsoleBoundary === true,
    lockLog: options.lockLog === true,
  };
  const context = {
    interrupted: false,
    headed: false,
    origin: "https://bench.invalid",
    actors: new Set(),
    browsers: [],
    chromium: {
      launch: async () => {
        const browser = new FakeBrowser(controlledOptions);
        context.browsers.push(browser);
        return browser;
      },
    },
  };
  return context;
}

test("F273 console controlled native child installs colour-owned console boundary", { timeout: 10000 }, async () => {
  const dir = await mkdtemp(join(tmpdir(), "ocelli-child-"));
  const childPath = join(dir, "ocelli-child.cjs");
  await writeFile(childPath, `#!${process.execPath}
const http = require("node:http");
const server = http.createServer((req, res) => {
  if (req.url === "/held") {
    res.setHeader("content-type", "application/json");
    res.end(JSON.stringify({ budget: (Number(process.env.OCELLI_CACHE_MIB) || 256) * 1048576 }));
  } else { res.end("{}"); }
});
server.listen(0, "127.0.0.1", () => process.stdout.write("http://127.0.0.1:" + server.address().port + "/\\n"));
process.on("SIGTERM", () => server.close(() => process.exit(0)));
`, { mode: 0o755 });
  const context = makeControlledContext();
  context.binary = childPath;
  let actor, colourActor, cornerActor;
  let childA, childB;
  try {
    const checkPage = async (page) => {
      assert.equal(page.initFailures, 0);
      assert.deepEqual(page.inits.map((init) => init.fn.name), ["installConsoleBoundary", "observeOcelli", "observeEndpoints"]);
      const marker = { toStringCalls: 0, toString() { this.toStringCalls++; return "marker"; } };
      await page.evaluate((m) => {
        for (const name of ["log", "info", "debug", "warn", "error", "trace", "dir", "dirxml", "table", "assert", "group", "groupCollapsed"]) console[name](m);
      }, marker);
      assert.equal(marker.toStringCalls, 0);
      assert.equal(page.sandbox.console.__total, 0);
    };
    actor = await launchSide("ocelli", context);
    childA = actor.server.child;
    await checkPage(actor.page);
    assert.equal(actor.nativeBudgetBytes, 256 * 1048576);
    await actor.close();
    assert.equal(actor.browser.closed, true);
    context.colourCase = { serverCacheMiB: 16 };
    colourActor = await launchSide("ocelli", context);
    childB = colourActor.server.child;
    await checkPage(colourActor.page);
    assert.equal(colourActor.nativeBudgetBytes, 16 * 1048576);
    const oldPage = colourActor.page;
    await colourActor.newPage();
    await checkPage(colourActor.page);
    assert.equal(oldPage.closed, true);
    await colourActor.close();
    assert.equal(colourActor.browser.closed, true);
    delete context.colourCase;
    const corner = makeControlledContext();
    corner.colourCase = { serverCacheMiB: 8 };
    cornerActor = await launchSide("cornerstone", corner);
    assert.equal(cornerActor.page.initFailures, 0);
    assert.deepEqual(cornerActor.page.inits.map((init) => init.fn.name), ["installConsoleBoundary", "observeEndpoints"]);
    await cornerActor.close();
    assert.equal(corner.actors.size, 0);
    assert.equal(context.actors.size, 0);
    for (const child of [childA, childB]) {
      assert.equal(child.exitCode, 0);
      assert.equal(child.signalCode, null);
    }
  } finally {
    for (const owned of [actor, colourActor, cornerActor]) {
      if (owned) await owned.close().catch(() => {});
    }
    await rm(dir, { recursive: true, force: true });
  }
});


test("F273 openFolder recheck refuses before setInputFiles when console.log is replaced", async () => {
  const context = makeControlledContext();
  let actor = null;
  let uploadCalls = 0;
  try {
    actor = await launchSide("cornerstone", context, false);
    await actor.navigate();
    const box = actor.page.sandbox.console;
    const distinct = function distinctReplacementLog() { void arguments; };
    actor.page.sandbox.console.log = distinct;
    actor.page.locator = () => ({ setInputFiles: async () => { uploadCalls += 1; } });
    await assert.rejects(
      openFolder(actor, "synthetic-not-accessed"),
      (error) => {
        assert.equal(error.message, "the browser console boundary was not verified in the page");
        assert.equal(error.cause.exitCode, 2);
        return true;
      }
    );
    assert.equal(uploadCalls, 0, "setInputFiles must never be reached after refusal");
    assert.equal(box.toStringCalls, 0);
  } finally {
    if (actor) await actor.close();
  }
});

test("F273 settled empty reference open refuses before waiting for a first frame", async () => {
  for (const mode of ["reference", "reference-suffix", "reference-stale", "stock", "colour", "memory", "reference-image"]) {
    const context = makeControlledContext();
    if (mode.startsWith("reference")) context.scalarReferenceVariant = "reference";
    if (mode === "stock") context.scalarReferenceVariant = "stock";
    if (mode === "colour") context.colourCase = { serverCacheMiB: 16 };
    if (mode === "memory") context.syntheticMemory = true;
    const actor = await launchSide("cornerstone", context);
    let waits = 0, snapshots = 0, submitted = 0;
    try {
      const { page } = actor;
      const sandbox = page.sandbox;
      sandbox.performance.now = () => 20;
      sandbox.__comparisonClock = { openedSource: 10, openedGeneration: 1, commits: [] };
      const image = mode === "reference-image";
      const stale = mode === "reference-stale";
      const status = { textContent: mode === "reference-suffix"
        ? "No DICOM series in that folder. 2 files could not be read."
        : image ? "1 series." : "No DICOM series in that folder." };
      sandbox.document.getElementById = id => id === "status" ? status : null;
      sandbox.__bench.open = async () => {
        if (!stale) Object.assign(sandbox.__comparisonClock, {
          openedSource: 24, openedGeneration: 2, openRafAt: 27,
          commits: image ? [{ source: 26, generation: 2, now: 33 }] : [],
        });
      };
      sandbox.__bench.snapshot = () => {
        snapshots += 1;
        const { openedSource, openedGeneration } = sandbox.__comparisonClock;
        return { openedAt: openedSource, generation: openedGeneration, index: image ? 0 : -1, blank: !image };
      };
      page.locator = selector => {
        assert.equal(selector, "#folder");
        return { setInputFiles: async () => { submitted += 1; } };
      };
      page.waitForFunction = async (predicate, args) => {
        waits += 1;
        if (!await page.evaluate(predicate, args)) throw new Error("synthetic first-frame wait");
      };

      if (mode === "reference" || mode === "reference-suffix") {
        await assert.rejects(openFolder(actor, "synthetic-fixture"), error => {
          assert.equal(error.message, "the selected scalar reference route did not establish the required displayed image");
          assert.equal(error.cause?.exitCode, 2);
          return true;
        });
        assert.equal(waits, 0);
        assert.equal(snapshots, 1);
      } else if (image) {
        assert.deepEqual(await openFolder(actor, "synthetic-fixture"), { open: 7, first_image: 9 });
        assert.equal(waits, 1);
        assert.equal(snapshots, 0);
      } else {
        await assert.rejects(openFolder(actor, "synthetic-fixture"), /synthetic first-frame wait/u);
        assert.equal(waits, 1);
        assert.equal(snapshots, stale ? 1 : 0);
      }
      assert.equal(submitted, 1);
    } finally { await actor.close(); }
  }
});

test("F273 console boundary missing registration rejects with closed message", async () => {
  const context = makeControlledContext({ skipConsoleBoundary: true });
  let successCalls = 0;
  try {
    await assert.rejects(
      launchSide("cornerstone", context).then((resolved) => {
        successCalls += 1;
        return resolved;
      }),
      (error) => {
        assert.equal(error.message, "the browser console boundary was not verified in the page");
        assert.equal(error.cause.exitCode, 2);
        const page = context.browsers[0].pages[0];
        assert.ok(context.browsers[0].closed);
        assert.equal(context.actors.size, 0);
        assert.equal(page.inits.some((init) => init.fn.name === "installConsoleBoundary"), false);
        assert.equal(page.inits.some((init) => init.fn.name === "observeEndpoints"), true);
        assert.equal(page.initFailures, 0);
        return true;
      }
    );
    assert.equal(successCalls, 0);
    assert.equal(context.actors.size, 0);
  } finally {
    await Promise.allSettled([...context.actors].map((a) => a.close()));
  }
});

test("F273 console init registration refusal closes fresh and retained actors before navigation", async () => {
  for (const retained of [false, true]) {
    const context = makeControlledContext({ rejectConsoleBoundary: !retained });
    const actor = retained ? await launchSide("cornerstone", context) : null;
    if (actor) context.browsers[0].rejectConsoleBoundary = true;
    try {
      await assert.rejects(actor ? actor.newPage() : launchSide("cornerstone", context), (error) => {
        assert.equal(error.message, "the browser console boundary was not verified in the page");
        assert.equal(error.cause.exitCode, 2);
        assert.equal(JSON.stringify(error).includes("SYNTHETIC-CONSOLE-REGISTRATION-DETAIL"), false);
        assert.equal(context.actors.size, 0);
        const [browser] = context.browsers;
        assert.equal(browser.closed, true);
        assert.deepEqual(browser.pages.at(-1).inits, []);
        assert.equal(browser.pages.at(-1).gotoCount, 0);
        return true;
      });
    } finally {
      await Promise.allSettled([...context.actors].map(owned => owned.close()));
    }
  }
});

test("F273 console boundary blocked method rejects with closed message", async () => {
  const context = makeControlledContext({ lockLog: true });
  let successCalls = 0;
  try {
    await assert.rejects(
      launchSide("cornerstone", context).then((resolved) => {
        successCalls += 1;
        return resolved;
      }),
      (error) => {
        assert.equal(error.message, "the browser console boundary was not verified in the page");
        assert.equal(error.cause.exitCode, 2);
        const page = context.browsers[0].pages[0];
        assert.ok(context.browsers[0].closed);
        assert.equal(context.actors.size, 0);
        assert.equal(page.initFailures, 1);
        return true;
      }
    );
    assert.equal(successCalls, 0);
    assert.equal(context.actors.size, 0);
  } finally {
    await Promise.allSettled([...context.actors].map((a) => a.close()));
  }
});

test("F273 console init hooks discard arguments with zero native calls", async () => {
  const context = makeControlledContext();
  let actor = null;
  try {
    actor = await launchSide("cornerstone", context, false);
    await actor.navigate();
    const box = actor.page.sandbox.console;
    let markerToStringCalls = 0;
    let markerArgsSeen = 0;
    const marker = {
      toString() {
        markerToStringCalls++;
        return "marker";
      },
    };
    for (const m of METHODS) {
      Object.defineProperty(marker, m, {
        get() {
          return (...args) => {
            void args;
            markerArgsSeen++;
          };
        },
        configurable: true,
      });
    }
    for (const m of METHODS) await box[m](marker);
    assert.equal(markerToStringCalls, 0, "sandbox console must not stringify arguments");
    assert.equal(markerArgsSeen, 0, "sandbox console must not forward arguments to a hook");
    assert.equal(box.__total, 0, "native console calls under isolated vm must be zero");
  } finally {
    if (actor) await actor.close();
  }
});

test("F273 console recreation closes old page and final close releases context", async () => {
  const context = makeControlledContext();
  let actor = null;
  try {
    actor = await launchSide("cornerstone", context, false);
    const oldPage = actor.page;
    const next = await actor.newPage();
    assert.equal(actor.page, next, "new page is owned by the actor");
    assert.equal(oldPage.closed, true, "old page closed on recreation");
    assert.ok(context.actors.has(actor), "actor registered in context");
    const nextBox = next.sandbox.console;
    let markerToStringCalls = 0;
    let markerArgsSeen = 0;
    const marker = {
      toString() {
        markerToStringCalls++;
        return "marker";
      },
    };
    for (const m of METHODS) {
      Object.defineProperty(marker, m, {
        get() {
          return (...args) => {
            void args;
            markerArgsSeen++;
          };
        },
        configurable: true,
      });
    }
    for (const m of METHODS) await nextBox[m](marker);
    assert.equal(markerToStringCalls, 0, "recreated sandbox console must not stringify arguments");
    assert.equal(markerArgsSeen, 0, "recreated sandbox console must not forward arguments to a hook");
    assert.equal(nextBox.__total, 0, "recreated sandbox native console calls must be zero");
  } finally {
    if (actor) await actor.close();
  }
  assert.equal(actor.browser.closed, true, "browser closed");
  assert.equal(context.actors.size, 0, "context released the actor");
});

test("page-ready joins clock origins rather than subtracting cross-context now", () => {
  // Controller origin 1000 + now 30 starts at1030. Browser origin2000 +
  // now40 ends at2040. Plain40-30 would incorrectly report10 instead1010.
  assert.equal(readyDuration(1030, { timeOrigin: 2000, now: 40 }), 1010);
  assert.throws(() => readyDuration(1030, { timeOrigin: 0, now: 40 }), /clock/);
  assert.throws(() => readyDuration(1030, { timeOrigin: NaN, now: 40 }), /clock/);
});

test("comparison pair writes both prepared bodies and no next-file residue", async () => {
  const dir = await mkdtemp(join(tmpdir(), "comparison-pair-"));
  try {
    const json = join(dir, "result.json"), md = join(dir, "result.md");
    await writeFile(json, "old-json"); await writeFile(md, "old-md");
    await writePair(json, md, "new-json", "new-md");
    assert.equal(await readFile(json, "utf8"), "new-json");
    assert.equal(await readFile(md, "utf8"), "new-md");
    await assert.rejects(readFile(`${json}.next`), { code: "ENOENT" });
    await assert.rejects(readFile(`${md}.next`), { code: "ENOENT" });
  } finally { await rm(dir, { recursive: true, force: true }); }
});

test("missing and empty pseudo input refuse before launching either browser", async () => {
  let launches = 0;
  const services = { launch: () => { launches += 1; throw new Error("launcher must not run"); } };
  await assert.rejects(runComparison({ pseudo: null, environment: {}, build: false }, services), /--pseudo/);
  const dir = await mkdtemp(join(tmpdir(), "comparison-empty-"));
  try { await assert.rejects(runComparison({ pseudo: dir, environment: {}, out: join(dir, "out"), build: false }, services), /Part 10/); }
  finally { await rm(dir, { recursive: true, force: true }); }
  assert.equal(launches, 0);
});

test("publication refuses injected measurement services", async () => {
  await assert.rejects(runComparison({ pseudo: "/synthetic-control", publish: true }, { launch: () => {} }), /injected/);
});

test("failed pixel verdict records no trial and cleans its exclusive lock", async () => {
  const dir = await mkdtemp(join(tmpdir(), "comparison-pixels-"));
  let trials = 0;
  try {
    await mkdir(join(dir, "input"));
    const verdict = { within_one_lsb_fraction: 1, count_over_max: 0, max_abs_diff: 1, signed_mean_bias_informative: 1, informative_fraction: 1, low_information: false, passes: false };
    const result = await runComparison({ pseudo: join(dir, "input"), out: join(dir, "out"), build: false, inputClass: "synthetic-controlled" }, {
      prepare: async () => ({ denySet: {}, selections: {}, directories: {}, identity: "a".repeat(64) }),
      build: async () => fixtureScalarBuild(),
      exclusive: async () => {},
      checkPixels: async () => ({ verdict, metadata: [{ version: "control", renderer: "control", defaults: {} }, { version: "control", renderer: "control", defaults: {} }] }),
      measure: async () => { trials += 1; },
    });
    assert.equal(result.state, "refused_pixels");
    assert.equal(result.record.format, "f273-comparison-v1");
    assert.equal(result.record.input_class, "synthetic-controlled");
    assert.equal(result.record.run_provenance.input_identity, result.record.input_identity);
    assert.deepEqual(result.record.metrics, {});
    assert.equal(trials, 0);
    await assert.rejects(readFile(join(dir, "out", "lock")), { code: "ENOENT" });
  } finally { await rm(dir, { recursive: true, force: true }); }
});

// N9 is PER SIDE, so18 actual observation calls must alternate.
test("trial consumer alternates nine actual observations per side",async()=>{
 const order=[];const got=await collectTrialSamples(9,"ocelli",async(side,index)=>{order.push([side,index]);return{value:index+1};});
 assert.deepEqual(order,Array.from({length:18},(_,i)=>[i%2===0?"ocelli":"cornerstone",Math.floor(i/2)]));
 assert.deepEqual(got.samples.ocelli,[1,2,3,4,5,6,7,8,9]);assert.deepEqual(got.samples.cornerstone,[1,2,3,4,5,6,7,8,9]);
 const flipped=[];await collectTrialSamples(1,"cornerstone",async side=>{flipped.push(side);return{value:1};});assert.deepEqual(flipped,["cornerstone","ocelli"]);
 await assert.rejects(collectTrialSamples(0.5,"ocelli",async()=>({value:1})),/whole/);
});
test("a rejected trial remains absent and never reuses its planned window index",async()=>{
 const indices=[];const got=await collectTrialSamples(3,"ocelli",async(side,index)=>{if(side==="ocelli")indices.push(index);if(side==="ocelli"&&index===0)throw new Error("fixture failure");return{value:index+1};});
 assert.deepEqual(indices,[0,1,2]);assert.deepEqual(got.samples.ocelli,[2,3]);assert.equal(got.trials.filter(x=>x.error).length,1);
});

test("SIGTERM closes owned actors and infrastructure and removes temporary state",async()=>{
 const dir=await mkdtemp(join(tmpdir(),"comparison-abort-"));
 try{const child=spawnSync(process.execPath,[fileURLToPath(new URL("./fixtures/comparison_signal_child.mjs",import.meta.url)),dir],{encoding:"utf8",timeout:10000});
 assert.equal(child.status,143,child.stderr);const receipt=JSON.parse(child.stdout.trim());assert.equal(receipt.temporary_directory_remains,false);
 assert.equal(await readFile(join(dir,"actor-closed"),"utf8"),"yes");assert.equal(await readFile(join(dir,"infrastructure-closed"),"utf8"),"yes");await assert.rejects(readFile(join(dir,"out","lock")),{code:"ENOENT"});
 }finally{await rm(dir,{recursive:true,force:true});}
});


test("controlled selectors remain public while generated target headers and basenames are denied", async () => {
  const dir = await mkdtemp(join(tmpdir(), "comparison-synthetic-privacy-"));
  try {
    const target = join(dir, "colour"); await mkdir(target);
    const path = join(target, "uncontrolled-sensitive-token.dcm");
    await writeFile(path, mono16Part10({ rows: 2, columns: 2, pixels: filledPixels(4, 50), instanceNumber: "1",
      sopClass: "1.2.840.10008.5.1.4.1.1.2", sopUid: "2.25.223001", seriesUid: "2.25.223002", modality: "CT" }));
    const parser = createRequire(new URL("../../oracle/package.json", import.meta.url))("dicom-parser");
    const deny = { names: [], ids: [], dates: [], institutions: [], uids: [], paths: [] };
    await readHeaders([path], "pseudo", target, parser, deny);
    const good = safeColourOutputs({ caseId: "rgb8", format: "colour-comparison" }, "colour calibration-ct", deny);
    assert.match(good.digest, /^[0-9a-f]{64}$/);
    assert.equal(good.json.endsWith("\n"), true);
    assert.throws(() => safeColourOutputs({ note: "SYNTHETIC" }, "colour", deny), /denied/);
    assert.throws(() => safeColourOutputs({ note: "uncontrolled-sensitive-token.dcm" }, "colour", deny), /denied/);
    assert.throws(() => safeColourOutputs({ caseId: "rgb8" }, "2.25.223002", deny), /denied/);
  } finally { await rm(dir, { recursive: true, force: true }); }
});

test("colour calibration refusal persists existing report without scalar observer", async () => {
  const dir = await mkdtemp(join(tmpdir(), "comparison-colour-calibration-")); let measured = 0;
  try {
    const result = await runComparison({ pseudo: dir, out: join(dir, "out"), colourCase: "rgb8", build: false }, {
      colourInput: async () => ({ calibrationDirectory: dir, targetDirectory: dir }),
      prepare: async () => ({ denySet: {}, selections: {}, directories: {}, identity: "a".repeat(64) }),
      build: async () => ({}), exclusive: async () => {},
      checkPixels: async () => ({ verdict: { passes: true, low_information: true, within_one_lsb_fraction: 1, count_over_max: 0, max_abs_diff: 1, signed_mean_bias_informative: 0, informative_fraction: 0.01 }, metadata: [
        { version: "control", renderer: "control", defaults: {} }, { version: "control", renderer: "control", defaults: {} }] }),
      measureColour: async () => { measured += 1; },
    });
    assert.equal(result.state, "refused_pixels"); assert.equal(measured, 0);
    const record = JSON.parse(await readFile(join(dir, "out", "comparison.json"), "utf8"));
    assert.equal(record.state, "refused_pixels");
    for (const key of ["format", "run_provenance", "route_observations"]) assert.equal(Object.hasOwn(record, key), false);
    assert.match(await readFile(join(dir, "out", "comparison.txt"), "utf8"), /refused_pixels/);
  } finally { await rm(dir, { recursive: true, force: true }); }
});


test("tracked publication eligibility is checked after cleanup before either replacement", async () => {
  const dir = await mkdtemp(join(tmpdir(), "comparison-publication-"));
  try {
    const json = join(dir, "cornerstone-comparison.json"), md = join(dir, "cornerstone-comparison.md");
    await writeFile(json, "old-json"); await writeFile(md, "old-md");
    const pendingPublication = { json: "new-json\n", text: "new-markdown" };
    for (const outcome of [{ state: "measured", cleanupFailed: true, pendingPublication },
      { state: "invalid", pendingPublication }, { state: "measured", pendingPublication: { ...pendingPublication, extra: 1 } },
      { state: "measured", pendingPublication: { json: 1, text: "x" } }, { state: "measured" }]) {
      await assert.rejects(publishComparison(outcome, dir), /publication/);
      assert.equal(await readFile(json, "utf8"), "old-json"); assert.equal(await readFile(md, "utf8"), "old-md");
    }
    await assert.rejects(publishComparison({ state: "measured", pendingPublication }, dir), /validated scalar/);
    assert.equal(await readFile(json, "utf8"), "old-json");
    assert.equal(await readFile(md, "utf8"), "old-md");
  } finally { await rm(dir, { recursive: true, force: true }); }
});


test("actual controller publishes only after successful owned cleanup", async () => {
  const dir = await mkdtemp(join(tmpdir(), "comparison-publication-order-"));
  try {
    const sourceUrl = new URL("../src/comparison_run.mjs", import.meta.url);
    const source = await readFile(sourceUrl, "utf8");
    const guard = "if (options.publish && Object.keys(services).length)";
    const destination = 'destination = repoPath("docs", "benchmarks")';
    assert.equal(source.split(guard).length, 2, "exactly the injected-service guard is bypassed in this test copy");
    assert.equal(source.split(destination).length, 2, "only the publication destination is redirected");
    const publication = join(dir, "publication"); await mkdir(publication);
    // Relocate static imports to the original modules. Apart from that
    // mechanical relocation, only these two expressions change. Actual
    // executeComparison -> finally -> runComparison control flow is retained.
    const copy = source.replace(guard, "if (false)")
      .replace(destination, "destination = " + JSON.stringify(publication))
      .replace(/from "(\.[^"]+)"/g, (_match, name) => 'from "' + new URL(name, sourceUrl).href + '"');
    const path = join(dir, "comparison_run.mjs"); await writeFile(path, copy);
    const { runComparison: copiedController } = await import(pathToFileURL(path).href);
    const json = join(publication, "cornerstone-comparison.json");
    const markdown = join(publication, "cornerstone-comparison.md");
    const prior = ["prior-json\n", "prior-markdown\n"];
    await writeFile(json, prior[0]); await writeFile(markdown, prior[1]);
    const refusedOut = join(dir, "undeclared");
    let prepared = 0, builds = 0;
    await assert.rejects(copiedController({ pseudo: dir, out: refusedOut, publish: true }, {
      prepare: async () => { prepared += 1; },
      build: async () => { builds += 1; },
      exclusive: async () => {},
    }), { exitCode: 2,
      message: "publication needs a declared input class, because the published page states the class its observation was" });
    assert.deepEqual([prepared, builds], [0, 0]);
    await assert.rejects(readdir(refusedOut), { code: "ENOENT" });
    assert.deepEqual([await readFile(json, "utf8"), await readFile(markdown, "utf8")], prior);
    const verdict = { within_one_lsb_fraction: 1, count_over_max: 0, max_abs_diff: 0,
      signed_mean_bias_informative: 0, informative_fraction: 1, low_information: false, passes: true };
    for (const failClose of [true, false]) {
      await writeFile(json, prior[0]); await writeFile(markdown, prior[1]);
      const atClose = [];
      const operation = copiedController({ pseudo: dir, out: join(dir, "out"), publish: true, inputClass: "synthetic-controlled" }, {
        prepare: async () => ({ denySet: {}, selections: Object.fromEntries(WORKLOAD_IDS.map(id => [id, { state: "selected", count: 4 }])),
          directories: {}, identity: fixtureHash }),
        exclusive: async () => {},
        build: async () => fixtureScalarBuild({ pins: { playwright: "fixture", "@cornerstonejs/core": "5.8.2",
          "@cornerstonejs/dicom-image-loader": "5.8.2" }, close: async () => {
          atClose.push([await readFile(json, "utf8"), await readFile(markdown, "utf8")]);
          if (failClose) throw new Error("synthetic cleanup failure");
        } }),
        checkPixels: async (context) => {
          fixtureRoute(context, "pixel_precheck", "synthetic-ct");
          return { verdict, metadata: [
            { version: "fixture", renderer: "fixture", defaults: { serverCacheBytes: 268435456, pageGreyCacheBytes: 67108864, decodePermits: 2 } },
            { version: "fixture", renderer: "fixture", defaults: { maxCacheSizeBytes: 3221225472, decodeWorkers: 8 } }] };
        },
        measure: fixtureMeasured,
      });
      if (failClose) {
        await assert.rejects(operation, /cleanup/);
        assert.equal(await readFile(json, "utf8"), prior[0]);
        assert.equal(await readFile(markdown, "utf8"), prior[1]);
      } else {
        const result = await operation; assert.equal(result.state, "measured");
        const replaced = JSON.parse(await readFile(json, "utf8"));
        assert.equal(replaced.metrics.open["synthetic-ct/cold"].ocelli.median, 5);
        assert.equal(replaced.format, "f273-comparison-v1");
        assert.equal(replaced.input_class, "synthetic-controlled");
        assert.equal(replaced.observation_date, result.record.started.slice(0, 10));
        assert.deepEqual(replaced.conditions, result.record.conditions);
        const text = await readFile(markdown, "utf8");
        assert.ok(text.includes(`The figures are a synthetic controlled observation, taken on ${replaced.observation_date} under the host conditions recorded in this page. They are not the equipped acceptance's observation.`));
        assert.match(text, /- load average at the run: /);
        assert.match(text, /- free memory at the run: /);
      }
      assert.deepEqual(atClose, [prior], "both prior files must survive until close has completed");
    }
  } finally { await rm(dir, { recursive: true, force: true }); }
});


test("prepared subsets contain exact independent regular files while full input stays untouched", async () => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-prepared-files-"));
  const input = join(temp, "input"), prepared = join(temp, "prepared");
  const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
  try {
    await mkdir(input); await mkdir(prepared);
    for (const index of [0, 1]) {
      await writeFile(join(input, `input-${index}.dcm`), mono16Part10({ rows: 512, columns: 512,
        pixels: filledPixels(512 * 512, index + 50), instanceNumber: String(index + 1),
        sopClass: "1.2.840.10008.5.1.4.1.1.2", sopUid: `2.25.223401${index}`,
        seriesUid: "2.25.223400", modality: "CT" }));
    }
    await writeFile(join(input, "auxiliary.txt"), "own synthetic auxiliary input");
    const parser = createRequire(new URL("../../oracle/package.json", import.meta.url))("dicom-parser");
    const inputs = await prepareInputs(input, prepared, parser, false);
    assert.equal(inputs.submitted_file_count, 3);
    assert.equal(inputs.directories["pseudo-full"], input, "full root still submits every original file");
    const selected = inputs.selections["pseudo-ct"];
    assert.equal(selected.count, 2);
    const entries = await readdir(inputs.directories["pseudo-ct"], { withFileTypes: true });
    assert.equal(entries.length, selected.files.length);
    assert(entries.every((entry) => entry.isFile() && !entry.isSymbolicLink()));
    assert.deepEqual(entries.map((entry) => entry.name).sort(), ["000000.dcm", "000001.dcm"]);
    for (let index = 0; index < selected.files.length; index += 1) {
      const source = selected.files[index];
      const copy = join(inputs.directories["pseudo-ct"], `${String(index).padStart(6, "0")}.dcm`);
      const sourceBytes = await readFile(source), copyBytes = await readFile(copy);
      assert.deepEqual(copyBytes, sourceBytes);
      assert.equal(hash(copyBytes), hash(sourceBytes));
      copyBytes[copyBytes.length - 1] ^= 1;
      await writeFile(copy, copyBytes);
      assert.equal(hash(await readFile(source)), hash(sourceBytes), "prepared files never alias source storage writes");
    }
    assert.equal((await readdir(input)).length, 3);
  } finally { await rm(temp, { recursive: true, force: true }); }
});

// A disposable copy substitutes OS/browser transports only. The actual
// measureAll -> memorySession -> cpuBaseline -> cpuSnapshot control flow and
// CPU-accounting predicates stay intact, including on non-macOS test hosts.
test("actual memory orchestration establishes only a bounded pre-action CPU baseline", async () => {
  const temp = await mkdtemp(join(tmpdir(), "comparison-cpu-coherence-"));
  const descriptor = Object.getOwnPropertyDescriptor(process, "platform");
  const sourceUrl = new URL("../src/comparison_run.mjs", import.meta.url);
  const fixture = { states: [], mode: "stable", active: null };
  try {
    Object.defineProperty(process, "platform", { ...descriptor, value: "darwin" });
    fixture.exec = async (file, args) => {
      assert.equal(file, "ps");
      const state = fixture.active;
      if (args.includes("pid=,ppid=")) {
        const child = fixture.mode === "changed_after" && state.navigated ? "" : "11 10\n";
        return { stdout: `10 1\n${child}20 1\n`, stderr: "" };
      }
      assert(args.includes("pid=,time="));
      const before = !state.navigated;
      if (before) state.baselineReads += 1; else state.endReads += 1;
      assert(state.baselineReads <= 4 && state.endReads <= 4, "fixture must not permit an unbounded retry");
      if (fixture.mode === "foreign_error" && before) throw new Error("fixture transport refused");
      const missing = before
        ? fixture.mode === "persistent" || (fixture.mode === "race_then_stable" && state.baselineReads === 1)
        : fixture.mode === "missing_after" || fixture.mode === "changed_after";
      const value = before ? "00:01.00" : "00:02.00";
      const root = fixture.mode === "invalid_counter" && before ? "invalid" : value;
      return { stdout: `10 ${root}\n${missing ? "" : `11 ${value}\n`}20 ${value}\n`, stderr: "" };
    };
    fixture.launchSide = async (side, context) => {
      const state = { side, navigated: false, actions: 0, baselineReads: 0, endReads: 0, samplerStarts: 0, samplerStops: 0, closed: false };
      fixture.states.push(state); fixture.active = state;
      const browser = { version: () => "fixture-browser", newBrowserCDPSession: async () => ({
        send: async () => ({ processInfo: fixture.mode === "changed_after" && state.navigated
          ? [{ type: "browser", id: 10 }] : [{ type: "browser", id: 10 }, { type: "renderer", id: 11 }] }),
        detach: async () => {},
      }) };
      const actor = { side, browser, server: side === "ocelli" ? { pid: 20 } : null,
        nativeBudgetBytes: side === "ocelli" ? 256 * 1024 * 1024 : null,
        page: { evaluate: async () => "fixture-renderer" },
        navigate: async () => { state.navigated = true; state.actions += 1; },
        close: async () => { state.closed = true; context.actors.delete(actor); },
      };
      context.actors.add(actor); return actor;
    };
    fixture.openFolder = async () => { fixture.active.actions += 1; return { open: 1, first_image: 1 }; };
    fixture.scroll = async () => { fixture.active.actions += 1; return { keys: 150, blank: 0 }; };
    fixture.windowStep = async () => { fixture.active.actions += 1; return 1; };
    fixture.startProcessSampler = () => {
      const state = fixture.active; state.samplerStarts += 1;
      return { stop: async () => { state.samplerStops += 1; return {
        figures: { sampled_peak: 30, sum_of_peaks: 40 },
        samples: [[[10, { footprint: 10, peak: 10 }]]], sample_times_ms: [1], infrastructure: [],
      }; } };
    };
    globalThis.__cpuCoherenceFixture = fixture;
    let source = await readFile(sourceUrl, "utf8");
    assert.equal(source.split("const exec = promisify(execFile);").length, 2);
    source = source.replace("const exec = promisify(execFile);", "const exec = globalThis.__cpuCoherenceFixture.exec;");
    for (const [prefix, name] of [["export async function ", "launchSide"], ["export async function ", "openFolder"],
      ["export async function ", "scroll"], ["export async function ", "windowStep"], ["export function ", "startProcessSampler"]]) {
      assert.equal(source.split(prefix + name + "(").length, 2);
      source = source.replace(prefix + name + "(", prefix + "unusedTransport_" + name + "(");
    }
    source = source.replace(/from "(\.[^"]+)"/g, (_match, name) => 'from "' + new URL(name, sourceUrl).href + '"');
    source += "\nconst { launchSide, openFolder, scroll, windowStep, startProcessSampler } = globalThis.__cpuCoherenceFixture;\n";
    const copy = join(temp, "controller.mjs"); await writeFile(copy, source);
    const { measureAll: actualMeasureAll, measureColourMemorySession: actualColourSession } = await import(pathToFileURL(copy).href);
    const inputs = { selections: {}, directories: { "pseudo-full": "full", "pseudo-ct": "ct", "pseudo-dx": "dx" } };
    const rule = { cold: { state: "yes" }, warm: { state: "no", reason: "functional fixture" } };
    const definition = { metrics: [{ id: "peak_memory", n: 1, workloads: [], ...rule }, { id: "session_cpu", n: 1, workloads: [], ...rule }] };
    for (const mode of ["stable", "race_then_stable", "persistent", "invalid_counter", "foreign_error", "missing_after", "changed_after"]) {
      fixture.mode = mode; fixture.states = [];
      const context = { actors: new Set() };
      const result = await actualMeasureAll(context, inputs, definition);
      const acted = !["persistent", "invalid_counter", "foreign_error"].includes(mode);
      const memoryValid = ["stable", "race_then_stable", "changed_after"].includes(mode);
      const cpuValid = ["stable", "race_then_stable"].includes(mode);
      for (const side of ["ocelli", "cornerstone"]) {
        assert.equal(result.metrics.peak_memory["session/cold"][side].state, memoryValid ? "measured" : "invalid", mode);
        assert.equal(result.metrics.session_cpu["session/cold"][side].state, cpuValid ? "measured" : "invalid", mode);
        if (cpuValid) assert.equal(result.metrics.session_cpu["session/cold"][side].median, side === "ocelli" ? 3 : 2);
      }
      for (const state of fixture.states) {
        assert.equal(state.baselineReads, mode === "race_then_stable" ? 2 : mode === "persistent" ? 3 : 1, mode);
        assert.equal(state.endReads, acted ? 1 : 0, "post-action counters are never retried");
        assert.equal(state.navigated, acted, mode); assert.equal(state.actions > 0, acted, mode);
        assert.equal(state.samplerStarts, acted ? 1 : 0, mode); assert.equal(state.samplerStops, acted ? 1 : 0, mode);
        assert.equal(state.closed, true);
      }
      assert.equal(context.actors.size, 0);
    }
    // The supplemental consumer shares the same setup-only policy.
    fixture.mode = "race_then_stable"; fixture.states = [];
    const context = { actors: new Set() };
    const colour = await actualColourSession("ocelli", { directory: "colour", caseSpec: { serverCacheMiB: 256 }, context });
    assert.equal(colour.cpu.state, "measured"); assert.equal(colour.cpu.seconds, 3);
    assert.equal(fixture.states[0].baselineReads, 2); assert.equal(fixture.states[0].endReads, 1);
    assert.equal(fixture.states[0].closed, true); assert.equal(context.actors.size, 0);
    for (const mode of ["persistent", "missing_after", "invalid_counter"]) {
      fixture.mode = mode; fixture.states = [];
      const context = { actors: new Set() };
      await assert.rejects(actualColourSession("ocelli", { directory: "colour", caseSpec: { serverCacheMiB: 256 }, context }));
      const state = fixture.states[0];
      assert.equal(state.baselineReads, mode === "persistent" ? 3 : 1);
      assert.equal(state.endReads, mode === "missing_after" ? 1 : 0);
      assert.equal(state.actions > 0, mode === "missing_after");
      assert.equal(state.closed, true); assert.equal(context.actors.size, 0);
    }
  } finally {
    Object.defineProperty(process, "platform", descriptor);
    delete globalThis.__cpuCoherenceFixture;
    await rm(temp, { recursive: true, force: true });
  }
});

test("environment refusals retain both sides only after successful private cleanup", async () => {
  const dir = await mkdtemp(join(tmpdir(), "comparison-environment-refusal-"));
  const info = [
    { version: "fixture-browser-A", renderer: "fixture-renderer-A", defaults: {} },
    { version: "fixture-browser-B", renderer: "fixture-renderer-B", defaults: {} },
  ];
  try {
    for (const mode of ["mismatch", "headed_software", "cleanup_failure", "privacy_failure"]) {
      const out = join(dir, mode); let trials = 0, checks = 0, closed = false;
      const metadata = mode === "privacy_failure" ? [{ ...info[0], renderer: "denied-fixture-value" }, info[1]] : info;
      const operation = runComparison({ pseudo: dir, out, build: false }, {
        prepare: async () => ({ denySet: mode === "privacy_failure" ? { names: ["denied-fixture-value"] } : {}, selections: {}, directories: {}, identity: "a".repeat(64) }),
        exclusive: async () => {},
        build: async () => fixtureScalarBuild({ close: async () => { closed = true; if (mode === "cleanup_failure") throw new Error("fixture cleanup failure"); } }),
        checkPixels: async (context) => {
          checks += 1;
          assert.equal(context.headed, mode === "headed_software" && checks === 2);
          return mode === "headed_software" ? { needsHeaded: true, metadata } : { environmentRefusal: "environment_mismatch", metadata };
        },
        measure: async () => { trials += 1; throw new Error("no trial is permitted"); },
      });
      await assert.rejects(operation, (error) => {
        assert.equal(closed, true, "owned cleanup finishes before the public refusal");
        assert.equal(error.exitCode, mode === "cleanup_failure" ? 1 : 2);
        return true;
      });
      assert.equal(trials, 0); assert.equal(checks, mode === "headed_software" ? 2 : 1);
      await assert.rejects(readFile(join(out, "lock")), { code: "ENOENT" });
      if (["cleanup_failure", "privacy_failure"].includes(mode)) {
        await assert.rejects(readFile(join(out, "comparison.json")), { code: "ENOENT" });
        await assert.rejects(readFile(join(out, "comparison.txt")), { code: "ENOENT" });
      } else {
        const record = JSON.parse(await readFile(join(out, "comparison.json"), "utf8"));
        const text = await readFile(join(out, "comparison.txt"), "utf8");
        assert.equal(record.state, "refused_environment"); assert.deepEqual(record.metrics, {});
        assert.equal(Object.hasOwn(record, "pair_verdict"), false);
        assert.equal(record.headed, mode === "headed_software");
        assert.deepEqual(Object.values(record.versions), info.flatMap((side) => [side.version, side.renderer]));
        for (const value of Object.values(record.versions)) assert(text.includes(value));
        assert(text.includes("before pixel comparison or timings"));
      }
    }
  } finally { await rm(dir, { recursive: true, force: true }); }
});

test("refused and invalid publication keeps ignored evidence without replacing tracked results", async () => {
  const dir = await mkdtemp(join(tmpdir(), "comparison-refused-publication-"));
  try {
    const sourceUrl = new URL("../src/comparison_run.mjs", import.meta.url);
    const source = await readFile(sourceUrl, "utf8");
    const guard = "if (options.publish && Object.keys(services).length)";
    const destination = 'destination = repoPath("docs", "benchmarks")';
    assert.equal(source.split(guard).length, 2); assert.equal(source.split(destination).length, 2);
    const publication = join(dir, "publication"); await mkdir(publication);
    const copy = source.replace(guard, "if (false)")
      .replace(destination, "destination = " + JSON.stringify(publication))
      .replace(/from "(\.[^"]+)"/g, (_match, name) => 'from "' + new URL(name, sourceUrl).href + '"');
    const path = join(dir, "comparison_run.mjs"); await writeFile(path, copy);
    const { runComparison: controller } = await import(pathToFileURL(path).href);
    const json = join(publication, "cornerstone-comparison.json"), markdown = join(publication, "cornerstone-comparison.md");
    const verdict = { within_one_lsb_fraction: 1, count_over_max: 0, max_abs_diff: 0, signed_mean_bias_informative: 0, informative_fraction: 1, low_information: false, passes: true };
    const metadata = [{ version: "fixture-A", renderer: "renderer-A", defaults: {} }, { version: "fixture-B", renderer: "renderer-B", defaults: {} }];
    for (const environmentRefused of [true, false]) {
      await writeFile(json, "prior-json\n"); await writeFile(markdown, "prior-markdown\n");
      const out = join(dir, environmentRefused ? "environment" : "invalid");
      let closed = false, trials = 0;
      const invalid = { state: "invalid", n: 0, reason: "fixture missing trial" };
      await assert.rejects(controller({ pseudo: dir, out, publish: true, inputClass: "synthetic-controlled" }, {
        prepare: async () => ({ denySet: {}, selections: { "pseudo-ct": { state: "selected", count: 4 } },
          directories: {}, identity: "a".repeat(64) }),
        exclusive: async () => {},
        build: async () => fixtureScalarBuild({ close: async () => { closed = true; } }),
        checkPixels: async (context) => {
          if (environmentRefused) return { environmentRefusal: "environment_mismatch", metadata };
          fixtureRoute(context);
          return { verdict, metadata };
        },
        measure: async () => { trials += 1; return { metrics: { open: { "pseudo-ct/cold": { ocelli: invalid, cornerstone: invalid } } }, raw: [{ side: "cornerstone", error: "fixture failed trial" }] }; },
      }), (error) => { assert.equal(closed, true); assert.equal(error.exitCode, environmentRefused ? 2 : 1); return true; });
      assert.equal(trials, environmentRefused ? 0 : 1);
      const record = JSON.parse(await readFile(join(out, "comparison.json"), "utf8"));
      assert.equal(record.state, environmentRefused ? "refused_environment" : "invalid");
      if (!environmentRefused) assert.equal(record.trials[0].error, "fixture failed trial");
      assert.equal(await readFile(json, "utf8"), "prior-json\n"); assert.equal(await readFile(markdown, "utf8"), "prior-markdown\n");
      await readFile(join(out, "comparison.txt"));
      await assert.rejects(readFile(join(out, "lock")), { code: "ENOENT" });
    }
    // Pre-launch flag refusals never take ownership of a prior ignored record.
    const out = join(dir, "prelaunch"); await mkdir(out); await writeFile(join(out, "comparison.json"), "prior-ignored\n");
    await assert.rejects(runComparison({ pseudo: dir, out, publish: true }, { prepare: async () => {} }), /injected/);
    assert.equal(await readFile(join(out, "comparison.json"), "utf8"), "prior-ignored\n");
  } finally { await rm(dir, { recursive: true, force: true }); }
});

test("actual orchestration shares the workload start side across cold and warm", async () => {
  const dir = await mkdtemp(join(tmpdir(), "comparison-workload-order-"));
  const sourceUrl = new URL("../src/comparison_run.mjs", import.meta.url);
  const fixture = { opens: [], launches: 0, closes: 0 };
  try {
    fixture.launchSide = async (side, context) => {
      fixture.launches += 1;
      const actor = { side, page: { close: async () => {} }, newPage: async () => {},
        close: async () => { fixture.closes += 1; context.actors.delete(actor); } };
      context.actors.add(actor); return actor;
    };
    fixture.openFolder = async (actor, directory) => {
      fixture.opens.push([directory, actor.side]); return { open: 1, first_image: 1 };
    };
    globalThis.__workloadOrderFixture = fixture;
    let source = await readFile(sourceUrl, "utf8");
    // Substitute only actual browser transports. Scheduling and the real
    // measureAll -> collectTrialSamples caller chain remain unchanged.
    for (const name of ["launchSide", "openFolder"]) {
      const declaration = "export async function " + name + "(";
      assert.equal(source.split(declaration).length, 2);
      source = source.replace(declaration, "export async function unusedTransport_" + name + "(");
    }
    source = source.replace(/from "(\.[^"]+)"/g, (_match, name) => 'from "' + new URL(name, sourceUrl).href + '"');
    source += "\nconst { launchSide, openFolder } = globalThis.__workloadOrderFixture;\n";
    const path = join(dir, "controller.mjs"); await writeFile(path, source);
    const { measureAll } = await import(pathToFileURL(path).href);
    const context = { actors: new Set() };
    const inputs = { selections: { "pseudo-full": { state: "unavailable", reason: "fixture missing workload" } },
      directories: { "synthetic-ct": "synthetic-ct", "synthetic-dx": "synthetic-dx", "pseudo-ct": "pseudo-ct" } };
    const definition = { metrics: [
      { id: "first_image", n: 9, workloads: ["synthetic-ct", "synthetic-dx", "pseudo-full"], cold: { state: "yes" }, warm: { state: "yes" } },
      { id: "open", n: 9, workloads: ["pseudo-ct"], cold: { state: "yes" }, warm: { state: "yes" } },
    ] };
    const result = await measureAll(context, inputs, definition);
    const expectedOpens = [];
    for (const [metric, workload, start] of [["first_image", "synthetic-ct", "ocelli"], ["first_image", "synthetic-dx", "cornerstone"], ["open", "pseudo-ct", "cornerstone"]]) {
      const other = start === "ocelli" ? "cornerstone" : "ocelli";
      const expectedSides = Array.from({ length: 18 }, (_, index) => index % 2 === 0 ? start : other);
      for (const condition of ["cold", "warm"]) {
        const row = result.raw.find((row) => row.metric === metric && row.workload === workload && row.condition === condition);
        assert.equal(row.start_side, start, `${workload}/${condition}`);
        assert.deepEqual(row.trials.map((trial) => trial.side), expectedSides);
        if (condition === "warm") expectedOpens.push([workload, "ocelli"], [workload, "cornerstone"]);
        expectedOpens.push(...expectedSides.map((side) => [workload, side]));
        for (const side of ["ocelli", "cornerstone"]) {
          assert.equal(result.metrics[metric][`${workload}/${condition}`][side].state, "measured");
          assert.equal(result.metrics[metric][`${workload}/${condition}`][side].n, 9);
        }
      }
    }
    assert.deepEqual(fixture.opens, expectedOpens, "actual observations follow the declared per-workload order");
    for (const condition of ["cold", "warm"]) for (const side of ["ocelli", "cornerstone"]) {
      assert.equal(result.metrics.first_image[`pseudo-full/${condition}`][side].state, "unavailable");
    }
    assert.equal(result.raw.some((row) => row.workload === "pseudo-full"), false);
    assert.equal(context.actors.size, 0); assert.equal(fixture.launches, fixture.closes);
  } finally {
    delete globalThis.__workloadOrderFixture;
    await rm(dir, { recursive: true, force: true });
  }
});


const PAIR_PASS = { within_one_lsb_fraction: 1, count_over_max: 0, max_abs_diff: 0,
  signed_mean_bias_informative: 0, informative_fraction: 1, low_information: false, passes: true };
const PAIR_REFUSE = { within_one_lsb_fraction: 1, count_over_max: 0, max_abs_diff: 1,
  signed_mean_bias_informative: 1, informative_fraction: 1, low_information: false, passes: false };
const PAIR_LOW = { within_one_lsb_fraction: 1, count_over_max: 0, max_abs_diff: 0,
  signed_mean_bias_informative: null, informative_fraction: 0, low_information: true, passes: false };
const pairResult = (verdict, code = verdict.passes ? 0 : 1) =>
  ({ code, signal: null, killed: false, stdout: JSON.stringify(verdict), stderr: "" });
const PAIR_CLOSED_ERROR = "the pixel comparator did not produce a valid verdict";

// Only owned synthetic constants are written. The child is a process-channel
// fixture, not the numeric oracle. The real comparator has a separate explicit
// synthetic acceptance observation, without a new default build prerequisite.
async function pairChannelFixture(directory, name, verdict, { code = verdict.passes ? 0 : 1,
  stderr = "", prefix = "", suffix = "", signal = false } = {}) {
  const path = join(directory, name);
  const source = `#!${process.execPath}\n` +
    `process.stdout.write(${JSON.stringify(prefix + JSON.stringify(verdict) + suffix)});\n` +
    `process.stderr.write(${JSON.stringify(stderr)});\n` +
    (signal ? 'process.kill(process.pid, "SIGTERM");\n' : `process.exit(${code});\n`);
  await writeFile(path, source, { mode: 0o755 });
  return path;
}

test("pair process accepts only the closed seven-field verdict and exit contract", () => {
  for (const verdict of [PAIR_PASS, PAIR_REFUSE, PAIR_LOW]) {
    assert.deepEqual(readPairVerdict(pairResult(verdict), 4), verdict);
  }
  const refused = { ...PAIR_REFUSE, within_one_lsb_fraction: 0, count_over_max: 4,
    max_abs_diff: 255, signed_mean_bias_informative: -255 };
  assert.deepEqual(readPairVerdict(pairResult(refused), 4), refused);
  const malformed = [
    ...[0, -1, 1.5, NaN, Infinity, Number.MAX_SAFE_INTEGER + 1].map((pixels) => [pairResult(PAIR_PASS), pixels]),
    ...[null, [], true, 4, "SYNTHETIC-CANARY"].map((value) => [{ ...pairResult(PAIR_PASS), stdout: JSON.stringify(value) }, 4]),
    ...["within_one_lsb_fraction", "informative_fraction"].flatMap((field) =>
      [-0.01, 1.01, null, "1"].map((value) => [pairResult({ ...PAIR_PASS, [field]: value }), 4])),
    ...[-1, 4.5, 5, Number.MAX_SAFE_INTEGER + 1].map((count_over_max) => [pairResult({ ...PAIR_PASS, count_over_max }), 4]),
    ...[-1, 1.5, 256, "0"].map((max_abs_diff) => [pairResult({ ...PAIR_PASS, max_abs_diff }), 4]),
    ...[-256, 256, "0", {}].map((signed_mean_bias_informative) => [pairResult({ ...PAIR_PASS, signed_mean_bias_informative }), 4]),
    [pairResult({ ...PAIR_PASS, low_information: 0 }), 4],
    [pairResult({ ...PAIR_PASS, passes: "true" }), 4],
    [pairResult(PAIR_REFUSE, 0), 4], [pairResult(PAIR_PASS, 1), 4],
    [pairResult({ ...PAIR_PASS, low_information: true }, 0), 4],
    [{ ...pairResult(PAIR_PASS), code: 2 }, 4], [{ ...pairResult(PAIR_REFUSE), code: "1" }, 4],
    [{ ...pairResult(PAIR_REFUSE), signal: "SIGTERM" }, 4], [{ ...pairResult(PAIR_PASS), killed: true }, 4],
    [{ ...pairResult(PAIR_PASS), stderr: "SYNTHETIC-CANARY" }, 4], [{ ...pairResult(PAIR_PASS), stderr: "\n" }, 4],
    [{ ...pairResult(PAIR_PASS), stdout: "SYNTHETIC-CANARY" + JSON.stringify(PAIR_PASS) }, 4],
    [{ ...pairResult(PAIR_PASS), stdout: JSON.stringify(PAIR_PASS) + "SYNTHETIC-CANARY" }, 4],
    [{ ...pairResult(PAIR_PASS), stdout: JSON.stringify(PAIR_PASS) + " ".repeat(4096) }, 4],
    [{ ...pairResult(PAIR_PASS), stdout: JSON.stringify(PAIR_PASS).replace('"passes":true', '"passes":true,"passes":true') }, 4],
    [{ ...pairResult(PAIR_PASS), stdout: JSON.stringify(PAIR_PASS).replace('"passes":true', '"passes":true,"pa\\u0073ses":true') }, 4],
    [pairResult({ ...PAIR_PASS, unexpected: "SYNTHETIC-CANARY" }), 4],
    [{ ...pairResult(PAIR_PASS), stdout: JSON.stringify(PAIR_PASS).replace('"max_abs_diff":0,', "") }, 4],
    [{ ...pairResult(PAIR_PASS), stdout: JSON.stringify(PAIR_PASS).replace('"informative_fraction":1', '"informative_fraction":1e999') }, 4],
  ];
  for (const [result, pixels] of malformed) {
    assert.throws(() => readPairVerdict(result, pixels), (error) => {
      assert.equal(error.message, PAIR_CLOSED_ERROR);
      assert.equal(String(error).includes("SYNTHETIC-CANARY"), false);
      return true;
    });
  }
});

test("pair process preserves expected exit one and closes foreign child channels", async () => {
  const directory = await mkdtemp(join(tmpdir(), "comparison-pair-channel-"));
  try {
    for (const [name, verdict] of [["pass", PAIR_PASS], ["refuse", PAIR_REFUSE], ["low", PAIR_LOW]]) {
      const comparator = await pairChannelFixture(directory, name, verdict);
      assert.deepEqual(await runPairComparator(comparator, "synthetic-reference", "synthetic-candidate", 2, 2), verdict);
    }
    for (const [name, options] of [["stderr", { stderr: "SYNTHETIC-CANARY" }],
      ["stdout", { prefix: "SYNTHETIC-CANARY" }], ["signal", { signal: true }],
      ["code-two", { code: 2 }], ["contradiction", { code: 0 }]]) {
      const comparator = await pairChannelFixture(directory, name, PAIR_REFUSE, options);
      await assert.rejects(runPairComparator(comparator, "synthetic-reference", "synthetic-candidate", 2, 2),
        (error) => error.message === PAIR_CLOSED_ERROR && !String(error).includes("SYNTHETIC-CANARY"));
    }
  } finally { await rm(directory, { recursive: true, force: true }); }
});

// A disposable module substitutes only the four browser/transport providers.
// Actual pixelPrecheck -> real child comparator -> executeComparison -> cleanup
// -> runComparison stays intact. This is a synthetic unit, not browser proof.
async function pairControllerFixture(directory) {
  const sourceUrl = new URL("../src/comparison_run.mjs", import.meta.url);
  let source = await readFile(sourceUrl, "utf8");
  for (const [declaration, name] of [["export async function ", "launchSide"],
    ["export async function ", "openFolder"], ["async function ", "metadata"], ["async function ", "capture"]]) {
    const old = declaration + name + "(";
    assert.equal(source.split(old).length, 2, `one actual ${name} provider`);
    source = source.replace(old, declaration + "unusedPairProvider_" + name + "(");
  }
  source = source.replace(/from "(\.[^"]+)"/g,
    (_match, name) => 'from "' + new URL(name, sourceUrl).href + '"');
  source += `\nimport fixtureVM from "node:vm";
    export const pairFixtureState = { closed: [], opened: [], captures: 0, openedDirectories: [], owners: 0, seeks: [] };\n` +
    `const fixtureStock = ${JSON.stringify(stockState)};\n` +
    `const fixtureReference = ${JSON.stringify(referenceState)};\n` +
    `async function launchSide(side, context) { const owner = ++pairFixtureState.owners;
      const state = context.scalarReferenceVariant === "reference" ? fixtureReference : fixtureStock;
      let index = 0, sequence = 1, refused = false;
      const image = { frame: 0 };
      const viewport = { paintedImage: image, cell: 0, loadToken: 5 };
      const count = pairFixtureState.midpoint === "single" ? 1
        : pairFixtureState.midpoint === "different-count" && side === "cornerstone" ? 5 : 4;
      function show(target) {
        pairFixtureState.seeks.push([side, target]);
        index = target;
        if (side === "cornerstone") {
          if (pairFixtureState.midpoint === "different-frame") image.frame = 1;
          if (pairFixtureState.midpoint === "selected-refusal") refused = true;
          if (pairFixtureState.midpoint === "different-generation") actor.generation++;
          if (pairFixtureState.midpoint === "stale-commit") return;
        }
        if (side === "ocelli") {
          if (pairFixtureState.midpoint === "unpainted-target") viewport.paintedImage = {};
          if (pairFixtureState.midpoint === "changed-load-owner") viewport.loadToken++;
        }
        sequence++;
      }
      const actor = { side, context, generation: 0, owner,
      page: {
        evaluate: async (fn, arg) => {
          if (fn.name === "readCalibrationFrame" || fn.name === "navigateCalibrationFrame") {
            const snap = { index, count, generation: actor.generation, refused, blank: false,
              frame: image.frame, ready: !refused, commitSequence: sequence };
            return fixtureVM.runInNewContext("(" + fn.toString() + ")(arg)", {
              arg,
              window: { __comparison: snap, __bench: { calibrationFrame: () => snap,
                seekCalibrationFrame: show }, seriesOf: () => ({ images: { length: count } }),
                showIndex: (_vp, target) => show(target) },
              activeViewport: () => viewport,
              document: { querySelector: (selector) => selector.endsWith(".stage") ? {} : null },
              currentImage: () => image,
            });
          }
          if (pairFixtureState.refuseCommitted && actor.generation) throw Error("SYNTHETIC-CANARY");
          return { refused: Boolean(actor.generation && pairFixtureState.refuseDirectory === actor.directory),
            snapshot: actor.generation ? { index, commitSequence: sequence, generation: actor.generation, blank: false }
              : { index: -1, commitSequence: 0, generation: 0, blank: true },
            state: actor.generation ? state : { ...state, phase: "ready", current: null } };
        },
        waitForFunction: async (fn, arg) => {
          const result = await actor.page.evaluate(fn, arg);
          if (!result) throw Error("synthetic calibration target did not paint");
          return { jsonValue: async () => result, dispose: async () => {} };
        },
      },
      captured: () => {
        if (side === "cornerstone" && pairFixtureState.midpoint === "frame-lost-after-capture") image.frame++;
        if (side === "ocelli" && pairFixtureState.midpoint === "changed-cell-after-capture") viewport.cell++;
        sequence++;
      },
      close: async () => { pairFixtureState.closed.push(side); context.actors.delete(actor); } };
      context.actors.add(actor); return actor; }\n` +
    `async function openFolder(actor, directory) {
      if (pairFixtureState.midpoint === "console-boundary" && actor.side === "cornerstone") throw consoleBoundaryRefusal();
      actor.generation += 1;
      actor.directory = directory;
      pairFixtureState.opened.push(actor.side); pairFixtureState.openedDirectories.push([actor.owner, directory]); }\n` +
    `async function metadata() { return { version: "synthetic-browser", renderer: "synthetic-renderer", defaults: {} }; }\n` +
    `async function capture(actor) { pairFixtureState.captures += 1; actor.captured();
      const values = actor.side === "ocelli" ? [65,97,129,161] : [64,96,128,160];
      return { width: 2, height: 2, name: "SYNTHETIC", size: 16, rgba_base64: Buffer.from(values.flatMap(value => [value,value,value,255])).toString("base64") }; }\n`;
  const path = join(directory, "comparison-pair-controller.mjs"); await writeFile(path, source);
  return import(pathToFileURL(path).href);
}

test("pair process actual controller retains refusal report, no timings, and cleanup", async () => {
  const directory = await mkdtemp(join(tmpdir(), "comparison-pair-controller-"));
  try {
    const comparator = await pairChannelFixture(directory, "comparator", PAIR_REFUSE);
    const controller = await pairControllerFixture(directory);
    let trials = 0, infrastructureClosed = 0;
    const result = await controller.runComparison({ pseudo: directory, out: join(directory, "out"), build: false }, {
      prepare: async () => ({ denySet: {}, selections: { "pseudo-ct": { state: "selected", count: 4 } },
        directories: { "pseudo-ct": directory }, identity: "a".repeat(64) }),
      build: async () => fixtureScalarBuild({ comparator, close: async () => { infrastructureClosed += 1; } }),
      exclusive: async () => {}, measure: async () => { trials += 1; throw new Error("timings must not start"); },
    });
    assert.equal(result.state, "refused_pixels"); assert.deepEqual(result.record.pair_verdict, PAIR_REFUSE);
    assert.deepEqual(result.record.metrics, {}); assert.equal(trials, 0); assert.equal(infrastructureClosed, 1);
    assert.deepEqual(controller.pairFixtureState.closed.sort(), ["cornerstone", "ocelli"]);
    assert.deepEqual(controller.pairFixtureState.opened, ["ocelli", "cornerstone"]);
    const record = JSON.parse(await readFile(join(directory, "out", "comparison.json"), "utf8"));
    assert.equal(record.state, "refused_pixels"); assert.deepEqual(record.pair_verdict, PAIR_REFUSE);
    assert.equal(Object.keys(record.metrics).length, 0);
    assert.match(await readFile(join(directory, "out", "comparison.txt"), "utf8"), /refused_pixels/);
    await assert.rejects(readFile(join(directory, "out", "lock")), { code: "ENOENT" });
  } finally { await rm(directory, { recursive: true, force: true }); }
});

test("executeComparison rejects mixed programmatic variant combinations", async () => {
  const calls = [];
  const recording = new Proxy({}, { get(_target, key) { calls.push(key); return () => {}; } });
  await assert.rejects(runComparison({ pseudo: "/synthetic-control", variant: "reference", colourCase: "rgb8", build: false }, recording), /programmatic comparison variant refuses/);
  await assert.rejects(runComparison({ pseudo: "/synthetic-control", variant: "Reference", build: false }, recording), /programmatic comparison variant must be exactly stock or reference/);
  await assert.rejects(runComparison({ pseudo: "/synthetic-control", variant: "", build: false }, recording), /programmatic comparison variant must be exactly stock or reference/);
  for (const mode of [{ video: true }, { syntheticMemory: true }]) {
    await assert.rejects(runComparison({ ...mode, variant: "stock" }, recording), /programmatic comparison variant refuses/);
  }
  assert.deepEqual(calls, []);
});


test("programmatic input class refuses before input, output and services", async () => {
  const dir = await mkdtemp(join(tmpdir(), "comparison-class-entry-"));
  try {
    const out = join(dir, "untouched");
    await mkdir(out);
    await writeFile(join(out, "comparison.json"), "prior\n");
    const calls = [];
    const services = new Proxy({}, { get(_target, key) { calls.push(key); return () => {}; } });
    const operator = { inputClass: "operator-study" };
    const early = [
      [{ inputClass: "SYNTHETIC-ARGUMENT-CANARY" }, "programmatic comparison input class must be exactly synthetic-controlled or operator-study"],
      [{ inputClass: "synthetic-controlled", colourCase: "rgb8" }, "programmatic comparison input class refuses the supplemental colour case mode"],
      [{ inputClass: "synthetic-controlled", video: true }, "programmatic comparison input class refuses video and synthetic memory"],
      [{ inputClass: "synthetic-controlled", syntheticMemory: true }, "programmatic comparison input class refuses video and synthetic memory"],
      [operator, "programmatic comparison input class operator-study names the selected-reference route and needs the reference variant"],
      [{ ...operator, variant: "stock" }, "programmatic comparison input class operator-study names the selected-reference route and needs the reference variant"],
      [{ ...operator, variant: "reference", software: true }, "programmatic comparison input class operator-study refuses a software renderer declaration"],
      [{ publish: true, build: false }, "publication refuses a pre-existing comparison build"],
      [{ publish: true, colourCase: "rgb8" }, "publication refuses the supplemental colour case mode"],
      [{ publish: true }, "publication needs a declared input class, because the published page states the class its observation was"],
    ];
    for (const [options, message] of early) {
      await assert.rejects(runComparison({ pseudo: join(dir, "missing"), out, ...options }, services),
        { message, safeMessage: message, exitCode: 2 });
    }
    await assert.rejects(runComparison({ ...operator, variant: "reference", environment: {}, out }, services),
      { message: "--compare-cornerstone needs --pseudo or OCELLI_PSEUDO_DIR", exitCode: 2 });
    assert.deepEqual(calls, []);
    assert.deepEqual(await readdir(out), ["comparison.json"]);
    assert.equal(await readFile(join(out, "comparison.json"), "utf8"), "prior\n");
  } finally { await rm(dir, { recursive: true, force: true }); }
});

test("scalar path reads scalarReferenceState only on cornerstone actor", async () => {
  const dir = await mkdtemp(join(tmpdir(), "comparison-scalar-route-"));
  const sourceUrl = new URL("../src/comparison_run.mjs", import.meta.url);
  const route = { route_version: "f273-reference-v1", installed: true, requested_target: "Float32Array", requested_pre_scale: false };
  const current = { dtype: "Float32Array", rows: 4, columns: 4, byte_size: 64, components: 1, applied_count: 1, success: true, image_flags: { enabled: true, scaled: true }, frame_flags: { enabled: true, scaled: true }, storage: "unobserved" };
  const fixture = { invalid: false, scalarAsks: { ocelli: 0, cornerstone: 0 }, recreated: [] };
  try {
    fixture.launchSide = async (side, context) => {
      const actor = { side, ready: 1,
        context: context,
        committed: false,
        page: {
          evaluate: async (fn) => {
            const text = String(fn);
            if (text.includes("scalarReferenceState")) {
              fixture.scalarAsks[side] += 1;
              if (side !== "cornerstone") throw new Error("the scalar accessor reached the " + side + " actor");
              const snapshot = actor.committed ? { index: 0, generation: 2, commitSequence: 2, blank: false }
                : { index: -1, generation: 0, commitSequence: 0, blank: true };
              const state = { phase: actor.committed ? "committed" : "ready", installed_route: route,
                current: actor.committed ? current : null };
              // The next open has replaced the visible sentence. The
              // previous generation's selected refusal remains actor-owned.
              const status = { textContent: "1 series.", hasAttribute: name =>
                name === "data-reference-refused" && fixture.invalid && actor.committed };
              return vm.runInNewContext(`(${text})()`, {
                window: { __bench: { snapshot: () => snapshot, scalarReferenceState: () => state } },
                document: { getElementById: () => status },
              });
            }
            return 5;
          },
          close: async () => {},
        },
        newPage: async () => {
          fixture.recreated.push(side);
          if (fixture.recreateRefusal && side === "cornerstone") throw fixture.recreateRefusal();
          actor.committed = false;
          return actor.page;
        },
        close: async () => { context.actors.delete(actor); } };
      context.actors.add(actor);
      return actor;
    };
    fixture.openFolder = async (actor) => {
      actor.committed = true;
      return { open: 1, first_image: 1 };
    };
    globalThis.__scalarRouteFixture = fixture;
    let source = await readFile(sourceUrl, "utf8");
    for (const name of ["launchSide", "openFolder"]) {
      const declaration = "export async function " + name + "(";
      assert.equal(source.split(declaration).length, 2);
      source = source.replace(declaration, "export async function unusedTransport_" + name + "(");
    }
    source = source.replace(/from "(\.[^"]+)"/g, (_match, name) => 'from "' + new URL(name, sourceUrl).href + '"');
    source += "\nconst { launchSide, openFolder } = globalThis.__scalarRouteFixture;\nexport { consoleBoundaryRefusal };\n";
    const path = join(dir, "controller.mjs");
    await writeFile(path, source);
    const { measureAll, consoleBoundaryRefusal } = await import(pathToFileURL(path).href);
    const definition = { metrics: [
      { id: "page_ready", n: 2, workloads: ["synthetic-ct"], cold: { state: "yes" }, warm: { state: "unavailable" } },
      { id: "open", n: 2, workloads: ["synthetic-ct"], cold: { state: "yes" }, warm: { state: "yes" } },
      { id: "window_change", n: 2, workloads: ["synthetic-ct"], cold: { state: "unavailable" }, warm: { state: "yes" } }] };
    const inputs = { selections: {}, directories: { "synthetic-ct": join(dir, "synthetic-ct") } };
    const context = { actors: new Set(), scalarReferenceVariant: "reference", routeObservations: [] };
    await measureAll(context, inputs, definition);
    assert.equal(fixture.scalarAsks.ocelli, 0, "the ocelli side is never asked for scalar state");
    assert.equal(fixture.scalarAsks.cornerstone, definition.metrics.reduce((sum, metric) => sum + metric.n * ['cold', 'warm'].filter((condition) => metric[condition]?.state === 'yes').length, 0), "cornerstone is asked exactly once per cornerstone trial of each metric");
    assert.equal(context.routeObservations.length, definition.metrics.reduce((sum, metric) => sum + metric.n * ['cold', 'warm'].filter((condition) => metric[condition]?.state === 'yes').length, 0));
    for (const row of context.routeObservations) {
      assert.ok(Object.isFrozen(row), "each route observation row is frozen");
      assert.deepEqual(Object.keys(row).sort(), ["condition", "metric", "reference_state", "side", "trial_index", "workload"]);
      assert.equal(row.side, "cornerstone");
      assert.ok(Number.isInteger(row.trial_index));
      assert.deepEqual(row.reference_state.installed_route, route);
      if (row.metric === "page_ready") assert.equal(row.reference_state.current, null);
      else assert.deepEqual(row.reference_state.current, current);
    }
    fixture.invalid = true;
    const beforeRefusal = fixture.scalarAsks.cornerstone;
    const refusalContext = { actors: new Set(), scalarReferenceVariant: "reference", routeObservations: [] };
    await assert.rejects(
      measureAll(refusalContext, inputs, definition),
      (error) => /selected scalar reference route/u.test(String(error?.message)) && error?.cause?.exitCode === 2,
      "the validator refused the invalid reference state with its fixed exit-2 message",
    );
    assert.equal(fixture.scalarAsks.cornerstone - beforeRefusal, 3, "two ready trials and the first refused committed trial only");
    assert.equal(refusalContext.actors.size, 0);
    assert.equal(refusalContext.routeObservations.length, 2);

    fixture.invalid = false;
    fixture.recreateRefusal = consoleBoundaryRefusal;
    fixture.recreated.length = 0;
    const boundaryContext = { actors: new Set(), scalarReferenceVariant: "reference", routeObservations: [] };
    await assert.rejects(measureAll(boundaryContext, inputs, definition), (error) =>
      error.message === "the browser console boundary was not verified in the page" && error.cause?.exitCode === 2);
    assert.deepEqual(fixture.recreated, ["cornerstone"], "no additional retained trial after console refusal");
    assert.equal(boundaryContext.actors.size, 0);
    assert.equal(boundaryContext.routeObservations.length, 4, "only preceding cold trials emitted observations");
  } finally {
    delete globalThis.__scalarRouteFixture;
    await rm(dir, { recursive: true, force: true });
  }
});

test("colour path never invokes scalar accessor", async () => {
  const dir = await mkdtemp(join(tmpdir(), "comparison-colour-route-"));
  const sourceUrl = new URL("../src/comparison_run.mjs", import.meta.url);
  const fixture = { scalarCalls: 0 };
  try {
    fixture.launchSide = async (side, context) => {
      const actor = { side, ready: 1,
        page: {
          evaluate: async (fn) => {
            if (String(fn).includes("scalarReferenceState")) {
              fixture.scalarCalls += 1;
              throw new Error("the scalar accessor was invoked on the colour path");
            }
            return 5;
          },
          close: async () => {},
        },
        newPage: async () => {},
        close: async () => { context.actors.delete(actor); } };
      context.actors.add(actor);
      return actor;
    };
    fixture.openFolder = async () => ({ open: 1, first_image: 1 });
    globalThis.__colourRouteFixture = fixture;
    let source = await readFile(sourceUrl, "utf8");
    for (const name of ["launchSide", "openFolder"]) {
      const declaration = "export async function " + name + "(";
      assert.equal(source.split(declaration).length, 2);
      source = source.replace(declaration, "export async function unusedTransport_" + name + "(");
    }
    source = source.replace(/from "(\.[^"]+)"/g, (_match, name) => 'from "' + new URL(name, sourceUrl).href + '"');
    source += "\nconst { launchSide, openFolder } = globalThis.__colourRouteFixture;\n";
    const path = join(dir, "controller.mjs");
    await writeFile(path, source);
    const { measureAll } = await import(pathToFileURL(path).href);
    const definition = { metrics: ["page_ready", "open", "window_change"].map((id) => (
      { id, n: 2, workloads: ["synthetic-ct"], cold: { state: "yes" }, warm: { state: "yes" } })) };
    const inputs = { selections: {}, directories: { "synthetic-ct": join(dir, "synthetic-ct") } };
    const context = { actors: new Set() };
    const result = await measureAll(context, inputs, definition);
    assert.ok(result && result.metrics, "the colour and subject run completed");
    for (const id of ["page_ready", "open", "window_change"]) {
      for (const condition of ["cold", "warm"]) {
        for (const side of ["ocelli", "cornerstone"]) {
          assert.equal(result.metrics[id][`${id === "page_ready" ? "synthetic-ct" : "synthetic-ct"}/${condition}`][side].state, "measured");
        }
      }
    }
    assert.equal(fixture.scalarCalls, 0, "no scalar accessor call happened");
    assert.equal(context.routeObservations, undefined);
  } finally {
    delete globalThis.__colourRouteFixture;
    await rm(dir, { recursive: true, force: true });
  }
});

test("scalar variant provenance binds the exact declared manifest to deployed bytes", async () => {
  const directory = await mkdtemp(join(tmpdir(), "comparison-variant-assets-"));
  try {
    const assetNames = ["bench.js", "wasm/codec.wasm"];
    await mkdir(join(directory, "wasm"));
    const assets = [];
    for (const name of assetNames) {
      const bytes = "synthetic artifact bytes " + name;
      await writeFile(join(directory, name), bytes);
      assets.push({ name, sha256: createHash("sha256").update(bytes).digest("hex") });
    }
    const manifestPath = join(directory, "variant-manifest.json");
    const manifest = JSON.stringify({ variant: "reference", route_version: "f273-reference-v1", assets }, null, 2) + "\n";
    await writeFile(manifestPath, manifest);
    const source = { head: "a".repeat(40), index_tree: "b".repeat(40), binary_sha256: fixtureHash, comparator_sha256: fixtureHash };
    const result = await collectProvenanceParts("reference", source, directory, assetNames);
    assert.deepEqual(result.assets, assets);
    assert.equal(result.manifest_sha256, createHash("sha256").update(manifest).digest("hex"));
    await assert.rejects(collectProvenanceParts("stock", source, directory, assetNames), /manifest or deployed assets/);
    await writeFile(join(directory, "bench.js"), "synthetic stale artifact");
    await assert.rejects(collectProvenanceParts("reference", source, directory, assetNames), /manifest or deployed assets/);
  } finally { await rm(directory, { recursive: true, force: true }); }
});

test("refused selected scalar route retains private typed report and never enters measurements", async () => {
  const directory = await mkdtemp(join(tmpdir(), "comparison-route-refusal-"));
  try {
    const controller = await pairControllerFixture(directory);
    controller.pairFixtureState.refuseCommitted = true;
    let observedVariant, enteredMeasure = false;
    const out = join(directory, "out");
    await assert.rejects(controller.runComparison({ pseudo: directory, out, build: false }, {
      prepare: async () => ({ denySet: { names: ["SYNTHETIC-CANARY"] }, selections: {},
        directories: { "pseudo-ct": directory }, identity: fixtureHash }),
      build: async (_options, _out, variant) => { observedVariant = variant; return fixtureScalarBuild(); },
      exclusive: async () => {},
      measure: async () => { enteredMeasure = true; },
    }), /selected scalar reference route/u);
    assert.equal(enteredMeasure, false);
    assert.equal(observedVariant, "stock");
    const json = await readFile(join(out, "comparison.json"), "utf8");
    const record = JSON.parse(json);
    assert.equal(record.format, "f273-comparison-v1");
    assert.equal(record.state, "refused_reference_route");
    assert.deepEqual(record.metrics, {});
    assert.deepEqual(record.route_observations, []);
    assert.equal(json.includes("SYNTHETIC-CANARY"), false);
    assert.deepEqual(controller.pairFixtureState.closed.sort(), ["cornerstone", "ocelli"]);
    await assert.rejects(readFile(join(out, "lock")), { code: "ENOENT" });
  } finally { await rm(directory, { recursive: true, force: true }); }
});

test("reference run admits all five selected workloads before measurements", async () => {
  const root = await mkdtemp(join(tmpdir(), "comparison-selected-reference-"));
  try {
    for (const mode of ["admitted", "missing-dx", "refused-full", "refused-dx", "stock"]) {
      const directory = join(root, mode);
      await mkdir(directory);
      const out = join(directory, "out");
      const comparator = await pairChannelFixture(directory, "comparator", PAIR_PASS);
      const controller = await pairControllerFixture(directory);
      const selections = Object.fromEntries(WORKLOAD_IDS.map(id => [id, { state: "selected", count: 4 }]));
      const directories = Object.fromEntries(WORKLOAD_IDS.map(id => [id, join(directory, "SYNTHETIC-DIR-" + id)]));
      const variant = mode === "stock" ? "stock" : "reference";
      if (mode === "missing-dx") selections["pseudo-dx"] = { state: "unavailable", count: 0 };
      if (mode === "refused-full") controller.pairFixtureState.refuseDirectory = directories["pseudo-full"];
      if (mode === "refused-dx") controller.pairFixtureState.refuseDirectory = directories["pseudo-dx"];
      let measured = 0;
      const operation = controller.runComparison({ pseudo: directory, out, variant }, {
        prepare: async () => ({ denySet: { paths: Object.values(directories) }, selections, directories, identity: fixtureHash }),
        build: async (_options, _out, actualVariant) => fixtureScalarBuild({ comparator }, actualVariant),
        exclusive: async () => {},
        measure: async (context) => {
          measured += 1;
          assert.equal(context.actors.size, 0, "all untimed owners closed before measurement");
          assert.equal(context.routeObservations.length, 1, "admission did not add timed observations");
          assert.equal(context.routeObservations[0].workload, variant === "stock" ? "synthetic-ct" : "pseudo-ct");
          const invalid = { state: "invalid", n: 0, reason: "synthetic measurement sentry" };
          return { metrics: { open: { "synthetic-ct/cold": { ocelli: invalid, cornerstone: invalid } } }, raw: [] };
        },
      });
      const { openedDirectories, closed } = controller.pairFixtureState;
      if (mode === "admitted" || mode === "stock") {
        assert.equal((await operation).state, "invalid");
        assert.equal(measured, 1);
      } else {
        await assert.rejects(operation, /selected scalar reference route/u);
        assert.equal(measured, 0);
        const bytes = await readFile(join(out, "comparison.json"), "utf8");
        const record = JSON.parse(bytes);
        assert.equal(record.state, "refused_reference_route");
        assert.deepEqual(record.metrics, {});
        assert.equal(bytes.includes("SYNTHETIC-DIR-"), false);
      }
      if (mode === "missing-dx") {
        assert.deepEqual(openedDirectories, []);
        assert.deepEqual(closed, []);
        assert.equal(controller.pairFixtureState.captures, 0);
      } else {
        const ct = variant === "reference" ? directories["pseudo-ct"] : directories["synthetic-ct"];
        assert.deepEqual(openedDirectories.slice(0, 2), [[1, ct], [2, ct]]);
        const others = variant === "reference" ? WORKLOAD_IDS.filter(id => id !== "pseudo-ct") : [];
        if (mode === "refused-full") others.splice(others.indexOf("pseudo-full") + 1);
        assert.deepEqual(openedDirectories.slice(2), others.map(id => [3, directories[id]]));
        const expectedOwners = others.length ? ["ocelli", "cornerstone", "cornerstone"] : ["ocelli", "cornerstone"];
        assert.deepEqual(closed, expectedOwners);
        assert.equal(controller.pairFixtureState.captures, 2, "only the unchanged CT pair captures pixels");
      }
    }
  } finally { await rm(root, { recursive: true, force: true }); }
});


test("reference calibration checks the common expanded midpoint and exact committed frame", async () => {
  const root = await mkdtemp(join(tmpdir(), "comparison-reference-midpoint-"));
  try {
    const invalid = ["different-count", "stale-commit", "unpainted-target", "different-generation",
      "different-frame", "frame-lost-after-capture", "changed-load-owner", "changed-cell-after-capture",
      "selected-refusal"];
    for (const mode of ["normal", "single", "console-boundary", ...invalid]) {
      const directory = join(root, mode);
      await mkdir(directory);
      const comparator = await pairChannelFixture(directory, "comparator", PAIR_PASS);
      const controller = await pairControllerFixture(directory);
      controller.pairFixtureState.midpoint = mode;
      const context = { actors: new Set(), scalarReferenceVariant: "reference", comparator, routeObservations: [] };
      const selections = Object.fromEntries(WORKLOAD_IDS.map(id => [id, { state: "selected", count: 3 }]));
      const directories = Object.fromEntries(WORKLOAD_IDS.map(id => [id, join(directory, id)]));
      const check = controller.pixelPrecheck(context, { selections, directories }, directory);
      if (mode === "console-boundary") {
        await assert.rejects(check, error =>
          error.message === "the browser console boundary was not verified in the page" && error.cause?.exitCode === 2);
        assert.equal(context.routeObservations.length, 0);
        assert.equal(context.actors.size, 0);
        assert.equal(controller.pairFixtureState.captures, 0);
        assert.equal(context.calibrationFrame, undefined);
        continue;
      }
      if (invalid.includes(mode)) {
        await assert.rejects(check, /selected scalar reference route/u, mode);
        await assert.rejects(readFile(join(directory, "reference.raw")), { code: "ENOENT" });
        assert.equal(context.calibrationFrame, undefined);
      } else {
        assert.equal((await check).verdict.passes, true);
        assert.deepEqual(context.calibrationFrame, {
          policy: "lower_midpoint", stack_length: mode === "single" ? 1 : 4,
          index: mode === "single" ? 0 : 1, matched: true,
        });
        assert.equal(context.routeObservations.length, 1);
        assert.deepEqual(controller.pairFixtureState.seeks, mode === "single"
          ? [] : [["ocelli", 1], ["cornerstone", 1]]);
      }
      assert.equal(context.actors.size, 0);
      assert.deepEqual(controller.pairFixtureState.openedDirectories.slice(0, 2),
        [[1, directories["pseudo-ct"]], [2, directories["pseudo-ct"]]]);
    }
  } finally { await rm(root, { recursive: true, force: true }); }
});
