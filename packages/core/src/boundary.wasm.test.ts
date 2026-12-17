/**
 * The built wasm session, called through the public helpers.
 *
 * `npm run test` does not build the module and does not collect this file.
 * Build it, then run this file alone:
 *
 *     wasm-pack build crates/ocelli-wasm --dev --target web \
 *       --out-dir target/boundary-wasm
 *     npx vitest run --config vitest.boundary.config.ts
 *
 * A missing module is a failure of this file, not a skip. A dev build is not
 * a release-size measurement and not a browser-worker observation.
 */
import { env } from "node:process";
import { readFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { describe, expect, it } from "vitest";

import {
  acceptTransferredFrame,
  COLORMAP_BYTE,
  COMMAND_ID,
  contentId,
  decodeNamedEvent,
  drainRing,
  EVENT_HEADER_BYTES,
  EVENT_STRIDE,
  FLAG_INVERT,
  FLAG_LOADING,
  frameResident,
  INVERT_BYTE,
  OcelliError,
  releaseFrame,
  releaseSeries,
  RING_EVENT_KIND,
  sessionBulkSink,
  sessionCommandSink,
  setFrameBudget,
  showResident,
  restoreSessionSnapshot,
  sessionSnapshot,
  sessionSnapshotError,
  SNAPSHOT_ERROR,
  SNAPSHOT_MAGIC,
  packCommands,
  parseSnapshot,
  PRESET_BYTE,
  readViewportState,
  submitCommands,
  VOI_FUNCTION_BYTE,
  writeFrame,
  writeCommands,
  writeStack,
} from "./index.js";
import { previewCpuCanvasResize, writeVolumeInstance, type SessionVolumeExports } from "./bulk.js";
import type { CacheReleasedPayload, PackedCommand } from "./index.js";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const MODULE = env.OCELLI_BOUNDARY_MODULE ?? "crates/ocelli-wasm/target/boundary-wasm";
const GLUE = join(ROOT, MODULE, "ocelli_wasm.js");
const WASM = join(ROOT, MODULE, "ocelli_wasm_bg.wasm");
const MAX_BULK_BYTES = 67_108_864;

interface BuiltExports {
  memory: WebAssembly.Memory;
  alloc(len: number): number;
  bulk_ticket(): number;
  release_bulk(ticket: number): number;
  apply_commands(ticket: number, len: number): number;
  configure_stack(ticket: number, len: number): number;
  commit_selected_frame(ticket: number, len: number, viewport: number, columns: number, rows: number, index: number, epoch: number): number;
  copy_state(): Uint8Array;
  drain_events(): Uint8Array;
  snapshot(): Uint8Array;
  snapshot_error(): number;
  restore_snapshot(bytes: Uint8Array): number;
  bindCpuCanvas(
    canvas: unknown,
    cssWidth: number,
    cssHeight: number,
    dpr: number,
  ): void;
  previewCpuCanvasResize(cssWidth:number,cssHeight:number,dpr:number):number;
  setCpuInterpolation(mode:number):void;
  publishCpuCanvas(): void;
  publishCpuInteraction(): void;
  publishCpuColor(photometric: number): void;
  commit_frame(
    ticket: number,
    len: number,
    viewport: number,
    columns: number,
    rows: number,
    generation: number,
  ): number;
  set_frame_budget(bytes: number): number;
  commit_cached_frame(
    ticket: number,
    len: number,
    viewport: number,
    columns: number,
    rows: number,
    index: number,
    epoch: number,
    content: bigint,
  ): number;
  frame_resident(
    index: number,
    epoch: number,
    content: bigint,
    columns: number,
    rows: number,
  ): number;
  show_resident(
    index: number,
    epoch: number,
    content: bigint,
    columns: number,
    rows: number,
  ): number;
  release_series(series: bigint): number;
  release_frame(series: bigint, instance: number, frame: number): number;
  request_frame_pressure(): number;
  content_id(ticket: number, len: number, uidLen: number, tsLen: number): bigint | undefined;
  [name: string]: unknown;
}

// The wasm session is `StackViewport::try_identity(1)`.
const META = { viewport: 1, columns: 1, rows: 1, generation: 1 };

/**
 * Node has no `OffscreenCanvas` or `ImageData`. `publishCpuCanvas` needs both
 * to blit a frame, so this test supplies the smallest objects the wasm side
 * reads: a canvas with width, height and a 2d context, and an `ImageData`.
 * The constructor accepts both DOM forms, `new ImageData(width, height)` and
 * `new ImageData(data, width[, height])`. The second is the one the blit
 * uses: the wasm side builds a `Uint8ClampedArray` view over the presented
 * bytes in linear memory and hands it here, and the DOM keeps that array as
 * the image's own pixels rather than copying it, so this stub does the same.
 * `putImageData` records the blitted image and counts the blits, which is how
 * the transferred-frame test observes the kept frame's pixels across its
 * refusals. The globals are installed by the tests that call the CPU canvas
 * exports, and the recording changes nothing they observe: those tests read
 * the drained ring, never the recording.
 */
class StubImageData {
  readonly data: Uint8ClampedArray;

  constructor(dataOrWidth: Uint8ClampedArray | number, widthOrHeight: number) {
    if (typeof dataOrWidth === "number") {
      this.data = new Uint8ClampedArray(dataOrWidth * widthOrHeight * 4);
    } else {
      this.data = dataOrWidth;
    }
  }
}

class StubContext {
  /** The image of the latest blit, null before the first. */
  lastImage: StubImageData | null = null;
  /** How many times the wasm side blitted. */
  blits = 0;
  /** The remaining blits that throw instead of recording: the built
   * target's blit failure, one `putImageData` rejection at a time. */
  failBlits = 0;
  /** Every putImageData call, counted before any failure. */
  attempts = 0;

  putImageData(image: unknown, ...rest: unknown[]): void {
    void rest;
    this.attempts += 1;
    if (this.failBlits > 0) {
      this.failBlits -= 1;
      throw new Error("canvas blit failed");
    }
    this.blits += 1;
    this.lastImage = image instanceof StubImageData ? image : null;
  }
}

class StubCanvas {
  width = 0;
  height = 0;
  private readonly context = new StubContext();

  constructor(failBlits = 0) {
    this.context.failBlits = failBlits;
  }

  getContext(kind: string): StubContext | null {
    return kind === "2d" ? this.context : null;
  }

  /** The blit recording, for the kept-frame comparison in the transferred-frame test. */
  get recording(): StubContext {
    return this.context;
  }
}

/** The blitted pixels of a stub canvas, failing the test if nothing blitted. */
function blittedPixels(canvas: StubCanvas): number[] {
  const image = canvas.recording.lastImage;
  if (image === null) {
    throw new Error("the publish did not blit");
  }
  return Array.from(image.data);
}

function installCanvasStubs(): void {
  const globals = globalThis as unknown as Record<string, unknown>;
  globals.ImageData = StubImageData;
  globals.OffscreenCanvas = StubCanvas;
  globals.OffscreenCanvasRenderingContext2D = StubContext;
}

let instance = 0;
async function loadModule(): Promise<BuiltExports> {
  const glue = await import(`${pathToFileURL(GLUE).href}?instance=${instance++}`);
  const bytes = await readFile(WASM);
  const exports = await glue.default({ module_or_path: bytes });
  return {
    ...exports,
    bindCpuCanvas: glue.bindCpuCanvas,
    previewCpuCanvasResize: glue.previewCpuCanvasResize,
    copy_state: glue.copy_state,
    drain_events: glue.drain_events,
    snapshot: glue.snapshot,
    snapshot_error: glue.snapshot_error,
    restore_snapshot: glue.restore_snapshot,
    // The F-231 exports are re-taken from the glue like the ones above:
    // the raw export of an Option<u64> is a flag and value pair, and the
    // wrapped name is the one the public surface answers with.
    set_frame_budget: glue.set_frame_budget,
    commit_cached_frame: glue.commit_cached_frame,
    frame_resident: glue.frame_resident,
    show_resident: glue.show_resident,
    release_series: glue.release_series,
    release_frame: glue.release_frame,
    request_frame_pressure: glue.request_frame_pressure,
    content_id: glue.content_id,
    // F-246. The Result<(), String> exports throw through the wrapped names,
    // the canvas convention, and answer a flag pair through the raw ones.
    setCpuInterpolation: glue.setCpuInterpolation,
    publishCpuCanvas: glue.publishCpuCanvas,
    publishCpuColor: glue.publishCpuColor,
  } as BuiltExports;
}

function fill(memory: WebAssembly.Memory, ptr: number, bytes: Uint8Array): void {
  new Uint8Array(memory.buffer, ptr, bytes.byteLength).set(bytes);
}

function read(memory: WebAssembly.Memory, ptr: number, len: number): number[] {
  return Array.from(new Uint8Array(memory.buffer, ptr, len));
}

function submit(wasm: BuiltExports, bytes: Uint8Array): number {
  return submitCommands(
    {
      write(ptr, payload) {
        new Uint8Array(wasm.memory.buffer, ptr, payload.byteLength).set(payload);
      },
    },
    sessionCommandSink(wasm),
    bytes,
  );
}

function commandBytes(kind: number, payload: readonly number[]): Uint8Array {
  const bytes = new Uint8Array(8 + payload.length);
  const view = new DataView(bytes.buffer);
  view.setUint16(0, kind, true);
  view.setUint16(2, 1, true);
  view.setUint32(4, payload.length, true);
  payload.forEach((byte, index) => view.setUint8(8 + index, byte));
  return bytes;
}

function f64(value: number): number[] {
  const buffer = new ArrayBuffer(8);
  new DataView(buffer).setFloat64(0, value, true);
  return [...new Uint8Array(buffer)];
}

/** The refusal code of one drive, or a marker when nothing was refused. */
function codeOf(drive: () => unknown): string {
  try {
    drive();
  } catch (error) {
    if (error instanceof OcelliError) {
      return error.code;
    }
    throw error;
  }
  return "no refusal";
}

const EVERY_KIND: readonly PackedCommand[] = [
  { kind: "Fit", width: 800, height: 600, columns: 512, rows: 512 },
  { kind: "Pan", x: 1, y: 2 },
  { kind: "Zoom", factor: 2 },
  { kind: "Rotate", radians: 0 },
  { kind: "FlipHorizontal", enabled: true },
  { kind: "FlipVertical", enabled: true },
  { kind: "SetWindow", centre: 40, width: 400, function: "linear" },
  { kind: "ApplyPreset", preset: "soft_tissue" },
  { kind: "SetInvert", invert: "inverse" },
  { kind: "SetColormap", colormap: "stops" },
  { kind: "Scroll", step: 1 },
];

describe("wasm session boundary", () => {
  it("installs ordered keys and refuses stale selection through the public bulk adapter", async () => {
    const wasm = await loadModule();
    const keys = [{ series: 1n, instance: 1, frame: 7 }, { series: 1n, instance: 1, frame: 3 }];
    const epoch = writeStack(wasm, keys);
    expect(epoch).toBeGreaterThan(0);
    const state = () => {
      const bytes = wasm.copy_state();
      return new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    };
    expect(state().getUint32(76, true)).toBe(2);
    expect(state().getUint32(72, true)).toBe(0);
    const sink = sessionBulkSink(wasm);
    const frame = new Uint8Array(new Float32Array([40]).buffer);
    expect(() => writeFrame(wasm, sink, frame, { ...META, stackEpoch: epoch })).toThrow(/stackIndex/);
    expect(wasm.bulk_ticket()).toBe(0);
    writeFrame(wasm, sink, frame, { ...META, stackIndex: 0, stackEpoch: epoch });
    const commands = sessionCommandSink(wasm);
    expect(writeCommands(wasm, commands, packCommands(1, [{ kind: "Scroll", step: 1 }]))).toBe(1);
    expect(state().getUint32(72, true)).toBe(1);
    expect(state().getUint32(80, true) & 2).toBe(2);
    expect(() => writeFrame(wasm, sink, frame, { ...META, stackIndex: 0, stackEpoch: epoch })).toThrow(/commit refused/);
    expect(wasm.bulk_ticket()).toBe(0);
    writeFrame(wasm, sink, frame, { ...META, stackIndex: 1, stackEpoch: epoch });
    expect(state().getUint32(80, true) & 2).toBe(0);
    const next = writeStack(wasm, keys);
    expect(next).not.toBe(epoch);
    expect(() => writeFrame(wasm, sink, frame, { ...META, stackIndex: 0, stackEpoch: epoch })).toThrow(/commit refused/);
    expect(() => writeFrame(wasm, sink, frame, META)).toThrow(/commit refused/);
    writeFrame(wasm, sink, frame, { ...META, stackIndex: 0, stackEpoch: next });
  });
  it("commits a transferred frame at the current selection and refuses a stale one", async () => {
    // AC5, the built module over the public helpers. The transferred-frame
    // copy of the writeStack test above. With the epoch writeStack
    // returned and the current index the frame commits, and a stale epoch
    // or a different index is the coded refusal. The slot is released by
    // the session inside the refused export, so bulk_ticket() answers 0.
    // The committed frame is kept: an interaction publish before the
    // refusals and one after hand the stub canvas the same image, each
    // observation counting its blit, so a refusal that cleared the
    // retained frame fails the blit count and one that replaced it fails
    // the pixel comparison. That comparison can only fail if the blit
    // answers the committed value. A 1 by 1 Float32 frame under the Fit
    // alone does not answer it: without a window 40, 41, 42 and 43 blit
    // byte-identical images. So the case submits a Fit to the canvas
    // size and a narrow window after binding the canvas, and the final
    // transfer is the control: its publish asserts a different value
    // changes the blit.
    installCanvasStubs();
    const wasm = await loadModule();
    const keys = [0, 1].map((instance) => ({ series: 5n, instance, frame: 0 }));
    const epoch = writeStack(wasm, keys);
    expect(epoch).toBeGreaterThan(0);
    const sink = sessionBulkSink(wasm);
    const meta = { series: 5, instance: 0, frame: 0, bytes: 4 };
    const target = { viewport: 1, columns: 1, rows: 1, generation: 1 };
    const sliceIndex = () => readViewportState(wasm.copy_state())?.sliceIndex;
    const canvas = new StubCanvas();
    wasm.bindCpuCanvas(canvas, 80, 40, 1);
    // The window is what makes the blit answer the committed value, so
    // the kept-frame comparison below compares two images that can
    // differ, not two constants.
    expect(
      submit(
        wasm,
        packCommands(1, [
          { kind: "Fit", width: 80, height: 40, columns: 1, rows: 1 },
          { kind: "SetWindow", centre: 41, width: 10, function: "linear" },
        ]),
      ),
    ).toBe(2);

    acceptTransferredFrame(
      { memory: wasm.memory },
      sink,
      new Float32Array([40]).buffer,
      meta,
      { ...target, stackIndex: 0, stackEpoch: epoch },
    );
    expect(wasm.bulk_ticket()).toBe(0);
    expect(sliceIndex()).toBe(0);
    wasm.publishCpuInteraction();
    expect(canvas.recording.blits).toBe(1);
    const kept = blittedPixels(canvas);

    expect(
      codeOf(() =>
        acceptTransferredFrame(
          { memory: wasm.memory },
          sink,
          new Float32Array([41]).buffer,
          meta,
          { ...target, stackIndex: 0, stackEpoch: epoch - 1 },
        ),
      ),
    ).toBe("CommitRefused");
    expect(wasm.bulk_ticket()).toBe(0);

    expect(
      codeOf(() =>
        acceptTransferredFrame(
          { memory: wasm.memory },
          sink,
          new Float32Array([42]).buffer,
          meta,
          { ...target, stackIndex: 1, stackEpoch: epoch },
        ),
      ),
    ).toBe("CommitRefused");
    expect(wasm.bulk_ticket()).toBe(0);
    expect(sliceIndex()).toBe(0);

    wasm.publishCpuInteraction();
    expect(canvas.recording.blits).toBe(2);
    expect(blittedPixels(canvas)).toEqual(kept);

    // The refusals leave the slot free, so the next current transfer
    // commits through the same caller.
    acceptTransferredFrame(
      { memory: wasm.memory },
      sink,
      new Float32Array([43]).buffer,
      meta,
      { ...target, stackIndex: 0, stackEpoch: epoch },
    );
    expect(wasm.bulk_ticket()).toBe(0);
    // Control for the kept-frame comparison: a different value at the
    // current selection changes the blit, so that comparison can fail.
    wasm.publishCpuInteraction();
    expect(canvas.recording.blits).toBe(3);
    expect(blittedPixels(canvas)).not.toEqual(kept);
  });
  it.each([false, true])("refuses malformed shape before replacing published pixels and cache (cached=%s)", async (cached) => {
    // F-279 AC9. 2*2 pixels require4 mono or12 RGB f32 samples.
    // Neither5 samples nor a partial f32 is a frame. The huge extent's
    // pixel count fitsu64 but its4/12-byte products do not.
    installCanvasStubs();
    const wasm = await loadModule();
    const epoch = writeStack(wasm, [{ series: 5n, instance: 0, frame: 0 }]);
    if (cached) setFrameBudget(wasm, 4096);
    const sink = sessionBulkSink(wasm);
    const meta = { viewport: 1, columns: 2, rows: 2, generation: 1, stackIndex: 0, stackEpoch: epoch };
    const target = (content: bigint) => cached ? { ...meta, content } : meta;
    const bytes = (values: number[]) => new Uint8Array(new Float32Array(values).buffer);
    const canvas = new StubCanvas();
    wasm.bindCpuCanvas(canvas, 80, 40, 1);
    expect(submit(wasm, packCommands(1, [
      { kind: "Fit", width: 80, height: 40, columns: 2, rows: 2 },
      { kind: "SetWindow", centre: 41, width: 10, function: "linear" },
    ]))).toBe(2);
    writeFrame(wasm, sink, bytes([40, 41, 42, 43]), target(1n));
    wasm.publishCpuInteraction();
    const pixels = blittedPixels(canvas);
    const state = Array.from(wasm.copy_state());
    expect(pixels.length).toBeGreaterThan(0);
    expect(pixels.some((value, index) => index % 4 !== 3 && value > 0)).toBe(true);
    if (cached) expect(frameResident(wasm, { index: 0, epoch, content: 1n, columns: 2, rows: 2 })).toBe(true);
    const cases = [
      { data: bytes([100, 200, 300, 400, 500]), columns: 2, rows: 2 },
      { data: new Uint8Array([1, 2, 3]), columns: 2, rows: 2 },
      { data: new Uint8Array(8), columns: 1, rows: 1 },
      { data: new Uint8Array(0), columns: 1, rows: 1 },
      { data: new Uint8Array(0), columns: 2147483648, rows: 2147483648 },
    ];
    for (const wrong of cases) {
      expect(() => writeFrame(wasm, sink, wrong.data, { ...target(2n), columns: wrong.columns, rows: wrong.rows })).toThrow(/commit refused/);
      expect(wasm.bulk_ticket()).toBe(0);
      expect(Array.from(wasm.copy_state())).toEqual(state);
      if (cached) {
        expect(frameResident(wasm, { index: 0, epoch, content: 1n, columns: 2, rows: 2 })).toBe(true);
        expect(frameResident(wasm, { index: 0, epoch, content: 2n, columns: wrong.columns, rows: wrong.rows })).toBe(false);
      }
      wasm.publishCpuInteraction();
      expect(blittedPixels(canvas)).toEqual(pixels);
    }
    // A different valid mono retry must change the physical blit too.
    writeFrame(wasm, sink, bytes([43, 43, 43, 43]), target(3n));
    expect(wasm.bulk_ticket()).toBe(0);
    wasm.publishCpuInteraction();
    expect(blittedPixels(canvas)).not.toEqual(pixels);
    // A valid RGB retry has exactly12 samples. LINEAR128/256 maps
    // display RGB10/20/30 to the same bytes, PS3.3 C.11.2.1.2.1.
    expect(submit(wasm, packCommands(1, [
      { kind: "SetWindow", centre: 128, width: 256, function: "linear" },
    ]))).toBe(1);
    writeFrame(wasm, sink, bytes([10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30]), target(4n));
    expect(wasm.bulk_ticket()).toBe(0);
    wasm.publishCpuColor(1);
    const retry = blittedPixels(canvas);
    expect(retry).not.toEqual(pixels);
    const centre = (Math.floor(canvas.height / 2) * canvas.width + Math.floor(canvas.width / 2)) * 4;
    expect(retry.slice(centre, centre + 4)).toEqual([10, 20, 30, 255]);
    if (cached) expect(frameResident(wasm, { index: 0, epoch, content: 4n, columns: 2, rows: 2 })).toBe(true);
  });
  it("refuses address 0, reuses an address only with a new ticket, and commits through writeFrame", async () => {
    const wasm = await loadModule();
    const before = read(wasm.memory, 0, 8);

    expect(wasm.alloc(MAX_BULK_BYTES + 1)).toBe(0);
    expect(read(wasm.memory, 0, 8)).toEqual(before);
    expect(wasm.bulk_ticket()).toBe(0);

    const held = wasm.alloc(8);
    const heldTicket = wasm.bulk_ticket();
    expect(held).not.toBe(0);
    expect(heldTicket).not.toBe(0);
    expect(heldTicket).not.toBe(held);
    fill(wasm.memory, held, new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]));
    const occupied = read(wasm.memory, held, 8);

    expect(wasm.alloc(8)).toBe(0);
    expect(read(wasm.memory, 0, 8)).toEqual(before);
    expect(read(wasm.memory, held, 8)).toEqual(occupied);
    expect(wasm.bulk_ticket()).toBe(heldTicket);

    const sink = sessionBulkSink(wasm);
    expect(() => writeFrame({ memory: wasm.memory }, sink, new Uint8Array(4), META)).toThrow(
      "allocation refused",
    );
    expect(read(wasm.memory, 0, 8)).toEqual(before);
    expect(wasm.bulk_ticket()).toBe(heldTicket);
    expect(wasm.commit_frame(0, 8, 1, 1, 1, 1)).toBe(0);
    expect(wasm.bulk_ticket()).toBe(heldTicket);
    expect(wasm.commit_frame(heldTicket, 8, 1, 2, 1, 1)).toBe(1);
    expect(wasm.bulk_ticket()).toBe(0);

    const emptyA = wasm.alloc(0);
    const ticketA = wasm.bulk_ticket();
    expect(wasm.commit_frame(ticketA, 0, 1, 0, 0, 1)).toBe(1);
    const emptyB = wasm.alloc(0);
    const ticketB = wasm.bulk_ticket();
    expect(emptyA).toBe(emptyB);
    expect(ticketA).not.toBe(ticketB);
    expect(wasm.commit_frame(ticketA, 0, 1, 0, 0, 1)).toBe(0);
    expect(wasm.bulk_ticket()).toBe(ticketB);
    expect(wasm.commit_frame(ticketB, 0, 1, 0, 0, 1)).toBe(1);

    const first = wasm.alloc(4);
    const firstTicket = wasm.bulk_ticket();
    fill(wasm.memory, first, new Uint8Array([9, 8, 7, 6]));
    expect(wasm.commit_frame(firstTicket, 4, 1, 1, 1, 1)).toBe(1);
    const second = wasm.alloc(4);
    const secondTicket = wasm.bulk_ticket();
    expect(second).toBe(first);
    expect(secondTicket).not.toBe(firstTicket);
    fill(wasm.memory, second, new Uint8Array([4, 3, 2, 1]));
    expect(wasm.commit_frame(firstTicket, 4, 1, 1, 1, 1)).toBe(0);
    expect(read(wasm.memory, second, 4)).toEqual([4, 3, 2, 1]);
    expect(wasm.commit_frame(secondTicket, 4, 1, 1, 1, 1)).toBe(1);

    const accepted = new Uint8Array([11, 12, 13, 14]);
    writeFrame({ memory: wasm.memory }, sessionBulkSink(wasm), accepted, META);
    expect(wasm.bulk_ticket()).toBe(0);

    const grownBefore = wasm.memory.buffer.byteLength;
    const grownLen = Math.min(grownBefore, 1_048_576);
    writeFrame(
      { memory: wasm.memory },
      sessionBulkSink(wasm),
      new Uint8Array(grownLen),
      { ...META, columns: grownLen / 4, rows: 1 },
    );
    expect(wasm.memory.buffer.byteLength).toBeGreaterThan(grownBefore);
    writeFrame({ memory: wasm.memory }, sessionBulkSink(wasm), accepted, META);

    const inclusive = wasm.alloc(MAX_BULK_BYTES);
    expect(inclusive).not.toBe(0);
    expect(wasm.commit_frame(wasm.bulk_ticket(), MAX_BULK_BYTES, 1, 4096, 4096, 1)).toBe(1);
  });

  it("keeps a copied state and ring readable across a later memory growth", async () => {
    const wasm = await loadModule();
    writeFrame(
      { memory: wasm.memory },
      sessionBulkSink(wasm),
      new Uint8Array(new Float32Array([40]).buffer),
      META,
    );
    const state = wasm.copy_state();
    const stateBefore = Array.from(state);
    const ring = wasm.drain_events();
    const ringBefore = Array.from(ring);
    const memoryBefore = wasm.memory.buffer;
    const grownBefore = memoryBefore.byteLength;
    const grownLen = Math.min(grownBefore, 1_048_576);
    writeFrame(
      { memory: wasm.memory },
      sessionBulkSink(wasm),
      new Uint8Array(grownLen),
      { ...META, columns: grownLen / 4, rows: 1 },
    );
    expect(wasm.memory.buffer.byteLength).toBeGreaterThan(grownBefore);
    // A view over wasm memory would carry the pre-growth buffer and detach on
    // growth. A copy carries its own buffer, so it is neither the pre-growth
    // buffer nor the post-growth one.
    expect(state.buffer).not.toBe(memoryBefore);
    expect(state.buffer).not.toBe(wasm.memory.buffer);
    expect(state.byteLength).toBe(96);
    expect(Array.from(state)).toEqual(stateBefore);
    expect(ring.buffer).not.toBe(memoryBefore);
    expect(ring.buffer).not.toBe(wasm.memory.buffer);
    expect(ring.byteLength).toBeGreaterThanOrEqual(16);
    expect(Array.from(ring)).toEqual(ringBefore);
  });

  it("applies a command through the public sink and rejects a stale ticket", async () => {
    const wasm = await loadModule();
    const packed = packCommands(1, [{ kind: "Zoom", factor: 2 }]);
    let writes = 0;
    const applied = submitCommands(
      {
        write(ptr, bytes) {
          writes += 1;
          new Uint8Array(wasm.memory.buffer, ptr, bytes.byteLength).set(bytes);
        },
      },
      sessionCommandSink(wasm),
      packed,
    );
    expect(writes).toBe(1);
    expect(applied).toBe(1);

    const held = wasm.alloc(packed.byteLength);
    const heldTicket = wasm.bulk_ticket();
    new Uint8Array(wasm.memory.buffer, held, packed.byteLength).set(packed);
    writes = 0;
    const refused = submitCommands(
      {
        write() {
          writes += 1;
        },
      },
      sessionCommandSink(wasm),
      packed,
    );
    expect(refused).toBe(0);
    expect(writes).toBe(0);
    expect(wasm.bulk_ticket()).toBe(heldTicket);
    expect(wasm.apply_commands(heldTicket, packed.byteLength)).toBe(1);

    const again = wasm.alloc(packed.byteLength);
    const againTicket = wasm.bulk_ticket();
    expect(again).toBe(held);
    expect(againTicket).not.toBe(heldTicket);
    new Uint8Array(wasm.memory.buffer, again, packed.byteLength).set(packed);
    expect(wasm.apply_commands(heldTicket, packed.byteLength)).toBe(0);
    expect(wasm.apply_commands(againTicket, packed.byteLength)).toBe(1);
  });

  it("keeps a reused address from authorizing the newest public ticket", async () => {
    const wasm = await loadModule();
    const sink = sessionBulkSink(wasm);
    const first = sink.alloc(4);
    const firstTicket = sink.allocationTicket?.() ?? 0;
    expect(first).not.toBe(0);
    expect(firstTicket).not.toBe(0);
    fill(wasm.memory, first, new Uint8Array([9, 8, 7, 6]));
    expect(sink.commit_frame(first, 4, META)).toBe(0);
    expect(wasm.bulk_ticket()).toBe(firstTicket);
    expect(sink.commitAllocated?.(firstTicket, 4, META)).toBe(1);
    expect(wasm.bulk_ticket()).toBe(0);

    const second = sink.alloc(4);
    const secondTicket = sink.allocationTicket?.() ?? 0;
    expect(second).toBe(first);
    expect(secondTicket).not.toBe(firstTicket);
    fill(wasm.memory, second, new Uint8Array([4, 3, 2, 1]));
    expect(sink.commit_frame(first, 4, META)).toBe(0);
    expect(sink.commitAllocated?.(firstTicket, 4, META)).toBe(0);
    expect(wasm.bulk_ticket()).toBe(secondTicket);
    expect(read(wasm.memory, second, 4)).toEqual([4, 3, 2, 1]);
    expect(sink.commitAllocated?.(secondTicket, 4, META)).toBe(1);

    const packed = packCommands(1, [{ kind: "Zoom", factor: 2 }]);
    const commands = sessionCommandSink(wasm);
    const held = commands.alloc(packed.byteLength);
    const heldTicket = commands.allocationTicket?.() ?? 0;
    fill(wasm.memory, held, packed);
    expect(commands.apply_commands(held, packed.byteLength)).toBe(0);
    expect(wasm.bulk_ticket()).toBe(heldTicket);
    expect(commands.applyAllocated?.(heldTicket, packed.byteLength)).toBe(1);

    const again = commands.alloc(packed.byteLength);
    const againTicket = commands.allocationTicket?.() ?? 0;
    expect(again).toBe(held);
    expect(againTicket).not.toBe(heldTicket);
    fill(wasm.memory, again, packed);
    expect(commands.apply_commands(again, packed.byteLength)).toBe(0);
    expect(commands.applyAllocated?.(heldTicket, packed.byteLength)).toBe(0);
    expect(wasm.bulk_ticket()).toBe(againTicket);
    expect(commands.applyAllocated?.(againTicket, packed.byteLength)).toBe(1);
  });

  it("recovers from bad metadata and a write failure on one live module", async () => {
    const wasm = await loadModule();
    const sink = sessionBulkSink(wasm);
    expect(() =>
      writeFrame({ memory: wasm.memory }, sink, new Uint8Array(4), {
        viewport: "bad",
        columns: 1,
        rows: 1,
        generation: 1,
      }),
    ).toThrow("viewport is not a u32");
    expect(wasm.bulk_ticket()).toBe(0);

    const held = sink.alloc(4);
    const heldTicket = sink.allocationTicket?.() ?? 0;
    expect(held).not.toBe(0);
    sink.releaseAllocated?.(0);
    sink.releaseAllocated?.(heldTicket + 1);
    expect(wasm.bulk_ticket()).toBe(heldTicket);
    expect(wasm.release_bulk(heldTicket + 1)).toBe(0);
    expect(wasm.bulk_ticket()).toBe(heldTicket);
    sink.releaseAllocated?.(heldTicket);
    expect(wasm.bulk_ticket()).toBe(0);

    writeFrame({ memory: wasm.memory }, sink, new Uint8Array([1, 2, 3, 4]), META);
    expect(wasm.bulk_ticket()).toBe(0);

    const buffer = new ArrayBuffer(4);
    new Uint8Array(buffer).set([5, 6, 7, 8]);
    acceptTransferredFrame(
      { memory: wasm.memory },
      sink,
      buffer,
      { series: 1, instance: 1, frame: 0, bytes: 4 },
      META,
    );
    expect(wasm.bulk_ticket()).toBe(0);

    const packed = packCommands(1, [{ kind: "SetInvert", invert: "inverse" }]);
    const commands = sessionCommandSink(wasm);
    expect(() =>
      submitCommands(
        {
          write() {
            throw new Error("write failed");
          },
        },
        commands,
        packed,
      ),
    ).toThrow("write failed");
    expect(wasm.bulk_ticket()).toBe(0);
    const applied = submitCommands(
      {
        write(ptr, bytes) {
          new Uint8Array(wasm.memory.buffer, ptr, bytes.byteLength).set(bytes);
        },
      },
      commands,
      packed,
    );
    expect(applied).toBe(1);
    expect(wasm.bulk_ticket()).toBe(0);
  });

  it("applies one command of every kind packed by packCommands", async () => {
    const wasm = await loadModule();
    const packed = packCommands(1, EVERY_KIND);
    expect(submit(wasm, packed)).toBe(EVERY_KIND.length);
  });

  it("reads the built state through readViewportState at the generated offsets", async () => {
    const wasm = await loadModule();
    const packed = packCommands(1, [
      { kind: "Fit", width: 800, height: 600, columns: 512, rows: 512 },
      { kind: "SetWindow", centre: 40, width: 400, function: "linear" },
    ]);
    expect(submit(wasm, packed)).toBe(2);
    const readback = readViewportState(wasm.copy_state());
    expect(readback).not.toBeNull();
    expect(readback?.voiCenter).toBe(40);
    expect(readback?.voiWidth).toBe(400);
    expect(readback?.sliceIndex).toBe(0);
    expect(readback?.numSlices).toBe(0);
    expect(readback?.flags).toBe(0);
    expect(readback?.camera[0]).toBeCloseTo(512 / 600, 5);
    expect(readback?.camera[12]).toBeCloseTo(-256 / 3, 4);
  });

  it("accepts every generated enum byte and refuses one outside the table", async () => {
    const wasm = await loadModule();
    for (const byte of Object.values(VOI_FUNCTION_BYTE)) {
      const bytes = commandBytes(COMMAND_ID.SetWindow, [
        ...f64(40),
        ...f64(400),
        byte,
      ]);
      expect(submit(wasm, bytes)).toBe(1);
    }
    for (const byte of Object.values(PRESET_BYTE)) {
      expect(submit(wasm, commandBytes(COMMAND_ID.ApplyPreset, [byte]))).toBe(1);
    }
    for (const byte of Object.values(INVERT_BYTE)) {
      expect(submit(wasm, commandBytes(COMMAND_ID.SetInvert, [byte]))).toBe(1);
    }
    for (const byte of Object.values(COLORMAP_BYTE)) {
      expect(submit(wasm, commandBytes(COMMAND_ID.SetColormap, [byte]))).toBe(1);
    }
    expect(
      submit(
        wasm,
        commandBytes(COMMAND_ID.SetWindow, [...f64(40), ...f64(400), 9]),
      ),
    ).toBe(0);
    expect(submit(wasm, commandBytes(COMMAND_ID.ApplyPreset, [9]))).toBe(0);
    expect(submit(wasm, commandBytes(COMMAND_ID.SetInvert, [2]))).toBe(0);
    expect(submit(wasm, commandBytes(COMMAND_ID.SetColormap, [2]))).toBe(0);
  });

  it("publishes a presented event and drains it at the generated stride", async () => {
    installCanvasStubs();
    const wasm = await loadModule();
    writeFrame(
      { memory: wasm.memory },
      sessionBulkSink(wasm),
      new Uint8Array(new Float32Array([40]).buffer),
      META,
    );
    expect(
      submit(wasm, packCommands(1, [{ kind: "SetInvert", invert: "inverse" }])),
    ).toBe(1);
    wasm.bindCpuCanvas(new StubCanvas(), 80, 40, 1);
    wasm.publishCpuCanvas();
    const ring = wasm.drain_events();
    expect(ring.byteLength).toBe(EVENT_HEADER_BYTES + EVENT_STRIDE);
    const drained = drainRing(ring);
    expect(drained.events).toHaveLength(1);
    expect(drained.dropped).toBe(0);
    const event = drained.events[0];
    expect(event?.kind).toBe(RING_EVENT_KIND.presented);
    expect(event?.viewport).toBe(1);
    expect(event?.seq).toBe(0n);
    const payload = event?.payload ?? new Uint8Array();
    const view = new DataView(
      payload.buffer,
      payload.byteOffset,
      payload.byteLength,
    );
    expect(view.getUint32(4, true)).toBe(80);
    expect(view.getUint32(8, true)).toBe(40);
    expect(view.getUint32(12, true)).toBe(FLAG_INVERT);
  });

  it("drains a full ring at the generated capacity and stride", async () => {
    installCanvasStubs();
    const wasm = await loadModule();
    writeFrame(
      { memory: wasm.memory },
      sessionBulkSink(wasm),
      new Uint8Array(new Float32Array([40]).buffer),
      META,
    );
    wasm.bindCpuCanvas(new StubCanvas(), 64, 64, 1);
    for (let index = 0; index < 300; index += 1) {
      wasm.publishCpuInteraction();
    }
    const ring = wasm.drain_events();
    expect(ring.byteLength).toBe(EVENT_HEADER_BYTES + 256 * EVENT_STRIDE);
    const drained = drainRing(ring);
    expect(drained.events).toHaveLength(256);
    expect(drained.dropped).toBe(44);
    expect(drained.events[255]?.seq).toBe(255n);
  });

  it("round-trips a snapshot through the public helpers", async () => {
    const wasm = await loadModule();
    expect(
      submit(
        wasm,
        packCommands(1, [
          { kind: "Fit", width: 800, height: 600, columns: 512, rows: 512 },
          { kind: "Pan", x: 12.5, y: -4 },
          { kind: "Zoom", factor: 2 },
          { kind: "SetWindow", centre: 40, width: 400, function: "linear" },
          { kind: "SetInvert", invert: "inverse" },
        ]),
      ),
    ).toBe(5);
    const saved = sessionSnapshot(wasm);
    expect(sessionSnapshotError(wasm)).toBe(0);
    expect(saved.byteLength).toBeGreaterThan(0);
    const parsed = parseSnapshot(saved);
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) {
      return;
    }
    expect(parsed.snapshot.magic).toBe(SNAPSHOT_MAGIC);
    expect(parsed.snapshot.camera.panX).toBe(12.5);
    expect(parsed.snapshot.camera.zoom).toBe(2);
    expect(parsed.snapshot.presentation.evidence).toEqual({
      kind: "shape",
      shape: "inverse",
    });
    expect(new TextDecoder().decode(saved)).not.toContain("matrix");
    const before = wasm.copy_state();
    expect(
      submit(wasm, packCommands(1, [{ kind: "Pan", x: 80, y: 80 }])),
    ).toBe(1);
    expect(restoreSessionSnapshot(wasm, saved)).toBe(0);
    expect(sessionSnapshotError(wasm)).toBe(0);
    expect(Array.from(wasm.copy_state())).toEqual(Array.from(before));
    const refused = restoreSessionSnapshot(wasm, new TextEncoder().encode("{"));
    expect(refused).toBe(SNAPSHOT_ERROR.Json);
    expect(Array.from(wasm.copy_state())).toEqual(Array.from(before));
    const version = JSON.parse(new TextDecoder().decode(saved)) as {
      version: number;
    };
    version.version = 2;
    expect(
      restoreSessionSnapshot(wasm, new TextEncoder().encode(JSON.stringify(version))),
    ).toBe(SNAPSHOT_ERROR.UnknownVersion);
    expect(Array.from(wasm.copy_state())).toEqual(Array.from(before));
  });

  it("exports the cpu canvas blit and no pixel getter", async () => {
    const glue = await import(pathToFileURL(GLUE).href);
    const names = Object.keys(glue);
    expect(names).toContain("bindCpuCanvas");
    expect(names).toContain("publishCpuCanvas");
    expect(names).toContain("resizeCpuCanvas");
    expect(names).toContain("previewCpuCanvasResize");
    expect(names).toContain("setCpuInterpolation");
    const declarations = new TextDecoder().decode(await readFile(GLUE.replace(/\.js$/, ".d.ts")));
    expect(declarations).toContain("export function previewCpuCanvasResize(css_width: number, css_height: number, dpr: number): number;");
    expect(declarations).toContain("export function setCpuInterpolation(mode: number): void;");
    expect(names).toContain("resolvedTier");
    for (const banned of ["cpu_frame", "stored_samples", "pixels", "getPixels", "readPixels"]) {
      expect(names).not.toContain(banned);
    }
  });

  it("selects the interpolation through the real setter and republishes only changed pixels", async () => {
    // F-246 slice B's built-target rows, AC3 and AC9's wasm half, through
    // the real generated module. PS3.3 C.11.2.1.3.2's identity window over
    // stored 0, 100, 200 and 255: at canvas 4x4 the pixel (1, 2) samples the
    // centre-origin coordinate (0.25, 0.75), so nearest reads texel (0, 1),
    // byte 200, and linear blends the AC2 weights to 166.5625, byte 167. The
    // identical repeat invalidates nothing and blits nothing, a refused mode
    // changes nothing, and the valid retry restores the nearest bytes.
    installCanvasStubs();
    const wasm = await loadModule();
    const keys = [{ series: 5n, instance: 0, frame: 0 }];
    const epoch = writeStack(wasm, keys);
    const sink = sessionBulkSink(wasm);
    const canvas = new StubCanvas();
    wasm.bindCpuCanvas(canvas, 4, 4, 1);
    expect(
      submit(
        wasm,
        packCommands(1, [
          { kind: "Fit", width: 4, height: 4, columns: 2, rows: 2 },
          { kind: "SetWindow", centre: 127.5, width: 255, function: "linear_exact" },
        ]),
      ),
    ).toBe(2);
    const meta = { series: 5, instance: 0, frame: 0, bytes: 16 };
    const target = { viewport: 1, columns: 2, rows: 2, generation: 1, stackIndex: 0, stackEpoch: epoch };
    const samples = new Float32Array([0, 100, 200, 255]);
    acceptTransferredFrame({ memory: wasm.memory }, sink, samples.buffer, meta, target);
    const pixelAt = (index: number): number => blittedPixels(canvas)[index * 4] as number;

    wasm.publishCpuCanvas();
    expect(canvas.recording.blits).toBe(1);
    expect(pixelAt(2 * 4 + 1)).toBe(200);

    wasm.setCpuInterpolation(1);
    wasm.publishCpuCanvas();
    expect(canvas.recording.blits).toBe(2);
    expect(pixelAt(2 * 4 + 1)).toBe(167);

    // The identical repeat invalidates nothing, so the publish draws nothing
    // and blits nothing: the same selected mode does not republish.
    wasm.setCpuInterpolation(1);
    wasm.publishCpuCanvas();
    expect(canvas.recording.blits).toBe(2);

    // An unknown mode is refused and preserves the settled frame.
    expect(() => wasm.setCpuInterpolation(2)).toThrow();
    wasm.publishCpuCanvas();
    expect(canvas.recording.blits).toBe(2);
    expect(pixelAt(2 * 4 + 1)).toBe(167);

    // The valid retry commits nearest again.
    wasm.setCpuInterpolation(0);
    wasm.publishCpuCanvas();
    expect(canvas.recording.blits).toBe(3);
    expect(pixelAt(2 * 4 + 1)).toBe(200);
  });

  it("redraws the still-selected trial through the real staging after a failed blit", async () => {
    // F-246 slice B's built-target retry row: the plan's retryable blit
    // failure and its retry, through the real generated glue rather than
    // the worker test's mock. PS3.3 C.11.2.1.3.2's identity window over
    // stored 0, 100, 200 and 255 at canvas 4x4: the linear mode blends
    // pixel (1, 2) to 167 and nearest reads texel (0, 1), byte 200, so the
    // retried pixels name the selector the failure must have preserved.
    //
    // The first putImageData throws, so the blit fails, nothing is
    // recorded, and the staged presentation is never accepted: the retry
    // below redraws, which only happens when the failed publish left the
    // frame deferred. The wrapped export surfaces the module's canvas
    // refusal as the thrown string "canvas blit failed", so the failed
    // blit's status is asserted here, the same refusal the worker test's
    // mock pins by name, and the row takes publishCpuCanvas and
    // publishCpuColor from the glue like setCpuInterpolation.
    installCanvasStubs();
    const wasm = await loadModule();
    const keys = [{ series: 5n, instance: 0, frame: 0 }];
    const epoch = writeStack(wasm, keys);
    const sink = sessionBulkSink(wasm);
    const canvas = new StubCanvas(1);
    wasm.bindCpuCanvas(canvas, 4, 4, 1);
    expect(
      submit(
        wasm,
        packCommands(1, [
          { kind: "Fit", width: 4, height: 4, columns: 2, rows: 2 },
          { kind: "SetWindow", centre: 127.5, width: 255, function: "linear_exact" },
        ]),
      ),
    ).toBe(2);
    const meta = { series: 5, instance: 0, frame: 0, bytes: 16 };
    const target = { viewport: 1, columns: 2, rows: 2, generation: 1, stackIndex: 0, stackEpoch: epoch };
    acceptTransferredFrame(
      { memory: wasm.memory },
      sink,
      new Float32Array([0, 100, 200, 255]).buffer,
      meta,
      target,
    );
    const pixelAt = (index: number): number => blittedPixels(canvas)[index * 4] as number;

    wasm.setCpuInterpolation(1);
    expect(() => wasm.publishCpuCanvas()).toThrow("canvas blit failed");
    expect(canvas.recording.blits).toBe(0);
    // The failed blit keeps the staging open, so the retry redraws the
    // trial the failure interrupted: still linear, the selector the
    // failure must not have disturbed, and the blitted bytes are that
    // mode's own.
    wasm.publishCpuCanvas();
    expect(canvas.recording.attempts).toBe(2);
    expect(canvas.recording.blits).toBe(1);
    expect(pixelAt(2 * 4 + 1)).toBe(167);
    // The identical-mode repeat invalidates nothing, so the next publish
    // draws nothing and blits nothing.
    wasm.setCpuInterpolation(1);
    wasm.publishCpuCanvas();
    expect(canvas.recording.attempts).toBe(2);
    expect(canvas.recording.blits).toBe(1);
  });

  it("previews valid/refused/valid actual native extents without session or canvas mutation", async () => {
    installCanvasStubs();
    const wasm=await loadModule(),canvas=new StubCanvas();
    let width=0,height=0,assignments=0;
    Object.defineProperties(canvas, {
      width: {get:()=>width,set:(value:number)=>{width=value;assignments+=1;}},
      height: {get:()=>height,set:(value:number)=>{height=value;assignments+=1;}},
    });
    wasm.bindCpuCanvas(canvas,80,40,1);
    expect([canvas.width,canvas.height]).toEqual([80,40]);
    const before=Array.from(wasm.copy_state()),blits=canvas.recording.blits,assigned=assignments;
    expect(previewCpuCanvasResize(wasm,2.25,3.75,2)).toEqual({width:5,height:8});
    expect(()=>previewCpuCanvasResize(wasm,NaN,1,1)).toThrow();
    expect(()=>previewCpuCanvasResize(wasm,Number.MAX_VALUE,Number.MAX_VALUE,1)).toThrow();
    wasm.memory.grow(1);
    expect(previewCpuCanvasResize(wasm,400,300,2)).toEqual({width:800,height:600});
    expect(Array.from(wasm.copy_state())).toEqual(before);
    expect([canvas.width,canvas.height,canvas.recording.blits,assignments]).toEqual([80,40,blits,assigned]);
  });

  it("reports the tier resolve kept as A, B or C", async () => {
    const glue = await import(pathToFileURL(GLUE).href);
    const bytes = await readFile(WASM);
    await glue.default({ module_or_path: bytes });
    const tier = await glue.resolvedTier();
    expect(["A", "B", "C"]).toContain(tier);
  });

  it("hashes a content id in the core, drops the slot, and answers the pinned FNV value", async () => {
    // F-231 AC12. The value is F-224 AC2's, recomputed by hand from the
    // FNV-1a definition with the length prefixes over "1.2.3",
    // "1.2.840.10008.1.2.1" and [0, 1, 2, 3]. A TypeScript re-implementation
    // of the hash, or a slot the export left outstanding, goes red here.
    const wasm = await loadModule();
    const id = contentId(wasm, "1.2.3", "1.2.840.10008.1.2.1", new Uint8Array([0, 1, 2, 3]));
    expect(id).toBe(0x49e8_b650_ff1c_d3f1n);
    expect(wasm.bulk_ticket()).toBe(0);
    // The slot is gone, so the next allocation is accepted.
    expect(wasm.alloc(4)).not.toBe(0);
    wasm.release_bulk(wasm.bulk_ticket());
    expect(wasm.bulk_ticket()).toBe(0);
  });

  it("caches, shows, reports and releases committed frames with bigint identities", async () => {
    // F-231 AC13, the built module over the public helpers. The series and
    // the contents carry bits above the 32-bit half, so a u64 argument
    // truncated to u32 at any export collides these with their low halves
    // and fails a step below.
    const wasm = await loadModule();
    // F-302 review pass 1, S1. The series is above 2^53, so a series sent
    // through a Number at any export rounds to an even neighbour and names
    // nothing held.
    const series = 0x20_0000_0000_0005n;
    const first = 0x1_0000_0001n;
    const second = 0x1_0000_0002n;
    const third = 0x1_0000_0003n;
    const fourth = 0x1_0000_0004n;
    const contents = [first, second, third, fourth];
    const keys = [0, 1, 2, 3].map((instance) => ({ series, instance, frame: 0 }));
    const epoch = writeStack(wasm, keys);
    expect(epoch).toBeGreaterThan(0);
    setFrameBudget(wasm, 3_145_728);
    // The budget change is setup, not the observation.
    drainRing(wasm.drain_events());

    const sink = sessionBulkSink(wasm);
    const frame = new Uint8Array(1_048_576);
    for (let index = 0; index < 4; index += 1) {
      if (index > 0) {
        expect(
          writeCommands(wasm, sessionCommandSink(wasm), packCommands(1, [{ kind: "Scroll", step: 1 }])),
        ).toBe(1);
      }
      writeFrame(wasm, sink, frame, {
        viewport: 1,
        columns: 512,
        rows: 512,
        generation: 0,
        stackIndex: index,
        stackEpoch: epoch,
        content: contents[index],
      });
    }

    // AC2's order on the built module: pressure, pressure, evicted, with
    // the evicted payload naming the full-width series, index 0's key and
    // 1,048,576 bytes. The fourth commit is what evicted that entry.
    const drained = drainRing(wasm.drain_events());
    expect(drained.dropped).toBe(0);
    const named = drained.events.map((raw) => decodeNamedEvent(raw));
    expect(named.map((row) => row?.name)).toEqual([
      "cache.pressure",
      "cache.pressure",
      "cache.evicted",
    ]);
    const evicted = named[2]?.payload;
    if (evicted === undefined || !("instance" in evicted)) {
      throw new Error("the evicted payload was missing");
    }
    expect(evicted.series).toBe(series);
    expect(evicted.instance).toBe(0);
    expect(evicted.bytes).toBe(1_048_576n);

    // AC4: residency of a surviving entry's matching triple, and not of a
    // content that differs only above the 32-bit half, nor of another
    // extent. The queries keep the entry.
    const request = { index: 3, epoch, content: fourth, columns: 512, rows: 512 };
    expect(frameResident(wasm, request)).toBe(true);
    expect(frameResident(wasm, { ...request, content: 0x2_0000_0004n })).toBe(false);
    expect(frameResident(wasm, { ...request, columns: 511 })).toBe(false);
    expect(frameResident(wasm, { ...request, rows: 513 })).toBe(false);
    expect(frameResident(wasm, request)).toBe(true);

    // D1's reproduction on the built module. Index 1 is cached and the
    // selection is index 3. Scrolled back to slice 0, a show of index 1 is
    // the coded CommitRefused refusal and leaves the state the scroll
    // left, loading flag included. Before the fix it returned true,
    // adopted index 1's samples and cleared the loading flag while
    // copy_state still reported slice 0, and before the ruling it answered
    // false instead of throwing.
    expect(
      writeCommands(wasm, sessionCommandSink(wasm), packCommands(1, [{ kind: "Scroll", step: -3 }])),
    ).toBe(1);
    let unselected: unknown;
    try {
      showResident(wasm, { index: 1, epoch, content: second, columns: 512, rows: 512 });
    } catch (error) {
      unselected = error;
    }
    if (!(unselected instanceof OcelliError)) {
      throw new Error("the unselected show did not refuse");
    }
    expect(unselected.code).toBe("CommitRefused");
    const refused = readViewportState(wasm.copy_state());
    expect(refused?.sliceIndex).toBe(0);
    expect(refused !== null && (refused.flags & FLAG_LOADING) !== 0).toBe(true);
    // The refusal is not a stale removal, so the entry is kept.
    expect(
      frameResident(wasm, { index: 1, epoch, content: second, columns: 512, rows: 512 }),
    ).toBe(true);

    // AC5: the selection is index 1 now. A matching show answers, a
    // mismatch is refused and removes.
    expect(
      writeCommands(wasm, sessionCommandSink(wasm), packCommands(1, [{ kind: "Scroll", step: 1 }])),
    ).toBe(1);
    expect(
      showResident(wasm, { index: 1, epoch, content: second, columns: 512, rows: 512 }),
    ).toBe(true);
    expect(
      showResident(wasm, { index: 1, epoch, content: 0x3_0000_0002n, columns: 512, rows: 512 }),
    ).toBe(false);
    expect(
      frameResident(wasm, { index: 1, epoch, content: second, columns: 512, rows: 512 }),
    ).toBe(false);

    // Put the removed entry back so the release below has three frames of
    // the series again, and drain the crossings along the way. The
    // selection is already index 1.
    writeFrame(wasm, sink, frame, {
      viewport: 1,
      columns: 512,
      rows: 512,
      generation: 0,
      stackIndex: 1,
      stackEpoch: epoch,
      content: second,
    });
    drainRing(wasm.drain_events());

    // F-302 AC1 to AC3 on the built module. Indices 1 to 3 hold 3,145,728
    // of 3,145,728, which is Critical. Releasing the displayed index 1
    // leaves 2,097,152, which is Elevated because 10 * 2,097,152 =
    // 20,971,520 < 9 * 3,145,728 = 28,311,552 and 2 * 2,097,152 >=
    // 3,145,728, so the one crossing pushes one cache.pressure and no
    // cache.released. A repeat is false and pushes nothing. The
    // full-width series reaches the export whole, so its low half and its
    // f64 rounding name nothing held.
    expect(releaseFrame(wasm, { series: 5n, instance: 1, frame: 0 })).toBe(false);
    expect(
      releaseFrame(wasm, { series: BigInt(Number(series)), instance: 1, frame: 0 }),
    ).toBe(false);
    expect(releaseFrame(wasm, { series, instance: 1, frame: 0 })).toBe(true);
    const single = drainRing(wasm.drain_events());
    expect(single.events.map((raw) => decodeNamedEvent(raw)?.name)).toEqual(["cache.pressure"]);
    expect(
      frameResident(wasm, { index: 1, epoch, content: second, columns: 512, rows: 512 }),
    ).toBe(false);
    expect(
      frameResident(wasm, { index: 2, epoch, content: third, columns: 512, rows: 512 }),
    ).toBe(true);
    expect(releaseFrame(wasm, { series, instance: 1, frame: 0 })).toBe(false);
    expect(drainRing(wasm.drain_events()).events).toEqual([]);
    writeFrame(wasm, sink, frame, {
      viewport: 1,
      columns: 512,
      rows: 512,
      generation: 0,
      stackIndex: 1,
      stackEpoch: epoch,
      content: second,
    });
    drainRing(wasm.drain_events());

    // AC7: the release returns the series' three frames and emits one
    // released event naming the full-width series, then a pressure reading.
    expect(releaseSeries(wasm, series)).toBe(3);
    const released = drainRing(wasm.drain_events());
    const releasedNamed = released.events.map((raw) => decodeNamedEvent(raw));
    expect(releasedNamed.map((row) => row?.name)).toEqual(["cache.released", "cache.pressure"]);
    const payload = releasedNamed[0]?.payload as CacheReleasedPayload | undefined;
    expect(payload?.series).toBe(series);
    expect(payload?.frames).toBe(3);
    expect(payload?.bytes).toBe(3_145_728n);
  });

  it("a transferred frame with content is committed and cached", async () => {
    // AC7's built-module half, beside F-231's cache test. A transfer
    // carrying both stack keys and a content id commits through
    // `commit_cached_frame`, so the frame is resident for its identity
    // and extent once the budget is set and the committed length is a
    // multiple of four, which a four-byte frame is.
    const wasm = await loadModule();
    const keys = [{ series: 7n, instance: 0, frame: 0 }];
    const epoch = writeStack(wasm, keys);
    expect(epoch).toBeGreaterThan(0);
    setFrameBudget(wasm, 1_048_576);
    // The budget change is setup, not the observation.
    drainRing(wasm.drain_events());
    const sink = sessionBulkSink(wasm);

    acceptTransferredFrame(
      { memory: wasm.memory },
      sink,
      new Uint8Array([1, 2, 3, 4]).buffer,
      { series: 7, instance: 0, frame: 0, bytes: 4 },
      {
        viewport: 1,
        columns: 1,
        rows: 1,
        generation: 1,
        stackIndex: 0,
        stackEpoch: epoch,
        content: 0x1_0000_0001n,
      },
    );
    expect(wasm.bulk_ticket()).toBe(0);
    expect(
      frameResident(wasm, { index: 0, epoch, content: 0x1_0000_0001n, columns: 1, rows: 1 }),
    ).toBe(true);
  });

  it("showResident throws the coded CommitRefused for an unselected index and answers false only for a miss", async () => {
    // The lead ruling after review pass 2. Index 0 is cached and the
    // selection moves to slice 1, so a show of index 0 is the Selection
    // refusal and throws, while a miss at the selected index answers false.
    // Against the module before the ruling the unselected show answered
    // false and this went red.
    const wasm = await loadModule();
    const series = 0x1_0000_0006n;
    const keys = [0, 1].map((instance) => ({ series, instance, frame: 0 }));
    const epoch = writeStack(wasm, keys);
    expect(epoch).toBeGreaterThan(0);
    setFrameBudget(wasm, 1_048_576);
    drainRing(wasm.drain_events());

    const sink = sessionBulkSink(wasm);
    const frame = new Uint8Array(1_048_576);
    writeFrame(wasm, sink, frame, {
      viewport: 1,
      columns: 512,
      rows: 512,
      generation: 0,
      stackIndex: 0,
      stackEpoch: epoch,
      content: 0x1_0000_0007n,
    });
    drainRing(wasm.drain_events());
    expect(
      writeCommands(wasm, sessionCommandSink(wasm), packCommands(1, [{ kind: "Scroll", step: 1 }])),
    ).toBe(1);

    let caught: unknown;
    try {
      showResident(wasm, { index: 0, epoch, content: 0x1_0000_0007n, columns: 512, rows: 512 });
    } catch (error) {
      caught = error;
    }
    if (!(caught instanceof OcelliError)) {
      throw new Error("the unselected show did not refuse");
    }
    expect(caught.code).toBe("CommitRefused");

    // A miss at the selected index answers false and throws nothing.
    expect(
      showResident(wasm, { index: 1, epoch, content: 0x2_0000_0007n, columns: 512, rows: 512 }),
    ).toBe(false);
  });
});


/** F-203 remote admission uses the real release volume exports, separately
 * from the render-session dev module above. Build with bin/ocelli.sh
 * wasm-volume before the explicit boundary suite. No canvas or GPU is
 * required for ticketed encoded-byte staging and pending-cohort discard. */
async function loadVolumeModule(): Promise<SessionVolumeExports & {
  volume_stage_remote(ticket: number, len: number, series: number, instance: number, stack: number, boundary: string, identity: string): number;
  volume_discard_remote_stage(series: number): number;
  volume_construct(series: number, viewport: number): number;
  volume_refusal_code(): number;
}> {
  const root = join(ROOT, "crates/ocelli-wasm/pkg-volume");
  const glue = await import(`${pathToFileURL(join(root, "ocelli_wasm.js")).href}?volume=${instance++}`);
  const raw = await glue.default({ module_or_path: await readFile(join(root, "ocelli_wasm_bg.wasm")) });
  return { ...glue, memory: raw.memory };
}

describe("volume remote staging built boundary", () => {
  it("publishes each remote refusal and leaves the reserved ticket releasable", async () => {
    const wasm = await loadVolumeModule();
    expect(wasm.volume_construct(31, 1)).toBe(0);
    expect(wasm.volume_refusal_code()).toBe(2);
    expect(wasm.volume_alloc(4)).toBeGreaterThan(0);
    const ticket = wasm.volume_bulk_ticket();
    // PS3.5 9.1, empty numeric components cannot identify a DICOM UID.
    for (const malformed of ["2..25.1\n2.25.2\n2.25.3", "2.25.1\n2.25.2"]) {
      expect(wasm.volume_stage_remote(ticket, 4, 31, 0, 0, "boundary", malformed)).toBe(0);
      expect(wasm.volume_refusal_code()).toBe(68);
      expect(wasm.volume_bulk_ticket()).toBe(ticket);
    }
    const expected = ["2.25.1", "2.25.2", "2.25.3"] as const;
    expect(wasm.volume_stage_remote(ticket, 4, 31, 0, 0, "", expected.join("\n"))).toBe(0);
    expect(wasm.volume_refusal_code()).toBe(3);
    expect(wasm.volume_bulk_ticket()).toBe(ticket);
    expect(wasm.volume_release_bulk(ticket)).toBe(1);
    writeVolumeInstance(wasm, new Uint8Array([1, 2, 3, 4]), {
      series: 31, instance: 0, stack: 0, kind: 1, boundary: "boundary", expected,
    });
    expect(wasm.volume_refusal_code()).toBe(0);
    expect(wasm.volume_bulk_ticket()).toBe(0);
  });

  it("refuses zero allocation and stale tickets after actual address reuse", async () => {
    const wasm = await loadVolumeModule();
    expect(wasm.volume_alloc(0)).toBe(0);
    expect(wasm.volume_bulk_ticket()).toBe(0);
    const oldAddress = wasm.volume_alloc(4);
    const oldTicket = wasm.volume_bulk_ticket();
    expect(oldAddress).toBeGreaterThan(0);
    expect(wasm.volume_release_bulk(oldTicket)).toBe(1);
    const address = wasm.volume_alloc(4);
    const ticket = wasm.volume_bulk_ticket();
    expect(address).toBe(oldAddress);
    expect(ticket).not.toBe(oldTicket);
    expect(wasm.volume_release_bulk(oldTicket)).toBe(0);
    expect(wasm.volume_stage_remote(oldTicket, 4, 31, 0, 0, "boundary", "2.25.1\n2.25.2\n2.25.3")).toBe(0);
    expect(wasm.volume_bulk_ticket()).toBe(ticket);
    expect(wasm.volume_stage_remote(ticket, 4, 31, 0, 0, "boundary", "bad-identity")).toBe(0);
    expect(wasm.volume_bulk_ticket()).toBe(ticket);
    expect(wasm.volume_release_bulk(ticket)).toBe(1);
    writeVolumeInstance(wasm, new Uint8Array([1, 2, 3, 4]), {
      series: 31, instance: 0, stack: 0, kind: 1, boundary: "boundary",
      expected: ["2.25.1", "2.25.2", "2.25.3"],
    });
    expect(wasm.volume_bulk_ticket()).toBe(0);
    expect(wasm.volume_discard_remote_stage(31)).toBe(1);
    expect(wasm.volume_discard_remote_stage(31)).toBe(0);
  });

  it("builds the public adapter view after real memory growth and preserves local staging on remote discard", async () => {
    const wasm = await loadVolumeModule();
    const before = wasm.memory.buffer;
    const bytes = new Uint8Array(before.byteLength + 65536);
    bytes[0] = 17;
    bytes[bytes.length - 1] = 29;
    writeVolumeInstance(wasm, new Uint8Array([3, 4]), { series: 40, instance: 0, stack: 0, kind: 0 });
    writeVolumeInstance(wasm, bytes, {
      series: 41, instance: 0, stack: 0, kind: 1, boundary: "boundary",
      expected: ["2.25.1", "2.25.2", "2.25.3"],
    });
    expect(wasm.memory.buffer).not.toBe(before);
    expect(wasm.volume_bulk_ticket()).toBe(0);
    expect(wasm.volume_discard_remote_stage(41)).toBe(1);
    expect(wasm.volume_discard_remote_stage(40)).toBe(0);
    // Replacing a still-local slot after remote discard confirms it was
    // retained as local, rather than removed or converted to remote.
    expect(() => writeVolumeInstance(wasm, new Uint8Array([5, 6]), {
      series: 40, instance: 0, stack: 0, kind: 1, boundary: "boundary",
      expected: ["2.25.1", "2.25.2", "2.25.3"],
    })).toThrowError(expect.objectContaining({ code: "CommitRefused" }));
    expect(wasm.volume_bulk_ticket()).toBe(0);
    writeVolumeInstance(wasm, new Uint8Array([7, 8]), { series: 40, instance: 0, stack: 0, kind: 0 });
  });
});
