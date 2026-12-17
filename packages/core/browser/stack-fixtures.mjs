import { Buffer } from "node:buffer";

const SC_SOP = "1.2.840.10008.5.1.4.1.1.7";
const STUDY = "2.25.300001";
const SERIES = "2.25.300002";

function text(value) {
  return Buffer.from(value.length % 2 ? value + " " : value, "ascii");
}
function uid(value) {
  return Buffer.from(value.length % 2 ? value + "\0" : value, "ascii");
}
function words(values, signed = false) {
  const out = Buffer.alloc(values.length * 2);
  values.forEach((value, at) => (signed ? out.writeInt16LE(value, at * 2) : out.writeUInt16LE(value, at * 2)));
  return out;
}
/** Explicit VR little endian, PS3.5 7.1.2. */
function element(group, number, vr, value) {
  const long = ["OB", "OW", "SQ", "UN", "UT"].includes(vr);
  const head = Buffer.alloc(long ? 12 : 8);
  head.writeUInt16LE(group, 0);
  head.writeUInt16LE(number, 2);
  head.write(vr, 4, "ascii");
  if (long) head.writeUInt32LE(value.length, 8);
  else head.writeUInt16LE(value.length, 6);
  return Buffer.concat([head, value]);
}
function item(bytes) {
  const head = Buffer.alloc(8);
  head.writeUInt16LE(0xfffe, 0);
  head.writeUInt16LE(0xe000, 2);
  head.writeUInt32LE(bytes.length, 4);
  return Buffer.concat([head, bytes]);
}
function part10(instance, dataset, modality = "OT") {
  const meta = Buffer.concat([
    element(2, 1, "OB", Buffer.from([0, 1])),
    element(2, 2, "UI", uid(SC_SOP)),
    element(2, 3, "UI", uid(instance)),
    element(2, 0x10, "UI", uid("1.2.840.10008.1.2.1")),
    element(2, 0x12, "UI", uid("2.25.300099")),
  ]);
  const length = Buffer.alloc(4);
  length.writeUInt32LE(meta.length);
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), element(2, 0, "UL", length), meta,
    element(8, 0x16, "UI", uid(SC_SOP)), element(8, 0x18, "UI", uid(instance)), element(8, 0x60, "CS", text(modality)),
    element(0x20, 0xd, "UI", uid(STUDY)), element(0x20, 0xe, "UI", uid(SERIES)),
    ...dataset,
  ]);
}

/** F-301. A 16-bit unsigned monochrome instance, rescale 1 and 0. */
function monoInstance(instance, options = {}) {
  const { columns = 4, rows = 2, pixels = MONO, photometric = "MONOCHROME2", window = [128, 256] } = options;
  const dataset = [
    element(0x28, 2, "US", words([1])), element(0x28, 4, "CS", text(photometric)), element(0x28, 8, "IS", text("1")),
    element(0x28, 0x10, "US", words([rows])), element(0x28, 0x11, "US", words([columns])),
  ];
  if (options.spacing !== undefined) dataset.push(element(0x28, 0x30, "DS", text(options.spacing)));
  dataset.push(
    element(0x28, 0x100, "US", words([16])), element(0x28, 0x101, "US", words([16])),
    element(0x28, 0x102, "US", words([15])), element(0x28, 0x103, "US", words([0])),
    element(0x28, 0x1050, "DS", text(String(window[0]))), element(0x28, 0x1051, "DS", text(String(window[1]))),
    element(0x28, 0x1052, "DS", text("0")), element(0x28, 0x1053, "DS", text("1")),
    element(0x7fe0, 0x10, "OW", words(pixels)),
  );
  return part10(instance, dataset, options.modality ?? "OT");
}

// F-301's 4 by 2 stored row-major values. Window 128 and 256 LINEAR, PS3.3
// C.11.2.1.2: c' = 127.5 and w' = 255, so 0 takes ymin, nothing exceeds
// c' + w'/2 = 255, and otherwise y = ((x - 127.5) / 255 + 0.5) * 255 = x.
// Each stored value draws as itself.
const MONO = [0, 40, 80, 120, 160, 200, 240, 255];

/** F-301. Instances generated on first request, by route and number. */
const GENERATED = new Map();
function generated(path) {
  const match = /^\/(seq|mem|ct|pt)\/(\d+)\.dcm$/.exec(path);
  if (match === null) return null;
  const [, route, digits] = match;
  const n = Number(digits);
  if (!GENERATED.has(path)) {
    const instance = `2.25.3012${["seq", "mem", "ct", "pt"].indexOf(route)}${n}`;
    if (route === "seq") GENERATED.set(path, monoInstance(instance));
    if (route === "mem") GENERATED.set(path, monoInstance(instance, { columns: 64, rows: 64, pixels: new Array(4096).fill(10 + (n % 200)) }));
    if (route === "ct") {
      const pixels = Array.from({ length: 512 * 512 }, (_, at) => (at + n * 37) % 4096);
      GENERATED.set(path, monoInstance(instance, { columns: 512, rows: 512, pixels, window: [2048, 4096], modality: "CT" }));
    }
    if (route === "pt") {
      const pixels = Array.from({ length: 128 * 128 }, (_, at) => (at + n * 11) % 1000);
      GENERATED.set(path, monoInstance(instance, { columns: 128, rows: 128, pixels, window: [400, 800], modality: "PT" }));
    }
  }
  return GENERATED.get(path);
}

export { MONO, element, generated, item, monoInstance, part10, text, words };
