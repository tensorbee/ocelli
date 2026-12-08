import assert from "node:assert/strict";
import { test } from "node:test";
import { normalizeVolumeRay, verifyAppearanceWitness, verifyRayWitness } from "./volume-ray-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "volume-ray/default";
const before = { invocation, script: "examples/folder-viewer/tests/browser/volume-ray.mjs", tree: "a".repeat(40),
  runId: "b".repeat(32), scriptSha256: "c".repeat(64), artifactDigest: "d".repeat(64), servedAssetsSha256: "e".repeat(64),
  binarySha256: "f".repeat(64) };
const direct = { before, after: { ...before }, status: 0, signal: null };
const action = selector => ({ selector, enabled: true, visible: true });
const owner = { viewport: 0, generation: 3, series: 2, residency: 9 };
const frame = (id, fingerprint, [azimuthDeg, elevationDeg, panXmm, panYmm, zoom]) => ({
  ...owner, local: true, gpu: 1, extent: [920, 700], brightest: 98, fingerprint,
  raw: { kind: "rayFacts", ok: true, id, generation: owner.generation, residencyId: owner.residency, viewport: 0,
    workerNumber: 1, residentBricks: 2, totalBricks: 2, brickUploads: 2, azimuthDeg, elevationDeg, panXmm, panYmm, zoom },
});
function packet(tier = "A") {
  return {
    invocation, runId: before.runId, binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256,
    controls: {
      entry: action('.cell.active .mpr-bar viewer-select:has(.mpr-select) button[role="combobox"]'),
      camera: action('.cell[data-cell="0"] .mpr-plane'),
    },
    witness: {
      fitted: frame(5, 11, [0, 0, 0, 0, 1]), orbited: frame(7, 13, [4, 5, 0, 0, 1]),
      panned: frame(9, 14, [4, 5, 2, 3, 1]), zoomed: frame(11, 15, [4, 5, 2, 3, 1.25]),
      reset: frame(12, 11, [0, 0, 0, 0, 1]), workers: 1, provider: { ...owner, tier },
      adapter: tier === "A" ? ["[gpucount] device ok ocelli device"] : ["[gpucount] WebGL2 ANGLE Metal Apple"],
    },
  };
}
const encode = row => receiptPrefix + JSON.stringify(row);

test("local 3D entry and camera are scoped to one actual A or natural B source", () => {
  for (const [tier, provider] of [["A", "webgpu"], ["B", "webgl2"]]) {
    const result = normalizeVolumeRay(encode(packet(tier)), direct);
    assert.deepEqual(result.viewerEvidence.map(row => [row.workflow, row.case, row.source, row.tier, row.provider]), [
      ["volume-ray", "local-volume-ray", "local", tier, provider],
      ["volume-ray-camera", "local-volume-ray-camera", "local", tier, provider],
    ]);
    assert.deepEqual(result.scopedObservations, []);
  }
});

test("wrong ownership, worker or physical camera never qualifies", () => {
  const checks = [
    [view => { view.panned.local = false; }, /missing visible local ray/],
    [view => { view.panned.raw.workerNumber = 2; }, /changed the worker renderer/],
    [view => { view.panned.series = 4; }, /source or viewport changed/],
    [view => { view.panned.fingerprint = view.orbited.fingerprint; }, /pan did not repaint/],
    [view => { view.zoomed.raw.zoom = 1; }, /did not commit the gesture/],
    [view => { view.provider.residency = 8; }, /another local source/],
    [view => { view.reset.raw.id = view.zoomed.raw.id; }, /stale settled ray reply/],
    [view => { view.panned.raw.residentBricks = 1; }, /incomplete settled ray bricks/],
    [view => { view.zoomed.raw.totalBricks = 3; view.zoomed.raw.residentBricks = 3; }, /incomplete settled ray bricks/],
    [view => { view.reset.raw.totalBricks = 1; view.reset.raw.residentBricks = 1; }, /fitted view lost a brick/],
  ];
  for (const [change, message] of checks) {
    const { witness } = packet();
    change(witness);
    assert.throws(() => verifyRayWitness(witness), message);
  }
});

test("a pan or zoom that leaves a brick out of view still qualifies when complete, F-120", () => {
  const { witness } = packet();
  witness.zoomed.raw.totalBricks = 1;
  witness.zoomed.raw.residentBricks = 1;
  assert.doesNotThrow(() => verifyRayWitness(witness));
});

test("provider, toolbar, or drive absence remains an explicit unmeasured observation", () => {
  const missing = packet("B");
  missing.witness.adapter = ["[gpucount] WebGL2 SwiftShader"];
  const check = normalizeVolumeRay(encode(missing), direct);
  assert.deepEqual(check.viewerEvidence, []);
  assert.ok(check.scopedObservations.every(row => /matching physical adapter/.test(row.reason)));
  const controlMissing = packet();
  controlMissing.controls.camera = null;
  assert.deepEqual(normalizeVolumeRay(encode(controlMissing), direct).viewerEvidence.map(row => row.workflow), ["volume-ray"]);
  const raw = { ...packet(), witness: null, controls: {}, absence: "registered GPU arm reported no qualifying adapter" };
  const absent = normalizeVolumeRay(encode(raw), direct);
  assert.deepEqual(absent.viewerEvidence, []);
  assert.ok(absent.scopedObservations.every(row => row.outcome === "unmeasured"));
});

test("the hosted CPU result reports only equipped-pending ray outcomes", () => {
  const binding = { ...before, executionScope: "hosted-cpu" };
  const hosted = { ...direct, before: binding, after: { ...binding } };
  const deferred = { ...packet(), witness: null, controls: {}, absence: "GPU ray workflows are pending on the equipped host" };
  const result = normalizeVolumeRay(encode(deferred), hosted);
  assert.deepEqual(result.viewerEvidence, []);
  assert(result.scopedObservations.length > 0);
  assert(result.scopedObservations.every(row => row.outcome === "unmeasured" && !Object.hasOwn(row, "tier")));
  assert.throws(() => normalizeVolumeRay(encode(deferred), direct), /no qualifying adapter/);
  assert.throws(() => normalizeVolumeRay(encode(packet()), hosted), /cannot record a GPU witness/);
});

test("only the exact uninterrupted command and product binding can score", () => {
  const raw = packet();
  const out = encode(raw);
  assert.throws(() => normalizeVolumeRay(out, { ...direct, status: 1 }), /did not pass directly/);
  assert.throws(() => normalizeVolumeRay(out, { ...direct, signal: "SIGTERM" }), /was interrupted/);
  assert.throws(() => normalizeVolumeRay(out, { ...direct, after: { ...before, binarySha256: "1".repeat(64) } }),
    /binding changed/);
  assert.throws(() => normalizeVolumeRay(encode({ ...raw, runId: "1".repeat(32) }), direct), /another binding/);
  assert.throws(() => normalizeVolumeRay(out + "\n" + out, direct), /one registered local ray/);
});

const panel = '.cell[data-cell="0"] [data-volume-appearance]';
function appearancePacket() {
  const row = packet();
  const fixtureFrame = (id, fingerprint, operation, facts = {}, brightest = 98, redPixels = 0) => ({
    ...owner, local: true, gpu: 1, extent: [920, 700], brightest, fingerprint, redPixels,
    raw: { kind: "rayAppearanceFacts", ok: true, id, generation: owner.generation, residencyId: owner.residency,
      viewport: 0, series: owner.series, workerNumber: 1, submissions: id - 20, brickUploads: 2,
      operation, ...facts },
  });
  const observed = { baseline: { brightest: 98, fingerprint: 11 }, workers: 1, provider: { ...owner, tier: "A" },
    adapter: ["[gpucount] device ok ocelli device"] };
  const transfer = (opacity, colour) => ({ opacity, colour });
  const originMm = [32 * 1.2, 19.5 * 0.8, 7];
  const other = fixtureFrame(41, 22, "clip", { planes: [{ originMm, normal: [0, 0, -1] }] });
  Object.assign(row.controls, {
    transfer: action(panel + ' viewer-select:has([data-ray-opacity]) button[role="combobox"]'),
    colour: action(panel + ' viewer-select:has([data-ray-colour]) button[role="combobox"]'),
    ambient: action(panel + " [data-ray-ambient]"),
    clip: action(panel + ' [data-ray-control="add"]'),
  });
  row.appearance = {
    transfer: { ...observed, ramp: fixtureFrame(21, 12, "opacity", transfer("ramp", "grayscale")),
      flat: fixtureFrame(22, 11, "opacity", transfer("flat", "grayscale")),
      stops: fixtureFrame(23, 13, "colour", transfer("flat", "stops"), 120, 8),
      reset: fixtureFrame(24, 11, "reset", transfer("flat", "grayscale")) },
    ambient: { ...observed, dark: fixtureFrame(31, 14, "shade", { ambient: 0.5, diffuse: 0 }, 49),
      repeat: { kind: "rayAppearanceFacts", submissions: 11, brickUploads: 2 },
      restored: fixtureFrame(33, 11, "reset", { ambient: 1, diffuse: 0 }) },
    clip: { ...observed, kept: fixtureFrame(40, 21, "clip", { planes: [{ originMm, normal: [0, 0, 1] }] }),
      other, held: other, restored: fixtureFrame(42, 11, "clip", { planes: [] }), refusal: "ray-clip-zero-normal" },
  };
  return row;
}

test("appearance normalizes distinct local controls and keeps ambient-only partial", () => {
  const result = normalizeVolumeRay(encode(appearancePacket()), direct);
  assert.deepEqual(result.viewerEvidence.map(({ workflow }) => workflow),
    ["volume-ray", "volume-ray-camera", "ray-opacity-colour", "ray-patient-clipping"]);
  assert.deepEqual(result.scopedObservations.map(({ workflow, outcome, source, tier, reason }) =>
    [workflow, outcome, source, tier, reason]), [
    ["ray-ambient-diffuse", "partial", "local", "A", "ambient changed with diffuse zero; nonzero diffuse remains unmeasured"],
  ]);
});

test("appearance source, changed bitmap, pure Stops pixels and patient clip must agree", () => {
  const controls = [
    ["transfer", view => { view.ramp.local = false; }, /missing visible local appearance/],
    ["transfer", view => { view.stops.raw.series = 8; }, /wrong settled appearance ownership/],
    ["transfer", view => { view.stops.redPixels = 0; }, /missing Stops/],
    ["transfer", view => { view.reset.raw.id = view.stops.raw.id; }, /stale appearance reply/],
    ["ambient", view => { view.dark.fingerprint = view.baseline.fingerprint; }, /did not repaint/],
    ["ambient", view => { view.dark.raw.diffuse = 0.5; }, /Expected values/],
    ["ambient", view => { view.repeat.submissions += 1; }, /Expected values/],
    ["clip", view => { view.other.raw.planes = []; }, /Expected values/],
    ["clip", view => { view.held = { ...view.held, fingerprint: 33 }; }, /refused clip changed/],
  ];
  for (const [role, change, expected] of controls) {
    const view = appearancePacket().appearance[role];
    change(view);
    assert.throws(() => verifyAppearanceWitness(role, view), expected);
  }
});

test("F255 renderer and backing-select visibility cannot ground F256 controls", () => {
  const row = appearancePacket();
  row.controls.colour = action(panel + " [data-ray-colour]");
  row.appearance.clip.provider = null;
  const result = normalizeVolumeRay(encode(row), direct);
  assert.deepEqual(result.viewerEvidence.map(({ workflow }) => workflow), ["volume-ray", "volume-ray-camera"]);
  assert.deepEqual(result.scopedObservations.map(({ workflow, outcome }) => [workflow, outcome]), [
    ["ray-opacity-colour", "unmeasured"], ["ray-ambient-diffuse", "partial"], ["ray-patient-clipping", "unmeasured"],
  ]);
});

function diffusePacket() {
  const row = appearancePacket();
  row.controls.diffuse = action(panel + " [data-ray-diffuse]");
  const base = row.appearance.ambient;
  const plane = [{ originMm: [32 * 1.2, 19.5 * 0.8, 13], normal: [0, 0, 1] }];
  const steps = [
    ["calibrated", "clip", 1, 0, 231, 91, plane],
    ["dark", "shade", 0.5, 0, 115, 92, plane],
    ["quarter", "shade", 0.5, 0.25, 173, 93, plane],
    ["lit", "shade", 0.5, 0.5, 231, 91, plane],
    ["off", "shade", 0.5, 0, 115, 92, plane],
    ["restored", "reset", 1, 0, 228, 11, []],
  ];
  row.appearance.diffuse = { baseline: base.baseline, provider: base.provider, workers: base.workers, adapter: base.adapter };
  for (const [index, [role, operation, ambient, diffuse, value, fingerprint, planes]] of steps.entries()) {
    row.appearance.diffuse[role] = {
      ...base.dark, fingerprint, raw: { ...base.dark.raw, id: 60 + index, operation, ambient, diffuse, planes,
        opacity: "flat", colour: "grayscale" },
      calibrated: { point: [460, 350], rgba: [value, value, value, 255], cameraState: [0, 0, 0, 0, 1] },
    };
  }
  return row;
}

test("nonzero Diffuse qualifies its actual named control and leaves ambient-only history partial", () => {
  const row = diffusePacket();
  const result = normalizeVolumeRay(encode(row), direct);
  const diffuse = result.viewerEvidence.find(item => item.case === "local-ray-diffuse-gradient");
  assert.deepEqual([diffuse.workflow, diffuse.control, diffuse.source, diffuse.tier],
    ["ray-ambient-diffuse", panel + " [data-ray-diffuse]", "local", "A"]);
  assert.ok(result.scopedObservations.some(item => item.case === "local-ray-ambient-shading" && item.outcome === "partial"));
  row.controls.diffuse = action(panel + " [data-ray-ambient]");
  assert.ok(normalizeVolumeRay(encode(row), direct).scopedObservations
    .some(item => item.case === "local-ray-diffuse-gradient" && item.outcome === "unmeasured"));
});

test("diffuse must use the fitted clipped centre and exact fixed-Ambient calibration", () => {
  for (const [mutate, expected] of [
    [view => { view.lit.raw.diffuse = 0; }, /calibrated weights/u],
    [view => { view.lit.raw.ambient = 1; }, /calibrated weights/u],
    [view => { view.lit.raw.planes = []; }, /calibrated weights/u],
    [view => { view.lit.raw.opacity = "ramp"; }, /strictly equal/u],
    [view => { view.lit.calibrated.point = [200, 200]; }, /strictly deep-equal/u],
    [view => { view.lit.calibrated.cameraState = [180, 0, 0, 0, 1]; }, /patient axis/u],
    [view => { view.lit.calibrated.rgba[3] = 254; }, /changed the clipped centre alpha/u],
    [view => { view.quarter.calibrated.rgba = [...view.dark.calibrated.rgba]; }, /intermediate live Diffuse/u],
    [view => { view.lit.calibrated.rgba = [230, 230, 230, 255]; }, /calibrated unlit centre/u],
    [view => { view.off.calibrated.rgba = [...view.lit.calibrated.rgba]; }, /restore the Ambient-only centre/u],
    [view => { view.lit.raw.workerNumber = 7; }, /changed the worker renderer/u],
  ]) {
    const witness = diffusePacket().appearance.diffuse;
    mutate(witness);
    assert.throws(() => verifyAppearanceWitness("diffuse", witness), expected);
  }
});

test("paired Ambient and Diffuse needs both independently reached controls on one held renderer", () => {
  const row = diffusePacket();
  const legacy = normalizeVolumeRay(encode(row), direct);
  const name = "local-ray-independent-ambient-and-diffuse";
  assert.equal(legacy.viewerEvidence.some(item => item.case === name), false);
  row.controls.gradientAmbient = action(panel + " [data-ray-ambient]");
  const result = normalizeVolumeRay(encode(row), direct);
  const paired = result.viewerEvidence.find(item => item.case === name);
  assert.deepEqual([paired.workflow, paired.source, paired.tier, paired.provider, paired.control],
    ["ray-ambient-diffuse", "local", "A", "webgpu", panel + " [data-ray-ambient]"]);
  assert.equal(paired.routeWitness.controls.diffuse.selector, panel + " [data-ray-diffuse]");

  for (const control of ["ambient", "gradientAmbient", "diffuse"]) {
    const copy = diffusePacket();
    copy.controls.gradientAmbient = action(panel + " [data-ray-ambient]");
    copy.controls[control].enabled = false;
    const verdict = normalizeVolumeRay(encode(copy), direct);
    assert.equal(verdict.viewerEvidence.some(item => item.case === name), false);
    assert.equal(verdict.scopedObservations.find(item => item.case === name)?.outcome, "unmeasured");
  }
});

test("paired shading rejects a switched renderer and preserves the independent fixed-Alpha Ambient result", () => {
  for (const [mutate, error] of [
    [view => { for (const item of Object.values(view.diffuse)) if (item?.raw) item.raw.workerNumber = 7; },
      /different render workers/],
    [view => {
      for (const item of Object.values(view.diffuse)) if (item?.raw) {
        item.generation++;
        item.raw.generation++;
      }
      view.diffuse.provider = { ...view.diffuse.provider, generation: view.diffuse.provider.generation + 1 };
    }, /did not retain the addressed renderer/],
    [view => {
      view.diffuse.dark.calibrated.rgba = [130, 130, 130, 255];
      view.diffuse.off.calibrated.rgba = [130, 130, 130, 255];
    }, /Ambient-only gradient did not halve/],
    [view => { view.diffuse.dark.calibrated.rgba[3] = 254; }, /centre alpha/],
  ]) {
    const row = diffusePacket();
    row.controls.gradientAmbient = action(panel + " [data-ray-ambient]");
    mutate(row.appearance);
    assert.throws(() => normalizeVolumeRay(encode(row), direct), error);
  }
});


test("paired shading keeps all eight captured extents fixed and checks the quantized Diffuse midpoint", () => {
  for (const [mutate, message] of [
    [view => { view.ambient.dark.extent = [924, 700]; }, /different canvas extents/],
    [view => {
      view.diffuse.quarter.extent = [924, 700];
      view.diffuse.quarter.calibrated.point = [462, 350];
    }, /different canvas extents/],
    [view => {
      view.diffuse.restored.extent = [924, 700];
      view.diffuse.restored.calibrated.point = [462, 350];
    }, /different canvas extents/],
    [view => { view.diffuse.quarter.calibrated.rgba = [172, 172, 172, 255]; }, /quantized midpoint/],
    [view => { view.diffuse.quarter.calibrated.rgba = [174, 174, 174, 255]; }, /quantized midpoint/],
  ]) {
    const row = diffusePacket();
    row.controls.gradientAmbient = action(panel + " [data-ray-ambient]");
    mutate(row.appearance);
    assert.throws(() => normalizeVolumeRay(encode(row), direct), message);
  }
  for (const midpoint of [142, 143]) {
    const row = diffusePacket();
    row.controls.gradientAmbient = action(panel + " [data-ray-ambient]");
    for (const [phase, byte] of [["calibrated", 190], ["lit", 190], ["dark", 95], ["off", 95], ["quarter", midpoint]]) {
      row.appearance.diffuse[phase].calibrated.rgba = [byte, byte, byte, 255];
    }
    assert(normalizeVolumeRay(encode(row), direct).viewerEvidence
      .some(item => item.case === "local-ray-independent-ambient-and-diffuse"));
  }
});
