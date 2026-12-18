/** Private Folder control owners. Pixels and DOM remain outside this module. */
import { FolderUploadError, readFolderJson, sameFolderTuple, snapshotFolderDestination,
  snapshotFolderTuple } from "./video-folder.js";
import type { FolderVideoDestination, FolderVideoTuple } from "./video-folder.js";
import type { FolderVideoWorkerCommand, FolderVideoWorkerResponse } from "./video-folder.worker.js";

export interface FolderVideoSourceDescription {
  readonly file: string; readonly page: string; readonly samples: number;
  readonly timescale: number | null; readonly pts: readonly string[];
  readonly codedSize: Readonly<{ width: number; height: number }>;
  readonly visibleSize: Readonly<{ width: number; height: number }>;
  readonly container: "Mp4" | "MpegTs" | "AnnexB" | "Mpeg2Es" | "ProgramStream" | "BarePes";
  readonly codec: string | null; readonly audio: boolean; readonly interlaced: boolean;
  readonly colour: Readonly<{ matrixCoefficients: number; colourPrimaries: number;
    transferCharacteristics: number; fullRange: boolean; codePointSource: string; rangeSource: string }> | null;
  readonly sourceIcc: boolean; readonly bitsStored: number;
  /** "native" when the local process decodes the source, F-242's MPEG-2, else "webcodecs". */
  readonly producer: "native" | "webcodecs";
  /** MONOCHROME2 draws the Y plane alone, F-242 plan item 5. */
  readonly photometric: "YBR_PARTIAL_420" | "MONOCHROME2";
  readonly diagnostics: Readonly<{ declaredFrames: number; declaredRows: number; declaredColumns: number;
    frameCountDisagrees: boolean; dimensionsDisagree: boolean }>;
}
export interface FolderVideoTarget {
  readonly cell: number; readonly file: string; readonly sample: number;
  readonly purpose: "render" | "trial" | "tile" | "prefetch" | "readout" | "measure";
  readonly current: () => boolean; readonly signal?: AbortSignal; readonly heldOnly?: boolean;
}
export interface FolderVideoFrame {
  readonly want: FolderVideoTuple; readonly source: FolderVideoSourceDescription;
}
export class FolderVideoPageError extends FolderUploadError {
  /** The structure an MPEG-2 decode refused, a name the local process wrote. */
  readonly detail: string | null;
  constructor(code: number, readonly reason: string, readonly status: number | null = null,
    readonly matrix: number | null = null, message: string = reason, detail: string | null = null) {
    super(code, matrix === null ? message : `matrix_coefficients ${matrix} is unsupported`);
    this.name = "FolderVideoPageError";
    this.detail = detail;
  }
}
const SOURCE_CAP = 64 * 1024 * 1024;
/** The want epoch of a source the local process decodes, which has no worker epoch. The native parser refuses 0. */
const NATIVE_EPOCH = 1;
const AUXILIARIES = 7;
function fail(code = 0, reason = "video-control-unusable", status: number | null = null): FolderVideoPageError {
  return new FolderVideoPageError(code, reason, status);
}
function u32(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= 0xffffffff;
}
function positive(value: unknown, maximum = 0xffffffff): value is number {
  return u32(value) && value > 0 && value <= maximum;
}
function object(value: unknown): Record<string, unknown> {
  if (typeof value !== "object" || value === null || Array.isArray(value)) throw fail();
  return value as Record<string, unknown>;
}
function text(value: unknown, maximum: number): string {
  if (typeof value !== "string" || value.length > maximum) throw fail();
  return value;
}
function boolean(value: unknown): boolean { if (typeof value !== "boolean") throw fail(); return value; }
function integer(value: unknown, maximum = 0xffffffff): number {
  if (!u32(value) || value > maximum) throw fail(); return value;
}
function i64(value: unknown): bigint {
  if (typeof value !== "string" || !/^(0|-[1-9][0-9]*|[1-9][0-9]*)$/.test(value) || value.length > 20) throw fail();
  const n = BigInt(value);
  if (n < -9223372036854775808n || n > 9223372036854775807n) throw fail();
  return n;
}
function size(value: unknown): Readonly<{ width: number; height: number }> {
  const row = object(value);
  if (!positive(row.width) || !positive(row.height)) throw fail();
  return Object.freeze({ width: row.width, height: row.height });
}
function description(value: unknown, file: string, page: string): FolderVideoSourceDescription {
  const row = object(value);
  if (row.file !== file || row.page !== page || !positive(row.samples) ||
      !Array.isArray(row.pts) || row.pts.length !== row.samples ||
      (row.timescale !== null && !positive(row.timescale)) ||
      !["Mp4", "MpegTs", "AnnexB", "Mpeg2Es", "ProgramStream", "BarePes"].includes(String(row.container)) ||
      (row.producer !== "native" && row.producer !== "webcodecs") ||
      (row.photometric !== "YBR_PARTIAL_420" && row.photometric !== "MONOCHROME2")) throw fail();
  for (const stamp of row.pts) i64(stamp);
  const diagnostics = object(row.diagnostics), colour = row.colour === null ? null : object(row.colour);
  const bitsStored = integer(row.bitsStored, 65535);
  if (bitsStored === 0) throw fail();
  return Object.freeze({ file, page, samples: row.samples, timescale: row.timescale,
    pts: Object.freeze(row.pts as string[]), codedSize: size(row.codedSize), visibleSize: size(row.visibleSize),
    container: row.container as FolderVideoSourceDescription["container"],
    codec: row.codec === null ? null : text(row.codec, 256), audio: boolean(row.audio), interlaced: boolean(row.interlaced),
    colour: colour === null ? null : Object.freeze({ matrixCoefficients: integer(colour.matrixCoefficients, 65535),
      colourPrimaries: integer(colour.colourPrimaries, 65535), transferCharacteristics: integer(colour.transferCharacteristics, 65535),
      fullRange: boolean(colour.fullRange), codePointSource: text(colour.codePointSource, 32), rangeSource: text(colour.rangeSource, 32) }),
    sourceIcc: boolean(row.sourceIcc), bitsStored,
    producer: row.producer as FolderVideoSourceDescription["producer"],
    photometric: row.photometric as FolderVideoSourceDescription["photometric"],
    diagnostics: Object.freeze({ declaredFrames: integer(diagnostics.declaredFrames), declaredRows: integer(diagnostics.declaredRows, 65535),
      declaredColumns: integer(diagnostics.declaredColumns, 65535), frameCountDisagrees: boolean(diagnostics.frameCountDisagrees),
      dimensionsDisagree: boolean(diagnostics.dimensionsDisagree) }) });
}

/** Exact adjacent PTS difference, or a named caller's slider fallback (null). */
export function folderVideoInterval(source: FolderVideoSourceDescription, from: number, to: number, loop = false): number | null {
  try {
    if (!positive(source.timescale) || !u32(from) || !u32(to) || from >= source.samples || to >= source.samples) return null;
    if (loop && from === to) return null;
    const earlier = loop ? from - 1 : from;
    const later = loop ? from : to;
    if (earlier < 0 || (!loop && to !== from + 1)) return null;
    const delta = i64(source.pts[later]) - i64(source.pts[earlier]);
    if (delta <= 0n) return null;
    const scaled = delta * 1000n, scale = BigInt(source.timescale), whole = scaled / scale, remainder = scaled % scale;
    if (whole > 2147483647n) return null;
    const result = Number(whole) + Number(remainder) / source.timescale;
    return Number.isFinite(result) && result > 0 && result <= 2147483647 ? result : null;
  } catch { return null; }
}
function discard(response: Response): void { void response.body?.cancel().catch(() => {}); }
function nativeFailure(response: Response): FolderVideoPageError {
  discard(response);
  const supplied = response.headers.get("X-Ocelli-Error");
  const names = ["video-not-video", "video-instance", "video-mpeg2", "video-colour", "video-depth", "video-demux",
    "video-metadata", "video-size", "video-busy", "video-gone", "video-stale", "video-format", "video-producer",
    "video-platform-output"];
  const reason = supplied !== null && names.includes(supplied) ? supplied : "video-request-failed";
  const code = response.status === 410 ? 17 : response.status === 409 ? 16 : response.status === 503 ? 14
    : response.status === 413 ? 4 : reason === "video-mpeg2" ? 3 : reason === "video-colour" ? 5 : 0;
  const raw = response.headers.get("X-Ocelli-Video-Matrix");
  const matrix = response.status === 400 && reason === "video-colour" && raw !== null && /^(0|[1-9][0-9]*)$/.test(raw)
    && Number.isInteger(Number(raw)) && Number(raw) <= 65535 ? Number(raw) : null;
  // F-242 Q4: an MPEG-2 refusal names the structure it refused. Only a
  // short printable name is kept, never anything that could be stream text.
  const named = response.headers.get("X-Ocelli-Video-Reason");
  const detail = reason === "video-mpeg2" && named !== null && named.length <= 160 && /^[ -~]+$/.test(named) ? named : null;
  return new FolderVideoPageError(code, reason, response.status, matrix, reason, detail);
}
function aborted(signal: AbortSignal): FolderVideoPageError {
  return signal.reason instanceof FolderVideoPageError ? signal.reason : fail(16, "video-superseded");
}
/** Race owned work even when an underlying fetch or worker ignores cancellation. */
function wait<T>(promise: Promise<T>, signal: AbortSignal, late?: (value: T) => void): Promise<T> {
  return new Promise((resolve, reject) => {
    let stopped = signal.aborted;
    const cancel = (): void => { stopped = true; signal.removeEventListener("abort", cancel); reject(aborted(signal)); };
    if (stopped) reject(aborted(signal)); else signal.addEventListener("abort", cancel, { once: true });
    promise.then(value => {
      signal.removeEventListener("abort", cancel);
      if (stopped) late?.(value); else resolve(value);
    }, failure => { signal.removeEventListener("abort", cancel); if (!stopped) reject(failure); });
  });
}
type Pending = { readonly expected: "folderOpened" | "folderShown" | "folderRetargeted";
  readonly want: FolderVideoTuple | null; resolve: (reply: FolderVideoWorkerResponse) => void; reject: (failure: unknown) => void };
type Context = { readonly worker: Worker; readonly file: string; readonly pending: Map<number, Pending>;
  live: boolean; epoch: number | null; readyDone: boolean; ready: Promise<void>; resolveReady: () => void;
  rejectReady: (failure: unknown) => void; initialised: Promise<void> | null; dispose: () => void };
type Reservation = { readonly kind: "want"; readonly want: FolderVideoTuple; readonly context: Context | null; usable: boolean };
type Release = { readonly kind: "release"; readonly issue: number; readonly abort: AbortController; done: Promise<void> };
type Job = { readonly id: number; readonly target: FolderVideoTarget; readonly abort: AbortController; readonly signal: AbortSignal;
  readonly send: ((id: string, signal: AbortSignal) => Promise<Response>) | null;
  resolve: (value: FolderVideoFrame | Response) => void; reject: (failure: unknown) => void; settled: boolean };
type HeldRead = { readonly file: string; readonly abort: AbortController };
type Cell = { readonly releases: Set<Release>; readonly reads: Set<HeldRead>; issue: number; latestRender: number; context: Context | null; current: Reservation | Release | null;
  active: Job | null; foreground: Job | null; auxiliary: Job[] };
type Describing = { readonly abort: AbortController; promise: Promise<FolderVideoSourceDescription> };
function foreground(target: FolderVideoTarget): boolean { return target.purpose === "render" || target.purpose === "trial"; }
function missing(response: Response): boolean { return response.status === 409 && response.headers.get("X-Ocelli-Error") === "video-frame-required"; }

export class FolderVideoPage {
  readonly #page: string; readonly #module: string; readonly #fetch: typeof fetch;
  readonly #cells: Cell[] = Array.from({ length: 9 }, () => ({ releases: new Set(), reads: new Set(), issue: 0, latestRender: 0, context: null,
    current: null, active: null, foreground: null, auxiliary: [] }));
  readonly #sources = new Map<string, FolderVideoSourceDescription>();
  readonly #describing = new Map<string, Describing>();
  #nextId = 1;
  #closed = false;
  constructor(pageToken: string, moduleUrl = "/lib/ocelli-video/ocelli_wasm.js", fetcher: typeof fetch = fetch) {
    snapshotFolderDestination({ file: "0.0", page: pageToken, slot: 0 });
    this.#page = pageToken; this.#module = moduleUrl; this.#fetch = fetcher;
  }
  #id(): number { if (!Number.isSafeInteger(this.#nextId)) throw fail(0, "video-request-exhausted"); return this.#nextId++; }
  #cell(cell: number): Cell {
    if (!Number.isInteger(cell) || cell < 0 || cell > 8) throw fail();
    const result = this.#cells[cell]; if (result === undefined) throw fail(); return result;
  }
  #issue(cell: Cell): number {
    if (!Number.isSafeInteger(cell.issue) || cell.issue >= Number.MAX_SAFE_INTEGER) throw fail(0, "video-issue-exhausted");
    return ++cell.issue;
  }
  #snapshot(input: FolderVideoTarget): FolderVideoTarget {
    const { cell, file, sample, purpose, current, signal, heldOnly } = input;
    this.#cell(cell); snapshotFolderDestination({ file, page: this.#page, slot: cell });
    if (!u32(sample) || !["render", "trial", "tile", "prefetch", "readout", "measure"].includes(purpose) ||
        typeof current !== "function" || (signal !== undefined && !(signal instanceof AbortSignal)) ||
        (heldOnly !== undefined && typeof heldOnly !== "boolean")) throw fail();
    return Object.freeze({ cell, file, sample, purpose, current, ...(signal === undefined ? {} : { signal }),
      ...(heldOnly === undefined ? {} : { heldOnly }) });
  }
  #current(target: FolderVideoTarget): void {
    if (this.#closed) throw fail(17, "video-page-released");
    if (target.signal?.aborted) throw aborted(target.signal);
    let current = false; try { current = target.current(); } catch { throw fail(); }
    if (!current) throw fail(16, "video-superseded");
  }
  #stillCurrent(target: FolderVideoTarget): boolean { try { this.#current(target); return true; } catch { return false; } }
  #check(job: Job): void { if (job.signal.aborted) throw aborted(job.signal); this.#current(job.target); }
  async #json(path: string, headers: Record<string, string>, maximum: number, signal: AbortSignal): Promise<unknown> {
    const fetcher = this.#fetch;
    const response = await wait(Promise.resolve().then(() => fetcher(path,
      { method: "POST", headers, body: new Uint8Array(0), signal })), signal, discard);
    if (response.status !== 200) throw nativeFailure(response);
    return await wait(readFolderJson(response, maximum, () => {}, signal), signal);
  }
  describe(file: string, signal?: AbortSignal): Promise<FolderVideoSourceDescription> {
    try {
      if (this.#closed) throw fail(17, "video-page-released");
      snapshotFolderDestination({ file, page: this.#page, slot: 0 });
      const cached = this.#sources.get(file);
      if (cached !== undefined) return signal === undefined ? Promise.resolve(cached) : wait(Promise.resolve(cached), signal);
      let job = this.#describing.get(file);
      if (job === undefined) {
        const abort = new AbortController();
        const owned: Describing = { abort, promise: this.#json("/video-source", { "X-Ocelli-File": file, "X-Ocelli-Page": this.#page }, SOURCE_CAP, abort.signal)
          .then(value => {
            if (this.#closed || this.#describing.get(file) !== owned) throw fail(16, "video-superseded");
            const source = description(value, file, this.#page); this.#sources.set(file, source); return source;
          }).finally(() => { if (this.#describing.get(file) === owned) this.#describing.delete(file); }) };
        job = owned;
        this.#describing.set(file, owned);
      }
      return signal === undefined ? job.promise : wait(job.promise, signal);
    } catch (failure) { return Promise.reject(failure); }
  }
  ensure(target: FolderVideoTarget): Promise<FolderVideoFrame> {
    try { const id = this.#id(); return this.#enqueue(this.#snapshot(target), null, id) as Promise<FolderVideoFrame>; }
    catch (failure) { return Promise.reject(failure); }
  }
  async request(target: FolderVideoTarget, send: (id: string, signal: AbortSignal) => Promise<Response>): Promise<Response> {
    const id = this.#id(), captured = this.#snapshot(target); this.#current(captured);
    if (captured.heldOnly || captured.purpose === "readout" || captured.purpose === "measure") {
      const cell = this.#cell(captured.cell);
      if (cell.reads.size + cell.auxiliary.length >= AUXILIARIES) throw fail(14, "video-queue-unavailable");
      const read: HeldRead = { file: captured.file, abort: new AbortController() }; cell.reads.add(read);
      const signal = captured.signal === undefined ? read.abort.signal : AbortSignal.any([captured.signal, read.abort.signal]);
      let response: Response;
      try {
        response = await wait(Promise.resolve().then(() => send(captured.file, signal)), signal, discard);
        try { this.#current(captured); } catch (failure) { discard(response); throw failure; }
      } finally { cell.reads.delete(read); }
      if (!missing(response) && !(captured.heldOnly && response.status === 410)) return response;
      discard(response);
      if (captured.heldOnly) throw fail(21, "video-frame-unavailable");
    }
    return await this.#enqueue(captured, send, id) as Response;
  }
  #enqueue(target: FolderVideoTarget, send: Job["send"], id: number): Promise<FolderVideoFrame | Response> {
    this.#current(target);
    if (target.heldOnly) return Promise.reject(fail(21, "video-frame-unavailable"));
    const cell = this.#cell(target.cell), abort = new AbortController();
    return new Promise((resolve, reject) => {
      const signal = target.signal === undefined ? abort.signal : AbortSignal.any([abort.signal, target.signal]);
      const cancelled = (): void => {
        this.#cancel(job, aborted(signal));
        if (cell.foreground === job) cell.foreground = null;
        cell.auxiliary = cell.auxiliary.filter(item => item !== job);
      };
      const job: Job = { id, target, send, abort, signal,
        resolve: value => { signal.removeEventListener("abort", cancelled); resolve(value); },
        reject: failure => { signal.removeEventListener("abort", cancelled); reject(failure); }, settled: false };
      signal.addEventListener("abort", cancelled, { once: true });
      if (signal.aborted) { cancelled(); return; }
      if (foreground(target)) {
        if (id < cell.latestRender) { this.#cancel(job, fail(16, "video-superseded")); return; }
        cell.latestRender = id;
        if (cell.foreground !== null) this.#cancel(cell.foreground, fail(16, "video-superseded"));
        cell.foreground = job;
        if (cell.active !== null && (!foreground(cell.active.target) || !this.#stillCurrent(cell.active.target))) {
          this.#cancel(cell.active, fail(16, "video-superseded"));
        }
      } else {
        this.#prune(cell);
        if (cell.auxiliary.length + cell.reads.size >= AUXILIARIES) { this.#cancel(job, fail(14, "video-queue-unavailable")); return; }
        cell.auxiliary.push(job);
      }
      this.#pump(cell);
    });
  }
  #cancel(job: Job, failure: FolderVideoPageError): void {
    if (job.settled) return;
    job.settled = true; job.abort.abort(failure); job.reject(failure);
  }
  #prune(cell: Cell): void {
    cell.auxiliary = cell.auxiliary.filter(job => {
      try { this.#check(job); return true; } catch { this.#cancel(job, fail(16, "video-superseded")); return false; }
    });
  }
  #pump(cell: Cell): void {
    if (cell.active !== null || this.#closed) return;
    this.#prune(cell);
    const job = cell.foreground ?? cell.auxiliary.shift();
    cell.foreground = null;
    if (job === undefined) return;
    cell.active = job;
    void this.#run(cell, job).then(value => {
      if (!job.settled) { job.settled = true; job.resolve(value); }
    }, failure => {
      if (!job.settled) { job.settled = true; job.reject(failure); }
    }).finally(() => {
      if (cell.active !== job) return;
      cell.active = null;
      if (job.signal.aborted && cell.foreground === null && cell.auxiliary.length === 0 && cell.context !== null) {
        const { context, issue } = cell;
        // A seek can abort this turn before the viewer's promise continuations
        // enqueue its successor. Recheck in the next task so that seek can
        // retarget the same worker. The issue also protects a successor that
        // has already finished by then.
        setTimeout(() => {
          if (cell.active !== null || cell.context !== context || cell.issue !== issue) return;
          try { void this.#nativeRelease(cell).catch(() => {}); }
          catch { /* Local teardown remains necessary when issues are exhausted. */ }
          finally { this.#destroy(cell, context, fail(16, "video-superseded")); }
        }, 0);
      }
      this.#pump(cell);
    });
  }
  async #run(cell: Cell, job: Job): Promise<FolderVideoFrame | Response> {
    this.#check(job);
    let frame = await this.#ensure(cell, job);
    if (job.send === null) return frame;
    for (let retry = 0; ; retry++) {
      this.#check(job);
      const response = await wait(Promise.resolve().then(() => job.send!(frame.want.file, job.signal)), job.signal, discard);
      try { this.#check(job); } catch (failure) { discard(response); throw failure; }
      if (!missing(response) || retry === 1) return response;
      discard(response); frame = await this.#ensure(cell, job);
    }
  }
  async #ensure(cell: Cell, job: Job): Promise<FolderVideoFrame> {
    this.#check(job);
    const source = await this.describe(job.target.file, job.signal); this.#check(job);
    if (job.target.sample >= source.samples) throw fail(10, "video-sample-outside-stream");
    if (cell.releases.size >= 2) throw fail(14, "video-release-pending");
    if (source.producer === "native") return await this.#ensureNative(cell, job, source);
    const context = await this.#context(cell, job); this.#check(job);
    if (context.epoch === null || !context.live || cell.context !== context) throw fail(16, "video-superseded");
    if (cell.releases.size >= 2) throw fail(14, "video-release-pending");
    const want = snapshotFolderTuple({ file: job.target.file, page: this.#page, slot: job.target.cell,
      sample: job.target.sample, epoch: context.epoch, issue: this.#issue(cell) });
    const reservation: Reservation = { kind: "want", want, context, usable: false }; cell.current = reservation;
    const retarget = await this.#call(context, "folderRetargeted", { type: "folderRetarget", want }, job.signal, want);
    this.#accepted(retarget); this.#check(job);
    if (cell.current !== reservation) throw fail(16, "video-superseded");
    const reply = object(await this.#json("/video-want", this.#headers(want), 512, job.signal));
    if (typeof reply.hit !== "boolean" || Object.keys(reply).sort().join(",") !== "epoch,file,hit,issue,page,sample,slot" ||
        !sameFolderTuple(snapshotFolderTuple(reply as unknown as FolderVideoTuple), want)) throw fail();
    // Only this qualified native acknowledgement supersedes earlier revoke authority.
    this.#retireReleases(cell, want.issue);
    this.#check(job);
    if (cell.current !== reservation || cell.context !== context) throw fail(16, "video-superseded");
    if (!reply.hit) {
      const shown = await this.#call(context, "folderShown", { type: "folderShow", want }, job.signal, want);
      this.#accepted(shown); this.#check(job);
    }
    if (cell.current !== reservation || cell.context !== context) throw fail(16, "video-superseded");
    reservation.usable = true;
    return Object.freeze({ want, source });
  }
  /**
   * F-242 Q1. The local process decodes this source, so no worker starts and
   * no stream is fetched: the want itself decodes and holds the frame, and
   * its reply is a hit. A worker this cell held for another file is released
   * first, as a change of file always releases it.
   */
  async #ensureNative(cell: Cell, job: Job, source: FolderVideoSourceDescription): Promise<FolderVideoFrame> {
    const previous = cell.context;
    if (previous !== null) {
      try { void this.#nativeRelease(cell).catch(() => {}); }
      finally { this.#destroy(cell, previous, fail(16, "video-superseded")); }
    }
    if (cell.releases.size >= 2) throw fail(14, "video-release-pending");
    const want = snapshotFolderTuple({ file: job.target.file, page: this.#page, slot: job.target.cell,
      sample: job.target.sample, epoch: NATIVE_EPOCH, issue: this.#issue(cell) });
    const reservation: Reservation = { kind: "want", want, context: null, usable: false }; cell.current = reservation;
    const reply = object(await this.#json("/video-want", this.#headers(want), 512, job.signal));
    if (reply.hit !== true || Object.keys(reply).sort().join(",") !== "epoch,file,hit,issue,page,sample,slot" ||
        !sameFolderTuple(snapshotFolderTuple(reply as unknown as FolderVideoTuple), want)) throw fail();
    this.#retireReleases(cell, want.issue);
    this.#check(job);
    if (cell.current !== reservation || cell.context !== null) throw fail(16, "video-superseded");
    reservation.usable = true;
    return Object.freeze({ want, source });
  }
  #headers(want: FolderVideoTuple): Record<string, string> {
    return { "X-Ocelli-File": want.file, "X-Ocelli-Page": want.page, "X-Ocelli-Frame": String(want.sample),
      "X-Ocelli-Video-Slot": String(want.slot), "X-Ocelli-Video-Issue": String(want.issue), "X-Ocelli-Video-Epoch": String(want.epoch) };
  }
  #accepted(reply: FolderVideoWorkerResponse): void {
    if (!("ok" in reply) || !reply.ok) {
      const code = "code" in reply ? reply.code : 0;
      // The owned worker emits static producer refusals, not HTTP bodies.
      const message = "error" in reply && typeof reply.error === "string" && reply.error.length > 0 && reply.error.length <= 512
        ? reply.error : "video-worker-refused";
      throw new FolderVideoPageError(code, "video-worker-refused",
        reply.type === "folderOpened" && code === 17 ? 410 : null, null, message);
    }
  }
  async #context(cell: Cell, job: Job): Promise<Context> {
    let context = cell.context;
    if (context !== null && context.file !== job.target.file) {
      try { void this.#nativeRelease(cell).catch(() => {}); }
      finally { this.#destroy(cell, context, fail(16, "video-superseded")); }
      context = null;
    }
    if (context === null) {
      this.#check(job);
      let worker: Worker;
      try { worker = new Worker(new URL("./video.worker.js", import.meta.url), { type: "module" }); }
      catch { throw fail(0, "video-worker-start-failed"); }
      let resolveReady = (): void => {}, rejectReady: (failure: unknown) => void = () => {};
      const ready = new Promise<void>((resolve, reject) => { resolveReady = resolve; rejectReady = reject; });
      void ready.catch(() => {});
      context = { worker, file: job.target.file, pending: new Map(), live: true, epoch: null,
        readyDone: false, ready, resolveReady, rejectReady, initialised: null, dispose: () => {} };
      const owned = context;
      const receive = (event: MessageEvent<FolderVideoWorkerResponse>): void => this.#receive(cell, owned, event.data);
      const terminal = (): void => this.#failContext(cell, owned);
      worker.addEventListener("message", receive); worker.addEventListener("error", terminal); worker.addEventListener("messageerror", terminal);
      owned.dispose = () => { worker.removeEventListener("message", receive); worker.removeEventListener("error", terminal); worker.removeEventListener("messageerror", terminal); };
      cell.context = owned;
      owned.initialised = (async () => {
        try {
          worker.postMessage({ type: "folderStart", moduleUrl: this.#module } satisfies FolderVideoWorkerCommand);
          await wait(ready, job.signal); this.#check(job);
          const destination = snapshotFolderDestination({ file: owned.file, page: this.#page, slot: job.target.cell });
          const opened = await this.#call(owned, "folderOpened", { type: "folderOpen", destination }, job.signal, null);
          this.#accepted(opened); this.#check(job);
          if (opened.type !== "folderOpened" || !positive(opened.epoch) || !(opened.metadata instanceof Uint8Array)) throw fail();
          owned.epoch = opened.epoch;
        } catch (failure) { this.#destroy(cell, owned, failure); throw failure; }
      })();
    }
    await wait(context.initialised ?? context.ready, job.signal); return context;
  }
  #call(context: Context, expected: Pending["expected"], command: { readonly type: "folderOpen"; readonly destination: FolderVideoDestination }
      | { readonly type: "folderShow" | "folderRetarget"; readonly want: FolderVideoTuple },
    signal: AbortSignal, want: FolderVideoTuple | null): Promise<FolderVideoWorkerResponse> {
    const id = this.#id();
    const promise = new Promise<FolderVideoWorkerResponse>((resolve, reject) => {
      if (!context.live) { reject(fail(16, "video-superseded")); return; }
      context.pending.set(id, { expected, want, resolve, reject });
      try { context.worker.postMessage({ ...command, id }); }
      catch { context.pending.delete(id); reject(fail(0, "video-worker-post-failed")); }
    });
    return wait(promise, signal).finally(() => { context.pending.delete(id); });
  }
  #failContext(cell: Cell, context: Context): void {
    if (cell.context !== context || !context.live) return;
    try { void this.#nativeRelease(cell).catch(() => {}); }
    catch { /* Exhaustion cannot claim revocation, local teardown still runs. */ }
    finally {
      this.#destroy(cell, context, fail(0, "video-worker-failed"));
      if (cell.active !== null) this.#cancel(cell.active, fail(0, "video-worker-failed"));
    }
  }
  #receive(cell: Cell, context: Context, input: unknown): void {
    if (cell.context !== context || !context.live) return;
    if (typeof input !== "object" || input === null) { this.#failContext(cell, context); return; }
    const reply = input as FolderVideoWorkerResponse;
    if (reply.type === "folderReady") {
      if (typeof reply.version !== "string") { this.#failContext(cell, context); return; }
      if (!context.readyDone) { context.readyDone = true; context.resolveReady(); } return;
    }
    if (reply.type === "folderStartFailed") { this.#destroy(cell, context, fail(0, "video-worker-start-failed")); return; }
    if (reply.type === "folderUploadTimeout") {
      try {
        const current = cell.current;
        if (current?.kind === "want" && current.context === context && sameFolderTuple(snapshotFolderTuple(reply.want), current.want)) {
          current.usable = false; void this.#nativeRelease(cell).catch(() => {});
        }
      } catch { /* Invalid or exhausted timeout cannot claim native revocation. */ }
      return;
    }
    if (!("id" in reply)) return;
    const pending = context.pending.get(reply.id);
    if (pending === undefined) return;
    context.pending.delete(reply.id);
    try {
      if (reply.type === "folderCommandFailed") throw fail();
      if (reply.type !== pending.expected || !("ok" in reply) || typeof reply.ok !== "boolean" ||
          !u32(reply.code) || reply.code > 24 || (reply.ok && reply.code !== 0)) throw fail();
      if (reply.type === "folderOpened") {
        const destination = snapshotFolderDestination(reply.destination);
        if (destination.file !== context.file || destination.page !== this.#page || destination.slot !== this.#cells.indexOf(cell)) throw fail();
      } else if ((reply.type === "folderShown" || reply.type === "folderRetargeted") &&
          (pending.want === null || !sameFolderTuple(snapshotFolderTuple(reply.want), pending.want))) throw fail();
      pending.resolve(reply);
    } catch (failure) { pending.reject(failure); }
  }
  #destroy(cell: Cell, context: Context, failure: unknown): void {
    if (!context.live) return;
    context.live = false;
    if (cell.context === context) cell.context = null;
    context.dispose();
    if (!context.readyDone) { context.readyDone = true; context.rejectReady(failure); }
    for (const pending of context.pending.values()) pending.reject(failure);
    context.pending.clear();
    try { context.worker.postMessage({ type: "folderRelease", id: this.#id() } satisfies FolderVideoWorkerCommand); } catch { /* Termination still owns cleanup. */ }
    context.worker.terminate();
  }
  #retireReleases(cell: Cell, issue: number): void {
    for (const release of cell.releases) if (release.issue < issue) {
      cell.releases.delete(release); release.abort.abort(fail(16, "video-superseded"));
    }
  }
  #nativeRelease(cell: Cell): Promise<void> {
    if (cell.current?.kind === "want") cell.current.usable = false;
    // A local intent cannot discard the only pending native revoker. Refuse
    // further admissions while the two bounded owners await native authority.
    if (cell.releases.size >= 2) return Promise.reject(fail(14, "video-release-pending"));
    const issue = this.#issue(cell), slot = this.#cells.indexOf(cell);
    const operation: Release = { kind: "release", issue, abort: new AbortController(), done: Promise.resolve() };
    cell.current = operation; cell.releases.add(operation);
    operation.done = (async () => {
      const value = object(await this.#json("/video-release", { "X-Ocelli-Page": this.#page,
        "X-Ocelli-Video-Slot": String(slot), "X-Ocelli-Video-Issue": String(issue) }, 512, operation.abort.signal));
      if (Object.keys(value).sort().join(",") !== "issue,page,slot" || value.page !== this.#page || value.slot !== slot || value.issue !== issue) throw fail();
      this.#retireReleases(cell, issue);
      // Acknowledgement carries no authority over a newer reservation.
    })().finally(() => { cell.releases.delete(operation); });
    return operation.done;
  }
  release(index: number): Promise<void> {
    const cell = this.#cell(index), failure = fail(17, "video-cell-released");
    for (const read of cell.reads) read.abort.abort(failure);
    cell.reads.clear();
    if (cell.active !== null) this.#cancel(cell.active, failure);
    if (cell.foreground !== null) this.#cancel(cell.foreground, failure);
    for (const job of cell.auxiliary) this.#cancel(job, failure);
    cell.foreground = null; cell.auxiliary = [];
    if (cell.context !== null) this.#destroy(cell, cell.context, failure);
    if (cell.current === null && cell.issue === 0) return Promise.resolve();
    try { return this.#nativeRelease(cell); } catch (error) { return Promise.reject(error); }
  }
  forget(file: string): void {
    this.#sources.delete(file);
    const describing = this.#describing.get(file); this.#describing.delete(file); describing?.abort.abort(fail(16, "video-superseded"));
    for (const cell of this.#cells) {
      for (const read of cell.reads) if (read.file === file) { read.abort.abort(fail(16, "video-superseded")); cell.reads.delete(read); }
      if (cell.active?.target.file === file) this.#cancel(cell.active, fail(16, "video-superseded"));
      if (cell.foreground?.target.file === file) { this.#cancel(cell.foreground, fail(16, "video-superseded")); cell.foreground = null; }
      cell.auxiliary = cell.auxiliary.filter(job => {
        if (job.target.file !== file) return true;
        this.#cancel(job, fail(16, "video-superseded")); return false;
      });
      if (cell.context?.file === file) {
        const context = cell.context;
        try { void this.#nativeRelease(cell).catch(() => {}); }
        catch { /* No numeric issue remains, so do not claim native revocation. */ }
        finally { this.#destroy(cell, context, fail(16, "video-superseded")); }
      }
    }
  }
  close(): void {
    if (this.#closed) return; this.#closed = true;
    for (const file of this.#describing.keys()) this.forget(file);
    this.#sources.clear();
    this.#cells.forEach((_cell, index) => { void this.release(index).catch(() => {}); });
  }
}
