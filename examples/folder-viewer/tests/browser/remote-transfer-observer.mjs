import assert from "node:assert/strict";

// AC12 measures the paired DICOMweb image transport. A restored Folder
// image can generate its separate, one-shot Checks request during the same
// page interval. Keep the whole trace and account for that worker only
// when its observed ownership, payload and termination all agree.
export function imageTransferTrace({ outbound, terminated }) {
  const checks = outbound.filter(post => post.kind === "checks-part10");
  for (const post of checks) {
    assert(post.localChecks && !post.imagePair && post.role === "decode" &&
      Number.isSafeInteger(post.worker) && post.worker > 0, "unexpected Checks transfer on the image transport");
    assert.deepEqual(post.transfers, ["ArrayBuffer"], "local Checks must transfer only its Part 10 file");
    assert.equal(outbound.filter(entry => entry.worker === post.worker).length, 1, "local Checks worker was reused");
    assert.equal(terminated.filter(worker => worker === post.worker).length, 1, "local Checks worker did not retire once");
  }
  const imageTrace = outbound.filter(post => post.kind !== "checks-part10");
  for (const post of imageTrace) {
    if (post.kind === "stage" || post.kind === "commands") {
      assert.equal(post.imagePair, true, "image transfer was sent to a worker outside its DICOMweb pair");
    }
  }
  return imageTrace;
}
