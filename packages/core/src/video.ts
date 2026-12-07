/**
 * The library video source, F-241.
 *
 * Route A, decided by the operator on 2026-11-07: the browser's WebCodecs
 * `VideoDecoder` in a worker, the stream demuxed in Rust, the frames
 * converted once in `ocelli-pixel`, presented on a canvas the worker owns.
 * No pixel ever reaches this side, D3: the shell asks by sample index and
 * reads back status, metadata, refusal codes and drained ring bytes.
 *
 * Frame N is `table.samples()[N]`, the N-th sample of the stream's own
 * sample table in presentation order, never a time multiplied by a frame
 * rate. `setFrame(n)` is exact by that rule, and a repeated request for the
 * shown frame returns the held frame without a second decode.
 *
 * Cine plays each sample at its own presentation time from the stream, the
 * schedule read from the metadata's own `pts` array in the stream's
 * timescale, so a Cine Rate that disagrees with the stream is named by the
 * caller's inspector and never changes which frame is shown.
 *
 * The worker is this package's own `video.worker.js`, built beside this
 * file. `loadVideo` names the built video module's URL; the package ships
 * no wasm and never imports the glue statically.
 *
 * **Parsing and extraction are the worker's, not this file's.** Extraction,
 * projection and every attribute policy the open needs, the UID set, Bits
 * Stored, the photometric gate and the A.4 Total Length, live in the Rust
 * providers once. `loadVideo` takes exactly one of three inputs: the
 * extracted stream, the raw form whose shape the demuxer itself defines,
 * the encoded Part 10 instance's bytes, which the worker routes through
 * native parsing and extraction and then the stream demuxer, or a
 * `dicomweb` request, which the same pending-open pipeline retrieves
 * first, one owner for each. No JavaScript parser stands in for any
 * route, because a second parse of the same element is exactly the
 * defect the boundary exists to refuse.
 */

import { drainRing, type DrainResult } from "./ring.js";
import { decodeNamedEvent, type OcelliNamedEvent } from "./events.js";
import { refuseUnknownOptions, VIDEO_DICOMWEB_REQUEST_KEYS } from "./options.js";
import { OcelliError } from "./ocelli-error.js";
import { DicomwebClient, DicomwebError, validDicomUid } from "./dicomweb.js";
import type { DicomwebCacheMode } from "./dicomweb.js";
import { encodeVideoDicomwebEnvelope, VIDEO_DICOMWEB_BODY_MAX_BYTES } from "./video-dicomweb.js";
import type { DicomwebResponseKind } from "./bulk.js";
import { packCommands, type PackedCommand } from "./commands.js";
import { VIDEO_SESSION_VIEWPORT, VIDEO_ERROR_CODES } from "./video-protocol.js";
export { VIDEO_ERROR_CODES } from "./video-protocol.js";
import type {
  VideoCanvasState,
  VideoModuleExports,
  VideoPresentationState,
  VideoWorkerCommand,
  VideoWorkerResponse,
} from "./video-protocol.js";
import { decodeVideoQueryReadback, normalizeVideoQueryPoint, normalizeVideoQueryRegion,
  packVideoQueryPacket } from "./video-query.js";
import type { NormalizedVideoQuery, VideoQueryTarget, VideoQueryExpectation,
  VideoQueryExpectedRow, VideoQueryRegionShapeInput, VideoQueryIndexPoint,
  VideoQueryChannelStatistics } from "./video-query.js";

/** Coordinates on the converted visible grid, whose first sample centre is0,0. */
export type VideoIndexPoint = VideoQueryIndexPoint;
/** A rectangle, ellipse or polygon in visible-grid index coordinates. */
export type VideoRegion = VideoQueryRegionShapeInput;
/** One raw channel's population statistics, before window or clipping. */
export type VideoChannelStatistics = VideoQueryChannelStatistics;
/** One immutable observation of committed, converted RGB. */
export interface VideoValue {
  readonly index: number;
  readonly column: number;
  readonly row: number;
  readonly unit: "RGB";
  readonly rgb: readonly [number, number, number];
}
/** Raw channel statistics and continuous area in index-pixel units. */
export interface VideoRegionStatistics {
  readonly index: number;
  readonly unit: "RGB";
  readonly count: number;
  readonly areaPx2: number;
  readonly paddingExcluded: 0;
  readonly r: VideoChannelStatistics;
  readonly g: VideoChannelStatistics;
  readonly b: VideoChannelStatistics;
}

/** The metadata one open video carries, read from the demuxed table. */
export interface VideoMetadata {
  readonly samples: number;
  readonly container: string;
  readonly codec: string | null;
  readonly codedWidth: number;
  readonly codedHeight: number;
  readonly visibleWidth: number;
  readonly visibleHeight: number;
  readonly audio: boolean;
  readonly interlaced: boolean;
  readonly timescale: number | null;
  /** Presentation times in timescale units, presentation order. */
  readonly pts: readonly number[];
  /**
   * The photometric the route draws, present when the worker's module
   * names one: `MONOCHROME2` for a one-sample MPEG-2 instance, whose Y
   * plane is drawn through the monochrome chain, and `YBR_PARTIAL_420`
   * for every other video open, including a raw open. Read only: the
   * stream stays authoritative over the instance's declaration.
   */
  readonly photometric?: "MONOCHROME2" | "YBR_PARTIAL_420";
  /**
   * The instance open's own declaration disagreements, PS3.5 8.2.7 to
   * 8.2.11, absent on a raw open and on an instance whose declarations
   * agree. Each is a narrow numeric diagnostic the stream stays
   * authoritative over: field name, declared value, expected value and
   * the basis, `stream` or `syntax`. This shell never recomputes them.
   */
  readonly disagreements?: readonly {
    readonly field: string;
    readonly declared: number;
    readonly expected: number;
    readonly basis: "stream" | "syntax";
  }[];
  readonly colour: {
    readonly matrix_coefficients: number;
    readonly full_range: boolean;
    readonly code_point_source: string;
    readonly range_source: string;
  } | null;
}

export const VIDEO_LOAD_KEYS = [
  "canvas",
  "moduleUrl",
  "mpeg2ModuleUrl",
  "stream",
  "instance",
  "dicomweb",
  "worker",
] as const;

/**
 * The MPEG-2 transfer syntax UIDs, the family the plain video build does
 * not decode and the separate MPEG-2 module does. The shell consults this
 * list only for a `stream` input, whose UID is caller-supplied metadata
 * it holds before any load, and never for an `instance` or `dicomweb`
 * input, whose transfer syntax sits inside the Part 10 bytes only the
 * worker's seam parses.
 */
export const VIDEO_MPEG2_TRANSFER_SYNTAX_UIDS = [
  "1.2.840.10008.1.2.4.100",
  "1.2.840.10008.1.2.4.100.1",
  "1.2.840.10008.1.2.4.101",
  "1.2.840.10008.1.2.4.101.1",
] as const;

/** The extracted stream of one video instance, the demuxer's own input. */
export interface VideoStream {
  /** Transfer Syntax UID, one of the sixteen the registry names. */
  readonly uid: string;
  /** Bits Stored (0028,0101), the depth the open checks, PS3.5 8.2.8. */
  readonly bitsStored: number;
  /** The concatenated encapsulated stream, the exact demux input. */
  readonly bytes: Uint8Array | ArrayBuffer;
}

/**
 * One encoded Part 10 instance's bytes, the local ingest seam's own input.
 * The body supplies its own transfer syntax UID and Bits Stored, so no
 * auxiliary value from this side is ever authority over it, and no
 * JavaScript attribute or UID may override what is parsed from it.
 */
export type VideoBytes = Uint8Array | ArrayBuffer;

/** The options `loadVideo` accepts, exactly one input of the three. */
export type VideoSourceOptions = {
  /**
   * The presentation canvas. Its control transfers to the worker, so the
   * element must not already have been transferred.
   */
  readonly canvas: HTMLCanvasElement;
  /** URL of the built video module's `ocelli_wasm.js`. */
  readonly moduleUrl: string;
  /**
   * URL of the built MPEG-2 module's `ocelli_wasm.js`. Required for a
   * `stream` input whose UID names an MPEG-2 transfer syntax. For any
   * other stream it only tells a later MPEG-2 `open` whether
   * `moduleUrl` is that build. Refused when present and not a non-empty
   * string.
   */
  readonly mpeg2ModuleUrl?: string;
  /** The extracted stream, whose Part 10 seam is the worker's. */
  readonly stream: VideoStream;
  /** Not present with `stream` or `dicomweb`: the inputs are mutually exclusive. */
  readonly instance?: never;
  /** Not present with `stream` or `instance`: the inputs are mutually exclusive. */
  readonly dicomweb?: never;
  /** A worker factory for a host that constructs workers itself. */
  readonly worker?: () => Worker;
} | {
  readonly canvas: HTMLCanvasElement;
  readonly moduleUrl: string;
  /**
   * URL of the built MPEG-2 module's `ocelli_wasm.js`. Never consulted
   * for an `instance` input, whose transfer syntax sits inside the
   * Part 10 bytes the worker's seam parses.
   */
  readonly mpeg2ModuleUrl?: string;
  /** Not present with `instance` or `dicomweb`: the inputs are mutually exclusive. */
  readonly stream?: never;
  /** The encoded Part 10 instance's bytes, the local ingest seam's input. */
  readonly instance: VideoBytes;
  /** Not present with `stream` or `instance`: the inputs are mutually exclusive. */
  readonly dicomweb?: never;
  readonly worker?: () => Worker;
} | {
  readonly canvas: HTMLCanvasElement;
  readonly moduleUrl: string;
  /**
   * URL of the built MPEG-2 module's `ocelli_wasm.js`. Never consulted
   * for a `dicomweb` input, whose transfer syntax sits inside the
   * Part 10 bytes the worker's seam parses.
   */
  readonly mpeg2ModuleUrl?: string;
  /** Not present with `stream` or `instance`: the inputs are mutually exclusive. */
  readonly stream?: never;
  /** Not present with `stream` or `instance`: the inputs are mutually exclusive. */
  readonly instance?: never;
  /**
   * Not present with `stream` or `instance`: the inputs are mutually
   * exclusive. The initial load retrieves the instance over DICOMweb
   * through the same bounded client and the same pending-open pipeline
   * the existing source's own remote route uses.
   */
  readonly dicomweb: VideoDicomwebRequest;
  readonly worker?: () => Worker;
};

/**
 * One remote open request, the input `VideoSource.openDicomweb` accepts.
 * Every field is captured exactly once at issue and normalized before any
 * older fetch retires or any HTTP starts, so later mutation of the caller's
 * own object cannot alter the issued request. The URLs name the existing
 * DICOMweb endpoints, the fetch function is the caller's transport, and the
 * optional signal aborts the fetching phase only, never a posted open.
 */
export type VideoDicomwebRequest = {
  /** Which retrieve the bounded client performs, WADO-URI or WADO-RS. */
  readonly representation: "wado-uri" | "wado-rs";
  /** The studies service root the RS retrieve resolves against. */
  readonly studiesServiceUrl: string;
  /** The WADO-URI endpoint the URI retrieve resolves against. */
  readonly wadoUriUrl: string;
  /** The caller's fetch function, captured by reference, never re-read. */
  readonly fetch: typeof fetch;
  /** The optional cache mode, the bounded client's own union. */
  readonly cache?: DicomwebCacheMode;
  /** The requested study, series and instance UIDs, validated by shape. */
  readonly studyUid: string;
  readonly seriesUid: string;
  readonly instanceUid: string;
  /** The optional caller signal, honored while the entry is fetching. */
  readonly signal?: AbortSignal;
};

/**
 * One video refusal, the worker's code and sentence.
 *
 * This class does not extend [`OcelliError`](./ocelli-error.js), on
 * purpose: `OcelliError`'s `code` is the shell's string namespace, and the
 * video refusal's code is the worker's stable numeric one. One class
 * carrying both namespaces would let a caller compare a number to a string
 * code by accident.
 */
export class VideoError extends Error {
  /** The stable `VideoRefusal::code`, 0 when the worker could not decide. */
  readonly code: number;

  constructor(code: number, message: string) {
    super(message);
    this.name = "VideoError";
    this.code = code;
  }
}

/** Why the source refuses a control change. */
export type VideoControlRefusal = "rate" | "range" | "state";

/** One frame presented: its sample index and the draw that published it. */
export interface VideoFrameEvent {
  readonly index: number;
}

/** One refused show or open, by code and sentence. */
export interface VideoErrorEvent {
  readonly code: number;
  readonly message: string;
  /** The sample index of the refused show, when one was refused. */
  readonly index?: number;
}

/**
 * One presentation choice, the coordinator library grant of 2026-11-17.
 * Only the numeric LINEAR window and an explicit invert are public: there
 * is no colormap and no function override in this API. A choice carries a
 * window, an invert, or both, and every field present is applied. An
 * omitted field keeps the native owner's own value, never a JavaScript
 * copy of it. Reset is one choice carrying 128/256 and invert false.
 */
export type VideoPresentationChoice =
  | {
      readonly window: { readonly centre: number; readonly width: number };
      readonly invert?: boolean;
    }
  | { readonly invert: boolean; readonly window?: never };

/**
 * One presentation batch's final native result, shared by every valid call
 * that joined the frame batch. It is explicitly not a claim that each
 * intermediate pointer position was painted. The state is the actual
 * native readback after the batch applied, the index is the publication
 * the shell can claim under the adopted source, and `error` is present
 * only when the choice was accepted but its publication failed.
 */
export interface VideoPresentationResult {
  readonly presentation: VideoPresentationState;
  readonly presentedIndex: number | null;
  readonly error?: VideoError;
}

/** A named ring event the worker drained after a draw. */
export type VideoNamedEvent = OcelliNamedEvent;

export type VideoListener<Events> = (event: Events) => void;

const FIRST_ID = 1;

/**
 * One fetching dicomweb entry's owned fetch state. The controller is the
 * entry's own HTTP controller, the user's signal only commands it while
 * the entry is FETCHING. The cell is the one operation-local capture the
 * bounded client's receive callback fills, and it is emptied before the
 * post, so no full body ever sits in POSTED pending metadata. The raw
 * HTTP body, the assembled envelope, the worker's structured clone and
 * the native copy are four distinct transient owners, and none outlives
 * its own step.
 */
interface VideoDicomwebFetch {
  readonly controller: AbortController;
  readonly cell: { bytes: Uint8Array | null; kind: DicomwebResponseKind | null };
  /** Removes the user's abort listener, called when the entry reaches POSTED. */
  readonly unlisten: () => void;
  /**
   * The full own cleanup: unlisten, abort the owned HTTP and drop the
   * captured body refs. Called by retirement, close, worker death, the
   * losing completions, the unposted preparation failures and the
   * fetch-to-post transition, where the abort follows a settled retrieval
   * and cancels nothing.
   */
  readonly dispose: () => void;
}

/**
 * The module-local symbol naming `VideoSource`'s normalized-open
 * dispatch. It is not exported: module-local `loadVideo` calls the same
 * method the public `open` funnels into, after its own single
 * pre-transfer snapshot, and no caller outside this module can reach it.
 */
const OPEN_NORMALIZED = Symbol("video.openNormalized");

/** Bind the loader's canvas without adding a public constructor argument. */
const BIND_MOUNTED_CANVAS = Symbol("video.bindMountedCanvas");

/**
 * The module-local symbol naming `VideoSource`'s initial dicomweb-open
 * dispatch, the loader's own entry into the same reservation and
 * pending-open pipeline the public remote route uses. It is not exported:
 * module-local `loadVideo` calls it once per load, after its own
 * pre-transfer capture, and no caller outside this module can reach it.
 */
const OPEN_DICOMWEB_STARTUP = Symbol("video.openDicomwebStartup");

/**
 * The operation-owned startup wait one initial dicomweb load hands its
 * reservation. `ready` is the bare module-load handshake's own promise,
 * resolved by the worker's ready reply and rejected by a start failure or
 * a worker death; `dispose` removes exactly the subscriptions that wait
 * was holding on the worker. The data is concrete, not a framework: the
 * reservation owns the wait so a retired entry can never leave a ready,
 * error or messageerror subscription behind.
 */
interface VideoStartupWait {
  readonly ready: Promise<void>;
  readonly dispose: () => void;
}

interface VideoOperationPending {
  readonly kind: "open" | "show" | "presentation";
  readonly index?: number;
  readonly mpeg2Stream?: boolean;
  readonly identity: number;
  readonly frame: number;
  phase?: "fetching" | "posted";
  fetch?: VideoDicomwebFetch;
  resolve: (value?: VideoPresentationResult) => void;
  reject: (error: VideoError | OcelliError) => void;
}

/** Only scalar correlations survive packing. A live row retains its original batch. */
interface VideoQueryBatch {
  readonly id: number;
  readonly expected: VideoQueryExpectation;
}

interface VideoQueryPendingBase {
  readonly kind: "query";
  readonly identity: number;
  readonly frame: number;
  readonly revision: number;
  normalized: NormalizedVideoQuery | null;
  batch: VideoQueryBatch | null;
  readonly phase?: never;
  readonly fetch?: never;
  reject: (error: VideoError | OcelliError) => void;
}

type VideoQueryPending = VideoQueryPendingBase & (
  | { readonly queryKind: "point"; resolve: (value: VideoValue) => void }
  | { readonly queryKind: "region"; resolve: (value: VideoRegionStatistics) => void }
);

interface VideoScheduleAnchor {
  readonly anchorWall: number;
  readonly anchorPts: number;
}

interface VideoInitialDwell {
  readonly epoch: number;
  readonly index: number;
  readonly revision: number;
  readonly document: Document;
  readonly observedAt: number;
}

/** Half a millisecond: lateness below this is clock noise, not a late draw. */
const LATE_GUARD_MS = 0.5;

/**
 * One open video.
 *
 * Create one with [`loadVideo`]. Every method is safe to call after
 * [`close`](#close); a closed source refuses by name rather than silently
 * doing nothing.
 */
export class VideoSource {
  readonly #worker: Worker;
  readonly #ownsWorker: boolean;
  /**
   * The one module fact a source holds, three-valued: whether its worker
   * was started with the MPEG-2 module (`"mpeg2"`), started with the
   * plain module (`"plain"`), or started without the load being able to
   * prove which (`"unknown"`, an instance or DICOMweb load whose syntax
   * sits inside the Part 10 bytes only the worker parses, or a stream
   * load on a module URL with no `mpeg2ModuleUrl` supplied to compare it
   * against). Only `loadVideo`'s selection decides it, at the one moment
   * a module URL is chosen. A source known to run the plain module
   * refuses an MPEG-2 stream by name before the post, and an unknown
   * fact posts, leaving the answer to the worker's own code-3 refusal.
   */
  readonly #moduleFact: "mpeg2" | "plain" | "unknown";
  #state: "opening" | "ready" | "failed" | "closed" = "opening";
  #metadata: VideoMetadata | null = null;
  #nextId = FIRST_ID;
  /**
   * The accepted source's epoch, the actual native stack epoch of the
   * live session at install time, D2. It arrives only in an opened
   * reply's own outcome and is an opaque equality identity: the wrapping
   * counter's own value, never compared by ordering and never synthesized
   * on arrival. Zero before the first acceptance.
   */
  #epoch = 0;
  /**
   * The open intent the currently adopted source was accepted under. The
   * intent total-orders adoptions without ordering epochs: an accepted
   * result whose intent is strictly newer than this installs, an older or
   * equal one settles its own promise and changes nothing, and this is the
   * only ordering between accepted results. The currently issued intent
   * {@link #openIntent} stays distinct from it: a newer logical request
   * may already be in flight while the last actual adoption stands.
   */
  #lastAdoptedIntent = 0;
  /**
   * The current open intent, D2. A newer open retires an older pending
   * candidate, which is disposed without installing when it completes.
   */
  #openIntent = 0;
  readonly #pending = new Map<number, VideoOperationPending | VideoQueryPending>();
  /** Latest validated intents use existing request ids, including through getter reentry. */
  readonly #latestQueryIntent = { point: 0, region: 0 };
  readonly #frameListeners: VideoListener<VideoFrameEvent>[] = [];
  readonly #errorListeners: VideoListener<VideoErrorEvent>[] = [];
  readonly #eventListeners: VideoListener<readonly VideoNamedEvent[]>[] = [];
  #shownIndex: number | null = null;
  #lastRefused: number | null = null;
  /**
   * The observed native presentation, the getter's own value. It is an
   * immutable observation of native readback, never an input used to fill
   * missing choice fields. It starts null until the ready readback arrives
   * and follows only newer actual accepted readbacks afterwards. Source
   * adoption, refusal and scroll do not reset it, and a closed or failed
   * source retains its last observed snapshot as historical state.
   */
  #presentation: VideoPresentationState | null = null;
  /**
   * The presentation request id of the newest reply the shell knows was
   * actually accepted, the main-thread fence. Readback is adopted only
   * from a reply at or above it, never from the latest issued attempt, so
   * a delayed older reply cannot replace a newer acceptance's readback.
   * Request ids are not source epochs and no epoch ordering is used here.
   */
  #presentationFence = 0;
  /**
   * The frame batch collecting `setPresentation` calls until one
   * animation-frame flush. Pending request data is temporary and is never
   * presentation state. A batch carries the latest pending window and the
   * latest pending invert, each null while the native value is the one an
   * omitted field retains.
   */
  #presentationBatch: PresentationBatch | null = null;
  /** Whether one animation-frame flush is already scheduled. */
  #flushScheduled = false;
  /** The terminal failure's reason, set when the worker died. */
  #failure: string | null = null;
  /**
   * The sample whose publication is known to be accepted on the canvas,
   * D2. Decoded frame identity and accepted presentation are separate
   * facts: a changed resize clears the bitmap, so its failed publication
   * invalidates this claim and the same public frame request retries.
   */
  #presentedIndex: number | null = null;
  /** Latest actual canvas effect accepted from this source's provider. */
  #canvasRevision = 0;
  /**
   * The monotonic issue counter of presentation-affecting requests,
   * bumped by every posted show and every resize. Both identities draw
   * from it so their orders are comparable.
   */
  #issueSeq = 0;
  /**
   * The issue of the newest posted show, D1. A show's own response is
   * current for the frame choice it belongs to while this is its issue:
   * frame choice and canvas geometry are orthogonal, and a resize
   * selects no sample, so it never retires a pending current-source
   * frame choice. Only a newer frame choice, an accepted source
   * replacement, a close or a worker death retires it.
   */
  #lastFrameIssue = 0;
  /**
   * The issue of the newest posted resize, D1. A resize acknowledgement
   * is current for the geometry choice it belongs to while this is its
   * issue, and a show never retires it.
   */
  #lastGeometryIssue = 0;
  /**
   * The issue of the newest resize whose result has not arrived, D2.
   * While one is unresolved the duplicate fast path cannot assume the
   * old bitmap is accepted.
   */
  #geometryPending: number | null = null;
  // Playback schedule state.
  #playing = false;
  #rate = 1;
  #loop = false;
  #range: readonly [number, number] | null = null;
  #timer: ReturnType<typeof setTimeout> | null = null;
  #lateFrames = 0;
  /** Presentation-time units already played by wrapped cycles. */
  #cycleOffset = 0;
  /**
   * Which schedule owns the loop. A pause, play or rate change retires the
   * previous run, so a show pending across it can never revive a loop that
   * a newer schedule already replaced.
   */
  #runId = 0;
  #schedule: VideoScheduleAnchor | null = null;
  #mountedCanvas: HTMLCanvasElement | null = null;
  #firstDwellAvailable = false;
  #initialDwell: VideoInitialDwell | null = null;

  constructor(
    worker: Worker,
    ownsWorker: boolean,
    moduleFact: "mpeg2" | "plain" | "unknown" = "plain",
  ) {
    this.#worker = worker;
    this.#ownsWorker = ownsWorker;
    this.#moduleFact = moduleFact;
    this.#worker.onmessage = (event: MessageEvent<VideoWorkerResponse>) => {
      this.#receive(event.data);
    };
    // A dead or unreadable worker must never leave a show pending. Every
    // outstanding promise settles by name and the error is on the listeners.
    this.#worker.onerror = (event: ErrorEvent) => {
      this.#workerDied(event.message || "the video worker failed");
    };
    this.#worker.onmessageerror = () => {
      this.#workerDied("the video worker posted an unreadable message");
    };
  }

  [BIND_MOUNTED_CANVAS](canvas: HTMLCanvasElement): void {
    this.#mountedCanvas = canvas;
  }

  #workerDied(reason: string): void {
    if (this.#state === "closed") {
      return;
    }
    // Terminal failure is a consistent public state, D4: the schedule
    // stops and every later operation refuses by name instead of posting
    // into a dead worker and waiting forever.
    this.#state = "failed";
    this.#failure = reason;
    this.#retireInitialDwell();
    this.#mountedCanvas = null;
    this.#geometryPending = null;
    this.pause();
    // Settlement first, then the listeners: a throwing error listener
    // cannot strand the pending requests or the cleanup after them, D5.
    // A FETCHING dicomweb entry also aborts its owned HTTP and drops its
    // captured refs here, so its own losing completion finds no entry.
    for (const entry of this.#pending.values()) {
      entry.fetch?.dispose();
      entry.reject(new VideoError(0, reason));
    }
    this.#pending.clear();
    // A batch queued for its animation-frame flush cancels with code 0 and
    // makes no command, the terminal analogue of close's code 17.
    this.#cancelPresentationBatch(new VideoError(0, reason));
    this.#emitError({ code: 0, message: reason });
  }

  /**
   * Cancel the collecting presentation batch, rejecting every queued
   * caller with `error`. A batch canceled before its flush posts no native
   * command, and the flush itself never posts after a terminal boundary.
   */
  #cancelPresentationBatch(error: VideoError): void {
    const batch = this.#presentationBatch;
    this.#presentationBatch = null;
    if (batch === null) {
      return;
    }
    for (const caller of batch.callers) {
      caller.reject(error);
    }
  }

  /** The metadata of the open stream, null before the first open settles. */
  get metadata(): VideoMetadata | null {
    return this.#metadata;
  }

  /** The sample index the canvas shows, null before the first draw. */
  get shownIndex(): number | null {
    return this.#shownIndex;
  }

  /** The last refused sample index, for [`retry`](#retry). */
  get lastRefused(): number | null {
    return this.#lastRefused;
  }

  /** Frames the schedule issued after their presentation time. */
  get lateFrames(): number {
    return this.#lateFrames;
  }

  /** Whether cine is running. */
  get playing(): boolean {
    return this.#playing;
  }

  /** The stream's sample count, null before the first open settles. */
  get samples(): number | null {
    return this.#metadata?.samples ?? null;
  }

  onFrame(listener: VideoListener<VideoFrameEvent>): void {
    this.#frameListeners.push(listener);
  }

  onError(listener: VideoListener<VideoErrorEvent>): void {
    this.#errorListeners.push(listener);
  }

  /** Named ring events, drained after each draw, D4's copied bytes. */
  onEvents(listener: VideoListener<readonly VideoNamedEvent[]>): void {
    this.#eventListeners.push(listener);
  }

  /**
   * Open the video and present its first frame on request.
   *
   * The first show is the caller's: an open commits nothing. The Rust open
   * refuses every non-video transfer syntax by name. MPEG-2 is the one video
   * syntax whose answer depends on the module the worker started with: a
   * source whose worker runs the MPEG-2 module decodes it by the Rust
   * session in the worker, a source known to run the plain module refuses
   * an MPEG-2 stream by name before the post, the same named refusal
   * `loadVideo` gives, because the module a running worker loaded cannot
   * be exchanged, and a source whose load could not know the module, an
   * instance or DICOMweb load or a stream load on a module URL with no
   * `mpeg2ModuleUrl` to compare it against, posts and leaves the answer
   * to the worker's own code-3 refusal.
   *
   * # Errors
   *
   * A [`VideoError`] naming the refusal, whose `code` is the route's stable
   * code, or a [`VideoControlRefused`] naming `mpeg2ModuleUrl` for an
   * MPEG-2 stream on a source known to run the plain module. The last
   * visible frame survives every one of them.
   */
  open(input: VideoStream | { readonly instance: VideoBytes }): Promise<void> {
    // The shared normalizer validates the selected input and snapshots its
    // bytes synchronously at issue, before any open intent is stamped. A
    // shape refusal issues no worker request, retires no candidate and
    // never touches the canvas. The refusal is this promise's own named
    // rejection, not a synchronous throw: an invalid open shape settles
    // the caller's promise.
    let normalized: VideoNormalizedInput;
    try {
      normalized = resolveVideoInput(input, "open");
    } catch (cause) {
      const message = cause instanceof Error ? cause.message : "the video input was refused";
      return Promise.reject(new VideoError(0, message));
    }
    // The one module-selection fact a source holds, three-valued. Only a
    // source known to run the plain module refuses an MPEG-2 stream by
    // name before the post, the same named refusal `loadVideo` gives,
    // instead of the module's own code-3 sentence from a worker that
    // cannot decode it. A source whose load could not know the module, an
    // instance or DICOMweb load or a stream load on a module URL with no
    // `mpeg2ModuleUrl` to compare it against, posts and the worker's own
    // code-3 refusal speaks for a plain module there.
    if (
      normalized.kind === "stream"
      && (VIDEO_MPEG2_TRANSFER_SYNTAX_UIDS as readonly string[]).includes(normalized.uid)
      && this.#moduleFact === "plain"
    ) {
      return Promise.reject(
        new VideoControlRefused("mpeg2ModuleUrl", "an MPEG-2 stream needs the built MPEG-2 module's URL"),
      );
    }
    // The public entry funnels into the one symbol-named dispatch body:
    // the closed and failed gates, the id and intent stamping and the
    // post exist once, beside the loader's own path.
    return this[OPEN_NORMALIZED](normalized);
  }

  /**
   * The module-private dispatch of one already-normalized input, named by
   * the module-local {@link OPEN_NORMALIZED} symbol so `loadVideo`'s
   * single pre-transfer snapshot is the one the worker request carries.
   * The public `open` funnels here after its own validation, so the issue
   * and post logic exists once and no second public entry point exists.
   */
  [OPEN_NORMALIZED](normalized: VideoNormalizedInput): Promise<void> {
    if (this.#state === "closed") {
      return Promise.reject(new VideoError(0, "the video source is closed"));
    }
    if (this.#failure !== null) {
      return Promise.reject(this.#terminalRefusal());
    }
    const id = this.#nextId++;
    // The intent is stamped at issue: a candidate may install only while
    // its intent is still the current one, D2.
    const intent = this.#openIntent + 1;
    this.#openIntent = intent;
    // A valid normalized local open retires only the older FETCHING
    // dicomweb entries: the newer logical request wins at issue, before
    // its own post, so a remote fetch can never adopt over it. An invalid
    // local open retires nothing, because it never reaches this line.
    this.#retireFetching(supersededDicomwebFetch());
    return new Promise<void>((resolve, reject) => {
      this.#pending.set(id, {
        kind: "open", identity: intent, frame: 0,
        mpeg2Stream: normalized.kind === "stream"
          && (VIDEO_MPEG2_TRANSFER_SYNTAX_UIDS as readonly string[]).includes(normalized.uid),
        resolve: () => resolve(), reject,
      });
      // The normalized snapshot is private to the request: the caller's
      // own bytes were never retained, and the copy travels with an empty
      // transfer list so nothing is detached. Later caller mutation cannot
      // alter the issued request.
      try {
        this.#post({
          type: "open",
          id,
          intent,
          input: normalized.kind === "stream"
            ? { kind: "stream", uid: normalized.uid, bitsStored: normalized.bitsStored, bytes: normalized.bytes }
            : { kind: "instance", bytes: normalized.bytes },
        });
      } catch {
        // A throwing post cleans only its own entry and settles its own
        // promise once with the static code 0 sentence: no playback error
        // callback, no adoption, and a late reply under this id finds no
        // pending entry, so the next valid retry works unchanged.
        this.#pending.delete(id);
        this.#retireDwellForOpenFailure(intent);
        reject(new VideoError(0, "the video open could not be posted"));
      }
    });
  }

  /**
   * Open one video instance by retrieving it over DICOMweb, the existing
   * source's own remote route.
   *
   * The request's fields are captured and normalized once, synchronously,
   * before anything else: a refused request issues no worker request,
   * retires no candidate and starts no HTTP. A valid request reserves its
   * id and open intent before any HTTP starts, retires only the older
   * FETCHING entries, then retrieves through the existing bounded client
   * at the approved 33554432-byte cap. The receive callback only captures
   * the owned raw body and its response kind, so no refusal of this route
   * ever becomes a client `CommitRefused`: after the retrieval settles the
   * entry is rechecked by its exact identity, phase, liveness and signal,
   * and only then is the body encoded into the owned kind2 envelope and
   * posted to the worker as the same id and intent the reservation made.
   *
   * A retired fetch's losing completion is observed and drops its body
   * refs, never posts and never allocates a fresh intent. Unposted
   * failures, transport and normalization alike, emit no playback error:
   * only a posted open's own native result names the error listeners.
   *
   * # Errors
   *
   * A [`VideoError`] with code 0 for a refused request shape, a closed or
   * failed source or a throwing post. A [`DicomwebError`] for the
   * transport, including the user abort during the fetching phase. An
   * [`OcelliError`] preserved by name from the client's construction and
   * the encoder's own bounds. A posted open's own refusal is the native
   * [`VideoError`] code, never a client wrapper.
   */
  openDicomweb(request: VideoDicomwebRequest): Promise<void> {
    let normalized: VideoNormalizedDicomweb;
    try {
      normalized = normalizeDicomwebRequest(request);
    } catch {
      // Static by contract: a throwing caller getter or proxy is an
      // untrusted source, so even its own VideoError never carries its
      // message, key, UID or URL through this local refusal. The
      // normalizer's own sentences are static already and the transport
      // and encoder classes are never reached here.
      return Promise.reject(new VideoError(0, "the dicomweb request was refused"));
    }
    // The closed and failed gates keep the local open's own code 0
    // policy, and an already aborted signal starts no HTTP and retires
    // nothing: the transport's own cancellation is the refusal.
    if (this.#state === "closed") {
      return Promise.reject(new VideoError(0, "the video source is closed"));
    }
    if (this.#failure !== null) {
      return Promise.reject(this.#terminalRefusal());
    }
    if (normalized.signal?.aborted === true) {
      return Promise.reject(new DicomwebError("Aborted"));
    }
    // The operation-local capture cell and the entry's owned HTTP
    // controller exist before the client, so the bounded client is
    // constructed and validated before any intent is reserved or any
    // older fetch retires: an endpoint or cache refusal is a refused
    // request, not a retirement.
    const cell: VideoDicomwebFetch["cell"] = { bytes: null, kind: null };
    const controller = new AbortController();
    const signal = normalized.signal;
    const unlisten = (): void => {
      if (signal !== undefined) {
        signal.removeEventListener("abort", onUserAbort);
      }
    };
    const onUserAbort = (): void => {
      // The user abort commands the FETCHING phase only: it aborts the
      // owned HTTP, drops the captured refs and settles the entry once
      // with the transport's own cancelled error. It never posts a
      // release, and an abort after the post finds no fetching entry.
      const entry = this.#pending.get(id);
      if (entry === undefined || entry.phase !== "fetching") {
        return;
      }
      this.#pending.delete(id);
      this.#retireDwellForOpenFailure(entry.identity);
      entry.fetch?.dispose();
      entry.reject(new DicomwebError("Aborted"));
    };
    const dispose = (): void => {
      unlisten();
      controller.abort();
      cell.bytes = null;
      cell.kind = null;
    };
    let client: DicomwebClient;
    try {
      client = new DicomwebClient({
        studiesServiceUrl: normalized.studiesServiceUrl,
        wadoUriUrl: normalized.wadoUriUrl,
        fetch: normalized.fetch,
        ...(normalized.cache === undefined ? {} : { cache: normalized.cache }),
        maxResponseBytes: VIDEO_DICOMWEB_BODY_MAX_BYTES,
        receive: (bytes, kind) => {
          // Capture only, then return: no native post and no await runs
          // inside the callback, and it never throws, so the client's own
          // CommitRefused wrapping is never reached and a native refusal
          // stays the native VideoError code.
          cell.bytes = bytes;
          cell.kind = kind;
          return Promise.resolve();
        },
      });
    } catch (cause) {
      return Promise.reject(cause instanceof Error ? cause : new VideoError(0, "the dicomweb client was refused"));
    }
    // The same logical id and intent the reservation makes is the one the
    // native post carries, and the reservation precedes the HTTP.
    const id = this.#nextId++;
    const intent = this.#openIntent + 1;
    this.#openIntent = intent;
    this.#retireFetching(supersededDicomwebFetch());
    const promise = new Promise<void>((resolve, reject) => {
      this.#pending.set(id, {
        kind: "open",
        identity: intent,
        frame: 0,
        phase: "fetching",
        fetch: { controller, cell, unlisten, dispose },
        resolve: () => resolve(),
        reject,
      });
      if (signal !== undefined) {
        signal.addEventListener("abort", onUserAbort, { once: true });
      }
    });
    const retrieval = normalized.representation === "wado-uri"
      ? client.retrieveWadoUri(normalized.studyUid, normalized.seriesUid, normalized.instanceUid, controller.signal)
      : client.retrieveInstance(normalized.studyUid, normalized.seriesUid, normalized.instanceUid, controller.signal);
    void retrieval.then(
      () => {
        this.#onDicomwebFetched(id, intent, normalized);
      },
      (cause: unknown) => {
        this.#onDicomwebFetchFailed(id, intent, cause);
      },
    );
    return promise;
  }

  /**
   * The module-private dispatch of one initial dicomweb load, named by the
   * module-local {@link OPEN_DICOMWEB_STARTUP} symbol so `loadVideo`'s
   * pre-transfer capture is the one every later phase carries. The request
   * is already normalized and the bounded client already constructed and
   * validated by the loader, before the canvas transferred; this method
   * acquires the operation's ownership: it reserves the same logical id
   * and intent the eventual native post carries, before the fallible
   * geometry read or the ready await, and attaches the user abort and the
   * startup cleanup to that reservation immediately.
   *
   * FETCHING ownership includes the pre-ready startup wait. The wait and
   * the retrieval are two owned phases of one entry: the ready
   * continuation rechecks the same entry the abort, a close, a terminal
   * failure or a losing identity retires, so a late ready starts no
   * retrieval and a late body posts no open, and neither allocates a
   * fresh intent. The settled body then flows through the exact
   * {@link #onDicomwebFetched} pipeline the existing source route uses,
   * under the reserved id and intent.
   *
   * # Errors
   *
   * A [`VideoError`] with code 0 for a closed or failed source. A
   * [`DicomwebError`] with `Aborted` for a signal already aborted when
   * ownership is acquired. The transport, encoder, post and native
   * policies are the existing route's own, unchanged.
   */
  [OPEN_DICOMWEB_STARTUP](
    normalized: VideoNormalizedDicomweb,
    client: DicomwebClient,
    cell: VideoDicomwebFetch["cell"],
    startup: VideoStartupWait,
  ): Promise<void> {
    if (this.#state === "closed") {
      return Promise.reject(new VideoError(0, "the video source is closed"));
    }
    if (this.#failure !== null) {
      return Promise.reject(this.#terminalRefusal());
    }
    // The ownership acquisition rechecks the signal: an abort that landed
    // between the loader's own pre-transfer check and this synchronous
    // call is still the transport's own Aborted refusal, before any
    // reservation is stamped.
    if (normalized.signal?.aborted === true) {
      return Promise.reject(new DicomwebError("Aborted"));
    }
    const controller = new AbortController();
    const signal = normalized.signal;
    const unlisten = (): void => {
      if (signal !== undefined) {
        signal.removeEventListener("abort", onUserAbort);
      }
    };
    const onUserAbort = (): void => {
      // The user abort commands the whole FETCHING phase, pre-ready
      // included: it settles the operation once with the transport's own
      // cancelled error, disposes the owned HTTP, the captured refs and
      // the startup wait with it, and posts nothing. An abort after the
      // post finds no fetching entry.
      const entry = this.#pending.get(id);
      if (entry === undefined || entry.phase !== "fetching") {
        return;
      }
      this.#pending.delete(id);
      entry.fetch?.dispose();
      entry.reject(new DicomwebError("Aborted"));
    };
    const dispose = (): void => {
      unlisten();
      controller.abort();
      cell.bytes = null;
      cell.kind = null;
      // The FETCHING ownership includes the pre-ready startup wait: a
      // retired entry never keeps a ready, error or messageerror
      // subscription alive, and never leaves the loader's handshake
      // closures reachable from pending metadata.
      startup.dispose();
    };
    // The same logical id and intent the reservation makes is the one the
    // native post carries, and the reservation precedes the geometry read
    // and the ready wait, so no HTTP has started and no await has run.
    const id = this.#nextId++;
    const intent = this.#openIntent + 1;
    this.#openIntent = intent;
    const promise = new Promise<void>((resolve, reject) => {
      this.#pending.set(id, {
        kind: "open",
        identity: intent,
        frame: 0,
        phase: "fetching",
        fetch: { controller, cell, unlisten, dispose },
        resolve: () => resolve(),
        reject,
      });
      if (signal !== undefined) {
        signal.addEventListener("abort", onUserAbort, { once: true });
      }
    });
    // The ready wait is one of the operation's own losing promises: its
    // continuation is observed here and rechecks the entry, so it can
    // never start a retrieval after the operation was retired.
    void startup.ready.then(
      () => {
        this.#onDicomwebStartupReady(id, intent, normalized, client, controller);
      },
      (cause: unknown) => {
        this.#onDicomwebStartupFailed(id, intent, cause);
      },
    );
    return promise;
  }

  /**
   * The startup wait settled with the module ready. The entry is rechecked
   * by its exact identity, phase and liveness, and the user signal with
   * it: a losing ready is observed here and starts nothing, no retrieval,
   * no post and no fresh intent. A live one starts the bounded retrieval
   * under the entry's own controller, whose settled body flows through
   * the existing fetch-to-post pipeline.
   */
  #onDicomwebStartupReady(
    id: number,
    intent: number,
    normalized: VideoNormalizedDicomweb,
    client: DicomwebClient,
    controller: AbortController,
  ): void {
    const entry = this.#pending.get(id);
    if (
      entry === undefined ||
      entry.kind !== "open" ||
      entry.phase !== "fetching" ||
      entry.identity !== intent ||
      this.#state === "closed" ||
      this.#failure !== null ||
      normalized.signal?.aborted === true
    ) {
      return;
    }
    const retrieval = normalized.representation === "wado-uri"
      ? client.retrieveWadoUri(normalized.studyUid, normalized.seriesUid, normalized.instanceUid, controller.signal)
      : client.retrieveInstance(normalized.studyUid, normalized.seriesUid, normalized.instanceUid, controller.signal);
    void retrieval.then(
      () => {
        this.#onDicomwebFetched(id, intent, normalized);
      },
      (cause: unknown) => {
        this.#onDicomwebFetchFailed(id, intent, cause);
      },
    );
  }

  /**
   * The startup wait settled with a start failure or a worker death. A
   * live fetching entry settles once with the wait's own cause, preserved
   * by name, and its owned fetch state disposes with it. A losing
   * continuation, one whose entry was already retired, is observed here
   * and drops everything.
   */
  #onDicomwebStartupFailed(id: number, intent: number, cause: unknown): void {
    const entry = this.#pending.get(id);
    if (entry === undefined || entry.phase !== "fetching" || entry.identity !== intent) {
      return;
    }
    this.#pending.delete(id);
    entry.fetch?.dispose();
    entry.reject(
      cause instanceof VideoError || cause instanceof OcelliError
        ? cause
        : new VideoError(0, "the video startup failed"),
    );
  }

  /**
   * Show one frame by its exact sample index.
   *
   * A repeated request resolves without a second decode only while it is
   * the accepted presentation on the canvas and no conflicting choice is
   * pending. A return to the visible frame while another seek is
   * outstanding is the latest intent: it is issued, and the older choice
   * retires with its named refusal, so the late frame can never win, D1.
   * While a resize is unresolved the bitmap's acceptance is unknown, D2,
   * so the request is issued and the worker answers it from the held
   * frame and republishes. A request while another show is pending
   * supersedes it: the older promise rejects with code 16 and its frame
   * is dropped by generation, never committed late. A refusal keeps the
   * last visible frame and names itself on the error listeners.
   */
  setFrame(index: number): Promise<void> {
    if (this.#state === "closed") {
      return Promise.reject(
        new VideoError(
          VIDEO_ERROR_CODES.Released,
          "the video was released before this frame arrived",
        ),
      );
    }
    // A dead worker has nothing to post to: refusing by name here is the
    // only way a later call settles, D4. A refused open is not a death.
    if (this.#failure !== null) {
      return Promise.reject(this.#terminalRefusal());
    }
    if (!Number.isInteger(index) || index < 0) {
      return Promise.reject(new VideoError(VIDEO_ERROR_CODES.OutOfRange, "the frame index is outside the stream's sample table"));
    }
    const samples = this.#metadata?.samples ?? null;
    if (samples !== null && index >= samples) {
      return Promise.reject(
        new VideoError(VIDEO_ERROR_CODES.OutOfRange, "the frame index is outside the stream's sample table"),
      );
    }
    // A request for the shown frame answers without a second decode only
    // while it is the accepted presentation on the canvas and no
    // conflicting choice is pending, D1 and D2. A return to the visible
    // frame while another seek is outstanding is the latest intent: it is
    // issued, and the older choice retires with its named refusal, so the
    // late frame can never win. While a resize is unresolved the bitmap's
    // acceptance is unknown, so the request is issued too: the worker
    // answers it from the held frame and republishes.
    if (
      index === this.#shownIndex &&
      index === this.#presentedIndex &&
      this.#geometryPending === null &&
      !this.#showPending()
    ) {
      return Promise.resolve();
    }
    const id = this.#nextId++;
    // The frame choice is stamped with its own issue, D1: the show's own
    // response is current for this choice while no newer frame choice is
    // posted, and a resize never retires it. Actual canvas effects are
    // ordered by the provider's snapshot, not by this issue.
    const frame = this.#issueSeq + 1;
    this.#issueSeq = frame;
    this.#lastFrameIssue = frame;
    return new Promise<void>((resolve, reject) => {
      this.#pending.set(id, { kind: "show", index, identity: this.#epoch, frame, resolve: () => resolve(), reject });
      // The show carries the shell's adopted source epoch beside its id
      // and index, so the worker qualifies it against its own actual
      // accepted epoch before any selection, decode or state change.
      this.#post({ type: "show", id, index, epoch: this.#epoch });
    });
  }

  /** Whether a show is still outstanding for the accepted source. */
  #showPending(): boolean {
    for (const entry of this.#pending.values()) {
      if (entry.kind === "show") {
        return true;
      }
    }
    return false;
  }

  /**
   * Show the last refused frame again.
   *
   * The plan's retry rule: the refusal keeps the last visible frame and a
   * retry reconfigures once.
   */
  retry(): Promise<void> {
    if (this.#lastRefused === null) {
      return Promise.reject(new VideoError(0, "there is no refused frame to retry"));
    }
    const index = this.#lastRefused;
    this.#lastRefused = null;
    return this.setFrame(index);
  }

  /**
   * The observed native presentation, null before the first ready
   * readback.
   *
   * This is an immutable observation of native readback, never an input a
   * caller may use to fill a choice's missing fields: missing fields stay
   * native. It starts null until the ready readback arrives, follows only
   * newer actual accepted readbacks afterwards, and is never reset by a
   * source adoption, a refusal or a scroll. A closed or failed source
   * retains its last observed snapshot as historical state, not as a claim
   * that the worker is live.
   */
  get presentation(): VideoPresentationState | null {
    return this.#presentation;
  }

  /**
   * Set the viewport's window, invert, or both, through one native batch.
   *
   * Every call collects into the frame batch and one animation-frame flush
   * coalesces it to the latest pending window and the latest pending
   * invert, packing at most two commands into one transferred owned
   * buffer. An omitted field keeps the native owner's own value: nothing
   * is filled from a JavaScript copy. Every valid call joining the batch
   * receives the one final native batch result, explicitly not a promise
   * that each intermediate pointer position was painted.
   *
   * # Errors
   *
   * A [`VideoError`] with code 0 for a choice that is empty, carries an
   * unknown key, an incomplete window pair, a nonboolean invert, or a
   * nonnumeric, nonfinite or non-f32-representable number, or whose
   * narrowed width is below 1. Such a choice rejects locally, posts
   * nothing and emits no local error: it never joins or poisons a pending
   * batch. Native policy remains the final authority, and a native count
   * of zero refuses by name with the previous owner preserved.
   */
  setPresentation(choice: VideoPresentationChoice): Promise<VideoPresentationResult> {
    if (this.#state === "closed") {
      return Promise.reject(
        new VideoError(VIDEO_ERROR_CODES.Released, "the video was released before this choice arrived"),
      );
    }
    if (this.#failure !== null) {
      return Promise.reject(this.#terminalRefusal());
    }
    let normalized: NormalizedPresentation;
    try {
      normalized = normalizePresentationChoice(choice);
    } catch (cause) {
      const message = cause instanceof Error ? cause.message : "the presentation choice was refused";
      return Promise.reject(new VideoError(0, message));
    }
    let batch = this.#presentationBatch;
    if (batch === null) {
      batch = { id: this.#nextId++, window: null, invert: null, callers: [] };
      this.#presentationBatch = batch;
    }
    // Coalesce to the latest pending value of each field. An omitted field
    // leaves the batch's pending value, which is null unless an earlier
    // call in the same batch set it, so the native value is what an
    // omitted field retains. Pending data is temporary and never reaches
    // the observed state.
    if (normalized.window !== undefined) {
      batch.window = normalized.window;
    }
    if (normalized.invert !== undefined) {
      batch.invert = normalized.invert;
    }
    this.#schedulePresentationFlush();
    return new Promise<VideoPresentationResult>((resolve, reject) => {
      batch.callers.push({ resolve, reject });
    });
  }

  /** Observe committed RGB at one visible-grid index, before window and clipping. */
  readValue(column: number, row: number): Promise<VideoValue> {
    try {
      const capture = this.#queryCapture();
      const normalized = normalizeVideoQueryPoint({ ...capture.target, column, row });
      return new Promise((resolve, reject) => this.#queueQuery({ kind: "query", queryKind: "point",
        identity: normalized.epoch, frame: normalized.frame, revision: normalized.revision,
        normalized, batch: null, resolve, reject }, capture.available));
    } catch (error) {
      return Promise.reject(error instanceof VideoError ? error : new VideoError(0, "the point query input is unusable"));
    }
  }

  /** Observe raw RGB statistics and geometric area in index-pixel units. */
  regionStatistics(region: VideoRegion): Promise<VideoRegionStatistics> {
    try {
      const capture = this.#queryCapture();
      const normalized = normalizeVideoQueryRegion({ ...capture.target, region });
      return new Promise((resolve, reject) => this.#queueQuery({ kind: "query", queryKind: "region",
        identity: normalized.epoch, frame: normalized.frame, revision: normalized.revision,
        normalized, batch: null, resolve, reject }, capture.available));
    } catch (error) {
      return Promise.reject(error instanceof VideoError ? error : new VideoError(0, "the region query input is unusable"));
    }
  }

  #queryLivenessError(): VideoError | null {
    if (this.#state === "closed") return new VideoError(VIDEO_ERROR_CODES.Released, "the video was released before this observation");
    if (this.#failure !== null || this.#state === "failed") return this.#terminalRefusal();
    return null;
  }

  #queryCapture(): { target: VideoQueryTarget; available: boolean } {
    const error = this.#queryLivenessError();
    if (error !== null) throw error;
    if (!Number.isSafeInteger(this.#nextId) || this.#nextId < FIRST_ID) {
      throw new VideoError(0, "a safe query request id is unavailable");
    }
    // Reserve before inspecting caller getters. Invalid input leaves only an
    // unused global id, never a validated intent or retired observation.
    return { target: { requestId: this.#nextId++, epoch: this.#epoch, frame: this.#presentedIndex ?? 0,
      revision: this.#canvasRevision }, available: this.#metadata !== null &&
        this.#presentedIndex !== null && this.#geometryPending === null };
  }

  #currentQueryError(entry: VideoQueryPending): VideoError | null {
    const error = this.#queryLivenessError();
    if (error !== null) return error;
    if (entry.identity !== this.#epoch || entry.frame !== this.#presentedIndex || entry.revision !== this.#canvasRevision) {
      return new VideoError(VIDEO_ERROR_CODES.Superseded, "the query target is no longer the accepted presentation");
    }
    if (this.#geometryPending !== null || this.#metadata === null) {
      return new VideoError(VIDEO_ERROR_CODES.QueryUnavailable, "the query presentation is not currently available");
    }
    return null;
  }

  #queueQuery(entry: VideoQueryPending, availableAtCall: boolean): void {
    const error = this.#queryLivenessError();
    if (error !== null) { entry.reject(error); return; }
    if (entry.normalized === null) {
      entry.reject(new VideoError(0, "a safe query request id is unavailable")); return;
    }
    if (availableAtCall && (entry.identity !== this.#epoch || entry.frame !== this.#presentedIndex ||
        entry.revision !== this.#canvasRevision)) {
      entry.reject(new VideoError(VIDEO_ERROR_CODES.Superseded, "the query target changed while its input was captured")); return;
    }
    const id = entry.normalized.requestId;
    if (id < this.#latestQueryIntent[entry.queryKind]) {
      entry.reject(new VideoError(VIDEO_ERROR_CODES.Superseded, "a newer query of this kind was issued during input capture")); return;
    }
    this.#latestQueryIntent[entry.queryKind] = id;
    // Normalization precedes retirement. No malformed caller shape can poison
    // an older valid observation. Valid unavailable intent still retires its
    // own kind, so its delayed predecessor cannot become current later.
    for (const [id, previous] of this.#pending) {
      if (previous.kind === "query" && previous.queryKind === entry.queryKind) {
        this.#pending.delete(id);
        previous.reject(new VideoError(VIDEO_ERROR_CODES.Superseded, "a newer query of this kind was issued"));
      }
    }
    if (!availableAtCall || this.#metadata === null || this.#presentedIndex === null || this.#geometryPending !== null) {
      entry.reject(new VideoError(VIDEO_ERROR_CODES.QueryUnavailable, "the query presentation is not currently available")); return;
    }
    this.#pending.set(id, entry);
    this.#schedulePresentationFlush();
  }

  #rejectQueryBatch(batch: VideoQueryBatch, error: VideoError): void {
    for (const [id, entry] of this.#pending) {
      if (entry.kind !== "query" || entry.batch !== batch) continue;
      this.#pending.delete(id);
      entry.reject(this.#currentQueryError(entry) ?? error);
    }
  }

  #retireStaleQueries(): void {
    for (const [id, entry] of this.#pending) {
      if (entry.kind !== "query") continue;
      const error = this.#currentQueryError(entry);
      if (error === null) continue;
      this.#pending.delete(id); entry.reject(error);
    }
  }

  #flushQueries(): void {
    const rows: { id: number; entry: VideoQueryPending; normalized: NormalizedVideoQuery }[] = [];
    for (const [id, entry] of this.#pending) {
      if (entry.kind !== "query" || entry.normalized === null) continue;
      const error = this.#currentQueryError(entry);
      if (error !== null) { this.#pending.delete(id); entry.reject(error); continue; }
      rows.push({ id, entry, normalized: entry.normalized });
    }
    const first = rows[0];
    if (first === undefined) return;
    let batch: VideoQueryBatch | null = null;
    try {
      const expected: VideoQueryExpectedRow[] = [];
      for (const { id, normalized } of rows) {
        expected.push(Object.freeze<VideoQueryExpectedRow>(normalized.kind === "point"
          ? { kind: 1, requestId: id, column: normalized.column, row: normalized.row }
          : { kind: 2, requestId: id }));
      }
      batch = Object.freeze({ id: first.id, expected: Object.freeze({ epoch: first.normalized.epoch,
        frame: first.normalized.frame, revision: first.normalized.revision, rows: Object.freeze(expected) }) });
      const commands = packVideoQueryPacket(rows.map(row => row.normalized));
      for (const row of rows) { row.entry.normalized = null; row.entry.batch = batch; }
      this.#postTransferred({ type: "query", id: batch.id, commands }, [commands]);
    } catch {
      const error = new VideoError(0, "the query batch could not be posted");
      if (batch !== null) this.#rejectQueryBatch(batch, error);
      else for (const row of rows) { this.#pending.delete(row.id); row.entry.reject(error); }
    }
  }

  #onQuerySettled(response: Extract<VideoWorkerResponse, { type: "querySettled" }>): void {
    let batch: VideoQueryBatch | null = null;
    for (const entry of this.#pending.values()) {
      if (entry.kind === "query" && entry.batch?.id === response.id) { batch = entry.batch; break; }
    }
    // A surviving row retains the ORIGINAL batch's scalar correlations even
    // when the outer id's row was superseded. Fully retired batches have no owner.
    if (batch === null) return;
    try {
      if (!Number.isInteger(response.code) || response.code < 0 || response.code > VIDEO_ERROR_CODES.QueryAllocation ||
          (response.code !== 0 && response.readback !== null)) throw new VideoError(0, "the query reply is malformed");
      if (response.code !== 0) throw new VideoError(response.code, "the video query was refused");
      if (!(response.readback instanceof ArrayBuffer)) throw new VideoError(0, "the query readback is unavailable");
      const decoded = decodeVideoQueryReadback(response.readback, batch.expected);
      if (decoded.globalCode !== 0) throw new VideoError(decoded.globalCode, "the native video query was refused");
      for (const record of decoded.records) {
        const entry = this.#pending.get(record.requestId);
        if (entry === undefined || entry.kind !== "query" || entry.batch !== batch) continue;
        this.#pending.delete(record.requestId);
        const error = this.#currentQueryError(entry);
        if (error !== null) { entry.reject(error); continue; }
        if (!record.ok) { entry.reject(new VideoError(record.code, "the native video observation was refused")); continue; }
        if (entry.queryKind === "point" && record.kind === 1) {
          entry.resolve(Object.freeze<VideoValue>({ index: entry.frame, column: record.column, row: record.row,
            unit: "RGB", rgb: record.rgb }));
        } else if (entry.queryKind === "region" && record.kind === 2) {
          entry.resolve(Object.freeze<VideoRegionStatistics>({ index: entry.frame, unit: "RGB", count: record.count,
            areaPx2: record.area, paddingExcluded: 0, r: record.r, g: record.g, b: record.b }));
        } else entry.reject(new VideoError(0, "the query result kind is malformed"));
      }
    } catch (error) {
      this.#rejectQueryBatch(batch, error instanceof VideoError ? error : new VideoError(0, "the query readback is malformed"));
    }
  }

  /** Schedule one animation-frame flush for presentation and query intents. */
  #schedulePresentationFlush(): void {
    if (this.#flushScheduled) {
      return;
    }
    this.#flushScheduled = true;
    const flush = (): void => {
      this.#flushScheduled = false;
      this.#flushPresentation();
      this.#flushQueries();
    };
    // The browser host flushes on the animation frame the plan names. A
    // host without the callback, the unit realm, flushes on the next task
    // so the same one-batch-per-flush contract is observable there.
    if (typeof requestAnimationFrame === "function") {
      requestAnimationFrame(flush);
    } else {
      setTimeout(flush, 0);
    }
  }

  /**
   * Flush the collecting batch as one private presentation request.
   *
   * A terminal boundary reached before this run cancels the batch: the
   * queued callers were already rejected by name and no command is posted.
   * The batch's shared request id and the source epoch adopted at flush
   * ride the request, the epoch for publication qualification only.
   *
   * Preparation and post run inside one exception boundary, D1 of the
   * repair pass: a synchronous throw from packing, allocation or the
   * worker's postMessage settles every joined caller with a named code 0
   * once instead of escaping the flush callback or stranding the batch.
   */
  #flushPresentation(): void {
    const batch = this.#presentationBatch;
    this.#presentationBatch = null;
    if (batch === null) {
      return;
    }
    if (this.#state === "closed" || this.#failure !== null) {
      return;
    }
    // The batch was detached above, so a failure here cannot poison a
    // later batch: it can only abandon this one's own callers and its own
    // pending entry.
    const epoch = this.#epoch;
    const revision = this.#canvasRevision;
    let inserted = false;
    try {
      const commands: PackedCommand[] = [];
      if (batch.window !== null) {
        commands.push({
          kind: "SetWindow",
          centre: batch.window.centre,
          width: batch.window.width,
          function: "linear",
        });
      }
      if (batch.invert !== null) {
        commands.push({ kind: "SetInvert", invert: batch.invert ? "inverse" : "identity" });
      }
      if (commands.length === 0) {
        // Unreachable by construction: a batch exists only after a valid
        // call with at least one normalized field joined it. A caller is
        // never left waiting on nothing.
        const error = new VideoError(0, "the presentation batch carried no command");
        for (const caller of batch.callers) {
          caller.reject(error);
        }
        return;
      }
      // One transferred owned buffer per flush, at most two packed commands
      // in it. The copy is exact-length and ordinary memory, so the transfer
      // list detaches only this batch's own bytes.
      const buffer = packCommands(VIDEO_SESSION_VIEWPORT, commands).slice().buffer as ArrayBuffer;
      this.#pending.set(batch.id, {
        kind: "presentation",
        identity: this.#epoch,
        frame: 0,
        resolve: (result) => {
          if (result === undefined) {
            return;
          }
          for (const caller of batch.callers) {
            caller.resolve(result);
          }
        },
        reject: (error) => {
          for (const caller of batch.callers) {
            caller.reject(error);
          }
        },
      });
      inserted = true;
      this.#postTransferred(
        { type: "presentation", id: batch.id, epoch: this.#epoch, commands: buffer },
        [buffer],
      );
    } catch (cause) {
      // The failed flush owns only its own operation: remove its pending
      // entry when it was inserted, so no reply can settle an abandoned
      // batch, and settle every joined caller once. No unrelated pending
      // request is touched, and the last observed native presentation and
      // canvas state are preserved: a transport failure cancels
      // observation, it never proves a rollback of already-issued work
      // and it is not a refusal of the choice.
      if (inserted) {
        this.#pending.delete(batch.id);
      }
      if (epoch === this.#epoch && revision === this.#canvasRevision) {
        this.#retireInitialDwell();
      }
      const message = cause instanceof Error
        ? `the presentation batch could not be posted: ${cause.message}`
        : "the presentation batch could not be posted";
      const error = new VideoError(0, message);
      for (const caller of batch.callers) {
        caller.reject(error);
      }
    }
  }

  /**
   * Play the stream's own presentation times.
   *
   * Each next sample is issued when its own presentation time arrives, read
   * from the metadata's `pts` in the stream's timescale and scaled by the
   * playback rate. A show that settles late never skips a frame silently:
   * the schedule waits for it and counts it late. Worker service stays
   * inside the next presentation interval. If that next deadline has
   * already passed, playback resumes there without skipping a sample.
   */
  play(): void {
    if (this.#state !== "ready" || this.#playing || this.#metadata === null) {
      return;
    }
    this.#runId += 1;
    const samples = this.#metadata.samples;
    const [from, to] = this.#playRange(samples);
    if (to < from) {
      return;
    }
    const start = this.#shownIndex === null || this.#shownIndex < from || this.#shownIndex > to
      ? from
      : this.#shownIndex;
    const dwellAnchor = this.#consumeFirstDwell(start, to);
    this.#cycleOffset = 0;
    this.#playing = true;
    void this.#run(dwellAnchor === null ? start : start + 1, dwellAnchor);
  }

  #visibleCanvasDocument(): Document | null {
    try {
      const canvas = this.#mountedCanvas;
      const document = canvas?.ownerDocument;
      if (!canvas?.isConnected || document?.visibilityState !== "visible"
          || typeof canvas.checkVisibility !== "function") {
        return null;
      }
      return canvas.checkVisibility({
        opacityProperty: true,
        visibilityProperty: true,
        contentVisibilityAuto: true,
      }) === true ? document : null;
    } catch {
      return null;
    }
  }

  #retireInitialDwell = (): void => {
    const dwell = this.#initialDwell;
    this.#initialDwell = null;
    dwell?.document.removeEventListener("visibilitychange", this.#retireInitialDwell);
  };

  #retireDwellForOpenFailure(intent: number): void {
    if (intent === this.#openIntent) {
      this.#retireInitialDwell();
    }
  }

  /** The advancing worker revision certifies a new bitmap at this clock boundary. */
  #rememberInitialDwell(index: number): void {
    if (this.#geometryPending !== null) {
      return;
    }
    const document = this.#visibleCanvasDocument();
    if (document === null) {
      return;
    }
    this.#initialDwell = {
      epoch: this.#epoch, index, revision: this.#canvasRevision, document, observedAt: nowMs(),
    };
    document.addEventListener("visibilitychange", this.#retireInitialDwell);
  }

  /** Retire the one first-play opportunity even when the old schedule must start. */
  #consumeFirstDwell(start: number, end: number): VideoScheduleAnchor | null {
    this.#firstDwellAvailable = false;
    const dwell = this.#initialDwell;
    if (dwell === null) {
      return null;
    }
    const at = nowMs();
    this.#retireInitialDwell();
    if (
      start >= end || dwell.index !== start ||
      this.#shownIndex !== start || this.#presentedIndex !== start ||
      dwell.epoch !== this.#epoch || dwell.revision !== this.#canvasRevision ||
      this.#geometryPending !== null || this.#presentationBatch !== null
    ) {
      return null;
    }
    for (const entry of this.#pending.values()) {
      if (entry.kind !== "query") {
        return null;
      }
    }
    if (this.#visibleCanvasDocument() !== dwell.document) {
      return null;
    }
    const timescale = this.#metadata?.timescale;
    const pts = this.#metadata?.pts;
    const seed = pts?.[start];
    const next = pts?.[start + 1];
    if (timescale === null || timescale === undefined || timescale <= 0 || seed === undefined || next === undefined) {
      return null;
    }
    const gap = ((next - seed) / timescale / this.#rate) * 1000;
    const credit = Math.min(at - dwell.observedAt, gap);
    return Number.isFinite(gap) && Number.isFinite(credit) && credit > 0
      ? { anchorWall: at - credit, anchorPts: seed }
      : null;
  }

  /** Stop cine. The shown frame stays. */
  pause(): void {
    this.#playing = false;
    if (this.#timer !== null) {
      clearTimeout(this.#timer);
      this.#timer = null;
    }
    this.#schedule = null;
  }

  /**
   * Set the playback rate, a positive finite multiple of the stream's own
   * timing.
   *
   * # Errors
   *
   * A [`VideoControlRefusal`] naming `rate` for zero, negative, non-finite
   * or non-numeric values. A running schedule re-anchors on the spot.
   */
  setPlaybackRate(rate: number): void {
    if (typeof rate !== "number" || !Number.isFinite(rate) || rate <= 0) {
      throw new VideoControlRefused("rate", "the playback rate is not a positive finite number");
    }
    this.#retireInitialDwell();
    const wasPlaying = this.#playing;
    if (wasPlaying) {
      this.pause();
    }
    this.#rate = rate;
    if (wasPlaying) {
      this.play();
    }
  }

  /** The playback rate, 1 until set. */
  get playbackRate(): number {
    return this.#rate;
  }

  /**
   * Whether cine wraps at the end of the frame range.
   *
   * When false, play stops at the range's last frame. When true it wraps to
   * the range's first frame.
   */
  get loop(): boolean {
    return this.#loop;
  }

  setLoop(loop: boolean): void {
    this.#loop = loop;
  }

  /**
   * The inclusive playback range, `null` for the whole table.
   *
   * # Errors
   *
   * A [`VideoControlRefused`] naming `range` for a range outside the sample
   * table, a reversed one, or non-integers. A running schedule adopts it.
   */
  setFrameRange(range: readonly [number, number] | null): void {
    if (range === null) {
      this.#retireInitialDwell();
      this.#range = null;
      return;
    }
    const [from, to] = range;
    const samples = this.#metadata?.samples ?? null;
    if (
      !Number.isInteger(from) ||
      !Number.isInteger(to) ||
      from < 0 ||
      (samples !== null && to > samples - 1) ||
      to < from
    ) {
      throw new VideoControlRefused("range", "the frame range is not an ordered pair inside the sample table");
    }
    this.#retireInitialDwell();
    this.#range = [from, to];
  }

  /** The frame range, null for the whole table. */
  get frameRange(): readonly [number, number] | null {
    return this.#range;
  }

  /**
   * Resize the bound canvas. The signature stays void, D2: the private
   * acknowledgement carries the source epoch and the presentation intent
   * this resize was issued under, and its result qualifies the accepted
   * presentation claim through the response path.
   */
  resize(cssWidth: number, cssHeight: number, dpr: number): void {
    if (this.#state === "closed") {
      throw new VideoControlRefused("state", "the video source is closed");
    }
    if (this.#failure !== null) {
      throw new VideoControlRefused("state", this.#failure);
    }
    const geometry = this.#issueSeq + 1;
    this.#issueSeq = geometry;
    this.#lastGeometryIssue = geometry;
    // While this resize is unresolved the bitmap's acceptance is unknown,
    // D2, so the duplicate fast path cannot assume the old claim. The
    // resize stamps only its own geometry identity, D1: it selects no
    // sample and never retires a pending current-source frame choice.
    this.#geometryPending = geometry;
    this.#post({ type: "resize", cssWidth, cssHeight, dpr, epoch: this.#epoch, geometry });
  }

  /** The refusal a failed source answers every later operation with, D4. */
  #terminalRefusal(): VideoError {
    return new VideoError(0, this.#failure ?? "the video worker failed");
  }

  /**
   * Retire every FETCHING dicomweb entry with `error`: remove it, dispose
   * its owned fetch and settle its promise once. A POSTED entry, a show
   * and a presentation batch are never touched here, because their
   * outcomes are the native route's own.
   */
  #retireFetching(error: VideoError): void {
    for (const [id, entry] of this.#pending) {
      if (entry.kind !== "open" || entry.phase !== "fetching") {
        continue;
      }
      this.#pending.delete(id);
      entry.fetch?.dispose();
      entry.reject(error);
    }
  }

  /**
   * One retrieval settled with a body. The entry is rechecked by its exact
   * identity, phase and liveness, and the user signal is rechecked with
   * it: any losing completion drops the captured refs and returns without
   * posting, without allocating a fresh intent and without reviving the
   * entry it belonged to.
   */
  #onDicomwebFetched(id: number, intent: number, normalized: VideoNormalizedDicomweb): void {
    const entry = this.#pending.get(id);
    if (
      entry === undefined ||
      entry.kind !== "open" ||
      entry.phase !== "fetching" ||
      entry.identity !== intent ||
      this.#state === "closed" ||
      this.#failure !== null ||
      normalized.signal?.aborted === true
    ) {
      return;
    }
    const fetch = entry.fetch;
    const bytes = fetch?.cell.bytes ?? null;
    const kind = fetch?.cell.kind ?? null;
    if (fetch === undefined || bytes === null || kind === null) {
      // An unposted preparation failure owns the same cleanup as any other
      // refusal: the user listener is removed, the owned HTTP is aborted
      // and the captured refs drop before the entry is deleted. An
      // uncaptured body is unreachable through the real bounded client,
      // whose receive callback captured it before the retrieval settled,
      // and the refusal is named rather than posting nothing.
      this.#retireDwellForOpenFailure(intent);
      if (fetch !== undefined) {
        fetch.dispose();
      }
      this.#pending.delete(id);
      entry.reject(new VideoError(0, "the dicomweb response body was not captured"));
      return;
    }
    let envelope: ArrayBuffer;
    try {
      envelope = encodeVideoDicomwebEnvelope(bytes, kind, {
        studyUid: normalized.studyUid,
        seriesUid: normalized.seriesUid,
        instanceUid: normalized.instanceUid,
      });
    } catch (cause) {
      // The encoder's own OcelliError is preserved by name, never wrapped
      // into a refusal code that is not its own, and the unposted
      // preparation failure disposes the owned fetch before the entry
      // leaves.
      const refusal = cause instanceof OcelliError
        ? cause
        : new VideoError(0, "the dicomweb response could not be encoded");
      this.#retireDwellForOpenFailure(intent);
      fetch.dispose();
      this.#pending.delete(id);
      entry.reject(refusal);
      return;
    }
    // The fetch-to-post transition releases the fetching ownership before
    // the post: the user listener is removed, so an abort after the post
    // never relabels the native outcome, the captured raw body refs leave
    // the cell, and the entry detaches its fetch state entirely, so no
    // raw HTTP body stays reachable from POSTED pending metadata. The
    // owned controller aborts after its own retrieval has settled, which
    // cancels nothing and posts no release: the envelope is the one body
    // owner from here on.
    fetch.dispose();
    delete entry.fetch;
    entry.phase = "posted";
    try {
      this.#post({ type: "open", id, intent, input: { kind: "dicomweb", bytes: envelope } });
    } catch {
      // A throwing post cleans only its own entry at code 0 with a static
      // sentence and preserves every other entry, so a later valid request
      // works unchanged.
      this.#pending.delete(id);
      this.#retireDwellForOpenFailure(intent);
      entry.reject(new VideoError(0, "the dicomweb open could not be posted"));
    }
  }

  /**
   * One retrieval settled with a transport refusal. A live fetching entry
   * is settled once with the client's own error, preserved by name, and
   * an unposted transport failure emits no playback error. A losing
   * completion, one whose entry was already retired, aborted, closed or
   * dead, is observed here and drops everything.
   */
  #onDicomwebFetchFailed(id: number, intent: number, cause: unknown): void {
    const entry = this.#pending.get(id);
    if (entry === undefined || entry.phase !== "fetching" || entry.identity !== intent) {
      return;
    }
    this.#pending.delete(id);
    this.#retireDwellForOpenFailure(intent);
    entry.fetch?.dispose();
    entry.reject(cause instanceof OcelliError ? cause : new VideoError(0, "the dicomweb request failed"));
  }

  /**
   * Close the source: stop cine, close the decoder, and terminate the
   * worker. The canvas keeps its last frame, because the element's control
   * was transferred and the worker drew it last.
   */
  close(): void {
    this.pause();
    this.#retireInitialDwell();
    this.#mountedCanvas = null;
    if (this.#state === "closed") {
      return;
    }
    this.#state = "closed";
    try {
      this.#post({ type: "release" });
    } catch {
      // A dead worker cannot receive the release; the terminate below is
      // the outcome that matters.
    }
    for (const entry of this.#pending.values()) {
      // A FETCHING dicomweb entry aborts its owned HTTP with the close, so
      // its own late completion can never post after the boundary, D4.
      entry.fetch?.dispose();
      entry.reject(new VideoError(VIDEO_ERROR_CODES.Released, "the video was released before this frame arrived"));
    }
    this.#pending.clear();
    // The batch queued for its flush cancels with code 17 before any
    // command is posted, and the flush never posts after the boundary.
    this.#cancelPresentationBatch(
      new VideoError(VIDEO_ERROR_CODES.Released, "the video was released before this choice arrived"),
    );
    if (this.#ownsWorker) {
      this.#worker.terminate();
    }
  }

  #playRange(samples: number): readonly [number, number] {
    if (this.#range === null) {
      return [0, samples - 1];
    }
    return this.#range;
  }

  #ptsOf(index: number): number {
    return this.#metadata?.pts[index] ?? 0;
  }

  /** The presentation time `index` carries, plus time already wrapped. */
  #adjustedPts(index: number): number {
    return this.#ptsOf(index) + this.#cycleOffset;
  }

  /**
   * The schedule loop. It reads the frame range fresh every step, so a
   * range set while a timer or a show is pending is adopted by the next
   * request, D6.
   */
  async #run(start: number, dwellAnchor: VideoScheduleAnchor | null): Promise<void> {
    const run = this.#runId;
    const retired = (): boolean => run !== this.#runId;
    let index = start;
    let previousCompletion: number | null = null;
    // Accumulate the stream's own deadlines. Worker service consumes the
    // interval before the next deadline instead of adding another interval.
    this.#schedule = dwellAnchor ?? { anchorWall: nowMs(), anchorPts: this.#ptsOf(index) };
    while (this.#playing && this.#metadata !== null) {
      // The range is read fresh every step, D6: a range set while a timer
      // or a show is pending is adopted by the next request, and a range
      // that moved off the pending index re-anchors the schedule instead
      // of presenting outside itself. A cleared range plays the table.
      const [from, to] = this.#playRange(this.#metadata.samples);
      if (index < from) {
        index = from;
        this.#schedule = { anchorWall: nowMs(), anchorPts: this.#adjustedPts(index) };
      } else if (index > to) {
        if (this.#loop) {
          // A wrap advances one full sequence period, so the first frame's
          // next presentation is one frame duration after the last draw,
          // the same cadence the stream's own times give every other step.
          this.#cycleOffset += this.#sequencePeriodPts(from, to);
          index = from;
          continue;
        }
        this.#playing = false;
        this.#schedule = null;
        return;
      }
      const { anchorWall, anchorPts } = this.#schedule;
      let due = this.#dueAt(anchorWall, anchorPts, index);
      if (previousCompletion !== null && due < previousCompletion) {
        // An overrun retires the old backlog. Resume at the next actual
        // sample now, then continue its own PTS intervals from this point.
        // Revalidate range and wrap first so the anchor names that sample.
        due = previousCompletion;
        this.#schedule = { anchorWall: due, anchorPts: this.#adjustedPts(index) };
      }
      const delay = due - nowMs();
      if (delay > 0) {
        await this.#wait(delay);
        if (!this.#playing || retired()) {
          return;
        }
        // The range is re-read after the wait, D6: a change while the
        // timer ran re-anchors the next request instead of issuing the
        // stale index. The loop's own top revalidates; the recomputed
        // delay is now past due, so this costs no second wait.
        continue;
      }
      let settled: Promise<void>;
      try {
        settled = this.setFrame(index);
      } catch (error) {
        // A control refusal inside the schedule is a closed source; any
        // other shape is a programming error the caller sees.
        if (error instanceof VideoError && error.code === 0) {
          return;
        }
        throw error;
      }
      try {
        await settled;
      } catch (error) {
        if (!this.#playing || retired()) {
          return;
        }
        if (error instanceof VideoError) {
          if (error.code === VIDEO_ERROR_CODES.Superseded) {
            // The schedule's own show was superseded, which only a caller's
            // seek does while cine runs, because the schedule issues one
            // show at a time. The seek takes over: cine stops rather than
            // fighting the user's frame.
            this.#playing = false;
            this.#schedule = null;
            return;
          }
          // Any other refusal stops cine and has already been named to the
          // error listeners by the show's own path.
          this.#playing = false;
          this.#schedule = null;
          return;
        }
        throw error;
      }
      // A historical success still settles its own show, but pause or a
      // replacement run owns the current scheduling state from then on.
      if (!this.#playing || retired()) {
        return;
      }
      // Lateness is measured against the time the frame was due when it was
      // issued, so a slow decode counts and a fast one never does.
      const completedAt = nowMs();
      if (completedAt > due + LATE_GUARD_MS) {
        this.#lateFrames += 1;
      }
      previousCompletion = completedAt;
      index += 1;
    }
    this.#playing = false;
    this.#schedule = null;
  }

  /** The wall clock `index` is due at, from an anchor. */
  #dueAt(anchorWall: number, anchorPts: number, index: number): number {
    const timescale = this.#metadata?.timescale ?? null;
    if (timescale === null || timescale <= 0) {
      // No stream timing: present as fast as the decoder settles.
      return nowMs();
    }
    const elapsedPts = (this.#ptsOf(index) + this.#cycleOffset - anchorPts) / timescale;
    return anchorWall + (elapsedPts / this.#rate) * 1000;
  }

  /**
   * The presentation-time span of one loop cycle, in timescale units: the
   * range's own span plus one frame duration, the last step's own delta
   * when the range has one, and the stream's average delta otherwise.
   */
  #sequencePeriodPts(from: number, to: number): number {
    const pts = this.#metadata?.pts ?? [];
    if (to > from && pts[to] !== undefined && pts[to - 1] !== undefined) {
      return (pts[to] as number) - (pts[from] as number) + ((pts[to] as number) - (pts[to - 1] as number));
    }
    const samples = this.#metadata?.samples ?? 0;
    if (samples > 1 && pts[samples - 1] !== undefined) {
      return ((pts[samples - 1] as number) - (pts[0] as number)) / (samples - 1);
    }
    return 0;
  }

  #wait(ms: number): Promise<void> {
    return new Promise((resolve) => {
      this.#timer = setTimeout(resolve, ms);
    });
  }

  #post(request: VideoWorkerCommand): void {
    this.#worker.postMessage(request, []);
  }

  /**
   * Post one request whose owned buffer transfers. Only the presentation
   * and query batches travel this way, with one owned buffer per batch.
   */
  #postTransferred(request: VideoWorkerCommand, transfer: ArrayBuffer[]): void {
    this.#worker.postMessage(request, transfer);
  }

  #receive(response: VideoWorkerResponse): void {
    // Terminal monotonicity for the two startup statuses, D2 of the second
    // repair pass: a ready or a start failure delivered at or after close
    // or terminal failure is ignored entirely, before any state or
    // snapshot mutation. The closed and failed state the public entries
    // gate on stays monotone, so no setter queues or posts after the
    // boundary and no late status can overwrite the historical snapshot
    // or emit after the boundary. This guard owns the two startup
    // statuses only: ordinary live open, show, resize and presentation
    // handling below is unchanged, and late operation replies keep their
    // own existing qualification and settlement paths.
    if (
      (response.type === "ready" || response.type === "startFailed") &&
      (this.#state === "closed" || this.#failure !== null)
    ) {
      return;
    }
    if (response.type === "ready") {
      this.#state = "ready";
      // The ready readback is the observed state's first actual value, the
      // 96-byte native block's own pair and explicit invert. A malformed
      // or absent readback leaves the getter null: no TypeScript default
      // stands in for it. A ready is not an accepted readback, so an old
      // or repeated ready can never replace an observation the shell
      // already adopted from a newer actual acceptance through the fence.
      if (this.#presentationFence === 0 && response.presentation !== undefined) {
        this.#presentation = frozenPresentation(response.presentation);
      }
      return;
    }
    if (response.type === "startFailed") {
      this.#state = "failed";
      this.#retireInitialDwell();
      this.#mountedCanvas = null;
      this.#retireStaleQueries();
      this.#emitError({ code: 0, message: response.error });
      return;
    }
    // The private presentation acknowledgement is not request
    // correlated: it qualifies the claim by its own identity, D2.
    if (response.type === "presented") {
      this.#onPresented(response);
      return;
    }
    if (response.type === "querySettled") {
      this.#onQuerySettled(response);
      return;
    }
    const entry = this.#pending.get(response.id);
    if (entry === undefined || entry.kind === "query") {
      // A duplicate response after its pending request settled is ignored:
      // the original reply already delivered its own accepted result once.
      return;
    }
    this.#pending.delete(response.id);
    if (response.type === "presentationSettled") {
      this.#onPresentationSettled(entry, response);
      return;
    }
    if (response.type === "opened") {
      // The reply's intent must be the one the request was issued under:
      // a mismatched reply is not this operation's outcome and is never
      // adopted. It still settles by name, because every promise owes its
      // own settlement.
      if (response.intent !== entry.identity) {
        this.#retireDwellForOpenFailure(entry.identity);
        const mismatched = new VideoError(
          0,
          "the opened reply's intent is not the one the request was issued under",
        );
        entry.reject(mismatched);
        this.#emitError({ code: mismatched.code, message: mismatched.message });
        return;
      }
      if (response.ok && response.epoch !== undefined && response.metadata !== undefined) {
        // Adoption is ordered by the shell's own issued open intents,
        // never by the native epoch, which is an opaque equality identity.
        // An accepted result whose intent is older than the last adopted
        // one settles its own promise successfully and changes nothing: a
        // newer logical request's mere existence never suppresses an
        // actual acceptance, and a still-pending newer candidate remains
        // the native transaction's own supersession concern.
        if (response.intent > this.#lastAdoptedIntent) {
          // The replacement retires the previous source's playback and
          // index-dependent state, D3's range among them: the new source's
          // own sample table is the range, and an inherited one can be
          // invalid for it. The shown-index and accepted-presentation
          // claims are cleared until the new source's own frame is actually
          // shown and published, D2. A previous image may remain visible,
          // but it is the previous image: it can never satisfy a same-index
          // request for the new source. The adopted epoch is the accepted
          // source's actual native stack epoch, never an increment on
          // arrival. The issue sequence stays monotonic across the
          // replacement: it allocates frame and geometry identities, so
          // resetting it would let an old acknowledgement reuse the new
          // source's geometry id and clear a newer pending resize. Only
          // the current associations are cleared, never the allocator.
          this.pause();
          this.#shownIndex = null;
          this.#presentedIndex = null;
          this.#geometryPending = null;
          this.#lastFrameIssue = 0;
          this.#lastGeometryIssue = 0;
          this.#lastRefused = null;
          this.#lateFrames = 0;
          this.#range = null;
          this.#metadata = readMetadata(response.metadata);
          this.#epoch = response.epoch;
          this.#lastAdoptedIntent = response.intent;
          // The adoption clears the previous source's current
          // associations: the shown and presented claims, the pending
          // geometry, the frame and geometry issues, the refusal, the
          // late-frame count and the range. The issue sequence stays
          // monotonic, so frame and geometry identities are never reused
          // by an older acknowledgement. The producer's causal revision
          // is a worker-lifetime high-water and is kept, never reset
          // here. Old replies are kept from claiming the new source by
          // the source, frame and geometry qualifications, not by any
          // floor this adoption advances.
          this.#invalidatePresentationTo(0);
          this.#firstDwellAvailable = entry.mpeg2Stream === true && this.#mountedCanvas !== null;
          // The source is ready when its own open has settled, whether or
          // not a start banner preceded it.
          this.#state = "ready";
        }
        entry.resolve();
      } else {
        // A refusal always rejects its own promise with its own refusal
        // and preserves the last accepted source, its metadata, its
        // displayed bitmap and its recoverability: a refused newer
        // attempt never unseats an actual acceptance, and a refusal
        // before the initial acceptance still closes and cleans up the
        // loader-owned worker and canvas under the existing load-failure
        // policy in `loadVideo`.
        this.#retireDwellForOpenFailure(entry.identity);
        if (this.#metadata === null) {
          this.#state = "failed";
        }
        const code = response.code ?? 0;
        const message = response.error ?? "the video was refused";
        entry.reject(new VideoError(code, message));
        this.#emitError({ code, message });
      }
      return;
    }
    if (response.type === "shown") {
      // A show's response may affect the presentation claim and emit
      // callbacks only for the current accepted source at the frame
      // choice it was issued under, D1 and S1. Geometry is a different
      // identity: a resize never makes this response obsolete. An
      // obsolete response settles its own request by its own outcome and
      // nothing else: the fixed provider's replacement refuses
      // outstanding shows by name, so this is the belt to that
      // suspenders, and a refusal stays a refusal.
      const current =
        entry.identity === this.#epoch && entry.frame === this.#lastFrameIssue;
      if (!current) {
        if (response.ok) {
          entry.resolve();
        } else {
          const code = response.code ?? 0;
          const message = response.error ?? "the frame was refused";
          entry.reject(new VideoError(code, message));
        }
        return;
      }
      const previousRevision = this.#canvasRevision;
      this.#acceptCanvas(response);
      if (response.ok) {
        this.#shownIndex = response.index;
        this.#lastRefused = null;
        if (this.#firstDwellAvailable && response.index === entry.index
            && response.presentedIndex === response.index && response.canvasRevision > previousRevision) {
          this.#rememberInitialDwell(response.index);
        }
        // Settlement first, D5: the frame and ring listeners after this
        // point cannot strand a promise that is already resolved.
        entry.resolve();
        if (response.events !== null) {
          this.#emitEvents(response.events);
        }
        for (const listener of this.#frameListeners) {
          this.#deliver(() => listener({ index: response.index }));
        }
      } else {
        if (response.canvasRevision >= previousRevision) {
          this.#retireInitialDwell();
        }
        this.#lastRefused = response.index;
        const code = response.code ?? 0;
        const message = response.error ?? "the frame was refused";
        entry.reject(new VideoError(code, message));
        this.#emitError({ code, message, index: response.index });
      }
      return;
    }
  }

  /**
   * Invalidate the accepted presentation claim for an effect the shell
   * has just observed with the producer's own revision: the presented
   * claim is cleared, the accepted revision floor moves to that effect's
   * own revision, and every later reply whose snapshot carries an older
   * revision is disposed without claiming. No metadata is adopted and no
   * new presented index is claimed here: this is a clear, not an
   * adoption.
   */
  #invalidatePresentationTo(revision: number): void {
    this.#retireInitialDwell();
    this.#presentedIndex = null;
    if (revision > this.#canvasRevision) {
      this.#canvasRevision = revision;
    }
    this.#retireStaleQueries();
  }

  /** Accept an actual effect snapshot without reviving an older bitmap. */
  #acceptCanvas(state: VideoCanvasState): void {
    if (state.canvasRevision < this.#canvasRevision) {
      return;
    }
    if (this.#initialDwell !== null
        && (state.canvasRevision > this.#canvasRevision || state.presentedIndex !== this.#presentedIndex)) {
      this.#retireInitialDwell();
    }
    this.#canvasRevision = state.canvasRevision;
    this.#presentedIndex = state.presentedIndex;
    this.#retireStaleQueries();
  }

  /** A resize's own result settles geometry, not the frame's own outcome. */
  #onPresented(response: Extract<VideoWorkerResponse, { type: "presented" }>): void {
    if (this.#state === "closed" || this.#failure !== null) {
      return;
    }
    if (response.geometry !== this.#lastGeometryIssue) {
      return;
    }
    if (response.epoch !== this.#epoch) {
      // An acknowledgement whose epoch differs from the shell's adopted
      // epoch is a foreign source's own result. It settles the resize's
      // own lifecycle by clearing the geometry pending flag, and it
      // qualifies nothing: the claim cannot be checked against a source
      // the shell has not adopted. A changed extent on a source the shell
      // has not adopted is still an actual effect on the shared canvas,
      // so the shell's accepted-presentation claim is invalidated up to
      // the fence. The old source's held shown replies then cannot revive
      // a presented index over a bitmap that the extent change cleared,
      // and no metadata of the foreign source is adopted and none of its
      // presentedIndex values are claimed: only the clear and the fence
      // happen here.
      if (this.#geometryPending === response.geometry) {
        this.#geometryPending = null;
      }
      if (response.changed) {
        this.#invalidatePresentationTo(response.canvasRevision);
      }
      return;
    }
    this.#geometryPending = null;
    if (response.changed && !response.ok) {
      // The bitmap was physically cleared and the republication failed
      // under the shell's own adopted source. The claim is invalidated to
      // the effect's own revision only when this effect is not older than
      // what the shell has already accepted: a retained older failure
      // cannot invalidate a newer show's own publication. When it does
      // invalidate, a later identical frame request is issued and the
      // worker answers it from the held frame. This remains the resize's
      // refusal even if a later show succeeded: its earlier snapshot
      // cannot invalidate that newer publication.
      if (response.canvasRevision >= this.#canvasRevision) {
        this.#invalidatePresentationTo(response.canvasRevision);
      }
      this.#emitError({ code: 0, message: response.error ?? "the resized canvas could not be republished" });
      return;
    }
    if (!response.ok && response.canvasRevision >= this.#canvasRevision) {
      this.#retireInitialDwell();
    }
    this.#acceptCanvas(response);
    if (!response.ok && !response.changed) {
      this.#emitError({ code: 0, message: response.error ?? "the resized canvas could not be republished" });
    }
  }

  /**
   * One presentation batch's final native result, shared by every caller
   * that joined the frame batch.
   *
   * The readback is adopted only at or above the main-thread fence, so a
   * delayed older reply settles its own promise with its own accepted
   * result and cannot replace a newer acceptance's observed state. The
   * published index is claimable only under the currently adopted source
   * epoch and the existing canvas high-water rules: a foreign-source or
   * unpublished accepted choice invalidates an older association but never
   * adopts a foreign index, an older failure does not discard a later
   * successful show, and an older success does not resurrect an
   * association a newer accepted choice invalidated. No metadata, range,
   * source epoch or shown index is adopted through this reply.
   */
  #onPresentationSettled(
    entry: {
      readonly identity: number;
      resolve: (value?: VideoPresentationResult) => void;
      reject: (error: VideoError) => void;
    },
    response: Extract<VideoWorkerResponse, { type: "presentationSettled" }>,
  ): void {
    if (!response.ok) {
      if (entry.identity === this.#epoch && response.id >= this.#presentationFence
          && response.canvasRevision >= this.#canvasRevision) {
        this.#retireInitialDwell();
      }
      const code = response.code ?? 0;
      const message = response.error ?? "the presentation batch was refused";
      const error = new VideoError(code, message);
      entry.reject(error);
      this.#emitError({ code, message });
      return;
    }
    if (response.presentation === null) {
      // Malformed bridge readback: no getter and no publication claim is
      // created from it, and code 0 is reported honestly. But the worker
      // already accepted the native batch before this reply, D3 of the
      // repair pass: the known accepted id advances the main fence and the
      // acceptance's logical invalidation is consumed, qualified by the
      // source and the not-older revision the shell already knows, before
      // the honest rejection. A later same-frame request therefore posts
      // again instead of fast-pathing on a stale association, and a held
      // older accepted reply stays below the fence. The malformed readback
      // itself never adopts an index or a getter, and a newer known canvas
      // effect is preserved.
      if (response.id >= this.#presentationFence) {
        this.#presentationFence = response.id;
      }
      if (response.canvasRevision >= this.#canvasRevision) {
        this.#invalidatePresentationTo(response.canvasRevision);
      }
      const message = response.error ?? "the presentation readback is malformed";
      const error = new VideoError(0, message);
      entry.reject(error);
      this.#emitError({ code: 0, message });
      return;
    }
    if (response.id >= this.#presentationFence) {
      this.#presentation = frozenPresentation(response.presentation);
      this.#presentationFence = response.id;
    }
    const current = entry.identity === this.#epoch;
    // Admissibility is decided against the floor the shell already knows,
    // before the adoption below may move it: only a not-older effect
    // revision under the currently adopted source names a presented index.
    // An older success cannot resurrect an association a newer accepted
    // choice invalidated, and an older failure cannot discard a later
    // successful show.
    const admissible = current && response.canvasRevision >= this.#canvasRevision;
    if (current) {
      this.#acceptCanvas(response);
    } else if (response.canvasRevision >= this.#canvasRevision) {
      this.#invalidatePresentationTo(response.canvasRevision);
    }
    const presentedIndex = admissible ? response.presentedIndex : null;
    const error = response.error === undefined
      ? undefined
      : new VideoError(response.code ?? 0, response.error);
    // The result's state is the same immutable observation the getter
    // adopts: a caller mutating their result cannot change the getter's
    // future observations or another batched caller's result.
    const result: VideoPresentationResult = {
      presentation: frozenPresentation(response.presentation),
      presentedIndex,
      ...(error === undefined ? {} : { error }),
    };
    // Settlement first, D5: the error and event listeners after this point
    // cannot strand a promise that is already resolved.
    entry.resolve(result);
    if (error !== undefined) {
      this.#emitError({ code: error.code, message: error.message });
    }
    if (response.events !== null) {
      this.#emitEvents(response.events);
    }
  }

  /**
   * Run one listener. A user callback that throws owns its own error: the
   * settlement around it already happened and the listeners after it
   * still run, D5.
   */
  #deliver(listener: () => void): void {
    try {
      listener();
    } catch {
      // The caller's own listener owns its error.
    }
  }

  #emitError(event: VideoErrorEvent): void {
    for (const listener of this.#errorListeners) {
      this.#deliver(() => listener(event));
    }
  }

  #emitEvents(copied: ArrayBuffer): void {
    const drained: DrainResult = drainRing(new Uint8Array(copied));
    const named: VideoNamedEvent[] = [];
    for (const event of drained.events) {
      const decoded = decodeNamedEvent(event);
      if (decoded !== null) {
        named.push(decoded);
      }
    }
    for (const listener of this.#eventListeners) {
      this.#deliver(() => listener(named));
    }
  }
}

/** A refused control change, distinct from a video refusal by its shape. */
export class VideoControlRefused extends Error {
  /** Which control refused. */
  readonly control: string;

  constructor(control: string, message: string) {
    super(message);
    this.name = "VideoControlRefused";
    this.control = control;
  }
}

/** One caller of a collecting presentation batch. */
interface PresentationCaller {
  resolve: (result: VideoPresentationResult) => void;
  reject: (error: VideoError | OcelliError) => void;
}

/**
 * The batch collecting `setPresentation` calls until one flush. It holds
 * the latest pending window and invert, null while the native value is
 * what an omitted field retains, and every caller that joined it shares
 * the one final batch result.
 */
interface PresentationBatch {
  readonly id: number;
  window: { readonly centre: number; readonly width: number } | null;
  invert: boolean | null;
  readonly callers: PresentationCaller[];
}

/** One normalized choice, the fields a batch coalesces. */
interface NormalizedPresentation {
  readonly window?: { readonly centre: number; readonly width: number };
  readonly invert?: boolean;
}

/**
 * One immutable presentation observation. The reply's object is copied and
 * frozen at the observation boundary, so a caller mutating a result or a
 * getter read cannot change any future observation or another batched
 * caller's result, and the frozen observation is never an input a missing
 * choice field is filled from.
 */
function frozenPresentation(state: VideoPresentationState): VideoPresentationState {
  return Object.freeze({ centre: state.centre, width: state.width, invert: state.invert });
}

/**
 * Validate one presentation choice and narrow its numbers through f32.
 *
 * The refusals are the grant's own list: a nonobject choice, an unknown
 * key, an empty choice, an incomplete or over-keyed window pair, a
 * nonboolean invert, a nonnumeric or nonfinite number, a number that does
 * not survive f32 narrowing as a finite value, and a narrowed width below
 * 1. Narrowing happens before the width-domain check, matching the native
 * command decoding. Each value is captured exactly once, so a getter may
 * not return a valid first value and an invalid second one. Every refusal
 * is a [`VideoError`] with code 0: the caller rejects locally, posts
 * nothing and emits no local error.
 */
function normalizePresentationChoice(choice: VideoPresentationChoice): NormalizedPresentation {
  if (choice === null || typeof choice !== "object" || ArrayBuffer.isView(choice) || choice instanceof ArrayBuffer) {
    throw new VideoError(0, "the presentation choice is not an object");
  }
  const keys = Reflect.ownKeys(choice);
  if (keys.length === 0) {
    throw new VideoError(0, "the presentation choice is empty");
  }
  for (const key of keys) {
    if (key !== "window" && key !== "invert") {
      throw new VideoError(0, `the presentation choice carries no option ${String(key)}`);
    }
  }
  // Each selected scalar is captured once and validated as captured, the
  // same discipline the open input's normalizer applies.
  const rawWindow = (choice as { window?: unknown }).window;
  const rawInvert = (choice as { invert?: unknown }).invert;
  if (rawWindow === undefined && rawInvert === undefined) {
    throw new VideoError(0, "the presentation choice is empty");
  }
  let window: { centre: number; width: number } | undefined;
  if (rawWindow !== undefined) {
    if (rawWindow === null || typeof rawWindow !== "object" || ArrayBuffer.isView(rawWindow)) {
      throw new VideoError(0, "the presentation window is not a centre and width pair");
    }
    const windowKeys = Reflect.ownKeys(rawWindow);
    if (!windowKeys.includes("centre") || !windowKeys.includes("width")) {
      throw new VideoError(0, "the presentation window is not a complete centre and width pair");
    }
    for (const key of windowKeys) {
      if (key !== "centre" && key !== "width") {
        throw new VideoError(0, `the presentation window carries no option ${String(key)}`);
      }
    }
    const centre = presentationNumber((rawWindow as { centre?: unknown }).centre, "centre");
    const width = presentationNumber((rawWindow as { width?: unknown }).width, "width");
    if (width < 1) {
      throw new VideoError(0, "the presentation width is below 1");
    }
    window = { centre, width };
  }
  if (rawInvert !== undefined && typeof rawInvert !== "boolean") {
    throw new VideoError(0, "the presentation invert is not a boolean");
  }
  return {
    ...(window === undefined ? {} : { window }),
    ...(rawInvert === undefined ? {} : { invert: rawInvert }),
  };
}

/**
 * One presentation number, finite in f64 and finite after f32 narrowing.
 * The narrowed value is what travels, so the width-domain check below runs
 * on it exactly as the native command decoding does.
 */
function presentationNumber(value: unknown, name: string): number {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    throw new VideoError(0, `the presentation ${name} is not a finite number`);
  }
  const narrowed = Math.fround(value);
  if (!Number.isFinite(narrowed)) {
    throw new VideoError(0, `the presentation ${name} is not f32 representable`);
  }
  return narrowed;
}

/** The Superseded refusal a newer valid open gives an older fetching one. */
function supersededDicomwebFetch(): VideoError {
  return new VideoError(
    VIDEO_ERROR_CODES.Superseded,
    "the dicomweb fetch was superseded by a newer open",
  );
}

/**
 * One dicomweb request's captured primitives, read from the caller's
 * object exactly once at issue. Every field is validated as captured, so
 * a getter may not return a valid first value and an invalid or changed
 * second one, and nothing is ever re-read from the caller's object across
 * an await.
 */
type VideoNormalizedDicomweb = {
  readonly representation: "wado-uri" | "wado-rs";
  readonly studiesServiceUrl: string;
  readonly wadoUriUrl: string;
  readonly fetch: typeof fetch;
  readonly cache: DicomwebCacheMode | undefined;
  readonly studyUid: string;
  readonly seriesUid: string;
  readonly instanceUid: string;
  readonly signal: AbortSignal | undefined;
};

/**
 * Validate one dicomweb request and capture its fields once.
 *
 * The refusals are code 0 [`VideoError`]s with static sentences: a
 * nonobject request, an unknown key, a representation that is neither
 * WADO form, a nonstring or empty endpoint, a noncallable fetch, a cache
 * mode outside the bounded client's union, a UID that fails the shared
 * shape check, or a signal that is not abortable. No UID, URL or body is
 * ever interpolated into a refusal. Endpoint absoluteness and the cache
 * mode's acceptance stay the bounded client's own construction policy,
 * which runs after this capture and before any retirement or HTTP.
 */
function normalizeDicomwebRequest(request: VideoDicomwebRequest): VideoNormalizedDicomweb {
  if (
    request === null ||
    typeof request !== "object" ||
    ArrayBuffer.isView(request) ||
    request instanceof ArrayBuffer
  ) {
    throw new VideoError(0, "the dicomweb request is not an object");
  }
  for (const key of Reflect.ownKeys(request)) {
    if (typeof key !== "string" || !(VIDEO_DICOMWEB_REQUEST_KEYS as readonly string[]).includes(key)) {
      // Static by contract: an unknown key's own text, a URL, a UID or a
      // body fragment is never interpolated into the refusal sentence.
      throw new VideoError(0, "the dicomweb request carries an option this route does not name");
    }
  }
  const representation: unknown = request.representation;
  if (representation !== "wado-uri" && representation !== "wado-rs") {
    throw new VideoError(0, "the dicomweb representation is neither wado-uri nor wado-rs");
  }
  const studiesServiceUrl: unknown = request.studiesServiceUrl;
  if (typeof studiesServiceUrl !== "string" || studiesServiceUrl.length === 0) {
    throw new VideoError(0, "the dicomweb studiesServiceUrl is not a nonempty string");
  }
  const wadoUriUrl: unknown = request.wadoUriUrl;
  if (typeof wadoUriUrl !== "string" || wadoUriUrl.length === 0) {
    throw new VideoError(0, "the dicomweb wadoUriUrl is not a nonempty string");
  }
  const fetchFn: unknown = request.fetch;
  if (typeof fetchFn !== "function") {
    throw new VideoError(0, "the dicomweb fetch is not a callable function");
  }
  const cache: unknown = request.cache;
  if (
    cache !== undefined &&
    cache !== "no-cache" &&
    cache !== "no-store" &&
    cache !== "reload" &&
    cache !== "default"
  ) {
    throw new VideoError(0, "the dicomweb cache is not a DicomwebCacheMode");
  }
  const studyUid: unknown = request.studyUid;
  if (typeof studyUid !== "string" || !validDicomUid(studyUid)) {
    throw new VideoError(0, "the dicomweb studyUid is not a DICOM UID");
  }
  const seriesUid: unknown = request.seriesUid;
  if (typeof seriesUid !== "string" || !validDicomUid(seriesUid)) {
    throw new VideoError(0, "the dicomweb seriesUid is not a DICOM UID");
  }
  const instanceUid: unknown = request.instanceUid;
  if (typeof instanceUid !== "string" || !validDicomUid(instanceUid)) {
    throw new VideoError(0, "the dicomweb instanceUid is not a DICOM UID");
  }
  const signal: unknown = request.signal;
  if (
    signal !== undefined &&
    (typeof signal !== "object" ||
      signal === null ||
      typeof (signal as AbortSignal).aborted !== "boolean" ||
      typeof (signal as AbortSignal).addEventListener !== "function" ||
      typeof (signal as AbortSignal).removeEventListener !== "function")
  ) {
    throw new VideoError(0, "the dicomweb signal is not an AbortSignal");
  }
  return {
    representation,
    studiesServiceUrl,
    wadoUriUrl,
    fetch: fetchFn as typeof fetch,
    cache: cache as DicomwebCacheMode | undefined,
    studyUid,
    seriesUid,
    instanceUid,
    signal: signal as AbortSignal | undefined,
  };
}

/** The raw input union the public API names, before normalization. */
type VideoRawInput = VideoStream | VideoBytes;

/**
 * One normalized open input: the selected shape beside its private
 * synchronous snapshot. The bytes are a copy of only the selected range,
 * taken at issue, never a retained view of the caller's buffer, so later
 * caller mutation cannot alter the issued request and nothing the caller
 * owns is ever detached.
 */
type VideoNormalizedInput =
  | { readonly kind: "stream"; readonly uid: string; readonly bitsStored: number; readonly bytes: ArrayBuffer }
  | { readonly kind: "instance"; readonly bytes: ArrayBuffer };

/** True when the host names `SharedArrayBuffer` at all, guarded so an
 * environment without the global still validates ordinary buffers. */
function sharedBuffersExist(): boolean {
  return typeof SharedArrayBuffer !== "undefined";
}

/** Whether a buffer's own identity is shared memory, when the host has it. */
function isShared(buffer: object): boolean {
  return sharedBuffersExist() && buffer instanceof SharedArrayBuffer;
}

/**
 * Snapshot one byte shape synchronously: an ordinary copy of only the
 * viewed range, `byteOffset..byteOffset+byteLength`, never the whole
 * backing buffer. A subarray contributes only its own bytes, with any
 * distinctive prefix and suffix of the backing buffer excluded. The copy
 * is taken with an empty transfer list, so the caller's own buffer is
 * never detached, and the snapshot is immutable from here on.
 */
function snapshotBytes(bytes: Uint8Array): ArrayBuffer {
  const copy = new ArrayBuffer(bytes.byteLength);
  new Uint8Array(copy).set(bytes);
  return copy;
}

/**
 * The one byte-shape gate both input variants share, not two validation
 * branches. It refuses a non-`Uint8Array` view, shared-backed memory when
 * the host names it, and a detached buffer, and it returns the viewed
 * range ready for the snapshot.
 */
function checkedByteShape(bytes: Uint8Array | ArrayBuffer, owner: string): Uint8Array {
  if (isShared(bytes instanceof Uint8Array ? bytes.buffer : bytes)) {
    throw new VideoControlRefused("input", `the ${owner} bytes are not shareable memory`);
  }
  // Every attachment-sensitive view construction sits under the guarded
  // try: a detached ArrayBuffer cannot construct a view at all, so the
  // public named refusal fires here instead of an uncontrolled native
  // TypeError, before any snapshot, canvas transfer or worker request.
  try {
    const view = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
    new Uint8Array(view.buffer, view.byteOffset, view.byteLength);
    return view;
  } catch {
    throw new VideoControlRefused("input", `the ${owner} bytes are detached`);
  }
}

/**
 * Validate one open input and snapshot its bytes synchronously, the one
 * helper that owns byte-shape checking for both entry points.
 *
 * Membership, unknown keys and the canvas are the caller's checks; this is
 * the selected value's own gate. `uid` must be a string and `bitsStored`
 * must fit the protocol's unsigned32 integer representation for a raw
 * stream. Known-UID membership and supported bit depth remain native
 * policy and are never checked here. No DICM sniffing and no tag parsing
 * happen in JavaScript: an empty but attached byte shape is valid, and its
 * malformed content is the native provider's own refusal.
 *
 * A detached buffer is detected through the guarded byte view before any
 * snapshot is taken, so the refusal precedes any worker request, any
 * candidate retirement and any canvas transfer.
 */
function normalizeVideoInput(input: VideoRawInput): VideoNormalizedInput {
  if (typeof input === "string" || input === null || typeof input !== "object") {
    throw new VideoControlRefused("input", "the video input is not a stream or instance byte shape");
  }
  if (ArrayBuffer.isView(input)) {
    if (!(input instanceof Uint8Array)) {
      // DataView, Int8Array, BigInt64Array and every other view are
      // refusals by name, never byte sources by accident.
      throw new VideoControlRefused("input", "the video input bytes are not a Uint8Array or ArrayBuffer");
    }
    const view = checkedByteShape(input, "video input");
    if (input.byteLength === 0) {
      // Empty but attached is a valid byte shape whose malformed content
      // is the native provider's refusal, not a shape refusal.
      return { kind: "instance", bytes: new ArrayBuffer(0) };
    }
    return { kind: "instance", bytes: snapshotBytes(view) };
  }
  if (input instanceof ArrayBuffer) {
    const view = checkedByteShape(input, "video input");
    if (input.byteLength === 0) {
      return { kind: "instance", bytes: new ArrayBuffer(0) };
    }
    return { kind: "instance", bytes: snapshotBytes(view) };
  }
  // A plain object here is the extracted stream's shape, whose own fields
  // are captured once at issue and validated as captured: a getter may
  // not return a valid first value and an invalid or changed second one.
  // Anything else, an arbitrary array-like included, is a refusal: only
  // `VideoStream` carries uid, bitsStored and bytes.
  const stream = input as VideoStream;
  const uid = stream.uid;
  const bitsStored = stream.bitsStored;
  if (typeof uid !== "string") {
    throw new VideoControlRefused("input", "the video input is neither an extracted stream nor instance bytes");
  }
  if (
    typeof bitsStored !== "number" ||
    !Number.isInteger(bitsStored) ||
    bitsStored < 0 ||
    bitsStored > 0xffff_ffff
  ) {
    throw new VideoControlRefused("input", "the stream's bitsStored is not an unsigned32 integer");
  }
  const streamBytes = stream.bytes;
  if (typeof streamBytes === "string" || streamBytes === null || typeof streamBytes !== "object") {
    throw new VideoControlRefused("input", "the stream's bytes are not a Uint8Array or ArrayBuffer");
  }
  if (ArrayBuffer.isView(streamBytes) && !(streamBytes instanceof Uint8Array)) {
    throw new VideoControlRefused("input", "the stream's bytes are not a Uint8Array or ArrayBuffer");
  }
  if (!(streamBytes instanceof Uint8Array) && !(streamBytes instanceof ArrayBuffer)) {
    throw new VideoControlRefused("input", "the stream's bytes are not a Uint8Array or ArrayBuffer");
  }
  const view = checkedByteShape(streamBytes as Uint8Array | ArrayBuffer, "stream");
  // The dispatch uses only the captured locals, never a second read of
  // the input object's own properties.
  return { kind: "stream", uid, bitsStored, bytes: snapshotBytes(view) };
}

/**
 * Resolve one open input from the options union or the public `open`
 * parameter, the shared normalizer both entry points call before any
 * canvas transfer, worker creation or open intent.
 */
/**
 * Resolve one open input from the options union or the public `open`
 * parameter, the shared normalizer both entry points call before any
 * canvas transfer, worker creation or open intent. `context` names the
 * entry point, because the two differ in their container handling: the
 * public `open` takes a bare `VideoStream` or an exact `{instance}`
 * wrapper, and the loader takes the full options union.
 */
function resolveVideoInput(
  options:
    | Pick<VideoSourceOptions, "stream" | "instance">
    | { readonly stream: VideoStream }
    | { readonly instance: VideoBytes }
    | VideoStream,
  context: "open" | "load",
): VideoNormalizedInput {
  if (options === null || typeof options !== "object") {
    throw new VideoControlRefused("input", "the video input is not a stream or instance byte shape");
  }
  // An unlabelled byte array is never an open input for either entry.
  if (ArrayBuffer.isView(options) || options instanceof ArrayBuffer) {
    throw new VideoControlRefused("input", "an unlabelled byte array is not a video open input");
  }
  const hasStream = "stream" in options;
  const hasInstance = "instance" in options;
  if (hasStream && hasInstance) {
    throw new VideoControlRefused("input", "the video input is either a stream or an instance, not both");
  }
  if (hasStream || hasInstance) {
    // The wrapped option shapes. Presence is by own key, and the selected
    // scalar values are not read here: the per-variant normalizer captures
    // them exactly once. The selected variant is strict in both
    // directions, never inferred from the selected value's own shape.
    const selected = hasStream
      ? (options as { stream?: unknown }).stream
      : (options as { instance?: unknown }).instance;
    if (selected === undefined || selected === null) {
      // An explicitly `undefined` selected value is the neither-present
      // refusal, not an input of its own.
      throw new VideoControlRefused("input", "the video input is required, a stream or instance bytes");
    }
    if (hasStream) {
      if (typeof selected !== "object" || ArrayBuffer.isView(selected) || selected instanceof ArrayBuffer) {
        throw new VideoControlRefused("input", "the selected stream option does not carry a stream shape");
      }
    } else {
      if (!(selected instanceof Uint8Array) && !(selected instanceof ArrayBuffer)) {
        throw new VideoControlRefused("input", "the selected instance option does not carry instance bytes");
      }
    }
    // The exact wrapper the public `open` accepts carries only its own
    // key, and the only wrapped key it accepts is `instance`: a
    // `{stream: ...}` wrapper is never an approved `open` shape, whatever
    // its value. The loader's container legitimately carries canvas,
    // moduleUrl and worker beside the input, so its extra keys are
    // already guarded by the options-key check in `loadVideo`.
    if (context === "open") {
      if (hasStream) {
        throw new VideoControlRefused("input", "the open input takes a bare stream or exact instance bytes, not a stream wrapper");
      }
      for (const key of Reflect.ownKeys(options)) {
        if (key === "instance") {
          continue;
        }
        throw new VideoControlRefused("input", `the open input carries no option ${String(key)}`);
      }
    }
    return normalizeVideoInput(selected as VideoRawInput);
  }
  // No wrapped key: the public `open`'s bare `VideoStream`. Only a plain
  // stream object reaches here, recognized without reading any scalar:
  // the per-variant normalizer captures uid, bitsStored and bytes exactly
  // once and validates the captured locals.
  if (context === "open") {
    return normalizeVideoInput(options as VideoStream);
  }
  // The loader with neither key present is the neither-present refusal.
  throw new VideoControlRefused("input", "the video input is required, a stream or instance bytes");
}

function nowMs(): number {
  return typeof performance !== "undefined" ? performance.now() : Date.now();
}

/**
 * Read the worker's metadata JSON.
 */
export function readMetadata(json: Uint8Array): VideoMetadata {
  const parsed = JSON.parse(new TextDecoder().decode(json)) as {
    samples: number;
    container: string;
    codec: string | null;
    codedWidth: number;
    codedHeight: number;
    visibleWidth: number;
    visibleHeight: number;
    audio: boolean;
    interlaced: boolean;
    timescale: number | null;
    pts: number[];
    photometric?: string;
    colour: VideoMetadata["colour"];
    disagreements?: unknown;
  };
  // The photometric names the route the worker's module draws, and the
  // shell's own type admits exactly the two values the worker writes,
  // MONOCHROME2 and YBR_PARTIAL_420. Any other value is a malformed
  // metadata field, refused by name instead of spread through.
  if (
    parsed.photometric !== undefined &&
    parsed.photometric !== "MONOCHROME2" &&
    parsed.photometric !== "YBR_PARTIAL_420"
  ) {
    throw new TypeError("the video metadata's photometric is neither MONOCHROME2 nor YBR_PARTIAL_420");
  }
  // The native disagreement records are additive diagnostics, PS3.5 8.2.7
  // to 8.2.11. They survive as opaque values: this shell validates their
  // presence and shape but never recomputes the policy, and a raw open
  // carries no field at all.
  let disagreements: VideoMetadata["disagreements"] = undefined;
  if (parsed.disagreements !== undefined) {
    if (!Array.isArray(parsed.disagreements)) {
      throw new TypeError("the video metadata's disagreements is not an array");
    }
    disagreements = parsed.disagreements.map((entry) => {
      if (typeof entry !== "object" || entry === null) {
        throw new TypeError("a video metadata disagreement is not an object");
      }
      const record = entry as Record<string, unknown>;
      if (
        typeof record.field !== "string" ||
        typeof record.declared !== "number" ||
        typeof record.expected !== "number" ||
        (record.basis !== "stream" && record.basis !== "syntax")
      ) {
        throw new TypeError("a video metadata disagreement is not a field, declared, expected and basis record");
      }
      return {
        field: record.field,
        declared: record.declared,
        expected: record.expected,
        basis: record.basis,
      };
    });
  }
  return {
    ...parsed,
    pts: Object.freeze(parsed.pts),
    ...(disagreements === undefined ? {} : { disagreements: Object.freeze(disagreements) }),
  } as VideoMetadata;
}

/**
 * Open one video and hand back its source.
 *
 * The input is exactly one of the three: an extracted `stream`, whose Part
 * 10 seam is the worker's Rust provider, encoded Part 10 `instance` bytes,
 * which the native provider parses, projects and extracts, or a
 * `dicomweb` request, which the same bounded client and the same
 * pending-open pipeline the source's own remote route uses retrieve and
 * post under one reservation. The selected input normalizes and
 * snapshots synchronously here, before the canvas is transferred or the
 * worker is constructed, so a refusal never detaches the caller's canvas
 * and a later mutation of the caller's own objects cannot alter the
 * issued request. The canvas's control transfers to the worker, so pass a
 * fresh element. The promise resolves once the input is demuxed and the
 * metadata is read; the first frame is the caller's `setFrame`.
 *
 * The `stream` input's UID is caller-supplied metadata the shell holds
 * before any load, so an MPEG-2 stream starts the worker with the
 * `mpeg2ModuleUrl` build and refuses by name before the canvas
 * transfers when that option is absent. An `instance` or `dicomweb`
 * source carries its transfer syntax inside the Part 10 bytes, which
 * only the worker's seam parses, so it opens in whatever module the
 * start URL named: on the plain video build the demux names MPEG-2 and
 * the open refuses with code 3 and a message that names the MPEG-2
 * module, and the caller deliberately reopens with the MPEG-2 module's
 * URL. There is no automatic retry.
 *
 * # Errors
 *
 * A [`VideoError`] from the open, an [`OcelliError`] for an option the
 * shape refuses, or a [`VideoControlRefused`] for a malformed input,
 * canvas, module URL, MPEG-2 module URL or dicomweb request. An already
 * aborted dicomweb signal rejects with the transport's own `Aborted`
 * error before the canvas transfers.
 */
export async function loadVideo(options: VideoSourceOptions): Promise<VideoSource> {
  refuseUnknownOptions("VideoSourceOptions", options, VIDEO_LOAD_KEYS);
  const canvas = options.canvas;
  if (typeof canvas !== "object" || canvas === null || typeof canvas.transferControlToOffscreen !== "function") {
    throw new VideoControlRefused("canvas", "the presentation canvas is not an untransferred HTMLCanvasElement");
  }
  // Routine setup snapshots: the module URLs and the worker factory are
  // captured once, before any await, so a caller mutating the options
  // object across the readiness and HTTP waits below can alter neither
  // the issued request nor the ownership decision.
  const moduleUrl = options.moduleUrl;
  if (typeof moduleUrl !== "string" || moduleUrl.length === 0) {
    throw new VideoControlRefused("moduleUrl", "the built video module's URL is required");
  }
  const mpeg2ModuleUrl = options.mpeg2ModuleUrl;
  if (mpeg2ModuleUrl !== undefined && (typeof mpeg2ModuleUrl !== "string" || mpeg2ModuleUrl.length === 0)) {
    throw new VideoControlRefused("mpeg2ModuleUrl", "the built MPEG-2 module's URL is not a non-empty string");
  }
  // The ownership decision derives from the factory captured here alone:
  // whether this load terminates its worker on failure is never re-read
  // from the caller-mutable options object after an await.
  const workerFactory = options.worker;
  const ownsWorker = workerFactory === undefined;
  // The selected initial input normalizes before the canvas transfer and
  // the worker construction, whichever of the three variants it is. A
  // refusal issues no worker request, retires no candidate and never
  // detaches the caller's canvas. The refusal keeps the loader's own
  // control-refusal convention.
  let normalizedInput: VideoNormalizedInput | null = null;
  let normalizedDicomweb: VideoNormalizedDicomweb | null = null;
  let client: DicomwebClient | null = null;
  // The operation-local capture cell exists before the client, so the
  // receive callback fills the one capture the reservation later owns,
  // exactly like the existing source route's own callback.
  const cell: VideoDicomwebFetch["cell"] = { bytes: null, kind: null };
  if ("dicomweb" in options) {
    if ("stream" in options || "instance" in options) {
      throw new VideoControlRefused("input", "the video input is a stream, an instance or a dicomweb request, not more than one");
    }
    try {
      normalizedDicomweb = normalizeDicomwebRequest(options.dicomweb);
    } catch {
      // A throwing caller getter or proxy is an untrusted source, so even
      // its own VideoError never carries its message, key, UID or URL
      // through this pre-transfer refusal.
      throw new VideoControlRefused("dicomweb", "the dicomweb request was refused");
    }
    // An already aborted signal reports the transport's own cancellation
    // before the canvas transfers, the worker exists or any HTTP starts.
    if (normalizedDicomweb.signal?.aborted === true) {
      throw new DicomwebError("Aborted");
    }
    // The bounded client's own endpoint and cache validation runs here
    // too, before the transfer: a configuration refusal is a refused
    // request, never a half-built load.
    try {
      client = new DicomwebClient({
        studiesServiceUrl: normalizedDicomweb.studiesServiceUrl,
        wadoUriUrl: normalizedDicomweb.wadoUriUrl,
        fetch: normalizedDicomweb.fetch,
        ...(normalizedDicomweb.cache === undefined ? {} : { cache: normalizedDicomweb.cache }),
        maxResponseBytes: VIDEO_DICOMWEB_BODY_MAX_BYTES,
        receive: (bytes, kind) => {
          // Capture only, then return: no native post and no await runs
          // inside the callback, and it never throws.
          cell.bytes = bytes;
          cell.kind = kind;
          return Promise.resolve();
        },
      });
    } catch (cause) {
      if (cause instanceof OcelliError) {
        throw cause;
      }
      throw new VideoControlRefused("dicomweb", "the dicomweb client configuration was refused");
    }
  } else {
    try {
      normalizedInput = resolveVideoInput(options, "load");
    } catch (cause) {
      if (cause instanceof VideoControlRefused || cause instanceof OcelliError) {
        throw cause;
      }
      throw new VideoControlRefused("input", cause instanceof Error ? cause.message : "the video input was refused");
    }
  }
  // The shell's one selection point, and the one module fact a load can
  // know. The loader's only handle on module identity is the URL the
  // caller named: `mpeg2ModuleUrl` is the built MPEG-2 module's URL, and
  // `moduleUrl` is whatever build the caller serves there. An MPEG-2
  // stream starts the MPEG-2 module's URL, or refuses by name before the
  // canvas transfers when that option is absent, so its fact is mpeg2.
  // Any other stream starts `moduleUrl`, so the name the caller gave
  // the MPEG-2 module is the only fact the load can check against. The
  // check compares the URL strings the caller supplied: the same URL is
  // that module, and a different URL is not it. Under the two-build
  // contract a different URL makes the fact plain. With no name at all
  // the load cannot tell the builds apart, so the fact stays unknown
  // and a later MPEG-2 open is posted for the worker's own code-3
  // refusal to answer.
  // An instance or dicomweb source's transfer syntax sits inside the
  // Part 10 bytes, which only the worker's seam parses, so its fact
  // stays unknown too.
  let startModuleUrl = moduleUrl;
  let moduleFact: "mpeg2" | "plain" | "unknown" = "unknown";
  if (normalizedInput !== null && normalizedInput.kind === "stream") {
    if ((VIDEO_MPEG2_TRANSFER_SYNTAX_UIDS as readonly string[]).includes(normalizedInput.uid)) {
      if (mpeg2ModuleUrl === undefined) {
        throw new VideoControlRefused("mpeg2ModuleUrl", "an MPEG-2 stream needs the built MPEG-2 module's URL");
      }
      startModuleUrl = mpeg2ModuleUrl;
      moduleFact = "mpeg2";
    } else if (mpeg2ModuleUrl !== undefined) {
      moduleFact = moduleUrl === mpeg2ModuleUrl ? "mpeg2" : "plain";
    }
  }
  const offscreen = canvas.transferControlToOffscreen();
  const worker = workerFactory !== undefined ? workerFactory() : new Worker(new URL("./video.worker.js", import.meta.url), { type: "module" });
  const source = new VideoSource(worker, ownsWorker, moduleFact);
  source[BIND_MOUNTED_CANVAS](canvas);
  // The constructor's own handler identities, captured now: failure
  // disposal removes exactly these, never a handler the caller replaced
  // on a supplied worker while the load was in flight.
  const ownedHandlers = {
    message: worker.onmessage,
    error: worker.onerror,
    messageerror: worker.onmessageerror,
  };
  let handedOff = false;
  // The initial dicomweb load's operation promise, observed in the
  // cleanup boundary so a retirement that happens there is never an
  // unhandled rejection and can never post or reopen afterwards.
  let operation: Promise<void> | null = null;
  // The loader-owned startup disposer, assigned by whichever branch
  // builds a startup wait and independent of the pending map: cleanup
  // reaches it even when the reservation was refused before an entry
  // existed, or a start post threw before the wait could settle.
  // removeEventListener is idempotent, so this sits beside the entry's
  // own disposal without either owner clearing the other's work.
  let disposeStartup: () => void = () => {};
  try {
    if (normalizedDicomweb !== null && client !== null) {
      // The startup wait is the operation's own concrete data, built
      // before the reservation: the subscriptions exist before the start
      // command posts, and the reservation owns disposing them.
      let gateResolve!: () => void;
      let gateReject!: (error: VideoError) => void;
      let gateSettled = false;
      const ready = new Promise<void>((resolve, reject) => {
        gateResolve = resolve;
        gateReject = reject;
      });
      const disposeGate = (): void => {
        worker.removeEventListener("message", gateMessage);
        worker.removeEventListener("error", gateDead);
        worker.removeEventListener("messageerror", gateDead);
      };
      const settleGate = (run: () => void): void => {
        if (gateSettled) {
          return;
        }
        gateSettled = true;
        disposeGate();
        run();
      };
      const gateMessage = (event: MessageEvent<VideoWorkerResponse>): void => {
        const data = event.data;
        // The bare ready reply is the readiness fact, whatever it carries
        // beside it: a legacy ready may omit the presentation readback, so
        // its presence is never read as readiness, and the source's own
        // state is never read for it either, because that state also
        // names a native open as pending.
        if (data.type === "ready") {
          settleGate(gateResolve);
        }
        if (data.type === "startFailed") {
          settleGate(() => gateReject(new VideoError(0, data.error)));
        }
      };
      const gateDead = (event: Event): void => {
        const reason = event instanceof ErrorEvent && typeof event.message === "string" && event.message.length > 0
          ? event.message
          : "the video worker failed";
        settleGate(() => gateReject(new VideoError(0, reason)));
      };
      // The loader-owned disposer is registered before the reservation:
      // a synchronous refusal from the dispatch below, an already aborted
      // signal among them, inserts no entry, so no entry disposal could
      // ever remove these subscriptions.
      disposeStartup = disposeGate;
      // The remote operation reserves immediately, before the fallible
      // geometry read and the ready wait: FETCHING ownership includes the
      // pre-ready startup phase, and the user abort and terminal cleanup
      // ride the reservation from this line on. A refusal the dispatch
      // returns as a rejected promise, an abort that landed inside the
      // factory among them, is observed only at the await below, so the
      // gate attach and the start post below still run first. That
      // transient setup is permitted and never rolled back. The guarantee
      // is zero retained setup: the catch removes the gate subscriptions
      // and the constructor's own property handlers by identity, no HTTP
      // retrieval starts, no native open is posted, and a supplied worker
      // is never terminated.
      operation = source[OPEN_DICOMWEB_STARTUP](normalizedDicomweb, client, cell, { ready, dispose: disposeGate });
      worker.addEventListener("message", gateMessage);
      worker.addEventListener("error", gateDead);
      worker.addEventListener("messageerror", gateDead);
      // The fallible geometry setup sits inside the cleanup boundary: a
      // throwing read must not leave the reservation, its startup
      // subscriptions or an owned worker alive.
      const dpr = typeof window !== "undefined" ? window.devicePixelRatio || 1 : 1;
      const box = canvas.getBoundingClientRect();
      const cssWidth = Math.max(1, Math.round(box.width));
      const cssHeight = Math.max(1, Math.round(box.height));
      worker.postMessage(
        {
          type: "start",
          moduleUrl: startModuleUrl,
          canvas: offscreen,
          cssWidth,
          cssHeight,
          dpr,
        },
        [offscreen],
      );
      // The native post happens inside the operation, once actual ready
      // and the completed bounded retrieval are both held, under the id
      // and intent the reservation stamped before either ran.
      await operation;
    } else {
      // The fallible geometry setup sits inside the cleanup boundary: a
      // throwing read must not leave an owned worker alive, and it owns no
      // termination of a worker the caller supplied.
      const dpr = typeof window !== "undefined" ? window.devicePixelRatio || 1 : 1;
      const box = canvas.getBoundingClientRect();
      const cssWidth = Math.max(1, Math.round(box.width));
      const cssHeight = Math.max(1, Math.round(box.height));
      // The startup wait's subscriptions and their settle guard live at
      // this scope, not inside the promise executor, so the loader-owned
      // disposer reaches them even when the start post below throws
      // before the wait could settle.
      let resolveStartup!: () => void;
      let rejectStartup!: (error: VideoError) => void;
      let startupSettled = false;
      const removeStartupSubscriptions = (): void => {
        worker.removeEventListener("message", ready);
        worker.removeEventListener("message", failed);
        worker.removeEventListener("error", dead);
        worker.removeEventListener("messageerror", dead);
      };
      const settle = (run: () => void): void => {
        if (startupSettled) {
          return;
        }
        startupSettled = true;
        removeStartupSubscriptions();
        run();
      };
      const ready = (event: MessageEvent<VideoWorkerResponse>): void => {
        const data = event.data;
        if (data.type === "ready") {
          settle(resolveStartup);
        }
        if (data.type === "startFailed") {
          settle(() => rejectStartup(new VideoError(0, data.error)));
        }
      };
      const failed = (event: MessageEvent<VideoWorkerResponse>): void => {
        const data = event.data;
        if (data.type === "startFailed") {
          settle(() => rejectStartup(new VideoError(0, data.error)));
        }
      };
      const dead = (event: Event): void => {
        const reason = event instanceof ErrorEvent && typeof event.message === "string" && event.message.length > 0
          ? event.message
          : "the video worker failed";
        settle(() => rejectStartup(new VideoError(0, reason)));
      };
      disposeStartup = removeStartupSubscriptions;
      await new Promise<void>((resolve0, reject0) => {
        // The executor runs synchronously, so the resolvers exist before
        // any reply can arrive.
        resolveStartup = resolve0;
        rejectStartup = reject0;
        worker.addEventListener("message", ready);
        worker.addEventListener("message", failed);
        worker.addEventListener("error", dead);
        worker.addEventListener("messageerror", dead);
        worker.postMessage(
          {
            type: "start",
            moduleUrl: startModuleUrl,
            canvas: offscreen,
            cssWidth,
            cssHeight,
            dpr,
          },
          [offscreen],
        );
      });
      // The one snapshot taken before the canvas transfer is the one the
      // worker request carries: the symbol-named dispatch never re-enters
      // the public `open`, whose own re-validation would take a second
      // snapshot and give a later caller mutation a second chance.
      await source[OPEN_NORMALIZED](normalizedInput!);
    }
    handedOff = true;
    return source;
  } catch (error) {
    if (!handedOff) {
      // The failed load owns every lifetime of its internal source: the
      // constructor's own handlers are removed only while they are still
      // the ones the constructor installed, so a handler the caller
      // replaced on a supplied worker is never cleared by this cleanup;
      // the startup wait's subscriptions are removed by the loader-owned
      // disposer, which reaches every refusal shape, one whose
      // reservation was refused before an entry existed and one whose
      // entry disposal already ran; the pending reservation itself
      // retires through close; and only a worker this load constructed is
      // terminated, decided from the factory captured before
      // construction, never re-read from the caller-mutable options
      // object. A supplied factory remains the caller's, whatever the
      // options object says now, and the canvas transfer cannot roll
      // back.
      operation?.catch(() => {});
      disposeStartup();
      if (worker.onmessage === ownedHandlers.message) {
        worker.onmessage = null;
      }
      if (worker.onerror === ownedHandlers.error) {
        worker.onerror = null;
      }
      if (worker.onmessageerror === ownedHandlers.messageerror) {
        worker.onmessageerror = null;
      }
      source.close();
    }
    throw error;
  }
}

/** The module exports type, re-exported for a host that builds its own worker. */
export type {
  VideoModuleExports,
  VideoPresentationState,
  VideoWorkerCommand,
  VideoWorkerResponse,
};

/** The video error code table's own type. */
export type VideoErrorCode = (typeof VIDEO_ERROR_CODES)[keyof typeof VIDEO_ERROR_CODES];

