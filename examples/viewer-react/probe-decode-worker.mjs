/**
 * F-202 AC10, the React probe's decode-in-worker case's worker script.
 *
 * Probe-owned. The demo's own worker, src/core-worker.ts, decodes nothing
 * and is unchanged. This script is served by the probe at
 * /probe-decode-worker.mjs on the invented origin http://ocelli.test, under
 * the probe's own worker response policy with 'wasm-unsafe-eval', while the
 * case's page response carries the same policy without it.
 *
 * The script imports the built @ocelli/core leaf module /lib/ocelli-core/bulk.js
 * and the decode glue /lib/ocelli-wasm-decode/ocelli_wasm.js, instantiates the
 * decode module, stages one wholly synthetic 1 by 1 Part 10 instance through
 * the landed holdSessionBytes, and decodes one frame. It reports the drawn
 * sample count and the record's parse count back to the probe, so the probe
 * can assert the decode ran in the worker under the policy and parsed once.
 *
 * The Part 10 bytes are written here from the encoding rules, not copied from
 * an implementation: PS3.5 7.1's explicit VR little endian element structure,
 * PS3.5 A.4's file meta group with its group length, and PS3.3 C.7.6.3.1's
 * image pixel module for a 1 by 1, 8-bit, 1-sample MONOCHROME2 image whose
 * window centre 128 and width 256 make the stored value 100 display inside
 * the ramp. Pixel Data is OB, so the value carries PS3.5's even padding.
 *
 * Expected values, hand-derived from that declaration: the body stages with
 * the route's stage result 1, the decode draws one monochrome modality
 * sample, which the route stores as one f32, 4 bytes, and the facts
 * record's parse count at offset 68 reads 1, because the body is parsed once
 * at stage time and never again.
 */

const STUDY = "2.25.249001";
const SERIES = "2.25.249002";
const INSTANCE = "2.25.2490003";
const BOUNDARY = "ocelli-f202-probe";
const SOP = "1.2.840.10008.5.1.4.1.1.7";
const IMPLEMENTATION = "2.25.249099";
const TRANSFER_SYNTAX = "1.2.840.10008.1.2.1";

const violations = [];
self.addEventListener("securitypolicyviolation", (event) => {
  violations.push(`${event.effectiveDirective} ${event.blockedURI}`);
});

function ascii(text) {
  return Uint8Array.from(text, (character) => character.charCodeAt(0));
}

/** VR UI and CS and DS values pad to even length, PS3.5 6.2. */
function textValue(vr, text) {
  const pad = vr === "UI" ? "\0" : " ";
  return ascii(text.length % 2 === 0 ? text : text + pad);
}

function u16(value) {
  const bytes = new Uint8Array(2);
  new DataView(bytes.buffer).setUint16(0, value, true);
  return bytes;
}

function u32(value) {
  const bytes = new Uint8Array(4);
  new DataView(bytes.buffer).setUint32(0, value, true);
  return bytes;
}

/** Short-form VR element: tag, VR, 16-bit length, value. PS3.5 7.1.1. */
function shortElement(group, element, vr, value) {
  const head = new Uint8Array(8);
  const view = new DataView(head.buffer);
  view.setUint16(0, group, true);
  view.setUint16(2, element, true);
  head.set(ascii(vr), 4);
  view.setUint16(6, value.length, true);
  return concat(head, value);
}

/** Long-form VR element: tag, VR, two reserved bytes, 32-bit length. */
function longElement(group, element, vr, value) {
  const head = new Uint8Array(12);
  const view = new DataView(head.buffer);
  view.setUint16(0, group, true);
  view.setUint16(2, element, true);
  head.set(ascii(vr), 4);
  view.setUint32(8, value.length, true);
  return concat(head, value);
}

function usElement(group, element, value) {
  return shortElement(group, element, "US", u16(value));
}

function concat(...parts) {
  const total = parts.reduce((sum, part) => sum + part.length, 0);
  const out = new Uint8Array(total);
  let offset = 0;
  for (const part of parts) {
    out.set(part, offset);
    offset += part.length;
  }
  return out;
}

function buildPart10() {
  const afterGroupLength = concat(
    longElement(0x0002, 0x0001, "OB", Uint8Array.of(0x00, 0x01)),
    shortElement(0x0002, 0x0002, "UI", textValue("UI", SOP)),
    shortElement(0x0002, 0x0003, "UI", textValue("UI", INSTANCE)),
    shortElement(0x0002, 0x0010, "UI", textValue("UI", TRANSFER_SYNTAX)),
    shortElement(0x0002, 0x0012, "UI", textValue("UI", IMPLEMENTATION)),
  );
  const meta = concat(
    shortElement(0x0002, 0x0000, "UL", u32(afterGroupLength.length)),
    afterGroupLength,
  );
  const dataset = concat(
    shortElement(0x0008, 0x0016, "UI", textValue("UI", SOP)),
    shortElement(0x0008, 0x0018, "UI", textValue("UI", INSTANCE)),
    shortElement(0x0008, 0x0060, "CS", textValue("CS", "OT")),
    shortElement(0x0020, 0x000d, "UI", textValue("UI", STUDY)),
    shortElement(0x0020, 0x000e, "UI", textValue("UI", SERIES)),
    usElement(0x0028, 0x0002, 1),
    shortElement(0x0028, 0x0004, "CS", textValue("CS", "MONOCHROME2")),
    usElement(0x0028, 0x0010, 1),
    usElement(0x0028, 0x0011, 1),
    usElement(0x0028, 0x0100, 8),
    usElement(0x0028, 0x0101, 8),
    usElement(0x0028, 0x0102, 7),
    usElement(0x0028, 0x0103, 0),
    shortElement(0x0028, 0x1050, "DS", textValue("DS", "128")),
    shortElement(0x0028, 0x1051, "DS", textValue("DS", "256")),
    longElement(0x7fe0, 0x0010, "OB", Uint8Array.of(100, 0x00)),
  );
  const preamble = new Uint8Array(128);
  return concat(preamble, ascii("DICM"), meta, dataset);
}

/** The multipart envelope the route's stage entry reads, one part, one file. */
function buildBody(file) {
  const head = ascii(
    `--${BOUNDARY}\r\n` +
    "Content-Type: application/dicom\r\n" +
    `Content-Location: https://synthetic.invalid/instances/${INSTANCE}\r\n` +
    `Content-Length: ${file.length}\r\n\r\n`,
  );
  const tail = ascii(`\r\n--${BOUNDARY}--\r\n`);
  return concat(head, file, tail);
}

function fail(code, detail) {
  postMessage({ ok: false, code, detail, violations });
}

try {
  const bulk = await import("/lib/ocelli-core/bulk.js");
  const glue = await import("/lib/ocelli-wasm-decode/ocelli_wasm.js");
  const instance = await glue.default();

  const body = buildBody(buildPart10());
  // The route's exports are the glue module's own functions, which close
  // over the instantiated module; the init return carries the raw wasm
  // exports, whose `memory` is the one bulk writes through.
  const adapter = {
    memory: instance.memory,
    alloc: (length) => glue.alloc(length),
    bulk_ticket: () => glue.bulk_ticket(),
    release_bulk: (ticket) => glue.release_bulk(ticket),
  };
  const ticket = bulk.holdSessionBytes(adapter, body, 0);
  if (ticket === 0) {
    fail("staged", "holdSessionBytes returned ticket 0");
  } else {
    const staged = glue.stage_body(
      ticket, body.length, BOUNDARY, STUDY, SERIES, INSTANCE,
    );
    if (staged !== 1) {
      fail("staged", `stage_body returned ${staged}`);
    } else {
      // One frame of a 1 by 1 monochrome image draws one modality sample,
      // and the route's monochrome sample buffer is f32, 4 bytes per pixel.
      const samples = glue.decode_staged(0, STUDY, SERIES, INSTANCE);
      const samplePtr = glue.sample_ptr();
      const drawn = bulk.exportDecodedFrame(instance, samplePtr, samples);
      const factsPtr = glue.facts_ptr();
      const record = bulk.exportDecodedFrame(instance, factsPtr, 76);
      // exportDecodedFrame returns a fresh ArrayBuffer, so the view is over
      // it directly. Offset 68 is the route's own 76-byte record layout,
      // read little endian, the byte order the WebAssembly specification
      // fixes for wasm32.
      const parseCount = new DataView(record).getUint32(68, true);
      glue.release_body();
      postMessage({
        ok: true,
        samples,
        drawnByteLength: drawn.byteLength,
        parseCount,
        violations,
      });
    }
  }
} catch (error) {
  fail("decode", String(error));
}
