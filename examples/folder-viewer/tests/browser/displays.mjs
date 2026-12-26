import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { once } from "node:events";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";
import { ensureViewerBinary, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { writeFolder } from "./link.mjs";
import { createRoomServer } from "../../../collaboration-server/rooms.mjs";

/* global displayBinding, localStorage, markChanged, sharedMarks */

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
export const displayReportCase = {
  ...displayCase, workflow: "display-screen-report", case: "local-display-screen-report", control: "#display-report",
};
export const displayAnnotationCase = {
  ...displayCase, workflow: "display-annotation-sharing", case: "local-linked-annotation-editing", control: "#share-annotations",
};
export const displayPresenceCase = {
  ...displayCase, workflow: "display-participant-follow", case: "local-linked-presence-follow", control: "#display-presence",
};
export const displayRoomCase = {
  ...displayCase, workflow: "remote-collaboration-room", case: "authenticated-remote-viewer-room", control: "#room-create",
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
  try {
    await frame(child, index);
  } catch (error) {
    throw new Error(`Popup stalled. Opener: ${await page.locator("#display-status").textContent()}. ` +
      `Child: ${await child.locator("#status").textContent()}`, { cause: error });
  }
  const childScreen = await child.evaluate(async () => {
    const { currentScreen } = await window.getScreenDetails();
    return { left: currentScreen.left, top: currentScreen.top };
  });
  assert.deepEqual(childScreen, { left: target.left, top: target.top }, "child occupies the requested display");
  await status(page, "Viewer window placed on");
  return { child, childScreen };
}

async function holdPresentationMessages(page) {
  await page.evaluate(() => {
    const send = window.BroadcastChannel.prototype.postMessage;
    const held = [];
    let blocking = true;
    let sent = 0;
    window.BroadcastChannel.prototype.postMessage = function (message) {
      if (this.name.startsWith("ocelli.display.") && message.kind === "state") {
        sent += 1;
        if (blocking) {
          held.push([this, message]);
          return;
        }
      }
      send.call(this, message);
    };
    window.ocelliPresentationMessages = held;
    window.ocelliReleasePresentation = () => {
      blocking = false;
      for (const [port, message] of held) send.call(port, message);
      return held.length;
    };
    window.ocelliStopPresentationObservation = () => {
      window.BroadcastChannel.prototype.postMessage = send;
      return sent;
    };
    window.ocelliInjectWrongSeries = () => {
      const [port, message] = held[0];
      const wrong = JSON.parse(message.state);
      wrong.selection.version.clock += 1000;
      wrong.selection.value.file = 0xffffffff;
      send.call(port, { ...message, state: JSON.stringify(wrong) });
    };
  });
}

async function observeAnnotationMessages(page) {
  await page.evaluate(() => {
    const send = window.BroadcastChannel.prototype.postMessage;
    const held = [];
    let blocking = false;
    let sent = 0;
    window.BroadcastChannel.prototype.postMessage = function (message) {
      if (this.name.startsWith("ocelli.annotations.") && message.kind === "operation") {
        sent += 1;
        if (blocking) {
          held.push([this, message]);
          return;
        }
      }
      send.call(this, message);
    };
    window.ocelliAnnotationWire = {
      hold() { blocking = true; },
      count() { return sent; },
      pending() { return { room: held[0][0].name, record: JSON.parse(held[0][1].operation) }; },
      release(barrier) {
        blocking = false;
        const length = held.length;
        const port = held[0]?.[0];
        for (const [port, message] of held.splice(0)) send.call(port, message);
        if (barrier && port) send.call(port, { barrier });
        return length;
      },
    };
  });
}

async function markText(page, text, point) {
  if (point) {
    await page.locator("#tool-text").click();
    const { x, y } = await page.evaluate((at) => imageToClient(activeViewport(), at), point);
    await page.mouse.click(x, y);
  } else {
    await page.locator("#marks .mark-main").filter({ hasText: text.from }).click();
    await page.locator("#edit-text").click();
  }
  const input = page.locator("#note");
  await input.fill(point ? text : text.to);
  await input.press("Enter");
}

async function waitForMarks(page, labels) {
  await page.waitForFunction((expected) => {
    const actual = Array.from(document.querySelectorAll("#marks .mark-main"), (node) => node.textContent).sort();
    return JSON.stringify(actual) === JSON.stringify(expected);
  }, labels.map((label) => "Text " + label).sort());
}

async function deliverDelayedAnnotation(sender, receiver) {
  const room = await sender.evaluate(() => window.ocelliAnnotationWire.pending().room);
  const barrier = "annotation-delivery";
  await receiver.evaluate(({ room, barrier }) => {
    const monitor = new window.BroadcastChannel(room);
    window.ocelliAnnotationBarrier = false;
    monitor.onmessage = ({ data }) => {
      if (data?.barrier !== barrier) return;
      window.ocelliAnnotationBarrier = true;
      monitor.close();
    };
  }, { room, barrier });
  assert.equal(await sender.evaluate((barrier) => window.ocelliAnnotationWire.release(barrier), barrier), 1);
  await receiver.waitForFunction(() => window.ocelliAnnotationBarrier);
}

async function sharedAnnotations(page, target, url) {
  const link = page.getByRole("checkbox", { name: "Link viewer windows", exact: true });
  if (await link.isHidden()) await displays(page);
  await link.check();
  const { child } = await popup(page, "Open viewer window", target, 1);
  const sharing = (viewer) => viewer.locator(displayAnnotationCase.control);
  const enable = async (viewer) => {
    await sharing(viewer).check();
    await viewer.getByRole("status").filter({ hasText: "New marks are shared." }).waitFor();
  };
  for (const viewer of [page, child]) {
    await viewer.locator("#sidebar-tab-annotations").click();
    assert.equal(await sharing(viewer).isChecked(), false);
    await observeAnnotationMessages(viewer);
  }
  const action = await observeImagesControl(page, url, page, displayAnnotationCase.control);
  await markText(page, "Private", { x: 25, y: 25 });
  await enable(page);
  await markText(page, "Shared first", { x: 65, y: 40 });
  await markText(page, { from: "Private", to: "Private edited" });
  await waitForMarks(child, []);
  assert.equal(await page.evaluate(() => window.ocelliAnnotationWire.count()), 1, "only the new mark went out");
  await enable(child);
  await waitForMarks(child, ["Shared first"]);
  await frame(child, 1);
  await child.locator("#scrub").fill("0");
  await frame(page, 0);
  await waitForMarks(page, []);
  await waitForMarks(child, []);
  await page.locator("#scrub").fill("1");
  await frame(child, 1);
  await waitForMarks(child, ["Shared first"]);

  const hold = (viewer) => viewer.evaluate(() => window.ocelliAnnotationWire.hold());
  const release = (viewer) => viewer.evaluate(() => window.ocelliAnnotationWire.release());
  await hold(page);
  await hold(child);
  await markText(page, "Opener mark", { x: 75, y: 65 });
  await markText(child, "Popup mark", { x: 40, y: 70 });
  await waitForMarks(page, ["Private edited", "Shared first", "Opener mark"]);
  await waitForMarks(child, ["Shared first", "Popup mark"]);
  assert.equal(await release(page), 1);
  assert.equal(await release(child), 1);
  await waitForMarks(page, ["Private edited", "Shared first", "Opener mark", "Popup mark"]);
  await waitForMarks(child, ["Shared first", "Opener mark", "Popup mark"]);

  await hold(page);
  await hold(child);
  await markText(page, { from: "Shared first", to: "Opener edit" });
  await markText(child, { from: "Shared first", to: "Popup edit" });
  const pending = (viewer) => viewer.evaluate(() => window.ocelliAnnotationWire.pending().record);
  const left = await pending(page);
  const right = await pending(child);
  assert.equal(left.id, right.id);
  assert.equal(left.clock, right.clock);
  const winningText = left.actor > right.actor ? "Opener edit" : "Popup edit";
  assert.equal(await release(page), 1);
  assert.equal(await release(child), 1);
  await waitForMarks(page, ["Private edited", winningText, "Opener mark", "Popup mark"]);
  await waitForMarks(child, [winningText, "Opener mark", "Popup mark"]);
  assert.equal(await page.evaluate(() => window.ocelliAnnotationWire.count()), 4, "incoming marks do not echo");
  assert.equal(await child.evaluate(() => window.ocelliAnnotationWire.count()), 2, "incoming marks do not echo");
  await page.locator("#undo-button").click();
  await waitForMarks(page, ["Private", winningText, "Opener mark", "Popup mark"]);
  await waitForMarks(child, [winningText, "Opener mark", "Popup mark"]);

  const [download] = await Promise.all([page.waitForEvent("download"), page.locator("#save-marks").click()]);
  await page.waitForFunction(() => document.getElementById("status").textContent.startsWith("Saved 1 mark "));
  await child.locator("#marks-file").setInputFiles({
    name: download.suggestedFilename(), mimeType: "application/dicom", buffer: await readFile(await download.path()),
  });
  await waitForMarks(child, ["Private", winningText, "Opener mark", "Popup mark"]);
  await markText(child, { from: "Private", to: "Imported private" });
  await waitForMarks(page, ["Private", winningText, "Opener mark", "Popup mark"]);
  assert.equal(await child.evaluate(() => window.ocelliAnnotationWire.count()), 2, "loaded marks and their edits stay private");

  await hold(page);
  await markText(page, { from: winningText, to: "Delayed edit" });
  await page.locator("#marks .mark-main").filter({ hasText: "Delayed edit" }).click();
  await page.locator("#edit-text").click();
  await page.locator("#note").fill("Stale draft");
  await child.locator("#marks .mark").filter({ hasText: winningText }).getByRole("button", { name: "Remove Text" }).click();
  await waitForMarks(page, ["Private", "Opener mark", "Popup mark"]);
  await page.locator("#note").waitFor({ state: "hidden" });
  assert.equal(await page.locator("#status").textContent(), "A linked viewer changed the mark you were editing.");
  await deliverDelayedAnnotation(page, child);
  await waitForMarks(child, ["Imported private", "Opener mark", "Popup mark"]);
  await sharing(child).uncheck();
  await waitForMarks(child, ["Imported private"]);
  await enable(child);
  await waitForMarks(child, ["Imported private", "Opener mark", "Popup mark"]);

  await hold(page);
  await markText(page, "Retired source", { x: 85, y: 50 });
  const { id, file } = await pending(page);
  await page.locator("#scrub").fill("0");
  await frame(child, 0);
  // Run the same source retirement entry as the file-change probe. The
  // second synthetic frame is a separate File that is now off screen.
  await child.evaluate((ordinal) => markChanged(displayBinding.files[ordinal]), file);
  await deliverDelayedAnnotation(page, child);
  assert.equal(await child.evaluate((uid) => sharedMarks.records.has(uid), id), false, "a retired frame refuses a late operation");
  await child.locator("#source-synthetic").click();
  await frame(child, 0);
  assert.equal(await sharing(child).isDisabled(), true);
  await waitForMarks(child, []);
  await child.close();
  if (await link.isHidden()) await displays(page);
  await link.uncheck();
  await page.locator("#scrub").fill("1");
  await frame(page, 1);
  await page.locator("#sidebar-tab-annotations").click();
  await waitForMarks(page, ["Private"]);
  return { action, witness: { private: "Private", converged: ["Opener mark", "Popup mark"], edit: winningText,
    retainedAfterDelayedEdit: ["Opener mark", "Popup mark"], sourceReplacement: [], optedOut: ["Imported private"],
    documentGroups: 1, refusedRetiredSource: true } };
}

async function presencePanel(page) {
  await page.locator("#ribbon-tab-compare").click();
  if (await page.locator("#presence-panel").isHidden()) await page.locator("#presence-controls").click();
}

async function presenceRoster(page, count) {
  await page.waitForFunction((expected) => document.querySelectorAll("#presence-list li").length === expected, count);
}

async function observePresenceWire(page) {
  await page.evaluate(() => {
    const send = window.BroadcastChannel.prototype.postMessage;
    window.BroadcastChannel.prototype.postMessage = function (message) {
      if (this.name.startsWith("ocelli.presence.") && message.kind === "state") {
        window.ocelliPresenceSnapshot = { room: this.name, message };
      }
      send.call(this, message);
    };
  });
}

async function replayPresence(page, packet) {
  await page.evaluate(({ room, message }) => {
    const channel = new window.BroadcastChannel(room);
    channel.postMessage(message);
    channel.close();
  }, packet);
}

async function displayPresence(page, primary, target, url) {
  const link = page.locator("#display-link");
  if (await link.isHidden()) await displays(page);
  await link.check();
  const { child } = await popup(page, "Open viewer window", target, 1);
  await displays(child);
  await child.getByRole("button", { name: "Detect displays", exact: true }).click();
  await status(child, "displays detected");
  const picker = child.getByLabel("Display", { exact: true });
  const primaryOption = await picker.locator("option").evaluateAll((entries) =>
    entries.find((entry) => entry.textContent.endsWith(" · Primary"))?.value);
  assert.ok(primaryOption, "the popup can place a third linked viewer on the primary display");
  await picker.selectOption(primaryOption);
  const { child: third } = await popup(child, "Open viewer window", primary, 1);

  for (const viewer of [page, child, third]) {
    await presencePanel(viewer);
    await observePresenceWire(viewer);
    assert.equal(await viewer.locator(displayPresenceCase.control).isChecked(), false);
  }
  const action = await observeImagesControl(page, url, page, displayPresenceCase.control);
  await page.locator(displayPresenceCase.control).check();
  await presenceRoster(page, 1);
  await child.locator(displayPresenceCase.control).check();
  await presenceRoster(page, 2);
  const followedId = await page.locator("#presence-follow option").nth(1).getAttribute("value");
  assert.ok(followedId);
  await third.locator(displayPresenceCase.control).check();
  for (const viewer of [page, child, third]) await presenceRoster(viewer, 3);

  const sender = await child.evaluate(() => imageToClient(activeViewport(), { x: 60, y: 34 }));
  await child.locator(PHOTO).dispatchEvent("pointermove", { clientX: sender.x, clientY: sender.y, pointerId: 1 });
  const marker = page.locator('.presence-cursors [data-participant="' + followedId + '"]');
  await marker.waitFor({ state: "visible" });
  const waitForCursor = () => page.waitForFunction((id) => {
    const node = document.querySelector('.presence-cursors [data-participant="' + id + '"]');
    if (!node) return false;
    const dot = node.querySelector("circle").getBoundingClientRect();
    const at = imageToClient(activeViewport(), { x: 60, y: 34 });
    return Math.abs(dot.x + dot.width / 2 - at.x) < 1 && Math.abs(dot.y + dot.height / 2 - at.y) < 1;
  }, followedId);
  await waitForCursor();

  const area = await page.locator(PHOTO).boundingBox();
  assert.ok(area);
  await page.locator(PHOTO).dispatchEvent("wheel", {
    deltaY: -10, ctrlKey: true, clientX: area.x + area.width / 3, clientY: area.y + area.height / 3,
  });
  const camera = () => page.evaluate(() => {
    const { zoomMode, scale, panX, panY, rotation, flipH, flipV } = activeViewport();
    return { zoomMode, scale, panX, panY, rotation, flipH, flipV };
  });
  const ownCamera = await camera();
  assert.equal(ownCamera.zoomMode, "free");
  await waitForCursor();
  await page.locator("#presence-follow").selectOption(followedId);

  // The other participant changes the room's frame. The followed viewer
  // receives the ordinary link but does not author a presence edit.
  await third.locator("#scrub").fill("0");
  await frame(child, 0);
  await page.waitForFunction(() => displayBinding.session.current().file !== displayBinding.lastPainted.file);
  await frame(page, 1);
  await marker.waitFor({ state: "hidden" });
  await page.locator("#presence-follow").selectOption("");
  await frame(page, 0);
  await page.locator("#presence-follow").selectOption(followedId);
  await frame(page, 1);

  const wrong = await child.evaluate(() => window.ocelliPresenceSnapshot);
  wrong.message.sequence += 1000;
  wrong.message.presentation.file = 0xffffffff;
  await replayPresence(third, wrong);
  await child.locator("#ribbon-tab-image").click();
  const rejectPreview = async (route) => {
    if (route.request().headers()["x-ocelli-invert"] === "1") {
      await route.fulfill({ status: 503, body: "Synthetic presence follow preview refused." });
    } else await route.continue();
  };
  await page.route("**/preview", rejectPreview);
  const refusal = page.waitForResponse((response) => new URL(response.url()).pathname === "/preview" && response.status() === 503);
  await child.locator("#invert").click();
  await refusal;
  await page.waitForFunction(() => !displayBinding.apply);
  await frame(page, 1);
  await page.unroute("**/preview", rejectPreview);
  await child.locator("#invert").click();
  await frame(page, 0);
  await child.locator("#invert").click();
  await frame(page, 0, true);
  assert.deepEqual(await camera(), ownCamera);
  assert.equal(await page.evaluate(() => window.ocelliPresenceSnapshot.message.presentation.invert), false,
    "following paints without advertising the selected participant's edit as the follower's own");

  const departed = await child.evaluate(() => window.ocelliPresenceSnapshot);
  await presencePanel(child);
  await child.locator(displayPresenceCase.control).uncheck();
  await presenceRoster(page, 2);
  assert.equal(await page.locator("#presence-follow").inputValue(), "");
  await replayPresence(third, departed);
  // A later message from the surviving peer supplies a delivery barrier.
  await page.evaluate(({ room, marker }) => {
    const channel = new window.BroadcastChannel(room);
    window.ocelliPresenceBarrier = false;
    channel.onmessage = ({ data }) => {
      if (data?.marker !== marker) return;
      window.ocelliPresenceBarrier = true;
      channel.close();
    };
  }, { room: departed.room, marker: "after-leave" });
  await replayPresence(third, { room: departed.room, message: { marker: "after-leave" } });
  await page.waitForFunction(() => window.ocelliPresenceBarrier);
  await presenceRoster(page, 2);
  assert.equal(await marker.count(), 0);

  await child.locator(displayPresenceCase.control).check();
  await presenceRoster(page, 3);
  assert.equal(await page.locator('#presence-follow option[value="' + followedId + '"]').count(), 0);
  assert.equal(await page.locator("#presence-follow").inputValue(), "");
  await child.locator("#source-synthetic").click();
  await frame(child, 0);
  assert.equal(await child.locator(displayPresenceCase.control).isDisabled(), true);
  await presenceRoster(page, 2);
  await child.close();
  await third.close();
  await presenceRoster(page, 1);
  if (await link.isHidden()) await displays(page);
  await link.uncheck();
  await page.locator("#source-synthetic").click();
  await frame(page, 0);
  await page.locator("#scrub").fill("1");
  await frame(page, 1);
  return { action, witness: { roster: [1, 2, 3], frameWithoutThirdPeer: 1, followedFrame: 0,
    followedInvert: true, localCamera: true, cursorAligned: true, afterLeave: 2, freshIdentity: true,
    sourceReplaced: true, refusedWrongSource: true, resumedRoomFrame: 0, recoveredPreview: true } };
}

async function roomPanel(page) {
  await page.locator("#ribbon-tab-compare").click();
  if (await page.locator("#room-panel").isHidden()) await page.locator("#room-controls").click();
}

async function roomStatus(page, phrase) {
  try {
    await page.waitForFunction((text) => document.getElementById("room-status").textContent.includes(text), phrase);
  } catch (cause) {
    throw new Error(`Expected room status "${phrase}", saw "${await page.locator("#room-status").textContent()}"`, { cause });
  }
}

async function localPort() {
  const socket = createServer();
  socket.listen(0, "127.0.0.1");
  await once(socket, "listening");
  const { port } = socket.address();
  socket.close();
  await once(socket, "close");
  return port;
}

async function remoteRoom(browser, binary, standaloneUrl) {
  const first = await browser.newContext();
  const second = await browser.newContext();
  const folder = await mkdtemp(join(tmpdir(), "ocelli-room-source-"));
  const renamed = await mkdtemp(join(tmpdir(), "ocelli-room-renamed-"));
  const viewerPort = await localPort();
  const origin = "http://127.0.0.1:" + viewerPort;
  let elapsed = 0;
  const rooms = createRoomServer({ origins: [origin], now: () => Date.now() + elapsed });
  rooms.listen(0, "127.0.0.1");
  await once(rooms, "listening");
  let hosted;
  try {
    const standalone = await first.newPage();
    standalone.setDefaultTimeout(15000);
    await standalone.goto(standaloneUrl);
    await standalone.locator("#source-synthetic").click();
    await frame(standalone, 0);
    await roomPanel(standalone);
    await roomStatus(standalone, "no remote collaboration service");
    assert.equal(await standalone.locator("#room-create").isDisabled(), true);
    await frame(standalone, 0);
    await standalone.close();

    const service = "http://127.0.0.1:" + rooms.address().port;
    hosted = await startViewer(binary, { OCELLI_PORT: String(viewerPort), OCELLI_COLLABORATION_ORIGIN: service });
    const host = await first.newPage();
    const guest = await second.newPage();
    for (const viewer of [host, guest]) {
      viewer.setDefaultTimeout(15000);
      await viewer.goto(hosted.url);
    }
    await host.locator("#source-synthetic").click();
    await frame(host, 0);
    await roomPanel(host);
    await roomStatus(host, "Open the same local stack");
    const action = await observeImagesControl(host, hosted.url, host, displayRoomCase.control);
    let releaseCreate;
    const heldCreate = new Promise((resolve) => { releaseCreate = resolve; });
    await host.route(service + "/create", async (route) => {
      await heldCreate;
      await route.continue();
    }, { times: 1 });
    await Promise.all([
      host.waitForRequest(service + "/create"),
      host.locator("#room-create").click(),
    ]);
    await host.locator("#scrub").fill("1");
    await frame(host, 1);
    releaseCreate();
    await roomStatus(host, "can be used once");
    const roomCode = () => host.locator("#room-share input").inputValue();
    const joinRoom = async (code) => {
      await roomPanel(guest);
      await guest.locator("#room-code").fill(code);
      await guest.locator("#room-join").click();
    };

    writeFolder(folder, { tiedInstances: true });
    await guest.locator("#folder").setInputFiles(folder);
    await guest.waitForFunction(() => Boolean(activeViewport()?.paintedImage));
    await joinRoom(await roomCode());
    await roomStatus(guest, "rejected the source");
    assert.equal(await guest.locator("#room-leave").isHidden(), true);
    await guest.locator("#source-synthetic").click();
    await frame(guest, 0);
    await joinRoom(await roomCode());
    await roomStatus(guest, "Remote collaboration is connected");
    await frame(guest, 1);

    for (const viewer of [host, guest]) {
      await viewer.locator("#sidebar-tab-annotations").click();
      await viewer.locator("#share-annotations").check();
      await presencePanel(viewer);
      await viewer.locator("#display-presence").check();
    }
    await presenceRoster(host, 2);
    await presenceRoster(guest, 2);
    await markText(host, "Remote mark", { x: 67, y: 55 });
    await waitForMarks(guest, ["Remote mark"]);
    const at = await host.evaluate(() => imageToClient(activeViewport(), { x: 65, y: 40 }));
    await host.locator(PHOTO).dispatchEvent("pointermove", { clientX: at.x, clientY: at.y, pointerId: 1 });
    await guest.locator(".presence-cursors circle").waitFor({ state: "visible" });
    const oldHost = await guest.locator("#presence-follow option").nth(1).getAttribute("value");
    await guest.locator("#presence-follow").selectOption(oldHost);
    await host.locator("#display-presence").uncheck();
    await guest.waitForFunction(() => document.getElementById("presence-follow").value === "" &&
      document.querySelectorAll("#presence-list li").length === 1, null, { timeout: 5000 });
    await host.locator("#display-presence").check();
    await presenceRoster(guest, 2);
    assert.notEqual(await guest.locator("#presence-follow option").nth(1).getAttribute("value"), oldHost);
    await host.locator("#ribbon-tab-image").click();
    await host.locator("#invert").click();
    await frame(guest, 1, true);

    await roomPanel(guest);
    await guest.locator("#room-leave").click();
    await roomStatus(guest, "Remote collaboration ended");
    await waitForMarks(guest, []);
    await frame(guest, 1, true);
    await host.locator("#scrub").fill("2");
    await frame(host, 2, true);
    await markText(host, "Added during absence", { x: 58, y: 44 });
    await roomPanel(host);
    await host.locator("#room-invite").click();
    await host.locator("#room-invite").waitFor({ state: "visible" });
    await host.waitForFunction(() => !document.getElementById("room-invite").disabled);
    await joinRoom(await roomCode());
    await roomStatus(guest, "Remote collaboration is connected");
    await frame(guest, 2, true);
    assert.equal(await guest.locator("#display-presence").isChecked(), false);
    assert.equal(await guest.locator("#share-annotations").isChecked(), false);
    await guest.locator("#sidebar-tab-annotations").click();
    await guest.locator("#share-annotations").check();
    await waitForMarks(guest, ["Added during absence"]);

    await guest.route(service + "/exchange", (route) => route.abort("internetdisconnected"));
    await guest.waitForFunction(() => document.getElementById("room-leave").hidden);
    await frame(guest, 2, true);
    await guest.unroute(service + "/exchange");
    assert.equal(await host.locator("#room-leave").isHidden(), false);
    await host.locator("#room-invite").click();
    await host.waitForFunction(() => !document.getElementById("room-invite").disabled);
    await joinRoom(await roomCode());
    await roomStatus(guest, "Remote collaboration is connected");
    elapsed += 31_000;
    await roomStatus(guest, "membership has expired");
    await roomStatus(host, "membership has expired");
    await frame(guest, 2, true);

    writeFolder(renamed, { tiedInstances: true, reverseNames: true });
    await writeFile(join(renamed, "workspace-notes.txt"), "Synthetic sidecar for source admission.");
    await host.locator("#folder").setInputFiles(folder);
    await guest.locator("#folder").setInputFiles(renamed);
    await host.waitForFunction(() => activeViewport()?.paintedImage?.file.name === "s1-0.dcm");
    await guest.waitForFunction(() => activeViewport()?.paintedImage?.file.name === "s1-0.dcm");
    await roomPanel(host);
    await host.locator("#room-create").click();
    await roomStatus(host, "can be used once");
    await joinRoom(await roomCode());
    await roomStatus(guest, "Remote collaboration is connected");
    await guest.waitForFunction(() => activeViewport()?.paintedImage?.file.name === "s1-3.dcm");
    await guest.locator("#source-synthetic").click();
    await guest.waitForFunction(() => document.getElementById("room-leave").hidden);
    await frame(guest, 0);
    return { action, witness: { independentContexts: 2, standaloneFrame: 0, joinedFrame: 1,
      inverted: true, mark: "Remote mark", cursor: true, roster: 2,
      wrongSourceRefused: true, leftFrame: 1, rejoinedFrame: 2, expiredFrame: 2,
      droppedGuest: true, renamedSource: true, replacedSource: true, remoteOptOut: true,
      replayedMark: "Added during absence" } };
  } finally {
    await Promise.all([first.close(), second.close()]);
    if (hosted) await stopByPid(hosted.pid);
    rooms.close();
    await rm(folder, { recursive: true, force: true });
    await rm(renamed, { recursive: true, force: true });
  }
}

async function refuseMovedLinkedRestore(page) {
  const pattern = "**/lib/ocelli-presentation/ocelli_wasm.js";
  let release;
  const held = new Promise((resolve) => { release = resolve; });
  const delay = async (route) => {
    await held;
    await route.continue();
  };
  await page.route(pattern, delay);
  try {
    const [child] = await Promise.all([
      page.waitForEvent("popup"), page.waitForRequest((request) => request.url().endsWith("/ocelli-presentation/ocelli_wasm.js")),
      page.getByRole("button", { name: "Restore viewer window", exact: true }).click(),
    ]);
    await shiftWindow(page.context(), child, 18);
    release();
    await child.waitForFunction(() =>
      document.getElementById("status").textContent === "The opener could not confirm placement of this viewer window.");
    assert.equal(await child.locator("#scrub").isDisabled(), true);
    await child.close();
  } finally {
    release();
    await page.unroute(pattern, delay);
  }
}

async function cameraAcrossSeries(page) {
  const folder = await mkdtemp(join(tmpdir(), "ocelli-linked-camera-"));
  const waitForSeries = (peer, prefix) => peer.waitForFunction((name) =>
    activeViewport()?.paintedFile?.name.startsWith(name), prefix);
  let child;
  try {
    writeFolder(folder);
    await page.locator("#folder").setInputFiles(folder);
    await waitForSeries(page, "s1-");
    await page.getByRole("checkbox", { name: "Link viewer windows", exact: true }).check();
    [child] = await Promise.all([
      page.waitForEvent("popup"),
      page.getByRole("button", { name: "Open viewer window", exact: true }).click(),
    ]);
    await waitForSeries(child, "s1-");
    const point = await child.locator(PHOTO).boundingBox();
    assert.ok(point);
    await child.locator(PHOTO).dispatchEvent("wheel", {
      deltaY: -10, ctrlKey: true, clientX: point.x + point.width / 3, clientY: point.y + point.height / 3,
    });
    const camera = (peer) => peer.evaluate(() => {
      const { zoomMode, scale, panX, panY } = activeViewport();
      return { zoomMode, scale, panX, panY };
    });
    const before = await camera(child);
    assert.equal(before.zoomMode, "free");
    assert.notEqual(before.panX, 0);
    await page.locator("#series-list button", { hasText: "#3" }).click();
    await waitForSeries(child, "s3-");
    assert.deepEqual(await camera(child), before);
  } finally {
    await child?.close();
    await rm(folder, { recursive: true, force: true });
  }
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
  if (!physical) await refuseMovedLinkedRestore(page);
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
  let concurrentPresentation = false;
  let independentCamera = false;
  if (!physical) {
    await page.locator("#scrub").fill("0");
    await frame(child, 0);
    await Promise.all([holdPresentationMessages(page), holdPresentationMessages(child)]);
    await page.locator("#scrub").fill("1");
    await frame(page, 1);
    await child.keyboard.press("2");
    // Wait for a committed message from each actual window before either
    // receives the other's update. The first frame's watched pixel is air.
    for (const peer of [page, child]) {
      await peer.waitForFunction(() => window.ocelliPresentationMessages.length === 1);
    }
    await page.evaluate(() => window.ocelliInjectWrongSeries());
    const released = await Promise.all([page, child].map((peer) =>
      peer.evaluate(() => window.ocelliReleasePresentation())));
    assert.deepEqual(released, [1, 1]);
    await frame(child, 1, false, 236);
    await frame(page, 1, false, 236);
    const sent = await Promise.all([page, child].map((peer) =>
      peer.evaluate(() => window.ocelliStopPresentationObservation())));
    assert.deepEqual(sent, [1, 1], "both peer paints complete without publishing an echo");
    concurrentPresentation = true;
    await child.locator("#ribbon-tab-image").click();
    await child.locator("#flip-h").click();
    assert.equal(await child.locator("#flip-h.active").count(), 1);
    assert.equal(await page.locator("#flip-h.active").count(), 0);
    await child.locator("#flip-h").click();
    independentCamera = true;
    await child.keyboard.press("1");
    await frame(page, 1);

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
    await frame(child, 1, true);
    await child.locator("#ribbon-tab-image").click();
    await child.locator("#invert").click();
    await frame(page, 1);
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
  if (!physical) {
    await cameraAcrossSeries(page);
    await page.locator("#source-synthetic").click();
    await frame(page, 0);
    await page.locator("#scrub").fill("1");
    await frame(page, 1);
  }
  return { action, witness: { forward, reverse, reopenedFrame, replacedFrame, inverted: true, windowChanged: true, concurrentPresentation, independentCamera, cameraAcrossSeries: !physical, refusedMovedRestore: !physical } };
}

async function enableDisplayReport(page) {
  await page.evaluate(() => {
    window.ocelliReportProbeCalls = 0;
    window.ocelliReportScreenListeners = [];
    const prototype = window.EventTarget.prototype;
    const add = prototype.addEventListener;
    const remove = prototype.removeEventListener;
    prototype.addEventListener = function (type, listener, options) {
      if (type === "change" && this instanceof window.Screen && "label" in this) {
        window.ocelliReportScreenListeners.push(["add", this.left, this.top]);
      }
      return add.call(this, type, listener, options);
    };
    prototype.removeEventListener = function (type, listener, options) {
      if (type === "change" && this instanceof window.Screen && "label" in this) {
        window.ocelliReportScreenListeners.push(["remove", this.left, this.top]);
      }
      return remove.call(this, type, listener, options);
    };
    const details = window.getScreenDetails?.bind(window);
    window.ocelliReportBrowserDetails = details;
    if (details) window.getScreenDetails = () => {
      window.ocelliReportProbeCalls += 1;
      return details();
    };
  });
  await page.locator("#ribbon-tab-inspect").click();
  await page.getByRole("button", { name: "Display capabilities", exact: true }).click();
  assert.equal(await page.locator("#display-report-facts").isHidden(), true,
    "opening Inspect does not request access to displays");
  assert.equal(await page.locator("#display-report-status").textContent(), "");
  assert.equal(await page.evaluate(() => window.ocelliReportProbeCalls), 0);
  return page.getByRole("button", { name: "Detect current display", exact: true });
}

async function screenFacts(page, screen) {
  // The native inventory can expose a deeper framebuffer than Screen.colorDepth
  // exposes to a web page. Use that web API for depth and CDP for the other facts.
  const depth = await page.evaluate(async ({ left, top }) => {
    const { screens } = await window.ocelliReportBrowserDetails();
    return screens.find((current) => current.left === left && current.top === top)?.colorDepth;
  }, { left: screen.left, top: screen.top });
  assert.ok(Number.isSafeInteger(depth) && depth > 0, "Chrome reports a colour depth");
  return [
    screen.label || "Unavailable", screen.width + " × " + screen.height,
    String(screen.devicePixelRatio), String(depth), screen.isExtended ? "Yes" : "No",
  ];
}

async function observedDisplayReport(page, expected) {
  await page.waitForFunction((facts) => {
    const report = document.getElementById("display-report-facts");
    return !report.hidden &&
      [...report.querySelectorAll("dd")].map((row) => row.textContent).join("\n") === facts.join("\n");
  }, expected);
  const limit = await page.locator("#display-report-part14").textContent();
  assert.match(limit, /DICOM Part 14: Unassessed/);
  assert.match(limit, /luminance measurements.*external instrument/iu);
  return page.locator("#display-report-facts dd").allTextContents();
}

async function displayReport(context, cdp, page, child, screenInfos, target, physical, url) {
  const action = await observeImagesControl(page, url, page, displayReportCase.control);
  const childCdp = await context.newCDPSession(child);
  const origin = new URL(url).origin;
  const parentBounds = await windowBounds(page);
  const parentScreen = screenInfos.find((screen) => parentBounds.left >= screen.left &&
    parentBounds.left < screen.left + screen.width && parentBounds.top >= screen.top &&
    parentBounds.top < screen.top + screen.height);
  assert.ok(parentScreen && parentScreen.id !== target.id, "the readers occupy different screens");
  const detectParent = await enableDisplayReport(page);
  const detectChild = await enableDisplayReport(child);
  if (!physical) {
    await setPermission(cdp, origin, "denied");
    await detectParent.click();
    await page.getByRole("status").filter({ hasText: "Display permission was denied or revoked" }).waitFor();
    assert.equal(await page.locator("#display-report-facts").isHidden(), true);
    await setPermission(cdp, origin, "granted");
  }
  await detectParent.click();
  await detectChild.click();
  const primary = await screenFacts(page, parentScreen);
  const secondary = await screenFacts(child, target);
  const opener = await observedDisplayReport(page, primary);
  const detached = await observedDisplayReport(child, secondary);
  assert.equal(await child.evaluate(() => window.ocelliReportProbeCalls), 1);
  assert.equal(await page.evaluate(() => window.ocelliReportProbeCalls), physical ? 1 : 2);

  if (!physical) {
    const { screenInfo: changed } = await childCdp.send("Emulation.updateScreen", {
      screenId: target.id, label: "Renamed virtual display", colorDepth: 30, devicePixelRatio: 2,
    });
    const changedFacts = await screenFacts(child, changed);
    assert.notDeepEqual(changedFacts, secondary);
    await observedDisplayReport(child, changedFacts);
    await observedDisplayReport(page, primary);
  }

  const { windowId } = await childCdp.send("Browser.getWindowForTarget");
  await childCdp.send("Browser.setWindowBounds", { windowId, bounds: {
    left: parentScreen.availLeft + 16, top: parentScreen.availTop + 16,
  } });
  const moved = await observedDisplayReport(child, primary);
  const screenListeners = await child.evaluate(() => window.ocelliReportScreenListeners);
  assert.deepEqual(screenListeners, [
    ["add", target.left, target.top],
    ["remove", target.left, target.top],
    ["add", parentScreen.left, parentScreen.top],
  ], "the concrete property observer follows the viewer to its new screen");
  if (!physical) {
    await setPermission(cdp, origin, "denied");
    for (const viewer of [page, child]) {
      const report = viewer.locator("#display-report-facts");
      await viewer.getByRole("status").filter({ hasText: "Display permission was denied or revoked" }).waitFor();
      assert.equal(await report.isHidden(), true);
      assert.deepEqual(await report.locator("dd").allTextContents(), ["", "", "", "", ""]);
    }
    await setPermission(cdp, origin, "granted");
    await child.evaluate(() => {
      const query = window.navigator.permissions.query.bind(window.navigator.permissions);
      window.navigator.permissions.query = async (descriptor) => {
        const permission = await query(descriptor);
        const listen = permission.addEventListener.bind(permission);
        permission.addEventListener = (type, callback) => {
          listen(type, callback);
          if (type === "change") window.ocelliReportWatching = true;
        };
        return permission;
      };
      const details = window.getScreenDetails.bind(window);
      window.getScreenDetails = async () => {
        const snapshot = await details();
        await new Promise((resolve) => { window.ocelliCompleteReport = resolve; });
        return snapshot;
      };
    });
    await detectChild.click();
    await child.waitForFunction(() => window.ocelliReportWatching && typeof window.ocelliCompleteReport === "function");
    await setPermission(cdp, origin, "denied");
    await child.getByRole("status").filter({ hasText: "Display permission was denied or revoked" }).waitFor();
    await setPermission(cdp, origin, "granted");
    await child.evaluate(async () => {
      window.ocelliCompleteReport();
      await new Promise((resolve) => window.requestAnimationFrame(resolve));
    });
    assert.equal(await child.locator("#display-report-facts").isHidden(), true,
      "a permission change retires the still-pending browser response");

    await child.evaluate(() => {
      window.getScreenDetails = window.ocelliReportBrowserDetails;
      window.navigator.permissions.query = async () => { throw new Error("Synthetic permission status refusal"); };
    });
    await detectChild.click();
    await child.getByRole("status").filter({ hasText: "Display permission status is unavailable" }).waitFor();
    assert.equal(await child.locator("#display-report-facts").isHidden(), true,
      "facts require a working permission observer");
    await cdp.send("Emulation.updateScreen", {
      screenId: target.id, label: target.label, colorDepth: target.colorDepth, devicePixelRatio: target.devicePixelRatio,
    });
  }
  await childCdp.detach();
  return { action, witness: { opener, detached, moved, primary, secondary, revoked: !physical, part14: "unassessed" } };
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
    const annotations = await sharedAnnotations(page, target, server.url);
    const presence = await displayPresence(page, screenInfos.find((screen) => screen.isPrimary), target, server.url);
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
    const { child: reported } = await popup(page, "Open viewer window", target, 1);
    const report = await displayReport(context, cdp, page, reported, screenInfos, target, physical, server.url);
    await reported.close();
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
      const { screenInfos: remaining } = await cdp.send("Emulation.getScreenInfos");
      assert.equal(remaining.length, 1);
      const detectSingle = await enableDisplayReport(restored);
      await detectSingle.click();
      report.witness.single = await observedDisplayReport(restored, await screenFacts(restored, remaining[0]));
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
      const unsupportedReport = await enableDisplayReport(unsupported);
      await unsupportedReport.click();
      await unsupported.getByRole("status").filter({ hasText: "Display capabilities are unavailable" }).waitFor();
      assert.equal(await unsupported.locator("#display-report-facts").isHidden(), true);
      await unsupported.close();
      const room = await remoteRoom(browser, binary, server.url);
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
        console.log(receiptPrefix + JSON.stringify({ ...identity, workflow: displayReportCase.workflow, ...report }));
        console.log(receiptPrefix + JSON.stringify({ ...identity, workflow: displayAnnotationCase.workflow, ...annotations }));
        console.log(receiptPrefix + JSON.stringify({ ...identity, workflow: displayPresenceCase.workflow, ...presence }));
        console.log(receiptPrefix + JSON.stringify({ ...identity, workflow: displayRoomCase.workflow, ...room }));
      }
    }
    console.log(`F-136 ${physical ? "physical displays" : "virtual displays"}: permission, enumeration, opening, placement and restoration passed in Chromium ${browser.version()}.`);
    console.log(`F-138 current-screen report and movement passed in Chromium ${browser.version()}.`);
    console.log(`F-137 linked window frame, window and polarity checks passed in Chromium ${browser.version()}.`);
    console.log(`F-155 annotation privacy, merge, removal and room checks passed in Chromium ${browser.version()}.`);
    console.log(`F-156 participant, cursor and Follow checks passed in Chromium ${browser.version()}.`);
    if (!physical) console.log(`F-157 remote collaboration passed in independent Chromium ${browser.version()} contexts.`);
  } finally {
    await browser?.close();
    stopByPid(server.pid);
  }
}

export function verifyDisplayWitness(witness, workflow = displayCase.workflow) {
  if (workflow === displayRoomCase.workflow) {
    assert.deepEqual(witness, { independentContexts: 2, standaloneFrame: 0, joinedFrame: 1,
      inverted: true, mark: "Remote mark", cursor: true, roster: 2,
      wrongSourceRefused: true, leftFrame: 1, rejoinedFrame: 2, expiredFrame: 2,
      droppedGuest: true, renamedSource: true, replacedSource: true, remoteOptOut: true,
      replayedMark: "Added during absence" });
    return;
  }
  if (workflow === displayPresenceCase.workflow) {
    assert.deepEqual(witness, { roster: [1, 2, 3], frameWithoutThirdPeer: 1, followedFrame: 0,
      followedInvert: true, localCamera: true, cursorAligned: true, afterLeave: 2, freshIdentity: true,
      sourceReplaced: true, refusedWrongSource: true, resumedRoomFrame: 0, recoveredPreview: true });
    return;
  }
  if (workflow === displayAnnotationCase.workflow) {
    assert.ok(["Opener edit", "Popup edit"].includes(witness.edit));
    assert.deepEqual(witness, { private: "Private", converged: ["Opener mark", "Popup mark"], edit: witness.edit,
      retainedAfterDelayedEdit: ["Opener mark", "Popup mark"], sourceReplacement: [], optedOut: ["Imported private"],
      documentGroups: 1, refusedRetiredSource: true });
    return;
  }
  if (workflow === displayLinkCase.workflow) {
    assert.deepEqual(witness, { forward: 0, reverse: 1, reopenedFrame: 1, replacedFrame: 0, inverted: true, windowChanged: true, concurrentPresentation: true, independentCamera: true, cameraAcrossSeries: true, refusedMovedRestore: true });
    return;
  }
  if (workflow === displayReportCase.workflow) {
    assert.equal(witness.primary.length, 5);
    assert.equal(witness.secondary.length, 5);
    assert.deepEqual(witness.opener, witness.primary);
    assert.deepEqual(witness.detached, witness.secondary);
    assert.deepEqual(witness.moved, witness.primary);
    assert.notDeepEqual(witness.primary, witness.secondary);
    assert.equal(witness.primary[4], "Yes");
    assert.equal(witness.secondary[4], "Yes");
    assert.deepEqual(witness.single, [...witness.primary.slice(0, 4), "No"]);
    assert.equal(witness.revoked, true);
    assert.equal(witness.part14, "unassessed");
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
  const definitions = [displayCase, displayLinkCase, displayReportCase, displayAnnotationCase, displayPresenceCase, displayRoomCase];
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
