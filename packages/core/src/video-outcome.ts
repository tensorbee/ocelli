/**
 * The operation-local result of one `video_open_input` call, validated in
 * this shell, never recomputed: shape validation is the TS side's, and the
 * native result serialization stays in Rust. The metadata is the native
 * result's own JSON object, carried verbatim into the opened reply as the
 * protocol's metadata bytes. These bytes are status, not pixel data and
 * not an arbitrary DICOM metadata mirror.
 */
export interface NativeVideoOutcome {
  readonly accepted: boolean;
  readonly code: number;
  readonly error?: string;
  readonly epoch?: number;
  /** The accepted source's own metadata object, re-encoded verbatim. */
  readonly metadata?: Uint8Array;
}

/**
 * Validate one outcome result's shape against the native JSON contract:
 * accepted boolean, code integer, an optional safe error sentence and, on
 * success only, the actual opaque epoch beside the accepted source's own
 * metadata object. The native schema writes that metadata object
 * verbatim, so it parses as a JSON object here, never as byte bytes. A
 * shape that does not match is a worker defect named here, so a malformed
 * result never reads as a refused open.
 */
export function readNativeVideoOutcome(bytes: Uint8Array, mode: "open" | "settlement" = "open"): NativeVideoOutcome {
  let parsed: unknown;
  try {
    parsed = JSON.parse(new TextDecoder().decode(bytes));
  } catch (cause) {
    throw new TypeError(
      `the video open result is not UTF-8 JSON: ${cause instanceof Error ? cause.message : String(cause)}`,
    );
  }
  if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
    throw new TypeError("the video open result is not an object");
  }
  const record = parsed as Record<string, unknown>;
  if (typeof record.accepted !== "boolean") {
    throw new TypeError("the video open result's accepted is not a boolean");
  }
  if (
    typeof record.code !== "number" ||
    !Number.isInteger(record.code) ||
    record.code < 0
  ) {
    throw new TypeError("the video open result's code is not an integer");
  }
  // The native success variant is exactly code zero: a nonzero code on an
  // acceptance would dress a refusal up as success. The Rust producer never
  // emits one, so this is the validation contract, not a native policy.
  if (record.accepted && record.code !== 0) {
    throw new TypeError("the video open result's code is not zero on an acceptance");
  }
  if (record.error !== undefined && typeof record.error !== "string") {
    throw new TypeError("the video open result's error is not a string");
  }
  const outcome: {
    accepted: boolean;
    code: number;
    error?: string;
    epoch?: number;
    metadata?: Uint8Array;
  } = {
    accepted: record.accepted,
    code: record.code,
    ...(record.error === undefined ? {} : { error: record.error as string }),
  };
  if (mode === "settlement") {
    if (record.epoch !== undefined || record.metadata !== undefined) {
      throw new TypeError("the video settlement carries source metadata");
    }
    if (!record.accepted && record.code === 0) {
      throw new TypeError("the video settlement refusal has no code");
    }
    return outcome;
  }
  if (record.epoch !== undefined || record.metadata !== undefined) {
    if (typeof record.epoch !== "number" || !Number.isInteger(record.epoch) || record.epoch < 0 || record.epoch > 0xffff_ffff) {
      throw new TypeError("the video open result's epoch is not an unsigned32 value");
    }
    // The reserved zero epoch is the no-source value, never an acceptance:
    // the native epoch is nonzero by construction, `Session::next_nonzero`
    // maps a wrapped zero to one, so MAX wrapping to one stays valid.
    if (record.epoch === 0) {
      throw new TypeError("the video open result's epoch is zero on an acceptance");
    }
    if (typeof record.metadata !== "object" || record.metadata === null || Array.isArray(record.metadata)) {
      throw new TypeError("the video open result's metadata is not an object");
    }
    if (!record.accepted) {
      throw new TypeError("the video open result carries epoch and metadata on a refusal");
    }
    outcome.epoch = record.epoch;
    // The native result's own metadata object, serialized verbatim into
    // the protocol's metadata bytes. No global export is read.
    outcome.metadata = new TextEncoder().encode(JSON.stringify(record.metadata));
  } else if (record.accepted) {
    throw new TypeError("the video open result carries no epoch and metadata on an acceptance");
  }
  return outcome;
}

