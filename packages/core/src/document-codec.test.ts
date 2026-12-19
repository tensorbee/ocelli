import { beforeEach, describe, expect, it, vi } from "vitest";

// The generated document module is replaced with a counter. The real
// generated file is built by `npm run pretest` and is not what this test
// proves: it proves the loader's lazy, once-only and retry behaviour.
const state = vi.hoisted(() => ({ calls: 0, failNext: false }));

vi.mock("./generated/document-wasm.js", () => ({
  createDocumentModule: () => {
    state.calls += 1;
    if (state.failNext) {
      state.failNext = false;
      throw new Error("synthetic load failure");
    }
    return {
      writeTid1500: () => undefined,
      readTid1500: () => undefined,
      writeTid1500Groups: () => undefined,
      readTid1500Groups: () => undefined,
      writeKeyObject: () => undefined,
      readKeyObject: () => undefined,
      writeKeyObjects: () => undefined,
      readKeyObjects: () => undefined,
      writeSecondaryCapture: () => undefined,
      readSecondaryCapture: () => undefined,
      writeRenderedSecondaryCapture: () => undefined,
    };
  },
}));

beforeEach(() => {
  state.calls = 0;
  state.failNext = false;
  vi.resetModules();
});

describe("document codec loader", () => {
  it("does not instantiate the module on import", async () => {
    await import("./document-codec.js");
    expect(state.calls).toBe(0);
  });

  it("instantiates once and returns the same module", async () => {
    const { documentModule } = await import("./document-codec.js");
    const first = documentModule();
    const second = documentModule();
    expect(first).toBe(second);
    expect(state.calls).toBe(1);
  });

  it("reports a load failure as CoreLoadFailed and retries", async () => {
    state.failNext = true;
    const { documentModule } = await import("./document-codec.js");
    const { OcelliError } = await import("./ocelli-error.js");
    let caught: unknown;
    try {
      documentModule();
    } catch (error) {
      caught = error;
    }
    expect(caught).toBeInstanceOf(OcelliError);
    expect((caught as { code?: string }).code).toBe("CoreLoadFailed");
    const loaded = documentModule();
    expect(loaded).toBeTruthy();
    expect(state.calls).toBe(2);
  });

  it("bounds the bytes before Wasm and unpacks the capture record", async () => {
    const {
      DOCUMENT_BASIC_PIXELS_MAX,
      DOCUMENT_INPUT_MAX_BYTES,
      boundedDocumentBytes,
      unpackCapture,
    } = await import("./document-codec.js");
    const accepted = new Uint8Array(5).subarray(1, 3);
    const bounded = boundedDocumentBytes(accepted);
    expect(bounded?.buffer).toBe(accepted.buffer);
    expect(bounded?.byteOffset).toBe(1);
    expect(bounded?.byteLength).toBe(2);
    expect(DOCUMENT_BASIC_PIXELS_MAX).toBe(64 * 1024 * 1024);
    expect(DOCUMENT_INPUT_MAX_BYTES).toBe(64 * 1024 * 1024 + 2 * 1024 * 1024);
    const oversized = new Uint8Array(DOCUMENT_INPUT_MAX_BYTES + 1);
    expect(boundedDocumentBytes(oversized)).toBeNull();
    Object.defineProperty(oversized, "byteLength", { value: 0 });
    expect(boundedDocumentBytes(oversized)).toBeNull();
    const packed = new Uint8Array(11);
    const view = new DataView(packed.buffer);
    view.setUint32(0, 2, true);
    view.setUint32(4, 3, true);
    packed.set([7, 8, 9], 8);
    expect(unpackCapture(packed)).toEqual({
      columns: 2,
      rows: 3,
      pixels: packed.subarray(8),
    });
    expect(unpackCapture(new Uint8Array(7))).toBeNull();
  });

  it("returns null for a detached view, a detached buffer or a non-buffer value", async () => {
    const { boundedDocumentBytes } = await import("./document-codec.js");
    const buffer = new ArrayBuffer(8);
    structuredClone(buffer, { transfer: [buffer] });
    expect(buffer.byteLength).toBe(0);
    expect(boundedDocumentBytes(buffer)).toBeNull();

    const view = new Uint8Array(new ArrayBuffer(8));
    structuredClone(view.buffer, { transfer: [view.buffer] });
    expect(view.byteLength).toBe(0);
    expect(boundedDocumentBytes(view)).toBeNull();

    // A number is not a length. The old constructor allocated one.
    expect(boundedDocumentBytes(-1 as unknown as ArrayBuffer)).toBeNull();
    expect(boundedDocumentBytes(1_000_000_000 as unknown as ArrayBuffer)).toBeNull();
    expect(boundedDocumentBytes({} as unknown as Uint8Array)).toBeNull();

    // An empty view over an empty buffer is valid, not detached.
    const empty = new Uint8Array(0);
    const bounded = boundedDocumentBytes(empty);
    expect(bounded?.buffer).toBe(empty.buffer);
    expect(bounded?.byteLength).toBe(0);
  });
});
