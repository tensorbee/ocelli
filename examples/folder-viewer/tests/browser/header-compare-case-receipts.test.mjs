import assert from "node:assert/strict";
import test from "node:test";
import { compareControl, copyControl, verifyHeaderCompare } from "./header-compare-case-receipts.mjs";

const sample = () => {
  const digest = "a".repeat(64);
  const action = selector => ({ selector, visible: true, enabled: true });
  return {
    controls: { compare: action(compareControl), copy: action(copyControl) },
    detailsOpen: true, headerCount: 30, paintedCount: 34, files: ["pair/a.dcm", "pair/b.dcm"],
    changedCenter: ["(0028,1050)", "WindowCenter", "changed", "DS", "40", "DS", "60"],
    requests: { count: 1, changedA: true, changedB: true, gone: [410, 410], oneHold: true },
    clipboard: { precedingWrites: 3, writes: 4, lines: 35, fourFields: true,
      header: "path\tresult\tA pair/a.dcm\tB pair/b.dcm", sha256: digest, expectedSha256: digest },
  };
};

test("recognizes a displayed file diff and exact clipboard write", () => {
  assert.doesNotThrow(() => verifyHeaderCompare(sample()));
});

test("rejects hidden actions and comparing the wrong files or center", () => {
  const hidden = sample();
  hidden.controls.compare.visible = false;
  assert.throws(() => verifyHeaderCompare(hidden), /public header action/);
  const wrong = sample();
  wrong.changedCenter[6] = "40";
  assert.throws(() => verifyHeaderCompare(wrong));
  const swapped = sample();
  swapped.files.reverse();
  assert.throws(() => verifyHeaderCompare(swapped));
});

test("rejects mismatched clipboard content and a missing write", () => {
  const wrong = sample();
  wrong.clipboard.sha256 = "b".repeat(64);
  assert.throws(() => verifyHeaderCompare(wrong));
  const missing = sample();
  missing.clipboard.writes = 3;
  assert.throws(() => verifyHeaderCompare(missing));
});

test("rejects a first pair that did not hold both files again under one hold", () => {
  for (const mutate of [
    value => { value.requests.count = 2; },
    value => { value.requests.changedA = false; },
    value => { value.requests.changedB = false; },
    value => { value.requests.gone = [200, 410]; },
    value => { value.requests.gone = [410]; },
    value => { value.requests.oneHold = false; },
    value => { value.requests = { count: 2, changedA: true, changedB: true }; },
  ]) {
    const changed = sample();
    mutate(changed);
    assert.throws(() => verifyHeaderCompare(changed), /exact local comparison/);
  }
});
