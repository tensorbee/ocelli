/**
 * The packaged stack render worker. F-300 slice E.
 *
 * A port of the folder viewer's render worker reduced to a stack view's
 * needs, one per view under D-36: one lazy wasm instance of the render
 * module, one OffscreenCanvas bound once, the F-231 frame cache, and the
 * CPU raster on every tier. It never calls `resolvedTier` and never asks for
 * an adapter. Not lifted: the intent and settle handshake, the waveform and
 * ECG routes, the interpolation trial, the metadata sheet and the test
 * probes. A transferred frame is committed by `acceptTransferredFrame` and
 * every other byte run reaches the session through `holdSessionBytes`,
 * `writeStack` or `writeCommands`, so this file builds no view over wasm
 * linear memory.
 *
 * ## Messages, caller to worker
 *
 *   start      { kind, module }                        once, first
 *   connect    { kind, portId, ports, slot? }          one port per decode worker
 *   disconnect { kind, portId }
 *   request    { kind, portId, generation, index, epoch }  the view's newest intent
 *   failed     { kind, portId, generation, id, code }  a request the pool failed
 *   bind       { kind, id, canvas, width, height, dpr } once
 *   stack      { kind, id, keys }                      writeStack, a new epoch
 *   show       { kind, id, index }                     a resident frame
 *   commands   { kind, id, buffer }                    one packed batch
 *   resize     { kind, id, width, height, dpr }
 *   status     { kind, id }
 *
 * ## Decode worker to this worker, on a connected port
 *
 *   frame { kind, id, generation, index, epoch, frameId, buffer, meta, facts,
 *           aspect, voiLut?, mask? }
 *
 * The pool posts a `request` here for each of the view's requests before it
 * posts the request to a decode worker, with a generation that only grows
 * per port id. The `request` and the frame travel on different task
 * sources, so either may arrive first. The frame carries its own
 * generation, index and epoch, so a frame newer than the port's newest
 * known request is adopted as that request. A frame older than it is
 * dropped whole with a `stale` reply and no export runs, so an older frame
 * never draws over a newer one, the rule F-301's `show` relies on. A frame
 * consumes its request, so a `request` that arrives after its own frame,
 * or a duplicate frame, changes nothing. A resident `show` supersedes every
 * request known so far. The viewport is then selected at the requested
 * index only, and the frame commits at that stack position through
 * `commit_cached_frame`. A `connect` naming a `slot` replaces that slot's
 * port, closing it, when the pool started a decode worker in a trapped
 * one's place. The frame's own stage 2 then follows the
 * session's rule, F-300 decision 6: the session drops any installed VOI LUT
 * at the commit, and this worker installs the frame's own item with
 * `accept_voi_lut(enable 1)` naming the frame, or sends `enable 0` naming
 * it when the frame carries none, before anything publishes. The display
 * aspect record the decode worker forwarded is applied through
 * `apply_frame_commands_with_aspect` with the frame's fit and, when the
 * facts name one, its window. No aspect arithmetic is written here. A
 * resident show is answered by `show_resident`, and the session reinstalls
 * the shown frame's own table with no message from this worker. The frame
 * becomes the one every later batch names only once its stage 2 and its
 * fit and window have applied. A refusal after the commit leaves the
 * previous frame current, so no batch, resize or publish ever draws a frame
 * without its own stage 2.
 *
 * ## Replies, worker to caller
 *
 *   ready     { kind, id, ok, code? }        bind
 *   stack     { kind, id, ok, epoch?, code? }
 *   shown     { kind, id, ok, resident?, code? }
 *   applied   { kind, id, ok, count?, code? }
 *   resized   { kind, id, ok, code? }
 *   status    { kind, id, ok, bound, epoch, dropped, poisoned }
 *   presented { kind, id, ok, index, epoch, facts?, code? }  a port frame
 *   refused   { kind, id?, code }
 *   trap      { kind, code }
 *
 * ## The trap
 *
 * Every export call is guarded. A `WebAssembly.RuntimeError` reads the
 * panic record through the two integers cached at instantiation, posts the
 * code and poisons this worker. The canvas keeps its last bitmap. A decode
 * worker's trap never reaches this worker, so its last frame stays drawn.
 */

/// <reference lib="webworker" />

import {
  acceptTransferredFrame,
  holdSessionBytes,
  sessionBulkSink,
  writeCommands,
  writeStack,
  type BulkSink,
  type DisplayAspectRecord,
  type HandoffMeta,
  type SessionBulkExports,
  type SessionStackExports,
  type StackFrameKey,
} from "./bulk.js";
import { packCommands, sessionCommandSink, type CommandSink, type PackedCommand } from "./commands.js";
import { frameResident, setFrameBudget, showResident, type FrameCacheExports } from "./frame-cache.js";
import { readFrameFactsRecord, type FrameFactsRecord } from "./frame-facts.js";
import { EVENT_HEADER_BYTES, EVENT_RING_DROPPED_OFFSET } from "./generated.js";
import { OcelliError } from "./ocelli-error.js";
import { PANIC_FALLBACK_CODE, readPanicRecord } from "./panic.js";
import { readViewportState } from "./viewport.js";

/** `new_bind_session` builds `StackViewport::try_identity(1)`. */
const VIEWPORT_ID = 1;
/** The folder viewer's approved frame cache budget, set once at bind. */
const FRAME_BUDGET_BYTES = 128 * 1024 * 1024;
/** `publishCpuColor`'s interleaved-native-RGB photometric code. */
const COLOUR_PHOTOMETRIC = 1;
/** `remote.rs`'s mask wire header, the shortest wire it writes. */
const MASK_HEADER_BYTES = 44;
/** `remote.rs`'s VOI LUT wire header. */
const VOI_LUT_HEADER_BYTES = 16;
const U32_MAX = 0xffff_ffff;
const STACK_KEY_LIMIT = 4194304;

/** The render module's wrapper exports this worker names. */
interface RenderGlue {
  default(): Promise<{ memory: WebAssembly.Memory }>;
  install_panic_hook?(): void;
  panic_record_ptr(): number;
  panic_record_len(): number;
  alloc(len: number): number;
  bulk_ticket(): number;
  release_bulk(ticket: number): number;
  commit_frame(ticket: number, len: number, viewport: number, columns: number, rows: number, generation: number): number;
  commit_selected_frame(ticket: number, len: number, viewport: number, columns: number, rows: number, index: number, epoch: number): number;
  commit_cached_frame(
    ticket: number,
    len: number,
    viewport: number,
    columns: number,
    rows: number,
    index: number,
    epoch: number,
    content: bigint,
  ): number;
  configure_stack(ticket: number, len: number): number;
  apply_commands(ticket: number, len: number): number;
  apply_frame_commands_with_aspect(
    ticket: number,
    len: number,
    index: number,
    epoch: number,
    content: bigint,
    columns: number,
    rows: number,
    rowStep: number,
    columnStep: number,
  ): number;
  copy_state(): Uint8Array;
  set_frame_budget(bytes: number): number;
  frame_resident(index: number, epoch: number, content: bigint, columns: number, rows: number): number;
  show_resident(index: number, epoch: number, content: bigint, columns: number, rows: number): number;
  release_series(series: bigint): number;
  release_frame(series: bigint, instance: number, frame: number): number;
  request_frame_pressure(): number;
  accept_presentation_mask(ticket: number, len: number, enable: boolean, index: number, epoch: number, content: bigint): number;
  accept_voi_lut(ticket: number, len: number, enable: number, index: number, epoch: number, content: bigint): number;
  drain_events(): Uint8Array;
  bindCpuCanvas(canvas: OffscreenCanvas, width: number, height: number, dpr: number): void;
  resizeCpuCanvas(width: number, height: number, dpr: number): number;
  publishCpuCanvas(): void;
  publishCpuColor(photometric: number): void;
}

type GlueName = Exclude<keyof RenderGlue, "default">;

class TrapSignal extends Error {}

/** A frame refusal carried to the `presented` reply by its code. */
class FrameRefused extends Error {
  constructor(readonly code: string) {
    super(code);
  }
}

interface Shown {
  readonly index: number;
  readonly epoch: number;
  readonly record: FrameFactsRecord;
  readonly aspect: DisplayAspectRecord;
}

let moduleUrl: string | null = null;
let glue: RenderGlue | null = null;
let memory: { memory: WebAssembly.Memory } | null = null;
let panicPtr = 0;
let panicLen = 0;
let poisoned = false;
let trapCode = 0;
let bulkSink: BulkSink | null = null;
let commandSink: CommandSink | null = null;
let canvasBound = false;
let cssWidth = 0;
let cssHeight = 0;
let stackEpoch = 0;
let dropped = 0;
/** The frame on screen, the one every batch's aspect transaction names. */
let current: Shown | null = null;
/** The frames committed in the current epoch, for a resident show. */
const kept = new Map<number, Shown>();
const ports = new Map<number, MessagePort[]>();
/** Each port id's newest request. A frame of any other request is stale. */
interface Wanted {
  readonly generation: number;
  readonly index: number;
  readonly epoch: number;
  /** False once a frame consumed it, a show superseded it or it failed. */
  live: boolean;
}
const latest = new Map<number, Wanted>();
let tail: Promise<void> = Promise.resolve();

function post(message: unknown): void {
  self.postMessage(message);
}

function enqueue(operation: () => Promise<void> | void): void {
  tail = tail.then(operation).catch((error: unknown) => refuseMessage(null, error));
}

function takeTrap(): void {
  poisoned = true;
  const record = memory === null ? null : readPanicRecord(memory, panicPtr, panicLen);
  trapCode = record === null ? PANIC_FALLBACK_CODE : record.code;
  current = null;
  kept.clear();
  post({ kind: "trap", code: trapCode });
}

function call<K extends GlueName>(name: K): NonNullable<RenderGlue[K]> {
  const loaded = glue;
  if (loaded === null || !Object.hasOwn(loaded, name) || typeof loaded[name] !== "function") {
    throw new OcelliError("ExportUnavailable", `the render module has no ${name} export`);
  }
  const fn = loaded[name] as unknown as (...args: unknown[]) => unknown;
  return ((...args: unknown[]) => {
    if (poisoned) throw new TrapSignal();
    try {
      return fn(...args);
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) takeTrap();
      throw error;
    }
  }) as unknown as NonNullable<RenderGlue[K]>;
}

function loaded(): { memory: WebAssembly.Memory } {
  if (memory === null) throw new OcelliError("CoreLoadFailed", "the render module is not loaded");
  return memory;
}

function bulkExports(): SessionBulkExports & SessionStackExports {
  return {
    memory: loaded().memory,
    alloc: (len: number) => call("alloc")(len),
    bulk_ticket: () => call("bulk_ticket")(),
    release_bulk: (ticket: number) => call("release_bulk")(ticket),
    commit_frame: (...args) => call("commit_frame")(...args),
    commit_selected_frame: (...args) => call("commit_selected_frame")(...args),
    commit_cached_frame: (...args) => call("commit_cached_frame")(...args),
    configure_stack: (ticket: number, len: number) => call("configure_stack")(ticket, len),
  };
}

function cacheExports(): FrameCacheExports {
  return {
    set_frame_budget: (bytes) => call("set_frame_budget")(bytes),
    frame_resident: (...args) => call("frame_resident")(...args),
    show_resident: (...args) => call("show_resident")(...args),
    release_series: (series) => call("release_series")(series),
    release_frame: (...args) => call("release_frame")(...args),
    request_frame_pressure: () => call("request_frame_pressure")(),
  };
}

async function ensureInstance(): Promise<void> {
  if (memory !== null) return;
  if (moduleUrl === null) throw new OcelliError("CoreLoadFailed", "the render worker was not started");
  try {
    glue = (await import(/* @vite-ignore */ moduleUrl)) as RenderGlue;
    memory = await glue.default();
  } catch (error) {
    if (error instanceof WebAssembly.RuntimeError) takeTrap();
    glue = null;
    memory = null;
    throw new OcelliError("CoreLoadFailed", "the render module did not load", { cause: error });
  }
  if (Object.hasOwn(glue, "install_panic_hook")) call("install_panic_hook")();
  panicPtr = call("panic_record_ptr")();
  panicLen = call("panic_record_len")();
  const exports = bulkExports();
  bulkSink = sessionBulkSink(exports);
  commandSink = sessionCommandSink({
    alloc: exports.alloc,
    bulk_ticket: exports.bulk_ticket,
    release_bulk: exports.release_bulk,
    apply_commands: (ticket, len) => applySlot(ticket, len),
  });
  setFrameBudget(cacheExports(), FRAME_BUDGET_BYTES);
}

/**
 * The one command apply. With a frame on screen every batch is that frame's
 * aspect transaction, the folder viewer's route, so the record the decode
 * worker forwarded is the one the camera reads. Before any frame, the plain
 * apply.
 */
let frameContext: Shown | null = null;
function applySlot(ticket: number, len: number): number {
  const frame = frameContext;
  if (frame === null) return call("apply_commands")(ticket, len);
  const { facts } = frame.record;
  return call("apply_frame_commands_with_aspect")(
    ticket,
    len,
    frame.index,
    frame.epoch,
    facts.content,
    facts.columns,
    facts.rows,
    frame.aspect.rowStep,
    frame.aspect.columnStep,
  );
}

/** Apply one packed batch, `frame`'s aspect transaction when given. */
function applyBatch(bytes: Uint8Array, frame: Shown | null): number {
  const sink = commandSink;
  if (sink === null) throw new OcelliError("CoreLoadFailed", "the render module is not loaded");
  frameContext = frame;
  try {
    return writeCommands(loaded(), sink, bytes);
  } finally {
    frameContext = null;
  }
}

/** Count the whole records in one packed batch. Transport only. */
function countRecords(bytes: Uint8Array): number {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let offset = 0;
  let count = 0;
  while (offset < bytes.byteLength) {
    if (bytes.byteLength - offset < 8) {
      throw new OcelliError("InvalidOptions", "command batch ends inside a command header");
    }
    offset += 8 + view.getUint32(offset + 4, true);
    count += 1;
  }
  if (offset !== bytes.byteLength) {
    throw new OcelliError("InvalidOptions", "command batch ends inside a command payload");
  }
  return count;
}

function drainRing(): void {
  const drained = call("drain_events")();
  if (drained.byteLength >= EVENT_HEADER_BYTES) {
    dropped =
      ((drained[EVENT_RING_DROPPED_OFFSET] ?? 0) |
        ((drained[EVENT_RING_DROPPED_OFFSET + 1] ?? 0) << 8) |
        ((drained[EVENT_RING_DROPPED_OFFSET + 2] ?? 0) << 16) |
        ((drained[EVENT_RING_DROPPED_OFFSET + 3] ?? 0) << 24)) >>>
      0;
  }
}

/** Publish the frame on screen through the publisher its kind selects. */
function publish(frame: Shown): void {
  if (frame.record.facts.kind === "rgb") call("publishCpuColor")(COLOUR_PHOTOMETRIC);
  else call("publishCpuCanvas")();
  drainRing();
}

/** The viewport's selected slice, read from the copied 96-byte state. */
function selectedIndex(): number | null {
  const state = readViewportState(call("copy_state")());
  return state === null ? null : state.sliceIndex;
}

/** Select `index` with one Scroll when the viewport sits elsewhere. */
function select(index: number): void {
  const selected = selectedIndex();
  if (selected === null) throw new FrameRefused("attribute");
  if (selected === index) return;
  const step = index - selected;
  const bytes = packCommands(VIEWPORT_ID, [{ kind: "Scroll", step }]);
  if (applyBatch(bytes, null) !== 1 || selectedIndex() !== index) {
    throw new FrameRefused("frame");
  }
}

/**
 * The frame's own fit and window, through its aspect transaction. A VOI
 * LUT frame, an RGB frame and a frame with no window carry no window.
 */
function presentFrame(frame: Shown): void {
  const { facts } = frame.record;
  const commands: PackedCommand[] = [
    { kind: "Fit", width: cssWidth, height: cssHeight, columns: facts.columns, rows: facts.rows },
  ];
  if (facts.window !== null) {
    commands.push({
      kind: "SetWindow",
      centre: facts.window.center,
      width: facts.window.width,
      function: facts.window.fn,
    });
  }
  if (applyBatch(packCommands(VIEWPORT_ID, commands), frame) !== commands.length) {
    throw new FrameRefused("attribute");
  }
}

/** Copy one wire into the session slot and hand it to `accept`. */
function acceptWire(buffer: ArrayBuffer, accept: (ticket: number, len: number) => number): number {
  const exports = bulkExports();
  const ticket = holdSessionBytes(exports, new Uint8Array(buffer), 0);
  if (ticket === 0) throw new OcelliError("AllocationRefused", "the session slot refused the wire");
  try {
    const code = accept(ticket, buffer.byteLength);
    if (code !== 1) exports.release_bulk(ticket);
    return code;
  } catch (error) {
    exports.release_bulk(ticket);
    throw error;
  }
}

function u32Of(value: unknown, name: string): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 0 || value > U32_MAX) {
    throw new OcelliError("InvalidValue", `render worker ${name} is not a u32`);
  }
  return value;
}

function exactKeys(data: Record<string, unknown>, keys: readonly string[], optional: readonly string[] = []): void {
  for (const key of Object.keys(data)) {
    if (!keys.includes(key) && !optional.includes(key)) {
      throw new OcelliError("UnknownOption", `render worker message has no field ${JSON.stringify(key)}`);
    }
  }
}

/** The forwarded display aspect record, checked as the folder viewer does. */
function aspectOf(value: unknown, frame: number): DisplayAspectRecord {
  const keys = ["rowStep", "columnStep", "source", "status", "sourceFrame", "duplicates"];
  if (value === null || typeof value !== "object" || Array.isArray(value)) throw new FrameRefused("attribute");
  const aspect = value as Record<string, unknown>;
  if (Object.keys(aspect).length !== keys.length || !keys.every((key) => Object.hasOwn(aspect, key))) {
    throw new FrameRefused("attribute");
  }
  const { rowStep, columnStep, source, status, sourceFrame, duplicates } = aspect;
  if (
    typeof rowStep !== "number" || !Number.isFinite(rowStep) || rowStep <= 0 ||
    typeof columnStep !== "number" || !Number.isFinite(columnStep) || columnStep <= 0 ||
    typeof source !== "number" || !Number.isInteger(source) || source < 0 || source > 4 ||
    typeof status !== "number" || !Number.isInteger(status) || status < 0 || status > 3 ||
    typeof duplicates !== "number" || !Number.isInteger(duplicates) || duplicates < 0 || duplicates > 7 ||
    typeof sourceFrame !== "number" || sourceFrame !== (source === 2 ? frame : 0) ||
    (source === 4) !== (status === 3) ||
    (status !== 0 && (rowStep !== 1 || columnStep !== 1))
  ) {
    throw new FrameRefused("attribute");
  }
  return { rowStep, columnStep, source, status, sourceFrame, duplicates };
}

/** Commit one decoded frame from a port, install its stage 2, publish. */
function commitFrame(portId: number, data: unknown): void {
  if (data === null || typeof data !== "object" || Array.isArray(data)) {
    throw new OcelliError("InvalidOptions", "render port message is not an options object");
  }
  const message = data as Record<string, unknown>;
  if (message.kind !== "frame") throw new OcelliError("InvalidOptions", "render port message is not a frame");
  exactKeys(
    message,
    ["kind", "id", "generation", "index", "epoch", "frameId", "buffer", "meta", "facts", "aspect"],
    ["voiLut", "mask"],
  );
  const id = u32Of(message.id, "id");
  const generation = u32Of(message.generation, "generation");
  const index = u32Of(message.index, "index");
  const epoch = u32Of(message.epoch, "epoch");
  try {
    if (!canvasBound) throw new FrameRefused("staged");
    // A frame of an older stack, or of any request but this port's newest,
    // is dropped whole. No export runs.
    if (epoch === 0 || epoch !== stackEpoch) throw new FrameRefused("stale");
    const wanted = latest.get(portId);
    if (wanted === undefined || generation > wanted.generation) {
      // The frame overtook its own request: it names that request itself.
      latest.set(portId, { generation, index, epoch, live: false });
    } else if (
      generation !== wanted.generation ||
      !wanted.live ||
      wanted.index !== index ||
      wanted.epoch !== epoch
    ) {
      throw new FrameRefused("stale");
    } else {
      wanted.live = false;
    }
    if (!(message.buffer instanceof ArrayBuffer) || !(message.facts instanceof ArrayBuffer)) {
      throw new FrameRefused("attribute");
    }
    const record = readFrameFactsRecord(message.facts);
    const meta = message.meta as HandoffMeta | null;
    if (
      record === null ||
      meta === null ||
      typeof meta !== "object" ||
      meta.bytes !== record.sampleLen ||
      meta.bytes !== message.buffer.byteLength
    ) {
      throw new FrameRefused("attribute");
    }
    const aspect = aspectOf(message.aspect, meta.frame);
    const voiLut = message.voiLut;
    const mask = message.mask;
    if (voiLut !== undefined && (!(voiLut instanceof ArrayBuffer) || voiLut.byteLength < VOI_LUT_HEADER_BYTES)) {
      throw new FrameRefused("attribute");
    }
    if (mask !== undefined && (!(mask instanceof ArrayBuffer) || mask.byteLength < MASK_HEADER_BYTES)) {
      throw new FrameRefused("attribute");
    }
    // The facts name the stage 2 that draws: the item exactly when code 5.
    if ((voiLut !== undefined) !== (record.facts.windowSource === "voi-lut")) {
      throw new FrameRefused("attribute");
    }
    const { facts } = record;
    select(index);
    const sink = bulkSink;
    if (sink === null) throw new OcelliError("CoreLoadFailed", "the render module is not loaded");
    acceptTransferredFrame(loaded(), sink, message.buffer, meta, {
      viewport: VIEWPORT_ID,
      columns: facts.columns,
      rows: facts.rows,
      generation: 0,
      stackIndex: index,
      stackEpoch: epoch,
      content: facts.content,
    });
    const shown: Shown = { index, epoch, record, aspect };
    if (mask instanceof ArrayBuffer) {
      // F-247. A refused mask leaves the frame unmasked, its own outcome.
      acceptWire(mask, (ticket, len) =>
        call("accept_presentation_mask")(ticket, len, true, index, epoch, facts.content),
      );
    }
    // F-300. The session dropped any installed table at the commit. This
    // frame's own item installs now, bound to this frame, or `enable 0`
    // names this frame so no table outlives the frame it came with.
    if (voiLut instanceof ArrayBuffer) {
      const code = acceptWire(voiLut, (ticket, len) =>
        call("accept_voi_lut")(ticket, len, 1, index, epoch, facts.content),
      );
      if (code !== 1) throw new FrameRefused("voi-lut");
    } else if (call("accept_voi_lut")(0, 0, 0, index, epoch, facts.content) !== 1) {
      throw new FrameRefused("voi-lut");
    }
    presentFrame(shown);
    // Only now is this frame the one every later batch names.
    current = shown;
    kept.set(index, shown);
    publish(shown);
    post({ kind: "presented", id, ok: true, index, epoch, facts });
  } catch (error) {
    if (poisoned || error instanceof TrapSignal) return;
    const code = error instanceof FrameRefused ? error.code : error instanceof OcelliError ? error.code : "decode";
    post({ kind: "presented", id, ok: false, index, epoch, code });
  }
}

async function onBind(message: Record<string, unknown>): Promise<void> {
  exactKeys(message, ["kind", "id", "canvas", "width", "height", "dpr"]);
  const id = u32Of(message.id, "id");
  if (canvasBound) throw new OcelliError("InvalidOptions", "the render worker canvas binds once");
  const { canvas, width, height, dpr } = message;
  if (typeof canvas !== "object" || canvas === null) throw new OcelliError("InvalidValue", "bind canvas is missing");
  if (typeof width !== "number" || typeof height !== "number" || typeof dpr !== "number") {
    throw new OcelliError("InvalidValue", "bind extent is not numeric");
  }
  await ensureInstance();
  call("bindCpuCanvas")(canvas as OffscreenCanvas, width, height, dpr);
  canvasBound = true;
  cssWidth = width;
  cssHeight = height;
  post({ kind: "ready", id, ok: true });
}

function onStack(message: Record<string, unknown>): void {
  exactKeys(message, ["kind", "id", "keys"]);
  const id = u32Of(message.id, "id");
  const keys = message.keys;
  if (!Array.isArray(keys) || keys.length < 1 || keys.length > STACK_KEY_LIMIT) {
    throw new OcelliError("InvalidValue", "stack keys are not a nonempty list");
  }
  if (!canvasBound) throw new OcelliError("InvalidOptions", "the stack needs a bound canvas");
  const epoch = writeStack(bulkExports(), keys as StackFrameKey[]);
  stackEpoch = epoch;
  current = null;
  kept.clear();
  post({ kind: "stack", id, ok: true, epoch });
}

function onShow(message: Record<string, unknown>): void {
  exactKeys(message, ["kind", "id", "index"]);
  const id = u32Of(message.id, "id");
  const index = u32Of(message.index, "index");
  const frame = kept.get(index);
  if (frame === undefined || frame.epoch !== stackEpoch) {
    post({ kind: "shown", id, ok: true, resident: false });
    return;
  }
  const { facts } = frame.record;
  const residency = { index, epoch: stackEpoch, content: facts.content, columns: facts.columns, rows: facts.rows };
  // A show is the view's newest intent, so every request known so far is
  // stale. Each was posted before this show, so each is known here.
  for (const wanted of latest.values()) wanted.live = false;
  if (!frameResident(cacheExports(), residency)) {
    post({ kind: "shown", id, ok: true, resident: false });
    return;
  }
  select(index);
  // The session reinstalls this frame's own VOI LUT item, or drops any
  // installed one, at the show. No message from this worker is involved.
  if (!showResident(cacheExports(), residency)) {
    post({ kind: "shown", id, ok: true, resident: false });
    return;
  }
  presentFrame(frame);
  current = frame;
  publish(frame);
  post({ kind: "shown", id, ok: true, resident: true });
}

function onCommands(message: Record<string, unknown>): void {
  exactKeys(message, ["kind", "id", "buffer"]);
  const id = u32Of(message.id, "id");
  if (!(message.buffer instanceof ArrayBuffer)) throw new OcelliError("InvalidValue", "commands buffer is not an ArrayBuffer");
  const bytes = new Uint8Array(message.buffer);
  const count = countRecords(bytes);
  if (count === 0) {
    post({ kind: "applied", id, ok: true, count: 0 });
    return;
  }
  const frame = current;
  // The core's apply is transactional. An applied count that disagrees with
  // the batch is a refusal and the drawn frame stays, the folder viewer's
  // rule. A window under an installed VOI LUT item is refused this way.
  if (applyBatch(bytes, frame) !== count) {
    throw new OcelliError("CommitRefused", "the core refused the command batch");
  }
  if (frame !== null) publish(frame);
  else drainRing();
  post({ kind: "applied", id, ok: true, count });
}

function onResize(message: Record<string, unknown>): void {
  exactKeys(message, ["kind", "id", "width", "height", "dpr"]);
  const id = u32Of(message.id, "id");
  const { width, height, dpr } = message;
  if (typeof width !== "number" || typeof height !== "number" || typeof dpr !== "number") {
    throw new OcelliError("InvalidValue", "resize extent is not numeric");
  }
  if (!canvasBound) throw new OcelliError("InvalidOptions", "resize needs a bound canvas");
  call("resizeCpuCanvas")(width, height, dpr);
  cssWidth = width;
  cssHeight = height;
  if (current !== null) {
    presentFrame(current);
    publish(current);
  }
  post({ kind: "resized", id, ok: true });
}

function onConnect(message: Record<string, unknown>): void {
  exactKeys(message, ["kind", "portId", "ports"], ["slot"]);
  const portId = u32Of(message.portId, "portId");
  const list = message.ports;
  if (!Array.isArray(list) || list.length === 0) throw new OcelliError("InvalidValue", "connect ports are missing");
  const slot = message.slot === undefined ? null : u32Of(message.slot, "slot");
  const existing = ports.get(portId);
  if (slot === null ? existing !== undefined : existing === undefined || list.length !== 1 || slot >= existing.length) {
    throw new OcelliError("InvalidValue", "connect names no slot of a connected port id");
  }
  const held: MessagePort[] = [];
  for (const port of list) {
    if (typeof port !== "object" || port === null || typeof (port as MessagePort).postMessage !== "function") {
      throw new OcelliError("InvalidValue", "connect port is not a MessagePort");
    }
    held.push(port as MessagePort);
  }
  for (const port of held) {
    port.onmessage = (event: MessageEvent<unknown>): void => {
      enqueue(() => {
        if (poisoned) return;
        commitFrame(portId, event.data);
      });
    };
  }
  if (slot === null || existing === undefined) {
    ports.set(portId, held);
    return;
  }
  // A respawned decode worker's port replaces the trapped one's, closed.
  const dead = existing[slot];
  if (dead !== undefined) {
    dead.onmessage = null;
    dead.close();
  }
  ports.set(portId, existing.map((port, at) => (at === slot ? (held[0] ?? port) : port)));
}

function onRequest(message: Record<string, unknown>): void {
  exactKeys(message, ["kind", "portId", "generation", "index", "epoch"]);
  const portId = u32Of(message.portId, "portId");
  if (!ports.has(portId)) throw new OcelliError("InvalidValue", "the render worker holds no port with that id");
  const generation = u32Of(message.generation, "generation");
  const index = u32Of(message.index, "index");
  const epoch = u32Of(message.epoch, "epoch");
  // A request whose frame, or a newer one, already arrived changes nothing.
  const previous = latest.get(portId);
  if (previous !== undefined && generation <= previous.generation) return;
  latest.set(portId, { generation, index, epoch, live: true });
}

/** A request the pool failed, a decode worker trap. Named on its own reply. */
function onFailed(message: Record<string, unknown>): void {
  exactKeys(message, ["kind", "portId", "generation", "id", "code"]);
  const portId = u32Of(message.portId, "portId");
  const generation = u32Of(message.generation, "generation");
  const id = u32Of(message.id, "id");
  if (typeof message.code !== "string") throw new OcelliError("InvalidValue", "failed code is not a string");
  const wanted = latest.get(portId);
  if (wanted === undefined || wanted.generation !== generation || !wanted.live) return;
  wanted.live = false;
  post({ kind: "presented", id, ok: false, index: wanted.index, epoch: wanted.epoch, code: message.code });
}

function onDisconnect(message: Record<string, unknown>): void {
  exactKeys(message, ["kind", "portId"]);
  const portId = u32Of(message.portId, "portId");
  for (const port of ports.get(portId) ?? []) {
    port.onmessage = null;
    port.close();
  }
  ports.delete(portId);
  latest.delete(portId);
}

function onStart(message: Record<string, unknown>): void {
  exactKeys(message, ["kind", "module"]);
  if (moduleUrl !== null) throw new OcelliError("InvalidOptions", "the render worker is already started");
  if (typeof message.module !== "string" || message.module.length === 0) {
    throw new OcelliError("InvalidValue", "start module is not a URL");
  }
  moduleUrl = message.module;
}

function correlation(data: unknown): number | null {
  if (data !== null && typeof data === "object" && !Array.isArray(data)) {
    const id = (data as { id?: unknown }).id;
    if (typeof id === "number" && Number.isSafeInteger(id) && id >= 0 && id <= U32_MAX) return id;
  }
  return null;
}

function refuseMessage(data: unknown, error: unknown): void {
  if (poisoned || error instanceof TrapSignal) return;
  const code =
    error instanceof FrameRefused ? error.code : error instanceof OcelliError ? error.code : "decode";
  const id = correlation(data);
  post(id === null ? { kind: "refused", code } : { kind: "refused", id, code });
}

async function dispatch(data: unknown): Promise<void> {
  if (poisoned) {
    post({ kind: "trap", code: trapCode });
    return;
  }
  try {
    if (data === null || typeof data !== "object" || Array.isArray(data)) {
      throw new OcelliError("InvalidOptions", "render worker message is not an options object");
    }
    const message = data as Record<string, unknown>;
    switch (message.kind) {
      case "start":
        onStart(message);
        return;
      case "connect":
        onConnect(message);
        return;
      case "disconnect":
        onDisconnect(message);
        return;
      case "request":
        onRequest(message);
        return;
      case "failed":
        enqueue(() => onFailed(message));
        return;
      case "bind":
        await onBind(message);
        return;
      case "stack":
        onStack(message);
        return;
      case "show":
        onShow(message);
        return;
      case "commands":
        onCommands(message);
        return;
      case "resize":
        onResize(message);
        return;
      case "status":
        exactKeys(message, ["kind", "id"]);
        post({
          kind: "status",
          id: u32Of(message.id, "id"),
          ok: true,
          bound: canvasBound,
          epoch: stackEpoch,
          dropped,
          poisoned,
        });
        return;
      default:
        throw new OcelliError("InvalidOptions", "unknown render worker message kind");
    }
  } catch (error) {
    refuseMessage(data, error);
  }
}

self.onmessage = (event: MessageEvent<unknown>): void => {
  const data = event.data;
  enqueue(() => dispatch(data));
};
