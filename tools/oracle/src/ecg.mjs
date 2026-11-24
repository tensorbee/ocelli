// The F-288 ECG comparison driver. Builds the F-265 synthetic records in a
// temporary directory, passes their bytes to a headless Chromium page running
// the pinned 5.8.2 packages (tools/oracle/page/ecg.html), drives the ECG
// viewport per record, and writes one JSON observation per record to
// tools/oracle/out/ecg-comparison.json.
//
// Records come from the shared module the browser tests import, so both sides
// of every row consume the same bytes. R0 is recorded unchanged as the
// comparison base. R3b (two groups whose group items differ) and R11 (a
// nonzero Channel Time Skew) are cornerstone-side only and are composed here
// from the module's exported element helpers, because the plan's rulings
// require the composer with no variation to reproduce waveform(0, 'Base', {})
// byte for byte and each record to carry only its own option.
//
// R1 runs first and is the positive control (AC1): every other row is
// reported only from a run in which AC1 passed on that same run. Every
// expected value beside a record below is hand-computed from the cited pinned
// source, never read from an implementation output.

import { Buffer } from "node:buffer";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

import { utilities } from "@cornerstonejs/metadata";

import { PAGE_DIST } from "../build-page.mjs";
import { serveDirectory } from "./server.mjs";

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

const PIN = "5.8.2";
const CANVAS_WIDTH = 600;
const CANVAS_HEIGHT = 600;

// ---------------------------------------------------------------------------
// The composer for the cornerstone-side-only records
// ---------------------------------------------------------------------------

/**
 * Reproduces `waveform(0, 'Base', {})` from the shared module byte for byte
 * when called with no variation, with only the caller's own option added
 * otherwise. The group shape and the file preamble cite the `waveform` body
 * in waveform-records.mjs, which cites PS3.3 C.10.9.1.7: 501 samples, three
 * channels, one SS16 word each, stored 0 at sample 0, 1000 at sample 500 and
 * 500 elsewhere. `timeSkew` adds only (003A,0214) on every channel item.
 * `groups` replaces the one group with the given list of plateau values, one
 * group per value, which is how R3b makes "first group" observable.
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
  const groupOf = (plateau) => {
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
          sample === 0 ? 0 : sample === 500 ? plateau : 500,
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

// ---------------------------------------------------------------------------
// Hand-computed lane geometry, from the pinned 5.8.2 source
// ---------------------------------------------------------------------------

/**
 * The lane layout of the legacy ECG draw for one record, hand-derived from
 * the pinned source. The chain: `ecgWidth = ceil(samples * 150 /
 * samplingFrequency)` (RenderingEngine/ECGViewport.js `setEcg`, with
 * ECG_SECONDS_WIDTH = 150 at ECGUtilities.js line 2); `computeChannelScale`
 * (RenderingEngine/ECGViewport.js lines 224 to 242), where the canvas aspect
 * is offsetHeight / offsetWidth, the target total height is ecgWidth times
 * that aspect, ECG_CHANNEL_SPACING = 5 (ECGUtilities.js line 3) is reserved
 * per channel and `channelScale = heightPerChannel / (maxRange * 1.25)`;
 * `computeECGHeight` (ECGUtilities.js lines 87 to 94) and
 * `computeECGChannelLayouts` (lines 96 to 113), where each channel's
 * itemHeight is (max - min) * channelScale * 1.25 and its baseline is the
 * accumulated yOffset plus min * channelScale; `refreshRenderValues`
 * (RenderingEngine/ECGViewport.js lines 334 to 353), whose
 * worldToCanvasRatio is offsetWidth / ecgWidth unless the height fit binds;
 * and the getTransform mapping (lines 355 to 371), which puts a world y at
 * canvas y = ratio * world + (canvasHeight - drawHeight) / 2 for the centred
 * draw with devicePixelRatio 1.
 *
 * Every record here has min 0 per channel (computeECGMinMax,
 * ECGUtilities.js lines 50 to 62, starts min and max at 0), so a channel's
 * baseline is its accumulated yOffset alone.
 */
function legacyLayout({ samples, frequency, ranges }) {
  const ecgWidth = Math.ceil((samples * 150) / frequency);
  const canvasAspect = CANVAS_HEIGHT / CANVAS_WIDTH;
  const targetTotalHeight = ecgWidth * canvasAspect;
  const spacing = 5;
  const heightPerChannel =
    (targetTotalHeight - spacing * ranges.length) / ranges.length;
  const maxRange = Math.max(1, ...ranges);
  const channelScale = heightPerChannel / (maxRange * 1.25);
  const itemHeights = ranges.map((range) => range * channelScale * 1.25);
  const ecgHeight =
    itemHeights.reduce((sum, itemHeight) => sum + itemHeight + spacing, 0) || 1;
  let ratio = CANVAS_WIDTH / ecgWidth;
  if (ecgHeight * ratio > CANVAS_HEIGHT) {
    ratio = CANVAS_HEIGHT / ecgHeight;
  }
  const drawHeight = Math.floor(ecgHeight * ratio);
  const yOffsetCanvas = (CANVAS_HEIGHT - drawHeight) / 2;
  let yOffset = 0;
  const baselines = [];
  for (const itemHeight of itemHeights) {
    yOffset += itemHeight + spacing;
    baselines.push(yOffset * ratio + yOffsetCanvas);
  }
  return {
    ecgWidth,
    ecgHeight,
    channelScale,
    ratio,
    itemHeights: itemHeights.map((itemHeight) => itemHeight * ratio),
    baselines,
    // A stored-500 plateau sits 500 * channelScale above the baseline and a
    // stored-1000 spike 1000 * channelScale above it (drawECGTraces,
    // ECGUtilities.js line 195: y = baseline - data[index] * channelScale).
    plateau: baselines.map((baseline) => baseline - 500 * channelScale * ratio),
    spike: baselines.map((baseline) => baseline - 1000 * channelScale * ratio),
  };
}

// The standard records all draw the same layout at 600 by 600 device pixels:
// three channels of range 1000. The cited hand values this must reproduce,
// for the 501-sample 500 Hz record: baselines at 200, 400 and 600, a stored
// 500 plateau 72 pixels above each baseline and a stored 1000 spike 144
// pixels above, which are 0.4 and 0.8 of the 180 pixel item height.
function standardLayout() {
  return legacyLayout({ samples: 501, frequency: 500, ranges: [1000, 1000, 1000] });
}

// ---------------------------------------------------------------------------
// Scan interpretation
// ---------------------------------------------------------------------------

/**
 * Consecutive rows above a threshold, clustered into bands. Each band is
 * {first, last, center}. The stroke widths are world units scaled by the
 * recorded worldToCanvasRatio (the ctx transform scales lineWidth), so the
 * 1 world px trace is about 4 device rows and the 2 world px baseline about
 * 8, and a band's center approximates the stroke's world line.
 */
function bands(rows, metric, width, threshold, gap = 2) {
  const hit = [];
  rows.forEach((row, y) => {
    if (row[metric] >= threshold) {
      hit.push(y);
    }
  });
  const groups = [];
  for (const y of hit) {
    const last = groups[groups.length - 1];
    if (last && y - last.last <= gap) {
      last.last = y;
    } else {
      groups.push({ first: y, last: y });
    }
  }
  return groups.map((group) => ({
    first: group.first,
    last: group.last,
    center: (group.first + group.last) / 2,
  }));
}

function baselineBands(scan) {
  // The 2 world px baseline stroke spans its lane's full width
  // (drawECGTraces, ECGUtilities.js lines 181 to 188), so half the row is
  // baseline brown even where the bottom stroke row sits on the canvas edge.
  // Where the trace runs along the baseline (R2's whole trace), the white
  // stroke splits the brown band for the ~4 device rows it covers, so the
  // bands merge across a gap up to that width.
  return bands(scan.rows, "brown", scan.width, scan.width * 0.5, 8);
}

function traceBands(scan, baselineBands_) {
  // White trace bands at or above four fifths of the width are plateau
  // bands; rows within 2 of a baseline band are excluded because the trace
  // runs along the baseline wherever the stored value is 0 (R2's whole
  // trace, every record's sample 0).
  const near = (y) =>
    baselineBands_.some((band) => y >= band.first - 2 && y <= band.last + 2);
  return bands(scan.rows, "white", scan.width, scan.width * 0.8).filter(
    (band) => !near(band.first) && !near(band.last),
  );
}

function labelBands(scan) {
  return bands(scan.rows, "yellow", scan.width, 3);
}

function within(measured, expected, tolerance) {
  return Math.abs(measured - expected) <= tolerance;
}

/**
 * One baseline assertion. The measured band's first row is the stroke top,
 * one world px (the recorded ratio, half of lineWidth 2) above the world
 * line, so the expected band first is baseline - ratio. For the third lane
 * the band is clipped by the canvas edge (the content always fills the
 * canvas height by construction), which this same rule measures correctly
 * through the visible top row.
 */
function baselinesMatch(scan, measuredBands, expectedBaselines, ratio) {
  const detail = {
    expectedBandFirsts: expectedBaselines.map((baseline) => round2(baseline - ratio)),
    measuredBands: measuredBands.map((band) => ({ first: band.first, last: band.last })),
  };
  const pass =
    measuredBands.length === expectedBaselines.length &&
    expectedBaselines.every((baseline, index) =>
      within(measuredBands[index].first, baseline - ratio, 1.5),
    );
  return { pass, detail };
}

function plateausMatch(measuredBands, expectedPlateaus) {
  const detail = {
    expectedCenters: expectedPlateaus.map(round2),
    measuredBands: measuredBands.map((band) => ({ first: band.first, last: band.last })),
  };
  const pass =
    measuredBands.length === expectedPlateaus.length &&
    expectedPlateaus.every((plateau, index) =>
      within(measuredBands[index].center, plateau, 1.5),
    );
  return { pass, detail };
}

// ---------------------------------------------------------------------------
// Deep diff of two naturalised datasets (the R11 isolation assertion)
// ---------------------------------------------------------------------------

function isBytes(value) {
  return (
    value instanceof ArrayBuffer ||
    (typeof ArrayBuffer !== "undefined" &&
      ArrayBuffer.isView &&
      ArrayBuffer.isView(value))
  );
}

function bytesEqual(a, b) {
  const viewA = a instanceof ArrayBuffer ? new Uint8Array(a) : new Uint8Array(a.buffer, a.byteOffset, a.byteLength);
  const viewB = b instanceof ArrayBuffer ? new Uint8Array(b) : new Uint8Array(b.buffer, b.byteOffset, b.byteLength);
  return viewA.length === viewB.length && viewA.every((byte, index) => byte === viewB[index]);
}

function diffPaths(a, b, path = "", out = []) {
  if (isBytes(a) || isBytes(b)) {
    if (!isBytes(a) || !isBytes(b) || !bytesEqual(a, b)) {
      out.push({ path, a: isBytes(a) ? "bytes" : a, b: isBytes(b) ? "bytes" : b });
    }
    return out;
  }
  if (Array.isArray(a) || Array.isArray(b)) {
    const lengthA = a?.length ?? 0;
    const lengthB = b?.length ?? 0;
    if (lengthA !== lengthB) {
      out.push({ path: `${path}.length`, a: lengthA, b: lengthB });
    }
    const total = Math.max(lengthA, lengthB);
    for (let index = 0; index < total; index++) {
      diffPaths(a?.[index], b?.[index], `${path}[${index}]`, out);
    }
    return out;
  }
  if (a && b && typeof a === "object" && typeof b === "object") {
    const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
    for (const key of [...keys].sort()) {
      diffPaths(a[key], b[key], path ? `${path}.${key}` : key, out);
    }
    return out;
  }
  if (a !== b) {
    out.push({ path, a, b });
  }
  return out;
}

// ---------------------------------------------------------------------------
// The record set
// ---------------------------------------------------------------------------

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
  const ids = new Set(records.map((record) => record.id));
  if (ids.size !== records.length) {
    throw new Error("record ids are not unique");
  }
  return records;
}

// ---------------------------------------------------------------------------
// The checks
// ---------------------------------------------------------------------------

function checkStandardDraw(checks, record, entry, passName) {
  const expected = standardLayout();
  const scan = entry.legacy?.scan;
  if (!scan) {
    checks.push({ ac: passName, record: record.id, pass: false, detail: "no legacy scan" });
    return;
  }
  const baselines = baselineBands(scan);
  const plateaus = traceBands(scan, baselines);
  const ratio = entry.legacy?.geometry?.renderRatio ?? expected.ratio;
  const baselineCheck = baselinesMatch(scan, baselines, expected.baselines, ratio);
  const plateauCheck = plateausMatch(plateaus, expected.plateau);
  checks.push({
    ac: passName,
    record: record.id,
    pass:
      baselineCheck.pass &&
      plateauCheck.pass &&
      scan.sentinel === 0 &&
      entry.outcome === "drawn",
    detail: {
      baselines: baselineCheck.detail,
      plateaus: plateauCheck.detail,
      sentinel: scan.sentinel,
      outcome: entry.outcome,
      geometry: entry.legacy?.geometry,
    },
  });
}

function round2(value) {
  return Math.round(value * 100) / 100;
}

function buildChecks(record, entry) {
  const checks = [];
  const expected = standardLayout();

  if (record.id === "R1") {
    // AC1, the positive control. Three lanes, full-duration traces, the
    // stored-500 plateau 0.4 of the item height above each baseline, the
    // same fraction the showcase's calibrated lane shows (waveform.mjs reads
    // the plateau at laneTop + .6h, so 0.4h above the lane bottom), and the
    // fallback names "Channel 1" to "Channel 3": the builders write the
    // names as Channel Label (003A,0203) and no Channel Source Sequence, so
    // buildEcgModuleFromInstance yields an empty codeMeaning
    // (ecgFromInstance.js lines 117 to 119) and loadECGWaveform falls back to
    // `Channel ${index + 1}` (ECGUtilities.js lines 24 to 26).
    checkStandardDraw(checks, record, entry, "AC1");
    const names = entry.legacy?.visibleChannels?.map((channel) => channel.name);
    checks.push({
      ac: "AC1 channel names",
      record: record.id,
      pass: JSON.stringify(names) === JSON.stringify(["Channel 1", "Channel 2", "Channel 3"]),
      detail: { measured: names },
    });
    const texts = entry.legacy?.labels?.map((label) => label.text);
    checks.push({
      ac: "AC1 drawn labels",
      record: record.id,
      pass: JSON.stringify(texts) === JSON.stringify(["Channel 1", "Channel 2", "Channel 3"]),
      detail: { measured: texts },
    });
    const scan = entry.legacy?.scan;
    const baselineBands_ = scan ? baselineBands(scan) : [];
    const plateaus = scan ? traceBands(scan, baselineBands_) : [];
    const labels = scan ? labelBands(scan) : [];
    // The item height is measured from the drawn label: drawECGLabels puts
    // the text baseline at (yOffset - itemHeight + fontSize) in world
    // coordinates (ECGUtilities.js lines 204 to 205) with fontSize 14 device
    // pixels (line 203: 14 / worldToCanvasRatio, drawn through the ratio), so
    // itemHeight = baseline - labelY + 14, with the baseline measured as the
    // band's stroke top plus the recorded ratio.
    const ratio = entry.legacy?.geometry?.renderRatio ?? expected.ratio;
    const baselineMeasured = baselineBands_[0].first + ratio;
    const itemHeight = baselineMeasured - (entry.legacy?.labels?.[0]?.py ?? 0) + 14;
    const fraction = (baselineMeasured - plateaus[0].center) / itemHeight;
    checks.push({
      ac: "AC1 plateau fraction",
      record: record.id,
      pass: Math.abs(fraction - 0.4) <= 0.02,
      detail: {
        measured: round2(fraction),
        baseline: round2(baselineMeasured),
        plateau: round2(plateaus[0].center),
        labelPy: entry.legacy?.labels?.[0]?.py ?? null,
        itemHeight: round2(itemHeight),
        showcaseHalf: "0.4 of the lane, the same fraction waveform.mjs reads at laneTop + .6h",
      },
    });
    checks.push({
      ac: "AC1 full duration",
      record: record.id,
      pass: labels.length === 3,
      detail: { measuredLabelRows: labels.map(round2) },
    });
  }

  if (record.id === "R1" || record.id === "R2") {
    // AC2. The CALIBRATION module is the fixed synthesized region
    // (ecgFromInstance.js lines 192 to 220): physicalDeltaY 0.001,
    // physicalDeltaX 1 / samplingFrequency = 1/500 = 0.002, the region bounds
    // from numberOfWaveformSamples and ECG_AMPLITUDE_INDEX_SIZE = 65536 with
    // the reference pixel at 32768. R2's own file calibration is sensitivity
    // 0.002 with baseline -1.5, so the module does not match the file.
    const calibration = entry.calibration;
    const pass =
      calibration !== null &&
      calibration.physicalDeltaY === 0.001 &&
      calibration.physicalDeltaX === 0.002 &&
      calibration.regionLocationMaxX1 === 501 &&
      calibration.regionLocationMaxY1 === 65535 &&
      calibration.referencePixelY0 === 32768;
    checks.push({
      ac: "AC2 calibration module",
      record: record.id,
      pass,
      detail: {
        measured: calibration,
        fileFields: record.fileFields,
        namedDifference:
          "the module is fixed at physicalDeltaY 0.001 and ignores the file's own sensitivity and baseline",
      },
    });
  }

  if (record.id === "R2") {
    // AC3. R2 draws raw: the stored-1000 spike reaches 0.8 of the item
    // height above the baseline (1000 of 1000 * 1.25) and the rest of the
    // trace lies on the baseline, with no -1.5 shift. The spike sits at the
    // trace start, so its rows carry a handful of white pixels, not a
    // full-width plateau; no white-dominant row may exist outside the
    // baseline windows.
    const scan = entry.legacy?.scan;
    const waveformData = entry.legacy?.waveformData;
    const dataOk =
      waveformData?.channels?.length === 3 &&
      waveformData.channels.every(
        (channel) =>
          channel.max === 1000 &&
          channel.first === 1000 &&
          channel.mid === 0 &&
          channel.length === 501 &&
          channel.min === 0,
      );
    checks.push({
      ac: "AC3 raw value array",
      record: record.id,
      pass: dataOk,
      detail: {
        measured: waveformData?.channels?.map((channel) => ({
          min: channel.min,
          max: channel.max,
          first: channel.first,
          mid: channel.mid,
        })),
        namedDifference:
          "the value array is the uncalibrated stored words, not any calibrated form",
      },
    });
    if (scan) {
      const baselineBands_ = baselineBands(scan);
      const plateaus = traceBands(scan, baselineBands_);
      const spikes = expected.spike;
      const spikeRows = scan.rows
        .map((row, y) => ({ row, y }))
        .filter(({ row }) => row.white >= 1 && row.white <= 15)
        .map(({ y }) => y);
      const spikesOk = expected.baselines.every((baseline, index) =>
        spikeRows.some((y) => within(y, spikes[index], 2)),
      );
      checks.push({
        ac: "AC3 spike position",
        record: record.id,
        pass: spikesOk && plateaus.length === 0 && baselineBands_.length === 3,
        detail: {
          measuredSpikeRows: spikeRows,
          expectedSpikes: spikes.map(round2),
          measuredPlateaus: plateaus.map((band) => band.center),
          measuredBaselines: baselineBands_.map((band) => band.first),
          namedDifference: "the draw applies no baseline shift and no sensitivity",
        },
      });
    }
  }

  if (record.id === "R3" || record.id === "R3b") {
    // AC4. Both two-group records load and draw one group of three lanes at
    // the standard plateau: R3 repeats one identical group buffer, R3b's
    // groups differ (group two at plateau 250), so "first group" and not
    // "some one group" is the measured claim (ecgFromInstance.js line 108
    // reads groups[0]). R3b is cornerstone-side only, so the showcase half
    // is R3's waveform-groups refusal.
    checkStandardDraw(checks, record, entry, "AC4");
  }

  if (record.id === "R4") {
    // AC5. The missing word is channel III's sample 500, not one per
    // channel: channels I and II keep their final stored 1000, channel III
    // has data[500] === 0 and max 500, and its item height halves with the
    // range (ECGUtilities.js line 98), which moves the third baseline and
    // plateau. The interleaved walk stops before byte offset 3004
    // (ecgFromInstance.js lines 17 and 22, the zero-filled Int16Array at
    // line 19), where the showcase refuses waveform-truncated.
    const waveformData = entry.legacy?.waveformData;
    const dataOk =
      waveformData?.channels?.length === 3 &&
      waveformData.channels[0].max === 1000 &&
      waveformData.channels[0].mid === 1000 &&
      waveformData.channels[1].max === 1000 &&
      waveformData.channels[1].mid === 1000 &&
      waveformData.channels[2].max === 500 &&
      waveformData.channels[2].mid === 0 &&
      waveformData.channels.every((channel) => channel.length === 501);
    checks.push({
      ac: "AC5 channel data",
      record: record.id,
      pass: dataOk,
      detail: {
        measured: waveformData?.channels?.map((channel) => ({
          max: channel.max,
          mid: channel.mid,
          length: channel.length,
        })),
        namedDifference:
          "the missing word is the last word of channel III only, with no surfaced refusal",
      },
    });
    const truncated = legacyLayout({ samples: 501, frequency: 500, ranges: [1000, 1000, 500] });
    const scan = entry.legacy?.scan;
    if (scan) {
      const baselines = baselineBands(scan);
      const plateaus = traceBands(scan, baselines);
      const ratio = entry.legacy?.geometry?.renderRatio ?? truncated.ratio;
      const baselineCheck = baselinesMatch(scan, baselines, truncated.baselines, ratio);
      const plateauCheck = plateausMatch(plateaus, truncated.plateau);
      checks.push({
        ac: "AC5 half lane",
        record: record.id,
        pass: baselineCheck.pass && plateauCheck.pass,
        detail: {
          baselines: baselineCheck.detail,
          plateaus: plateauCheck.detail,
          itemHeights: truncated.itemHeights.map(round2),
        },
      });
    }
  }

  if (record.id === "R5") {
    // AC6. The extra word is ignored and the draw is unchanged from R0's
    // geometry: 501 samples, channel lengths 501, no surfaced refusal, where
    // the showcase refuses waveform-extra.
    const waveformData = entry.legacy?.waveformData;
    checks.push({
      ac: "AC6 channel lengths",
      record: record.id,
      pass: waveformData?.channels?.every((channel) => channel.length === 501) === true,
      detail: {
        measured: waveformData?.channels?.map((channel) => channel.length),
      },
    });
    checkStandardDraw(checks, record, entry, "AC6 draw unchanged from R0");
  }

  if (record.id === "R6") {
    // AC7. Zero groups fails to load: loadECGWaveform throws
    // `[ECG] No ECG waveform data for <id>` (ECGUtilities.js lines 15 to 17).
    // The recorded module is NOT null: buildEcgModuleFromInstance returns
    // null (ecgFromInstance.js lines 106 to 107) and the provider returns
    // next(...) (line 188), the ecg tag module provider, which maps the
    // module's tag values into lower-camel keys and carries no
    // waveformData. Measured on the pinned package in node and in the page
    // alike, that module carries modality, seriesDescription and sopClassUID
    // (the study and instance tags resolve only where the tag registration
    // reached them), so the check asserts the lower-camel tag module shape
    // and records the exact keys. Both viewers refuse, with different
    // mechanisms.
    const moduleKeys = entry.ecgModule?.keys ?? [];
    const lowerCamel = moduleKeys.every(
      (key) => key.length > 0 && key[0] === key[0].toLowerCase(),
    );
    const pass =
      entry.outcome === "refused" &&
      typeof entry.error === "string" &&
      entry.error === `[ECG] No ECG waveform data for ${entry.imageId}` &&
      entry.ecgModule !== null &&
      entry.ecgModule.hasWaveformData === false &&
      moduleKeys.length > 0 &&
      lowerCamel &&
      moduleKeys.includes("sopClassUID");
    checks.push({
      ac: "AC7 refusal",
      record: record.id,
      pass,
      detail: {
        outcome: entry.outcome,
        error: entry.error,
        moduleKeys,
        sopClassUID: entry.ecgModule?.sopClassUID,
        namedDifference:
          "the showcase refuses waveform-groups by name, the reference throws a loader message",
      },
    });
  }

  if (record.id === "R7") {
    // AC8. The unsupported sample form is a silent empty draw:
    // convertBuffer returns [] with no warning (ecgFromInstance.js line 33),
    // loadECGWaveform substitutes an empty Int16Array(0) per channel
    // (ECGUtilities.js line 27) and the visible-channel filter drops every
    // channel whose data is empty (lines 82 to 84). No warning, no throw,
    // every channel data length 0 and an empty lane scan. The console
    // capture is scoped to this render call and expected empty; the ready()
    // init console output is a header field.
    const waveformData = entry.legacy?.waveformData;
    const scan = entry.legacy?.scan;
    const emptyScan =
      scan !== undefined &&
      scan.rows.every((row) => row.white === 0 && row.brown === 0 && row.yellow === 0);
    checks.push({
      ac: "AC8 silent empty draw",
      record: record.id,
      pass:
        entry.outcome === "drawn" &&
        waveformData?.channels?.every((channel) => channel.length === 0) === true &&
        emptyScan &&
        (entry.console ?? []).length === 0,
      detail: {
        outcome: entry.outcome,
        channelLengths: waveformData?.channels?.map((channel) => channel.length),
        emptyScan,
        console: entry.console,
        namedDifference:
          "the showcase refuses waveform-interpretation by name, the reference draws nothing and says nothing",
      },
    });
  }

  if (record.id === "R8" || record.id === "R9") {
    // AC9. Storage classes outside the five admitted ones load and draw
    // through the setEcg entry with no storage-class check on that path (no
    // (0008,0016) read in buildEcgModuleFromInstance, ecgFromInstance.js
    // lines 103 to 179); isEcgInstance admits exactly five classes
    // (displayset/isEcgInstance.js lines 1 to 9) and is false for both. The
    // showcase refuses waveform-class for both.
    checkStandardDraw(checks, record, entry, "AC9 draw");
    checks.push({
      ac: "AC9 class check off the path",
      record: record.id,
      pass: entry.isEcgInstance === false,
      detail: {
        measuredIsEcgInstance: entry.isEcgInstance,
        sop: record.fileFields.sop,
      },
    });
  }

  if (record.id === "R10" || record.id === "R11") {
    // AC10. Neither skew tag is read on the measured path (ecgFromInstance.js
    // lines 103 to 189 carry neither (003A,0214) nor (003A,0215)), so R10
    // (both skew forms as '0') and R11 (a nonzero (003A,0214) = '0.1', which
    // is 50 samples at 500 Hz, on every channel item) draw exactly like R0.
    // R11 is built by the composer that reproduces R0 byte for byte with only
    // the skew option added, so the equality is not vacuous. The showcase
    // refuses waveform-skew when both forms are present.
    checkStandardDraw(checks, record, entry, "AC10 draw unchanged from R0");
  }

  if (record.id === "R1" && entry.ecgNext) {
    // AC11. The ECG_NEXT pass draws the same three lanes through
    // CanvasECGRenderPath, and getImageData reports dimensions
    // [501, 65536, 3] with scalarData an empty Int16Array(0)
    // (GenericViewport/ECG/ECGViewport.js lines 196 to 227). The legacy
    // getImageData (RenderingEngine/ECGViewport.js lines 391 to 425) has no
    // scalarData field. The recorded viewport type is the constructed class's
    // own type, so a remap to ECGViewportLegacyAdapter cannot pass silently.
    const next = entry.ecgNext;
    const nextScan = next.scan;
    const nextBaselines = baselineBands(nextScan);
    const nextPlateaus = traceBands(nextScan, nextBaselines);
    const nextRatio = next.geometry?.renderRatio ?? expected.ratio;
    const baselineCheck = baselinesMatch(nextScan, nextBaselines, expected.baselines, nextRatio);
    const plateauCheck = plateausMatch(nextPlateaus, expected.plateau);
    checks.push({
      ac: "AC11 next draw",
      record: record.id,
      pass: baselineCheck.pass && plateauCheck.pass && nextScan.sentinel === 0,
      detail: {
        type: next.type,
        constructorName: next.constructorName,
        baselines: baselineCheck.detail,
        plateaus: plateauCheck.detail,
      },
    });
    const volume = next.imageData;
    const volumeOk =
      JSON.stringify(volume?.dimensions) === JSON.stringify([501, 65536, 3]) &&
      volume?.hasScalarData === true &&
      volume?.scalarDataLength === 0 &&
      volume?.scalarDataType === "Int16Array";
    const legacyVolume = entry.legacy?.imageData;
    checks.push({
      ac: "AC11 fake volume",
      record: record.id,
      pass: volumeOk && legacyVolume?.hasScalarData === false,
      detail: {
        next: volume,
        legacy: legacyVolume,
        namedDifference:
          "the fake volume getImageData carries no samples on either class and sits below the floor",
      },
    });
  }

  return checks;
}

// ---------------------------------------------------------------------------
// The run
// ---------------------------------------------------------------------------

async function main() {
  const failures = [];
  const fail = (message) => {
    failures.push(message);
    process.stderr.write(`${message}\n`);
  };

  // Before the run: the composer with no variation is byte-equal to the
  // shared builder's R0, and R11 naturalises to R0's dataset except for
  // ChannelTimeSkew 0.1 on the three channel items (pass 4's executed check).
  const composed = composeRecord();
  const reference = waveform(0, "Base", {});
  if (Buffer.compare(composed, reference) !== 0) {
    fail(`composer is not byte-equal to waveform(0, 'Base', {}): ${composed.length} vs ${reference.length}`);
  }
  let r11Diff = [];
  try {
    const naturalR0 = await utilities.naturalizePart10Buffer(new Uint8Array(reference));
    const naturalR11 = await utilities.naturalizePart10Buffer(
      new Uint8Array(composeRecord({ timeSkew: "0.1" })),
    );
    r11Diff = diffPaths(naturalR0, naturalR11);
    // The naturalised WaveformSequence may be an object rather than an
    // array for a single group item, so the path is matched on the channel
    // item tail.
    const skewDiffs = r11Diff.filter((entry) =>
      /ChannelDefinitionSequence\[\d\]\.ChannelTimeSkew$/.test(entry.path),
    );
    const indices = new Set(
      skewDiffs.map((entry) => Number(/ChannelDefinitionSequence\[(\d)\]/.exec(entry.path)[1])),
    );
    const diffOk =
      r11Diff.length === 3 &&
      skewDiffs.length === 3 &&
      indices.size === 3 &&
      skewDiffs.every(
        (entry) => entry.a === undefined && Number(entry.b) === 0.1,
      );
    if (!diffOk) {
      fail(`R11 naturalisation diff is not exactly the three ChannelTimeSkew paths: ${JSON.stringify(r11Diff)}`);
    }
  } catch (error) {
    fail(`R11 naturalisation diff failed to run: ${String(error?.message ?? error)}`);
  }

  const records = recordsByName();
  let directory;
  let browser;
  let server;
  const consoleMessages = [];
  const header = {
    runDate: new Date().toISOString(),
    pin: PIN,
    driverCommand: "node tools/oracle/src/ecg.mjs",
    recordSet: records.map((record) => record.id),
    composerByteEqualToR0: Buffer.compare(composed, reference) === 0,
    composerBytes: composed.length,
    r11NaturalisationDiff: r11Diff,
    readyConsole: [],
    versions: null,
  };
  const entries = [];
  const checks = [];
  try {
    directory = await mkdtemp(join(tmpdir(), "ocelli-f288-ecg-"));
    for (const record of records) {
      const path = join(directory, `${record.id}.dcm`);
      await writeFile(path, record.bytes);
      const size = record.bytes.length;
      if (size === 0) {
        fail(`record ${record.id} is empty`);
      }
    }

    server = await serveDirectory(PAGE_DIST);
    browser = await chromium.launch({ args: ["--force-device-scale-factor=1"] });
    const context = await browser.newContext({
      deviceScaleFactor: 1,
      viewport: { width: CANVAS_WIDTH + 20, height: CANVAS_HEIGHT * 2 + 20 },
    });
    const page = await context.newPage();
    page.setDefaultTimeout(30000);
    page.on("console", (message) => {
      consoleMessages.push({ type: message.type(), text: message.text() });
    });
    page.on("pageerror", (error) => {
      consoleMessages.push({ type: "pageerror", text: String(error?.message ?? error) });
    });

    await page.goto(`${server.origin}/ecg.html`, { waitUntil: "load" });
    // The loaded flag as a string, the way run.mjs waits for its pages: this
    // arrow's source runs in the browser, and the driver file grants no
    // browser globals for no-undef to keep that boundary visible.
    await page.waitForFunction("window.__oracleEcgLoaded === true", null, {
      timeout: 60000,
    });
    const readyMark = consoleMessages.length;
    const ready = await page.evaluate(
      (setup) => globalThis.__oracleEcg.ready(setup),
      {
        width: CANVAS_WIDTH,
        height: CANVAS_HEIGHT,
        wasmBasePath: `${server.origin}/wasm/`,
      },
    );
    header.readyConsole = consoleMessages.slice(0, readyMark);
    header.versions = ready.versions;
    if (ready.versions.cornerstoneCore !== PIN || ready.versions.metadataPackage !== PIN) {
      fail(`page versions are not the pinned ${PIN}: ${JSON.stringify(ready.versions)}`);
    }

    for (const [index, record] of records.entries()) {
      const mark = consoleMessages.length;
      const entry = await page.evaluate(
        (request) => globalThis.__oracleEcg.render(request),
        {
          id: record.id,
          base64: record.bytes.toString("base64"),
          runNext: record.id === "R1",
        },
      );
      entry.console = consoleMessages.slice(mark);
      entry.title = record.title;
      entry.showcase = record.showcase;
      entry.fileFields = record.fileFields;
      entries.push(entry);
      checks.push(...buildChecks(record, entry));

      if (record.id === "R1") {
        // The positive control gate: no later row is reported from a run in
        // which AC1 failed.
        const ac1 = checks.filter((check) => check.ac.startsWith("AC1"));
        if (ac1.some((check) => !check.pass)) {
          const output = { header, records: entries, checks };
          await writeComparison(output);
          for (const check of ac1) {
            if (!check.pass) {
              fail(`AC1 positive control failed: ${check.ac} ${JSON.stringify(check.detail)}`);
            }
          }
          process.exitCode = 1;
          return;
        }
      }
      if (index === records.length - 1) {
        break;
      }
    }

    for (const check of checks) {
      if (!check.pass) {
        fail(`check failed: ${check.ac} on ${check.record}: ${JSON.stringify(check.detail)}`);
      }
    }
    const refused = entries.filter((entry) => entry.outcome !== "drawn");
    if (refused.length !== 1 || refused[0].id !== "R6") {
      fail(`exactly R6 may be refused, got: ${refused.map((entry) => entry.id).join(", ") || "none"}`);
    }
    const output = { header, records: entries, checks };
    await writeComparison(output);
    if (failures.length > 0) {
      process.exitCode = 1;
    } else {
      process.stdout.write(
        `F-288 ECG comparison: ${entries.length} records, ${checks.length} checks, all passed. Wrote tools/oracle/out/ecg-comparison.json\n`,
      );
    }
  } finally {
    try {
      if (browser) {
        await browser.close();
      }
    } finally {
      if (directory) {
        await rm(directory, { recursive: true, force: true });
      }
      if (server) {
        await server.close();
      }
    }
  }
}

async function writeComparison(output) {
  // Anchored at this file, so the run writes the same path from any working
  // directory: tools/oracle/out/ecg-comparison.json, gitignored.
  const here = fileURLToPath(new URL(".", import.meta.url));
  const outDirectory = join(here, "..", "out");
  await mkdir(outDirectory, { recursive: true });
  await writeFile(
    join(outDirectory, "ecg-comparison.json"),
    `${JSON.stringify(output, null, 2)}\n`,
  );
}

await main();
