/* global signalCurrent, sourceMode, getComputedStyle */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";
import { observeWaveformAsset } from "./waveform-case-receipts.mjs";

const invocation = "waveform/default";
const script = "examples/folder-viewer/tests/browser/waveform.mjs";
const name = "local-ecg-held-record-caliper";
export const localCaliperCase = Object.freeze({
  workflow: "ecg-readout-caliper", invocation, script, case: name, source: "local", evidenceScope: "caliper-only",
  control: '#ecg-controls button:text-is("Caliper")',
});
const digest = /^[a-f0-9]{64}$/u;
const nonce = /^[a-f0-9]{32}$/u;
const hash = data => createHash("sha256").update(data).digest("hex");
const positive = value => Number.isSafeInteger(value) && value > 0;

export function pinLocalCaliper(page) {
  return page.evaluateHandle(() => {
    const vp = activeViewport();
    return { signal: vp.signal, record: vp.signal.record, canvas: vp.dom.canvas };
  });
}

export function captureLocalCaliper(page, held) {
  return page.evaluate(held => {
    const vp = activeViewport(), owner = vp?.signal, canvas = vp?.dom.canvas;
    if (!owner || !vp.signalDisplayed || !signalCurrent(vp, owner) || !owner.ui ||
        owner.context?.canvas !== canvas || !canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return null;
    const output = document.getElementById("ecg-caliper-readout"), toolbar = document.getElementById("ecg-controls");
    const overlay = owner.overlay, line = overlay?.firstElementChild;
    const ruler = line?.localName === "line" ? {
      attached: overlay.parentNode === vp.dom.frame && overlay.checkVisibility(),
      extent: overlay.getAttribute("viewBox"), stroke: getComputedStyle(line).stroke,
      points: [line.x1.baseVal.value, line.y1.baseVal.value, line.x2.baseVal.value, line.y2.baseVal.value],
    } : null;
    return {
      source: sourceMode, cell: vp.cell, file: owner.image.file.name, frame: owner.image.frame, index: vp.viewIndex,
      sop: owner.image.info.sopInstanceUid, series: owner.image.info.seriesUid, load: vp.loadToken,
      held: owner.fileId, recordSamples: owner.record.samples.length,
      canvas: [canvas.width, canvas.height], dpr: window.devicePixelRatio, amplitude: owner.view.amplitudeScale,
      same: [owner === held.signal, owner.record === held.record, canvas === held.canvas],
      toolbarLocal: !toolbar.hidden && !toolbar.closest("#remote") && owner.ui.caliper === output,
      output: { visible: output.checkVisibility() && output.getBoundingClientRect().width > 0 &&
          output.getBoundingClientRect().height > 0, text: output.textContent },
      ruler, result: owner.caliper ?? null,
    };
  }, held);
}

export function verifyLocalCaliper(witness) {
  const { control, initial, gesture, resize, traces, native, recordRequests, pressed } = witness;
  assert.deepEqual(control, { selector: localCaliperCase.control, visible: true, enabled: true });
  assert.deepEqual(pressed, { armed: "true", cleared: "false" });
  for (const state of [initial, gesture, resize]) {
    assert.deepEqual([state.source, state.cell, state.file, state.frame, state.index, state.sop, state.series],
      ["folder", 0, "synthetic-caliper.dcm", 0, 0, "2.25.265004", "2.25.265005"], "wrong held local Caliper source");
    assert.match(state.held, /^\S{1,100}$/u);
    assert(positive(state.load));
    assert.deepEqual([state.held, state.load, state.recordSamples, state.dpr, state.amplitude],
      [initial.held, initial.load, 1503, 1, 0.5], "the local waveform record changed during Caliper");
    assert.deepEqual(state.same, [true, true, true], "the Caliper changed the owner, recording or canvas");
    assert(state.toolbarLocal === true && state.canvas.length === 2 && state.canvas.every(positive));
  }
  assert.deepEqual(recordRequests, [initial.held], "Caliper refetched or used a different recording");
  assert.deepEqual([native.status, native.transport, native.contentType, native.magic, native.held],
    [200, "held", "application/octet-stream", "WFM1", initial.held]);
  assert.match(native.sha256, digest);
  assert.deepEqual(native.header, { samples: 501, frequency: 500, interpretation: "SS", bits: 16,
    channels: [["I", "mV"], ["II", "mV"], ["III", "mV"]] });
  assert.deepEqual(native.ordinates, Array.from({ length: 3 }, () => [0.5, -1.5, -1.5]));
  assert.deepEqual([initial.result, initial.ruler, initial.output.text], [null, null, ""]);
  assert.deepEqual(gesture.result, { channel: 0, deltaSeconds: 1, deltaValue: 2, unit: "mV" });
  assert.deepEqual(gesture.output, { visible: true, text: "1 s, 2 mV" });
  assert.deepEqual(gesture.canvas, initial.canvas);
  assert.deepEqual([gesture.ruler?.attached, gesture.ruler?.extent, gesture.ruler?.stroke],
    [true, `0 0 ${gesture.canvas.join(" ")}`, "rgb(255, 255, 0)"], "Caliper ruler was not drawn on its own waveform");
  const [x1, y1, x2, y2] = gesture.ruler.points;
  const [width, height] = gesture.canvas;
  assert(x1 >= 0 && x2 <= width && x1 < x2 && y1 >= 0 && y1 < height / 3 && y2 > height * 2 / 3 && y2 < height,
    "Caliper ruler did not follow the actual cross-lane drag");
  assert.notDeepEqual(resize.canvas, gesture.canvas);
  assert.deepEqual(traces, [true, true, true], "the same held waveform did not physically repaint after resize");
  assert.deepEqual([resize.ruler, resize.result, resize.output.text], [null, null, ""], "resize did not clear the ruler");
}

export async function createLocalCaliperObserver({ runId, viewerUrl, binary, assets, waveformSha256 }) {
  assert.match(runId, nonce);
  await observeWaveformAsset(viewerUrl, waveformSha256);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const binarySha256 = hash(await readFile(binary));
  return {
    reach(page) { return observeImagesControl(page, viewerUrl, page, localCaliperCase.control); },
    async finish(witness) {
      verifyLocalCaliper(witness);
      await observeWaveformAsset(viewerUrl, waveformSha256);
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      assert.equal(hash(await readFile(binary)), binarySha256);
      console.log(receiptPrefix + JSON.stringify({ invocation, name, runId, binarySha256, servedAssetsSha256, waveformSha256, witness }));
    },
  };
}

export function normalizeLocalCaliper(stdout, { before, after, status, signal }) {
  assert.deepEqual([status, signal], [0, null], "standing local waveform did not pass directly");
  assert.deepEqual(after, before, "local Caliper binding changed");
  assert.deepEqual([before.invocation, before.script, before.dpr], [invocation, script, 1]);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256", "waveformSha256"]) {
    assert.match(before[key], digest);
  }
  const records = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(records.length, 1);
  const [row] = records;
  assert.equal(row.name, name);
  assert(!Object.hasOwn(row, "tier") && !Object.hasOwn(row, "provider"));
  for (const key of ["invocation", "runId", "binarySha256", "servedAssetsSha256", "waveformSha256"]) assert.equal(row[key], before[key]);
  verifyLocalCaliper(row.witness);
  return { binding: before, viewerEvidence: [{
    workflow: localCaliperCase.workflow, invocation, case: name, source: localCaliperCase.source,
    control: localCaliperCase.control, evidenceScope: localCaliperCase.evidenceScope,
    providerScope: "waveform-ui", tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
    visible: true, enabled: true, settled: true, forced: false, outcome: "observed", routeWitness: row.witness,
  }], scopedObservations: [] };
}
