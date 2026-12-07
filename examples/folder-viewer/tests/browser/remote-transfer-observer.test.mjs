import assert from "node:assert/strict";
import { test } from "node:test";
import { imageTransferTrace } from "./remote-transfer-observer.mjs";

const stage = { worker: 1, kind: "stage", role: "decode", transfers: ["ArrayBuffer", "MessagePort"], imagePair: true };
const commands = { worker: 2, kind: "commands", role: "render", transfers: ["ArrayBuffer"], imagePair: true };
const checks = { worker: 3, kind: "checks-part10", role: "decode", transfers: ["ArrayBuffer"], localChecks: true, imagePair: false };
const both = [stage, commands];

test("only the proved, retired one-shot local Checks transfer leaves the image trace", () => {
  assert.deepEqual(imageTransferTrace({ outbound: both, terminated: [] }), both);
  assert.deepEqual(imageTransferTrace({ outbound: [stage, checks, commands], terminated: [3] }), both);
});

test("an unknown transferable or actual remote Checks packet stays subject to AC12", () => {
  const pixel = { worker: 1, kind: "raw-pixels", role: "decode", imagePair: true, transfers: ["ArrayBuffer"] };
  const report = { worker: 1, kind: "checks-staged", role: "decode", imagePair: true, transfers: ["ArrayBuffer"] };
  const outbound = [stage, checks, commands, pixel, report];
  const trace = imageTransferTrace({ outbound, terminated: [3] });
  assert.deepEqual(trace.filter(row => !["stage", "commands"].includes(row.kind) && row.transfers.length > 0),
    [pixel, report]);
});

test("remote-pair Checks, malformed one-shots and image stages outside the pair fail", () => {
  for (const [post, workers, error] of [
    [{ ...checks, localChecks: false }, [3], /unexpected Checks transfer/],
    [{ ...checks, imagePair: true }, [3], /unexpected Checks transfer/],
    [{ ...checks, transfers: ["ArrayBuffer", "MessagePort"] }, [3], /only its Part 10 file/],
    [checks, [], /did not retire once/],
    [checks, [3, 3], /did not retire once/],
    [{ ...stage, imagePair: false }, [3], /outside its DICOMweb pair/],
  ]) {
    assert.throws(() => imageTransferTrace({ outbound: [...both, post], terminated: workers }), error);
  }
  const wronglyReused = { ...commands, worker: 3 };
  assert.throws(() => imageTransferTrace({ outbound: [stage, checks, wronglyReused], terminated: [3] }),
    /local Checks worker was reused/);
});
