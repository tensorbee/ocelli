/**
 * The typed message contract of the library video worker.
 *
 * F-241 route A: the shell asks, the worker owns the video module, the
 * decoder, the session and the canvas. Every message is one user intent or
 * one outcome. The worker draws into its canvas and retains decoded frames
 * and planes, D3. The shell receives status, metadata, refusal codes, small
 * requested scalar observations and drained ring bytes.
 *
 * The contract is in its own file so the shell and the worker agree on one
 * source and neither imports the other.
 */

/** A request the shell posts. */
export type VideoWorkerCommand =
  | VideoWorkerStart
  | VideoWorkerOpen
  | VideoWorkerShow
  | VideoWorkerResize
  | VideoWorkerPresentation
  | VideoWorkerQuery
  | VideoWorkerRelease;

/**
 * The presentation state one video viewport carries, read from the native
 * state block's own bytes. The centre and width are the native LINEAR pair
 * and `invert` is the explicit invert flag, never a TypeScript default and
 * never a pending request's input.
 */
export interface VideoPresentationState {
  readonly centre: number;
  readonly width: number;
  readonly invert: boolean;
}

/**
 * The one session viewport identity the video worker packs commands for,
 * `with_session`'s singleton. The shell packs with the same number so one
 * batch is legible on both sides of the boundary.
 */
export const VIDEO_SESSION_VIEWPORT = 1;

/**
 * The stable refusal codes the video route names, from `VideoRefusal::code`.
 *
 * This is the one shared catalogue, defined here in the protocol file so
 * the shell, the worker and the private query codec agree on one map and
 * no import cycle can form: this file imports nothing from `video.ts`.
 *
 * Codes 1 to 20 are the open, decode and presentation refusals and keep
 * their exact published numbers. Codes 21 to 24 are the private video
 * query's own refusals, matching `VideoRefusal`'s `QueryUnavailable`,
 * `InvalidQuery`, `QueryLimit` and `QueryAllocation`.
 */
export const VIDEO_ERROR_CODES = {
  NotVideoTransferSyntax: 1,
  Demux: 2,
  Mpeg2: 3,
  CodedSize: 4,
  Colour: 5,
  BitsStored: 6,
  Format: 7,
  Unsupported: 8,
  Decoder: 9,
  OutOfRange: 10,
  NoRandomAccess: 11,
  NoParameterSets: 12,
  Ticket: 13,
  Busy: 14,
  Commit: 15,
  Superseded: 16,
  Released: 17,
  NoStartBeforeRasl: 18,
  NoOutput: 19,
  Instance: 20,
  QueryUnavailable: 21,
  InvalidQuery: 22,
  QueryLimit: 23,
  QueryAllocation: 24,
} as const;

/** Bind the canvas and load the wasm video module. */
export interface VideoWorkerStart {
  readonly type: "start";
  /** URL of the built video module's `ocelli_wasm.js` glue. */
  readonly moduleUrl: string;
  /** The worker-owned canvas, transferred by the shell. */
  readonly canvas: OffscreenCanvas;
  readonly cssWidth: number;
  readonly cssHeight: number;
  readonly dpr: number;
}

/**
 * The shell's open intent, stamped when the open request is posted. The
 * worker carries it back in the opened reply, and the shell adopts the
 * accepted source only while the reply's intent is still its newest
 * adopted one. Ordering between accepted results is the shell's own
 * issued intents, never the native epoch, which is an opaque equality
 * identity only.
 */
export type VideoOpenIntent = number;

/**
 * The normalized input of one open, the shell's own snapshot taken at
 * issue. The raw shape carries the extracted stream's UID and Bits Stored,
 * which only the raw route has; the instance shape carries none, because
 * the Part 10 body supplies its own and no auxiliary value is authority
 * over it. The bytes are the private copy made synchronously at issue, so
 * later caller mutation cannot alter the issued request.
 */
export type VideoWorkerInput =
  | {
      readonly kind: "stream";
      readonly uid: string;
      readonly bitsStored: number;
      readonly bytes: ArrayBuffer;
    }
  | {
      readonly kind: "instance";
      readonly bytes: ArrayBuffer;
    }
  | {
      /**
       * The private kind2 owned DICOMweb envelope, F-241. The bytes are
       * the whole envelope the private encoder produced: the four-word
       * header, the bounded UTF-8 context and the raw response body. The
       * envelope's context supplies the identity, so no uid or bitsStored
       * auxiliary travels, and the body is never inspected on this side.
       */
      readonly kind: "dicomweb";
      readonly bytes: ArrayBuffer;
    };

/**
 * Open one video input. The bytes are copied, never transferred: the
 * shell posts with an empty transfer list, so a refused open leaves the
 * caller's stream intact for its retry, D9.
 */
export interface VideoWorkerOpen {
  readonly type: "open";
  readonly id: number;
  /** The shell's issued open intent this request was posted under. */
  readonly intent: VideoOpenIntent;
  readonly input: VideoWorkerInput;
}

/** Show one frame by its exact sample index, under one adopted source. */
export interface VideoWorkerShow {
  readonly type: "show";
  readonly id: number;
  readonly index: number;
  /** The shell's adopted source epoch this show belongs to. */
  readonly epoch: number;
}

/**
 * Resize the bound canvas. The shell stamps the accepted source's epoch
 * and its own geometry issue, D1: frame choice and canvas geometry are
 * orthogonal identities, so a resize carries the latter and never the
 * former, and a late geometry result can never overwrite a newer show's
 * frame choice, a newer resize or a replacement.
 */
export interface VideoWorkerResize {
  readonly type: "resize";
  readonly cssWidth: number;
  readonly cssHeight: number;
  readonly dpr: number;
  /** The accepted source epoch the resize belongs to. */
  readonly epoch: number;
  /** The geometry issue this resize was posted under. */
  readonly geometry: number;
}

/**
 * One private presentation batch, the coordinator library grant of
 * 2026-11-17. It is generated only by the normalized public
 * `setPresentation` API, never by a caller's own command: it carries the
 * shared request id, the source epoch adopted at flush for publication
 * qualification only, and the packed window and invert commands in one
 * owned buffer, transferred. It is not a public arbitrary-command
 * submission API.
 */
export interface VideoWorkerPresentation {
  readonly type: "presentation";
  readonly id: number;
  readonly epoch: number;
  readonly commands: ArrayBuffer;
}

/** Close the decoder and drop the source. The shown frame stays. */
export interface VideoWorkerRelease {
  readonly type: "release";
}

/** One transferred private query batch. Its id is the first row's existing id. */
export interface VideoWorkerQuery {
  readonly type: "query";
  readonly id: number;
  readonly commands: ArrayBuffer;
}

/** Owned scalar readback, or a worker-side refusal before native observation. */
export interface VideoWorkerQuerySettled {
  readonly type: "querySettled";
  readonly id: number;
  readonly readback: ArrayBuffer | null;
  readonly code: number;
}

/** An outcome the worker posts. */
export type VideoWorkerResponse =
  | VideoWorkerReady
  | VideoWorkerOpened
  | VideoWorkerShown
  | VideoWorkerPresented
  | VideoWorkerPresentationSettled
  | VideoWorkerQuerySettled
  | VideoWorkerStartFailed;

/** The module loaded and the canvas is bound. */
export interface VideoWorkerReady {
  readonly type: "ready";
  /** The module's own version string. */
  readonly version: string;
  /** The bound device extent, [width, height]. */
  readonly device: readonly [number, number];
  /**
   * The actual native presentation read at bind time from the 96-byte
   * state block, absent when the readback is malformed. A loaded fresh
   * video session reports 128/256 off without a second TypeScript
   * default.
   */
  readonly presentation?: VideoPresentationState;
}

/** One open settled, by the operation's own outcome, never a global read. */
export interface VideoWorkerOpened {
  readonly type: "opened";
  readonly id: number;
  /** The shell intent the request was issued under, echoed back. */
  readonly intent: VideoOpenIntent;
  readonly ok: boolean;
  /**
   * The accepted source's actual native stack epoch, present when `ok`.
   * It is an opaque equality identity, the wrapping counter's own value,
   * never compared by ordering and never synthesized on arrival.
   */
  readonly epoch?: number;
  /** The demuxed metadata as JSON, present when `ok`. */
  readonly metadata?: Uint8Array;
  /** The refusal's stable code, present when refused. */
  readonly code?: number;
  /** The refusal's sentence, present when refused. */
  readonly error?: string;
}

/** The provider's canvas state at an actual effect, not request issue order. */
export interface VideoCanvasState {
  /** Increases on canvas clears, accepted publications and source retirement. */
  readonly canvasRevision: number;
  /** The current source's accepted publication, null after clear or replacement. */
  readonly presentedIndex: number | null;
}

/** One show settled, with the canvas snapshot captured before posting. */
export interface VideoWorkerShown extends VideoCanvasState {
  readonly type: "shown";
  readonly id: number;
  readonly index: number;
  readonly ok: boolean;
  /** The refusal's stable code, present when refused. */
  readonly code?: number;
  /** The refusal's sentence, present when refused. */
  readonly error?: string;
  /**
   * The ring drained after the draw, header plus events, already copied out
   * of linear memory. `drainRing` reads it. Null when nothing published.
   */
  readonly events: ArrayBuffer | null;
}

/**
 * The presented acknowledgement's epoch consequence, D1's source
 * qualification. A resize whose epoch differs from the worker's actual
 * accepted source applies the canvas extent, which is a property of the
 * canvas and not of the source, but never republishes: the remembered
 * route belongs to the actual accepted source. The acknowledgement stamps
 * the worker's actual accepted epoch, not an echo of the request, and
 * carries the request's geometry so the shell settles its own pending
 * entry. A changed extent under a stale epoch therefore clears the bitmap
 * exactly as any replacement already does and draws nothing.
 */
export interface VideoWorkerPresented extends VideoCanvasState {
  readonly type: "presented";
  readonly epoch: number;
  readonly geometry: number;
  readonly ok: boolean;
  /** Whether the device bitmap was re-sized, which clears it. */
  readonly changed: boolean;
  /** The refusal's sentence, present when the publication failed. */
  readonly error?: string;
}

/**
 * One presentation batch settled, the batch's one final native result.
 * Every valid call that joined the frame batch receives this result. `ok`
 * is the native command count's own acceptance: a count of zero refuses
 * with code 0 and no accepted-choice or canvas mutation. On acceptance the
 * reply carries the actual native owner readback after the apply, the
 * canvas snapshot after the logical invalidation and any confirmed
 * repaint, and the ring drained once after a confirmed repaint. A
 * publication failure leaves the choice accepted with the named code 0
 * sentence and a null index, and a malformed readback carries null so the
 * shell creates no getter or publication claim from it.
 */
export interface VideoWorkerPresentationSettled extends VideoCanvasState {
  readonly type: "presentationSettled";
  readonly id: number;
  readonly ok: boolean;
  /** The actual native owner readback, null when unreadable or refused. */
  readonly presentation: VideoPresentationState | null;
  /** The refusal's stable code, present when the batch did not apply. */
  readonly code?: number;
  /** The refusal's or publication failure's sentence, when one is named. */
  readonly error?: string;
  /** The ring drained after a confirmed repaint, null otherwise. */
  readonly events: ArrayBuffer | null;
}

/** The start failed, so no show or open can follow. */
export interface VideoWorkerStartFailed {
  readonly type: "startFailed";
  readonly error: string;
}

import type { SessionBulkExports } from "./bulk.js";

/**
 * The built video module's exports the worker names.
 *
 * The module is the full session beside the decoder, the video-worker
 * feature's own composition, so its surface is the session's bulk channel
 * plus the video entries. The built glue's `.d.ts` is the authority.
 *
 * This is the module's own surface, not a redeclaration: the built glue's
 * `.d.ts` is the authority and the shell never imports it. The signature
 * only mirrors what the protocol calls.
 */
export interface VideoModuleExports extends SessionBulkExports {
  readonly memory: WebAssembly.Memory;
  install_panic_hook(): void;
  ocelli_version(): string;
  bindCpuCanvas(
    canvas: OffscreenCanvas,
    cssWidth: number,
    cssHeight: number,
    dpr: number,
  ): void;
  /**
   * Resize the bound CPU canvas. The result is 1 when the bitmap was
   * re-sized and 0 when the extent was unchanged, so a resize that clears
   * the bitmap can republish the remembered route, D7.
   */
  resizeCpuCanvas(cssWidth: number, cssHeight: number, dpr: number): number;
  publishCpuColor(photometric: number): void;
  /**
   * The video route's own presentation, the amendment of 2026-11-15. True
   * means a physical blit and native acceptance completed. False means no
   * new publication, the no-committed-frame case the coordinator library
   * grant names. A throw is a publication failure.
   */
  publishCpuConvertedRgb(): boolean;
  alloc(len: number): number;
  bulk_ticket(): number;
  release_bulk(ticket: number): number;
  apply_commands(ticket: number, len: number): number;
  copy_state(): Uint8Array;
  video_open(ticket: number, len: number, uid: string, bitsStored: number): Promise<number>;
  /**
   * The video-only open entry over the one bulk slot. Kind 0 is a raw
   * stream, which must carry a nonempty UID and its Bits Stored; kind 1 is
   * a Part 10 instance, whose UID and Bits Stored auxiliaries must be
   * empty and zero because the parsed body supplies its own; kind 2 is the
   * owned DICOMweb envelope, whose auxiliaries must also be empty and zero
   * because the envelope's bounded context supplies the identity. It
   * resolves
   * the operation-local UTF-8 JSON result: accepted, code, an optional
   * safe error sentence and, on success, the accepted source's actual
   * opaque epoch beside its own metadata object.
   */
  video_open_input(
    ticket: number,
    len: number,
    kind: number,
    uid: string,
    bitsStored: number,
  ): Promise<Uint8Array>;
  video_show(index: number): Promise<number>;
  /** Synchronous private read-only query, consuming only its matching bulk ticket. */
  video_query(ticket: number, len: number): Uint8Array;
  video_error(): string | undefined;
  video_error_code(): number;
  video_metadata(): Uint8Array;
  video_release(): void;
  drain_events(): Uint8Array;
}
