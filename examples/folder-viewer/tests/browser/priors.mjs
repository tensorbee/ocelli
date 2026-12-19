/* global remoteDisplayTarget, remoteOwnerAt, remoteOwners, remotePairs, volumeRemoteCohorts */
// F-257. Run the real study picker through QIDO and the native projection.
// The inputs are generated DICOM JSON and synthetic Part 10 images.
import { viewerAction } from "./viewer-tool.mjs";
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash } from "node:crypto";
import { createReadStream, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createServer } from "node:net";
import {
  ensureViewerBinary,
  reportedBuild,
  longEl,
  shortEl,
  startViewer,
  stopViewer,
} from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { choosePicker } from "./select-picker.mjs";
import { GPU_ARGS, TIER_C_ARGS } from "./gpu_env.mjs";
import { startSyntheticDicomweb } from "./dicomweb.mjs";

const ID = "F257-SYNTHETIC";
const OLDER = "F257-SYNTHETIC-OLDER";
const START = "20000201";
const END = "20000229";
const FIRST = "2.25.257001";
const LAST = "2.25.257026";

async function freePort() {
  const server = createServer();
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });
  const { port } = server.address();
  await new Promise((resolve, reject) => server.close((error) => error ? reject(error) : resolve()));
  return port;
}

function studies(first, count, date) {
  return Array.from({ length: count }, (_, index) => ({
    "0020000D": { vr: "UI", Value: [`2.25.${first + index}`] },
    ...(date && index === 0 ? { "00080020": { vr: "DA", Value: [date] } } : {}),
  }));
}

async function searchAndPage(page, upstream, receipts) {
  let releaseOlder;
  let finishOlder;
  const olderRelease = new Promise((resolve) => { releaseOlder = resolve; });
  const olderFinished = new Promise((resolve) => { finishOlder = resolve; });
  const queryRequests = [];

  await page.route((url) => url.href.startsWith(`${upstream.url}/studies?`) &&
    url.searchParams.has("PatientID"), async (route) => {
    const { searchParams } = new URL(route.request().url());
    queryRequests.push(searchParams);
    const patient = searchParams.get("PatientID");
    const offset = searchParams.get("offset");
    let rows;
    if (patient === OLDER) {
      await olderRelease;
      rows = studies(257998, 1, "19000229");
    } else if (offset === "0") {
      rows = studies(257001, 25, END);
    } else if (offset === "25") {
      rows = studies(257026, 1);
    } else {
      rows = [];
    }
    try {
      await route.fulfill({ status: 200, json: rows, contentType: "application/dicom+json" });
    } catch (error) {
      if (patient !== OLDER) throw error;
    } finally {
      if (patient === OLDER) finishOlder();
    }
  });

  await page.locator("#source-dicomweb").click();
  await page.getByRole("button", { name: FIRST, exact: true }).waitFor();
  await page.locator("#prior-patient-id").fill(ID + "*");
  await page.locator("#prior-search").click();
  await page.getByText("Enter one Patient ID of up to 64 characters.", { exact: true }).waitFor();
  assert.equal(queryRequests.length, 0);
  await page.locator("#prior-patient-id").fill(OLDER);
  const olderStarted = page.waitForRequest((request) =>
    new URL(request.url()).searchParams.get("PatientID") === OLDER);
  await page.locator("#prior-search").click();
  await olderStarted;
  try {
    await page.locator("#prior-patient-id").fill(" " + ID + " ");
    await page.locator("#prior-study-date").fill(START + "-" + END);
    await receipts?.reach(page, "prior-filter-pages");
    await page.locator("#prior-search").click();
    await page.getByText(FIRST + " · " + END, { exact: true }).waitFor();
    const firstPageRows = await page.locator("#remote-list button").count();
    assert.equal(firstPageRows, 25);

    await page.locator("#prior-next-page").click();
    await page.getByText(LAST + " · Unknown study date", { exact: true }).waitFor();
    const nextPageHidden = !await page.locator("#prior-next-page").isVisible();
    assert.equal(nextPageHidden, true);
    releaseOlder();
    await olderFinished;
    assert.equal(await page.locator("#remote-state").textContent(), "Choose a study.");
    const lastPageRows = await page.locator("#remote-list button").count();
    const staleReplyRetired = await page.locator("#remote-list button").textContent() === LAST + " · Unknown study date";
    assert.equal(lastPageRows, 1);
    assert.equal(staleReplyRetired, true);

    assert.deepEqual(queryRequests.map((values) => values.get("offset")), ["0", "0", "25"]);
    const selectedQueries = queryRequests.slice(1);
    for (const values of selectedQueries) {
      assert.equal(values.get("PatientID"), ID);
      assert.equal(values.get("StudyDate"), START + "-" + END);
      assert.equal(values.get("limit"), "25");
      assert.deepEqual(values.getAll("includefield"), ["0020000D", "00080020"]);
    }
    return {
      queryPages: selectedQueries.map(values => ({ offset: Number(values.get("offset")), limit: Number(values.get("limit")) })),
      visibleRows: [firstPageRows, lastPageRows],
      nextPageHidden, staleReplyRetired,
    };
  } finally {
    releaseOlder();
  }
}

async function searchDispositions(page, upstream) {
  const patient = page.locator("#prior-patient-id");
  const submit = page.locator("#prior-search");
  const rows = page.locator("#remote-list button");
  const filter = (url) => new URL(url).pathname === new URL(`${upstream.url}/studies`).pathname
    && new URL(url).searchParams.get("PatientID") === "F257-SYNTHETIC-DISPOSITIONS";
  const cases = [
    { body: "[]", status: 200, notice: "No studies were found." },
    { body: '{"unexpected":42}', status: 200, notice: "The DICOMweb request was refused. Code InvalidValue." },
    { body: "", status: 503, notice: "The DICOMweb request was refused. Code HttpStatus." },
    { body: JSON.stringify(studies(257001, 1, END)), status: 200, notice: "Choose a study." },
  ];
  let completed = 0;
  const reply = async (route) => {
    const { body, status } = cases[completed++];
    await route.fulfill({ body, status, contentType: "application/dicom+json" });
  };
  await page.route(filter, reply);
  try {
    await patient.fill("F257-SYNTHETIC-DISPOSITIONS");
    for (const [index, { notice }] of cases.entries()) {
      await submit.click();
      await page.waitForFunction((expected) => document.getElementById("remote-state").textContent === expected, notice);
      assert.equal(await rows.count(), index === cases.length - 1 ? 1 : 0);
    }
    assert.equal(completed, cases.length);
    await page.getByText(FIRST + " · " + END, { exact: true }).waitFor();
  } finally {
    await page.unroute(filter, reply);
    await patient.fill(ID);
  }
}

const CURRENT = { study: FIRST, series: "2.25.257101", instance: "2.25.257201", value: 48 };
const PRIOR = { study: LAST, series: "2.25.257102", instance: "2.25.257202", value: 192, nextValue: 80 };
const CURRENT_SLICES = [
  { ...CURRENT, z: 0 },
  { ...CURRENT, instance: "2.25.257203", z: 1, value: 96 },
  { ...CURRENT, instance: "2.25.257204", z: 2, value: 144 },
];
const BOUNDARY = "f257-synthetic-reader";

function dicomText(value, uid = false) {
  return Buffer.from(value.length % 2 ? value + (uid ? "\0" : " ") : value, "ascii");
}

function u16(value) {
  const bytes = Buffer.alloc(2);
  bytes.writeUInt16LE(value);
  return bytes;
}

function frameItem(...elements) {
  const value = Buffer.concat(elements);
  const header = Buffer.alloc(8);
  header.writeUInt16LE(0xfffe, 0);
  header.writeUInt16LE(0xe000, 2);
  header.writeUInt32LE(value.length, 4);
  return Buffer.concat([header, value]);
}

function imagePart10({ study, series, instance, value, nextValue, z }) {
  const multiframe = nextValue !== undefined;
  const sop = multiframe ? "1.2.840.10008.5.1.4.1.1.2.1"
    : z === undefined ? "1.2.840.10008.5.1.4.1.1.7" : "1.2.840.10008.5.1.4.1.1.2";
  const id = (group, element, value) => shortEl(group, element, "UI", dicomText(value, true));
  const cs = (group, element, value) => shortEl(group, element, "CS", dicomText(value));
  const ds = (group, element, value) => shortEl(group, element, "DS", dicomText(value));
  const us = (group, element, value) => shortEl(group, element, "US", u16(value));
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    id(2, 2, sop), id(2, 3, instance), id(2, 0x10, "1.2.840.10008.1.2.1"),
    id(2, 0x12, "2.25.257"),
  ]);
  const metaLength = Buffer.alloc(4);
  metaLength.writeUInt32LE(meta.length);
  const bytesPerFrame = 64 * 64 * 2;
  const pixels = Buffer.alloc(bytesPerFrame * (multiframe ? 2 : 1));
  pixels.fill(u16(value), 0, bytesPerFrame);
  if (multiframe) pixels.fill(u16(nextValue), bytesPerFrame);
  const voi = [ds(0x28, 0x1050, "127.5"), ds(0x28, 0x1051, "255"), cs(0x28, 0x1056, "LINEAR_EXACT")];
  // Enhanced CT frame position and VOI groups, PS3.3 C.7.6.16.2.
  const frame = (index) => frameItem(
    longEl(0x20, 0x9113, "SQ", frameItem(ds(0x20, 0x32, `0\\0\\${index}`))),
    longEl(0x28, 0x9132, "SQ", frameItem(...voi)),
  );
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", metaLength), meta,
    id(8, 0x16, sop), id(8, 0x18, instance), cs(8, 0x60, !multiframe && z === undefined ? "OT" : "CT"),
    id(0x20, 0x0d, study), id(0x20, 0x0e, series),
    // Synthetic geometry, PS3.3 C.7.6.2.1.1. The planes have 1 mm spacing.
    ...(z === undefined ? [] : [ds(0x20, 0x32, `0\\0\\${z}`),
      ds(0x20, 0x37, "1\\0\\0\\0\\1\\0"), id(0x20, 0x52, series + ".1")]),
    us(0x28, 2, 1), cs(0x28, 4, "MONOCHROME2"),
    ...(multiframe ? [shortEl(0x28, 8, "IS", dicomText("2"))] : []),
    us(0x28, 0x10, 64), us(0x28, 0x11, 64), ds(0x28, 0x30, "1\\1"),
    us(0x28, 0x100, 16), us(0x28, 0x101, 16), us(0x28, 0x102, 15), us(0x28, 0x103, 0),
    ...(multiframe
      ? [longEl(0x5200, 0x9230, "SQ", Buffer.concat([frame(0), frame(1)]))]
      : voi),
    longEl(0x7fe0, 0x10, "OW", pixels),
  ]);
}

async function mockReadingSeries(page, upstream) {
  await page.route((url) => url.href.startsWith(`${upstream.url}/studies/`), async (route) => {
    const url = new URL(route.request().url());
    const selected = [CURRENT, PRIOR].find(({ study }) => url.pathname.startsWith(`/dicom-web/studies/${study}/`));
    assert.ok(selected);
    const { study, series } = selected;
    const parent = { "0020000D": { vr: "UI", Value: [study] } };
    const seriesRow = { ...parent, "0020000E": { vr: "UI", Value: [series] } };
    const seriesPath = `/dicom-web/studies/${study}/series`;
    const instancesPath = `${seriesPath}/${series}/instances`;
    const headers = { "access-control-allow-origin": new URL(page.url()).origin };
    const cohort = selected === CURRENT ? CURRENT_SLICES : [PRIOR];
    if (url.pathname === seriesPath || url.pathname === instancesPath) {
      const offset = Number(url.searchParams.get("offset") || "0");
      const rows = url.pathname === seriesPath ? [seriesRow] : cohort.slice(offset).map(({ instance }) =>
        ({ ...seriesRow, "00080018": { vr: "UI", Value: [instance] } }));
      await route.fulfill({ status: 200, headers, json: rows, contentType: "application/dicom+json" });
      return;
    }
    const member = cohort.find(({ instance }) => url.pathname === `${instancesPath}/${instance}`);
    assert.ok(member);
    const part10 = imagePart10(member);
    const body = Buffer.concat([
      Buffer.from(`--${BOUNDARY}\r\nContent-Type: application/dicom\r\nContent-Location: ${url.pathname}\r\nContent-Length: ${part10.length}\r\n\r\n`),
      part10,
      Buffer.from(`\r\n--${BOUNDARY}--\r\n`),
    ]);
    await route.fulfill({ status: 200, headers, body, contentType: `multipart/related; type="application/dicom"; boundary=${BOUNDARY}` });
  });
}

async function openReadingCell(page, role, selection, observeDisplay) {
  await page.getByRole("radio", { name: role, exact: true }).check();
  for (const uid of [selection.study, selection.series, selection.instance]) {
    await page.locator("#remote-list button").filter({ hasText: uid }).click();
  }
  const display = page.locator("#remote-display");
  await page.waitForFunction(() => !document.getElementById("remote-display").disabled);
  await observeDisplay?.();
  await display.click();
}

async function pixelIn(page, cell) {
  const box = await cell.boundingBox();
  assert.ok(box);
  const b64 = (await page.screenshot({
    scale: "css",
    clip: {
      x: Math.floor(box.x + box.width * 0.42),
      y: Math.floor(box.y + box.height / 2),
      width: 1,
      height: 1,
    },
  })).toString("base64");
  return page.evaluate(async (encoded) => {
    const image = new Image();
    image.src = "data:image/png;base64," + encoded;
    await image.decode();
    const canvas = document.createElement("canvas");
    const context = canvas.getContext("2d");
    context.drawImage(image, 0, 0);
    return Array.from(context.getImageData(0, 0, 1, 1).data);
  }, b64);
}

async function observeCpuWorkers(page, minimum = 1) {
  const renderers = page.workers().filter(worker => new URL(worker.url()).pathname === "/render-worker.js");
  assert.ok(renderers.length >= minimum, "expected the actual remote render workers");
  for (const renderer of renderers) {
    assert.deepEqual(await renderer.evaluate(() => globalThis.__ocelliWorkerCounters()), {
      adapterRequests: 0, webglContextAttempts: 0,
    });
  }
  return { renderers: renderers.length, adapterRequests: 0, webglContextAttempts: 0 };
}

async function twoReadingCells(page, upstream, receipts) {
  await mockReadingSeries(page, upstream);
  await page.locator("#remote-browse-studies").click();
  await openReadingCell(page, "Current", CURRENT);
  const canvas = page.locator(".remote-wrap > canvas");
  await canvas.first().waitFor();
  assert.deepEqual(await pixelIn(page, canvas.first()), [48, 48, 48, 255]);

  await page.locator("#prior-patient-id").fill(ID);
  await page.locator("#prior-search").click();
  await page.locator("#prior-next-page").click();
  await openReadingCell(page, "Prior", PRIOR, () => receipts?.reach(page, "prior-two-cells"));
  await canvas.nth(1).waitFor();
  assert.ok(await page.locator("#remote").isVisible(), "the DICOMweb controls remain open with both frames");
  for (const pane of await canvas.all()) {
    const centerIsCanvas = await pane.evaluate((node) => {
      const { left, top, width, height } = node.getBoundingClientRect();
      return document.elementFromPoint(left + width / 2, top + height / 2) === node;
    });
    assert.ok(centerIsCanvas, "DICOMweb controls and both remote canvas centers must be reachable");
  }
  assert.deepEqual(await pixelIn(page, canvas.first()), [48, 48, 48, 255]);
  assert.deepEqual(await pixelIn(page, canvas.nth(1)), [192, 192, 192, 255]);
  const provider = await observeCpuWorkers(page, 2);
  assert.equal(provider.renderers, 2);

  const box = await canvas.nth(1).boundingBox();
  assert.ok(box);
  await page.mouse.click(box.x + box.width * 0.42, box.y + box.height / 2);
  await viewerAction(page.locator("#link"), "click");
  await page.locator("#link-scroll").click();
  assert.equal(await page.locator("#link-scroll").getAttribute("aria-checked"), "false");
  assert.equal(await page.locator("#remote-state").textContent(),
    "Scroll linking is not available when a viewport shows a remote frame.");
  await viewerAction(page.locator("#link"), "click");
  await page.mouse.click(box.x + box.width * 0.42, box.y + box.height / 2);
  for (const [key, frame, grey] of [["ArrowRight", 1, 80], ["ArrowLeft", 0, 192]]) {
    await page.keyboard.press(key);
    await page.waitForFunction((expected) => {
      const owner = remoteOwnerAt(activeViewport());
      return owner?.role === "prior" && owner.publishedFrame === expected;
    }, frame);
    assert.deepEqual(await pixelIn(page, canvas.first()), [48, 48, 48, 255]);
    assert.deepEqual(await pixelIn(page, canvas.nth(1)), [grey, grey, grey, 255]);
  }
  await viewerAction(page.locator("#invert"), "click");
  await page.waitForFunction(() => {
    const owner = remoteOwnerAt(activeViewport());
    const pair = owner && remotePairs.get(owner.spawn);
    return owner?.role === "prior" && owner.remoteInvert && pair?.batch === null
      && !Array.from(pair.pending.values()).some(entry => entry.kind === "commands" || entry.kind === "settle");
  });
  assert.deepEqual(await pixelIn(page, canvas.first()), [48, 48, 48, 255]);
  assert.deepEqual(await pixelIn(page, canvas.nth(1)), [63, 63, 63, 255]);
  await page.locator("#remote-local").click();
  assert.equal(await canvas.count(), 1);
  assert.deepEqual(await pixelIn(page, canvas.first()), [48, 48, 48, 255]);
  receipts?.settle("prior-two-cells", provider);
}

async function distinctLocalCurrent(page, upstream, origin, receipts) {
  const folder = mkdtempSync(join(tmpdir(), "ocelli-priors-current-"));
  try {
    writeFileSync(join(folder, "current.dcm"), imagePart10({ ...PRIOR, nextValue: undefined }));
    await page.goto(origin);
    await page.locator("#folder").setInputFiles(folder);
    const current = page.locator('.cell[data-cell="0"] canvas.view');
    const prior = page.locator('.cell[data-cell="1"] .remote-wrap canvas');
    await current.waitFor();
    await page.waitForFunction((study) => viewports[0].paintedImage?.info.studyUid === study, PRIOR.study);
    const currentPixel = [192, 192, 192, 255];
    assert.deepEqual(await pixelIn(page, current), currentPixel);

    await mockReadingSeries(page, upstream);
    await page.route((url) => url.href.startsWith(`${upstream.url}/studies?`)
      && url.searchParams.get("PatientID") === ID, (route) =>
      route.fulfill({ status: 200, json: studies(257026, 1), contentType: "application/dicom+json" }));
    await page.locator("#source-dicomweb").click();
    await page.locator("#prior-patient-id").fill(ID);
    await page.locator("#prior-search").click();
    await openReadingCell(page, "Prior", PRIOR);
    await page.getByText("That study is already selected in another reading cell.", { exact: true }).waitFor();
    assert.equal(await prior.count(), 0);
    assert.equal(await page.evaluate(() => remoteOwners.size), 0);
    assert.deepEqual(await pixelIn(page, current), currentPixel);

    await page.locator("#remote-browse-studies").click();
    await openReadingCell(page, "Prior", CURRENT, () => receipts?.reach(page, "prior-local-duplicate-and-preset"));
    await prior.waitFor();
    assert.equal(await page.evaluate(() => remoteOwnerAt(viewports[1])?.identity.studyUid), CURRENT.study);
    assert.deepEqual(await pixelIn(page, prior), [48, 48, 48, 255]);
    assert.deepEqual(await pixelIn(page, current), currentPixel);
    const provider = receipts ? await observeCpuWorkers(page) : null;

    const box = await prior.boundingBox();
    assert.ok(box);
    await page.mouse.click(box.x + box.width * 0.42, box.y + box.height / 2);
    await viewerAction(page.locator("#mpr-preset"), "click");
    await page.waitForFunction((study) => viewports[1].mprRemote?.shown
      && viewports[1].mprRemote.source.identity.studyUid === study, CURRENT.study);
    assert.equal(await page.evaluate(() => Boolean(viewports[0].mprRemote)), false);
    assert.equal(await page.evaluate(() => viewports[0].paintedImage?.info.studyUid), PRIOR.study);
    assert.deepEqual(await pixelIn(page, current), currentPixel);
    receipts?.settle("prior-local-duplicate-and-preset", provider);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

async function installPriorPublishHold(page) {
  await page.addInitScript(() => {
    const hold = { armed: false, packet: null, deliver: null, releaseAck: null };
    window.__f257PriorPublish = hold;
    const NativeWorker = window.Worker;
    window.Worker = class extends NativeWorker {
      constructor(url, options) {
        super(url, options);
        this.isRemoteRender = new URL(String(url), location.href).pathname === "/render-worker.js";
      }

      set onmessage(handler) {
        if (!this.isRemoteRender || typeof handler !== "function") {
          super.onmessage = handler;
          return;
        }
        super.onmessage = (event) => {
          const reply = event.data;
          const candidate = remoteDisplayTarget?.owner;
          const pair = candidate && remotePairs.get(candidate.spawn);
          const entry = pair?.pending.get(reply?.id);
          if (hold.armed && candidate?.role === "prior" && pair?.render === this
            && entry?.kind === "settle" && entry.owner === candidate
            && reply.kind === "status" && reply.ok === true && reply.published === 0) {
            hold.armed = false;
            hold.packet = {
              spawn: pair.spawn,
              id: reply.id,
              generation: reply.generation,
              intent: reply.intent,
              frame: reply.published,
            };
            // Deliver the original event to the real page handler only
            // after the same renderer acknowledges the scoped release.
            hold.deliver = () => {
              hold.deliver = null;
              handler(event);
            };
          } else {
            const retired = hold.packet && remotePairs.get(hold.packet.spawn);
            if (retired?.render === this && retired.pending.get(reply?.id)?.kind === "release"
              && reply.kind === "status" && reply.ok === true && reply.generation === hold.packet.generation) {
              hold.releaseAck = { spawn: retired.spawn, id: reply.id, generation: reply.generation };
            }
            handler(event);
          }
        };
      }
    };
  });
}

async function heldPriorPublish(page, receipts) {
  const currentCell = page.locator('.cell[data-cell="0"]');
  const priorCell = page.locator('.cell[data-cell="1"]');
  const currentCanvas = currentCell.locator(".remote-wrap > canvas");
  const priorCanvas = priorCell.locator(".remote-wrap > canvas");
  const readCurrent = () => page.evaluate(() => {
    const vp = viewports[0];
    const owner = remoteOwnerAt(vp);
    return {
      identity: owner.identity,
      spawn: owner.spawn,
      renderGeneration: owner.renderGeneration,
      frame: owner.publishedFrame,
      live: remotePairs.get(owner.spawn)?.owner === owner && !remotePairs.get(owner.spawn).dead,
      attached: vp.dom.remoteWrap.firstElementChild === remotePairs.get(owner.spawn)?.canvas,
    };
  });
  const current = await readCurrent();
  assert.equal(current.identity.instanceUid, CURRENT.instance);
  assert.equal(current.live && current.attached, true);
  const physicalCurrent = await pixelIn(page, currentCanvas);
  assert.deepEqual(physicalCurrent, [48, 48, 48, 255]);
  const openPrior = async () => {
    await page.locator("#prior-search").click();
    await page.locator("#prior-next-page").click();
    await openReadingCell(page, "Prior", PRIOR);
  };

  const box = await priorCell.boundingBox();
  assert.ok(box);
  await page.mouse.click(box.x + box.width * 0.42, box.y + box.height / 2);
  await page.waitForFunction(() => activeViewport() === viewports[1]);
  await page.evaluate(() => { window.__f257PriorPublish.armed = true; });
  await openPrior();
  await page.waitForFunction(() => window.__f257PriorPublish.deliver !== null);
  const held = await page.evaluate(() => {
    const packet = window.__f257PriorPublish.packet;
    const owner = remoteDisplayTarget.owner;
    const pair = remotePairs.get(packet.spawn);
    return {
      packet,
      matched: pair?.owner === owner && pair.pending.get(packet.id)?.owner === owner
        && packet.generation === owner.renderGeneration && packet.intent === owner.intent,
      role: owner.role,
      cell: owner.vp.cell,
      instance: owner.identity.instanceUid,
      committed: remoteOwnerAt(viewports[1]) !== null,
      committedCount: remoteOwners.size,
    };
  });
  assert.equal(held.matched, true);
  assert.equal(held.role, "prior");
  assert.equal(held.cell, 1);
  assert.equal(held.instance, PRIOR.instance);
  assert.equal(held.packet.frame, 0);
  assert.ok(held.packet.spawn !== current.spawn);
  assert.equal(held.committed, false);
  assert.equal(held.committedCount, 1);
  assert.equal(await priorCanvas.count(), 0);
  assert.deepEqual(await pixelIn(page, currentCanvas), physicalCurrent);

  assert.equal(await page.evaluate(() => activeViewport() === viewports[1]), true);
  await receipts?.reach(page, "prior-held-release-reopen");
  await page.locator("#remote-local").click();
  await page.getByText("The remote reading cell was released.", { exact: true }).waitFor();
  await page.waitForFunction(() => window.__f257PriorPublish.releaseAck !== null);
  const late = await page.evaluate(() => {
    const hold = window.__f257PriorPublish;
    const pair = remotePairs.get(hold.packet.spawn);
    const retired = pair && pair.owner === null && !pair.pending.has(hold.packet.id);
    hold.deliver();
    return {
      retired,
      releaseAck: hold.releaseAck,
      delivered: hold.deliver === null,
      committed: remoteOwnerAt(viewports[1]) !== null,
      committedCount: remoteOwners.size,
      status: document.getElementById("remote-state").textContent,
    };
  });
  assert.equal(late.retired && late.delivered, true);
  assert.equal(late.releaseAck.spawn, held.packet.spawn);
  assert.equal(late.releaseAck.generation, held.packet.generation);
  assert.notEqual(late.releaseAck.id, held.packet.id);
  assert.equal(late.committed, false);
  assert.equal(late.committedCount, 1);
  assert.equal(late.status, "The remote reading cell was released.");
  assert.equal(await priorCanvas.count(), 0);
  assert.deepEqual(await readCurrent(), current);
  assert.deepEqual(await pixelIn(page, currentCanvas), physicalCurrent);

  await openPrior();
  await priorCanvas.waitFor();
  const retry = await page.evaluate(() => {
    const owner = remoteOwnerAt(viewports[1]);
    return {
      spawn: owner.spawn, generation: owner.renderGeneration,
      frame: owner.publishedFrame, instance: owner.identity.instanceUid,
    };
  });
  assert.ok(retry.spawn !== held.packet.spawn || retry.generation > held.packet.generation);
  assert.equal(retry.instance, PRIOR.instance);
  assert.equal(retry.frame, 0);
  assert.deepEqual(await pixelIn(page, priorCanvas), [192, 192, 192, 255]);
  assert.deepEqual(await readCurrent(), current);
  assert.deepEqual(await pixelIn(page, currentCanvas), physicalCurrent);
  const provider = receipts ? await observeCpuWorkers(page) : null;

  await page.locator("#remote-local").click();
  await priorCanvas.waitFor({ state: "detached" });
  assert.deepEqual(await readCurrent(), current);
  receipts?.settle("prior-held-release-reopen", provider);
}

async function preserveCurrentMpr(page, receipts) {
  const current = page.locator('.cell[data-cell="0"]');
  await choosePicker(page, current.locator(".mpr-select"), "sagittal");
  await page.waitForFunction(() => viewports[0].mprRemote?.shown === true && viewports[0].mprShownSnap?.mode === "sagittal");
  const plane = current.locator(".mpr-wrap canvas");
  const physical = await pixelIn(page, plane);
  assert.ok(physical[0] > 0 && physical[3] === 255);

  const currentFacts = () => page.evaluate(() => {
    const vp = viewports[0];
    const owner = remoteOwnerAt(vp);
    return { study: owner.identity.studyUid, spawn: owner.spawn, residency: vp.mprResidency,
      mode: vp.mprShownSnap.mode, index: vp.mprShownSnap.index };
  });
  const before = await currentFacts();
  await page.locator("#prior-search").click();
  await page.locator("#prior-next-page").click();
  await openReadingCell(page, "Prior", PRIOR);
  const prior = page.locator('.cell[data-cell="1"] .remote-wrap canvas');
  await prior.waitFor();
  assert.deepEqual(await currentFacts(), before);
  assert.deepEqual(await pixelIn(page, plane), physical);
  const currentBox = await current.boundingBox();
  const priorBox = await prior.boundingBox();
  assert.ok(currentBox && priorBox);
  const focusCurrent = () => page.mouse.click(currentBox.x + currentBox.width * 0.42, currentBox.y + currentBox.height / 2);
  await focusCurrent();
  await viewerAction(page.locator("#mpr-preset"), "click");
  await page.waitForFunction(() => viewports[0].mprRemote?.shown && viewports[0].mprShownSnap?.mode === "axial");
  await page.waitForFunction(() => viewports[1].mprMode === null && remoteOwnerAt(viewports[1])?.identity.studyUid === "2.25.257026");
  assert.deepEqual(await pixelIn(page, prior), [192, 192, 192, 255]);
  const afterPreset = await currentFacts();
  const axialPhysical = await pixelIn(page, plane);

  await viewerAction(page.locator("#headers"), "click");
  await page.waitForFunction((study) => checks.remote?.study === study && Boolean(checks.remote.report), CURRENT.study);
  await page.evaluate(() => { window.__f257CurrentChecks = checks.remote; });
  await page.locator("#close-headers").click();

  const alignedPrior = await prior.boundingBox();
  const alignedCurrent = await current.boundingBox();
  assert.ok(alignedCurrent && alignedPrior);
  const focusPrior = () => page.mouse.click(alignedPrior.x + alignedPrior.width * 0.42, alignedPrior.y + alignedPrior.height / 2);
  await focusPrior();
  await viewerAction(page.locator("#headers"), "click");
  await page.locator("#header-rows tr").filter({ hasText: PRIOR.instance }).first().waitFor();
  await page.waitForFunction((study) => checks.remote?.study === study && Boolean(checks.remote.report), PRIOR.study);
  await page.locator("#close-headers").click();

  await page.mouse.click(alignedCurrent.x + alignedCurrent.width * 0.42, alignedCurrent.y + alignedCurrent.height / 2);
  await page.waitForFunction(() => checks.remote === window.__f257CurrentChecks && Boolean(checks.remote.report));
  await focusPrior();
  await page.locator("#remote-local").click();
  await prior.waitFor({ state: "detached" });
  assert.deepEqual(await currentFacts(), afterPreset);
  assert.deepEqual(await pixelIn(page, plane), axialPhysical);

  await page.locator("#prior-search").click();
  await page.locator("#prior-next-page").click();
  await openReadingCell(page, "Prior", PRIOR);
  await prior.waitFor();
  const heldPrior = await page.evaluate(() => remoteOwnerAt(viewports[1]).spawn);
  const witnessDerivedSource = async () => {
    await page.waitForFunction(() => {
      const source = remoteOwnerAt(viewports[0])?.volumeSource;
      return source && viewports.some(vp => vp.cell !== 0 && vp.mprRemote?.source === source && vp.mprRemote.shown);
    });
    await page.evaluate(() => { window.__f257RetiredVolume = remoteOwnerAt(viewports[0]).volumeSource; });
  };
  const verifyRelease = async () => {
    await page.waitForFunction(() => !volumeRemoteCohorts.has(window.__f257RetiredVolume)
      && viewports.every(vp => vp.mprRemote?.source !== window.__f257RetiredVolume));
    assert.equal(await page.evaluate(() => remoteOwnerAt(viewports[1]).spawn), heldPrior);
    assert.deepEqual(await pixelIn(page, prior), [192, 192, 192, 255]);
  };

  await witnessDerivedSource();
  await page.locator("#remote-browse-studies").click();
  await openReadingCell(page, "Current", CURRENT);
  await page.waitForFunction(() => {
    const old = window.__f257RetiredVolume;
    const owner = remoteOwnerAt(viewports[0]);
    return owner && owner.volumeSource !== old && owner.publishedFrame === 0;
  });
  await verifyRelease();
  const currentStack = current.locator(".remote-wrap canvas");
  assert.deepEqual(await pixelIn(page, currentStack), [48, 48, 48, 255]);

  const nextBox = await current.boundingBox();
  assert.ok(nextBox);
  await page.mouse.click(nextBox.x + nextBox.width * 0.42, nextBox.y + nextBox.height / 2);
  await viewerAction(page.locator("#mpr-preset"), "click");
  await witnessDerivedSource();
  await receipts?.reach(page, "prior-derived-mpr-ownership");
  await page.locator("#remote-local").click();
  await currentStack.waitFor({ state: "detached" });
  await verifyRelease();
  assert.equal(await page.evaluate(() => remoteOwnerAt(viewports[0])), null);
  if (receipts) receipts.settle("prior-derived-mpr-ownership", await observeCpuWorkers(page));
}

async function main() {
  const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  const hostedCpu = process.env.OCELLI_F262_HOSTED_PRIORS_CPU;
  if (hostedCpu !== undefined) assert(hostedCpu === "1" && runId && process.argv.length === 2,
    "hosted CPU Priors requires its bound named invocation");
  const { chromium } = await loadPlaywright();
  const binary = runId ? process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY : await ensureViewerBinary("release", true);
  assert.ok(binary, "a workflow receipt requires the runner's prebuilt release binary");
  const port = await freePort();
  const origin = `http://127.0.0.1:${port}`;
  let receipts = null, verifyAssets = null, servedAssetsSha256 = null;
  if (runId) {
    const { createCaseObserver, observeServedAssets } = await import("./workflow-case-receipts.mjs");
    const { observeImagesControl } = await import("./rendered-workflows.mjs");
    receipts = createCaseObserver({ runId, viewerUrl: origin, observeControl: observeImagesControl });
    const assets = JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
    verifyAssets = () => observeServedAssets(origin, assets);
  }
  const upstream = await startSyntheticDicomweb({
    origin,
    study: FIRST,
    series: "2.25.257101",
    instances: [],
  });
  try {
    const server = await startViewer(binary, {
      OCELLI_PORT: String(port),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url,
      OCELLI_VIEWER_WADO_URI_URL: `${upstream.url}/wado`,
    });
    try {
      if (receipts) {
        assert.equal(await reportedBuild(server.url), "release");
        servedAssetsSha256 = await verifyAssets();
      }
      const browser = await chromium.launch({ args: hostedCpu === "1" ? TIER_C_ARGS : GPU_ARGS });
      try {
        const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
        await installPriorPublishHold(page);
        await page.goto(origin);
        const query = await searchAndPage(page, upstream, receipts);
        await searchDispositions(page, upstream);
        receipts?.settle("prior-filter-pages", query);
        console.log("ok: exact prior study filters, bounded pages, stale reply and current search dispositions");
        await twoReadingCells(page, upstream, receipts);
        console.log("ok: two real reading cells, independent window state and prior release");
        await heldPriorPublish(page, receipts);
        console.log("ok: scoped Prior release drops the held first publication and allows a physical retry");
        await preserveCurrentMpr(page, receipts);
        console.log("ok: reading roles preserve unrelated MPR and release their own derived planes on replacement and close");
        const localPage = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
        await distinctLocalCurrent(localPage, upstream, origin, receipts);
        console.log("ok: a local Current rejects the same Prior study and keeps its physical pixels through a distinct retry and remote MPR preset");
      } finally {
        await browser.close();
      }
      if (receipts) assert.equal(await verifyAssets(), servedAssetsSha256);
    } finally {
      await stopViewer(server.child);
    }
  } finally {
    await upstream.close();
  }
  if (receipts) {
    const hash = createHash("sha256");
    for await (const chunk of createReadStream(binary)) hash.update(chunk);
    receipts.finish(hash.digest("hex"), servedAssetsSha256, line => console.log(line));
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
