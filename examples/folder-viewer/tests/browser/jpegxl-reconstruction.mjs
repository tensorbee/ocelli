/* global MessagePort, getComputedStyle, remoteOwner, requestAnimationFrame, self */
// F-259 ordinary synthetic RGB and monochrome canvases on the shipped routes.
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtemp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import http from "node:http";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { ensureViewerBinary, longEl, shortEl, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { newRemoteObservationPage, startSyntheticDicomweb } from "./dicomweb.mjs";

const repo = fileURLToPath(new URL("../../../../", import.meta.url));
const [channel, ...extra] = process.argv.slice(2);
assert.ok(extra.length === 0 && (channel === undefined || channel === "chrome"),
  "usage: node examples/folder-viewer/tests/browser/jpegxl-reconstruction.mjs [chrome]");
const tree = execFileSync("git", ["write-tree"], { cwd: repo, encoding: "utf8" }).trim();
assert.match(tree, /^[0-9a-f]{40}$/);
const suppliedBinary = process.env.F259_VIEWER_BINARY;
const namedRunId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
if (namedRunId) assert.ok(suppliedBinary && channel === undefined,
  "JPEG XL receipt needs its pinned release and registered no-argument selector");
const binary = suppliedBinary ? resolve(suppliedBinary) : await ensureViewerBinary("release", true);
const uid = (suffix) => `2.25.259613${suffix}`;
const study = uid("1");
const series = uid("2");
const sop = "1.2.840.10008.5.1.4.1.1.7";
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const decodePath = "/lib/ocelli-wasm-decode/";

function text(value, nul = false) {
  return Buffer.from(value.length % 2 ? value + (nul ? "\0" : " ") : value, "ascii");
}
function u16(value) {
  const out = Buffer.alloc(2);
  out.writeUInt16LE(value);
  return out;
}
function u32(value) {
  const out = Buffer.alloc(4);
  out.writeUInt32LE(value);
  return out;
}
function item(value) {
  return Buffer.concat([u16(0xfffe), u16(0xe000), u32(value.length), value]);
}

function encapsulate(bytes, specification, instance) {
  const { syntax, components, photometric, allocated, stored, rows, columns } = specification;
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)),
    shortEl(2, 3, "UI", text(instance, true)),
    shortEl(2, 0x10, "UI", text(syntax, true)),
    shortEl(2, 0x12, "UI", text(uid("3"), true)),
  ]);
  const evenBytes = bytes.length % 2 === 0 ? bytes : Buffer.concat([bytes, Buffer.alloc(1)]);
  const pixelData = Buffer.concat([
    u16(0x7fe0), u16(0x0010), Buffer.from("OB"), Buffer.alloc(2), u32(0xffffffff),
    item(Buffer.alloc(0)), item(evenBytes), u16(0xfffe), u16(0xe0dd), u32(0),
  ]);
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", u32(meta.length)), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(instance, true)),
    shortEl(8, 0x60, "CS", text("OT")),
    shortEl(0x20, 0x0d, "UI", text(study, true)), shortEl(0x20, 0x0e, "UI", text(series, true)),
    shortEl(0x20, 0x11, "IS", text("1")), shortEl(0x20, 0x13, "IS", text(instance.slice(-2))),
    shortEl(0x28, 2, "US", u16(components)), shortEl(0x28, 4, "CS", text(photometric)),
    ...(components === 3 ? [shortEl(0x28, 6, "US", u16(0))] : []),
    shortEl(0x28, 0x10, "US", u16(rows)), shortEl(0x28, 0x11, "US", u16(columns)),
    shortEl(0x28, 0x100, "US", u16(allocated)), shortEl(0x28, 0x101, "US", u16(stored)),
    shortEl(0x28, 0x102, "US", u16(stored - 1)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1052, "DS", text("0")), shortEl(0x28, 0x1053, "DS", text("1")),
    pixelData,
  ]);
}

async function freePort() {
  const socket = createServer();
  await new Promise((listen, fail) => {
    socket.once("error", fail);
    socket.listen(0, "127.0.0.1", listen);
  });
  const port = socket.address().port;
  await new Promise((done) => socket.close(done));
  return port;
}

// Forward the native server's headers and body unchanged. Record only hashes
// of actual browser requests, including loads initiated inside a Worker.
async function startRecordingRelay(port, target, observed, nativeTraffic) {
  const server = http.createServer((client, outgoing) => {
    const pathname = new URL(client.url, "http://127.0.0.1").pathname;
    const folderRequest = nativeTraffic.observeFolderBytes && pathname === "/file" && client.method === "POST"
      ? createHash("sha256") : null;
    let submitted;
    if (folderRequest) {
      let bytes = 0;
      client.on("data", chunk => { bytes += chunk.length; folderRequest.update(chunk); });
      client.on("end", () => { submitted = { bytes, sha256: folderRequest.digest("hex") }; });
    }
    const upstream = http.request({
      hostname: "127.0.0.1", port: target, method: client.method, path: client.url,
      headers: client.headers,
    }, (incoming) => {
      if (Object.hasOwn(artifactPaths, pathname) && incoming.statusCode === 200) {
        const digest = createHash("sha256");
        incoming.on("data", (chunk) => digest.update(chunk));
        incoming.on("end", () => observed.set(pathname, digest.digest("hex")));
      }
      if (pathname === "/file" && client.method === "POST" && incoming.statusCode === 200) {
        const chunks = [];
        let bytes = 0;
        incoming.on("data", (chunk) => {
          bytes += chunk.length;
          if (bytes <= 128 * 1024) chunks.push(chunk);
        });
        incoming.on("end", () => {
          try {
            if (bytes > 128 * 1024) throw new Error("native file receipt exceeds its observation bound");
            const received = JSON.parse(Buffer.concat(chunks).toString("utf8"));
            if (folderRequest && !submitted) throw new Error("native reply preceded the selected Folder upload");
            nativeTraffic.posts.push({ fileId: incoming.headers["x-ocelli-file"], sop: received.sopInstanceUid,
              ...(submitted && { submitted }) });
          } catch (error) {
            nativeTraffic.errors.push(error.message);
          }
        });
      }
      if (pathname === "/preview" && incoming.statusCode === 200) {
        nativeTraffic.previews.push({
          fileId: client.headers["x-ocelli-file"],
          columns: Number(incoming.headers["x-ocelli-source-width"] ?? incoming.headers["x-ocelli-width"]),
          rows: Number(incoming.headers["x-ocelli-source-height"] ?? incoming.headers["x-ocelli-height"]),
          frame: incoming.headers["x-ocelli-frame"],
        });
      }
      outgoing.writeHead(incoming.statusCode, incoming.headers);
      incoming.pipe(outgoing);
    });
    upstream.on("error", (error) => outgoing.destroy(error));
    client.pipe(upstream);
  });
  const sockets = new Set();
  server.on("connection", (socket) => {
    sockets.add(socket);
    socket.on("close", () => sockets.delete(socket));
  });
  await new Promise((ready, fail) => {
    server.once("error", fail);
    server.listen(port, "127.0.0.1", ready);
  });
  return async () => {
    for (const socket of sockets) socket.destroy();
    await new Promise((done) => server.close(done));
  };
}

const mono = { components: 1, photometric: "MONOCHROME2", allocated: 8, stored: 8, rows: 288, columns: 512 };
const rgb = { components: 3, photometric: "RGB", allocated: 8, stored: 8, rows: 64, columns: 96 };
const catalogue = [
  ["mono50", mono, 50, "synthetic-multigroup.jpg", "c33dc934b06dfdc3b902aacc9750304d95ab8d77e49b4c91e7a1801c5f556ac1"],
  ["mono111", mono, 111, "synthetic-multigroup.jxl", "f041781eda5fc2625e9850e14b8ff6081b4b50851add5cfce60a7fea75fe9e21"],
  ["rgb50", rgb, 50, "jpeg_baseline_rgb.jpg", "4627a183b3a1de1f862fd599f7a7f6445cd47b13115e6a4fe15c26c1d505c946"],
  ["rgb111", rgb, 111, "jpegxl_recompression.jxl", "cc6fd453a1cb46e20b7720e530aa0a3d27942dcc768787f61562607b2d32ea9a"],
];
const cases = await Promise.all(catalogue.map(async ([name, spec, tag, file, sha256], index) => {
  const payload = await readFile(join(repo, "crates/ocelli-codec/tests/fixtures", file));
  assert.equal(hash(payload), sha256, file);
  const syntax = "1.2.840.10008.1.2.4." + tag;
  const instance = uid(String(index + 10));
  const part10 = encapsulate(payload, { ...spec, syntax }, instance);
  return { name, spec, syntax, file, sha256, uid: instance, part10, part10Sha256: hash(part10) };
}));
const order = [0, 1, 2, 3, 1, 3];
const validRgb = cases[3];
const descriptorMismatch = {
  ...validRgb,
  name: "rgb111-descriptor",
  uid: uid("25"),
  part10: encapsulate(
    await readFile(join(repo, "crates/ocelli-codec/tests/fixtures", validRgb.file)),
    { ...rgb, rows: rgb.rows - 1, syntax: validRgb.syntax },
    uid("25"),
  ),
};
const artifactPaths = {
  "/decode-worker.js": "examples/folder-viewer/src/decode-worker.js",
  "/render-worker.js": "examples/folder-viewer/src/render-worker.js",
  [decodePath + "ocelli_wasm.js"]: "crates/ocelli-wasm/pkg-decode/ocelli_wasm.js",
  [decodePath + "ocelli_wasm_bg.wasm"]: "crates/ocelli-wasm/pkg-decode/ocelli_wasm_bg.wasm",
  "/lib/ocelli-wasm/ocelli_wasm_bg.wasm": "crates/ocelli-wasm/pkg/ocelli_wasm_bg.wasm",
};
const receipt = {
  sourceTreeRecordedByIndex: tree,
  node: process.version,
  platform: process.platform,
  architecture: process.arch,
  binarySha256: hash(await readFile(binary)),
  selectorSha256: hash(await readFile(fileURLToPath(import.meta.url))),
  fixtures: cases.map(({ name, spec, syntax, file, sha256, uid, part10Sha256 }) => ({
    name, spec, syntax, file, sha256, uid, part10Sha256,
  })),
  native: [],
  remote: [],
};

function attachWorkerObserver() {
  const original = window.Worker;
  window.__f259Wire = [];
  window.Worker = class extends original {
    constructor(url, options) {
      super(url, options);
      this.f259Path = new URL(String(url), location.href).pathname;
      this.addEventListener("message", (event) => this.f259Record("in", event.data));
    }

    f259Record(direction, message) {
      if (!["/decode-worker.js", "/render-worker.js"].includes(this.f259Path)) return;
      const { kind, id, generation, ok, frame, study, series, instance, published, intent,
        captureSettled, captureRevision, captureWidth, captureHeight, captureFrame,
        sourceKind, staged, frames, released, code } = message ?? {};
      window.__f259Wire.push({
        worker: this.f259Path, direction, kind, id, generation, ok, frame,
        study, series, instance, published, intent, captureSettled, captureRevision, captureWidth, captureHeight, captureFrame,
        sourceKind, staged, frames, released, code,
        bodyBytes: message?.body instanceof ArrayBuffer ? message.body.byteLength : null,
      });
    }

    postMessage(...args) {
      this.f259Record("out", args[0]);
      const send = () => Reflect.apply(original.prototype.postMessage, this, args);
      if (window.__f259DelayRenderBind && this.f259Path === "/render-worker.js"
        && args[0]?.kind === "stage" && args[0].port instanceof MessagePort) {
        window.__f259DelayRenderBind = false;
        window.__f259ReleaseRenderBind = send;
        return;
      }
      return send();
    }
  };
}

async function visibleCanvas(page, route, expectedName, instance) {
  return page.evaluate(async ({ route, expectedName, instance }) => {
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    const viewport = activeViewport();
    const canvas = route === "remote"
      ? viewport.dom.remoteWrap.querySelector("canvas")
      : viewport.dom.canvas;
    const visible = canvas?.getBoundingClientRect();
    if (!canvas || !canvas.isConnected || !visible.width || !visible.height
      || !canvas.width || !canvas.height || getComputedStyle(canvas).visibility !== "visible") {
      throw new Error("the product canvas is not visible");
    }
    if (route === "remote") {
      if (!viewport.remoteDisplayed || remoteOwner?.identity?.instanceUid !== instance
        || remoteOwner.publishedFrame !== 0) throw new Error("stale remote paint");
    } else if (viewport.dom.stage.hidden || viewport.paintedImage !== currentImage(viewport)
      || viewport.paintedImage?.file?.name !== expectedName || viewport.paintedImage?.frame !== 0) {
      throw new Error("stale Folder paint");
    }
    const copy = document.createElement("canvas");
    copy.width = canvas.width;
    copy.height = canvas.height;
    const pixels = copy.getContext("2d", { willReadFrequently: true });
    pixels.drawImage(canvas, 0, 0);
    const rgba = pixels.getImageData(0, 0, copy.width, copy.height).data;
    const colors = new Set();
    let opaque = 0;
    let chromatic = 0;
    for (let at = 0; at < rgba.length; at += 4) {
      if (rgba[at + 3] !== 255) continue;
      opaque += 1;
      colors.add(rgba[at] * 65536 + rgba[at + 1] * 256 + rgba[at + 2]);
      if (rgba[at] !== rgba[at + 1] || rgba[at + 1] !== rgba[at + 2]) chromatic += 1;
    }
    const digest = await crypto.subtle.digest("SHA-256", rgba);
    return {
      width: copy.width, height: copy.height, byteCount: rgba.length,
      uniqueOpaqueColors: colors.size, opaque, chromatic,
      sha256: Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join(""),
    };
  }, { route, expectedName, instance });
}

function assertImage(paint, sample) {
  assert.ok(paint.uniqueOpaqueColors >= 8, sample.name + " physical canvas variation");
  assert.ok(paint.opaque > 0, sample.name + " physical canvas alpha");
  if (sample.spec.components === 3) assert.ok(paint.chromatic > 0, sample.name + " physical canvas colour");
  else assert.equal(paint.chromatic, 0, sample.name + " physical canvas grayscale");
}

function assertCompanions(records) {
  for (const [baseline, encoded, reopened] of [[0, 1, 4], [2, 3, 5]]) {
    assert.deepEqual(records[encoded].paint, records[baseline].paint);
    assert.deepEqual(records[reopened].paint, records[baseline].paint);
  }
  assert.notEqual(records[0].paint.sha256, records[2].paint.sha256);
}

async function pickFolderFromToolbar(page, directory, named) {
  await named.reachLocal(page);
  const [chooser] = await Promise.all([page.waitForEvent("filechooser"), page.locator("#source-folder").click()]);
  const target = await chooser.element().evaluate(input =>
    ({ id: input.id, type: input.type, directory: input.webkitdirectory }));
  assert.deepEqual(target, { id: "folder", type: "file", directory: true });
  await chooser.setFiles([directory]);
  return target;
}

async function paintedFolderFile(page) {
  return page.evaluate(async () => {
    const view = activeViewport();
    const image = view.paintedImage;
    const file = image?.file;
    if (image !== currentImage(view) || view.remoteDisplayed || view.mprMode || !(file instanceof window.File)) {
      throw new Error("the chosen Folder File does not own the native paint");
    }
    const digest = await crypto.subtle.digest("SHA-256", await file.arrayBuffer());
    if (view.paintedImage !== image || currentImage(view) !== image) throw new Error("Folder paint changed during proof");
    return { name: file.name, relativePath: file.webkitRelativePath, bytes: file.size,
      sop: image.info.sopInstanceUid,
      sha256: Array.from(new Uint8Array(digest), byte => byte.toString(16).padStart(2, "0")).join("") };
  });
}

async function runFolder(page, fixtureDir, nativeTraffic, named) {
  const errors = [];
  page.on("pageerror", (err) => errors.push(err.message));
  for (const index of order) {
    const sample = cases[index];
    const name = sample.name + ".dcm";
    const firstPostIndex = nativeTraffic.posts.length;
    const firstPreviewIndex = nativeTraffic.previews.length;
    const directory = join(fixtureDir, sample.name);
    const chooser = named ? await pickFolderFromToolbar(page, directory, named) : null;
    if (!named) await page.locator("#folder").setInputFiles(directory);
    await page.waitForFunction((filename) => {
      const viewport = activeViewport();
      return viewport.paintedImage && viewport.paintedImage === currentImage(viewport)
        && viewport.paintedImage.file.name === filename && viewport.paintedImage.frame === 0;
    }, name);
    const paint = await visibleCanvas(page, "native", name, sample.uid);
    assertImage(paint, sample);
    assert.deepEqual(nativeTraffic.errors, []);
    const accepted = nativeTraffic.posts.slice(firstPostIndex);
    assert.equal(accepted.length, 1, sample.name + " accepted native file");
    const { fileId, sop, submitted } = accepted[0];
    const folder = chooser ? { chooser, picked: await paintedFolderFile(page), submitted } : null;
    assert.ok(fileId, sample.name + " accepted native file identity");
    assert.equal(sop, sample.uid);
    const matching = nativeTraffic.previews.slice(firstPreviewIndex).filter((preview) =>
      preview.fileId === fileId && preview.rows === sample.spec.rows && preview.columns === sample.spec.columns);
    assert.ok(matching.some((preview) => preview.frame === "0"), sample.name + " same-file native preview wire");
    const native2d = named && sample.syntax.endsWith(".111") ? await page.evaluate(() => {
      const view = activeViewport();
      const context = view.viewContext;
      return context instanceof window.CanvasRenderingContext2D && context.canvas === view.dom.canvas &&
        view.paintedImage === currentImage(view) && view.paintedImage.file instanceof window.File;
    }) : undefined;
    receipt.native.push({ name: sample.name, uid: sample.uid, fileId, preview: matching, paint,
      ...(native2d === undefined ? {} : { native2d }), ...(folder && { folder }) });
  }
  assert.deepEqual(errors, []);
  assertCompanions(receipt.native);
  named?.settle("local", receipt.native, receipt.fixtures);
}

async function remoteCpuPaint(page, wireStart) {
  const renderers = page.workers().filter(worker => new URL(worker.url()).pathname === "/render-worker.js");
  const stamp = await page.evaluate(() => remoteOwner?.captureStamp ?? null);
  const counters = renderers.length === 1 ? await renderers[0].evaluate(() =>
    globalThis.__ocelliWorkerCounters?.() ?? null).catch(() => null) : null;
  const settled = stamp && await page.evaluate(({ start, stamp }) => {
    const wire = window.__f259Wire.slice(start);
    return wire.find(entry => entry.worker === "/render-worker.js" && entry.direction === "in" &&
      entry.kind === "status" && entry.ok === true && entry.generation === stamp.generation &&
      entry.intent === stamp.intent && entry.captureRevision === stamp.revision &&
      wire.some(sent => sent.worker === entry.worker && sent.direction === "out" &&
        sent.kind === "settle" && sent.id === entry.id && sent.intent === entry.intent && sent.frame === stamp.frame)) ?? null;
  }, { start: wireStart, stamp });
  return { renderers: renderers.length, stamp, settled, counters };
}

async function runRemote(page, upstream, measuredModuleLoads, named) {
  const errors = [];
  page.on("pageerror", (err) => errors.push(err.message));
  await page.addInitScript(attachWorkerObserver);
  await page.goto(origin);
  await page.locator("#source-dicomweb").click();
  for (const uid of [study, series]) {
    await page.locator("#remote-list button", { hasText: uid }).click();
  }
  const state = (message) => page.getByText(message, { exact: true }).waitFor();
  const expectedInstanceText = "The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.";
  const expectedShownText = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";
  for (const index of order) {
    const sample = cases[index];
    const wadoPath = `/dicom-web/studies/${study}/series/${series}/instances/${sample.uid}`;
    const requestStart = upstream.requests.length;
    const wireStart = await page.evaluate(() => window.__f259Wire.length);
    await page.locator("#remote-list button", { hasText: sample.uid }).click();
    await state(expectedInstanceText);
    if (sample.syntax.endsWith(".111")) await named?.reachRemote(page);
    await page.locator("#remote-display").click();
    await state(expectedShownText);
    const paint = await visibleCanvas(page, "remote", null, sample.uid);
    assertImage(paint, sample);
    const wado = upstream.requests.slice(requestStart).filter((request) =>
      request.method === "GET" && request.path.split("?")[0] === wadoPath);
    assert.equal(wado.length, 1, sample.name + " upstream instance retrieval");
    const stage = (entry) => entry.worker === "/decode-worker.js" && entry.direction === "out"
      && entry.kind === "stage" && entry.study === study && entry.series === series
      && entry.instance === sample.uid;
    const decode = (entry) => entry.worker === "/decode-worker.js" && entry.direction === "out"
      && entry.kind === "decode" && entry.study === study && entry.series === series
      && entry.instance === sample.uid && entry.frame === 0;
    const wire = await page.evaluate((start) => window.__f259Wire.slice(start), wireStart);
    const stages = wire.filter(stage);
    const decodes = wire.filter(decode);
    assert.equal(stages.length, 1, sample.name + " exact decode stage identity");
    assert.equal(decodes.length, 1, sample.name + " exact decode request identity");
    const generation = decodes[0].generation;
    assert.ok(Number.isSafeInteger(generation));
    assert.ok(stages[0].bodyBytes >= sample.part10.length, sample.name + " transferred validated Part 10");
    const stageResult = wire.find((entry) => entry.worker === "/decode-worker.js" && entry.direction === "in"
      && entry.id === stages[0].id && entry.ok === true && entry.generation === generation);
    assert.ok(stageResult?.staged && stageResult.sourceKind === 0 && stageResult.frames === 1,
      sample.name + " decode image stage acknowledgement");
    const settleRequest = wire.find((entry) => entry.worker === "/render-worker.js" && entry.direction === "out"
      && entry.kind === "settle" && entry.frame === 0);
    assert.ok(settleRequest, sample.name + " renderer settle request");
    const settle = wire.find((entry) => entry.worker === "/render-worker.js" && entry.direction === "in"
      && entry.id === settleRequest.id && entry.kind === "status" && entry.ok === true
      && entry.published === settleRequest.frame && entry.intent === settleRequest.intent);
    assert.ok(settle, sample.name + " settled renderer publication");
    const provider = named && sample.syntax.endsWith(".111") ? await remoteCpuPaint(page, wireStart) : undefined;
    await page.locator("#remote-local").click();
    await state("The DICOMweb panel is idle.");
    await page.waitForFunction(({ start, generation }) =>
      window.__f259Wire.slice(start).some((sent) => sent.worker === "/decode-worker.js"
        && sent.direction === "out" && sent.kind === "release" && sent.generation === generation
        && window.__f259Wire.some((answer) => answer.worker === sent.worker && answer.direction === "in"
          && answer.id === sent.id && answer.ok === true && answer.generation === generation
          && answer.released === true && answer.staged === false)),
    { start: wireStart, generation });
    await page.waitForFunction(() => remoteOwner === null && !activeViewport().remoteDisplayed);
    const release = await page.evaluate(({ start, generation }) => window.__f259Wire.slice(start).find(
      (entry) => entry.worker === "/decode-worker.js" && entry.direction === "out"
        && entry.kind === "release" && entry.generation === generation), { start: wireStart, generation });
    receipt.remote.push({ name: sample.name, uid: sample.uid,
      wado: wado[0], stage: stages[0], stageResult, decode: decodes[0], settle, release, paint,
      ...(provider === undefined ? {} : { provider }) });
  }
  assert.deepEqual(errors, []);
  assertCompanions(receipt.remote);
  assert.equal(new Set(receipt.remote.map((record) => record.stage.id)).size, order.length);
  assert.equal(new Set(receipt.remote.map((record) => record.decode.generation)).size, order.length);
  receipt.servedArtifacts = {};
  for (const [route, file] of Object.entries(artifactPaths)) {
    const observedHash = measuredModuleLoads.get(route);
    assert.ok(observedHash, route + " observed actual browser fetch");
    const expectedHash = named ? named.expectedAsset(route) : hash(await readFile(join(repo, file)));
    assert.equal(observedHash, expectedHash, route + " refreshed package/source bytes");
    receipt.servedArtifacts[route] = observedHash;
  }
  named?.settle("remote", receipt.remote, receipt.fixtures);
}

async function runDescriptorControl(page, fixtureDir) {
  const localName = validRgb.name + ".dcm";
  await page.locator("#folder").setInputFiles(join(fixtureDir, validRgb.name));
  await page.waitForFunction((name) => {
    const owner = activeViewport();
    return owner.paintedImage?.file?.name === name && owner.paintedImage === currentImage(owner);
  }, localName);
  const previous = await visibleCanvas(page, "native", localName, validRgb.uid);
  const fetched = "The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.";
  const shown = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";
  const row = (name) => page.locator("#remote-list").getByRole("button", { name, exact: true });
  const choose = async (instance) => {
    await row(instance).click();
    await page.getByText(fetched, { exact: true }).waitFor();
    await page.locator("#remote-display").click();
  };
  await page.locator("#source-dicomweb").click();
  for (const identity of [study, series]) {
    await row(identity).click();
  }
  const start = await page.evaluate(() => window.__f259Wire.length);
  await choose(descriptorMismatch.uid);
  await page.getByText("The remote frame could not be decoded. Code decode.", { exact: true }).waitFor();
  const afterRefusal = await visibleCanvas(page, "native", localName, validRgb.uid);
  assert.deepEqual(afterRefusal, previous);
  const wire = await page.evaluate((index) => window.__f259Wire.slice(index), start);
  const failedDecode = wire.find((entry) => entry.kind === "decode" && entry.direction === "out"
    && entry.instance === descriptorMismatch.uid);
  assert.ok(failedDecode, "valid encoded source reached the actual descriptor check");
  assert.ok(wire.some((entry) => entry.worker === "/decode-worker.js" && entry.direction === "in"
    && entry.id === failedDecode.id && entry.ok === false && entry.code === "decode"));
  assert.ok(!wire.some((entry) => entry.worker === "/render-worker.js" && entry.kind === "settle"));
  await choose(validRgb.uid);
  await page.getByText(shown, { exact: true }).waitFor();
  const retry = await visibleCanvas(page, "remote", null, validRgb.uid);
  assert.deepEqual(retry, receipt.remote[3].paint);
  receipt.descriptor = { refusal: "decode", previous, afterRefusal, retry, attempted: failedDecode };
}

// Hold one real decode completion at the existing worker-to-worker port.
// The transfer list stays with its original frame until forwarding.
async function holdNextDecodePair(worker) {
  await worker.evaluate(() => {
    const original = MessagePort.prototype.postMessage;
    const held = [];
    self.__f259Held = () => held.map(({ args: [message] }) => ({
      kind: message.kind, frameId: message.frameId, id: message.id,
      generation: message.generation, bytes: message.buffer?.byteLength,
    }));
    self.__f259Forward = () => {
      const messages = self.__f259Held();
      for (const { port, args } of held) Reflect.apply(original, port, args);
      const detached = held[0].args[0].buffer.byteLength === 0;
      held.length = 0;
      return { messages, detached };
    };
    MessagePort.prototype.postMessage = function (...args) {
      const kind = args[0]?.kind;
      if (kind === "frame" || (held.length === 1 && kind === "facts")) {
        held.push({ port: this, args });
        if (kind === "facts") MessagePort.prototype.postMessage = original;
        return;
      }
      return Reflect.apply(original, this, args);
    };
  });
}

async function observeRenderPort(worker) {
  await worker.evaluate(() => {
    const prototype = MessagePort.prototype;
    const original = Object.getOwnPropertyDescriptor(prototype, "onmessage");
    self.__f259RenderPort = [];
    Object.defineProperty(prototype, "onmessage", {
      ...original,
      set(listener) {
        Object.defineProperty(prototype, "onmessage", original);
        original.set.call(this, (event) => {
          listener.call(this, event);
          const { kind, id, generation, frameId, buffer } = event.data;
          self.__f259RenderPort.push({ kind, id, generation, frameId, bytes: buffer?.byteLength });
        });
      },
    });
  });
}

async function runSupersededCompletion(page) {
  const oldSource = validRgb;
  const replacement = cases[1];
  const fetched = "The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.";
  const shown = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";
  const row = (name) => page.locator("#remote-list").getByRole("button", { name, exact: true });
  const choose = async (sample) => {
    await row(sample.uid).click();
    await page.getByText(fetched, { exact: true }).waitFor();
    await page.locator("#remote-display").click();
  };
  const owner = () => page.evaluate(() => ({
    spawn: remoteOwner.spawn, show: remoteOwner.showId,
    decode: remoteOwner.decodeGeneration, render: remoteOwner.renderGeneration,
  }));
  await page.evaluate(() => { window.__f259DelayRenderBind = true; });
  await page.locator("#source-dicomweb").click();
  for (const identity of [study, series]) await row(identity).click();
  await choose(oldSource);
  await page.waitForFunction(() => typeof window.__f259ReleaseRenderBind === "function");
  const worker = (path) => page.workers().find((candidate) => new URL(candidate.url()).pathname === path);
  const decode = worker("/decode-worker.js");
  const render = worker("/render-worker.js");
  assert.ok(decode && render, "observe the real worker pair before its first render port bind");
  await observeRenderPort(render);
  await holdNextDecodePair(decode);
  await page.evaluate(() => window.__f259ReleaseRenderBind());
  const oldRequest = await page.waitForFunction((instance) => window.__f259Wire.find((entry) =>
    entry.worker === "/decode-worker.js" && entry.direction === "out"
      && entry.kind === "decode" && entry.instance === instance
      && window.__f259Wire.some((reply) => reply.worker === entry.worker
        && reply.direction === "in" && reply.kind === "facts" && reply.id === entry.id)),
  oldSource.uid).then((handle) => handle.jsonValue());
  const former = await owner();
  const held = await decode.evaluate(() => self.__f259Held());
  assert.deepEqual(held.map((entry) => entry.kind), ["frame", "facts"]);
  assert.equal(held[0].bytes, oldSource.spec.rows * oldSource.spec.columns * 12);
  assert.equal(held[1].id, oldRequest.id);
  assert.equal(held[1].generation, oldRequest.generation);
  assert.equal(await page.evaluate(() => remoteOwner.publishedFrame), null);

  await page.locator("#remote-local").click();
  await page.getByText("The DICOMweb panel is idle.", { exact: true }).waitFor();
  await choose(replacement);
  await page.getByText(shown, { exact: true }).waitFor();
  const current = await owner();
  assert.equal(current.spawn, former.spawn, "replacement reuses the live receiver and port");
  assert.notEqual(current.decode, former.decode);
  assert.notEqual(current.render, former.render);
  const before = await visibleCanvas(page, "remote", null, replacement.uid);
  assert.deepEqual(before, receipt.remote[1].paint);

  const receivedBefore = await render.evaluate(() => self.__f259RenderPort.length);
  const forwarded = await decode.evaluate(() => self.__f259Forward());
  assert.deepEqual(forwarded, { messages: held, detached: true });
  const received = await render.evaluate(async ({ from, frameId, id }) => {
    for (let attempt = 0; attempt < 100; attempt += 1) {
      const seen = self.__f259RenderPort.slice(from);
      const index = seen.findIndex((entry) => entry.kind === "frame" && entry.frameId === frameId);
      if (index >= 0 && seen[index + 1]?.kind === "facts" && seen[index + 1].id === id) {
        return seen.slice(index, index + 2);
      }
      await new Promise((resolve) => setTimeout(resolve, 20));
    }
    throw new Error("the live renderer did not receive the forwarded pair");
  }, { from: receivedBefore, frameId: held[0].frameId, id: held[1].id });
  assert.deepEqual(received, held);
  const after = await visibleCanvas(page, "remote", null, replacement.uid);
  assert.deepEqual(after, before);
  assert.deepEqual(await owner(), current);
  const formerPresents = await page.evaluate(({ show, render }) => window.__f259Wire.filter((entry) =>
    entry.worker === "/render-worker.js" && entry.direction === "in"
      && entry.generation === render && ((entry.kind === "facts" && entry.id === show)
        || entry.published === 0)), former);
  assert.deepEqual(formerPresents, []);
  receipt.superseded = { oldRequest, former, current, held, forwarded, received, before, after, formerPresents };
}

const origin = `http://127.0.0.1:${await freePort()}`;
const fixtureDir = await mkdtemp(join(tmpdir(), "ocelli-f259-four-part10."));
let upstream, viewer, browser, closeRelay;
const measuredModuleLoads = new Map();
const nativeTraffic = { posts: [], previews: [], errors: [] };
try {
  for (const sample of cases) {
    const folder = join(fixtureDir, sample.name);
    await mkdir(folder);
    await writeFile(join(folder, sample.name + ".dcm"), sample.part10);
  }
  upstream = await startSyntheticDicomweb({ origin, study, series, instances: [...cases, descriptorMismatch] });
  viewer = await startViewer(binary, {
    OCELLI_TEST_ARMING: "0",
    OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url,
    OCELLI_VIEWER_WADO_URI_URL: upstream.url + "/wado",
  });
  closeRelay = await startRecordingRelay(new URL(origin).port, viewer.port, measuredModuleLoads, nativeTraffic);
  let named;
  if (namedRunId) {
    const { createJpegXlObserver } = await import("./jpegxl-case-receipts.mjs");
    const { observeImagesControl } = await import("./rendered-workflows.mjs");
    const assets = JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
    named = await createJpegXlObserver({ runId: namedRunId, binary, viewerUrl: origin, assetUrl: viewer.url,
      assets, observeControl: observeImagesControl });
  }
  const { chromium } = await loadPlaywright();
  browser = await chromium.launch({ headless: true, ...(channel ? { channel } : {}) });
  receipt.browser = browser.version();
  receipt.channel = channel ?? "pinned Playwright Chromium";
  const newPage = async () => {
    const page = await newRemoteObservationPage(browser, { viewport: { width: 1100, height: 800 }, deviceScaleFactor: 1 });
    page.setDefaultTimeout(45000);
    return page;
  };
  const local = await newPage();
  try {
    await local.goto(origin);
    nativeTraffic.observeFolderBytes = Boolean(named);
    await runFolder(local, fixtureDir, nativeTraffic, named);
  } finally {
    nativeTraffic.observeFolderBytes = false;
    await local.close();
  }
  const remote = await newPage();
  try {
    await runRemote(remote, upstream, measuredModuleLoads, named);
  } finally {
    await remote.close();
  }
  const descriptorPage = await newPage();
  try {
    await descriptorPage.addInitScript(attachWorkerObserver);
    await descriptorPage.goto(origin);
    await runDescriptorControl(descriptorPage, fixtureDir);
  } finally {
    await descriptorPage.close();
  }
  const latePage = await newPage();
  try {
    await latePage.addInitScript(attachWorkerObserver);
    await latePage.goto(origin);
    await runSupersededCompletion(latePage);
  } finally {
    await latePage.close();
  }
  await named?.finish();
  console.log(JSON.stringify({ ...receipt, pass: true }, null, 2));
} catch (error) {
  console.error(JSON.stringify({ ...receipt, pass: false, stop: error.message }, null, 2));
  throw error;
} finally {
  if (browser) await browser.close();
  if (closeRelay) await closeRelay();
  if (viewer) await stopViewer(viewer.child);
  if (upstream) await upstream.close();
  await rm(fixtureDir, { force: true, recursive: true });
}
