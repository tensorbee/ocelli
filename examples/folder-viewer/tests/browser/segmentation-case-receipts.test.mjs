import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import { normalizeSegmentation, createSegmentationObserver } from "./segmentation-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const script = "examples/folder-viewer/tests/browser/segmentation.mjs";
const binary = fileURLToPath(import.meta.url);
const binarySha256 = createHash("sha256").update(await readFile(binary)).digest("hex");
const reached = { selector: "#acquired-seg-apply", visible: true, enabled: true };
const stack = "segmentation/default";
const planar = "segmentation/mpr-planar-tier-c";
const common = { tree: "a".repeat(40), runId: "b".repeat(32), artifactDigest: "c".repeat(64),
  scriptSha256: "d".repeat(64), binarySha256, servedAssetsSha256: "f".repeat(64), script };
const bind = invocation => ({ ...common, invocation });
const direct = invocation => ({ before: bind(invocation), after: bind(invocation), status: 0, signal: null });
const rgba = values => [...values, ...values].flatMap(v => [v, v, v, 255]);
const projection = red => Array.from({ length: 25 }, (_, i) => red.includes(i) ? [255, 0, 0, 255] : [40, 40, 40, 255]);
const canvas = values => ({ rgba: rgba(values), localStack: true, visible: true });
const painted = (mode, revision) => ({ viewport: 0, generation: 2, residency: 3,
  boundViewport: 0, boundGeneration: 2, gpu: 0, thickness: 0, local: true, visible: true, mode, index: 2, revision });
const witness = invocation => invocation === stack
  ? { route: "native-acquired-canvas-2d", filled: canvas([100, 178, 0, 0]), cleared: canvas([100, 100, 0, 0]), acceptedRevision: "1" }
  : { route: "worker-local-mpr-2d", ring: projection([6, 7, 8, 11, 13, 16, 17, 18]),
    chord: projection([11, 12, 13]), cleared: projection([]), axial: painted("axial", 1), coronal: painted("coronal", 1),
    clearOwner: painted("axial", 2) };
const packet = invocation => ({ runId: common.runId, invocation, binarySha256, servedAssetsSha256: common.servedAssetsSha256,
  name: invocation === stack ? "acquired-binary-fill-clear" : "mpr-planar-rt-outline-clear", control: reached,
  witness: witness(invocation) });
const line = record => receiptPrefix + JSON.stringify(record);

test("each registered case settles one exact local CPU route", () => {
  for (const invocation of [stack, planar]) {
    const raw = packet(invocation);
    const output = normalizeSegmentation(line(raw), direct(invocation));
    const [row] = output.viewerEvidence;
    assert.equal(output.viewerEvidence.length, 1);
    assert.deepEqual(output.scopedObservations, []);
    assert.deepEqual([row.source, row.tier, row.provider, row.outcome], ["local", "C", "cpu", "observed"]);
    assert.equal(row.case, raw.name);
    assert.equal(row.workflow, invocation === stack ? "segmentation-acquired-binary" : "segmentation-mpr-planar");
    assert.equal(row.control, reached.selector);
  }
});

test("standing acquired action requires the native revision and an actual restored local bitmap", () => {
  const changes = [
    [row => { delete row.witness.acceptedRevision; }, /preview revision/],
    [row => { row.witness.filled.localStack = false; }, /not visible/],
    [row => { row.witness.filled.rgba[4] = 100; }, /overlay did not paint/],
    [row => { row.witness.cleared.rgba[4] = 178; }, /clear did not restore/],
  ];
  for (const [change, reason] of changes) {
    const row = packet(stack);
    change(row);
    assert.throws(() => normalizeSegmentation(line(row), direct(stack)), reason);
  }
});

test("MPR route requires same native CPU owner, settled revision and exact ring/chord", () => {
  const changes = [
    [row => { row.witness.axial.gpu = 1; }, /CPU binding/],
    [row => { row.witness.coronal.boundGeneration = 1; }, /CPU binding/],
    [row => { row.witness.clearOwner.residency = 4; }, /owner changed/],
    [row => { row.witness.clearOwner.revision = 1; }, /committed overlay revision/],
    [row => { row.witness.coronal.local = false; }, /visible local zero-thickness/],
    [row => { row.witness.coronal.thickness = 1; }, /visible local zero-thickness/],
    [row => { row.witness.chord[12] = [40, 40, 40, 255]; }, /RT chord did not paint/],
  ];
  for (const [change, reason] of changes) {
    const row = packet(planar);
    change(row);
    assert.throws(() => normalizeSegmentation(line(row), direct(planar)), reason);
  }
});

test("unknown branch, wrong apply button, stale source and direct failure cannot score", () => {
  const valid = direct(planar);
  const raw = packet(planar);
  const output = line(raw);
  assert.throws(() => normalizeSegmentation(output, { ...valid, status: 1 }), /did not pass directly/);
  assert.throws(() => normalizeSegmentation(output, { ...valid, signal: "SIGTERM" }), /interrupted/);
  assert.throws(() => normalizeSegmentation(output, { ...valid, after: { ...valid.after, tree: "1".repeat(40) } }), /binding changed/);
  assert.throws(() => normalizeSegmentation(line({ ...raw, runId: "1".repeat(32) }), valid), /different binding/);
  assert.throws(() => normalizeSegmentation(line({ ...raw, control: { ...reached, enabled: false } }), valid), /not observed/);
  assert.throws(() => normalizeSegmentation(output + "\n" + output, valid), /one exact segmentation case/);
  assert.throws(() => normalizeSegmentation(output, direct("segmentation/surface3d-tier-a")), /unregistered/);
  assert.throws(() => normalizeSegmentation(line({ ...raw, name: "opaque-surface" }), valid), /selector mismatch/);
});

test("observer only emits after real action collection and before/after served-asset check", async () => {
  let reads = 0;
  let result;
  const observer = await createSegmentationObserver({
    runId: common.runId, invocation: stack, binary, viewerUrl: "http://localhost:3000",
    observeControl: async (_page, _url, _scope, selector) => ({ ...reached, selector }),
    assets: {},
    readServed: async () => { reads += 1; return common.servedAssetsSha256; },
  });
  assert.throws(() => observer.settle(witness(stack)), /did not reach/);
  await assert.rejects(observer.finish(), /no settled canvas/);
  await observer.reach({});
  observer.settle(witness(stack));
  await observer.finish(line => { result = line; });
  assert.equal(reads, 2);
  assert.deepEqual(normalizeSegmentation(result, direct(stack)).viewerEvidence[0].case, "acquired-binary-fill-clear");
});

const editing = "segmentation/editing";
function editPackets() {
  const draw = (frame, marked = []) => ({
    route: "native-acquired-canvas-2d", viewport: 0, frame, local: true, visible: true,
    rgba: Array.from({ length: 25 }, (_, index) => marked.includes(index) ? [148, 148, 148, 255] : [40, 40, 40, 255]).flat(),
  });
  const cross = [7, 11, 12, 13, 17];
  const filled = Array.from({ length: 25 }, (_, index) => index);
  const retained = filled.filter(i => i !== 6);
  const island = (frame, active) => ({ ...draw(frame),
    rgba: Array.from({ length: 25 }, (_, i) => {
      const v = i % 5 === 2 ? 60 : (active && i % 5 < 2 ? 148 : 40);
      return [v, v, v, 255];
    }).flat() });
  const shared = { runId: common.runId, invocation: editing, binarySha256, servedAssetsSha256: common.servedAssetsSha256 };
  return [
    { ...shared, name: "acquired-edit-brush-history", control: { ...reached, selector: "#seg-edit-tool" }, witness: {
      before: draw(0), brush: draw(0, cross), fill: draw(0, filled), undo: draw(0, cross), redo: draw(0, filled),
      clearedAfterReplacement: draw(0), counts: { brush: 5, fill: 20 }, retiredReply: true,
    } },
    { ...shared, name: "native-seg-export-reimport-seeded-edit", control: { ...reached, selector: "#seg-export" }, witness: {
      beforeExport: draw(1, retained), reloaded: draw(0), first: draw(0, filled), second: draw(1, retained),
      download: { ok: true, size: 1500, magic: "DICM", name: "segmentation.dcm", map: "1:1,17:2", skipped: "9" },
      seed: { revision: "3", changed: 1 },
    } },
    { ...shared, name: "acquired-region-grow", control: { ...reached, selector: "#seg-grow-scope" }, witness: {
      grown: island(0, true), untouched: island(1, false), distant: island(2, true), reverted: island(2, false),
      restored: island(2, true), preserved: draw(0, cross), counts: [10, 30, 20],
    } },
  ];
}
const editingOutput = rows => normalizeSegmentation(rows.map(line).join("\n"), direct(editing));

test("local native editing and observed SEG export/reimport have separate exact public actions", () => {
  const rows = editingOutput(editPackets()).viewerEvidence;
  assert.deepEqual(rows.map(row => [row.workflow, row.control, row.source, row.provider, row.tier]), [
    ["segmentation-region-grow", "#seg-grow-scope", "local", "cpu", "C"],
    ["segmentation-edit-acquired", "#seg-edit-tool", "local", "cpu", "C"],
    ["segmentation-export-reimport", "#seg-export", "local", "cpu", "C"],
  ]);
});
test("editing requires all three controls and rejects stale source, pixels, download or seed", () => {
  for (const [change, reason] of [
    [rows => { rows.pop(); }, /one exact/],
    [rows => { rows[1] = rows[0]; }, /selector mismatch/],
    [rows => { rows[0].control.visible = false; }, /not observed/],
    [rows => { rows[0].witness.brush.route = "worker-local-mpr-2d"; }, /native-acquired-canvas-2d/],
    [rows => { rows[0].witness.undo.rgba[50] = 0; }, /native label pixels/],
    [rows => { rows[0].witness.clearedAfterReplacement.local = false; }, /unqualified local/],
    [rows => { rows[0].witness.retiredReply = false; }, /strictly equal/],
    [rows => { rows[2].witness.distant.rgba[16] = 148; }, /wrong connected component/],
    [rows => { rows[2].witness.preserved.rgba[0] = 148; }, /native label pixels/],
    [rows => { rows[1].witness.first.viewport = 1; }, /different viewport/],
    [rows => { rows[1].witness.second.frame = 0; }, /unqualified local/],
    [rows => { rows[1].witness.download.magic = "JPG"; }, /download/],
    [rows => { rows[1].witness.seed.revision = "0"; }, /reimported seed/],
  ]) {
    const packets = editPackets();
    change(packets);
    assert.throws(() => editingOutput(packets), reason);
  }
});
test("editing observer independently waits for tool and export on the same served artifact", async () => {
  const [edit, exported, grow] = editPackets();
  const observer = await createSegmentationObserver({
    runId: common.runId, invocation: editing, binary, viewerUrl: "http://localhost:3000",
    observeControl: async (_page, _url, _scope, selector) => ({ ...reached, selector }),
    assets: {}, readServed: async () => common.servedAssetsSha256,
  });
  await observer.reach({}, edit.control.selector);
  observer.settle(edit.witness, edit.control.selector);
  await assert.rejects(observer.finish(() => {}), /each named action/);
  await observer.reach({}, exported.control.selector);
  observer.settle(exported.witness, exported.control.selector);
  await assert.rejects(observer.finish(() => {}), /each named action/);
  await observer.reach({}, grow.control.selector);
  observer.settle(grow.witness, grow.control.selector);
  const emitted = [];
  await observer.finish(value => emitted.push(value));
  assert.equal(normalizeSegmentation(emitted.join("\n"), direct(editing)).viewerEvidence.length, 3);
});

test("acquired Surface requires actual outline, source preview and same revision clear", () => {
  const invocation = "segmentation/surface-acquired";
  const background = Array.from({ length: 25 }, () => [40, 40, 40, 255]).flat();
  const ring = Array.from({ length: 25 }, (_, index) => {
    const gray = [6, 7, 8, 11, 13, 16, 17, 18].includes(index) ? 148 : 40;
    return [gray, gray, gray, 255];
  }).flat();
  const record = {
    ...packet(stack), invocation, name: "acquired-surface-outline-clear",
    witness: { acquiredSurface: true, route: "native-acquired-canvas-2d", source: "Planar Source",
      action: "select 0 surface outline", sources: ["first 0", "second 0", "third 0", "fourth 0", "fifth 0"],
      revision: "27", previewRevision: "27", previewFrame: "third 0", clearAction: "clear 27",
      base: background, outlined: ring, offPlane: background, returned: ring, cleared: background },
  };
  const result = normalizeSegmentation(line(record), direct(invocation));
  assert.deepEqual(result.viewerEvidence.map(row => [row.workflow, row.source, row.tier, row.outcome]), [
    ["segmentation-acquired-surface", "local", "C", "observed"],
  ]);
  for (const [field, value, reason] of [
    ["action", "select 0 surface fill", /native Surface selection/],
    ["previewRevision", "26", /Surface revision/],
    ["previewFrame", "fourth 0", /selected source frame/],
    ["clearAction", "clear 28", /different Surface revision/],
    ["outlined", background, /Surface outline differs/],
    ["offPlane", ring, /Surface background differs/],
  ]) {
    const raw = { ...record, witness: { ...record.witness, [field]: value } };
    assert.throws(() => normalizeSegmentation(line(raw), direct(invocation)), reason);
  }
});
