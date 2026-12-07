import assert from "node:assert/strict";
import { test } from "node:test";
import { verifyMprPresetWitness } from "./mpr-case-receipts.mjs";

function witness(source = "local", tier = "A") {
  const remote = source === "dicomweb";
  const grid = remote ? [[48, 32, 1.5, 2], [32, 4, 2, 5], [48, 4, 1.5, 5]]
    : [[48, 32, 1, 1], [32, 20, 1, 5], [48, 20, 1, 5]];
  const index = [remote ? 2 : 10, 24, 16];
  const points = [
    [[0, 16, remote ? 128 : 230], [16, 16, remote ? 230 : 255]],
    [[8, 0, 255], [24, remote ? 3 : 19, 255]],
    [[0, remote ? 3 : 19, 102], [16, remote ? 3 : 19, 205], [0, 0, remote ? 141 : 255]],
  ];
  const seriesUid = "2.25.2031101";
  return { start: { source, seriesUid, stack: true, frame: remote ? 0 : null }, layout: [3, 1],
    devices: ["[gpucount] device ok volume", "[gpucount] WebGL2 ANGLE Apple"],
    planes: index.map((still, viewport) => {
      const owner = { viewport, generation: 5 + viewport, series: 11, residency: 7 };
      const stamp = { mode: viewport + 1, index: still };
      return {
        publication: { ...owner, source, seriesUid, visible: true, settled: true, stamp, extent: [406, 270],
          grid: grid[viewport], replyId: 20 + viewport, latest: 25 + viewport, gpu: tier === "C" ? 0 : 1,
          window: { center: 40, width: 400, fn: "LINEAR" },
          event: { viewport, ...stamp, residency: 7, slabThickness: 0 } },
        provider: { kind: "provider", ...owner, tier },
        samples: points[viewport].map(([column, row, byte]) => ({ column, row, rgba: [byte, byte, byte, 255] })),
      };
    }),
  };
}

test("three physical preset planes attest only the addressed provider and source", () => {
  for (const source of ["local", "dicomweb"]) {
    for (const [tier, provider] of [["A", "webgpu"], ["B", "webgl2"], ["C", "cpu"]]) {
      assert.deepEqual(verifyMprPresetWitness(witness(source, tier), source), { tier, provider });
    }
  }
});

test("a missing viewport, wrong source, residency, pixel, alpha or provider cannot qualify", () => {
  for (const [mutate, error] of [
    [value => { value.start.frame = 1; }, /strictly deep-equal/],
    [value => { value.planes.pop(); }, /three visible preset canvases/],
    [value => { value.planes[1].publication.source = "dicomweb"; }, /another source/],
    [value => { value.planes[1].publication.residency++; }, /shared residency/],
    [value => { value.planes[2].samples[0].rgba[0]++; }, /physical pixel oracle/],
    [value => { value.planes[1].samples[1].rgba[3] = 0; }, /physical pixel oracle/],
    [value => { value.planes[2].provider.viewport = 0; }, /another cell owner/],
    [value => { value.planes[2].publication.window.center = 41; }, /strictly deep-equal/],
    [value => { value.planes[2].provider.tier = "B"; }, /inconsistent providers/],
  ]) {
    const sample = witness();
    mutate(sample);
    assert.throws(() => verifyMprPresetWitness(sample, "local"), error);
  }
});

test("missing and software adapters stay scoped despite exact pixels", () => {
  const missing = witness("dicomweb");
  missing.planes[0].provider = null;
  assert.deepEqual(verifyMprPresetWitness(missing, "dicomweb"),
    { reason: "addressed provider observation missing for a preset viewport" });
  const software = witness("local", "B");
  software.devices = ["[gpucount] WebGL2 SwiftShader"];
  assert.deepEqual(verifyMprPresetWitness(software, "local"),
    { reason: "physical adapter evidence missing for resolved tier B" });
});
