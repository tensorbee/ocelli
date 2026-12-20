// F-332 focused browser case. The Playback ribbon's File timing and Custom
// FPS controls, the scrubber and counter, Space, the rate slider's own arrow
// keys, a mode switch during cine and from the Compare layout, the reload
// rule, the disabled File timing on a stack with no same-file Frame Time, and
// the waveform refusal.
//
// The fixture is two synthetic multi-frame MR files in one series, written by
// `timing-fixture.mjs` into a temporary folder and removed afterwards. The
// first file holds four frames at Frame Time 40 ms, the second four at 50 ms,
// and the second sits at z = 1, so a step inside a file is same-file and the
// step from the first file's last frame to the second file's first is
// cross-file. The waveform is the F-288 synthetic ECG record. No patient
// attributes and no corpus bytes are read.
//
// The same local assertions run inside the gated `preferences.mjs` entry.
// This script is the focused direct run. With OCELLI_F262_EQUIPPED=1 it uses
// the installed Chrome stable and refuses a version other than the approved
// OCELLI_F262_CHROME_VERSION. The viewer is started with OCELLI_PORT=0 and
// stopped by its PID.

/* global playing, playToken, timingMode */

import { viewerAction } from "./viewer-tool.mjs";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { ensureViewerBinary, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { writeTimingFolder } from "./timing-fixture.mjs";
import { traceWaveform } from "./waveform-records.mjs";

const APPROVED_CHROME = "159.0.8154.112";
const WAVEFORM_REFUSAL = "Not available on a waveform.";

async function openFolder(page, folder) {
  await page.locator("#folder").setInputFiles(folder);
  await page.waitForFunction(() => (document.getElementById("status").textContent || "").includes("series."), null, { timeout: 15000 });
  await page.waitForFunction(() => viewports.some((vp) => vp.paintedImage), null, { timeout: 15000 });
  await page.waitForTimeout(400);
}

async function openSynthetic(page) {
  await page.locator("#source-synthetic").click();
  await page.waitForFunction((expected) => (document.getElementById("status").textContent || "").includes(expected), "Synthetic study", { timeout: 15000 });
  await page.waitForFunction(() => viewports.some((vp) => vp.paintedImage), null, { timeout: 15000 });
  await page.waitForTimeout(400);
}

async function openWaveform(page, folder) {
  await page.locator("#folder").setInputFiles(folder);
  await page.waitForFunction(() => (document.getElementById("status").textContent || "").includes("series."), null, { timeout: 15000 });
  await page.locator("#series-list button", { hasText: "Trace synthetic" }).click();
  await page.waitForFunction(() => activeViewport()?.signalDisplayed === true, null, { timeout: 15000 });
  await page.waitForTimeout(300);
}

async function timing(page) {
  return page.evaluate(() => ({
    mode: timingMode,
    fileVisible: Boolean(document.getElementById("timing-file").offsetParent),
    fileDisabled: document.getElementById("timing-file").disabled,
    filePressed: document.getElementById("timing-file").getAttribute("aria-pressed"),
    customPressed: document.getElementById("timing-custom").getAttribute("aria-pressed"),
    fpsDisabled: document.getElementById("fps").disabled,
    fpsValue: document.getElementById("fps").value,
    line: document.getElementById("cine-line").textContent,
    scrubVisible: Boolean(document.getElementById("scrub").offsetParent),
    counter: document.getElementById("counter").textContent,
    index: activeViewport().viewIndex,
  }));
}

async function setRate(page, value) {
  await page.locator("#fps").evaluate((el, v) => {
    el.value = String(v);
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  }, value);
}

async function storedRate(page) {
  return page.evaluate(() => ({
    document: document.defaultView.localStorage.getItem("ocelli.prefs"),
    legacy: document.defaultView.localStorage.getItem("ocelli.fps"),
  }));
}

async function paintedState(page) {
  return page.evaluate(() => {
    const vp = activeViewport();
    const painted = vp.paintedImage;
    return {
      index: vp.viewIndex,
      painted: Boolean(painted),
      file: painted?.file?.name ?? "",
      sop: painted?.info?.sopInstanceUid ?? "",
      frame: painted?.frame ?? -1,
      counter: document.getElementById("counter").textContent,
      value: Number(document.getElementById("scrub").value),
      scrubVisible: Boolean(document.getElementById("scrub").offsetParent),
    };
  });
}

async function waitPainted(page, index, sop, frame) {
  await page.waitForFunction(([expectedIndex, expectedSop, expectedFrame]) => {
    const vp = activeViewport();
    const painted = vp.paintedImage;
    return Boolean(painted) && vp.viewIndex === expectedIndex
      && Number(document.getElementById("scrub").value) === expectedIndex
      && painted.info?.sopInstanceUid === expectedSop && painted.frame === expectedFrame;
  }, [index, sop, frame], { timeout: 5000 });
}

async function pointerScrub(page, fraction) {
  const box = await page.locator("#scrub").boundingBox();
  assert.ok(box && box.width > 0, "the scrubber is not visible");
  await page.mouse.click(box.x + box.width * fraction, box.y + box.height / 2);
  await page.waitForFunction(() => {
    const vp = activeViewport();
    const value = Number(document.getElementById("scrub").value);
    const painted = vp.paintedImage;
    return Boolean(painted) && vp.viewIndex === value && painted.frame === value % 4;
  }, null, { timeout: 5000 });
}

async function main() {
  const { chromium } = await loadPlaywright();
  const binary = await ensureViewerBinary("release", true);
  const root = mkdtempSync(join(tmpdir(), "ocelli-f332-"));
  const timingFolder = writeTimingFolder(root);
  const waveformFolder = join(root, "waveform");
  mkdirSync(waveformFolder);
  writeFileSync(join(waveformFolder, "synthetic-ecg.dcm"), traceWaveform());
  const server = await startViewer(binary);
  const equipped = process.env.OCELLI_F262_EQUIPPED === "1";
  const approved = process.env.OCELLI_F262_CHROME_VERSION || APPROVED_CHROME;
  const browser = await chromium.launch({ headless: true, ...(equipped ? { channel: "chrome" } : {}) });
  try {
    if (equipped) {
      assert.equal(browser.version(), approved, "Chrome stable differs from the approved version");
      console.log(`Chrome ${browser.version()}`);
    }
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await page.goto(server.url);
    await openFolder(page, timingFolder);
    await page.locator("#ribbon-tab-playback").click();

    // AC1 and AC2. A same-file Frame Time is offered and File timing is the
    // default. The slider is disabled and the line names the file's rate.
    const offered = await timing(page);
    assert.equal(offered.fileVisible, true, "File timing is not visible");
    assert.equal(offered.fileDisabled, false, "File timing is disabled on a same-file Frame Time");
    assert.equal(offered.filePressed, "true", "File timing is not the default mode");
    assert.equal(offered.customPressed, "false", "Custom FPS is active beside File timing");
    assert.equal(offered.fpsDisabled, true, "the slider is enabled while File timing is active");
    assert.match(offered.line, /Frame Time 40 ms/, "the line does not name the file's Frame Time");
    assert.equal(offered.scrubVisible, true, "the scrubber left the image");

    // AC3. An explicit Custom FPS selection enables the slider, names it and
    // stores the rate under the document and the legacy key.
    await page.locator("#timing-custom").click();
    await page.waitForFunction(() => document.getElementById("timing-custom").getAttribute("aria-pressed") === "true");
    const custom = await timing(page);
    assert.equal(custom.filePressed, "false", "File timing stayed active after Custom FPS");
    assert.equal(custom.customPressed, "true", "Custom FPS did not become active");
    assert.equal(custom.fpsDisabled, false, "the slider stayed disabled in Custom FPS");
    assert.match(custom.line, /slider/, "the line does not name the slider in Custom FPS");
    await setRate(page, 20);
    const stored = await storedRate(page);
    assert.match(stored.document ?? "", /"cineFps":20/, "the document did not store the custom rate");
    assert.equal(stored.legacy, "20", "the legacy play-rate key did not follow the document");

    // AC3 and D3. A cross-file step in File timing uses the saved rate for
    // that step and leaves the preferred mode File. The second file's own
    // Frame Time is then offered again, so File timing returns to active.
    await page.locator("#timing-file").click();
    await page.waitForFunction(() => document.getElementById("timing-file").getAttribute("aria-pressed") === "true");
    await page.locator("#scrub").evaluate((el) => {
      el.value = "3";
      el.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await page.waitForFunction(() => activeViewport().viewIndex === 3);
    await viewerAction(page.locator("#play"), "click");
    await page.waitForFunction(() => activeViewport().viewIndex === 4, null, { timeout: 8000 });
    await viewerAction(page.locator("#play"), "click");
    await page.waitForFunction(() => !playing);
    const crossed = await timing(page);
    assert.equal(crossed.mode, "file", "the cross-file fallback changed the preferred mode");
    assert.equal(crossed.filePressed, "true", "File timing is not active again after the cross-file step");
    assert.equal(crossed.customPressed, "false", "Custom FPS stayed active after the cross-file step");
    assert.equal(crossed.fpsDisabled, true, "the slider is enabled although the second file has Frame Time");

    // AC9. Switching to File timing during cine keeps the play token and the
    // displayed image, and the next step uses the file's Frame Time.
    await page.locator("#scrub").evaluate((el) => {
      el.value = "0";
      el.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await page.waitForFunction(() => activeViewport().viewIndex === 0);
    await page.locator("#timing-custom").click();
    await page.waitForFunction(() => document.getElementById("timing-custom").getAttribute("aria-pressed") === "true");
    await viewerAction(page.locator("#play"), "click");
    await page.waitForFunction(() => playing && activeViewport().viewIndex !== 0, null, { timeout: 8000 });
    const before = await page.evaluate(() => ({ token: playToken, index: activeViewport().viewIndex }));
    await page.locator("#timing-file").click();
    await page.waitForFunction(() => document.getElementById("timing-file").getAttribute("aria-pressed") === "true");
    const after = await timing(page);
    const token = await page.evaluate(() => playToken);
    assert.equal(token, before.token, "the mode switch restarted cine");
    assert.equal(after.fpsDisabled, true, "the slider stayed enabled after File timing was chosen");
    assert.match(after.line, /Frame Time 40 ms/, "the line did not return to the file's Frame Time");
    assert.ok(after.index >= before.index, "the mode switch jumped backwards");
    await page.waitForFunction((index) => activeViewport().viewIndex !== index, after.index, { timeout: 8000 });
    await viewerAction(page.locator("#play"), "click");
    await page.waitForFunction(() => !playing);

    // AC9 from the Compare layout. The timing controls live in Playback, so
    // the reader selects a cell in Compare, then switches mode. The selected
    // cell's image does not jump.
    const compareIndex = await page.evaluate(() => activeViewport().viewIndex);
    await page.locator("#ribbon-tab-compare").click();
    await viewerAction(page.locator("#layout"), "click");
    await page.locator('#layout-picker [aria-label="2 by 2"]').click();
    await page.locator("#ribbon-tab-playback").click();
    await page.locator("#timing-custom").click();
    await page.waitForFunction(() => document.getElementById("timing-custom").getAttribute("aria-pressed") === "true");
    const compared = await page.evaluate(() => ({ index: activeViewport().viewIndex, playing }));
    assert.equal(compared.playing, false, "the Compare switch started cine");
    assert.equal(compared.index, compareIndex, "the Compare switch moved the displayed image");

    // AC7. Reload returns the preferred mode to File timing, restores the
    // saved custom rate and re-enables File timing on the same file.
    await page.reload();
    await openFolder(page, timingFolder);
    await page.locator("#ribbon-tab-playback").click();
    const reloaded = await timing(page);
    assert.equal(reloaded.filePressed, "true", "the mode did not return to File timing on reload");
    assert.equal(reloaded.fpsDisabled, true, "the slider is enabled after reload while File timing is offered");
    assert.equal(reloaded.fpsValue, "20", "the saved custom rate was not restored");
    assert.match(reloaded.line, /Frame Time 40 ms/, "the reloaded line does not name the file's Frame Time");

    // AC1 on a stack with no same-file Frame Time: File timing stays visible
    // and disabled, Custom FPS is the effective mode, and the line names the
    // slider. A click on the disabled File timing changes nothing.
    await openSynthetic(page);
    await page.locator("#ribbon-tab-playback").click();
    const fallback = await timing(page);
    assert.equal(fallback.mode, "file", "the preferred mode is not File on the synthetic CT");
    assert.equal(fallback.fileVisible, true, "File timing is hidden when it is not offered");
    assert.equal(fallback.fileDisabled, true, "File timing is enabled on a stack with no Frame Time");
    assert.equal(fallback.filePressed, "false", "File timing is active although it is not offered");
    assert.equal(fallback.customPressed, "true", "Custom FPS is not the effective mode");
    assert.equal(fallback.fpsDisabled, false, "the slider is disabled although the rate is the slider");
    assert.match(fallback.line, /slider/, "the line does not name the slider");
    await page.locator("#timing-file").click({ force: true }).catch(() => {});
    const refused = await timing(page);
    assert.equal(refused.customPressed, "true", "a disabled File timing click changed the mode");

    // AC5 and AC6. The pointer and keyboard checks run on the timing stack
    // under both the Image and Compare tabs. The accepted painted image and
    // the counter must agree with the range value.
    await openFolder(page, timingFolder);
    await page.locator("#ribbon-tab-playback").click();

    // A focused timing button keeps its native Space and Enter activation.
    // Space elsewhere still toggles cine.
    const pausedIndex = await page.evaluate(() => activeViewport().viewIndex);
    const pausedToken = await page.evaluate(() => playToken);
    await page.locator("#timing-custom").focus();
    await page.keyboard.press("Space");
    await page.waitForFunction(() => timingMode === "custom");
    const customKey = await page.evaluate(() => ({ mode: timingMode, playing, token: playToken, index: activeViewport().viewIndex }));
    assert.equal(customKey.mode, "custom", "Space on Custom FPS did not choose it");
    assert.equal(customKey.playing, false, "Space on Custom FPS started cine");
    assert.equal(customKey.token, pausedToken, "Space on Custom FPS restarted cine");
    assert.equal(customKey.index, pausedIndex, "Space on Custom FPS stepped the image");
    await page.locator("#timing-file").focus();
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => timingMode === "file");
    const fileEnter = await page.evaluate(() => ({ mode: timingMode, playing, token: playToken, index: activeViewport().viewIndex }));
    assert.equal(fileEnter.mode, "file", "Enter on File timing did not choose it");
    assert.equal(fileEnter.playing, false, "Enter on File timing started cine");
    assert.equal(fileEnter.token, pausedToken, "Enter on File timing restarted cine");
    assert.equal(fileEnter.index, pausedIndex, "Enter on File timing stepped the image");

    // A focused timing button still lets ArrowRight step the image.
    const focusedBefore = await page.evaluate(() => ({ index: activeViewport().viewIndex }));
    await page.locator("#timing-custom").focus();
    await page.keyboard.press("Space");
    await page.keyboard.press("ArrowRight");
    await page.waitForFunction((index) => activeViewport().viewIndex === index + 1, focusedBefore.index, { timeout: 5000 });
    const focusedStep = await page.evaluate(() => ({ index: activeViewport().viewIndex, mode: timingMode, playing }));
    assert.equal(focusedStep.index, focusedBefore.index + 1, "focused ArrowRight did not step the image");
    assert.equal(focusedStep.mode, "custom", "focused ArrowRight changed the timing mode");
    assert.equal(focusedStep.playing, false, "focused ArrowRight started cine");

    // A switch while playing keeps the play token and the running cine.
    await viewerAction(page.locator("#play"), "click");
    await page.waitForFunction((index) => playing && activeViewport().viewIndex !== index, pausedIndex, { timeout: 8000 });
    const playingBefore = await page.evaluate(() => ({ token: playToken, index: activeViewport().viewIndex }));
    await page.locator("#timing-custom").focus();
    await page.keyboard.press("Space");
    await page.waitForFunction(() => timingMode === "custom");
    const playingCustom = await page.evaluate(() => ({ mode: timingMode, playing, token: playToken }));
    assert.equal(playingCustom.playing, true, "Space on Custom FPS stopped cine");
    assert.equal(playingCustom.token, playingBefore.token, "Space on Custom FPS restarted cine");
    await page.locator("#timing-file").focus();
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => timingMode === "file");
    const playingFile = await page.evaluate(() => ({ mode: timingMode, playing, token: playToken }));
    assert.equal(playingFile.playing, true, "Enter on File timing stopped cine");
    assert.equal(playingFile.token, playingBefore.token, "Enter on File timing restarted cine");
    await viewerAction(page.locator("#play"), "click");
    await page.waitForFunction(() => !playing);

    // AC6. Space toggles cine from Image and Compare when focus is not on a
    // timing button or the rate slider.
    await page.locator("#ribbon-tab-image").click();
    await page.evaluate(() => document.activeElement?.blur());
    await page.keyboard.press("Space");
    await page.waitForFunction(() => playing, null, { timeout: 5000 });
    await page.keyboard.press("Space");
    await page.waitForFunction(() => !playing, null, { timeout: 5000 });
    await page.locator("#ribbon-tab-compare").click();
    await page.evaluate(() => document.activeElement?.blur());
    await page.keyboard.press("Space");
    await page.waitForFunction(() => playing, null, { timeout: 5000 });
    await page.keyboard.press("Space");
    await page.waitForFunction(() => !playing, null, { timeout: 5000 });

    // AC5 under Image: a real pointer click on the visible range moves the
    // image, and the painted image and counter agree with the range value.
    await page.locator("#ribbon-tab-image").click();
    await pointerScrub(page, 0.75);
    const imagePointer = await paintedState(page);
    assert.equal(imagePointer.scrubVisible, true, "the Image scrubber is not visible");
    assert.equal(imagePointer.value, 5, "the Image pointer did not reach frame 6");
    assert.equal(imagePointer.index, 5, "the Image pointer did not move the image");
    assert.equal(imagePointer.painted, true, "the Image pointer left no painted image");
    assert.ok(imagePointer.file.endsWith("b.dcm"), "the Image pointer painted the wrong file");
    assert.equal(imagePointer.sop, "2.25.33212", "the Image pointer painted the wrong instance");
    assert.equal(imagePointer.frame, 1, "the Image pointer painted the wrong frame");
    assert.match(imagePointer.counter, /^6 \/ /, "the Image counter did not follow the pointer");
    await page.locator("#scrub").focus();
    await page.keyboard.press("ArrowLeft");
    await waitPainted(page, 4, "2.25.33212", 0);
    const imageArrow = await paintedState(page);
    assert.equal(imageArrow.index, 4, "ArrowLeft did not step the Image");
    assert.ok(imageArrow.file.endsWith("b.dcm"), "ArrowLeft painted the wrong Image file");
    assert.equal(imageArrow.sop, "2.25.33212", "ArrowLeft painted the wrong Image instance");
    assert.equal(imageArrow.frame, 0, "ArrowLeft painted the wrong Image frame");
    assert.match(imageArrow.counter, /^5 \/ /, "the Image counter did not follow ArrowLeft");
    await page.keyboard.press("Home");
    await waitPainted(page, 0, "2.25.33211", 0);
    const imageHome = await paintedState(page);
    assert.equal(imageHome.index, 0, "Home did not move the Image to the first frame");
    assert.ok(imageHome.file.endsWith("a.dcm"), "Home painted the wrong Image file");
    assert.equal(imageHome.sop, "2.25.33211", "Home painted the wrong Image instance");
    assert.equal(imageHome.frame, 0, "Home painted the wrong Image frame");
    assert.match(imageHome.counter, /^1 \/ /, "the Image counter did not follow Home");
    await page.keyboard.press("End");
    await waitPainted(page, 7, "2.25.33212", 3);
    const imageEnd = await paintedState(page);
    assert.equal(imageEnd.index, 7, "End did not move the Image to the last frame");
    assert.ok(imageEnd.file.endsWith("b.dcm"), "End painted the wrong Image file");
    assert.equal(imageEnd.sop, "2.25.33212", "End painted the wrong Image instance");
    assert.equal(imageEnd.frame, 3, "End painted the wrong Image frame");
    assert.match(imageEnd.counter, /^8 \/ /, "the Image counter did not follow End");

    // AC5 under Compare: the same pointer, arrow, Home and End checks.
    await page.locator("#ribbon-tab-compare").click();
    await pointerScrub(page, 0.25);
    const comparePointer = await paintedState(page);
    assert.equal(comparePointer.scrubVisible, true, "the Compare scrubber is not visible");
    assert.equal(comparePointer.value, 2, "the Compare pointer did not reach frame 3");
    assert.equal(comparePointer.index, 2, "the Compare pointer did not move the image");
    assert.equal(comparePointer.painted, true, "the Compare pointer left no painted image");
    assert.ok(comparePointer.file.endsWith("a.dcm"), "the Compare pointer painted the wrong file");
    assert.equal(comparePointer.sop, "2.25.33211", "the Compare pointer painted the wrong instance");
    assert.equal(comparePointer.frame, 2, "the Compare pointer painted the wrong frame");
    assert.match(comparePointer.counter, /^3 \/ /, "the Compare counter did not follow the pointer");
    await page.locator("#scrub").focus();
    await page.keyboard.press("ArrowRight");
    await waitPainted(page, 3, "2.25.33211", 3);
    const compareArrow = await paintedState(page);
    assert.equal(compareArrow.index, 3, "ArrowRight did not step the Compare image");
    assert.ok(compareArrow.file.endsWith("a.dcm"), "ArrowRight painted the wrong Compare file");
    assert.equal(compareArrow.sop, "2.25.33211", "ArrowRight painted the wrong Compare instance");
    assert.equal(compareArrow.frame, 3, "ArrowRight painted the wrong Compare frame");
    assert.match(compareArrow.counter, /^4 \/ /, "the Compare counter did not follow ArrowRight");
    await page.keyboard.press("End");
    await waitPainted(page, 7, "2.25.33212", 3);
    const compareEnd = await paintedState(page);
    assert.equal(compareEnd.index, 7, "End did not move the Compare image to the last frame");
    assert.ok(compareEnd.file.endsWith("b.dcm"), "End painted the wrong Compare file");
    assert.equal(compareEnd.sop, "2.25.33212", "End painted the wrong Compare instance");
    assert.equal(compareEnd.frame, 3, "End painted the wrong Compare frame");
    assert.match(compareEnd.counter, /^8 \/ /, "the Compare counter did not follow End");
    await page.keyboard.press("Home");
    await waitPainted(page, 0, "2.25.33211", 0);
    const compareHome = await paintedState(page);
    assert.equal(compareHome.index, 0, "Home did not move the Compare image to the first frame");
    assert.ok(compareHome.file.endsWith("a.dcm"), "Home painted the wrong Compare file");
    assert.equal(compareHome.sop, "2.25.33211", "Home painted the wrong Compare instance");
    assert.equal(compareHome.frame, 0, "Home painted the wrong Compare frame");
    assert.match(compareHome.counter, /^1 \/ /, "the Compare counter did not follow Home");

    // The rate slider retains focus before Space, so Space does not start
    // cine. ArrowLeft changes the rate and not the image.
    await page.locator("#ribbon-tab-playback").click();
    await page.locator("#timing-custom").focus();
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => timingMode === "custom");
    const beforeKey = await page.evaluate(() => ({ index: activeViewport().viewIndex, rate: document.getElementById("fps").value }));
    await page.locator("#fps").focus();
    assert.equal(await page.evaluate(() => document.activeElement?.id), "fps", "the rate slider did not take focus");
    await page.keyboard.press("Space");
    const afterSpace = await page.evaluate(() => ({ index: activeViewport().viewIndex, rate: document.getElementById("fps").value, playing }));
    assert.equal(afterSpace.playing, false, "Space on the focused rate slider started cine");
    assert.equal(afterSpace.index, beforeKey.index, "Space on the rate slider moved the image");
    assert.equal(afterSpace.rate, beforeKey.rate, "Space on the rate slider changed the rate");
    await page.keyboard.press("ArrowLeft");
    await page.waitForFunction((rate) => document.getElementById("fps").value !== rate, beforeKey.rate, { timeout: 5000 });
    const afterKey = await page.evaluate(() => ({ index: activeViewport().viewIndex, rate: document.getElementById("fps").value }));
    assert.equal(afterKey.index, beforeKey.index, "ArrowLeft on the rate slider moved the image");
    assert.notEqual(afterKey.rate, beforeKey.rate, "ArrowLeft on the rate slider did not change the rate");

    // D1. A waveform refuses a timing click with the existing sentence and
    // leaves the preferred mode unchanged. Return it to File first.
    await page.locator("#timing-file").focus();
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => timingMode === "file");
    await openWaveform(page, waveformFolder);
    await page.locator("#ribbon-tab-playback").click();
    const waveformBefore = await timing(page);
    assert.equal(waveformBefore.line, WAVEFORM_REFUSAL, "the waveform line does not name the refusal");
    assert.equal(waveformBefore.fileDisabled, true, "File timing is enabled on a waveform");
    await page.locator("#timing-custom").click();
    const waveform = await page.evaluate(() => ({
      mode: timingMode,
      status: document.getElementById("status").textContent,
      line: document.getElementById("cine-line").textContent,
      signal: activeViewport()?.signalDisplayed === true,
    }));
    assert.equal(waveform.mode, "file", "the waveform refusal changed the preferred mode");
    assert.equal(waveform.status, WAVEFORM_REFUSAL, "the waveform refusal sentence is missing");
    assert.equal(waveform.line, WAVEFORM_REFUSAL, "the waveform line is not the refusal sentence");
    assert.equal(waveform.signal, true, "the waveform left the viewport");
    await openFolder(page, timingFolder);
    await page.locator("#ribbon-tab-playback").click();
    const afterWaveform = await timing(page);
    assert.equal(afterWaveform.mode, "file", "the waveform changed the preferred mode for a later stack");
    assert.equal(afterWaveform.filePressed, "true", "File timing is not active after the waveform");
    assert.equal(afterWaveform.fpsDisabled, true, "the slider is enabled after the waveform on a Frame Time stack");

    assert.deepEqual(errors, [], "the page reported an error");
    console.log("playback timing: OK");
  } finally {
    await browser.close();
    await stopByPid(server.pid);
    rmSync(root, { recursive: true, force: true });
  }
}

await main();
