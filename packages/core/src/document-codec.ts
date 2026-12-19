/**
 * The synchronous document codec.
 *
 * The dedicated document module is generated from `crates/ocelli-wasm` by
 * `scripts/document_wasm.mjs`. It is instantiated on the first document call
 * and never on import. A load failure is `CoreLoadFailed`, and it leaves the
 * slot empty so the next call retries. A malformed document or a refused
 * input is `null`, never a load failure.
 *
 * The caller loads the module once, outside its own malformed-input catch,
 * so a load failure is reported as itself and only the document bytes are
 * treated as refusable.
 */

import { createDocumentModule, type DocumentModule } from "./generated/document-wasm.js";
import { OcelliError } from "./ocelli-error.js";

let module: DocumentModule | null = null;

/** The one document module, or `CoreLoadFailed` when it cannot load. */
export function documentModule(): DocumentModule {
  if (module !== null) {
    return module;
  }
  try {
    const created = createDocumentModule();
    module = created;
    return created;
  } catch (cause) {
    throw new OcelliError("CoreLoadFailed", "The DICOM document core did not load.", { cause });
  }
}

/**
 * The largest basic Secondary Capture raster, `DOCUMENT_BASIC_PIXELS_MAX` in
 * `crates/ocelli-dicom/src/documents.rs`. The rendered capture keeps its own
 * `MAX_CAPTURE_PIXELS` bound.
 */
export const DOCUMENT_BASIC_PIXELS_MAX = 64 * 1024 * 1024;

/**
 * The largest Part 10 file that crosses into Wasm, `DOCUMENT_FILE_MAX` in
 * `crates/ocelli-dicom/src/documents.rs`. It is the 64 MiB basic raster plus
 * one MiB of data-set headroom and one MiB for the Part 10 preamble and File
 * Meta Information. A larger input is refused before it crosses into Wasm
 * memory, where wasm-bindgen copies the whole view.
 */
export const DOCUMENT_INPUT_MAX_BYTES = 64 * 1024 * 1024 + 2 * 1024 * 1024;

const typedArrayPrototype = Object.getPrototypeOf(Uint8Array.prototype) as object;
const typedArrayTag = Object.getOwnPropertyDescriptor(typedArrayPrototype, Symbol.toStringTag)?.get;
const typedArrayBuffer = Object.getOwnPropertyDescriptor(typedArrayPrototype, "buffer")?.get;
const typedArrayOffset = Object.getOwnPropertyDescriptor(typedArrayPrototype, "byteOffset")?.get;
const typedArrayLength = Object.getOwnPropertyDescriptor(typedArrayPrototype, "byteLength")?.get;
const arrayBufferLength = Object.getOwnPropertyDescriptor(ArrayBuffer.prototype, "byteLength")?.get;

/**
 * The exact view that crosses to Wasm, or `null` when it cannot.
 *
 * Only the two declared shapes are borrowed. A number or any other value
 * would make `new Uint8Array(...)` allocate a fresh buffer, so it is refused
 * rather than read as a length. A detached `ArrayBuffer` throws when a view
 * is constructed over it, and a detached `Uint8Array` keeps its brand while
 * its buffer is detached, so constructing the exact view separates detached from
 * empty without throwing out of this function. A malformed input returns
 * `null`, never an exception.
 */
export function boundedDocumentBytes(bytes: Uint8Array | ArrayBuffer): Uint8Array | null {
  try {
    // The intrinsic accessors recognize buffers from other realms, such as
    // an iframe, without trusting user-defined toStringTag or array-likes.
    if (typedArrayTag?.call(bytes) === "Uint8Array") {
      const length: number | undefined = typedArrayLength?.call(bytes);
      if (length === undefined || length > DOCUMENT_INPUT_MAX_BYTES) {
        return null;
      }
      const buffer: ArrayBufferLike | undefined = typedArrayBuffer?.call(bytes);
      const offset: number | undefined = typedArrayOffset?.call(bytes);
      if (buffer === undefined || offset === undefined) {
        return null;
      }
      // A plain view keeps user-defined properties out of the Wasm adapter.
      // Construction rejects a detached backing buffer without copying bytes.
      return new Uint8Array(buffer, offset, length);
    }
    if (arrayBufferLength === undefined || arrayBufferLength.call(bytes) > DOCUMENT_INPUT_MAX_BYTES) {
      return null;
    }
    // The accessor refuses non-ArrayBuffers. Construction catches detachment.
    return new Uint8Array(bytes as ArrayBuffer);
  } catch {
    return null;
  }
}

/** One Secondary Capture raster: dimensions and the display bytes. */
export type PackedCapture = {
  columns: number;
  rows: number;
  pixels: Uint8Array;
};

/**
 * Unpack the `columns u32 LE, rows u32 LE, pixels` record. The pixels stay
 * outside JSON, so the raster is never encoded as an array of numbers.
 *
 * The returned pixels are a view of the module's own copy. The module
 * returns a fresh array for each call, so no later call can overwrite it.
 */
export function unpackCapture(packed: Uint8Array | undefined): PackedCapture | null {
  if (packed === undefined || packed.length < 8) {
    return null;
  }
  const view = new DataView(packed.buffer, packed.byteOffset, packed.byteLength);
  return {
    columns: view.getUint32(0, true),
    rows: view.getUint32(4, true),
    pixels: packed.subarray(8),
  };
}
