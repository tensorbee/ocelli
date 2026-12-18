/**
 * TID 1500 round trip for one NUM per content-tree root, and since F-215
 * for TID 1410 measurement groups of any value type.
 *
 * F-330 moves the bytes to the Rust document codec. The TypeScript surface
 * keeps the logical inputs and outputs and the UID generation, and the codec
 * owns the envelope, the content tree and the validation. The local rules are
 * in `.claude/plans/F-097-design.md` and `.claude/plans/F-215-design.md`.
 */

import { boundedDocumentBytes, documentModule } from "./document-codec.js";
import { MEASUREMENT_ITEM_LIMIT } from "./measurement-persist.js";
import type { ContentItem } from "./sr.js";

export type TidSource = {
  study: string;
  series: string;
  sopClass: string;
  sopInstance: string;
};

/** One referenced instance, by series. */
export type DocumentReference = {
  series: string;
  sopClass: string;
  sopInstance: string;
};

/**
 * The patient, study and document attributes of one written document.
 *
 * `study`, `patientName`, `patientId`, `studyDate`, `studyTime` and
 * `accession` are copied from the referenced images. `contentDate` and
 * `contentTime` are DA and TM text. `evidence` lists every referenced
 * instance and `predecessors` every document this one replaces.
 */
export type ReportSource = {
  study: string;
  patientName: string;
  patientId: string;
  studyDate: string;
  studyTime: string;
  accession: string;
  contentDate: string;
  contentTime: string;
  evidence: readonly DocumentReference[];
  predecessors: readonly DocumentReference[];
};

/** One TID 1500 document read as measurement groups. */
export type TidGroups = {
  study: string;
  series: string;
  sopClass: string;
  sopInstance: string;
  /** The SOP Instance UIDs Predecessor Documents Sequence names. */
  predecessors: readonly string[];
  /** Each group as a content tree whose root relationship is null. */
  groups: readonly ContentItem[];
  /** Groups holding a value type or relationship the content tree does not have. */
  unread: number;
};

/** A UID of PS3.5 9.1: digits and single dots, at most 64 characters. */
export function dicomUid(value: string): boolean {
  if (value.length === 0 || value.length > 64 || value.startsWith(".") || value.endsWith(".")) {
    return false;
  }
  for (const part of value.split(".")) {
    if (!/^[0-9]+$/u.test(part) || (part.length > 1 && part.startsWith("0"))) {
      return false;
    }
  }
  return true;
}

/**
 * A 2.25 UID from 128 random bits, PS3.5 B.2: the decimal of a UUID, so at
 * most 2^128 - 1 and at most 44 characters. The folder viewer's page makes
 * its Tracking Unique Identifiers the same way.
 */
export function newUid(): string {
  const bytes = new Uint8Array(16);
  globalThis.crypto.getRandomValues(bytes);
  let value = 0n;
  for (const byte of bytes) {
    value = (value << 8n) | BigInt(byte);
  }
  return "2.25." + value.toString();
}

function serialize(value: unknown): string {
  return JSON.stringify(value);
}

function parseJson<T>(text: string | undefined): T | null {
  return text === undefined ? null : (JSON.parse(text) as T);
}

/** Write one Comprehensive 3D SR document. A refused tree returns nothing. */
export function writeTid1500(items: readonly ContentItem[], source: TidSource): Uint8Array | null {
  const codec = documentModule();
  try {
    // A null or undefined list, or anything else without an array shape,
    // returns nothing rather than throwing on `.length`.
    if (!Array.isArray(items) || items.length >= MEASUREMENT_ITEM_LIMIT) {
      return null;
    }
    // UID generation belongs to the validation catch: only the loader
    // failure and a deliberate unknown option escape a writer.
    const sopInstance = newUid();
    const seriesInstance = newUid();
    return (
      codec.writeTid1500(serialize(items), serialize(source), seriesInstance, sopInstance) ?? null
    );
  } catch {
    return null;
  }
}

/** Read NUM roots from a TID 1500 document. Another template returns nothing. */
export function readTid1500(bytes: Uint8Array | ArrayBuffer): readonly ContentItem[] | null {
  const codec = documentModule();
  const bounded = boundedDocumentBytes(bytes);
  if (bounded === null) {
    return null;
  }
  try {
    return parseJson<readonly ContentItem[]>(codec.readTid1500(bounded));
  } catch {
    return null;
  }
}

/**
 * Write one Comprehensive 3D SR whose TID 1500 row 6 container holds one
 * TID 1410 group per root. Each root must be a `(125007, DCM)` container.
 * A refused tree or source returns nothing.
 */
export function writeTid1500Groups(
  groups: readonly ContentItem[],
  source: ReportSource,
): Uint8Array | null {
  const codec = documentModule();
  try {
    if (!Array.isArray(groups) || groups.length >= MEASUREMENT_ITEM_LIMIT) {
      return null;
    }
    const sopInstance = newUid();
    const seriesInstance = newUid();
    return (
      codec.writeTid1500Groups(
        serialize(groups),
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
 * Read every TID 1410 or TID 1501 group of a TID 1500 document. A group
 * holding something the content tree cannot is counted in `unread`.
 * Another template or a file that is not an SR returns nothing.
 */
export function readTid1500Groups(bytes: Uint8Array | ArrayBuffer): TidGroups | null {
  const codec = documentModule();
  const bounded = boundedDocumentBytes(bytes);
  if (bounded === null) {
    return null;
  }
  try {
    return parseJson<TidGroups>(codec.readTid1500Groups(bounded));
  } catch {
    return null;
  }
}
