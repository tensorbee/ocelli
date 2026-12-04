/**
 * The library video consumer in a real Chrome, F-241.
 *
 * Everything here is the plan's browser evidence and it needs three things
 * the rest of the tree does not carry: the built AC21 third module, the
 * built `@ocelli/core` beside it, and a Chrome with an H.264 decoder. The
 * repository's bundled Chromium has no H.264, so this suite launches the
 * stable channel through Playwright's `channel: 'chrome'` and fails loudly
 * when the build or the browser is missing rather than reading as skipped.
 *
 *   wasm-pack: bin/ocelli.sh wasm-video          (crates/ocelli-wasm/pkg-video)
 *   library:   npm run build -w @ocelli/core     (packages/core/dist)
 *   run:       node packages/core/browser/video.mjs
 *
 * The clips are the identity fixtures beside the demux tests, whose gold
 * this file reads and whose reader is written from the generator's own
 * paragraph, never from the production demuxer or converter.
 *
 * What runs, in order:
 *
 *   AC11  shuffled seek all N through `loadVideo`, frame identity counted
 *         N of N from the presented canvas's own readback.
 *   F-242 S2  the mpeg2 module over `mpeg2ModuleUrl`: a sequential then a
 *         shuffled show of all 12 samples, each shown frame settled on its
 *         own index and reproducing that index's own canvas digest, the
 *         twelve digests pairwise distinct, and every shown index reading
 *         back its own embedded marker from the canvas, the absolute
 *         identity the H.264 standing identity cases read.
 *   AC12  the worker's decoded planes against the gold's ffmpeg digests,
 *         byte for byte, hashed in the worker where the pixels are, over
 *         all N frames with the row count asserted.
 *   AC26  a planted `copyTo` rejection: the frame is observed closed in the
 *         rejection's own continuation, the show refuses by name, and the
 *         next show succeeds on the freed slot; plus a main-thread probe
 *         that records both directions of every message and walks each
 *         value for a `VideoFrame` or an `ImageBitmap`.
 *   wave A  the Part 10 instance composition: synthetic instances around
 *         the existing clips, opened through the production library's
 *         `loadVideo({ instance })` on the real native route, each new
 *         frame identity qualified by a publication witness (presented
 *         index, producer revision, equal DOM and worker extent and hash,
 *         opaque bitmap) before the embedded code is read, plus the blank
 *         negative that proves the witness rejects a skipped blit.
 *   wave B1a  the held-support race: an older raw candidate's actual
 *         `VideoDecoder.isConfigSupported` answer is held after it exists,
 *         a newer instance candidate accepts and presents its own frame 5,
 *         then the release lets the older candidate settle Superseded16
 *         exactly once while the newer source keeps its metadata, epoch,
 *         pixels and callbacks.
 *   wave B1b  the same race in the reverse valid direction, an older held
 *         instance candidate against a newer raw one.
 *   wave B1c  an empty newer instance over a held raw candidate: the
 *         native Instance20 refusal retires the held candidate, the seed's
 *         same-module selection, metadata, pixels and callbacks survive,
 *         and the changed 64x48 resize republishes the seed's own top 48
 *         rows with zero decode submissions.
 *   wave B1d  the same invalid-newer flow over the remaining held-candidate
 *         and invalid-input permutations: nonempty malformed instances
 *         over held raw and held instance candidates, an invalid raw UID
 *         refusing native NotVideo over a held instance, and an empty
 *         instance over a held instance, each row bound to its actual
 *         posted input facts.
 *   wave B2a  the two held-copy replacement directions: A's first show2
 *         has its actual copy held after the real copyTo resolved, B
 *         replaces A through the opposite input and publishes its own
 *         first show2, A's held show settles Superseded16 before the
 *         release, and the release closes A's exact frame exactly once
 *         without moving B's publication; the changed 64x48 resize then
 *         republishes B's retained frame with zero decode submissions.
 *         Each row records every original shown reply by its request id
 *         beside the unchanged forwarding and copies the named ring
 *         events the public listener delivered, requires both complete
 *         histories unchanged after the late close and the resize, and
 *         closes and terminates its own source and worker in a finally
 *         on every path, where a passing row fails on any cleanup error
 *         and every pending row wait is disposed before the next row.
 *   wave B2b  the two accepted-source range ownership rows: the accepted
 *         source sets a cine range and publishes a qualified frame
 *         inside it, a nonempty malformed newer instance refuses its own
 *         native and public Instance20 through the production open while
 *         the range, metadata, named ring history, shown replies,
 *         callbacks, selection and physical publication are re-proved
 *         unchanged before any recovery, an unchanged same-tuple public
 *         resize then answers with its own geometry-correlated
 *         acknowledgement naming the worker's currently accepted epoch
 *         and presented index without republishing or clearing the
 *         bitmap, and the valid opposite source finally adopts through
 *         the same public open, where the adoption itself clears the
 *         range getter even when the old range stays numerically valid
 *         in the new sample table. Every publication is also bound to a
 *         fixture-derived source-class discriminator, the unwindowed
 *         neutral-chroma identity clip counting zero chromatic pixels
 *         and the coloured crop clip counting more than zero, so a
 *         retained identity bitmap cannot pass a crop publication. Raw
 *         identity60's range 48..59 meets instance crop4, and crop4's
 *         range 1..2 meets raw identity60, so a range reset implemented
 *         only for out-of-bounds old ranges cannot pass.
 *   wave B2b close cases  public close with an actual held copy: the
 *         qualified seed3 publication is witnessed and its full RGBA,
 *         extent, metadata, shown reply, named ring history, callback
 *         history, producer revision and presented index are saved
 *         before the held show5, whose real copyTo layout is retained
 *         worker-locally with the exact frame live and close count0.
 *         The public close rejects the pending show5 promise Released17
 *         exactly once and is idempotent, a supplied-worker task
 *         barrier causally after the production release handler proves
 *         the retained facts: the producer revision and presented index
 *         stay at their pre-close publication values, the Session
 *         selection stays 5, the physical bitmap stays seed3, the
 *         public metadata and shown claim stay seed facts, and the
 *         native shown refusal17 arrives by its own request id,
 *         separately from the public promise. Releasing the same real
 *         layout then closes the exact held object once with null
 *         format and zero coded dimensions, a second task barrier after
 *         the copy continuation exposes no duplicate close, no second
 *         settlement and no late successful shown reply, and every
 *         retained fact is re-proved unchanged. Later setFrame rejects
 *         Released17 locally, a newly attempted shape-valid open
 *         rejects VideoError0 locally and resize throws
 *         VideoControlRefused naming state, none posting a production
 *         command, and the supplied worker is terminated in a finally
 *         on every path.
 *   wave B2b close case 2  public close with an actually held support
 *         answer: the qualified seed3 publication is witnessed and its
 *         full RGBA, extent, opacity, metadata, shown reply, named ring
 *         history, callback history, producer revision and presented
 *         index are saved, then a distinct valid crop4 replacement's
 *         actual original isConfigSupported answer is held after it
 *         exists through the production open, whose own request id,
 *         issued intent and stream kind are bound to the reached-hold
 *         notice. The public close rejects the pending candidate
 *         promise Released17 exactly once and is idempotent, before
 *         the answer's release. Releasing that same original answer
 *         lets the delegated native open continue, and this operation's
 *         own opened reply names Superseded16 by its own id and intent,
 *         never the global refusal and never the public promise's code.
 *         Decoder construction, configuration and close counters
 *         distinguish the accepted old decoder's release close from a
 *         candidate that never constructed or configured, the Session
 *         selection stays 3 with count60, the physical seed3 bitmap,
 *         extent, metadata, named ring and callback histories stay
 *         retained unchanged, and the later setFrame17, shape-valid
 *         open0 and state resize refusals stay local without posting,
 *         with the supplied worker terminated in a finally on every
 *         path.
 *   wave B2b uncaught worker error  the same held-support shape, but the
 *         stimulus is one actual uncaught throw of one fixed synthetic
 *         tagged Error scheduled on the worker's own event loop outside
 *         any catch. Two independent observations are registered before
 *         any stimulus, an additive real error-event listener on this
 *         exact supplied Worker and the existing public source.onError
 *         callback, and the library's own worker.onerror property is
 *         never overwritten or called. The held crop4 candidate's
 *         public open stays pending with the seed source adopted, the
 *         browser's actual Worker error event names the tag, the public
 *         error callback fires once with code0, and the pending promise
 *         rejects VideoError0 exactly once, its settlement observed
 *         separately from the event. The later open and setFrame
 *         refuse VideoError0 locally and resize throws
 *         VideoControlRefused naming state with the recorded request
 *         ids proving nothing was posted. A fresh nonce task barrier
 *         then proves the worker's event loop still runs, the held
 *         original support answer is released unchanged, and the
 *         candidate's own opened reply is accepted natively by its own
 *         id, intent and accepted epoch while the page adopts nothing:
 *         the seed's metadata, range, shown claim, named ring and
 *         callback histories and physical RGBA, extent and opacity stay
 *         retained without a recovery show, and the tagged exception is
 *         the only console error the row may produce.
 *
 *   wave B3a  the three adoption and delivery cases. Case one holds an
 *         actually accepted crop4 candidate's real successful opened reply
 *         only after native acceptance and production reply construction,
 *         issues a shape-valid invalid raw candidate with a recognised
 *         nonvideo UID that refuses its own native NotVideo, releases the
 *         held reply once and requires A's pending promise to settle its
 *         own success while the shell adopts A's epoch and count4
 *         visible56 metadata despite the newer issued refusal, with the
 *         shown claim reset, and qualifies A's first show2 by its own
 *         posted show, one delegated native video_show call and nonzero
 *         actual decode submissions. Case two holds A while a newer raw
 *         candidate actually accepts and wins permanently: B's
 *         post-adoption range, show50, opaque worker-DOM pixels,
 *         selection, shown reply and named ring history are saved and
 *         re-proved unchanged after A's released original success settles
 *         its own success, so no retrospective adoption or second range
 *         reset can hide, and a later distinct B show proves continued
 *         operation under B's own epoch. Case three posts a narrow
 *         actual-acceptance notice in the worker reply wrapper immediately
 *         before forwarding the original successful opened reply in the
 *         same synchronous call, and the page's notice listener issues the
 *         preconstructed invalid raw candidate synchronously before
 *         returning, so the observed page order is notice received, B
 *         issued, A's opened delivered, with B's own native refusal and
 *         A's adoption observed afterward. Every row runs its own
 *         registered wait, deadline and listener discipline and closes and
 *         terminates its own source and supplied worker in a finally on
 *         every path.
 *
 *   wave B3b  the three source and geometry controls. Case one holds an
 *         actually accepted crop4's real opened reply while the shell still
 *         adopts the old identity60 source, and the public old-epoch show2,
 *         numerically valid in both sample tables and different from A's
 *         own native selection0, refuses its own Superseded16 before any
 *         delegated native video_show call, decode submission or selection
 *         movement, after which the release adopts A and A's first show2
 *         qualifies. Case two holds the old show2's already produced
 *         successful shown reply only after actual native publication and
 *         A's opened reply separately, then a changed stale resize64x48
 *         physically clears the canvas under its own foreign A epoch with
 *         changed true, a null producer index and a new producer revision
 *         and zero native publish, show and decode calls, the released
 *         original shown success settles historically without reviving the
 *         blank canvas, and the duplicate public2 posts and receives its
 *         own stale16 instead of a zero-post duplicate success before A
 *         adopts and recovers at the current 64x48 through a nonsquare
 *         bitmap witness. Case three issues an unchanged stale resize at
 *         the same css 64x64 dpr1, whose acknowledgement names the foreign
 *         epoch with changed false while the seed3 bitmap's hash, extent
 *         and opacity stay beside the installation's own null producer
 *         index and advanced producer revision, and the duplicate public3
 *         resolves with zero posted show and zero native show, publish or
 *         decode calls once the geometry pending claim has cleared, before
 *         A's release, adoption and qualified first show2 recovery. The
 *         delegated native publisher calls are counted by a narrow
 *         delegating named export in the same test shim, observation only,
 *         separate from the video_show counter and the decode submissions.
 *
 * AC13's ten-second measured run is recorded as pending, not scored here:
 * timing needs the exclusive quiet slot the coordinator schedules, and this
 * suite only proves the schedule runs and follows the stream's own order.
 *
 * No acceptance is claimed by a mock: every row runs the built module, the
 * built worker and the real decoder.
 */

import { createServer } from "node:http";
import { createHash } from "node:crypto";
import { Buffer } from "node:buffer";
import { readFile, access, mkdir, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import assert from "node:assert/strict";
import { presentedVideoIdentity } from "../../../tools/bench/src/video_playback_metrics.mjs";

const require = createRequire(new URL("../../../tools/bench/package.json", import.meta.url));
// The package is CommonJS, so its names may arrive only on `default`.
const loaded = await import(pathToFileURL(require.resolve("playwright")).href);
const chromium = loaded.chromium ?? loaded.default.chromium;

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "..", "..", "..");
const CORE_DIST = join(ROOT, "packages", "core", "dist");
const PKG_VIDEO = join(ROOT, "crates", "ocelli-wasm", "pkg-video");
/** The mpeg2 worker's own pack, F-242's second module, served beside it. */
const PKG_MPEG2 = join(ROOT, "crates", "ocelli-wasm", "pkg-mpeg2");
const FIXTURES = join(ROOT, "crates", "ocelli-codec", "tests", "fixtures", "video", "identity");

const GOLD = JSON.parse(await readFile(join(FIXTURES, "identity_gold.json"), "utf8"));
const CLIP = "identity.mp4";
const CLIP_BYTES = await readFile(join(FIXTURES, CLIP));
const STREAM_UID = "1.2.840.10008.1.2.4.102";
/** The Part 10 instance refusal's stable code, the wave A named refusal. */
const VIDEO_INSTANCE_CODE = 20;
/** Superseded's stable code, the held candidate's own retirement. */
const VIDEO_ERROR_SUPERSEDED = 16;
/** Released's stable code, the public close's own pending rejection. */
const VIDEO_ERROR_RELEASED = 17;
/** The generic VideoError code, a newly attempted open's closed-state refusal. */
const VIDEO_ERROR_CODE0 = 0;
/** The uncaught error row's fixed synthetic tag, thrown once by the wrapper probe. */
const B2E_ERROR_TAG = "f241e-tagged-uncaught-worker-error";
const FRAMES = GOLD.pattern.frames;

// Replace the bare payloadHash reference with createHash in the helpers.
const payloadHash = (bytes) => createHash("sha256").update(bytes).digest("hex");

/**
 * The wave A Part 10 composition helpers, test-only and local to this
 * suite. They wrap existing independent clips in synthetic Part 10
 * instances at test runtime, following the native fixture builders of
 * `crates/ocelli-dicom/tests/video_stream.rs` byte for byte: PS3.10's
 * preamble, DICM magic and file meta group, PS3.5 7.1.2's explicit VR
 * element headers, and A.4's fragment concatenation with the Basic Offset
 * Table and the one final zero pad an odd stream carries. The pixels are
 * only the committed synthetic clips. No DICOM blob is committed or
 * staged: the bytes live in memory and in an ignored temporary evidence
 * directory. Production JavaScript never parses tags or sniffs DICM, and
 * nothing here runs in the page's product path.
 */

const PART10_SOP_CLASS = "1.2.840.10008.5.1.4.1.1.7";
const H264_HIGH_UID = "1.2.840.10008.1.2.4.102";
const H264_HIGH_FRAGMENTABLE_UID = "1.2.840.10008.1.2.4.102.1";

/** One text VR value padded to an even length, NUL for UI, space otherwise. */
function paddedText(text, pad) {
  const value = Buffer.from(text, "ascii");
  return value.length % 2 === 1 ? Buffer.concat([value, Buffer.from([pad])]) : value;
}

const uiBytes = (text) => paddedText(text, 0);
const csBytes = (text) => paddedText(text, 0x20);
const isBytes = (text) => paddedText(text, 0x20);

/** Short-form explicit VR element header, PS3.5 7.1.2. */
function shortLe(group, element, vr, value) {
  if (value.length % 2 === 1) throw new Error(`odd ${vr} element (${group.toString(16)},${element.toString(16)})`);
  const header = Buffer.alloc(8);
  header.writeUInt16LE(group, 0);
  header.writeUInt16LE(element, 2);
  header.write(vr, 4, "ascii");
  header.writeUInt16LE(value.length, 6);
  return Buffer.concat([header, value]);
}

/** Long-form explicit VR element header: two reserved bytes, 32-bit length. */
function longLe(group, element, vr, value) {
  if (value.length % 2 === 1) throw new Error(`odd ${vr} element (${group.toString(16)},${element.toString(16)})`);
  const header = Buffer.alloc(12);
  header.writeUInt16LE(group, 0);
  header.writeUInt16LE(element, 2);
  header.write(vr, 4, "ascii");
  header.writeUInt32LE(value.length, 8);
  return Buffer.concat([header, value]);
}

/** One encapsulated Fragment Item, an Item Tag with an explicit even length. */
function fragmentItem(value) {
  if (value.length % 2 === 1) throw new Error("odd fragment");
  const header = Buffer.alloc(8);
  header.writeUInt16LE(0xfffe, 0);
  header.writeUInt16LE(0xe000, 2);
  header.writeUInt32LE(value.length, 4);
  return Buffer.concat([header, value]);
}

/** The Basic Offset Table Item. Empty is the table PS3.5 8.2.5 requires. */
const basicOffsetTable = () => fragmentItem(Buffer.alloc(0));

const sequenceDelimiter = () =>
  Buffer.from([0xfe, 0xff, 0xdd, 0xe0, 0, 0, 0, 0]);

/** Encapsulated Pixel Data, OB with an undefined length, PS3.5 7.5 and A.4. */
function encapsulatedPixelData(fragments) {
  return Buffer.concat([
    Buffer.from([0xe0, 0x7f, 0x10, 0x00, 0x4f, 0x42, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff]),
    basicOffsetTable(),
    ...fragments.map((value) => fragmentItem(value)),
    sequenceDelimiter(),
  ]);
}

/** The shared image pixel description of a video object, PS3.5 8.2.7. */
function videoAttributes({ rows, columns, frames, planar = 0, allocated = 8, stored = 8, highBit = 7, representation = 0, identity = null, samplesPerPixel = 3, photometric = "YBR_PARTIAL_420" }) {
  return Buffer.concat([
    shortLe(0x0008, 0x0016, "UI", uiBytes(PART10_SOP_CLASS)),
    ...(identity === null ? [] : [
      shortLe(0x0008, 0x0018, "UI", uiBytes(identity.instanceUid)),
      shortLe(0x0020, 0x000d, "UI", uiBytes(identity.studyUid)),
      shortLe(0x0020, 0x000e, "UI", uiBytes(identity.seriesUid)),
    ]),
    shortLe(0x0028, 0x0002, "US", (() => { const b = Buffer.alloc(2); b.writeUInt16LE(samplesPerPixel); return b; })()),
    shortLe(0x0028, 0x0004, "CS", csBytes(photometric)),
    // Planar Configuration is conditional on more than one sample,
    // C.7.6.3.3, and a single-component object's sections declare no rule
    // for it, so the MONOCHROME2 composition omits the element.
    ...(samplesPerPixel === 1 ? [] : [
      shortLe(0x0028, 0x0006, "US", (() => { const b = Buffer.alloc(2); b.writeUInt16LE(planar); return b; })()),
    ]),
    shortLe(0x0028, 0x0008, "IS", isBytes(frames)),
    shortLe(0x0028, 0x0010, "US", (() => { const b = Buffer.alloc(2); b.writeUInt16LE(rows); return b; })()),
    shortLe(0x0028, 0x0011, "US", (() => { const b = Buffer.alloc(2); b.writeUInt16LE(columns); return b; })()),
    shortLe(0x0028, 0x0100, "US", (() => { const b = Buffer.alloc(2); b.writeUInt16LE(allocated); return b; })()),
    shortLe(0x0028, 0x0101, "US", (() => { const b = Buffer.alloc(2); b.writeUInt16LE(stored); return b; })()),
    shortLe(0x0028, 0x0102, "US", (() => { const b = Buffer.alloc(2); b.writeUInt16LE(highBit); return b; })()),
    shortLe(0x0028, 0x0103, "US", (() => { const b = Buffer.alloc(2); b.writeUInt16LE(representation); return b; })()),
  ]);
}

/** One Part 10 file: preamble, DICM, file meta group, data set. */
function part10WithTs(uid, dataset) {
  const metaBody = Buffer.concat([
    longLe(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortLe(0x0002, 0x0002, "UI", uiBytes(PART10_SOP_CLASS)),
    shortLe(0x0002, 0x0003, "UI", uiBytes("2.25.1")),
    shortLe(0x0002, 0x0010, "UI", uiBytes(uid)),
    shortLe(0x0002, 0x0012, "UI", uiBytes("2.25.2")),
  ]);
  const meta = Buffer.concat([
    shortLe(0x0002, 0x0000, "UL", (() => { const b = Buffer.alloc(4); b.writeUInt32LE(metaBody.length); return b; })()),
    metaBody,
  ]);
  return Buffer.concat([Buffer.alloc(128, 0), Buffer.from("DICM", "ascii"), meta, dataset]);
}

/**
 * One composed video instance around `payload`: the clip split at the
 * named boundaries or in one Fragment, the last Fragment carrying the one
 * A.4 zero pad when the stream is odd, and a (7FE0,0003) UV Total Length
 * of the real byte count so the pad never enters the logical stream. The
 * declarations ride beside the payload, PS3.5 8.2.7.
 */
function composeInstance(payload, { uid, rows, columns, frames, planar = 0, allocated = 8, stored = 8, highBit = 7, representation = 0, boundaries = null, identity = null, samplesPerPixel = 3, photometric = "YBR_PARTIAL_420" }) {
  const parts = [];
  if (boundaries === null) {
    parts.push(Buffer.from(payload));
  } else {
    let start = 0;
    for (const end of boundaries) {
      parts.push(Buffer.from(payload.subarray(start, end)));
      start = end;
    }
    parts.push(Buffer.from(payload.subarray(start)));
  }
  const fragments = parts.map((part, index) => {
    if (part.length % 2 === 1 && index !== parts.length - 1) {
      throw new Error("an interior fragment cannot carry the final pad");
    }
    if (part.length % 2 === 1) {
      return Buffer.concat([part, Buffer.from([0])]);
    }
    return part;
  });
  const totalLength = longLe(0x7fe0, 0x0003, "UV", (() => { const b = Buffer.alloc(8); b.writeBigUInt64LE(BigInt(payload.length)); return b; })());
  const dataset = Buffer.concat([
    videoAttributes({ rows, columns, frames, planar, allocated, stored, highBit, representation, identity, samplesPerPixel, photometric }),
    totalLength,
    encapsulatedPixelData(fragments),
  ]);
  return { file: part10WithTs(uid, dataset), fragments, streamLength: payload.length };
}

/**
 * The composed instance's data set elements and its encapsulated Fragment
 * Items, for the structural self-check below. This scanner is fixture
 * evidence in this test file only: it reads back exactly what the helpers
 * above wrote, and no production path ever runs it.
 */
function readBackComposed(file) {
  const metaLength = file.readUInt32LE(132 + 8);
  let offset = 132 + 12 + metaLength;
  const elements = new Map();
  let items = null;
  while (offset + 8 <= file.length) {
    const group = file.readUInt16LE(offset);
    const element = file.readUInt16LE(offset + 2);
    if (group === 0xfffe) {
      // Inside encapsulated Pixel Data: collect Item Values to E0DD. The
      // first Item is the Basic Offset Table, the stream is the rest.
      if (element === 0xe0dd) break;
      if (items === null) items = [];
      const length = file.readUInt32LE(offset + 4);
      items.push(file.subarray(offset + 8, offset + 8 + length));
      offset += 8 + length;
      continue;
    }
    const vr = file.toString("ascii", offset + 4, offset + 6);
    // UV and the other wide VRs take the 12-byte long form, PS3.5 7.1.2.
    const longForm = ["OB", "OW", "OF", "SQ", "UT", "UN", "UV"].includes(vr);
    const valueLength = longForm ? file.readUInt32LE(offset + 8) : file.readUInt16LE(offset + 6);
    const header = longForm ? 12 : 8;
    const key = `${group.toString(16).padStart(4, "0")},${element.toString(16).padStart(4, "0")}`;
    elements.set(key, file.subarray(offset + header, offset + header + valueLength));
    offset += header + (valueLength === 0xffffffff ? 0 : valueLength);
  }
  return { elements, items };
}

const CROP_CLIP_BYTES = await readFile(join(ROOT, "crates", "ocelli-codec", "tests", "fixtures", "video", "h264_crop.mp4"));
/** The mpeg2 module's own browser clip, the identity fixture's MPEG-2
 * member: twelve frames of the embedded sixteen-bit marker, coded with
 * B-frames so the presentation order differs from the decode order. */
const MPEG2_CLIP_BYTES = await readFile(join(ROOT, "crates", "ocelli-codec", "tests", "fixtures", "video", "identity", "identity_mpeg2.mp4"));
/** The mpeg2 clip's own frame count, from its gold's frame digests. */
const MPEG2_FRAMES = GOLD.clips["identity_mpeg2.mp4"].frames.length;
/** MPEG-2 Main Profile Main Level, the clip's own transfer syntax. */
const MPEG2_STREAM_UID = "1.2.840.10008.1.2.4.100";
/**
 * The four wave A instances, composed once at startup. The single and
 * three-fragment identity forms follow the approved native composition,
 * including the distinctive final fragment (the 901-byte remainder) and
 * the exact 3701-byte payload length. The diagnostic instance declares
 * Rows 63 against the visible 64, 59 frames against 60 samples, Planar 1
 * and 16/8/7, all readable discrepancies the stream stays authoritative
 * over. The crop instance wraps the four-picture 56 by 56 clip whose SPS
 * codes 64 by 64, so the declared extent matches the visible one.
 */
const SINGLE_INSTANCE = composeInstance(CLIP_BYTES, { uid: H264_HIGH_UID, rows: 64, columns: 64, frames: "60" });
const TRIPLE_INSTANCE = composeInstance(CLIP_BYTES, { uid: H264_HIGH_FRAGMENTABLE_UID, rows: 64, columns: 64, frames: "60", boundaries: [1400, 2800] });
const DIAG_INSTANCE = composeInstance(CLIP_BYTES, { uid: H264_HIGH_UID, rows: 63, columns: 64, frames: "59", planar: 1, allocated: 16 });
const CROP_INSTANCE = composeInstance(CROP_CLIP_BYTES, { uid: H264_HIGH_UID, rows: 56, columns: 56, frames: "4" });
// Synthetic UID-context fixture, not a full-IOD conformance claim. Meta and
// dataset SOPInstanceUID agree. Production JS never interprets these tags.
const DW_IDENTITY = { studyUid: "2.25.241201", seriesUid: "2.25.241202", instanceUid: "2.25.1" };
const DW_INSTANCE = composeInstance(CLIP_BYTES, { uid: H264_HIGH_UID, rows: 64, columns: 64, frames: "60", identity: DW_IDENTITY });
/** Slice D: the same MPEG-2 marker clip as a MONOCHROME2 instance, one
 * sample per pixel under the MPEG-2 syntax, whose Y plane the module draws
 * through the monochrome chain. */
const MPEG2_MONO_INSTANCE = composeInstance(MPEG2_CLIP_BYTES, { uid: MPEG2_STREAM_UID, rows: 64, columns: 64, frames: "12", samplesPerPixel: 1, photometric: "MONOCHROME2" });
const DW_BOUNDARY = "ocelli-dw241";
function dwMultipart(count, mismatch = false) {
  const parts = [];
  for (let at = 0; at < count; at += 1) {
    parts.push(Buffer.from(`--${DW_BOUNDARY}\r\nContent-Type: application/dicom${mismatch ? "; transfer-syntax=1.2.840.10008.1.2.4.108" : ""}\r\nContent-Location: /synthetic/instance\r\nContent-Length: ${DW_INSTANCE.file.length}\r\n\r\n`), DW_INSTANCE.file, Buffer.from("\r\n"));
  }
  return Buffer.concat([...parts, Buffer.from(`--${DW_BOUNDARY}--\r\n`)]);
}
const INSTANCE_VARIANTS = { single: SINGLE_INSTANCE, triple: TRIPLE_INSTANCE, diag: DIAG_INSTANCE, crop: CROP_INSTANCE, dicomweb: DW_INSTANCE, monochrome2: MPEG2_MONO_INSTANCE };

/**
 * The structural self-check of the composed fixtures, read back through
 * the scanner above, and the evidence dump root's independent review
 * reads. Every assertion is on what the helpers wrote, never on what the
 * implementation does. The bytes go only to ignored temporary storage,
 * never to git.
 */
function checkComposedFixtures() {
  const evidence = { sourceHash: payloadHash(CLIP_BYTES), instances: {} };
  const dw = readBackComposed(DW_INSTANCE.file);
  for (const [tag, value] of [["0008,0018", DW_IDENTITY.instanceUid], ["0020,000d", DW_IDENTITY.studyUid], ["0020,000e", DW_IDENTITY.seriesUid]]) {
    assert.equal(dw.elements.get(tag).toString("ascii").replace(/\0$/, ""), value, "synthetic DICOMweb UID context");
  }
  const expectations = [
    ["single", SINGLE_INSTANCE, CLIP_BYTES, 2, H264_HIGH_UID, { rows: 64, columns: 64, frames: 60, planar: 0, allocated: 8 }],
    ["triple", TRIPLE_INSTANCE, CLIP_BYTES, 4, H264_HIGH_FRAGMENTABLE_UID, { rows: 64, columns: 64, frames: 60, planar: 0, allocated: 8 }],
    ["diag", DIAG_INSTANCE, CLIP_BYTES, 2, H264_HIGH_UID, { rows: 63, columns: 64, frames: 59, planar: 1, allocated: 16 }],
    ["crop", CROP_INSTANCE, CROP_CLIP_BYTES, 2, H264_HIGH_UID, { rows: 56, columns: 56, frames: 4, planar: 0, allocated: 8 }],
    ["dicomweb", DW_INSTANCE, CLIP_BYTES, 2, H264_HIGH_UID, { rows: 64, columns: 64, frames: 60, planar: 0, allocated: 8 }],
  ];
  for (const [name, composed, payload, itemCount, uid, declared] of expectations) {
    const read = readBackComposed(composed.file);
    const items = read.items ?? [];
    // Items are the Basic Offset Table first, then the payload Fragments.
    assert.strictEqual(items.length, itemCount, `${name}: item count is BOT plus fragments`);
    const bot = items[0];
    assert.equal(bot.length, 0, `${name}: the Basic Offset Table is empty`);
    const fragments = items.slice(1);
    for (const [index, value] of fragments.entries()) {
      assert.ok(value.length > 0, `${name}: fragment ${index} is nonempty`);
      assert.equal(value.length % 2, 0, `${name}: fragment ${index} is even`);
    }
    // The stream is the exact concatenation of the Fragments, and the final
    // Fragment carries the one A.4 pad when the payload length is odd,
    // exactly one zero byte.
    const stream = Buffer.concat(fragments);
    assert.equal(stream.length, payload.length + (payload.length % 2 === 1 ? 1 : 0), `${name}: stream length is the payload plus its one pad when odd`);
    assert.equal(stream.subarray(0, payload.length).equals(payload), true, `${name}: stream bytes are the payload`);
    if (payload.length % 2 === 1) {
      assert.equal(stream[payload.length], 0, `${name}: the final pad is one zero byte`);
    }
    // The declared Total Length is the exact payload length, so the pad is
    // trimmed and never enters the logical stream, PS3.5 A.4.
    const totalLength = read.elements.get("7fe0,0003");
    assert.ok(totalLength, `${name}: Total Length present`);
    assert.equal(totalLength.readBigUInt64LE(0), BigInt(payload.length), `${name}: Total Length is the payload length`);
    // The declared attributes are exactly the ones requested.
    const us = (key) => read.elements.get(key).readUInt16LE(0);
    const is = (key) => Number.parseInt(read.elements.get(key).toString("ascii").trim(), 10);
    assert.equal(us("0028,0010"), declared.rows, `${name}: Rows`);
    assert.equal(us("0028,0011"), declared.columns, `${name}: Columns`);
    assert.equal(is("0028,0008"), declared.frames, `${name}: NumberOfFrames`);
    assert.equal(us("0028,0006"), declared.planar, `${name}: PlanarConfiguration`);
    assert.equal(us("0028,0100"), declared.allocated, `${name}: BitsAllocated`);
    assert.equal(us("0028,0101"), 8, `${name}: BitsStored`);
    assert.equal(us("0028,0102"), 7, `${name}: HighBit`);
    assert.equal(us("0028,0103"), 0, `${name}: PixelRepresentation`);
    assert.equal(us("0028,0002"), 3, `${name}: SamplesPerPixel`);
    assert.equal(read.elements.get("0028,0004").toString("ascii").trim(), "YBR_PARTIAL_420", `${name}: PhotometricInterpretation`);
    // The transfer syntax UID is the file meta's own, PS3.10. Meta
    // elements may be long form, the (0002,0001) OB is, PS3.5 7.1.2.
    const metaLength = composed.file.readUInt32LE(132 + 8);
    const metaGroup = composed.file.subarray(132 + 12, 132 + 12 + metaLength);
    let metaOffset = 0;
    let transferUid = "";
    while (metaOffset + 8 <= metaGroup.length) {
      const element = metaGroup.readUInt16LE(metaOffset + 2);
      const vr = metaGroup.toString("ascii", metaOffset + 4, metaOffset + 6);
      const longForm = ["OB", "OW", "OF", "SQ", "UT", "UN"].includes(vr);
      const valueLength = longForm ? metaGroup.readUInt32LE(metaOffset + 8) : metaGroup.readUInt16LE(metaOffset + 6);
      const header = longForm ? 12 : 8;
      if (element === 0x0010) {
        transferUid = metaGroup.toString("ascii", metaOffset + header, metaOffset + header + valueLength).replace(/\0$/, "");
      }
      metaOffset += header + valueLength;
    }
    assert.equal(transferUid, uid, `${name}: TransferSyntaxUID`);
    evidence.instances[name] = {
      fileBytes: composed.file.length,
      sha256: payloadHash(composed.file),
      transferSyntaxUid: uid,
      fragments: fragments.map((value) => value.length),
      streamLength: payload.length,
      streamSha256: payloadHash(payload),
      declared,
    };
  }
  // The triple's serialized Fragment Item Values are 1400, 1400 and the
  // 901-byte odd remainder with its one final zero pad, 902.
  assert.deepEqual(evidence.instances.triple.fragments, [1400, 1400, 902], "the triple's final fragment is distinctive");
  return evidence;
}

for (const needed of [
  join(CORE_DIST, "video.js"),
  join(CORE_DIST, "video.worker.js"),
  join(PKG_VIDEO, "ocelli_wasm.js"),
  join(PKG_VIDEO, "ocelli_wasm_bg.wasm"),
]) {
  try {
    await access(needed);
  } catch {
    console.log(`missing: ${needed}`);
    console.log("build the module (bin/ocelli.sh wasm-video) and the library (npm run build -w @ocelli/core) first");
    process.exit(1);
  }
}

/** Stable Chrome, software GPU so the run is reproducible on any host. */
const CHROME_ARGS = [
  "--use-gl=angle",
  "--use-angle=swiftshader",
  "--enable-unsafe-swiftshader",
  "--disable-lcd-text",
  "--hide-scrollbars",
  // The functional cine check is timed by the page's own callbacks, so a
  // hidden page's timer throttling must not stall the schedule.
  "--disable-background-timer-throttling",
  "--disable-renderer-backgrounding",
];

const PAGE = `<!DOCTYPE html><meta charset="utf-8"><title>ocelli video</title>
<canvas id="screen" width="${GOLD.pattern.size}" height="${GOLD.pattern.size}"></canvas>`;

/**
 * The documented worker policy, served on every response the doc's
 * every-response rule names, the worker scripts included. It carries no
 * added permission: 'wasm-unsafe-eval' is the documented compile
 * allowance and does not admit dynamic JavaScript construction, which is
 * exactly the boundary the D1 repair's static caught invocation runs
 * under. No separate security probe exists or runs; this is the video
 * suite's ordinary functional setup.
 */
const DOCUMENTED_POLICY =
  "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; connect-src 'self'";

/**
 * The AC12 probe worker: the built module driven directly, with
 * `VideoFrame.prototype.copyTo` wrapped before any decode, so the copy's own
 * bytes are hashed where they are written. This is a test instrument, not a
 * production path; the production worker is what the page's `loadVideo`
 * runs. The terminal message is `probePlanes` or `probeFailed`, never the
 * open banner.
 */
const PROBE_WORKER = `
const GOLD = await (await fetch("/gold")).json();
const CLIP = "${CLIP}";
const UID = "${STREAM_UID}";

{
  const original = VideoFrame.prototype.copyTo;
  VideoFrame.prototype.copyTo = function (destination, options) {
    return original.call(this, destination, options).then((layout) => {
      self.copyRecord = { ok: true, layout, bytes: new Uint8Array(destination), format: this.format };
      return layout;
    });
  };
}

const namespace = await import("/wasm/ocelli_wasm.js");
const instance = await namespace.default();
const glue = {
  memory: instance.memory,
  install_panic_hook: namespace.install_panic_hook,
  alloc: namespace.alloc,
  bulk_ticket: namespace.bulk_ticket,
  release_bulk: namespace.release_bulk,
  apply_commands: namespace.apply_commands,
  copy_state: namespace.copy_state,
  video_open: namespace.video_open,
  video_show: namespace.video_show,
  video_error: namespace.video_error,
  video_error_code: namespace.video_error_code,
};
glue.install_panic_hook();

async function digest(bytes) {
  const hash = await crypto.subtle.digest("SHA-256", bytes);
  return [...new Uint8Array(hash)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

// The tight rows of one plane, out of the copy's own stride, so a padded
// stride is read as content and not as a mismatch.
function tightPlane(bytes, offset, stride, rows, columns) {
  if (stride === columns) {
    return bytes.subarray(offset, offset + stride * rows);
  }
  const tight = new Uint8Array(columns * rows);
  for (let row = 0; row < rows; row += 1) {
    tight.set(bytes.subarray(offset + row * stride, offset + row * stride + columns), row * columns);
  }
  return tight;
}

// NV12's chroma is one interleaved plane: Cb at even offsets, Cr at odd.
// Deinterleaving it into the tight Cb and Cr planes the gold digests is the
// format's own rule, not a tolerance.
function deinterleaveUv(bytes, offset, stride, rows, columns) {
  const cb = new Uint8Array(columns * rows);
  const cr = new Uint8Array(columns * rows);
  for (let row = 0; row < rows; row += 1) {
    for (let column = 0; column < columns; column += 1) {
      const at = offset + row * stride + column * 2;
      cb[row * columns + column] = bytes[at];
      cr[row * columns + column] = bytes[at + 1];
    }
  }
  return { cb, cr };
}

// The tight Y, Cb and Cr of one copy, whatever plane format Chrome's own
// decoder reported, compared against the gold's I420 digests with no
// tolerance in either direction.
function tightPlanes(record, size) {
  const half = size / 2;
  const [first, second] = record.layout;
  const y = tightPlane(record.bytes, first.offset, first.stride, size, size);
  if (record.format === "NV12") {
    const uv = deinterleaveUv(record.bytes, second.offset, second.stride, half, half);
    return { y, cb: uv.cb, cr: uv.cr };
  }
  const [, third] = record.layout;
  const cb = tightPlane(record.bytes, second.offset, second.stride, half, half);
  const cr = tightPlane(record.bytes, third.offset, third.stride, half, half);
  return { y, cb, cr };
}

const clip = new Uint8Array(await (await fetch("/clip")).arrayBuffer());
const ptr = glue.alloc(clip.byteLength);
if (ptr === 0) throw new Error("probe alloc refused");
const ticket = glue.bulk_ticket();
if (ticket === 0) throw new Error("probe ticket refused");
new Uint8Array(glue.memory.buffer, ptr, clip.byteLength).set(clip);

const VIDEO_SESSION_VIEWPORT = 1;
async function select(module, index) {
  const view = new DataView(module.copy_state().buffer);
  // STATE_SLICE_INDEX_OFFSET is 72, HLD 17.4's own order.
  const current = view.getUint32(72, true);
  if (current === index) return;
  // One Scroll command: kind 11, the session's viewport id, a u32 payload
  // length of 4 and the i32 step. That is the packed channel's own envelope,
  // and the probe writes it by hand so the instrument needs no library
  // import in the worker.
  const step = index - current;
  const packed = new Uint8Array(12);
  const envelope = new DataView(packed.buffer);
  envelope.setUint16(0, 11, true); // kind: Scroll
  envelope.setUint16(2, VIDEO_SESSION_VIEWPORT, true);
  envelope.setUint32(4, 4, true); // payload bytes
  envelope.setInt32(8, step, true);
  const ptr = module.alloc(packed.byteLength);
  if (ptr === 0) throw new Error("probe command alloc refused");
  const ticket = module.bulk_ticket();
  new Uint8Array(module.memory.buffer, ptr, packed.byteLength).set(packed);
  const applied = module.apply_commands(ticket, packed.byteLength);
  if (applied !== 1) throw new Error("probe select refused");
}

const opened = await glue.video_open(ticket, clip.byteLength, UID, 8);
if (opened !== 1) {
  self.postMessage({ op: "probeFailed", stage: "open", code: glue.video_error_code(), error: glue.video_error() });
} else {
  for (let index = 0; index < GOLD.clips[CLIP].frames.length; index += 1) {
    await select(glue, index);
    self.copyRecord = null;
    const ok = await glue.video_show(index);
    if (ok !== 1) {
      self.postMessage({ op: "probeFailed", index, code: glue.video_error_code(), error: glue.video_error() });
      break;
    }
    const record = self.copyRecord;
    if (record === null || !record.ok) {
      self.postMessage({ op: "probeFailed", index, error: record?.failed ?? "no copy recorded" });
      break;
    }
    const expected = GOLD.clips[CLIP].frames[index];
    const tight = tightPlanes(record, GOLD.pattern.size);
    const actual = {
      y: await digest(tight.y),
      cb: await digest(tight.cb),
      cr: await digest(tight.cr),
    };
    const match = actual.y === expected.y && actual.cb === expected.cb && actual.cr === expected.cr;
    if (!match) {
      self.postMessage({ op: "probePlanes", ok: false, index, actual, expected });
      break;
    }
    if (index === GOLD.clips[CLIP].frames.length - 1) {
      self.postMessage({ op: "probePlanes", ok: true, rows: GOLD.clips[CLIP].frames.length });
    }
  }
}
`;

/**
 * The AC26 planted-failure worker: the same module with the first `copyTo`
 * failing in the mode the page names, a rejection or a synchronous throw,
 * to prove the frame is closed in either continuation and the next show
 * succeeds on the freed slot. The synchronous throw is D10: it escapes the
 * generated import, so the glue must catch the invocation itself.
 */
const plantedWorkerSource = (mode) => `
const UID = "${STREAM_UID}";

{
  const original = VideoFrame.prototype.copyTo;
  let planted = false;
  VideoFrame.prototype.copyTo = function (destination, options) {
    const frame = this;
    if (planted) {
      return original.call(frame, destination, options);
    }
    planted = true;
    if ("${mode}" === "throw") {
      // The reference is retained before the throw; the invocation itself
      // never returns, so the glue's caught boundary is the only path
      // that can close the frame and settle the show by name.
      self.plantedFrame = frame;
      throw new DOMException("planted synchronous copy failure", "AbortError");
    }
    // The rejection reaches Rust first, so the glue's own finally close has
    // not run when this handler observes. The reference is retained and the
    // closed state is read at the consumer continuation boundary, after the
    // show has settled, never inside a test-supplied callback that would
    // race the production close.
    return Promise.reject(new DOMException("planted copy failure", "AbortError")).then(
      (value) => value,
      (error) => {
        self.plantedFrame = frame;
        throw error;
      },
    );
  };
}

const namespace = await import("/wasm/ocelli_wasm.js");
const instance = await namespace.default();
const glue = {
  memory: instance.memory,
  install_panic_hook: namespace.install_panic_hook,
  alloc: namespace.alloc,
  bulk_ticket: namespace.bulk_ticket,
  release_bulk: namespace.release_bulk,
  apply_commands: namespace.apply_commands,
  copy_state: namespace.copy_state,
  video_open: namespace.video_open,
  video_show: namespace.video_show,
  video_error: namespace.video_error,
  video_error_code: namespace.video_error_code,
};
glue.install_panic_hook();

const clip = new Uint8Array(await (await fetch("/clip")).arrayBuffer());
const ptr = glue.alloc(clip.byteLength);
const ticket = glue.bulk_ticket();
new Uint8Array(glue.memory.buffer, ptr, clip.byteLength).set(clip);

const VIDEO_SESSION_VIEWPORT = 1;
async function select(module, index) {
  const view = new DataView(module.copy_state().buffer);
  // STATE_SLICE_INDEX_OFFSET is 72, HLD 17.4's own order.
  const current = view.getUint32(72, true);
  if (current === index) return;
  // One Scroll command: kind 11, the session's viewport id, a u32 payload
  // length of 4 and the i32 step. That is the packed channel's own envelope,
  // and the probe writes it by hand so the instrument needs no library
  // import in the worker.
  const step = index - current;
  const packed = new Uint8Array(12);
  const envelope = new DataView(packed.buffer);
  envelope.setUint16(0, 11, true); // kind: Scroll
  envelope.setUint16(2, VIDEO_SESSION_VIEWPORT, true);
  envelope.setUint32(4, 4, true); // payload bytes
  envelope.setInt32(8, step, true);
  const ptr = module.alloc(packed.byteLength);
  if (ptr === 0) throw new Error("probe command alloc refused");
  const ticket = module.bulk_ticket();
  new Uint8Array(module.memory.buffer, ptr, packed.byteLength).set(packed);
  const applied = module.apply_commands(ticket, packed.byteLength);
  if (applied !== 1) throw new Error("probe select refused");
}

const opened = await glue.video_open(ticket, clip.byteLength, UID, 8);
if (opened !== 1) {
  self.postMessage({ op: "planted", ok: false, stage: "open", code: glue.video_error_code() });
} else {
  await select(glue, 0);
  // The first show's copy is planted to reject; the show refuses, and the
  // second show of the same frame succeeds on the freed slot, D1.
  const firstOk = await glue.video_show(0);
  // The show has settled, so the glue's own close has run: the retained
  // frame is read now, and again before the next request.
  const frame = self.plantedFrame;
  const closedAfterSettle = frame !== null && frame.format === null && frame.codedWidth === 0;
  const secondOk = await glue.video_show(0);
  const closedBeforeNextRequest = frame !== null && frame.format === null && frame.codedWidth === 0;
  self.postMessage({
    op: "planted",
    ok: firstOk === 0 && secondOk === 1 && closedAfterSettle && closedBeforeNextRequest,
    first: firstOk,
    second: secondOk,
    closed: { afterSettle: closedAfterSettle, beforeNextRequest: closedBeforeNextRequest },
    firstError: glue.video_error(),
  });
}
`;

/**
 * The D1 provider control: the real module with a copyTo whose promise the
 * probe withholds, so one show's copy is held in flight while the return
 * to the displayed target retires it. The late copy may neither commit nor
 * win: the retirement settles the held show by name and the duplicate
 * answers from the held frame.
 */
const D1_WORKER = `
const UID = "${STREAM_UID}";

{
  const original = VideoFrame.prototype.copyTo;
  let armed = false;
  let release = null;
  VideoFrame.prototype.copyTo = function (destination, options) {
    const promise = original.call(this, destination, options);
    if (!armed) {
      return promise;
    }
    armed = false;
    return promise.then((layout) => new Promise((resolve) => {
      release = () => resolve(layout);
    }));
  };
  self.armStall = () => { armed = true; };
  self.releaseStall = () => { if (release !== null) { const done = release; release = null; done(); } };
}

const namespace = await import("/wasm/ocelli_wasm.js");
const instance = await namespace.default();
const glue = {
  memory: instance.memory,
  install_panic_hook: namespace.install_panic_hook,
  alloc: namespace.alloc,
  bulk_ticket: namespace.bulk_ticket,
  release_bulk: namespace.release_bulk,
  apply_commands: namespace.apply_commands,
  copy_state: namespace.copy_state,
  video_open: namespace.video_open,
  video_show: namespace.video_show,
  video_error: namespace.video_error,
  video_error_code: namespace.video_error_code,
};
glue.install_panic_hook();

const VIDEO_SESSION_VIEWPORT = 1;
async function select(module, index) {
  const view = new DataView(module.copy_state().buffer);
  const current = view.getUint32(72, true);
  if (current === index) return;
  const step = index - current;
  const packed = new Uint8Array(12);
  const envelope = new DataView(packed.buffer);
  envelope.setUint16(0, 11, true);
  envelope.setUint16(2, VIDEO_SESSION_VIEWPORT, true);
  envelope.setUint32(4, 4, true);
  envelope.setInt32(8, step, true);
  const ptr = module.alloc(packed.byteLength);
  const ticket = module.bulk_ticket();
  new Uint8Array(module.memory.buffer, ptr, packed.byteLength).set(packed);
  const applied = module.apply_commands(ticket, packed.byteLength);
  if (applied !== 1) throw new Error("probe select refused");
}

try {
  const clip = new Uint8Array(await (await fetch("/clip")).arrayBuffer());
  const ptr = glue.alloc(clip.byteLength);
  if (ptr === 0) throw new Error("alloc refused");
  const ticket = glue.bulk_ticket();
  new Uint8Array(glue.memory.buffer, ptr, clip.byteLength).set(clip);
  if ((await glue.video_open(ticket, clip.byteLength, UID, 8)) !== 1) {
    throw new Error(glue.video_error() ?? "open refused");
  }
  await select(glue, 0);
  const shown0 = await glue.video_show(0);
  // Frame 3's show is issued and its copy stalls inside the probe's own
  // wrapper, the held copy D1 retires.
  self.armStall();
  const pending3 = glue.video_show(3);
  await new Promise((resolve) => setTimeout(resolve, 300));
  // The return to the displayed target retires the outstanding show and
  // answers the held frame.
  const back = await glue.video_show(0);
  // The late copy completes and must find its wait refused.
  self.releaseStall();
  const refused3 = await pending3;
  const superseded = glue.video_error();
  const supersededCode = glue.video_error_code();
  // A re-show of the dropped target finds nothing to re-emit: the late
  // copy was consumed but never committed, so the held frame never moved
  // to 3. On the unretired bridge the late copy commits, shown becomes 3,
  // and this re-show answers from the held frame with 1.
  const again3 = await glue.video_show(3);
  self.postMessage({
    op: "d1",
    ok: shown0 === 1 && back === 1 && refused3 === 0 && again3 === 0 && supersededCode === 16,
    shown0,
    back,
    refused3,
    superseded,
    supersededCode,
    again3,
  });
} catch (error) {
  self.postMessage({ op: "d1", ok: false, error: String(error) });
}
`;

/**
 * The D7 failed-blit control: the real module binds a transferred canvas,
 * commits and publishes one converted frame, then a changed resize clears
 * the bitmap and the republish blit is made to fail once. The next
 * publish is the retry, and the canvas carries the frame again. The
 * receiver is installed before any await and the boot ping leaves before
 * the module loads, so a bind can never arrive without a handler, D4.
 */
const D7_WORKER = `
const UID = "${STREAM_UID}";

// The boot ping leaves before anything else, so the page can always tell
// that this script evaluated.
self.postMessage({ op: "d7boot" });
const D7_BINDS = [];
let D7_WAKE = null;
const D7_BOUND = new Promise((resolve) => { D7_WAKE = resolve; });
self.onmessage = (event) => {
  if (event.data?.type === "bind") {
    D7_BINDS.push(event.data);
    D7_WAKE();
  }
};

const namespace = await import("/wasm/ocelli_wasm.js");
const instance = await namespace.default();
const glue = {
  memory: instance.memory,
  install_panic_hook: namespace.install_panic_hook,
  bindCpuCanvas: namespace.bindCpuCanvas,
  resizeCpuCanvas: namespace.resizeCpuCanvas,
  publishCpuConvertedRgb: namespace.publishCpuConvertedRgb,
  alloc: namespace.alloc,
  bulk_ticket: namespace.bulk_ticket,
  release_bulk: namespace.release_bulk,
  apply_commands: namespace.apply_commands,
  copy_state: namespace.copy_state,
  video_open: namespace.video_open,
  video_show: namespace.video_show,
  video_error: namespace.video_error,
  video_error_code: namespace.video_error_code,
};
glue.install_panic_hook();

const VIDEO_SESSION_VIEWPORT = 1;
async function select(module, index) {
  const view = new DataView(module.copy_state().buffer);
  const current = view.getUint32(72, true);
  if (current === index) return;
  const step = index - current;
  const packed = new Uint8Array(12);
  const envelope = new DataView(packed.buffer);
  envelope.setUint16(0, 11, true);
  envelope.setUint16(2, VIDEO_SESSION_VIEWPORT, true);
  envelope.setUint32(4, 4, true);
  envelope.setInt32(8, step, true);
  const ptr = module.alloc(packed.byteLength);
  const ticket = module.bulk_ticket();
  new Uint8Array(module.memory.buffer, ptr, packed.byteLength).set(packed);
  const applied = module.apply_commands(ticket, packed.byteLength);
  if (applied !== 1) throw new Error("probe select refused");
}

let canvas = null;
const stage = (name) => self.postMessage({ op: "d7stage", stage: name });
void (async () => {
  try {
    // The bind was queued by the receiver installed before any await, so
    // delivery is deterministic whatever the module load's timing.
    await D7_BOUND;
    const bind = D7_BINDS.shift();
    if (bind === undefined) throw new Error("no bind arrived");
    canvas = bind.canvas;
    glue.bindCpuCanvas(canvas, ${GOLD.pattern.size}, ${GOLD.pattern.size}, 1);
    stage("bound");
    const clip = new Uint8Array(await (await fetch("/clip")).arrayBuffer());
    const ptr = glue.alloc(clip.byteLength);
    if (ptr === 0) throw new Error("alloc refused");
    const ticket = glue.bulk_ticket();
    new Uint8Array(glue.memory.buffer, ptr, clip.byteLength).set(clip);
    if ((await glue.video_open(ticket, clip.byteLength, UID, 8)) !== 1) {
      throw new Error(glue.video_error() ?? "open refused");
    }
    stage("opened");
    await select(glue, 0);
    if ((await glue.video_show(0)) !== 1) throw new Error(glue.video_error() ?? "show refused");
    glue.publishCpuConvertedRgb();
    const before = readCenter();
    stage("published");
    // One planted blit failure, then the retry. The patch counts its own
    // calls and records that the planted branch ran, so the named
    // refusal below is scored only against a positively observed branch.
    let plantedRan = false;
    let patchedCalls = 0;
    const prototype = OffscreenCanvasRenderingContext2D.prototype;
    const original = prototype.putImageData;
    prototype.putImageData = function (...args) {
      patchedCalls += 1;
      if (patchedCalls === 1) {
        plantedRan = true;
        throw new Error("injected blit failure");
      }
      return original.apply(this, args);
    };
    const changed = glue.resizeCpuCanvas(${Math.round(GOLD.pattern.size / 2)}, ${Math.round(GOLD.pattern.size / 2)}, 1);
    stage("resized");
    let republishError = "";
    try {
      glue.publishCpuConvertedRgb();
    } catch (cause) {
      // The product maps a non-string thrown value to its own sentence,
      // so the observed error is the named conversion's, D4.
      republishError = cause instanceof Error ? cause.message : String(cause);
    }
    const afterFailedBlit = readCenter();
    stage("failed-blit-observed");
    // The retry: the next publish redraws and blits the committed frame.
    glue.publishCpuConvertedRgb();
    const afterRetry = readCenter();
    prototype.putImageData = original;
    self.postMessage({
      op: "d7",
      ok: true,
      plantedRan,
      patchedCalls,
      changed,
      republishError,
      before,
      afterFailedBlit,
      afterRetry,
    });
  } catch (error) {
    self.postMessage({ op: "d7", ok: false, error: String(error) });
  }
})();

function readCenter() {
  const context = canvas.getContext("2d");
  const half = canvas.width >> 1;
  const image = context.getImageData(half, half, 1, 1).data;
  return [image[0], image[1], image[2], image[3]];
}
`;

/**
 * The D2 public-recovery control: this worker imports the built
 * production worker's own script, so the production handler owns every
 * shell message exactly as the built worker would run it. The receiver
 * below is installed before any await and queues until the import
 * settles, so the shell's start cannot arrive without a handler. An arm
 * message plants one putImageData failure in this realm, which is the
 * realm the production handler's own blit runs in, so the failed
 * publication, the shell's claim invalidation and the identical public
 * frame request's recovery are all observed through the real VideoSource
 * and the real production handler, never through raw export calls.
 */
const d2WorkerSource = (blankFirstPublication, supportHold = false, copyHold = false,
  decoderCounts = false, errorProbe = false, replyTap = false, lwTap = false,
  lwReplyHold = false, lwFailureHold = false, lwShownEvents = false, queryTap = false) => `
${lwTap ? `
// The LW named-batch decoders, the SAME built decoders the production
// #emitEvents uses: drainRing reads one copied ring buffer and
// decodeNamedEvent names each drained record. They run here over the
// settled reply's own copied ring bytes, never a view over wasm memory,
// never a pixel, and no native getter or second module is involved.
import { drainRing } from "/lib/ring.js";
import { decodeNamedEvent } from "/lib/events.js";
${lwReplyHold ? `
// The LW presentation-reply hold state, wrapper realm only: one opt-in
// arm flag, one nonce counter and one queue, never shared with any other
// tap's namespace.
var lwHoldArmed = false, lwHoldNonce = 0, lwHoldQueue = [];
` : ""}
${lwFailureHold ? `
// The LW9 failed-publication reply hold state, wrapper realm only: its own
// arm flag, nonce counter and queue, never shared with the LW8 success
// hold's namespace, which keeps selecting the successful paint.
var lw9HoldArmed = false, lw9HoldNonce = 0, lw9HoldQueue = [];
` : ""}
` : ""}
const D2_QUEUE = [];
let D2_HANDLER = null;
let observedCanvas = null;
let canvasState = null;
const nativePost = self.postMessage.bind(self);
${queryTap ? `
var rqArmed = false, rqNonce = 0, rqHeld = [], rqRequests = new Map();
` : ""}
self.postMessage = (message, transfer) => {
  ${queryTap ? `
  if (message?.type === "querySettled") {
    const request = rqRequests.get(message.id);
    rqRequests.delete(message.id);
    if (rqArmed) {
      rqArmed = false;
      rqNonce += 1;
      rqHeld.push({ message, transfer, nonce: rqNonce });
      nativePost({ op: "rqheld", nonce: rqNonce, requestId: message.id,
        code: message.code, bytes: message.readback?.byteLength ?? null,
        request: request ?? null, nativeQueries: self.__rqNativeQueries ?? null });
      return;
    }
  }
  ` : ""}
  if (typeof message?.canvasRevision === "number"
    && (canvasState === null
      || (typeof message.canvasRevision === "number" && message.canvasRevision > canvasState.canvasRevision))) canvasState = message;
  ${supportHold ? `
  // The B1a opened and shown observation: every original production reply
  // is forwarded unchanged exactly once below, and recorded here beside it.
  if (message?.type === "opened") {
    openedLog.push({
      id: typeof message.id === "number" ? message.id : null,
      ok: message.ok === true,
      epoch: typeof message.epoch === "number" ? message.epoch : null,
      code: typeof message.code === "number" ? message.code : null,
      intent: typeof message.intent === "number" ? message.intent : null,
    });
  }
  if (message?.type === "shown") {
    // The original production reply is forwarded unchanged exactly once
    // below; these are the copied facts appended beside it, keyed by the
    // reply's own request id. The production shown reply carries no epoch
    // field, so none is recorded or invented, and the drained ring bytes
    // are recorded as their length or null, never decoded and never
    // mutated.
    const facts = {
      id: typeof message.id === "number" ? message.id : null,
      index: typeof message.index === "number" ? message.index : null,
      ok: message.ok === true,
      code: typeof message.code === "number" ? message.code : null,
      events: message.events === null || message.events === undefined ? null
        : (typeof message.events.byteLength === "number" ? message.events.byteLength : null),
    };
    shownLog.push(facts);
    lastShown = { ...facts,
      presentedIndex: typeof message.presentedIndex === "number" ? message.presentedIndex : null };
  }
  ` : ""}
  ${replyTap === "hold" ? `
  // The B3a opened-reply hold, wrapper realm only. When armed, the next
  // actual successful opened reply is retained exactly as the production
  // worker posted it, so the hold exists only after native acceptance and
  // production reply construction, and a narrow notice names that reply's
  // own id, intent, epoch and scalar metadata facts. The release forwards
  // the very same original object once, unchanged, through the original
  // bound postMessage, so it is never re-recorded and never re-wrapped.
  if (b3TapArmed && message?.type === "opened" && message.ok === true) {
    b3TapArmed = false;
    b3HoldNonce += 1;
    b3HoldQueue.push(message);
    nativePost({ op: "b3held", nonce: b3HoldNonce,
      requestId: typeof message.id === "number" ? message.id : null,
      intent: typeof message.intent === "number" ? message.intent : null,
      epoch: typeof message.epoch === "number" ? message.epoch : null,
      ...b3MetadataFacts(message.metadata) });
    return;
  }
  ` : ""}
  ${replyTap === "hold" ? `
  // The B3b shown-reply hold, wrapper realm only, with its own arm flag,
  // nonce counter and queue, never shared with the opened hold's namespace.
  // When armed, the next actual successful shown reply is retained exactly
  // as the production worker posted it, which is only ever after that
  // publication itself completed, and a narrow notice names that reply's
  // own id, index, presented index, drained ring bytes and the producer
  // revision it carried. The release forwards the very same original
  // object once, unchanged, through the original bound postMessage, so it
  // is never re-recorded and never re-wrapped.
  if (b3ShownArmed && message?.type === "shown" && message.ok === true) {
    b3ShownArmed = false;
    b3ShownNonce += 1;
    b3ShownQueue.push(message);
    nativePost({ op: "b3shownheld", nonce: b3ShownNonce,
      requestId: typeof message.id === "number" ? message.id : null,
      index: typeof message.index === "number" ? message.index : null,
      presentedIndex: typeof message.presentedIndex === "number" ? message.presentedIndex : null,
      events: message.events === null || message.events === undefined ? null
        : (typeof message.events.byteLength === "number" ? message.events.byteLength : null),
      // A diagnostic-only name for the reply's own producer revision, so
      // the test notice never carries the production canvasRevision field.
      heldRevision: typeof message.canvasRevision === "number" ? message.canvasRevision : null });
    return;
  }
  ` : ""}
  ${replyTap === "notice" ? `
  // The B3a FIFO notice, wrapper realm only. When armed, one narrow
  // actual-acceptance notice is posted immediately BEFORE the original
  // successful opened reply is forwarded, in this same synchronous call,
  // so the page receives notice then reply in Worker FIFO order and the
  // reply itself is never held, queued or duplicated.
  if (b3TapArmed && message?.type === "opened" && message.ok === true) {
    b3TapArmed = false;
    nativePost({ op: "b3accept",
      requestId: typeof message.id === "number" ? message.id : null,
      intent: typeof message.intent === "number" ? message.intent : null,
      epoch: typeof message.epoch === "number" ? message.epoch : null,
      ...b3MetadataFacts(message.metadata) });
  }
  ` : ""}
  ${lwTap ? `
  // The LW presentation notices, wrapper realm only, posted beside the
  // original production message, which is still forwarded unchanged exactly
  // once below. The ready notice copies the actual native presentation the
  // production ready reply read from the 96-byte state block; the settled
  // notice copies the batch's own id, acceptance, code, sentence, native
  // readback, effect revision, presented index and drained ring byte
  // length; and the events notice copies the settled reply's own named ring
  // batch, decoded through the same built decoders the production
  // #emitEvents uses, as narrow scalar named facts only. No production
  // field is renamed inside the original message, no original byte is
  // mutated, and no notice substitutes for the original reply the shell
  // consumes.
  ${lwReplyHold ? `
  // The LW presentation-reply hold intercept, OPT IN per row, runs FIRST:
  // a held reply produces no diagnostic notice and is not forwarded until
  // its explicit release, which re-enters this same tap once so the
  // original reply is delivered exactly once beside its own notices.
  if (lwHoldArmed && message?.type === "presentationSettled" && message.ok === true) {
    lwHoldArmed = false;
    lwHoldNonce += 1;
    lwHoldQueue.push(message);
    nativePost({ op: "lw8held", nonce: lwHoldNonce,
      requestId: typeof message.id === "number" ? message.id : null,
      presentation: message.presentation ?? null,
      observedRevision: typeof message.canvasRevision === "number" ? message.canvasRevision : null,
      observedIndex: message.presentedIndex === null || typeof message.presentedIndex === "number"
        ? message.presentedIndex : null,
      eventsBytes: message.events === null || message.events === undefined ? null
        : (typeof message.events.byteLength === "number" ? message.events.byteLength : null) });
    // The original reply stays held: it is NOT forwarded now, and the
    // release forwards it exactly once through the same tap below.
    return;
  }
  ` : ""}
  ${lwFailureHold ? `
  // The LW9 failed-publication reply hold, wrapper realm only, OPT IN per
  // row, beside the LW8 success hold's exact shape but selecting the other
  // actual outcome: an ACCEPTED settled reply whose own publication named
  // its error (ok true with its own error sentence). When armed, the next
  // actual accepted-but-failed reply is retained exactly as the production
  // worker posted it, which is only after native acceptance and the
  // publication's own failure, and a narrow notice names that reply's own
  // id, readback, error sentence and code, producer revision, presented
  // index and drained ring byte length. The release forwards the very same
  // original object once, unchanged, through the original bound
  // postMessage, so it is never re-recorded and never re-wrapped.
  if (lw9HoldArmed && message?.type === "presentationSettled" && message.ok === true
    && typeof message.error === "string") {
    lw9HoldArmed = false;
    lw9HoldNonce += 1;
    lw9HoldQueue.push(message);
    nativePost({ op: "lw9held", nonce: lw9HoldNonce,
      requestId: typeof message.id === "number" ? message.id : null,
      presentation: message.presentation ?? null,
      error: typeof message.error === "string" ? message.error : null,
      code: typeof message.code === "number" ? message.code : null,
      observedRevision: typeof message.canvasRevision === "number" ? message.canvasRevision : null,
      observedIndex: message.presentedIndex === null || typeof message.presentedIndex === "number"
        ? message.presentedIndex : null,
      eventsBytes: message.events === null || message.events === undefined ? null
        : (typeof message.events.byteLength === "number" ? message.events.byteLength : null) });
    // The original reply stays held: it is NOT forwarded now, and the
    // release forwards it exactly once through the same tap below.
    return;
  }
  ` : ""}
  if (message?.type === "ready") {
    nativePost({ op: "lwready",
      presentation: message.presentation ?? null,
      version: typeof message.version === "string" ? message.version : null,
      device: Array.isArray(message.device) ? message.device.slice() : null });
  }
  if (message?.type === "presentationSettled") {
    // Diagnostic-only names for the reply's own id and canvas fields, the
    // same discipline the B3 notices follow: a top-level id or production
    // canvasRevision/presentedIndex here would collide with the shell's
    // own pending-reply consumption of the original message.
    nativePost({ op: "lwsettled",
      requestId: typeof message.id === "number" ? message.id : null,
      ok: message.ok === true,
      code: typeof message.code === "number" ? message.code : null,
      error: typeof message.error === "string" ? message.error : null,
      presentation: message.presentation ?? null,
      observedRevision: typeof message.canvasRevision === "number" ? message.canvasRevision : null,
      observedIndex: message.presentedIndex === null || typeof message.presentedIndex === "number"
        ? message.presentedIndex : null,
      eventsBytes: message.events === null || message.events === undefined ? null
        : (typeof message.events.byteLength === "number" ? message.events.byteLength : null) });
  }
  if (message?.type === "presentationSettled"
    && message.events instanceof ArrayBuffer && message.events.byteLength > 0) {
    // The original settled reply's own named batch, decoded through the
    // SAME built decoders the production #emitEvents uses, exactly the way
    // the production reader runs them: drainRing over a Uint8Array of the
    // reply's own copied ring bytes, then decodeNamedEvent per record. Only
    // narrow scalar named facts cross to the page, the same shape the
    // public onEvents callback receives: no pixel, no view over wasm
    // memory, no native object. The notice keeps the diagnostic requestId
    // discipline, so no production pending entry is consumed, the original
    // bytes are only read and never mutated or detached, and the original
    // message is still forwarded unchanged exactly once below.
    const batch = [];
    for (const raw of drainRing(new Uint8Array(message.events)).events) {
      const decoded = decodeNamedEvent(raw);
      if (decoded !== null) {
        batch.push({
          name: decoded.name,
          viewport: decoded.viewport,
          seq: decoded.seq.toString(),
          payload: JSON.parse(JSON.stringify(decoded.payload,
            (_key, item) => (typeof item === "bigint" ? item.toString() : item))),
        });
      }
    }
    nativePost({ op: "lwevents",
      requestId: typeof message.id === "number" ? message.id : null,
      batch });
  }
  ${lwShownEvents ? `
  if (message?.type === "shown"
    && message.events instanceof ArrayBuffer && message.events.byteLength > 0) {
    // The LW9 shown-reply diagnostic, OPT IN per row, beside the
    // presentationSettled notice above: the ORIGINAL shown reply's own
    // copied ring bytes, captured BEFORE the original reply is forwarded,
    // decoded through the SAME built decoders the production #emitEvents
    // uses, exactly the way the production reader runs them. Only narrow
    // scalar named facts cross to the page, the same shape the public
    // onEvents callback receives, and the original bytes are only read and
    // never mutated or detached. No production pending entry is consumed,
    // nothing is manufactured, and the original message is still forwarded
    // unchanged exactly once below.
    const batch = [];
    for (const raw of drainRing(new Uint8Array(message.events)).events) {
      const decoded = decodeNamedEvent(raw);
      if (decoded !== null) {
        batch.push({
          name: decoded.name,
          viewport: decoded.viewport,
          seq: decoded.seq.toString(),
          payload: JSON.parse(JSON.stringify(decoded.payload,
            (_key, item) => (typeof item === "bigint" ? item.toString() : item))),
        });
      }
    }
    nativePost({ op: "lwshownevents",
      requestId: typeof message.id === "number" ? message.id : null,
      batch });
  }
  ` : ""}
  ` : ""}
  nativePost(message, transfer);
};
self.onmessage = (event) => {
  if (event.data?.type === "start") observedCanvas = event.data.canvas;
  if (D2_HANDLER === null) {
    D2_QUEUE.push(event);
    return;
  }
  D2_HANDLER(event);
};
${replyTap ? `
// The B3a reply-tap state, wrapper realm only. One arm, one hold nonce and
// one hold queue; the notice mode never touches the queue. The metadata
// helper copies three scalar facts out of the opened reply's production
// JSON record and never the bytes, a view, a frame object or a pixel.
var b3TapArmed = false, b3HoldNonce = 0, b3HoldQueue = [];
${replyTap === "hold" ? `
// The B3b shown-hold state, wrapper realm only: its own arm flag, nonce
// counter and queue, correlated separately from the opened hold above.
var b3ShownArmed = false, b3ShownNonce = 0, b3ShownQueue = [];
` : ""}
function b3MetadataFacts(metadata) {
  if (!(metadata instanceof Uint8Array)) return {};
  try {
    const record = JSON.parse(new TextDecoder().decode(metadata));
    return {
      samples: typeof record?.samples === "number" ? record.samples : null,
      visibleWidth: typeof record?.visibleWidth === "number" ? record.visibleWidth : null,
      visibleHeight: typeof record?.visibleHeight === "number" ? record.visibleHeight : null,
    };
  } catch (error) { return {}; }
}
` : ""}
${supportHold ? `
// B1a test-only support hold, wrapper realm only, installed before the
// production import. The original static query runs first and its actual
// answer is retained unchanged: the reached-hold notice posts only once
// that answer exists, delivery waits for the explicit release, and the
// release resolves with the very same answer object. Nothing is
// fabricated, no decoder policy is replaced and no delay is guessed.
var holdArmed = false, holdRelease = null, holdCount = 0, supportCalls = 0, decodes = 0;
var lastOpen = null, lastShown = null, openedLog = [], shownLog = [];
{
  const originalSupport = VideoDecoder.isConfigSupported;
  VideoDecoder.isConfigSupported = function (config) {
    supportCalls += 1;
    if (!holdArmed) return originalSupport.call(VideoDecoder, config);
    holdArmed = false;
    // The originating request's facts are captured before the query, from
    // the production open message this wrapper observed passing through.
    const origin = lastOpen === null ? {} : { requestId: lastOpen.id, kind: lastOpen.kind, intent: lastOpen.intent };
    const codec = typeof config?.codec === "string" ? config.codec : null;
    return originalSupport.call(VideoDecoder, config).then((answer) => {
      holdCount += 1;
      const nonce = holdCount;
      return new Promise((resolve) => {
        holdRelease = () => resolve(answer);
        // The actual original answer's own scalar is recorded beside it:
        // the row observes supported=true through this notice without
        // changing the answer itself.
        nativePost({ op: "b1held", nonce, codec, supported: answer?.supported === true, ...origin });
      });
    });
  };
}
{
  // A functional correctness witness, not a performance measure: the
  // actual decode submissions, one show may submit several chunks.
  const originalDecode = VideoDecoder.prototype.decode;
  VideoDecoder.prototype.decode = function (chunk) {
    decodes += 1;
    return originalDecode.call(this, chunk);
  };
}
` : ""}
${copyHold ? `
// B2a test-only copy hold, wrapper realm only, installed before the
// production import. The real original copyTo runs first and its actual
// resolved layout is retained; the reached-hold notice posts only after
// that layout exists, and delivery to the native await waits for the
// explicit release, which resolves with the very same layout object. The
// exact held frame object is observed worker-locally, its close counted on
// the instance's own property, and neither the frame nor its pixels nor
// any memory view is ever posted to the page.
var copyArmed = false, copyRelease = null, copyHolds = 0;
var heldFrame = null, heldLayout = null, heldCloseCount = 0, heldOrigin = null;
var lastShow = null;
{
  const originalCopyTo = VideoFrame.prototype.copyTo;
  VideoFrame.prototype.copyTo = function (destination, options) {
    const promise = originalCopyTo.call(this, destination, options);
    if (!copyArmed) return promise;
    copyArmed = false;
    const frame = this;
    return promise.then((layout) => new Promise((resolve) => {
      // The actual resolved layout is retained; the frame is live until
      // the production close runs after the release.
      heldLayout = layout;
      heldFrame = frame;
      heldCloseCount = 0;
      const originalClose = VideoFrame.prototype.close;
      frame.close = function (...args) {
        heldCloseCount += 1;
        const result = originalClose.apply(this, args);
        // The causal close event, posted once from the patched close of
        // this exact frame with its post-close properties read live.
        nativePost({ op: "b2frameClosed", nonce: copyHolds, closeCount: heldCloseCount,
          format: typeof frame.format === "string" ? frame.format : null,
          codedWidth: typeof frame.codedWidth === "number" ? frame.codedWidth : null,
          codedHeight: typeof frame.codedHeight === "number" ? frame.codedHeight : null });
        return result;
      };
      copyHolds += 1;
      copyRelease = () => resolve(layout);
      // The originating A show is the wrapper's own last forwarded show
      // request: its id, index and epoch, captured at hold time while
      // that show is the only one pending.
      heldOrigin = lastShow === null ? null : { showId: lastShow.id, showIndex: lastShow.index, showEpoch: lastShow.epoch };
      const visible = frame.visibleRect;
      nativePost({ op: "b2held", nonce: copyHolds,
        format: typeof frame.format === "string" ? frame.format : null,
        codedWidth: typeof frame.codedWidth === "number" ? frame.codedWidth : null,
        codedHeight: typeof frame.codedHeight === "number" ? frame.codedHeight : null,
        visibleRect: visible && { x: visible.x, y: visible.y, width: visible.width, height: visible.height },
        timestamp: typeof frame.timestamp === "number" ? frame.timestamp : null,
        ...(heldOrigin ?? {}) });
    }));
  };
}
` : ""}
${decoderCounts ? `
// Test-only decoder lifecycle counters, wrapper realm only, installed
// before the production import so the module glue binds the counting
// subclass. Static members stay inherited through the subclass, so the
// support hold above keeps intercepting the original query unchanged,
// and the prototype decode counter above still sees every submission.
// Every call forwards its original arguments and result exactly once,
// nothing is fabricated and no decoder policy is replaced.
var decoderConstructs = 0, decoderConfigures = 0, decoderCloses = 0;
{
  const OriginalVideoDecoder = VideoDecoder;
  class CountingVideoDecoder extends OriginalVideoDecoder {
    constructor(init) {
      decoderConstructs += 1;
      super(init);
    }
  }
  self.VideoDecoder = CountingVideoDecoder;
  const originalConfigure = OriginalVideoDecoder.prototype.configure;
  OriginalVideoDecoder.prototype.configure = function (...args) {
    decoderConfigures += 1;
    return originalConfigure.apply(this, args);
  };
  const originalClose = OriginalVideoDecoder.prototype.close;
  OriginalVideoDecoder.prototype.close = function (...args) {
    decoderCloses += 1;
    return originalClose.apply(this, args);
  };
}
` : ""}
self.postMessage({ op: "d2boot" });
await import("/lib/video.worker.js");
D2_HANDLER = self.onmessage;
if (typeof D2_HANDLER !== "function") {
  throw new Error("the production worker installed no message handler");
}
let armed = false;
let plantedRan = false;
let patchedCalls = 0;
const prototype = OffscreenCanvasRenderingContext2D.prototype;
const original = prototype.putImageData;
prototype.putImageData = function (...args) {
  patchedCalls += 1;
  if (armed) {
    armed = false;
    plantedRan = true;
    throw new Error("injected blit failure");
  }
  return original.apply(this, args);
};
// The wave A blank negative, test-only and wrapper-realm only: when the
// served flag arms it, the FIRST real publication's putImageData is
// skipped without throwing, so the production handler's own commit, shown
// reply and presented acknowledgement all proceed on the real native
// decode while the physical bitmap stays transparent. No product source,
// worker script or native code is touched by this patch.
if (${blankFirstPublication ? "true" : "false"}) {
  let blankSkipped = false;
  const blankOriginal = prototype.putImageData;
  prototype.putImageData = function (...args) {
    if (!blankSkipped) {
      blankSkipped = true;
      nativePost({ type: "d2blankSkipped" });
      return undefined;
    }
    return blankOriginal.apply(this, args);
  };
}
self.onmessage = (event) => {
  if (event.data?.type === "start") observedCanvas = event.data.canvas;
  ${queryTap ? `
  if (event.data?.type === "query") {
    const view = new DataView(event.data.commands), rows = [];
    for (let at = 0; at < view.byteLength;) {
      rows.push({ kind: view.getUint16(at, true), requestId: Number(view.getBigUint64(at + 8, true)),
        epoch: view.getUint32(at + 16, true), frame: view.getUint32(at + 20, true),
        revision: Number(view.getBigUint64(at + 24, true)) });
      at += 8 + view.getUint32(at + 4, true);
    }
    rqRequests.set(event.data.id, rows);
  }
  if (typeof event.data?.op === "string" && event.data.op.startsWith("rq")) {
    const ask = event.data;
    if (ask.op === "rqarm") {
      rqArmed = true;
      nativePost({ op: "rqarmed", nonce: ask.nonce });
    } else if (ask.op === "rqrelease") {
      const at = rqHeld.findIndex(item => item.nonce === ask.holdNonce);
      const held = at < 0 ? null : rqHeld.splice(at, 1)[0];
      nativePost({ op: "rqreleased", nonce: ask.nonce, holdNonce: ask.holdNonce, hadHold: held !== null });
      if (held !== null) nativePost(held.message, held.transfer);
    } else if (ask.op === "rqcounts") {
      nativePost({ op: "rqcounts", nonce: ask.nonce, nativeQueries: self.__rqNativeQueries ?? null,
        shows: self.__lwShowCalls, applies: self.__lwApplyCalls, publishes: self.__lwPublishCalls,
        decodes, state: typeof self.__lwStateProbe === "function" ? self.__lwStateProbe() : null,
        beforeOpen: self.__rqBeforeOpen ?? null });
    } else if (ask.op === "rqdirect") {
      const result = self.__rqDirect(ask.target);
      nativePost({ op: "rqdirect", nonce: ask.nonce, result });
    } else if (ask.op === "rqcleanup") {
      rqArmed = false;
      const copy = copyRelease; copyRelease = null; copyArmed = false;
      const support = holdRelease; holdRelease = null; holdArmed = false;
      if (copy !== null) copy();
      if (support !== null) support();
      for (const held of rqHeld.splice(0)) nativePost(held.message, held.transfer);
      for (const held of b3HoldQueue.splice(0)) nativePost(held);
      b3TapArmed = false;
      rqRequests.clear();
      nativePost({ op: "rqcleanup", nonce: ask.nonce });
    } else if (ask.op === "rqafterrelease") {
      void (async () => {
        const answer = await self.__rqAbsent();
        nativePost({ op: "rqafterrelease", nonce: ask.nonce, answer });
      })();
    }
    return;
  }
  ` : ""}
  if (event.data?.type === "d2snapshot") {
    void (async () => {
      const width = observedCanvas.width, height = observedCanvas.height;
      const rgba = observedCanvas.getContext("2d").getImageData(0, 0, width, height).data;
      const digest = await crypto.subtle.digest("SHA-256", rgba);
      nativePost({ op: "d2snapshot", width, height,
        hash: Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, "0")).join(""),
        canvasRevision: canvasState?.canvasRevision, presentedIndex: canvasState?.presentedIndex });
    })();
    return;
  }
  if (event.data?.type === "d2arm") {
    armed = true;
    self.postMessage({ op: "d2armed" });
    return;
  }
  ${supportHold ? `
  if (event.data?.type === "open") {
    const input = event.data.input ?? {};
    lastOpen = { id: event.data.id, kind: input.kind === "instance" ? 1 : 0,
      intent: typeof event.data.intent === "number" ? event.data.intent : null,
      byteLength: input.bytes?.byteLength ?? null,
      uid: typeof input.uid === "string" ? input.uid : null,
      bitsStored: typeof input.bitsStored === "number" ? input.bitsStored : null };
  }
  ${copyHold ? `
  if (event.data?.type === "show") {
    // The originating show of the next held copy: its id, index and epoch,
    // captured before any copy runs so the held notice is causal.
    lastShow = { id: event.data.id, index: event.data.index, epoch: event.data.epoch };
  }
  if (typeof event.data?.op === "string" && event.data.op.startsWith("b2")) {
    if (event.data.op === "b2arm") {
      copyArmed = true;
      nativePost({ op: "b2armed" });
      return;
    }
    if (event.data.op === "b2release") {
      const done = copyRelease;
      copyRelease = null;
      nativePost({ op: "b2released", hadHold: done !== null, nonce: copyHolds });
      // The release resolves with the very same layout object; the
      // production close and the b2frameClosed notice follow causally.
      if (done !== null) done();
      return;
    }
    if (event.data.op === "b2frame") {
      // Narrow live/closed status of the exact held frame object, read
      // live. closeCount above one would name a duplicate close.
      nativePost({ op: "b2frame", held: heldFrame !== null, closeCount: heldCloseCount,
        format: heldFrame === null ? null : (typeof heldFrame.format === "string" ? heldFrame.format : null),
        codedWidth: heldFrame === null ? null : heldFrame.codedWidth,
        codedHeight: heldFrame === null ? null : heldFrame.codedHeight,
        timestamp: heldFrame === null ? null : heldFrame.timestamp,
        holds: copyHolds });
      return;
    }
    return;
  }
  ` : ""}
  // The B1a control namespace is op-based and is consumed here, never
  // forwarded: no production pending operation can see it and no test
  // notice carries a top-level id or canvasRevision. The B3a reply-tap
  // namespace rides the same gate.
  if (typeof event.data?.op === "string"
    && (event.data.op.startsWith("b1") || event.data.op.startsWith("b3"))) {
    if (event.data.op === "b1arm") {
      holdArmed = true;
      nativePost({ op: "b1armed" });
      return;
    }
    if (event.data.op === "b1release") {
      const done = holdRelease;
      holdRelease = null;
      nativePost({ op: "b1released", hadHold: done !== null, decodesAtRelease: decodes });
      if (done !== null) done();
      return;
    }
    if (event.data.op === "b1counts") {
      nativePost({ op: "b1counts", supportCalls, holdCount, decodes,
        openedLog: openedLog.slice(), shownLog: shownLog.slice(), lastOpen, lastShown${decoderCounts
? `,
        decoderConstructs, decoderConfigures, decoderCloses` : ""} });
      return;
    }
    if (event.data.op === "b1selection") {
      // The same-module selection probe, installed by the delegating shim
      // after its one initialization. A missing closure or a null parse is
      // reported as such, never as selection 0.
      const probe = typeof self.__b1SelectionProbe === "function" ? self.__b1SelectionProbe() : null;
      nativePost({
        op: "b1selection",
        nonce: typeof event.data.nonce === "number" ? event.data.nonce : null,
        selection: probe === null ? null : (probe.selection ?? null),
        numSlices: probe === null ? null : (probe.numSlices ?? null),
        initializerCalls: probe === null ? null : (probe.initializerCalls ?? null),
        parse: probe === null ? "probe-missing" : (probe.parse ?? "null"),
      });
      return;
    }
    ${errorProbe ? `
    if (event.data.op === "b1errarm") {
      // The causal notice precedes the throw and is not itself proof of
      // the error. One actual uncaught throw of one fixed synthetic
      // tagged Error, scheduled on this worker's own event loop outside
      // any catch: no fabricated error response, no native error
      // callback and no terminate acts as the stimulus.
      nativePost({ op: "b1errscheduled" });
      setTimeout(() => {
        throw new Error("${B2E_ERROR_TAG}");
      }, 0);
      return;
    }
    if (event.data.op === "b1ping") {
      // One fresh nonce-correlated diagnostic task barrier. An answered
      // pong proves this worker's own event loop still runs, which an
      // uncaught exception alone never disproved; a timeout alone would
      // never prove a stopped VM either.
      nativePost({ op: "b1pong", nonce: typeof event.data.nonce === "number" ? event.data.nonce : null });
      return;
    }
    ` : ""}
    ${replyTap ? `
    if (event.data.op === "b3arm") {
      b3TapArmed = true;
      nativePost({ op: "b3armed" });
      return;
    }
    if (event.data.op === "b3release") {
      const held = b3HoldQueue.shift();
      nativePost({ op: "b3released", hadHold: held !== undefined, nonce: b3HoldNonce });
      if (held !== undefined) nativePost(held);
      return;
    }
    ${replyTap === "hold" ? `
    if (event.data.op === "b3shownarm") {
      b3ShownArmed = true;
      nativePost({ op: "b3shownarmed" });
      return;
    }
    if (event.data.op === "b3shownrelease") {
      const held = b3ShownQueue.shift();
      nativePost({ op: "b3shownreleased", hadHold: held !== undefined, nonce: b3ShownNonce });
      if (held !== undefined) nativePost(held);
      return;
    }
    ` : ""}
    if (event.data.op === "b3counts") {
      nativePost({ op: "b3counts",
        showCalls: typeof self.__b3ShowCalls === "number" ? self.__b3ShowCalls : null,
        publishCalls: typeof self.__b3PublishCalls === "number" ? self.__b3PublishCalls : null });
      return;
    }
    ` : ""}
    return;
  }
  ` : ""}
  ${lwTap ? `
  // The LW control namespace is op-based and is consumed here, never
  // forwarded: no production pending operation can see it. The counts are
  // the delegating shim's own actual counters beside the wrapper's decode
  // submissions and opened/shown reply logs; the state probe reads the
  // same module's copy_state through the production reader. Every ask is
  // answered from values that already exist; nothing is fabricated and no
  // native query alias is created.
  if (typeof event.data?.op === "string" && event.data.op.startsWith("lw")) {
    if (event.data.op === "lwcounts") {
      nativePost({ op: "lwcounts",
        showCalls: typeof self.__lwShowCalls === "number" ? self.__lwShowCalls : null,
        applyCalls: typeof self.__lwApplyCalls === "number" ? self.__lwApplyCalls : null,
        applyLast: typeof self.__lwApplyLast === "number" ? self.__lwApplyLast : null,
        applyThrew: typeof self.__lwApplyThrew === "number" ? self.__lwApplyThrew : null,
        publishCalls: typeof self.__lwPublishCalls === "number" ? self.__lwPublishCalls : null,
        publishOutcomes: Array.isArray(self.__lwPublishOutcomes) ? self.__lwPublishOutcomes.slice() : null,
        decodes: typeof decodes === "number" ? decodes : null,
        openedLog: Array.isArray(openedLog) ? openedLog.slice() : null,
        shownLog: Array.isArray(shownLog) ? shownLog.slice() : null,
        // The wrapper's own lexical putImageData branch facts, read beside
        // the delegating shim's counters and never instead of them: whether
        // the armed pre-write branch ran, and the patch's actual call count
        // through this wrapper realm. The shim's own publish record names
        // the native layer's normalized sentence, not the injected JS
        // message, so only these lexical facts witness the planted branch.
        lwPlantedRan: plantedRan === true,
        lwPatchedCalls: typeof patchedCalls === "number" ? patchedCalls : null });
      return;
    }
    if (event.data.op === "lwstate") {
      const probe = typeof self.__lwStateProbe === "function" ? self.__lwStateProbe() : null;
      nativePost({ op: "lwstate",
        nonce: typeof event.data.nonce === "number" ? event.data.nonce : null,
        ...(probe ?? { probe: "missing" }) });
      return;
    }
    ${lwReplyHold ? `
    if (event.data.op === "lw8arm") {
      lwHoldArmed = true;
      nativePost({ op: "lw8armed" });
      return;
    }
    if (event.data.op === "lw8release") {
      const held = lwHoldQueue.shift();
      nativePost({ op: "lw8released", hadHold: held !== undefined, nonce: lwHoldNonce });
      // The release re-enters the SAME tap through the overridden
      // postMessage, so the original reply is forwarded exactly once and
      // its own diagnostic notices fire beside it, exactly as any
      // production reply's would. The hold flag is already false, so no
      // re-hold can occur.
      if (held !== undefined) self.postMessage(held);
      return;
    }
    ` : ""}
    ${lwFailureHold ? `
    if (event.data.op === "lw9arm") {
      lw9HoldArmed = true;
      nativePost({ op: "lw9armed" });
      return;
    }
    if (event.data.op === "lw9release") {
      const held = lw9HoldQueue.shift();
      nativePost({ op: "lw9released", hadHold: held !== undefined, nonce: lw9HoldNonce });
      // The release re-enters the SAME tap through the overridden
      // postMessage, so the original reply is forwarded exactly once and
      // its own diagnostic notices fire beside it, exactly as any
      // production reply's would. The hold flag is already false, so no
      // re-hold can occur.
      if (held !== undefined) self.postMessage(held);
      return;
    }
    ` : ""}
    return;
  }
  ` : ""}
  D2_HANDLER(event);
};
for (const queued of D2_QUEUE.splice(0)) {
  D2_HANDLER(queued);
}
`;
const D2_WORKER = d2WorkerSource(false);

/**
 * The LW presentation seam, test-only, the B3 selection glue's own ESM
 * delegation shape: one namespace import, one default-init import, explicit
 * delegating named exports and `export *` for everything else, with the
 * original initializer running exactly once. Every wrapped export forwards
 * its original arguments, result or exception exactly once; nothing is
 * assigned on the immutable wasm exports, no second module or instance
 * exists and no synthetic result is invented. The wrapper counts actual
 * outcomes the plain call counter cannot name: apply_commands' real
 * returned count beside its own throw count, and the converted publisher's
 * actual true, false or thrown result recorded beside each once-only
 * forwarding. The state probe reads the SAME initialized module's existing
 * copy_state through the production readViewportState reader as narrow
 * diagnostic scalars only, never as an executed-matrix getter.
 */
const LW_PRESENTATION_GLUE = `
import * as native from "/wasm/ocelli_wasm.js";
import originalInit from "/wasm/ocelli_wasm.js";
import { readViewportState, FLAG_INVERT } from "/lib/viewport.js";
export * from "/wasm/ocelli_wasm.js";

self.__lwShowCalls = 0;
export const video_show = (...args) => {
  self.__lwShowCalls += 1;
  return native.video_show(...args);
};

self.__lwApplyCalls = 0;
self.__lwApplyLast = null;
self.__lwApplyThrew = 0;
export const apply_commands = (...args) => {
  self.__lwApplyCalls += 1;
  try {
    const result = native.apply_commands(...args);
    self.__lwApplyLast = result;
    return result;
  } catch (cause) {
    self.__lwApplyThrew += 1;
    throw cause;
  }
};

self.__lwPublishCalls = 0;
self.__lwPublishOutcomes = [];
export const publishCpuConvertedRgb = (...args) => {
  self.__lwPublishCalls += 1;
  try {
    const result = native.publishCpuConvertedRgb(...args);
    self.__lwPublishOutcomes.push(result === true ? "true" : (result === false ? "false" : String(result)));
    return result;
  } catch (cause) {
    self.__lwPublishOutcomes.push("throw:" + (cause instanceof Error ? cause.message : String(cause)));
    throw cause;
  }
};

let initializerCalls = 0;

export default async function () {
  initializerCalls += 1;
  const instanceExports = await originalInit();
  if (self.__lwStateProbe === undefined) {
    self.__lwStateProbe = () => {
      const state = readViewportState(native.copy_state());
      return {
        voiCenter: state === null ? null : state.voiCenter,
        voiWidth: state === null ? null : state.voiWidth,
        invert: state === null ? null : ((state.flags & FLAG_INVERT) !== 0),
        selection: state === null ? null : state.sliceIndex,
        numSlices: state === null ? null : state.numSlices,
        initializerCalls,
      };
    };
  }
  return instanceExports;
}
`;

/** Direct kind2 controls use the same built module and its actual bulk owner. */
const DW_DIRECT_GLUE = LW_PRESENTATION_GLUE.replace(
  "const instanceExports = await originalInit();",
  "const instanceExports = await originalInit(); self.__dwMemory = instanceExports.memory;",
) + `
import { encodeVideoDicomwebEnvelope } from "/lib/video-dicomweb.js";
self.__dwDirect = async mode => {
  const body = new Uint8Array(await (await fetch("/__dw_uri")).arrayBuffer());
  const envelope = encodeVideoDicomwebEnvelope(body, { type: "wado-uri-part10" }, ${JSON.stringify(DW_IDENTITY)});
  if (mode === "version") new DataView(envelope).setUint32(4, 2, true);
  const pointer = native.alloc(envelope.byteLength), ticket = native.bulk_ticket();
  if (!pointer || !ticket) throw new Error("direct kind2 allocation refused");
  let owned = ticket;
  try {
    new Uint8Array(self.__dwMemory.buffer, pointer, envelope.byteLength).set(new Uint8Array(envelope));
    if (mode === "foreign") {
      native.release_bulk(ticket);
      const replacement = native.alloc(envelope.byteLength); owned = native.bulk_ticket();
      if (!replacement || !owned || owned === ticket) throw new Error("direct kind2 replacement has no new bulk ticket");
      new Uint8Array(self.__dwMemory.buffer, replacement, envelope.byteLength).set(new Uint8Array(envelope));
    }
    const result = JSON.parse(new TextDecoder().decode(await native.video_open_input(ticket, envelope.byteLength, 2, "", 0)));
    return { result, ownBulkSurvives: mode === "foreign" ? native.bulk_ticket() === owned : null };
  } finally { native.release_bulk(owned); }
};
`;

/** Query instrumentation delegates to the same initialized native namespace. */
const QUERY_GLUE = LW_PRESENTATION_GLUE.replace(
  "const instanceExports = await originalInit();",
  `const instanceExports = await originalInit();
  self.__rqMemory = instanceExports.memory;
  self.__rqBeforeOpen = { answer: await native.video_show(0), code: native.video_error_code() };`,
) + `
import { drainRing } from "/lib/ring.js";
self.__rqNativeQueries = 0;
export const video_query = (...args) => {
  self.__rqNativeQueries += 1;
  return native.video_query(...args);
};
self.__rqAbsent = async () => ({ answer: await native.video_show(0), code: native.video_error_code() });
self.__rqDirect = target => {
  // One independently packed point bypasses only the worker's epoch check.
  const bytes = new Uint8Array(40), view = new DataView(bytes.buffer);
  view.setUint16(0, 1, true); view.setUint16(2, 1, true); view.setUint32(4, 32, true);
  view.setBigUint64(8, 987654321n, true);
  view.setUint32(16, target.epoch === 0xffffffff ? 0 : target.epoch + 1, true);
  view.setUint32(20, target.frame, true); view.setBigUint64(24, BigInt(target.revision), true);
  view.setUint32(32, 56, true); view.setUint32(36, 24, true);
  const pointer = native.alloc(bytes.byteLength), ticket = native.bulk_ticket();
  if (pointer === 0 || ticket === 0) throw new Error("direct query input allocation refused");
  try {
    new Uint8Array(self.__rqMemory.buffer, pointer, bytes.byteLength).set(bytes);
    const beforeEvents = drainRing(native.drain_events()).events.length;
    self.__rqNativeQueries += 1;
    const readback = native.video_query(ticket, bytes.byteLength);
    const afterEvents = drainRing(native.drain_events()).events.length;
    const reply = new DataView(readback.buffer, readback.byteOffset, readback.byteLength);
    if (reply.byteLength < 52) throw new Error("direct query result is shorter than one record");
    return { version: reply.getUint32(0, true), globalCode: reply.getUint32(4, true),
      rows: reply.getUint32(8, true), requestId: Number(reply.getBigUint64(20, true)),
      ok: reply.getUint32(28, true), code: reply.getUint32(32, true), beforeEvents, afterEvents };
  } finally { native.release_bulk(ticket); }
};
`;

/**
 * The B1c selection shim, test-only: it export-stars the actual
 * `/wasm/ocelli_wasm.js` and imports the original default initializer from
 * that SAME exact URL, so both imports resolve to the one original module
 * instance and no query alias creates a second identity. Export-star does
 * not forward default, so the delegating default below is the only
 * initializer the production worker's `loadModule` sees. The original
 * initializer keeps its own memoization and its own import.meta URL, so
 * the wasm still resolves at `/wasm/ocelli_wasm_bg.wasm`; the shim's plain
 * counted delegate needs no second cache. On the one initialization it
 * installs a worker-local test closure that reads the live namespace's
 * `copy_state` through the existing `/lib/viewport.js` `readViewportState`
 * and returns plain selection facts, never memory, views or pixels.
 */
const B1C_SELECTION_GLUE = `
import * as native from "/wasm/ocelli_wasm.js";
import originalInit from "/wasm/ocelli_wasm.js";
import { readViewportState } from "/lib/viewport.js";
export * from "/wasm/ocelli_wasm.js";

let initializerCalls = 0;

export default async function () {
  initializerCalls += 1;
  const instanceExports = await originalInit();
  if (self.__b1SelectionProbe === undefined) {
    self.__b1SelectionProbe = () => {
      const state = readViewportState(native.copy_state());
      return {
        selection: state === null ? null : state.sliceIndex,
        numSlices: state === null ? null : state.numSlices,
        parse: state === null ? "null" : "ok",
        initializerCalls,
      };
    };
  }
  return instanceExports;
}
`;

/**
 * The B3a selection shim, test-only: the accepted delegating selection
 * shim with two added observations, the delegated native `video_show` calls
 * and the delegated native `publishCpuConvertedRgb` publisher calls, each
 * counted through this shim's own explicit named export. The production
 * worker's `loadModule` reads `video_show` and the publisher off this
 * module's ESM namespace, and an explicit local named export shadows the
 * star export of the same name, so the counting delegates are what the
 * production path binds. Each original native function is still called
 * with its exact arguments and its result returned unchanged, so every
 * publication path is untouched; the two counters are observation only,
 * kept separate from each other and from the decode submissions, and are
 * read through the wrapper's b3counts op. No WebAssembly instance export
 * is assigned, no second module is instantiated and no compiled artifact
 * changes.
 */
const B3_SELECTION_GLUE = `
import * as native from "/wasm/ocelli_wasm.js";
import originalInit from "/wasm/ocelli_wasm.js";
import { readViewportState } from "/lib/viewport.js";
export * from "/wasm/ocelli_wasm.js";

self.__b3ShowCalls = 0;
export const video_show = (...args) => {
  self.__b3ShowCalls += 1;
  return native.video_show(...args);
};

self.__b3PublishCalls = 0;
export const publishCpuConvertedRgb = (...args) => {
  self.__b3PublishCalls += 1;
  return native.publishCpuConvertedRgb(...args);
};

let initializerCalls = 0;

export default async function () {
  initializerCalls += 1;
  const instanceExports = await originalInit();
  if (self.__b1SelectionProbe === undefined) {
    self.__b1SelectionProbe = () => {
      const state = readViewportState(native.copy_state());
      return {
        selection: state === null ? null : state.sliceIndex,
        numSlices: state === null ? null : state.numSlices,
        parse: state === null ? "null" : "ok",
        initializerCalls,
      };
    };
  }
  return instanceExports;
}
`;

/**
 * The D1 held-copy control: this worker imports the built production
 * worker's own script, so the production handler owns every shell
 * message. It arms a hold on the next real VideoFrame copy, so frame 5's
 * copy is genuinely in flight across a resize, and taps every private
 * presented acknowledgement beside it. Adapted from the independent
 * review's own combinations harness, with its control-message names.
 */
const D1_HOLD_WORKER = `
const D1_QUEUE = [];
let D1_HANDLER = null;
let observedCanvas = null, canvasState = null;
let armed = false, release = null, rejectCopy = false, copies = 0;
let holdPresented = false, holdShown = false, failBlit = false;
const presented = [], shown = [];
const originalPost = self.postMessage.bind(self);
self.postMessage = message => {
  if (message?.canvasRevision !== undefined) canvasState = message;
  if (message?.type === "presented") {
    originalPost({ type: "d1ack", ack: message });
    if (holdPresented) {
      presented.push(message);
      originalPost({ type: "d1presentedHeld", ack: message });
      return;
    }
  }
  if (message?.type === "shown" && message.ok && holdShown) {
    shown.push(message);
    originalPost({ type: "d1shownHeld", shown: message });
    return;
  }
  originalPost(message);
};
const original = VideoFrame.prototype.copyTo;
VideoFrame.prototype.copyTo = function (destination, options) {
  copies++;
  if (rejectCopy) { rejectCopy = false; return Promise.reject(new Error("injected recovery copy rejection")); }
  const promise = original.call(this, destination, options);
  if (!armed) return promise;
  armed = false;
  return promise.then(layout => new Promise(resolve => {
    release = () => resolve(layout);
    originalPost({ type: "d1held" });
  }));
};
const prototype = OffscreenCanvasRenderingContext2D.prototype;
const originalBlit = prototype.putImageData;
prototype.putImageData = function (...args) {
  if (failBlit) {
    failBlit = false;
    originalPost({ type: "d1blitFailed" });
    throw new Error("injected blit failure");
  }
  return originalBlit.apply(this, args);
};
const proxy = event => {
  if (event.data?.type === "start") observedCanvas = event.data.canvas;
  if (event.data?.type === "d2snapshot") {
    void (async () => {
      const width = observedCanvas.width, height = observedCanvas.height;
      const rgba = observedCanvas.getContext("2d").getImageData(0, 0, width, height).data;
      const digest = await crypto.subtle.digest("SHA-256", rgba);
      originalPost({ op: "d2snapshot", width, height,
        hash: Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, "0")).join(""),
        canvasRevision: canvasState?.canvasRevision, presentedIndex: canvasState?.presentedIndex });
    })();
    return;
  }

  if (D1_HANDLER === null) { D1_QUEUE.push(event); return; }
  switch (event.data?.type) {
    case "d1reject": rejectCopy = true; originalPost({ type: "d1rejectArmed" }); return;
    case "d1counts": originalPost({ type: "d1counts", copies }); return;
    case "d1arm": armed = true; originalPost({ type: "d1armed" }); return;
    case "d1release": {
      const done = release; release = null; done?.(); return;
    }
    case "d1holdPresented": holdPresented = true; originalPost({ type: "d1presentedArmed" }); return;
    case "d1holdShown": holdShown = true; originalPost({ type: "d1shownArmed" }); return;
    case "d1forwardPresented":
      holdPresented = false; for (const result of presented.splice(0)) originalPost(result); return;
    case "d1forwardShown":
      holdShown = false; for (const result of shown.splice(0)) originalPost(result); return;
    case "d1failBlit": failBlit = true; originalPost({ type: "d1blitArmed" }); return;
    default: D1_HANDLER(event);
  }
};
self.onmessage = proxy;
originalPost({ op: "d1boot" });
await import("/lib/video.worker.js");
D1_HANDLER = self.onmessage;
if (typeof D1_HANDLER !== "function") throw new Error("the production worker installed no message handler");
self.onmessage = proxy;
for (const queued of D1_QUEUE.splice(0)) proxy(queued);
`;


/** One static server for the page, the built files and the fixtures. */
function serve() {
  const server = createServer(async (request, response) => {
    const path = new URL(request.url ?? "/", "http://localhost").pathname;
    try {
      if (path === "/") {
        text(response, "text/html", PAGE);
      } else if (path === "/probe.mjs") {
        text(response, "text/javascript", PROBE_WORKER);
      } else if (path === "/planted.mjs") {
        const mode = new URL(request.url ?? "/", "http://localhost").searchParams.get("mode") ?? "reject";
        text(response, "text/javascript", plantedWorkerSource(mode === "throw" ? "throw" : "reject"));
      } else if (path === "/d1.mjs") {
        text(response, "text/javascript", D1_WORKER);
      } else if (path === "/d1hold.mjs") {
        text(response, "text/javascript", D1_HOLD_WORKER);
      } else if (path === "/d7.mjs") {
        text(response, "text/javascript", D7_WORKER);
      } else if (path === "/d2.mjs") {
        text(response, "text/javascript", D2_WORKER);
      } else if (path === "/d2blank.mjs") {
        text(response, "text/javascript", d2WorkerSource(true));
      } else if (path === "/b1.mjs") {
        text(response, "text/javascript", d2WorkerSource(false, true));
      } else if (path === "/b1-selection-glue.mjs") {
        text(response, "text/javascript", B1C_SELECTION_GLUE);
      } else if (path === "/b2.mjs") {
        text(response, "text/javascript", d2WorkerSource(false, true, true));
      } else if (path === "/b2s.mjs") {
        text(response, "text/javascript", d2WorkerSource(false, true, false, true));
      } else if (path === "/b2e.mjs") {
        text(response, "text/javascript", d2WorkerSource(false, true, false, false, true));
      } else if (path === "/b3h.mjs") {
        text(response, "text/javascript", d2WorkerSource(false, true, false, false, false, "hold"));
      } else if (path === "/b3n.mjs") {
        text(response, "text/javascript", d2WorkerSource(false, true, false, false, false, "notice"));
      } else if (path === "/b3-selection-glue.mjs") {
        text(response, "text/javascript", B3_SELECTION_GLUE);
      } else if (path === "/dw-direct-glue.mjs") {
        text(response, "text/javascript", DW_DIRECT_GLUE);
      } else if (path === "/dw-direct.mjs") {
        text(response, "text/javascript", `
self.addEventListener("message", event => {
  if (event.data?.op !== "dwdirect") return;
  event.stopImmediatePropagation();
  const { mode, nonce } = event.data;
  Promise.resolve().then(() => self.__dwDirect(mode)).then(
    answer => self.postMessage({ op: "dwdirectdone", nonce, answer }),
    error => self.postMessage({ op: "dwdirectdone", nonce, problem: String(error) }));
});
` + d2WorkerSource(false, true, false, false, false, false, true));
      } else if (path === "/dw-ready-hold.mjs") {
        text(response, "text/javascript", `
const dwReadyPost = self.postMessage.bind(self);
let dwReady = null;
self.postMessage = (message, transfer) => {
  if (message?.type === "ready") { dwReady = { message, transfer }; dwReadyPost({ op: "dwreadyheld" }); return; }
  dwReadyPost(message, transfer);
};
self.addEventListener("message", event => {
  if (event.data?.op === "dwreadyrelease") {
    const held = dwReady; dwReady = null;
    if (held !== null) dwReadyPost(held.message, held.transfer);
    dwReadyPost({ op: "dwreadyreleased", hadHold: held !== null });
  }
});
` + d2WorkerSource(false, false, false, false, false, false, true));
      } else if (path === "/dw-hold.mjs") {
        text(response, "text/javascript", d2WorkerSource(false, true, false, false, false, "hold", true));
      } else if (path === "/lw.mjs") {
        text(response, "text/javascript", d2WorkerSource(false, true, false, false, false, false, true));
      } else if (path === "/lw6.mjs") {
        // The LW6 route composes the EXISTING real copyHold shim with the
        // truthful lwTap: the same b2 arm, hold, release, frame-status and
        // close witnesses the wave B2a rows use, beside the LW presentation
        // notices. No new shim, no second module, no native getter.
        text(response, "text/javascript", d2WorkerSource(false, true, true, false, false, false, true));
      } else if (path === "/lw8.mjs") {
        // The LW8 route adds the OPT-IN original presentationSettled hold
        // to the truthful lwTap: when armed, the next actual successful
        // settled reply is retained exactly as produced and released once,
        // so the accepted A reply exists but never reaches the main
        // consumer until the row releases it. No forged response, no
        // changed acceptance, no second module.
        text(response, "text/javascript", d2WorkerSource(false, true, false, false, false, false, true, true));
      } else if (path === "/lw9.mjs") {
        // The LW9 route adds the OPT-IN failed-publication reply hold and
        // the OPT-IN shown-reply event diagnostic to the truthful lwTap:
        // when armed, the next actual ACCEPTED settled reply whose own
        // publication named its error is retained exactly as produced and
        // released once, so the accepted A reply exists but never reaches
        // the main consumer until the row releases it, and every actual
        // successful shown reply's own copied ring bytes are captured
        // before forwarding as the original batch the row compares the
        // public delivery against. The existing LW8 success hold is
        // untouched and selects nothing here, no forged response, no
        // changed acceptance, no second module, no manufactured events.
        text(response, "text/javascript", d2WorkerSource(false, true, false, false, false, false, true, false, true, true));
      } else if (path === "/rq.mjs") {
        text(response, "text/javascript", d2WorkerSource(false, true, true, false, true, "hold", true, false, false, false, true));
      } else if (path === "/rq-glue.mjs") {
        text(response, "text/javascript", QUERY_GLUE);
      } else if (path === "/lw-presentation-glue.mjs") {
        text(response, "text/javascript", LW_PRESENTATION_GLUE);
      } else if (path === "/__dw_uri" || path === "/__dw_hold") {
        text(response, "application/dicom", DW_INSTANCE.file);
      } else if (["/__dw_rs/", "/__dw_zero/", "/__dw_two/", "/__dw_bad_ts/"].some(prefix => path.startsWith(prefix))) {
        const count = path.startsWith("/__dw_zero/") ? 0 : path.startsWith("/__dw_two/") ? 2 : 1;
        text(response, `multipart/related; type="application/dicom"; boundary="${DW_BOUNDARY}"`, dwMultipart(count, path.startsWith("/__dw_bad_ts/")));
      } else if (path === "/clip") {
        text(response, "application/octet-stream", CLIP_BYTES);
      } else if (path === "/cropclip") {
        text(response, "application/octet-stream", CROP_CLIP_BYTES);
      } else if (path === "/instance") {
        const name = new URL(request.url ?? "/", "http://localhost").searchParams.get("name") ?? "single";
        const composed = INSTANCE_VARIANTS[name];
        if (composed === undefined) {
          response.writeHead(404).end();
          return;
        }
        text(response, "application/octet-stream", composed.file);
      } else if (path === "/gold") {
        text(response, "application/json", JSON.stringify(GOLD));
      } else if (path.startsWith("/lib/")) {
        text(response, "text/javascript", await readFile(join(CORE_DIST, path.slice("/lib/".length))));
      } else if (path.startsWith("/wasm/")) {
        const name = path.slice("/wasm/".length);
        text(
          response,
          name.endsWith(".wasm") ? "application/wasm" : "text/javascript",
          await readFile(join(PKG_VIDEO, name)),
        );
      } else if (path.startsWith("/mpeg2/")) {
        const name = path.slice("/mpeg2/".length);
        text(
          response,
          name.endsWith(".wasm") ? "application/wasm" : "text/javascript",
          await readFile(join(PKG_MPEG2, name)),
        );
      } else if (path === "/mpeg2clip") {
        text(response, "application/octet-stream", MPEG2_CLIP_BYTES);
      } else {
        response.writeHead(404).end();
      }
    } catch (error) {
      response.writeHead(500, { "content-type": "text/plain" }).end(String(error));
    }
  });
  return new Promise((resolve) => {
    server.listen(0, "127.0.0.1", () => {
      const address = server.address();
      assert.ok(address !== null && typeof address === "object");
      const url = `http://127.0.0.1:${address.port}/`;
      resolve({
        url,
        close: () => new Promise((done) => { server.close(() => done()); }),
      });
    });
  });
}

function text(response, type, body) {
  response.writeHead(200, {
    "content-type": type,
    "content-security-policy": DOCUMENTED_POLICY,
  });
  response.end(body);
}

/** A deterministic shuffle of 0..N-1, the seek order the identity run takes. */
function shuffled(count) {
  const order = Array.from({ length: count }, (_, index) => index);
  let seed = 0x2545f491;
  for (let index = order.length - 1; index > 0; index -= 1) {
    seed = (seed * 1103515245 + 12345) & 0x7fffffff;
    const swap = seed % (index + 1);
    const a = order[index];
    const b = order[swap];
    order[index] = b;
    order[swap] = a;
  }
  return order;
}

/** The probe that records both directions of every worker message. */
const MAIN_THREAD_PROBE = `(() => {
  const seen = [];
  const describe = (value, depth) => {
    if (value instanceof VideoFrame) return "VideoFrame";
    if (value instanceof ImageBitmap) return "ImageBitmap";
    if (value instanceof OffscreenCanvas) return "OffscreenCanvas";
    if (value instanceof ArrayBuffer) return "ArrayBuffer";
    if (ArrayBuffer.isView(value)) return "typed-array";
    if (value === null || typeof value !== "object" || depth > 4) return typeof value;
    const parts = [];
    for (const key of Object.keys(value)) {
      parts.push(key + ":" + describe(value[key], depth + 1));
    }
    return "{" + parts.join(",") + "}";
  };
  const original = Worker.prototype.postMessage;
  Worker.prototype.postMessage = function (message, transfer) {
    seen.push({ direction: "out", what: describe(message, 0), transfer: (transfer ?? []).map((t) => describe(t, 0)) });
    if (message && typeof message === "object" && message.type === "show") {
      window.__showPosts = (window.__showPosts ?? 0) + 1;
    }
    return original.call(this, message, transfer);
  };
  // A separate passive listener observes deliveries without changing the
  // identities or null semantics of application handlers/subscriptions.
  // In particular loader cleanup must compare and remove its actual callback.
  const NativeWorker = Worker;
  const originalAddEventListener = NativeWorker.prototype.addEventListener;
  window.Worker = class extends NativeWorker {
    constructor(...args) {
      super(...args);
      originalAddEventListener.call(this, "message", event => {
        seen.push({ direction: "in", what: describe(event.data, 0) });
      });
    }
  };
  window.__probe = seen;
  return true;
})()`;

async function main() {
  // The composed Part 10 fixtures are checked structurally before anything
  // serves, and their bytes go to ignored temporary evidence storage for
  // root's independent review, never to git.
  const fixtureEvidence = checkComposedFixtures();
  const evidenceDir = process.env.OCELLI_VIDEO_LIBRARY_FIXTURES ?? join(tmpdir(), "ocelli-f241-library-fixtures");
  await mkdir(evidenceDir, { recursive: true });
  const evidenceFiles = [];
  for (const [name, instance] of Object.entries(INSTANCE_VARIANTS)) {
    const path = join(evidenceDir, `${name}-instance.dcm`);
    await writeFile(path, instance.file);
    evidenceFiles.push({ name, path, sha256: payloadHash(instance.file), bytes: instance.file.length });
  }
  await writeFile(join(evidenceDir, "fixtures.json"), JSON.stringify({ ...fixtureEvidence, files: evidenceFiles }, null, 2));
  console.log(`fixtures composed: ${JSON.stringify(evidenceFiles)}`);

  const server = await serve();
  let browser = null;
  const failures = [];
  let checks = 0;
  const check = (name, run) => {
    checks += 1;
    return run().then(
      () => console.log(`ok   ${name}`),
      (error) => {
        failures.push(name);
        console.log(`FAIL ${name}: ${error instanceof Error ? error.message : String(error)}`);
      },
    );
  };
  try {
    browser = await chromium.launch({ channel: "chrome", args: CHROME_ARGS });
    console.log(`chrome ${browser.version()}`);
    const context = await browser.newContext({ viewport: { width: 400, height: 300 } });
    const page = await context.newPage();
    const consoleErrors = [];
    page.on("console", (message) => {
      if (message.type() === "error") {
        consoleErrors.push(message.text().slice(0, 300));
      }
    });
    // The uncaught error row intentionally produces one tagged worker
    // exception. This observer records page-level uncaught exceptions so
    // the run can prove nothing unrelated arrived, never to silence them.
    const pageErrors = [];
    page.on("pageerror", (error) => {
      pageErrors.push(String(error?.message ?? error).slice(0, 300));
    });
    await page.goto(server.url);
    await page.evaluate(MAIN_THREAD_PROBE);

    // The driver: the library API from the built dist, in the page.
    const loadVideoBody = `
      const { loadVideo } = await import("/lib/video.js");
      const stream = await (await fetch("/clip")).arrayBuffer();
      const canvas = document.getElementById("screen");
      const source = await loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        // A distinct mpeg2ModuleUrl makes this source's module fact plain,
        // so D2's MPEG-2 replacement refuses at the shell by lead ruling
        // S4. A load with no mpeg2ModuleUrl leaves the fact unknown and
        // posts the open for the worker's code 3 (S48 review S1), which
        // video.test.ts pins.
        mpeg2ModuleUrl: "/mpeg2/ocelli_wasm.js",
        stream: { uid: "${STREAM_UID}", bitsStored: 8, bytes: stream },
        worker: () => (window.__videoWorker = new Worker("/d2.mjs", { type: "module" })),
      });
      window.__video = source;
      return { samples: source.samples, codec: source.metadata?.codec, container: source.metadata?.container };
    `;

    // The wave A Part 10 composition helpers, page-side and test-only.
    // They fetch a composed instance and open it through the production
    // library's `loadVideo({ instance })`, whose worker carries the real
    // native `video_open_input` route. No helper ever strips a wrapper or
    // opens the payload as a raw stream: the instance bytes are the only
    // input the worker sees.
    const INSTANCE_PAGE_HELPERS = `
      const fetchInstance = async (name) => new Uint8Array(await (await fetch("/instance?name=" + name)).arrayBuffer());
      const openInstance = async (name, canvasId) => {
        const { loadVideo } = await import("/lib/video.js");
        const instance = await fetchInstance(name);
        const canvas = document.getElementById(canvasId);
        const worker = () => (window.__videoWorker = new Worker("/d2.mjs", { type: "module" }));
        const source = await loadVideo({ canvas, moduleUrl: "/wasm/ocelli_wasm.js", instance, worker });
        return source;
      };
    `;

    const waveInstance = async (name, canvasId) => page.evaluate(`(async () => { ${INSTANCE_PAGE_HELPERS}
      const source = await openInstance(${JSON.stringify(name)}, ${JSON.stringify(canvasId)});
      window.__video = source;
      return { samples: source.samples, codec: source.metadata?.codec, container: source.metadata?.container,
        visibleWidth: source.metadata?.visibleWidth, visibleHeight: source.metadata?.visibleHeight,
        codedWidth: source.metadata?.codedWidth, codedHeight: source.metadata?.codedHeight,
        disagreements: source.metadata?.disagreements };
    })()`);

    const waveShuffledIdentity = async (canvasId) => {
      const order = shuffled(FRAMES);
      const misses = [];
      // The witness chain: each shuffled frame is a distinct index, so
      // each publication must be strictly after the previous one. The
      // first frame may legitimately be the already-shown frame 0, a
      // duplicate that reuses its publication, so its advance requirement
      // is the unqualified one.
      let advanceFrom = null;
      for (const index of order) {
        const witness = await waveShowWitnessed(index, canvasId, advanceFrom);
        advanceFrom = witness.snapshot.canvasRevision;
        const identity = await waitforCode(page, index, 30, canvasId);
        if (!identity.ok) {
          misses.push({ index, read: identity.read });
        }
      }
      assert.equal(misses.length, 0, `identity wrong at ${JSON.stringify(misses)}`);
      return order.length;
    };
    const waveDisposal = async () => page.evaluate(`(() => {
      window.__video?.close();
      return true;
    })()`);

    /**
     * The wave A publication witness, one probe for every new instance
     * identity read. It qualifies the physical publication BEFORE any
     * embedded code is read: the producer's own snapshot must name the
     * expected presentedIndex at a canvasRevision that proves a
     * publication for this request (strictly after the pre-request
     * revision when one is given, at least the first publication's
     * otherwise, so a legitimate duplicate same-frame request that reuses
     * its publication still passes), the DOM bitmap must equal the
     * worker's extent and hash, and the bitmap must be opaque. The last
     * stage is load-bearing: a transparent clear reads embedded code 0
     * through a code reader that ignores alpha, and two blank images
     * share one hash, so neither state equality nor code identity can
     * qualify a publication alone. The canvas target extent and a
     * cropped source's visible storage size are distinct: the witness
     * compares the DOM extent to the worker's own snapshot extent only,
     * never to the stream's visible size.
     */
    const waveWitnessProbe = (canvasId, expectedIndex, advanceFrom) => page.evaluate(async ({ canvasId, expectedIndex, advanceFrom }) => {
      const worker = window.__videoWorker;
      const snapshotOnce = () => new Promise((resolve, reject) => {
        const timer = setTimeout(() => reject(new Error("canvas snapshot timed out")), 60_000);
        const listen = event => {
          if (event.data.op === "d2snapshot") { clearTimeout(timer); worker.removeEventListener("message", listen); resolve(event.data); }
        };
        worker.addEventListener("message", listen);
        worker.postMessage({ type: "d2snapshot" });
      });
      // The producer's own state names this frame.
      let snapshot = null;
      for (let attempt = 0; attempt < 40; attempt += 1) {
        snapshot = await snapshotOnce();
        if (snapshot.presentedIndex === expectedIndex) break;
        await new Promise((resolve) => requestAnimationFrame(resolve));
      }
      if (snapshot === null || snapshot.presentedIndex !== expectedIndex) {
        return { ok: false, stage: "presentedIndex", snapshot };
      }
      // A publication for this request exists at the producer.
      const qualified = advanceFrom === null
        ? Number.isFinite(snapshot.canvasRevision) && snapshot.canvasRevision >= 1
        : Number.isFinite(snapshot.canvasRevision) && snapshot.canvasRevision > advanceFrom;
      if (!qualified) {
        return { ok: false, stage: "revision", snapshot, advanceFrom };
      }
      // The DOM bitmap is the worker's publication, same extent and hash.
      let dom = null;
      for (let attempt = 0; attempt < 30; attempt += 1) {
        const canvas = document.getElementById(canvasId);
        const reader = document.createElement("canvas");
        reader.width = canvas.width; reader.height = canvas.height;
        const context = reader.getContext("2d", { willReadFrequently: true });
        context.drawImage(canvas, 0, 0);
        const rgba = context.getImageData(0, 0, reader.width, reader.height).data;
        const digest = await crypto.subtle.digest("SHA-256", rgba);
        const hash = Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, "0")).join("");
        dom = { width: reader.width, height: reader.height, hash, rgba };
        if (dom.width === snapshot.width && dom.height === snapshot.height && dom.hash === snapshot.hash) break;
        await new Promise((resolve) => requestAnimationFrame(resolve));
      }
      if (dom === null || dom.width !== snapshot.width || dom.height !== snapshot.height || dom.hash !== snapshot.hash) {
        return { ok: false, stage: "dom", snapshot,
          dom: dom === null ? null : { width: dom.width, height: dom.height, hash: dom.hash } };
      }
      // The bitmap is physically opaque.
      let opaque = 0;
      const total = dom.width * dom.height;
      for (let pixel = 3; pixel < dom.rgba.length; pixel += 4) { if (dom.rgba[pixel] === 255) opaque += 1; }
      if (opaque !== total) {
        return { ok: false, stage: "opaque", opaque, total, snapshot,
          dom: { width: dom.width, height: dom.height, hash: dom.hash } };
      }
      return { ok: true, snapshot, dom: { width: dom.width, height: dom.height, hash: dom.hash } };
    }, { canvasId, expectedIndex, advanceFrom });

    const waveWitness = async (canvasId, expectedIndex, advanceFrom = null) => {
      const observed = await waveWitnessProbe(canvasId, expectedIndex, advanceFrom);
      assert.equal(observed.ok, true, `publication witness rejected frame ${expectedIndex}: ${JSON.stringify(observed)}`);
      return observed;
    };

    /** One own setFrame outcome, then the witness, then the caller reads identity. */
    const waveShowWitnessed = async (index, canvasId, advanceFrom = null) => {
      const shown = await page.evaluate(`(async () => { await window.__video.setFrame(${index}); return window.__video.shownIndex; })()`);
      assert.equal(shown, index, `setFrame(${index}) settled on ${shown}`);
      return waveWitness(canvasId, index, advanceFrom);
    };

    await check("open through the built module and worker", async () => {
      const loaded = await page.evaluate(`(async () => { ${loadVideoBody} })()`);
      assert.equal(loaded.samples, FRAMES, `sample count ${JSON.stringify(loaded)}`);
      assert.equal(loaded.container, "mp4");
    });

    // The bounded identity wait: read the placeholder's code each animation
    // frame until it names the requested index, and fail after the bound.
    const waitforCode = async (page, expected, maxFrames, elementId = "screen") =>
      page.evaluate(`(async () => {
        const readCode = ${readCodeSource(elementId)};
        for (let attempt = 0; attempt < ${maxFrames}; attempt += 1) {
          const code = readCode();
          if (code === ${expected}) {
            return { ok: true, read: code, attempts: attempt };
          }
          await new Promise((resolve) => requestAnimationFrame(resolve));
        }
        return { ok: false, read: readCode(), attempts: ${maxFrames} };
      })()`);

const readCodeSource = (elementId) => `(() => {
  const readCode = () => {
    const element = document.getElementById(${JSON.stringify(elementId)});
    const size = ${GOLD.pattern.size};
    const block = ${GOLD.pattern.block};
    const levels = ${JSON.stringify(GOLD.pattern.levels)};
    const blocks = ${JSON.stringify(GOLD.pattern.code_blocks)};
    const reader = document.createElement("canvas");
    reader.width = size;
    reader.height = size;
    const context = reader.getContext("2d", { willReadFrequently: true });
    // The element's bitmap may be any device extent; the read scales it
    // into the reader's own size so the block grid is always the pattern's.
    context.drawImage(element, 0, 0, size, size);
    const image = context.getImageData(0, 0, size, size).data;
    let code = 0;
    for (const [column, row] of blocks) {
      let total = 0;
      for (let y = row * block; y < (row + 1) * block; y += 1) {
        for (let x = column * block; x < (column + 1) * block; x += 1) {
          total += image[(y * size + x) * 4];
        }
      }
      const mean = total / (block * block);
      let best = 0;
      let distance = Infinity;
      levels.forEach((level, index) => {
        if (Math.abs(level - mean) < distance) { distance = Math.abs(level - mean); best = index; }
      });
      code = (code << 2) | best;
    }
    return code;
  };
  return readCode;
})()`;


    const observeCanvas = (canvasId, workerName) => page.evaluate(`(async () => {
      const worker = window[${JSON.stringify(workerName)}];
      const snapshot = await new Promise((resolve, reject) => {
        const timer = setTimeout(() => reject(new Error("canvas snapshot timed out")), 60_000);
        const listen = event => {
          if (event.data.op === "d2snapshot") { clearTimeout(timer); worker.removeEventListener("message", listen); resolve(event.data); }
        };
        worker.addEventListener("message", listen);
        worker.postMessage({ type: "d2snapshot" });
      });
      let last = null;
      for (let attempt = 0; attempt < 30; attempt += 1) {
        const canvas = document.getElementById(${JSON.stringify(canvasId)});
        if (canvas.width === snapshot.width && canvas.height === snapshot.height) {
          const reader = document.createElement("canvas"); reader.width = canvas.width; reader.height = canvas.height;
          const ctx = reader.getContext("2d", { willReadFrequently: true }); ctx.drawImage(canvas, 0, 0);
          const rgba = ctx.getImageData(0, 0, reader.width, reader.height).data;
          const digest = await crypto.subtle.digest("SHA-256", rgba);
          const hash = Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, "0")).join("");
          last = { width: reader.width, height: reader.height, hash };
          if (hash === snapshot.hash) return { ok: true, snapshot, dom: last };
        }
        await new Promise(resolve => requestAnimationFrame(resolve));
      }
      return { ok: false, snapshot, dom: last };
    })()`);

    const resizeAndObserve = async (width, height, dpr) => {
      const ack = await page.evaluate(`(async () => {
        const worker = window.__videoWorker;
        const result = new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error("resize acknowledgement timed out")), 60_000);
          const listen = event => {
            if (event.data.type === "presented") { clearTimeout(timer); worker.removeEventListener("message", listen); resolve(event.data); }
          };
          worker.addEventListener("message", listen);
        });
        window.__video.resize(${width}, ${height}, ${dpr});
        return await result;
      })()`);
      const observed = await observeCanvas("screen", "__videoWorker");
      assert.equal(observed.ok, true, `publication did not reach the declared extent: ${JSON.stringify(observed)}`);
      assert.equal(observed.snapshot.canvasRevision, ack.canvasRevision, "the snapshot describes another publication");
      return { ack, ...observed };
    };

    // The declared View is identity without fit. At DPR 1, target (x,y)
    // maps to source (x,y), so the 48-square target is this exact prefix
    // rectangle of the independently identified 64-square frame.
    const compareCrop = (canvasId, baselineName) => page.evaluate(`(async () => {
      const canvas = document.getElementById(${JSON.stringify(canvasId)});
      for (let attempt = 0; attempt < 30; attempt += 1) {
        if (canvas.width === 48 && canvas.height === 48) {
          const reader = document.createElement("canvas"); reader.width = 48; reader.height = 48;
          const ctx = reader.getContext("2d", { willReadFrequently: true }); ctx.drawImage(canvas, 0, 0);
          const rgba = ctx.getImageData(0, 0, 48, 48).data;
          const baseline = window[${JSON.stringify(baselineName)}];
          let differences = 0;
          for (let y = 0; y < 48; y++) for (let x = 0; x < 48; x++) for (let channel = 0; channel < 4; channel++) {
            if (rgba[(y * 48 + x) * 4 + channel] !== baseline[(y * 64 + x) * 4 + channel]) differences++;
          }
          if (differences === 0) return { ok: true, width: 48, height: 48, differences };
        }
        await new Promise(resolve => requestAnimationFrame(resolve));
      }
      return { ok: false, width: canvas.width, height: canvas.height };
    })()`);

    await check("AC11 shuffled seek all N, canvas identity N of N", async () => {
      const order = shuffled(FRAMES);
      const misses = [];
      for (const index of order) {
        const shown = await page.evaluate(`(async () => {
          await window.__video.setFrame(${index});
          return window.__video.shownIndex;
        })()`);
        assert.equal(shown, index, `setFrame(${index}) settled on ${shown}`);
        // The transferred canvas composites in the owning agent's own
        // update-the-rendering steps, not synchronously with the shown
        // message. The wait is on the pixel identity itself: read the
        // placeholder each animation frame until it names the requested
        // index, and fail a bounded wait rather than passing a stale one.
        const identity = await waitforCode(page, index, 30);
        if (!identity.ok) {
          misses.push({ index, read: identity.read });
        }
      }
      assert.equal(misses.length, 0, `identity wrong at ${JSON.stringify(misses)}`);
    });

    await check("a planted wrong expectation cannot pass the identity wait", async () => {
      // Show frame 0, then wait for a code the canvas cannot name. The wait
      // must expire, so a real wrong decode can never hide behind it.
      await page.evaluate(`(async () => {
        await window.__video.setFrame(0);
        return window.__video.shownIndex;
      })()`);
      const planted = await waitforCode(page, (0 + 7) % FRAMES, 6);
      assert.equal(planted.ok, false, `a wrong expectation passed: ${JSON.stringify(planted)}`);
    });

    await check("a repeated request for the shown frame moves nothing", async () => {
      const after = await page.evaluate(`(async () => {
        const before = window.__video.shownIndex;
        await window.__video.setFrame(window.__video.shownIndex);
        return { before, after: window.__video.shownIndex };
      })()`);
      assert.equal(after.after, after.before, "the shown frame moved");
    });

    await check("AC12 decoded planes equal ffmpeg's gold byte for byte, all N frames", async () => {
      const terminal = await page.evaluate(`(async () => {
        const worker = new Worker("/probe.mjs", { type: "module" });
        return await new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error("probe timed out")), 120_000);
          worker.onmessage = (event) => {
            // The open banner is not terminal; the comparison is.
            if (event.data.op === "probePlanes" || event.data.op === "probeFailed") {
              clearTimeout(timer);
              resolve(event.data);
            }
          };
          worker.onerror = (event) => { clearTimeout(timer); reject(new Error("probe: " + event.message)); };
        });
      })()`);
      assert.equal(terminal.op, "probePlanes", `probe: ${JSON.stringify(terminal)}`);
      assert.equal(terminal.ok, true, `plane comparison failed at ${JSON.stringify(terminal)}`);
      assert.equal(terminal.rows, FRAMES, `compared ${terminal.rows} of ${FRAMES} frames`);
    });

    await check("AC26 a planted copyTo rejection closes the frame and frees the slot", async () => {
      const planted = await page.evaluate(`(async () => {
        const worker = new Worker("/planted.mjs", { type: "module" });
        return await new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error("planted probe timed out")), 60_000);
          worker.onmessage = (event) => { clearTimeout(timer); resolve(event.data); };
          worker.onerror = (event) => { clearTimeout(timer); reject(new Error("planted: " + event.message)); };
        });
      })()`);
      assert.equal(planted.ok, true, `planted: ${JSON.stringify(planted)}`);
      // The close is observed in the rejection's own continuation: format
      // null, coded width zero, W3C WebCodecs 9.4.5.
      assert.equal(planted.closed.afterSettle, true, `closed after settle: ${JSON.stringify(planted.closed)}`);
      assert.equal(planted.closed.beforeNextRequest, true, `closed before the next request: ${JSON.stringify(planted.closed)}`);
    });

    await check("AC26 no VideoFrame or ImageBitmap crossed the main thread", async () => {
      const records = await page.evaluate(`(() => window.__probe)()`);
      const text = JSON.stringify(records);
      assert.ok(!text.includes("VideoFrame"), `a VideoFrame crossed: ${text.slice(0, 400)}`);
      assert.ok(!text.includes("ImageBitmap"), `an ImageBitmap crossed: ${text.slice(0, 400)}`);
      for (const record of records) {
        if (record.direction === "out" && record.transfer !== undefined) {
          assert.ok(
            !record.transfer.some((entry) => entry === "typed-array" || entry === "ArrayBuffer"),
            `pixels were transferred: ${JSON.stringify(record)}`,
          );
        }
      }
    });

    await check("D1 the provider retires a held copy for a return to the visible target", async () => {
      const outcome = await page.evaluate(`(async () => {
        const worker = new Worker("/d1.mjs", { type: "module" });
        return await new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error("D1 probe timed out")), 60_000);
          worker.onmessage = (event) => { clearTimeout(timer); resolve(event.data); };
          worker.onerror = (event) => { clearTimeout(timer); reject(new Error("D1: " + event.message)); };
        });
      })()`);
      assert.equal(outcome.ok, true, `D1: ${JSON.stringify(outcome)}`);
      assert.equal(outcome.refused3, 0, `the held show must refuse, got ${outcome.refused3}`);
      // The stable Superseded code, 16, names the retirement; the
      // sentence is the bridge's own words and is not matched by prose.
      assert.equal(outcome.supersededCode, 16, `the retirement's code: ${JSON.stringify(outcome)}`);
      // A re-show of the dropped target finds nothing to re-emit: the
      // late copy was consumed but never committed, so the held frame
      // never moved to 3.
      assert.equal(outcome.again3, 0, `the late copy committed after all: ${JSON.stringify(outcome)}`);
    });

    await check("D10 a synchronous copyTo throw closes the frame and the next show succeeds", async () => {
      const planted = await page.evaluate(`(async () => {
        const worker = new Worker("/planted.mjs?mode=throw", { type: "module" });
        return await new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error("throw probe timed out")), 60_000);
          worker.onmessage = (event) => { clearTimeout(timer); resolve(event.data); };
          worker.onerror = (event) => { clearTimeout(timer); reject(new Error("throw: " + event.message)); };
        });
      })()`);
      assert.equal(planted.ok, true, `synchronous throw: ${JSON.stringify(planted)}`);
      assert.equal(planted.first, 0, "the thrown invocation refuses the show by name");
      assert.equal(planted.second, 1, "the next show succeeds on the freed slot");
      assert.equal(planted.closed.afterSettle, true, `closed after settle: ${JSON.stringify(planted.closed)}`);
      assert.equal(planted.closed.beforeNextRequest, true, `closed before the next request: ${JSON.stringify(planted.closed)}`);
    });

    await check("D2 a replacement clears the shown claim, so the same index decodes again", async () => {
      const outcome = await page.evaluate(`(async () => {
        const source = window.__video;
        await source.open({ uid: "${STREAM_UID}", bitsStored: 8, bytes: await (await fetch("/clip")).arrayBuffer() });
        // The discriminator: the replacement must clear the claim, where
        // the unamended shell kept the previous source's index and
        // swallowed the same-index request as a duplicate.
        const claimAfterReopen = source.shownIndex;
        await source.setFrame(5);
        return { claimAfterReopen, shown: source.shownIndex, samples: source.samples };
      })()`);
      assert.equal(outcome.claimAfterReopen, null, `the replacement kept a shown claim: ${JSON.stringify(outcome)}`);
      assert.equal(outcome.shown, 5, `the same index did not show again: ${JSON.stringify(outcome)}`);
      assert.equal(outcome.samples, FRAMES);
      const identity = await waitforCode(page, 5, 30);
      assert.equal(identity.ok, true, `identity after replacement: ${JSON.stringify(identity)}`);
    });

    await check("D2 a refused replacement keeps the accepted source", async () => {
      const outcome = await page.evaluate(`(async () => {
        const source = window.__video;
        const refusedAt = source.shownIndex;
        let refused = null;
        try {
          await source.open({ uid: "1.2.840.10008.1.2.4.100", bitsStored: 8, bytes: await (await fetch("/clip")).arrayBuffer() });
        } catch (error) {
          refused = { name: error.name, control: error.control, message: String(error.message ?? error) };
        }
        return { refusedAt, refused, samples: source.samples, stillShown: source.shownIndex };
      })()`);
      // Lead ruling S4: an MPEG-2 stream on a source known to run the plain
      // module, the load above, refuses at the shell before the post as a
      // VideoControlRefused naming mpeg2ModuleUrl, not as the worker's own
      // code 3.
      assert.equal(outcome.refused?.name, "VideoControlRefused", `the replacement refused: ${JSON.stringify(outcome)}`);
      assert.equal(outcome.refused?.control, "mpeg2ModuleUrl", `the replacement's control: ${JSON.stringify(outcome)}`);
      assert.equal(
        outcome.refused?.message,
        "an MPEG-2 stream needs the built MPEG-2 module's URL",
        `the replacement's message: ${JSON.stringify(outcome)}`,
      );
      assert.equal(outcome.samples, FRAMES, "the accepted metadata was replaced");
      assert.equal(outcome.stillShown, 5, "the accepted source lost its shown frame");
      await page.evaluate(`(async () => { await window.__video.setFrame(5); return window.__video.shownIndex; })()`);
      const identity = await waitforCode(page, 5, 30);
      assert.equal(identity.ok, true, `the accepted source no longer presents: ${JSON.stringify(identity)}`);
    });

    // F-242 review pass 2 S2, the slice C glue's own browser case, made
    // absolute by review pass 3 S1: the mpeg2 module decodes in the
    // worker's Rust session, so a shuffled show of every sample must
    // commit under its own index. Two assertions carry that. The
    // sequential pass records each index's canvas digest, and the
    // digests must be pairwise distinct, so the probe's unchanged exit
    // can never name one index's picture for another. The shuffled pass
    // then reads the embedded sixteen-bit marker off the canvas the same
    // way the H.264 standing identity cases read it, and every shown
    // index must read back as its own code: an absolute anchor from the
    // fixture's own pixels, not from this build's sequential pass, so a
    // glue change that decodes a consistent wrong index goes red here.
    await check("F-242 S2 the mpeg2 module shows every shuffled index its own embedded picture", async () => {
      const order = shuffled(MPEG2_FRAMES);
      const outcome = await page.evaluate(`(async () => {
        const canvas = document.createElement("canvas");
        canvas.width = 64;
        canvas.height = 64;
        canvas.id = "mpeg2canvas";
        document.body.appendChild(canvas);
        const readCode = ${readCodeSource("mpeg2canvas")};
        const digest = () => {
          const reader = document.createElement("canvas");
          reader.width = 64;
          reader.height = 64;
          const context = reader.getContext("2d", { willReadFrequently: true });
          context.drawImage(canvas, 0, 0);
          const image = context.getImageData(0, 0, 64, 64).data;
          let hash = 2166136261;
          for (let at = 0; at < image.length; at += 16) {
            hash = Math.imul(hash ^ image[at], 16777619) >>> 0;
          }
          return hash;
        };
        // The transferred canvas composites the worker's commit in the
        // owning agent's own update-the-rendering steps, and the
        // animation-frame callbacks of an update run before that update's
        // own compositing, so two consecutive equal digest reads can both
        // predate the frame a show just committed and settle on the
        // previous picture. Each read anchors on a change instead: the
        // digest the canvas holds when the show's promise settles, then a
        // bounded wait for the canvas to leave that digest, and the
        // changed digest is the show's picture. The worker writes one
        // committed frame per show and nothing else writes this canvas, so
        // the first observed change is that show's own compositing. A show
        // whose picture equals the digest the canvas already holds never
        // leaves it, and the digest read then names that picture's own
        // bytes, so the unchanged exit names the show's picture too.
        const shownDigest = async () => {
          const before = digest();
          for (let attempt = 0; attempt < 30; attempt += 1) {
            await new Promise((resolve) => requestAnimationFrame(resolve));
            const current = digest();
            if (current !== before) return current;
          }
          return before;
        };
        // The embedded marker, waited for the way the H.264 standing
        // identity cases wait: the same compositing delay applies, so the
        // read loops over animation frames until the canvas carries the
        // expected code, and a timeout returns the last read for the case
        // to refuse by name.
        const shownCode = async (expected) => {
          for (let attempt = 0; attempt < 30; attempt += 1) {
            const code = readCode();
            if (code === expected) return code;
            await new Promise((resolve) => requestAnimationFrame(resolve));
          }
          return readCode();
        };
        try {
          const bytes = await (await fetch("/mpeg2clip")).arrayBuffer();
          const { loadVideo } = await import("/lib/video.js");
          const source = await loadVideo({
            canvas,
            moduleUrl: "/wasm/ocelli_wasm.js",
            mpeg2ModuleUrl: "/mpeg2/ocelli_wasm.js",
            stream: { uid: "${MPEG2_STREAM_UID}", bitsStored: 8, bytes },
          });
          if (source.samples !== ${MPEG2_FRAMES}) return { ok: false, stage: "metadata", samples: source.samples };
          const sequential = Array.from({ length: source.samples }, (_, index) => index);
          const digests = [];
          for (const index of sequential) {
            await source.setFrame(index);
            if (source.shownIndex !== index) return { ok: false, stage: "sequential", index, shown: source.shownIndex };
            digests[index] = await shownDigest();
          }
          // Review pass 3 S1: the reference digests must be pairwise
          // distinct, so a show that never composites cannot pass as its
          // neighbour, whatever the fixture or the shuffle seed becomes.
          if (new Set(digests).size !== digests.length) {
            return { ok: false, stage: "distinct", size: new Set(digests).size, of: digests.length };
          }
          for (const index of ${JSON.stringify(order)}) {
            await source.setFrame(index);
            if (source.shownIndex !== index) return { ok: false, stage: "shuffled", index, shown: source.shownIndex };
            const shown = await shownDigest();
            if (shown !== digests[index]) return { ok: false, stage: "identity", index, shown, expected: digests[index] };
            // The absolute check: the shown index's own embedded code,
            // read from the canvas against the fixture's marker.
            const code = await shownCode(index);
            if (code !== index) return { ok: false, stage: "embedded", index, code };
          }
          return { ok: true, samples: source.samples };
        } catch (error) {
          return { ok: false, stage: "boot", message: String(error?.message ?? error) };
        }
      })()`);
      assert.equal(outcome.ok, true, `the mpeg2 module's shuffled shows: ${JSON.stringify(outcome)}`);
    });

    // Slice D step 7f: the mpeg2 module plays a MONOCHROME2 instance, the
    // same marker clip composed with Samples Per Pixel 1 and Photometric
    // Interpretation MONOCHROME2 under the MPEG-2 syntax. The worker lands
    // the decoded Y plane one exact f32 per pixel, the canvas draws it
    // through the session's monochrome chain, and a full window displays
    // the stored values, so the embedded marker reads back per shuffled
    // index the same way the colour S2 case reads it. The metadata names
    // MONOCHROME2, so the case pins the shell's optional field too.
    await check("F-242 7f the mpeg2 module plays a MONOCHROME2 instance, embedded identity per shuffled index", async () => {
      const order = shuffled(MPEG2_FRAMES);
      const outcome = await page.evaluate(`(async () => {
        const canvas = document.createElement("canvas");
        canvas.width = 64;
        canvas.height = 64;
        canvas.id = "monocanvas";
        document.body.appendChild(canvas);
        const readCode = ${readCodeSource("monocanvas")};
        const digest = () => {
          const reader = document.createElement("canvas");
          reader.width = 64;
          reader.height = 64;
          const context = reader.getContext("2d", { willReadFrequently: true });
          context.drawImage(canvas, 0, 0);
          const image = context.getImageData(0, 0, 64, 64).data;
          let hash = 2166136261;
          for (let at = 0; at < image.length; at += 16) {
            hash = Math.imul(hash ^ image[at], 16777619) >>> 0;
          }
          return hash;
        };
        // The same change-anchored waits the S2 case keeps: the digest the
        // canvas holds when the show's promise settles, then a bounded wait
        // for the canvas to leave that digest, then the code read. A show
        // whose picture equals the digest the canvas already holds never
        // leaves it, and the reads then name that picture's own bytes.
        const shownCode = async (expected) => {
          const before = digest();
          for (let attempt = 0; attempt < 30; attempt += 1) {
            await new Promise((resolve) => requestAnimationFrame(resolve));
            if (digest() !== before) break;
          }
          for (let attempt = 0; attempt < 30; attempt += 1) {
            const code = readCode();
            if (code === expected) return code;
            await new Promise((resolve) => requestAnimationFrame(resolve));
          }
          return readCode();
        };
        try {
          const bytes = new Uint8Array(await (await fetch("/instance?name=monochrome2")).arrayBuffer());
          const { loadVideo } = await import("/lib/video.js");
          // Q3's named refusal, proven on its own canvas: for an INSTANCE
          // input the shell cannot know the content is MPEG-2 before the
          // worker parses it, so the plain module refuses it by name and
          // the caller must open the instance with the MPEG-2 build as its
          // moduleUrl. mpeg2ModuleUrl selection applies only to the stream
          // variant, so it plays no part here.
          const probe = document.createElement("canvas");
          probe.width = 64;
          probe.height = 64;
          document.body.appendChild(probe);
          let refusal = null;
          try {
            await loadVideo({ canvas: probe, moduleUrl: "/wasm/ocelli_wasm.js", instance: bytes });
          } catch (error) {
            refusal = String(error?.message ?? error);
          }
          if (refusal !== "MPEG-2 video is not decoded in this build, reopen the stream with the MPEG-2 module") {
            return { ok: false, stage: "refusal", refusal };
          }
          const source = await loadVideo({
            canvas,
            moduleUrl: "/mpeg2/ocelli_wasm.js",
            instance: bytes,
          });
          if (source.samples !== ${MPEG2_FRAMES}) return { ok: false, stage: "metadata", samples: source.samples };
          if (source.metadata?.photometric !== "MONOCHROME2") {
            return { ok: false, stage: "photometric", photometric: source.metadata?.photometric };
          }
          // The full window displays the stored values, so the marker's
          // studio levels read back as themselves through the mono route.
          await source.setPresentation({ window: { centre: 128, width: 256 } });
          for (const index of ${JSON.stringify(order)}) {
            await source.setFrame(index);
            if (source.shownIndex !== index) return { ok: false, stage: "shuffled", index, shown: source.shownIndex };
            const code = await shownCode(index);
            if (code !== index) return { ok: false, stage: "embedded", index, code };
          }
          return { ok: true, samples: source.samples };
        } catch (error) {
          return { ok: false, stage: "boot", message: String(error?.message ?? error) };
        }
      })()`);
      assert.equal(outcome.ok, true, `the mpeg2 module's MONOCHROME2 instance: ${JSON.stringify(outcome)}`);
    });

    await check("D7 a changed resize republishes the remembered route at DPR2", async () => {
      await page.evaluate(`(async () => { await window.__video.setFrame(5); })()`);
      const identityBefore = await waitforCode(page, 5, 30);
      assert.equal(identityBefore.ok, true);
      await page.evaluate(`(() => {
        const canvas = document.getElementById("screen");
        const reader = document.createElement("canvas"); reader.width = 64; reader.height = 64;
        const ctx = reader.getContext("2d", { willReadFrequently: true }); ctx.drawImage(canvas, 0, 0);
        window.__d7fullFrame = Array.from(ctx.getImageData(0, 0, 64, 64).data);
      })()`);
      const result = await resizeAndObserve(64, 64, 2);
      assert.equal(result.ack.ok, true); assert.equal(result.ack.changed, true);
      assert.equal(result.snapshot.width, 128); assert.equal(result.snapshot.height, 128);
    });

    await check("D7 an unchanged resize keeps the identified publication", async () => {
      const before = await observeCanvas("screen", "__videoWorker");
      const result = await resizeAndObserve(64, 64, 2);
      assert.equal(result.ack.changed, false);
      assert.equal(result.snapshot.canvasRevision, before.snapshot.canvasRevision);
      assert.equal(result.dom.hash, before.dom.hash);
    });

    await check("D7 DPR1 resize preserves the identity-view top-left crop", async () => {
      const result = await resizeAndObserve(48, 48, 1);
      assert.equal(result.ack.ok, true); assert.equal(result.ack.changed, true);
      assert.equal(result.snapshot.width, 48); assert.equal(result.snapshot.height, 48);
      const crop = await compareCrop("screen", "__d7fullFrame");
      assert.equal(crop.ok, true, `identity-view crop mismatch: ${JSON.stringify(crop)}`);
    });

    await check("D7 a refused resize retains that exact crop publication", async () => {
      const before = await observeCanvas("screen", "__videoWorker");
      const result = await resizeAndObserve(48, 48, 0);
      assert.equal(result.ack.ok, false); assert.equal(result.ack.changed, false);
      assert.equal(result.snapshot.canvasRevision, before.snapshot.canvasRevision);
      assert.equal(result.dom.hash, before.dom.hash);
      const crop = await compareCrop("screen", "__d7fullFrame");
      assert.equal(crop.ok, true);
    });

    await check("D7 a failed republish blit retries through the next publish", async () => {
      const outcome = await page.evaluate(`(async () => {
        const canvas = document.createElement("canvas");
        canvas.width = ${GOLD.pattern.size};
        canvas.height = ${GOLD.pattern.size};
        document.body.appendChild(canvas);
        const offscreen = canvas.transferControlToOffscreen();
        const worker = new Worker("/d7.mjs", { type: "module" });
        // Every intermediate post is recorded, so a silent hang names the
        // stage it stopped at instead of reading as a bare timeout.
        const trail = [];
        worker.onmessage = (event) => {
          if (event.data.op === "d7boot") { trail.push("boot"); return; }
          if (event.data.op === "d7stage") { trail.push(event.data.stage); return; }
          trail.push("terminal");
          return event.data;
        };
        const terminal = new Promise((resolve) => {
          worker.addEventListener("message", function onTerminal(event) {
            if (event.data.op === "d7") {
              worker.removeEventListener("message", onTerminal);
              resolve(event.data);
            }
          });
        });
        worker.postMessage({ type: "bind", canvas: offscreen }, [offscreen]);
        const settled = await Promise.race([
          terminal.then((data) => ({ kind: "terminal", data })),
          new Promise((resolve) => setTimeout(() => resolve({ kind: "timeout", trail }), 60_000)),
        ]);
        if (settled.kind === "timeout") {
          return { op: "d7", ok: false, error: "D7 probe timed out", trail };
        }
        return settled.data;
      })()`);
      assert.equal(outcome.ok, true, `D7 probe: ${JSON.stringify(outcome)}`);
      // The planted branch ran positively, before any refusal is scored.
      assert.equal(outcome.plantedRan, true, `the planted blit branch did not run: ${JSON.stringify(outcome)}`);
      assert.equal(outcome.patchedCalls, 2, `blit calls through the patch: ${JSON.stringify(outcome)}`);
      assert.equal(outcome.changed, 1, `the resize did not report a changed bitmap: ${JSON.stringify(outcome)}`);
      // The product maps a non-string thrown value to its own sentence,
      // so the named refusal is the conversion's, not the Error's text.
      assert.equal(outcome.republishError, "canvas blit failed", `the named refusal: ${JSON.stringify(outcome)}`);
      assert.equal(outcome.afterFailedBlit[3], 0, `the failed blit published something: ${JSON.stringify(outcome)}`);
      assert.equal(outcome.afterRetry[3], 255, `the retry did not restore the frame: ${JSON.stringify(outcome)}`);
    });

    await check("D2 the public same-frame request retries a failed resize publication", async () => {
      // The real VideoSource on the built production worker's own script,
      // with one planted blit failure in the worker's own realm. The
      // failed changed publication must invalidate the accepted claim so
      // the identical public request is issued and recovers the canvas.
      const loaded = await page.evaluate(`(async () => {
        const { loadVideo } = await import("/lib/video.js");
        const stream = await (await fetch("/clip")).arrayBuffer();
        const canvas = document.createElement("canvas");
        canvas.id = "d2canvas";
        canvas.width = ${GOLD.pattern.size};
        canvas.height = ${GOLD.pattern.size};
        document.body.appendChild(canvas);
        let worker = null;
        const source = await loadVideo({
          canvas,
          moduleUrl: "/wasm/ocelli_wasm.js",
          stream: { uid: "${STREAM_UID}", bitsStored: 8, bytes: stream },
          worker: () => (worker = new Worker("/d2.mjs", { type: "module" })),
        });
        window.__d2video = source;
        window.__d2worker = worker;
        window.__d2events = [];
        source.onFrame((event) => window.__d2events.push(event.index));
        await source.setFrame(5);
        return { shown: source.shownIndex };
      })()`);
      assert.equal(loaded.shown, 5, `the D2 source did not show: ${JSON.stringify(loaded)}`);
      const identityBefore = await waitforCode(page, 5, 30, "d2canvas");
      assert.equal(identityBefore.ok, true, `identity before the failure: ${JSON.stringify(identityBefore)}`);
      const failed = await page.evaluate(`(async () => {
        const source = window.__d2video;
        window.__d2worker.postMessage({ type: "d2arm" });
        source.resize(${GOLD.pattern.size}, ${GOLD.pattern.size}, 2);
        // The production handler's failed republish settles inside the
        // acknowledgement, which the shell consumes before this returns.
        await new Promise((resolve) => setTimeout(resolve, 200));
        // The element's control was transferred, so the page reads its
        // bitmap through drawImage into a reader, never getContext.
        const reader = document.createElement("canvas");
        reader.width = 2 * ${GOLD.pattern.size};
        reader.height = 2 * ${GOLD.pattern.size};
        const context = reader.getContext("2d", { willReadFrequently: true });
        context.drawImage(document.getElementById("d2canvas"), 0, 0);
        return { blank: context.getImageData(0, 0, 1, 1).data[3] };
      })()`);
      assert.equal(failed.blank, 0, `the failed publication left pixels: ${JSON.stringify(failed)}`);
      const retried = await page.evaluate(`(async () => {
        const source = window.__d2video;
        const postsBefore = window.__showPosts ?? 0;
        await source.setFrame(5);
        const postsAfter = window.__showPosts ?? 0;
        return { postsBefore, postsAfter, retried: postsAfter === postsBefore + 1 };
      })()`);
      assert.equal(retried.retried, true, `the identical request was swallowed: ${JSON.stringify(retried)}`);
      const identityAfter = await waitforCode(page, 5, 30, "d2canvas");
      assert.equal(identityAfter.ok, true, `the recovery did not present: ${JSON.stringify(identityAfter)}`);
      const recovered = await page.evaluate(`(() => {
        const reader = document.createElement("canvas");
        reader.width = 2 * ${GOLD.pattern.size};
        reader.height = 2 * ${GOLD.pattern.size};
        const context = reader.getContext("2d", { willReadFrequently: true });
        context.drawImage(document.getElementById("d2canvas"), 0, 0);
        return { alpha: context.getImageData(0, 0, 1, 1).data[3], events: window.__d2events.slice() };
      })()`);
      assert.equal(recovered.alpha, 255, `the recovered canvas is blank: ${JSON.stringify(recovered)}`);
      assert.ok(recovered.events.includes(5), `no frame event for the recovery: ${JSON.stringify(recovered)}`);
    });

    await check("D1 a resize does not retire a held frame choice through the real provider", async () => {
      // The real VideoSource on the built production worker's own script,
      // with frame 5's actual copy held in flight across an unchanged
      // resize. The resize selects no sample: the held choice's own
      // success must establish the index, the claim and the callbacks,
      // with the canvas at frame 5's identity.
      const loaded = await page.evaluate(`(async () => {
        const { loadVideo } = await import("/lib/video.js");
        const stream = await (await fetch("/clip")).arrayBuffer();
        const canvas = document.createElement("canvas");
        canvas.id = "d1canvas";
        canvas.width = ${GOLD.pattern.size};
        canvas.height = ${GOLD.pattern.size};
        document.body.appendChild(canvas);
        let worker = null;
        const source = await loadVideo({
          canvas,
          moduleUrl: "/wasm/ocelli_wasm.js",
          stream: { uid: "${STREAM_UID}", bitsStored: 8, bytes: stream },
          worker: () => (worker = new Worker("/d1hold.mjs", { type: "module" })),
        });
        window.__d1video = source;
        window.__d1worker = worker;
        window.__d1events = [];
        window.__d1acks = [];
        window.__d1held = false;
        source.onFrame((event) => window.__d1events.push(event.index));
        worker.addEventListener("message", (event) => {
          if (event.data?.type === "d1ack") { window.__d1acks.push(event.data.ack); }
          if (event.data?.type === "d1held") { window.__d1held = true; }
        });
        await source.setFrame(0);
        return { shown: source.shownIndex };
      })()`);
      assert.equal(loaded.shown, 0, `the D1 source did not show frame 0: ${JSON.stringify(loaded)}`);
      const identity0 = await waitforCode(page, 0, 30, "d1canvas");
      assert.equal(identity0.ok, true, `frame 0 identity: ${JSON.stringify(identity0)}`);
      await page.evaluate(`(async () => {
        window.__d1worker.postMessage({ type: "d1arm" });
        window.__d1pending = window.__d1video.setFrame(5);
        for (let attempt = 0; attempt < 200 && !window.__d1held; attempt += 1) {
          await new Promise((resolve) => setTimeout(resolve, 25));
        }
        if (!window.__d1held) { throw new Error("frame 5's copy never reached the hold"); }
      })()`);
      // The unchanged resize: the same CSS box and ratio, so the private
      // acknowledgement is changed false and retires nothing.
      await page.evaluate(`(() => {
        window.__d1video.resize(${GOLD.pattern.size}, ${GOLD.pattern.size}, 1);
        return true;
      })()`);
      await page.evaluate(`(() => new Promise((resolve) => setTimeout(resolve, 200)))()`);
      const outcome = await page.evaluate(`(async () => {
        window.__d1worker.postMessage({ type: "d1release" });
        await window.__d1pending;
        return { shown: window.__d1video.shownIndex, events: window.__d1events.slice() };
      })()`);
      assert.equal(outcome.shown, 5, `the held choice's own success did not claim: ${JSON.stringify(outcome)}`);
      assert.deepEqual(outcome.events, [0, 5], `callbacks: ${JSON.stringify(outcome)}`);
      const identity5 = await waitforCode(page, 5, 30, "d1canvas");
      assert.equal(identity5.ok, true, `canvas identity after the release: ${JSON.stringify(identity5)}`);
      const acks = await page.evaluate(`(() => window.__d1acks.slice())()`);
      const unchanged = acks.find((ack) => ack.changed === false);
      assert.ok(unchanged, `no unchanged acknowledgement observed: ${JSON.stringify(acks)}`);
      assert.equal(unchanged.ok, true, `the unchanged resize refused: ${JSON.stringify(unchanged)}`);
    });

    await check("D1 the changed-extent held copy keeps its outcome and exact identity-view crop", async () => {
      // The same real sequence with a genuinely changed extent. The
      // resize's own private acknowledgement is recorded with its named
      // refusal, and the held choice's own success resolves and claims.
      // Geometry is now independently qualified: the unchanged identity
      // view crops 64 by 64 to its top-left 48 by 48 at DPR 1.
      const loaded = await page.evaluate(`(async () => {
        const { loadVideo } = await import("/lib/video.js");
        const stream = await (await fetch("/clip")).arrayBuffer();
        const canvas = document.createElement("canvas");
        canvas.id = "d1bcanvas";
        canvas.width = ${GOLD.pattern.size};
        canvas.height = ${GOLD.pattern.size};
        document.body.appendChild(canvas);
        let worker = null;
        const source = await loadVideo({
          canvas,
          moduleUrl: "/wasm/ocelli_wasm.js",
          stream: { uid: "${STREAM_UID}", bitsStored: 8, bytes: stream },
          worker: () => (worker = new Worker("/d1hold.mjs", { type: "module" })),
        });
        window.__d1bvideo = source;
        window.__d1bworker = worker;
        window.__d1bevents = [];
        window.__d1backs = [];
        window.__d1bheld = false;
        source.onFrame((event) => window.__d1bevents.push(event.index));
        worker.addEventListener("message", (event) => {
          if (event.data?.type === "d1ack") { window.__d1backs.push(event.data.ack); }
          if (event.data?.type === "d1held") { window.__d1bheld = true; }
        });
        await source.setFrame(0);
        return { shown: source.shownIndex };
      })()`);
      assert.equal(loaded.shown, 0, `the changed source did not show frame 0: ${JSON.stringify(loaded)}`);
      const identity0 = await waitforCode(page, 0, 30, "d1bcanvas");
      assert.equal(identity0.ok, true, `changed frame 0 identity: ${JSON.stringify(identity0)}`);
      await page.evaluate(`(async () => {
        window.__d1bworker.postMessage({ type: "d1arm" });
        window.__d1bpending = window.__d1bvideo.setFrame(5);
        for (let attempt = 0; attempt < 200 && !window.__d1bheld; attempt += 1) {
          await new Promise((resolve) => setTimeout(resolve, 25));
        }
        if (!window.__d1bheld) { throw new Error("frame 5's copy never reached the hold"); }
      })()`);
      // Three quarters of the fixture size: a genuinely changed extent.
      await page.evaluate(`(() => {
        window.__d1bvideo.resize(${Math.round(GOLD.pattern.size * 0.75)}, ${Math.round(GOLD.pattern.size * 0.75)}, 1);
        return true;
      })()`);
      await page.evaluate(`(() => new Promise((resolve) => setTimeout(resolve, 200)))()`);
      const outcome = await page.evaluate(`(async () => {
        window.__d1bworker.postMessage({ type: "d1release" });
        await window.__d1bpending;
        return { shown: window.__d1bvideo.shownIndex, events: window.__d1bevents.slice() };
      })()`);
      assert.equal(outcome.shown, 5, `the changed held choice did not claim: ${JSON.stringify(outcome)}`);
      assert.deepEqual(outcome.events, [0, 5], `changed callbacks: ${JSON.stringify(outcome)}`);
      const acks = await page.evaluate(`(() => window.__d1backs.slice())()`);
      const changed = acks.find((ack) => ack.changed === true);
      assert.ok(changed, `no changed acknowledgement observed: ${JSON.stringify(acks)}`);
      console.log(`D1 changed-extent acknowledgement retained as evidence: ${JSON.stringify(changed)}`);
      const crop = await compareCrop("d1bcanvas", "__d7fullFrame");
      assert.equal(crop.ok, true, `changed held-copy crop: ${JSON.stringify(crop)}`);
    });


    const createCausalSource = id => page.evaluate(`(async () => {
      const { loadVideo } = await import("/lib/video.js");
      const canvas = document.createElement("canvas"); canvas.id = ${JSON.stringify(id)};
      canvas.width = 64; canvas.height = 64; document.body.appendChild(canvas);
      const worker = new Worker("/d1hold.mjs", { type: "module" });
      let posts = 0; const originalPost = worker.postMessage.bind(worker);
      worker.postMessage = (message, transfer) => { if (message.type === "show") posts++; return originalPost(message, transfer); };
      const once = type => new Promise((resolve, reject) => {
        const timer = setTimeout(() => reject(new Error("causal control timed out: " + type)), 60_000);
        const listen = event => { if (event.data.type === type) { clearTimeout(timer); worker.removeEventListener("message", listen); resolve(event.data); } };
        worker.addEventListener("message", listen);
      });
      const control = async (type, reply) => { const result = once(reply); worker.postMessage({ type }); return await result; };
      const source = await loadVideo({ canvas, moduleUrl: "/wasm/ocelli_wasm.js",
        stream: { uid: "${STREAM_UID}", bitsStored: 8, bytes: await (await fetch("/clip")).arrayBuffer() }, worker: () => worker });
      const frames = []; source.onFrame(event => frames.push(event.index));
      window.__causalWorker = worker;
      window.__causal = { source, worker, once, control, frames, get posts() { return posts; } };
      await source.setFrame(0);
    })()`);

    await check("publication order keeps a newer frame after a retained older resize failure", async () => {
      await createCausalSource("causalForward");
      const before = await page.evaluate(`(async () => {
        const c = window.__causal;
        await c.control("d1arm", "d1armed");
        const held = c.once("d1held"); c.pending = c.source.setFrame(5); await held;
        await c.control("d1holdPresented", "d1presentedArmed");
        const result = c.once("d1presentedHeld"); c.source.resize(48, 48, 1); c.resize = (await result).ack;
        c.worker.postMessage({ type: "d1release" }); await c.pending;
        return { shown: c.source.shownIndex, frames: c.frames.slice(), posts: c.posts, resize: c.resize };
      })()`);
      assert.equal(before.resize.ok, false); assert.equal(before.resize.changed, true);
      assert.equal(before.shown, 5); assert.deepEqual(before.frames, [0, 5]);
      const crop = await compareCrop("causalForward", "__d7fullFrame");
      assert.equal(crop.ok, true, `accepted newer crop: ${JSON.stringify(crop)}`);
      const after = await page.evaluate(`(async () => {
        const c = window.__causal; const reply = c.once("presented");
        c.worker.postMessage({ type: "d1forwardPresented" }); await reply;
        await c.source.setFrame(5);
        const result = { shown: c.source.shownIndex, frames: c.frames.slice(), posts: c.posts };
        c.source.close(); c.worker.terminate(); return result;
      })()`);
      assert.equal(after.posts, before.posts, "the old failure invalidated a newer accepted publication");
      assert.deepEqual(after.frames, [0, 5]); assert.equal(after.shown, 5);
    });

    await check("publication order preserves a real later clear despite a retained show response", async () => {
      await createCausalSource("causalInverse");
      const publication = await page.evaluate(`(async () => {
        const c = window.__causal; await c.control("d1holdShown", "d1shownArmed");
        const held = c.once("d1shownHeld"); c.pending = c.source.setFrame(5); return (await held).shown;
      })()`);
      const identity = await waitforCode(page, 5, 30, "causalInverse");
      assert.equal(identity.ok, true, "the held response must describe an actual earlier publication");
      const cleared = await page.evaluate(`(async () => {
        const c = window.__causal; await c.control("d1failBlit", "d1blitArmed");
        const planted = c.once("d1blitFailed"), result = c.once("presented");
        c.source.resize(48, 48, 1); await planted; return await result;
      })()`);
      assert.equal(cleared.ok, false); assert.equal(cleared.changed, true);
      assert.ok(cleared.canvasRevision > publication.canvasRevision, "the clear must causally follow that publication");
      assert.equal(cleared.presentedIndex, null);
      const recovered = await page.evaluate(`(async () => {
        const c = window.__causal; c.worker.postMessage({ type: "d1forwardShown" });
        await c.pending; const before = c.posts;
        await c.source.setFrame(5); const after = c.posts; await c.source.setFrame(5);
        return { before, after, duplicate: c.posts, shown: c.source.shownIndex, frames: c.frames.slice() };
      })()`);
      assert.equal(recovered.after, recovered.before + 1, "the later clear was wrongly restored by an old success");
      assert.equal(recovered.duplicate, recovered.after, "recovery must publish exactly once");
      assert.deepEqual(recovered.frames, [0, 5, 5]); assert.equal(recovered.shown, 5);
      const crop = await compareCrop("causalInverse", "__d7fullFrame");
      assert.equal(crop.ok, true, `recovery crop: ${JSON.stringify(crop)}`);
      await page.evaluate(`(() => { window.__causal.source.close(); window.__causal.worker.terminate(); })()`);
    });

    await check("held recovery restores committed samples after a refused seek and resize", async () => {
      await createCausalSource("heldRecovery");
      const result = await page.evaluate(`(async () => {
        const c = window.__causal;
        await c.control("d1reject", "d1rejectArmed");
        let refusal; try { await c.source.setFrame(5); } catch (error) { refusal = error.code; }
        await c.source.setFrame(0); // Accepted bitmap remains valid before a clear.
        const changed = c.once("presented"); c.source.resize(128, 128, 1); const clear = await changed;
        const original = c.once("presented"); c.source.resize(64, 64, 1); await original;
        await c.source.setFrame(0);
        const count = await c.control("d1counts", "d1counts");
        await c.source.setFrame(0);
        const duplicate = await c.control("d1counts", "d1counts");
        return { refusal, clear, copies: count.copies, duplicate: duplicate.copies,
          frames: c.frames.slice(), shown: c.source.shownIndex };
      })()`);
      assert.equal(result.refusal, 9); assert.equal(result.clear.ok, false);
      assert.equal(result.clear.presentedIndex, null);
      assert.equal(result.shown, 0); assert.deepEqual(result.frames, [0, 0]);
      assert.equal(result.duplicate, result.copies, "intact duplicate must not decode");
      const actual = await observeCanvas("heldRecovery", "__causalWorker");
      assert.equal(actual.ok, true, JSON.stringify(actual));
      assert.equal(actual.snapshot.presentedIndex, 0);
      assert.equal(actual.snapshot.width, 64);
      assert.equal((await waitforCode(page, 0, 30, "heldRecovery")).ok, true);
      const alpha = await page.evaluate(`(() => {
        const canvas = document.getElementById("heldRecovery");
        const reader = document.createElement("canvas"); reader.width = reader.height = 64;
        const context = reader.getContext("2d"); context.drawImage(canvas, 0, 0);
        return context.getImageData(0, 0, 64, 64).data.filter((_, i) => i % 4 === 3).every(a => a === 255);
      })()`);
      assert.equal(alpha, true, "frame zero must be opaque pixels, not a blank canvas");
      await page.evaluate(`(() => { window.__causal.source.close(); window.__causal.worker.terminate(); })()`);
    });

    await check("an intact committed frame republishes without another decode", async () => {
      await createCausalSource("intactRecovery");
      const result = await page.evaluate(`(async () => {
        const c = window.__causal; const before = await c.control("d1counts", "d1counts");
        await c.control("d1failBlit", "d1blitArmed");
        const failed = c.once("presented"); c.source.resize(48, 48, 1); const ack = await failed;
        await c.source.setFrame(0); const after = await c.control("d1counts", "d1counts");
        return { ack, before: before.copies, after: after.copies, frames: c.frames.slice() };
      })()`);
      assert.equal(result.ack.ok, false); assert.equal(result.ack.presentedIndex, null);
      assert.equal(result.after, result.before, "a valid committed frame must use the held shortcut");
      assert.deepEqual(result.frames, [0, 0]);
      const actual = await observeCanvas("intactRecovery", "__causalWorker");
      assert.equal(actual.ok, true, JSON.stringify(actual));
      assert.equal(actual.snapshot.presentedIndex, 0); assert.equal(actual.snapshot.width, 48);
      await page.evaluate(`(() => { window.__causal.source.close(); window.__causal.worker.terminate(); })()`);
    });

    await check("held recovery retires a pending copy and recommits the historical frame", async () => {
      await createCausalSource("pendingRecovery");
      const result = await page.evaluate(`(async () => {
        const c = window.__causal;
        await c.control("d1arm", "d1armed"); const held = c.once("d1held");
        const old = c.source.setFrame(5).then(() => "unexpected success", error => error.code); await held;
        await c.source.setFrame(0); const refusal = await old;
        c.worker.postMessage({ type: "d1release" });
        // A worker round trip follows release; the retired continuation may not publish.
        await c.control("d1counts", "d1counts");
        return { refusal, shown: c.source.shownIndex, frames: c.frames.slice() };
      })()`);
      assert.equal(result.refusal, 16); assert.equal(result.shown, 0);
      assert.deepEqual(result.frames, [0, 0]);
      const actual = await observeCanvas("pendingRecovery", "__causalWorker");
      assert.equal(actual.ok, true, JSON.stringify(actual));
      assert.equal(actual.snapshot.presentedIndex, 0);
      assert.equal((await waitforCode(page, 0, 30, "pendingRecovery")).ok, true);
      const final = await page.evaluate(`(async () => {
        const c = window.__causal; await c.source.setFrame(1);
        const result = c.frames.slice(); c.source.close(); c.worker.terminate(); return result;
      })()`);
      assert.deepEqual(final, [0, 0, 1], "late retired copy must not emit a frame callback");
    });

    await check("cine follows the stream's own presentation order", async () => {
      // The functional half of AC13: the schedule runs, presents in the
      // stream's own order, and loops. The ten-second measured row is
      // recorded as pending for the coordinator's quiet slot, never scored
      // beside competing workers.
      const outcome = await page.evaluate(`(async () => {
        const source = window.__video;
        const seen = [];
        source.setLoop(true);
        source.onFrame((frame) => seen.push(frame.index));
        source.play();
        await new Promise((resolve) => setTimeout(resolve, 1_000));
        source.pause();
        return { seen, late: source.lateFrames, playing: source.playing };
      })()`);
      assert.ok(outcome.seen.length >= 2, `cine presented ${outcome.seen.length} frames`);
      // Presentation order is the stream's own order, modulo the loop.
      const monotone = outcome.seen.every((index, position) => {
        if (position === 0) return true;
        const previous = outcome.seen[position - 1];
        return index === (previous + 1) % FRAMES;
      });
      assert.ok(monotone, `cine did not follow presentation order: ${JSON.stringify(outcome.seen.slice(0, 30))}`);
      assert.equal(outcome.playing, false, "pause did not stop the schedule");
      console.log(`AC13 timing, recorded pending for the quiet slot: ${outcome.seen.length} presentations in one second, ${outcome.late} late`);
    });

    /**
     * One ask to the B1a wrapper's own observation namespace: the actual
     * support-query counts, decode submissions and the opened/shown log
     * the wrapper recorded beside forwarding each original reply once.
     */
    const b1Counts = async () => page.evaluate(`(async () => {
      const worker = window.__videoWorker;
      return await new Promise((resolve, reject) => {
        // The timeout removes its own listener, so a timed-out ask can
        // never leave a message observer behind on the worker.
        const timer = setTimeout(() => { worker.removeEventListener("message", listen); reject(new Error("the b1 counts ask timed out")); }, 30_000);
        const listen = (event) => {
          if (event.data?.op === "b1counts") { clearTimeout(timer); worker.removeEventListener("message", listen); resolve(event.data); }
        };
        worker.addEventListener("message", listen);
        worker.postMessage({ op: "b1counts" });
      });
    })()`);

    /** One nonce-correlated same-module selection probe. */
    const b1SelectionProbe = async (nonce) => page.evaluate(`(async () => {
      const worker = window.__videoWorker;
      return await new Promise((resolve, reject) => {
        // The timeout removes its own listener.
        const timer = setTimeout(() => { worker.removeEventListener("message", listen); reject(new Error("the selection probe timed out")); }, 30_000);
        const listen = (event) => {
          if (event.data?.op === "b1selection" && event.data?.nonce === ${JSON.stringify(nonce)}) {
            clearTimeout(timer); worker.removeEventListener("message", listen); resolve(event.data);
          }
        };
        worker.addEventListener("message", listen);
        worker.postMessage({ op: "b1selection", nonce: ${JSON.stringify(nonce)} });
      });
    })()`);

    /** One narrow live/closed status ask for the exact held frame object. */
    const b2FrameStatus = async () => page.evaluate(`(async () => {
      const worker = window.__videoWorker;
      return await new Promise((resolve, reject) => {
        // The timeout removes its own listener.
        const timer = setTimeout(() => { worker.removeEventListener("message", listen); reject(new Error("the held-frame status ask timed out")); }, 30_000);
        const listen = (event) => {
          if (event.data?.op === "b2frame") { clearTimeout(timer); worker.removeEventListener("message", listen); resolve(event.data); }
        };
        worker.addEventListener("message", listen);
        worker.postMessage({ op: "b2frame" });
      });
    })()`);

    /**
     * One wait for a named op notice, bounded, for causal test events.
     * The timeout removes its own listener, and when a B2a row is driving
     * the page the pending disposer joins that row's finally disposal
     * list, so an abandoned wait cannot outlive its row.
     */
    const waitForOp = (op, deadlineMs = 60_000) => page.evaluate(`(async () => {
      const worker = window.__videoWorker;
      const pending = window.__b2Pending ?? null;
      let timer = null;
      return await new Promise((resolve, reject) => {
        const listen = (event) => {
          if (event.data?.op === "${op}") {
            if (pending !== null) { const at = pending.indexOf(dispose); if (at >= 0) pending.splice(at, 1); }
            clearTimeout(timer); worker.removeEventListener("message", listen); resolve(event.data);
          }
        };
        const dispose = () => { clearTimeout(timer); worker.removeEventListener("message", listen); };
        if (pending !== null) pending.push(dispose);
        timer = setTimeout(() => {
          if (pending !== null) { const at = pending.indexOf(dispose); if (at >= 0) pending.splice(at, 1); }
          worker.removeEventListener("message", listen);
          reject(new Error("the ${op} notice never arrived"));
        }, ${deadlineMs});
        worker.addEventListener("message", listen);
      });
    })()`);

    /**
     * One command to the worker's test-only op namespace, with its ack.
     * Its only caller is the B2a release, which always runs after the row
     * installed the wait provider, so the acknowledgement is created
     * through it unconditionally BEFORE the command is posted: its
     * disposer is registered, its rejection observed, and a synchronous
     * post failure abandons nothing. Same op/ack names, same original
     * message forwarding, same 30s deadline.
     */
    const b2Command = (op, ackOp) => page.evaluate(`(async () => {
      const worker = window.__videoWorker;
      const ack = window.__b2Wait(worker, "the ${ackOp} acknowledgement timed out", 30_000,
        (data) => data?.op === "${ackOp}");
      worker.postMessage({ op: "${op}" });
      return await ack;
    })()`);

    const waveCanvas = (id) => page.evaluate(`((id) => {
      let canvas = document.getElementById(id);
      if (canvas === null) {
        canvas = document.createElement("canvas");
        canvas.id = id;
        canvas.width = ${GOLD.pattern.size};
        canvas.height = ${GOLD.pattern.size};
        document.body.appendChild(canvas);
      }
      return id;
    })(${JSON.stringify(id)})`);

    await check("waveA 1 single-fragment Part10 instance composes and decodes, first frame identity", async () => {
      const canvasId = await waveCanvas("waveSingle");
      const loaded = await waveInstance("single", canvasId);
      // The open facts are the demuxed stream's own, the wrapper never
      // narrows them.
      assert.equal(loaded.samples, FRAMES, `samples: ${JSON.stringify(loaded)}`);
      assert.equal(loaded.container, "mp4", `container: ${JSON.stringify(loaded)}`);
      assert.equal(loaded.visibleWidth, 64, `visibleWidth: ${JSON.stringify(loaded)}`);
      assert.equal(loaded.visibleHeight, 64, `visibleHeight: ${JSON.stringify(loaded)}`);
      assert.equal(loaded.disagreements, undefined, `an agreeing instance carries no disagreement field: ${JSON.stringify(loaded)}`);
      const witness = await waveShowWitnessed(0, canvasId);
      // The DOM extent/hash witness rides inside the publication witness:
      // worker snapshot 64x64, page drawImage extent 64x64, hashes equal,
      // bitmap opaque.
      assert.equal(witness.snapshot.width, 64, `worker extent width: ${JSON.stringify(witness.snapshot)}`);
      assert.equal(witness.snapshot.height, 64, `worker extent height: ${JSON.stringify(witness.snapshot)}`);
      assert.equal(witness.dom.width, 64, `DOM extent width: ${JSON.stringify(witness.dom)}`);
      assert.equal(witness.dom.height, 64, `DOM extent height: ${JSON.stringify(witness.dom)}`);
      assert.equal(witness.dom.hash, witness.snapshot.hash, `the DOM bitmap is not the worker's publication: ${JSON.stringify(witness)}`);
      // Only now is the embedded identity meaningful.
      const identity = await waitforCode(page, 0, 30, canvasId);
      assert.equal(identity.ok, true, `first-frame identity: ${JSON.stringify(identity)}`);
    });

    await check("waveA 2 shuffled all 60 identities through the single-fragment instance", async () => {
      const canvasId = await waveCanvas("waveSingle");
      const count = await waveShuffledIdentity(canvasId);
      assert.equal(count, FRAMES, `identity count ${count} of ${FRAMES}`);
      await waveDisposal();
    });

    await check("waveA 2b three nonempty even fragments under .102.1, shuffled all 60 identities", async () => {
      const canvasId = await waveCanvas("waveTriple");
      const loaded = await waveInstance("triple", canvasId);
      assert.equal(loaded.samples, FRAMES, `samples: ${JSON.stringify(loaded)}`);
      assert.equal(loaded.disagreements, undefined, `no disagreement field: ${JSON.stringify(loaded)}`);
      const count = await waveShuffledIdentity(canvasId);
      assert.equal(count, FRAMES, `identity count ${count} of ${FRAMES}`);
      await waveDisposal();
    });

    await check("waveA 3 exact native diagnostic records and all 60 decoded identities", async () => {
      const canvasId = await waveCanvas("waveDiag");
      const loaded = await waveInstance("diag", canvasId);
      // The EXACT records the native disagreement checks derive, PS3.5
      // 8.2.7's stream authority and 8.2.8's syntax declarations: declared
      // Rows 63 against the stream's visible 64 and 59 frames against 60
      // samples with basis stream, Planar 1 against the syntax's 0 and
      // Bits Allocated 16 against the syntax's 8 with basis syntax, in the
      // derivation order rows, columns, numberOfFrames, planar, allocated.
      // Columns 64 agrees and records nothing. These are the diagnostic's
      // own field spellings, never recomputed in JavaScript.
      assert.deepEqual(loaded.disagreements, [
        { field: "rows", declared: 63, expected: 64, basis: "stream" },
        { field: "numberOfFrames", declared: 59, expected: 60, basis: "stream" },
        { field: "planarConfiguration", declared: 1, expected: 0, basis: "syntax" },
        { field: "bitsAllocated", declared: 16, expected: 8, basis: "syntax" },
      ], `disagreements: ${JSON.stringify(loaded.disagreements)}`);
      // The stream stays authoritative: the published extent is the
      // stream's visible one, no admission refusal fired and no planar
      // rearrangement happened, which the publication witness and the
      // embedded identity of all 60 frames prove. The embedded integer
      // code is not byte-exact full RGBA: the standing AC12 plane digests
      // remain the byte-exact oracle, and they stay a separate control.
      assert.equal(loaded.samples, FRAMES, `samples: ${JSON.stringify(loaded)}`);
      assert.equal(loaded.visibleWidth, 64, `visibleWidth: ${JSON.stringify(loaded)}`);
      assert.equal(loaded.visibleHeight, 64, `visibleHeight: ${JSON.stringify(loaded)}`);
      const count = await waveShuffledIdentity(canvasId);
      assert.equal(count, FRAMES, `identity count ${count} of ${FRAMES}`);
      await waveDisposal();
    });

    await check("waveA 4 padded SPS composition: declared 56 visible, coded 64, no dimension record", async () => {
      const canvasId = await waveCanvas("waveCrop");
      const loaded = await waveInstance("crop", canvasId);
      // h264_crop.mp4 is four 56x56 pictures coded 64x64, so Rows and
      // Columns 56 match the stream's visible extent exactly and no
      // dimension-disagreement diagnostic may appear.
      assert.equal(loaded.samples, 4, `samples: ${JSON.stringify(loaded)}`);
      assert.equal(loaded.visibleWidth, 56, `visibleWidth: ${JSON.stringify(loaded)}`);
      assert.equal(loaded.visibleHeight, 56, `visibleHeight: ${JSON.stringify(loaded)}`);
      assert.equal(loaded.codedWidth, 64, `codedWidth: ${JSON.stringify(loaded)}`);
      assert.equal(loaded.codedHeight, 64, `codedHeight: ${JSON.stringify(loaded)}`);
      assert.equal(loaded.disagreements, undefined, `no dimension record: ${JSON.stringify(loaded)}`);
      // The four decoded frames present, each qualified by the publication
      // witness before anything is read from the canvas. The identity
      // oracle stays on the independent 60-frame clip; this clip's four
      // pictures are the generator's own grey levels, so the witness's
      // opaque DOM extent/hash equality is the publication proof here.
      // The canvas target extent is 64 and the visible storage size is 56:
      // distinct facts, and the witness compares the DOM extent only to
      // the worker's own snapshot extent.
      let cropAdvanceFrom = null;
      for (let index = 0; index < 4; index += 1) {
        const witness = await waveShowWitnessed(index, canvasId, cropAdvanceFrom);
        cropAdvanceFrom = witness.snapshot.canvasRevision;
      }
      await waveDisposal();
    });

    await check("waveA 5 named refusal 20 for empty attached instance bytes, then recovery", async () => {
      const canvasId = await waveCanvas("waveRecovery");
      // Standalone refusal: empty but attached bytes are a valid shape
      // whose malformed content is the native provider's refusal. The
      // production worker issues its own alloc(0)/ticket/native call with
      // length 0, so the refusal is the real Part10 parse failure, named
      // by its stable code.
      const refused = await page.evaluate(`(async () => {
        const { loadVideo } = await import("/lib/video.js");
        const canvas = document.getElementById(${JSON.stringify(canvasId)});
        try {
          await loadVideo({ canvas, moduleUrl: "/wasm/ocelli_wasm.js", instance: new Uint8Array(0),
            worker: () => (window.__videoWorker = new Worker("/d2.mjs", { type: "module" })) });
        } catch (error) {
          return { code: error.code, message: String(error.message ?? error) };
        }
        return null;
      })()`);
      assert.ok(refused, "the empty instance did not refuse");
      assert.equal(refused.code, VIDEO_INSTANCE_CODE, `the refusal code: ${JSON.stringify(refused)}`);
      // The public error is the native wrapper contract: the Instance
      // refusal's own Display wraps the provider's inner parse class, so
      // the sentence carries the outer instance prefix and the inner
      // "the Part 10 body did not parse" prefix. Empty bytes parse as a
      // malformed body, the provider's own named failure.
      assert.ok(
        refused.message.startsWith("the Part 10 instance was refused: the Part 10 body did not parse"),
        `the named refusal sentence: ${JSON.stringify(refused)}`,
      );
      // Recovery is a FRESH valid load on its own new canvas and worker
      // after the standalone refusal, not a same-source replacement: the
      // retained-source and held races over a refused newer candidate
      // belong to wave B and stay open. The fresh load's first frame must
      // qualify through the publication witness before its embedded
      // identity is read.
      const canvasId2 = await waveCanvas("waveRecovery2");
      const loaded = await waveInstance("single", canvasId2);
      assert.equal(loaded.samples, FRAMES, `recovery samples: ${JSON.stringify(loaded)}`);
      await waveShowWitnessed(0, canvasId2);
      const identity = await waitforCode(page, 0, 30, canvasId2);
      assert.equal(identity.ok, true, `recovery identity: ${JSON.stringify(identity)}`);
      await waveDisposal();
    });

    await check("waveA 6 the publication witness rejects a skipped first blit that leaves a transparent bitmap", async () => {
      // The discriminator: a test-only worker wrapper skips ONE real first
      // publication putImageData without throwing, while delegating every
      // message to the real production worker and its real native decode.
      // The shown result and the worker's own presented index then
      // succeed, but the physical bitmap stays transparent, its embedded
      // code reads 0 because the code reader ignores alpha, and the blank
      // DOM and worker bitmaps even share one hash. Only the witness's
      // opaque stage rejects this.
      const blankId = await waveCanvas("waveBlank");
      const loaded = await page.evaluate(`(async () => {
        const { loadVideo } = await import("/lib/video.js");
        const instance = await (await fetch("/instance?name=single")).arrayBuffer();
        const canvas = document.getElementById("waveBlank");
        const source = await loadVideo({ canvas, moduleUrl: "/wasm/ocelli_wasm.js", instance: new Uint8Array(instance),
          worker: () => (window.__videoWorker = new Worker("/d2blank.mjs", { type: "module" })) });
        window.__video = source;
        window.__blankVideo = source;
        return { samples: source.samples };
      })()`);
      assert.equal(loaded.samples, FRAMES, `the blank-wrapper source did not open: ${JSON.stringify(loaded)}`);
      const shown = await page.evaluate(`(async () => { await window.__video.setFrame(0); return window.__video.shownIndex; })()`);
      // The native show itself succeeded: the claim and the producer's
      // own state name frame 0 while the pixels stay transparent.
      assert.equal(shown, 0, `the native show did not succeed under the skipped blit: ${JSON.stringify(shown)}`);
      // The embedded code of the transparent bitmap reads 0, frame 0's own
      // identity, so a code-only wait would pass.
      const planted = await waitforCode(page, 0, 6, blankId);
      assert.equal(planted.ok, true, `the transparent bitmap did not read frame 0's code: ${JSON.stringify(planted)}`);
      const probe = await waveWitnessProbe(blankId, 0, null);
      assert.equal(probe.ok, false, `the witness accepted a transparent bitmap: ${JSON.stringify(probe)}`);
      assert.equal(probe.stage, "opaque", `the rejection stage: ${JSON.stringify(probe)}`);
      assert.equal(probe.snapshot.presentedIndex, 0, `the worker snapshot did not name frame 0: ${JSON.stringify(probe.snapshot)}`);
      assert.ok(probe.snapshot.canvasRevision >= 1, `no producer publication revision: ${JSON.stringify(probe.snapshot)}`);
      assert.ok(probe.opaque === 0, `the transparent bitmap carried opaque pixels: ${JSON.stringify(probe)}`);
      await page.evaluate(`(() => { window.__blankVideo?.close(); return true; })()`);
      // The positive control: a normal source's frame 0 qualifies through
      // the same witness on the same page.
      const positiveId = await waveCanvas("waveBlankPositive");
      const positive = await waveInstance("single", positiveId);
      assert.equal(positive.samples, FRAMES, `the positive control did not open: ${JSON.stringify(positive)}`);
      const witness = await waveShowWitnessed(0, positiveId);
      assert.equal(witness.ok, true, `the positive control was rejected: ${JSON.stringify(witness)}`);
      await waveDisposal();
    });

    /**
     * One held-support race row: the complete qualified flow both valid
     * directions share, with the two inputs as the only difference. The
     * seed is the crop4 instance on a fresh support-hold wrapper worker
     * and canvas either way; the held older candidate's actual support
     * answer is retained and released unchanged; the newer candidate's own
     * opened reply is awaited; and every preservation, decode-count and
     * current-epoch qualification below runs identically for both rows.
     * The two concrete rows are the two callers.
     */
    const b1SupportRace = async ({ canvasId, heldOpen, heldKind, newerOpen, newerKind }) => {
      // The seed: the crop4 instance through the production library on the
      // support-hold wrapper worker, one live source, worker and canvas for
      // everything that follows.
      await waveCanvas(canvasId);
      const seed = await page.evaluate(`(async () => {
        const { loadVideo } = await import("/lib/video.js");
        const instance = new Uint8Array(await (await fetch("/instance?name=crop")).arrayBuffer());
        const canvas = document.getElementById(${JSON.stringify(canvasId)});
        window.__videoWorker = new Worker("/b1.mjs", { type: "module" });
        const source = await loadVideo({ canvas, moduleUrl: "/wasm/ocelli_wasm.js", instance,
          worker: () => window.__videoWorker });
        window.__video = source;
        return { samples: source.samples, visibleWidth: source.metadata?.visibleWidth,
          visibleHeight: source.metadata?.visibleHeight };
      })()`);
      assert.equal(seed.samples, 4, `seed samples: ${JSON.stringify(seed)}`);
      assert.equal(seed.visibleWidth, 56, `seed visible width: ${JSON.stringify(seed)}`);
      assert.equal(seed.visibleHeight, 56, `seed visible height: ${JSON.stringify(seed)}`);
      // The seed's frame 0 is witnessed physically. Its embedded code is
      // deliberately not read: the crop seed's frame 0 and the identity
      // clip's frame 0 can both be opaque black, so a code read here
      // distinguishes nothing.
      await waveShowWitnessed(0, canvasId);
      const seedFacts = await b1Counts();
      assert.equal(seedFacts.openedLog.length, 1, `opened log before the race: ${JSON.stringify(seedFacts.openedLog)}`);
      assert.equal(seedFacts.openedLog[0].ok, true, `the seed's opened reply: ${JSON.stringify(seedFacts.openedLog)}`);
      const seedEpoch = seedFacts.openedLog[0].epoch;
      assert.equal(typeof seedEpoch, "number", `the seed's actual opened epoch: ${JSON.stringify(seedFacts.openedLog)}`);

      // Arm the hold on the next actual isConfigSupported, issue the older
      // candidate A with its settlement recorder attached immediately, and
      // capture the request identities the page posts.
      const armed = await page.evaluate(`(async () => {
        const worker = window.__videoWorker;
        const armedAck = new Promise((resolve) => {
          const listen = (event) => { if (event.data?.op === "b1armed") { worker.removeEventListener("message", listen); resolve(true); } };
          worker.addEventListener("message", listen);
        });
        const held = new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error("the reached-hold notice never arrived")), 60_000);
          const listen = (event) => { if (event.data?.op === "b1held") { clearTimeout(timer); worker.removeEventListener("message", listen); resolve(event.data); } };
          worker.addEventListener("message", listen);
        });
        const opens = [];
        const originalPost = worker.postMessage.bind(worker);
        worker.postMessage = (message, transfer) => {
          if (message?.type === "open") opens.push({ id: message.id, kind: message.input?.kind === "instance" ? 1 : 0 });
          return originalPost(message, []);
        };
        window.__b1opens = opens;
        worker.postMessage({ op: "b1arm" });
        await armedAck;
        const aPromise = window.__video.open(${heldOpen});
        const aId = opens.length === 1 ? opens[0].id : null;
        window.__b1aCount = 0;
        window.__b1aSettled = aPromise.then(
          () => { window.__b1aCount += 1; return { ok: true }; },
          (error) => { window.__b1aCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
        );
        const notice = await held;
        return { notice, aId, opens: opens.slice() };
      })()`);
      assert.ok(armed.aId !== null, `candidate A's open request was not observed: ${JSON.stringify(armed.opens)}`);
      assert.equal(armed.notice.requestId, armed.aId,
        `the held notice does not name A's own open request: ${JSON.stringify({ notice: armed.notice, opens: armed.opens })}`);
      assert.equal(armed.notice.kind, heldKind, `the held notice's stream kind: ${JSON.stringify(armed.notice)}`);
      assert.equal(typeof armed.notice.codec, "string", `the held query's codec: ${JSON.stringify(armed.notice)}`);

      // While A is held, the newer candidate B. Its own successful opened
      // reply is awaited, never inferred from order.
      const opened = await page.evaluate(`(async () => {
        const bPromise = window.__video.open(${newerOpen});
        window.__b1bCount = 0;
        window.__b1bSettled = bPromise.then(
          () => { window.__b1bCount += 1; return { ok: true }; },
          (error) => { window.__b1bCount += 1; return { ok: false, code: error.code }; },
        );
        await bPromise;
        return { samples: window.__video.samples, visibleWidth: window.__video.metadata?.visibleWidth,
          visibleHeight: window.__video.metadata?.visibleHeight, opens: window.__b1opens.slice() };
      })()`);
      assert.equal(opened.samples, FRAMES, `B's samples: ${JSON.stringify(opened)}`);
      assert.equal(opened.visibleWidth, 64, `B's visible width: ${JSON.stringify(opened)}`);
      assert.equal(opened.visibleHeight, 64, `B's visible height: ${JSON.stringify(opened)}`);
      assert.equal(opened.opens.at(-1)?.kind, newerKind, `B's own open request kind: ${JSON.stringify(opened.opens)}`);
      const bFacts = await b1Counts();
      assert.equal(bFacts.openedLog.length, 2, `opened log after B: ${JSON.stringify(bFacts.openedLog)}`);
      assert.equal(bFacts.openedLog[1].ok, true, `B's opened reply: ${JSON.stringify(bFacts.openedLog)}`);
      const bEpoch = bFacts.openedLog[1].epoch;
      assert.ok(bEpoch !== seedEpoch, `B's epoch is not its own against the seed's ${seedEpoch}: ${JSON.stringify(bFacts.openedLog)}`);
      assert.equal(bFacts.holdCount, 1, `held support queries: ${JSON.stringify(bFacts)}`);
      assert.equal(bFacts.supportCalls, 3, `actual support queries, seed then A then B: ${JSON.stringify(bFacts)}`);

      // B owns the presentation: its sample 5, its callback, its own shown
      // response, and its own actual decode submissions.
      await page.evaluate(`(() => { window.__b1events = []; window.__video.onFrame((event) => window.__b1events.push(event.index)); return true; })()`);
      const decodesBefore = (await b1Counts()).decodes;
      const shown = await page.evaluate(`(async () => { await window.__video.setFrame(5); return window.__video.shownIndex; })()`);
      assert.equal(shown, 5, `B's show settled on ${shown}`);
      // The qualified physical publication is retained: its extent, hash
      // and revision are what the post-release observation must still name.
      const bWitness = await waveWitness(canvasId, 5, null);
      const identity = await waitforCode(page, 5, 30, canvasId);
      assert.equal(identity.ok, true, `B's frame 5 identity: ${JSON.stringify(identity)}`);
      // The full metadata is retained for the post-release deep equality.
      const bMetadata = await page.evaluate(`(() => window.__video.metadata)()`);
      const shownFacts = await b1Counts();
      assert.equal(shownFacts.lastShown?.ok, true, `B's own shown response: ${JSON.stringify(shownFacts.lastShown)}`);
      assert.equal(shownFacts.lastShown?.index, 5, `B's shown response index: ${JSON.stringify(shownFacts.lastShown)}`);
      const events = await page.evaluate(`(() => window.__b1events.slice())()`);
      assert.deepEqual(events, [5], `B's frame callback: ${JSON.stringify(events)}`);
      const decodeDelta = shownFacts.decodes - decodesBefore;
      assert.ok(decodeDelta >= 1, `no actual decode submission for B's own frame: before ${decodesBefore} after ${shownFacts.decodes}`);

      // Release A's original answer unchanged. A settles Superseded16
      // exactly once; B keeps its metadata, epoch, pixels and callbacks.
      const released = await page.evaluate(`(async () => {
        const worker = window.__videoWorker;
        const ack = new Promise((resolve) => {
          const listen = (event) => { if (event.data?.op === "b1released") { worker.removeEventListener("message", listen); resolve(event.data); } };
          worker.addEventListener("message", listen);
        });
        worker.postMessage({ op: "b1release" });
        return await ack;
      })()`);
      assert.equal(released.hadHold, true, `the release found no held answer: ${JSON.stringify(released)}`);
      const aOutcome = await page.evaluate(`(() => window.__b1aSettled)()`);
      assert.equal(aOutcome.ok, false, `A resolved instead of being superseded: ${JSON.stringify(aOutcome)}`);
      assert.equal(aOutcome.code, VIDEO_ERROR_SUPERSEDED, `A's retirement code: ${JSON.stringify(aOutcome)}`);
      const aCount = await page.evaluate(`(() => window.__b1aCount)()`);
      assert.equal(aCount, 1, `A settled more than once: ${aCount}`);
      const after = await b1Counts();
      assert.equal(after.openedLog.length, 3, `opened log after A settled: ${JSON.stringify(after.openedLog)}`);
      assert.equal(after.openedLog[2].ok, false, `A's forwarded reply was not a refusal: ${JSON.stringify(after.openedLog)}`);
      assert.equal(after.openedLog[2].code, VIDEO_ERROR_SUPERSEDED, `A's forwarded reply code: ${JSON.stringify(after.openedLog)}`);
      assert.equal(after.openedLog[1].epoch, bEpoch, `B's opened epoch moved after A settled: ${JSON.stringify(after.openedLog)}`);
      const preserved = await page.evaluate(`(() => ({
        samples: window.__video.samples, visibleWidth: window.__video.metadata?.visibleWidth,
        visibleHeight: window.__video.metadata?.visibleHeight,
        metadata: window.__video.metadata, events: window.__b1events.slice(),
        shownIndex: window.__video.shownIndex }))()`);
      assert.equal(preserved.samples, FRAMES, `B's metadata was replaced: ${JSON.stringify(preserved)}`);
      assert.equal(preserved.visibleWidth, 64, `B's visible width moved: ${JSON.stringify(preserved)}`);
      assert.equal(preserved.visibleHeight, 64, `B's visible height moved: ${JSON.stringify(preserved)}`);
      assert.equal(preserved.shownIndex, 5, `B's shown claim moved after A settled: ${JSON.stringify(preserved)}`);
      assert.deepEqual(preserved.events, [5], `B's callback ownership moved: ${JSON.stringify(preserved.events)}`);
      assert.deepEqual(preserved.metadata, bMetadata, `B's full metadata moved after A settled: ${JSON.stringify(preserved.metadata)}`);
      // The current worker's own publication, read without issuing any
      // show: the same physical extent, hash, presented index and revision
      // the pre-release witness qualified. A historical opened log cannot
      // qualify the present, so the physical observation is what counts.
      const heldWitness = await waveWitness(canvasId, 5, null);
      assert.equal(heldWitness.snapshot.presentedIndex, bWitness.snapshot.presentedIndex,
        `the publication's presented index moved: ${JSON.stringify(heldWitness.snapshot)}`);
      assert.equal(heldWitness.snapshot.canvasRevision, bWitness.snapshot.canvasRevision,
        `the publication's revision moved: ${JSON.stringify({ held: heldWitness.snapshot, before: bWitness.snapshot })}`);
      assert.equal(heldWitness.snapshot.width, bWitness.snapshot.width, `the publication's extent width moved: ${JSON.stringify(heldWitness.snapshot)}`);
      assert.equal(heldWitness.snapshot.height, bWitness.snapshot.height, `the publication's extent height moved: ${JSON.stringify(heldWitness.snapshot)}`);
      assert.equal(heldWitness.snapshot.hash, bWitness.snapshot.hash, `the worker's bitmap changed: ${JSON.stringify(heldWitness.snapshot)}`);
      assert.equal(heldWitness.dom.hash, bWitness.dom.hash, `the DOM bitmap changed: ${JSON.stringify(heldWitness.dom)}`);
      const identityAfter = await waitforCode(page, 5, 6, canvasId);
      assert.equal(identityAfter.ok, true, `the canvas no longer shows B's frame 5: ${JSON.stringify(identityAfter)}`);
      // The current accepted epoch, qualified through a real unchanged
      // public resize: the production presented acknowledgement is the
      // worker's own statement of its actual accepted source, and an
      // unchanged extent republishes nothing and submits no decode.
      const decodesBeforeResize = (await b1Counts()).decodes;
      const resizeAck = await page.evaluate(`(async () => {
        const worker = window.__videoWorker;
        const result = new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error("the resize acknowledgement timed out")), 60_000);
          const listen = (event) => { if (event.data?.type === "presented") { clearTimeout(timer); worker.removeEventListener("message", listen); resolve(event.data); } };
          worker.addEventListener("message", listen);
        });
        window.__video.resize(64, 64, 1);
        return await result;
      })()`);
      assert.equal(resizeAck.ok, true, `the unchanged resize refused: ${JSON.stringify(resizeAck)}`);
      assert.equal(resizeAck.changed, false, `an unchanged resize reported a changed bitmap: ${JSON.stringify(resizeAck)}`);
      assert.equal(resizeAck.epoch, bEpoch, `the acknowledgement's epoch is not B's actual accepted epoch: ${JSON.stringify({ ack: resizeAck, bEpoch })}`);
      assert.equal(resizeAck.presentedIndex, 5, `the acknowledgement lost the presented index: ${JSON.stringify(resizeAck)}`);
      const afterResize = await b1Counts();
      assert.equal(afterResize.decodes, decodesBeforeResize,
        `the unchanged resize submitted a decode: before ${decodesBeforeResize} after ${afterResize.decodes}`);
      // The publication and the callback ownership survive the resize
      // qualification unchanged.
      const republished = await waveWitness(canvasId, 5, null);
      assert.equal(republished.snapshot.canvasRevision, bWitness.snapshot.canvasRevision,
        `the resize moved the publication revision: ${JSON.stringify(republished.snapshot)}`);
      assert.equal(republished.snapshot.hash, bWitness.snapshot.hash, `the resize changed the worker's bitmap: ${JSON.stringify(republished.snapshot)}`);
      assert.equal(republished.dom.hash, bWitness.dom.hash, `the resize changed the DOM bitmap: ${JSON.stringify(republished.dom)}`);
      assert.deepEqual(await page.evaluate(`(() => window.__b1events.slice())()`), [5],
        `B's callback ownership moved after the resize: ${JSON.stringify(await page.evaluate(`(() => window.__b1events.slice())()`))}`);
      const bCount = await page.evaluate(`(() => window.__b1bCount)()`);
      assert.equal(bCount, 1, `B settled more than once: ${bCount}`);
      // The live source closes. The supplied worker is not the source's
      // own, close does not terminate it, so the harness terminates it
      // explicitly after every observation is complete.
      await page.evaluate(`(() => { window.__video.close(); window.__videoWorker?.terminate(); return true; })()`);
    };

    const B1_RAW_OPEN = `{ uid: "${STREAM_UID}", bitsStored: 8, bytes: new Uint8Array(await (await fetch("/clip")).arrayBuffer()) }`;
    const B1_INSTANCE_OPEN = `{ instance: new Uint8Array(await (await fetch("/instance?name=single")).arrayBuffer()) }`;

    await check("waveB1a the held older raw candidate settles Superseded16 exactly once while the newer instance keeps the source", async () => {
      await b1SupportRace({ canvasId: "b1canvas", heldOpen: B1_RAW_OPEN, heldKind: 0, newerOpen: B1_INSTANCE_OPEN, newerKind: 1 });
    });

    await check("waveB1b the held older instance candidate settles Superseded16 exactly once while the newer raw keeps the source", async () => {
      await b1SupportRace({ canvasId: "b1canvas2", heldOpen: B1_INSTANCE_OPEN, heldKind: 1, newerOpen: B1_RAW_OPEN, newerKind: 0 });
    });

    /**
     * One invalid-newer held-support row: the complete accepted B1c flow
     * with the held older candidate's input and the newer refused input as
     * the only differences. The seed is always the single identity60
     * instance through the delegating selection shim. Every row shows
     * sample 3 through the production worker, holds an older candidate's
     * actual support answer, issues the newer invalid input through the
     * public open, and requires the accepted seed's full preservation plus
     * the exact 64x48 top-48-row republish with zero decode submissions.
     * The five concrete rows below are the callers.
     */
    const b1InvalidRace = async ({ canvasId, seedOpen, heldOpen, heldKind, newerOpen, newerRequest }) => {
      // One fresh canvas, one supplied support-hold worker, and one live
      // source whose moduleUrl is the delegating selection shim. The shim
      // export-stars the actual /wasm/ocelli_wasm.js and delegates to that
      // same URL's original default initializer, so every observation
      // below reads the production module's own live copied state.
      await waveCanvas(canvasId);
      const seed = await page.evaluate(`(async () => {
        const { loadVideo } = await import("/lib/video.js");
        const seedInput = ${seedOpen};
        const canvas = document.getElementById(${JSON.stringify(canvasId)});
        window.__videoWorker = new Worker("/b1.mjs", { type: "module" });
        const source = await loadVideo({ canvas, moduleUrl: "/b1-selection-glue.mjs", ...seedInput,
          worker: () => window.__videoWorker });
        window.__video = source;
        return { samples: source.samples, visibleWidth: source.metadata?.visibleWidth,
          visibleHeight: source.metadata?.visibleHeight };
      })()`);
      assert.equal(seed.samples, FRAMES, `seed samples: ${JSON.stringify(seed)}`);
      assert.equal(seed.visibleWidth, 64, `seed visible width: ${JSON.stringify(seed)}`);
      assert.equal(seed.visibleHeight, 64, `seed visible height: ${JSON.stringify(seed)}`);

      // The seed's frame-callback listener is registered before its own
      // show, so the list owns exactly the seed's frame 3 event and the
      // race's refusals and republish must add nothing to it.
      await page.evaluate(`(() => { window.__b1cEvents = []; window.__video.onFrame((event) => window.__b1cEvents.push(event.index)); return true; })()`);
      // The seed's own frame 3, qualified physically and independently by
      // embedded code, with no pending show afterwards.
      const seedWitness = await waveShowWitnessed(3, canvasId);
      const identitySeed = await waitforCode(page, 3, 30, canvasId);
      assert.equal(identitySeed.ok, true, `the seed's frame 3 identity: ${JSON.stringify(identitySeed)}`);

      // The same-module probe: actual selection 3, the full table, and
      // exactly one initializer invocation through the delegating shim.
      let probeNonce = 0;
      const probe1 = await b1SelectionProbe(probeNonce += 1);
      assert.equal(probe1.parse, "ok", `the selection probe's parse: ${JSON.stringify(probe1)}`);
      assert.equal(probe1.selection, 3, `the same-module selection after the seed show: ${JSON.stringify(probe1)}`);
      assert.equal(probe1.numSlices, FRAMES, `the same-module numSlices: ${JSON.stringify(probe1)}`);
      assert.equal(probe1.initializerCalls, 1, `the initializer invocation count: ${JSON.stringify(probe1)}`);

      // Facts retained for the preservation comparisons below.
      const seedFacts = await b1Counts();
      assert.equal(seedFacts.openedLog.length, 1, `opened log after the seed: ${JSON.stringify(seedFacts.openedLog)}`);
      assert.equal(seedFacts.openedLog[0].ok, true, `the seed's opened reply: ${JSON.stringify(seedFacts.openedLog)}`);
      const seedEpoch = seedFacts.openedLog[0].epoch;
      assert.equal(typeof seedEpoch, "number", `the seed's actual opened epoch: ${JSON.stringify(seedFacts.openedLog)}`);
      const seedMeta = await page.evaluate(`(() => window.__video.metadata)()`);
      assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), 3, `the seed's shown claim`);
      const decodesSeed = (await b1Counts()).decodes;
      // The seed's own 64-square RGBA is retained in the page for the
      // exact top-48-row comparison; only a narrow hash reaches the log.
      // Its hash must equal this row's qualified seed publication's own
      // DOM hash, so a wrong canvas could never satisfy the later byte
      // comparison against a previous row's identical frame.
      const seedRgba = await page.evaluate(`(async () => {
        const canvas = document.getElementById(${JSON.stringify(canvasId)});
        const reader = document.createElement("canvas"); reader.width = 64; reader.height = 64;
        const context = reader.getContext("2d", { willReadFrequently: true });
        context.drawImage(canvas, 0, 0);
        const rgba = context.getImageData(0, 0, 64, 64).data;
        window.__b1cSeedRgba = Array.from(rgba);
        const digest = await crypto.subtle.digest("SHA-256", rgba);
        return { length: rgba.length,
          hash: Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, "0")).join("") };
      })()`);
      assert.equal(seedRgba.length, 64 * 64 * 4, `the seed RGBA: ${JSON.stringify(seedRgba)}`);
      assert.equal(seedRgba.hash, seedWitness.dom.hash,
        `the saved seed RGBA is not this row's qualified publication: ${JSON.stringify({ seedRgba, dom: seedWitness.dom })}`);

      // Arm the hold on the next actual isConfigSupported, issue the older
      // record every open and resize request the page issues from here on.
      // The payload and its transfer arguments are forwarded exactly as
      // issued, so a future detach-on-send fault cannot hide in the
      // observer; the recorded input facts bind each row's actual bytes.
      const armed = await page.evaluate(`(async () => {
        const worker = window.__videoWorker;
        const armedAck = new Promise((resolve) => {
          const listen = (event) => { if (event.data?.op === "b1armed") { worker.removeEventListener("message", listen); resolve(true); } };
          worker.addEventListener("message", listen);
        });
        const held = new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error("the reached-hold notice never arrived")), 60_000);
          const listen = (event) => { if (event.data?.op === "b1held") { clearTimeout(timer); worker.removeEventListener("message", listen); resolve(event.data); } };
          worker.addEventListener("message", listen);
        });
        window.__b1cRequests = [];
        const originalPost = worker.postMessage.bind(worker);
        worker.postMessage = (message, transfer) => {
          if (message?.type === "open") window.__b1cRequests.push({ type: "open", id: message.id,
            kind: message.input?.kind === "instance" ? 1 : 0, intent: message.intent,
            byteLength: message.input?.bytes?.byteLength ?? null,
            uid: typeof message.input?.uid === "string" ? message.input.uid : null,
            bitsStored: typeof message.input?.bitsStored === "number" ? message.input.bitsStored : null });
          if (message?.type === "resize") window.__b1cRequests.push({ type: "resize", geometry: message.geometry, epoch: message.epoch, cssWidth: message.cssWidth, cssHeight: message.cssHeight, dpr: message.dpr });
          // The payload and its transfer arguments are forwarded exactly
          // as issued, so a future detach-on-send fault cannot hide here.
          return originalPost(message, transfer);
        };
        worker.postMessage({ op: "b1arm" });
        await armedAck;
        const aPromise = window.__video.open(${heldOpen});
        const aRequest = window.__b1cRequests.at(-1) ?? null;
        window.__b1cACount = 0;
        window.__b1cASettled = aPromise.then(
          () => { window.__b1cACount += 1; return { ok: true }; },
          (error) => { window.__b1cACount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
        );
        const notice = await held;
        return { notice, aRequest, requests: window.__b1cRequests.slice() };
      })()`);
      assert.ok(armed.aRequest !== null && typeof armed.aRequest.id === "number",
        `candidate A's open request was not observed: ${JSON.stringify(armed.requests)}`);
      assert.equal(armed.aRequest.kind, heldKind, `A's request kind: ${JSON.stringify(armed.aRequest)}`);
      assert.equal(armed.notice.requestId, armed.aRequest.id,
        `the held notice does not name A's own request: ${JSON.stringify({ notice: armed.notice, aRequest: armed.aRequest })}`);
      assert.equal(armed.notice.intent, armed.aRequest.intent,
        `the held notice does not name A's intent: ${JSON.stringify({ notice: armed.notice, aRequest: armed.aRequest })}`);
      assert.equal(armed.notice.kind, heldKind, `the held notice's stream kind: ${JSON.stringify(armed.notice)}`);

      // The newer invalid candidate B, through the public open. Its posted
      // input facts are asserted against the row's own request record, so
      // a helper accidentally using empty input for every instance row
      // could not pass here, and a JS shape rejection can never stand in
      // for the native refusal.
      const bOpen = await page.evaluate(`(async () => {
        const bPromise = window.__video.open(${newerOpen});
        const bRequest = window.__b1cRequests.at(-1) ?? null;
        window.__b1cBCount = 0;
        window.__b1cBSettled = bPromise.then(
          () => { window.__b1cBCount += 1; return { ok: true }; },
          (error) => { window.__b1cBCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
        );
        const settled = await window.__b1cBSettled;
        return { settled, bRequest, requests: window.__b1cRequests.slice() };
      })()`);
      assert.ok(bOpen.bRequest !== null, `B's open request was not observed: ${JSON.stringify(bOpen.requests)}`);
      assert.equal(bOpen.bRequest.kind, newerRequest.kind, `B's request kind: ${JSON.stringify(bOpen.bRequest)}`);
      assert.equal(bOpen.bRequest.byteLength, newerRequest.byteLength, `B's posted byte length: ${JSON.stringify(bOpen.bRequest)}`);
      assert.equal(bOpen.bRequest.uid, newerRequest.uid ?? null, `B's posted uid: ${JSON.stringify(bOpen.bRequest)}`);
      assert.equal(bOpen.bRequest.bitsStored, newerRequest.bitsStored ?? null, `B's posted bitsStored: ${JSON.stringify(bOpen.bRequest)}`);
      assert.equal(bOpen.settled.ok, false, `B resolved: ${JSON.stringify(bOpen.settled)}`);
      assert.equal(bOpen.settled.code, newerRequest.code, `B's own refusal code: ${JSON.stringify(bOpen.settled)}`);
      const afterB = await b1Counts();
      const bReply = afterB.openedLog.find((entry) => entry.id === bOpen.bRequest.id) ?? null;
      assert.ok(bReply !== null, `B's opened reply is missing: ${JSON.stringify(afterB.openedLog)}`);
      assert.equal(bReply.ok, false, `B's forwarded reply: ${JSON.stringify(bReply)}`);
      assert.equal(bReply.code, newerRequest.code, `B's forwarded reply code: ${JSON.stringify(bReply)}`);
      assert.equal(bReply.intent, bOpen.bRequest.intent, `B's forwarded reply intent: ${JSON.stringify({ reply: bReply, request: bOpen.bRequest })}`);
      // The refusal happened at native preparation, before the candidate
      // pipeline's support query: seed then A only, B never reached one.
      assert.equal(afterB.supportCalls, 2, `actual support queries, seed then A: ${JSON.stringify(afterB)}`);
      assert.equal(afterB.holdCount, 1, `held support queries: ${JSON.stringify(afterB)}`);

      // Release A's original answer unchanged. A settles Superseded16
      // exactly once, B's own newer refusal result is untouched (Instance
      // 20 on the instance rows, NotVideo 1 on the invalid raw row), and
      // the forwarded original replies keep their own identities.
      const released = await page.evaluate(`(async () => {
        const worker = window.__videoWorker;
        const ack = new Promise((resolve) => {
          const listen = (event) => { if (event.data?.op === "b1released") { worker.removeEventListener("message", listen); resolve(event.data); } };
          worker.addEventListener("message", listen);
        });
        worker.postMessage({ op: "b1release" });
        return await ack;
      })()`);
      assert.equal(released.hadHold, true, `the release found no held answer: ${JSON.stringify(released)}`);
      const aOutcome = await page.evaluate(`(() => window.__b1cASettled)()`);
      assert.equal(aOutcome.ok, false, `A resolved instead of being superseded: ${JSON.stringify(aOutcome)}`);
      assert.equal(aOutcome.code, VIDEO_ERROR_SUPERSEDED, `A's retirement code: ${JSON.stringify(aOutcome)}`);
      assert.equal(await page.evaluate(`(() => window.__b1cACount)()`), 1, `A settled more than once`);
      assert.equal(await page.evaluate(`(() => window.__b1cBCount)()`), 1, `B settled more than once`);
      const after = await b1Counts();
      assert.equal(after.openedLog.length, 3, `opened log after both settled: ${JSON.stringify(after.openedLog)}`);
      const aReply = after.openedLog.find((entry) => entry.id === armed.aRequest.id) ?? null;
      assert.ok(aReply !== null, `A's opened reply is missing: ${JSON.stringify(after.openedLog)}`);
      assert.equal(aReply.ok, false, `A's forwarded reply: ${JSON.stringify(aReply)}`);
      assert.equal(aReply.code, VIDEO_ERROR_SUPERSEDED, `A's forwarded reply code: ${JSON.stringify(aReply)}`);
      const bReplyAfter = after.openedLog.find((entry) => entry.id === bOpen.bRequest.id) ?? null;
      assert.equal(bReplyAfter?.code, newerRequest.code, `B's own reply moved: ${JSON.stringify(bReplyAfter)}`);

      // Preservation before any recovery show: the accepted seed's full
      // metadata, shown claim, callback ownership, physical publication
      // and zero decode delta, plus the same-module selection.
      const currentMeta = await page.evaluate(`(() => window.__video.metadata)()`);
      assert.deepEqual(currentMeta, seedMeta, `the seed's full metadata moved: ${JSON.stringify(currentMeta)}`);
      assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), 3, `the seed's shown claim moved`);
      assert.deepEqual(await page.evaluate(`(() => window.__b1cEvents.slice())()`), [3],
        `the seed's callback ownership moved: ${JSON.stringify(await page.evaluate(`(() => window.__b1cEvents.slice())()`))}`);
      const decodesAfterRefusals = (await b1Counts()).decodes;
      assert.equal(decodesAfterRefusals, decodesSeed,
        `a decode submission crossed the refusals: seed ${decodesSeed} now ${decodesAfterRefusals}`);
      const probe2 = await b1SelectionProbe(probeNonce += 1);
      assert.equal(probe2.parse, "ok", `the post-race probe's parse: ${JSON.stringify(probe2)}`);
      assert.equal(probe2.selection, 3, `the native selection moved during the race: ${JSON.stringify(probe2)}`);
      assert.equal(probe2.numSlices, FRAMES, `the post-race numSlices: ${JSON.stringify(probe2)}`);
      assert.equal(probe2.initializerCalls, 1, `the initializer was re-invoked: ${JSON.stringify(probe2)}`);
      // The physical publication, read without issuing any show.
      const heldWitness = await waveWitness(canvasId, 3, null);
      assert.equal(heldWitness.snapshot.presentedIndex, seedWitness.snapshot.presentedIndex,
        `the publication's presented index moved: ${JSON.stringify(heldWitness.snapshot)}`);
      assert.equal(heldWitness.snapshot.canvasRevision, seedWitness.snapshot.canvasRevision,
        `the publication's revision moved: ${JSON.stringify({ held: heldWitness.snapshot, before: seedWitness.snapshot })}`);
      assert.equal(heldWitness.snapshot.hash, seedWitness.snapshot.hash, `the worker's bitmap changed: ${JSON.stringify(heldWitness.snapshot)}`);
      assert.equal(heldWitness.dom.hash, seedWitness.dom.hash, `the DOM bitmap changed: ${JSON.stringify(heldWitness.dom)}`);
      const identityStill = await waitforCode(page, 3, 6, canvasId);
      assert.equal(identityStill.ok, true, `the canvas no longer shows the seed's frame 3: ${JSON.stringify(identityStill)}`);

      // The changed public resize 64x48 at DPR1, correlated with its own
      // issued geometry: a real production acknowledgement that republishes
      // the committed seed frame with zero decode submissions.
      const resizeIssued = await page.evaluate(`(async () => {
        const worker = window.__videoWorker;
        const ack = new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error("the resize acknowledgement timed out")), 60_000);
          const listen = (event) => { if (event.data?.type === "presented") { clearTimeout(timer); worker.removeEventListener("message", listen); resolve(event.data); } };
          worker.addEventListener("message", listen);
        });
        window.__video.resize(64, 48, 1);
        return { ack: await ack, request: window.__b1cRequests.at(-1) ?? null };
      })()`);
      assert.ok(resizeIssued.request !== null && resizeIssued.request.type === "resize",
        `the resize request was not observed: ${JSON.stringify(resizeIssued.request)}`);
      assert.equal(resizeIssued.request.cssWidth, 64, `the resize request width: ${JSON.stringify(resizeIssued.request)}`);
      assert.equal(resizeIssued.request.cssHeight, 48, `the resize request height: ${JSON.stringify(resizeIssued.request)}`);
      assert.equal(resizeIssued.request.dpr, 1, `the resize request dpr: ${JSON.stringify(resizeIssued.request)}`);
      assert.equal(resizeIssued.ack.geometry, resizeIssued.request.geometry,
        `the acknowledgement is not this resize's: ${JSON.stringify({ ack: resizeIssued.ack, request: resizeIssued.request })}`);
      assert.equal(resizeIssued.ack.ok, true, `the resize refused: ${JSON.stringify(resizeIssued.ack)}`);
      assert.equal(resizeIssued.ack.changed, true, `a changed resize reported no change: ${JSON.stringify(resizeIssued.ack)}`);
      assert.equal(resizeIssued.ack.epoch, seedEpoch,
        `the acknowledgement's epoch is not the seed's actual accepted epoch: ${JSON.stringify({ ack: resizeIssued.ack, seedEpoch })}`);
      assert.equal(resizeIssued.ack.presentedIndex, 3, `the acknowledgement lost the presented index: ${JSON.stringify(resizeIssued.ack)}`);
      assert.ok(resizeIssued.ack.canvasRevision > seedWitness.snapshot.canvasRevision,
        `the changed resize's publication revision: ${JSON.stringify({ ack: resizeIssued.ack, before: seedWitness.snapshot })}`);
      const decodesAfterResize = (await b1Counts()).decodes;
      assert.equal(decodesAfterResize, decodesSeed,
        `the changed resize submitted a decode: seed ${decodesSeed} now ${decodesAfterResize}`);
      const probe3 = await b1SelectionProbe(probeNonce += 1);
      assert.equal(probe3.parse, "ok", `the post-resize probe's parse: ${JSON.stringify(probe3)}`);
      assert.equal(probe3.selection, 3, `the native selection moved after the resize: ${JSON.stringify(probe3)}`);
      assert.equal(probe3.numSlices, FRAMES, `the post-resize numSlices: ${JSON.stringify(probe3)}`);
      assert.equal(probe3.initializerCalls, 1, `the initializer count moved: ${JSON.stringify(probe3)}`);

      // The qualified 64x48 publication, then the exact bytes: the
      // full-width bitmap equals the top 48 rows of this row's retained
      // seed RGBA, with no rescale, no fit and no recovery show. The
      // identifying block x48..63, y16..31 stays inside this rectangle; a
      // 48-square prefix would be byte-identical to frame0 and is
      // deliberately not the discriminator. The comparison's own hash must
      // also equal this row's qualified resized publication's DOM hash.
      const resized = await waveWitness(canvasId, 3, null);
      assert.equal(resized.snapshot.width, 64, `the worker extent width: ${JSON.stringify(resized.snapshot)}`);
      assert.equal(resized.snapshot.height, 48, `the worker extent height: ${JSON.stringify(resized.snapshot)}`);
      assert.equal(resized.dom.width, 64, `the DOM extent width: ${JSON.stringify(resized.dom)}`);
      assert.equal(resized.dom.height, 48, `the DOM extent height: ${JSON.stringify(resized.dom)}`);
      const crop = await page.evaluate(`(async () => {
        const canvas = document.getElementById(${JSON.stringify(canvasId)});
        if (canvas.width !== 64 || canvas.height !== 48) {
          return { ok: false, stage: "extent", width: canvas.width, height: canvas.height };
        }
        const reader = document.createElement("canvas"); reader.width = 64; reader.height = 48;
        const context = reader.getContext("2d", { willReadFrequently: true });
        context.drawImage(canvas, 0, 0);
        const rgba = context.getImageData(0, 0, 64, 48).data;
        const seed = window.__b1cSeedRgba;
        let differences = 0;
        const first = [];
        for (let y = 0; y < 48; y += 1) {
          for (let x = 0; x < 64; x += 1) {
            for (let channel = 0; channel < 4; channel += 1) {
              const at = (y * 64 + x) * 4 + channel;
              if (rgba[at] !== seed[at]) {
                differences += 1;
                if (first.length < 8) first.push({ x, y, channel, resized: rgba[at], seed: seed[at] });
              }
            }
          }
        }
        const digest = await crypto.subtle.digest("SHA-256", rgba);
        return { ok: differences === 0, differences, first,
          hash: Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, "0")).join("") };
      })()`);
      assert.equal(crop.hash, resized.dom.hash,
        `the compared bytes are not this row's qualified resized publication: ${JSON.stringify({ crop, resized: resized.dom })}`);
      assert.equal(crop.ok, true, `the 64x48 publication is not the seed's top 48 rows: ${JSON.stringify(crop)}`);
      assert.deepEqual(await page.evaluate(`(() => window.__b1cEvents.slice())()`), [3],
        `the seed's callback ownership moved after the resize: ${JSON.stringify(await page.evaluate(`(() => window.__b1cEvents.slice())()`))}`);
      // Clean close and explicit supplied-worker termination.
      await page.evaluate(`(() => { window.__video.close(); window.__videoWorker?.terminate(); return true; })()`);
    };

    // The five concrete inputs. The valid held candidates reuse the single
    // identity instance and raw clip; the invalid newer candidates are the
    // four-byte malformed Part 10 body, the invalid raw UID and the empty
    // attached instance. Each row's request record binds the posted input
    // facts the helper must actually observe, so empty and nonempty
    // instance rows cannot masquerade as each other.
    const B1C_SEED_INSTANCE = `{ instance: new Uint8Array(await (await fetch("/instance?name=single")).arrayBuffer()) }`;
    const B1C_MALFORMED_INSTANCE = `{ instance: new Uint8Array([1, 2, 3, 4]) }`;
    const B1C_INVALID_RAW = `{ uid: "1.2.840.10008.1.2", bitsStored: 8, bytes: new Uint8Array(await (await fetch("/clip")).arrayBuffer()) }`;
    const B1C_EMPTY_INSTANCE = `{ instance: new Uint8Array(0) }`;
    // The B2a load shapes: loadVideo names its input options, while
    // source.open takes a bare stream or an exact instance wrapper.
    const B2_LOAD_RAW = `{ stream: { uid: "${STREAM_UID}", bitsStored: 8, bytes: new Uint8Array(await (await fetch("/clip")).arrayBuffer()) } }`;
    const B2_LOAD_CROP = `{ instance: new Uint8Array(await (await fetch("/instance?name=crop")).arrayBuffer()) }`;
    const B2_OPEN_CROP = `{ instance: new Uint8Array(await (await fetch("/instance?name=crop")).arrayBuffer()) }`;
    const B1C_MALFORMED_REQUEST = { kind: 1, byteLength: 4, code: VIDEO_INSTANCE_CODE };
    const B1C_INVALID_RAW_REQUEST = { kind: 0, byteLength: 3701, uid: "1.2.840.10008.1.2", bitsStored: 8, code: 1 };
    const B1C_EMPTY_REQUEST = { kind: 1, byteLength: 0, code: VIDEO_INSTANCE_CODE };
    // The wave B3a invalid raw's recognised nonvideo UID, Implicit VR
    // Little Endian, so the newer shape-valid raw candidate's refusal is
    // the native NotVideo one and never a JavaScript shape refusal.
    const B3_NONVIDEO_UID = "1.2.840.10008.1.2";

    await check("waveB1c an empty newer instance refuses native Instance20 over a held raw candidate while the seed's selection and pixels survive", async () => {
      await b1InvalidRace({ canvasId: "b1ccanvas", seedOpen: B1C_SEED_INSTANCE, heldOpen: B1_RAW_OPEN, heldKind: 0,
        newerOpen: B1C_EMPTY_INSTANCE, newerRequest: B1C_EMPTY_REQUEST });
    });

    await check("waveB1d a nonempty malformed newer instance refuses native Instance20 over a held raw candidate", async () => {
      await b1InvalidRace({ canvasId: "b1dcanvas1", seedOpen: B1C_SEED_INSTANCE, heldOpen: B1_RAW_OPEN, heldKind: 0,
        newerOpen: B1C_MALFORMED_INSTANCE, newerRequest: B1C_MALFORMED_REQUEST });
    });

    await check("waveB1d a nonempty malformed newer instance refuses native Instance20 over a held instance candidate", async () => {
      await b1InvalidRace({ canvasId: "b1dcanvas2", seedOpen: B1C_SEED_INSTANCE, heldOpen: B1_INSTANCE_OPEN, heldKind: 1,
        newerOpen: B1C_MALFORMED_INSTANCE, newerRequest: B1C_MALFORMED_REQUEST });
    });

    await check("waveB1d an invalid raw newer candidate refuses native NotVideo over a held instance candidate", async () => {
      await b1InvalidRace({ canvasId: "b1dcanvas3", seedOpen: B1C_SEED_INSTANCE, heldOpen: B1_INSTANCE_OPEN, heldKind: 1,
        newerOpen: B1C_INVALID_RAW, newerRequest: B1C_INVALID_RAW_REQUEST });
    });

    await check("waveB1d an empty newer instance refuses native Instance20 over a held instance candidate", async () => {
      await b1InvalidRace({ canvasId: "b1dcanvas4", seedOpen: B1C_SEED_INSTANCE, heldOpen: B1_INSTANCE_OPEN, heldKind: 1,
        newerOpen: B1C_EMPTY_INSTANCE, newerRequest: B1C_EMPTY_REQUEST });
    });

    /**
     * One B2a held-copy replacement row: A's first show2 has its actual
     * copy held after the real copyTo resolved, B replaces A through the
     * opposite input and publishes its own first show2, A's held show
     * settles Superseded16 before the release, and the release closes
     * A's exact frame exactly once without touching B's publication. The
     * changed 64x48 resize then republishes B's own retained frame with
     * zero decode submissions before any recovery show proves operation.
     * Every original shown reply is recorded by request id beside the
     * unchanged forwarding, the copied named ring events the public
     * listener delivered are compared complete after the late close and
     * the resize, and the row's own source and supplied worker are closed
     * and terminated in a finally on success, on a failed load and on any
     * assertion. A failing row keeps its original failure and a passing
     * row fails on any cleanup error, by a named cleanup assertion; the
     * row's pending waits register their disposal before their stimulus
     * and are disposed by the same finally. The two concrete rows below
     * are the callers.
     */
    const b2CopyRace = async ({ canvasId, aOpen, aSamples, bOpen, bSamples, bIdentity }) => {
      // The row's original failure, if any, and any failure of the row's
      // own cleanup. The primary error is never replaced by the cleanup
      // error, and an otherwise passing row fails on a cleanup error.
      let primaryError = null;
      let cleanupProblem = null;
      try {
      // One fresh canvas, one supplied support-and-copy wrapper worker on
      // the delegating selection shim, and A's own open through its actual
      // production input.
      await waveCanvas(canvasId);
      const seed = await page.evaluate(`(async () => {
        const { loadVideo } = await import("/lib/video.js");
        const aInput = ${aOpen};
        const canvas = document.getElementById(${JSON.stringify(canvasId)});
        window.__videoWorker = new Worker("/b2.mjs", { type: "module" });
        // This row's own resources, captured before the load can fail so
        // the row's finally closes what THIS row created, never a previous
        // row's through stale globals: the supplied worker exists from
        // here, the source joins it only when loadVideo returned one.
        window.__b2Row = { worker: window.__videoWorker, source: null };
        const source = await loadVideo({ canvas, moduleUrl: "/b1-selection-glue.mjs", ...aInput,
          worker: () => window.__videoWorker });
        window.__video = source;
        window.__b2Row.source = source;
        return { samples: source.samples, visibleWidth: source.metadata?.visibleWidth,
          visibleHeight: source.metadata?.visibleHeight };
      })()`);
      assert.equal(seed.samples, aSamples, `A's samples: ${JSON.stringify(seed)}`);
      const aEpochFacts = await b1Counts();
      assert.equal(aEpochFacts.openedLog.length, 1, `opened log after A: ${JSON.stringify(aEpochFacts.openedLog)}`);
      assert.equal(aEpochFacts.openedLog[0].ok, true, `A's opened reply: ${JSON.stringify(aEpochFacts.openedLog)}`);
      const aEpoch = aEpochFacts.openedLog[0].epoch;
      assert.equal(typeof aEpoch, "number", `A's actual opened epoch: ${JSON.stringify(aEpochFacts.openedLog)}`);

      // The frame, ring and request traces are registered before A's first
      // show, and A's own show recorder is attached at issue. The row's
      // pending-wait list and its one small wait factory are installed
      // here too: every B2a wait registers its disposal before its
      // stimulus, deregisters on either settlement, and whatever is still
      // pending after a failed row is disposed by the row's finally, so
      // no listener or timeout can outlive the row into the next one.
      await page.evaluate(`(() => {
        window.__b2Events = []; window.__b2Ring = []; window.__b2Requests = [];
        window.__b2Pending = [];
        window.__b2Wait = (worker, describe, deadlineMs, matches) => {
          const pending = window.__b2Pending;
          let timer = null;
          let listen = null;
          const dispose = () => {
            if (timer !== null) { clearTimeout(timer); timer = null; }
            worker.removeEventListener("message", listen);
          };
          const settle = () => {
            const at = pending.indexOf(dispose);
            if (at >= 0) pending.splice(at, 1);
          };
          const promise = new Promise((resolve, reject) => {
            listen = (event) => {
              if (matches(event.data)) {
                settle();
                dispose();
                resolve(event.data);
              }
            };
            timer = setTimeout(() => {
              settle();
              dispose();
              reject(new Error(describe));
            }, deadlineMs);
            worker.addEventListener("message", listen);
          });
          // The disposer joins the row's pending list now, so a row that
          // fails before this wait settles leaves it to the finally, and
          // a settled wait has already removed itself.
          pending.push(dispose);
          // Both settlements are observed immediately: a wait abandoned by
          // an earlier failure in its own evaluate keeps its original
          // rejection for its awaiter, and its later timeout can never
          // surface as an unhandled rejection in the page.
          promise.then(settle, settle);
          return promise;
        };
        window.__video.onFrame((event) => window.__b2Events.push(event.index));
        // The delivered records are OcelliNamedEvent/VideoNamedEvent whose
        // discriminator is name. Copied JSON-safe facts, bigint sequences
        // and payloads as strings; the delivered objects are never mutated
        // and no event field is invented.
        const jsonSafe = (value) => JSON.parse(JSON.stringify(value,
          (_key, item) => (typeof item === "bigint" ? item.toString() : item)));
        window.__video.onEvents((events) => window.__b2Ring.push(...Array.from(events ?? [], (event) => ({
          name: typeof event?.name === "string" ? event.name : null,
          viewport: typeof event?.viewport === "number" ? event.viewport : null,
          seq: typeof event?.seq === "bigint" ? event.seq.toString() : null,
          payload: event?.payload === null || event?.payload === undefined
            ? null : jsonSafe(event.payload),
        }))));
        return true;
      })()`);
      const armed = await page.evaluate(`(async () => {
        const worker = window.__videoWorker;
        // Both waits register their disposal before b2arm is posted, and
        // both listeners exist before any stimulus, so no notice can
        // arrive into an unregistered window.
        const held = window.__b2Wait(worker, "the reached-copy-hold notice never arrived", 60_000,
          (data) => data?.op === "b2held");
        const armedAck = window.__b2Wait(worker, "the b2armed acknowledgement timed out", 30_000,
          (data) => data?.op === "b2armed");
        const originalPost = worker.postMessage.bind(worker);
        worker.postMessage = (message, transfer) => {
          if (message?.type === "open") window.__b2Requests.push({ type: "open", id: message.id, kind: message.input?.kind === "instance" ? 1 : 0, intent: message.intent });
          if (message?.type === "show") window.__b2Requests.push({ type: "show", id: message.id, index: message.index, epoch: message.epoch });
          if (message?.type === "resize") window.__b2Requests.push({ type: "resize", geometry: message.geometry, epoch: message.epoch, cssWidth: message.cssWidth, cssHeight: message.cssHeight, dpr: message.dpr });
          // The payload and its transfer arguments are forwarded exactly
          // as issued, so a future detach-on-send fault cannot hide here.
          return originalPost(message, transfer);
        };
        worker.postMessage({ op: "b2arm" });
        await armedAck;
        const aPromise = window.__video.setFrame(2);
        const aRequest = window.__b2Requests.at(-1) ?? null;
        window.__b2ACount = 0;
        window.__b2ASettled = aPromise.then(
          () => { window.__b2ACount += 1; return { ok: true }; },
          (error) => { window.__b2ACount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
        );
        const notice = await held;
        return { notice, aRequest, requests: window.__b2Requests.slice() };
      })()`);
      assert.ok(armed.aRequest !== null && armed.aRequest.type === "show",
        `A's show request was not observed: ${JSON.stringify(armed.requests)}`);
      assert.equal(armed.aRequest.index, 2, `A's show index: ${JSON.stringify(armed.aRequest)}`);
      assert.equal(armed.aRequest.epoch, aEpoch, `A's show epoch is not its own: ${JSON.stringify(armed.aRequest)}`);
      assert.equal(armed.requests.filter((request) => request.type === "show").length, 1,
        `A's show request is not the only one issued: ${JSON.stringify(armed.requests)}`);
      assert.equal(armed.notice.showId, armed.aRequest.id,
        `the held notice does not name A's own show: ${JSON.stringify({ notice: armed.notice, aRequest: armed.aRequest })}`);
      assert.equal(armed.notice.showIndex, 2, `the held notice's show index: ${JSON.stringify(armed.notice)}`);
      assert.equal(armed.notice.showEpoch, aEpoch, `the held notice's show epoch: ${JSON.stringify(armed.notice)}`);
      // The real resolved copy: live properties read at hold time.
      assert.equal(typeof armed.notice.format, "string", `the held frame's format: ${JSON.stringify(armed.notice)}`);
      assert.ok(armed.notice.codedWidth > 0 && armed.notice.codedHeight > 0,
        `the held frame's coded extent: ${JSON.stringify(armed.notice)}`);
      // A's show is still pending and nothing is published for it.
      assert.equal(await page.evaluate(`(() => window.__b2ACount)()`), 0, `A's show settled during the hold`);
      assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), null, `the held first show claimed a publication`);
      assert.deepEqual(await page.evaluate(`(() => window.__b2Events.slice())()`), [], `a frame callback fired during the hold`);
      const holdFrame = await b2FrameStatus();
      assert.equal(holdFrame.held, true, `no held frame object: ${JSON.stringify(holdFrame)}`);
      assert.equal(holdFrame.closeCount, 0, `the held frame was closed during the hold: ${JSON.stringify(holdFrame)}`);
      assert.equal(typeof holdFrame.format, "string", `the held frame is not live: ${JSON.stringify(holdFrame)}`);
      assert.equal(holdFrame.holds, 1, `held copy count: ${JSON.stringify(holdFrame)}`);
      // A owns the live module: same-module selection 2 at A's own table.
      let probeNonce = 0;
      const probeA = await b1SelectionProbe(probeNonce += 1);
      assert.equal(probeA.parse, "ok", `A's probe parse: ${JSON.stringify(probeA)}`);
      assert.equal(probeA.selection, 2, `the same-module selection during A's held show: ${JSON.stringify(probeA)}`);
      assert.equal(probeA.numSlices, aSamples, `the same-module numSlices under A: ${JSON.stringify(probeA)}`);
      assert.equal(probeA.initializerCalls, 1, `the initializer invocation count: ${JSON.stringify(probeA)}`);

      // B replaces A through the opposite actual input. Its own accepted
      // reply is awaited, never inferred from order.
      const opened = await page.evaluate(`(async () => {
        const bPromise = window.__video.open(${bOpen});
        const bRequest = window.__b2Requests.at(-1) ?? null;
        window.__b2BCount = 0;
        window.__b2BSettled = bPromise.then(
          () => { window.__b2BCount += 1; return { ok: true }; },
          (error) => { window.__b2BCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
        );
        await window.__b2BSettled;
        return { samples: window.__video.samples, visibleWidth: window.__video.metadata?.visibleWidth,
          visibleHeight: window.__video.metadata?.visibleHeight, bRequest,
          requests: window.__b2Requests.slice() };
      })()`);
      assert.ok(opened.bRequest !== null && opened.bRequest.type === "open",
        `B's open request was not observed: ${JSON.stringify(opened.requests)}`);
      const bFacts = await b1Counts();
      assert.equal(bFacts.openedLog.length, 2, `opened log after B: ${JSON.stringify(bFacts.openedLog)}`);
      assert.equal(bFacts.openedLog[1].ok, true, `B's opened reply: ${JSON.stringify(bFacts.openedLog)}`);
      const bEpoch = bFacts.openedLog[1].epoch;
      assert.ok(bEpoch !== aEpoch, `B's epoch is not its own against A's ${aEpoch}: ${JSON.stringify(bFacts.openedLog)}`);
      // B's own opened reply is bound to B's own posted input: the same
      // request id and intent the page captured at issue, the kind that
      // input's actual shape implies, and the epoch that reply carries.
      assert.equal(bFacts.openedLog[1].id, opened.bRequest.id,
        `B's opened reply is not its own posted request: ${JSON.stringify({ openedLog: bFacts.openedLog, bRequest: opened.bRequest })}`);
      assert.equal(bFacts.openedLog[1].intent, opened.bRequest.intent,
        `B's opened intent is not its own posted intent: ${JSON.stringify({ openedLog: bFacts.openedLog, bRequest: opened.bRequest })}`);
      assert.equal(opened.bRequest.kind, bSamples === 4 ? 1 : 0,
        `B's posted input kind: ${JSON.stringify(opened.bRequest)}`);
      assert.equal(opened.requests.filter((request) => request.type === "show").length, 1,
        `a second show crossed B's open: ${JSON.stringify(opened.requests)}`);
      assert.equal(opened.samples, bSamples, `B's samples: ${JSON.stringify(opened)}`);
      assert.equal(opened.visibleWidth, bSamples === 4 ? 56 : 64, `B's visible width: ${JSON.stringify(opened)}`);
      assert.equal(opened.visibleHeight, bSamples === 4 ? 56 : 64, `B's visible height: ${JSON.stringify(opened)}`);
      // A's own show settles Superseded16 BEFORE the copy release, within
      // a generous correctness deadline so a lost promise cannot hang the
      // evaluate. The deadline is not a performance measurement.
      const aOutcome = await page.evaluate(`(async () => {
        const settled = await Promise.race([
          window.__b2ASettled,
          new Promise((_, reject) => setTimeout(() => reject(new Error("A's held show did not settle within the correctness deadline")), 90_000)),
        ]);
        return { settled, count: window.__b2ACount };
      })()`);
      assert.equal(aOutcome.settled.ok, false, `A's held show resolved: ${JSON.stringify(aOutcome.settled)}`);
      assert.equal(aOutcome.settled.code, VIDEO_ERROR_SUPERSEDED, `A's retirement code: ${JSON.stringify(aOutcome.settled)}`);
      assert.equal(aOutcome.count, 1, `A settled more than once: ${aOutcome.count}`);
      // A's one actual shown reply, appended by the wrapper beside the
      // unchanged forwarding and keyed by its posted request id: exactly
      // one, refused by code16, with no drained ring bytes, BEFORE the
      // release.
      const aShownFacts = await b1Counts();
      assert.deepEqual(aShownFacts.shownLog,
        [{ id: armed.aRequest.id, index: 2, ok: false, code: VIDEO_ERROR_SUPERSEDED, events: null }],
        `A's shown reply history before the release: ${JSON.stringify(aShownFacts.shownLog)}`);
      // The held frame survives B's decoder replacement live and unclosed.
      const liveAfterB = await b2FrameStatus();
      assert.equal(liveAfterB.closeCount, 0, `B's acceptance closed A's held frame: ${JSON.stringify(liveAfterB)}`);
      assert.equal(typeof liveAfterB.format, "string", `the held frame is not live after B: ${JSON.stringify(liveAfterB)}`);

      // B's own first show2: the same index and its own first generation,
      // with its own posted show request captured at issue so the shown
      // reply can be bound to it.
      const shown = await page.evaluate(`(async () => {
        const showPromise = window.__video.setFrame(2);
        const request = window.__b2Requests.at(-1) ?? null;
        await showPromise;
        return { shownIndex: window.__video.shownIndex, request };
      })()`);
      assert.equal(shown.shownIndex, 2, `B's first show settled on ${shown.shownIndex}`);
      assert.ok(shown.request !== null && shown.request.type === "show",
        `B's show request was not observed: ${JSON.stringify(shown.request)}`);
      assert.equal(shown.request.index, 2, `B's show request index: ${JSON.stringify(shown.request)}`);
      assert.equal(shown.request.epoch, bEpoch, `B's show request epoch is not its own: ${JSON.stringify(shown.request)}`);
      // The qualified physical publication of B's frame 2, opaque, before
      // anything is read from the canvas.
      const bWitness = await waveWitness(canvasId, 2, null);
      assert.equal(bWitness.snapshot.width, GOLD.pattern.size, `B's worker extent width: ${JSON.stringify(bWitness.snapshot)}`);
      assert.equal(bWitness.snapshot.height, GOLD.pattern.size, `B's worker extent height: ${JSON.stringify(bWitness.snapshot)}`);
      if (bIdentity) {
        // The identity clip's frame 2 carries the embedded pattern code.
        const identity = await waitforCode(page, 2, 30, canvasId);
        assert.equal(identity.ok, true, `B's frame 2 identity: ${JSON.stringify(identity)}`);
      }
      // B owns the live module: same-module selection 2 at B's own table.
      const probeB = await b1SelectionProbe(probeNonce += 1);
      assert.equal(probeB.parse, "ok", `B's probe parse: ${JSON.stringify(probeB)}`);
      assert.equal(probeB.selection, 2, `the same-module selection after B's show: ${JSON.stringify(probeB)}`);
      assert.equal(probeB.numSlices, bSamples, `the same-module numSlices under B: ${JSON.stringify(probeB)}`);
      assert.equal(probeB.initializerCalls, 1, `the initializer was re-invoked: ${JSON.stringify(probeB)}`);
      // B's own metadata and callback/ring history, retained for the
      // preservation comparisons, and its 64-square RGBA with its hash
      // bound to the qualified publication.
      const bMeta = await page.evaluate(`(() => window.__video.metadata)()`);
      assert.deepEqual(await page.evaluate(`(() => window.__b2Events.slice())()`), [2], `B's frame history: ${JSON.stringify(await page.evaluate(`(() => window.__b2Events.slice())()`))}`);
      const ringAfterShow = await page.evaluate(`(() => window.__b2Ring.slice())()`);
      assert.ok(ringAfterShow.length >= 1, `no ring event after B's publication: ${JSON.stringify(ringAfterShow)}`);
      // The expected actual frame.presented facts in the existing named
      // event schema the public listener delivered: B's show drew at the
      // square publication extent. No decoder-count equivalence to one
      // chunk and no epoch-to-native-generation equivalence is claimed
      // from them.
      const presentedFacts = ringAfterShow.filter((event) => event?.name === "frame.presented");
      assert.ok(presentedFacts.length >= 1,
        `no frame.presented fact after B's publication: ${JSON.stringify(ringAfterShow)}`);
      for (const fact of presentedFacts) {
        assert.equal(typeof fact.viewport, "number", `a presented fact's viewport: ${JSON.stringify(fact)}`);
        assert.equal(typeof fact.seq, "string", `a presented fact's sequence: ${JSON.stringify(fact)}`);
        assert.ok(/^\d+$/.test(fact.seq), `a presented fact's sequence is not a copied bigint: ${JSON.stringify(fact)}`);
        assert.equal(typeof fact.payload?.generation, "number", `a presented fact's generation: ${JSON.stringify(fact)}`);
        assert.equal(fact.payload?.drawnWidth, GOLD.pattern.size, `a presented fact's drawn width: ${JSON.stringify(fact)}`);
        assert.equal(fact.payload?.drawnHeight, GOLD.pattern.size, `a presented fact's drawn height: ${JSON.stringify(fact)}`);
        assert.equal(typeof fact.payload?.flags, "number", `a presented fact's flags: ${JSON.stringify(fact)}`);
      }
      // B's own one successful shown reply, appended beside the unchanged
      // forwarding and bound to its own posted show request.
      const bShownFacts = await b1Counts();
      assert.equal(bShownFacts.shownLog.length, 2,
        `the shown reply history after B's show: ${JSON.stringify(bShownFacts.shownLog)}`);
      const bShown = bShownFacts.shownLog[1];
      assert.equal(bShown.ok, true, `B's shown reply: ${JSON.stringify(bShown)}`);
      assert.equal(bShown.id, shown.request.id,
        `B's shown reply id is not its own posted show: ${JSON.stringify({ shown: bShown, request: shown.request })}`);
      assert.equal(bShown.index, 2, `B's shown reply index: ${JSON.stringify(bShown)}`);
      assert.ok(bShown.events !== null && bShown.events > 0,
        `B's shown reply carried no drained ring facts: ${JSON.stringify(bShown)}`);
      // Exactly one A show and one B show have been posted, by id.
      const requestsAfterB = await page.evaluate(`(() => window.__b2Requests.slice())()`);
      assert.deepEqual(requestsAfterB.filter((request) => request.type === "show").map((request) => request.id),
        [armed.aRequest.id, shown.request.id],
        `the posted show requests: ${JSON.stringify(requestsAfterB)}`);
      // The complete shown reply history so far: exactly A's own refusal
      // and B's own success, nothing else. It is the baseline the late
      // close and the resize must leave unchanged, so a duplicate response
      // with an already-settled promise id cannot hide anywhere.
      const shownHistoryAfterB = bShownFacts.shownLog.slice();
      const decodesBaseline = (await b1Counts()).decodes;
      const bRgba = await page.evaluate(`(async () => {
        const canvas = document.getElementById(${JSON.stringify(canvasId)});
        const reader = document.createElement("canvas"); reader.width = 64; reader.height = 64;
        const context = reader.getContext("2d", { willReadFrequently: true });
        context.drawImage(canvas, 0, 0);
        const rgba = context.getImageData(0, 0, 64, 64).data;
        window.__b2BRgba = Array.from(rgba);
        const digest = await crypto.subtle.digest("SHA-256", rgba);
        return { length: rgba.length,
          hash: Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, "0")).join("") };
      })()`);
      assert.equal(bRgba.length, 64 * 64 * 4, `B's RGBA: ${JSON.stringify(bRgba)}`);
      assert.equal(bRgba.hash, bWitness.dom.hash,
        `the saved B RGBA is not this row's qualified publication: ${JSON.stringify({ bRgba, dom: bWitness.dom })}`);
      // A's held frame is still live and unclosed after B's publication.
      const liveBeforeRelease = await b2FrameStatus();
      assert.equal(liveBeforeRelease.closeCount, 0, `the held frame closed before release: ${JSON.stringify(liveBeforeRelease)}`);
      assert.equal(typeof liveBeforeRelease.format, "string", `the held frame is not live before release: ${JSON.stringify(liveBeforeRelease)}`);

      // Release A's SAME real layout unchanged. The close notice's
      // listener is registered BEFORE the release command is posted, so
      // the causal close event can never arrive into an unregistered
      // window; the release acknowledgement is then awaited.
      const releaseWait = waitForOp("b2frameClosed");
      // The close notice is awaited after the release acknowledgement. The
      // immediate observer here means a rejection in between can never
      // surface as an unhandled Node rejection, while the assertion below
      // still awaits the original result unchanged; the wait's page-side
      // disposer has joined this row's pending list through waitForOp.
      releaseWait.catch(() => {});
      const released = await b2Command("b2release", "b2released");
      assert.equal(released.hadHold, true, `the release found no held copy: ${JSON.stringify(released)}`);
      assert.equal(released.nonce, 1, `the release nonce: ${JSON.stringify(released)}`);
      // The exact held object's actual close, observed causally, then a
      // real worker task roundtrip (the status ask) before any snapshot:
      // a synchronous release acknowledgement is too early.
      const closed = await releaseWait;
      assert.equal(closed.nonce, 1, `the close notice's nonce: ${JSON.stringify(closed)}`);
      assert.equal(closed.closeCount, 1, `the held frame's close count: ${JSON.stringify(closed)}`);
      assert.equal(closed.format, null, `the closed frame kept a format: ${JSON.stringify(closed)}`);
      assert.equal(closed.codedWidth, 0, `the closed frame kept a coded width: ${JSON.stringify(closed)}`);
      assert.equal(closed.codedHeight, 0, `the closed frame kept a coded height: ${JSON.stringify(closed)}`);
      // The task roundtrip barrier, then the exact close count again: a
      // duplicate close would name itself here.
      const afterBarrier = await b2FrameStatus();
      assert.equal(afterBarrier.held, true, `the held frame reference was dropped: ${JSON.stringify(afterBarrier)}`);
      assert.equal(afterBarrier.closeCount, 1, `a duplicate close ran: ${JSON.stringify(afterBarrier)}`);
      assert.equal(afterBarrier.format, null, `the closed frame kept a format: ${JSON.stringify(afterBarrier)}`);
      assert.equal(afterBarrier.codedWidth, 0, `the closed frame kept a coded width: ${JSON.stringify(afterBarrier)}`);
      // A must not settle again or produce another shown response, and B
      // keeps its metadata, selection, claim, pixels, revision, callbacks
      // and ring history unchanged after the late A completion.
      assert.equal(await page.evaluate(`(() => window.__b2ACount)()`), 1, `A settled again after the release`);
      assert.equal(await page.evaluate(`(() => window.__b2BCount)()`), 1, `B settled more than once`);
      const afterReleaseFacts = await b1Counts();
      assert.equal(afterReleaseFacts.openedLog.length, 2, `opened log moved after the release: ${JSON.stringify(afterReleaseFacts.openedLog)}`);
      // The complete shown reply history is unchanged after the late close
      // and the task barrier: no duplicate A response could hide behind
      // the already settled promise, because every original reply is
      // appended by id beside the forwarding.
      assert.deepEqual(afterReleaseFacts.shownLog, shownHistoryAfterB,
        `the shown reply history moved after the late close: ${JSON.stringify(afterReleaseFacts.shownLog)}`);
      const metaAfterRelease = await page.evaluate(`(() => window.__video.metadata)()`);
      assert.deepEqual(metaAfterRelease, bMeta, `B's metadata moved after the release`);
      assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), 2, `B's shown claim moved`);
      assert.deepEqual(await page.evaluate(`(() => window.__b2Events.slice())()`), [2], `B's frame history moved: ${JSON.stringify(await page.evaluate(`(() => window.__b2Events.slice())()`))}`);
      assert.deepEqual(await page.evaluate(`(() => window.__b2Ring.slice())()`), ringAfterShow,
        `B's ring history moved after the late close: ${JSON.stringify(await page.evaluate(`(() => window.__b2Ring.slice())()`))}`);
      const probeAfterRelease = await b1SelectionProbe(probeNonce += 1);
      assert.equal(probeAfterRelease.selection, 2, `the native selection moved after the release: ${JSON.stringify(probeAfterRelease)}`);
      assert.equal(probeAfterRelease.numSlices, bSamples, `the numSlices moved after the release: ${JSON.stringify(probeAfterRelease)}`);
      const heldWitness = await waveWitness(canvasId, 2, null);
      assert.equal(heldWitness.snapshot.presentedIndex, bWitness.snapshot.presentedIndex,
        `the publication's presented index moved: ${JSON.stringify(heldWitness.snapshot)}`);
      assert.equal(heldWitness.snapshot.canvasRevision, bWitness.snapshot.canvasRevision,
        `the publication's revision moved: ${JSON.stringify({ held: heldWitness.snapshot, before: bWitness.snapshot })}`);
      assert.equal(heldWitness.snapshot.hash, bWitness.snapshot.hash, `the worker's bitmap changed: ${JSON.stringify(heldWitness.snapshot)}`);
      assert.equal(heldWitness.dom.hash, bWitness.dom.hash, `the DOM bitmap changed: ${JSON.stringify(heldWitness.dom)}`);

      // The changed public resize 64x48 at DPR1, before any new show, with
      // its own issued geometry correlated to the actual acknowledgement.
      const resizeIssued = await page.evaluate(`(async () => {
        const worker = window.__videoWorker;
        // The presented-acknowledgement listener is registered before the
        // resize, its disposal joins the row's pending list, and its
        // timeout removes its own listener.
        const ack = window.__b2Wait(worker, "the resize acknowledgement timed out", 60_000,
          (data) => data?.type === "presented");
        window.__video.resize(64, 48, 1);
        return { ack: await ack, request: window.__b2Requests.at(-1) ?? null };
      })()`);
      assert.ok(resizeIssued.request !== null && resizeIssued.request.type === "resize",
        `the resize request was not observed: ${JSON.stringify(resizeIssued.request)}`);
      assert.equal(resizeIssued.request.cssWidth, 64, `the resize request width: ${JSON.stringify(resizeIssued.request)}`);
      assert.equal(resizeIssued.request.cssHeight, 48, `the resize request height: ${JSON.stringify(resizeIssued.request)}`);
      assert.equal(resizeIssued.request.dpr, 1, `the resize request dpr: ${JSON.stringify(resizeIssued.request)}`);
      assert.equal(resizeIssued.ack.geometry, resizeIssued.request.geometry,
        `the acknowledgement is not this resize's: ${JSON.stringify({ ack: resizeIssued.ack, request: resizeIssued.request })}`);
      assert.equal(resizeIssued.ack.ok, true, `the resize refused: ${JSON.stringify(resizeIssued.ack)}`);
      assert.equal(resizeIssued.ack.changed, true, `a changed resize reported no change: ${JSON.stringify(resizeIssued.ack)}`);
      assert.equal(resizeIssued.ack.epoch, bEpoch,
        `the acknowledgement's epoch is not B's actual accepted epoch: ${JSON.stringify({ ack: resizeIssued.ack, bEpoch })}`);
      assert.equal(resizeIssued.ack.presentedIndex, 2, `the acknowledgement lost the presented index: ${JSON.stringify(resizeIssued.ack)}`);
      assert.ok(resizeIssued.ack.canvasRevision > bWitness.snapshot.canvasRevision,
        `the changed resize's publication revision: ${JSON.stringify({ ack: resizeIssued.ack, before: bWitness.snapshot })}`);
      // Zero actual decode submissions from after B's show through the
      // late release and this resize.
      const decodesAfterResize = (await b1Counts()).decodes;
      assert.equal(decodesAfterResize, decodesBaseline,
        `a decode submission crossed the release or resize: baseline ${decodesBaseline} now ${decodesAfterResize}`);
      const probeAfterResize = await b1SelectionProbe(probeNonce += 1);
      assert.equal(probeAfterResize.selection, 2, `the native selection moved after the resize: ${JSON.stringify(probeAfterResize)}`);
      assert.equal(probeAfterResize.numSlices, bSamples, `the numSlices moved after the resize: ${JSON.stringify(probeAfterResize)}`);
      // The opaque qualified 64x48 publication, then the exact bytes: the
      // full-width bitmap equals the top 48 rows of this row's saved B
      // RGBA, with no rescale, no fit and no recovery show. Identity
      // sample2's nonzero right marker and crop's opaque right border both
      // stay inside the prefix, so a wrong source cannot pass.
      const resized = await waveWitness(canvasId, 2, null);
      assert.equal(resized.snapshot.width, 64, `the worker extent width: ${JSON.stringify(resized.snapshot)}`);
      assert.equal(resized.snapshot.height, 48, `the worker extent height: ${JSON.stringify(resized.snapshot)}`);
      assert.equal(resized.dom.width, 64, `the DOM extent width: ${JSON.stringify(resized.dom)}`);
      assert.equal(resized.dom.height, 48, `the DOM extent height: ${JSON.stringify(resized.dom)}`);
      const crop = await page.evaluate(`(async () => {
        const canvas = document.getElementById(${JSON.stringify(canvasId)});
        if (canvas.width !== 64 || canvas.height !== 48) {
          return { ok: false, stage: "extent", width: canvas.width, height: canvas.height };
        }
        const reader = document.createElement("canvas"); reader.width = 64; reader.height = 48;
        const context = reader.getContext("2d", { willReadFrequently: true });
        context.drawImage(canvas, 0, 0);
        const rgba = context.getImageData(0, 0, 64, 48).data;
        const saved = window.__b2BRgba;
        let differences = 0;
        const first = [];
        for (let y = 0; y < 48; y += 1) {
          for (let x = 0; x < 64; x += 1) {
            for (let channel = 0; channel < 4; channel += 1) {
              const at = (y * 64 + x) * 4 + channel;
              if (rgba[at] !== saved[at]) {
                differences += 1;
                if (first.length < 8) first.push({ x, y, channel, resized: rgba[at], saved: saved[at] });
              }
            }
          }
        }
        const digest = await crypto.subtle.digest("SHA-256", rgba);
        return { ok: differences === 0, differences, first,
          hash: Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, "0")).join("") };
      })()`);
      assert.equal(crop.hash, resized.dom.hash,
        `the compared bytes are not this row's qualified resized publication: ${JSON.stringify({ crop, resized: resized.dom })}`);
      assert.equal(crop.ok, true, `the 64x48 publication is not B's top 48 rows: ${JSON.stringify(crop)}`);
      assert.deepEqual(await page.evaluate(`(() => window.__b2Events.slice())()`), [2],
        `B's frame history moved after the resize: ${JSON.stringify(await page.evaluate(`(() => window.__b2Events.slice())()`))}`);
      // The resize's presented acknowledgement carries no events field and
      // both public histories stay unchanged through it; any later ring
      // drainage belongs to the recovery show below, so no one-event total
      // is asserted for it in advance.
      const shownHistoryAfterResize = (await b1Counts()).shownLog;
      assert.deepEqual(shownHistoryAfterResize, shownHistoryAfterB,
        `the shown reply history moved after the resize: ${JSON.stringify(shownHistoryAfterResize)}`);
      assert.deepEqual(await page.evaluate(`(() => window.__b2Ring.slice())()`), ringAfterShow,
        `B's ring history moved after the resize: ${JSON.stringify(await page.evaluate(`(() => window.__b2Ring.slice())()`))}`);

      // Only now, after every preservation assertion, a distinct B show
      // proves continued operation. The embedded-code reader is defined
      // only at the pattern's square extent, so after the changed resize
      // the qualified publication witness and the frame history are the
      // continued-operation proof, not a scaled code read.
      const shownAgain = await page.evaluate(`(async () => { await window.__video.setFrame(3); return window.__video.shownIndex; })()`);
      assert.equal(shownAgain, 3, `the recovery show settled on ${shownAgain}`);
      await waveWitness(canvasId, 3, null);
      assert.deepEqual(await page.evaluate(`(() => window.__b2Events.slice())()`), [2, 3],
        `B's frame history after the recovery show: ${JSON.stringify(await page.evaluate(`(() => window.__b2Events.slice())()`))}`);
      } catch (error) {
        primaryError = error;
      } finally {
        // First, dispose whatever row-owned waits are still pending, so a
        // failed setup cannot leave a listener or timer in the page: the
        // reached-hold wait abandoned by an arm failure is the case the
        // review named.
        let disposed = null;
        try {
          disposed = await page.evaluate(`(() => {
            const pending = window.__b2Pending ?? [];
            window.__b2Pending = [];
            let ran = 0;
            const failures = [];
            for (const dispose of pending.splice(0)) {
              // A spent disposer is idempotent. A throwing one is counted
              // honestly so an otherwise passing row can fail on it
              // below; it never blocks the rest of the drain or the
              // row's own close and terminate.
              try { dispose(); ran += 1; } catch (error) {
                failures.push(String(error?.message ?? error));
              }
            }
            return { ran, failures };
          })()`);
        } catch (disposalError) {
          if (cleanupProblem === null) {
            cleanupProblem = `the pending-wait disposal ask failed: ${disposalError instanceof Error ? disposalError.message : String(disposalError)}`;
          }
          console.log(`f241-b2a-cleanup2 disposal ask failed: ${disposalError instanceof Error ? disposalError.message : String(disposalError)}`);
        }
        if (disposed !== null && disposed.failures.length > 0 && cleanupProblem === null) {
          cleanupProblem = `the pending-wait disposal threw: ${JSON.stringify(disposed.failures)}`;
        }
        // This row's own cleanup, on every path: success, failed load or
        // any assertion. The resources were captured at creation, so a
        // failed load can never close a previous row's source through
        // stale globals. The source is closed when available and the
        // supplied worker is always terminated, even when the close
        // throws. Cleanup failures do not replace the primary failure,
        // and an otherwise passing row fails on them below.
        let cleanup = null;
        try {
          cleanup = await page.evaluate(`(() => {
            const row = window.__b2Row;
            window.__b2Row = null;
            if (row === null || row === undefined) {
              return { hadSource: false, hadWorker: false, closeError: null, terminateError: null };
            }
            let closeError = null;
            if (row.source !== null && row.source !== undefined) {
              try { row.source.close(); } catch (error) { closeError = String(error?.message ?? error); }
            }
            let terminateError = null;
            if (row.worker !== null && row.worker !== undefined) {
              try { row.worker.terminate(); } catch (error) { terminateError = String(error?.message ?? error); }
            }
            return { hadSource: row.source !== null && row.source !== undefined,
              hadWorker: row.worker !== null && row.worker !== undefined, closeError, terminateError };
          })()`);
        } catch (cleanupError) {
          if (cleanupProblem === null) {
            cleanupProblem = `the cleanup ask failed: ${cleanupError instanceof Error ? cleanupError.message : String(cleanupError)}`;
          }
          console.log(`f241-b2a-cleanup2 cleanup ask failed: ${cleanupError instanceof Error ? cleanupError.message : String(cleanupError)}`);
        }
        if (cleanup !== null) {
          if (cleanup.closeError !== null || cleanup.terminateError !== null) {
            if (cleanupProblem === null) {
              cleanupProblem = `close error ${JSON.stringify(cleanup.closeError)}, terminate error ${JSON.stringify(cleanup.terminateError)}`;
            }
          }
          console.log(`f241-b2a-cleanup2 row cleanup: ${JSON.stringify({ ...cleanup, disposed })}`);
        }
      }
      // A failing row keeps its original failure, with the cleanup
      // evidence logged beside it in the finally. An otherwise passing row
      // MUST fail when its own cleanup failed, by this named cleanup
      // assertion.
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-b2a-cleanup2 cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    };

    await check("waveB2a raw A's first held show2 copy retires while instance crop4 B publishes its own first show2", async () => {
      await b2CopyRace({ canvasId: "b2canvas1", aOpen: B2_LOAD_RAW, aSamples: FRAMES,
        bOpen: B2_OPEN_CROP, bSamples: 4, bIdentity: false });
    });

    await check("waveB2a instance crop4 A's first held show2 copy retires while raw B publishes its own first show2", async () => {
      await b2CopyRace({ canvasId: "b2canvas2", aOpen: B2_LOAD_CROP, aSamples: 4,
        bOpen: B1_RAW_OPEN, bSamples: FRAMES, bIdentity: true });
    });

    /**
     * The fixture-derived source-class discriminator for one already
     * qualified publication, D3. The identity clip carries neutral
     * chroma, so the unwindowed per-channel conversion publishes
     * R=G=B everywhere and any R!=G or G!=B pixel is chromatic, while
     * the crop clip's testsrc2 content is coloured. The predicate is
     * the count itself, raw zero and crop more than zero, never an
     * exact production count or a decoder parity claim. The read is
     * bound to this row's own canvas extent and to the qualified DOM
     * hash of the witness it classifies, so a foreign canvas or a
     * stale bitmap cannot satisfy it.
     */
    const chromaClass = async (canvasId, domHash, width, height) => page.evaluate(async ({ canvasId, domHash, width, height }) => {
      const canvas = document.getElementById(canvasId);
      if (canvas === null) {
        return { ok: false, stage: "canvas" };
      }
      if (canvas.width !== width || canvas.height !== height) {
        return { ok: false, stage: "extent", width: canvas.width, height: canvas.height };
      }
      const reader = document.createElement("canvas");
      reader.width = width;
      reader.height = height;
      const context = reader.getContext("2d", { willReadFrequently: true });
      context.drawImage(canvas, 0, 0);
      const rgba = context.getImageData(0, 0, width, height).data;
      const digest = await crypto.subtle.digest("SHA-256", rgba);
      const hash = Array.from(new Uint8Array(digest), (n) => n.toString(16).padStart(2, "0")).join("");
      if (hash !== domHash) {
        return { ok: false, stage: "hash", hash, domHash };
      }
      let chromatic = 0;
      let opaque = 0;
      for (let pixel = 0; pixel < rgba.length; pixel += 4) {
        if (rgba[pixel + 3] === 255) opaque += 1;
        if (rgba[pixel] !== rgba[pixel + 1] || rgba[pixel + 1] !== rgba[pixel + 2]) chromatic += 1;
      }
      return { ok: true, chromatic, opaque, total: width * height, hash };
    }, { canvasId, domHash, width, height });

    const assertChromaClass = async (canvasId, witness, expectChromatic) => {
      const observed = await chromaClass(canvasId, witness.dom.hash, witness.dom.width, witness.dom.height);
      assert.equal(observed.ok, true, `the source-class read rejected its own witness: ${JSON.stringify(observed)}`);
      assert.equal(observed.opaque, observed.total, `the classified bitmap is not opaque: ${JSON.stringify(observed)}`);
      if (expectChromatic) {
        assert.ok(observed.chromatic > 0,
          `the crop publication carries no chromatic pixel: ${JSON.stringify(observed)}`);
      } else {
        assert.equal(observed.chromatic, 0,
          `the identity publication carries a chromatic pixel: ${JSON.stringify(observed)}`);
      }
      return observed;
    };

    /**
     * One B2b range-ownership row: the accepted source sets a cine range
     * and publishes a qualified frame inside it and saves its accepted
     * facts, named ring history, shown replies and physical witness, a
     * nonempty malformed newer instance then refuses its own native and
     * public Instance20 through the production open while every accepted
     * range, metadata, ring, shown, callback, selection and physical
     * publication observation is re-proved unchanged BEFORE any
     * recovery, an unchanged same-tuple public resize then answers with
     * its own geometry-correlated acknowledgement naming the worker's
     * currently accepted epoch and presented index without republishing,
     * and the valid opposite source finally adopts through the same
     * public open, where the adoption itself clears the range getter
     * even when the old range stays numerically valid in the new table.
     * Each publication is classified by the fixture-derived chroma
     * predicate bound to its own qualified witness. The prior range's
     * local getter and each operation's own opened reply are the range
     * oracle: no native range field is invented, no support-query fake
     * or error stands in for the refusal, and no show is required to be
     * clamped to the cine range. The row's own canvas, source and
     * supplied worker are captured before the load and closed and
     * terminated in a finally on every path, with the accepted cleanup
     * discipline: the primary error is never replaced, and an otherwise
     * passing row fails on any cleanup error. The two concrete rows
     * below are the callers.
     */
    const b2RangeRow = async ({ canvasId, loadInput, initialSamples, initialVisible,
      range, rangeShowIndex, rangeShowIdentity, seedClassChromatic, adoptionOpen,
      adoptionKind, adoptionSamples, adoptionVisible, adoptionShowIndex,
      adoptionShowIdentity, adoptionClassChromatic, recoveryShowIndex }) => {
      let primaryError = null;
      let cleanupProblem = null;
      try {
        // One fresh canvas, one supplied production wrapper worker on the
        // delegating selection shim, and the accepted source through its
        // actual production load input.
        await waveCanvas(canvasId);
        const seed = await page.evaluate(`(async () => {
          const { loadVideo } = await import("/lib/video.js");
          const input = ${loadInput};
          const canvas = document.getElementById(${JSON.stringify(canvasId)});
          window.__videoWorker = new Worker("/b1.mjs", { type: "module" });
          // This row's own resources, captured before the load can fail so
          // the finally closes what THIS row created, never a previous
          // row's through stale globals: the supplied worker exists from
          // here, the source joins it only when loadVideo returned one.
          window.__b2rRow = { worker: window.__videoWorker, source: null };
          const source = await loadVideo({ canvas, moduleUrl: "/b1-selection-glue.mjs", ...input,
            worker: () => window.__videoWorker });
          window.__video = source;
          window.__b2rRow.source = source;
          return { samples: source.samples, visibleWidth: source.metadata?.visibleWidth,
            visibleHeight: source.metadata?.visibleHeight };
        })()`);
        assert.equal(seed.samples, initialSamples, `the accepted source's samples: ${JSON.stringify(seed)}`);
        assert.equal(seed.visibleWidth, initialVisible, `the accepted source's visible width: ${JSON.stringify(seed)}`);
        assert.equal(seed.visibleHeight, initialVisible, `the accepted source's visible height: ${JSON.stringify(seed)}`);

        // The frame callback, the named ring records and the open, show
        // and resize request records all exist before any show or open
        // below. The ring observer is the accepted B2a pattern: copied
        // JSON-safe facts beside the delivered originals, name and
        // viewport, bigint sequences as strings, payloads JSON-safe,
        // nothing mutated and no field invented. No hold is armed
        // anywhere in this row: the malformed instance must refuse at
        // native preparation without ever reaching the decoder.
        await page.evaluate(`(() => {
          window.__b2rEvents = [];
          window.__video.onFrame((event) => window.__b2rEvents.push(event.index));
          window.__b2rRing = [];
          const jsonSafe = (value) => JSON.parse(JSON.stringify(value,
            (_key, item) => (typeof item === "bigint" ? item.toString() : item)));
          window.__video.onEvents((events) => window.__b2rRing.push(...Array.from(events ?? [], (event) => ({
            name: typeof event?.name === "string" ? event.name : null,
            viewport: typeof event?.viewport === "number" ? event.viewport : null,
            seq: typeof event?.seq === "bigint" ? event.seq.toString() : null,
            payload: event?.payload === null || event?.payload === undefined
              ? null : jsonSafe(event.payload),
          }))));
          window.__b2rRequests = [];
          const originalPost = window.__videoWorker.postMessage.bind(window.__videoWorker);
          window.__videoWorker.postMessage = (message, transfer) => {
            if (message?.type === "open") window.__b2rRequests.push({ type: "open", id: message.id,
              kind: message.input?.kind === "instance" ? 1 : 0, intent: message.intent,
              byteLength: message.input?.bytes?.byteLength ?? null });
            if (message?.type === "show") window.__b2rRequests.push({ type: "show", id: message.id,
              index: message.index, epoch: message.epoch });
            if (message?.type === "resize") window.__b2rRequests.push({ type: "resize", geometry: message.geometry,
              epoch: message.epoch, cssWidth: message.cssWidth, cssHeight: message.cssHeight, dpr: message.dpr });
            // The payload and its transfer arguments are forwarded exactly
            // as issued.
            return originalPost(message, transfer);
          };
          return true;
        })()`);
        assert.equal(await page.evaluate(`(() => window.__b2rRing.length)()`), 0,
          `the ring observer started with records before any show`);

        // The accepted open's own reply, read before any show so the
        // show's posted epoch can be bound to it: one ok entry whose
        // epoch is the accepted source's actual native outcome.
        const openFacts = await b1Counts();
        assert.equal(openFacts.openedLog.length, 1, `opened log after the accepted source: ${JSON.stringify(openFacts.openedLog)}`);
        assert.equal(openFacts.openedLog[0].ok, true, `the accepted source's opened reply: ${JSON.stringify(openFacts.openedLog)}`);
        const acceptedEpoch = openFacts.openedLog[0].epoch;
        assert.equal(typeof acceptedEpoch, "number", `the accepted source's actual opened epoch: ${JSON.stringify(openFacts.openedLog)}`);
        assert.equal(openFacts.supportCalls, 1, `the accepted open's support queries: ${JSON.stringify(openFacts)}`);

        // The accepted source's own cine range, through the public
        // control and read back through the local getter.
        assert.equal(await page.evaluate(`(() => window.__video.frameRange)()`), null,
          `a fresh accepted source already carried a cine range`);
        await page.evaluate(`(() => window.__video.setFrameRange(${JSON.stringify(range)}))()`);
        assert.deepEqual(await page.evaluate(`(() => window.__video.frameRange)()`), range,
          `the range getter did not return the set range`);

        // The qualified publication inside the range, with its own
        // settlement, callback, selection and physical witness, and the
        // nonblack identity read where the source carries the pattern.
        // The posted show request is captured at issue so later barriers
        // can require no additional show by id.
        const seedShow = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(${rangeShowIndex});
          const request = window.__b2rRequests.at(-1) ?? null;
          await promise;
          return { shownIndex: window.__video.shownIndex, frameRange: window.__video.frameRange, request };
        })()`);
        assert.equal(seedShow.shownIndex, rangeShowIndex,
          `the range show settled on ${JSON.stringify(seedShow)}`);
        assert.deepEqual(seedShow.frameRange, range, `the range moved across its own show`);
        assert.ok(seedShow.request !== null && seedShow.request.type === "show",
          `the range show's request was not observed: ${JSON.stringify(seedShow.request)}`);
        assert.equal(seedShow.request.index, rangeShowIndex, `the range show's posted index: ${JSON.stringify(seedShow.request)}`);
        assert.equal(seedShow.request.epoch, acceptedEpoch,
          `the range show was not issued under the recorded accepted epoch: ${JSON.stringify(seedShow.request)}`);
        const seedShowId = seedShow.request.id;
        const seedWitness = await waveWitness(canvasId, rangeShowIndex, null);
        assert.equal(seedWitness.snapshot.width, GOLD.pattern.size,
          `the range publication's worker extent width: ${JSON.stringify(seedWitness.snapshot)}`);
        assert.equal(seedWitness.snapshot.height, GOLD.pattern.size,
          `the range publication's worker extent height: ${JSON.stringify(seedWitness.snapshot)}`);
        if (rangeShowIdentity !== null) {
          const identity = await waitforCode(page, rangeShowIdentity, 30, canvasId);
          assert.equal(identity.ok, true,
            `the range show's frame ${rangeShowIndex} identity: ${JSON.stringify(identity)}`);
        }
        // The accepted publication's own source class, bound to this
        // row's qualified witness: raw identity counts zero chromatic
        // pixels, crop counts more than zero.
        await assertChromaClass(canvasId, seedWitness, seedClassChromatic);
        let probeNonce = 0;
        const probe1 = await b1SelectionProbe(probeNonce += 1);
        assert.equal(probe1.parse, "ok", `the range show's probe parse: ${JSON.stringify(probe1)}`);
        assert.equal(probe1.selection, rangeShowIndex,
          `the same-module selection after the range show: ${JSON.stringify(probe1)}`);
        assert.equal(probe1.numSlices, initialSamples,
          `the same-module numSlices under the accepted source: ${JSON.stringify(probe1)}`);
        assert.equal(probe1.initializerCalls, 1, `the initializer invocation count: ${JSON.stringify(probe1)}`);

        // The accepted facts the refusal must preserve: the shown
        // replies, the decode count and the physical publication. The
        // accepted epoch and its reply were already read above.
        const seedFacts = await b1Counts();
        assert.equal(seedFacts.openedLog.length, 1, `opened log after the accepted source: ${JSON.stringify(seedFacts.openedLog)}`);
        assert.equal(seedFacts.openedLog[0].ok, true, `the accepted source's opened reply: ${JSON.stringify(seedFacts.openedLog)}`);
        assert.equal(seedFacts.supportCalls, 1, `the accepted open's support queries: ${JSON.stringify(seedFacts)}`);
        const seedMeta = await page.evaluate(`(() => window.__video.metadata)()`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2rEvents.slice())()`), [rangeShowIndex],
          `the accepted source's frame history: ${JSON.stringify(await page.evaluate(`(() => window.__b2rEvents.slice())()`))}`);
        // The seed's actual named ring history and shown replies are the
        // preservation baseline. The frame.presented facts in it must be
        // meaningful in the accepted schema, the same facts the B2a rows
        // require.
        const seedRing = await page.evaluate(`(() => window.__b2rRing.slice())()`);
        assert.ok(seedRing.length >= 1, `no named ring record after the seed's publication: ${JSON.stringify(seedRing)}`);
        const presentedFacts = seedRing.filter((event) => event?.name === "frame.presented");
        assert.ok(presentedFacts.length >= 1,
          `no frame.presented fact after the seed's publication: ${JSON.stringify(seedRing)}`);
        for (const fact of presentedFacts) {
          assert.equal(typeof fact.viewport, "number", `a presented fact's viewport: ${JSON.stringify(fact)}`);
          assert.equal(typeof fact.seq, "string", `a presented fact's sequence: ${JSON.stringify(fact)}`);
          assert.ok(/^\d+$/.test(fact.seq), `a presented fact's sequence is not a copied bigint: ${JSON.stringify(fact)}`);
          assert.equal(typeof fact.payload?.generation, "number", `a presented fact's generation: ${JSON.stringify(fact)}`);
          assert.equal(fact.payload?.drawnWidth, GOLD.pattern.size, `a presented fact's drawn width: ${JSON.stringify(fact)}`);
          assert.equal(fact.payload?.drawnHeight, GOLD.pattern.size, `a presented fact's drawn height: ${JSON.stringify(fact)}`);
          assert.equal(typeof fact.payload?.flags, "number", `a presented fact's flags: ${JSON.stringify(fact)}`);
        }
        const shownLogSeed = seedFacts.shownLog.slice();
        assert.equal(shownLogSeed.length, 1, `the seed's shown reply history: ${JSON.stringify(shownLogSeed)}`);
        assert.equal(shownLogSeed[0].ok, true, `the seed's shown reply: ${JSON.stringify(shownLogSeed)}`);
        assert.ok(shownLogSeed[0].events !== null && shownLogSeed[0].events > 0,
          `the seed's shown reply carried no drained ring bytes: ${JSON.stringify(shownLogSeed)}`);
        const decodesSeed = seedFacts.decodes;

        // The nonempty malformed newer instance, exactly four bytes,
        // through the public open. Its own posted request and its own
        // refusal reply are bound by id and intent, and the range getter
        // is read in the same evaluate immediately after the refusal
        // settles.
        const refused = await page.evaluate(`(async () => {
          const promise = window.__video.open({ instance: new Uint8Array([1, 2, 3, 4]) });
          const request = window.__b2rRequests.at(-1) ?? null;
          let settled = null;
          await promise.then(() => { settled = { ok: true }; },
            (error) => { settled = { ok: false, code: error.code, message: String(error.message ?? error) }; });
          return { settled, request, frameRange: window.__video.frameRange,
            shownIndex: window.__video.shownIndex };
        })()`);
        assert.ok(refused.request !== null && typeof refused.request.id === "number",
          `the malformed open's request was not observed: ${JSON.stringify(refused)}`);
        assert.equal(refused.request.kind, 1, `the malformed open's posted kind: ${JSON.stringify(refused.request)}`);
        assert.equal(refused.request.byteLength, 4, `the malformed open's posted byte length: ${JSON.stringify(refused.request)}`);
        assert.equal(refused.settled.ok, false, `the malformed instance resolved: ${JSON.stringify(refused.settled)}`);
        assert.equal(refused.settled.code, VIDEO_INSTANCE_CODE, `the malformed instance's refusal code: ${JSON.stringify(refused.settled)}`);
        assert.deepEqual(refused.frameRange, range,
          `the refused replacement moved the range getter: ${JSON.stringify(refused.frameRange)}`);
        assert.equal(refused.shownIndex, rangeShowIndex,
          `the refused replacement moved the shown claim: ${JSON.stringify(refused)}`);
        const afterRefusal = await b1Counts();
        assert.equal(afterRefusal.openedLog.length, 2, `opened log after the refusal: ${JSON.stringify(afterRefusal.openedLog)}`);
        const refusalReply = afterRefusal.openedLog[1];
        assert.equal(refusalReply.ok, false, `the refusal's forwarded reply: ${JSON.stringify(refusalReply)}`);
        assert.equal(refusalReply.code, VIDEO_INSTANCE_CODE, `the refusal's forwarded code: ${JSON.stringify(refusalReply)}`);
        assert.equal(refusalReply.id, refused.request.id,
          `the refusal reply is not its own posted request: ${JSON.stringify({ reply: refusalReply, request: refused.request })}`);
        assert.equal(refusalReply.intent, refused.request.intent,
          `the refusal reply's intent: ${JSON.stringify({ reply: refusalReply, request: refused.request })}`);
        // The refusal reply's id and intent are its own, and the first
        // log entry still carries the recorded accepted outcome. This is
        // historical record equality: the wrapper only appends, so it
        // proves the log was not rewritten, not a fresh epoch read. The
        // current accepted epoch is observed live through the unchanged
        // resize's own acknowledgement below.
        assert.equal(afterRefusal.openedLog[0].epoch, acceptedEpoch,
          `the opened log's accepted record moved: ${JSON.stringify(afterRefusal.openedLog)}`);
        assert.equal(afterRefusal.supportCalls, 1,
          `the refusal reached the decoder: ${JSON.stringify(afterRefusal)}`);
        assert.equal(afterRefusal.decodes, decodesSeed,
          `a decode submission crossed the refusal: seed ${decodesSeed} now ${afterRefusal.decodes}`);

        // Full preservation before any recovery: metadata, the complete
        // named ring history and shown replies, callbacks, selection and
        // the physical publication.
        assert.deepEqual(await page.evaluate(`(() => window.__video.metadata)()`), seedMeta,
          `the accepted source's metadata moved after the refusal`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2rEvents.slice())()`), [rangeShowIndex],
          `the accepted source's frame history moved after the refusal: ${JSON.stringify(await page.evaluate(`(() => window.__b2rEvents.slice())()`))}`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2rRing.slice())()`), seedRing,
          `the named ring history moved after the refusal: ${JSON.stringify(await page.evaluate(`(() => window.__b2rRing.slice())()`))}`);
        const refusedCounts = await b1Counts();
        assert.deepEqual(refusedCounts.shownLog, shownLogSeed,
          `the shown reply history moved after the refusal: ${JSON.stringify(refusedCounts.shownLog)}`);
        const probe2 = await b1SelectionProbe(probeNonce += 1);
        assert.equal(probe2.parse, "ok", `the post-refusal probe's parse: ${JSON.stringify(probe2)}`);
        assert.equal(probe2.selection, rangeShowIndex, `the native selection moved during the refusal: ${JSON.stringify(probe2)}`);
        assert.equal(probe2.numSlices, initialSamples, `the post-refusal numSlices: ${JSON.stringify(probe2)}`);
        assert.equal(probe2.initializerCalls, 1, `the initializer was re-invoked: ${JSON.stringify(probe2)}`);
        const heldWitness = await waveWitness(canvasId, rangeShowIndex, null);
        assert.equal(heldWitness.snapshot.presentedIndex, seedWitness.snapshot.presentedIndex,
          `the publication's presented index moved: ${JSON.stringify(heldWitness.snapshot)}`);
        assert.equal(heldWitness.snapshot.canvasRevision, seedWitness.snapshot.canvasRevision,
          `the publication's revision moved: ${JSON.stringify({ held: heldWitness.snapshot, before: seedWitness.snapshot })}`);
        assert.equal(heldWitness.snapshot.hash, seedWitness.snapshot.hash,
          `the worker's bitmap changed: ${JSON.stringify(heldWitness.snapshot)}`);
        assert.equal(heldWitness.dom.hash, seedWitness.dom.hash, `the DOM bitmap changed: ${JSON.stringify(heldWitness.dom)}`);

        // The current-epoch observation, D2: a real unchanged public
        // resize at this row's actual same 64-square CSS and DPR1 tuple.
        // Its acknowledgement listener is registered BEFORE the stimulus,
        // so no presented reply can arrive into an unregistered window,
        // and the posted request's own geometry and epoch are recorded by
        // this row's wrapper at issue. The unchanged tuple must report
        // changed false, must not republish or clear the bitmap, must not
        // submit a decode, must not post a new show and must not add a
        // ring or frame callback. The acknowledgement's epoch field is
        // the worker's own live accepted-epoch answer for this correlated
        // geometry, a fresh current observation, never the historical log
        // entry re-read.
        const resizeIssued = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          let timer = null;
          let listen = null;
          const ack = new Promise((resolve, reject) => {
            listen = (event) => {
              if (event.data?.type === "presented") {
                clearTimeout(timer);
                worker.removeEventListener("message", listen);
                resolve(event.data);
              }
            };
            timer = setTimeout(() => {
              worker.removeEventListener("message", listen);
              reject(new Error("the unchanged resize acknowledgement timed out"));
            }, 60_000);
            worker.addEventListener("message", listen);
          });
          // Both settlements are observed immediately, so a synchronous
          // resize failure can never leave the bounded timeout's rejection
          // unhandled, and the listener is disposed on that same path.
          ack.catch(() => {});
          try {
            window.__video.resize(${GOLD.pattern.size}, ${GOLD.pattern.size}, 1);
          } catch (error) {
            clearTimeout(timer);
            worker.removeEventListener("message", listen);
            throw error;
          }
          const request = window.__b2rRequests.at(-1) ?? null;
          return { ack: await ack, request };
        })()`);
        assert.ok(resizeIssued.request !== null && resizeIssued.request.type === "resize",
          `the unchanged resize's request was not observed: ${JSON.stringify(resizeIssued.request)}`);
        assert.equal(typeof resizeIssued.request.geometry, "number",
          `the unchanged resize's geometry: ${JSON.stringify(resizeIssued.request)}`);
        assert.equal(resizeIssued.request.cssWidth, GOLD.pattern.size,
          `the unchanged resize's css width: ${JSON.stringify(resizeIssued.request)}`);
        assert.equal(resizeIssued.request.cssHeight, GOLD.pattern.size,
          `the unchanged resize's css height: ${JSON.stringify(resizeIssued.request)}`);
        assert.equal(resizeIssued.request.dpr, 1, `the unchanged resize's dpr: ${JSON.stringify(resizeIssued.request)}`);
        assert.equal(resizeIssued.request.epoch, acceptedEpoch,
          `the unchanged resize was not issued under the recorded accepted epoch: ${JSON.stringify(resizeIssued.request)}`);
        assert.equal(resizeIssued.ack.geometry, resizeIssued.request.geometry,
          `the acknowledgement is not this resize's: ${JSON.stringify({ ack: resizeIssued.ack, request: resizeIssued.request })}`);
        assert.equal(resizeIssued.ack.ok, true, `the unchanged resize refused: ${JSON.stringify(resizeIssued.ack)}`);
        assert.equal(resizeIssued.ack.changed, false,
          `an unchanged tuple reported a change: ${JSON.stringify(resizeIssued.ack)}`);
        assert.equal(resizeIssued.ack.epoch, acceptedEpoch,
          `the worker's current accepted epoch moved off the recorded accepted one: ${JSON.stringify({ ack: resizeIssued.ack, acceptedEpoch })}`);
        assert.equal(resizeIssued.ack.presentedIndex, rangeShowIndex,
          `the acknowledgement lost the presented seed index: ${JSON.stringify(resizeIssued.ack)}`);
        assert.equal(resizeIssued.ack.canvasRevision, seedWitness.snapshot.canvasRevision,
          `the unchanged resize republished: ${JSON.stringify({ ack: resizeIssued.ack, before: seedWitness.snapshot })}`);
        const afterResize = await b1Counts();
        assert.equal(afterResize.decodes, decodesSeed,
          `the unchanged resize submitted a decode: seed ${decodesSeed} now ${afterResize.decodes}`);
        assert.deepEqual(afterResize.shownLog, shownLogSeed,
          `the shown reply history moved after the unchanged resize: ${JSON.stringify(afterResize.shownLog)}`);
        const requestsAfterResize = await page.evaluate(`(() => window.__b2rRequests.slice())()`);
        assert.deepEqual(requestsAfterResize.filter((request) => request.type === "show").map((request) => request.id),
          [seedShowId],
          `a show crossed the refusal or the unchanged resize: ${JSON.stringify(requestsAfterResize)}`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2rEvents.slice())()`), [rangeShowIndex],
          `a frame callback crossed the unchanged resize: ${JSON.stringify(await page.evaluate(`(() => window.__b2rEvents.slice())()`))}`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2rRing.slice())()`), seedRing,
          `the named ring history moved after the unchanged resize: ${JSON.stringify(await page.evaluate(`(() => window.__b2rRing.slice())()`))}`);
        // The unchanged resize cleared no bitmap and selected no new
        // frame: the physical publication, the range getter, the metadata
        // and the current native selection are all still the accepted
        // source's own.
        const unchangedWitness = await waveWitness(canvasId, rangeShowIndex, null);
        assert.equal(unchangedWitness.snapshot.canvasRevision, seedWitness.snapshot.canvasRevision,
          `the publication's revision moved after the unchanged resize: ${JSON.stringify({ unchanged: unchangedWitness.snapshot, before: seedWitness.snapshot })}`);
        assert.equal(unchangedWitness.snapshot.hash, seedWitness.snapshot.hash,
          `the worker's bitmap changed after the unchanged resize: ${JSON.stringify(unchangedWitness.snapshot)}`);
        assert.equal(unchangedWitness.dom.hash, seedWitness.dom.hash,
          `the DOM bitmap changed after the unchanged resize: ${JSON.stringify(unchangedWitness.dom)}`);
        assert.deepEqual(await page.evaluate(`(() => window.__video.frameRange)()`), range,
          `the unchanged resize moved the range getter`);
        assert.deepEqual(await page.evaluate(`(() => window.__video.metadata)()`), seedMeta,
          `the accepted source's metadata moved after the unchanged resize`);
        const probeUnchanged = await b1SelectionProbe(probeNonce += 1);
        assert.equal(probeUnchanged.parse, "ok", `the post-resize probe's parse: ${JSON.stringify(probeUnchanged)}`);
        assert.equal(probeUnchanged.selection, rangeShowIndex,
          `the native selection moved after the unchanged resize: ${JSON.stringify(probeUnchanged)}`);
        assert.equal(probeUnchanged.numSlices, initialSamples,
          `the post-resize numSlices: ${JSON.stringify(probeUnchanged)}`);
        assert.equal(probeUnchanged.initializerCalls, 1, `the initializer was re-invoked: ${JSON.stringify(probeUnchanged)}`);

        // The valid opposite source, through the same public open. The
        // range getter is read in the same evaluate immediately after
        // this operation's actual adoption, and the old range must be
        // gone even where it stays numerically valid in the new table.
        const adopted = await page.evaluate(`(async () => {
          const promise = window.__video.open(${adoptionOpen});
          const request = window.__b2rRequests.at(-1) ?? null;
          let settled = null;
          await promise.then(() => { settled = { ok: true }; },
            (error) => { settled = { ok: false, code: error.code, message: String(error.message ?? error) }; });
          return { settled, request, frameRange: window.__video.frameRange,
            samples: window.__video.samples,
            visibleWidth: window.__video.metadata?.visibleWidth,
            visibleHeight: window.__video.metadata?.visibleHeight };
        })()`);
        assert.ok(adopted.request !== null && typeof adopted.request.id === "number",
          `the adoption's open request was not observed: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.request.kind, adoptionKind, `the adoption's posted kind: ${JSON.stringify(adopted.request)}`);
        assert.equal(adopted.settled.ok, true, `the opposite source refused: ${JSON.stringify(adopted.settled)}`);
        assert.equal(adopted.frameRange, null,
          `the adoption did not clear the range getter: ${JSON.stringify(adopted.frameRange)}`);
        assert.equal(adopted.samples, adoptionSamples, `the adopted source's samples: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.visibleWidth, adoptionVisible, `the adopted source's visible width: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.visibleHeight, adoptionVisible, `the adopted source's visible height: ${JSON.stringify(adopted)}`);
        const afterAdoption = await b1Counts();
        assert.equal(afterAdoption.openedLog.length, 3, `opened log after the adoption: ${JSON.stringify(afterAdoption.openedLog)}`);
        const adoptionReply = afterAdoption.openedLog[2];
        assert.equal(adoptionReply.ok, true, `the adoption's forwarded reply: ${JSON.stringify(adoptionReply)}`);
        assert.equal(adoptionReply.id, adopted.request.id,
          `the adoption reply is not its own posted request: ${JSON.stringify({ reply: adoptionReply, request: adopted.request })}`);
        assert.equal(adoptionReply.intent, adopted.request.intent,
          `the adoption reply's intent: ${JSON.stringify({ reply: adoptionReply, request: adopted.request })}`);
        const adoptedEpoch = adoptionReply.epoch;
        assert.equal(typeof adoptedEpoch, "number", `the adopted source's actual opened epoch: ${JSON.stringify(adoptionReply)}`);
        assert.ok(adoptedEpoch !== acceptedEpoch,
          `the adopted epoch is not its own against the accepted ${acceptedEpoch}: ${JSON.stringify(adoptionReply)}`);
        assert.equal(afterAdoption.supportCalls, 2,
          `the adoption's own support queries: ${JSON.stringify(afterAdoption)}`);
        assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), null,
          `the adoption kept the previous source's shown claim`);

        // The adopted source's own first show, with its publication
        // witness and the nonblack identity read where the source carries
        // the pattern. The range getter stays null across it.
        const adoptionShow = await page.evaluate(`(async () => {
          await window.__video.setFrame(${adoptionShowIndex});
          return { shownIndex: window.__video.shownIndex, frameRange: window.__video.frameRange };
        })()`);
        assert.equal(adoptionShow.shownIndex, adoptionShowIndex,
          `the adopted source's show settled on ${JSON.stringify(adoptionShow)}`);
        assert.equal(adoptionShow.frameRange, null, `the range getter returned after the adoption's show: ${JSON.stringify(adoptionShow)}`);
        const adoptionWitness = await waveWitness(canvasId, adoptionShowIndex, null);
        assert.equal(adoptionWitness.snapshot.width, GOLD.pattern.size,
          `the adopted publication's worker extent width: ${JSON.stringify(adoptionWitness.snapshot)}`);
        assert.equal(adoptionWitness.snapshot.height, GOLD.pattern.size,
          `the adopted publication's worker extent height: ${JSON.stringify(adoptionWitness.snapshot)}`);
        if (adoptionShowIdentity !== null) {
          const identity = await waitforCode(page, adoptionShowIdentity, 30, canvasId);
          assert.equal(identity.ok, true,
            `the adopted source's frame ${adoptionShowIndex} identity: ${JSON.stringify(identity)}`);
        }
        // The adopted publication's own source class, bound to this
        // row's qualified witness: the opposite clip must not carry the
        // previous source's pixels.
        await assertChromaClass(canvasId, adoptionWitness, adoptionClassChromatic);
        assert.deepEqual(await page.evaluate(`(() => window.__b2rEvents.slice())()`), [rangeShowIndex, adoptionShowIndex],
          `the frame history across the adoption: ${JSON.stringify(await page.evaluate(`(() => window.__b2rEvents.slice())()`))}`);
        const probe3 = await b1SelectionProbe(probeNonce += 1);
        assert.equal(probe3.parse, "ok", `the post-adoption probe's parse: ${JSON.stringify(probe3)}`);
        assert.equal(probe3.selection, adoptionShowIndex, `the same-module selection under the adopted source: ${JSON.stringify(probe3)}`);
        assert.equal(probe3.numSlices, adoptionSamples, `the same-module numSlices under the adopted source: ${JSON.stringify(probe3)}`);
        assert.equal(probe3.initializerCalls, 1, `the initializer was re-invoked: ${JSON.stringify(probe3)}`);
        const shownFacts = await b1Counts();
        assert.equal(shownFacts.shownLog.length, 2,
          `the shown reply history across the row: ${JSON.stringify(shownFacts.shownLog)}`);
        assert.equal(shownFacts.shownLog[0].ok, true, `the range show's shown reply: ${JSON.stringify(shownFacts.shownLog)}`);
        assert.equal(shownFacts.shownLog[0].index, rangeShowIndex, `the range show's shown index: ${JSON.stringify(shownFacts.shownLog)}`);
        assert.equal(shownFacts.shownLog[1].ok, true, `the adoption show's shown reply: ${JSON.stringify(shownFacts.shownLog)}`);
        assert.equal(shownFacts.shownLog[1].index, adoptionShowIndex, `the adoption show's shown index: ${JSON.stringify(shownFacts.shownLog)}`);
        assert.ok(shownFacts.shownLog[1].events !== null && shownFacts.shownLog[1].events > 0,
          `the adoption show's shown reply carried no drained ring bytes: ${JSON.stringify(shownFacts.shownLog)}`);

        // A distinct valid show on the adopted source, when the row
        // wants one, proves continued operation after every
        // preservation and clearing assertion.
        if (recoveryShowIndex !== null) {
          const recovery = await page.evaluate(`(async () => { await window.__video.setFrame(${recoveryShowIndex}); return window.__video.shownIndex; })()`);
          assert.equal(recovery, recoveryShowIndex, `the recovery show settled on ${recovery}`);
          await waveWitness(canvasId, recoveryShowIndex, null);
          assert.deepEqual(await page.evaluate(`(() => window.__b2rEvents.slice())()`),
            [rangeShowIndex, adoptionShowIndex, recoveryShowIndex],
            `the frame history after the recovery show: ${JSON.stringify(await page.evaluate(`(() => window.__b2rEvents.slice())()`))}`);
        }
      } catch (error) {
        primaryError = error;
      } finally {
        // This row's own cleanup, on every path: success, failed load or
        // any assertion. The resources were captured at creation, so a
        // failed load can never close a previous row's source through
        // stale globals. The source is closed when available and the
        // supplied worker is always terminated, even when the close
        // throws. Cleanup failures do not replace the primary failure,
        // and an otherwise passing row fails on them below.
        let cleanup = null;
        try {
          cleanup = await page.evaluate(`(() => {
            const row = window.__b2rRow;
            window.__b2rRow = null;
            if (row === null || row === undefined) {
              return { hadSource: false, hadWorker: false, closeError: null, terminateError: null };
            }
            let closeError = null;
            if (row.source !== null && row.source !== undefined) {
              try { row.source.close(); } catch (error) { closeError = String(error?.message ?? error); }
            }
            let terminateError = null;
            if (row.worker !== null && row.worker !== undefined) {
              try { row.worker.terminate(); } catch (error) { terminateError = String(error?.message ?? error); }
            }
            return { hadSource: row.source !== null && row.source !== undefined,
              hadWorker: row.worker !== null && row.worker !== undefined, closeError, terminateError };
          })()`);
        } catch (cleanupError) {
          if (cleanupProblem === null) {
            cleanupProblem = `the cleanup ask failed: ${cleanupError instanceof Error ? cleanupError.message : String(cleanupError)}`;
          }
          console.log(`f241-b2b-cleanup cleanup ask failed: ${cleanupError instanceof Error ? cleanupError.message : String(cleanupError)}`);
        }
        if (cleanup !== null) {
          if (cleanup.closeError !== null || cleanup.terminateError !== null) {
            if (cleanupProblem === null) {
              cleanupProblem = `close error ${JSON.stringify(cleanup.closeError)}, terminate error ${JSON.stringify(cleanup.terminateError)}`;
            }
          }
          console.log(`f241-b2b-cleanup row cleanup: ${JSON.stringify(cleanup)}`);
        }
      }
      // A failing row keeps its original failure, with the cleanup
      // evidence logged beside it in the finally. An otherwise passing
      // row MUST fail when its own cleanup failed, by this named cleanup
      // assertion.
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-b2b-cleanup cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    };

    await check("waveB2b raw identity60's range 48..59 survives the malformed instance20 refusal while crop4's adoption clears it", async () => {
      await b2RangeRow({ canvasId: "b2rcanvas1", loadInput: B2_LOAD_RAW,
        initialSamples: FRAMES, initialVisible: 64, range: [48, 59],
        rangeShowIndex: 50, rangeShowIdentity: 50, seedClassChromatic: false,
        adoptionOpen: B2_OPEN_CROP, adoptionKind: 1, adoptionSamples: 4,
        adoptionVisible: 56, adoptionShowIndex: 2, adoptionShowIdentity: null,
        adoptionClassChromatic: true, recoveryShowIndex: 3 });
    });

    await check("waveB2b instance crop4's range 1..2 survives the malformed instance20 refusal while raw identity60's adoption clears the still-valid range", async () => {
      await b2RangeRow({ canvasId: "b2rcanvas2", loadInput: B2_LOAD_CROP,
        initialSamples: 4, initialVisible: 56, range: [1, 2],
        rangeShowIndex: 2, rangeShowIdentity: null, seedClassChromatic: true,
        adoptionOpen: B1_RAW_OPEN, adoptionKind: 0, adoptionSamples: FRAMES,
        adoptionVisible: 64, adoptionShowIndex: 50, adoptionShowIdentity: 50,
        adoptionClassChromatic: false, recoveryShowIndex: null });
    });

    /**
     * One B2b close-case row: public close with an actual held copy. The
     * accepted source publishes a qualified seed3 whose full physical
     * RGBA, extent, metadata, shown reply, named ring history, callback
     * history, producer revision and presented index are saved before
     * the held show5, whose real original copyTo layout is retained
     * worker-locally with the exact frame live and close count0. The
     * public close rejects the pending show5 promise Released17 exactly
     * once and is idempotent, a supplied-worker task barrier causally
     * after the production release handler proves the retained facts,
     * the native shown refusal17 is recorded by its own request id
     * separately from the public promise, and releasing the same real
     * layout closes the exact held object once with null format and
     * zero coded dimensions before a second task barrier exposes no
     * duplicate close, no second settlement and no late successful
     * shown reply. Later setFrame rejects Released17 locally, a newly
     * attempted shape-valid open rejects VideoError0 locally and resize
     * throws VideoControlRefused naming state, none posting a production
     * command. The row's own canvas, source and supplied worker are
     * captured before the load and closed and terminated in a finally on
     * every path, with the accepted cleanup discipline: pending row
     * waits are disposed first, the primary error is never replaced, and
     * an otherwise passing row fails on any cleanup error. No hold is
     * confused with a live native source: no positive waveWitness5 is
     * required after retirement, the producer's retained index3 and
     * revision describe the last accepted publication, not an open
     * decoder, and no recovery show or resize is issued.
     */
    const b2CloseCopyRow = async ({ canvasId, loadInput, samples, seedIndex,
      heldIndex }) => {
      let primaryError = null;
      let cleanupProblem = null;
      try {
        // One fresh canvas, one supplied copy-hold wrapper worker on the
        // delegating selection shim, and the accepted source through its
        // actual production load input.
        await waveCanvas(canvasId);
        const seed = await page.evaluate(`(async () => {
          const { loadVideo } = await import("/lib/video.js");
          const input = ${loadInput};
          const canvas = document.getElementById(${JSON.stringify(canvasId)});
          window.__videoWorker = new Worker("/b2.mjs", { type: "module" });
          // This row's own resources, captured before the load can fail so
          // the finally closes what THIS row created, never a previous
          // row's through stale globals.
          window.__b2cRow = { worker: window.__videoWorker, source: null };
          const source = await loadVideo({ canvas, moduleUrl: "/b1-selection-glue.mjs", ...input,
            worker: () => window.__videoWorker });
          window.__video = source;
          window.__b2cRow.source = source;
          return { samples: source.samples, visibleWidth: source.metadata?.visibleWidth,
            visibleHeight: source.metadata?.visibleHeight };
        })()`);
        assert.equal(seed.samples, samples, `the accepted source's samples: ${JSON.stringify(seed)}`);
        assert.equal(seed.visibleWidth, 64, `the accepted source's visible width: ${JSON.stringify(seed)}`);
        assert.equal(seed.visibleHeight, 64, `the accepted source's visible height: ${JSON.stringify(seed)}`);

        // The frame callback, the named ring records, the request records
        // and the row's pending-wait list and wait factory all exist
        // before any stimulus below. The wait factory is the accepted B2a
        // pattern: every wait registers its disposal before its stimulus,
        // deregisters on either settlement, and whatever is still pending
        // after a failed row is disposed by the row's finally.
        await page.evaluate(`(() => {
          window.__b2cEvents = []; window.__b2cRing = []; window.__b2cRequests = [];
          window.__b2Pending = [];
          window.__b2Wait = (worker, describe, deadlineMs, matches) => {
            const pending = window.__b2Pending;
            let timer = null;
            let listen = null;
            const dispose = () => {
              if (timer !== null) { clearTimeout(timer); timer = null; }
              worker.removeEventListener("message", listen);
            };
            const settle = () => {
              const at = pending.indexOf(dispose);
              if (at >= 0) pending.splice(at, 1);
            };
            const promise = new Promise((resolve, reject) => {
              listen = (event) => {
                if (matches(event.data)) {
                  settle();
                  dispose();
                  resolve(event.data);
                }
              };
              timer = setTimeout(() => {
                settle();
                dispose();
                reject(new Error(describe));
              }, deadlineMs);
              worker.addEventListener("message", listen);
            });
            pending.push(dispose);
            promise.then(settle, settle);
            return promise;
          };
          window.__video.onFrame((event) => window.__b2cEvents.push(event.index));
          const jsonSafe = (value) => JSON.parse(JSON.stringify(value,
            (_key, item) => (typeof item === "bigint" ? item.toString() : item)));
          window.__video.onEvents((events) => window.__b2cRing.push(...Array.from(events ?? [], (event) => ({
            name: typeof event?.name === "string" ? event.name : null,
            viewport: typeof event?.viewport === "number" ? event.viewport : null,
            seq: typeof event?.seq === "bigint" ? event.seq.toString() : null,
            payload: event?.payload === null || event?.payload === undefined
              ? null : jsonSafe(event.payload),
          }))));
          const originalPost = window.__videoWorker.postMessage.bind(window.__videoWorker);
          window.__videoWorker.postMessage = (message, transfer) => {
            if (message?.type === "open") window.__b2cRequests.push({ type: "open", id: message.id,
              kind: message.input?.kind === "instance" ? 1 : 0, intent: message.intent });
            if (message?.type === "show") window.__b2cRequests.push({ type: "show", id: message.id,
              index: message.index, epoch: message.epoch });
            if (message?.type === "resize") window.__b2cRequests.push({ type: "resize", geometry: message.geometry,
              epoch: message.epoch, cssWidth: message.cssWidth, cssHeight: message.cssHeight, dpr: message.dpr });
            return originalPost(message, transfer);
          };
          return true;
        })()`);

        // The accepted open's own reply, read before any show.
        const openFacts = await b1Counts();
        assert.equal(openFacts.openedLog.length, 1, `opened log after the accepted source: ${JSON.stringify(openFacts.openedLog)}`);
        assert.equal(openFacts.openedLog[0].ok, true, `the accepted source's opened reply: ${JSON.stringify(openFacts.openedLog)}`);
        const acceptedEpoch = openFacts.openedLog[0].epoch;
        assert.equal(typeof acceptedEpoch, "number", `the accepted source's actual opened epoch: ${JSON.stringify(openFacts.openedLog)}`);
        assert.equal(openFacts.supportCalls, 1, `the accepted open's support queries: ${JSON.stringify(openFacts)}`);

        // The qualified seed publication: settlement, request, witness,
        // embedded identity, source class and the saved full physical
        // RGBA bound to the qualified DOM hash.
        const seedShow = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(${seedIndex});
          const request = window.__b2cRequests.at(-1) ?? null;
          await promise;
          return { shownIndex: window.__video.shownIndex, request };
        })()`);
        assert.equal(seedShow.shownIndex, seedIndex, `the seed show settled on ${JSON.stringify(seedShow)}`);
        assert.ok(seedShow.request !== null && seedShow.request.type === "show",
          `the seed show's request was not observed: ${JSON.stringify(seedShow.request)}`);
        assert.equal(seedShow.request.index, seedIndex, `the seed show's posted index: ${JSON.stringify(seedShow.request)}`);
        assert.equal(seedShow.request.epoch, acceptedEpoch,
          `the seed show was not issued under the recorded accepted epoch: ${JSON.stringify(seedShow.request)}`);
        const seedShowId = seedShow.request.id;
        const seedWitness = await waveWitness(canvasId, seedIndex, null);
        assert.equal(seedWitness.snapshot.width, GOLD.pattern.size,
          `the seed publication's worker extent width: ${JSON.stringify(seedWitness.snapshot)}`);
        assert.equal(seedWitness.snapshot.height, GOLD.pattern.size,
          `the seed publication's worker extent height: ${JSON.stringify(seedWitness.snapshot)}`);
        const seedIdentity = await waitforCode(page, seedIndex, 30, canvasId);
        assert.equal(seedIdentity.ok, true, `the seed frame ${seedIndex} identity: ${JSON.stringify(seedIdentity)}`);
        await assertChromaClass(canvasId, seedWitness, false);
        const seedRgba = await page.evaluate(`(async () => {
          const canvas = document.getElementById(${JSON.stringify(canvasId)});
          const reader = document.createElement("canvas"); reader.width = 64; reader.height = 64;
          const context = reader.getContext("2d", { willReadFrequently: true });
          context.drawImage(canvas, 0, 0);
          const rgba = context.getImageData(0, 0, 64, 64).data;
          const digest = await crypto.subtle.digest("SHA-256", rgba);
          return { length: rgba.length,
            hash: Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, "0")).join("") };
        })()`);
        assert.equal(seedRgba.length, 64 * 64 * 4, `the seed RGBA: ${JSON.stringify(seedRgba)}`);
        assert.equal(seedRgba.hash, seedWitness.dom.hash,
          `the saved seed RGBA is not this row's qualified publication: ${JSON.stringify({ seedRgba, dom: seedWitness.dom })}`);

        // The seed's accepted facts: same-module selection, metadata,
        // callbacks, named ring history, shown reply, decode count and
        // the producer's revision and presented index.
        const probe1 = await b1SelectionProbe(1);
        assert.equal(probe1.parse, "ok", `the seed probe's parse: ${JSON.stringify(probe1)}`);
        assert.equal(probe1.selection, seedIndex, `the same-module selection after the seed show: ${JSON.stringify(probe1)}`);
        assert.equal(probe1.numSlices, samples, `the same-module numSlices under the accepted source: ${JSON.stringify(probe1)}`);
        assert.equal(probe1.initializerCalls, 1, `the initializer invocation count: ${JSON.stringify(probe1)}`);
        const seedFacts = await b1Counts();
        assert.equal(seedFacts.openedLog.length, 1, `opened log after the seed: ${JSON.stringify(seedFacts.openedLog)}`);
        const seedShownLog = seedFacts.shownLog.slice();
        assert.equal(seedShownLog.length, 1, `the seed's shown reply history: ${JSON.stringify(seedShownLog)}`);
        assert.equal(seedShownLog[0].ok, true, `the seed's shown reply: ${JSON.stringify(seedShownLog)}`);
        assert.equal(seedShownLog[0].index, seedIndex, `the seed's shown index: ${JSON.stringify(seedShownLog)}`);
        assert.ok(seedShownLog[0].events !== null && seedShownLog[0].events > 0,
          `the seed's shown reply carried no drained ring bytes: ${JSON.stringify(seedShownLog)}`);
        const seedMeta = await page.evaluate(`(() => window.__video.metadata)()`);
        const seedEvents = await page.evaluate(`(() => window.__b2cEvents.slice())()`);
        assert.deepEqual(seedEvents, [seedIndex], `the seed's frame history: ${JSON.stringify(seedEvents)}`);
        const seedRing = await page.evaluate(`(() => window.__b2cRing.slice())()`);
        assert.ok(seedRing.length >= 1, `no named ring record after the seed's publication: ${JSON.stringify(seedRing)}`);
        assert.ok(seedRing.some((event) => event?.name === "frame.presented"),
          `no frame.presented fact after the seed's publication: ${JSON.stringify(seedRing)}`);
        const seedRevision = seedWitness.snapshot.canvasRevision;
        const seedPresentedIndex = seedWitness.snapshot.presentedIndex;

        // Arm the hold on the next actual copy, issue the held show, and
        // attach its settlement recorder at issue. The hold retains the
        // real resolved copyTo layout worker-locally; the exact frame
        // object is live with close count0 and the originating request
        // facts are bound to the notice.
        const armed = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const held = window.__b2Wait(worker, "the reached-copy-hold notice never arrived", 60_000,
            (data) => data?.op === "b2held");
          const armedAck = window.__b2Wait(worker, "the b2armed acknowledgement timed out", 30_000,
            (data) => data?.op === "b2armed");
          worker.postMessage({ op: "b2arm" });
          await armedAck;
          const promise = window.__video.setFrame(${heldIndex});
          const request = window.__b2cRequests.at(-1) ?? null;
          window.__b2cShowCount = 0;
          window.__b2cShowSettled = promise.then(
            () => { window.__b2cShowCount += 1; return { ok: true }; },
            (error) => { window.__b2cShowCount += 1;
              return { ok: false, code: error.code, name: error.name, message: String(error.message ?? error) }; },
          );
          const notice = await held;
          return { notice, request, requests: window.__b2cRequests.slice() };
        })()`);
        assert.ok(armed.request !== null && armed.request.type === "show",
          `the held show's request was not observed: ${JSON.stringify(armed.requests)}`);
        assert.equal(armed.request.index, heldIndex, `the held show's index: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.request.epoch, acceptedEpoch,
          `the held show was not issued under the recorded accepted epoch: ${JSON.stringify(armed.request)}`);
        assert.deepEqual(armed.requests.filter((request) => request.type === "show").map((request) => request.id),
          [seedShowId, armed.request.id], `the posted show requests: ${JSON.stringify(armed.requests)}`);
        assert.equal(armed.notice.showId, armed.request.id,
          `the held notice does not name the held show: ${JSON.stringify({ notice: armed.notice, request: armed.request })}`);
        assert.equal(armed.notice.showIndex, heldIndex, `the held notice's show index: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.showEpoch, acceptedEpoch, `the held notice's show epoch: ${JSON.stringify(armed.notice)}`);
        assert.equal(typeof armed.notice.format, "string", `the held frame's format: ${JSON.stringify(armed.notice)}`);
        assert.ok(armed.notice.codedWidth > 0 && armed.notice.codedHeight > 0,
          `the held frame's coded extent: ${JSON.stringify(armed.notice)}`);
        assert.equal(await page.evaluate(`(() => window.__b2cShowCount)()`), 0,
          `the held show settled during the hold`);
        assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), seedIndex,
          `the held show claimed a publication during the hold`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2cEvents.slice())()`), [seedIndex],
          `a frame callback fired during the hold`);
        const holdFrame = await b2FrameStatus();
        assert.equal(holdFrame.held, true, `no held frame object: ${JSON.stringify(holdFrame)}`);
        assert.equal(holdFrame.closeCount, 0, `the held frame was closed during the hold: ${JSON.stringify(holdFrame)}`);
        assert.equal(typeof holdFrame.format, "string", `the held frame is not live: ${JSON.stringify(holdFrame)}`);
        assert.equal(holdFrame.holds, 1, `held copy count: ${JSON.stringify(holdFrame)}`);
        // The show's selection precedes the native decode await: the
        // Session selection names the held index while the last published
        // bitmap remains the seed's.
        const probe2 = await b1SelectionProbe(2);
        assert.equal(probe2.parse, "ok", `the hold probe's parse: ${JSON.stringify(probe2)}`);
        assert.equal(probe2.selection, heldIndex, `the Session selection during the held show: ${JSON.stringify(probe2)}`);
        assert.equal(probe2.numSlices, samples, `the same-module numSlices during the hold: ${JSON.stringify(probe2)}`);
        // The decode baseline is read only now: a show's decode
        // submissions precede its copyTo, so the held show's own decodes
        // are already counted here and the close must add none.
        const holdFacts = await b1Counts();
        assert.equal(holdFacts.openedLog.length, 1, `opened log during the hold: ${JSON.stringify(holdFacts.openedLog)}`);
        assert.deepEqual(holdFacts.shownLog, seedShownLog, `a shown reply arrived during the hold: ${JSON.stringify(holdFacts.shownLog)}`);
        const holdDecodes = holdFacts.decodes;

        // The public close: the native shown refusal wait registers
        // BEFORE the stimulus, close rejects the pending show promise
        // Released17 exactly once, and the repeated close is idempotent.
        // The refusal promise is kept on window and adopted by a later
        // async evaluate, because a promise nested in an evaluate's
        // returned object serializes to nothing.
        await page.evaluate(`(() => {
          const worker = window.__videoWorker;
          const showId = ${JSON.stringify(armed.request.id)};
          window.__b2cRefusal = window.__b2Wait(worker, "the native shown refusal never arrived", 60_000,
            (data) => data?.type === "shown" && data?.ok === false && data?.id === showId);
          window.__video.close();
          window.__video.close();
          return true;
        })()`);
        const shownOutcome = await page.evaluate(`(async () => {
          const settled = await Promise.race([
            window.__b2cShowSettled,
            new Promise((_, reject) => setTimeout(() => reject(new Error("the held show did not settle within the correctness deadline")), 90_000)),
          ]);
          return { settled, count: window.__b2cShowCount };
        })()`);
        assert.equal(shownOutcome.settled.ok, false, `the held show resolved: ${JSON.stringify(shownOutcome.settled)}`);
        assert.equal(shownOutcome.settled.code, VIDEO_ERROR_RELEASED, `the held show's retirement code: ${JSON.stringify(shownOutcome.settled)}`);
        assert.equal(shownOutcome.count, 1, `the held show settled more than once: ${shownOutcome.count}`);

        // A supplied-worker task barrier causally after the production
        // release handler: the status ask is posted after close returned,
        // so the worker answers it only after the release message ahead
        // of it in the same queue was handled. A page-side synchronous
        // post acknowledgement would prove nothing.
        const afterCloseBarrier = await b2FrameStatus();
        assert.equal(afterCloseBarrier.held, true, `the held frame reference was dropped at close: ${JSON.stringify(afterCloseBarrier)}`);
        assert.equal(afterCloseBarrier.closeCount, 0, `the public close closed the held copy: ${JSON.stringify(afterCloseBarrier)}`);
        assert.equal(typeof afterCloseBarrier.format, "string", `the held frame is not live at close: ${JSON.stringify(afterCloseBarrier)}`);

        // The retained facts after the barrier: producer revision and
        // presented index stay at their pre-close publication values, the
        // Session selection stays the held index, the physical bitmap
        // stays the seed's, and the public metadata and shown claim stay
        // seed facts. The native shown refusal arrives by its own request
        // id, separately from the already settled public promise.
        const refusalReply = await page.evaluate(`(async () => window.__b2cRefusal)()`);
        assert.equal(refusalReply.ok, false, `the native shown reply resolved: ${JSON.stringify(refusalReply)}`);
        assert.equal(refusalReply.code, VIDEO_ERROR_RELEASED, `the native shown refusal code: ${JSON.stringify(refusalReply)}`);
        assert.equal(refusalReply.index, heldIndex, `the native shown refusal index: ${JSON.stringify(refusalReply)}`);
        const retainedFacts = await b1Counts();
        assert.equal(retainedFacts.openedLog.length, 1, `opened log moved after close: ${JSON.stringify(retainedFacts.openedLog)}`);
        assert.equal(retainedFacts.shownLog.length, 2, `the shown reply history after close: ${JSON.stringify(retainedFacts.shownLog)}`);
        assert.deepEqual(retainedFacts.shownLog[0], seedShownLog[0], `the seed's shown reply moved after close: ${JSON.stringify(retainedFacts.shownLog)}`);
        assert.deepEqual(retainedFacts.shownLog[1],
          { id: armed.request.id, index: heldIndex, ok: false, code: VIDEO_ERROR_RELEASED, events: null },
          `the native shown refusal is not its own request: ${JSON.stringify(retainedFacts.shownLog)}`);
        assert.deepEqual(await page.evaluate(`(() => window.__video.metadata)()`), seedMeta,
          `the public metadata moved after close`);
        assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), seedIndex,
          `the public shown claim moved after close`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2cEvents.slice())()`), [seedIndex],
          `a frame callback fired after close: ${JSON.stringify(await page.evaluate(`(() => window.__b2cEvents.slice())()`))}`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2cRing.slice())()`), seedRing,
          `the named ring history moved after close`);
        const probe3 = await b1SelectionProbe(3);
        assert.equal(probe3.parse, "ok", `the post-close probe's parse: ${JSON.stringify(probe3)}`);
        assert.equal(probe3.selection, heldIndex, `the Session selection moved after close: ${JSON.stringify(probe3)}`);
        assert.equal(probe3.numSlices, samples, `the numSlices moved after close: ${JSON.stringify(probe3)}`);
        const retainedWitness = await waveWitness(canvasId, seedIndex, null);
        assert.equal(retainedWitness.snapshot.presentedIndex, seedPresentedIndex,
          `the publication's presented index moved: ${JSON.stringify(retainedWitness.snapshot)}`);
        assert.equal(retainedWitness.snapshot.canvasRevision, seedRevision,
          `the publication's revision moved: ${JSON.stringify({ held: retainedWitness.snapshot, before: seedWitness.snapshot })}`);
        assert.equal(retainedWitness.snapshot.width, seedWitness.snapshot.width,
          `the publication's saved extent width moved after close: ${JSON.stringify(retainedWitness.snapshot)}`);
        assert.equal(retainedWitness.snapshot.height, seedWitness.snapshot.height,
          `the publication's saved extent height moved after close: ${JSON.stringify(retainedWitness.snapshot)}`);
        assert.equal(retainedWitness.snapshot.hash, seedWitness.snapshot.hash,
          `the worker's bitmap changed after close: ${JSON.stringify(retainedWitness.snapshot)}`);
        assert.equal(retainedWitness.dom.hash, seedWitness.dom.hash, `the DOM bitmap changed after close`);

        // Release the SAME real copy layout unchanged. The close notice's
        // wait registers BEFORE the release command is posted.
        const releaseWait = waitForOp("b2frameClosed");
        releaseWait.catch(() => {});
        const released = await b2Command("b2release", "b2released");
        assert.equal(released.hadHold, true, `the release found no held copy: ${JSON.stringify(released)}`);
        assert.equal(released.nonce, 1, `the release nonce: ${JSON.stringify(released)}`);
        // The exact held object's actual close, then a second real worker
        // task roundtrip AFTER the copy continuation: a duplicate close
        // would name itself there.
        const closed = await releaseWait;
        assert.equal(closed.nonce, 1, `the close notice's nonce: ${JSON.stringify(closed)}`);
        assert.equal(closed.closeCount, 1, `the held frame's close count: ${JSON.stringify(closed)}`);
        assert.equal(closed.format, null, `the closed frame kept a format: ${JSON.stringify(closed)}`);
        assert.equal(closed.codedWidth, 0, `the closed frame kept a coded width: ${JSON.stringify(closed)}`);
        assert.equal(closed.codedHeight, 0, `the closed frame kept a coded height: ${JSON.stringify(closed)}`);
        const afterReleaseBarrier = await b2FrameStatus();
        assert.equal(afterReleaseBarrier.held, true, `the held frame reference was dropped: ${JSON.stringify(afterReleaseBarrier)}`);
        assert.equal(afterReleaseBarrier.closeCount, 1, `a duplicate close ran: ${JSON.stringify(afterReleaseBarrier)}`);
        assert.equal(afterReleaseBarrier.format, null, `the closed frame kept a format: ${JSON.stringify(afterReleaseBarrier)}`);
        assert.equal(afterReleaseBarrier.codedWidth, 0, `the closed frame kept a coded width: ${JSON.stringify(afterReleaseBarrier)}`);
        assert.equal(afterReleaseBarrier.codedHeight, 0, `the closed frame kept a coded height: ${JSON.stringify(afterReleaseBarrier)}`);

        // No second settlement, no late successful shown reply, and every
        // retained fact unchanged after the late close continuation.
        assert.equal(await page.evaluate(`(() => window.__b2cShowCount)()`), 1,
          `the held show settled again after the copy release`);
        const afterReleaseFacts = await b1Counts();
        assert.equal(afterReleaseFacts.openedLog.length, 1, `opened log moved after the copy release: ${JSON.stringify(afterReleaseFacts.openedLog)}`);
        assert.deepEqual(afterReleaseFacts.shownLog, retainedFacts.shownLog,
          `the shown reply history moved after the late close: ${JSON.stringify(afterReleaseFacts.shownLog)}`);
        assert.equal(afterReleaseFacts.decodes, holdDecodes,
          `a decode submission crossed the close: hold ${holdDecodes} now ${afterReleaseFacts.decodes}`);
        assert.deepEqual(await page.evaluate(`(() => window.__video.metadata)()`), seedMeta,
          `the public metadata moved after the copy release`);
        assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), seedIndex,
          `the public shown claim moved after the copy release`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2cEvents.slice())()`), [seedIndex],
          `a frame callback fired after the copy release: ${JSON.stringify(await page.evaluate(`(() => window.__b2cEvents.slice())()`))}`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2cRing.slice())()`), seedRing,
          `the named ring history moved after the copy release`);
        const probe4 = await b1SelectionProbe(4);
        assert.equal(probe4.parse, "ok", `the post-release probe's parse: ${JSON.stringify(probe4)}`);
        assert.equal(probe4.selection, heldIndex, `the Session selection moved after the copy release: ${JSON.stringify(probe4)}`);
        assert.equal(probe4.numSlices, samples, `the numSlices moved after the copy release: ${JSON.stringify(probe4)}`);
        const releasedWitness = await waveWitness(canvasId, seedIndex, null);
        assert.equal(releasedWitness.snapshot.presentedIndex, seedPresentedIndex,
          `the publication's presented index moved after the copy release: ${JSON.stringify(releasedWitness.snapshot)}`);
        assert.equal(releasedWitness.snapshot.canvasRevision, seedRevision,
          `the publication's revision moved after the copy release: ${JSON.stringify({ held: releasedWitness.snapshot, before: seedWitness.snapshot })}`);
        assert.equal(releasedWitness.snapshot.width, seedWitness.snapshot.width,
          `the publication's saved extent width moved after the copy release: ${JSON.stringify(releasedWitness.snapshot)}`);
        assert.equal(releasedWitness.snapshot.height, seedWitness.snapshot.height,
          `the publication's saved extent height moved after the copy release: ${JSON.stringify(releasedWitness.snapshot)}`);
        assert.equal(releasedWitness.snapshot.hash, seedWitness.snapshot.hash,
          `the worker's bitmap changed after the copy release: ${JSON.stringify(releasedWitness.snapshot)}`);
        assert.equal(releasedWitness.dom.hash, seedWitness.dom.hash,
          `the DOM bitmap changed after the copy release`);

        // The later closed-state controls, each observed locally with no
        // production post: setFrame rejects Released17, a newly attempted
        // shape-valid open rejects VideoError0, unlike an open already
        // pending at close which close itself rejected17, and resize
        // throws VideoControlRefused naming state.
        const requestsBefore = await page.evaluate(`(() => window.__b2cRequests.length)()`);
        const laterShow = await page.evaluate(`(async () => {
          const before = window.__b2cRequests.length;
          let settled = null;
          await window.__video.setFrame(${seedIndex}).then(() => { settled = { ok: true }; },
            (error) => { settled = { ok: false, code: error.code, name: error.name, message: String(error.message ?? error) }; });
          return { settled, posted: window.__b2cRequests.length - before };
        })()`);
        assert.equal(laterShow.settled.ok, false, `the later setFrame resolved: ${JSON.stringify(laterShow.settled)}`);
        assert.equal(laterShow.settled.code, VIDEO_ERROR_RELEASED, `the later setFrame's code: ${JSON.stringify(laterShow.settled)}`);
        assert.equal(laterShow.settled.name, "VideoError", `the later setFrame's error shape: ${JSON.stringify(laterShow.settled)}`);
        assert.equal(laterShow.posted, 0, `the later setFrame posted a command`);
        const laterOpen = await page.evaluate(`(async () => {
          const before = window.__b2cRequests.length;
          const input = ${B2_OPEN_CROP};
          let settled = null;
          await window.__video.open(input).then(() => { settled = { ok: true }; },
            (error) => { settled = { ok: false, code: error.code, name: error.name, message: String(error.message ?? error) }; });
          return { settled, posted: window.__b2cRequests.length - before };
        })()`);
        assert.equal(laterOpen.settled.ok, false, `the newly attempted open resolved: ${JSON.stringify(laterOpen.settled)}`);
        assert.equal(laterOpen.settled.code, VIDEO_ERROR_CODE0, `the newly attempted open's code: ${JSON.stringify(laterOpen.settled)}`);
        assert.equal(laterOpen.settled.name, "VideoError", `the newly attempted open's error shape: ${JSON.stringify(laterOpen.settled)}`);
        assert.equal(laterOpen.posted, 0, `the newly attempted open posted a command`);
        const laterResize = await page.evaluate(`(() => {
          const before = window.__b2cRequests.length;
          try {
            window.__video.resize(64, 64, 1);
            return { threw: false, posted: window.__b2cRequests.length - before };
          } catch (error) {
            return { threw: true, name: error.name, control: error.control,
              message: String(error.message ?? error), posted: window.__b2cRequests.length - before };
          }
        })()`);
        assert.equal(laterResize.threw, true, `the later resize did not throw: ${JSON.stringify(laterResize)}`);
        assert.equal(laterResize.name, "VideoControlRefused", `the later resize's error shape: ${JSON.stringify(laterResize)}`);
        assert.equal(laterResize.control, "state", `the later resize's refused control: ${JSON.stringify(laterResize)}`);
        assert.equal(laterResize.posted, 0, `the later resize posted a command`);
        assert.equal(await page.evaluate(`(() => window.__b2cRequests.length)()`), requestsBefore,
          `a production command crossed the closed-state controls`);
      } catch (error) {
        primaryError = error;
      } finally {
        // First, dispose whatever row-owned waits are still pending, so a
        // failed setup cannot leave a listener or timer in the page.
        let disposed = null;
        try {
          disposed = await page.evaluate(`(() => {
            const pending = window.__b2Pending ?? [];
            window.__b2Pending = [];
            let ran = 0;
            const failures = [];
            for (const dispose of pending.splice(0)) {
              try { dispose(); ran += 1; } catch (error) {
                failures.push(String(error?.message ?? error));
              }
            }
            return { ran, failures };
          })()`);
        } catch (disposalError) {
          if (cleanupProblem === null) {
            cleanupProblem = `the pending-wait disposal ask failed: ${disposalError instanceof Error ? disposalError.message : String(disposalError)}`;
          }
          console.log(`f241-b2b-close disposal ask failed: ${disposalError instanceof Error ? disposalError.message : String(disposalError)}`);
        }
        if (disposed !== null && disposed.failures.length > 0 && cleanupProblem === null) {
          cleanupProblem = `the pending-wait disposal threw: ${JSON.stringify(disposed.failures)}`;
        }
        // This row's own cleanup, on every path: the source is closed
        // when available and the supplied worker is always terminated,
        // even when the close throws, so the worker survives the public
        // close for these observations and is ended only here. Cleanup
        // failures do not replace the primary failure, and an otherwise
        // passing row fails on them below.
        let cleanup = null;
        try {
          cleanup = await page.evaluate(`(() => {
            const row = window.__b2cRow;
            window.__b2cRow = null;
            if (row === null || row === undefined) {
              return { hadSource: false, hadWorker: false, closeError: null, terminateError: null };
            }
            let closeError = null;
            if (row.source !== null && row.source !== undefined) {
              try { row.source.close(); } catch (error) { closeError = String(error?.message ?? error); }
            }
            let terminateError = null;
            if (row.worker !== null && row.worker !== undefined) {
              try { row.worker.terminate(); } catch (error) { terminateError = String(error?.message ?? error); }
            }
            return { hadSource: row.source !== null && row.source !== undefined,
              hadWorker: row.worker !== null && row.worker !== undefined, closeError, terminateError };
          })()`);
        } catch (cleanupError) {
          if (cleanupProblem === null) {
            cleanupProblem = `the cleanup ask failed: ${cleanupError instanceof Error ? cleanupError.message : String(cleanupError)}`;
          }
          console.log(`f241-b2b-close cleanup ask failed: ${cleanupError instanceof Error ? cleanupError.message : String(cleanupError)}`);
        }
        if (cleanup !== null) {
          if (cleanup.closeError !== null || cleanup.terminateError !== null) {
            if (cleanupProblem === null) {
              cleanupProblem = `close error ${JSON.stringify(cleanup.closeError)}, terminate error ${JSON.stringify(cleanup.terminateError)}`;
            }
          }
          console.log(`f241-b2b-close row cleanup: ${JSON.stringify({ ...cleanup, disposed })}`);
        }
      }
      // A failing row keeps its original failure, with the cleanup
      // evidence logged beside it in the finally. An otherwise passing
      // row MUST fail when its own cleanup failed, by this named cleanup
      // assertion.
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-b2b-close cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    };

    await check("waveB2b close with an actual held copy: public Released17 once, the exact frame closes once after the same layout's release, retained seed facts, local closed-state refusals", async () => {
      await b2CloseCopyRow({ canvasId: "b2ccanvas1", loadInput: B2_LOAD_RAW,
        samples: FRAMES, seedIndex: 3, heldIndex: 5 });
    });

    /**
     * One B2b close-case row: public close with an actually held support
     * answer. The accepted raw identity60 source publishes a qualified
     * seed3 whose full physical RGBA, extent, opacity, metadata, shown
     * reply, named ring history, callback history, producer revision and
     * presented index are saved, and whose actual Session selection3 with
     * count60 and the last accepted open's epoch as a historical fact are
     * captured before any candidate. A distinct valid crop4 replacement's
     * real isConfigSupported answer is then held after it exists through
     * the production open, with the candidate's own request id, issued
     * intent and stream kind bound to the reached-hold notice, no decoder
     * construction or configuration while held and no Session movement.
     * The public close rejects the pending candidate promise Released17
     * exactly once and is idempotent, before the answer's release, and a
     * task barrier causally after the production release handler shows
     * the accepted old decoder's own close with no candidate activity.
     * Releasing the same original answer unchanged lets the delegated
     * native open continue, and this operation's own opened reply names
     * Superseded16 by its own id and intent, observed by a wait that was
     * registered before the release, never the global refusal and never
     * the public promise's code. A task barrier after the continuation
     * proves no candidate construction, configuration, acceptance, epoch
     * or decode, and every retained fact is re-proved unchanged, with
     * the available Session copy_state selection compared to its own
     * captured baseline and no invented stack-epoch getter. The later
     * setFrame rejects Released17 locally, a newly attempted shape-valid
     * open rejects VideoError0 locally, unlike an open already pending at
     * close which close itself rejected17 and unlike this candidate's
     * delayed native16, and resize throws VideoControlRefused naming
     * state, none posting a production command. The row's own canvas,
     * source and supplied worker are captured before the load, and the
     * supplied worker is terminated in a finally on every path even when
     * the source close fails, with the accepted cleanup discipline. The
     * row reuses the already accepted transparent wrapper family through
     * a counting variant of the same template: every original message,
     * argument and result is still forwarded unchanged exactly once, and
     * the counters are observation only.
     */
    const b2CloseSupportRow = async ({ canvasId, loadInput, samples, seedIndex,
      candidateOpen }) => {
      let primaryError = null;
      let cleanupProblem = null;
      try {
        // One fresh 64-square canvas, one supplied support-hold wrapper
        // worker on the delegating selection shim, and the accepted source
        // through its actual production load input.
        await waveCanvas(canvasId);
        const seed = await page.evaluate(`(async () => {
          const { loadVideo } = await import("/lib/video.js");
          const input = ${loadInput};
          const canvas = document.getElementById(${JSON.stringify(canvasId)});
          window.__videoWorker = new Worker("/b2s.mjs", { type: "module" });
          // This row's own resources, captured before the load can fail so
          // the finally closes what THIS row created, never a previous
          // row's through stale globals.
          window.__b2sRow = { worker: window.__videoWorker, source: null };
          const source = await loadVideo({ canvas, moduleUrl: "/b1-selection-glue.mjs", ...input,
            worker: () => window.__videoWorker });
          window.__video = source;
          window.__b2sRow.source = source;
          return { samples: source.samples, visibleWidth: source.metadata?.visibleWidth,
            visibleHeight: source.metadata?.visibleHeight };
        })()`);
        assert.equal(seed.samples, samples, `the accepted source's samples: ${JSON.stringify(seed)}`);
        assert.equal(seed.visibleWidth, 64, `the accepted source's visible width: ${JSON.stringify(seed)}`);
        assert.equal(seed.visibleHeight, 64, `the accepted source's visible height: ${JSON.stringify(seed)}`);

        // The frame callback, the named ring records, the request records
        // and the row's pending-wait list and wait factory all exist
        // before any stimulus below.
        await page.evaluate(`(() => {
          window.__b2sEvents = []; window.__b2sRing = []; window.__b2sRequests = [];
          window.__b2Pending = [];
          window.__b2Wait = (worker, describe, deadlineMs, matches) => {
            const pending = window.__b2Pending;
            let timer = null;
            let listen = null;
            const dispose = () => {
              if (timer !== null) { clearTimeout(timer); timer = null; }
              worker.removeEventListener("message", listen);
            };
            const settle = () => {
              const at = pending.indexOf(dispose);
              if (at >= 0) pending.splice(at, 1);
            };
            const promise = new Promise((resolve, reject) => {
              listen = (event) => {
                if (matches(event.data)) {
                  settle();
                  dispose();
                  resolve(event.data);
                }
              };
              timer = setTimeout(() => {
                settle();
                dispose();
                reject(new Error(describe));
              }, deadlineMs);
              worker.addEventListener("message", listen);
            });
            pending.push(dispose);
            promise.then(settle, settle);
            return promise;
          };
          window.__video.onFrame((event) => window.__b2sEvents.push(event.index));
          const jsonSafe = (value) => JSON.parse(JSON.stringify(value,
            (_key, item) => (typeof item === "bigint" ? item.toString() : item)));
          window.__video.onEvents((events) => window.__b2sRing.push(...Array.from(events ?? [], (event) => ({
            name: typeof event?.name === "string" ? event.name : null,
            viewport: typeof event?.viewport === "number" ? event.viewport : null,
            seq: typeof event?.seq === "bigint" ? event.seq.toString() : null,
            payload: event?.payload === null || event?.payload === undefined
              ? null : jsonSafe(event.payload),
          }))));
          const originalPost = window.__videoWorker.postMessage.bind(window.__videoWorker);
          window.__videoWorker.postMessage = (message, transfer) => {
            if (message?.type === "open") window.__b2sRequests.push({ type: "open", id: message.id,
              kind: message.input?.kind === "instance" ? 1 : 0, intent: message.intent });
            if (message?.type === "show") window.__b2sRequests.push({ type: "show", id: message.id,
              index: message.index, epoch: message.epoch });
            if (message?.type === "resize") window.__b2sRequests.push({ type: "resize", geometry: message.geometry,
              epoch: message.epoch, cssWidth: message.cssWidth, cssHeight: message.cssHeight, dpr: message.dpr });
            return originalPost(message, transfer);
          };
          return true;
        })()`);

        // The accepted open's own reply and the decoder lifecycle baseline:
        // one real construction and configuration for the accepted source,
        // no close, and the epoch kept as a historical fact only.
        const openFacts = await b1Counts();
        assert.equal(openFacts.openedLog.length, 1, `opened log after the accepted source: ${JSON.stringify(openFacts.openedLog)}`);
        assert.equal(openFacts.openedLog[0].ok, true, `the accepted source's opened reply: ${JSON.stringify(openFacts.openedLog)}`);
        const acceptedEpoch = openFacts.openedLog[0].epoch;
        assert.equal(typeof acceptedEpoch, "number", `the accepted source's actual opened epoch: ${JSON.stringify(openFacts.openedLog)}`);
        const acceptedOpenRecord = openFacts.openedLog[0];
        assert.equal(openFacts.supportCalls, 1, `the accepted open's support queries: ${JSON.stringify(openFacts)}`);
        assert.equal(openFacts.decoderConstructs, 1, `the accepted open's decoder constructions: ${JSON.stringify(openFacts)}`);
        assert.equal(openFacts.decoderConfigures, 1, `the accepted open's decoder configurations: ${JSON.stringify(openFacts)}`);
        assert.equal(openFacts.decoderCloses, 0, `the accepted open's decoder closes: ${JSON.stringify(openFacts)}`);

        // The qualified seed publication: settlement, request, witness,
        // embedded identity, source class and the saved full physical
        // RGBA bound to the qualified DOM hash, with its opacity.
        const seedShow = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(${seedIndex});
          const request = window.__b2sRequests.at(-1) ?? null;
          await promise;
          return { shownIndex: window.__video.shownIndex, request };
        })()`);
        assert.equal(seedShow.shownIndex, seedIndex, `the seed show settled on ${JSON.stringify(seedShow)}`);
        assert.ok(seedShow.request !== null && seedShow.request.type === "show",
          `the seed show's request was not observed: ${JSON.stringify(seedShow.request)}`);
        assert.equal(seedShow.request.index, seedIndex, `the seed show's posted index: ${JSON.stringify(seedShow.request)}`);
        assert.equal(seedShow.request.epoch, acceptedEpoch,
          `the seed show was not issued under the recorded accepted epoch: ${JSON.stringify(seedShow.request)}`);
        const seedWitness = await waveWitness(canvasId, seedIndex, null);
        assert.equal(seedWitness.snapshot.width, GOLD.pattern.size,
          `the seed publication's worker extent width: ${JSON.stringify(seedWitness.snapshot)}`);
        assert.equal(seedWitness.snapshot.height, GOLD.pattern.size,
          `the seed publication's worker extent height: ${JSON.stringify(seedWitness.snapshot)}`);
        const seedIdentity = await waitforCode(page, seedIndex, 30, canvasId);
        assert.equal(seedIdentity.ok, true, `the seed frame ${seedIndex} identity: ${JSON.stringify(seedIdentity)}`);
        await assertChromaClass(canvasId, seedWitness, false);
        const seedPixels = await page.evaluate(`(async () => {
          const canvas = document.getElementById(${JSON.stringify(canvasId)});
          const reader = document.createElement("canvas"); reader.width = 64; reader.height = 64;
          const context = reader.getContext("2d", { willReadFrequently: true });
          context.drawImage(canvas, 0, 0);
          const rgba = context.getImageData(0, 0, 64, 64).data;
          let opaque = 0;
          for (let pixel = 3; pixel < rgba.length; pixel += 4) { if (rgba[pixel] === 255) opaque += 1; }
          const digest = await crypto.subtle.digest("SHA-256", rgba);
          return { length: rgba.length, opaque, total: 64 * 64,
            hash: Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, "0")).join("") };
        })()`);
        assert.equal(seedPixels.length, 64 * 64 * 4, `the seed RGBA: ${JSON.stringify(seedPixels)}`);
        assert.equal(seedPixels.opaque, seedPixels.total, `the seed bitmap is not opaque: ${JSON.stringify(seedPixels)}`);
        assert.equal(seedPixels.hash, seedWitness.dom.hash,
          `the saved seed RGBA is not this row's qualified publication: ${JSON.stringify({ seedPixels, dom: seedWitness.dom })}`);

        // The seed's accepted facts: same-module selection, metadata,
        // callbacks, named ring history, shown reply, decode count and
        // the producer's revision and presented index.
        const probe1 = await b1SelectionProbe(1);
        assert.equal(probe1.parse, "ok", `the seed probe's parse: ${JSON.stringify(probe1)}`);
        assert.equal(probe1.selection, seedIndex, `the same-module selection after the seed show: ${JSON.stringify(probe1)}`);
        assert.equal(probe1.numSlices, samples, `the same-module numSlices under the accepted source: ${JSON.stringify(probe1)}`);
        assert.equal(probe1.initializerCalls, 1, `the initializer invocation count: ${JSON.stringify(probe1)}`);
        const seedFacts = await b1Counts();
        assert.equal(seedFacts.openedLog.length, 1, `opened log after the seed: ${JSON.stringify(seedFacts.openedLog)}`);
        const seedShownLog = seedFacts.shownLog.slice();
        assert.equal(seedShownLog.length, 1, `the seed's shown reply history: ${JSON.stringify(seedShownLog)}`);
        assert.equal(seedShownLog[0].ok, true, `the seed's shown reply: ${JSON.stringify(seedShownLog)}`);
        assert.equal(seedShownLog[0].index, seedIndex, `the seed's shown index: ${JSON.stringify(seedShownLog)}`);
        assert.ok(seedShownLog[0].events !== null && seedShownLog[0].events > 0,
          `the seed's shown reply carried no drained ring bytes: ${JSON.stringify(seedShownLog)}`);
        const seedMeta = await page.evaluate(`(() => window.__video.metadata)()`);
        const seedEvents = await page.evaluate(`(() => window.__b2sEvents.slice())()`);
        assert.deepEqual(seedEvents, [seedIndex], `the seed's frame history: ${JSON.stringify(seedEvents)}`);
        const seedRing = await page.evaluate(`(() => window.__b2sRing.slice())()`);
        assert.ok(seedRing.length >= 1, `no named ring record after the seed's publication: ${JSON.stringify(seedRing)}`);
        assert.ok(seedRing.some((event) => event?.name === "frame.presented"),
          `no frame.presented fact after the seed's publication: ${JSON.stringify(seedRing)}`);
        const seedRevision = seedWitness.snapshot.canvasRevision;
        const seedPresentedIndex = seedWitness.snapshot.presentedIndex;
        const seedDecodes = seedFacts.decodes;
        // The decoder lifecycle baselines are read only now: the accepted
        // decoder's own decode feed reconfigures it during a show, so the
        // seed show's own configure is pre-hold accepted-decoder activity
        // and the candidate's absence is judged against these baselines.
        const seedConstructs = seedFacts.decoderConstructs;
        const seedConfigures = seedFacts.decoderConfigures;
        const seedCloses = seedFacts.decoderCloses;

        // Arm the hold on the next actual isConfigSupported, issue the
        // crop4 replacement through the public open with its settlement
        // recorder attached at issue, and bind the reached-hold notice to
        // the candidate's own request id, issued intent and stream kind.
        const armed = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const held = window.__b2Wait(worker, "the reached-support-hold notice never arrived", 60_000,
            (data) => data?.op === "b1held");
          const armedAck = window.__b2Wait(worker, "the b1armed acknowledgement timed out", 30_000,
            (data) => data?.op === "b1armed");
          worker.postMessage({ op: "b1arm" });
          await armedAck;
          const input = ${candidateOpen};
          const promise = window.__video.open(input);
          const request = window.__b2sRequests.at(-1) ?? null;
          window.__b2sOpenCount = 0;
          window.__b2sOpenSettled = promise.then(
            () => { window.__b2sOpenCount += 1; return { ok: true }; },
            (error) => { window.__b2sOpenCount += 1;
              return { ok: false, code: error.code, name: error.name, message: String(error.message ?? error) }; },
          );
          const notice = await held;
          return { notice, request, requests: window.__b2sRequests.slice() };
        })()`);
        assert.ok(armed.request !== null && armed.request.type === "open",
          `the candidate's open request was not observed: ${JSON.stringify(armed.requests)}`);
        assert.equal(armed.request.kind, 1, `the candidate's stream kind: ${JSON.stringify(armed.request)}`);
        assert.equal(typeof armed.request.intent, "number", `the candidate's issued intent: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.notice.requestId, armed.request.id,
          `the held notice does not name the candidate's own open request: ${JSON.stringify({ notice: armed.notice, request: armed.request })}`);
        assert.equal(armed.notice.kind, armed.request.kind,
          `the held notice's stream kind: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.intent, armed.request.intent,
          `the held notice's intent: ${JSON.stringify(armed.notice)}`);
        assert.equal(typeof armed.notice.codec, "string", `the held query's codec: ${JSON.stringify(armed.notice)}`);

        // While held: no candidate settlement, no Session movement, no
        // decoder construction (the hold precedes it), no reply and no
        // shown movement, with the actual selection still the seed's.
        assert.equal(await page.evaluate(`(() => window.__b2sOpenCount)()`), 0,
          `the held candidate settled during the hold`);
        assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), seedIndex,
          `the held candidate claimed a publication during the hold`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2sEvents.slice())()`), [seedIndex],
          `a frame callback fired during the hold`);
        const holdCounts = await b1Counts();
        assert.equal(holdCounts.openedLog.length, 1, `a candidate reply arrived during the hold: ${JSON.stringify(holdCounts.openedLog)}`);
        assert.deepEqual(holdCounts.shownLog, seedShownLog, `a shown reply arrived during the hold: ${JSON.stringify(holdCounts.shownLog)}`);
        assert.equal(holdCounts.supportCalls, 2, `actual support queries, seed then candidate: ${JSON.stringify(holdCounts)}`);
        assert.equal(holdCounts.holdCount, 1, `held support queries: ${JSON.stringify(holdCounts)}`);
        assert.equal(holdCounts.decoderConstructs, seedConstructs, `a candidate decoder was constructed during the hold: ${JSON.stringify(holdCounts)}`);
        assert.equal(holdCounts.decoderConfigures, seedConfigures, `a decoder was configured beyond the accepted decoder's own pre-hold baseline during the hold: ${JSON.stringify(holdCounts)}`);
        assert.equal(holdCounts.decoderCloses, seedCloses, `a decoder was closed during the hold: ${JSON.stringify(holdCounts)}`);
        assert.equal(holdCounts.decodes, seedDecodes, `a decode submission crossed the hold: seed ${seedDecodes} now ${holdCounts.decodes}`);
        const probe2 = await b1SelectionProbe(2);
        assert.equal(probe2.parse, "ok", `the hold probe's parse: ${JSON.stringify(probe2)}`);
        assert.equal(probe2.selection, seedIndex, `the Session selection during the hold: ${JSON.stringify(probe2)}`);
        assert.equal(probe2.numSlices, samples, `the numSlices during the hold: ${JSON.stringify(probe2)}`);
        const holdDecodes = holdCounts.decodes;

        // The public close: the pending candidate promise rejects
        // Released17 exactly once BEFORE the answer's release, and the
        // repeated close is idempotent. The candidate's own native opened
        // reply is observed only later, after that release.
        await page.evaluate(`(() => {
          window.__video.close();
          window.__video.close();
          return true;
        })()`);
        const openOutcome = await page.evaluate(`(async () => {
          const settled = await Promise.race([
            window.__b2sOpenSettled,
            new Promise((_, reject) => setTimeout(() => reject(new Error("the held candidate did not settle within the correctness deadline")), 90_000)),
          ]);
          return { settled, count: window.__b2sOpenCount };
        })()`);
        assert.equal(openOutcome.settled.ok, false, `the held candidate resolved: ${JSON.stringify(openOutcome.settled)}`);
        assert.equal(openOutcome.settled.code, VIDEO_ERROR_RELEASED, `the held candidate's public retirement code: ${JSON.stringify(openOutcome.settled)}`);
        assert.equal(openOutcome.settled.name, "VideoError", `the held candidate's public error shape: ${JSON.stringify(openOutcome.settled)}`);
        assert.equal(openOutcome.count, 1, `the held candidate settled more than once: ${openOutcome.count}`);

        // A supplied-worker task barrier causally after the production
        // release handler: the counts ask is posted after close returned,
        // so the worker answers it only after the release message ahead
        // of it in the same queue was handled. The accepted old decoder's
        // own close is the release's, with still no candidate activity
        // and no candidate reply before its answer's release.
        const afterCloseCounts = await b1Counts();
        assert.equal(afterCloseCounts.decoderCloses, seedCloses + 1, `the release handler's decoder close: ${JSON.stringify(afterCloseCounts)}`);
        assert.equal(afterCloseCounts.decoderConstructs, seedConstructs, `a candidate decoder was constructed at close: ${JSON.stringify(afterCloseCounts)}`);
        assert.equal(afterCloseCounts.decoderConfigures, seedConfigures, `a decoder was configured beyond the accepted decoder's own baseline at close: ${JSON.stringify(afterCloseCounts)}`);
        assert.equal(afterCloseCounts.openedLog.length, 1, `a candidate reply arrived before its answer's release: ${JSON.stringify(afterCloseCounts.openedLog)}`);
        assert.deepEqual(afterCloseCounts.shownLog, seedShownLog, `a shown reply arrived at close: ${JSON.stringify(afterCloseCounts.shownLog)}`);

        // Release the SAME original support answer unchanged. The wait for
        // this candidate's own native opened reply registers BEFORE the
        // release command is posted.
        await page.evaluate(`(() => {
          const worker = window.__videoWorker;
          const candidateId = ${JSON.stringify(armed.request.id)};
          window.__b2sOpened = window.__b2Wait(worker, "the candidate's own native opened reply never arrived", 60_000,
            (data) => data?.type === "opened" && data?.ok === false && data?.id === candidateId);
          return true;
        })()`);
        const released = await b2Command("b1release", "b1released");
        assert.equal(released.hadHold, true, `the release found no held answer: ${JSON.stringify(released)}`);

        // The actual native continuation: the delegated open's own
        // operation-local outcome, correlated to its own id and intent.
        // It is Superseded16, never the public promise's Released17 and
        // never the global last-refusal, which this row never reads.
        const nativeReply = await page.evaluate(`(async () => window.__b2sOpened)()`);
        assert.equal(nativeReply.ok, false, `the candidate's native opened reply resolved: ${JSON.stringify(nativeReply)}`);
        assert.equal(nativeReply.code, VIDEO_ERROR_SUPERSEDED, `the candidate's native opened code: ${JSON.stringify(nativeReply)}`);
        assert.notEqual(nativeReply.code, VIDEO_ERROR_RELEASED,
          `the candidate's native opened code is the public promise's, not its own`);
        assert.equal(nativeReply.intent, armed.request.intent,
          `the candidate's native opened reply is not its own operation: ${JSON.stringify(nativeReply)}`);

        // A real worker task barrier AFTER the native continuation: the
        // counts ask is posted only after the reply above was observed.
        // No candidate construction, configuration, acceptance, epoch or
        // decode, and the one close is still the accepted old decoder's.
        const afterContinuation = await b1Counts();
        assert.equal(afterContinuation.openedLog.length, 2, `the opened log after the continuation: ${JSON.stringify(afterContinuation.openedLog)}`);
        assert.deepEqual(afterContinuation.openedLog[0], acceptedOpenRecord,
          `the accepted source's opened reply moved: ${JSON.stringify(afterContinuation.openedLog)}`);
        assert.deepEqual(afterContinuation.openedLog[1],
          { id: armed.request.id, ok: false, epoch: null, code: VIDEO_ERROR_SUPERSEDED, intent: armed.request.intent },
          `the candidate's own recorded opened reply: ${JSON.stringify(afterContinuation.openedLog)}`);
        assert.equal(afterContinuation.decoderConstructs, seedConstructs, `a candidate decoder was constructed after the continuation: ${JSON.stringify(afterContinuation)}`);
        assert.equal(afterContinuation.decoderConfigures, seedConfigures, `a decoder was configured beyond the accepted decoder's own baseline after the continuation: ${JSON.stringify(afterContinuation)}`);
        assert.equal(afterContinuation.decoderCloses, seedCloses + 1, `the close count after the continuation: ${JSON.stringify(afterContinuation)}`);
        assert.equal(afterContinuation.decodes, holdDecodes, `a decode submission crossed the close: hold ${holdDecodes} now ${afterContinuation.decodes}`);
        assert.equal(afterContinuation.supportCalls, 2, `a new support query crossed the close: ${JSON.stringify(afterContinuation)}`);

        // Every retained fact unchanged after the late continuation: the
        // public metadata and shown claim stay seed facts, the named ring
        // and callback histories stay, the available Session copy_state
        // selection stays its captured baseline with count60, and the
        // physical seed3 bitmap stays with its full saved extent and
        // opacity. No publication is required after retirement, so the
        // producer's revision and presented index are compared as the
        // retained last-display facts they are.
        assert.deepEqual(await page.evaluate(`(() => window.__video.metadata)()`), seedMeta,
          `the public metadata moved after the native continuation`);
        assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), seedIndex,
          `the public shown claim moved after the native continuation`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2sEvents.slice())()`), [seedIndex],
          `a frame callback fired after the native continuation: ${JSON.stringify(await page.evaluate(`(() => window.__b2sEvents.slice())()`))}`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2sRing.slice())()`), seedRing,
          `the named ring history moved after the native continuation`);
        assert.deepEqual((await b1Counts()).shownLog, seedShownLog,
          `a shown reply arrived after the native continuation`);
        const probe3 = await b1SelectionProbe(3);
        assert.equal(probe3.parse, "ok", `the post-continuation probe's parse: ${JSON.stringify(probe3)}`);
        assert.equal(probe3.selection, probe1.selection, `the Session selection moved after the native continuation: ${JSON.stringify(probe3)}`);
        assert.equal(probe3.numSlices, samples, `the numSlices moved after the native continuation: ${JSON.stringify(probe3)}`);
        assert.equal(probe3.initializerCalls, 1, `a second wasm instance appeared: ${JSON.stringify(probe3)}`);
        const retainedWitness = await waveWitness(canvasId, seedIndex, null);
        assert.equal(retainedWitness.snapshot.presentedIndex, seedPresentedIndex,
          `the publication's presented index moved: ${JSON.stringify(retainedWitness.snapshot)}`);
        assert.equal(retainedWitness.snapshot.canvasRevision, seedRevision,
          `the publication's revision moved: ${JSON.stringify({ held: retainedWitness.snapshot, before: seedWitness.snapshot })}`);
        assert.equal(retainedWitness.snapshot.width, seedWitness.snapshot.width,
          `the publication's saved extent width moved: ${JSON.stringify(retainedWitness.snapshot)}`);
        assert.equal(retainedWitness.snapshot.height, seedWitness.snapshot.height,
          `the publication's saved extent height moved: ${JSON.stringify(retainedWitness.snapshot)}`);
        assert.equal(retainedWitness.snapshot.hash, seedWitness.snapshot.hash,
          `the worker's bitmap changed: ${JSON.stringify(retainedWitness.snapshot)}`);
        assert.equal(retainedWitness.dom.hash, seedWitness.dom.hash, `the DOM bitmap changed`);
        const retainedPixels = await page.evaluate(`(async () => {
          const canvas = document.getElementById(${JSON.stringify(canvasId)});
          const reader = document.createElement("canvas"); reader.width = 64; reader.height = 64;
          const context = reader.getContext("2d", { willReadFrequently: true });
          context.drawImage(canvas, 0, 0);
          const rgba = context.getImageData(0, 0, 64, 64).data;
          let opaque = 0;
          for (let pixel = 3; pixel < rgba.length; pixel += 4) { if (rgba[pixel] === 255) opaque += 1; }
          const digest = await crypto.subtle.digest("SHA-256", rgba);
          return { length: rgba.length, opaque,
            hash: Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, "0")).join("") };
        })()`);
        assert.equal(retainedPixels.length, seedPixels.length, `the retained RGBA length moved: ${JSON.stringify(retainedPixels)}`);
        assert.equal(retainedPixels.opaque, seedPixels.opaque, `the retained bitmap's opacity moved: ${JSON.stringify(retainedPixels)}`);
        assert.equal(retainedPixels.hash, seedPixels.hash, `the retained bitmap changed: ${JSON.stringify({ retainedPixels, seedPixels })}`);

        // The later closed-state controls, each observed locally with no
        // production post: setFrame rejects Released17, a newly attempted
        // shape-valid open rejects VideoError0, which differs from an open
        // already pending at close, whose own rejection was the public
        // Released17 above, and from this candidate's delayed native
        // Superseded16, and resize throws VideoControlRefused naming
        // state. No native response is demanded for an unposted request.
        const requestsBefore = await page.evaluate(`(() => window.__b2sRequests.length)()`);
        const laterShow = await page.evaluate(`(async () => {
          const before = window.__b2sRequests.length;
          let settled = null;
          await window.__video.setFrame(${seedIndex}).then(() => { settled = { ok: true }; },
            (error) => { settled = { ok: false, code: error.code, name: error.name, message: String(error.message ?? error) }; });
          return { settled, posted: window.__b2sRequests.length - before };
        })()`);
        assert.equal(laterShow.settled.ok, false, `the later setFrame resolved: ${JSON.stringify(laterShow.settled)}`);
        assert.equal(laterShow.settled.code, VIDEO_ERROR_RELEASED, `the later setFrame's code: ${JSON.stringify(laterShow.settled)}`);
        assert.equal(laterShow.settled.name, "VideoError", `the later setFrame's error shape: ${JSON.stringify(laterShow.settled)}`);
        assert.equal(laterShow.posted, 0, `the later setFrame posted a command`);
        const laterOpen = await page.evaluate(`(async () => {
          const before = window.__b2sRequests.length;
          const input = ${candidateOpen};
          let settled = null;
          await window.__video.open(input).then(() => { settled = { ok: true }; },
            (error) => { settled = { ok: false, code: error.code, name: error.name, message: String(error.message ?? error) }; });
          return { settled, posted: window.__b2sRequests.length - before };
        })()`);
        assert.equal(laterOpen.settled.ok, false, `the newly attempted open resolved: ${JSON.stringify(laterOpen.settled)}`);
        assert.equal(laterOpen.settled.code, VIDEO_ERROR_CODE0, `the newly attempted open's code: ${JSON.stringify(laterOpen.settled)}`);
        assert.equal(laterOpen.settled.name, "VideoError", `the newly attempted open's error shape: ${JSON.stringify(laterOpen.settled)}`);
        assert.equal(laterOpen.posted, 0, `the newly attempted open posted a command`);
        const laterResize = await page.evaluate(`(() => {
          const before = window.__b2sRequests.length;
          try {
            window.__video.resize(64, 64, 1);
            return { threw: false, posted: window.__b2sRequests.length - before };
          } catch (error) {
            return { threw: true, name: error.name, control: error.control,
              message: String(error.message ?? error), posted: window.__b2sRequests.length - before };
          }
        })()`);
        assert.equal(laterResize.threw, true, `the later resize did not throw: ${JSON.stringify(laterResize)}`);
        assert.equal(laterResize.name, "VideoControlRefused", `the later resize's error shape: ${JSON.stringify(laterResize)}`);
        assert.equal(laterResize.control, "state", `the later resize's refused control: ${JSON.stringify(laterResize)}`);
        assert.equal(laterResize.posted, 0, `the later resize posted a command`);
        assert.equal(await page.evaluate(`(() => window.__b2sRequests.length)()`), requestsBefore,
          `a production command crossed the closed-state controls`);
      } catch (error) {
        primaryError = error;
      } finally {
        // First, dispose whatever row-owned waits are still pending, so a
        // failed setup cannot leave a listener or timer in the page.
        let disposed = null;
        try {
          disposed = await page.evaluate(`(() => {
            const pending = window.__b2Pending ?? [];
            window.__b2Pending = [];
            let ran = 0;
            const failures = [];
            for (const dispose of pending.splice(0)) {
              try { dispose(); ran += 1; } catch (error) {
                failures.push(String(error?.message ?? error));
              }
            }
            return { ran, failures };
          })()`);
        } catch (disposalError) {
          if (cleanupProblem === null) {
            cleanupProblem = `the pending-wait disposal ask failed: ${disposalError instanceof Error ? disposalError.message : String(disposalError)}`;
          }
          console.log(`f241-support-close disposal ask failed: ${disposalError instanceof Error ? disposalError.message : String(disposalError)}`);
        }
        if (disposed !== null && disposed.failures.length > 0 && cleanupProblem === null) {
          cleanupProblem = `the pending-wait disposal threw: ${JSON.stringify(disposed.failures)}`;
        }
        // This row's own cleanup, on every path: the source is closed
        // when available and the supplied worker is always terminated,
        // even when the close throws. Cleanup failures do not replace
        // the primary failure, and an otherwise passing row fails on
        // them below.
        let cleanup = null;
        try {
          cleanup = await page.evaluate(`(() => {
            const row = window.__b2sRow;
            window.__b2sRow = null;
            if (row === null || row === undefined) {
              return { hadSource: false, hadWorker: false, closeError: null, terminateError: null };
            }
            let closeError = null;
            if (row.source !== null && row.source !== undefined) {
              try { row.source.close(); } catch (error) { closeError = String(error?.message ?? error); }
            }
            let terminateError = null;
            if (row.worker !== null && row.worker !== undefined) {
              try { row.worker.terminate(); } catch (error) { terminateError = String(error?.message ?? error); }
            }
            return { hadSource: row.source !== null && row.source !== undefined,
              hadWorker: row.worker !== null && row.worker !== undefined, closeError, terminateError };
          })()`);
        } catch (cleanupError) {
          if (cleanupProblem === null) {
            cleanupProblem = `the cleanup ask failed: ${cleanupError instanceof Error ? cleanupError.message : String(cleanupError)}`;
          }
          console.log(`f241-support-close cleanup ask failed: ${cleanupError instanceof Error ? cleanupError.message : String(cleanupError)}`);
        }
        if (cleanup !== null) {
          if (cleanup.closeError !== null || cleanup.terminateError !== null) {
            if (cleanupProblem === null) {
              cleanupProblem = `close error ${JSON.stringify(cleanup.closeError)}, terminate error ${JSON.stringify(cleanup.terminateError)}`;
            }
          }
          console.log(`f241-support-close row cleanup: ${JSON.stringify({ ...cleanup, disposed })}`);
        }
      }
      // A failing row keeps its original failure, with the cleanup
      // evidence logged beside it in the finally. An otherwise passing
      // row MUST fail when its own cleanup failed, by this named cleanup
      // assertion.
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-support-close cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    };

    await check("waveB2b close with an actually held support answer: public Released17 once before the release, the candidate's own native opened Superseded16 by its own id and intent, the accepted old decoder's release close with no candidate construction, retained seed facts, local closed-state refusals", async () => {
      await b2CloseSupportRow({ canvasId: "b2scanvas1", loadInput: B2_LOAD_RAW,
        samples: FRAMES, seedIndex: 3, candidateOpen: B2_OPEN_CROP });
    });

    /**
     * One B2b uncaught-worker-error row. The accepted raw identity60
     * source publishes a qualified seed3 whose full physical RGBA,
     * extent, pixel opacity, metadata, cine range, shown reply, named
     * ring history, callback history, posted request baseline and actual
     * accepted opened epoch are saved before any stimulus, with the same
     * initialized production-module shim and no second wasm instance.
     * Two independent error observations, an additive real error-event
     * listener on this exact supplied Worker and the existing public
     * source.onError callback, are registered before any stimulus, and
     * the library's own worker.onerror property is never overwritten or
     * called. Every row-owned wait and correctness deadline is owned by
     * the row's disposal registries: the barrier and snapshot asks run
     * through the registered wait discipline before posting, the error
     * and settlement deadlines register their timer handles for the
     * finally and cancel and unregister on either settlement, and the
     * finally drains both registries and the error listener on every
     * path. A distinct valid crop4 replacement's real isConfigSupported
     * answer is then held after it exists through the production open,
     * with the candidate's own request id, issued intent, stream kind and
     * hold nonce bound to the reached-hold notice and the answer's own
     * supported scalar observed there, the public open left pending and
     * the seed source left adopted with no recovery show and no extra
     * source request. A test-wrapper command then schedules one actual
     * uncaught throw of one fixed synthetic tagged Error on the worker's
     * own event loop outside any catch, whose causal notice precedes it
     * and is not itself proof. The browser's actual Worker error event
     * names the tag, the public error callback fires exactly once with
     * code0 and the tagged message, and the pending candidate promise
     * rejects VideoError0 exactly once within a generous correctness
     * deadline, its settlement observed separately from the event
     * because the attached recorder runs in a later microtask. The later
     * shape-valid open and valid setFrame both reject VideoError0
     * locally and resize throws VideoControlRefused naming state, with
     * the recorded request ids proving nothing was posted and the local
     * range setter never required to reject. A fresh nonce diagnostic
     * task barrier then proves this worker's own event loop still runs,
     * because an uncaught exception does not by itself imply a stopped
     * VM and a timeout alone would never prove one either. The wait for
     * the held candidate's own opened reply registers before the real
     * support answer's unchanged release, and that same operation's
     * actual reply is observed by its own id and intent: a valid
     * source-distinguishable candidate legitimately accepts natively
     * because the public error handler neither releases natively nor
     * invalidates the open intent, while the page's pending promise keeps
     * its original VideoError0 settled exactly once and no
     * candidate-owned metadata, range, shown claim, frame or ring
     * callback is adopted from the late reply. Every retained seed fact
     * and the physical seed3 bitmap, extent and pixel opacity are
     * re-proved without a recovery show, the producer's presented index
     * and revision are observed as the moved facts they may legitimately
     * be, and the repeated public gates still refuse locally without
     * posting. The row's own canvas, source and supplied worker are
     * captured before the load, the row-owned error listener, every
     * registered wait and every correctness deadline are disposed, and
     * the supplied worker is terminated in
     * a finally on every path even when the source close fails, with the
     * accepted cleanup discipline keeping the primary error and reporting
     * cleanup failures beside it. The row reuses the already accepted
     * transparent wrapper family through the same template with the error
     * probe: every original message, argument and result is still
     * forwarded unchanged exactly once, and the probe is observation and
     * stimulus only.
     */
    const b2ErrorRow = async ({ canvasId, loadInput, samples, seedIndex, candidateOpen }) => {
      let primaryError = null;
      let cleanupProblem = null;
      /**
       * One fresh nonce-correlated diagnostic task barrier ask, through
       * the row's registered and immediately observed wait discipline:
       * the wait joins the row's pending-disposal registry before the
       * post, so a synchronous post throw leaves the wait to the row's
       * own finally disposal, and a settled answer disposes itself.
       */
      const ping = (nonce) => page.evaluate(`(async () => {
        const worker = window.__videoWorker;
        const wait = window.__b2Wait(worker, "the nonce diagnostic task barrier never answered", 30_000,
          (data) => data?.op === "b1pong" && data?.nonce === ${JSON.stringify(nonce)});
        worker.postMessage({ op: "b1ping", nonce: ${JSON.stringify(nonce)} });
        return await wait;
      })()`);
      try {
        // One fresh 64-square canvas, one supplied support-hold wrapper
        // worker with the error probe on the delegating selection shim,
        // and the accepted source through its actual production load
        // input, with this row's own resources captured before the load
        // can fail so the finally closes what THIS row created.
        await waveCanvas(canvasId);
        const seed = await page.evaluate(`(async () => {
          const { loadVideo } = await import("/lib/video.js");
          const input = ${loadInput};
          const canvas = document.getElementById(${JSON.stringify(canvasId)});
          window.__videoWorker = new Worker("/b2e.mjs", { type: "module" });
          window.__b2eRow = { worker: window.__videoWorker, source: null };
          const source = await loadVideo({ canvas, moduleUrl: "/b1-selection-glue.mjs", ...input,
            worker: () => window.__videoWorker });
          window.__video = source;
          window.__b2eRow.source = source;
          return { samples: source.samples, visibleWidth: source.metadata?.visibleWidth,
            visibleHeight: source.metadata?.visibleHeight };
        })()`);
        assert.equal(seed.samples, samples, `the accepted source's samples: ${JSON.stringify(seed)}`);
        assert.equal(seed.visibleWidth, 64, `the accepted source's visible width: ${JSON.stringify(seed)}`);
        assert.equal(seed.visibleHeight, 64, `the accepted source's visible height: ${JSON.stringify(seed)}`);

        // The row's observers all exist before any stimulus below: the
        // frame callback, the named ring records, the request records,
        // the row's pending-wait list and wait factory, and the two
        // independent error observations. The additive real error-event
        // listener sits beside the library's own worker.onerror property,
        // which is never overwritten and never called, and the existing
        // public source.onError callback is registered beside it.
        await page.evaluate(`(() => {
          window.__b2eEvents = []; window.__b2eRing = []; window.__b2eRequests = [];
          window.__b2eWorkerErrors = []; window.__b2eSourceErrors = [];
          window.__b2Pending = [];
          window.__b2Wait = (worker, describe, deadlineMs, matches) => {
            const pending = window.__b2Pending;
            let timer = null;
            let listen = null;
            const dispose = () => {
              if (timer !== null) { clearTimeout(timer); timer = null; }
              worker.removeEventListener("message", listen);
            };
            const settle = () => {
              const at = pending.indexOf(dispose);
              if (at >= 0) pending.splice(at, 1);
            };
            const promise = new Promise((resolve, reject) => {
              listen = (event) => {
                if (matches(event.data)) {
                  settle();
                  dispose();
                  resolve(event.data);
                }
              };
              timer = setTimeout(() => {
                settle();
                dispose();
                reject(new Error(describe));
              }, deadlineMs);
              worker.addEventListener("message", listen);
            });
            pending.push(dispose);
            promise.then(settle, settle);
            return promise;
          };
          window.__video.onFrame((event) => window.__b2eEvents.push(event.index));
          const jsonSafe = (value) => JSON.parse(JSON.stringify(value,
            (_key, item) => (typeof item === "bigint" ? item.toString() : item)));
          window.__video.onEvents((events) => window.__b2eRing.push(...Array.from(events ?? [], (event) => ({
            name: typeof event?.name === "string" ? event.name : null,
            viewport: typeof event?.viewport === "number" ? event.viewport : null,
            seq: typeof event?.seq === "bigint" ? event.seq.toString() : null,
            payload: event?.payload === null || event?.payload === undefined
              ? null : jsonSafe(event.payload),
          }))));
          const originalPost = window.__videoWorker.postMessage.bind(window.__videoWorker);
          window.__videoWorker.postMessage = (message, transfer) => {
            if (message?.type === "open") window.__b2eRequests.push({ type: "open", id: message.id,
              kind: message.input?.kind === "instance" ? 1 : 0, intent: message.intent });
            if (message?.type === "show") window.__b2eRequests.push({ type: "show", id: message.id,
              index: message.index, epoch: message.epoch });
            if (message?.type === "resize") window.__b2eRequests.push({ type: "resize", geometry: message.geometry,
              epoch: message.epoch, cssWidth: message.cssWidth, cssHeight: message.cssHeight, dpr: message.dpr });
            return originalPost(message, transfer);
          };
          window.__b2eErrorListener = (event) => {
            const facts = {
              message: typeof event?.message === "string" ? event.message : null,
              filename: typeof event?.filename === "string" ? event.filename : null,
              lineno: typeof event?.lineno === "number" ? event.lineno : null,
              error: event?.error === null || event?.error === undefined ? null
                : String(event.error?.message ?? event.error),
            };
            window.__b2eWorkerErrors.push(facts);
            window.__b2eWorkerErrorResolve(facts);
          };
          window.__b2eWorkerError = new Promise((resolve) => { window.__b2eWorkerErrorResolve = resolve; });
          window.__b2eErrorDispose = () => {
            window.__videoWorker.removeEventListener("error", window.__b2eErrorListener);
          };
          window.__videoWorker.addEventListener("error", window.__b2eErrorListener);
          window.__video.onError((event) => window.__b2eSourceErrors.push({
            code: typeof event?.code === "number" ? event.code : null,
            message: typeof event?.message === "string" ? event.message : null }));
          window.__b2eDeadlines = [];
          // One row-owned correctness deadline: the timer handle is
          // registered for the row's finally disposal before the race
          // starts, cleared and unregistered as soon as the observation
          // settles either way, so a surviving deadline can neither fire
          // after the row nor orphan its losing rejection.
          window.__b2eRace = (promise, deadlineMs, describe) => {
            let timer = null;
            const deadline = new Promise((_, reject) => {
              timer = setTimeout(() => reject(new Error(describe)), deadlineMs);
            });
            const cancel = () => {
              if (timer !== null) { clearTimeout(timer); timer = null; }
              const at = window.__b2eDeadlines.indexOf(cancel);
              if (at >= 0) window.__b2eDeadlines.splice(at, 1);
            };
            window.__b2eDeadlines.push(cancel);
            return Promise.race([promise, deadline]).finally(cancel);
          };
          return true;
        })()`);

        // The accepted open's own reply, its epoch kept as a historical
        // fact only: no epoch getter is invented and no second wasm
        // instance exists.
        const openFacts = await b1Counts();
        assert.equal(openFacts.openedLog.length, 1, `opened log after the accepted source: ${JSON.stringify(openFacts.openedLog)}`);
        assert.equal(openFacts.openedLog[0].ok, true, `the accepted source's opened reply: ${JSON.stringify(openFacts.openedLog)}`);
        const acceptedEpoch = openFacts.openedLog[0].epoch;
        assert.equal(typeof acceptedEpoch, "number", `the accepted source's actual opened epoch: ${JSON.stringify(openFacts.openedLog)}`);
        const acceptedOpenRecord = openFacts.openedLog[0];
        assert.equal(openFacts.supportCalls, 1, `the accepted open's support queries: ${JSON.stringify(openFacts)}`);

        // The cine range is set through the local setter before the seed
        // show and read back through the local getter.
        await page.evaluate(`(() => window.__video.setFrameRange([1, 10]))()`);
        assert.deepEqual(await page.evaluate(`(() => window.__video.frameRange)()`), [1, 10],
          `the range getter did not return the set range`);

        // The qualified seed publication: settlement, request, witness,
        // embedded identity, source class and the saved full physical
        // RGBA bound to the qualified DOM hash, with its pixel opacity.
        const seedShow = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(${seedIndex});
          const request = window.__b2eRequests.at(-1) ?? null;
          await promise;
          return { shownIndex: window.__video.shownIndex, request };
        })()`);
        assert.equal(seedShow.shownIndex, seedIndex, `the seed show settled on ${JSON.stringify(seedShow)}`);
        assert.ok(seedShow.request !== null && seedShow.request.type === "show",
          `the seed show's request was not observed: ${JSON.stringify(seedShow.request)}`);
        assert.equal(seedShow.request.index, seedIndex, `the seed show's posted index: ${JSON.stringify(seedShow.request)}`);
        assert.equal(seedShow.request.epoch, acceptedEpoch,
          `the seed show was not issued under the recorded accepted epoch: ${JSON.stringify(seedShow.request)}`);
        const seedWitness = await waveWitness(canvasId, seedIndex, null);
        assert.equal(seedWitness.snapshot.width, GOLD.pattern.size,
          `the seed publication's worker extent width: ${JSON.stringify(seedWitness.snapshot)}`);
        assert.equal(seedWitness.snapshot.height, GOLD.pattern.size,
          `the seed publication's worker extent height: ${JSON.stringify(seedWitness.snapshot)}`);
        const seedIdentity = await waitforCode(page, seedIndex, 30, canvasId);
        assert.equal(seedIdentity.ok, true, `the seed frame ${seedIndex} identity: ${JSON.stringify(seedIdentity)}`);
        await assertChromaClass(canvasId, seedWitness, false);
        const seedPixels = await page.evaluate(`(async () => {
          const canvas = document.getElementById(${JSON.stringify(canvasId)});
          const reader = document.createElement("canvas"); reader.width = 64; reader.height = 64;
          const context = reader.getContext("2d", { willReadFrequently: true });
          context.drawImage(canvas, 0, 0);
          const rgba = context.getImageData(0, 0, 64, 64).data;
          let opaque = 0;
          for (let pixel = 3; pixel < rgba.length; pixel += 4) { if (rgba[pixel] === 255) opaque += 1; }
          const digest = await crypto.subtle.digest("SHA-256", rgba);
          return { length: rgba.length, opaque, total: 64 * 64,
            hash: Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, "0")).join("") };
        })()`);
        assert.equal(seedPixels.length, 64 * 64 * 4, `the seed's RGBA byte extent: ${JSON.stringify(seedPixels)}`);
        assert.equal(seedPixels.opaque, seedPixels.total,
          `the seed bitmap is not 4096 of 4096 opaque pixels over its 16384 RGBA bytes: ${JSON.stringify(seedPixels)}`);
        assert.equal(seedPixels.hash, seedWitness.dom.hash,
          `the saved seed RGBA is not this row's qualified publication: ${JSON.stringify({ seedPixels, dom: seedWitness.dom })}`);

        // The seed's accepted facts: same-module selection, metadata,
        // callbacks, named ring history, shown reply and the posted
        // request baseline.
        const probe1 = await b1SelectionProbe(1);
        assert.equal(probe1.parse, "ok", `the seed probe's parse: ${JSON.stringify(probe1)}`);
        assert.equal(probe1.selection, seedIndex, `the same-module selection after the seed show: ${JSON.stringify(probe1)}`);
        assert.equal(probe1.numSlices, samples, `the same-module numSlices under the accepted source: ${JSON.stringify(probe1)}`);
        assert.equal(probe1.initializerCalls, 1, `a second wasm instance appeared: ${JSON.stringify(probe1)}`);
        const seedFacts = await b1Counts();
        assert.equal(seedFacts.openedLog.length, 1, `opened log after the seed: ${JSON.stringify(seedFacts.openedLog)}`);
        const seedShownLog = seedFacts.shownLog.slice();
        assert.equal(seedShownLog.length, 1, `the seed's shown reply history: ${JSON.stringify(seedShownLog)}`);
        assert.equal(seedShownLog[0].ok, true, `the seed's shown reply: ${JSON.stringify(seedShownLog)}`);
        assert.equal(seedShownLog[0].index, seedIndex, `the seed's shown index: ${JSON.stringify(seedShownLog)}`);
        assert.ok(seedShownLog[0].events !== null && seedShownLog[0].events > 0,
          `the seed's shown reply carried no drained ring bytes: ${JSON.stringify(seedShownLog)}`);
        const seedMeta = await page.evaluate(`(() => window.__video.metadata)()`);
        const seedEvents = await page.evaluate(`(() => window.__b2eEvents.slice())()`);
        assert.deepEqual(seedEvents, [seedIndex], `the seed's frame history: ${JSON.stringify(seedEvents)}`);
        const seedRing = await page.evaluate(`(() => window.__b2eRing.slice())()`);
        assert.ok(seedRing.length >= 1, `no named ring record after the seed's publication: ${JSON.stringify(seedRing)}`);
        assert.ok(seedRing.some((event) => event?.name === "frame.presented"),
          `no frame.presented fact after the seed's publication: ${JSON.stringify(seedRing)}`);
        const seedRequests = await page.evaluate(`(() => window.__b2eRequests.slice())()`);
        const seedDecodes = seedFacts.decodes;

        // Arm the hold on the next actual isConfigSupported, issue the
        // crop4 replacement through the public open with its settlement
        // recorder attached at issue, and bind the reached-hold notice to
        // the candidate's own request id, issued intent, stream kind and
        // hold nonce, with the actual original answer's own supported
        // scalar observed there.
        const armed = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const held = window.__b2Wait(worker, "the reached-support-hold notice never arrived", 60_000,
            (data) => data?.op === "b1held");
          const armedAck = window.__b2Wait(worker, "the b1armed acknowledgement timed out", 30_000,
            (data) => data?.op === "b1armed");
          worker.postMessage({ op: "b1arm" });
          await armedAck;
          const input = ${candidateOpen};
          const promise = window.__video.open(input);
          const request = window.__b2eRequests.at(-1) ?? null;
          window.__b2eOpenCount = 0;
          window.__b2eOpenSettled = promise.then(
            () => { window.__b2eOpenCount += 1; return { ok: true }; },
            (error) => { window.__b2eOpenCount += 1;
              return { ok: false, code: error.code, name: error.name, message: String(error.message ?? error) }; },
          );
          const notice = await held;
          return { notice, request, requests: window.__b2eRequests.slice() };
        })()`);
        assert.ok(armed.request !== null && armed.request.type === "open",
          `the candidate's open request was not observed: ${JSON.stringify(armed.requests)}`);
        assert.equal(armed.request.kind, 1, `the candidate's stream kind: ${JSON.stringify(armed.request)}`);
        assert.equal(typeof armed.request.intent, "number", `the candidate's issued intent: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.notice.requestId, armed.request.id,
          `the held notice does not name the candidate's own open request: ${JSON.stringify({ notice: armed.notice, request: armed.request })}`);
        assert.equal(armed.notice.kind, armed.request.kind,
          `the held notice's stream kind: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.intent, armed.request.intent,
          `the held notice's intent: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.nonce, 1, `the hold's nonce: ${JSON.stringify(armed.notice)}`);
        assert.equal(typeof armed.notice.codec, "string", `the held query's codec: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.supported, true,
          `the held original answer's supported scalar: ${JSON.stringify(armed.notice)}`);

        // While held: no candidate settlement, no shown movement, no
        // frame callback, no extra source request and no decode, with
        // the actual selection still the seed's.
        assert.equal(await page.evaluate(`(() => window.__b2eOpenCount)()`), 0,
          `the held candidate settled during the hold`);
        assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), seedIndex,
          `the held candidate claimed a publication during the hold`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2eEvents.slice())()`), [seedIndex],
          `a frame callback fired during the hold`);
        const holdCounts = await b1Counts();
        assert.equal(holdCounts.openedLog.length, 1, `a candidate reply arrived during the hold: ${JSON.stringify(holdCounts.openedLog)}`);
        assert.deepEqual(holdCounts.shownLog, seedShownLog, `a shown reply arrived during the hold: ${JSON.stringify(holdCounts.shownLog)}`);
        assert.equal(holdCounts.supportCalls, 2, `actual support queries, seed then candidate: ${JSON.stringify(holdCounts)}`);
        assert.equal(holdCounts.holdCount, 1, `held support queries: ${JSON.stringify(holdCounts)}`);
        assert.equal(holdCounts.decodes, seedDecodes, `a decode submission crossed the hold: seed ${seedDecodes} now ${holdCounts.decodes}`);
        const probe2 = await b1SelectionProbe(2);
        assert.equal(probe2.parse, "ok", `the hold probe's parse: ${JSON.stringify(probe2)}`);
        assert.equal(probe2.selection, seedIndex, `the Session selection during the hold: ${JSON.stringify(probe2)}`);
        assert.equal(probe2.numSlices, samples, `the numSlices during the hold: ${JSON.stringify(probe2)}`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2eRequests.slice())()`),
          [...seedRequests, armed.request], `an extra source request crossed the hold`);

        // The causal arm: the scheduled notice precedes the throw and is
        // not itself proof of the error. The browser's actual Worker
        // error event and the public error callback below are.
        await b2Command("b1errarm", "b1errscheduled");
        const workerError = await page.evaluate(`(async () => {
          const facts = await window.__b2eRace(window.__b2eWorkerError, 60_000,
            "the tagged worker error event never arrived");
          return facts;
        })()`);
        assert.ok(workerError !== null && typeof workerError.message === "string"
            && workerError.message.includes(B2E_ERROR_TAG),
          `the browser's actual Worker error event did not name the tagged exception: ${JSON.stringify(workerError)}`);
        assert.equal(await page.evaluate(`(() => window.__b2eDeadlines.length)()`), 0,
          `a correctness deadline survived the tagged error observation`);
        // The event entry is recorded separately from the pending open's
        // settlement: the rejection happened inside the source before its
        // own listeners, but the attached recorder runs in a later
        // microtask, so it is deliberately not required to have run
        // inside the event observation above.
        const openOutcome = await page.evaluate(`(async () => {
          const settled = await window.__b2eRace(window.__b2eOpenSettled, 90_000,
            "the pending open did not settle within the correctness deadline");
          return { settled, count: window.__b2eOpenCount, sourceErrors: window.__b2eSourceErrors.slice() };
        })()`);
        assert.equal(openOutcome.settled.ok, false, `the pending open resolved: ${JSON.stringify(openOutcome.settled)}`);
        assert.equal(openOutcome.settled.code, VIDEO_ERROR_CODE0, `the pending open's code: ${JSON.stringify(openOutcome.settled)}`);
        assert.equal(openOutcome.settled.name, "VideoError", `the pending open's error shape: ${JSON.stringify(openOutcome.settled)}`);
        assert.equal(openOutcome.count, 1, `the pending open settled more than once: ${openOutcome.count}`);
        assert.equal(openOutcome.sourceErrors.length, 1,
          `the public error callback fired ${JSON.stringify(openOutcome.sourceErrors)} times`);
        assert.equal(openOutcome.sourceErrors[0].code, VIDEO_ERROR_CODE0,
          `the public error callback's code: ${JSON.stringify(openOutcome.sourceErrors)}`);
        assert.ok(typeof openOutcome.sourceErrors[0].message === "string"
            && openOutcome.sourceErrors[0].message.includes(B2E_ERROR_TAG),
          `the public error callback's message does not name the tagged exception: ${JSON.stringify(openOutcome.sourceErrors)}`);
        assert.equal(await page.evaluate(`(() => window.__b2eDeadlines.length)()`), 0,
          `a correctness deadline survived the pending-open observation`);
        // The seed source stays adopted through the error: its public
        // metadata and shown claim are untouched by the rejection.
        assert.deepEqual(await page.evaluate(`(() => window.__video.metadata)()`), seedMeta,
          `the public metadata moved across the tagged error`);
        assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), seedIndex,
          `the public shown claim moved across the tagged error`);

        // The later failed-state gates, each observed locally with no
        // production post, and the pending open's original VideoError0
        // outcome kept separate from them: setFrame and a newly
        // attempted shape-valid open both refuse VideoError0, resize
        // throws VideoControlRefused naming state, and the recorded
        // request ids prove nothing was posted. The local range setter
        // is never required to reject.
        const requestIdsBefore = await page.evaluate(`(() => window.__b2eRequests.map((request) => request.id))()`);
        const laterShow = await page.evaluate(`(async () => {
          const before = window.__b2eRequests.length;
          let settled = null;
          await window.__video.setFrame(${seedIndex}).then(() => { settled = { ok: true }; },
            (error) => { settled = { ok: false, code: error.code, name: error.name, message: String(error.message ?? error) }; });
          return { settled, posted: window.__b2eRequests.length - before };
        })()`);
        assert.equal(laterShow.settled.ok, false, `the later setFrame resolved: ${JSON.stringify(laterShow.settled)}`);
        assert.equal(laterShow.settled.code, VIDEO_ERROR_CODE0, `the later setFrame's code: ${JSON.stringify(laterShow.settled)}`);
        assert.equal(laterShow.settled.name, "VideoError", `the later setFrame's error shape: ${JSON.stringify(laterShow.settled)}`);
        assert.equal(laterShow.posted, 0, `the later setFrame posted a command`);
        const laterOpen = await page.evaluate(`(async () => {
          const before = window.__b2eRequests.length;
          const input = ${candidateOpen};
          let settled = null;
          await window.__video.open(input).then(() => { settled = { ok: true }; },
            (error) => { settled = { ok: false, code: error.code, name: error.name, message: String(error.message ?? error) }; });
          return { settled, posted: window.__b2eRequests.length - before };
        })()`);
        assert.equal(laterOpen.settled.ok, false, `the newly attempted open resolved: ${JSON.stringify(laterOpen.settled)}`);
        assert.equal(laterOpen.settled.code, VIDEO_ERROR_CODE0, `the newly attempted open's code: ${JSON.stringify(laterOpen.settled)}`);
        assert.equal(laterOpen.settled.name, "VideoError", `the newly attempted open's error shape: ${JSON.stringify(laterOpen.settled)}`);
        assert.equal(laterOpen.posted, 0, `the newly attempted open posted a command`);
        const laterResize = await page.evaluate(`(() => {
          const before = window.__b2eRequests.length;
          try {
            window.__video.resize(64, 64, 1);
            return { threw: false, posted: window.__b2eRequests.length - before };
          } catch (error) {
            return { threw: true, name: error.name, control: error.control,
              message: String(error.message ?? error), posted: window.__b2eRequests.length - before };
          }
        })()`);
        assert.equal(laterResize.threw, true, `the later resize did not throw: ${JSON.stringify(laterResize)}`);
        assert.equal(laterResize.name, "VideoControlRefused", `the later resize's error shape: ${JSON.stringify(laterResize)}`);
        assert.equal(laterResize.control, "state", `the later resize's refused control: ${JSON.stringify(laterResize)}`);
        assert.equal(laterResize.posted, 0, `the later resize posted a command`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2eRequests.map((request) => request.id))()`),
          requestIdsBefore, `a production command crossed the failed-state gates`);
        assert.deepEqual(await page.evaluate(`(() => window.__video.frameRange)()`), [1, 10],
          `the local range moved across the failed-state gates`);

        // A fresh nonce diagnostic task barrier: an answered pong proves
        // this worker's own event loop still runs, which an uncaught
        // exception alone never disproved. A timeout alone would never
        // prove a stopped VM either, so an unanswered barrier fails this
        // row honestly instead of being described as destruction.
        const pong1 = await ping(1001);
        assert.equal(pong1.nonce, 1001, `the diagnostic barrier's nonce: ${JSON.stringify(pong1)}`);
        assert.equal(await page.evaluate(`(() => window.__b2Pending.length)()`), 0,
          `a diagnostic barrier wait survived its own answer`);

        // The worker answered: the wait for the held candidate's own
        // original opened reply registers BEFORE the real support answer
        // is released, matching that operation's own id only.
        await page.evaluate(`(() => {
          const worker = window.__videoWorker;
          const candidateId = ${JSON.stringify(armed.request.id)};
          window.__b2eOpened = window.__b2Wait(worker, "the candidate's own native opened reply never arrived", 60_000,
            (data) => data?.type === "opened" && data?.id === candidateId);
          return true;
        })()`);
        const released = await b2Command("b1release", "b1released");
        assert.equal(released.hadHold, true, `the release found no held answer: ${JSON.stringify(released)}`);

        // The same operation's actual reply, by its own id and intent
        // and its real outcome, never a video_error substitute and never
        // the global last-refusal, which this row never reads. A valid
        // source-distinguishable candidate legitimately accepts natively
        // because the public error handler released nothing natively and
        // invalidated no open intent.
        const nativeReply = await page.evaluate(`(async () => window.__b2eOpened)()`);
        assert.equal(nativeReply.id, armed.request.id,
          `the candidate's native opened reply is not its own operation: ${JSON.stringify(nativeReply)}`);
        assert.equal(nativeReply.intent, armed.request.intent,
          `the candidate's native opened reply is not its own operation: ${JSON.stringify(nativeReply)}`);
        assert.equal(nativeReply.ok, true, `the candidate's native opened reply: ${JSON.stringify(nativeReply)}`);
        assert.equal(typeof nativeReply.epoch, "number",
          `the candidate's native opened epoch: ${JSON.stringify(nativeReply)}`);
        assert.notEqual(nativeReply.epoch, acceptedEpoch,
          `the candidate's accepted epoch is the seed's own: ${JSON.stringify({ nativeReply, acceptedEpoch })}`);

        // A subsequent task barrier, then the wrapper's own record beside
        // the forwarded reply: the accepted source's entry is unchanged
        // and the candidate's own entry carries its real acceptance.
        const pong2 = await ping(1002);
        assert.equal(pong2.nonce, 1002, `the continuation barrier's nonce: ${JSON.stringify(pong2)}`);
        const afterContinuation = await b1Counts();
        assert.equal(afterContinuation.openedLog.length, 2, `the opened log after the continuation: ${JSON.stringify(afterContinuation.openedLog)}`);
        assert.deepEqual(afterContinuation.openedLog[0], acceptedOpenRecord,
          `the accepted source's opened reply moved: ${JSON.stringify(afterContinuation.openedLog)}`);
        assert.deepEqual(afterContinuation.openedLog[1],
          { id: armed.request.id, ok: true, epoch: nativeReply.epoch, code: null, intent: armed.request.intent },
          `the candidate's own recorded opened reply: ${JSON.stringify(afterContinuation.openedLog)}`);
        assert.equal(afterContinuation.supportCalls, 2, `a new support query crossed the continuation: ${JSON.stringify(afterContinuation)}`);
        assert.equal(afterContinuation.holdCount, 1, `a second hold crossed the continuation: ${JSON.stringify(afterContinuation)}`);
        assert.deepEqual(afterContinuation.shownLog, seedShownLog,
          `a shown reply arrived after the continuation: ${JSON.stringify(afterContinuation.shownLog)}`);
        assert.equal(afterContinuation.decodes, seedDecodes,
          `a decode submission crossed the candidate's acceptance: seed ${seedDecodes} now ${afterContinuation.decodes}`);

        // The page's pending promise keeps its original VideoError0
        // settled exactly once, the public error callback stays at one,
        // and no candidate-owned main metadata, range, shown claim, frame
        // or ring callback is adopted from the late reply.
        const settledState = await page.evaluate(`(async () => {
          const settled = await window.__b2eOpenSettled;
          return { settled, count: window.__b2eOpenCount, sourceErrors: window.__b2eSourceErrors.slice() };
        })()`);
        assert.equal(settledState.settled.ok, false, `the page's pending promise resolved: ${JSON.stringify(settledState.settled)}`);
        assert.equal(settledState.settled.code, VIDEO_ERROR_CODE0,
          `the page's pending promise moved off its original code: ${JSON.stringify(settledState.settled)}`);
        assert.equal(settledState.count, 1, `the page's pending promise settled ${settledState.count} times`);
        assert.equal(settledState.sourceErrors.length, 1,
          `the public error callback fired again: ${JSON.stringify(settledState.sourceErrors)}`);
        assert.deepEqual(await page.evaluate(`(() => window.__video.metadata)()`), seedMeta,
          `the public metadata was adopted from the late reply`);
        assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), seedIndex,
          `the public shown claim was adopted from the late reply`);
        assert.deepEqual(await page.evaluate(`(() => window.__video.frameRange)()`), [1, 10],
          `the public range was adopted from the late reply`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2eEvents.slice())()`), [seedIndex],
          `a frame callback fired from the late reply: ${JSON.stringify(await page.evaluate(`(() => window.__b2eEvents.slice())()`))}`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2eRing.slice())()`), seedRing,
          `the named ring history moved after the late reply`);
        const probe3 = await b1SelectionProbe(3);
        assert.equal(probe3.parse, "ok", `the post-continuation probe's parse: ${JSON.stringify(probe3)}`);
        assert.equal(probe3.initializerCalls, 1, `a second wasm instance appeared: ${JSON.stringify(probe3)}`);
        // The worker-side same-module state is the worker's own accepted
        // candidate's after its legitimate native acceptance, not a
        // main-thread fact: the public source state and terminal gates
        // re-proved above are the non-adoption evidence, and no producer
        // epoch cache is invented here. The probe's own values are
        // recorded as observed facts only.
        console.log(`f241-worker-error worker-side probe after the late acceptance: ${JSON.stringify(probe3)}`);

        // The physical seed3 bitmap is compared by its own hash and
        // extent without a recovery show and without requiring the
        // producer's presented index or revision, which the worker
        // legitimately advances and clears when its own acceptance
        // replaced the presentation association while the old bitmap
        // remains.
        const retainedSnapshot = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const wait = window.__b2Wait(worker, "the retained canvas snapshot timed out", 60_000,
            (data) => data?.op === "d2snapshot");
          worker.postMessage({ type: "d2snapshot" });
          return await wait;
        })()`);
        assert.equal(retainedSnapshot.width, seedWitness.snapshot.width,
          `the retained extent width moved: ${JSON.stringify(retainedSnapshot)}`);
        assert.equal(retainedSnapshot.height, seedWitness.snapshot.height,
          `the retained extent height moved: ${JSON.stringify(retainedSnapshot)}`);
        assert.equal(retainedSnapshot.hash, seedWitness.snapshot.hash,
          `the worker's bitmap changed: ${JSON.stringify({ retained: retainedSnapshot, seed: seedWitness.snapshot })}`);
        const retainedPixels = await page.evaluate(`(async () => {
          const canvas = document.getElementById(${JSON.stringify(canvasId)});
          const reader = document.createElement("canvas"); reader.width = 64; reader.height = 64;
          const context = reader.getContext("2d", { willReadFrequently: true });
          context.drawImage(canvas, 0, 0);
          const rgba = context.getImageData(0, 0, 64, 64).data;
          let opaque = 0;
          for (let pixel = 3; pixel < rgba.length; pixel += 4) { if (rgba[pixel] === 255) opaque += 1; }
          const digest = await crypto.subtle.digest("SHA-256", rgba);
          return { length: rgba.length, opaque,
            hash: Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, "0")).join("") };
        })()`);
        assert.equal(retainedPixels.length, seedPixels.length, `the retained RGBA length moved: ${JSON.stringify(retainedPixels)}`);
        assert.equal(retainedPixels.opaque, seedPixels.opaque, `the retained bitmap's pixel opacity moved: ${JSON.stringify(retainedPixels)}`);
        assert.equal(retainedPixels.hash, seedPixels.hash,
          `the retained bitmap changed: ${JSON.stringify({ retainedPixels, seedPixels })}`);

        // The repeated public gates after the late native acceptance:
        // still local, still by name, still nothing posted.
        const gateRequestIds = await page.evaluate(`(() => window.__b2eRequests.map((request) => request.id))()`);
        const gateShow = await page.evaluate(`(async () => {
          const before = window.__b2eRequests.length;
          let settled = null;
          await window.__video.setFrame(${seedIndex}).then(() => { settled = { ok: true }; },
            (error) => { settled = { ok: false, code: error.code, name: error.name }; });
          return { settled, posted: window.__b2eRequests.length - before };
        })()`);
        assert.equal(gateShow.settled.ok, false, `the repeated setFrame resolved: ${JSON.stringify(gateShow.settled)}`);
        assert.equal(gateShow.settled.code, VIDEO_ERROR_CODE0, `the repeated setFrame's code: ${JSON.stringify(gateShow.settled)}`);
        assert.equal(gateShow.posted, 0, `the repeated setFrame posted a command`);
        const gateOpen = await page.evaluate(`(async () => {
          const before = window.__b2eRequests.length;
          const input = ${candidateOpen};
          let settled = null;
          await window.__video.open(input).then(() => { settled = { ok: true }; },
            (error) => { settled = { ok: false, code: error.code, name: error.name }; });
          return { settled, posted: window.__b2eRequests.length - before };
        })()`);
        assert.equal(gateOpen.settled.ok, false, `the repeated open resolved: ${JSON.stringify(gateOpen.settled)}`);
        assert.equal(gateOpen.settled.code, VIDEO_ERROR_CODE0, `the repeated open's code: ${JSON.stringify(gateOpen.settled)}`);
        assert.equal(gateOpen.posted, 0, `the repeated open posted a command`);
        const gateResize = await page.evaluate(`(() => {
          const before = window.__b2eRequests.length;
          try {
            window.__video.resize(64, 64, 1);
            return { threw: false, posted: window.__b2eRequests.length - before };
          } catch (error) {
            return { threw: true, name: error.name, control: error.control,
              posted: window.__b2eRequests.length - before };
          }
        })()`);
        assert.equal(gateResize.threw, true, `the repeated resize did not throw: ${JSON.stringify(gateResize)}`);
        assert.equal(gateResize.name, "VideoControlRefused", `the repeated resize's error shape: ${JSON.stringify(gateResize)}`);
        assert.equal(gateResize.control, "state", `the repeated resize's refused control: ${JSON.stringify(gateResize)}`);
        assert.equal(gateResize.posted, 0, `the repeated resize posted a command`);
        assert.deepEqual(await page.evaluate(`(() => window.__b2eRequests.map((request) => request.id))()`),
          gateRequestIds, `a production command crossed the repeated gates`);

        // The row's own disposal registries end empty on the success
        // path: every settled wait unregistered itself and every
        // correctness deadline cancelled and unregistered itself, so no
        // listener or timer outlives the row here and the finally's
        // drain below owns only what a failure path left behind.
        assert.equal(await page.evaluate(`(() => window.__b2Pending.length)()`), 0,
          `a row-owned wait outlived the row's success`);
        assert.equal(await page.evaluate(`(() => window.__b2eDeadlines.length)()`), 0,
          `a row-owned correctness deadline outlived the row's success`);

        // This row's tagged exception is the only error it may have
        // produced: nothing unrelated is silenced, and any other console
        // error is this row's failure. The run-level classification below
        // repeats the guard for anything arriving after this point.
        const consoleSnapshot = consoleErrors.slice();
        assert.ok(consoleSnapshot.every((entry) => entry.includes(B2E_ERROR_TAG)),
          `an untagged console error arrived: ${JSON.stringify(consoleSnapshot)}`);
      } catch (error) {
        primaryError = error;
      } finally {
        // First, dispose whatever row-owned waits and correctness
        // deadlines are still registered and remove the row's own error
        // listener, so a failed setup or a thrown post can never leave a
        // listener or timer in the page.
        let disposed = null;
        try {
          disposed = await page.evaluate(`(() => {
            const pending = window.__b2Pending ?? [];
            window.__b2Pending = [];
            let ran = 0;
            const failures = [];
            for (const dispose of pending.splice(0)) {
              try { dispose(); ran += 1; } catch (error) {
                failures.push(String(error?.message ?? error));
              }
            }
            const deadlines = window.__b2eDeadlines ?? [];
            window.__b2eDeadlines = [];
            let cancelled = 0;
            const deadlineFailures = [];
            for (const cancel of deadlines.splice(0)) {
              try { cancel(); cancelled += 1; } catch (error) {
                deadlineFailures.push(String(error?.message ?? error));
              }
            }
            let errorDisposeProblem = null;
            try {
              if (typeof window.__b2eErrorDispose === "function") window.__b2eErrorDispose();
            } catch (error) { errorDisposeProblem = String(error?.message ?? error); }
            return { ran, failures, cancelled, deadlineFailures, errorDisposeProblem };
          })()`);
        } catch (disposalError) {
          if (cleanupProblem === null) {
            cleanupProblem = `the pending-wait disposal ask failed: ${disposalError instanceof Error ? disposalError.message : String(disposalError)}`;
          }
          console.log(`f241-worker-error disposal ask failed: ${disposalError instanceof Error ? disposalError.message : String(disposalError)}`);
        }
        if (disposed !== null && (disposed.failures.length > 0 || disposed.deadlineFailures.length > 0
            || disposed.errorDisposeProblem !== null) && cleanupProblem === null) {
          cleanupProblem = `the pending-wait disposal threw: ${JSON.stringify(disposed)}`;
        }
        // This row's own cleanup, on every path: the source is closed
        // only here, after every assertion above, so the native
        // transaction stayed an error test and never became a release
        // test, and the supplied worker is always explicitly terminated,
        // even when the close throws. Cleanup failures do not replace
        // the primary failure, and an otherwise passing row fails on
        // them below.
        let cleanup = null;
        try {
          cleanup = await page.evaluate(`(() => {
            const row = window.__b2eRow;
            window.__b2eRow = null;
            if (row === null || row === undefined) {
              return { hadSource: false, hadWorker: false, closeError: null, terminateError: null };
            }
            let closeError = null;
            if (row.source !== null && row.source !== undefined) {
              try { row.source.close(); } catch (error) { closeError = String(error?.message ?? error); }
            }
            let terminateError = null;
            if (row.worker !== null && row.worker !== undefined) {
              try { row.worker.terminate(); } catch (error) { terminateError = String(error?.message ?? error); }
            }
            return { hadSource: row.source !== null && row.source !== undefined,
              hadWorker: row.worker !== null && row.worker !== undefined, closeError, terminateError };
          })()`);
        } catch (cleanupError) {
          if (cleanupProblem === null) {
            cleanupProblem = `the cleanup ask failed: ${cleanupError instanceof Error ? cleanupError.message : String(cleanupError)}`;
          }
          console.log(`f241-worker-error cleanup ask failed: ${cleanupError instanceof Error ? cleanupError.message : String(cleanupError)}`);
        }
        if (cleanup !== null) {
          if (cleanup.closeError !== null || cleanup.terminateError !== null) {
            if (cleanupProblem === null) {
              cleanupProblem = `close error ${JSON.stringify(cleanup.closeError)}, terminate error ${JSON.stringify(cleanup.terminateError)}`;
            }
          }
          console.log(`f241-worker-error row cleanup: ${JSON.stringify({ ...cleanup, disposed })}`);
        }
      }
      // A failing row keeps its original failure, with the cleanup
      // evidence logged beside it in the finally. An otherwise passing
      // row MUST fail when its own cleanup failed, by this named cleanup
      // assertion.
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-worker-error cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    };

    await check("waveB2b uncaught worker error: the pending crop4 candidate rejects VideoError0 exactly once on the browser's actual tagged Worker error event and the public onError callback, the later open0, setFrame0 and state resize stay local without posting, the nonce task barrier answers the still-live worker, the released candidate's own opened reply is accepted natively by its own id and intent with no main-thread adoption, and the seed3 range, metadata, ring, callback and physical RGBA stay retained", async () => {
      await b2ErrorRow({ canvasId: "b2ecanvas1", loadInput: B2_LOAD_RAW,
        samples: FRAMES, seedIndex: 3, candidateOpen: B2_OPEN_CROP });
    });

    /**
     * The wave B3a instrumentation, reusing the accepted wrapper family and
     * the same-module probe family. One ask to the b3counts op returns the
     * delegated native video_show counter the B3a selection shim keeps;
     * VideoDecoder.decode submissions stay on the existing b1counts ask, so
     * the two submission records are separate observations.
     */
    const b3Counts = async () => page.evaluate(`(async () => {
      const worker = window.__videoWorker;
      // The row-owned wait factory registers this ask's listener and its
      // deadline in the row's pending registry BEFORE the post, so a
      // synchronous post throw leaves the registered wait to the row's
      // finally disposal, and either settlement disposes it immediately.
      // The factory's own settled reaction observes a losing timeout
      // rejection, so nothing here can strand a timer or a listener.
      const counts = window.__b3Wait(worker, "the b3 counts ask timed out", 30_000,
        (data) => data?.op === "b3counts");
      worker.postMessage({ op: "b3counts" });
      return await counts;
    })()`);

    /** The invalid raw B payload, preconstructed before any candidate work. */
    const b3PrefetchB = async () => {
      const length = await page.evaluate(`(async () => {
        window.__b3bBytes = new Uint8Array(await (await fetch("/clip")).arrayBuffer());
        return window.__b3bBytes.byteLength;
      })()`);
      assert.equal(length, B1C_INVALID_RAW_REQUEST.byteLength,
        `the preconstructed B payload's byte length: ${length}`);
    };

    /**
     * One fresh canvas, one supplied B3a wrapper worker and one live seed
     * source through its actual production load, with this row's own
     * resources captured before the load can fail so the finally closes
     * what THIS row created, never a previous row's through stale globals.
     * The row's deadline ownership is installed before the load, so the
     * loader's protocol phase after the Worker capture is bounded by the
     * same row-owned race as every later await; the upstream import and
     * fetch policy is untouched.
     */
    const b3InstallRace = async () => page.evaluate(`(() => {
      // Fresh registries, initialized unconditionally once before this
      // row's seed and then preserved: the observer installation and the
      // whole row keep this exact array, so a deadline registered before
      // the observer installation stays owned by this row and the row's
      // finally drains it. No prior row's cleanup success is ever assumed,
      // and a live seed's race is never reset after this point.
      window.__b3Deadlines = [];
      window.__b3Race = (promise, deadlineMs, describe) => {
        let timer = null;
        const deadline = new Promise((_, reject) => {
          timer = setTimeout(() => reject(new Error(describe)), deadlineMs);
        });
        const cancel = () => {
          if (timer !== null) { clearTimeout(timer); timer = null; }
          const at = window.__b3Deadlines.indexOf(cancel);
          if (at >= 0) window.__b3Deadlines.splice(at, 1);
        };
        window.__b3Deadlines.push(cancel);
        return Promise.race([promise, deadline]).finally(cancel);
      };
    })()`);

    const b3SeedSource = async (canvasId, workerPath) => {
      await waveCanvas(canvasId);
      await b3InstallRace();
      const seed = await page.evaluate(`(async () => {
        const { loadVideo } = await import("/lib/video.js");
        const stream = new Uint8Array(await (await fetch("/clip")).arrayBuffer());
        const canvas = document.getElementById(${JSON.stringify(canvasId)});
        window.__videoWorker = new Worker(${JSON.stringify(workerPath)}, { type: "module" });
        window.__b3Row = { worker: window.__videoWorker, source: null };
        const source = await window.__b3Race(loadVideo({ canvas, moduleUrl: "/b3-selection-glue.mjs",
          stream: { uid: "${STREAM_UID}", bitsStored: 8, bytes: stream },
          worker: () => window.__videoWorker }), 90_000,
          "the seed source's load did not settle within the correctness deadline");
        window.__video = source;
        window.__b3Row.source = source;
        return { samples: source.samples, visibleWidth: source.metadata?.visibleWidth,
          visibleHeight: source.metadata?.visibleHeight };
      })()`);
      assert.equal(seed.samples, FRAMES, `the seed source's samples: ${JSON.stringify(seed)}`);
      assert.equal(seed.visibleWidth, 64, `the seed source's visible width: ${JSON.stringify(seed)}`);
      assert.equal(seed.visibleHeight, 64, `the seed source's visible height: ${JSON.stringify(seed)}`);
    };

    /**
     * The row's observers, all installed before any stimulus: the frame
     * callback, the named ring records, the request records, and the row's
     * pending-wait list and wait factory. The row-owned correctness
     * deadline helper is installed before the seed load itself by
     * b3InstallRace, so the loader's protocol phase is bounded by the same
     * race and this installation preserves that ownership instead of
     * resetting it. The wait factory is the accepted pattern: every wait
     * registers its disposal before its stimulus, deregisters on either
     * settlement, and whatever is still pending after a failed row is
     * disposed by the row's finally.
     */
    const b3InstallObservers = async () => page.evaluate(`(() => {
      window.__b3Events = []; window.__b3Ring = []; window.__b3Requests = [];
      window.__b3Pending = [];
      window.__b3Wait = (worker, describe, deadlineMs, matches) => {
        const pending = window.__b3Pending;
        let timer = null;
        let listen = null;
        const dispose = () => {
          if (timer !== null) { clearTimeout(timer); timer = null; }
          worker.removeEventListener("message", listen);
        };
        const settle = () => {
          const at = pending.indexOf(dispose);
          if (at >= 0) pending.splice(at, 1);
        };
        const promise = new Promise((resolve, reject) => {
          listen = (event) => {
            if (matches(event.data)) {
              settle();
              dispose();
              resolve(event.data);
            }
          };
          timer = setTimeout(() => {
            settle();
            dispose();
            reject(new Error(describe));
          }, deadlineMs);
          worker.addEventListener("message", listen);
        });
        pending.push(dispose);
        promise.then(settle, settle);
        return promise;
      };
      window.__video.onFrame((event) => window.__b3Events.push(event.index));
      const jsonSafe = (value) => JSON.parse(JSON.stringify(value,
        (_key, item) => (typeof item === "bigint" ? item.toString() : item)));
      window.__video.onEvents((events) => window.__b3Ring.push(...Array.from(events ?? [], (event) => ({
        name: typeof event?.name === "string" ? event.name : null,
        viewport: typeof event?.viewport === "number" ? event.viewport : null,
        seq: typeof event?.seq === "bigint" ? event.seq.toString() : null,
        payload: event?.payload === null || event?.payload === undefined
          ? null : jsonSafe(event.payload),
      }))));
      const originalPost = window.__videoWorker.postMessage.bind(window.__videoWorker);
      window.__videoWorker.postMessage = (message, transfer) => {
        if (message?.type === "open") window.__b3Requests.push({ type: "open", id: message.id,
          kind: message.input?.kind === "instance" ? 1 : 0, intent: message.intent,
          byteLength: message.input?.bytes?.byteLength ?? null,
          uid: typeof message.input?.uid === "string" ? message.input.uid : null,
          bitsStored: typeof message.input?.bitsStored === "number" ? message.input.bitsStored : null });
        if (message?.type === "show") window.__b3Requests.push({ type: "show", id: message.id,
          index: message.index, epoch: message.epoch });
        if (message?.type === "resize") window.__b3Requests.push({ type: "resize", geometry: message.geometry,
          epoch: message.epoch, cssWidth: message.cssWidth, cssHeight: message.cssHeight, dpr: message.dpr });
        // The payload and its transfer arguments are forwarded exactly as issued.
        return originalPost(message, transfer);
      };
      return true;
    })()`);

    /**
     * The accepted seed's facts, one fully published frame 3: the opened
     * epoch, the posted show request, the physical witness, the embedded
     * identity, the neutral source class, the same-module probe, the shown
     * replies, the metadata, the ring history and both submission
     * baselines.
     */
    const b3SeedFacts = async (canvasId) => {
      const openFacts = await b1Counts();
      assert.equal(openFacts.openedLog.length, 1, `opened log after the accepted seed: ${JSON.stringify(openFacts.openedLog)}`);
      assert.equal(openFacts.openedLog[0].ok, true, `the seed's opened reply: ${JSON.stringify(openFacts.openedLog)}`);
      const seedEpoch = openFacts.openedLog[0].epoch;
      assert.equal(typeof seedEpoch, "number", `the seed's actual opened epoch: ${JSON.stringify(openFacts.openedLog)}`);
      const seedShow = await page.evaluate(`(async () => {
        const promise = window.__video.setFrame(3);
        const request = window.__b3Requests.at(-1) ?? null;
        await window.__b3Race(promise, 90_000,
          "the seed show's own shown reply did not settle within the correctness deadline");
        return { shownIndex: window.__video.shownIndex, request };
      })()`);
      assert.equal(seedShow.shownIndex, 3, `the seed show settled on ${JSON.stringify(seedShow)}`);
      assert.ok(seedShow.request !== null && seedShow.request.type === "show",
        `the seed show's request was not observed: ${JSON.stringify(seedShow.request)}`);
      assert.equal(seedShow.request.index, 3, `the seed show's posted index: ${JSON.stringify(seedShow.request)}`);
      assert.equal(seedShow.request.epoch, seedEpoch,
        `the seed show was not issued under the recorded accepted epoch: ${JSON.stringify(seedShow.request)}`);
      const seedWitness = await waveWitness(canvasId, 3, null);
      assert.equal(seedWitness.snapshot.width, GOLD.pattern.size,
        `the seed publication's worker extent width: ${JSON.stringify(seedWitness.snapshot)}`);
      assert.equal(seedWitness.snapshot.height, GOLD.pattern.size,
        `the seed publication's worker extent height: ${JSON.stringify(seedWitness.snapshot)}`);
      const seedIdentity = await waitforCode(page, 3, 30, canvasId);
      assert.equal(seedIdentity.ok, true, `the seed's frame 3 identity: ${JSON.stringify(seedIdentity)}`);
      await assertChromaClass(canvasId, seedWitness, false);
      const probe = await b1SelectionProbe(1);
      assert.equal(probe.parse, "ok", `the seed probe's parse: ${JSON.stringify(probe)}`);
      assert.equal(probe.selection, 3, `the same-module selection after the seed show: ${JSON.stringify(probe)}`);
      assert.equal(probe.numSlices, FRAMES, `the same-module numSlices under the seed: ${JSON.stringify(probe)}`);
      assert.equal(probe.initializerCalls, 1, `the initializer invocation count: ${JSON.stringify(probe)}`);
      const counts = await b1Counts();
      const seedShownLog = counts.shownLog.slice();
      assert.equal(seedShownLog.length, 1, `the seed's shown reply history: ${JSON.stringify(seedShownLog)}`);
      assert.equal(seedShownLog[0].ok, true, `the seed's shown reply: ${JSON.stringify(seedShownLog)}`);
      assert.equal(seedShownLog[0].index, 3, `the seed's shown index: ${JSON.stringify(seedShownLog)}`);
      assert.ok(seedShownLog[0].events !== null && seedShownLog[0].events > 0,
        `the seed's shown reply carried no drained ring bytes: ${JSON.stringify(seedShownLog)}`);
      const seedMeta = await page.evaluate(`(() => window.__video.metadata)()`);
      assert.deepEqual(await page.evaluate(`(() => window.__b3Events.slice())()`), [3],
        `the seed's frame history: ${JSON.stringify(await page.evaluate(`(() => window.__b3Events.slice())()`))}`);
      const seedRing = await page.evaluate(`(() => window.__b3Ring.slice())()`);
      assert.ok(seedRing.length >= 1, `no named ring record after the seed's publication: ${JSON.stringify(seedRing)}`);
      assert.ok(seedRing.some((event) => event?.name === "frame.presented"),
        `no frame.presented fact after the seed's publication: ${JSON.stringify(seedRing)}`);
      const showCalls = await b3Counts();
      assert.equal(typeof showCalls.showCalls, "number",
        `the native video_show counter: ${JSON.stringify(showCalls)}`);
      assert.equal(typeof showCalls.publishCalls, "number",
        `the delegated publisher counter: ${JSON.stringify(showCalls)}`);
      return { seedEpoch, seedShowId: seedShow.request.id, seedWitness,
        seedShownLog, seedMeta, seedRing, seedDecodes: counts.decodes,
        seedShowCalls: showCalls.showCalls, seedPublishCalls: showCalls.publishCalls };
    };

    /**
     * A's first public show2 qualification, shared by the adoption rows:
     * exactly one own posted show under A's own accepted epoch, exactly one
     * delegated native video_show call recorded separately from the decode
     * submissions, nonzero actual decode submissions, A's own successful
     * shown reply bound to its posted request, the frame history, the
     * qualified physical publication and its chroma class, and the
     * same-module selection at A's own table. The optional prior show id
     * list, default null, keeps the accepted seed-then-A assertion and
     * lets a row with additional earlier posted shows name its own full
     * order with A's own request appended last.
     */
    const b3QualifyFirstShow = async (canvasId, aEpoch, seedShowId, baseline, probeNonce,
      priorShowIds = null) => {
      const aShow = await page.evaluate(`(async () => {
        const promise = window.__video.setFrame(2);
        const request = window.__b3Requests.at(-1) ?? null;
        await window.__b3Race(promise, 90_000,
          "A's first show's own shown reply did not settle within the correctness deadline");
        return { shownIndex: window.__video.shownIndex, request };
      })()`);
      assert.equal(aShow.shownIndex, 2, `A's first show settled on ${JSON.stringify(aShow)}`);
      assert.ok(aShow.request !== null && aShow.request.type === "show",
        `A's show request was not observed: ${JSON.stringify(aShow.request)}`);
      assert.equal(aShow.request.index, 2, `A's show request index: ${JSON.stringify(aShow.request)}`);
      assert.equal(aShow.request.epoch, aEpoch,
        `A's show was not issued under A's own accepted epoch: ${JSON.stringify({ request: aShow.request, aEpoch })}`);
      const requests = await page.evaluate(`(() => window.__b3Requests.slice())()`);
      assert.deepEqual(requests.filter((request) => request.type === "show").map((request) => request.id),
        [...(priorShowIds ?? [seedShowId]), aShow.request.id],
        `the posted show requests: ${JSON.stringify(requests)}`);
      const afterShow = await b1Counts();
      const showCalls = (await b3Counts()).showCalls;
      assert.equal(showCalls, baseline.showCalls + 1,
        `the delegated native video_show calls: baseline ${baseline.showCalls} now ${showCalls}`);
      assert.ok(afterShow.decodes >= baseline.decodes + 1,
        `no actual decode submission for A's own frame: baseline ${baseline.decodes} now ${afterShow.decodes}`);
      assert.equal(afterShow.shownLog.length, baseline.shownLog.length + 1,
        `the shown reply history after A's show: ${JSON.stringify(afterShow.shownLog)}`);
      const aShown = afterShow.shownLog[afterShow.shownLog.length - 1];
      assert.equal(aShown.ok, true, `A's shown reply: ${JSON.stringify(aShown)}`);
      assert.equal(aShown.id, aShow.request.id,
        `A's shown reply is not its own posted show: ${JSON.stringify({ shown: aShown, request: aShow.request })}`);
      assert.equal(aShown.index, 2, `A's shown reply index: ${JSON.stringify(aShown)}`);
      assert.ok(aShown.events !== null && aShown.events > 0,
        `A's shown reply carried no drained ring facts: ${JSON.stringify(aShown)}`);
      assert.deepEqual(await page.evaluate(`(() => window.__b3Events.slice())()`), [3, 2],
        `the frame history after A's show: ${JSON.stringify(await page.evaluate(`(() => window.__b3Events.slice())()`))}`);
      const aWitness = await waveWitness(canvasId, 2, null);
      assert.equal(aWitness.snapshot.width, GOLD.pattern.size,
        `A's publication's worker extent width: ${JSON.stringify(aWitness.snapshot)}`);
      assert.equal(aWitness.snapshot.height, GOLD.pattern.size,
        `A's publication's worker extent height: ${JSON.stringify(aWitness.snapshot)}`);
      await assertChromaClass(canvasId, aWitness, true);
      const probe = await b1SelectionProbe(probeNonce);
      assert.equal(probe.parse, "ok", `A's probe parse: ${JSON.stringify(probe)}`);
      assert.equal(probe.selection, 2, `the same-module selection after A's show: ${JSON.stringify(probe)}`);
      assert.equal(probe.numSlices, 4, `the same-module numSlices under A: ${JSON.stringify(probe)}`);
      assert.equal(probe.initializerCalls, 1, `the initializer invocation count: ${JSON.stringify(probe)}`);
    };

    /**
     * The B3b physical bitmap witness, without a producer-index assertion:
     * one worker snapshot through the row-owned wait factory registered
     * before its ask, then the DOM bitmap's own extent, hash and truthful
     * alpha counts at the actual device extent, whatever square or
     * nonsquare geometry the canvas currently carries. The counts are the
     * fully opaque alpha255 pixels, the fully transparent alpha0 pixels
     * and the nonzero-alpha pixels covering every alpha1..254 value, so a
     * blank assertion can require every pixel transparent and a
     * full-opacity assertion every pixel opaque. No scaled marker reader
     * and no producer or native association across an installation is
     * claimed here; the snapshot's revision and presented-index fields are
     * the wrapper's own last-carrier facts and every row asserts them only
     * where the grant names them.
     */
    const b3BitmapWitness = (canvasId) => page.evaluate(`(async () => {
      const worker = window.__videoWorker;
      // The wait registers before the ask, the ask posts before the await.
      const snapshotWait = window.__b3Wait(worker,
        "the bitmap snapshot ask timed out", 60_000,
        (data) => data?.op === "d2snapshot");
      worker.postMessage({ type: "d2snapshot" });
      const snapshot = await snapshotWait;
      // The DOM placeholder's own extent and content can lag the worker's
      // canvas by a frame, so the read retries within the accepted bounded
      // animation-frame loop until the two bitmaps agree, and the row's
      // own assertions fail on a never-agreeing pair.
      let dom = null;
      for (let attempt = 0; attempt < 30; attempt += 1) {
        const canvas = document.getElementById(${JSON.stringify(canvasId)});
        const reader = document.createElement("canvas");
        reader.width = canvas.width;
        reader.height = canvas.height;
        const context = reader.getContext("2d", { willReadFrequently: true });
        context.drawImage(canvas, 0, 0);
        const rgba = context.getImageData(0, 0, reader.width, reader.height).data;
        const digest = await crypto.subtle.digest("SHA-256", rgba);
        const hash = Array.from(new Uint8Array(digest), (n) => n.toString(16).padStart(2, "0")).join("");
        let opaque = 0;
        let nonzeroAlpha = 0;
        const total = reader.width * reader.height;
        for (let pixel = 3; pixel < rgba.length; pixel += 4) {
          if (rgba[pixel] === 255) opaque += 1;
          if (rgba[pixel] !== 0) nonzeroAlpha += 1;
        }
        dom = { width: reader.width, height: reader.height, hash, opaque,
          zeroAlpha: total - nonzeroAlpha, nonzeroAlpha, total };
        if (dom.width === snapshot.width && dom.height === snapshot.height
          && dom.hash === snapshot.hash) {
          break;
        }
        await new Promise((resolve) => requestAnimationFrame(resolve));
      }
      return { snapshot: { width: snapshot.width, height: snapshot.height,
          hash: snapshot.hash, canvasRevision: snapshot.canvasRevision,
          presentedIndex: snapshot.presentedIndex },
        dom };
    })()`);

    /**
     * The B3a rows' own cleanup, on every path: the pending row waits, the
     * row-owned correctness deadlines and the case 3 page listeners are
     * disposed first, then this row's source is closed and the supplied
     * worker terminated from the row's captured resources. A disposal or
     * cleanup failure is returned so an otherwise passing row fails on it,
     * and a failing row's primary error is never replaced.
     */
    const b3RowCleanup = async () => {
      let cleanupProblem = null;
      let disposed = null;
      try {
        disposed = await page.evaluate(`(() => {
          const pending = window.__b3Pending ?? [];
          window.__b3Pending = [];
          let ran = 0;
          const failures = [];
          for (const dispose of pending.splice(0)) {
            try { dispose(); ran += 1; } catch (error) { failures.push(String(error?.message ?? error)); }
          }
          const deadlines = window.__b3Deadlines ?? [];
          window.__b3Deadlines = [];
          let cancelled = 0;
          const deadlineFailures = [];
          for (const cancel of deadlines.splice(0)) {
            try { cancel(); cancelled += 1; } catch (error) { deadlineFailures.push(String(error?.message ?? error)); }
          }
          let listenerDisposeProblem = null;
          try {
            if (typeof window.__b3ListenerDispose === "function") {
              window.__b3ListenerDispose();
              window.__b3ListenerDispose = null;
            }
          } catch (error) { listenerDisposeProblem = String(error?.message ?? error); }
          return { ran, failures, cancelled, deadlineFailures, listenerDisposeProblem };
        })()`);
      } catch (disposalError) {
        if (cleanupProblem === null) {
          cleanupProblem = `the pending-wait disposal ask failed: ${disposalError instanceof Error ? disposalError.message : String(disposalError)}`;
        }
        console.log(`f241-b3a disposal ask failed: ${disposalError instanceof Error ? disposalError.message : String(disposalError)}`);
      }
      if (disposed !== null && (disposed.failures.length > 0 || disposed.deadlineFailures.length > 0
          || disposed.listenerDisposeProblem !== null) && cleanupProblem === null) {
        cleanupProblem = `the row's wait, deadline or listener disposal threw: ${JSON.stringify(disposed)}`;
      }
      let cleanup = null;
      try {
        cleanup = await page.evaluate(`(() => {
          const row = window.__b3Row;
          window.__b3Row = null;
          if (row === null || row === undefined) {
            return { hadSource: false, hadWorker: false, closeError: null, terminateError: null };
          }
          let closeError = null;
          if (row.source !== null && row.source !== undefined) {
            try { row.source.close(); } catch (error) { closeError = String(error?.message ?? error); }
          }
          let terminateError = null;
          if (row.worker !== null && row.worker !== undefined) {
            try { row.worker.terminate(); } catch (error) { terminateError = String(error?.message ?? error); }
          }
          return { hadSource: row.source !== null && row.source !== undefined,
            hadWorker: row.worker !== null && row.worker !== undefined, closeError, terminateError };
        })()`);
      } catch (cleanupError) {
        if (cleanupProblem === null) {
          cleanupProblem = `the cleanup ask failed: ${cleanupError instanceof Error ? cleanupError.message : String(cleanupError)}`;
        }
        console.log(`f241-b3a cleanup ask failed: ${cleanupError instanceof Error ? cleanupError.message : String(cleanupError)}`);
      }
      if (cleanup !== null) {
        if (cleanup.closeError !== null || cleanup.terminateError !== null) {
          if (cleanupProblem === null) {
            cleanupProblem = `close error ${JSON.stringify(cleanup.closeError)}, terminate error ${JSON.stringify(cleanup.terminateError)}`;
          }
        }
        console.log(`f241-b3a row cleanup: ${JSON.stringify({ ...cleanup, disposed })}`);
      }
      return cleanupProblem;
    };

    await check("waveB3a 1 an actually accepted crop4 A has its real opened reply held after native acceptance, a newer shape-valid invalid raw B refuses its own native NotVideo, and A's same released opened reply settles success once, adopts A's epoch and count4 visible56 metadata with the shown claim reset, and A's first show2 has exactly one posted show, one delegated native video_show call and nonzero decode submissions", async () => {
      const canvasId = "b3acanvas1";
      let primaryError = null;
      let cleanupProblem = null;
      try {
        await b3SeedSource(canvasId, "/b3h.mjs");
        await b3InstallObservers();
        const seed = await b3SeedFacts(canvasId);
        // B's invalid raw payload is preconstructed before any candidate
        // work: a recognised nonvideo UID over the identity bytes, a valid
        // byte shape whose refusal is the native NotVideo one.
        await b3PrefetchB();
        // Arm the opened-reply hold, then issue A crop4 through the
        // production open. The held notice exists only after the native
        // acceptance and the production reply construction, and both waits
        // are registered before the stimulus.
        const armed = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const heldNotice = window.__b3Wait(worker, "the held opened-reply notice never arrived", 60_000,
            (data) => data?.op === "b3held");
          const armedAck = window.__b3Wait(worker, "the b3armed acknowledgement timed out", 30_000,
            (data) => data?.op === "b3armed");
          worker.postMessage({ op: "b3arm" });
          await armedAck;
          const input = ${B2_OPEN_CROP};
          const promise = window.__video.open(input);
          const request = window.__b3Requests.at(-1) ?? null;
          window.__b3aCount = 0;
          window.__b3aSettled = promise.then(
            () => { window.__b3aCount += 1; return { ok: true }; },
            (error) => { window.__b3aCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
          );
          const notice = await heldNotice;
          return { notice, request, requests: window.__b3Requests.slice() };
        })()`);
        assert.ok(armed.request !== null && armed.request.type === "open",
          `A's open request was not observed: ${JSON.stringify(armed.requests)}`);
        assert.equal(armed.request.kind, 1, `A's posted stream kind: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.request.byteLength, CROP_INSTANCE.file.length, `A's posted byte length: ${JSON.stringify(armed.request)}`);
        const aId = armed.request.id;
        const aIntent = armed.request.intent;
        assert.equal(typeof aIntent, "number", `A's issued intent: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.notice.requestId, aId,
          `the held notice does not name A's own open request: ${JSON.stringify({ notice: armed.notice, request: armed.request })}`);
        assert.equal(armed.notice.intent, aIntent, `the held notice's intent: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.nonce, 1, `the hold's nonce: ${JSON.stringify(armed.notice)}`);
        const aEpoch = armed.notice.epoch;
        assert.equal(typeof aEpoch, "number", `A's actual opened epoch: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.samples, 4, `A's held reply's samples: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.visibleWidth, 56, `A's held reply's visible width: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.visibleHeight, 56, `A's held reply's visible height: ${JSON.stringify(armed.notice)}`);
        // While held: A pending, no adoption, no decode or video_show
        // activity, and the wrapper's own record of A's actual reply.
        assert.equal(await page.evaluate(`(() => window.__b3aCount)()`), 0, `A settled during the hold`);
        assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), 3, `the held open moved the shown claim`);
        const heldCounts = await b1Counts();
        assert.equal(heldCounts.openedLog.length, 2, `opened log during the hold: ${JSON.stringify(heldCounts.openedLog)}`);
        assert.deepEqual(heldCounts.openedLog[1],
          { id: aId, ok: true, epoch: aEpoch, code: null, intent: aIntent },
          `A's own recorded opened reply: ${JSON.stringify(heldCounts.openedLog)}`);
        assert.equal(heldCounts.decodes, seed.seedDecodes,
          `a decode submission crossed the hold: seed ${seed.seedDecodes} now ${heldCounts.decodes}`);
        assert.equal((await b3Counts()).showCalls, seed.seedShowCalls,
          `a native video_show call crossed the hold`);
        // The newer invalid raw B through the production open: shape-valid,
        // preconstructed, refusing its own native NotVideo.
        const bOpen = await page.evaluate(`(async () => {
          const input = { uid: ${JSON.stringify(B3_NONVIDEO_UID)}, bitsStored: 8, bytes: window.__b3bBytes };
          const promise = window.__video.open(input);
          const request = window.__b3Requests.at(-1) ?? null;
          window.__b3bCount = 0;
          window.__b3bSettled = promise.then(
            () => { window.__b3bCount += 1; return { ok: true }; },
            (error) => { window.__b3bCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
          );
          const settled = await window.__b3Race(window.__b3bSettled, 90_000,
            "B's own opened reply did not settle within the correctness deadline");
          return { settled, request, requests: window.__b3Requests.slice() };
        })()`);
        assert.ok(bOpen.request !== null && bOpen.request.type === "open",
          `B's open request was not observed: ${JSON.stringify(bOpen.requests)}`);
        assert.equal(bOpen.request.kind, B1C_INVALID_RAW_REQUEST.kind, `B's posted kind: ${JSON.stringify(bOpen.request)}`);
        assert.equal(bOpen.request.byteLength, B1C_INVALID_RAW_REQUEST.byteLength, `B's posted byte length: ${JSON.stringify(bOpen.request)}`);
        assert.equal(bOpen.request.uid, B1C_INVALID_RAW_REQUEST.uid, `B's posted uid: ${JSON.stringify(bOpen.request)}`);
        assert.equal(bOpen.request.bitsStored, B1C_INVALID_RAW_REQUEST.bitsStored, `B's posted bitsStored: ${JSON.stringify(bOpen.request)}`);
        assert.equal(bOpen.settled.ok, false, `B resolved: ${JSON.stringify(bOpen.settled)}`);
        assert.equal(bOpen.settled.code, B1C_INVALID_RAW_REQUEST.code, `B's own refusal code: ${JSON.stringify(bOpen.settled)}`);
        const afterB = await b1Counts();
        assert.equal(afterB.openedLog.length, 3, `opened log after B: ${JSON.stringify(afterB.openedLog)}`);
        assert.deepEqual(afterB.openedLog[2],
          { id: bOpen.request.id, ok: false, epoch: null, code: B1C_INVALID_RAW_REQUEST.code, intent: bOpen.request.intent },
          `B's own recorded refusal reply: ${JSON.stringify(afterB.openedLog)}`);
        assert.equal(afterB.supportCalls, 2,
          `the refusal reached the decoder's support query: ${JSON.stringify(afterB)}`);
        assert.equal(afterB.decodes, seed.seedDecodes,
          `a decode submission crossed B's refusal: seed ${seed.seedDecodes} now ${afterB.decodes}`);
        // Release A's SAME real opened reply unchanged, once.
        const released = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const ack = window.__b3Wait(worker, "the b3released acknowledgement timed out", 30_000,
            (data) => data?.op === "b3released");
          worker.postMessage({ op: "b3release" });
          return await ack;
        })()`);
        assert.equal(released.hadHold, true, `the release found no held reply: ${JSON.stringify(released)}`);
        assert.equal(released.nonce, 1, `the release nonce: ${JSON.stringify(released)}`);
        const aOutcome = await page.evaluate(`(async () => {
          const settled = await window.__b3Race(window.__b3aSettled, 90_000,
            "A's held opened reply did not settle within the correctness deadline");
          return { settled, count: window.__b3aCount };
        })()`);
        assert.equal(aOutcome.settled.ok, true, `A's released opened reply did not settle success: ${JSON.stringify(aOutcome.settled)}`);
        assert.equal(aOutcome.count, 1, `A settled more than once: ${aOutcome.count}`);
        // B stays refused, exactly once, with its own recorded reply.
        assert.equal(await page.evaluate(`(() => window.__b3bCount)()`), 1, `B settled more than once`);
        const afterRelease = await b1Counts();
        assert.equal(afterRelease.openedLog.length, 3, `opened log moved after the release: ${JSON.stringify(afterRelease.openedLog)}`);
        assert.deepEqual(afterRelease.openedLog[2],
          { id: bOpen.request.id, ok: false, epoch: null, code: B1C_INVALID_RAW_REQUEST.code, intent: bOpen.request.intent },
          `B's own refusal moved after the release: ${JSON.stringify(afterRelease.openedLog)}`);
        // The shell adopts A's own outcome despite B's newer issued intent:
        // count4, visible56 metadata, the shown claim reset to null, no new
        // callback, and no decode or video_show activity from the adoption.
        const adopted = await page.evaluate(`(() => ({
          samples: window.__video.samples,
          visibleWidth: window.__video.metadata?.visibleWidth,
          visibleHeight: window.__video.metadata?.visibleHeight,
          shownIndex: window.__video.shownIndex,
          events: window.__b3Events.slice() }))()`);
        assert.equal(adopted.samples, 4, `the shell did not adopt A's sample count: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.visibleWidth, 56, `the adopted visible width: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.visibleHeight, 56, `the adopted visible height: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.shownIndex, null, `the adoption kept a shown claim: ${JSON.stringify(adopted)}`);
        assert.deepEqual(adopted.events, [3], `a frame callback fired from the adoption: ${JSON.stringify(adopted.events)}`);
        assert.deepEqual(await page.evaluate(`(() => window.__b3Ring.slice())()`), seed.seedRing,
          `the named ring history moved on the adoption`);
        const adoptedCounts = await b1Counts();
        assert.equal(adoptedCounts.decodes, seed.seedDecodes,
          `a decode submission crossed the adoption: seed ${seed.seedDecodes} now ${adoptedCounts.decodes}`);
        assert.equal((await b3Counts()).showCalls, seed.seedShowCalls,
          `a native video_show call crossed the adoption`);
        // A's first public show2, qualified.
        await b3QualifyFirstShow(canvasId, aEpoch, seed.seedShowId,
          { decodes: seed.seedDecodes, showCalls: seed.seedShowCalls, shownLog: seed.seedShownLog }, 2);
      } catch (error) {
        primaryError = error;
      } finally {
        cleanupProblem = await b3RowCleanup();
      }
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-b3a cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    });

    await check("waveB3a 2 an accepted crop4 A is held while a newer raw identity60 B actually accepts and wins permanently: B's post-adoption range 48..59, show50, opaque worker-DOM pixels and full histories are saved, A's released original success settles its own success exactly once with no retrospective adoption, B's metadata epoch selection range shown pixels and histories stay unchanged, and a later distinct B show51 proves continued operation under B's own epoch", async () => {
      const canvasId = "b3acanvas2";
      let primaryError = null;
      let cleanupProblem = null;
      try {
        await b3SeedSource(canvasId, "/b3h.mjs");
        await b3InstallObservers();
        const seed = await b3SeedFacts(canvasId);
        // A crop4 installs through the production open and its original
        // successful opened reply is held after it exists.
        const armed = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const heldNotice = window.__b3Wait(worker, "the held opened-reply notice never arrived", 60_000,
            (data) => data?.op === "b3held");
          const armedAck = window.__b3Wait(worker, "the b3armed acknowledgement timed out", 30_000,
            (data) => data?.op === "b3armed");
          worker.postMessage({ op: "b3arm" });
          await armedAck;
          const input = ${B2_OPEN_CROP};
          const promise = window.__video.open(input);
          const request = window.__b3Requests.at(-1) ?? null;
          window.__b3aCount = 0;
          window.__b3aSettled = promise.then(
            () => { window.__b3aCount += 1; return { ok: true }; },
            (error) => { window.__b3aCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
          );
          const notice = await heldNotice;
          return { notice, request, requests: window.__b3Requests.slice() };
        })()`);
        assert.ok(armed.request !== null && armed.request.type === "open",
          `A's open request was not observed: ${JSON.stringify(armed.requests)}`);
        assert.equal(armed.request.kind, 1, `A's posted stream kind: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.request.byteLength, CROP_INSTANCE.file.length, `A's posted byte length: ${JSON.stringify(armed.request)}`);
        const aId = armed.request.id;
        const aIntent = armed.request.intent;
        assert.equal(armed.notice.requestId, aId,
          `the held notice does not name A's own open request: ${JSON.stringify({ notice: armed.notice, request: armed.request })}`);
        assert.equal(armed.notice.intent, aIntent, `the held notice's intent: ${JSON.stringify(armed.notice)}`);
        const aEpoch = armed.notice.epoch;
        assert.equal(typeof aEpoch, "number", `A's actual opened epoch: ${JSON.stringify(armed.notice)}`);
        assert.equal(await page.evaluate(`(() => window.__b3aCount)()`), 0, `A settled during the hold`);
        const heldCounts = await b1Counts();
        assert.equal(heldCounts.openedLog.length, 2, `opened log during the hold: ${JSON.stringify(heldCounts.openedLog)}`);
        assert.deepEqual(heldCounts.openedLog[1],
          { id: aId, ok: true, epoch: aEpoch, code: null, intent: aIntent },
          `A's own recorded opened reply: ${JSON.stringify(heldCounts.openedLog)}`);
        // B raw identity60 actually accepts through its own production open
        // and own reply, and the shell adopts it.
        const bOpen = await page.evaluate(`(async () => {
          const input = { uid: "${STREAM_UID}", bitsStored: 8, bytes: new Uint8Array(await (await fetch("/clip")).arrayBuffer()) };
          const promise = window.__video.open(input);
          const request = window.__b3Requests.at(-1) ?? null;
          window.__b3bCount = 0;
          window.__b3bSettled = promise.then(
            () => { window.__b3bCount += 1; return { ok: true }; },
            (error) => { window.__b3bCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
          );
          await window.__b3Race(window.__b3bSettled, 90_000,
            "B's own opened reply did not settle within the correctness deadline");
          return { request, samples: window.__video.samples,
            visibleWidth: window.__video.metadata?.visibleWidth,
            visibleHeight: window.__video.metadata?.visibleHeight,
            shownIndex: window.__video.shownIndex };
        })()`);
        assert.ok(bOpen.request !== null && bOpen.request.type === "open",
          `B's open request was not observed: ${JSON.stringify(bOpen.request)}`);
        assert.equal(bOpen.request.kind, 0, `B's posted stream kind: ${JSON.stringify(bOpen.request)}`);
        assert.equal(bOpen.request.byteLength, B1C_INVALID_RAW_REQUEST.byteLength, `B's posted byte length: ${JSON.stringify(bOpen.request)}`);
        assert.equal(bOpen.request.uid, STREAM_UID, `B's posted uid: ${JSON.stringify(bOpen.request)}`);
        assert.equal(bOpen.samples, FRAMES, `B's adopted samples: ${JSON.stringify(bOpen)}`);
        assert.equal(bOpen.visibleWidth, 64, `B's adopted visible width: ${JSON.stringify(bOpen)}`);
        assert.equal(bOpen.visibleHeight, 64, `B's adopted visible height: ${JSON.stringify(bOpen)}`);
        assert.equal(bOpen.shownIndex, null, `B's adoption kept a shown claim: ${JSON.stringify(bOpen)}`);
        const afterB = await b1Counts();
        assert.equal(afterB.openedLog.length, 3, `opened log after B: ${JSON.stringify(afterB.openedLog)}`);
        const bEpoch = afterB.openedLog[2].epoch;
        assert.equal(afterB.openedLog[2].ok, true, `B's opened reply: ${JSON.stringify(afterB.openedLog)}`);
        assert.deepEqual(afterB.openedLog[2],
          { id: bOpen.request.id, ok: true, epoch: bEpoch, code: null, intent: bOpen.request.intent },
          `B's own recorded opened reply: ${JSON.stringify(afterB.openedLog)}`);
        // Epochs are opaque equality identities: only equality is asserted.
        assert.ok(bEpoch !== aEpoch, `B's epoch is not its own against A's ${aEpoch}: ${JSON.stringify(afterB.openedLog)}`);
        assert.ok(bEpoch !== seed.seedEpoch, `B's epoch is not its own against the seed's ${seed.seedEpoch}: ${JSON.stringify(afterB.openedLog)}`);
        assert.equal(afterB.supportCalls, 3, `actual support queries, seed then A then B: ${JSON.stringify(afterB)}`);
        assert.equal(afterB.decodes, seed.seedDecodes,
          `a decode submission crossed the adoptions: seed ${seed.seedDecodes} now ${afterB.decodes}`);
        // B's range is set AFTER its adoption, then B's own show 50 is
        // qualified and every accepted fact is saved.
        await page.evaluate(`(() => window.__video.setFrameRange([48, 59]))()`);
        assert.deepEqual(await page.evaluate(`(() => window.__video.frameRange)()`), [48, 59],
          `the range getter did not return the set range`);
        const bShow = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(50);
          const request = window.__b3Requests.at(-1) ?? null;
          await window.__b3Race(promise, 90_000,
            "B's show50's own shown reply did not settle within the correctness deadline");
          return { shownIndex: window.__video.shownIndex, request, frameRange: window.__video.frameRange };
        })()`);
        assert.equal(bShow.shownIndex, 50, `B's show settled on ${JSON.stringify(bShow)}`);
        assert.ok(bShow.request !== null && bShow.request.type === "show",
          `B's show request was not observed: ${JSON.stringify(bShow.request)}`);
        assert.equal(bShow.request.index, 50, `B's show request index: ${JSON.stringify(bShow.request)}`);
        assert.equal(bShow.request.epoch, bEpoch,
          `B's show was not issued under B's own accepted epoch: ${JSON.stringify(bShow.request)}`);
        assert.deepEqual(bShow.frameRange, [48, 59], `the range moved across its own show`);
        const bWitness = await waveWitness(canvasId, 50, null);
        assert.equal(bWitness.snapshot.width, GOLD.pattern.size,
          `B's publication's worker extent width: ${JSON.stringify(bWitness.snapshot)}`);
        assert.equal(bWitness.snapshot.height, GOLD.pattern.size,
          `B's publication's worker extent height: ${JSON.stringify(bWitness.snapshot)}`);
        const bIdentity = await waitforCode(page, 50, 30, canvasId);
        assert.equal(bIdentity.ok, true, `B's frame 50 identity: ${JSON.stringify(bIdentity)}`);
        await assertChromaClass(canvasId, bWitness, false);
        const probeB = await b1SelectionProbe(2);
        assert.equal(probeB.parse, "ok", `B's probe parse: ${JSON.stringify(probeB)}`);
        assert.equal(probeB.selection, 50, `the Session selection under B: ${JSON.stringify(probeB)}`);
        assert.equal(probeB.numSlices, FRAMES, `the numSlices under B: ${JSON.stringify(probeB)}`);
        assert.equal(probeB.initializerCalls, 1, `the initializer invocation count: ${JSON.stringify(probeB)}`);
        const bCounts = await b1Counts();
        const bShownLog = bCounts.shownLog.slice();
        assert.equal(bShownLog.length, 2, `the shown reply history after B's show: ${JSON.stringify(bShownLog)}`);
        assert.equal(bShownLog[1].ok, true, `B's shown reply: ${JSON.stringify(bShownLog)}`);
        assert.equal(bShownLog[1].id, bShow.request.id,
          `B's shown reply is not its own posted show: ${JSON.stringify(bShownLog)}`);
        assert.equal(bShownLog[1].index, 50, `B's shown reply index: ${JSON.stringify(bShownLog)}`);
        const bMeta = await page.evaluate(`(() => window.__video.metadata)()`);
        const bEvents = await page.evaluate(`(() => window.__b3Events.slice())()`);
        assert.deepEqual(bEvents, [3, 50], `the frame history after B's show: ${JSON.stringify(bEvents)}`);
        const bRing = await page.evaluate(`(() => window.__b3Ring.slice())()`);
        assert.ok(bRing.length >= 1, `no named ring record after B's publication: ${JSON.stringify(bRing)}`);
        const bDecodes = bCounts.decodes;
        const bShowCalls = (await b3Counts()).showCalls;
        const requestsAfterB = await page.evaluate(`(() => window.__b3Requests.slice())()`);
        assert.deepEqual(requestsAfterB.filter((request) => request.type === "show").map((request) => request.id),
          [seed.seedShowId, bShow.request.id], `the posted show requests after B's show: ${JSON.stringify(requestsAfterB)}`);
        // Release A's original success once. A settles its OWN success
        // exactly once, and nothing else moves.
        const released = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const ack = window.__b3Wait(worker, "the b3released acknowledgement timed out", 30_000,
            (data) => data?.op === "b3released");
          worker.postMessage({ op: "b3release" });
          return await ack;
        })()`);
        assert.equal(released.hadHold, true, `the release found no held reply: ${JSON.stringify(released)}`);
        assert.equal(released.nonce, 1, `the release nonce: ${JSON.stringify(released)}`);
        const aOutcome = await page.evaluate(`(async () => {
          const settled = await window.__b3Race(window.__b3aSettled, 90_000,
            "A's held opened reply did not settle within the correctness deadline");
          return { settled, count: window.__b3aCount };
        })()`);
        assert.equal(aOutcome.settled.ok, true, `A's released original success did not settle success: ${JSON.stringify(aOutcome.settled)}`);
        assert.equal(aOutcome.count, 1, `A settled more than once: ${aOutcome.count}`);
        // Preservation BEFORE any recovery show: B wins permanently. A's
        // success is not retrospectively adopted, so B's metadata, epoch
        // binding, selection, range, shown claim, pixels and histories all
        // stay exactly as saved, and the opened log records no new entry.
        const preserved = await page.evaluate(`(() => ({
          samples: window.__video.samples,
          metadata: window.__video.metadata,
          shownIndex: window.__video.shownIndex,
          frameRange: window.__video.frameRange,
          events: window.__b3Events.slice() }))()`);
        assert.equal(preserved.samples, FRAMES, `B's sample count was replaced: ${JSON.stringify(preserved.samples)}`);
        assert.deepEqual(preserved.metadata, bMeta, `B's full metadata moved after A's release`);
        assert.equal(preserved.shownIndex, 50, `B's shown claim moved after A's release: ${JSON.stringify(preserved.shownIndex)}`);
        assert.deepEqual(preserved.frameRange, [48, 59], `B's range was reset by a second adoption: ${JSON.stringify(preserved.frameRange)}`);
        assert.deepEqual(preserved.events, [3, 50], `B's frame history moved after A's release: ${JSON.stringify(preserved.events)}`);
        const probeAfter = await b1SelectionProbe(3);
        assert.equal(probeAfter.parse, "ok", `the post-release probe's parse: ${JSON.stringify(probeAfter)}`);
        assert.equal(probeAfter.selection, 50, `the Session selection moved after A's release: ${JSON.stringify(probeAfter)}`);
        assert.equal(probeAfter.numSlices, FRAMES, `the numSlices moved after A's release: ${JSON.stringify(probeAfter)}`);
        assert.equal(probeAfter.initializerCalls, 1, `the initializer was re-invoked: ${JSON.stringify(probeAfter)}`);
        const afterRelease = await b1Counts();
        assert.equal(afterRelease.openedLog.length, 3, `opened log moved after the release: ${JSON.stringify(afterRelease.openedLog)}`);
        assert.deepEqual(afterRelease.openedLog[1],
          { id: aId, ok: true, epoch: aEpoch, code: null, intent: aIntent },
          `A's own recorded opened reply moved after the release: ${JSON.stringify(afterRelease.openedLog)}`);
        assert.deepEqual(afterRelease.openedLog[2],
          { id: bOpen.request.id, ok: true, epoch: bEpoch, code: null, intent: bOpen.request.intent },
          `B's own recorded opened reply moved after the release: ${JSON.stringify(afterRelease.openedLog)}`);
        assert.deepEqual(afterRelease.shownLog, bShownLog,
          `the shown reply history moved after A's release: ${JSON.stringify(afterRelease.shownLog)}`);
        assert.equal(afterRelease.decodes, bDecodes,
          `a decode submission crossed A's release: baseline ${bDecodes} now ${afterRelease.decodes}`);
        assert.equal((await b3Counts()).showCalls, bShowCalls,
          `a native video_show call crossed A's release`);
        assert.deepEqual((await page.evaluate(`(() => window.__b3Requests.slice())()`))
          .filter((request) => request.type === "show").map((request) => request.id),
          [seed.seedShowId, bShow.request.id], `a show crossed A's release`);
        assert.deepEqual(await page.evaluate(`(() => window.__b3Ring.slice())()`), bRing,
          `the named ring history moved after A's release`);
        const heldWitness = await waveWitness(canvasId, 50, null);
        assert.equal(heldWitness.snapshot.presentedIndex, bWitness.snapshot.presentedIndex,
          `the publication's presented index moved: ${JSON.stringify(heldWitness.snapshot)}`);
        assert.equal(heldWitness.snapshot.canvasRevision, bWitness.snapshot.canvasRevision,
          `the publication's revision moved: ${JSON.stringify({ held: heldWitness.snapshot, before: bWitness.snapshot })}`);
        assert.equal(heldWitness.snapshot.hash, bWitness.snapshot.hash,
          `the worker's bitmap changed: ${JSON.stringify(heldWitness.snapshot)}`);
        assert.equal(heldWitness.dom.hash, bWitness.dom.hash, `the DOM bitmap changed`);
        // The saved B extent itself: the hashes above omit dimensions, so
        // the saved publication's width and height are asserted unchanged
        // against the witness saved before A's release, before any
        // recovery show.
        assert.equal(heldWitness.snapshot.width, bWitness.snapshot.width,
          `the saved B extent's width moved: ${JSON.stringify({ held: heldWitness.snapshot, before: bWitness.snapshot })}`);
        assert.equal(heldWitness.snapshot.height, bWitness.snapshot.height,
          `the saved B extent's height moved: ${JSON.stringify({ held: heldWitness.snapshot, before: bWitness.snapshot })}`);
        await assertChromaClass(canvasId, heldWitness, false);
        // Only now a later valid distinct B show proves continued
        // operation, issued under B's own epoch.
        const bShow2 = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(51);
          const request = window.__b3Requests.at(-1) ?? null;
          await window.__b3Race(promise, 90_000,
            "the recovery show's own shown reply did not settle within the correctness deadline");
          return { shownIndex: window.__video.shownIndex, request, frameRange: window.__video.frameRange };
        })()`);
        assert.equal(bShow2.shownIndex, 51, `the recovery show settled on ${JSON.stringify(bShow2)}`);
        assert.ok(bShow2.request !== null && bShow2.request.type === "show",
          `the recovery show's request was not observed: ${JSON.stringify(bShow2.request)}`);
        assert.equal(bShow2.request.index, 51, `the recovery show's index: ${JSON.stringify(bShow2.request)}`);
        assert.equal(bShow2.request.epoch, bEpoch,
          `the recovery show was not issued under B's own accepted epoch: ${JSON.stringify(bShow2.request)}`);
        assert.deepEqual(bShow2.frameRange, [48, 59], `the range moved across the recovery show`);
        await waveWitness(canvasId, 51, null);
        const identity51 = await waitforCode(page, 51, 30, canvasId);
        assert.equal(identity51.ok, true, `the recovery show's frame 51 identity: ${JSON.stringify(identity51)}`);
        await assertChromaClass(canvasId, await waveWitness(canvasId, 51, null), false);
        assert.deepEqual(await page.evaluate(`(() => window.__b3Events.slice())()`), [3, 50, 51],
          `the frame history after the recovery show: ${JSON.stringify(await page.evaluate(`(() => window.__b3Events.slice())()`))}`);
        const finalCounts = await b1Counts();
        assert.equal(finalCounts.shownLog.length, 3, `the shown reply history after the recovery show: ${JSON.stringify(finalCounts.shownLog)}`);
        assert.equal(finalCounts.shownLog[2].ok, true, `the recovery show's shown reply: ${JSON.stringify(finalCounts.shownLog)}`);
        assert.equal(finalCounts.shownLog[2].index, 51, `the recovery show's shown index: ${JSON.stringify(finalCounts.shownLog)}`);
      } catch (error) {
        primaryError = error;
      } finally {
        cleanupProblem = await b3RowCleanup();
      }
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-b3a cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    });

    await check("waveB3a 3 the FIFO-preserving notice: the wrapper posts a narrow actual-acceptance notice immediately before forwarding A's original successful opened in the same synchronous call, the page notice listener issues the preconstructed invalid raw B synchronously before returning, the page order is notice then B issued then A's opened delivered, B refuses its own native NotVideo afterward, and A adopts its own metadata and epoch and qualifies its first show2 once", async () => {
      const canvasId = "b3acanvas3";
      let primaryError = null;
      let cleanupProblem = null;
      try {
        await b3SeedSource(canvasId, "/b3n.mjs");
        await b3InstallObservers();
        const seed = await b3SeedFacts(canvasId);
        // B's invalid raw bytes are prefetched and the input constructed
        // BEFORE A is triggered, so the notice listener can issue B
        // synchronously with no await, no fetch and no promise gap.
        await b3PrefetchB();
        // The page notice and opened listeners are registered before any
        // stimulus. The notice listener records the notice, then issues B
        // and attaches B's settlement recorder inside the same synchronous
        // body, so the recorded bIssued marker proves the no-gap order.
        await page.evaluate(`(() => {
          window.__b3Order = [];
          window.__b3bRequest = null;
          window.__b3bCount = 0;
          window.__b3NoticeListener = (event) => {
            if (event.data?.op !== "b3accept") return;
            window.__b3Order.push({ stage: "notice",
              requestId: typeof event.data.requestId === "number" ? event.data.requestId : null,
              intent: typeof event.data.intent === "number" ? event.data.intent : null,
              epoch: typeof event.data.epoch === "number" ? event.data.epoch : null,
              samples: typeof event.data.samples === "number" ? event.data.samples : null,
              visibleWidth: typeof event.data.visibleWidth === "number" ? event.data.visibleWidth : null,
              visibleHeight: typeof event.data.visibleHeight === "number" ? event.data.visibleHeight : null });
            const before = window.__b3Requests.length;
            const promise = window.__video.open({ uid: ${JSON.stringify(B3_NONVIDEO_UID)}, bitsStored: 8, bytes: window.__b3bBytes });
            window.__b3bRequest = window.__b3Requests.length > before ? window.__b3Requests.at(-1) : null;
            window.__b3Order.push({ stage: "bIssued",
              id: window.__b3bRequest === null ? null : window.__b3bRequest.id });
            window.__b3bCount = 0;
            window.__b3bSettled = promise.then(
              () => { window.__b3bCount += 1; return { ok: true }; },
              (error) => { window.__b3bCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
            );
          };
          window.__b3OpenedListener = (event) => {
            if (event.data?.type === "opened") {
              window.__b3Order.push({ stage: "opened",
                id: typeof event.data.id === "number" ? event.data.id : null,
                ok: event.data.ok === true });
            }
          };
          window.__videoWorker.addEventListener("message", window.__b3NoticeListener);
          window.__videoWorker.addEventListener("message", window.__b3OpenedListener);
          window.__b3ListenerDispose = () => {
            window.__videoWorker.removeEventListener("message", window.__b3NoticeListener);
            window.__videoWorker.removeEventListener("message", window.__b3OpenedListener);
          };
          return true;
        })()`);
        // Arm the notice tap and issue A. The original opened reply is
        // never held: the notice precedes it in the same synchronous
        // wrapper call and Browser Worker messages remain FIFO.
        const armed = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const armedAck = window.__b3Wait(worker, "the b3armed acknowledgement timed out", 30_000,
            (data) => data?.op === "b3armed");
          worker.postMessage({ op: "b3arm" });
          await armedAck;
          const input = ${B2_OPEN_CROP};
          const promise = window.__video.open(input);
          const request = window.__b3Requests.at(-1) ?? null;
          window.__b3aCount = 0;
          window.__b3aSettled = promise.then(
            () => { window.__b3aCount += 1; return { ok: true }; },
            (error) => { window.__b3aCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
          );
          return { request, requests: window.__b3Requests.slice() };
        })()`);
        assert.ok(armed.request !== null && armed.request.type === "open",
          `A's open request was not observed: ${JSON.stringify(armed.requests)}`);
        assert.equal(armed.request.kind, 1, `A's posted stream kind: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.request.byteLength, CROP_INSTANCE.file.length, `A's posted byte length: ${JSON.stringify(armed.request)}`);
        const aId = armed.request.id;
        const aIntent = armed.request.intent;
        assert.equal(typeof aIntent, "number", `A's issued intent: ${JSON.stringify(armed.request)}`);
        // A's settlement proves the notice was delivered and B was issued
        // synchronously inside it, but it does not prove A's own message
        // dispatch has completed: the production onmessage resolves A
        // before the additive opened observer runs, so an A continuation
        // may observe only the notice and the issued B. B's own refusal is
        // an actual later Worker message after A's original opened under
        // the unchanged FIFO route, so awaiting B's actual settlement in a
        // SEPARATE statement crosses A's complete dispatch. The returned
        // object is built only after both awaits: an object literal
        // evaluates its properties left to right, so an await inside one
        // property cannot refresh the order, counts or requests already
        // copied by the earlier properties. This is the causal boundary,
        // not a sleep or a relaxed assertion.
        const outcome = await page.evaluate(`(async () => {
          const settled = await window.__b3Race(window.__b3aSettled, 90_000,
            "A's opened reply did not settle within the correctness deadline");
          const bSettled = window.__b3bSettled === undefined ? null
            : await window.__b3Race(window.__b3bSettled, 90_000,
              "B's own refusal did not settle within the correctness deadline");
          return { settled, count: window.__b3aCount, order: window.__b3Order.slice(),
            bRequest: window.__b3bRequest, bCount: window.__b3bCount ?? 0,
            bSettled, requests: window.__b3Requests.slice() };
        })()`);
        assert.equal(outcome.settled.ok, true, `A's opened reply did not settle success: ${JSON.stringify(outcome.settled)}`);
        assert.equal(outcome.count, 1, `A settled more than once: ${outcome.count}`);
        // The actual PAGE order: notice received, then B issued, then A's
        // original opened delivered. The bIssued marker is recorded inside
        // the notice listener before it returns, so an await or fetch gap
        // would place it after the opened delivery and fail here.
        const order = outcome.order;
        assert.ok(order.length >= 3, `the page order record is incomplete: ${JSON.stringify(order)}`);
        assert.equal(order[0].stage, "notice", `the page order's first entry: ${JSON.stringify(order)}`);
        assert.equal(order[0].requestId, aId, `the notice does not name A's own request: ${JSON.stringify(order)}`);
        assert.equal(order[0].intent, aIntent, `the notice's intent: ${JSON.stringify(order)}`);
        const aEpoch = order[0].epoch;
        assert.equal(typeof aEpoch, "number", `the notice's epoch: ${JSON.stringify(order)}`);
        assert.equal(order[0].samples, 4, `the notice's samples: ${JSON.stringify(order)}`);
        assert.equal(order[0].visibleWidth, 56, `the notice's visible width: ${JSON.stringify(order)}`);
        assert.equal(order[0].visibleHeight, 56, `the notice's visible height: ${JSON.stringify(order)}`);
        assert.equal(order[1].stage, "bIssued", `the page order's second entry: ${JSON.stringify(order)}`);
        assert.ok(outcome.bRequest !== null && outcome.bRequest.type === "open",
          `B's open request was not observed: ${JSON.stringify(outcome.requests)}`);
        assert.equal(order[1].id, outcome.bRequest.id, `the bIssued marker is not B's own request: ${JSON.stringify(order)}`);
        assert.equal(order[2].stage, "opened", `the page order's third entry: ${JSON.stringify(order)}`);
        assert.equal(order[2].id, aId, `the delivered opened reply is not A's own: ${JSON.stringify(order)}`);
        assert.equal(order[2].ok, true, `the delivered opened reply: ${JSON.stringify(order)}`);
        // B's own posted request facts and its own native refusal, observed
        // as its actual outcome without demanding it before A's delivery.
        assert.equal(outcome.bRequest.kind, B1C_INVALID_RAW_REQUEST.kind, `B's posted kind: ${JSON.stringify(outcome.bRequest)}`);
        assert.equal(outcome.bRequest.byteLength, B1C_INVALID_RAW_REQUEST.byteLength, `B's posted byte length: ${JSON.stringify(outcome.bRequest)}`);
        assert.equal(outcome.bRequest.uid, B1C_INVALID_RAW_REQUEST.uid, `B's posted uid: ${JSON.stringify(outcome.bRequest)}`);
        assert.equal(outcome.bRequest.bitsStored, B1C_INVALID_RAW_REQUEST.bitsStored, `B's posted bitsStored: ${JSON.stringify(outcome.bRequest)}`);
        assert.equal(outcome.bSettled.ok, false, `B resolved: ${JSON.stringify(outcome.bSettled)}`);
        assert.equal(outcome.bSettled.code, B1C_INVALID_RAW_REQUEST.code, `B's own refusal code: ${JSON.stringify(outcome.bSettled)}`);
        assert.equal(outcome.bCount, 1, `B settled more than once: ${outcome.bCount}`);
        // The wrapper's own records beside the unchanged forwarding: A's
        // acceptance and B's refusal, each by its own id and intent.
        const counts = await b1Counts();
        assert.equal(counts.openedLog.length, 3, `opened log after both outcomes: ${JSON.stringify(counts.openedLog)}`);
        assert.deepEqual(counts.openedLog[1],
          { id: aId, ok: true, epoch: aEpoch, code: null, intent: aIntent },
          `A's own recorded opened reply: ${JSON.stringify(counts.openedLog)}`);
        assert.deepEqual(counts.openedLog[2],
          { id: outcome.bRequest.id, ok: false, epoch: null, code: B1C_INVALID_RAW_REQUEST.code, intent: outcome.bRequest.intent },
          `B's own recorded refusal reply: ${JSON.stringify(counts.openedLog)}`);
        assert.equal(counts.supportCalls, 2,
          `the refusal reached the decoder's support query: ${JSON.stringify(counts)}`);
        // A succeeds and adopts its own metadata and epoch rather than
        // being discarded solely because B was issued: count4, visible56,
        // the shown claim reset, no new callback, no decode or video_show
        // activity from the adoption.
        const adopted = await page.evaluate(`(() => ({
          samples: window.__video.samples,
          visibleWidth: window.__video.metadata?.visibleWidth,
          visibleHeight: window.__video.metadata?.visibleHeight,
          shownIndex: window.__video.shownIndex,
          events: window.__b3Events.slice() }))()`);
        assert.equal(adopted.samples, 4, `the shell did not adopt A's sample count: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.visibleWidth, 56, `the adopted visible width: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.visibleHeight, 56, `the adopted visible height: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.shownIndex, null, `the adoption kept a shown claim: ${JSON.stringify(adopted)}`);
        assert.deepEqual(adopted.events, [3], `a frame callback fired from the adoption: ${JSON.stringify(adopted.events)}`);
        assert.deepEqual(await page.evaluate(`(() => window.__b3Ring.slice())()`), seed.seedRing,
          `the named ring history moved on the adoption`);
        const adoptedCounts = await b1Counts();
        assert.equal(adoptedCounts.decodes, seed.seedDecodes,
          `a decode submission crossed the adoption: seed ${seed.seedDecodes} now ${adoptedCounts.decodes}`);
        assert.equal((await b3Counts()).showCalls, seed.seedShowCalls,
          `a native video_show call crossed the adoption`);
        // A's first public show2, qualified once.
        await b3QualifyFirstShow(canvasId, aEpoch, seed.seedShowId,
          { decodes: seed.seedDecodes, showCalls: seed.seedShowCalls, shownLog: seed.seedShownLog }, 2);
      } catch (error) {
        primaryError = error;
      } finally {
        cleanupProblem = await b3RowCleanup();
      }
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-b3a cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    });

    await check("waveB3b 1 an actually accepted crop4 A holds its real opened reply while the shell still adopts the old identity60 source, the public old-epoch show2 numerically valid in both sample tables and different from A's own native selection0 refuses its own Superseded16 before any delegated native video_show call, decode submission or selection movement, and A's released opened reply settles its own success exactly once, adopts A, and A's first show2 qualifies with exactly one posted show and one delegated native video_show call", async () => {
      const canvasId = "b3bcanvas1";
      let primaryError = null;
      let cleanupProblem = null;
      try {
        await b3SeedSource(canvasId, "/b3h.mjs");
        await b3InstallObservers();
        const seed = await b3SeedFacts(canvasId);
        // A crop4 actually installs through the production open and its
        // already-produced original opened reply is held after it exists.
        const armed = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const heldNotice = window.__b3Wait(worker, "the held opened-reply notice never arrived", 60_000,
            (data) => data?.op === "b3held");
          const armedAck = window.__b3Wait(worker, "the b3armed acknowledgement timed out", 30_000,
            (data) => data?.op === "b3armed");
          worker.postMessage({ op: "b3arm" });
          await armedAck;
          const input = ${B2_OPEN_CROP};
          const promise = window.__video.open(input);
          const request = window.__b3Requests.at(-1) ?? null;
          window.__b3b1aCount = 0;
          window.__b3b1aSettled = promise.then(
            () => { window.__b3b1aCount += 1; return { ok: true }; },
            (error) => { window.__b3b1aCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
          );
          const notice = await heldNotice;
          return { notice, request, requests: window.__b3Requests.slice() };
        })()`);
        assert.ok(armed.request !== null && armed.request.type === "open",
          `A's open request was not observed: ${JSON.stringify(armed.requests)}`);
        assert.equal(armed.request.kind, 1, `A's posted stream kind: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.request.byteLength, CROP_INSTANCE.file.length, `A's posted byte length: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.notice.requestId, armed.request.id,
          `the held notice does not name A's own open request: ${JSON.stringify({ notice: armed.notice, request: armed.request })}`);
        assert.equal(armed.notice.intent, armed.request.intent, `the held notice's intent: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.nonce, 1, `the hold's nonce: ${JSON.stringify(armed.notice)}`);
        const aEpoch = armed.notice.epoch;
        assert.equal(typeof aEpoch, "number", `A's actual opened epoch: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.samples, 4, `A's held reply's samples: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.visibleWidth, 56, `A's held reply's visible width: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.visibleHeight, 56, `A's held reply's visible height: ${JSON.stringify(armed.notice)}`);
        assert.equal(await page.evaluate(`(() => window.__b3b1aCount)()`), 0, `A settled during the hold`);
        // The shell still adopts the old identity60 source, and the native
        // A installation's own selection is 0 under A's own count4 table.
        const heldShell = await page.evaluate(`(() => ({
          samples: window.__video.samples,
          visibleWidth: window.__video.metadata?.visibleWidth,
          visibleHeight: window.__video.metadata?.visibleHeight,
          shownIndex: window.__video.shownIndex }))()`);
        assert.equal(heldShell.samples, FRAMES, `the shell adopted A during the hold: ${JSON.stringify(heldShell)}`);
        assert.equal(heldShell.visibleWidth, 64, `the shell's visible width during the hold: ${JSON.stringify(heldShell)}`);
        assert.equal(heldShell.visibleHeight, 64, `the shell's visible height during the hold: ${JSON.stringify(heldShell)}`);
        assert.equal(heldShell.shownIndex, 3, `the shell's shown claim during the hold: ${JSON.stringify(heldShell)}`);
        const heldProbe = await b1SelectionProbe(21);
        assert.equal(heldProbe.parse, "ok", `the held-open probe's parse: ${JSON.stringify(heldProbe)}`);
        assert.equal(heldProbe.selection, 0, `A's own native selection after its install: ${JSON.stringify(heldProbe)}`);
        assert.equal(heldProbe.numSlices, 4, `the same-module numSlices under A's install: ${JSON.stringify(heldProbe)}`);
        assert.equal(heldProbe.initializerCalls, 1, `the initializer invocation count: ${JSON.stringify(heldProbe)}`);
        // The public old-epoch show2: index 2 is numerically valid in both
        // sample tables, 0..59 and 0..3, and differs from A's own native
        // selection 0, so only the epoch can refuse it.
        const refused = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(2);
          const request = window.__b3Requests.at(-1) ?? null;
          window.__b3b1rCount = 0;
          window.__b3b1rSettled = promise.then(
            () => { window.__b3b1rCount += 1; return { ok: true }; },
            (error) => { window.__b3b1rCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
          );
          const settled = await window.__b3Race(window.__b3b1rSettled, 90_000,
            "the old-epoch show's own refusal did not settle within the correctness deadline");
          return { settled, request, requests: window.__b3Requests.slice() };
        })()`);
        assert.ok(refused.request !== null && refused.request.type === "show",
          `the old-epoch show's request was not observed: ${JSON.stringify(refused.requests)}`);
        assert.equal(refused.request.index, 2, `the old-epoch show's posted index: ${JSON.stringify(refused.request)}`);
        assert.equal(refused.request.epoch, seed.seedEpoch,
          `the old-epoch show was not issued under the shell's still-adopted seed epoch: ${JSON.stringify(refused.request)}`);
        assert.equal(refused.settled.ok, false, `the old-epoch show resolved: ${JSON.stringify(refused.settled)}`);
        assert.equal(refused.settled.code, VIDEO_ERROR_SUPERSEDED,
          `the old-epoch show's own refusal code: ${JSON.stringify(refused.settled)}`);
        assert.equal(await page.evaluate(`(() => window.__b3b1rCount)()`), 1,
          `the old-epoch show settled more than once`);
        // The refusal preceded any native delegation: zero delegated
        // video_show calls, zero decode submissions, and the actual
        // selection and count unchanged.
        assert.equal((await b3Counts()).showCalls, seed.seedShowCalls,
          `a native video_show call crossed the refusal: seed ${seed.seedShowCalls}`);
        assert.equal((await b1Counts()).decodes, seed.seedDecodes,
          `a decode submission crossed the refusal: seed ${seed.seedDecodes}`);
        const refusedProbe = await b1SelectionProbe(22);
        assert.equal(refusedProbe.parse, "ok", `the refused-show probe's parse: ${JSON.stringify(refusedProbe)}`);
        assert.equal(refusedProbe.selection, heldProbe.selection,
          `the refusal moved the actual selection: ${JSON.stringify({ heldProbe, refusedProbe })}`);
        assert.equal(refusedProbe.numSlices, heldProbe.numSlices,
          `the refusal moved the actual count: ${JSON.stringify({ heldProbe, refusedProbe })}`);
        const refusedCounts = await b1Counts();
        assert.equal(refusedCounts.shownLog.length, seed.seedShownLog.length + 1,
          `the shown reply history after the refusal: ${JSON.stringify(refusedCounts.shownLog)}`);
        assert.deepEqual(refusedCounts.shownLog[refusedCounts.shownLog.length - 1],
          { id: refused.request.id, index: 2, ok: false, code: VIDEO_ERROR_SUPERSEDED, events: null },
          `the refusal's own recorded shown reply: ${JSON.stringify(refusedCounts.shownLog)}`);
        assert.equal(refusedCounts.openedLog.length, 2,
          `the opened log moved on the refusal: ${JSON.stringify(refusedCounts.openedLog)}`);
        // Release A's SAME real opened reply unchanged, exactly once, and
        // adopt A.
        const released = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const ack = window.__b3Wait(worker, "the b3released acknowledgement timed out", 30_000,
            (data) => data?.op === "b3released");
          worker.postMessage({ op: "b3release" });
          return await ack;
        })()`);
        assert.equal(released.hadHold, true, `the release found no held reply: ${JSON.stringify(released)}`);
        assert.equal(released.nonce, 1, `the release nonce: ${JSON.stringify(released)}`);
        const aOutcome = await page.evaluate(`(async () => {
          const settled = await window.__b3Race(window.__b3b1aSettled, 90_000,
            "A's held opened reply did not settle within the correctness deadline");
          return { settled, count: window.__b3b1aCount };
        })()`);
        assert.equal(aOutcome.settled.ok, true, `A's released opened reply did not settle success: ${JSON.stringify(aOutcome.settled)}`);
        assert.equal(aOutcome.count, 1, `A settled more than once: ${aOutcome.count}`);
        const adopted = await page.evaluate(`(() => ({
          samples: window.__video.samples,
          visibleWidth: window.__video.metadata?.visibleWidth,
          visibleHeight: window.__video.metadata?.visibleHeight,
          shownIndex: window.__video.shownIndex,
          events: window.__b3Events.slice() }))()`);
        assert.equal(adopted.samples, 4, `the shell did not adopt A's sample count: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.visibleWidth, 56, `the adopted visible width: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.visibleHeight, 56, `the adopted visible height: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.shownIndex, null, `the adoption kept a shown claim: ${JSON.stringify(adopted)}`);
        assert.deepEqual(adopted.events, [3], `a frame callback fired from the adoption: ${JSON.stringify(adopted.events)}`);
        // A's first public show2, qualified once, its own posted show the
        // third show request of the row.
        await b3QualifyFirstShow(canvasId, aEpoch, seed.seedShowId,
          { decodes: seed.seedDecodes, showCalls: seed.seedShowCalls, shownLog: refusedCounts.shownLog.slice() }, 23,
          [seed.seedShowId, refused.request.id]);
      } catch (error) {
        primaryError = error;
      } finally {
        cleanupProblem = await b3RowCleanup();
      }
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-b3b cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    });

    await check("waveB3b 2 a changed foreign resize under the still-adopted old source retires the bitmap and prevents the old success's revival: the old show2's already produced successful shown reply is held only after actual native publication, A's opened reply is held separately, the stale resize64x48 physically clears the canvas under its own foreign A epoch with changed true, a null producer index and a new producer revision and zero native publish, show and decode calls, the released original shown success settles historically without reviving the blank canvas, the duplicate public2 posts and receives its own stale16 instead of a zero-post duplicate success, and only then A adopts and recovers at the current 64x48 through a nonsquare bitmap witness", async () => {
      const canvasId = "b3bcanvas2";
      let primaryError = null;
      let cleanupProblem = null;
      try {
        await b3SeedSource(canvasId, "/b3h.mjs");
        await b3InstallObservers();
        const seed = await b3SeedFacts(canvasId);
        // The old source's own show2 runs to actual native publication and
        // its already-produced successful shown reply is held after it
        // exists, with the hold notice registered before the post.
        const held = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const armedAck = window.__b3Wait(worker, "the b3shownarmed acknowledgement timed out", 30_000,
            (data) => data?.op === "b3shownarmed");
          worker.postMessage({ op: "b3shownarm" });
          await armedAck;
          const shownNotice = window.__b3Wait(worker, "the held shown-reply notice never arrived", 90_000,
            (data) => data?.op === "b3shownheld");
          const promise = window.__video.setFrame(2);
          const request = window.__b3Requests.at(-1) ?? null;
          window.__b3b2old2Count = 0;
          window.__b3b2old2Settled = promise.then(
            () => { window.__b3b2old2Count += 1; return { ok: true }; },
            (error) => { window.__b3b2old2Count += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
          );
          const notice = await shownNotice;
          return { notice, request, requests: window.__b3Requests.slice() };
        })()`);
        assert.ok(held.request !== null && held.request.type === "show",
          `the old show2's request was not observed: ${JSON.stringify(held.requests)}`);
        assert.equal(held.request.index, 2, `the old show2's posted index: ${JSON.stringify(held.request)}`);
        assert.equal(held.request.epoch, seed.seedEpoch,
          `the old show2 was not issued under the seed's accepted epoch: ${JSON.stringify(held.request)}`);
        assert.equal(held.notice.requestId, held.request.id,
          `the held shown notice does not name the old show2's own request: ${JSON.stringify({ notice: held.notice, request: held.request })}`);
        assert.equal(held.notice.nonce, 1, `the shown hold's nonce: ${JSON.stringify(held.notice)}`);
        assert.equal(held.notice.index, 2, `the held shown notice's index: ${JSON.stringify(held.notice)}`);
        assert.equal(held.notice.presentedIndex, 2, `the held shown notice's presented index: ${JSON.stringify(held.notice)}`);
        assert.ok(held.notice.events !== null && held.notice.events > 0,
          `the held shown reply carried no drained ring bytes: ${JSON.stringify(held.notice)}`);
        assert.equal(await page.evaluate(`(() => window.__b3b2old2Count)()`), 0,
          `the held show2 settled during its hold`);
        // The publication itself is already on the canvas while the reply
        // is held: the qualified square witness and its neutral identity
        // chroma class, the identity60 stream's own.
        const shownWitness = await waveWitness(canvasId, 2, null);
        await assertChromaClass(canvasId, shownWitness, false);
        const heldCounts = await b1Counts();
        assert.equal(heldCounts.shownLog.length, seed.seedShownLog.length + 1,
          `the shown reply history during the hold: ${JSON.stringify(heldCounts.shownLog)}`);
        const heldShown = heldCounts.shownLog[heldCounts.shownLog.length - 1];
        assert.equal(heldShown.id, held.request.id, `the recorded shown reply's id: ${JSON.stringify(heldCounts.shownLog)}`);
        assert.equal(heldShown.index, 2, `the recorded shown reply's index: ${JSON.stringify(heldCounts.shownLog)}`);
        assert.equal(heldShown.ok, true, `the recorded shown reply's outcome: ${JSON.stringify(heldCounts.shownLog)}`);
        assert.ok(heldShown.events !== null && heldShown.events > 0,
          `the recorded shown reply carried no drained ring bytes: ${JSON.stringify(heldCounts.shownLog)}`);
        // A crop4 then actually installs and its original successful opened
        // reply is held, correlated separately with its own arm and nonce.
        const armed = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const heldNotice = window.__b3Wait(worker, "the held opened-reply notice never arrived", 60_000,
            (data) => data?.op === "b3held");
          const armedAck = window.__b3Wait(worker, "the b3armed acknowledgement timed out", 30_000,
            (data) => data?.op === "b3armed");
          worker.postMessage({ op: "b3arm" });
          await armedAck;
          const input = ${B2_OPEN_CROP};
          const promise = window.__video.open(input);
          const request = window.__b3Requests.at(-1) ?? null;
          window.__b3b2aCount = 0;
          window.__b3b2aSettled = promise.then(
            () => { window.__b3b2aCount += 1; return { ok: true }; },
            (error) => { window.__b3b2aCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
          );
          const notice = await heldNotice;
          return { notice, request, requests: window.__b3Requests.slice() };
        })()`);
        assert.ok(armed.request !== null && armed.request.type === "open",
          `A's open request was not observed: ${JSON.stringify(armed.requests)}`);
        assert.equal(armed.request.kind, 1, `A's posted stream kind: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.request.byteLength, CROP_INSTANCE.file.length, `A's posted byte length: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.notice.requestId, armed.request.id,
          `the held notice does not name A's own open request: ${JSON.stringify({ notice: armed.notice, request: armed.request })}`);
        assert.equal(armed.notice.nonce, 1, `the opened hold's nonce: ${JSON.stringify(armed.notice)}`);
        const aEpoch = armed.notice.epoch;
        assert.equal(typeof aEpoch, "number", `A's actual opened epoch: ${JSON.stringify(armed.notice)}`);
        assert.equal(await page.evaluate(`(() => window.__b3b2aCount)()`), 0, `A settled during the hold`);
        // The shell still adopts the old source, and its committed shown
        // claim stays the seed's 3 while the shown reply is held.
        const heldShell = await page.evaluate(`(() => ({
          samples: window.__video.samples,
          visibleWidth: window.__video.metadata?.visibleWidth,
          visibleHeight: window.__video.metadata?.visibleHeight,
          shownIndex: window.__video.shownIndex }))()`);
        assert.equal(heldShell.samples, FRAMES, `the shell adopted A during the hold: ${JSON.stringify(heldShell)}`);
        assert.equal(heldShell.shownIndex, 3, `the shell's shown claim during the hold: ${JSON.stringify(heldShell)}`);
        // Baselines before the stale resize, including the still square
        // bitmap witness.
        const beforeCounts = await b1Counts();
        const beforeShow = await b3Counts();
        const beforeWitness = await b3BitmapWitness(canvasId);
        assert.equal(beforeWitness.snapshot.width, GOLD.pattern.size,
          `the pre-resize bitmap extent width: ${JSON.stringify(beforeWitness.snapshot)}`);
        assert.equal(beforeWitness.snapshot.height, GOLD.pattern.size,
          `the pre-resize bitmap extent height: ${JSON.stringify(beforeWitness.snapshot)}`);
        assert.equal(beforeWitness.dom.hash, beforeWitness.snapshot.hash,
          `the pre-resize DOM bitmap is not the worker's own: ${JSON.stringify(beforeWitness)}`);
        assert.equal(beforeWitness.dom.opaque, beforeWitness.dom.total,
          `the pre-resize bitmap is not opaque: ${JSON.stringify(beforeWitness)}`);
        // Issue the changed resize64x48 under the old source, the
        // acknowledgement wait registered before the post.
        const resized = await page.evaluate(`(async () => {
          const ackWait = window.__b3Wait(window.__videoWorker,
            "the stale resize's acknowledgement never arrived", 90_000,
            (data) => data?.type === "presented");
          window.__video.resize(64, 48, 1);
          const request = window.__b3Requests.at(-1) ?? null;
          const ack = await ackWait;
          return { ack, request, requests: window.__b3Requests.slice() };
        })()`);
        assert.ok(resized.request !== null && resized.request.type === "resize",
          `the stale resize's request was not observed: ${JSON.stringify(resized.requests)}`);
        assert.equal(resized.request.cssWidth, 64, `the stale resize's css width: ${JSON.stringify(resized.request)}`);
        assert.equal(resized.request.cssHeight, 48, `the stale resize's css height: ${JSON.stringify(resized.request)}`);
        assert.equal(resized.request.dpr, 1, `the stale resize's dpr: ${JSON.stringify(resized.request)}`);
        assert.equal(resized.request.epoch, seed.seedEpoch,
          `the stale resize was not issued under the shell's still-adopted seed epoch: ${JSON.stringify(resized.request)}`);
        assert.equal(resized.ack.geometry, resized.request.geometry,
          `the acknowledgement is not the stale resize's own: ${JSON.stringify({ ack: resized.ack, request: resized.request })}`);
        assert.equal(resized.ack.epoch, aEpoch,
          `the stale resize's acknowledgement epoch is not the foreign source's own accepted epoch: ${JSON.stringify(resized.ack)}`);
        assert.equal(resized.ack.changed, true, `the stale resize's changed fact: ${JSON.stringify(resized.ack)}`);
        assert.equal(resized.ack.ok, true, `the stale resize's own outcome: ${JSON.stringify(resized.ack)}`);
        assert.equal(resized.ack.presentedIndex, null,
          `the stale resize's acknowledgement producer index: ${JSON.stringify(resized.ack)}`);
        assert.ok(Number.isFinite(resized.ack.canvasRevision)
            && resized.ack.canvasRevision > held.notice.heldRevision,
          `the clearing did not advance the producer revision past the held shown reply's own: ${JSON.stringify({ ack: resized.ack, held: held.notice })}`);
        // Actual physical clearing: the nonsquare blank extent, an
        // all-transparent bitmap equal to the worker's own snapshot.
        const clearedWitness = await b3BitmapWitness(canvasId);
        assert.equal(clearedWitness.snapshot.width, 64,
          `the cleared bitmap extent width: ${JSON.stringify(clearedWitness.snapshot)}`);
        assert.equal(clearedWitness.snapshot.height, 48,
          `the cleared bitmap extent height: ${JSON.stringify(clearedWitness.snapshot)}`);
        assert.equal(clearedWitness.snapshot.presentedIndex, null,
          `the cleared bitmap's producer index: ${JSON.stringify(clearedWitness.snapshot)}`);
        assert.equal(clearedWitness.dom.width, 64, `the cleared DOM extent width: ${JSON.stringify(clearedWitness.dom)}`);
        assert.equal(clearedWitness.dom.height, 48, `the cleared DOM extent height: ${JSON.stringify(clearedWitness.dom)}`);
        assert.equal(clearedWitness.dom.hash, clearedWitness.snapshot.hash,
          `the cleared DOM bitmap is not the worker's own: ${JSON.stringify(clearedWitness)}`);
        assert.equal(clearedWitness.dom.nonzeroAlpha, 0,
          `the cleared bitmap is not fully transparent at alpha0: ${JSON.stringify(clearedWitness.dom)}`);
        assert.equal(clearedWitness.dom.zeroAlpha, 64 * 48,
          `the cleared bitmap does not carry all 3072 alpha0 pixels: ${JSON.stringify(clearedWitness.dom)}`);
        assert.equal(clearedWitness.dom.total, 64 * 48,
          `the cleared bitmap's pixel total: ${JSON.stringify(clearedWitness.dom)}`);
        // Zero native publish, show and decode for that stale resize.
        const afterResizeShow = await b3Counts();
        assert.equal(afterResizeShow.showCalls, beforeShow.showCalls,
          `a native video_show call crossed the stale resize: before ${beforeShow.showCalls} now ${afterResizeShow.showCalls}`);
        assert.equal(afterResizeShow.publishCalls, beforeShow.publishCalls,
          `a native publisher call crossed the stale resize: before ${beforeShow.publishCalls} now ${afterResizeShow.publishCalls}`);
        const afterResizeCounts = await b1Counts();
        assert.equal(afterResizeCounts.decodes, beforeCounts.decodes,
          `a decode submission crossed the stale resize: before ${beforeCounts.decodes} now ${afterResizeCounts.decodes}`);
        assert.equal(afterResizeCounts.openedLog.length, beforeCounts.openedLog.length,
          `the opened log moved on the stale resize: ${JSON.stringify(afterResizeCounts.openedLog)}`);
        assert.equal(afterResizeCounts.shownLog.length, beforeCounts.shownLog.length,
          `the shown log moved on the stale resize: ${JSON.stringify(afterResizeCounts.shownLog)}`);
        // Release the original old shown success BEFORE A adoption and
        // BEFORE the duplicate: its own settlement is historical.
        const releasedShown = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const ack = window.__b3Wait(worker, "the b3shownreleased acknowledgement timed out", 30_000,
            (data) => data?.op === "b3shownreleased");
          worker.postMessage({ op: "b3shownrelease" });
          return await ack;
        })()`);
        assert.equal(releasedShown.hadHold, true, `the shown release found no held reply: ${JSON.stringify(releasedShown)}`);
        assert.equal(releasedShown.nonce, 1, `the shown release nonce: ${JSON.stringify(releasedShown)}`);
        const old2Outcome = await page.evaluate(`(async () => {
          const settled = await window.__b3Race(window.__b3b2old2Settled, 90_000,
            "the released old shown reply did not settle within the correctness deadline");
          return { settled, count: window.__b3b2old2Count };
        })()`);
        assert.equal(old2Outcome.settled.ok, true,
          `the released old shown reply did not settle success: ${JSON.stringify(old2Outcome.settled)}`);
        assert.equal(old2Outcome.count, 1, `the old show2 settled more than once: ${old2Outcome.count}`);
        assert.deepEqual(await page.evaluate(`(() => window.__b3Events.slice())()`), [3, 2],
          `the released old success's own callback history: ${JSON.stringify(await page.evaluate(`(() => window.__b3Events.slice())()`))}`);
        // The physical canvas must remain blank: the historical success
        // cannot revive the cleared bitmap.
        const afterReleaseWitness = await b3BitmapWitness(canvasId);
        assert.equal(afterReleaseWitness.dom.width, 64,
          `the post-release DOM extent width: ${JSON.stringify(afterReleaseWitness.dom)}`);
        assert.equal(afterReleaseWitness.dom.height, 48,
          `the post-release DOM extent height: ${JSON.stringify(afterReleaseWitness.dom)}`);
        assert.equal(afterReleaseWitness.dom.hash, afterReleaseWitness.snapshot.hash,
          `the post-release DOM bitmap is not the worker's own: ${JSON.stringify(afterReleaseWitness)}`);
        assert.equal(afterReleaseWitness.dom.nonzeroAlpha, 0,
          `the old success revived the cleared bitmap with a nonzero-alpha pixel: ${JSON.stringify(afterReleaseWitness.dom)}`);
        assert.equal(afterReleaseWitness.dom.zeroAlpha, 64 * 48,
          `the post-release bitmap does not carry all 3072 alpha0 pixels: ${JSON.stringify(afterReleaseWitness.dom)}`);
        // The duplicate public2 MUST POST and receive its own stale16,
        // never a zero-post duplicate success.
        const beforeDuplicate = await b1Counts();
        const beforeDuplicateShow = await b3Counts();
        const duplicate = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(2);
          const request = window.__b3Requests.at(-1) ?? null;
          window.__b3b2dupCount = 0;
          window.__b3b2dupSettled = promise.then(
            () => { window.__b3b2dupCount += 1; return { ok: true }; },
            (error) => { window.__b3b2dupCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
          );
          const settled = await window.__b3Race(window.__b3b2dupSettled, 90_000,
            "the duplicate public2's own refusal did not settle within the correctness deadline");
          return { settled, request, requests: window.__b3Requests.slice() };
        })()`);
        assert.ok(duplicate.request !== null && duplicate.request.type === "show",
          `the duplicate public2's request was not observed: ${JSON.stringify(duplicate.requests)}`);
        assert.equal(duplicate.request.index, 2, `the duplicate public2's posted index: ${JSON.stringify(duplicate.request)}`);
        assert.equal(duplicate.request.epoch, seed.seedEpoch,
          `the duplicate public2 was not issued under the old epoch: ${JSON.stringify(duplicate.request)}`);
        assert.notEqual(duplicate.request.id, held.request.id,
          `the duplicate public2 reused the old show's own id: ${JSON.stringify({ duplicate: duplicate.request, held: held.request })}`);
        assert.equal(duplicate.settled.ok, false, `the duplicate public2 resolved: ${JSON.stringify(duplicate.settled)}`);
        assert.equal(duplicate.settled.code, VIDEO_ERROR_SUPERSEDED,
          `the duplicate public2's own refusal code: ${JSON.stringify(duplicate.settled)}`);
        assert.equal(await page.evaluate(`(() => window.__b3b2dupCount)()`), 1,
          `the duplicate public2 settled more than once`);
        const afterDuplicateCounts = await b1Counts();
        assert.equal(afterDuplicateCounts.shownLog.length, beforeDuplicate.shownLog.length + 1,
          `the shown reply history after the duplicate: ${JSON.stringify(afterDuplicateCounts.shownLog)}`);
        assert.deepEqual(afterDuplicateCounts.shownLog[afterDuplicateCounts.shownLog.length - 1],
          { id: duplicate.request.id, index: 2, ok: false, code: VIDEO_ERROR_SUPERSEDED, events: null },
          `the duplicate's own recorded refusal reply: ${JSON.stringify(afterDuplicateCounts.shownLog)}`);
        assert.equal((await b3Counts()).showCalls, beforeDuplicateShow.showCalls,
          `a native video_show call crossed the duplicate public2`);
        assert.equal((await b3Counts()).publishCalls, beforeDuplicateShow.publishCalls,
          `a native publisher call crossed the duplicate public2`);
        assert.equal(afterDuplicateCounts.decodes, beforeDuplicate.decodes,
          `a decode submission crossed the duplicate public2: before ${beforeDuplicate.decodes} now ${afterDuplicateCounts.decodes}`);
        // The refusal must also have left the bitmap fully transparent at
        // alpha0: no revival through the refused duplicate either.
        const afterDuplicateWitness = await b3BitmapWitness(canvasId);
        assert.equal(afterDuplicateWitness.dom.width, 64,
          `the post-duplicate DOM extent width: ${JSON.stringify(afterDuplicateWitness.dom)}`);
        assert.equal(afterDuplicateWitness.dom.height, 48,
          `the post-duplicate DOM extent height: ${JSON.stringify(afterDuplicateWitness.dom)}`);
        assert.equal(afterDuplicateWitness.dom.hash, afterDuplicateWitness.snapshot.hash,
          `the post-duplicate DOM bitmap is not the worker's own: ${JSON.stringify(afterDuplicateWitness)}`);
        assert.equal(afterDuplicateWitness.dom.nonzeroAlpha, 0,
          `the duplicate refusal left a nonzero-alpha pixel on the cleared bitmap: ${JSON.stringify(afterDuplicateWitness.dom)}`);
        assert.equal(afterDuplicateWitness.dom.zeroAlpha, 64 * 48,
          `the post-duplicate bitmap does not carry all 3072 alpha0 pixels: ${JSON.stringify(afterDuplicateWitness.dom)}`);
        // Only then release and adopt A, and recover at the current 64x48.
        const released = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const ack = window.__b3Wait(worker, "the b3released acknowledgement timed out", 30_000,
            (data) => data?.op === "b3released");
          worker.postMessage({ op: "b3release" });
          return await ack;
        })()`);
        assert.equal(released.hadHold, true, `the release found no held reply: ${JSON.stringify(released)}`);
        assert.equal(released.nonce, 1, `the release nonce: ${JSON.stringify(released)}`);
        const aOutcome = await page.evaluate(`(async () => {
          const settled = await window.__b3Race(window.__b3b2aSettled, 90_000,
            "A's held opened reply did not settle within the correctness deadline");
          return { settled, count: window.__b3b2aCount };
        })()`);
        assert.equal(aOutcome.settled.ok, true, `A's released opened reply did not settle success: ${JSON.stringify(aOutcome.settled)}`);
        assert.equal(aOutcome.count, 1, `A settled more than once: ${aOutcome.count}`);
        const adopted = await page.evaluate(`(() => ({
          samples: window.__video.samples,
          visibleWidth: window.__video.metadata?.visibleWidth,
          visibleHeight: window.__video.metadata?.visibleHeight,
          shownIndex: window.__video.shownIndex }))()`);
        assert.equal(adopted.samples, 4, `the shell did not adopt A's sample count: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.visibleWidth, 56, `the adopted visible width: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.visibleHeight, 56, `the adopted visible height: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.shownIndex, null, `the adoption kept a shown claim: ${JSON.stringify(adopted)}`);
        const recovery = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(2);
          const request = window.__b3Requests.at(-1) ?? null;
          await window.__b3Race(promise, 90_000,
            "A's recovery show's own shown reply did not settle within the correctness deadline");
          return { shownIndex: window.__video.shownIndex, request };
        })()`);
        assert.equal(recovery.shownIndex, 2, `A's recovery show settled on ${JSON.stringify(recovery)}`);
        assert.ok(recovery.request !== null && recovery.request.type === "show",
          `A's recovery show's request was not observed`);
        assert.equal(recovery.request.index, 2, `A's recovery show's posted index: ${JSON.stringify(recovery.request)}`);
        assert.equal(recovery.request.epoch, aEpoch,
          `A's recovery show was not issued under A's own accepted epoch: ${JSON.stringify(recovery.request)}`);
        const afterRecoveryCounts = await b1Counts();
        const afterRecoveryShow = await b3Counts();
        assert.equal(afterRecoveryShow.showCalls, beforeDuplicateShow.showCalls + 1,
          `A's recovery show's delegated native video_show calls: before ${beforeDuplicateShow.showCalls} now ${afterRecoveryShow.showCalls}`);
        assert.ok(afterRecoveryCounts.decodes >= beforeDuplicate.decodes + 1,
          `no actual decode submission for A's recovery frame: before ${beforeDuplicate.decodes} now ${afterRecoveryCounts.decodes}`);
        assert.ok(afterRecoveryShow.publishCalls >= beforeDuplicateShow.publishCalls + 1,
          `no native publisher call for A's recovery publication: before ${beforeDuplicateShow.publishCalls} now ${afterRecoveryShow.publishCalls}`);
        assert.equal(afterRecoveryCounts.shownLog.length, afterDuplicateCounts.shownLog.length + 1,
          `the shown reply history after A's recovery show: ${JSON.stringify(afterRecoveryCounts.shownLog)}`);
        const aShown = afterRecoveryCounts.shownLog[afterRecoveryCounts.shownLog.length - 1];
        assert.equal(aShown.ok, true, `A's recovery shown reply: ${JSON.stringify(aShown)}`);
        assert.equal(aShown.id, recovery.request.id,
          `A's recovery shown reply is not its own posted show: ${JSON.stringify({ shown: aShown, request: recovery.request })}`);
        assert.equal(aShown.index, 2, `A's recovery shown reply index: ${JSON.stringify(aShown)}`);
        assert.ok(aShown.events !== null && aShown.events > 0,
          `A's recovery shown reply carried no drained ring facts: ${JSON.stringify(aShown)}`);
        assert.deepEqual(await page.evaluate(`(() => window.__b3Events.slice())()`), [3, 2, 2],
          `the frame history after A's recovery show: ${JSON.stringify(await page.evaluate(`(() => window.__b3Events.slice())()`))}`);
        // The nonsquare witness at the current 64x48 extent, qualified and
        // chromatic, with no scaled marker reader.
        const recoveryWitness = await b3BitmapWitness(canvasId);
        assert.equal(recoveryWitness.snapshot.width, 64,
          `the recovery bitmap extent width: ${JSON.stringify(recoveryWitness.snapshot)}`);
        assert.equal(recoveryWitness.snapshot.height, 48,
          `the recovery bitmap extent height: ${JSON.stringify(recoveryWitness.snapshot)}`);
        assert.equal(recoveryWitness.dom.width, 64, `the recovery DOM extent width: ${JSON.stringify(recoveryWitness.dom)}`);
        assert.equal(recoveryWitness.dom.height, 48, `the recovery DOM extent height: ${JSON.stringify(recoveryWitness.dom)}`);
        assert.equal(recoveryWitness.dom.hash, recoveryWitness.snapshot.hash,
          `the recovery DOM bitmap is not the worker's own: ${JSON.stringify(recoveryWitness)}`);
        assert.equal(recoveryWitness.dom.opaque, recoveryWitness.dom.total,
          `the recovery bitmap is not opaque: ${JSON.stringify(recoveryWitness.dom)}`);
        await assertChromaClass(canvasId, recoveryWitness, true);
        const probe = await b1SelectionProbe(31);
        assert.equal(probe.parse, "ok", `the recovery probe's parse: ${JSON.stringify(probe)}`);
        assert.equal(probe.selection, 2, `the same-module selection after A's recovery show: ${JSON.stringify(probe)}`);
        assert.equal(probe.numSlices, 4, `the same-module numSlices under A: ${JSON.stringify(probe)}`);
        assert.equal(probe.initializerCalls, 1, `the initializer invocation count: ${JSON.stringify(probe)}`);
      } catch (error) {
        primaryError = error;
      } finally {
        cleanupProblem = await b3RowCleanup();
      }
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-b3b cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    });

    await check("waveB3b 3 an unchanged foreign resize under the still-adopted old source preserves the bitmap and clears the geometry pending claim: a fresh fully published seed3 keeps its hash, extent and opacity while the acknowledged foreign A epoch reports changed false with the installation's own null producer index and advanced producer revision, and the duplicate public3 resolves with zero posted show and zero native show, publish or decode calls once geometry pending has cleared, before A's release, adoption and qualified first show2 recovery", async () => {
      const canvasId = "b3bcanvas3";
      let primaryError = null;
      let cleanupProblem = null;
      try {
        await b3SeedSource(canvasId, "/b3h.mjs");
        await b3InstallObservers();
        const seed = await b3SeedFacts(canvasId);
        // A crop4 actually installs and its original successful opened
        // reply is held after it exists.
        const armed = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const heldNotice = window.__b3Wait(worker, "the held opened-reply notice never arrived", 60_000,
            (data) => data?.op === "b3held");
          const armedAck = window.__b3Wait(worker, "the b3armed acknowledgement timed out", 30_000,
            (data) => data?.op === "b3armed");
          worker.postMessage({ op: "b3arm" });
          await armedAck;
          const input = ${B2_OPEN_CROP};
          const promise = window.__video.open(input);
          const request = window.__b3Requests.at(-1) ?? null;
          window.__b3b3aCount = 0;
          window.__b3b3aSettled = promise.then(
            () => { window.__b3b3aCount += 1; return { ok: true }; },
            (error) => { window.__b3b3aCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
          );
          const notice = await heldNotice;
          return { notice, request, requests: window.__b3Requests.slice() };
        })()`);
        assert.ok(armed.request !== null && armed.request.type === "open",
          `A's open request was not observed: ${JSON.stringify(armed.requests)}`);
        assert.equal(armed.request.kind, 1, `A's posted stream kind: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.request.byteLength, CROP_INSTANCE.file.length, `A's posted byte length: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.notice.requestId, armed.request.id,
          `the held notice does not name A's own open request: ${JSON.stringify({ notice: armed.notice, request: armed.request })}`);
        assert.equal(armed.notice.intent, armed.request.intent, `the held notice's intent: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.nonce, 1, `the hold's nonce: ${JSON.stringify(armed.notice)}`);
        const aEpoch = armed.notice.epoch;
        assert.equal(typeof aEpoch, "number", `A's actual opened epoch: ${JSON.stringify(armed.notice)}`);
        assert.equal(await page.evaluate(`(() => window.__b3b3aCount)()`), 0, `A settled during the hold`);
        // The shell still adopts the old seed source with the shown claim 3.
        const heldShell = await page.evaluate(`(() => ({
          samples: window.__video.samples,
          shownIndex: window.__video.shownIndex }))()`);
        assert.equal(heldShell.samples, FRAMES, `the shell adopted A during the hold: ${JSON.stringify(heldShell)}`);
        assert.equal(heldShell.shownIndex, 3, `the shell's shown claim during the hold: ${JSON.stringify(heldShell)}`);
        // Baselines before the unchanged resize.
        const beforeCounts = await b1Counts();
        const beforeShow = await b3Counts();
        const beforeWitness = await b3BitmapWitness(canvasId);
        assert.equal(beforeWitness.snapshot.width, GOLD.pattern.size,
          `the pre-resize bitmap extent width: ${JSON.stringify(beforeWitness.snapshot)}`);
        assert.equal(beforeWitness.snapshot.height, GOLD.pattern.size,
          `the pre-resize bitmap extent height: ${JSON.stringify(beforeWitness.snapshot)}`);
        assert.equal(beforeWitness.dom.hash, beforeWitness.snapshot.hash,
          `the pre-resize DOM bitmap is not the worker's own: ${JSON.stringify(beforeWitness)}`);
        assert.equal(beforeWitness.dom.opaque, beforeWitness.dom.total,
          `the pre-resize bitmap is not opaque: ${JSON.stringify(beforeWitness)}`);
        // Issue the unchanged resize at the same css 64x64 dpr1 under the
        // old source, the acknowledgement wait registered before the post.
        const resized = await page.evaluate(`(async () => {
          const ackWait = window.__b3Wait(window.__videoWorker,
            "the unchanged resize's acknowledgement never arrived", 90_000,
            (data) => data?.type === "presented");
          window.__video.resize(64, 64, 1);
          const request = window.__b3Requests.at(-1) ?? null;
          const ack = await ackWait;
          return { ack, request, requests: window.__b3Requests.slice() };
        })()`);
        assert.ok(resized.request !== null && resized.request.type === "resize",
          `the unchanged resize's request was not observed: ${JSON.stringify(resized.requests)}`);
        assert.equal(resized.request.cssWidth, 64, `the unchanged resize's css width: ${JSON.stringify(resized.request)}`);
        assert.equal(resized.request.cssHeight, 64, `the unchanged resize's css height: ${JSON.stringify(resized.request)}`);
        assert.equal(resized.request.dpr, 1, `the unchanged resize's dpr: ${JSON.stringify(resized.request)}`);
        assert.equal(resized.request.epoch, seed.seedEpoch,
          `the unchanged resize was not issued under the shell's still-adopted seed epoch: ${JSON.stringify(resized.request)}`);
        assert.equal(resized.ack.geometry, resized.request.geometry,
          `the acknowledgement is not the unchanged resize's own: ${JSON.stringify({ ack: resized.ack, request: resized.request })}`);
        assert.equal(resized.ack.epoch, aEpoch,
          `the unchanged resize's acknowledgement epoch is not the foreign source's own accepted epoch: ${JSON.stringify(resized.ack)}`);
        assert.equal(resized.ack.changed, false, `the unchanged resize's changed fact: ${JSON.stringify(resized.ack)}`);
        assert.equal(resized.ack.ok, true, `the unchanged resize's own outcome: ${JSON.stringify(resized.ack)}`);
        // The foreign source installation legitimately advanced the
        // producer revision and set the producer index null.
        assert.equal(resized.ack.presentedIndex, null,
          `the foreign installation's own producer index: ${JSON.stringify(resized.ack)}`);
        assert.ok(Number.isFinite(resized.ack.canvasRevision)
            && resized.ack.canvasRevision > seed.seedWitness.snapshot.canvasRevision,
          `the source installation did not advance the producer revision past the seed's own: ${JSON.stringify({ ack: resized.ack, seed: seed.seedWitness.snapshot })}`);
        // The physical seed3 hash, extent and opacity remain.
        const afterWitness = await b3BitmapWitness(canvasId);
        assert.equal(afterWitness.snapshot.width, GOLD.pattern.size,
          `the preserved bitmap extent width: ${JSON.stringify(afterWitness.snapshot)}`);
        assert.equal(afterWitness.snapshot.height, GOLD.pattern.size,
          `the preserved bitmap extent height: ${JSON.stringify(afterWitness.snapshot)}`);
        assert.equal(afterWitness.snapshot.hash, seed.seedWitness.snapshot.hash,
          `the preserved bitmap hash moved: ${JSON.stringify({ after: afterWitness.snapshot, seed: seed.seedWitness.snapshot })}`);
        assert.equal(afterWitness.dom.hash, afterWitness.snapshot.hash,
          `the preserved DOM bitmap is not the worker's own: ${JSON.stringify(afterWitness)}`);
        assert.equal(afterWitness.dom.opaque, afterWitness.dom.total,
          `the preserved bitmap is not opaque: ${JSON.stringify(afterWitness.dom)}`);
        await assertChromaClass(canvasId, afterWitness, false);
        // The duplicate public3 resolves with ZERO posted show and zero
        // native show, publish or decode calls while the old bitmap is
        // valid, proving the foreign acknowledgement cleared the geometry
        // pending claim.
        const requestsBefore = await page.evaluate(`(() => window.__b3Requests.slice())()`);
        const duplicate = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(3);
          window.__b3b3dupCount = 0;
          window.__b3b3dupSettled = promise.then(
            () => { window.__b3b3dupCount += 1; return { ok: true }; },
            (error) => { window.__b3b3dupCount += 1; return { ok: false, code: error.code, message: String(error.message ?? error) }; },
          );
          const settled = await window.__b3Race(window.__b3b3dupSettled, 90_000,
            "the duplicate public3 did not settle within the correctness deadline");
          return { settled, shownIndex: window.__video.shownIndex };
        })()`);
        assert.equal(duplicate.settled.ok, true, `the duplicate public3 did not resolve: ${JSON.stringify(duplicate.settled)}`);
        assert.equal(await page.evaluate(`(() => window.__b3b3dupCount)()`), 1,
          `the duplicate public3 settled more than once`);
        assert.equal(duplicate.shownIndex, 3, `the duplicate public3 moved the shown claim: ${JSON.stringify(duplicate)}`);
        assert.deepEqual(await page.evaluate(`(() => window.__b3Requests.slice())()`), requestsBefore,
          `the duplicate public3 posted a request: ${JSON.stringify(await page.evaluate(`(() => window.__b3Requests.slice())()`))}`);
        const afterDuplicateCounts = await b1Counts();
        assert.equal(afterDuplicateCounts.shownLog.length, beforeCounts.shownLog.length,
          `the shown log moved on the duplicate public3: ${JSON.stringify(afterDuplicateCounts.shownLog)}`);
        assert.equal(afterDuplicateCounts.openedLog.length, beforeCounts.openedLog.length,
          `the opened log moved on the duplicate public3: ${JSON.stringify(afterDuplicateCounts.openedLog)}`);
        assert.equal(afterDuplicateCounts.decodes, beforeCounts.decodes,
          `a decode submission crossed the duplicate public3: before ${beforeCounts.decodes} now ${afterDuplicateCounts.decodes}`);
        const afterDuplicateShow = await b3Counts();
        assert.equal(afterDuplicateShow.showCalls, beforeShow.showCalls,
          `a native video_show call crossed the duplicate public3`);
        assert.equal(afterDuplicateShow.publishCalls, beforeShow.publishCalls,
          `a native publisher call crossed the duplicate public3`);
        // The old bitmap is still the seed's own.
        const keptWitness = await b3BitmapWitness(canvasId);
        assert.equal(keptWitness.dom.hash, seed.seedWitness.snapshot.hash,
          `the duplicate public3 moved the physical bitmap: ${JSON.stringify({ kept: keptWitness.dom, seed: seed.seedWitness.snapshot })}`);
        assert.equal(keptWitness.dom.opaque, keptWitness.dom.total,
          `the kept bitmap is not opaque: ${JSON.stringify(keptWitness.dom)}`);
        await assertChromaClass(canvasId, keptWitness, false);
        // Then release and adopt A, and the real show2 recovery.
        const released = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const ack = window.__b3Wait(worker, "the b3released acknowledgement timed out", 30_000,
            (data) => data?.op === "b3released");
          worker.postMessage({ op: "b3release" });
          return await ack;
        })()`);
        assert.equal(released.hadHold, true, `the release found no held reply: ${JSON.stringify(released)}`);
        assert.equal(released.nonce, 1, `the release nonce: ${JSON.stringify(released)}`);
        const aOutcome = await page.evaluate(`(async () => {
          const settled = await window.__b3Race(window.__b3b3aSettled, 90_000,
            "A's held opened reply did not settle within the correctness deadline");
          return { settled, count: window.__b3b3aCount };
        })()`);
        assert.equal(aOutcome.settled.ok, true, `A's released opened reply did not settle success: ${JSON.stringify(aOutcome.settled)}`);
        assert.equal(aOutcome.count, 1, `A settled more than once: ${aOutcome.count}`);
        const adopted = await page.evaluate(`(() => ({
          samples: window.__video.samples,
          visibleWidth: window.__video.metadata?.visibleWidth,
          visibleHeight: window.__video.metadata?.visibleHeight,
          shownIndex: window.__video.shownIndex,
          events: window.__b3Events.slice() }))()`);
        assert.equal(adopted.samples, 4, `the shell did not adopt A's sample count: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.visibleWidth, 56, `the adopted visible width: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.visibleHeight, 56, `the adopted visible height: ${JSON.stringify(adopted)}`);
        assert.equal(adopted.shownIndex, null, `the adoption kept a shown claim: ${JSON.stringify(adopted)}`);
        assert.deepEqual(adopted.events, [3], `a frame callback fired from the adoption: ${JSON.stringify(adopted.events)}`);
        // A's first public show2, qualified once.
        await b3QualifyFirstShow(canvasId, aEpoch, seed.seedShowId,
          { decodes: beforeCounts.decodes, showCalls: beforeShow.showCalls, shownLog: beforeCounts.shownLog.slice() }, 33);
      } catch (error) {
        primaryError = error;
      } finally {
        cleanupProblem = await b3RowCleanup();
      }
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-b3b cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    });

    // ---- The F-241 LW presentation rows, the first library-window browser
    // ---- subset: LW1/2/4, LW5, LW7, LW6 and LW8a, on the matched
    // ---- artifacts. ----
    //
    // The page-side scaffolding below is test-only and truthful: every
    // observation is taken from a value that already exists, the wrapper's
    // post tap reads the packed request's command bytes before forwarding,
    // and the delegating shim counts actual outcomes beside once-only
    // forwarding. No RAF is monkeypatched and no flush API is added: the
    // batch flush is the shell's own animation frame. Every row owns its
    // waits, deadlines, listeners, source and supplied worker, registered
    // before each stimulus and disposed in a finally on every path, with a
    // passing row failing on any cleanup problem and a primary failure
    // never replaced.
    const lwInstallScaffolding = async () => page.evaluate(`(() => {
      window.__lwDeadlines = [];
      window.__lwRace = (promise, deadlineMs, describe) => {
        let timer = null;
        const deadline = new Promise((_, reject) => {
          timer = setTimeout(() => reject(new Error(describe)), deadlineMs);
        });
        const cancel = () => {
          if (timer !== null) { clearTimeout(timer); timer = null; }
          const at = window.__lwDeadlines.indexOf(cancel);
          if (at >= 0) window.__lwDeadlines.splice(at, 1);
        };
        window.__lwDeadlines.push(cancel);
        return Promise.race([promise, deadline]).finally(cancel);
      };
      window.__lwPending = [];
      window.__lwWait = (worker, describe, deadlineMs, matches) => {
        const pending = window.__lwPending;
        let timer = null;
        let listen = null;
        const dispose = () => {
          if (timer !== null) { clearTimeout(timer); timer = null; }
          worker.removeEventListener("message", listen);
        };
        const settle = () => {
          const at = pending.indexOf(dispose);
          if (at >= 0) pending.splice(at, 1);
        };
        const promise = new Promise((resolve, reject) => {
          listen = (event) => {
            if (matches(event.data)) {
              settle();
              dispose();
              resolve(event.data);
            }
          };
          timer = setTimeout(() => {
            settle();
            dispose();
            reject(new Error(describe));
          }, deadlineMs);
          worker.addEventListener("message", listen);
        });
        pending.push(dispose);
        promise.then(settle, settle);
        return promise;
      };
      window.__lwPosts = [];
      window.__lwSettled = [];
      window.__lwBatches = [];
      window.__lwReady = null;
      window.__lwEvents = [];
      window.__lwRing = [];
      window.__lwErrors = [];
      window.__lwNoticeListen = null;
      window.__lwBytes = null;
      return true;
    })()`);

    /** The packed-command tables, read once from the built module itself. */
    const lwCommandBytes = async () => page.evaluate(`(async () => {
      const generated = await import("/lib/generated.js");
      const protocol = await import("/lib/video-protocol.js");
      window.__lwBytes = {
        setWindow: generated.COMMAND_ID.SetWindow,
        setInvert: generated.COMMAND_ID.SetInvert,
        linear: generated.VOI_FUNCTION_BYTE.linear,
        identity: generated.INVERT_BYTE.identity,
        inverse: generated.INVERT_BYTE.inverse,
        sessionViewport: protocol.VIDEO_SESSION_VIEWPORT,
      };
      return window.__lwBytes;
    })()`);

    /**
     * One fresh canvas, one supplied LW wrapper worker and one live source
     * through its actual production load with the delegating presentation
     * glue as the module URL, opened but never shown. The notice listener,
     * the out-request tap and the row's resource capture register before
     * the load can post anything, so the ready notice and every early post
     * are owned by this row, and the loader's protocol phase is bounded by
     * the row-owned race installed before the load itself.
     */
    const lwOpenSource = async (canvasId, workerUrl = "/lw.mjs", moduleUrl = "/lw-presentation-glue.mjs", remoteRepresentation = null) => {
      await waveCanvas(canvasId);
      await lwInstallScaffolding();
      await lwCommandBytes();
      const initialInput = remoteRepresentation === null
        ? `stream: { uid: "${STREAM_UID}", bitsStored: 8, bytes: stream }`
        : `dicomweb: window.__dwRequest(${JSON.stringify(remoteRepresentation)})`;
      return await page.evaluate(`(async () => {
        const { loadVideo } = await import("/lib/video.js");
        ${remoteRepresentation === null ? 'const stream = new Uint8Array(await (await fetch("/clip")).arrayBuffer());' : ''}
        const canvas = document.getElementById(${JSON.stringify(canvasId)});
        window.__videoWorker = new Worker(${JSON.stringify(workerUrl)}, { type: "module" });
        window.__lwRow = { worker: window.__videoWorker, source: null };
        window.__lwNoticeListen = (event) => {
          if (event.data?.op === "lwready") window.__lwReady = event.data;
          if (event.data?.op === "lwsettled") window.__lwSettled.push(event.data);
          if (event.data?.op === "lwevents") window.__lwBatches.push(event.data);
          if (event.data?.op === "lwshownevents") window.__lwBatches.push(event.data);
        };
        window.__videoWorker.addEventListener("message", window.__lwNoticeListen);
        const originalPost = window.__videoWorker.postMessage.bind(window.__videoWorker);
        window.__videoWorker.postMessage = (message, transfer) => {
          if (Array.isArray(window.__dwPosts) && message?.type === "open") {
            window.__dwPosts.push({ id: message.id, intent: message.intent, kind: message.input?.kind, bytes: message.input?.bytes?.byteLength });
          }
          if (message?.type === "presentation") {
            // The packed request and its transfer list, recorded BEFORE
            // forwarding, from the command bytes' own headers and values,
            // which are not decoded pixels. The ids and bytes come from the
            // built tables, never from hardcoded numbers.
            const bytes = new Uint8Array(message.commands);
            const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
            const ids = window.__lwBytes;
            const commands = [];
            let at = 0;
            while (at + 8 <= bytes.byteLength) {
              const kind = view.getUint16(at, true);
              const viewport = view.getUint16(at + 2, true);
              const len = view.getUint32(at + 4, true);
              const parsed = { kind, viewport, len };
              if (kind === ids.setWindow && len === 17) {
                parsed.centre = view.getFloat64(at + 8, true);
                parsed.width = view.getFloat64(at + 16, true);
                parsed.functionByte = bytes[at + 24];
              } else if (kind === ids.setInvert && len === 1) {
                parsed.invertByte = bytes[at + 8];
              }
              commands.push(parsed);
              at += 8 + len;
            }
            const transferList = transfer ?? [];
            window.__lwPosts.push({ type: "presentation", id: message.id, epoch: message.epoch,
              commands,
              transferLength: transferList.length,
              transferIsOwnCommands: transferList.length === 1 && transferList[0] === message.commands });
          }
          if (message?.type === "show") {
            window.__lwPosts.push({ type: "show", id: message.id, index: message.index, epoch: message.epoch });
          }
          if (message?.type === "open") {
            window.__lwPosts.push({ type: "open", id: message.id,
              uid: typeof message.input?.uid === "string" ? message.input.uid : null,
              bitsStored: typeof message.input?.bitsStored === "number" ? message.input.bitsStored : null });
          }
          return originalPost(message, transfer);
        };
        const source = await window.__lwRace(loadVideo({ canvas, moduleUrl: ${JSON.stringify(moduleUrl)},
          ${initialInput},
          worker: () => window.__videoWorker }), 90_000,
          "the lw source's load did not settle within the correctness deadline");
        window.__video = source;
        window.__lwRow.source = source;
        source.onFrame((event) => window.__lwEvents.push(event.index));
        source.onError((event) => window.__lwErrors.push({ code: event.code, message: event.message }));
        const jsonSafe = (value) => JSON.parse(JSON.stringify(value,
          (_key, item) => (typeof item === "bigint" ? item.toString() : item)));
        source.onEvents((events) => window.__lwRing.push(...Array.from(events ?? [], (event) => ({
          name: typeof event?.name === "string" ? event.name : null,
          viewport: typeof event?.viewport === "number" ? event.viewport : null,
          seq: typeof event?.seq === "bigint" ? event.seq.toString() : null,
          payload: event?.payload === null || event?.payload === undefined ? null : jsonSafe(event.payload),
        }))));
        return { samples: source.samples, shownIndex: source.shownIndex,
          presentation: source.presentation === null ? null : { ...source.presentation },
          metadata: source.metadata === null ? null : { container: source.metadata.container,
            visibleWidth: source.metadata.visibleWidth, visibleHeight: source.metadata.visibleHeight,
            // The accepted source's actual colour declaration, retained:
            // the matrix and range beside the source each field came from
            // when the stream declares one, and exactly null when it does
            // not. Nothing is defaulted or guessed here.
            colour: source.metadata.colour === null ? null
              : { matrix_coefficients: source.metadata.colour.matrix_coefficients,
                full_range: source.metadata.colour.full_range,
                code_point_source: source.metadata.colour.code_point_source,
                range_source: source.metadata.colour.range_source } } };
      })()`);
    };

    /** One actual delegation-count ask, its wait registered before the ask. */
    const lwCounts = async () => page.evaluate(`(async () => {
      const worker = window.__videoWorker;
      const wait = window.__lwWait(worker, "the lw counts ask timed out", 30_000,
        (data) => data?.op === "lwcounts");
      worker.postMessage({ op: "lwcounts" });
      return await wait;
    })()`);

    /** One nonce-correlated same-module state probe through copy_state. */
    let lwStateNonce = 0;
    const lwState = async () => {
      const nonce = (lwStateNonce += 1);
      return await page.evaluate(`(async () => {
        const worker = window.__videoWorker;
        const nonce = ${JSON.stringify(nonce)};
        const wait = window.__lwWait(worker, "the lw state probe timed out", 30_000,
          (data) => data?.op === "lwstate" && data?.nonce === nonce);
        worker.postMessage({ op: "lwstate", nonce });
        return await wait;
      })()`);
    };

    /**
     * The LW raw physical witness, without a producer-index requirement:
     * one worker snapshot through the row-owned wait registered before its
     * ask, then the DOM bitmap's own extent, hash and truthful alpha counts
     * at the actual device extent, whatever the geometry carries. This is
     * the no-frame and accepted-unpainted witness: a logical invalidation
     * deliberately has a null presented index, so no positive association
     * is claimed here and no publication is implied by a blank match.
     */
    const lwRawWitness = (canvasId) => page.evaluate(`(async () => {
      const worker = window.__videoWorker;
      const snapshotWait = window.__lwWait(worker,
        "the lw bitmap snapshot ask timed out", 60_000,
        (data) => data?.op === "d2snapshot");
      worker.postMessage({ type: "d2snapshot" });
      const snapshot = await snapshotWait;
      let dom = null;
      for (let attempt = 0; attempt < 30; attempt += 1) {
        const canvas = document.getElementById(${JSON.stringify(canvasId)});
        const reader = document.createElement("canvas");
        reader.width = canvas.width;
        reader.height = canvas.height;
        const context = reader.getContext("2d", { willReadFrequently: true });
        context.drawImage(canvas, 0, 0);
        const rgba = context.getImageData(0, 0, reader.width, reader.height).data;
        const digest = await crypto.subtle.digest("SHA-256", rgba);
        const hash = Array.from(new Uint8Array(digest), (n) => n.toString(16).padStart(2, "0")).join("");
        let opaque = 0;
        let nonzeroAlpha = 0;
        const total = reader.width * reader.height;
        for (let pixel = 3; pixel < rgba.length; pixel += 4) {
          if (rgba[pixel] === 255) opaque += 1;
          if (rgba[pixel] !== 0) nonzeroAlpha += 1;
        }
        dom = { width: reader.width, height: reader.height, hash, opaque,
          zeroAlpha: total - nonzeroAlpha, nonzeroAlpha, total };
        if (dom.width === snapshot.width && dom.height === snapshot.height
          && dom.hash === snapshot.hash) {
          break;
        }
        await new Promise((resolve) => requestAnimationFrame(resolve));
      }
      return { snapshot: { width: snapshot.width, height: snapshot.height,
          hash: snapshot.hash,
          // A missing carrier is a missing observation, not a native value:
          // before any producer message the raw snapshot names no revision
          // and no index, and every later one comes from the same worker's
          // own original carrier messages.
          canvasRevision: snapshot.canvasRevision ?? null,
          presentedIndex: snapshot.presentedIndex ?? null },
        dom };
    })()`);

    /**
     * One bound point read: the reader re-hashes the exact canvas before
     * returning its points, and the binding precondition is enforced HERE,
     * on EVERY selected read, not left to each caller and not only on the
     * initial baseline. A read whose re-hash is not exactly the qualified
     * publication's expected hash, or whose extent is not the fixed
     * 64-square, is refused with this read's own facts and never returns
     * points: a stale or foreign canvas cannot pass and no caller can
     * relax the binding. Each call stays bound to its own qualified
     * publication's hash, the raw unchanged hash on the failed-choice path
     * included. The points are device coordinates at the qualified extent.
     */
    const lwReadPoints = (canvasId, expectedHash, points) => page.evaluate(async ({ canvasId, expectedHash, points, size }) => {
      const canvas = document.getElementById(canvasId);
      const reader = document.createElement("canvas");
      reader.width = canvas.width;
      reader.height = canvas.height;
      const context = reader.getContext("2d", { willReadFrequently: true });
      context.drawImage(canvas, 0, 0);
      const rgba = context.getImageData(0, 0, reader.width, reader.height).data;
      const digest = await crypto.subtle.digest("SHA-256", rgba);
      const hash = Array.from(new Uint8Array(digest), (n) => n.toString(16).padStart(2, "0")).join("");
      if (reader.width !== size || reader.height !== size) {
        throw new Error("the point read's extent is not the fixed " + size + " square: "
          + reader.width + "x" + reader.height);
      }
      if (hash !== expectedHash) {
        throw new Error("the point read is not bound to its qualified publication: read hash "
          + hash + " is not the expected " + expectedHash);
      }
      const reads = points.map(({ x, y }) => {
        const at = (y * reader.width + x) * 4;
        return { x, y, r: rgba[at], g: rgba[at + 1], b: rgba[at + 2], a: rgba[at + 3] };
      });
      return { width: reader.width, height: reader.height, hash, matches: hash === expectedHash, reads };
    }, { canvasId, expectedHash, points, size: GOLD.pattern.size });

    /**
     * One per-choice named-batch comparison: the original settled reply's
     * own decoded ring batch, selected by that reply's own requestId, must
     * match the public onEvents record history exactly once, preserving
     * the prior named history as a strict prefix. The public side is the
     * flattened record history the existing onEvents listener appends to,
     * not measured callback boundaries; the diagnostic notices come from
     * the original replies. A duplicate or missing batch notice, a
     * replayed seq fact inside the batch, or a record identity already in
     * the prior history fails here. The seed show's own history alone can
     * never satisfy a choice.
     */
    const lwRequireBatch = async (prior, requestId, describe) => {
      const notices = await page.evaluate(`(() => window.__lwBatches
        .filter((notice) => notice.requestId === ${JSON.stringify(requestId)}).slice())()`);
      assert.equal(notices.length, 1, `${describe}: the original batch notices: ${JSON.stringify(notices)}`);
      const batch = notices[0].batch ?? null;
      assert.ok(Array.isArray(batch) && batch.length > 0,
        `${describe}: the decoded original batch: ${JSON.stringify(notices[0])}`);
      const ring = await page.evaluate(`(() => window.__lwRing.slice())()`);
      assert.equal(ring.length, prior.length + batch.length,
        `${describe}: the public ring history: ${JSON.stringify({ prior: prior.length, batch: batch.length, ring: ring.length })}`);
      assert.deepEqual(ring.slice(0, prior.length), prior,
        `${describe}: the prior named history was disturbed: ${JSON.stringify(ring.slice(0, prior.length))}`);
      assert.deepEqual(ring.slice(prior.length), batch,
        `${describe}: the public delivery is not the original batch exactly once: ${JSON.stringify({ batch, delivered: ring.slice(prior.length) })}`);
      const seqs = batch.map((event) => (event === null ? null : event.seq));
      assert.equal(new Set(seqs).size, seqs.length,
        `${describe}: the batch replays a seq fact: ${JSON.stringify(batch)}`);
      // Every current identity must be new beside the prior history, not
      // only within the batch: a stable per-record tuple representation,
      // not an ambiguous delimiter concatenation, so a later reply that
      // replays an earlier batch's records under its own request fails
      // here even when both the newer diagnostic batch and the public
      // suffix carry exactly those old records.
      const identity = (event) => JSON.stringify([event?.name ?? null, event?.viewport ?? null, event?.seq ?? null]);
      const priorIdentities = new Set(prior.map(identity));
      const replayed = batch.filter((event) => priorIdentities.has(identity(event)));
      assert.deepEqual(replayed, [],
        `${describe}: the batch replays a prior record identity: ${JSON.stringify({ batch, prior: prior.slice(-batch.length) })}`);
      return ring;
    };

    /**
     * The LW rows' own cleanup, on every path, in the accepted discipline:
     * the pending row waits and row-owned deadlines are disposed first,
     * then the notice listener is removed, then this row's source is closed
     * and the supplied worker terminated. A disposal or cleanup failure
     * fails an otherwise passing row and never replaces a primary failure.
     */
    const lwRowCleanup = async () => {
      let cleanupProblem = null;
      let disposed = null;
      try {
        disposed = await page.evaluate(`(() => {
          const pending = window.__lwPending ?? [];
          window.__lwPending = [];
          let ran = 0;
          const failures = [];
          for (const dispose of pending.splice(0)) {
            try { dispose(); ran += 1; } catch (error) { failures.push(String(error?.message ?? error)); }
          }
          const deadlines = window.__lwDeadlines ?? [];
          window.__lwDeadlines = [];
          let cancelled = 0;
          const deadlineFailures = [];
          for (const cancel of deadlines.splice(0)) {
            try { cancel(); cancelled += 1; } catch (error) { deadlineFailures.push(String(error?.message ?? error)); }
          }
          let listenerProblem = null;
          try {
            if (typeof window.__lwNoticeListen === "function" && window.__videoWorker) {
              window.__videoWorker.removeEventListener("message", window.__lwNoticeListen);
            }
            window.__lwNoticeListen = null;
          } catch (error) { listenerProblem = String(error?.message ?? error); }
          return { ran, failures, cancelled, deadlineFailures, listenerProblem };
        })()`);
      } catch (disposalError) {
        if (cleanupProblem === null) {
          cleanupProblem = `the lw pending-wait disposal ask failed: ${disposalError instanceof Error ? disposalError.message : String(disposalError)}`;
        }
        console.log(`f241-lw disposal ask failed: ${disposalError instanceof Error ? disposalError.message : String(disposalError)}`);
      }
      if (disposed !== null && (disposed.failures.length > 0 || disposed.deadlineFailures.length > 0
          || disposed.listenerProblem !== null) && cleanupProblem === null) {
        cleanupProblem = `the lw row's wait, deadline or listener disposal threw: ${JSON.stringify(disposed)}`;
      }
      let cleanup = null;
      try {
        cleanup = await page.evaluate(`(() => {
          const row = window.__lwRow;
          window.__lwRow = null;
          if (row === null || row === undefined) {
            return { hadSource: false, hadWorker: false, closeError: null, terminateError: null };
          }
          let closeError = null;
          if (row.source !== null && row.source !== undefined) {
            try { row.source.close(); } catch (error) { closeError = String(error?.message ?? error); }
          }
          let terminateError = null;
          if (row.worker !== null && row.worker !== undefined) {
            try { row.worker.terminate(); } catch (error) { terminateError = String(error?.message ?? error); }
          }
          return { hadSource: row.source !== null && row.source !== undefined,
            hadWorker: row.worker !== null && row.worker !== undefined, closeError, terminateError };
        })()`);
      } catch (cleanupError) {
        if (cleanupProblem === null) {
          cleanupProblem = `the lw cleanup ask failed: ${cleanupError instanceof Error ? cleanupError.message : String(cleanupError)}`;
        }
        console.log(`f241-lw cleanup ask failed: ${cleanupError instanceof Error ? cleanupError.message : String(cleanupError)}`);
      }
      if (cleanup !== null && (cleanup.closeError !== null || cleanup.terminateError !== null) && cleanupProblem === null) {
        cleanupProblem = `close error ${JSON.stringify(cleanup.closeError)}, terminate error ${JSON.stringify(cleanup.terminateError)}`;
      }
      return cleanupProblem;
    };

    /**
     * ROW1, LW1/2/4: ready copies the actual native readback, one real page
     * turn batches a pair and an invert into one owned transfer of at most
     * two packed commands whose shared final result both callers receive,
     * and the accepted no-frame choice advances one logical revision with
     * the actual native publisher's false and no publication, decode, show
     * or ring event. Partial choices keep the native owner's other field,
     * and one public two-command reset restores 128/256/off. The nondefault
     * ready discriminator stays the earlier CPU fixture's own: this row
     * claims the fresh Chrome default and the same-module equality only.
     */
    await check("LW1/2/4 the presentation getter copies the actual ready readback, one real page turn batches a pair and an invert into one owned transfer of at most two packed commands whose shared result both callers receive, the accepted no-frame choice advances one logical revision with the actual native publisher's false and no publication, decode, show, ring or frame event, partial choices keep the native owner's other field, and one public two-command reset restores 128/256/off", async () => {
      const canvasId = "lwBatch";
      let primaryError = null;
      let cleanupProblem = null;
      try {
        const loaded = await lwOpenSource(canvasId);
        const lwCommandIds = await lwCommandBytes();
        assert.equal(loaded.samples, FRAMES, `the lw source's samples: ${JSON.stringify(loaded)}`);
        assert.equal(loaded.metadata.visibleWidth, 64, `the lw source's visible width: ${JSON.stringify(loaded)}`);
        assert.equal(loaded.shownIndex, null, `the lw source was shown during load: ${JSON.stringify(loaded)}`);
        // LW1: the getter is the ready reply's actual native readback, and
        // it equals the same initialized module's existing copy_state read
        // through the production reader. initializerCalls 1 proves the
        // delegating shim's original initializer ran exactly once.
        assert.deepEqual(loaded.presentation, { centre: 128, width: 256, invert: false },
          `the public getter after load: ${JSON.stringify(loaded)}`);
        const ready = await page.evaluate(`(() => window.__lwReady === null ? null : {
          presentation: window.__lwReady.presentation === null ? null : { ...window.__lwReady.presentation },
          version: window.__lwReady.version })()`);
        assert.deepEqual(ready?.presentation, { centre: 128, width: 256, invert: false },
          `the ready reply's actual native presentation: ${JSON.stringify(ready)}`);
        const readyState = await lwState();
        assert.equal(readyState.initializerCalls, 1, `the lw initializer count: ${JSON.stringify(readyState)}`);
        assert.equal(readyState.voiCenter, 128, `the same module's copy_state centre: ${JSON.stringify(readyState)}`);
        assert.equal(readyState.voiWidth, 256, `the same module's copy_state width: ${JSON.stringify(readyState)}`);
        assert.equal(readyState.invert, false, `the same module's copy_state invert flag: ${JSON.stringify(readyState)}`);
        const openCounts = await lwCounts();
        assert.equal(openCounts.openedLog?.length, 1, `the opened log after load: ${JSON.stringify(openCounts)}`);
        const seedEpoch = openCounts.openedLog[0].epoch;
        assert.equal(typeof seedEpoch, "number", `the opened epoch: ${JSON.stringify(openCounts)}`);
        assert.equal(openCounts.showCalls, 0, `video_show calls after a no-show load: ${JSON.stringify(openCounts)}`);
        assert.equal(openCounts.decodes, 0, `decode submissions after a no-show load: ${JSON.stringify(openCounts)}`);
        // The count baselines this row measures its operations against: the
        // source is never shown, so they start at their load-time values.
        const baseApply = openCounts.applyCalls;
        // The blank physical baseline before any stimulus: no publication
        // ever happened, so the producer index is null and every alpha byte
        // is 0 through the raw witness.
        const beforeWitness = await lwRawWitness(canvasId);
        assert.equal(beforeWitness.snapshot.presentedIndex, null,
          `the blank bitmap's producer index: ${JSON.stringify(beforeWitness.snapshot)}`);
        assert.equal(beforeWitness.dom.zeroAlpha, beforeWitness.dom.total,
          `the untouched bitmap is not fully transparent: ${JSON.stringify(beforeWitness.dom)}`);
        assert.equal(beforeWitness.dom.opaque, 0,
          `the untouched bitmap carries opaque pixels: ${JSON.stringify(beforeWitness.dom)}`);
        // The producer revision baseline comes from a real acknowledged
        // effect: one unchanged public resize at the same 64x64 DPR1, whose
        // presented acknowledgement is waited for through a row-owned
        // bounded listener registered before the stimulus. An unchanged
        // resize republishes nothing, so it answers changed false beside the
        // producer's null index, and no publisher, show or decode runs.
        const resizeAck = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const wait = window.__lwWait(worker, "the unchanged resize acknowledgement timed out", 90_000,
            (data) => data?.type === "presented");
          window.__video.resize(64, 64, 1);
          return await wait;
        })()`);
        assert.equal(resizeAck?.type, "presented", `the resize acknowledgement: ${JSON.stringify(resizeAck)}`);
        assert.equal(resizeAck.changed, false,
          `an unchanged resize claimed a changed bitmap: ${JSON.stringify(resizeAck)}`);
        assert.equal(resizeAck.ok, true, `the unchanged resize was refused: ${JSON.stringify(resizeAck)}`);
        assert.equal(resizeAck.presentedIndex, null,
          `the no-show source's acknowledged index: ${JSON.stringify(resizeAck)}`);
        assert.equal(typeof resizeAck.canvasRevision, "number",
          `the acknowledgement carried no actual revision: ${JSON.stringify(resizeAck)}`);
        const baseRevision = resizeAck.canvasRevision;
        const afterResizeCounts = await lwCounts();
        assert.equal(afterResizeCounts.applyCalls, baseApply,
          `the unchanged resize applied commands: ${JSON.stringify(afterResizeCounts)}`);
        assert.equal(afterResizeCounts.publishCalls, 0,
          `the unchanged resize republished: ${JSON.stringify(afterResizeCounts)}`);
        assert.equal(afterResizeCounts.showCalls, 0,
          `the unchanged resize showed: ${JSON.stringify(afterResizeCounts)}`);
        assert.equal(afterResizeCounts.decodes, 0,
          `the unchanged resize decoded: ${JSON.stringify(afterResizeCounts)}`);
        // LW2: the two choices are issued synchronously inside one page
        // turn, so both join the same frame batch before the shell's own
        // animation-frame flush. No RAF is patched and no flush is forced.
        const batch = await page.evaluate(`(async () => {
          const source = window.__video;
          const first = source.setPresentation({ window: { centre: 85, width: 40 } });
          const second = source.setPresentation({ invert: true });
          const settled = await window.__lwRace(Promise.all([first, second]), 90_000,
            "the presentation batch did not settle within the correctness deadline");
          const posts = window.__lwPosts.filter((post) => post.type === "presentation");
          const describe = (result) => ({ presentation: { ...result.presentation },
            presentedIndex: result.presentedIndex,
            error: result.error === undefined ? null : { code: result.error.code, message: result.error.message } });
          return { posts, one: describe(settled[0]), two: describe(settled[1]),
            sameObject: settled[0] === settled[1] };
        })()`);
        assert.equal(batch.posts.length, 1,
          `the page turn did not produce exactly one presentation request: ${JSON.stringify(batch.posts)}`);
        assert.equal(batch.posts[0].epoch, seedEpoch,
          `the batch was not issued under the accepted epoch: ${JSON.stringify(batch.posts)}`);
        assert.deepEqual(batch.posts[0].commands, [
          { kind: lwCommandIds.setWindow, viewport: lwCommandIds.sessionViewport, len: 17,
            centre: 85, width: 40, functionByte: lwCommandIds.linear },
          { kind: lwCommandIds.setInvert, viewport: lwCommandIds.sessionViewport, len: 1,
            invertByte: lwCommandIds.inverse },
        ], `the batch's packed commands: ${JSON.stringify(batch.posts[0].commands)}`);
        assert.equal(batch.posts[0].transferLength, 1,
          `the batch's transfer list: ${JSON.stringify(batch.posts[0])}`);
        assert.equal(batch.posts[0].transferIsOwnCommands, true,
          `the transfer did not detach exactly the batch's own buffer: ${JSON.stringify(batch.posts[0])}`);
        assert.deepEqual(batch.one, { presentation: { centre: 85, width: 40, invert: true },
          presentedIndex: null, error: null },
          `the first caller's final result: ${JSON.stringify(batch.one)}`);
        assert.deepEqual(batch.two, { presentation: { centre: 85, width: 40, invert: true },
          presentedIndex: null, error: null },
          `the second caller's final result: ${JSON.stringify(batch.two)}`);
        assert.equal(batch.sameObject, true,
          `the callers did not share the one final batch result: ${JSON.stringify(batch)}`);
        // The settled notice: the apply succeeded, the actual native
        // publisher returned false, so the accepted choice is one logical
        // revision with a null index and no drained ring.
        const settledOne = await page.evaluate(`(() => window.__lwSettled.at(-1) ?? null)()`);
        assert.equal(settledOne?.ok, true, `the batch's settled reply: ${JSON.stringify(settledOne)}`);
        assert.deepEqual(settledOne.presentation, { centre: 85, width: 40, invert: true },
          `the settled reply's native readback: ${JSON.stringify(settledOne)}`);
        assert.equal(settledOne.observedIndex, null,
          `the no-frame batch claimed an index: ${JSON.stringify(settledOne)}`);
        assert.equal(settledOne.eventsBytes, null,
          `the no-frame batch drained a ring: ${JSON.stringify(settledOne)}`);
        assert.equal(typeof settledOne.observedRevision, "number",
          `the settled reply carried no actual effect revision: ${JSON.stringify(settledOne)}`);
        assert.equal(settledOne.observedRevision, baseRevision + 1,
          `the accepted no-frame choice did not advance exactly one logical revision: ${JSON.stringify(settledOne)}`);
        assert.deepEqual(settledOne.error, null, `the batch named an error: ${JSON.stringify(settledOne)}`);
        // The actual apply count succeeded, and the actual publisher's
        // outcome was the explicit false, counted separately from the
        // untouched show and decode counters.
        const batchCounts = await lwCounts();
        assert.equal(batchCounts.applyCalls, baseApply + 1, `the apply call count: ${JSON.stringify(batchCounts)}`);
        assert.equal(batchCounts.applyLast, 2, `the actual applied command count: ${JSON.stringify(batchCounts)}`);
        assert.equal(batchCounts.applyThrew, 0, `the apply throw count: ${JSON.stringify(batchCounts)}`);
        assert.equal(batchCounts.publishCalls, 1, `the publish call count: ${JSON.stringify(batchCounts)}`);
        assert.deepEqual(batchCounts.publishOutcomes, ["false"],
          `the actual publisher outcomes: ${JSON.stringify(batchCounts.publishOutcomes)}`);
        assert.equal(batchCounts.showCalls, 0, `video_show calls after the choice: ${JSON.stringify(batchCounts)}`);
        assert.equal(batchCounts.decodes, 0, `decode submissions after the choice: ${JSON.stringify(batchCounts)}`);
        const batchFrames = await page.evaluate(`(() => window.__lwEvents.slice())()`);
        assert.deepEqual(batchFrames, [], `the choice invented a frame callback: ${JSON.stringify(batchFrames)}`);
        const batchRing = await page.evaluate(`(() => window.__lwRing.slice())()`);
        assert.deepEqual(batchRing, [], `the choice invented a ring event: ${JSON.stringify(batchRing)}`);
        const batchErrors = await page.evaluate(`(() => window.__lwErrors.slice())()`);
        assert.deepEqual(batchErrors, [], `the accepted choice emitted a local error: ${JSON.stringify(batchErrors)}`);
        // The physical bitmap stayed the all-alpha0 blank: a logical
        // invalidation painted nothing.
        const afterBatchWitness = await lwRawWitness(canvasId);
        assert.equal(afterBatchWitness.snapshot.presentedIndex, null,
          `the unpainted bitmap's producer index: ${JSON.stringify(afterBatchWitness.snapshot)}`);
        assert.equal(afterBatchWitness.snapshot.canvasRevision, baseRevision + 1,
          `the producer revision did not advance once: ${JSON.stringify(afterBatchWitness.snapshot)}`);
        assert.equal(afterBatchWitness.dom.zeroAlpha, afterBatchWitness.dom.total,
          `the accepted choice painted the blank bitmap: ${JSON.stringify(afterBatchWitness.dom)}`);
        assert.equal(afterBatchWitness.dom.opaque, 0,
          `the accepted choice left opaque pixels: ${JSON.stringify(afterBatchWitness.dom)}`);
        // LW2's partial rules with a distinct pair, so each preserved field
        // can only come from the native owner: a pair-only choice carries
        // exactly one command and keeps the native invert, and an
        // invert-only choice keeps the native pair.
        const pairOnly = await page.evaluate(`(async () => {
          const result = await window.__lwRace(
            window.__video.setPresentation({ window: { centre: 100, width: 50 } }), 90_000,
            "the pair-only choice did not settle within the correctness deadline");
          const posts = window.__lwPosts.filter((post) => post.type === "presentation");
          return { postCount: posts.length, last: posts.at(-1),
            presentation: { ...result.presentation }, presentedIndex: result.presentedIndex,
            error: result.error === undefined ? null : { code: result.error.code, message: result.error.message } };
        })()`);
        assert.equal(pairOnly.postCount, 2, `the pair-only choice did not post once more: ${JSON.stringify(pairOnly)}`);
        assert.deepEqual(pairOnly.last.commands, [
          { kind: lwCommandIds.setWindow, viewport: lwCommandIds.sessionViewport, len: 17,
            centre: 100, width: 50, functionByte: lwCommandIds.linear },
        ], `the pair-only batch's packed commands: ${JSON.stringify(pairOnly.last.commands)}`);
        assert.equal(pairOnly.last.transferIsOwnCommands, true,
          `the pair-only transfer did not detach exactly the batch's own buffer: ${JSON.stringify(pairOnly.last)}`);
        assert.deepEqual(pairOnly.presentation, { centre: 100, width: 50, invert: true },
          `the pair-only choice did not keep the native invert: ${JSON.stringify(pairOnly)}`);
        assert.equal(pairOnly.presentedIndex, null, `the pair-only choice claimed an index: ${JSON.stringify(pairOnly)}`);
        const pairState = await lwState();
        assert.equal(pairState.voiCenter, 100, `the native centre after the pair-only choice: ${JSON.stringify(pairState)}`);
        assert.equal(pairState.voiWidth, 50, `the native width after the pair-only choice: ${JSON.stringify(pairState)}`);
        assert.equal(pairState.invert, true, `the native invert after the pair-only choice: ${JSON.stringify(pairState)}`);
        const invertOnly = await page.evaluate(`(async () => {
          const result = await window.__lwRace(
            window.__video.setPresentation({ invert: false }), 90_000,
            "the invert-only choice did not settle within the correctness deadline");
          const posts = window.__lwPosts.filter((post) => post.type === "presentation");
          return { postCount: posts.length, last: posts.at(-1),
            presentation: { ...result.presentation }, presentedIndex: result.presentedIndex,
            error: result.error === undefined ? null : { code: result.error.code, message: result.error.message } };
        })()`);
        assert.equal(invertOnly.postCount, 3, `the invert-only choice did not post once more: ${JSON.stringify(invertOnly)}`);
        assert.deepEqual(invertOnly.last.commands, [
          { kind: lwCommandIds.setInvert, viewport: lwCommandIds.sessionViewport, len: 1,
            invertByte: lwCommandIds.identity },
        ], `the invert-only batch's packed commands: ${JSON.stringify(invertOnly.last.commands)}`);
        assert.deepEqual(invertOnly.presentation, { centre: 100, width: 50, invert: false },
          `the invert-only choice did not keep the native pair: ${JSON.stringify(invertOnly)}`);
        assert.equal(invertOnly.presentedIndex, null, `the invert-only choice claimed an index: ${JSON.stringify(invertOnly)}`);
        const invertState = await lwState();
        assert.equal(invertState.voiCenter, 100, `the native centre after the invert-only choice: ${JSON.stringify(invertState)}`);
        assert.equal(invertState.voiWidth, 50, `the native width after the invert-only choice: ${JSON.stringify(invertState)}`);
        assert.equal(invertState.invert, false, `the native invert after the invert-only choice: ${JSON.stringify(invertState)}`);
        // The public reset is one call carrying both fields, so the posted
        // batch is one two-command reset.
        const reset = await page.evaluate(`(async () => {
          const result = await window.__lwRace(
            window.__video.setPresentation({ window: { centre: 128, width: 256 }, invert: false }), 90_000,
            "the reset choice did not settle within the correctness deadline");
          const posts = window.__lwPosts.filter((post) => post.type === "presentation");
          return { postCount: posts.length, last: posts.at(-1),
            presentation: { ...result.presentation }, presentedIndex: result.presentedIndex,
            error: result.error === undefined ? null : { code: result.error.code, message: result.error.message } };
        })()`);
        assert.equal(reset.postCount, 4, `the reset did not post once more: ${JSON.stringify(reset)}`);
        assert.deepEqual(reset.last.commands, [
          { kind: lwCommandIds.setWindow, viewport: lwCommandIds.sessionViewport, len: 17,
            centre: 128, width: 256, functionByte: lwCommandIds.linear },
          { kind: lwCommandIds.setInvert, viewport: lwCommandIds.sessionViewport, len: 1,
            invertByte: lwCommandIds.identity },
        ], `the reset batch's packed commands: ${JSON.stringify(reset.last.commands)}`);
        assert.deepEqual(reset.presentation, { centre: 128, width: 256, invert: false },
          `the reset's final result: ${JSON.stringify(reset)}`);
        const resetState = await lwState();
        assert.equal(resetState.voiCenter, 128, `the native centre after the reset: ${JSON.stringify(resetState)}`);
        assert.equal(resetState.voiWidth, 256, `the native width after the reset: ${JSON.stringify(resetState)}`);
        assert.equal(resetState.invert, false, `the native invert after the reset: ${JSON.stringify(resetState)}`);
        // Every accepted choice on this shown-nothing source is one logical
        // revision with the publisher's explicit false and a null index: one
        // more apply per posted batch, four in total beside the baseline.
        const endCounts = await lwCounts();
        assert.equal(endCounts.applyCalls, baseApply + 4, `the total apply count: ${JSON.stringify(endCounts)}`);
        assert.equal(endCounts.applyThrew, 0, `the total apply throw count: ${JSON.stringify(endCounts)}`);
        assert.deepEqual(endCounts.publishOutcomes, ["false", "false", "false", "false"],
          `the total publisher outcomes: ${JSON.stringify(endCounts.publishOutcomes)}`);
        assert.equal(endCounts.showCalls, 0, `a video_show call occurred: ${JSON.stringify(endCounts)}`);
        assert.equal(endCounts.decodes, 0, `a decoder submission occurred: ${JSON.stringify(endCounts)}`);
        const endSettled = await page.evaluate(`(() => window.__lwSettled.slice())()`);
        assert.equal(endSettled.length, 4, `the settled notices: ${JSON.stringify(endSettled.map((s) => s.id))}`);
        for (const [at, notice] of endSettled.entries()) {
          assert.equal(notice.ok, true, `settled notice ${at} was refused: ${JSON.stringify(notice)}`);
          assert.equal(notice.observedIndex, null, `settled notice ${at} claimed an index: ${JSON.stringify(notice)}`);
          assert.equal(notice.eventsBytes, null, `settled notice ${at} drained a ring: ${JSON.stringify(notice)}`);
          assert.equal(notice.observedRevision, baseRevision + at + 1,
            `settled notice ${at}'s revision: ${JSON.stringify(notice)}`);
        }
        const endWitness = await lwRawWitness(canvasId);
        assert.equal(endWitness.dom.zeroAlpha, endWitness.dom.total,
          `the bitmap is not the all-alpha0 blank at the end: ${JSON.stringify(endWitness.dom)}`);
        assert.equal(endWitness.dom.opaque, 0,
          `the bitmap carries opaque pixels at the end: ${JSON.stringify(endWitness.dom)}`);
        const endFrames = await page.evaluate(`(() => window.__lwEvents.slice())()`);
        assert.deepEqual(endFrames, [], `a frame callback was invented: ${JSON.stringify(endFrames)}`);
        const endRing = await page.evaluate(`(() => window.__lwRing.slice())()`);
        assert.deepEqual(endRing, [], `a ring event was invented: ${JSON.stringify(endRing)}`);
        const endBatches = await page.evaluate(`(() => window.__lwBatches.slice())()`);
        assert.deepEqual(endBatches, [], `a no-frame choice decoded a ring batch: ${JSON.stringify(endBatches)}`);
        const endErrors = await page.evaluate(`(() => window.__lwErrors.slice())()`);
        assert.deepEqual(endErrors, [], `a local error was emitted: ${JSON.stringify(endErrors)}`);
      } catch (error) {
        primaryError = error;
      } finally {
        cleanupProblem = await lwRowCleanup();
      }
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-lw cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    });

    /**
     * ROW2, LW5: the qualified frame1 publication reads the independent
     * byte oracle's exact values at the known device points through the
     * untouched identity view, and the public window, invert and reset
     * choices repaint the same retained frame through the actual native
     * publisher with the exact bytes 131, 124 and 85, the actual native
     * readback agreeing with the public snapshot, the selection and source
     * unchanged, and zero additional show or decode. The points bind to
     * THAT qualified canvas/publication/hash and the fixed 64x64 DPR1
     * geometry; the embedded marker reader is not used after a nonidentity
     * window; and the executed matrix against the oracle is the conversion
     * route's qualification, never a native query or a new tolerance.
     */
    await check("LW5 the qualified frame1 publication reads the oracle bytes 85 and 0 at the known device points through the untouched identity view, and the public window, invert and reset choices repaint the same retained frame through the actual native publisher with the exact oracle bytes 131, 124 and 85, the actual native readback agreeing with the public snapshot, with the selection and source unchanged and zero additional show or decode", async () => {
      const canvasId = "lwPixels";
      let primaryError = null;
      let cleanupProblem = null;
      try {
        const loaded = await lwOpenSource(canvasId);
        const lwCommandIds = await lwCommandBytes();
        assert.equal(loaded.samples, FRAMES, `the lw source's samples: ${JSON.stringify(loaded)}`);
        // The declaration inputs the existing partial-range route qualified:
        // the open request's own uid and bitsStored beside the stream's
        // metadata, recorded facts only, never a native query alias.
        const openPosts = await page.evaluate(`(() => window.__lwPosts.filter((post) => post.type === "open").slice())()`);
        assert.equal(openPosts.length, 1, `the open posts: ${JSON.stringify(openPosts)}`);
        assert.equal(openPosts[0].uid, STREAM_UID, `the open's declared uid: ${JSON.stringify(openPosts)}`);
        assert.equal(openPosts[0].bitsStored, 8, `the open's declared bits stored: ${JSON.stringify(openPosts)}`);
        assert.equal(loaded.metadata.container, "mp4", `the stream's container: ${JSON.stringify(loaded.metadata)}`);
        assert.equal(loaded.metadata.visibleWidth, 64, `the stream's visible width: ${JSON.stringify(loaded.metadata)}`);
        assert.equal(loaded.metadata.visibleHeight, 64, `the stream's visible height: ${JSON.stringify(loaded.metadata)}`);
        // The accepted source's actual colour declaration, retained beside
        // the container facts: the identity RAWH264 fixture is generated
        // with no colour arguments, so the accepted native metadata's
        // colour is exactly null, with no code_point_source or
        // range_source to name. That absent declaration is the fixed
        // fixture contract, and it is what selects the route's documented
        // fallback, PS3.3's partial-601 equations, for the conversion the
        // oracle bytes below read. The exact physical bytes stay the
        // separate discriminator, never a substitute for this context
        // check, and no permissive list of acceptable values stands in for
        // the fixture's own declaration.
        assert.equal(loaded.metadata.colour, null,
          `the identity stream's colour declaration: ${JSON.stringify(loaded.metadata)}`);
        // The seed show: actual frame1 publishes, its posted request rides
        // the accepted epoch, and the publication witness qualifies the
        // producer index and revision, the worker/DOM extent, hash and
        // opacity, BEFORE any pixel read.
        const seedShow = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(1);
          const request = window.__lwPosts.filter((post) => post.type === "show").at(-1) ?? null;
          await window.__lwRace(promise, 90_000,
            "the seed show did not settle within the correctness deadline");
          return { shownIndex: window.__video.shownIndex, request };
        })()`);
        assert.equal(seedShow.shownIndex, 1, `the seed show settled on ${JSON.stringify(seedShow)}`);
        assert.ok(seedShow.request?.type === "show" && seedShow.request.index === 1,
          `the seed show's posted request: ${JSON.stringify(seedShow.request)}`);
        const seedCounts = await lwCounts();
        assert.equal(seedCounts.openedLog?.length, 1, `the opened log: ${JSON.stringify(seedCounts.openedLog)}`);
        const seedEpoch = seedCounts.openedLog[0].epoch;
        assert.equal(seedShow.request.epoch, seedEpoch,
          `the seed show was not issued under the accepted epoch: ${JSON.stringify(seedShow.request)}`);
        const seedWitness = await waveWitness(canvasId, 1, null);
        assert.equal(seedWitness.snapshot.width, GOLD.pattern.size,
          `the seed publication's worker extent width: ${JSON.stringify(seedWitness.snapshot)}`);
        assert.equal(seedWitness.snapshot.height, GOLD.pattern.size,
          `the seed publication's worker extent height: ${JSON.stringify(seedWitness.snapshot)}`);
        assert.equal(seedWitness.dom.opaque, seedWitness.dom.total,
          `the seed publication is not fully opaque: ${JSON.stringify(seedWitness.dom)}`);
        const seedRevision = seedWitness.snapshot.canvasRevision;
        assert.equal(typeof seedRevision, "number", `the seed's producer revision: ${JSON.stringify(seedWitness.snapshot)}`);
        // The delegation baselines the rest of the row measures against:
        // one delegated show, real decode submissions, and the seed's own
        // actual publisher true.
        assert.equal(seedCounts.showCalls, 1, `the seed's delegated show count: ${JSON.stringify(seedCounts)}`);
        assert.ok(seedCounts.decodes > 0, `the seed's decode submissions: ${JSON.stringify(seedCounts)}`);
        assert.deepEqual(seedCounts.publishOutcomes, ["true"],
          `the seed's publisher outcomes: ${JSON.stringify(seedCounts.publishOutcomes)}`);
        // The seed's own count baseline: its legitimate select step applied
        // the 0..1 Scroll through the same session sink, so the row measures
        // every later choice against this value, never an absolute zero.
        const seedApply = seedCounts.applyCalls;
        // The native owner and the public getter agree on the fresh
        // module's default, with the session's selection on frame1.
        const seedState = await lwState();
        assert.equal(seedState.voiCenter, 128, `the seed's native centre: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.voiWidth, 256, `the seed's native width: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.invert, false, `the seed's native invert flag: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.selection, 1, `the seed's native selection: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.numSlices, 60, `the seed's native slice count: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.initializerCalls, 1, `the initializer count: ${JSON.stringify(seedState)}`);
        // The baseline bytes at the fixture oracle's own points, bound to
        // the qualified publication's hash: Y89's centred block reads 85
        // and the Y16 block reads 0 through the untouched identity view.
        const baseline = await lwReadPoints(canvasId, seedWitness.dom.hash,
          [{ x: 56, y: 24 }, { x: 40, y: 24 }]);
        assert.equal(baseline.matches, true,
          `the baseline read is not bound to the qualified publication: ${JSON.stringify({ hash: baseline.hash, qualified: seedWitness.dom.hash })}`);
        assert.equal(baseline.width, GOLD.pattern.size, `the baseline extent width: ${JSON.stringify(baseline)}`);
        assert.equal(baseline.height, GOLD.pattern.size, `the baseline extent height: ${JSON.stringify(baseline)}`);
        assert.deepEqual(baseline.reads[0], { x: 56, y: 24, r: 85, g: 85, b: 85, a: 255 },
          `the baseline byte at the Y89 block: ${JSON.stringify(baseline.reads[0])}`);
        assert.deepEqual(baseline.reads[1], { x: 40, y: 24, r: 0, g: 0, b: 0, a: 255 },
          `the baseline byte at the Y16 block: ${JSON.stringify(baseline.reads[1])}`);
        // The per-choice named-batch baseline: the seed show's own drained
        // records are the prior history every later choice must preserve as
        // a strict prefix, and that history alone can never satisfy a
        // choice's own delivery.
        let ringHistory = await page.evaluate(`(() => window.__lwRing.slice())()`);
        // The public window choice: one posted request, one packed command,
        // one owned transfer, the actual publisher's true, the revision
        // advanced once for the logical invalidation and once for the
        // completed repaint, and the real named ring drained once.
        const windowChoice = await page.evaluate(`(async () => {
          const result = await window.__lwRace(
            window.__video.setPresentation({ window: { centre: 85, width: 40 } }), 90_000,
            "the window choice did not settle within the correctness deadline");
          const posts = window.__lwPosts.filter((post) => post.type === "presentation");
          return { postCount: posts.length, last: posts.at(-1),
            presentation: { ...result.presentation }, presentedIndex: result.presentedIndex,
            error: result.error === undefined ? null : { code: result.error.code, message: result.error.message } };
        })()`);
        assert.equal(windowChoice.postCount, 1,
          `the window choice did not post exactly one request: ${JSON.stringify(windowChoice.postCount)}`);
        assert.deepEqual(windowChoice.last.commands, [
          { kind: lwCommandIds.setWindow, viewport: lwCommandIds.sessionViewport, len: 17,
            centre: 85, width: 40, functionByte: lwCommandIds.linear },
        ], `the window choice's packed commands: ${JSON.stringify(windowChoice.last.commands)}`);
        assert.equal(windowChoice.last.transferIsOwnCommands, true,
          `the window choice's transfer did not detach exactly the batch's own buffer: ${JSON.stringify(windowChoice.last)}`);
        assert.deepEqual(windowChoice.presentation, { centre: 85, width: 40, invert: false },
          `the window choice's final result: ${JSON.stringify(windowChoice)}`);
        assert.equal(windowChoice.presentedIndex, 1,
          `the window choice's claimable index: ${JSON.stringify(windowChoice)}`);
        assert.equal(windowChoice.error, null, `the window choice named an error: ${JSON.stringify(windowChoice)}`);
        const windowSettled = await page.evaluate(`(() => window.__lwSettled.at(-1) ?? null)()`);
        assert.equal(windowSettled?.ok, true, `the window choice's settled reply: ${JSON.stringify(windowSettled)}`);
        assert.ok(windowSettled.eventsBytes > 0,
          `the repaint did not drain the real ring: ${JSON.stringify(windowSettled)}`);
        assert.equal(windowSettled.observedRevision, seedRevision + 2,
          `the repaint did not advance the revision twice for invalidation and paint: ${JSON.stringify(windowSettled)}`);
        assert.equal(windowSettled.observedIndex, 1,
          `the repaint's settled index: ${JSON.stringify(windowSettled)}`);
        // The actual native readback agrees with the public snapshot, and
        // the delegation counters prove the route: one more actual publisher
        // true, and zero additional show or decode.
        const windowState = await lwState();
        assert.equal(windowState.voiCenter, 85, `the native centre after the choice: ${JSON.stringify(windowState)}`);
        assert.equal(windowState.voiWidth, 40, `the native width after the choice: ${JSON.stringify(windowState)}`);
        assert.equal(windowState.invert, false, `the native invert flag after the choice: ${JSON.stringify(windowState)}`);
        const windowGetter = await page.evaluate(`(() => ({ ...window.__video.presentation }))()`);
        assert.deepEqual(windowGetter, { centre: 85, width: 40, invert: false },
          `the public getter after the choice: ${JSON.stringify(windowGetter)}`);
        const windowCounts = await lwCounts();
        assert.equal(windowCounts.applyCalls, seedApply + 1, `the apply count after the choice: ${JSON.stringify(windowCounts)}`);
        assert.equal(windowCounts.applyLast, 1, `the applied command count: ${JSON.stringify(windowCounts)}`);
        assert.deepEqual(windowCounts.publishOutcomes, ["true", "true"],
          `the publisher outcomes after the choice: ${JSON.stringify(windowCounts.publishOutcomes)}`);
        assert.equal(windowCounts.showCalls, 1,
          `the choice delegated a video_show: ${JSON.stringify(windowCounts)}`);
        assert.equal(windowCounts.decodes, seedCounts.decodes,
          `the choice submitted a decode: ${JSON.stringify(windowCounts)}`);
        const windowPosts = await page.evaluate(`(() => window.__lwPosts.filter((post) => post.type === "show").length)()`);
        assert.equal(windowPosts, 1, `the choice posted a show: ${JSON.stringify(windowPosts)}`);
        // The named ring facts arrived once through the real drained bytes,
        // and the choice invented no frame callback.
        const windowRing = await page.evaluate(`(() => window.__lwRing.slice())()`);
        assert.ok(windowRing.length > 0,
          `the repaint's named ring facts did not arrive: ${JSON.stringify(windowRing)}`);
        const windowFrames = await page.evaluate(`(() => window.__lwEvents.slice())()`);
        assert.deepEqual(windowFrames, [1],
          `the choice invented a frame callback: ${JSON.stringify(windowFrames)}`);
        const windowErrors = await page.evaluate(`(() => window.__lwErrors.slice())()`);
        assert.deepEqual(windowErrors, [], `the choice emitted a local error: ${JSON.stringify(windowErrors)}`);
        // The repainted publication is requalified and the exact byte 131 is
        // read at the first point, bound to THAT publication's hash.
        const windowWitness = await waveWitness(canvasId, 1, seedRevision);
        const windowPixels = await lwReadPoints(canvasId, windowWitness.dom.hash, [{ x: 56, y: 24 }]);
        assert.equal(windowWitness.snapshot.presentedIndex, 1,
          `the repainted publication's producer index: ${JSON.stringify(windowWitness.snapshot)}`);
        assert.deepEqual(windowPixels.reads[0], { x: 56, y: 24, r: 131, g: 131, b: 131, a: 255 },
          `the windowed byte at the first point: ${JSON.stringify(windowPixels.reads[0])}`);
        // The narrow binding negative at this one post-window selected
        // read: a deliberately wrong expected hash must fail the helper's
        // own binding precondition, while the native producer, the source
        // and the qualified pixels stay exactly as the publication left
        // them. No recovery publication and no relaxed bytes obtain a
        // match.
        await assert.rejects(
          lwReadPoints(canvasId, "f".repeat(64), [{ x: 56, y: 24 }]),
          (error) => String(error?.message ?? error).includes("not bound to its qualified publication"),
          "the wrong-expected-hash read did not fail the binding precondition");
        const windowPixelsAgain = await lwReadPoints(canvasId, windowWitness.dom.hash, [{ x: 56, y: 24 }]);
        assert.deepEqual(windowPixelsAgain.reads[0], { x: 56, y: 24, r: 131, g: 131, b: 131, a: 255 },
          `the refused read disturbed the qualified publication: ${JSON.stringify(windowPixelsAgain.reads[0])}`);
        assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), 1,
          `the refused read moved the source`);
        // The window choice's own original batch, selected by its own
        // requestId, delivered publicly exactly once beside the seed's
        // prior history.
        ringHistory = await lwRequireBatch(ringHistory, windowSettled.requestId, "the window choice");
        // The invert choice: one packed command, the actual publisher true,
        // revision +2 again, ring drained once, and the exact byte 124.
        const invertChoice = await page.evaluate(`(async () => {
          const result = await window.__lwRace(
            window.__video.setPresentation({ invert: true }), 90_000,
            "the invert choice did not settle within the correctness deadline");
          const posts = window.__lwPosts.filter((post) => post.type === "presentation");
          return { postCount: posts.length, last: posts.at(-1),
            presentation: { ...result.presentation }, presentedIndex: result.presentedIndex,
            error: result.error === undefined ? null : { code: result.error.code, message: result.error.message } };
        })()`);
        assert.equal(invertChoice.postCount, 2,
          `the invert choice did not post once more: ${JSON.stringify(invertChoice.postCount)}`);
        assert.deepEqual(invertChoice.last.commands, [
          { kind: lwCommandIds.setInvert, viewport: lwCommandIds.sessionViewport, len: 1,
            invertByte: lwCommandIds.inverse },
        ], `the invert choice's packed commands: ${JSON.stringify(invertChoice.last.commands)}`);
        assert.deepEqual(invertChoice.presentation, { centre: 85, width: 40, invert: true },
          `the invert choice's final result: ${JSON.stringify(invertChoice)}`);
        assert.equal(invertChoice.presentedIndex, 1,
          `the invert choice's claimable index: ${JSON.stringify(invertChoice)}`);
        const invertSettled = await page.evaluate(`(() => window.__lwSettled.at(-1) ?? null)()`);
        assert.equal(invertSettled?.ok, true, `the invert choice's settled reply: ${JSON.stringify(invertSettled)}`);
        assert.ok(invertSettled.eventsBytes > 0,
          `the invert repaint did not drain the real ring: ${JSON.stringify(invertSettled)}`);
        assert.equal(invertSettled.observedRevision, seedRevision + 4,
          `the invert repaint did not advance the revision twice: ${JSON.stringify(invertSettled)}`);
        ringHistory = await lwRequireBatch(ringHistory, invertSettled.requestId, "the invert choice");
        const invertState = await lwState();
        assert.equal(invertState.voiCenter, 85, `the native centre after the invert: ${JSON.stringify(invertState)}`);
        assert.equal(invertState.voiWidth, 40, `the native width after the invert: ${JSON.stringify(invertState)}`);
        assert.equal(invertState.invert, true, `the native invert flag after the invert: ${JSON.stringify(invertState)}`);
        const invertGetter = await page.evaluate(`(() => ({ ...window.__video.presentation }))()`);
        assert.deepEqual(invertGetter, { centre: 85, width: 40, invert: true },
          `the public getter after the invert: ${JSON.stringify(invertGetter)}`);
        const invertCounts = await lwCounts();
        assert.deepEqual(invertCounts.publishOutcomes, ["true", "true", "true"],
          `the publisher outcomes after the invert: ${JSON.stringify(invertCounts.publishOutcomes)}`);
        assert.equal(invertCounts.showCalls, 1,
          `the invert choice delegated a video_show: ${JSON.stringify(invertCounts)}`);
        assert.equal(invertCounts.decodes, seedCounts.decodes,
          `the invert choice submitted a decode: ${JSON.stringify(invertCounts)}`);
        const invertWitness = await waveWitness(canvasId, 1, seedRevision + 2);
        const invertPixels = await lwReadPoints(canvasId, invertWitness.dom.hash, [{ x: 56, y: 24 }]);
        assert.deepEqual(invertPixels.reads[0], { x: 56, y: 24, r: 124, g: 124, b: 124, a: 255 },
          `the inverted byte at the first point: ${JSON.stringify(invertPixels.reads[0])}`);
        const invertFrames = await page.evaluate(`(() => window.__lwEvents.slice())()`);
        assert.deepEqual(invertFrames, [1],
          `the invert choice invented a frame callback: ${JSON.stringify(invertFrames)}`);
        // The public reset is one call carrying both fields: one two-command
        // batch, revision +2 again, and the exact baseline byte restored.
        const resetChoice = await page.evaluate(`(async () => {
          const result = await window.__lwRace(
            window.__video.setPresentation({ window: { centre: 128, width: 256 }, invert: false }), 90_000,
            "the reset choice did not settle within the correctness deadline");
          const posts = window.__lwPosts.filter((post) => post.type === "presentation");
          return { postCount: posts.length, last: posts.at(-1),
            presentation: { ...result.presentation }, presentedIndex: result.presentedIndex,
            error: result.error === undefined ? null : { code: result.error.code, message: result.error.message } };
        })()`);
        assert.equal(resetChoice.postCount, 3,
          `the reset did not post once more: ${JSON.stringify(resetChoice.postCount)}`);
        assert.deepEqual(resetChoice.last.commands, [
          { kind: lwCommandIds.setWindow, viewport: lwCommandIds.sessionViewport, len: 17,
            centre: 128, width: 256, functionByte: lwCommandIds.linear },
          { kind: lwCommandIds.setInvert, viewport: lwCommandIds.sessionViewport, len: 1,
            invertByte: lwCommandIds.identity },
        ], `the reset batch's packed commands: ${JSON.stringify(resetChoice.last.commands)}`);
        assert.deepEqual(resetChoice.presentation, { centre: 128, width: 256, invert: false },
          `the reset's final result: ${JSON.stringify(resetChoice)}`);
        assert.equal(resetChoice.presentedIndex, 1,
          `the reset's claimable index: ${JSON.stringify(resetChoice)}`);
        const resetSettled = await page.evaluate(`(() => window.__lwSettled.at(-1) ?? null)()`);
        assert.equal(resetSettled?.ok, true, `the reset choice's settled reply: ${JSON.stringify(resetSettled)}`);
        await lwRequireBatch(ringHistory, resetSettled.requestId, "the reset choice");
        const resetState = await lwState();
        assert.equal(resetState.voiCenter, 128, `the native centre after the reset: ${JSON.stringify(resetState)}`);
        assert.equal(resetState.voiWidth, 256, `the native width after the reset: ${JSON.stringify(resetState)}`);
        assert.equal(resetState.invert, false, `the native invert flag after the reset: ${JSON.stringify(resetState)}`);
        const resetWitness = await waveWitness(canvasId, 1, seedRevision + 4);
        const resetPixels = await lwReadPoints(canvasId, resetWitness.dom.hash, [{ x: 56, y: 24 }]);
        assert.deepEqual(resetPixels.reads[0], { x: 56, y: 24, r: 85, g: 85, b: 85, a: 255 },
          `the reset byte at the first point: ${JSON.stringify(resetPixels.reads[0])}`);
        // The source and its selection never moved: one show post, one
        // delegated show, the seed's own decode submissions, one frame
        // callback, and three real settled replies in total.
        const endCounts = await lwCounts();
        assert.equal(endCounts.showCalls, 1, `a video_show call was added: ${JSON.stringify(endCounts)}`);
        assert.equal(endCounts.decodes, seedCounts.decodes,
          `a decoder submission was added: ${JSON.stringify(endCounts)}`);
        const endShowPosts = await page.evaluate(`(() => window.__lwPosts.filter((post) => post.type === "show").length)()`);
        assert.equal(endShowPosts, 1, `a show post was added: ${JSON.stringify(endShowPosts)}`);
        assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), 1,
          `the shown index moved`);
        const endSettled = await page.evaluate(`(() => window.__lwSettled.slice())()`);
        assert.equal(endSettled.length, 3, `the settled notices: ${JSON.stringify(endSettled.length)}`);
        for (const notice of endSettled) {
          assert.equal(notice.ok, true, `a settled notice was refused: ${JSON.stringify(notice)}`);
          assert.equal(notice.observedIndex, 1, `a settled notice's index: ${JSON.stringify(notice)}`);
          assert.ok(notice.eventsBytes > 0, `a settled notice's drained ring: ${JSON.stringify(notice)}`);
        }
        const endFrames = await page.evaluate(`(() => window.__lwEvents.slice())()`);
        assert.deepEqual(endFrames, [1], `a frame callback was invented: ${JSON.stringify(endFrames)}`);
        const endErrors = await page.evaluate(`(() => window.__lwErrors.slice())()`);
        assert.deepEqual(endErrors, [], `a local error was emitted: ${JSON.stringify(endErrors)}`);
      } catch (error) {
        primaryError = error;
      } finally {
        cleanupProblem = await lwRowCleanup();
      }
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-lw cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    });

    /**
     * ROW3, LW7: a real pre-write blit throw leaves the accepted window
     * choice accepted but unpainted with a null index and the owned error
     * once beside unchanged physical bytes, and the same-index retry posts
     * through the invalidated duplicate fast path, delegates exactly one
     * native show with zero additional decoder submissions, and publishes
     * the exact byte 131 from the accepted owner. The raw physical witness
     * carries the failure state because the positive association is
     * deliberately null. The planted branch is proved by the wrapper's own
     * lexical planted flag and exact call delta beside the normalized
     * native sentence, never by the normalized sentence alone. This is the
     * pre-write preservation only, never a universal rollback claim.
     */
    await check("LW7 a real pre-write blit throw leaves the accepted window choice accepted but unpainted with a null index and the owned error once beside unchanged physical bytes, and the same-index retry posts through the invalidated duplicate fast path, delegates exactly one native show with zero additional decoder submissions and publishes the exact byte 131 from the accepted owner", async () => {
      const canvasId = "lwRetry";
      let primaryError = null;
      let cleanupProblem = null;
      try {
        const loaded = await lwOpenSource(canvasId);
        const lwCommandIds = await lwCommandBytes();
        assert.equal(loaded.samples, FRAMES, `the lw source's samples: ${JSON.stringify(loaded)}`);
        // The same fixed fixture colour contract the LW5 oracle row
        // qualifies: the identity RAWH264 fixture declares no colour
        // description, so the accepted metadata's colour is exactly null,
        // the absent declaration that selects the route's PS3.3 partial-601
        // fallback for the selected bytes below. The exact bytes stay the
        // separate physical discriminator.
        assert.equal(loaded.metadata.colour, null,
          `the identity stream's colour declaration: ${JSON.stringify(loaded.metadata)}`);
        // The shown seed frame1 under the initial native 128/256/off,
        // qualified before anything is saved or thrown.
        const seedShow = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(1);
          const request = window.__lwPosts.filter((post) => post.type === "show").at(-1) ?? null;
          await window.__lwRace(promise, 90_000,
            "the seed show did not settle within the correctness deadline");
          return { shownIndex: window.__video.shownIndex, request };
        })()`);
        assert.equal(seedShow.shownIndex, 1, `the seed show settled on ${JSON.stringify(seedShow)}`);
        const seedCounts = await lwCounts();
        assert.equal(seedCounts.openedLog?.length, 1, `the opened log: ${JSON.stringify(seedCounts.openedLog)}`);
        assert.ok(seedShow.request?.type === "show" && seedShow.request.index === 1,
          `the seed show's posted request: ${JSON.stringify(seedShow.request)}`);
        assert.equal(seedShow.request.epoch, seedCounts.openedLog[0].epoch,
          `the seed show was not issued under the accepted epoch: ${JSON.stringify(seedShow.request)}`);
        const seedWitness = await waveWitness(canvasId, 1, null);
        const seedRevision = seedWitness.snapshot.canvasRevision;
        assert.equal(typeof seedRevision, "number", `the seed's producer revision: ${JSON.stringify(seedWitness.snapshot)}`);
        assert.equal(seedWitness.dom.opaque, seedWitness.dom.total,
          `the seed publication is not fully opaque: ${JSON.stringify(seedWitness.dom)}`);
        const seedPixels = await lwReadPoints(canvasId, seedWitness.dom.hash, [{ x: 56, y: 24 }]);
        assert.deepEqual(seedPixels.reads[0], { x: 56, y: 24, r: 85, g: 85, b: 85, a: 255 },
          `the seed's qualified byte at the first point: ${JSON.stringify(seedPixels.reads[0])}`);
        const seedState = await lwState();
        assert.equal(seedState.voiCenter, 128, `the seed's native centre: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.voiWidth, 256, `the seed's native width: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.invert, false, `the seed's native invert flag: ${JSON.stringify(seedState)}`);
        assert.equal(seedCounts.showCalls, 1, `the seed's delegated show count: ${JSON.stringify(seedCounts)}`);
        assert.ok(seedCounts.decodes > 0, `the seed's decode submissions: ${JSON.stringify(seedCounts)}`);
        assert.deepEqual(seedCounts.publishOutcomes, ["true"],
          `the seed's publisher outcomes: ${JSON.stringify(seedCounts.publishOutcomes)}`);
        // The seed's own count baseline: its legitimate select step applied
        // the Scroll through the same session sink, so the row measures the
        // failed choice against this value, never an absolute zero.
        const seedApply = seedCounts.applyCalls;
        // The wrapper's planted pre-write branch facts BEFORE the arm: the
        // lexical flag is still false and the patch's call count is its own
        // baseline, whatever the seed show already blitted through it.
        const preArmCounts = await lwCounts();
        assert.equal(preArmCounts.lwPlantedRan, false,
          `the planted blit branch ran before the arm: ${JSON.stringify(preArmCounts)}`);
        assert.equal(typeof preArmCounts.lwPatchedCalls, "number",
          `the blit patch call baseline: ${JSON.stringify(preArmCounts)}`);
        // The seed show's own named history, the prefix the failed choice
        // must leave unchanged.
        const seedRing = await page.evaluate(`(() => window.__lwRing.slice())()`);
        // The existing real pre-write throw is armed through its own arm
        // and armed notices, registered before the stimulus.
        const armed = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const wait = window.__lwWait(worker, "the d2 arm notice timed out", 30_000,
            (data) => data?.op === "d2armed");
          worker.postMessage({ type: "d2arm" });
          return await wait;
        })()`);
        assert.equal(armed?.op, "d2armed", `the pre-write arm notice: ${JSON.stringify(armed)}`);
        // The stimulus: the choice resolves with the accepted owner, a null
        // presented index and the publication's own error, and the source's
        // own onError fires exactly once with the same sentence.
        const failedChoice = await page.evaluate(`(async () => {
          const result = await window.__lwRace(
            window.__video.setPresentation({ window: { centre: 85, width: 40 } }), 90_000,
            "the failing choice did not settle within the correctness deadline");
          const posts = window.__lwPosts.filter((post) => post.type === "presentation");
          return { postCount: posts.length, last: posts.at(-1),
            presentation: { ...result.presentation }, presentedIndex: result.presentedIndex,
            error: result.error === undefined ? null : { code: result.error.code, message: result.error.message } };
        })()`);
        assert.equal(failedChoice.postCount, 1,
          `the failing choice did not post exactly one request: ${JSON.stringify(failedChoice.postCount)}`);
        assert.deepEqual(failedChoice.last.commands, [
          { kind: lwCommandIds.setWindow, viewport: lwCommandIds.sessionViewport, len: 17,
            centre: 85, width: 40, functionByte: lwCommandIds.linear },
        ], `the failing choice's packed commands: ${JSON.stringify(failedChoice.last.commands)}`);
        assert.deepEqual(failedChoice.presentation, { centre: 85, width: 40, invert: false },
          `the failing choice's accepted owner: ${JSON.stringify(failedChoice)}`);
        assert.equal(failedChoice.presentedIndex, null,
          `the unpainted choice claimed an index: ${JSON.stringify(failedChoice)}`);
        // The production canvas layer maps the thrown nonstring JsValue to
        // its own sentence, the same mapping the earlier D7 control already
        // expects. The delegating shim's publish record beside it names
        // that same normalized native sentence, never the injected JS
        // message, which the native layer consumes before the shim sees it:
        // the normalized sentence alone therefore witnesses the failure's
        // surface, not the planted branch, and the branch's own lexical
        // facts below are what prove it ran.
        assert.deepEqual(failedChoice.error, { code: 0, message: "canvas blit failed" },
          `the failing choice's error: ${JSON.stringify(failedChoice.error)}`);
        const failedErrors = await page.evaluate(`(() => window.__lwErrors.slice())()`);
        assert.deepEqual(failedErrors, [{ code: 0, message: "canvas blit failed" }],
          `the source's own error events: ${JSON.stringify(failedErrors)}`);
        // The planted branch is proved causally by the wrapper's own
        // lexical facts: the flag ran and the patch's call count advanced
        // by exactly the one failed blit since the pre-arm baseline. The
        // actual publisher threw, and the delegating shim's record beside
        // it names the native layer's normalized sentence, never the
        // injected JS message.
        const failedCounts = await lwCounts();
        assert.equal(failedCounts.applyCalls, seedApply + 1, `the apply count: ${JSON.stringify(failedCounts)}`);
        assert.equal(failedCounts.applyLast, 1, `the applied command count: ${JSON.stringify(failedCounts)}`);
        assert.equal(failedCounts.applyThrew, 0, `the apply threw: ${JSON.stringify(failedCounts)}`);
        assert.deepEqual(failedCounts.publishOutcomes, ["true", "throw:canvas blit failed"],
          `the publisher outcomes: ${JSON.stringify(failedCounts.publishOutcomes)}`);
        assert.equal(failedCounts.lwPlantedRan, true,
          `the planted pre-write branch did not run: ${JSON.stringify(failedCounts)}`);
        assert.equal(failedCounts.lwPatchedCalls, preArmCounts.lwPatchedCalls + 1,
          `the planted blit branch's call delta: ${JSON.stringify({ before: preArmCounts.lwPatchedCalls, after: failedCounts.lwPatchedCalls })}`);
        assert.equal(failedCounts.showCalls, 1,
          `the failing choice delegated a video_show: ${JSON.stringify(failedCounts)}`);
        assert.equal(failedCounts.decodes, seedCounts.decodes,
          `the failing choice submitted a decode: ${JSON.stringify(failedCounts)}`);
        // The producer advanced once for the logical invalidation only, the
        // association is deliberately null, and no ring was drained.
        const failedSettled = await page.evaluate(`(() => window.__lwSettled.at(-1) ?? null)()`);
        assert.equal(failedSettled?.ok, true, `the failing choice's settled reply: ${JSON.stringify(failedSettled)}`);
        assert.equal(failedSettled.observedRevision, seedRevision + 1,
          `the failed publication did not advance exactly one logical revision: ${JSON.stringify(failedSettled)}`);
        assert.equal(failedSettled.observedIndex, null,
          `the failed publication claimed an index: ${JSON.stringify(failedSettled)}`);
        assert.equal(failedSettled.eventsBytes, null,
          `the failed publication drained a ring: ${JSON.stringify(failedSettled)}`);
        assert.deepEqual(failedSettled.error, "canvas blit failed",
          `the settled reply's sentence: ${JSON.stringify(failedSettled)}`);
        // The failed choice stays a no-ring choice: no original batch was
        // decoded for its own requestId, and the public named history keeps
        // the seed's records unchanged. The seed show's own history cannot
        // stand in for the choice's delivery.
        const failedBatches = await page.evaluate(`(() => window.__lwBatches
          .filter((notice) => notice.requestId === ${JSON.stringify(failedSettled.requestId)}).length)()`);
        assert.equal(failedBatches, 0,
          `the failed publication decoded a ring batch: ${JSON.stringify(failedSettled)}`);
        const failedRing = await page.evaluate(`(() => window.__lwRing.slice())()`);
        assert.deepEqual(failedRing, seedRing,
          `the failed publication disturbed the named history: ${JSON.stringify(failedRing)}`);
        // The native owner kept the accepted pair even though the
        // publication failed.
        const failedState = await lwState();
        assert.equal(failedState.voiCenter, 85, `the native centre after the failure: ${JSON.stringify(failedState)}`);
        assert.equal(failedState.voiWidth, 40, `the native width after the failure: ${JSON.stringify(failedState)}`);
        const failedGetter = await page.evaluate(`(() => ({ ...window.__video.presentation }))()`);
        assert.deepEqual(failedGetter, { centre: 85, width: 40, invert: false },
          `the public getter after the failure: ${JSON.stringify(failedGetter)}`);
        // The raw physical witness, NOT a positive association witness: the
        // bitmap's extent, hash, opacity and exact pixel are unchanged.
        const failedWitness = await lwRawWitness(canvasId);
        assert.equal(failedWitness.snapshot.presentedIndex, null,
          `the unpainted bitmap's producer index: ${JSON.stringify(failedWitness.snapshot)}`);
        assert.equal(failedWitness.snapshot.canvasRevision, seedRevision + 1,
          `the producer revision: ${JSON.stringify(failedWitness.snapshot)}`);
        assert.equal(failedWitness.dom.width, seedWitness.dom.width,
          `the bitmap's extent width changed: ${JSON.stringify(failedWitness.dom)}`);
        assert.equal(failedWitness.dom.height, seedWitness.dom.height,
          `the bitmap's extent height changed: ${JSON.stringify(failedWitness.dom)}`);
        assert.equal(failedWitness.dom.hash, seedWitness.dom.hash,
          `the bitmap's physical hash changed: ${JSON.stringify({ before: seedWitness.dom.hash, after: failedWitness.dom.hash })}`);
        assert.equal(failedWitness.dom.opaque, failedWitness.dom.total,
          `the unchanged bitmap is not fully opaque: ${JSON.stringify(failedWitness.dom)}`);
        const failedPixels = await lwReadPoints(canvasId, seedWitness.dom.hash, [{ x: 56, y: 24 }]);
        assert.deepEqual(failedPixels.reads[0], { x: 56, y: 24, r: 85, g: 85, b: 85, a: 255 },
          `the unchanged bitmap's byte at the first point: ${JSON.stringify(failedPixels.reads[0])}`);
        const failedFrames = await page.evaluate(`(() => window.__lwEvents.slice())()`);
        assert.deepEqual(failedFrames, [1],
          `the failed publication invented a frame callback: ${JSON.stringify(failedFrames)}`);
        // The retry: the same-index request must POST, because the logical
        // invalidation nulled the association the duplicate fast path
        // requires, and the association's revival is the retry's own.
        const retry = await page.evaluate(`(async () => {
          const before = window.__lwPosts.filter((post) => post.type === "show").length;
          const promise = window.__video.setFrame(1);
          const posted = window.__lwPosts.filter((post) => post.type === "show").length;
          await window.__lwRace(promise, 90_000,
            "the same-index retry did not settle within the correctness deadline");
          return { before, posted, shownIndex: window.__video.shownIndex };
        })()`);
        assert.equal(retry.before, 1, `the show posts before the retry: ${JSON.stringify(retry)}`);
        assert.equal(retry.posted, 2,
          `the same-index retry did not post through the invalidated fast path: ${JSON.stringify(retry)}`);
        assert.equal(retry.shownIndex, 1, `the retry settled on ${JSON.stringify(retry)}`);
        // The retry delegated exactly one native show, submitted zero
        // additional decoder chunks, and the actual publisher returned true.
        const retryCounts = await lwCounts();
        assert.equal(retryCounts.showCalls, 2,
          `the retry did not delegate exactly one more show: ${JSON.stringify(retryCounts)}`);
        assert.equal(retryCounts.decodes, seedCounts.decodes,
          `the retry submitted a decode: ${JSON.stringify(retryCounts)}`);
        assert.deepEqual(retryCounts.publishOutcomes, ["true", "throw:canvas blit failed", "true"],
          `the publisher outcomes: ${JSON.stringify(retryCounts.publishOutcomes)}`);
        assert.equal(retryCounts.applyCalls, seedApply + 1,
          `the retry applied commands: ${JSON.stringify(retryCounts)}`);
        // The retry's own real show reply and frame event, never synthesized
        // by the failed choice.
        const retryFrames = await page.evaluate(`(() => window.__lwEvents.slice())()`);
        assert.deepEqual(retryFrames, [1, 1],
          `the retry's real frame events: ${JSON.stringify(retryFrames)}`);
        const retryState = await lwState();
        assert.equal(retryState.voiCenter, 85, `the accepted owner's centre after the retry: ${JSON.stringify(retryState)}`);
        assert.equal(retryState.voiWidth, 40, `the accepted owner's width after the retry: ${JSON.stringify(retryState)}`);
        // The qualified publication from the accepted owner reads the exact
        // byte 131 with the correct association.
        const retryWitness = await waveWitness(canvasId, 1, seedRevision + 1);
        assert.equal(retryWitness.snapshot.presentedIndex, 1,
          `the retry's producer index: ${JSON.stringify(retryWitness.snapshot)}`);
        assert.equal(retryWitness.snapshot.canvasRevision, seedRevision + 2,
          `the retry's producer revision: ${JSON.stringify(retryWitness.snapshot)}`);
        const retryPixels = await lwReadPoints(canvasId, retryWitness.dom.hash, [{ x: 56, y: 24 }]);
        assert.deepEqual(retryPixels.reads[0], { x: 56, y: 24, r: 131, g: 131, b: 131, a: 255 },
          `the retry's published byte at the first point: ${JSON.stringify(retryPixels.reads[0])}`);
        const retryGetter = await page.evaluate(`(() => ({ ...window.__video.presentation }))()`);
        assert.deepEqual(retryGetter, { centre: 85, width: 40, invert: false },
          `the public getter after the retry: ${JSON.stringify(retryGetter)}`);
        const retryErrors = await page.evaluate(`(() => window.__lwErrors.slice())()`);
        assert.deepEqual(retryErrors, [{ code: 0, message: "canvas blit failed" }],
          `the error history after the retry: ${JSON.stringify(retryErrors)}`);
      } catch (error) {
        primaryError = error;
      } finally {
        cleanupProblem = await lwRowCleanup();
      }
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-lw cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    });

    /**
     * ROW4, LW6: the held real copy of show5. The existing real
     * VideoFrame.copyTo hold is armed before the show, the reached-hold
     * notice names that show's own request id, index and epoch, and the
     * Session selection has already moved to 5 while the physical bitmap
     * stays the qualified seed frame1. The public 85/40 choice issued
     * while the copy is still pending accepts through the actual owner
     * with a null index, the actual publisher's explicit false, exactly
     * one logical revision and no publication, decode, show, ring record
     * or frame event, and the physical seed1 bytes stay exact. Releasing
     * the SAME held copy lets its own continuation draw frame5 under the
     * LATEST native owner at both oracle points, closes the exact held
     * frame exactly once beside the release-handler barrier, and never
     * repaints retained frame1: the second point reads 131, where
     * retained frame1 would read 0. The window was not captured before
     * the copy await, no committed frame was recovered, and no decode or
     * show ran for the choice or the release.
     */
    await check("LW6 the armed real copyTo hold keeps show5's reached copy pending while the Session selection moves to 5 beside the physical seed frame1, the public 85/40 choice issued during the pending copy accepts with the actual publisher's false and one logical revision and no publication, decode, show, ring or frame event, and releasing the same held copy draws frame5 once under the latest native owner at the exact oracle bytes 131 at both points with the held frame closed exactly once", async () => {
      const canvasId = "lwHeldCopy";
      let primaryError = null;
      let cleanupProblem = null;
      try {
        const loaded = await lwOpenSource(canvasId, "/lw6.mjs");
        const lwCommandIds = await lwCommandBytes();
        assert.equal(loaded.samples, FRAMES, `the lw source's samples: ${JSON.stringify(loaded)}`);
        // The same fixed fixture colour contract the LW5 and LW7 rows
        // qualify: the identity RAWH264 fixture declares no colour
        // description, the absent declaration that selects the route's
        // PS3.3 partial-601 fallback, read from the accepted source's own
        // metadata, never an ffprobe inference.
        assert.equal(loaded.metadata.colour, null,
          `the identity stream's colour declaration: ${JSON.stringify(loaded.metadata)}`);
        // The shown seed frame1 under the initial native 128/256/off,
        // qualified before anything is armed or held.
        const seedShow = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(1);
          const request = window.__lwPosts.filter((post) => post.type === "show").at(-1) ?? null;
          await window.__lwRace(promise, 90_000,
            "the seed show did not settle within the correctness deadline");
          return { shownIndex: window.__video.shownIndex, request };
        })()`);
        assert.equal(seedShow.shownIndex, 1, `the seed show settled on ${JSON.stringify(seedShow)}`);
        assert.ok(seedShow.request?.type === "show" && seedShow.request.index === 1,
          `the seed show's posted request: ${JSON.stringify(seedShow.request)}`);
        const seedCounts = await lwCounts();
        assert.equal(seedCounts.openedLog?.length, 1, `the opened log: ${JSON.stringify(seedCounts.openedLog)}`);
        const seedEpoch = seedCounts.openedLog[0].epoch;
        assert.equal(seedShow.request.epoch, seedEpoch,
          `the seed show was not issued under the accepted epoch: ${JSON.stringify(seedShow.request)}`);
        const seedWitness = await waveWitness(canvasId, 1, null);
        assert.equal(seedWitness.snapshot.width, GOLD.pattern.size,
          `the seed publication's worker extent width: ${JSON.stringify(seedWitness.snapshot)}`);
        assert.equal(seedWitness.snapshot.height, GOLD.pattern.size,
          `the seed publication's worker extent height: ${JSON.stringify(seedWitness.snapshot)}`);
        assert.equal(seedWitness.dom.opaque, seedWitness.dom.total,
          `the seed publication is not fully opaque: ${JSON.stringify(seedWitness.dom)}`);
        const seedRevision = seedWitness.snapshot.canvasRevision;
        assert.equal(typeof seedRevision, "number", `the seed's producer revision: ${JSON.stringify(seedWitness.snapshot)}`);
        const seedState = await lwState();
        assert.equal(seedState.voiCenter, 128, `the seed's native centre: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.voiWidth, 256, `the seed's native width: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.invert, false, `the seed's native invert flag: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.selection, 1, `the seed's native selection: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.numSlices, 60, `the seed's native slice count: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.initializerCalls, 1, `the initializer count: ${JSON.stringify(seedState)}`);
        const seedApply = seedCounts.applyCalls;
        assert.equal(seedCounts.showCalls, 1, `the seed's delegated show count: ${JSON.stringify(seedCounts)}`);
        assert.ok(seedCounts.decodes > 0, `the seed's decode submissions: ${JSON.stringify(seedCounts)}`);
        assert.deepEqual(seedCounts.publishOutcomes, ["true"],
          `the seed's publisher outcomes: ${JSON.stringify(seedCounts.publishOutcomes)}`);
        // The baseline bytes at the fixture oracle's own points, bound to
        // the qualified publication's hash: frame1's Y89 block reads 85
        // and its Y16 block reads 0 through the untouched identity view.
        const baseline = await lwReadPoints(canvasId, seedWitness.dom.hash,
          [{ x: 56, y: 24 }, { x: 40, y: 24 }]);
        assert.deepEqual(baseline.reads[0], { x: 56, y: 24, r: 85, g: 85, b: 85, a: 255 },
          `the baseline byte at the Y89 block: ${JSON.stringify(baseline.reads[0])}`);
        assert.deepEqual(baseline.reads[1], { x: 40, y: 24, r: 0, g: 0, b: 0, a: 255 },
          `the baseline byte at the Y16 block: ${JSON.stringify(baseline.reads[1])}`);
        // The seed's own named and callback histories, the prefixes the
        // choice must leave unchanged and the completion may only append
        // to.
        const seedRing = await page.evaluate(`(() => window.__lwRing.slice())()`);
        const seedFrames = await page.evaluate(`(() => window.__lwEvents.slice())()`);
        assert.deepEqual(seedFrames, [1], `the seed's frame history: ${JSON.stringify(seedFrames)}`);
        const seedBatchCount = await page.evaluate(`(() => window.__lwBatches.length)()`);
        // The public source-state baselines, read through the ACTUAL
        // public API: a DEEP COPY of the full accepted source.metadata and
        // an explicit valid public range containing both seed1 and show5,
        // set through the real setFrameRange and read back through the
        // real frameRange getter. The copies are independent snapshots,
        // so an in-place mutation of the live metadata or an accidental
        // range clear later cannot alias them. The range baseline itself
        // is asserted at capture, so a default null can never stand in
        // for an established non-null range here.
        await page.evaluate(`(() => window.__video.setFrameRange([1, 8]))()`);
        const captureSourceState = () => page.evaluate(`(() => ({
          metadata: JSON.parse(JSON.stringify(window.__video.metadata ?? null,
            (_key, item) => (typeof item === "bigint" ? item.toString() : item))),
          range: (() => { const r = window.__video.frameRange;
            return r === null ? null : [r[0], r[1]]; })() }))()`);
        const seedSourceState = await captureSourceState();
        assert.ok(seedSourceState.metadata !== null
          && typeof seedSourceState.metadata === "object",
          `the accepted source's metadata: ${JSON.stringify(seedSourceState)}`);
        assert.deepEqual(seedSourceState.range, [1, 8],
          `the seeded public frame range: ${JSON.stringify(seedSourceState)}`);
        const armed = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const held = window.__lwWait(worker, "the reached-copy-hold notice never arrived", 60_000,
            (data) => data?.op === "b2held");
          const armedAck = window.__lwWait(worker, "the b2armed acknowledgement timed out", 30_000,
            (data) => data?.op === "b2armed");
          worker.postMessage({ op: "b2arm" });
          await armedAck;
          const promise = window.__video.setFrame(5);
          const request = window.__lwPosts.filter((post) => post.type === "show").at(-1) ?? null;
          window.__lwShow5Count = 0;
          window.__lwShow5Settled = promise.then(
            () => { window.__lwShow5Count += 1; return { ok: true }; },
            (error) => { window.__lwShow5Count += 1;
              return { ok: false, code: error.code, message: String(error.message ?? error) } });
          const notice = await held;
          return { notice, request };
        })()`);
        assert.ok(armed.request !== null && armed.request.type === "show",
          `show5's request was not observed: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.request.index, 5, `show5's request index: ${JSON.stringify(armed.request)}`);
        assert.equal(armed.request.epoch, seedEpoch,
          `show5 was not issued under the accepted epoch: ${JSON.stringify(armed.request)}`);
        // The reached-hold notice names that show's own request: the same
        // native show5 started and its real copy was reached.
        assert.equal(armed.notice.showId, armed.request.id,
          `the held notice does not name show5's own request: ${JSON.stringify({ notice: armed.notice, request: armed.request })}`);
        assert.equal(armed.notice.showIndex, 5, `the held notice's show index: ${JSON.stringify(armed.notice)}`);
        assert.equal(armed.notice.showEpoch, seedEpoch, `the held notice's show epoch: ${JSON.stringify(armed.notice)}`);
        assert.equal(typeof armed.notice.format, "string", `the held frame's format: ${JSON.stringify(armed.notice)}`);
        // Decoder storage can have padding outside the fixture's visible rectangle.
        assert.deepEqual(armed.notice.visibleRect,
          { x: 0, y: 0, width: GOLD.pattern.size, height: GOLD.pattern.size },
          `the held frame's visible rectangle: ${JSON.stringify(armed.notice)}`);
        assert.ok(armed.notice.codedWidth >= GOLD.pattern.size && armed.notice.codedHeight >= GOLD.pattern.size,
          `the held frame's coded extent must contain its visible rectangle: ${JSON.stringify(armed.notice)}`);
        assert.equal(typeof armed.notice.timestamp, "number", `the held frame's timestamp: ${JSON.stringify(armed.notice)}`);
        // The exact held frame is live and closed zero times while the
        // show is pending.
        const holdStatus = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const wait = window.__lwWait(worker, "the held frame status ask timed out", 30_000,
            (data) => data?.op === "b2frame");
          worker.postMessage({ op: "b2frame" });
          return await wait;
        })()`);
        assert.equal(holdStatus.held, true, `no held frame object: ${JSON.stringify(holdStatus)}`);
        assert.equal(holdStatus.closeCount, 0, `the held frame was closed during the hold: ${JSON.stringify(holdStatus)}`);
        assert.equal(holdStatus.holds, 1, `held copy count: ${JSON.stringify(holdStatus)}`);
        // The Session selection has already moved to 5, the choice fields
        // are still the seed defaults, and show5 has not settled or
        // published: the physical bitmap stays the qualified seed frame1.
        const heldState = await lwState();
        assert.equal(heldState.selection, 5, `the Session selection during the hold: ${JSON.stringify(heldState)}`);
        assert.equal(heldState.voiCenter, 128, `the native centre during the hold: ${JSON.stringify(heldState)}`);
        assert.equal(heldState.voiWidth, 256, `the native width during the hold: ${JSON.stringify(heldState)}`);
        assert.equal(heldState.invert, false, `the native invert during the hold: ${JSON.stringify(heldState)}`);
        assert.equal(await page.evaluate(`(() => window.__video.shownIndex)()`), 1,
          `the held show claimed a publication`);
        assert.deepEqual(await page.evaluate(`(() => window.__lwEvents.slice())()`), [1],
          `the held show fired a frame callback during the hold`);
        const heldWitness = await lwRawWitness(canvasId);
        assert.equal(heldWitness.snapshot.presentedIndex, 1,
          `the held show republished: ${JSON.stringify(heldWitness.snapshot)}`);
        assert.equal(heldWitness.snapshot.canvasRevision, seedRevision,
          `the held show advanced the publication revision: ${JSON.stringify(heldWitness.snapshot)}`);
        assert.equal(heldWitness.dom.hash, seedWitness.dom.hash,
          `the physical bitmap changed during the hold: ${JSON.stringify({ before: seedWitness.dom.hash, after: heldWitness.dom.hash })}`);
        const heldPixels = await lwReadPoints(canvasId, seedWitness.dom.hash,
          [{ x: 56, y: 24 }, { x: 40, y: 24 }]);
        assert.deepEqual(heldPixels.reads[0], { x: 56, y: 24, r: 85, g: 85, b: 85, a: 255 },
          `the held bitmap's byte at the Y89 block: ${JSON.stringify(heldPixels.reads[0])}`);
        assert.deepEqual(heldPixels.reads[1], { x: 40, y: 24, r: 0, g: 0, b: 0, a: 255 },
          `the held bitmap's byte at the Y16 block: ${JSON.stringify(heldPixels.reads[1])}`);
        // The delegation baselines while the copy is pending: show5's own
        // video_show has started and its seek decode was submitted before
        // the hold, the select step applied the one Scroll, and nothing
        // has published beyond the seed.
        const heldCounts = await lwCounts();
        assert.equal(heldCounts.showCalls, 2,
          `show5's own delegated show count during the hold: ${JSON.stringify(heldCounts)}`);
        assert.ok(heldCounts.decodes > seedCounts.decodes,
          `show5's seek decode submissions during the hold: ${JSON.stringify(heldCounts)}`);
        assert.equal(heldCounts.applyCalls, seedApply + 1,
          `the apply count during the hold: ${JSON.stringify(heldCounts)}`);
        assert.deepEqual(heldCounts.publishOutcomes, ["true"],
          `the publisher outcomes during the hold: ${JSON.stringify(heldCounts.publishOutcomes)}`);
        assert.equal(heldCounts.shownLog?.length, 1,
          `show5 settled during the hold: ${JSON.stringify(heldCounts.shownLog)}`);
        // The choice, issued while the copy is still pending: one posted
        // request, one packed command, one owned transfer, the actual
        // owner's readback, a null index and no error.
        const choice = await page.evaluate(`(async () => {
          const result = await window.__lwRace(
            window.__video.setPresentation({ window: { centre: 85, width: 40 } }), 90_000,
            "the held-copy choice did not settle within the correctness deadline");
          const posts = window.__lwPosts.filter((post) => post.type === "presentation");
          return { postCount: posts.length, last: posts.at(-1),
            presentation: { ...result.presentation }, presentedIndex: result.presentedIndex,
            error: result.error === undefined ? null : { code: result.error.code, message: result.error.message } };
        })()`);
        assert.equal(choice.postCount, 1,
          `the held-copy choice did not post exactly one request: ${JSON.stringify(choice.postCount)}`);
        assert.deepEqual(choice.last.commands, [
          { kind: lwCommandIds.setWindow, viewport: lwCommandIds.sessionViewport, len: 17,
            centre: 85, width: 40, functionByte: lwCommandIds.linear },
        ], `the held-copy choice's packed commands: ${JSON.stringify(choice.last.commands)}`);
        assert.equal(choice.last.transferIsOwnCommands, true,
          `the held-copy choice's transfer did not detach exactly the batch's own buffer: ${JSON.stringify(choice.last)}`);
        assert.deepEqual(choice.presentation, { centre: 85, width: 40, invert: false },
          `the held-copy choice's accepted owner: ${JSON.stringify(choice)}`);
        assert.equal(choice.presentedIndex, null,
          `the uncommitted choice claimed an index: ${JSON.stringify(choice)}`);
        assert.equal(choice.error, null, `the held-copy choice named an error: ${JSON.stringify(choice)}`);
        // The settled reply: accepted with one logical revision only, no
        // drained ring, and no decoded batch for its own requestId.
        const choiceSettled = await page.evaluate(`(() => window.__lwSettled.at(-1) ?? null)()`);
        assert.equal(choiceSettled?.ok, true, `the held-copy choice's settled reply: ${JSON.stringify(choiceSettled)}`);
        assert.deepEqual(choiceSettled.presentation, { centre: 85, width: 40, invert: false },
          `the settled reply's native readback: ${JSON.stringify(choiceSettled)}`);
        assert.equal(choiceSettled.observedRevision, seedRevision + 1,
          `the uncommitted choice did not advance exactly one logical revision: ${JSON.stringify(choiceSettled)}`);
        assert.equal(choiceSettled.observedIndex, null,
          `the uncommitted choice claimed a presented index: ${JSON.stringify(choiceSettled)}`);
        assert.equal(choiceSettled.eventsBytes, null,
          `the uncommitted choice drained a ring: ${JSON.stringify(choiceSettled)}`);
        const choiceBatches = await page.evaluate(`(() => window.__lwBatches
          .filter((notice) => notice.requestId === ${JSON.stringify(choiceSettled.requestId)}).length)()`);
        assert.equal(choiceBatches, 0,
          `the uncommitted choice decoded a ring batch: ${JSON.stringify(choiceSettled)}`);
        // The counters distinguish the choice's false from the copy's own
        // completion: the choice applied its one command and the actual
        // publisher returned the explicit false, with no additional show
        // or decode from the choice alone.
        const choiceCounts = await lwCounts();
        assert.equal(choiceCounts.applyCalls, seedApply + 2,
          `the apply count after the choice: ${JSON.stringify(choiceCounts)}`);
        assert.equal(choiceCounts.applyLast, 1, `the applied command count: ${JSON.stringify(choiceCounts)}`);
        assert.equal(choiceCounts.applyThrew, 0, `the apply threw: ${JSON.stringify(choiceCounts)}`);
        assert.equal(choiceCounts.publishCalls, 2, `the publish call count: ${JSON.stringify(choiceCounts)}`);
        assert.deepEqual(choiceCounts.publishOutcomes, ["true", "false"],
          `the publisher outcomes after the choice: ${JSON.stringify(choiceCounts.publishOutcomes)}`);
        assert.equal(choiceCounts.showCalls, 2,
          `the choice delegated an additional show: ${JSON.stringify(choiceCounts)}`);
        assert.equal(choiceCounts.decodes, heldCounts.decodes,
          `the choice submitted a decode: ${JSON.stringify(choiceCounts)}`);
        // No physical publication, ring record or frame event from the
        // choice: the seed bytes, extent, hash, histories and shown claim
        // stay exactly as the hold left them, and the getter carries the
        // actual accepted owner. The raw witness's association is the
        // choice's own deliberately null carrier claim, the same
        // logical-only discipline the LW7 failed choice observes, while
        // the bitmap itself keeps the qualified seed frame1 bytes.
        const afterChoiceWitness = await lwRawWitness(canvasId);
        assert.equal(afterChoiceWitness.snapshot.presentedIndex, null,
          `the uncommitted choice claimed a presented index: ${JSON.stringify(afterChoiceWitness.snapshot)}`);
        assert.equal(afterChoiceWitness.snapshot.canvasRevision, seedRevision + 1,
          `the choice's producer revision: ${JSON.stringify(afterChoiceWitness.snapshot)}`);
        assert.equal(afterChoiceWitness.dom.hash, seedWitness.dom.hash,
          `the choice changed the physical bitmap: ${JSON.stringify({ before: seedWitness.dom.hash, after: afterChoiceWitness.dom.hash })}`);
        const afterChoicePixels = await lwReadPoints(canvasId, seedWitness.dom.hash,
          [{ x: 56, y: 24 }, { x: 40, y: 24 }]);
        assert.deepEqual(afterChoicePixels.reads[0], { x: 56, y: 24, r: 85, g: 85, b: 85, a: 255 },
          `the choice's byte at the Y89 block: ${JSON.stringify(afterChoicePixels.reads[0])}`);
        assert.deepEqual(afterChoicePixels.reads[1], { x: 40, y: 24, r: 0, g: 0, b: 0, a: 255 },
          `the choice's byte at the Y16 block: ${JSON.stringify(afterChoicePixels.reads[1])}`);
        const afterChoiceState = await lwState();
        assert.equal(afterChoiceState.voiCenter, 85, `the native centre after the choice: ${JSON.stringify(afterChoiceState)}`);
        assert.equal(afterChoiceState.voiWidth, 40, `the native width after the choice: ${JSON.stringify(afterChoiceState)}`);
        assert.equal(afterChoiceState.invert, false, `the native invert after the choice: ${JSON.stringify(afterChoiceState)}`);
        assert.equal(afterChoiceState.selection, 5, `the Session selection after the choice: ${JSON.stringify(afterChoiceState)}`);
        const afterChoiceGetter = await page.evaluate(`(() => ({ ...window.__video.presentation }))()`);
        assert.deepEqual(afterChoiceGetter, { centre: 85, width: 40, invert: false },
          `the public getter after the choice: ${JSON.stringify(afterChoiceGetter)}`);
        // The source's public state survived the choice while the copy
        // stayed held: the deep-copied metadata and the explicit range
        // equal their independent seed snapshots, so neither an in-place
        // metadata mutation nor a cleared range can hide behind the
        // unchanged object reference.
        const afterChoiceSourceState = await captureSourceState();
        assert.deepEqual(afterChoiceSourceState.metadata, seedSourceState.metadata,
          `the source's metadata moved during the choice: ${JSON.stringify({ seed: seedSourceState.metadata, after: afterChoiceSourceState.metadata })}`);
        assert.deepEqual(afterChoiceSourceState.range, seedSourceState.range,
          `the source's public range moved during the choice: ${JSON.stringify({ seed: seedSourceState.range, after: afterChoiceSourceState.range })}`);
        assert.deepEqual(await page.evaluate(`(() => window.__lwRing.slice())()`), seedRing,
          `the choice added a ring record: ${JSON.stringify(await page.evaluate(`(() => window.__lwRing.slice())()`))}`);
        assert.equal(await page.evaluate(`(() => window.__lwBatches.length)()`), seedBatchCount,
          `the choice added a batch notice`);
        assert.deepEqual(await page.evaluate(`(() => window.__lwEvents.slice())()`), [1],
          `the choice invented a frame callback`);
        assert.deepEqual(await page.evaluate(`(() => window.__lwErrors.slice())()`), [],
          `the choice emitted a local error`);
        // The release of the SAME held copy: the close notice's wait is
        // registered BEFORE the release command is posted, so the causal
        // close event can never arrive into an unregistered window.
        const release = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const closed = window.__lwWait(worker, "the held frame's close notice never arrived", 60_000,
            (data) => data?.op === "b2frameClosed" && data?.nonce === 1);
          const releasedAck = window.__lwWait(worker, "the b2released acknowledgement timed out", 30_000,
            (data) => data?.op === "b2released");
          worker.postMessage({ op: "b2release" });
          const released = await releasedAck;
          const closeNotice = await closed;
          return { released, closeNotice };
        })()`);
        assert.equal(release.released.hadHold, true, `the release found no held copy: ${JSON.stringify(release.released)}`);
        assert.equal(release.released.nonce, 1, `the release nonce: ${JSON.stringify(release.released)}`);
        // The exact held object's actual close, observed causally: closed
        // exactly once, with the closed frame's own properties.
        assert.equal(release.closeNotice.nonce, 1, `the close notice's nonce: ${JSON.stringify(release.closeNotice)}`);
        assert.equal(release.closeNotice.closeCount, 1, `the held frame's close count: ${JSON.stringify(release.closeNotice)}`);
        assert.equal(release.closeNotice.format, null, `the closed frame kept a format: ${JSON.stringify(release.closeNotice)}`);
        assert.equal(release.closeNotice.codedWidth, 0, `the closed frame kept a coded width: ${JSON.stringify(release.closeNotice)}`);
        assert.equal(release.closeNotice.codedHeight, 0, `the closed frame kept a coded height: ${JSON.stringify(release.closeNotice)}`);
        // The released copy's own continuation settles show5: the held
        // promise resolves exactly once, and the shown claim is frame5.
        const show5 = await page.evaluate(`(async () => {
          const settled = await window.__lwRace(window.__lwShow5Settled, 90_000,
            "the released show5 did not settle within the correctness deadline");
          return { settled, count: window.__lwShow5Count, shownIndex: window.__video.shownIndex };
        })()`);
        assert.equal(show5.settled.ok, true, `the released show5 settled on ${JSON.stringify(show5)}`);
        assert.equal(show5.count, 1, `show5 settled more than once: ${JSON.stringify(show5)}`);
        assert.equal(show5.shownIndex, 5, `the released show5's shown claim: ${JSON.stringify(show5)}`);
        // The release-handler barrier: one real worker task roundtrip (the
        // status ask) before any snapshot, then the exact close count
        // again. The choice and the new draw cannot leak a second close.
        const afterBarrier = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const wait = window.__lwWait(worker, "the post-release frame status ask timed out", 30_000,
            (data) => data?.op === "b2frame");
          worker.postMessage({ op: "b2frame" });
          return await wait;
        })()`);
        assert.equal(afterBarrier.held, true, `the held frame reference was dropped: ${JSON.stringify(afterBarrier)}`);
        assert.equal(afterBarrier.closeCount, 1, `a duplicate close ran: ${JSON.stringify(afterBarrier)}`);
        assert.equal(afterBarrier.format, null, `the closed frame kept a format: ${JSON.stringify(afterBarrier)}`);
        assert.equal(afterBarrier.codedWidth, 0, `the closed frame kept a coded width: ${JSON.stringify(afterBarrier)}`);
        assert.equal(afterBarrier.codedHeight, 0, `the closed frame kept a coded height: ${JSON.stringify(afterBarrier)}`);
        assert.equal(afterBarrier.holds, 1, `the held copy count moved: ${JSON.stringify(afterBarrier)}`);
        // The completion's own counters: the publisher's true belongs to
        // the copy's completion, and the choice added no show, decode or
        // command to it.
        const endCounts = await lwCounts();
        assert.deepEqual(endCounts.publishOutcomes, ["true", "false", "true"],
          `the publisher outcomes after the completion: ${JSON.stringify(endCounts.publishOutcomes)}`);
        assert.equal(endCounts.showCalls, 2,
          `the completion delegated an additional show: ${JSON.stringify(endCounts)}`);
        assert.equal(endCounts.decodes, heldCounts.decodes,
          `the completion submitted a decode: ${JSON.stringify(endCounts)}`);
        assert.equal(endCounts.applyCalls, seedApply + 2,
          `the completion applied commands: ${JSON.stringify(endCounts)}`);
        assert.equal(endCounts.shownLog?.length, 2, `the shown reply history: ${JSON.stringify(endCounts.shownLog)}`);
        assert.equal(endCounts.shownLog[1].index, 5, `show5's shown reply index: ${JSON.stringify(endCounts.shownLog)}`);
        assert.equal(endCounts.shownLog[1].ok, true, `show5's shown reply: ${JSON.stringify(endCounts.shownLog)}`);
        assert.ok(endCounts.shownLog[1].events > 0, `show5's drained ring: ${JSON.stringify(endCounts.shownLog)}`);
        // The completed publication is qualified: actual producer frame5,
        // revision advanced once more by the draw, equal worker-DOM
        // extents and hash, fully opaque.
        const endWitness = await waveWitness(canvasId, 5, seedRevision);
        assert.equal(endWitness.snapshot.canvasRevision, seedRevision + 2,
          `the completed publication's producer revision: ${JSON.stringify(endWitness.snapshot)}`);
        assert.equal(endWitness.snapshot.width, GOLD.pattern.size,
          `the completed publication's worker extent width: ${JSON.stringify(endWitness.snapshot)}`);
        assert.equal(endWitness.snapshot.height, GOLD.pattern.size,
          `the completed publication's worker extent height: ${JSON.stringify(endWitness.snapshot)}`);
        assert.equal(endWitness.dom.opaque, endWitness.dom.total,
          `the completed publication is not fully opaque: ${JSON.stringify(endWitness.dom)}`);
        // The latest native owner's own readback and the public getter
        // agree, the source and its range are unchanged, and the draw
        // reads the CURRENT owner: frame5's own Y89 blocks at BOTH oracle
        // points read 131 under the partial-601 fallback through LINEAR
        // 85/40, per the independent fixture oracle. Retained frame1
        // would read 0 at the second point, so 131 at both points
        // rejects repainting the seed.
        const endState = await lwState();
        assert.equal(endState.voiCenter, 85, `the native centre after the completion: ${JSON.stringify(endState)}`);
        assert.equal(endState.voiWidth, 40, `the native width after the completion: ${JSON.stringify(endState)}`);
        assert.equal(endState.invert, false, `the native invert after the completion: ${JSON.stringify(endState)}`);
        assert.equal(endState.selection, 5, `the native selection after the completion: ${JSON.stringify(endState)}`);
        assert.equal(endState.numSlices, 60, `the native slice count after the completion: ${JSON.stringify(endState)}`);
        const endGetter = await page.evaluate(`(() => ({ ...window.__video.presentation }))()`);
        assert.deepEqual(endGetter, { centre: 85, width: 40, invert: false },
          `the public getter after the completion: ${JSON.stringify(endGetter)}`);
        const sameSource = await page.evaluate(`(() => window.__video === window.__lwRow.source)()`);
        assert.equal(sameSource, true, `the source instance moved`);
        // The source's public state survived the whole held-copy path:
        // the deep-copied metadata and the explicit range still equal
        // their independent seed snapshots after the completion, beside
        // the unchanged object reference.
        const endSourceState = await captureSourceState();
        assert.deepEqual(endSourceState.metadata, seedSourceState.metadata,
          `the source's metadata moved through the completion: ${JSON.stringify({ seed: seedSourceState.metadata, end: endSourceState.metadata })}`);
        assert.deepEqual(endSourceState.range, seedSourceState.range,
          `the source's public range moved through the completion: ${JSON.stringify({ seed: seedSourceState.range, end: endSourceState.range })}`);
        const endPixels = await lwReadPoints(canvasId, endWitness.dom.hash,
          [{ x: 56, y: 24 }, { x: 40, y: 24 }]);
        assert.deepEqual(endPixels.reads[0], { x: 56, y: 24, r: 131, g: 131, b: 131, a: 255 },
          `frame5's byte at the first point: ${JSON.stringify(endPixels.reads[0])}`);
        assert.deepEqual(endPixels.reads[1], { x: 40, y: 24, r: 131, g: 131, b: 131, a: 255 },
          `frame5's byte at the second point is not the current owner's draw: ${JSON.stringify(endPixels.reads[1])}`);
        // Show5's own real completion delivered its own frame callback and
        // exactly one new named ring record beside the preserved prefix;
        // the choice invented neither.
        const endFrames = await page.evaluate(`(() => window.__lwEvents.slice())()`);
        assert.deepEqual(endFrames, [1, 5],
          `the completion's frame history: ${JSON.stringify(endFrames)}`);
        const endRing = await page.evaluate(`(() => window.__lwRing.slice())()`);
        assert.equal(endRing.length, seedRing.length + 1,
          `the completion's ring history: ${JSON.stringify({ seed: seedRing.length, end: endRing.length })}`);
        assert.deepEqual(endRing.slice(0, seedRing.length), seedRing,
          `the seed's named history was disturbed: ${JSON.stringify(endRing.slice(0, seedRing.length))}`);
        assert.equal(endRing[endRing.length - 1]?.name, "frame.presented",
          `the completion's ring record: ${JSON.stringify(endRing[endRing.length - 1])}`);
        assert.equal(endRing[endRing.length - 1]?.viewport, 1,
          `the completion's ring viewport: ${JSON.stringify(endRing[endRing.length - 1])}`);
        // The EventRing's own counter, made precise: a fresh EventRing
        // starts at seq 0 and push_presented assigns the current value
        // then increments, so the seed draw consumed seq 0 and the
        // completion's own record must be that observed seed value plus
        // one, computed with BigInt from the actual captured history
        // rather than assumed from any show position or epoch order.
        assert.equal(seedRing.length, 1, `the seed's ring record count: ${JSON.stringify(seedRing)}`);
        const seedSeq = BigInt(seedRing[0]?.seq ?? null);
        assert.equal(seedSeq, 0n,
          `the seed's own presented seq beside a fresh EventRing's start: ${JSON.stringify(seedRing)}`);
        const endSeq = BigInt(endRing[endRing.length - 1]?.seq ?? null);
        assert.equal(endSeq, seedSeq + 1n,
          `the completion's ring seq is not the seed's observed counter incremented: ${JSON.stringify({ seed: seedSeq.toString(), end: endSeq.toString() })}`);
        const endErrors = await page.evaluate(`(() => window.__lwErrors.slice())()`);
        assert.deepEqual(endErrors, [], `a local error was emitted: ${JSON.stringify(endErrors)}`);
      } catch (error) {
        primaryError = error;
      } finally {
        cleanupProblem = await lwRowCleanup();
      }
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-lw cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    });

    /**
     * ROW5, LW8a: the accepted A's own original successful reply is held
     * AFTER the native apply and publication completed, with the physical
     * bitmap already carrying A's 131, but BEFORE the main consumer sees
     * it. B's reset then accepts and paints through the actual producer,
     * the getter follows B's newer readback, and releasing A's EXACT
     * original reply lets A's own promise settle its historical actual
     * result without rewinding the getter or the physical association.
     * The reply is never forged, the production acceptance is never
     * changed, B is never paused, and no synthetic event exists.
     */
    await check("LW8a the accepted window choice's own original successful reply is held after its actual paint but before the main consumer, the later reset accepts and paints through the actual producer with the getter following the newer readback, and releasing the exact held reply settles the older promise's historical actual result without rewinding the getter or the physical association", async () => {
      const canvasId = "lw8HeldReply";
      let primaryError = null;
      let cleanupProblem = null;
      try {
        const loaded = await lwOpenSource(canvasId, "/lw8.mjs");
        const lwCommandIds = await lwCommandBytes();
        assert.equal(loaded.samples, FRAMES, `the lw source's samples: ${JSON.stringify(loaded)}`);
        // The same fixed fixture colour contract: the identity RAWH264
        // stream declares no colour description, the absent declaration
        // that selects the route's PS3.3 partial-601 fallback, read from
        // the accepted source's own metadata.
        assert.equal(loaded.metadata.colour, null,
          `the identity stream's colour declaration: ${JSON.stringify(loaded.metadata)}`);
        // The public source-state baselines through the actual API, deep
        // copies an in-place mutation cannot alias, with an explicit
        // non-null range containing the seed.
        await page.evaluate(`(() => window.__video.setFrameRange([1, 8]))()`);
        const captureSourceState = () => page.evaluate(`(() => ({
          metadata: JSON.parse(JSON.stringify(window.__video.metadata ?? null,
            (_key, item) => (typeof item === "bigint" ? item.toString() : item))),
          range: (() => { const r = window.__video.frameRange;
            return r === null ? null : [r[0], r[1]]; })() }))()`);
        const seedSourceState = await captureSourceState();
        assert.ok(seedSourceState.metadata !== null && typeof seedSourceState.metadata === "object",
          `the accepted source's metadata: ${JSON.stringify(seedSourceState)}`);
        assert.deepEqual(seedSourceState.range, [1, 8],
          `the seeded public frame range: ${JSON.stringify(seedSourceState)}`);
        // The shown seed frame1 under the native 128/256/off, qualified
        // before anything is armed or held.
        const seedShow = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(1);
          const request = window.__lwPosts.filter((post) => post.type === "show").at(-1) ?? null;
          await window.__lwRace(promise, 90_000,
            "the seed show did not settle within the correctness deadline");
          return { shownIndex: window.__video.shownIndex, request };
        })()`);
        assert.equal(seedShow.shownIndex, 1, `the seed show settled on ${JSON.stringify(seedShow)}`);
        assert.ok(seedShow.request?.type === "show" && seedShow.request.index === 1,
          `the seed show's posted request: ${JSON.stringify(seedShow.request)}`);
        const seedCounts = await lwCounts();
        assert.equal(seedCounts.openedLog?.length, 1, `the opened log: ${JSON.stringify(seedCounts.openedLog)}`);
        const seedEpoch = seedCounts.openedLog[0].epoch;
        assert.equal(seedShow.request.epoch, seedEpoch,
          `the seed show was not issued under the accepted epoch: ${JSON.stringify(seedShow.request)}`);
        const seedWitness = await waveWitness(canvasId, 1, null);
        const seedRevision = seedWitness.snapshot.canvasRevision;
        assert.equal(typeof seedRevision, "number", `the seed's producer revision: ${JSON.stringify(seedWitness.snapshot)}`);
        assert.equal(seedWitness.dom.opaque, seedWitness.dom.total,
          `the seed publication is not fully opaque: ${JSON.stringify(seedWitness.dom)}`);
        const seedState = await lwState();
        assert.equal(seedState.voiCenter, 128, `the seed's native centre: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.voiWidth, 256, `the seed's native width: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.invert, false, `the seed's native invert flag: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.selection, 1, `the seed's native selection: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.numSlices, 60, `the seed's native slice count: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.initializerCalls, 1, `the initializer count: ${JSON.stringify(seedState)}`);
        const seedApply = seedCounts.applyCalls;
        assert.equal(seedCounts.showCalls, 1, `the seed's delegated show count: ${JSON.stringify(seedCounts)}`);
        assert.ok(seedCounts.decodes > 0, `the seed's decode submissions: ${JSON.stringify(seedCounts)}`);
        assert.deepEqual(seedCounts.publishOutcomes, ["true"],
          `the seed's publisher outcomes: ${JSON.stringify(seedCounts.publishOutcomes)}`);
        // The posted-show baseline captured BEFORE anything is armed or
        // held, beside the seeded counters, so A's own interval cannot
        // hide a posted show behind a later capture.
        const seedShowPosts = await page.evaluate(
          `(() => window.__lwPosts.filter((post) => post.type === "show").length)()`);
        // A's promise counters are installed, the OPT-IN hold is armed,
        // and only THEN is A issued: the hold captures A's own original
        // reply after the native apply and publication completed but
        // before the main consumer sees it, so A's own promise stays
        // pending until the row releases it.
        const armed = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const armedAck = window.__lwWait(worker, "the lw8armed acknowledgement timed out", 30_000,
            (data) => data?.op === "lw8armed");
          worker.postMessage({ op: "lw8arm" });
          await armedAck;
          const promise = window.__video.setPresentation({ window: { centre: 85, width: 40 } });
          window.__lwACount = 0;
          // The success handler captures A's own ACTUAL returned public
          // result, not a wrapper notice and not the current getter:
          // whatever the main consumer resolves A's promise with is exactly
          // what this records.
          window.__lwASettled = promise.then(
            (result) => { window.__lwACount += 1;
              return { ok: true,
                result: { presentation: { ...result.presentation },
                  presentedIndex: result.presentedIndex,
                  error: result.error === undefined ? null
                    : { code: result.error.code, message: result.error.message } } }; },
            (error) => { window.__lwACount += 1;
              return { ok: false, code: error.code, message: String(error.message ?? error) } });
          const held = await window.__lwWait(worker, "the lw8 held-reply notice never arrived", 60_000,
            (data) => data?.op === "lw8held");
          // A's own posted request, read after the held notice: the flush
          // ran on the animation frame, so the post exists by now.
          const posts = window.__lwPosts.filter((post) => post.type === "presentation");
          const aPost = posts.at(-1) ?? null;
          return { aPost, postCount: posts.length, held };
        })()`);
        const choiceA = { last: armed.aPost };
        assert.equal(armed.postCount, 1,
          `the A choice did not post exactly one request: ${JSON.stringify(armed.postCount)}`);
        assert.ok(choiceA.last !== null && Array.isArray(choiceA.last.commands),
          `A's posted request: ${JSON.stringify(choiceA.last)}`);
        assert.deepEqual(choiceA.last.commands, [
          { kind: lwCommandIds.setWindow, viewport: lwCommandIds.sessionViewport, len: 17,
            centre: 85, width: 40, functionByte: lwCommandIds.linear },
        ], `the A choice's packed commands: ${JSON.stringify(choiceA.last.commands)}`);
        // A's native apply and publication completed while the reply was
        // held: the counters and the physical bitmap carry A's own paint,
        // both read worker-side and pixel-side, never from the held reply.
        const aCounts = await lwCounts();
        assert.equal(aCounts.applyCalls, seedApply + 1, `the A apply count: ${JSON.stringify(aCounts)}`);
        assert.deepEqual(aCounts.publishOutcomes, ["true", "true"],
          `the A publisher outcomes: ${JSON.stringify(aCounts.publishOutcomes)}`);
        const aWitness = await waveWitness(canvasId, 1, seedRevision);
        const aRevision = aWitness.snapshot.canvasRevision;
        const aPixels = await lwReadPoints(canvasId, aWitness.dom.hash, [{ x: 56, y: 24 }]);
        assert.deepEqual(aPixels.reads[0], { x: 56, y: 24, r: 131, g: 131, b: 131, a: 255 },
          `A's painted byte at the first point: ${JSON.stringify(aPixels.reads[0])}`);
        // The held notice names A's own original reply by its request id,
        // with A's actual accepted readback and producer facts: the hold
        // exists only after A's native apply and publication.
        assert.equal(armed.held.requestId, choiceA.last.id,
          `the held notice does not name A's own reply: ${JSON.stringify({ held: armed.held, aPost: choiceA.last })}`);
        assert.deepEqual(armed.held.presentation, { centre: 85, width: 40, invert: false },
          `the held reply's actual readback: ${JSON.stringify(armed.held)}`);
        assert.equal(armed.held.observedIndex, 1, `the held reply's producer index: ${JSON.stringify(armed.held)}`);
        assert.equal(armed.held.observedRevision, aRevision,
          `the held reply's producer revision: ${JSON.stringify({ held: armed.held, aRevision })}`);
        assert.ok(armed.held.eventsBytes > 0, `the held reply's drained ring: ${JSON.stringify(armed.held)}`);
        // The baselines while A is held and before B: no settled notice or
        // batch notice exists at all, and A's own promise is still
        // pending.
        const aRing = await page.evaluate(`(() => window.__lwRing.slice())()`);
        const aSettledCount = await page.evaluate(`(() => window.__lwSettled.length)()`);
        const aBatchCount = await page.evaluate(`(() => window.__lwBatches.length)()`);
        const aShowPosts = await page.evaluate(`(() => window.__lwPosts.filter((post) => post.type === "show").length)()`);
        // A's own interval hid nothing beside the seed: its delegated show
        // and decode counts and its posted-show count still equal the
        // captured seed baselines, so an unintended show or decode caused
        // by A cannot pass behind the B-vs-A comparisons.
        assert.equal(aCounts.showCalls, seedCounts.showCalls,
          `A delegated an additional show: ${JSON.stringify({ a: aCounts, seed: seedCounts })}`);
        assert.equal(aCounts.decodes, seedCounts.decodes,
          `A submitted an additional decode: ${JSON.stringify({ a: aCounts, seed: seedCounts })}`);
        assert.equal(aShowPosts, seedShowPosts,
          `A posted a show: ${JSON.stringify({ a: aShowPosts, seed: seedShowPosts })}`);
        assert.equal(await page.evaluate(`(() => window.__lwACount)()`), 0,
          `A's promise settled while its reply was held`);
        assert.equal(aSettledCount, 0, `a settled notice arrived while A was held: ${JSON.stringify(aSettledCount)}`);
        // B's reset, issued in a LATER animation frame while A's reply is
        // still held. B is never paused: it posts, applies, publishes and
        // settles its own reply normally.
        const bOutcome = await page.evaluate(`(async () => {
          await new Promise((resolve) => requestAnimationFrame(resolve));
          const result = await window.__lwRace(
            window.__video.setPresentation({ window: { centre: 128, width: 256 }, invert: false }), 90_000,
            "the B reset did not settle within the correctness deadline");
          const posts = window.__lwPosts.filter((post) => post.type === "presentation");
          return { bPost: posts.at(-1) ?? null, bPostCount: posts.length,
            presentation: { ...result.presentation }, presentedIndex: result.presentedIndex,
            error: result.error === undefined ? null : { code: result.error.code, message: result.error.message } };
        })()`);
        assert.equal(bOutcome.bPostCount, 2, `B's reset did not post once more: ${JSON.stringify(bOutcome.bPostCount)}`);
        assert.ok(bOutcome.bPost !== null && Array.isArray(bOutcome.bPost.commands),
          `B's posted request: ${JSON.stringify(bOutcome.bPost)}`);
        assert.deepEqual(bOutcome.bPost.commands, [
          { kind: lwCommandIds.setWindow, viewport: lwCommandIds.sessionViewport, len: 17,
            centre: 128, width: 256, functionByte: lwCommandIds.linear },
          { kind: lwCommandIds.setInvert, viewport: lwCommandIds.sessionViewport, len: 1,
            invertByte: lwCommandIds.identity },
        ], `B's reset's packed commands: ${JSON.stringify(bOutcome.bPost.commands)}`);
        assert.deepEqual(bOutcome.presentation, { centre: 128, width: 256, invert: false },
          `B's accepted owner: ${JSON.stringify(bOutcome)}`);
        assert.equal(bOutcome.presentedIndex, 1, `B's claimable index: ${JSON.stringify(bOutcome)}`);
        assert.equal(bOutcome.error, null, `B named an error: ${JSON.stringify(bOutcome)}`);
        // The held notice names A's own original reply by its request id,
        // with A's actual accepted readback, producer index and revision:
        // the hold exists only after A's native apply and publication.
        assert.equal(armed.held.requestId, choiceA.last.id,
          `the held notice does not name A's own reply: ${JSON.stringify({ held: armed.held, aPost: choiceA.last })}`);
        assert.deepEqual(armed.held.presentation, { centre: 85, width: 40, invert: false },
          `the held reply's actual readback: ${JSON.stringify(armed.held)}`);
        assert.equal(armed.held.observedIndex, 1, `the held reply's producer index: ${JSON.stringify(armed.held)}`);
        assert.equal(armed.held.observedRevision, aRevision,
          `the held reply's producer revision: ${JSON.stringify({ held: armed.held, aRevision })}`);
        assert.ok(armed.held.eventsBytes > 0, `the held reply's drained ring: ${JSON.stringify(armed.held)}`);
        // B's own settled reply is the LAST one, not A's: the hold kept
        // A's reply back, so only B's has arrived.
        const bSettled = await page.evaluate(`(() => window.__lwSettled.at(-1) ?? null)()`);
        assert.equal(bSettled?.requestId, bOutcome.bPost.id,
          `B's settled reply is not the last one: ${JSON.stringify(bSettled)}`);
        assert.deepEqual(bSettled.presentation, { centre: 128, width: 256, invert: false },
          `B's settled readback: ${JSON.stringify(bSettled)}`);
        assert.equal(bSettled.observedIndex, 1, `B's settled index: ${JSON.stringify(bSettled)}`);
        assert.ok(bSettled.observedRevision > aRevision,
          `B's revision is not newer than A's own: ${JSON.stringify({ b: bSettled, a: aRevision })}`);
        const bWitness = await waveWitness(canvasId, 1, aRevision);
        const bRevision = bWitness.snapshot.canvasRevision;
        // B's actual paint is the restored identity 85 at the oracle
        // point, hash-qualified to B's own publication.
        const bPixels = await lwReadPoints(canvasId, bWitness.dom.hash, [{ x: 56, y: 24 }]);
        assert.deepEqual(bPixels.reads[0], { x: 56, y: 24, r: 85, g: 85, b: 85, a: 255 },
          `B's painted byte at the first point: ${JSON.stringify(bPixels.reads[0])}`);
        const bState = await lwState();
        assert.equal(bState.voiCenter, 128, `the native centre after B: ${JSON.stringify(bState)}`);
        assert.equal(bState.voiWidth, 256, `the native width after B: ${JSON.stringify(bState)}`);
        assert.equal(bState.invert, false, `the native invert after B: ${JSON.stringify(bState)}`);
        assert.equal(bState.selection, 1, `the native selection after B: ${JSON.stringify(bState)}`);
        const bGetter = await page.evaluate(`(() => ({ ...window.__video.presentation }))()`);
        assert.deepEqual(bGetter, { centre: 128, width: 256, invert: false },
          `the public getter after B: ${JSON.stringify(bGetter)}`);
        // B's own counters: its apply and publisher true beside A's, with
        // no additional show or decode from the choices.
        const bCounts = await lwCounts();
        assert.equal(bCounts.applyCalls, aCounts.applyCalls + 1,
          `the apply count after B: ${JSON.stringify(bCounts)}`);
        assert.deepEqual(bCounts.publishOutcomes, ["true", "true", "true"],
          `the publisher outcomes after B: ${JSON.stringify(bCounts.publishOutcomes)}`);
        assert.equal(bCounts.showCalls, aCounts.showCalls,
          `a choice delegated an additional show: ${JSON.stringify(bCounts)}`);
        assert.equal(bCounts.decodes, aCounts.decodes,
          `a choice submitted a decode: ${JSON.stringify(bCounts)}`);
        const bShowPosts = await page.evaluate(`(() => window.__lwPosts.filter((post) => post.type === "show").length)()`);
        assert.equal(bShowPosts, aShowPosts, `a choice posted a show`);
        // A is still held: its settled notice and batch notice never
        // arrived while the hold existed, so the only settled notices are
        // the pre-hold ones plus B's own.
        assert.equal(await page.evaluate(`(() => window.__lwSettled.length)()`), aSettledCount + 1,
          `an extra settled notice arrived while A was held`);
        assert.equal(await page.evaluate(`(() => window.__lwSettled
          .filter((notice) => notice.requestId === ${JSON.stringify(choiceA.last.id)}).length)()`), 0,
          `A's held reply reached the consumer during the hold`);
        assert.equal(await page.evaluate(`(() => window.__lwBatches.length)()`), aBatchCount + 1,
          `an unexpected batch notice count while A was held`);
        // The ENTIRE public ring history is captured immediately BEFORE the
        // release, including B's own records: the release comparison below
        // is against this full prefix, not the pre-B snapshot alone.
        const heldRing = await page.evaluate(`(() => window.__lwRing.slice())()`);
        assert.ok(heldRing.length >= aRing.length,
          `the ring history lost records during the hold: ${JSON.stringify({ a: aRing.length, held: heldRing.length })}`);
        assert.deepEqual(heldRing.slice(0, aRing.length), aRing,
          `the pre-hold named history was disturbed during the hold: ${JSON.stringify(heldRing.slice(0, aRing.length))}`);
        // The exact original A reply is released ONCE: the acknowledgement
        // is awaited, then the original reply object is forwarded exactly
        // once through the same posting the shell consumes.
        const release = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const ack = window.__lwWait(worker, "the lw8released acknowledgement timed out", 30_000,
            (data) => data?.op === "lw8released");
          worker.postMessage({ op: "lw8release" });
          return await ack;
        })()`);
        assert.equal(release.hadHold, true, `the release found no held reply: ${JSON.stringify(release)}`);
        assert.equal(release.nonce, 1, `the release nonce: ${JSON.stringify(release)}`);
        // A's own original promise settles its own success exactly once,
        // with its own ACTUAL returned public result, not the wrapper
        // notice and not the current getter.
        const aOutcome = await page.evaluate(`(async () => {
          const settled = await window.__lwRace(window.__lwASettled, 90_000,
            "A's held reply did not settle within the correctness deadline");
          return { settled, count: window.__lwACount };
        })()`);
        assert.equal(aOutcome.settled.ok, true,
          `A's released reply did not settle success: ${JSON.stringify(aOutcome.settled)}`);
        assert.equal(aOutcome.count, 1, `A settled more than once: ${aOutcome.count}`);
        // The public result's OWN presentation is A's historical accepted
        // readback 85/40/off with no error. Its presentedIndex is NULL for
        // this LATE public result: production requalifies admissibility
        // against the newer canvas revision B already established, so the
        // released older success cannot claim an index even though the
        // original producer notice carried index1. The notice's index and
        // revision are the wrapper witness asserted above, not the public
        // result's own admissibility, and no public revision field exists.
        assert.deepEqual(aOutcome.settled.result.presentation, { centre: 85, width: 40, invert: false },
          `A's own public result readback: ${JSON.stringify(aOutcome.settled)}`);
        assert.equal(aOutcome.settled.result.presentedIndex, null,
          `A's late public result's admissibility against the newer revision: ${JSON.stringify(aOutcome.settled)}`);
        assert.equal(aOutcome.settled.result.error, null,
          `A's own public result named an error: ${JSON.stringify(aOutcome.settled)}`);
        // The delivered reply reached the consumer exactly once, named by
        // A's own request id, with A's actual readback, index and
        // revision.
        const delivered = await page.evaluate(`(() => window.__lwSettled
          .filter((notice) => notice.requestId === ${JSON.stringify(choiceA.last.id)}).at(-1) ?? null)()`);
        assert.ok(delivered !== null, `A's released reply never reached the consumer`);
        assert.deepEqual(delivered.presentation, { centre: 85, width: 40, invert: false },
          `A's delivered reply's readback: ${JSON.stringify(delivered)}`);
        assert.equal(delivered.observedIndex, 1,
          `A's delivered reply's producer index: ${JSON.stringify(delivered)}`);
        assert.equal(delivered.observedRevision, aRevision,
          `A's delivered reply's producer revision: ${JSON.stringify(delivered)}`);
        assert.equal(await page.evaluate(`(() => window.__lwSettled
          .filter((notice) => notice.requestId === ${JSON.stringify(choiceA.last.id)}).length)()`), 1,
          `A's reply was delivered more than once`);
        // A's own original decoded batch is compared against the public
        // onEvents appended suffix by the existing named-batch policy: the
        // full heldRing prefix (the seed's and B's own records included)
        // is preserved, A's records append exactly once as the exact
        // original decoded batch, and no duplicate seq or prior record
        // identity is replayed. Counting one A diagnostic notice was never
        // public delivery proof, and A's records keep their own seq and
        // content whatever the transport order was.
        await lwRequireBatch(heldRing, choiceA.last.id,
          "A's released original batch");
        // After the release the final show, decode and posted-show counts
        // still equal B's own: A and the late-release interval hid no
        // unintended show or decode either.
        const endCounts = await lwCounts();
        assert.equal(endCounts.showCalls, bCounts.showCalls,
          `the released A reply delegated an additional show: ${JSON.stringify({ end: endCounts, b: bCounts })}`);
        assert.equal(endCounts.decodes, bCounts.decodes,
          `the released A reply submitted a decode: ${JSON.stringify({ end: endCounts, b: bCounts })}`);
        const endShowPosts = await page.evaluate(`(() => window.__lwPosts.filter((post) => post.type === "show").length)()`);
        assert.equal(endShowPosts, bShowPosts, `the released A reply posted a show`);
        // The latest-accepted fence holds: the getter stays B's newer
        // readback and the physical association stays B's newer one. The
        // released A reply settles A's own result but cannot rewind
        // either.
        const endGetter = await page.evaluate(`(() => ({ ...window.__video.presentation }))()`);
        assert.deepEqual(endGetter, { centre: 128, width: 256, invert: false },
          `the released A reply rewound the public getter: ${JSON.stringify(endGetter)}`);
        const endState = await lwState();
        assert.equal(endState.voiCenter, 128, `the native centre after the release: ${JSON.stringify(endState)}`);
        assert.equal(endState.voiWidth, 256, `the native width after the release: ${JSON.stringify(endState)}`);
        assert.equal(endState.invert, false, `the native invert after the release: ${JSON.stringify(endState)}`);
        const endWitness = await lwRawWitness(canvasId);
        assert.equal(endWitness.snapshot.presentedIndex, 1,
          `the physical association was not the current publication's: ${JSON.stringify(endWitness.snapshot)}`);
        assert.equal(endWitness.snapshot.canvasRevision, bRevision,
          `the released A reply moved the producer revision: ${JSON.stringify({ before: bRevision, after: endWitness.snapshot })}`);
        assert.equal(endWitness.dom.hash, bWitness.dom.hash,
          `the released A reply changed the physical bitmap: ${JSON.stringify({ before: bWitness.dom.hash, after: endWitness.dom.hash })}`);
        // The source's public state survived the whole held path: the
        // deep-copied metadata and the explicit range still equal their
        // independent seed snapshots.
        const endSourceState = await captureSourceState();
        assert.deepEqual(endSourceState.metadata, seedSourceState.metadata,
          `the source's metadata moved through the held path: ${JSON.stringify({ seed: seedSourceState.metadata, end: endSourceState.metadata })}`);
        assert.deepEqual(endSourceState.range, seedSourceState.range,
          `the source's public range moved through the held path: ${JSON.stringify({ seed: seedSourceState.range, end: endSourceState.range })}`);
        const sameSource = await page.evaluate(`(() => window.__video === window.__lwRow.source)()`);
        assert.equal(sameSource, true, `the source instance moved`);
        const endErrors = await page.evaluate(`(() => window.__lwErrors.slice())()`);
        assert.deepEqual(endErrors, [], `a local error was emitted: ${JSON.stringify(endErrors)}`);
      } catch (error) {
        primaryError = error;
      } finally {
        cleanupProblem = await lwRowCleanup();
      }
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-lw cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    });

    /**
     * ROW6, LW8b: the successful-A-then-failed-B shape. A's real accepted
     * window choice runs to completion: its native apply succeeds, its
     * actual publication paints the bitmap 131/0, and its own original
     * SUCCESSFUL reply is held by the existing OPT-IN wrapper hold after
     * the paint but before the main consumer sees it. Before B, the
     * existing LW7 real pre-write blit throw is armed, so B's partial
     * invert on the later real page turn accepts the newer native owner,
     * fails its own publication the same real way, RESOLVES with its
     * accepted state and a null index, and moves the producer's logical
     * revision past A's. The saved exact A decoded batch is appended only
     * by A's release, so the ENTIRE ring history captured immediately
     * before the release, B's records included (none: a failed publication
     * drains nothing), must be the lwRequireBatch prefix. Releasing A
     * settles A's public promise with its historical readback, a null
     * index under B's newer revision and no error, and the stale A
     * association must not be revived. The behavioral discriminator is the
     * same-index retry: the nulled private association forces the public
     * show to POST, delegate exactly one native show with zero decode
     * submissions and paint the accepted B bytes at the named points,
     * while the getter stays B, no second error fires, and the metadata,
     * range and source stay unchanged. The final snapshot stays the
     * wrapper/native witness beside the physical bitmap, never a direct
     * private getter.
     */
    await check("LW8b the accepted window choice's own original successful reply is held after its actual paint but before the main consumer, the later invert choice under the armed real pre-write throw accepts and fails the same real way with a resolving accepted state, the getter follows the newer accepted owner while the physical bitmap stays the original owner's, releasing the exact reply settles the historical result without reviving the association, and the same-index retry posts once and paints the accepted bytes through the nulled association", async () => {
      const canvasId = "lw8bHeldFailedReply";
      let primaryError = null;
      let cleanupProblem = null;
      try {
        const loaded = await lwOpenSource(canvasId, "/lw8.mjs");
        const lwCommandIds = await lwCommandBytes();
        assert.equal(loaded.samples, FRAMES, `the lw source's samples: ${JSON.stringify(loaded)}`);
        // The same fixed fixture colour contract the LW5, LW7 and LW8a rows
        // qualify: the identity RAWH264 stream declares no colour
        // description, the absent declaration that selects the route's
        // PS3.3 partial-601 fallback, read from the accepted source's own
        // metadata.
        assert.equal(loaded.metadata.colour, null,
          `the identity stream's colour declaration: ${JSON.stringify(loaded.metadata)}`);
        // The public source-state baselines through the actual API, deep
        // copies an in-place mutation cannot alias, with an explicit
        // non-null range containing the seed.
        await page.evaluate(`(() => window.__video.setFrameRange([1, 8]))()`);
        const captureSourceState = () => page.evaluate(`(() => ({
          metadata: JSON.parse(JSON.stringify(window.__video.metadata ?? null,
            (_key, item) => (typeof item === "bigint" ? item.toString() : item))),
          range: (() => { const r = window.__video.frameRange;
            return r === null ? null : [r[0], r[1]]; })() }))()`);
        const seedSourceState = await captureSourceState();
        assert.ok(seedSourceState.metadata !== null && typeof seedSourceState.metadata === "object",
          `the accepted source's metadata: ${JSON.stringify(seedSourceState)}`);
        assert.deepEqual(seedSourceState.range, [1, 8],
          `the seeded public frame range: ${JSON.stringify(seedSourceState)}`);
        // The shown seed frame1 under the native 128/256/off, qualified
        // before anything is armed or held.
        const seedShow = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(1);
          const request = window.__lwPosts.filter((post) => post.type === "show").at(-1) ?? null;
          await window.__lwRace(promise, 90_000,
            "the seed show did not settle within the correctness deadline");
          return { shownIndex: window.__video.shownIndex, request };
        })()`);
        assert.equal(seedShow.shownIndex, 1, `the seed show settled on ${JSON.stringify(seedShow)}`);
        assert.ok(seedShow.request?.type === "show" && seedShow.request.index === 1,
          `the seed show's posted request: ${JSON.stringify(seedShow.request)}`);
        const seedCounts = await lwCounts();
        assert.equal(seedCounts.openedLog?.length, 1, `the opened log: ${JSON.stringify(seedCounts.openedLog)}`);
        const seedEpoch = seedCounts.openedLog[0].epoch;
        assert.equal(seedShow.request.epoch, seedEpoch,
          `the seed show was not issued under the accepted epoch: ${JSON.stringify(seedShow.request)}`);
        const seedWitness = await waveWitness(canvasId, 1, null);
        const seedRevision = seedWitness.snapshot.canvasRevision;
        assert.equal(typeof seedRevision, "number", `the seed's producer revision: ${JSON.stringify(seedWitness.snapshot)}`);
        assert.equal(seedWitness.dom.opaque, seedWitness.dom.total,
          `the seed publication is not fully opaque: ${JSON.stringify(seedWitness.dom)}`);
        const seedState = await lwState();
        assert.equal(seedState.voiCenter, 128, `the seed's native centre: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.voiWidth, 256, `the seed's native width: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.invert, false, `the seed's native invert flag: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.selection, 1, `the seed's native selection: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.numSlices, 60, `the seed's native slice count: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.initializerCalls, 1, `the initializer count: ${JSON.stringify(seedState)}`);
        const seedApply = seedCounts.applyCalls;
        assert.equal(seedCounts.showCalls, 1, `the seed's delegated show count: ${JSON.stringify(seedCounts)}`);
        assert.ok(seedCounts.decodes > 0, `the seed's decode submissions: ${JSON.stringify(seedCounts)}`);
        assert.deepEqual(seedCounts.publishOutcomes, ["true"],
          `the seed's publisher outcomes: ${JSON.stringify(seedCounts.publishOutcomes)}`);
        // The posted-show baseline captured BEFORE anything is armed or
        // held, beside the seeded counters, so the held A interval cannot
        // hide a posted show behind a later capture.
        const seedShowPosts = await page.evaluate(
          `(() => window.__lwPosts.filter((post) => post.type === "show").length)()`);
        // The pre-arm blit-patch baseline: the wrapper's lexical planted
        // flag is still false and the patch's call count is its own
        // baseline, whatever the seed show already blitted through it.
        const preArmCounts = await lwCounts();
        assert.equal(preArmCounts.lwPlantedRan, false,
          `the planted blit branch ran before the arm: ${JSON.stringify(preArmCounts)}`);
        assert.equal(typeof preArmCounts.lwPatchedCalls, "number",
          `the blit patch call baseline: ${JSON.stringify(preArmCounts)}`);
        // A's promise counters are installed, the OPT-IN hold is armed,
        // and only THEN is A issued: the hold captures A's own original
        // successful reply after the native apply and publication completed
        // but before the main consumer sees it, so A's own promise stays
        // pending until the row releases it.
        const armed = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const armedAck = window.__lwWait(worker, "the lw8armed acknowledgement timed out", 30_000,
            (data) => data?.op === "lw8armed");
          worker.postMessage({ op: "lw8arm" });
          await armedAck;
          const promise = window.__video.setPresentation({ window: { centre: 85, width: 40 } });
          window.__lwACount = 0;
          // The success and failure handlers capture A's own ACTUAL
          // returned public result, not a wrapper notice and not the
          // current getter: whatever the main consumer settles A's promise
          // with is exactly what this records.
          window.__lwASettled = promise.then(
            (result) => { window.__lwACount += 1;
              return { ok: true,
                result: { presentation: { ...result.presentation },
                  presentedIndex: result.presentedIndex,
                  error: result.error === undefined ? null
                    : { code: result.error.code, message: result.error.message } } }; },
            (error) => { window.__lwACount += 1;
              return { ok: false, code: error.code, message: String(error.message ?? error) } });
          const held = await window.__lwWait(worker, "the lw8 held-reply notice never arrived", 60_000,
            (data) => data?.op === "lw8held");
          // A's own posted request, read after the held notice: the flush
          // ran on the animation frame, so the post exists by now.
          const posts = window.__lwPosts.filter((post) => post.type === "presentation");
          const aPost = posts.at(-1) ?? null;
          return { aPost, postCount: posts.length, held };
        })()`);
        const choiceA = { last: armed.aPost };
        assert.equal(armed.postCount, 1,
          `the A choice did not post exactly one request: ${JSON.stringify(armed.postCount)}`);
        assert.ok(choiceA.last !== null && Array.isArray(choiceA.last.commands),
          `A's posted request: ${JSON.stringify(choiceA.last)}`);
        assert.deepEqual(choiceA.last.commands, [
          { kind: lwCommandIds.setWindow, viewport: lwCommandIds.sessionViewport, len: 17,
            centre: 85, width: 40, functionByte: lwCommandIds.linear },
        ], `the A choice's packed commands: ${JSON.stringify(choiceA.last.commands)}`);
        // The held notice names A's own original reply by its request id,
        // with A's actual accepted readback, producer index and revision:
        // the hold exists only after A's native apply and publication.
        assert.equal(armed.held.requestId, choiceA.last.id,
          `the held notice does not name A's own reply: ${JSON.stringify({ held: armed.held, aPost: choiceA.last })}`);
        assert.deepEqual(armed.held.presentation, { centre: 85, width: 40, invert: false },
          `the held reply's actual readback: ${JSON.stringify(armed.held)}`);
        assert.equal(armed.held.observedIndex, 1, `the held reply's producer index: ${JSON.stringify(armed.held)}`);
        assert.ok(armed.held.eventsBytes > 0, `the held reply's drained ring: ${JSON.stringify(armed.held)}`);
        // A's native apply and publication completed while the reply was
        // held: the counters and the physical bitmap carry A's own paint,
        // both read worker-side and pixel-side, never from the held reply.
        const aCounts = await lwCounts();
        assert.equal(aCounts.applyCalls, seedApply + 1, `the A apply count: ${JSON.stringify(aCounts)}`);
        assert.deepEqual(aCounts.publishOutcomes, ["true", "true"],
          `the A publisher outcomes: ${JSON.stringify(aCounts.publishOutcomes)}`);
        assert.equal(aCounts.lwPlantedRan, false,
          `the planted pre-write branch ran during A: ${JSON.stringify(aCounts)}`);
        // A's own successful publication blits once through the patch, so
        // the call delta is exactly one while the planted branch, which is
        // armed only later for B, never ran: the flag stays false.
        assert.equal(aCounts.lwPatchedCalls, preArmCounts.lwPatchedCalls + 1,
          `the planted blit branch's call delta for A: ${JSON.stringify({ before: preArmCounts.lwPatchedCalls, after: aCounts.lwPatchedCalls })}`);
        const aWitness = await waveWitness(canvasId, 1, seedRevision);
        const aRevision = aWitness.snapshot.canvasRevision;
        const aPixels = await lwReadPoints(canvasId, aWitness.dom.hash,
          [{ x: 56, y: 24 }, { x: 40, y: 24 }]);
        assert.deepEqual(aPixels.reads[0], { x: 56, y: 24, r: 131, g: 131, b: 131, a: 255 },
          `A's painted byte at the first point: ${JSON.stringify(aPixels.reads[0])}`);
        assert.deepEqual(aPixels.reads[1], { x: 40, y: 24, r: 0, g: 0, b: 0, a: 255 },
          `A's painted byte at the second point: ${JSON.stringify(aPixels.reads[1])}`);
        // A's own promise is still pending: the hold kept its reply back,
        // and a held FAILED publication never exists, so the held notice's
        // own success facts above are the only captured copy.
        assert.equal(await page.evaluate(`(() => window.__lwACount)()`), 0,
          `A's promise settled while its reply was held`);
        // A's own interval hid nothing beside the seed: its delegated show
        // and decode counts and its posted-show count still equal the
        // captured seed baselines, so an unintended show or decode caused
        // by A cannot pass behind the B-vs-A comparisons.
        const aShowPosts = await page.evaluate(`(() => window.__lwPosts.filter((post) => post.type === "show").length)()`);
        assert.equal(aCounts.showCalls, seedCounts.showCalls,
          `A delegated an additional show: ${JSON.stringify({ a: aCounts, seed: seedCounts })}`);
        assert.equal(aCounts.decodes, seedCounts.decodes,
          `A submitted an additional decode: ${JSON.stringify({ a: aCounts, seed: seedCounts })}`);
        assert.equal(aShowPosts, seedShowPosts,
          `A posted a show: ${JSON.stringify({ a: aShowPosts, seed: seedShowPosts })}`);
        // A's own ring history before B, the prefix B must preserve.
        const aRing = await page.evaluate(`(() => window.__lwRing.slice())()`);
        // The existing real pre-write throw is armed BEFORE B's partial
        // invert, so only B's publication fails: the arm and armed notices
        // are registered before the stimulus.
        const armedBlit = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const wait = window.__lwWait(worker, "the d2 arm notice timed out", 30_000,
            (data) => data?.op === "d2armed");
          worker.postMessage({ type: "d2arm" });
          return await wait;
        })()`);
        assert.equal(armedBlit?.op, "d2armed", `the pre-write arm notice: ${JSON.stringify(armedBlit)}`);
        // B's real page turn with a partial invert: B accepts the newer
        // native owner, its own publication fails the same real armed way,
        // and B's public promise RESOLVES with its own accepted state, a
        // null presented index and the publication's own error0. B is never
        // paused: it posts, applies, publishes, fails and settles its own
        // reply normally.
        const bOutcome = await page.evaluate(`(async () => {
          await new Promise((resolve) => requestAnimationFrame(resolve));
          const result = await window.__lwRace(
            window.__video.setPresentation({ invert: true }), 90_000,
            "the B choice did not settle within the correctness deadline");
          const posts = window.__lwPosts.filter((post) => post.type === "presentation");
          return { bPost: posts.at(-1) ?? null, bPostCount: posts.length,
            presentation: { ...result.presentation }, presentedIndex: result.presentedIndex,
            error: result.error === undefined ? null : { code: result.error.code, message: result.error.message } };
        })()`);
        assert.equal(bOutcome.bPostCount, 2, `B's choice did not post once more: ${JSON.stringify(bOutcome.bPostCount)}`);
        assert.ok(bOutcome.bPost !== null && Array.isArray(bOutcome.bPost.commands),
          `B's posted request: ${JSON.stringify(bOutcome.bPost)}`);
        assert.deepEqual(bOutcome.bPost.commands, [
          { kind: lwCommandIds.setInvert, viewport: lwCommandIds.sessionViewport, len: 1,
            invertByte: lwCommandIds.inverse },
        ], `B's choice's packed commands: ${JSON.stringify(bOutcome.bPost.commands)}`);
        assert.deepEqual(bOutcome.presentation, { centre: 85, width: 40, invert: true },
          `B's accepted owner: ${JSON.stringify(bOutcome)}`);
        assert.equal(bOutcome.presentedIndex, null, `B's claimable index: ${JSON.stringify(bOutcome)}`);
        assert.deepEqual(bOutcome.error, { code: 0, message: "canvas blit failed" },
          `B's own error: ${JSON.stringify(bOutcome)}`);
        // B's own settled reply is the LAST one, not A's: the hold kept
        // A's reply back, so only B's has arrived, with B's own logical
        // revision newer than A's own.
        const bSettled = await page.evaluate(`(() => window.__lwSettled.at(-1) ?? null)()`);
        assert.equal(bSettled?.requestId, bOutcome.bPost.id,
          `B's settled reply is not the last one: ${JSON.stringify(bSettled)}`);
        assert.deepEqual(bSettled.presentation, { centre: 85, width: 40, invert: true },
          `B's settled readback: ${JSON.stringify(bSettled)}`);
        assert.equal(bSettled.observedIndex, null, `B's settled index: ${JSON.stringify(bSettled)}`);
        assert.ok(bSettled.observedRevision > aRevision,
          `B's revision is not newer than A's own: ${JSON.stringify({ b: bSettled, a: aRevision })}`);
        assert.deepEqual(bSettled.error, "canvas blit failed",
          `B's settled sentence: ${JSON.stringify(bSettled)}`);
        // B's own counters: its apply and its actual publisher throw beside
        // A's, with no additional show or decode from the choices. The
        // planted branch's lexical facts witness B's failure causally.
        const bCounts = await lwCounts();
        assert.equal(bCounts.applyCalls, aCounts.applyCalls + 1,
          `the apply count after B: ${JSON.stringify(bCounts)}`);
        assert.equal(bCounts.applyLast, 1, `the B applied command count: ${JSON.stringify(bCounts)}`);
        assert.deepEqual(bCounts.publishOutcomes, ["true", "true", "throw:canvas blit failed"],
          `the publisher outcomes after B: ${JSON.stringify(bCounts.publishOutcomes)}`);
        assert.equal(bCounts.lwPlantedRan, true,
          `the planted pre-write branch did not run for B: ${JSON.stringify(bCounts)}`);
        assert.equal(bCounts.lwPatchedCalls, aCounts.lwPatchedCalls + 1,
          `the planted blit branch's call delta for B: ${JSON.stringify({ before: aCounts.lwPatchedCalls, after: bCounts.lwPatchedCalls })}`);
        assert.equal(bCounts.showCalls, aCounts.showCalls,
          `a choice delegated an additional show: ${JSON.stringify(bCounts)}`);
        assert.equal(bCounts.decodes, aCounts.decodes,
          `a choice submitted a decode: ${JSON.stringify(bCounts)}`);
        const bShowPosts = await page.evaluate(`(() => window.__lwPosts.filter((post) => post.type === "show").length)()`);
        assert.equal(bShowPosts, aShowPosts, `a choice posted a show`);
        // B's own onError fired exactly once beside no other: the error
        // history is exactly the one failed publication's own sentence.
        const bErrors = await page.evaluate(`(() => window.__lwErrors.slice())()`);
        assert.deepEqual(bErrors, [{ code: 0, message: "canvas blit failed" }],
          `the source's own error events after B: ${JSON.stringify(bErrors)}`);
        // B's failed publication drained no ring: no batch notice exists at
        // all under any request id, and the public named history keeps
        // A's records unchanged while the hold keeps A's reply back.
        const bBatchCount = await page.evaluate(`(() => window.__lwBatches.length)()`);
        assert.equal(bBatchCount, 0, `an unexpected batch notice count while A is held: ${JSON.stringify(bBatchCount)}`);
        assert.equal(await page.evaluate(`(() => window.__lwSettled
          .filter((notice) => notice.requestId === ${JSON.stringify(choiceA.last.id)}).length)()`), 0,
          `A's held reply reached the consumer during the hold`);
        // The ENTIRE public ring history is captured immediately BEFORE the
        // release, including B's own records: the release comparison below
        // is against this full prefix, not the pre-B snapshot alone. B's
        // failed publication drained nothing, so this whole history is the
        // seed's and A's own records, and the released A batch must append
        // exactly onto it.
        const heldRing = await page.evaluate(`(() => window.__lwRing.slice())()`);
        assert.ok(heldRing.length >= aRing.length,
          `the ring history lost records during the hold: ${JSON.stringify({ a: aRing.length, held: heldRing.length })}`);
        assert.deepEqual(heldRing.slice(0, aRing.length), aRing,
          `the pre-hold named history was disturbed during the hold: ${JSON.stringify(heldRing.slice(0, aRing.length))}`);
        // The getter follows the newest ACCEPTED owner, B's, and the
        // physical bitmap stays A's original successful one: B's failed
        // publication owns the logical state but never painted.
        const bGetter = await page.evaluate(`(() => ({ ...window.__video.presentation }))()`);
        assert.deepEqual(bGetter, { centre: 85, width: 40, invert: true },
          `the public getter after B: ${JSON.stringify(bGetter)}`);
        const bState = await lwState();
        assert.equal(bState.voiCenter, 85, `the native centre after B: ${JSON.stringify(bState)}`);
        assert.equal(bState.voiWidth, 40, `the native width after B: ${JSON.stringify(bState)}`);
        assert.equal(bState.invert, true, `the native invert after B: ${JSON.stringify(bState)}`);
        assert.equal(bState.selection, 1, `the native selection after B: ${JSON.stringify(bState)}`);
        const bWitness = await lwRawWitness(canvasId);
        assert.equal(bWitness.snapshot.presentedIndex, null,
          `the unpainted bitmap's producer index after B: ${JSON.stringify(bWitness.snapshot)}`);
        assert.equal(bWitness.snapshot.canvasRevision, bSettled.observedRevision,
          `the producer revision after B: ${JSON.stringify(bWitness.snapshot)}`);
        assert.equal(bWitness.dom.hash, aWitness.dom.hash,
          `B's failed publication changed the physical bitmap: ${JSON.stringify({ before: aWitness.dom.hash, after: bWitness.dom.hash })}`);
        // The exact original A reply is released ONCE: the acknowledgement
        // is awaited, then the original reply object is forwarded exactly
        // once through the same posting the shell consumes.
        const release = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const ack = window.__lwWait(worker, "the lw8released acknowledgement timed out", 30_000,
            (data) => data?.op === "lw8released");
          worker.postMessage({ op: "lw8release" });
          return await ack;
        })()`);
        assert.equal(release.hadHold, true, `the release found no held reply: ${JSON.stringify(release)}`);
        assert.equal(release.nonce, 1, `the release nonce: ${JSON.stringify(release)}`);
        // A's own original promise settles its own success exactly once,
        // with its own ACTUAL returned public result, not the wrapper
        // notice and not the current getter. The public result's OWN
        // presentation is A's historical accepted readback 85/40/off with
        // no error, and its presentedIndex is NULL for this LATE public
        // result: production requalifies admissibility against the newer
        // canvas revision B already established, so the released older
        // success cannot claim an index even though the original producer
        // notice carried index1. The notice's index and revision are the
        // wrapper witness asserted above, not the public result's own
        // admissibility.
        const aOutcome = await page.evaluate(`(async () => {
          const settled = await window.__lwRace(window.__lwASettled, 90_000,
            "A's held reply did not settle within the correctness deadline");
          return { settled, count: window.__lwACount };
        })()`);
        assert.equal(aOutcome.settled.ok, true,
          `A's released reply did not settle success: ${JSON.stringify(aOutcome.settled)}`);
        assert.equal(aOutcome.count, 1, `A settled more than once: ${aOutcome.count}`);
        assert.deepEqual(aOutcome.settled.result.presentation, { centre: 85, width: 40, invert: false },
          `A's own public result readback: ${JSON.stringify(aOutcome.settled)}`);
        assert.equal(aOutcome.settled.result.presentedIndex, null,
          `A's late public result's admissibility against the newer revision: ${JSON.stringify(aOutcome.settled)}`);
        assert.equal(aOutcome.settled.result.error, null,
          `A's own public result named an error: ${JSON.stringify(aOutcome.settled)}`);
        // A's released reply reached the consumer exactly once, named by
        // A's own request id, and the exact original A decoded batch is
        // compared against the public onEvents appended suffix by the
        // existing named-batch policy: the full heldRing prefix (the seed's
        // records included, B's failed publication having drained nothing)
        // is preserved, A's records append exactly once as the exact
        // original decoded batch, and no duplicate seq or prior record
        // identity is replayed. This is the once-only historical delivery
        // proof for a reply whose transport order was seed, then the
        // released A.
        await lwRequireBatch(heldRing, choiceA.last.id,
          "A's released original batch after B");
        // After the release the show, decode and posted-show counts still
        // equal B's own: the late-release interval hid no unintended show
        // or decode either.
        const endCounts = await lwCounts();
        assert.equal(endCounts.showCalls, bCounts.showCalls,
          `the released A reply delegated an additional show: ${JSON.stringify({ end: endCounts, b: bCounts })}`);
        assert.equal(endCounts.decodes, bCounts.decodes,
          `the released A reply submitted a decode: ${JSON.stringify({ end: endCounts, b: bCounts })}`);
        const endShowPosts = await page.evaluate(`(() => window.__lwPosts.filter((post) => post.type === "show").length)()`);
        assert.equal(endShowPosts, bShowPosts, `the released A reply posted a show`);
        // The latest-accepted fence holds: the getter stays B's newer
        // readback, and the released A reply cannot rewind it. The private
        // main association must remain NULL: the wrapper/native witness,
        // NOT a direct private getter, still names the producer's logical
        // newer revision with the null association B's failed publication
        // established, and the released A reply's own null admissibility
        // above proves it cannot claim an index.
        const endGetter = await page.evaluate(`(() => ({ ...window.__video.presentation }))()`);
        assert.deepEqual(endGetter, { centre: 85, width: 40, invert: true },
          `the released A reply rewound the public getter: ${JSON.stringify(endGetter)}`);
        const endState = await lwState();
        assert.equal(endState.voiCenter, 85, `the native centre after the release: ${JSON.stringify(endState)}`);
        assert.equal(endState.voiWidth, 40, `the native width after the release: ${JSON.stringify(endState)}`);
        assert.equal(endState.invert, true, `the native invert after the release: ${JSON.stringify(endState)}`);
        // The physical bitmap stays A's original successful bytes, the
        // producer's logical revision stays B's newer one and the
        // association stays null: the failed newer owner republished
        // nothing, and the released older success revived nothing.
        const endWitness = await lwRawWitness(canvasId);
        assert.equal(endWitness.snapshot.presentedIndex, null,
          `the released A reply revived the null association: ${JSON.stringify(endWitness.snapshot)}`);
        assert.equal(endWitness.snapshot.canvasRevision, bSettled.observedRevision,
          `the released A reply moved the producer revision: ${JSON.stringify({ before: bSettled.observedRevision, after: endWitness.snapshot })}`);
        assert.equal(endWitness.dom.hash, aWitness.dom.hash,
          `the released A reply changed the physical bitmap: ${JSON.stringify({ before: aWitness.dom.hash, after: endWitness.dom.hash })}`);
        // The source's public state survived the whole held path: the
        // deep-copied metadata and the explicit range still equal their
        // independent seed snapshots.
        const endSourceState = await captureSourceState();
        assert.deepEqual(endSourceState.metadata, seedSourceState.metadata,
          `the source's metadata moved through the held path: ${JSON.stringify({ seed: seedSourceState.metadata, end: endSourceState.metadata })}`);
        assert.deepEqual(endSourceState.range, seedSourceState.range,
          `the source's public range moved through the held path: ${JSON.stringify({ seed: seedSourceState.range, end: endSourceState.range })}`);
        const sameSource = await page.evaluate(`(() => window.__video === window.__lwRow.source)()`);
        assert.equal(sameSource, true, `the source instance moved`);
        // The behavioral no-revival discriminator: a public show of the
        // SAME index must POST, because the failed B revision nulled the
        // private association the duplicate fast path requires, and the
        // stale released A reply did not revive it. The show delegates
        // exactly one native video_show with zero decode submissions, and
        // its own real publication paints the accepted B bytes at the named
        // points, where the retained A owner would read 131 at the first
        // point and 0 at the second.
        const retryShow = await page.evaluate(`(async () => {
          const beforePosts = window.__lwPosts.filter((post) => post.type === "show").length;
          const promise = window.__video.setFrame(1);
          const posted = window.__lwPosts.filter((post) => post.type === "show").length;
          await window.__lwRace(promise, 90_000,
            "the same-index retry did not settle within the correctness deadline");
          return { beforePosts, posted, shownIndex: window.__video.shownIndex };
        })()`);
        assert.equal(retryShow.beforePosts, bShowPosts,
          `the show posts before the retry: ${JSON.stringify(retryShow)}`);
        assert.equal(retryShow.posted, bShowPosts + 1,
          `the same-index retry did not post through the nulled association: ${JSON.stringify(retryShow)}`);
        assert.equal(retryShow.shownIndex, 1, `the retry settled on ${JSON.stringify(retryShow)}`);
        const retryCounts = await lwCounts();
        assert.equal(retryCounts.showCalls, bCounts.showCalls + 1,
          `the retry did not delegate exactly one more show: ${JSON.stringify(retryCounts)}`);
        assert.equal(retryCounts.decodes, bCounts.decodes,
          `the retry submitted a decode: ${JSON.stringify(retryCounts)}`);
        // The retry's own real show reply painted the accepted B owner's
        // bytes at both named points, hash-qualified to the retry's own
        // publication: 124 at the first point where the retained A owner
        // would read 131, and 255 at the second where it would read 0.
        const retryWitness = await waveWitness(canvasId, 1, bSettled.observedRevision);
        const retryPixels = await lwReadPoints(canvasId, retryWitness.dom.hash,
          [{ x: 56, y: 24 }, { x: 40, y: 24 }]);
        assert.deepEqual(retryPixels.reads[0], { x: 56, y: 24, r: 124, g: 124, b: 124, a: 255 },
          `the retry's published byte at the first point: ${JSON.stringify(retryPixels.reads[0])}`);
        assert.deepEqual(retryPixels.reads[1], { x: 40, y: 24, r: 255, g: 255, b: 255, a: 255 },
          `the retry's published byte at the second point: ${JSON.stringify(retryPixels.reads[1])}`);
        // The getter stays B and the source's public state is unchanged:
        // the retry revived nothing stale and moved nothing public.
        const retryGetter = await page.evaluate(`(() => ({ ...window.__video.presentation }))()`);
        assert.deepEqual(retryGetter, { centre: 85, width: 40, invert: true },
          `the public getter after the retry: ${JSON.stringify(retryGetter)}`);
        const retrySourceState = await captureSourceState();
        assert.deepEqual(retrySourceState.metadata, seedSourceState.metadata,
          `the retry moved the source's metadata: ${JSON.stringify(retrySourceState)}`);
        assert.deepEqual(retrySourceState.range, seedSourceState.range,
          `the retry moved the source's public range: ${JSON.stringify(retrySourceState)}`);
        // No second error: the error history stays exactly the one failed
        // publication's own sentence.
        const retryErrors = await page.evaluate(`(() => window.__lwErrors.slice())()`);
        assert.deepEqual(retryErrors, [{ code: 0, message: "canvas blit failed" }],
          `the error history after the retry: ${JSON.stringify(retryErrors)}`);
      } catch (error) {
        primaryError = error;
      } finally {
        cleanupProblem = await lwRowCleanup();
      }
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-lw cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    });

    /**
     * The three LW9 rows' one local runner: the shared actual sequence of
     * source setup, metadata and range capture, seed show, real pre-write
     * fault arm, failed A hold, native show5, original batch comparison,
     * pre-release snapshots, exact release, public historical result and
     * error, post-release preservation, zero-post retry and finally
     * cleanup, written ONCE so every shared causal predicate is
     * maintained in exactly one place. The row's stage selects only the
     * explicit geometry segment between the show5's own batch and the
     * release: "noresize" keeps the show5's own publication the
     * pre-release peer, "changed64x48" runs the real changed resize
     * with its own qualified republish at the new extent and names that
     * publication the peer, and "unchanged64x64" runs the real
     * unchanged resize that republishes nothing and keeps the show5's
     * own publication the peer. Every geometry-specific assertion stays
     * inside its own stage branch, and the shared assertions keep their
     * exact sentences for all three rows.
     */
    const lwHeldFailedReplyRow = async (canvasId, stage) => {
      let primaryError = null;
      let cleanupProblem = null;
      try {
        const loaded = await lwOpenSource(canvasId, "/lw9.mjs");
        const lwCommandIds = await lwCommandBytes();
        assert.equal(loaded.samples, FRAMES, `the lw source's samples: ${JSON.stringify(loaded)}`);
        // The same fixed fixture colour contract the LW5, LW7, LW8a and
        // LW8b rows qualify: the identity RAWH264 stream declares no colour
        // description, the absent declaration that selects the route's
        // PS3.3 partial-601 fallback, read from the accepted source's own
        // metadata.
        assert.equal(loaded.metadata.colour, null,
          `the identity stream's colour declaration: ${JSON.stringify(loaded.metadata)}`);
        // The public source-state baselines through the actual API, deep
        // copies an in-place mutation cannot alias, with an explicit
        // non-null range containing the seed.
        await page.evaluate(`(() => window.__video.setFrameRange([1, 8]))()`);
        const captureSourceState = () => page.evaluate(`(() => ({
          metadata: JSON.parse(JSON.stringify(window.__video.metadata ?? null,
            (_key, item) => (typeof item === "bigint" ? item.toString() : item))),
          range: (() => { const r = window.__video.frameRange;
            return r === null ? null : [r[0], r[1]]; })() }))()`);
        const seedSourceState = await captureSourceState();
        assert.ok(seedSourceState.metadata !== null && typeof seedSourceState.metadata === "object",
          `the accepted source's metadata: ${JSON.stringify(seedSourceState)}`);
        assert.deepEqual(seedSourceState.range, [1, 8],
          `the seeded public frame range: ${JSON.stringify(seedSourceState)}`);
        // The shown seed frame1 under the native 128/256/off, qualified
        // before anything is armed or held.
        const seedShow = await page.evaluate(`(async () => {
          const promise = window.__video.setFrame(1);
          const request = window.__lwPosts.filter((post) => post.type === "show").at(-1) ?? null;
          await window.__lwRace(promise, 90_000,
            "the seed show did not settle within the correctness deadline");
          return { shownIndex: window.__video.shownIndex, request };
        })()`);
        assert.equal(seedShow.shownIndex, 1, `the seed show settled on ${JSON.stringify(seedShow)}`);
        assert.ok(seedShow.request?.type === "show" && seedShow.request.index === 1,
          `the seed show's posted request: ${JSON.stringify(seedShow.request)}`);
        const seedCounts = await lwCounts();
        assert.equal(seedCounts.openedLog?.length, 1, `the opened log: ${JSON.stringify(seedCounts.openedLog)}`);
        const seedEpoch = seedCounts.openedLog[0].epoch;
        assert.equal(seedShow.request.epoch, seedEpoch,
          `the seed show was not issued under the accepted epoch: ${JSON.stringify(seedShow.request)}`);
        const seedWitness = await waveWitness(canvasId, 1, null);
        const seedRevision = seedWitness.snapshot.canvasRevision;
        assert.equal(typeof seedRevision, "number", `the seed's producer revision: ${JSON.stringify(seedWitness.snapshot)}`);
        assert.equal(seedWitness.dom.opaque, seedWitness.dom.total,
          `the seed publication is not fully opaque: ${JSON.stringify(seedWitness.dom)}`);
        const seedState = await lwState();
        assert.equal(seedState.voiCenter, 128, `the seed's native centre: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.voiWidth, 256, `the seed's native width: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.invert, false, `the seed's native invert flag: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.selection, 1, `the seed's native selection: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.numSlices, 60, `the seed's native slice count: ${JSON.stringify(seedState)}`);
        assert.equal(seedState.initializerCalls, 1, `the initializer count: ${JSON.stringify(seedState)}`);
        const seedApply = seedCounts.applyCalls;
        assert.equal(seedCounts.showCalls, 1, `the seed's delegated show count: ${JSON.stringify(seedCounts)}`);
        assert.ok(seedCounts.decodes > 0, `the seed's decode submissions: ${JSON.stringify(seedCounts)}`);
        assert.deepEqual(seedCounts.publishOutcomes, ["true"],
          `the seed's publisher outcomes: ${JSON.stringify(seedCounts.publishOutcomes)}`);
        const seedShowPosts = await page.evaluate(
          `(() => window.__lwPosts.filter((post) => post.type === "show").length)()`);
        // The seed's own named ring history, the prior history show5's own
        // batch must preserve as a strict prefix.
        let ringHistory = await page.evaluate(`(() => window.__lwRing.slice())()`);
        // The existing real pre-write throw is armed BEFORE A, so A's own
        // publication fails the same real way: the arm and armed notices
        // are registered before the stimulus.
        const armedBlit = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const wait = window.__lwWait(worker, "the d2 arm notice timed out", 30_000,
            (data) => data?.op === "d2armed");
          worker.postMessage({ type: "d2arm" });
          return await wait;
        })()`);
        assert.equal(armedBlit?.op, "d2armed", `the pre-write arm notice: ${JSON.stringify(armedBlit)}`);
        const preArmCounts = await lwCounts();
        assert.equal(preArmCounts.lwPlantedRan, false,
          `the planted blit branch ran before the arm: ${JSON.stringify(preArmCounts)}`);
        assert.equal(typeof preArmCounts.lwPatchedCalls, "number",
          `the blit patch call baseline: ${JSON.stringify(preArmCounts)}`);
        // A's promise counters are installed, the OPT-IN failure hold is
        // armed, and only THEN is A issued: the hold captures A's own
        // original ACCEPTED-but-failed reply after the native acceptance
        // and the publication's own failure but before the main consumer
        // sees it, so A's own promise and its playback error stay pending
        // and undelivered until the row releases it.
        const armed = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const armedAck = window.__lwWait(worker, "the lw9armed acknowledgement timed out", 30_000,
            (data) => data?.op === "lw9armed");
          worker.postMessage({ op: "lw9arm" });
          await armedAck;
          const promise = window.__video.setPresentation({ window: { centre: 85, width: 40 } });
          window.__lwACount = 0;
          // The handlers capture A's own ACTUAL returned public result,
          // not a wrapper notice and not the current getter: whatever the
          // main consumer settles A's promise with is exactly what this
          // records.
          window.__lwASettled = promise.then(
            (result) => { window.__lwACount += 1;
              return { ok: true,
                result: { presentation: { ...result.presentation },
                  presentedIndex: result.presentedIndex,
                  error: result.error === undefined ? null
                    : { code: result.error.code, message: result.error.message } } }; },
            (error) => { window.__lwACount += 1;
              return { ok: false, code: error.code, message: String(error.message ?? error) } });
          const held = await window.__lwWait(worker, "the lw9 held-reply notice never arrived", 60_000,
            (data) => data?.op === "lw9held");
          // A's own posted request, read after the held notice: the flush
          // ran on the animation frame, so the post exists by now.
          const posts = window.__lwPosts.filter((post) => post.type === "presentation");
          return { aPost: posts.at(-1) ?? null, postCount: posts.length, held };
        })()`);
        const choiceA = { last: armed.aPost };
        assert.equal(armed.postCount, 1,
          `the A choice did not post exactly one request: ${JSON.stringify(armed.postCount)}`);
        assert.ok(choiceA.last !== null && Array.isArray(choiceA.last.commands),
          `A's posted request: ${JSON.stringify(choiceA.last)}`);
        assert.deepEqual(choiceA.last.commands, [
          { kind: lwCommandIds.setWindow, viewport: lwCommandIds.sessionViewport, len: 17,
            centre: 85, width: 40, functionByte: lwCommandIds.linear },
        ], `the A choice's packed commands: ${JSON.stringify(choiceA.last.commands)}`);
        // The held notice names A's own original reply by its request id,
        // with A's actual accepted readback, its own error0 sentence, the
        // null index the failed publication left and NO drained ring: the
        // hold exists only after native acceptance and the publication's
        // own failure.
        assert.equal(armed.held.requestId, choiceA.last.id,
          `the held notice does not name A's own reply: ${JSON.stringify({ held: armed.held, aPost: choiceA.last })}`);
        assert.deepEqual(armed.held.presentation, { centre: 85, width: 40, invert: false },
          `the held reply's actual readback: ${JSON.stringify(armed.held)}`);
        assert.equal(armed.held.error, "canvas blit failed",
          `the held reply's own error sentence: ${JSON.stringify(armed.held)}`);
        assert.equal(armed.held.code, 0, `the held reply's error code: ${JSON.stringify(armed.held)}`);
        assert.equal(armed.held.observedIndex, null,
          `the held reply's producer index after the failed publication: ${JSON.stringify(armed.held)}`);
        assert.equal(armed.held.observedRevision, seedRevision + 1,
          `the accepted-but-failed choice did not advance exactly one logical revision: ${JSON.stringify({ held: armed.held, seedRevision })}`);
        assert.equal(armed.held.eventsBytes, null,
          `the failed publication drained a ring: ${JSON.stringify(armed.held)}`);
        // A's own counters: its apply succeeded once and its actual
        // publisher throw beside the seed's, with the planted branch's
        // lexical facts witnessing the failure causally, and no additional
        // show or decode.
        const aCounts = await lwCounts();
        assert.equal(aCounts.applyCalls, seedApply + 1, `the A apply count: ${JSON.stringify(aCounts)}`);
        assert.equal(aCounts.applyLast, 1, `the A applied command count: ${JSON.stringify(aCounts)}`);
        assert.deepEqual(aCounts.publishOutcomes, ["true", "throw:canvas blit failed"],
          `the publisher outcomes after A: ${JSON.stringify(aCounts.publishOutcomes)}`);
        assert.equal(aCounts.lwPlantedRan, true,
          `the planted pre-write branch did not run for A: ${JSON.stringify(aCounts)}`);
        assert.equal(aCounts.lwPatchedCalls, preArmCounts.lwPatchedCalls + 1,
          `the planted blit branch's call delta for A: ${JSON.stringify({ before: preArmCounts.lwPatchedCalls, after: aCounts.lwPatchedCalls })}`);
        assert.equal(aCounts.showCalls, seedCounts.showCalls,
          `A delegated an additional show: ${JSON.stringify({ a: aCounts, seed: seedCounts })}`);
        assert.equal(aCounts.decodes, seedCounts.decodes,
          `A submitted an additional decode: ${JSON.stringify({ a: aCounts, seed: seedCounts })}`);
        // The getter timing is not the native owner: the public getter
        // still shows the old ready readback while the actual native owner
        // is A's accepted 85/40/off.
        const heldGetter = await page.evaluate(`(() => ({ ...window.__video.presentation }))()`);
        assert.deepEqual(heldGetter, { centre: 128, width: 256, invert: false },
          `the public getter while A's reply is held: ${JSON.stringify(heldGetter)}`);
        const aState = await lwState();
        assert.equal(aState.voiCenter, 85, `the native centre under the accepted A owner: ${JSON.stringify(aState)}`);
        assert.equal(aState.voiWidth, 40, `the native width under the accepted A owner: ${JSON.stringify(aState)}`);
        assert.equal(aState.invert, false, `the native invert flag under the accepted A owner: ${JSON.stringify(aState)}`);
        assert.equal(aState.selection, 1, `the native selection under the accepted A owner: ${JSON.stringify(aState)}`);
        // The physical bitmap stays the seed's own bytes: A's failed
        // publication painted nothing, and the producer's logical state is
        // the accepted A's own newer revision with the null association.
        const aWitness = await lwRawWitness(canvasId);
        assert.equal(aWitness.snapshot.presentedIndex, null,
          `the unpainted bitmap's producer index after A: ${JSON.stringify(aWitness.snapshot)}`);
        assert.equal(aWitness.snapshot.canvasRevision, armed.held.observedRevision,
          `the producer revision after A: ${JSON.stringify({ witness: aWitness.snapshot, held: armed.held })}`);
        assert.equal(aWitness.dom.hash, seedWitness.dom.hash,
          `A's failed publication changed the physical bitmap: ${JSON.stringify({ before: seedWitness.dom.hash, after: aWitness.dom.hash })}`);
        // A's promise and its playback error remain pending and
        // undelivered while the reply is held.
        assert.equal(await page.evaluate(`(() => window.__lwACount)()`), 0,
          `A's promise settled while its reply was held`);
        assert.deepEqual(await page.evaluate(`(() => window.__lwErrors.slice())()`), [],
          `the playback error was delivered while A's reply was held`);
        const aSettledCount = await page.evaluate(`(() => window.__lwSettled.length)()`);
        assert.equal(await page.evaluate(`(() => window.__lwSettled
          .filter((notice) => notice.requestId === ${JSON.stringify(choiceA.last.id)}).length)()`), 0,
          `A's held reply reached the consumer during the hold`);
        assert.equal(await page.evaluate(`(() => window.__lwBatches
          .filter((notice) => notice.requestId === ${JSON.stringify(choiceA.last.id)}).length)()`), 0,
          `a batch notice exists under A's id while its reply is held`);
        // The public show5, issued in a LATER animation frame while A's
        // reply is still held: it posts, decodes, shows and publishes
        // through the actual native path under the still-accepted A owner,
        // and its own promise settles normally.
        const show5 = await page.evaluate(`(async () => {
          await new Promise((resolve) => requestAnimationFrame(resolve));
          const promise = window.__video.setFrame(5);
          const request = window.__lwPosts.filter((post) => post.type === "show").at(-1) ?? null;
          await window.__lwRace(promise, 90_000,
            "the show5 did not settle within the correctness deadline");
          return { shownIndex: window.__video.shownIndex, request,
            showPosts: window.__lwPosts.filter((post) => post.type === "show").length };
        })()`);
        assert.equal(show5.shownIndex, 5, `the show5 settled on ${JSON.stringify(show5)}`);
        assert.ok(show5.request?.type === "show" && show5.request.index === 5,
          `the show5's posted request: ${JSON.stringify(show5.request)}`);
        assert.equal(show5.request.epoch, seedEpoch,
          `the show5 was not issued under the accepted epoch: ${JSON.stringify(show5.request)}`);
        assert.equal(show5.showPosts, seedShowPosts + 1,
          `the show5 did not post exactly one more show: ${JSON.stringify({ show5, seedShowPosts })}`);
        const show5Counts = await lwCounts();
        assert.equal(show5Counts.showCalls, seedCounts.showCalls + 1,
          `the show5 did not delegate exactly one more show: ${JSON.stringify(show5Counts)}`);
        assert.ok(show5Counts.decodes > aCounts.decodes,
          `the show5 submitted no decode: ${JSON.stringify({ show5: show5Counts, a: aCounts })}`);
        assert.deepEqual(show5Counts.publishOutcomes, ["true", "throw:canvas blit failed", "true"],
          `the publisher outcomes after the show5: ${JSON.stringify(show5Counts.publishOutcomes)}`);
        // The show5's own publication is qualified at the producer: index5,
        // a revision newer than A's own accepted one, and the windowed
        // frame5 bytes at both known points, hash-qualified to THAT
        // publication. Frame5's code blocks at both points carry the same
        // Y89 level, so the accepted 85/40/off owner reads 131 at both.
        const show5Witness = await waveWitness(canvasId, 5, armed.held.observedRevision);
        const show5Revision = show5Witness.snapshot.canvasRevision;
        assert.ok(show5Revision > armed.held.observedRevision,
          `the show5's publication revision: ${JSON.stringify({ show5: show5Revision, a: armed.held.observedRevision })}`);
        const show5Pixels = await lwReadPoints(canvasId, show5Witness.dom.hash,
          [{ x: 56, y: 24 }, { x: 40, y: 24 }]);
        assert.deepEqual(show5Pixels.reads[0], { x: 56, y: 24, r: 131, g: 131, b: 131, a: 255 },
          `the show5's published byte at the first point: ${JSON.stringify(show5Pixels.reads[0])}`);
        assert.deepEqual(show5Pixels.reads[1], { x: 40, y: 24, r: 131, g: 131, b: 131, a: 255 },
          `the show5's published byte at the second point: ${JSON.stringify(show5Pixels.reads[1])}`);
        // The show5's own frame callback arrived once beside the seed's.
        assert.deepEqual(await page.evaluate(`(() => window.__lwEvents.slice())()`), [1, 5],
          `the frame history after the show5: ${JSON.stringify(await page.evaluate(`(() => window.__lwEvents.slice())()`))}`);
        // The show5's own reply drained its own named ring batch, captured
        // before forwarding by the row's OPT-IN shown-reply diagnostic
        // under the show's own request id. The original decoded batch is
        // compared against the public onEvents appended suffix by the
        // existing named-batch policy: the seed's prior named history is
        // preserved as a strict prefix, the show5's own records append
        // exactly once as the exact original captured batch, and no
        // duplicate seq or prior record identity is replayed. Nothing is
        // manufactured: the notice decodes the original reply's own copied
        // events bytes and never substitutes for the public delivery the
        // suffix equality proves.
        ringHistory = await lwRequireBatch(ringHistory, show5.request.id,
          "the show5's own original batch");
        // The stage's own explicit geometry segment between the show5's
        // batch and the release. The stage names the pre-release peer the
        // shared post-release assertions compare against, and each branch
        // keeps its own geometry-specific assertions explicit.
        let stagePeerName = "show5";
        let stageRevision = show5Revision;
        let stageHash = show5Witness.dom.hash;
        let stageShowPosts = show5.showPosts;
        let stageRingMessage = "the ring history moved between the show5 batch and the release";
        if (stage === "changed64x48") {
          // The real CHANGED 64x48 resize, issued while A's reply is still
          // held: its presented acknowledgement is waited for through a
          // row-owned bounded listener registered before the stimulus.
          const resizeIssued = await page.evaluate(`(async () => {
            const worker = window.__videoWorker;
            const ack = window.__lwWait(worker, "the changed resize acknowledgement timed out", 90_000,
              (data) => data?.type === "presented");
            window.__video.resize(64, 48, 1);
            return await ack;
          })()`);
          assert.equal(resizeIssued?.type, "presented", `the changed resize acknowledgement: ${JSON.stringify(resizeIssued)}`);
          assert.equal(resizeIssued.ok, true, `the changed resize was refused: ${JSON.stringify(resizeIssued)}`);
          assert.equal(resizeIssued.changed, true,
            `a changed resize reported no change: ${JSON.stringify(resizeIssued)}`);
          assert.equal(resizeIssued.epoch, seedEpoch,
            `the acknowledgement's epoch is not the worker's actual accepted epoch: ${JSON.stringify(resizeIssued)}`);
          assert.equal(resizeIssued.presentedIndex, 5,
            `the changed resize's acknowledgement lost the presented index: ${JSON.stringify(resizeIssued)}`);
          assert.equal(typeof resizeIssued.geometry, "number",
            `the acknowledgement carried no geometry identity: ${JSON.stringify(resizeIssued)}`);
          assert.ok(resizeIssued.canvasRevision > show5Revision,
            `the changed resize's publication revision: ${JSON.stringify({ ack: resizeIssued.canvasRevision, show5: show5Revision })}`);
          // The resize's own qualified publication at the NEW extent: index5,
          // the acknowledged revision, the 64x48 worker and DOM extents, and
          // full opacity, with no extra show, decode or posted show and no
          // public ring movement, because a resize's acknowledgement carries
          // no events.
          const resizeCounts = await lwCounts();
          assert.equal(resizeCounts.showCalls, show5Counts.showCalls,
            `the changed resize delegated a show: ${JSON.stringify(resizeCounts)}`);
          assert.equal(resizeCounts.decodes, show5Counts.decodes,
            `the changed resize submitted a decode: ${JSON.stringify(resizeCounts)}`);
          assert.equal(resizeCounts.publishCalls, show5Counts.publishCalls + 1,
            `the changed resize's republish count: ${JSON.stringify(resizeCounts)}`);
          const resizeShowPosts = await page.evaluate(
            `(() => window.__lwPosts.filter((post) => post.type === "show").length)()`);
          assert.equal(resizeShowPosts, show5.showPosts,
            `the changed resize posted a show: ${JSON.stringify({ resize: resizeShowPosts, show5: show5.showPosts })}`);
          assert.deepEqual(await page.evaluate(`(() => window.__lwRing.slice())()`), ringHistory,
            `the changed resize moved the public named history: ${JSON.stringify(await page.evaluate(`(() => window.__lwRing.slice())()`))}`);
          const resizeWitness = await waveWitness(canvasId, 5, show5Revision);
          assert.equal(resizeWitness.snapshot.canvasRevision, resizeIssued.canvasRevision,
            `the changed resize's witness revision: ${JSON.stringify({ witness: resizeWitness.snapshot, ack: resizeIssued })}`);
          assert.equal(resizeWitness.snapshot.width, 64, `the worker extent width: ${JSON.stringify(resizeWitness.snapshot)}`);
          assert.equal(resizeWitness.snapshot.height, 48, `the worker extent height: ${JSON.stringify(resizeWitness.snapshot)}`);
          assert.equal(resizeWitness.dom.width, 64, `the DOM extent width: ${JSON.stringify(resizeWitness.dom)}`);
          assert.equal(resizeWitness.dom.height, 48, `the DOM extent height: ${JSON.stringify(resizeWitness.dom)}`);
          assert.equal(resizeWitness.dom.opaque, resizeWitness.dom.total,
            `the changed resize's publication is not fully opaque: ${JSON.stringify(resizeWitness.dom)}`);
          // The republished bytes at both known points, both inside the new
          // extent, hash-qualified to the resize's own publication.
          const resizePixels = await page.evaluate(async ({ rowCanvasId, expected }) => {
            const canvas = document.getElementById(rowCanvasId);
            if (canvas.width !== 64 || canvas.height !== 48) {
              throw new Error("the point read's extent is not the changed 64x48: "
                + canvas.width + "x" + canvas.height);
            }
            const reader = document.createElement("canvas");
            reader.width = canvas.width;
            reader.height = canvas.height;
            const context = reader.getContext("2d", { willReadFrequently: true });
            context.drawImage(canvas, 0, 0);
            const rgba = context.getImageData(0, 0, reader.width, reader.height).data;
            const digest = await crypto.subtle.digest("SHA-256", rgba);
            const hash = Array.from(new Uint8Array(digest), (n) => n.toString(16).padStart(2, "0")).join("");
            if (hash !== expected) {
              throw new Error("the point read is not bound to its qualified publication: read hash "
                + hash + " is not the expected " + expected);
            }
            const reads = [{ x: 56, y: 24 }, { x: 40, y: 24 }].map(({ x, y }) => {
              const at = (y * reader.width + x) * 4;
              return { x, y, r: rgba[at], g: rgba[at + 1], b: rgba[at + 2], a: rgba[at + 3] };
            });
            return { width: reader.width, height: reader.height, hash, reads };
          }, { rowCanvasId: canvasId, expected: resizeWitness.dom.hash });
          assert.deepEqual(resizePixels.reads[0], { x: 56, y: 24, r: 131, g: 131, b: 131, a: 255 },
            `the resized byte at the first point: ${JSON.stringify(resizePixels.reads[0])}`);
          assert.deepEqual(resizePixels.reads[1], { x: 40, y: 24, r: 131, g: 131, b: 131, a: 255 },
            `the resized byte at the second point: ${JSON.stringify(resizePixels.reads[1])}`);
          stagePeerName = "resize";
          stageRevision = resizeIssued.canvasRevision;
          stageHash = resizeWitness.dom.hash;
          stageShowPosts = resizeShowPosts;
          stageRingMessage = "the ring history moved between the resize and the release";
        }
        if (stage === "unchanged64x64") {
          // The real UNCHANGED 64x64 resize, issued while A's reply is still
          // held: its presented acknowledgement is waited for through a
          // row-owned bounded listener registered before the stimulus.
          const resizeIssued = await page.evaluate(`(async () => {
            const worker = window.__videoWorker;
            const ack = window.__lwWait(worker, "the unchanged resize acknowledgement timed out", 90_000,
              (data) => data?.type === "presented");
            window.__video.resize(64, 64, 1);
            return await ack;
          })()`);
          assert.equal(resizeIssued?.type, "presented", `the unchanged resize acknowledgement: ${JSON.stringify(resizeIssued)}`);
          assert.equal(resizeIssued.ok, true, `the unchanged resize was refused: ${JSON.stringify(resizeIssued)}`);
          assert.equal(resizeIssued.changed, false,
            `an unchanged resize claimed a changed bitmap: ${JSON.stringify(resizeIssued)}`);
          assert.equal(resizeIssued.epoch, seedEpoch,
            `the acknowledgement's epoch is not the worker's actual accepted epoch: ${JSON.stringify(resizeIssued)}`);
          assert.equal(resizeIssued.presentedIndex, 5,
            `the unchanged resize's acknowledgement lost the presented index: ${JSON.stringify(resizeIssued)}`);
          assert.equal(typeof resizeIssued.geometry, "number",
            `the acknowledgement carried no geometry identity: ${JSON.stringify(resizeIssued)}`);
          assert.equal(resizeIssued.canvasRevision, show5Revision,
            `the unchanged resize invented a changed revision: ${JSON.stringify({ ack: resizeIssued.canvasRevision, show5: show5Revision })}`);
          // The unchanged resize republished nothing and delegated nothing:
          // no publisher call, no show, no decode, no posted show, and no
          // public ring movement.
          const resizeCounts = await lwCounts();
          assert.equal(resizeCounts.applyCalls, show5Counts.applyCalls,
            `the unchanged resize applied commands: ${JSON.stringify(resizeCounts)}`);
          assert.equal(resizeCounts.publishCalls, show5Counts.publishCalls,
            `the unchanged resize republished: ${JSON.stringify(resizeCounts)}`);
          assert.equal(resizeCounts.showCalls, show5Counts.showCalls,
            `the unchanged resize delegated a show: ${JSON.stringify(resizeCounts)}`);
          assert.equal(resizeCounts.decodes, show5Counts.decodes,
            `the unchanged resize submitted a decode: ${JSON.stringify(resizeCounts)}`);
          const resizeShowPosts = await page.evaluate(
            `(() => window.__lwPosts.filter((post) => post.type === "show").length)()`);
          assert.equal(resizeShowPosts, show5.showPosts,
            `the unchanged resize posted a show: ${JSON.stringify({ resize: resizeShowPosts, show5: show5.showPosts })}`);
          assert.deepEqual(await page.evaluate(`(() => window.__lwRing.slice())()`), ringHistory,
            `the unchanged resize moved the public named history: ${JSON.stringify(await page.evaluate(`(() => window.__lwRing.slice())()`))}`);
          // The show5's own qualified publication is exactly intact: the
          // same 64x64 extent, hash, index5 and unchanged revision.
          const resizeWitness = await waveWitness(canvasId, 5, null);
          assert.equal(resizeWitness.snapshot.canvasRevision, show5Revision,
            `the unchanged resize's witness revision: ${JSON.stringify({ witness: resizeWitness.snapshot, show5: show5Revision })}`);
          assert.equal(resizeWitness.snapshot.width, GOLD.pattern.size,
            `the witness extent width: ${JSON.stringify(resizeWitness.snapshot)}`);
          assert.equal(resizeWitness.snapshot.height, GOLD.pattern.size,
            `the witness extent height: ${JSON.stringify(resizeWitness.snapshot)}`);
          assert.equal(resizeWitness.dom.hash, show5Witness.dom.hash,
            `the unchanged resize changed the physical bitmap: ${JSON.stringify({ before: show5Witness.dom.hash, after: resizeWitness.dom.hash })}`);
          const resizePixels = await lwReadPoints(canvasId, resizeWitness.dom.hash,
            [{ x: 56, y: 24 }, { x: 40, y: 24 }]);
          assert.deepEqual(resizePixels.reads[0], { x: 56, y: 24, r: 131, g: 131, b: 131, a: 255 },
            `the unchanged byte at the first point: ${JSON.stringify(resizePixels.reads[0])}`);
          assert.deepEqual(resizePixels.reads[1], { x: 40, y: 24, r: 131, g: 131, b: 131, a: 255 },
            `the unchanged byte at the second point: ${JSON.stringify(resizePixels.reads[1])}`);
          stageShowPosts = resizeShowPosts;
          stageRingMessage = "the ring history moved between the resize and the release";
        }
        // The ENTIRE public state is captured immediately BEFORE the
        // release: the ring history, the counters, the physical witness,
        // the posted-show count and the settled and batch notice counts.
        const heldRing = await page.evaluate(`(() => window.__lwRing.slice())()`);
        assert.deepEqual(heldRing, ringHistory, stageRingMessage);
        const heldCounts = await lwCounts();
        const heldWitness = await lwRawWitness(canvasId);
        assert.equal(heldWitness.snapshot.presentedIndex, 5,
          `the physical association before the release: ${JSON.stringify(heldWitness.snapshot)}`);
        assert.equal(heldWitness.snapshot.canvasRevision, stageRevision,
          `the producer revision before the release: ${JSON.stringify(heldWitness.snapshot)}`);
        assert.equal(heldWitness.dom.hash, stageHash,
          `the physical bitmap before the release: ${JSON.stringify({ held: heldWitness.dom.hash, [stagePeerName]: stageHash })}`);
        const heldShowPosts = stageShowPosts;
        const heldSettledCount = aSettledCount;
        // The COMPLETE pre-release batch notices, captured after the
        // show5's own original batch was delivered: exactly the seed
        // show's and the show5's own notices, with no notice under A's
        // id. The release comparison below is against this qualified
        // snapshot, never the stale pre-show count.
        const heldBatches = await page.evaluate(`(() => window.__lwBatches.slice())()`);
        assert.deepEqual(heldBatches.map((notice) => notice.requestId),
          [seedShow.request.id, show5.request.id],
          `the pre-release batch notices: ${JSON.stringify(heldBatches)}`);
        // The exact original A reply is released ONCE: the acknowledgement
        // is awaited, then the original reply object is forwarded exactly
        // once through the same posting the shell consumes.
        const release = await page.evaluate(`(async () => {
          const worker = window.__videoWorker;
          const ack = window.__lwWait(worker, "the lw9released acknowledgement timed out", 30_000,
            (data) => data?.op === "lw9released");
          worker.postMessage({ op: "lw9release" });
          return await ack;
        })()`);
        assert.equal(release.hadHold, true, `the release found no held reply: ${JSON.stringify(release)}`);
        assert.equal(release.nonce, 1, `the release nonce: ${JSON.stringify(release)}`);
        // A's own original promise RESOLVES its own historical accepted
        // result exactly once, with its own ACTUAL returned public result,
        // not the wrapper notice and not the current getter: the
        // historical 85/40/off, a null presented index under the show5's
        // newer revision, and its own error0.
        const aOutcome = await page.evaluate(`(async () => {
          const settled = await window.__lwRace(window.__lwASettled, 90_000,
            "A's held reply did not settle within the correctness deadline");
          return { settled, count: window.__lwACount };
        })()`);
        assert.equal(aOutcome.settled.ok, true,
          `A's released reply did not resolve success: ${JSON.stringify(aOutcome.settled)}`);
        assert.equal(aOutcome.count, 1, `A settled more than once: ${aOutcome.count}`);
        assert.deepEqual(aOutcome.settled.result.presentation, { centre: 85, width: 40, invert: false },
          `A's own public result readback: ${JSON.stringify(aOutcome.settled)}`);
        assert.equal(aOutcome.settled.result.presentedIndex, null,
          `A's late public result's admissibility against the newer revision: ${JSON.stringify(aOutcome.settled)}`);
        assert.deepEqual(aOutcome.settled.result.error, { code: 0, message: "canvas blit failed" },
          `A's own public result error: ${JSON.stringify(aOutcome.settled)}`);
        // The playback error callback fired exactly once, A's own original
        // sentence, and no other error exists beside it.
        const endErrors = await page.evaluate(`(() => window.__lwErrors.slice())()`);
        assert.deepEqual(endErrors, [{ code: 0, message: "canvas blit failed" }],
          `the error history after the release: ${JSON.stringify(endErrors)}`);
        // The released reply reached the consumer exactly once, named by
        // A's own request id, with A's actual accepted readback, its own
        // error sentence, the null index and the revision A's acceptance
        // established.
        const delivered = await page.evaluate(`(() => window.__lwSettled
          .filter((notice) => notice.requestId === ${JSON.stringify(choiceA.last.id)}).at(-1) ?? null)()`);
        assert.ok(delivered !== null, `A's released reply never reached the consumer`);
        assert.equal(delivered.ok, true, `the delivered reply's acceptance: ${JSON.stringify(delivered)}`);
        assert.deepEqual(delivered.presentation, { centre: 85, width: 40, invert: false },
          `A's delivered reply's readback: ${JSON.stringify(delivered)}`);
        assert.equal(delivered.error, "canvas blit failed",
          `A's delivered reply's error sentence: ${JSON.stringify(delivered)}`);
        assert.equal(delivered.observedIndex, null,
          `A's delivered reply's producer index: ${JSON.stringify(delivered)}`);
        assert.equal(delivered.observedRevision, armed.held.observedRevision,
          `A's delivered reply's producer revision: ${JSON.stringify(delivered)}`);
        assert.equal(delivered.eventsBytes, null,
          `A's delivered reply's drained ring: ${JSON.stringify(delivered)}`);
        assert.equal(await page.evaluate(`(() => window.__lwSettled
          .filter((notice) => notice.requestId === ${JSON.stringify(choiceA.last.id)}).length)()`), 1,
          `A's reply was delivered more than once`);
        assert.equal(await page.evaluate(`(() => window.__lwSettled.length)()`), heldSettledCount + 1,
          `an unexpected settled notice count after the release`);
        // A had no ring bytes, so no A batch is invented: the complete
        // delivered history stays exactly the pre-release capture, and no
        // batch notice exists under A's id.
        assert.deepEqual(await page.evaluate(`(() => window.__lwRing.slice())()`), heldRing,
          `the released A reply invented or moved named history`);
        assert.deepEqual(await page.evaluate(`(() => window.__lwBatches.slice())()`), heldBatches,
          `the released A reply invented or moved a batch notice`);
        assert.equal(await page.evaluate(`(() => window.__lwBatches
          .filter((notice) => notice.requestId === ${JSON.stringify(choiceA.last.id)}).length)()`), 0,
          `a batch notice exists under A's id after the release`);
        // After the release the show, decode, publisher and posted-show
        // counts still equal the held capture: the release interval hid no
        // unintended delegation.
        const endCounts = await lwCounts();
        assert.equal(endCounts.showCalls, heldCounts.showCalls,
          `the released A reply delegated an additional show: ${JSON.stringify({ end: endCounts, held: heldCounts })}`);
        assert.equal(endCounts.decodes, heldCounts.decodes,
          `the released A reply submitted a decode: ${JSON.stringify({ end: endCounts, held: heldCounts })}`);
        assert.deepEqual(endCounts.publishOutcomes, heldCounts.publishOutcomes,
          `the released A reply moved the publisher outcomes: ${JSON.stringify({ end: endCounts.publishOutcomes, held: heldCounts.publishOutcomes })}`);
        const endShowPosts = await page.evaluate(`(() => window.__lwPosts.filter((post) => post.type === "show").length)()`);
        assert.equal(endShowPosts, heldShowPosts, `the released A reply posted a show`);
        // Nothing moved: the physical bitmap, its producer index5
        // association and the current producer revision all stay the
        // stage's own, the getter now carries A's own historical readback,
        // and the native state is unchanged.
        const endWitness = await lwRawWitness(canvasId);
        assert.equal(endWitness.snapshot.presentedIndex, 5,
          `the released A reply moved the physical association: ${JSON.stringify(endWitness.snapshot)}`);
        assert.equal(endWitness.snapshot.canvasRevision, heldWitness.snapshot.canvasRevision,
          `the released A reply moved the producer revision: ${JSON.stringify({ before: heldWitness.snapshot.canvasRevision, after: endWitness.snapshot })}`);
        assert.equal(endWitness.dom.hash, stageHash,
          `the released A reply changed the physical bitmap: ${JSON.stringify({ before: stageHash, after: endWitness.dom.hash })}`);
        if (stage === "changed64x48") {
          assert.equal(endWitness.dom.width, 64, `the released extent width: ${JSON.stringify(endWitness.dom)}`);
          assert.equal(endWitness.dom.height, 48, `the released extent height: ${JSON.stringify(endWitness.dom)}`);
        }
        const endGetter = await page.evaluate(`(() => ({ ...window.__video.presentation }))()`);
        assert.deepEqual(endGetter, { centre: 85, width: 40, invert: false },
          `the public getter after the release: ${JSON.stringify(endGetter)}`);
        const endState = await lwState();
        assert.equal(endState.voiCenter, 85, `the native centre after the release: ${JSON.stringify(endState)}`);
        assert.equal(endState.voiWidth, 40, `the native width after the release: ${JSON.stringify(endState)}`);
        assert.equal(endState.invert, false, `the native invert after the release: ${JSON.stringify(endState)}`);
        assert.equal(endState.selection, 5, `the native selection after the release: ${JSON.stringify(endState)}`);
        assert.equal(endState.numSlices, 60, `the native slice count after the release: ${JSON.stringify(endState)}`);
        // The source's public state survived the whole held path: the
        // deep-copied metadata and the explicit range still equal their
        // independent seed snapshots, and the source instance is the same.
        const endSourceState = await captureSourceState();
        assert.deepEqual(endSourceState.metadata, seedSourceState.metadata,
          `the source's metadata moved through the held path: ${JSON.stringify({ seed: seedSourceState.metadata, end: endSourceState.metadata })}`);
        assert.deepEqual(endSourceState.range, seedSourceState.range,
          `the source's public range moved through the held path: ${JSON.stringify({ seed: seedSourceState.range, end: endSourceState.range })}`);
        const sameSource = await page.evaluate(`(() => window.__video === window.__lwRow.source)()`);
        assert.equal(sameSource, true, `the source instance moved`);
        // The behavioral discriminator: the same-index public show5 must
        // resolve from the duplicate fast path with ZERO posted show, ZERO
        // delegated video_show and ZERO decode, because the successful
        // newer show5 association is intact. This is the counterpart of
        // LW8b, whose newer failed paint nulled the association and
        // required a post.
        const retryShow = await page.evaluate(`(async () => {
          const beforePosts = window.__lwPosts.filter((post) => post.type === "show").length;
          const promise = window.__video.setFrame(5);
          const posted = window.__lwPosts.filter((post) => post.type === "show").length;
          // The retry's OWN settlement is caught and recorded here, never
          // an unlabeled evaluation rejection: whatever the valid source's
          // own request resolves or rejects with is returned beside the
          // counters, so the zero-post discriminator is always observable.
          let rejected = null;
          try {
            await window.__lwRace(promise, 90_000,
              "the same-index show5 did not settle within the correctness deadline");
          } catch (error) {
            rejected = { code: typeof error?.code === "number" ? error.code : null,
              message: String(error?.message ?? error) };
          }
          return { beforePosts, posted, rejected, shownIndex: window.__video.shownIndex };
        })()`);
        assert.equal(retryShow.beforePosts, heldShowPosts,
          `the show posts before the retry: ${JSON.stringify(retryShow)}`);
        assert.equal(retryShow.posted, heldShowPosts,
          `the same-index show5 did not keep the duplicate fast path: ${JSON.stringify(retryShow)}`);
        assert.equal(retryShow.rejected, null,
          `the same-index show5 rejected on the valid source: ${JSON.stringify(retryShow)}`);
        assert.equal(retryShow.shownIndex, 5, `the retry settled on ${JSON.stringify(retryShow)}`);
        const retryCounts = await lwCounts();
        assert.equal(retryCounts.showCalls, heldCounts.showCalls,
          `the fast-path retry delegated a video_show: ${JSON.stringify(retryCounts)}`);
        assert.equal(retryCounts.decodes, heldCounts.decodes,
          `the fast-path retry submitted a decode: ${JSON.stringify(retryCounts)}`);
        // The fast path published nothing: the physical bitmap stays the
        // stage's own bytes.
        const retryWitness = await lwRawWitness(canvasId);
        assert.equal(retryWitness.dom.hash, stageHash,
          `the fast-path retry changed the physical bitmap: ${JSON.stringify({ before: stageHash, after: retryWitness.dom.hash })}`);
        // No second error: the error history stays exactly the one
        // original failed publication's own sentence.
        const retryErrors = await page.evaluate(`(() => window.__lwErrors.slice())()`);
        assert.deepEqual(retryErrors, [{ code: 0, message: "canvas blit failed" }],
          `the error history after the retry: ${JSON.stringify(retryErrors)}`);
      } catch (error) {
        primaryError = error;
      } finally {
        cleanupProblem = await lwRowCleanup();
      }
      if (primaryError !== null) {
        if (cleanupProblem !== null) {
          console.log(`f241-lw cleanup also failed beside the primary failure: ${cleanupProblem}`);
        }
        throw primaryError;
      }
      assert.ok(cleanupProblem === null, `the row's own cleanup failed: ${cleanupProblem}`);
    };

    /**
     * ROW7, LW9: the late failed-publication reply. A's real accepted
     * window choice 85/40/off runs under the armed real pre-write blit
     * throw: its native apply succeeds, its actual publication fails the
     * same real way, and its own original ACCEPTED reply (ok true, its own
     * error0 sentence, null index, no drained ring) is held by the NEW
     * OPT-IN failure hold after the native acceptance and failure but
     * before the main consumer sees it. While the reply is held, the
     * public show5 succeeds through the actual native show and conversion
     * under the still-accepted A owner: its own publication paints
     * frame5's windowed bytes at both known points, its own promise
     * settles, and the producer's revision and index5 association move to
     * the successful show's own. A's promise and its playback error stay
     * pending and undelivered while held, and the public getter still
     * shows the old ready readback until A arrives, so the getter timing
     * is never confused with the actual native owner. The complete public
     * history, counters and physical witness are captured immediately
     * before the release. Releasing the exact original reply forwards it
     * once: A's public promise RESOLVES its own historical accepted
     * 85/40/off with error0 and a null presented index, the error callback
     * fires exactly once, and nothing else moves: the show5 association,
     * the physical pixels, the metadata, the range, the source, the native
     * selection and the current producer revision all stay the show's own.
     * A had no ring bytes, so no A batch is invented and the already
     * delivered history stays exact. The behavioral discriminator: the
     * same-index public show5 then resolves from the duplicate fast path
     * with ZERO posted show, ZERO delegated video_show and ZERO decode,
     * because the successful newer association is intact, the counterpart
     * of LW8b's failed paint, whose nulled association requires a post.
     */
    await check("LW9 the accepted window choice's own original accepted-but-failed reply is held after its native acceptance and failed publication but before the main consumer, the public show5 succeeds through the actual native show and conversion under the still-accepted owner while the reply and its playback error stay pending and undelivered, releasing the exact reply resolves the historical result once with its own error callback exactly once without moving the show5 association, pixels, metadata, range, source or producer revision, and the same-index show5 keeps the duplicate fast path with zero posted show, zero delegated video_show and zero decode", async () => {
      await lwHeldFailedReplyRow("lw9HeldFailedReply", "noresize");
    });

    /**
     * ROW8, LW9b: the same late failed-publication reply with a real
     * CHANGED 64x48 resize between the show5 and the release. The show5
     * qualifies exactly as LW9's does, then the real public resize to
     * 64x48 DPR1 acknowledges changed true under the worker's actual
     * accepted epoch with the presented index5, republishes the retained
     * converted route at the new device extent through its own publication
     * with no extra show, decode or posted show, and its own qualified
     * publication carries frame5's windowed bytes at both known points
     * inside the new extent. The complete public state is captured
     * immediately before the release. Releasing A resolves its own
     * historical result once with its own error callback exactly once and
     * invalidates nothing: the resize's own successful frame5 association,
     * its revision, the republished pixels, the metadata, the range, the
     * source and the native selection all stay the resize's own, and no A
     * batch is invented. The discriminator: the same-index public show5
     * keeps the duplicate fast path with ZERO posted show, ZERO delegated
     * video_show and ZERO decode.
     */
    await check("LW9b the same held failed-publication release after a real changed 64x48 resize keeps the resize's own acknowledged changed publication of frame5 at the new extent, the released reply resolves its historical result once without moving the resize's revision, pixels, metadata or range, and the same-index show5 keeps the duplicate fast path with zero posted show, zero delegated video_show and zero decode", async () => {
      await lwHeldFailedReplyRow("lw9bHeldFailedReplyResize", "changed64x48");
    });

    /**
     * ROW9, LW9c: the same late failed-publication reply with a real
     * UNCHANGED 64x64 resize between the show5 and the release. The show5
     * qualifies exactly as LW9's does, then the real public resize at the
     * same 64x64 DPR1 acknowledges changed false under the worker's actual
     * accepted epoch with the presented index5 and the UNCHANGED producer
     * revision, republishes nothing, runs no publisher, show or decode,
     * and leaves the show5's own qualified publication and bytes exactly
     * as they were, with no changed revision invented for an unchanged
     * extent. The complete public state is captured immediately before the
     * release. Releasing A resolves its own historical result once with
     * its own error callback exactly once and invalidates nothing: the
     * unchanged resize's own frame5 association, the unchanged revision,
     * the pixels, the metadata, the range, the source and the native
     * selection all stay exactly as the resize left them, and no A batch
     * is invented. The discriminator: the same-index public show5 keeps
     * the duplicate fast path with ZERO posted show, ZERO delegated
     * video_show and ZERO decode.
     */
    await check("LW9c the same held failed-publication release after a real unchanged 64x64 resize keeps the unchanged acknowledgement's own revision and index5 without any republish, show or decode, the released reply resolves its historical result once without moving anything, and the same-index show5 keeps the duplicate fast path with zero posted show, zero delegated video_show and zero decode", async () => {
      await lwHeldFailedReplyRow("lw9cHeldFailedReplySame", "unchanged64x64");
    });


    // Query controls are source only until the final matched artifacts run.
    // The same real worker and module provide public observations, native
    // delegation counts and one private wrong-epoch guard probe.
    let rqNonce = 0;
    const rqAsk = async (op, fields = {}) => {
      const ask = { op, nonce: ++rqNonce, ...fields };
      return await page.evaluate(`(async () => {
        const ask = ${JSON.stringify(ask)}, worker = window.__videoWorker;
        const replyOp = { rqarm: "rqarmed", rqrelease: "rqreleased" }[ask.op] ?? ask.op;
        const reply = window.__lwWait(worker, "query diagnostic did not answer", 30_000,
          data => data?.op === replyOp && data.nonce === ask.nonce);
        worker.postMessage(ask);
        return await reply;
      })()`);
    };
    const rqStart = async (label, expression) => page.evaluate(`(() => {
      window.__rqTrack(${JSON.stringify(label)}, ${expression});
      return true;
    })()`);
    const rqResult = async label => page.evaluate(`(async () => {
      const entry = window.__rqStored[${JSON.stringify(label)}];
      const result = await window.__lwRace(entry.promise, 90_000, "query did not settle");
      return { ...result, count: entry.count };
    })()`);
    const rqHistory = async () => page.evaluate(`(() => ({
      errors: window.__lwErrors.slice(), frames: window.__lwEvents.slice(),
      ring: window.__lwRing.slice(), shownIndex: window.__video.shownIndex,
      posts: window.__lwPosts.slice(), queryPosts: window.__rqPosts.slice(),
      metadata: window.__video.metadata, presentation: window.__video.presentation,
    }))()`);
    const rqHold = async entries => {
      await rqAsk("rqarm");
      const notice = await page.evaluate(`(async () => {
        const reached = window.__lwWait(window.__videoWorker, "actual native query reply was not held", 90_000,
          data => data?.op === "rqheld");
        ${entries.map(([label, expression]) => `window.__rqTrack(${JSON.stringify(label)}, ${expression});`).join("\n")}
        return await reached;
      })()`);
      assert.equal(notice.code, 0, `held query transport failed: ${JSON.stringify(notice)}`);
      assert.ok(notice.bytes > 12, `hold did not capture a produced readback: ${JSON.stringify(notice)}`);
      assert.ok(notice.nativeQueries > 0, `hold preceded real native evaluation: ${JSON.stringify(notice)}`);
      const posts = await page.evaluate(`window.__rqPosts.slice()`);
      const post = posts.find(item => item.id === notice.requestId);
      assert.ok(post, `hold has no own posted request: ${JSON.stringify({ notice, posts })}`);
      assert.deepEqual(notice.request, post.rows, "held result does not belong to its original request rows");
      return notice;
    };
    const rqRelease = async notice => {
      const released = await rqAsk("rqrelease", { holdNonce: notice.nonce });
      assert.equal(released.hadHold, true, "original query reply was not retained");
      assert.equal(released.holdNonce, notice.nonce, "released a different query reply");
    };
    const rqWhite = result => {
      assert.equal(result.ok, true, `public point refused: ${JSON.stringify(result)}`);
      assert.equal(result.count, 1, "public point settled more than once");
      assert.deepEqual(result.value, { index: 3, column: 56, row: 24, unit: "RGB",
        rgb: Array(3).fill(Math.fround(547500 / 2147)) });
      assert.ok(result.value.rgb.every(value => value > 255), "native values were byte-clipped");
    };
    const rqRow = async (name, run) => {
      let primary = null;
      try {
        const loaded = await lwOpenSource(name, "/rq.mjs", "/rq-glue.mjs");
        await page.evaluate(`(() => {
          window.__rqStored = Object.create(null);
          window.__rqPosts = [];
          window.__rqCleanup = [];
          window.__rqTrack = (label, promise) => {
            const entry = { count: 0, settled: false, result: null, promise: null };
            entry.promise = promise.then(value => {
              entry.count++; entry.settled = true;
              return entry.result = { ok: true, value };
            }, error => {
              entry.count++; entry.settled = true;
              return entry.result = { ok: false, code: error?.code ?? null };
            });
            window.__rqStored[label] = entry;
          };
          const worker = window.__videoWorker, original = worker.postMessage.bind(worker);
          worker.postMessage = (message, transfer) => {
            if (message?.type === "query") {
              const view = new DataView(message.commands), rows = [];
              for (let at = 0; at < view.byteLength;) {
                rows.push({ kind: view.getUint16(at, true), requestId: Number(view.getBigUint64(at + 8, true)),
                  epoch: view.getUint32(at + 16, true), frame: view.getUint32(at + 20, true),
                  revision: Number(view.getBigUint64(at + 24, true)) });
                at += 8 + view.getUint32(at + 4, true);
              }
              window.__rqPosts.push({ id: message.id, rows });
            }
            return original(message, transfer);
          };
        })()`);
        // Source-native absence selects the approved studio fallback. It
        // is qualified before deriving any white-block numerical oracle.
        assert.equal(loaded.metadata.colour, null, "identity clip colour declaration changed");
        await page.evaluate(`window.__video.setFrame(3)`);
        const counts = await rqAsk("rqcounts");
        assert.deepEqual(counts.beforeOpen, { answer: 0, code: 9 }, "before-open native show compatibility");
        assert.equal(counts.state.initializerCalls, 1, "query probe initialized another native instance");
        await run({ loaded, counts });
      } catch (error) { primary = error; }
      finally {
        try {
          const hasWorker = await page.evaluate(`(() => {
            // Close first, so releasing an owned hold cannot adopt late data.
            window.__lwRow?.source?.close();
            for (const dispose of window.__rqCleanup ?? []) dispose();
            window.__rqCleanup = [];
            return window.__lwRow?.worker !== null && window.__lwRow?.worker !== undefined;
          })()`);
          if (hasWorker) await rqAsk("rqcleanup");
          await page.evaluate(`window.__rqStored = Object.create(null)`);
        } catch (error) { if (primary === null) primary = error; }
        const problem = await lwRowCleanup();
        if (problem !== null && primary === null) primary = new Error(problem);
        else if (problem !== null) console.log(`query cleanup also failed: ${problem}`);
      }
      if (primary !== null) throw primary;
    };
    const rqPoint = "window.__video.readValue(56, 24)";
    const rqRegion = 'window.__video.regionStatistics({ kind: "rectangle", corner: { column: 55.5, row: 23.5 }, opposite: { column: 56.5, row: 24.5 } })';

    await check("RQ9 real public native point and single-sample ROI retain unclipped studio f32 RGB through window and invert", async () => rqRow("rqWhite", async () => {
      await rqStart("point", rqPoint); rqWhite(await rqResult("point"));
      await rqStart("roi", rqRegion);
      const roi = await rqResult("roi"), white = Math.fround(547500 / 2147);
      assert.equal(roi.ok, true); assert.equal(roi.count, 1);
      assert.deepEqual(roi.value, { index: 3, unit: "RGB", count: 1, areaPx2: 1, paddingExcluded: 0,
        r: { mean: white, sd: 0, min: white, max: white },
        g: { mean: white, sd: 0, min: white, max: white },
        b: { mean: white, sd: 0, min: white, max: white } });
      const witness = await lwRawWitness("rqWhite");
      assert.equal(witness.snapshot.presentedIndex, 3);
      const pixel = await lwReadPoints("rqWhite", witness.snapshot.hash, [{ x: 56, y: 24 }]);
      assert.deepEqual(pixel.reads, [{ x: 56, y: 24, r: 255, g: 255, b: 255, a: 255 }],
        "the physical byte sink did not clip native white");
      const before = await rqAsk("rqcounts");
      await page.evaluate(`window.__video.setPresentation({ window: { centre: 85, width: 40 }, invert: true })`);
      await rqStart("changed", rqPoint); rqWhite(await rqResult("changed"));
      const after = await rqAsk("rqcounts");
      assert.equal(after.shows, before.shows); assert.equal(after.decodes, before.decodes);
      assert.equal(after.nativeQueries, before.nativeQueries + 1);
      assert.deepEqual((await rqHistory()).errors, []);
    }));

    await check("RQ10 direct same-module wrong-epoch query refuses16 without worker-only masking or state changes", async () => rqRow("rqEpoch", async () => {
      const held = await rqHold([["point", rqPoint]]);
      await rqRelease(held); rqWhite(await rqResult("point"));
      const before = await rqAsk("rqcounts"), history = await rqHistory();
      const physicalBefore = await lwRawWitness("rqEpoch");
      const direct = await rqAsk("rqdirect", { target: held.request[0] });
      assert.equal(direct.result.version, 1); assert.equal(direct.result.globalCode, 0);
      assert.equal(direct.result.rows, 1); assert.equal(direct.result.requestId, 987654321);
      assert.equal(direct.result.ok, 0); assert.equal(direct.result.code, 16,
        "native wrong-epoch guard exposed a successful value");
      assert.equal(direct.result.beforeEvents, 0); assert.equal(direct.result.afterEvents, 0);
      const after = await rqAsk("rqcounts");
      for (const key of ["shows", "applies", "publishes", "decodes"]) assert.equal(after[key], before[key], key);
      assert.deepEqual(after.state, before.state);
      assert.deepEqual(await rqHistory(), history);
      assert.deepEqual(await lwRawWitness("rqEpoch"), physicalBefore, "native guard changed physical canvas");
      await rqStart("stillCommitted", rqPoint); rqWhite(await rqResult("stillCommitted"));
    }));

    for (const retired of ["point", "region"]) {
      await check(`RQ5 original mixed native batch preserves its ${retired === "point" ? "region" : "point"} after newer same-kind intent`, async () => rqRow(`rqMixed${retired}`, async () => {
        const held = await rqHold([["point", rqPoint], ["region", rqRegion]]);
        assert.equal(held.request.length, 2); assert.equal(held.request[0].kind, 1);
        await rqStart("newer", retired === "point" ? rqPoint : rqRegion);
        const old = await rqResult(retired);
        assert.deepEqual(old, { ok: false, code: 16, count: 1 });
        await rqRelease(held);
        const survivor = await rqResult(retired === "point" ? "region" : "point");
        assert.equal(survivor.ok, true); assert.equal(survivor.count, 1);
        assert.equal(survivor.value.index, 3); assert.equal(survivor.value.unit, "RGB");
        const newer = await rqResult("newer"); assert.equal(newer.ok, true); assert.equal(newer.count, 1);
        assert.deepEqual((await rqHistory()).errors, []);
      }));
    }

    for (const effect of ["show", "window", "source", "resize"]) {
      await check(`RQ6 actual held native numeric result rejects16 after newer accepted ${effect}`, async () => rqRow(`rqStale${effect}`, async () => {
        const held = await rqHold([["old", rqPoint]]);
        if (effect === "show") await page.evaluate(`window.__video.setFrame(5)`);
        else if (effect === "window") await page.evaluate(`window.__video.setPresentation({ invert: true })`);
        else if (effect === "resize") await page.evaluate(`(async () => {
          const ack = window.__lwWait(window.__videoWorker, "changed resize acknowledgement missing", 90_000,
            data => data?.type === "presented" && data.changed === true);
          window.__video.resize(64, 48, 1); return await ack;
        })()`);
        else await page.evaluate(`(async () => {
          const bytes = new Uint8Array(await (await fetch("/cropclip")).arrayBuffer());
          await window.__video.open({ uid: "${STREAM_UID}", bitsStored: 8, bytes });
          await window.__video.setFrame(2);
        })()`);
        const retired = await page.evaluate(`(() => {
          const old = window.__rqStored.old;
          return { settled: old.settled, count: old.count, result: old.result };
        })()`);
        assert.deepEqual(retired, { settled: true, count: 1, result: { ok: false, code: 16 } },
          "accepted target/effect change did not retire the old query before held delivery");
        const before = await rqHistory(), counts = await rqAsk("rqcounts");
        await rqRelease(held);
        assert.deepEqual(await rqResult("old"), { ok: false, code: 16, count: 1 });
        assert.deepEqual(await rqHistory(), before, "late query changed public source or event history");
        const after = await rqAsk("rqcounts");
        for (const key of ["shows", "applies", "publishes", "decodes"]) assert.equal(after[key], counts[key], key);
        await rqStart("current", effect === "source" ? "window.__video.readValue(55, 55)" : rqPoint);
        const current = await rqResult("current");
        assert.equal(current.ok, true); assert.equal(current.value.index, effect === "source" ? 2 : effect === "show" ? 5 : 3);
      }));
    }

    await check("RQ6 pending supported B leaves adopted A queryable, actual B installation with opened held refuses A-labeled data", async () => rqRow("rqOpenRace", async () => {
      const supported = await page.evaluate(`(async () => {
        const worker = window.__videoWorker;
        const armed = window.__lwWait(worker, "support arm missing", 30_000, data => data?.op === "b1armed");
        worker.postMessage({ op: "b1arm" }); await armed;
        const reached = window.__lwWait(worker, "B actual support answer not held", 90_000,
          data => data?.op === "b1held");
        window.__rqTrack("openB", (async () => {
          const bytes = new Uint8Array(await (await fetch("/cropclip")).arrayBuffer());
          return await window.__video.open({ uid: "${STREAM_UID}", bitsStored: 8, bytes });
        })());
        return await reached;
      })()`);
      assert.equal(supported.supported, true); assert.equal(supported.kind, 0);
      const origin = (await rqHistory()).posts.find(post => post.type === "open" && post.id === supported.requestId);
      assert.ok(origin, "support hold is not B's own posted open");
      await rqStart("acceptedA", rqPoint); rqWhite(await rqResult("acceptedA"));
      const installed = await page.evaluate(`(async () => {
        const worker = window.__videoWorker;
        const armed = window.__lwWait(worker, "opened arm missing", 30_000, data => data?.op === "b3armed");
        worker.postMessage({ op: "b3arm" }); await armed;
        const held = window.__lwWait(worker, "B actual installed opened reply not held", 90_000,
          data => data?.op === "b3held");
        const released = window.__lwWait(worker, "support release missing", 30_000, data => data?.op === "b1released");
        worker.postMessage({ op: "b1release" });
        const release = await released;
        if (!release.hadHold) throw new Error("B support hold disappeared");
        return await held;
      })()`);
      assert.equal(installed.requestId, supported.requestId); assert.equal(installed.intent, supported.intent);
      assert.equal(installed.samples, 4); assert.equal(installed.visibleWidth, 56);
      const history = await rqHistory(), before = await rqAsk("rqcounts");
      assert.equal(history.metadata.samples, 60); assert.equal(history.shownIndex, 3);
      assert.equal(before.state.numSlices, 4, "B did not actually install in native Session");
      await rqStart("foreign", rqPoint);
      assert.deepEqual(await rqResult("foreign"), { ok: false, code: 16, count: 1 });
      const after = await rqAsk("rqcounts");
      assert.equal(after.nativeQueries, before.nativeQueries, "foreign epoch reached native work through the worker gate");
      assert.equal(after.shows, before.shows); assert.equal(after.decodes, before.decodes);
      assert.deepEqual((await rqHistory()).errors, []);
      await page.evaluate(`(async () => {
        const worker = window.__videoWorker;
        const ack = window.__lwWait(worker, "opened release missing", 30_000, data => data?.op === "b3released");
        worker.postMessage({ op: "b3release" });
        if (!(await ack).hadHold) throw new Error("B opened hold disappeared");
      })()`);
      assert.equal((await rqResult("openB")).ok, true);
      await page.evaluate(`window.__video.setFrame(2)`);
      await rqStart("currentB", "window.__video.readValue(55, 55)");
      const current = await rqResult("currentB"); assert.equal(current.ok, true); assert.equal(current.value.index, 2);
    }));

    await check("RQ5 invalid point and malformed ROI cannot retire held valid real native results", async () => rqRow("rqInvalid", async () => {
      const held = await rqHold([["point", rqPoint], ["region", rqRegion]]);
      await rqStart("badPoint", "window.__video.readValue(4294967296, 0)");
      await rqStart("badRegion", 'window.__video.regionStatistics({ kind: "ellipse", center: { column: 0, row: 0 }, radiusColumns: 0, radiusRows: 1 })');
      assert.deepEqual(await rqResult("badPoint"), { ok: false, code: 0, count: 1 });
      assert.deepEqual(await rqResult("badRegion"), { ok: false, code: 0, count: 1 });
      await rqRelease(held); rqWhite(await rqResult("point"));
      assert.equal((await rqResult("region")).ok, true);
      assert.equal((await rqHistory()).queryPosts.length, 1);
      assert.deepEqual((await rqHistory()).errors, []);
    }));

    await check("RQ7 visible old3 while native selection5 copy is held refuses21 without query-triggered recovery", async () => rqRow("rqCopy", async () => {
      await page.evaluate(`(async () => {
        const wait = window.__lwWait(window.__videoWorker, "copy arm missing", 30_000, data => data?.op === "b2armed");
        window.__videoWorker.postMessage({ op: "b2arm" }); await wait;
      })()`);
      const copy = await page.evaluate(`(async () => {
        const wait = window.__lwWait(window.__videoWorker, "actual frame5 copy not held", 90_000,
          data => data?.op === "b2held" && data.showIndex === 5);
        window.__rqTrack("show5", window.__video.setFrame(5));
        return await wait;
      })()`);
      assert.equal(copy.showIndex, 5);
      const copyStatus = await page.evaluate(`(async () => {
        const wait = window.__lwWait(window.__videoWorker, "held frame status missing", 30_000,
          data => data?.op === "b2frame");
        window.__videoWorker.postMessage({ op: "b2frame" }); return await wait;
      })()`);
      assert.equal(copyStatus.held, true); assert.equal(copyStatus.closeCount, 0);
      const showPost = (await rqHistory()).posts.find(post => post.type === "show" && post.id === copy.showId);
      assert.ok(showPost); assert.equal(showPost.index, 5); assert.equal(showPost.epoch, copy.showEpoch);
      const before = await rqAsk("rqcounts"), history = await rqHistory();
      assert.equal(before.state.selection, 5); assert.equal(history.shownIndex, 3);
      await rqStart("missing", rqPoint);
      assert.deepEqual(await rqResult("missing"), { ok: false, code: 21, count: 1 });
      const after = await rqAsk("rqcounts");
      for (const key of ["shows", "applies", "publishes", "decodes"]) assert.equal(after[key], before[key], key);
      const end = await rqHistory(); assert.deepEqual(end.frames, history.frames); assert.deepEqual(end.errors, []);
      await page.evaluate(`(async () => {
        const wait = window.__lwWait(window.__videoWorker, "copy release missing", 30_000, data => data?.op === "b2released");
        window.__videoWorker.postMessage({ op: "b2release" }); await wait;
      })()`);
      assert.equal((await rqResult("show5")).ok, true);
    }));

    await check("RQ10 actual crop56 query uses visible bounds rather than coded64", async () => rqRow("rqCrop", async () => {
      const metadata = await page.evaluate(`(async () => {
        const bytes = new Uint8Array(await (await fetch("/cropclip")).arrayBuffer());
        await window.__video.open({ uid: "${STREAM_UID}", bitsStored: 8, bytes });
        await window.__video.setFrame(2); return window.__video.metadata;
      })()`);
      assert.equal(metadata.visibleWidth, 56); assert.equal(metadata.visibleHeight, 56);
      assert.equal(metadata.codedWidth, 64); assert.equal(metadata.codedHeight, 64);
      await rqStart("edge", "window.__video.readValue(55, 55)");
      const edge = await rqResult("edge"); assert.equal(edge.ok, true);
      assert.equal(edge.value.column, 55); assert.equal(edge.value.row, 55); assert.equal(edge.value.index, 2);
      await rqStart("outside", "window.__video.readValue(56, 55)");
      assert.deepEqual(await rqResult("outside"), { ok: false, code: 22, count: 1 });
      await rqStart("roi", 'window.__video.regionStatistics({ kind: "rectangle", corner: { column: 54.5, row: 54.5 }, opposite: { column: 55.5, row: 55.5 } })');
      const roi = await rqResult("roi"); assert.equal(roi.ok, true); assert.equal(roi.value.index, 2);
      assert.equal(roi.value.count, 1); assert.equal(roi.value.areaPx2, 1);
      assert.deepEqual((await rqHistory()).errors, []);
    }));

    for (const terminal of ["close", "error"]) {
      await check(`RQ8 actual held query settles once on ${terminal} and its late real reply stays inert`, async () => rqRow(`rqTerminal${terminal}`, async () => {
        const held = await rqHold([["old", rqPoint]]);
        if (terminal === "close") await page.evaluate(`window.__video.close()`);
        else await page.evaluate(`(async () => {
          const failed = window.__lwRace(new Promise(resolve => {
            const worker = window.__videoWorker;
            const listen = event => resolve(event.message);
            worker.addEventListener("error", listen, { once: true });
            window.__rqCleanup.push(() => worker.removeEventListener("error", listen));
          }), 30_000, "actual uncaught worker error not observed");
          window.__videoWorker.postMessage({ op: "b1errarm" });
          return await failed;
        })()`);
        assert.deepEqual(await rqResult("old"), { ok: false, code: terminal === "close" ? 17 : 0, count: 1 });
        const before = await rqHistory(); await rqRelease(held);
        const after = await rqHistory(); assert.deepEqual(after, before);
        assert.deepEqual(await rqResult("old"), { ok: false, code: terminal === "close" ? 17 : 0, count: 1 });
        if (terminal === "close") assert.deepEqual((await rqAsk("rqafterrelease")).answer, { answer: 0, code: 9 });
        else assert.equal(after.errors.length, 1);
      }));
    }

    // DICOMweb is exercised through the same real library worker/module.
    // The synthetic Part10 contains its own requested UID triple; the page
    // sends encoded URI/RS responses unchanged to native kind2 validation.
    await page.evaluate(expected => {
      window.__dwRequest = (representation, overrides = {}) => ({
        representation, studiesServiceUrl: window.location.origin + "/__dw_rs",
        wadoUriUrl: window.location.origin + "/__dw_uri", fetch: window.fetch,
        ...expected, ...overrides,
      });
    }, DW_IDENTITY);
    await page.evaluate(`window.__dwPixelIdentity = (${presentedVideoIdentity.toString()})`);
    const dwRow = async (name, representation, run, workerUrl = "/lw.mjs", moduleUrl = "/lw-presentation-glue.mjs") => {
      let primary = null;
      try {
        await page.evaluate(() => { window.__dwPosts = []; });
        const loaded = await lwOpenSource(name, workerUrl, moduleUrl, representation);
        assert.equal(loaded.samples, FRAMES);
        assert.equal((await lwState()).initializerCalls, 1, "DICOMweb initialized another native module");
        await run();
      } catch (error) { primary = error; }
      finally {
        const problem = await lwRowCleanup();
        if (primary === null && problem !== null) primary = new Error(problem);
        else if (problem !== null) console.log(`DICOMweb cleanup beside primary failure: ${problem}`);
      }
      if (primary !== null) throw primary;
    };
    const dwFrame = async (canvasId, index) => {
      await page.evaluate(index => window.__video.setFrame(index), index);
      const physical = await lwRawWitness(canvasId);
      assert.equal(physical.snapshot.presentedIndex, index);
      assert.equal(physical.dom.hash, physical.snapshot.hash, "actual DOM canvas differs from worker publication");
      assert.equal(physical.dom.opaque, 64 * 64);
      const code = await page.evaluate(canvasId => {
        const canvas = document.getElementById(canvasId), box = canvas.getBoundingClientRect();
        if (canvas.width !== 64 || canvas.height !== 64 || box.width <= 0 || box.height <= 0) throw new Error("DICOMweb canvas is not visible64x64");
        const reader = document.createElement("canvas"); reader.width = 64; reader.height = 64;
        const context = reader.getContext("2d"); context.drawImage(canvas, 0, 0);
        const bytes = context.getImageData(0, 0, 64, 64).data;
        return window.__dwPixelIdentity((x, y) => Array.from(bytes.slice((y * 64 + x) * 4, (y * 64 + x) * 4 + 4)));
      }, canvasId);
      assert.equal(code, index, "DICOMweb actual pixel code is another sample");
    };
    for (const initial of ["wado-uri", "wado-rs"]) {
      await check(`DW1 real initial ${initial} and opposite replacement each publish all60 shuffled native identities`, async () => {
        const name = initial === "wado-uri" ? "dwInitialUri" : "dwInitialRs";
        await dwRow(name, initial, async () => {
          for (let step = 0; step < FRAMES; step += 1) await dwFrame(name, (step * 17 + 11) % FRAMES);
          const first = await page.evaluate(() => window.__dwPosts.slice());
          assert.equal(first.length, 1); assert.equal(first[0].kind, "dicomweb");
          await page.evaluate(representation => window.__video.openDicomweb(window.__dwRequest(representation)), initial === "wado-uri" ? "wado-rs" : "wado-uri");
          for (let step = 0; step < FRAMES; step += 1) await dwFrame(name, (step * 17 + 11) % FRAMES);
          const final = await page.evaluate(() => window.__dwPosts.slice());
          assert.equal(final.length, 2); assert.ok(final.every(row => row.kind === "dicomweb" && row.bytes > 16));
          assert.ok((await lwCounts()).decodes > 0, "the encoded native route submitted no decoder work");
          assert.equal((await lwState()).initializerCalls, 1);
        });
      });
    }
    for (const refusal of ["uid", "zero", "two", "bad_ts"]) {
      await check(`DW2 real ${refusal} refusal20 preserves accepted source/window/range/physical frame`, async () => {
        const name = "dwRefusal" + refusal;
        await dwRow(name, "wado-uri", async () => {
          await page.evaluate(async () => {
            window.__video.setFrameRange([1, 5]);
            await window.__video.setFrame(3);
            await window.__video.setPresentation({ window: { centre: 85, width: 40 }, invert: false });
          });
          const capture = async () => await page.evaluate(() => ({ metadata: window.__video.metadata,
            frameRange: window.__video.frameRange, presentation: window.__video.presentation, shownIndex: window.__video.shownIndex }));
          const before = await capture(), bitmap = await lwRawWitness(name), counts = await lwCounts();
          const answer = await page.evaluate(async kind => {
            const request = kind === "uid"
              ? window.__dwRequest("wado-uri", { instanceUid: "2.25.999" })
              : window.__dwRequest("wado-rs", { studiesServiceUrl: window.location.origin + "/__dw_" + kind });
            try { await window.__video.openDicomweb(request); return { accepted: true }; }
            catch (error) { return { accepted: false, name: error.name, code: error.code, message: error.message }; }
          }, refusal);
          const causes = {
            uid: "parsed instance identity does not match the request",
            zero: "DICOM multipart framing is invalid",
            two: "DICOM response exceeds a size limit",
            bad_ts: "the part transfer-syntax parameter disagrees with the File Meta transfer syntax",
          };
          assert.deepEqual(answer, { accepted: false, name: "VideoError", code: 20,
            message: "the Part 10 instance was refused: " + causes[refusal] });
          assert.deepEqual(await capture(), before);
          assert.deepEqual(await lwRawWitness(name), bitmap);
          const after = await lwCounts();
          for (const key of ["showCalls", "decodes", "publishCalls"]) assert.equal(after[key], counts[key], key);
        });
      });
    }
    for (const ignoresAbort of [false, true]) {
      await check(`DW4 actual held HTTP with ignored abort ${ignoresAbort} cannot post after accepted local replacement`, async () => {
        const name = ignoresAbort ? "dwIgnoredAbort" : "dwAbort";
        let release = () => {}, reached;
        const held = new Promise(resolve => { reached = resolve; });
        const gate = new Promise(resolve => { release = resolve; });
        const pattern = "**/__dw_hold?*";
        try {
          await page.route(pattern, async route => {
            const response = await route.fetch(); assert.equal(response.status(), 200);
            reached(); await gate;
            try { await route.fulfill({ response }); }
            catch (error) { if (!/closed|cancel|abort|disposed|not found|not intercept/i.test(String(error))) throw error; }
          });
          await dwRow(name, null, async () => {
            await dwFrame(name, 3);
            await page.evaluate(ignoresAbort => {
              window.__dwFetchDone = false; window.__dwOld = { count: 0, result: null };
              const request = window.__dwRequest("wado-uri", { wadoUriUrl: window.location.origin + "/__dw_hold" });
              const transport = window.fetch;
              request.fetch = async (input, init) => {
                try { return await transport(input, ignoresAbort ? { ...init, signal: undefined } : init); }
                finally { window.__dwFetchDone = true; }
              };
              window.__dwOld.promise = window.__video.openDicomweb(request).then(
                () => { window.__dwOld.count += 1; window.__dwOld.result = { accepted: true }; },
                error => { window.__dwOld.count += 1; window.__dwOld.result = { accepted: false, name: error.name, code: error.code }; });
            }, ignoresAbort);
            let timeout;
            await Promise.race([held, new Promise((_, reject) => { timeout = setTimeout(() => reject(new Error("the own remote HTTP was never held")), 60_000); })]).finally(() => clearTimeout(timeout));
            await dwFrame(name, 3);
            await page.evaluate(async () => {
              const bytes = new Uint8Array(await (await fetch("/cropclip")).arrayBuffer());
              await window.__video.open({ uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes });
              await window.__video.setFrame(2);
              await window.__dwOld.promise;
            });
            const old = await page.evaluate(() => ({ count: window.__dwOld.count, result: window.__dwOld.result }));
            assert.deepEqual(old, { count: 1, result: { accepted: false, name: "VideoError", code: 16 } });
            const capture = async () => await page.evaluate(() => ({ metadata: window.__video.metadata,
              shownIndex: window.__video.shownIndex, posts: window.__dwPosts.slice(), presentation: window.__video.presentation }));
            const before = await capture(), physical = await lwRawWitness(name);
            assert.equal(before.metadata.samples, 4);
            release(); await page.waitForFunction(() => window.__dwFetchDone, null, { timeout: 60_000 });
            await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
            assert.deepEqual(await capture(), before, "late HTTP posted or adopted after local source acceptance");
            assert.deepEqual(await lwRawWitness(name), physical);
            assert.equal((await page.evaluate(() => window.__dwOld.count)), 1);
          });
        } finally { release(); await page.unroute(pattern); }
      });
    }

    for (const mode of ["foreign", "version", "owned"]) {
      await check(`DW8 actual same-module kind2 ${mode} bulk control`, async () => {
        const name = "dwDirect" + mode;
        await dwRow(name, null, async () => {
          await dwFrame(name, 3);
          const before = await lwRawWitness(name), counts = await lwCounts();
          const answer = await page.evaluate(async mode => {
            const worker = window.__videoWorker, nonce = "kind2-" + mode;
            const done = window.__lwWait(worker, "actual direct kind2 result missing", 90_000,
              data => data?.op === "dwdirectdone" && data.nonce === nonce);
            worker.postMessage({ op: "dwdirect", mode, nonce }); return await done;
          }, mode);
          assert.equal(answer.problem, undefined);
          const result = answer.answer.result;
          if (mode === "owned") {
            assert.equal(result.accepted, true); assert.equal(result.metadata.samples, FRAMES);
            assert.ok(Number.isInteger(result.epoch) && result.epoch > 0);
            // The direct native installation deliberately bypasses worker
            // adoption. A public query carries the old epoch through the
            // still-old worker gate into native validation and must refuse.
            const stale = await page.evaluate(async () => {
              try { await window.__video.readValue(56, 24); return { accepted: true }; }
              catch (error) { return { accepted: false, name: error.name, code: error.code }; }
            });
            assert.deepEqual(stale, { accepted: false, name: "VideoError", code: 16 });
            assert.deepEqual(await lwRawWitness(name), before);
            await page.evaluate(() => window.__video.openDicomweb(window.__dwRequest("wado-uri")));
            await dwFrame(name, 5);
          } else {
            assert.equal(result.accepted, false); assert.equal(result.code, mode === "foreign" ? 13 : 20);
            if (mode === "version") assert.match(result.error, /owned DICOMweb envelope version is not 1/);
            else assert.equal(answer.answer.ownBulkSurvives, true);
            assert.deepEqual(await lwRawWitness(name), before);
            const after = await lwCounts();
            for (const key of ["showCalls", "decodes", "publishCalls"]) assert.equal(after[key], counts[key], key);
          }
          assert.equal((await lwState()).initializerCalls, 1);
        }, "/dw-direct.mjs", "/dw-direct-glue.mjs");
      });
    }
    await check("DW6 already aborted replacement starts no HTTP and no native request", async () => {
      await dwRow("dwPreAbort", null, async () => {
        await dwFrame("dwPreAbort", 3);
        const before = await lwRawWitness("dwPreAbort"), posts = await page.evaluate(() => window.__dwPosts.slice());
        const answer = await page.evaluate(async () => {
          const signal = new window.AbortController(); signal.abort(); let calls = 0;
          try {
            await window.__video.openDicomweb(window.__dwRequest("wado-uri", { signal: signal.signal,
              fetch: (...args) => { calls += 1; return window.fetch(...args); } }));
            return { accepted: true, calls };
          } catch (error) { return { accepted: false, calls, name: error.name, code: error.code }; }
        });
        assert.deepEqual(answer, { accepted: false, calls: 0, name: "DicomwebError", code: "Aborted" });
        assert.deepEqual(await page.evaluate(() => window.__dwPosts.slice()), posts);
        assert.deepEqual(await lwRawWitness("dwPreAbort"), before);
      });
    });
    for (const supplied of [true, false]) {
      await check(`DW7 initial abort while actual ready is held, supplied worker ${supplied}, owns startup disposal`, async () => {
        const name = supplied ? "dwReadySupplied" : "dwReadyOwned";
        let primary = null;
        try {
          await waveCanvas(name); await lwInstallScaffolding();
          await page.evaluate(async ({ name, supplied }) => {
            const { loadVideo } = await import("/lib/video.js");
            const NativeWorker = window.Worker;
            window.__dwNativeWorker = NativeWorker;
            window.__dwStartup = { fetches: 0, posts: [], terminations: 0, count: 0, answer: null };
            // Preserve a real Worker. Only its production entry is prefixed
            // with the same actual-ready hold used by both ownership cases.
            window.Worker = class extends NativeWorker {
              constructor() {
                super("/dw-ready-hold.mjs", { type: "module" });
                const add = this.addEventListener.bind(this), remove = this.removeEventListener.bind(this);
                const live = new Map();
                this.addEventListener = (type, listener, options) => {
                  if (!live.has(type)) live.set(type, new Set()); live.get(type).add(listener); add(type, listener, options);
                };
                this.removeEventListener = (type, listener, options) => { live.get(type)?.delete(listener); remove(type, listener, options); };
                this.__dwLive = live;
                const post = this.postMessage.bind(this), terminate = this.terminate.bind(this);
                this.postMessage = (message, transfer) => { window.__dwStartup.posts.push(message.type ?? message.op); post(message, transfer); };
                this.terminate = () => { window.__dwStartup.terminations += 1; terminate(); };
                window.__videoWorker = this; window.__lwRow = { worker: this, source: null };
                window.__dwHeldReady = window.__lwWait(this, "actual startup ready was not held", 90_000, data => data?.op === "dwreadyheld");
              }
            };
            window.__dwAbort = new window.AbortController();
            window.__dwStartup.promise = loadVideo({ canvas: document.getElementById(name), moduleUrl: "/lw-presentation-glue.mjs",
              dicomweb: window.__dwRequest("wado-uri", { signal: window.__dwAbort.signal,
                fetch: (...args) => { window.__dwStartup.fetches += 1; return window.fetch(...args); } }),
              ...(supplied ? { worker: () => new window.Worker() } : {}) }).then(
                source => { window.__lwRow.source = source; window.__dwStartup.count += 1; window.__dwStartup.answer = { accepted: true }; },
                error => { window.__dwStartup.count += 1; window.__dwStartup.answer = { accepted: false, name: error.name, code: error.code }; });
            await window.__dwHeldReady;
          }, { name, supplied });
          const answer = await page.evaluate(async () => {
            window.__dwAbort.abort(); await window.__lwRace(window.__dwStartup.promise, 30_000, "initial abort did not settle");
            const state = window.__dwStartup, worker = window.__videoWorker;
            return { answer: state.answer, count: state.count, fetches: state.fetches, posts: state.posts.slice(),
              terminations: state.terminations, listeners: Array.from(worker.__dwLive.values(), set => set.size).reduce((a, b) => a + b, 0),
              handlersClear: { message: worker.onmessage === null, error: worker.onerror === null, messageerror: worker.onmessageerror === null },
              handlerTypes: [typeof worker.onmessage, typeof worker.onerror, typeof worker.onmessageerror] };
          });
          assert.deepEqual(answer, { answer: { accepted: false, name: "DicomwebError", code: "Aborted" }, count: 1,
            fetches: 0, posts: ["start", "release"], terminations: supplied ? 0 : 1, listeners: 0,
            handlersClear: { message: true, error: true, messageerror: true }, handlerTypes: ["object", "object", "object"] });
          if (supplied) {
            const released = await page.evaluate(async () => {
              const worker = window.__videoWorker;
              const released = window.__lwWait(worker, "late actual ready release missing", 30_000, data => data?.op === "dwreadyreleased");
              worker.postMessage({ op: "dwreadyrelease" }); return await released;
            });
            assert.equal(released.hadHold, true);
            await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
            assert.deepEqual(await page.evaluate(() => ({ count: window.__dwStartup.count, fetches: window.__dwStartup.fetches,
              posts: window.__dwStartup.posts.slice(), terminations: window.__dwStartup.terminations })),
              { count: 1, fetches: 0, posts: ["start", "release", "dwreadyrelease"], terminations: 0 });
          }
        } catch (error) { primary = error; }
        finally {
          try { await page.evaluate(() => { if (window.__dwNativeWorker) window.Worker = window.__dwNativeWorker; }); }
          catch (error) {
            if (primary === null) primary = error;
            else console.log(`DW startup constructor restoration beside primary failure: ${String(error)}`);
          }
          const problem = await lwRowCleanup();
          if (primary === null && problem !== null) primary = new Error(problem);
          else if (problem !== null) console.log(`DW startup cleanup beside primary failure: ${problem}`);
        }
        if (primary !== null) throw primary;
      });
    }
    for (const newerFails of [true, false]) {
      await check(newerFails
        ? "DW5 actual accepted A adopts while newer remote HTTP is pending and then fails"
        : "DW6 abort after actual native acceptance cannot undo its own successful result", async () => {
        const name = newerFails ? "dwPendingFailure" : "dwAbortPosted";
        let release = () => {}, reached;
        const held = new Promise(resolve => { reached = resolve; });
        const gate = new Promise(resolve => { release = resolve; });
        const pattern = "**/__dw_hold?*";
        try {
          if (newerFails) await page.route(pattern, async route => {
            const response = await route.fetch(); assert.equal(response.status(), 200);
            reached(); await gate; await route.fulfill({ response });
          });
          await dwRow(name, null, async () => {
            await dwFrame(name, 3);
            const accepted = await page.evaluate(async () => {
              const worker = window.__videoWorker;
              const armed = window.__lwWait(worker, "DW opened arm missing", 30_000, data => data?.op === "b3armed");
              worker.postMessage({ op: "b3arm" }); await armed;
              const held = window.__lwWait(worker, "DW actual native opened result not held", 90_000, data => data?.op === "b3held");
              window.__dwAbort = new window.AbortController();
              window.__dwA = { count: 0, answer: null };
              window.__dwA.promise = window.__video.openDicomweb(window.__dwRequest("wado-uri", { signal: window.__dwAbort.signal })).then(
                () => { window.__dwA.count += 1; window.__dwA.answer = { accepted: true }; },
                error => { window.__dwA.count += 1; window.__dwA.answer = { accepted: false, name: error.name, code: error.code }; });
              return await held;
            });
            assert.equal(accepted.samples, FRAMES);
            assert.ok(Number.isInteger(accepted.epoch) && accepted.epoch > 0);
            const post = await page.evaluate(id => window.__dwPosts.find(row => row.id === id), accepted.requestId);
            assert.equal(post.kind, "dicomweb");
            assert.equal(await page.evaluate(() => window.__dwA.count), 0);
            if (newerFails) {
              await page.evaluate(() => {
                const transport = window.fetch;
                window.__dwB = { count: 0, answer: null };
                const request = window.__dwRequest("wado-uri", { wadoUriUrl: window.location.origin + "/__dw_hold",
                  fetch: async (input, init) => { await transport(input, init); throw new TypeError("synthetic transport failure after real HTTP"); } });
                window.__dwB.promise = window.__video.openDicomweb(request).then(
                  () => { window.__dwB.count += 1; window.__dwB.answer = { accepted: true }; },
                  error => { window.__dwB.count += 1; window.__dwB.answer = { accepted: false, name: error.name, code: error.code }; });
              });
              let timeout;
              await Promise.race([held, new Promise((_, reject) => { timeout = setTimeout(() => reject(new Error("newer DW HTTP was not held")), 60_000); })]).finally(() => clearTimeout(timeout));
            } else await page.evaluate(() => window.__dwAbort.abort());
            await page.evaluate(async () => {
              const worker = window.__videoWorker;
              const released = window.__lwWait(worker, "DW actual opened release missing", 30_000, data => data?.op === "b3released");
              worker.postMessage({ op: "b3release" });
              if (!(await released).hadHold) throw new Error("DW native opened hold disappeared");
              await window.__dwA.promise;
            });
            assert.deepEqual(await page.evaluate(() => ({ count: window.__dwA.count, answer: window.__dwA.answer })),
              { count: 1, answer: { accepted: true } });
            assert.equal((await lwState()).initializerCalls, 1);
            await dwFrame(name, 5);
            const before = await lwRawWitness(name), posts = await page.evaluate(() => window.__dwPosts.slice());
            if (newerFails) {
              assert.equal(await page.evaluate(() => window.__dwB.count), 0);
              release(); await page.evaluate(() => window.__dwB.promise);
              assert.deepEqual(await page.evaluate(() => ({ count: window.__dwB.count, answer: window.__dwB.answer })),
                { count: 1, answer: { accepted: false, name: "DicomwebError", code: "Network" } });
              assert.deepEqual(await page.evaluate(() => window.__dwPosts.slice()), posts);
              assert.deepEqual(await lwRawWitness(name), before);
            }
            assert.equal(await page.evaluate(() => window.__dwA.count), 1);
          }, "/dw-hold.mjs");
        } finally { release(); if (newerFails) await page.unroute(pattern); }
      });
    }

    await check("AC26 final message census includes every DICOMweb row and its cleanup", async () => {
      const records = await page.evaluate(() => window.__probe);
      const observed = JSON.stringify(records);
      assert.ok(!observed.includes("VideoFrame"), "a VideoFrame crossed during the complete library run");
      assert.ok(!observed.includes("ImageBitmap"), "an ImageBitmap crossed during the complete library run");
    });

    if (consoleErrors.length > 0) {
      console.log(`console errors: ${JSON.stringify(consoleErrors)}`);
    }
    if (pageErrors.length > 0) {
      console.log(`page errors: ${JSON.stringify(pageErrors)}`);
    }
    // The uncaught error row's fixed tagged exception is the only error
    // this run may have produced. Nothing is silenced: any other console
    // or page error fails the run here, beside the per-row classification
    // inside the row itself.
    const untagged = [...consoleErrors, ...pageErrors]
      .filter((entry) => !entry.includes(B2E_ERROR_TAG));
    if (untagged.length > 0) {
      failures.push(`untagged console or page errors outside the row's tagged exception: ${JSON.stringify(untagged)}`);
    }
  } finally {
    const cleanup = await Promise.allSettled([
      Promise.resolve().then(() => browser?.close()),
      Promise.resolve().then(() => server.close()),
    ]);
    for (let at = 0; at < cleanup.length; at += 1) {
      if (cleanup[at].status === "rejected") {
        const problem = `${at === 0 ? "browser" : "server"} cleanup failed: ${String(cleanup[at].reason)}`;
        failures.push(problem); console.log(problem);
      }
    }
  }
  if (failures.length > 0) {
    console.log(`FAILED: ${failures.join(", ")}`);
    process.exit(1);
  }
  console.log(`all ${checks} browser checks passed: standing identity ${FRAMES} of ${FRAMES}, AC12 planes byte-exact over ${FRAMES} frames, wave A instance embedded identities all ${FRAMES} under the publication witness, the wave B1a and B1b held-support races settled Superseded16 exactly once, the five wave B1c and B1d invalid races preserved the seed's selection and pixels, the two wave B2a held-copy replacements retired A's show and frame while B republished its retained frame, copy-close observed, the two wave B2b range rows kept the accepted cine range and the complete named ring and shown histories through the Instance20 refusal and an unchanged same-tuple resize whose own acknowledgement named the worker's current accepted epoch without republishing, the wave B2b copy close case rejected the held show5 promise Released17 exactly once at public close, kept the producer's retained index3 and revision with the Session selection5 and the seed3 physical bitmap after the release-handler barrier, recorded the native shown refusal17 by its own request id, closed the exact held frame once with null format and zero coded dimensions after the same real layout's release with no duplicate close, no second settlement and no late successful shown reply, and refused the later setFrame17, shape-valid open0 and state resize locally without posting, the wave B2b support close case rejected the held crop4 candidate promise Released17 exactly once at public close before the answer's release, bound the reached-hold notice to the candidate's own request id, intent and instance kind, recorded the candidate's own native opened Superseded16 by its own id and intent after the answer's release and the continuation barrier, kept decoder construction and configuration at the accepted decoder's own post-seed baselines, one constructor and two configurations with the second the accepted decoder's own decode-feed reconfiguration during the seed show, and the one close belonging to the accepted old decoder's release, kept the Session selection3 with count60 and the seed3 physical RGBA, extent, opacity, metadata, named ring and callback histories retained, and refused the later setFrame17, shape-valid open0 and state resize locally without posting, the wave B2b uncaught-worker-error case rejected the pending crop4 candidate VideoError0 exactly once on the browser's actual tagged Worker error event and the single public onError callback with the settlement observed separately from the event, kept the seed source adopted with no extra source request across the hold and the throw, refused the later and repeated setFrame0, shape-valid open0 and state resize locally without posting, answered a fresh nonce diagnostic task barrier from the same still-live worker, released the held original support answer unchanged, recorded the released candidate's own native opened acceptance by its own id, intent and accepted epoch with no main-thread adoption of metadata, range, shown claim, frame or ring, and kept the seed3 physical RGBA, extent and pixel opacity with the named ring and callback histories retained without a recovery show, classified every publication by the fixture-derived chroma contrast, and cleared the range only on the opposite source's adoption, the three wave B3a cases held A's actual successful opened reply only after native acceptance and production reply construction, recorded a shape-valid invalid raw B's own posted request and own native NotVideo refusal by its own id and intent, released A's same opened reply once and settled A's success exactly once, adopted A's own count4 visible56 epoch with the shown claim reset in case one and case three, preserved a newer actually accepted B permanently in case two through its own post-adoption range 48..59, show50, opaque worker-DOM pixels, selection, shown reply and named ring history against A's later own success, observed the FIFO page order notice received then B issued then A's opened delivered in case three through the synchronous no-gap notice listener, recorded A's first show2 exactly one posted show, exactly one delegated native video_show call and nonzero actual decode submissions separately, classified each crop publication by its chromatic contrast and the identity publications by zero chromatic pixels, and kept every row's source close, supplied-worker termination, pending waits, deadlines and page listeners in a row-owned finally with a passing row failing on any cleanup problem, no frame on the main thread, and the three wave B3b source and geometry controls refused the old source's public show2 by its own Superseded16 before any delegated native video_show call, decode submission or selection movement while its accepted crop4's opened reply was still held, released that same reply once and qualified A's first show2, observed the changed stale resize retire the physically cleared bitmap under the foreign accepted epoch with changed true, a null producer index, a new producer revision and zero native publish, show and decode calls, release the already produced original shown success before the adoption without reviving the blank canvas, and post the duplicate public2 to its own stale16 refusal instead of a zero-post duplicate success before recovering at the current 64x48 through the nonsquare bitmap witness, and observed the unchanged stale resize acknowledge the foreign epoch with changed false while the seed3 bitmap's hash, extent and opacity stayed beside the installation's null producer index and advanced revision, and the duplicate public3 resolve with zero posted show and zero native show, publish or decode calls once geometry pending had cleared, before its own release, adoption and qualified show2 recovery, and the three LW9 held failed-publication rows released the exact accepted-but-failed reply once with its own error0 callback exactly once and no invented batch, preserved the later successful show5 and resize associations, revisions, extents, pixels, metadata and range through the release, and each same-index show5 kept the duplicate fast path with zero posted show, zero delegated video_show and zero decode`);
  process.exit(0);
}

await main();
