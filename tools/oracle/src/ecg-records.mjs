// The F-288 ECG record set, and the composer for the cornerstone-side-only
// records. Moved verbatim out of the driver (tools/oracle/src/ecg.mjs) into
// this side-effect-free module so the record set can be built without a
// browser: the driver imports it, and the guard catalogue's probe imports it
// the same way (scripts/guards/catalogue.py, entry oracle.ecg-records).
//
// Records come from the shared module the browser tests import, so both sides
// of every row consume the same bytes. R3b (two groups whose group items
// differ) and R11 (a nonzero Channel Time Skew) are cornerstone-side only and
// are composed here from that module's exported element helpers, because the
// plan's rulings require the composer with no variation to reproduce
// waveform(0, 'Base', {}) byte for byte and each record to carry only its own
// option. Every expected value beside a record below is hand-computed from
// the cited pinned source, never read from an implementation output.

import { Buffer } from "node:buffer";

import {
  el,
  longEl,
  refusalCases,
  sequence,
  traceWaveform,
  u16,
  u32,
  waveform,
} from "../../../examples/folder-viewer/tests/browser/waveform-records.mjs";

/**
 * Reproduces `waveform(0, 'Base', {})` from the shared module byte for byte
 * when called with no variation, with only the caller's own option added
 * otherwise. The group shape and the file preamble cite the `waveform` body
 * in waveform-records.mjs, which cites PS3.3 C.10.9.1.7: 501 samples, three
 * channels, one SS16 word each, stored 0 at sample 0, 1000 at sample 500 and
 * 500 elsewhere. `timeSkew` adds only (003A,0214) on every channel item.
 * `groups` replaces the one group with the given list of final-sample values,
 * one group per value: each group stores its value at sample 500 and 500
 * elsewhere, so R3b's group two keeps the 500 plateau and its final sample is
 * 250, which is how R3b makes "first group" observable.
 */
function composeRecord({ timeSkew = null, groups = null } = {}) {
  const sop = "1.2.840.10008.5.1.4.1.1.9.1.2";
  const uid = "2.25.2656000";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    el(2, 2, "UI", sop),
    el(2, 3, "UI", uid),
    el(2, 0x10, "UI", "1.2.840.10008.1.2.1"),
    el(2, 0x12, "UI", "2.25.265"),
  ]);
  const groupOf = (finalSample) => {
    const definitions = ["I", "II", "III"].map((label) =>
      Buffer.concat([
        el(0x3a, 0x203, "SH", label),
        el(0x3a, 0x21a, "US", u16(16)),
        el(0x3a, 0x210, "DS", "0.001"),
        el(0x3a, 0x212, "DS", "1"),
        el(0x3a, 0x213, "DS", "0"),
        sequence(0x3a, 0x211, [
          Buffer.concat([
            el(8, 0x100, "SH", "mV"),
            el(8, 0x102, "SH", "UCUM"),
            el(8, 0x104, "LO", "millivolt"),
          ]),
        ]),
        ...(timeSkew === null ? [] : [el(0x3a, 0x214, "DS", timeSkew)]),
      ]),
    );
    const data = Buffer.alloc(3006);
    for (let sample = 0; sample < 501; sample++) {
      for (let lane = 0; lane < 3; lane++) {
        const offset = 2 * (sample * 3 + lane);
        data.writeInt16LE(
          sample === 0 ? 0 : sample === 500 ? finalSample : 500,
          offset,
        );
      }
    }
    return Buffer.concat([
      el(0x3a, 5, "US", u16(3)),
      el(0x3a, 0x10, "UL", u32(501)),
      el(0x3a, 0x1a, "DS", "500"),
      sequence(0x3a, 0x200, definitions),
      el(0x5400, 0x1004, "US", u16(16)),
      el(0x5400, 0x1006, "CS", "SS"),
      longEl(0x5400, 0x1010, "OW", data),
    ]);
  };
  const groupItems = groups ? groups.map(groupOf) : [groupOf(1000)];
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    el(2, 0, "UL", u32(meta.length)),
    meta,
    el(8, 0x16, "UI", sop),
    el(8, 0x18, "UI", uid),
    el(8, 0x60, "CS", "ECG"),
    el(8, 0x103e, "LO", "Base"),
    el(0x20, 0xd, "UI", "2.25.265600"),
    el(0x20, 0xe, "UI", "2.25.2656100"),
    sequence(0x5400, 0x100, groupItems),
  ]);
}

function recordsByName() {
  const byTitle = Object.fromEntries(
    refusalCases.map((entry) => [entry.title, entry]),
  );
  const refusal = (title, index) =>
    waveform(index, byTitle[title].title, byTitle[title].options);
  const records = [
    {
      id: "R1",
      title: "Trace synthetic",
      bytes: traceWaveform(false),
      fileFields: { sensitivity: "0.001", baseline: "0", stored500: true },
      showcase:
        "waveform.mjs asserts three lanes, the .5mV plateau at laneTop + .6h, the label row and the empty fault",
    },
    {
      id: "R0",
      title: "Base",
      bytes: waveform(0, "Base", {}),
      fileFields: { sensitivity: "0.001", baseline: "0", stored500: true },
      showcase:
        "waveform-refusals.mjs draws this builder with no options as the valid recovery record",
    },
    {
      id: "R2",
      title: "Caliper synthetic",
      bytes: traceWaveform(true),
      fileFields: { sensitivity: "0.002", baseline: "-1.5", stored1000AtSample0: true },
      showcase:
        "waveform.mjs asserts the caliper reads 1 s, 2 mV from stored 1000 at sensitivity 0.002 over baseline -1.5",
    },
    {
      id: "R3",
      title: "Two groups",
      bytes: refusal("Two groups", 4),
      fileFields: { groups: 2, identical: true },
      showcase: "waveform-refusals.mjs refuses this record as waveform-groups",
    },
    {
      id: "R3b",
      title: "Two differing groups",
      bytes: composeRecord({ groups: [1000, 250] }),
      fileFields: { groups: 2, identical: false },
      showcase: null,
    },
    {
      id: "R4",
      title: "Truncated samples",
      bytes: refusal("Truncated samples", 1),
      fileFields: { extraBytes: -2 },
      showcase:
        "waveform-refusals.mjs refuses this record as waveform-truncated",
    },
    {
      id: "R5",
      title: "Extra samples",
      bytes: refusal("Extra samples", 2),
      fileFields: { extraBytes: 2 },
      showcase: "waveform-refusals.mjs refuses this record as waveform-extra",
    },
    {
      id: "R6",
      title: "Zero groups",
      bytes: refusal("Zero groups", 3),
      fileFields: { groups: 0 },
      showcase: "waveform-refusals.mjs refuses this record as waveform-groups",
    },
    {
      id: "R7",
      title: "Unsupported sample width",
      bytes: refusal("Unsupported sample width", 8),
      fileFields: { bits: 32 },
      showcase:
        "waveform-refusals.mjs refuses this record as waveform-interpretation",
    },
    {
      id: "R8",
      title: "Respiratory class",
      bytes: refusal("Respiratory class", 6),
      fileFields: { sop: "1.2.840.10008.5.1.4.1.1.9.6.1" },
      showcase: "waveform-refusals.mjs refuses this record as waveform-class",
    },
    {
      id: "R9",
      title: "General thirty two bit class",
      bytes: refusal("General thirty two bit class", 7),
      fileFields: { sop: "1.2.840.10008.5.1.4.1.1.9.1.4" },
      showcase: "waveform-refusals.mjs refuses this record as waveform-class",
    },
    {
      id: "R10",
      title: "Both skew forms",
      bytes: refusal("Both skew forms", 5),
      fileFields: { bothSkews: true, skew: "0" },
      showcase: "waveform-refusals.mjs refuses this record as waveform-skew",
    },
    {
      id: "R11",
      title: "Nonzero time skew",
      bytes: composeRecord({ timeSkew: "0.1" }),
      fileFields: { skew: "0.1", samples: 50, frequency: 500 },
      showcase: null,
    },
  ];
  // A duplicate id across records would alias two instances in the metadata
  // store (the plan's state table), so the record set is refused before the
  // run rather than measured wrong.
  const ids = new Set(records.map((record) => record.id));
  if (ids.size !== records.length) {
    throw new Error("record ids are not unique");
  }
  return records;
}

export { composeRecord, recordsByName };
