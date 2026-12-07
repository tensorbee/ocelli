import { test } from "node:test";
import assert from "node:assert/strict";
import { foldVideoSeeks, videoSeekIndices } from "../src/video_playback_metrics.mjs";

test("native MPEG-2 timings reject fifty correctly answered requests for the wrong sequence", () => {
  const rows = videoSeekIndices(300).map(requested => ({ requested, observed: requested, elapsed_ms: 1 }));
  rows[0] = { requested: 299, observed: 299, elapsed_ms: 1 };
  assert.throws(() => foldVideoSeeks(rows, 300), /seeded sequence/);
});

import { qualifyGold, qualifyNativeSample, qualifyNativeVerification } from "../src/runners/codec_mpeg2_decode.mjs";
import { qualifyLibraryCine } from "../src/mpeg2_bench_browser.mjs";

const HASH = "f".repeat(64);
const KEYS = Array.from({ length: 10 }, (_, index) => index * 30);
const identities = Array.from({ length: 300 }, (_, index) => index);

function hdGold() {
  return {
    schemaVersion: 1, workload: "hd", source_depth: 8,
    case: { codec: "mpeg2", depth: 8, container: "mpegts", width: 1920, height: 1080,
      frames: 300, rate: 30, gop: 30, mpeg2_level: 4, syntax: "1.2.840.10008.1.2.4.101",
      b_frames: 2, fragments: 1 },
    observed: { format: "mpegts", frames: 300, random_access: KEYS, closed_gop_count: 10,
      picture_types: identities.map(index => ["I", "B", "P"][index % 3]),
      stream: { codec_name: "mpeg2video", profile: "Main", level: 4, r_frame_rate: "30/1",
        width: 1920, height: 1080, pix_fmt: "yuv420p" } },
    decoded_frames: identities.map(n => ({ n, identity: n, y: HASH, cb: HASH, cr: HASH })),
    clip_sha256: HASH, dicom_sha256: HASH, generator_sha256: HASH, writer_sha256: HASH,
    identity_generator_sha256: HASH, source_sha256: HASH, tools: { ffmpeg: "fixture", ffprobe: "fixture" },
  };
}

test("only independently identified SD or HD benchmark pictures can be timed", () => {
  const gold = hdGold();
  assert.equal(qualifyGold(JSON.stringify(gold), "hd").decoded_frames.at(-1).identity, 299);
  assert.throws(() => qualifyGold(JSON.stringify(gold), "sd"), /declared stream/);
  gold.decoded_frames[299].identity = 43;
  assert.throws(() => qualifyGold(JSON.stringify(gold), "hd"), /decoded picture identity/);
  gold.decoded_frames.pop();
  assert.throws(() => qualifyGold(JSON.stringify(gold), "hd"), /decoded picture identity/);
});

test("native verification rejects an otherwise good result from different bytes or a missing tail", () => {
  const record = { sha256: HASH, keys: KEYS, identities };
  assert.equal(qualifyNativeVerification(record, hdGold()).identities.length, 300);
  assert.throws(() => qualifyNativeVerification({ ...record, sha256: "a".repeat(64) }, hdGold()), /same MPEG-2/);
  assert.throws(() => qualifyNativeVerification({ ...record, identities: identities.slice(0, 299) }, hdGold()), /same MPEG-2/);
});

test("native timings need the correct physical identity even for an otherwise valid fast seek", () => {
  const seeks = videoSeekIndices(300).map(requested => ({ requested, observed: requested, elapsed_ms: 0.5 }));
  const record = { sha256: HASH, window_ms: 100, result: { clip_ms: 50, frames: 300, seeks } };
  assert.equal(qualifyNativeSample(record, hdGold()).decoded_fps, 6000);
  seeks[0].observed = (seeks[0].requested + 1) % 300;
  assert.throws(() => qualifyNativeSample(record, hdGold()), /wrong picture/);
});

test("library cine is a fixed interval with an opaque seed, distinct pictures and a contiguous sequence", () => {
  const sample = { at: 100, end: 10_100, late: 0, presented: [
    { at: 99, identity: 0 }, { at: 120, identity: 1 },
    { at: 125, identity: 1 }, { at: 150, identity: 2 },
    { at: 10_101, identity: 7 },
  ] };
  const result = qualifyLibraryCine(sample, 25);
  assert.equal(result.presented_changes, 2);
  assert.equal(result.qualified, true);
  sample.presented[3].identity = 3;
  const miss = qualifyLibraryCine(sample, 25);
  assert.equal(miss.qualified, false);
  assert.deepEqual(miss.misses, [{ at: 150, expected: 2, observed: 3 }]);
  sample.presented[0].identity = null;
  assert.throws(() => qualifyLibraryCine(sample, 25), /seed/);
});


import { profileVideoWorker } from "../src/mpeg2_bench_browser.mjs";

test("worker profile separates message roundtrip from scheduler idle without changing requests", () => {
  let now = 10;
  const posts = [];
  const listeners = new Set();
  const worker = {
    postMessage(...args) { posts.push(args); },
    addEventListener(_type, listener) { listeners.add(listener); },
    removeEventListener(_type, listener) { listeners.delete(listener); },
  };
  const originalPost = worker.postMessage;
  const profile = profileVideoWorker(worker, () => now);
  const deliver = (data) => { for (const listener of listeners) listener({ data }); };
  const first = { type: "show", id: 4, index: 1 };
  const transfers = [];
  worker.postMessage(first, transfers);
  now = 22;
  deliver({ type: "shown", id: 4, index: 1, ok: true, presentedIndex: 1 });
  now = 62;
  worker.postMessage({ type: "show", id: 5, index: 2 }, []);
  now = 73;
  // An unrelated event cannot settle the pending show.
  deliver({ type: "events", id: 5 });
  assert.equal(profile.rows[1].settled_at, null);
  deliver({ type: "shown", id: 5, index: 2, ok: true, presentedIndex: 2 });
  now = 113;
  worker.postMessage({ type: "show", id: 6, index: 3 }, []);
  now = 125;
  deliver({ type: "shown", id: 6, index: 3, ok: false, presentedIndex: 2 });
  now = 165;
  worker.postMessage({ type: "show", id: 7, index: 3 }, []);
  assert.deepEqual(profile.rows, [
    { id: 4, index: 1, issued_at: 10, settled_at: 22, worker_roundtrip_ms: 12, idle_after_previous_ms: null, ok: true, presented_index: 1 },
    { id: 5, index: 2, issued_at: 62, settled_at: 73, worker_roundtrip_ms: 11, idle_after_previous_ms: 40, ok: true, presented_index: 2 },
    { id: 6, index: 3, issued_at: 113, settled_at: 125, worker_roundtrip_ms: 12, idle_after_previous_ms: 40, ok: false, presented_index: 2 },
    { id: 7, index: 3, issued_at: 165, settled_at: null, worker_roundtrip_ms: null, idle_after_previous_ms: 40, ok: null, presented_index: null },
  ]);
  assert.equal(posts[0][0], first);
  assert.equal(posts[0][1], transfers);
  profile.stop();
  assert.equal(worker.postMessage, originalPost);
  assert.equal(listeners.size, 0);
});
