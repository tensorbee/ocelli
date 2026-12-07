// F-241 pixel identity and closed metric definitions. Pure helpers only.
// They start no browser, process sampler, encoder or performance acquisition.
import { median } from "./viewer_work.mjs";

/** Eight studio-range two-bit markers, read from actual presented pixels.
 * sample(x,y) returns RGBA at a source pixel mapped into the visible canvas.
 * The caller supplies the actual viewport mapping, never an HTML video readback.
 */
export function presentedVideoIdentity(sample) {
  const rgba = (x, y) => {
    const value = sample(x, y);
    if (!value || value.length !== 4 || value.some((v) => !Number.isInteger(v) || v < 0 || v > 255) || value[3] !== 255) {
      throw new Error("video identity needs an opaque actual canvas pixel");
    }
    return (value[0] + value[1] + value[2]) / 3;
  };
  // Neutral content outside the marker rejects an empty black canvas, which
  // would otherwise look like identity0. This is marker-format validation.
  const neutral = rgba(48, 48);
  if (neutral < 64 || neutral > 192) throw new Error("video identity neutral patch is absent");
  let code = 0;
  for (let block = 0; block < 8; block++) {
    const column = block % 4, row = Math.floor(block / 4);
    let total = 0;
    for (let y = 4; y < 12; y++) for (let x = 4; x < 12; x++) total += rgba(column * 16 + x, row * 16 + y);
    // Studio luma16,89,162,235 maps to grey0,85,170,255. Nearest symbol
    // decoding is the fixture's code, not a renderer comparison tolerance.
    const mean = total / 64;
    let pair = 0;
    for (let candidate = 1; candidate < 4; candidate++) if (Math.abs(mean - candidate * 85) < Math.abs(mean - pair * 85)) pair = candidate;
    code = code * 4 + pair;
  }
  return code;
}

/** The fixed fifty requests. Their order is reproducible, including repeats. */
export function videoSeekIndices(frames, seed = 0x241) {
  if (!Number.isSafeInteger(frames) || frames < 1 || frames > 65536 || !Number.isInteger(seed) || seed < 0 || seed > 0xffffffff) {
    throw new Error("video seek definition is invalid");
  }
  const indices = [];
  let value = seed;
  for (let index = 0; index < 50; index++) {
    value = (Math.imul(value, 1664525) + 1013904223) >>> 0;
    indices.push(value % frames);
  }
  return indices;
}

/** A wrong physical frame is a named miss, never a faster successful seek. */
export function foldVideoSeeks(observations, seededFrames) {
  if (!Array.isArray(observations) || observations.length !== 50) throw new Error("video seeks require all fifty observations");
  for (const row of observations) {
    if (!Number.isSafeInteger(row.requested) || row.requested < 0 || !Number.isSafeInteger(row.observed) || row.observed < 0 ||
        !Number.isFinite(row.elapsed_ms) || row.elapsed_ms < 0) throw new Error("video seek observation is invalid");
  }
  if (seededFrames !== undefined &&
      videoSeekIndices(seededFrames).some((index, at) => observations[at].requested !== index)) {
    throw new Error("video seeks do not match the seeded sequence");
  }
  const misses = observations.filter((row) => row.requested !== row.observed).map((row) => ({ ...row, reason: "presented-frame-mismatch" }));
  if (misses.length) return { status: "identity-miss", median_ms: null, p95_ms: null, misses };
  const sorted = observations.map((row) => row.elapsed_ms).sort((a, b) => a - b);
  return { status: "observed", median_ms: median(sorted), p95_ms: sorted[Math.ceil(sorted.length * 0.95) - 1], misses: [] };
}

/** Count physical changes once. Repeated canvas redraws are not new frames. */
export function foldVideoCine(presentations, startedAt, endedAt, expectedRate) {
  if (!Array.isArray(presentations) || !Number.isFinite(startedAt) || !Number.isFinite(endedAt) || endedAt - startedAt < 10000 ||
      !Number.isFinite(expectedRate) || expectedRate <= 0) throw new Error("video cine needs its full ten-second observation");
  let previous = null, previousTime = -Infinity, changed = 0;
  for (const row of presentations) {
    if (!Number.isFinite(row.at) || row.at < previousTime || !Number.isSafeInteger(row.identity) || row.identity < 0) throw new Error("video cine presentation is invalid");
    previousTime = row.at;
    if (row.at < startedAt) { previous = row.identity; continue; }
    if (row.at > endedAt) break;
    if (row.identity !== previous) changed++;
    previous = row.identity;
  }
  return { presented_changes: changed, presented_fps: changed * 1000 / (endedAt - startedAt), stream_fps: expectedRate };
}
