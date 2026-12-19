/**
 * A stack drawn into the caller's element. F-301, HLD section 12.
 *
 * `createStackView(host, options)` enables `host` through the seam, appends
 * one `<canvas>` filling it, transfers the canvas to its own render worker
 * and joins that worker to the caller's decode pool, deviation D-36: one
 * render worker per view, one decode pool per page. The view sends URLs and
 * packed commands down, and receives frame facts, the 96-byte readback and
 * the drained event ring up. No pixel crosses, decision D3.
 *
 * The view holds no module-level state and never writes into the caller's
 * objects. `setDisplay` copies the values, compares them by value with the
 * last batch posted, and posts at most one batch per animation frame, with
 * at most one awaiting its reply. A display wanted meanwhile is held, latest
 * wins, until that reply. A `show` posts a pending batch at once, past one
 * in flight, so the frame it shows commits under
 * the caller's newest display. The window owner is the caller while `display.window` is set, and "frame
 * default" while it is null, when each frame's own facts window applies at
 * that frame's commit. The render worker owns that flag.
 *
 * `imageToCanvas`, `canvasToImage` and `fitScale` read only the last
 * readback the render worker presented, never a zoom or pan held here. The
 * camera in that readback is section 17.4's column-major map from canvas
 * CSS pixels to image space (`docs/lld/viewport.md` "The mapping"), so a
 * canvas point `(x, y)` is the image point `(m0 x + m4 y + m12, m1 x + m5 y
 * + m13)` and `imageToCanvas` is its closed-form 2 by 2 inverse. That
 * inverse is the only geometry arithmetic in the shell.
 *
 * F-305. `pixelMap()` is that same inverse written as an affine from image
 * pixels to canvas CSS pixels, taken from each readback as it arrives, so
 * it follows the presented bitmap and never the requested display.
 * `onView` reports each change by value, and `imageToElement` and
 * `elementToImage` are pure functions of one snapshot. The view adds no
 * input listener, so an app's own overlay and pointer handling run on top.
 *
 * Every frame draws on the CPU raster, so `route` is `"cpu"` on every tier
 * and no GPU claim is made. Without `OffscreenCanvas`, a module worker or a
 * document, nothing is appended or started, `drawing` reads `"unavailable"`
 * and every `show` resolves `refused` `no-offscreen-canvas`.
 */

import { packCommands, type PackedCommand } from "./commands.js";
import { decodeNamedEvent } from "./events.js";
import type { FrameFacts } from "./frame-facts.js";
import { OcelliError } from "./ocelli-error.js";
import {
  FRAME_SOURCE_KEYS,
  STACK_DISPLAY_KEYS,
  STACK_POINT_KEYS,
  STACK_VIEW_OPTION_KEYS,
  STACK_WINDOW_KEYS,
  refuseUnknownOptions,
} from "./options.js";
import { drainRing } from "./ring.js";
import { enableElement, type ElementSeam } from "./seam.js";
import {
  connectStackRenderWorker,
  postStackFetch,
  postStackRelease,
  resolveFrameSource,
  startStackRenderWorker,
  warmStackDecoder,
  type FrameSource,
  type StackDecodePool,
  type StackFetchOutcome,
  type StackPoolLink,
} from "./stack-workers.js";
import { VOI_FUNCTIONS, readViewportState, type TierAvailability, type VoiFunction } from "./viewport.js";

/** One stack position: one frame of one Part 10 file by URL, F-299. */
export type StackEntry = FrameSource;

/** The caller's window, in the shown frame's post-modality units. */
export interface StackWindow {
  /** Finite. */
  readonly center: number;
  /** Finite and above 0. */
  readonly width: number;
  /** Absent: the shown frame's own function, else `"linear"`. */
  readonly fn?: VoiFunction;
}

/** What the caller wants drawn. Copied on every `setDisplay`, never kept. */
export interface StackDisplay {
  /** Null: each frame's own default window, applied at its commit. */
  readonly window: StackWindow | null;
  /**
   * Inverts what is drawn. A MONOCHROME1 frame draws minimum white, PS3.3
   * C.7.6.3.1.2, so inverted it draws minimum black.
   */
  readonly invert: boolean;
  /** Relative to fit, finite and above 0, the `Zoom` command. */
  readonly zoom: number;
  /** CSS pixels, the `Pan` command. */
  readonly pan: StackPoint;
}

export interface StackViewOptions {
  /**
   * F-300's `openStackDecodePool`, caller-owned and shared by views, D-36.
   * Its `modules.render` is this view's render module.
   */
  readonly pool: StackDecodePool;
  /** A u32 byte budget for the render worker's frame cache. Default 134217728. */
  readonly frameBudgetBytes?: number;
  /** Opt in to linear sampling at up to CSS resolution for monochrome PT. */
  readonly petInterpolation?: "linear";
  /**
   * Builds the render worker, a test and CSP hook. The worker must come from
   * the same `@ocelli/core` build as the pool's decode workers, because the
   * frame message's `sampleFormat` field is required by this build's render
   * worker and refused by an older one.
   */
  readonly renderWorker?: () => Worker;
}

export type ShowResult =
  | { readonly status: "shown"; readonly index: number; readonly facts: FrameFacts; readonly resident: boolean }
  | { readonly status: "superseded"; readonly index: number }
  | { readonly status: "refused"; readonly index: number; readonly code: string };

/** A point in canvas CSS pixels or in image pixels, as the call names. */
export interface StackPoint {
  readonly x: number;
  readonly y: number;
}

/**
 * Image pixels to canvas CSS pixels: `x' = a x + c y + e` and `y' = b x + d
 * y + f`, the CSS `matrix(a, b, c, d, e, f)` order. F-305.
 */
export interface StackAffine {
  readonly a: number;
  readonly b: number;
  readonly c: number;
  readonly d: number;
  readonly e: number;
  readonly f: number;
}

/** One snapshot of the presented bitmap's placement. F-305. */
export interface StackPixelMap {
  readonly rows: number;
  readonly columns: number;
  readonly affine: StackAffine;
  /** Canvas CSS pixels per image pixel along image x, `hypot(a, b)`. */
  readonly scale: number;
  /** Advanced by every change of the map this view reports. */
  readonly generation: number;
}

export interface StackView {
  readonly host: HTMLElement;
  /** `"available"` on the CPU route, else `"unavailable"`. */
  readonly drawing: TierAvailability;
  readonly route: "cpu";
  readonly length: number;
  /** -1 before the first shown frame. */
  readonly index: number;
  /** The frame on screen. */
  readonly facts: FrameFacts | null;
  readonly rows: number | null;
  readonly columns: number | null;
  setStack(entries: readonly StackEntry[]): void;
  show(index: number): Promise<ShowResult>;
  /** Cache without display, below every `show`. */
  prefetch(indices: readonly number[]): void;
  setDisplay(display: StackDisplay): void;
  /** Default true. False drops the file's VOI LUT so the caller's window applies. */
  useFileVoiLut(enabled: boolean): void;
  /** The shown frame's own pair, null for colour or none. */
  defaultWindow(): StackWindow | null;
  fit(): void;
  resize(): void;
  /** CSS pixels per image column at zoom 1, from the presented camera. */
  fitScale(): number | null;
  imageToCanvas(x: number, y: number): StackPoint | null;
  canvasToImage(x: number, y: number): StackPoint | null;
  pixelMap(): StackPixelMap | null;
  onView(listener: (map: StackPixelMap | null) => void): () => void;
  /**
   * F-302. Release the cached frame of the entry at `index` in the current
   * stack, and every index whose entry is the same frame of the same file.
   * True when the render worker's cache held it. The frame on screen stays
   * drawn, so a `show` of that index with no other `show` in flight still
   * resolves at once. Every other released index is fetched by its next
   * `show`.
   */
  releaseFrame(index: number): Promise<boolean>;
  /**
   * F-302. Release every frame this view's render worker caches, of every
   * stack it was given, and resolve the count. The frame on screen stays
   * drawn, so a `show` of that index with no other `show` in flight still
   * resolves at once. Every other index is fetched by its next `show`.
   */
  release(): Promise<number>;
  clear(): Promise<void>;
  destroy(): void;
}

/** The folder viewer's approved frame cache budget, 128 MiB. */
const DEFAULT_FRAME_BUDGET_BYTES = 134_217_728;
/** `new_bind_session` builds `StackViewport::try_identity(1)`. */
const VIEWPORT_ID = 1;
const U32_MAX = 0xffff_ffff;
/** `stack-render.worker.ts`'s own limit on one stack. */
const STACK_KEY_LIMIT = 4_194_304;

/** A camera readback and the display batch it reflects. */
interface Readback {
  readonly camera: readonly number[];
  readonly seq: number;
}

/** The view's own copy of a display, compared by value. */
interface Wanted {
  readonly window: { readonly center: number; readonly width: number; readonly fn: VoiFunction | null } | null;
  readonly invert: boolean;
  readonly zoom: number;
  readonly panX: number;
  readonly panY: number;
  readonly fileLut: boolean;
}

interface Reply {
  readonly kind: string;
  readonly id?: number;
  readonly ok?: boolean;
  readonly code?: string | number;
  readonly epoch?: number;
  readonly index?: number;
  readonly resident?: boolean;
  readonly facts?: FrameFacts;
  readonly seq?: number;
  readonly state?: ArrayBuffer;
  readonly lutActive?: boolean;
  readonly buffer?: ArrayBuffer;
  /** F-302. The frames a `release` or `release-frame` released. */
  readonly count?: number;
}

class Trapped extends Error {}

/** A request whose view was destroyed before its worker answered. */
class Destroyed extends Error {}

/** Reject a trap or a destroy, resolve every other reply. */
function settleWith(resolve: (reply: Reply) => void, reject: (error: Error) => void): (reply: Reply) => void {
  return (reply) => {
    if (reply.kind === "trap") reject(new Trapped("trap"));
    else if (reply.kind === "destroyed") reject(new Destroyed("destroyed"));
    else resolve(reply);
  };
}

const INITIAL_DISPLAY: Wanted = Object.freeze({
  window: null,
  invert: false,
  zoom: 1,
  panX: 0,
  panY: 0,
  fileLut: true,
});

function sameWanted(a: Wanted, b: Wanted): boolean {
  const windows =
    a.window === null || b.window === null
      ? a.window === b.window
      : Object.is(a.window.center, b.window.center) &&
        Object.is(a.window.width, b.window.width) &&
        a.window.fn === b.window.fn;
  return (
    windows &&
    a.invert === b.invert &&
    Object.is(a.zoom, b.zoom) &&
    Object.is(a.panX, b.panX) &&
    Object.is(a.panY, b.panY) &&
    a.fileLut === b.fileLut
  );
}

function finite(value: unknown, name: string): number {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    throw new OcelliError("InvalidValue", `${name} is not a finite number`);
  }
  return value;
}

/** Copy and check one `StackDisplay`. Throws before anything is posted. */
function copyDisplay(display: StackDisplay, fileLut: boolean): Wanted {
  refuseUnknownOptions("StackDisplay", display, STACK_DISPLAY_KEYS);
  let window: Wanted["window"] = null;
  if (display.window !== null) {
    refuseUnknownOptions("StackWindow", display.window, STACK_WINDOW_KEYS);
    const center = finite(display.window.center, "window.center");
    const width = finite(display.window.width, "window.width");
    if (!(width > 0)) throw new OcelliError("InvalidValue", "window.width is not above 0");
    const fn = display.window.fn;
    if (fn !== undefined && !(VOI_FUNCTIONS as readonly unknown[]).includes(fn)) {
      throw new OcelliError("InvalidValue", "window.fn is not a VOI function");
    }
    window = { center, width, fn: fn ?? null };
  }
  if (typeof display.invert !== "boolean") throw new OcelliError("InvalidValue", "invert is not a boolean");
  const zoom = finite(display.zoom, "zoom");
  if (!(zoom > 0)) throw new OcelliError("InvalidValue", "zoom is not above 0");
  refuseUnknownOptions("StackDisplay.pan", display.pan, STACK_POINT_KEYS);
  const panX = finite(display.pan.x, "pan.x");
  const panY = finite(display.pan.y, "pan.y");
  return { window, invert: display.invert, zoom, panX, panY, fileLut };
}

/**
 * Canvas CSS pixels to image pixels through a column-major camera, section
 * 17.4: `(m0 x + m4 y + m12, m1 x + m5 y + m13)`.
 */
export function cameraCanvasToImage(camera: readonly number[], x: number, y: number): StackPoint | null {
  const [m0, m1, , , m4, m5, , , , , , , m12, m13] = camera;
  if (m0 === undefined || m1 === undefined || m4 === undefined || m5 === undefined || m12 === undefined || m13 === undefined) {
    return null;
  }
  const point = { x: m0 * x + m4 * y + m12, y: m1 * x + m5 * y + m13 };
  return Number.isFinite(point.x) && Number.isFinite(point.y) ? point : null;
}

/**
 * Image pixels to canvas CSS pixels, the closed-form inverse of
 * {@link cameraCanvasToImage}: subtract the translation, then the 2 by 2
 * inverse `[m5, -m4; -m1, m0] / det`. A determinant that is not finite or
 * is zero answers null.
 */
export function cameraImageToCanvas(camera: readonly number[], x: number, y: number): StackPoint | null {
  const [m0, m1, , , m4, m5, , , , , , , m12, m13] = camera;
  if (m0 === undefined || m1 === undefined || m4 === undefined || m5 === undefined || m12 === undefined || m13 === undefined) {
    return null;
  }
  const det = m0 * m5 - m4 * m1;
  if (!Number.isFinite(det) || det === 0) return null;
  const dx = x - m12;
  const dy = y - m13;
  const point = { x: (m5 * dx - m4 * dy) / det, y: (m0 * dy - m1 * dx) / det };
  return Number.isFinite(point.x) && Number.isFinite(point.y) ? point : null;
}

/**
 * The presented camera's inverse as an affine, the same closed form as
 * {@link cameraImageToCanvas}. `a, b` are the canvas step of one image
 * column, `c, d` of one image row and `e, f` the canvas point of the image
 * origin, the top-left corner of texel `(0, 0)`. Null for a camera that is
 * short, singular or not finite. `+ 0` writes a negative zero as zero.
 */
function cameraAffine(camera: readonly number[]): StackAffine | null {
  const [m0, m1, , , m4, m5, , , , , , , m12, m13] = camera;
  if (m0 === undefined || m1 === undefined || m4 === undefined || m5 === undefined || m12 === undefined || m13 === undefined) {
    return null;
  }
  const det = m0 * m5 - m4 * m1;
  if (!Number.isFinite(det) || det === 0) return null;
  const a = m5 / det + 0;
  const b = -m1 / det + 0;
  const c = -m4 / det + 0;
  const d = m0 / det + 0;
  const e = -(a * m12 + c * m13) + 0;
  const f = -(b * m12 + d * m13) + 0;
  const affine = { a, b, c, d, e, f };
  return Object.values(affine).every(Number.isFinite) ? Object.freeze(affine) : null;
}

function sameMapValue(
  one: StackPixelMap,
  extent: { readonly rows: number; readonly columns: number },
  affine: StackAffine,
): boolean {
  return one.rows === extent.rows && one.columns === extent.columns && sameAffine(one.affine, affine);
}

function sameAffine(one: StackAffine, other: StackAffine): boolean {
  return (
    Object.is(one.a, other.a) &&
    Object.is(one.b, other.b) &&
    Object.is(one.c, other.c) &&
    Object.is(one.d, other.d) &&
    Object.is(one.e, other.e) &&
    Object.is(one.f, other.f)
  );
}

/**
 * Image pixels to element CSS pixels through one map snapshot: `(a x + c y
 * + e, b x + d y + f)`. F-305. Image space puts the origin on the top-left
 * corner of texel `(0, 0)`, so the centre of pixel `(i, j)` is `(i + 0.5,
 * j + 0.5)`, PS3.3 C.7.6.2.1.1.
 */
export function imageToElement(map: StackPixelMap, x: number, y: number): StackPoint {
  const { a, b, c, d, e, f } = map.affine;
  return { x: a * x + c * y + e, y: b * x + d * y + f };
}

/**
 * Element CSS pixels to image pixels, the inverse of {@link imageToElement}:
 * subtract `(e, f)`, then `[d, -c; -b, a] / (a d - b c)`. Null when the
 * determinant is zero or any number is not finite. F-305.
 */
export function elementToImage(map: StackPixelMap, x: number, y: number): StackPoint | null {
  const { a, b, c, d, e, f } = map.affine;
  if (![a, b, c, d, e, f].every(Number.isFinite)) return null;
  const det = a * d - b * c;
  if (!Number.isFinite(det) || det === 0) return null;
  const dx = x - e;
  const dy = y - f;
  const point = { x: (d * dx - c * dy) / det, y: (a * dy - b * dx) / det };
  return Number.isFinite(point.x) && Number.isFinite(point.y) ? point : null;
}

/** Report a listener's throw the way a DOM event listener's is reported. */
function reportListenerError(error: unknown): void {
  if (typeof reportError === "function") {
    reportError(error);
    return;
  }
  queueMicrotask(() => {
    throw error;
  });
}

function canDraw(): boolean {
  if (typeof OffscreenCanvas !== "function" || typeof Worker !== "function" || typeof document === "undefined") {
    return false;
  }
  try {
    const probe = document.createElement("canvas");
    return typeof probe.transferControlToOffscreen === "function";
  } catch {
    return false;
  }
}

function devicePixelRatioNow(): number {
  const ratio = typeof devicePixelRatio === "number" ? devicePixelRatio : 1;
  return Number.isFinite(ratio) && ratio > 0 ? ratio : 1;
}

/**
 * Draw a stack into `host`. Throws `InvalidOptions` when `host` is already
 * enabled, and checks every option before anything is appended or started.
 */
export function createStackView(host: HTMLElement, options: StackViewOptions): StackView {
  refuseUnknownOptions("StackViewOptions", options, STACK_VIEW_OPTION_KEYS);
  const { pool } = options;
  if (pool === null || typeof pool !== "object") {
    throw new OcelliError("InvalidOptions", "StackViewOptions.pool is not a stack decode pool");
  }
  const budget = options.frameBudgetBytes ?? DEFAULT_FRAME_BUDGET_BYTES;
  if (typeof budget !== "number" || !Number.isInteger(budget) || budget < 0 || budget > U32_MAX) {
    throw new OcelliError("InvalidValue", "frameBudgetBytes is not a u32");
  }
  const { petInterpolation } = options;
  if (petInterpolation !== undefined && petInterpolation !== "linear") {
    throw new OcelliError("InvalidValue", "petInterpolation is not linear");
  }
  if (options.renderWorker !== undefined && typeof options.renderWorker !== "function") {
    throw new OcelliError("InvalidValue", "renderWorker is not a function");
  }
  const enabled: ElementSeam | null = enableElement(host);
  if (enabled === null) {
    throw new OcelliError("InvalidOptions", "the host element is already enabled");
  }
  const seam: ElementSeam = enabled;
  const available = canDraw();

  let destroyed = false;
  let drawing: TierAvailability = available ? "available" : "unavailable";
  /**
   * Set once the render worker could not start or bind: the canvas is gone,
   * `drawing` reads `"unavailable"` and every later `show` is refused with
   * this code.
   */
  let failure: string | null = null;
  let canvas: HTMLCanvasElement | null = null;
  let worker: Worker | null = null;
  let link: StackPoolLink | null = null;
  let lastId = 0;
  const waiters = new Map<number, (reply: Reply) => void>();
  let trapped = false;

  let entries: readonly FrameSource[] = [];
  const seriesByUrl = new Map<string, bigint>();
  /** The render worker's epoch for `entries`, null until its stack reply. */
  let stack: Promise<number> | null = null;
  let epoch = 0;
  /** Facts of every frame kept in the render worker this epoch. */
  const kept = new Map<number, FrameFacts>();
  // Indices this epoch's cache refused to keep, a frame charged above the
  // budget. The prefetch pump drops them, so a frame the cache cannot hold
  // is decoded once by prefetch and then only by the demand that shows it.
  const uncacheable = new Set<number>();
  /**
   * Prefetches waiting for a render cache reply in this epoch. The decode worker's
   * `fetched` and the render worker's `cached` cross different channels, so
   * either may arrive first, and an index here counts as requested.
   */
  const caching = new Map<number, Promise<void>>();
  let shownIndex = -1;
  let shownEpoch = 0;
  let shownFacts: FrameFacts | null = null;

  interface ShowTicket {
    readonly index: number;
    readonly resolve: (result: ShowResult) => void;
    done: boolean;
  }
  let showing: ShowTicket | null = null;

  interface InFlight {
    readonly token: number;
    readonly index: number;
    /** The stack generation the fetch was sent in. */
    readonly generation: number;
  }
  const inflight: (InFlight | null)[] = Array.from({ length: pool.size }, () => null);
  let flightToken = 0;
  /**
   * Advanced by every `dropEpoch`, so a fetch or a prefetch of the old stack
   * never counts as requested in the new one. The render worker's epoch is
   * not used, since a replacement worker restarts it at 1.
   */
  let generation = 0;
  let roundRobin = 0;
  const affinity = new Map<string, number>();
  const queue: number[] = [];

  let fileLut = true;
  let wanted: Wanted = INITIAL_DISPLAY;
  /** The display last posted. A refusal puts back the last accepted one. */
  let sent: Wanted = INITIAL_DISPLAY;
  let accepted: Wanted = INITIAL_DISPLAY;
  let displaySeq = 0;
  const zoomBySeq = new Map<number, number>([[0, 1]]);
  let flushHandle: number | null = null;
  /**
   * The display batch awaiting its reply, 0 for none. At most one is in
   * flight, so a burst of `setDisplay` never queues batches the render
   * worker must work through one by one. A batch wanted meanwhile sets
   * `displayPending` and is posted, latest wins, when the reply arrives. A
   * trap or destroy settle posts nothing: the held display is dropped, and
   * a recovery replays the newest display. `unmount` forgets the flight, so
   * a settle from an ended worker never posts its held display to the new
   * one. A display set while the new worker binds is posted to it as well
   * as the replay, a harmless repeat.
   */
  let displayFlight = 0;
  let displayFlights = 0;
  let displayPending = false;
  let readback: Readback | null = null;

  let sentBox: { width: number; height: number; dpr: number } | null = null;
  let observer: ResizeObserver | null = null;
  let ratioQuery: MediaQueryList | null = null;
  const onRatio = (): void => {
    armRatio();
    resize();
  };

  let clearing: Promise<void> | null = null;

  /**
   * F-305. The map of the bitmap the render worker last presented, with the
   * extent of the frame that bitmap draws. Both drop to null when the canvas
   * is blanked or removed. `blanking` is set from a `clear()` until its
   * `cleared` reply, so a readback the worker posted before it cleared never
   * puts back a map for a canvas the clear blanks.
   */
  let map: StackPixelMap | null = null;
  let drawnExtent: { readonly rows: number; readonly columns: number } | null = null;
  let mapGeneration = 0;
  let blanking = false;
  const viewListeners = new Set<(next: StackPixelMap | null) => void>();

  function nextId(): number {
    lastId = lastId >= U32_MAX ? 1 : lastId + 1;
    return lastId;
  }

  function dispatchError(code: string): void {
    try {
      host.dispatchEvent(
        new CustomEvent("error", { bubbles: false, cancelable: false, detail: { name: "error", code } }),
      );
    } catch {
      // A host that refuses the event keeps the view's state as it was.
    }
  }

  function takeReadback(reply: Reply): void {
    if (!(reply.state instanceof ArrayBuffer) || typeof reply.seq !== "number") return;
    const state = readViewportState(new Uint8Array(reply.state));
    if (state === null) return;
    readback = { camera: [...state.camera], seq: reply.seq };
    for (const seq of zoomBySeq.keys()) if (seq < reply.seq) zoomBySeq.delete(seq);
    if (blanking) return;
    // A presented or resident shown frame names its own extent, and every
    // other readback redraws the frame already drawn.
    if (reply.ok === true && reply.facts !== undefined) {
      drawnExtent = { rows: reply.facts.rows, columns: reply.facts.columns };
    }
    const affine = cameraAffine(readback.camera);
    if (drawnExtent === null || affine === null) {
      publishMap(null);
      return;
    }
    if (map !== null && sameMapValue(map, drawnExtent, affine)) return;
    mapGeneration = mapGeneration >= Number.MAX_SAFE_INTEGER ? 1 : mapGeneration + 1;
    publishMap(
      Object.freeze({
        rows: drawnExtent.rows,
        columns: drawnExtent.columns,
        affine,
        scale: Math.hypot(affine.a, affine.b),
        generation: mapGeneration,
      }),
    );
  }

  /**
   * Store `next` and call each listener once, unless nothing changed. A
   * listener that throws is reported and the rest still run. A listener
   * that destroys the view, or moves the map on, for example by calling
   * `clear()`, stops the rest, which the newer call has already reached.
   */
  function publishMap(next: StackPixelMap | null): void {
    if (next === null && map === null) return;
    map = next;
    if (destroyed) return;
    for (const listener of [...viewListeners]) {
      if (destroyed || map !== next) return;
      if (!viewListeners.has(listener)) continue;
      try {
        listener(next);
      } catch (error) {
        reportListenerError(error);
      }
    }
  }

  /** Drop the map with the bitmap it described. */
  function dropMap(): void {
    drawnExtent = null;
    publishMap(null);
  }

  function onEvents(buffer: ArrayBuffer): void {
    for (const event of drainRing(new Uint8Array(buffer)).events) {
      const named = decodeNamedEvent(event);
      if (named !== null) seam.dispatch(named);
    }
  }

  function onMessage(event: MessageEvent<unknown>): void {
    const data = event.data as Reply | null;
    if (destroyed || data === null || typeof data !== "object") return;
    if (data.kind === "events" && data.buffer instanceof ArrayBuffer) {
      onEvents(data.buffer);
      return;
    }
    if (data.kind === "trap") {
      trapped = true;
      const pending = [...waiters.values()];
      waiters.clear();
      for (const settle of pending) settle({ kind: "trap" });
      return;
    }
    if (data.kind === "presentation-lost") {
      shownIndex = -1;
      shownEpoch = 0;
      shownFacts = null;
      dropMap();
      return;
    }
    if (data.lutActive === true) dispatchError("voi-lut-active");
    if (data.kind === "cleared") blanking = false;
    if (data.kind === "presentation-restored") {
      if (data.ok === true && data.epoch === epoch && data.index !== undefined && data.facts !== undefined) {
        shownIndex = data.index;
        shownEpoch = epoch;
        shownFacts = data.facts;
        takeReadback(data);
      }
      return;
    }
    takeReadback(data);
    if (typeof data.id !== "number") return;
    const settle = waiters.get(data.id);
    if (settle === undefined) return;
    waiters.delete(data.id);
    settle(data);
  }

  /** Post one message and wait for the reply that names its id. */
  function request(message: Record<string, unknown>, transfer: Transferable[] = []): Promise<Reply> {
    const target = worker;
    if (target === null) return Promise.reject(new Trapped("no render worker"));
    const id = nextId();
    return new Promise<Reply>((resolve, reject) => {
      waiters.set(id, settleWith(resolve, reject));
      target.postMessage({ ...message, id }, transfer);
    });
  }

  /** Wait for the reply that names `id`, posted by someone else. */
  function awaitReply(id: number): Promise<Reply> {
    return new Promise<Reply>((resolve, reject) => {
      waiters.set(id, settleWith(resolve, reject));
    });
  }

  function measure(): { width: number; height: number; dpr: number } {
    const box = canvas?.getBoundingClientRect();
    const width = box !== undefined && Number.isFinite(box.width) && box.width > 0 ? box.width : 1;
    const height = box !== undefined && Number.isFinite(box.height) && box.height > 0 ? box.height : 1;
    return { width, height, dpr: devicePixelRatioNow() };
  }

  function armRatio(): void {
    ratioQuery?.removeEventListener("change", onRatio);
    ratioQuery = null;
    if (typeof matchMedia !== "function") return;
    ratioQuery = matchMedia(`(resolution: ${devicePixelRatioNow()}dppx)`);
    ratioQuery.addEventListener("change", onRatio);
  }

  /**
   * A render worker that could not start or bind leaves nothing behind: the
   * canvas is removed, the started worker terminated and the port released.
   */
  function failMount(): void {
    unmount();
    detachWatches();
    drawing = "unavailable";
    failure = "render-worker-unavailable";
  }

  /**
   * Stop watching the canvas box, the device pixel ratio and the window's
   * resize. `failMount` runs this from a microtask after `createStackView`
   * returned, so every watch it removes is already in place.
   */
  function detachWatches(): void {
    observer?.disconnect();
    observer = null;
    ratioQuery?.removeEventListener("change", onRatio);
    ratioQuery = null;
    if (typeof removeEventListener === "function") removeEventListener("resize", onWindowResize);
  }

  /**
   * Append, transfer and bind one canvas with a fresh render worker. A
   * throw at any step, a closed pool or a builder refused by the page's
   * policy included, and a refused or trapped bind all end in `failMount`.
   * A destroy during the bind leaves the cleanup to `destroy`.
   */
  async function mount(): Promise<boolean> {
    let started: Worker | null = null;
    try {
      const element = document.createElement("canvas");
      element.style.display = "block";
      element.style.width = "100%";
      element.style.height = "100%";
      host.appendChild(element);
      canvas = element;
      started = startStackRenderWorker(pool, options.renderWorker);
      worker = started;
      started.addEventListener("message", onMessage);
      link = connectStackRenderWorker(pool, started);
      for (let slot = 0; slot < inflight.length; slot += 1) inflight[slot] = null;
      const offscreen = element.transferControlToOffscreen();
      const box = measure();
      sentBox = box;
      const ready = await request(
        {
          kind: "bind", canvas: offscreen, width: box.width, height: box.height, dpr: box.dpr, budget,
          ...(petInterpolation === undefined ? {} : { petInterpolation }),
        },
        [offscreen],
      );
      // A destroy while the bind was answered has already cleaned up, and a
      // worker replaced meanwhile is not this mount's, so nothing is built.
      if (destroyed || worker !== started) return false;
      if (ready.ok !== true) {
        failMount();
        return false;
      }
      observer?.disconnect();
      if (typeof ResizeObserver === "function") {
        observer = new ResizeObserver(() => resize());
        observer.observe(element);
      }
      return true;
    } catch (error) {
      // A step that throws before the first await is caught while
      // createStackView is still running, before its watches exist, so the
      // failure waits one microtask. Only a mount whose worker is still
      // current, or that started none, fails the view.
      await Promise.resolve();
      const current = started === null || worker === started;
      if (!destroyed && !(error instanceof Destroyed) && current) failMount();
      return false;
    }
  }

  function unmount(): void {
    canvas?.remove();
    canvas = null;
    // The canvas the map described is gone, and a new worker clears nothing.
    blanking = false;
    dropMap();
    displayFlight = 0;
    displayPending = false;
    // A terminated worker answers nothing, so every request still waiting
    // on it is rejected as a trap rejects it, before the terminate. Every
    // caller already handles that: a clear resolves, a display restores
    // what was sent, a show recovers or refuses.
    const outstanding = [...waiters.values()];
    waiters.clear();
    for (const settle of outstanding) settle({ kind: "trap" });
    worker?.removeEventListener("message", onMessage);
    worker?.terminate();
    worker = null;
    link?.disconnect();
    link = null;
  }

  let mounted: Promise<boolean> = available ? mount().catch(() => false) : Promise.resolve(false);
  // A ratio change with the box unchanged reaches no ResizeObserver. The
  // media query fires when the window moves to another display, and the
  // window's resize fires under emulation, where Chromium sends no media
  // query change. `resize` posts nothing unless the box or ratio moved.
  const onWindowResize = (): void => resize();
  if (available) {
    armRatio();
    if (typeof addEventListener === "function") addEventListener("resize", onWindowResize);
  }

  function seriesOf(url: string): bigint {
    let series = seriesByUrl.get(url);
    if (series === undefined) {
      series = BigInt(seriesByUrl.size + 1);
      seriesByUrl.set(url, series);
    }
    return series;
  }

  /** Post the stack once per epoch and resolve its epoch. */
  function ensureStack(): Promise<number> {
    if (stack !== null) return stack;
    const keys = entries.map((entry) => ({ series: seriesOf(entry.url), instance: 1, frame: entry.frame }));
    const mine: Promise<number> = mounted.then(async (ok) => {
      if (!ok) throw new OcelliError("CoreLoadFailed", "the view's canvas did not bind");
      const reply = await request({ kind: "stack", keys });
      if (reply.ok !== true || typeof reply.epoch !== "number") {
        throw new OcelliError("CommitRefused", `the render worker refused the stack: ${String(reply.code)}`);
      }
      // A reply for a stack that setStack or clear has since dropped names
      // a dead epoch, and the view's epoch stays the current stack's.
      if (stack === mine) epoch = reply.epoch;
      return reply.epoch;
    });
    stack = mine;
    mine.catch(() => undefined);
    return mine;
  }

  function dropEpoch(): void {
    stack = null;
    epoch = 0;
    generation += 1;
    kept.clear();
    uncacheable.clear();
    caching.clear();
    queue.length = 0;
    shownIndex = -1;
    shownEpoch = 0;
    shownFacts = null;
  }

  function settleShow(ticket: ShowTicket, result: ShowResult): void {
    if (ticket.done) return;
    ticket.done = true;
    if (showing === ticket) showing = null;
    ticket.resolve(result);
  }

  function supersede(): void {
    const previous = showing;
    if (previous !== null) settleShow(previous, { status: "superseded", index: previous.index });
  }

  function idleWorker(url: string): number | null {
    const preferred = affinity.get(url);
    if (preferred !== undefined && inflight[preferred] === null) return preferred;
    for (let step = 0; step < inflight.length; step += 1) {
      const slot = (roundRobin + step) % inflight.length;
      if (inflight[slot] === null) {
        roundRobin = (slot + 1) % inflight.length;
        return slot;
      }
    }
    return null;
  }

  /** Keep URL affinity first. For a manual step, reuse the idle decoder
   * of the displayed frame before starting another WASM instance. */
  function routeShow(url: string): number {
    const preferred = affinity.get(url);
    if (preferred !== undefined) return preferred;
    const current = entries[shownIndex];
    const warm = current === undefined ? undefined : affinity.get(current.url);
    if (warm !== undefined && inflight[warm] === null) return warm;
    const slot = roundRobin % Math.max(1, inflight.length);
    roundRobin = (slot + 1) % Math.max(1, inflight.length);
    return slot;
  }

  /** Post one fetch and hold its worker busy until the fetch settles. */
  function dispatchFetch(slot: number, index: number, prefetch: boolean, id: number): Promise<StackFetchOutcome> {
    const source = entries[index];
    const joined = link;
    if (source === undefined || joined === null) {
      return Promise.resolve({ ok: false, refusal: { code: "aborted" } });
    }
    flightToken += 1;
    const token = flightToken;
    inflight[slot] = { token, index, generation };
    affinity.set(source.url, slot);
    // A closed pool throws synchronously. That is the fetch's `aborted`
    // outcome, so the slot frees below and no rejection escapes.
    let outcome: Promise<StackFetchOutcome>;
    try {
      outcome = postStackFetch(pool, slot, joined, { id, source, index, epoch, prefetch });
    } catch {
      outcome = Promise.resolve({ ok: false, refusal: { code: "aborted" } });
    }
    return outcome.then((settled) => {
      if (inflight[slot]?.token === token) inflight[slot] = null;
      pumpPrefetch();
      return settled;
    });
  }

  function requested(index: number): boolean {
    return (
      queue.includes(index) ||
      caching.has(index) ||
      inflight.some((flight) => flight !== null && flight.index === index && flight.generation === generation)
    );
  }

  function pumpPrefetch(): void {
    if (destroyed || trapped || stack === null || epoch === 0) return;
    while (queue.length > 0) {
      const index = queue[0];
      const source = index === undefined ? undefined : entries[index];
      if (index === undefined || source === undefined) {
        queue.shift();
        continue;
      }
      if (kept.has(index) || uncacheable.has(index)) {
        queue.shift();
        continue;
      }
      const slot = idleWorker(source.url);
      if (slot === null) return;
      queue.shift();
      const atEpoch = epoch;
      const atGeneration = generation;
      const id = nextId();
      const cached = awaitReply(id);
      const ready = cached
        .then((reply) => {
          if (
            reply.ok === true &&
            reply.epoch === epoch &&
            atEpoch === epoch &&
            atGeneration === generation &&
            reply.facts !== undefined
          ) {
            kept.set(index, reply.facts);
          } else if (
            reply.ok === false &&
            reply.code === "cache" &&
            reply.epoch === epoch &&
            atEpoch === epoch &&
            atGeneration === generation
          ) {
            uncacheable.add(index);
          }
        })
        .catch(() => undefined)
        .finally(() => {
          if (caching.get(index) === ready) caching.delete(index);
        });
      caching.set(index, ready);
      // dispatchFetch never throws and its outcome never rejects, a closed
      // pool included, so this chain cannot reject.
      void dispatchFetch(slot, index, true, id).then((outcome) => {
        // A refused or aborted prefetch is never answered on the port.
        if (!outcome.ok) {
          const settle = waiters.get(id);
          waiters.delete(id);
          settle?.({ kind: "cached", ok: false });
        }
      });
    }
  }

  async function recover(): Promise<boolean> {
    unmount();
    trapped = false;
    dropEpoch();
    mounted = mount().catch(() => false);
    const ok = await mounted;
    if (!ok) return false;
    // Replay the caller's newest display before the stack, so the
    // reshown frame commits under it.
    sent = INITIAL_DISPLAY;
    accepted = INITIAL_DISPLAY;
    // The new render worker has applied no display, so its readbacks carry
    // seq 0 at zoom 1 until the replay below, if any, is accepted.
    zoomBySeq.set(0, 1);
    flushDisplay();
    return true;
  }

  async function runShow(ticket: ShowTicket): Promise<void> {
    const { index } = ticket;
    let traps = 0;
    for (;;) {
      try {
        if (trapped) {
          traps += 1;
          if (traps > 1 || !(await recover())) {
            settleShow(ticket, { status: "refused", index, code: failure ?? "trap" });
            return;
          }
        }
        if (ticket.done) return;
        warmStackDecoder(pool);
        const atEpoch = await ensureStack();
        if (ticket.done) return;
        // A second fetch would abort the same port's in-flight prefetch.
        // Join only this index. A failed admission falls through to demand.
        const ready = caching.get(index);
        if (ready !== undefined) {
          await ready;
          if (ticket.done) return;
          if (trapped) continue;
        }
        if (kept.has(index)) {
          const reply = await request({ kind: "show", index });
          if (ticket.done) return;
          const facts = reply.facts ?? kept.get(index);
          if (reply.ok === true && reply.resident === true && facts !== undefined) {
            shownIndex = index;
            shownEpoch = atEpoch;
            shownFacts = facts;
            settleShow(ticket, { status: "shown", index, facts, resident: true });
            return;
          }
          kept.delete(index);
        }
        const source = entries[index];
        if (source === undefined) {
          settleShow(ticket, { status: "refused", index, code: "index" });
          return;
        }
        const slot = routeShow(source.url);
        const id = nextId();
        const presented = awaitReply(id);
        presented.catch(() => undefined);
        const outcome = dispatchFetch(slot, index, false, id);
        const first = await Promise.race([presented, outcome.then((settled) => ({ fetched: settled }))]);
        if (ticket.done) {
          waiters.delete(id);
          return;
        }
        let reply: Reply;
        if ("fetched" in first) {
          if (!first.fetched.ok) {
            waiters.delete(id);
            settleShow(ticket, { status: "refused", index, code: first.fetched.refusal.code });
            return;
          }
          reply = await presented;
        } else {
          reply = first;
        }
        if (ticket.done) return;
        if (reply.ok === true && reply.facts !== undefined && reply.epoch === epoch) {
          kept.set(index, reply.facts);
          shownIndex = index;
          shownEpoch = atEpoch;
          shownFacts = reply.facts;
          settleShow(ticket, { status: "shown", index, facts: reply.facts, resident: false });
        } else {
          settleShow(ticket, { status: "refused", index, code: String(reply.code ?? "refused") });
        }
        return;
      } catch (error) {
        if (ticket.done) return;
        if (error instanceof Destroyed || destroyed) {
          settleShow(ticket, { status: "refused", index, code: "destroyed" });
          return;
        }
        if (failure !== null) {
          settleShow(ticket, { status: "refused", index, code: failure });
          return;
        }
        if (error instanceof Trapped || trapped) {
          trapped = true;
          continue;
        }
        settleShow(ticket, {
          status: "refused",
          index,
          code: error instanceof OcelliError ? error.code : "refused",
        });
        return;
      }
    }
  }

  /** F-302. Forget the kept facts of every index of the current stack keyed `key`. */
  function forgetKey(key: { series: bigint; frame: number }): void {
    entries.forEach((entry, index) => {
      if (entry.frame === key.frame && seriesByUrl.get(entry.url) === key.series) kept.delete(index);
    });
  }

  /**
   * F-302. Post one release to the bound render worker and resolve the count
   * it reports. `forget` drops the kept facts the release made stale, once
   * at the call and again at the reply, while the stack is still the one the
   * call was made in, since the worker may have cached a frame before it ran
   * the release. Resolves 0, and never rejects, when the canvas never bound,
   * the view failed or was destroyed, the worker trapped or was ended, or
   * the worker refused the message. A trapped worker is sent nothing.
   */
  function releaseRequest(message: Record<string, unknown>, forget: () => void): Promise<number> {
    forget();
    if (!available || failure !== null) return Promise.resolve(0);
    const atGeneration = generation;
    return mounted
      .then(async (ok) => {
        if (!ok || destroyed || trapped || worker === null) return 0;
        const reply = await request(message);
        if (reply.ok !== true || typeof reply.count !== "number") return 0;
        if (!destroyed && generation === atGeneration) forget();
        return reply.count;
      })
      .catch(() => 0);
  }

  function scheduleFlush(): void {
    if (flushHandle !== null || destroyed || !available) return;
    const run = (): void => {
      flushHandle = null;
      flushDisplay();
    };
    flushHandle = typeof requestAnimationFrame === "function" ? requestAnimationFrame(run) : (setTimeout(run, 16) as unknown as number);
  }

  /**
   * Post a pending display now, ahead of a show, so the shown frame commits
   * under the caller's newest display and not the one before it.
   */
  function flushPending(): void {
    if (flushHandle === null && !displayPending) return;
    if (flushHandle !== null) {
      if (typeof cancelAnimationFrame === "function") cancelAnimationFrame(flushHandle);
      else clearTimeout(flushHandle);
      flushHandle = null;
    }
    // A show posts the newest display ahead of itself even past a batch in
    // flight, so the frame it shows commits under that display.
    displayPending = false;
    flushDisplay(true);
  }

  /** Clear the flight `flight` if it is still current, and post what waited on it. */
  function landDisplay(flight: number): void {
    if (displayFlight !== flight) return;
    displayFlight = 0;
    if (!displayPending) return;
    displayPending = false;
    flushDisplay();
  }

  function flushDisplay(force = false): void {
    if (destroyed || trapped || worker === null) return;
    const next = wanted;
    if (sameWanted(next, sent)) return;
    if (displayFlight !== 0 && !force) {
      displayPending = true;
      return;
    }
    displayFlights = displayFlights >= Number.MAX_SAFE_INTEGER ? 1 : displayFlights + 1;
    const flight = displayFlights;
    displayFlight = flight;
    displaySeq = displaySeq >= U32_MAX ? 1 : displaySeq + 1;
    const seq = displaySeq;
    // The render worker packs `SetInvert` per frame, since MONOCHROME1
    // is a frame fact this view does not hold.
    const commands: PackedCommand[] = [
      { kind: "Zoom", factor: next.zoom },
      { kind: "Pan", x: next.panX, y: next.panY },
    ];
    const bytes = packCommands(VIEWPORT_ID, commands);
    zoomBySeq.set(seq, next.zoom);
    sent = next;
    void mounted.then((ok) => {
      if (!ok || destroyed) {
        landDisplay(flight);
        return;
      }
      request(
        {
          kind: "display",
          seq,
          buffer: bytes.buffer,
          invert: next.invert,
          window: next.window === null ? null : { ...next.window },
          fileLut: next.fileLut,
        },
        [bytes.buffer],
      )
        .then((reply) => {
          if (reply.ok === true) {
            accepted = next;
          } else {
            if (sameWanted(sent, next)) sent = accepted;
            dispatchError(String(reply.code ?? "refused"));
          }
          landDisplay(flight);
        })
        .catch(() => {
          if (sameWanted(sent, next)) sent = accepted;
          landDisplay(flight);
        });
    });
  }

  function live(): void {
    if (destroyed) throw new OcelliError("InvalidOptions", "the stack view is destroyed");
  }

  function checkIndex(index: unknown): number {
    if (typeof index !== "number" || !Number.isInteger(index) || index < 0 || index >= entries.length) {
      throw new OcelliError("InvalidValue", "the index is not an integer inside the stack");
    }
    return index;
  }

  function resize(): void {
    if (destroyed || !available || canvas === null) return;
    const box = measure();
    if (
      sentBox !== null &&
      sentBox.width === box.width &&
      sentBox.height === box.height &&
      sentBox.dpr === box.dpr
    ) {
      return;
    }
    sentBox = box;
    void mounted.then((ok) => {
      if (!ok || destroyed) return;
      request({ kind: "resize", width: box.width, height: box.height, dpr: box.dpr })
        .then((reply) => {
          if (reply.ok === true) seam.dispatch({ name: "viewport.resized" });
          else {
            if (sentBox === box) sentBox = null;
            dispatchError(String(reply.code ?? "refused"));
          }
        })
        .catch(() => {
          if (sentBox === box) sentBox = null;
        });
    });
  }

  const view: StackView = {
    host,
    get drawing() {
      return destroyed ? "unavailable" : drawing;
    },
    route: "cpu",
    get length() {
      return entries.length;
    },
    get index() {
      return shownIndex;
    },
    get facts() {
      return shownFacts;
    },
    get rows() {
      return shownFacts?.rows ?? null;
    },
    get columns() {
      return shownFacts?.columns ?? null;
    },
    setStack(next: readonly StackEntry[]): void {
      live();
      if (!Array.isArray(next) || next.length > STACK_KEY_LIMIT) {
        throw new OcelliError("InvalidValue", "the stack is not a list of at most 4194304 entries");
      }
      const resolved = next.map((entry) => {
        refuseUnknownOptions("StackEntry", entry, FRAME_SOURCE_KEYS);
        return Object.freeze(resolveFrameSource(entry));
      });
      supersede();
      entries = Object.freeze(resolved);
      dropEpoch();
      if (available && entries.length > 0) void ensureStack();
    },
    show(index: number): Promise<ShowResult> {
      if (destroyed) return Promise.resolve({ status: "refused", index, code: "destroyed" });
      checkIndex(index);
      if (!available) return Promise.resolve({ status: "refused", index, code: "no-offscreen-canvas" });
      if (failure !== null) return Promise.resolve({ status: "refused", index, code: failure });
      // The frame on screen, with no newer show in flight, is answered here
      // and nothing republishes. A pending show must be overtaken in the
      // render worker, so it takes the resident path below.
      if (
        showing === null &&
        !trapped &&
        index === shownIndex &&
        shownFacts !== null &&
        shownEpoch === epoch &&
        epoch !== 0
      ) {
        return Promise.resolve({ status: "shown", index, facts: shownFacts, resident: true });
      }
      // Joining a prefetch delays the next worker request. Retire the
      // older demand now so its late frame cannot draw during that wait.
      if (showing !== null && caching.has(index) && !trapped) worker?.postMessage({ kind: "supersede" });
      supersede();
      const queued = queue.indexOf(index);
      if (queued !== -1) queue.splice(queued, 1);
      flushPending();
      return new Promise<ShowResult>((resolve) => {
        const ticket: ShowTicket = { index, resolve, done: false };
        showing = ticket;
        void runShow(ticket);
      });
    },
    prefetch(indices: readonly number[]): void {
      live();
      if (!Array.isArray(indices)) throw new OcelliError("InvalidValue", "prefetch takes a list of indices");
      const checked = indices.map((index) => checkIndex(index));
      // A zero budget keeps no frame, so a prefetch would only decode twice.
      if (!available || budget === 0) return;
      for (const index of checked) {
        if (showing?.index === index || kept.has(index) || (index === shownIndex && shownEpoch === epoch) || requested(index)) continue;
        queue.push(index);
      }
      if (queue.length === 0) return;
      void ensureStack()
        .then(() => pumpPrefetch())
        .catch(() => undefined);
    },
    setDisplay(display: StackDisplay): void {
      live();
      wanted = copyDisplay(display, fileLut);
      if (!sameWanted(wanted, sent)) scheduleFlush();
    },
    useFileVoiLut(enabled: boolean): void {
      live();
      if (typeof enabled !== "boolean") throw new OcelliError("InvalidValue", "useFileVoiLut takes a boolean");
      fileLut = enabled;
      wanted = { ...wanted, fileLut };
      if (!sameWanted(wanted, sent)) scheduleFlush();
    },
    defaultWindow(): StackWindow | null {
      live();
      const window = shownFacts?.window ?? null;
      if (shownFacts === null || shownFacts.kind === "rgb" || window === null) return null;
      return Object.freeze({ center: window.center, width: window.width, fn: window.fn });
    },
    fit(): void {
      live();
      wanted = { ...wanted, zoom: 1, panX: 0, panY: 0 };
      if (!sameWanted(wanted, sent)) scheduleFlush();
    },
    resize(): void {
      live();
      resize();
    },
    fitScale(): number | null {
      live();
      if (readback === null) return null;
      const origin = cameraImageToCanvas(readback.camera, 0, 0);
      const column = cameraImageToCanvas(readback.camera, 1, 0);
      const zoom = zoomBySeq.get(readback.seq);
      if (origin === null || column === null || zoom === undefined) return null;
      return Math.hypot(column.x - origin.x, column.y - origin.y) / zoom;
    },
    imageToCanvas(x: number, y: number): StackPoint | null {
      live();
      return readback === null ? null : cameraImageToCanvas(readback.camera, x, y);
    },
    canvasToImage(x: number, y: number): StackPoint | null {
      live();
      return readback === null ? null : cameraCanvasToImage(readback.camera, x, y);
    },
    pixelMap(): StackPixelMap | null {
      return destroyed ? null : map;
    },
    onView(listener: (next: StackPixelMap | null) => void): () => void {
      if (typeof listener !== "function") throw new OcelliError("InvalidValue", "onView takes a function");
      if (destroyed) return () => undefined;
      // A wrapper per call, so the same function subscribed twice is two
      // subscriptions and each returned function removes only its own.
      const own = (next: StackPixelMap | null): void => listener(next);
      viewListeners.add(own);
      return () => {
        viewListeners.delete(own);
      };
    },
    releaseFrame(index: number): Promise<boolean> {
      live();
      const source = entries[checkIndex(index)] as FrameSource;
      // `ensureStack`'s key. A URL it has not keyed was never cached.
      const series = seriesByUrl.get(source.url);
      if (series === undefined) return Promise.resolve(false);
      const key = { series, instance: 1, frame: source.frame };
      return releaseRequest({ kind: "release-frame", ...key }, () => forgetKey(key)).then((count) => count === 1);
    },
    release(): Promise<number> {
      live();
      return releaseRequest({ kind: "release" }, () => kept.clear());
    },
    clear(): Promise<void> {
      live();
      if (clearing !== null) return clearing;
      supersede();
      dropEpoch();
      dropMap();
      if (!available) return Promise.resolve();
      blanking = true;
      const run = mounted.then(async (ok) => {
        if (!ok || destroyed || link === null) return;
        const joined = link;
        await Promise.all([request({ kind: "clear" }).catch(() => undefined), postStackRelease(pool, joined)]);
      });
      clearing = run.finally(() => {
        clearing = null;
        // The `cleared` reply has arrived, or none is coming.
        blanking = false;
      });
      return clearing;
    },
    destroy(): void {
      if (destroyed) return;
      destroyed = true;
      viewListeners.clear();
      canvas?.remove();
      canvas = null;
      const pending = showing as ShowTicket | null;
      if (pending !== null) settleShow(pending, { status: "refused", index: pending.index, code: "destroyed" });
      detachWatches();
      if (flushHandle !== null) {
        if (typeof cancelAnimationFrame === "function") cancelAnimationFrame(flushHandle);
        else clearTimeout(flushHandle);
        flushHandle = null;
      }
      // Every outstanding request rejects, as a trap rejects them, so a
      // clear() awaiting the render worker resolves, no handler dispatches
      // anything, and nothing waits on a worker about to be terminated.
      const outstanding = [...waiters.values()];
      waiters.clear();
      for (const settle of outstanding) settle({ kind: "destroyed" });
      unmount();
      queue.length = 0;
      seam.disable();
    },
  };
  return view;
}
