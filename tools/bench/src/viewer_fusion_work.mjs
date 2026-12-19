/* global activeViewport, performance, viewports, window */
import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

import * as fixture from "../../../examples/folder-viewer/tests/browser/fusion.mjs";
import { loadPlaywright } from "../../../examples/folder-viewer/tests/browser/aspect.mjs";
import { GPU_ARGS, GPU_COUNT_WRAP } from "../../../examples/folder-viewer/tests/browser/gpu_env.mjs";
import { choosePicker } from "../../../examples/folder-viewer/tests/browser/select-picker.mjs";
import { ensureVolumeGlueBuilt } from "./viewer_mpr_work.mjs";
import { ensureViewerBinary, reportedBuild, startViewer, stopViewer } from "./viewer_work.mjs";
import { opacitySequence, pages, recordOf, summarize } from "./fusion_timing.mjs";

export function installFusionClock() {
  window.__fusionTrace = [];
  window.__fusionClock = { armed: false, result: null, pending: null, prepare: null };
  const clock = window.__fusionClock;
  const NativeWorker = window.Worker;
  window.Worker = class extends NativeWorker {
    constructor(url, options) {
      super(url, options);
      this.isFusionVolume = String(url).endsWith("/volume-worker.js");
    }

    get onmessage() { return super.onmessage; }

    set onmessage(handler) {
      if (!this.isFusionVolume || typeof handler !== "function") {
        super.onmessage = handler;
        return;
      }
      super.onmessage = (event) => {
        const reply = event.data;
        const pending = clock.pending;
        const isReply = pending?.worker === this && reply?.id === pending.request.id;
        const vp = isReply ? viewports[pending.request.viewport] : null;
        const prior = vp?.mprFusion?.presentation;
        handler.call(this, event);
        const ended = isReply ? performance.now() : null;
        window.__fusionTrace.push({ direction: "in", data: reply });
        if (!isReply) {
          const prepare = clock.prepare;
          if (clock.armed && prepare?.worker === this && prepare.request.id === reply?.id && reply.ok === false) {
            clock.armed = false;
            clock.prepare = null;
            clock.result = {
              request: prepare.request, reply, applied: false, reason: String(reply.name ?? "prepare-refused"),
            };
          }
          return;
        }
        const fusion = vp?.mprFusion;
        clock.pending = null;
        clock.result = {
          request: pending.request,
          reply,
          durationMs: ended - pending.started,
          applied: Boolean(fusion?.presentation && fusion.presentation !== prior &&
            fusion.serial === pending.request.serial && activeViewport() === vp),
          opacity: fusion?.applied?.front.opacity,
          extent: [vp?.mprCanvas?.width, vp?.mprCanvas?.height],
          reason: reply.ok === false ? String(reply.name ?? "refused") : null,
        };
      };
    }

    postMessage(message, transfer) {
      if (this.isFusionVolume) {
        const data = { ...message };
        delete data.buffer;
        delete data.canvas;
        window.__fusionTrace.push({ direction: "out", data });
        if (clock.armed && message.kind === "fusion-prepare") {
          clock.prepare = { request: data, worker: this };
        }
        if (clock.armed && message.kind === "fusion") {
          clock.armed = false;
          clock.prepare = null;
          clock.pending = { request: data, worker: this, started: performance.now() };
        }
      }
      return super.postMessage(message, transfer);
    }
  };
}

async function preparePair(page, url, folder) {
  await page.goto(url);
  await page.locator("#folder").setInputFiles(folder);
  await page.locator("#series-list button").nth(1).waitFor();
  await page.locator("#ribbon-tab-compare").click();
  await page.locator("#layout").click();
  await page.getByRole("menuitem", { name: "2 by 1", exact: true }).click();
  await fixture.selectSeries(page, 1, 2);
  const front = await fixture.settleAcquired(page, 1, 0);
  await fixture.selectSeries(page, 0, 1);
  await page.locator("#scrub").evaluate((input) => {
    input.valueAsNumber = 1;
    input.dispatchEvent(new window.Event("input", { bubbles: true }));
  });
  await page.waitForFunction(() => viewports[0].viewIndex === 1 && Number(viewports[0].paintedImage?.info?.instanceNumber) === 2);
  const back = await fixture.settleAcquired(page, 0, 1);
  assert.notEqual(back.residencyId, front.residencyId);
  const extent = await page.evaluate(() => {
    const canvas = viewports[0].mprCanvas;
    return [canvas.width, canvas.height];
  });
  return { viewport: 0, generation: back.generation, back: back.residencyId, front: front.residencyId, extent };
}

export async function issue(page, action) {
  await page.evaluate(() => {
    const clock = window.__fusionClock;
    if (clock.pending || clock.armed) throw new Error("a fusion timing request is already unresolved");
    clock.result = null;
    clock.armed = true;
  });
  await action();
  const witness = await page.waitForFunction(() => window.__fusionClock.result);
  return witness.jsonValue();
}

const WEBGPU_COUNTER = `
(() => {
  if (!self.GPU || !self.navigator.gpu) return;
  const request = self.GPU.prototype.requestAdapter;
  self.GPU.prototype.requestAdapter = async function (...args) {
    const adapter = await request.apply(this, args);
    if (adapter) {
      const info = adapter.info;
      const name = [info?.vendor, info?.architecture, info?.description].filter(Boolean).join(" ");
      if (info?.isFallbackAdapter === false && name && !/swiftshader|llvmpipe|software/i.test(name)) {
        console.log("[gpucount] WebGPU hardware " + name);
      }
    }
    return adapter;
  };
})();
`;

export function observedTier(lines) {
  const webgpu = lines.some((line) => line.includes("WebGPU hardware"));
  const device = lines.some((line) => line.includes("device ok ocelli device"));
  if (webgpu && device) return "A";
  if (lines.some((line) => line.includes("WebGL2") && !/swiftshader|llvmpipe|software/i.test(line))) return "B";
  return "unidentified";
}

async function onePage(browser, url, folder, tier, mode) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 960 } });
  page.setDefaultTimeout(30000);
  const lines = [];
  page.on("console", (message) => {
    if (message.text().startsWith("[gpucount] ")) lines.push(message.text());
  });
  await page.addInitScript(installFusionClock);
  await page.route("**/volume-worker.js", async (route) => {
    const response = await route.fetch();
    const prefix = tier === "B" ? fixture.WEBGL_WRAP : WEBGPU_COUNTER;
    await route.fulfill({ response, body: prefix + GPU_COUNT_WRAP + await response.text() });
  });
  const attempts = [];
  try {
    const pair = await preparePair(page, url, folder);
    const beforeOffer = await page.evaluate(() => window.__fusionTrace.length);
    const sweep = page.locator('.cell[data-cell="0"] .fusion-overlay');
    const first = await issue(page, () => choosePicker(page, sweep, "1"));
    const admitted = recordOf({ ...first, tier: observedTier(lines) }, tier, pair);
    if (!admitted.valid) return [admitted];
    if (mode === "first") attempts.push(admitted);

    const stagedAgain = await page.evaluate((offset) => window.__fusionTrace.slice(offset).some(({ direction, data }) =>
      direction === "out" && ["stage", "bytes", "construct", "fusion-local-bytes"].includes(data.kind)), beforeOffer);
    assert.equal(stagedAgain, false, "the measured pair was already resident");
    await fixture.checkPixels(page, first.reply.rect, [0, 128, 255, 255]);
    if (mode === "first") return attempts;

    const opacity = page.locator('.cell[data-cell="0"] input[aria-label="Fusion overlay opacity"]');
    const offer = (value) => opacity.evaluate((input, next) => {
      input.valueAsNumber = next;
      input.dispatchEvent(new window.Event("input", { bubbles: true }));
    }, value);
    const warm = await issue(page, () => offer(0.25));
    const warmed = recordOf({ ...warm, tier: observedTier(lines) }, tier,
      { ...pair, opacity: 0.25, uploads: first.reply.sampleUploads });
    if (!warmed.valid) return [warmed];
    await fixture.checkPixels(page, warm.reply.rect, [0, 64, 255, 255]);
    for (const value of opacitySequence) {
      const sample = await issue(page, () => offer(value));
      const result = recordOf({ ...sample, tier: observedTier(lines) }, tier,
        { ...pair, opacity: value, uploads: warm.reply.sampleUploads });
      attempts.push(result);
      if (!result.valid) break;
    }
    if (attempts.length === opacitySequence.length && attempts.at(-1).valid) {
      await fixture.checkPixels(page, attempts.at(-1).reply.rect, [0, 64, 255, 255]);
    }
    return attempts;
  } catch (error) {
    return [...attempts, { valid: false, reason: String(error.message), tier: observedTier(lines) }];
  } finally {
    await page.close();
  }
}

export function qualifiedFusionResult(summary, chromium, tier) {
  const { value, ...detail } = JSON.parse(JSON.stringify(summary,
    (_, member) => typeof member === "bigint" ? member.toString() : member));
  detail.chromium = chromium;
  detail.profile = "release";
  if (value === null) {
    throw new Error("F-254 unqualified acquisition " + JSON.stringify(detail));
  }
  return { value, detail, instrument: { chromium, tier } };
}

export async function runFusion(mode, { build, tier = process.env.OCELLI_F254_TIER || "A" } = {}) {
  assert.ok(tier === "A" || tier === "B", "select an equipped F-254 Tier A or B");
  assert.ok(mode === "first" || mode === "opacity");
  await ensureVolumeGlueBuilt();
  const binary = await ensureViewerBinary("release", build);
  const folder = await mkdtemp(join(tmpdir(), "ocelli-f254-ac16-"));
  try {
    fixture.writeFusionFolder(folder, true, false, 16);
    const server = await startViewer(binary);
    try {
      assert.equal(await reportedBuild(server.url), "release");
      const { chromium } = await loadPlaywright();
      const browser = await chromium.launch({ args: tier === "A" ? GPU_ARGS : fixture.WEBGL_ARGS });
      try {
        const group = [];
        for (let index = 0; index < pages; index += 1) group.push(await onePage(browser, server.url, folder, tier, mode));
        return qualifiedFusionResult(summarize(tier, group, mode), browser.version(), tier);
      } finally {
        await browser.close();
      }
    } finally {
      await stopViewer(server.child);
    }
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
}
