/* global remoteOwner, remotePairs, self */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";
import { observeImagesControl } from "./rendered-workflows.mjs";

const control = "#toggle-overlays";
const digest = /^[a-f0-9]{64}$/;
const nonce = /^[a-f0-9]{32}$/;
const rows = value => value.map(byte => [byte, byte, byte, 255]);
const masked = [255, 64, 128, 255], unmasked = [0, 64, 128, 255];
const shutter = [128, 191, 127, 0];
const cases = {
  "worker/default": {
    script: "worker.mjs", workflow: "dicom-overlay-planes", name: "dicomweb-overlay-resident-and-fresh-toggle",
    identity: ["2.25.203001", "2.25.203002", "2.25.203005"], grid: [64, 64], frames: 3,
    points: [[16, 16], [48, 16], [16, 48], [48, 48]],
    paints: [[0, true, false, masked], [0, false, false, unmasked], [1, false, false, unmasked],
      [0, false, false, unmasked], [0, true, false, masked]],
  },
  "remote-display/default": {
    script: "remote-display.mjs", workflow: "dicom-display-shutter", name: "dicomweb-shutter-toggle-and-invert",
    identity: ["2.25.202001", "2.25.202002", "2.25.202110"], grid: [4, 1], frames: 1,
    points: [[0, 0], [1, 0], [2, 0], [3, 0]],
    paints: [[0, true, true, shutter], [0, true, false, [128, 64, 128, 255]], [0, true, true, shutter],
      [0, false, true, [255, 191, 127, 0]], [0, true, true, shutter]],
  },
};
const natural = value => Number.isSafeInteger(value) && value >= 0;
const positive = value => natural(value) && value > 0;
const identityPath = ([study, series, instance]) => `/dicom-web/studies/${study}/series/${series}/instances/${instance}`;

function verify(witness, definition) {
  const { admissions, retrieved, paints } = witness;
  assert.ok(admissions?.length && admissions.every(item => item.status === 200 && item.multipart &&
    JSON.stringify(item.identity) === JSON.stringify(definition.identity)), "missing actual native admission of the selected DICOMweb object");
  assert.ok(retrieved?.length && retrieved.every(item => item.method === "GET" && item.path === identityPath(definition.identity)),
    "missing actual retrieval of the selected DICOMweb object");
  assert.equal(paints?.length, definition.paints.length, "missing physical mask transitions");
  for (const [index, [frame, mask, inverse, pixels]] of definition.paints.entries()) {
    const paint = paints[index], first = paints[0], previous = paints[index - 1];
    assert.deepEqual(paint.identity, definition.identity);
    assert.deepEqual(paint.grid, definition.grid);
    assert.deepEqual([paint.sourceKind, paint.viewport, paint.frames], [0, 0, definition.frames]);
    assert.deepEqual([paint.frame, paint.mask, paint.inverse], [frame, mask, inverse], "wrong settled frame or mask state");
    assert.ok(paint.visible && paint.pairOwned && paint.unarmed && paint.extent?.length === 2 && paint.extent.every(positive),
      "missing unarmed visible DICOMweb canvas owner");
    assert.ok(natural(paint.spawn) && natural(paint.intent) && positive(paint.render) && positive(paint.decode) &&
      positive(paint.revision), "missing addressed render publication");
    assert.deepEqual([paint.spawn, paint.render, paint.decode, paint.extent],
      [first.spawn, first.render, first.decode, first.extent], "mask action left its held DICOMweb renderer");
    if (previous) {
      assert.ok(paint.intent >= previous.intent && paint.revision >= previous.revision);
      if (frame !== previous.frame) assert.ok(paint.intent > previous.intent, "remote frame did not settle a new intent");
      else assert.ok(paint.revision > previous.revision, "remote action did not publish a new canvas revision");
    }
    assert.deepEqual(paint.rgba, rows(pixels), "settled DICOMweb canvas mask bytes differ");
    assert.deepEqual(paint.counters, { adapterRequests: 0, webglContextAttempts: 0 }, "the addressed renderer is not the observed CPU image route");
  }
}

export const remoteMaskCases = Object.entries(cases).map(([invocation, definition]) => ({
  workflow: definition.workflow, case: definition.name, script: "examples/folder-viewer/tests/browser/" + definition.script,
  invocation, control, source: "dicomweb", tier: "C", verify: witness => verify(witness, definition),
}));

async function addressedMaskPaint(page, definition, index) {
  const [frame, mask, inverse, values] = definition.paints[index];
  const handle = await page.waitForFunction(({ identity, grid, points, frame, mask, inverse, values }) => {
    const owner = remoteOwner, vp = activeViewport(), pair = owner && remotePairs.get(owner.spawn);
    const canvas = pair?.canvas, stamp = owner?.captureStamp;
    const facts = owner?.publishedFacts;
    if (!owner || !pair || !stamp || !canvas || pair.dead || pair.owner !== owner ||
        owner.vp !== vp || owner.sourceKind !== 0 || !vp.remoteDisplayed || owner.frameFailed ||
        owner.cancelled || vp.loadToken !== owner.loadToken || owner.publishedFrame !== frame ||
        stamp.frame !== frame || stamp.generation !== owner.renderGeneration || stamp.intent !== owner.intent ||
        pair.renderGeneration !== owner.renderGeneration || pair.decodeGeneration !== owner.decodeGeneration ||
        pair.renderIntent !== owner.intent || stamp.width !== canvas.width || stamp.height !== canvas.height ||
        vp.dom.remoteWrap.hidden || vp.dom.remoteWrap.firstElementChild !== canvas ||
        !canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return false;
    const actual = [owner.identity.studyUid, owner.identity.seriesUid, owner.identity.instanceUid];
    if (!identity.every((value, i) => value === actual[i]) ||
        facts?.columns !== grid[0] || facts.rows !== grid[1] || owner.remoteInvert !== inverse ||
        document.getElementById("toggle-overlays").classList.contains("active") !== mask) return false;
    const [width, height] = [canvas.width, canvas.height];
    const scale = Math.min(width / grid[0], height / grid[1]);
    const left = (width - grid[0] * scale) / 2, top = (height - grid[1] * scale) / 2;
    const copy = document.createElement("canvas");
    copy.width = width;
    copy.height = height;
    const ctx = copy.getContext("2d");
    ctx.drawImage(canvas, 0, 0);
    const rgba = points.map(([x, y]) => Array.from(ctx.getImageData(
      Math.floor(left + (x + 0.5) * scale), Math.floor(top + (y + 0.5) * scale), 1, 1).data));
    if (!rgba.every((pixel, index) => pixel.every((byte, channel) => byte === (channel === 3 ? 255 : values[index]))))
      return false;
    return { identity: actual, grid: [facts.columns, facts.rows], frames: facts.frames, viewport: vp.cell,
      sourceKind: owner.sourceKind, frame, mask, inverse, visible: true, pairOwned: true,
      unarmed: window.__ocelliTestArming === undefined,
      spawn: owner.spawn, render: stamp.generation, decode: owner.decodeGeneration, intent: stamp.intent,
      revision: stamp.revision, extent: [width, height], rgba };
  }, { identity: definition.identity, grid: definition.grid, points: definition.points, frame, mask, inverse, values },
  { timeout: 20000 });
  try { return await handle.jsonValue(); } finally { await handle.dispose(); }
}

export async function createRemoteMaskObserver({ runId, invocation, binary, viewerUrl, assets }) {
  assert.match(runId, nonce);
  const definition = cases[invocation];
  assert(definition, "unknown remote mask case");
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const admissions = [], paints = [];
  let action, renderer;
  return {
    listen(page) {
      page.on("response", response => {
        const parsed = new URL(response.url()), request = response.request(), headers = request.headers();
        if (parsed.origin !== new URL(viewerUrl).origin || parsed.pathname !== "/dicweb/instance" ||
            request.method() !== "POST") return;
        const identity = ["study", "series", "sop"].map(part => headers[`x-wado-${part}-instance-uid`]);
        if (definition.identity.some((value, index) => value !== identity[index])) return;
        admissions.push({ identity, status: response.status(),
          multipart: /^multipart\/related; type="application\/dicom"; boundary=/u.test(headers["content-type"] ?? "") });
      });
    },
    async reach(page) {
      assert(!action, "duplicate live mask toggle");
      action = await observeImagesControl(page, viewerUrl, page, control);
    },
    async paint(page) {
      const index = paints.length;
      const view = await addressedMaskPaint(page, definition, index);
      const workers = page.workers().filter(worker => worker.url() === new URL("/render-worker.js", viewerUrl).href);
      assert.equal(workers.length, 1, "expected the one addressed DICOMweb render worker");
      renderer ??= workers[0];
      assert.equal(renderer, workers[0], "the held render worker was replaced");
      const counters = await renderer.evaluate(() => self.__ocelliWorkerCounters());
      assert.deepEqual(await addressedMaskPaint(page, definition, index), view,
        "the canvas publication changed during renderer observation");
      paints.push({ ...view, counters });
    },
    async finish(upstream, print = console.log) {
      assert(action, "missing public mask toggle");
      const path = identityPath(definition.identity);
      const retrieved = upstream.filter(row => row.method === "GET" && row.path.split("?")[0] === path)
        .map(row => ({ method: row.method, path }));
      const witness = { admissions, retrieved, paints };
      verify(witness, definition);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256, "served remote mask assets changed");
      const binarySha256 = createHash("sha256").update(await readFile(binary)).digest("hex");
      print(receiptPrefix + JSON.stringify({ runId, invocation, name: definition.name, binarySha256, servedAssetsSha256,
        control: action, witness }));
    },
  };
}

export function normalizeRemoteMask(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "remote mask invocation did not pass directly");
  assert.equal(signal, null, "remote mask invocation was interrupted");
  assert.deepEqual(after, before, "remote mask source or artifact binding changed");
  const definition = cases[before.invocation];
  assert(definition, "unknown remote mask case");
  assert.equal(before.script, "examples/folder-viewer/tests/browser/" + definition.script);
  assert.match(before.runId, nonce);
  assert.match(before.tree, /^[0-9a-f]{40}$/);
  for (const key of ["artifactDigest", "binarySha256", "scriptSha256", "servedAssetsSha256", "acquisitionDigest"]) {
    assert.match(before[key], digest);
  }
  const matching = stdout.split(/\r?\n/).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length))).filter(packet => packet.name === definition.name);
  assert.equal(matching.length, 1, "expected one exact remote mask case");
  const [packet] = matching;
  for (const key of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) {
    assert.equal(packet[key], before[key], "remote mask case belongs to another binding");
  }
  assert.deepEqual(packet.control, { selector: control, visible: true, enabled: true }, "public remote mask action is missing");
  verify(packet.witness, definition);
  return { binding: { ...before }, viewerEvidence: [{
    workflow: definition.workflow, case: definition.name, invocation: before.invocation, source: "dicomweb", control,
    tier: "C", provider: "cpu", tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
    forced: false, outcome: "observed", visible: true, enabled: true, settled: true, routeWitness: packet.witness,
  }], scopedObservations: [] };
}
