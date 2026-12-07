/* global sourceMode, planeToken, frameUid */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const linkedInvocation = "view-tools/default";
export const linkedScript = "examples/folder-viewer/tests/browser/view-tools.mjs";
export const linkedProviderScope = "native-link-svg";
const frameOfReference = "2.25.283000";
const coordinate = [64.5, 0.5, 64.5, 47.5 / 0.7 + 0.5];
const nonce = /^[a-f0-9]{32}$/u;
const digest = /^[a-f0-9]{64}$/u;
export const linkedActions = {
  cut: { name: "folder-linked-slice-intersection", workflow: "linked-slice-intersection", control: "#toggle-sliceinter" },
  grid: { name: "folder-linked-overlay-grid", workflow: "linked-overlay-grid", control: "#toggle-overlaygrid" },
};
const heldFrames = [
  { cell: 0, file: "g1-0.dcm", sop: "2.25.283051", series: "2.25.283052",
    geometry: [0, 0, 0, 1, 0, 0, 0, 1, 0, 0.7, 0.5, 96, 128] },
  { cell: 1, file: "g2-0.dcm", sop: "2.25.283053", series: "2.25.283054",
    geometry: [32, 0, 50, 0, 1, 0, 0, 0, -1, 0.7, 0.5, 128, 96] },
];

const sameLine = (left, right) => Array.isArray(left) && left.length === 4 && left.every(
  (value, at) => Number.isFinite(value) && Math.abs(value - right[at]) <= 1e-9);
const tuple = keys => Object.keys(keys).sort();

export async function waitForHeldGeometry(page) {
  const wait = await page.waitForFunction(() => sourceMode === "folder" && activeViewport()?.cell === 0 &&
    [0, 1].every(cell => {
      const vp = viewports[cell], image = vp?.paintedImage;
      return image && currentImage(vp) === image && vp.paintedRaster && filePosts.get(image.file);
    }), null, { timeout: 15000 });
  await wait.dispose();
}

export async function observeLinkedSvg(page, purpose) {
  return page.evaluate(purpose => {
    const frames = [0, 1].map(cell => {
      const vp = viewports[cell], image = vp.paintedImage;
      if (currentImage(vp) !== image || vp.mprMode || remoteOwns(vp) || !vp.paintedRaster) return null;
      return { cell, file: image.file.name, held: filePosts.get(image.file), frame: image.frame, index: vp.viewIndex,
        sop: image.info.sopInstanceUid, series: image.info.seriesUid, frameOfReference: frameUid(image),
        plane: planeToken(image) };
    });
    const vp = viewports[0];
    const nodes = purpose === "cut" ? vp.dom.cutLines.get(1) : vp.dom.gridLines.get(viewports[1].paintedImage);
    const svg = vp.dom.refs;
    return {
      source: sourceMode,
      activeCell: activeViewport()?.cell,
      frames,
      pressed: document.querySelector(purpose === "cut" ? "#toggle-sliceinter" : "#toggle-overlaygrid")
        ?.getAttribute("aria-pressed") === "true",
      strokes: (nodes ?? []).map(node => {
        const style = window.getComputedStyle(node);
        return {
          layerOwned: node.parentNode === svg && node instanceof window.SVGLineElement,
          visible: svg.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) &&
            style.display !== "none" && style.visibility === "visible" && Number(style.opacity) > 0 &&
            style.stroke !== "none" && Number.parseFloat(style.strokeWidth) > 0,
          coordinates: ["x1", "y1", "x2", "y2"].map(key => {
            const value = node.getAttribute(key);
            return value !== null && value !== "" ? Number(value) : null;
          }),
        };
      }),
    };
  }, purpose);
}

export function verifyLinkedGeometry(purpose, witness) {
  const { scene, route } = witness;
  assert.deepEqual(tuple(witness), ["route", "scene"]);
  assert.deepEqual(tuple(scene), ["activeCell", "frames", "pressed", "source", "strokes"]);
  assert.deepEqual(tuple(route), ["body", "method", "path", "reply", "sameOrigin", "status"]);
  assert.equal(scene.source, "folder");
  assert.equal(scene.activeCell, 0);
  assert.equal(scene.pressed, true);
  assert.equal(scene.frames.length, heldFrames.length);
  for (const [at, expected] of heldFrames.entries()) {
    const { held, plane, ...frame } = scene.frames[at];
    const { geometry, ...identity } = expected;
    assert.deepEqual(frame, { ...identity, index: 0, frame: 0, frameOfReference });
    assert.match(held, /^(?:0|[1-9a-f][0-9a-f]{0,15})\.(?:0|[1-9a-f][0-9a-f]{0,15})$/u, "missing held fixture owner");
    assert(typeof plane === "string" && /^(?:-?[0-9.]+(?:e[+-]?[0-9]+)?)(?:,-?[0-9.]+(?:e[+-]?[0-9]+)?){12}$/iu.test(plane),
      "missing native normalized plane");
    assert.deepEqual(plane.split(",").map(Number), geometry);
  }
  const [target, source] = scene.frames;
  assert.notEqual(target.held, source.held);
  assert.equal(target.held.split(".")[0], source.held.split(".")[0]);
  assert.equal(route.path, "/link");
  assert.equal(route.method, "POST");
  assert.equal(route.sameOrigin, true);
  assert.equal(route.status, 200);
  const sourceRows = route.body.split("\n").filter(line => line.startsWith("source "));
  const targetRows = route.body.split("\n").filter(line => line.startsWith("target 0 "));
  const expectedSource = `source 1 ${purpose} ${frameOfReference} ${source.plane}`;
  assert.equal(sourceRows.filter(line => line === expectedSource).length, 1);
  assert.equal(targetRows.length, 1);
  assert.deepEqual(targetRows[0].split(" ").slice(4), [frameOfReference, target.plane]);
  assert.match(targetRows[0], /^target 0 0 [01] /u, "link did not target the held slice");
  const replyIndex = sourceRows.indexOf(expectedSource);
  assert.equal(route.reply.sources.length, sourceRows.length, "native response changed source ordering");
  const row = route.reply.sources[replyIndex];
  assert.equal(row.cell, 1);
  assert.equal(row.purpose, purpose);
  assert.equal(row.uid, frameOfReference);
  const answers = row.targets.filter(answer => answer.cell === 0);
  assert.equal(answers.length, 1);
  const [answer] = answers;
  assert.equal(answer.index, null);
  assert.equal(answer.reason, "");
  const reversed = [...coordinate.slice(2), ...coordinate.slice(0, 2)];
  assert(sameLine(answer.line, coordinate) || sameLine(answer.line, reversed), "wrong patient-space cut");
  assert.equal(scene.strokes.length, 2);
  for (const stroke of scene.strokes) {
    assert.deepEqual(tuple(stroke), ["coordinates", "layerOwned", "visible"]);
    assert.equal(stroke.layerOwned, true);
    assert.equal(stroke.visible, true);
    assert.deepEqual(stroke.coordinates, answer.line, "SVG did not publish the paired native line");
  }
}

export function createLinkedObserver(runId, binary, assets, viewerUrl) {
  assert.match(runId, nonce);
  const observations = new Map();
  const origin = new URL(viewerUrl).origin;
  return {
    async run(page, expectedClick) {
      const responses = [];
      const capture = response => {
        const address = new URL(response.url());
        if (address.origin === origin && address.pathname === "/link" && address.search === "" &&
            response.request().method() === "POST") responses.push(response);
      };
      page.on("response", capture);
      try {
        for (const [purpose, action] of Object.entries(linkedActions)) {
          const control = await observeImagesControl(page, viewerUrl, page, action.control);
          const from = responses.length;
          await expectedClick(purpose);
          const scene = await observeLinkedSvg(page, purpose);
          assert(scene.frames[1], "the held cutting source changed");
          const [response] = responses.slice(from).filter(response => response.request().postData()
            ?.split("\n").includes(`source 1 ${purpose} ${frameOfReference} ${scene.frames[1].plane}`));
          assert(response, "no completed native link response for the observed action");
          const route = { method: response.request().method(), path: new URL(response.url()).pathname,
            sameOrigin: new URL(response.url()).origin === origin, status: response.status(),
            body: response.request().postData(), reply: await response.json() };
          const witness = { scene, route };
          verifyLinkedGeometry(purpose, witness);
          observations.set(action.name, { name: action.name, control, witness });
        }
      } finally {
        page.off("response", capture);
      }
    },
    async finish(print = console.log) {
      assert.equal(observations.size, 2, "missing named geometry action");
      const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
      const hash = createHash("sha256");
      for await (const chunk of createReadStream(binary)) hash.update(chunk);
      const binarySha256 = hash.digest("hex");
      for (const observation of observations.values()) {
        print(receiptPrefix + JSON.stringify({ ...observation, runId, servedAssetsSha256, binarySha256 }));
      }
    },
  };
}

export function normalizeLinkedGeometry(output, { before, after, status, signal }) {
  assert.equal(status, 0, "standing browser invocation did not pass directly");
  assert.equal(signal, null);
  assert.deepEqual(after, before, "the run changed source or artifacts");
  assert.equal(before.invocation, linkedInvocation);
  assert.equal(before.script, linkedScript);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const packets = output.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(packets.length, 2);
  let held;
  const viewerEvidence = Object.entries(linkedActions).map(([purpose, action]) => {
    const rows = packets.filter(packet => packet.name === action.name);
    assert.equal(rows.length, 1, "missing, duplicated or unrecognized geometry action");
    const [row] = rows;
    assert.deepEqual(tuple(row), ["binarySha256", "control", "name", "runId", "servedAssetsSha256", "witness"]);
    for (const key of ["runId", "binarySha256", "servedAssetsSha256"]) assert.equal(row[key], before[key]);
    assert.deepEqual(row.control, { selector: action.control, visible: true, enabled: true });
    verifyLinkedGeometry(purpose, row.witness);
    if (held) assert.deepEqual(row.witness.scene.frames, held, "actions used different held fixture owners");
    held = row.witness.scene.frames;
    return {
      workflow: action.workflow, invocation: linkedInvocation, case: action.name, source: "local", tree: before.tree,
      artifactDigest: before.artifactDigest, exit: status, control: action.control, visible: true, enabled: true,
      settled: true, outcome: "observed", forced: false, providerScope: linkedProviderScope,
      runId: row.runId, routeWitness: row.witness,
    };
  });
  return { binding: { ...before }, viewerEvidence, scopedObservations: [] };
}
