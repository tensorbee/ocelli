/**
 * A single-frame Secondary Capture image from 8-bit display bytes.
 *
 * PS3.3 A.8.1 is the Secondary Capture Image IOD. The SOP class is
 * 1.2.840.10008.5.1.4.1.1.7. C.7.6.3 is the image pixel module.
 * C.8.6.2 Conversion Type is WSD, a workstation capture.
 * Both writers use the caller's display bytes directly. The synthetic
 * writer omits source context. The rendered writer carries the verified
 * study context and references to the source images.
 */

import dcmjs from "dcmjs";

import {
  RENDERED_SECONDARY_CAPTURE_KEYS,
  SECONDARY_CAPTURE_REQUEST_KEYS,
  refuseUnknownOptions,
} from "./options.js";
import { part10 } from "./tid1500.js";

const SOP_CLASS = "1.2.840.10008.5.1.4.1.1.7";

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

type RecordValue = Record<string, unknown>;

function isRecord(value: unknown): value is RecordValue {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function textField(value: unknown): string | null {
  if (typeof value === "string" && value.length > 0) {
    return value;
  }
  if (typeof value === "number" && Number.isFinite(value)) {
    return String(value);
  }
  if (Array.isArray(value)) {
    return textField(value[0]);
  }
  return null;
}

function whole(value: unknown): number | null {
  const text = textField(value);
  if (text === null || !/^[0-9]+$/u.test(text)) {
    return null;
  }
  const parsed = Number(text);
  return Number.isSafeInteger(parsed) ? parsed : null;
}

function syntheticUid(value: string): boolean {
  return value.startsWith("2.25.") && dicomUid(value);
}

function dicomUid(value: string): boolean {
  if (value.length === 0 || value.length > 64 || value.startsWith(".") || value.endsWith(".")) {
    return false;
  }
  if (value.includes("..")) {
    return false;
  }
  const parts = value.split(".");
  for (const part of parts) {
    if (!/^[0-9]+$/u.test(part)) {
      return false;
    }
    if (part.length > 1 && part.startsWith("0")) {
      return false;
    }
  }
  return true;
}

function exactBuffer(bytes: Uint8Array | ArrayBuffer): ArrayBuffer {
  const view = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
  const copy = new ArrayBuffer(view.byteLength);
  new Uint8Array(copy).set(view);
  return copy;
}

function pixelBytes(value: unknown): Uint8Array | null {
  if (value instanceof Uint8Array) {
    return new Uint8Array(value);
  }
  if (value instanceof ArrayBuffer) {
    return new Uint8Array(value);
  }
  if (Array.isArray(value) && value.length === 1) {
    return pixelBytes(value[0]);
  }
  return null;
}

const US_MAX = 65535;

function pixelCount(columns: number, rows: number): number | null {
  if (
    !Number.isSafeInteger(columns) ||
    !Number.isSafeInteger(rows) ||
    columns < 1 ||
    rows < 1 ||
    columns > US_MAX ||
    rows > US_MAX
  ) {
    return null;
  }
  return columns * rows;
}

function displayedPixels(columns: number, rows: number, stored: Uint8Array): Uint8Array | null {
  const count = pixelCount(columns, rows);
  if (count === null) {
    return null;
  }
  if (stored.length === count) {
    return stored;
  }
  const pad = stored[count];
  if (count % 2 === 1 && stored.length === count + 1 && pad === 0) {
    return stored.subarray(0, count);
  }
  return null;
}

function writeImage(request: SecondaryCaptureRequest): Uint8Array | null {
  if (
    !syntheticUid(request.study) ||
    !syntheticUid(request.series) ||
    !syntheticUid(request.instance)
  ) {
    return null;
  }
  if (!(request.pixels instanceof Uint8Array)) {
    return null;
  }
  const count = pixelCount(request.columns, request.rows);
  if (count === null || request.pixels.length !== count) {
    return null;
  }
  const dataset = {
    SOPClassUID: SOP_CLASS,
    SOPInstanceUID: request.instance,
    StudyInstanceUID: request.study,
    SeriesInstanceUID: request.series,
    Modality: "OT",
    ConversionType: "WSD",
    InstanceNumber: 1,
    SamplesPerPixel: 1,
    PhotometricInterpretation: "MONOCHROME2",
    Rows: request.rows,
    Columns: request.columns,
    BitsAllocated: 8,
    BitsStored: 8,
    HighBit: 7,
    PixelRepresentation: 0,
    PixelData: new Uint8Array(request.pixels),
    _vrMap: { PixelData: "OB" },
  };
  // The same file meta as every other writer here, PS3.10 Table 7.1-1.
  return part10(dataset, SOP_CLASS, request.instance);
}

/** Write one secondary capture. A short pixel buffer returns nothing. */
export function writeSecondaryCapture(request: SecondaryCaptureRequest): Uint8Array | null {
  refuseUnknownOptions("SecondaryCaptureRequest", request, SECONDARY_CAPTURE_REQUEST_KEYS);
  try {
    return writeImage(request);
  } catch {
    return null;
  }
}

export const MAX_CAPTURE_PIXELS = 8_388_608;
const MAX_SOURCE_REFERENCES = 65_535;
const MAX_IS = 2_147_483_647; // PS3.5 6.2, signed IS.
const MAX_SHORT_VR_BYTES = 65_534;
const MAX_UUID_DECIMAL = (1n << 128n) - 1n;
const SOURCE_KEYS = ["series", "sopClass", "instance", "referencedFrame"] as const;
const IDENTITY_KEYS = [
  "patientName", "patientId", "patientBirthDate", "patientSex", "studyDate",
  "studyTime", "referringPhysicianName", "studyId", "accession",
] as const satisfies readonly (keyof SecondaryCaptureStudyIdentity)[];

function captureUid(value: unknown): value is string {
  if (typeof value !== "string" || !dicomUid(value)) return false;
  const [root, child, ...rest] = value.split(".");
  return child !== undefined && rest.length > 0 &&
    (root === "2" || ((root === "0" || root === "1") && Number(child) <= 39));
}

function newCaptureUid(value: unknown): value is string {
  return typeof value === "string" && /^2\.25\.(0|[1-9][0-9]{0,38})$/u.test(value) &&
    BigInt(value.slice(5)) <= MAX_UUID_DECIMAL;
}

function identityText(value: unknown, limit: number): value is string {
  return typeof value === "string" && value.length <= limit * 2 &&
    !/[\\\p{Cc}\p{Cs}]/u.test(value) && Array.from(value).length <= limit;
}

function personName(value: unknown): value is string {
  if (typeof value !== "string" || value.length > 386) return false;
  const groups = value.split("=");
  return groups.length <= 3 && groups.every((group) =>
    identityText(group, 64) && group.split("^").length <= 5);
}

function studyDate(value: unknown): value is string {
  if (value === "") return true;
  if (typeof value !== "string" || !/^[0-9]{8}$/u.test(value)) return false;
  const year = Number(value.slice(0, 4));
  const month = Number(value.slice(4, 6));
  const day = Number(value.slice(6, 8));
  const date = new Date(0);
  date.setUTCFullYear(year, month - 1, day);
  return year > 0 && date.getUTCFullYear() === year &&
    date.getUTCMonth() === month - 1 && date.getUTCDate() === day;
}

function studyIdentity(identity: SecondaryCaptureStudyIdentity): RecordValue | null {
  refuseUnknownOptions("SecondaryCaptureStudyIdentity", identity, IDENTITY_KEYS);
  const {
    patientName = "", patientId = "", patientBirthDate = "", patientSex = "",
    studyDate: date = "", studyTime = "", referringPhysicianName = "", studyId = "", accession = "",
  } = identity;
  if (
    !personName(patientName) || !identityText(patientId, 64) || !studyDate(patientBirthDate) ||
    !["", "M", "F", "O"].includes(patientSex) || !studyDate(date) ||
    typeof studyTime !== "string" ||
    (studyTime !== "" && !/^(?:[01][0-9]|2[0-3])(?:[0-5][0-9](?:(?:[0-5][0-9]|60)(?:\.[0-9]{1,6})?)?)?$/u.test(studyTime)) ||
    !personName(referringPhysicianName) || !identityText(studyId, 16) || !identityText(accession, 16)
  ) {
    return null;
  }
  return {
    SpecificCharacterSet: "ISO_IR 192",
    PatientName: patientName,
    PatientID: patientId,
    PatientBirthDate: patientBirthDate,
    PatientSex: patientSex,
    StudyDate: date,
    StudyTime: studyTime,
    ReferringPhysicianName: referringPhysicianName,
    StudyID: studyId,
    AccessionNumber: accession,
  };
}

function sourceImages(capture: RenderedSecondaryCapture): RecordValue[] | null {
  if (!Array.isArray(capture.sources) || capture.sources.length < 1 ||
      capture.sources.length > MAX_SOURCE_REFERENCES) return null;

  const byInstance = new Map<string, {
    series: string;
    sopClass: string;
    frames: Set<number> | null;
    frameFieldBytes: number;
  }>();
  for (const source of capture.sources) {
    refuseUnknownOptions("RenderedSecondaryCapture source", source, SOURCE_KEYS);
    const { series, sopClass, instance, referencedFrame: frame } = source;
    if (!captureUid(series) || !captureUid(sopClass) || !captureUid(instance) ||
        series === capture.series || series === capture.instance ||
        instance === capture.series || instance === capture.instance ||
        (frame !== undefined && (!Number.isInteger(frame) || frame < 1 || frame > MAX_IS))) {
      return null;
    }
    const previous = byInstance.get(instance);
    if (previous === undefined) {
      byInstance.set(instance, {
        series, sopClass,
        frames: frame === undefined ? null : new Set([frame]),
        frameFieldBytes: frame === undefined ? 0 : String(frame).length,
      });
      continue;
    }
    if (previous.series !== series || previous.sopClass !== sopClass ||
        previous.frames === null || frame === undefined || previous.frames.has(frame)) return null;
    previous.frameFieldBytes += 1 + String(frame).length;
    if (previous.frameFieldBytes > MAX_SHORT_VR_BYTES) return null;
    previous.frames.add(frame);
  }
  // C.12.4 uses SOP pairs. PS3.3 10.3 attaches one or more frame numbers to a pair.
  return Array.from(byInstance, ([instance, source]) => ({
    ReferencedSOPClassUID: source.sopClass,
    ReferencedSOPInstanceUID: instance,
    ...(source.frames === null ? {} : { ReferencedFrameNumber: Array.from(source.frames) }),
  }));
}

/** Write the exact packed raster of one settled view as a derived Secondary Capture. */
export function writeRenderedSecondaryCapture(capture: RenderedSecondaryCapture): Uint8Array | null {
  refuseUnknownOptions("RenderedSecondaryCapture", capture, RENDERED_SECONDARY_CAPTURE_KEYS);
  try {
    const { sourceStudy, series, instance, columns, rows, format, pixels, pixelAspectRatio } = capture;
    if (pixelAspectRatio !== undefined && (!Array.isArray(pixelAspectRatio) ||
        pixelAspectRatio.length !== 2 || ![pixelAspectRatio[0], pixelAspectRatio[1]].every((value) =>
          Number.isInteger(value) && value >= 1 && value <= MAX_IS))) {
      return null;
    }
    const count = pixelCount(columns, rows);
    const samples = format === "RGB" ? 3 : 1;
    if (!captureUid(sourceStudy) || !newCaptureUid(series) || !newCaptureUid(instance) ||
        series === instance || series === sourceStudy || instance === sourceStudy ||
        (format !== "MONOCHROME2" && format !== "RGB") || !(pixels instanceof Uint8Array) ||
        count === null || count > MAX_CAPTURE_PIXELS || pixels.length !== count * samples) {
      return null;
    }
    const identity = studyIdentity(capture.identity);
    const sources = sourceImages(capture);
    if (identity === null || sources === null) return null;
    const dataset = {
      ...identity,
      SOPClassUID: SOP_CLASS,
      SOPInstanceUID: instance,
      StudyInstanceUID: sourceStudy,
      SeriesInstanceUID: series,
      SeriesNumber: "",
      InstanceNumber: 1,
      PatientOrientation: "",
      ConversionType: "WSD",
      ImageType: ["DERIVED", "SECONDARY"],
      SourceImageSequence: sources,
      SamplesPerPixel: samples,
      PhotometricInterpretation: format,
      ...(samples === 3 ? { PlanarConfiguration: 0 } : {}),
      Rows: rows,
      Columns: columns,
      ...(pixelAspectRatio && pixelAspectRatio[0] !== pixelAspectRatio[1]
        ? { PixelAspectRatio: Array.from(pixelAspectRatio) } : {}),
      BitsAllocated: 8,
      BitsStored: 8,
      HighBit: 7,
      PixelRepresentation: 0,
      // dcmjs writes OB views from their backing buffer's start.
      PixelData: pixels.byteOffset === 0 && pixels.byteLength === pixels.buffer.byteLength &&
        pixels.buffer instanceof ArrayBuffer ? pixels : new Uint8Array(exactBuffer(pixels)),
      _vrMap: { PixelData: "OB" },
    };
    return part10(dataset, SOP_CLASS, instance);
  } catch {
    return null;
  }
}

function readImage(bytes: Uint8Array | ArrayBuffer): SecondaryCaptureImage | null {
  const dict = dcmjs.data.DicomMessage.readFile(exactBuffer(bytes));
  const dataset = dcmjs.data.DicomMetaDictionary.naturalizeDataset(dict.dict);
  if (!isRecord(dataset)) {
    return null;
  }
  if (textField(dataset.SOPClassUID) !== SOP_CLASS) {
    return null;
  }
  if (textField(dataset.PhotometricInterpretation) !== "MONOCHROME2") {
    return null;
  }
  if (textField(dataset.ConversionType) !== "WSD" || textField(dataset.Modality) !== "OT") {
    return null;
  }
  if (
    whole(dataset.SamplesPerPixel) !== 1 ||
    whole(dataset.BitsAllocated) !== 8 ||
    whole(dataset.BitsStored) !== 8 ||
    whole(dataset.HighBit) !== 7 ||
    whole(dataset.PixelRepresentation) !== 0
  ) {
    return null;
  }
  if (
    dataset.WindowCenter !== undefined ||
    dataset.WindowWidth !== undefined ||
    dataset.PatientName !== undefined ||
    dataset.PatientID !== undefined
  ) {
    return null;
  }
  const columns = whole(dataset.Columns);
  const rows = whole(dataset.Rows);
  const stored = pixelBytes(dataset.PixelData);
  if (columns === null || rows === null || stored === null) {
    return null;
  }
  const pixels = displayedPixels(columns, rows, stored);
  if (pixels === null) {
    return null;
  }
  return { columns, rows, pixels: new Uint8Array(pixels) };
}

/** Read the display bytes back. A windowed or patient-bearing file returns nothing. */
export function readSecondaryCapture(
  bytes: Uint8Array | ArrayBuffer,
): SecondaryCaptureImage | null {
  try {
    return readImage(bytes);
  } catch {
    return null;
  }
}
