/* global requestAnimationFrame, restoredSource */
// F-226 AC13 to AC15. The local process forgets the folder the page left.
//
//   left     folder A of four files is opened and drawn, then folder B of
//            three. `GET /held` must count B's three files and frames and
//            nothing of A, and a preview of each of A's ids must answer 410.
//   late     folder A of one file is opened and its one preview is held by a
//            Playwright route. Folder B is opened, then the held preview is
//            let through. It must answer 410, or be aborted by the page itself
//            with net::ERR_ABORTED when the folder changes, and the page must
//            not post A's file again. The abort is accepted by operator ruling
//            of 2026-11-20 because a request the page cancelled carries no
//            pixel of A, and the zero re-posts still prove A is not revived.
//   hide     a second page opens folder B and draws it. A folder of
//            3,400 files is opened on the first page and a `pagehide` event
//            is dispatched to it. The first page must send exactly one
//            request to `/forget`, under 1 KiB, and `GET /held` must then
//            count B's three files and frames and none of the 3,400. The
//            event is dispatched rather than caused by leaving, because
//            Playwright reports no request a document sends while it
//            unloads.
//   leave    folder B is opened and drawn, and the page navigates away. The
//            process must then hold none of B, which is the real `pagehide`
//            seen from the process side.
//   restore  a second page holds folder B and the first page opens folder
//            R of two files and draws one. A `pagehide` with persisted true
//            and then a `pageshow` with persisted true are dispatched to the
//            first page. `GET /held` must drop to the second page's count
//            and return to the second page's count plus R's file count, R's
//            shown image must draw again, and no `/file` post may happen
//            between the two events. The synthetic study is then opened and
//            restored the same way, and must post its slices again under its
//            own status line. This rejects a page that never re-opens the
//            source it was showing on a persisted pageshow, or re-opens it
//            through another opener. Nothing asks to post between the two
//            events, so the zero there is an observation, not a refusal any
//            mutation has driven red.
//
// Every file is written by this script into a temporary folder, is 8 by 8
// mono16 CT with no patient attributes, and is removed afterwards. Each case
// starts its own viewer with OCELLI_PORT=0, reads the URL it prints and stops
// it by its PID, through tools/bench's pinned Playwright.
// `bin/ocelli.sh gate viewer-browser` runs it after link.mjs.

import { Buffer } from "node:buffer";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";

/** Files in the `hide` folder, more ids than one 64 KiB beacon could list. */
export const HIDE_FILES = 3400;
/** The most bytes the one `pagehide` beacon may carry. */
export const BEACON_BYTES = 1024;
// The failure text the late case records when the page cancels its own
// preview of A on the folder change, accepted beside 410.
export const LATE_ABORT = "failed net::ERR_ABORTED";
// The status line a fresh synthetic open writes, which a restore of the
// synthetic study must write again.
const SYNTHETIC_STATUS = "Synthetic study, not a patient. 1 series.";
const A_FILES = 4;
const B_FILES = 3;
/** Files in the `restore` folder, the one a persisted pageshow re-opens. */
const RESTORE_FILES = 2;

/**
 * `seen` is `{ left, late, hide, leave, restore }`.
 *
 * `left` is `{ bFiles, held: { files, frames }, aStatuses }`, the census
 * after B opened and the status each of A's ids answered.
 *
 * `late` is `{ caught, lateStatus, reposts }`: whether one of A's previews
 * was held, what it answered once let through after B opened, and how many
 * `/file` posts were made beyond B's own files from the moment B was chosen.
 *
 * `hide` is `{ ids, beacons, held, other }`: how many ids the first page
 * received, the body length in bytes of each `/forget` request its
 * `pagehide` sent, the files and frames `GET /held` counted afterwards, and
 * the files and frames `GET /held` counted while only the second page held
 * any, measured before the first page opened its folder.
 *
 * `leave` is `{ held }`, the files and frames `GET /held` counted after the
 * page navigated away.
 *
 * `restore` is `{ other, afterHide, afterShow, postsBetween, reposts,
 * drew, beaconsSeen, folderAnswering, synthetic }`: the files and frames
 * `GET /held` counted while only the second page held any, the count after
 * the persisted `pagehide`, the count after the persisted `pageshow`, how
 * many `/file` posts happened between either pair of events, how many
 * `/file` posts the first page made after the folder's `pageshow`, whether
 * a preview of the restored folder drew again, how many of the two
 * persisted pagehides had their beacon answered, whether the page answered
 * the folder's pagehide, and `{ slices, reposts, status, previewHeld,
 * answering }` for the synthetic study's restore: its slice count from
 * `/synthetic`, its posts after the `pageshow`, the status line then,
 * whether its previews were held across the `pagehide`, and whether the
 * page still answered through it.
 */
export function forgetProblems(seen) {
  const problems = [];
  const left = seen && seen.left;
  if (!left || !left.held || !Array.isArray(left.aStatuses)) {
    problems.push("the second open was not observed");
  } else {
    const counted = left.held.files + left.held.frames;
    if (counted !== left.bFiles) {
      problems.push(`after B opened, GET /held counted ${left.held.files} files and ${left.held.frames} frames, not B's ${left.bFiles}`);
    }
    if (left.aStatuses.length === 0) {
      problems.push("no id of A was observed");
    }
    for (const status of left.aStatuses) {
      if (status !== 410) problems.push(`an id of A answered ${status} after B opened, not 410`);
    }
  }
  const late = seen && seen.late;
  if (!late || !late.caught) {
    problems.push("no preview of A was held, so the late reply was not observed");
  } else {
    // A correct 410 whose body read the page then abandons is still the 410.
    if (late.lateStatus !== 410 && late.lateStatus !== LATE_ABORT
      && late.lateStatus !== `410 then ${LATE_ABORT}`) {
      problems.push(`the late preview of A answered ${late.lateStatus}, not 410 or ${LATE_ABORT}`);
    }
    if (late.reposts !== 0) {
      problems.push(`A's file was posted again ${late.reposts} times after B opened`);
    }
  }
  const hide = seen && seen.hide;
  if (!hide || !Array.isArray(hide.beacons)) {
    problems.push("leaving the page was not observed");
  } else {
    if (hide.beacons.length !== 1) {
      problems.push(`the pagehide sent ${hide.beacons.length} forget requests for ${hide.ids} ids, not 1`);
    }
    for (const bytes of hide.beacons) {
      if (bytes >= BEACON_BYTES) problems.push(`a pagehide beacon carried ${bytes} bytes, not under ${BEACON_BYTES}`);
    }
    if (!(hide.other > 0)) {
      problems.push("the second page held nothing before the pagehide, so the case shows nothing");
    } else if (hide.held !== hide.other) {
      problems.push(`after the pagehide GET /held counted ${hide.held} files and frames, not the second page's ${hide.other}`);
    }
  }
  const leave = seen && seen.leave;
  if (!leave || typeof leave.held !== "number") {
    problems.push("navigating away was not observed");
  } else if (leave.held !== 0) {
    problems.push(`after the page navigated away GET /held still counted ${leave.held} files and frames`);
  }
  const restore = seen && seen.restore;
  if (!restore
    || typeof restore.afterHide !== "number"
    || typeof restore.afterShow !== "number"
    || typeof restore.postsBetween !== "number"
    || typeof restore.reposts !== "number") {
    problems.push("the persisted pagehide and pageshow were not observed");
  } else {
    // Operator ruling of 2026-11-20. A page the browser restores from the
    // back/forward cache re-opens the folder it was showing on its
    // persisted pageshow, and posts nothing between pagehide and pageshow.
    // A page that stopped answering at the folder's pagehide measured
    // nothing after it, so that one line is all the case reports.
    if (restore.folderAnswering !== true) {
      problems.push("the page stopped answering at the folder's pagehide");
      return problems;
    }
    if (restore.afterHide !== restore.other) {
      problems.push(`after the pagehide GET /held counted ${restore.afterHide}, not the second page's ${restore.other}`);
    }
    if (restore.postsBetween !== 0) {
      problems.push(`the page posted ${restore.postsBetween} files between the pagehide and the pageshow, not 0`);
    }
    if (restore.reposts !== RESTORE_FILES) {
      problems.push(`the persisted pageshow re-posted ${restore.reposts} of the folder's files, not ${RESTORE_FILES}`);
    }
    if (restore.afterShow !== restore.other + RESTORE_FILES) {
      problems.push(`after the pageshow GET /held counted ${restore.afterShow}, not the second page's ${restore.other} plus the folder's ${RESTORE_FILES}`);
    }
    if (!restore.drew) {
      problems.push("no preview of the restored folder drew again after the pageshow");
    }
    if (restore.beaconsSeen !== 2) {
      problems.push(`the two persisted pagehides were answered by ${restore.beaconsSeen} beacon replies, not 2`);
    }
    const synthetic = restore.synthetic;
    if (!synthetic || !synthetic.slices || typeof synthetic.status !== "string") {
      problems.push("the synthetic study's restore was not observed");
    } else if (!synthetic.previewHeld) {
      problems.push("no synthetic preview was held across the pagehide, so the cut-short draw was not observed");
    } else if (!synthetic.answering) {
      problems.push("the page stopped answering after a draw the pagehide cut short");
    } else {
      if (synthetic.reposts !== synthetic.slices) {
        problems.push(`the restored synthetic study re-posted ${synthetic.reposts} of its ${synthetic.slices} slices`);
      }
      if (!synthetic.status.startsWith(SYNTHETIC_STATUS)) {
        problems.push(`the restored synthetic study's status read "${synthetic.status}", not "${SYNTHETIC_STATUS}"`);
      }
    }
  }
  return problems;
}

function text(value) {
  const bytes = Buffer.from(value, "latin1");
  return bytes.length % 2 ? Buffer.concat([bytes, Buffer.from(" ")]) : bytes;
}

function uid(value) {
  const bytes = Buffer.from(value, "latin1");
  return bytes.length % 2 ? Buffer.concat([bytes, Buffer.from([0])]) : bytes;
}

function u16(value) {
  const bytes = Buffer.alloc(2);
  bytes.writeUInt16LE(value);
  return bytes;
}

function u32(value) {
  const bytes = Buffer.alloc(4);
  bytes.writeUInt32LE(value);
  return bytes;
}

/** One 8 by 8 mono16 CT slice, explicit VR little endian, no patient attributes. */
function slice(sop, series, instance) {
  const sopClass = "1.2.840.10008.5.1.4.1.1.2";
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(sopClass)),
    shortEl(0x0002, 0x0003, "UI", uid(sop)),
    shortEl(0x0002, 0x0010, "UI", uid("1.2.840.10008.1.2.1")),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.226")),
  ]);
  const pixels = Buffer.alloc(8 * 8 * 2);
  for (let at = 0; at < 8 * 8; at += 1) pixels.writeUInt16LE(1000 + ((at * 7) % 200), at * 2);
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    shortEl(0x0008, 0x0016, "UI", uid(sopClass)),
    shortEl(0x0008, 0x0018, "UI", uid(sop)),
    shortEl(0x0008, 0x0060, "CS", text("CT")),
    shortEl(0x0020, 0x000e, "UI", uid(series)),
    shortEl(0x0020, 0x0011, "IS", text("1")),
    shortEl(0x0020, 0x0013, "IS", text(String(instance))),
    shortEl(0x0028, 0x0002, "US", u16(1)),
    shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2")),
    shortEl(0x0028, 0x0010, "US", u16(8)),
    shortEl(0x0028, 0x0011, "US", u16(8)),
    shortEl(0x0028, 0x0100, "US", u16(16)),
    shortEl(0x0028, 0x0101, "US", u16(16)),
    shortEl(0x0028, 0x0102, "US", u16(15)),
    shortEl(0x0028, 0x0103, "US", u16(0)),
    shortEl(0x0028, 0x1050, "DS", text("40")),
    shortEl(0x0028, 0x1051, "DS", text("400")),
    shortEl(0x0028, 0x1052, "DS", text("-1024")),
    shortEl(0x0028, 0x1053, "DS", text("1")),
    longEl(0x7fe0, 0x0010, "OW", pixels),
  ]);
}

/** `count` slices of one series. The SOP UIDs start with `tag`, so a posted body names its folder. */
function writeFolder(root, name, tag, count) {
  const folder = join(root, name);
  mkdirSync(folder);
  for (let k = 0; k < count; k += 1) {
    writeFileSync(join(folder, `${name}-${k}.dcm`), slice(`${tag}.${k + 1}`, `${tag}.0`, k + 1));
  }
  return folder;
}

async function heldCensus(url) {
  // Bounded, so a process that stops answering is a reported failure rather
  // than a run that never ends.
  const response = await globalThis.fetch(`${url}held`, { cache: "no-store", signal: AbortSignal.timeout(10000) });
  if (!response.ok) throw new Error(`GET /held answered ${response.status}`);
  return response.json();
}

async function previewStatus(url, id) {
  const response = await globalThis.fetch(`${url}preview`, {
    method: "POST",
    headers: { "X-Ocelli-File": id },
    body: "",
  });
  await response.arrayBuffer();
  return response.status;
}

/** Ids from every `/file` reply, in arrival order. */
function collectIds(page, sink) {
  page.on("response", (response) => {
    if (!response.url().endsWith("/file") || response.request().method() !== "POST") return;
    const id = response.headers()["x-ocelli-file"];
    if (id) sink.push(id);
  });
}

async function until(test, what, limit = 30000) {
  const started = Date.now();
  while (!(await test())) {
    if (Date.now() - started > limit) throw new Error(`${what} did not happen within ${limit} ms`);
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
}

function drawnFor(page, ids) {
  return page.waitForResponse((response) => response.url().endsWith("/preview")
    && response.status() === 200
    && ids.includes(response.request().headers()["x-ocelli-file"]), { timeout: 30000 });
}

/** A shows four files and is drawn, B shows three. */
export async function observeLeft(url, chromium, folders) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(30000);
    const ids = [];
    collectIds(page, ids);
    await page.goto(url);
    const drawnA = drawnFor(page, ids);
    await page.locator("#folder").setInputFiles(folders.a);
    await drawnA;
    await until(() => ids.length === A_FILES, "A's posts");
    const aIds = ids.slice();
    const bIds = [];
    const forgot = page.waitForResponse((response) => response.url().endsWith("/forget"), { timeout: 10000 })
      .catch(() => null);
    const drawnB = drawnFor(page, bIds);
    page.on("response", (response) => {
      if (!response.url().endsWith("/file")) return;
      const id = response.headers()["x-ocelli-file"];
      if (id && !aIds.includes(id) && !bIds.includes(id)) bIds.push(id);
    });
    await page.locator("#folder").setInputFiles(folders.b);
    await until(() => bIds.length === B_FILES, "B's posts");
    await drawnB;
    await forgot;
    const held = await heldCensus(url);
    const aStatuses = [];
    for (const id of aIds) aStatuses.push(await previewStatus(url, id));
    return { bFiles: B_FILES, held: { files: held.files, frames: held.frames }, aStatuses };
  } finally {
    await browser.close();
  }
}

/** A's only preview is held until B is open, then let through. */
export async function observeLate(url, chromium, folders) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(30000);
    let phase = "a";
    let held = null;
    let caught = () => {};
    const caughtOnce = new Promise((resolve) => { caught = resolve; });
    await page.route("**/preview", async (route) => {
      const request = route.request();
      if (phase === "a" && !held && request.headers()["x-ocelli-file"]) {
        held = route;
        caught();
        return;
      }
      await route.continue();
    });
    // Every `/file` post from the moment B is chosen, so a re-post the page
    // makes in reaction to its own abort of A's preview is seen. The page
    // posts a File body, which Playwright does not expose, so a post cannot
    // be told apart by its bytes. B's fixture has B_FILES files, so A's
    // re-posts are what is counted beyond them.
    let postsSinceB = 0;
    page.on("request", (request) => {
      if (phase === "a" || !request.url().endsWith("/file") || request.method() !== "POST") return;
      postsSinceB += 1;
    });
    let lateStatus = null;
    page.on("response", (response) => {
      if (response.request() === (held && held.request())) lateStatus = response.status();
    });
    // The page may abort its own in-flight preview when the folder changes.
    // That is recorded as the failure text, so a null still means silence.
    page.on("requestfailed", (request) => {
      if (request === (held && held.request())) {
        const failure = request.failure();
        const text = `failed ${failure ? failure.errorText : "without a reason"}`;
        // A failure after a recorded answer keeps that answer in front, so a
        // wrong status the page then aborts is never read as the abort alone.
        lateStatus = lateStatus === null ? text : `${lateStatus} then ${text}`;
      }
    });
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folders.lateA);
    const wasCaught = await Promise.race([
      caughtOnce.then(() => true),
      new Promise((resolve) => setTimeout(() => resolve(false), 30000)),
    ]);
    if (!wasCaught) return { caught: false, lateStatus: null, reposts: 0 };
    phase = "b";
    const bPosts = [];
    page.on("response", (response) => {
      if (response.url().endsWith("/file")) bPosts.push(response.status());
    });
    const forgot = page.waitForResponse((response) => response.url().endsWith("/forget"), { timeout: 10000 })
      .catch(() => null);
    await page.locator("#folder").setInputFiles(folders.b);
    await until(() => bPosts.length === B_FILES, "B's posts");
    await forgot;
    phase = "released";
    await held.continue();
    await until(() => lateStatus !== null, "the late reply", 10000).catch(() => {});
    await page.waitForTimeout(1500);
    return { caught: true, lateStatus, reposts: postsSinceB - B_FILES };
  } finally {
    await browser.close();
  }
}

/** A second page holds B, the first holds 3,400 files and gets a `pagehide` event. */
export async function observeHide(url, chromium, folders) {
  const browser = await chromium.launch({ headless: true });
  try {
    const other = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    other.setDefaultTimeout(30000);
    const otherIds = [];
    collectIds(other, otherIds);
    await other.goto(url);
    const drawn = drawnFor(other, otherIds);
    await other.locator("#folder").setInputFiles(folders.b);
    await until(() => otherIds.length === B_FILES, "the second page's posts");
    await drawn;
    const otherCensus = await heldCensus(url);
    const otherHeld = otherCensus.files + otherCensus.frames;
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(180000);
    const ids = [];
    collectIds(page, ids);
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folders.hide);
    await until(() => ids.length === HIDE_FILES, "the 3,400 posts", 180000);
    await page.waitForFunction(() => (document.getElementById("status").textContent || "").startsWith("1 series."));
    const beacons = [];
    const answered = [];
    page.on("request", (request) => {
      if (request.url().endsWith("/forget")) beacons.push(request.postDataBuffer()?.length ?? 0);
    });
    page.on("response", (response) => {
      if (response.url().endsWith("/forget")) answered.push(response.status());
    });
    await page.evaluate(() => window.dispatchEvent(new window.PageTransitionEvent("pagehide", { persisted: false })));
    await until(() => answered.length >= 1, "the beacon reply", 10000).catch(() => {});
    await page.waitForTimeout(500);
    const census = await heldCensus(url);
    return { ids: ids.length, beacons, held: census.files + census.frames, other: otherHeld };
  } finally {
    await browser.close();
  }
}

/** B is opened and drawn, then the page navigates away. */
export async function observeLeave(url, chromium, folders) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(30000);
    const ids = [];
    collectIds(page, ids);
    await page.goto(url);
    const drawn = drawnFor(page, ids);
    await page.locator("#folder").setInputFiles(folders.b);
    await until(() => ids.length === B_FILES, "B's posts");
    await drawn;
    await page.goto("about:blank");
    let census = await heldCensus(url);
    await until(async () => {
      census = await heldCensus(url);
      return census.files + census.frames === 0;
    }, "the forget after leaving", 3000).catch(() => {});
    return { held: census.files + census.frames };
  } finally {
    await browser.close();
  }
}

// Dispatches a persisted page transition event and resolves whether the page
// answered within five seconds. A page whose thread never yields does not
// answer, and the case reports that rather than waiting for it forever.
function dispatchBounded(page, type) {
  return Promise.race([
    page.evaluate((name) => {
      window.dispatchEvent(new window.PageTransitionEvent(name, { persisted: true }));
      return true;
    }, type).catch(() => false),
    new Promise((resolve) => setTimeout(() => resolve(false), 5000)),
  ]);
}

// The reply to the pagehide beacon itself, told from a folder change's own
// forget by its body, which names the page token rather than file ids.
function beaconReply(response) {
  if (!response.url().endsWith("/forget")) return false;
  return (response.request().postData() || "").startsWith("page ");
}

/** A second page holds B, the first opens R and gets a persisted pagehide then a persisted pageshow. */
export async function observeRestore(url, chromium, folders) {
  const browser = await chromium.launch({ headless: true });
  try {
    const other = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    other.setDefaultTimeout(30000);
    const otherIds = [];
    collectIds(other, otherIds);
    await other.goto(url);
    const drawnOther = drawnFor(other, otherIds);
    await other.locator("#folder").setInputFiles(folders.b);
    await until(() => otherIds.length === B_FILES, "the second page's posts");
    await drawnOther;
    const otherCensus = await heldCensus(url);
    const otherHeld = otherCensus.files + otherCensus.frames;
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    page.setDefaultTimeout(30000);
    const firstIds = [];
    collectIds(page, firstIds);
    await page.goto(url);
    const drawnFirst = drawnFor(page, firstIds);
    await page.locator("#folder").setInputFiles(folders.restore);
    await drawnFirst;
    await until(() => firstIds.length === RESTORE_FILES, "the first page's posts");
    let phase = "open";
    let postsBetween = 0;
    let reposts = 0;
    // The first page holds only folder R once B is on the other page, so
    // every `/file` post after the pageshow is one of R's. A File body is
    // not exposed by Playwright, so posts are counted, not matched by bytes.
    page.on("request", (request) => {
      if (!request.url().endsWith("/file") || request.method() !== "POST") return;
      if (phase === "hidden") postsBetween += 1;
      if (phase === "shown") reposts += 1;
    });
    const shownIds = [];
    page.on("response", (response) => {
      if (phase !== "shown" || !response.url().endsWith("/file")) return;
      const id = response.headers()["x-ocelli-file"];
      if (id) shownIds.push(id);
    });
    // Registered before the dispatch, so a fast beacon reply is not missed.
    const forgot = page.waitForResponse(beaconReply, { timeout: 10000 }).catch(() => null);
    let beaconsSeen = 0;
    phase = "hidden";
    const folderAnswering = await dispatchBounded(page, "pagehide");
    if (!folderAnswering) {
      // A page that stopped answering here answers nothing later, so the
      // case reports this and stops rather than timing out at a later step.
      return { other: otherHeld, afterHide: 0, afterShow: 0, postsBetween, reposts: 0, drew: false,
        beaconsSeen, folderAnswering, synthetic: null };
    }
    if (await forgot) beaconsSeen += 1;
    await page.waitForTimeout(500);
    const afterHide = await heldCensus(url);
    const drawnAgain = drawnFor(page, shownIds);
    phase = "shown";
    await dispatchBounded(page, "pageshow");
    await until(() => reposts === RESTORE_FILES, "the re-posts after the restore", 10000).catch(() => {});
    const restoredPosts = reposts;
    let drew = true;
    try {
      await drawnAgain;
    } catch {
      drew = false;
    }
    await page.waitForTimeout(500);
    const afterShow = await heldCensus(url);
    // The synthetic study restores through its own opener. Its slice count
    // comes from the process's own `/synthetic` record, not from the page.
    const slices = Number((await (await globalThis.fetch(`${url}synthetic`, { cache: "no-store", signal: AbortSignal.timeout(10000) })).json()).slices) || 0;
    // A draw the pagehide cuts short. Every synthetic preview is held across
    // the pagehide, the main draw's among them, so the main draw is still out
    // when the pagehide aborts its signal, and they are let through after
    // the beacon. The page must still answer through both. A page whose pump
    // asks again after the abort loops on settled promises without yielding
    // the thread, and stops answering at the pagehide dispatch itself.
    const heldPreviews = [];
    let holdPreviews = true;
    await page.route("**/preview", (route) => {
      if (holdPreviews) {
        heldPreviews.push(route);
        return;
      }
      route.continue().catch(() => {});
    });
    phase = "open";
    await page.locator("#source-synthetic").click();
    await page.waitForFunction(
      (text) => (document.getElementById("status").textContent || "").startsWith(text),
      SYNTHETIC_STATUS,
      { timeout: 20000 },
    );
    await until(() => heldPreviews.length > 0, "a synthetic preview to hold", 20000).catch(() => {});
    await page.waitForTimeout(500);
    const previewHeld = heldPreviews.length > 0;
    const syntheticForgot = page.waitForResponse(beaconReply, { timeout: 10000 }).catch(() => null);
    phase = "hidden";
    let answering = await dispatchBounded(page, "pagehide");
    if (answering && await syntheticForgot) beaconsSeen += 1;
    holdPreviews = false;
    for (const route of heldPreviews) route.continue().catch(() => {});
    if (answering) {
      await page.waitForTimeout(500);
      answering = await Promise.race([
        page.evaluate(() => true).catch(() => false),
        new Promise((resolve) => setTimeout(() => resolve(false), 5000)),
      ]);
    }
    const between = postsBetween;
    if (!answering) {
      return {
        other: otherHeld,
        afterHide: afterHide.files + afterHide.frames,
        afterShow: afterShow.files + afterShow.frames,
        postsBetween: between,
        reposts: restoredPosts,
        drew,
        beaconsSeen,
        folderAnswering,
        synthetic: { slices, reposts: 0, status: "", previewHeld, answering },
      };
    }
    reposts = 0;
    phase = "shown";
    await dispatchBounded(page, "pageshow");
    await until(() => reposts === slices, "the synthetic re-posts after the restore", 20000).catch(() => {});
    await page.waitForFunction(() => {
      const vp = activeViewport();
      return Boolean(vp && vp.imageWidth && vp.scale);
    }, null, { timeout: 20000 }).catch(() => {});
    await page.waitForTimeout(500);
    const syntheticStatus = await page.evaluate(() => document.getElementById("status").textContent || "");
    return {
      other: otherHeld,
      afterHide: afterHide.files + afterHide.frames,
      afterShow: afterShow.files + afterShow.frames,
      postsBetween: between,
      reposts: restoredPosts,
      drew,
      beaconsSeen,
      folderAnswering,
      synthetic: { slices, reposts, status: syntheticStatus, previewHeld, answering },
    };
  } finally {
    await browser.close();
  }
}

// Hold the browser's JSON consumption after the native file ID arrives.
// A persisted restore uploads the same File object under a fresh native ID.
async function observeRetiredIntakeJson(url, chromium, folder) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await page.goto(url);
    await page.evaluate(() => {
      const json = window.Response.prototype.json;
      window.__f257Intake = { release: null };
      window.Response.prototype.json = function(...args) {
        const response = json.apply(this, args);
        const held = window.__f257Intake;
        if (!this.url.endsWith("/file") || held.release) return response;
        held.id = this.headers.get("X-Ocelli-File");
        if (!held.id) return response;
        held.file = restoredSource.files[0];
        return new Promise(resolve => { held.release = () => { resolve(response); }; });
      };
    });
    await page.locator("#folder").setInputFiles(folder);
    await page.waitForFunction(() => Boolean(window.__f257Intake.release));
    const old = await page.evaluate(() => window.__f257Intake.id);
    const forgotten = page.waitForResponse(beaconReply);
    if (!await dispatchBounded(page, "pagehide")) throw new Error("intake pagehide did not answer");
    await forgotten;
    if (!await dispatchBounded(page, "pageshow")) throw new Error("intake pageshow did not answer");
    await page.waitForFunction(() => {
      const held = window.__f257Intake;
      const id = filePosts.get(held.file);
      return id && id !== held.id && activeViewport()?.paintedImage?.file === held.file;
    });
    const witness = () => page.evaluate(() => {
      const held = window.__f257Intake;
      const canvas = activeViewport().dom.canvas;
      const pixel = Array.from(canvas.getContext("2d").getImageData(canvas.width >> 1, canvas.height >> 1, 1, 1).data);
      return { sameFile: restoredSource.files[0] === held.file, id: filePosts.get(held.file), pixel };
    });
    const before = await witness();
    if (!before.sameFile || before.pixel[3] !== 255 || await previewStatus(url, old) !== 410) {
      throw new Error("intake restore did not admit a physical frame and retire the old native ID");
    }
    await page.evaluate(async () => {
      window.__f257Intake.release();
      await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    });
    const after = await witness();
    if (JSON.stringify(after) !== JSON.stringify(before) || await previewStatus(url, after.id) !== 200) {
      throw new Error("retired intake JSON changed the restored source or its physical frame");
    }
  } finally {
    await browser.close();
  }
}

async function withViewer(binary, body) {
  const server = await startViewer(binary);
  try {
    return await body(server.url);
  } finally {
    await stopByPid(server.pid);
  }
}

async function main() {
  const { chromium } = await loadPlaywright();
  const binary = await ensureViewerBinary("release", true);
  const root = mkdtempSync(join(tmpdir(), "ocelli-f226-"));
  const seen = {};
  try {
    const folders = {
      a: writeFolder(root, "a", "2.25.2261", A_FILES),
      b: writeFolder(root, "b", "2.25.2262", B_FILES),
      lateA: writeFolder(root, "late", "2.25.2263", 1),
      hide: writeFolder(root, "hide", "2.25.2264", HIDE_FILES),
      restore: writeFolder(root, "restore", "2.25.2266", RESTORE_FILES),
    };
    seen.left = await withViewer(binary, (url) => observeLeft(url, chromium, folders));
    console.log(`left: B ${seen.left.bFiles} files, held ${seen.left.held.files} files and ${seen.left.held.frames} frames, A answered ${seen.left.aStatuses.join(" ")}`);
    seen.late = await withViewer(binary, (url) => observeLate(url, chromium, folders));
    console.log(`late: caught ${seen.late.caught}, answered ${seen.late.lateStatus}, ${seen.late.reposts} posts of A after B opened`);
    seen.hide = await withViewer(binary, (url) => observeHide(url, chromium, folders));
    const largest = seen.hide.beacons.length ? Math.max(...seen.hide.beacons) : 0;
    console.log(`hide: ${seen.hide.ids} ids, ${seen.hide.beacons.length} forget requests, the largest ${largest} bytes, then ${seen.hide.held} files and frames held, the second page's measured ${seen.hide.other}`);
    seen.leave = await withViewer(binary, (url) => observeLeave(url, chromium, folders));
    console.log(`leave: ${seen.leave.held} files and frames held after the page navigated away`);
    seen.restore = await withViewer(binary, (url) => observeRestore(url, chromium, folders));
    await withViewer(binary, (url) => observeRetiredIntakeJson(url, chromium, folders.lateA));
    console.log("restore: delayed inspection JSON kept the freshly registered file and physical canvas");
    console.log(`restore: the second page held ${seen.restore.other}, after the pagehide ${seen.restore.afterHide}, ${seen.restore.postsBetween} posts between the events, the pageshow re-posted ${seen.restore.reposts}, then ${seen.restore.afterShow} held, drew ${seen.restore.drew}, synthetic re-posted ${seen.restore.synthetic.reposts} of ${seen.restore.synthetic.slices} under "${seen.restore.synthetic.status}", previews held ${seen.restore.synthetic.previewHeld}, answering ${seen.restore.synthetic.answering}`);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
  const problems = forgetProblems(seen);
  if (problems.length) {
    for (const problem of problems) console.error(problem);
    process.exitCode = 1;
    return;
  }
  console.log("the process forgets the folder the page left, and leaving the page forgets every file that page posted");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
