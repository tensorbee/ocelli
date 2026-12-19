/**
 * The packaged stack decode worker. F-300 slices E and F, F-299's handler.
 *
 * A port of the folder viewer's decode worker reduced to a stack view's
 * needs: one lazy wasm instance of the decode module, one staged instance
 * body in its decode slot, the bounded parse run once at stage time, and
 * frames decoded from the kept parse. Not lifted: the waveform route, the
 * preset catalogue, the metadata sheet, the checks report and the test
 * probes. Samples never touch a view built here: the body is held by
 * `holdSessionBytes`, and the samples, the 76-byte facts record, the VOI LUT
 * wire, the presentation mask wire and the display aspect record are copied
 * out by `exportDecodedFrame` and `readDisplayAspectRecord`, which build
 * their one view inside `bulk.ts`.
 *
 * ## Messages, caller to worker
 *
 *   start      { kind, module, defaultWindow, fetch, ptWindow? }   once, first
 *   connect    { kind, portId, port }                       one view's port
 *   disconnect { kind, portId }
 *   fetch      { kind, id, portId, generation, url, frame, index, epoch, prefetch? }
 *   stage      { kind, id, portId, body, boundary, study, series, instance }
 *   decode     { kind, id, portId, generation, stage, frame, index, epoch }
 *   release    { kind, id, portId? }
 *   warm       { kind }                                     once, first show
 *
 * `fetch` is F-299's: the URL is fetched here, never on the main thread,
 * read with the 64 MiB cap enforced as the body arrives, and staged through
 * `stage_part10` with the identity taken from the file. A URL equal to the
 * staged one decodes with no network request. The previous body is
 * released only once the new body is complete, so a transport refusal
 * leaves it staged. `stage` and `decode` are F-202's WADO-RS route, kept.
 * A `decode` names the `stage` request it decodes from, and is refused
 * `not-staged` unless the slot still holds the body that request staged for
 * the same port, so one view never decodes a body another view's request
 * put there. `generation` is the view's request generation, assigned by the
 * pool and echoed on the frame, so the render worker can drop a late frame.
 *
 * ## Port scoping, D-36
 *
 * Every request names the port of the view it serves. A frame is posted on
 * that port only. The staged body records the ports it has served. A
 * `release` tagged with a port removes that port and releases the body only
 * when no port is left. An untagged `release` is the page-level purge and
 * releases whatever the set holds. A newer `fetch` aborts an older one only
 * when both came from the same port. A `fetch` from another port waits for
 * the one in flight to settle, so one view never aborts another's request.
 * A `disconnect` drops the port at once, so a later request naming it is
 * refused, and a queued fetch for it makes no network request.
 *
 * ## Replies, worker to caller
 *
 *   fetched  { kind, id, portId, generation, ok: true, facts, frames, modality }
 *   fetched  { kind, id, portId, generation, ok: false, refusal }
 *   staged   { kind, id, ok, frames?, modality?, code? }
 *   decoded  { kind, id, portId, generation, ok, facts?, code? }
 *   released { kind, id, released }
 *   refused  { kind, id?, portId?, generation?, code }   a fetch or other message not well formed
 *   release-refused, stage-refused, decode-refused { kind, id?, portId?, generation?, code }
 *   trap     { kind, code, portId?, generation? }   the instance trapped
 *
 * The first `trap` names the request whose export trapped, when one was
 * running, so the pool fails that request alone and routes the rest to the
 * worker it starts in this one's place.
 *
 * `facts` is a copy of the 76-byte record, read with `readFrameFacts`.
 *
 * ## Worker to render worker, on the requesting view's port
 *
 *   frame { kind, id, generation, index, epoch, frameId, buffer, meta, facts,
 *           aspect, sampleFormat, voiLut?, mask?, prefetch? }
 *           transfer [buffer, facts, voiLut?, mask?]
 *
 * F-325. `sampleFormat` names `buffer`'s wire form, `"f32"` or `"u16"`, and
 * `meta.bytes` is that wire's length. It is `"u16"` only when the decode
 * proved every sample is an exact unsigned integer in `0..=65535`, so the
 * render worker can build the compact cache entry from the words. The
 * render worker never infers the form from the length.
 *
 * F-301. A `fetch` carrying `prefetch: true` is a view's prefetch. The flag
 * is echoed on its frame and changes nothing else here, so the render
 * worker can cache that frame without displaying it whichever of the
 * frame and the pool's messages reaches it first.
 *
 * ## The trap
 *
 * Every export call is guarded. A `WebAssembly.RuntimeError` reads the
 * panic record through the two integers cached at instantiation, posts the
 * numeric code, and poisons this worker: every later message is answered
 * with the same trap and no export is called again. Nothing is posted on a
 * port, so every render worker keeps its last frame. Recovery is a new
 * worker, which the pool in `stack-workers.ts` starts.
 */

/// <reference lib="webworker" />

import {
  exportDecodedFrame,
  holdSessionBytes,
  readDisplayAspectRecord,
  type DisplayAspectRecord,
  type SessionBulkExports,
} from "./bulk.js";
import { FRAME_FACTS_BYTES, readFrameFactsRecord } from "./frame-facts.js";
import { OcelliError } from "./ocelli-error.js";
import { PANIC_FALLBACK_CODE, readPanicRecord } from "./panic.js";
import type { FetchRefusal, PercentileWindowRule, StackFetchSettings } from "./stack-workers.js";

/** The native `MAX_STAGED_BYTES`, `remote.rs`, the same 64 MiB bound. */
export const MAX_FETCH_BYTES = 64 * 1024 * 1024;
const U32_MAX = 0xffff_ffff;
const ASPECT_RECORD_BYTES = 32;

/** The decode module's wrapper exports this worker names. */
interface DecodeGlue {
  default(): Promise<{ memory: WebAssembly.Memory }>;
  install_panic_hook?(): void;
  panic_record_ptr(): number;
  panic_record_len(): number;
  alloc(len: number): number;
  bulk_ticket(): number;
  release_bulk(ticket: number): number;
  stage_body(ticket: number, len: number, boundary: string, study: string, series: string, instance: string): number;
  stage_part10(ticket: number, len: number, study: string, series: string, instance: string): number;
  staged_identity(): string;
  stage_kind(): number;
  stage_modality(): string;
  release_body(): number;
  decode_staged(frame: number, study: string, series: string, instance: string): number;
  set_window_rules(rule: number, ptEnabled: number, ptUpper: number, ptTarget: number, ptMin: number): number;
  sample_ptr(): number;
  /** F-325. The u16 wire's write address, 0 before any all-exact decode. */
  sample_u16_ptr(): number;
  /** F-325. The last decode's u16 wire length in bytes, 0 when a sample was not exact. */
  sample_bytes_u16(): number;
  facts_ptr(): number;
  mask_ptr(): number;
  mask_len(): number;
  voi_lut_ptr(): number;
  voi_lut_len(): number;
  display_aspect_staged(frame: number): number;
  display_aspect_ptr(): number;
}

type GlueName = Exclude<keyof DecodeGlue, "default">;

/** The native image refusal codes a fetch reply names as they are. */
const FETCH_CODES: ReadonlySet<string> = new Set([
  "not-part10",
  "wrong-uid",
  "frame",
  "unsupported-syntax",
  "decode",
  "attribute",
  "not-image",
  "too-large",
  "voi-lut",
  "modality-lut",
  "reconstruction-busy",
]);
/** Every stable `RemoteError` code, `remote.rs`. A foreign string is never forwarded. */
const REMOTE_CODES: ReadonlySet<string> = new Set([
  ...FETCH_CODES,
  "staged",
  "not-staged",
]);

class TrapSignal extends Error {}

/** A fetch outcome that drew nothing, carried to the reply. */
class Refused extends Error {
  constructor(readonly refusal: FetchRefusal) {
    super(refusal.code);
  }
}

interface Staged {
  /** The exact URL string a fetch staged it under, null for a `stage` body. */
  readonly url: string | null;
  readonly identity: readonly [string, string, string];
  readonly frames: number;
  readonly modality: string;
  /** The ports this body has served, D-36. */
  readonly served: Set<number>;
  /** The port and request that staged it, D2 of review pass 1. */
  readonly owner: RequestKey;
  readonly seriesId: number;
  readonly instanceId: number;
}

/** One view's request: its port and the pool's generation for it. */
interface RequestKey {
  readonly portId: number;
  readonly request: number;
}

interface FrameTarget {
  readonly id: number;
  readonly portId: number;
  readonly generation: number;
  readonly frame: number;
  readonly index: number;
  readonly epoch: number;
  /** F-301. Echoed on the frame, a prefetch the render worker caches only. */
  readonly prefetch?: boolean;
}

interface FetchJob {
  readonly id: number;
  readonly portId: number;
  readonly generation: number;
  readonly url: string;
  readonly frame: number;
  readonly index: number;
  readonly epoch: number;
  readonly prefetch: boolean;
  readonly controller: AbortController;
}

/**
 * The body read's scratch. One buffer per worker, grown to the largest body
 * this worker has read since its last release and bounded by
 * `MAX_FETCH_BYTES`, so a stack of same-shape slices allocates no body buffer
 * per slice. It is JavaScript heap that no frame budget charges, up to 64 MiB
 * per worker. A release that drops the body drops the scratch with it, and a
 * tagged release after a refused stage keeps it until the next untagged
 * purge. The stream's own
 * chunks are still the browser's. `readBody` returns a view of
 * it, and the fetch chain reads one body at a time, so no two jobs hold it at
 * once.
 */
let readScratch = new Uint8Array(0);

let moduleUrl: string | null = null;
let windowRule = 0;
/** F-303. The PET percentile rule, null when off. */
let ptWindow: PercentileWindowRule | null = null;
let fetchOptions: StackFetchSettings = { credentials: "same-origin", headers: {}, cache: "default" };
let glue: DecodeGlue | null = null;
let memory: { memory: WebAssembly.Memory } | null = null;
let instance: Promise<void> | null = null;
let panicPtr = 0;
let panicLen = 0;
let poisoned = false;
let trapCode = 0;
/** The native slot holds a body, staged or refused at stage. */
let bodyHeld = false;
let staged: Staged | null = null;
let stageCounter = 0;
const seriesIds = new Map<string, number>();
let frameId = 0;
const ports = new Map<number, MessagePort>();
/** The newest fetch per port, queued or in flight. */
const jobs = new Map<number, FetchJob>();
/** Fetches run one at a time, across ports, in arrival order. */
let fetchChain: Promise<void> = Promise.resolve();
/** The one serialized queue every export call runs in. */
let tail: Promise<void> = Promise.resolve();
/** The request whose exports are running, named by the first trap. */
let active: { readonly portId: number; readonly generation: number } | null = null;

function post(message: unknown): void {
  self.postMessage(message);
}

function enqueue(operation: () => Promise<void> | void): Promise<void> {
  const next = tail.then(operation);
  tail = next.catch(() => undefined);
  return next;
}

/** Poison the instance. No export is called here, ever. */
function takeTrap(): void {
  poisoned = true;
  const record = memory === null ? null : readPanicRecord(memory, panicPtr, panicLen);
  trapCode = record === null ? PANIC_FALLBACK_CODE : record.code;
  staged = null;
  bodyHeld = false;
  for (const job of jobs.values()) job.controller.abort();
  jobs.clear();
  post(active === null ? { kind: "trap", code: trapCode } : { kind: "trap", code: trapCode, ...active });
}

/** Call one export through the trap guard. */
function call<K extends GlueName>(name: K): NonNullable<DecodeGlue[K]> {
  const loaded = glue;
  if (loaded === null || !Object.hasOwn(loaded, name) || typeof loaded[name] !== "function") {
    throw new OcelliError("ExportUnavailable", `the decode module has no ${name} export`);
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
  }) as unknown as NonNullable<DecodeGlue[K]>;
}

async function ensureInstance(): Promise<void> {
  if (instance === null) {
    instance = (async () => {
      if (moduleUrl === null) {
        throw new OcelliError("CoreLoadFailed", "the decode worker was not started");
      }
      try {
        glue = (await import(/* @vite-ignore */ moduleUrl)) as DecodeGlue;
        memory = await glue.default();
      } catch (error) {
        if (error instanceof WebAssembly.RuntimeError) takeTrap();
        throw new OcelliError("CoreLoadFailed", "the decode module did not load", { cause: error });
      }
      if (Object.hasOwn(glue, "install_panic_hook")) call("install_panic_hook")();
      panicPtr = call("panic_record_ptr")();
      panicLen = call("panic_record_len")();
      const rules: [number, number, number, number, number] =
        ptWindow === null
          ? [windowRule, 0, 0, 0, 0]
          : [windowRule, 1, ptWindow.upper, ptWindow.sampleTarget, ptWindow.minCount];
      if (call("set_window_rules")(...rules) !== 1) {
        throw new OcelliError("InvalidValue", "the decode module refused the window rules");
      }
    })();
    // A load failure stays retryable, the `CoreLoadFailed` rule.
    instance.catch(() => {
      if (!poisoned) instance = null;
    });
  }
  return instance;
}

function bulkExports(): SessionBulkExports {
  const loaded = memory;
  if (loaded === null) throw new OcelliError("CoreLoadFailed", "the decode module is not loaded");
  return {
    memory: loaded.memory,
    alloc: (len: number) => {
      const pointer = call("alloc")(len);
      if (pointer !== 0) bodyHeld = true;
      return pointer;
    },
    bulk_ticket: () => call("bulk_ticket")(),
    release_bulk: (ticket: number) => call("release_bulk")(ticket),
    commit_frame: () => 0,
  };
}

/** Retire the staged body and any outstanding slot. Only 1 confirms. */
function releaseBody(): void {
  if (!bodyHeld) {
    staged = null;
    return;
  }
  if (call("release_body")() !== 1) {
    throw new OcelliError("ExportUnavailable", "release_body did not confirm the retirement");
  }
  bodyHeld = false;
  staged = null;
}

function u32Of(value: unknown, name: string): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 0 || value > U32_MAX) {
    throw new OcelliError("InvalidValue", `decode worker ${name} is not a u32`);
  }
  return value;
}

function exactKeys(data: Record<string, unknown>, keys: readonly string[], optional: readonly string[] = []): void {
  for (const key of Object.keys(data)) {
    if (!keys.includes(key) && !optional.includes(key)) {
      throw new OcelliError("UnknownOption", `decode worker message has no field ${JSON.stringify(key)}`);
    }
  }
}

function portOf(value: unknown): number {
  const portId = u32Of(value, "portId");
  if (!ports.has(portId)) {
    throw new OcelliError("InvalidValue", "the decode worker holds no port with that id");
  }
  return portId;
}

function nativeCode(error: unknown): string {
  if (typeof error === "string" && REMOTE_CODES.has(error)) return error;
  return "decode";
}

/** Copy one native wire range out, after checking it lies in memory. */
function copyRange(pointer: number, length: number): ArrayBuffer {
  const loaded = memory;
  if (loaded === null) throw "attribute";
  const end = pointer + length;
  if (
    !Number.isSafeInteger(pointer) ||
    pointer <= 0 ||
    pointer > U32_MAX ||
    !Number.isSafeInteger(end) ||
    end > loaded.memory.buffer.byteLength
  ) {
    throw "attribute";
  }
  return exportDecodedFrame(loaded, pointer, length);
}

/** Strict scalar companion, the folder viewer's rule. No aspect arithmetic. */
function readAspect(frame: number): DisplayAspectRecord {
  const length = call("display_aspect_staged")(frame);
  if (length !== ASPECT_RECORD_BYTES || memory === null) throw "attribute";
  const pointer = call("display_aspect_ptr")();
  let aspect: DisplayAspectRecord;
  try {
    aspect = readDisplayAspectRecord(memory, pointer, length);
  } catch {
    throw "attribute";
  }
  if (
    !Number.isFinite(aspect.rowStep) ||
    aspect.rowStep <= 0 ||
    !Number.isFinite(aspect.columnStep) ||
    aspect.columnStep <= 0 ||
    aspect.sourceFrame !== (aspect.source === 2 ? frame : 0) ||
    (aspect.source === 4) !== (aspect.status === 3) ||
    (aspect.status !== 0 && (aspect.rowStep !== 1 || aspect.columnStep !== 1))
  ) {
    throw "attribute";
  }
  return aspect;
}

/**
 * Decode one frame of the staged body and post it on the requesting port.
 * Returns a copy of the facts record for the caller's reply.
 */
function decodeAndPost(target: FrameTarget): { facts: ArrayBuffer; frames: number; modality: string } {
  const current = staged;
  if (current === null) throw "not-staged";
  const port = ports.get(target.portId);
  if (port === undefined) throw new OcelliError("InvalidValue", "the requesting port is gone");
  const [study, series, instanceUid] = current.identity;
  const sampleLen = call("decode_staged")(target.frame, study, series, instanceUid);
  // F-325. The decode proved, in the same call, whether every sample is an
  // exact unsigned integer. When it did, the u16 wire is half the f32 wire
  // and the render worker builds its compact cache entry from the words with
  // no eligibility pass. The two lengths are cross-checked here: a u16
  // length that is not exactly half the f32 one would send a wire the render
  // worker's own rule refuses, so the f32 samples are sent instead.
  const u16Len = call("sample_bytes_u16")();
  const useU16 = u16Len !== 0 && sampleLen % 2 === 0 && u16Len === sampleLen / 2;
  const samples = useU16
    ? copyRange(call("sample_u16_ptr")(), u16Len)
    : copyRange(call("sample_ptr")(), sampleLen);
  const sampleFormat = useU16 ? "u16" : "f32";
  const record = copyRange(call("facts_ptr")(), FRAME_FACTS_BYTES);
  const read = readFrameFactsRecord(record);
  if (read === null || read.sampleLen !== sampleLen) throw "attribute";
  const maskLen = call("mask_len")();
  const mask = maskLen > 0 ? copyRange(call("mask_ptr")(), maskLen) : null;
  const voiLen = call("voi_lut_len")();
  const voiLut = voiLen > 0 ? copyRange(call("voi_lut_ptr")(), voiLen) : null;
  // A VOI LUT frame without its wire, or a wire beside another stage 2, is
  // not posted: the render worker would draw a stage 2 the facts do not name.
  if ((voiLut !== null) !== (read.facts.windowSource === "voi-lut")) throw "attribute";
  const aspect = readAspect(target.frame);
  const forCaller = record.slice(0);
  frameId = frameId >= U32_MAX ? 1 : frameId + 1;
  const message: Record<string, unknown> = {
    kind: "frame",
    id: target.id,
    generation: target.generation,
    index: target.index,
    epoch: target.epoch,
    frameId,
    buffer: samples,
    meta: { series: current.seriesId, instance: current.instanceId, frame: target.frame, bytes: samples.byteLength },
    sampleFormat,
    facts: record,
    aspect,
  };
  if (current.modality.trim() === "PT") message.pet = true;
  const transfer: Transferable[] = [samples, record];
  if (voiLut !== null) {
    message.voiLut = voiLut;
    transfer.push(voiLut);
  }
  if (mask !== null) {
    message.mask = mask;
    transfer.push(mask);
  }
  if (target.prefetch === true) message.prefetch = true;
  current.served.add(target.portId);
  port.postMessage(message, transfer);
  return { facts: forCaller, frames: current.frames, modality: current.modality };
}

/** Install a newly staged body's bookkeeping after the native stage. */
function recordStage(url: string | null, frames: number, owner: RequestKey): void {
  if (call("stage_kind")() !== 0) {
    // F-300 drops the waveform route, so a staged waveform is not an image.
    releaseBody();
    throw "not-image";
  }
  const wire = call("staged_identity")();
  const parts = typeof wire === "string" ? wire.split("\\") : [];
  if (parts.length !== 3 || parts.some((part) => part.length === 0)) {
    releaseBody();
    throw "wrong-uid";
  }
  const [study, series, instanceUid] = parts as [string, string, string];
  const modality = call("stage_modality")();
  stageCounter = stageCounter >= U32_MAX ? 1 : stageCounter + 1;
  if (!seriesIds.has(series)) seriesIds.set(series, seriesIds.size + 1);
  staged = {
    url,
    identity: [study, series, instanceUid],
    frames,
    modality: typeof modality === "string" ? modality : "",
    served: new Set([owner.portId]),
    owner,
    seriesId: seriesIds.get(series) ?? 0,
    instanceId: stageCounter,
  };
}

/** Hold `body` in the slot and stage it through `stage`. A refusal releases it. */
function stageHeld(body: Uint8Array, stage: (ticket: number, len: number) => number): number {
  releaseBody();
  const ticket = holdSessionBytes(bulkExports(), body, 0);
  if (ticket === 0) {
    releaseBody();
    throw new OcelliError("AllocationRefused", "the decode slot refused the body");
  }
  try {
    return stage(ticket, body.byteLength);
  } catch (error) {
    // Nothing is staged after a refused stage, and the next request for
    // the same URL fetches again.
    if (!poisoned) releaseBody();
    throw error;
  }
}

async function readBody(job: FetchJob): Promise<Uint8Array> {
  const { signal } = job.controller;
  let response: Response;
  try {
    response = await fetch(job.url, {
      credentials: fetchOptions.credentials,
      headers: fetchOptions.headers,
      cache: fetchOptions.cache,
      signal,
    });
  } catch {
    throw new Refused(signal.aborted ? { code: "aborted" } : { code: "network" });
  }
  const cancel = async (): Promise<void> => {
    try {
      await response.body?.cancel();
    } catch {
      // The refusal stands whatever the cancel answers.
    }
  };
  if (!response.ok) {
    await cancel();
    throw new Refused({ code: "http", status: response.status });
  }
  const declared = response.headers.get("content-length");
  if (declared !== null && Number(declared) > MAX_FETCH_BYTES) {
    await cancel();
    throw new Refused({ code: "too-large" });
  }
  const body = response.body;
  if (body === null) return new Uint8Array(0);
  const reader = body.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      total += value.byteLength;
      if (total > MAX_FETCH_BYTES) {
        await reader.cancel().catch(() => undefined);
        throw new Refused({ code: "too-large" });
      }
      chunks.push(value);
    }
  } catch (error) {
    if (error instanceof Refused) throw error;
    throw new Refused(signal.aborted ? { code: "aborted" } : { code: "network" });
  }
  // One scratch per worker, grown once: a same-shape stack allocates no
  // second body buffer per slice.
  if (readScratch.byteLength < total) readScratch = new Uint8Array(total);
  const whole = readScratch.subarray(0, total);
  let offset = 0;
  for (const chunk of chunks) {
    whole.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return whole;
}

function fetchRefusal(error: unknown): FetchRefusal {
  if (error instanceof Refused) return error.refusal;
  if (typeof error === "string" && FETCH_CODES.has(error)) {
    return { code: error } as FetchRefusal;
  }
  return { code: "decode" };
}

async function runFetch(job: FetchJob): Promise<void> {
  // A port disconnected after the request was queued makes no request.
  const aborted = (): void => {
    if (job.controller.signal.aborted || !ports.has(job.portId)) throw new Refused({ code: "aborted" });
  };
  const key = { portId: job.portId, generation: job.generation };
  try {
    aborted();
    let body: Uint8Array | null = null;
    if (staged === null || staged.url !== job.url) {
      body = await readBody(job);
      aborted();
    }
    await enqueue(async () => {
      aborted();
      active = key;
      try {
        await ensureInstance();
        if (body !== null || staged === null || staged.url !== job.url) {
          if (body === null) body = await readBody(job);
          const whole = body;
          const frames = stageHeld(whole, (ticket, len) => call("stage_part10")(ticket, len, "", "", ""));
          recordStage(job.url, frames, { portId: job.portId, request: job.id });
        }
        const decoded = decodeAndPost(job);
        post({ kind: "fetched", id: job.id, ...key, ok: true, ...decoded });
      } finally {
        if (!poisoned) active = null;
      }
    });
  } catch (error) {
    if (!poisoned && !(error instanceof TrapSignal)) {
      post({ kind: "fetched", id: job.id, ...key, ok: false, refusal: fetchRefusal(error) });
    }
  } finally {
    if (jobs.get(job.portId) === job) jobs.delete(job.portId);
  }
}

function onFetch(data: Record<string, unknown>): void {
  exactKeys(data, ["kind", "id", "portId", "generation", "url", "frame", "index", "epoch"], ["prefetch"]);
  const id = u32Of(data.id, "id");
  if (data.prefetch !== undefined && data.prefetch !== true) {
    throw new OcelliError("InvalidValue", "fetch prefetch is not true");
  }
  const portId = portOf(data.portId);
  const generation = u32Of(data.generation, "generation");
  if (typeof data.url !== "string") throw new OcelliError("InvalidValue", "fetch url is not a string");
  let parsed: URL;
  try {
    parsed = new URL(data.url);
  } catch {
    throw new OcelliError("InvalidValue", "fetch url is not absolute");
  }
  if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
    throw new OcelliError("InvalidValue", "fetch url is not http or https");
  }
  const job: FetchJob = {
    id,
    portId,
    generation,
    url: data.url,
    frame: u32Of(data.frame, "frame"),
    index: u32Of(data.index, "index"),
    epoch: u32Of(data.epoch, "epoch"),
    prefetch: data.prefetch === true,
    controller: new AbortController(),
  };
  // Same port only: a newer request from this view supersedes its older
  // one. Another view's request is never aborted here.
  jobs.get(portId)?.controller.abort();
  jobs.set(portId, job);
  fetchChain = fetchChain.then(() => runFetch(job));
}

async function onStage(data: Record<string, unknown>): Promise<void> {
  exactKeys(data, ["kind", "id", "portId", "body", "boundary", "study", "series", "instance"]);
  const id = u32Of(data.id, "id");
  const portId = portOf(data.portId);
  if (!(data.body instanceof ArrayBuffer)) throw new OcelliError("InvalidValue", "stage body is not an ArrayBuffer");
  for (const name of ["boundary", "study", "series", "instance"]) {
    if (typeof data[name] !== "string") throw new OcelliError("InvalidValue", `stage ${name} is not a string`);
  }
  const body = data.body;
  const [boundary, study, series, instanceUid] = [data.boundary, data.study, data.series, data.instance] as string[];
  try {
    if (body.byteLength > MAX_FETCH_BYTES) throw "too-large";
    await ensureInstance();
    const frames = stageHeld(new Uint8Array(body), (ticket, len) =>
      call("stage_body")(ticket, len, boundary ?? "", study ?? "", series ?? "", instanceUid ?? ""),
    );
    recordStage(null, frames, { portId, request: id });
    post({ kind: "staged", id, ok: true, frames, modality: staged?.modality ?? "" });
  } catch (error) {
    if (poisoned || error instanceof TrapSignal) return;
    post({ kind: "staged", id, ok: false, code: error instanceof OcelliError ? error.code : nativeCode(error) });
  }
}

function onDecode(data: Record<string, unknown>): void {
  exactKeys(data, ["kind", "id", "portId", "generation", "stage", "frame", "index", "epoch"]);
  const target: FrameTarget = {
    id: u32Of(data.id, "id"),
    portId: portOf(data.portId),
    generation: u32Of(data.generation, "generation"),
    frame: u32Of(data.frame, "frame"),
    index: u32Of(data.index, "index"),
    epoch: u32Of(data.epoch, "epoch"),
  };
  const stageId = u32Of(data.stage, "stage");
  const key = { portId: target.portId, generation: target.generation };
  active = key;
  try {
    // The slot must hold the body this port's own `stage` request put
    // there. Another view's stage or fetch may have replaced it since.
    const owner = staged?.owner;
    if (staged === null || staged.url !== null || owner?.portId !== target.portId || owner.request !== stageId) {
      throw "not-staged";
    }
    const decoded = decodeAndPost(target);
    post({ kind: "decoded", id: target.id, ...key, ok: true, facts: decoded.facts });
  } catch (error) {
    if (poisoned || error instanceof TrapSignal) return;
    post({
      kind: "decoded",
      id: target.id,
      ...key,
      ok: false,
      code: error instanceof OcelliError ? error.code : nativeCode(error),
    });
  } finally {
    if (!poisoned) active = null;
  }
}

/** A tagged release drops one port, an untagged one purges. */
function onRelease(data: Record<string, unknown>): void {
  exactKeys(data, ["kind", "id"], ["portId"]);
  const id = u32Of(data.id, "id");
  const tagged = data.portId !== undefined;
  const portId = tagged ? u32Of(data.portId, "portId") : 0;
  post({ kind: "released", id, released: releaseFor(tagged ? portId : null) });
}

/** Remove `portId` from the served set, or every port for null. */
function releaseFor(portId: number | null): boolean {
  // An untagged release is the page-level purge, so the read scratch goes
  // even when a refused stage left nothing to release.
  if (portId === null) readScratch = new Uint8Array(0);
  if (staged === null && !bodyHeld) return false;
  if (portId !== null && staged !== null) {
    staged.served.delete(portId);
    if (staged.served.size > 0) return false;
  }
  releaseBody();
  // The body is gone, so the read scratch sized to it goes too, and a worker
  // between studies keeps no copy of the largest body it ever read.
  readScratch = new Uint8Array(0);
  return true;
}

function onConnect(data: Record<string, unknown>): void {
  exactKeys(data, ["kind", "portId", "port"]);
  const portId = u32Of(data.portId, "portId");
  const port = data.port;
  if (typeof port !== "object" || port === null || typeof (port as MessagePort).postMessage !== "function") {
    throw new OcelliError("InvalidValue", "connect port is not a MessagePort");
  }
  if (ports.has(portId)) throw new OcelliError("InvalidValue", "the port id is already connected");
  ports.set(portId, port as MessagePort);
}

function abortPort(portId: number | null): void {
  for (const [owner, job] of jobs) {
    if (portId === null || owner === portId) job.controller.abort();
  }
}

/** An integer from 1 to 2^32 - 1, a count the decode module takes as u32. */
function countInRange(value: unknown): boolean {
  return typeof value === "number" && Number.isInteger(value) && value >= 1 && value <= U32_MAX;
}

function onStart(data: Record<string, unknown>): void {
  exactKeys(data, ["kind", "module", "defaultWindow", "fetch"], ["ptWindow"]);
  if (moduleUrl !== null) throw new OcelliError("InvalidOptions", "the decode worker is already started");
  if (typeof data.module !== "string" || data.module.length === 0) {
    throw new OcelliError("InvalidValue", "start module is not a URL");
  }
  if (data.defaultWindow !== "auto" && data.defaultWindow !== "range") {
    throw new OcelliError("InvalidValue", "start defaultWindow is not auto or range");
  }
  const options = data.fetch as StackFetchSettings;
  if (options === null || typeof options !== "object") {
    throw new OcelliError("InvalidValue", "start fetch options are missing");
  }
  // F-303. The pool checked the rule before this worker started, and the
  // ranges are checked again here before anything is stored. The decode
  // module cannot be relied on for them: its u32 parameters take a JS
  // number through ToInt32, so 2.5, 2^32 + 5 and -1 would arrive as 2, 5
  // and 2^32 - 1, each a valid count.
  const rule = data.ptWindow as Partial<Record<keyof PercentileWindowRule, unknown>> | null | undefined;
  if (
    rule !== undefined &&
    rule !== null &&
    (typeof rule !== "object" ||
      typeof rule.upper !== "number" ||
      !(rule.upper > 0 && rule.upper <= 1) ||
      !countInRange(rule.sampleTarget) ||
      !countInRange(rule.minCount))
  ) {
    throw new OcelliError("InvalidValue", "start ptWindow is not a percentile window rule");
  }
  moduleUrl = data.module;
  windowRule = data.defaultWindow === "range" ? 1 : 0;
  ptWindow =
    rule === undefined || rule === null
      ? null
      : { upper: rule.upper as number, sampleTarget: rule.sampleTarget as number, minCount: rule.minCount as number };
  fetchOptions = { credentials: options.credentials, headers: { ...options.headers }, cache: options.cache };
}

function correlation(data: unknown): number | null {
  if (data !== null && typeof data === "object" && !Array.isArray(data)) {
    const id = (data as { id?: unknown }).id;
    if (typeof id === "number" && Number.isSafeInteger(id) && id >= 0 && id <= U32_MAX) return id;
  }
  return null;
}

/**
 * The reply kind of a refused message. Only a `fetch`, or a message whose
 * kind is unreadable, is answered `refused`, the one kind the pool settles
 * a fetch with. `release`, `stage` and `decode` refusals carry their own
 * kind, so no other request's id or generation can settle a fetch.
 */
function refusalKind(data: unknown): string {
  const kind = data !== null && typeof data === "object" ? (data as { kind?: unknown }).kind : undefined;
  if (kind === "release" || kind === "stage" || kind === "decode") return `${kind}-refused`;
  return "refused";
}

function refuseMessage(data: unknown, error: unknown): void {
  if (poisoned || error instanceof TrapSignal) return;
  const code = error instanceof OcelliError ? error.code : nativeCode(error);
  const id = correlation(data);
  const kind = refusalKind(data);
  const reply: Record<string, unknown> = id === null ? { kind, code } : { kind, id, code };
  // A request's port and generation name it to the pool, so its promise settles.
  const request = data as { portId?: unknown; generation?: unknown } | null;
  if (
    id !== null &&
    typeof request?.portId === "number" &&
    Number.isSafeInteger(request.portId) &&
    typeof request.generation === "number" &&
    Number.isSafeInteger(request.generation)
  ) {
    reply.portId = request.portId;
    reply.generation = request.generation;
  }
  post(reply);
}

function dispatch(data: unknown): void {
  if (poisoned) {
    post({ kind: "trap", code: trapCode });
    return;
  }
  try {
    if (data === null || typeof data !== "object" || Array.isArray(data)) {
      throw new OcelliError("InvalidOptions", "decode worker message is not an options object");
    }
    const message = data as Record<string, unknown>;
    switch (message.kind) {
      case "start":
        onStart(message);
        return;
      case "warm":
        // Import and instantiate the decode module now, so the first fetch
        // does not pay for it. No frame body is fetched or staged.
        // The serialized queue keeps `active` untouched, and a failure stays
        // retryable through `ensureInstance`'s own rule.
        exactKeys(message, ["kind"]);
        void enqueue(ensureInstance).catch(() => undefined);
        return;
      case "connect":
        onConnect(message);
        return;
      case "disconnect": {
        exactKeys(message, ["kind", "portId"]);
        const portId = u32Of(message.portId, "portId");
        abortPort(portId);
        // The port goes now, so no later request can name it. Its share of
        // the staged body is released in turn with the export calls.
        ports.get(portId)?.close();
        ports.delete(portId);
        void enqueue(() => {
          releaseFor(portId);
        }).catch((error: unknown) => refuseMessage(null, error));
        return;
      }
      case "fetch":
        onFetch(message);
        return;
      case "release": {
        // A malformed release is refused before it aborts anything.
        exactKeys(message, ["kind", "id"], ["portId"]);
        u32Of(message.id, "id");
        if (message.portId !== undefined) u32Of(message.portId, "portId");
        const tagged = message.portId;
        abortPort(tagged === undefined ? null : typeof tagged === "number" ? tagged : -1);
        void enqueue(() => onRelease(message)).catch((error: unknown) => refuseMessage(message, error));
        return;
      }
      case "stage":
        void enqueue(() => onStage(message)).catch((error: unknown) => refuseMessage(message, error));
        return;
      case "decode":
        void enqueue(() => onDecode(message)).catch((error: unknown) => refuseMessage(message, error));
        return;
      default:
        throw new OcelliError("InvalidOptions", "unknown decode worker message kind");
    }
  } catch (error) {
    refuseMessage(data, error);
  }
}

self.onmessage = (event: MessageEvent<unknown>): void => {
  dispatch(event.data);
};
