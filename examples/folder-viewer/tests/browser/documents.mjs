// F-258. Synthetic local capture through the same Documents action used by readers.
/* global settledLocalCaptureImage, requestAnimationFrame, remoteCaptureSettled, remoteOwnerAt, remotePairs, settledVolumeCapture, volumeNextId:writable, volumeSend, setLayout, loadSeries */
import { viewerAction, viewerTool } from "./viewer-tool.mjs";
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { isEntryPoint } from "../../../../tools/bench/src/paths.mjs";
import { ensureViewerBinary, longEl, reportedBuild, shortEl, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { startSyntheticDicomweb } from "./dicomweb.mjs";
import { GPU_ARGS, TIER_C_ARGS } from "./gpu_env.mjs";
import { drag, mode, observedTier, setup, writeFixture } from "./volume-ray.mjs";

const STUDY = "2.25.25800";
const SC = "1.2.840.10008.5.1.4.1.1.7";
const RGB_SC = "1.2.840.10008.5.1.4.1.1.7.4";
const CT = "1.2.840.10008.5.1.4.1.1.2";
const GSPS = "1.2.840.10008.5.1.4.1.1.11.1";
const GSPS_SERIES = STUDY + ".7";
const GSPS_SOURCE = GSPS_SERIES + ".1";
const EXPLICIT_LE = "1.2.840.10008.1.2.1";
const RGB = [7, 21, 51, 5, 17, 42, 250, 30, 2];

function padded(value, pad = " ") {
  return Buffer.from(value.length % 2 === 0 ? value : value + pad, "ascii");
}

function word(value) {
  const bytes = Buffer.alloc(2);
  bytes.writeUInt16LE(value);
  return bytes;
}

const ui = (value) => padded(value, "\0");

function part10(sopClass, instance, dataset) {
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", ui(sopClass)),
    shortEl(2, 3, "UI", ui(instance)),
    shortEl(2, 0x10, "UI", ui(EXPLICIT_LE)),
    shortEl(2, 0x12, "UI", ui("2.25.25801")),
  ]);
  const size = Buffer.alloc(4);
  size.writeUInt32LE(meta.length);
  return Buffer.concat([Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", size), meta, ...dataset]);
}

function sourceImage(number, colour) {
  const sopClass = colour ? RGB_SC : CT;
  const instance = STUDY + "." + number + ".1";
  const pixels = colour ? [...Array(9).fill(42), ...RGB] : [0, 1, 2, 0];
  return part10(sopClass, instance, [
    shortEl(8, 0x16, "UI", ui(sopClass)),
    shortEl(8, 0x18, "UI", ui(instance)),
    shortEl(8, 0x20, "DA", padded("20240229")),
    shortEl(8, 0x60, "CS", padded(colour ? "OT" : "CT")),
    shortEl(0x10, 0x10, "PN", padded("Synthetic^Capture")),
    shortEl(0x20, 0x0d, "UI", ui(STUDY)),
    shortEl(0x20, 0x0e, "UI", ui(STUDY + "." + number)),
    shortEl(0x20, 0x11, "IS", padded(String(number))),
    shortEl(0x20, 0x13, "IS", padded("1")),
    shortEl(0x28, 2, "US", word(colour ? 3 : 1)),
    shortEl(0x28, 4, "CS", padded(colour ? "RGB" : "MONOCHROME2")),
    ...(colour
      ? [shortEl(0x28, 6, "US", word(0)), shortEl(0x28, 8, "IS", padded("2"))]
      : []),
    shortEl(0x28, 0x10, "US", word(1)),
    shortEl(0x28, 0x11, "US", word(3)),
    shortEl(0x28, 0x100, "US", word(8)),
    shortEl(0x28, 0x101, "US", word(8)),
    shortEl(0x28, 0x102, "US", word(7)),
    shortEl(0x28, 0x103, "US", word(0)),
    ...(colour ? [] : [shortEl(0x28, 0x1050, "DS", padded("1.5")), shortEl(0x28, 0x1051, "DS", padded("3"))]),
    longEl(0x7fe0, 0x10, "OB", Buffer.from(pixels)),
  ]);
}

function sequence(group, tag, elements) {
  const dataset = Buffer.concat(elements);
  const item = Buffer.alloc(8);
  item.writeUInt16LE(0xfffe);
  item.writeUInt16LE(0xe000, 2);
  item.writeUInt32LE(dataset.length, 4);
  return longEl(group, tag, "SQ", Buffer.concat([item, dataset]));
}

function numbers(values, floats = false) {
  const bytes = Buffer.alloc(values.length * 4);
  values.forEach((value, index) => {
    if (floats) bytes.writeFloatLE(value, index * 4);
    else bytes.writeInt32LE(value, index * 4);
  });
  return bytes;
}

function presentationSource(alternateWindow = false) {
  return part10(CT, GSPS_SOURCE, [
    shortEl(8, 0x16, "UI", ui(CT)),
    shortEl(8, 0x18, "UI", ui(GSPS_SOURCE)),
    shortEl(8, 0x60, "CS", padded("CT")),
    shortEl(0x20, 0x0d, "UI", ui(STUDY)),
    shortEl(0x20, 0x0e, "UI", ui(GSPS_SERIES)),
    shortEl(0x20, 0x11, "IS", padded("7")),
    shortEl(0x20, 0x13, "IS", padded("1")),
    shortEl(0x28, 2, "US", word(1)),
    shortEl(0x28, 4, "CS", padded("MONOCHROME1")),
    shortEl(0x28, 0x10, "US", word(3)),
    shortEl(0x28, 0x11, "US", word(4)),
    shortEl(0x28, 0x100, "US", word(8)),
    shortEl(0x28, 0x101, "US", word(8)),
    shortEl(0x28, 0x102, "US", word(7)),
    shortEl(0x28, 0x103, "US", word(0)),
    shortEl(0x28, 0x1050, "DS", padded(alternateWindow ? "103\\104\\103.5" : "103")),
    shortEl(0x28, 0x1051, "DS", padded(alternateWindow ? "16\\16\\16" : "16")),
    shortEl(0x28, 0x1052, "DS", padded("100")),
    shortEl(0x28, 0x1053, "DS", padded("3")),
    longEl(0x7fe0, 0x10, "OB", Buffer.from([9, 0, 1, 9, 9, 2, 3, 9, 9, 9, 9, 9])),
  ]);
}

function presentationState({ source = GSPS_SOURCE, shutter = false, spacing = null } = {}) {
  const instance = STUDY + ".8.1";
  const label = padded("POINTS");
  return part10(GSPS, instance, [
    shortEl(8, 0x16, "UI", ui(GSPS)),
    shortEl(8, 0x18, "UI", ui(instance)),
    shortEl(8, 0x60, "CS", padded("PR")),
    sequence(8, 0x1115, [
      sequence(8, 0x1140, [
        shortEl(8, 0x1150, "UI", ui(CT)),
        shortEl(8, 0x1155, "UI", ui(source)),
      ]),
      shortEl(0x20, 0x0e, "UI", ui(GSPS_SERIES)),
    ]),
    ...(shutter ? [shortEl(0x18, 0x1600, "CS", padded("RECTANGULAR"))] : []),
    shortEl(0x20, 0x0d, "UI", ui(STUDY)),
    shortEl(0x20, 0x0e, "UI", ui(STUDY + ".8")),
    shortEl(0x28, 0x1052, "DS", padded("0")),
    shortEl(0x28, 0x1053, "DS", padded("2")),
    shortEl(0x28, 0x1054, "LO", padded("US")),
    sequence(0x28, 0x3110, [
      shortEl(0x28, 0x1050, "DS", padded("3")),
      shortEl(0x28, 0x1051, "DS", padded("6")),
      shortEl(0x28, 0x1056, "CS", padded("LINEAR_EXACT")),
    ]),
    sequence(0x70, 1, [
      shortEl(0x70, 2, "CS", label),
      sequence(0x70, 9, [
        shortEl(0x70, 5, "CS", padded("PIXEL")),
        shortEl(0x70, 0x20, "US", word(2)),
        shortEl(0x70, 0x21, "US", word(1)),
        shortEl(0x70, 0x22, "FL", numbers([1.5, 0.5], true)),
        shortEl(0x70, 0x23, "CS", padded("POINT")),
      ]),
    ]),
    sequence(0x70, 0x5a, [
      shortEl(0x70, 0x52, "SL", numbers([2, 1])),
      shortEl(0x70, 0x53, "SL", numbers([3, 2])),
      shortEl(0x70, 0x100, "CS", padded("SCALE TO FIT")),
      spacing
        ? shortEl(0x70, 0x101, "DS", padded(spacing))
        : shortEl(0x70, 0x102, "IS", padded("2\\1")),
    ]),
    sequence(0x70, 0x60, [
      shortEl(0x70, 2, "CS", label),
      shortEl(0x70, 0x62, "IS", padded("1")),
    ]),
    shortEl(0x2050, 0x20, "CS", padded("INVERSE")),
  ]);
}

async function assertNativePresentation(url) {
  const source = presentationSource();
  const send = (state, frame = 0, extra = false, declaredLength = state.length) => {
    const header = Buffer.alloc(12);
    header.writeUInt32LE(source.length, 0);
    header.writeUInt32LE(declaredLength, 4);
    header.writeUInt32LE(frame, 8);
    const body = Buffer.concat([header, source, state, ...(extra ? [Buffer.from([0])] : [])]);
    return fetch(new URL("/presentation-state", url), { method: "POST", body });
  };
  const response = await send(presentationState());
  assert.equal(response.status, 200, response.headers.get("x-ocelli-error"));
  assert.deepEqual(["width", "height", "source-width", "source-height", "frame"].map((key) =>
    response.headers.get("x-ocelli-" + key)), ["2", "2", "4", "3", "0"]);
  const bytes = Buffer.from(await response.arrayBuffer());
  const metadataLen = bytes.readUInt32LE(bytes.length - 4);
  const boundary = bytes.length - 4 - metadataLen;
  assert.deepEqual(Array.from(bytes.subarray(0, boundary)), [255, 170, 85, 0]);
  assert.deepEqual(JSON.parse(bytes.subarray(boundary, -4).toString()), {
    spacing: [2, 1], pixelAspectRatio: [2, 1], offset: [1, 0], graphics: [["point", [1.5, 0.5]]],
  });
  const refusals = [
    ["presentation-state-reference", () => send(presentationState({ source: "2.25.90" }))],
    ["presentation-state-reference", () => send(presentationState(), 1)],
    ["presentation-state-unsupported", () => send(presentationState({ shutter: true }))],
    ["presentation-state-display-area", () => send(presentationState({ spacing: "1E-309\\1" }))],
    ["presentation-state-envelope", () => send(presentationState(), 0, true)],
    ["presentation-state-size", () => send(presentationState(), 0, false, 4 * 1024 * 1024 + 1)],
  ];
  for (const [reason, request] of refusals) {
    const response = await request();
    assert.equal(response.status, 400);
    assert.equal(response.headers.get("x-ocelli-error"), reason);
    await response.arrayBuffer();
  }
  console.log("F-258 native GSPS returned the exact crop, aspect, inverse grayscale and pixel-edge annotation, with named refusals.");
}

const READ_CAPTURE = `
import json, sys
from pydicom import dcmread
ds = dcmread(sys.argv[1])
src, = ds.SourceImageSequence
print(json.dumps({
    "syntax": str(ds.file_meta.TransferSyntaxUID),
    "sopClass": str(ds.SOPClassUID),
    "metaClass": str(ds.file_meta.MediaStorageSOPClassUID),
    "instance": str(ds.SOPInstanceUID),
    "metaInstance": str(ds.file_meta.MediaStorageSOPInstanceUID),
    "study": str(ds.StudyInstanceUID),
    "series": str(ds.SeriesInstanceUID),
    "sourceClass": str(src.ReferencedSOPClassUID),
    "sourceInstance": str(src.ReferencedSOPInstanceUID),
    "frame": int(src.ReferencedFrameNumber) if "ReferencedFrameNumber" in src else None,
    "pixelVR": ds[0x7fe00010].VR,
    "imageType": list(ds.ImageType),
    "conversion": ds.ConversionType,
    "emptyOrientation": "PatientOrientation" in ds and not ds.PatientOrientation,
    "orientationPresent": "ImageOrientationPatient" in ds,
    "physicalSpacingPresent": "PixelSpacing" in ds or "ImagerPixelSpacing" in ds,
    "pixelAspectRatio": list(map(int, ds.PixelAspectRatio)) if "PixelAspectRatio" in ds else None,
    "studyDate": str(ds.StudyDate),
    "samples": ds.SamplesPerPixel,
    "planar": ds.get("PlanarConfiguration"),
    "format": ds.PhotometricInterpretation,
    "size": [ds.Columns, ds.Rows],
    "pixels": ds.pixel_array.flatten().tolist(),
    "stored": list(ds.PixelData)
}))
`;

async function settledPixels(page, series, frame, colour) {
  await page.waitForFunction(([number, wantedFrame]) => {
    const vp = activeViewport();
    return Number(vp?.paintedImage?.info?.seriesNumber) === number &&
      vp.paintedImage.frame === wantedFrame && settledLocalCaptureImage(vp) !== null;
  }, [series, frame]);
  return page.evaluate((rgb) => {
    const canvas = activeViewport().dom.canvas;
    const context = canvas.getContext("2d");
    const rgba = context.getImageData(0, 0, canvas.width, canvas.height).data;
    const pixels = [];
    for (let offset = 0; offset < rgba.length; offset += 4) {
      pixels.push(rgba[offset]);
      if (rgb) pixels.push(rgba[offset + 1], rgba[offset + 2]);
    }
    return { size: [canvas.width, canvas.height], pixels };
  }, colour);
}

async function assertCapture(page, output, series, frame, colour, observeAction) {
  const expected = await settledPixels(page, series, frame, colour);
  assert.deepEqual(expected.size, [3, 1]);
  assert.deepEqual(expected.pixels, colour ? RGB : [0, 128, 255]);
  await observeAction?.();
  const pending = page.waitForEvent("download");
  await page.getByRole("button", { name: "Capture rendered image" }).click();
  const event = await pending;
  const name = event.suggestedFilename();
  assert.match(name, /^capture-2\.25\.[0-9]+\.dcm$/u);
  const path = join(output, name);
  await event.saveAs(path);
  const python = process.env.OCELLI_PYTHON || "python3";
  const result = JSON.parse(execFileSync(python, ["-c", READ_CAPTURE, path], { encoding: "utf8" }));
  assert.equal(result.instance, result.metaInstance);
  assert.equal(name, "capture-" + result.instance + ".dcm");
  assert.notEqual(result.instance, result.series);
  assert.notEqual(result.series, STUDY + "." + series);
  assert.deepEqual({
    ...result, instance: undefined, metaInstance: undefined, series: undefined,
  }, {
    syntax: EXPLICIT_LE, sopClass: SC, metaClass: SC, instance: undefined, metaInstance: undefined,
    study: STUDY, series: undefined, sourceClass: colour ? RGB_SC : CT,
    sourceInstance: STUDY + "." + series + ".1", frame: colour ? frame + 1 : null,
    pixelVR: "OB", imageType: ["DERIVED", "SECONDARY"], conversion: "WSD",
    emptyOrientation: true, orientationPresent: false, physicalSpacingPresent: false,
    pixelAspectRatio: null, studyDate: "20240229",
    samples: colour ? 3 : 1, planar: colour ? 0 : null,
    format: colour ? "RGB" : "MONOCHROME2", size: expected.size, pixels: expected.pixels,
    stored: [...expected.pixels, 0],
  });
}

const READ_MARK_DOCUMENTS = `
import json, sys
from pydicom import dcmread

results = []
for path in sys.argv[1:]:
    doc = dcmread(path)
    references = sorted({
        (str(item.ReferencedSOPClassUID), str(item.ReferencedSOPInstanceUID))
        for element in doc.iterall() if element.keyword == "ReferencedSOPSequence"
        for item in element.value
    })
    results.append({
        "class": str(doc.SOPClassUID),
        "study": str(doc.StudyInstanceUID),
        "metaClass": str(doc.file_meta.MediaStorageSOPClassUID),
        "references": references,
        "text": [str(element.value) for element in doc.iterall() if element.keyword == "TextValue"],
    })
print(json.dumps(results))
`;

function documentSourceIdentity(study, sopClass, sopInstance) {
  return createHash("sha256").update(JSON.stringify([study, sopClass, sopInstance])).digest("hex");
}

function savedDocumentDigest(path) {
  return createHash("sha256").update(readFileSync(path)).digest("hex");
}

async function heldDocumentSource(page) {
  const facts = await page.evaluate(() => {
    const image = settledLocalCaptureImage(activeViewport());
    return image && [image.info.studyUid, image.info.sopClassUid, image.info.sopInstanceUid, image.frame];
  });
  assert.deepEqual(facts, [STUDY, CT, STUDY + ".1.1", 0], "documents did not use the exact local fixture");
  const [study, sopClass, sopInstance, frameIndex] = facts;
  return { identity: documentSourceIdentity(study, sopClass, sopInstance), frameIndex };
}

async function assertMarksAndKeyImage(page, url, input, output, receipts) {
  const marker = "Synthetic capture review point";
  await viewerAction(page.locator("#tool-text"), "click");
  const target = await page.evaluate(() => {
    const point = imageToClient(activeViewport(), { x: 1.5, y: 0.5 });
    return { x: point.x, y: point.y };
  });
  await page.mouse.click(target.x, target.y);
  await page.locator("#note").waitFor();
  await page.keyboard.insertText(marker);
  await page.keyboard.press("Enter");
  await viewerAction(page.locator("#key-image"), "click");

  const sourceBefore = receipts && await heldDocumentSource(page);
  await receipts?.reachDocumentSave(page);
  const [report, keySelection] = await Promise.all([
    page.waitForEvent("download", (event) => event.suggestedFilename().startsWith("ocelli-marks-")),
    page.waitForEvent("download", (event) => event.suggestedFilename().startsWith("ocelli-key-images-")),
    viewerAction(page.locator("#save-marks"), "click"),
  ]);
  await page.getByText("Saved 1 mark and 1 key image in 2 files.", { exact: true }).waitFor();
  const paths = await Promise.all([report, keySelection].map(async (event) => {
    const path = join(output, event.suggestedFilename());
    await event.saveAs(path);
    return path;
  }));
  const python = process.env.OCELLI_PYTHON || "python3";
  const written = JSON.parse(execFileSync(python, ["-c", READ_MARK_DOCUMENTS, ...paths], { encoding: "utf8" }));
  assert.deepEqual(written.map((doc) => doc.class), [
    "1.2.840.10008.5.1.4.1.1.88.34",
    "1.2.840.10008.5.1.4.1.1.88.59",
  ]);
  for (const doc of written) {
    assert.equal(doc.metaClass, doc.class);
    assert.equal(doc.study, STUDY);
    assert.deepEqual(doc.references, [[CT, STUDY + ".1.1"]]);
  }
  assert.ok(written[0].text.includes(marker));
  const documents = receipts && written.map((document, index) => ({
    sopClass: document.class,
    sha256: savedDocumentDigest(paths[index]),
    source: documentSourceIdentity(document.study, ...document.references[0]),
  }));

  await page.goto(url);
  await page.locator("#folder").setInputFiles(input);
  await page.locator("#series-list button").nth(0).click();
  await settledPixels(page, 1, 0, false);
  await viewerAction(page.locator("#documents summary"), "click");
  const mark = page.locator(".cell[data-cell='0']").getByText(marker, { exact: true });
  const key = page.locator("#key-image.active");
  let before;
  if (receipts) {
    before = { marks: await mark.count(), keys: await key.count() };
    assert.deepEqual(before, { marks: 0, keys: 0 }, "the fresh folder already contains the saved marks or keys");
  }
  await receipts?.reach(page, "local-sr-kos-save-reopen");
  const chosen = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Load document", exact: true }).click();
  await (await chosen).setFiles(paths);
  await viewerTool(page.locator("#key-image"));
  await page.locator("#key-image.active").waitFor();
  await page.locator(".cell[data-cell='0']").getByText(marker, { exact: true }).waitFor();
  if (receipts) {
    const reopened = paths.map(savedDocumentDigest);
    const sourceAfter = await heldDocumentSource(page);
    const after = { marks: await mark.count(), keys: await key.count() };
    receipts.settle("local-sr-kos-save-reopen", {
      route: "local-document-reopen", sourceBefore, sourceAfter, documents, reopened, before, after,
    });
  }
}

async function primary(browser, url, input, output, receipts) {
  const page = await browser.newPage({ acceptDownloads: true });
  try {
    const captureRequests = [];
    page.on("request", (request) => {
      if (request.url().endsWith("/lib/rendered-capture.js")) captureRequests.push(request.url());
    });
    await page.goto(url);
    await page.locator("#folder").setInputFiles(input);
    await page.locator("#series-list button").nth(1).waitFor();
    await page.locator("#series-list button").nth(0).click();
    await settledPixels(page, 1, 0, false);
    await page.locator("#series-list button").nth(1).click();
    await settledPixels(page, 2, 0, true);
    for (const frame of [1, 0]) {
      await page.locator("#scrub").evaluate((input, index) => {
        input.valueAsNumber = index;
        input.dispatchEvent(new window.Event("input", { bubbles: true }));
      }, frame);
      await settledPixels(page, 2, frame, true);
    }
    await page.locator("#series-list button").nth(0).click();
    await settledPixels(page, 1, 0, false);
    assert.equal(captureRequests.length, 0, "ordinary browsing did not load the raster encoder");
    await viewerAction(page.locator("#documents summary"), "click");

    let holdCapture;
    let captureRequested;
    const held = new Promise((resolve) => { holdCapture = resolve; });
    const requested = new Promise((resolve) => { captureRequested = resolve; });
    let downloads = 0;
    page.on("download", () => { downloads += 1; });
    await page.route("**/lib/rendered-capture.js", async (route) => {
      captureRequested();
      await held;
      await route.continue();
    }, { times: 1 });
    try {
      await page.getByRole("button", { name: "Capture rendered image" }).click();
      await requested;
      await page.locator("#series-list button").nth(1).click();
      await settledPixels(page, 2, 0, true);
    } finally {
      holdCapture();
    }
    await page.waitForFunction(() => activeViewport().pendingCapture === null);
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    assert.equal(downloads, 0, "superseded local capture did not download");

    await page.locator("#series-list button").nth(0).click();
    await settledPixels(page, 1, 0, false);
    await page.evaluate(() => {
      const Original = window.OffscreenCanvas;
      window.__f258OriginalCanvas = Original;
      window.OffscreenCanvas = class extends Original {
        constructor(width, height) {
          if (width === 3 && height === 1) throw new Error("synthetic capture allocation refusal");
          super(width, height);
        }
      };
    });
    await page.getByRole("button", { name: "Capture rendered image" }).click();
    await page.getByText("The rendered image could not be copied from its canvas.", { exact: true }).waitFor();
    assert.equal(downloads, 0, "refused scratch allocation cannot download a capture");
    await page.evaluate(() => {
      window.OffscreenCanvas = window.__f258OriginalCanvas;
      delete window.__f258OriginalCanvas;
    });
    await assertCapture(page, output, 1, 0, false, () => receipts?.reach(page, "local-mono-and-rgb-exact-capture"));
    await page.locator("#series-list button").nth(1).click();
    await page.waitForFunction(() => Number(activeViewport()?.paintedImage?.info?.seriesNumber) === 2);
    await page.locator("#scrub").evaluate((input) => {
      input.valueAsNumber = 1;
      input.dispatchEvent(new window.Event("input", { bubbles: true }));
    });
    await assertCapture(page, output, 2, 1, true);
    assert.equal(captureRequests.length, 1);
    assert.equal(downloads, 2);
    receipts?.settle("local-mono-and-rgb-exact-capture", { route: "local-stack-canvas-2d" });
    await page.locator("#series-list button").nth(0).click();
    await settledPixels(page, 1, 0, false);
    await assertMarksAndKeyImage(page, url, input, output, receipts);
  } finally {
    await page.close();
  }
}

async function chooseDocument(page, bytes, observeAction) {
  await viewerTool(page.locator("#documents summary"));
  await observeAction?.();
  const fileChooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Load document", exact: true }).click();
  await (await fileChooser).setFiles({ name: "presentation.dcm", mimeType: "application/dicom", buffer: bytes });
}

function canvasRaster(locator) {
  return locator.evaluate((canvas) => {
    const context = canvas.getContext("2d");
    return {
      extent: [canvas.width, canvas.height],
      pixels: Array.from(context.getImageData(0, 0, canvas.width, canvas.height).data)
        .filter((_, index) => index % 4 === 0),
    };
  });
}

async function appliedPresentation(browser, page, url, input, output, receipts) {
  await page.goto(url);
  await page.locator("#folder").setInputFiles(input);
  const original = await settledPixels(page, 7, 0, false);
  assert.deepEqual(original.size, [4, 3]);
  assert.equal(await page.locator("#series-list button").count(), 1, "a folder presentation state does not enter the image stack");
  const overlay = page.locator(".presentation-overlay");
  const fit = overlay.locator(".presentation-fit");
  assert.equal(await overlay.count(), 0, "a folder presentation state is not applied without selection");
  await viewerAction(page.locator("#documents summary"), "click");
  const editor = page.locator("#seg-editor");
  const tool = editor.locator("#seg-edit-tool");
  await viewerAction(editor.locator("summary"), "click");
  await viewerAction(tool, "selectOption", "brush");

  await chooseDocument(page, presentationState({ source: "2.25.99" }));
  await page.getByText(/presentation-state-reference/u).waitFor();
  assert.equal(await overlay.count(), 0);
  assert.deepEqual(await canvasRaster(page.locator(".cell[data-cell='0'] canvas.view")), { extent: original.size, pixels: original.pixels });
  let releasePending;
  let observePending;
  const pending = new Promise(resolve => { observePending = resolve; });
  const pendingRelease = new Promise(resolve => { releasePending = resolve; });
  await page.route("**/presentation-state", async (route) => {
    const response = await route.fetch();
    observePending();
    await pendingRelease;
    await route.fulfill({ response });
  }, { times: 1 });
  try {
    await chooseDocument(page, presentationState(), () => receipts?.reach(page, "gsps-local-apply-capture-clear"));
    await pending;
    assert.equal(await tool.isEnabled(), true, "a pending presentation leaves the visible local frame editable");
    assert.equal(await overlay.count(), 0);
  } finally {
    releasePending();
  }
  await page.getByText("Applied the presentation state.", { exact: true }).waitFor();
  await overlay.waitFor();
  assert.equal(await tool.isEnabled(), false);
  assert.equal(await editor.locator("#seg-editor-limit").textContent(), "Clear the presentation state to edit a segmentation.");
  const editRequests = [];
  const observeEdit = request => {
    if (new URL(request.url()).pathname === "/seg-edit") editRequests.push(request);
  };
  page.on("request", observeEdit);
  try {
    await fit.locator("canvas").click();
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    assert.deepEqual(editRequests, [], "pressing the applied GSPS canvas must not edit the hidden source");
  } finally {
    page.off("request", observeEdit);
  }
  assert.deepEqual(await canvasRaster(fit.locator("canvas")), { extent: [2, 2], pixels: [255, 170, 85, 0] });
  assert.equal(await fit.locator("svg").getAttribute("viewBox"), "1 0 2 2");
  const shape = await fit.evaluate((node) => {
    const rect = node.getBoundingClientRect();
    const point = node.querySelector("circle");
    const matrix = point.getScreenCTM();
    const pixel = new window.DOMPoint(1.5, 0.5).matrixTransform(matrix);
    return {
      ratio: rect.height / rect.width,
      x: Math.round(pixel.x),
      y: Math.round(pixel.y),
      wantedX: Math.round(rect.left + rect.width / 4),
      wantedY: Math.round(rect.top + rect.height / 4),
    };
  });
  assert.equal(shape.ratio, 2);
  assert.deepEqual([shape.x, shape.y], [shape.wantedX, shape.wantedY]);
  await chooseDocument(page, presentationState());
  await page.waitForFunction(() => activeViewport().pendingPresentation === null);
  assert.equal(await overlay.count(), 1, "applying the same state keeps one accepted presentation");
  assert.equal(await fit.locator("svg circle").count(), 1);
  assert.deepEqual(await canvasRaster(fit.locator("canvas")), { extent: [2, 2], pixels: [255, 170, 85, 0] });

  await chooseDocument(page, presentationState({ shutter: true }));
  await page.getByText(/presentation-state-unsupported/u).waitFor();
  assert.deepEqual(await canvasRaster(fit.locator("canvas")), { extent: [2, 2], pixels: [255, 170, 85, 0] });
  assert.equal(await fit.locator("svg circle").count(), 1);

  await chooseDocument(page, presentationState({ spacing: "1\\6E-309" }));
  await page.getByText(/presentation-state-display-area/u).waitFor();
  assert.deepEqual(await canvasRaster(fit.locator("canvas")), { extent: [2, 2], pixels: [255, 170, 85, 0] });
  assert.equal(await fit.locator("svg circle").count(), 1);

  const pendingDownload = page.waitForEvent("download");
  await page.getByRole("button", { name: "Capture rendered image" }).click();
  const download = await pendingDownload;
  const path = join(output, download.suggestedFilename());
  await download.saveAs(path);
  const result = JSON.parse(execFileSync(process.env.OCELLI_PYTHON || "python3",
    ["-c", READ_CAPTURE, path], { encoding: "utf8" }));
  assert.deepEqual(result.size, [2, 2]);
  assert.deepEqual(result.pixels, [255, 170, 85, 0]);
  assert.equal(result.sourceInstance, GSPS_SOURCE);
  assert.equal(result.format, "MONOCHROME2");
  assert.deepEqual(result.pixelAspectRatio, [2, 1]);
  assert.equal(result.physicalSpacingPresent, false);
  assert.equal(result.orientationPresent, false);

  const reopen = await browser.newPage();
  try {
    await reopen.goto(url);
    const preview = reopen.waitForResponse((response) => new URL(response.url()).pathname === "/preview" &&
      response.ok() && response.headers()["x-ocelli-pixel-aspect-ratio"] === "2:1");
    await reopen.locator("#folder").setInputFiles(output);
    const rendered = Array.from(await (await preview).body());
    await reopen.waitForFunction((instance) => {
      const vp = activeViewport();
      return vp && settledLocalCaptureImage(vp)?.info.sopInstanceUid === instance;
    }, result.instance);
    const shown = await reopen.evaluate(() => {
      const vp = activeViewport();
      const canvas = vp.dom.canvas;
      const pixels = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data;
      const rect = canvas.getBoundingClientRect();
      return {
        extent: [canvas.width, canvas.height],
        pixels: [pixels[0], pixels[4], pixels[8], pixels[12]],
        aspect: [vp.aspectY, vp.aspectX],
        shape: rect.height / rect.width,
        calibration: [vp.shownFacts.calibrationRow, vp.shownFacts.calibrationColumn],
      };
    });
    assert.deepEqual(shown.extent, [2, 2]);
    // The reopened stack applies its ordinary VOI. Pydicom above checks stored bytes.
    assert.deepEqual(shown.pixels, rendered);
    assert.deepEqual(shown.aspect, [2, 1]);
    assert.equal(shown.shape, shape.ratio);
    assert.deepEqual(shown.calibration, [null, null]);
  } finally {
    await reopen.close();
  }

  await chooseDocument(page, presentationState({ spacing: "1.00000000000001\\1" }));
  await page.waitForFunction(() => activeViewport().presentationState?.pixelAspectRatio === null);
  let unrepresentableDownloads = 0;
  const countUnrepresentable = () => { unrepresentableDownloads += 1; };
  page.on("download", countUnrepresentable);
  try {
    await page.getByRole("button", { name: "Capture rendered image" }).click();
    await page.getByText("The presentation pixel aspect cannot be represented in a Secondary Capture.",
      { exact: true }).waitFor();
    assert.deepEqual(await canvasRaster(fit.locator("canvas")), { extent: [2, 2], pixels: [255, 170, 85, 0] });
    assert.equal(unrepresentableDownloads, 0);
  } finally {
    page.off("download", countUnrepresentable);
  }

  let release;
  let ready;
  const held = new Promise((resolve) => { release = resolve; });
  const first = new Promise((resolve) => { ready = resolve; });
  await page.route("**/presentation-state", async (route) => {
    const response = await route.fetch();
    ready();
    await held;
    await route.fulfill({ response }).catch(() => {});
  }, { times: 1 });
  try {
    await chooseDocument(page, presentationState());
    await first;
    await page.getByRole("button", { name: "Clear presentation state" }).click();
  } finally {
    release();
  }
  await page.waitForFunction(() => activeViewport().pendingPresentation === null);
  await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  assert.equal(await overlay.count(), 0, "a late replaced presentation state cannot restore itself");
  assert.equal(await tool.isEnabled(), true, "clearing restores the actual local editor");
  assert.equal(await editor.locator("#seg-editor-limit").textContent(), "");
  assert.deepEqual(await canvasRaster(page.locator(".cell[data-cell='0'] canvas.view")), { extent: original.size, pixels: original.pixels });
  await chooseDocument(page, presentationState());
  await page.getByText("Applied the presentation state.", { exact: true }).waitFor();
  assert.deepEqual(await canvasRaster(fit.locator("canvas")), { extent: [2, 2], pixels: [255, 170, 85, 0] });
  receipts?.settle("gsps-local-apply-capture-clear", { route: "local-gsps-canvas-2d" });
}

const READ_EXPORTED_GSPS = `
import json
import pydicom
import sys

ds = pydicom.dcmread(sys.argv[1])
series, = ds.ReferencedSeriesSequence
image, = series.ReferencedImageSequence
area, = ds.DisplayedAreaSelectionSequence
voi, = ds.SoftcopyVOILUTSequence
assert ds.file_meta.MediaStorageSOPInstanceUID == ds.SOPInstanceUID
assert ds.file_meta.MediaStorageSOPClassUID == ds.SOPClassUID
assert ds.file_meta.TransferSyntaxUID == "1.2.840.10008.1.2.1"
assert ds.SeriesInstanceUID != series.SeriesInstanceUID
assert ds.SOPInstanceUID != image.ReferencedSOPInstanceUID
assert ds.Modality == "PR" and ds.PresentationCreationDate and ds.PresentationCreationTime
assert "PixelData" not in ds and "ReferencedFrameNumber" not in image
assert area["DisplayedAreaTopLeftHandCorner"].VR == "SL"
assert area["PresentationPixelAspectRatio"].VR == "IS"
print(json.dumps({
    "sop": ds.SOPClassUID, "study": ds.StudyInstanceUID,
    "source": [series.SeriesInstanceUID, image.ReferencedSOPClassUID, image.ReferencedSOPInstanceUID],
    "corners": [list(area.DisplayedAreaTopLeftHandCorner), list(area.DisplayedAreaBottomRightHandCorner)],
    "mode": area.PresentationSizeMode,
    "aspect": [int(n) for n in area.PresentationPixelAspectRatio],
    "window": [float(voi.WindowCenter), float(voi.WindowWidth), voi.VOILUTFunction],
    "rescale": [float(ds.RescaleSlope), float(ds.RescaleIntercept)], "polarity": ds.PresentationLUTShape,
}))
`;

async function exportedPresentation(browser, url, input, output, receipts) {
  const page = await browser.newPage({ acceptDownloads: true });
  try {
    await page.goto(url);
    writeFileSync(join(input, "source.dcm"), presentationSource(true));
    writeFileSync(join(input, "replacement.dcm"), sourceImage(9, false));
    await page.locator("#folder").setInputFiles(input);
    await settledPixels(page, 7, 0, false);
    await viewerAction(page.locator("#invert"), "click");
    const expected = await settledPixels(page, 7, 0, false);
    await viewerAction(page.locator("#documents summary"), "click");
    const exportButton = page.getByRole("button", { name: "Export GSPS", exact: true });
    const observed = [];
    page.on("download", download => observed.push(download));

    await viewerAction(page.locator("#rotate"), "click");
    await viewerTool(page.locator("#documents summary"));
    await exportButton.click();
    await page.getByText(/Export GSPS requires a fitted/u).waitFor();
    assert.equal(observed.length, 0);
    for (let i = 0; i < 3; i++) await viewerAction(page.locator("#rotate"), "click");
    await settledPixels(page, 7, 0, false);
    await viewerTool(page.locator("#documents summary"));

    const routePattern = "**/presentation-state/export";
    let received, release;
    const requestArrived = new Promise(resolve => { received = resolve; });
    const continueRequest = new Promise(resolve => { release = resolve; });
    await page.route(routePattern, async route => {
      const response = await route.fetch();
      received(response.ok());
      await continueRequest;
      await route.fulfill({ response });
    });
    await exportButton.click();
    assert.equal(await requestArrived, true);
    const series = page.locator("#series-list button");
    await series.nth(1).click();
    await settledPixels(page, 9, 0, false);
    release();
    await page.waitForFunction(() => !activeViewport().pendingGspsExport);
    assert.equal(observed.length, 0, "a late reply cannot publish for a replacement source");
    await page.unroute(routePattern);
    await series.nth(0).click();
    await settledPixels(page, 7, 0, false);
    const halfBin = page.locator("#window-list button").filter({ hasText: /WL 103\.5/u });
    await viewerAction(halfBin, "click");
    await settledPixels(page, 7, 0, false);
    await viewerTool(page.locator("#documents summary"));
    await exportButton.click();
    await page.getByText(/Turn off Invert before exporting this GSPS/u).waitFor();
    assert.equal(observed.length, 0, "a half-bin mismatch requires an explicit refusal");
    const window = page.locator("#window-list button").filter({ hasText: /WL 104/u });
    await viewerAction(window, "click");
    await page.waitForFunction(() => activeViewport().shownWindow?.center === "104");
    const expectedExport = await settledPixels(page, 7, 0, false);
    assert.notDeepEqual(expectedExport.pixels, expected.pixels);
    await viewerTool(page.locator("#documents summary"));

    await receipts?.reach(page, "gsps-local-export-reapply");
    const downloaded = page.waitForEvent("download");
    await exportButton.click();
    const file = await downloaded;
    assert.equal(file.suggestedFilename(), "presentation-state.dcm");
    const path = join(output, file.suggestedFilename());
    await file.saveAs(path);
    const result = JSON.parse(execFileSync(process.env.OCELLI_PYTHON || "python3",
      ["-c", READ_EXPORTED_GSPS, path], { encoding: "utf8" }));
    assert.deepEqual(result, {
      sop: GSPS, study: STUDY, source: [GSPS_SERIES, CT, GSPS_SOURCE],
      corners: [[1, 1], [4, 3]], mode: "SCALE TO FIT", aspect: [1, 1],
      window: [104, 16, "LINEAR"], rescale: [3, 100], polarity: "IDENTITY",
    });
    await chooseDocument(page, readFileSync(path));
    const canvas = page.locator(".presentation-fit canvas");
    await canvas.waitFor();
    assert.deepEqual(await canvasRaster(canvas), { extent: expectedExport.size, pixels: expectedExport.pixels });
    receipts?.settle("gsps-local-export-reapply", {
      route: "local-gsps-export-reapply", sopClass: result.sop,
      corners: result.corners, window: result.window, polarity: result.polarity,
      matchingRaster: true, refusedGeometry: true, ignoredStaleReply: true, refusedInexactInvert: true,
    });
    console.log("F-139 exported the settled GSPS, confirmed its independent readback and reapplied identical grayscale pixels.");
  } finally {
    await page.close();
  }
}

function freePort() {
  return new Promise((resolve, reject) => {
    const server = createServer();
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close((error) => error ? reject(error) : resolve(port));
    });
  });
}

async function openRemoteCaptureSeries(page) {
  await page.locator("#source-dicomweb").click();
  await page.locator("#remote-list button", { hasText: STUDY }).click();
  await page.locator("#remote-list button", { hasText: GSPS_SERIES }).click();
}

async function displayRemoteCaptureSource(page) {
  await openRemoteCaptureSeries(page);
  await page.locator("#remote-list button", { hasText: GSPS_SOURCE }).click();
  await showStagedRemoteCaptureSource(page);
}

async function showStagedRemoteCaptureSource(page) {
  await page.locator("#remote-display").click();
  await page.waitForFunction(() => {
    const owner = remoteOwnerAt(activeViewport());
    return owner && remoteCaptureSettled(owner.vp, owner, remotePairs.get(owner.spawn), owner.captureStamp);
  });
}

async function remoteCapturePixels(page) {
  return page.evaluate(() => {
    const owner = remoteOwnerAt(activeViewport()), pair = remotePairs.get(owner.spawn), stamp = owner.captureStamp;
    const probe = document.createElement("canvas");
    probe.width = stamp.width;
    probe.height = stamp.height;
    const context = probe.getContext("2d", { alpha: false, willReadFrequently: true });
    context.drawImage(pair.canvas, 0, 0);
    const bytes = context.getImageData(0, 0, probe.width, probe.height).data;
    return { extent: [probe.width, probe.height], revision: stamp.revision,
      pixels: Array.from(bytes).filter((_, index) => index % 4 === 0) };
  });
}

async function remotePresentationLifecycle(browser, url, input) {
  const page = await browser.newPage({ viewport: { width: 860, height: 640 } });
  try {
    await page.goto(url);
    await page.locator("#folder").setInputFiles(input);
    const base = await settledPixels(page, 7, 0, false);
    assert.deepEqual(base.size, [4, 3]);
    await viewerAction(page.locator("#documents summary"), "click");
    await chooseDocument(page, presentationState());
    const overlay = page.locator(".presentation-overlay");
    const canvas = overlay.locator("canvas");
    await overlay.waitFor();
    const cropped = { extent: [2, 2], pixels: [255, 170, 85, 0] };
    assert.deepEqual(await canvasRaster(canvas), cropped);
    assert.equal(await overlay.locator("svg circle").count(), 1);

    // Fail one real Display startup, after a normal instance fetch. A
    // source that never presents must preserve the accepted local GSPS.
    await openRemoteCaptureSeries(page);
    const remoteInstance = page.locator("#remote-list button", { hasText: GSPS_SOURCE });
    await remoteInstance.click();
    await page.route("**/decode-worker.js", (route) => route.abort(), { times: 1 });
    await page.locator("#remote-display").click();
    await page.getByText("The remote workers failed. Fetch the instance and display it again.", { exact: true }).waitFor();
    assert.equal(await page.evaluate(() => activeViewport().remoteDisplayed), false);
    assert.deepEqual(await canvasRaster(canvas), cropped);
    assert.equal(await overlay.locator("svg circle").count(), 1);
    assert.deepEqual(await settledPixels(page, 7, 0, false), base);

    // Keep a genuine successful presentation-state reply pending while
    // the same SOP becomes visible through the remote source owner.
    let release;
    let observe;
    let finish;
    const held = new Promise((resolve) => { release = resolve; });
    const ready = new Promise((resolve) => { observe = resolve; });
    const finished = new Promise((resolve) => { finish = resolve; });
    await page.route("**/presentation-state", async (route) => {
      try {
        const response = await route.fetch().catch(() => null);
        observe(response?.status());
        await held;
        if (response) await route.fulfill({ response }).catch(() => {});
      } finally {
        finish();
      }
    }, { times: 1 });
    try {
      await chooseDocument(page, presentationState());
      assert.equal(await ready, 200);
      await remoteInstance.click();
      const request = await page.evaluateHandle(() => activeViewport().pendingPresentation.abort.signal);
      try {
        assert.equal(await request.evaluate((signal) => signal.aborted), false);
        await showStagedRemoteCaptureSource(page);
        assert.ok(new Set((await remoteCapturePixels(page)).pixels).size > 1);
        assert.equal(await overlay.count(), 0);
        assert.equal(await request.evaluate((signal) => signal.aborted), true);
        assert.equal(await page.evaluate(() => activeViewport().pendingPresentation === null), true);
        await page.locator("#remote-local").click();
        await page.waitForFunction(() => !activeViewport()?.remoteDisplayed);
        assert.deepEqual(await settledPixels(page, 7, 0, false), base);
      } finally {
        await request.dispose();
      }
    } finally {
      release();
    }
    await finished;
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    assert.equal(await overlay.count(), 0, "the delayed local reply cannot restore an overlay after Show local");
    assert.deepEqual(await settledPixels(page, 7, 0, false), base);
    await chooseDocument(page, presentationState());
    await overlay.waitFor();
    assert.deepEqual(await canvasRaster(canvas), cropped);
    console.log("F-258 remote activation retired the local GSPS and pending reply. Show local restored exact base pixels.");
  } finally {
    await page.close();
  }
}

async function remoteCaptureBrowser(binary, input, output, receipts) {
  const port = await freePort();
  const origin = "http://127.0.0.1:" + port;
  const upstream = await startSyntheticDicomweb({
    origin, study: STUDY, series: GSPS_SERIES, instances: [{ uid: GSPS_SOURCE, part10: presentationSource() }],
  });
  try {
    const viewer = await startViewer(binary, {
      OCELLI_PORT: String(port),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url,
      OCELLI_VIEWER_WADO_URI_URL: upstream.url + "/wado",
    });
    try {
      await bindReceiptServer(receipts, viewer.url);
      const { chromium } = await loadPlaywright();
      const equipped = process.env.OCELLI_F262_EQUIPPED === "1";
      const browser = await chromium.launch(equipped ? { channel: "chrome", headless: false } : {});
      try {
        if (equipped) assert.equal(browser.version(), process.env.OCELLI_F262_CHROME_VERSION);
        const page = await browser.newPage({ viewport: { width: 860, height: 640 }, acceptDownloads: true });
        await page.addInitScript(() => {
          window.__f258CaptureReplies = [];
          const Worker = window.Worker;
          window.Worker = class extends Worker {
            constructor(url, options) {
              super(url, options);
              if (!String(url).endsWith("/render-worker.js")) return;
              this.addEventListener("message", ({ data }) => {
                if (data?.kind === "capture") window.__f258CaptureReplies.push({
                  ok: data.ok, keys: Object.keys(data).sort(), type: data.blob?.type, revision: data.revision,
                });
              });
            }
          };
        });
        await page.goto(viewer.url);
        await page.locator("#source-synthetic").click();
        await page.waitForFunction(() => activeViewport()?.paintedImage);

        await displayRemoteCaptureSource(page);
        const first = await remoteCapturePixels(page);
        assert.ok(new Set(first.pixels).size > 1, "the remote screen shows nonconstant pixels");
        await viewerAction(page.locator("#documents summary"), "click");

        let unlock;
        let requested;
        const held = new Promise((resolve) => { unlock = resolve; });
        const received = new Promise((resolve) => { requested = resolve; });
        let downloads = 0;
        page.on("download", () => { downloads += 1; });
        await page.route("**/lib/rendered-capture.js", async (route) => {
          requested();
          await held;
          await route.continue();
        }, { times: 1 });
        try {
          await page.getByRole("button", { name: "Capture rendered image" }).click();
          await received;
          const box = await page.locator(".cell.active .remote-wrap canvas").boundingBox();
          assert.ok(box);
          const x = box.x + box.width / 2;
          const y = box.y + box.height / 2;
          await viewerAction(page.locator("#tool-wl"), "click");
          await page.mouse.move(x, y);
          await page.mouse.down();
          await page.mouse.move(x + 16, y - 7);
          await page.mouse.up();
          await page.waitForFunction((previous) => {
            const owner = remoteOwnerAt(activeViewport());
            return owner?.captureStamp?.revision > previous &&
              remoteCaptureSettled(owner.vp, owner, remotePairs.get(owner.spawn), owner.captureStamp);
          }, first.revision);
        } finally {
          unlock();
        }
        await page.waitForFunction(() => activeViewport().pendingCapture === null);
        await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        assert.equal(downloads, 0, "an old worker capture cannot download after windowing publishes new pixels");
        const shown = await remoteCapturePixels(page);
        assert.notDeepEqual(shown.pixels, first.pixels);
        assert.deepEqual(shown.extent, first.extent);

        await receipts?.reach(page, "remote-stack-exact-capture");
        const chosen = page.waitForEvent("download");
        await page.getByRole("button", { name: "Capture rendered image" }).click();
        const file = await chosen;
        const path = join(output, file.suggestedFilename());
        await file.saveAs(path);
        const result = JSON.parse(execFileSync(process.env.OCELLI_PYTHON || "python3",
          ["-c", READ_CAPTURE, path], { encoding: "utf8", maxBuffer: 8 * 1024 * 1024 }));
        assert.deepEqual(result.size, shown.extent);
        assert.deepEqual(result.pixels, shown.pixels);
        assert.equal(result.sourceClass, CT);
        assert.equal(result.sourceInstance, GSPS_SOURCE);
        assert.equal(result.study, STUDY);
        assert.equal(result.frame, null);
        const replies = await page.evaluate(() => window.__f258CaptureReplies);
        assert.deepEqual(replies, [{
          ok: true, keys: ["blob", "frame", "generation", "id", "intent", "kind", "name", "ok", "revision"],
          type: "application/dicom", revision: shown.revision,
        }]);
        assert.equal(downloads, 1);

        let provider;
        if (receipts) {
          const workers = page.workers().filter(worker => new URL(worker.url()).pathname === "/render-worker.js");
          for (const worker of workers) {
            assert.deepEqual(await worker.evaluate(() => globalThis.__ocelliWorkerCounters()), {
              adapterRequests: 0, webglContextAttempts: 0,
            });
          }
          assert.equal(workers.length, 1);
          provider = { renderers: workers.length, adapterAttempts: 0, webglAttempts: 0, revision: shown.revision };
        }
        await page.locator("#remote-local").click();
        await page.waitForFunction(() => !activeViewport()?.remoteDisplayed);
        await page.close();
        await remotePresentationLifecycle(browser, viewer.url, input);
        if (receipts) receipts.settle("remote-stack-exact-capture", provider);
      } finally {
        await browser.close();
      }
      await receipts?.verify();
    } finally {
      await stopViewer(viewer.child);
    }
  } finally {
    await upstream.close();
  }
  console.log("F-258 captured physically presented remote pixels. Only the encoded DICOM Blob crossed the render worker boundary.");
}

const READ_VOLUME_CAPTURE = `
import json, sys
from pydicom import dcmread
ds = dcmread(sys.argv[1])
print(json.dumps({
    "extent": [ds.Columns, ds.Rows],
    "pixels": ds.pixel_array.flatten().tolist(),
    "study": str(ds.StudyInstanceUID),
    "sopClass": str(ds.SOPClassUID),
    "sources": [[str(i.ReferencedSOPClassUID), str(i.ReferencedSOPInstanceUID)]
        for i in ds.SourceImageSequence]
}))
`;

async function shownVolumeRaster(page) {
  return page.evaluate(() => {
    const canvas = activeViewport().mprCanvas;
    const probe = document.createElement("canvas");
    probe.width = canvas.width;
    probe.height = canvas.height;
    const ctx = probe.getContext("2d", { alpha: false, willReadFrequently: true });
    ctx.drawImage(canvas, 0, 0);
    const rgba = ctx.getImageData(0, 0, probe.width, probe.height).data;
    const rgb = [], mono = [];
    let colour = false;
    for (let offset = 0; offset < rgba.length; offset += 4) {
      const [r, g, b] = [rgba[offset], rgba[offset + 1], rgba[offset + 2]];
      colour ||= r !== g || r !== b;
      rgb.push(r, g, b);
      mono.push(r);
    }
    return { extent: [probe.width, probe.height], pixels: colour ? rgb : mono };
  });
}

export async function expectVolumeCapture(page, output, expectedInstances, {
  study = "2.25.25500", series = "2.25.25501", nonconstant = true, observeAction, observeDownload,
} = {}) {
  await page.waitForFunction(() => settledVolumeCapture(activeViewport()));
  const shown = await shownVolumeRaster(page);
  if (nonconstant) assert.ok(new Set(shown.pixels).size > 1, "the volume raster is nonconstant");
  const target = page.getByRole("button", { name: "Capture rendered image" });
  if (!(await target.isVisible())) await viewerAction(page.locator("#documents summary"), "click");
  await observeAction?.();
  const requested = page.waitForEvent("download");
  await target.click();
  const file = await requested.catch(async (error) => {
    const state = await page.evaluate(() => ({
      status: document.getElementById("status")?.textContent,
      trace: window.volumeTrace.slice(-12),
      captures: window.__f258VolumeCaptures?.slice(-2),
    }));
    throw new Error("volume capture produced no download: " + JSON.stringify(state), { cause: error });
  });
  const path = join(output, file.suggestedFilename());
  await file.saveAs(path);
  const result = JSON.parse(execFileSync(process.env.OCELLI_PYTHON || "python3",
    ["-c", READ_VOLUME_CAPTURE, path], { encoding: "utf8", maxBuffer: 12 * 1024 * 1024 }));
  assert.deepEqual(result.extent, shown.extent);
  assert.deepEqual(result.pixels, shown.pixels);
  assert.equal(result.study, study);
  assert.deepEqual(result.sources, expectedInstances.map((instance) => [CT, series + "." + instance]));
  if (observeDownload) {
    const bytes = readFileSync(path);
    const hash = data => createHash("sha256").update(data).digest("hex");
    await observeDownload({ format: bytes.toString("ascii", 128, 132), fileSha256: hash(bytes),
      study: result.study, sources: result.sources, sopClass: result.sopClass, extent: result.extent,
      visiblePixels: hash(Buffer.from(shown.pixels)), encodedPixels: hash(Buffer.from(result.pixels)),
      sampleCount: result.pixels.length });
  }
  return shown;
}

const VOLUME_INSTANCES = [1, 2, 3, 4, 5, 6, 7, 8];

async function remoteVolumeOwner(page) {
  return page.evaluate(() => {
    const view = activeViewport(), remote = view?.mprRemote;
    const caps = view?.mprCanvas;
    if (!remote?.shown || !remote.cohort?.ready || !settledVolumeCapture(view) ||
        !caps?.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return null;
    const { studyUid, seriesUid, instanceUid } = remote.source.identity;
    return { viewport: view.cell, generation: view.mprGeneration, series: remote.cohort.series,
      residency: view.mprResidency, revision: view.mprCaptureSent, gpu: view.mprGpu,
      mode: view.mprShownSnap.mode, remote: [studyUid, seriesUid, instanceUid] };
  });
}

async function captureRemoteVolumeFrame(page, output, source, receipts) {
  if (!receipts) return expectVolumeCapture(page, output, VOLUME_INSTANCES);
  let owner, binding;
  const pixels = await expectVolumeCapture(page, output, VOLUME_INSTANCES, {
    async observeAction() {
      owner = await remoteVolumeOwner(page);
      assert(owner, "the shown capture does not own a settled DICOMweb volume");
      const workers = page.workers().filter(worker => new URL(worker.url()).pathname === "/volume-worker.js");
      assert.equal(workers.length, 1);
      const { viewport, generation, series, residency } = owner;
      binding = await workers[0].evaluate(address => globalThis.__f262RayProvider?.(address) ?? null,
        { viewport, generation, series, residency });
      if (source.length === 0) await receipts.reach(page, "dicomweb-volume-axial-ray-dicom");
    },
    async observeDownload(download) {
      assert.deepEqual(await remoteVolumeOwner(page), owner, "the presented source changed during capture");
      const replies = await page.evaluate(() => window.__f262RemoteVolumeCaptures);
      assert.equal(replies.length, source.length + 1);
      source.push({ owner, binding, reply: replies.at(-1), download });
    },
  });
  return pixels;
}

async function remoteVolumeCaptureBrowser(binary, input, output, receipts) {
  const tier = process.env.OCELLI_F258_TIER || "A";
  assert.ok(tier === "A" || tier === "B", "remote ray capture requires an equipped GPU tier");
  const port = await freePort();
  const origin = "http://127.0.0.1:" + port;
  const study = "2.25.25500", series = "2.25.25501";
  const upstream = await startSyntheticDicomweb({
    origin, study, series, instances: VOLUME_INSTANCES.map((instance) => ({
      uid: series + "." + instance, part10: readFileSync(join(input, "1-" + (instance - 1) + ".dcm")),
    })),
  });
  try {
    const viewer = await startViewer(binary, {
      OCELLI_PORT: String(port),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url,
      OCELLI_VIEWER_WADO_URI_URL: upstream.url + "/wado",
    });
    try {
      await bindReceiptServer(receipts, viewer.url);
      const { chromium } = await loadPlaywright();
      const webgl = [
        "--use-gl=angle", process.platform === "darwin" ? "--use-angle=metal" : "--use-angle=vulkan",
        "--ignore-gpu-blocklist",
      ];
      const browser = await chromium.launch({ args: tier === "B" ? webgl : GPU_ARGS });
      try {
        const { page, adapter } = await setup(browser, viewer.url, input, tier === "B", false,
          receipts ? { verifyWorker: source => receipts.verifyVolumeWorker(source) } : null);
        const captures = [];
        if (receipts) await page.evaluate(() => {
          window.__f262RemoteVolumeCaptures = [];
          const NativeWorker = window.Worker;
          window.Worker = class extends NativeWorker {
            constructor(url, options) {
              super(url, options);
              if (new URL(url, document.baseURI).pathname !== "/volume-worker.js") return;
              this.addEventListener("message", ({ data }) => {
                if (data?.kind !== "capture") return;
                const { id, ok, viewport, generation, residencyId, revision, publication, width, height } = data;
                window.__f262RemoteVolumeCaptures.push({
                  id, ok, viewport, generation, residency: residencyId, revision, publication,
                  extent: [width, height], type: data.blob?.type, keys: Object.keys(data).sort(),
                });
              });
            }
          };
        });
        await page.locator("#source-dicomweb").click();
        for (const identity of [study, series, series + ".1"]) {
          await page.locator("#remote-list button", { hasText: identity }).click();
        }
        await page.locator("#remote-display").click();
        await page.waitForFunction(() => activeViewport()?.remoteDisplayed);
        await mode(page, "axial");
        await page.waitForFunction(() => settledVolumeCapture(activeViewport()) &&
          activeViewport().mprRemote?.shown && activeViewport().mprShownSnap.mode === "axial");
        assert.equal(observedTier(adapter), tier, JSON.stringify(adapter));
        await captureRemoteVolumeFrame(page, output, captures, receipts);
        await mode(page, "ray");
        await page.waitForFunction(() => settledVolumeCapture(activeViewport()) &&
          activeViewport().mprShownSnap.mode === "ray");
        const fit = await captureRemoteVolumeFrame(page, output, captures, receipts);
        await drag(page, 57, 25);
        await page.waitForFunction(() => settledVolumeCapture(activeViewport()) &&
          activeViewport().mprRayFacts?.azimuthDeg !== 0);
        const orbit = await captureRemoteVolumeFrame(page, output, captures, receipts);
        assert.notDeepEqual(orbit.pixels, fit.pixels);
        if (receipts) receipts.settle("dicomweb-volume-axial-ray-dicom", { captures, devices: adapter, tier: observedTier(adapter) });
        console.log("F-258 DICOMweb MPR and changed ray camera matched the actual Tier " + tier + " canvas and held sources.");
      } finally {
        await browser.close();
      }
      await receipts?.verify();
    } finally {
      await stopViewer(viewer.child);
    }
  } finally {
    await upstream.close();
  }
}

async function refuseLateVolumeResize(page, output) {
  let downloads = 0;
  const countDownload = () => { downloads += 1; };
  page.on("download", countDownload);
  try {
    const target = await page.evaluate(() => {
      const vp = activeViewport();
      return { width: vp.mprSentWidth + 31, height: vp.mprSentHeight + 39, dpr: vp.mprSentDpr };
    });
    const resize = () => page.evaluate((extent) => new Promise((resolve, reject) => {
      const vp = activeViewport();
      const timeout = setTimeout(() => reject(new Error("the valid resize did not answer")), 10_000);
      volumeSend({ kind: "resize", id: volumeNextId++, viewport: vp.cell, generation: vp.mprGeneration,
        ...extent }, null, (reply) => { clearTimeout(timeout); resolve(reply); });
    }), target);
    await page.evaluate(() => new Promise((resolve, reject) => {
      const channel = new window.BroadcastChannel("ocelli-f255-resize-control");
      const timeout = setTimeout(() => {
        channel.close();
        reject(new Error("the volume worker did not arm the resize copy"));
      }, 10_000);
      channel.onmessage = ({ data }) => {
        if (data !== "armed") return;
        clearTimeout(timeout);
        channel.close();
        resolve();
      };
      channel.postMessage({ kind: "refuse resize", count: 1 });
    }));
    const refused = await resize();
    assert.equal(refused.ok, false);
    assert.equal(refused.name, "graph-refused");
    await page.waitForFunction(() => settledVolumeCapture(activeViewport()));
    const capture = page.getByRole("button", { name: "Capture rendered image" });
    await capture.click();
    await page.getByText("The view changed before capture. Select a settled image to capture.", { exact: true }).waitFor();
    assert.equal(downloads, 0, "the failed resize cannot export a changed blank canvas");

    const retry = await resize();
    assert.equal(retry.ok, true);
    await expectVolumeCapture(page, output, VOLUME_INSTANCES);
    assert.equal(downloads, 1, "a valid resize requalifies the bitmap");
  } finally {
    page.off("download", countDownload);
  }
}

async function volumeCaptureBrowser(binary, input, output, receipts) {
  const { chromium } = await loadPlaywright();
  const tier = process.env.OCELLI_F258_TIER || "A";
  const webgl = [
    "--use-gl=angle", process.platform === "darwin" ? "--use-angle=metal" : "--use-angle=vulkan",
    "--ignore-gpu-blocklist",
  ];
  const server = await startViewer(binary);
  try {
    await bindReceiptServer(receipts, server.url);
    const browser = await chromium.launch({ args: tier === "C" ? TIER_C_ARGS : tier === "B" ? webgl : GPU_ARGS });
    try {
      const { page, adapter } = await setup(browser, server.url, input, tier === "B", tier === "B");
      await page.evaluate(() => {
        window.__f258VolumeCaptures = [];
        const Worker = window.Worker;
        window.Worker = class extends Worker {
          constructor(url, options) {
            super(url, options);
            if (!String(url).endsWith("/volume-worker.js")) return;
            this.addEventListener("message", (event) => {
              const { data } = event;
              if (data?.kind !== "capture") return;
              window.__f258VolumeCaptures.push({
                ok: data.ok, keys: Object.keys(data).sort(), type: data.blob?.type, publication: data.publication,
              });
              if (window.__f258HoldVolumeCapture && data.ok) {
                window.__f258HoldVolumeCapture = false;
                const receive = this.onmessage;
                window.__f258HeldVolumeCapture = () => receive({ data, target: this });
                event.stopImmediatePropagation();
              }
            });
          }
        };
      });
      const all = VOLUME_INSTANCES;
      await mode(page, "acquired");
      await page.waitForFunction(() => settledVolumeCapture(activeViewport()));
      assert.equal(observedTier(adapter), tier, JSON.stringify(adapter));
      const index = await page.evaluate(() => activeViewport().mprShownSnap.index);
      await expectVolumeCapture(page, output, [index + 1]);

      await mode(page, "axial");
      await page.waitForFunction(() => settledVolumeCapture(activeViewport()) && activeViewport().mprShownSnap.mode === "axial");
      const first = await expectVolumeCapture(page, output, all, {
        observeAction: () => receipts?.reach(page, "local-volume-exact-capture"),
      });
      const provider = receipts && await page.evaluate(() => {
        const vp = activeViewport();
        return { admittedGpu: vp.mprGpu, mode: vp.mprShownSnap.mode, source: vp.mprRemote ? "dicomweb" : "local" };
      });
      const canvas = page.locator(".cell.active .mpr-plane");
      const axialIndex = await page.evaluate(() => activeViewport().mprShownSnap.index);
      await canvas.hover();
      await page.mouse.wheel(0, 160);
      await page.waitForFunction((previous) => settledVolumeCapture(activeViewport()) &&
        activeViewport().mprShownSnap.index !== previous, axialIndex);
      const moved = await expectVolumeCapture(page, output, all);
      assert.notDeepEqual(moved.pixels, first.pixels);
      if (tier === "B") await refuseLateVolumeResize(page, output);

      if (tier !== "C") {
        const thickness = page.locator(".cell.active .mpr-thickness");
        await thickness.fill("4");
        await thickness.press("Tab");
        await page.waitForFunction(() => settledVolumeCapture(activeViewport()) && activeViewport().mprShownSnap.slab === true);
        await expectVolumeCapture(page, output, all);
      }

      await mode(page, "ray");
      if (tier === "C") {
        await page.getByText(/tier-c-unavailable/u).waitFor();
      } else {
        await page.waitForFunction(() => {
          const vp = activeViewport(), ray = vp.mprRayFacts;
          return settledVolumeCapture(vp) && ray && ray.residentBricks === ray.totalBricks;
        });
        const fitted = await expectVolumeCapture(page, output, all);
        await drag(page, 57, 25);
        await page.waitForFunction(() => settledVolumeCapture(activeViewport()) &&
          activeViewport().mprRayFacts?.azimuthDeg !== 0);
        const orbited = await expectVolumeCapture(page, output, all);
        assert.notDeepEqual(orbited.pixels, fitted.pixels);
      }

      await page.evaluate(() => {
        const key = activeViewport().seriesKey;
        setLayout(2, 1);
        loadSeries(viewports[1], key);
        const create = URL.createObjectURL.bind(URL);
        const revoke = URL.revokeObjectURL.bind(URL);
        window.__f258ObjectUrls = { created: [], revoked: [] };
        URL.createObjectURL = (blob) => {
          const url = create(blob);
          if (blob.type === "application/dicom") window.__f258ObjectUrls.created.push(url);
          return url;
        };
        URL.revokeObjectURL = (url) => {
          window.__f258ObjectUrls.revoked.push(url);
          revoke(url);
        };
      });
      await page.waitForFunction(() => settledVolumeCapture(activeViewport()) &&
        settledLocalCaptureImage(viewports[1]));
      const peerPixels = () => page.evaluate(() => {
        const vp = viewports[1];
        const canvas = vp.dom.canvas;
        const context = canvas.getContext("2d");
        return {
          source: vp.paintedImage.info.sopInstanceUid,
          frame: vp.paintedImage.frame,
          pixels: Array.from(context.getImageData(0, 0, canvas.width, canvas.height).data),
        };
      });
      const peer = await peerPixels();
      assert.ok(peer.pixels.some((sample, offset) => offset % 4 === 0 && sample !== peer.pixels[0]),
        "the second viewport shows a nonconstant source raster");
      let afterRelease = 0;
      page.on("download", () => { afterRelease += 1; });
      await page.evaluate(() => { window.__f258HoldVolumeCapture = true; });
      await page.getByRole("button", { name: "Capture rendered image" }).click();
      await page.waitForFunction(() => typeof window.__f258HeldVolumeCapture === "function");
      await mode(page, "stack");
      await page.waitForFunction(() => activeViewport().pendingCapture === null);
      await page.evaluate(() => {
        window.__f258HeldVolumeCapture();
        window.__f258HeldVolumeCapture = null;
        return new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      });
      assert.equal(afterRelease, 0, "an encoded reply from a released viewport cannot download");
      assert.deepEqual(await page.evaluate(() => window.__f258ObjectUrls.created), [],
        "the stale reply cannot allocate an object URL");
      assert.deepEqual(await peerPixels(), peer, "release and the stale reply leave the second cell unchanged");
      await mode(page, "axial");
      await page.waitForFunction(() => settledVolumeCapture(activeViewport()));
      await expectVolumeCapture(page, output, all);
      assert.equal(afterRelease, 1, "a freshly admitted volume can capture after release");
      await page.waitForFunction(() => {
        const { created, revoked } = window.__f258ObjectUrls;
        return created.length === 1 && revoked.includes(created[0]);
      });
      assert.deepEqual(await peerPixels(), peer, "the new capture also leaves the second cell unchanged");

      const replies = await page.evaluate(() => window.__f258VolumeCaptures);
      assert.equal(replies.length, tier === "C" ? 5 : tier === "B" ? 10 : 8);
      assert.equal(replies.filter((reply) => !reply.ok).length, tier === "B" ? 1 : 0);
      for (const reply of replies.filter((reply) => reply.ok)) {
        assert.equal(reply.type, "application/dicom");
        assert.deepEqual(reply.keys, [
          "blob", "generation", "height", "id", "kind", "name", "ok", "publication",
          "residencyId", "revision", "viewport", "width",
        ]);
      }
      assert.ok(replies.every((reply, i) => i === 0 || reply.publication >= replies[i - 1].publication));
      assert.ok(replies.at(-1).publication > replies.at(-2).publication);
      console.log("F-258 Tier " + tier + " volume captures matched the actual canvas and held sources.");
      if (receipts) receipts.settle("local-volume-exact-capture", { ...provider, tier: observedTier(adapter) });
    } finally {
      await browser.close();
    }
    await receipts?.verify();
  } finally {
    await stopViewer(server.child);
  }
}

async function bindReceiptServer(receipts, url) {
  if (receipts) {
    assert.equal(await reportedBuild(url), "release");
    await receipts.bind(url);
  }
}

async function main() {
  const input = mkdtempSync(join(tmpdir(), "ocelli-f258-source-"));
  const output = mkdtempSync(join(tmpdir(), "ocelli-f258-output-"));
  try {
    const gspsBrowser = process.argv.includes("--gsps-browser");
    const remoteCapture = process.argv.includes("--remote-capture");
    const volume = process.argv.includes("--volume-capture");
    const remoteVolume = process.argv.includes("--remote-volume-capture");
    if (gspsBrowser || remoteCapture) {
      writeFileSync(join(input, "source.dcm"), presentationSource());
      writeFileSync(join(input, "state.dcm"), presentationState());
    } else if (!volume && !remoteVolume) {
      writeFileSync(join(input, "mono.dcm"), sourceImage(1, false));
      writeFileSync(join(input, "rgb.dcm"), sourceImage(2, true));
    }
    const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
    if (runId) assert(process.env.F258_VIEWER_BINARY && process.env.OCELLI_PYTHON, "receipt mode needs pinned release and Python artifacts");
    const binary = process.env.F258_VIEWER_BINARY || await ensureViewerBinary("release", true);
    let receipts;
    if (runId) {
      const mode = process.argv.slice(2);
      const invocation = new Map([
        ["", "default"], ["--gsps-browser", "gsps-browser"], ["--remote-capture", "remote-capture"], ["--volume-capture", "volume-capture"],
        ["--remote-volume-capture", "remote-volume-capture"],
      ]).get(mode.join(" "));
      assert(invocation && mode.length <= 1, "unsupported Documents receipt invocation");
      const { createDocumentsObserver, assetsFromEnvironment } = await import("./documents-case-receipts.mjs");
      const { observeImagesControl } = await import("./rendered-workflows.mjs");
      receipts = createDocumentsObserver(runId, "documents/" + invocation, binary, observeImagesControl, assetsFromEnvironment());
    }
    if (volume || remoteVolume) {
      writeFixture(input);
      if (remoteVolume) await remoteVolumeCaptureBrowser(binary, input, output, receipts);
      else await volumeCaptureBrowser(binary, input, output, receipts);
      await receipts?.finish();
      return;
    }
    if (remoteCapture) {
      await remoteCaptureBrowser(binary, input, output, receipts);
      await receipts?.finish();
      return;
    }
    const server = await startViewer(binary);
    try {
      await bindReceiptServer(receipts, server.url);
      if (process.argv.includes("--gsps-native")) {
        await assertNativePresentation(server.url);
        return;
      }
      const { chromium } = await loadPlaywright();
      const browser = await chromium.launch();
      try {
        if (gspsBrowser) {
          const page = await browser.newPage({ acceptDownloads: true });
          try { await appliedPresentation(browser, page, server.url, input, output, receipts); }
          finally { await page.close(); }
          await exportedPresentation(browser, server.url, input, output, receipts);
          console.log("F-258 applied, captured and cleared the GSPS view while preserving base pixels and refusing stale or mismatched state.");
        } else {
          await primary(browser, server.url, input, output, receipts);
          console.log("F-258 verified the local monochrome and RGB captures and reopened the saved mark and key image on their source.");
        }
      } finally {
        await browser.close();
      }
      await receipts?.verify();
    } finally {
      await stopViewer(server.child);
    }
    await receipts?.finish();
  } finally {
    rmSync(input, { recursive: true, force: true });
    rmSync(output, { recursive: true, force: true });
  }
}

if (isEntryPoint(import.meta.url)) await main();
