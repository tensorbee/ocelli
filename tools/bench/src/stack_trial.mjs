// F-322. Serve the pinned trial frontend on loopback with synthetic Study routes.
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFile, writeFile, mkdir } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join, resolve, sep } from "node:path";
import { parseArgs } from "node:util";
import { chromium } from "playwright";
import { generated } from "../../../packages/core/browser/stack-fixtures.mjs";
import { processCost, singleView } from "./stack_single.mjs";
import { isEntryPoint } from "./paths.mjs";
import { debugModules, figureRefusal } from "./stack_view_driver.mjs";

const trial = "966ff9d808a030806c803f9397e9619b0977bb18";
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css",
  ".wasm": "application/wasm", ".woff2": "font/woff2", ".svg": "image/svg+xml" };

export function validColdCensus(counts) {
  return counts.length === 200 && counts.every((count) => count === 1);
}

export function summarize(rows) {
  assert.equal(rows.length, 3);
  function median(key) {
    const values = rows.map((row) => row[key]);
    assert.ok(values.every(Number.isFinite));
    return values.sort((a, b) => a - b)[1];
  }
  const fps = median("count") / 10;
  const p95 = median("p95");
  const stepP95 = median("stepP95");
  return { fps, p50: median("p50"), p95, stepP50: median("stepP50"), stepP95,
    pass: fps >= 29.5 && p95 <= 33.4 && stepP95 <= 33.4 };
}

function routes(second, first) {
  const data = new Map(Object.entries({
    "/api/app/state": { initialised: true, dev: false },
    "/api/auth/whoami": { authenticated: true, username: "synthetic", role: "Admin" },
    "/api/auth/permissions": { permissions: ["view.working", "view.original", "mask.edit", "mask.approve"] },
    "/api/auth/theme": { theme: null },
    "/api/workspace/services": { worker: "running", listener: "up", pacs: "up" },
    "/api/workflow/studies/1/accession": { accession: "SYN_ORIG" },
    "/api/workflow/status": { studies: [{ accession: "SYN_ORIG", study_id: 1 }] },
    "/api/workflow/worklist": { patients: [{ studies: [{ pseudo_accession: "SYN_PSEUDO", study_id: 1 }] }] },
    "/api/admin/face-boxes/SYN_ORIG": { accession: "SYN_ORIG", series: {} },
  }));
  const files = new Map();
  for (const [view, modality, uid] of [["orig", first, "2.25.10"], ["pseudo", second, "2.25.20"]]) {
    const accession = "SYN_" + view.toUpperCase();
    const url = "/api/studies/" + accession;
    data.set(url, { view, accession, modalities: modality, orig_accession: "SYN_ORIG",
      pseudo_accession: "SYN_PSEUDO", anon_accession: null, series: [{ kind: "PRIMARY", modality,
        description: "Synthetic", instance_count: 100, is_image: true, series_uid: uid, series_number: 1 }] });
    const instances = Array.from({ length: 100 }, (_, i) => {
      const sop = uid + "." + (i + 1);
      files.set("/files/" + accession + "/" + uid + "/" + sop + ".dcm",
        generated("/" + modality.toLowerCase() + "/" + i + ".dcm"));
      return { sop_uid: sop };
    });
    data.set(url + "/series/" + uid + "/instances", { series_uid: uid, instances });
  }
  return { data, files };
}

function serve(root, second, appDist, first) {
  const { data, files } = routes(second, first);
  const counts = new Map(Array.from(files.keys(), (path) => [path, 0]));
  const server = createServer(async (req, res) => {
    try {
      const path = new URL(req.url, "http://127.0.0.1").pathname;
      res.setHeader("cache-control", "no-store");
      if (data.has(path)) return res.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify(data.get(path)));
      if (files.has(path)) {
        counts.set(path, counts.get(path) + 1);
        return res.writeHead(200, { "content-type": "application/dicom" }).end(files.get(path));
      }
      const vendor = path.startsWith("/vendor/");
      const base = vendor ? join(root, "static/vendor") : appDist;
      const name = vendor ? path.slice(8) :
        path.startsWith("/app/assets/") ? path.slice(5) : "index.html";
      const asset = resolve(base, name);
      if ((!vendor && !path.startsWith("/app/")) || !asset.startsWith(base + sep)) return res.writeHead(404).end();
      const bytes = await readFile(asset);
      res.writeHead(200, { "content-type": types[extname(asset)] ?? "application/octet-stream" }).end(bytes);
    } catch {
      res.writeHead(404).end();
    }
  });
  const digest = createHash("sha256");
  for (const [path, bytes] of files) digest.update(path).update(bytes);
  return { server, counts, inputs: digest.digest("hex") };
}

/* global localStorage, HTMLCanvasElement, window, document, performance, Worker, scrollX, scrollY */
// Observe production calls without changing the application bundle.
function observe(single) {
  localStorage.setItem("ws.cine.fps", "30");
  const canvases = new WeakMap();
  const transfer = HTMLCanvasElement.prototype.transferControlToOffscreen;
  HTMLCanvasElement.prototype.transferControlToOffscreen = function () {
    const surface = transfer.call(this);
    canvases.set(surface, this);
    return surface;
  };
  // cine.tsx arms the next tick synchronously after advancing the
  // shared index. Observe that common origin even on a prefetch join.
  const schedule = window.setTimeout;
  let step = -1;
  let advanced;
  window.setTimeout = function (callback, delay, ...args) {
    if (window.measuring && delay === 1000 / 30) {
      step++;
      advanced = performance.now();
    }
    return schedule(callback, delay, ...args);
  };
  window.legacyGeometry = () => [...document.querySelectorAll('[data-stack-renderer="legacy"]')].map((node) => {
    const cs = window.cornerstone;
    const vp = cs.getViewport(node);
    const img = cs.getImage(node);
    const points = [[0, 0], [0.5, 0.5], [img.columns / 2, img.rows / 2],
      [img.columns / 4, img.rows * 0.75], [img.columns, img.rows]];
    const box = node.getBoundingClientRect();
    return { voi: vp.voi, invert: vp.invert, width: img.columns, height: img.rows,
      points: points.map(([x, y]) => {
        const pixel = cs.pixelToCanvas(node, { x, y });
        const inverse = cs.pageToPixel(node, pixel.x + box.left + scrollX, pixel.y + box.top + scrollY);
        return { x, y, pixel, inverse };
      }) };
  });
  const streams = new Map();
  window.readTrial = () => [...document.querySelectorAll("[data-viewer-image] canvas")].map((canvas) =>
    ({ width: canvas.clientWidth, height: canvas.clientHeight, device: [canvas.width, canvas.height],
      source: canvas.trialSource, state: canvas.trialState && Array.from(new Uint8Array(canvas.trialState)), rows: streams.get(canvas) ?? [] }));
  function present(canvas, index, start, resident) {
    if (!streams.has(canvas)) streams.set(canvas, []);
    const row = { index, start, end: performance.now(), resident, step, advanced };
    if (single) {
      row.css = [canvas.clientWidth, canvas.clientHeight];
      row.device = [canvas.width, canvas.height];
    }
    streams.get(canvas).push(row);
  }
  window.Worker = class extends Worker {
    constructor(...args) {
      super(...args);
      this.addEventListener("message", ({ data }) => {
        if (single && data.kind === "displayed" && data.ok && data.state) this.canvas.trialState = data.state;
        if (data.kind !== "presented" && data.kind !== "shown") return;
        if (!data.ok || (data.kind === "shown" && !data.resident)) return;
        const request = this.pending;
        if (!request || (data.kind === "shown" ? request.id !== data.id : (request.index !== data.index || request.epoch !== data.epoch))) {
          if (!window.measuring || !this.canvas?.isConnected) return;
          throw new Error("unexpected presentation " + JSON.stringify([request?.index, data.kind, data.index, request?.id, data.id]));
        }
        this.canvas.trialState = data.state;
        this.canvas.trialSource = [data.facts.columns, data.facts.rows];
        present(this.canvas, request.index, request.start, data.kind === "shown");
        this.pending = null;
      });
    }
    postMessage(message, ...args) {
      if (message.kind === "bind") this.canvas = canvases.get(message.canvas);
      if (message.kind === "show" || message.kind === "request") {
        this.pending = { index: message.index, id: message.id, epoch: message.epoch, start: performance.now() };
      }
      super.postMessage(message, ...args);
    }
  };
  // The vendor exposes loadAndCacheImage as a getter. Observe the call
  // on the facade the application receives, leaving the module intact.
  const pending = new Map();
  let facade;
  Object.defineProperty(window, "cornerstone", {
    configurable: true,
    get: () => facade,
    set(cs) {
      facade = Object.create(cs, {
        loadAndCacheImage: { value(id) {
          pending.set(id, performance.now());
          return cs.loadAndCacheImage(id);
        } },
      });
    },
  });
  function rendered({ target, detail }) {
    const id = detail.image.imageId;
    if (!pending.has(id)) return;
    const index = Number(id.match(/\.(\d+)\.dcm/)[1]) - 1;
    present(target.querySelector("canvas"), index, pending.get(id), null);
    pending.delete(id);
  }
  if (single) {
    document.addEventListener("cornerstoneimagerendered", rendered, true);
    window.addEventListener("blur", () => { window.lostFocus = true; });
    document.addEventListener("visibilitychange", () => { if (document.hidden) window.lostFocus = true; });
  }
  window.watchLegacy = () => {
    pending.clear();
    for (const node of document.querySelectorAll("[data-stack-renderer]")) {
      node.addEventListener("cornerstoneimagerendered", rendered);
    }
  };
}

export function measure({ rows, width, height }, start, resident) {
  assert.equal(width, 512);
  assert.equal(height, 512);
  const timed = rows.filter((row) => row.end >= start && row.end < start + 10000);
  assert.ok(timed.length, "no completed shows");
  let skipped = 0;
  const gaps = [];
  const elapsed = [];
  const times = timed.map((row, i) => {
    assert.ok(Number.isFinite(row.start) && row.end >= row.start);
    assert.ok(Number.isInteger(row.index) && row.index >= 0 && row.index < 100);
    assert.ok(Number.isInteger(row.step) && row.step > 0 && row.step % 100 === row.index,
      "presentation does not match the shared cine index");
    assert.ok(row.advanced <= row.start, "load predates the shared step");
    elapsed.push(row.end - row.advanced);
    if (i) {
      const gap = row.end - timed[i - 1].end;
      assert.ok(gap >= 0);
      gaps.push(gap);
      const advance = (row.index - timed[i - 1].index + 100) % 100;
      assert.ok(advance > 0 && advance < 50, "duplicate or stale presentation");
      skipped += advance - 1;
    }
    if (resident) assert.equal(row.resident, true, "resident miss");
    return row.end - row.start;
  }).sort((a, b) => a - b);
  elapsed.sort((a, b) => a - b);
  gaps.sort((a, b) => a - b);
  return { skipped, gapP95: gaps[Math.ceil(gaps.length * 0.95) - 1] ?? null,
    maxGap: gaps.at(-1) ?? null, count: times.length, stepP50: elapsed[Math.ceil(times.length / 2) - 1],
    stepP95: elapsed[Math.ceil(times.length * 0.95) - 1], p50: times[Math.ceil(times.length / 2) - 1],
    p95: times[Math.ceil(times.length * 0.95) - 1] };
}

// CDP counts CPU seconds across Chrome processes including worker threads.
// RSS includes shared mappings. Keep it separate from the worker memory bound.
async function snapshot(session) {
  const started = performance.now();
  const { processInfo } = await session.send("SystemInfo.getProcessInfo");
  const processes = await Promise.all(processInfo.map(async ({ id, type, cpuTime }) => {
    const status = await readFile("/proc/" + id + "/status", "utf8");
    const rssKiB = Number(status.match(/^VmRSS:\s+(\d+)/m)?.[1]);
    assert.ok(Number.isFinite(rssKiB) && Number.isFinite(cpuTime));
    return { id, type, cpuTime, rssKiB };
  }));
  return { started, ended: performance.now(), processes: processes.sort((a, b) => a.id - b.id) };
}

// Per-channel differences describe the legacy display, without applying
// a new tolerance or treating it as a replacement for the pixel oracle.
export function pixelDifference(reference, candidate) {
  assert.equal(reference.length, candidate.length);
  assert.ok(reference.length && reference.length % 4 === 0);
  let different = 0;
  let maximum = 0;
  for (let i = 0; i < reference.length; i += 4) {
    let delta = 0;
    for (let c = i; c < i + 4; c++) delta = Math.max(delta, Math.abs(reference[c] - candidate[c]));
    if (delta) different++;
    maximum = Math.max(maximum, delta);
  }
  return { different, maximum };
}

async function run(browser, root, second, engine, appDist, dpr, single = false) {
  const { server, counts, inputs } = serve(root, second, appDist, single ? second : "CT");
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  const page = await browser.newPage({ deviceScaleFactor: dpr, viewport: { width: 1560, height: 960 } });
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  try {
    await page.addInitScript(observe, single);
    const singleSession = single && await browser.newBrowserCDPSession();
    if (single) await page.bringToFront();
    const blank = single && await snapshot(singleSession);
    const layout = "[data-viewer-image]{width:512px!important;height:512px!important;flex:none!important}";
    if (single) {
      await page.addInitScript((css) => {
        document.addEventListener("DOMContentLoaded", () => {
          const style = document.createElement("style");
          style.textContent = css;
          document.head.append(style);
        }, { once: true });
      }, layout);
    }
    await page.goto("http://127.0.0.1:" + server.address().port + "/app/study/orig/s1?stackRenderer=" + engine);
    if (!single) await page.addStyleTag({ content: layout });
    if (single) {
      const actions = await singleView(page, engine, counts, blank, () => snapshot(singleSession), dpr);
      await singleSession.detach();
      assert.deepEqual(errors, []);
      assert.equal(await page.getByTestId("dicom-viewport").getAttribute("data-stack-renderer"), engine);
      return { engine, modality: second, inputs, blank, actions };
    }
    // Establish the CT display before linking. Racing two initial fits can
    // otherwise choose the PT scale for both panels on just one renderer.
    await page.getByTestId("wl-readout").first().filter({ hasText: /^W / }).waitFor();
    await page.getByRole("button", { name: "Split", exact: true }).click();
    await page.locator("[data-viewer-image] canvas").nth(1).waitFor();
    await page.waitForFunction(() => [...document.querySelectorAll('[data-testid="wl-readout"]')]
      .filter((node) => node.textContent.startsWith("W ")).length === 2);
    assert.deepEqual(await page.getByTestId("dicom-viewport").evaluateAll((views) =>
      views.map((v) => v.dataset.stackRenderer)), [engine, engine]);
    await page.bringToFront();
    // The linked window labels can appear before the second image.
    // Starting playback then can supersede the first fetch on one side.
    await page.waitForFunction((renderer) => {
      const panels = [...document.querySelectorAll("[data-stack-renderer]")];
      if (panels.length !== 2) return false;
      if (renderer === "legacy") return panels.every((p) => window.cornerstone.getEnabledElement(p).image);
      const views = window.readTrial();
      return views.length === 2 && views.every((v) => v.rows.at(-1)?.index === 0);
    }, engine);
    await page.locator('[data-testid="image-loading"], [data-testid="slice-loading"]').first().waitFor({ state: "detached" });
    if (engine === "legacy") await page.evaluate(() => window.watchLegacy());
    assert.deepEqual([...counts.values()], Array.from({ length: 200 }, (_, i) => Number(i % 100 === 0)),
      "only the opening slice of each stack may be loaded before Play");
    const session = await browser.newBrowserCDPSession();
    const before = await snapshot(session);
    await page.exposeFunction("trialCensus", () => [...counts.values()]);
    const result = await page.evaluate(async () => {
      let lost = !document.hasFocus() || document.hidden;
      window.addEventListener("blur", () => { lost = true; });
      document.addEventListener("visibilitychange", () => { lost = true; });
      // Observe the actual Study loading elements, including those that
      // appear briefly between two playback steps. Never hide the overlay.
      const indicators = [];
      const active = new Map();
      const watch = new window.MutationObserver((changes) => {
        for (const change of changes) {
          for (const node of change.addedNodes) {
            const kind = node.dataset?.testid;
            if (kind !== "image-loading" && kind !== "slice-loading") continue;
            const event = { kind, start: performance.now(), end: null };
            indicators.push(event);
            active.set(node, event);
          }
          for (const node of change.removedNodes) {
            const event = active.get(node);
            if (event) event.end = performance.now();
            active.delete(node);
          }
        }
      });
      watch.observe(document.body, { childList: true, subtree: true });
      window.measuring = true;
      const start = performance.now() + 1000;
      document.querySelector('[aria-label="Play"]').click();
      const delay = (ms) => new Promise((done) => setTimeout(done, ms));
      await delay(11000);
      const coldCounts = await window.trialCensus();
      // Slow baselines can take longer than the timed interval to visit
      // every index. Never credit these extra requests to the cold census.
      while (window.readTrial().some(({ rows }) => new Set(rows.map((row) => row.index)).size < 100)) {
        if (performance.now() - start > 60000 || window.readTrial().some((v) => v.rows.length === 0)) {
          throw new Error("incomplete warm pass: " + window.readTrial().map((v) => v.rows.length));
        }
        await delay(250);
      }
      const warmCounts = await window.trialCensus();
      const warm = performance.now() + 1000;
      await delay(11000);
      watch.disconnect();
      window.measuring = false;
      document.querySelector('[aria-label="Pause"]').click();
      return { indicators, lost, start, warm, coldCounts, warmCounts, views: window.readTrial() };
    });
    const after = await snapshot(session);
    await session.detach();
    // Freeze timing before rewinding. Compare coordinates on the same
    // source slice even when the two players have different throughput.
    await page.getByRole("button", { name: "Stop", exact: true }).click();
    await page.waitForFunction(() => window.readTrial().every((view) => view.rows.at(-1)?.index === 0));
    const geometry = await page.evaluate(async () => {
      // Let the transferred canvas reach the placeholder before reading.
      await new Promise((done) => window.requestAnimationFrame(() => window.requestAnimationFrame(done)));
      const canvases = [...document.querySelectorAll("[data-viewer-image] canvas")];
      const opening = await Promise.all(window.readTrial().map(async ({ state, source, rows }, i) => {
        const canvas = canvases[i];
        const copy = document.createElement("canvas");
        copy.width = canvas.width;
        copy.height = canvas.height;
        const context = copy.getContext("2d");
        context.drawImage(canvas, 0, 0);
        const pixels = context.getImageData(0, 0, copy.width, copy.height).data;
        if (!pixels.some((v, offset) => offset % 4 === 0 && v !== pixels[0])) throw new Error("constant raster");
        const hash = await window.crypto.subtle.digest("SHA-256", pixels);
        const rgba = Array.from(new Uint8Array(hash), (v) => v.toString(16).padStart(2, "0")).join("");
        const bytes = window.devicePixelRatio === 1 ? new Uint8Array(pixels.buffer).toBase64() : undefined;
        return { index: rows.at(-1).index, state, source, rgba, bytes };
      }));
      const legacy = window.legacyGeometry();
      return { legacy, opening };
    });
    const frames = result.views.reduce((n, view) =>
      n + view.rows.filter((frame) => frame.end >= result.start - 1000).length, 0);
    const cost = processCost(before, after, frames);
    assert.deepEqual(errors, []);
    assert.equal(result.lost, false, "focus lost");
    assert.equal(result.views.length, 2);
    for (const view of result.views) {
      assert.deepEqual(view.device, engine === "ocelli" ? [512 * dpr, 512 * dpr] : [512, 512]);
    }
    const census = [...counts.values()];
    assert.deepEqual(census, result.warmCounts, "fetch during resident window");
    let cold;
    let resident;
    try {
      cold = result.views.map((view) => measure(view, result.start, false));
      resident = result.views.map((view) => measure(view, result.warm, engine === "ocelli"));
    } catch (error) {
      // Keep the rows a failed check judged, so a rare failure can be read
      // afterwards. The check itself is unchanged and still fails the run.
      if (failureDir) {
        await mkdir(failureDir, { recursive: true });
        await writeFile(join(failureDir, "failed-" + engine + "-" + second + "-" + Date.now() + ".json"),
          JSON.stringify({ engine, second, start: result.start, warm: result.warm, rows: result.views.map((view) => view.rows) }));
      }
      throw error;
    }
    console.log(engine, second, { cold, resident, indicators: result.indicators.length, missing: result.coldCounts.filter((n) => !n).length,
      repeated: result.coldCounts.filter((n) => n > 1).length });
    return { engine, second, inputs, ...result, ...geometry, census, cold, resident, before, after, ...cost };
  } finally {
    await page.close();
    server.close();
  }
}

// Compare against the pinned app's runtime Cornerstone transforms. This
// workload uses integral and half-integral coordinates, with no tolerance.
async function compareGeometry(legacy, opening) {
  const { cameraImageToCanvas, cameraCanvasToImage } = await import("../../../packages/core/dist/stack-view.js");
  const { readViewportState } = await import("../../../packages/core/dist/viewport.js");
  assert.deepEqual(opening.source, [legacy.width, legacy.height]);
  const state = readViewportState(Uint8Array.from(opening.state));
  assert.ok(state);
  assert.equal(state.voiCenter, legacy.voi.windowCenter);
  assert.equal(state.voiWidth, legacy.voi.windowWidth);
  assert.equal(Boolean(state.flags & 1), legacy.invert);
  assert.equal(legacy.points.length, 5);
  for (const { x, y, pixel, inverse } of legacy.points) {
    assert.deepEqual(inverse, { x, y });
    assert.deepEqual(cameraImageToCanvas(state.camera, x, y), pixel, "image to canvas");
    assert.deepEqual(cameraCanvasToImage(state.camera, pixel.x, pixel.y), inverse, "canvas to image");
  }
}

export async function compareViewport(reference, candidate, matched) {
  assert.equal(reference.engine, "legacy");
  assert.equal(candidate.engine, "ocelli");
  assert.equal(reference.second, candidate.second);
  assert.equal(reference.inputs, candidate.inputs, "input identity");
  assert.equal(reference.legacy.length, 2);
  for (const [side, legacy] of reference.legacy.entries()) {
    const view = candidate.views[side];
    if (matched) assert.deepEqual(view.device, reference.views[side].device, "backing resolution");
    const opening = candidate.opening[side];
    assert.equal(opening.index, 0);
    assert.equal(reference.opening[side].index, 0);
    await compareGeometry(legacy, opening);
  }
}

let failureDir = null;

async function main() {
  const { values } = parseArgs({ options: { app: { type: "string" }, out: { type: "string" },
    single: { type: "boolean" }, baseline: { type: "string" }, matched: { type: "boolean" }, candidate: { type: "string" }, diagnostic: { type: "boolean" } } });
  failureDir = values.out ? resolve(values.out) : null;
  const app = resolve(values.app);
  const root = join(app, "src/dicom_tools/viewer");
  const git = (...args) => execFileSync("git", ["-C", app, ...args], { encoding: "utf8" }).trim();
  assert.equal(git("rev-parse", "HEAD"), trial);
  assert.equal(git("status", "--porcelain"), "");
  const candidate = values.candidate && resolve(values.candidate);
  assert.equal(figureRefusal("stack trial", { platform: process.platform, tiers: ["C"] }), null);
  const hash = async (file) => createHash("sha256").update(await readFile(file)).digest("hex");
  const original = join(root, "app_dist");
  const assets = join(candidate ?? original, "assets/ocelli");
  const renderPath = join(assets, "ocelli_wasm_bg.wasm");
  const decodePath = join(assets, "decode/ocelli_wasm_bg.wasm");
  assert.deepEqual(await debugModules([renderPath, decodePath]), [], "release WASM required");
  const dpr = values.matched ? 1 : 2;
  const identity = { trial, dpr,
    cornerstone: await hash(join(root, "static/vendor/cornerstone-2.6.1.min.js")),
    tree: git("rev-parse", "HEAD:src/dicom_tools/viewer/app_dist"),
    candidate: Boolean(candidate) };
  await mkdir(values.out, { recursive: true });
  const browser = await chromium.launch({ channel: "chrome", headless: false });
  try {
    assert.equal(browser.version(), process.env.OCELLI_F262_CHROME_VERSION);
    if (values.single) {
      assert.ok(candidate && !values.diagnostic && !values.baseline, "--single requires a candidate and the original checkout");
      for (let i = 0; i < 3; i++) {
        for (const modality of ["CT", "PT"]) {
          const order = ["legacy", "before", "after"];
          let inputs;
          const observations = {};
          for (const label of order.slice(i).concat(order.slice(0, i))) {
            const engine = label === "legacy" ? "legacy" : "ocelli";
            const dist = label === "after" ? candidate : original;
            const row = await run(browser, root, modality, engine, dist, dpr, true);
            observations[label] = row.actions;
            inputs ??= row.inputs;
            assert.equal(row.inputs, inputs);
            const render = engine === "ocelli" ? await hash(join(dist, "assets/ocelli/ocelli_wasm_bg.wasm")) : null;
            const record = { ...identity, candidate: label === "after", browser: browser.version(), label, render, ...row };
            await writeFile(join(values.out, label + "-" + modality + "-" + i + ".json"),
              JSON.stringify(record) + "\n", { flag: "wx" });
            console.log(label, modality, i, row.actions.map((a) => a.elapsedMs));
          }
          for (const [index, action] of observations.legacy.entries()) {
            for (const label of ["before", "after"]) {
              await compareGeometry(action.geometry, observations[label][index].geometry);
            }
          }
        }
      }
      return;
    }
    const runs = [];
    for (let i = 0; i < (values.diagnostic ? 1 : 3); i++) {
      for (const second of ["CT", "PT"]) {
        const referencePixels = [];
        for (const engine of values.diagnostic ? ["ocelli"] : ["legacy", "ocelli"]) {
          const appDist = engine === "ocelli" && candidate ? candidate : original;
          const row = await run(browser, root, second, engine, appDist, dpr);
          const file = engine + "-" + second + "-" + i + ".json";
          if (values.matched && !values.diagnostic) {
            for (const [side, view] of row.opening.entries()) {
              const pixels = Buffer.from(view.bytes, "base64");
              delete view.bytes;
              assert.equal(pixels.length, 512 * 512 * 4);
              if (engine === "legacy") referencePixels.push(pixels);
              else view.legacyDifference = pixelDifference(referencePixels[side], pixels);
            }
          }
          runs.push(row);
          await writeFile(join(values.out, file),
            JSON.stringify({ ...identity,
              render: engine === "ocelli" ? await hash(renderPath) : null,
              decode: engine === "ocelli" ? await hash(decodePath) : null,
              html: await hash(join(appDist, "index.html")), browser: browser.version(), ...row }) + "\n", { flag: "wx" });
          if (values.baseline) {
            const prior = JSON.parse(await readFile(join(values.baseline, file), "utf8"));
            assert.equal(prior.engine, engine);
            assert.equal(prior.second, second);
            assert.equal(prior.trial, trial);
            assert.equal(prior.cornerstone, identity.cornerstone);
            assert.equal(prior.browser, browser.version());
            assert.equal(prior.inputs, row.inputs);
            assert.equal(prior.candidate, false);
            if (engine === "legacy" || prior.dpr === dpr) {
              assert.deepEqual(row.opening.map((v) => v.rgba), prior.opening.map((v) => v.rgba), "opening pixels changed");
            }
          }
          if (engine === "ocelli" && !values.diagnostic) {
            await compareViewport(runs.at(-2), row, values.matched);
          }
          if (!validColdCensus(row.coldCounts)) console.error("REFUSED cold fetch census", engine, second);
        }
      }
    }
    if (!values.diagnostic) {
      for (const { engine, second } of runs.slice(0, 4)) {
        const group = runs.filter((r) => r.engine === engine && r.second === second);
        const pixels = group[0].opening.map((view) => view.rgba);
        for (const row of group) assert.deepEqual(row.opening.map((view) => view.rgba), pixels, "unstable opening pixels");
        for (const mode of ["cold", "resident"]) {
          if (mode === "cold" && group.some((row) => !validColdCensus(row.coldCounts))) {
            process.exitCode = 1;
            continue;
          }
          for (const side of [0, 1]) {
            const summary = summarize(group.map((r) => r[mode][side]));
            console.log(engine, second, mode, side, summary);
            if (engine === "ocelli" && !summary.pass) process.exitCode = 1;
          }
        }
      }
    }
  } finally {
    await browser.close();
  }
}

if (isEntryPoint(import.meta.url)) await main();
