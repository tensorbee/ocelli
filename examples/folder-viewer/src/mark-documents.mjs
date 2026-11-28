// The folder viewer's marks as DICOM documents, F-215.
//
// One TID 1410 Measurement Group per mark, PS3.16 TID 1500 row 7, and one
// Key Object Selection per study for the key images, PS3.16 TID 2010. The
// page owns the mark to tree mapping and `@ocelli/core` owns the bytes.
// Every function here is pure and takes plain objects, so the tests run it
// without a page.
//
// Coordinates. PS3.3 Table C.18.6-1 puts Graphic Data in (column,row) pairs
// whose origin is the top left hand corner of the top left pixel, 0\0,
// through Columns\Rows. The page's image coordinates already have that
// origin, `x` across columns and `y` down rows, so a point is written as it
// is, `x` first, with no half pixel added or taken away. Rotation and flip
// are display state and are not written. Graphic Data is FL, PS3.6, so each
// value is its `Math.fround`.
//
// The local rules are in `.claude/plans/F-215-design.md`.

import { readKeyObjects, readTid1500Groups, writeKeyObjects, writeTid1500Groups } from "@ocelli/core";

/** The Tracking Identifier text of every group this page writes, then the kind. */
export const TRACKING_PREFIX = "ocelli-folder-viewer:";

/** The mark kinds a save writes. The others are counted and named as not saved. */
export const SAVED_KINDS = Object.freeze([
  "contour",
  "rect",
  "ellipse",
  "length",
  "text",
  "circle",
  "height",
  "cobb",
  "bidirectional",
  "arrow",
  "probe",
  "spline",
  "livewire",
]);

/** The SOP classes the page reads as documents rather than as images. */
export const DOCUMENT_CLASSES = Object.freeze([
  "1.2.840.10008.5.1.4.1.1.88.22",
  "1.2.840.10008.5.1.4.1.1.88.33",
  "1.2.840.10008.5.1.4.1.1.88.34",
  "1.2.840.10008.5.1.4.1.1.88.59",
]);

const GROUP = { scheme: "DCM", value: "125007", meaning: "Measurement Group" };
const TRACKING = { scheme: "DCM", value: "112039", meaning: "Tracking Identifier" };
const TRACKING_UID = { scheme: "DCM", value: "112040", meaning: "Tracking Unique Identifier" };
const IMAGE_REGION = { scheme: "DCM", value: "111030", meaning: "Image Region" };
const SOURCE = { scheme: "DCM", value: "121112", meaning: "Source of Measurement" };
const LENGTH = { scheme: "SCT", value: "410668003", meaning: "Length" };
const COMMENT = { scheme: "DCM", value: "121106", meaning: "Comment" };
// F-263 phase 1. The measurement codes are dcmjs 0.52.0's own, read from
// `build/dcmjs.es.js` this session: the measurement codes at 17150 to
// 17199 in the circle builder's order, the bidirectional writer at
// 17380 to 17428, the probe's Center in `Point$1` at 18031 to 18075, and
// the Cobb angle at 22070 to 22088.
const PERIMETER = { scheme: "SCT", value: "131191004", meaning: "Perimeter" };
const AREA = { scheme: "SCT", value: "42798000", meaning: "Area" };
const RADIUS = { scheme: "SCT", value: "131190003", meaning: "Radius" };
const MAXIMUM = { scheme: "SCT", value: "56851009", meaning: "Maximum" };
const MINIMUM = { scheme: "SCT", value: "255605001", meaning: "Minimum" };
const MEAN = { scheme: "SCT", value: "373098007", meaning: "Mean" };
const STANDARD_DEVIATION = { scheme: "SCT", value: "386136009", meaning: "Standard Deviation" };
const COBB_ANGLE = { scheme: "SCT", value: "285285000", meaning: "Cobb angle" };
const LONG_AXIS = { scheme: "SCT", value: "103339001", meaning: "Long Axis" };
const SHORT_AXIS = { scheme: "SCT", value: "103340004", meaning: "Short Axis" };
const CENTER = { scheme: "DCM", value: "111010", meaning: "Center" };

// F-284 slice B. The page's own record items, under the private coding
// scheme 99OCELLI. PS3.16 2026d TID 1410 and TID 1501 are both Type
// Extensible, so the record group carries these beside the template rows.
// The written TID 1500 document never gains them: only the save path calls
// `markToGroup`, which writes the bare standard group.
const LOCAL_SCHEME = "99OCELLI";
const KIND = { scheme: LOCAL_SCHEME, value: "KIND", meaning: "Mark kind" };
const COLOUR = { scheme: LOCAL_SCHEME, value: "COLOUR", meaning: "Mark colour" };
const TEXT_SIZE = { scheme: LOCAL_SCHEME, value: "TEXT SIZE", meaning: "Text size" };
const SPLINE_CONTROL_POINTS = { scheme: LOCAL_SCHEME, value: "SPLINE CONTROL POINTS", meaning: "Spline control points" };
const SPLINE_TYPE = { scheme: LOCAL_SCHEME, value: "SPLINE TYPE", meaning: "Spline type" };
const SPLINE_SCALE = { scheme: LOCAL_SCHEME, value: "SPLINE SCALE", meaning: "Spline scale" };
const LIVEWIRE_ANCHORS = { scheme: LOCAL_SCHEME, value: "LIVEWIRE ANCHORS", meaning: "Livewire anchors" };
const ETDRS_ROW_SPACING = { scheme: LOCAL_SCHEME, value: "ETDRS ROW SPACING", meaning: "ETDRS row spacing" };
const REPORT_ITEM = { scheme: LOCAL_SCHEME, value: "REPORT", meaning: "Saved report SOP Instance UID" };

/**
 * The UCUM codes of the units this page writes, dcmjs 0.52.0's
 * `unitCodeMap`, transcribed from the pinned `build/dcmjs.es.js`.
 * `knownUnits`, 16803 to 16926, holds twenty-three entries, each
 * CodingSchemeDesignator UCUM with CodingSchemeVersion 1.4, by code value
 * and meaning: mm (mm), mm2 (mm2), [hnsf'U] (Hounsfield unit), {counts}
 * (Counts), {counts}/s (Counts per second), {propcounts} (Proportional
 * to counts), {propcounts}/s (Proportional to counts per second), cm2
 * (cm2), cm2/ml (cm2/ml), % (Percent), Bq/ml (Becquerels/milliliter),
 * mg/min/ml (Milligrams/minute/milliliter), umol/min/ml
 * (Micromole/minute/milliliter), ml/min/g (Milliliter/minute/gram), ml/g
 * (Milliliter/gram), /cm (/Centimeter), umol/ml (Micromole/milliliter),
 * g/ml{SUVbw} (Standardized Uptake Value body weight), g/ml{SUVlbm}
 * (Standardized Uptake Value lean body mass (James)),
 * g/ml{SUVlbm(James128)} (Standardized Uptake Value lean body mass
 * (James 128 multiplier)), g/ml{SUVlbm(Janma)} (Standardized Uptake
 * Value lean body mass (Janma)), cm2/ml{SUVbsa} (Standardized Uptake
 * Value body surface area) and g/ml{SUVibw} (Standardized Uptake Value
 * ideal body weight). The reference's map, 16928 to 16954, keys one
 * entry per code value above and adds the aliases px, px², HU and mm².
 * This page keys the reply's unit text one entry per code value, beside
 * the reference's own mm² alias and the Cobb writer's degree. Anything
 * else, and the empty unit of a frame with no modality unit, rides the
 * probe writer's own `(1, UCUM, "no units")` of `Point$1` at 18031 to
 * 18075, which is the probe's shape alone, review S5: a statistics NUM
 * whose unit has no code here is refused, not written with it.
 */
const UNIT_CODES = {
  "mm": { code: "mm", meaning: "mm" },
  "mm2": { code: "mm2", meaning: "mm2" },
  "mm²": { code: "mm2", meaning: "mm2" },
  "[hnsf'U]": { code: "[hnsf'U]", meaning: "Hounsfield unit" },
  "HU": { code: "[hnsf'U]", meaning: "Hounsfield unit" },
  "{counts}": { code: "{counts}", meaning: "Counts" },
  "{counts}/s": { code: "{counts}/s", meaning: "Counts per second" },
  "{propcounts}": { code: "{propcounts}", meaning: "Proportional to counts" },
  "{propcounts}/s": { code: "{propcounts}/s", meaning: "Proportional to counts per second" },
  "cm2": { code: "cm2", meaning: "cm2" },
  "cm2/ml": { code: "cm2/ml", meaning: "cm2/ml" },
  "%": { code: "%", meaning: "Percent" },
  "Bq/ml": { code: "Bq/ml", meaning: "Becquerels/milliliter" },
  "mg/min/ml": { code: "mg/min/ml", meaning: "Milligrams/minute/milliliter" },
  "umol/min/ml": { code: "umol/min/ml", meaning: "Micromole/minute/milliliter" },
  "ml/min/g": { code: "ml/min/g", meaning: "Milliliter/minute/gram" },
  "ml/g": { code: "ml/g", meaning: "Milliliter/gram" },
  "/cm": { code: "/cm", meaning: "/Centimeter" },
  "umol/ml": { code: "umol/ml", meaning: "Micromole/milliliter" },
  "g/ml{SUVbw}": { code: "g/ml{SUVbw}", meaning: "Standardized Uptake Value body weight" },
  "g/ml{SUVlbm}": { code: "g/ml{SUVlbm}", meaning: "Standardized Uptake Value lean body mass (James)" },
  "g/ml{SUVlbm(James128)}": { code: "g/ml{SUVlbm(James128)}", meaning: "Standardized Uptake Value lean body mass (James 128 multiplier)" },
  "g/ml{SUVlbm(Janma)}": { code: "g/ml{SUVlbm(Janma)}", meaning: "Standardized Uptake Value lean body mass (Janma)" },
  "cm2/ml{SUVbsa}": { code: "cm2/ml{SUVbsa}", meaning: "Standardized Uptake Value body surface area" },
  "g/ml{SUVibw}": { code: "g/ml{SUVibw}", meaning: "Standardized Uptake Value ideal body weight" },
  "°": { code: "deg", meaning: "°" },
};

function unitCode(unit) {
  return UNIT_CODES[unit] || { code: "1", meaning: "no units" };
}

/**
 * The calibration sources of the local process's `/measure` reply whose
 * length is a patient length in mm. `detector` is a length at the detector,
 * not corrected for magnification, and `uncalibrated` is pixels.
 */
const PATIENT_MM = new Set(["pixel-spacing", "imager-spacing"]);

function fround(value) {
  return Math.fround(value);
}

/** The mark with every point at its FL value, which a second save writes again unchanged. */
export function froundPoints(mark) {
  return { ...mark, points: mark.points.map((point) => ({ x: fround(point.x), y: fround(point.y) })) };
}

function pair(point) {
  return [fround(point.x), fround(point.y)];
}

/** The SCOORD of one mark, as the Graphic Type and its points. */
function graphicOf(mark) {
  const points = mark.points;
  if ((mark.type === "contour" || mark.type === "spline" || mark.type === "livewire") && points.length >= 3) {
    // PS3.3 C.18.6.1.2: a POLYLINE is closed when the first and last
    // vertices are the same. The spline and livewire save the evaluated
    // ring, closed, like the freeform, and the control points and
    // anchors are not written to the document.
    const first = points[0];
    return { graphic: "POLYLINE", points: [...points.map(pair), pair(first)] };
  }
  if ((mark.type === "rect" || mark.type === "ellipse") && points.length === 2) {
    const x0 = Math.min(points[0].x, points[1].x);
    const x1 = Math.max(points[0].x, points[1].x);
    const y0 = Math.min(points[0].y, points[1].y);
    const y1 = Math.max(points[0].y, points[1].y);
    if (mark.type === "rect") {
      const corners = [{ x: x0, y: y0 }, { x: x1, y: y0 }, { x: x1, y: y1 }, { x: x0, y: y1 }, { x: x0, y: y0 }];
      return { graphic: "POLYLINE", points: corners.map(pair) };
    }
    // PS3.3 C.18.6.1.2: the major axis endpoints first. A box at least as
    // wide as it is high has its major axis across the columns.
    const cx = (x0 + x1) / 2;
    const cy = (y0 + y1) / 2;
    const axes = x1 - x0 >= y1 - y0
      ? [{ x: x0, y: cy }, { x: x1, y: cy }, { x: cx, y: y0 }, { x: cx, y: y1 }]
      : [{ x: cx, y: y0 }, { x: cx, y: y1 }, { x: x0, y: cy }, { x: x1, y: cy }];
    return { graphic: "ELLIPSE", points: axes.map(pair) };
  }
  if (
    (mark.type === "length" || mark.type === "height" || mark.type === "arrow") &&
    points.length === 2
  ) {
    // The height and the arrow save the two points as a POLYLINE, like
    // the length. The arrow's barbs are display geometry and are not
    // written.
    return { graphic: "POLYLINE", points: points.map(pair) };
  }
  if (mark.type === "cobb" && points.length === 4) {
    // The four points in line order, first line then second line.
    return { graphic: "POLYLINE", points: points.map(pair) };
  }
  if (mark.type === "text" && points.length === 1) {
    return { graphic: "POINT", points: [pair(points[0])] };
  }
  return null;
}

/** The IMAGE a mark was drawn on. A multi-frame object names its frame, counted from 1, PS3.3 C.18.4. */
function imageItem(image, relationship) {
  const item = {
    relationship,
    valueType: "IMAGE",
    concept: SOURCE,
    sopClass: image.sopClass,
    sopInstance: image.sopInstance,
    children: [],
  };
  return image.frames > 1 ? { ...item, frame: image.frame + 1 } : item;
}

/**
 * The mark's patient millimetre number from its own `/measure` reply, or
 * null when the reply is not one. The length and the height ride the same
 * rule, F-263 phase 1: the reply's calibration source must be a patient
 * spacing and the unit mm. The Cobb angle rides the same gate with its
 * own degree unit.
 */
function lengthNumber(mark) {
  const reply = mark.result;
  if (!reply || !reply.calibration) return null;
  const number = reply.length || reply.height;
  if (!number) return null;
  if (!PATIENT_MM.has(reply.calibration.source) || number.unit !== "mm") return null;
  const value = Number(number.value);
  if (!Number.isFinite(value)) return null;
  // DS holds at most 16 characters, PS3.5 6.2. Twelve significant digits fit.
  return Number(value.toPrecision(12));
}

/** The Cobb angle in degrees from the reply, under the same patient gate. */
function cobbNumber(mark) {
  const reply = mark.result;
  if (!reply || !reply.calibration || !reply.angle) return null;
  if (!PATIENT_MM.has(reply.calibration.source)) return null;
  const value = Number(reply.angle.value);
  if (!Number.isFinite(value)) return null;
  return Number(value.toPrecision(12));
}

/**
 * Whether the mark's geometry numbers are withheld under the patient
 * gate, P1-AC9, the `withoutNumber` rule the length already rode. For
 * the circle it also answers when no number survives at all, review S4:
 * a reply whose statistics never arrive, or whose statistics unit has
 * no code, leaves the group with the Image Region alone.
 */
function geometryWithheld(mark) {
  const reply = mark.result;
  const patient = Boolean(reply && reply.calibration && PATIENT_MM.has(reply.calibration.source));
  if (mark.type === "length" || mark.type === "height") return lengthNumber(mark) === null;
  if (mark.type === "cobb") return cobbNumber(mark) === null;
  if (mark.type === "bidirectional") return !(patient && reply.length && reply.length.unit === "mm");
  if (mark.type === "circle") {
    if (!(patient && reply.radius && reply.radius.unit === "mm")) return true;
    const nums = circleNumbers(mark);
    return nums === null || nums.length === 0;
  }
  return false;
}

/**
 * How many of the circle's statistics NUMs the uncoded-unit refusal
 * dropped, review S5: the statistics a finite reply carries whose unit
 * has no code in `UNIT_CODES`. The geometry NUMs may survive, so
 * `geometryWithheld` answers false and `withoutNumber` stays silent;
 * `buildDocuments` counts these dropped NUMs in `uncodedStats` and the
 * status line names the refusal instead of the four values vanishing.
 */
function withheldStatistics(mark) {
  if (mark.type !== "circle") return 0;
  const reply = mark.result;
  if (!reply || !reply.stats) return 0;
  if (UNIT_CODES[reply.stats.unit] !== undefined) return 0;
  return [reply.stats.max, reply.stats.min, reply.stats.mean, reply.stats.sd]
    .filter((value) => value !== undefined && value !== null && Number.isFinite(Number(value)))
    .length;
}

/** One CONTAINS NUM item with the UCUM code of `unit`. */
function numberItem(concept, value, unit, children = []) {
  const coded = unitCode(unit);
  return {
    relationship: "CONTAINS",
    valueType: "NUM",
    concept,
    number: value,
    unit: coded.code,
    unitMeaning: coded.meaning,
    children,
  };
}

/** The INFERRED FROM SCOORD of one graphic, with the image it names. */
function inferredGraphic(graphic, points, image) {
  return {
    relationship: "INFERRED_FROM",
    valueType: "SCOORD",
    concept: IMAGE_REGION,
    graphic,
    points,
    children: [imageItem(image, "SELECTED_FROM")],
  };
}

/**
 * The circle's NUM items, dcmjs's circle writer order of 17868 to 17896:
 * Perimeter, Area, Radius, Maximum, Minimum, Mean, Standard Deviation.
 * The geometry numbers ride the patient gate. The Perimeter and the
 * Radius are lengths in the calibration unit mm; the Area is pi times
 * the radius squared, so its unit is that length squared, the coded mm2,
 * review D3. The statistics are modality values in the modality's own
 * unit and do not depend on the calibration, P1-AC9. The Perimeter is
 * `2 * PI * r`, which the true circle gives exactly.
 */
function circleNumbers(mark) {
  const reply = mark.result;
  if (!reply || !reply.stats) return null;
  const patient = reply.calibration && PATIENT_MM.has(reply.calibration.source);
  const radius = reply.radius ? Number(reply.radius.value) : null;
  const area = reply.area ? Number(reply.area.value) : null;
  const geometryUnit = patient && reply.radius && reply.radius.unit === "mm" ? "mm" : null;
  const statsUnit = reply.stats.unit;
  // Review S5: a statistics unit outside the coded units has no
  // UCUM form, so the statistics NUMs are refused rather than written
  // with the probe's quietly wrong `(1, UCUM, "no units")`. The mark
  // then counts in withoutNumber when no number survives, the count the
  // status line names.
  const statsCoded = UNIT_CODES[statsUnit] !== undefined;
  const stat = (concept, value) =>
    value === null || !Number.isFinite(value) || !statsCoded
      ? null
      : numberItem(concept, Number(value.toPrecision(12)), statsUnit);
  const nums = [];
  if (geometryUnit !== null && radius !== null && Number.isFinite(radius)) {
    nums.push(numberItem(PERIMETER, Number((2 * Math.PI * radius).toPrecision(12)), geometryUnit));
  }
  if (geometryUnit !== null && area !== null && Number.isFinite(area)) {
    // The area arrives in mm2, pi times the radius squared, so its unit
    // is the coded mm2 and not the calibration length the Perimeter and
    // the Radius ride, review D3.
    nums.push(numberItem(AREA, Number(area.toPrecision(12)), "mm2"));
  }
  if (geometryUnit !== null && radius !== null && Number.isFinite(radius)) {
    nums.push(numberItem(RADIUS, Number(radius.toPrecision(12)), geometryUnit));
  }
  nums.push(stat(MAXIMUM, reply.stats.max === undefined ? null : Number(reply.stats.max)));
  nums.push(stat(MINIMUM, reply.stats.min === undefined ? null : Number(reply.stats.min)));
  nums.push(stat(MEAN, reply.stats.mean === undefined ? null : Number(reply.stats.mean)));
  nums.push(stat(STANDARD_DEVIATION, reply.stats.sd === undefined ? null : Number(reply.stats.sd)));
  return nums.filter((item) => item !== null);
}

/** One TID 1410 Measurement Group for one mark, or null for a kind this page does not save. */
export function markToGroup(mark, image) {
  if (!SAVED_KINDS.includes(mark.type)) return null;
  const children = [
    { relationship: "HAS_OBS_CONTEXT", valueType: "TEXT", concept: TRACKING, text: TRACKING_PREFIX + mark.type, children: [] },
  ];
  if (mark.tracking) {
    children.push({ relationship: "HAS_OBS_CONTEXT", valueType: "UIDREF", concept: TRACKING_UID, uid: mark.tracking, children: [] });
  }
  // The probe is dcmjs's own `Point$1` shape, 18031 to 18075: one NUM
  // (111010, DCM, "Center") whose value is 0 with the unit
  // (1, UCUM, "no units"), the POINT riding the NUM as its INFERRED FROM
  // child. The live modality value is not written as a NUM.
  if (mark.type === "probe" && mark.points.length === 1) {
    children.push(
      numberItem(CENTER, 0, "1", [inferredGraphic("POINT", [pair(mark.points[0])], image)]),
    );
    return { relationship: null, valueType: "CONTAINER", concept: GROUP, children };
  }
  // The bidirectional group is dcmjs's own shape, 17380 to 17428: two
  // NUMs, Long Axis then Short Axis, each with an INFERRED FROM POLYLINE
  // of its two endpoints. No ELLIPSE is written and no group-level Image
  // Region, which makes the group a TID 1501 group. When the patient
  // gate withholds the axes, the group is withheld whole, review D6's
  // ruling: TID 1410 row 5 permits one Image Region and the two
  // polylines would need two, so the conservative form writes nothing
  // TID 1410 forbids and invents no purpose code the plan does not
  // name. buildDocuments counts the withheld mark beside its not-saved
  // kinds and the status line names the gate. This is a plan amendment
  // the coordinator carries to the operator at completion.
  if (mark.type === "bidirectional" && mark.points.length === 4) {
    const axes = [
      ["length", LONG_AXIS, [pair(mark.points[0]), pair(mark.points[1])]],
      ["width", SHORT_AXIS, [pair(mark.points[2]), pair(mark.points[3])]],
    ];
    const reply = mark.result;
    const patient = reply && reply.calibration && PATIENT_MM.has(reply.calibration.source);
    for (const [side, concept, points] of axes) {
      const number = reply && reply[side] && patient && reply[side].unit === "mm"
        ? Number(Number(reply[side].value).toPrecision(12))
        : null;
      if (number === null) return null;
      const graphic = inferredGraphic("POLYLINE", points, image);
      children.push(numberItem(concept, number, "mm", [graphic]));
    }
    return { relationship: null, valueType: "CONTAINER", concept: GROUP, children };
  }
  // The circle is a TID 1501 group of NUMs whose CIRCLE SCOORD rides the
  // first NUM as its INFERRED FROM child, dcmjs 17908, when the row and
  // column spacing are equal, and rides as an ELLIPSE with the major axis
  // endpoints first otherwise. The CIRCLE graphic is the centre then the
  // rim, C.18.6.1.2.
  if (mark.type === "circle" && mark.points.length === 2) {
    const graphicPoints = [pair(mark.points[0]), pair(mark.points[1])];
    const nums = circleNumbers(mark);
    const anisotropic = mark.result && mark.result.calibration
      && mark.result.calibration.row_mm !== undefined
      && mark.result.calibration.row_mm !== mark.result.calibration.column_mm;
    const graphic = anisotropic
      ? { graphic: "ELLIPSE", points: ellipseGraphicPoints(mark) }
      : { graphic: "CIRCLE", points: graphicPoints };
    if (nums && nums.length) {
      nums[0].children.push(inferredGraphic(graphic.graphic, graphic.points, image));
      children.push(...nums);
      return { relationship: null, valueType: "CONTAINER", concept: GROUP, children };
    }
    // Review S4: a circle whose reply has no statistics, or whose
    // statistics unit has no code, writes the CIRCLE or ELLIPSE as the
    // group's own Image Region, which TID 1410 row 5 permits one of,
    // instead of being dropped from every count. buildDocuments counts
    // it in withoutNumber.
    children.push({
      relationship: "CONTAINS",
      valueType: "SCOORD",
      concept: IMAGE_REGION,
      graphic: graphic.graphic,
      points: graphic.points,
      children: [imageItem(image, "SELECTED_FROM")],
    });
    return { relationship: null, valueType: "CONTAINER", concept: GROUP, children };
  }
  const region = graphicOf(mark);
  if (region === null) return null;
  children.push({
    relationship: "CONTAINS",
    valueType: "SCOORD",
    concept: IMAGE_REGION,
    graphic: region.graphic,
    points: region.points,
    children: [imageItem(image, "SELECTED_FROM")],
  });
  const length = lengthNumber(mark);
  if (length !== null) {
    // CID 7460 gives the meaning of (mm, UCUM).
    children.push({ relationship: "CONTAINS", valueType: "NUM", concept: LENGTH, number: length, unit: "mm", unitMeaning: "millimeter", children: [] });
  }
  const angle = cobbNumber(mark);
  if (mark.type === "cobb" && angle !== null) {
    // dcmjs 0.52.2's Cobb writer, `CobbAngle$1` at 22147 to 22188 of
    // `build/dcmjs.es.js`, the version at 22180: the angle in degrees with the
    // UCUM deg unit and the CodingSchemeVersion 1.4 the reference writes
    // on the Measurement Units Code Sequence item. The version rides the
    // NUM item's optional `unitVersion`, so no other mark's output changes.
    children.push({ relationship: "CONTAINS", valueType: "NUM", concept: COBB_ANGLE, number: angle, unit: "deg", unitMeaning: "°", unitVersion: "1.4", children: [] });
  }
  if (mark.type === "text" || mark.type === "arrow") {
    children.push({ relationship: "CONTAINS", valueType: "TEXT", concept: COMMENT, text: String(mark.text || ""), children: [] });
  }
  return { relationship: null, valueType: "CONTAINER", concept: GROUP, children };
}

/**
 * The ELLIPSE graphic points of a circle on anisotropic spacing: the
 * major axis endpoints first, C.18.6.1.2. The axes are the index-space
 * ellipse the reply's `draw` names in page pixels, because the rim point
 * alone carries only the column radius. Without a draw the rim's own
 * offset is the only radius the mark carries.
 */
function ellipseGraphicPoints(mark) {
  const draw = mark.result && mark.result.draw;
  const [centre] = mark.points;
  const rx = draw && Number.isFinite(draw.rx) ? draw.rx : Math.abs(mark.points[1].x - centre.x);
  const ry = draw && Number.isFinite(draw.ry) ? draw.ry : Math.abs(mark.points[1].y - centre.y);
  const cx = draw && Number.isFinite(draw.cx) ? draw.cx : centre.x;
  const cy = draw && Number.isFinite(draw.cy) ? draw.cy : centre.y;
  return rx >= ry
    ? [
        { x: cx - rx, y: cy },
        { x: cx + rx, y: cy },
        { x: cx, y: cy - ry },
        { x: cx, y: cy + ry },
      ].map(pair)
    : [
        { x: cx, y: cy - ry },
        { x: cx, y: cy + ry },
        { x: cx - rx, y: cy },
        { x: cx + rx, y: cy },
      ].map(pair);
}

function same(a, b) {
  return a[0] === b[0] && a[1] === b[1];
}

/**
 * Whether `value` is within a relative 1e-3 of `want`, at least 1e-3 pixel,
 * for an ellipse centre another writer may have rounded differently. This is
 * much wider than one float32 step.
 */
function near(value, want) {
  return Math.abs(value - want) <= 1e-3 * Math.max(1, Math.abs(want));
}

/** The page mark for one SCOORD, or a reason it is not one. */
function markOf(graphic, points, kind) {
  const xy = (point) => ({ x: point[0], y: point[1] });
  if (graphic === "POINT" && points.length === 1) return { type: "text", points: [xy(points[0])] };
  if (graphic === "CIRCLE" && points.length === 2 && kind === "circle") {
    // PS3.3 C.18.6.1.2: the first point is the central pixel, the second
    // a pixel on the perimeter, which is the page's own circle shape.
    // The reversal is by the kind suffix: a CIRCLE region in a group the
    // tracking identifier does not mark as a circle is a region this
    // page does not draw, because the page's measured circle rides the
    // first NUM's INFERRED FROM child, and the group-level CIRCLE is the
    // numberless form review S4 adds.
    return { type: "circle", points: points.map(xy) };
  }
  if (graphic === "POLYLINE" && points.length === 2 && !same(points[0], points[1])) {
    // The height and the arrow reload by their kind suffix, F-263
    // phase 1; a length is the default two-point polyline.
    const type = kind === "height" ? "height" : kind === "arrow" ? "arrow" : "length";
    return { type, points: points.map(xy) };
  }
  if (graphic === "POLYLINE" && points.length === 4 && !same(points[0], points[3])) {
    // The Cobb angle saves its four points in line order.
    if (kind === "cobb") return { type: "cobb", points: points.map(xy) };
    return null;
  }
  if (graphic === "POLYLINE" && points.length >= 4 && same(points[0], points[points.length - 1])) {
    const open = points.slice(0, -1);
    const [a, b, c, d] = open;
    const square = open.length === 4 && a[1] === b[1] && b[0] === c[0] && c[1] === d[1] && d[0] === a[0];
    if (kind === "rect" && square) {
      return { type: "rect", points: [{ x: Math.min(a[0], c[0]), y: Math.min(a[1], c[1]) }, { x: Math.max(a[0], c[0]), y: Math.max(a[1], c[1]) }] };
    }
    // A spline or livewire ring comes back as the freeform it measures
    // like, F-263 phase 1.
    return { type: "contour", points: open.map(xy) };
  }
  if (graphic === "ELLIPSE" && points.length === 4) {
    const [p0, p1, p2, p3] = points;
    const across = p0[1] === p1[1] && p2[0] === p3[0];
    const down = p0[0] === p1[0] && p2[1] === p3[1];
    if (across || down) {
      const xs = across ? [p0[0], p1[0]] : [p2[0], p3[0]];
      const ys = across ? [p2[1], p3[1]] : [p0[1], p1[1]];
      const cx = across ? p2[0] : p0[0];
      const cy = across ? p0[1] : p2[1];
      if (near(cx, (xs[0] + xs[1]) / 2) && near(cy, (ys[0] + ys[1]) / 2)) {
        return { type: "ellipse", points: [{ x: Math.min(...xs), y: Math.min(...ys) }, { x: Math.max(...xs), y: Math.max(...ys) }] };
      }
    }
  }
  return null;
}

/** The IMAGE a SCOORD names, or undefined. */
function imageOf(scoord) {
  return scoord && scoord.children
    ? scoord.children.find((item) => item.valueType === "IMAGE" && item.relationship === "SELECTED_FROM")
    : undefined;
}

function referenceOfImage(image) {
  return image.frame === undefined
    ? { sopInstance: image.sopInstance }
    : { sopInstance: image.sopInstance, frame: image.frame };
}

/**
 * One group as a page mark and the image it names, or `{ reason }`.
 * `geometry` is a group with no image region, such as the NUM-only F-097
 * shape, and `graphic` is a region this page does not draw.
 *
 * F-263 phase 1 adds the TID 1501 shapes whose graphic rides a NUM's
 * INFERRED FROM child instead of a group-level region: the circle, the
 * probe, and the bidirectional's two axes, which stood as the group's
 * own CONTAINS children when the numbers were withheld under the
 * patient gate. Since review D6's ruling the writer withholds that
 * group whole, and the reader keeps answering the shape.
 */
export function groupToMark(group) {
  if (!group || group.valueType !== "CONTAINER") return { reason: "geometry" };
  let kind = "";
  let tracking = "";
  let text = "";
  let region = null;
  const numbers = [];
  const graphics = [];
  for (const item of group.children) {
    if (item.valueType === "TEXT" && item.concept.value === TRACKING.value && item.text.startsWith(TRACKING_PREFIX)) {
      kind = item.text.slice(TRACKING_PREFIX.length);
    } else if (item.valueType === "UIDREF" && item.concept.value === TRACKING_UID.value) {
      tracking = item.uid;
    } else if (item.valueType === "TEXT" && item.concept.value === COMMENT.value) {
      text = item.text;
    } else if (item.valueType === "NUM") {
      numbers.push(item);
    } else if (item.valueType === "SCOORD") {
      if (region === null) region = item;
      else graphics.push(item);
    }
  }
  // The bidirectional: the two axis NUMs carry their INFERRED FROM
  // polylines, or the two polylines stand alone when the numbers were
  // withheld under the patient gate, P1-AC9. The writer withholds the
  // whole group in that case since review D6's ruling, so a group of
  // two bare polylines is one a foreign writer held, and the reader
  // still answers it. Long axis first, then short.
  if (kind === "bidirectional") {
    const axes = [];
    for (const item of numbers) {
      const graphic = (item.children || []).find((child) => child.valueType === "SCOORD");
      if (graphic && graphic.graphic === "POLYLINE" && graphic.points.length === 2) axes.push(graphic);
    }
    for (const graphic of region === null ? graphics : [region, ...graphics]) {
      if (graphic.graphic === "POLYLINE" && graphic.points.length === 2) axes.push(graphic);
    }
    if (axes.length !== 2) return { reason: "graphic" };
    const image = imageOf(axes[0]);
    if (!image) return { reason: "geometry" };
    const mark = {
      type: "bidirectional",
      points: [
        { x: axes[0].points[0][0], y: axes[0].points[0][1] },
        { x: axes[0].points[1][0], y: axes[0].points[1][1] },
        { x: axes[1].points[0][0], y: axes[1].points[0][1] },
        { x: axes[1].points[1][0], y: axes[1].points[1][1] },
      ],
    };
    mark.tracking = tracking;
    return { mark, reference: referenceOfImage(image) };
  }
  if (region) {
    const image = imageOf(region);
    if (!image) return { reason: "geometry" };
    const mark = markOf(region.graphic, region.points, kind);
    if (!mark || (mark.type === "text" && text === "")) return { reason: "graphic" };
    if (mark.type === "text") mark.text = text;
    mark.tracking = tracking;
    return { mark, reference: referenceOfImage(image) };
  }
  // The circle: the first NUM carries the CIRCLE or ELLIPSE graphic as
  // its INFERRED FROM child, dcmjs 17908. An ELLIPSE reloads as the
  // ellipse box mark, because the millimetre radius of an anisotropic
  // circle needs the spacing the group does not carry.
  if (kind === "circle") {
    for (const item of numbers) {
      const graphic = (item.children || []).find((child) => child.valueType === "SCOORD");
      const image = imageOf(graphic);
      if (!graphic || !image) continue;
      const mark = markOf(graphic.graphic, graphic.points, kind);
      if (!mark) return { reason: "graphic" };
      mark.tracking = tracking;
      return { mark, reference: referenceOfImage(image) };
    }
    return { reason: "graphic" };
  }
  // The probe: the Center NUM carries the POINT graphic, `Point$1` 18074.
  if (kind === "probe") {
    for (const item of numbers) {
      const graphic = (item.children || []).find((child) => child.valueType === "SCOORD");
      const image = imageOf(graphic);
      if (!graphic || !image || graphic.graphic !== "POINT" || graphic.points.length !== 1) continue;
      const mark = { type: "probe", points: [{ x: graphic.points[0][0], y: graphic.points[0][1] }] };
      mark.tracking = tracking;
      return { mark, reference: referenceOfImage(image) };
    }
    return { reason: "graphic" };
  }
  return { reason: "geometry" };
}

/**
 * The page's annotation record, F-284 slice B. One group for one mark, a
 * CONTAINS child of the record's CONTAINER root. The builder writes every
 * kind's geometry itself, in drawn order and at full double precision,
 * never reading `mark.result`, so the rebuild restores the drawn mark
 * exactly and needs no measurement reply. It reuses only `markToGroup`'s
 * concept codes and tracking items, and appends the 99OCELLI items. The
 * IMAGE child is omitted when either UID is empty, because the content
 * tree refuses an IMAGE item whose SOP Class UID or whose SOP Instance UID
 * is empty. Returns null for a kind the builder does not write.
 */
export function markToRecordGroup(mark) {
  if (!mark || typeof mark.type !== "string" || mark.type === "dragprobe") return null;
  const points = Array.isArray(mark.points) ? mark.points : [];
  if (!points.every((point) => point && Number.isFinite(point.x) && Number.isFinite(point.y))) return null;
  const graphic = (type, items) => ({
    relationship: "CONTAINS",
    valueType: "SCOORD",
    concept: IMAGE_REGION,
    graphic: type,
    points: items.map((point) => [point.x, point.y]),
    children: [],
  });
  const children = [
    { relationship: "HAS_OBS_CONTEXT", valueType: "TEXT", concept: TRACKING, text: TRACKING_PREFIX + mark.type, children: [] },
  ];
  if (mark.tracking) {
    children.push({ relationship: "HAS_OBS_CONTEXT", valueType: "UIDREF", concept: TRACKING_UID, uid: mark.tracking, children: [] });
  }
  children.push({
    relationship: "CONTAINS",
    valueType: "CODE",
    concept: KIND,
    code: { scheme: LOCAL_SCHEME, value: mark.type, meaning: "Ocelli mark kind" },
    children: [],
  });
  if (typeof mark.color === "string" && mark.color.length > 0) {
    children.push({ relationship: "CONTAINS", valueType: "TEXT", concept: COLOUR, text: mark.color, children: [] });
  }
  if (typeof mark.text === "string") {
    children.push({ relationship: "CONTAINS", valueType: "TEXT", concept: COMMENT, text: mark.text, children: [] });
  }
  if (Number.isFinite(mark.size) && mark.size > 0) {
    children.push({ relationship: "CONTAINS", valueType: "NUM", concept: TEXT_SIZE, number: mark.size, unit: "1", children: [] });
  }
  if (mark.type === "spline") {
    if (points.length < 3) return null;
    children.push({ relationship: "CONTAINS", valueType: "SCOORD", concept: SPLINE_CONTROL_POINTS, graphic: "POLYLINE", points: points.map((point) => [point.x, point.y]), children: [] });
    if (typeof mark.splineType === "string" && mark.splineType.length > 0) {
      children.push({ relationship: "CONTAINS", valueType: "CODE", concept: SPLINE_TYPE, code: { scheme: LOCAL_SCHEME, value: mark.splineType, meaning: "Spline type" }, children: [] });
      const scale = Number(String(mark.splineType).split(":")[1]);
      if (Number.isFinite(scale)) {
        children.push({ relationship: "CONTAINS", valueType: "NUM", concept: SPLINE_SCALE, number: scale, unit: "1", children: [] });
      }
    }
  } else if (mark.type === "livewire") {
    if (points.length < 2) return null;
    children.push(graphic("POLYLINE", points));
    // A moved livewire is no longer the searched path its anchors
    // produced, and the page deletes the anchors then, so the anchors
    // ride only while they stand.
    const anchors = Array.isArray(mark.anchors) ? mark.anchors : [];
    if (anchors.length) {
      if (!anchors.every((point) => point && Number.isFinite(point.x) && Number.isFinite(point.y))) return null;
      children.push({ relationship: "CONTAINS", valueType: "SCOORD", concept: LIVEWIRE_ANCHORS, graphic: "POLYLINE", points: anchors.map((point) => [point.x, point.y]), children: [] });
    }
  } else if (mark.type === "etdrs") {
    // The grid's rings are the constants 0.5, 1.5 and 3 mm at
    // packages/core/src/marks.ts, so the record holds the centre and the
    // row spacing the placement read, and the rebuild recomputes the
    // marks from those two through `etdrsMarks`, never the displayed
    // image's facts, because an undo can run while an image of another
    // spacing is displayed.
    if (points.length !== 1) return null;
    if (!Number.isFinite(mark.rowSpacing) || mark.rowSpacing <= 0) return null;
    children.push(graphic("POINT", points));
    children.push({ relationship: "CONTAINS", valueType: "NUM", concept: ETDRS_ROW_SPACING, number: mark.rowSpacing, unit: "mm", children: [] });
  } else {
    // The drawn geometry as the group's own region, in drawn order. The
    // bidirectional holds its two axes as two polylines, long then short.
    if (mark.type === "probe" || mark.type === "text") {
      if (points.length !== 1) return null;
      children.push(graphic("POINT", points));
    } else if (mark.type === "bidirectional") {
      if (points.length !== 4) return null;
      children.push(graphic("POLYLINE", [points[0], points[1]]));
      children.push(graphic("POLYLINE", [points[2], points[3]]));
    } else if (mark.type === "angle") {
      if (points.length !== 3) return null;
      children.push(graphic("POLYLINE", points));
    } else if (mark.type === "cobb") {
      if (points.length !== 4) return null;
      children.push(graphic("POLYLINE", points));
    } else if (mark.type === "contour") {
      if (points.length < 3) return null;
      children.push(graphic("POLYLINE", points));
    } else if (
      mark.type === "rect" || mark.type === "ellipse" || mark.type === "circle"
      || mark.type === "length" || mark.type === "arrow" || mark.type === "height"
    ) {
      if (points.length !== 2) return null;
      children.push(graphic("POLYLINE", points));
    } else {
      return null;
    }
  }
  if (typeof mark.report === "string" && mark.report.length > 0) {
    // The saved document's SOP Instance UID, written by Save marks'
    // non-history refresh, so the rebuild restores the page's own
    // `report` and Load marks' replacement filter keeps working.
    children.push({ relationship: "CONTAINS", valueType: "UIDREF", concept: REPORT_ITEM, uid: mark.report, children: [] });
  }
  return { relationship: "CONTAINS", valueType: "CONTAINER", concept: GROUP, children };
}

/**
 * The whole record tree for one image's marks: a CONTAINER root holding
 * one group per mark, in drawn order, PS3.16 TID 1410 row 1's root with
 * the Measurement Groups as its CONTAINS children. `img` is the page's
 * mark image shape; the root carries no IMAGE itself, and each group's
 * IMAGE child is omitted when either UID is empty. One refused mark
 * refuses the whole record, so a commit writes nothing partial.
 */
export function marksToRecord(marks, img) {
  if (!Array.isArray(marks)) return null;
  const children = [];
  for (const mark of marks) {
    const group = markToRecordGroup(mark);
    if (!group) return null;
    if (img && img.sopClass && img.sopInstance) {
      group.children.push(imageItem(img, "SELECTED_FROM"));
    }
    children.push(group);
  }
  return { relationship: null, valueType: "CONTAINER", concept: GROUP, children };
}

/** One mark as the whole record tree, the single-mark form of `marksToRecord`. */
export function markToRecord(mark, img) {
  return marksToRecord([mark], img);
}

/**
 * The extended rebuild path of `groupToMark`: one record group back to a
 * page mark. It needs no image reference and no SOP Instance UID, so a
 * mark on an image without either still round-trips. The kind comes from
 * the tracking text, which the builder and the save path both write, and
 * the 99OCELLI KIND item is carried for readers of the tree alone, the
 * tracking text winning when the two disagree. The geometry comes from the
 * group's own SCOORD items at full doubles, and the colour, size, spline
 * type token, livewire anchors, ETDRS row spacing and saved report from
 * the private items. Returns `{ mark }` or `{ reason }`.
 */
export function recordGroupToMark(group) {
  if (!group || group.valueType !== "CONTAINER") return { reason: "geometry" };
  let kind = "";
  let tracking = "";
  let text = "";
  let hasText = false;
  let colour = "";
  let size = null;
  let splineType = "";
  let anchors = null;
  let rowSpacing = null;
  let report = "";
  const own = [];
  for (const item of group.children) {
    if (item.valueType === "TEXT" && item.concept.value === TRACKING.value && item.text.startsWith(TRACKING_PREFIX)) {
      kind = item.text.slice(TRACKING_PREFIX.length);
    } else if (item.valueType === "UIDREF" && item.concept.value === TRACKING_UID.value) {
      tracking = item.uid;
    } else if (item.valueType === "TEXT" && item.concept.value === COMMENT.value) {
      text = item.text;
      hasText = true;
    } else if (item.valueType === "TEXT" && item.concept.value === COLOUR.value) {
      colour = item.text;
    } else if (item.valueType === "NUM" && item.concept.value === TEXT_SIZE.value) {
      size = item.number;
    } else if (item.valueType === "CODE" && item.concept.value === SPLINE_TYPE.value) {
      splineType = item.code.value;
    } else if (item.valueType === "SCOORD" && item.concept.value === SPLINE_CONTROL_POINTS.value) {
      own.push(item);
    } else if (item.valueType === "SCOORD" && item.concept.value === LIVEWIRE_ANCHORS.value) {
      anchors = item.points.map((point) => ({ x: point[0], y: point[1] }));
    } else if (item.valueType === "NUM" && item.concept.value === ETDRS_ROW_SPACING.value) {
      rowSpacing = item.number;
    } else if (item.valueType === "UIDREF" && item.concept.value === REPORT_ITEM.value) {
      report = item.uid;
    } else if (item.valueType === "SCOORD" && item.concept.value === IMAGE_REGION.value) {
      own.push(item);
    }
  }
  if (!kind) return { reason: "geometry" };
  const pointsOf = (item) => item.points.map((point) => ({ x: point[0], y: point[1] }));
  const mark = { type: kind, points: [] };
  if (kind === "spline") {
    const held = own.find((item) => item.concept.value === SPLINE_CONTROL_POINTS.value);
    if (!held || held.graphic !== "POLYLINE" || held.points.length < 3) return { reason: "graphic" };
    mark.points = pointsOf(held);
    if (splineType) mark.splineType = splineType;
  } else if (kind === "livewire") {
    const held = own.find((item) => item.concept.value === IMAGE_REGION.value);
    if (!held || held.graphic !== "POLYLINE" || held.points.length < 2) return { reason: "graphic" };
    mark.points = pointsOf(held);
    if (anchors) mark.anchors = anchors;
  } else if (kind === "etdrs") {
    const held = own.find((item) => item.concept.value === IMAGE_REGION.value);
    if (!held || held.graphic !== "POINT" || held.points.length !== 1) return { reason: "graphic" };
    if (!Number.isFinite(rowSpacing) || rowSpacing <= 0) return { reason: "graphic" };
    mark.points = pointsOf(held);
    mark.rowSpacing = rowSpacing;
  } else if (kind === "probe" || kind === "text") {
    const held = own[0];
    if (!held || held.graphic !== "POINT" || held.points.length !== 1) return { reason: "graphic" };
    mark.points = pointsOf(held);
    if (kind === "text" && typeof text !== "string") return { reason: "graphic" };
    if (kind === "text") mark.text = text;
  } else if (kind === "bidirectional") {
    const lines = own.filter((item) => item.concept.value === IMAGE_REGION.value);
    if (lines.length !== 2 || lines.some((item) => item.graphic !== "POLYLINE" || item.points.length !== 2)) {
      return { reason: "graphic" };
    }
    mark.points = [...pointsOf(lines[0]), ...pointsOf(lines[1])];
  } else if (kind === "angle") {
    const held = own[0];
    if (!held || held.graphic !== "POLYLINE" || held.points.length !== 3) return { reason: "graphic" };
    mark.points = pointsOf(held);
  } else if (kind === "cobb") {
    const held = own[0];
    if (!held || held.graphic !== "POLYLINE" || held.points.length !== 4) return { reason: "graphic" };
    mark.points = pointsOf(held);
  } else if (kind === "contour") {
    const held = own[0];
    if (!held || held.graphic !== "POLYLINE" || held.points.length < 3) return { reason: "graphic" };
    mark.points = pointsOf(held);
  } else if (
    kind === "rect" || kind === "ellipse" || kind === "circle"
    || kind === "length" || kind === "arrow" || kind === "height"
  ) {
    const held = own[0];
    if (!held || held.graphic !== "POLYLINE" || held.points.length !== 2) return { reason: "graphic" };
    mark.points = pointsOf(held);
    // The arrow's editable label rides the same COMMENT the text mark's
    // does, so the rebuild restores it when the builder wrote one, an
    // arrow drawn without a label carrying none.
    if (kind === "arrow" && hasText) mark.text = text;
  } else {
    return { reason: "geometry" };
  }
  if (tracking) mark.tracking = tracking;
  if (colour) mark.color = colour;
  if (Number.isFinite(size)) mark.size = size;
  if (report) mark.report = report;
  return { mark };
}

/** The tracking UID one record group carries, or "" when it names none. */
export function groupTrackingUid(group) {
  if (!group || !Array.isArray(group.children)) return "";
  for (const item of group.children) {
    if (item.valueType === "UIDREF" && item.concept.value === TRACKING_UID.value) return item.uid;
  }
  return "";
}

function sameItem(a, b) {
  if (a === b) return true;
  if (Array.isArray(a) || Array.isArray(b)) {
    if (!Array.isArray(a) || !Array.isArray(b) || a.length !== b.length) return false;
    return a.every((item, index) => sameItem(item, b[index]));
  }
  if (!a || !b || typeof a !== "object" || typeof b !== "object") return a === b;
  const keys = Object.keys(a);
  if (keys.length !== Object.keys(b).length) return false;
  return keys.every((key) => Object.hasOwn(b, key) && sameItem(a[key], b[key]));
}

/**
 * The structural baseline the page's notes view is rebuilt against, the
 * groups matched by the tracking UID every group carries. The changed list
 * holds the UIDs whose group is new in `nextTree` or structurally differs
 * from the same UID's group in `previousTree`, and the kept list the UIDs
 * whose groups are structurally equal though different objects, which a
 * put's `contentTree` copy always produces. A group without a tracking UID
 * is always changed, and a null `previousTree` changes every group. The
 * comparison is structural, not by object identity, so after any put, undo
 * or redo only the groups that really changed rebuild their notes.
 */
export function changedGroups(previousTree, nextTree) {
  const changed = [];
  const kept = [];
  const before = new Map();
  for (const group of (previousTree && Array.isArray(previousTree.children)) ? previousTree.children : []) {
    const uid = groupTrackingUid(group);
    if (uid) before.set(uid, group);
  }
  for (const group of (nextTree && Array.isArray(nextTree.children)) ? nextTree.children : []) {
    const uid = groupTrackingUid(group);
    const previous = uid ? before.get(uid) : undefined;
    if (previous && sameItem(previous, group)) kept.push(uid);
    else changed.push(uid);
  }
  return { changed, kept };
}

/**
 * The stored Study Time copied verbatim, PS3.3 C.7.2.1, when it is a TM of
 * PS3.5 6.2. Anything else is written empty, which Type 2 allows.
 */
function studyTime(stored) {
  const text = String(stored || "");
  return /^[0-9]{2}(?:[0-9]{2}(?:[0-9]{2}(?:\.[0-9]{1,6})?)?)?$/u.test(text) ? text : "";
}

function studyDate(stored) {
  const text = String(stored || "");
  return /^[0-9]{8}$/u.test(text) ? text : "";
}

function referenceOf(image) {
  return { series: image.series, sopClass: image.sopClass, sopInstance: image.sopInstance };
}

function sourceOf(first, evidence, predecessors, state) {
  return {
    study: first.study,
    patientName: first.patientName || "",
    patientId: first.patientId || "",
    studyDate: studyDate(first.studyDate),
    studyTime: studyTime(first.studyTime),
    accession: first.accession || "",
    contentDate: state.contentDate,
    contentTime: state.contentTime,
    evidence,
    predecessors,
  };
}

function count(table, key) {
  table[key] = (table[key] || 0) + 1;
}

/**
 * Every document one save writes, built before any download starts.
 *
 * `state.entries` is one `{ image, marks, key }` per image with a mark or a
 * key flag. `state.predecessors` maps a study to the documents this page
 * loaded or saved for it earlier, lead amendment 3. One TID 1500 document
 * is written for each study with a saved mark and one Key Object Selection
 * for each study with a key image. A writer that returns nothing fails the
 * whole save, so `documents` is then empty and `failed` names the kind.
 */
export function buildDocuments(state) {
  const studies = new Map();
  const unsaved = {};
  let noUid = 0;
  let withoutNumber = 0;
  // Review S5: the statistics NUMs an uncoded statistics unit dropped,
  // counted per NUM, the count the status remark names.
  let uncodedStats = 0;
  const saved = { marks: 0, keyImages: 0 };
  for (const entry of state.entries) {
    const image = entry.image;
    const savable = entry.marks.filter((mark) => SAVED_KINDS.includes(mark.type));
    for (const mark of entry.marks) {
      if (!SAVED_KINDS.includes(mark.type)) count(unsaved, mark.type);
    }
    if (!image.sopInstance || !image.study || !image.series || !image.sopClass) {
      noUid += savable.length + (entry.key ? 1 : 0);
      continue;
    }
    let study = studies.get(image.study);
    if (!study) {
      study = { first: image, groups: [], groupEvidence: [], keys: [], keyEvidence: [] };
      studies.set(image.study, study);
    }
    for (const mark of savable) {
      const group = markToGroup(mark, image);
      if (group === null) {
        // Review D6's ruling: the patient gate withholds the
        // bidirectional's axes, so its group is withheld whole and the
        // mark is counted as not saved, by kind, with the status line
        // naming the gate.
        if (mark.type === "bidirectional") count(unsaved, mark.type);
        continue;
      }
      // The geometry numbers the patient gate withholds, P1-AC9: the
      // length's and the height's length, the Cobb angle and the
      // circle's Perimeter, Area and Radius, and since review S4 a
      // circle whose statistics never survive. The bidirectional is not
      // saved at all, review D6's ruling above. The circle's statistics
      // are modality values and are written regardless.
      if (geometryWithheld(mark)) withoutNumber += 1;
      uncodedStats += withheldStatistics(mark);
      study.groups.push(group);
      study.groupEvidence.push(referenceOf(image));
      saved.marks += 1;
    }
    if (entry.key) {
      study.keys.push(image.frames > 1
        ? { sopClass: image.sopClass, sopInstance: image.sopInstance, frame: image.frame + 1 }
        : { sopClass: image.sopClass, sopInstance: image.sopInstance });
      study.keyEvidence.push(referenceOf(image));
      saved.keyImages += 1;
    }
  }
  // Review pass 1, D2. A study this page saved or read a report for earlier
  // and whose marks are now all gone still gets a report, of no groups, so
  // the earlier one is replaced. `state.studies` gives an image of each study
  // in the folder to copy the study attributes from.
  // The operator's decision after review pass 10: the page's state lasts
  // for one open folder, so every report it remembers was read into this
  // folder or saved from it, and each of its marks is either shown, and so
  // in this save, or was deleted here. Every one of them is named.
  const earlier = state.predecessors || {};
  // Review pass 8, N3. With `state.changed`, a study no mark of which was
  // added, moved, deleted or edited, and no key image changed, since the
  // folder was opened or the study last saved gets no document. Without it
  // every study counts as changed.
  const changed = state.changed ? new Set(state.changed) : null;
  const unchangedStudy = (uid) => changed !== null && !changed.has(uid);
  // A study with a remembered report is considered, so an unchanged one is
  // counted and the status says why.
  for (const [uid, list] of Object.entries(earlier)) {
    const first = state.studies && state.studies[uid];
    if (!list.length || studies.has(uid) || !first) continue;
    studies.set(uid, { first, groups: [], groupEvidence: [], keys: [], keyEvidence: [] });
  }
  // A Key Object Selection needs at least one reference, PS3.16 TID 2010
  // rows 8 to 10, so a study whose last key image was unflagged is counted
  // and nothing is written for it.
  // Review pass 4, D3. Reports of a study in this folder that were read but
  // not placed whole, and have not been placed whole since. No save replaces
  // them, so their marks come back, and the status line says so.
  let kept = 0;
  for (const [uid, reports] of Object.entries(state.partialReports || {})) {
    if (!state.studies || !state.studies[uid] || unchangedStudy(uid)) continue;
    const named = new Set((earlier[uid] || []).map((one) => one.sopInstance));
    kept += new Set(reports.filter((sopInstance) => !named.has(sopInstance))).size;
  }
  let unflagged = 0;
  for (const uid of state.keyStudies || []) {
    // Review pass 2, D4. Only a study in this folder.
    if (!state.studies || !state.studies[uid] || unchangedStudy(uid)) continue;
    const study = studies.get(uid);
    if (!study || !study.keys.length) unflagged += 1;
  }
  const documents = [];
  const stamp = state.contentDate + "-" + String(state.contentTime).replace(/[^0-9]/gu, "");
  let index = 0;
  let cleared = 0;
  let unchanged = 0;
  const failed = (kind) => ({ documents: [], saved, unsaved, noUid, withoutNumber, uncodedStats, cleared: 0, unflagged, kept, unchanged, failed: kind });
  for (const [uid, study] of studies) {
    if (unchangedStudy(uid)) {
      unchanged += 1;
      continue;
    }
    const predecessors = earlier[uid] || [];
    // No second empty report when the only earlier reports were empty. A
    // report this page could not place whole is never a predecessor, so an
    // empty report never replaces it, review pass 3, D3.
    const replaceable = !predecessors.every((one) => one.empty);
    if (study.groups.length || (predecessors.length && replaceable)) {
      if (!study.groups.length) cleared += 1;
      const bytes = writeTid1500Groups(study.groups, sourceOf(study.first, study.groupEvidence, predecessors, state));
      const read = bytes === null ? null : readTid1500Groups(bytes);
      if (read === null) return failed("sr");
      index += 1;
      documents.push({
        kind: "sr",
        empty: !study.groups.length,
        study: uid,
        bytes,
        name: "ocelli-marks-" + stamp + "-" + index + ".dcm",
        reference: { series: read.series, sopClass: read.sopClass, sopInstance: read.sopInstance },
      });
    }
    if (study.keys.length) {
      const bytes = writeKeyObjects(study.keys, sourceOf(study.first, study.keyEvidence, [], state));
      const read = bytes === null ? null : readKeyObjects(bytes);
      if (read === null) return failed("ko");
      index += 1;
      documents.push({
        kind: "ko",
        study: uid,
        bytes,
        name: "ocelli-key-images-" + stamp + "-" + index + ".dcm",
        reference: { series: read.series, sopClass: DOCUMENT_CLASSES[3], sopInstance: read.sopInstance },
      });
    }
  }
  return { documents, saved, unsaved, noUid, withoutNumber, uncodedStats, cleared, unflagged, kept, unchanged, failed: "" };
}

/** One file's bytes as a TID 1500 or Key Object document, or null. */
export function readDocument(name, bytes) {
  const report = readTid1500Groups(bytes);
  if (report !== null) return { name, kind: "sr", ...report };
  const keys = readKeyObjects(bytes);
  if (keys !== null) return { name, kind: "ko", ...keys };
  return null;
}

function stampOf(document) {
  return [document.contentDate || "", Number(document.contentTime) || 0, document.instanceNumber || 0];
}

function newer(a, b) {
  const left = stampOf(a);
  const right = stampOf(b);
  if (left[0] !== right[0]) return left[0] > right[0];
  if (left[1] !== right[1]) return left[1] > right[1];
  return left[2] > right[2];
}

/**
 * Place loaded documents on the folder's images by SOP Instance UID and frame.
 *
 * `images` is one `{ key, sopInstance, frame, frames, columns, rows }` per
 * page image, `frame` counted from 0. `shown` is the Tracking Unique
 * Identifiers of marks already on the page. A TID 1500 document another
 * loaded document names as a predecessor is skipped, and so is one in
 * `replacedBefore`, the SOP Instance UIDs earlier reads into the open folder
 * named as replaced, the folder itself or Load marks, so the order of reads
 * does not matter, PS3.3 C.17.2 and review pass 6, D1. Among the Key Object
 * Selections this package wrote for a study only the newest by Content Date,
 * Content Time and Instance Number is shown, lead amendment 4. Each item not
 * placed is counted by reason in `unplaced`.
 */
export function placeDocuments(documents, images, shown, replacedBefore = new Set()) {
  const byInstance = new Map();
  for (const image of images) {
    if (!image.sopInstance) continue;
    const list = byInstance.get(image.sopInstance) || [];
    list.push(image);
    byInstance.set(image.sopInstance, list);
  }
  const unplaced = {};
  /** The page images one reference names, or a reason. */
  function target(reference, whole) {
    const list = byInstance.get(reference.sopInstance) || [];
    if (!list.length) return { reason: "missing" };
    const frames = new Set(list.map((image) => image.frame));
    if (frames.size !== list.length) return { reason: "duplicate" };
    const multi = list.some((image) => image.frames > 1);
    if (reference.frame === undefined) {
      if (!multi) return { images: list.filter((image) => image.frame === 0) };
      return whole ? { images: list } : { reason: "frameless" };
    }
    const found = list.filter((image) => image.frame === reference.frame - 1);
    return found.length ? { images: found } : { reason: "missing" };
  }
  const reports = [];
  const seenDocuments = new Set();
  for (const document of documents) {
    if (!document || seenDocuments.has(document.sopInstance)) continue;
    seenDocuments.add(document.sopInstance);
    reports.push(document);
  }
  const named = new Set(replacedBefore);
  for (const document of reports) {
    if (document.kind === "sr") for (const uid of document.predecessors) named.add(uid);
  }
  const replaced = [];
  const newest = new Map();
  for (const document of reports) {
    if (document.kind !== "ko" || document.manufacturer !== "Ocelli") continue;
    const best = newest.get(document.study);
    if (!best || newer(document, best)) newest.set(document.study, document);
  }
  const marks = [];
  const keys = [];
  const keyObjects = [];
  const tracked = new Set(shown);
  let repeated = 0;
  const wholly = [];
  const skipped = [];
  const hidden = new Set();
  // Review pass 5, D1. Every report a document of this read names as
  // replaced, whether or not that report was among these documents.
  const namedHere = new Set();
  for (const document of reports) {
    if (document.kind === "sr") for (const uid of document.predecessors) namedHere.add(uid);
  }
  // Review pass 4, D3. The reports not placed whole, which a later save
  // keeps, so the page can say their marks come back.
  const partial = [];
  for (const document of reports) {
    if (document.kind === "sr") {
      if (named.has(document.sopInstance)) {
        replaced.push(document.name);
        skipped.push(document);
        if (!namedHere.has(document.sopInstance)) hidden.add(document.study);
        continue;
      }
      if (document.unread) unplaced.unread = (unplaced.unread || 0) + document.unread;
      // Review pass 2, D5. Whether every group of this report is on the page
      // now, placed or already shown, so a later save includes it.
      let whole = !document.unread;
      for (const [group, item] of document.groups.entries()) {
        const found = groupToMark(item);
        if (found.reason) {
          count(unplaced, found.reason);
          whole = false;
          continue;
        }
        const placed = target(found.reference, false);
        if (placed.reason) {
          count(unplaced, placed.reason);
          whole = false;
          continue;
        }
        const image = placed.images[0];
        const inside = found.mark.points.every((point) => point.x >= 0 && point.y >= 0 && point.x <= image.columns && point.y <= image.rows);
        if (!inside) {
          count(unplaced, "outside");
          whole = false;
          continue;
        }
        if (found.mark.tracking && tracked.has(found.mark.tracking)) {
          repeated += 1;
          continue;
        }
        if (found.mark.tracking) tracked.add(found.mark.tracking);
        marks.push({ key: image.key, mark: found.mark, report: document.sopInstance, group });
      }
      if (whole) wholly.push(document);
      else partial.push({ study: document.study, sopInstance: document.sopInstance, reference: referenceOfDocument(document) });
    } else {
      if (document.manufacturer === "Ocelli" && newest.get(document.study) !== document) {
        replaced.push(document.name);
        continue;
      }
      keyObjects.push(document.name);
      for (const reference of document.references) {
        const placed = target(reference, true);
        if (placed.reason) {
          count(unplaced, placed.reason);
          continue;
        }
        for (const image of placed.images) if (!keys.includes(image.key)) keys.push(image.key);
      }
    }
  }
  // Review pass 1, N6, and review pass 2, D5. A later save includes a
  // report's content, and so names it as a predecessor, PS3.3 C.17.2, only
  // when every group of it is on the page. A report with a group unread or
  // not placed is not named, so no later report, empty or not, replaces it.
  // `empty` marks a report of no groups.
  const predecessors = wholly.map((document) => ({
    study: document.study,
    reference: referenceOfDocument(document),
    empty: document.groups.length === 0,
  }));
  // Review pass 7, D1. A report skipped as replaced is named too, so the next
  // save replaces what the page hid. Its content is included through the
  // document that names it, which PS3.3 Table C.17-2 allows.
  for (const document of skipped) {
    predecessors.push({ study: document.study, reference: referenceOfDocument(document), empty: false });
  }
  return {
    marks,
    keys,
    keyObjects,
    replaced,
    unplaced,
    repeated,
    predecessors,
    partial,
    named: Array.from(namedHere),
    hidden: Array.from(hidden),
  };
}

/**
 * Record one report the next save names, in the page's `record`, a Map of
 * study to entries, for the open folder. A report recorded twice keeps one
 * entry, which is empty only when both say so.
 */
export function rememberReport(record, study, entry) {
  const list = record.get(study) || [];
  const known = list.find((one) => one.sopInstance === entry.sopInstance);
  if (!known) list.push({ ...entry });
  else known.empty = Boolean(known.empty && entry.empty);
  record.set(study, list);
  return record;
}

/** Give an untracked group the same identifier on each read into this folder. */
export function stableTracking(stable, placed, fresh) {
  for (const one of placed.marks) {
    if (one.mark.tracking) continue;
    const key = one.report + "\0" + one.group;
    const tracking = stable.get(key) || fresh();
    stable.set(key, tracking);
    one.mark.tracking = tracking;
  }
}

function referenceOfDocument(document) {
  return { series: document.series, sopClass: document.sopClass, sopInstance: document.sopInstance };
}

/**
 * The page's record of reports placed only in part, by study and then by
 * SOP Instance UID, after one read. `replaced` is the page's one set of every
 * SOP Instance UID any read into the open folder has named as replaced,
 * PS3.3 C.17.2, and this
 * read's names join it. This read's partial reports are added, and every
 * report earlier reads kept that is now in the set is removed, because its
 * marks no longer come back once the document naming it is in the folder,
 * review pass 6, D1. A report this read placed in part is never in the set,
 * because `placeDocuments` skipped every report in it. The removed reports
 * are returned with their references, so the page still names them in the
 * next save, review pass 7, D1.
 */
export function notePartialReports(partialReports, placed, replaced = new Set()) {
  for (const uid of placed.named) replaced.add(uid);
  for (const { study, sopInstance, reference } of placed.partial) {
    const reports = partialReports.get(study) || new Map();
    reports.set(sopInstance, reference);
    partialReports.set(study, reports);
  }
  const removed = [];
  for (const [study, reports] of partialReports) {
    for (const [sopInstance, reference] of reports) {
      if (!replaced.has(sopInstance)) continue;
      reports.delete(sopInstance);
      removed.push({ study, reference });
    }
    if (!reports.size) partialReports.delete(study);
  }
  return removed;
}
