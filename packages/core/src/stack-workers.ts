/**
 * The packaged stack workers' main-thread half. F-300 and F-299.
 *
 * One decode pool per page, shared by every view, and one render worker per
 * view, deviation D-36: the render module's session is one singleton per
 * wasm instance, so one render worker draws one canvas, while the decode
 * instances are shared so the instance count does not grow with the view
 * count. `openStackDecodePool` starts the pool once. A view starts its own
 * render worker with `startStackRenderWorker` and joins it to the pool with
 * `connectStackRenderWorker`, which creates one `MessageChannel` per decode
 * worker and tags each decode end with the view's port id. A decode worker
 * posts a frame only on the port that requested it, so one view never
 * commits another view's frame.
 *
 * Every request a view posts gets a generation that only grows per port
 * id, and the render worker is told it before the decode worker is, so the
 * render worker presents only the frame of the view's newest request.
 *
 * ## A decode worker's trap, F-300 AC16
 *
 * The pool listens to every decode worker. On its first `trap` the pool
 * terminates it, fails the request the trap names with refusal `trap`, on
 * that request's own promise and to that view's render worker, starts a
 * new worker in the same slot, connects every live view to it, and posts
 * the trapped worker's other pending requests to the new worker, so a
 * queued request of another view still draws. A trap that names no request
 * fails every pending request of that worker, since none can be told apart.
 * There is no respawn budget: each trap fails the request it names, which is
 * never posted again, so a file that traps costs one trap per request for
 * it. A caller must not retry a `trap` refusal automatically.
 *
 * Every `postStackFetch` promise settles: with the decode worker's answer,
 * with `refused` when the worker refused that fetch message itself, by its
 * port id and generation, with `trap`,
 * or with `aborted` when the pool closes or the view disconnects first.
 *
 * `@ocelli/core` imports no wasm glue statically. The caller names both
 * module URLs, `@ocelli/wasm`'s `dist/ocelli_wasm.js` for the render worker
 * and `dist/decode/ocelli_wasm.js` for the decode workers, served
 * same-origin. Every option is checked before any worker starts.
 *
 * The worker message protocol is internal and its message table lives in
 * the header of `stack-decode.worker.ts`, its one home. It is not exported, so F-301 may
 * extend it.
 */

import { OcelliError } from "./ocelli-error.js";
import {
  FRAME_SOURCE_KEYS,
  PERCENTILE_WINDOW_RULE_KEYS,
  STACK_FETCH_OPTION_KEYS,
  STACK_MODULE_URL_KEYS,
  STACK_WORKER_OPTION_KEYS,
  refuseUnknownOptions,
} from "./options.js";
import { openDecodePool } from "./pool.js";

/** The two module URLs the caller serves same-origin. */
export interface StackModuleUrls {
  /** URL of `@ocelli/wasm`'s `dist/ocelli_wasm.js`. */
  readonly render: string;
  /** URL of `@ocelli/wasm`'s `dist/decode/ocelli_wasm.js`. */
  readonly decode: string;
}

/**
 * The window a frame without a window pair gets. `auto` is the automatic
 * LINEAR_EXACT window, falling back to the range window when it refuses.
 * `range` is the minimum-to-maximum window over the frame's post-modality
 * values. A frame's own pair wins over either rule.
 */
export type DefaultWindowRule = "auto" | "range";

/**
 * F-303. The PET percentile window's rule, the migration target's own.
 *
 * For a frame whose Modality is `PT`, the decode worker samples every
 * `max(1, floor(pixels / sampleTarget))`th post-modality value from the
 * first, keeps the finite positive ones, and, when at least `minCount` are
 * kept, takes the value at index `min(n - 1, floor(n * upper))` of their
 * ascending order as the window width, with half of it as the centre,
 * drawn LINEAR_EXACT. It wins over the frame's own window values. A frame
 * with a VOI LUT keeps its VOI LUT, and a frame with too few positive
 * values falls back to the frame's own pair, then `defaultWindow`.
 */
export interface PercentileWindowRule {
  /** The upper percentile as a fraction, in (0, 1]. The incumbent's 0.995. */
  readonly upper: number;
  /** An integer from 1 to 2^32 - 1. The incumbent's 200000. */
  readonly sampleTarget: number;
  /** An integer from 1 to 2^32 - 1. The incumbent's 10. */
  readonly minCount: number;
}

/** F-303. The incumbent viewer's PET window rule. */
export const INCUMBENT_PET_WINDOW: PercentileWindowRule = Object.freeze({
  upper: 0.995,
  sampleTarget: 200_000,
  minCount: 10,
});

/** How the decode workers fetch a `FrameSource`, F-299. */
export interface StackFetchOptions {
  /** Default `"same-origin"`. */
  readonly credentials?: "same-origin" | "include" | "omit";
  readonly headers?: Readonly<Record<string, string>>;
  /** Default `"default"`, the browser's own HTTP cache behaviour. */
  readonly cache?: RequestCache;
}

/** One frame of one Part 10 file by URL, F-299. */
export interface FrameSource {
  /** Absolute `http:` or `https:`, or relative to `document.baseURI`. */
  readonly url: string;
  /** 0-based frame index into the file, the incumbent loader's `frame=`. */
  readonly frame: number;
}

/** Why a fetch drew nothing. The decode codes are `RemoteError`'s. */
export type FetchRefusal =
  | { readonly code: "http"; readonly status: number }
  | { readonly code: "network" }
  | { readonly code: "too-large" }
  | { readonly code: "aborted" }
  /**
   * The decode worker serving the request trapped. The pool replaced it.
   * A caller never retries this automatically: the same file may trap the
   * replacement too.
   */
  | { readonly code: "trap" }
  /** The decode worker refused the request message itself, by `OcelliError` code. */
  | { readonly code: "refused"; readonly reason: string }
  | {
      readonly code:
        | "not-part10"
        | "wrong-uid"
        | "frame"
        | "unsupported-syntax"
        | "decode"
        | "attribute"
        | "not-image"
        /** A colour frame carries a VOI LUT Sequence, PS3.3 C.11.2, which a colour frame cannot apply. */
        | "voi-lut"
        /** A colour frame carries a Modality LUT Sequence, PS3.3 C.11.1, which a colour frame cannot apply. */
        | "modality-lut";
    }
  /**
   * Every JPEG XL reconstruction workspace in the decode worker was in use.
   * The file stays staged, so retrying the same request decodes it with no
   * network request.
   */
  | { readonly code: "reconstruction-busy" };

export interface StackWorkerOptions {
  readonly modules: StackModuleUrls;
  /** Integer 1 to 4, default `min(navigator.hardwareConcurrency || 1, 4)`. */
  readonly decodeWorkers?: number;
  /** Default `"auto"`. */
  readonly defaultWindow?: DefaultWindowRule;
  /** F-303. The PET percentile window. Default `null`, off. */
  readonly ptWindow?: PercentileWindowRule | null;
  /**
   * Starts decode worker `index`, for a host that builds its own workers.
   * Each must come from the same `@ocelli/core` build as the view's render
   * worker, because the frame message's `sampleFormat` field is required.
   */
  readonly decodeWorker?: (index: number) => Worker;
  readonly fetch?: StackFetchOptions;
}

/** The page's one decode pool, shared by every view, D-36. */
export interface StackDecodePool {
  /** The render URL is what each view's render worker loads. */
  readonly modules: StackModuleUrls;
  /** Decode workers in the pool. */
  readonly size: number;
  /** Terminates the decode workers. Views are the caller's. */
  close(): void;
  /**
   * F-302. The page-level purge: every decode worker drops its staged
   * body, whichever views it served, and aborts every fetch in flight, so
   * a `show` waiting on one resolves `refused` `aborted`. Resolves the
   * number of workers that held a body. A closed pool resolves 0.
   */
  releaseBodies(): Promise<number>;
}

/** How one posted fetch ended. Internal to `@ocelli/core`. */
export type StackFetchOutcome =
  | {
      readonly ok: true;
      readonly facts: ArrayBuffer;
      readonly frames: number;
      readonly modality: string;
    }
  | { readonly ok: false; readonly refusal: FetchRefusal };

/** One view's connection to the pool. Internal to `@ocelli/core`. */
export interface StackPoolLink {
  readonly portId: number;
  disconnect(): void;
}

/**
 * The fetch defaults the decode workers apply, written once here and sent
 * whole in each worker's start message.
 */
export interface StackFetchSettings {
  readonly credentials: "same-origin" | "include" | "omit";
  readonly headers: Readonly<Record<string, string>>;
  readonly cache: RequestCache;
}

/**
 * The incumbent's ceiling, inventory section 2, below `MAX_DECODE_WORKERS`.
 * Internal to `@ocelli/core`, the plan's public listing does not name it.
 */
export const MAX_STACK_DECODE_WORKERS = 4;

const CREDENTIALS = ["same-origin", "include", "omit"] as const;
const CACHE_MODES: readonly string[] = [
  "default",
  "no-store",
  "reload",
  "no-cache",
  "force-cache",
  "only-if-cached",
];
const WINDOW_RULES: readonly string[] = ["auto", "range"];
const U32_MAX = 0xffff_ffff;

interface LinkState {
  readonly portId: number;
  readonly render: Worker;
  generation: number;
  connected: boolean;
}

interface Pending {
  readonly message: Readonly<Record<string, unknown>>;
  readonly link: LinkState;
  readonly resolve: (outcome: StackFetchOutcome) => void;
}

interface Slot {
  worker: Worker | null;
  /** Posted and not yet answered, keyed by port id and generation. */
  pending: Map<string, Pending>;
  /**
   * F-301. Posted releases not yet answered, keyed by release id. F-302:
   * settled true only by a `released` reply that released a body.
   */
  releases: Map<number, (released: boolean) => void>;
}

interface PoolState {
  readonly slots: Slot[];
  readonly links: Map<number, LinkState>;
  readonly start: (index: number) => Worker;
  closed: boolean;
  /** F-301. The last release id, so a `released` reply names its release. */
  lastRelease: number;
  /** True until the first show warms slot 0, false when a custom factory owns it. */
  warm: boolean;
}

const pools = new WeakMap<StackDecodePool, PoolState>();
/** Port ids are never reused in a realm, so a late frame names no new view. */
let lastPortId = 0;

function invalid(message: string): OcelliError {
  return new OcelliError("InvalidValue", message);
}

function moduleUrls(value: unknown): StackModuleUrls {
  refuseUnknownOptions("StackModuleUrls", value, STACK_MODULE_URL_KEYS);
  const urls = value as { render?: unknown; decode?: unknown };
  if (typeof urls.render !== "string" || urls.render.length === 0) {
    throw invalid("modules.render is not a module URL");
  }
  if (typeof urls.decode !== "string" || urls.decode.length === 0) {
    throw invalid("modules.decode is not a module URL");
  }
  return Object.freeze({ render: urls.render, decode: urls.decode });
}

/** Check `StackFetchOptions` and fill its defaults. Throws before any fetch. */
export function resolveFetchOptions(value: unknown): StackFetchSettings {
  if (value === undefined) {
    return { credentials: "same-origin", headers: {}, cache: "default" };
  }
  refuseUnknownOptions("StackFetchOptions", value, STACK_FETCH_OPTION_KEYS);
  const options = value as { credentials?: unknown; headers?: unknown; cache?: unknown };
  const credentials = options.credentials ?? "same-origin";
  if (!(CREDENTIALS as readonly unknown[]).includes(credentials)) {
    throw invalid("fetch.credentials is not same-origin, include or omit");
  }
  const cache = options.cache ?? "default";
  if (typeof cache !== "string" || !CACHE_MODES.includes(cache)) {
    throw invalid("fetch.cache is not a RequestCache mode");
  }
  const headers: Record<string, string> = {};
  if (options.headers !== undefined) {
    if (options.headers === null || typeof options.headers !== "object" || Array.isArray(options.headers)) {
      throw new OcelliError("InvalidOptions", "fetch.headers is not a record of strings");
    }
    for (const [name, text] of Object.entries(options.headers)) {
      if (typeof text !== "string") {
        throw invalid("fetch.headers holds a value that is not a string");
      }
      headers[name] = text;
    }
  }
  return {
    credentials: credentials as StackFetchSettings["credentials"],
    headers,
    cache: cache as RequestCache,
  };
}

/**
 * Resolve one `FrameSource` against `base`, `document.baseURI` by default,
 * and check it. Throws before anything is posted: any scheme but `http:` and
 * `https:`, and a frame that is not a non-negative u32 integer.
 */
export function resolveFrameSource(source: FrameSource, base?: string): FrameSource {
  refuseUnknownOptions("FrameSource", source, FRAME_SOURCE_KEYS);
  if (typeof source.url !== "string") {
    throw invalid("FrameSource.url is not a string");
  }
  const frame = source.frame;
  if (!Number.isSafeInteger(frame) || frame < 0 || frame > U32_MAX) {
    throw invalid("FrameSource.frame is not a 0-based frame index");
  }
  const against = base ?? (typeof document === "undefined" ? undefined : document.baseURI);
  let resolved: URL;
  try {
    resolved = against === undefined ? new URL(source.url) : new URL(source.url, against);
  } catch {
    throw invalid("FrameSource.url is not a URL");
  }
  if (resolved.protocol !== "http:" && resolved.protocol !== "https:") {
    throw invalid("FrameSource.url is not http or https");
  }
  return { url: resolved.href, frame };
}

function u32Integer(value: unknown): boolean {
  return typeof value === "number" && Number.isInteger(value) && value >= 1 && value <= U32_MAX;
}

/** Check `ptWindow`. Throws before any worker starts. */
function percentileWindowRule(value: unknown): PercentileWindowRule | null {
  if (value === undefined || value === null) return null;
  refuseUnknownOptions("PercentileWindowRule", value, PERCENTILE_WINDOW_RULE_KEYS);
  const rule = value as { upper?: unknown; sampleTarget?: unknown; minCount?: unknown };
  // NaN fails both comparisons, and `<= 1` excludes Infinity.
  if (typeof rule.upper !== "number" || !(rule.upper > 0 && rule.upper <= 1)) {
    throw invalid("ptWindow.upper is not in (0, 1]");
  }
  if (!u32Integer(rule.sampleTarget)) {
    throw invalid("ptWindow.sampleTarget is not an integer from 1 to 2^32 - 1");
  }
  if (!u32Integer(rule.minCount)) {
    throw invalid("ptWindow.minCount is not an integer from 1 to 2^32 - 1");
  }
  return Object.freeze({
    upper: rule.upper,
    sampleTarget: rule.sampleTarget as number,
    minCount: rule.minCount as number,
  });
}

function decodeWorkerCount(value: unknown): number {
  if (value === undefined) {
    const cores = typeof navigator === "undefined" ? 1 : navigator.hardwareConcurrency;
    const count = Number.isSafeInteger(cores) && cores > 0 ? cores : 1;
    return Math.min(count, MAX_STACK_DECODE_WORKERS);
  }
  if (
    typeof value !== "number" ||
    !Number.isInteger(value) ||
    value < 1 ||
    value > MAX_STACK_DECODE_WORKERS
  ) {
    throw invalid(`decodeWorkers is not an integer from 1 to ${MAX_STACK_DECODE_WORKERS}`);
  }
  return value;
}

/**
 * Open the page's one decode pool, shared by every view.
 *
 * Every option is checked before any worker starts. Each decode worker is
 * started from `stack-decode.worker.js` beside this file, unless
 * `decodeWorker` builds it, and is sent its module URL, its default window
 * rule, its PET window rule when one is set, and its fetch options once.
 * `owner` is the pool's key, so one owner holds one pool, `openDecodePool`'s
 * rule.
 */
export function openStackDecodePool(owner: object, options: StackWorkerOptions): StackDecodePool {
  refuseUnknownOptions("StackWorkerOptions", options, STACK_WORKER_OPTION_KEYS);
  const modules = moduleUrls(options.modules);
  const size = decodeWorkerCount(options.decodeWorkers);
  const defaultWindow = options.defaultWindow ?? "auto";
  if (typeof defaultWindow !== "string" || !WINDOW_RULES.includes(defaultWindow)) {
    throw invalid("defaultWindow is not auto or range");
  }
  const ptWindow = percentileWindowRule(options.ptWindow);
  if (options.decodeWorker !== undefined && typeof options.decodeWorker !== "function") {
    throw invalid("decodeWorker is not a function");
  }
  const fetchOptions = resolveFetchOptions(options.fetch);
  const factory = options.decodeWorker;
  const start = (index: number): Worker => {
    const worker =
      factory !== undefined
        ? factory(index)
        : new Worker(new URL("./stack-decode.worker.js", import.meta.url), { type: "module" });
    worker.postMessage({
      kind: "start",
      module: modules.decode,
      defaultWindow,
      fetch: fetchOptions,
      // F-303. Sent only when the rule is on, so a pool without it posts
      // F-300's start message unchanged.
      ...(ptWindow === null ? {} : { ptWindow }),
    });
    return worker;
  };
  const state: PoolState = { slots: [], links: new Map(), start, closed: false, lastRelease: 0, warm: factory === undefined };
  // A supplied factory or an explicit size starts every slot eagerly, as
  // before. The stock default starts only slot 0, so an environment error
  // still surfaces at open, and the rest start on first dispatch.
  const eager = factory !== undefined || options.decodeWorkers !== undefined;
  const opened = openDecodePool(owner, size, (index) => {
    const slot: Slot = { worker: null, pending: new Map(), releases: new Map() };
    state.slots.push(slot);
    if (eager || index === 0) {
      const worker = start(index);
      slot.worker = worker;
      listen(state, index, worker);
    }
    // The handle follows the slot, so `close` ends a respawned worker too.
    return { terminate: () => state.slots[index]?.worker?.terminate() };
  });
  if (opened === null) {
    throw new OcelliError("InvalidOptions", "this owner already holds a stack decode pool");
  }
  const pool: StackDecodePool = Object.freeze({
    modules,
    size,
    close(): void {
      if (state.closed) return;
      state.closed = true;
      opened.close();
      for (const slot of state.slots) {
        for (const pending of slot.pending.values()) pending.resolve({ ok: false, refusal: { code: "aborted" } });
        slot.pending.clear();
        for (const settle of slot.releases.values()) settle(false);
        slot.releases.clear();
      }
    },
    releaseBodies(): Promise<number> {
      if (state.closed) return Promise.resolve(0);
      return Promise.all(state.slots.map((slot) => postRelease(state, slot, {}))).then(
        (answers) => answers.filter(Boolean).length,
      );
    },
  });
  pools.set(pool, state);
  return pool;
}

function pendingKey(portId: number, generation: number): string {
  return `${portId}:${generation}`;
}

/**
 * Warm decode slot 0's WASM instance once, on the first show. Internal to
 * `@ocelli/core`. Starts only the module, without fetching image data, and only
 * when the pool is open and slot 0 exists. A custom factory owns its
 * workers, so it is never warmed. Later calls post nothing.
 */
export function warmStackDecoder(pool: StackDecodePool): void {
  const state = pools.get(pool);
  if (state === undefined || state.closed || !state.warm) return;
  state.warm = false;
  state.slots[0]?.worker?.postMessage({ kind: "warm" });
}

/** Route one decode worker's replies: settle a fetch, or replace a trapped worker. */
function listen(state: PoolState, index: number, worker: Worker): void {
  worker.addEventListener("message", (event: MessageEvent<unknown>) => {
    const slot = state.slots[index];
    if (state.closed || slot === undefined || slot.worker !== worker) return;
    const data = event.data as Record<string, unknown> | null;
    if (data === null || typeof data !== "object") return;
    if (data.kind === "fetched" && typeof data.portId === "number" && typeof data.generation === "number") {
      const key = pendingKey(data.portId, data.generation);
      const pending = slot.pending.get(key);
      if (pending === undefined) return;
      slot.pending.delete(key);
      pending.resolve(
        data.ok === true
          ? {
              ok: true,
              facts: data.facts as ArrayBuffer,
              frames: data.frames as number,
              modality: data.modality as string,
            }
          : { ok: false, refusal: data.refusal as FetchRefusal },
      );
    } else if (data.kind === "refused") {
      const match = refusedPending(slot, data);
      if (match === null) return;
      slot.pending.delete(match[0]);
      match[1].resolve({
        ok: false,
        refusal: { code: "refused", reason: typeof data.code === "string" ? data.code : "InvalidOptions" },
      });
    } else if (data.kind === "trap") {
      replaceTrapped(state, index, data);
    } else if ((data.kind === "released" || data.kind === "release-refused") && typeof data.id === "number") {
      // F-301. `postStackRelease` waits on these. Another release id is
      // not this pool's and settles nothing.
      const settle = slot.releases.get(data.id);
      if (settle !== undefined) {
        slot.releases.delete(data.id);
        settle(data.kind === "released" && data.released === true);
      }
    }
    // staged, decoded, stage-refused and decode-refused answer messages no pool function sends yet, so they are ignored here.
  });
}

/**
 * The pending fetch a `refused` reply answers: the one with the reply's port
 * id and generation, and no other. A reply without both settles nothing,
 * since a correlation id alone may belong to any message.
 */
function refusedPending(slot: Slot, data: Record<string, unknown>): [string, Pending] | null {
  if (typeof data.portId !== "number" || typeof data.generation !== "number") return null;
  const key = pendingKey(data.portId, data.generation);
  const pending = slot.pending.get(key);
  return pending === undefined ? null : [key, pending];
}

/** Fail the request the trap names, start a new worker, and re-post the rest. */
function replaceTrapped(state: PoolState, index: number, trap: Record<string, unknown>): void {
  const slot = state.slots[index];
  if (slot === undefined || slot.worker === null) return;
  slot.worker.terminate();
  const named =
    typeof trap.portId === "number" && typeof trap.generation === "number"
      ? pendingKey(trap.portId, trap.generation)
      : null;
  const carried = new Map<string, Pending>();
  for (const [key, pending] of slot.pending) {
    if (named === null || key === named) {
      const { link, message } = pending;
      pending.resolve({ ok: false, refusal: { code: "trap" } });
      if (link.connected) {
        link.render.postMessage({
          kind: "failed",
          portId: link.portId,
          generation: message.generation,
          id: message.id,
          code: "trap",
        });
      }
    } else {
      carried.set(key, pending);
    }
  }
  const worker = state.start(index);
  slot.worker = worker;
  slot.pending = new Map();
  // A trapped worker answers no release. Its body went with it, so each
  // waiting release is settled now.
  for (const settle of slot.releases.values()) settle(false);
  slot.releases.clear();
  listen(state, index, worker);
  for (const link of state.links.values()) {
    if (!link.connected) continue;
    const end = joinSlot(worker, link);
    // The slot's dead port is replaced and closed, so a view holds one
    // port per decode worker however many traps it has seen.
    link.render.postMessage({ kind: "connect", portId: link.portId, ports: [end], slot: index }, [end]);
  }
  for (const [key, pending] of carried) {
    if (!pending.link.connected) {
      pending.resolve({ ok: false, refusal: { code: "aborted" } });
      continue;
    }
    slot.pending.set(key, pending);
    worker.postMessage(pending.message);
  }
}

/** One channel between one decode worker and one view's render worker. */
function joinSlot(worker: Worker, link: LinkState): MessagePort {
  const channel = new MessageChannel();
  worker.postMessage({ kind: "connect", portId: link.portId, port: channel.port1 }, [channel.port1]);
  return channel.port2;
}

function poolState(pool: StackDecodePool): PoolState {
  const state = pools.get(pool);
  if (state === undefined) {
    throw new OcelliError("InvalidOptions", "the pool was not opened by openStackDecodePool");
  }
  if (state.closed) {
    throw new OcelliError("InvalidOptions", "the stack decode pool is closed");
  }
  return state;
}

/**
 * Start one view's render worker. Internal to `@ocelli/core`.
 *
 * The worker is built from `stack-render.worker.js` beside this file unless
 * `factory` builds it, and is sent the pool's render module URL. The canvas
 * binds later, with the view's own `bind` message.
 */
export function startStackRenderWorker(pool: StackDecodePool, factory?: () => Worker): Worker {
  poolState(pool);
  const worker =
    factory !== undefined
      ? factory()
      : new Worker(new URL("./stack-render.worker.js", import.meta.url), { type: "module" });
  worker.postMessage({ kind: "start", module: pool.modules.render });
  return worker;
}

/**
 * Join one render worker to every decode worker of the pool. Internal to
 * `@ocelli/core`.
 *
 * One `MessageChannel` per decode worker. The decode end is transferred to
 * that decode worker tagged with a fresh port id, and every render end is
 * transferred to the render worker under the same id. `disconnect` tells
 * both sides to drop the ports. A port id is never reused in the realm, so a
 * frame still in flight on a disconnected port can never be taken for a new
 * view's.
 */
export function connectStackRenderWorker(pool: StackDecodePool, render: Worker): StackPoolLink {
  const state = poolState(pool);
  if (lastPortId >= U32_MAX) {
    throw new OcelliError("AllocationRefused", "the stack port ids are exhausted");
  }
  lastPortId += 1;
  const portId = lastPortId;
  const link: LinkState = { portId, render, generation: 0, connected: true };
  const renderEnds = state.slots.map((slot) => {
    if (slot.worker !== null) return joinSlot(slot.worker, link);
    // An inactive slot has no worker to hold a decode end. The render side
    // gets a placeholder port whose other end is closed now, and activation
    // replaces it with a fresh channel, as a trap replacement does.
    const channel = new MessageChannel();
    channel.port1.close();
    return channel.port2;
  });
  render.postMessage({ kind: "connect", portId, ports: renderEnds }, renderEnds);
  state.links.set(portId, link);
  return Object.freeze({
    portId,
    disconnect(): void {
      if (!link.connected) return;
      link.connected = false;
      state.links.delete(portId);
      if (!state.closed) {
        for (const slot of state.slots) {
          slot.worker?.postMessage({ kind: "disconnect", portId });
        }
      }
      render.postMessage({ kind: "disconnect", portId });
    },
  });
}

/**
 * Post one fetch to decode worker `index` for the view on `link`. Internal
 * to `@ocelli/core`, F-299.
 *
 * The source is resolved and checked before anything is posted. `index` and
 * `epoch` are the stack position the render worker commits the frame at,
 * echoed on the frame message, and `id` is the caller's correlation id,
 * echoed on the `fetched` and `presented` replies. The request takes the
 * view's next generation, and the render worker is told it first, so a
 * frame of any older request of this view is dropped as stale. The promise
 * settles with the decode worker's answer, or with refusal `trap` when that
 * worker trapped on this request.
 */
export function postStackFetch(
  pool: StackDecodePool,
  worker: number,
  link: StackPoolLink,
  request: {
    readonly id: number;
    readonly source: FrameSource;
    readonly index: number;
    readonly epoch: number;
    /**
     * F-301. A prefetch: the render worker caches the frame without
     * displaying it. The render worker is not told the request, so a
     * prefetch never makes the view's newest shown request stale, and the
     * decode worker echoes the flag on the frame.
     */
    readonly prefetch?: boolean;
  },
): Promise<StackFetchOutcome> {
  const state = poolState(pool);
  const slot = state.slots[worker];
  if (slot === undefined) {
    throw invalid("the decode worker index is outside the pool");
  }
  const linked = state.links.get(link.portId);
  if (linked === undefined || !linked.connected) {
    throw new OcelliError("InvalidOptions", "the view is not connected to this pool");
  }
  const source = resolveFrameSource(request.source);
  for (const [name, value] of [
    ["id", request.id],
    ["index", request.index],
    ["epoch", request.epoch],
  ] as const) {
    if (!Number.isSafeInteger(value) || value < 0 || value > U32_MAX) {
      throw invalid(`fetch ${name} is not a u32`);
    }
  }
  if (linked.generation >= U32_MAX) {
    throw new OcelliError("AllocationRefused", "the view's request generations are exhausted");
  }
  if (request.prefetch !== undefined && typeof request.prefetch !== "boolean") {
    throw invalid("fetch prefetch is not a boolean");
  }
  if (slot.worker === null) {
    let started: Worker;
    try {
      started = state.start(worker);
    } catch {
      return Promise.resolve({ ok: false, refusal: { code: "aborted" } });
    }
    try {
      listen(state, worker, started);
      for (const live of state.links.values()) {
        if (!live.connected) continue;
        const end = joinSlot(started, live);
        live.render.postMessage(
          { kind: "connect", portId: live.portId, ports: [end], slot: worker },
          [end],
        );
      }
    } catch {
      started.terminate();
      return Promise.resolve({ ok: false, refusal: { code: "aborted" } });
    }
    slot.worker = started;
  }
  const decoder = slot.worker;
  const prefetch = request.prefetch === true;
  linked.generation += 1;
  const generation = linked.generation;
  if (!prefetch) {
    linked.render.postMessage({
      kind: "request",
      portId: link.portId,
      generation,
      index: request.index,
      epoch: request.epoch,
    });
  }
  const message = Object.freeze({
    kind: "fetch",
    id: request.id,
    portId: link.portId,
    generation,
    url: source.url,
    frame: source.frame,
    index: request.index,
    epoch: request.epoch,
    ...(prefetch ? { prefetch: true } : {}),
  });
  return new Promise<StackFetchOutcome>((resolve) => {
    slot.pending.set(pendingKey(link.portId, generation), { message, link: linked, resolve });
    decoder.postMessage(message);
  });
}

/**
 * Post one release tagged with the view's port to every decode worker of
 * the pool, F-301's `clear`. Internal to `@ocelli/core`.
 *
 * Each worker removes the port from its staged body's served set and
 * releases the body only when no other view's port is left, F-300's port
 * scoping, so another view's staged body and its fetch in flight are
 * untouched. The promise resolves once every worker answered, or once the
 * pool closed or a worker trapped, since neither leaves a body to release.
 */
export function postStackRelease(pool: StackDecodePool, link: StackPoolLink): Promise<void> {
  // A closed pool holds no body to release, so the release is complete.
  if (pools.get(pool)?.closed === true) return Promise.resolve();
  const state = poolState(pool);
  const linked = state.links.get(link.portId);
  if (linked === undefined || !linked.connected) {
    throw new OcelliError("InvalidOptions", "the view is not connected to this pool");
  }
  const waits = state.slots.map((slot) => postRelease(state, slot, { portId: link.portId }));
  return Promise.all(waits).then(() => undefined);
}

/**
 * Post one release to one decode worker and resolve whether it released a
 * body. Untagged, it is F-302's page-level purge, tagged with a port it is
 * F-301's `clear`. A refusal, a trap and the pool's close resolve false.
 */
function postRelease(state: PoolState, slot: Slot, tag: { readonly portId?: number }): Promise<boolean> {
  return new Promise<boolean>((resolve) => {
    if (slot.worker === null) {
      resolve(false);
      return;
    }
    state.lastRelease = state.lastRelease >= U32_MAX ? 1 : state.lastRelease + 1;
    const id = state.lastRelease;
    slot.releases.set(id, resolve);
    slot.worker.postMessage({ kind: "release", id, ...tag });
  });
}
