/**
 * The folder viewer's volume worker. F-203 slice D, over the volume session
 * exports of `crates/ocelli-wasm/src/volume.rs` and the landed
 * `writeVolumeInstance` of `packages/core/src/bulk.ts`.
 *
 * The worker holds up to eight cells' dedicated OffscreenCanvas elements,
 * one staged set of instance bytes per series key, and the residency table
 * the wasm module keeps. Encoded bytes go in through the bulk channel and
 * planes go out onto the cells' canvases the worker owns. No export returns
 * pixels, so no message of this worker ever carries a pixel buffer: the
 * replies are facts, a probe's one value and patient point, and the ring's
 * events. A view over wasm linear memory is built in exactly two files,
 * `bulk.ts` and `panic.ts`, and in no other production file. This worker
 * constructs none.
 *
 * ## The message contract, for the page owner
 *
 * Page to volume worker, on the Worker postMessage channel. Every message
 * is an options object whose own keys must be exactly the kind's list,
 * refused the F-230 way (`refuseUnknownOptions`) otherwise. `id` is the
 * page's correlation id, a non-negative safe integer, echoed on every
 * correlatable reply.
 *
 *   stage     { kind, id, canvas, viewport, width, height, dpr,
 *               generation, testTrap? }
 *   bytes     { kind, id, generation, series, viewport, index,
 *               responseKind, boundary?, buffer }   [buffer] transferred
 *   construct { kind, id, generation, series, viewport }
 *   plane     { kind, id, generation, series, viewport, mode, index,
 *               horizontal, vertical }
 *   ray       { kind, id, generation, series, viewport, azimuthDeg,
 *               elevationDeg, panXmm, panYmm, zoom }
 *   fusion-prepare { kind, id, viewport, generation, back, front }
 *                  each side { series, residencyId, claim? }
 *                  Residency 0 adopts or constructs. A local claim is
 *                  consumed on successful prepare and requires residency 0.
 *   fusion-local-claim   { kind, id, viewport, generation, series }
 *   fusion-local-bytes   { kind, id, viewport, generation, series, claim,
 *                          index, buffer } [buffer] transferred
 *   fusion-local-cancel  { kind, id, viewport, generation, series, claim }
 *             Cancels the captured lease, even after the viewport advances.
 *   fusion    { kind, id, viewport, generation, serial, mode, index, back, front, extent? }
 *             each side { series, residencyId, centre, width, opacity,
 *                         invert, function, preset }
 *             An optional { width, height, dpr } changes the applied
 *             pair's extent. The reply includes its real backing dimensions.
 *   fusion-probe { kind, id, viewport, generation, serial, mode, index,
 *                  back, front, column, row }
 *             Each side names its series and residency. The fusionProbe
 *             reply echoes the address and returns one patient point and
 *             optional stored values for the two sides.
 *   fusion-release { kind, id, viewport, generation, serial }
 *             Serial is a nonzero bigint. `fusionPrepared` returns the
 *             ticket with both resolved sources. `fusionFacts` echoes that
 *             ticket and adds the applied mode, index, grid extent, fitted
 *             device rectangle and cumulative GPU counts. Release replies
 *             with a status for the exact viewport and generation.
 *   rayAppearance { kind, id, generation, series, viewport, residencyId, change }
 *             Change selects one of opacity, colour, shade, clip or reset.
 *   window    { kind, id, generation, series, viewport, centre, width,
 *               invert, function }
 *   resize    { kind, id, generation, viewport, width, height, dpr }
 *   probe     { kind, id, generation, series, viewport, column, row }
 *   cursor    { kind, id, source, targets }
 *             source  { kind: "cell", viewport, generation, series,
 *                       column, row }
 *                     | { kind: "point", x, y, z, frame }
 *             targets [ { viewport, generation, series }, ... ]
 *   release   { kind, id, generation, series, viewport }
 *   status    { kind, id }                          the frame's drain
 *                                                   request, the ring's
 *                                                   one drain per
 *                                                   animation frame
 *
 * `stage` with a `canvas` is the bind: the cell's dedicated canvas element,
 * transferred once, bound through `attachVolumeCanvas`, which resolves the
 * tier and answers 1 for a GPU surface and 0 for tier C. The lazy wasm
 * instance loads on the first bind. `testTrap` is the test-only arming
 * field of D8, present on an armed page's bind only, one-shot: the first
 * bind arms the panic-probe build's trap point after the bind succeeds,
 * every later bind of the respawned spawn sends false, and the unarmed
 * page omits the field. A stage without a canvas is the
 * replacement marker for a bound cell: it carries the page's new
 * `generation` for the cell and nothing else changes. A canvas binds once
 * per spawn, so a bind for a cell that already holds one is refused, and a
 * spawn is the page's replacement path, the trap recovery.
 *
 * `generation` is the page's per-cell token. The page bumps it whenever it
 * re-stages the cell, across a trap respawn and on a series replace, and
 * every per-cell message carries the value it captured when it was
 * prepared. The worker checks it against the cell's stored value before
 * anything is applied and refuses a mismatch `InvalidValue`, and every
 * success reply echoes the cell's current generation, so a reply from a
 * generation the page has left behind is discarded before use.
 *
 * `bytes` carries one instance's encoded body as an ArrayBuffer with the
 * transfer list `[buffer]`, its series key, the sending cell's `viewport`
 * and generation, and its `index`, the slice's position in the page's stack
 * order, Instance Number, then file name, then frame, dense over the
 * staged images, so a construct never sees a gap. `responseKind` 0 is raw
 * local file bytes and 1 a multipart WADO-RS instance body, which carries
 * its `boundary`. The staging runs through the landed
 * `writeVolumeInstance`, whose ticketed shape allocates, captures the
 * ticket, copies the bytes and commits by ticket, releasing the ticket on
 * any refusal. A later stage of an index replaces that slot.
 *
 * The per-series messages `plane`, `window` and `probe` carry `series`,
 * and the worker names the volume they ask for through
 * `volume_residency`. The cursor message carries `series` nested in its
 * source and in each target, resolved the same way. Every reply about a
 * volume and every ring event carries its residency id, so a reply for a
 * replaced or evicted residency is discarded before use. A refused probe
 * or cursor lands no ring event and names the refusal in its own reply,
 * the lead ruling after slice C2b review pass 1, because a pointer's
 * batched moves would flood the 256-event ring.
 *
 * `plane` carries the mode, 0 acquired, 1 axial, 2 sagittal, 3 coronal,
 * 4 oblique and 5 between slices, plus the index and two oblique angles.
 * Mode 0 maps a staged stack position to the physical slice. Mode 5
 * takes a spatial index directly and returns its committed origin and
 * position. All three numbers travel on every plane message; the
 * modes that do not use one read zero. `window` carries the numeric centre,
 * width, invert flag and VOI LUT Function, wire code 0 LINEAR, 1
 * LINEAR_EXACT, 2 SIGMOID, and updates without a re-reslice. A
 * `fileWindowIndex` key on a window message is refused by its own name,
 * because a plane has no file window.
 *
 * F-253 slice 3a adds `slab`, Q1's ruling: the same mode, index and angle
 * fields as a plane, plus `thicknessMm` in millimetres and `blend`, wire
 * code 0 composite, 1 MIP, 2 MinIP, 3 average, the shader's own codes. A
 * thickness of 0 or negative zero refuses `slab-thickness`, AC14 as ruled
 * after slice 3a review pass 1, D1: the message never draws the plane,
 * because Q1's thickness-0 rule is the page's own, which sends `plane` at
 * 0 and never `slab`. The thickness's finiteness is the admission's own
 * refusal, `slab-thickness`, so the field asks only for a number and the
 * reply names the slab rule and not the generic invalid value. A refusal
 * reply carries its code and name, the requested frame's maximum in its
 * own field from the refusal record the worker keeps, and the cell's
 * drawn slab record under `drawn` when one is held, ruling S5, so the
 * drawn record's own maximum never overwrites the requested one. The
 * refused maximum is never written into the cell, D1 and S1's lead
 * ruling after slice 3b review pass 6: the cell's reads compute from the
 * current state, and a refusal whose frame did not resolve leaves the
 * maximum out, the field absent, N1's lead ruling after slice 3b review
 * pass 7, the drawn record riding beside it under `drawn`.
 *
 * Volume worker to page, with a DICOM Blob only on explicit capture. No
 * framebuffer, ArrayBuffer or transfer list leaves the worker:
 *
 *   status     { kind, id, ok, code?, name?, generation, residencyId?,
 *               ... }                   every lifecycle reply, construct
 *                                       and refusal included: the
 *                                       construct's success carries the
 *                                       residency id and the extents, a
 *                                       refusal carries its code and name
 *   facts      { kind, id, ok, viewport, generation, residencyId, width,
 *               height, columnMm, rowMm, absent, letters, windowCentre,
 *               windowWidth, windowFunction, maxThicknessMm }
 *                                       the plane reply, parsed from the
 *                                       fixed 64-byte record, D9's
 *                                       applied window and F-253's
 *                                       trailing slab maximum included
 *   slabFacts  { kind, id, ok, viewport, generation, residencyId, ...the
 *               facts fields, sampleCount, blend, stepMm, thicknessMm,
 *               index }
 *                                       the slab reply, parsed from the
 *                                       fixed 96-byte record, F-253
 *                                       slice 3a
 *   rayFacts   { kind, id, ok, viewport, generation, residencyId,
 *               azimuthDeg, elevationDeg, panXmm, panYmm, zoom, width,
 *               height, residentBricks, totalBricks, millimetresPerPixel,
 *               brickUploads, submissions, budgetBytes, usedBytes,
 *               peakBytes, hits, misses, speculativeAdmissions,
 *               speculativeReleases, prefetchCandidates,
 *               speculativePromotions, lod }
 *                                       residentBricks of totalBricks are
 *                                       the bound prefix of the level 0
 *                                       bricks in view. lod is { state,
 *                                       level, visibleBricks, totalBricks },
 *                                       F-120's selected level, reported
 *                                       and not drawn. A refused ray reply
 *                                       carries lod too.
 *   rayAppearanceFacts { kind, id, ok, viewport, generation, residencyId,
 *                        opacity, colour, ambient, diffuse, planes, centre,
 *                        brickUploads, submissions }
 *   probe      { kind, id, ok, viewport, generation, residencyId, value?,
 *               patientX?, patientY?, patientZ?, refusal? }
 *                                       the probe's own reply
 *   cursor     { kind, id, ok, residencyId?, generation?, point?, frame?,
 *               targets, refusal? }
 *                                       the cursor's own reply: a cell
 *                                       source carries the residency id,
 *                                       generation, point and frame the
 *                                       page forwards to /cursor, a
 *                                       refused call carries the refusal
 *                                       and empty targets, and each
 *                                       target carries its residency id,
 *                                       the held plane's stamp, the
 *                                       status, the moved index in the
 *                                       page's terms, the signed
 *                                       distance, the page point and the
 *                                       threshold and outside flags
 *   events     { kind, events }           the drained ring's forwarded
 *                                       copy, each event carrying its
 *                                       residency id
 *   trap       { kind, code }             a wasm trap, permanently
 *
 * The ring is drained once per animation frame, decision D4, in the same
 * frame callback that flushes the page's batched requests: the frame's
 * `status` message is the one drain trigger, and no message drains the
 * ring as a side effect and no timer ever runs. A drained event is
 * forwarded as plain data with its residency id from the payload's first
 * eight bytes, and a refused event carries the refusal code from bytes
 * 8..12 with the name the vocabulary below answers. A construct, plane or
 * window refusal names itself in its own reply from the record the failed
 * call left, `volume_refusal_code`, so a refusal never waits a frame for
 * its name.
 *
 * ## Codes
 *
 * A refusal reply's `code` is either the `OcelliErrorCode` of the landed
 * shell refusal that produced it (UnknownOption, InvalidOptions, InvalidValue,
 * AllocationRefused, CommitRefused, LengthMismatch, ExportUnavailable,
 * CoreLoadFailed) or, for a refusal the wasm module named through its ring
 * event or its async error string, the volume vocabulary's own numeric code
 * and name. The name table below is transcribed from the one table
 * `VolumeRefusal::code` and `VolumeRefusal::name` form in
 * `crates/ocelli-wasm/src/volume.rs`, and a test pins its well-known rows.
 * No UID, unknown value, exception text, parser data or body content is
 * ever echoed.
 *
 * ## The trap
 *
 * Every wasm export call is wrapped. A `WebAssembly.RuntimeError` reads the
 * panic record through the two integers cached at instantiation, with no
 * further export call, posts the plain numeric trap code, and poisons this
 * worker permanently: every later message is answered with the same trap
 * and no export call. Recovery is owner respawn: the page respawns the
 * worker, replaces the cell canvases, re-stages and bumps every generation.
 */

const BULK_URL = "/lib/ocelli-core/bulk.js";
const PANIC_URL = "/lib/ocelli-core/panic.js";
const LOAD_URL = "/lib/ocelli-core/load.js";
const OPTIONS_URL = "/lib/ocelli-core/options.js";
const ERROR_URL = "/lib/ocelli-core/ocelli-error.js";
const GLUE_URL = "/lib/ocelli-volume/ocelli_wasm.js";

/** The per-kind own-key allowlists. Anything else is refused the F-230 way. */
const REQUEST_KEYS = {
  stage: ["kind", "id", "canvas", "viewport", "width", "height", "dpr", "generation", "testTrap"],
  "prompt-run": ["kind", "id", "viewport", "generation", "series", "residencyId",
    "revision", "index", "promptKind", "coordinates", "propagate", "model", "authorship"],
  "prompt-export": ["kind", "id", "viewport", "generation", "series", "residencyId", "attempt",
    "outputUids", "createdSeconds"],
  "prompt-cancel": ["kind", "id", "viewport", "generation", "attempt"],
  bytes: [
    "kind", "id", "generation", "series", "viewport",
    "index", "responseKind", "boundary", "buffer",
  ],
  "time-stage": ["kind", "id", "generation", "series", "viewport", "source", "time", "times", "attempt", "frames", "buffer"],
  "time-construct": ["kind", "id", "generation", "series", "viewport", "time", "times", "attempt", "preload"],
  "time-cancel": ["kind", "id", "generation", "series", "viewport", "time", "attempt"],
  "remote-bytes": ["kind", "id", "series", "index", "boundary", "buffer", "expected"],
  "remote-discard": ["kind", "id", "series"],
  construct: ["kind", "id", "generation", "series", "viewport", "segSources"],
  "seg-selection": [
    "kind", "id", "generation", "series", "viewport",
    "residencyId", "expectedRevision", "style", "buffer", "remote",
  ],
  "acquired-facts": ["kind", "id", "generation", "series", "viewport"],
  plane: [
    "kind", "id", "generation", "series", "viewport",
    "mode", "index", "horizontal", "vertical", "time",
  ],
  slab: [
    "kind", "id", "generation", "series", "viewport",
    "mode", "index", "horizontal", "vertical", "thicknessMm", "blend", "time",
  ],
  ray: [
    "kind", "id", "generation", "series", "viewport", "azimuthDeg",
    "elevationDeg", "panXmm", "panYmm", "zoom", "depth", "prefetch", "time",
  ],
  "ray-cost": [
    "kind", "id", "generation", "series", "viewport", "residencyId", "sequence",
    "azimuthDeg", "elevationDeg", "panXmm", "panYmm", "zoom", "depth", "time",
  ],
  "fusion-prepare": ["kind", "id", "viewport", "generation", "back", "front", "initialFrontWindow"],
  "fusion-local-claim": ["kind", "id", "viewport", "generation", "series"],
  "fusion-local-bytes": ["kind", "id", "viewport", "generation", "series", "claim", "index", "buffer"],
  "fusion-local-cancel": ["kind", "id", "viewport", "generation", "series", "claim"],
  fusion: ["kind", "id", "viewport", "generation", "serial", "mode", "index", "back", "front", "extent"],
  "fusion-probe": ["kind", "id", "viewport", "generation", "serial", "mode", "index", "back", "front", "column", "row"],
  "fusion-release": ["kind", "id", "viewport", "generation", "serial"],
  rayAppearance: ["kind", "id", "generation", "series", "viewport", "residencyId", "change"],
  "solid-camera": [
    "kind", "id", "generation", "series", "viewport", "residencyId",
    "expectedRevision", "azimuthDeg", "elevationDeg", "panXmm", "panYmm", "zoom",
  ],
  "solid-resize": [
    "kind", "id", "generation", "series", "viewport", "residencyId",
    "expectedRevision", "width", "height", "dpr",
  ],
  window: [
    "kind", "id", "generation", "series", "viewport",
    "centre", "width", "invert", "function",
  ],
  resize: ["kind", "id", "generation", "viewport", "width", "height", "dpr"],
  probe: ["kind", "id", "generation", "series", "viewport", "column", "row"],
  cursor: ["kind", "id", "source", "targets"],
  release: ["kind", "id", "generation", "series", "viewport"],
  status: ["kind", "id"],
  capture: ["kind", "id", "generation", "series", "viewport", "revision", "view"],
  "cancel-capture": ["kind", "id", "generation", "viewport"],
};

/** The cursor message's nested own-key allowlists, one per source kind
 * and one for every target. Each nested object is refused the F-230 way
 * on its own exact list, like the message itself. */
const CURSOR_SOURCE_KEYS = {
  cell: ["kind", "viewport", "generation", "series", "column", "row"],
  point: ["kind", "x", "y", "z", "frame"],
};
const CURSOR_TARGET_KEYS = ["viewport", "generation", "series"];
const RAY_APPEARANCE_KEYS = {
  opacity: ["kind", "preset"],
  colour: ["kind", "preset"],
  shade: ["kind", "ambient", "diffuse"],
  clip: ["kind", "planes"],
  reset: ["kind"],
};
const CLIP_PLANE_KEYS = ["originMm", "normal"];
const MAX_RAY_CLIP_PLANES = 6;
const RAY_APPEARANCE_TAGS = { opacity: 0, colour: 1, shade: 2, clip: 3, reset: 4 };

/** The worker's own capacity guard, AC23, the same eight the module's
 * per-cell table holds. The ninth cell refuses before any bind. */
const CAPACITY = 8;
const RAY_REQUEST_BYTES = 64;
const RAY_RECORD_BYTES = 188;
// F-120. Bytes 92 to 108 of every ray record are the level readout: state,
// level, visible bricks and total bricks of that level. State 0 is
// available. The others name why no level was selected.
// F-122. Bytes 108 to 180 carry the own-resource trace: budget, used and
// peak bytes, then the residency hit, miss, speculative-admission,
// speculative-release, prefetch-candidate and promotion counters.
const RAY_LOD_AT = 92;
const RAY_LOD_STATES = ["available", "pyramid-descriptors", "pyramid-refused", "pyramid-budget", "no-view"];
const queuedRays = Array(CAPACITY).fill(null);
const rayResidencies = new Uint32Array(CAPACITY);
const rayRequests = new DataView(new ArrayBuffer(CAPACITY * RAY_REQUEST_BYTES));
const rayReplies = new DataView(new ArrayBuffer(CAPACITY * RAY_RECORD_BYTES));
const recoveredRayReplies = new DataView(new ArrayBuffer(CAPACITY * RAY_RECORD_BYTES));
const rayAppearanceRequest = new DataView(new ArrayBuffer(304));
const rayAppearanceReply = new DataView(new ArrayBuffer(360));
const rayCostRequest = new DataView(new ArrayBuffer(64));
const rayCostReply = new DataView(new ArrayBuffer(80));
let queuedRayCount = 0;

const U32_MAX = 0xffff_ffff;
const U64_MAX = 0xffff_ffff_ffff_ffffn;
const FUSION_SOURCE_KEYS = ["series", "residencyId"];
const FUSION_PREPARE_KEYS = [...FUSION_SOURCE_KEYS, "claim"];
const FUSION_SIDE_KEYS = [...FUSION_SOURCE_KEYS, "centre", "width", "opacity", "invert", "function", "preset"];

// Fixed caller-owned records in volume/fusion/draw.rs. These views reference
// JS buffers and are independent of wasm linear memory.
const FUSION_PREPARE_BYTES = 24;
const FUSION_LOCAL_PREPARE_BYTES = 40;
const FUSION_TICKET_BYTES = 20;
const FUSION_PREPARE_WINDOW_BYTES = 40;
const FUSION_DRAW_BYTES = 80;
const FUSION_RESIZED_DRAW_BYTES = 104;
const FUSION_FACTS_BYTES = 80;
const FUSION_RESIZED_FACTS_BYTES = 88;
const FUSION_PROBE_BYTES = 40;
const FUSION_PROBE_FACTS_BYTES = 72;

// Dispatch serializes the synchronous fusion exports, so every frame can
// reuse the same fixed views without sharing live or transferred bytes.
const fusionPrepareCommand = new DataView(new ArrayBuffer(FUSION_PREPARE_BYTES));
const fusionLocalPrepareCommand = new DataView(new ArrayBuffer(FUSION_LOCAL_PREPARE_BYTES));
const fusionDrawCommand = new DataView(new ArrayBuffer(FUSION_DRAW_BYTES));
const fusionResizedDrawCommand = new DataView(new ArrayBuffer(FUSION_RESIZED_DRAW_BYTES));
const fusionPrepareBytes = new Uint8Array(FUSION_TICKET_BYTES);
const fusionDrawBytes = new Uint8Array(FUSION_FACTS_BYTES);
const fusionResizedDrawBytes = new Uint8Array(FUSION_RESIZED_FACTS_BYTES);
const fusionPrepareReply = new DataView(fusionPrepareBytes.buffer);
const fusionPrepareWindowBytes = new Uint8Array(FUSION_PREPARE_WINDOW_BYTES);
const fusionPrepareWindowReply = new DataView(fusionPrepareWindowBytes.buffer);
const fusionDrawReply = new DataView(fusionDrawBytes.buffer);
const fusionResizedDrawReply = new DataView(fusionResizedDrawBytes.buffer);
const fusionProbeCommand = new DataView(new ArrayBuffer(FUSION_PROBE_BYTES));
const fusionProbeBytes = new Uint8Array(FUSION_PROBE_FACTS_BYTES);
const fusionProbeReply = new DataView(fusionProbeBytes.buffer);

/** The section 17.3 ring copy's layout, in bytes. */
const EVENT_HEADER_BYTES = 16;
const EVENT_STRIDE = 48;
const EVENT_RING_PENDING_OFFSET = 0;
const EVENT_KIND_OFFSET = 0;
const EVENT_VIEWPORT_OFFSET = 4;
const EVENT_SEQ_OFFSET = 8;
const EVENT_PAYLOAD_OFFSET = 16;
/** The ring event kinds this worker forwards, from `boundary.rs`. */
const KIND_EVICTED = 1;
const KIND_DISPLACED = 2;
const KIND_REFUSED = 3;
const KIND_PRESSURE = 4;
const KIND_BUDGET_CHANGED = 5;
const KIND_PRESENTED = 6;
const KIND_RELEASED = 7;

/** The volume refusal vocabulary, transcribed from the one table
 * `VolumeRefusal::code` and `VolumeRefusal::name` form in
 * `crates/ocelli-wasm/src/volume.rs`. A refused ring event carries a code
 * at payload bytes 8..12, and the reply names it from here. Code 44 is the
 * worker's own refusal, the window message's file window index, and code
 * 45 the bind's device-open refusal, D2: both now stand in the module's
 * table too, review pass 3 S3, so the two vocabularies cannot collide and
 * neither refusal can answer 0. Codes 46 to 48 are the resize's own
 * refusals, S1's review pass 5 ruling: the canvas table's oversize
 * surface, a refused device scale and the tier C extent failure each name
 * their own cause, distinct from the bind's device-open. Codes 49 to 58
 * are the canvas-table rejections the pass 6 S1 ruling names, each its own
 * cause: the viewport range, a busy table, an absent surface, tier C with
 * no device, and the surface causes whose extent limit alone is the
 * oversize surface. */
const REFUSAL_NAMES = new Map([
  [2, "not-staged"],
  [3, "parse"],
  [4, "multiframe"],
  [5, "attribute"],
  [6, "unsupported-syntax"],
  [7, "decode"],
  [8, "too-few-slices"],
  [9, "duplicate-position"],
  [10, "non-uniform-spacing"],
  [11, "sheared-volume"],
  [12, "inconsistent-shear"],
  [13, "orthogonal-stack"],
  [14, "not-one-volume"],
  [15, "inconsistent-dimensions"],
  [16, "inconsistent-spacing"],
  [17, "unsupported-voxel-kind"],
  [18, "slice-out-of-range"],
  [19, "slice-size-mismatch"],
  [20, "modality-disagreement"],
  [21, "modality-lut-sequence"],
  [22, "residency-exceeded"],
  [23, "frame-attributes"],
  [24, "missing-frame-of-reference"],
  [25, "description-mismatch"],
  [26, "plane-out-of-range"],
  [27, "oblique-plane"],
  [29, "no-cell"],
  [30, "unknown-residency"],
  [31, "wrong-residency"],
  [32, "device-lost"],
  [33, "plane-mode"],
  [34, "capacity"],
  [35, "window"],
  [36, "no-sample"],
  [37, "plane-incomplete"],
  [38, "oversize-plane"],
  [39, "raster-refused"],
  [40, "second-interpolant"],
  [41, "tier-c-unavailable"],
  [42, "graph-refused"],
  [43, "stack-positions"],
  [44, "file-window-index"],
  [45, "device-open"],
  [46, "oversize-surface"],
  [47, "device-scale"],
  [48, "tier-c-extent"],
  [49, "viewport-out-of-range"],
  [50, "table-busy"],
  [51, "no-surface"],
  [52, "tier-c-no-device"],
  [53, "empty-extent"],
  [54, "no-render-attachment"],
  [55, "no-present-mode"],
  [56, "no-alpha-mode"],
  [57, "surface-format"],
  [58, "surface-create"],
  // N2, review pass 1: the cursor point source's Frame of Reference UID
  // over the 64 bytes PS3.5 Table 6.2-1 allows a UI, refused by name
  // rather than truncated into a different UID.
  [59, "cursor-uid-too-long"],
  // F-253's slab refusals, each with its own code from 60. The thickness
  // and normal leave the level lump's 28 for their own codes, and every
  // admission refusal answers for itself, AC23.
  [60, "slab-thickness"],
  [61, "slab-normal"],
  [62, "slab-extent"],
  [63, "slab-budget"],
  [64, "slab-blend"],
  [65, "slab-capacity"],
  [66, "slab-incomplete"],
  [67, "slab-probe"],
  [68, "remote-identity"],
  [69, "remote-stage-budget"],
  [70, "ray-camera"],
  [71, "ray-capacity"],
  [72, "ray-voxel"],
  [73, "ray-not-presented"],
  [74, "fractional-plane"],
  [75, "plane-not-presented"],
  [76, "fusion-active"],
  [77, "fusion-frame-mismatch"],
  [78, "fusion-stale"],
  [79, "fusion-controls"],
  [80, "fusion-not-presented"],
  [81, "fusion-unavailable"],
  [82, "fusion-budget"],
  [83, "ray-appearance"],
  [84, "ray-clip-count"],
  [85, "ray-clip-not-finite"],
  [86, "ray-clip-zero-normal"],
  [87, "seg-source"],
  [88, "seg-budget"],
  [89, "seg-overlap"],
  [90, "seg-mode"],
  [91, "seg-part10"],
  [92, "seg-colour"],
  [93, "seg-revision"],
  [94, "seg-contour"],
  [95, "seg-surface"],
  [97, "seg-fractional"],
  [98, "seg-labelmap"],
  [99, "fractional-resize-unpresented"],
  // F-314. VOI LUT not supported on the volume route, PS3.3 C.11.2.
  [100, "voi-lut-sequence"],
  // F-122. The GPU residency budget cannot admit the complete visible set.
  [101, "ray-pressure"],
  [102, "temporal-position-missing"],
  [103, "temporal-count-disagreement"],
  [104, "temporal-gap"],
  [105, "temporal-duplicate"],
  [106, "temporal-geometry-mismatch"],
  [107, "temporal-residency-exceeded"],
  [108, "temporal-fusion-unsupported"],
]);

/** A trap marker thrown by the export guard once the instance is poisoned. */
class TrapSignal extends Error {}

// Install the receiver before the first top-level await. Messages can
// arrive while the leaf imports are pending. Keep their transferred bodies
// in this FIFO until all module state has been initialized.
let startDispatch;
let tail = new Promise((resolve) => { startDispatch = resolve; });
self.onmessage = (event) => {
  tail = tail.then(() => dispatch(event.data)).catch(() => {});
};

// The leaf modules load at worker start, before dispatch: the refusal
// vocabulary itself is theirs, so an unknown first message must still be
// refused by name. The wasm instance is different, one lazy instance on
// the first bind.
const [bulkModule, panicModule, loadModule, optionsModule, errorModule] = await Promise.all([
  import(/* @vite-ignore */ BULK_URL),
  import(/* @vite-ignore */ PANIC_URL),
  import(/* @vite-ignore */ LOAD_URL),
  import(/* @vite-ignore */ OPTIONS_URL),
  import(/* @vite-ignore */ ERROR_URL),
]);

/** The glue namespace and the instance exports. Null until the first bind. */
let glue = null;
let instanceExports = null;
/** The panic record's two integers, cached once at instantiation. HLD 23. */
let panicPtr = 0;
let panicLen = 0;

let poisoned = false;
let lastTrapCode = 0;
/** The bound cells, viewport id to the cell's stored generation. */
const cells = new Map();
const CAPTURE_MUTATIONS = new Set([
  "stage", "construct", "plane", "slab", "ray", "window", "resize", "release",
  "rayAppearance", "seg-selection", "solid-camera", "solid-resize",
  "fusion-prepare", "fusion", "fusion-release",
]);

// Recovery can redraw other cells. An asynchronous capture must observe
// the same device epoch as the request it started from.
let captureDeviceEpoch = 0;
let capturePublication = 0;

function post(message, transfer) {
  if (transfer) self.postMessage(message, transfer);
  else self.postMessage(message);
}

/** The test-only probe, the render worker's named-counter pattern: the
 * capacity guard, the refusal vocabulary and the bound cell count, read by
 * the protocol tests through the realm. No production page reads it. */
self.__ocelliVolumeProbe = () => ({
  capacity: CAPACITY,
  refusalNames: REFUSAL_NAMES,
  cells: cells.size,
});

function invalid(code, message) {
  return new errorModule.OcelliError(code, message);
}

/**
 * Call one wasm export through the trap guard.
 *
 * A `WebAssembly.RuntimeError` reads the panic record with the cached
 * integers and no further export call, posts the plain code, poisons this
 * worker and rethrows. Every other error propagates to the operation's own
 * refusal handling.
 */
function guarded(name) {
  const fn = glue[name];
  return (...args) => {
    if (poisoned) {
      throw new TrapSignal();
    }
    try {
      return fn(...args);
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) {
        takeTrap();
      }
      throw error;
    }
  };
}

/** The camera drain's fixed-arity call keeps the warm path off the
 * variadic guard's rest array. Both exports use the same trap policy. */
function callRayExport(name, first, second, third) {
  if (poisoned) throw new TrapSignal();
  const fn = glue?.[name];
  if (typeof fn !== "function") {
    throw invalid("ExportUnavailable", `the volume glue has no ${name} export`);
  }
  try {
    return third === undefined ? fn(first) : fn(first, second, third);
  } catch (error) {
    if (error instanceof WebAssembly.RuntimeError) takeTrap();
    throw error;
  }
}

/** Await one async canvas export under the same guard. The canvas exports
 * reject with the refusal's own name string, which the caller maps. */
async function guardedAsync(name, ...args) {
  if (poisoned) {
    throw new TrapSignal();
  }
  try {
    return await glue[name](...args);
  } catch (error) {
    if (error instanceof WebAssembly.RuntimeError) {
      takeTrap();
    }
    throw error;
  }
}

/** Poison the instance. No export is called here, ever. */
function takeTrap() {
  poisoned = true;
  const record =
    instanceExports === null
      ? null
      : panicModule.readPanicRecord(instanceExports, panicPtr, panicLen);
  lastTrapCode = record === null ? panicModule.PANIC_FALLBACK_CODE : record.code;
  cells.clear();
  post({ kind: "trap", code: lastTrapCode });
}

/**
 * The one lazy wasm instance, on the first bind.
 *
 * `loadCore` keeps one instance per realm and maps a load failure to the
 * shell's `CoreLoadFailed`. The panic hook is installed before anything
 * else, then the record's two integers are cached and never read again.
 */
async function ensureInstance() {
  await loadModule.loadCore(async () => {
    if (glue === null) {
      // The one lazy glue import, at the first bind, inside the same
      // initialiser that instantiates the module. The namespace carries the
      // wasm-pack `default` initialiser beside the named wrapper exports
      // that `guarded` reads.
      glue = await import(/* @vite-ignore */ GLUE_URL);
    }
    let exports;
    try {
      exports = await glue.default();
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) {
        takeTrap();
      }
      throw error;
    }
    instanceExports = exports;
    if (Object.hasOwn(glue, "install_panic_hook") && typeof glue.install_panic_hook === "function") {
      guarded("install_panic_hook")();
    }
    panicPtr = guarded("panic_record_ptr")();
    panicLen = guarded("panic_record_len")();
  });
}

function requireExport(name) {
  if (glue === null || !Object.hasOwn(glue, name) || typeof glue[name] !== "function") {
    throw invalid("ExportUnavailable", `the volume glue has no ${name} export`);
  }
  return guarded(name);
}

// Both calls are private to this worker. The page message dispatcher has no
// inference request or tensor reply.
function checkInferenceGeneration(viewport, generation) {
  if (poisoned || cellGeneration(viewport) !== generation) throw new Error("gpu-inference-stale");
}

let inferenceProvider;

export function prepareVolumeInferenceTensor(viewport, generation, shape) {
  checkInferenceGeneration(viewport, generation);
  if (!(shape instanceof Uint32Array)) throw new Error("gpu-inference-invalid-tensor");
  return requireExport("prepareVolumeGpuTensor")(viewport, generation, shape);
}

export function packVolumeInferenceTensor(viewport, generation, residency, origin, extent) {
  checkInferenceGeneration(viewport, generation);
  if (!Number.isSafeInteger(residency) || residency < 1 || residency > 0xffff_ffff ||
      !(origin instanceof Uint32Array) || !(extent instanceof Uint32Array)) {
    throw new Error("gpu-inference-invalid-tensor");
  }
  return requireExport("packVolumeGpuTensor")(viewport, generation, residency, origin, extent);
}

export async function runVolumeGpuInference(request) {
  const { viewport, generation, input, output, model, inputName, outputName, prompt, checkCurrent } = request;
  checkInferenceGeneration(viewport, generation);
  if (!(input instanceof glue.VolumeGpuTensor) || !(output instanceof glue.VolumeGpuTensor) ||
      (prompt && !(prompt.tensor instanceof glue.VolumeGpuTensor))) {
    throw new Error("gpu-inference-invalid-tensor");
  }
  const device = () => {
    checkInferenceGeneration(viewport, generation);
    checkCurrent?.();
    const validate = requireExport("volumeGpuInferenceDevice");
    if (prompt) validate(viewport, generation, prompt.tensor, output);
    return validate(viewport, generation, input, output);
  };
  inferenceProvider ??= import("/lib/gpu-inference.js").catch(() => {
    inferenceProvider = undefined;
    throw new Error("gpu-inference-runtime");
  });
  const { runGpuInference } = await inferenceProvider;
  return runGpuInference({ input, output, model, inputName, outputName, prompt }, device);
}

/** The volume exports the landed `writeVolumeInstance` drives, in the
 * `SessionVolumeExports` shape, each call through the trap guard. */
function volumeExports() {
  return {
    memory: instanceExports.memory,
    volume_alloc: (len) => requireExport("volume_alloc")(len),
    volume_bulk_ticket: () => requireExport("volume_bulk_ticket")(),
    volume_release_bulk: (ticket) => requireExport("volume_release_bulk")(ticket),
    volume_stage: (
      ticket, len, series, instance, stack, kind, boundary,
    ) => requireExport("volume_stage")(
      ticket, len, series, instance, stack, kind, boundary,
    ),
    volume_stage_remote: (...args) => requireExport("volume_stage_remote")(...args),
  };
}

/** The current generation of one bound cell, or undefined. */
function cellGeneration(viewport) {
  return cells.get(viewport)?.generation;
}

/** The generation a viewport-bearing message must carry, checked against
 * the cell's stored value. A mismatch refuses before anything is applied. */
function checkedGeneration(viewport, claimed) {
  const current = cellGeneration(viewport);
  if (current === undefined || claimed !== current) {
    throw invalid("InvalidValue", "the message's generation is not the cell's current generation");
  }
  return current;
}

/** The cell's slot for a message that needs a bound cell, refused by the
 * module's own name when the viewport is not one. */
function requireCell(viewport) {
  if (!cells.has(viewport)) {
    throw named("no-cell", `the volume worker holds no cell ${viewport}`);
  }
}

/** A refusal with the volume vocabulary's own name, one the async canvas
 * exports answer with. */
function named(name, message) {
  const error = new errorModule.OcelliError("CommitRefused", message);
  error.refusalName = name;
  return error;
}

/** The no-plane mode `push_presented` writes when the worker cannot name
 * the plane it presented. No plane request carries it, the modes are 0 to
 * 5, so a presented event whose mode reads this forwards no plane fields. */
const NO_PLANE_MODE = 0xffffffff;

/**
 * Drain the ring once and return its parsed events, forwarding them as
 * plain data.
 *
 * The drained bytes are the glue's own return value, read immediately by
 * index into plain numbers and never stored as a view. Each forwarded
 * event carries its residency id from the payload's first eight bytes, and
 * a refused event carries the refusal code from bytes 8..12 with the name
 * the vocabulary below answers. A presented event carries the drawn
 * plane's page fields, D2's lead ruling after slice D review pass 7: the
 * mode at 8..12, the still index as an f64 at 12..20 and the two oblique
 * angles as f32s at 20..24 and 24..28, all little endian, and the drawn
 * slab's thickness as an f32 at 28..32, F-253 slice 3b's payload rule,
 * the staged span and never the requested thickness, 0.0 when the draw
 * names no slab, the fields `push_presented` writes. A presented event
 * whose mode reads
 * NO_PLANE_MODE names no plane, the window tick's present before any
 * plane drew, and forwards no plane fields. The caller reuses the returned
 * list to name its own refusals, so one message drains once.
 */
function drainRing() {
  const drained = requireExport("volume_drain_events")();
  const events = [];
  if (drained.byteLength >= EVENT_HEADER_BYTES) {
    const header = new DataView(
      drained.buffer, drained.byteOffset, drained.byteLength,
    );
    const pending = header.getUint32(EVENT_RING_PENDING_OFFSET, true);
    for (let index = 0; index < pending; index += 1) {
      const start = EVENT_HEADER_BYTES + index * EVENT_STRIDE;
      const kind = header.getUint32(start + EVENT_KIND_OFFSET, true);
      const viewport = header.getUint32(start + EVENT_VIEWPORT_OFFSET, true);
      const seq = header.getBigUint64(start + EVENT_SEQ_OFFSET, true);
      const payload = start + EVENT_PAYLOAD_OFFSET;
      const residency = Number(header.getBigUint64(payload, true));
      const event = { kind: eventKindName(kind), viewport, seq: Number(seq), residency };
      if (kind === KIND_REFUSED) {
        const code = header.getUint32(payload + 8, true);
        event.code = code;
        event.name = REFUSAL_NAMES.get(code) ?? "unknown-refusal";
      }
      if (kind === KIND_PRESENTED) {
        // The drawn slab's thickness as an f32 at 28..32, the staged
        // span, F-253 slice 3b's payload rule, forwarded on every
        // presented event, 0.0 when the draw names no slab.
        event.slabThickness = header.getFloat32(payload + 28, true);
        const mode = header.getUint32(payload + 8, true);
        if (mode !== NO_PLANE_MODE) {
          event.mode = mode;
          event.index = header.getFloat64(payload + 12, true);
          event.horizontal = header.getFloat32(payload + 20, true);
          event.vertical = header.getFloat32(payload + 24, true);
        }
      }
      if (kind === KIND_PRESENTED && event.mode !== undefined) {
        const cell = cells.get(viewport);
        if (cell) {
          forgetPromptResult(cell);
          cell.capturePublication = ++capturePublication;
          cell.captureResidency = residency;
        }
      }
      events.push(event);
    }
  }
  if (events.length > 0) {
    post({ kind: "events", events });
  }
  return events;
}

function eventKindName(kind) {
  switch (kind) {
    case KIND_EVICTED: return "evicted";
    case KIND_DISPLACED: return "displaced";
    case KIND_REFUSED: return "refused";
    case KIND_PRESSURE: return "pressure";
    case KIND_BUDGET_CHANGED: return "budget-changed";
    case KIND_PRESENTED: return "presented";
    case KIND_RELEASED: return "released";
    default: return `kind-${kind}`;
  }
}

/** The frame's one drain, S3: the page's flush callback sends `status`,
 * and this is the ring's only drain. No message drains as a side effect
 * and no timer ever runs. */
function runStatus() {
  const recovery = flushRays();
  return recovery ? recovery.then(drainStatusRing) : drainStatusRing();
}

function drainStatusRing() {
  try {
    drainRing();
  } catch {
    // A drained ring failure refuses nothing the page asked for. The next
    // frame's own drain answers instead.
  }
}

/** The refusal reply, a status with ok false, S2: every lifecycle reply and
 * refusal is a status. `id` is omitted when the message was too malformed
 * to carry one. A poisoned worker is silent here, because the trap reply
 * already reported it. A volume refusal names itself, an OcelliError names
 * its own code, and anything else refuses `decode`. */
function replyRefusal(id, error, context = {}) {
  if (poisoned || error instanceof TrapSignal) {
    return;
  }
  const reply = { kind: "status", ok: false, ...context };
  if (error?.refusalName !== undefined) {
    reply.code = refusalCodeOf(error.refusalName);
    reply.name = error.refusalName;
  } else if (error instanceof errorModule.OcelliError) {
    reply.code = error.code;
    reply.name = error.code;
  } else {
    reply.name = "decode";
  }
  if (id !== null && id !== undefined) {
    reply.id = id;
  }
  post(reply);
}

function refusalCodeOf(name) {
  for (const [code, named] of REFUSAL_NAMES) {
    if (named === name) {
      return code;
    }
  }
  return 0;
}

/** The facts record's own fields, read through one view. The two fixed
 * records share the layout, and each caller checks its own length. */
function parseFactsFields(view) {
  const letter = (offset) => String.fromCharCode(view.getUint8(offset));
  return {
    width: view.getUint32(12, true),
    height: view.getUint32(16, true),
    columnMm: view.getFloat64(20, true),
    rowMm: view.getFloat64(28, true),
    absent: view.getUint32(36, true),
    letters: [letter(40), letter(41), letter(42), letter(43)],
    windowCentre: view.getFloat32(44, true),
    windowWidth: view.getFloat32(48, true),
    windowFunction: view.getUint8(52),
    maxThicknessMm: view.getFloat64(56, true),
  };
}

/** Read the fixed 64-byte facts record into the flattened facts reply,
 * D9's applied window and F-253's trailing slab maximum included. */
function parseFactsRecord(record) {
  if (record.byteLength !== 64) {
    throw invalid("ExportUnavailable", "the facts record is not the fixed 64-byte record");
  }
  const view = new DataView(record.buffer, record.byteOffset, record.byteLength);
  return { ...parseFactsFields(view), resliceProvider: view.getUint8(53) === 1 ? "gpu" : "cpu" };
}

/** Read the current acquired plane's five finite scalar facts. */
function parseAcquiredFacts(record) {
  if (record.byteLength === 0) return null;
  if (record.byteLength !== 40) {
    throw invalid("ExportUnavailable", "the spatial facts record is not the fixed 40-byte record");
  }
  const view = new DataView(record.buffer, record.byteOffset, record.byteLength);
  const spatialIndex = view.getFloat64(0, true);
  const origin = [view.getFloat64(8, true), view.getFloat64(16, true), view.getFloat64(24, true)];
  const slicePositionMm = view.getFloat64(32, true);
  if (!Number.isFinite(spatialIndex) || spatialIndex < 0 || !origin.every(Number.isFinite)
    || !Number.isFinite(slicePositionMm)) {
    throw invalid("ExportUnavailable", "the acquired plane's spatial facts are invalid");
  }
  return { spatialIndex, origin, slicePositionMm };
}

/** Read the fixed 96-byte slab facts record into the flattened slab facts
 * reply, F-253 slice 3a: the 64-byte facts record's fields, then the
 * sample count, the blend wire code, the step, the thickness and the drawn
 * still index. */
function parseSlabFactsRecord(record) {
  if (record.byteLength !== 96) {
    throw invalid("ExportUnavailable", "the slab facts record is not the fixed 96-byte record");
  }
  const view = new DataView(record.buffer, record.byteOffset, record.byteLength);
  return {
    ...parseFactsFields(view),
    sampleCount: view.getUint32(64, true),
    blend: view.getUint32(68, true),
    stepMm: view.getFloat64(72, true),
    thicknessMm: view.getFloat64(80, true),
    index: view.getFloat64(88, true),
  };
}

/** Read the probe's fixed record: the 36-byte value record or the 32-byte
 * refusal record, told apart by length. */
function parseProbeRecord(record) {
  const view = new DataView(record.buffer, record.byteOffset, record.byteLength);
  if (record.byteLength === 36) {
    return {
      residency: Number(view.getBigUint64(0, true)),
      value: view.getFloat32(8, true),
      patient: [
        view.getFloat64(12, true),
        view.getFloat64(20, true),
        view.getFloat64(28, true),
      ],
    };
  }
  if (record.byteLength === 32) {
    let name = "";
    for (let offset = 12; offset < 32; offset += 1) {
      const char = view.getUint8(offset);
      if (char === 0) break;
      name += String.fromCharCode(char);
    }
    return {
      residency: Number(view.getBigUint64(0, true)),
      refusal: { code: view.getUint32(8, true), name },
    };
  }
  throw invalid("ExportUnavailable", "the probe record is neither fixed record");
}

/** The cursor reply's fixed layout: one 88-byte header, the point as
 * three f64 at 0..24 and the source UID NUL-padded to 64 bytes at 24..88,
 * then one 68-byte record per target: the residency id u64 at 0..8, the
 * held plane's stamp mode u32 at 8..12, the stamp's still index f64 at
 * 12..20, the two oblique angles f32 at 20..28, the status u32 at 28..32,
 * the moved index f64 at 32..40, the signed distance f64 at 40..48, the
 * page point as two f64 at 48..64, the threshold flag u8 at 64 and the
 * outside flag u8 at 65, little-endian throughout. */
const CURSOR_HEADER_BYTES = 88;
const CURSOR_TARGET_BYTES = 68;

/** The cursor record's status words, the one table `CursorStatus::code`
 * forms in `crates/ocelli-wasm/src/volume.rs`. */
const CURSOR_STATUS_NAMES = new Map([
  [0, "kept"],
  [1, "moved"],
  [2, "edge"],
  [3, "oblique-fixed-centre"],
  [4, "frame-of-reference"],
  [5, "degenerate"],
  [6, "fractional-fixed"],
]);

/** Read one target's fixed 68-byte record at `offset`. */
function parseCursorTarget(record, offset) {
  const view = new DataView(record.buffer, record.byteOffset, record.byteLength);
  return {
    residencyId: Number(view.getBigUint64(offset, true)),
    mode: view.getUint32(offset + 8, true),
    index: view.getFloat64(offset + 12, true),
    horizontal: view.getFloat32(offset + 20, true),
    vertical: view.getFloat32(offset + 24, true),
    status: CURSOR_STATUS_NAMES.get(view.getUint32(offset + 28, true)) ?? "unknown-status",
    movedIndex: view.getFloat64(offset + 32, true),
    distanceMm: view.getFloat64(offset + 40, true),
    pageX: view.getFloat64(offset + 48, true),
    pageY: view.getFloat64(offset + 56, true),
    threshold: view.getUint8(offset + 64) === 1,
    outside: view.getUint8(offset + 65) === 1,
  };
}

/** Read the cursor's fixed record: one header plus one fixed record per
 * target, parsed by exact length, or the 32-byte refusal record, the
 * probe refusal's own shape, told apart by length and read by the probe
 * record's own reader. */
function parseCursorRecord(record, targetCount) {
  if (record.byteLength === 32) {
    return parseProbeRecord(record);
  }
  if (record.byteLength !== CURSOR_HEADER_BYTES + targetCount * CURSOR_TARGET_BYTES) {
    throw invalid("ExportUnavailable", "the cursor record is neither fixed length");
  }
  const view = new DataView(record.buffer, record.byteOffset, record.byteLength);
  let frame = "";
  for (let offset = 24; offset < CURSOR_HEADER_BYTES; offset += 1) {
    const char = view.getUint8(offset);
    if (char === 0) break;
    frame += String.fromCharCode(char);
  }
  const targets = [];
  for (let index = 0; index < targetCount; index += 1) {
    targets.push(parseCursorTarget(record, CURSOR_HEADER_BYTES + index * CURSOR_TARGET_BYTES));
  }
  return {
    point: [
      view.getFloat64(0, true),
      view.getFloat64(8, true),
      view.getFloat64(16, true),
    ],
    frame,
    targets,
  };
}

function u32Field(value, name) {
  if (!Number.isSafeInteger(value) || value < 0 || value > U32_MAX) {
    throw invalid("InvalidValue", `the volume worker's ${name} is not a u32`);
  }
  return value;
}

function finiteField(value, name) {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    throw invalid("InvalidValue", `the volume worker's ${name} is not a finite number`);
  }
  return value;
}

function validateRayAppearance(change) {
  if (!change || typeof change !== "object" || Array.isArray(change) || !Object.hasOwn(RAY_APPEARANCE_KEYS, change.kind)) {
    throw invalid("InvalidOptions", "the ray appearance change kind is not supported");
  }
  optionsModule.refuseUnknownOptions("VolumeRayAppearance", change, RAY_APPEARANCE_KEYS[change.kind]);
  if ((change.kind === "opacity" && change.preset !== "flat" && change.preset !== "ramp")
    || (change.kind === "colour" && change.preset !== "grayscale" && change.preset !== "stops")
    || (change.kind === "shade" && ![change.ambient, change.diffuse].every((weight) =>
      Number.isFinite(weight) && weight >= 0 && weight <= 1))) {
    throw named("ray-appearance", "the ray appearance value is out of range");
  }
  if (change.kind === "clip") {
    if (!Array.isArray(change.planes)) throw invalid("InvalidOptions", "the clips must be an array");
    if (change.planes.length > MAX_RAY_CLIP_PLANES) throw named("ray-clip-count", "the ray accepts at most six clips");
    for (const plane of change.planes) {
      if (!plane || typeof plane !== "object" || Array.isArray(plane)) {
        throw invalid("InvalidOptions", "each clip must be a point and normal");
      }
      optionsModule.refuseUnknownOptions("VolumeRayClipPlane", plane, CLIP_PLANE_KEYS);
      if (![plane.originMm, plane.normal].every((point) =>
        Array.isArray(point) && point.length === 3 && Array.from(point).every(Number.isFinite))) {
        throw named("ray-clip-not-finite", "clip points and normals must be finite patient triples");
      }
    }
  }
  return change;
}

function fusionU64(value, field) {
  if (typeof value !== "bigint" || value <= 0n || value > U64_MAX) {
    throw invalid("InvalidValue", `fusion needs a nonzero u64 ${field}`);
  }
  return value;
}

function fusionFloat(value, name) {
  return finiteField(Math.fround(finiteField(value, name)), `${name} as f32`);
}

function validateFusionSide(data, kind) {
  const drawing = kind === "fusion";
  const preparing = kind === "fusion-prepare";
  if (data === null || typeof data !== "object" || Array.isArray(data)) {
    throw invalid("InvalidOptions", "fusion side is not an options object");
  }
  optionsModule.refuseUnknownOptions("VolumeWorkerFusionSide", data,
    drawing ? FUSION_SIDE_KEYS : preparing ? FUSION_PREPARE_KEYS : FUSION_SOURCE_KEYS);
  const series = u32Field(data.series, "fusion series");
  const residencyId = u32Field(data.residencyId, "fusion residency");
  if (!preparing && residencyId === 0) {
    throw invalid("InvalidValue", "fusion needs an admitted residency");
  }
  if (!preparing && !drawing) return { series, residencyId };
  if (preparing) {
    const claim = data.claim === undefined ? 0n : fusionU64(data.claim, "local claim");
    if (claim !== 0n && residencyId !== 0) {
      throw invalid("InvalidValue", "a local fusion claim cannot name a resident source");
    }
    return { series, residencyId, claim };
  }

  // Keep representability here and leave admissible window and opacity
  // domains with the native transaction, which owns pending-pin rollback.
  const centre = fusionFloat(data.centre, "fusion centre");
  const width = fusionFloat(data.width, "fusion width");
  const opacity = fusionFloat(data.opacity, "fusion opacity");
  return {
    series, residencyId, centre, width, opacity,
    invert: u32Field(data.invert, "fusion invert"),
    function: u32Field(data.function, "fusion window function"),
    preset: u32Field(data.preset, "fusion preset"),
  };
}

/**
 * Validate one incoming message against its kind's allowlist and types.
 * Unknown own keys are refused by the landed `refuseUnknownOptions`, so the
 * worker's vocabulary is exactly F-230's.
 */
function validateRequest(data) {
  if (data === null || typeof data !== "object" || Array.isArray(data)) {
    throw invalid("InvalidOptions", "volume worker message is not an options object");
  }
  const keys = REQUEST_KEYS[data.kind];
  if (keys === undefined) {
    throw invalid(
      "InvalidOptions",
      "volume worker message kind is not a supported volume operation",
    );
  }
  // The window message's file window index is refused by its own name
  // before the allowlist's generic unknown-option answer, S2: a plane has
  // no file window, and the refusal names the key that asked for one.
  if (data.kind === "window" && data.fileWindowIndex !== undefined) {
    throw named("file-window-index", "a plane has no file window index");
  }
  optionsModule.refuseUnknownOptions("VolumeWorkerMessage", data, keys);
  if (!Number.isSafeInteger(data.id) || data.id < 0) {
    throw invalid("InvalidValue", "volume worker message id is not a correlation id");
  }
  const request = { kind: data.kind, id: data.id };
  if (data.time !== undefined) request.time = u32Field(data.time, "time");
  if (data.kind === "stage") {
    request.viewport = u32Field(data.viewport, "viewport");
    request.generation = u32Field(data.generation, "generation");
    if (data.testTrap !== undefined && typeof data.testTrap !== "boolean") {
      throw invalid("InvalidValue", "stage testTrap is not a boolean");
    }
    request.testTrap = data.testTrap;
    if (data.canvas !== undefined) {
      if (
        typeof data.canvas !== "object" || data.canvas === null ||
        typeof data.width !== "number" || !Number.isFinite(data.width) ||
        typeof data.height !== "number" || !Number.isFinite(data.height) ||
        typeof data.dpr !== "number" || !Number.isFinite(data.dpr)
      ) {
        throw invalid("InvalidValue", "stage canvas bind is missing its extent");
      }
      request.canvas = data.canvas;
      request.width = data.width;
      request.height = data.height;
      request.dpr = data.dpr;
    }
  } else if (data.kind === "bytes") {
    request.generation = u32Field(data.generation, "generation");
    request.series = u32Field(data.series, "series");
    request.viewport = u32Field(data.viewport, "viewport");
    request.index = u32Field(data.index, "index");
    if (data.responseKind !== 0 && data.responseKind !== 1) {
      throw invalid("InvalidValue", "bytes responseKind is not one of the two");
    }
    request.responseKind = data.responseKind;
    if (!(data.buffer instanceof ArrayBuffer)) {
      throw invalid("InvalidValue", "bytes buffer is not an ArrayBuffer");
    }
    if (data.responseKind === 0) {
      if (data.boundary !== undefined) {
        throw invalid("InvalidValue", "raw bytes carry no boundary");
      }
    } else if (typeof data.boundary !== "string" || data.boundary === "") {
      throw invalid("InvalidValue", "multipart bytes carry no boundary");
    }
    request.buffer = data.buffer;
    request.boundary = data.boundary;
  } else if (data.kind === "time-stage" || data.kind === "time-construct" || data.kind === "time-cancel") {
    request.viewport = u32Field(data.viewport, "viewport");
    request.generation = u32Field(data.generation, "generation");
    request.series = u32Field(data.series, "series");
    request.time = u32Field(data.time, "time");
    request.attempt = u32Field(data.attempt, "attempt");
    if (!request.attempt) throw invalid("InvalidValue", "missing temporal attempt");
    if (data.kind !== "time-cancel") {
      request.times = u32Field(data.times, "times");
      if (request.times < 2 || request.time >= request.times) throw named("temporal-gap", "the timepoint is outside the series");
    }
    if (data.kind === "time-construct" && data.preload !== undefined) {
      if (typeof data.preload !== "boolean") throw invalid("InvalidValue", "preload is not a boolean");
      request.preload = data.preload;
    }
    if (data.kind === "time-stage") {
      request.source = u32Field(data.source, "source");
      if (!(data.buffer instanceof ArrayBuffer) || !data.buffer.byteLength ||
          !(data.frames instanceof Uint32Array) || !data.frames.length || data.frames.length % 2 ||
          data.frames.length > 131072) {
        throw named("stack-positions", "the file-frame and stack pairs are invalid");
      }
      request.buffer = data.buffer;
      request.frames = data.frames;
    }
  } else if (data.kind === "remote-bytes") {
    request.series = u32Field(data.series, "series");
    request.index = u32Field(data.index, "index");
    if (typeof data.boundary !== "string" || data.boundary === "" ||
      !(data.buffer instanceof ArrayBuffer) || !Array.isArray(data.expected) ||
      data.expected.length !== 3 || data.expected.some(
        (uid) => typeof uid !== "string" || !/^[0-9.]{1,64}$/.test(uid),
      )) {
      throw invalid("InvalidValue", "remote volume slice framing is invalid");
    }
    request.boundary = data.boundary;
    request.buffer = data.buffer;
    request.expected = data.expected;
  } else if (data.kind === "remote-discard") {
    request.series = u32Field(data.series, "series");
  } else if (
    data.kind === "construct" || data.kind === "release" || data.kind === "seg-selection" || data.kind === "acquired-facts"
  ) {
    request.generation = u32Field(data.generation, "generation");
    request.series = u32Field(data.series, "series");
    request.viewport = u32Field(data.viewport, "viewport");
    if (data.kind === "construct" && data.segSources !== undefined) {
      if (typeof data.segSources !== "boolean") {
        throw invalid("InvalidValue", "construct segSources is not a boolean");
      }
      request.segSources = data.segSources;
    }
    if (data.kind === "seg-selection") {
      request.residencyId = u32Field(data.residencyId, "residencyId");
      request.expectedRevision = u32Field(data.expectedRevision, "expectedRevision");
      request.style = u32Field(data.style, "style");
      if (request.style > 4) {
        throw named("seg-mode", "the segmentation style is unavailable");
      }
      if (request.style === 0 ? data.buffer !== undefined :
        !(data.buffer instanceof ArrayBuffer) || data.buffer.byteLength === 0) {
        throw named("seg-part10", "the segmentation bytes do not match the selection");
      }
      // Match the native selection allowance. This is an input precheck;
      // the worker also prices simultaneous resident owners.
      if (data.buffer?.byteLength > 64 * 1024 * 1024) {
        throw named("seg-budget", "the segmentation is larger than the worker allowance");
      }
      request.buffer = data.buffer;
      if (data.remote !== undefined) {
        const remote = data.remote;
        if (request.style === 0 || !remote || typeof remote !== "object" ||
          Object.keys(remote).some((name) => name !== "boundary" && name !== "expected") ||
          typeof remote.boundary !== "string" || !remote.boundary || /[\r\n]/.test(remote.boundary) ||
          !Array.isArray(remote.expected) || remote.expected.length !== 3 ||
          remote.expected.some((uid) => typeof uid !== "string" || !/^[0-9.]{1,64}$/.test(uid))) {
          throw invalid("InvalidValue", "remote segmentation framing is invalid");
        }
        request.remote = [remote.boundary, ...remote.expected].join("\n");
      }
    }
  } else if (data.kind === "plane") {
    request.generation = u32Field(data.generation, "generation");
    request.series = u32Field(data.series, "series");
    request.viewport = u32Field(data.viewport, "viewport");
    request.mode = u32Field(data.mode, "mode");
    if (request.mode > 5) {
      throw invalid("InvalidValue", "plane mode is not one of the six");
    }
    request.index = finiteField(data.index, "index");
    request.horizontal = finiteField(data.horizontal, "horizontal");
    request.vertical = finiteField(data.vertical, "vertical");
  } else if (data.kind === "slab") {
    request.generation = u32Field(data.generation, "generation");
    request.series = u32Field(data.series, "series");
    request.viewport = u32Field(data.viewport, "viewport");
    request.mode = u32Field(data.mode, "mode");
    if (request.mode > 5) {
      throw invalid("InvalidValue", "slab mode is outside the plane vocabulary");
    }
    request.index = finiteField(data.index, "index");
    request.horizontal = finiteField(data.horizontal, "horizontal");
    request.vertical = finiteField(data.vertical, "vertical");
    // The thickness asks only for a number. Its finiteness is the
    // admission's own refusal, slab-thickness, so a non-finite thickness
    // crosses and the reply names the slab rule.
    if (typeof data.thicknessMm !== "number") {
      throw invalid("InvalidValue", "the volume worker's thicknessMm is not a number");
    }
    request.thicknessMm = data.thicknessMm;
    request.blend = u32Field(data.blend, "blend");
  } else if (data.kind === "ray" || data.kind === "ray-cost" || data.kind === "solid-camera") {
    request.generation = u32Field(data.generation, "generation");
    request.series = u32Field(data.series, "series");
    request.viewport = u32Field(data.viewport, "viewport");
    request.azimuthDeg = finiteField(data.azimuthDeg, "azimuthDeg");
    request.elevationDeg = finiteField(data.elevationDeg, "elevationDeg");
    request.panXmm = finiteField(data.panXmm, "panXmm");
    request.panYmm = finiteField(data.panYmm, "panYmm");
    request.zoom = finiteField(data.zoom, "zoom");
    // F-122. The Depth position is optional. A finite value is the band
    // position and an absent or NaN value is the full volume.
    if (Number.isFinite(data.depth)) request.depth = data.depth;
    // F-122. The focused lookahead control. An ordinary request omits it and
    // keeps prefetch enabled. A false value turns the lookahead off so the
    // acceptance case can show the mandatory upload it would otherwise save.
    request.prefetch = data.prefetch === false ? 0 : 1;
    if (data.kind === "solid-camera") {
      request.residencyId = u32Field(data.residencyId, "residencyId");
      request.expectedRevision = u32Field(data.expectedRevision, "expectedRevision");
    } else if (data.kind === "ray-cost") {
      request.residencyId = u32Field(data.residencyId, "residencyId");
      request.sequence = u32Field(data.sequence, "sequence");
      if (data.depth !== undefined && !Number.isNaN(data.depth) &&
          (!Number.isFinite(data.depth) || data.depth < 0 || data.depth > 1)) {
        throw invalid("InvalidValue", "the proposed Depth is outside the volume");
      }
    }
  } else if (data.kind === "fusion-local-claim" || data.kind === "fusion-local-bytes" || data.kind === "fusion-local-cancel") {
    request.viewport = u32Field(data.viewport, "viewport");
    request.generation = u32Field(data.generation, "generation");
    request.series = u32Field(data.series, "series");
    if (data.kind !== "fusion-local-claim") request.claim = fusionU64(data.claim, "local claim");
    if (data.kind === "fusion-local-bytes") {
      request.index = u32Field(data.index, "index");
      if (!(data.buffer instanceof ArrayBuffer)) {
        throw invalid("InvalidValue", "local fusion bytes buffer is not an ArrayBuffer");
      }
      request.buffer = data.buffer;
    }
  } else if (data.kind === "fusion-prepare" || data.kind === "fusion" ||
    data.kind === "fusion-release" || data.kind === "fusion-probe") {
    request.viewport = u32Field(data.viewport, "viewport");
    request.generation = u32Field(data.generation, "generation");
    if (data.kind !== "fusion-prepare") request.serial = fusionU64(data.serial, "serial");
    if (data.kind !== "fusion-release") {
      request.back = validateFusionSide(data.back, data.kind);
      request.front = validateFusionSide(data.front, data.kind);
    }
    if (data.kind === "fusion-prepare" && Object.hasOwn(data, "initialFrontWindow")) {
      if (data.initialFrontWindow !== true || request.front.residencyId !== 0 || request.front.claim !== 0n) {
        throw invalid("InvalidValue", "the initial window requires a detached remote overlay");
      }
      request.initialFrontWindow = true;
    }
    if (data.kind === "fusion" || data.kind === "fusion-probe") {
      request.mode = u32Field(data.mode, "fusion mode");
      if (request.mode > 3) throw invalid("InvalidValue", "fusion mode is not one of the four");
      request.index = u32Field(data.index, "fusion index");
    }
    if (data.kind === "fusion" && Object.hasOwn(data, "extent")) {
      const extent = data.extent;
      if (!extent || typeof extent !== "object" || Array.isArray(extent)) {
        throw invalid("InvalidOptions", "fusion extent is not an options object");
      }
      optionsModule.refuseUnknownOptions("VolumeWorkerFusionExtent", extent, ["width", "height", "dpr"]);
      request.extent = { width: finiteField(extent.width, "extent width"),
        height: finiteField(extent.height, "extent height"), dpr: finiteField(extent.dpr, "extent DPR") };
    }
    if (data.kind === "fusion-probe") {
      request.column = u32Field(data.column, "fusion column");
      request.row = u32Field(data.row, "fusion row");
    }
  } else if (data.kind === "rayAppearance") {
    request.generation = u32Field(data.generation, "generation");
    request.series = u32Field(data.series, "series");
    request.viewport = u32Field(data.viewport, "viewport");
    request.residencyId = u32Field(data.residencyId, "residencyId");
    request.change = validateRayAppearance(data.change);
  } else if (data.kind === "window") {
    request.generation = u32Field(data.generation, "generation");
    request.series = u32Field(data.series, "series");
    request.viewport = u32Field(data.viewport, "viewport");
    request.centre = finiteField(data.centre, "centre");
    request.width = finiteField(data.width, "width");
    request.invert = u32Field(data.invert, "invert");
    request.function = u32Field(data.function, "function");
    if (request.function > 2) {
      throw invalid("InvalidValue", "window function is not one of the three");
    }
  } else if (data.kind === "resize" || data.kind === "solid-resize") {
    request.generation = u32Field(data.generation, "generation");
    request.viewport = u32Field(data.viewport, "viewport");
    if (
      typeof data.width !== "number" || !Number.isFinite(data.width) ||
      typeof data.height !== "number" || !Number.isFinite(data.height) ||
      typeof data.dpr !== "number" || !Number.isFinite(data.dpr)
    ) {
      throw invalid("InvalidValue", "resize extent is not three finite numbers");
    }
    request.width = data.width;
    request.height = data.height;
    request.dpr = data.dpr;
    if (data.kind === "solid-resize") {
      request.series = u32Field(data.series, "series");
      request.residencyId = u32Field(data.residencyId, "residencyId");
      request.expectedRevision = u32Field(data.expectedRevision, "expectedRevision");
    }
  } else if (data.kind === "prompt-run" || data.kind === "prompt-cancel") {
    request.viewport = u32Field(data.viewport, "viewport");
    request.generation = u32Field(data.generation, "generation");
    if (data.kind === "prompt-cancel") {
      if (!Number.isSafeInteger(data.attempt) || data.attempt < 0) {
        throw invalid("InvalidValue", "prompt attempt is not a correlation id");
      }
      request.attempt = data.attempt;
    } else {
      request.series = u32Field(data.series, "series");
      request.residencyId = u32Field(data.residencyId, "residencyId");
      if (!Number.isSafeInteger(data.revision) || data.revision < 0) {
        throw invalid("InvalidValue", "prompt display revision is not a correlation id");
      }
      request.revision = data.revision;
      request.index = u32Field(data.index, "index");
      request.promptKind = u32Field(data.promptKind, "promptKind");
      if (request.promptKind > 1 || !Array.isArray(data.coordinates) ||
          data.coordinates.length !== 4 || typeof data.propagate !== "boolean" ||
          !(data.model instanceof File)) {
        throw invalid("InvalidValue", "the prompted segmentation request is incomplete");
      }
      request.coordinates = Array.from(data.coordinates, value => u32Field(value, "prompt coordinate"));
      request.propagate = data.propagate;
      request.model = data.model;
      if (data.authorship !== undefined) {
        if (!Array.isArray(data.authorship) || data.authorship.length !== 3 ||
            !data.authorship.every(validPromptText) || data.authorship[2].includes("=") ||
            data.authorship[2].split("^").length > 5) {
          throw invalid("InvalidValue", "the prompt export fields are invalid");
        }
        request.authorship = [...data.authorship];
      }
    }
  } else if (data.kind === "prompt-export") {
    request.viewport = u32Field(data.viewport, "viewport");
    request.generation = u32Field(data.generation, "generation");
    request.series = u32Field(data.series, "series");
    request.residencyId = u32Field(data.residencyId, "residencyId");
    if (!Number.isSafeInteger(data.attempt) || data.attempt < 0 ||
        !Number.isSafeInteger(data.createdSeconds) || data.createdSeconds < 0 ||
        !Array.isArray(data.outputUids) || data.outputUids.length !== 3 ||
        !data.outputUids.every(value => typeof value === "string" && /^2\.25\.(?:0|[1-9][0-9]{0,38})$/u.test(value)) ||
        new Set(data.outputUids).size !== 3) {
      throw invalid("InvalidValue", "the prompt export request is invalid");
    }
    request.attempt = data.attempt;
    request.outputUids = [...data.outputUids];
    request.createdSeconds = data.createdSeconds;
  } else if (data.kind === "capture") {
    request.generation = u32Field(data.generation, "generation");
    request.series = u32Field(data.series, "series");
    request.viewport = u32Field(data.viewport, "viewport");
    request.view = u32Field(data.view, "view");
    if (request.view > 3 || !Number.isSafeInteger(data.revision) || data.revision < 0) {
      throw invalid("InvalidValue", "the capture source stamp is invalid");
    }
    request.revision = data.revision;
  } else if (data.kind === "cancel-capture") {
    request.generation = u32Field(data.generation, "generation");
    request.viewport = u32Field(data.viewport, "viewport");
  } else if (data.kind === "probe") {
    request.generation = u32Field(data.generation, "generation");
    request.series = u32Field(data.series, "series");
    request.viewport = u32Field(data.viewport, "viewport");
    request.column = u32Field(data.column, "column");
    request.row = u32Field(data.row, "row");
  } else if (data.kind === "cursor") {
    request.source = validateCursorSource(data.source);
    request.targets = validateCursorTargets(data.targets);
  }
  return request;
}

/**
 * Validate one cursor source against its own kind's exact key list,
 * refused the F-230 way like every message, and normalize its fields.
 */
function validateCursorSource(source) {
  if (source === null || typeof source !== "object" || Array.isArray(source)) {
    throw invalid("InvalidOptions", "the cursor message's source is not an options object");
  }
  const keys = CURSOR_SOURCE_KEYS[source.kind];
  if (keys === undefined) {
    throw invalid("InvalidOptions", "the cursor source kind is not one of cell, point");
  }
  optionsModule.refuseUnknownOptions("VolumeWorkerCursorSource", source, keys);
  if (source.kind === "cell") {
    return {
      kind: source.kind,
      viewport: u32Field(source.viewport, "cursor viewport"),
      generation: u32Field(source.generation, "cursor generation"),
      series: u32Field(source.series, "cursor series"),
      column: u32Field(source.column, "cursor column"),
      row: u32Field(source.row, "cursor row"),
    };
  }
  if (typeof source.frame !== "string") {
    throw invalid("InvalidValue", "the cursor source's frame is not a string");
  }
  // PS3.5 Table 6.2-1 bounds UI at 64 characters, the bound the record's
  // 64-byte frame field carries. A longer text is not a UID the worker can
  // echo, so it is refused here before any export runs, the same rule the
  // export answers cursor-uid-too-long on its own side.
  if (source.frame.length > 64) {
    throw invalid(
      "InvalidValue",
      "the cursor source's frame is longer than the 64 characters PS3.5 Table 6.2-1 allows a UI",
    );
  }
  return {
    kind: source.kind,
    x: finiteField(source.x, "cursor x"),
    y: finiteField(source.y, "cursor y"),
    z: finiteField(source.z, "cursor z"),
    frame: source.frame,
  };
}

/**
 * Validate every cursor target against its own exact key list, refused
 * the F-230 way like every message, and normalize its fields.
 */
function validateCursorTargets(targets) {
  if (!Array.isArray(targets)) {
    throw invalid("InvalidOptions", "the cursor message's targets are not an array");
  }
  return targets.map((target) => {
    if (target === null || typeof target !== "object" || Array.isArray(target)) {
      throw invalid("InvalidOptions", "a cursor target is not an options object");
    }
    optionsModule.refuseUnknownOptions("VolumeWorkerCursorTarget", target, CURSOR_TARGET_KEYS);
    return {
      viewport: u32Field(target.viewport, "cursor viewport"),
      generation: u32Field(target.generation, "cursor generation"),
      series: u32Field(target.series, "cursor series"),
    };
  });
}

/** Bind one cell's dedicated canvas, or replace one bound cell's generation. */
async function runStage(request) {
  const bound = cells.get(request.viewport);
  if (request.canvas !== undefined) {
    if (bound !== undefined) {
      throw invalid("InvalidOptions", "the cell's canvas binds once per spawn");
    }
    if (cells.size >= CAPACITY) {
      throw named("capacity", "the volume worker holds its eighth cell already");
    }
    await ensureInstance();
    const gpu = await guardedAsync(
      "attachVolumeCanvas",
      request.viewport, request.canvas, request.width, request.height, request.dpr,
    ).catch((error) => {
      // The canvas exports reject with the refusal's own name string, which
      // the caller maps, S2: a bind that cannot complete refuses by its own
      // name, never the generic decode. A rejection the vocabulary does not
      // name, the canvas table's own text and the browser's consumed-adapter
      // error among it, is the fixed device-open refusal with its own code,
      // D2: raw exception text is never echoed and code 0 is never a bind
      // reply's code.
      if (typeof error === "string") {
        throw named(refusalCodeOf(error) !== 0 ? error : "device-open",
          "the canvas bind refused");
      }
      throw error;
    });
    cells.set(request.viewport, {
      generation: request.generation, canvas: request.canvas, captureRevision: request.id,
    });
    // The test-only arming point of D8, the decode pair's shape: the
    // production volume build does not export panic_probe_trigger, the
    // panic-probe build does, and the call happens after the bind
    // succeeds, on the instance that now holds the cell's canvas. A trap
    // here poisons the worker before any ok reply. The page's one-shot
    // arming flag states its decision on the armed page: the flag's first
    // use sends true, and after it is consumed every later bind of the
    // respawned spawn sends false, which is what lets the recovery run
    // the same served module without trapping. The replacement marker, no
    // canvas, arms nothing.
    if (request.testTrap !== false &&
      Object.hasOwn(glue, "panic_probe_trigger") && typeof glue.panic_probe_trigger === "function") {
      guarded("panic_probe_trigger")();
    }
    post({
      kind: "status", id: request.id, ok: true,
      viewport: request.viewport, generation: request.generation, gpu,
    });
    return;
  }
  if (bound === undefined) {
    throw invalid("InvalidOptions", "a replacement stage names no bound cell");
  }
  forgetSolid(request.viewport);
  if (bound.generation !== request.generation) {
    forgetPromptResult(bound);
    bound.fractionalResizeUnpresented = false;
    bound.capturePublication = 0;
  }
  bound.generation = request.generation;
  post({
    kind: "status", id: request.id, ok: true,
    viewport: request.viewport, generation: request.generation,
  });
}

/** Stage one instance's bytes through the landed `writeVolumeInstance`.
 * The message's generation is the sending cell's, validated for that cell
 * before the call and never for the series' other cells. */
async function runBytes(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  await ensureInstance();
  bulkModule.writeVolumeInstance(
    volumeExports(),
    new Uint8Array(request.buffer),
    {
      series: request.series,
      instance: request.index,
      stack: request.index,
      kind: request.responseKind,
      boundary: request.boundary,
    },
  );
  post({
    kind: "status", id: request.id, ok: true,
    series: request.series, index: request.index,
    generation: cellGeneration(request.viewport),
  });
}

async function runTimeStage(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  await ensureInstance();
  const stage = requireExport("volume_stage_time");
  const allocate = requireExport("volume_alloc_time");
  try {
    bulkModule.writeVolumeInstance({
      ...volumeExports(),
      volume_alloc: (len) => allocate(len, request.viewport),
      volume_stage: (ticket, _len, series, source) =>
        stage(ticket, series, source, request.time, request.times, request.attempt, request.frames),
    }, new Uint8Array(request.buffer), { series: request.series, instance: request.source, stack: 0, kind: 0 });
  } catch (error) {
    if (error?.code === "CommitRefused" || error?.code === "AllocationRefused") {
      const refusal = refusalOfLastCode();
      if (refusal.refusalName !== "unknown-refusal") throw refusal;
    }
    throw error;
  }
  post({ kind: "status", id: request.id, ok: true, viewport: request.viewport,
    generation: request.generation, series: request.series, time: request.time });
}

async function runTimeConstruct(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const stage = requireExport("volume_construct_time");
  const construct = () =>
    stage(request.series, request.viewport, request.time, request.times, request.attempt, request.preload === true);
  let handle = construct();
  if (!handle && requireExport("volume_refusal_code")() === CODEC_PENDING) {
    await ensureSharedVolumeDecoder();
    handle = construct();
  }
  if (!handle) throw refusalOfLastCode();
  const cell = cells.get(request.viewport);
  const member = { series: request.series, time: request.time, times: request.times,
    attempt: request.attempt, handle };
  if (!request.preload) {
    if (cell.temporal?.series === request.series && cell.temporal.handle !== handle) {
      cell.temporalCandidate = member;
    } else {
      cell.temporal = member;
      delete cell.temporalCandidate;
    }
  }
  const [decodedBytes, stagedBytes, readyTimes] = Array.from(requireExport("volume_time_usage")(request.series), Number);
  post({ kind: "status", id: request.id, ok: true, viewport: request.viewport,
    generation: request.generation, series: request.series, time: member.time, times: member.times,
    residencyId: handle, extents: Array.from(requireExport("volume_extents")(handle)),
    preload: request.preload === true, decodedBytes, stagedBytes, readyTimes });
}

function runTimeCancel(request) {
  requireExport("volume_discard_time_stage")(request.series, request.time, request.attempt);
  const cell = cells.get(request.viewport);
  if (cell?.generation === request.generation && cell.temporalCandidate?.attempt === request.attempt &&
      cell.temporalCandidate.series === request.series && cell.temporalCandidate.time === request.time) {
    requireExport("volume_cancel_time")(request.viewport);
    delete cell.temporalCandidate;
  }
  post({ kind: "status", id: request.id, ok: true, viewport: request.viewport, generation: request.generation });
}

/** Remote staging is keyed to the shared retrieval cohort, independently of a cell. */
async function runRemoteBytes(request) {
  await ensureInstance();
  try {
    bulkModule.writeVolumeInstance(volumeExports(), new Uint8Array(request.buffer), {
      series: request.series, instance: request.index, stack: request.index,
      kind: 1, boundary: request.boundary, expected: request.expected,
    });
  } catch (error) {
    if (error?.code === "CommitRefused") throw refusalOfLastCode();
    throw error;
  }
  post({ kind: "status", id: request.id, ok: true, series: request.series, index: request.index });
}

function runRemoteDiscard(request) {
  const removed = requireExport("volume_discard_remote_stage")(request.series);
  post({ kind: "status", id: request.id, ok: true, series: request.series, removed });
}

function runFusionLocal(request) {
  const { id, kind, viewport, generation, series, claim } = request;
  const status = { kind: "status", id, ok: true, viewport, generation, series };
  if (kind === "fusion-local-cancel") {
    // Cleanup belongs to the lease, even if the cell has advanced since it
    // was acquired. WASM validates the full old tuple without finding a
    // replacement by series.
    const removed = glue !== null && requireExport("volume_fusion_cancel_local")(viewport, generation, series, claim);
    post({ ...status, claim, removed });
    return;
  }
  requireCell(viewport);
  checkedGeneration(viewport, generation);
  if (kind === "fusion-local-claim") {
    const acquired = requireExport("volume_fusion_claim_local")(viewport, generation, series);
    if (acquired === 0n) throw refusalOfLastCode();
    post({ ...status, claim: fusionU64(acquired, "local claim") });
    return;
  }
  const stage = requireExport("volume_fusion_stage_local");
  try {
    bulkModule.writeVolumeInstance({
      ...volumeExports(),
      volume_stage: (ticket, len, key, instance, stack) => stage(ticket, len, key, instance, stack, claim),
    }, new Uint8Array(request.buffer), {
      series, instance: request.index, stack: request.index, kind: 0,
    });
  } catch (error) {
    if (error?.code === "CommitRefused") throw refusalOfLastCode();
    throw error;
  }
  post({ ...status, claim, index: request.index });
}

/** Construct the staged set of one series for one cell's hold. The reply
 * is a status, and its success carries the residency id and the volume's
 * axis extents, D8's reply the page's still-index range reads. */
// Codec readiness stays inside the worker. It does not publish a
// refusal or consume the staged source while the decoder loads.
const CODEC_PENDING = 96;
const SHARED_VOLUME_DECODE_URL = "/lib/ocelli-wasm-decode/ocelli_wasm.js";
let sharedVolumeDecoder;
globalThis.ocelliVolumeCodecAvailability = (uid) =>
  sharedVolumeDecoder ? Number(sharedVolumeDecoder.volumeCodecAvailable(uid)) : 2;
globalThis.ocelliBeginVolumeFrame = (length) => sharedVolumeDecoder.beginVolumeFrame(length);
globalThis.ocelliAppendVolumeFragment = (bytes) => sharedVolumeDecoder.appendVolumeFragment(bytes);
globalThis.ocelliDecodeVolumeFrame = (uid, desc, photo) => sharedVolumeDecoder.decodeVolumeFrame(uid, desc, photo);
globalThis.ocelliCopyVolumeFrame = (destination) => sharedVolumeDecoder.copyVolumeFrame(destination);
globalThis.ocelliDiscardVolumeFrame = () => sharedVolumeDecoder.discardVolumeFrame();

async function ensureSharedVolumeDecoder() {
  if (sharedVolumeDecoder) return;
  try {
    const module = await import(SHARED_VOLUME_DECODE_URL);
    await module.default();
    const required = ["volumeCodecAvailable", "beginVolumeFrame", "appendVolumeFragment",
      "decodeVolumeFrame", "copyVolumeFrame", "discardVolumeFrame"];
    if (!required.every((name) => typeof module[name] === "function")) {
      throw new Error("the decode package is missing its volume frame exports");
    }
    sharedVolumeDecoder = module;
  } catch {
    throw named("decode", "could not initialize the shared volume frame decoder");
  }
}

async function runConstruct(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const construct = request.segSources ? "volume_construct_seg_sources" : "volume_construct";
  const execute = requireExport(construct);
  let residency = execute(request.series, request.viewport);
  if (!residency && requireExport("volume_refusal_code")() === CODEC_PENDING) {
    await ensureSharedVolumeDecoder();
    residency = execute(request.series, request.viewport);
  }
  if (!residency) {
    replyRefusal(request.id, refusalOfLastCode(), {
      residencyId: 0,
      viewport: request.viewport,
      generation: cellGeneration(request.viewport),
    });
    return;
  }
  const solid = cells.get(request.viewport).solid;
  if (solid && solid.residencyId !== residency) forgetSolid(request.viewport);
  delete cells.get(request.viewport).temporal;
  delete cells.get(request.viewport).temporalCandidate;
  // D1's ruling: the extents cross as a plain array of three numbers, the
  // contract's shape for every reply, because the wasm-bindgen export
  // answers a typed array and the page adopts plain data only.
  const extents = Array.from(requireExport("volume_extents")(residency));
  post({
    kind: "status", id: request.id, ok: true,
    series: request.series, viewport: request.viewport,
    residencyId: residency, extents,
    generation: cellGeneration(request.viewport),
  });
}

/** The refusal the most recent construct, plane or window call answered,
 * named from the code it recorded, S3: the ring drains once per animation
 * frame, so a refusal's name never waits for a drain. */
function refusalOfLastCode() {
  const code = requireExport("volume_refusal_code")();
  if (!code) {
    return named("unknown-refusal", "the volume refused without naming itself");
  }
  return { refusalName: REFUSAL_NAMES.get(code) ?? "unknown-refusal" };
}

/** The series' residency handle, the conformed contract's own resolution:
 * the plane, window and probe messages carry `series`, and the volume they
 * ask for is named from it. */
function requireResidency(series, viewport) {
  const held = cells.get(viewport)?.temporal;
  if (held?.series === series) return held.handle;
  const residency = requireExport("volume_residency")(series);
  if (!residency) {
    throw named("unknown-residency", "the volume worker holds no residency for that series");
  }
  return residency;
}

function temporalDrawMember(request) {
  const cell = cells.get(request.viewport);
  const held = cell?.temporal;
  if (request.time === undefined) return held?.series === request.series ? held : null;
  const candidate = cell?.temporalCandidate;
  if (candidate?.series === request.series && candidate.time === request.time) return candidate;
  if (held?.series === request.series && held.time === request.time) return held;
  if (!held && request.time === 0) return null;
  throw named("wrong-residency", "the requested timepoint is not addressed to this viewport");
}

function acceptTemporalDraw(viewport, handle) {
  const cell = cells.get(viewport);
  if (cell?.temporalCandidate?.handle === handle) {
    cell.temporal = cell.temporalCandidate;
    delete cell.temporalCandidate;
  }
  return cell?.temporal?.handle === handle ? cell.temporal : null;
}

/** Replace or clear one cell's accepted segmentation against its held revision. */
function runSegSelection(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const residency = requireResidency(request.series, request.viewport);
  if (residency !== request.residencyId) {
    throw named("wrong-residency", "the segmentation names a replaced volume");
  }
  const change = requireExport(request.remote ? "volume_change_remote_segmentation" : "volume_change_segmentation");
  let ticket = 0;
  let len = 0;
  if (request.buffer !== undefined) {
    len = request.buffer.byteLength;
    const wasm = volumeExports();
    const allocate = requireExport("volume_alloc_segmentation");
    ticket = bulkModule.holdSessionBytes({
      memory: wasm.memory,
      alloc: (length) => allocate(
        request.viewport, residency, request.expectedRevision, request.style, length,
      ),
      bulk_ticket: wasm.volume_bulk_ticket,
      release_bulk: wasm.volume_release_bulk,
    }, new Uint8Array(request.buffer), 0);
    if (ticket === 0) {
      const refusal = refusalOfLastCode();
      if (refusal.refusalName !== "unknown-refusal") throw refusal;
      throw named("seg-budget", "the segmentation bytes could not be staged");
    }
  }
  const fields = [request.viewport, residency, request.expectedRevision, ticket, len, request.style];
  if (request.remote) fields.push(request.remote);
  const revision = change(...fields);
  if (!revision) {
    const refusal = refusalOfLastCode();
    if (ticket !== 0) {
      requireExport("volume_release_bulk")(ticket);
    }
    throw refusal;
  }
  const cell = cells.get(request.viewport);
  forgetPromptResult(cell);
  if (request.style === 4) {
    cell.capturePublication = 0;
    cell.solid = { series: request.series, residencyId: residency, segRevision: revision };
    postSolid(request, residency, revision);
    return;
  }
  forgetSolid(request.viewport);
  post({
    kind: "status", id: request.id, ok: true,
    series: request.series, viewport: request.viewport,
    residencyId: residency, generation: cellGeneration(request.viewport), segRevision: revision,
  });
}

function forgetSolid(viewport) {
  const cell = cells.get(viewport);
  if (cell?.solid) delete cell.solid;
}

function solidScale(viewport, residency, revision) {
  return requireExport("volume_solid_surface_scale")(viewport, residency, revision);
}

function postSolid(request, residency, revision) {
  post({
    kind: "status", id: request.id, ok: true,
    series: request.series, viewport: request.viewport, residencyId: residency,
    generation: cellGeneration(request.viewport), segRevision: revision,
    millimetresPerPixel: solidScale(request.viewport, residency, revision),
  });
}

async function runSolidChange(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const { viewport, expectedRevision } = request;
  const residency = requireResidency(request.series, request.viewport);
  if (residency !== request.residencyId) {
    throw named("wrong-residency", "the surface change names a replaced volume");
  }
  const controls = request.kind === "solid-camera" ? new Float64Array([
    request.azimuthDeg, request.elevationDeg, request.panXmm, request.panYmm, request.zoom,
  ]) : null;
  const apply = () => controls
    ? guarded("volume_move_solid_surface")(viewport, residency, expectedRevision, controls)
    : guarded("volume_resize_solid_surface")(
      viewport, residency, expectedRevision, cells.get(viewport).canvas,
      request.width, request.height, request.dpr,
    );
  if (!apply()) {
    const refusal = refusalOfLastCode();
    if (refusal.refusalName !== "device-lost" || await recoverVolume() !== 1 || !cells.get(viewport)?.solid) {
      throw refusal;
    }
    checkedGeneration(viewport, request.generation);
    if (!apply()) throw refusalOfLastCode();
  }
  postSolid(request, residency, expectedRevision);
}

/** Announce a provider change only when Rust can name the held presentation. */
function refreshResliceProvider(viewport, cell) {
  const previous = cell.reslicePublication;
  if (!previous) return;
  const record = requireExport("volume_facts")(viewport);
  if (record.byteLength !== 64) return;
  const view = new DataView(record.buffer, record.byteOffset, record.byteLength);
  if (view.getUint8(53) !== 0 || view.getUint8(54) !== 1
      || Number(view.getBigUint64(0, true)) !== previous.residencyId) return;
  cell.reslicePublication = null;
  post({ kind: "reslice-provider", viewport, ...previous, resliceProvider: "cpu" });
}

async function recoverVolume() {
  captureDeviceEpoch += 1;
  for (const cell of cells.values()) forgetPromptResult(cell);
  let rebuilt;
  try {
    rebuilt = await guardedAsync("volumeRecover");
  } catch (error) {
    if (poisoned || error instanceof TrapSignal) throw error;
    return 0;
  }
  if (rebuilt === 1) {
    for (const [viewport, cell] of cells) {
      refreshResliceProvider(viewport, cell);
      const solid = cell.solid;
      if (solid && !solidScale(viewport, solid.residencyId, solid.segRevision)) {
        forgetSolid(viewport);
        post({ kind: "solid-fallback", viewport, generation: cell.generation, ...solid });
      }
    }
  }
  return rebuilt;
}

/** Read the committed spatial seed when the acquired control is enabled. */
function runAcquiredFacts(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const residency = requireResidency(request.series, request.viewport);
  const record = requireExport("volume_acquired_facts")(residency, request.viewport);
  const acquired = parseAcquiredFacts(record);
  if (!acquired) throw named("plane-not-presented", "no matching acquired publication");
  post({
    kind: "acquiredFacts", id: request.id, ok: true,
    viewport: request.viewport, generation: request.generation, residencyId: residency, acquired,
  });
}

/** Draw one plane and answer the flattened facts, D9's applied window
 * included. */
function runPlane(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const member = temporalDrawMember(request);
  const residency = member?.handle ?? requireResidency(request.series, request.viewport);
  const drawn = requireExport("volume_plane")(
    residency, request.viewport, request.mode,
    request.index, request.horizontal, request.vertical,
  );
  if (!drawn) {
    const refusal = refusalOfLastCode();
    if (refusal.refusalName === "device-lost") throw refusal;
    refreshResliceProvider(request.viewport, cells.get(request.viewport));
    replyRefusal(request.id, refusal, {
      residencyId: residency,
      viewport: request.viewport,
      generation: cellGeneration(request.viewport),
    });
    return;
  }
  forgetSolid(request.viewport);
  rememberCaptureExtent(cells.get(request.viewport));
  const record = requireExport("volume_facts")(request.viewport);
  const facts = parseFactsRecord(record);
  const generation = cellGeneration(request.viewport);
  const acquired = request.mode === 5
    ? parseAcquiredFacts(requireExport("volume_acquired_facts")(residency, request.viewport))
    : null;
  if (request.mode === 5 && acquired?.spatialIndex !== request.index) {
    replyRefusal(request.id, named("plane-not-presented", "no matching acquired publication"), {
      residencyId: residency, viewport: request.viewport, generation,
    });
    return;
  }
  const cell = cells.get(request.viewport);
  cell.fractionalResizeUnpresented = false;
  cell.reslicePublication = facts.resliceProvider === "gpu" ? {
    generation, residencyId: residency, mode: request.mode, index: request.index,
    horizontal: Math.fround(request.horizontal), vertical: Math.fround(request.vertical),
  } : null;
  const temporal = member ? acceptTemporalDraw(request.viewport, residency) : null;
  post({
    kind: "facts", id: request.id, ok: true,
    viewport: request.viewport,
    residencyId: Number(new DataView(record.buffer, record.byteOffset, 8).getBigUint64(0, true)),
    generation, ...facts,
    ...(acquired && { acquired }),
    ...(temporal && { time: temporal.time, times: temporal.times }),
  });
}

/** Draw one thick slab and answer the flattened slab facts, F-253 slice
 * 3a. A refusal names its code, carries the requested frame's maximum in
 * its own field from the refusal record when the frame resolved, D1 and
 * S1's lead ruling after slice 3b review pass 6, and carries the cell's
 * drawn slab record under `drawn` when one is held, ruling S5: the merge
 * never overwrites the requested maximum with the drawn record's. */
function runSlab(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const member = temporalDrawMember(request);
  const residency = member?.handle ?? requireResidency(request.series, request.viewport);
  const drawn = requireExport("volume_slab")(
    residency, request.viewport, request.mode,
    request.index, request.horizontal, request.vertical,
    request.thicknessMm, request.blend,
  );
  if (!drawn) {
    // The requested frame's maximum rides the refusal in its own field,
    // ruling D2 and D1 and S1's lead ruling after slice 3b review pass 6:
    // read from the refusal record the worker keeps, never from the cell,
    // whose reads compute from the current state. A refusal whose frame
    // did not resolve carries none, and the field is absent, N1's lead
    // ruling after slice 3b review pass 7. A held slab's own record rides
    // beside it under `drawn`, ruling S5, AC21's shape.
    const context = {
      residencyId: residency,
      viewport: request.viewport,
      generation: cellGeneration(request.viewport),
    };
    try {
      const refusedMax = requireExport("volume_refusal_max")();
      // N1's lead ruling after slice 3b review pass 7: when the refusal
      // carries no maximum, the field is absent, never the held frame's
      // value, which the drawn record under `drawn` already carries.
      if (refusedMax !== undefined && refusedMax !== null) {
        context.maxThicknessMm = refusedMax;
      }
    } catch {
      // A maximum the worker cannot read leaves it out, the refusal's
      // code and name still stand.
    }
    try {
      const held = requireExport("volume_slab_facts")(request.viewport);
      if (held.byteLength === 96) {
        context.drawn = parseSlabFactsRecord(held);
      }
    } catch {
      // No drawn record rides a refusal the worker cannot read one for.
    }
    replyRefusal(request.id, refusalOfLastCode(), context);
    return;
  }
  forgetSolid(request.viewport);
  const cell = cells.get(request.viewport);
  cell.fractionalResizeUnpresented = false;
  rememberCaptureExtent(cell);
  const record = requireExport("volume_slab_facts")(request.viewport);
  const temporal = member ? acceptTemporalDraw(request.viewport, residency) : null;
  post({
    kind: "slabFacts", id: request.id, ok: true,
    viewport: request.viewport,
    residencyId: Number(new DataView(record.buffer, record.byteOffset, 8).getBigUint64(0, true)),
    generation: cellGeneration(request.viewport),
    ...parseSlabFactsRecord(record),
    ...(temporal && { time: temporal.time, times: temporal.times }),
  });
}

/** Queue the cell's latest camera for the page animation frame's drain. */
function runRay(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  for (let index = 0; index < queuedRayCount; index += 1) {
    const previous = queuedRays[index];
    if (previous.viewport === request.viewport) {
      replyRefusal(previous.id, named("ray-not-presented", "a newer camera replaced the queued request"), replyContext(previous));
      queuedRays[index] = request;
      return;
    }
  }
  if (queuedRayCount === CAPACITY) {
    throw named("no-cell", "the volume worker's camera queue is full");
  }
  queuedRays[queuedRayCount] = request;
  queuedRayCount += 1;
}

function runRayCost(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const residencyId = requireResidency(request.series, request.viewport);
  const temporal = cells.get(request.viewport)?.temporal;
  if (request.residencyId !== residencyId || (request.time !== undefined && request.time !== (temporal?.time ?? 0))) {
    throw named("wrong-residency", "the proposal names a different residency");
  }
  for (let index = 0; index < queuedRayCount; index += 1) {
    if (queuedRays[index].viewport === request.viewport) {
      throw named("ray-not-presented", "the proposed view has a pending draw");
    }
  }
  const command = rayCostRequest;
  command.setUint32(0, request.viewport, true);
  command.setUint32(4, residencyId, true);
  command.setUint32(8, request.sequence, true);
  command.setUint32(12, request.generation, true);
  command.setFloat64(16, request.azimuthDeg, true);
  command.setFloat64(24, request.elevationDeg, true);
  command.setFloat64(32, request.panXmm, true);
  command.setFloat64(40, request.panYmm, true);
  command.setFloat64(48, request.zoom, true);
  command.setFloat64(56, request.depth ?? Number.NaN, true);
  const record = rayCostReply;
  if (!requireExport("volume_ray_cost")(command, record) ||
      record.getUint32(64, true) !== request.sequence) {
    throw named("no-view", "the volume did not return the addressed proposal");
  }
  const refused = record.getUint32(0, true);
  if (refused) {
    throw named(REFUSAL_NAMES.get(refused) ?? "unknown-refusal", "the view could not be priced");
  }
  const state = record.getUint32(4, true);
  if (state) {
    const reason = state === 5 ? "pyramid-pending" :
      state === 6 ? "incomplete-volume" : (RAY_LOD_STATES[state] ?? "no-view");
    throw named(reason, "the view has no chunk estimate");
  }
  post({
    kind: "rayCost", id: request.id, ok: true, viewport: request.viewport,
    generation: request.generation, residencyId, sequence: request.sequence,
    level: record.getUint32(8, true),
    visible: record.getUint32(12, true),
    total: record.getUint32(16, true),
    cellBytes: record.getBigUint64(24, true),
    indirectionBytes: record.getBigUint64(32, true),
    estimatedBytes: record.getBigUint64(40, true),
    budgetBytes: record.getBigUint64(48, true),
    usedBytes: record.getBigUint64(56, true),
    ...(temporal && { time: temporal.time }),
  });
}

function flushRays() {
  let count = 0;
  for (let index = 0; index < queuedRayCount; index += 1) {
    const request = queuedRays[index];
    queuedRays[index] = null;
    try {
      requireCell(request.viewport);
      checkedGeneration(request.viewport, request.generation);
      const member = temporalDrawMember(request);
      const residency = member?.handle ?? callRayExport("volume_residency", request.series);
      if (!residency) throw named("unknown-residency", "the volume worker holds no residency for that series");
      const at = count * RAY_REQUEST_BYTES;
      rayRequests.setUint32(at, residency, true);
      rayRequests.setUint32(at + 4, request.viewport, true);
      rayRequests.setFloat64(at + 8, request.azimuthDeg, true);
      rayRequests.setFloat64(at + 16, request.elevationDeg, true);
      rayRequests.setFloat64(at + 24, request.panXmm, true);
      rayRequests.setFloat64(at + 32, request.panYmm, true);
      rayRequests.setFloat64(at + 40, request.zoom, true);
      // F-122. The Depth position rides bytes 48 to 56. The full-volume reset
      // writes NaN, which the worker reads as the whole volume. Byte 56 is
      // the lookahead control, 1 by default, and the record is 64 bytes.
      rayRequests.setFloat64(at + 48, request.depth ?? Number.NaN, true);
      rayRequests.setUint32(at + 56, request.prefetch ?? 1, true);
      rayRequests.setUint32(at + 60, member?.time ?? 0, true);
      queuedRays[count] = request;
      rayResidencies[count] = residency;
      count += 1;
    } catch (error) {
      replyRefusal(request.id, error, replyContext(request));
    }
  }
  queuedRayCount = 0;
  if (count === 0) return;
  try {
    if (!callRayExport("volume_draw_rays", rayRequests, rayReplies, count)) {
      throw named("ray-not-presented", "the volume worker returned no matching ray facts");
    }
    for (let index = 0; index < count; index += 1) {
      if (rayReplies.getUint32(index * RAY_RECORD_BYTES, true) === 32) return recoverRays(count);
    }
  } catch (error) {
    replyRayBatch(count, null, error);
    return;
  }
  replyRayBatch(count, rayReplies);
}

/** Recovery only runs after device loss, with the FIFO paused. Keep the
 * original refusal available until the retry writes a complete frame. */
async function recoverRays(count) {
  let rebuilt = 0;
  try {
    rebuilt = await recoverVolume();
  } catch (error) {
    if (poisoned || error instanceof TrapSignal) {
      replyRayBatch(count, null, error);
      return;
    }
  }
  let records = rayReplies;
  try {
    if (rebuilt === 1 && callRayExport("volume_draw_rays", rayRequests, recoveredRayReplies, count)) {
      records = recoveredRayReplies;
    }
  } catch (error) {
    replyRayBatch(count, null, error);
    return;
  }
  replyRayBatch(count, records);
}

function replyRayBatch(count, records, error) {
  for (let index = 0; index < count; index += 1) {
    const request = queuedRays[index];
    queuedRays[index] = null;
    if (records) {
      replyRay(request, rayResidencies[index], records, index * RAY_RECORD_BYTES);
    } else {
      replyRefusal(request.id, error, replyContext(request));
    }
  }
}

function readRayCounter(record, at) {
  return record.getUint32(at, true) + record.getUint32(at + 4, true) * 4294967296;
}

function rayTriple(record, at) {
  return [record.getFloat64(at, true), record.getFloat64(at + 8, true), record.getFloat64(at + 16, true)];
}

function writeRayAppearance(request) {
  const { change } = request;
  const command = rayAppearanceRequest;
  new Uint8Array(command.buffer).fill(0);
  command.setUint32(0, request.viewport, true);
  command.setUint32(4, request.residencyId, true);
  command.setUint32(8, RAY_APPEARANCE_TAGS[change.kind], true);
  if (change.kind === "opacity" || change.kind === "colour") {
    command.setUint32(12, Number(change.preset === "ramp" || change.preset === "stops"), true);
  } else if (change.kind === "shade") {
    command.setFloat64(16, change.ambient, true);
    command.setFloat64(24, change.diffuse, true);
  } else if (change.kind === "clip") {
    command.setUint32(12, change.planes.length, true);
    for (const [index, plane] of change.planes.entries()) {
      const at = 16 + index * 48;
      for (let lane = 0; lane < 3; lane += 1) {
        command.setFloat64(at + lane * 8, plane.originMm[lane], true);
        command.setFloat64(at + 24 + lane * 8, plane.normal[lane], true);
      }
    }
  }
}

function readRayAppearance(record) {
  const opacity = ["flat", "ramp"][record.getUint32(8, true)];
  const colour = ["grayscale", "stops"][record.getUint32(12, true)];
  const ambient = record.getFloat32(16, true);
  const diffuse = record.getFloat32(20, true);
  const count = record.getUint32(24, true);
  const presented = record.getUint32(28, true);
  const centre = rayTriple(record, 32);
  const brickUploads = readRayCounter(record, 56);
  const submissions = readRayCounter(record, 64);
  if (!opacity || !colour || ![ambient, diffuse].every((weight) => weight >= 0 && weight <= 1)
    || count > MAX_RAY_CLIP_PLANES || presented > 1 || !centre.every(Number.isFinite)
    || !Number.isSafeInteger(brickUploads) || !Number.isSafeInteger(submissions) || submissions === 0) {
    throw named("ray-not-presented", "the ray did not return valid applied appearance facts");
  }
  const planes = Array.from({ length: count }, (_, index) => {
    const at = 72 + index * 48;
    const originMm = rayTriple(record, at);
    const normal = rayTriple(record, at + 24);
    if (!originMm.every(Number.isFinite) || !normal.every(Number.isFinite) || !normal.some((axis) => axis !== 0)) {
      throw named("ray-not-presented", "the ray did not return a valid applied clip");
    }
    return { originMm, normal };
  });
  return { opacity, colour, ambient, diffuse, planes, centre, brickUploads, submissions, presented: presented === 1 };
}

function rayAppearanceMatches(facts, change) {
  if (change.kind === "opacity" || change.kind === "colour") return facts[change.kind] === change.preset;
  if (change.kind === "shade") {
    return facts.ambient === Math.fround(change.ambient) && facts.diffuse === Math.fround(change.diffuse);
  }
  if (change.kind === "clip") {
    return facts.planes.length === change.planes.length && facts.planes.every((plane, index) =>
      CLIP_PLANE_KEYS.every((key) => plane[key].every((axis, lane) => axis === change.planes[index][key][lane])));
  }
  return facts.opacity === "flat" && facts.colour === "grayscale" && facts.ambient === 1
    && facts.diffuse === 0 && facts.planes.length === 0;
}

function runRayAppearance(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const residency = requireResidency(request.series, request.viewport);
  if (request.residencyId !== residency) throw named("wrong-residency", "the appearance names a different residency");
  writeRayAppearance(request);
  const record = rayAppearanceReply;
  new Uint8Array(record.buffer).fill(0);
  if (!requireExport("volume_ray_appearance")(rayAppearanceRequest, record)) {
    throw named("ray-not-presented", "the ray did not return an appearance record");
  }
  const code = record.getUint32(0, true);
  if (code !== 0) {
    throw named(REFUSAL_NAMES.get(code) ?? "unknown-refusal", "the ray appearance refused");
  }
  if (record.getUint32(4, true) !== residency) throw named("wrong-residency", "the applied appearance names a different residency");
  const { presented, ...facts } = readRayAppearance(record);
  if (!rayAppearanceMatches(facts, request.change)) throw named("ray-not-presented", "the ray did not apply the requested appearance");
  if (presented) {
    const cell = cells.get(request.viewport);
    rememberCaptureExtent(cell);
    forgetPromptResult(cell);
    cell.capturePublication = ++capturePublication;
    cell.captureResidency = residency;
  }
  post({ kind: "rayAppearanceFacts", id: request.id, ok: true, viewport: request.viewport,
    generation: request.generation, residencyId: residency, ...facts });
}

function readRayLod(record, at) {
  const state = RAY_LOD_STATES[record.getUint32(at + RAY_LOD_AT, true)] ?? "no-view";
  return {
    state,
    level: record.getUint32(at + RAY_LOD_AT + 4, true),
    visibleBricks: record.getUint32(at + RAY_LOD_AT + 8, true),
    totalBricks: record.getUint32(at + RAY_LOD_AT + 12, true),
  };
}

function replyRay(request, residency, record, at) {
  const code = record.getUint32(at, true);
  if (code !== 0) {
    replyRefusal(request.id, { refusalName: REFUSAL_NAMES.get(code) ?? "unknown-refusal" }, {
      residencyId: residency, viewport: request.viewport, generation: cellGeneration(request.viewport),
      lod: readRayLod(record, at),
    });
    return;
  }
  if (readRayCounter(record, at + 4) !== residency) {
    replyRefusal(request.id, named("wrong-residency", "the rendered ray belongs to a different residency"), {
      residencyId: residency, viewport: request.viewport, generation: cellGeneration(request.viewport),
    });
    return;
  }
  const time = record.getUint32(at + 180, true);
  const times = record.getUint32(at + 184, true);
  const member = temporalDrawMember(request);
  if (member && (member.handle !== residency || member.time !== time || member.times !== times)) {
    replyRefusal(request.id, named("wrong-residency", "the rendered ray belongs to a different timepoint"), {
      residencyId: residency, viewport: request.viewport, generation: cellGeneration(request.viewport),
    });
    return;
  }
  if (member) acceptTemporalDraw(request.viewport, residency);
  forgetSolid(request.viewport);
  const cell = cells.get(request.viewport);
  rememberCaptureExtent(cell);
  forgetPromptResult(cell);
  cell.capturePublication = ++capturePublication;
  cell.captureResidency = residency;
  post({
    kind: "rayFacts", id: request.id, ok: true, residencyId: residency,
    time, times,
    viewport: request.viewport, generation: cellGeneration(request.viewport),
    azimuthDeg: record.getFloat64(at + 12, true),
    elevationDeg: record.getFloat64(at + 20, true),
    panXmm: record.getFloat64(at + 28, true),
    panYmm: record.getFloat64(at + 36, true),
    zoom: record.getFloat64(at + 44, true),
    width: record.getUint32(at + 52, true), height: record.getUint32(at + 56, true),
    residentBricks: record.getUint32(at + 60, true), totalBricks: record.getUint32(at + 64, true),
    millimetresPerPixel: record.getFloat64(at + 68, true),
    brickUploads: readRayCounter(record, at + 76),
    submissions: readRayCounter(record, at + 84),
    budgetBytes: readRayCounter(record, at + 108),
    usedBytes: readRayCounter(record, at + 116),
    peakBytes: readRayCounter(record, at + 124),
    hits: readRayCounter(record, at + 132),
    misses: readRayCounter(record, at + 140),
    speculativeAdmissions: readRayCounter(record, at + 148),
    speculativeReleases: readRayCounter(record, at + 156),
    prefetchCandidates: readRayCounter(record, at + 164),
    speculativePromotions: readRayCounter(record, at + 172),
    lod: readRayLod(record, at),
  });
}

/** Set one cell's window without a re-reslice. */
function runWindow(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const residency = requireResidency(request.series, request.viewport);
  const updated = requireExport("volume_window")(
    residency, request.viewport, request.centre,
    request.width, request.invert, request.function,
  );
  if (!updated) {
    const refusal = refusalOfLastCode();
    if (refusal.refusalName === "device-lost") throw refusal;
    refreshResliceProvider(request.viewport, cells.get(request.viewport));
    replyRefusal(request.id, refusal, {
      residencyId: residency,
      viewport: request.viewport,
      generation: cellGeneration(request.viewport),
    });
    return;
  }
  const cell = cells.get(request.viewport);
  // A normal window write needs no presentation query. After a failed
  // fractional rollback, only a current native draw may restore authority.
  const acquired = cell.fractionalResizeUnpresented
    ? parseAcquiredFacts(requireExport("volume_acquired_facts")(residency, request.viewport))
    : null;
  if (acquired) {
    cell.fractionalResizeUnpresented = false;
    rememberCaptureExtent(cell);
  }
  refreshResliceProvider(request.viewport, cell);
  post({
    kind: "status", id: request.id, ok: true,
    viewport: request.viewport, residencyId: residency,
    generation: cellGeneration(request.viewport),
    ...(acquired && { acquired }),
  });
}

/** Resize one cell's canvas through the per-tier resize export. */
async function runResize(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const cell = cells.get(request.viewport);
  // Resizing can clear a canvas before a late copy reports refusal.
  // A later accepted draw or resize must qualify its dimensions again.
  cell.captureWidth = 0;
  cell.captureHeight = 0;
  const gpu = await guardedAsync(
    "resizeVolumeCanvas",
    request.viewport, cell.canvas,
    request.width, request.height, request.dpr,
  ).catch((error) => {
    // D1, review pass 4, and S1, review pass 5: the canvas exports reject
    // with the refusal's own name string, which the caller maps, and a
    // rejection the vocabulary does not name, the canvas table's own text
    // and the surface reconfigure's wgpu text among it, is still the fixed
    // device-open refusal with its own code, the bind's own rule one
    // message later. The resize's own refusals, the oversize surface, the
    // refused device scale and the tier C extent failure, reject with
    // their own names and codes and cross unchanged. Raw exception text is
    // never echoed and code 0 is never a resize reply's code.
    if (error === "fractional-resize-device-lost") {
      throw named(error, "fractional resize lost its device and presentation");
    }
    if (typeof error === "string") {
      throw named(refusalCodeOf(error) !== 0 ? error : "device-open",
        "the canvas resize refused");
    }
    throw error;
  });
  cell.fractionalResizeUnpresented = false;
  rememberCaptureExtent(cell);
  post({
    kind: "status", id: request.id, ok: true,
    viewport: request.viewport, generation: cellGeneration(request.viewport), gpu,
  });
}

/** Probe one pixel of the cell's held plane. A refused probe lands no ring
 * event and names the refusal in its own reply. */
function runProbe(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const residency = requireResidency(request.series, request.viewport);
  const record = requireExport("volume_probe")(
    residency, request.viewport, request.column, request.row,
  );
  const parsed = parseProbeRecord(record);
  post({
    kind: "probe", id: request.id,
    ok: parsed.refusal === undefined,
    viewport: request.viewport,
    residencyId: parsed.residency,
    generation: cellGeneration(request.viewport),
    ...(parsed.refusal === undefined
      ? {
        value: parsed.value,
        patientX: parsed.patient[0],
        patientY: parsed.patient[1],
        patientZ: parsed.patient[2],
      }
      : { refusal: parsed.refusal }),
  });
}

/** Cursor one pointer position from an MPR cell or a stack source: one
 * fixed answer per target viewport, the export's own record parsed by
 * exact length. A cursor lands no ring event, like a refused probe,
 * because a pointer's batched moves would flood the ring. */
function runCursor(request) {
  const targets = request.targets.map((target) => {
    requireCell(target.viewport);
    checkedGeneration(target.viewport, target.generation);
    return { viewport: target.viewport, residency: requireResidency(target.series) };
  });
  const source = request.source;
  let record;
  let residency;
  if (source.kind === "cell") {
    requireCell(source.viewport);
    checkedGeneration(source.viewport, source.generation);
    residency = requireResidency(source.series);
    record = requireExport("volume_cursor_cell")(
      residency, source.viewport, source.column, source.row,
      targets.map((target) => target.viewport),
    );
  } else {
    record = requireExport("volume_cursor_point")(
      source.x, source.y, source.z, source.frame,
      targets.map((target) => target.viewport),
    );
  }
  const parsed = parseCursorRecord(record, targets.length);
  if (parsed.refusal !== undefined) {
    post({
      kind: "cursor", id: request.id, ok: false,
      ...(residency === undefined ? {} : { residencyId: residency }),
      refusal: parsed.refusal, targets: [],
    });
    return;
  }
  // Each target's record echoes the residency the cell actually holds,
  // and the message named a series whose residency the worker resolved
  // before the export ran. A cell that adopted another series would
  // otherwise answer for that series with the page's echo check the only
  // guard, so a mismatch refuses the reply by name.
  parsed.targets.forEach((target, index) => {
    if (target.residencyId !== targets[index].residency) {
      throw invalid(
        "ExportUnavailable",
        "the cursor record's residency echo does not name the target's residency",
      );
    }
  });
  post({
    kind: "cursor", id: request.id, ok: true,
    ...(source.kind === "cell"
      ? {
        residencyId: residency,
        generation: cellGeneration(source.viewport),
        point: parsed.point,
        frame: parsed.frame,
      }
      : {}),
    targets: parsed.targets,
  });
}

function writeFusionSide(command, side, at) {
  command.setFloat32(at, side.centre, true);
  command.setFloat32(at + 4, side.width, true);
  command.setFloat32(at + 8, side.opacity, true);
  command.setUint32(at + 12, side.invert, true);
  command.setUint32(at + 16, side.function, true);
  command.setUint32(at + 20, side.preset, true);
}

function writeFusionIdentity(command, request) {
  command.setUint32(0, request.viewport, true);
  command.setUint32(4, request.generation, true);
  command.setBigUint64(8, request.serial, true);
  command.setUint32(16, request.back.residencyId, true);
  command.setUint32(20, request.front.residencyId, true);
  command.setUint32(24, request.mode, true);
  command.setUint32(28, request.index, true);
}

function writeFusionCommand(command, request, drawing) {
  if (drawing) {
    writeFusionIdentity(command, request);
    writeFusionSide(command, request.back, 32);
    writeFusionSide(command, request.front, 56);
    if (request.extent) {
      command.setFloat64(80, request.extent.width, true);
      command.setFloat64(88, request.extent.height, true);
      command.setFloat64(96, request.extent.dpr, true);
    }
  } else {
    command.setUint32(0, request.viewport, true);
    command.setUint32(4, request.generation, true);
    command.setUint32(8, request.back.series, true);
    command.setUint32(12, request.back.residencyId, true);
    command.setUint32(16, request.front.series, true);
    command.setUint32(20, request.front.residencyId, true);
    if (command === fusionLocalPrepareCommand) {
      command.setBigUint64(24, request.back.claim, true);
      command.setBigUint64(32, request.front.claim, true);
    }
  }
}

function fusionTicketOf(reply, request) {
  const code = reply.getUint32(0, true);
  if (code !== 0) throw named(REFUSAL_NAMES.get(code) ?? "unknown-refusal", "the fusion command refused");
  const serial = reply.getBigUint64(4, true);
  const back = { series: request.back.series, residencyId: reply.getUint32(12, true) };
  const front = { series: request.front.series, residencyId: reply.getUint32(16, true) };
  if (serial === 0n || (request.serial !== undefined && serial !== request.serial)
    || back.residencyId === 0 || front.residencyId === 0
    || (request.back.residencyId !== 0 && back.residencyId !== request.back.residencyId)
    || (request.front.residencyId !== 0 && front.residencyId !== request.front.residencyId)) {
    throw named("fusion-not-presented", "fusion returned a different ticket or pair");
  }
  return { serial, back, front };
}

function fusionInitialWindow(reply) {
  const present = reply.getUint32(20, true);
  if (present === 0) return null;
  const centre = reply.getFloat32(24, true);
  const width = reply.getFloat32(28, true);
  const invert = reply.getUint32(32, true);
  const fn = reply.getUint32(36, true);
  return present === 1 && Number.isFinite(centre) && Number.isFinite(width) &&
    width > 0 && (fn !== 0 || width >= 1) && invert <= 1 && fn <= 2
    ? { centre, width, invert, function: fn }
    : null;
}

async function runFusion(request) {
  requireCell(request.viewport);
  const generation = checkedGeneration(request.viewport, request.generation);
  if (request.kind === "fusion-release") {
    const low = Number(request.serial & BigInt(U32_MAX));
    const high = Number(request.serial >> 32n);
    const released = requireExport("volume_fusion_release")(request.viewport, generation, low, high);
    if (!released) throw named("fusion-stale", "fusion release named no current ticket");
    post({ kind: "status", id: request.id, ok: true, viewport: request.viewport, generation, released });
    return;
  }

  const drawing = request.kind === "fusion";
  if (drawing && (residencyHandleOf(request.back.series) !== request.back.residencyId
    || residencyHandleOf(request.front.series) !== request.front.residencyId)) {
    throw named("wrong-residency", "fusion draw did not name the current source pair");
  }
  const preparingLocal = !drawing && (request.back.claim !== 0n || request.front.claim !== 0n);
  const resized = drawing && request.extent !== undefined;
  const command = resized ? fusionResizedDrawCommand : drawing ? fusionDrawCommand
    : preparingLocal ? fusionLocalPrepareCommand : fusionPrepareCommand;
  const extended = request.initialFrontWindow === true;
  const reply = resized ? fusionResizedDrawReply : drawing ? fusionDrawReply : extended ? fusionPrepareWindowReply : fusionPrepareReply;
  (resized ? fusionResizedDrawBytes : drawing ? fusionDrawBytes : extended ? fusionPrepareWindowBytes : fusionPrepareBytes).fill(0);
  writeFusionCommand(command, request, drawing);
  const execute = requireExport(drawing ? "volume_fusion_draw" : "volume_fusion_prepare");
  if (!execute(command, reply)) throw named("fusion-unavailable", "the fusion record length refused");
  if (!drawing && reply.getUint32(0, true) === CODEC_PENDING) {
    await ensureSharedVolumeDecoder();
    if (!execute(command, reply)) throw named("fusion-unavailable", "the fusion record length refused");
  }
  const ticket = fusionTicketOf(reply, request);
  const header = { id: request.id, ok: true, viewport: request.viewport, generation, ...ticket };
  if (!drawing) {
    if (residencyHandleOf(ticket.back.series) !== ticket.back.residencyId
      || residencyHandleOf(ticket.front.series) !== ticket.front.residencyId) {
      throw named("fusion-not-presented", "fusion prepare returned a different source pair");
    }
    post({ kind: "fusionPrepared", ...header,
      ...(extended ? { initialFrontWindow: fusionInitialWindow(reply) } : {}),
    });
    return;
  }

  // Paired pixels must never be exported with ordinary single-source references.
  const cell = cells.get(request.viewport);
  forgetPromptResult(cell);
  cell.capturePublication = 0;
  const width = reply.getUint32(20, true);
  const height = reply.getUint32(24, true);
  const rect = [reply.getFloat32(28, true), reply.getFloat32(32, true),
    reply.getFloat32(36, true), reply.getFloat32(40, true)];
  const sampleUploads = reply.getBigUint64(44, true);
  const submissions = reply.getBigUint64(52, true);
  const ready = reply.getUint32(60, true) === 1;
  const absentBack = Number(reply.getBigUint64(64, true));
  const absentFront = Number(reply.getBigUint64(72, true));
  const extent = resized ? [reply.getUint32(80, true), reply.getUint32(84, true)] : null;
  const samples = width * height;
  if (width === 0 || height === 0 || !rect.every(Number.isFinite) || rect[0] < 0 || rect[1] < 0
    || rect[2] <= 0 || rect[3] <= 0 || submissions === 0n || !ready
    || !Number.isSafeInteger(samples) || absentBack > samples || absentFront > samples
    || (extent && !extent.every((length, axis) => length > 0 && length === Math.max(1, Math.round(request.extent.dpr *
      (axis === 0 ? request.extent.width : request.extent.height)))))) {
    throw named("fusion-not-presented", "fusion returned no qualified applied frame");
  }
  post({ kind: "fusionFacts", ...header, mode: request.mode, index: request.index,
    width, height, rect, sampleUploads, submissions, ready, absentBack, absentFront,
    ...(resized ? { extent } : {}) });
}

/** Read one patient point and the stored values from the applied pair. */
function runFusionProbe(request) {
  requireCell(request.viewport);
  const generation = checkedGeneration(request.viewport, request.generation);
  if (residencyHandleOf(request.back.series) !== request.back.residencyId ||
      residencyHandleOf(request.front.series) !== request.front.residencyId) {
    throw named("wrong-residency", "fusion probe did not name the current source pair");
  }
  const reply = fusionProbeReply;
  fusionProbeBytes.fill(0);
  writeFusionIdentity(fusionProbeCommand, request);
  fusionProbeCommand.setUint32(32, request.column, true);
  fusionProbeCommand.setUint32(36, request.row, true);
  if (!requireExport("volume_fusion_probe")(fusionProbeCommand, reply)) {
    throw named("fusion-unavailable", "the fusion probe record length refused");
  }
  const ticket = fusionTicketOf(reply, request);
  if (reply.getUint32(20, true) !== request.mode || reply.getUint32(24, true) !== request.index ||
      reply.getUint32(28, true) !== request.column || reply.getUint32(32, true) !== request.row) {
    throw named("fusion-not-presented", "fusion returned a different probe position");
  }
  const mask = reply.getUint32(36, true);
  const point = [40, 48, 56].map((offset) => reply.getFloat64(offset, true));
  const backValue = mask & 1 ? reply.getFloat32(64, true) : null;
  const frontValue = mask & 2 ? reply.getFloat32(68, true) : null;
  if (mask > 3 || !point.every(Number.isFinite) ||
      (backValue !== null && !Number.isFinite(backValue)) ||
      (frontValue !== null && !Number.isFinite(frontValue))) {
    throw named("fusion-not-presented", "fusion returned invalid scalar probe facts");
  }
  post({ kind: "fusionProbe", id: request.id, ok: true, viewport: request.viewport, generation,
    ...ticket, mode: request.mode, index: request.index, column: request.column, row: request.row,
    point, backValue, frontValue });
}

/** Release one viewport's hold on one series' residency. */
function runRelease(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const released = requireExport("volume_release")(request.series, request.viewport);
  const cell = cells.get(request.viewport);
  if (cell.temporal?.series === request.series) delete cell.temporal;
  if (cell.temporalCandidate?.series === request.series) delete cell.temporalCandidate;
  if (released) {
    forgetSolid(request.viewport);
    forgetPromptResult(cell);
  }
  if (released) cells.get(request.viewport).fractionalResizeUnpresented = false;
  post({
    kind: "status", id: request.id, ok: true,
    series: request.series, viewport: request.viewport,
    released, generation: cellGeneration(request.viewport),
  });
}

/**
 * The correlation id a partially valid message still carried, or null.
 */
function correlationIdOf(data) {
  if (data !== null && typeof data === "object" && !Array.isArray(data)) {
    const id = data.id;
    if (Number.isSafeInteger(id) && id >= 0) {
      return id;
    }
  }
  return null;
}

/** The context a refusal reply carries for its request's cell: the
 * viewport, the cell's current generation when one is bound, and the
 * residency id the request named, so the page can resync after a discard. */
function replyContext(request) {
  if (request === null || request.viewport === undefined) {
    return {};
  }
  const context = { viewport: request.viewport };
  const generation = cellGeneration(request.viewport);
  if (generation !== undefined) {
    context.generation = generation;
  }
  if (request.series !== undefined) {
    const residency = residencyHandleOf(request.series);
    if (residency) {
      context.residencyId = residency;
    }
  }
  return context;
}

/** The series' residency handle for a refusal context, 0 when the series
 * names none, without refusing: the reply must go out either way. */
function residencyHandleOf(series) {
  if (glue === null || !Object.hasOwn(glue, "volume_residency")) {
    return 0;
  }
  try {
    return requireExport("volume_residency")(series) || 0;
  } catch {
    return 0;
  }
}

function rememberCaptureExtent(cell) {
  cell.captureWidth = cell.canvas.width;
  cell.captureHeight = cell.canvas.height;
}

/** Start the lazy encoder without blocking the FIFO. A later render,
 * resize, release, or recover can invalidate the capture while it loads. */
function runCapture(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const cell = cells.get(request.viewport);
  const residencyId = requireResidency(request.series, request.viewport);
  const { revision, generation, viewport } = request;
  const epoch = captureDeviceEpoch;
  const publication = cell.capturePublication;
  const { captureWidth: width, captureHeight: height } = cell;
  cell.captureId = request.id;
  const reply = (result) => {
    if (!poisoned) post({ kind: "capture", id: request.id, viewport,
      generation, residencyId, revision, publication, width, height, ...result });
  };
  const current = () => !poisoned && captureDeviceEpoch === epoch &&
    cells.get(viewport) === cell && cell.generation === generation && !cell.solid &&
    !cell.fractionalResizeUnpresented &&
    cell.captureRevision === revision && cell.captureId === request.id &&
    cell.capturePublication === publication && publication > 0 &&
    cell.captureResidency === residencyId && width > 0 && height > 0 &&
    cell.captureWidth === width && cell.captureHeight === height &&
    cell.canvas.width === width && cell.canvas.height === height &&
    residencyHandleOf(request.series) === residencyId;
  if (!current()) {
    reply({ ok: false, name: "capture-superseded" });
    cell.captureId = null;
    return;
  }
  import("/lib/rendered-capture.js").then(({ encodeRenderedCanvas }) => {
    if (cell.captureId !== request.id) return;
    if (!current()) {
      reply({ ok: false, name: "capture-superseded" });
      return;
    }
    const json = requireExport("volume_capture_provenance")(residencyId, viewport, request.view);
    if (!json) {
      reply({ ok: false, name: "capture-source" });
      return;
    }
    reply(encodeRenderedCanvas(cell.canvas, JSON.parse(json)));
  }).catch(() => {
    if (cell.captureId === request.id) reply({ ok: false, name: "capture-raster" });
  }).finally(() => {
    if (cell.captureId === request.id) cell.captureId = null;
  });
}

const MAX_PROMPT_MODEL = 128 * 1024 * 1024;
const promptPending = new Map();
let promptRunning = false;
let promptExportFlight = null;

function validPromptText(value) {
  return typeof value === "string" && value.length > 0 && value.length <= 128 &&
    [...value].length <= 64 && value === value.trim() && !/[\p{Cc}\\]/u.test(value);
}

function forgetPromptResult(cell) {
  const result = cell?.promptResult;
  if (!result) return;
  cell.promptResult = null;
  if (result !== promptExportFlight && !poisoned) result.mask.free();
}

function replyPrompt(request, result) {
  if (!poisoned) post({ kind: "prompt", id: request.id, viewport: request.viewport,
    generation: request.generation, residencyId: request.residencyId, ...result });
}

function enqueuePrompt(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const cell = cells.get(request.viewport);
  const previous = promptPending.get(request.viewport);
  if (previous) replyPrompt(previous, { ok: false, name: "gpu-inference-stale" });
  const queued = { ...request, epoch: captureDeviceEpoch };
  cell.promptRequest = queued;
  promptPending.set(request.viewport, queued);
  if (!promptRunning) void drainPrompts();
}

function cancelPrompt({ viewport, generation, attempt }) {
  const cell = cells.get(viewport);
  if (cell?.generation !== generation || cell.promptRequest?.id !== attempt) return;
  const waiting = promptPending.get(viewport);
  if (waiting === cell.promptRequest) {
    promptPending.delete(viewport);
    replyPrompt(waiting, { ok: false, name: "gpu-inference-stale" });
  }
  cell.promptRequest = null;
}

// At most one model read and one tensor set are active in this worker.
// Later prompts can invalidate active work while its GPU leases settle.
async function drainPrompts() {
  promptRunning = true;
  try {
    for (const request of promptPending.values()) {
      promptPending.delete(request.viewport);
      await runPrompt(request);
    }
  } finally {
    promptRunning = false;
  }
}

async function runPromptExport(request) {
  const { viewport, generation, series, residencyId, attempt, outputUids, createdSeconds } = request;
  const cell = cells.get(viewport);
  const result = cell?.promptResult;
  const reply = (response, transfer) => {
    if (!poisoned) post({ kind: "prompt-export", id: request.id, viewport,
      generation, residencyId, attempt, ...response }, transfer);
  };
  const current = () => result && !poisoned && captureDeviceEpoch === result.epoch &&
    cells.get(viewport) === cell && cell.promptResult === result &&
    cell.generation === generation && result.generation === generation &&
    cell.capturePublication === result.publication && cell.captureResidency === residencyId &&
    result.residencyId === residencyId && result.series === series && result.attempt === attempt &&
    residencyHandleOf(series) === residencyId && !cell.solid && !cell.fractionalResizeUnpresented;
  if (!current()) {
    reply({ ok: false, name: "gpu-inference-stale" });
    return;
  }
  if (promptExportFlight) {
    reply({ ok: false, name: "prompt-export-busy" });
    return;
  }
  promptExportFlight = result;
  try {
    const bytes = await guardedAsync("exportPromptLabelmap", viewport, generation, result.mask,
      [...result.fields, ...outputUids], result.prompt, BigInt(createdSeconds));
    if (!current()) throw new Error("gpu-inference-stale");
    if (!(bytes instanceof Uint8Array) || bytes.byteLength < 132) {
      throw new Error("prompt-export-readback");
    }
    reply({ ok: true, bytes }, [bytes.buffer]);
  } catch (error) {
    const code = typeof error === "string" ? error : error?.message;
    const known = ["prompt-export-source", "prompt-export-readback", "seg-export-budget",
      "seg-export-empty", "seg-export-provenance", "seg-export-source-loss-history",
      "seg-export-content-time"];
    reply({ ok: false, name: !current() ? "gpu-inference-stale" :
      known.includes(code) ? code : "prompt-export-readback" });
  } finally {
    promptExportFlight = null;
    if (!poisoned && cell.promptResult !== result) result.mask.free();
  }
}

async function runPrompt(request) {
  const { viewport, generation, residencyId, index, promptKind, coordinates, propagate, model,
    epoch, revision, authorship } = request;
  const cell = cells.get(viewport);
  const current = () => !poisoned && captureDeviceEpoch === epoch &&
    cell?.promptRequest === request && cell.generation === generation &&
    cell.captureRevision === revision && !cell.solid && !cell.fractionalResizeUnpresented &&
    residencyHandleOf(request.series) === residencyId && cell.captureResidency === residencyId;
  const checked = () => {
    if (!current()) throw new Error("gpu-inference-stale");
  };
  let leases = [];
  let candidate;
  try {
    checked();
    const tier = await guardedAsync("resolvedTier");
    checked();
    if (tier !== "A") {
      replyPrompt(request, { ok: false, name: "gpu-inference-unavailable", tier });
      return;
    }
    if (model.size === 0 || model.size > MAX_PROMPT_MODEL) {
      replyPrompt(request, { ok: false, name: "prompt-model-size", tier });
      return;
    }
    const bytes = new Uint8Array(await model.arrayBuffer().catch(() => {
      throw new Error("prompt-model-read");
    }));
    checked();
    let digest = null;
    if (authorship) {
      const hash = await self.crypto.subtle.digest("SHA-256", bytes);
      checked();
      digest = Array.from(new Uint8Array(hash), byte => byte.toString(16).padStart(2, "0")).join("");
    }
    leases = await guardedAsync("preparePromptVolume", viewport, generation, residencyId, index,
      promptKind, Uint32Array.from(coordinates), propagate);
    checked();
    const [input, prompt, output] = leases;
    const requestDevice = () => {
      checked();
      return requireExport("volumeGpuInferenceDevice")(viewport, generation, input, output);
    };
    const device = requestDevice();
    await runVolumeGpuInference({ viewport, generation, input, output, model: bytes,
      inputName: "samples", outputName: "scores", prompt: { name: "prompt", tensor: prompt },
      checkCurrent: checked });
    checked();
    candidate = await guardedAsync("preparePromptLabelmap", viewport, generation, residencyId, index, propagate, output);
    await device.queue.onSubmittedWorkDone();
    checked();
    requireExport("publishPromptLabelmap")(viewport, generation, candidate);
    cell.captureRevision = request.id;
    forgetPromptResult(cell);
    cell.capturePublication = ++capturePublication;
    if (digest) {
      const [x0, y0, x1, y1] = coordinates;
      cell.promptResult = {
        attempt: request.id, mask: candidate, epoch, publication: cell.capturePublication,
        series: request.series, residencyId, generation,
        prompt: Uint32Array.of(promptKind, Math.min(x0, x1), Math.min(y0, y1),
          Math.max(x0, x1), Math.max(y0, y1)),
        fields: [...authorship, digest],
      };
      candidate = null;
    }
    replyPrompt(request, { ok: true, tier, exportable: Boolean(cell.promptResult) });
  } catch (error) {
    const code = typeof error === "string" ? error : error?.message;
    const known = [
      "gpu-inference-stale", "gpu-inference-unavailable", "gpu-inference-invalid-tensor",
      "gpu-inference-volume-not-resident", "gpu-inference-runtime", "gpu-inference-model-refused",
      "gpu-inference-execution", "gpu-inference-output", "prompt-model-read",
    ];
    const name = !current() ? "gpu-inference-stale" :
      known.includes(code) ? code : "gpu-inference-execution";
    replyPrompt(request, { ok: false, name });
  } finally {
    if (cell?.promptRequest === request) cell.promptRequest = null;
    if (!poisoned) {
      candidate?.free();
      for (const lease of leases) lease.free();
    }
  }
}

async function dispatch(data) {
  if (poisoned) {
    post({ kind: "trap", code: lastTrapCode });
    return;
  }
  let request = null;
  try {
    request = validateRequest(data);
    if (CAPTURE_MUTATIONS.has(request.kind)) {
      const cell = cells.get(request.viewport);
      if (cell && (request.kind === "stage" || cell.generation === request.generation)) {
        cell.captureRevision = request.id;
      }
    }
    if (request.kind === "stage") {
      await runStage(request);
    } else if (request.kind === "time-stage") {
      await runTimeStage(request);
    } else if (request.kind === "time-construct") {
      await runTimeConstruct(request);
    } else if (request.kind === "time-cancel") {
      runTimeCancel(request);
    } else if (request.kind === "bytes") {
      await runBytes(request);
    } else if (request.kind === "remote-bytes") {
      await runRemoteBytes(request);
    } else if (request.kind === "remote-discard") {
      runRemoteDiscard(request);
    } else if (request.kind === "construct") {
      await runConstruct(request);
    } else if (request.kind === "seg-selection") {
      runSegSelection(request);
    } else if (request.kind === "solid-camera" || request.kind === "solid-resize") {
      await runSolidChange(request);
    } else if (request.kind === "plane") {
      runPlane(request);
    } else if (request.kind === "acquired-facts") {
      runAcquiredFacts(request);
    } else if (request.kind === "slab") {
      runSlab(request);
    } else if (request.kind === "ray") {
      runRay(request);
    } else if (request.kind === "ray-cost") {
      runRayCost(request);
    } else if (request.kind === "fusion-local-claim" || request.kind === "fusion-local-bytes" || request.kind === "fusion-local-cancel") {
      runFusionLocal(request);
    } else if (request.kind === "fusion-prepare" || request.kind === "fusion" || request.kind === "fusion-release") {
      await runFusion(request);
    } else if (request.kind === "fusion-probe") {
      runFusionProbe(request);
    } else if (request.kind === "rayAppearance") {
      runRayAppearance(request);
    } else if (request.kind === "window") {
      runWindow(request);
    } else if (request.kind === "resize") {
      await runResize(request);
    } else if (request.kind === "prompt-run") {
      enqueuePrompt(request);
    } else if (request.kind === "prompt-cancel") {
      cancelPrompt(request);
    } else if (request.kind === "prompt-export") {
      void runPromptExport(request);
    } else if (request.kind === "capture") {
      runCapture(request);
    } else if (request.kind === "cancel-capture") {
      const cell = cells.get(request.viewport);
      if (cell?.generation === request.generation && cell.captureId === request.id) {
        cell.captureId = null;
      }
    } else if (request.kind === "probe") {
      runProbe(request);
    } else if (request.kind === "cursor") {
      runCursor(request);
    } else if (request.kind === "status") {
      await runStatus();
    } else {
      await runRelease(request);
    }
  } catch (error) {
    // Solid changes own their recovery. Pricing must never redraw a held
    // frame. The other operations keep their refusal during recovery.
    const ownRecovery = request?.kind === "solid-camera" || request?.kind === "solid-resize" ||
      request?.kind === "ray-cost";
    let refusal = error;
    const lostFractionalResize = error?.refusalName === "fractional-resize-device-lost";
    if (!ownRecovery && (error?.refusalName === "device-lost" || lostFractionalResize)) {
      let rebuilt = false;
      try {
        // The lost operation stays refused. Recovery redraws the held
        // requests before the next FIFO operation can address the device.
        rebuilt = await recoverVolume() === 1;
      } catch {
        // A trapped rebuild already reports its trap and poisons the realm.
      }
      if (lostFractionalResize) {
        refusal = named(rebuilt ? "device-lost" : "fractional-resize-unpresented", "the fractional resize refused");
      }
    }
    if (request?.kind === "resize" && refusal?.refusalName === "fractional-resize-unpresented") {
      cells.get(request.viewport).fractionalResizeUnpresented = true;
    }
    replyRefusal(
      request === null ? correlationIdOf(data) : request.id,
      refusal,
      replyContext(request),
    );
  }
}

// Definitions and leaf modules are ready. Release the queued first messages
// into the same FIFO used for every later request.
startDispatch();
