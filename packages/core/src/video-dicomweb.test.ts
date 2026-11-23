/**
 * The private DICOMweb envelope encoder against the native adapter's own
 * format, decoded independently here.
 *
 * Every test decodes the produced envelope's header words, JSON context
 * and body region with its own DataView and TextDecoder, never through the
 * encoder, and compares the exact JSON field sets and known values. The
 * body is a subarray over a larger backing buffer, so the byteOffset and
 * byteLength boundaries, the untouched prefix and suffix and the source's
 * own bytes are all direct witnesses.
 */

import { describe, expect, it } from "vitest";

import {
  encodeVideoDicomwebEnvelope,
  VIDEO_DICOMWEB_BODY_MAX_BYTES,
  VIDEO_DICOMWEB_CONTEXT_MAX_BYTES,
  VIDEO_DICOMWEB_ENVELOPE_MAGIC,
  VIDEO_DICOMWEB_ENVELOPE_VERSION,
  VIDEO_DICOMWEB_HEADER_BYTES,
} from "./video-dicomweb.js";
import { OcelliError } from "./ocelli-error.js";

/** The synthetic identity triple every envelope names. */
const EXPECTED = {
  studyUid: "1.2.826.0.1.3680043.8.498.201.1",
  seriesUid: "1.2.826.0.1.3680043.8.498.201.2",
  instanceUid: "1.2.826.0.1.3680043.8.498.201.3",
};

/** Twelve synthetic body bytes, inside a backing buffer with junk edges. */
interface EdgeBody {
  backing: Uint8Array;
  body: Uint8Array;
  bodyBytes: number[];
}

function edgeBody(): EdgeBody {
  const bodyBytes = [0x89, 0x50, 0x4e, 0x47, 1, 2, 3, 4, 5, 6, 7, 8];
  const backing = new Uint8Array(21);
  backing.set([0xde, 0xad, 0xbe, 0xef], 0);
  backing.set(bodyBytes, 4);
  backing.set([0x09, 0x09, 0x09, 0x09, 0x09], 16);
  return { backing, body: backing.subarray(4, 16), bodyBytes };
}

/** One independently decoded envelope. */
interface Decoded {
  magic: number;
  version: number;
  contextLength: number;
  bodyLength: number;
  contextKeys: string[];
  context: Record<string, unknown>;
  body: Uint8Array;
  trailing: number;
}

function decode(buffer: ArrayBuffer): Decoded {
  const bytes = new Uint8Array(buffer);
  const view = new DataView(buffer);
  const magic = view.getUint32(0, true);
  const version = view.getUint32(4, true);
  const contextLength = view.getUint32(8, true);
  const bodyLength = view.getUint32(12, true);
  const contextBytes = bytes.subarray(
    VIDEO_DICOMWEB_HEADER_BYTES,
    VIDEO_DICOMWEB_HEADER_BYTES + contextLength,
  );
  const context = JSON.parse(new TextDecoder().decode(contextBytes)) as Record<string, unknown>;
  const body = bytes.subarray(VIDEO_DICOMWEB_HEADER_BYTES + contextLength);
  return {
    magic,
    version,
    contextLength,
    bodyLength,
    contextKeys: Object.keys(context),
    context,
    body,
    trailing: bytes.byteLength - VIDEO_DICOMWEB_HEADER_BYTES - contextLength - bodyLength,
  };
}

describe("the private dicomweb envelope encoder", () => {
  it("writes the exact four LE header words, the UTF-8 count and the uri context for a Part 10 response", () => {
    const { body, bodyBytes } = edgeBody();
    const envelope = encodeVideoDicomwebEnvelope(body, { type: "wado-uri-part10" }, EXPECTED);
    const decoded = decode(envelope);
    expect(decoded.magic).toBe(VIDEO_DICOMWEB_ENVELOPE_MAGIC);
    expect(decoded.version).toBe(VIDEO_DICOMWEB_ENVELOPE_VERSION);
    // The context word is the JSON object's own UTF-8 byte count, recomputed
    // here from the exact fields the schema names, not read from the envelope.
    const expectedContext = {
      representation: "uri",
      expected: {
        study_uid: EXPECTED.studyUid,
        series_uid: EXPECTED.seriesUid,
        instance_uid: EXPECTED.instanceUid,
      },
    };
    const expectedCount = new TextEncoder().encode(JSON.stringify(expectedContext)).length;
    expect(decoded.contextLength).toBe(expectedCount);
    expect(decoded.contextLength).toBeLessThanOrEqual(VIDEO_DICOMWEB_CONTEXT_MAX_BYTES);
    expect(decoded.bodyLength).toBe(body.byteLength);
    expect(envelope.byteLength).toBe(16 + expectedCount + body.byteLength);
    expect(decoded.trailing).toBe(0);
    // The uri context carries exactly the two fields and the exact triple,
    // and no boundary in any form, not even null.
    expect(decoded.contextKeys).toEqual(["representation", "expected"]);
    expect(decoded.context).toEqual(expectedContext);
    expect("boundary" in decoded.context).toBe(false);
    void bodyBytes;
  });

  it("writes the rs context with the boundary verbatim and copies the selected subarray body once", () => {
    const { backing, body, bodyBytes } = edgeBody();
    const before = Uint8Array.from(backing);
    const envelope = encodeVideoDicomwebEnvelope(
      body,
      { type: "wado-rs-instances", boundary: "synthetic+boundary+7f3a" },
      EXPECTED,
    );
    const decoded = decode(envelope);
    expect(decoded.contextKeys).toEqual(["representation", "expected", "boundary"]);
    expect(decoded.context.representation).toBe("rs");
    expect(decoded.context.boundary).toBe("synthetic+boundary+7f3a");
    const expected = decoded.context.expected as Record<string, string>;
    expect(Object.keys(expected)).toEqual(["study_uid", "series_uid", "instance_uid"]);
    expect(expected).toEqual({
      study_uid: EXPECTED.studyUid,
      series_uid: EXPECTED.seriesUid,
      instance_uid: EXPECTED.instanceUid,
    });
    // The body region is exactly the subarray's selected window: the
    // backing buffer's junk prefix and suffix appear nowhere in the
    // envelope, the boundary sits exactly after the context, and the
    // source backing bytes are unchanged after the encode.
    expect(Array.from(decoded.body)).toEqual(bodyBytes);
    expect(decoded.body.byteLength).toBe(body.byteLength);
    expect(decoded.trailing).toBe(0);
    expect(backing).toEqual(before);
  });

  it("encodes an empty body and a quoted boundary string exactly once each", () => {
    const empty = encodeVideoDicomwebEnvelope(
      new Uint8Array(0),
      { type: "wado-rs-instances", boundary: '"q"' },
      EXPECTED,
    );
    const decoded = decode(empty);
    expect(decoded.bodyLength).toBe(0);
    expect(decoded.context.boundary).toBe('"q"');
    expect(empty.byteLength).toBe(16 + decoded.contextLength);
  });

  it("refuses qido and frames kinds statically with no rendered fallback", () => {
    const { body } = edgeBody();
    expect(() =>
      encodeVideoDicomwebEnvelope(body, { type: "qido-json" }, EXPECTED),
    ).toThrow(OcelliError);
    expect(() =>
      encodeVideoDicomwebEnvelope(
        body,
        { type: "wado-rs-frames", boundary: "b", mediaType: "image/gif" },
        EXPECTED,
      ),
    ).toThrow(OcelliError);
  });

  it("refuses a body over the 33554432-byte cap before any envelope exists", () => {
    const over = new Uint8Array(VIDEO_DICOMWEB_BODY_MAX_BYTES + 1);
    expect(() =>
      encodeVideoDicomwebEnvelope(over, { type: "wado-uri-part10" }, EXPECTED),
    ).toThrow(OcelliError);
  });

  it("refuses a context over the 1024-byte UTF-8 cap", () => {
    const { body } = edgeBody();
    const long = "1.2.826.0.1.3680043.8.498.";
    const wide = {
      studyUid: long + "1".repeat(400),
      seriesUid: long + "2".repeat(400),
      instanceUid: long + "3".repeat(400),
    };
    expect(() =>
      encodeVideoDicomwebEnvelope(body, { type: "wado-uri-part10" }, wide),
    ).toThrow(OcelliError);
  });

  it("refuses an rs kind whose boundary is not a string", () => {
    const { body } = edgeBody();
    expect(() =>
      encodeVideoDicomwebEnvelope(
        body,
        { type: "wado-rs-instances", boundary: undefined as unknown as string },
        EXPECTED,
      ),
    ).toThrow(OcelliError);
  });
});
