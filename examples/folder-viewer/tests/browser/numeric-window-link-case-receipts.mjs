/* global mprCell */
import { viewerAction } from "./viewer-tool.mjs";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const numericWindowLinkCase = Object.freeze({
  workflow: "window-link-numeric", invocation: "window-link/physical-browser", case: "file-row-pair-native-canvas",
  script: "examples/folder-viewer/tests/browser/window-link.mjs", source: "local", control: "#link-window", tier: "C",
});
export const numericWindowLinkArgs = ["--browser", "--viewer", "$viewer_browser_binary"];

const digest = /^[0-9a-f]{64}$/u;
const nonce = /^[0-9a-f]{32}$/u;
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const nativeWindow = ["200", "1000", "LINEAR_EXACT"];
const completion = "window link sends the numeric window: all observed cases green";
const markers = ["reset-pair-and-function: green", "file-row-pair: green", "region-focus-change: green", completion];

export function isNumericWindowRequest(headers) {
  return headers["x-ocelli-window-center"] === nativeWindow[0] && headers["x-ocelli-window-width"] === nativeWindow[1] &&
    headers["x-ocelli-window-function"] === nativeWindow[2];
}

export function verifyNumericWindowLink(witness) {
  assert.deepEqual(witness.control, { selector: numericWindowLinkCase.control, visible: true, enabled: true });
  assert.deepEqual(witness.selected, ["false", "true"], "the public Link Window item did not enable numeric linking");
  const { initial, latest, target } = witness;
  for (const [cell, file] of [[0, "A"], [1, "B"]]) {
    for (const phase of [initial, latest]) {
      const frame = phase[cell];
      assert.deepEqual([frame.cell, frame.file, frame.series, frame.sop, frame.frame, frame.index],
        [cell, `WL-${file}.dcm`, `2.25.27410${cell + 1}`, `2.25.2740${cell + 1}`, 0, 0]);
      assert(frame.current && frame.canvas2d && typeof frame.held === "string" && frame.held.length > 0,
        "missing visible, current CPU stack canvas");
      assert.deepEqual(frame.extent, [32, 32]);
      assert(Number.isSafeInteger(frame.revision) && frame.revision > 0);
    }
    assert.equal(initial[cell].held, latest[cell].held, "the linked action replaced a held source image");
    assert(latest[cell].revision > initial[cell].revision, "the linked action did not repaint the held frame");
    assert.notDeepEqual(initial[cell].pixels, latest[cell].pixels);
    // PS3.3 C.11.2.1.2.2. WL-A and WL-B use HU -800 and 40.
    // LINEAR_EXACT at 200/1000 maps to 0 and round(0.34 * 255).
    assert.deepEqual(latest[cell].pixels, [[0, 0, 0, 255], [87, 87, 87, 255]]);
  }
  assert.notEqual(latest[0].held, latest[1].held);
  assert.equal(witness.sourceFocus, 0);
  assert.equal(witness.targetCorner, "WW 1000  WL 200  manual");
  assert.deepEqual(target, { path: "POST /preview", file: latest[1].held, frame: "0", requested: nativeWindow,
    status: 200, mime: "application/octet-stream", shape: [32, 32, 1], length: 1024, responseFrame: "0",
    responded: nativeWindow, pixels: [0, 87], indexed: false, preset: false },
  "native preview did not paint the copied numeric window on the held target");
}

export function captureNumericWindowFrames(page) {
  return page.evaluate(() => [0, 1].map(cell => {
    const vp = viewports[cell], image = currentImage(vp), context = vp.viewContext, canvas = vp.dom.canvas;
    const rgba = x => context ? Array.from(context.getImageData(x, 16, 1, 1).data) : null;
    return { cell, file: image?.file.name, series: image?.info.seriesUid, sop: image?.info.sopInstanceUid,
      frame: image?.frame, index: vp.viewIndex, held: image && filePosts.get(image.file), revision: vp.paintedRevision,
      current: Boolean(image && vp.paintedImage === image && !remoteOwns(vp) && !mprCell(vp) && !vp.tileMode &&
        canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })),
      canvas2d: context instanceof CanvasRenderingContext2D && context.canvas === canvas,
      extent: [canvas.width, canvas.height], pixels: [rgba(8), rgba(24)] };
  }));
}

export async function createNumericWindowLinkObserver({ runId, viewerUrl, binary, assets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const binarySha256 = hash(await readFile(binary));
  let witness;
  return {
    async reach(page) {
      await viewerAction(page.locator("#link"), "click");
      const control = await observeImagesControl(page, viewerUrl, page, numericWindowLinkCase.control);
      const button = page.locator(numericWindowLinkCase.control);
      const before = await button.getAttribute("aria-checked");
      await button.click();
      const after = await button.getAttribute("aria-checked");
      if (await page.locator("#link-menu").isVisible()) await page.keyboard.press("Escape");
      witness = { control, selected: [before, after] };
    },
    settle(result) {
      Object.assign(witness, result);
      verifyNumericWindowLink(witness);
    },
    async finish() {
      verifyNumericWindowLink(witness);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      assert.equal(hash(await readFile(binary)), binarySha256);
      const { invocation, case: name } = numericWindowLinkCase;
      return receiptPrefix + JSON.stringify({ invocation, name, runId, servedAssetsSha256, binarySha256, witness,
        fullSummarySha256: hash(markers.join("\n")) });
    },
  };
}

export function normalizeNumericWindowLink(stdout, { before, after, status, signal }) {
  assert.deepEqual([status, signal], [0, null]);
  assert.deepEqual(after, before, "numeric window link binding changed");
  const { workflow, invocation, script, case: name, source, control, tier } = numericWindowLinkCase;
  assert.deepEqual([before.invocation, before.script, before.pilot], [invocation, script, false]);
  assert.match(before.tree, /^[0-9a-f]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const lines = stdout.split(/\r?\n/u);
  const rows = lines.filter(line => line.startsWith(receiptPrefix));
  assert.equal(rows.length, 1);
  let prior = -1;
  for (const marker of [...markers, rows[0]]) {
    const index = lines.indexOf(marker);
    assert(index > prior && index === lines.lastIndexOf(marker), "missing unique completed standing window link result");
    prior = index;
  }
  const record = JSON.parse(rows[0].slice(receiptPrefix.length));
  assert.deepEqual([record.invocation, record.name, record.fullSummarySha256], [invocation, name, hash(markers.join("\n"))]);
  for (const key of ["runId", "binarySha256", "servedAssetsSha256"]) assert.equal(record[key], before[key]);
  verifyNumericWindowLink(record.witness);
  return { binding: before, viewerEvidence: [{ workflow, invocation, case: name, control, source, tier, provider: "cpu",
    tree: before.tree, artifactDigest: before.artifactDigest, exit: status, visible: true, enabled: true, settled: true,
    forced: false, outcome: "observed", acquisitionScope: "full-standing",
    fullSummarySha256: record.fullSummarySha256, routeWitness: record.witness }], scopedObservations: [] };
}
