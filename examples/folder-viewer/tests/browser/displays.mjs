import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";
import { ensureViewerBinary, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";

/* global localStorage */

const STORAGE = "ocelli.display-layout.v1";
export const displayCase = {
  workflow: "display-window-placement",
  invocation: "displays/default",
  case: "local-secondary-display-layout",
  source: "local",
  control: "#display-open",
  providerScope: "display-management",
  script: "examples/folder-viewer/tests/browser/displays.mjs",
};
export const displayLinkCase = {
  ...displayCase, workflow: "display-window-session", case: "local-linked-display-session", control: "#display-link",
};
const PHOTO = '.cell[data-cell="0"] canvas.view';

async function setPermission(cdp, origin, setting) {
  const { targetInfo } = await cdp.send("Target.getTargetInfo");
  await cdp.send("Browser.setPermission", {
    permission: { name: "window-management" },
    setting, origin, browserContextId: targetInfo.browserContextId,
  });
}

async function displays(page) {
  await page.locator("#ribbon-tab-compare").click();
  await page.getByRole("button", { name: "Displays", exact: true }).click({ timeout: 4000 });
}

async function status(page, text) {
  try {
    await page.waitForFunction((expected) =>
      document.getElementById("display-status").textContent.includes(expected), text);
  } catch (error) {
    throw new Error(`Expected display status "${text}", saw "${await page.locator("#display-status").textContent()}"`,
      { cause: error });
  }
}

async function frame(page, index, inverse = false, body = 128) {
  await page.waitForFunction(({ index, selector, inverse, body }) => {
    const canvas = document.querySelector(selector);
    const scrub = document.getElementById("scrub");
    if (scrub.disabled || Number(scrub.value) !== index || !canvas || canvas.width < 2 || canvas.height < 2) return false;
    const surface = canvas.getContext("2d");
    // The synthetic ellipse at source (105, 48) is outside slice 0's
    // radius 40 and on slice 1's radius 41. Air clips to black and the
    // 40 HU body maps to byte 128 under its declared LINEAR window.
    const x = Math.floor(canvas.width * 105.5 / 128);
    const y = Math.floor(canvas.height * 48.5 / 96);
    const pixel = surface?.getImageData(x, y, 1, 1).data;
    const normal = index === 0 ? 0 : body;
    const expected = inverse ? 255 - normal : normal;
    return pixel?.[3] === 255 && pixel[0] === expected && pixel[1] === expected && pixel[2] === expected;
  }, { index, selector: PHOTO, inverse, body });
}

async function shiftWindow(context, child, delta) {
  const cdp = await context.newCDPSession(child);
  const { windowId, bounds } = await cdp.send("Browser.getWindowForTarget");
  const left = bounds.left + delta;
  await cdp.send("Browser.setWindowBounds", { windowId, bounds: { left } });
  await child.waitForFunction((position) => window.screenX === position, left);
  await cdp.detach();
}

function windowBounds(page) {
  return page.evaluate(() => ({
    left: window.screenX, top: window.screenY, width: window.innerWidth, height: window.innerHeight,
  }));
}

async function popup(page, button, target, index) {
  const [child] = await Promise.all([
    page.waitForEvent("popup"),
    page.getByRole("button", { name: button, exact: true }).click(),
  ]);
  child.setDefaultTimeout(15000);
  await frame(child, index);
  const childScreen = await child.evaluate(async () => {
    const { currentScreen } = await window.getScreenDetails();
    return { left: currentScreen.left, top: currentScreen.top };
  });
  assert.deepEqual(childScreen, { left: target.left, top: target.top }, "child occupies the requested display");
  await status(page, "Viewer window placed on");
  return { child, childScreen };
}

async function linkedDisplay(page, target, url, physical) {
  const action = await observeImagesControl(page, url, page, displayLinkCase.control);
  await page.context().addInitScript(() => {
    const put = CanvasRenderingContext2D.prototype.putImageData;
    CanvasRenderingContext2D.prototype.putImageData = function (bitmap, x, y) {
      if (window.ocelliFirstFrame === undefined && this.canvas.matches('.cell[data-cell="0"] canvas.view')) {
        const col = Math.floor(bitmap.width * 105.5 / 128);
        const row = Math.floor(bitmap.height * 48.5 / 96);
        window.ocelliFirstFrame = bitmap.data[(row * bitmap.width + col) * 4];
      }
      return put.call(this, bitmap, x, y);
    };
    const screenDetails = window.getScreenDetails?.bind(window);
    if (screenDetails) {
      window.getScreenDetails = () => {
        if (!window.opener?.ocelliHoldPlacement) return screenDetails();
        return new Promise((resolve) => {
          window.ocelliResumePlacement = () => resolve(screenDetails());
        });
      };
    }
  });
  const link = page.getByRole("checkbox", { name: "Link viewer windows", exact: true });
  await link.check({ timeout: 4000 });
  const { child } = await popup(page, "Open viewer window", target, 1);
  await page.locator("#scrub").fill("0");
  await frame(child, 0);
  const forward = Number(await child.locator("#scrub").inputValue());
  await child.locator("#scrub").fill("1");
  await frame(page, 1);
  const reverse = Number(await page.locator("#scrub").inputValue());
  if (physical) {
    await child.keyboard.press("2");
  } else {
    let reached, release;
    const held = new Promise((resolve) => { reached = resolve; });
    const resume = new Promise((resolve) => { release = resolve; });
    const delay = async (route) => {
      const width = route.request().headers()["x-ocelli-window-width"];
      if (width && width !== "400") {
        reached(true);
        await resume;
      }
      await route.continue();
    };
    await page.route("**/preview", delay);
    try {
      await child.keyboard.press("2");
      await frame(child, 1, false, 236);
      const deadline = setTimeout(() => reached(false), 5000);
      try {
        assert.equal(await held, true, "the incoming preview is pending during layout change");
      } finally {
        clearTimeout(deadline);
      }
      await page.locator("#layout").click();
      await page.getByRole("menuitem", { name: "2 by 1" }).click();
      await frame(page, 1);
      await page.locator("#layout").click();
      await page.getByRole("menuitem", { name: "1 by 1" }).click();
      await page.locator("#ribbon-tab-compare").click();
      if (await page.locator("#display-panel").isHidden()) await page.locator("#display-controls").click();
    } finally {
      release();
      await page.unrouteAll({ behavior: "wait" });
    }
  }
  await frame(child, 1, false, 236);
  await frame(page, 1, false, 236);
  await child.keyboard.press("1");
  await frame(page, 1);
  if (!physical) {
    let observed;
    const refused = new Promise((resolve) => { observed = resolve; });
    const reject = async (route) => {
      if (route.request().headers()["x-ocelli-invert"] === "1") {
        await route.abort("failed");
        observed();
      } else await route.continue();
    };
    await child.route("**/preview", reject);
    await page.locator("#ribbon-tab-image").click();
    await page.locator("#invert").click();
    await frame(page, 1, true);
    const refusedPreview = setTimeout(() => observed(false), 5000);
    assert.notEqual(await refused, false, "receiver asked for the linked preview");
    clearTimeout(refusedPreview);
    await child.locator("#scrub").fill("0");
    await frame(child, 0);
    await child.unroute("**/preview", reject);
    await child.locator("#scrub").fill("1");
    await frame(child, 1);
    await page.locator("#ribbon-tab-compare").click();
    if (await page.locator("#display-panel").isHidden()) await page.locator("#display-controls").click();
  }
  await child.locator("#ribbon-tab-image").click();
  await child.locator("#invert").click();
  await frame(child, 1, true);
  await frame(page, 1, true);
  await child.close();
  const [reopened] = await Promise.all([
    page.waitForEvent("popup"),
    page.getByRole("button", { name: "Open viewer window", exact: true }).click(),
  ]);
  await frame(reopened, 1, true);
  assert.equal(await reopened.evaluate(() => window.ocelliFirstFrame), 127, "the first stack pixels use the linked seed");
  const reopenedFrame = Number(await reopened.locator("#scrub").inputValue());
  await reopened.locator("#ribbon-tab-image").click();
  await reopened.locator("#invert").click();
  await frame(page, 1);
  await reopened.locator("#source-synthetic").click();
  await frame(reopened, 0);
  await page.locator("#scrub").fill("0");
  await frame(page, 0);
  await page.locator("#scrub").fill("1");
  await frame(page, 1);
  await frame(reopened, 0);
  const replacedFrame = Number(await reopened.locator("#scrub").inputValue());
  await reopened.close();
  const { child: detached } = await popup(page, "Open viewer window", target, 1);
  await detached.keyboard.press("Shift+g");
  await detached.locator('.cell[data-cell="0"] .tiles').waitFor({ state: "visible" });
  await detached.keyboard.press("Shift+g");
  await frame(detached, 1);
  await detached.locator("#scrub").fill("0");
  await frame(detached, 0);
  await detached.locator("#ribbon-tab-compare").click();
  await detached.getByRole("button", { name: "Displays", exact: true }).click();
  assert.equal(await detached.getByRole("checkbox", { name: "Link viewer windows" }).isChecked(), false,
    "an unsupported cell retires its linked binding");
  await frame(page, 1);
  await detached.close();
  if (!physical) {
    await page.evaluate(() => { window.ocelliHoldPlacement = true; });
    const [delayed] = await Promise.all([
      page.waitForEvent("popup"),
      page.getByRole("button", { name: "Open viewer window", exact: true }).click(),
    ]);
    await delayed.waitForFunction(() => typeof window.ocelliResumePlacement === "function");
    await page.keyboard.press("Shift+g");
    await page.locator('.cell[data-cell="0"] .tiles').waitFor({ state: "visible" });
    await delayed.evaluate(() => window.ocelliResumePlacement());
    await delayed.waitForFunction(() =>
      document.getElementById("status").textContent === "The opener could not confirm placement of this viewer window.");
    assert.equal(await delayed.locator("#scrub").isDisabled(), true, "an unsupported opener cannot join the popup");
    await delayed.close();
    await page.evaluate(() => { window.ocelliHoldPlacement = false; });
    await page.keyboard.press("Shift+g");
    await frame(page, 1);
  }
  await link.uncheck();
  return { action, witness: { forward, reverse, reopenedFrame, replacedFrame, inverted: true, windowChanged: true } };
}

async function run() {
  const physical = process.argv.includes("--physical");
  const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  const binary = process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY ?? process.env.OCELLI_VIEWER_BINARY ??
    await ensureViewerBinary("release", true);
  const server = await startViewer(binary);
  let browser;
  try {
    let servedAssetsSha256;
    if (runId && !physical) {
      const assets = JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
      assert.match(assets["/lib/display-window.js"], /^[0-9a-f]{64}$/);
      servedAssetsSha256 = await observeServedAssets(server.url, assets);
    }
    const { chromium } = await loadPlaywright();
    browser = await chromium.launch({
      channel: physical ? "chrome" : "chromium",
      headless: !physical,
      args: ["--disable-gpu", "--disable-3d-apis", "--window-size=840,650"],
    });
    const context = await browser.newContext({ viewport: null });
    const page = await context.newPage();
    page.setDefaultTimeout(15000);
    const cdp = await context.newCDPSession(page);
    const origin = new URL(server.url).origin;
    await setPermission(cdp, origin, "denied");
    await page.goto(server.url);
    await displays(page);
    const detect = page.getByRole("button", { name: "Detect displays", exact: true });
    const open = page.getByRole("button", { name: "Open viewer window", exact: true });
    const select = page.getByLabel("Display", { exact: true });
    assert.equal(await open.isDisabled(), true, "opening a window needs a permitted live screen");
    await detect.click();
    await status(page, "Display permission was denied");
    const virtual = physical ? null : await cdp.send("Emulation.addScreen", {
      left: -1200, top: 100, width: 1200, height: 900, label: "Virtual secondary",
    });
    await setPermission(cdp, origin, "granted");
    const { screenInfos } = await cdp.send("Emulation.getScreenInfos");
    assert.ok(screenInfos.length >= 2, "Chrome must report at least two displays");
    const target = screenInfos.find((screen) => !screen.isPrimary);
    await page.locator("#source-synthetic").click();
    await frame(page, 0);
    await page.locator("#scrub").fill("1");
    await frame(page, 1);
    await detect.click();
    await status(page, screenInfos.length + " displays detected");
    assert.equal(await select.locator("option").count(), screenInfos.length);
    const option = await select.locator("option").evaluateAll((entries, label) =>
      entries.find((entry) => entry.textContent.startsWith(label))?.value, target.label);
    assert.ok(option, "the independently inventoried secondary display is selectable");
    await select.selectOption(option);
    if (!physical) {
      await page.evaluate(() => {
        const original = window.open;
        window.open = () => {
          window.open = original;
          return null;
        };
      });
      await open.click();
      await status(page, "The browser blocked the viewer window");
    }
    const action = await observeImagesControl(page, server.url, page, displayCase.control);
    const { child, childScreen: opened } = await popup(page, "Open viewer window", target, 1);
    const openedFrame = Number(await child.locator("#scrub").inputValue());
    await child.locator("#scrub").fill("0");
    await frame(child, 0);
    await frame(page, 1);
    await child.locator("#scrub").fill("1");
    await frame(child, 1);
    if (!physical) await shiftWindow(context, child, 24);
    const savedBounds = await windowBounds(child);
    await page.getByRole("button", { name: "Save display layout", exact: true }).click();
    await status(page, "Display layout saved");
    const savedText = await page.evaluate((key) => localStorage.getItem(key), STORAGE);
    const saved = JSON.parse(savedText);
    assert.deepEqual(Object.keys(saved).sort(), ["screens", "version", "windows"]);
    assert.equal(saved.windows.length, 1);
    const { left, top, width, height } = saved.windows[0];
    assert.deepEqual({ left, top, width, height }, savedBounds);
    if (!physical) {
      await shiftWindow(context, child, 24);
      await page.getByRole("button", { name: "Restore viewer window", exact: true }).click();
      await status(page, "Close the open viewer window before restoring its saved position and size.");
      await child.goto(new URL("/use", server.url).href);
      await page.getByRole("button", { name: "Save display layout", exact: true }).click();
      await status(page, "No viewer windows are in their selected display work areas");
      assert.equal(await page.evaluate((key) => localStorage.getItem(key), STORAGE), savedText);
      const replacement = await popup(page, "Open viewer window", target, 1);
      await replacement.child.close();
    }
    await child.close();
    await frame(page, 1);
    const linked = await linkedDisplay(page, target, server.url, physical);
    if (!physical) {
      const failedFrame = Buffer.from(await (await fetch(new URL("/synthetic/1", server.url))).arrayBuffer());
      const rejectSelected = async (route) => {
        const request = route.request();
        if (request.method() === "POST" && request.frame().page() !== page &&
            request.postDataBuffer()?.equals(failedFrame)) {
          await route.fulfill({ status: 503, body: "Synthetic selected frame refused." });
        } else {
          await route.continue();
        }
      };
      await context.route("**/file", rejectSelected);
      const [refused] = await Promise.all([page.waitForEvent("popup"), open.click()]);
      await refused.waitForFunction(() =>
        document.getElementById("status").textContent === "The selected local frame could not be opened in this viewer window.");
      assert.equal(await refused.locator("#scrub").isDisabled(), true, "no fallback frame was loaded");
      await refused.close();
      await context.unroute("**/file", rejectSelected);
    }
    await page.reload();
    await page.locator("#source-synthetic").click();
    await frame(page, 0);
    await displays(page);
    await detect.click();
    await status(page, screenInfos.length + " displays detected");
    await select.selectOption(option);
    const { child: restored, childScreen: restoredAt } = await popup(page, "Restore viewer window", target, 0);
    const restoredFrame = Number(await restored.locator("#scrub").inputValue());
    const restoredBounds = await windowBounds(restored);
    assert.deepEqual(restoredBounds, savedBounds, "the position and size saved from the child were restored");
    if (physical) {
      await restored.close();
    } else {
      await cdp.send("Emulation.removeScreen", { screenId: virtual.screenInfo.id });
      await status(page, "Display layout changed");
      assert.equal(await page.getByRole("button", { name: "Restore viewer window", exact: true }).isDisabled(), true);
      assert.equal(await page.evaluate((key) => localStorage.getItem(key), STORAGE), savedText);
      await page.close();
      await restored.locator("#scrub").fill("1");
      await frame(restored, 1);
      const survivingFrame = Number(await restored.locator("#scrub").inputValue());
      await restored.evaluate((key) => localStorage.setItem(key, "{"), STORAGE);
      await restored.close();
      const corrupt = await context.newPage();
      const corruptCdp = await context.newCDPSession(corrupt);
      await setPermission(corruptCdp, origin, "granted");
      await corrupt.goto(server.url);
      await displays(corrupt);
      await corrupt.getByRole("button", { name: "Detect displays", exact: true }).click();
      await status(corrupt, "The saved display layout could not be read");
      await corrupt.close();
      const unsupported = await context.newPage();
      await unsupported.addInitScript(() => Object.defineProperty(window, "getScreenDetails", { value: undefined }));
      await unsupported.goto(server.url);
      await displays(unsupported);
      await unsupported.getByRole("button", { name: "Detect displays", exact: true }).click();
      await status(unsupported, "Display placement is unavailable in this browser");
      await unsupported.close();
      if (runId) {
        const source = await readFile(binary);
        const identity = { runId, servedAssetsSha256, binarySha256: createHash("sha256").update(source).digest("hex") };
        console.log(receiptPrefix + JSON.stringify({
          ...identity, workflow: displayCase.workflow, action,
          witness: {
            screens: screenInfos.length, target: { left: target.left, top: target.top },
            opened, restoredAt, openedFrame, restoredFrame, survivingFrame, savedBounds, restoredBounds, refusedStaleLayout: true,
          },
        }));
        console.log(receiptPrefix + JSON.stringify({ ...identity, workflow: displayLinkCase.workflow, ...linked }));
      }
    }
    console.log(`F-136 ${physical ? "physical displays" : "virtual displays"}: permission, enumeration, opening, placement and restoration passed in Chromium ${browser.version()}.`);
    console.log(`F-137 linked window frame, window and polarity checks passed in Chromium ${browser.version()}.`);
  } finally {
    await browser?.close();
    stopByPid(server.pid);
  }
}

export function verifyDisplayWitness(witness, workflow = displayCase.workflow) {
  if (workflow === displayLinkCase.workflow) {
    assert.deepEqual(witness, { forward: 0, reverse: 1, reopenedFrame: 1, replacedFrame: 0, inverted: true, windowChanged: true });
    return;
  }
  assert(Number.isSafeInteger(witness?.screens) && witness.screens >= 2);
  assert(Number.isSafeInteger(witness.target?.left) && Number.isSafeInteger(witness.target?.top));
  assert.deepEqual(witness.opened, witness.target);
  assert.deepEqual(witness.restoredAt, witness.target);
  assert.deepEqual([witness.openedFrame, witness.restoredFrame, witness.survivingFrame], [1, 0, 1]);
  assert(Number.isSafeInteger(witness.savedBounds?.left) && Number.isSafeInteger(witness.savedBounds?.top) &&
    witness.savedBounds.width > 0 && witness.savedBounds.height > 0);
  assert.deepEqual(witness.restoredBounds, witness.savedBounds);
  assert.equal(witness.refusedStaleLayout, true);
}

export function normalizeDisplays(stdout, { before, after, status: exit, signal }) {
  assert.equal(exit, 0, "display browser proof failed");
  assert.equal(signal, null, "display browser proof was interrupted");
  assert.deepEqual(before, after, "display acquisition bindings changed");
  assert.equal(before.invocation, displayCase.invocation);
  assert.equal(before.script, displayCase.script);
  const packets = stdout.split(/\r?\n/u).filter((line) => line.startsWith(receiptPrefix));
  const definitions = [displayCase, displayLinkCase];
  assert.equal(packets.length, definitions.length);
  const viewerEvidence = packets.map((packet, index) => {
    const { workflow, action, witness, ...identity } = JSON.parse(packet.slice(receiptPrefix.length));
    const definition = definitions[index];
    assert.equal(workflow, definition.workflow);
    assert.deepEqual(identity, { runId: before.runId, binarySha256: before.binarySha256,
      servedAssetsSha256: before.servedAssetsSha256 });
    assert.deepEqual(action, { selector: definition.control, visible: true, enabled: true });
    verifyDisplayWitness(witness, workflow);
    return { workflow, case: definition.case, control: definition.control,
      invocation: definition.invocation, source: definition.source, providerScope: definition.providerScope,
      tree: before.tree, artifactDigest: before.artifactDigest, exit, outcome: "observed",
      visible: true, enabled: true, settled: true, forced: false, routeWitness: witness };
  });
  return { binding: { ...before }, viewerEvidence, scopedObservations: [] };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await run();
