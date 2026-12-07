/* global fileSerial, remoteOwner, remoteOwnerAt, remotePairs, remoteStagedMeta, self, sourceMode */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "remote-display/default";
const script = "examples/folder-viewer/tests/browser/remote-display.mjs";
const name = "dicomweb-window-policy-cold-0-1-resident-0";
const control = "#scrub";
export const remoteWindowCase = Object.freeze({ workflow: "window-remote-frame-policy", invocation, script, case: name,
  source: "dicomweb", control, tier: "C" });
export const remoteWorkerDisplayCase = Object.freeze({
  workflow: "remote-worker-display", invocation, script, case: "dicomweb-worker-first-enhanced-ct-frame",
  source: "dicomweb", control: "#remote-display", tier: "C",
});
export const remoteReturnLocalCase = Object.freeze({
  workflow: "remote-return-local", invocation, script, case: "dicomweb-cpu-show-local-to-held-synthetic",
  source: "dicomweb", control: "#remote-local", tier: "C",
});
const handbackIdentity = ["2.25.202001", "2.25.202002", "2.25.202003"];
const standingScope = "actual normal workers and WASM, CPU canvas single and multiframe controls";
const identity = ["2.25.202001", "2.25.202002", "2.25.202005"];
const instancePath = `/dicom-web/studies/${identity[0]}/series/${identity[1]}/instances/${identity[2]}`;
const digest = /^[a-f0-9]{64}$/u;
const nonce = /^[a-f0-9]{32}$/u;
const hash = data => createHash("sha256").update(data).digest("hex");
const positive = value => Number.isSafeInteger(value) && value > 0;
const windowIntents = [[0, 40, 87], [1, 2000, 128], [0, 40, 87]];

async function ownerFrame(page, frame, center) {
  const result = await page.waitForFunction(({ frame, center, identity }) => {
    const active = activeViewport(), owner = remoteOwner, pair = owner && remotePairs.get(owner.spawn);
    const stamp = owner?.captureStamp, canvas = pair?.canvas, scrub = document.getElementById("scrub");
    if (!canvas || !stamp || active !== owner.vp || owner.frameFailed || owner.sourceKind !== 0 ||
        !active.remoteDisplayed || active.dom.remoteWrap.firstElementChild !== canvas || !canvas.checkVisibility() ||
        owner.publishedFrame !== frame || owner.remoteWindow?.center !== center || stamp.frame !== frame ||
        stamp.generation !== owner.renderGeneration || stamp.intent !== owner.intent ||
        canvas.width !== stamp.width || canvas.height !== stamp.height) return false;
    const current = [owner.identity.studyUid, owner.identity.seriesUid, owner.identity.instanceUid];
    if (identity.some((part, index) => part !== current[index])) return false;
    return {
      identity: current, cell: active.cell, sourceKind: owner.sourceKind, spawn: owner.spawn,
      decode: owner.decodeGeneration,
      pairOwned: !pair.dead && pair.owner === owner && pair.spawn === owner.spawn &&
        pair.renderGeneration === stamp.generation && pair.decodeGeneration === owner.decodeGeneration &&
        pair.renderIntent === stamp.intent,
      window: owner.remoteWindow, stamp: { ...stamp },
      scrub: { min: scrub.min, max: scrub.max, value: scrub.value, enabled: !scrub.disabled },
    };
  }, { frame, center, identity }, { timeout: 20000 });
  try { return await result.jsonValue(); } finally { await result.dispose(); }
}

function verifyAdmission(witness) {
  assert.deepEqual(witness.admissions, [{ method: "POST", status: 200, identity, multipart: true }],
    "native DICOMweb admission does not belong to the enhanced CT source");
  assert(witness.upstream.some(row => row.method === "GET" && row.path.split("?")[0] === instancePath),
    "missing actual instance retrieval");
}

function verifyFrame(entry, index) {
  const [frame, center, grey] = windowIntents[index];
  const { physical, owner, counters } = entry;
  assert.deepEqual([owner.identity, owner.cell, owner.sourceKind, owner.spawn, owner.pairOwned], [identity, 0, 0, 0, true]);
  assert.deepEqual([physical.frame, physical.frames, physical.parseCount, physical.counter], [frame, 2, 1, `${frame + 1} / 2 remote`]);
  assert.deepEqual(physical.window, { center, width: 400, fn: "linear" });
  assert.deepEqual(owner.window, physical.window);
  assert.deepEqual(owner.scrub, { min: "0", max: "1", value: String(frame), enabled: true });
  assert.deepEqual(physical.decodes, index === 0 ? [0] : [0, 1], "resident return decoded again");
  assert.deepEqual(physical.values, Array.from({ length: 4 }, () => [grey, grey, grey, 255]));
  assert.deepEqual(counters, { adapterRequests: 0, webglContextAttempts: 0 });
  const stamp = owner.stamp;
  assert.deepEqual([stamp.frame, stamp.width, stamp.height], [frame, physical.width, physical.height]);
  assert([owner.decode, stamp.generation, stamp.revision, stamp.width, stamp.height].every(positive));
  assert(Number.isSafeInteger(stamp.intent) && stamp.intent >= 0 && stamp.intent <= (Number.MAX_SAFE_INTEGER - 1) / 2);
}

export function verifyRemoteWindow(witness) {
  assert.deepEqual(witness.control, { selector: control, visible: true, enabled: true });
  assert.deepEqual(witness.gestures, { endFocused: true, returnReleased: true });
  verifyAdmission(witness);
  assert.equal(witness.frames.length, windowIntents.length);
  for (const [index, entry] of witness.frames.entries()) {
    verifyFrame(entry, index);
    const { owner } = entry;
    assert.equal(owner.decode, witness.frames[0].owner.decode);
    assert.equal(owner.stamp.generation, witness.frames[0].owner.stamp.generation);
    if (index) assert(owner.stamp.revision > witness.frames[index - 1].owner.stamp.revision,
      "an older physical publication was reused");
  }
}

export function verifyRemoteWorkerDisplay(witness) {
  assert.deepEqual(witness.control, { selector: remoteWorkerDisplayCase.control, visible: true, enabled: true },
    "missing visible DICOMweb Display control");
  assert.deepEqual(witness.staged, { identity, cell: 0, heldLocal: true, remoteAbsent: true, admittedBeforeClick: 1 },
    "Display did not begin with the exact staged remote instance and a held local canvas");
  assert.equal(witness.stageConsumed, true, "the first remote publication did not consume the staged instance");
  verifyAdmission(witness);
  verifyFrame(witness.first, 0);
}

async function heldSynthetic(page, remote) {
  const result = await page.waitForFunction(async remote => {
    const vp = activeViewport(), image = vp && currentImage(vp);
    if (!image || vp.cell !== 0 || sourceMode !== "synthetic" || image !== vp.paintedImage ||
        !/^synthetic-[0-9]+\.dcm$/u.test(image.file.name) || vp.liveBusy) return false;
    const local = { cell: vp.cell, source: sourceMode, series: vp.seriesKey, index: vp.viewIndex,
      file: image.file.name, serial: fileSerial(image.file), frame: image.frame,
      rotation: vp.rotation, flipH: vp.flipH, flipV: vp.flipV };
    const owner = remoteOwnerAt(vp), canvas = vp.dom.canvas;
    if (remote) {
      const pair = owner && remotePairs.get(owner.spawn), stamp = owner?.captureStamp;
      const displayed = pair?.canvas;
      if (!displayed || !stamp || owner.frameFailed || owner.vp !== vp || !vp.remoteDisplayed ||
          vp.dom.remoteWrap.hidden || vp.dom.remoteWrap.firstElementChild !== displayed || !displayed.checkVisibility() ||
          pair.dead || pair.owner !== owner || pair.renderGeneration !== owner.renderGeneration ||
          pair.decodeGeneration !== owner.decodeGeneration || pair.renderIntent !== owner.intent ||
          stamp.generation !== owner.renderGeneration || stamp.frame !== owner.publishedFrame ||
          stamp.intent !== owner.intent || stamp.width !== displayed.width || stamp.height !== displayed.height) return false;
      return { local, owner: { identity: [owner.identity.studyUid, owner.identity.seriesUid, owner.identity.instanceUid],
        kind: owner.sourceKind, spawn: owner.spawn, decode: owner.decodeGeneration, frame: owner.publishedFrame,
        width: displayed.width, height: displayed.height, stamp } };
    }
    const remoteAbsent = !owner && !vp.remoteDisplayed && vp.dom.remoteWrap.hidden &&
      vp.dom.remoteWrap.childElementCount === 0;
    if (!remoteAbsent || !canvas.checkVisibility() || canvas.width < 2 || canvas.height < 2) return false;
    const bounds = canvas.getBoundingClientRect();
    if (bounds.width <= 0 || bounds.height <= 0) return false;
    const scratch = document.createElement("canvas");
    scratch.width = canvas.width;
    scratch.height = canvas.height;
    const ctx = scratch.getContext("2d");
    ctx.drawImage(canvas, 0, 0);
    const data = ctx.getImageData(0, 0, scratch.width, scratch.height).data;
    let shaded = false;
    for (let i = 0; i < data.length; i += 4) {
      if (data[i + 3] === 255 && (data[i] !== data[0] || data[i + 1] !== data[1] || data[i + 2] !== data[2])) {
        shaded = true;
        break;
      }
    }
    if (!shaded) return false;
    const sha = await crypto.subtle.digest("SHA-256", data);
    return { local, remoteAbsent, width: scratch.width, height: scratch.height,
      pixelSha256: Array.from(new Uint8Array(sha), byte => byte.toString(16).padStart(2, "0")).join("") };
  }, remote, { timeout: 20000 });
  try { return await result.jsonValue(); } finally { await result.dispose(); }
}

export function verifyRemoteReturnLocal(witness) {
  assert.deepEqual(witness.control, { selector: remoteReturnLocalCase.control, visible: true, enabled: true },
    "missing visible DICOMweb Show local action");
  const { before, remote, after } = witness;
  const { local, pixelSha256, width, height } = before;
  assert.deepEqual([local.cell, local.source, local.rotation, local.flipH, local.flipV], [0, "synthetic", 90, true, true]);
  assert.match(local.file, /^synthetic-[0-9]+\.dcm$/u);
  assert(typeof local.series === "string" && local.series.length > 0 && positive(local.serial));
  assert([local.index, local.frame].every(value => Number.isSafeInteger(value) && value >= 0));
  assert.match(pixelSha256, digest);
  assert([width, height].every(positive));
  assert.equal(before.remoteAbsent, true);
  assert.deepEqual(remote.local, local, "DICOMweb did not hold the same synthetic frame");
  const { owner, physical, counters } = remote;
  assert.deepEqual([owner.identity, owner.kind, owner.spawn, owner.frame], [handbackIdentity, 0, 0, 0]);
  assert.deepEqual([owner.width, owner.height, owner.stamp.width, owner.stamp.height, owner.stamp.frame],
    [physical.width, physical.height, physical.width, physical.height, 0]);
  assert([owner.decode, owner.stamp.generation, owner.stamp.revision, owner.width, owner.height].every(positive));
  assert(Number.isSafeInteger(owner.stamp.intent) && owner.stamp.intent >= 0);
  assert.deepEqual(physical.values, [255, 191, 127, 0].map(value => [value, value, value, 255]));
  assert.deepEqual(counters, { adapterRequests: 0, webglContextAttempts: 0 });
  assert.deepEqual(after, before, "Show local did not restore the original visible synthetic canvas pixels and identity");
}

export async function createRemoteWindowReceipt({ runId, viewerUrl, binary, assets, pilot }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const binarySha256 = hash(await readFile(binary));
  const admissions = [];
  const frames = [];
  let reached, renderer, opening, stageConsumed, returnToLocal;
  return {
    listen(page) {
      page.on("response", response => {
        const parsed = new URL(response.url());
        const request = response.request(), headers = request.headers();
        if (parsed.origin !== new URL(viewerUrl).origin || parsed.pathname !== "/dicweb/instance" ||
            request.method() !== "POST") return;
        admissions.push({ method: request.method(), status: response.status(),
          identity: ["study", "series", "sop"].map(part => headers[`x-wado-${part}-instance-uid`]),
          multipart: /^multipart\/related; type="application\/dicom"; boundary=/u.test(headers["content-type"] ?? ""),
        });
      });
    },
    async captureLocalBefore(page) { returnToLocal = { before: await heldSynthetic(page, false) }; },
    async reachShowLocal(page, physical) {
      const control = await observeImagesControl(page, viewerUrl, page, remoteReturnLocalCase.control);
      const owned = await heldSynthetic(page, true);
      const workers = page.workers().filter(worker => worker.url() === new URL("/render-worker.js", viewerUrl).href);
      assert.equal(workers.length, 1, "Show local must begin from one observable render worker");
      const counters = await workers[0].evaluate(() => self.__ocelliWorkerCounters());
      Object.assign(returnToLocal, { control, remote: { ...owned, physical, counters } });
    },
    async captureLocalAfter(page) {
      returnToLocal.after = await heldSynthetic(page, false);
      verifyRemoteReturnLocal(returnToLocal);
    },
    async reachDisplay(page) {
      assert(!opening);
      const reachedDisplay = await observeImagesControl(page, viewerUrl, page, remoteWorkerDisplayCase.control);
      const staged = await page.evaluate(() => {
        const vp = activeViewport();
        const selected = remoteStagedMeta?.identity;
        if (!vp || !selected) return null;
        return { identity: [selected.studyUid, selected.seriesUid, selected.instanceUid], cell: vp.cell,
          heldLocal: Boolean(vp.paintedImage && vp.dom.canvas.checkVisibility()),
          remoteAbsent: !remoteOwnerAt(vp) && !vp.remoteDisplayed && vp.dom.remoteWrap.hidden &&
            vp.dom.remoteWrap.childElementCount === 0 };
      });
      opening = { control: reachedDisplay, staged: { ...staged, admittedBeforeClick: admissions.length } };
    },
    async reach(page) { reached = await observeImagesControl(page, viewerUrl, page, control); },
    async observe(page, physical) {
      const owner = await ownerFrame(page, physical.frame, physical.window.center);
      const workers = page.workers().filter(worker => worker.url() === new URL("/render-worker.js", viewerUrl).href);
      assert.equal(workers.length, 1, "the active DICOMweb render worker is not unique");
      renderer ??= workers[0];
      assert.equal(workers[0], renderer, "the render worker changed during the same-source steps");
      const counters = await renderer.evaluate(() => self.__ocelliWorkerCounters());
      if (frames.length === 0) stageConsumed = await page.evaluate(() => remoteStagedMeta === null);
      frames.push({ physical, owner, counters });
    },
    async finish(gestures, upstream, summary) {
      assert.equal(typeof summary === "string", !pilot, "the named receipt and ordinary completion mode disagree");
      const witness = { control: reached, frames, gestures,
        admissions, upstream: upstream.filter(row => row.path.split("?")[0] === instancePath) };
      verifyRemoteWindow(witness);
      const displayWitness = { ...opening, admissions, upstream: witness.upstream, stageConsumed, first: frames[0] };
      verifyRemoteWorkerDisplay(displayWitness);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      assert.equal(hash(await readFile(binary)), binarySha256);
      console.log(receiptPrefix + JSON.stringify({ invocation, name, runId, servedAssetsSha256, binarySha256, pilot, witness, displayWitness,
        ...(!pilot ? { fullSummarySha256: hash(summary), returnToLocal } : {}) }));
    },
  };
}

function verifyFullSummary(lines, row) {
  const prefix = JSON.stringify({ scope: standingScope }).slice(0, -1);
  const candidates = lines.filter(line => line.startsWith(prefix + ","));
  assert.equal(candidates.length, 1, "missing unique completed standing remote-display summary");
  const [summary] = candidates;
  assert(lines.indexOf(summary) > lines.findIndex(line => line.startsWith(receiptPrefix)),
    "the ordinary standing summary did not follow the named completion packet");
  assert.equal(row.fullSummarySha256, hash(summary), "standing summary differs from the named completion packet");
  const { observations } = JSON.parse(summary);
  const completed = observations.filter(item => item.case === "enhanced-CT-cold-0-cold-1-resident-0");
  assert.equal(completed.length, 1);
  assert.deepEqual(completed[0].frames, row.witness.frames.map(entry => entry.physical),
    "standing enhanced CT frames differ from the named case");
  if (Object.hasOwn(row, "returnToLocal")) {
    const published = observations.filter(item => item.uid === handbackIdentity[2] && item.hiddenCorners === true);
    assert.equal(published.length, 1, "missing normal single-frame publication before Show local");
    const { values, width, height } = published[0];
    assert.deepEqual(row.returnToLocal.remote.physical, { values, width, height });
  }
  for (const name of ["actual-native-preset-lung", "actual-per-frame-physical-aspect-cold0-cold1-resident0",
    "actual-mono-WL-drag-and-invert", "AC27-image-waveform-same-image-handback"]) {
    assert(observations.some(item => item.case === name), "missing standing outcome " + name);
  }
}

export function normalizeRemoteWindow(stdout, { before, after, status, signal }) {
  assert.deepEqual([status, signal], [0, null]);
  assert.deepEqual(after, before, "remote window binding changed");
  assert.deepEqual([before.invocation, before.script], [invocation, script]);
  assert.equal(typeof before.pilot, "boolean");
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const lines = stdout.split(/\r?\n/u);
  const records = lines.filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(records.length, 1);
  const [row] = records;
  assert.equal(row.name, name);
  for (const key of ["invocation", "runId", "binarySha256", "servedAssetsSha256", "pilot"]) assert.equal(row[key], before[key]);
  verifyRemoteWindow(row.witness);
  if (before.pilot) assert(!Object.hasOwn(row, "fullSummarySha256"), "a focused pilot cannot carry a standing summary");
  else verifyFullSummary(lines, row);
  const item = {
    workflow: remoteWindowCase.workflow, invocation, case: name, source: remoteWindowCase.source, control,
    tier: remoteWindowCase.tier, provider: "cpu", tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
    visible: true, enabled: true, settled: true, forced: false, outcome: "observed", routeWitness: row.witness,
  };
  const entries = [item];
  if (Object.hasOwn(row, "displayWitness")) {
    verifyRemoteWorkerDisplay(row.displayWitness);
    for (const key of ["admissions", "upstream"]) assert.deepEqual(row.displayWitness[key], row.witness[key]);
    assert.deepEqual(row.displayWitness.first, row.witness.frames[0], "Display witness differs from the first accepted frame");
    const { workflow, case: displayCase, control: displayControl } = remoteWorkerDisplayCase;
    entries.push({ ...item, workflow, case: displayCase, control: displayControl, routeWitness: row.displayWitness });
  }
  if (Object.hasOwn(row, "returnToLocal")) {
    assert(!before.pilot, "the multiframe pilot did not exercise Show local");
    verifyRemoteReturnLocal(row.returnToLocal);
    const { workflow, case: returnCase, control: returnControl } = remoteReturnLocalCase;
    entries.push({ ...item, workflow, case: returnCase, control: returnControl, routeWitness: row.returnToLocal });
  }
  return { binding: before, viewerEvidence: before.pilot ? [] :
    entries.map(item => ({ ...item, acquisitionScope: "full-standing", fullSummarySha256: row.fullSummarySha256 })),
  scopedObservations: before.pilot ? entries.map(item =>
    ({ ...item, outcome: "scoped-canvas-observed", reason: "Only the shared positive subcase ran in this focused pilot." })) : [] };
}
