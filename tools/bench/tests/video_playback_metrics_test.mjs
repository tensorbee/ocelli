import { test } from "node:test";
import assert from "node:assert/strict";
import { presentedVideoIdentity, videoSeekIndices, foldVideoSeeks, foldVideoCine } from "../src/video_playback_metrics.mjs";

function actualPattern(code) {
  return (x, y) => {
    let grey = 130;
    if (y < 32 && x < 64) {
      const place = Math.floor(y / 16) * 4 + Math.floor(x / 16);
      grey = ((code >>> (14 - 2 * place)) & 3) * 85;
    }
    return [grey, grey, grey, 255];
  };
}

test("all300 displayed codes include the ninth bit, and neutral content rejects a blank canvas", () => {
  for (let code = 0; code < 300; code++) assert.equal(presentedVideoIdentity(actualPattern(code)), code);
  assert.equal(presentedVideoIdentity(actualPattern(65535)), 65535);
  assert.throws(() => presentedVideoIdentity(() => [0, 0, 0, 255]), /neutral patch/);
  assert.throws(() => presentedVideoIdentity(() => [130, 130, 130, 0]), /opaque/);
});

test("seeded seek requests are fifty bounded reproducible physical indices", () => {
  const indices = videoSeekIndices(300);
  assert.equal(indices.length, 50);
  assert.deepEqual(indices, videoSeekIndices(300));
  assert.ok(indices.some((index) => index >= 256));
  assert.ok(indices.every((index) => index >= 0 && index < 300));
  assert.notDeepEqual(indices, videoSeekIndices(300, 0x242));
});

test("nearest-rank p95 and even median use fifty qualified actual frame observations", () => {
  const observations = Array.from({ length: 50 }, (_, n) => ({ requested: n, observed: n, elapsed_ms: 50 - n }));
  assert.deepEqual(foldVideoSeeks(observations), { status: "observed", median_ms: 25.5, p95_ms: 48, misses: [] });
  observations[3].observed = 2;
  const result = foldVideoSeeks(observations);
  assert.equal(result.status, "identity-miss");
  assert.equal(result.median_ms, null);
  assert.equal(result.p95_ms, null);
  assert.equal(result.misses[0].reason, "presented-frame-mismatch");
  assert.throws(() => foldVideoSeeks(observations.slice(1)), /fifty/);
});

test("cine ignores redraws, counts actual wrap and refuses a shortened observation", () => {
  const rows = [{ at: -1, identity: 0 }, { at: 0, identity: 0 }, { at: 500, identity: 1 },
    { at: 501, identity: 1 }, { at: 1000, identity: 2 }, { at: 9999, identity: 0 }, { at: 10001, identity: 1 }];
  assert.deepEqual(foldVideoCine(rows, 0, 10000, 30), { presented_changes: 3, presented_fps: 0.3, stream_fps: 30 });
  assert.throws(() => foldVideoCine(rows, 0, 9999, 30), /ten-second/);
});
