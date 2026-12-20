// F-332 synthetic Frame Time fixture. Two explicit VR little endian
// multi-frame MR objects in one series. The first holds four frames at Frame
// Time 40 ms and z = 0, the second four at 50 ms and z = 1. A step inside a
// file is same-file and the step from the first file's last frame to the
// second file's first is cross-file. No patient attributes.
import { Buffer } from "node:buffer";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { longEl, shortEl } from "../../../../tools/bench/src/viewer_work.mjs";

const MR = "1.2.840.10008.5.1.4.1.1.4";
const EXPLICIT_LE = "1.2.840.10008.1.2.1";
const STUDY = "2.25.33200";
const SERIES = "2.25.33201";
const FRAME_OF_REFERENCE = "2.25.33202";

function text(value) {
  const bytes = Buffer.from(value, "latin1");
  return bytes.length % 2 ? Buffer.concat([bytes, Buffer.from(" ")]) : bytes;
}

function uid(value) {
  const bytes = Buffer.from(value, "latin1");
  return bytes.length % 2 ? Buffer.concat([bytes, Buffer.from([0])]) : bytes;
}

function u16(value) {
  const bytes = Buffer.alloc(2);
  bytes.writeUInt16LE(value);
  return bytes;
}

function u32(value) {
  const bytes = Buffer.alloc(4);
  bytes.writeUInt32LE(value);
  return bytes;
}

/** One multi-frame MR object, no patient data. */
export function frameTimeFile(instance, frames, milliseconds, z) {
  const meta = Buffer.concat([
    longEl(0x0002, 0x0001, "OB", Buffer.from([0, 1])),
    shortEl(0x0002, 0x0002, "UI", uid(MR)),
    shortEl(0x0002, 0x0003, "UI", uid(`2.25.3321${instance}`)),
    shortEl(0x0002, 0x0010, "UI", uid(EXPLICIT_LE)),
    shortEl(0x0002, 0x0012, "UI", uid("2.25.332")),
  ]);
  const pixels = Buffer.alloc(32 * 32 * 2 * frames);
  for (let at = 0; at < 32 * 32 * frames; at += 1) pixels.writeUInt16LE((at + instance * 97) % 1000, at * 2);
  const elements = [
    [0x00080016, shortEl(0x0008, 0x0016, "UI", uid(MR))],
    [0x00080018, shortEl(0x0008, 0x0018, "UI", uid(`2.25.3321${instance}`))],
    [0x00080060, shortEl(0x0008, 0x0060, "CS", text("MR"))],
    [0x00180050, shortEl(0x0018, 0x0050, "DS", text("1"))],
    [0x00181063, shortEl(0x0018, 0x1063, "DS", text(String(milliseconds)))],
    [0x0020000d, shortEl(0x0020, 0x000d, "UI", uid(STUDY))],
    [0x0020000e, shortEl(0x0020, 0x000e, "UI", uid(SERIES))],
    [0x00200013, shortEl(0x0020, 0x0013, "IS", text(String(instance)))],
    [0x00200032, shortEl(0x0020, 0x0032, "DS", text(`0\\0\\${z}`))],
    [0x00200037, shortEl(0x0020, 0x0037, "DS", text("1\\0\\0\\0\\1\\0"))],
    [0x00200052, shortEl(0x0020, 0x0052, "UI", uid(FRAME_OF_REFERENCE))],
    [0x00280002, shortEl(0x0028, 0x0002, "US", u16(1))],
    [0x00280004, shortEl(0x0028, 0x0004, "CS", text("MONOCHROME2"))],
    [0x00280008, shortEl(0x0028, 0x0008, "IS", text(String(frames)))],
    [0x00280010, shortEl(0x0028, 0x0010, "US", u16(32))],
    [0x00280011, shortEl(0x0028, 0x0011, "US", u16(32))],
    [0x00280030, shortEl(0x0028, 0x0030, "DS", text("1\\1"))],
    [0x00280100, shortEl(0x0028, 0x0100, "US", u16(16))],
    [0x00280101, shortEl(0x0028, 0x0101, "US", u16(16))],
    [0x00280102, shortEl(0x0028, 0x0102, "US", u16(15))],
    [0x00280103, shortEl(0x0028, 0x0103, "US", u16(0))],
    [0x7fe00010, longEl(0x7fe0, 0x0010, "OW", pixels)],
  ].sort((left, right) => left[0] - right[0]);
  return Buffer.concat([
    Buffer.alloc(128),
    Buffer.from("DICM"),
    shortEl(0x0002, 0x0000, "UL", u32(meta.length)),
    meta,
    ...elements.map((entry) => entry[1]),
  ]);
}

/** Writes the two files under `root/name` and returns that folder. */
export function writeTimingFolder(root, name = "timing") {
  const folder = join(root, name);
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, "a.dcm"), frameTimeFile(1, 4, 40, 0));
  writeFileSync(join(folder, "b.dcm"), frameTimeFile(2, 4, 50, 1));
  return folder;
}
