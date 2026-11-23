import { describe, expect, it } from "vitest";
import { preflightWaveform as publicPreflightWaveform } from "./index.js";

import {
  caliperReadout,
  columnExtremes,
  defaultWaveformView,
  drawWaveform,
  prepareWaveform,
  preflightWaveform,
  parseWaveformRecord,
  paperGridPx,
  readWaveformPoint,
  timeGridPx,
  WAVEFORM_MAX_SAMPLES,
  WaveformRecordError,
  type WaveformErrorCode,
  type WaveformHeader,
  type WaveformView,
} from "./waveform.js";

/**
 * F-265 Scope items 2 and 3, the WFM1 record and the shared parser. Every
 * expected value below is a literal derived by hand from the plan's wire
 * contract or from IEEE 754 bit patterns written out in the comments. No
 * expected value is computed by calling the parser under test, and the
 * fixture encoder writes bytes the way the plan's native producer will,
 * never by reading them back from the parser.
 */

/** The ASCII bytes "WFM1", which read little-endian as the u32 0x314D4657. */
const MAGIC_BYTES = new Uint8Array([0x57, 0x46, 0x4d, 0x31]);

interface FixtureChannel {
  label: string;
  unit: string;
  timeOffsetSeconds: number;
  status: string | null;
}

interface FixtureHeader {
  samplingFrequency: number;
  samples: number;
  multiplexGroupLabel: string;
  sampleInterpretation: string;
  bitsAllocated: number;
  displayScaleMmPerS: number | null;
  paddingValue: number | null;
  channels: FixtureChannel[];
  parseCount?: number;
  /** Not a Scope 2 field. Present only to inject an unknown-key refusal. */
  sweepSpeed?: number;
}

/** The Scope 2 header example's shape, two channels, fs 500. */
function baseHeader(): FixtureHeader {
  return {
    samplingFrequency: 500,
    samples: 2,
    multiplexGroupLabel: "ECG",
    sampleInterpretation: "SS",
    bitsAllocated: 16,
    displayScaleMmPerS: null,
    paddingValue: null,
    channels: [
      { label: "II", unit: "uV", timeOffsetSeconds: 0, status: null },
      { label: "V1", unit: "uV", timeOffsetSeconds: 0.025, status: "UNCALIBRATED" },
    ],
  };
}

/** Replace one channel's fields without indexing under strict array access. */
function withChannel(
  header: FixtureHeader,
  index: number,
  changes: Partial<FixtureChannel>,
): FixtureHeader {
  return {
    ...header,
    channels: header.channels.map((channel, at) =>
      at === index ? { ...channel, ...changes } : channel,
    ),
  };
}

/** The header JSON, padded with spaces (0x20) to a multiple of four BYTES. */
function jsonRegion(header: object | string): Uint8Array {
  const text = typeof header === "string" ? header : JSON.stringify(header);
  const bytes = new TextEncoder().encode(text);
  const pad = (4 - (bytes.length % 4)) % 4;
  const padded = new Uint8Array(bytes.length + pad);
  padded.set(bytes);
  padded.fill(0x20, bytes.length);
  return padded;
}

/** Little-endian f32 sample bytes, channel-major, from literal values. */
function float32Body(values: readonly number[]): Uint8Array {
  const bytes = new Uint8Array(values.length * 4);
  const view = new DataView(bytes.buffer);
  values.forEach((value, index) => view.setFloat32(index * 4, value, true));
  return bytes;
}

/** The sample count the header declares, for an otherwise complete body. */
function declaredSampleCount(header: object | string): number {
  if (typeof header === "string") {
    return 0;
  }
  const fixture = header as FixtureHeader;
  if (typeof fixture.samples === "number" && Array.isArray(fixture.channels)) {
    return fixture.samples * fixture.channels.length;
  }
  return 0;
}

interface RecordParts {
  header: object | string;
  /** Channel-major sample values. Defaults to the declared count of zeros. */
  samples?: readonly number[];
  /** Literal sample bytes, overriding `samples`. */
  rawBody?: Uint8Array;
  /** Literal header region bytes, overriding the encoded header. */
  rawRegion?: Uint8Array;
  /** The actual bytes between the prefix and the body. Default: padded JSON. */
  regionLength?: number;
  /** The u32 at offset 4. Default: the region length. */
  declaredHeaderLength?: number;
  /** Overrides the first four bytes, for wrong-magic cases. */
  magic?: Uint8Array;
  /** Zero bytes appended after the body, the data-extra case. */
  extraBody?: number;
  /** Bytes cut from the end, the data-truncated case. */
  truncateBody?: number;
}

/** Build one WFM1 record per the Scope 2 layout, from fixture parts. */
function buildRecord(parts: RecordParts): ArrayBuffer {
  const json = parts.rawRegion ?? jsonRegion(parts.header);
  const regionLength = parts.regionLength ?? json.length;
  const region = new Uint8Array(regionLength);
  region.set(json.subarray(0, Math.min(json.length, regionLength)));
  region.fill(0x20, json.length);
  const declared = parts.declaredHeaderLength ?? regionLength;
  const body = parts.rawBody ?? float32Body(parts.samples ?? new Array(declaredSampleCount(parts.header)).fill(0));
  const full = new Uint8Array(8 + regionLength + body.length + (parts.extraBody ?? 0));
  const view = new DataView(full.buffer);
  full.set(parts.magic ?? MAGIC_BYTES, 0);
  view.setUint32(4, declared, true);
  full.set(region, 8);
  full.set(body, 8 + regionLength);
  const cut = parts.truncateBody ?? 0;
  if (cut === 0) {
    return full.buffer;
  }
  return full.slice(0, full.byteLength - cut).buffer;
}

/** The code and message of the refusal a drive raises, or a failure. */
function refusalOf(drive: () => unknown): { code: WaveformErrorCode; message: string } {
  try {
    drive();
  } catch (error) {
    if (error instanceof WaveformRecordError) {
      return { code: error.code, message: error.message };
    }
    throw error;
  }
  throw new Error("expected a WaveformRecordError refusal");
}

describe("WFM1 record parser, F-265 Scope items 2 and 3", () => {
  describe("valid records", () => {
    it("parses a hand-written channel-major vector and carries its metadata", () => {
      // Scope item 2: the body is f32 calibrated samples, channel-major,
      // each f32 little-endian. The bytes are the hand-derived IEEE 754
      // patterns of 1.5 (0x3FC00000), -1.5 (0xBFC00000), 0.25 (0x3E800000),
      // -0.25 (0xBE800000), 7 (0x40E00000) and -7 (0xC0E00000), in channel
      // order for three channels of two samples: all of channel 0, then
      // channel 1, then channel 2. C.10.9.1.7's sample-fastest DICOM
      // interleave ended at the native reader and is not the record's order.
      //
      // Wrong implementations this catches: a parser that carries the DICOM
      // interleave straight through reads 1.5, 0.25, 7, -1.5, -0.25, -7, a
      // big-endian word read turns 00 00 C0 3F into about 5.7e-39 instead
      // of 1.5, and a channel reorder or a dropped metadata field fails the
      // literal header assertions.
      const header: FixtureHeader = {
        ...baseHeader(),
        samples: 2,
        channels: [
          { label: "II", unit: "uV", timeOffsetSeconds: 0, status: null },
          { label: "V1", unit: "uV", timeOffsetSeconds: 0.025, status: "UNCALIBRATED" },
          { label: "III", unit: "uV", timeOffsetSeconds: 0, status: null },
        ],
      };
      const rawBody = new Uint8Array([
        0x00, 0x00, 0xc0, 0x3f, // channel 0 sample 0, 1.5
        0x00, 0x00, 0xc0, 0xbf, // channel 0 sample 1, -1.5
        0x00, 0x00, 0x80, 0x3e, // channel 1 sample 0, 0.25
        0x00, 0x00, 0x80, 0xbe, // channel 1 sample 1, -0.25
        0x00, 0x00, 0xe0, 0x40, // channel 2 sample 0, 7
        0x00, 0x00, 0xe0, 0xc0, // channel 2 sample 1, -7
      ]);
      const record = buildRecord({ header, rawBody });
      const parsed = parseWaveformRecord(record);
      expect(parsed.samples).toEqual(new Float32Array([1.5, -1.5, 0.25, -0.25, 7, -7]));
      expect(parsed.header).toEqual({
        samplingFrequency: 500,
        samples: 2,
        multiplexGroupLabel: "ECG",
        sampleInterpretation: "SS",
        bitsAllocated: 16,
        displayScaleMmPerS: null,
        paddingValue: null,
        channels: [
          { label: "II", unit: "uV", timeOffsetSeconds: 0, status: null },
          { label: "V1", unit: "uV", timeOffsetSeconds: 0.025, status: "UNCALIBRATED" },
          { label: "III", unit: "uV", timeOffsetSeconds: 0, status: null },
        ],
      });
    });

    it("returns the sample array as a view over the record buffer, not a copy", () => {
      // Scope item 3's bounded memory accounting: one zero-copy view at the
      // aligned body offset, no second full sample copy. Wrong
      // implementation: a parser that copies the samples into a fresh
      // buffer for convenience and lies about the record's memory footprint.
      const header = baseHeader();
      const record = buildRecord({ header, samples: [1.5, -1.5, 0.25, -0.25] });
      const parsed = parseWaveformRecord(record);
      expect(parsed.samples.buffer).toBe(record);
      expect(parsed.samples.byteOffset).toBe(8 + jsonRegion(header).length);
      expect(parsed.samples.length).toBe(4);
    });

    it("carries parseCount when present and never invents one when absent", () => {
      // Scope item 2: parseCount rides only a record the decode build
      // wrote, and the parser treats it as optional with no invented 1.
      // Wrong implementation: defaulting parseCount to 1 for a local route
      // record, which would fabricate a bounded-parse history.
      const absent = parseWaveformRecord(buildRecord({ header: baseHeader(), samples: [0, 0, 0, 0] }));
      expect("parseCount" in absent.header).toBe(false);
      const staged: FixtureHeader = { ...baseHeader(), parseCount: 3 };
      const stagedParsed = parseWaveformRecord(buildRecord({ header: staged, samples: [0, 0, 0, 0] }));
      expect(stagedParsed.header.parseCount).toBe(3);
    });

    it("carries the largest u32 parseCount and refuses out-of-u32 values", () => {
      // F-265 Scope item 2 gives parseCount the meaning of F-202's record
      // field at offset 68, which is explicitly u32, so a present value is
      // a positive u32 at most 4294967295. The three refusals below are
      // spelled as RAW JSON number literals: JSON.stringify would round
      // 9007199254740993 to 9007199254740992 before the record is built,
      // and the rounded double is exactly what a Number.isInteger check
      // alone would carry as parse provenance. 1e100 and 4294967296 are
      // integral doubles the integer check also passes, so the u32 bound
      // is the only thing that refuses them.
      const largest: FixtureHeader = { ...baseHeader(), parseCount: 4_294_967_295 };
      const parsed = parseWaveformRecord(buildRecord({ header: largest, samples: [0, 0, 0, 0] }));
      expect(parsed.header.parseCount).toBe(4_294_967_295);

      for (const raw of ["4294967296", "9007199254740993", "1e100"]) {
        const json = JSON.stringify({ ...baseHeader(), parseCount: 1 }).replace(
          '"parseCount":1',
          `"parseCount":${raw}`,
        );
        expect(json.includes(`"parseCount":${raw}`)).toBe(true);
        const refusal = refusalOf(() =>
          parseWaveformRecord(buildRecord({ header: json, samples: [0, 0, 0, 0] })),
        );
        expect(refusal.code).toBe("waveform-record");
      }
    });

    it("accepts every header padding residue", () => {
      // Scope item 2: the header JSON is padded with spaces to a multiple
      // of 4, so a producer writes 0 to 3 pad bytes. The four records below
      // have unpadded JSON byte lengths of every residue mod 4.
      // Wrong implementation: a parser that requires the header to end
      // exactly at the closing brace and refuses padded records, or one
      // that counts the pad bytes as header content.
      const residues = new Set<number>();
      for (const suffix of ["", "a", "aa", "aaa"]) {
        const header = { ...baseHeader(), multiplexGroupLabel: `ECG${suffix}` };
        residues.add(new TextEncoder().encode(JSON.stringify(header)).length % 4);
        const parsed = parseWaveformRecord(buildRecord({ header, samples: [0, 0, 0, 0] }));
        expect(parsed.header.multiplexGroupLabel).toBe(`ECG${suffix}`);
      }
      expect(residues).toEqual(new Set([0, 1, 2, 3]));
    });

    it("accepts a header region of exactly 65536 bytes and refuses 65540", () => {
      // Scope item 2: the header is at most 65536 bytes. The exact maximum
      // is inside the bound.
      // Wrong implementation: an off-by-one bound that refuses the exact
      // maximum or accepts one past it.
      const atBound = parseWaveformRecord(
        buildRecord({ header: baseHeader(), samples: [0, 0, 0, 0], regionLength: 65_536 }),
      );
      expect(atBound.header.samples).toBe(2);
      expect(refusalOf(() =>
        parseWaveformRecord(
          buildRecord({ header: baseHeader(), samples: [0, 0, 0, 0], regionLength: 65_540 }),
        ),
      ).code).toBe("waveform-record");
    });

    it("decodes strict UTF-8 labels, accepting multibyte labels", () => {
      // The fixture pads by UTF-8 BYTE length: the label below is one
      // UTF-16 code unit and two UTF-8 bytes, so a padding computation over
      // string length would misalign the body offset the record declares.
      // Wrong implementation: latin1 decoding, a lossy decoder that
      // substitutes U+FFFD and parses anyway, or a byte and character
      // length mixup in the header region.
      const header = withChannel(baseHeader(), 0, { label: "µ" });
      const parsed = parseWaveformRecord(buildRecord({ header, samples: [0, 0, 0, 0] }));
      expect(parsed.header.channels[0]?.label).toBe("µ");
      expect(parsed.header.channels[1]?.label).toBe("V1");
    });
  });

  describe("framing refusals", () => {
    it("refuses a record shorter than the eight byte prefix", () => {
      // Wrong implementation: reading the header length out of a short
      // prefix and failing far from the cause.
      const short = new Uint8Array([0x57, 0x46, 0x4d, 0x31, 0x10, 0x00, 0x00]);
      expect(refusalOf(() => parseWaveformRecord(short.buffer)).code).toBe("waveform-record");
    });

    it("refuses a wrong or wrong-endian magic", () => {
      // 0x314D4657 little-endian puts 57 46 4D 31 on the wire. A producer
      // that wrote the u32 big-endian would put 31 4D 46 57, "1MFW".
      // Wrong implementation: accepting either byte order of the magic.
      const reversed = buildRecord({
        header: baseHeader(),
        samples: [0, 0, 0, 0],
        magic: new Uint8Array([0x31, 0x4d, 0x46, 0x57]),
      });
      expect(refusalOf(() => parseWaveformRecord(reversed)).code).toBe("waveform-record");
    });

    it("refuses a header length that overruns the record", () => {
      // Wrong implementation: decoding a header region that runs past the
      // buffer and reading memory that is not the record's.
      const overrun = buildRecord({
        header: baseHeader(),
        samples: [0, 0, 0, 0],
        regionLength: 16,
        declaredHeaderLength: 1000,
      });
      expect(refusalOf(() => parseWaveformRecord(overrun)).code).toBe("waveform-record");
    });

    it("refuses an unaligned body offset", () => {
      // The record declares header_length one past a multiple of 4, so
      // 8 + header_length is misaligned. Wrong implementation: building the
      // sample view at an unaligned offset, where a RangeError surfaces far
      // from the cause instead of a coded refusal.
      const padded = jsonRegion(baseHeader()).length;
      const unaligned = buildRecord({
        header: baseHeader(),
        samples: [0, 0, 0, 0],
        declaredHeaderLength: padded + 1,
      });
      expect(refusalOf(() => parseWaveformRecord(unaligned)).code).toBe("waveform-record");
    });

    it("refuses a truncated body", () => {
      // Wrong implementation: cornerstone's Math.min silent truncation, or
      // a zero-filled tail read as samples.
      const truncated = buildRecord({
        header: baseHeader(),
        samples: [1.5, -1.5, 0.25, -0.25],
        truncateBody: 4,
      });
      expect(refusalOf(() => parseWaveformRecord(truncated)).code).toBe("waveform-record");
    });

    it("refuses extra body bytes", () => {
      // Wrong implementation: extras read as extra samples, or silently
      // trimmed so lengths look exact.
      const extra = buildRecord({ header: baseHeader(), samples: [0, 0, 0, 0], extraBody: 4 });
      expect(refusalOf(() => parseWaveformRecord(extra)).code).toBe("waveform-record");
    });
  });

  describe("header schema refusals", () => {
    it("refuses header bytes that are not valid UTF-8 inside a label value", () => {
      // The corruption lands inside a channel label STRING VALUE, one byte
      // changed to 0xff. The JSON keys, punctuation, lengths and schema are
      // untouched, so a lossy decoder substitutes U+FFFD, parses the header
      // and passes every schema check. The assertion below proves exactly
      // that: the lossy decode of these bytes is schema-valid JSON. Only a
      // fatal decoder can refuse this record, so the refusal distinguishes
      // strict UTF-8 handling from lossy substitution. Wrong
      // implementation: a lossy TextDecoder that parses anyway, or a
      // corruption placed inside a key name, where a lossy decoder can fail
      // the schema checks for the wrong reason and the test proves nothing
      // about decoder strictness.
      const good = jsonRegion(baseHeader());
      const broken = new Uint8Array(good);
      const prefix = new TextEncoder().encode('"label":"');
      // The prefix is ASCII, so the byte offset equals the character offset
      // in the JSON text. The first occurrence is channel 0's label.
      let at = -1;
      for (let index = 0; index + prefix.length < broken.length; index += 1) {
        let matched = true;
        for (let offset = 0; offset < prefix.length; offset += 1) {
          if (broken[index + offset] !== prefix[offset]) {
            matched = false;
            break;
          }
        }
        if (matched) {
          at = index + prefix.length;
          break;
        }
      }
      expect(at).toBeGreaterThanOrEqual(0);
      broken[at] = 0xff;

      // The discriminator: the same bytes decoded lossily still parse as
      // one schema-shaped object, so the fatal refusal below cannot be
      // explained by JSON structure or schema damage.
      const lossy = JSON.parse(new TextDecoder().decode(broken)) as Record<string, unknown>;
      expect(Object.keys(lossy)).toEqual(
        Object.keys(JSON.parse(new TextDecoder().decode(good)) as Record<string, unknown>),
      );

      const record = buildRecord({
        header: "",
        rawRegion: broken,
        samples: [0, 0, 0, 0],
      });
      expect(refusalOf(() => parseWaveformRecord(record)).code).toBe("waveform-record");
    });

    it("refuses header bytes that are not valid JSON", () => {
      const truncated = buildRecord({
        header: '{"samplingFrequency":500,"samples":2',
        samples: [0, 0],
      });
      expect(refusalOf(() => parseWaveformRecord(truncated)).code).toBe("waveform-record");
    });

    it("refuses a header that is an array or null", () => {
      // Scope item 2: the header is ONE object. Wrong implementation: a
      // parser that accepts an array and reads fields off element zero.
      const array = buildRecord({ header: "[1,2,3]", samples: [] });
      expect(refusalOf(() => parseWaveformRecord(array)).code).toBe("waveform-record");
      const nothing = buildRecord({ header: "null", samples: [] });
      expect(refusalOf(() => parseWaveformRecord(nothing)).code).toBe("waveform-record");
    });

    it("refuses a header that is not exactly the Scope 2 schema", () => {
      // Wrong implementation: a tolerant schema with guessed defaults, the
      // pydicom `ch.get("ChannelBaseline", 0.0)` pattern carried into the
      // record path, or unknown fields accepted and silently dropped.
      const unknownTopLevel: FixtureHeader = { ...baseHeader(), sweepSpeed: 25 };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: unknownTopLevel, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-record");

      // Rest destructuring drops the required key outright; the extracted
      // sibling is voided, which is a use, so the unused-var lint holds.
      const { bitsAllocated, ...missing } = baseHeader();
      void bitsAllocated;
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: missing, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-record");

      const emptyChannels: FixtureHeader = { ...baseHeader(), channels: [] };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: emptyChannels, samples: [] })),
      ).code).toBe("waveform-record");

      const channelNotObject: FixtureHeader = { ...baseHeader(), channels: ["II" as unknown as FixtureChannel] };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: channelNotObject, samples: [] })),
      ).code).toBe("waveform-record");

      const unknownChannelKey: FixtureHeader = {
        ...baseHeader(),
        channels: [
          { label: "II", unit: "uV", timeOffsetSeconds: 0, status: null, position: 1 } as unknown as FixtureChannel,
        ],
      };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: unknownChannelKey, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-record");

      const badStatus = withChannel(baseHeader(), 0, { status: 5 as unknown as string });
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: badStatus, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-record");

      const badOffsetType = withChannel(baseHeader(), 1, { timeOffsetSeconds: "0.025" as unknown as number });
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: badOffsetType, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-record");

      const malformedPadding: FixtureHeader = { ...baseHeader(), paddingValue: 65_536 };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: malformedPadding, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-record");

      const malformedScale: FixtureHeader = { ...baseHeader(), displayScaleMmPerS: "25" as unknown as number };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: malformedScale, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-record");

      const malformedParseCount: FixtureHeader = { ...baseHeader(), parseCount: 0 };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: malformedParseCount, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-record");
    });

    it("refuses wrong scalar types without coercion", () => {
      // A wrong TYPE is a record schema failure. A present number that is
      // unusable is a time axis or calibration failure, classified in the
      // time axis group below. Wrong implementation: Number() coercion,
      // cornerstone's guessed 1 Hz default, or an 8-bit form accepted.
      const stringFrequency: FixtureHeader = { ...baseHeader(), samplingFrequency: "500" as unknown as number };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: stringFrequency, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-record");

      const stringSamples: FixtureHeader = { ...baseHeader(), samples: "2" as unknown as number };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: stringSamples, samples: [] })),
      ).code).toBe("waveform-record");

      const fractionalSamples: FixtureHeader = { ...baseHeader(), samples: 2.5 };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: fractionalSamples, samples: [] })),
      ).code).toBe("waveform-record");

      const numericGroup: FixtureHeader = { ...baseHeader(), multiplexGroupLabel: 7 as unknown as string };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: numericGroup, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-record");

      const lowercaseForm: FixtureHeader = { ...baseHeader(), sampleInterpretation: "ss" };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: lowercaseForm, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-record");

      const eightBit: FixtureHeader = { ...baseHeader(), bitsAllocated: 8 };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: eightBit, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-record");
    });

    it("refuses over-bound per-channel and total sample counts before the body", () => {
      // Wrong implementation: an unchecked multiply that wraps, the image
      // MAX_PIXELS reused as the waveform bound, or a bound read as
      // exclusive. Only the two over-bound cases live here; the absent and
      // zero sample counts and the missing channel list are separate
      // refusals with their own test below.
      const overPerChannel: FixtureHeader = {
        ...baseHeader(),
        samples: WAVEFORM_MAX_SAMPLES + 1,
        channels: [{ label: "II", unit: "", timeOffsetSeconds: 0, status: null }],
      };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: overPerChannel, samples: [] })),
      ).code).toBe("waveform-record");

      // 3 x 1_398_102 = 4_194_306 by hand, two past the 4_194_304 bound,
      // with each factor individually inside it.
      const overTotal: FixtureHeader = {
        ...baseHeader(),
        samples: 1_398_102,
        channels: [
          { label: "II", unit: "", timeOffsetSeconds: 0, status: null },
          { label: "V1", unit: "", timeOffsetSeconds: 0, status: null },
          { label: "III", unit: "", timeOffsetSeconds: 0, status: null },
        ],
      };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: overTotal, samples: [] })),
      ).code).toBe("waveform-record");
    });

    it("refuses missing samples, zero samples and a missing channel list", () => {
      // Scope item 1: the sample count and the channel list are required,
      // the count must be a positive integer and the channel list must be
      // nonempty. Wrong implementation: a guessed default count, an empty
      // channel list accepted with a zero-sized signal, or these schema
      // refusals surfacing later as a duration or body byte count failure
      // with a different code, which would misroute the shell's handling.
      // Rest destructuring drops the required key outright; the extracted
      // sibling is voided, which is a use, so the unused-var lint holds.
      const { samples: droppedSamples, ...absentSamples } = baseHeader();
      void droppedSamples;
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: absentSamples, samples: [] })),
      ).code).toBe("waveform-record");

      const zeroSamples: FixtureHeader = { ...baseHeader(), samples: 0 };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: zeroSamples, samples: [] })),
      ).code).toBe("waveform-record");

      const { channels: droppedChannels, ...absentChannels } = baseHeader();
      void droppedChannels;
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: absentChannels, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-record");
    });

    it("accepts a total of exactly the bound", () => {
      // The bound is inclusive: 4_194_304 samples in one channel parse, and
      // the body is the full 16 MiB the count demands.
      const atBound: FixtureHeader = {
        ...baseHeader(),
        samples: WAVEFORM_MAX_SAMPLES,
        channels: [{ label: "II", unit: "", timeOffsetSeconds: 0, status: null }],
      };
      const parsed = parseWaveformRecord(buildRecord({ header: atBound }));
      expect(parsed.samples.length).toBe(WAVEFORM_MAX_SAMPLES);
      expect(parsed.samples[0]).toBe(0);
    });
  });

  describe("time axis refusals, Scope item 1", () => {
    it("refuses an unusable sampling frequency under waveform-frequency", () => {
      // A present number that is not finite positive. JSON has no Infinity
      // literal, but 1e999 parses to Infinity, which is how a record can
      // carry one. Wrong implementation: a guessed 1 Hz default, or zero
      // frequency accepted and divided by later.
      const zero: FixtureHeader = { ...baseHeader(), samplingFrequency: 0 };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: zero, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-frequency");

      const negative: FixtureHeader = { ...baseHeader(), samplingFrequency: -5 };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: negative, samples: [0, 0, 0, 0] })),
      ).code).toBe("waveform-frequency");

      const infinite = buildRecord({
        header:
          '{"samplingFrequency":1e999,"samples":2,"multiplexGroupLabel":"ECG","sampleInterpretation":"SS","bitsAllocated":16,"displayScaleMmPerS":null,"paddingValue":null,"channels":[{"label":"II","unit":"uV","timeOffsetSeconds":0,"status":null}]}',
        samples: [0, 0],
      });
      expect(refusalOf(() => parseWaveformRecord(infinite)).code).toBe("waveform-frequency");
    });

    it("refuses a non-representable sample interval under waveform-frequency", () => {
      // 1 / 5e-324 overflows to Infinity, so the reciprocal interval is not
      // a finite positive number, per Scope item 1's interval rule.
      // Wrong implementation: dividing samples by the frequency first and
      // never checking the interval the draw and readout step by.
      const subnormal: FixtureHeader = {
        ...baseHeader(),
        samplingFrequency: 5e-324,
        channels: [{ label: "II", unit: "", timeOffsetSeconds: 0, status: null }],
      };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: subnormal, samples: [0, 0] })),
      ).code).toBe("waveform-frequency");
    });

    it("refuses a duration that overflows under waveform-frequency", () => {
      // fs 1e-305 is representable and its reciprocal 1e305 is finite, but
      // 1_000_000 / 1e-305 = 1e311, past the largest finite double
      // 1.7976931348623157e308. The offending input is the fs and sample
      // count pair, so the code is waveform-frequency.
      // Wrong implementation: a duration check skipped because each factor
      // looked bounded.
      const longRecord: FixtureHeader = {
        ...baseHeader(),
        samplingFrequency: 1e-305,
        samples: 1_000_000,
        channels: [{ label: "II", unit: "", timeOffsetSeconds: 0, status: null }],
      };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: longRecord })),
      ).code).toBe("waveform-frequency");
    });

    it("refuses a non-finite channel offset under waveform-skew", () => {
      // 1e999 in the offset parses to Infinity, the non-finite header time
      // the plan plants. Wrong implementation: a NaN or Infinity offset
      // accepted and drawn at a broken x.
      const infiniteOffset = buildRecord({
        header:
          '{"samplingFrequency":500,"samples":2,"multiplexGroupLabel":"ECG","sampleInterpretation":"SS","bitsAllocated":16,"displayScaleMmPerS":null,"paddingValue":null,"channels":[{"label":"II","unit":"uV","timeOffsetSeconds":1e999,"status":null}]}',
        samples: [0, 0],
      });
      expect(refusalOf(() => parseWaveformRecord(infiniteOffset)).code).toBe("waveform-skew");
    });

    it("refuses an overflowing final sample time under waveform-skew", () => {
      // Hand computed, all inputs finite: fs 1e-305, samples 1000, offset
      // 8e307. The interval is 1e305 and the duration is 1000 / 1e-305 =
      // 1e308, both finite. The final sample time is 8e307 + 999 / 1e-305
      // = 8e307 + 9.99e307 = 1.799e308, past the largest finite double
      // 1.7976931348623157e308, so the sum is Infinity. The body is
      // complete, so the offset is the record's only defect.
      // Wrong implementation: a final sample time never computed, or
      // computed only for the first channel.
      const overflow: FixtureHeader = {
        ...baseHeader(),
        samplingFrequency: 1e-305,
        samples: 1000,
        channels: [{ label: "II", unit: "", timeOffsetSeconds: 8e307, status: null }],
      };
      expect(refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: overflow })),
      ).code).toBe("waveform-skew");
    });
  });

  describe("sample finiteness, Scope item 1", () => {
    it("refuses a non-padding Infinity sample under waveform-calibration", () => {
      // The reader's calibration rule: every non-padding result must be
      // finite, and padding maps to NaN only, so Infinity refuses even with
      // padding evidence present. 0x7F800000 little-endian is
      // 00 00 80 7F, Infinity, and 0xFF800000 is 00 00 80 FF.
      // Wrong implementation: a parser that carries Infinity into the draw,
      // or one that treats padding evidence as licensing every non-finite.
      const withEvidence: FixtureHeader = { ...baseHeader(), paddingValue: 32_768 };
      const infinite = buildRecord({
        header: withEvidence,
        rawBody: new Uint8Array([
          0x00, 0x00, 0x80, 0x7f, // Infinity
          0x00, 0x00, 0x80, 0xff, // -Infinity
          0x00, 0x00, 0x00, 0x00, // 0
          0x00, 0x00, 0x00, 0x00, // 0
        ]),
      });
      expect(refusalOf(() => parseWaveformRecord(infinite)).code).toBe("waveform-calibration");
    });

    it("refuses NaN without padding evidence and accepts NaN padding, then a valid retry", () => {
      // C.10.9.1.6 reserves NaN for padding, and the header's raw
      // paddingValue is the record's only evidence that padding exists.
      // 0x7FC00000 little-endian is 00 00 C0 7F, NaN.
      // Wrong implementations: a parser that accepts NaN as ordinary data,
      // one that refuses a record with padding evidence, and one whose
      // state stays poisoned after a refusal so a later valid record
      // cannot parse.
      const noEvidence = buildRecord({
        header: baseHeader(),
        rawBody: new Uint8Array([
          0x00, 0x00, 0xc0, 0x3f, // 1.5
          0x00, 0x00, 0xc0, 0x7f, // NaN
          0x00, 0x00, 0x00, 0x00, // 0
          0x00, 0x00, 0x00, 0x00, // 0
        ]),
      });
      expect(refusalOf(() => parseWaveformRecord(noEvidence)).code).toBe("waveform-calibration");

      const padding: FixtureHeader = { ...baseHeader(), paddingValue: 32_768 };
      const padded = buildRecord({
        header: padding,
        rawBody: new Uint8Array([
          0x00, 0x00, 0xc0, 0x3f, // 1.5
          0x00, 0x00, 0xc0, 0x7f, // NaN, the padding sample
          0x00, 0x00, 0x00, 0x00, // 0
          0x00, 0x00, 0x00, 0x00, // 0
        ]),
      });
      const parsed = parseWaveformRecord(padded);
      expect(parsed.samples[0]).toBe(1.5);
      expect(Number.isNaN(parsed.samples[1] as number)).toBe(true);
      expect(parsed.header.paddingValue).toBe(32_768);

      const retry = parseWaveformRecord(buildRecord({ header: baseHeader(), samples: [1.5, -1.5, 0.25, -0.25] }));
      expect(retry.samples).toEqual(new Float32Array([1.5, -1.5, 0.25, -0.25]));
    });
  });

  describe("refusal hygiene", () => {
    it("never places raw header, label or sample data in a refusal message", () => {
      // The messages are structural sentences. Wrong implementation: an
      // error that embeds the raw header text, a label or a sample value,
      // which would make a surfaced refusal a side channel for record
      // contents.
      const marked: FixtureHeader = {
        ...baseHeader(),
        multiplexGroupLabel: "SECRET-GROUP-LABEL",
      };
      const markedLabel = withChannel(marked, 0, { label: "SECRET-II-LABEL" });
      const badFrequency: FixtureHeader = { ...markedLabel, samplingFrequency: 0 };
      const frequencyRefusal = refusalOf(() =>
        parseWaveformRecord(buildRecord({ header: badFrequency, samples: [0, 0, 0, 0] })),
      );
      expect(frequencyRefusal.message.includes("SECRET")).toBe(false);

      const truncated = buildRecord({
        header: markedLabel,
        samples: [0, 0, 0, 0],
        truncateBody: 4,
      });
      const truncatedRefusal = refusalOf(() => parseWaveformRecord(truncated));
      expect(truncatedRefusal.message.includes("SECRET")).toBe(false);
      expect(truncatedRefusal.message.includes("0.025")).toBe(false);
    });
  });

  describe("shared drawing helpers, F-265 Scope item 3 helpers slice", () => {
    // The golds below are hand-derived from AC18, AC29 and item 8 before the
    // helper bodies exist. The helpers receive an already normalised group
    // unit and range, the caller's group fit owns the `Math.max(1, range)`
    // floor and the flat-union `[-1, 1]` fallback, so no test here derives a
    // group or a range from a header.

    describe("columnExtremes, AC18 decimation", () => {
      it("keeps a spike inside one device column under the half-open range", () => {
        // 1000 samples over 100 columns makes column 3 the samples 30 to 39,
        // encoded half-open as [30, 40). A minimum of -9 sits at index 35
        // and a maximum of 4 at index 38, so the tuple is [35, 38].
        // Wrong implementations: a stride-10 subsample that visits neither
        // neighbour, a closed range whose end also visits index 40, a tuple
        // in ascending visit order instead of [minimumIndex, maximumIndex],
        // or a fabricated index for a column with no finite sample.
        const values = new Float32Array(1000);
        values[29] = 1000; // before the column, never enters
        values[35] = -9;
        values[38] = 4;
        values[40] = -1000; // the excluded end, proves half-open
        expect(columnExtremes(values, 30, 40)).toEqual([35, 38]);
      });

      it("returns extrema identities when the maximum precedes the minimum", () => {
        // [1, 4) over [0, 7, 2, -9, 1] visits 7, 2, -9. The minimum -9 is at
        // index 3, the maximum 7 at index 1, so the identity tuple is [3, 1]
        // while the later draw still visits the two indexes in ascending
        // sample order.
        expect(columnExtremes(new Float32Array([0, 7, 2, -9, 1]), 1, 4)).toEqual([3, 1]);
      });

      it("scans finite samples only and reports no index for an all-NaN column", () => {
        // NaN is C.10.9.1.6 padding. A column holding only padding has no
        // sample to stroke, so the sentinel [-1, -1] tells the draw to visit
        // nothing and to bridge no gap. Finite samples on either side of a
        // NaN stay the extrema identities.
        expect(columnExtremes(new Float32Array([NaN, NaN, NaN]), 0, 3)).toEqual([-1, -1]);
        expect(columnExtremes(new Float32Array([NaN, 5, NaN, -3]), 0, 4)).toEqual([3, 1]);
      });

      it("returns one sample as both extrema and keeps the earliest index on ties", () => {
        expect(columnExtremes(new Float32Array([3, -4, 7]), 1, 2)).toEqual([1, 1]);
        expect(columnExtremes(new Float32Array([2, 2, 2]), 0, 3)).toEqual([0, 0]);
      });
    });

    describe("paperGridPx, item 8 and AC29", () => {
      it("fits a 1000 uV union at 150 px to 12 px minors and 60 px majors", () => {
        // pxPerUnit = 150 / (1000 * 1.25) = 0.12 px per uV. The voltage paper
        // rule is 100 uV minors and 500 uV majors, so 12 and 60 px. Every
        // lane in the group receives this same call and spacing.
        expect(paperGridPx(150, 1000, "uV", 1)).toEqual({ minorPx: 12, majorPx: 60 });
      });

      it("scales the voltage paper spacing with amplitudeScale 2", () => {
        // The view's amplitudeScale multiplies the effective pixels per unit:
        // 0.24 px per uV, so 24 and 120 px.
        expect(paperGridPx(150, 1000, "uV", 2)).toEqual({ minorPx: 24, majorPx: 120 });
      });

      it("skips subfloor voltage minors and tests majors on their own floor", () => {
        // 0.06 px per uV: the 100 uV minor is 6 px, below the 8 device px
        // floor, while the 500 uV major is 30 px and still draws.
        expect(paperGridPx(150, 2000, "uV", 1)).toEqual({ minorPx: null, majorPx: 30 });
        // 0.015 px per uV: 1.5 px minors and 7.5 px majors are both below
        // the floor, so the lane draws no horizontal grid at all.
        expect(paperGridPx(150, 8000, "uV", 1)).toEqual({ minorPx: null, majorPx: null });
      });

      it("applies the adaptive 100-unit doubling rule to a nonvoltage group", () => {
        // mm[Hg]: 150 / (200 * 1.25) = 0.6 px per unit. The starting 100-unit
        // step is already 60 px, so the minor is 60 px and the major 300 px.
        expect(paperGridPx(150, 200, "mm[Hg]", 1)).toEqual({ minorPx: 60, majorPx: 300 });
      });

      it("keeps an adaptive minor that lands exactly on the 8 px floor", () => {
        // The uncalibrated group in raw units: 150 / (6000 * 1.25) = 0.02 px
        // per raw unit. The 100 and 200 unit steps are 2 and 4 px, 400 units
        // is exactly 8 px and stays visible, the major 40 px.
        expect(paperGridPx(150, 6000, "", 1)).toEqual({ minorPx: 8, majorPx: 40 });
      });

      it("doubles the adaptive step until the minor clears the floor", () => {
        // 150 / (30720 * 1.25) = 0.00390625 px per unit exactly. The ladder
        // 100, 200, 400, 800, 1600, 3200 units gives 0.390625 through 6.25 px,
        // and 3200 units is 12.5 px, so the minor is 12.5 and the major 62.5.
        expect(paperGridPx(150, 30720, "", 1)).toEqual({ minorPx: 12.5, majorPx: 62.5 });
      });
    });

    describe("timeGridPx, item 8 and AC16", () => {
      it("draws 0.2 s majors at 600 px over 10 s and skips the subfloor minors", () => {
        // 60 px per second: the 0.04 s minor is 2.4 px, below the 8 px floor,
        // the 0.2 s major is 12 px.
        expect(timeGridPx(600, 10)).toEqual({ minorPx: null, majorPx: 12 });
        // After a zoom to 5 s the same width gives 120 px per second: the
        // minor is 4.8 px, still below the floor, the major 24 px.
        expect(timeGridPx(600, 5)).toEqual({ minorPx: null, majorPx: 24 });
      });

      it("draws both time spacings when both clear the floor", () => {
        // 600 px over 1 s is 600 px per second: 24 px minors, 120 px majors.
        expect(timeGridPx(600, 1)).toEqual({ minorPx: 24, majorPx: 120 });
      });

      it("draws no time grid when both spacings fall under the floor", () => {
        // 600 px over 100 s is 6 px per second: 0.24 and 1.2 px, so no grid.
        // The major is compared against the floor without asserting its
        // inexact double value.
        const grid = timeGridPx(600, 100);
        expect(grid.minorPx).toBeNull();
        expect(grid.majorPx).toBeNull();
        expect(grid.majorPx === null || grid.majorPx < 8).toBe(true);
      });
    });

    describe("defaultWaveformView, Scope item 3, D3 and N8", () => {
      const header: WaveformHeader = {
        samplingFrequency: 500,
        samples: 415,
        multiplexGroupLabel: "synthetic",
        sampleInterpretation: "SS",
        bitsAllocated: 16,
        displayScaleMmPerS: null,
        paddingValue: null,
        channels: [
          { label: "synthetic A", unit: "uV", timeOffsetSeconds: 0, status: null },
          { label: "synthetic B", unit: "mV", timeOffsetSeconds: 0.025, status: null },
        ],
      };

      it("fits the whole recording including the latest lane's offset", () => {
        // timeStart is the minimum offset 0 and timeSpan is
        // 0.025 + 415/500 - 0 = 0.855 s. The neutral view is amplitudeScale 1,
        // amplitudeOffset 0 and every channel visible.
        // Wrong implementations: a span of samples/fs that drops the 0.025 s
        // late lane tail, a nonzero amplitudeOffset, or a partially visible
        // default channel list.
        const view = defaultWaveformView(header);
        expect(view.timeStart).toBe(0);
        expect(view.timeSpan).toBeCloseTo(0.855, 12);
        expect(view.amplitudeScale).toBe(1);
        expect(view.amplitudeOffset).toBe(0);
        expect(view.visible).toEqual([true, true]);
      });

      it("fits an earliest negative offset and a latest positive offset", () => {
        // timeStart -0.25 and timeSpan 0.025 + 0.83 - (-0.25) = 1.105 s.
        const shifted: WaveformHeader = {
          ...header,
          channels: [
            { label: "synthetic A", unit: "uV", timeOffsetSeconds: -0.25, status: null },
            { label: "synthetic B", unit: "mV", timeOffsetSeconds: 0.025, status: null },
          ],
        };
        const view = defaultWaveformView(shifted);
        expect(view.timeStart).toBe(-0.25);
        expect(view.timeSpan).toBeCloseTo(1.105, 12);
      });

      it("carries displayScaleMmPerS without shortening the full-duration default", () => {
        // D3: the display scale is carried in the header and never applied by
        // the default fit.
        const view = defaultWaveformView({ ...header, displayScaleMmPerS: 25 });
        expect(view.timeSpan).toBeCloseTo(0.855, 12);
      });

      it("is the neutral state for a single offset channel", () => {
        const single: WaveformHeader = {
          ...header,
          samples: 500,
          channels: [{ label: "II", unit: "uV", timeOffsetSeconds: 0.5, status: null }],
        };
        const view = defaultWaveformView(single);
        // One lane offset 0.5 s holding one second of data: 0.5 + 1 - 0.5.
        expect(view.timeStart).toBe(0.5);
        expect(view.timeSpan).toBe(1);
        expect(view.visible).toEqual([true]);
      });

      it("keeps the full one second span at an exact 2^53 offset, parsed from the wire", () => {
        // Finite-boundary control, hand-derived from binary64: with fs 1 and
        // one sample the recording duration is exactly 1 s and the only
        // offset is exactly 2^53. Addition-first arithmetic computes
        // 2^53 + 1, which rounds back to 2^53 under ties-to-even and
        // cancels to span 0, so the span must be formed as the stable
        // difference (latest - earliest) plus the duration. The offset is a
        // JSON integer exactly representable as a double, so the parser
        // accepts the record and the expected 1 needs no tolerance.
        // Wrong implementations: addition-first span arithmetic returning 0,
        // or a fabricated shortened window instead of the full fit.
        const at2p53: FixtureHeader = {
          ...baseHeader(),
          samplingFrequency: 1,
          samples: 1,
          channels: [
            { label: "II", unit: "uV", timeOffsetSeconds: 9_007_199_254_740_992, status: null },
          ],
        };
        const parsed = parseWaveformRecord(buildRecord({ header: at2p53, samples: [0.5] }));
        expect(parsed.header.channels[0]?.timeOffsetSeconds).toBe(9_007_199_254_740_992);
        const view = defaultWaveformView(parsed.header);
        expect(view.timeStart).toBe(9_007_199_254_740_992);
        expect(view.timeSpan).toBe(1);
      });

      it("refuses an unusable aggregate span from individually finite offsets, then retries", () => {
        // Offsets -1e308 and 1e308 are each finite and pass the parser's
        // per-channel final sample time check with one sample, but their
        // aggregate span 2e308 is past the largest finite double. The
        // default view refuses under waveform-skew, the classification by
        // offending offset input, with a structural message, instead of
        // returning a drawable view with an infinite span. A valid record
        // parses and fits normally after the refusal.
        // Wrong implementations: returning an Infinity span, refusing the
        // record at parse time instead of the default view, a fabricated
        // shorter window, or a poisoned state that fails the later retry.
        const wide: FixtureHeader = {
          ...baseHeader(),
          samplingFrequency: 1,
          samples: 1,
          channels: [
            { label: "II", unit: "uV", timeOffsetSeconds: -1e308, status: null },
            { label: "V1", unit: "uV", timeOffsetSeconds: 1e308, status: null },
          ],
        };
        const parsed = parseWaveformRecord(buildRecord({ header: wide, samples: [0.5, 0.5] }));
        expect(parsed.header.channels).toHaveLength(2);
        const refusal = refusalOf(() => defaultWaveformView(parsed.header));
        expect(refusal.code).toBe("waveform-skew");
        expect(refusal.message.includes("1e308")).toBe(false);
        const retry = parseWaveformRecord(buildRecord({ header: baseHeader(), samples: [1.5, -1.5, 0.25, -0.25] }));
        expect(retry.samples).toEqual(new Float32Array([1.5, -1.5, 0.25, -0.25]));
      });
    });

    describe("grid finite boundaries", () => {
      it("returns null voltage pitches when a finite zoom overflows the products", () => {
        // amplitudeScale 1e308 is finite and gives a finite pxPerUnit near
        // 1.2e307, but the fixed 100 uV and 500 uV pitch products overflow
        // past the largest finite double. Each pitch is tested on its own
        // and neither is representable, so the lane draws no horizontal
        // grid, the same documented disposition as the nonfinite-pxPerUnit
        // guard. Wrong implementations: passing Infinity minor or major to
        // the future canvas grid loops.
        expect(paperGridPx(150, 1000, "uV", 1e308)).toEqual({ minorPx: null, majorPx: null });
      });

      it("doubles the adaptive pixel pitch without overflowing a unit step", () => {
        // Hand-derived from binary64, no expected value read from the
        // helper: laneHeight 150 over range 1 gives pxPerUnit
        // 150 / 1.25 = 120, so the effective scale is 120 * Number.MIN_VALUE
        // = 120 * 2^-1074, exact. The starting 100-unit minor is
        // 12000 * 2^-1074, an exact subnormal. Doubling the PIXEL pitch,
        // never an abstract unit-step accumulator, reaches
        // 12000/2048 = 5.859375 px after 1063 doublings, still below the
        // 8 px floor, and 12000/1024 = 11.71875 px after 1064, the first
        // qualifying minor, with its fivefold major 58.59375 px. Both are
        // exact binary values, so the literal assertion needs no tolerance.
        // Wrong implementations: a unit-step ladder that reaches Infinity
        // before any pixel pitch can, an arbitrary iteration cap that
        // returns null instead of the valid grid, or a changed floor.
        expect(paperGridPx(150, 1, "", Number.MIN_VALUE)).toEqual({
          minorPx: 11.71875,
          majorPx: 58.59375,
        });
      });

      it("returns null when the adaptive starting pitch itself overflows", () => {
        // amplitudeScale 1e308 gives a finite positive pxPerUnit near
        // 1.2e307, but the starting 100-unit pixel product overflows past
        // the largest finite double before any doubling runs. Infinity is
        // not below the floor, so an unguarded loop would never run and the
        // minor would leak as Infinity. The documented no-line disposition
        // applies before the loop instead. Wrong implementations: returning
        // an Infinity minor, or a null that poisons the next call.
        expect(paperGridPx(150, 1000, "", 1e308)).toEqual({ minorPx: null, majorPx: null });
        // A valid call after the overflow case still returns the ordinary
        // 1000 uV voltage grid, so the refusal of one pitch is stateless.
        expect(paperGridPx(150, 1000, "uV", 1)).toEqual({ minorPx: 12, majorPx: 60 });
      });
    });

    describe("provided-output storage, the draw clarification prerequisite", () => {
      // The optional caller-owned output storage of the Coordinator draw
      // clarification. Every gold below is the coordinator's literal or an
      // existing helper gold, asserted twice per call, once by identity and
      // once by value, so a merge, a reconstruction or a missed reset fails.

      it("reuses one column tuple by identity and resets the sentinel into it", () => {
        // Samples [3, -9, 7] over the half-open interval [0, 3) has its
        // minimum at index 1 and its maximum at index 2, then the EMPTY
        // interval [1, 1) resets the SAME tuple to the [-1, -1] sentinel.
        // Identity and value prove the supplied tuple is written and
        // returned by reference on both paths. They do NOT prove the call
        // performs zero allocations: returning storage does not reject a
        // temporary constructed elsewhere in the body. The successful-draw
        // allocation discipline is a source-level rule reviewed by
        // inspection, never a heap claim these assertions establish.
        const out: [number, number] = [-5, -5];
        const samples = new Float32Array([3, -9, 7]);
        const first = columnExtremes(samples, 0, 3, out);
        expect(first).toBe(out);
        expect(first).toEqual([1, 2]);
        const second = columnExtremes(samples, 1, 1, out);
        expect(second).toBe(out);
        expect(second).toEqual([-1, -1]);
      });

      it("writes the all-NaN sentinel into provided column storage", () => {
        // A column holding only padding names no extremum, so the same
        // object that held real indexes is reset to the sentinel.
        const out: [number, number] = [7, 7];
        const result = columnExtremes(new Float32Array([NaN, NaN, NaN]), 0, 3, out);
        expect(result).toBe(out);
        expect(result).toEqual([-1, -1]);
      });

      it("reuses one grid object across a voltage result and a guard refusal", () => {
        // 150 px over the 1000 uV union is 0.12 px per uV, the 12 and 60 px
        // paper gold. Then laneHeight 0 gives pxPerUnit 0, the existing
        // guard, so the SAME object is reset to null and null and returned
        // by identity.
        const out = { minorPx: -1, majorPx: -1 };
        const first = paperGridPx(150, 1000, "uV", 1, out);
        expect(first).toBe(out);
        expect(first).toEqual({ minorPx: 12, majorPx: 60 });
        const second = paperGridPx(0, 1000, "uV", 1, out);
        expect(second).toBe(out);
        expect(second).toEqual({ minorPx: null, majorPx: null });
      });

      it("resets the voltage and adaptive overflow refusals into provided storage", () => {
        // The amplitudeScale 1e308 overflow keeps its null and null
        // disposition on both ladder arms, now written into an object that
        // held a valid grid, proving every refusal path writes storage.
        // Each arm is seeded with NON-NULL stale values immediately
        // before it runs: the first arm starts on the valid-grid object,
        // and the second arm is reseeded with 30 and 40 because the first
        // refusal already cleared the fields to null, so a broken second
        // arm that returned the object untouched would surface those
        // stale values instead of the nulls and fail.
        const out = { minorPx: 12, majorPx: 60 };
        const voltage = paperGridPx(150, 1000, "uV", 1e308, out);
        expect(voltage).toBe(out);
        expect(voltage).toEqual({ minorPx: null, majorPx: null });
        out.minorPx = 30;
        out.majorPx = 40;
        const adaptive = paperGridPx(150, 1000, "", 1e308, out);
        expect(adaptive).toBe(out);
        expect(adaptive).toEqual({ minorPx: null, majorPx: null });
      });

      it("reuses one time-grid object across a drawn pitch and a skipped minor", () => {
        // 300 px over 1 s is 300 px per second, the 12 and 60 px gold. Then
        // a 3 s span at the same width is 100 px per second, the 4 px minor
        // below the floor and the 20 px major still drawn, reset into the
        // SAME object and returned by identity.
        const out = { minorPx: -1, majorPx: -1 };
        const first = timeGridPx(300, 1, out);
        expect(first).toBe(out);
        expect(first).toEqual({ minorPx: 12, majorPx: 60 });
        const second = timeGridPx(300, 3, out);
        expect(second).toBe(out);
        expect(second).toEqual({ minorPx: null, majorPx: 20 });
      });

      it("resets the nonfinite time pitch guard into provided storage", () => {
        // timeSpan 0 is the existing nonfinite-pxPerSecond guard, preserved
        // with storage: null and null by identity, never the stale values.
        const out = { minorPx: 12, majorPx: 60 };
        const result = timeGridPx(300, 0, out);
        expect(result).toBe(out);
        expect(result).toEqual({ minorPx: null, majorPx: null });
      });

      it("keeps the fresh-result API when no storage is passed", () => {
        // Retained legacy calls: every storage-free call constructs its own
        // result with the unchanged golds, and two calls never share an
        // object.
        expect(columnExtremes(new Float32Array([0, 7, 2, -9, 1]), 1, 4)).toEqual([3, 1]);
        expect(paperGridPx(150, 1000, "uV", 1)).toEqual({ minorPx: 12, majorPx: 60 });
        expect(timeGridPx(600, 10)).toEqual({ minorPx: null, majorPx: 12 });
        const a = paperGridPx(150, 1000, "uV", 1);
        const b = paperGridPx(150, 1000, "uV", 1);
        expect(a).not.toBe(b);
        expect(a).toEqual(b);
        const tupleA = columnExtremes(new Float32Array([3, -9, 7]), 0, 3);
        const tupleB = columnExtremes(new Float32Array([3, -9, 7]), 0, 3);
        expect(tupleA).not.toBe(tupleB);
        expect(tupleA).toEqual([1, 2]);
      });

      it("returns the explicit style defaults on the default view", () => {
        // The draw clarification: the default view returns showGrid true
        // and lineWidth 1 explicitly so reset restores them, while every
        // geometry field keeps its gold. A five-field caller object without
        // the fields stays valid, the readout tests below construct one.
        const view = defaultWaveformView({
          samplingFrequency: 500,
          samples: 10,
          multiplexGroupLabel: "ECG",
          sampleInterpretation: "SS",
          bitsAllocated: 16,
          displayScaleMmPerS: null,
          paddingValue: null,
          channels: [{ label: "II", unit: "uV", timeOffsetSeconds: 0, status: null }],
        });
        expect(view.showGrid).toBe(true);
        expect(view.lineWidth).toBe(1);
        expect(view.timeStart).toBe(0);
        expect(view.timeSpan).toBeCloseTo(0.02, 12);
        expect(view.amplitudeScale).toBe(1);
        expect(view.amplitudeOffset).toBe(0);
        expect(view.visible).toEqual([true]);
      });
    });

    describe("readWaveformPoint and caliperReadout, AC17 and AC19", () => {
      // Two channels, fs 500, 415 samples: channel 0 II uV offset 0, channel
      // 1 V1 mV offset 0.025. Channel 1 carries the AC19 fixture: stored
      // calibrated -1.5 at sample 249 and 0.5 at sample 250, the values the
      // AC3 calibration produces for stored 1000 and 0. The record holds
      // calibrated values only, channel-major, so the readout consumes the
      // same vector the draw will.
      function ac19Record(): { header: WaveformHeader; samples: Float32Array } {
        const fixture: FixtureHeader = {
          ...baseHeader(),
          samples: 415,
          channels: [
            { label: "II", unit: "uV", timeOffsetSeconds: 0, status: null },
            { label: "V1", unit: "mV", timeOffsetSeconds: 0.025, status: null },
          ],
        };
        const body = new Array(830).fill(0);
        body[415 + 249] = -1.5;
        body[415 + 250] = 0.5;
        return parseWaveformRecord(buildRecord({ header: fixture, samples: body }));
      }

      it("snaps the readout to sample 250 at the AC19 pointer, not floor 249", () => {
        // AC19: device width 600, the default view timeStart 0 and timeSpan
        // 0.855, pointer x 368. The relative index form gives
        // ((0 - 0.025) + (368/600) * 0.855) * 500 = 249.7, which rounds to
        // 250, reporting sample 250's value 0.5 at that sample's own time
        // 0.025 + 250/500 = 0.525 s, with channel 1's own mV unit.
        // Wrong implementations: flooring to 249 and reading -1.5, ignoring
        // the offset and reading index 262's 0, reading the pointer's
        // continuous height, a half-pixel centre, or a second value source.
        const parsed = ac19Record();
        const view = defaultWaveformView(parsed.header);
        expect(view.timeSpan).toBeCloseTo(0.855, 12);
        const point = readWaveformPoint(parsed.samples, parsed.header, view, 368, 450, 600, 600);
        expect(point).toEqual({
          channel: 1,
          timeSeconds: 0.525,
          value: 0.5,
          unit: "mV",
        });
      });

      it("selects the next visible lane at an exact internal boundary", () => {
        // Two equal lanes over 600 device px split at 300. Lane intervals
        // are half-open, so y 300 belongs to lane 1, the header's channel 1,
        // not lane 0. y at deviceHeight 600 itself is outside and selects
        // no lane.
        const parsed = ac19Record();
        const view = defaultWaveformView(parsed.header);
        const boundary = readWaveformPoint(parsed.samples, parsed.header, view, 368, 300, 600, 600);
        expect(boundary?.channel).toBe(1);
        const outside = readWaveformPoint(parsed.samples, parsed.header, view, 368, 600, 600, 600);
        expect(outside).toBeNull();
      });

      it("clamps a finite out-of-range x to the first and last sample indexes", () => {
        // The approved rounded index clamps to 0 .. samples - 1, never to a
        // canvas position: x -50 reads sample 0 and x 700 reads sample 414.
        const parsed = ac19Record();
        const view = defaultWaveformView(parsed.header);
        const first = readWaveformPoint(parsed.samples, parsed.header, view, -50, 450, 600, 600);
        expect(first).toMatchObject({ channel: 1, value: 0 });
        expect(first?.timeSeconds).toBeCloseTo(0.025, 12);
        const last = readWaveformPoint(parsed.samples, parsed.header, view, 700, 450, 600, 600);
        expect(last).toMatchObject({ channel: 1, value: 0 });
        expect(last?.timeSeconds).toBeCloseTo(0.025 + 414 / 500, 12);
      });

      it("reads no lane when none is visible or through a hidden lane's old geometry", () => {
        // Visibility compacts lanes in header order: with channel 0 hidden,
        // display lane 0 is header channel 1, so the header index returned
        // is 1, never the compact ordinal 0. With channel 1 hidden, its old
        // geometric position selects nothing, it compacts away and lane 0
        // remains channel 0 across the full height. Nothing visible at all
        // reads no point.
        const parsed = ac19Record();
        const hiddenFirst = defaultWaveformView(parsed.header);
        hiddenFirst.visible = [false, true];
        const fromSecond = readWaveformPoint(parsed.samples, parsed.header, hiddenFirst, 368, 150, 600, 600);
        expect(fromSecond?.channel).toBe(1);
        expect(fromSecond?.value).toBe(0.5);
        const hiddenSecond = defaultWaveformView(parsed.header);
        hiddenSecond.visible = [true, false];
        const fromOnly = readWaveformPoint(parsed.samples, parsed.header, hiddenSecond, 368, 450, 600, 600);
        expect(fromOnly?.channel).toBe(0);
        const none = defaultWaveformView(parsed.header);
        none.visible = [false, false];
        expect(readWaveformPoint(parsed.samples, parsed.header, none, 368, 300, 600, 600)).toBeNull();
      });

      it("gives an uncalibrated or empty-unit channel an empty readout unit", () => {
        // The lead unit rule: values stay in the channel's own supplied
        // unit, no draw-group conversion. A channel with an empty unit and
        // one whose status contains UNCALIBRATED both carry raw samples and
        // both report the empty string, whatever code they are filed under.
        const fixture: FixtureHeader = {
          ...baseHeader(),
          samples: 4,
          channels: [
            { label: "RAW", unit: "", timeOffsetSeconds: 0, status: null },
            { label: "V1", unit: "uV", timeOffsetSeconds: 0, status: "UNCALIBRATED" },
          ],
        };
        // Channel-major: channel 0 occupies body indexes 0 to 3, so its
        // sample 1 is 7, and channel 1's sample 1 is 9.
        const body = [0, 7, 0, 0, 0, 9, 0, 0];
        const parsed = parseWaveformRecord(buildRecord({ header: fixture, samples: body }));
        const view = defaultWaveformView(parsed.header);
        // Width 400 over span 4/500: x 100 is fraction 0.25, index 1.
        const raw = readWaveformPoint(parsed.samples, parsed.header, view, 100, 150, 400, 600);
        expect(raw).toMatchObject({ channel: 0, value: 7, unit: "" });
        const uncalibrated = readWaveformPoint(parsed.samples, parsed.header, view, 100, 450, 400, 600);
        expect(uncalibrated).toMatchObject({ channel: 1, value: 9, unit: "" });
      });

      it("returns null for a padding NaN sample at the snapped point", () => {
        // NaN is padding and names no sample. The readout reports no sample
        // rather than a fabricated value.
        const fixture: FixtureHeader = { ...baseHeader(), samples: 415, paddingValue: 32_768 };
        const body = new Array(830).fill(0);
        body[415 + 250] = NaN;
        const parsed = parseWaveformRecord(buildRecord({ header: fixture, samples: body }));
        const view = defaultWaveformView(parsed.header);
        expect(readWaveformPoint(parsed.samples, parsed.header, view, 368, 450, 600, 600)).toBeNull();
      });

      it("returns null for a nonfinite coordinate, bad dimension or unusable view", () => {
        const parsed = ac19Record();
        const view = defaultWaveformView(parsed.header);
        expect(readWaveformPoint(parsed.samples, parsed.header, view, NaN, 300, 600, 600)).toBeNull();
        expect(readWaveformPoint(parsed.samples, parsed.header, view, 368, NaN, 600, 600)).toBeNull();
        expect(readWaveformPoint(parsed.samples, parsed.header, view, Infinity, 300, 600, 600)).toBeNull();
        expect(readWaveformPoint(parsed.samples, parsed.header, view, 368, -1, 600, 600)).toBeNull();
        expect(readWaveformPoint(parsed.samples, parsed.header, view, 368, 300, 0, 600)).toBeNull();
        expect(readWaveformPoint(parsed.samples, parsed.header, view, 368, 300, 600, -5)).toBeNull();
        expect(readWaveformPoint(parsed.samples, parsed.header, view, 368, 300, NaN, 600)).toBeNull();
        const brokenSpan = defaultWaveformView(parsed.header);
        brokenSpan.timeSpan = 0;
        expect(readWaveformPoint(parsed.samples, parsed.header, brokenSpan, 368, 300, 600, 600)).toBeNull();
      });

      it("measures the AC17 caliper in the start lane's unit, reversed and cross-lane", () => {
        // AC17: fs 500, 501 samples, owner lane 0 offset 0, width 501, the
        // default span 1.002. x 0 is sample 0 value 0.5, x 500 is sample 500
        // value -1.5, so deltaSeconds |500 - 0| / 500 = 1.0 s and deltaValue
        // |-1.5 - 0.5| = 2.0 mV. Reversed, the same absolute deltas. Channel
        // 1 carries 999 decoys in a different unit: p1.y crossing into its
        // lane must not change the owner, the unit or the values, so a
        // cross-channel subtraction reading the decoys would report 0 or
        // 1998, never the gold 2.
        const fixture: FixtureHeader = {
          ...baseHeader(),
          samples: 501,
          channels: [
            { label: "II", unit: "mV", timeOffsetSeconds: 0, status: null },
            { label: "V1", unit: "uV", timeOffsetSeconds: 0, status: null },
          ],
        };
        const body = new Array(1002).fill(0);
        body[0] = 0.5;
        body[500] = -1.5;
        body[501] = 999;
        body[501 + 500] = 999;
        const parsed = parseWaveformRecord(buildRecord({ header: fixture, samples: body }));
        const view = defaultWaveformView(parsed.header);
        expect(view.timeSpan).toBeCloseTo(1.002, 12);
        const forward = caliperReadout(parsed.samples, parsed.header, view, { x: 0, y: 150 }, { x: 500, y: 450 }, 501, 600);
        expect(forward).toEqual({ channel: 0, deltaSeconds: 1, deltaValue: 2, unit: "mV" });
        const reversed = caliperReadout(parsed.samples, parsed.header, view, { x: 500, y: 150 }, { x: 0, y: 450 }, 501, 600);
        expect(reversed).toEqual({ channel: 0, deltaSeconds: 1, deltaValue: 2, unit: "mV" });
        // p1.y outside the canvas is finite but never selects a lane.
        const outsideEnd = caliperReadout(parsed.samples, parsed.header, view, { x: 0, y: 150 }, { x: 500, y: 900 }, 501, 600);
        expect(outsideEnd).toEqual({ channel: 0, deltaSeconds: 1, deltaValue: 2, unit: "mV" });
      });

      it("keeps the sample selection and a positive delta at an exact 2^53 offset", () => {
        // fs 1, two samples, one channel offset 2^53, parsed from the wire.
        // The default view is timeStart 2^53, span 2. The relative index
        // form gives ((2^53 - 2^53) + (300/600) * 2) * 1 = 1, so x 300
        // selects sample 1, which addition-first absolute arithmetic would
        // cancel back to sample 0. The absolute sample time 2^53 + 1 rounds
        // to 2^53, the representable double, while the caliper delta
        // |1 - 0| / 1 = 1 s stays positive and exact because it is formed
        // from the index difference, never from subtracting the rounded
        // absolute timestamps.
        const fixture: FixtureHeader = {
          ...baseHeader(),
          samplingFrequency: 1,
          samples: 2,
          channels: [
            { label: "II", unit: "uV", timeOffsetSeconds: 9_007_199_254_740_992, status: null },
          ],
        };
        const parsed = parseWaveformRecord(buildRecord({ header: fixture, samples: [0.5, -1.5] }));
        const view = defaultWaveformView(parsed.header);
        expect(view.timeStart).toBe(9_007_199_254_740_992);
        const point = readWaveformPoint(parsed.samples, parsed.header, view, 300, 300, 600, 600);
        expect(point).toEqual({
          channel: 0,
          timeSeconds: 9_007_199_254_740_992,
          value: -1.5,
          unit: "uV",
        });
        const span = caliperReadout(parsed.samples, parsed.header, view, { x: 0, y: 300 }, { x: 300, y: 300 }, 600, 600);
        expect(span).toEqual({ channel: 0, deltaSeconds: 1, deltaValue: 2, unit: "uV" });
      });

      it("returns null when either caliper endpoint lands on a padding NaN sample", () => {
        // Each endpoint separately: a NaN at the start or at the end names
        // no sample, so the caliper reports nothing rather than a
        // fabricated zero delta.
        const fixture: FixtureHeader = { ...baseHeader(), samples: 415, paddingValue: 32_768 };
        const body = new Array(830).fill(0);
        body[415 + 250] = NaN;
        const parsed = parseWaveformRecord(buildRecord({ header: fixture, samples: body }));
        const view = defaultWaveformView(parsed.header);
        const startNaN = caliperReadout(parsed.samples, parsed.header, view, { x: 368, y: 300 }, { x: 100, y: 300 }, 600, 600);
        expect(startNaN).toBeNull();
        const endNaN = caliperReadout(parsed.samples, parsed.header, view, { x: 100, y: 300 }, { x: 368, y: 300 }, 600, 600);
        expect(endNaN).toBeNull();
      });

      it("accepts separate raw numeric device x and y as the approved API", () => {
        // The approved Scope 3 readout signature is the seven-argument
        // (samples, header, view, x, y, deviceWidth, deviceHeight) with
        // separate numeric coordinates. Only caliper endpoints are point
        // objects. A single-channel fs 1 two-sample record at width 600,
        // x 300, y 75 over height 150 reads sample 1, value 9.
        // Wrong implementation: an object-form point parameter, which
        // receives undefined x and y from this approved call and returns
        // null before any sample lookup.
        const fixture: FixtureHeader = {
          ...baseHeader(),
          samplingFrequency: 1,
          samples: 2,
          channels: [{ label: "synthetic", unit: "mV", timeOffsetSeconds: 0, status: null }],
        };
        const parsed = parseWaveformRecord(buildRecord({ header: fixture, samples: [4, 9] }));
        const view: WaveformView = {
          timeStart: 0,
          timeSpan: 2,
          amplitudeScale: 1,
          amplitudeOffset: 0,
          visible: [true],
        };
        expect(readWaveformPoint(parsed.samples, parsed.header, view, 300, 75, 600, 150)).toEqual({
          channel: 0,
          timeSeconds: 1,
          value: 9,
          unit: "mV",
        });
      });

      it("returns null for a nonfinite caliper coordinate or bad dimension", () => {
        const parsed = ac19Record();
        const view = defaultWaveformView(parsed.header);
        expect(
          caliperReadout(parsed.samples, parsed.header, view, { x: 0, y: 150 }, { x: NaN, y: 450 }, 600, 600),
        ).toBeNull();
        expect(
          caliperReadout(parsed.samples, parsed.header, view, { x: 0, y: 150 }, { x: 500, y: Infinity }, 600, 600),
        ).toBeNull();
        expect(
          caliperReadout(parsed.samples, parsed.header, view, { x: 0, y: NaN }, { x: 500, y: 450 }, 600, 600),
        ).toBeNull();
        expect(
          caliperReadout(parsed.samples, parsed.header, view, { x: 0, y: 150 }, { x: 500, y: 450 }, 0, 600),
        ).toBeNull();
      });
    });
  });
});

/** Recording commands are evidence about coordinates and state, not pixels. */
type RecordedPoint = ["M" | "L", number, number];
function waveformDrawContext(metricWidth?: number) {
  const calls: string[] = [], measured: { label: string; font: unknown }[] = [];
  const strokes: { colour: unknown; width: unknown; points: RecordedPoint[] }[] = [];
  const fills: { colour: unknown; alpha: unknown; composite: unknown; args: unknown[] }[] = [];
  const texts: { colour: unknown; font: unknown; align: unknown; baseline: unknown; args: unknown[] }[] = [];
  const transforms: unknown[][] = [], stack: Record<string, unknown>[] = [];
  const state: Record<string, unknown> = { font: "23px serif", lineWidth: 9, strokeStyle: "pink", fillStyle: "cyan",
    globalAlpha: 0.4, globalCompositeOperation: "xor", filter: "blur(3px)", shadowBlur: 10, lineDashOffset: 5 };
  let path: RecordedPoint[] = [];
  const methods: Record<string, (...args: unknown[]) => unknown> = {
    save() { stack.push({ ...state }); },
    restore() {
      const old = stack.pop();
      if (old !== undefined) { for (const key of Object.keys(state)) delete state[key]; Object.assign(state, old); }
    },
    measureText(text) { measured.push({ label: String(text), font: state.font }); return { width: metricWidth ?? String(text).length * 7 }; },
    setTransform(...args) { transforms.push(args); },
    setLineDash() {},
    beginPath() { path = []; },
    moveTo(x, y) { path.push(["M", x as number, y as number]); },
    lineTo(x, y) { path.push(["L", x as number, y as number]); },
    stroke() { strokes.push({ colour: state.strokeStyle, width: state.lineWidth, points: path.slice() }); },
    fillRect(...args) { fills.push({ colour: state.fillStyle, alpha: state.globalAlpha, composite: state.globalCompositeOperation, args }); },
    fillText(...args) { texts.push({ colour: state.fillStyle, font: state.font, align: state.textAlign, baseline: state.textBaseline, args }); }, rect() {}, clip() {}, clearRect() {},
  };
  const ctx = new Proxy(state, {
    get(target, key) {
      const method = methods[String(key)];
      if (method === undefined) return target[String(key)];
      return (...args: unknown[]) => { calls.push(String(key)); return method(...args); };
    },
    set(target, key, value) { calls.push("set:" + String(key)); target[String(key)] = value; return true; },
  }) as unknown as CanvasRenderingContext2D;
  return { ctx, state, calls, measured, strokes, fills, transforms, texts,
    traces: () => strokes.filter(stroke => stroke.colour === "#ffffff") };
}
function waveformDrawInput(values: number[][], units = values.map(() => "uV")) {
  const header: WaveformHeader = { samplingFrequency: 1, samples: values[0]!.length,
    multiplexGroupLabel: "synthetic", sampleInterpretation: "SS", bitsAllocated: 16,
    displayScaleMmPerS: null, paddingValue: 65535,
    channels: values.map((_row, index) => ({ label: "synthetic " + index, unit: units[index]!, timeOffsetSeconds: 0, status: null })) };
  const samples = new Float32Array(values.flat());
  const view: WaveformView = { timeStart: 0, timeSpan: header.samples, amplitudeScale: 1, amplitudeOffset: 0,
    visible: values.map(() => true), showGrid: false, lineWidth: 1 };
  return { header, samples, view };
}
function finiteWaveformTrace(context: ReturnType<typeof waveformDrawContext>) {
  const points: [number, number][] = [];
  // Finite stroke batching may repeat joints. NaN controls below stay raw.
  for (const stroke of context.traces()) for (const point of stroke.points) {
    const previous = points.at(-1);
    if (previous === undefined || previous[0] !== point[1] || previous[1] !== point[2]) points.push([point[1], point[2]]);
  }
  return points;
}

describe("prepared full-resolution waveform trace core, bounded A2", () => {
  it("places own-minimum baselines and keeps amplitude zoom separate from the zero line", () => {
    // H150, range1000uV ->0.12px/uV. Baseline90, then pan up10 ->80.
    const input = waveformDrawInput([[-500, 0, 500]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, amplitudeScale: 2, amplitudeOffset: 10 }, 300, 150);
    expect(finiteWaveformTrace(context)).toEqual([[0, 200], [100, 80], [200, -40]]);
    expect(context.strokes.find(stroke => stroke.colour === "#7f4c00")).toMatchObject({ width: 2,
      points: [["M", 0, 80], ["L", 300, 80]] });
  });

  it("fits the hidden widest lane while retaining the visible lane's own minimum", () => {
    const input = waveformDrawInput([[-500, 0, 500], [-100, 0, 300]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, visible: [false, true] }, 300, 150);
    expect(finiteWaveformTrace(context)).toEqual([[0, 150], [100, 138], [200, 102]]);
  });

  it("unions mV-first in fixed uV before the group floor, without another calibration", () => {
    // Hidden±300uV union600. Visible±.1mV ->±100uV. Baseline130.
    const input = waveformDrawInput([[-0.1, 0, 0.1], [-300, 0, 300]], ["mV", "uV"]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, visible: [true, false] }, 300, 150);
    const points = finiteWaveformTrace(context);
    expect(points[0]![1]).toBeCloseTo(150, 5); expect(points[1]![1]).toBeCloseTo(130, 5); expect(points[2]![1]).toBeCloseTo(110, 5);
  });

  it("uses the closed V conversion and keeps other exact unit codes separate", () => {
    for (const [values, units] of [
      [[[-1, 0, 1], [-500000, 0, 500000]], ["V", "uV"]],
      [[[-1, 0, 1], [-100, 0, 100]], ["kPa", "mm[Hg]"]],
    ] as [number[][], string[]][]) {
      const input = waveformDrawInput(values, units), context = waveformDrawContext();
      prepareWaveform(context.ctx, input.samples, input.header);
      drawWaveform(context.ctx, input.samples, input.header, { ...input.view, visible: [true, false] }, 300, 150);
      expect(finiteWaveformTrace(context)).toEqual([[0, 150], [100, 90], [200, 30]]);
    }
  });

  it("keeps UNCALIBRATED voltage-coded channels in the raw group", () => {
    const input = waveformDrawInput([[-1, 0, 1], [-1000, 0, 1000]]), context = waveformDrawContext();
    const header = { ...input.header, channels: [input.header.channels[0]!, { ...input.header.channels[1]!, status: "INVALID\\UNCALIBRATED" }] };
    prepareWaveform(context.ctx, input.samples, header);
    drawWaveform(context.ctx, input.samples, header, { ...input.view, visible: [true, false] }, 300, 150);
    expect(finiteWaveformTrace(context)).toEqual([[0, 150], [100, 90], [200, 30]]);
    expect(context.measured[1]!.label).toBe("synthetic 1 (INVALID\\UNCALIBRATED)");
  });

  it("does not expand a flat-zero lane before the small group floor", () => {
    const input = waveformDrawInput([[-0.2, 0, 0.2], [0, 0, 0]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, visible: [true, false] }, 300, 150);
    const points = finiteWaveformTrace(context);
    expect(points[0]![1]).toBeCloseTo(150, 5); expect(points[1]![1]).toBeCloseTo(126, 5); expect(points[2]![1]).toBeCloseTo(102, 5);
  });

  it("keeps zero in constant nonzero lane extrema rather than treating them as flat-zero", () => {
    for (const [value, y] of [[5, 30], [-5, 150]]) {
      const input = waveformDrawInput([[value!, value!, value!]]), context = waveformDrawContext();
      prepareWaveform(context.ctx, input.samples, input.header);
      drawWaveform(context.ctx, input.samples, input.header, input.view, 300, 150);
      expect(finiteWaveformTrace(context)).toEqual([[0, y], [100, y], [200, y]]);
    }
  });

  it("uses a separate fixed-unit own-minimum fallback for an all-padding lane", () => {
    const input = waveformDrawInput([[NaN, NaN, NaN], [-500, 0, 500]], ["mV", "uV"]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, visible: [true, false] }, 300, 150);
    expect(context.traces().flatMap(stroke => stroke.points)).toEqual([]);
    expect(context.strokes.find(stroke => stroke.colour === "#7f4c00")!.points).toEqual([["M", 0, 149.88], ["L", 300, 149.88]]);
  });

  it("retains boundary-crossing neighbors and breaks at original padding indexes", () => {
    const input = waveformDrawInput([[-1, 0, 1, 0]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, timeStart: 0.5, timeSpan: 1 }, 100, 150);
    expect(finiteWaveformTrace(context)).toEqual([[-50, 150], [50, 90], [150, 30]]);
    const gap = waveformDrawInput([[-500, NaN, 500]]), other = waveformDrawContext();
    prepareWaveform(other.ctx, gap.samples, gap.header);
    drawWaveform(other.ctx, gap.samples, gap.header, gap.view, 300, 150);
    expect(other.traces().flatMap(stroke => stroke.points)).toEqual([["M", 0, 150], ["M", 200, 30]]);
  });

  it("subtracts a common large channel offset before adding the sample interval", () => {
    const input = waveformDrawInput([[-1, 0, 1]]), context = waveformDrawContext();
    const header = { ...input.header, channels: [{ ...input.header.channels[0]!, timeOffsetSeconds: 2 ** 53 }] };
    input.view.timeStart = 2 ** 53;
    prepareWaveform(context.ctx, input.samples, header);
    drawWaveform(context.ctx, input.samples, header, input.view, 300, 150);
    expect(finiteWaveformTrace(context)).toEqual([[0, 150], [100, 90], [200, 30]]);
  });

  it("compacts visible lanes in header order without a five-pixel gap", () => {
    const input = waveformDrawInput([[-1, 0, 1], [-1, 0, 1], [-1, 0, 1]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, visible: [false, true, true] }, 300, 150);
    expect(finiteWaveformTrace(context)).toEqual([[0, 75], [100, 45], [200, 15], [0, 150], [100, 120], [200, 90]]);
  });

  it("measures once in explicit font and restores ambient state on repeated legacy-style draws", () => {
    const input = waveformDrawInput([[-500, 0, 500]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    expect(context.measured).toEqual([{ label: "synthetic 0 (uV)", font: "14px monospace" }]);
    expect(context.state.font).toBe("23px serif");
    context.state.font = "45px serif";
    delete input.view.showGrid; delete input.view.lineWidth;
    drawWaveform(context.ctx, input.samples, input.header, input.view, 300, 150);
    drawWaveform(context.ctx, input.samples, input.header, input.view, 300, 150);
    expect(context.measured).toHaveLength(1);
    expect(context.traces().every(stroke => stroke.width === 1)).toBe(true);
    expect(context.fills.every(fill => fill.colour === "#000000" && fill.alpha === 1 && fill.composite === "source-over")).toBe(true);
    expect(context.transforms).toEqual([[1, 0, 0, 1, 0, 0], [1, 0, 0, 1, 0, 0]]);
    expect(context.state).toEqual({ font: "45px serif", lineWidth: 9, strokeStyle: "pink", fillStyle: "cyan",
      globalAlpha: 0.4, globalCompositeOperation: "xor", filter: "blur(3px)", shadowBlur: 10, lineDashOffset: 5 });
  });

  it("clears all-hidden records opaquely without any lane commands", () => {
    const input = waveformDrawInput([[-500, 0, 500]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, visible: [false] }, 300, 150);
    expect(context.strokes).toEqual([]); expect(context.calls).not.toContain("fillText");
    expect(context.fills).toEqual([{ colour: "#000000", alpha: 1, composite: "source-over", args: [0, 0, 300, 150] }]);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, visible: [false], timeSpan: Number.MIN_VALUE }, 300, 150);
    expect(context.fills).toHaveLength(2);
  });

  it("refuses missing or mismatched preparation before every canvas operation", () => {
    const input = waveformDrawInput([[-1, 0, 1]]), context = waveformDrawContext(), second = waveformDrawContext();
    expect(() => drawWaveform(context.ctx, input.samples, input.header, input.view, 300, 150)).toThrow(WaveformRecordError);
    expect(context.calls).toEqual([]);
    prepareWaveform(context.ctx, input.samples, input.header);
    const callCount = context.calls.length;
    for (const [ctx, samples, header] of [[second.ctx, input.samples, input.header],
      [context.ctx, input.samples.slice(), input.header], [context.ctx, input.samples, { ...input.header }]] as const) {
      expect(() => drawWaveform(ctx, samples, header, input.view, 300, 150)).toThrow(expect.objectContaining({ code: "waveform-record" }));
    }
    expect(context.calls).toHaveLength(callCount); expect(second.calls).toEqual([]);
  });

  it("keeps separate original-record and context preparations rather than one global last record", () => {
    const a = waveformDrawInput([[-1, 0, 1]]), b = waveformDrawInput([[-500, 0, 500]]);
    const first = waveformDrawContext(), second = waveformDrawContext();
    prepareWaveform(first.ctx, a.samples, a.header); prepareWaveform(second.ctx, a.samples, a.header);
    prepareWaveform(first.ctx, b.samples, b.header);
    drawWaveform(first.ctx, a.samples, a.header, a.view, 300, 150);
    drawWaveform(second.ctx, a.samples, a.header, a.view, 300, 150);
    expect(finiteWaveformTrace(first)).toEqual([[0, 150], [100, 90], [200, 30]]);
    expect(finiteWaveformTrace(second)).toEqual([[0, 150], [100, 90], [200, 30]]);
  });

  it("validates supplied styles, visibility, dimensions and numeric mapping without touching canvas", () => {
    const input = waveformDrawInput([[-1, 0, 1]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    const before = context.calls.length;
    for (const change of [{ timeStart: NaN }, { timeSpan: 0 }, { amplitudeScale: 0 }, { amplitudeOffset: Infinity },
      { visible: [] }, { visible: [1] }, { showGrid: "yes" }, { lineWidth: 0 }, { lineWidth: NaN }, { lineWidth: "3" }]) {
      drawWaveform(context.ctx, input.samples, input.header, { ...input.view, ...change } as WaveformView, 300, 150);
    }
    for (const [width, height] of [[0, 150], [300, Infinity], [NaN, 150]]) drawWaveform(context.ctx, input.samples, input.header, input.view, width!, height!);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, amplitudeScale: Number.MAX_VALUE }, 300, 150);
    expect(context.calls).toHaveLength(before);
  });

  it("restores setup state on an unusable metric and allows explicit owner reprepare", () => {
    const input = waveformDrawInput([[-1, 0, 1]]), refused = waveformDrawContext(NaN), good = waveformDrawContext();
    expect(() => prepareWaveform(refused.ctx, input.samples, input.header)).toThrow(expect.objectContaining({ code: "waveform-record" }));
    expect(refused.state.font).toBe("23px serif");
    const count = refused.calls.length;
    expect(() => drawWaveform(refused.ctx, input.samples, input.header, input.view, 300, 150)).toThrow(WaveformRecordError);
    expect(refused.calls).toHaveLength(count);
    prepareWaveform(good.ctx, input.samples, input.header); prepareWaveform(good.ctx, input.samples, input.header);
    expect(good.measured).toHaveLength(2);
    drawWaveform(good.ctx, input.samples, input.header, input.view, 300, 150);
    expect(good.measured).toHaveLength(2);
  });

  it("refuses malformed or nonfinite preparation inputs before any canvas operation", () => {
    const input = waveformDrawInput([[-1, 0, 1]]), context = waveformDrawContext();
    for (const [samples, header] of [[new Float32Array(2), input.header],
      [new Float32Array([0, Infinity, 0]), input.header], [input.samples, { ...input.header, samples: Infinity }],
      [input.samples, { ...input.header, samplingFrequency: 0 }],
      [input.samples, { ...input.header, channels: [{ ...input.header.channels[0]!, timeOffsetSeconds: Infinity }] }]] as const) {
      expect(() => prepareWaveform(context.ctx, samples, header)).toThrow(expect.objectContaining({ code: "waveform-record" }));
    }
    expect(context.calls).toEqual([]);
  });
});

function waveformGridPositions(context: ReturnType<typeof waveformDrawContext>, colour: string, horizontal: boolean): number[] {
  const positions: number[] = [];
  for (const stroke of context.strokes) {
    if (stroke.colour !== colour) continue;
    for (let index = 0; index + 1 < stroke.points.length; index += 2) {
      const a = stroke.points[index]!, b = stroke.points[index + 1]!;
      if (a[0] !== "M" || b[0] !== "L") continue;
      if (horizontal && a[2] === b[2] && a[1] !== b[1]) positions.push(a[2]);
      if (!horizontal && a[1] === b[1] && a[2] !== b[2]) positions.push(a[1]);
    }
  }
  return positions;
}

describe("full-resolution waveform grid and prepared labels, A3", () => {
  it("anchors paper lines at the own zero and suppresses coincident minors", () => {
    // H150/range1000 gives12/60px. Baseline90 -> major30/90/150.
    const input = waveformDrawInput([[-500, 0, 500]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, showGrid: true, lineWidth: 3 }, 300, 150);
    expect(waveformGridPositions(context, "#7f0000", true)).toEqual([30, 90, 150]);
    expect(waveformGridPositions(context, "#3f0000", true)).toEqual([6, 18, 42, 54, 66, 78, 102, 114, 126, 138]);
    expect(context.strokes.filter(stroke => stroke.colour === "#7f0000" || stroke.colour === "#3f0000").every(stroke => stroke.width === 1)).toBe(true);
    expect(context.traces().every(stroke => stroke.width === 3)).toBe(true);
  });

  it("uses the narrow lane's zero phase while preserving hidden widest fit", () => {
    // Hidden±500 fixes12/60px. Own[-100,300] zero138 -> majors18/78/138.
    const input = waveformDrawInput([[-500, 0, 500], [-100, 0, 300]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, visible: [false, true], showGrid: true }, 300, 150);
    expect(waveformGridPositions(context, "#7f0000", true)).toEqual([18, 78, 138]);
    expect(context.texts).toHaveLength(1);
    expect(context.texts[0]!.args).toEqual(["synthetic 1 (uV)", 5, 14]);
  });

  it("keeps each physical quantity's grid inside its own compact lane", () => {
    // Three150px lanes: voltage12/60, pressure60/300, raw8/40.
    const input = waveformDrawInput([[-500, 0, 500], [-100, 0, 100], [-3000, 0, 3000]], ["uV", "mm[Hg]", "uV"]);
    const header = { ...input.header, channels: input.header.channels.map((channel, index) => index === 2 ? { ...channel, status: "UNCALIBRATED" } : channel) };
    const context = waveformDrawContext(); prepareWaveform(context.ctx, input.samples, header);
    drawWaveform(context.ctx, input.samples, header, { ...input.view, showGrid: true }, 300, 450);
    expect(waveformGridPositions(context, "#7f0000", true)).toEqual([30, 90, 150, 240, 310, 350, 390, 430]);
    expect(waveformGridPositions(context, "#3f0000", true)).toEqual([
      6, 18, 42, 54, 66, 78, 102, 114, 126, 138, 180, 300,
      302, 318, 326, 334, 342, 358, 366, 374, 382, 398, 406, 414, 422, 438, 446,
    ]);
    expect(context.texts.map(text => text.args)).toEqual([
      ["synthetic 0 (uV)", 5, 14], ["synthetic 1 (mm[Hg])", 5, 164], ["synthetic 2 (UNCALIBRATED)", 5, 314],
    ]);
  });

  it("changes amplitude pitch with zoom and pan without moving the label", () => {
    const input = waveformDrawInput([[-500, 0, 500]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, showGrid: true, amplitudeScale: 2, amplitudeOffset: 10 }, 300, 150);
    expect(waveformGridPositions(context, "#7f0000", true)).toEqual([80]);
    expect(waveformGridPositions(context, "#3f0000", true)).toEqual([8, 32, 56, 104, 128]);
    expect(context.texts[0]!.args).toEqual(["synthetic 0 (uV)", 5, 14]);
  });

  it("phases time lines at absolute record-origin multiples after pan and zoom", () => {
    const input = waveformDrawInput([[-500, 0, 500]]), first = waveformDrawContext(), zoomed = waveformDrawContext();
    prepareWaveform(first.ctx, input.samples, input.header); prepareWaveform(zoomed.ctx, input.samples, input.header);
    drawWaveform(first.ctx, input.samples, input.header, { ...input.view, showGrid: true, timeStart: 0.05 }, 300, 150);
    const majors = waveformGridPositions(first, "#7f0000", false);
    expect(majors[0]).toBeCloseTo(15, 10); expect(majors[1]).toBeCloseTo(35, 10);
    expect(majors).not.toContain(0); expect(waveformGridPositions(first, "#3f0000", false)).toEqual([]);
    drawWaveform(zoomed.ctx, input.samples, input.header, { ...input.view, showGrid: true, timeStart: 0.05, timeSpan: 1.5 }, 300, 150);
    const zoomMajors = waveformGridPositions(zoomed, "#7f0000", false), minors = waveformGridPositions(zoomed, "#3f0000", false);
    expect(zoomMajors[0]).toBeCloseTo(30, 10); expect(zoomMajors[1]).toBeCloseTo(70, 10);
    expect(minors[0]).toBeCloseTo(6, 10); expect(minors[1]).toBeCloseTo(14, 10); expect(minors[2]).toBeCloseTo(22, 10);
    expect(minors.some(x => Math.abs(x - 30) < 1e-10)).toBe(false);
  });

  it("keeps integer2^53 time phase without a nonadvancing absolute tick loop", () => {
    const input = waveformDrawInput([[-1, 0, 1]]), context = waveformDrawContext();
    const header = { ...input.header, channels: [{ ...input.header.channels[0]!, timeOffsetSeconds: 2 ** 53 }] };
    prepareWaveform(context.ctx, input.samples, header);
    drawWaveform(context.ctx, input.samples, header, { ...input.view, timeStart: 2 ** 53, timeSpan: 1, showGrid: true }, 300, 150);
    expect(waveformGridPositions(context, "#7f0000", false)).toEqual([0, 60, 120, 180, 240, 300]);
    expect(waveformGridPositions(context, "#3f0000", false).slice(0, 4)).toEqual([12, 24, 36, 48]);
  });

  it("reduces a far-offscreen amplitude origin to a bounded pixel phase", () => {
    // Exact binary64 integer: (-int(float(1e308))) mod60 =4.
    const input = waveformDrawInput([[-500, 0, 500]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, amplitudeOffset: 1e308, showGrid: true }, 300, 150);
    expect(waveformGridPositions(context, "#7f0000", true)).toEqual([4, 64, 124]);
    expect(waveformGridPositions(context, "#3f0000", true)).toEqual([16, 28, 40, 52, 76, 88, 100, 112, 136, 148]);
  });

  it("keeps valid majors when minors fall below8px and omits a wholly subfloor amplitude grid", () => {
    for (const [amplitude, expected] of [[1000, [0, 30, 60, 90, 120, 150]], [4000, []]] as const) {
      const input = waveformDrawInput([[-amplitude, 0, amplitude]]), context = waveformDrawContext();
      prepareWaveform(context.ctx, input.samples, input.header);
      drawWaveform(context.ctx, input.samples, input.header, { ...input.view, showGrid: true }, 300, 150);
      expect(waveformGridPositions(context, "#3f0000", true)).toEqual([]);
      expect(waveformGridPositions(context, "#7f0000", true)).toEqual(expected);
    }
  });

  it("paints prepared label boxes and text after every trace under explicit restored state", () => {
    const input = waveformDrawInput([[-500, 0, 500]]), context = waveformDrawContext();
    context.state.textAlign = "right"; context.state.textBaseline = "bottom";
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, showGrid: true }, 300, 150);
    expect(context.fills.at(-1)!.args).toEqual([5, 0, 116, 18]);
    expect(context.texts).toEqual([{ colour: "#ffff00", font: "14px monospace", align: "left", baseline: "alphabetic", args: ["synthetic 0 (uV)", 5, 14] }]);
    const colours = context.strokes.map(stroke => stroke.colour);
    for (const colour of ["#3f0000", "#7f0000", "#7f4c00", "#ffffff"]) expect(colours).toContain(colour);
    let signalStage = false;
    for (const colour of colours) {
      if (colour === "#3f0000" || colour === "#7f0000") expect(signalStage).toBe(false);
      else {
        expect(["#7f4c00", "#ffffff"]).toContain(colour);
        signalStage = true;
      }
    }
    expect(context.calls.lastIndexOf("stroke")).toBeLessThan(context.calls.indexOf("fillText"));
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, showGrid: false }, 300, 150);
    expect(context.measured).toHaveLength(1); expect(context.texts).toHaveLength(2);
    expect(context.state).toMatchObject({ font: "23px serif", textAlign: "right", textBaseline: "bottom", globalAlpha: 0.4, globalCompositeOperation: "xor" });
  });

  it("naturally clips researched label geometry on a tiny surface without a new inset rule", () => {
    const input = waveformDrawInput([[-1, 0, 1]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, input.view, 2, 1);
    expect(context.fills.at(-1)!.args).toEqual([5, 0, 116, 18]);
    expect(context.texts[0]!.args).toEqual(["synthetic 0 (uV)", 5, 14]);
    expect(context.calls).not.toContain("clip");
  });

  it("clears all-hidden records with viewport time lines and no amplitude lines or labels", () => {
    const input = waveformDrawInput([[-500, 0, 500]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, visible: [false], showGrid: true }, 300, 150);
    expect(context.fills).toEqual([{ colour: "#000000", alpha: 1, composite: "source-over", args: [0, 0, 300, 150] }]);
    expect(context.texts).toEqual([]); expect(context.traces()).toEqual([]);
    expect(waveformGridPositions(context, "#7f0000", true)).toEqual([]);
    expect(waveformGridPositions(context, "#7f0000", false)).toEqual([0, 20, 40, 60, 80, 100, 120, 140, 160, 180, 200, 220, 240, 260, 280, 300]);
  });

  it("refuses an unrepresentable grid index count before paint without a dimension cap", () => {
    const input = waveformDrawInput([[0, 0, 0]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header); const before = context.calls.length;
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, amplitudeScale: 1e-308, showGrid: true }, 300, 1e308);
    expect(context.calls).toHaveLength(before);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, amplitudeScale: 1e-308, showGrid: false }, 300, 1e308);
    expect(context.fills.length).toBeGreaterThan(0);
  });
});

describe("original-index waveform column decimation, AC18", () => {
  it("visits the column-three spike and orders extrema by original time", () => {
    const values: number[] = Array.from({ length: 1000 }, (_, i) => i % 2 === 0 ? 1 : -1);
    values[35] = -9;
    const input = waveformDrawInput([values]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, input.view, 100, 150);
    const points = finiteWaveformTrace(context);
    expect(points).toHaveLength(200);
    expect(points.slice(6, 8)).toEqual([[3, 30], [3.5, 150]]);
    expect(points.every((point, i) => i === 0 || point[0] > points[i - 1]![0])).toBe(true);
  });

  it("retains full resolution at equality and emits equal extrema only once above it", () => {
    for (const count of [4, 5]) {
      const input = waveformDrawInput([Array<number>(count).fill(0)]), context = waveformDrawContext();
      prepareWaveform(context.ctx, input.samples, input.header);
      drawWaveform(context.ctx, input.samples, input.header, input.view, 2, 150);
      expect(finiteWaveformTrace(context).map(point => point[0])).toEqual(count === 4 ? [0, 0.5, 1, 1.5] : [0, 3 * (2 / 5)]);
    }
  });

  it("uses fractional half-open columns and retains the right crossing neighbor", () => {
    const input = waveformDrawInput([[-10, 5, -2, 1, 4, -3, 2, 0, 4, 9, -60, 60]]);
    const header = { ...input.header, samplingFrequency: 8,
      channels: [{ ...input.header.channels[0]!, timeOffsetSeconds: -0.125 }] };
    const context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, header);
    drawWaveform(context.ctx, input.samples, header, { ...input.view, timeSpan: 1 }, 2.5, 150);
    expect(finiteWaveformTrace(context)).toEqual([
      [0, 85], [0.3125, 92], [1.25, 93], [1.5625, 88], [2.1875, 86], [2.5, 81],
    ]);
  });

  it("breaks at original NaNs both within and between selected columns without extra vertices", () => {
    const values = Array<number>(16).fill(0);
    values[1] = -5; values[2] = NaN; values[3] = 2; values[7] = NaN; values[9] = -4; values[10] = 3;
    const input = waveformDrawInput([values]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, input.view, 2, 160);
    expect(context.traces().flatMap(stroke => stroke.points)).toEqual([
      ["M", 0.125, 160], ["M", 0.375, 48], ["M", 1.125, 144], ["L", 1.25, 32],
    ]);
  });

  it("scans padding in both outside-neighbor intervals", () => {
    const input = waveformDrawInput([[-10, NaN, -2, 1, 4, -3, 2, 0, NaN, 9, -60, 60]]);
    const header = { ...input.header, samplingFrequency: 8,
      channels: [{ ...input.header.channels[0]!, timeOffsetSeconds: -0.0625 }] };
    const context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, header);
    drawWaveform(context.ctx, input.samples, header, { ...input.view, timeSpan: 1 }, 2.5, 150);
    expect(context.traces().flatMap(stroke => stroke.points)).toEqual([
      ["M", -0.15625, 100], ["M", 0.46875, 92], ["L", 0.78125, 89],
      ["L", 1.09375, 86], ["L", 1.40625, 93], ["L", 2.03125, 90], ["M", 2.65625, 81],
    ]);
  });

  it("keeps a crossing segment when no sample centre lies inside the viewport", () => {
    const input = waveformDrawInput([[-1, 1]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    drawWaveform(context.ctx, input.samples, input.header, { ...input.view, timeStart: 0.2, timeSpan: 0.2 }, 100, 150);
    expect(context.traces().flatMap(stroke => stroke.points)).toEqual([["M", -100, 150], ["L", 400, 30]]);
  });

  it("uses each channel's original global indices and reuses prepared storage on redraw", () => {
    const input = waveformDrawInput([Array<number>(10).fill(1), Array<number>(10).fill(-1)]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    const measured = context.measured.length;
    for (let repeat = 0; repeat < 2; repeat += 1) {
      const before = context.traces().length;
      drawWaveform(context.ctx, input.samples, input.header, input.view, 2, 300);
      // Observe ordered subpaths, independently of stroke-call grouping.
      expect(context.traces().slice(before).flatMap(stroke => stroke.points)).toEqual([
        ["M", 0, 90], ["L", 1, 90], ["M", 0, 300], ["L", 1, 300],
      ]);
    }
    expect(context.measured).toHaveLength(measured);
  });
});

describe("waveform draw completion authority", () => {
  it("returns true only after a completed normal or all-hidden draw", () => {
    const input = waveformDrawInput([[-1, 0, 1]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    expect(drawWaveform(context.ctx, input.samples, input.header, input.view, 300, 150)).toBe(true);
    expect(context.state.globalAlpha).toBe(0.4);
    expect(drawWaveform(context.ctx, input.samples, input.header, { ...input.view, visible: [false] }, 300, 150)).toBe(true);
  });
  it("returns false for invalid view and nonrepresentable time axis without canvas writes", () => {
    const input = waveformDrawInput([[-1, 0, 1]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    const before = context.calls.length;
    expect(drawWaveform(context.ctx, input.samples, input.header, { ...input.view, timeSpan: 0 }, 300, 150)).toBe(false);
    expect(drawWaveform(context.ctx, input.samples, input.header, { ...input.view, timeSpan: 3e-308 }, 800, 150)).toBe(false);
    expect(context.calls).toHaveLength(before); expect(context.fills).toEqual([]);
  });
});


describe("shared waveform preflight without canvas operations", () => {
  it("exports the shared leaf preflight through the existing public barrel", () => {
    expect(publicPreflightWaveform).toBe(preflightWaveform);
  });
  it("admits prepared geometry without methods or property writes then preserves the existing trace gold", () => {
    const input = waveformDrawInput([[-500, 0, 500]]), context = waveformDrawContext();
    const view = { ...input.view, amplitudeScale: 2, amplitudeOffset: 10 };
    prepareWaveform(context.ctx, input.samples, input.header);
    const before = context.calls.length, measured = context.measured.length;
    expect(preflightWaveform(context.ctx, input.samples, input.header, view, 300, 150)).toBe(true);
    expect(context.calls).toHaveLength(before); expect(context.measured).toHaveLength(measured);
    expect(drawWaveform(context.ctx, input.samples, input.header, view, 300, 150)).toBe(true);
    expect(finiteWaveformTrace(context)).toEqual([[0, 200], [100, 80], [200, -40]]);
    expect(context.measured).toHaveLength(measured);
  });

  it("rejects structural preparation mismatches before any context operation", () => {
    const input = waveformDrawInput([[-1, 0, 1]]), context = waveformDrawContext();
    const before = context.calls.length;
    expect(() => preflightWaveform(context.ctx, input.samples, input.header, input.view, 300, 150)).toThrow(WaveformRecordError);
    expect(context.calls).toHaveLength(before);
    prepareWaveform(context.ctx, input.samples, input.header);
    const preparedCalls = context.calls.length;
    expect(() => preflightWaveform(context.ctx, new Float32Array(input.samples), input.header, input.view, 300, 150)).toThrow(WaveformRecordError);
    expect(() => preflightWaveform(context.ctx, input.samples, { ...input.header }, input.view, 300, 150)).toThrow(WaveformRecordError);
    expect(context.calls).toHaveLength(preparedCalls);
  });

  it("shares finite-scalar geometry refusals with draw and fully replans after failed preparation", () => {
    const input = waveformDrawInput([[-500, 0, 500]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    const before = context.calls.length;
    // Each input scalar is finite/positive. The derived xFactor overflows,
    // or the transformed amplitude extrema overflow, before canvas access.
    for (const view of [{ ...input.view, timeSpan: 3e-308 }, { ...input.view, amplitudeScale: 1e308 }]) {
      expect(preflightWaveform(context.ctx, input.samples, input.header, view, 800, 150)).toBe(false);
      expect(drawWaveform(context.ctx, input.samples, input.header, view, 800, 150)).toBe(false);
      expect(context.calls).toHaveLength(before);
    }
    const valid = { ...input.view, amplitudeScale: 2, amplitudeOffset: 10 };
    expect(preflightWaveform(context.ctx, input.samples, input.header, valid, 600, 150)).toBe(true);
    expect(context.calls).toHaveLength(before);
    expect(drawWaveform(context.ctx, input.samples, input.header, valid, 300, 150)).toBe(true);
    expect(finiteWaveformTrace(context)).toEqual([[0, 200], [100, 80], [200, -40]]);
  });

  it("preserves all-hidden admission even when unused xFactor overflows", () => {
    const input = waveformDrawInput([[-1, 0, 1]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    const before = context.calls.length;
    const view = { ...input.view, visible: [false], timeSpan: 3e-308, showGrid: false };
    expect(preflightWaveform(context.ctx, input.samples, input.header, view, 800, 150)).toBe(true);
    expect(context.calls).toHaveLength(before);
    expect(drawWaveform(context.ctx, input.samples, input.header, view, 800, 150)).toBe(true);
    expect(context.fills[0]).toMatchObject({ colour: "#000000", alpha: 1, args: [0, 0, 800, 150] });
  });

  it("draw captures each scalar once through its shared preflight", () => {
    const input = waveformDrawInput([[-500, 0, 500]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    let reads = 0;
    const view = { ...input.view, amplitudeOffset: 10, get amplitudeScale() { reads += 1; return reads === 1 ? 2 : 3; } };
    expect(drawWaveform(context.ctx, input.samples, input.header, view, 300, 150)).toBe(true);
    expect(reads).toBe(1);
    expect(finiteWaveformTrace(context)).toEqual([[0, 200], [100, 80], [200, -40]]);
  });
  it("retains the matching plan when a view getter replaces preparation synchronously", () => {
    const input = waveformDrawInput([[-500, 0, 500]]), context = waveformDrawContext();
    prepareWaveform(context.ctx, input.samples, input.header);
    let replaced = false;
    const view = { ...input.view, amplitudeScale: 2, amplitudeOffset: 10, get timeStart() {
      if (!replaced) {
        replaced = true;
        // Caller reentry installs another preparation, not a draw-loop scan.
        prepareWaveform(context.ctx, input.samples, input.header);
      }
      return 0;
    } };
    expect(drawWaveform(context.ctx, input.samples, input.header, view, 300, 150)).toBe(true);
    expect(replaced).toBe(true);
    expect(finiteWaveformTrace(context)).toEqual([[0, 200], [100, 80], [200, -40]]);
    const before = context.traces().length;
    expect(drawWaveform(context.ctx, input.samples, input.header,
      { ...input.view, amplitudeScale: 2, amplitudeOffset: 10 }, 300, 150)).toBe(true);
    expect(context.traces().slice(before).flatMap(stroke => stroke.points)).toEqual([
      ["M", 0, 200], ["L", 100, 80], ["L", 200, -40],
    ]);
  });

});
