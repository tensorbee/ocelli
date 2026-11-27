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
 *   stage     { kind, id, viewport, generation, canvas?, width?, height?, dpr? }
 *   bytes     { kind, id, series, instance, stack, body, raw, boundary? }
 *   construct { kind, id, generation, series, viewport }
 *   plane     { kind, id, generation, residency, viewport, mode, index,
 *               horizontal, vertical }
 *   window    { kind, id, generation, residency, viewport, centre, width,
 *               invert, windowFn }
 *   resize    { kind, id, generation, viewport, width, height, dpr }
 *   probe     { kind, id, generation, residency, viewport, column, row }
 *   release   { kind, id, generation, series, viewport }
 *
 * `stage` with a `canvas` is the bind: the cell's dedicated canvas element,
 * transferred once, bound through `attachVolumeCanvas`, which resolves the
 * tier and answers 1 for a GPU surface and 0 for tier C. The lazy wasm
 * instance loads on the first bind. A stage without a canvas is the
 * replacement marker for a bound cell: it carries the page's new
 * `generation` for the cell and nothing else changes. A canvas binds once
 * per spawn, so a bind for a cell that already holds one is refused, and a
 * spawn is the page's replacement path, the trap recovery.
 *
 * `generation` is the page's per-cell token. The page bumps it whenever it
 * re-stages the cell, across a trap respawn and on a series replace, and
 * every viewport-bearing message carries the value it captured when it was
 * prepared. The worker checks it against the cell's stored value before
 * anything is applied and refuses a mismatch `InvalidValue`, and every
 * success reply echoes the cell's current generation, so a reply from a
 * generation the page has left behind is discarded before use.
 *
 * `bytes` carries one instance's encoded body as an ArrayBuffer with the
 * transfer list `[body]`, its series key, its instance index and its
 * position in the page's stack order, Instance Number, then file name, then
 * frame, the order the lead ruling after slice C2b review pass 2 names.
 * `raw` true is kind 0, raw local file bytes. `raw` false is kind 1, a
 * multipart WADO-RS instance body, which carries its `boundary`. The staging
 * runs through the landed `writeVolumeInstance`, whose ticketed shape
 * allocates, captures the ticket, copies the bytes and commits by ticket,
 * releasing the ticket on any refusal. A later stage of the same index is
 * the legitimate replacement of that slot.
 *
 * `residency` is the residency handle `construct` answered, and every reply
 * about that volume and every ring event carries its id, so a reply for a
 * replaced or evicted residency is discarded before use. A refused probe
 * lands no ring event and names the refusal in its own reply, the lead
 * ruling after slice C2b review pass 1, because a pointer's batched moves
 * would flood the 256-event ring.
 *
 * `plane` carries the mode, 0 acquired, 1 axial, 2 sagittal, 3 coronal, 4
 * oblique, the still index along the resolved axis, and the two oblique
 * angles in degrees. All three numbers travel on every plane message; the
 * modes that do not use one read zero. `window` carries the numeric centre,
 * width, invert flag and VOI LUT Function, wire code 0 LINEAR, 1
 * LINEAR_EXACT, 2 SIGMOID, and updates without a re-reslice.
 *
 * Volume worker to page, always plain data, never an ArrayBuffer and never
 * a transfer list:
 *
 *   status     { kind, id, ok, ... }        the stage, bytes, resize and
 *                                           release replies, each with the
 *                                           fields its kind staged
 *   constructed{ kind, id, ok, series, viewport, residency, generation }
 *   facts      { kind, id, ok, viewport, residency, generation, facts }
 *                                           the plane reply, facts parsed
 *                                           from the fixed 44-byte record
 *   windowed   { kind, id, ok, viewport, residency, generation }
 *   probed     { kind, id, ok, viewport, residency, generation, value?,
 *               patient?, refusal? }        the probe's own reply
 *   refused    { kind, id?, code?, name, residency?, viewport?, generation? }
 *                                           every refusal except a probe's
 *   events     { kind, events }             the drained ring's forwarded
 *                                           events, each carrying its
 *                                           residency id
 *   trap       { kind, code }               a wasm trap, permanently
 *
 * The ring is drained once per frame: the page sends at most one plane
 * request per animation frame, so the drain runs after each dispatched
 * construct, plane, window or release message and on the bounded fallback
 * timer, and no more often. A drained event is forwarded as plain data with
 * its residency id from the payload's first eight bytes, and a refused
 * event carries the refusal code from bytes 8..12 with the name the
 * vocabulary below answers.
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
  stage: ["kind", "id", "viewport", "generation", "canvas", "width", "height", "dpr"],
  bytes: ["kind", "id", "series", "instance", "stack", "body", "raw", "boundary"],
  construct: ["kind", "id", "generation", "series", "viewport"],
  plane: [
    "kind", "id", "generation", "residency", "viewport",
    "mode", "index", "horizontal", "vertical",
  ],
  window: [
    "kind", "id", "generation", "residency", "viewport",
    "centre", "width", "invert", "windowFn",
  ],
  resize: ["kind", "id", "generation", "viewport", "width", "height", "dpr"],
  probe: ["kind", "id", "generation", "residency", "viewport", "column", "row"],
  release: ["kind", "id", "generation", "series", "viewport"],
};

/** The worker's own capacity guard, AC23, the same eight the module's
 * per-cell table holds. The ninth cell refuses before any bind. */
const CAPACITY = 8;

const U32_MAX = 0xffff_ffff;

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

/** The bounded fallback drain period. The timer only drains. */
const RING_TIMER_MS = 250;

/** The volume refusal vocabulary, transcribed from the one table
 * `VolumeRefusal::code` and `VolumeRefusal::name` form in
 * `crates/ocelli-wasm/src/volume.rs`. A refused ring event carries a code
 * at payload bytes 8..12, and the reply names it from here. */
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
/** The fallback ring timer's handle, null while disarmed. */
let ringTimerHandle = null;

function post(message) {
  self.postMessage(message);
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
  disarmRingTimer();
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

/**
 * Drain the ring once and return its parsed events, forwarding them as
 * plain data.
 *
 * The drained bytes are the glue's own return value, read immediately by
 * index into plain numbers and never stored as a view. Each forwarded
 * event carries its residency id from the payload's first eight bytes, and
 * a refused event carries the refusal code from bytes 8..12 with the name
 * the vocabulary below answers. The caller reuses the returned list to
 * name its own refusals, so one message drains once.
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

function armRingTimer() {
  if (ringTimerHandle !== null || poisoned || cells.size === 0) {
    return;
  }
  ringTimerHandle = setTimeout(() => {
    ringTimerHandle = null;
    if (poisoned || cells.size === 0) {
      return;
    }
    try {
      drainRing();
    } catch {
      // A drained timer failure refuses nothing the page asked for. The
      // next message's own drain answers instead.
    }
    armRingTimer();
  }, RING_TIMER_MS);
}

function disarmRingTimer() {
  if (ringTimerHandle !== null) {
    clearTimeout(ringTimerHandle);
    ringTimerHandle = null;
  }
}

/** The refusal reply. `id` is omitted when the message was too malformed to
 * carry one. A poisoned worker is silent here, because the trap reply
 * already reported it. A volume refusal names itself, an OcelliError names
 * its own code, and anything else refuses `decode`. */
function replyRefusal(id, error, context = {}) {
  if (poisoned || error instanceof TrapSignal) {
    return;
  }
  const reply = { kind: "refused", ...context };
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

/** The newest refused event in one drain's parsed list naming one
 * viewport, the refusal this message's own drain just read. */
function refusedEventOf(events, viewport, residency) {
  for (let index = events.length - 1; index >= 0; index -= 1) {
    const event = events[index];
    if (event.kind !== "refused" || event.viewport !== viewport) {
      continue;
    }
    if (residency !== 0 && event.residency !== 0 && event.residency !== residency) {
      continue;
    }
    return event;
  }
  return null;
}

/** Read the fixed 44-byte facts record into a plain object. */
function parseFactsRecord(record) {
  if (record.byteLength !== 44) {
    throw invalid("ExportUnavailable", "the facts record is not the fixed 44-byte record");
  }
  const view = new DataView(record.buffer, record.byteOffset, record.byteLength);
  const letter = (offset) => String.fromCharCode(view.getUint8(offset));
  return {
    width: view.getUint32(12, true),
    height: view.getUint32(16, true),
    columnMm: view.getFloat64(20, true),
    rowMm: view.getFloat64(28, true),
    absent: view.getUint32(36, true),
    letters: [letter(40), letter(41), letter(42), letter(43)],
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
      "volume worker message kind is not one of stage, bytes, construct, plane, window, resize, probe, release",
    );
  }
  optionsModule.refuseUnknownOptions("VolumeWorkerMessage", data, keys);
  if (!Number.isSafeInteger(data.id) || data.id < 0) {
    throw invalid("InvalidValue", "volume worker message id is not a correlation id");
  }
  const request = { kind: data.kind, id: data.id };
  if (data.kind === "stage") {
    request.viewport = u32Field(data.viewport, "viewport");
    request.generation = u32Field(data.generation, "generation");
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
    request.series = u32Field(data.series, "series");
    request.instance = u32Field(data.instance, "instance");
    request.stack = u32Field(data.stack, "stack");
    if (!(data.body instanceof ArrayBuffer)) {
      throw invalid("InvalidValue", "bytes body is not an ArrayBuffer");
    }
    if (typeof data.raw !== "boolean") {
      throw invalid("InvalidValue", "bytes raw is not a boolean");
    }
    if (data.raw) {
      if (data.boundary !== undefined) {
        throw invalid("InvalidValue", "raw bytes carry no boundary");
      }
    } else if (typeof data.boundary !== "string" || data.boundary === "") {
      throw invalid("InvalidValue", "multipart bytes carry no boundary");
    }
    request.body = data.body;
    request.raw = data.raw;
    request.boundary = data.boundary;
  } else if (
    data.kind === "construct" || data.kind === "release"
  ) {
    request.generation = u32Field(data.generation, "generation");
    request.series = u32Field(data.series, "series");
    request.viewport = u32Field(data.viewport, "viewport");
  } else if (data.kind === "plane") {
    request.generation = u32Field(data.generation, "generation");
    request.residency = u32Field(data.residency, "residency");
    request.viewport = u32Field(data.viewport, "viewport");
    request.mode = u32Field(data.mode, "mode");
    if (request.mode > 4) {
      throw invalid("InvalidValue", "plane mode is not one of the five");
    }
    request.index = finiteField(data.index, "index");
    request.horizontal = finiteField(data.horizontal, "horizontal");
    request.vertical = finiteField(data.vertical, "vertical");
  } else if (data.kind === "window") {
    request.generation = u32Field(data.generation, "generation");
    request.residency = u32Field(data.residency, "residency");
    request.viewport = u32Field(data.viewport, "viewport");
    request.centre = finiteField(data.centre, "centre");
    request.width = finiteField(data.width, "width");
    request.invert = u32Field(data.invert, "invert");
    request.windowFn = u32Field(data.windowFn, "windowFn");
    if (request.windowFn > 2) {
      throw invalid("InvalidValue", "window function is not one of the three");
    }
  } else if (data.kind === "resize") {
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
  } else if (data.kind === "probe") {
    request.generation = u32Field(data.generation, "generation");
    request.residency = u32Field(data.residency, "residency");
    request.viewport = u32Field(data.viewport, "viewport");
    request.column = u32Field(data.column, "column");
    request.row = u32Field(data.row, "row");
  }
  return request;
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
    );
    cells.set(request.viewport, { generation: request.generation, canvas: request.canvas });
    armRingTimer();
    post({
      kind: "status", id: request.id, ok: true,
      viewport: request.viewport, generation: request.generation, gpu,
    });
    return;
  }
  if (bound === undefined) {
    throw invalid("InvalidOptions", "a replacement stage names no bound cell");
  }
  bound.generation = request.generation;
  post({
    kind: "status", id: request.id, ok: true,
    viewport: request.viewport, generation: request.generation,
  });
}

/** Stage one instance's bytes through the landed `writeVolumeInstance`. */
async function runBytes(request) {
  await ensureInstance();
  bulkModule.writeVolumeInstance(
    volumeExports(),
    new Uint8Array(request.body),
    {
      series: request.series,
      instance: request.instance,
      stack: request.stack,
      kind: request.raw ? 0 : 1,
      boundary: request.boundary,
    },
  );
  post({
    kind: "status", id: request.id, ok: true,
    series: request.series, instance: request.instance, stack: request.stack,
  });
}

/** Construct the staged set of one series for one cell's hold. */
function runConstruct(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const residency = requireExport("volume_construct")(request.series, request.viewport);
  const events = drainRing();
  if (!residency) {
    const event = refusedEventOf(events, request.viewport, 0);
    replyRefusal(request.id, event === null
      ? named("unknown-refusal", "the construct refused without naming itself")
      : { refusalName: event.name }, {
      residency: event?.residency ?? 0,
      viewport: request.viewport,
      generation: cellGeneration(request.viewport),
    });
    return;
  }
  post({
    kind: "constructed", id: request.id, ok: true,
    series: request.series, viewport: request.viewport,
    residency, generation: cellGeneration(request.viewport),
  });
}

/** Draw one plane and answer the facts record. */
function runPlane(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const drawn = requireExport("volume_plane")(
    request.residency, request.viewport, request.mode,
    request.index, request.horizontal, request.vertical,
  );
  const events = drainRing();
  if (!drawn) {
    const event = refusedEventOf(events, request.viewport, request.residency);
    replyRefusal(request.id, event === null
      ? named("unknown-refusal", "the plane refused without naming itself")
      : { refusalName: event.name }, {
      residency: event?.residency ?? request.residency,
      viewport: request.viewport,
      generation: cellGeneration(request.viewport),
    });
    return;
  }
  const record = requireExport("volume_facts")(request.viewport);
  post({
    kind: "facts", id: request.id, ok: true,
    viewport: request.viewport,
    residency: Number(new DataView(record.buffer, record.byteOffset, 8).getBigUint64(0, true)),
    generation: cellGeneration(request.viewport),
    facts: parseFactsRecord(record),
  });
}

/** Set one cell's window without a re-reslice. */
function runWindow(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const updated = requireExport("volume_window")(
    request.residency, request.viewport, request.centre,
    request.width, request.invert, request.windowFn,
  );
  const events = drainRing();
  if (!updated) {
    const event = refusedEventOf(events, request.viewport, request.residency);
    replyRefusal(request.id, event === null
      ? named("unknown-refusal", "the window refused without naming itself")
      : { refusalName: event.name }, {
      residency: event?.residency ?? request.residency,
      viewport: request.viewport,
      generation: cellGeneration(request.viewport),
    });
    return;
  }
  post({
    kind: "windowed", id: request.id, ok: true,
    viewport: request.viewport, residency: request.residency,
    generation: cellGeneration(request.viewport),
  });
}

/** Resize one cell's canvas through the per-tier resize export. */
async function runResize(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const gpu = await guardedAsync(
    "resizeVolumeCanvas",
    request.viewport, cells.get(request.viewport).canvas,
    request.width, request.height, request.dpr,
  ).catch((error) => {
    if (typeof error === "string") {
      throw named(error, "the resize refused by name");
    }
    throw error;
  });
  drainRing();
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
  const record = requireExport("volume_probe")(
    request.residency, request.viewport, request.column, request.row,
  );
  const parsed = parseProbeRecord(record);
  post({
    kind: "probed", id: request.id,
    ok: parsed.refusal === undefined,
    viewport: request.viewport,
    residency: parsed.residency,
    generation: cellGeneration(request.viewport),
    ...(parsed.refusal === undefined
      ? { value: parsed.value, patient: parsed.patient }
      : { refusal: parsed.refusal }),
  });
}

/** Release one viewport's hold on one series' residency. */
function runRelease(request) {
  requireCell(request.viewport);
  checkedGeneration(request.viewport, request.generation);
  const released = requireExport("volume_release")(request.series, request.viewport);
  drainRing();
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
 * residency the request named, so the page can resync after a discard. */
function replyContext(request) {
  if (request === null || request.viewport === undefined) {
    return {};
  }
  const context = { viewport: request.viewport };
  const generation = cellGeneration(request.viewport);
  if (generation !== undefined) {
    context.generation = generation;
  }
  if (request.residency !== undefined) {
    context.residency = request.residency;
  }
  return context;
}

async function dispatch(data) {
  if (poisoned) {
    post({ kind: "trap", code: lastTrapCode });
    return;
  }
  let request = null;
  try {
    request = validateRequest(data);
    if (request.kind === "stage") {
      await runStage(request);
    } else if (request.kind === "bytes") {
      await runBytes(request);
    } else if (request.kind === "construct") {
      runConstruct(request);
    } else if (request.kind === "plane") {
      runPlane(request);
    } else if (request.kind === "window") {
      runWindow(request);
    } else if (request.kind === "resize") {
      await runResize(request);
    } else if (request.kind === "probe") {
      runProbe(request);
    } else {
      await runRelease(request);
    }
  } catch (error) {
    replyRefusal(
      request === null ? correlationIdOf(data) : request.id,
      error,
      replyContext(request),
    );
  }
}

// Definitions and leaf modules are ready. Release the queued first messages
// into the same FIFO used for every later request.
startDispatch();
