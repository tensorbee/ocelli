import { describe, expect, it } from "vitest";

import dcmjs from "dcmjs";

import { contentTree, readKeyObjects, readTid1500Groups, type ContentItem, type DocumentReference } from "@ocelli/core";

import {
  SAVED_KINDS,
  buildDocuments,
  changedGroups,
  froundPoints,
  groupToMark,
  markToGroup,
  markToRecord,
  markToRecordGroup,
  marksToRecord,
  recordGroupToMark,
  notePartialReports,
  rememberReport,
  stableTracking,
  TRACKING_PREFIX,
  placeDocuments,
  readDocument,
  type Mark,
  type MarkImage,
  type MarkPoint,
} from "./mark-documents.mjs";

// F-215. Every Graphic Data value below is hand computed from PS3.3 2026d
// Table C.18.6-1, Graphic Data (0070,0022): (column,row) pairs with the
// origin at the top left hand corner of the top left pixel, 0\0, through
// Columns\Rows. Page image coordinates already have that origin, so no 0.5
// is added. Graphic Type is C.18.6.1.2: POLYLINE is closed when its first
// and last vertices are the same, and ELLIPSE gives the major axis
// endpoints then the minor axis endpoints. Graphic Data is FL, PS3.6. The
// group is PS3.16 2026d TID 1410.

const CT = "1.2.840.10008.5.1.4.1.1.2";
const ENHANCED_CT = "1.2.840.10008.5.1.4.1.1.2.1";

type Image = MarkImage;

function image(sopInstance: string, extra: Partial<Image> = {}): Image {
  return {
    key: "file:" + sopInstance + ":" + String(extra.frame ?? 0),
    sopClass: CT,
    sopInstance,
    series: "1.2.3.4.6",
    study: "1.2.3.4.5",
    frame: 0,
    frames: 1,
    columns: 128,
    rows: 96,
    patientName: "Synthetic^Phantom",
    patientId: "SYNTH-1",
    studyDate: "20240102",
    studyTime: "10:15:00",
    accession: "",
    ...extra,
  };
}

const ct = image("1.2.3.4.7");

type Point = MarkPoint;

function mark(type: string, points: Point[], extra: Partial<Mark> = {}): Mark {
  return { type, points, tracking: "2.25.900", ...extra };
}

function region(group: ContentItem | null): ContentItem & { valueType: "SCOORD" } {
  const found = group?.children.find((item) => item.valueType === "SCOORD");
  if (found === undefined || found.valueType !== "SCOORD") {
    throw new Error("expected an image region");
  }
  return found;
}

function flat(group: ContentItem | null): number[] {
  return region(group).points.flat();
}

function lengthReply(source: string, value: number, unit: string): unknown {
  return {
    shape: "length",
    calibration: { source, row_mm: 2, column_mm: 1 },
    length: { value, unit, text: value.toFixed(1) + " " + unit },
  };
}

describe("a mark as a TID 1410 group", () => {
  it("rect_is_a_closed_polyline", () => {
    // AC1. Corners (10,20) and (30,50): the four corners in order, then the
    // first again, column before row.
    const group = markToGroup(mark("rect", [{ x: 10, y: 20 }, { x: 30, y: 50 }]), ct);
    expect(region(group).graphic).toBe("POLYLINE");
    expect(flat(group)).toEqual([10, 20, 30, 20, 30, 50, 10, 50, 10, 20]);
  });

  it("ellipse_major_axis_first", () => {
    // AC2. Box (10,20) to (30,60) is 20 wide and 40 high, so the major axis
    // is vertical. cx = 20, cy = 40. Major (20,20) (20,60), minor (10,40) (30,40).
    const tall = markToGroup(mark("ellipse", [{ x: 10, y: 20 }, { x: 30, y: 60 }]), ct);
    expect(region(tall).graphic).toBe("ELLIPSE");
    expect(flat(tall)).toEqual([20, 20, 20, 60, 10, 40, 30, 40]);
    // Box (10,20) to (50,30) is 40 wide, so the major axis is horizontal.
    // cx = 30, cy = 25.
    const wide = markToGroup(mark("ellipse", [{ x: 10, y: 20 }, { x: 50, y: 30 }]), ct);
    expect(flat(wide)).toEqual([10, 25, 50, 25, 30, 20, 30, 30]);
    // Lead amendment 8. Corners dragged past each other use absolute widths.
    const crossed = markToGroup(mark("ellipse", [{ x: 30, y: 60 }, { x: 10, y: 20 }]), ct);
    expect(flat(crossed)).toEqual([20, 20, 20, 60, 10, 40, 30, 40]);
  });

  it("freeform_is_closed_and_length_is_open", () => {
    const contour = markToGroup(mark("contour", [{ x: 1, y: 2 }, { x: 5, y: 2 }, { x: 3, y: 6 }]), ct);
    expect(region(contour).graphic).toBe("POLYLINE");
    expect(flat(contour)).toEqual([1, 2, 5, 2, 3, 6, 1, 2]);
    const length = markToGroup(mark("length", [{ x: 0, y: 0 }, { x: 30, y: 40 }]), ct);
    expect(region(length).graphic).toBe("POLYLINE");
    expect(flat(length)).toEqual([0, 0, 30, 40]);
  });

  it("length_uses_row_then_column_spacing", () => {
    // AC3 under lead amendment 1. The NUM is the mark's own /measure reply.
    // The local process computes hypot(30 * 1, 40 * 2) = hypot(30, 80)
    // = 85.44003745317531 mm, with column spacing 1 and row spacing 2, and
    // tests/measure.rs holds that arithmetic. Twelve significant digits fit
    // the 16 characters of DS: 85.4400374532.
    const reply = lengthReply("pixel-spacing", Math.hypot(30, 80), "mm");
    const group = markToGroup(mark("length", [{ x: 0, y: 0 }, { x: 30, y: 40 }], { result: reply }), ct);
    const num = group?.children.find((item) => item.valueType === "NUM");
    expect(num).toMatchObject({
      valueType: "NUM",
      relationship: "CONTAINS",
      concept: { scheme: "SCT", value: "410668003", meaning: "Length" },
      number: 85.4400374532,
      unit: "mm",
    });
    // Imager Pixel Spacing corrected by the magnification factor is also mm.
    const imager = markToGroup(
      mark("length", [{ x: 0, y: 0 }, { x: 30, y: 40 }], { result: lengthReply("imager-spacing", 10, "mm") }),
      ct,
    );
    expect(imager?.children.some((item) => item.valueType === "NUM")).toBe(true);
  });

  it("detector_length_has_no_num", () => {
    // AC4. Imager Pixel Spacing alone is a length at the detector, not a
    // patient length, so the group holds the geometry and no NUM. Pixels
    // and a length still measuring get no NUM either.
    for (const result of [
      lengthReply("detector", 85.44, "mm at the detector"),
      lengthReply("uncalibrated", 50, "px"),
      // A detector source is never a patient length, whatever its unit says.
      lengthReply("detector", 85.44, "mm"),
      undefined,
    ]) {
      const group = markToGroup(mark("length", [{ x: 0, y: 0 }, { x: 30, y: 40 }], { result }), ct);
      expect(group?.children.some((item) => item.valueType === "NUM")).toBe(false);
      expect(flat(group)).toEqual([0, 0, 30, 40]);
    }
  });

  it("text_is_point_and_comment", () => {
    // AC7. One POINT and a (121106, DCM, "Comment") TEXT.
    const group = markToGroup(mark("text", [{ x: 5.5, y: 7.25 }], { text: "note" }), ct);
    expect(region(group).graphic).toBe("POINT");
    expect(flat(group)).toEqual([5.5, 7.25]);
    const comment = group?.children.find((item) => item.valueType === "TEXT" && item.concept.value === "121106");
    expect(comment).toMatchObject({ relationship: "CONTAINS", text: "note" });
    const back = groupToMark(group);
    expect(back).toMatchObject({ mark: { type: "text", text: "note", points: [{ x: 5.5, y: 7.25 }] } });
  });

  it("writes the tracking pair and the image it was drawn on", () => {
    const enhanced = image("1.2.3.4.9", { sopClass: ENHANCED_CT, frames: 4, frame: 2 });
    const group = markToGroup(mark("rect", [{ x: 1, y: 1 }, { x: 2, y: 2 }]), enhanced);
    expect(group?.concept.value).toBe("125007");
    expect(group?.children.slice(0, 2)).toMatchObject([
      { relationship: "HAS_OBS_CONTEXT", valueType: "TEXT", concept: { value: "112039" }, text: "ocelli-folder-viewer:rect" },
      { relationship: "HAS_OBS_CONTEXT", valueType: "UIDREF", concept: { value: "112040" }, uid: "2.25.900" },
    ]);
    expect(region(group).concept.value).toBe("111030");
    // A multi-frame object names its frame, counted from 1, PS3.3 C.18.4.
    expect(region(group).children).toMatchObject([
      { relationship: "SELECTED_FROM", valueType: "IMAGE", sopClass: ENHANCED_CT, sopInstance: "1.2.3.4.9", frame: 3 },
    ]);
    const single = markToGroup(mark("rect", [{ x: 1, y: 1 }, { x: 2, y: 2 }]), ct);
    expect("frame" in (region(single).children[0] ?? {})).toBe(false);
  });

  it("does not write a kind it does not save", () => {
    // P1-AC8. A kind the page does not save writes no group. Phase 1
    // saves cobb, bidirectional, arrow and probe, so the refused set is
    // the angle, the ETDRS grid and the drag probe, the three the
    // not-saved sentence names.
    for (const type of ["angle", "etdrs", "dragprobe"]) {
      expect(markToGroup(mark(type, [{ x: 1, y: 1 }, { x: 2, y: 2 }]), ct)).toBeNull();
    }
  });
});

function report(marks: Mark[], target: Image = ct, extra: Record<string, unknown> = {}) {
  return buildDocuments({
    entries: [{ image: target, marks, key: false }],
    predecessors: {},
    contentDate: "20261108",
    contentTime: "093000",
    ...extra,
  });
}

function onlyBytes(built: ReturnType<typeof buildDocuments>, kind: string): Uint8Array {
  const found = built.documents.find((document) => document.kind === kind);
  if (found === undefined) {
    throw new Error("expected a " + kind + " document");
  }
  return found.bytes;
}

describe("documents", () => {
  it("zero_coordinate_survives", () => {
    // AC5. Column 0 is the left edge of the image, not a missing value.
    const built = report([mark("length", [{ x: 0, y: 0 }, { x: 0, y: 40 }])]);
    const read = readTid1500Groups(onlyBytes(built, "sr"));
    const back = groupToMark(read?.groups[0] ?? null);
    expect(back).toMatchObject({ mark: { type: "length", points: [{ x: 0, y: 0 }, { x: 0, y: 40 }] } });
  });

  it("graphic_data_is_fl", () => {
    // AC6. 100.1 has no float32, so it reads back as Math.fround(100.1).
    // After the page keeps that value a second save writes the same numbers.
    const drawn = mark("length", [{ x: 100.1, y: 3 }, { x: 4, y: 5 }]);
    // The group already holds the FL value, so the tree, the bytes and the
    // value read back agree and none of them is a mismatch.
    expect(region(markToGroup(drawn, ct)).points[0]?.[0]).toBe(Math.fround(100.1));
    const first = readTid1500Groups(onlyBytes(report([drawn]), "sr"));
    const point = region(first?.groups[0] ?? null).points[0];
    expect(point?.[0]).toBe(Math.fround(100.1));
    const kept = froundPoints(drawn);
    expect(kept.points[0]?.x).toBe(Math.fround(100.1));
    expect(froundPoints(kept)).toEqual(kept);
    const second = readTid1500Groups(onlyBytes(report([kept]), "sr"));
    expect(second?.groups).toEqual(first?.groups);
  });

  it("writes one SR and one Key Object Selection per study and copies the study", () => {
    const other = image("1.2.9.1", { study: "1.2.9", series: "1.2.9.2", key: "other" });
    const built = buildDocuments({
      entries: [
        { image: ct, marks: [mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }])], key: true },
        { image: other, marks: [mark("text", [{ x: 1, y: 1 }], { text: "a", tracking: "2.25.901" })], key: false },
        { image: image("1.2.3.4.10", { key: "b" }), marks: [mark("angle", [{ x: 1, y: 1 }])], key: false },
      ],
      predecessors: {},
      contentDate: "20261108",
      contentTime: "093000",
    });
    expect(built.failed).toBe("");
    expect(built.documents.map((document) => [document.kind, document.study])).toEqual([
      ["sr", "1.2.3.4.5"],
      ["ko", "1.2.3.4.5"],
      ["sr", "1.2.9"],
    ]);
    expect(built.saved).toEqual({ marks: 2, keyImages: 1 });
    expect(built.unsaved).toEqual({ angle: 1 });
    const keys = readKeyObjects(onlyBytes(built, "ko"));
    expect(keys?.references).toEqual([{ sopClass: CT, sopInstance: "1.2.3.4.7" }]);
    // Lead amendment 8: Study Time is F-212's shown text, written as TM.
    const sr = built.documents[0];
    expect(sr?.reference.sopInstance.startsWith("2.25.")).toBe(true);
    expect(sr?.name).toMatch(/^ocelli-marks-20261108-093000-[0-9]+\.dcm$/u);
  });

  it("does not save a mark on an image with no SOP Instance UID", () => {
    const built = report([mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }])], image("", { key: "x" }));
    expect(built.documents).toEqual([]);
    expect(built.noUid).toBe(1);
  });

  it("names every earlier document of the study as a predecessor", () => {
    const earlier = { series: "2.25.71", sopClass: "1.2.840.10008.5.1.4.1.1.88.34", sopInstance: "2.25.72" };
    const built = report([mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }])], ct, {
      predecessors: { "1.2.3.4.5": [earlier] },
    });
    expect(readTid1500Groups(onlyBytes(built, "sr"))?.predecessors).toEqual(["2.25.72"]);
  });
});

type Placed = ReturnType<typeof placeDocuments>;

function load(built: ReturnType<typeof buildDocuments>[], images: Image[], shown: string[] = []): Placed {
  const documents = built.flatMap((one) =>
    one.documents.map((document) => readDocument(document.name, document.bytes)),
  );
  return placeDocuments(documents, images, new Set(shown));
}

describe("placing loaded documents", () => {
  it("placement_by_sop_instance", () => {
    // AC12. A group lands on the image whose SOP Instance UID and frame it
    // names, wherever that image is in the folder.
    const enhanced = image("1.2.3.4.9", { sopClass: ENHANCED_CT, frames: 3, frame: 1, key: "enhanced:1" });
    const built = buildDocuments({
      entries: [
        { image: ct, marks: [mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }])], key: false },
        { image: enhanced, marks: [mark("length", [{ x: 0, y: 0 }, { x: 9, y: 9 }], { tracking: "2.25.902" })], key: true },
      ],
      predecessors: {},
      contentDate: "20261108",
      contentTime: "093000",
    });
    const folder = [
      image("1.2.3.4.9", { sopClass: ENHANCED_CT, frames: 3, frame: 0, key: "enhanced:0" }),
      image("1.2.3.4.9", { sopClass: ENHANCED_CT, frames: 3, frame: 1, key: "enhanced:1" }),
      image("1.2.3.4.9", { sopClass: ENHANCED_CT, frames: 3, frame: 2, key: "enhanced:2" }),
      { ...ct, key: "moved" },
    ];
    const placed = load([built], folder);
    expect(placed.marks.map((one) => [one.key, one.mark.type, one.mark.tracking])).toEqual([
      ["moved", "rect", "2.25.900"],
      ["enhanced:1", "length", "2.25.902"],
    ]);
    expect(placed.marks[0]?.mark.points).toEqual([{ x: 1, y: 1 }, { x: 4, y: 4 }]);
    expect(placed.keys).toEqual(["enhanced:1"]);
    expect(placed.unplaced).toEqual({});
  });

  it("counts every reason a group is not placed", () => {
    const group = (graphic: string, points: number[][], frame?: number, sopInstance = "1.2.3.4.7"): ContentItem => ({
      relationship: null,
      valueType: "CONTAINER",
      concept: { scheme: "DCM", value: "125007", meaning: "Measurement Group" },
      children: [
        {
          relationship: "CONTAINS",
          valueType: "SCOORD",
          concept: { scheme: "DCM", value: "111030", meaning: "Image Region" },
          graphic: graphic as "POINT",
          points,
          children: [
            {
              relationship: "SELECTED_FROM",
              valueType: "IMAGE",
              concept: { scheme: "DCM", value: "121112", meaning: "Source of Measurement" },
              sopClass: CT,
              sopInstance,
              ...(frame === undefined ? {} : { frame }),
              children: [],
            },
          ],
        },
      ],
    });
    const square = [[1, 1], [5, 1], [5, 5], [1, 1]];
    const groups: ContentItem[] = [
      group("POLYLINE", square, undefined, "1.2.99"), // missing
      group("POLYLINE", square, undefined, "1.2.3.4.20"), // duplicate
      group("POLYLINE", square, undefined, "1.2.3.4.9"), // frameless on a multi-frame object
      group("POLYLINE", [[1, 1], [129, 1], [5, 5], [1, 1]]), // outside, 129 > Columns 128
      group("CIRCLE", [[5, 5], [8, 5]]), // graphic
      group("ELLIPSE", [[0, 0], [10, 10], [10, 0], [0, 10]]), // graphic, axes not parallel to the edges
      {
        relationship: null,
        valueType: "CONTAINER",
        concept: { scheme: "DCM", value: "125007", meaning: "Measurement Group" },
        children: [
          {
            relationship: "CONTAINS",
            valueType: "NUM",
            concept: { scheme: "SCT", value: "410668003", meaning: "Length" },
            number: 12.5,
            unit: "mm",
            children: [],
          },
        ],
      }, // geometry, the F-097 shape
      group("POLYLINE", [[1, 1], [128, 96], [0, 96], [1, 1]]), // placed, at Columns and Rows
    ];
    const documents = [
      {
        name: "a.dcm",
        kind: "sr" as const,
        study: "1.2.3.4.5",
        series: "2.25.1",
        sopClass: "1.2.840.10008.5.1.4.1.1.88.34",
        sopInstance: "2.25.2",
        predecessors: [],
        groups,
        unread: 1,
      },
    ];
    const folder = [
      ct,
      image("1.2.3.4.20", { key: "d1" }),
      image("1.2.3.4.20", { key: "d2" }),
      image("1.2.3.4.9", { frames: 2, frame: 0, key: "m0" }),
      image("1.2.3.4.9", { frames: 2, frame: 1, key: "m1" }),
    ];
    const placed = placeDocuments(documents, folder, new Set());
    expect(placed.unplaced).toEqual({
      missing: 1,
      duplicate: 1,
      frameless: 1,
      outside: 1,
      graphic: 2,
      geometry: 1,
      unread: 1,
    });
    expect(placed.marks).toHaveLength(1);
    expect(placed.marks[0]?.mark.type).toBe("contour");
  });

  it("predecessor_is_skipped", () => {
    // AC13 and lead amendment 3. Save, delete a mark, save again with the
    // first named as a predecessor, then load both: the deleted mark stays
    // gone and the kept one is placed once.
    const kept = mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }], { tracking: "2.25.910" });
    const deleted = mark("rect", [{ x: 6, y: 6 }, { x: 9, y: 9 }], { tracking: "2.25.911" });
    const first = report([kept, deleted]);
    const firstSr = first.documents[0];
    if (firstSr === undefined) {
      throw new Error("expected the first save");
    }
    const second = report([kept], ct, { predecessors: { "1.2.3.4.5": [firstSr.reference] } });
    const placed = load([first, second], [ct]);
    expect(placed.marks.map((one) => one.mark.tracking)).toEqual(["2.25.910"]);
    expect(placed.replaced).toEqual([firstSr.name]);
    // Without the predecessor the same two files give the kept mark once,
    // by its Tracking Unique Identifier, and bring the deleted one back.
    const unlinked = load([first, report([kept])], [ct]);
    expect(unlinked.marks.map((one) => one.mark.tracking).sort()).toEqual(["2.25.910", "2.25.911"]);
    expect(unlinked.repeated).toBe(1);
    // A mark already shown is not added again.
    expect(load([second], [ct], ["2.25.910"]).marks).toEqual([]);
  });

  it("shows the newest Key Object Selection this package wrote", () => {
    // Lead amendment 4. C.17.6.2 has no Predecessor Documents Sequence, so
    // the newest by Content Date and Content Time wins.
    const two = image("1.2.3.4.11", { key: "two" });
    const older = buildDocuments({
      entries: [{ image: ct, marks: [], key: true }],
      predecessors: {},
      contentDate: "20261108",
      contentTime: "093000",
    });
    const newer = buildDocuments({
      entries: [{ image: two, marks: [], key: true }],
      predecessors: {},
      contentDate: "20261108",
      contentTime: "101500",
    });
    const placed = load([newer, older], [ct, two]);
    expect(placed.keys).toEqual(["two"]);
    expect(placed.keyObjects).toEqual([newer.documents[0]?.name]);
    expect(placed.replaced).toEqual([older.documents[0]?.name]);
  });

  it("draws a group another writer made when its graphic is in the table", () => {
    const back = groupToMark({
      relationship: null,
      valueType: "CONTAINER",
      concept: { scheme: "DCM", value: "125007", meaning: "Measurement Group" },
      children: [
        {
          relationship: "CONTAINS",
          valueType: "SCOORD",
          concept: { scheme: "DCM", value: "111030", meaning: "Image Region" },
          graphic: "ELLIPSE",
          points: [[10, 25], [50, 25], [30, 20], [30, 30]],
          children: [
            {
              relationship: "SELECTED_FROM",
              valueType: "IMAGE",
              concept: { scheme: "DCM", value: "121112", meaning: "Source of Measurement" },
              sopClass: CT,
              sopInstance: "1.2.3.4.7",
              children: [],
            },
          ],
        },
      ],
    });
    expect(back).toMatchObject({
      mark: { type: "ellipse", tracking: "", points: [{ x: 10, y: 20 }, { x: 50, y: 30 }] },
    });
  });

  it("reads a file that is not a document as nothing", () => {
    expect(readDocument("x.dcm", new Uint8Array([1, 2, 3]))).toBeNull();
  });

  it("names as predecessors only the reports whose content was read", () => {
    // Review pass 1, N6. Predecessor Documents Sequence lists documents whose
    // content the new one includes, PS3.3 C.17.2.
    const read = report([mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }])]);
    const documents = read.documents.map((document) => readDocument(document.name, document.bytes));
    const unreadable = {
      name: "foreign.dcm",
      kind: "sr" as const,
      study: "1.2.3.4.5",
      series: "2.25.81",
      sopClass: "1.2.840.10008.5.1.4.1.1.88.33",
      sopInstance: "2.25.82",
      predecessors: [],
      groups: [],
      unread: 3,
    };
    const placed = placeDocuments([...documents, unreadable], [ct], new Set());
    expect(placed.predecessors.map((one) => one.reference.sopInstance)).toEqual([read.documents[0]?.reference.sopInstance]);
    expect(placed.predecessors[0]?.study).toBe("1.2.3.4.5");
  });
});

function dictionaryOf(bytes: Uint8Array): unknown {
  const copy = new ArrayBuffer(bytes.byteLength);
  new Uint8Array(copy).set(bytes);
  return dcmjs.data.DicomMessage.readFile(copy).dict;
}

function datasetOf(bytes: Uint8Array): Record<string, unknown> {
  return dcmjs.data.DicomMetaDictionary.naturalizeDataset(dictionaryOf(bytes));
}

function first(value: unknown): Record<string, unknown> {
  const item: unknown = Array.isArray(value) ? value[0] : value;
  if (item === null || typeof item !== "object") {
    throw new Error("expected an item");
  }
  return item as Record<string, unknown>;
}

function list(value: unknown): Record<string, unknown>[] {
  if (Array.isArray(value)) {
    return value as Record<string, unknown>[];
  }
  return value === undefined ? [] : [value as Record<string, unknown>];
}

describe("review pass 1", () => {
  it("saves a study whose every mark was deleted", () => {
    // D2 and lead amendment 3. PS3.16 TID 1500 row 6 may be empty, so the
    // second save is an SR of no groups that names the first, and loading
    // both files places nothing.
    const first = report([mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }])]);
    const firstSr = first.documents[0];
    if (firstSr === undefined) {
      throw new Error("expected the first save");
    }
    const second = buildDocuments({
      entries: [],
      studies: { "1.2.3.4.5": ct },
      predecessors: { "1.2.3.4.5": [firstSr.reference] },
      contentDate: "20261108",
      contentTime: "100000",
    });
    expect(second.documents.map((document) => document.kind)).toEqual(["sr"]);
    expect(second.cleared).toBe(1);
    const placed = load([first, second], [ct]);
    expect(placed.marks).toEqual([]);
    expect(placed.replaced).toEqual([firstSr.name]);
  });

  it("counts the last key image of a study unflagged and writes no Key Object Selection", () => {
    // D2. TID 2010 rows 8 to 10 need at least one reference.
    const built = buildDocuments({
      entries: [{ image: ct, marks: [mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }])], key: false }],
      studies: { "1.2.3.4.5": ct },
      keyStudies: ["1.2.3.4.5"],
      predecessors: {},
      contentDate: "20261108",
      contentTime: "093000",
    });
    expect(built.documents.map((document) => document.kind)).toEqual(["sr"]);
    expect(built.unflagged).toBe(1);
  });

  it("copies the stored Study Time verbatim", () => {
    // D3. PS3.3 C.7.2.1 Study Time, a TM of PS3.5 6.2 with its fraction.
    const built = report([mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }])], image("1.2.3.4.7", { studyTime: "101500.25" }));
    expect(datasetOf(onlyBytes(built, "sr")).StudyTime).toBe("101500.25");
    // A value that is not a TM is written empty, Type 2, rather than refused.
    const odd = report([mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }])], image("1.2.3.4.7", { studyTime: "10:15:00" }));
    const dictionary = dictionaryOf(onlyBytes(odd, "sr"));
    expect(dictionary).toMatchObject({ "00080030": { vr: "TM" } });
    expect(dcmjs.data.DicomMetaDictionary.naturalizeDataset(dictionary).StudyTime).toBeNull();
  });

  it("keeps a foreign Key Object Selection beside Ocelli's even when it is newer", () => {
    // S2. The newest rule is lead amendment 4's, for the Key Object
    // Selections this package wrote, because PS3.3 C.17.6.2 has no
    // Predecessor Documents Sequence. A foreign one is shown whatever its
    // Content Time, and it does not hide Ocelli's.
    const two = image("1.2.3.4.11", { key: "two" });
    const ours = buildDocuments({
      entries: [{ image: ct, marks: [], key: true }],
      predecessors: {},
      contentDate: "20261108",
      contentTime: "093000",
    });
    const theirs = buildDocuments({
      entries: [{ image: two, marks: [], key: true }],
      predecessors: {},
      contentDate: "20261108",
      contentTime: "120000",
    });
    const foreign = theirs.documents.map((document) => {
      const read = readDocument(document.name, document.bytes);
      return read === null || read.kind !== "ko" ? null : { ...read, manufacturer: "Other" };
    });
    const ocelli = ours.documents.map((document) => readDocument(document.name, document.bytes));
    const placed = placeDocuments([...ocelli, ...foreign], [ct, two], new Set());
    expect(placed.keys.sort()).toEqual([ct.key, "two"].sort());
    expect(placed.replaced).toEqual([]);
  });
});

describe("review pass 2", () => {
  it("counts an unflagged key image only for a study in this folder", () => {
    // D4. A Key Object Selection saved for a study of an earlier folder says
    // nothing about this one.
    const other = image("9.9.9.1", { study: "9.9.9", series: "9.9.9.2", key: "other" });
    const built = buildDocuments({
      entries: [{ image: other, marks: [mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }])], key: false }],
      studies: { "9.9.9": other },
      keyStudies: ["1.2.3.4.5"],
      predecessors: {},
      contentDate: "20261108",
      contentTime: "093000",
    });
    expect(built.unflagged).toBe(0);
  });

  it("does not replace a report whose marks this folder could not place", () => {
    // D5, by the predecessor rule alone. PS3.3 C.17.2: a predecessor is a
    // document whose content the new one includes. A report read in a folder
    // that lacks the image its mark is on was not included, so it is never
    // named, a save there writes nothing, and the whole study still shows
    // the mark.
    const elsewhere = image("1.2.3.4.30", { key: "elsewhere" });
    const saved = report([mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }], { tracking: "2.25.930" })], elsewhere);
    const documents = saved.documents.map((document) => readDocument(document.name, document.bytes));
    const partial = placeDocuments(documents, [ct], new Set());
    expect(partial.marks).toEqual([]);
    expect(partial.unplaced).toEqual({ missing: 1 });
    expect(partial.predecessors).toEqual([]);
    const save = buildDocuments({
      entries: [],
      studies: { "1.2.3.4.5": ct },
      predecessors: {},
      contentDate: "20261108",
      contentTime: "100000",
    });
    expect(save.documents).toEqual([]);
    // Review pass 3, D3. Beside it, a report placed whole and then cleared:
    // the empty report names only that one, so the partial report is not
    // replaced, and the whole study shows its mark and not the deleted one.
    const deleted = report([mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }], { tracking: "2.25.931" })]).documents[0];
    if (deleted === undefined) {
      throw new Error("expected a report");
    }
    const mixed = buildDocuments({
      entries: [],
      studies: { "1.2.3.4.5": ct },
      predecessors: { "1.2.3.4.5": [deleted.reference] },
      contentDate: "20261108",
      contentTime: "100000",
    });
    expect(mixed.documents.map((document) => document.kind)).toEqual(["sr"]);
    const empty = mixed.documents[0];
    if (empty === undefined) {
      throw new Error("expected the empty report");
    }
    const emptyRead = readDocument(empty.name, empty.bytes);
    expect(emptyRead?.kind === "sr" ? emptyRead.predecessors : null).toEqual([deleted.reference.sopInstance]);
    const all = [...documents, readDocument(deleted.name, deleted.bytes), emptyRead];
    const back = placeDocuments(all, [ct, elsewhere], new Set());
    expect(back.marks.map((one) => one.mark.tracking)).toEqual(["2.25.930"]);
    const whole = placeDocuments(documents, [ct, elsewhere], new Set());
    expect(whole.marks.map((one) => one.mark.tracking)).toEqual(["2.25.930"]);
  });

  it("writes no second empty report when the only reports read were empty", () => {
    // A save with nothing to save after an empty report has nothing new to say.
    const first = report([mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }])]);
    const firstSr = first.documents[0];
    if (firstSr === undefined) {
      throw new Error("expected the first save");
    }
    const cleared = buildDocuments({
      entries: [],
      studies: { "1.2.3.4.5": ct },
      predecessors: { "1.2.3.4.5": [firstSr.reference] },
      contentDate: "20261108",
      contentTime: "100000",
    });
    const emptySr = cleared.documents[0];
    if (emptySr === undefined) {
      throw new Error("expected the empty report");
    }
    const read = placeDocuments([readDocument(emptySr.name, emptySr.bytes)], [ct], new Set());
    expect(read.predecessors).toEqual([{ study: "1.2.3.4.5", reference: emptySr.reference, empty: true }]);
    const again = buildDocuments({
      entries: [],
      studies: { "1.2.3.4.5": ct },
      predecessors: { "1.2.3.4.5": read.predecessors.map((one) => ({ ...one.reference, empty: one.empty })) },
      contentDate: "20261108",
      contentTime: "110000",
    });
    expect(again.documents).toEqual([]);
  });
});

describe("review pass 4", () => {
  it("counts a report placed only in part as kept when a delete all is saved", () => {
    // D3. A report placed only in part is never a predecessor, PS3.3 C.17.2,
    // so a delete all does not replace it and its marks come back. The save
    // counts it, so the status line can say so.
    const elsewhere = image("1.2.3.4.30", { key: "elsewhere" });
    const part = buildDocuments({
      entries: [
        { image: elsewhere, marks: [mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }], { tracking: "2.25.940" })], key: false },
        { image: ct, marks: [mark("length", [{ x: 0, y: 0 }, { x: 9, y: 9 }], { tracking: "2.25.941" })], key: false },
      ],
      studies: { "1.2.3.4.5": ct },
      predecessors: {},
      contentDate: "20261108",
      contentTime: "090000",
    }).documents[0];
    const wholeReport = report([mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }], { tracking: "2.25.942" })]).documents[0];
    if (part === undefined || wholeReport === undefined) {
      throw new Error("expected two reports");
    }
    const documents = [readDocument(part.name, part.bytes), readDocument(wholeReport.name, wholeReport.bytes)];
    const placed = placeDocuments(documents, [ct], new Set());
    expect(placed.marks.map((one) => one.mark.tracking)).toEqual(["2.25.941", "2.25.942"]);
    expect(placed.partial).toEqual([{ study: "1.2.3.4.5", sopInstance: part.reference.sopInstance, reference: part.reference }]);
    expect(placed.predecessors.map((one) => one.reference.sopInstance)).toEqual([wholeReport.reference.sopInstance]);
    const cleared = buildDocuments({
      entries: [],
      studies: { "1.2.3.4.5": ct },
      predecessors: { "1.2.3.4.5": placed.predecessors.map((one) => one.reference) },
      partialReports: { "1.2.3.4.5": [part.reference.sopInstance] },
      contentDate: "20261108",
      contentTime: "100000",
    });
    expect(cleared.documents.map((document) => document.kind)).toEqual(["sr"]);
    expect(cleared.kept).toBe(1);
    // Once the same report is placed whole it is a predecessor, so not kept.
    const later = buildDocuments({
      entries: [],
      studies: { "1.2.3.4.5": ct },
      predecessors: { "1.2.3.4.5": [wholeReport.reference, part.reference] },
      partialReports: { "1.2.3.4.5": [part.reference.sopInstance] },
      contentDate: "20261108",
      contentTime: "110000",
    });
    expect(later.kept).toBe(0);
    // A study not in this folder is not counted.
    const elsewhereStudy = buildDocuments({
      entries: [],
      studies: {},
      predecessors: {},
      partialReports: { "1.2.3.4.5": [part.reference.sopInstance] },
      contentDate: "20261108",
      contentTime: "110000",
    });
    expect(elsewhereStudy.kept).toBe(0);
  });
});

describe("review pass 5", () => {
  const elsewhere = image("1.2.3.4.30", { key: "elsewhere" });

  /** A report with a rectangle on an image not in the folder and a length on `ct`. */
  function partReport(tracking: string, time: string) {
    const built = buildDocuments({
      entries: [
        { image: elsewhere, marks: [mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }], { tracking: tracking + "1" })], key: false },
        { image: ct, marks: [mark("length", [{ x: 0, y: 0 }, { x: 9, y: 9 }], { tracking: tracking + "2" })], key: false },
      ],
      studies: { "1.2.3.4.5": ct },
      predecessors: {},
      contentDate: "20261108",
      contentTime: time,
    }).documents[0];
    if (built === undefined) {
      throw new Error("expected a report");
    }
    return built;
  }

  function asRecord(map: Map<string, Map<string, DocumentReference>>): Record<string, string[]> {
    return Object.fromEntries(Array.from(map, ([study, reports]) => [study, Array.from(reports.keys())]));
  }

  it("does not count a partial report a later document replaces", () => {
    // D1. Q names P in Predecessor Documents Sequence, PS3.3 C.17.2, so a
    // later read of P and Q shows Q and not P, and P's marks do not come
    // back. P is placed in part and Q, which holds P's length alone, is
    // placed whole. A save after reading both keeps nothing.
    const p = partReport("2.25.95", "090000");
    const q = buildDocuments({
      entries: [{ image: ct, marks: [mark("length", [{ x: 0, y: 0 }, { x: 9, y: 9 }], { tracking: "2.25.952" })], key: false }],
      studies: { "1.2.3.4.5": ct },
      predecessors: { "1.2.3.4.5": [p.reference] },
      contentDate: "20261108",
      contentTime: "100000",
    }).documents[0];
    if (q === undefined) {
      throw new Error("expected Q");
    }
    // Review pass 6, N1. A second partial report of the study, which Q does
    // not name, stays recorded.
    const other = partReport("2.25.99", "091500");
    const session = new Map<string, Map<string, DocumentReference>>();
    const named = new Set<string>();
    const first = placeDocuments([p, other].map((report) => readDocument(report.name, report.bytes)), [ct], new Set(), named);
    notePartialReports(session, first, named);
    expect(asRecord(session)).toEqual({ "1.2.3.4.5": [p.reference.sopInstance, other.reference.sopInstance] });
    const second = placeDocuments([readDocument(q.name, q.bytes)], [ct], new Set(), named);
    expect(second.named).toEqual([p.reference.sopInstance]);
    notePartialReports(session, second, named);
    const save = buildDocuments({
      entries: [],
      studies: { "1.2.3.4.5": ct },
      predecessors: {},
      partialReports: asRecord(session),
      contentDate: "20261108",
      contentTime: "110000",
    });
    expect(save.kept).toBe(1);
    expect(asRecord(session)).toEqual({ "1.2.3.4.5": [other.reference.sopInstance] });
  });

  /** P, a partial report, and Q, which holds P's length alone and names P. */
  function replacedPair() {
    const p = partReport("2.25.95", "090000");
    const q = buildDocuments({
      entries: [{ image: ct, marks: [mark("length", [{ x: 0, y: 0 }, { x: 9, y: 9 }], { tracking: "2.25.952" })], key: false }],
      studies: { "1.2.3.4.5": ct },
      predecessors: { "1.2.3.4.5": [p.reference] },
      contentDate: "20261108",
      contentTime: "100000",
    }).documents[0];
    if (q === undefined) {
      throw new Error("expected Q");
    }
    return { p, q };
  }

  it("does not count a partial report read after the document that replaces it", () => {
    // Review pass 6, D1. Q, which names P, is read first, then P in a later
    // read. Q replaces P whatever order the page read them in, PS3.3 C.17.2,
    // so P is not placed and not kept.
    const { p, q } = replacedPair();
    const session = new Map<string, Map<string, DocumentReference>>();
    const named = new Set<string>();
    notePartialReports(session, placeDocuments([readDocument(q.name, q.bytes)], [ct], new Set(), named), named);
    const second = placeDocuments([readDocument(p.name, p.bytes)], [ct], new Set(), named);
    expect(second.replaced).toEqual([p.name]);
    notePartialReports(session, second, named);
    const save = buildDocuments({
      entries: [],
      studies: { "1.2.3.4.5": ct },
      predecessors: {},
      partialReports: asRecord(session),
      contentDate: "20261108",
      contentTime: "110000",
    });
    expect(save.kept).toBe(0);
    expect(asRecord(session)).toEqual({});
  });

  it("does not place a report read after the document that replaces it, even whole", () => {
    // Review pass 6, D1. With every image of P in the folder, P read after Q
    // would place P's rectangle again. Q replaces P, so it does not.
    const { p, q } = replacedPair();
    const named = new Set<string>();
    const session = new Map<string, Map<string, DocumentReference>>();
    const first = placeDocuments([readDocument(q.name, q.bytes)], [ct, elsewhere], new Set(), named);
    notePartialReports(session, first, named);
    const shown = new Set(first.marks.map((one) => one.mark.tracking));
    const second = placeDocuments([readDocument(p.name, p.bytes)], [ct, elsewhere], shown, named);
    expect(second.marks).toEqual([]);
    expect(second.replaced).toEqual([p.name]);
  });

  it("counts each partial report of a study", () => {
    // N1. Two reports placed in part are two reports kept.
    const one = partReport("2.25.97", "090000");
    const two = partReport("2.25.98", "091000");
    const session = new Map<string, Map<string, DocumentReference>>();
    notePartialReports(session, placeDocuments([one, two].map((report) => readDocument(report.name, report.bytes)), [ct], new Set()));
    const save = buildDocuments({
      entries: [],
      studies: { "1.2.3.4.5": ct },
      predecessors: {},
      partialReports: asRecord(session),
      contentDate: "20261108",
      contentTime: "110000",
    });
    expect(save.kept).toBe(2);
  });
});

describe("review pass 7", () => {
  const elsewhere = image("1.2.3.4.30", { key: "elsewhere" });

  /** P, a rectangle off `ct` and a length on it. Q, P's length alone, naming P. R, Q's length, naming Q. */
  function chain() {
    const p = buildDocuments({
      entries: [
        { image: elsewhere, marks: [mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }], { tracking: "2.25.971" })], key: false },
        { image: ct, marks: [mark("length", [{ x: 0, y: 0 }, { x: 9, y: 9 }], { tracking: "2.25.972" })], key: false },
      ],
      studies: { "1.2.3.4.5": ct },
      predecessors: {},
      contentDate: "20261108",
      contentTime: "090000",
    }).documents[0];
    if (p === undefined) {
      throw new Error("expected P");
    }
    const naming = (previous: typeof p, time: string) => {
      const next = buildDocuments({
        entries: [{ image: ct, marks: [mark("length", [{ x: 0, y: 0 }, { x: 9, y: 9 }], { tracking: "2.25.972" })], key: false }],
        studies: { "1.2.3.4.5": ct },
        predecessors: { "1.2.3.4.5": [previous.reference] },
        contentDate: "20261108",
        contentTime: time,
      }).documents[0];
      if (next === undefined) {
        throw new Error("expected a report");
      }
      return next;
    };
    const q = naming(p, "100000");
    return { p, q, r: naming(q, "110000") };
  }

  function read(document: { name: string; bytes: Uint8Array }) {
    return readDocument(document.name, document.bytes);
  }

  /** The page's record of the documents to name in the next save, by study, as `rememberDocument` keeps it. */
  function remember(record: Map<string, DocumentReference[]>, study: string, reference: DocumentReference) {
    const list = record.get(study) || [];
    if (!list.some((one) => one.sopInstance === reference.sopInstance)) list.push(reference);
    record.set(study, list);
  }

  it("names a report it skipped as replaced in the next save", () => {
    // D1. Q is read, then P with every image present. P is not placed,
    // because Q replaces it, PS3.3 C.17.2, so the next save names P as well
    // as Q, which Table C.17-2 allows for content included through Q. After
    // every mark is deleted and saved, P with the saved file alone shows
    // nothing, as the page showed.
    const { p, q } = chain();
    const named = new Set<string>();
    const record = new Map<string, DocumentReference[]>();
    const images = [ct, elsewhere];
    for (const document of [q, p]) {
      const placed = placeDocuments([read(document)], images, new Set(), named);
      notePartialReports(new Map(), placed, named);
      for (const one of placed.predecessors) remember(record, one.study, one.reference);
    }
    // Every mark shown was deleted by the user, which is Q's length.
    const save = buildDocuments({
      entries: [],
      studies: { "1.2.3.4.5": ct },
      predecessors: Object.fromEntries(record),
      contentDate: "20261108",
      contentTime: "120000",
    }).documents[0];
    if (save === undefined) {
      throw new Error("expected the save");
    }
    const saved = read(save);
    expect(saved?.kind === "sr" ? [...saved.predecessors].sort() : null).toEqual([p.reference.sopInstance, q.reference.sopInstance].sort());
    expect(placeDocuments([read(p), saved], images, new Set()).marks).toEqual([]);
  });

  it("names a partial report a later read replaced in the next save", () => {
    // D1, the other order. P is read in part, then Q, which names P. The
    // page drops P from its partial record and still names it next time.
    const { p, q } = chain();
    const named = new Set<string>();
    const partial = new Map<string, Map<string, DocumentReference>>();
    const record = new Map<string, DocumentReference[]>();
    for (const document of [p, q]) {
      const placed = placeDocuments([read(document)], [ct], new Set(), named);
      const removed = notePartialReports(partial, placed, named);
      for (const one of placed.predecessors) remember(record, one.study, one.reference);
      for (const one of removed) remember(record, one.study, one.reference);
    }
    expect(record.get("1.2.3.4.5")?.map((one) => one.sopInstance).sort()).toEqual([p.reference.sopInstance, q.reference.sopInstance].sort());
    expect(partial.size).toBe(0);
  });

  it("skips every report of a chain whatever order it is read in", () => {
    // N1. R names Q and Q names P. Read R, then Q, then P: Q is replaced by
    // R, and P by Q, whose names join the set although Q itself is skipped.
    const { p, q, r } = chain();
    const named = new Set<string>();
    const shown = new Set<string>();
    const results = [r, q, p].map((document) => {
      const placed = placeDocuments([read(document)], [ct, elsewhere], shown, named);
      notePartialReports(new Map(), placed, named);
      for (const one of placed.marks) shown.add(one.mark.tracking);
      return placed;
    });
    expect(results[0]?.marks.length).toBe(1);
    expect(results[1]?.replaced).toEqual([q.name]);
    expect(results[1]?.marks).toEqual([]);
    expect(results[2]?.replaced).toEqual([p.name]);
    expect(results[2]?.marks).toEqual([]);
    // The same chain read in one call: only R is placed, and Q's own name
    // for P counts although R replaces Q.
    const together = placeDocuments([p, q, r].map(read), [ct, elsewhere], new Set());
    expect(together.marks.map((one) => one.mark.tracking)).toEqual(["2.25.972"]);
    expect(together.replaced.sort()).toEqual([p.name, q.name].sort());
  });
});

describe("per-folder document state", () => {
  const study = "1.2.3.4.5";
  const reference = { series: "2.25.71", sopClass: "1.2.840.10008.5.1.4.1.1.88.34", sopInstance: "2.25.72" };

  it("writes nothing twice for an unchanged study", () => {
    // The operator's pass 10 decision retains the within-folder no-change rule.
    for (const time of ["110000", "120000"]) {
      const save = buildDocuments({
        entries: [], studies: { [study]: ct },
        predecessors: { [study]: [{ ...reference, empty: false }] },
        changed: [], contentDate: "20261108", contentTime: time,
      });
      expect(save.documents).toEqual([]);
      expect(save.unchanged).toBe(1);
    }
  });

  it("saves deletion of the last mark against the open folder's report", () => {
    // PS3.16 TID 1500 row 6 permits no measurement group. PS3.3 C.17.2
    // names the report replaced by that empty result.
    const save = buildDocuments({
      entries: [], studies: { [study]: ct },
      predecessors: { [study]: [{ ...reference, empty: false }] },
      changed: [study], contentDate: "20261108", contentTime: "110000",
    });
    expect(save.cleared).toBe(1);
    const document = save.documents[0];
    if (!document) throw new Error("expected an empty report");
    const read = readDocument(document.name, document.bytes);
    expect(read?.kind === "sr" ? read.groups : null).toEqual([]);
    expect(read?.kind === "sr" ? read.predecessors : null).toEqual([reference.sopInstance]);
  });

  it("keeps one reference when a report is read twice", () => {
    const record = new Map<string, (DocumentReference & { empty?: boolean })[]>();
    rememberReport(record, study, { ...reference, empty: true });
    rememberReport(record, study, { ...reference, empty: false });
    expect(record.get(study)).toEqual([{ ...reference, empty: false }]);
  });

  it("counts a report hidden by an earlier read in this folder as a change", () => {
    const original = report([mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }])]).documents[0];
    if (!original) throw new Error("expected a report");
    const empty = buildDocuments({
      entries: [], studies: { [study]: ct }, predecessors: { [study]: [original.reference] },
      contentDate: "20261108", contentTime: "110000",
    }).documents[0];
    if (!empty) throw new Error("expected an empty report");
    const named = new Set<string>();
    const first = placeDocuments([readDocument(empty.name, empty.bytes)], [ct], new Set(), named);
    notePartialReports(new Map(), first, named);
    const later = placeDocuments([readDocument(original.name, original.bytes)], [ct], new Set(), named);
    expect(later.hidden).toEqual([study]);
    expect(later.marks).toEqual([]);
    const together = placeDocuments([readDocument(original.name, original.bytes), readDocument(empty.name, empty.bytes)], [ct], new Set());
    expect(together.hidden).toEqual([]);
  });

  it("keeps untracked group identities within a folder and clears them for the next", () => {
    // PS3.16 TID 1410 row 3 is optional. The operator scopes our assigned
    // identifier to a folder, keyed by report UID and group index.
    const document = report([mark("rect", [{ x: 1, y: 1 }, { x: 4, y: 4 }], { tracking: "" })]).documents[0];
    if (!document) throw new Error("expected a report");
    const stable = new Map<string, string>();
    let next = 800;
    const fresh = () => "2.25." + String(++next);
    const read = () => {
      const placed = placeDocuments([readDocument(document.name, document.bytes)], [ct], new Set());
      stableTracking(stable, placed, fresh);
      return placed.marks[0]?.mark.tracking;
    };
    expect(read()).toBe("2.25.801");
    expect(read()).toBe("2.25.801");
    stable.clear();
    expect(read()).toBe("2.25.802");
  });
});

// F-263 phase 1. Every code below is dcmjs 0.52.0's own, read from
// `build/dcmjs.es.js` this session: the measurement codes at 17150 to
// 17199 in the circle builder's order, the bidirectional writer at
// 17380 to 17428, the probe's `Point$1` at 18031 to 18075, and the Cobb
// angle at 22070 to 22088. Graphic Data follows PS3.3 2026d C.18.6-1 and
// C.18.6.1.2: a CIRCLE is the central pixel then a perimeter pixel, an
// ELLIPSE the major axis endpoints then the minor, and a POLYLINE is
// closed when its first and last vertices are the same.

const circleReply = (source: string, row: number, column: number) => ({
  shape: "circle",
  calibration: { source, row_mm: row, column_mm: column },
  radius: { value: 3, unit: "mm", text: "3.0 mm" },
  area: { value: 28.274333882308138, unit: "mm²", text: "28.27 mm²" },
  stats: { count: 56, padding_excluded: 0, unit: "HU", mean: 99, sd: 5.8918830363717944, min: 88, max: 110 },
  draw: { kind: "ellipse", cx: 100, cy: 50, rx: 3, ry: 6 },
});

function item(group: ContentItem | null, valueType: string, index = 0): ContentItem {
  const found = (group?.children || []).filter((child) => child.valueType === valueType)[index];
  if (found === undefined) {
    throw new Error("expected a " + valueType + " at " + String(index));
  }
  return found;
}

function conceptOf(item: ContentItem): { scheme: string; value: string } {
  return { scheme: item.concept.scheme, value: item.concept.value };
}

describe("the phase 1 saved kinds", () => {
  it("probe_is_point_riding_the_center_num", () => {
    // P1-AC7. Exactly `Point$1`'s shape, 18031 to 18075: one NUM
    // (111010, DCM, "Center") whose value is 0 with the unit
    // (1, UCUM, "no units"), the POINT as the NUM's INFERRED FROM child
    // with the SELECTED FROM IMAGE inside it. The live modality value
    // -924 is not written as a NUM, and there is no group-level SCOORD.
    const group = markToGroup(
      mark("probe", [{ x: 30, y: 40 }], { result: { shape: "probe", value: -924 } }),
      ct,
    );
    if (!group) throw new Error("expected a group");
    expect(group.children.find((child) => child.valueType === "SCOORD")).toBeUndefined();
    const num = item(group, "NUM");
    expect(conceptOf(num)).toEqual({ scheme: "DCM", value: "111010" });
    if (num.valueType !== "NUM") throw new Error("expected a NUM");
    expect(num.number).toBe(0);
    expect(num.unit).toBe("1");
    expect(num.unitMeaning).toBe("no units");
    const graphic = num.children.find((child) => child.valueType === "SCOORD");
    if (!graphic || graphic.valueType !== "SCOORD") throw new Error("expected a SCOORD");
    expect(graphic.graphic).toBe("POINT");
    expect(graphic.points).toEqual([[30, 40]]);
    expect(graphic.relationship).toBe("INFERRED_FROM");
    const referenced = graphic.children.find(
      (child) => child.valueType === "IMAGE" && child.relationship === "SELECTED_FROM",
    );
    expect(referenced).toBeDefined();
    // The reader answers the probe mark back.
    const read = groupToMark(group);
    if (!("mark" in read)) throw new Error("expected a mark");
    expect(read.mark.type).toBe("probe");
    expect(read.mark.points).toEqual([{ x: 30, y: 40 }]);
    expect(read.reference).toEqual({ sopInstance: ct.sopInstance });
  });

  it("circle_writes_seven_nums_in_dcmjs_order_and_the_circle_rides_the_first", () => {
    // P1-AC8 on isotropic spacing. The NUM set is Perimeter, Area, Radius,
    // Maximum, Minimum, Mean, Standard Deviation in dcmjs's order, with
    // hand-written values: Perimeter 2 * PI * 3 = 18.84955592153876, the
    // Area PI * 9 = 28.274333882308138, the Radius 3, and the statistics
    // of the plan's fixture. The Perimeter and the Radius take the
    // calibration unit mm, the Area is that length squared in mm2, and
    // the statistics the modality unit HU, whose UCUM code is
    // dcmjs's [hnsf'U]. The CIRCLE SCOORD, centre then rim, rides the
    // first NUM as its INFERRED FROM child, dcmjs 17908.
    const group = markToGroup(
      mark("circle", [{ x: 100, y: 50 }, { x: 103, y: 50 }], { result: circleReply("pixel-spacing", 1, 1) }),
      ct,
    );
    if (!group) throw new Error("expected a group");
    expect(group.children.filter((child) => child.valueType === "NUM")).toHaveLength(7);
    const codes = group.children
      .filter((child) => child.valueType === "NUM")
      .map((child) => child.concept.value);
    expect(codes).toEqual([
      "131191004",
      "42798000",
      "131190003",
      "56851009",
      "255605001",
      "373098007",
      "386136009",
    ]);
    const values = group.children
      .filter((child) => child.valueType === "NUM")
      .map((child) => (child.valueType === "NUM" ? child.number : null));
    expect(values).toEqual([
      18.8495559215,
      28.2743338823,
      3,
      110,
      88,
      99,
      5.89188303637,
    ]);
    const first = item(group, "NUM");
    const graphic = first.children.find((child) => child.valueType === "SCOORD");
    if (!graphic || graphic.valueType !== "SCOORD") throw new Error("expected a SCOORD");
    expect(graphic.graphic).toBe("CIRCLE");
    expect(graphic.points).toEqual([[100, 50], [103, 50]]);
    expect(graphic.relationship).toBe("INFERRED_FROM");
    // The reader answers the circle mark back, centre then rim.
    const read = groupToMark(group);
    if (!("mark" in read)) throw new Error("expected a mark");
    expect(read.mark.type).toBe("circle");
    expect(read.mark.points).toEqual([{ x: 100, y: 50 }, { x: 103, y: 50 }]);
  });

  it("circle_on_anisotropic_spacing_writes_the_ellipse_major_axis_first", () => {
    // P1-AC8. On "0.5\1.0" the circle draws the index-space ellipse
    // rx = 3 / 1 = 3 and ry = 3 / 0.5 = 6, so the saved graphic is the
    // ELLIPSE (100,44) (100,56) (97,50) (103,50), the major axis
    // endpoints first, C.18.6.1.2.
    const group = markToGroup(
      mark("circle", [{ x: 100, y: 50 }, { x: 103, y: 50 }], { result: circleReply("pixel-spacing", 0.5, 1) }),
      ct,
    );
    if (!group) throw new Error("expected a group");
    const num = item(group, "NUM");
    const graphic = num.children.find((child) => child.valueType === "SCOORD");
    if (!graphic || graphic.valueType !== "SCOORD") throw new Error("expected a SCOORD");
    expect(graphic.graphic).toBe("ELLIPSE");
    expect(graphic.points).toEqual([[100, 44], [100, 56], [97, 50], [103, 50]]);
  });

  it("a_numberless_circle_writes_the_group_level_image_region_and_counts_without_number", () => {
    // Review S4. A circle whose reply carries no statistics at all (the
    // measure reply still pending or refused) keeps its group: TID 1410
    // row 5 permits one group-level SCOORD (111030, DCM, "Image Region")
    // with its row 6 SELECTED FROM IMAGE, which the plan's transcription
    // marks MC against rows 7, 7b and 8b. The group holds that one
    // CIRCLE, centre then rim per C.18.6.1.2, zero NUMs, and
    // buildDocuments counts the mark in withoutNumber instead of
    // dropping it from every count. The reader answers the circle mark
    // back from the group's own Image Region.
    const numberless = {
      shape: "circle",
      calibration: { source: "pixel-spacing", row_mm: 1, column_mm: 1 },
      radius: { value: 3, unit: "mm", text: "3.0 mm" },
      area: { value: 28.274333882308138, unit: "mm²", text: "28.27 mm²" },
      draw: { kind: "ellipse", cx: 100, cy: 50, rx: 3, ry: 6 },
    };
    const group = markToGroup(
      mark("circle", [{ x: 100, y: 50 }, { x: 103, y: 50 }], { result: numberless }),
      ct,
    );
    if (!group) throw new Error("expected a group");
    expect(group.children.filter((child) => child.valueType === "NUM")).toHaveLength(0);
    const region = item(group, "SCOORD");
    expect(region.concept).toEqual({ scheme: "DCM", value: "111030", meaning: "Image Region" });
    if (region.valueType !== "SCOORD") throw new Error("expected a SCOORD");
    expect(region.graphic).toBe("CIRCLE");
    expect(region.points).toEqual([[100, 50], [103, 50]]);
    expect(region.relationship).toBe("CONTAINS");
    const referenced = region.children.find(
      (child) => child.valueType === "IMAGE" && child.relationship === "SELECTED_FROM",
    );
    expect(referenced).toBeDefined();
    const built = buildDocuments({
      entries: [
        {
          image: ct,
          marks: [mark("circle", [{ x: 100, y: 50 }, { x: 103, y: 50 }], { result: numberless })],
          key: false,
        },
      ],
      // A first save names no predecessor document, the plan's TID 1500
      // transcription holding no predecessor row for one.
      predecessors: {},
      contentDate: "20261120",
      contentTime: "090000",
    });
    expect(built.withoutNumber).toBe(1);
    expect(built.saved.marks).toBe(1);
    // The reader answers the circle mark back, centre then rim.
    const read = groupToMark(group);
    if (!("mark" in read)) throw new Error("expected a mark");
    expect(read.mark.type).toBe("circle");
    expect(read.mark.points).toEqual([{ x: 100, y: 50 }, { x: 103, y: 50 }]);
  });

  it("an_uncoded_statistics_unit_refuses_the_statistics_nums_and_the_count_names_them", () => {
    // Review S5. With patient millimetre spacing the geometry NUMs
    // survive, so the group is a TID 1501 group of NUMs whose CIRCLE
    // rides the first, and the four statistics NUMs are refused because
    // the reply's statistics unit has no entry in dcmjs 0.52.0's own
    // unitCodeMap, 16928 to 16954 over knownUnits 16803 to 16926, the
    // page's map of the reference's code values. The three geometry NUMs
    // stay in dcmjs's circle order,
    // 17868 to 17896: Perimeter 2 * PI * 3 = 18.8495559215, Area
    // PI * 9 = 28.2743338823, Radius 3. buildDocuments counts the four
    // dropped NUMs in uncodedStats, the count the status line names,
    // and withoutNumber stays silent because numbers did survive.
    const suv = {
      ...circleReply("pixel-spacing", 1, 1),
      stats: { count: 56, padding_excluded: 0, unit: "SUV", mean: 99, sd: 5.8918830363717944, min: 88, max: 110 },
    };
    const circle = mark("circle", [{ x: 100, y: 50 }, { x: 103, y: 50 }], { result: suv });
    const group = markToGroup(circle, ct);
    if (!group) throw new Error("expected a group");
    const nums = group.children.filter((child) => child.valueType === "NUM");
    expect(nums).toHaveLength(3);
    expect(nums.map((child) => child.concept.value)).toEqual([
      "131191004",
      "42798000",
      "131190003",
    ]);
    expect(nums.map((child) => (child.valueType === "NUM" ? child.number : null))).toEqual([
      18.8495559215,
      28.2743338823,
      3,
    ]);
    const first = nums[0];
    if (!first) throw new Error("expected a NUM");
    const graphic = first.children.find((child) => child.valueType === "SCOORD");
    if (!graphic || graphic.valueType !== "SCOORD") throw new Error("expected a SCOORD");
    expect(graphic.graphic).toBe("CIRCLE");
    const built = buildDocuments({
      entries: [{ image: ct, marks: [circle], key: false }],
      predecessors: {},
      contentDate: "20261120",
      contentTime: "090000",
    });
    expect(built.uncodedStats).toBe(4);
    expect(built.withoutNumber).toBe(0);
    expect(built.saved.marks).toBe(1);
    // The status line names the dropped statistics, page.html's remark
    // on built.uncodedStats: "4 statistics were not saved, because the
    // circle's statistics unit has no coded UCUM form."
  });

  it("an_added_reference_unit_codes_the_statistics_nums", () => {
    // Review S1. The page's map was narrower than the reference's, so a
    // PET circle whose statistics unit is one of dcmjs 0.52.0's own code
    // values was refused below the floor the reference sets. The map now
    // carries every knownUnits code value, and this case pins one of the
    // added units, deriving the expected code from the transcription in
    // mark-documents.mjs: knownUnits 16803 to 16926 holds Bq/ml
    // (Becquerels/milliliter) under CodingSchemeDesignator UCUM with
    // CodingSchemeVersion 1.4, so the four statistics NUMs are written
    // with that code and meaning and uncodedStats stays silent. The
    // seven NUMs are dcmjs's circle order, 17868 to 17896: Perimeter
    // 2 * PI * 3 = 18.8495559215, Area PI * 9 = 28.2743338823, Radius 3,
    // Maximum 110, Minimum 88, Mean 99 and Standard Deviation
    // 5.89188303637, each value through toPrecision(12), recomputed in
    // node beside the assertion.
    const pet = {
      ...circleReply("pixel-spacing", 1, 1),
      stats: { count: 56, padding_excluded: 0, unit: "Bq/ml", mean: 99, sd: 5.8918830363717944, min: 88, max: 110 },
    };
    const circle = mark("circle", [{ x: 100, y: 50 }, { x: 103, y: 50 }], { result: pet });
    const group = markToGroup(circle, ct);
    if (!group) throw new Error("expected a group");
    const nums = group.children.filter((child) => child.valueType === "NUM");
    expect(nums).toHaveLength(7);
    expect(nums.map((child) => child.concept.value)).toEqual([
      "131191004",
      "42798000",
      "131190003",
      "56851009",
      "255605001",
      "373098007",
      "386136009",
    ]);
    expect(nums.map((child) => (child.valueType === "NUM" ? child.number : null))).toEqual([
      18.8495559215,
      28.2743338823,
      3,
      110,
      88,
      99,
      5.89188303637,
    ]);
    // The Perimeter and the Radius are lengths and ride the calibration
    // unit mm, the Area is pi times the radius squared and rides that
    // length squared, mm2, review D3, and the four statistics NUMs the
    // modality unit, so the added unit's code rides the statistics half
    // only.
    expect(nums.slice(0, 3).map((child) => (child.valueType === "NUM" ? child.unit : null))).toEqual([
      "mm",
      "mm2",
      "mm",
    ]);
    for (const num of nums.slice(3)) {
      if (num.valueType !== "NUM") throw new Error("expected a NUM");
      expect(num.unit).toBe("Bq/ml");
      expect(num.unitMeaning).toBe("Becquerels/milliliter");
    }
    const built = buildDocuments({
      entries: [{ image: ct, marks: [circle], key: false }],
      predecessors: {},
      contentDate: "20261120",
      contentTime: "090000",
    });
    expect(built.uncodedStats).toBe(0);
    expect(built.withoutNumber).toBe(0);
    expect(built.saved.marks).toBe(1);
  });

  it("height_cobb_and_arrow_are_polylines_with_their_num_children", () => {
    // P1-AC8. The height rides the LENGTH 410668003 rule with its 2.0 mm;
    // the Cobb angle is 285285000 SCT with the deg UCUM unit and 30
    // degrees, under the patient gate; the arrow saves the two shaft
    // points, the barbs being display geometry, with the note as the
    // Comment TEXT child.
    const height = markToGroup(
      mark("height", [{ x: 10, y: 20 }, { x: 10, y: 24 }], {
        result: {
          shape: "height",
          calibration: { source: "pixel-spacing", row_mm: 0.5, column_mm: 1 },
          height: { value: 2, unit: "mm", text: "2.0 mm" },
        },
      }),
      ct,
    );
    if (!height) throw new Error("expected a group");
    expect(flat(height)).toEqual([10, 20, 10, 24]);
    const heightNum = item(height, "NUM");
    expect(conceptOf(heightNum)).toEqual({ scheme: "SCT", value: "410668003" });
    if (heightNum.valueType !== "NUM") throw new Error("expected a NUM");
    expect(heightNum.number).toBe(2);
    expect(heightNum.unit).toBe("mm");
    const cobb = markToGroup(
      mark("cobb", [{ x: 10, y: 10 }, { x: 20, y: 10 }, { x: 10, y: 20 }, { x: 20, y: 26 }], {
        result: {
          shape: "cobb",
          calibration: { source: "pixel-spacing", row_mm: 0.5, column_mm: 1 },
          angle: { value: 30, unit: "°", text: "30.0°" },
        },
      }),
      ct,
    );
    if (!cobb) throw new Error("expected a group");
    expect(flat(cobb)).toEqual([10, 10, 20, 10, 10, 20, 20, 26]);
    const cobbNum = item(cobb, "NUM");
    expect(conceptOf(cobbNum)).toEqual({ scheme: "SCT", value: "285285000" });
    if (cobbNum.valueType !== "NUM") throw new Error("expected a NUM");
    expect(cobbNum.number).toBe(30);
    expect(cobbNum.unit).toBe("deg");
    expect(cobbNum.unitMeaning).toBe("°");
    const arrow = markToGroup(
      mark("arrow", [{ x: 1, y: 2 }, { x: 9, y: 8 }], { text: "watch this" }),
      ct,
    );
    if (!arrow) throw new Error("expected a group");
    expect(flat(arrow)).toEqual([1, 2, 9, 8]);
    // TID 1410 is Order Non-Significant, PS3.16 2026d, so the Comment is
    // addressed by concept, not by position: the tracking identifier is
    // row 2's HAS OBS CONTEXT TEXT, and the Comment 121106 is a CONTAINS
    // TEXT the writer appends after the region.
    const comment = arrow.children.find(
      (child) => child.valueType === "TEXT" && child.concept.value === "121106",
    );
    if (!comment || comment.valueType !== "TEXT") throw new Error("expected a Comment TEXT");
    expect(comment.concept.value).toBe("121106");
    expect(comment.text).toBe("watch this");
    // The reader answers each kind back by its suffix.
    const heightRead = groupToMark(height);
    expect("mark" in heightRead ? heightRead.mark.type : "").toBe("height");
    const cobbRead = groupToMark(cobb);
    expect("mark" in cobbRead ? cobbRead.mark.type : "").toBe("cobb");
    const arrowRead = groupToMark(arrow);
    expect("mark" in arrowRead ? arrowRead.mark.type : "").toBe("arrow");
  });

  it("cobb_saves_the_unit_scheme_version_and_a_length_saves_none", () => {
    // P1-AC8. dcmjs 0.52.2's Cobb writer, `CobbAngle$1` at 22147 to 22188 of
    // `build/dcmjs.es.js`, writes CodingSchemeVersion
    // 1.4 on the Measurement Units Code Sequence item of the degree unit,
    // Coding Scheme Version (0008,0103) being PS3.3 8.2's optional attribute
    // of a code sequence item. The version is optional per item, so a length
    // NUM writes none and no other mark's output changes, and the saved Cobb
    // round trips through load, the version riding the unit code.
    const built = report([
      mark("cobb", [{ x: 10, y: 10 }, { x: 20, y: 10 }, { x: 10, y: 20 }, { x: 20, y: 26 }], {
        result: {
          shape: "cobb",
          calibration: { source: "pixel-spacing", row_mm: 0.5, column_mm: 1 },
          angle: { value: 30, unit: "°", text: "30.0°" },
        },
      }),
      mark("length", [{ x: 0, y: 0 }, { x: 9, y: 9 }], { result: lengthReply("pixel-spacing", Math.hypot(9 * 2, 9 * 1), "mm") }),
    ]);
    const dataset = datasetOf(onlyBytes(built, "sr"));
    const measurements = list(dataset.ContentSequence).find(
      (item) => first(item.ConceptNameCodeSequence).CodeValue === "126010",
    );
    const groups = list(measurements?.ContentSequence);
    const cobbGroup = groups[0];
    const lengthGroup = groups[1];
    if (cobbGroup === undefined || lengthGroup === undefined) {
      throw new Error("expected a cobb group and a length group");
    }
    const unitOf = (group: Record<string, unknown>): Record<string, unknown> => {
      const num = list(group.ContentSequence).find((item) => item.ValueType === "NUM");
      return first(first(num?.MeasuredValueSequence).MeasurementUnitsCodeSequence);
    };
    expect(unitOf(cobbGroup)).toMatchObject({ CodeValue: "deg", CodingSchemeVersion: "1.4" });
    expect(unitOf(lengthGroup).CodingSchemeVersion).toBeUndefined();
    const read = readTid1500Groups(onlyBytes(built, "sr"));
    const cobbNum = item(read?.groups[0] ?? null, "NUM");
    if (cobbNum.valueType !== "NUM") throw new Error("expected a NUM");
    expect(cobbNum.unitVersion).toBe("1.4");
    const placed = load([built], [ct]);
    const kinds = placed.marks.map((one: { mark: Mark }) => one.mark.type);
    expect(kinds.filter((kind: string) => kind === "cobb")).toEqual(["cobb"]);
  });

  it("bidirectional_is_one_group_of_two_nums_without_a_group_region", () => {
    // P1-AC8. dcmjs 17380 to 17428: two NUMs, Long Axis 103339001 then
    // Short Axis 103340004, each with an INFERRED FROM POLYLINE of its
    // two endpoints and the SELECTED FROM IMAGE inside that. No ELLIPSE
    // and no group-level Image Region, which makes the group a TID 1501
    // group. The reader answers the four point mark, long axis first.
    const group = markToGroup(
      mark("bidirectional", [{ x: 10, y: 20 }, { x: 30, y: 20 }, { x: 20, y: 15 }, { x: 20, y: 25 }], {
        result: {
          shape: "bidirectional",
          calibration: { source: "pixel-spacing", row_mm: 1, column_mm: 1 },
          length: { value: 20, unit: "mm", text: "20.0 mm" },
          width: { value: 10, unit: "mm", text: "10.0 mm" },
        },
      }),
      ct,
    );
    if (!group) throw new Error("expected a group");
    expect(group.children.find((child) => child.valueType === "SCOORD")).toBeUndefined();
    expect(group.children.filter((child) => child.valueType === "NUM")).toHaveLength(2);
    const long = item(group, "NUM", 0);
    const short = item(group, "NUM", 1);
    expect(conceptOf(long)).toEqual({ scheme: "SCT", value: "103339001" });
    expect(conceptOf(short)).toEqual({ scheme: "SCT", value: "103340004" });
    if (long.valueType !== "NUM" || short.valueType !== "NUM") throw new Error("expected NUMs");
    expect(long.number).toBe(20);
    expect(short.number).toBe(10);
    const longGraphic = long.children.find((child) => child.valueType === "SCOORD");
    const shortGraphic = short.children.find((child) => child.valueType === "SCOORD");
    if (!longGraphic || longGraphic.valueType !== "SCOORD") throw new Error("expected a SCOORD");
    if (!shortGraphic || shortGraphic.valueType !== "SCOORD") throw new Error("expected a SCOORD");
    expect(longGraphic.points).toEqual([[10, 20], [30, 20]]);
    expect(shortGraphic.points).toEqual([[20, 15], [20, 25]]);
    const read = groupToMark(group);
    if (!("mark" in read)) throw new Error("expected a mark");
    expect(read.mark.type).toBe("bidirectional");
    expect(read.mark.points).toEqual([
      { x: 10, y: 20 },
      { x: 30, y: 20 },
      { x: 20, y: 15 },
      { x: 20, y: 25 },
    ]);
  });

  it("spline_and_livewire_save_the_closed_ring_and_reload_as_freeform", () => {
    // P1-AC8. The evaluated ring, closed, as a POLYLINE, like the
    // freeform. The control points are not written to the document. On
    // load both come back as freeform marks.
    const ring = [{ x: 5, y: 5 }, { x: 9, y: 5 }, { x: 9, y: 9 }];
    for (const type of ["spline", "livewire"]) {
      const group = markToGroup(mark(type, ring, { result: { shape: type } }), ct);
      if (!group) throw new Error("expected a group");
      expect(region(group).graphic).toBe("POLYLINE");
      expect(flat(group)).toEqual([5, 5, 9, 5, 9, 9, 5, 5]);
      expect(group.children.filter((child) => child.valueType === "NUM")).toHaveLength(0);
      const read = groupToMark(group);
      if (!("mark" in read)) throw new Error("expected a mark");
      expect(read.mark.type).toBe("contour");
      expect(read.mark.points).toEqual([{ x: 5, y: 5 }, { x: 9, y: 5 }, { x: 9, y: 9 }]);
    }
  });

  it("angle_is_refused_by_name_and_the_not_saved_set_names_three", () => {
    // P1-AC8. The angle is refused by name: no cited plain angle code
    // exists this session, dcmjs's own Angle riding the Cobb code at
    // 22255 being a shape the plan does not copy. The not-saved kinds
    // are the angle, the ETDRS grid and the drag probe, and nothing
    // saved.
    expect(markToGroup(mark("angle", [{ x: 1, y: 1 }, { x: 2, y: 2 }, { x: 3, y: 3 }]), ct)).toBeNull();
    for (const saved of ["contour", "rect", "ellipse", "length", "text", "circle", "height", "cobb", "bidirectional", "arrow", "probe", "spline", "livewire"]) {
      expect(SAVED_KINDS.includes(saved)).toBe(true);
    }
    for (const refused of ["angle", "etdrs", "dragprobe"]) {
      expect(SAVED_KINDS.includes(refused)).toBe(false);
    }
  });

  it("the_patient_gate_withholds_the_geometry_numbers_and_keeps_the_statistics", () => {
    // P1-AC9. A detector frame's circle keeps its Mean, Maximum, Minimum
    // and Standard Deviation, because those are modality values in the
    // modality's own unit, and loses its Perimeter, Area and Radius; the
    // CIRCLE SCOORD then rides the first surviving NUM. The height, the
    // Cobb angle and the two axes are withheld under the patient gate,
    // and since review D6's ruling the bidirectional's group is
    // withheld whole.
    const detector = circleReply("detector", 0.5, 0.5);
    const group = markToGroup(
      mark("circle", [{ x: 100, y: 50 }, { x: 103, y: 50 }], { result: detector }),
      ct,
    );
    if (!group) throw new Error("expected a group");
    const nums = group.children.filter((child) => child.valueType === "NUM");
    expect(nums).toHaveLength(4);
    expect(nums.map((child) => child.concept.value)).toEqual([
      "56851009",
      "255605001",
      "373098007",
      "386136009",
    ]);
    const first = nums[0];
    if (!first) throw new Error("expected a NUM");
    const graphic = first.children.find((child) => child.valueType === "SCOORD");
    expect(graphic).toBeDefined();
    const height = markToGroup(
      mark("height", [{ x: 10, y: 20 }, { x: 10, y: 24 }], {
        result: {
          shape: "height",
          calibration: { source: "detector", row_mm: 0.5, column_mm: 0.5 },
          height: { value: 2, unit: "mm at the detector", text: "2.0 mm at the detector" },
        },
      }),
      ct,
    );
    if (!height) throw new Error("expected a group");
    expect(height.children.filter((child) => child.valueType === "NUM")).toHaveLength(0);
    // Review D6's ruling: the patient gate withholds the two axes, so
    // the group is withheld whole. TID 1410 row 5 permits one Image
    // Region and the two polylines would need two, so the writer writes
    // nothing rather than a group-level Image Region, and buildDocuments
    // counts the mark as not saved.
    const bidirectional = markToGroup(
      mark("bidirectional", [{ x: 10, y: 20 }, { x: 30, y: 20 }, { x: 20, y: 15 }, { x: 20, y: 25 }], {
        result: {
          shape: "bidirectional",
          calibration: { source: "uncalibrated", row_mm: 1, column_mm: 1 },
          length: { value: 20, unit: "px", text: "20.0 px" },
          width: { value: 10, unit: "px", text: "10.0 px" },
        },
      }),
      ct,
    );
    expect(bidirectional).toBeNull();
    // The reader still answers the two bare polylines a foreign writer
    // may hold, long axis first, so the shape is read even though this
    // page no longer writes it.
    const read = groupToMark({
      relationship: null,
      valueType: "CONTAINER",
      concept: { scheme: "DCM", value: "125007", meaning: "Measurement Group" },
      children: [
        { relationship: "HAS_OBS_CONTEXT", valueType: "TEXT", concept: { scheme: "DCM", value: "112039", meaning: "Tracking Identifier" }, text: TRACKING_PREFIX + "bidirectional", children: [] },
        {
          relationship: "CONTAINS",
          valueType: "SCOORD",
          concept: { scheme: "DCM", value: "111030", meaning: "Image Region" },
          graphic: "POLYLINE",
          points: [[10, 20], [30, 20]],
          children: [{ relationship: "SELECTED_FROM", valueType: "IMAGE", concept: { scheme: "DCM", value: "121112", meaning: "Source of Measurement" }, sopClass: CT, sopInstance: ct.sopInstance, children: [] }],
        },
        {
          relationship: "CONTAINS",
          valueType: "SCOORD",
          concept: { scheme: "DCM", value: "111030", meaning: "Image Region" },
          graphic: "POLYLINE",
          points: [[20, 15], [20, 25]],
          children: [{ relationship: "SELECTED_FROM", valueType: "IMAGE", concept: { scheme: "DCM", value: "121112", meaning: "Source of Measurement" }, sopClass: CT, sopInstance: ct.sopInstance, children: [] }],
        },
      ],
    });
    if (!("mark" in read)) throw new Error("expected a mark");
    expect(read.mark.type).toBe("bidirectional");
    // The gate counts in buildDocuments' withoutNumber, and the withheld
    // bidirectional is counted as not saved, by kind, review D6's
    // ruling, not silently dropped.
    const built = buildDocuments({
      entries: [
        {
          image: ct,
          marks: [
            mark("circle", [{ x: 100, y: 50 }, { x: 103, y: 50 }], { result: detector }),
            mark("height", [{ x: 10, y: 20 }, { x: 10, y: 24 }], {
              result: {
                shape: "height",
                calibration: { source: "detector", row_mm: 0.5, column_mm: 0.5 },
                height: { value: 2, unit: "mm at the detector", text: "2.0 mm at the detector" },
              },
            }),
            mark("bidirectional", [{ x: 10, y: 20 }, { x: 30, y: 20 }, { x: 20, y: 15 }, { x: 20, y: 25 }], {
              result: {
                shape: "bidirectional",
                calibration: { source: "uncalibrated", row_mm: 1, column_mm: 1 },
                length: { value: 20, unit: "px", text: "20.0 px" },
                width: { value: 10, unit: "px", text: "10.0 px" },
              },
            }),
          ],
          key: false,
        },
      ],
      // buildDocuments requires predecessors, the record of the documents
      // this page saved or read for each study earlier, lead amendment 3.
      // This is a first save, and the plan's TID 1500 transcription, rows
      // 1 to 9, names no predecessor document for it, so the record is
      // empty and the written report names none.
      predecessors: {},
      contentDate: "20261119",
      contentTime: "090000",
    });
    expect(built.withoutNumber).toBe(2);
    expect(built.saved.marks).toBe(2);
    expect(built.unsaved).toEqual({ bidirectional: 1 });
  });

  it("the_probe_and_circle_round_trip_through_the_core_bytes", () => {
    // The core's encode writes a NUM's INFERRED FROM SCOORD children and
    // its decode reads them back, tid1500.ts 532 to 573 and 949 to 991,
    // so the TID 1501 shapes survive the document.
    const built = buildDocuments({
      entries: [
        {
          image: ct,
          marks: [
            mark("probe", [{ x: 30, y: 40 }], { result: { shape: "probe", value: -924 } }),
            mark("circle", [{ x: 100, y: 50 }, { x: 103, y: 50 }], { result: circleReply("pixel-spacing", 1, 1) }),
          ],
          key: false,
        },
      ],
      // buildDocuments requires predecessors, the record of the documents
      // this page saved or read for each study earlier, lead amendment 3.
      // This is a first save, and the plan's TID 1500 transcription, rows
      // 1 to 9, names no predecessor document for it, so the record is
      // empty and the written report names none.
      predecessors: {},
      contentDate: "20261119",
      contentTime: "090000",
    });
    expect(built.failed).toBe("");
    expect(built.saved.marks).toBe(2);
    const document = built.documents[0];
    if (!document) throw new Error("expected a report");
    const report = readTid1500Groups(document.bytes);
    if (!report) throw new Error("expected a readable report");
    expect(report.groups).toHaveLength(2);
    const kinds = report.groups.map((group) => {
      const found = groupToMark(group);
      return "mark" in found ? found.mark.type : found.reason;
    });
    expect(kinds).toEqual(["probe", "circle"]);
    const circleGroup = report.groups[1];
    if (!circleGroup) throw new Error("expected a circle group");
    const circle = groupToMark(circleGroup);
    if (!("mark" in circle)) throw new Error("expected a mark");
    expect(circle.mark.type).toBe("circle");
    expect(circle.mark.points).toEqual([{ x: 100, y: 50 }, { x: 103, y: 50 }]);
  });
});

// F-284 slice B. The page's per-image annotation record, the tree one
// AnnotationState record holds. PS3.16 2026d TID 1410 and TID 1501 are both
// Type Extensible, so a record group may carry CONTAINS items beyond the
// template rows, and the record builder writes the page's own items under
// the private coding scheme 99OCELLI. Every geometry number below is hand
// written at full double precision, which the record keeps: the record is
// not Graphic Data, so PS3.6's FL rule does not touch it and no value is
// passed through Math.fround. The builder's own path keeps the drawn order,
// so a rect stored lower right first comes back lower right first, not the
// document's normalised corners.
describe("F284 the page's annotation record", () => {
  it("round_trips_a_length_at_full_double_precision_in_drawn_order", () => {
    // Hand values at full double precision, PS3.16 TID 1410 Type
    // Extensible for the private items beside the template rows.
    const points = [{ x: 10.25, y: 20.5 }, { x: 30.75, y: 40.125 }];
    const group = markToRecordGroup(mark("length", points, { color: "#00d1ff" }));
    if (!group) throw new Error("expected a record group");
    expect(group.relationship).toBe("CONTAINS");
    expect(group.valueType).toBe("CONTAINER");
    // The group's own geometry is one POLYLINE of the two drawn points.
    expect(group.children.find((child) => child.valueType === "SCOORD")).toMatchObject({
      relationship: "CONTAINS",
      valueType: "SCOORD",
      graphic: "POLYLINE",
      points: [[10.25, 20.5], [30.75, 40.125]],
    });
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark, got " + JSON.stringify(back));
    expect(back.mark.type).toBe("length");
    expect(back.mark.points).toEqual(points);
    expect(back.mark.tracking).toBe("2.25.900");
    expect(back.mark.color).toBe("#00d1ff");
  });

  it("keeps_a_rect_stored_lower_right_first_exactly_as_drawn", () => {
    // The document path normalises a rect to min and max corners. The
    // record path writes the stored points in the drawn order at full
    // doubles, so the rebuild restores the drawn mark exactly.
    const points = [{ x: 40.5, y: 50.25 }, { x: 10.25, y: 20.75 }];
    const group = markToRecordGroup(mark("rect", points));
    if (!group) throw new Error("expected a record group");
    const own = group.children.find((child) => child.valueType === "SCOORD");
    expect(own).toMatchObject({
      valueType: "SCOORD",
      graphic: "POLYLINE",
      points: [[40.5, 50.25], [10.25, 20.75]],
    });
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark");
    expect(back.mark.points).toEqual(points);
  });

  it("carries_an_angle_as_three_points_and_no_num", () => {
    // The angle's record is complete without a measurement number, the
    // plan's answer while F-263's OQ1 stays open.
    const points = [{ x: 1, y: 2 }, { x: 3.5, y: 4.5 }, { x: 6.25, y: 8.125 }];
    const group = markToRecordGroup(mark("angle", points));
    if (!group) throw new Error("expected a record group");
    expect(group.children.find((child) => child.valueType === "SCOORD")).toMatchObject({
      graphic: "POLYLINE",
      points: [[1, 2], [3.5, 4.5], [6.25, 8.125]],
    });
    expect(group.children.find((child) => child.valueType === "NUM")).toBeUndefined();
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark");
    expect(back.mark.points).toEqual(points);
  });

  it("carries_the_spline_control_points_type_and_scale", () => {
    // The spline's record geometry is its control points, the note's own
    // points, under the private item (99OCELLI, SPLINE CONTROL POINTS),
    // with the stored type token and its scale beside it. The Cardinal
    // form carries the scale in the token string, so the rebuild reads
    // both from the token and the NUM rides for readers of the tree.
    const points = [{ x: 1.1, y: 2.2 }, { x: 3.3, y: 4.4 }, { x: 5.5, y: 6.6 }, { x: 7.7, y: 8.8 }];
    const group = markToRecordGroup(mark("spline", points, { splineType: "cardinal:0.7" }));
    if (!group) throw new Error("expected a record group");
    const controls = group.children.find((child) =>
      child.valueType === "SCOORD" && child.concept.value === "SPLINE CONTROL POINTS",
    );
    expect(controls).toMatchObject({
      relationship: "CONTAINS",
      valueType: "SCOORD",
      graphic: "POLYLINE",
      points: [[1.1, 2.2], [3.3, 4.4], [5.5, 6.6], [7.7, 8.8]],
    });
    const type = group.children.find((child) =>
      child.valueType === "CODE" && child.concept.value === "SPLINE TYPE",
    );
    expect(type).toMatchObject({
      valueType: "CODE",
      concept: { scheme: "99OCELLI", value: "SPLINE TYPE" },
      code: { scheme: "99OCELLI", value: "cardinal:0.7" },
    });
    const scale = group.children.find((child) =>
      child.valueType === "NUM" && child.concept.value === "SPLINE SCALE",
    );
    expect(scale).toMatchObject({ valueType: "NUM", number: 0.7, unit: "1" });
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark");
    expect(back.mark.points).toEqual(points);
    expect(back.mark.splineType).toBe("cardinal:0.7");
  });

  it("carries_the_livewire_path_and_its_anchors", () => {
    const points = [{ x: 1, y: 1 }, { x: 4, y: 5 }, { x: 9, y: 2.5 }];
    const anchors = [{ x: 1, y: 1 }, { x: 9, y: 2.5 }];
    const group = markToRecordGroup(mark("livewire", points, { anchors }));
    if (!group) throw new Error("expected a record group");
    expect(group.children.find((child) => child.valueType === "SCOORD")).toMatchObject({
      graphic: "POLYLINE",
      points: [[1, 1], [4, 5], [9, 2.5]],
    });
    const held = group.children.find((child) =>
      child.valueType === "SCOORD" && child.concept.value === "LIVEWIRE ANCHORS",
    );
    expect(held).toMatchObject({
      valueType: "SCOORD",
      graphic: "POLYLINE",
      points: [[1, 1], [9, 2.5]],
    });
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark");
    expect(back.mark.points).toEqual(points);
    expect(back.mark.anchors).toEqual(anchors);
  });

  it("carries_the_bidirectional_axes_in_long_then_short_order", () => {
    const points = [{ x: 10, y: 20 }, { x: 30, y: 20 }, { x: 20, y: 15 }, { x: 20, y: 25 }];
    const group = markToRecordGroup(mark("bidirectional", points));
    if (!group) throw new Error("expected a record group");
    const lines = group.children.filter((child) => child.valueType === "SCOORD");
    expect(lines).toHaveLength(2);
    expect(lines[0]).toMatchObject({ graphic: "POLYLINE", points: [[10, 20], [30, 20]] });
    expect(lines[1]).toMatchObject({ graphic: "POLYLINE", points: [[20, 15], [20, 25]] });
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark");
    expect(back.mark.points).toEqual(points);
  });

  it("carries_the_text_its_size_and_colour", () => {
    const group = markToRecordGroup(mark("text", [{ x: 5.5, y: 6.5 }], { text: "liver", size: 21, color: "#fff04d" }));
    if (!group) throw new Error("expected a record group");
    expect(group.children.find((child) =>
      child.valueType === "TEXT" && child.concept.value === "121106",
    )).toMatchObject({ valueType: "TEXT", text: "liver" });
    expect(group.children.find((child) =>
      child.valueType === "NUM" && child.concept.value === "TEXT SIZE",
    )).toMatchObject({ valueType: "NUM", number: 21, unit: "1" });
    expect(group.children.find((child) =>
      child.valueType === "TEXT" && child.concept.value === "COLOUR",
    )).toMatchObject({ valueType: "TEXT", text: "#fff04d" });
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark");
    expect(back.mark.type).toBe("text");
    expect(back.mark.text).toBe("liver");
    expect(back.mark.size).toBe(21);
    expect(back.mark.color).toBe("#fff04d");
  });

  it("carries_the_etdrs_centre_and_the_placements_row_spacing", () => {
    // The grid's rings are the constants 0.5, 1.5 and 3 mm at
    // packages/core/src/marks.ts, so the record needs the centre and the
    // row spacing the placement read, and the rebuild recomputes the
    // marks from those two, never from the displayed image's facts.
    const group = markToRecordGroup(mark("etdrs", [{ x: 64, y: 48 }], { rowSpacing: 0.7 }));
    if (!group) throw new Error("expected a record group");
    expect(group.children.find((child) => child.valueType === "SCOORD")).toMatchObject({
      graphic: "POINT",
      points: [[64, 48]],
    });
    expect(group.children.find((child) =>
      child.valueType === "NUM" && child.concept.value === "ETDRS ROW SPACING",
    )).toMatchObject({ valueType: "NUM", number: 0.7, unit: "mm" });
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark");
    expect(back.mark.type).toBe("etdrs");
    expect(back.mark.points).toEqual([{ x: 64, y: 48 }]);
    expect(back.mark.rowSpacing).toBe(0.7);
  });

  it("writes_the_image_child_only_when_both_uids_are_present", () => {
    // The builder omits the IMAGE child when either UID is empty, because
    // the content tree refuses an IMAGE item whose SOP Class UID or whose
    // SOP Instance UID is empty, PS3.3 C.18.6.1 through the store's own
    // validation. The whole record tree is one CONTAINER root holding one
    // group per mark, TID 1410's Measurement Group as the root's child.
    const withUids = markToRecord(mark("length", [{ x: 1, y: 2 }, { x: 3, y: 4 }]), ct);
    if (!withUids) throw new Error("expected a record tree");
    expect(contentTree(withUids)).not.toBeNull();
    const rootChild = withUids.children[0];
    if (!rootChild) throw new Error("expected a group under the root");
    const inside = rootChild.children.find((child) => child.valueType === "IMAGE");
    expect(inside).toMatchObject({
      relationship: "SELECTED_FROM",
      sopClass: CT,
      sopInstance: "1.2.3.4.7",
    });
    const withoutUids = markToRecord(
      mark("length", [{ x: 1, y: 2 }, { x: 3, y: 4 }]),
      image("", { sopClass: "" }),
    );
    if (!withoutUids) throw new Error("expected a record tree");
    expect(contentTree(withoutUids)).not.toBeNull();
    const bareChild = withoutUids.children[0];
    if (!bareChild) throw new Error("expected a group under the root");
    expect(bareChild.children.find((child) => child.valueType === "IMAGE")).toBeUndefined();
    const back = recordGroupToMark(bareChild);
    if (!("mark" in back)) throw new Error("expected a mark without an image reference");
    expect(back.mark.type).toBe("length");
  });

  it("refuses_the_drag_probe_and_a_non_container", () => {
    expect(markToRecordGroup(mark("dragprobe", [{ x: 1, y: 2 }]))).toBeNull();
    expect(recordGroupToMark(null)).toEqual({ reason: "geometry" });
    const group = markToRecordGroup(mark("probe", [{ x: 1, y: 2 }]));
    if (!group) throw new Error("expected a record group");
    const stripped = { ...group, valueType: "TEXT" as const, text: "x" };
    const read = recordGroupToMark(stripped);
    if (!("reason" in read)) throw new Error("expected a refusal");
    expect(read.reason).toBeTruthy();
  });

  it("carries_the_saved_report_on_a_spline_and_a_livewire", () => {
    // F-284 review pass 1, D3. The REPORT item is the saved document's
    // SOP Instance UID, PS3.16 TID 1410 Type Extensible for the private
    // 99OCELLI item beside the template rows. Spline and livewire return
    // from their own branches, so the round trip keeps the report the
    // same way a contour's does, and Load marks' replacement filter
    // recognises the mark after a rebuild.
    const spline = mark("spline", [{ x: 1.1, y: 2.2 }, { x: 3.3, y: 4.4 }, { x: 5.5, y: 6.6 }], { splineType: "cardinal:0.7", report: "2.25.700" });
    const splineGroup = markToRecordGroup(spline);
    if (!splineGroup) throw new Error("expected a record group");
    expect(splineGroup.children.find((child) =>
      child.valueType === "UIDREF" && child.concept.value === "REPORT",
    )).toMatchObject({ valueType: "UIDREF", uid: "2.25.700" });
    const splineBack = recordGroupToMark(splineGroup);
    if (!("mark" in splineBack)) throw new Error("expected a mark");
    expect(splineBack.mark.report).toBe("2.25.700");
    expect(splineBack.mark.splineType).toBe("cardinal:0.7");
    const livewire = mark("livewire", [{ x: 1, y: 1 }, { x: 4, y: 5 }], { report: "2.25.701" });
    const livewireGroup = markToRecordGroup(livewire);
    if (!livewireGroup) throw new Error("expected a record group");
    expect(livewireGroup.children.find((child) =>
      child.valueType === "UIDREF" && child.concept.value === "REPORT",
    )).toMatchObject({ valueType: "UIDREF", uid: "2.25.701" });
    const livewireBack = recordGroupToMark(livewireGroup);
    if (!("mark" in livewireBack)) throw new Error("expected a mark");
    expect(livewireBack.mark.report).toBe("2.25.701");
    // A mark with no saved report carries no REPORT item, either kind.
    const bareSpline = markToRecordGroup(mark("spline", [{ x: 1, y: 2 }, { x: 3, y: 4 }, { x: 5, y: 6 }]));
    if (!bareSpline) throw new Error("expected a record group");
    expect(bareSpline.children.find((child) => child.concept.value === "REPORT")).toBeUndefined();
    const bareLivewire = markToRecordGroup(mark("livewire", [{ x: 1, y: 2 }, { x: 3, y: 4 }]));
    if (!bareLivewire) throw new Error("expected a record group");
    expect(bareLivewire.children.find((child) => child.concept.value === "REPORT")).toBeUndefined();
  });
});

describe("F284 review pass 2, the record's remaining kinds", () => {
  it("round_trips_a_contour_ring_in_drawn_order", () => {
    // AC5's contour kind: a closed freeform ring, full doubles, in drawn
    // order, PS3.16 TID 1410's group-level Image Region POLYLINE.
    const points = [
      { x: 1.5, y: 2.5 }, { x: 3.5, y: 2.25 }, { x: 4.75, y: 5.5 }, { x: 2.25, y: 6.5 }, { x: 1.5, y: 2.5 },
    ];
    const group = markToRecordGroup(mark("contour", points));
    if (!group) throw new Error("expected a record group");
    expect(group.children.find((child) => child.valueType === "SCOORD")).toMatchObject({
      graphic: "POLYLINE",
      points: [[1.5, 2.5], [3.5, 2.25], [4.75, 5.5], [2.25, 6.5], [1.5, 2.5]],
    });
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark");
    expect(back.mark.type).toBe("contour");
    expect(back.mark.points).toEqual(points);
  });

  it("round_trips_an_ellipse_as_its_two_drawn_points", () => {
    const points = [{ x: 10.25, y: 20.5 }, { x: 30.75, y: 40.125 }];
    const group = markToRecordGroup(mark("ellipse", points, { color: "#3ee06a" }));
    if (!group) throw new Error("expected a record group");
    expect(group.children.find((child) => child.valueType === "SCOORD")).toMatchObject({
      graphic: "POLYLINE",
      points: [[10.25, 20.5], [30.75, 40.125]],
    });
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark");
    expect(back.mark.type).toBe("ellipse");
    expect(back.mark.points).toEqual(points);
    expect(back.mark.color).toBe("#3ee06a");
  });

  it("round_trips_a_circle_as_its_centre_and_rim", () => {
    // PS3.3 C.18.6.1.2 reads the circle as the centre then a rim pixel,
    // the page's own two drawn points, whatever the record's POLYLINE
    // graphic type is.
    const points = [{ x: 64.5, y: 48.25 }, { x: 70.5, y: 48.25 }];
    const group = markToRecordGroup(mark("circle", points));
    if (!group) throw new Error("expected a record group");
    expect(group.children.find((child) => child.valueType === "SCOORD")).toMatchObject({
      graphic: "POLYLINE",
      points: [[64.5, 48.25], [70.5, 48.25]],
    });
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark");
    expect(back.mark.type).toBe("circle");
    expect(back.mark.points).toEqual(points);
  });

  it("round_trips_a_cobb_in_line_order", () => {
    const points = [{ x: 1.5, y: 8.5 }, { x: 9.5, y: 8.5 }, { x: 7.25, y: 2.25 }, { x: 3.75, y: 2.75 }];
    const group = markToRecordGroup(mark("cobb", points));
    if (!group) throw new Error("expected a record group");
    expect(group.children.find((child) => child.valueType === "SCOORD")).toMatchObject({
      graphic: "POLYLINE",
      points: [[1.5, 8.5], [9.5, 8.5], [7.25, 2.25], [3.75, 2.75]],
    });
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark");
    expect(back.mark.type).toBe("cobb");
    expect(back.mark.points).toEqual(points);
  });

  it("round_trips_an_arrow_with_its_label", () => {
    // The page's arrow carries an editable label, page.html's edit-text
    // handler takes an arrow, and the builder writes the COMMENT for an
    // arrow the same way it does for a text mark, so the rebuild restores
    // it and the round trip loses nothing.
    const points = [{ x: 2.5, y: 3.5 }, { x: 8.25, y: 9.75 }];
    const group = markToRecordGroup(mark("arrow", points, { text: "to lesion" }));
    if (!group) throw new Error("expected a record group");
    expect(group.children.find((child) => child.valueType === "SCOORD")).toMatchObject({
      graphic: "POLYLINE",
      points: [[2.5, 3.5], [8.25, 9.75]],
    });
    expect(group.children.find((child) =>
      child.valueType === "TEXT" && child.concept.value === "121106",
    )).toMatchObject({ valueType: "TEXT", text: "to lesion" });
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark");
    expect(back.mark.type).toBe("arrow");
    expect(back.mark.points).toEqual(points);
    expect(back.mark.text).toBe("to lesion");
  });

  it("round_trips_a_height_as_its_two_points", () => {
    const points = [{ x: 12.5, y: 4.5 }, { x: 12.5, y: 19.75 }];
    const group = markToRecordGroup(mark("height", points));
    if (!group) throw new Error("expected a record group");
    expect(group.children.find((child) => child.valueType === "SCOORD")).toMatchObject({
      graphic: "POLYLINE",
      points: [[12.5, 4.5], [12.5, 19.75]],
    });
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark");
    expect(back.mark.type).toBe("height");
    expect(back.mark.points).toEqual(points);
  });

  it("round_trips_a_probe_as_its_point_without_a_measurement", () => {
    // The probe's record is its POINT alone; the live modality value is
    // not written, the page's own probe shape per dcmjs's Point writer.
    const points = [{ x: 33.25, y: 44.5 }];
    const group = markToRecordGroup(mark("probe", points));
    if (!group) throw new Error("expected a record group");
    expect(group.children.find((child) => child.valueType === "SCOORD")).toMatchObject({
      graphic: "POINT",
      points: [[33.25, 44.5]],
    });
    const back = recordGroupToMark(group);
    if (!("mark" in back)) throw new Error("expected a mark");
    expect(back.mark.type).toBe("probe");
    expect(back.mark.points).toEqual(points);
  });
});

describe("F284 the rebuild's tracking UID baseline", () => {
  it("rebuilds_a_structurally_changed_group_and_keeps_an_unchanged_one", () => {
    // Two structurally equal groups that are different objects compare
    // equal, which every put's `contentTree` copy produces, and a moved
    // point changes only its own group, matched by the tracking UID each
    // group carries.
    const first = mark("length", [{ x: 1, y: 2 }, { x: 3, y: 4 }], { tracking: "2.25.901" });
    const second = mark("circle", [{ x: 10, y: 10 }, { x: 13, y: 10 }], { tracking: "2.25.902" });
    const tree = marksToRecord([first, second], ct);
    if (!tree) throw new Error("expected a record tree");
    const moved = mark("length", [{ x: 1, y: 2 }, { x: 3, y: 4.5 }], { tracking: first.tracking });
    const changed = marksToRecord([moved, second], ct);
    if (!changed) throw new Error("expected a record tree");
    const sameTrees = marksToRecord([first, second], ct);
    if (!sameTrees) throw new Error("expected a record tree");
    const diff = changedGroups(tree, changed);
    expect(diff.changed).toEqual([first.tracking]);
    expect(diff.kept).toEqual([second.tracking]);
    // The identical record, rebuilt objects, keeps both.
    const untouched = changedGroups(tree, sameTrees);
    expect(untouched.changed).toEqual([]);
    expect(untouched.kept).toEqual([first.tracking, second.tracking]);
    // A null baseline, a record that did not exist, changes every group.
    const fresh = changedGroups(null, changed);
    expect(fresh.changed).toEqual([first.tracking, second.tracking]);
    expect(fresh.kept).toEqual([]);
  });
});
