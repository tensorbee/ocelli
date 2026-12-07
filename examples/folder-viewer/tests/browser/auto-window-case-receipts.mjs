/* global mprCell, sourceMode */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { afterKeepProblems, starvedProblems } from "./auto.mjs";
import { localPreviewRequest } from "./local-window-case-receipts.mjs";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const autoWindowInvocation = "auto/default";
export const autoWindowScript = "examples/folder-viewer/tests/browser/auto.mjs";
export const autoWindowControl = "#source-folder";
export const autoWindowCases = {
  changed: { workflow: "auto-window-changed-file", case: "folder-rewrite-reopen-pooled-window",
    series: "2.25.22712", file: "s2-00.dcm", size: 32, suffix: "  Auto window" },
  fallback: { workflow: "auto-window-per-image", case: "folder-native-per-image-cache-fallback",
    series: "2.25.22721", file: "big-00.dcm", size: 256, suffix: "  Auto window, this image" },
};
const digest = /^[a-f0-9]{64}$/u;

export async function chooseObservedFolder(page, folder, url) {
  const action = await observeImagesControl(page, url, page, autoWindowControl);
  const chooser = page.waitForEvent("filechooser");
  await page.locator(autoWindowControl).click();
  await (await chooser).setFiles(folder);
  return action;
}

export function watchAutoPreviews(page, url) {
  const origin = new URL(url).origin, replies = [];
  page.on("response", reply => {
    const address = new URL(reply.url());
    if (address.origin === origin && address.pathname === "/preview" && reply.request().method() === "POST") replies.push(reply);
  });
  return replies;
}

export async function captureAutoFrame(page, replies, kind) {
  const target = autoWindowCases[kind];
  const { shown, accepted } = await page.evaluate(({ size, kind }) => {
    const vp = activeViewport(), image = currentImage(vp), canvas = vp.dom.canvas, context = vp.viewContext;
    const centre = size / 2;
    const pixels = [centre, centre + 3].map(x => context instanceof CanvasRenderingContext2D && canvas.width === size &&
      canvas.height === size ? Array.from(context.getImageData(x, centre, 1, 1).data) : null);
    const shown = { series: image?.info?.seriesUid, sop: image?.info?.sopInstanceUid, file: image?.file?.name, frame: image?.frame,
      held: filePosts.get(image?.file), generation: currentGeneration, index: vp.viewIndex, revision: vp.paintedRevision,
      extent: [canvas.width, canvas.height], pixels, corner: vp.dom.cell.querySelector(".overlay.br").textContent.split("\n")[0],
      current: sourceMode === "folder" && vp.paintedImage === image && !vp.tileMode && !remoteOwns(vp) && !mprCell(vp) &&
        canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }),
      nativeCanvas: context instanceof CanvasRenderingContext2D && context.canvas === canvas,
      fault: vp.dom.fault.hidden ? "" : vp.dom.fault.textContent };
    const accepted = kind === "fallback" && shown.current
      ? window.__autoAcceptedPreview?.(image, vp.grey, size) : null;
    return { shown, accepted };
  }, { size: target.size, kind });
  if (kind === "fallback") return { shown, native: accepted ?? undefined };
  const response = replies.findLast(reply => {
    const { file, frame } = localPreviewRequest(reply.request());
    const headers = reply.headers();
    return file === shown.held && frame === String(shown.frame) && reply.status() === 200 &&
      shown.corner.startsWith(`WW ${headers["x-ocelli-window-width"]}  WL ${headers["x-ocelli-window-center"]}  `);
  });
  let native;
  if (response) {
    const headers = response.headers(), bytes = await response.body();
    const centre = target.size / 2;
    native = { ...localPreviewRequest(response.request()), status: response.status(), mime: headers["content-type"],
      extent: [Number(headers["x-ocelli-width"]), Number(headers["x-ocelli-height"]), Number(headers["x-ocelli-channels"])],
      length: bytes.length, responseFrame: headers["x-ocelli-frame"],
      window: [headers["x-ocelli-window-width"], headers["x-ocelli-window-center"]],
      pixels: [bytes[centre * target.size + centre], bytes[centre * target.size + centre + 3]] };
  }
  return { shown, native };
}

export function verifyAutoWindowWitness(kind, witness) {
  const target = autoWindowCases[kind], { shown, native, observation } = witness;
  assert.equal(shown.series, target.series);
  assert.equal(shown.file, target.file);
  assert.equal(shown.sop, target.series + ".0");
  assert.equal(shown.index, 0);
  assert.equal(shown.frame, 0);
  assert.ok(shown.current && shown.fault === "" && typeof shown.held === "string");
  if (kind === "changed") assert(shown.held.length > 0);
  assert.ok(Number.isSafeInteger(shown.revision) && shown.revision > 0);
  assert.deepEqual(shown.extent, [target.size, target.size]);
  assert.equal(shown.pixels.length, 2);
  for (const [r, g, b, alpha] of shown.pixels) {
    assert.ok(Number.isInteger(r) && r >= 0 && r <= 255 && r === g && g === b && alpha === 255);
  }
  assert.ok(shown.corner.endsWith(target.suffix));
  if (kind === "changed") {
    assert.deepEqual(afterKeepProblems(observation), [], "changed tile and retained/recomputed pool must match the fixture");
    assert.equal(observation.reopened.line, shown.corner);
    assert.equal(observation.reopened.grey, shown.pixels[0][0]);
    assert.ok(Number.isSafeInteger(witness.beforeGeneration) && shown.generation > witness.beforeGeneration);
  } else {
    assert.deepEqual(starvedProblems(observation), []);
    assert.equal(observation.first.line, shown.corner);
    assert.equal(witness.cacheMiB, 1);
    assert.ok(witness.failedSeriesWindows > 0 && observation.replies > 0);
  }
  if (!native || !shown.nativeCanvas) return { reason: "The visible frame lacks an exact accepted native preview witness." };
  if (kind === "fallback") {
    assert.equal(native.owner, shown.file);
    assert.equal(native.currentPixels, true);
    assert.equal(native.explicitWindow, false);
    assert.equal(native.auto, "image");
    assert.equal(native.fn, "LINEAR_EXACT");
    if (native.source === "held") assert.match(native.file, /^[0-9a-f]+\.[0-9a-f]+$/u);
    else {
      assert.equal(native.source, "body");
      assert.equal(native.file, null);
    }
  } else assert.equal(native.file, shown.held);
  assert.deepEqual([native.path, native.frame, native.responseFrame, native.status, native.mime],
    ["POST /preview", "0", "0", 200, "application/octet-stream"]);
  assert.deepEqual(native.extent, [target.size, target.size, 1]);
  assert.equal(native.length, target.size * target.size);
  assert.deepEqual(native.pixels, shown.pixels.map(value => value[0]));
  const label = /^WW (\S+) {2}WL (\S+) {2}Auto window/u.exec(shown.corner);
  assert.ok(label && Number.isFinite(Number(label[1])) && Number.isFinite(Number(label[2])));
  assert.deepEqual(native.window.map(Number), label.slice(1).map(Number));
  return { tier: "C", provider: "cpu" };
}

export async function createAutoWindowObserver(runId, binary, assets) {
  assert.match(runId, /^[a-f0-9]{32}$/u);
  const packets = new Map();
  const binarySha256 = createHash("sha256").update(await readFile(binary)).digest("hex");
  return {
    async begin(kind, page, url) {
      assert(!packets.has(kind));
      const servedAssetsSha256 = await observeServedAssets(url, assets);
      const replies = watchAutoPreviews(page, url);
      return {
        async finish(action, payload) {
          assert.deepEqual(await observeServedAssets(url, assets), servedAssetsSha256);
          assert.deepEqual(action, { selector: autoWindowControl, enabled: true, visible: true });
          verifyAutoWindowWitness(kind, payload);
          packets.set(kind, { runId, invocation: autoWindowInvocation, servedAssetsSha256, binarySha256,
            name: autoWindowCases[kind].case, action, payload });
        },
        replies,
      };
    },
    print() {
      for (const kind of ["changed", "fallback"]) {
        assert(packets.has(kind));
        console.log(receiptPrefix + JSON.stringify(packets.get(kind)));
      }
    },
  };
}

export function normalizeAutoWindow(stdout, { before, after, status, signal }) {
  assert.deepEqual([status, signal], [0, null]);
  assert.deepEqual(after, before);
  assert.deepEqual([before.invocation, before.script], [autoWindowInvocation, autoWindowScript]);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, /^[a-f0-9]{32}$/u);
  for (const key of ["artifactDigest", "binarySha256", "scriptSha256", "servedAssetsSha256", "acquisitionDigest"]) {
    assert.match(before[key], digest);
  }
  const packets = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.deepEqual(packets.map(packet => packet.name), Object.values(autoWindowCases).map(value => value.case));
  const viewerEvidence = [], scopedObservations = [];
  for (const [at, kind] of ["changed", "fallback"].entries()) {
    const packet = packets[at];
    for (const key of ["invocation", "runId", "binarySha256", "servedAssetsSha256"]) assert.equal(packet[key], before[key]);
    assert.deepEqual(packet.action, { selector: autoWindowControl, visible: true, enabled: true });
    const provider = verifyAutoWindowWitness(kind, packet.payload), target = autoWindowCases[kind];
    const row = { tree: before.tree, artifactDigest: before.artifactDigest, invocation: before.invocation, source: "local",
      workflow: target.workflow, case: target.case, control: autoWindowControl, exit: status, settled: true,
      visible: true, enabled: true, forced: false, outcome: provider.tier ? "observed" : "unmeasured",
      routeWitness: packet.payload, ...provider };
    (provider.tier ? viewerEvidence : scopedObservations).push(row);
  }
  return { binding: before, viewerEvidence, scopedObservations };
}
