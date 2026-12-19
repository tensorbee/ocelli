/**
 * A single-frame Secondary Capture image from 8-bit display bytes.
 *
 * F-330 moves the bytes to the Rust document codec. PS3.3 A.8.1 is the
 * Secondary Capture Image IOD. The SOP class is
 * 1.2.840.10008.5.1.4.1.1.7. C.7.6.3 is the image pixel module.
 * C.8.6.2 Conversion Type is WSD, a workstation capture.
 * Both writers use the caller's display bytes directly. The synthetic
 * writer omits source context. The rendered writer carries the verified
 * study context and references to the source images.
 */

import {
  DOCUMENT_BASIC_PIXELS_MAX,
  boundedDocumentBytes,
  documentModule,
  unpackCapture,
} from "./document-codec.js";
import {
  RENDERED_SECONDARY_CAPTURE_KEYS,
  SECONDARY_CAPTURE_REQUEST_KEYS,
  refuseUnknownOptions,
} from "./options.js";

export type SecondaryCaptureRequest = {
  study: string;
  series: string;
  instance: string;
  columns: number;
  rows: number;
  pixels: Uint8Array;
};

export type SecondaryCaptureImage = {
  columns: number;
  rows: number;
  pixels: Uint8Array;
};

/** PS3.3 C.7.1.1 and C.7.2.1 Type 2 fields from the source study. */
export type SecondaryCaptureStudyIdentity = {
  patientName?: string;
  patientId?: string;
  patientBirthDate?: string;
  patientSex?: string;
  studyDate?: string;
  studyTime?: string;
  referringPhysicianName?: string;
  studyId?: string;
  accession?: string;
};

type CaptureSource = {
  series: string;
  sopClass: string;
  instance: string;
  referencedFrame?: number;
};

/** Display bytes and references verified by the owner of one settled capture. */
export type RenderedSecondaryCapture = {
  sourceStudy: string;
  sources: ReadonlyArray<CaptureSource>;
  series: string;
  instance: string;
  columns: number;
  rows: number;
  format: "MONOCHROME2" | "RGB";
  /** Pixel shape as the positive integer vertical:horizontal ratio (0028,0034). */
  pixelAspectRatio?: readonly [number, number];
  pixels: Uint8Array;
  identity: SecondaryCaptureStudyIdentity;
};

export const MAX_CAPTURE_PIXELS = 8_388_608;

/** The rendered capture reference bound, `MAX_SOURCE_REFERENCES` in Rust. */
const MAX_SOURCE_REFERENCES = 65_535;

/** The declared keys of one rendered capture source, as the legacy writer had them. */
const SOURCE_KEYS = [
  "series",
  "sopClass",
  "instance",
  "referencedFrame",
] as const satisfies readonly (keyof CaptureSource)[];

/** The declared keys of one capture identity, as the legacy writer had them. */
const IDENTITY_KEYS = [
  "patientName",
  "patientId",
  "patientBirthDate",
  "patientSex",
  "studyDate",
  "studyTime",
  "referringPhysicianName",
  "studyId",
  "accession",
] as const satisfies readonly (keyof SecondaryCaptureStudyIdentity)[];

/**
 * The pixel count for a `u16` columns and rows pair, or `null` when the
 * shape is already refused. PS3.3 C.7.6.3 makes both attributes US.
 */
function pixelCount(columns: number, rows: number): number | null {
  if (!Number.isSafeInteger(columns) || !Number.isSafeInteger(rows)) {
    return null;
  }
  if (columns < 1 || rows < 1 || columns > 65_535 || rows > 65_535) {
    return null;
  }
  return columns * rows;
}

/** Write one secondary capture. A short pixel buffer returns nothing. */
export function writeSecondaryCapture(request: SecondaryCaptureRequest): Uint8Array | null {
  refuseUnknownOptions("SecondaryCaptureRequest", request, SECONDARY_CAPTURE_REQUEST_KEYS);
  const codec = documentModule();
  try {
    // The basic capture has no `MAX_CAPTURE_PIXELS`; that bound is the
    // rendered capture's. It still has a raster ceiling: 64 MiB is
    // `DOCUMENT_BASIC_PIXELS_MAX` in the Rust codec, and it keeps the data
    // set inside the reader's bound once the image module is added.
    if (!(request.pixels instanceof Uint8Array)) {
      return null;
    }
    const count = pixelCount(request.columns, request.rows);
    if (count === null || request.pixels.byteLength !== count) {
      return null;
    }
    if (request.pixels.byteLength > DOCUMENT_BASIC_PIXELS_MAX) {
      return null;
    }
    const metadata = {
      study: request.study,
      series: request.series,
      instance: request.instance,
      columns: request.columns,
      rows: request.rows,
    };
    return codec.writeSecondaryCapture(JSON.stringify(metadata), request.pixels) ?? null;
  } catch {
    return null;
  }
}

/** Write the exact packed raster of one settled view as a derived Secondary Capture. */
export function writeRenderedSecondaryCapture(capture: RenderedSecondaryCapture): Uint8Array | null {
  refuseUnknownOptions("RenderedSecondaryCapture", capture, RENDERED_SECONDARY_CAPTURE_KEYS);
  const codec = documentModule();
  try {
    if (!(capture.pixels instanceof Uint8Array)) {
      return null;
    }
    if (!Array.isArray(capture.sources) || capture.sources.length > MAX_SOURCE_REFERENCES) {
      return null;
    }
    if (capture.format !== "MONOCHROME2" && capture.format !== "RGB") {
      return null;
    }
    const count = pixelCount(capture.columns, capture.rows);
    const samples = capture.format === "RGB" ? 3 : 1;
    if (count === null || count > MAX_CAPTURE_PIXELS) {
      return null;
    }
    if (capture.pixels.byteLength !== count * samples) {
      return null;
    }
    // The legacy writer refused an unexpected key on the identity and on
    // every source inside its catch, so both returned null. Keep that rule
    // here, where the Rust data types would otherwise ignore the key.
    refuseUnknownOptions("SecondaryCaptureStudyIdentity", capture.identity, IDENTITY_KEYS);
    for (const source of capture.sources) {
      refuseUnknownOptions("RenderedSecondaryCapture source", source, SOURCE_KEYS);
    }
    const metadata = {
      sourceStudy: capture.sourceStudy,
      sources: capture.sources,
      series: capture.series,
      instance: capture.instance,
      columns: capture.columns,
      rows: capture.rows,
      format: capture.format,
      pixelAspectRatio: capture.pixelAspectRatio,
      identity: capture.identity,
    };
    return codec.writeRenderedSecondaryCapture(JSON.stringify(metadata), capture.pixels) ?? null;
  } catch {
    return null;
  }
}

/** Read the display bytes back. A windowed or patient-bearing file returns nothing. */
export function readSecondaryCapture(
  bytes: Uint8Array | ArrayBuffer,
): SecondaryCaptureImage | null {
  const codec = documentModule();
  const bounded = boundedDocumentBytes(bytes);
  if (bounded === null) {
    return null;
  }
  try {
    const packed = unpackCapture(codec.readSecondaryCapture(bounded));
    if (packed === null) {
      return null;
    }
    return { columns: packed.columns, rows: packed.rows, pixels: packed.pixels };
  } catch {
    return null;
  }
}
