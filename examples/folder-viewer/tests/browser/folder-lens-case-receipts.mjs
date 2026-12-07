/* global sourceMode */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "view-tools/folder-lens";
const script = "examples/folder-viewer/tests/browser/view-tools.mjs";
const name = "folder-acquired-lens-place-invert-remove";
export const folderLensControl = "#toggle-lens";
export const folderFixture = "v-00.dcm";
const fixtureSha256 = "38bc1e320156c8083d8d250323b5bd0a1b29572350b8a922c0f40b9e6b063e08";
const nonce = /^[a-f0-9]{32}$/u;
const digest = /^[a-f0-9]{64}$/u;
const hash = data => createHash("sha256").update(data).digest("hex");
const rgba = value => [value, value, value, 255];
const offsets = [-32, 0, 32];

export async function observeFolderLens(page, stage, previous = null) {
  if (stage === "inverted" || stage === "removed") {
    assert(Array.isArray(previous?.sourcePixels), "missing preceding settled Lens sample");
  }
  // Playwright polls the predicate synchronously. A promise would look
  // truthy even when it later resolved to null during a transient paint.
  // Pin the File object beside the synchronous sample and hash it after.
  const result = await page.waitForFunction(({ stage, previous, offsets }) => {
    const vp = activeViewport();
    if (!vp?.dom) return null;
    const image = currentImage(vp), picture = vp.dom.canvas;
    const context = vp.viewContext, node = vp.dom.lens, lens = vp.lens;
    if (sourceMode !== "folder" || !image || image !== vp.paintedImage || !vp.paintedRaster ||
        vp.cell !== 0 || vp.mprMode || vp.tileMode || remoteOwns(vp) || !filePosts.get(image.file) ||
        !(context instanceof window.CanvasRenderingContext2D) || context.canvas !== picture ||
        !picture.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) ||
        picture.width !== 48 || picture.height !== 32) return null;
    const basis = {
      file: image.file.name, series: image.info.seriesUid, sop: image.info.sopInstanceUid,
      frame: image.frame, index: vp.viewIndex, cell: vp.cell, source: sourceMode, held: filePosts.get(image.file),
      paint: vp.paintedRevision, invert: vp.invert, sourceExtent: [picture.width, picture.height],
      scale: [vp.cssScaleX, vp.cssScaleY], rotation: vp.rotation, flip: [vp.flipH, vp.flipV],
      pressed: document.getElementById("toggle-lens").getAttribute("aria-pressed"),
      armed: vp.lensArmed, marks: vp.dom.ink.querySelectorAll("[data-id]").length,
      draft: typeof draft !== "undefined" && draft !== null,
    };
    const capture = snapshot => ({ file: image.file, snapshot });
    if (stage === "ready") {
      return !lens && !vp.lensArmed && !vp.invert && basis.scale.every(value => value === 1) ? capture(basis) : null;
    }
    if (!node || node.parentNode !== vp.dom.cell) return null;
    if (stage === "removed") {
      if (lens || !node.hidden || node.checkVisibility() || vp.lensArmed || !vp.invert) return null;
      return capture({ ...basis, hidden: true, picture: previous.sourcePixels.map(([x, y]) =>
        Array.from(context.getImageData(x, y, 1, 1).data)) });
    }
    if (!lens || node.hidden || !node.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) ||
        vp.lensArmed || node.width !== 500 || node.height !== 500) return null;
    const lensContext = node.getContext("2d");
    if (!(lensContext instanceof window.CanvasRenderingContext2D) || lensContext.canvas !== node ||
        !node.classList.contains("lens")) return null;
    if (previous && !(vp.invert && basis.paint > previous.paint && node.dataset.lensStamp !== previous.stamp)) return null;
    // Square pixels, scale 1, factor 2 and DPR 2 put the centre of the lens
    // texel at (offset + 0.5) / 4 source pixels from the pointer.
    const sourcePixels = offsets.map(offset => [Math.floor(lens.x + (offset + 0.5) / 4), Math.floor(lens.y + 0.5 / 4)]);
    return capture({ ...basis, stamp: node.dataset.lensStamp, lens: { ...lens }, sourcePixels,
      extent: [node.width, node.height], css: [node.style.width, node.style.height], dpr: window.devicePixelRatio,
      ownedCanvas2d: true, visible: true,
      picture: sourcePixels.map(([x, y]) => Array.from(context.getImageData(x, y, 1, 1).data)),
      disc: offsets.map(offset => Array.from(lensContext.getImageData(250 + offset, 250, 1, 1).data)),
    });
  }, { stage, previous, offsets }, { timeout: 20000 });
  try {
    return await result.evaluate(async ({ file, snapshot }) => {
      const sha = await window.crypto.subtle.digest("SHA-256", await file.arrayBuffer());
      const fileSha256 = Array.from(new Uint8Array(sha), byte => byte.toString(16).padStart(2, "0")).join("");
      return { ...snapshot, fileSha256 };
    });
  } finally {
    await result.dispose();
  }
}

export async function nativeFolderLensPreviews(responses, state) {
  const found = new Map();
  for (const response of responses) {
    const request = response.request(), headers = request.headers();
    const inverted = headers["x-ocelli-invert"];
    if (request.method() !== "POST" || headers["x-ocelli-file"] !== state.held ||
        headers["x-ocelli-frame"] !== "0" || response.status() !== 200 ||
        (inverted !== undefined && inverted !== "1") ||
        await response.headerValue("x-ocelli-channels") !== "1" ||
        await response.headerValue("x-ocelli-width") !== "48" ||
        await response.headerValue("x-ocelli-height") !== "32") continue;
    const key = inverted === "1";
    if (found.has(key)) continue;
    const gray = await response.body();
    assert.equal(gray.length, 48 * 32);
    found.set(key, { held: state.held, frame: 0, invert: key, extent: [48, 32], bytes: gray.length,
      pixels: state.sourcePixels.map(([x, y]) => gray[y * 48 + x]) });
  }
  return [found.get(false), found.get(true)];
}

export function verifyFolderLens(witness) {
  const { folderControl, control, ready, armed, placed, inverted, removed, previews } = witness;
  assert.deepEqual(folderControl, { selector: "#source-folder", visible: true, enabled: true });
  assert.deepEqual(control, { selector: folderLensControl, visible: true, enabled: true });
  assert.deepEqual(armed, { pressed: "true", armed: true });
  assert(!Object.hasOwn(witness, "tier"), "Folder lens canvas carries no renderer tier");
  for (const state of [ready, placed, inverted, removed]) {
    assert(!Object.hasOwn(state, "tier"));
    assert.deepEqual([state.source, state.file, state.series, state.sop, state.frame, state.index, state.cell],
      ["folder", folderFixture, "2.25.283201", "2.25.283200.1", 0, 0, 0], "wrong acquired Folder identity");
    assert.equal(state.fileSha256, fixtureSha256, "held bytes differ from the generated Part 10 file");
    assert.match(state.held, /^\S{1,100}$/u);
    assert.equal(state.held, ready.held, "native file ID changed while lens was in use");
    assert(Number.isSafeInteger(state.paint) && state.paint > 0);
    assert.deepEqual(state.sourceExtent, [48, 32]);
    assert.deepEqual(state.scale, [1, 1]);
    assert.deepEqual([state.rotation, state.flip, state.marks, state.draft, state.armed], [0, [false, false], 0, false, false]);
  }
  assert.deepEqual([ready.pressed, placed.pressed, inverted.pressed, removed.pressed], ["false", "true", "true", "false"]);
  assert.deepEqual([ready.invert, placed.invert, inverted.invert, removed.invert], [false, false, true, true]);
  assert.equal(placed.paint, ready.paint, "placing Lens unexpectedly changed the acquired paint");
  assert(inverted.paint > placed.paint && removed.paint === inverted.paint, "invert did not repaint the same acquired frame");
  assert.equal(removed.hidden, true, "the visible lens stayed after removal");
  assert.deepEqual(inverted.lens, placed.lens, "invert moved the placed lens");
  assert.match(placed.stamp, /^[-.\d|]+$/u);
  assert.match(inverted.stamp, /^[-.\d|]+$/u);
  assert.notEqual(inverted.stamp, placed.stamp, "lens backing did not repaint");
  const { x, y, radius, factor } = placed.lens;
  assert(Math.abs(x - 14.5) <= 0.51 && Math.abs(y - 16.5) <= 0.51 && radius === 125 && factor === 2);
  const coordinates = offsets.map(offset => [Math.floor(x + (offset + 0.5) / 4), Math.floor(y + 0.5 / 4)]);
  assert.equal(previews.length, 2);
  for (const [index, state] of [placed, inverted].entries()) {
    assert.deepEqual([state.extent, state.css, state.dpr, state.ownedCanvas2d, state.visible],
      [[500, 500], ["250px", "250px"], 2, true, true], "lens backing or DPR changed");
    assert.deepEqual(state.sourcePixels, coordinates, "sampled the wrong nearest-neighbour positions");
    // volumeSlice(0) stores 1024 + 10*x. PS3.3 C.11.2.1.2.2 LINEAR C40/W400
    // after intercept -1024 has low -160 and high 239. Probes are interior.
    const samples = coordinates.map(([column]) => {
      const linear = (10 * column + 160) * 255 / 399;
      return Math.round(index === 0 ? linear : 255 - linear);
    });
    assert.deepEqual(previews[index], { held: ready.held, frame: 0, invert: index === 1,
      extent: [48, 32], bytes: 1536, pixels: samples }, "missing exact held native preview samples");
    assert.deepEqual(state.picture, samples.map(rgba), "painted Folder pixels disagree with the held preview");
    assert.deepEqual(state.disc, samples.map(rgba), "physical lens pixels disagree with the independently windowed fixture");
  }
  assert.deepEqual(removed.picture, inverted.picture, "removing the lens changed the acquired canvas");
}

export async function folderLensReceipt({ runId, viewerUrl, binary, assets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const binarySha256 = hash(await readFile(binary));
  return {
    async finish(witness) {
      verifyFolderLens(witness);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      assert.equal(hash(await readFile(binary)), binarySha256);
      console.log(receiptPrefix + JSON.stringify({ invocation, name, runId, servedAssetsSha256, binarySha256, witness }));
    },
  };
}

export function normalizeFolderLens(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "Folder Lens exited before settlement");
  assert.equal(signal, null, "Folder Lens was interrupted");
  assert.deepEqual(after, before, "Folder Lens binding changed");
  assert.equal(before.invocation, invocation);
  assert.equal(before.script, script);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const rows = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(rows.length, 1);
  const [row] = rows;
  assert.equal(row.name, name);
  assert(!Object.hasOwn(row, "tier") && !Object.hasOwn(row, "provider"));
  for (const key of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) assert.equal(row[key], before[key]);
  verifyFolderLens(row.witness);
  return { binding: before, viewerEvidence: [{
    workflow: "stack-magnify-lens", invocation, case: name, source: "local", providerScope: "stack-ui-canvas",
    control: folderLensControl, tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
    visible: true, enabled: true, settled: true, forced: false, outcome: "observed",
    routeWitness: row.witness,
  }] };
}
