import { browserWindowOptions } from "./gpu_env.mjs";
/* global loadSeries, seriesList, ensureFile, valueState */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ensureViewerBinary, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { fixturePosition, frameName, slices, times, writeFourDFixture } from "./four-d-fixture.mjs";
import { viewerAction } from "./viewer-tool.mjs";
import { choosePicker } from "./select-picker.mjs";

function digest(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function manifestDigest(folder) {
  const rows = readdirSync(folder).filter((file) => file.endsWith(".dcm")).sort()
    .map((file) => `${digest(readFileSync(join(folder, file)))}  ${file}\n`).join("");
  return digest(rows);
}

async function checkAxes(page, slice, time, external = false) {
  const name = external ? null : frameName(Array.from({ length: slices * times }, (_, i) => i)
    .find((i) => {
      const pair = fixturePosition(i);
      return pair.slice === slice && pair.time === time;
    }));
  await page.waitForFunction(({ slice, time, name }) => {
    const vp = activeViewport();
    const series = seriesByKey.get(vp?.seriesKey);
    const [shownTime, shownSlice] = series?.timeAxis?.inverse[vp?.viewIndex] ?? [];
    return shownTime === time && shownSlice === slice && vp.paintedImage === series.images[vp.viewIndex] &&
      (!name || vp.paintedImage.file.name === name);
  }, { slice, time, name });
  await page.locator("#axis-rails").waitFor({ state: "visible" });
  assert.equal(await page.locator("#slice-counter").textContent(), `Slice ${slice + 1} / ${slices}`);
  assert.equal(await page.locator("#time-counter").textContent(), `Time ${time + 1} / ${times}`);
  assert.equal(await page.locator("#scrub").isVisible(), false);
}

async function probe(page, x, y, expected, different = false) {
  const at = await page.evaluate(([x, y]) => imageToClient(activeViewport(), { x: x + 0.5, y: y + 0.5 }), [x, y]);
  assert.ok(at, "the target image pixel is visible");
  await page.mouse.move(at.x, at.y);
  await page.waitForFunction(({ x, y, expected, different }) =>
    valueState.shownColumn === x && valueState.shownRow === y && valueState.shown &&
    new RegExp(`(^|[^0-9])${expected}([^0-9]|$)`, "u").test(valueState.shown) !== different,
  { x, y, expected, different });
}

async function move(page, axis, value) {
  await page.locator(`#${axis}-scrub`).evaluate((input, value) => {
    input.value = String(value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  }, value);
}

async function loadSeriesRow(page, number) {
  const key = await page.evaluate((number) => seriesList.find((series) => Number(series.number) === number)?.key, number);
  assert.ok(key, "the expected generated series was listed");
  await page.evaluate((key) => loadSeries(activeViewport(), key), key);
  await page.waitForFunction((key) => activeViewport().paintedImage?.seriesKey === key, key);
}

async function fileAt(page, slice, time) {
  const fileId = await page.evaluate(([slice, time]) => {
    const series = seriesByKey.get(activeViewport().seriesKey);
    const locator = series.timeAxis.timeGroups[time][slice];
    const file = series.images[locator].file;
    return filePosts.get(file) || ensureFile(file);
  }, [slice, time]);
  assert.ok(fileId, "the target frame has a staged source identity");
  return fileId;
}

async function withHeldPreview(page, fileId, act) {
  await page.evaluate(() => dropCache());
  let release;
  let reached;
  let wrapped;
  const requestHeld = new Promise((resolve) => { reached = resolve; });
  const requestReleased = new Promise((resolve) => { release = resolve; });
  const requestWrapped = new Promise((resolve) => { wrapped = resolve; });
  const match = "**/preview";
  const intercept = async (route) => {
    if (route.request().headers()["x-ocelli-file"] !== fileId) { await route.continue(); return; }
    reached();
    await requestReleased;
    try { await route.fulfill({ status: 422, body: "synthetic preview refusal" }); }
    catch { /* The accepted later input can abort the held transport. */ }
    finally { wrapped(); }
  };
  await page.route(match, intercept);
  let timer;
  try {
    const wait = () => Promise.race([
      requestHeld,
      new Promise((_, reject) => { timer = setTimeout(() => reject(new Error("the old frame did not reach /preview")), 8_000); }),
    ]);
    await act(wait, release, requestWrapped);
  } finally {
    clearTimeout(timer);
    release();
    await page.unroute(match, intercept);
  }
}

async function latePreviewRefusal(page) {
  const from = { slice: 2, time: 5 };
  const to = { slice: 4, time: 5 };
  await checkAxes(page, from.slice, from.time);
  await withHeldPreview(page, await fileAt(page, from.slice, from.time + 1), async (wait, release, wrapped) => {
    await page.locator("#slice-scrub").blur();
    await page.keyboard.press("Space");
    await wait();
    assert.equal(await page.locator("#time-counter").textContent(), `Time ${from.time + 1} / ${times}`);
    await move(page, "slice", to.slice);
    release();
    await checkAxes(page, to.slice, to.time);
    await wrapped;
    await checkAxes(page, to.slice, to.time + 1);
    await viewerAction(page.locator("#play"), "click");
    await checkAxes(page, to.slice, to.time + 1);
  });
}

async function refuseCineStep(page, slice, time) {
  const file = await fileAt(page, slice, time + 1);
  await page.evaluate(() => dropCache());
  let refusals = 0;
  const refuse = async (route) => {
    if (route.request().headers()["x-ocelli-file"] !== file) { await route.continue(); return; }
    refusals += 1;
    await route.fulfill({ status: 503, headers: { "X-Ocelli-Error": "reconstruction-busy" } });
  };
  await page.route("**/preview", refuse);
  try {
    await viewerAction(page.locator("#play"), "click");
    await page.waitForFunction(() => activeViewport().previewReconstructionRetry && !activeViewport().mainBusy &&
      document.getElementById("play").getAttribute("aria-label") === "Play");
    assert.equal(refusals, 1);
    assert.equal(await page.locator("#time-counter").textContent(), `Time ${time + 1} / ${times}`);
  } finally {
    await page.unroute("**/preview", refuse);
  }
}

async function enterVolumeAfterRefusal(page, plane) {
  await refuseCineStep(page, 4, 7);
  await choosePicker(page, plane, "axial");
  await page.waitForFunction(() => activeViewport().mprShownSnap?.mode === "axial" && !activeViewport().mprTimeAttempt);
  assert.equal(await page.evaluate(() => activeViewport().mprTime), 7, "MPR opens at the last painted stack time");
  await choosePicker(page, plane, "stack");
  await checkAxes(page, 4, 7);
}

async function pendingSeriesReturn(page) {
  await withHeldPreview(page, await fileAt(page, 4, 8), async (wait, release, wrapped) => {
    await move(page, "time", 8);
    await wait();
    assert.equal(await page.locator("#time-counter").textContent(), "Time 8 / 12");
    const switched = loadSeriesRow(page, 2);
    await page.waitForFunction(() => Number(seriesByKey.get(activeViewport().seriesKey).number) === 2);
    release();
    await switched;
    await wrapped;
    await loadSeriesRow(page, 1);
    await checkAxes(page, 4, 7);
  });
}

async function run() {
  const externalFolder = process.env.OCELLI_F333_EXTERNAL_FIXTURE;
  const external = Boolean(externalFolder);
  const folder = externalFolder ?? mkdtempSync(join(tmpdir(), "ocelli-f333-rail-"));
  const equipped = process.env.OCELLI_F262_EQUIPPED === "1";
  let server;
  let browser;
  try {
    if (!external) writeFourDFixture(folder);
    const binary = process.env.F333_VIEWER_BINARY ?? await ensureViewerBinary("release", true);
    server = await startViewer(binary);
    const { chromium } = await loadPlaywright();
    browser = await chromium.launch(browserWindowOptions(equipped));
    if (equipped) assert.equal(browser.version(), process.env.OCELLI_F262_CHROME_VERSION);
    const page = await browser.newPage({ viewport: { width: 1250, height: 900 } });
    page.setDefaultTimeout(18_000);
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await page.goto(server.url);
    await page.locator("#folder").setInputFiles(folder);
    await checkAxes(page, 0, 0, external);
    await viewerAction(page.locator("#toggle-cross"), "click");

    await page.locator("#slice-scrub").press("ArrowRight");
    await checkAxes(page, 1, 0, external);
    await probe(page, 10, 33, 3000);
    await probe(page, 30, 96, 4095);
    await page.locator("#time-scrub").press("End");
    await checkAxes(page, 1, 11, external);
    await probe(page, 10, 33, 3000);
    await probe(page, 162, 96, 4095);
    await probe(page, 30, 96, 4095, true);
    await page.locator("#slice-scrub").press("End");
    await checkAxes(page, 7, 11, external);
    await page.locator("#slice-scrub").press("Home");
    await checkAxes(page, 0, 11, external);
    await page.locator("#time-scrub").press("ArrowLeft");
    await checkAxes(page, 0, 10, external);
    await page.locator("#time-scrub").press("Home");
    await checkAxes(page, 0, 0, external);
    if (!external) {
      await page.locator("#time-scrub").blur();
      await page.keyboard.press("ArrowDown");
      const flatNext = fixturePosition(1);
      await checkAxes(page, flatNext.slice, flatNext.time);
      await move(page, "slice", 0);
      await checkAxes(page, 0, flatNext.time);
    }
    await page.locator("#time-scrub").press("End");
    await checkAxes(page, 0, 11, external);

    await viewerAction(page.locator("#timing-custom"), "click");
    await page.locator("#fps").evaluate((input) => {
      input.value = "2";
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await viewerAction(page.locator("#play"), "click");
    await checkAxes(page, 0, 0, external);
    await viewerAction(page.locator("#play"), "click");
    await checkAxes(page, 0, 0, external);

    await move(page, "slice", 2);
    await checkAxes(page, 2, 0, external);
    await move(page, "time", 5);
    await checkAxes(page, 2, 5, external);
    await page.getByRole("tab", { name: "Image", exact: true }).click();
    await checkAxes(page, 2, 5, external);
    await page.getByRole("tab", { name: "Compare", exact: true }).click();
    await checkAxes(page, 2, 5, external);
    if (!external) {
      const plane = page.locator('.cell[data-cell="0"] .mpr-select');
      await choosePicker(page, plane, "axial");
      await page.waitForFunction(() => activeViewport().mprShownSnap?.mode === "axial");
      assert.equal(await page.locator("#axis-rails").isVisible(), false);
      await choosePicker(page, plane, "stack");
      await checkAxes(page, 2, 5);
      await loadSeriesRow(page, 2);
      assert.equal(await page.locator("#axis-rails").isVisible(), false);
      assert.equal(await page.locator("#scrub").isVisible(), true);
      assert.equal(await page.locator("#counter").textContent(), "1 / 3");
      await page.locator("#scrub").press("End");
      await page.waitForFunction(() => document.getElementById("counter").textContent === "3 / 3");
      await loadSeriesRow(page, 1);
      await checkAxes(page, 2, 5);
      await latePreviewRefusal(page);
      await refuseCineStep(page, 4, 6);
      await move(page, "time", 7);
      await checkAxes(page, 4, 7);
      await enterVolumeAfterRefusal(page, plane);
      await pendingSeriesReturn(page);
      await loadSeriesRow(page, 3);
      assert.equal(await page.locator("#scrub").isVisible(), true);
      assert.match(await page.locator("#axis-note").textContent(), /temporal-count-disagreement/u);
    }
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({
      feature: "F-333", case: "four-d-frame-rail", tree: process.env.OCELLI_F333_TREE ?? null,
      chrome: browser.version(), binary: digest(readFileSync(binary)),
      fixture: external ? "external synthetic MR" : "test-time classic MR, CT and incomplete MR",
      generator: external ? null : digest(readFileSync(new URL("./four-d-fixture.mjs", import.meta.url))),
      fixtureManifest: manifestDigest(folder), slices, times, storedMarkers: true,
      keyboard: true, timeWrap: true, ribbonStable: true, ordinaryScrubber: !external,
      lateRefusal: !external, previewRetry: !external, pendingSeriesReturn: !external, volumeEntryAfterRefusal: !external,
    }));
  } finally {
    if (browser) await browser.close();
    if (server) await stopViewer(server.child);
    if (!external) rmSync(folder, { recursive: true, force: true });
  }
}

await run();
