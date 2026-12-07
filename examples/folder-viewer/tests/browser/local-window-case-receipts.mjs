/* global mprCell */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const localWindowCase = Object.freeze({
  workflow: "window-local-ownership", invocation: "window/default", case: "folder-window-owned-across-slice",
  script: "examples/folder-viewer/tests/browser/window.mjs", source: "local", control: "#tool-wl",
});
const digest = /^[a-f0-9]{64}$/u;
const gray = (soft, lung) => [[soft, soft, soft, 255], [lung, lung, lung, 255]];
const initialWindow = [80, 460, "LINEAR"];
const latestWindow = [172, 575, "LINEAR"];

export function verifyLocalWindowWitness(witness) {
  const { initial, held, settled, oldRequest, oldTerminal, native } = witness;
  for (const [frame, k, window, bytes] of [
    [initial, 0, initialWindow, gray(106, 0)], [held, 1, initialWindow, gray(106, 0)],
    [settled, 1, latestWindow, gray(69, 0)],
  ]) {
    assert.equal(frame.cell, 0);
    assert.equal(frame.seriesUid, "2.25.21301");
    assert.equal(frame.sop, "2.25.21301" + k);
    assert.deepEqual([frame.index, frame.file, frame.frame], [k, `ct-${k}.dcm`, 0]);
    assert(typeof frame.held === "string" && frame.held.length > 0 && frame.current === true,
      "local window did not own the current displayed held frame");
    assert.equal(frame.tool, true, "the Window level tool was not active");
    assert.deepEqual(frame.pixels, bytes);
    assert.deepEqual(frame.override, window);
    assert.deepEqual(frame.extent, [32, 32]);
    assert.equal(frame.corner, `WW ${window[1]}  WL ${window[0]}  manual`);
    assert.equal(frame.fault, "");
    assert(Number.isSafeInteger(frame.revision) && frame.revision > 0);
  }
  assert.notEqual(initial.held, held.held);
  assert.equal(held.held, settled.held);
  assert(held.revision > initial.revision && settled.revision > held.revision, "old paint was reused as a new frame");
  assert.deepEqual(oldRequest, { path: "POST /preview", file: initial.held, frame: "0",
    center: "172", width: "575", fn: "LINEAR" }, "held request was not for the original frame");
  assert(oldTerminal.kind === "aborted" || (oldTerminal.kind === "completed" && oldTerminal.status === 200),
    "missing terminal disposition for the original held request");
  if (!native) return { reason: "a new native preview for the settled local frame was not observed" };
  assert.deepEqual(native, { ...oldRequest, file: settled.held, status: 200, mime: "application/octet-stream",
    shape: [32, 32, 1], length: 1024, responseFrame: "0", responseWindow: latestWindow, pixels: [69, 0] },
  "the native raster did not match the settled current local frame and window");
  if (![initial, held, settled].every(frame => frame.canvas2d === true)) {
    return { reason: "the current frames lack an owned Canvas2D paint" };
  }
  return { tier: "C", provider: "cpu" };
}

export function captureLocalWindowFrame(page) {
  return page.evaluate(() => {
    const vp = activeViewport(), canvas = vp.dom.canvas, image = currentImage(vp);
    const context = vp.viewContext;
    const rgba = x => context ? Array.from(context.getImageData(x, 16, 1, 1).data) : null;
    return {
      cell: vp.cell, seriesUid: image.info.seriesUid, sop: image.info.sopInstanceUid,
      index: vp.viewIndex, file: image.file.name, frame: image.frame, held: filePosts.get(image.file),
      current: vp.paintedImage === image && !remoteOwns(vp) && !mprCell(vp) && !vp.tileMode &&
        canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }),
      canvas2d: context instanceof CanvasRenderingContext2D && context.canvas === canvas,
      tool: document.getElementById("tool-wl").classList.contains("active"),
      revision: vp.paintedRevision, extent: [canvas.width, canvas.height], pixels: [rgba(24), rgba(8)],
      override: [vp.overrideWindow?.center, vp.overrideWindow?.width, vp.overrideWindow?.fn],
      corner: vp.dom.cell.querySelector(".overlay.br").textContent.split("\n")[0],
      fault: vp.dom.fault.hidden ? "" : vp.dom.fault.textContent,
    };
  });
}

export function localPreviewRequest(request) {
  const headers = request.headers();
  return { path: request.method() + " " + new URL(request.url()).pathname, file: headers["x-ocelli-file"],
    frame: headers["x-ocelli-frame"], center: headers["x-ocelli-window-center"],
    width: headers["x-ocelli-window-width"], fn: headers["x-ocelli-window-function"] };
}

export async function captureLocalPreview(page, viewerUrl, frame) {
  const response = await page.waitForResponse(candidate => {
    const request = localPreviewRequest(candidate.request());
    return new URL(candidate.url()).origin === new URL(viewerUrl).origin &&
      request.path === "POST /preview" && request.file === frame.held && request.frame === String(frame.frame) &&
      request.center === "172" && request.width === "575" && request.fn === "LINEAR";
  }, { timeout: 8000 }).catch(error => {
    if (error.name === "TimeoutError") return null;
    throw error;
  });
  if (!response) return null;
  const headers = response.headers(), bytes = await response.body();
  return { ...localPreviewRequest(response.request()), status: response.status(), mime: headers["content-type"],
    shape: [Number(headers["x-ocelli-width"]), Number(headers["x-ocelli-height"]), Number(headers["x-ocelli-channels"])],
    length: bytes.length, responseFrame: headers["x-ocelli-frame"],
    responseWindow: [Number(headers["x-ocelli-window-center"]), Number(headers["x-ocelli-window-width"]), headers["x-ocelli-window-function"]],
    pixels: [bytes[16 * 32 + 24], bytes[16 * 32 + 8]] };
}

export async function createLocalWindowObserver({ runId, binary, viewerUrl, assets }) {
  assert.match(runId, /^[a-f0-9]{32}$/u);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  let action, witness;
  return {
    async reach(page) {
      action = await observeImagesControl(page, viewerUrl, page, localWindowCase.control);
    },
    settle(seen) {
      verifyLocalWindowWitness(seen);
      witness = seen;
    },
    async finish() {
      assert.deepEqual(action, { selector: localWindowCase.control, visible: true, enabled: true });
      assert(witness);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      const binarySha256 = createHash("sha256").update(await readFile(binary)).digest("hex");
      console.log(receiptPrefix + JSON.stringify({ runId, name: localWindowCase.case, invocation: localWindowCase.invocation,
        action, witness, binarySha256, servedAssetsSha256 }));
    },
  };
}

export function normalizeLocalWindow(stdout, { before, after, status, signal }) {
  assert.deepEqual([status, signal], [0, null]);
  assert.deepEqual(before, after);
  assert.deepEqual([before.invocation, before.script], [localWindowCase.invocation, localWindowCase.script]);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, /^[a-f0-9]{32}$/u);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const lines = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix));
  assert.equal(lines.length, 1);
  const packet = JSON.parse(lines[0].slice(receiptPrefix.length));
  for (const key of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) assert.equal(packet[key], before[key]);
  assert.equal(packet.name, localWindowCase.case);
  assert(!Object.hasOwn(packet, "tier") && !Object.hasOwn(packet, "provider"));
  assert.deepEqual(packet.action, { selector: localWindowCase.control, visible: true, enabled: true });
  const observed = verifyLocalWindowWitness(packet.witness);
  const row = { ...localWindowCase, tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
    visible: true, enabled: true, settled: true, forced: false, routeWitness: packet.witness, ...observed };
  return observed.tier
    ? { binding: before, viewerEvidence: [{ ...row, outcome: "observed" }], scopedObservations: [] }
    : { binding: before, viewerEvidence: [], scopedObservations: [{ ...row, outcome: "unmeasured" }] };
}
