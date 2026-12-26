/**
 * The folder viewer's decode worker. F-202 Scope item 2, on top of the
 * landed decode route in `crates/ocelli-wasm/src/remote.rs`.
 *
 * The worker holds one staged WADO-RS instance body in its own wasm
 * instance's decode slot, runs the bounded parse once at stage time, and
 * answers frame steps from the kept parse. Native waveform stages instead
 * keep one WFM1 record, release their body slot, and transfer that record
 * once on the existing port. nativeOwned tracks acquisition separately
 * from validated staged readiness, including a provisional cleanup retry.
 * Samples never touch this file's
 * own views: the body is held by the landed `holdSessionBytes`, and the
 * samples and the 76-byte facts record are copied out by the landed
 * `exportDecodedFrame`. A view over wasm linear memory is built in exactly
 * two files, `bulk.ts` and `panic.ts`, and in no other production file.
 * This worker constructs none.
 *
 * ## The message contract, for the later page and render owners
 *
 * Page to decode worker, on the Worker postMessage channel. Every message
 * is an options object whose own keys must be exactly the kind's list,
 * refused the F-230 way (`refuseUnknownOptions`) otherwise. `id` is the
 * page's correlation id, a non-negative safe integer, echoed on every reply.
 *
 *   stage  { kind, id, body?, boundary?, study?, series?, instance?, port? }
 *   decode { kind, id, generation, frame, study, series, instance }
 *   facts  { kind, id, frame }
 *   status { kind, id }
 *   release { kind, id, generation }
 *   metadata { kind, id, requestToken, generation, decodeGeneration, study, series, instance }
 *   checks-part10 { kind, id, body }
 *   checks-staged { kind, id, decodeGeneration, study, series, instance }
 *
 * `release` retires the staged source while both workers stay alive. `id`
 * stays an arbitrary non-negative correlation: the page allocates it from
 * its own decode-RPC namespace, so any well-formed value is accepted and
 * echoed. `generation` is the page's captured source generation, validated
 * as a u32 and required to equal the worker's current generation before
 * any native call or ownership change. A stale generation is refused
 * `InvalidValue` and the newer source keeps its staged body, cached facts
 * and status untouched. Matching ownership is either an active stage or an
 * outstanding slot ticket, which a failed `stage_body` can leave allocated
 * behind a `staged false` state. A matching owned release calls
 * `release_body` exactly once and only a native return of 1 confirms the
 * drop: the stage, ticket, frame count, per-source numeric identities and
 * kept facts are then retired, while the wasm instance, bound port,
 * lifetime identity counters and maps and the generation itself stay
 * alive, so the next successful stage increments normally. A confirmed
 * release replies with the successful `status` shape plus
 * `released: true` and `staged: false`. A release with neither a stage nor
 * a ticket, a never-owned worker or an already-clean duplicate, is a true
 * no-op that initializes no instance and calls no export, replying with
 * `released: false` and the same clean status. An owned release whose
 * native return is 0, which can also mean the native borrow was
 * unavailable, refuses `ExportUnavailable`, claims no drop and leaves the
 * JS ownership, facts and ticket in place for a confirmed retry.
 *
 * `stage` carries the body ArrayBuffer with the transfer list `[body]`, the
 * multipart boundary and the expected identity triple. It is sent once per
 * displayed instance. A later stage with a new body is the legitimate
 * replacement: the worker calls `release_body` for the old source, drops
 * its kept facts and installs the new one. `port`, a MessagePort, is
 * optional and allowed only while no port is bound: on the first stage, or
 * on a port-only bootstrap, which is a `stage` with a port and no body.
 * One port per spawn, then reused on every replacement.
 *
 * Decode worker to page, always plain data, never an ArrayBuffer and never
 * a transfer list:
 *
 *   status { kind, id?, ok, code? }             a refusal reply, or the
 *   status { kind, id, ok, staged, poisoned, generation, frames?, sourceKind? }
 *                                              answer to a status request
 *   facts  { kind, id, frame, facts, generation }
 *                                              the parsed record for a
 *                                              decode or a facts request
 *   metadata { kind, id, requestToken, generation, decodeGeneration,
 *              study, series, instance, parseCount, rows }
 *                                              the staged instance's rows
 *   trap   { kind, code, recorded? }            a wasm trap, permanently.
 *                                              `recorded` carries the panic
 *                                              record's own location line
 *                                              and is present only when a
 *                                              record was read and the
 *                                              served glue exports
 *                                              panic_probe_trigger, the
 *                                              test-only probe build
 *
 * Decode worker to render worker, on the bound port:
 *
 *   waveform { kind, id, frame:0, decodeGeneration, buffer } transfer[buffer]
 *             one native record per source, not an image frame/facts pair
 *
 *   frame  { kind, frameId, buffer, meta }  with the transfer list
 *                                           `[buffer]`, the exact landed
 *                                           `FrameMessage` and
 *                                           `HandoffMeta` of `bulk.ts`.
 *                                           F-247: a masked frame carries
 *                                           one more own field, `mask`,
 *                                           whose buffer joins the
 *                                           transfer list, and an
 *                                           unmasked frame omits the
 *                                           field whole. F-300: a frame
 *                                           whose record is window
 *                                           source 5 carries `voiLut`,
 *                                           its VOI LUT item's wire, the
 *                                           same way
 *   facts  { kind, id, frame, facts, generation }
 *                                           plain, no transfer list, the
 *                                           facts association for the
 *                                           frame just sent. The facts
 *                                           object's `presentation` is
 *                                           the frame's plain notice
 *                                           token and never a mask byte
 *
 * F-249. `metadata` asks for the Headers sheet's rows of the staged image
 * instance. `requestToken` is the page's sheet request token, a
 * non-negative safe integer. The two generations follow the waveform
 * replies: `generation` is the page's remote generation token, echoed
 * untouched and never read by the worker, and `decodeGeneration` must equal
 * the worker's current per-stage source generation before any native call,
 * as for `decode`, or the request is refused `InvalidValue`. A request with
 * no staged instance is refused `not-staged` without touching the instance,
 * a staged waveform is refused `not-image` by the native route, because a
 * waveform keeps no parsed object to walk, and a triple that is not the
 * staged one is refused `wrong-uid` by the native route before its walk.
 * The walk runs against the kept parse and never parses again. Its row
 * JSON is copied out of linear memory, then freed by `release_metadata`,
 * also when the copy fails. `parseCount` is read after the walk from the
 * live facts record at offset 68, which the walk refreshes, so it reads 1
 * before any decode. The reply envelope echoes `id`, `requestToken`, both
 * generations and the triple for the page's stale-reply checks, and `rows`
 * is the JSON text, parsed once by the page. The rows hold patient
 * values, so the worker never logs them and no refusal carries any of
 * them. A poisoned worker answers a `metadata` request with the plain trap
 * and calls no export, which is the trap-state refusal the page turns into
 * its own sentence.
 *
 * A successful image decode is acknowledged by its facts messages, not by a
 * status reply. `generation` is the worker's source generation, bumped once
 * per successful stage, and it travels on the successful `status` reply and
 * on every `facts` message, so the page can drop a reply that answers a
 * replaced source. It does not travel on every reply: a refusal `status`
 * reply carries only `ok false` and `code`, plus `id` when the message was
 * well formed enough to correlate, and the plain `trap` message carries
 * only `kind` and the numeric `code`. The page must not read a generation
 * from either.
 *
 * `facts` is one plain object parsed from the 76-byte record at the
 * approved offsets: kind, columns, rows, frames, sampleLen, windowCenter,
 * windowWidth, windowFn, windowSource, windowIndex, invert, icc, iccKind,
 * content, series, parseCount, presentation. The two unaligned u64 fields, content at 52
 * and series at 60, stay BigInt. `meta.series` and `meta.instance` are the
 * worker's own small numeric identities, assigned per staged series and per
 * successful stage, because `HandoffMeta` carries numbers and the record's
 * identities are u64.
 *
 * F-247. The record's reserved u32 at offset 72 carries the frame's
 * presentation notice code, the closed vocabulary `remote.rs` writes. It is
 * the plain `presentation` field of the facts object, one token string in
 * the local route's `X-Ocelli-Shutter` vocabulary, and no mask byte ever
 * rides inside the facts object. The mask itself, when the frame has one,
 * travels as its own field on the frame message, never in facts.
 *
 * ## Codes
 *
 * A refusal reply's `code` is either an exact shared waveform code below,
 * one of the stable image-native `RemoteError` codes of `remote.rs` listed
 * in `REMOTE_ERROR_CODES` (wrong-uid, not-part10, unsupported-syntax,
 * too-large, decode, reconstruction-busy, frame, voi-lut, modality-lut,
 * attribute, staged, not-staged, not-image) or the `OcelliErrorCode` of the landed shell refusal
 * that produced it (UnknownOption, InvalidOptions, InvalidValue,
 * AllocationRefused, ExportUnavailable, CoreLoadFailed). A record that
 * fails its validation is refused `attribute`. An unexpected non-Ocelli
 * failure is refused `decode`. No UID, unknown value, exception text,
 * parser data or body content is ever echoed.
 *
 * ## The trap
 *
 * Every wasm export call is wrapped. A `WebAssembly.RuntimeError` reads the
 * panic record through the two integers cached at instantiation, with no
 * further export call, posts the plain numeric trap code, and poisons this
 * worker permanently: every later message is answered with the same trap
 * and no export call. No `release_body` or `release_bulk` runs after a
 * trap. Recovery is owner respawn. Under arming only, when the served glue
 * exports `panic_probe_trigger` and a record was read, the reply that
 * reports the trap also carries the record's location line as `recorded`,
 * so a reader can tell a read record from the fallback reply, which posts
 * the same code with nothing read. Every later answer posts the plain code
 * alone. Production glue never exports the probe, so the production reply
 * keeps the plain shape.
 */

const BULK_URL = "/lib/ocelli-core/bulk.js";
const PANIC_URL = "/lib/ocelli-core/panic.js";
const LOAD_URL = "/lib/ocelli-core/load.js";
const OPTIONS_URL = "/lib/ocelli-core/options.js";
const ERROR_URL = "/lib/ocelli-core/ocelli-error.js";
const GLUE_URL = "/lib/ocelli-wasm-decode/ocelli_wasm.js";
const CONFORMANCE_URL = "/lib/ocelli-core/conformance.js";
const WAVEFORM_GLUE_URL = "/lib/ocelli-wasm-waveform/ocelli_wasm.js";
const CHECKS_GLUE_URL = "/lib/ocelli-wasm-checks/ocelli_wasm.js";

/** The 76-byte facts record, little-endian. The offsets are Scope item 1's
 * table and `remote.rs` states the same numbers. The record is parsed from
 * a copy, never from a view over linear memory. */
const FACTS_RECORD_BYTES = 76;
/** Same64MiB bound as native MAX_STAGED_BYTES, not another budget. */
const MAX_STAGED_BYTES = 64 * 1024 * 1024;
const MAX_CHECK_BYTES = 2 * 1024 * 1024;
const MAX_CHECK_FINDINGS = 4096;
const OFFSET_KIND = 0;
const OFFSET_COLUMNS = 4;
const OFFSET_ROWS = 8;
const OFFSET_FRAMES = 12;
const OFFSET_SAMPLE_LEN = 16;
const OFFSET_WINDOW_CENTER = 20;
const OFFSET_WINDOW_WIDTH = 24;
const OFFSET_WINDOW_FN = 28;
const OFFSET_INVERT = 32;
const OFFSET_WINDOW_SOURCE = 36;
const OFFSET_WINDOW_INDEX = 40;
const OFFSET_ICC = 44;
const OFFSET_ICC_KIND = 48;
const OFFSET_CONTENT = 52;
const OFFSET_SERIES = 60;
const OFFSET_PARSE_COUNT = 68;
const OFFSET_RESERVED = 72;

/** F-247. The facts record's presentation notice code, the closed
 * vocabulary remote.rs writes to the reserved u32, mapped to the token
 * string the facts object carries. The first two are the local route's
 * `X-Ocelli-Shutter` tokens for the same outcomes, and each refusal is
 * `refused-` plus the reader reason's stable token. Code 8 is the reader's
 * refusal with a reason this vocabulary does not name yet, its own
 * `refused-reader` token (review pass 1, S4), so the page never reads it
 * as the session's wire refusal. The page's notice sentences consume only
 * the names that are problems. */
const PRESENTATION_TOKENS = [
  "none",
  "absent-value",
  "refused-metadata",
  "refused-frame-out-of-range",
  "refused-frame-overlay-unsupported",
  "refused-bits-allocated",
  "refused-polygon",
  "refused-shutter",
  "refused-reader",
  "refused-mask-extent",
];

const WINDOW_FN_MAX = 2;
const ICC_KIND_MIN = 1;
const ICC_KIND_MAX = 16;

/** The stable native refusal vocabulary. A foreign string is never forwarded. */
const REMOTE_ERROR_CODES = new Set([
  "wrong-uid",
  "not-part10",
  "unsupported-syntax",
  "too-large",
  "decode",
  "reconstruction-busy",
  "frame",
  "voi-lut",
  "modality-lut",
  "attribute",
  "staged",
  "not-staged",
  "not-image",
]);

/** Exact shared native waveform vocabulary, never a prefix match. */
const WAVEFORM_ERROR_CODES = new Set([
  "waveform-record", "waveform-class", "waveform-groups", "waveform-interpretation",
  "waveform-channels", "waveform-count", "waveform-too-large", "waveform-truncated",
  "waveform-extra", "waveform-frequency", "waveform-skew", "waveform-bits-stored",
  "waveform-sign-bits", "waveform-calibration", "waveform-vr",
]);

/** The per-kind own-key allowlists. Anything else is refused the F-230 way. */
const REQUEST_KEYS = {
  stage: ["kind", "id", "body", "boundary", "study", "series", "instance", "port", "testTrap"],
  decode: ["kind", "id", "generation", "frame", "study", "series", "instance"],
  facts: ["kind", "id", "frame"],
  status: ["kind", "id"],
  release: ["kind", "id", "generation"],
  "checks-part10": ["kind", "id", "body"],
  "checks-staged": ["kind", "id", "decodeGeneration", "study", "series", "instance"],
  "capture-provenance": ["kind", "id", "decodeGeneration", "frame", "study", "series", "instance"],
  metadata: [
    "kind", "id", "requestToken", "generation", "decodeGeneration",
    "study", "series", "instance",
  ],
};

const U32_MAX = 0xffff_ffff;

/** A trap marker thrown by the export guard once the instance is poisoned. */
class TrapSignal extends Error {}

// Install the receiver before the first top-level await. Messages can
// arrive while the leaf imports are pending. Keep their transferred bodies
// and ports in this FIFO until all module state has been initialized.
let startDispatch;
let tail = new Promise((resolve) => { startDispatch = resolve; });
self.onmessage = (event) => {
  tail = tail.then(() => dispatch(event.data)).catch(() => {});
};

// The leaf modules load at worker start, before dispatch: the refusal
// vocabulary itself is theirs, so an unknown first message must still be
// refused by name. The wasm instance is different, one lazy instance on
// first stage through the landed `loadCore`.
const [bulkModule, panicModule, loadModule, optionsModule, errorModule] = await Promise.all([
  import(/* @vite-ignore */ BULK_URL),
  import(/* @vite-ignore */ PANIC_URL),
  import(/* @vite-ignore */ LOAD_URL),
  import(/* @vite-ignore */ OPTIONS_URL),
  import(/* @vite-ignore */ ERROR_URL),
]);

/** The glue namespace and the instance exports. Null until first stage. */
let glue = null;
let memoryHolder = null;
/** The decode slot adapter the landed `holdSessionBytes` writes through. */
let bulkAdapter = null;
/** The panic record's two integers, cached once at instantiation. HLD 23. */
let panicPtr = 0;
let panicLen = 0;

let boundPort = null;
let staged = false;
/** Native acquisition includes provisional ownership before bridge readiness. */
let nativeOwned = false;
let sourceKind = null;
let waveformTransferred = false;
let waveformModule = null;
let waveformStage = null;
let waveformRestart = 0;
let poisoned = false;
/** Source generation, bumped once per successful stage. */
let generation = 0;
/** The outstanding slot ticket, 0 when none is held. */
let ticket = 0;
let lastFrames = 0;
/** Closed, bounded metadata owned by this staged source, never frame facts. */
let stagePresets = [];
/** The staged instance's numeric identities for the section 24 handoff. */
let currentSeriesId = 0;
let currentInstanceId = 0;
let instanceCounter = 0;
const seriesIds = new Map();
/** The kept parsed facts, keyed by frame index, for the staged lifetime. */
const factsCache = new Map();
let nextFrameId = 0;
let lastTrapCode = 0;

/** One serialized operation queue. A stage, a decode or a facts answer
 * runs to completion before the next message is dispatched, so a
 * replacement can never interleave with the old source's work. */


function post(message) {
  self.postMessage(message);
}

function postPort(message, transfer) {
  if (transfer === undefined) {
    boundPort.postMessage(message);
  } else {
    boundPort.postMessage(message, transfer);
  }
}

/**
 * Call one wasm export through the trap guard.
 *
 * A `WebAssembly.RuntimeError` reads the panic record with the cached
 * integers and no further export call, posts the plain code, poisons this
 * worker and rethrows. Every other error propagates to the operation's own
 * refusal handling. The cached integers outlive the trap, because a cached
 * pointer stays correct and only a cached view would detach.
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

/** Poison the instance. No export is called here, ever. */
function takeTrap() {
  poisoned = true;
  const record =
    memoryHolder === null
      ? null
      : panicModule.readPanicRecord(memoryHolder, panicPtr, panicLen);
  lastTrapCode = record === null ? panicModule.PANIC_FALLBACK_CODE : record.code;
  // The staged body, the parse and the kept facts are gone by design with
  // the instance. The slot bookkeeping is dropped without an export call.
  staged = false;
  nativeOwned = false;
  ticket = 0;
  clearStageMetadata();
  // The permanently stopped decode worker cannot retry retirement. Forget
  // its optional handle even if that separate owner can no longer release.
  try { retireWaveform(); }
  catch { waveformStage = null; waveformModule = null; }
  // Under arming only, the reply carries what only a read record holds:
  // the record's own location line. The probe build's glue exports
  // panic_probe_trigger and production glue never does, so the production
  // reply keeps its documented shape, and the AC25 and AC26 browser cases
  // can tell a record the worker read from the fallback reply, which posts
  // the same code with nothing read.
  const reply = { kind: "trap", code: lastTrapCode };
  if (record !== null && glue !== null && Object.hasOwn(glue, "panic_probe_trigger")) {
    reply.recorded = record.location;
  }
  post(reply);
}

/**
 * The one lazy wasm instance, on first stage.
 *
 * `loadCore` keeps one instance per realm and maps a load failure to the
 * shell's `CoreLoadFailed`. The panic hook is installed before anything
 * else, then the record's two integers are cached and never read again.
 */
async function ensureInstance() {
  await loadModule.loadCore(async () => {
    if (glue === null) {
      // The one lazy glue import, at first stage, inside the same
      // initialiser that instantiates the module. A port-only bootstrap
      // imports nothing. The namespace carries the wasm-pack `default`
      // initialiser beside the named wrapper exports that `guarded` reads.
      glue = await import(/* @vite-ignore */ GLUE_URL);
    }
    let instanceExports;
    try {
      instanceExports = await glue.default();
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) {
        takeTrap();
      }
      throw error;
    }
    memoryHolder = instanceExports;
    if (Object.hasOwn(glue, "install_panic_hook") && typeof glue.install_panic_hook === "function") {
      guarded("install_panic_hook")();
    }
    panicPtr = guarded("panic_record_ptr")();
    panicLen = guarded("panic_record_len")();
    bulkAdapter = {
      memory: instanceExports.memory,
      alloc: (length) => {
        const pointer = guarded("alloc")(length);
        if (pointer !== 0) nativeOwned = true;
        return pointer;
      },
      bulk_ticket: () => {
        const current = guarded("bulk_ticket")();
        if (current === 0) return 0;
        if (!Number.isSafeInteger(current) || current < 1 || current > U32_MAX) {
          throw invalid("ExportUnavailable", "the allocated native slot has no valid ticket");
        }
        // Capture ownership BEFORE holdSessionBytes writes into memory. A
        // failed write/cleanup cannot lose this newly allocated slot.
        ticket = current;
        nativeOwned = false;
        return current;
      },
      release_bulk: (previousTicket) => {
        const released = guarded("release_bulk")(previousTicket);
        if (ticket !== 0 && previousTicket === ticket) {
          if (released !== 1) throw invalid("ExportUnavailable", "release_bulk did not confirm the old slot retirement");
          ticket = 0;
        }
        return released;
      },
    };
  });
}

function invalid(code, message) {
  return new errorModule.OcelliError(code, message);
}


function frameIndexOf(data) {
  const frame = data.frame;
  if (!Number.isSafeInteger(frame) || frame < 0 || frame > U32_MAX) {
    throw invalid("InvalidValue", "decode worker frame index is not a u32");
  }
  return frame;
}

/**
 * Validate one incoming message against its kind's allowlist and types.
 * Unknown own keys are refused by the landed `refuseUnknownOptions`, so the
 * worker's vocabulary is exactly F-230's.
 */
function validateRequest(data) {
  if (data === null || typeof data !== "object" || Array.isArray(data)) {
    throw invalid("InvalidOptions", "decode worker message is not an options object");
  }
  if (typeof data.kind !== "string" || !Object.hasOwn(REQUEST_KEYS, data.kind)) {
    throw invalid("InvalidOptions", "unknown decode worker message kind");
  }
  optionsModule.refuseUnknownOptions("DecodeWorkerMessage", data, REQUEST_KEYS[data.kind]);
  if (!Number.isSafeInteger(data.id) || data.id < 0) {
    throw invalid("InvalidValue", "decode worker message id is not a correlation id");
  }
  const request = { kind: data.kind, id: data.id };
  if (data.kind === "stage") {
    if (data.body !== undefined && !(data.body instanceof ArrayBuffer)) {
      throw invalid("InvalidValue", "stage body is not an ArrayBuffer");
    }
    if (data.body !== undefined) {
      for (const name of ["boundary", "study", "series", "instance"]) {
        if (typeof data[name] !== "string") {
          throw invalid("InvalidValue", `stage ${name} is not a string`);
        }
      }
    }
    if (
      data.port !== undefined &&
      (typeof data.port !== "object" ||
        data.port === null ||
        typeof data.port.postMessage !== "function")
    ) {
      throw invalid("InvalidValue", "stage port is not a MessagePort");
    }
    if (data.testTrap !== undefined && typeof data.testTrap !== "boolean") {
      throw invalid("InvalidValue", "stage testTrap is not a boolean");
    }
    request.body = data.body;
    request.boundary = data.boundary;
    request.study = data.study;
    request.series = data.series;
    request.instance = data.instance;
    request.port = data.port;
    request.testTrap = data.testTrap;
  } else if (data.kind === "decode") {
    if (!Number.isSafeInteger(data.generation) || data.generation < 0 || data.generation > U32_MAX) {
      throw invalid("InvalidValue", "decode generation is not a u32");
    }
    request.generation = data.generation;
    request.frame = frameIndexOf(data);
    for (const name of ["study", "series", "instance"]) {
      if (typeof data[name] !== "string") {
        throw invalid("InvalidValue", `decode ${name} is not a string`);
      }
    }
    request.study = data.study;
    request.series = data.series;
    request.instance = data.instance;
  } else if (data.kind === "facts") {
    request.frame = frameIndexOf(data);
  } else if (data.kind === "release") {
    if (!Number.isSafeInteger(data.generation) || data.generation < 0 || data.generation > U32_MAX) {
      throw invalid("InvalidValue", "release generation is not a u32");
    }
    request.generation = data.generation;
  } else if (data.kind === "checks-part10") {
    if (!(data.body instanceof ArrayBuffer) || data.body.byteLength === 0) {
      throw invalid("InvalidValue", "checks body is not a nonempty ArrayBuffer");
    }
    if (data.body.byteLength > MAX_STAGED_BYTES) throw "too-large";
    request.body = data.body;
  } else if (data.kind === "metadata" || data.kind === "checks-staged" || data.kind === "capture-provenance") {
    if (data.kind === "metadata") {
      if (!Number.isSafeInteger(data.requestToken) || data.requestToken < 0) {
        throw invalid("InvalidValue", "metadata requestToken is not a request token");
      }
      request.requestToken = data.requestToken;
      // The page's remote token, echoed untouched and never read here.
      request.generation = data.generation;
    }
    if (!Number.isSafeInteger(data.decodeGeneration) || data.decodeGeneration < 0 || data.decodeGeneration > U32_MAX) {
      throw invalid("InvalidValue", `${data.kind} decodeGeneration is not a u32`);
    }
    for (const name of ["study", "series", "instance"]) {
      if (typeof data[name] !== "string") {
        throw invalid("InvalidValue", `${data.kind} ${name} is not a string`);
      }
    }
    request.decodeGeneration = data.decodeGeneration;
    if (data.kind === "capture-provenance") request.frame = frameIndexOf(data);
    request.study = data.study;
    request.series = data.series;
    request.instance = data.instance;
  }
  return request;
}

/**
 * Parse and validate the copied 76-byte record into a plain facts object.
 *
 * The buffer is the copy `exportDecodedFrame` made, so the `DataView` here
 * is built over an owned ArrayBuffer, never over linear memory. The
 * validation is the publish gate: kind, dimensions, frame count, sample
 * length and every enum code are checked before anything is published. A
 * failure refuses `attribute` and publishes nothing.
 */
function parseFactsRecord(record) {
  if (record.byteLength !== FACTS_RECORD_BYTES) {
    throw "attribute";
  }
  const view = new DataView(record);
  const kind = view.getUint32(OFFSET_KIND, true);
  const columns = view.getUint32(OFFSET_COLUMNS, true);
  const rows = view.getUint32(OFFSET_ROWS, true);
  const frames = view.getUint32(OFFSET_FRAMES, true);
  const sampleLen = view.getUint32(OFFSET_SAMPLE_LEN, true);
  const windowCenter = view.getFloat32(OFFSET_WINDOW_CENTER, true);
  const windowWidth = view.getFloat32(OFFSET_WINDOW_WIDTH, true);
  const windowFn = view.getUint32(OFFSET_WINDOW_FN, true);
  const invert = view.getUint32(OFFSET_INVERT, true);
  const windowSource = view.getUint32(OFFSET_WINDOW_SOURCE, true);
  const windowIndex = view.getUint32(OFFSET_WINDOW_INDEX, true);
  const icc = view.getUint32(OFFSET_ICC, true);
  const iccKind = view.getUint32(OFFSET_ICC_KIND, true);
  // The two u64 fields sit at 52 and 60, which are not 8-aligned. A
  // DataView reads them unaligned and they stay BigInt.
  const content = view.getBigUint64(OFFSET_CONTENT, true);
  const series = view.getBigUint64(OFFSET_SERIES, true);
  const parseCount = view.getUint32(OFFSET_PARSE_COUNT, true);
  const presentationCode = view.getUint32(OFFSET_RESERVED, true);

  const pixels = columns * rows;
  const bytesPerSample = kind === 0 ? 4 : 12;
  if (
    (kind !== 0 && kind !== 1) ||
    columns === 0 ||
    rows === 0 ||
    frames === 0 ||
    // A sample length above the u32 range implies more pixels than the
    // u32 columns and rows can name within one slot, so the bound is
    // checked before the product is trusted.
    pixels > 0x1_0000_0000 ||
    sampleLen !== pixels * bytesPerSample ||
    !Number.isFinite(windowCenter) ||
    !Number.isFinite(windowWidth) ||
    windowFn > WINDOW_FN_MAX ||
    invert > 1 ||
    // 2 is the image's own window refused, the local route's window refusal
    // with the no-window disposition. The samples still transfer and the
    // page applies a request window to them, so the code is admitted.
    // F-300. 3 is the range window, a computed LINEAR_EXACT window over
    // the frame's post-modality extremes, admitted and drawn like any
    // record window. 5 is a VOI LUT Sequence item governing stage 2, a
    // record with no window whose table travels on the frame message.
    // 4 is F-303's percentile window, which these workers never turn on,
    // and stays refused here.
    (windowSource > 3 && windowSource !== 5) ||
    (windowSource === 5 && (windowCenter !== 0 || windowWidth !== 0)) ||
    icc > 2 ||
    (icc === 2 ? iccKind < ICC_KIND_MIN || iccKind > ICC_KIND_MAX : iccKind !== 0) ||
    parseCount === 0 ||
    presentationCode >= PRESENTATION_TOKENS.length
  ) {
    throw "attribute";
  }
  return {
    kind,
    columns,
    rows,
    frames,
    sampleLen,
    windowCenter,
    windowWidth,
    windowFn,
    windowSource,
    windowIndex,
    invert,
    icc,
    iccKind,
    content,
    series,
    parseCount,
    presentation: PRESENTATION_TOKENS[presentationCode],
  };
}

function replyStatus(request) {
  const reply = {
    kind: "status",
    id: request.id,
    ok: true,
    staged,
    poisoned,
    generation,
  };
  if (staged) {
    reply.frames = lastFrames;
    reply.presets = stagePresets;
    reply.sourceKind = sourceKind;
  }
  post(reply);
}

/**
 * The release reply. It is the successful `status` shape with the release
 * outcome added. A release always retires the staged state before it
 * replies, so `staged` is false and `frames` is absent in both outcomes,
 * and the generation is the retained one, never bumped by a release.
 */
function replyRelease(request, released) {
  post({
    kind: "status",
    id: request.id,
    ok: true,
    released,
    staged,
    poisoned,
    generation,
  });
}

/**
 * The refusal reply. `id` is omitted when the message was too malformed to
 * carry one, so the page still learns of the refusal without a false
 * correlation. A poisoned worker is silent here, because the trap reply
 * already reported it.
 */
function replyRefusal(id, error, kind) {
  if (poisoned || error instanceof TrapSignal) {
    return;
  }
  let code = "decode";
  const checksBudget = error === "report-budget" && (kind === "checks-part10" || kind === "checks-staged");
  if (typeof error === "string" && (checksBudget || REMOTE_ERROR_CODES.has(error) || WAVEFORM_ERROR_CODES.has(error) || error === "waveform-none")) {
    code = error;
  } else if (error instanceof errorModule.OcelliError) {
    code = error.code;
  }
  const reply = { kind: "status", ok: false, code };
  if (id !== null) {
    reply.id = id;
  }
  post(reply);
}

/** Strict scalar companion. No source parsing or camera arithmetic. */
function validateAspect(aspect, frame) {
  const keys = ["rowStep", "columnStep", "source", "status", "sourceFrame", "duplicates"];
  if (aspect === null || typeof aspect !== "object" || Array.isArray(aspect)
    || Object.keys(aspect).length !== keys.length || !keys.every(key => Object.hasOwn(aspect, key))
    || !Number.isFinite(aspect.rowStep) || aspect.rowStep <= 0
    || !Number.isFinite(aspect.columnStep) || aspect.columnStep <= 0
    || !Number.isInteger(aspect.source) || aspect.source < 0 || aspect.source > 4
    || !Number.isInteger(aspect.status) || aspect.status < 0 || aspect.status > 3
    || !Number.isInteger(aspect.duplicates) || aspect.duplicates < 0 || aspect.duplicates > 7
    || !Number.isInteger(aspect.sourceFrame) || aspect.sourceFrame < 0 || aspect.sourceFrame > 0xffffffff
    || aspect.sourceFrame !== (aspect.source === 2 ? frame : 0)
    || (aspect.source === 4) !== (aspect.status === 3)
    || (aspect.status !== 0 && (aspect.rowStep !== 1 || aspect.columnStep !== 1))) throw "attribute";
  return { rowStep: aspect.rowStep, columnStep: aspect.columnStep, source: aspect.source,
    status: aspect.status, sourceFrame: aspect.sourceFrame, duplicates: aspect.duplicates };
}

/** Read the fixed native32 record after all exports, using current memory. */
function readDisplayAspect(frame) {
  for (const name of ["display_aspect_staged", "display_aspect_ptr"]) {
    if (!Object.hasOwn(glue, name) || typeof glue[name] !== "function") {
      throw invalid("ExportUnavailable", "decode module lacks private display aspect exports");
    }
  }
  const len = guarded("display_aspect_staged")(frame);
  if (len !== 32) throw "attribute";
  const ptr = guarded("display_aspect_ptr")();
  if (typeof bulkModule.readDisplayAspectRecord !== "function") {
    throw invalid("ExportUnavailable", "bulk leaf lacks private aspect reader");
  }
  let aspect;
  try { aspect = bulkModule.readDisplayAspectRecord(memoryHolder, ptr, len); }
  catch { throw "attribute"; }
  return validateAspect(aspect, frame);
}

/** Parse only the private native catalogue's closed, bounded row schema. */
function parseStagePresets(raw) {
  const refuse = () => invalid("InvalidValue", "staged preset catalogue is invalid");
  if (typeof raw !== "string" || raw.length > 1024
    || new TextEncoder().encode(raw).byteLength > 1024) throw refuse();
  let parsed;
  try { parsed = JSON.parse(raw); } catch { throw refuse(); }
  if (!Array.isArray(parsed) || parsed.length > 3) throw refuse();
  const labels = { soft_tissue: "Soft tissue", lung: "Lung", bone: "Bone" };
  const seen = new Set();
  const rows = [];
  for (const row of parsed) {
    if (row === null || typeof row !== "object" || Array.isArray(row)
      || Object.keys(row).length !== 5
      || !["id", "label", "center", "width", "function"].every(key => Object.hasOwn(row, key))
      || typeof row.id !== "string" || !Object.hasOwn(labels, row.id) || seen.has(row.id)
      || row.label !== labels[row.id] || row.function !== "linear"
      || typeof row.center !== "number" || !Number.isFinite(row.center) || !Number.isFinite(Math.fround(row.center))
      || typeof row.width !== "number" || !Number.isFinite(row.width) || row.width < 1 || !Number.isFinite(Math.fround(row.width))) throw refuse();
    seen.add(row.id);
    rows.push({ id: row.id, label: row.label, center: row.center, width: row.width, function: row.function });
  }
  return rows;
}

function waveformCall(owner, name, ...args) {
  if (owner.poisoned) throw invalid("CoreLoadFailed", "the waveform module stopped");
  try {
    const operation = owner.namespace[name];
    if (typeof operation !== "function") {
      throw invalid("ExportUnavailable", "the waveform module lacks the requested export");
    }
    return operation(...args);
  } catch (error) {
    if (error instanceof WebAssembly.RuntimeError) {
      owner.poisoned = true;
      waveformModule = null;
      waveformRestart++;
      throw invalid("CoreLoadFailed", "the waveform module stopped");
    }
    throw error;
  }
}

function retireWaveform() {
  const stage = waveformStage;
  if (stage === null) return false;
  if (!stage.owner.poisoned && waveformCall(stage.owner, "release_waveform") !== 1) {
    throw invalid("ExportUnavailable", "the waveform module did not confirm the record's retirement");
  }
  waveformStage = null;
  return true;
}

async function prepareWaveform(request) {
  if (waveformModule === null) {
    const url = waveformRestart === 0 ? WAVEFORM_GLUE_URL : WAVEFORM_GLUE_URL + "#" + waveformRestart;
    try {
      const namespace = await import(/* @vite-ignore */ url);
      const instance = await namespace.default();
      namespace.install_panic_hook();
      waveformModule = { namespace, instance, poisoned: false };
    } catch {
      waveformRestart++;
      throw invalid("CoreLoadFailed", "the waveform module could not start");
    }
  }
  const owner = waveformModule;
  if (!waveformCall(owner, "waveform_start")) throw "waveform-record";
  let committed = false;
  try {
    if (typeof glue.waveform_project_staged !== "function") {
      throw invalid("ExportUnavailable", "the decode module lacks the staged waveform projection");
    }
    const { study, series, instance } = request;
    const proof = guarded("waveform_project_staged")(study, series, instance, (kind, tag, pointer, length) => {
      if (!Number.isSafeInteger(length) || length < 0 || length > 64 * 1024 ||
        !Number.isSafeInteger(pointer) || pointer < 0 || pointer + length > memoryHolder.memory.buffer.byteLength) {
        throw "waveform-record";
      }
      const bytes = new Uint8Array(memoryHolder.memory.buffer, pointer, length);
      return waveformCall(owner, "waveform_feed", kind, tag, bytes);
    });
    if (proof !== 2 && proof !== 3) throw "waveform-record";
    const length = waveformCall(owner, "waveform_finish", proof >>> 1, (proof & 1) === 1);
    if (!Number.isSafeInteger(length) || length <= 0 || length > MAX_STAGED_BYTES) throw "waveform-record";
    waveformStage = { owner, length, study, series, instance };
    committed = true;
  } finally {
    if (!committed && !owner.poisoned) waveformCall(owner, "release_waveform");
  }
}

function clearStageMetadata() {
  sourceKind = null;
  waveformTransferred = false;
  stagePresets = [];
  lastFrames = 0;
  currentSeriesId = 0;
  currentInstanceId = 0;
  factsCache.clear();
}

/**
 * Stage one body, or bind the port on a port-only bootstrap.
 *
 * The body is the only input copy and `holdSessionBytes` is the only write
 * into the decode slot. A stage against a staged instance is the
 * legitimate replacement: `release_body` drops the old body, boundary,
 * parse and kept facts first. The parse runs once, inside `stage_body`.
 */
async function runStage(request) {
  // Refuse before port binding, catalogue retirement, native cleanup or load.
  if (request.body !== undefined && generation >= U32_MAX) {
    throw invalid("InvalidValue", "the decode source generation is exhausted");
  }
  let boundHere = false;
  if (request.port !== undefined) {
    if (boundPort !== null) {
      throw invalid("InvalidOptions", "decode worker already holds its section 24 port");
    }
    boundPort = request.port;
    boundHere = true;
  }
  if (request.body === undefined) {
    if (boundHere) {
      replyStatus(request);
      return;
    }
    throw invalid("InvalidOptions", "stage carries neither a section 24 port nor a body");
  }
  // A new body attempt retires the old catalogue even if staging fails.
  stagePresets = [];
  await ensureInstance();
  if (nativeOwned) {
    if (guarded("release_body")() !== 1) {
      throw invalid("ExportUnavailable", "release_body did not confirm the replaced body's retirement");
    }
    staged = false;
    nativeOwned = false;
    ticket = 0;
  }
  clearStageMetadata();
  retireWaveform();
  const held = bulkModule.holdSessionBytes(bulkAdapter, new Uint8Array(request.body), ticket);
  if (held === 0) {
    throw invalid("AllocationRefused", "the decode slot refused the staged body");
  }
  ticket = held;
  let frames;
  try {
    frames = guarded("stage_body")(
      held, request.body.byteLength, request.boundary,
      request.study, request.series, request.instance,
    );
  } catch (error) {
    // These native reader/writer codes guarantee no body or source remains.
    // A foreign failure retains the ordinary outstanding ticket policy.
    if (!poisoned && typeof error === "string" && WAVEFORM_ERROR_CODES.has(error)) {
      staged = false; nativeOwned = false; ticket = 0; clearStageMetadata();
    }
    throw error;
  }
  nativeOwned = true;
  let presets, kind;
  try {
    if (!Object.hasOwn(glue, "stage_kind") || typeof glue.stage_kind !== "function") {
      throw invalid("ExportUnavailable", "decode module lacks native stage kind");
    }
    kind = guarded("stage_kind")();
    if (kind !== 0 && kind !== 1) throw invalid("InvalidValue", "native stage kind is invalid");
    if (kind === 1) {
      ticket = 0;
      if (frames !== 1) throw invalid("InvalidValue", "a waveform stage holds one record");
    }
    if (!Object.hasOwn(glue, "stage_presets_json") || typeof glue.stage_presets_json !== "function") {
      throw invalid("ExportUnavailable", "decode module does not export the staged preset catalogue");
    }
    presets = parseStagePresets(guarded("stage_presets_json")());
    if (kind === 1) {
      if (presets.length !== 0) throw invalid("InvalidValue", "a waveform stage has no image presets");
      await prepareWaveform(request);
    }
  } catch (error) {
    staged = false; clearStageMetadata();
    if (!poisoned && guarded("release_body")() === 1) { ticket = 0; nativeOwned = false; }
    throw error;
  }
  staged = true;
  lastFrames = frames;
  sourceKind = kind;
  stagePresets = presets;
  generation += 1;
  instanceCounter += 1;
  currentInstanceId = instanceCounter;
  if (!seriesIds.has(request.series)) {
    seriesIds.set(request.series, seriesIds.size + 1);
  }
  currentSeriesId = seriesIds.get(request.series);
  // The test-only arming point of AC25. The production decode build does
  // not export panic_probe_trigger, the panic-probe build does, and the
  // call happens after stage_body succeeds, on the instance that now holds
  // the staged body. A trap here poisons the worker before any ok reply.
  // The page's one-shot arming flag states its decision on the armed page:
  // the flag's first use sends true, and after it is consumed every later
  // stage of the respawned pair sends false, which is what lets the
  // recovery display run the same served module without trapping. Every
  // production and shimmed message omits the field, which keeps the
  // export-presence arming the S48 suites shim.
  if (request.testTrap !== false &&
    Object.hasOwn(glue, "panic_probe_trigger") && typeof glue.panic_probe_trigger === "function") {
    guarded("panic_probe_trigger")();
  }
  replyStatus(request);
}

/**
 * Retire the staged source on a matching release, or answer a true no-op.
 *
 * The captured generation must equal the worker's current generation
 * before anything is called or mutated, so a late release for a replaced
 * source is refused `InvalidValue` and the newer source keeps its staged
 * body, cached facts and status. Matching ownership is an active stage or
 * an outstanding slot ticket, which a failed `stage_body` leaves allocated
 * behind `staged false`. Only a native return of 1 confirms the drop: a 0
 * can also mean the export's native borrow was unavailable, so nothing is
 * cleared and the refusal leaves ownership in place for a retry. After a
 * confirmed retirement the wasm instance, port, identity counters and maps
 * and the generation all stay alive.
 */
async function runRelease(request) {
  if (request.generation !== generation) {
    throw invalid("InvalidValue", "release generation is not the worker's current source generation");
  }
  if (!nativeOwned && ticket === 0) {
    replyRelease(request, retireWaveform());
    return;
  }
  const confirmed = guarded("release_body")();
  if (confirmed !== 1) {
    throw invalid("ExportUnavailable", "release_body did not confirm the staged body's retirement");
  }
  staged = false;
  nativeOwned = false;
  ticket = 0;
  clearStageMetadata();
  retireWaveform();
  replyRelease(request, true);
}

/**
 * Decode one named frame and publish the section 24 handoff.
 *
 * The instance receives the frame index and the identity triple and
 * nothing else. The samples, the facts record and, when the frame carries
 * one, the presentation mask's wire are copied out through
 * the landed `exportDecodedFrame`, the record is parsed and validated
 * before anything is published, and each buffer travels exactly once, on
 * the bound port: the mask as its own field on the frame message, omitted
 * whole when its length is 0, and the record inside the facts message.
 */
async function runDecode(request) {
  if (request.generation !== generation) {
    throw invalid("InvalidValue", "decode does not own the current source generation");
  }
  if (!staged) {
    // The native decode route's own answer for a request against no
    // staged instance is wrong-uid, so the worker answers the same name
    // without touching the instance.
    throw "wrong-uid";
  }
  if (boundPort === null) {
    throw invalid("ExportUnavailable", "decode has no section 24 port to publish on");
  }
  if (sourceKind === 1) {
    if (request.frame !== 0) throw "frame";
    if (waveformStage === null) throw "waveform-none";
    const { owner, length, study, series, instance } = waveformStage;
    if (study !== request.study || series !== request.series || instance !== request.instance) throw "wrong-uid";
    if (waveformTransferred) { replyStatus(request); return; }
    const pointer = waveformCall(owner, "waveform_ptr");
    const end = pointer + length;
    if (!Number.isSafeInteger(pointer) || pointer <= 0 || pointer > U32_MAX
      || !Number.isSafeInteger(end) || end > owner.instance.memory.buffer.byteLength) throw "waveform-record";
    const buffer = bulkModule.exportDecodedFrame(owner.instance, pointer, length);
    postPort({ kind: "waveform", id: request.id, frame: 0, decodeGeneration: generation, buffer }, [buffer]);
    waveformTransferred = true;
    return;
  }
  const sampleLen = guarded("decode_staged")(
    request.frame,
    request.study,
    request.series,
    request.instance,
  );
  const samplePtr = guarded("sample_ptr")();
  const samples = bulkModule.exportDecodedFrame(memoryHolder, samplePtr, sampleLen);
  const factsPtr = guarded("facts_ptr")();
  const record = bulkModule.exportDecodedFrame(memoryHolder, factsPtr, FACTS_RECORD_BYTES);
  const facts = parseFactsRecord(record);
  // Only the decoder sees stored values. An older module cannot
  // certify that the render side can safely filter modality samples.
  if (Object.hasOwn(glue, "filter_without_padding") && typeof glue.filter_without_padding === "function") {
    facts.filterWithoutPadding = guarded("filter_without_padding")();
  }
  if (facts.sampleLen !== sampleLen) {
    throw "attribute";
  }
  // F-247. The frame's own presentation mask, written by `decode_staged`
  // into the wire buffer reserved at the first masked decode of the
  // staged instance, never at the stage itself. The length is 0 when the
  // frame has no mask, so an unmasked frame copies nothing and the frame
  // message omits the field whole. The buffer is the same
  // `exportDecodedFrame` copy the samples and the record use, and it
  // travels as its own field on the frame message, never inside facts.
  const maskPtr = guarded("mask_ptr")();
  const maskLen = guarded("mask_len")();
  let mask = null;
  if (maskLen > 0) {
    const maskEnd = maskPtr + maskLen;
    if (!Number.isSafeInteger(maskPtr) || maskPtr <= 0 || maskPtr > U32_MAX
      || !Number.isSafeInteger(maskEnd) || maskEnd > memoryHolder.memory.buffer.byteLength) {
      throw "attribute";
    }
    mask = bulkModule.exportDecodedFrame(memoryHolder, maskPtr, maskLen);
  }
  // F-300. A frame whose record names a VOI LUT Sequence item (window
  // source 5) carries the item's wire, written by `decode_staged` into the
  // buffer reserved at the first decode that carries one. Its length is 0
  // for every other frame. The wire travels as its own field on the frame
  // message, the mask's rule, and the render worker installs it after the
  // commit. A code 5 record with no wire, or a wire beside any other
  // record, is refused `voi-lut`, so the page never draws an item's frame
  // without its table.
  const voiLutPtr = guarded("voi_lut_ptr")();
  const voiLutLen = guarded("voi_lut_len")();
  let voiLut = null;
  if ((voiLutLen > 0) !== (facts.windowSource === 5)) {
    throw "voi-lut";
  }
  if (voiLutLen > 0) {
    const voiLutEnd = voiLutPtr + voiLutLen;
    if (!Number.isSafeInteger(voiLutPtr) || voiLutPtr <= 0 || voiLutPtr > U32_MAX
      || !Number.isSafeInteger(voiLutEnd) || voiLutEnd > memoryHolder.memory.buffer.byteLength) {
      throw "attribute";
    }
    voiLut = bulkModule.exportDecodedFrame(memoryHolder, voiLutPtr, voiLutLen);
  }
  const aspect = readDisplayAspect(request.frame);
  factsCache.set(request.frame, { facts, aspect });
  nextFrameId += 1;
  const handoff = bulkModule.transferredFrameMessage(nextFrameId, samples, {
    series: currentSeriesId,
    instance: currentInstanceId,
    frame: request.frame,
    bytes: facts.sampleLen,
  });
  if (mask !== null) {
    handoff.message.mask = mask;
    handoff.transfer.push(mask);
  }
  if (voiLut !== null) {
    handoff.message.voiLut = voiLut;
    handoff.transfer.push(voiLut);
  }
  postPort(handoff.message, handoff.transfer);
  const factsMessage = {
    kind: "facts",
    id: request.id,
    frame: request.frame,
    facts,
    aspect,
    generation,
  };
  postPort(factsMessage);
  post(factsMessage);
}

/**
 * Answer a facts request from the kept table. No decode, no export, no
 * samples: this is how a resident hit publishes its stored record.
 */
async function replyFacts(request) {
  if (!staged) {
    throw "wrong-uid";
  }
  const kept = factsCache.get(request.frame);
  if (kept === undefined) {
    throw "frame";
  }
  post({ kind: "facts", id: request.id, frame: request.frame, facts: kept.facts, aspect: kept.aspect, generation });
}

/** Project only the explicitly requested identity from the current stage. */
function runCaptureProvenance(request) {
  if (request.decodeGeneration !== generation) {
    throw invalid("InvalidValue", "capture does not own the current source generation");
  }
  if (!staged) throw "not-staged";
  const json = guarded("capture_provenance")(request.study, request.series, request.instance, request.frame);
  if (typeof json !== "string" || json.length === 0 || json.length > 4096) throw "attribute";
  let provenance;
  try { provenance = JSON.parse(json); }
  catch { throw "attribute"; }
  const source = provenance?.sources?.[0];
  if (provenance?.sourceStudy !== request.study || !Array.isArray(provenance.sources) || provenance.sources.length !== 1 ||
      source?.series !== request.series || source.instance !== request.instance ||
      (source.referencedFrame !== undefined && source.referencedFrame !== request.frame + 1)) {
    throw "wrong-uid";
  }
  post({ kind: "captureProvenance", id: request.id, decodeGeneration: generation,
    frame: request.frame, provenance });
}

/**
 * F-249. Answer one Headers sheet request from the staged instance's kept
 * parse.
 *
 * The decode generation is checked before any native call and an unstaged worker
 * refuses `not-staged` without one. The native walk checks the triple and
 * holds the row JSON. The JSON is copied out through the landed
 * `exportDecodedFrame` and decoded from that copy, and `release_metadata`
 * frees the native buffer after the copy, also when the copy or the bounds
 * check fails, unless the walk trapped, after which no export runs. The
 * parse count is read after the walk, from the live facts record the walk
 * refreshed. No row value is logged or carried by a refusal.
 */
async function runMetadata(request) {
  if (request.decodeGeneration !== generation) {
    throw invalid("InvalidValue", "metadata does not own the current source generation");
  }
  if (!staged) {
    throw "not-staged";
  }
  for (const name of ["metadata", "metadata_ptr", "release_metadata"]) {
    if (!Object.hasOwn(glue, name) || typeof glue[name] !== "function") {
      throw invalid("ExportUnavailable", "decode module lacks the metadata exports");
    }
  }
  const length = guarded("metadata")(request.study, request.series, request.instance);
  let rows;
  try {
    if (!Number.isSafeInteger(length) || length <= 0 || length > U32_MAX) throw "attribute";
    const pointer = guarded("metadata_ptr")();
    const end = pointer + length;
    if (!Number.isSafeInteger(pointer) || pointer <= 0 || pointer > U32_MAX
      || !Number.isSafeInteger(end) || end > memoryHolder.memory.buffer.byteLength) throw "attribute";
    const copy = bulkModule.exportDecodedFrame(memoryHolder, pointer, length);
    try { rows = new TextDecoder("utf-8", { fatal: true }).decode(copy); }
    catch { throw "attribute"; }
  } finally {
    if (!poisoned) guarded("release_metadata")();
  }
  const factsPtr = guarded("facts_ptr")();
  if (!Number.isSafeInteger(factsPtr) || factsPtr <= 0
    || factsPtr + FACTS_RECORD_BYTES > memoryHolder.memory.buffer.byteLength) throw "attribute";
  const record = bulkModule.exportDecodedFrame(memoryHolder, factsPtr, FACTS_RECORD_BYTES);
  const parseCount = new DataView(record).getUint32(OFFSET_PARSE_COUNT, true);
  if (parseCount === 0) throw "attribute";
  post({
    kind: "metadata",
    id: request.id,
    requestToken: request.requestToken,
    generation: request.generation,
    decodeGeneration: generation,
    study: request.study,
    series: request.series,
    instance: request.instance,
    parseCount,
    rows,
  });
}

// The report has a separate linear memory and panic lifetime. A fault there
// must not retire the ordinary decode instance or its accepted source.
let checksInstance = null;
let checksRestart = 0;

async function checksOwner() {
  if (checksInstance !== null) return checksInstance;
  const url = checksRestart === 0 ? CHECKS_GLUE_URL : CHECKS_GLUE_URL + "#" + checksRestart;
  try {
    const namespace = await import(/* @vite-ignore */ url);
    const instance = await namespace.default();
    namespace.install_panic_hook();
    checksInstance = { namespace, instance, poisoned: false };
    return checksInstance;
  } catch {
    checksRestart++;
    throw invalid("CoreLoadFailed", "the checks module could not start");
  }
}

function checksCall(owner, name, ...args) {
  try {
    const operation = owner.namespace[name];
    if (typeof operation !== "function") {
      throw invalid("ExportUnavailable", "the checks module lacks the requested export");
    }
    return operation(...args);
  } catch (error) {
    if (error instanceof WebAssembly.RuntimeError) {
      owner.poisoned = true;
      checksInstance = null;
      checksRestart++;
      throw invalid("CoreLoadFailed", "the checks module stopped");
    }
    throw error;
  }
}

/** Run one quiet report job and free its native owner before replying. */
async function runChecks(request) {
  const local = request.kind === "checks-part10";
  if (local) {
    if (boundPort !== null || staged || nativeOwned || ticket !== 0 || waveformStage !== null) throw "staged";
  } else {
    if (request.decodeGeneration !== generation) {
      throw invalid("InvalidValue", "checks do not own the current source generation");
    }
    if (!staged) throw "not-staged";
    if (sourceKind !== 0) throw "not-image";
  }
  const { readConformanceReport } = await import(/* @vite-ignore */ CONFORMANCE_URL);
  const owner = await checksOwner();
  let report;
  let workHeld = false;
  let resultHeld = false;
  let released = true;
  try {
    let length;
    if (local) {
      const size = request.body.byteLength;
      if (size > MAX_STAGED_BYTES) throw "too-large";
      const ptr = checksCall(owner, "checks_alloc", size);
      if (ptr === 0) throw invalid("AllocationRefused", "the checks slot refused the body");
      workHeld = true;
      const held = checksCall(owner, "checks_ticket");
      new Uint8Array(owner.instance.memory.buffer, ptr, size).set(new Uint8Array(request.body));
      length = checksCall(owner, "checks_part10", held, size);
    } else {
      if (!checksCall(owner, "checks_start")) throw "staged";
      workHeld = true;
      const project = glue?.checks_project_staged;
      if (typeof project !== "function") {
        throw invalid("ExportUnavailable", "the decode module lacks staged checks observations");
      }
      guarded("checks_project_staged")(request.study, request.series, request.instance, (kind, ptr, len) => {
        // This borrowed view is never kept across callbacks. The accept
        // call copies only this fragment into the independent module.
        if (!(Number.isInteger(kind) && kind >= 0 && kind <= 2 &&
          ptr > 0 && len > 0 && len <= 64 * 1024 &&
          ptr + len <= memoryHolder.memory.buffer.byteLength)) throw "attribute";
        const packet = new Uint8Array(memoryHolder.memory.buffer, ptr, len);
        return checksCall(owner, "checks_observe", kind, packet);
      });
      length = checksCall(owner, "checks_finish");
    }
    resultHeld = true;
    if (!Number.isSafeInteger(length) || length <= 0) throw "attribute";
    if (length > MAX_CHECK_BYTES) throw "report-budget";
    const pointer = checksCall(owner, "checks_ptr");
    const end = pointer + length;
    if (!Number.isSafeInteger(pointer) || pointer <= 0 || pointer > U32_MAX
      || !Number.isSafeInteger(end) || end > owner.instance.memory.buffer.byteLength) throw "attribute";
    const copy = bulkModule.exportDecodedFrame(owner.instance, pointer, length);
    try { report = new TextDecoder("utf-8", { fatal: true }).decode(copy); }
    catch { throw "attribute"; }
    const checked = readConformanceReport(report);
    if (!checked.ok) throw "attribute";
    if (checked.report.findings.length > MAX_CHECK_FINDINGS) throw "report-budget";
  } finally {
    if (workHeld && !owner.poisoned) released = checksCall(owner, "release_checks") === 1;
  }
  if (resultHeld && !released) {
    throw invalid("ExportUnavailable", "the checks module did not release its report");
  }
  const { kind, id, decodeGeneration, study, series, instance } = request;
  post(local ? { kind, id, report } : { kind, id, decodeGeneration, study, series, instance, report });
}

/**
 * The correlation id a partially valid message still carried, or null.
 *
 * A message whose kind or fields fail validation can still name its request,
 * so the refusal stays correlatable whenever the id itself is well formed.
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

async function dispatch(data) {
  if (poisoned) {
    post({ kind: "trap", code: lastTrapCode });
    return;
  }
  let request = null;
  try {
    request = validateRequest(data);
    if (request.kind === "status") {
      replyStatus(request);
    } else if (request.kind === "stage") {
      await runStage(request);
    } else if (request.kind === "decode") {
      await runDecode(request);
    } else if (request.kind === "release") {
      await runRelease(request);
    } else if (request.kind === "metadata") {
      await runMetadata(request);
    } else if (request.kind === "capture-provenance") {
      runCaptureProvenance(request);
    } else if (request.kind === "checks-part10" || request.kind === "checks-staged") {
      await runChecks(request);
    } else {
      await replyFacts(request);
    }
  } catch (error) {
    replyRefusal(request === null ? correlationIdOf(data) : request.id, error, request?.kind);
  }
}

// Definitions and leaf modules are ready. Release the queued first messages
// into the same FIFO used for every later request.
startDispatch();
