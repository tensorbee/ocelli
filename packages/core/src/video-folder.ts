/**
 * Private Folder plane transport, F-241.
 *
 * The existing Rust producer supplies one already closed frame's prefixed
 * ArrayBuffer. This module checks its scalar envelope and sends that SAME
 * buffer to the native held-frame owner. It never converts or retains pixels.
 * A deadline bounds settlement even when a transport ignores its owned abort.
 */
import { VIDEO_ERROR_CODES } from "./video-protocol.js";

export const FOLDER_VIDEO_HEADER_BYTES = 48;
export const FOLDER_VIDEO_UPLOAD_TIMEOUT_MS = 15_000;
const MAGIC = 0x3146564f;
const PIXEL_CEILING = Math.floor(64 * 1024 * 1024 / 12);
const ACK_MAX_BYTES = 512;

export interface FolderVideoDestination {
  readonly file: string;
  readonly page: string;
  readonly slot: number;
}
export interface FolderVideoTuple extends FolderVideoDestination {
  readonly issue: number;
  readonly sample: number;
  readonly epoch: number;
}
export interface FolderPlaneEnvelope {
  readonly issue: number;
  readonly slot: number;
  readonly sample: number;
  readonly epoch: number;
  readonly format: 1 | 2 | 3;
  readonly columns: number;
  readonly rows: number;
  readonly payloadLength: number;
}
export class FolderUploadError extends Error {
  constructor(readonly code: number, message: string) {
    super(message);
    this.name = "FolderUploadError";
  }
}
function invalid(): never {
  throw new FolderUploadError(0, "the folder video transport input is unusable");
}
function u32(value: number): boolean {
  return Number.isInteger(value) && value >= 0 && value <= 0xffffffff;
}
export function snapshotFolderDestination(destination: FolderVideoDestination): FolderVideoDestination {
  const { file, page, slot } = destination;
  if (typeof file !== "string" || typeof page !== "string" ||
      !/^(0|[1-9a-f][0-9a-f]{0,15})\.(0|[1-9a-f][0-9a-f]{0,15})$/.test(file) ||
      !/^[0-9a-f]{32}$/.test(page) || !u32(slot) || slot > 8) invalid();
  return Object.freeze({ file, page, slot });
}
export function snapshotFolderTuple(input: FolderVideoTuple): FolderVideoTuple {
  try {
    const destination = snapshotFolderDestination(input);
    const { issue, sample, epoch } = input;
    if (!Number.isSafeInteger(issue) || issue < 1 || !u32(sample) || !u32(epoch) || epoch === 0) invalid();
    return Object.freeze({ ...destination, issue, sample, epoch });
  } catch {
    return invalid();
  }
}
export function sameFolderTuple(left: FolderVideoTuple, right: FolderVideoTuple): boolean {
  return left.file === right.file && left.page === right.page && left.slot === right.slot &&
    left.issue === right.issue && left.sample === right.sample && left.epoch === right.epoch;
}

/** Inspect a native-produced envelope without copying its plane payload. */
export function inspectFolderPlanes(buffer: ArrayBuffer): FolderPlaneEnvelope {
  try {
    if (!(buffer instanceof ArrayBuffer) || buffer.byteLength < FOLDER_VIDEO_HEADER_BYTES) invalid();
    const view = new DataView(buffer);
    if (view.getUint32(0, true) !== MAGIC || view.getUint32(4, true) !== 1 ||
        view.getUint32(44, true) !== 0) invalid();
    const wireIssue = view.getBigUint64(8, true);
    if (wireIssue < 1n || wireIssue > BigInt(Number.MAX_SAFE_INTEGER)) invalid();
    const issue = Number(wireIssue), slot = view.getUint32(16, true), sample = view.getUint32(20, true);
    const format = view.getUint32(24, true), columns = view.getUint32(28, true), rows = view.getUint32(32, true);
    const payloadLength = view.getUint32(36, true), epoch = view.getUint32(40, true);
    if (slot > 8 || epoch === 0 || (format !== 1 && format !== 2 && format !== 3) ||
        columns === 0 || rows === 0 || columns % 2 !== 0 || rows % 2 !== 0 || columns > 65536) invalid();
    const pixels = columns * rows;
    if (pixels > PIXEL_CEILING || payloadLength !== pixels * (format === 3 ? 3 : 1.5) ||
        buffer.byteLength !== FOLDER_VIDEO_HEADER_BYTES + payloadLength) invalid();
    return Object.freeze({ issue, slot, sample, epoch, format, columns, rows, payloadLength });
  } catch {
    return invalid();
  }
}

async function readAcknowledgement(
  response: Response,
  expected: FolderVideoTuple,
  ownReader: (reader: ReadableStreamDefaultReader<Uint8Array> | null) => void,
): Promise<boolean> {
  if (response.status !== 200) {
    void response.body?.cancel().catch(() => {});
    const code = response.status === 409 ? VIDEO_ERROR_CODES.Superseded
      : response.status === 410 ? VIDEO_ERROR_CODES.Released
      : response.status === 413 ? VIDEO_ERROR_CODES.CodedSize
      : response.status === 503 ? VIDEO_ERROR_CODES.Busy
      : response.status === 400 ? VIDEO_ERROR_CODES.Format : VIDEO_ERROR_CODES.Decoder;
    throw new FolderUploadError(code, "the native folder video upload was refused");
  }
  const value = await readFolderJson(response, ACK_MAX_BYTES, ownReader);
  if (typeof value !== "object" || value === null || Array.isArray(value)) invalid();
  const row = value as Record<string, unknown>;
  if (Object.keys(row).sort().join(",") !== "epoch,file,issue,page,sample,slot" ||
      row.file !== expected.file || row.page !== expected.page || row.slot !== expected.slot ||
      row.issue !== expected.issue || row.sample !== expected.sample || row.epoch !== expected.epoch) invalid();
  return true;
}

/** One bounded JSON body reader shared by upload and page control responses. */
export async function readFolderJson(
  response: Response,
  maximum: number,
  ownReader: (reader: ReadableStreamDefaultReader<Uint8Array> | null) => void = () => {},
  signal?: AbortSignal,
): Promise<unknown> {
  if (!Number.isSafeInteger(maximum) || maximum < 1 || maximum > 64 * 1024 * 1024) invalid();
  const reader = response.body?.getReader();
  if (reader === undefined) invalid();
  ownReader(reader);
  let cancelled = false;
  const abort = (): void => {
    if (cancelled) return;
    cancelled = true; void reader.cancel().catch(() => {});
  };
  signal?.addEventListener("abort", abort, { once: true });
  let complete = false;
  try {
    let bytes = new Uint8Array(Math.min(512, maximum));
    let used = 0;
    for (;;) {
      if (signal?.aborted) throw signal.reason;
      const part = await reader.read();
      if (signal?.aborted) throw signal.reason;
      if (part.done) { complete = true; break; }
      const need = used + part.value.byteLength;
      if (need > maximum) invalid();
      if (need > bytes.byteLength) {
        const larger = new Uint8Array(Math.min(maximum, Math.max(need, bytes.byteLength * 2)));
        larger.set(bytes.subarray(0, used)); bytes = larger;
      }
      bytes.set(part.value, used); used = need;
    }
    try { return JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes.subarray(0, used))) as unknown; }
    catch { return invalid(); }
  } finally {
    if (!complete) abort();
    reader.releaseLock();
    ownReader(null);
    signal?.removeEventListener("abort", abort);
  }
}

export interface FolderVideoUpload {
  readonly result: Promise<boolean>;
  cancel(error: FolderUploadError): void;
}

/**
 * Start one owned HTTP upload. The callback's immutable tuple comes from the
 * closed copy's header and must equal the already reserved native want.
 * A late completion after cancel/timeout cannot notify or change any owner.
 */
export function startFolderUpload(
  buffer: ArrayBuffer,
  wanted: FolderVideoTuple,
  fetcher: typeof fetch = fetch,
  onTimeout: (tuple: FolderVideoTuple) => void = () => {},
): FolderVideoUpload {
  const tuple = snapshotFolderTuple(wanted), envelope = inspectFolderPlanes(buffer);
  if (tuple.slot !== envelope.slot || tuple.issue !== envelope.issue || tuple.sample !== envelope.sample ||
      tuple.epoch !== envelope.epoch) {
    throw new FolderUploadError(VIDEO_ERROR_CODES.Superseded, "the copied planes do not match the native video want");
  }
  const controller = new AbortController();
  let finished = false;
  let acknowledgementReader: ReadableStreamDefaultReader<Uint8Array> | null = null;
  const cancelAcknowledgement = (): void => {
    const reader = acknowledgementReader;
    acknowledgementReader = null;
    if (reader !== null) void reader.cancel().catch(() => {});
  };
  let rejectStop: (error: FolderUploadError) => void = () => {};
  const stopped = new Promise<never>((_resolve, reject) => { rejectStop = reject; });
  const stop = (error: FolderUploadError): void => {
    if (finished) return;
    finished = true;
    clearTimeout(timer);
    rejectStop(error);
    cancelAcknowledgement();
    controller.abort();
  };
  const timer = setTimeout(() => {
    if (finished) return;
    stop(new FolderUploadError(VIDEO_ERROR_CODES.Decoder, "the folder video upload timed out"));
    try { onTimeout(tuple); } catch { /* Notification cannot strand settlement. */ }
  }, FOLDER_VIDEO_UPLOAD_TIMEOUT_MS);
  let response: Promise<Response>;
  try {
    // Blob snapshots the complete validated envelope inside this worker.
    // Dispatch submits the immutable body and captures no plane buffer.
    response = Promise.resolve(fetcher("/video-frame", {
      method: "POST",
      headers: { "Content-Type": "application/octet-stream", "X-Ocelli-File": tuple.file,
        "X-Ocelli-Page": tuple.page, "X-Ocelli-Video-Slot": String(tuple.slot),
        "X-Ocelli-Video-Issue": String(tuple.issue), "X-Ocelli-Frame": String(tuple.sample),
        "X-Ocelli-Video-Epoch": String(tuple.epoch) },
      body: new Blob([buffer]),
      signal: controller.signal,
    }));
  } catch {
    response = Promise.reject(new FolderUploadError(0, "the folder video upload could not be started"));
  }
  const delivered = response.then(reply => {
    if (finished) {
      // Do not acquire a reader or begin acknowledgement work after retirement.
      void reply.body?.cancel().catch(() => {});
      return false;
    }
    return readAcknowledgement(reply, tuple, reader => { acknowledgementReader = reader; });
  });
  const result = Promise.race([delivered, stopped]).catch((error: unknown) => {
    if (error instanceof FolderUploadError) throw error;
    throw new FolderUploadError(VIDEO_ERROR_CODES.Decoder, "the folder video upload transport failed");
  }).finally(() => {
    finished = true;
    clearTimeout(timer);
    cancelAcknowledgement();
    controller.abort();
  });
  return { result, cancel: stop };
}
