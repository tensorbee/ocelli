/**
 * TID 2010 key-object round trip for one title and one composite.
 *
 * F-330 moves the bytes to the Rust document codec. PS3.16 TID 2010 requires
 * a coded document title from CID 7010 and at least one referenced object.
 * The caller title is the row 7 text, code (113012, DCM, "Key Object
 * Description"). The coded title stays (113000, DCM, "Of Interest").
 * The referenced object is an IMAGE item for an image storage class, PS3.16
 * TID 2010 row 8, a WAVEFORM item for a waveform class, row 9, and a
 * COMPOSITE item otherwise, row 10, since F-215.
 * The SOP class is Key Object Selection Document
 * 1.2.840.10008.5.1.4.1.1.88.59.
 */

import { boundedDocumentBytes, documentModule } from "./document-codec.js";
import { KEY_OBJECT_REQUEST_KEYS, refuseUnknownOptions } from "./options.js";
import { newUid, type ReportSource } from "./tid1500.js";

export type KeyObjectRequest = {
  title: string;
  study: string;
  series: string;
  instance: string;
  referencedClass: string;
  referencedInstance: string;
};

export type KeyObjectDocument = {
  title: string;
  referencedClass: string;
  referencedInstance: string;
};

/** One key image, TID 2010 row 8. `frame` is a Referenced Frame Number counted from 1. */
export type KeyReference = {
  sopClass: string;
  sopInstance: string;
  frame?: number;
};

/** One Key Object Selection read as its references. */
export type KeyObjects = {
  study: string;
  series: string;
  sopInstance: string;
  /** Content Date and Content Time, DA and TM text, PS3.3 C.17.6.2. */
  contentDate: string;
  contentTime: string;
  instanceNumber: number;
  /** Manufacturer, PS3.3 C.7.5.1, empty when absent. */
  manufacturer: string;
  references: readonly KeyReference[];
};

function serialize(value: unknown): string {
  return JSON.stringify(value);
}

function parseJson<T>(text: string | undefined): T | null {
  return text === undefined ? null : (JSON.parse(text) as T);
}

/** Write one key-object document. An empty title or UID returns nothing. */
export function writeKeyObject(request: KeyObjectRequest): Uint8Array | null {
  refuseUnknownOptions("KeyObjectRequest", request, KEY_OBJECT_REQUEST_KEYS);
  const codec = documentModule();
  try {
    return codec.writeKeyObject(serialize(request)) ?? null;
  } catch {
    return null;
  }
}

/** Read one key object. Another template, including TID 1500, returns nothing. */
export function readKeyObject(bytes: Uint8Array | ArrayBuffer): KeyObjectDocument | null {
  const codec = documentModule();
  const bounded = boundedDocumentBytes(bytes);
  if (bounded === null) {
    return null;
  }
  try {
    return parseJson<KeyObjectDocument>(codec.readKeyObject(bounded));
  } catch {
    return null;
  }
}

/**
 * Write one Key Object Selection listing every reference, an image as a TID
 * 2010 row 8 IMAGE item, a waveform as a row 9 WAVEFORM item and any other
 * object as a row 10 COMPOSITE item.
 * Each reference must be in `source.evidence`, or nothing is written, and
 * Current Requested Procedure Evidence Sequence lists exactly those. The
 * study UID is the user's, so any well-formed UID is accepted.
 * `source.predecessors` is not written, because C.17.6.2 has no such
 * attribute. An empty list or a refused source returns nothing.
 */
export function writeKeyObjects(
  references: readonly KeyReference[],
  source: ReportSource,
): Uint8Array | null {
  const codec = documentModule();
  try {
    const sopInstance = newUid();
    const seriesInstance = newUid();
    return (
      codec.writeKeyObjects(
        serialize(references),
        serialize(source),
        seriesInstance,
        sopInstance,
      ) ?? null
    );
  } catch {
    return null;
  }
}

/**
 * Read every IMAGE, WAVEFORM and COMPOSITE reference of a Key Object Selection.
 * Another template, another SOP class or a malformed reference returns nothing.
 */
export function readKeyObjects(bytes: Uint8Array | ArrayBuffer): KeyObjects | null {
  const codec = documentModule();
  const bounded = boundedDocumentBytes(bytes);
  if (bounded === null) {
    return null;
  }
  try {
    return parseJson<KeyObjects>(codec.readKeyObjects(bounded));
  } catch {
    return null;
  }
}
