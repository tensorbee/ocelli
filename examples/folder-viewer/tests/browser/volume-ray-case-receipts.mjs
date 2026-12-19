import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { isDeepStrictEqual } from "node:util";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "volume-ray/default";
const script = "examples/folder-viewer/tests/browser/volume-ray.mjs";
const digest = /^[a-f0-9]{64}$/;
const nonce = /^[a-f0-9]{32}$/;
const hash = value => createHash("sha256").update(value).digest("hex");
const cases = {
  entry: { workflow: "volume-ray", name: "local-volume-ray",
    control: '.cell.active .mpr-bar viewer-select:has(.mpr-select) button[role="combobox"]' },
  camera: { workflow: "volume-ray-camera", name: "local-volume-ray-camera",
    control: '.cell[data-cell="0"] .mpr-plane' },
};
const appearanceCases = {
  transfer: { workflow: "ray-opacity-colour", name: "local-ray-opacity-ramp-stops",
    control: '.cell[data-cell="0"] [data-volume-appearance] viewer-select:has([data-ray-opacity]) button[role="combobox"]',
    companion: '.cell[data-cell="0"] [data-volume-appearance] viewer-select:has([data-ray-colour]) button[role="combobox"]' },
  ambient: { workflow: "ray-ambient-diffuse", name: "local-ray-ambient-shading",
    control: '.cell[data-cell="0"] [data-volume-appearance] [data-ray-ambient]',
    limitation: "ambient changed with diffuse zero; nonzero diffuse remains unmeasured" },
  diffuse: { workflow: "ray-ambient-diffuse", name: "local-ray-diffuse-gradient",
    control: '.cell[data-cell="0"] [data-volume-appearance] [data-ray-diffuse]' },
  clip: { workflow: "ray-patient-clipping", name: "local-ray-patient-clip-flip-remove",
    control: '.cell[data-cell="0"] [data-volume-appearance] [data-ray-control="add"]' },
};
export const pairedRayShadingCase = Object.freeze({
  workflow: "ray-ambient-diffuse", invocation, script, case: "local-ray-independent-ambient-and-diffuse",
  source: "local", control: appearanceCases.ambient.control, companion: appearanceCases.diffuse.control,
});
const positive = value => Number.isSafeInteger(value) && value > 0;
const fit = [0, 0, 0, 0, 1];
const cameraState = raw => [raw.azimuthDeg, raw.elevationDeg, raw.panXmm, raw.panYmm, raw.zoom];
const address = view => [view.viewport, view.generation, view.series, view.residency];

export function verifyRayWitness(view) {
  const { fitted, orbited, panned, zoomed, reset } = view;
  const frames = [fitted, orbited, panned, zoomed, reset];
  for (const [index, frame] of frames.entries()) {
    const raw = frame?.raw;
    assert.ok(frame?.local === true && raw?.kind === "rayFacts" && raw.ok === true &&
      frame.viewport === 0 && raw.viewport === 0, "missing visible local ray");
    assert.ok(positive(frame.series) && positive(frame.generation) && positive(frame.residency) &&
      raw.generation === frame.generation && raw.residencyId === frame.residency &&
      positive(raw.workerNumber), "wrong settled worker ownership");
    assert.deepEqual(address(frame), address(fitted), "source or viewport changed through the camera");
    assert.equal(raw.workerNumber, fitted.raw.workerNumber, "camera changed the worker renderer");
    assert.ok(frame.extent?.length === 2 && frame.extent.every(positive) &&
      positive(frame.brightest) && Number.isInteger(frame.fingerprint), "missing actual settled bitmap");
    assert.ok(positive(raw.id) && (index === 0 || raw.id > frames[index - 1].raw.id), "stale settled ray reply");
    // F-120: totalBricks counts the level 0 bricks in view, so a pan or zoom
    // may leave one of the fixture's two bricks out. Every settled frame is
    // still complete, and the fitted and reset frames see both.
    assert.ok(positive(raw.totalBricks) && raw.totalBricks <= 2 &&
      raw.residentBricks === raw.totalBricks, "incomplete settled ray bricks");
    assert.ok(raw.brickUploads >= fitted.raw.brickUploads, "brick uploads went backwards");
  }
  // F-122. The reset may upload a coarse-level cell the gestures did not
  // make resident. It never drops a resident cell, so the count cannot fall.
  assert.ok(reset.raw.brickUploads >= zoomed.raw.brickUploads, "reset dropped a resident cell");
  assert.ok(fitted.raw.totalBricks === 2 && reset.raw.totalBricks === 2, "fitted view lost a brick");
  assert.deepEqual(cameraState(fitted.raw), fit);
  assert.deepEqual(cameraState(reset.raw), fit);
  assert.ok(orbited.raw.azimuthDeg !== 0 && orbited.raw.elevationDeg !== 0 &&
    panned.raw.panXmm !== 0 && panned.raw.panYmm !== 0 && zoomed.raw.zoom > 1, "camera did not commit the gesture");
  assert.notEqual(orbited.fingerprint, fitted.fingerprint, "orbit did not repaint");
  assert.notEqual(panned.fingerprint, orbited.fingerprint, "pan did not repaint");
  assert.notEqual(zoomed.fingerprint, panned.fingerprint, "zoom did not repaint");
  assert.equal(reset.fingerprint, fitted.fingerprint, "reset did not restore the fitted bitmap");
  return rayProvider(view, frames);
}

export function verifyRemoteRayWitness(view) {
  const expected = ["2.25.25500", "2.25.25501", "2.25.25501.1", 0];
  for (const stage of ["before", "held", "ray", "restored"]) {
    const { identity, ownership, sameVolumeSource } = view[stage];
    assert.deepEqual(identity, expected, "remote ray changed or lost the admitted instance or frame");
    assert.equal(sameVolumeSource, stage === "ray", "remote ray was attached to another volume source");
    assert.deepEqual(ownership, view.before.ownership, "remote ray changed the acquired owner");
    assert.ok(ownership.length === 3 && ownership.every(value => Number.isSafeInteger(value) && value >= 0),
      "remote acquired owner was not observed");
  }
  assert.ok(Number.isInteger(view.beforePixels?.fingerprint) && positive(view.beforePixels.brightest),
    "remote acquired canvas was not physically observed");
  assert.deepEqual(view.heldPixels, view.beforePixels, "remote acquired pixels changed while the rest was held");
  assert.deepEqual(view.restoredPixels, view.beforePixels, "remote acquired pixels did not return");
  const frame = view.painted;
  const raw = frame?.raw;
  assert.ok(frame?.local === false && frame.viewport === 0 && frame.gpu === 1 &&
    positive(frame.series) && positive(frame.generation) && positive(frame.residency) &&
    raw?.kind === "rayFacts" && raw.ok === true && raw.viewport === frame.viewport &&
    raw.generation === frame.generation && raw.residencyId === frame.residency &&
    raw.totalBricks === 2 && raw.residentBricks === 2 && positive(raw.id) && positive(raw.workerNumber),
  "remote ray did not publish a full worker-owned volume");
  assert.ok(frame.extent?.length === 2 && frame.extent.every(positive) &&
    positive(frame.brightest) && Number.isInteger(frame.fingerprint), "remote ray did not paint");
  return rayProvider(view, [frame], "remote");
}

function rayProvider({ provider, workers, adapter }, frames, source = "local") {
  if (!provider || workers !== 1) return { reason: `same ${source} worker renderer observation missing` };
  assert.deepEqual(address(provider), address(frames[0]), `provider belongs to another ${source} source`);
  assert.ok(frames.every(frame => frame.gpu === 1), "volume provider disagrees with the real GPU bind");
  if (provider.tier === "A" && adapter.some(line => /^\[gpucount\] device ok(?: |$)/.test(line))) {
    return { tier: "A", provider: "webgpu" };
  }
  if (provider.tier === "B" && adapter.some(line => /^\[gpucount\] WebGL2 .+/.test(line) &&
      !/swiftshader|llvmpipe|software/i.test(line))) {
    return { tier: "B", provider: "webgl2" };
  }
  return { reason: `the ${source} worker's resolved tier lacks a matching physical adapter observation` };
}

export function verifyAppearanceWitness(role, view) {
  const sets = {
    transfer: ["ramp", "flat", "stops", "reset"],
    ambient: ["dark", "restored"],
    diffuse: ["calibrated", "dark", "quarter", "lit", "off", "restored"],
    clip: ["kept", "other", "restored"],
  };
  assert.ok(Object.hasOwn(sets, role), "unknown ray appearance");
  const frames = sets[role].map(key => view[key]);
  const first = frames[0];
  for (const [index, frame] of frames.entries()) {
    const raw = frame?.raw;
    assert.ok(frame?.local === true && raw?.kind === "rayAppearanceFacts" && raw.ok === true &&
      frame.viewport === 0 && raw.viewport === 0, "missing visible local appearance");
    assert.ok(positive(frame.series) && positive(frame.generation) && positive(frame.residency) &&
      raw.series === frame.series && raw.generation === frame.generation && raw.residencyId === frame.residency &&
      positive(raw.workerNumber), "wrong settled appearance ownership");
    assert.deepEqual(address(frame), address(first), "appearance changed the source or viewport");
    assert.equal(raw.workerNumber, first.raw.workerNumber, "appearance changed the worker renderer");
    assert.ok(frame.extent?.length === 2 && frame.extent.every(positive) &&
      positive(frame.brightest) && Number.isInteger(frame.fingerprint), "missing actual appearance bitmap");
    assert.ok(positive(raw.id) && (index === 0 || raw.id > frames[index - 1].raw.id), "stale appearance reply");
    assert.equal(raw.brickUploads, first.raw.brickUploads);
  }
  const { baseline } = view;
  assert.ok(positive(baseline?.brightest) && Number.isInteger(baseline.fingerprint), "missing baseline bitmap");
  assert.notEqual(first.fingerprint, baseline.fingerprint, "appearance did not repaint");
  assert.equal(frames.at(-1).fingerprint, baseline.fingerprint, "appearance did not restore the baseline bitmap");
  if (role === "transfer") {
    const { ramp, flat, stops, reset } = view;
    assert.deepEqual(frames.map(({ raw }) => [raw.operation, raw.opacity, raw.colour]),
      [["opacity", "ramp", "grayscale"], ["opacity", "flat", "grayscale"],
        ["colour", "flat", "stops"], ["reset", "flat", "grayscale"]]);
    assert.equal(flat.raw.submissions, ramp.raw.submissions + 1);
    assert.equal(flat.fingerprint, baseline.fingerprint, "Flat did not restore the canvas");
    assert.ok(positive(stops.redPixels) && reset.redPixels === 0, "missing Stops colour and reset pixels");
  }
  if (role === "ambient") {
    const { dark, restored, repeat } = view;
    assert.deepEqual(frames.map(({ raw }) => [raw.operation, raw.ambient, raw.diffuse]),
      [["shade", 0.5, 0], ["reset", 1, 0]]);
    assert.ok(dark.brightest < baseline.brightest, "ambient change did not darken the canvas");
    assert.equal(repeat?.kind, "rayAppearanceFacts");
    assert.equal(repeat.submissions, dark.raw.submissions);
    assert.equal(repeat.brickUploads, restored.raw.brickUploads);
  }
  if (role === "diffuse") {
    const plane = [{ originMm: [32 * 1.2, 19.5 * 0.8, 13], normal: [0, 0, 1] }];
    assert.deepEqual(frames.map(({ raw }) => [raw.operation, raw.ambient, raw.diffuse, raw.planes]), [
      ["clip", 1, 0, plane], ["shade", 0.5, 0, plane], ["shade", 0.5, 0.25, plane],
      ["shade", 0.5, 0.5, plane], ["shade", 0.5, 0, plane], ["reset", 1, 0, []],
    ], "the live Diffuse control did not commit the calibrated weights and clip");
    const centrePixels = frames.map(frame => {
      const { point, rgba, cameraState } = frame.calibrated;
      const [width, height] = frame.extent;
      assert.deepEqual(point, frame.extent.map(value => Math.floor(value / 2)));
      assert.deepEqual(cameraState, fit, "the clipped ray moved off its fitted patient axis");
      const mmPerPixel = Math.hypot(65 * 1.2, 40 * 0.8, 8 * 2) / Math.min(width, height);
      const column = Math.round(32 + (point[0] - (width - 1) / 2) * mmPerPixel / 1.2);
      const row = Math.round(19.5 + (point[1] - (height - 1) / 2) * mmPerPixel / 0.8);
      assert.ok(column === 32 && (row === 19 || row === 20), "the backing sample missed its known gradient");
      assert.equal(frame.raw.opacity, "flat");
      assert.equal(frame.raw.colour, "grayscale");
      assert.ok(rgba.length === 4 && rgba.every(value => Number.isInteger(value) && value >= 0 && value <= 255) &&
        rgba[0] === rgba[1] && rgba[1] === rgba[2] && rgba[3] > 0, "missing actual grayscale centre pixel");
      return rgba;
    });
    const [reference, dark, quarter, lit, off] = centrePixels;
    assert.ok(centrePixels.slice(0, 5).every(pixel => pixel[3] === reference[3]),
      "Diffuse changed the clipped centre alpha");
    assert.ok(dark[0] < quarter[0] && quarter[0] < reference[0],
      "the intermediate live Diffuse weight did not increase the fixed-Ambient centre");
    assert.deepEqual(lit, reference, "the unit diffuse dot product did not restore the calibrated unlit centre");
    assert.deepEqual(off, dark, "clearing Diffuse did not restore the Ambient-only centre");
  }
  if (role === "clip") {
    const { kept, other, held } = view;
    const originMm = [32 * 1.2, 19.5 * 0.8, 7];
    assert.deepEqual(frames.map(({ raw }) => raw.operation), ["clip", "clip", "clip"]);
    assert.deepEqual(frames.map(({ raw }) => raw.planes),
      [[{ originMm, normal: [0, 0, 1] }], [{ originMm, normal: [0, 0, -1] }], []]);
    assert.equal(other.raw.submissions, kept.raw.submissions + 1);
    assert.notEqual(other.fingerprint, kept.fingerprint, "flipping the kept side did not repaint");
    assert.equal(view.refusal, "ray-clip-zero-normal");
    assert.deepEqual(held, other, "the refused clip changed the accepted canvas");
  }
  return rayProvider(view, frames);
}

export function verifyPairedRayShading({ ambient, diffuse, controls }) {
  const required = { ambient: pairedRayShadingCase.control, gradientAmbient: pairedRayShadingCase.control,
    diffuse: pairedRayShadingCase.companion };
  if (Object.entries(required).some(([role, selector]) =>
    !isDeepStrictEqual(controls[role], { selector, visible: true, enabled: true }))) {
    return { reason: "both actual Ambient and Diffuse controls must be observed on the local ray" };
  }
  const first = verifyAppearanceWitness("ambient", ambient);
  const second = verifyAppearanceWitness("diffuse", diffuse);
  if (!first.tier || !second.tier) return { reason: first.reason ?? second.reason };
  assert.deepEqual(first, second, "Ambient and Diffuse resolved different renderers");
  assert.deepEqual(ambient.provider, diffuse.provider, "Ambient and Diffuse did not retain the addressed renderer");
  assert.deepEqual(address(ambient.restored), address(diffuse.calibrated), "Ambient and Diffuse used different volume owners");
  assert.equal(ambient.restored.raw.workerNumber, diffuse.calibrated.raw.workerNumber,
    "Ambient and Diffuse used different render workers");
  const frames = [ambient.dark, ambient.restored, diffuse.calibrated, diffuse.dark, diffuse.quarter,
    diffuse.lit, diffuse.off, diffuse.restored];
  for (const frame of frames) {
    assert.deepEqual(frame.extent, ambient.restored.extent, "Ambient and Diffuse used different canvas extents");
  }
  assert.ok(diffuse.calibrated.raw.id > ambient.restored.raw.id, "Diffuse calibration did not follow the Ambient observation");
  assert.equal(diffuse.baseline.fingerprint, ambient.restored.fingerprint, "the two actions started from different fitted pixels");
  const bright = diffuse.calibrated.calibrated.rgba[0], dark = diffuse.dark.calibrated.rgba[0];
  // The same clipped ray starts with Ambient 1 and Diffuse 0. Changing
  // Ambient alone halves RGB at fixed alpha. An odd 8-bit display value
  // has two neighbouring integer representations of the exact half.
  assert.ok(dark === Math.floor(bright / 2) || dark === Math.ceil(bright / 2),
    "the Ambient-only gradient did not halve the calibrated RGB");
  // The existing 0.25 Diffuse input is halfway from zero to 0.5.
  // The 0.5 endpoint already matches the unlit calibrated channel.
  const midpoint = (dark + bright) / 2;
  const quarter = diffuse.quarter.calibrated.rgba[0];
  assert.ok(quarter === Math.floor(midpoint) || quarter === Math.ceil(midpoint),
    "the intermediate Diffuse pixel did not match its quantized midpoint");
  return second;
}

export async function createVolumeRayObserver({ runId, binary, viewerUrl, assets, observeControl,
  readServed = observeServedAssets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await readServed(viewerUrl, assets);
  const controls = {}, appearance = {};
  let witness, remoteControl, remote;
  async function write(print, absence) {
    assert.equal(await readServed(viewerUrl, assets), servedAssetsSha256, "volume-ray served assets changed");
    print(receiptPrefix + JSON.stringify({
      runId, invocation, binarySha256: hash(await readFile(binary)), servedAssetsSha256, controls,
      witness: witness ?? null, ...(Object.keys(appearance).length && { appearance }),
      ...(remote && { remote: { control: remoteControl, witness: remote } }), ...(absence && { absence }),
    }));
  }
  return {
    verifyWorker(source) {
      assert.equal(hash(source), assets["/volume-worker.js"], "volume worker source hash drift");
    },
    async reach(page, role) {
      const selector = cases[role]?.control ?? appearanceCases[role]?.control ??
        (role === "colour" ? appearanceCases.transfer.companion :
          role === "gradientAmbient" ? pairedRayShadingCase.control : null);
      assert(selector && !Object.hasOwn(controls, role), "unknown or duplicate ray action");
      controls[role] = await observeControl(page, viewerUrl, page, selector).catch(() => null);
    },
    settle(observation) {
      assert(!witness && Object.keys(controls).length === 2, "the ray controls were not reached");
      verifyRayWitness(observation);
      witness = observation;
    },
    settleAppearance(role, observation) {
      assert(Object.hasOwn(appearanceCases, role) && Object.hasOwn(controls, role) && !Object.hasOwn(appearance, role),
        "unknown or duplicate appearance action");
      verifyAppearanceWitness(role, observation);
      appearance[role] = observation;
    },
    async reachRemote(page, remoteUrl) {
      assert(remoteControl === undefined, "duplicate remote ray action");
      assert.equal(await readServed(remoteUrl, assets), servedAssetsSha256, "remote viewer served different assets");
      remoteControl = await observeControl(page, remoteUrl, page, cases.entry.control);
    },
    async settleRemote(observation, remoteUrl) {
      assert(remoteControl && !remote, "remote ray action was not reached or settled twice");
      verifyRemoteRayWitness(observation);
      assert.equal(await readServed(remoteUrl, assets), servedAssetsSha256, "remote viewer served assets changed");
      remote = observation;
    },
    async finish(print = console.log) {
      assert(witness, "the registered local ray did not settle");
      assert(remoteControl === undefined || remote, "the observed remote ray did not settle");
      assert.deepEqual(Object.keys(appearance).sort(), Object.keys(appearanceCases).sort(),
        "the registered appearance actions did not settle");
      await write(print);
    },
    async finishUnmeasured({ hostedCpu = false } = {}, print = console.log) {
      assert(!witness && Object.keys(controls).length === 0);
      await write(print, hostedCpu
        ? "GPU ray workflows are pending on the equipped host"
        : "registered GPU arm reported no qualifying adapter");
    },
  };
}

export function normalizeVolumeRay(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "volume ray did not pass directly");
  assert.equal(signal, null, "volume ray was interrupted");
  assert.deepEqual(after, before, "volume-ray source or artifact binding changed");
  assert.equal(before.script, script);
  assert.equal(before.invocation, invocation);
  assert.match(before.tree, /^[a-f0-9]{40}$/);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "binarySha256", "servedAssetsSha256", "scriptSha256"]) assert.match(before[key], digest);
  const rows = stdout.split(/\r?\n/).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(rows.length, 1, "one registered local ray record required");
  const [row] = rows;
  for (const field of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) {
    assert.equal(row[field], before[field], "volume ray belongs to another binding");
  }
  const hostedCpu = before.executionScope === "hosted-cpu";
  if (hostedCpu) assert.equal(row.witness, null, "hosted CPU ray cannot record a GPU witness");
  let result;
  if (row.witness === null) {
    assert.deepEqual(row.controls, {});
    assert.equal(row.absence, hostedCpu
      ? "GPU ray workflows are pending on the equipped host"
      : "registered GPU arm reported no qualifying adapter");
    result = { reason: row.absence };
  } else {
    result = verifyRayWitness(row.witness);
  }
  const viewerEvidence = [], scopedObservations = [];
  for (const [role, item] of Object.entries(cases)) {
    const record = { source: "local", workflow: item.workflow, invocation, case: item.name,
      tree: before.tree, artifactDigest: before.artifactDigest, exit: status };
    const activated = isDeepStrictEqual(row.controls[role], { selector: item.control, visible: true, enabled: true });
    if (result.tier && activated) {
      viewerEvidence.push({ ...record, ...result, control: item.control,
        visible: true, enabled: true, settled: true, forced: false, outcome: "observed" });
    } else {
      scopedObservations.push({ ...record, outcome: "unmeasured",
        reason: result.reason ?? "the real named control was not observed" });
    }
  }
  if (row.appearance !== undefined) {
    assert(row.witness, "appearance requires a registered local ray run");
    const roles = Object.keys(appearanceCases).filter(role => role !== "diffuse" || Object.hasOwn(row.appearance, role));
    assert.deepEqual(Object.keys(row.appearance).sort(), [...roles].sort());
    const seen = (role, selector) =>
      isDeepStrictEqual(row.controls[role], { selector, visible: true, enabled: true });
    for (const role of roles) {
      const item = appearanceCases[role];
      const result = verifyAppearanceWitness(role, row.appearance[role]);
      const record = { source: "local", workflow: item.workflow, invocation, case: item.name,
        tree: before.tree, artifactDigest: before.artifactDigest, exit: status };
      const activated = seen(role, item.control) && (!item.companion || seen("colour", item.companion));
      if (!result.tier || !activated) {
        scopedObservations.push({ ...record, outcome: "unmeasured",
          reason: result.reason ?? "the real named appearance controls were not observed" });
      } else if (item.limitation) {
        scopedObservations.push({ ...record, ...result, control: item.control, visible: true, enabled: true,
          settled: true, forced: false, outcome: "partial", reason: item.limitation });
      } else {
        viewerEvidence.push({ ...record, ...result, control: item.control, visible: true, enabled: true,
          settled: true, forced: false, outcome: "observed" });
      }
    }
  }
  if (Object.hasOwn(row.controls, "gradientAmbient")) {
    assert(row.appearance?.diffuse && row.appearance?.ambient, "paired shading requires both actual appearance cases");
    const routeWitness = { ambient: row.appearance.ambient, diffuse: row.appearance.diffuse,
      controls: Object.fromEntries(["ambient", "gradientAmbient", "diffuse"].map(role => [role, row.controls[role]])) };
    const result = verifyPairedRayShading(routeWitness);
    const { workflow, case: name, source, control } = pairedRayShadingCase;
    const record = { workflow, invocation, case: name, source, control, tree: before.tree,
      artifactDigest: before.artifactDigest, exit: status };
    if (result.tier) viewerEvidence.push({ ...record, ...result, visible: true, enabled: true, settled: true,
      forced: false, outcome: "observed", routeWitness });
    else scopedObservations.push({ ...record, outcome: "unmeasured", reason: result.reason });
  }
  if (row.remote) {
    const item = cases.entry;
    const record = { source: "dicomweb", workflow: item.workflow, invocation, case: "remote-volume-ray",
      tree: before.tree, artifactDigest: before.artifactDigest, exit: status };
    const result = verifyRemoteRayWitness(row.remote.witness);
    const activated = isDeepStrictEqual(row.remote.control, { selector: item.control, visible: true, enabled: true });
    if (result.tier && activated) {
      viewerEvidence.push({ ...record, ...result, control: item.control,
        visible: true, enabled: true, settled: true, forced: false, outcome: "observed" });
    } else {
      scopedObservations.push({ ...record, outcome: "unmeasured",
        reason: result.reason ?? "the remote ray action was not observed" });
    }
  }
  return { binding: { ...before }, viewerEvidence, scopedObservations };
}
