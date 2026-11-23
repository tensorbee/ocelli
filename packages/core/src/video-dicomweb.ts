/**
 * The private DICOMweb response encoder of the video route, F-241.
 *
 * One bounded raw response body, the parsed response kind of the existing
 * bounded client and the requested identity triple go in; the owned kind2
 * envelope the worker's dicomweb input carries goes out. The envelope is
 * the exact format `crates/ocelli-wasm/src/video/dicomweb_input.rs`
 * validates: a four-word little-endian header, a bounded UTF-8 JSON
 * context, then the complete raw response body with no trailing bytes.
 *
 * This file is private to the package and is not exported from the index.
 * It is transport/request context only: the native provider stays the sole
 * authority over MIME framing, Part 10 structure, UID attributes and every
 * parsed value, so nothing here inspects the body beyond its length. The
 * public initial load and openDicomweb pipeline consume it after bounded
 * HTTP capture.
 */

import type { DicomwebResponseKind } from "./bulk.js";
import { OcelliError } from "./ocelli-error.js";

/** The envelope's magic word, the ASCII bytes `DWR1` little endian. */
export const VIDEO_DICOMWEB_ENVELOPE_MAGIC = 0x3152_5744;

/** The envelope's version, written as exactly one. */
export const VIDEO_DICOMWEB_ENVELOPE_VERSION = 1;

/** The envelope header's length, four little-endian u32 words. */
export const VIDEO_DICOMWEB_HEADER_BYTES = 16;

/** The context's own bound, in UTF-8 bytes. */
export const VIDEO_DICOMWEB_CONTEXT_MAX_BYTES = 1024;

/** The response body's own bound, the approved 32 MiB encoded cap. */
export const VIDEO_DICOMWEB_BODY_MAX_BYTES = 33_554_432;

/** The whole envelope's bound, header plus context plus body. */
export const VIDEO_DICOMWEB_ENVELOPE_MAX_BYTES = 33_555_472;

/** The requested identity triple the native provider verifies exactly. */
export interface VideoDicomwebExpectedIdentity {
  readonly studyUid: string;
  readonly seriesUid: string;
  readonly instanceUid: string;
}

/**
 * Encode one bounded raw DICOMweb response into the owned kind2 envelope.
 *
 * The kind selects the representation: a `wado-uri-part10` response
 * becomes `uri` with no boundary field at all, and a `wado-rs-instances`
 * response with its boundary becomes `rs` carrying that boundary verbatim.
 * Every other kind, including QIDO and frames, refuses statically with no
 * rendered fallback. All bounds are checked before the one aggregate
 * allocation, the selected body bytes are copied exactly once out of the
 * caller's view, and the returned buffer is owned by the envelope alone.
 *
 * # Errors
 *
 * [`OcelliError`] with the `InvalidValue` code for an unsupported response
 * kind, a missing `rs` boundary, or a context, body or total bound breach.
 */
export function encodeVideoDicomwebEnvelope(
  bytes: Uint8Array,
  kind: DicomwebResponseKind,
  expected: VideoDicomwebExpectedIdentity,
): ArrayBuffer {
  let representation: "uri" | "rs";
  let boundary: string | undefined;
  if (kind.type === "wado-uri-part10") {
    representation = "uri";
  } else if (kind.type === "wado-rs-instances") {
    if (typeof kind.boundary !== "string") {
      throw new OcelliError(
        "InvalidValue",
        "the rs video response carries no multipart boundary",
      );
    }
    representation = "rs";
    boundary = kind.boundary;
  } else {
    throw new OcelliError(
      "InvalidValue",
      "the video route accepts only an encoded instance response",
    );
  }
  // The context object is built field by field, never spread from a caller
  // shape: `uri` carries exactly representation and expected, `rs` exactly
  // those two plus boundary. The native typed reader refuses unknown,
  // missing and duplicate fields, so the sender writes the exact schema.
  const contextText = JSON.stringify({
    representation,
    expected: {
      study_uid: expected.studyUid,
      series_uid: expected.seriesUid,
      instance_uid: expected.instanceUid,
    },
    ...(boundary === undefined ? {} : { boundary }),
  });
  const contextBytes = new TextEncoder().encode(contextText);
  if (contextBytes.byteLength > VIDEO_DICOMWEB_CONTEXT_MAX_BYTES) {
    throw new OcelliError(
      "InvalidValue",
      "the video dicomweb context exceeds 1024 UTF-8 bytes",
    );
  }
  // The view's own window is the body: a subarray's byteOffset and
  // byteLength decide what is copied, never the backing buffer's extent.
  if (bytes.byteLength > VIDEO_DICOMWEB_BODY_MAX_BYTES) {
    throw new OcelliError(
      "InvalidValue",
      "the video dicomweb body exceeds 33554432 bytes",
    );
  }
  const total =
    VIDEO_DICOMWEB_HEADER_BYTES + contextBytes.byteLength + bytes.byteLength;
  if (total > VIDEO_DICOMWEB_ENVELOPE_MAX_BYTES) {
    throw new OcelliError(
      "InvalidValue",
      "the video dicomweb envelope exceeds 33555472 bytes",
    );
  }
  // The one aggregate allocation, after every bound is known to hold. The
  // body copy is the set() below, once: no whole-body temporary is made to
  // strip or reframe anything, and the caller's backing prefix and suffix,
  // when the view is a subarray, are never touched.
  const envelope = new Uint8Array(total);
  const header = new DataView(envelope.buffer);
  header.setUint32(0, VIDEO_DICOMWEB_ENVELOPE_MAGIC, true);
  header.setUint32(4, VIDEO_DICOMWEB_ENVELOPE_VERSION, true);
  header.setUint32(8, contextBytes.byteLength, true);
  header.setUint32(12, bytes.byteLength, true);
  envelope.set(contextBytes, VIDEO_DICOMWEB_HEADER_BYTES);
  envelope.set(bytes, VIDEO_DICOMWEB_HEADER_BYTES + contextBytes.byteLength);
  return envelope.buffer;
}
