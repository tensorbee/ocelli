// PS3.3 C.7.6.2.1.1, A.35, A.51, A.87 and C.37.1.2. The CT is
// 8x4 with 2 mm row spacing and 1 mm column spacing. The SR is a 4 mm
// horizontal line. The SEG contains two adjacent pixels at (3,1), (4,1).
import { Buffer } from "node:buffer";
import { longEl, shortEl } from "../../../../tools/bench/src/viewer_work.mjs";

export const study = "2.25.1441";
export const slideSeries = "2.25.1442";
export const slideInstance = "2.25.1443";
export const series = { image: "2.25.14902", annotations: "2.25.14903", ai: "2.25.14904" };
export const instances = { image: "2.25.14905", sr: "2.25.14906", seg: "2.25.14907",
  ann: "2.25.14908", wrong: "2.25.14909", delayed: "2.25.14910",
  cobb: "2.25.14912", wrongAnn: "2.25.14913" };
const ct = "1.2.840.10008.5.1.4.1.1.2";
const sr = "1.2.840.10008.5.1.4.1.1.88.33";
const seg = "1.2.840.10008.5.1.4.1.1.66.4";
const ann = "1.2.840.10008.5.1.4.1.1.91.1";
const slide = "1.2.840.10008.5.1.4.1.1.77.1.6";
const frame = "2.25.14911";
const syntax = "1.2.840.10008.1.2.1";
const orientation = "1\\0\\0\\0\\1\\0";
const position = "0\\0\\0";
const spacing = "2\\1";

function u32(n) {
  const bytes = Buffer.alloc(4);
  bytes.writeUInt32LE(n);
  return bytes;
}

function txt(group, element, vr, value) {
  const bytes = Buffer.from(String(value), "ascii");
  const elementForVr = vr === "UT" ? longEl : shortEl;
  return elementForVr(group, element, vr, bytes.length % 2 ?
    Buffer.concat([bytes, Buffer.from([vr === "UI" ? 0 : 32])]) : bytes);
}

function us(group, element, value) {
  const bytes = Buffer.alloc(2);
  bytes.writeUInt16LE(value);
  return shortEl(group, element, "US", bytes);
}

function floats(group, element, vr, values) {
  const bytes = Buffer.alloc(values.length * 4);
  values.forEach((value, index) => bytes.writeFloatLE(value, index * 4));
  return vr === "OF" ? longEl(group, element, vr, bytes) : shortEl(group, element, vr, bytes);
}

function ordered(elements) {
  return elements.toSorted((a, b) => a.readUInt16LE(0) - b.readUInt16LE(0) || a.readUInt16LE(2) - b.readUInt16LE(2));
}

function sequence(group, element, ...items) {
  return longEl(group, element, "SQ", Buffer.concat(items.flatMap(item => {
    const header = Buffer.alloc(8);
    header.writeUInt16LE(0xfffe, 0);
    header.writeUInt16LE(0xe000, 2);
    const data = Buffer.concat(ordered(item));
    header.writeUInt32LE(data.length, 4);
    return [header, data];
  })));
}

function part10(sop, instance, sourceSeries, elements) {
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])), txt(2, 2, "UI", sop), txt(2, 3, "UI", instance),
    txt(2, 0x10, "UI", syntax), txt(2, 0x12, "UI", "2.25.149"),
  ]);
  const dataset = ordered([txt(8, 0x16, "UI", sop), txt(8, 0x18, "UI", instance),
    txt(0x20, 0xd, "UI", study), txt(0x20, 0xe, "UI", sourceSeries), ...elements]);
  return Buffer.concat([Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", u32(meta.length)), meta, ...dataset]);
}

function imageAttributes(allocated) {
  return [
    us(0x28, 2, 1), txt(0x28, 4, "CS", "MONOCHROME2"), us(0x28, 0x10, 4),
    us(0x28, 0x11, 8), us(0x28, 0x100, allocated), us(0x28, 0x101, allocated),
    us(0x28, 0x102, allocated - 1), us(0x28, 0x103, 0),
  ];
}

function reference(sop, instance) {
  return [txt(8, 0x1150, "UI", sop), txt(8, 0x1155, "UI", instance)];
}

function code(value, meaning, scheme = "DCM") {
  return [txt(8, 0x100, "SH", value), txt(8, 0x102, "SH", scheme), txt(8, 0x104, "LO", meaning)];
}

function content(type, relationship, concept, elements) {
  return [txt(0x40, 0xa040, "CS", type), txt(0x40, 0xa010, "CS", relationship),
    sequence(0x40, 0xa043, concept), ...elements];
}

export function report(instance, target = instances.image, cobb = false) {
  const spatial = content("SCOORD", "CONTAINS", code("111030", "Image Region"), [
    txt(0x70, 0x23, "CS", "POLYLINE"), floats(0x70, 0x22, "FL", cobb ? [1.5, 1.5, 5.5, 1.5, 2.5, 2.5, 4.5, 3.5] : [1.5, 2.5, 5.5, 2.5]),
    sequence(0x40, 0xa730, content("IMAGE", "SELECTED FROM", code("121324", "Source Image"), [
      sequence(8, 0x1199, reference(ct, target)),
    ])),
  ]);
  const tracking = content("TEXT", "HAS OBS CONTEXT", code("112039", "Tracking Identifier"), [
    txt(0x40, 0xa160, "UT", "ocelli-folder-viewer:" + (cobb ? "cobb" : "length")),
  ]);
  const number = content("NUM", "CONTAINS", code("410668003", "Length", "SCT"), [
    sequence(0x40, 0xa300, [txt(0x40, 0xa30a, "DS", 4), sequence(0x40, 0x08ea, code("mm", "millimeter", "UCUM"))]),
  ]);
  const group = content("CONTAINER", "CONTAINS", code("125007", "Measurement Group"), [
    txt(0x40, 0xa050, "CS", "SEPARATE"), sequence(0x40, 0xa730, ...[tracking, spatial, ...(cobb ? [] : [number])]),
  ]);
  return part10(sr, instance, series.annotations, [
    txt(8, 0x60, "CS", "SR"), txt(0x40, 0xa040, "CS", "CONTAINER"),
    sequence(0x40, 0xa504, [txt(8, 0x105, "CS", "DCMR"), txt(0x40, 0xdb00, "CS", "1500")]),
    sequence(0x40, 0xa730, content("CONTAINER", "CONTAINS", code("126010", "Imaging Measurements"), [
      txt(0x40, 0xa050, "CS", "SEPARATE"), sequence(0x40, 0xa730, group),
    ])),
  ]);
}

export function fixtureObjects() {
  const binary = part10(seg, instances.seg, series.ai, [
    txt(8, 0x60, "CS", "SEG"), txt(0x20, 0x52, "UI", frame), ...imageAttributes(1),
    txt(0x28, 8, "IS", 1), txt(0x62, 1, "CS", "BINARY"),
    sequence(0x62, 2, [us(0x62, 4, 1), txt(0x62, 5, "LO", "Synthetic region")]),
    sequence(0x5200, 0x9229, [
      sequence(0x20, 0x9116, [txt(0x20, 0x37, "DS", orientation)]),
      sequence(0x28, 0x9110, [txt(0x28, 0x30, "DS", spacing)]),
    ]),
    sequence(0x5200, 0x9230, [
      sequence(0x20, 0x9113, [txt(0x20, 0x32, "DS", position)]),
      sequence(0x62, 0xa, [us(0x62, 0xb, 1)]),
      sequence(8, 0x9124, [sequence(8, 0x2112, reference(ct, instances.image))]),
    ]),
    longEl(0x7fe0, 0x10, "OB", Buffer.from([0, 0x18, 0, 0])),
  ]);
  const microscopy = (instance, target) => part10(ann, instance, series.annotations, [
    txt(8, 0x60, "CS", "ANN"), sequence(8, 0x1140, reference(slide, target)),
    txt(0x48, 0x301, "CS", "VOLUME"), txt(0x6a, 1, "CS", "2D"),
    sequence(0x6a, 2, [
      shortEl(0x6a, 0xc, "UL", u32(1)), txt(0x6a, 0xd, "CS", "YES"),
      floats(0x66, 0x16, "OF", [110, 90, 230, 90, 230, 200, 110, 200]),
      txt(0x70, 0x23, "CS", "RECTANGLE"),
    ]),
  ]);
  const image = part10(ct, instances.image, series.image, [
    txt(8, 0x60, "CS", "CT"), txt(0x20, 0x32, "DS", position),
    txt(0x20, 0x37, "DS", orientation), txt(0x20, 0x52, "UI", frame),
    txt(0x28, 0x30, "DS", spacing), ...imageAttributes(8),
    txt(0x28, 0x1050, "DS", 128), txt(0x28, 0x1051, "DS", 255),
    longEl(0x7fe0, 0x10, "OB", Buffer.from(Array.from({ length: 32 }, (_, i) => i * 7))),
  ]);
  return {
    [instances.image]: image, [instances.seg]: binary,
    [instances.ann]: microscopy(instances.ann, slideInstance),
    [instances.wrongAnn]: microscopy(instances.wrongAnn, "2.25.14999"),
    [instances.cobb]: report(instances.cobb, instances.image, true),
    [instances.sr]: report(instances.sr), [instances.delayed]: report(instances.delayed),
    [instances.wrong]: report(instances.wrong, "2.25.14999"),
  };
}
