// Synthetic PS3.3 C.7.6.2.1.1 and C.11.1 signed acquired planes.
/* global promptVolumeReady, volumeTurnAbout, volumeReturnPoint, promptFlight,
  volumeWorker, volumeSend, volumeNextId:writable, volumeViewportSeries, promptGesture */
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ensureViewerBinary, reportedBuild, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { browserWindowOptions, GPU_ARGS, GPU_COUNT_WRAP, TIER_C_ARGS } from "./gpu_env.mjs";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { choosePicker } from "./select-picker.mjs";
import { signedSlice } from "./volume-ray.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const script = "examples/folder-viewer/tests/browser/prompted-segmentation.mjs";
const control = "#seg-prompt-point";
const expectedCases = {
  A: "local-onnx-point-box-propagation",
  B: "local-onnx-webgl2-refusal",
  C: "local-onnx-cpu-refusal",
};
const expectedPoint = [[], [
  "00000000", "00000000", "00000001", "11111111", "11111111", "11111111",
], []];
const expectedBox = [
  ["00000000", "00000000", "00000000", "00000011", "11111111", "11111111"],
  ["00000000", "00000000", "00000000", "00111111", "11111111", "11111111"],
  ["00000000", "00000000", "00000000", "11111111", "11111111", "11111111"],
];
const noMask = Array(6).fill("00000000");
// Instance Number orders these frames as z=2, 0, 1. The model always
// uses spatial z=0, 1, 2, so treating the stack position as z fails.
const stackAtZ = [1, 2, 0];
const channel = "ocelli-f134-synthetic-provider-lifecycle";
// ONNX IR 8, opset 13. MatMul scalar bias = dot(prompt,
// [5,-1,-3,5,-2,-4,6,-6]). Add to each stored sample. At seed slice 1,
// point (3,2) gives bias -12 and box (5,4) to (1,0) gives bias -17.
const model = "CAg6+gEKJAoGcHJvbXB0Cgxjb2VmZmljaWVudHMSBGJpYXMiBk1hdE11bAocCgdzYW1wbGVzCgRiaWFzEgZzY29yZXMiA0FkZBIVb2NlbGxpLXByb21wdC1jb250cm9sKjYICAgBEAFCDGNvZWZmaWNpZW50c0ogAACgQAAAgL8AAEDAAACgQAAAAMAAAIDAAADAQAAAwMBaJQoHc2FtcGxlcxIaChgIARIUCgIIAQoCCAEKAggDCgIIBgoCCAhaGAoGcHJvbXB0Eg4KDAgBEggKAggBCgIICGIkCgZzY29yZXMSGgoYCAESFAoCCAEKAggBCgIIAwoCCAYKAggIQgIQDQ==";

const symbolicModel = "CAg6mgIKJAoGcHJvbXB0Cgxjb2VmZmljaWVudHMSBGJpYXMiBk1hdE11bAocCgdzYW1wbGVzCgRiaWFzEgZzY29yZXMiA0FkZBIVb2NlbGxpLXByb21wdC1jb250cm9sKjYICAgBEAFCDGNvZWZmaWNpZW50c0ogAACgQAAAgL8AAEDAAACgQAAAAMAAAIDAAADAQAAAwMBaNQoHc2FtcGxlcxIqCigIARIkCgIIAQoCCAEKBxIFZGVwdGgKCBIGaGVpZ2h0CgcSBXdpZHRoWhgKBnByb21wdBIOCgwIARIICgIIAQoCCAhiNAoGc2NvcmVzEioKKAgBEiQKAggBCgIIAQoHEgVkZXB0aAoIEgZoZWlnaHQKBxIFd2lkdGhCAhAN";
// Valid ONNX Add with a single input and the wrong volume shape.
const incompatibleModel = "CAg6iwEKHAoHc2FtcGxlcwoEYmlhcxIGc2NvcmVzIgNBZGQSDHZvbHVtZS1hdGxhcyoQCAEQAUIEYmlhc0oEAAAAQVolCgdzYW1wbGVzEhoKGAgBEhQKAggBCgIIAQoCCAMKAggCCgIIAmIkCgZzY29yZXMSGgoYCAESFAoCCAEKAggBCgIIAwoCCAIKAggCQgIQDQ==";

const observeWorker = `
(() => {
  const get = OffscreenCanvas.prototype.getContext;
  OffscreenCanvas.prototype.getContext = function (kind, ...args) {
    const context = get.call(this, kind, ...args);
    if (kind === "webgl2" && context) {
      const info = context.getExtension("WEBGL_debug_renderer_info");
      const renderer = info && context.getParameter(info.UNMASKED_RENDERER_WEBGL);
      console.log("[prompt-webgl2] " + JSON.stringify({ renderer }));
    }
    return context;
  };
  if (self.GPUAdapter) {
    const request = self.GPUAdapter.prototype.requestDevice;
    self.GPUAdapter.prototype.requestDevice = async function (descriptor) {
      const device = await request.call(this, descriptor);
      if (descriptor?.label === "ocelli device") {
        const { vendor, architecture, device: model, description, isFallbackAdapter } = this.info;
        console.log("[prompt-webgpu] " + JSON.stringify({ vendor, architecture, model, description, isFallbackAdapter }));
      }
      return device;
    };
  }
  const read = File.prototype.arrayBuffer;
  File.prototype.arrayBuffer = function (...args) {
    if (this.name.endsWith("-prompt.onnx")) console.log("[model-read] " + this.name);
    return read.apply(this, args);
  };
})();
`;

async function addSeries(folder, series) {
  for (const z of [2, 0, 1]) {
    const bytes = signedSlice(series, z, 8, 6, (x, y) => x + 10 * y + 4 * z - 18);
    const instanceNumber = Buffer.from([0x20, 0, 0x13, 0, 0x49, 0x53, 2, 0]);
    const at = bytes.indexOf(instanceNumber);
    assert.ok(at >= 0 && bytes.indexOf(instanceNumber, at + 1) === -1);
    bytes[at + instanceNumber.length] = 0x31 + stackAtZ[z];
    // PS3.3 C.7.6.16.2.1.1, preserve the declared 2 mm slice thickness in the SEG.
    const studyTag = bytes.indexOf(Buffer.from([0x20, 0, 0x0d, 0, 0x55, 0x49]));
    assert.ok(studyTag > 132);
    const thickness = Buffer.from([0x18, 0, 0x50, 0, 0x44, 0x53, 2, 0, 0x32, 0x20]);
    const pixelTag = bytes.indexOf(Buffer.from([0xe0, 0x7f, 0x10, 0, 0x4f, 0x57]));
    assert.ok(pixelTag > studyTag);
    const textTag = (element, vr, value) => {
      const padded = value.length % 2 ? value + " " : value;
      const header = Buffer.alloc(8);
      header.writeUInt16LE(0x0028);
      header.writeUInt16LE(element, 2);
      header.write(vr, 4);
      header.writeUInt16LE(padded.length, 6);
      return Buffer.concat([header, Buffer.from(padded)]);
    };
    // PS3.3 C.8.20.2.2: z=0 retains earlier lossy history despite the
    // explicit lossless transfer syntax and its absence from a seed-only mask.
    const loss = z === 0 ? [
      textTag(0x2110, "CS", "01"), textTag(0x2112, "DS", "5"),
      textTag(0x2114, "CS", "ISO_10918_1"),
    ] : [];
    await writeFile(join(folder, `${series}-${2 - z}.dcm`),
      Buffer.concat([bytes.subarray(0, studyTag), thickness,
        bytes.subarray(studyTag, pixelTag), ...loss, bytes.subarray(pixelTag)]));
  }
}

async function openAcquired(page, folder) {
  await page.locator("#folder").setInputFiles(folder);
  await page.waitForFunction(() => {
    const vp = viewports[activeCell];
    return vp?.paintedImage && vp.paintedImage === currentImage(vp);
  });
  await choosePicker(page, page.locator(".cell.active .mpr-select"), "acquired");
  await page.waitForFunction(() => promptVolumeReady(viewports[activeCell]));
}

async function slice(page, spatialZ) {
  const index = stackAtZ[spatialZ];
  const getIndex = () => page.evaluate(() => viewports[activeCell].mprShownSnap.index);
  const bounds = await page.locator(".cell.active canvas.mpr-plane").boundingBox();
  assert.ok(bounds);
  await page.mouse.move(bounds.x + bounds.width / 2, bounds.y + bounds.height / 2);
  for (let current = await getIndex(); current !== index; current = await getIndex()) {
    await page.mouse.wheel(0, current < index ? 110 : -110);
    await page.waitForFunction(old => {
      const vp = viewports[activeCell];
      return vp.mprShownSnap?.index !== old && promptVolumeReady(vp);
    }, current);
  }
}

async function prompt(page, points, propagate = false) {
  await page.locator("#seg-prompt-propagate").setChecked(propagate);
  await page.locator(points.length === 1 ? control : "#seg-prompt-box").click();
  const positions = await page.evaluate(centres => {
    const vp = viewports[activeCell];
    const box = volumePlaneBox(vp);
    const turn = volumeTurnAbout(vp);
    return centres.map(([x, y]) => {
      const at = volumePlaneClient(vp.mprFacts, box, x + 0.5, y + 0.5);
      return volumeReturnPoint(turn, at.x, at.y);
    });
  }, points);
  await page.mouse.move(positions[0].x, positions[0].y);
  if (positions.length === 1) {
    await page.mouse.down();
    await page.mouse.up();
  } else {
    await page.mouse.down();
    await page.mouse.move(positions[1].x, positions[1].y);
    await page.mouse.up();
  }
}

async function mask(page, expected) {
  const screenshot = await page.locator(".cell.active canvas.mpr-plane").screenshot();
  const result = await page.evaluate(async png => {
    const bytes = Uint8Array.from(window.atob(png), byte => byte.charCodeAt(0));
    const bitmap = await window.createImageBitmap(new window.Blob([bytes], { type: "image/png" }));
    const probe = new window.OffscreenCanvas(bitmap.width, bitmap.height);
    const ink = probe.getContext("2d", { willReadFrequently: true });
    ink.drawImage(bitmap, 0, 0);
    bitmap.close();
    return Array.from({ length: 6 }, (_, y) => Array.from({ length: 8 }, (_, x) => {
      const [r, g, b] = ink.getImageData(
        Math.floor((x + 0.5) * probe.width / 8), Math.floor((y + 0.5) * probe.height / 6), 1, 1,
      ).data;
      return b - r > 45 && g - r > 30 ? "1" : "0";
    }).join(""));
  }, screenshot.toString("base64"));
  assert.deepEqual(result, expected);
  return result;
}

async function status(page, expected) {
  await page.waitForFunction(text => document.getElementById("seg-prompt-status").textContent === text, expected);
}

async function observeLifecycle(page, url, assets) {
  await page.route(request => request.pathname === "/lib/gpu-inference.js" && !request.search, async route => {
    const actual = await route.fetch();
    if (assets) assert.equal(createHash("sha256").update(await actual.body()).digest("hex"), assets["/lib/gpu-inference.js"]);
    await route.fulfill({ response: actual, body: `
      import { runGpuInference as run } from "/lib/gpu-inference.js?f134-original=1";
      const channel = new BroadcastChannel(${JSON.stringify(channel)});
      let hold = false, resume, inject = false;
      channel.onmessage = ({ data }) => {
        if (data === "arm") { hold = true; channel.postMessage("armed"); }
        if (data === "arm-error") { inject = true; channel.postMessage("armed-error"); }
        if (data === "resume") { resume?.(); resume = null; }
      };
      export async function runGpuInference(request, currentDevice) {
        const device = currentDevice();
        const queue = device.queue;
        const submit = queue.submit;
        if (inject) {
          inject = false;
          queue.submit = function (...args) {
            queue.submit = submit;
            device.createBuffer({ size: 4, usage: 0 }).destroy();
            channel.postMessage("invalid-submission");
            return submit.apply(queue, args);
          };
        }
        try {
          const result = await run(request, currentDevice);
          if (hold) {
            hold = false;
            const released = new Promise(resolve => { resume = resolve; });
            channel.postMessage("held");
            await released;
          }
          return result;
        } finally {
          if (queue.submit !== submit) queue.submit = submit;
        }
      }
    ` });
  });
  // Use a fresh worker so the interposer is installed through the normal module import.
  await page.goto(url);
  await page.evaluate(name => {
    window.promptLifecycle = new window.BroadcastChannel(name);
    window.promptLifecycleMessages = [];
    window.promptLifecycle.onmessage = ({ data }) => window.promptLifecycleMessages.push(data);
  }, channel);
}

async function waitLifecycle(page, message) {
  await page.waitForFunction(token => window.promptLifecycleMessages.includes(token), message);
}

async function armLifecycle(page) {
  await page.evaluate(() => {
    window.promptLifecycleMessages.length = 0;
    window.promptLifecycle.postMessage("arm");
  });
  await waitLifecycle(page, "armed");
}

async function lateReply(page, startChange) {
  await armLifecycle(page);
  await prompt(page, [[5, 4], [1, 0]], true);
  await waitLifecycle(page, "held");
  const id = await page.evaluate(() => promptFlight.id);
  try {
    await startChange();
  } finally {
    await page.evaluate(() => window.promptLifecycle.postMessage("resume"));
  }
  await staleReply(page, id);
}

async function staleReply(page, id) {
  const ended = await page.waitForFunction(id => window.promptReplies.find(row => row.id === id), id);
  assert.deepEqual(await ended.evaluate(reply => [reply.ok, reply.name]), [false, "gpu-inference-stale"]);
}

async function configurePage(page, url, tier, assets) {
  const devices = [];
  const reads = [];
  const runtime = [];
  const adapters = [];
  page.on("console", entry => {
    const line = entry.text();
    if (line.startsWith("[gpucount]")) devices.push(line);
    if (line.startsWith("[model-read]")) reads.push(line);
    for (const provider of ["webgpu", "webgl2"]) {
      const prefix = "[prompt-" + provider + "] ";
      if (line.startsWith(prefix)) adapters.push({ provider, ...JSON.parse(line.slice(prefix.length)) });
    }
  });
  page.on("request", request => {
    if (new URL(request.url()).pathname.startsWith("/lib/onnxruntime-web/")) runtime.push(request.url());
  });
  await page.route("**/volume-worker.js", async route => {
    const response = await route.fetch();
    const bytes = await response.body();
    if (assets) assert.equal(createHash("sha256").update(bytes).digest("hex"), assets["/volume-worker.js"]);
    const withoutWebGpu = tier !== "A" ? "Object.defineProperty(self.navigator, 'gpu', { value: undefined });" : "";
    // Chrome can expose software WebGL2 even in headless CPU tests. Force
    // its absence in the dedicated worker before observing the real route.
    const withoutWebGl = tier === "C" ? `
      {
        const getContext = OffscreenCanvas.prototype.getContext;
        OffscreenCanvas.prototype.getContext = function (kind, ...args) {
          return kind === "webgl2" ? null : getContext.call(this, kind, ...args);
        };
      }
    ` : "";
    await route.fulfill({
      response, body: withoutWebGpu + withoutWebGl + GPU_COUNT_WRAP + observeWorker + bytes.toString("utf8"),
    });
  });
  await page.goto(url);
  return { devices, reads, runtime, adapters };
}

async function observePromptReplies(page) {
  await page.evaluate(() => {
    window.promptReplies = [];
    volumeWorker.addEventListener("message", ({ data }) => {
      if (data.kind === "prompt") window.promptReplies.push(data);
    });
  });
}

async function chooseModel(page, name = "local-prompt.onnx", input = model) {
  if (await page.locator("#seg-prompt").getAttribute("open") === null) {
    await page.locator("#seg-prompt summary").click();
  }
  await page.locator("#seg-prompt-model").setInputFiles({
    name, mimeType: "application/octet-stream", buffer: Buffer.from(input, "base64"),
  });
}

async function lifecycle(page, url, folder, assets) {
  await observeLifecycle(page, url, assets);
  await openAcquired(page, folder);
  await page.locator("#sidebar-tab-segmentation").click();
  await chooseModel(page);
  await slice(page, 1);
  await observePromptReplies(page);
  await prompt(page, [[3, 2]]);
  await status(page, "Slice mask applied.");
  await lateReply(page, async () => {
    await prompt(page, [[3, 2]]);
    await page.evaluate(() => new Promise(resolve => {
      const vp = viewports[activeCell];
      volumeSend({ kind: "acquired-facts", id: volumeNextId++, viewport: vp.cell,
        series: volumeViewportSeries(vp), generation: vp.mprGeneration }, null, resolve);
    }));
  });
  await status(page, "Slice mask applied.");
  await mask(page, expectedPoint[1]);

  let queued;
  await lateReply(page, async () => {
    await prompt(page, [[4, 2]]);
    queued = await page.evaluate(() => promptFlight.id);
    await slice(page, 2);
    await slice(page, 1);
  });
  await staleReply(page, queued);
  await mask(page, expectedPoint[1]);

  await page.evaluate(() => window.promptLifecycle.postMessage("arm-error"));
  await waitLifecycle(page, "armed-error");
  await prompt(page, [[5, 4], [1, 0]], true);
  await waitLifecycle(page, "invalid-submission");
  await status(page, "The model could not produce a mask.");
  await mask(page, expectedPoint[1]);

  await lateReply(page, async () => {
    await choosePicker(page, page.locator(".cell.active .mpr-select"), "stack");
    await page.waitForFunction(() => !viewports[activeCell].mprMode);
  });
  await choosePicker(page, page.locator(".cell.active .mpr-select"), "acquired");
  await page.waitForFunction(() => promptVolumeReady(viewports[activeCell]));
  await slice(page, 1);
  await mask(page, noMask);
  await lateReply(page, async () => {
    const previous = await page.evaluate(() => viewports[activeCell].mprResidency);
    await page.locator("#series-list button", { hasText: "#65" }).first().click();
    await page.waitForFunction(() => viewports[activeCell].seriesKey === "uid:2.25.255065");
    const modes = page.locator(".cell.active .mpr-select");
    if (!await page.evaluate(() => viewports[activeCell].mprMode)) await choosePicker(page, modes, "acquired");
    await page.waitForFunction(old => {
      const vp = viewports[activeCell];
      return vp.mprResidency !== old && promptVolumeReady(vp);
    }, previous);
  });
  await slice(page, 1);
  await mask(page, noMask);
  await prompt(page, [[5, 4], [1, 0]], true);
  await status(page, "Volume mask applied.");
  await mask(page, expectedBox[1]);
  return { newer: true, queuedRevision: true, gpuError: true, released: true, replaced: true, retry: true };
}

const exportControl = "#seg-prompt-export";
const cargoManifest = await readFile(new URL("../../../../Cargo.toml", import.meta.url), "utf8");
const engineVersion = /^version = "([^"]+)"$/mu.exec(cargoManifest)?.[1];
assert.ok(engineVersion, "workspace package version");
const modelDigest = createHash("sha256").update(Buffer.from(model, "base64")).digest("hex");

async function authorExport(page) {
  await page.locator("#seg-prompt-name").fill("Fixture model");
  await page.locator("#seg-prompt-version").fill("2.4");
  await page.locator("#seg-prompt-operator").fill("Operator fixture");
}

// Independent Explicit VR Little Endian fixture inspection. The known tag
// and VR prefixes are independent of the product's DICOM decoder.
function values(bytes, group, element, vr) {
  const wide = vr === "OB";
  const header = Buffer.alloc(wide ? 8 : 6);
  header.writeUInt16LE(group);
  header.writeUInt16LE(element, 2);
  header.write(vr, 4, "ascii");
  const out = [];
  for (let offset = bytes.indexOf(header, 132); offset !== -1; offset = bytes.indexOf(header, offset + 1)) {
    const at = offset + header.length;
    const length = wide ? bytes.readUInt32LE(at) : bytes.readUInt16LE(at);
    const start = at + (wide ? 4 : 2);
    assert.ok(start + length <= bytes.length);
    out.push(bytes.subarray(start, start + length));
  }
  return out;
}

async function assertPromptExport(page, expected, coordinates, propagated) {
  const path = page.waitForEvent("download");
  await page.locator(exportControl).click();
  const download = await path;
  assert.equal(download.suggestedFilename(), "ocelli-prompted-seg.dcm");
  await status(page, "Prompted DICOM SEG downloaded.");
  const bytes = await readFile(await download.path());
  assert.equal(bytes.subarray(128, 132).toString("ascii"), "DICM");
  const text = (group, element, vr) => values(bytes, group, element, vr)
    .map(value => value.toString("utf8").replace(/[ \0]+$/u, ""));
  assert.deepEqual(text(0x0066, 0x0036, "LO"), ["Fixture model"]);
  assert.deepEqual(text(0x0066, 0x0031, "LO"), ["2.4"]);
  assert.deepEqual(text(0x0070, 0x0084, "PN"), ["Operator fixture"]);
  const [parameters] = text(0x0066, 0x0032, "LT").map(value => JSON.parse(value));
  assert.deepEqual(parameters, {
    schema: 1, kind: propagated ? "Box" : "Point",
    seed: [coordinates[0], coordinates[1], 1], end: coordinates.slice(2),
    seedSource: "2.25.255064.2", propagate: propagated,
    engineVersion, modelSha256: modelDigest,
  });
  const [pixels] = values(bytes, 0x7fe0, 0x0010, "OB");
  const [count] = text(0x0028, 0x0008, "IS");
  assert.equal(Number(count), expected.length);
  const bits = expected.flat().join("");
  const actual = Array.from(bits, (_, i) => String((pixels[i >> 3] >> (i % 8)) & 1)).join("");
  assert.equal(actual, bits);
  assert.deepEqual(text(0x0028, 0x2110, "CS"), ["01"]);
  assert.deepEqual(text(0x0028, 0x2112, "DS"), ["5"]);
  assert.deepEqual(text(0x0028, 0x2114, "CS"), ["ISO_10918_1"]);
  const sourceUids = text(0x0008, 0x1155, "UI");
  assert.deepEqual(sourceUids.slice(0, 3), ["2.25.255064.1", "2.25.255064.2", "2.25.255064.3"]);
  assert.deepEqual(sourceUids.slice(-expected.length),
    propagated ? ["2.25.255064.1", "2.25.255064.2", "2.25.255064.3"] : ["2.25.255064.2"]);
  return { count: Number(count), seedSource: parameters.seedSource };
}

async function staleExport(page) {
  const stamp = await page.evaluate(() => {
    const vp = viewports[activeCell];
    return { series: volumeViewportSeries(vp), viewport: vp.cell,
      generation: vp.mprGeneration, residencyId: vp.mprResidency, attempt: vp.mprCaptureSent };
  });
  const malformed = await page.evaluate(source => new Promise(resolve => {
    volumeSend({ kind: "prompt-export", id: volumeNextId++, ...source,
      outputUids: ["2.25.6501", "2.25.6501", "2.25.6503"], createdSeconds: 1767225600,
    }, null, resolve);
  }), stamp);
  assert.equal(malformed.ok, false);
  assert.equal(malformed.bytes, undefined);
  assert.equal(await page.locator(exportControl).isEnabled(), true);
  await slice(page, 0);
  assert.equal(await page.locator(exportControl).isEnabled(), false);
  const refusal = await page.evaluate(source => new Promise(resolve => {
    volumeSend({ kind: "prompt-export", id: volumeNextId++, ...source,
      outputUids: ["2.25.6501", "2.25.6502", "2.25.6503"], createdSeconds: 1767225600,
    }, null, resolve);
  }), stamp);
  assert.deepEqual([refusal.ok, refusal.name], [false, "gpu-inference-stale"]);
  assert.equal(refusal.bytes, undefined);
  await slice(page, 1);
  return true;
}

async function prove(chromium, url, folder, tier, assets) {
  const approved = process.env.OCELLI_F262_CHROME_VERSION;
  const cpuArgs = approved ? ["--disable-3d-apis", "--disable-gpu", "--disable-webgl"] : TIER_C_ARGS;
  const browser = await chromium.launch({
    ...browserWindowOptions(Boolean(approved)),
    args: tier === "C" ? cpuArgs : GPU_ARGS,
  });
  try {
    if (approved) assert.equal(browser.version(), approved);
    const page = await browser.newPage({ viewport: { width: 1400, height: 980 } });
    page.setDefaultTimeout(12000);
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    const observed = await configurePage(page, url, tier, assets);
    await openAcquired(page, folder);
    await page.locator("#sidebar-tab-segmentation").click();
    await chooseModel(page);
    await slice(page, 1);
    await observePromptReplies(page);
    const action = await observeImagesControl(page, url, page, control);
    assert.deepEqual([observed.reads.length, observed.runtime.length], [0, 0]);
    const gpu = observed.devices.some(line => line.startsWith("[gpucount] device ok"));
    const gl = observed.adapters.some(adapter => adapter.provider === "webgl2");
    assert.ok(observed.devices.some(line => /^\[gpucount\] (installed|absent)$/u.test(line)));
    assert.equal(gpu ? "A" : gl ? "B" : "C", tier, JSON.stringify(observed.devices));
    const backend = tier === "C" ? { provider: "cpu", gpu: false, gl: false }
      : observed.adapters.find(adapter => adapter.provider === (tier === "A" ? "webgpu" : "webgl2"));
    verifyBackend(tier, backend);
    if (tier === "A") {
      await page.locator("#seg-prompt-box").click();
      const canvas = await page.locator(".cell.active canvas.mpr-plane").boundingBox();
      assert.ok(canvas);
      await page.mouse.move(canvas.x + canvas.width / 2, canvas.y + canvas.height / 2);
      await page.mouse.down();
      await page.waitForFunction(() => promptGesture !== null);
      // Deliver a pointer event so pending capture becomes active before releasing it.
      await page.mouse.move(canvas.x + canvas.width / 2 + 1, canvas.y + canvas.height / 2);
      await page.evaluate(() => wrap.releasePointerCapture(promptGesture.pointer));
      await page.mouse.move(2, 2);
      await page.mouse.up();
      await status(page, "The box was cancelled.");
      assert.deepEqual([observed.reads.length, observed.runtime.length], [0, 0]);
    }
    await prompt(page, [[3, 2]]);
    if (tier !== "A") {
      await status(page, "Prompting requires Tier A WebGPU.");
      const [reply] = await page.evaluate(() => window.promptReplies);
      assert.deepEqual([reply.ok, reply.name, reply.tier], [false, "gpu-inference-unavailable", tier]);
      assert.deepEqual([observed.reads.length, observed.runtime.length], [0, 0]);
      await mask(page, noMask);
      assert.equal(await page.locator(exportControl).isEnabled(), false);
      assert.deepEqual(errors, []);
      return { action, witness: { tier, backend, refused: reply.name, reads: 0, runtime: 0 } };
    }

    await status(page, "Slice mask applied.");
    assert.equal(observed.reads.length, 1);
    assert.ok(observed.runtime.length > 0);
    const point = [null, await mask(page, expectedPoint[1]), null];
    assert.equal(await page.locator(exportControl).isEnabled(), false);
    await authorExport(page);
    await prompt(page, [[3, 2]]);
    await status(page, "Slice mask applied.");
    await page.locator("#seg-prompt-version").fill("Edited after apply");
    await page.locator("#seg-prompt-operator").fill("Different operator");
    const singleExport = await assertPromptExport(page, [expectedPoint[1]], [3, 2, 3, 2], false);
    const obsolete = await staleExport(page);
    await slice(page, 0);
    point[0] = await mask(page, noMask);
    await slice(page, 2);
    point[2] = await mask(page, noMask);
    await slice(page, 1);
    await authorExport(page);
    await prompt(page, [[5, 4], [1, 0]], true);
    await status(page, "Volume mask applied.");
    const volumeExport = await assertPromptExport(page, expectedBox, [1, 0, 5, 4], true);
    const box = [null, await mask(page, expectedBox[1]), null];
    await slice(page, 0);
    box[0] = await mask(page, expectedBox[0]);
    await slice(page, 2);
    box[2] = await mask(page, expectedBox[2]);
    await chooseModel(page, "bad-prompt.onnx", "AA==");
    await prompt(page, [[3, 2]]);
    await status(page, "This ONNX model could not run on WebGPU.");
    await mask(page, expectedBox[2]);
    await chooseModel(page, "wrong-shape-prompt.onnx", incompatibleModel);
    await prompt(page, [[3, 2]]);
    await status(page, "The model signature or volume dimensions are incompatible.");
    await mask(page, expectedBox[2]);

    await chooseModel(page, "symbolic-prompt.onnx", symbolicModel);
    await slice(page, 1);
    await prompt(page, [[3, 2]]);
    await status(page, "Slice mask applied.");
    await mask(page, expectedPoint[1]);

    const lifecycleProof = await lifecycle(page, url, folder, assets);
    assert.deepEqual(errors, []);
    return { action, witness: { tier, backend, point, box, lifecycle: lifecycleProof,
      export: { single: singleExport, volume: volumeExport, obsolete }, modelSha256: modelDigest } };
  } finally {
    await browser.close();
  }
}

async function main() {
  const args = process.argv.slice(2);
  assert.ok(args.length === 1 && ["--device", "--cpu"].includes(args[0]));
  const invocation = "prompted-segmentation/" + args[0].slice(2);
  const tiers = args[0] === "--device" ? ["A", "B"] : ["C"];
  const scratch = await mkdtemp(join(tmpdir(), "ocelli-prompted-segmentation-"));
  let server;
  try {
    const binary = process.env.OCELLI_SEG_VIEWER || await ensureViewerBinary("release", true);
    const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
    assert.ok(!runId || process.env.OCELLI_SEG_VIEWER, "prompt receipt needs the pinned release");
    const assets = runId && JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
    const { chromium } = await loadPlaywright();
    const folder = join(scratch, "synthetic");
    await mkdir(folder);
    await addSeries(folder, 64);
    await addSeries(folder, 65);
    server = await startViewer(binary);
    assert.equal(await reportedBuild(server.url), "release");
    const served = assets && await observeServedAssets(server.url, assets);
    const binarySha256 = createHash("sha256").update(await readFile(binary)).digest("hex");
    for (const tier of tiers) {
      const { action, witness } = await prove(chromium, server.url, folder, tier, assets);
      console.log("F-134 " + JSON.stringify(witness));
      if (assets) {
        assert.equal(await observeServedAssets(server.url, assets), served);
        console.log(receiptPrefix + JSON.stringify({ runId, invocation, name: expectedCases[tier],
          tier, action, witness, binarySha256, servedAssetsSha256: served }));
      }
    }
  } finally {
    await stopViewer(server?.child);
    await rm(scratch, { recursive: true, force: true });
  }
}

function verifyBackend(tier, backend) {
  const software = /swiftshader|llvmpipe|softpipe|software|basic render|warp|apple software/iu;
  assert.ok(backend, "the volume worker supplied no backend witness");
  if (tier === "A") {
    assert.equal(backend.provider, "webgpu");
    assert.equal(backend.isFallbackAdapter, false);
    const identity = [backend.vendor, backend.architecture, backend.model, backend.description]
      .filter(value => typeof value === "string" && value.trim()).join(" ");
    assert.ok(identity && !software.test(identity), "WebGPU adapter identity is missing or software");
  } else if (tier === "B") {
    assert.equal(backend.provider, "webgl2");
    assert.ok(typeof backend.renderer === "string" && backend.renderer.trim() &&
      !/^(?:WebKit WebGL|WebGL(?: 2(?:\.0)?)?|ANGLE)$/iu.test(backend.renderer.trim()) &&
      !software.test(backend.renderer), "an unmasked physical WebGL2 renderer is required");
  } else {
    assert.deepEqual(backend, { provider: "cpu", gpu: false, gl: false });
  }
}

export function normalizePromptedSegmentation(stdout, { before, after, status, signal }) {
  assert.equal(status, 0);
  assert.equal(signal, null);
  assert.deepEqual(before, after);
  assert.equal(before.script, script);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, /^[a-f0-9]{32}$/u);
  for (const key of ["artifactDigest", "binarySha256", "servedAssetsSha256", "scriptSha256"]) {
    assert.match(before[key], /^[a-f0-9]{64}$/u);
  }
  const rows = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  const invocation = before.invocation;
  assert.ok(["prompted-segmentation/device", "prompted-segmentation/cpu"].includes(invocation));
  const tiers = invocation === "prompted-segmentation/device" ? ["A", "B"] : ["C"];
  assert.deepEqual(rows.map(row => row.tier), tiers);
  const viewerEvidence = rows.map(({ name, tier, action, witness, ...identity }) => {
    for (const key of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) {
      assert.equal(identity[key], before[key]);
    }
    assert.equal(name, expectedCases[tier]);
    assert.equal(witness.tier, tier);
    verifyBackend(tier, witness.backend);
    assert.deepEqual(action, { selector: control, visible: true, enabled: true });
    if (tier === "A") {
      assert.deepEqual(witness.point, [noMask, expectedPoint[1], noMask]);
      assert.deepEqual(witness.box, expectedBox);
      assert.deepEqual(witness.lifecycle, { newer: true, queuedRevision: true, gpuError: true, released: true, replaced: true, retry: true });
      assert.deepEqual(witness.export, {
        single: { count: 1, seedSource: "2.25.255064.2" },
        volume: { count: 3, seedSource: "2.25.255064.2" },
        obsolete: true,
      });
      assert.equal(witness.modelSha256, modelDigest);
    } else {
      assert.deepEqual([witness.refused, witness.reads, witness.runtime], ["gpu-inference-unavailable", 0, 0]);
    }
    return { workflow: "prompted-volume-segmentation", invocation, case: name, source: "local", tier,
      provider: witness.backend.provider, control, tree: before.tree,
      artifactDigest: before.artifactDigest, exit: status, visible: true, enabled: true, settled: true,
      forced: tier !== "A", outcome: tier === "A" ? "observed" : "refused",
      ...(tier !== "A" && { refusal: "gpu-inference-unavailable" }),
    };
  });
  return { binding: { ...before }, viewerEvidence, scopedObservations: [] };
}

if (process.argv[1]?.endsWith("/prompted-segmentation.mjs")) {
  main().catch(error => {
    console.error(error.stack || error.message);
    process.exitCode = 1;
  });
}
