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
 *   connect    { kind, portId, ports, slot? }          one port per pool slot
 *   disconnect { kind, portId }
 *   request    { kind, portId, generation, index, epoch }  the view's newest intent
 *   supersede  { kind }                                retire demand before a prefetch join
 *   failed     { kind, portId, generation, id, code }  a request the pool failed
 *   bind       { kind, id, canvas, width, height, dpr, budget? } once
 *   stack      { kind, id, keys }                      writeStack, a new epoch
 *   show       { kind, id, index }                     a resident frame
 *   commands   { kind, id, buffer }                    one packed batch
 *   resize     { kind, id, width, height, dpr }
 *   status     { kind, id }
 *   display    { kind, id, seq, buffer, invert, window, fileLut } F-301, one per animation frame
 *   clear      { kind, id }                                    F-301
 *   release-frame { kind, id, series, instance, frame }        F-302, one cached frame
 *   release    { kind, id }                                    F-302, every installed series
 *
 * ## Decode worker to this worker, on a connected port
 *
 *   frame { kind, id, generation, index, epoch, frameId, buffer, meta, facts,
 *           aspect, sampleFormat, voiLut?, mask?, prefetch? }
 *
 * F-325. `sampleFormat` names `buffer`'s wire form, `"f32"` or `"u16"`, and
 * `meta.bytes` is that wire's length. A u16 frame is committed through the
 * session's u16 exports and cached from its own words. Its length must be
 * exactly `columns * rows * samplesPerPixel * 2`, read from the facts
 * record's f32 length, and the form is never inferred from the length.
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
 * `commit_cached_frame`, or `commit_cached_frame_u16` for a u16 frame. The first
 * `connect` carries one port per pool slot, and a slot whose decode worker
 * the pool has not started yet gets a closed placeholder port. A `connect`
 * naming a `slot` replaces that slot's port, closing the old one, whenever
 * the pool starts that slot's worker: the first start of a lazy slot, or a
 * worker started in a trapped one's place. The frame's own stage 2 then follows the
 * session's rule, F-300 decision 6: the session drops any installed VOI LUT
 * at the commit, and this worker installs the frame's own item with
 * `accept_voi_lut(enable 1)` naming the frame, or sends `enable 0` naming
 * it when the frame carries none, before anything publishes. The display
 * aspect record the decode worker forwarded is applied through
 * `apply_frame_commands_with_aspect` with the frame's fit and, when the
 * facts name one, its window. No aspect arithmetic is written here. A
 * resident show is answered by `show_resident`, and the session reinstalls
 * the shown frame's own cached table. F-301 then applies the frame's own
 * kept wire as well, since a first prefetch of a non-resident frame caches
 * it bare, while a re-cache of a resident entry with the same content id
 * and extent keeps that entry's mask and table. The frame
 * becomes the one every later batch names only once its stage 2 and its
 * fit and window have applied. A refusal after the commit leaves the
 * previous frame current, so no batch, resize or publish ever draws a frame
 * without its own stage 2.
 *
 * ## Replies, worker to caller
 *
 *   ready     { kind, id, ok, code? }        bind
 *   stack     { kind, id, ok, epoch?, code? }
 *   shown     { kind, id, ok, resident?, facts?, seq?, state?, lutActive?, code? }
 *   applied   { kind, id, ok, count?, code? }
 *   resized   { kind, id, ok, seq?, state?, code? }
 *   status    { kind, id, ok, bound, epoch, dropped, poisoned, memoryBytes }
 *   presented { kind, id, ok, index, epoch, facts?, seq?, state?, lutActive?, code? }  a port frame
 *   cached    { kind, id, ok, index, epoch, facts?, code? }  a prefetched port frame, F-301
 *   displayed { kind, id, ok, seq, state?, code? }  F-301
 *   cleared   { kind, id, ok }  F-301
 *   released  { kind, id, ok, count }  F-302, frames released
 *   events    { kind, buffer }  F-301, the drained ring, once per animation frame
 *   refused   { kind, id?, code }
 *   trap      { kind, code }
 *
 * ## F-301, the stack view's additions
 *
 * Every reply that follows a publish carries `state`, a copy of the
 * 96-byte readback `copy_state` returns, and `seq`, the display batch that
 * readback reflects. The view reads its transforms from that copy only.
 *
 * `display` is the view's one batch per animation frame. `buffer` is the
 * packed `Zoom` and `Pan` the view built with `packCommands`. `invert` is
 * the caller's flag. `SetInvert` is absolute in the core and the session
 * is told no photometric, so this worker packs `SetInvert(inverse)` for a
 * frame exactly when `invert` differs from its facts' `monochrome1`: a
 * MONOCHROME1 frame draws its PS3.3 C.7.6.3.1.2 presentation, minimum
 * white, and `invert` inverts what is drawn, the folder viewer's rule.
 * `window` is the caller's `{ center, width, fn }`, with `fn` null for the
 * shown frame's own function, or null for the window owner "frame
 * default". This worker owns that flag: at a frame's commit it applies the
 * facts window only when the owner is "frame default", and never to a
 * colour frame. `fileLut` false drops the shown frame's VOI LUT item with
 * `accept_voi_lut(enable 0)` before the batch, and every later commit or
 * resident show sends `enable 0` too. True installs a frame's own item at
 * its next commit or resident show. A caller window while an item is
 * installed is refused whole as `voi-lut-active`, and the drawn bytes and
 * readback stay. A refused batch keeps the last accepted display.
 *
 * Every commit, resident show and resize applies `Fit` at the current CSS
 * box, then the display batch, then the window, in one batch, so the image
 * follows a changed box, ratio, extent or aspect and keeps the caller's
 * zoom and pan, decision 6.
 *
 * A frame carrying `prefetch: true` is cached through `cache_frame`, or
 * `cache_frame_u16` for a u16 wire, and never committed, selected or
 * published. It is kept for a later resident show and answered `cached`.
 * A frame the session kept nothing of, a zero budget or a frame charged
 * above the budget, is answered `cached { ok: false }` with code `cache`. The pool tells this worker no request for a
 * prefetch, so it never makes the view's newest show stale.
 *
 * `clear` blanks the canvas with `clearCpuCanvas`, releases every series of
 * the stack, and sets the epoch to 0, so every late frame of any epoch is
 * refused stale and the view must send `stack` before its next show.
 *
 * The ring is drained once per animation frame, never per publish, and the
 * copy is posted whole as one `events` message, D4.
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
  type SampleFormat,
  type SessionBulkExports,
  type SessionStackExports,
  type StackFrameKey,
} from "./bulk.js";
import { packCommands, sessionCommandSink, type CommandSink, type PackedCommand } from "./commands.js";
import type { VoiFunction } from "./viewport.js";
import {
  frameResident,
  releaseFrame,
  releaseSeries,
  setFrameBudget,
  showResident,
  type FrameCacheExports,
} from "./frame-cache.js";
import { readFrameFactsRecord, type FrameFactsRecord } from "./frame-facts.js";
import { EVENT_HEADER_BYTES, EVENT_RING_DROPPED_OFFSET } from "./generated.js";
import { OcelliError } from "./ocelli-error.js";
import { PANIC_FALLBACK_CODE, readPanicRecord } from "./panic.js";
import { VOI_FUNCTIONS, readViewportState } from "./viewport.js";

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
  /** F-325. The same commit when the wire is u16 samples. */
  commit_cached_frame_u16(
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
  cache_frame(
    ticket: number,
    len: number,
    viewport: number,
    columns: number,
    rows: number,
    index: number,
    epoch: number,
    content: bigint,
  ): number;
  /** F-325. The same cache-only accept when the wire is u16 samples. */
  cache_frame_u16(
    ticket: number,
    len: number,
    viewport: number,
    columns: number,
    rows: number,
    index: number,
    epoch: number,
    content: bigint,
  ): number;
  clearCpuCanvas(): void;
  set_colour_invert(enabled: number): number;
  bindCpuCanvas(canvas: OffscreenCanvas, width: number, height: number, dpr: number): void;
  resizeCpuCanvas(width: number, height: number, dpr: number): number;
  setCpuInterpolation(mode: number): void;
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
  readonly pet: boolean;
  /** F-301. The frame's own VOI LUT wire, kept for a later reinstall. */
  readonly voiLut?: ArrayBuffer;
  /** F-301. The frame's own mask wire, kept for a prefetched frame's show. */
  readonly mask?: ArrayBuffer;
}

/** F-301. The caller's window. `fn` null is the shown frame's own function. */
interface CallerWindow {
  readonly center: number;
  readonly width: number;
  readonly fn: VoiFunction | null;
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
let interpolatePet = false;
let linearSampling = false;
let requestedDpr = 1;
let rasterDpr = 1;
let resizePresentationLost = false;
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
/** F-301. The packed Zoom and Pan of the last accepted display. */
let displayBytes = new Uint8Array(0);
/** F-301. The caller's invert flag of the last accepted display. */
let callerInvert = false;
/** F-301. The caller's window, null while the owner is "frame default". */
let callerWindow: CallerWindow | null = null;
/** F-301. Whether a frame's own VOI LUT item installs. */
let fileLut = true;
/** F-301. The display batch the readback reflects. */
let displaySeq = 0;
/** F-301. Whether the frame on screen draws through its own VOI LUT item. */
let lutInstalled = false;
/** F-301. The series of the current stack, released by `clear`. */
let stackSeries = new Set<bigint>();
/** F-302. The current stack's keys by index, so a one-frame release finds its kept indices. */
let stackKeys: readonly StackFrameKey[] = [];
/** F-302. Every series of every stack this worker installed, released by `release`. */
const installedSeries = new Set<bigint>();
let flushArmed = false;

function post(message: unknown, transfer: Transferable[] = []): void {
  self.postMessage(message, transfer);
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
    commit_cached_frame_u16: (...args) => call("commit_cached_frame_u16")(...args),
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

/**
 * F-301. Drain the ring once and post the copy whole. Runs at most once per
 * animation frame, D4, so a burst of publishes is one drain and one post.
 */
function flushEvents(): void {
  flushArmed = false;
  if (glue === null || poisoned) return;
  const drained = call("drain_events")();
  if (drained.byteLength >= EVENT_HEADER_BYTES) {
    dropped =
      ((drained[EVENT_RING_DROPPED_OFFSET] ?? 0) |
        ((drained[EVENT_RING_DROPPED_OFFSET + 1] ?? 0) << 8) |
        ((drained[EVENT_RING_DROPPED_OFFSET + 2] ?? 0) << 16) |
        ((drained[EVENT_RING_DROPPED_OFFSET + 3] ?? 0) << 24)) >>>
      0;
  }
  if (drained.byteLength > EVENT_HEADER_BYTES) {
    const copy = drained.slice();
    post({ kind: "events", buffer: copy.buffer }, [copy.buffer]);
  }
}

/** Arm the one drain of the next animation frame. */
function drainRing(): void {
  if (flushArmed) return;
  flushArmed = true;
  const run = (): void => enqueue(flushEvents);
  const frame = (self as unknown as { requestAnimationFrame?: (callback: () => void) => number })
    .requestAnimationFrame;
  if (typeof frame === "function") frame.call(self, run);
  else setTimeout(run, 16);
}

function usesLinearSampling(frame: Shown): boolean {
  return frame.pet && frame.record.facts.kind !== "rgb";
}

/** Publish through the frame's sampler and colour route. */
function publish(frame: Shown): void {
  if (interpolatePet) {
    const linear = usesLinearSampling(frame);
    if (linear !== linearSampling) {
      call("setCpuInterpolation")(linear ? 1 : 0);
      linearSampling = linear;
    }
    // The compositor scales the bitmap while the image map stays in CSS pixels.
    const dpr = linear ? Math.min(requestedDpr, 1) : requestedDpr;
    if (dpr !== rasterDpr) {
      call("resizeCpuCanvas")(cssWidth, cssHeight, dpr);
      rasterDpr = dpr;
    }
  }
  if (frame.record.facts.kind === "rgb") call("publishCpuColor")(COLOUR_PHOTOMETRIC);
  else call("publishCpuCanvas")();
  if (resizePresentationLost && frame === current) {
    post({
      kind: "presentation-restored", ok: true, epoch: frame.epoch,
      index: frame.index, facts: frame.record.facts, ...readback(),
    });
    resizePresentationLost = false;
  }
  drainRing();
}

function adoptPresentation(frame: Shown, lut: boolean, keep: boolean): void {
  if (interpolatePet) publish(frame);
  current = frame;
  lutInstalled = lut;
  resizePresentationLost = false;
  if (keep) kept.set(frame.index, frame);
  // The default route retains the adopted payload on a retryable blit error.
  if (!interpolatePet) publish(frame);
}

/** F-301. The readback a publish leaves, a copy, and the batch it reflects. */
function readback(): { seq: number; state: ArrayBuffer } {
  const state = call("copy_state")().slice();
  return { seq: displaySeq, state: state.buffer };
}

function concatBytes(parts: readonly Uint8Array[]): Uint8Array {
  const out = new Uint8Array(parts.reduce((total, part) => total + part.byteLength, 0));
  let offset = 0;
  for (const part of parts) {
    out.set(part, offset);
    offset += part.byteLength;
  }
  return out;
}

/**
 * F-301. The frame's absolute `SetInvert`: inverse exactly when the
 * caller's flag differs from MONOCHROME1, PS3.3 C.7.6.3.1.2. A colour
 * frame's facts never read MONOCHROME1, so its invert is the caller's.
 */
function invertFor(frame: Shown, invert: boolean): Uint8Array {
  const inverse = invert !== frame.record.facts.monochrome1;
  return packCommands(VIEWPORT_ID, [{ kind: "SetInvert", invert: inverse ? "inverse" : "identity" }]);
}

/**
 * F-301. The window `frame` draws through: none for colour or under an
 * installed VOI LUT item, the caller's while the caller owns it, else the
 * frame's own facts window when it has one.
 */
function windowFor(frame: Shown, lut: boolean): Uint8Array {
  const { facts } = frame.record;
  if (facts.kind === "rgb" || lut) return new Uint8Array(0);
  const chosen =
    callerWindow !== null
      ? { center: callerWindow.center, width: callerWindow.width, fn: callerWindow.fn ?? facts.window?.fn ?? "linear" }
      : facts.window;
  if (chosen === null) return new Uint8Array(0);
  return packCommands(VIEWPORT_ID, [
    { kind: "SetWindow", centre: chosen.center, width: chosen.width, function: chosen.fn },
  ]);
}

/**
 * F-301. Make `frame`'s stage 2 follow the view's file LUT setting: its own
 * item installs when it has one and the setting is on, and otherwise
 * `enable 0` names it so no table outlives its frame. Returns whether an
 * item is installed.
 */
function applyFileLut(frame: Shown): boolean {
  const { facts } = frame.record;
  const { index, epoch, voiLut } = frame;
  if (voiLut !== undefined && fileLut) {
    const code = acceptWire(voiLut, (ticket, len) =>
      call("accept_voi_lut")(ticket, len, 1, index, epoch, facts.content),
    );
    if (code !== 1) throw new FrameRefused("voi-lut");
    return true;
  }
  if (call("accept_voi_lut")(0, 0, 0, index, epoch, facts.content) !== 1) {
    throw new FrameRefused("voi-lut");
  }
  return false;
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
 * The frame's fit, then the view's display batch, then its window, through
 * its aspect transaction, in one batch. F-301: the fit is redone at every
 * commit, resident show and resize, so the anchor follows the box, and the
 * caller's zoom and pan apply on top of it. `lut` is whether the frame's
 * own VOI LUT item is installed, which carries no window.
 */
function presentFrame(frame: Shown, lut: boolean): void {
  const { facts } = frame.record;
  const fit: PackedCommand[] = [
    { kind: "Fit", width: cssWidth, height: cssHeight, columns: facts.columns, rows: facts.rows },
  ];
  const batch = concatBytes([
    packCommands(VIEWPORT_ID, fit),
    displayBytes,
    invertFor(frame, callerInvert),
    windowFor(frame, lut),
  ]);
  if (applyBatch(batch, frame) !== countRecords(batch)) {
    throw new FrameRefused("attribute");
  }
}

/** Recover the visible frame if changing sampler or extent interrupted a draw. */
function recoverPresentation(): void {
  if (!interpolatePet || poisoned) return;
  const previous = current;
  if (previous !== null) {
    const { facts } = previous.record;
    const identity = {
      index: previous.index, epoch: previous.epoch, content: facts.content,
      columns: facts.columns, rows: facts.rows,
    };
    try {
      if (frameResident(cacheExports(), identity)) {
        select(previous.index);
        if (showResident(cacheExports(), identity)) {
          const lut = applyFileLut(previous);
          presentFrame(previous, lut);
          publish(previous);
          lutInstalled = lut;
          return;
        }
      }
    } catch {
      if (poisoned) return;
    }
  }
  current = null;
  lutInstalled = false;
  resizePresentationLost = false;
  post({ kind: "presentation-lost" });
  try {
    call("clearCpuCanvas")();
  } catch {
    // The original presentation error is reported by the caller.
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

/**
 * F-325. The wire form a frame message names, checked.
 *
 * The form is never inferred from the buffer's length: a length that is half
 * the facts record's f32 length proves nothing about the words, so a missing
 * or foreign value refuses the frame rather than guessing.
 */
function sampleFormatOf(value: unknown): SampleFormat {
  if (value !== "f32" && value !== "u16") throw new FrameRefused("attribute");
  return value;
}

function petMarkerOf(value: unknown): boolean {
  if (value !== undefined && value !== true) throw new FrameRefused("attribute");
  return value === true;
}

/**
 * F-325. The wire length `format` must carry for `record`.
 *
 * `readFrameFactsRecord` already proved `record.sampleLen` is
 * `columns * rows` times four or twelve, so a u16 frame's expectation is
 * exactly `columns * rows * samplesPerPixel * 2`: halving is exact because
 * both admitted f32 lengths are multiples of four. The session repeats the
 * rule with `u64` products, so a length that slips past this one is still
 * refused there.
 *
 * Beside the length there is nothing to check per sample. Every `u16` is an
 * exact unsigned integer in `0..=65535`, which is the whole range
 * `compact_word` admits, so a wire that is the right length is one
 * `new_compact` would have compacted itself and the entry takes the words
 * as they are. A f32 frame keeps its own eligibility pass, since a stored
 * sample may be signed or fractional. So the only claim a u16 frame can
 * break is the extent's, and that is what this rule and the session's shape
 * check refuse.
 */
function expectedWireBytes(record: FrameFactsRecord, format: SampleFormat): number {
  return format === "u16" ? record.sampleLen / 2 : record.sampleLen;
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
    ["kind", "id", "generation", "index", "epoch", "frameId", "buffer", "meta", "facts", "aspect", "sampleFormat"],
    ["voiLut", "mask", "prefetch", "pet"],
  );
  const id = u32Of(message.id, "id");
  const generation = u32Of(message.generation, "generation");
  const index = u32Of(message.index, "index");
  const epoch = u32Of(message.epoch, "epoch");
  if (message.prefetch !== undefined) {
    if (message.prefetch !== true) throw new OcelliError("InvalidValue", "frame prefetch is not true");
    cacheFrame(message, id, index, epoch);
    return;
  }
  let adopted = false;
  try {
    if (!canvasBound) throw new FrameRefused("staged");
    const pet = petMarkerOf(message.pet);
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
    const format = sampleFormatOf(message.sampleFormat);
    if (
      record === null ||
      meta === null ||
      typeof meta !== "object" ||
      meta.bytes !== expectedWireBytes(record, format) ||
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
    acceptTransferredFrame(loaded(), sink, message.buffer, { ...meta, sampleFormat: format }, {
      viewport: VIEWPORT_ID,
      columns: facts.columns,
      rows: facts.rows,
      generation: 0,
      stackIndex: index,
      stackEpoch: epoch,
      content: facts.content,
    });
    adopted = true;
    const shown: Shown = {
      index,
      epoch,
      record,
      aspect,
      pet,
      ...(voiLut instanceof ArrayBuffer ? { voiLut } : {}),
      ...(mask instanceof ArrayBuffer ? { mask } : {}),
    };
    if (mask instanceof ArrayBuffer) {
      // F-247. A refused mask leaves the frame unmasked, its own outcome.
      acceptWire(mask, (ticket, len) =>
        call("accept_presentation_mask")(ticket, len, true, index, epoch, facts.content),
      );
    }
    // F-300. The session dropped any installed table at the commit. This
    // frame's own item installs now, bound to this frame, or `enable 0`
    // names this frame so no table outlives the frame it came with. F-301:
    // `enable 0` too while the view's file LUT setting is off.
    const lut = applyFileLut(shown);
    presentFrame(shown, lut);
    adoptPresentation(shown, lut, true);
    post({
      kind: "presented",
      id,
      ok: true,
      index,
      epoch,
      facts,
      lutActive: lut && callerWindow !== null,
      ...readback(),
    });
  } catch (error) {
    if (adopted) recoverPresentation();
    if (poisoned || error instanceof TrapSignal) return;
    const code = error instanceof FrameRefused ? error.code : error instanceof OcelliError ? error.code : "decode";
    post({ kind: "presented", id, ok: false, index, epoch, code });
  }
}

/**
 * F-301. Cache one prefetched frame without displaying it. The frame must
 * name the current epoch. Nothing is selected, committed or published, and
 * the view's newest shown request is untouched. The frame is kept, with
 * its VOI LUT and mask wires, for a later resident show.
 */
function cacheFrame(message: Record<string, unknown>, id: number, index: number, epoch: number): void {
  try {
    if (!canvasBound) throw new FrameRefused("staged");
    const pet = petMarkerOf(message.pet);
    if (epoch === 0 || epoch !== stackEpoch) throw new FrameRefused("stale");
    if (!(message.buffer instanceof ArrayBuffer) || !(message.facts instanceof ArrayBuffer)) {
      throw new FrameRefused("attribute");
    }
    const record = readFrameFactsRecord(message.facts);
    const meta = message.meta as HandoffMeta | null;
    const format = sampleFormatOf(message.sampleFormat);
    if (
      record === null ||
      meta === null ||
      typeof meta !== "object" ||
      meta.bytes !== expectedWireBytes(record, format) ||
      meta.bytes !== message.buffer.byteLength
    ) {
      throw new FrameRefused("attribute");
    }
    const aspect = aspectOf(message.aspect, meta.frame);
    const { voiLut, mask } = message;
    if (voiLut !== undefined && (!(voiLut instanceof ArrayBuffer) || voiLut.byteLength < VOI_LUT_HEADER_BYTES)) {
      throw new FrameRefused("attribute");
    }
    if (mask !== undefined && (!(mask instanceof ArrayBuffer) || mask.byteLength < MASK_HEADER_BYTES)) {
      throw new FrameRefused("attribute");
    }
    if ((voiLut !== undefined) !== (record.facts.windowSource === "voi-lut")) {
      throw new FrameRefused("attribute");
    }
    const { facts } = record;
    const code = acceptWire(message.buffer, (ticket, len) =>
      format === "u16"
        ? call("cache_frame_u16")(ticket, len, VIEWPORT_ID, facts.columns, facts.rows, index, epoch, facts.content)
        : call("cache_frame")(ticket, len, VIEWPORT_ID, facts.columns, facts.rows, index, epoch, facts.content),
    );
    if (code !== 1) throw new FrameRefused("cache");
    // The export answers 1 for an accepted wire even when the session keeps
    // nothing, a zero budget or a frame larger than the budget. Report
    // admission only for a frame the cache now holds, so a show joining this
    // prefetch falls back to a demand fetch instead of waiting for nothing.
    if (call("frame_resident")(index, epoch, facts.content, facts.columns, facts.rows) !== 1) {
      throw new FrameRefused("cache");
    }
    kept.set(index, {
      index,
      epoch,
      record,
      aspect,
      pet,
      ...(voiLut instanceof ArrayBuffer ? { voiLut } : {}),
      ...(mask instanceof ArrayBuffer ? { mask } : {}),
    });
    drainRing();
    post({ kind: "cached", id, ok: true, index, epoch, facts });
  } catch (error) {
    if (poisoned || error instanceof TrapSignal) return;
    const code = error instanceof FrameRefused ? error.code : error instanceof OcelliError ? error.code : "decode";
    post({ kind: "cached", id, ok: false, index, epoch, code });
  }
}

async function onBind(message: Record<string, unknown>): Promise<void> {
  exactKeys(message, ["kind", "id", "canvas", "width", "height", "dpr"], ["budget", "petInterpolation"]);
  const id = u32Of(message.id, "id");
  // F-301. The view's `frameBudgetBytes`, in place of the default.
  const budget = message.budget === undefined ? null : u32Of(message.budget, "budget");
  if (canvasBound) throw new OcelliError("InvalidOptions", "the render worker canvas binds once");
  const { canvas, width, height, dpr } = message;
  if (typeof canvas !== "object" || canvas === null) throw new OcelliError("InvalidValue", "bind canvas is missing");
  if (typeof width !== "number" || typeof height !== "number" || typeof dpr !== "number") {
    throw new OcelliError("InvalidValue", "bind extent is not numeric");
  }
  const { petInterpolation } = message;
  if (petInterpolation !== undefined && petInterpolation !== "linear") {
    throw new OcelliError("InvalidValue", "bind petInterpolation is not linear");
  }
  await ensureInstance();
  if (budget !== null) setFrameBudget(cacheExports(), budget);
  call("bindCpuCanvas")(canvas as OffscreenCanvas, width, height, dpr);
  // F-301. The view's invert reaches colour frames as 255 - v per channel,
  // PS3.3 C.11.6.1. The session's default draws colour as stored.
  if (call("set_colour_invert")(1) !== 1) {
    throw new OcelliError("ExportUnavailable", "the render module refused colour invert");
  }
  canvasBound = true;
  cssWidth = width;
  cssHeight = height;
  interpolatePet = petInterpolation === "linear";
  requestedDpr = dpr;
  rasterDpr = dpr;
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
  stackSeries = new Set((keys as StackFrameKey[]).map((key) => key.series));
  stackKeys = keys as StackFrameKey[];
  for (const series of stackSeries) installedSeries.add(series);
  current = null;
  lutInstalled = false;
  resizePresentationLost = false;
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
  // installed one, at the show.
  if (!showResident(cacheExports(), residency)) {
    post({ kind: "shown", id, ok: true, resident: false });
    return;
  }
  // F-301. A first prefetch of a non-resident frame caches it with no table
  // and no mask, and a table the file LUT setting dropped left its entry too,
  // so a frame with its own VOI LUT wire has it applied, or dropped, here. A
  // re-cache of a resident entry with the same content id and extent keeps
  // that entry's mask and table, and an identical accept is a session no-op.
  // A frame with no wire sends nothing: the session dropped any installed
  // table at the show, F-300's rule.
  let lut: boolean;
  try {
    lut = frame.voiLut === undefined ? false : applyFileLut(frame);
    if (frame.mask !== undefined) {
      acceptWire(frame.mask, (ticket, len) =>
        call("accept_presentation_mask")(ticket, len, true, index, stackEpoch, facts.content),
      );
    }
    presentFrame(frame, lut);
    adoptPresentation(frame, lut, false);
  } catch (error) {
    recoverPresentation();
    throw error;
  }
  post({
    kind: "shown",
    id,
    ok: true,
    resident: true,
    facts,
    lutActive: lut && callerWindow !== null,
    ...readback(),
  });
}

/** F-301. One display batch, the view's one per animation frame. */
function onDisplay(message: Record<string, unknown>): void {
  exactKeys(message, ["kind", "id", "seq", "buffer", "invert", "window", "fileLut"]);
  const id = u32Of(message.id, "id");
  const seq = u32Of(message.seq, "seq");
  if (!(message.buffer instanceof ArrayBuffer)) throw new OcelliError("InvalidValue", "display buffer is not an ArrayBuffer");
  if (typeof message.fileLut !== "boolean") throw new OcelliError("InvalidValue", "display fileLut is not a boolean");
  if (typeof message.invert !== "boolean") throw new OcelliError("InvalidValue", "display invert is not a boolean");
  const invert = message.invert;
  const bytes = new Uint8Array(message.buffer.slice(0));
  countRecords(bytes);
  const window = callerWindowOf(message.window);
  const nextLut = message.fileLut;
  const frame = current;
  if (frame === null) {
    displayBytes = bytes;
    callerInvert = invert;
    callerWindow = window;
    fileLut = nextLut;
    displaySeq = seq;
    post({ kind: "displayed", id, ok: true, seq });
    return;
  }
  let lut = lutInstalled;
  // The caller's window is refused whole while the frame's own item draws.
  if (window !== null && lut && nextLut) {
    post({ kind: "displayed", id, ok: false, seq, code: "voi-lut-active" });
    return;
  }
  const { facts } = frame.record;
  if (lut && !nextLut) {
    if (call("accept_voi_lut")(0, 0, 0, frame.index, frame.epoch, facts.content) !== 1) {
      post({ kind: "displayed", id, ok: false, seq, code: "voi-lut" });
      return;
    }
    lut = false;
    lutInstalled = false;
  }
  const previousWindow = callerWindow;
  callerWindow = window;
  const batch = concatBytes([bytes, invertFor(frame, invert), windowFor(frame, lut)]);
  if (applyBatch(batch, frame) !== countRecords(batch)) {
    callerWindow = previousWindow;
    post({ kind: "displayed", id, ok: false, seq, code: "CommitRefused" });
    return;
  }
  displayBytes = bytes;
  callerInvert = invert;
  fileLut = nextLut;
  displaySeq = seq;
  publish(frame);
  post({ kind: "displayed", id, ok: true, ...readback() });
}

function callerWindowOf(value: unknown): CallerWindow | null {
  if (value === null) return null;
  if (typeof value !== "object" || Array.isArray(value)) throw new OcelliError("InvalidValue", "display window is not an object");
  const window = value as Record<string, unknown>;
  exactKeys(window, ["center", "width", "fn"]);
  const { center, width, fn } = window;
  if (typeof center !== "number" || !Number.isFinite(center) || typeof width !== "number" || !Number.isFinite(width) || width <= 0) {
    throw new OcelliError("InvalidValue", "display window is not a finite centre and positive width");
  }
  if (fn !== null && !(VOI_FUNCTIONS as readonly unknown[]).includes(fn)) {
    throw new OcelliError("InvalidValue", "display window function is not a VOI function");
  }
  return { center, width, fn: fn as VoiFunction | null };
}

/** F-301. Blank the canvas, release the stack's series, refuse every late frame. */
function onClear(message: Record<string, unknown>): void {
  exactKeys(message, ["kind", "id"]);
  const id = u32Of(message.id, "id");
  if (canvasBound) call("clearCpuCanvas")();
  for (const series of stackSeries) call("release_series")(series);
  current = null;
  lutInstalled = false;
  resizePresentationLost = false;
  kept.clear();
  stackEpoch = 0;
  for (const wanted of latest.values()) wanted.live = false;
  if (glue !== null) drainRing();
  post({ kind: "cleared", id, ok: true });
}

/**
 * F-302. Release one cached frame by the key the view installed, and forget
 * every kept index of the current stack with that key, so a resident show
 * of it is answered not resident. The frame on screen stays drawn: the
 * session keeps its committed samples outside the cache. A band crossing's
 * `cache.pressure` leaves with the next drain.
 */
function onReleaseFrame(message: Record<string, unknown>): void {
  exactKeys(message, ["kind", "id", "series", "instance", "frame"]);
  const id = u32Of(message.id, "id");
  const key = { series: message.series as bigint, instance: message.instance as number, frame: message.frame as number };
  // `releaseFrame` checks the three before the export call.
  const released = glue !== null && releaseFrame(cacheExports(), key);
  for (const index of [...kept.keys()]) {
    const installed = stackKeys[index];
    if (installed !== undefined && installed.series === key.series && installed.instance === key.instance && installed.frame === key.frame) {
      kept.delete(index);
    }
  }
  if (glue !== null) drainRing();
  post({ kind: "released", id, ok: true, count: released ? 1 : 0 });
}

/**
 * F-302. Release every series this worker installed, of every stack, and
 * forget every kept frame. The frame on screen stays drawn. Each series
 * that held a frame pushes its `cache.released`. Afterwards only the
 * current stack's series can be cached again, since a frame of an older
 * epoch is refused stale, so the installed set shrinks to the current
 * stack's and the set stays bounded by what was installed since the last
 * release.
 */
function onRelease(message: Record<string, unknown>): void {
  exactKeys(message, ["kind", "id"]);
  const id = u32Of(message.id, "id");
  let count = 0;
  if (glue !== null) {
    for (const series of installedSeries) count += releaseSeries(cacheExports(), series);
    drainRing();
    installedSeries.clear();
    for (const series of stackSeries) installedSeries.add(series);
  }
  kept.clear();
  post({ kind: "released", id, ok: true, count });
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
  const effectiveDpr = interpolatePet && current !== null && usesLinearSampling(current) && Number.isFinite(dpr)
    ? Math.min(dpr, 1) : dpr;
  call("resizeCpuCanvas")(width, height, effectiveDpr);
  cssWidth = width;
  cssHeight = height;
  requestedDpr = dpr;
  rasterDpr = effectiveDpr;
  if (current !== null) {
    try {
      presentFrame(current, lutInstalled);
      publish(current);
    } catch (error) {
      if (interpolatePet && !poisoned) {
        resizePresentationLost = true;
        post({ kind: "presentation-lost" });
      }
      throw error;
    }
    post({ kind: "resized", id, ok: true, ...readback() });
    return;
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
      case "supersede":
        exactKeys(message, ["kind"]);
        // Preserve the generation fence, including for an old frame that
        // has not yet reached its port. Cache-only deliveries bypass it.
        for (const wanted of latest.values()) wanted.live = false;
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
      case "display":
        onDisplay(message);
        return;
      case "clear":
        onClear(message);
        return;
      case "release-frame":
        onReleaseFrame(message);
        return;
      case "release":
        onRelease(message);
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
          // F-301 AC25's memory half: the render module's linear memory in
          // bytes, null before the module loads. A count, never a pixel.
          memoryBytes: memory === null ? null : memory.memory.buffer.byteLength,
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
