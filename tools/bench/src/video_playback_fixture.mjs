// The F-241 video fixture contract, and its validation.
//
// The clips the video subjects measure are produced by the corpus producer's
// stable benchmark CLI, never by this harness and never by a second encoder:
//
//   uv run scripts/corpus_synth.py --benchmark-video hd|sd --out DIR
//
// That command wraps the accepted `scripts/video_synth.py` generator and
// writes exactly three things under DIR, and nothing else:
//
//   DIR/dicom/video_<id>.dcm      the Part 10 file the viewer opens
//   DIR/stream/video_<id>.mp4     the container stream
//   DIR/stream/video_<id>_gold.json   the accepted generator's gold record
//
// The gold record is the identity check. It carries the generator's own
// ffprobe facts and every decoded frame's identity, and this module refuses a
// fixture whose gold does not assert all of them, including every identity
// past 256, so neither generator nor reader can truncate at one byte. It also
// asserts the digest of the Part 10 file that wraps the validated stream, so
// the wrapped input is the producer's own audit and not merely a file that
// exists. No manifest row is added for a benchmark clip. No measurement
// happens here.

import { createHash } from "node:crypto";

/** The two registered clips, with the facts the gold record must assert. */
export const VIDEO_WORKLOAD_IDS = ["hd", "sd"];

export const VIDEO_WORKLOADS = {
  hd: { width: 1920, height: 1080, frames: 300, rate: 30, gop: 30 },
  sd: { width: 720, height: 576, frames: 250, rate: 25, gop: 30 },
};

export const FIXTURE_GENERATOR = "scripts/corpus_synth.py:benchmark-video-v1";

/** The stable corpus producer command for one workload. Never run by tests. */
export function videoFixtureCommand(workloadId, outDirectory) {
  if (!VIDEO_WORKLOAD_IDS.includes(workloadId)) {
    throw new Error(`unknown video workload ${JSON.stringify(workloadId)}`);
  }
  if (typeof outDirectory !== "string" || outDirectory.length === 0) {
    throw new Error("the video fixture command needs an output directory");
  }
  return {
    command: "uv",
    args: ["run", "scripts/corpus_synth.py", "--benchmark-video", workloadId, "--out", outDirectory],
  };
}

/** The three files one workload's fixture layout must contain. */
export function videoFixtureLayout(workloadId) {
  if (!VIDEO_WORKLOAD_IDS.includes(workloadId)) {
    throw new Error(`unknown video workload ${JSON.stringify(workloadId)}`);
  }
  return {
    dicom: `dicom/video_${workloadId}.dcm`,
    stream: `stream/video_${workloadId}.mp4`,
    gold: `stream/video_${workloadId}_gold.json`,
  };
}

function randomAccessExpectation(definition) {
  const keys = [];
  for (let at = 0; at < definition.frames; at += definition.gop) keys.push(at);
  return keys;
}

/**
 * Validate one gold record's shape and every identity it asserts.
 *
 * The gold record is the accepted generator's own output. The decoded_frames
 * rows are checked one by one, so a generator or reader that stopped at
 * frame 255 cannot produce a valid HD fixture: identities 256 to 299 must be
 * present and must each equal their own index.
 */
export function readVideoFixtureGold(text, workloadId) {
  const definition = VIDEO_WORKLOADS[workloadId];
  if (definition === undefined) {
    throw new Error(`unknown video workload ${JSON.stringify(workloadId)}`);
  }
  let gold;
  try {
    gold = JSON.parse(text);
  } catch (error) {
    throw new Error(`the video fixture gold record is not valid JSON: ${error.message}`);
  }
  if (gold === null || typeof gold !== "object" || Array.isArray(gold)) {
    throw new Error("the video fixture gold record is not an object");
  }
  if (gold.workload !== workloadId) {
    throw new Error("the video fixture gold record names a different workload");
  }
  for (const field of ["width", "height", "frames", "rate", "gop"]) {
    if (gold[field] !== definition[field]) {
      throw new Error(`the video fixture gold record's ${field} differs from the workload`);
    }
  }
  if (gold.codec !== "h264" || gold.profile !== "High" || gold.container !== "mp4") {
    throw new Error("the video fixture gold record names a different codec, profile or container");
  }
  if (gold.level !== "4.1") {
    throw new Error("the video fixture gold record names a different level");
  }
  if (typeof gold.ffmpeg !== "string" || gold.ffmpeg.length === 0) {
    throw new Error("the video fixture gold record names no encoder version");
  }
  if (!/^[a-f0-9]{64}$/.test(gold.clip_sha256 ?? "")) {
    throw new Error("the video fixture gold record carries no clip digest");
  }
  // The producer's own source digest, carried by the accepted generator's
  // record, is the fixture's source identity.
  if (gold.generator_sha256 !== undefined && !/^[a-f0-9]{64}$/.test(gold.generator_sha256)) {
    throw new Error("the video fixture gold record's generator source digest is not a sha256 hex digest");
  }
  // The Part 10 digest is the producer contract's own audit of the wrapped
  // stream: a gold record that does not assert it leaves the correspondence
  // between the validated stream and the Part 10 file unproven.
  if (!/^[a-f0-9]{64}$/.test(gold.dicom_sha256 ?? "")) {
    throw new Error("the video fixture gold record carries no Part 10 digest");
  }
  const observed = gold.observed;
  if (observed === null || typeof observed !== "object" || Array.isArray(observed)) {
    throw new Error("the video fixture gold record carries no probe facts");
  }
  if (observed.frames !== definition.frames) {
    throw new Error("the video fixture probe frame count differs from the workload");
  }
  if (JSON.stringify(observed.random_access) !== JSON.stringify(randomAccessExpectation(definition))) {
    throw new Error("the video fixture probe random access positions differ from its group of pictures");
  }
  const decoded = gold.decoded_frames;
  if (!Array.isArray(decoded) || decoded.length !== definition.frames) {
    throw new Error("the video fixture gold record does not carry every decoded frame");
  }
  for (let index = 0; index < decoded.length; index += 1) {
    const row = decoded[index];
    if (row === null || typeof row !== "object" || row.n !== index || row.identity !== index) {
      throw new Error(`the video fixture gold record's decoded frame ${index} does not assert its own identity`);
    }
    for (const plane of ["y", "cb", "cr"]) {
      if (!/^[a-f0-9]{64}$/.test(row[plane] ?? "")) {
        throw new Error(`the video fixture gold record's decoded frame ${index} carries no ${plane} digest`);
      }
    }
  }
  return gold;
}

/**
 * Validate one workload's fixture on disk, or refuse.
 *
 * `io.stat(path)` returns null or throws for an absent file, `io.read(path)`
 * returns its bytes, and `io.digest(path)` returns the file's sha256 hex.
 * All three are injected so the checks are testable without fixture bytes.
 */
export async function validateVideoFixture(root, workloadId, io) {
  const layout = videoFixtureLayout(workloadId);
  const paths = Object.fromEntries(
    Object.entries(layout).map(([key, relative]) => [key, `${root}/${relative}`]),
  );
  let goldText;
  try {
    goldText = await io.read(paths.gold);
  } catch {
    throw new Error(`the video fixture has no gold record at ${layout.gold}`);
  }
  const gold = readVideoFixtureGold(goldText, workloadId);
  let streamDigest;
  try {
    streamDigest = await io.digest(paths.stream);
  } catch {
    throw new Error(`the video fixture has no stream at ${layout.stream}`);
  }
  if (streamDigest !== gold.clip_sha256) {
    throw new Error("the video fixture stream does not match its gold record's clip digest");
  }
  let dicomStat;
  try {
    dicomStat = await io.stat(paths.dicom);
  } catch {
    dicomStat = null;
  }
  if (!dicomStat || dicomStat.size < 1) {
    throw new Error(`the video fixture has no Part 10 file at ${layout.dicom}`);
  }
  let dicomDigest;
  try {
    dicomDigest = await io.digest(paths.dicom);
  } catch {
    throw new Error(`the video fixture has no Part 10 file at ${layout.dicom}`);
  }
  if (dicomDigest !== gold.dicom_sha256) {
    // A Part 10 file that merely exists is not the clip's container: only
    // the bytes the producer's own audit asserts are accepted.
    throw new Error("the video fixture Part 10 file does not match its gold record's Part 10 digest");
  }
  return {
    workload: workloadId,
    dicomPath: paths.dicom,
    mp4Path: paths.stream,
    gold,
    identity: {
      clip_sha256: gold.clip_sha256,
      gold_sha256: createHash("sha256").update(goldText).digest("hex"),
      dicom_sha256: dicomDigest,
      dicom_bytes: dicomStat.size,
      generator: FIXTURE_GENERATOR,
      ...(gold.generator_sha256 !== undefined ? { generator_sha256: gold.generator_sha256 } : {}),
    },
  };
}

/**
 * Provision one workload's fixture: validate what is there, and when it is
 * absent or refuses, generate it with the stable corpus producer command and
 * validate again. Generation never runs inside a test: `services.generate`
 * is injected, and the default spawns the real CLI, which only an authorized
 * acquisition ever does.
 */
export async function ensureVideoFixture(root, workloadId, services = {}) {
  const io = services.io;
  if (!io) throw new Error("video fixture provisioning needs io services");
  try {
    return await validateVideoFixture(root, workloadId, io);
  } catch (error) {
    if (!services.generate) {
      throw error;
    }
    await services.generate(root, workloadId);
    try {
      return await validateVideoFixture(root, workloadId, io);
    } catch (after) {
      throw new Error(`the video fixture did not become valid after generation: ${after.message}`);
    }
  }
}
