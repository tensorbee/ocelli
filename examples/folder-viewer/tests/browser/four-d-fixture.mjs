// Synthetic DICOM for the frame-rail checks. All identifiers and samples are generated.
import { Buffer } from "node:buffer";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { longEl, shortEl } from "../../../../tools/bench/src/viewer_work.mjs";

export const slices = 8;
export const times = 12;
const edge = 192;
const mr = "1.2.840.10008.5.1.4.1.1.4";
const ct = "1.2.840.10008.5.1.4.1.1.2";

const padded = (value, pad) => Buffer.from(value.length % 2 ? value + pad : value);
const text = (group, element, vr, value) =>
  shortEl(group, element, vr, padded(String(value), vr === "UI" ? "\0" : " "));
const us = (element, value) => {
  const word = Buffer.alloc(2);
  word.writeUInt16LE(value);
  return shortEl(0x0028, element, "US", word);
};

export function fixturePosition(index) {
  // A coprime stride scatters each slice and time in the display order.
  const logical = index * 35 % (times * slices);
  return { slice: logical % slices, time: Math.floor(logical / slices) };
}

function instance(series, index, slice, time, count) {
  const sop = count ? mr : ct;
  const seriesUid = `2.25.3332${series}`;
  const uid = `${seriesUid}.${index + 1}`;
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    text(0x0002, 0x0002, "UI", sop),
    text(0x0002, 0x0003, "UI", uid),
    text(0x0002, 0x0010, "UI", "1.2.840.10008.1.2.1"),
    text(0x0002, 0x0012, "UI", "2.25.333200"),
  ]);
  const length = Buffer.alloc(4);
  length.writeUInt32LE(meta.length);
  const pixels = Buffer.alloc(edge * edge * 2);
  // PS3.3 C.7.6.2.1.1 positions each plane. The fixed sentinels below
  // encode the two orthogonal coordinates independently of presentation.
  for (let y = 0; y < edge; y++) {
    for (let x = 0; x < edge; x++) {
      const bar = x >= 7 && x <= 13 && Math.abs(y - (12 + 21 * slice)) <= 3;
      const disc = (x - (30 + 12 * time)) ** 2 + (y - 96) ** 2 <= 25;
      pixels.writeUInt16LE(disc ? 4095 : bar ? 3000 : 100, 2 * (y * edge + x));
    }
  }
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(0x0002, 0x0000, "UL", length), meta,
    text(0x0008, 0x0016, "UI", sop), text(0x0008, 0x0018, "UI", uid),
    text(0x0008, 0x0060, "CS", count ? "MR" : "CT"),
    text(0x0008, 0x103e, "LO", series === 1 ? "Temporal MR" : series === 2 ? "Ordinary CT" : "Incomplete timing"),
    text(0x0010, 0x0010, "PN", ""), text(0x0010, 0x0020, "LO", ""),
    text(0x0018, 0x0050, "DS", "3"), text(0x0018, 0x0088, "DS", "3"),
    text(0x0020, 0x000d, "UI", "2.25.333201"), text(0x0020, 0x000e, "UI", seriesUid),
    text(0x0020, 0x0011, "IS", series), text(0x0020, 0x0013, "IS", index + 1),
    text(0x0020, 0x0032, "DS", `0\\0\\${3 * slice}`),
    text(0x0020, 0x0037, "DS", "1\\0\\0\\0\\1\\0"), text(0x0020, 0x0052, "UI", "2.25.333202"),
    ...(count ? [text(0x0020, 0x0100, "IS", time + 1), text(0x0020, 0x0105, "IS", count)] : []),
    us(0x0002, 1), text(0x0028, 0x0004, "CS", "MONOCHROME2"),
    us(0x0010, edge), us(0x0011, edge), text(0x0028, 0x0030, "DS", "1\\1"),
    us(0x0100, 16), us(0x0101, 12), us(0x0102, 11), us(0x0103, 0),
    text(0x0028, 0x1050, "DS", "2048"), text(0x0028, 0x1051, "DS", "4096"),
    longEl(0x7fe0, 0x0010, "OW", pixels),
  ]);
}

export function frameName(index) {
  return `frame-${String(index).padStart(2, "0")}.dcm`;
}

export function writeFourDFixture(folder) {
  for (let index = 0; index < slices * times; index++) {
    const { slice, time } = fixturePosition(index);
    writeFileSync(join(folder, frameName(index)), instance(1, index, slice, time, times));
  }
  for (let slice = 0; slice < 3; slice++) {
    writeFileSync(join(folder, `ordinary-${slice}.dcm`), instance(2, slice, slice, 0, 0));
  }
  writeFileSync(join(folder, "incomplete.dcm"), instance(3, 0, 0, 1, 2));
}
