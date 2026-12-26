// F-149. Three independent synthetic DICOMweb origins supply one study.
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { once } from "node:events";
import { createServer } from "node:http";
import { ensureViewerBinary, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { metadata } from "./whole-slide.mjs";
import { fixtureObjects, instances, series, slideInstance, slideSeries, study } from "./study-source-fixtures.mjs";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { printStudySources } from "./study-sources-case.mjs";

const data = fixtureObjects();
const otherSlide = { series: "2.25.14914", instance: "2.25.14915" };
const ui = (value) => ({ vr: "UI", Value: [value] });

async function archive(role) {
  const requests = [];
  let unavailable = false;
  const pending = [];
  const server = createServer((request, response) => {
    const path = new URL(request.url, "http://localhost").pathname;
    response.setHeader("Access-Control-Allow-Origin", "*");
    response.setHeader("Access-Control-Allow-Methods", "GET");
    response.setHeader("Access-Control-Allow-Headers", "accept");
    if (request.method === "OPTIONS") return response.writeHead(204).end();
    requests.push(path);
    if (unavailable) return response.writeHead(503).end();
    const base = "/studies/" + study;
    const json = (value) => response.writeHead(200, { "Content-Type": "application/dicom+json" }).end(JSON.stringify(value));
    if (path === "/studies" && role === "image") return json([{ "0020000D": ui(study) }]);
    if (path === base + "/series") {
      const choices = role === "image" ? [series.image, slideSeries, otherSlide.series] : [series[role]];
      return json(choices.map(uid => ({ "0020000D": ui(study), "0020000E": ui(uid) })));
    }
    const branch = base + "/series/";
    if (!path.startsWith(branch)) return response.writeHead(404).end();
    const [selected, resource, sop, label, number] = path.slice(branch.length).split("/");
    if (role === "image" && [slideSeries, otherSlide.series].includes(selected)) {
      const imageUid = selected === slideSeries ? slideInstance : otherSlide.instance;
      if (resource === "metadata") {
        const row = metadata(imageUid, 400, 400, 0.01, [[0, 0]]);
        row["0020000E"] = ui(selected);
        return json([row]);
      }
      if (resource === "instances" && !sop) return json([{ "00080018": ui(imageUid) }]);
      if (sop === imageUid && label === "frames" && number === "1") {
        return multipart(response, Buffer.alloc(400 * 400 * 3, 140), "application/octet-stream", path);
      }
    }
    if (selected !== series[role] || resource !== "instances") return response.writeHead(404).end();
    const available = role === "image" ? [instances.image] : role === "ai" ? [instances.seg]
      : [instances.sr, instances.ann, instances.wrong, instances.delayed, instances.cobb, instances.wrongAnn];
    if (!sop) return json(available.map(uid => ({ "00080018": ui(uid), "0020000D": ui(study), "0020000E": ui(selected) })));
    if (!available.includes(sop)) return response.writeHead(404).end();
    if (sop === instances.delayed) pending.push({ response, path });
    else multipart(response, data[sop], "application/dicom", path);
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  return { url: "http://127.0.0.1:" + server.address().port, requests, pending,
    refuse(value) { unavailable = value; },
    close() { server.closeAllConnections(); server.close(); },
  };
}

function multipart(response, body, media, path) {
  const boundary = "ocelli-study-source-fixture";
  const packet = Buffer.concat([
    Buffer.from(`--${boundary}\r\nContent-Type: ${media}\r\nContent-Location: ${path}\r\nContent-Length: ${body.length}\r\n\r\n`),
    body, Buffer.from("\r\n--" + boundary + "--"),
  ]);
  response.writeHead(200, { "Content-Type": `multipart/related; type="${media}"; boundary=${boundary}`,
    "Content-Length": packet.length });
  response.end(packet);
}

const runId = process.env.OCELLI_WORKFLOW_STUDY_SOURCES_RUN;
const binary = process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY ?? await ensureViewerBinary("release", true);
const images = await archive("image");
const annotations = await archive("annotations");
const ai = await archive("ai");
let viewer;
let browser;
try {
  viewer = await startViewer(binary, {
    OCELLI_VIEWER_STUDIES_SERVICE_URL: images.url,
    OCELLI_VIEWER_WADO_URI_URL: images.url + "/wado",
    OCELLI_VIEWER_ANNOTATIONS_STUDIES_URL: annotations.url,
    OCELLI_VIEWER_AI_STUDIES_URL: ai.url,
  });
  const { chromium } = await loadPlaywright();
  browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1060, height: 900 }, deviceScaleFactor: 1 });
  await page.goto(viewer.url);
  await page.locator("#source-dicomweb").click();
  const panel = page.locator("#remote-study-results");
  await panel.waitFor({ state: "visible", timeout: 3000 });
  const item = (label) => page.locator("#remote-list").getByRole("button", { name: label, exact: true });
  const result = (label) => panel.getByRole("button", { name: label, exact: true });
  async function notice(text) {
    await panel.getByText(text, { exact: true }).waitFor({ timeout: 6000 }).catch(async (error) => {
      throw new Error(await panel.locator("output").textContent(), { cause: error });
    });
  }
  async function choose(role) {
    await panel.locator("select").selectOption(role);
    await result("Browse study results").click();
    await result(series[role]).click();
  }
  async function openSeries(uid) {
    await page.locator("#remote-browse-studies").click();
    await item(study).click();
    await item(uid).click();
  }
  await openSeries(series.image);
  await item(instances.image).click();
  await page.waitForFunction(() => !document.querySelector("#remote-display").disabled
    || document.querySelector("#remote-state").textContent.includes("refused"));
  assert.equal(await page.locator("#remote-display").isEnabled(), true,
    await page.locator("#remote-state").textContent());
  await page.locator("#remote-display").click();
  await page.locator(".remote-wrap canvas").waitFor();
  const action = runId ? await observeImagesControl(page, viewer.url, panel, "[data-study-browse]") : null;
  await choose("annotations");
  const [srReply] = await Promise.all([
    page.waitForResponse(response => new URL(response.url()).pathname.startsWith("/study-result/sr/"), { timeout: 6000 }),
    result(instances.sr).click(),
  ]);
  assert.equal(srReply.status(), 200);
  await notice("Showing measurement annotations.");
  const line = page.locator(".remote-wrap .study-annotation");
  const measurementPath = await line.getAttribute("d");
  assert.equal(measurementPath, "M1.5 2.5L5.5 2.5");
  await panel.getByText("Length 4 millimeter", { exact: true }).waitFor();
  const frame = page.locator(".remote-wrap canvas");
  const fitted = await frame.boundingBox();
  const scale = Math.min(fitted.width / 8, fitted.height / 8);
  const lineBox = await line.boundingBox();
  assert(Math.abs(lineBox.x - (fitted.x + fitted.width / 2 - 2.5 * scale)) < 2);
  assert(Math.abs(lineBox.y - (fitted.y + fitted.height / 2 + scale)) < 2);
  await result(instances.sr).click();
  await notice("The selected result is already displayed.");
  await result(instances.wrong).click();
  await notice("The archive or result was unavailable. Try again or choose another result.");
  assert.equal(await line.getAttribute("d"), "M1.5 2.5L5.5 2.5");
  ai.refuse(true);
  await panel.locator("select").selectOption("ai");
  await result("Browse study results").click();
  await notice("The archive or result was unavailable. Try again or choose another result.");
  assert.equal(await frame.isVisible(), true);
  ai.refuse(false);
  await choose("ai");
  await result(instances.seg).click();
  await notice("Showing AI outlines.");
  const outline = page.locator(".remote-wrap .study-ai-outline");
  const aiPath = await outline.getAttribute("d");
  assert.equal(aiPath, "M3 1L4 1 M3 2L4 2 M3 1L3 2 M4 1L5 1 M5 1L5 2 M4 2L5 2");
  const remoteLayer = page.locator(".remote-wrap .study-overlay g");
  const fittedTransform = await remoteLayer.getAttribute("transform");
  await page.locator("#ribbon-tab-image").click();
  await page.locator("#rotate").click();
  await page.waitForFunction(before => {
    const transform = document.querySelector(".remote-wrap .study-overlay g")?.getAttribute("transform");
    return transform && transform !== before;
  }, fittedTransform);
  const rotated = await line.boundingBox();
  assert(rotated.height > 2 * rotated.width);
  const readSource = page.locator("#study-image-source");
  await page.locator("#ribbon-tab-inspect").click();
  assert.equal(await readSource.textContent(), "Image archive: " + images.url);
  await choose("annotations");
  await result(instances.cobb).click();
  await notice("Showing measurement annotations.");
  const cobbPath = await line.getAttribute("d");
  assert.equal(cobbPath, "M1.5 1.5L5.5 1.5 M2.5 2.5L4.5 3.5");
  const beforeRefusal = await remoteLayer.getAttribute("transform");
  // Send one stale-generation command to the actual worker. It refuses
  // before applying the batch. The previous painted frame stays live.
  await page.evaluate(() => {
    const post = globalThis.Worker.prototype.postMessage;
    globalThis.Worker.prototype.postMessage = function (message, transfer) {
      if (message.kind === "commands" && Number.isSafeInteger(message.intent)) {
        globalThis.Worker.prototype.postMessage = post;
        return post.call(this, { ...message, generation: message.generation + 1 }, transfer);
      }
      return post.call(this, message, transfer);
    };
  });
  await page.locator("#ribbon-tab-image").click();
  await page.locator("#rotate").click();
  await page.getByText("The remote presentation could not be applied.", { exact: true }).waitFor();
  assert(await line.isVisible());
  assert.equal(await remoteLayer.getAttribute("transform"), beforeRefusal);
  await Promise.all([
    page.waitForRequest(request => request.url() === annotations.url + "/studies/" + study
      + "/series/" + series.annotations + "/instances/" + instances.delayed),
    result(instances.delayed).click(),
  ]);
  await page.locator("#remote-local").click();
  for (const { response, path } of annotations.pending) {
    if (!response.destroyed) multipart(response, data[instances.delayed], "application/dicom", path);
  }
  assert.equal(await page.locator(".remote-wrap .study-overlay").count(), 0);
  await openSeries(slideSeries);
  await page.locator("#remote-slide").click();
  await page.locator("#slide-panel[data-level]").waitFor();
  await choose("annotations");
  await result(instances.ann).click();
  await notice("Showing slide annotations.");
  const slideLayer = page.locator("#slide-panel .study-overlay g");
  const microscopyPath = await slideLayer.locator("path").getAttribute("d");
  assert.equal(microscopyPath, "M110 90L230 90L230 200L110 200Z");
  await result(instances.wrongAnn).click();
  await notice("The archive or result was unavailable. Try again or choose another result.");
  assert.equal(await slideLayer.locator("path").getAttribute("d"), microscopyPath);
  const original = await slideLayer.getAttribute("transform");
  const canvas = page.locator("#slide-canvas");
  const box = await canvas.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(0, -240);
  await page.waitForFunction(before => document.querySelector("#slide-panel .study-overlay g")?.getAttribute("transform") !== before, original);
  const zoomed = await slideLayer.getAttribute("transform");
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 28, box.y + box.height / 2 + 18, { steps: 3 });
  await page.mouse.up();
  await page.waitForFunction(before => document.querySelector("#slide-panel .study-overlay g")?.getAttribute("transform") !== before, zoomed);
  // Hold the actual redraw while the CSS canvas changes size. The old
  // overlay must stay hidden until the replacement publication qualifies.
  let releaseResize;
  const resizeHeld = new Promise(resolve => { releaseResize = resolve; });
  let continued;
  const holdResize = route => {
    continued = resizeHeld.then(() => route.continue());
    return continued;
  };
  await page.route("**/slide/plan/**", holdResize);
  try {
    await Promise.all([page.waitForRequest(request => new URL(request.url()).pathname.startsWith("/slide/plan/"), { timeout: 5000 }),
      page.setViewportSize({ width: 1150, height: 860 })]);
    await slideLayer.waitFor({ state: "hidden", timeout: 5000 });
    assert.equal(await result("Browse study results").isEnabled(), false);
  } finally {
    releaseResize();
    await continued;
    await page.unroute("**/slide/plan/**", holdResize);
  }
  await slideLayer.waitFor({ state: "visible" });
  const resized = await canvas.boundingBox();
  const canvasExtent = await canvas.evaluate(element => [element.clientWidth, element.clientHeight]);
  assert.equal(await slideLayer.locator("..").getAttribute("viewBox"), "0 0 " + canvasExtent.join(" "));
  const rejectPlan = route => route.fulfill({ status: 503 });
  await page.route("**/slide/plan/**", rejectPlan);
  await page.mouse.move(resized.x + resized.width / 2, resized.y + resized.height / 2);
  await page.mouse.wheel(0, -120);
  await page.getByText("This slide view could not be loaded.", { exact: true }).waitFor();
  await slideLayer.waitFor({ state: "hidden" });
  assert.equal(await result("Browse study results").isEnabled(), false);
  await page.unroute("**/slide/plan/**", rejectPlan);
  await page.mouse.wheel(0, -120);
  await slideLayer.waitFor({ state: "visible" });
  assert.equal(await slideLayer.locator("path").getAttribute("d"), microscopyPath);
  await page.getByRole("button", { name: "Close whole slide" }).click();
  assert.equal(await slideLayer.count(), 0);
  await openSeries(otherSlide.series);
  await page.locator("#remote-slide").click();
  await page.locator("#slide-panel[data-level]").waitFor();
  await choose("annotations");
  await result(instances.ann).click();
  await notice("The archive or result was unavailable. Try again or choose another result.");
  assert.equal(await slideLayer.count(), 0);
  await page.getByRole("button", { name: "Close whole slide" }).click();
  const archiveRequests = [images.requests, annotations.requests, ai.requests];
  assert(archiveRequests.slice(1).every(paths => paths.every(path => path.startsWith("/studies/" + study + "/series"))));
  assert.equal(annotations.requests.filter(path => path.endsWith("/" + instances.sr)).length, 1);
  assert(images.requests.some(path => path.endsWith("/frames/1")));
  assert(ai.requests.some(path => path.endsWith("/" + instances.seg)));
  if (runId) await printStudySources({ runId, binary, viewerUrl: viewer.url, action,
    witness: { archiveRequests, measurementPath, aiPath, microscopyPath, cobbPath, rotated: true, retired: true, panAndRecovery: true, resizeRetired: true },
  });
  console.log("F-149 Chromium: image, measurement, AI outline and microscopy overlay checked across three archive origins.");
} finally {
  await browser?.close();
  if (viewer) await stopByPid(viewer.pid);
  for (const server of [images, annotations, ai]) server.close();
}
