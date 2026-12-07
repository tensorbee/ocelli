// F-223's equipped comparison. The pure measurement contracts live beside
// this file. Input paths and headers remain private to this run.
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { createHash } from "node:crypto";
import { createRequire } from "node:module";
import { Buffer } from "node:buffer";
import { constants, createReadStream } from "node:fs";
import { readFile, writeFile, readdir, stat, mkdir, mkdtemp, rm, copyFile, rename } from "node:fs/promises";
import os from "node:os";
import { join, resolve, relative, sep } from "node:path";
import { performance } from "node:perf_hooks";
import { pathToFileURL } from "node:url";
import { repoPath, benchPath } from "./paths.mjs";
import { hostClass } from "./hostclass.mjs";
import { ensureReleaseBinary, ensureWorkloads, startViewer, stopViewer, reportedBuild, SERVER_PERMITS } from "./viewer_work.mjs";
import { readColourComparisonInput, measureColourComparison } from "./comparison_colour.mjs";
import { collectMemoryPairs, renderMemorySummary, MEMORY_MARKER_POINTS, qualifyMemoryWitness, qualifyMemoryScroll } from "./comparison_memory.mjs";
import {
  buildVideoComparisonPage,
  collectPreparedVideoComparison,
  loadVideoComparison,
  readVideoComparisonInput,
  renderVideoSummary,
} from "./comparison_video.mjs";
import { VIDEO_WORKLOAD_IDS } from "./video_playback_fixture.mjs";
import { ARCHITECTURE, INPUT_CLASSES, NOT_SHOWN, FOOTPRINT_PERIOD, SIDES, WORKLOAD_IDS, SESSION_WORKLOAD, loadComparison, trialOrder, summarise, parseProcessTree, parseFootprint, memoryFigures, cpuFigure, selectWorkloads, inputIdentity, scanForDenied, scanRecordForDenied, publishedRecord, renderSummary, renderReport, otherBrowserJobs, recordCondition, SCALAR_COMPARISON_FORMAT, validateScalarComparisonRecord, validateScalarReferenceState } from "./comparison.mjs";

const exec = promisify(execFile);
const oracleRequire = createRequire(pathToFileURL(repoPath("tools", "oracle", "package.json")));
const pause = (ms) => new Promise((done) => setTimeout(done, ms));
const epochNow = () => performance.timeOrigin + performance.now();
const WINDOW = { center: 40, width: 400, function: "LINEAR" };
const CPU_BASELINE_ATTEMPTS = 3;
const RUN_REFUSALS = {
  environment_mismatch: { message: "the two browsers reported different versions or renderers", exitCode: 2 },
  software_after_headed: { message: "the browser still reports SwiftShader, pass --software only to record that renderer", exitCode: 2 },
  reference_route: { message: "the selected scalar reference route did not establish the required displayed image", exitCode: 2 },
  invalid_publication: { message: "publication refuses invalid comparison metrics", exitCode: 1 },
};
const DENIED_TAGS = {
  names: ["x00100010", "x00080090"], ids: ["x00100020", "x00080050"],
  dates: ["x00100030", "x00080020", "x00080021", "x00080022"],
  institutions: ["x00080080"], uids: ["x0020000d", "x0020000e", "x00080018"],
};

const COMPARISON_FAILURE = Symbol("comparison refusal");
const SCALAR_ROUTE_FAILURE = Symbol("scalar reference route refusal");
const CONSOLE_BOUNDARY_FAILURE = Symbol("console boundary refusal");
const variantRoutes = { stock: "stock-5.8.2", reference: "f273-reference-v1" };
function comparisonFailure(exitCode) { return { marker: COMPARISON_FAILURE, exitCode }; }

function isTrialRefusal(error) {
  return error?.cause?.route === SCALAR_ROUTE_FAILURE || error?.cause?.route === CONSOLE_BOUNDARY_FAILURE;
}

/** Cross-context page-ready endpoints share the host's epoch-mapped clock. */
export function readyDuration(startEpoch, endClock) {
  if (!Number.isFinite(startEpoch) || !Number.isFinite(endClock?.timeOrigin) || !Number.isFinite(endClock?.now)) throw new Error("page-ready clock was not observed", { cause: comparisonFailure(2) });
  const elapsed = endClock.timeOrigin + endClock.now - startEpoch;
  if (elapsed < 0) throw new Error("page-ready clocks do not share the measured interval", { cause: comparisonFailure(2) });
  return Math.round(elapsed * 10000) / 10000;
}

export async function listInputFiles(root) {
  const paths = [];
  async function walk(dir) {
    for (const entry of (await readdir(dir, { withFileTypes: true })).sort((a, b) => a.name.localeCompare(b.name))) {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) await walk(path);
      else if (entry.isFile()) paths.push(path);
    }
  }
  try { await walk(root); } catch { throw new Error("--pseudo needs a readable local directory", { cause: comparisonFailure(2) }); }
  return paths;
}

/** Header values are used for selection and the deny set, never a report. */
export async function readHeaders(paths, source, root, parser, denySet, digests = null) {
  const headers = [];
  for (const path of paths) {
    let bytes;
    try { bytes = await readFile(path); } catch { throw new Error("a comparison input could not be read", { cause: comparisonFailure(2) }); }
    if (source === "pseudo") {
      for (const component of relative(root, path).split(sep)) if (component) denySet.paths.push(component);
    }
    const digest = createHash("sha256").update(bytes).digest("hex");
    if (digests) digests.push(digest);
    if (bytes.length < 132 || bytes.toString("ascii", 128, 132) !== "DICM") continue;
    let data;
    try { data = parser.parseDicom(new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength), { untilTag: "x7fe00010" }); }
    catch { throw new Error("a comparison Part 10 header could not be parsed", { cause: comparisonFailure(2) }); }
    const string = (tag) => data.string(tag)?.trim() || "";
    if (source === "pseudo") for (const [kind, tags] of Object.entries(DENIED_TAGS)) {
      for (const tag of tags) { const value = string(tag); if (value) denySet[kind].push(value); }
    }
    const rows = data.uint16("x00280010"), columns = data.uint16("x00280011");
    if (!rows || !columns) continue;
    headers.push({ path, source, digest, seriesUid: string("x0020000e"), modality: string("x00080060"), rows, columns, photometric: string("x00280004"), hasWindowCenter: Boolean(string("x00281050")), hasWindowWidth: Boolean(string("x00281051")) });
  }
  return headers;
}

export async function prepareInputs(pseudo, temp, parser, includeSynthetic = true) {
  let info;
  try { info = await stat(pseudo); } catch { throw new Error("--pseudo needs a readable local directory", { cause: comparisonFailure(2) }); }
  if (!info.isDirectory()) throw new Error("--pseudo needs a readable local directory", { cause: comparisonFailure(2) });
  const denySet = { names: [], ids: [], dates: [], institutions: [], uids: [], paths: [] };
  const pseudoFiles = await listInputFiles(pseudo), digests = [];
  const pseudoHeaders = await readHeaders(pseudoFiles, "pseudo", pseudo, parser, denySet, digests);
  if (!pseudoHeaders.length) throw new Error("--pseudo contains no usable Part 10 image", { cause: comparisonFailure(2) });
  const synthetic = [];
  if (includeSynthetic) {
    const generated = await ensureWorkloads(join(temp, "synthetic"));
    for (const dir of [generated.ctDir, generated.dxDir]) synthetic.push(...await readHeaders(await listInputFiles(dir), "synthetic", dir, parser, denySet));
  }
  const selections = selectWorkloads([...synthetic, ...pseudoHeaders]);
  const directories = {};
  for (const id of WORKLOAD_IDS) {
    const selected = selections[id];
    if (selected.state !== "selected") continue;
    if (id === "pseudo-full") { directories[id] = pseudo; continue; }
    const dir = join(temp, id); await mkdir(dir);
    for (let index = 0; index < selected.files.length; index += 1) {
      // Neutral regular files preserve order and work with actual directory
      // uploads. FICLONE attempts CoW, with ordinary copying as its fallback.
      await copyFile(selected.files[index], join(dir, `${String(index).padStart(6, "0")}.dcm`), constants.COPYFILE_FICLONE);
    }
    directories[id] = dir;
  }
  return { denySet, selections, directories, identity: inputIdentity(digests), submitted_file_count: pseudoFiles.length };
}

export function safeOutputs(record, denySet) {
  if (scanRecordForDenied(record, denySet).length) throw new Error("comparison output contains a denied input value", { cause: comparisonFailure(2) });
  const json = JSON.stringify(record, null, 2) + "\n";
  const text = renderReport(record);
  if (scanForDenied(json, denySet).length || scanForDenied(text, denySet).length) throw new Error("comparison output contains a denied input value", { cause: comparisonFailure(2) });
  return { json, text };
}

/** Supplemental records keep the same deny checks and add an exact-byte
 * content digest. Public selector constants are excluded at input selection. */
export function safeColourOutputs(record, text, denySet) {
  const json = JSON.stringify(record, null, 2) + "\n";
  if (scanRecordForDenied(record, denySet).length || scanForDenied(json, denySet).length || scanForDenied(text, denySet).length) throw new Error("comparison output contains a denied input value", { cause: comparisonFailure(2) });
  const digest = createHash("sha256").update(json).digest("hex");
  if (scanForDenied(digest, denySet).length) throw new Error("comparison digest contains a denied input value", { cause: comparisonFailure(2) });
  return { json, text, digest };
}

/** The video record keeps the same deny checks over its own summary text.
 * The image renderer consumes the image record's metrics schema, so the
 * video pair is validated against renderVideoSummary's own output and the
 * video tables survive into the published text. */
export function safeVideoOutputs(record, text, denySet) {
  const json = JSON.stringify(record, null, 2) + "\n";
  if (scanRecordForDenied(record, denySet).length || scanForDenied(json, denySet).length || scanForDenied(text, denySet).length) throw new Error("comparison output contains a denied input value", { cause: comparisonFailure(2) });
  return { json, text };
}

/** Both files are validated before either target is changed. Roll back a
 * partial replacement if the second rename fails. No raw input survives. */
export async function writePair(jsonPath, markdownPath, json, markdown) {
  const paths = [jsonPath, markdownPath], bodies = [json, markdown], old = [];
  for (const path of paths) { try { old.push(await readFile(path)); } catch (error) { if (error.code !== "ENOENT") throw error; old.push(null); } }
  try {
    for (let i = 0; i < paths.length; i += 1) await writeFile(`${paths[i]}.next`, bodies[i]);
    for (const path of paths) await rename(`${path}.next`, path);
  } catch {
    for (let i = 0; i < paths.length; i += 1) {
      if (old[i] === null) await rm(paths[i], { force: true }); else await writeFile(paths[i], old[i]);
    }
    throw new Error("comparison pair could not be replaced together", { cause: comparisonFailure(2) });
  } finally { for (const path of paths) await rm(`${path}.next`, { force: true }); }
}

function cpuSeconds(text) {
  const parts = text.split(":").map(Number);
  if (parts.length < 2 || parts.length > 3 || parts.some((p) => !Number.isFinite(p) || p < 0)) throw new Error("a process CPU counter was invalid", { cause: comparisonFailure(1) });
  return parts.reduce((seconds, part) => seconds * 60 + part, 0);
}

async function browserProcessInfo(browser) {
  const session = await browser.newBrowserCDPSession();
  try { return (await session.send("SystemInfo.getProcessInfo")).processInfo; }
  finally { await session.detach(); }
}

function rootOf(processes) {
  const root = processes.find((process) => process.type === "browser")?.id;
  if (!Number.isSafeInteger(root)) throw new Error("the browser process inventory has no root", { cause: comparisonFailure(1) });
  return root;
}

/** The Chrome root browser process id, found the way processInventory finds
 * it. A measurement session resolves it once and hands it to its RSS
 * collector as the pid every sample's read must still report. */
export async function browserRootPid(browser) {
  return rootOf(await browserProcessInfo(browser));
}

export async function processInventory(browser, nativePid = null) {
  const processes = await browserProcessInfo(browser);
  const root = rootOf(processes);
  const { stdout } = await exec("ps", ["-A", "-o", "pid=,ppid="]);
  const pids = parseProcessTree(stdout, root);
  for (const process of processes) pids.add(process.id);
  if (nativePid !== null) pids.add(nativePid);
  return pids;
}

async function cpuSnapshot(pids) {
  const { stdout } = await exec("ps", ["-A", "-o", "pid=,time="]);
  const found = new Map();
  for (const line of stdout.split("\n")) {
    const match = /^\s*(\d+)\s+(\S+)\s*$/.exec(line);
    if (match && pids.has(Number(match[1]))) found.set(Number(match[1]), cpuSeconds(match[2]));
  }
  if (found.size !== pids.size) throw new Error("a process exited during CPU collection", { cause: comparisonFailure(1) });
  return found;
}

// Establish a coherent baseline before navigation or sampling starts. A
// missing PID retries both inventory and counters, at most three total attempts. No
// action, end snapshot or measured trial is repeated to obtain a value.
async function cpuBaseline(browser, nativePid) {
  let attempts = 0;
  for (;;) {
    try { return await cpuSnapshot(await processInventory(browser, nativePid)); }
    catch (error) {
      attempts += 1;
      if (attempts >= CPU_BASELINE_ATTEMPTS || error.cause?.marker !== COMPARISON_FAILURE ||
          error.message !== "a process exited during CPU collection") throw error;
    }
  }
}

export function startProcessSampler(browser, nativePid = null, infrastructurePid = process.pid) {
  let stopped = false, failure = null;
  const samples = [], infrastructure = [], sampleTimes = [], sampleStarts = [], inventories = [];
  const started = performance.now();
  const running = (async () => {
    while (!stopped) {
      let stage = "inventory";
      const sampleStarted = performance.now() - started;
      try {
        const pids = await processInventory(browser, nativePid);
        const args = ["-f", "bytes", ...[...pids].flatMap((pid) => ["-p", String(pid)])];
        stage = "product-tool";
        const { stdout } = await exec("/usr/bin/footprint", args, { maxBuffer: 16 * 1024 * 1024 });
        stage = "product-parse";
        const figures = parseFootprint(stdout);
        stage = "product-coverage";
        if ([...pids].some((pid) => !figures.has(pid))) throw new Error("a footprint sample omitted a product process", { cause: comparisonFailure(1) });
        stage = "product-values";
        if ([...figures.values()].some(({ footprint, peak }) => !Number.isFinite(footprint) || footprint <= 0 || !Number.isFinite(peak) || peak < footprint)) throw new Error("a footprint sample did not observe positive product memory and its peak", { cause: comparisonFailure(1) });
        samples.push(figures); sampleStarts.push(sampleStarted);
        sampleTimes.push(performance.now() - started); inventories.push([...pids]);
        stage = "infrastructure-tool";
        const infra = await exec("/usr/bin/footprint", ["-f", "bytes", "-p", String(infrastructurePid)], { maxBuffer: 4 * 1024 * 1024 });
        stage = "infrastructure-parse";
        infrastructure.push([...parseFootprint(infra.stdout)]);
      } catch (error) {
        const categories = {
          EPERM: "permission", EACCES: "permission", ENOENT: "tool-missing",
          ERR_CHILD_PROCESS_STDIO_MAXBUFFER: "output-limit",
        };
        const code = error?.code;
        const category = typeof code === "string" && Object.hasOwn(categories, code)
          ? categories[code] : Number.isInteger(code) ? "numeric-code"
            : error?.killed === true ? "killed"
              : error?.cause?.marker === COMPARISON_FAILURE ? "comparison-refusal"
                : "unclassified";
        // Foreign tool errors can carry command arguments and stderr. Only
        // these closed labels cross the existing comparison-error boundary.
        failure = `process memory collection failed [stage=${stage},category=${category}]`;
        break;
      }
      await pause(FOOTPRINT_PERIOD);
    }
  })();
  return {
    now: () => performance.now() - started,
    async sampleAfter(at) {
      if (!Number.isFinite(at) || at < 0) throw new Error("the memory phase has an invalid sample clock", { cause: comparisonFailure(1) });
      while (!sampleStarts.some(time => time >= at)) {
        if (failure || stopped) throw new Error(failure || "the memory phase did not obtain a product sample", { cause: comparisonFailure(1) });
        await pause(25);
      }
    },
    async stop() {
      stopped = true; await running;
      if (failure || !samples.length) throw new Error(failure || "no process memory sample was observed", { cause: comparisonFailure(1) });
      return { figures: memoryFigures(samples), samples: samples.map((sample) => [...sample]),
        sample_times_ms: sampleTimes, sample_start_times_ms: sampleStarts, inventories, infrastructure };
    },
  };
}

// Runs before the product page. Its only product intervention is observation
// of the actual visible-canvas commit and the series status endpoint.
function observeOcelli() {
  const state = { generation: 0, openedAt: null, committedAt: null, commitSequence: 0, index: -1, blank: true };
  window.__comparison = state;
  const put = CanvasRenderingContext2D.prototype.putImageData;
  CanvasRenderingContext2D.prototype.putImageData = function (...args) {
    const result = put.apply(this, args);
    if (this.canvas.matches(".cell.active canvas.view")) {
      state.committedAt = performance.now();
      state.commitSequence += 1;
      state.blank = false;
      try { state.index = activeViewport().viewIndex; } catch { state.index = -1; }
    }
    return result;
  };
  document.addEventListener("change", (event) => {
    if (event.target?.id === "folder") {
      state.generation += 1;
      state.openedAt = null;
      state.committedAt = null;
      state.blank = true;
    }
  }, true);
  document.addEventListener("DOMContentLoaded", () => {
    const status = document.getElementById("status");
    new MutationObserver(() => {
      if (state.generation && state.openedAt === null && /\d+ series\./.test(status.textContent || "")) state.openedAt = performance.now();
    }).observe(status, { childList: true, characterData: true, subtree: true });
  });
}

// Observe the first rAF after the actual source events inside each page.
// Controller round trips therefore cannot add an extra frame to a duration.



function installConsoleBoundary() {
  // Self-contained page-realm init. No free or imported variables in this body.
  const methods = ["log", "info", "debug", "warn", "error", "trace", "dir", "dirxml", "table", "assert", "group", "groupCollapsed"];
  const noop = () => {};
  for (const method of methods) {
    Object.defineProperty(console, method, { value: noop, writable: true, configurable: true, enumerable: true });
  }
  Object.defineProperty(console, "__benchConsoleBoundary", {
    configurable: false,
    enumerable: false,
    get() {
      for (const method of methods) {
        if (console[method] !== noop) return false;
      }
      return true;
    },
  });
}

function consoleBoundaryRefusal() {
  return new Error("the browser console boundary was not verified in the page", {
    cause: { ...comparisonFailure(2), route: CONSOLE_BOUNDARY_FAILURE },
  });
}

async function requireConsoleBoundary(actor) {
  let verified;
  try {
    verified = await actor.page.evaluate(() => window.console.__benchConsoleBoundary === true);
  } catch {
    verified = false;
  }
  if (verified !== true) {
    throw consoleBoundaryRefusal();
  }
}
function observeEndpoints(side) {
  const clock = { ready: null, openedSource: null, openedGeneration: null, openRafAt: null, commits: [] };
  window.__comparisonClock = clock;
  window.addEventListener("load", async () => {
    if (side === "cornerstone") await window.__bench.ready();
    else while (!document.getElementById("folder") || document.getElementById("folder").disabled) await new Promise(requestAnimationFrame);
    requestAnimationFrame(() => { clock.ready = { timeOrigin: performance.timeOrigin, now: performance.now() }; });
  });
  let lastCommit = 0;
  function frame() {
    const state = side === "ocelli" ? window.__comparison : window.__bench?.snapshot();
    const now = performance.now();
    if (Number.isFinite(state?.openedAt) && state.openedAt > 0 && (state.openedAt !== clock.openedSource || state.generation !== clock.openedGeneration)) {
      clock.openedSource = state.openedAt; clock.openedGeneration = state.generation; clock.openRafAt = now;
    }
    if (state?.commitSequence > lastCommit && Number.isFinite(state.committedAt)) {
      lastCommit = state.commitSequence;
      clock.commits.push({ sequence: lastCommit, source: state.committedAt, now, index: state.index, generation: state.generation });
    }
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
}

async function browserRenderer(page) {
  return page.evaluate(() => {
    const canvas = document.createElement("canvas");
    const gl = canvas.getContext("webgl2") || canvas.getContext("webgl");
    const extension = gl?.getExtension("WEBGL_debug_renderer_info");
    return extension ? gl.getParameter(extension.UNMASKED_RENDERER_WEBGL) : null;
  });
}

export async function launchSide(side, context, navigate = true) {
  if (context.interrupted) throw new Error("comparison interrupted", { cause: comparisonFailure(130) });
  const started = epochNow();
  let server = null, browser = null, actor = null;
  try {
    let nativeBudgetBytes = null;
    if (side === "ocelli") {
      const caseMiB = context.colourCase?.serverCacheMiB;
      server = await startViewer(context.binary, { OCELLI_CACHE_MIB: caseMiB ? String(caseMiB) : undefined });
      const held = await fetch(`${server.url}held`).then((response) => response.json());
      nativeBudgetBytes = held.budget;
      if (!Number.isSafeInteger(nativeBudgetBytes) || nativeBudgetBytes <= 0 || (caseMiB && nativeBudgetBytes !== caseMiB * 1024 * 1024)) throw new Error("the native viewer did not report the declared cache budget", { cause: comparisonFailure(2) });
    }
    browser = await context.chromium.launch({ channel: "chromium", headless: !context.headed, args: ["--force-device-scale-factor=1"] });
    actor = { side, browser, server, started, context, nativeBudgetBytes, page: null };
    actor.newPage = async (load = true) => {
      // browser.newPage owns a fresh context. Retain the browser/server,
      // never the previous trial's page and its per-page resources.
      if (actor.page) await actor.page.close();
      const page = await browser.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 });
      page.setDefaultTimeout(120000);
      if (!context.syntheticMemory) {
        try { await page.addInitScript(installConsoleBoundary); }
        catch {
          await actor.close().catch(() => {});
          throw consoleBoundaryRefusal();
        }
      }
      if (side === "ocelli") await page.addInitScript(observeOcelli);
      await page.addInitScript(observeEndpoints, side);
      actor.page = page;
      actor.navigate = async () => {
        const gotoStart = epochNow();
        await page.goto(side === "ocelli" ? server.url : `${context.origin}/bench.html`);
        await page.waitForFunction(() => window.__comparisonClock.ready !== null);
        const end = await page.evaluate(() => window.__comparisonClock.ready);
        actor.ready = readyDuration(side === "ocelli" && actor.ready === undefined ? actor.started : gotoStart, end);
        if (!context.syntheticMemory) await requireConsoleBoundary(actor);
      };
      if (load) await actor.navigate();
      return page;
    };
    let closing = null;
    actor.close = () => {
      closing ||= (async () => {
        try { await browser.close(); }
        finally { try { if (server) await stopViewer(server.child); } finally { context.actors?.delete(actor); } }
      })().catch((error) => { context.cleanupFailed = true; throw error; });
      return closing;
    };
    context.actors?.add(actor);
    await actor.newPage(navigate);
    return actor;
  } catch (error) {
    if (actor?.close) await actor.close().catch(() => {});
    else {
      if (browser) await browser.close().catch(() => {});
      if (server) await stopViewer(server.child).catch(() => {});
    }
    throw error;
  }
}


export async function openFolder(actor, dir) {
  const page = actor.page;
  if (!actor.context?.syntheticMemory) await requireConsoleBoundary(actor);
  const before = await page.evaluate(() => ({ start: performance.now(), openedSource: window.__comparisonClock.openedSource, openedGeneration: window.__comparisonClock.openedGeneration }));
  await page.locator("#folder").setInputFiles(dir);
  const scalarReference = actor.side === "cornerstone" && actor.context?.scalarReferenceVariant === "reference";
  if (actor.side === "cornerstone") {
    let emptyReference = false;
    try {
      if (!scalarReference) await page.evaluate(() => window.__bench.open());
      else emptyReference = await page.evaluate(async (previous) => {
        await window.__bench.open();
        const status = document.getElementById("status")?.textContent ?? "";
        if (!/^No DICOM series in that folder\.(?: [1-9]\d* files? could not be read\.)?$/u.test(status)) return false;
        const opened = window.__bench.snapshot();
        return Number.isFinite(opened.openedAt) && opened.openedAt > 0 && opened.openedAt >= previous.start &&
          Number.isSafeInteger(opened.generation) && opened.generation > (previous.openedGeneration ?? 0) &&
          opened.index === -1 && opened.blank === true;
      }, before);
    } catch (error) { throw scalarReference ? scalarRouteRefusal() : error; }
    if (emptyReference) throw scalarRouteRefusal();
  }
  await page.waitForFunction((previous) => {
    if (previous.scalarReference && document.getElementById("status")?.textContent === "The selected series could not be displayed.") return true;
    const clock = window.__comparisonClock;
    return Number.isFinite(clock.openedSource) && (clock.openedSource !== previous.openedSource || clock.openedGeneration !== previous.openedGeneration) && clock.commits.some((commit) => commit.source >= clock.openedSource && commit.generation === clock.openedGeneration);
  }, { ...before, scalarReference });
  const end = await page.evaluate((reference) => {
    if (reference && document.getElementById("status")?.textContent === "The selected series could not be displayed.")
      return { refused: true };
    const clock = window.__comparisonClock;
    return { opened: clock.openedSource, openRaf: clock.openRafAt, firstRaf: clock.commits.find((commit) => commit.source >= clock.openedSource && commit.generation === clock.openedGeneration).now };
  }, scalarReference);
  if (end.refused) throw scalarRouteRefusal();
  return { open: end.openRaf - before.start, first_image: end.firstRaf - end.opened };
}

export async function windowStep(actor, center, width = 400) {
  if (actor.side === "cornerstone") return actor.page.evaluate(async ({ center, width }) => {
    const start = performance.now(); await window.__bench.windowChange({ center, width, function: "LINEAR" });
    return performance.now() - start;
  }, { center, width });
  return actor.page.evaluate(async ({ center, width }) => {
    const before = window.__comparison.commitSequence, start = performance.now();
    const vp = activeViewport();
    if (!await chooseWindow(vp, { override: { center, width, fn: "LINEAR" } })) throw new Error("the comparison window was refused");
    await new Promise((done) => { function frame() {
      if (window.__comparison.commitSequence > before && Number(vp.shownWindow?.center) === center && Number(vp.shownWindow?.width) === width) done(); else requestAnimationFrame(frame);
    } requestAnimationFrame(frame); });
    return performance.now() - start;
  }, { center, width });
}

/** Supplemental controlled cases reuse the actual actors and page endpoints.
 * A warm observation follows one completed trial in the same process pair. */
export async function measureColourTrial(side, { directory, warm, context, caseSpec }) {
  context.colourCase = caseSpec;
  const actor = await launchSide(side, context);
  try {
    if (warm) { await openFolder(actor, directory); await actor.page.close(); await actor.newPage(); }
    const result = await openFolder(actor, directory);
    return { open_ms: result.open, first_image_ms: result.first_image, browser_version: actor.browser.version(), renderer: await browserRenderer(actor.page), native_budget_bytes: actor.nativeBudgetBytes };
  } finally { await actor.close(); }
}

/** Open, first paint and nine window changes, all inside the same native,
 * browser and process-inventory session. There is no extra scroll workload. */
export async function measureColourMemorySession(side, { directory, caseSpec, context }) {
  context.colourCase = caseSpec;
  const actor = await launchSide(side, context, false);
  let sampler;
  try {
    if (process.platform !== "darwin") return { state: "unavailable", reason: `no collector for ${process.platform}`, native_budget_bytes: actor.nativeBudgetBytes };
    const before = await cpuBaseline(actor.browser, actor.server?.pid ?? null);
    sampler = startProcessSampler(actor.browser, actor.server?.pid ?? null);
    await actor.navigate();
    await openFolder(actor, directory);
    for (let index = 0; index < 9; index += 1) await windowStep(actor, 100 + index, 200);
    const memory = await sampler.stop(); sampler = null;
    const after = await cpuSnapshot(await processInventory(actor.browser, actor.server?.pid ?? null));
    return { ...memory, cpu: cpuFigure(before, after), before: [...before], after: [...after], browser_version: actor.browser.version(), renderer: await browserRenderer(actor.page), native_budget_bytes: actor.nativeBudgetBytes };
  } finally {
    try { if (sampler) await sampler.stop(); } finally { await actor.close(); }
  }
}

export async function scroll(actor) {
  return actor.page.evaluate((side) => new Promise((done) => {
    let start = null, keys = 0, frames = 0, blank = 0, previous = -1;
    const indices = new Array(152);
    let count = 0;
    function observe() {
      const state = side === "ocelli" ? window.__comparison : window.__bench.snapshot();
      const stage = side === "ocelli" ? document.querySelector(".cell.active .stage") : null;
      const fault = side === "ocelli" ? document.querySelector(".cell.active .fault") : null;
      const visibleFault = fault && !fault.hidden && (fault.textContent || "").trim();
      const missing = state.blank || (side === "ocelli" && (!stage || stage.hidden || visibleFault));
      if (missing) blank += 1;
      else if (state.index !== previous) {
        if (previous >= 0) frames += 1;
        previous = state.index;
        if (count < indices.length) indices[count++] = state.index;
      }
    }
    function frame() {
      const now = performance.now();
      if (start === null) start = now;
      observe();
      if (keys >= 150 || now - start >= 3000) {
        setTimeout(() => {
          observe(); const elapsed_ms = performance.now() - start;
          done({ keys, frames, blank, elapsed_ms, presented_indices: indices.slice(0, count) });
        }, 300);
        return;
      }
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true })); keys += 1;
      requestAnimationFrame(frame);
    }
    requestAnimationFrame(frame);
  }), actor.side);
}

async function capture(actor) {
  if (actor.side === "cornerstone") return actor.page.evaluate((request) => window.__bench.capture(request), WINDOW);
  await windowStep(actor, 40);
  return actor.page.evaluate(() => {
    const image = currentImage(activeViewport());
    const canvas = document.querySelector(".cell.active canvas.view");
    if (!image || !canvas || canvas.width !== image.info.columns || canvas.height !== image.info.rows) throw new Error("pixel-check canvas dimensions differ");
    const bytes = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data;
    let binary = "";
    for (let at = 0; at < bytes.length; at += 32768) binary += String.fromCharCode(...bytes.subarray(at, at + 32768));
    return { width: canvas.width, height: canvas.height, rgba_base64: btoa(binary), name: image.file.name, size: image.file.size };
  });
}

async function metadata(actor) {
  const renderer = await browserRenderer(actor.page);
  if (typeof renderer !== "string" || !renderer) throw new Error("the browser exposed no WebGL renderer", { cause: comparisonFailure(2) });
  if (actor.side === "cornerstone") {
    const found = await actor.page.evaluate(() => window.__bench.metadata());
    return { version: actor.browser.version(), renderer, defaults: { maxCacheSizeBytes: found.cache_bytes, decodeWorkers: found.workers } };
  }
  const held = await fetch(`${actor.server.url}held`).then((response) => response.json());
  const pageBudget = await actor.page.evaluate(() => CACHE_BYTE_BUDGET);
  if (await reportedBuild(actor.server.url) !== "release") throw new Error("the comparison requires a release viewer", { cause: comparisonFailure(2) });
  return { version: actor.browser.version(), renderer, defaults: { serverCacheBytes: held.budget, pageGreyCacheBytes: pageBudget, decodePermits: SERVER_PERMITS } };
}

/** Decode the comparator's closed seven-field process protocol. A valid
 * exit-1 verdict is a pixel refusal, never a foreign exception or a pass. */
export function readPairVerdict(result, pixelCount) {
  let verdict = null;
  try {
    const fields = ["within_one_lsb_fraction", "count_over_max", "max_abs_diff",
      "signed_mean_bias_informative", "informative_fraction", "low_information", "passes"];
    const { code, signal, killed, stdout, stderr } = result;
    if ((code === 0 || code === 1) && signal == null && killed !== true &&
        typeof stdout === "string" && stdout.length <= 4096 && stderr === "" &&
        Number.isSafeInteger(pixelCount) && pixelCount > 0) {
      const parsed = JSON.parse(stdout);
      // Values are numeric, boolean or null, so exactly seven property
      // tokens also reject duplicate keys, including escaped spellings.
      const keys = [...stdout.matchAll(/("(?:\\.|[^"\\])*")\s*:/g)].map((match) => JSON.parse(match[1]));
      const fraction = (value) => typeof value === "number" && Number.isFinite(value) && value >= 0 && value <= 1;
      const bias = parsed?.signed_mean_bias_informative;
      if (parsed && !Array.isArray(parsed) && typeof parsed === "object" &&
          Object.keys(parsed).length === fields.length && keys.length === fields.length &&
          new Set(keys).size === fields.length && fields.every((field) => Object.hasOwn(parsed, field)) &&
          fraction(parsed.within_one_lsb_fraction) && fraction(parsed.informative_fraction) &&
          Number.isSafeInteger(parsed.count_over_max) && parsed.count_over_max >= 0 && parsed.count_over_max <= pixelCount &&
          Number.isInteger(parsed.max_abs_diff) && parsed.max_abs_diff >= 0 && parsed.max_abs_diff <= 255 &&
          (bias === null || (typeof bias === "number" && Number.isFinite(bias) && bias >= -255 && bias <= 255)) &&
          typeof parsed.low_information === "boolean" && typeof parsed.passes === "boolean" &&
          (code === 0 ? parsed.passes && !parsed.low_information : !parsed.passes)) verdict = parsed;
    }
  } catch { /* Foreign output and parse errors are never forwarded. */ }
  if (!verdict) throw new Error("the pixel comparator did not produce a valid verdict", { cause: comparisonFailure(1) });
  return verdict;
}

/** Normalize expected exit 1 without exposing child-process diagnostics. */
export async function runPairComparator(comparator, reference, candidate, width, height) {
  let result;
  try {
    const { stdout, stderr } = await exec(comparator, ["pair", "--reference", reference, "--candidate", candidate,
      "--width", String(width), "--height", String(height)], { maxBuffer: 4096 });
    result = { code: 0, signal: null, killed: false, stdout, stderr };
  } catch (error) {
    result = { code: error?.code, signal: error?.signal, killed: error?.killed,
      stdout: error?.stdout, stderr: error?.stderr };
  }
  return readPairVerdict(result, width * height);
}

function readCalibrationFrame({ side, expected }) {
  let shown;
  if (side === "cornerstone") {
    shown = window.__bench.calibrationFrame();
  } else {
    const vp = activeViewport();
    const image = currentImage(vp);
    const stage = document.querySelector(".cell.active .stage");
    const fault = document.querySelector(".cell.active .fault");
    const refused = Boolean(fault && !fault.hidden && fault.textContent?.trim());
    const ready = !refused && Boolean(stage && !stage.hidden && image && vp.paintedImage === image &&
      Number.isSafeInteger(vp.cell) && Number.isSafeInteger(vp.loadToken) && !window.__comparison.blank);
    shown = { ...window.__comparison, count: window.seriesOf(vp)?.images.length ?? 0, refused, ready,
      frame: image?.frame ?? null, cell: vp.cell, loadToken: vp.loadToken };
  }
  if (!expected || shown.refused || shown.generation !== expected.generation ||
    shown.cell !== expected.cell || shown.loadToken !== expected.loadToken) return shown;
  return shown.ready && shown.count === expected.count && shown.index === expected.index &&
    shown.commitSequence >= expected.commitSequence ? shown : false;
}

async function navigateCalibrationFrame({ side, expected }) {
  if (side === "cornerstone") {
    if (window.__bench.calibrationFrame().generation !== expected.generation) throw new Error();
    await window.__bench.seekCalibrationFrame(expected.index);
  } else {
    const vp = activeViewport();
    if (window.__comparison.generation !== expected.generation ||
      vp.cell !== expected.cell || vp.loadToken !== expected.loadToken) throw new Error();
    await window.showIndex(vp, expected.index);
  }
}

async function openReferenceCalibration(sides, directory) {
  try {
    const opening = [];
    for (const actor of sides) {
      await openFolder(actor, directory);
      opening.push(await actor.page.evaluate(readCalibrationFrame, { side: actor.side }));
    }
    const count = opening[0].count;
    if (!Number.isSafeInteger(count) || count < 1 ||
      opening.some(shown => !shown.ready || shown.count !== count || shown.index !== 0 ||
        !Number.isSafeInteger(shown.generation) || !Number.isSafeInteger(shown.commitSequence) ||
        shown.commitSequence < 1)) throw scalarRouteRefusal();

    const index = Math.floor((count - 1) / 2);
    const commits = [];
    for (const [i, actor] of sides.entries()) {
      const before = opening[i];
      const expected = { count, index, generation: before.generation, cell: before.cell,
        loadToken: before.loadToken, commitSequence: before.commitSequence + Number(index !== before.index) };
      if (index !== before.index) {
        await actor.page.evaluate(navigateCalibrationFrame, { side: actor.side, expected });
      }
      const handle = await actor.page.waitForFunction(readCalibrationFrame,
        { side: actor.side, expected }, { timeout: 10000 });
      const shown = await handle.jsonValue();
      await handle.dispose();
      if (shown.refused || shown.generation !== expected.generation ||
        shown.cell !== expected.cell || shown.loadToken !== expected.loadToken) throw scalarRouteRefusal();
      commits.push(shown);
    }
    return commits;
  } catch (error) {
    if (isTrialRefusal(error)) throw error;
    throw scalarRouteRefusal();
  }
}

export async function pixelPrecheck(context, inputs, temp) {
  const reference = context.scalarReferenceVariant === "reference";
  if (reference && WORKLOAD_IDS.some(id => inputs.selections[id]?.state !== "selected" || !inputs.directories[id])) {
    throw scalarRouteRefusal();
  }
  const ctWorkload = !reference && inputs.directories["synthetic-ct"] ? "synthetic-ct" : "pseudo-ct";
  const ctDirectory = inputs.directories[ctWorkload];
  if (!ctDirectory) throw new Error("the pixel precondition has no qualifying pseudo CT series", { cause: comparisonFailure(2) });
  const sides = [];
  let meta, verdict;
  try {
    for (const side of SIDES) sides.push(await launchSide(side, context));
    meta = await Promise.all(sides.map(metadata));
    if (meta[0].version !== meta[1].version || meta[0].renderer !== meta[1].renderer) return { environmentRefusal: "environment_mismatch", metadata: meta };
    if (/swiftshader/i.test(meta[0].renderer) && !context.software) return { needsHeaded: true, metadata: meta };
    await readScalarReferenceState(sides.find(actor => actor.side === "cornerstone"), "ready");
    const frames = [];
    const midpoint = reference ? await openReferenceCalibration(sides, ctDirectory) : null;
    for (const [i, actor] of sides.entries()) {
      if (!reference) {
        await openFolder(actor, ctDirectory);
        await observeScalarRoute(actor, "committed", "pixel_precheck", ctWorkload, "precheck", 0);
      }
      frames.push(await capture(actor));
      if (midpoint) {
        const before = midpoint[i];
        const shown = await actor.page.evaluate(readCalibrationFrame, { side: actor.side });
        if (!shown.ready || shown.generation !== before.generation || shown.count !== before.count ||
          shown.index !== before.index || shown.frame !== before.frame || shown.cell !== before.cell ||
          shown.loadToken !== before.loadToken || shown.commitSequence <= before.commitSequence) throw scalarRouteRefusal();
      }
    }
    if (midpoint && (!Number.isSafeInteger(midpoint[0].frame) || midpoint[0].frame < 0 ||
      midpoint[0].frame !== midpoint[1].frame)) throw scalarRouteRefusal();
    if (frames[0].name !== frames[1].name || frames[0].size !== frames[1].size) {
      if (midpoint) throw scalarRouteRefusal();
      throw new Error("the two sides selected different images", { cause: comparisonFailure(1) });
    }
    if (frames[0].width !== frames[1].width || frames[0].height !== frames[1].height) {
      if (midpoint) throw scalarRouteRefusal();
      throw new Error("the pixel-check dimensions disagree", { cause: comparisonFailure(1) });
    }
    if (midpoint) {
      await observeScalarRoute(sides.find(actor => actor.side === "cornerstone"), "committed",
        "pixel_precheck", ctWorkload, "precheck", 0);
      context.calibrationFrame = { policy: "lower_midpoint", stack_length: midpoint[0].count,
        index: midpoint[0].index, matched: true };
    }
    const raw = [join(temp, "candidate.raw"), join(temp, "reference.raw")];
    for (let i = 0; i < frames.length; i += 1) {
      const bytes = Buffer.from(frames[i].rgba_base64, "base64");
      if (bytes.length !== frames[i].width * frames[i].height * 4) throw new Error("the pixel-check capture has the wrong byte length", { cause: comparisonFailure(1) });
      await writeFile(raw[i], bytes);
    }
    verdict = await runPairComparator(context.comparator, raw[1], raw[0], frames[0].width, frames[0].height);
  } finally { for (const actor of sides) await actor.close().catch(() => {}); }

  if (reference && verdict.passes && !verdict.low_information) {
    const actor = await launchSide("cornerstone", context);
    try {
      await readScalarReferenceState(actor, "ready");
      for (const id of WORKLOAD_IDS) {
        if (id === ctWorkload) continue;
        await openFolder(actor, inputs.directories[id]);
        await readScalarReferenceState(actor, "committed");
      }
    } finally { await actor.close(); }
  }
  return { verdict, metadata: meta };
}

async function compareExclusive() {
  const commands = await exec("ps", ["-A", "-o", "pid=,command="]);
  const parents = await exec("ps", ["-A", "-o", "pid=,ppid="]);
  const ours = parseProcessTree(parents.stdout, process.pid);
  const count = otherBrowserJobs(commands.stdout, ours);
  if (count) throw new Error(`${count} other Playwright browser job(s) prevent a comparison`, { cause: comparisonFailure(2) });
}

export async function collectProvenanceParts(variant, source, dist, assetNames) {
  try {
    const routeVersion = variantRoutes[variant];
    if (!Object.hasOwn(variantRoutes, variant) || !Array.isArray(assetNames) || !assetNames.length) throw new Error();
    const fromDisk = (await readdir(dist, { recursive: true, withFileTypes: true }))
      .filter(entry => !entry.isDirectory());
    if (fromDisk.some(entry => !entry.isFile())) throw new Error();
    const names = fromDisk.map(entry => relative(dist, join(entry.parentPath, entry.name)).split(sep).join("/"))
      .filter(name => name !== "variant-manifest.json").sort();
    if (JSON.stringify(names) !== JSON.stringify(assetNames)) throw new Error();
    const assets = await Promise.all(assetNames.map(async name => ({ name, sha256: await fileSha256(join(dist, name)) })));
    const manifest = await readFile(join(dist, "variant-manifest.json"));
    const expected = Buffer.from(JSON.stringify({ variant, route_version: routeVersion, assets }, null, 2) + "\n");
    if (!manifest.equals(expected)) throw new Error();
    const tracked = await exec("git", ["ls-files", "-s", "-z"], { cwd: repoPath(), encoding: "buffer", maxBuffer: 64 * 1024 * 1024 });
    return {
      variant, source_head: source.head, index_tree: source.index_tree,
      working_sha256: createHash("sha256").update(tracked.stdout).digest("hex"),
      provider_source_sha256: await fileSha256(repoPath("tools", "oracle", "page", "reference_loader.mjs")),
      package_lock_sha256: await fileSha256(repoPath("tools", "oracle", "package-lock.json")),
      viewer_binary_sha256: source.binary_sha256, comparator_binary_sha256: source.comparator_sha256,
      assets, manifest_sha256: createHash("sha256").update(manifest).digest("hex"),
    };
  } catch {
    throw new Error("the comparison variant manifest or deployed assets did not match the requested build", { cause: comparisonFailure(2) });
  }
}

async function prepareBuild(options, out, variant = null) {
  let pins, buildPage, assetNames, serveDirectory, chromium;
  try {
    const oracle = await import(pathToFileURL(repoPath("tools", "oracle", "run.mjs")).href);
    pins = oracle.checkPins();
    ({ buildPage, VARIANT_ASSET_NAMES: assetNames } = await import(pathToFileURL(repoPath("tools", "oracle", "build-page.mjs")).href));
    ({ serveDirectory } = await import(pathToFileURL(repoPath("tools", "oracle", "src", "server.mjs")).href));
    const loaded = await import(pathToFileURL(oracleRequire.resolve("playwright")).href);
    chromium = loaded.chromium || loaded.default.chromium;
  } catch { throw new Error("the comparison requires the pinned tools/oracle install", { cause: comparisonFailure(2) }); }
  const source = await sourceIdentity();
  const binary = await ensureReleaseBinary(options.build !== false);
  const metadata = await exec("cargo", ["metadata", "--no-deps", "--format-version", "1"], { cwd: repoPath(), maxBuffer: 8 * 1024 * 1024 });
  const target = JSON.parse(metadata.stdout).target_directory;
  const comparator = join(target, "release", process.platform === "win32" ? "ocelli-compare.exe" : "ocelli-compare");
  if (options.build !== false) await exec(repoPath("bin", "ocelli.sh"), ["cargo", "build", "--release", "-p", "ocelli-oracle", "--bin", "ocelli-compare"], { cwd: repoPath(), env: { ...process.env, CARGO_BUILD_JOBS: "2" }, maxBuffer: 8 * 1024 * 1024 });
  try { await stat(comparator); } catch { throw new Error("the release pixel comparator has not been built", { cause: comparisonFailure(2) }); }
  const dist = join(out, "page");
  if (options.build !== false) await buildPage(variant ? { dist, variant } : { dist });
  else { try { await stat(join(dist, "bench.js")); } catch { throw new Error("the comparison page has not been built", { cause: comparisonFailure(2) }); } }
  const binaryHash = async (file) => { const hash = createHash("sha256"); for await (const chunk of createReadStream(file)) hash.update(chunk); return hash.digest("hex"); };
  const pageHash = createHash("sha256");
  for (const file of await listInputFiles(dist)) { pageHash.update(relative(dist, file)); pageHash.update("\0"); pageHash.update(await readFile(file)); }
  Object.assign(source, { binary_sha256: await binaryHash(binary), comparator_sha256: await binaryHash(comparator), page_sha256: pageHash.digest("hex") });
  const provenanceParts = variant ? await collectProvenanceParts(variant, source, dist, assetNames) : null;
  async function verifyScalarBuild() {
    const after = await sourceIdentity();
    if (after.head !== source.head || after.index_tree !== source.index_tree ||
        await fileSha256(binary) !== source.binary_sha256 || await fileSha256(comparator) !== source.comparator_sha256 ||
        JSON.stringify(await collectProvenanceParts(variant, source, dist, assetNames)) !== JSON.stringify(provenanceParts)) {
      throw new Error("the scalar comparison build changed during the run", { cause: comparisonFailure(1) });
    }
  }
  const server = await serveDirectory(dist);
  if ([8742, 8765].includes(Number(new URL(server.origin).port))) { await server.close(); throw new Error("the comparison static server used a reserved port", { cause: comparisonFailure(2) }); }
  return { binary, comparator, origin: server.origin, chromium, pins, close: server.close, source, binary_sha256: source.binary_sha256, provenanceParts, assetNames, verifyScalarBuild: variant ? verifyScalarBuild : null };
}

async function sourceIdentity() {
  try {
    const head = (await exec("git", ["rev-parse", "HEAD"], { cwd: repoPath() })).stdout.trim();
    const tree = (await exec("git", ["write-tree"], { cwd: repoPath() })).stdout.trim();
    await exec("git", ["diff", "--quiet"], { cwd: repoPath() });
    const untracked = await exec("git", ["ls-files", "--others", "--exclude-standard", "tools/bench", "tools/oracle", "examples/folder-viewer", "crates"], { cwd: repoPath() });
    if (untracked.stdout.trim()) throw new Error("stage the comparison source inputs before taking a measurement", { cause: comparisonFailure(2) });
    return { head, index_tree: tree, worktree_matches_index: true };
  } catch (error) { if (error.cause?.marker === COMPARISON_FAILURE) throw error; throw new Error("the comparison source identity is unavailable or differs from the index", { cause: comparisonFailure(2) }); }
}

function unavailable(reason) { return { state: "unavailable", n: 0, reason }; }

/** The video mode's deny set. The clips are the corpus producer's synthetic
 * fixtures and carry no header values, so no denied value exists to scan
 * for, and the scan stays armed over empty lists. */
const VIDEO_DENY_SET = {
  names: [], ids: [], dates: [], institutions: [], uids: [], paths: [],
};

/** The sha256 of one file, streamed. */
async function fileSha256(path) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest("hex");
}

/**
 * The video branch runs inside executeComparison below, on the same
 * `context` binding as the image route, so signal handling, owned-actor
 * cleanup and the artifact set never depend on a forwarded holder.
 */

/** N is per side. The pure order helper counts individual trials, so the
 * consumer requests 2N and retains each side's observations separately. */
export async function collectTrialSamples(n, startSide, observe) {
  if (!Number.isInteger(n) || n < 1) throw new Error("the comparison needs a positive whole per-side trial count", { cause: comparisonFailure(2) });
  const samples = { ocelli: [], cornerstone: [] }, upper = { ocelli: [], cornerstone: [] }, trials = [];
  const attempts = { ocelli: 0, cornerstone: 0 };
  for (const side of trialOrder(SIDES, n * 2, startSide)) {
    try {
      const result = await observe(side, attempts[side]++);
      if (!Number.isFinite(result?.value) || result.value < 0) throw new Error("a comparison trial did not observe a finite figure", { cause: comparisonFailure(1) });
      if (result.upper !== undefined && (!Number.isFinite(result.upper) || result.upper < result.value)) throw new Error("a memory upper bound was below its concurrent observation", { cause: comparisonFailure(1) });
      samples[side].push(result.value);
      if (result.upper !== undefined) upper[side].push(result.upper);
      trials.push({ side, value: result.value, ...(result.upper !== undefined ? { upper: result.upper } : {}) });
    } catch (error) {
      if (isTrialRefusal(error)) throw error;
      trials.push({ side, error: "the trial did not complete" });
    }
  }
  return { samples, upper, trials };
}

async function memorySession(actor, inputs) {
  if (process.platform !== "darwin") return { unavailable: `no collector for ${process.platform}` };
  const before = await cpuBaseline(actor.browser, actor.server?.pid ?? null);
  const sampler = startProcessSampler(actor.browser, actor.server?.pid ?? null);
  let figures;
  try {
    await actor.navigate();
    await openFolder(actor, inputs.directories["pseudo-full"]);
    await openFolder(actor, inputs.directories["pseudo-ct"]);
    const delivery = await scroll(actor);
    if (delivery.keys < 120 || delivery.blank) throw new Error("the memory-session scroll did not present its workload", { cause: comparisonFailure(1) });
    for (const id of ["pseudo-ct", "pseudo-dx"]) {
      await openFolder(actor, inputs.directories[id]);
      for (let index = 0; index < 9; index += 1) await windowStep(actor, 40 + index);
    }
  } finally { figures = await sampler.stop(); }
  const after = await cpuSnapshot(await processInventory(actor.browser, actor.server?.pid ?? null));
  return { ...figures, cpu: cpuFigure(before, after), before: [...before], after: [...after] };
}

export async function syntheticMemoryAttribution(actor) {
  if (actor.side === "cornerstone") return actor.page.evaluate(() => window.__bench.memorySnapshot());
  const native = await fetch(`${actor.server.url}held`).then(response => response.json());
  const page = await actor.page.evaluate(() => ({ grey_cache_bytes: cacheBytes,
    grey_cache_entries: cache.size, file_count: openIds.size }));
  return { native, page };
}

export async function syntheticMemoryWitness(actor, expected, center) {
  await actor.page.waitForFunction(({ side, expected }) => {
    const state = side === "ocelli" ? window.__comparison : window.__bench.snapshot();
    return !state.blank && state.index === expected;
  }, { side: actor.side, expected });
  const witness = actor.side === "cornerstone"
    ? await actor.page.evaluate(points => window.__bench.memoryWitness(points), MEMORY_MARKER_POINTS)
    : await actor.page.evaluate(points => {
      const vp = activeViewport(), image = currentImage(vp);
      const canvas = document.querySelector(".cell.active canvas.view");
      const context = canvas.getContext("2d");
      return { name: image.file.name, size: image.file.size,
        rows: image.info.rows, columns: image.info.columns,
        index: window.__comparison.index, requested_index: vp.viewIndex,
        samples: points.map(([column, row]) => Array.from(context.getImageData(column, row, 1, 1).data)) };
    }, MEMORY_MARKER_POINTS);
  qualifyMemoryWitness(witness, expected, center);
  return witness;
}

export async function releaseSyntheticMemory(actor) {
  if (actor.side === "cornerstone") {
    const counters = await actor.page.evaluate(() => window.__bench.releaseMemory());
    if (counters.image_cache_bytes !== 0 || counters.dataset_cache_bytes !== 0 ||
        counters.dataset_count !== 0 || counters.selected_files !== 0) {
      throw new Error("the synthetic reference retained its released caches", { cause: comparisonFailure(1) });
    }
    return;
  }
  await actor.page.evaluate(async () => {
    await readFolder([]);
    document.getElementById("folder").value = "";
    restoredSource = null;
  });
  const deadline = performance.now() + 120000;
  while (performance.now() < deadline) {
    const counters = await syntheticMemoryAttribution(actor);
    if (counters.native.files === 0 && counters.native.frames === 0 && counters.native.inflight === 0 &&
        counters.page.grey_cache_bytes === 0 && counters.page.file_count === 0) return;
    await pause(50);
  }
  throw new Error("the synthetic viewer did not confirm cache release", { cause: comparisonFailure(1) });
}

export async function measureSyntheticMemorySession(side, context, directory) {
  const actor = await launchSide(side, context, false);
  let sampler;
  try {
    const root = await browserRootPid(actor.browser);
    sampler = startProcessSampler(actor.browser, actor.server?.pid ?? null);
    const phases = [], attribution = {};
    async function phase(name, action) {
      const start = sampler.now();
      await action();
      await sampler.sampleAfter(start);
      phases.push({ name, start_ms: start, end_ms: sampler.now() });
    }
    await phase("baseline", async () => {});
    await actor.navigate();
    await openFolder(actor, directory);
    await phase("first-paint", async () => {
      attribution.first_paint = { ...await syntheticMemoryAttribution(actor),
        witness: await syntheticMemoryWitness(actor, 0, 40) };
    });
    await phase("scroll", async () => {
      const result = await scroll(actor);
      qualifyMemoryScroll(result);
      attribution.scroll = { ...result, witness: await syntheticMemoryWitness(actor, result.keys, 40) };
    });
    await phase("windows", async () => {
      const windowStart = sampler.now();
      for (let index = 0; index < 9; index += 1) {
        await windowStep(actor, 40 + index);
        if (index === 3) await sampler.sampleAfter(windowStart);
      }
      attribution.windows = { ...await syntheticMemoryAttribution(actor),
        witness: await syntheticMemoryWitness(actor, attribution.scroll.keys, 48) };
    });
    await releaseSyntheticMemory(actor);
    await phase("released", async () => {});
    const counters = await syntheticMemoryAttribution(actor);
    const released = side === "ocelli"
      ? counters.native.files === 0 && counters.native.frames === 0 && counters.native.inflight === 0 &&
        counters.page.grey_cache_bytes === 0 && counters.page.file_count === 0
      : counters.image_cache_bytes === 0 && counters.dataset_cache_bytes === 0 && counters.dataset_count === 0 && counters.selected_files === 0;
    attribution.released = released;
    attribution.after_release = counters;
    const observed = await sampler.stop(); sampler = null;
    return { ...observed, side, browser_root_pid: root, native_pid: actor.server?.pid ?? null,
      interval_ms: FOOTPRINT_PERIOD, phases, attribution,
      browser_version: actor.browser.version(), renderer: await browserRenderer(actor.page) };
  } finally {
    try { if (sampler) await sampler.stop(); } finally { await actor.close(); }
  }
}

export async function measureAll(context, inputs, definition) {
  const metrics = {}, raw = [];
  const memory = { ocelli: [], cornerstone: [] };
  let firstSide = 0;
  for (const metric of definition.metrics) {
    metrics[metric.id] = {};
    const workloads = metric.workloads.length ? metric.workloads : [SESSION_WORKLOAD];
    for (const id of workloads) {
      const startSide = SIDES[firstSide];
      firstSide = 1 - firstSide;
      for (const condition of ["cold", "warm"]) {
        const rule = metric[condition];
        const cells = { ocelli: null, cornerstone: null };
        recordCondition(metrics, metric.id, id, condition, cells);
        const selection = inputs.selections[id];
        const missingSession = id === SESSION_WORKLOAD && metric.id !== "page_ready" && ["pseudo-full", "pseudo-ct", "pseudo-dx"].some((id) => !inputs.directories[id]);
        if (rule.state !== "yes" || (selection && selection.state !== "selected") || missingSession) {
          const reason = rule.reason || selection?.reason || (missingSession ? "the declared memory session has an unavailable workload" : "this condition is not applicable");
          for (const side of SIDES) cells[side] = unavailable(reason);
          continue;
        }
        if (["peak_memory", "session_cpu"].includes(metric.id) && process.platform !== "darwin") {
          for (const side of SIDES) cells[side] = unavailable(`no collector for ${process.platform}`);
          continue;
        }
        if (metric.id === "session_cpu") {
          for (const side of SIDES) {
            const values = memory[side].filter((session) => session.cpu.state === "measured").map((session) => session.cpu.seconds);
            cells[side] = summarise(values, metric.n);
            if (cells[side].state === "invalid") cells[side].reason = "the same memory sessions did not retain the required stable CPU inventories";
          }
          continue;
        }
        let samples = { ocelli: [], cornerstone: [] }, upper = { ocelli: [], cornerstone: [] }, trials = [];
        const retained = {};
        try {
          if (condition === "warm") for (const side of SIDES) {
            const actor = await launchSide(side, context); retained[side] = actor;
            await openFolder(actor, inputs.directories[id]);
            if (metric.id !== "window_change") await actor.page.close();
          }
          ({ samples, upper, trials } = await collectTrialSamples(metric.n, startSide, async (side, trialIndex) => {
            let actor = retained[side] || null;
            try {
              if (!actor) actor = await launchSide(side, context, metric.id !== "peak_memory");
              else if (metric.id !== "window_change") await actor.newPage();
              let value, upper;
              if (metric.id === "page_ready") value = actor.ready;
              else if (metric.id === "peak_memory") {
                const result = await memorySession(actor, inputs); raw.push({ metric: metric.id, condition, side, result });
                value = result.figures.sampled_peak; upper = result.figures.sum_of_peaks; memory[side].push(result);
              } else if (metric.id === "window_change") value = await windowStep(actor, 40 + trialIndex);
              else {
                const opened = await openFolder(actor, inputs.directories[id]);
                if (metric.id === "scroll") {
                  const result = await scroll(actor); raw.push({ metric: metric.id, condition, side, workload: id, result });
                  if (result.keys < 120 || result.blank) throw new Error("the scroll did not present its declared workload", { cause: comparisonFailure(1) });
                  value = result.frames / (result.elapsed_ms / 1000);
                } else value = opened[metric.id];
              }
              await observeScalarRoute(actor, metric.id === "page_ready" ? "ready" : "committed",
                metric.id, id, condition, trialIndex);
              return { value, upper };
            }
            finally { if (actor && !retained[side]) await actor.close(); }
          }));
        } catch (error) {
          if (isTrialRefusal(error)) throw error;
          raw.push({ metric: metric.id, workload: id, condition, error: "the warm priming trial did not complete" });
        }
        finally { for (const actor of Object.values(retained)) await actor.close().catch(() => {}); }
        for (const side of SIDES) {
          cells[side] = summarise(samples[side], metric.n);
          if (cells[side].state === "invalid") cells[side].reason = "fewer valid observations than the declared trial count";
          if (metric.id === "peak_memory" && cells[side].state === "measured") cells[side].upper_bound = summarise(upper[side], metric.n);
        }
        raw.push({ metric: metric.id, workload: id, condition, start_side: startSide, samples, upper, trials });
      }
    }
  }
  return { metrics, raw };
}

async function scalarOutputs(record, inputs, context, definition) {
  if (!context.provenanceParts || context.provenanceParts.variant !== context.scalarReferenceVariant) {
    throw new Error("the scalar comparison is missing verified build provenance", { cause: comparisonFailure(2) });
  }
  await context.verifyScalarBuild?.();
  record.format = SCALAR_COMPARISON_FORMAT;
  record.run_provenance = { ...context.provenanceParts, input_identity: inputs.identity };
  record.route_observations = context.routeObservations;
  try {
    validateScalarComparisonRecord(record, { definition, assetNames: context.assetNames,
      complete: record.state === "measured" });
  } catch {
    throw new Error("the scalar comparison record did not match the declared provenance or trial inventory", { cause: comparisonFailure(2) });
  }
  return safeOutputs(record, inputs.denySet);
}

/** Real browser and process work is isolated behind the same explicit phases
 * that the approved lifecycle tests inject. Injected runs cannot publish. */
async function executeComparison(options = {}, services = {}) {
  const explicitVariant = Object.hasOwn(options, "variant") && options.variant !== undefined;
  if (explicitVariant && (typeof options.variant !== "string" || !Object.hasOwn(variantRoutes, options.variant))) {
    throw new Error("the programmatic comparison variant must be exactly stock or reference", { cause: comparisonFailure(2) });
  }
  const scalar = options.video !== true && !options.colourCase && options.syntheticMemory !== true;
  if (explicitVariant && !scalar) {
    throw new Error("the programmatic comparison variant refuses video, colour and synthetic memory", { cause: comparisonFailure(2) });
  }
  const variant = scalar ? options.variant ?? "stock" : null;
  const inputClass = options.inputClass ?? null;
  if (inputClass !== null) {
    if (!INPUT_CLASSES.includes(inputClass)) {
      throw new Error("programmatic comparison input class must be exactly synthetic-controlled or operator-study", { cause: comparisonFailure(2) });
    }
    if (options.colourCase) {
      throw new Error("programmatic comparison input class refuses the supplemental colour case mode", { cause: comparisonFailure(2) });
    }
    if (!scalar) {
      throw new Error("programmatic comparison input class refuses video and synthetic memory", { cause: comparisonFailure(2) });
    }
    if (inputClass === "operator-study") {
      if (variant !== "reference") {
        throw new Error("programmatic comparison input class operator-study names the selected-reference route and needs the reference variant", { cause: comparisonFailure(2) });
      }
      if (options.software) {
        throw new Error("programmatic comparison input class operator-study refuses a software renderer declaration", { cause: comparisonFailure(2) });
      }
    }
  }
  if (options.publish && Object.keys(services).length) throw new Error("publication refuses injected comparison services", { cause: comparisonFailure(2) });
  if (options.publish && options.build === false) throw new Error("publication refuses a pre-existing comparison build", { cause: comparisonFailure(2) });
  if (options.publish && options.colourCase) throw new Error("publication refuses the supplemental colour case mode", { cause: comparisonFailure(2) });
  if (options.publish && inputClass === null) {
    throw new Error("publication needs a declared input class, because the published page states the class its observation was", { cause: comparisonFailure(2) });
  }
  const startedAt = new Date().toISOString();
  const environment = options.environment || process.env;
  const syntheticMemory = options.syntheticMemory === true;
  if (syntheticMemory && (options.pseudo || environment.OCELLI_PSEUDO_DIR || options.video || options.videoDir || options.colourCase || options.publish)) {
    throw new Error("synthetic memory refuses equipped inputs and other comparison modes", { cause: comparisonFailure(2) });
  }
  const pseudo = syntheticMemory ? null : options.pseudo || environment.OCELLI_PSEUDO_DIR;
  const video = options.video === true;
  const videoDir = video ? (options.videoDir || environment.OCELLI_VIDEO_DIR) : null;
  if (!video && !syntheticMemory && !pseudo) throw new Error("--compare-cornerstone needs --pseudo or OCELLI_PSEUDO_DIR", { cause: comparisonFailure(2) });
  if (video && !videoDir) throw new Error("--video needs --video-dir or OCELLI_VIDEO_DIR", { cause: comparisonFailure(2) });
  const out = resolve(options.out || benchPath("out", "compare"));
  const colourInput = options.colourCase
    ? await (services.colourInput || readColourComparisonInput)(pseudo, options.colourCase) : null;
  // These two folder names are public generator selectors. Uncontrolled
  // names below each selected root and every header value remain denied.
  const calibrationRoot = colourInput?.calibrationDirectory || pseudo;
  if (!video && !syntheticMemory && !services.prepare) {
    const files = await listInputFiles(calibrationRoot);
    let found = false;
    for (const file of files) {
      const handle = await readFile(file);
      if (handle.length >= 132 && handle.toString("ascii", 128, 132) === "DICM") { found = true; break; }
    }
    if (!found) throw new Error("--pseudo contains no usable Part 10 image", { cause: comparisonFailure(2) });
  }
  await (services.exclusive || compareExclusive)();
  await mkdir(out, { recursive: true });
  const lock = join(out, "lock");
  try { await mkdir(lock); } catch { throw new Error("a comparison lock exists under --out, remove it only after its owner has exited", { cause: comparisonFailure(2) }); }
  let temp, context, inputs, outcome, definition, interrupted = null;
  // This attempt owns only its own mode's artifact names. A video attempt
  // never touches the image and colour reports, and a failed image or
  // colour attempt never touches the video reports.
  const artifacts = syntheticMemory ? ["synthetic-memory.json", "synthetic-memory.md"] : video
    ? ["video-comparison.json", "video-comparison.txt"]
    : ["comparison.json", "comparison.txt", "colour-comparison.json", "colour-comparison.md", "colour-comparison.sha256"];
  const onSignal = (name) => {
    interrupted ||= name;
    if (context) {
      context.interrupted = true;
      for (const actor of context.actors) actor.close().catch(() => {});
    }
  };
  const sigint = () => onSignal("SIGINT"), sigterm = () => onSignal("SIGTERM");
  const checkSignal = () => { if (context?.cleanupFailed) throw new Error("comparison cleanup did not finish", { cause: comparisonFailure(1) }); if (interrupted) throw new Error("comparison interrupted", { cause: comparisonFailure(interrupted === "SIGINT" ? 130 : 143) }); };
  process.on("SIGINT", sigint); process.on("SIGTERM", sigterm);
  try {
    // A later setup failure must not leave the previous run's green record
    // beside its red exit, for this attempt's own mode only.
    await Promise.all(artifacts.map((name) => rm(join(out, name), { force: true })));
    temp = await mkdtemp(join(os.tmpdir(), "ocelli-comparison-"));
    if (syntheticMemory && process.platform !== "darwin" && !services.measureMemory) {
      const record = { format: "ocelli-synthetic-memory-1", state: "unavailable",
        reason: `The approved process-footprint collector is unavailable on ${process.platform}.`,
        machine: hostClass(os), started: startedAt };
      await writePair(join(out, artifacts[0]), join(out, artifacts[1]),
        JSON.stringify(record, null, 2) + "\n", renderMemorySummary(record));
      return outcome = { state: record.state, record };
    }
    if (video) {
      // The video branch shares the route's exclusive-host check, its lock,
      // its temp root, its signal handling, its build and its
      // source-identity rule, and it runs no image workload and no pixel
      // precondition: the clips are the inputs, and each side's own real
      // video route is what is measured.
      const input = await (services.videoInput || readVideoComparisonInput)(videoDir, {
        stat: (path) => stat(path),
        read: (path) => readFile(path, "utf8"),
        digest: fileSha256,
      });
      checkSignal();
      context = { ...(await (services.build || prepareBuild)(options, out)), headed: false, software: false, actors: new Set(), interrupted: false };
      checkSignal();
      await (services.videoPage || buildVideoComparisonPage)(join(out, "page"));
      for (const workloadId of VIDEO_WORKLOAD_IDS) {
        await copyFile(
          input.fixtures[workloadId].mp4Path,
          join(out, "page", "fixtures", `video_${workloadId}.mp4`),
        );
        const folder = join(temp, "dicom-folder", workloadId);
        await mkdir(folder, { recursive: true });
        await copyFile(
          input.fixtures[workloadId].dicomPath,
          join(folder, `video_${workloadId}.dcm`),
        );
      }
      context.dicomFolders = Object.fromEntries(VIDEO_WORKLOAD_IDS.map((id) => [id, join(temp, "dicom-folder", id)]));
      context.mp4Urls = Object.fromEntries(VIDEO_WORKLOAD_IDS.map((id) => [id, `${context.origin}/fixtures/video_${id}.mp4`]));
      context.startedAt = startedAt;
      const definition = loadVideoComparison(await readFile(benchPath("comparison_video.json"), "utf8"));
      const collected = await (services.collectVideo || collectPreparedVideoComparison)(input, context, definition);
      checkSignal();
      const record = {
        ...collected.record,
        binary_sha256: context.binary_sha256 ?? null,
        versions: {
          playwright: context.pins?.playwright ?? "injected",
          "@cornerstonejs/core": context.pins?.["@cornerstonejs/core"] ?? "injected",
        },
      };
      if (context.source) {
        const after = await sourceIdentity();
        if (after.head !== context.source.head || after.index_tree !== context.source.index_tree) {
          throw new Error("the comparison source changed during the run", { cause: comparisonFailure(1) });
        }
        record.source = context.source;
      }
      const text = renderVideoSummary(record, definition);
      const bodies = safeVideoOutputs(record, text, VIDEO_DENY_SET);
      await writePair(join(out, "video-comparison.json"), join(out, "video-comparison.txt"), bodies.json, bodies.text);
      return outcome = { state: "measured", record };
    }
    let parser;
    if (!services.prepare) {
      try { parser = oracleRequire("dicom-parser"); } catch { throw new Error("the comparison requires the pinned tools/oracle install", { cause: comparisonFailure(2) }); }
    }
    if (syntheticMemory && !services.prepare) {
      const generated = await ensureWorkloads(join(temp, "synthetic"), true);
      const denySet = { names: [], ids: [], dates: [], institutions: [], uids: [], paths: [] };
      const rows = await readHeaders(await listInputFiles(generated.ctDir), "synthetic", generated.ctDir, parser, denySet);
      inputs = { directories: { "synthetic-ct": generated.ctDir }, selections: {}, denySet,
        identity: inputIdentity(rows.map(row => row.digest)), count: rows.length };
    } else inputs = await (services.prepare || prepareInputs)(calibrationRoot, temp, parser, !options.colourCase);
    if (colourInput && !services.prepare) await readHeaders(await listInputFiles(colourInput.targetDirectory), "pseudo", colourInput.targetDirectory, parser, inputs.denySet);
    checkSignal();
    context = { ...(await (services.build || prepareBuild)(options, out, variant)), headed: false, software: Boolean(options.software), actors: new Set(), interrupted: false };
    if (scalar) {
      context.scalarReferenceVariant = variant;
      context.routeObservations = [];
      definition = loadComparison(await readFile(benchPath("comparison.json"), "utf8"));
    }
    if (syntheticMemory) context.syntheticMemory = true;
    checkSignal();
    let checked = await (services.checkPixels || pixelPrecheck)(context, inputs, temp);
    checkSignal();
    if (checked.needsHeaded) {
      context.headed = true;
      checked = await (services.checkPixels || pixelPrecheck)(context, inputs, temp);
      checkSignal();
      if (checked.needsHeaded) checked = { ...checked, environmentRefusal: "software_after_headed" };
    }
    const info = checked.metadata;
    if (checked.environmentRefusal) {
      const kind = checked.environmentRefusal;
      if (!["environment_mismatch", "software_after_headed"].includes(kind)) throw new Error("the environment refusal was not recognized", { cause: comparisonFailure(2) });
      const record = {
        architecture: ARCHITECTURE, started: startedAt, state: "refused_environment",
        ...(scalar ? { input_class: inputClass } : {}),
        source: context.source || null, input_identity: inputs.identity,

        versions: { "Ocelli Chromium": info[0].version, "Ocelli renderer": info[0].renderer,
          "cornerstone3D Chromium": info[1].version, "cornerstone3D renderer": info[1].renderer },
        headed: context.headed, metrics: {},
        refusals: [RUN_REFUSALS[kind].message, "The environment check refused before pixel comparison or timings."],
      };
      const bodies = syntheticMemory
        ? { json: JSON.stringify(record, null, 2) + "\n", text: renderMemorySummary(record) }
        : scalar ? await scalarOutputs(record, inputs, context, definition) : safeOutputs(record, inputs.denySet);
      await writePair(join(out, syntheticMemory ? artifacts[0] : "comparison.json"), join(out, syntheticMemory ? artifacts[1] : "comparison.txt"), bodies.json, bodies.text);
      return outcome = { state: record.state, record, refusal: kind };
    }
    const pins = context.pins || {};
    const record = {
      architecture: ARCHITECTURE, not_shown: NOT_SHOWN, machine: hostClass(os),
      versions: { chromium: info[0].version, playwright: pins.playwright || "injected", "@cornerstonejs/core": pins["@cornerstonejs/core"] || "injected", "@cornerstonejs/dicom-image-loader": pins["@cornerstonejs/dicom-image-loader"] || "injected" },
      browser: { renderer: info[0].renderer, headed: context.headed, software: context.software },
      defaults: { ocelli: info[0].defaults, cornerstone: info[1].defaults },
      workloads: Object.fromEntries(Object.entries(inputs.selections).map(([id, selection]) => [id, { state: selection.state, count: selection.count, ...(selection.reason ? { reason: selection.reason } : {}) }])),
      input_identity: inputs.identity, pair_verdict: checked.verdict, metrics: {},
      ...(context.calibrationFrame ? { calibration_frame: context.calibrationFrame } : {}),
      started: startedAt, binary_sha256: context.binary_sha256 || null,
      ...(scalar ? { input_class: inputClass } : {}),
      conditions: { load_average: os.loadavg(), free_memory_bytes: os.freemem() },
    };
    context.host = record.machine; context.startedAt = record.started; context.source ||= null;
    context.pixelPrecheck = { verdict: checked.verdict, input_identity: inputs.identity, browser: record.browser, versions: record.versions, defaults: record.defaults, not_shown: NOT_SHOWN };
    if (!checked.verdict?.passes || checked.verdict.low_information) {
      record.state = "refused_pixels";
      const bodies = syntheticMemory
        ? { json: JSON.stringify(record, null, 2) + "\n", text: renderMemorySummary(record) }
        : scalar ? await scalarOutputs(record, inputs, context, definition) : safeOutputs(record, inputs.denySet);
      await writePair(join(out, syntheticMemory ? artifacts[0] : "comparison.json"), join(out, syntheticMemory ? artifacts[1] : "comparison.txt"), bodies.json, bodies.text);
      return outcome = { state: record.state, record };
    }
    if (syntheticMemory) {
      const observed = await (services.measureMemory || collectMemoryPairs)((side) =>
        measureSyntheticMemorySession(side, context, inputs.directories["synthetic-ct"]), info[0]);
      checkSignal();
      if (context.source) {
        const after = await sourceIdentity();
        if (after.head !== context.source.head || after.index_tree !== context.source.index_tree) throw new Error("the comparison source changed during the run", { cause: comparisonFailure(1) });
      }
      const result = { ...record, format: "ocelli-synthetic-memory-1", state: "measured",
        scope: "generated-ct-only", count: inputs.count, source: context.source, ...observed };
      delete result.metrics;
      const json = JSON.stringify(result, null, 2) + "\n", text = renderMemorySummary(result);
      if (scanRecordForDenied(result, inputs.denySet).length || scanForDenied(json, inputs.denySet).length || scanForDenied(text, inputs.denySet).length) throw new Error("synthetic memory output contains denied input values", { cause: comparisonFailure(2) });
      await writePair(join(out, artifacts[0]), join(out, artifacts[1]), json, text);
      return outcome = { state: result.state, record: result };
    }
    if (colourInput) {
      const result = await (services.measureColour || measureColourComparison)({ caseId: options.colourCase, context, directory: pseudo,
        tools: { launchSide, openFolder, windowStep, measureColourTrial, measureColourMemorySession } });
      checkSignal();
      if (context.source) {
        const after = await sourceIdentity();
        if (after.head !== context.source.head || after.index_tree !== context.source.index_tree) throw new Error("the comparison source changed during the run", { cause: comparisonFailure(1) });
      }
      const bodies = safeColourOutputs(result.record, result.text, inputs.denySet);
      await writePair(join(out, "colour-comparison.json"), join(out, "colour-comparison.md"), bodies.json, bodies.text);
      await writeFile(join(out, "colour-comparison.sha256"), bodies.digest + "  colour-comparison.json\n");
      return outcome = { state: "measured", record: result.record };
    }
    const measured = await (services.measure || measureAll)(context, inputs, definition);
    checkSignal();
    if (context.source) {
      const after = await sourceIdentity();
      if (after.head !== context.source.head || after.index_tree !== context.source.index_tree) throw new Error("the comparison source changed during the run", { cause: comparisonFailure(1) });
      record.source = context.source;
    }
    record.metrics = measured.metrics; record.trials = measured.raw;
    record.state = Object.values(record.metrics).some((workloads) => Object.values(workloads).some((sides) => Object.values(sides).some((cell) => cell.state === "invalid"))) ? "invalid" : "measured";
    const bodies = await scalarOutputs(record, inputs, context, definition);
    await writePair(join(out, "comparison.json"), join(out, "comparison.txt"), bodies.json, bodies.text);
    let pendingPublication;
    if (options.publish) {
      if (record.state !== "measured") return outcome = { state: record.state, record, refusal: "invalid_publication" };
      const published = publishedRecord(record, { definition, assetNames: context.assetNames }), json = JSON.stringify(published, null, 2) + "\n", text = renderSummary(published);
      if (scanRecordForDenied(published, inputs.denySet).length || scanForDenied(json, inputs.denySet).length || scanForDenied(text, inputs.denySet).length) throw new Error("comparison publication contains a denied input value", { cause: comparisonFailure(2) });
      pendingPublication = { json, text };
    }
    return outcome = { state: record.state, record, ...(pendingPublication ? { pendingPublication } : {}) };
  } catch (error) {
    if (error.cause?.route === SCALAR_ROUTE_FAILURE && scalar && inputs && context) {
      checkSignal();
      const record = { architecture: ARCHITECTURE, state: "refused_reference_route", started: startedAt,
        input_class: inputClass,
        input_identity: inputs.identity, binary_sha256: context.binary_sha256 || null, metrics: {},
        ...(context.calibrationFrame ? { calibration_frame: context.calibrationFrame } : {}),
        machine: context.host || hostClass(os),
        workloads: Object.fromEntries(Object.entries(inputs.selections).map(([id, selection]) =>
          [id, { state: selection.state, count: selection.count }])),
        refusals: [RUN_REFUSALS.reference_route.message] };
      const bodies = await scalarOutputs(record, inputs, context, definition);
      await writePair(join(out, "comparison.json"), join(out, "comparison.txt"), bodies.json, bodies.text);
      return outcome = { state: record.state, record, refusal: "reference_route" };
    }
    if (error.cause?.marker === COMPARISON_FAILURE) {
      error.safeMessage = error.message; error.exitCode = error.cause.exitCode;
      throw error;
    }
    const safe = new Error("comparison could not complete", { cause: comparisonFailure(1) });
    safe.safeMessage = safe.message; safe.exitCode = 1; throw safe;
  } finally {
    const cleanup = await Promise.allSettled([
      ...(context?.actors ? [...context.actors].map((actor) => Promise.resolve().then(() => actor.close())) : []),
      ...(context?.close ? [Promise.resolve().then(() => context.close())] : []),
      ...(temp ? [rm(temp, { recursive: true, force: true })] : []),
      rm(lock, { recursive: true, force: true }),
    ]);
    if (outcome && interrupted) outcome.interrupted = interrupted;
    if (!outcome || interrupted || context?.cleanupFailed || cleanup.some((result) => result.status === "rejected")) {
      if (outcome) outcome.cleanupFailed = true;
      await Promise.allSettled(artifacts.map((name) => rm(join(out, name), { force: true })));
    }
    process.removeListener("SIGINT", sigint); process.removeListener("SIGTERM", sigterm);
  }
}

/** The real tracked replacement occurs only after owned cleanup succeeds.
 * Destination injection is for filesystem unit controls, not CLI acceptance. */
export async function publishComparison(result, destination = repoPath("docs", "benchmarks")) {
  if (result?.cleanupFailed || result?.state !== "measured") throw new Error("publication requires successful measured cleanup", { cause: comparisonFailure(1) });
  const pending = result.pendingPublication;
  if (!pending || Object.keys(pending).sort().join(",") !== "json,text" ||
      typeof pending.json !== "string" || !pending.json.endsWith("\n") ||
      typeof pending.text !== "string" || !pending.text) throw new Error("publication has no validated prepared pair", { cause: comparisonFailure(2) });
  try {
    const { VARIANT_ASSET_NAMES: assetNames } = await import(pathToFileURL(repoPath("tools", "oracle", "build-page.mjs")).href);
    const definition = loadComparison(await readFile(benchPath("comparison.json"), "utf8"));
    const published = publishedRecord(result.record, { definition, assetNames });
    if (pending.json !== JSON.stringify(published, null, 2) + "\n" || pending.text !== renderSummary(published)) throw new Error();
  } catch {
    throw new Error("publication needs the exact validated scalar comparison pair", { cause: comparisonFailure(2) });
  }
  await mkdir(destination, { recursive: true });
  await writePair(join(destination, "cornerstone-comparison.json"), join(destination, "cornerstone-comparison.md"), pending.json, pending.text);
}

/** Only locally constructed fixed refusal messages cross the CLI boundary.
 * Foreign I/O or browser errors may contain input paths or header values. */
export async function runComparison(options = {}, services = {}) {
  try {
    const result = await executeComparison(options, services);
    if (result.interrupted) throw new Error("comparison interrupted", { cause: comparisonFailure(result.interrupted === "SIGINT" ? 130 : 143) });
    if (result.cleanupFailed) throw new Error("comparison cleanup did not finish", { cause: comparisonFailure(1) });
    if (result.refusal) {
      if (!Object.hasOwn(RUN_REFUSALS, result.refusal)) throw new Error("the comparison refusal was not recognized", { cause: comparisonFailure(2) });
      const refusal = RUN_REFUSALS[result.refusal];
      throw new Error(refusal.message, { cause: comparisonFailure(refusal.exitCode) });
    }
    if (result.pendingPublication) await publishComparison(result);
    return result;
  }
  catch (error) {
    if (error.cause?.marker === COMPARISON_FAILURE) {
      error.safeMessage = error.message; error.exitCode = error.cause.exitCode;
      throw error;
    }
    const safe = new Error("comparison could not complete", { cause: comparisonFailure(1) });
    safe.safeMessage = safe.message; safe.exitCode = 1; throw safe;
  }
}

function scalarRouteRefusal() {
  return new Error(RUN_REFUSALS.reference_route.message, { cause: { ...comparisonFailure(2), route: SCALAR_ROUTE_FAILURE } });
}

async function readScalarReferenceState(actor, phase) {
  if (actor.side !== "cornerstone" || !actor.context?.scalarReferenceVariant) return null;
  try {
    const { state, snapshot, refused } = await actor.page.evaluate(() => {
      const status = document.getElementById("status");
      return {
        snapshot: window.__bench.snapshot(),
        state: window.__bench.scalarReferenceState(),
        refused: status?.textContent === "The selected series could not be displayed." ||
          status?.hasAttribute("data-reference-refused") === true,
      };
    });
    if (refused !== false || !Number.isSafeInteger(snapshot?.index) ||
        !Number.isSafeInteger(snapshot.commitSequence) || !Number.isSafeInteger(snapshot.generation) ||
        (phase === "ready"
          ? snapshot.commitSequence !== 0 || snapshot.index !== -1 || snapshot.generation !== 0 || snapshot.blank !== true
          : snapshot.commitSequence <= 0 || snapshot.index < 0 || snapshot.generation <= 0 || snapshot.blank !== false)) {
      throw new Error();
    }
    return validateScalarReferenceState(state, actor.context.scalarReferenceVariant, phase);
  } catch {
    throw scalarRouteRefusal();
  }
}

async function observeScalarRoute(actor, phase, metric, workload, condition, trial_index) {
  const reference_state = await readScalarReferenceState(actor, phase);
  if (reference_state === null) return;
  actor.context.routeObservations.push(Object.freeze({ side: actor.side, metric, workload, condition, trial_index, reference_state }));
}
