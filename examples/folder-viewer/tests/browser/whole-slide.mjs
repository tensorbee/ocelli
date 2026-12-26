/* global Blob */
// A wholly synthetic WSI archive. No whole-instance route exists.
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import http from "node:http";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeSlideProduct, printSlide, slideCase } from "./whole-slide-case.mjs";
import { once } from "node:events";
import { ensureViewerBinary, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { viewerAction } from "./viewer-tool.mjs";

const STUDY = "2.25.1441";
const SERIES = "2.25.1442";
const FINE = "2.25.1443";
const COARSE = "2.25.1444";
const OVERLAP = "2.25.1446";
const PREFIX = `/studies/${STUDY}/series/${SERIES}`;
const CLASS = "1.2.840.10008.5.1.4.1.1.77.1.6";
const SYNTAX = "1.2.840.10008.1.2.1";
const SIZE = 400;
const BACKGROUND = [17, 21, 27];
const RED = [220, 15, 25];
const BLUE = [15, 25, 220];
const CYAN = [20, 170, 190];
const GREEN = [20, 180, 40];
const YELLOW = [215, 200, 20];
const PURPLE = [125, 31, 180];
const PROFILE = PREFIX + "/bulk/icc";
const FOREIGN_PROFILE = "https://profiles.invalid/icc";

const value = (vr, ...values) => ({ vr, Value: values });
const path = {
  "00480106": value("SH", "original"),
  "00220055": value("FL", 550),
  "00220016": value("SQ", {
    "00080100": value("SH", "111741"), "00080102": value("SH", "DCM"),
    "00080104": value("LO", "Transmission illumination"),
  }),
};

function frame(x, y) {
  return {
    "00480207": value("SQ", path),
    "0048021A": value("SQ", {
      "0048021E": value("SL", x + 1), "0048021F": value("SL", y + 1),
      "0040072A": value("DS", x / 100), "0040073A": value("DS", y / 100),
      "0040074A": value("DS", 0),
    }),
  };
}

function metadata(uid, width, height, spacing, positions) {
  const photometric = "RGB";
  const result = {
    "00080008": value("CS", "ORIGINAL", "PRIMARY", "VOLUME", "NONE"),
    "00080016": value("UI", CLASS), "00080018": value("UI", uid),
    "0020000D": value("UI", STUDY), "0020000E": value("UI", SERIES),
    "00200052": value("UI", "2.25.1445"),
    "00209311": value("CS", positions ? "TILED_SPARSE" : "TILED_FULL"),
    "00280002": value("US", 3), "00280004": value("CS", photometric),
    "00280006": value("US", 0), "00280008": value("IS", positions?.length ?? 2),
    "00280010": value("US", SIZE), "00280011": value("US", SIZE),
    "00280100": value("US", 8), "00280101": value("US", 8), "00280102": value("US", 7),
    "00280103": value("US", 0),
    "00480006": value("UL", width), "00480007": value("UL", height),
    "00480008": value("SQ", { "0040072A": value("DS", 0), "0040073A": value("DS", 0) }),
    "00480102": value("DS", 1, 0, 0, 0, 1, 0),
    "00480105": value("SQ", path), "00480302": value("UL", 1), "00480303": value("UL", 1),
    "52009229": value("SQ", { "00289110": value("SQ", { "00280030": value("DS", spacing, spacing) }) }),
    "7FE00010": { vr: "OB", BulkDataURI: "https://archive.invalid/no-bulk-data" },
  };
  if (positions) result["52009230"] = value("SQ", ...positions.map(([x, y]) => frame(x, y)));
  return result;
}

async function archive() {
  const requests = [];
  const delayed = [];
  let holding = false;
  let refuse = false;
  let changePath = null;
  let profileMode = null;
  const lookup = await readFile(new URL("../fixtures/icc_lut.icc", import.meta.url));
  const displayProfile = await readFile(new URL("../fixtures/icc_gamma1.icc", import.meta.url));
  // The DICOM Optical Path Module uses an input profile. This synthetic
  // sibling retains the F-240 matrix and curves under the scnr class.
  const gamma = Buffer.from(displayProfile);
  gamma.write("scnr", 12, "ascii");
  const colors = { [FINE]: [BLUE, RED, YELLOW], [COARSE]: [GREEN, CYAN], [OVERLAP]: [PURPLE] };
  const server = http.createServer((request, reply) => {
    reply.setHeader("Access-Control-Allow-Origin", "*");
    if (request.method === "OPTIONS") {
      reply.writeHead(204, { "Access-Control-Allow-Methods": "GET", "Access-Control-Allow-Headers": "accept" }).end();
      return;
    }
    const url = new URL(request.url, "http://localhost");
    function json(rows) {
      const body = JSON.stringify(rows);
      reply.writeHead(200, { "Content-Type": "application/dicom+json", "Content-Length": Buffer.byteLength(body) });
      reply.end(body);
    }
    const resource = url.pathname;
    if (resource === "/studies") return json([{ "0020000D": value("UI", STUDY) }]);
    if (resource === `/studies/${STUDY}/series`) return json([{ "0020000E": value("UI", SERIES), "0020000D": value("UI", STUDY) }]);
    if (resource === PREFIX + "/instances") {
      return json([FINE, COARSE].map((uid) => ({ "00080018": value("UI", uid), "0020000D": value("UI", STUDY), "0020000E": value("UI", SERIES) })));
    }
    requests.push(resource);
    if (resource === PROFILE) {
      const sendProfile = () => {
        reply.writeHead(200, {
          "Content-Type": "application/octet-stream; transfer-syntax=" + SYNTAX,
        }).end(profileMode === "display-class" ? displayProfile : lookup);
      };
      if (profileMode === "delayed") delayed.push(sendProfile);
      else sendProfile();
      return;
    }
    if (resource === PREFIX + "/metadata") {
      const coarse = metadata(COARSE, 700, 400, 0.02);
      const fine = metadata(FINE, 1400, 800, 0.01, [[1200, 0], [400, 0], [400, 400]]);
      if (changePath) coarse["00480105"] = value("SQ", changePath);
      if (profileMode) {
        coarse["00480105"] = value("SQ", { ...path,
          "00282000": { vr: "OB", BulkDataURI: profileMode === "foreign" ? FOREIGN_PROFILE : PROFILE },
        });
        // This top-level profile is irrelevant to the WSI Optical Path Module.
        fine["00282000"] = { vr: "OB", InlineBinary: lookup.toString("base64") };
        fine["00480105"] = value("SQ", { ...path,
          "00282000": { vr: "OB", InlineBinary: gamma.toString("base64") },
        });
      }
      return json([fine, coarse, metadata(OVERLAP, 1400, 800, 0.01, [[1250, 0]])]);
    }
    const match = /\/instances\/([0-9.]+)\/frames\/([1-9][0-9]*)$/.exec(resource);
    const rgb = match && colors[match[1]]?.[Number(match[2]) - 1];
    if (!rgb || request.method !== "GET" || !request.headers.accept?.includes(SYNTAX)) {
      reply.writeHead(406).end();
      return;
    }
    const [uid, frameNumber] = match.slice(1);
    const invalid = refuse && uid === FINE && frameNumber === "2";
    function send() {
      const data = Buffer.alloc(SIZE * SIZE * 3, Buffer.from(rgb));
      const location = invalid ? resource.replace(FINE, COARSE)
        : frameNumber === "1" ? frameNumber : resource;
      reply.setHeader("Content-Type", `multipart/related; type="application/octet-stream"; boundary="Slide_144"; transfer-syntax=${SYNTAX}`);
      reply.end(Buffer.concat([
        Buffer.from(`--Slide_144\r\nContent-Type: application/octet-stream\r\nContent-Location: ${location}\r\nContent-Length: ${data.length}\r\n\r\n`),
        data, Buffer.from("\r\n--Slide_144--\r\n"),
      ]));
    }
    if (holding && uid === COARSE) delayed.push(send);
    else if (uid === FINE && frameNumber === "1") setTimeout(send, 120);
    else send();
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  return {
    url: `http://127.0.0.1:${server.address().port}`, requests, delayed,
    hold(value) { holding = value; },
    refuse(value) { refuse = value; },
    changeOptics(declaration) { changePath = declaration; },
    colour(mode) { changePath = null; profileMode = mode; },
    release() { for (const send of delayed.splice(0)) send(); },
    close() { server.closeAllConnections(); server.close(); },
  };
}

const tile = (uid, index) => PREFIX + "/instances/" + uid + "/frames/" + index;
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function waitFor(predicate) {
  for (let attempt = 0; attempt < 120; attempt++) {
    if (await predicate()) return;
    await sleep(50);
  }
  assert.fail("Expected archive request did not arrive");
}

async function sample(canvas, x, y) {
  return canvas.evaluate((element, [left, top]) => {
    const px = Math.floor(left * element.width / element.clientWidth);
    const py = Math.floor(top * element.height / element.clientHeight);
    return [...element.getContext("2d").getImageData(px, py, 1, 1).data].slice(0, 3);
  }, [x, y]);
}

export async function verifyWholeSlide() {
  const binary = process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY
    ?? await ensureViewerBinary("release", true);
  const upstream = await archive();
  let viewer;
  let browser;
  try {
    viewer = await startViewer(binary, {
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url,
      OCELLI_VIEWER_WADO_URI_URL: upstream.url + "/wado",
    });
    const { chromium } = await loadPlaywright();
    browser = await chromium.launch({ headless: true });
    const page = await browser.newPage({ viewport: { width: 1010, height: 940 }, deviceScaleFactor: 1 });
    const errors = [];
    const foreignRequests = [];
    let sourcePath;
    page.on("request", (request) => {
      if (request.url() === FOREIGN_PROFILE) foreignRequests.push(request.url());
      const pathname = new URL(request.url()).pathname;
      if (pathname.startsWith("/slide/frame/")) sourcePath = pathname.split("/").slice(0, 4).join("/");
    });
    const runId = process.env.OCELLI_WORKFLOW_SLIDE_RUN;
    const assets = runId ? JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")) : null;
    const product = assets ? await observeSlideProduct(viewer.url, assets) : null;
    const witness = { colors: [] };
    async function checkPixel(canvas, x, y, expected) {
      await waitFor(async () => {
        const pixel = await sample(canvas, x, y);
        return pixel.every((channel, index) => channel === expected[index]);
      });
      const found = await sample(canvas, x, y);
      witness.colors.push(found);
      assert.deepEqual(found, expected);
    }
    page.on("pageerror", (error) => errors.push(error.message));
    await page.goto(viewer.url);
    await page.locator("#source-dicomweb").click();
    await page.getByRole("button", { name: STUDY, exact: true }).click({ timeout: 8000 }).catch(async (error) => {
      throw new Error(await page.locator("#remote-state").textContent() + " " + errors.join(", "), { cause: error });
    });
    await page.getByRole("button", { name: SERIES, exact: true }).click();
    const open = page.getByRole("button", { name: "Open whole slide", exact: true });
    const close = page.getByRole("button", { name: "Close whole slide", exact: true });
    const panel = page.locator("#slide-panel");
    const canvas = panel.locator("canvas");
    const settled = (level) => page.waitForFunction((text) =>
      document.querySelector("#slide-panel:not([hidden]) output")?.textContent === text, `Whole slide, level ${level}.`);
    const waitRefused = () => page.waitForFunction(() =>
      document.querySelector("#slide-panel output").textContent.startsWith("Some visible tiles"));
    const action = await observeImagesControl(page, viewer.url, page, slideCase.control);
    await open.click();
    await settled(2);
    witness.initialRequests = upstream.requests.slice().sort();
    assert.deepEqual(witness.initialRequests, [PREFIX + "/metadata", tile(COARSE, 1), tile(COARSE, 2)].sort());
    const box = await canvas.boundingBox();
    const fit = Math.min(box.width / 1400, box.height / 800);
    const left = (box.width - fit * 1400) / 2;
    const top = (box.height - fit * 800) / 2;
    const sx = left + 700 * fit;
    const sy = top + 240 * fit;
    await checkPixel(canvas, sx, sy, GREEN);
    await checkPixel(canvas, left + 1300 * fit, sy, CYAN);

    await viewerAction(page.locator("#tool-zoom"), "click");
    await page.mouse.move(box.x + sx, box.y + sy);
    await page.mouse.down();
    await page.mouse.move(box.x + sx, box.y + sy - 155);
    await page.mouse.up();
    await settled(1);
    const scale = fit * Math.exp(155 / 120);
    await checkPixel(canvas, sx, sy, RED);
    await checkPixel(canvas, sx + 140 * scale, sy, BACKGROUND);
    assert.ok(upstream.requests.includes(tile(FINE, 2)));
    witness.zoomRequests = upstream.requests.slice(witness.initialRequests.length);
    assert.ok(!upstream.requests.includes(tile(FINE, 1)), "Offscreen edge tile fetched");

    await viewerAction(page.locator("#tool-pan"), "click");
    const travel = Math.round(590 * scale);
    // Use successive drags so the buttons and the viewport use real pointer events.
    for (const dx of [Math.floor(travel / 2), travel - Math.floor(travel / 2)]) {
      await page.mouse.move(box.x + box.width - 20, box.y + sy);
      await page.mouse.down();
      await page.mouse.move(box.x + box.width - 20 - dx, box.y + sy);
      await page.mouse.up();
    }
    await settled(1);
    await checkPixel(canvas, sx - 65 * scale, sy, BLUE);
    await checkPixel(canvas, sx, sy, PURPLE);
    assert.ok(upstream.requests.includes(tile(OVERLAP, 1)));
    await checkPixel(canvas, sx + 125 * scale, sy, BACKGROUND);
    assert.ok(upstream.requests.includes(tile(FINE, 1)));
    const coarseBefore = upstream.requests.filter((path) => path.includes(COARSE)).length;
    assert.ok(sourcePath, "native slide session address was not observed");
    const cached = await page.evaluate(async ({ path, sop, frame }) => {
      const url = path + "/" + sop + "/" + frame;
      const before = await fetch(url);
      const pixels = new Uint8Array(await before.arrayBuffer());
      const location = "/studies/2.25.1441/series/2.25.1442/instances/" + sop + "/frames/2";
      const bad = await fetch(url, { method: "POST", headers: {
        "Content-Type": 'multipart/related; type="application/octet-stream"; boundary=Test_144',
      }, body: new Blob([
        "--Test_144\r\nContent-Type: application/octet-stream\r\nContent-Location: " + location +
        "\r\nContent-Length: " + pixels.length + "\r\n\r\n", new Uint8Array(pixels.length),
        "\r\n--Test_144--\r\n",
      ]) });
      const after = await fetch(url);
      const retained = new Uint8Array(await after.arrayBuffer());
      return { before: before.status, bad: bad.status, after: after.status,
        unchanged: retained.length === pixels.length && retained.every((part, index) => part === pixels[index]) };
    }, { path: sourcePath, sop: COARSE, frame: 1 });
    witness.cached = cached;
    assert.deepEqual(cached, { before: 200, bad: 400, after: 200, unchanged: true });
    await viewerAction(page.locator("#fit"), "click");
    await settled(2);
    witness.coarseBeforeFit = coarseBefore;
    witness.coarseAfterFit = upstream.requests.filter((path) => path.includes(COARSE)).length;
    assert.equal(witness.coarseAfterFit, coarseBefore);
    await checkPixel(canvas, sx, sy, GREEN);

    // A new source has a new cache. Leave its coarse response pending and
    // navigate before it arrives. The wrong fine identity is rejected too.
    await close.click();
    upstream.hold(true);
    upstream.refuse(true);
    await open.click();
    await waitFor(() => upstream.delayed.length > 0);
    witness.delayedCount = upstream.delayed.length;
    await page.mouse.move(box.x + sx, box.y + sy);
    await page.mouse.wheel(0, -350);
    await waitRefused();
    await checkPixel(canvas, sx, sy, BACKGROUND);
    upstream.release();
    upstream.hold(false);
    upstream.refuse(false);
    await page.mouse.wheel(0, -20);
    await settled(1);
    await checkPixel(canvas, sx, sy, RED);
    witness.retriedLevel = await panel.getAttribute("data-level");
    assert.equal(witness.retriedLevel, "0");
    await close.click();
    witness.opticsRequests = [];
    for (const declaration of [
      { ...path, "00220055": value("FL", 440) },
      { ...path, "00220016": value("SQ", {}) },
    ]) {
      upstream.changeOptics(declaration);
      const beforeOptics = upstream.requests.length;
      await open.click();
      await settled(1);
      const observed = upstream.requests.slice(beforeOptics);
      assert.ok(observed.length > 1);
      assert.deepEqual(observed.filter((path) => path.includes(COARSE)), []);
      witness.opticsRequests.push(observed);
      await close.click();
    }
    await open.click();
    await settled(1);
    assert.ok(sourcePath);
    const nonce = sourcePath.split("/").at(-1);
    assert.equal(await page.evaluate(async (key) =>
      (await fetch("/slide/close/" + key, { method: "POST", body: "" })).status, nonce), 200);
    await page.mouse.move(box.x + sx, box.y + sy);
    await page.mouse.wheel(0, -40);
    await page.waitForFunction(() =>
      document.querySelector("#slide-panel output").textContent === "This slide view could not be loaded.");
    await checkPixel(canvas, sx, sy, BACKGROUND);
    witness.planRefused = await panel.getAttribute("data-level") === null;
    assert.equal(witness.planRefused, true);
    await close.click();
    witness.closed = !await panel.isVisible();
    assert.equal(witness.closed, true);
    assert.deepEqual(errors, []);
    assert.ok(upstream.requests.every((path) => path === PREFIX + "/metadata" || /\/frames\/[1-9]\d*$/.test(path)));
    witness.requests = upstream.requests.slice();

    // Little CMS 2.20 transicc -v0 -s -q -t1, input patches from this fixture.
    upstream.colour("valid");
    const beforeColour = upstream.requests.length;
    await open.click();
    await settled(2);
    await page.locator("#ribbon-tab-inspect").click();
    const inspect = page.locator("#slide-icc-inspect");
    assert.equal(await inspect.textContent(), "ICC colour applied to sRGB.");
    const colour = { coarse: await sample(canvas, sx, sy) };
    assert.deepEqual(colour.coarse, [0, 255, 72]);
    await page.mouse.move(box.x + sx, box.y + sy);
    await page.mouse.wheel(0, -350);
    await settled(1);
    colour.fine = await sample(canvas, sx, sy);
    assert.deepEqual(colour.fine, [239, 69, 88]);
    await page.locator("#ribbon-tab-navigate").click();
    await viewerAction(page.locator("#fit"), "click");
    await settled(2);
    colour.revisited = await sample(canvas, sx, sy);
    assert.deepEqual(colour.revisited, colour.coarse);
    colour.profileRequests = upstream.requests.slice(beforeColour).filter((path) => path === PROFILE).length;
    assert.equal(colour.profileRequests, 1);
    await close.click();

    upstream.colour("delayed");
    await open.click();
    await waitFor(() => upstream.delayed.length > 0);
    const profileAborted = page.waitForEvent("requestfailed", {
      predicate: (request) => new URL(request.url()).pathname === PROFILE,
    });
    await close.click();
    upstream.colour("foreign");
    await open.click();
    await settled(2);
    upstream.release();
    const abandoned = await profileAborted;
    assert.match(abandoned.failure().errorText, /ERR_ABORTED/);
    colour.refused = await sample(canvas, sx, sy);
    assert.deepEqual(colour.refused, GREEN);
    await page.locator("#ribbon-tab-inspect").click();
    colour.notice = await inspect.textContent();
    assert.equal(colour.notice, "Some visible ICC profiles could not be applied.");
    colour.foreignRequests = foreignRequests.length;
    assert.equal(colour.foreignRequests, 0);
    await close.click();
    upstream.colour("display-class");
    await open.click();
    await settled(2);
    colour.displayProfile = await sample(canvas, sx, sy);
    colour.displayNotice = await inspect.textContent();
    assert.deepEqual(colour.displayProfile, GREEN);
    assert.equal(colour.displayNotice, colour.notice);
    await close.click();
    assert.equal(await inspect.isVisible(), false);
    witness.colour = colour;
    if (product) {
      assert.deepEqual(await observeSlideProduct(viewer.url, assets), product);
      witness.servedSlideSha256 = product.servedSlideSha256;
      await printSlide({ runId, binary, product, action, witness });
    }
    process.stdout.write("F-144 Chromium: visible frame addresses, sparse and edge clipping, cache and stale responses passed\nF-145 Chromium: optical-path ICC, cached colour, and refused profile isolation passed\n");
  } finally {
    upstream.release();
    if (browser) await browser.close();
    if (viewer) stopByPid(viewer.pid);
    upstream.close();
  }
}

await verifyWholeSlide();
