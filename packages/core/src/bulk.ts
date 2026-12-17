/**
 * The bulk channel. HLD section 17.2.
 *
 * THIS IS ONE OF TWO FILES PERMITTED TO BUILD A VIEW OVER WASM LINEAR MEMORY.
 * `eslint.config.js` turns `no-restricted-syntax` off here and in `panic.ts`,
 * and in no other production file. It was the only one until F-005 landed
 * `panic.ts` during S03, which is why an earlier version of this header said
 * so. A separate block covers `packages/core/src/*.test.ts`, for a different
 * reason that block states. `ALLOWED_TO_DISABLE` in `eslint.config.js` is the
 * list, and a third production entry is a design-plan decision.
 *
 * The trap, in the HLD's words:
 *
 *   "A module-level `const HEAP = new Uint8Array(wasm.memory.buffer)` is the
 *    classic failure. Any wasm memory growth relocates the ArrayBuffer and
 *    detaches every outstanding view; the next write silently targets a
 *    detached buffer or throws far from the cause."
 *
 * So the order below is not a style preference, it is the whole contract:
 * allocate first, build the view after the allocation, use it immediately,
 * let it go. Never hoist the view, never store it on `this`, never return it.
 *
 * F-035 adds the section 24 handoff in this file, not in a third one.
 * `exportDecodedFrame` copies one range out into a fresh `ArrayBuffer`.
 * `acceptTransferredFrame` copies a transferred buffer back with the order
 * below. `transferredFrameMessage` builds the message and the transfer list
 * and does not call `postMessage`. A view is still built inside the call and
 * is never stored, returned or hoisted.
 *
 * F-101 (E16.2) built the boundary this talks to. The adapters are
 * `sessionBulkSink` and `sessionCommandSink` in `index.ts`.
 */

/** The subset of a wasm module's exports this file needs. */
import { submitCommands, type CommandSink } from "./commands.js";
import { OcelliError } from "./ocelli-error.js";
import { FRAME_COMMIT_META_KEYS, refuseUnknownOptions } from "./options.js";

export interface WasmMemory {
  readonly memory: WebAssembly.Memory;
}

/**
 * The wire form of one frame's samples.
 *
 * `f32` is four little-endian bytes per sample, the form every route sent
 * before F-325. `u16` is one little-endian word per sample, and is sent only
 * when the decode route proved every sample is an exact unsigned integer in
 * `0..=65535`, the rule `new_compact` admits. A receiver never infers the
 * form from the buffer's length: the handoff names it, and a length that
 * does not match the named form's rule is refused.
 */
export type SampleFormat = "f32" | "u16";

/**
 * Identity and sample length for one section 24 frame transfer.
 *
 * `bytes` is the length `buffer.byteLength` must match, in the form
 * `sampleFormat` names. The other fields are the frame identity and are not
 * lengths.
 */
export interface HandoffMeta {
  readonly series: number;
  readonly instance: number;
  readonly frame: number;
  readonly bytes: number;
  /**
   * The wire form of `bytes`. Absent is `f32`, the only form `writeFrame`
   * sends. The stock decode worker names the form on its port message, and
   * the stock render worker copies it here before the handoff.
   */
  readonly sampleFormat?: SampleFormat;
}

/** Section 24's decode-to-render message. The buffer is transferred, not copied. */
export interface FrameMessage {
  readonly kind: "frame";
  readonly frameId: number;
  readonly buffer: ArrayBuffer;
  readonly meta: HandoffMeta;
}

/** The subset of the Rust `Session` this file needs. */
export interface BulkSink {
  /** Reserve `len` bytes and return a pointer into linear memory. */
  alloc(len: number): number;
  /**
   * Hand ownership back. `ptr` must be the value returned by `alloc`.
   *
   * A numeric `0` is a refusal. `void` is a stand-in sink that has no code.
   * A session adapter refuses this call. The address is not a lifetime.
   */
  commit_frame(ptr: number, len: number, meta: unknown): number | void;
  /**
   * Ticket captured by the latest successful `alloc` on this adapter.
   * Absent on a stand-in sink that still commits by address.
   */
  allocationTicket?(): number;
  /**
   * Commit the slot whose ticket was captured at `alloc`. A stale ticket
   * returns 0 and leaves the current slot.
   */
  commitAllocated?(ticket: number, len: number, meta: unknown): number;
  /**
   * Commit the same slot when the wire is `u16` samples, F-325. A stale
   * ticket returns 0. A sink without this export refuses a u16 wire rather
   * than reading its words as f32 samples, which would be a quietly wrong
   * pixel.
   */
  commitAllocatedU16?(ticket: number, len: number, meta: unknown): number;
  /** Drop that same ticket. A foreign ticket does not drop the current slot. */
  releaseAllocated?(ticket: number): void;
}

/** The four integers the numeric `commit_frame` export stores, plus the
 * selected-frame and cached-frame route fields. `content` is the identity
 * of the committed bytes and routes the commit to `commit_cached_frame`,
 * which takes both `stackIndex` and `stackEpoch` beside it: a `content`
 * without both is refused with `InvalidValue` and commits nothing.
 */
export interface FrameCommitMeta {
  readonly viewport: number;
  readonly columns: number;
  readonly rows: number;
  readonly generation: number;
  readonly stackIndex?: number;
  readonly stackEpoch?: number;
  readonly content?: bigint;
}

/**
 * The generated session exports. `commit_frame` takes a ticket and four
 * integers. It does not take the public metadata object.
 */
export interface SessionBulkExports extends WasmMemory {
  alloc(len: number): number;
  bulk_ticket(): number;
  release_bulk(ticket: number): number;
  commit_frame(
    ticket: number,
    len: number,
    viewport: number,
    columns: number,
    rows: number,
    generation: number,
  ): number;
  commit_selected_frame?(ticket: number, len: number, viewport: number, columns: number, rows: number, index: number, epoch: number): number;
  commit_cached_frame?(
    ticket: number,
    len: number,
    viewport: number,
    columns: number,
    rows: number,
    index: number,
    epoch: number,
    content: bigint,
  ): number;
  /**
   * F-325. The same commit when the wire is `u16` samples. Optional, so a
   * module built before the export refuses the route instead of reading the
   * words as f32 samples.
   */
  commit_cached_frame_u16?(
    ticket: number,
    len: number,
    viewport: number,
    columns: number,
    rows: number,
    index: number,
    epoch: number,
    content: bigint,
  ): number;
}

/** An immutable frame identity in stored stack order. */
export interface StackFrameKey {
  readonly series: bigint;
  readonly instance: number;
  readonly frame: number;
}

/** Stack initialization uses the existing ticketed bulk channel. */
export interface SessionStackExports extends WasmMemory {
  alloc(len: number): number;
  bulk_ticket(): number;
  release_bulk(ticket: number): number;
  configure_stack(ticket: number, len: number): number;
}

/** Install nonempty ordered keys and return the new stack epoch. */
export function writeStack(wasm: SessionStackExports, keys: readonly StackFrameKey[]): number {
  if (keys.length < 1 || keys.length > 4194304) {
    throw new OcelliError("LengthMismatch", "stack length is outside the bulk limit");
  }
  const bytes = new Uint8Array(keys.length * 16);
  const view = new DataView(bytes.buffer);
  keys.forEach((key, i) => {
    if (key.series < 0n || key.series > 0xffff_ffff_ffff_ffffn) {
      throw new OcelliError("InvalidValue", "series is not a u64");
    }
    view.setBigUint64(i * 16, key.series, true);
    view.setUint32(i * 16 + 8, u32(key.instance, "instance"), true);
    view.setUint32(i * 16 + 12, u32(key.frame, "frame"), true);
  });
  const ptr = wasm.alloc(bytes.length);
  if (!ptr) throw new OcelliError("AllocationRefused", "stack allocation refused");
  const ticket = wasm.bulk_ticket();
  try {
    new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
    const epoch = wasm.configure_stack(ticket, bytes.length);
    if (!epoch) throw new OcelliError("CommitRefused", "stack configuration refused");
    return epoch;
  } catch (error) { wasm.release_bulk(ticket); throw error; }
}

/**
 * The volume module's staged-instance bulk channel, F-203 slice D. The same
 * ticketed shape as [`writeStack`] over the volume session's own exports.
 */
export interface SessionVolumeExports extends WasmMemory {
  volume_alloc(len: number): number;
  volume_bulk_ticket(): number;
  volume_release_bulk(ticket: number): number;
  volume_stage(
    ticket: number,
    len: number,
    series: number,
    instance: number,
    stack: number,
    kind: number,
    boundary: string,
  ): number;
  volume_stage_remote?(
    ticket: number,
    len: number,
    series: number,
    instance: number,
    stack: number,
    boundary: string,
    identity: string,
  ): number;
}

/**
 * One instance's staging arguments. `series` is the page's series key,
 * `instance` its index in the staged set, and `stack` the slice's position
 * in the page's stack order, Instance Number, then file name, then frame,
 * the order the lead ruling after slice C2b review pass 2 names. `kind` is
 * 0 for raw local file bytes and 1 for a multipart WADO-RS instance body,
 * which carries its `boundary`.
 */
export interface VolumeInstanceStaging {
  readonly series: number;
  readonly instance: number;
  readonly stack: number;
  readonly kind: 0 | 1;
  readonly boundary?: string;
  readonly expected?: readonly [study: string, series: string, sop: string];
}

/**
 * Copy one instance's encoded bytes into the volume module and stage them.
 *
 * The view is constructed between the allocation and the write and is
 * unreachable afterwards, the only arrangement that is safe across a memory
 * growth. A refused stage releases the captured ticket itself and throws,
 * leaving the outstanding slot untouched.
 */
export function writeVolumeInstance(
  wasm: SessionVolumeExports,
  bytes: Uint8Array,
  staging: VolumeInstanceStaging,
): void {
  if (bytes.byteLength < 1) {
    throw new OcelliError("LengthMismatch", "instance is empty");
  }
  const series = u32(staging.series, "series");
  const instance = u32(staging.instance, "instance");
  const stack = u32(staging.stack, "stack");
  if (staging.kind !== 0 && staging.kind !== 1) {
    throw new OcelliError("InvalidValue", "kind is not 0 or 1");
  }
  let boundary = "";
  if (staging.kind === 1) {
    if (typeof staging.boundary !== "string" || staging.boundary === "") {
      throw new OcelliError("InvalidValue", "kind 1 carries no boundary");
    }
    boundary = staging.boundary;
  }
  if (staging.expected !== undefined && (staging.kind !== 1 || !wasm.volume_stage_remote)) {
    throw new OcelliError("InvalidValue", "remote volume staging is unavailable for this request");
  }
  const ptr = wasm.volume_alloc(bytes.byteLength);
  if (!ptr) throw new OcelliError("AllocationRefused", "volume allocation refused");
  const ticket = wasm.volume_bulk_ticket();
  try {
    new Uint8Array(wasm.memory.buffer, ptr, bytes.byteLength).set(bytes);
    const staged = staging.expected !== undefined && wasm.volume_stage_remote
      ? wasm.volume_stage_remote(
        ticket, bytes.byteLength, series, instance, stack, boundary, staging.expected.join("\n"),
      )
      : wasm.volume_stage(ticket, bytes.byteLength, series, instance, stack, staging.kind, boundary);
    if (!staged) throw new OcelliError("CommitRefused", "volume staging refused");
  } catch (error) { wasm.volume_release_bulk(ticket); throw error; }
}

/** The Rust response parser selected for one validated HTTP response. */
export type DicomwebResponseKind =
  | { readonly type: "qido-json" }
  | { readonly type: "wado-uri-part10" }
  | { readonly type: "wado-rs-instances"; readonly boundary: string }
  | {
      readonly type: "wado-rs-frames";
      readonly boundary: string;
      readonly mediaType: string;
    };

/** The future F-101 boundary subset needed to commit a DICOMweb response. */
export interface DicomwebResponseSink {
  /** Reserve `len` bytes and return a pointer into linear memory. */
  alloc(len: number): number;
  /** Hand ownership to the response parser selected by `kind`. */
  commit_dicomweb_response(
    ptr: number,
    len: number,
    kind: DicomwebResponseKind,
  ): void;
}

/**
 * Copy `bytes` into the core and hand ownership over.
 *
 * The view is constructed between `alloc` and `set` and is unreachable
 * afterwards, which is the only arrangement that is safe across a memory
 * growth. Do not refactor the view out of this function.
 *
 * The bytes are always f32 samples. A u16 wire goes through
 * `acceptTransferredFrame`. A sink with `commitAllocated` refuses a
 * `sampleFormat` key as an unknown `FrameCommitMeta` option, `UnknownOption`
 * with `error.option` set. A stand-in sink without it does not validate the
 * meta, so it reads an absent or undefined `sampleFormat` as `"f32"`, as
 * the handoff does, and refuses any other value but `"f32"` with
 * `InvalidValue`, the code `acceptTransferredFrame` gives a bad form, before
 * the allocation.
 */
export function writeFrame(
  wasm: WasmMemory,
  session: BulkSink,
  bytes: Uint8Array,
  meta: unknown,
): void {
  if (
    session.commitAllocated === undefined &&
    typeof meta === "object" &&
    meta !== null &&
    (meta as { sampleFormat?: unknown }).sampleFormat !== undefined &&
    (meta as { sampleFormat?: unknown }).sampleFormat !== "f32"
  ) {
    throw new OcelliError("InvalidValue", "writeFrame commits f32 samples only");
  }
  if (session.commitAllocated !== undefined) {
    // The generic refusal names the type. This message is the one callers match.
    if (typeof meta !== "object" || meta === null) {
      throw new OcelliError("InvalidOptions", "frame meta is not an object");
    }
    refuseUnknownOptions("FrameCommitMeta", meta, FRAME_COMMIT_META_KEYS);
    frameCommitMeta(meta);
  }
  const ptr = session.alloc(bytes.byteLength);
  if (ptr === 0) {
    throw new OcelliError("AllocationRefused", "allocation refused");
  }
  const ticket = session.allocationTicket?.() ?? 0;

  try {
    // Build the view AFTER the allocation. Use it immediately. Let it go.
    new Uint8Array(wasm.memory.buffer, ptr, bytes.byteLength).set(bytes);
    const code = commitOwned(session, ptr, bytes.byteLength, meta, ticket, "f32");
    if (code === 0) {
      throw new OcelliError("CommitRefused", "commit refused");
    }
  } catch (error) {
    session.releaseAllocated?.(ticket);
    throw error;
  }
}

/** Write one packed batch through the same allocation/ticket discipline as frames. */
export function writeCommands(
  wasm: WasmMemory,
  sink: CommandSink,
  bytes: Uint8Array,
): number {
  return submitCommands({
    write(ptr, data) {
      // Allocation happened inside submitCommands. Memory growth cannot leave
      // this immediate view pointing at the old allocation.
      new Uint8Array(wasm.memory.buffer, ptr, data.byteLength).set(data);
    },
  }, sink, bytes);
}

/**
 * Adapt the numeric session exports to {@link BulkSink}.
 *
 * `alloc` returns the write address and captures the lifetime ticket.
 * `commitAllocated` accepts only the ticket captured for that alloc.
 * `commit_frame` refuses, including when a later alloc reused the address.
 * A refused `alloc` leaves the previous ticket in place and writes nothing.
 */
export function sessionBulkSink(wasm: SessionBulkExports): BulkSink {
  let ticket = 0;
  return {
    alloc(len: number): number {
      const ptr = wasm.alloc(len);
      if (ptr === 0) {
        return 0;
      }
      ticket = wasm.bulk_ticket();
      return ptr;
    },
    allocationTicket(): number {
      return ticket;
    },
    /**
     * The address is not an authorization. Heap reuse must not select the
     * newest ticket, so this call always refuses and leaves the slot.
     */
    commit_frame(ptr: number, len: number, meta: unknown): number {
      void ptr;
      void len;
      void meta;
      return 0;
    },
    commitAllocated(presented: number, len: number, meta: unknown): number {
      if (presented === 0 || presented !== ticket) {
        return 0;
      }
      const fields = frameCommitMeta(meta);
      let code;
      if (fields.stackIndex !== undefined && fields.stackEpoch !== undefined) {
        if (fields.content !== undefined) {
          if (!wasm.commit_cached_frame) {
            throw new OcelliError("ExportUnavailable", "cached-frame export is unavailable");
          }
          code = wasm.commit_cached_frame(
            presented,
            len,
            fields.viewport,
            fields.columns,
            fields.rows,
            fields.stackIndex,
            fields.stackEpoch,
            fields.content,
          );
        } else {
          if (!wasm.commit_selected_frame) {
            throw new OcelliError("ExportUnavailable", "selected-frame export is unavailable");
          }
          code = wasm.commit_selected_frame(presented, len, fields.viewport, fields.columns, fields.rows, fields.stackIndex, fields.stackEpoch);
        }
      } else code = wasm.commit_frame(
        presented,
        len,
        fields.viewport,
        fields.columns,
        fields.rows,
        fields.generation,
      );
      ticket = 0;
      return code;
    },
    releaseAllocated(presented: number): void {
      if (presented === 0 || presented !== ticket) {
        return;
      }
      wasm.release_bulk(presented);
      ticket = 0;
    },
    /**
     * F-325. The same slot, committed from a u16 wire. Only a cached stack
     * frame takes this route: the other commits have no u16 export, and a
     * u16 wire committed through one would be read as f32 samples. A
     * content id without both stack positions is the same refusal
     * `commitAllocated` makes.
     */
    commitAllocatedU16(presented: number, len: number, meta: unknown): number {
      if (presented === 0 || presented !== ticket) {
        return 0;
      }
      const fields = frameCommitMeta(meta);
      if (
        fields.stackIndex === undefined ||
        fields.stackEpoch === undefined ||
        fields.content === undefined
      ) {
        throw new OcelliError(
          "InvalidValue",
          "a u16 wire is committed only to a cached stack frame",
        );
      }
      if (!wasm.commit_cached_frame_u16) {
        throw new OcelliError("ExportUnavailable", "u16 cached-frame export is unavailable");
      }
      const code = wasm.commit_cached_frame_u16(
        presented,
        len,
        fields.viewport,
        fields.columns,
        fields.rows,
        fields.stackIndex,
        fields.stackEpoch,
        fields.content,
      );
      ticket = 0;
      return code;
    },
  };
}

/**
 * Copy `bytes` into the outstanding session slot and return its ticket.
 *
 * A previous ticket is released first. This does not call `commit_frame`
 * and it does not parse the bytes. There is no `commit_dicomweb_response`
 * export, so the bytes stay in the outstanding slot. That slot is the
 * session's only bulk allocation. `writeFrame`, `writeCommands` and
 * `writeStack` refuse until `release_bulk` drops the ticket.
 * The view is built after `alloc` and is not stored.
 */
export function holdSessionBytes(
  wasm: SessionBulkExports,
  bytes: Uint8Array,
  previousTicket: number,
): number {
  if (previousTicket !== 0) {
    wasm.release_bulk(previousTicket);
  }
  if (bytes.byteLength === 0) {
    return 0;
  }
  const ptr = wasm.alloc(bytes.byteLength);
  if (ptr === 0) {
    return 0;
  }
  const ticket = wasm.bulk_ticket();
  if (ticket === 0) {
    return 0;
  }
  try {
    new Uint8Array(wasm.memory.buffer, ptr, bytes.byteLength).set(bytes);
  } catch (error) {
    wasm.release_bulk(ticket);
    throw error;
  }
  return ticket;
}

/**
 * Copy one complete validated DICOMweb response into the future core sink.
 *
 * F-101 supplies the live Session method. Keeping this operation against a
 * narrow sink proves the allocation and one-write discipline without
 * inventing that command boundary early.
 */
export function writeDicomwebResponse(
  wasm: WasmMemory,
  sink: DicomwebResponseSink,
  bytes: Uint8Array,
  kind: DicomwebResponseKind,
): void {
  const ptr = sink.alloc(bytes.byteLength);
  if (ptr === 0) {
    throw new OcelliError("AllocationRefused", "allocation refused");
  }

  // Build the view AFTER the allocation. Use it immediately. Let it go.
  new Uint8Array(wasm.memory.buffer, ptr, bytes.byteLength).set(bytes);

  sink.commit_dicomweb_response(ptr, bytes.byteLength, kind);
}

/**
 * Copy `[ptr, ptr + len)` out of linear memory into a fresh `ArrayBuffer`.
 *
 * The view is built for this copy and then unreachable. The returned buffer
 * is the section 24 transfer, not a view over wasm memory.
 */
export function exportDecodedFrame(
  wasm: WasmMemory,
  ptr: number,
  len: number,
): ArrayBuffer {
  const copy = new ArrayBuffer(len);

  // Build the view at this read. Use it immediately. Let it go.
  new Uint8Array(copy).set(new Uint8Array(wasm.memory.buffer, ptr, len));

  return copy;
}

/**
 * Copy `buffer` into the core and hand ownership over.
 *
 * A length that disagrees with `meta.bytes` is refused before `alloc`, so a
 * mismatch does not grow linear memory and does not copy. The view is built
 * after `alloc` and is unreachable after `set`. The validated `target`
 * fields are forwarded beside the handoff, so a stack position and a
 * content id select the selected-frame and cached-frame routes through the
 * ticketed sink, as `writeFrame`'s meta does.
 *
 * F-325. `meta.sampleFormat` names the wire's form. A u16 handoff is
 * committed through the sink's u16 export and refused when the sink has
 * none, and its length must be whole words. The exact rule, one or three
 * words per extent pixel, is the render worker's to check against the
 * facts record, which carries the f32 length the decode wrote.
 */
export function acceptTransferredFrame(
  wasm: WasmMemory,
  session: BulkSink,
  buffer: ArrayBuffer,
  meta: HandoffMeta,
  target: FrameCommitMeta,
): void {
  // The generic refusal names the type. This message is the one callers match.
  if (typeof target !== "object" || target === null) {
    throw new OcelliError("InvalidOptions", "frame meta is not an object");
  }
  refuseUnknownOptions("FrameCommitMeta", target, FRAME_COMMIT_META_KEYS);
  const format = sampleFormatOf(meta.sampleFormat);
  if (buffer.byteLength !== meta.bytes) {
    throw new OcelliError(
      "LengthMismatch",
      `handoff length ${buffer.byteLength} disagrees with meta.bytes ${meta.bytes}`,
    );
  }
  if (format === "u16" && meta.bytes % 2 !== 0) {
    throw new OcelliError(
      "LengthMismatch",
      `u16 handoff length ${meta.bytes} is not a whole number of words`,
    );
  }
  const fields = frameCommitMeta(target);
  if (
    format === "u16" &&
    (fields.stackIndex === undefined || fields.stackEpoch === undefined || fields.content === undefined)
  ) {
    // Only a cached stack frame has a u16 export. Refused here, before
    // `alloc`, like the other target refusals.
    throw new OcelliError("InvalidValue", "a u16 wire is committed only to a cached stack frame");
  }
  const committed = { handoff: meta, ...fields };

  const len = buffer.byteLength;
  const ptr = session.alloc(len);
  if (ptr === 0) {
    throw new OcelliError("AllocationRefused", "allocation refused");
  }
  const ticket = session.allocationTicket?.() ?? 0;

  try {
    // Build the view AFTER the allocation. Use it immediately. Let it go.
    new Uint8Array(wasm.memory.buffer, ptr, len).set(new Uint8Array(buffer));
    const code = commitOwned(session, ptr, len, committed, ticket, format);
    if (code === 0) {
      throw new OcelliError("CommitRefused", "commit refused");
    }
  } catch (error) {
    session.releaseAllocated?.(ticket);
    throw error;
  }
}

function commitOwned(
  session: BulkSink,
  ptr: number,
  len: number,
  meta: unknown,
  ticket: number,
  format: SampleFormat,
): number | void {
  if (format === "u16") {
    // A u16 wire is committed through the u16 export or not at all: reading
    // its words as f32 samples would draw a wrong pixel and commit it.
    if (session.commitAllocatedU16 === undefined) {
      throw new OcelliError(
        "ExportUnavailable",
        "the sink has no u16 frame commit export",
      );
    }
    return session.commitAllocatedU16(ticket, len, meta);
  }
  if (session.commitAllocated !== undefined) {
    return session.commitAllocated(ticket, len, meta);
  }
  return session.commit_frame(ptr, len, meta);
}

/**
 * The wire form a handoff names, checked.
 *
 * Absent is `f32`, the form `writeFrame` and every caller before F-325
 * sends. A u16 wire is never inferred from its length: a length that is
 * half the f32 length proves nothing about the words, so the form is named
 * and any other value is refused.
 */
function sampleFormatOf(value: unknown): SampleFormat {
  if (value === undefined) return "f32";
  if (value !== "f32" && value !== "u16") {
    throw new OcelliError("InvalidValue", "handoff sampleFormat is not f32 or u16");
  }
  return value;
}

function frameCommitMeta(meta: unknown): FrameCommitMeta {
  if (typeof meta !== "object" || meta === null) {
    throw new OcelliError("InvalidOptions", "frame meta is not an object");
  }
  const record = meta as {
    viewport?: unknown;
    columns?: unknown;
    rows?: unknown;
    generation?: unknown;
    stackIndex?: unknown;
    stackEpoch?: unknown;
    content?: unknown;
  };
  const selection = record.stackIndex !== undefined || record.stackEpoch !== undefined;
  const positioned = record.stackIndex !== undefined && record.stackEpoch !== undefined;
  // A content id without both of its stack positions would be accepted and
  // then silently dropped, because only a stack commit fills the cache.
  // F-230's rule for this key is a refusal, not a silent drop.
  if (record.content !== undefined && !positioned) {
    throw new OcelliError(
      "InvalidValue",
      "content needs both stackIndex and stackEpoch",
    );
  }
  const cached = positioned && record.content !== undefined;
  return {
    viewport: u32(record.viewport, "viewport"),
    columns: u32(record.columns, "columns"),
    rows: u32(record.rows, "rows"),
    generation: u32(record.generation, "generation"),
    ...(selection ? { stackIndex: u32(record.stackIndex, "stackIndex"), stackEpoch: u32(record.stackEpoch, "stackEpoch") } : {}),
    ...(cached ? { content: u64(record.content, "content") } : {}),
  };
}

function u32(value: unknown, name: string): number {
  if (
    typeof value !== "number" ||
    !Number.isInteger(value) ||
    value < 0 ||
    value > 0xffff_ffff
  ) {
    throw new OcelliError("InvalidValue", `${name} is not a u32`);
  }
  return value;
}

function u64(value: unknown, name: string): bigint {
  if (
    typeof value !== "bigint" ||
    value < 0n ||
    value > 0xffff_ffff_ffff_ffffn
  ) {
    throw new OcelliError("InvalidValue", `${name} is not a u64`);
  }
  return value;
}

/**
 * The content id of one frame's encoded bytes, hashed in the core.
 *
 * F-231 decision 8. The UID, the transfer syntax UID and the encoded bytes
 * are written back to back into the bulk slot and `content_id` hashes them
 * through `ContentId::of`, so there is one FNV-1a in the product and it is
 * the Rust one. The slot is dropped by the export itself. `undefined` from
 * the export is a refusal, because `0` is a legitimate id, and this throws
 * `CommitRefused` for it.
 */
export function contentId(
  wasm: SessionBulkExports & {
    content_id(ticket: number, len: number, uidLen: number, tsLen: number): bigint | undefined;
  },
  sopInstanceUid: string,
  transferSyntaxUid: string,
  encoded: Uint8Array,
): bigint {
  const uid = new TextEncoder().encode(sopInstanceUid);
  const transferSyntax = new TextEncoder().encode(transferSyntaxUid);
  const bytes = new Uint8Array(
    uid.byteLength + transferSyntax.byteLength + encoded.byteLength,
  );
  bytes.set(uid, 0);
  bytes.set(transferSyntax, uid.byteLength);
  bytes.set(encoded, uid.byteLength + transferSyntax.byteLength);
  const ptr = wasm.alloc(bytes.byteLength);
  if (ptr === 0) {
    throw new OcelliError("AllocationRefused", "allocation refused");
  }
  const ticket = wasm.bulk_ticket();
  try {
    // Build the view AFTER the allocation. Use it immediately. Let it go.
    new Uint8Array(wasm.memory.buffer, ptr, bytes.byteLength).set(bytes);
    const id = wasm.content_id(
      ticket,
      bytes.byteLength,
      uid.byteLength,
      transferSyntax.byteLength,
    );
    if (id === undefined) {
      throw new OcelliError("CommitRefused", "content id refused");
    }
    return id;
  } catch (error) {
    wasm.release_bulk(ticket);
    throw error;
  }
}

/**
 * Section 24's decode-to-render message and the list `postMessage` transfers.
 *
 * The buffer in the message and the buffer in the list are the same object.
 * This function does not call `postMessage` and does not copy `buffer`.
 */
export function transferredFrameMessage(
  frameId: number,
  buffer: ArrayBuffer,
  meta: HandoffMeta,
): { readonly message: FrameMessage; readonly transfer: ArrayBuffer[] } {
  return {
    message: { kind: "frame", frameId, buffer, meta },
    transfer: [buffer],
  };
}


/** Internal decode-leaf transport. Deliberately absent from the core index. */
export interface DisplayAspectRecord {
  readonly rowStep: number;
  readonly columnStep: number;
  readonly source: number;
  readonly status: number;
  readonly sourceFrame: number;
  readonly duplicates: number;
}

/**
 * Read the private fixed32 scalar wire after the caller's native getters.
 * The fresh memory view cannot escape. No wire ArrayBuffer is copied.
 * Semantic/source admission belongs to the owning worker, not this reader.
 */
export function readDisplayAspectRecord(wasm: WasmMemory, ptr: number, len: number): DisplayAspectRecord {
  if (len !== 32 || !Number.isInteger(ptr) || ptr <= 0 || ptr > 0xffff_ffff
    || ptr > wasm.memory.buffer.byteLength - 32) {
    throw new OcelliError("InvalidValue", "private aspect record range is invalid");
  }
  const view = new DataView(wasm.memory.buffer, ptr, 32);
  return { rowStep: view.getFloat64(0, true), columnStep: view.getFloat64(8, true),
    source: view.getUint32(16, true), status: view.getUint32(20, true),
    sourceFrame: view.getUint32(24, true), duplicates: view.getUint32(28, true) };
}


/** Private render-only scalar export, consumed from the bulk leaf by workers. */
export interface CpuCanvasResizeExports extends WasmMemory {
  previewCpuCanvasResize(cssWidth: number, cssHeight: number, dpr: number): number;
}

/**
 * Obtain native future extent, then copy its fixed8 record before another
 * native call or await. No wasm view or record buffer escapes this adapter.
 * Input arithmetic/admission remains native, not a duplicate JS formula.
 */
export function previewCpuCanvasResize(
  wasm: CpuCanvasResizeExports, cssWidth: number, cssHeight: number, dpr: number,
): { width: number; height: number } {
  const pointer = wasm.previewCpuCanvasResize(cssWidth, cssHeight, dpr);
  if (!Number.isInteger(pointer) || pointer <= 0 || pointer > 0xffff_ffff
    || pointer > wasm.memory.buffer.byteLength - 8) {
    throw new OcelliError("InvalidValue", "private cpu resize preview range is invalid");
  }
  const copied = new DataView(exportDecodedFrame(wasm, pointer, 8));
  return { width: copied.getUint32(0, true), height: copied.getUint32(4, true) };
}
