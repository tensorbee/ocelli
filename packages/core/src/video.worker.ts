/**
 * The library video worker.
 *
 * F-241 route A's worker side, the AC21 third module's one user. The shell
 * transfers an `OffscreenCanvas` here and receives scalar observations: the
 * worker binds the canvas, decodes through the browser's `VideoDecoder`
 * inside the wasm module, converts once in `ocelli-pixel`, commits the
 * frame under its sample index and publishes it to the canvas. D-32's copy
 * lifetime lives entirely inside the module's glue, `video_glue.rs`.
 *
 * The module is loaded from a URL the shell names, so this file imports no
 * wasm glue statically and `@ocelli/core` keeps its single boundary rule.
 * The glue namespace carries the wrapper functions; the initialised
 * instance's own exports carry only linear memory, which this file reads
 * once for the bulk channel's `holdSessionBytes` and never again. One wasm
 * instance per worker, D5.
 *
 * The stream bytes cross by structured clone, not by transfer: the shell
 * posts with an empty transfer list on purpose, so a refused open leaves
 * the caller's stream intact for its retry, D9. The clone is held into the
 * module's bulk slot by the sanctioned `holdSessionBytes` helper and
 * consumed by `video_open`. The module's `video_open` takes the slot
 * whatever it decides, so the ticket is not released again here.
 */

/// <reference lib="webworker" />

import { holdSessionBytes, writeCommands } from "./bulk.js";
import { readNativeVideoOutcome } from "./video-outcome.js";
import type { NativeVideoOutcome } from "./video-outcome.js";
import { FolderVideoWorker } from "./video-folder.worker.js";
import type { FolderVideoModule, FolderVideoWorkerCommand, FolderVideoWorkerResponse } from "./video-folder.worker.js";
import { packCommands, sessionCommandSink, type CommandSink } from "./commands.js";
import { FLAG_INVERT, readViewportState } from "./viewport.js";
import type { ViewportReadback } from "./viewport.js";
import { VIDEO_SESSION_VIEWPORT, VIDEO_ERROR_CODES } from "./video-protocol.js";
import { inspectVideoQueryPacket, VIDEO_QUERY_READBACK_MAX_BYTES } from "./video-query.js";
import type {
  VideoModuleExports,
  VideoPresentationState,
  VideoWorkerCommand,
  VideoWorkerOpened,
  VideoWorkerResponse,
  VideoWorkerShown,
} from "./video-protocol.js";

/**
 * The video worker's one session, whose viewport identity the shared
 * protocol constant names, `VIDEO_SESSION_VIEWPORT`. Commands are packed
 * for that identity and refused by the session for any other, so this is a
 * citation and not a guess.
 */

let glue: VideoModuleExports | null = null;
let heldTicket = 0;
let started = false;
let folderMode = false;
let folderRetired = false;
let folderWorker: FolderVideoWorker | null = null;
type WorkerVideoModule = VideoModuleExports &
  Partial<Pick<FolderVideoModule, "video_open_folder" | "video_show_folder">>;
// Causal canvas effects belong to this worker, not the shell's request clock.
// Never reset the revision across accepted sources. Old replies retain the
// snapshot taken when their effect happened, even when a caller delays delivery.
let canvasRevision = 0;
let presentedIndex: number | null = null;
/**
 * The worker's actual accepted source epoch, set from its own accepted
 * result's operation-local epoch at install and zero before the first
 * acceptance. Every command that names a source is qualified against it.
 * It is never advanced on arrival and never inferred: only the native
 * outcome of an actual acceptance sets it.
 */
let acceptedEpoch = 0;
/**
 * The last actually accepted presentation request id, the worker's
 * presentation fence. Every received command packet with an id at or below
 * it is a replay of work whose acceptance already produced a response, and
 * refuses Superseded before any native application. A refused newer packet
 * never advances it. Request ids are not native source epochs and no
 * magnitude comparison between those identities is permitted.
 */
let lastAcceptedPresentationId = 0;
/**
 * Whether the presentation producer is retired. It is set before a release
 * executes, so a late command packet can neither apply nor draw, and a
 * successful new source open permits the normal live producer again.
 */
let presentationRetired = false;
/**
 * Whether an uncaught worker error or unreadable message marked this
 * presentation command path terminal. The marking is additive and never
 * swallows the real error or calls native release, and it gates no open or
 * show: the late native open acceptance the worker-error control permits
 * stays allowed. A fresh worker is required for a fresh public lifetime.
 */
let presentationTerminal = false;

function post(message: VideoWorkerResponse, transfer?: Transferable[]): void {
  if (transfer === undefined) self.postMessage(message);
  else self.postMessage(message, transfer);
}

/**
 * Load the module and shape the subset this worker names.
 *
 * The glue namespace's named exports are the wrapper functions the shell's
 * types describe. The default export is the initialiser, which resolves
 * `ocelli_wasm_bg.wasm` beside the glue itself and returns the raw instance
 * exports, whose one member this worker names is linear memory. Calling the
 * initialiser with no argument is the default relative resolution, so the
 * shell names one URL and the pair travels together.
 */
async function loadModule(moduleUrl: string): Promise<WorkerVideoModule> {
  const namespace = (await import(/* @vite-ignore */ moduleUrl)) as Record<
    string,
    unknown
  >;
  const initialiser = namespace.default as () => Promise<{ memory: WebAssembly.Memory }>;
  const instanceExports = await initialiser();
  return {
    memory: instanceExports.memory,
    install_panic_hook: namespace.install_panic_hook as VideoModuleExports["install_panic_hook"],
    ocelli_version: namespace.ocelli_version as VideoModuleExports["ocelli_version"],
    bindCpuCanvas: namespace.bindCpuCanvas as VideoModuleExports["bindCpuCanvas"],
    resizeCpuCanvas: namespace.resizeCpuCanvas as VideoModuleExports["resizeCpuCanvas"],
    publishCpuColor: namespace.publishCpuColor as VideoModuleExports["publishCpuColor"],
    publishCpuConvertedRgb: namespace.publishCpuConvertedRgb as VideoModuleExports["publishCpuConvertedRgb"],
    alloc: namespace.alloc as VideoModuleExports["alloc"],
    bulk_ticket: namespace.bulk_ticket as VideoModuleExports["bulk_ticket"],
    release_bulk: namespace.release_bulk as VideoModuleExports["release_bulk"],
    apply_commands: namespace.apply_commands as VideoModuleExports["apply_commands"],
    copy_state: namespace.copy_state as VideoModuleExports["copy_state"],
    // The video route never commits a caller frame, so the session's
    // commit entry is refused by name rather than silently absent.
    commit_frame: (): number => 0,
    video_open: namespace.video_open as VideoModuleExports["video_open"],
    video_open_input: namespace.video_open_input as VideoModuleExports["video_open_input"],
    video_show: namespace.video_show as VideoModuleExports["video_show"],
    video_query: namespace.video_query as VideoModuleExports["video_query"],
    ...(Object.hasOwn(namespace, "video_open_folder")
      ? { video_open_folder: namespace.video_open_folder as FolderVideoModule["video_open_folder"] } : {}),
    ...(Object.hasOwn(namespace, "video_show_folder")
      ? { video_show_folder: namespace.video_show_folder as FolderVideoModule["video_show_folder"] } : {}),
    video_error: namespace.video_error as VideoModuleExports["video_error"],
    video_error_code: namespace.video_error_code as VideoModuleExports["video_error_code"],
    video_metadata: namespace.video_metadata as VideoModuleExports["video_metadata"],
    video_release: namespace.video_release as VideoModuleExports["video_release"],
    drain_events: namespace.drain_events as VideoModuleExports["drain_events"],
  };
}

function hasFolderEntries(module: WorkerVideoModule): module is WorkerVideoModule & FolderVideoModule {
  return typeof module.video_open_folder === "function" && typeof module.video_show_folder === "function";
}
function postFolder(response: FolderVideoWorkerResponse): void { self.postMessage(response); }

async function startFolder(moduleUrl: string): Promise<void> {
  if (started) {
    if (!folderMode) postFolder({ type: "folderStartFailed", code: 0, error: "the worker already has a library destination" });
    return;
  }
  started = true; folderMode = true;
  try {
    const module = await loadModule(moduleUrl);
    module.install_panic_hook();
    if (folderRetired) { module.video_release(); return; }
    if (!hasFolderEntries(module)) throw new TypeError("the module has no Folder destination");
    // alloc lazily creates the existing native video Session. No canvas or
    // second module/decoder is needed for the worker-to-native plane route.
    folderWorker = new FolderVideoWorker(module, postFolder);
    postFolder({ type: "folderReady", version: module.ocelli_version() });
  } catch {
    if (!folderRetired) postFolder({ type: "folderStartFailed", code: 0, error: "the Folder video worker could not start" });
  }
}
function retireFolder(code: number): void {
  folderRetired = true;
  const worker = folderWorker; folderWorker = null;
  worker?.close(code);
}
function folderCommandFailure(id: number): void {
  postFolder({ type: "folderCommandFailed", id: Number.isSafeInteger(id) && id >= 1 ? id : 0,
    code: 0, error: "the Folder video command could not be processed" });
}

async function start(request: Extract<VideoWorkerCommand, { type: "start" }>): Promise<void> {
  if (started) {
    return;
  }
  started = true;
  try {
    const module = await loadModule(request.moduleUrl);
    module.install_panic_hook();
    module.bindCpuCanvas(request.canvas, request.cssWidth, request.cssHeight, request.dpr);
    glue = module;
    // The ready reply carries the actual native presentation read from the
    // 96-byte state block, so a loaded fresh video session reports its own
    // 128/256 off without a second TypeScript default. A malformed
    // readback is omitted and the shell's getter stays null.
    const state = readViewportState(module.copy_state());
    const presentation = state === null ? null : presentationReadback(state);
    post({
      type: "ready",
      version: module.ocelli_version(),
      device: [request.canvas.width, request.canvas.height],
      ...(presentation === null ? {} : { presentation }),
    });
  } catch (cause) {
    post({
      type: "startFailed",
      error: cause instanceof Error ? cause.message : String(cause),
    });
  }
}

async function open(request: Extract<VideoWorkerCommand, { type: "open" }>): Promise<void> {
  if (glue === null) {
    post({ type: "opened", id: request.id, intent: request.intent, ok: false, code: 0, error: "the video worker is not started" });
    return;
  }
  const bytes = new Uint8Array(request.input.bytes);
  // Empty but attached bytes are a valid byte shape whose malformed
  // content is the native provider's refusal, so they must reach the
  // native open as a real owned bulk slot: `Session.alloc(0)` is
  // supported and its empty slot takes a real nonzero ticket, and
  // `claim_owned_bytes` accepts an exact length of zero and stamps the
  // shared intent before any parsing. Bypassing the native open on an
  // empty input would issue no intent at all, so a newer empty malformed
  // Part10 body could not retire a held older candidate. The ordinary
  // nonempty copy stays on the shared helper.
  let ticket: number;
  if (bytes.byteLength === 0) {
    const ptr = glue.alloc(0);
    if (ptr === 0) {
      post({
        type: "opened",
        id: request.id,
        intent: request.intent,
        ok: false,
        code: 0,
        error: "the empty video input's owned bulk allocation was refused",
      });
      return;
    }
    ticket = glue.bulk_ticket();
    if (ticket === 0) {
      post({
        type: "opened",
        id: request.id,
        intent: request.intent,
        ok: false,
        code: 0,
        error: "the empty video input's owned bulk ticket was refused",
      });
      return;
    }
  } else {
    ticket = holdSessionBytes(glue, bytes, heldTicket);
    heldTicket = 0;
    if (ticket === 0) {
      post({
        type: "opened",
        id: request.id,
        intent: request.intent,
        ok: false,
        code: 0,
        error: "the stream bytes did not fit the video worker's bulk slot",
      });
      return;
    }
  }
  // The slot is consumed by `video_open_input` whatever it decides, so the
  // ticket is not released again here. Kind 0 is the raw stream, whose UID
  // and Bits Stored travel; kind 1 is the Part 10 instance, whose
  // auxiliaries are empty and zero because the parsed body supplies its
  // own; kind 2 is the owned DICOMweb envelope, whose auxiliaries are
  // empty and zero because the envelope's bounded context supplies the
  // identity. The envelope's one bulk slot and one native intent are the
  // same transaction the other kinds use: no second ticket, no global
  // metadata reconstruction and no other result channel.
  let kind: number;
  let uid = "";
  let bitsStored = 0;
  if (request.input.kind === "stream") {
    kind = 0;
    uid = request.input.uid;
    bitsStored = request.input.bitsStored;
  } else if (request.input.kind === "instance") {
    kind = 1;
  } else {
    kind = 2;
  }
  let outcomeBytes: Uint8Array;
  try {
    outcomeBytes = await glue.video_open_input(ticket, bytes.byteLength, kind, uid, bitsStored);
  } catch (cause) {
    post({
      type: "opened",
      id: request.id,
      intent: request.intent,
      ok: false,
      code: 0,
      error: cause instanceof Error ? cause.message : String(cause),
    });
    return;
  }
  let outcome: NativeVideoOutcome;
  try {
    outcome = readNativeVideoOutcome(outcomeBytes);
  } catch (cause) {
    post({
      type: "opened",
      id: request.id,
      intent: request.intent,
      ok: false,
      code: 0,
      error: cause instanceof Error ? cause.message : String(cause),
    });
    return;
  }
  if (outcome.accepted && outcome.epoch !== undefined) {
    // The worker's accepted epoch is this operation's own result's actual
    // native value, set at install. A newer candidate may already have
    // replaced it by the time this reply is posted; the shell orders
    // adoptions by its own issued intents, not by this field.
    acceptedEpoch = outcome.epoch;
    // The old bitmap may remain visible, but is no accepted frame of the new source.
    canvasRevision += 1;
    presentedIndex = null;
    // A successful new source open permits the normal live presentation
    // producer again. The presentation fence stays: request ids increase,
    // so only a replay can sit at or below it.
    presentationRetired = false;
    post({
      type: "opened",
      id: request.id,
      intent: request.intent,
      ok: true,
      epoch: outcome.epoch,
      metadata: outcome.metadata as Uint8Array,
    });
    return;
  }
  if (outcome.accepted) {
    post({
      type: "opened",
      id: request.id,
      intent: request.intent,
      ok: false,
      code: 0,
      error: "the video open result carried no epoch",
    });
    return;
  }
  // The refusal is this operation's own, from the operation-local result.
  // The global exports are never read after the await: a newer operation
  // may already have changed the last-error they describe.
  const response: VideoWorkerOpened = {
    type: "opened",
    id: request.id,
    intent: request.intent,
    ok: false,
    code: outcome.code,
    ...(outcome.error === undefined ? {} : { error: outcome.error }),
  };
  post(response);
}

/**
 * Select one sample in the session's own stack before its show.
 *
 * `commit_selected_frame` commits under the viewport's own selection, so
 * the selection is a command-down concern and this adapter owns it. The
 * current selection is read from the session's copied state each time,
 * never tracked beside it, so a refused show that already moved the
 * selection cannot drift a second model away from the truth. A zero
 * returns when the selection already sits on the target.
 */
async function select(module: VideoModuleExports, index: number): Promise<number> {
  const state = readViewportState(module.copy_state());
  const current = state?.sliceIndex ?? 0;
  if (current === index) {
    return 0;
  }
  const packed = packCommands(VIDEO_SESSION_VIEWPORT, [{ kind: "Scroll", step: index - current }]);
  const applied = writeCommands(module, sessionCommandSink(module), packed);
  return applied === 1 ? 0 : applied;
}

async function show(request: Extract<VideoWorkerCommand, { type: "show" }>): Promise<void> {
  if (glue === null) {
    post({ type: "shown", id: request.id, index: request.index, ok: false, code: 0, error: "the video worker is not started", events: null, canvasRevision, presentedIndex });
    return;
  }
  // Source qualification first, D1's command rule: a show whose epoch
  // differs from the worker's actual accepted epoch is refused before any
  // selection command, before any decode and before any state change. The
  // refusal deliberately precedes the select(): a stale show reaching
  // select() would Scroll the new source's stack under the old belief,
  // because the session selection survives stack replacement.
  if (request.epoch !== acceptedEpoch) {
    post({
      type: "shown",
      id: request.id,
      index: request.index,
      ok: false,
      code: 16,
      error: "the frame belongs to a source that is no longer the accepted one",
      events: null,
      canvasRevision,
      presentedIndex,
    });
    return;
  }
  // The selection moves first, and it moves even when the show that follows
  // is refused: the visible frame stays, the selection is the session's own
  // truth, and the next seek reads it back rather than assuming.
  const selected = await select(glue, request.index);
  if (selected !== 0) {
    post({
      type: "shown",
      id: request.id,
      index: request.index,
      ok: false,
      code: 0,
      error: "the video worker could not select the sample",
      events: null,
      canvasRevision,
      presentedIndex,
    });
    return;
  }
  // Re-qualify after the select await, immediately before `video_show`'s
  // synchronous prefix of plan, generation and wait registration, so no
  // install interleave sits between the check and the show.
  if (request.epoch !== acceptedEpoch) {
    post({
      type: "shown",
      id: request.id,
      index: request.index,
      ok: false,
      code: 16,
      error: "the frame belongs to a source that is no longer the accepted one",
      events: null,
      canvasRevision,
      presentedIndex,
    });
    return;
  }
  let accepted: number;
  try {
    accepted = await glue.video_show(request.index);
  } catch (cause) {
    post({
      type: "shown",
      id: request.id,
      index: request.index,
      ok: false,
      code: 0,
      error: cause instanceof Error ? cause.message : String(cause),
      events: null,
      canvasRevision,
      presentedIndex,
    });
    return;
  }
  if (accepted === 1) {
    // One draw per commit. The converted route's own presentation draws the
    // committed samples with the final byte sink as the only clip. A
    // refused, false or thrown draw publishes nothing and settles by name,
    // so a broken canvas never reads as a shown frame.
    try {
      const published = glue.publishCpuConvertedRgb();
      if (published === false) {
        // The publisher's explicit false after an accepted commit is the
        // no-publication result: no blit and no native acceptance. It
        // rides back through this same failed-publication path under its
        // own named refusal: no successful-publication revision, no
        // requested-index claim, no ring drain, and the actually earlier
        // association is retained as the failed show leaves it.
        post({
          type: "shown",
          id: request.id,
          index: request.index,
          ok: false,
          code: 0,
          error: "the committed frame was not published",
          events: null,
          canvasRevision,
          presentedIndex,
        });
        return;
      }
    } catch (cause) {
      post({
        type: "shown",
        id: request.id,
        index: request.index,
        ok: false,
        code: 0,
        error: cause instanceof Error ? cause.message : String(cause),
        events: null,
        canvasRevision,
        presentedIndex,
      });
      return;
    }
    canvasRevision += 1;
    presentedIndex = request.index;
    post({ type: "shown", id: request.id, index: request.index, ok: true,
      events: drainRingBytes(glue), canvasRevision, presentedIndex });
    return;
  }
  // A refused show publishes nothing. The last visible frame stays, and the
  // refusal rides back by name for the retry.
  const error = glue.video_error();
  const response: VideoWorkerShown = {
    type: "shown",
    id: request.id,
    index: request.index,
    ok: false,
    code: glue.video_error_code(),
    ...(error === undefined ? {} : { error }),
    events: null,
    canvasRevision,
    presentedIndex,
  };
  post(response);
}

/**
 * The presentation state one copied state block carries, the native
 * owner's own pair and explicit invert. A readback whose pair is not
 * finite is malformed: null, so neither a getter nor a publication claim
 * is created from it.
 */
function presentationReadback(state: ViewportReadback): VideoPresentationState | null {
  if (!Number.isFinite(state.voiCenter) || !Number.isFinite(state.voiWidth)) {
    return null;
  }
  return {
    centre: state.voiCenter,
    width: state.voiWidth,
    invert: (state.flags & FLAG_INVERT) === FLAG_INVERT,
  };
}

/**
 * Apply one private presentation batch, the coordinator library grant of
 * 2026-11-17.
 *
 * The handler applies, copies and draws synchronously, without an await
 * between the steps: the packed batch goes through the existing owned
 * command sink, the operation's actual centre, width and invert are copied
 * from the native state block, and only a matching current source epoch
 * attempts the retained converted draw. There is no video_show, no decode,
 * no scroll, no metadata adoption and no synthetic frame callback for a
 * choice.
 */
function presentation(request: Extract<VideoWorkerCommand, { type: "presentation" }>): void {
  if (glue === null) {
    post({
      type: "presentationSettled",
      id: request.id,
      ok: false,
      code: 0,
      error: "the video worker is not started",
      presentation: null,
      canvasRevision,
      presentedIndex,
      events: null,
    });
    return;
  }
  // Terminal before retired before fence: a terminal path refuses this
  // command path with code 0, a producer retired by release with 17, and a
  // replayed packet with Superseded 16. None of the three applies anything
  // or draws, and none advances the fence or touches the canvas state.
  if (presentationTerminal) {
    post({
      type: "presentationSettled",
      id: request.id,
      ok: false,
      code: 0,
      error: "the video worker failed before this presentation arrived",
      presentation: null,
      canvasRevision,
      presentedIndex,
      events: null,
    });
    return;
  }
  if (presentationRetired) {
    post({
      type: "presentationSettled",
      id: request.id,
      ok: false,
      code: 17,
      error: "the video was released before this presentation arrived",
      presentation: null,
      canvasRevision,
      presentedIndex,
      events: null,
    });
    return;
  }
  if (request.id <= lastAcceptedPresentationId) {
    post({
      type: "presentationSettled",
      id: request.id,
      ok: false,
      code: 16,
      error: "a later presentation was already accepted",
      presentation: null,
      canvasRevision,
      presentedIndex,
      events: null,
    });
    return;
  }
  let applied: number;
  try {
    applied = writeCommands(glue, sessionCommandSink(glue), new Uint8Array(request.commands));
  } catch (cause) {
    post({
      type: "presentationSettled",
      id: request.id,
      ok: false,
      code: 0,
      error: cause instanceof Error ? cause.message : String(cause),
      presentation: null,
      canvasRevision,
      presentedIndex,
      events: null,
    });
    return;
  }
  if (applied === 0) {
    // Count zero refuses with code 0 and no accepted-choice or canvas
    // mutation: the previous owner and association are preserved, and the
    // fence does not advance.
    post({
      type: "presentationSettled",
      id: request.id,
      ok: false,
      code: 0,
      error: "the presentation batch was refused by the session",
      presentation: null,
      canvasRevision,
      presentedIndex,
      events: null,
    });
    return;
  }
  // The choice is accepted: record the fence, advance the existing canvas
  // revision and null the bitmap association without clearing physical
  // pixels. This logical invalidation has the same role as source adoption
  // and does not claim a repaint. The expected count was one or two.
  lastAcceptedPresentationId = request.id;
  canvasRevision += 1;
  presentedIndex = null;
  // The operation's actual centre, width and invert, copied from the
  // native state. No second pair is captured for a later decoder copy.
  const state = readViewportState(glue.copy_state());
  const readback = state === null ? null : presentationReadback(state);
  // A presentation choice belongs to the viewport, so a source-epoch
  // mismatch does not undo or refuse the valid choice: only the draw is
  // qualified. A missing committed frame accepts the choice without
  // publication, and a held future frame reads the current owner when its
  // real draw occurs.
  let repaint = false;
  let publicationError: string | undefined;
  if (request.epoch === acceptedEpoch) {
    try {
      const published = glue.publishCpuConvertedRgb();
      if (published === true) {
        repaint = true;
      } else if (published !== false) {
        // An older supplied module that returns undefined is a named code 0
        // publication error, never a claimed repaint.
        publicationError = "the converted publication did not report a boolean";
      }
    } catch (cause) {
      publicationError = cause instanceof Error ? cause.message : String(cause);
    }
  }
  if (repaint) {
    // A confirmed repaint advances the revision again and records the
    // actual native selected index.
    canvasRevision += 1;
    presentedIndex = readViewportState(glue.copy_state())?.sliceIndex ?? null;
  }
  post({
    type: "presentationSettled",
    id: request.id,
    ok: true,
    presentation: readback,
    canvasRevision,
    presentedIndex,
    events: repaint ? drainRingBytes(glue) : null,
    ...(publicationError === undefined ? {} : { code: 0, error: publicationError }),
  });
}

function drainRingBytes(module: VideoModuleExports): ArrayBuffer | null {
  const copied = module.drain_events();
  if (copied.byteLength === 0) {
    return null;
  }
  const copy = new Uint8Array(copied.byteLength);
  copy.set(copied);
  return copy.buffer;
}

// An additive uncaught-error observation marks the presentation command
// path terminal with code 0. It never swallows the real error: the error
// event still reaches the shell's own onerror handler, and no native
// release is called. It gates no open or show: the late native open
// acceptance the worker-error control permits stays allowed. A fresh
// worker is required for a fresh public lifetime.
self.addEventListener?.("error", () => {
  presentationTerminal = true;
  retireFolder(0);
});
self.addEventListener?.("messageerror", () => {
  presentationTerminal = true;
  retireFolder(0);
});

/**
 * Observe the accepted physical association without touching native selection,
 * decoder history, presentation ownership or the event ring. Native separately
 * qualifies its actual Session commitment. No await overlaps the bulk owner.
 */
function query(request: Extract<VideoWorkerCommand, { type: "query" }>): void {
  const refuse = (code: number): void => {
    post({ type: "querySettled", id: request.id, readback: null, code });
  };
  const module = glue;
  if (presentationTerminal) { refuse(0); return; }
  if (presentationRetired) { refuse(VIDEO_ERROR_CODES.Released); return; }
  if (module === null) { refuse(VIDEO_ERROR_CODES.QueryUnavailable); return; }
  let ownedTicket = 0;
  try {
    const inspection = inspectVideoQueryPacket(request.commands);
    const target = inspection.records[0];
    if (target === undefined || request.id !== target.requestId) { refuse(0); return; }
    if (target.epoch !== acceptedEpoch || target.revision !== canvasRevision) {
      refuse(VIDEO_ERROR_CODES.Superseded); return;
    }
    if (presentedIndex === null) { refuse(VIDEO_ERROR_CODES.QueryUnavailable); return; }
    if (target.frame !== presentedIndex) { refuse(VIDEO_ERROR_CODES.Superseded); return; }

    let readback: ArrayBuffer | null = null;
    const sink: CommandSink = {
      alloc(length) {
        const pointer = module.alloc(length);
        if (pointer !== 0) ownedTicket = module.bulk_ticket();
        return pointer;
      },
      allocationTicket: () => ownedTicket,
      apply_commands: () => 0,
      applyAllocated(ticket, length) {
        const native = module.video_query(ticket, length);
        if (!(native instanceof Uint8Array) || native.byteLength < 12 ||
            native.byteLength > VIDEO_QUERY_READBACK_MAX_BYTES) {
          throw new Error("the native query readback has an unusable length");
        }
        // Copy before release or any other allocating native call. This is an
        // owned bindgen result, never a newly constructed wasm memory view.
        readback = native.slice().buffer;
        return 1;
      },
      releaseAllocated(ticket) {
        module.release_bulk(ticket);
        if (ticket === ownedTicket) ownedTicket = 0;
      },
    };
    const applied = writeCommands(module, sink, new Uint8Array(request.commands));
    // Busy can return a native refusal without consuming our input. Normal
    // observation consumes it. A matching release is safe in either case and
    // cannot drop another operation's newer/foreign ticket.
    if (ownedTicket !== 0) {
      const ticket = ownedTicket; ownedTicket = 0;
      module.release_bulk(ticket);
    }
    if (applied === 0 || readback === null) { refuse(0); return; }
    post({ type: "querySettled", id: request.id, readback, code: 0 }, [readback]);
  } catch {
    if (ownedTicket !== 0) {
      const ticket = ownedTicket; ownedTicket = 0;
      try { module.release_bulk(ticket); } catch { /* Still report this observation's failure. */ }
    }
    // No caller/native exception text enters a query reply. A second transport
    // failure is allowed to reach the actual worker error boundary.
    refuse(0);
  }
}

self.onmessage = (event: MessageEvent<VideoWorkerCommand | FolderVideoWorkerCommand>) => {
  const request = event.data;
  if (request.type === "folderStart") { void startFolder(request.moduleUrl); return; }
  if (request.type === "folderOpen") {
    const worker = folderWorker;
    if (worker === null) folderCommandFailure(request.id);
    else void worker.open(request.id, request.destination).catch(() => folderCommandFailure(request.id));
    return;
  }
  if (request.type === "folderRetarget") {
    const worker = folderWorker;
    if (worker === null) folderCommandFailure(request.id);
    else {
      try { worker.retarget(request.id, request.want); }
      catch { folderCommandFailure(request.id); }
    }
    return;
  }
  if (request.type === "folderShow") {
    const worker = folderWorker;
    if (worker === null) folderCommandFailure(request.id);
    else void worker.show(request.id, request.want).catch(() => folderCommandFailure(request.id));
    return;
  }
  if (request.type === "folderRelease") {
    if (!Number.isSafeInteger(request.id) || request.id < 1) { folderCommandFailure(0); return; }
    try { retireFolder(VIDEO_ERROR_CODES.Released); }
    finally { postFolder({ type: "folderReleased", id: request.id }); }
    return;
  }
  if (folderMode) return;
  if (request.type === "start") {
    void start(request);
    return;
  }
  if (request.type === "open") {
    void open(request);
    return;
  }
  if (request.type === "show") {
    void show(request);
    return;
  }
  if (request.type === "query") {
    query(request);
    return;
  }
  if (request.type === "resize") {
    let changed = false;
    let error: string | undefined;
    let publicationError: string | undefined;
    // The epoch is qualified against the worker's actual accepted source.
    // A stale resize still applies the canvas extent, which is a property
    // of the canvas and not of the source. A changed extent physically
    // clears the bitmap whatever the epoch, so the clear is recorded
    // always; only the republish is guarded by the epoch, because the
    // remembered route belongs to the actual accepted source and a stale
    // resize must never redraw it. A changed extent under a stale epoch
    // therefore clears the bitmap exactly as any replacement already does
    // and draws nothing.
    const stale = request.epoch !== acceptedEpoch;
    try {
      changed = glue?.resizeCpuCanvas(request.cssWidth, request.cssHeight, request.dpr) === 1;
      if (changed) {
        // Clearing is an effect even if the epoch is stale and even if a
        // following publication refuses: the bitmap is physically gone.
        canvasRevision += 1;
        presentedIndex = null;
      }
      // A changed extent re-sized the bitmap, D7: the remembered converted
      // route is republished at the new device extent through the publish's
      // own transaction, whose stale generation check and failed-blit retry
      // stay. A stale epoch never reaches this publish.
      if (changed && glue !== null && !stale) {
        const published = glue.publishCpuConvertedRgb();
        if (published === false) {
          // The publisher's explicit false is no blit and no native
          // publication acceptance, D1: the changed extent's own clear
          // above is the resize's only effect. The association stays null,
          // no successful-publication revision follows, and the reply is
          // the failed publication under its own named refusal.
          publicationError = "the resized canvas could not be republished";
        } else {
          canvasRevision += 1;
          presentedIndex = readViewportState(glue.copy_state())?.sliceIndex ?? null;
        }
      }
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    }
    // The private acknowledgement qualifies the shell's presentation
    // claim by the resize's own geometry identity, D1: a refused resize
    // changed nothing, a changed resize that published cleared and
    // redrew the bitmap, and a changed resize whose publication failed
    // or answered false leaves the bitmap blank under the named refusal.
    // It never speaks for a frame choice. It stamps the worker's actual
    // accepted epoch, not an echo of the request, so a stale resize's
    // acknowledgement cannot read as the new source's own.
    const failure = error ?? publicationError;
    post({
      type: "presented",
      epoch: acceptedEpoch,
      geometry: request.geometry,
      ok: failure === undefined,
      changed,
      canvasRevision,
      presentedIndex,
      ...(failure === undefined ? {} : { error: failure }),
    });
    return;
  }
  if (request.type === "presentation") {
    presentation(request);
    return;
  }
  if (request.type === "release") {
    // The producer is retired before the release executes, so a late
    // command packet arriving while the release runs can neither apply nor
    // draw. A successful new source open permits the producer again.
    presentationRetired = true;
    glue?.video_release();
  }
};
