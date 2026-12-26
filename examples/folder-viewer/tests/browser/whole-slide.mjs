/* global Blob, volumeWorker */
// A wholly synthetic WSI archive. No whole-instance route exists.
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import http from "node:http";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { correlationCase, mixedCase, observeSlideProduct, printSlide, slideCase } from "./whole-slide-case.mjs";
import { once } from "node:events";
import { pathToFileURL } from "node:url";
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

const FLUORESCENCE = {
  fineA: "2.25.1451", fineB: "2.25.1452", finePalette: "2.25.1453",
  coarseA: "2.25.1454", coarseB: "2.25.1455", coarsePalette: "2.25.1456",
};
const PALETTE_PROFILE = PREFIX + "/bulk/channel-profile";

function fluorescentPath(name, wavelength) {
  return { ...path, "00480106": value("SH", name), "00220055": value("FL", wavelength) };
}

function palettePath(gamma, remote, dark) {
  const item = fluorescentPath("archived", 530);
  const palette = {};
  for (const [channel, intensity] of [0, 64, 128].entries()) {
    palette["0028110" + (channel + 1)] = value("US", 2, 0, 16);
    palette["0028120" + (channel + 1)] = {
      vr: "OW", InlineBinary: Buffer.from([0, 0, intensity, dark ? 0 : intensity]).toString("base64"),
    };
  }
  item["00480120"] = value("SQ", palette);
  item["00282000"] = remote ? { vr: "OB", BulkDataURI: PALETTE_PROFILE }
    : { vr: "OB", InlineBinary: gamma.toString("base64") };
  return item;
}

function fluorescentMetadata(uid, scale, opticalPath, positions, bits) {
  const spacing = .01 * scale;
  const data = metadata(uid, 1400 / scale, 800 / scale, spacing, positions.map((x) => [x, 0]));
  data["00280002"] = value("US", 1);
  data["00280004"] = value("CS", "MONOCHROME2");
  delete data["00280006"];
  data["00280100"] = value("US", bits);
  data["00280101"] = value("US", bits);
  data["00280102"] = value("US", bits - 1);
  data["00480105"] = value("SQ", opticalPath);
  data["52009230"] = value("SQ", ...positions.map((x) => {
    const group = frame(x, 0);
    group["00480207"] = value("SQ", { "00480106": opticalPath["00480106"] });
    group["0048021A"].Value[0]["0040072A"] = value("DS", x * spacing);
    return group;
  }));
  return data;
}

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

export function metadata(uid, width, height, spacing, positions) {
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
  let blendMode = null;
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
    if (resource === PALETTE_PROFILE && blendMode) {
      const body = blendMode === "refused" ? displayProfile : gamma;
      const send = () => reply.writeHead(200, { "Content-Type": "application/octet-stream" }).end(body);
      if (blendMode === "delayed") delayed.push(send);
      else send();
      return;
    }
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
      if (blendMode) {
        const { fineA, fineB, finePalette, coarseA, coarseB, coarsePalette } = FLUORESCENCE;
        const a = fluorescentPath("sample-a", 470);
        const b = fluorescentPath("sample-b", 620);
        return json([
          fluorescentMetadata(fineA, 1, a, [400, 800], 8),
          fluorescentMetadata(fineB, 1, b, [800, 400], 16),
          fluorescentMetadata(finePalette, 1, palettePath(gamma, false), [400], 8),
          fluorescentMetadata(coarseA, 2, a, [0, 400], 8),
          fluorescentMetadata(coarseB, 2, b, [0], 16),
          fluorescentMetadata(coarsePalette, 2, palettePath(gamma, true, blendMode === "dark"), [0], 8),
        ]);
      }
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
    const rgb = match && (blendMode ? {
      [FLUORESCENCE.fineA]: [[128], [220]],
      [FLUORESCENCE.fineB]: [[0, 128], [0, 64]],
      [FLUORESCENCE.finePalette]: [[1]],
      [FLUORESCENCE.coarseA]: [[128], [220]],
      [FLUORESCENCE.coarseB]: [[0, 64]],
      [FLUORESCENCE.coarsePalette]: [[1]],
    }[match[1]] : colors[match[1]])?.[Number(match[2]) - 1];
    if (!rgb || request.method !== "GET" || !request.headers.accept?.includes(SYNTAX)) {
      reply.writeHead(406).end();
      return;
    }
    const [uid, frameNumber] = match.slice(1);
    const invalid = refuse && uid === FINE && frameNumber === "2";
    function send() {
      const data = Buffer.alloc(SIZE * SIZE * rgb.length, Buffer.from(rgb));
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
    blend(mode) { profileMode = null; blendMode = mode; },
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
    page.on("pageerror", (error) => errors.push(correlation ? error.stack : error.message));
    const mixed = process.argv.includes("--mixed");
    const correlation = process.argv.includes("--correlation");
    if (correlation) await page.setViewportSize({ width: 4300, height: 1760 });
    if (mixed) {
      await page.addInitScript(() => {
        const NativeWorker = window.Worker;
        const refused = new Set();
        window.Worker = class extends NativeWorker {
          postMessage(message, transfer) {
            if (message.viewport === 0 && !refused.has(message.kind)) {
              if (message.kind === "plane") {
                refused.add(message.kind);
                return super.postMessage({ ...message, index: -1 }, transfer);
              }
              if (message.kind === "time-construct") {
                refused.add(message.kind);
                return super.postMessage({ ...message, time: -1 }, transfer);
              }
            }
            return super.postMessage(message, transfer);
          }
        };
      });
    }
    await page.goto(viewer.url);
    if (mixed || correlation) {
      await page.locator("#source-synthetic").click();
      await page.locator('.cell[data-cell="0"] canvas.view').waitFor({ state: "visible" });
      assert.equal(await page.evaluate(() => chooseWindow(viewports[0], {
        override: { center: 50, width: 250, fn: "LINEAR", from: "manual" },
      })), true);
    }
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
    if (correlation) {
      await open.click();
      await settled(1);
      await page.locator("#ribbon-tab-compare").click();
      await page.locator("#mixed-compare").click();
      await page.locator('.cell[data-scene-source="volume"] .mpr-plane').waitFor();
      await page.waitForFunction(() => Boolean(viewports[0].mprShownStamp));
      await settled(1);
      await page.locator("#sidebar-tab-annotations").click();
      const correlationPanel = page.locator("#point-correlation");
      await correlationPanel.waitFor();
      const action = await observeImagesControl(page, viewer.url, page, correlationCase.control);
      const points = [];
      const place = page.getByRole("button", { name: "Place correlation point", exact: true });
      const volumeCanvas = page.locator('.cell[data-scene-source="volume"] .mpr-plane');
      const slideMarker = page.locator('.cell[data-scene-source="pyramid"] .correlation-marker');
      const volumeMarker = page.locator('.cell[data-scene-source="volume"] .correlation-marker');
      const words = page.locator("#correlation-coordinates");
      const clickSlidePoint = async () => {
        const box = await canvas.boundingBox();
        const scale = Math.min(box.width / 1400, box.height / 800);
        // The wide viewport makes an individual finest-level pixel
        // addressable with an actual click. Its centre is (550.5, 400.5)
        // in edge coordinates, so PS3.3 gives (5.5, 4.0) mm here.
        await canvas.click({ position: {
          x: (box.width - scale * 1400) / 2 + 550.5 * scale,
          y: (box.height - scale * 800) / 2 + 400.5 * scale,
        } });
      };
      const clickVolumePoint = async (column, row) => {
        const box = await volumeCanvas.boundingBox();
        await volumeCanvas.click({ position: { x: (column + .5) / 128 * box.width,
          y: (row + .5) / 96 * box.height } });
      };

      await place.click();
      await page.route("**/annotation-correlation", async route => {
        const request = route.request().postDataJSON();
        request.sop = COARSE;
        await route.continue({ postData: JSON.stringify(request) });
      }, { times: 1 });
      await clickSlidePoint();
      await page.getByText("The point or registration could not be applied.").waitFor();
      await clickSlidePoint();
      await page.getByText("Choose its matching point on the volume.").waitFor();
      assert.equal(await page.locator("#correlation-points button").count(), 0);
      await page.getByRole("button", { name: "Cancel pair", exact: true }).click();
      await place.click();
      await clickSlidePoint();
      await page.getByText("Choose its matching point on the volume.").waitFor();
      await clickVolumePoint(20, 30);
      await page.getByRole("button", { name: "Point 1 · Manual pair" }).waitFor();
      assert.match(await words.textContent(), /Slide \(5\.50, 4\.00, 0\.00\) mm\. Volume \(10\.00, 21\.00, 0\.00\)/);
      points.push(await words.textContent());
      await slideMarker.waitFor();
      await volumeMarker.waitFor();
      assert.equal(await slideMarker.getAttribute("data-derived"), "false");
      assert.equal(await volumeMarker.getAttribute("data-derived"), "false");
      await place.click();
      await clickSlidePoint();
      await page.getByText("Choose its matching point on the volume.").waitFor();
      await clickVolumePoint(20, 30);
      await page.getByText("This point pair is already saved.").waitFor();
      assert.equal(await page.locator("#correlation-points button").count(), 1);

      const file = page.locator("#correlation-file");
      const registration = {
        slideFrame: "2.25.1445", volumeFrame: "2.25.44000",
        slideMmToPatientLpsMm: [[0, -1, 0, 24], [1, 0, 0, 8.5], [0, 0, 1, 5], [0, 0, 0, 1]],
      };
      const loadRegistration = (record) => file.setInputFiles({
        name: "synthetic-alignment.json", mimeType: "application/json", buffer: Buffer.from(JSON.stringify(record)),
      });
      await loadRegistration({ ...registration, slideFrame: "2.25.999" });
      await page.getByText("The point or registration could not be applied.").waitFor();
      assert.equal(await page.getByRole("button", { name: "Point 1 · Manual pair" }).getAttribute("aria-pressed"), "true");
      await loadRegistration(registration);
      await page.getByText("Registration loaded for the matching frames.").waitFor();
      await place.click();
      await clickSlidePoint();
      await page.getByRole("button", { name: "Point 2 · Registration" }).waitFor();
      assert.match(await words.textContent(), /Volume \(20\.00, 14\.00, 5\.00\)/);
      points.push(await words.textContent());
      await page.getByRole("button", { name: "Show counterpart", exact: true }).click();
      await page.waitForFunction(() => viewports[0].mprShownStamp?.index === 2);
      await volumeMarker.waitFor();
      assert.equal(await volumeMarker.getAttribute("data-derived"), "true");
      assert.ok(await page.locator('.cell.active[data-scene-source="volume"]').isVisible());
      const destinationSlice = await page.evaluate(() => viewports[0].mprShownStamp.index);

      await place.click();
      await clickVolumePoint(42, 20);
      await page.getByRole("button", { name: "Point 3 · Registration" }).waitFor();
      assert.match(await words.textContent(), /Slide \(5\.50, 3\.00, 0\.00\)/);
      await slideMarker.waitFor();
      assert.equal(await slideMarker.getAttribute("data-derived"), "true");
      points.push(await words.textContent());
      await loadRegistration(registration);
      await page.getByText("This registration is already loaded.").waitFor();
      assert.equal(await page.locator("#correlation-points button").count(), 3);
      await page.getByRole("button", { name: "Show counterpart", exact: true }).click();
      await page.locator('.cell.active[data-scene-source="pyramid"]').waitFor();
      await viewerAction(page.locator("#fit"), "click");
      await settled(1);

      const edge = { ...registration, slideMmToPatientLpsMm: registration.slideMmToPatientLpsMm.map(
        (row, index) => index === 2 ? [0, 0, 1, 31] : row,
      ) };
      await loadRegistration(edge);
      await page.getByText("Registration loaded for the matching frames.").waitFor();
      await place.click();
      await clickSlidePoint();
      await page.getByText("The registered point is outside the available destination image.").waitFor();
      assert.equal(await page.locator("#correlation-points button").count(), 1);
      await page.getByRole("button", { name: "Clear registration" }).click();

      async function holdPoint() {
        let release;
        const held = new Promise(resolve => { release = resolve; });
        let captured;
        const capture = new Promise(resolve => { captured = resolve; });
        const handler = async route => {
          if (route.request().postDataJSON().operation !== "slide-point") return route.continue();
          const response = await route.fetch();
          captured();
          await held;
          await route.fulfill({ response }).catch(() => {});
        };
        await page.route("**/annotation-correlation", handler);
        await place.click();
        await clickSlidePoint();
        await capture;
        return async () => {
          release();
          await page.unroute("**/annotation-correlation", handler);
        };
      }

      let release = await holdPoint();
      await page.getByRole("button", { name: "Point 1 · Manual pair" }).click();
      await release();
      assert.equal(await page.locator("#correlation-points button").count(), 1);
      await page.getByRole("button", { name: "Point 1 · Manual pair" }).waitFor();

      await viewerAction(page.locator("#layout"), "click");
      await page.getByRole("menuitem", { name: "3 by 2", exact: true }).click();
      await page.locator('.cell[data-cell="5"]').waitFor();
      await settled(1);
      release = await holdPoint();
      await page.locator('.cell[data-cell="5"]').click();
      await viewerAction(page.locator("#mixed-place-slide"), "click");
      await page.locator('.cell[data-cell="5"] #slide-canvas').waitFor();
      await release();
      assert.equal(await page.locator("#correlation-points button").count(), 1);
      await settled(1);
      release = await holdPoint();
      await close.click();
      await release();
      await correlationPanel.waitFor({ state: "hidden" });
      assert.equal(await page.locator(".correlation-marker").count(), 0);
      await viewerAction(open, "click");
      await settled(1);
      await viewerAction(page.locator("#mixed-compare"), "click");
      await page.locator('.cell[data-scene-source="volume"] .mpr-plane').waitFor();
      await page.waitForFunction(() => Boolean(viewports[0].mprShownStamp));
      await page.locator("#sidebar-tab-annotations").click();
      await correlationPanel.waitFor();
      assert.equal(await page.locator("#correlation-points button").count(), 0);
      await place.click();
      await clickSlidePoint();
      await page.getByText("Choose its matching point on the volume.").waitFor();
      await clickVolumePoint(20, 30);
      await page.getByRole("button", { name: "Point 1 · Manual pair" }).waitFor();
      await place.click();
      await clickSlidePoint();
      await page.getByText("Choose its matching point on the volume.").waitFor();
      await clickVolumePoint(24, 32);
      await page.getByRole("button", { name: "Point 2 · Manual pair" }).waitFor();
      await volumeMarker.waitFor();
      const volumeCell = page.locator('.cell[data-scene-source="volume"]');
      await viewerAction(page.locator("#tool-rotate-planar"), "click");
      const cellBox = await volumeCell.boundingBox();
      const markerBox = await volumeMarker.boundingBox();
      const centre = [cellBox.x + cellBox.width / 2, cellBox.y + cellBox.height / 2];
      await page.mouse.move(centre[0] + 110, centre[1]);
      await page.mouse.down();
      await page.mouse.move(centre[0] - 110, centre[1]);
      await page.mouse.up();
      const angle = await page.evaluate(() => viewports[0].rotation);
      assert.ok(Math.abs(angle) > 170);
      const radians = angle * Math.PI / 180;
      const dx = markerBox.x + markerBox.width / 2 - centre[0];
      const dy = markerBox.y + markerBox.height / 2 - centre[1];
      const rotated = await volumeMarker.boundingBox();
      assert.ok(Math.abs(rotated.x + rotated.width / 2 -
        (centre[0] + dx * Math.cos(radians) - dy * Math.sin(radians))) < 1.5);
      assert.ok(Math.abs(rotated.y + rotated.height / 2 -
        (centre[1] + dx * Math.sin(radians) + dy * Math.cos(radians))) < 1.5);

      const recoveredIndex = await page.evaluate(() => viewports[0].mprShownStamp.index);
      await page.evaluate(() => volumeWorker.dispatchEvent(new window.Event("error")));
      await volumeMarker.waitFor({ state: "hidden" });
      await page.getByRole("button", { name: "Point 1 · Manual pair" }).click();
      await viewerAction(page.locator("#tool-scroll"), "click");
      await volumeCell.click();
      await page.keyboard.press("ArrowDown");
      await page.waitForFunction(index => viewports[0].mprShownStamp?.index === index + 1, recoveredIndex);
      await page.keyboard.press("ArrowUp");
      await page.waitForFunction(index => viewports[0].mprShownStamp?.index === index, recoveredIndex);
      await volumeMarker.waitFor();
      assert.equal(await page.getByRole("button", { name: "Point 1 · Manual pair" }).getAttribute("aria-pressed"), "true");
      assert.deepEqual(errors, []);
      if (product) {
        assert.deepEqual(await observeSlideProduct(viewer.url, assets), product);
        await printSlide({ runId, binary, product, action, witness: {
          points, destinationSlice, wrongFrameRefused: true, retired: true, edgeRefused: true, duplicateRetained: true, rotated: true, recovered: true,
          servedSlideSha256: product.servedSlideSha256,
        } });
      }
      process.stdout.write("F-148 Chromium: manual pairs, both registration directions, refusal and retirement passed\n");
      return;
    }
    if (mixed) {
      await open.click();
      await settled(2);
      await page.locator("#ribbon-tab-compare").click();
      const compare = page.getByRole("button", { name: "Compare slide and volume", exact: true });
      assert.equal(await compare.count(), 1, "Compare offers a mixed layout for the open slide and CT");
      const action = await observeImagesControl(page, viewer.url, page, mixedCase.control);
      await compare.click();
      await page.getByText("The mixed layout could not be applied.").waitFor();
      assert.deepEqual(await page.evaluate(() => viewports[0].overrideWindow), {
        center: 50, width: 250, fn: "LINEAR", from: "manual",
      });
      assert.equal(await page.locator('[data-scene-source="volume"]').count(), 0);
      await page.evaluate(() => {
        const series = seriesOf(viewports[0]);
        const indices = series.images.map((_, index) => index);
        const pivot = Math.floor(indices.length / 2);
        const timeGroups = [indices.slice(0, pivot), indices.slice(pivot)];
        series.timeAxis = {
          timeGroups,
          inverse: timeGroups.flatMap((group, time) => group.map((_, slice) => [time, slice])),
        };
      });
      await compare.click();
      await page.getByText("The mixed layout could not be applied.").waitFor({ timeout: 5000 });
      assert.equal(await page.evaluate(() => viewports[0].overrideWindow?.width), 250);
      assert.equal(await page.locator('[data-scene-source="volume"]').count(), 0);
      await page.evaluate(() => { seriesOf(viewports[0]).timeAxis = null; });
      await compare.click();
      const volume = page.locator('.cell[data-cell="0"][data-scene-source="volume"]');
      const slide = page.locator('.cell[data-cell="1"][data-scene-source="pyramid"]');
      const volumeCanvas = volume.locator(".mpr-wrap canvas");
      const chooseLayout = async (label) => {
        await viewerAction(page.locator("#layout"), "click");
        await page.getByRole("menuitem", { name: label, exact: true }).click();
      };
      await volumeCanvas.waitFor({ state: "visible" });
      await page.waitForFunction(() => Boolean(viewports[0].mprShownStamp));
      await slide.locator("#slide-canvas").waitFor({ state: "visible" });
      await settled(2);
      const boxes = await Promise.all([volume.boundingBox(), slide.boundingBox()]);
      assert.ok(boxes[0].x + boxes[0].width <= boxes[1].x);
      const box = await canvas.boundingBox();
      const fit = Math.min(box.width / 1400, box.height / 800);
      const sx = (box.width - 1400 * fit) / 2 + 550 * fit;
      const sy = box.height / 2;
      await checkPixel(canvas, sx, sy, GREEN);

      const oldSlice = await page.evaluate(() => viewports[0].mprShownStamp.index);
      await canvas.click({ position: { x: sx, y: sy } });
      await page.locator("#ribbon-tab-navigate").click();
      assert.equal(await page.locator("#tool-scroll").isDisabled(), true);
      assert.equal(await page.locator("#tool-zoom").isEnabled(), true);
      await page.mouse.move(box.x + sx, box.y + sy);
      await page.mouse.wheel(0, -330);
      await settled(1);
      assert.equal(await page.evaluate(() => viewports[0].mprShownStamp.index), oldSlice);

      const slidePixels = await canvas.evaluate(element => element.toDataURL());
      await volumeCanvas.click();
      assert.equal(await page.locator("#tool-scroll").isEnabled(), true);
      assert.equal(await page.locator("#tool-zoom").isDisabled(), true);
      const volumePixels = await volumeCanvas.screenshot();
      await page.keyboard.press("ArrowDown");
      await page.waitForFunction((index) => viewports[0].mprShownStamp?.index !== index, oldSlice);
      await waitFor(async () => !volumePixels.equals(await volumeCanvas.screenshot()));
      assert.equal(await canvas.evaluate(element => element.toDataURL()) === slidePixels, true);

      await page.route("**/viewport-scene", async (route) => {
        const change = route.request().postDataJSON();
        change.layout.sources.find(source => source?.kind === "pyramid").frame = "2.25.999";
        await route.continue({ postData: JSON.stringify(change) });
      }, { times: 1 });
      await chooseLayout("3 by 2");
      await page.getByText("The mixed layout could not be applied.").waitFor();
      assert.ok(await slide.isVisible());
      assert.equal(await canvas.evaluate(element => element.toDataURL()) === slidePixels, true);
      await page.route("**/viewport-scene", async (route) => {
        const change = route.request().postDataJSON();
        change.layout.sources.find(source => source?.kind === "volume").id = "unowned-series";
        await route.continue({ postData: JSON.stringify(change) });
      }, { times: 1 });
      await chooseLayout("3 by 2");
      await page.getByText("The mixed layout could not be applied.").waitFor();
      assert.ok(await slide.isVisible());
      assert.equal(await page.locator('.cell[data-cell="5"]:visible').count(), 0);
      let releaseResize;
      const holdResize = new Promise((resolve) => { releaseResize = resolve; });
      let resizePending;
      const resizeReady = new Promise((resolve) => { resizePending = resolve; });
      await page.route("**/viewport-scene", async (route) => {
        const response = await route.fetch();
        resizePending();
        await holdResize;
        await route.fulfill({ response });
      }, { times: 1 });
      await chooseLayout("3 by 2");
      await resizeReady;
      await slide.locator("#slide-canvas").click();
      releaseResize();
      await page.locator('.cell[data-cell="5"]').waitFor({ state: "visible" });
      assert.equal(await slide.evaluate(element => element.classList.contains("active")), true);
      await page.locator('.cell[data-cell="5"]').click();
      await page.locator("#mixed-place-slide").click();
      const movedSlide = page.locator('.cell[data-cell="5"][data-scene-source="pyramid"]');
      await movedSlide.locator("#slide-canvas").waitFor({ state: "visible" });
      assert.ok(await volume.isVisible());
      const revision = await movedSlide.getAttribute("data-scene-revision");
      await chooseLayout("2 by 1");
      await page.getByText("Move the slide and volume views into the smaller grid first.").waitFor();
      assert.equal(await movedSlide.getAttribute("data-scene-revision"), revision);
      assert.ok(await movedSlide.isVisible());

      await page.locator('.cell[data-cell="4"]').click();
      await page.evaluate(() => {
        const worker = volumeWorker;
        const send = worker.postMessage;
        worker.postMessage = function refuseFirstMixedPlane(message, transfer) {
          if (message.kind === "plane" && message.viewport === 4) {
            worker.postMessage = send;
            return send.call(this, { ...message, index: -1 }, transfer);
          }
          return send.call(this, message, transfer);
        };
      });
      await page.locator("#mixed-place-volume").click();
      await page.getByText("The mixed layout could not be applied.").waitFor();
      assert.equal(await page.locator('.cell[data-cell="4"]').getAttribute("data-scene-source"), "");
      assert.equal(await movedSlide.getAttribute("data-scene-revision"), revision);
      await page.evaluate(() => {
        const worker = volumeWorker;
        const send = worker.postMessage;
        worker.postMessage = function holdFirstMixedPlane(message, transfer) {
          if (message.kind === "plane" && message.viewport === 4) {
            worker.postMessage = send;
            window.__mixedSendPlane = () => send.call(this, message, transfer);
            return;
          }
          return send.call(this, message, transfer);
        };
      });
      await page.locator("#mixed-place-volume").click();
      await page.waitForFunction(() => Boolean(window.__mixedSendPlane));
      assert.equal(await page.locator('.cell[data-cell="4"]').getAttribute("data-scene-source"), "");
      const waitingIndex = await page.evaluate(() => viewports[4].viewIndex);
      await page.keyboard.press("ArrowDown");
      assert.equal(await page.evaluate(() => viewports[4].viewIndex), waitingIndex);
      await page.evaluate(() => window.__mixedSendPlane());
      const secondVolume = page.locator('.cell[data-cell="4"][data-scene-source="volume"]');
      await secondVolume.locator(".mpr-wrap canvas").waitFor({ state: "visible" });
      await page.waitForFunction(() => Boolean(viewports[4].mprShownStamp));
      await page.locator("#mixed-remove-volume").click();
      await secondVolume.waitFor({ state: "detached" });
      let releasePlan;
      const holdPlan = new Promise((resolve) => { releasePlan = resolve; });
      let planPending;
      const planned = new Promise((resolve) => { planPending = resolve; });
      let parkedPlan;
      await page.route("**/slide/plan/**", async (route) => {
        parkedPlan = route.request();
        const response = await route.fetch();
        planPending();
        await holdPlan;
        await route.fulfill({ response }).catch(() => {});
      }, { times: 1 });
      await movedSlide.locator("#slide-canvas").hover();
      await page.mouse.wheel(0, -100);
      await planned;
      const planRetired = page.waitForEvent("requestfailed", { predicate: request => request === parkedPlan });
      await page.locator('.cell[data-cell="1"]').click();
      await viewerAction(page.locator("#mixed-place-slide"), "click");
      await slide.locator("#slide-canvas").waitFor({ state: "visible" });
      assert.match((await planRetired).failure().errorText, /ERR_ABORTED/);
      releasePlan();
      await chooseLayout("2 by 1");
      await page.locator('.cell[data-cell="5"]').waitFor({ state: "hidden" });
      let release;
      const hold = new Promise((resolve) => { release = resolve; });
      let responding;
      const staged = new Promise((resolve) => { responding = resolve; });
      await page.route("**/viewport-scene", async (route) => {
        const response = await route.fetch();
        responding();
        await hold;
        await route.fulfill({ response }).catch(() => {});
      }, { times: 1 });
      await chooseLayout("3 by 2");
      await staged;
      await close.click();
      release();
      await panel.waitFor({ state: "hidden" });
      assert.equal(await page.locator("[data-scene-source]").count(), 0);

      await viewerAction(open, "click");
      await settled(2);
      await viewerAction(compare, "click");
      await volumeCanvas.waitFor({ state: "visible" });
      await chooseLayout("3 by 2");
      await page.locator('.cell[data-cell="4"]').click();
      await page.evaluate(() => {
        const worker = volumeWorker;
        const send = worker.postMessage;
        worker.postMessage = function trackStagedRelease(message, transfer) {
          if (message.kind === "plane" && message.viewport === 4) {
            window.__mixedStagedPlane = message;
            return;
          }
          if (message.kind === "release" && message.viewport === 4) {
            window.__mixedVolumeRelease = message;
            worker.postMessage = send;
          }
          return send.call(this, message, transfer);
        };
      });
      await page.locator("#mixed-place-volume").click();
      await page.waitForFunction(() => Boolean(window.__mixedStagedPlane));
      await close.click();
      await page.waitForFunction(() => {
        const sent = window.__mixedVolumeRelease;
        return sent?.series === window.__mixedStagedPlane.series
          && sent.generation === window.__mixedStagedPlane.generation;
      });
      assert.equal(await page.locator("[data-scene-source]").count(), 0);
      assert.deepEqual(errors, []);
      if (product) {
        assert.deepEqual(await observeSlideProduct(viewer.url, assets), product);
        await printSlide({ runId, binary, product, action, witness: {
          slidePixel: witness.colors[0], cells: [0, 1, 5, 4, 1], volumeSource: "generated",
          sliceChanged: true, independent: true, refused: true, retired: true,
          volumeRefused: true, stackWindowRetained: true, timepointRefused: true, heldVolume: true, volumeReleased: true, slidePlanAborted: true, focusRetained: true,
          servedSlideSha256: product.servedSlideSha256,
        } });
      }
      process.stdout.write("F-147 Chromium: mixed layout pixels, independent navigation, grid placement and retirement passed\n");
      return;
    }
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
    // PS3.3 C.8.12.4, C.8.12.5 and C.8.12.6. The two raw inputs at
    // the test point are 128/255 and 16384/65535 with distinct tints.
    // The archived palette and gamma-1 ICC add linear (0, 64, 128)/255.
    upstream.blend("valid");
    await open.click();
    await settled(2);
    const channelButton = page.locator("#slide-channels");
    const blend = {};
    async function showChannels() {
      await page.locator("#ribbon-tab-image").click();
      await channelButton.click();
      await page.locator("#slide-channel-settings").waitFor();
      await page.evaluate(() => {
        for (const [name, colour] of [["sample-a", "#ff4000"], ["sample-b", "#40ffff"]]) {
          const input = document.querySelector('[aria-label="' + name + ' colour"]');
          input.value = colour;
          input.dispatchEvent(new Event("input", { bubbles: true }));
        }
      });
    }
    async function blendPixel(expected) {
      await waitFor(async () => JSON.stringify(await sample(canvas, sx, sy)) === JSON.stringify(expected));
      return sample(canvas, sx, sy);
    }

    await showChannels();
    blend.coarse = await blendPixel([190, 192, 225]);
    await waitFor(async () => (await panel.locator("output").textContent()).includes("unavailable"));
    blend.partialNotice = await panel.locator("output").textContent();
    blend.archiveShown = await page.locator("#slide-channel-list").getByText("Archive palette").isVisible();
    assert.equal(blend.archiveShown, true);
    assert.equal(await page.getByLabel("archived colour", { exact: true }).count(), 0);
    const requestsBeforeGain = upstream.requests.length;
    const gain = page.getByLabel("sample-b brightness", { exact: true });
    await gain.fill("0.5");
    blend.adjusted = await blendPixel([189, 170, 207]);
    await gain.fill("1");
    await blendPixel(blend.coarse);
    blend.gainRequests = upstream.requests.length - requestsBeforeGain;
    assert.equal(blend.gainRequests, 0);

    const channelB = page.getByRole("checkbox", { name: "sample-b", exact: true });
    await page.route("**/slide/blend-plan/*", route => route.fulfill({ status: 413, body: "" }), { times: 1 });
    await channelB.uncheck();
    await waitFor(async () => (await panel.locator("output").textContent()).includes("could not be applied"));
    blend.rollback = await channelB.isChecked() && JSON.stringify(await sample(canvas, sx, sy)) === JSON.stringify(blend.coarse);
    assert.equal(blend.rollback, true);
    await channelB.uncheck();
    await blendPixel([188, 143, 188]);
    const beforeZoom = upstream.requests.length;
    await page.locator("#ribbon-tab-navigate").click();
    await page.mouse.move(box.x + sx, box.y + sy);
    let refusedCamera;
    await page.route("**/slide/blend-plan/*", route => {
      refusedCamera = route.request().postDataJSON().camera;
      return route.fulfill({ status: 413, body: "" });
    }, { times: 1 });
    await page.mouse.wheel(0, -350);
    await waitFor(async () => (await panel.locator("output").textContent()).includes("could not be applied"));
    assert.equal(await panel.getAttribute("data-level"), "1");
    const retriedCamera = page.waitForRequest((request) => new URL(request.url()).pathname.startsWith("/slide/blend-plan/"));
    await page.mouse.wheel(0, -350);
    const solved = await retriedCamera;
    blend.cameraRollback = JSON.stringify(solved.postDataJSON().camera) === JSON.stringify(refusedCamera);
    assert.equal(blend.cameraRollback, true);
    await waitFor(async () => await panel.getAttribute("data-level") === "0");
    await blendPixel([188, 143, 188]);
    blend.disabledRequests = upstream.requests.slice(beforeZoom).filter((path) =>
      path.startsWith(tile(FLUORESCENCE.fineB, ""))).length;
    assert.equal(blend.disabledRequests, 0);
    await channelB.check();
    blend.fine = await blendPixel([190, 192, 225]);
    assert.ok(upstream.requests.includes(tile(FLUORESCENCE.fineB, 2)));
    const beforeFit = upstream.requests.length;
    await viewerAction(page.locator("#fit"), "click");
    await waitFor(async () => await panel.getAttribute("data-level") === "1");
    blend.revisited = await blendPixel(blend.coarse);
    blend.fitRequests = upstream.requests.length - beforeFit;
    assert.equal(blend.fitRequests, 0);
    await close.click();

    // A valid 16-bit table whose entries are all below 256 must stay
    // dark. The legacy stack depth fallback would draw [0,137,188].
    upstream.blend("dark");
    await open.click();
    await settled(2);
    await showChannels();
    await page.getByRole("checkbox", { name: "sample-a", exact: true }).uncheck();
    await channelB.uncheck();
    blend.strictWide = await blendPixel([0, 3, 6]);
    await close.click();

    upstream.blend("delayed");
    await open.click();
    await settled(2);
    await showChannels();
    await waitFor(() => upstream.delayed.length > 0);
    const blendAborted = page.waitForEvent("requestfailed", {
      predicate: (request) => new URL(request.url()).pathname === PALETTE_PROFILE,
    });
    await close.click();

    upstream.blend("refused");
    await open.click();
    await settled(2);
    await showChannels();
    blend.refused = await blendPixel([190, 143, 137]);
    upstream.release();
    const oldBlend = await blendAborted;
    blend.aborted = /ERR_ABORTED/.test(oldBlend.failure().errorText);
    assert.equal(blend.aborted, true);
    await blendPixel(blend.refused);
    await waitFor(async () => (await panel.locator("output").textContent()).includes("unavailable"));
    blend.refusalNotice = await panel.locator("output").textContent();
    await close.click();
    assert.equal(await channelButton.isVisible(), false);
    assert.deepEqual(errors, []);
    witness.blend = blend;
    if (product) {
      assert.deepEqual(await observeSlideProduct(viewer.url, assets), product);
      witness.servedSlideSha256 = product.servedSlideSha256;
      await printSlide({ runId, binary, product, action, witness });
    }
    process.stdout.write("F-144 Chromium: visible frame addresses, sparse and edge clipping, cache and stale responses passed\nF-145 Chromium: optical-path ICC, cached colour, and refused profile isolation passed\nF-146 Chromium: unsigned channel blend, authored palette, cache and refusal passed\n");
  } finally {
    upstream.release();
    if (browser) await browser.close();
    if (viewer) stopByPid(viewer.pid);
    upstream.close();
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await verifyWholeSlide();
