/** One Folder worker's source, native-want and owned transport lifecycle. */
/// <reference lib="webworker" />
import { holdSessionBytes } from "./bulk.js";
import type { SessionBulkExports } from "./bulk.js";
import { validDicomUid } from "./dicomweb.js";
import { readNativeVideoOutcome } from "./video-outcome.js";
import { VIDEO_ERROR_CODES } from "./video-protocol.js";
import { FolderUploadError, inspectFolderPlanes, sameFolderTuple, snapshotFolderDestination,
  snapshotFolderTuple, startFolderUpload } from "./video-folder.js";
import type { FolderVideoDestination, FolderVideoTuple, FolderVideoUpload } from "./video-folder.js";

export type FolderVideoWorkerCommand =
  | { readonly type: "folderStart"; readonly moduleUrl: string }
  | { readonly type: "folderOpen"; readonly id: number; readonly destination: FolderVideoDestination }
  | { readonly type: "folderShow"; readonly id: number; readonly want: FolderVideoTuple }
  | { readonly type: "folderRetarget"; readonly id: number; readonly want: FolderVideoTuple }
  | { readonly type: "folderRelease"; readonly id: number };

export type FolderVideoWorkerResponse =
  | { readonly type: "folderReady"; readonly version: string }
  | { readonly type: "folderStartFailed"; readonly code: 0; readonly error: string }
  | { readonly type: "folderOpened"; readonly id: number; readonly destination: FolderVideoDestination;
      readonly ok: boolean; readonly code: number; readonly error?: string;
      readonly epoch?: number; readonly metadata?: Uint8Array }
  | { readonly type: "folderShown"; readonly id: number; readonly want: FolderVideoTuple;
      readonly ok: boolean; readonly code: number; readonly error?: string }
  | { readonly type: "folderRetargeted"; readonly id: number; readonly want: FolderVideoTuple;
      readonly ok: boolean; readonly code: number; readonly error?: string }
  | { readonly type: "folderUploadTimeout"; readonly want: FolderVideoTuple; readonly reason: "upload-timeout" }
  | { readonly type: "folderReleased"; readonly id: number }
  | { readonly type: "folderCommandFailed"; readonly id: number; readonly code: 0; readonly error: string };

export interface FolderVideoModule extends SessionBulkExports {
  video_open_folder(ticket: number, length: number, uid: string, bitsStored: number,
    upload: (buffer: ArrayBuffer) => Promise<boolean>): Promise<Uint8Array>;
  video_show_folder(index: number, slot: number, issue: number): Promise<Uint8Array>;
  video_release(): void;
}

type FolderOpen = {
  readonly id: number;
  readonly destination: FolderVideoDestination;
  readonly abort: AbortController;
  readonly cancelled: Promise<never>;
  rejectCancel: (error: FolderUploadError) => void;
  reader: ReadableStreamDefaultReader<Uint8Array> | null;
  settled: boolean;
};
type AcceptedFolderSource = { readonly destination: FolderVideoDestination; readonly epoch: number };
type FolderShow = {
  readonly id: number;
  readonly source: AcceptedFolderSource;
  readonly want: FolderVideoTuple;
  upload: FolderVideoUpload | null;
  failure: FolderUploadError | null;
  settled: boolean;
};
const STREAM_CAP = 64 * 1024 * 1024;
function error(code: number, message: string): FolderUploadError { return new FolderUploadError(code, message); }
function validId(id: number): boolean { return Number.isSafeInteger(id) && id >= 1; }
function unsignedHeader(text: string | null, maximum: number): number {
  if (text === null || !/^(0|[1-9][0-9]*)$/.test(text)) throw error(0, "the native video stream headers are unusable");
  const value = Number(text);
  if (!Number.isSafeInteger(value) || value > maximum) throw error(0, "the native video stream headers are unusable");
  return value;
}
function discard(response: Response): void { void response.body?.cancel().catch(() => {}); }

/**
 * Owns no decoder or pixel cache. The supplied module is the existing Rust
 * producer in this worker. File/page/slot bind at open, and every show snapshots
 * the native reservation before any asynchronous producer or HTTP operation.
 */
export class FolderVideoWorker {
  readonly #module: FolderVideoModule;
  readonly #send: (response: FolderVideoWorkerResponse) => void;
  readonly #fetch: typeof fetch;
  #opening: FolderOpen | null = null;
  #accepted: AcceptedFolderSource | null = null;
  #show: FolderShow | null = null;
  #lastWant: FolderVideoTuple | null = null;
  #closedCode: number | null = null;

  constructor(module: FolderVideoModule, send: (response: FolderVideoWorkerResponse) => void, fetcher: typeof fetch = fetch) {
    this.#module = module; this.#send = send; this.#fetch = fetcher;
  }

  #settleOpen(open: FolderOpen, failure: FolderUploadError | null, epoch?: number, metadata?: Uint8Array): void {
    if (open.settled) return;
    open.settled = true;
    if (this.#opening === open) this.#opening = null;
    const reader = open.reader; open.reader = null;
    if (reader !== null) void reader.cancel().catch(() => {});
    open.abort.abort();
    this.#send({ type: "folderOpened", id: open.id, destination: open.destination, ok: failure === null,
      code: failure?.code ?? 0, ...(failure === null ? {} : { error: failure.message }),
      ...(epoch === undefined ? {} : { epoch }), ...(metadata === undefined ? {} : { metadata }) });
  }
  #cancelOpen(failure: FolderUploadError): void {
    const open = this.#opening;
    if (open === null) return;
    open.rejectCancel(failure);
    this.#settleOpen(open, failure);
  }
  #settleShow(show: FolderShow, failure: FolderUploadError | null): void {
    if (show.settled) return;
    show.settled = true;
    if (this.#show === show) this.#show = null;
    show.upload?.cancel(failure ?? error(16, "the completed folder upload was retired"));
    show.upload = null;
    this.#send({ type: "folderShown", id: show.id, want: show.want, ok: failure === null,
      code: failure?.code ?? 0, ...(failure === null ? {} : { error: failure.message }) });
  }
  #cancelShow(failure: FolderUploadError): void {
    const show = this.#show;
    if (show !== null) this.#settleShow(show, failure);
  }

  #retireSource(failure: FolderUploadError): void {
    this.#accepted = null; this.#lastWant = null;
    try { this.#cancelOpen(failure); }
    finally {
      try { this.#cancelShow(failure); }
      finally { this.#module.video_release(); }
    }
  }

  /** File replacement releases the former worker source before retrieval. */
  async open(id: number, destination: FolderVideoDestination): Promise<void> {
    let captured: FolderVideoDestination;
    try { captured = snapshotFolderDestination(destination); }
    catch { throw error(0, "the folder video destination is unusable"); }
    if (!validId(id)) throw error(0, "the folder video request id is unusable");
    if (this.#closedCode !== null) {
      this.#send({ type: "folderOpened", id, destination: captured, ok: false, code: this.#closedCode,
        error: this.#closedCode === 17 ? "the folder worker was released" : "the folder worker failed" });
      return;
    }
    try { this.#retireSource(error(16, "a newer folder source was requested")); }
    catch {
      this.#send({ type: "folderOpened", id, destination: captured, ok: false, code: 0, error: "the previous folder source could not be released" });
      return;
    }
    let rejectCancel: (failure: FolderUploadError) => void = () => {};
    const cancelled = new Promise<never>((_resolve, reject) => { rejectCancel = reject; });
    const open: FolderOpen = { id, destination: captured, abort: new AbortController(), cancelled,
      rejectCancel, reader: null, settled: false };
    this.#opening = open;
    try {
      const fetcher = this.#fetch;
      const retrieval = fetcher("/video-stream", { method: "POST", headers: {
        "X-Ocelli-File": captured.file, "X-Ocelli-Page": captured.page }, signal: open.abort.signal });
      const stream = Promise.resolve(retrieval).then(response => this.#readStream(open, response));
      const encoded = await Promise.race([stream, cancelled]);
      if (open.settled || this.#opening !== open || this.#closedCode !== null) return;
      const ticket = holdSessionBytes(this.#module, encoded.bytes, 0);
      if (ticket === 0) throw error(0, "the native video stream did not fit its owned bulk slot");
      let native: Promise<Uint8Array>;
      try {
        native = this.#module.video_open_folder(ticket, encoded.bytes.byteLength, encoded.uid, encoded.bitsStored,
          buffer => this.#upload(captured, buffer));
      } catch {
        if (this.#module.bulk_ticket() === ticket) this.#module.release_bulk(ticket);
        throw error(0, "the folder source could not enter the native producer");
      } finally {
        // The resolved stream promise also owns this object. Clear its bytes
        // before awaiting decoder support, not just this local reference.
        encoded.bytes = new Uint8Array(0);
      }
      let outcome: Uint8Array;
      try { outcome = await Promise.race([native, cancelled]); }
      finally {
        if (this.#module.bulk_ticket() === ticket) this.#module.release_bulk(ticket);
      }
      if (open.settled || this.#opening !== open || this.#closedCode !== null) return;
      const result = readNativeVideoOutcome(outcome);
      if (!result.accepted || result.epoch === undefined || result.metadata === undefined) {
        throw error(result.code, result.error ?? "the folder video source was refused");
      }
      this.#accepted = { destination: captured, epoch: result.epoch };
      this.#settleOpen(open, null, result.epoch, result.metadata);
    } catch (failure) {
      if (open.settled) return;
      this.#settleOpen(open, failure instanceof FolderUploadError ? failure : error(0, "the folder video source could not be opened"));
    }
  }

  async #readStream(open: FolderOpen, response: Response): Promise<{ bytes: Uint8Array; uid: string; bitsStored: number }> {
    if (open.settled || this.#opening !== open || this.#closedCode !== null) { discard(response); throw error(16, "the folder source retrieval was retired"); }
    if (response.status !== 200) {
      discard(response);
      throw error(response.status === 410 ? 17 : response.status === 409 ? 16 : response.status === 503 ? 14 : 0,
        "the native video stream was refused");
    }
    let length: number, bitsStored: number;
    const uid = response.headers.get("X-Ocelli-Video-Uid");
    try {
      length = unsignedHeader(response.headers.get("Content-Length"), STREAM_CAP);
      bitsStored = unsignedHeader(response.headers.get("X-Ocelli-Video-Bits-Stored"), 65535);
      if (length === 0 || uid === null || !validDicomUid(uid)) throw error(0, "the native video stream headers are unusable");
    } catch (failure) { discard(response); throw failure; }
    const reader = response.body?.getReader();
    if (reader === undefined) throw error(0, "the native video stream body is unavailable");
    open.reader = reader;
    let used = 0, complete = false;
    try {
      const bytes = new Uint8Array(length);
      for (;;) {
        const part = await reader.read();
        if (open.settled || this.#opening !== open || this.#closedCode !== null) throw error(16, "the folder source retrieval was retired");
        if (part.done) { complete = true; break; }
        if (part.value.byteLength > bytes.byteLength - used) throw error(0, "the native video stream length is unusable");
        bytes.set(part.value, used); used += part.value.byteLength;
      }
      if (used !== length) throw error(0, "the native video stream length is unusable");
      return { bytes, uid, bitsStored };
    } finally {
      if (!complete) void reader.cancel().catch(() => {});
      reader.releaseLock();
      if (open.reader === reader) open.reader = null;
    }
  }

  /** Shared source and high-water policy for actual show and no-decode retarget. */
  #qualifyWant(want: FolderVideoTuple): AcceptedFolderSource {
    if (this.#closedCode !== null) {
      throw error(this.#closedCode, this.#closedCode === 17 ? "the folder worker was released" : "the folder worker failed");
    }
    const source = this.#accepted;
    if (source === null || source.epoch !== want.epoch || source.destination.file !== want.file ||
        source.destination.page !== want.page || source.destination.slot !== want.slot) {
      throw error(16, "the folder show does not belong to the accepted source");
    }
    if (this.#lastWant !== null && (want.issue < this.#lastWant.issue ||
        (want.issue === this.#lastWant.issue && !sameFolderTuple(want, this.#lastWant)))) {
      throw error(16, "the folder show is older than the current native want");
    }
    return source;
  }

  /** Update JS intent only. Native want admission remains the page's separate operation. */
  retarget(id: number, input: FolderVideoTuple): void {
    const want = snapshotFolderTuple(input);
    if (!validId(id)) throw error(0, "the folder video request id is unusable");
    try { this.#qualifyWant(want); }
    catch (failure) {
      if (!(failure instanceof FolderUploadError)) throw failure;
      this.#send({ type: "folderRetargeted", id, want, ok: false, code: failure.code, error: failure.message });
      return;
    }
    this.#lastWant = want;
    this.#cancelShow(error(16, "a newer folder frame was requested"));
    this.#send({ type: "folderRetargeted", id, want, ok: true, code: 0 });
  }

  async show(id: number, input: FolderVideoTuple): Promise<void> {
    const want = snapshotFolderTuple(input);
    if (!validId(id)) throw error(0, "the folder video request id is unusable");
    const refuse = (failure: FolderUploadError): void => {
      this.#send({ type: "folderShown", id, want, ok: false, code: failure.code, error: failure.message });
    };
    let source: AcceptedFolderSource;
    try { source = this.#qualifyWant(want); }
    catch (failure) {
      if (!(failure instanceof FolderUploadError)) throw failure;
      refuse(failure); return;
    }
    this.#lastWant = want;
    this.#cancelShow(error(16, "a newer folder frame was requested"));
    const show: FolderShow = { id, want, source, upload: null, failure: null, settled: false };
    this.#show = show;
    try {
      const bytes = await this.#module.video_show_folder(want.sample, want.slot, want.issue);
      if (show.settled || this.#show !== show || this.#accepted !== source || this.#closedCode !== null) return;
      const result = readNativeVideoOutcome(bytes, "settlement");
      this.#settleShow(show, result.accepted ? null : show.failure ?? error(result.code, result.error ?? "the folder frame was refused"));
    } catch (failure) {
      if (!show.settled) this.#settleShow(show, show.failure ?? (failure instanceof FolderUploadError
        ? failure : error(0, "the folder frame could not be produced")));
    }
  }

  #upload(destination: FolderVideoDestination, buffer: ArrayBuffer): Promise<boolean> {
    try {
      const envelope = inspectFolderPlanes(buffer);
      const show = this.#show;
      if (this.#closedCode !== null || show === null || show.source !== this.#accepted ||
          show.source.destination !== destination || destination.slot !== envelope.slot ||
          show.want.issue !== envelope.issue || show.want.sample !== envelope.sample || show.want.epoch !== envelope.epoch ||
          show.upload !== null) throw error(16, "the copied folder frame no longer owns its native want");
      const upload = startFolderUpload(buffer, show.want, this.#fetch, want => {
        if (!show.settled && this.#show === show) this.#send({ type: "folderUploadTimeout", want, reason: "upload-timeout" });
      });
      show.upload = upload;
      return upload.result.catch((failure: unknown) => {
        show.failure = failure instanceof FolderUploadError ? failure : error(9, "the folder upload transport failed");
        throw show.failure;
      });
    } catch (failure) {
      return Promise.reject(failure instanceof FolderUploadError ? failure : error(0, "the copied folder frame is unusable"));
    }
  }

  close(code: number = VIDEO_ERROR_CODES.Released): void {
    if (this.#closedCode !== null) return;
    this.#closedCode = code;
    this.#retireSource(error(code, code === 17 ? "the folder worker was released" : "the folder worker failed"));
  }
}
