// F-280 AC19. A remote command batch held before frame flush is superseded
// by a newer choice on the same viewport. Releasing the flush drops the
// older batch, and the page's committed state and final canvas show the
// newer choice. The flush gate wraps remoteFlushBatch from the control, the
// same wrap point observeRegionGestureOwnership uses for applyRegion, and
// records each batch's captured windowChoice, the entry point's epoch, at
// dispatch. One epoch: the gate compares the batch's captured windowChoice
// against the entry point's, and F-202's owner.choice stays the per-batch
// retirement identity beside it (review pass 1, S1). No worker receipt
// exists and none is added: the pin is the page's own epoch check at flush.
//
// PS3.3 C.11.2.1.2.1 LINEAR_EXACT, x <= c - w/2 -> 0 and x > c + w/2 -> 255.
// The staged fixture is the quadrant image at centre 127.5, width 255, so
// the stored 0, 64, 128, 255 map to the same display bytes and every window
// pair draws a distinguishable frame. The remote W/L drag maps client
// deltas from remoteWindowCandidate's origin at the speed
// max(0.5, width / 200), so each drag's origin is the window the page
// published or queued before it, never the facts again (review pass 1, D5):
//   warm-up, plus 50 in x and minus 40 in y, facts 127.5 and 255,
//     speed 1.275 -> centre 127.5 + 40*1.275 = 178.5, width 255 + 50*1.275 = 318.75
//   held choice A, minus 40 in x and plus 30 in y from the published
//     178.5 and 318.75, speed max(0.5, 318.75/200) = 1.59375
//     -> centre 178.5 - 30*1.59375 = 130.6875, width 318.75 - 40*1.59375 = 255
//   newer choice B, plus 20 in x and minus 10 in y from the pending A,
//     speed max(0.5, 255/200) = 1.275
//     -> centre 130.6875 + 10*1.275 = 143.4375, width 255 + 20*1.275 = 280.5
// Every pair is exactly representable in f32, which remoteNormalizeWindow
// rounds to, so no pair is quietly renamed. Under choice B the stored
// quadrants 0, 64, 128, 255 draw 0, ((64-143.4375)/280.5+0.5)*255 = 55.28,
// ((128-143.4375)/280.5+0.5)*255 = 113.47 and ((255-143.4375)/280.5+0.5)*255
// = 228.92, so the display bytes are 0, 55, 113 and 229, and the two
// choices name distinguishable frames.
//
// This script acquires the F-202 AC25 and AC26 trap evidence and no
// performance or security evidence. Synthetic files remain in memory on the
// DICOMweb upstream.
//
// F-202 AC25 and AC26 run over the real wasm traps, never a synthetic error.
// The two panic-probe modules are built before the suites by the
// viewer-browser arm, on the panic gate arm's pattern, and on demand here
// when missing or older than the wasm crate's sources, the way
// scripts/panic_probe.mjs reports a missing probe module and names its
// build command:
//   decode: wasm-pack build crates/ocelli-wasm --target web --out-dir
//           target/decode-trap-probe -- --no-default-features --features
//           decode-worker,panic-probe
//   render: wasm-pack build crates/ocelli-wasm --target web --out-dir
//           target/render-trap-probe -- --features panic-probe
// The arming setting OCELLI_TEST_ARMING makes serve.rs inject the page's
// arming bootstrap and serve both trap builds at the module URLs the workers
// already import, so a worker's own instance is the probe build. The page's
// one-shot query flags ocelli-test-trap-decode and ocelli-test-trap-render
// arm one spawn's trap point each. Without the arming setting the trap
// routes answer 404 with X-Ocelli-Error: test-arming, which the unarmed
// checks below assert.
//
// Browser globals inside page.evaluate callbacks.
/* global remoteOwner, remotePairs, remoteFlushBatch, MessagePort, self, OffscreenCanvas, requestAnimationFrame, getComputedStyle, remoteNextRpcId, remotePost */
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { createServer } from "node:net";
import http from "node:http";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";

import { longEl, shortEl, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { startSyntheticDicomweb } from "./dicomweb.mjs";

const STUDY = "2.25.203001";
const SERIES = "2.25.203002";
const QUADRANTS = "2.25.203003";
const JXL = "2.25.203004";
const MASKED = "2.25.203005";
const ICC_PLAIN = "2.25.203006";
const ICC_GAMMA = "2.25.203007";
const ICC_LUT = "2.25.203008";
const ICC_SPACE = "2.25.203009";
const ICC_LAB = "2.25.203010";
const PAD_LIMIT = "2.25.203011";
const FETCHED = "The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.";
const SHOWN = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";
const IDLE = "The DICOMweb panel is idle.";
const WINDOW_REFUSAL = "The remote frame could not be decoded. Code window.";
const FAILED = "The remote workers failed. Fetch the instance and display it again.";

function text(value, nul = false) {
  // PS3.5 6.2. CS, DS and the other string VRs pad with a space, which the
  // staged parse trims; UI pads with one NULL, which the identity read
  // strips. remote-display.mjs's fixture, which stages on this tree, is
  // the comparison: the same builder with the space default and the NULL
  // reserved for the UI VRs.
  return Buffer.from(value.length % 2 ? value + (nul ? "\0" : " ") : value, "ascii");
}
function u16(value) { const out = Buffer.alloc(2); out.writeUInt16LE(value); return out; }

// One 64 by 64 mono16 Secondary Capture with four constant quadrants, so
// the image is nonconstant and every window pair draws a distinguishable
// frame.
function quadrantImage(uid) {
  const sop = "1.2.840.10008.5.1.4.1.1.7";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)),
    shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)),
    shortEl(2, 0x12, "UI", text("2.25.203", true))
  ]);
  const groupLength = Buffer.alloc(4); groupLength.writeUInt32LE(meta.length);
  const pixels = Buffer.alloc(64 * 64 * 2);
  for (let y = 0; y < 64; y++) for (let x = 0; x < 64; x++) {
    pixels.writeUInt16LE([0, 64, 128, 255][(y >= 32 ? 2 : 0) + (x >= 32 ? 1 : 0)], (y * 64 + x) * 2);
  }
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", groupLength), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uid, true)),
    shortEl(8, 0x60, "CS", text("OT")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text("MONOCHROME2")),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(64)),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1050, "DS", text("127.5")), shortEl(0x28, 0x1051, "DS", text("255")),
    shortEl(0x28, 0x1056, "CS", text("LINEAR_EXACT")), longEl(0x7fe0, 0x10, "OW", pixels)
  ]);
}

// F-202 AC8. A monochrome instance whose transfer syntax is JPEG XL JPEG
// Recompression, PS3.5 Annex A's 1.2.840.10008.1.2.4.111, known to the
// registry and unregistered in this build. PS3.5 A.4 and 7.5: an
// encapsulated transfer syntax carries Pixel Data as an undefined-length OB
// with an empty Basic Offset Table item, one fragment and the sequence end.
// The fragment bytes are never read: the refusal happens at the decode
// worker's stage-time registry lookup.
function jpegXlImage(uid) {
  const sop = "1.2.840.10008.5.1.4.1.1.7";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)),
    shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.4.111", true)),
    shortEl(2, 0x12, "UI", text("2.25.203", true))
  ]);
  const groupLength = Buffer.alloc(4); groupLength.writeUInt32LE(meta.length);
  const item = (bytes) => {
    const header = Buffer.alloc(8);
    header.writeUInt16LE(0xfffe, 0); header.writeUInt16LE(0xe000, 2);
    header.writeUInt32LE(bytes.length, 4);
    return Buffer.concat([header, bytes]);
  };
  const pixel = Buffer.concat([
    Buffer.from([0xe0, 0x7f, 0x10, 0x00]), Buffer.from("OB"), Buffer.from([0, 0]),
    Buffer.from([0xff, 0xff, 0xff, 0xff]),
    item(Buffer.alloc(0)), item(Buffer.alloc(16)),
    Buffer.from([0xfe, 0xff, 0xdd, 0xe0]), Buffer.from([0, 0, 0, 0])
  ]);
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", groupLength), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uid, true)),
    shortEl(8, 0x60, "CS", text("OT")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text("MONOCHROME2")),
    shortEl(0x28, 8, "IS", text("1")),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(64)),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1052, "DS", text("0")), shortEl(0x28, 0x1053, "DS", text("1")),
    pixel
  ]);
}

// F-247. A three-frame masked instance, PS3.3 C.9.2 and C.9.2.1.4. The
// quadrant image three times, one top-level overlay group 6000 whose 64 by
// 64 plane, origin 1\1, sets image rows 1 to 32 and columns 1 to 32, so the
// drawn top-left quadrant substitutes the viewer's chosen overlay maximum
// 255 and the other three quadrants draw their own chain bytes, and the
// same overlay draws on every frame. No shutter, so the facts' presentation
// notice token is the no-notice one while the mask applies.
function maskedMultiFrameImage(uid) {
  const sop = "1.2.840.10008.5.1.4.1.1.7";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)),
    shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)),
    shortEl(2, 0x12, "UI", text("2.25.203", true))
  ]);
  const groupLength = Buffer.alloc(4); groupLength.writeUInt32LE(meta.length);
  const pixels = Buffer.alloc(3 * 64 * 64 * 2);
  for (let frame = 0; frame < 3; frame++) {
    for (let y = 0; y < 64; y++) for (let x = 0; x < 64; x++) {
      const at = ((frame * 64 + y) * 64 + x) * 2;
      pixels.writeUInt16LE([0, 64, 128, 255][(y >= 32 ? 2 : 0) + (x >= 32 ? 1 : 0)], at);
    }
  }
  // The overlay plane's packed bits, ceil(64*64/8) = 512 bytes, low bit
  // first, row major. Image rows 0 to 31 (overlay rows 1 to 32) set bits 0
  // to 31 of each row: the four bytes at each row's own 8-byte stride.
  const overlay = Buffer.alloc(512);
  for (let row = 0; row < 32; row++) for (let byte = 0; byte < 4; byte++) {
    overlay[row * 8 + byte] = 0xff;
  }
  const origin = Buffer.alloc(4);
  origin.writeInt16LE(1, 0); origin.writeInt16LE(1, 2);
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", groupLength), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uid, true)),
    shortEl(8, 0x60, "CS", text("OT")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text("MONOCHROME2")),
    shortEl(0x28, 8, "IS", text("3")),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(64)),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1050, "DS", text("127.5")), shortEl(0x28, 0x1051, "DS", text("255")),
    shortEl(0x28, 0x1056, "CS", text("LINEAR_EXACT")),
    shortEl(0x6000, 0x10, "US", u16(64)), shortEl(0x6000, 0x11, "US", u16(64)),
    shortEl(0x6000, 0x40, "CS", text("G")),
    shortEl(0x6000, 0x50, "SS", origin),
    shortEl(0x6000, 0x100, "US", u16(1)), shortEl(0x6000, 0x102, "US", u16(0)),
    longEl(0x6000, 0x3000, "OB", overlay),
    longEl(0x7fe0, 0x10, "OW", pixels)
  ]);
}

// F-202 AC22 and AC23. A 60 column by 64 row native RGB Secondary Capture,
// declared Rows 64 and Columns 60 so the buffer's row major order at 60
// columns, PS3.3 C.7.6.3, draws five vertical bands of twelve columns, band
// b storing the device code [5, 64, 128, 192, 255][b] in all three
// channels. An optional ICC profile rides (0028,2000) before Pixel Data,
// C.7.6.3.1.6. The band centres, columns 6, 18, 30, 42 and 54, sit more
// than five columns from every band edge, so no interpolation straddles
// two codes.
function colourBandImage(uid, profile) {
  const sop = "1.2.840.10008.5.1.4.1.1.7";
  const codes = [5, 64, 128, 192, 255];
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)),
    shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)),
    shortEl(2, 0x12, "UI", text("2.25.203", true))
  ]);
  const groupLength = Buffer.alloc(4); groupLength.writeUInt32LE(meta.length);
  const pixels = Buffer.alloc(60 * 64 * 3);
  for (let y = 0; y < 64; y++) for (let x = 0; x < 60; x++) {
    const code = codes[Math.floor(x / 12)];
    const at = (y * 60 + x) * 3;
    pixels[at] = code; pixels[at + 1] = code; pixels[at + 2] = code;
  }
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", groupLength), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uid, true)),
    shortEl(8, 0x60, "CS", text("OT")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    shortEl(0x28, 2, "US", u16(3)), shortEl(0x28, 4, "CS", text("RGB")),
    shortEl(0x28, 6, "US", u16(0)),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(60)),
    shortEl(0x28, 0x100, "US", u16(8)), shortEl(0x28, 0x101, "US", u16(8)),
    shortEl(0x28, 0x102, "US", u16(7)), shortEl(0x28, 0x103, "US", u16(0)),
    ...(profile ? [longEl(0x28, 0x2000, "OB", profile)] : []),
    longEl(0x7fe0, 0x10, "OB", pixels)
  ]);
}

// F-202 AC36. A windowless MONOCHROME2 Secondary Capture of 15 rows and 10
// columns, storing 0 to 149 row major, rescale slope 1 and intercept 0,
// whose Pixel Padding Range Limit 149 arrives without a Pixel Padding
// Value, PS3.3
// C.7.5.1.1.2: a limit alone cannot name a range, so the padding attributes
// cannot be read and the image's own automatic window is refused. The
// decode record carries window_source 2 with the no-window disposition and
// the samples still transfer. Its Modality is CT, the one eligibility the
// decode stage's preset catalogue needs, so the staged source publishes
// the three named presets on both routes, the local process's CT list and
// the decode stage's stage_presets_json, and the preset case below
// resolves a preset-chosen cell against the real catalogue.
function paddingLimitImage(uid) {
  const sop = "1.2.840.10008.5.1.4.1.1.7";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)),
    shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)),
    shortEl(2, 0x12, "UI", text("2.25.203", true))
  ]);
  const groupLength = Buffer.alloc(4); groupLength.writeUInt32LE(meta.length);
  const pixels = Buffer.alloc(150 * 2);
  for (let value = 0; value < 150; value++) pixels.writeUInt16LE(value, value * 2);
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", groupLength), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uid, true)),
    shortEl(8, 0x60, "CS", text("CT")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text("MONOCHROME2")),
    shortEl(0x28, 8, "IS", text("1")),
    shortEl(0x28, 0x10, "US", u16(15)), shortEl(0x28, 0x11, "US", u16(10)),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x121, "US", u16(149)),
    shortEl(0x28, 0x1052, "DS", text("0")), shortEl(0x28, 0x1053, "DS", text("1")),
    longEl(0x7fe0, 0x10, "OW", pixels)
  ]);
}

// The ICC fixtures. The gamma-1.0 sRGB profile and the lookup-table profile
// are the committed F-240 fixtures the local route's own ICC tests read,
// provenance in tests/fixtures/ICC-PROVENANCE.md. The two refused shapes
// are assembled with the minimal-profile shape of
// crates/ocelli-pixel/tests/icc.rs:134, the ICC.1:2022 7.2 header over an
// empty 7.3 tag table and the size field written last: the parse reads the
// device colour space at 16 and the PCS at 20 before any tag, so each
// header alone is refused as its named kind and nothing else.
function iccFixture(name) {
  return readFileSync(new URL(`../fixtures/icc_${name}.icc`, import.meta.url));
}
function minimalIccProfile(space, pcs) {
  const out = Buffer.alloc(132);
  out.writeUInt32BE(132, 0);
  out.set([0x04, 0x40, 0x00, 0x00], 8);
  out.set(Buffer.from("mntr", "ascii"), 12);
  out.set(Buffer.from(space, "ascii"), 16);
  out.set(Buffer.from(pcs, "ascii"), 20);
  out.set(Buffer.from("acsp", "ascii"), 36);
  out.set(Buffer.from([0x00, 0x00, 0xf6, 0xd6, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0xd3, 0x2d]), 68);
  // 7.3.1: the tag table begins with a four-byte count, zero here.
  out.writeUInt32BE(0, 128);
  return out;
}

// F-247 AC24. The page-inbound observation, installed before any remote
// display. The Worker subclass records every message the page receives with
// a whole-payload walk for ArrayBuffers, so a relayed mask buffer is seen
// wherever it hides, and each facts object's own field set is recorded. The
// MessagePort.prototype.postMessage wrap is the F-265 mechanism: both
// channel ends were transferred into the workers, so the page's own port
// posts count stays at zero and any mask the page itself forwarded would
// show as a port post with a transfer.
async function installPageInboundWrap(page) {
  await page.evaluate(() => {
    window.__f247Inbound = [];
    window.__f247PortPosts = 0;
    window.__f247DecodeFrames = [];
    const hasArrayBuffer = (value, depth) => {
      if (depth > 8 || value === null || typeof value !== "object") return false;
      if (value instanceof ArrayBuffer) return true;
      if (Array.isArray(value)) return value.some((entry) => hasArrayBuffer(entry, depth + 1));
      return Object.values(value).some((entry) => hasArrayBuffer(entry, depth + 1));
    };
    const OriginalWorker = window.Worker;
    window.Worker = class extends OriginalWorker {
      constructor(url, options) {
        super(url, options);
        this.__f247Decode = new URL(String(url), location.href).pathname === "/decode-worker.js";
        this.addEventListener("message", (event) => {
          const data = event.data;
          const facts = data && typeof data === "object" ? data.facts : undefined;
          window.__f247Inbound.push({
            kind: data?.kind,
            buffer: hasArrayBuffer(data, 0),
            envelopeMask: data && typeof data === "object" ? Object.hasOwn(data, "mask") : false,
            factsPresentation: typeof facts?.presentation === "string" ? facts.presentation : null,
            factsMask: facts !== null && typeof facts === "object" ? Object.hasOwn(facts, "mask") : false,
            // F-202 AC36. The record's window source column, so the browser
            // case reads the refused own window straight off the relay.
            factsWindowSource: typeof facts?.windowSource === "number" ? facts.windowSource : null
          });
        });
      }
      postMessage(...args) {
        const message = args[0];
        if (this.__f247Decode && message?.kind === "decode") {
          window.__f247DecodeFrames.push(message.frame);
        }
        return Reflect.apply(OriginalWorker.prototype.postMessage, this, args);
      }
    };
    const portPost = MessagePort.prototype.postMessage;
    MessagePort.prototype.postMessage = function (...args) {
      window.__f247PortPosts += 1;
      return Reflect.apply(portPost, this, args);
    };
  });
}

// F-247 AC15. The decode worker's own port wrap, installed after the pair
// exists and before the next decode. The next armed frame message's mask is
// rewritten to a valid wire for a 64 by 32 extent, a pixel count that
// disagrees with the committed 64 by 64 frame, or dropped whole. One
// tamper per arming, then the pass-through is exact.
async function armDecodeMaskTamper(decodeWorker, mode) {
  await decodeWorker.evaluate((armed) => {
    if (!self.__f247PortWrapped) {
      const original = MessagePort.prototype.postMessage;
      self.__f247PortWrapped = true;
      self.__f247Tamper = "none";
      MessagePort.prototype.postMessage = function (...args) {
        const message = args[0];
        if (message && message.kind === "frame" && self.__f247Tamper !== "none"
          && message.mask instanceof ArrayBuffer) {
          if (self.__f247Tamper === "shorten") {
            // A valid wire for half the rows: same columns, rows 32, the
            // display slots kept, each present plane kept at its own
            // ceil(64*32/8) = 256 bytes.
            const source = new Uint8Array(message.mask);
            const flags = new DataView(message.mask).getUint32(8, true);
            const planes = (flags & 1 ? 1 : 0) + (flags & 2 ? 1 : 0);
            const plane = 256;
            const shortened = new ArrayBuffer(44 + planes * plane);
            const out = new Uint8Array(shortened);
            out.set(source.subarray(0, 44));
            new DataView(shortened).setUint32(4, 32, true);
            for (let index = 0; index < planes; index++) {
              out.set(source.subarray(44 + index * plane, 44 + index * plane + plane), 44 + index * plane);
            }
            args[0] = { ...message, mask: shortened };
          } else if (self.__f247Tamper === "omit") {
            const { mask, ...rest } = message;
            void mask;
            args[0] = rest;
          }
          self.__f247Tamper = "none";
        }
        return Reflect.apply(original, this, args);
      };
    }
    self.__f247Tamper = armed;
  }, mode);
}

// F-247 AC24. The source check on both worker scripts' field allowlists:
// the decode worker's frame message gains the mask field on the handoff and
// its facts object gains only the plain token, and the render worker's port
// allowlist names the mask field while nothing it posts to the page does.
async function assertWorkerSourceAllowlists() {
  const { readFile } = await import("node:fs/promises");
  const decodeSource = await readFile(new URL("../../src/decode-worker.js", import.meta.url), "utf8");
  const renderSource = await readFile(new URL("../../src/render-worker.js", import.meta.url), "utf8");
  assert.ok(decodeSource.includes("PRESENTATION_TOKENS"),
    "the decode worker maps the record's notice code through a closed token table");
  assert.ok(decodeSource.includes("if (maskLen > 0) {"),
    "the mask copy-out runs only for a nonzero mask length");
  assert.ok(decodeSource.includes("handoff.message.mask = mask;"),
    "the mask is its own field on the decode worker's frame message");
  assert.ok(decodeSource.includes("presentation: PRESENTATION_TOKENS[presentationCode]"),
    "the facts object carries the plain presentation token");
  for (const line of decodeSource.split("\n")) {
    if (/kind: "facts"/.test(line)) {
      assert.ok(!/\bmask:/.test(line), `the decode worker's facts message names no mask field: ${line.trim()}`);
    }
  }
  assert.ok(renderSource.includes('PORT_FRAME_KEYS = ["kind", "frameId", "buffer", "meta", "mask"]'),
    "the render worker's port frame allowlist names the mask field");
  for (const line of renderSource.split("\n")) {
    if (/post\(\{|kind: "facts"/.test(line)) {
      assert.ok(!/\bmask:/.test(line), `the render worker's page relay names no mask field: ${line.trim()}`);
    }
  }
}

async function freePort() {
  const server = createServer();
  await new Promise((resolve, reject) => { server.once("error", reject); server.listen(0, "127.0.0.1", resolve); });
  const port = server.address().port;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

// A test-only relay passes every byte through unchanged. It exists so the
// page and the upstream share one origin shape with the other remote
// suites, and so the control owns no upstream bytes of its own. Its close
// destroys the live sockets first: node's global fetch holds keep-alive
// connections that would otherwise make Server.close wait forever.
function relay(port, nativePort) {
  const server = http.createServer((req, res) => {
    const request = http.request({ hostname: "127.0.0.1", port: nativePort,
      path: req.url, method: req.method, headers: req.headers }, (response) => {
      res.writeHead(response.statusCode, response.headers); response.pipe(res);
    });
    request.on("error", () => { res.writeHead(502); res.end(); });
    req.pipe(request);
  });
  const sockets = new Set();
  server.on("connection", (socket) => {
    sockets.add(socket);
    socket.on("close", () => sockets.delete(socket));
  });
  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, "127.0.0.1", () => resolve({
      close: () => new Promise((done) => {
        for (const socket of sockets) socket.destroy();
        server.close(() => done());
      }),
    }));
  });
}

async function state(page, expected) {
  await page.waitForFunction((value) => document.querySelector("#remote-state")?.textContent === value, expected);
}

const REPO = fileURLToPath(new URL("../../../../", import.meta.url));
const TRAP_BUILDS = {
  decode: {
    dir: "crates/ocelli-wasm/target/decode-trap-probe",
    args: ["build", "crates/ocelli-wasm", "--target", "web", "--out-dir", "target/decode-trap-probe",
      "--", "--no-default-features", "--features", "decode-worker,panic-probe"],
  },
  render: {
    dir: "crates/ocelli-wasm/target/render-trap-probe",
    args: ["build", "crates/ocelli-wasm", "--target", "web", "--out-dir", "target/render-trap-probe",
      "--", "--features", "panic-probe"],
  },
};

// The newest mtime under the wasm crate's sources and its Cargo.toml. It
// does not walk the crates ocelli-wasm depends on, so a local run after an
// edit to one of those alone keeps the older probe. The gate rebuilds both
// probes before the suites, so the gate path is unaffected.
function wasmSourcesMtime() {
  const crate = join(REPO, "crates/ocelli-wasm");
  let newest = statSync(join(crate, "Cargo.toml")).mtimeMs;
  const walk = (dir) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) walk(path);
      else newest = Math.max(newest, statSync(path).mtimeMs);
    }
  };
  walk(join(crate, "src"));
  return newest;
}

// Builds one trap probe module when the viewer-browser arm has not, or when
// the build on disk is older than the wasm crate's sources, and fails by
// name when it cannot, the way scripts/panic_probe.mjs reports a missing
// probe module. Both the glue and the binary must exist: a build that left
// one behind is not a build. The gate path rebuilds both probes before the
// suites, so this staleness rebuild only guards a local run against
// trapping on a probe compiled from older sources.
function ensureTrapProbe(which) {
  const build = TRAP_BUILDS[which];
  const wasm = join(REPO, build.dir, "ocelli_wasm_bg.wasm");
  const glue = join(REPO, build.dir, "ocelli_wasm.js");
  const stale = !existsSync(wasm) || !existsSync(glue)
    || statSync(wasm).mtimeMs < wasmSourcesMtime();
  if (!stale) return null;
  const built = spawnSync("wasm-pack", build.args, { cwd: REPO, stdio: "inherit" });
  if (built.status !== 0 || !existsSync(wasm) || !existsSync(glue)) {
    return `the ${which} trap probe module could not be built: wasm-pack ${build.args.join(" ")}`;
  }
  return null;
}

// The trap reply the page records is the RuntimeError-shape evidence: the
// worker's export guard reads the panic record and posts the plain trap only
// on `instanceof WebAssembly.RuntimeError`, so a synthetic Error would
// surface as a stage or view refusal and never as this reply.
async function recordTrapReplies(page, hook, sink) {
  await page.evaluate(([name, key]) => {
    window[key] = [];
    const original = window[name];
    window[name] = (pair, data) => {
      if (data && data.kind === "trap") {
        window[key].push({ keys: Object.keys(data), code: data.code, recorded: data.recorded });
      }
      return original(pair, data);
    };
  }, [hook, sink]);
}

async function trapsOf(page, sink) {
  return page.evaluate((key) => window[key] ?? [], sink);
}

// Records each distinct pair spawn the page creates, in order, so a
// recovery Display's respawn is observable as a second, different spawn.
async function recordSpawns(page, sink) {
  await page.evaluate((key) => {
    window[key] = [];
    const original = window.remotePairEnsure;
    window.remotePairEnsure = () => {
      const pair = original();
      if (pair && pair.spawn != null && window[key][window[key].length - 1] !== pair.spawn) {
        window[key].push(pair.spawn);
      }
      return pair;
    };
  }, sink);
}

// The decode worker puts its refusal code in the stage reply the page
// receives, but the page names only the waveform codes in its status
// sentence, so the sentence alone cannot tell `unsupported-syntax` from any
// other stage refusal (review pass 1, S1). This wraps the page's stage
// reply handler, the hook pattern the suites use for such reads, and
// records every refusal code the page receives.
async function watchStageRefusalCodes(page) {
  await page.evaluate(() => {
    window.__f202StageCodes = [];
    const original = window.remoteStageReply;
    window.remoteStageReply = (pair, owner, reply) => {
      if (!reply || reply.ok !== true) window.__f202StageCodes.push(reply?.code ?? null);
      return original(pair, owner, reply);
    };
  });
}

async function lastStageRefusalCode(page) {
  return page.evaluate(() => (window.__f202StageCodes || []).at(-1) ?? null);
}

// The newest facts the page received on a worker channel, AC36's direct
// read of the record's window source column through the inbound wrap.
async function lastFactsWindowSource(page) {
  return page.evaluate(() => {
    const seen = window.__f247Inbound || [];
    for (let at = seen.length - 1; at >= 0; at -= 1) {
      if (seen[at].factsWindowSource !== null && seen[at].factsWindowSource !== undefined) {
        return seen[at].factsWindowSource;
      }
    }
    return null;
  });
}

async function remotePixels(page, points) {
  return page.evaluate((at) => {
    const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
    const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
    const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
    const side = Math.min(canvas.width, canvas.height);
    const left = (canvas.width - side) / 2, top = (canvas.height - side) / 2;
    const marks = at ?? [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]];
    return marks.map(([x, y]) =>
      ctx.getImageData(Math.floor(left + side * x), Math.floor(top + side * y), 1, 1).data[0]);
  }, points);
}

// The drawn bytes of a remote frame at named source pixels, read through
// the same test-only canvas copy remotePixels makes. The drawn extent is
// the fit of the frame's columns and rows into the canvas, centred, so each
// point is a source pixel index and the read lands on its centre, where a
// linear sample is the texel itself.
async function remoteGridPixels(page, columns, rows, points) {
  return page.evaluate(([columns, rows, marks]) => {
    const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
    const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
    const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
    const scale = Math.min(canvas.width / columns, canvas.height / rows);
    const width = columns * scale, height = rows * scale;
    const left = (canvas.width - width) / 2, top = (canvas.height - height) / 2;
    return marks.map(([x, y]) => ctx.getImageData(
      Math.floor(left + (x + 0.5) * scale), Math.floor(top + (y + 0.5) * scale), 1, 1).data[0]);
  }, [columns, rows, points]);
}

// The five band centres of the colour fixture, columns 6, 18, 30, 42 and 54
// of the 60 column by 64 row grid, mid-height.
async function remoteBandPixels(page) {
  return remoteGridPixels(page, 60, 64, [[6, 32], [18, 32], [30, 32], [42, 32], [54, 32]]);
}

// Fetch, stage and display one instance of the synthetic upstream, waiting
// for the panel line the page writes. The suffix is the sentence part a
// notice appends to the shown line, empty for a frame with no notice.
async function showRemote(page, uid, suffix = "") {
  await page.click("#remote-local");
  await state(page, IDLE);
  await page.locator("#remote-list button", { hasText: uid }).click();
  await state(page, FETCHED);
  await page.click("#remote-display");
  await state(page, SHOWN + suffix);
}

// The active cell's local view canvas, read the same test-only way the
// remote canvas is. The render worker's trap must never take this image
// with it: the local route is the page's own native instance.
async function localPixels(page) {
  return page.evaluate(() => {
    const canvas = document.querySelector(".cell.active canvas.view");
    if (!canvas) return null;
    const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
    const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
    const side = Math.min(canvas.width, canvas.height);
    const left = (canvas.width - side) / 2, top = (canvas.height - side) / 2;
    const values = [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]].map(([x, y]) =>
      ctx.getImageData(Math.floor(left + side * x), Math.floor(top + side * y), 1, 1).data[0]);
    return values;
  });
}

// The active cell's whole local canvas, every byte of it, for AC6's
// byte-identical handback claim (review pass 1, S2), which four sample
// points cannot carry.
async function localCanvasBytes(page) {
  return page.evaluate(() => {
    const canvas = document.querySelector(".cell.active canvas.view");
    if (!canvas) return null;
    const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
    const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
    return [...ctx.getImageData(0, 0, canvas.width, canvas.height).data];
  });
}

async function dragPoint(page) {
  // The cell template carries the hidden local stage's view canvas, four
  // tile canvases and the remote wrapper's canvas, so the bare canvas
  // locator resolves to six elements under Playwright's strict mode. This
  // control never opens a local series, so the displayed canvas is the
  // remote wrapper's, the same element remotePixels reads below and the
  // one remote-display.mjs reads for this state.
  const box = await page.locator(".cell.active .remote-wrap canvas").boundingBox();
  if (!box) throw new Error("the remote cell has no canvas to drag");
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

async function dragBy(page, dx, dy) {
  const at = await dragPoint(page);
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await page.mouse.move(at.x + dx, at.y + dy, { steps: 4 });
  await page.mouse.up();
}

async function main() {
  const binary = process.env.F202_VIEWER_BINARY;
  if (!binary) throw new Error("F202_VIEWER_BINARY must name the separately built normal viewer");
  const port = await freePort(), origin = `http://127.0.0.1:${port}`;
  // The armed server's page origin is allocated before the upstream, whose
  // CORS answers both relay origins.
  const armedRelayPort = await freePort(), armedOrigin = `http://127.0.0.1:${armedRelayPort}`;
  const upstream = await startSyntheticDicomweb({ origin, origins: [origin, armedOrigin], study: STUDY, series: SERIES,
    instances: [{ uid: QUADRANTS, part10: quadrantImage(QUADRANTS) }, { uid: JXL, part10: jpegXlImage(JXL) },
      { uid: MASKED, part10: maskedMultiFrameImage(MASKED) },
      { uid: ICC_PLAIN, part10: colourBandImage(ICC_PLAIN) },
      { uid: ICC_GAMMA, part10: colourBandImage(ICC_GAMMA, iccFixture("gamma1")) },
      { uid: ICC_LUT, part10: colourBandImage(ICC_LUT, iccFixture("lut")) },
      { uid: ICC_SPACE, part10: colourBandImage(ICC_SPACE, minimalIccProfile("CMYK", "XYZ ")) },
      { uid: ICC_LAB, part10: colourBandImage(ICC_LAB, minimalIccProfile("RGB ", "Lab ")) },
      { uid: PAD_LIMIT, part10: paddingLimitImage(PAD_LIMIT) }] });
  const nativePort = await freePort();
  const proxy = await relay(port, nativePort);
  let viewer, browser;
  try {
    viewer = await startViewer(binary, { OCELLI_PORT: String(nativePort),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url, OCELLI_VIEWER_WADO_URI_URL: upstream.url + "/wado" });
    const { chromium } = await loadPlaywright(); browser = await chromium.launch();
    const page = await browser.newPage({ viewport: { width: 1100, height: 800 } });
    page.setDefaultTimeout(30000);
    const errors = [];
    page.on("pageerror", (error) => { errors.push(error.message); console.error("page error", error.message); });
    await page.goto(origin);
    await installPageInboundWrap(page);
    await page.click("#source-dicomweb");
    await page.locator("#remote-list button", { hasText: STUDY }).click();
    await page.locator("#remote-list button", { hasText: SERIES }).click();
    await page.locator("#remote-list button", { hasText: QUADRANTS }).click();
    await state(page, FETCHED);
    await page.click("#remote-display");
    await state(page, SHOWN);
    // The remote W/L tool, so the drags below are window choices through
    // the folded entry point.
    await page.keyboard.press("w");
    // The warm-up drag settles, so the committed remote window is the
    // first pair before the held round starts.
    await dragBy(page, 50, -40);
    await page.waitForFunction(() => remoteOwner?.publishedFrame === 0 && remoteOwner?.remoteWindow?.center === 178.5);
    // The flush gate: while held, remoteFlushBatch records the suspended
    // batch's captured windowChoice, the entry point's epoch at queue time,
    // and returns without dispatching, exactly the wrap point the region
    // ownership control uses for applyRegion. One epoch: the flush gate
    // compares the batch's captured windowChoice against the entry point's,
    // so the entry point's bumps are what the gate reads (review pass 1,
    // S1). A batch queued while held replaces the suspended one at
    // pair.batch, so the first release dispatches the latest batch.
    await page.evaluate(() => {
      window.__f280 = { suspended: [], dispatched: [], holding: false, pending: false, pair: null, stale: null };
      const actual = remoteFlushBatch;
      // Assigned through the global object because the wrapper must replace
      // the binding the page's own scheduler calls, and the eslint block for
      // these suites names no writable remote binding.
      window.remoteFlushBatch = (pair) => {
        if (!window.__f280.holding) {
          // The record is the outcome, never the attempt: a flush the
          // epoch gate drops moves no window, so it is not dispatched. A
          // flush without the gate sends the stale batch and moves the
          // window, which the dispatched-epoch assertion below rejects.
          window.__f280.pending = false;
          const before = remoteOwner && remoteOwner.remoteWindow ? remoteOwner.remoteWindow.center : null;
          const attempted = pair.batch ? pair.batch.windowChoice : null;
          actual(pair);
          const after = remoteOwner && remoteOwner.remoteWindow ? remoteOwner.remoteWindow.center : null;
          if (after !== before) window.__f280.dispatched.push(attempted);
          return;
        }
        window.__f280.pending = true;
        if (pair.batch) window.__f280.suspended.push(pair.batch.windowChoice);
        window.__f280.pair = pair;
      };
    });
    await page.evaluate(() => { window.__f280.holding = true; });
    // The first held choice, centre 130.6875 and width 255, from the
    // published warm-up pair.
    await dragBy(page, -40, 30);
    // The flush attempt is a animation-frame later than the queue, so the
    // suspension is awaited before anything reads it.
    await page.waitForFunction(() => window.__f280.pair !== null, null, { timeout: 8000 });
    const epochA = await page.evaluate(() => {
      const pair = remotePairs.get(remoteOwner.spawn);
      return pair && pair.batch ? pair.batch.windowChoice : null;
    });
    if (epochA == null) throw new Error("the first held choice queued no batch");
    // Keep the superseded batch object in the page, for the gate assertion
    // on the batch the flush would have sent (review pass 1, S2).
    await page.evaluate(() => { window.__f280.stale = window.__f280.pair && window.__f280.pair.batch; });
    // The newer choice on the same viewport, centre 143.4375 and width
    // 280.5, from the pending first choice.
    await dragBy(page, 20, -10);
    const epochB = await page.evaluate(() => {
      const pair = remotePairs.get(remoteOwner.spawn);
      return pair && pair.batch ? pair.batch.windowChoice : null;
    });
    if (epochB == null) throw new Error("the newer choice queued no batch");
    // The first release dispatches the latest batch only.
    await page.evaluate(() => {
      window.__f280.holding = false;
      if (window.__f280.pending && window.__f280.pair) remoteFlushBatch(window.__f280.pair);
    });
    await page.waitForFunction(() => remoteOwner?.remoteWindow?.center === 143.4375);
    await page.waitForFunction(() => !window.__f280.pending);
    // The gate itself, red-capable (review pass 1, S2). The single
    // pair.batch slot is replaced at queue time, so a flush that ignores
    // the epoch would still send the newest batch and stay green on slot
    // replacement alone. The control therefore hands the flush the stale
    // batch itself: the older batch object, captured while the gate held,
    // goes back into the slot, so it is exactly the batch the flush would
    // send. A flush that ignores the entry point's epoch dispatches it and
    // moves the window and the canvas back to choice A, which the
    // dispatched-epoch and final-state assertions below reject.
    await page.evaluate(() => { window.__f280.holding = true; });
    await page.evaluate(() => { if (window.__f280.stale) window.__f280.pair.batch = window.__f280.stale; });
    await page.evaluate(() => {
      window.__f280.holding = false;
      if (window.__f280.pair) remoteFlushBatch(window.__f280.pair);
    });
    await page.waitForTimeout(300);
    // The probe copy carries only the JSON-safe record. The recorded
    // epochs are the entry point's windowChoice, a Number under the page's
    // own safe-integer choice budget (remoteNextChoice), so they transfer
    // and stringify exactly and need no conversion. The pair and stale
    // handles stay page-side: they reach the worker facts' two u64
    // identities, which are BigInt by the worker contract and have no
    // exact Number form, so spreading them into this copy made every
    // failure message's JSON.stringify below refuse to serialize, however
    // the assertions themselves would have judged.
    const flushes = await page.evaluate(() => ({
      suspended: [...window.__f280.suspended],
      dispatched: [...window.__f280.dispatched],
      holding: window.__f280.holding,
      pending: window.__f280.pending
    }));
    const window_ = await page.evaluate(() => remoteOwner.remoteWindow && { ...remoteOwner.remoteWindow });
    const pixels = await remotePixels(page);
    // The expected bytes under the newest window, LINEAR_EXACT with
    // c = 143.4375 and w = 280.5, so the comparisons are c - w/2 = 3.1875
    // and c + w/2 = 283.6875: stored 0 sits below the lower boundary and
    // draws 0, stored 64 draws ((64-143.4375)/280.5+0.5)*255 = 55.28,
    // display 55, stored 128 draws 113.47, display 113, and stored 255
    // draws 228.92, display 229.
    const want = [0, 55, 113, 229];
    assert.deepEqual(pixels, want, `the final canvas shows the newest window's bytes, got ${JSON.stringify(pixels)}`);
    assert.equal(window_.center, 143.4375);
    assert.equal(window_.width, 280.5);
    assert.ok(flushes.suspended.includes(epochA), `the older batch was never suspended: ${JSON.stringify(flushes)}`);
    assert.ok(!flushes.dispatched.includes(epochA),
      `the older batch's epoch ${epochA} dispatched after a newer choice: ${JSON.stringify(flushes)}`);
    assert.ok(flushes.dispatched.includes(epochB),
      `the newer batch's epoch ${epochB} never dispatched: ${JSON.stringify(flushes)}`);
    assert.deepEqual(errors, []);
    console.log(`remote batch supersession: suspended ${JSON.stringify(flushes.suspended)}, dispatched ${JSON.stringify(flushes.dispatched)}, window ${JSON.stringify(window_)}, pixels ${JSON.stringify(pixels)}`);
    console.log("the held remote batch never dispatches after a newer choice on the same viewport");

    // F-202 AC8. A staged instance whose transfer syntax is JPEG XL JPEG
    // Recompression refuses `unsupported-syntax` by name, the workers stay
    // usable, and a following valid instance displays. The page's
    // stage-refusal sentence names the decode route's own refusal code
    // (review pass 1, D1), and the code itself is read from the reply the
    // page receives through the wrapped stage reply handler above, so a
    // fixture refused as anything but `unsupported-syntax` goes red.
    const refusal = "The remote instance could not be staged. unsupported-syntax.";
    // After a settled draw. The quadrants frame above is published and
    // settled, so the release and the refusal run after a settled draw.
    await watchStageRefusalCodes(page);
    await page.click("#remote-local"); await state(page, "The DICOMweb panel is idle.");
    await page.locator("#remote-list button", { hasText: JXL }).click();
    await state(page, FETCHED);
    await page.click("#remote-display");
    await state(page, refusal);
    assert.equal(await lastStageRefusalCode(page), "unsupported-syntax",
      "the page received the named stage refusal code");
    assert.equal(await page.evaluate(() => activeViewport().remoteDisplayed), false,
      "the refusal drew no fallback frame");
    await page.locator("#remote-list button", { hasText: QUADRANTS }).click();
    await state(page, FETCHED);
    await page.click("#remote-display");
    await state(page, SHOWN);
    assert.deepEqual(await remotePixels(page), [0, 64, 128, 255],
      "the workers stay usable: the valid instance displays after the refusal");
    // Before any settled draw: a fresh page refuses first and still serves
    // the valid instance afterwards.
    const first = await browser.newPage({ viewport: { width: 1100, height: 800 } });
    first.setDefaultTimeout(30000);
    const firstErrors = [];
    first.on("pageerror", (error) => firstErrors.push(error.message));
    await first.goto(origin);
    await watchStageRefusalCodes(first);
    await first.click("#source-dicomweb");
    await first.locator("#remote-list button", { hasText: STUDY }).click();
    await first.locator("#remote-list button", { hasText: SERIES }).click();
    await first.locator("#remote-list button", { hasText: JXL }).click();
    await state(first, FETCHED);
    await first.click("#remote-display");
    await state(first, refusal);
    assert.equal(await lastStageRefusalCode(first), "unsupported-syntax",
      "the fresh page received the named stage refusal code");
    assert.equal(await first.evaluate(() => activeViewport().remoteDisplayed), false,
      "the first display is the refusal, never a fallback draw");
    await first.locator("#remote-list button", { hasText: QUADRANTS }).click();
    await state(first, FETCHED);
    await first.click("#remote-display");
    await state(first, SHOWN);
    assert.deepEqual(await remotePixels(first), [0, 64, 128, 255],
      "the workers stay usable before any draw: the valid instance displays");
    assert.deepEqual(firstErrors, []);
    console.log("AC8: the JPEG XL stage refusal names no fallback draw and the valid instance displays before and after a settled draw:", JSON.stringify(refusal));

    // -----------------------------------------------------------------
    // F-202 AC22 and AC23, the browser ICC reads. The decode side applies
    // a profile inside the F-240 subset and refuses one outside it, and
    // the draw reads through the canvas copy remotePixels makes.
    // AC22 first, the applied profile against its plain twin. The gamma
    // 1.0 sRGB profile is F-240's committed fixture, the same samples
    // crates/ocelli-pixel/tests/icc.rs:322 to :344 prove: the device codes
    // 5, 64, 128, 192 and 255 per channel draw 38, 137, 188, 225 and 255
    // through the sRGB encode of IEC 61966-2-1, ICC.1:2022 Table 7's gamma
    // 0x0100 being the identity TRC. The plain twin draws the device codes
    // themselves, so the two reads differ by the profile's transform and a
    // dropped profile is red.
    await showRemote(page, ICC_PLAIN);
    assert.deepEqual(await remoteBandPixels(page), [5, 64, 128, 192, 255],
      "the plain twin draws the device codes");
    await showRemote(page, ICC_GAMMA);
    assert.deepEqual(await remoteBandPixels(page), [38, 137, 188, 225, 255],
      "the applied profile draws the sRGB rows, icc.rs:339 to :343");
    console.log("AC22: the applied gamma-1.0 sRGB profile draws 38, 137, 188, 225, 255 against the plain twin's device codes");

    // AC23, the refused kinds. A lookup-table profile, a CMYK device space
    // and a Lab PCS each still draw device RGB and the panel names the
    // kind with the local route's own D-30 sentence, iccWarning, keyed by
    // the record's icc_kind column. The kind column is read off the
    // published facts, so a wrong kind number is red beside the sentence.
    for (const [uid, kind, kindName] of [
      [ICC_LUT, 1, "lookup-table"],
      [ICC_SPACE, 9, "unsupported-colour-space"],
      [ICC_LAB, 10, "Lab PCS"]
    ]) {
      await showRemote(page, uid, ` This image's ${kindName} ICC profile was not applied.`);
      assert.deepEqual(await remoteBandPixels(page), [5, 64, 128, 192, 255],
        `${kindName}: the frame draws device RGB`);
      await page.waitForFunction(() => remoteOwner?.publishedFacts != null);
      const record = await page.evaluate(() => ({
        icc: remoteOwner.publishedFacts.icc, kind: remoteOwner.publishedFacts.iccKind }));
      assert.deepEqual(record, { icc: 2, kind }, `${kindName}: the record's icc columns`);
    }
    console.log("AC23: lookup-table, unsupported-colour-space and Lab PCS draw device RGB and the panel names each kind");

    // -----------------------------------------------------------------
    // F-202 AC36, the page half of the window_source 2 ruling, over the
    // padding-unreadable instance three times. Its record carries
    // window_source 2 with the no-window disposition and the samples still
    // transfer. Without a window the page refuses with the local route's
    // own code for it, named in today's decode refusal sentence. With the
    // request window the displaying cell holds, whether the cell chose an
    // override or a preset, the page applies it to the transferred samples
    // the way the local request sends its chosen override window or preset
    // header, and the bytes are each route's own: the local route quantises
    // through display_index, nearest with ties up, and the remote route
    // through its 1024-wide ramp, and at centre 64 width 128 the two
    // happen to agree on these three points through the C.11.2.1.2 LINEAR
    // formula: stored 0 sits on the lower bound and draws 0, stored 64
    // draws 128.503937, which rounds to 129 under both quantizers, and
    // stored 149 sits past the upper bound and draws 255. At this window the
    // two quantizers agree on every stored value, which tests/remote_route.rs's
    // override twin measures over all 150, while the preset case below
    // differs by one code on some values. The instance declares Rows 15 and Columns 10, the same
    // shape as remote_route.rs's padding_unreadable_instance, so stored s
    // sits at column s % 10 of row floor(s / 10), and the read takes
    // stored 0 at (0, 0), stored 64 at (4, 6) and stored 149 at (9, 14).
    await page.click("#remote-local");
    await state(page, IDLE);
    await page.locator("#remote-list button", { hasText: PAD_LIMIT }).click();
    await state(page, FETCHED);
    await page.click("#remote-display");
    await state(page, WINDOW_REFUSAL);
    assert.equal(await page.evaluate(() => activeViewport().remoteDisplayed), false,
      "the refused frame drew nothing");
    assert.equal(await lastFactsWindowSource(page), 2,
      "the refused record carried window_source 2 to the page");
    console.log("AC36: without a window the padding-unreadable instance refuses, Code window");

    // With the request window. The cell's chosen window is the local
    // request's window, sent as the applied pair, and the frame draws at
    // it. The block leaves the state it found: the override window is
    // cleared afterwards, so no later display inherits it.
    await page.evaluate(() => {
      activeViewport().overrideWindow = { center: 64, width: 128, fn: "LINEAR" };
    });
    await page.locator("#remote-list button", { hasText: PAD_LIMIT }).click();
    await state(page, FETCHED);
    await page.click("#remote-display");
    await state(page, SHOWN);
    assert.equal(await page.evaluate(() => remoteOwner?.publishedFacts?.windowSource), 2,
      "the accepted record still carries the refused own window");
    assert.deepEqual(await remoteGridPixels(page, 10, 15, [[0, 0], [4, 6], [9, 14]]),
      [0, 129, 255], "the request window draws the bytes both routes' quantizers agree on here");
    await page.evaluate(() => { activeViewport().overrideWindow = null; });
    console.log("AC36: with the cell's request window the transferred samples draw 0, 129, 255, the bytes both routes' quantizers agree on at this window");

    // With the request window a preset chose, the lead ruling after review
    // pass 2: the remote route's request window follows the same rule the
    // local request does, and the bytes are each route's own. The cell's
    // active preset resolves against the catalogue the decode stage
    // published for this CT, and the frame draws at the preset's own pair,
    // centre 40 and width 400 LINEAR, the pair the local request's preset
    // header names. PS3.3 C.11.2.1.2 LINEAR, y = ((x - (c - 0.5)) / (w - 1)
    // + 0.5) * 255, gives the continuous display values 102.2556 at stored
    // 0, 143.1579 at stored 64 and 197.4812 at stored 149. The remote grey
    // byte then goes through the pinned renderer's 1024-wide ramp,
    // ocelli-render's reference_ramp_index: bin = floor(display / 255 *
    // 1024) / 1023 and the byte is round(bin * 255), so 410 gives 102.199
    // to 102, 574 gives 143.079 to 143 and 793 gives 197.669 to 198. The
    // local route quantises through display_index instead, nearest with
    // ties up, and at stored 149 draws 197 where this ramp draws 198, the
    // one-code divergence tests/remote_route.rs's preset twin measures over
    // every stored value. The block clears the preset after, so no later
    // display inherits it. Show local first, because the
    // override case left its frame displayed and its owner active.
    await page.click("#remote-local");
    await state(page, IDLE);
    await page.evaluate(() => { activeViewport().activePreset = "soft_tissue"; });
    await page.locator("#remote-list button", { hasText: PAD_LIMIT }).click();
    await state(page, FETCHED);
    await page.click("#remote-display");
    await state(page, SHOWN);
    assert.deepEqual(await remoteGridPixels(page, 10, 15, [[0, 0], [4, 6], [9, 14]]),
      [102, 143, 198], "the preset-chosen cell draws the preset's window, the remote route's ramp bytes");
    assert.equal(await page.evaluate(() => remoteOwner?.publishedFacts?.windowSource), 2,
      "the preset case's record still carries the refused own window");
    await page.evaluate(() => { activeViewport().activePreset = null; });
    console.log("AC36: a preset-chosen cell draws the preset's window remotely, 102, 143, 198, the remote route's ramp bytes");

    // ---------------------------------------------------------------
    // F-202 AC25 and AC26, the real wasm traps. The trap modules are the
    // panic-probe builds; a missing build fails the suite by name above.
    const decodeProblem = ensureTrapProbe("decode");
    const renderProblem = ensureTrapProbe("render");
    if (decodeProblem || renderProblem) throw new Error(decodeProblem ?? renderProblem);

    // The unarmed checks first: a release viewer started without
    // OCELLI_TEST_ARMING serves the trap routes 404 with the test-arming
    // error, its page carries no bootstrap, and its decode glue exports no
    // probe, so nothing arms.
    const unarmedNativePort = await freePort();
    const unarmed = await startViewer(binary, { OCELLI_PORT: String(unarmedNativePort),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url, OCELLI_VIEWER_WADO_URI_URL: upstream.url + "/wado" });
    try {
      const unarmedOrigin = `http://127.0.0.1:${unarmedNativePort}`;
      for (const path of ["/lib/decode-trap-probe/ocelli_wasm.js", "/lib/decode-trap-probe/ocelli_wasm_bg.wasm",
        "/lib/render-trap-probe/ocelli_wasm.js", "/lib/render-trap-probe/ocelli_wasm_bg.wasm"]) {
        const reply = await fetch(unarmedOrigin + path);
        assert.equal(reply.status, 404, `${path} answered ${reply.status} on the unarmed server`);
        assert.equal(reply.headers.get("x-ocelli-error"), "test-arming", `${path} named no test-arming error`);
      }
      const unarmedPage = await (await fetch(unarmedOrigin + "/")).text();
      assert.ok(!unarmedPage.includes("window.__ocelliTestArming=true;"), "the unarmed page carries the arming bootstrap");
      const unarmedGlue = await (await fetch(unarmedOrigin + "/lib/ocelli-wasm-decode/ocelli_wasm.js")).text();
      assert.ok(!unarmedGlue.includes("panic_probe_trigger"), "the unarmed decode glue exports the probe");
      // The trap query flags are inert on the unarmed page, not merely
      // unserved: the page's flag reader only runs behind the arming
      // global, so loading the page with a trap query flag leaves both
      // arming globals undefined.
      const unarmedTrapPage = await browser.newPage({ viewport: { width: 1100, height: 800 } });
      await unarmedTrapPage.goto(unarmedOrigin + "/?ocelli-test-trap-decode");
      assert.equal(await unarmedTrapPage.evaluate(() =>
        window.__ocelliTestArming === undefined && window.__ocelliTestFlags === undefined), true,
        "the unarmed page armed from the trap query flag");
      await unarmedTrapPage.close();
      console.log("AC25, AC26: the unarmed server answers both trap routes 404 test-arming and arms nothing");
    } finally {
      await stopViewer(unarmed.child);
    }

    // The armed server: the same release binary with the arming setting, on
    // its own relay so its page origin has one shape.
    const armedNativePort = await freePort();
    const armedViewer = await startViewer(binary, { OCELLI_PORT: String(armedNativePort),
      OCELLI_TEST_ARMING: "1",
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url, OCELLI_VIEWER_WADO_URI_URL: upstream.url + "/wado" });
    const armedProxy = await relay(armedRelayPort, armedNativePort);
    let armedBrowser;
    try {
      // The armed serving, read straight over HTTP before any browser runs.
      const armedPage = await (await fetch(armedOrigin + "/")).text();
      assert.ok(armedPage.includes("window.__ocelliTestArming=true;"), "the armed page carries no arming bootstrap");
      for (const [path, mime] of [
        ["/lib/decode-trap-probe/ocelli_wasm.js", "text/javascript; charset=utf-8"],
        ["/lib/decode-trap-probe/ocelli_wasm_bg.wasm", "application/wasm"],
        ["/lib/render-trap-probe/ocelli_wasm.js", "text/javascript; charset=utf-8"],
        ["/lib/render-trap-probe/ocelli_wasm_bg.wasm", "application/wasm"],
      ]) {
        const reply = await fetch(armedOrigin + path);
        assert.equal(reply.status, 200, `${path} answered ${reply.status} on the armed server`);
        assert.equal(reply.headers.get("content-type"), mime, `${path} served ${reply.headers.get("content-type")}`);
      }
      const armedDecodeGlue = await (await fetch(armedOrigin + "/lib/ocelli-wasm-decode/ocelli_wasm.js")).text();
      assert.ok(armedDecodeGlue.includes("panic_probe_trigger"),
        "the armed decode route did not serve the probe build at the URL the worker imports");
      const armedRenderGlue = await (await fetch(armedOrigin + "/lib/ocelli-wasm/ocelli_wasm.js")).text();
      assert.ok(armedRenderGlue.includes("panic_probe_trigger"),
        "the armed render route did not serve the probe build at the URL the worker imports");

      const { chromium } = await loadPlaywright();
      armedBrowser = await chromium.launch();

      // The instance retrieval count the network log (the upstream's request
      // record) keeps for the staged instance. Only GETs count: the
      // provider's Accept value is not CORS-safelisted, so every retrieval
      // is preflighted, and an OPTIONS preflight is not a fetch of the
      // instance. Chromium caches a preflight with no Max-Age for a few
      // seconds, so a method-blind count would make a correct recovery
      // green or red depending on how long after the pick it lands.
      const instanceFetches = () =>
        upstream.requests.filter((request) =>
          request.method === "GET" && request.path.includes(`/instances/${QUADRANTS}`)).length;

      // AC25. The decode worker traps on the very instance holding the
      // staged body: the served decode module is the panic-probe build and
      // the one-shot page flag arms the trap point after stage_body
      // succeeds. The page shows the refetch sentence, and the next Display
      // respawns both workers, records exactly one new instance fetch,
      // restages and displays.
      {
        const trapPage = await armedBrowser.newPage({ viewport: { width: 1100, height: 800 } });
        trapPage.setDefaultTimeout(30000);
        const trapErrors = [];
        trapPage.on("pageerror", (error) => trapErrors.push(error.message));
        await trapPage.goto(armedOrigin + "/?ocelli-test-trap-decode");
        assert.equal(await trapPage.evaluate(() => window.__ocelliTestArming === true), true,
          "the armed page's flag reader never ran");
        await recordTrapReplies(trapPage, "remoteDecodeReply", "__f202DecodeTraps");
        await recordSpawns(trapPage, "__f202DecodeSpawns");
        await trapPage.click("#source-dicomweb");
        await trapPage.locator("#remote-list button", { hasText: STUDY }).click();
        await trapPage.locator("#remote-list button", { hasText: SERIES }).click();
        const beforePick = instanceFetches();
        await trapPage.locator("#remote-list button", { hasText: QUADRANTS }).click();
        await state(trapPage, FETCHED);
        assert.equal(await trapPage.evaluate(() => remoteProvider.readStagedInfo() !== null), true,
          "the picked body was not staged in the page's provider before the display");
        const beforeTrap = instanceFetches();
        // The row's count is exact: one plain pick retrieves the instance
        // once, and the recovery below retrieves it exactly once again.
        const pickFetches = beforeTrap - beforePick;
        assert.equal(pickFetches, 1,
          `a plain pick fetched the instance ${pickFetches} times, not exactly once`);
        await trapPage.click("#remote-display");
        await state(trapPage, FAILED);
        const traps = await trapsOf(trapPage, "__f202DecodeTraps");
        assert.equal(traps.length, 1, `the decode trap reported ${JSON.stringify(traps)}`);
        // The armed trap reply carries what only a read record holds: the
        // record's own location line, which the worker posts as `recorded`.
        // The fallback reply, posted when the worker read no record, is the
        // same code with nothing read, so only this field proves the AC25
        // obligation that the record is read with no export call.
        assert.deepEqual(traps[0].keys, ["kind", "code", "recorded"],
          "the armed trap reply is not the read-record shape");
        assert.equal(traps[0].code, 1, "the trap reply did not carry the panic record's code");
        assert.ok(typeof traps[0].recorded === "string" && /lib\.rs:\d+:\d+$/.test(traps[0].recorded),
          `the trap reply carries no read record's location: ${JSON.stringify(traps[0])}`);
        assert.equal(await trapPage.evaluate(() => activeViewport().remoteDisplayed), false,
          "the trap left the cell remote");
        assert.equal(instanceFetches(), beforeTrap, "the trap itself fetched the instance again");
        // AC25 states the trap fires with the body already staged in the
        // trapped instance and gone from the page: the Display took the
        // staged body out of the provider exactly once, so the page holds
        // no copy it could redisplay without the refetch the recovery
        // below proves.
        assert.equal(await trapPage.evaluate(() => remoteProvider.readStagedInfo()), null,
          "the trapped instance's body is still held by the page after the trap");
        // The recovery Display: exactly one new instance retrieval, both
        // workers respawned, the body restaged and the frame displayed.
        await trapPage.locator("#remote-list button", { hasText: QUADRANTS }).click();
        await state(trapPage, FETCHED);
        assert.equal(instanceFetches() - beforeTrap, 1,
          `the recovery fetched the instance ${instanceFetches() - beforeTrap} times, not exactly once`);
        await trapPage.click("#remote-display");
        await state(trapPage, SHOWN);
        const spawns = await trapPage.evaluate(() => window.__f202DecodeSpawns);
        assert.equal(spawns.length, 2, `the trap respawned ${spawns.length} pairs, not both workers once`);
        assert.notEqual(spawns[0], spawns[1], "the Display after the trap reused the poisoned pair");
        assert.deepEqual(await remotePixels(trapPage), [0, 64, 128, 255],
          "the recovery did not restage and display the refetched instance");
        assert.deepEqual(trapErrors, [], "the armed decode trap surfaced a page error");
        await trapPage.close();
        console.log("AC25: the decode worker's real wasm trap shows the refetch sentence and the next Display respawns, refetches once, restages and displays");
      }

      // AC26. The render worker traps the same way, on its own instance,
      // after the bind. The local image is unaffected because the local
      // route is the page's own native instance, and the next Display
      // respawns both workers and rebinds the remote canvas.
      {
        const trapPage = await armedBrowser.newPage({ viewport: { width: 1100, height: 800 } });
        trapPage.setDefaultTimeout(30000);
        const trapErrors = [];
        trapPage.on("pageerror", (error) => trapErrors.push(error.message));
        await trapPage.goto(armedOrigin + "/?ocelli-test-trap-render");
        // The local image first, so unaffectedness has something to name.
        await trapPage.click("#source-synthetic");
        await trapPage.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
        const localBefore = await localPixels(trapPage);
        assert.ok(Array.isArray(localBefore) && localBefore.length === 4,
          "the local image had no readable pixels before the trap");
        await recordTrapReplies(trapPage, "remoteRenderReply", "__f202RenderTraps");
        await recordSpawns(trapPage, "__f202RenderSpawns");
        await trapPage.click("#source-dicomweb");
        await trapPage.locator("#remote-list button", { hasText: STUDY }).click();
        await trapPage.locator("#remote-list button", { hasText: SERIES }).click();
        const beforePick = instanceFetches();
        await trapPage.locator("#remote-list button", { hasText: QUADRANTS }).click();
        await state(trapPage, FETCHED);
        const beforeTrap = instanceFetches();
        const pickFetches = beforeTrap - beforePick;
        assert.equal(pickFetches, 1,
          `a plain pick fetched the instance ${pickFetches} times, not exactly once`);
        await trapPage.click("#remote-display");
        await state(trapPage, FAILED);
        assert.equal(instanceFetches(), beforeTrap, "the trap itself fetched the instance again");
        const traps = await trapsOf(trapPage, "__f202RenderTraps");
        assert.equal(traps.length, 1, `the render trap reported ${JSON.stringify(traps)}`);
        // The same read-record evidence as the decode trap above: the
        // location line only a parsed record carries.
        assert.deepEqual(traps[0].keys, ["kind", "code", "recorded"],
          "the armed trap reply is not the read-record shape");
        assert.equal(traps[0].code, 1, "the trap reply did not carry the panic record's code");
        assert.ok(typeof traps[0].recorded === "string" && /lib\.rs:\d+:\d+$/.test(traps[0].recorded),
          `the trap reply carries no read record's location: ${JSON.stringify(traps[0])}`);
        assert.equal(await trapPage.evaluate(() => activeViewport().remoteDisplayed), false,
          "the trap left the cell remote");
        assert.deepEqual(await localPixels(trapPage), localBefore,
          "the render trap took the local image with it");
        await trapPage.locator("#remote-list button", { hasText: QUADRANTS }).click();
        await state(trapPage, FETCHED);
        assert.equal(instanceFetches() - beforeTrap, 1,
          `the recovery fetched the instance ${instanceFetches() - beforeTrap} times, not exactly once`);
        await trapPage.click("#remote-display");
        await state(trapPage, SHOWN);
        const spawns = await trapPage.evaluate(() => window.__f202RenderSpawns);
        assert.equal(spawns.length, 2, `the trap respawned ${spawns.length} pairs, not both workers once`);
        assert.notEqual(spawns[0], spawns[1], "the Display after the trap reused the poisoned pair");
        assert.deepEqual(await remotePixels(trapPage), [0, 64, 128, 255],
          "the respawned remote canvas was not rebound and did not display");
        assert.deepEqual(trapErrors, [], "the armed render trap surfaced a page error");
        await trapPage.close();
        console.log("AC26: the render worker's real wasm trap leaves the local image untouched and the next Display respawns and rebinds the remote canvas");
      }
    } finally {
      try { if (armedBrowser) await armedBrowser.close(); }
      finally {
        try { await stopViewer(armedViewer.child); }
        finally { await armedProxy.close(); }
      }
    }

    // ------------------------------------------------------------------
    // F-247, AC14, AC15 and AC24 on the masked three-frame instance.
    // ------------------------------------------------------------------
    await assertWorkerSourceAllowlists();
    const corner = () => page.evaluate(() =>
      (document.querySelector(".cell.active .overlay.br")?.textContent || ""));
    // The AC8 flow left the quadrants frame displayed: return to local, so
    // the masked instance's own Display press starts from the idle panel.
    await page.click("#remote-local");
    await state(page, "The DICOMweb panel is idle.");
    await page.evaluate(() => { window.__f247DecodeFrames = []; });
    await page.locator("#remote-list button", { hasText: MASKED }).click();
    await state(page, FETCHED);
    await page.click("#remote-display");
    await state(page, SHOWN);
    await page.waitForFunction(() => remoteOwner?.publishedFrame === 0
      && remoteOwner?.publishedFacts?.parseCount === 1);
    // AC14, frame 0: the mask draws. The top-left quadrant substitutes the
    // chosen overlay maximum 255, the other three quadrants their chain
    // bytes, and the corner names no problem.
    assert.deepEqual(await remotePixels(page), [255, 64, 128, 255],
      "frame 0 draws its own mask over the chain bytes");
    assert.equal(await corner(), "", "a mask with nothing wrong shows no notice");

    // AC14, the step 0, 1, 0. The return answers from the cache with no
    // second decode and draws frame 0's own mask again.
    await page.locator("#scrub").focus();
    await page.keyboard.press("ArrowRight");
    await page.waitForFunction(() => remoteOwner?.publishedFrame === 1
      && remoteOwner?.publishedFacts?.parseCount === 1);
    assert.deepEqual(await remotePixels(page), [255, 64, 128, 255],
      "frame 1 draws the same top-level overlay, C.9.2.1.4");
    await page.evaluate(() => { window.__f247PrevFacts = remoteOwner.publishedFacts; });
    await page.keyboard.press("ArrowLeft");
    await page.waitForFunction(() => remoteOwner?.publishedFrame === 0
      && remoteOwner?.publishedFacts !== window.__f247PrevFacts);
    assert.deepEqual(await remotePixels(page), [255, 64, 128, 255],
      "the resident return draws frame 0's own mask");
    const decodes = await page.evaluate(() => [...window.__f247DecodeFrames]);
    assert.deepEqual(decodes, [0, 1],
      `the resident return answers from the cache with no second decode, got ${JSON.stringify(decodes)}`);
    const inboundAfterSteps = await page.evaluate(() => ({
      frames: [...window.__f247Inbound],
      portPosts: window.__f247PortPosts
    }));
    // AC24. No page-inbound message carries any ArrayBuffer at all, so no
    // transfer list can have carried the mask; every relayed facts object
    // carries the plain presentation token and no mask field, on the facts
    // object or the envelope; and the page itself never posts on a port.
    for (const entry of inboundAfterSteps.frames) {
      assert.equal(entry.buffer, false,
        `no page-inbound message carries an ArrayBuffer: ${JSON.stringify(entry)}`);
      assert.equal(entry.envelopeMask, false,
        `no page-inbound envelope names a mask field: ${JSON.stringify(entry)}`);
      if (entry.kind === "facts") {
        assert.equal(typeof entry.factsPresentation, "string",
          `the relayed facts carry the plain presentation token: ${JSON.stringify(entry)}`);
        assert.equal(entry.factsMask, false,
          `the relayed facts object names no mask field: ${JSON.stringify(entry)}`);
      }
    }
    assert.equal(inboundAfterSteps.portPosts, 0, "the page never posts on a port");
    const presentations = inboundAfterSteps.frames
      .filter((entry) => entry.kind === "facts").map((entry) => entry.factsPresentation);
    assert.ok(presentations.length > 0, "the masked display relayed facts");
    assert.ok(presentations.every((token) => token === "none"),
      `every masked frame's notice is the no-notice token: ${JSON.stringify(presentations)}`);

    // AC15. The decode worker's next fresh frame message carries a mask
    // whose pixel count disagrees with the committed frame: a valid wire for
    // a 64 by 32 extent. Frame 1 is a resident hit with no frame message,
    // so the step goes on to frame 2, whose decode the armed wrap rewrites.
    // The session refuses it, frame 2 draws unmasked and the corner names
    // the refusal.
    const decodeWorker = page.workers().find((worker) =>
      new URL(worker.url()).pathname === "/decode-worker.js");
    assert.ok(decodeWorker, "the real decode worker is observable");
    await armDecodeMaskTamper(decodeWorker, "shorten");
    await page.keyboard.press("ArrowRight");
    await page.waitForFunction(() => remoteOwner?.publishedFrame === 1);
    await page.keyboard.press("ArrowRight");
    await page.waitForFunction(() => remoteOwner?.publishedFrame === 2);
    assert.deepEqual(await remotePixels(page), [0, 64, 128, 255],
      "the wrong-length mask refuses and the committed frame draws unmasked");
    assert.equal(await corner(), "The overlay and shutter could not be read: mask.",
      "the refusal is named on the corner");

    // AC15. A valid retry: the re-display restages, releases the session's
    // cache and decodes frame 0 again with its own untampered mask, which
    // draws, before the next settled state.
    await page.click("#remote-local");
    await state(page, "The DICOMweb panel is idle.");
    await page.locator("#remote-list button", { hasText: MASKED }).click();
    await state(page, FETCHED);
    await page.click("#remote-display");
    await state(page, SHOWN);
    await page.waitForFunction(() => remoteOwner?.publishedFrame === 0
      && remoteOwner?.publishedFacts !== null && remoteOwner?.publishedFacts !== undefined);
    assert.deepEqual(await remotePixels(page), [255, 64, 128, 255],
      "the valid retry decodes the frame's own mask");
    assert.equal(await corner(), "", "the retried mask shows no notice");
    // The lead ruling on AC15's browser retry: the retried frame's settled
    // draw is observed too. The overlay toggle drives two settled
    // publishes of the retried frame 0: off draws the chain bytes
    // unmasked, on re-applies the retried mask, so the settled draw, not
    // only the first publish, carries the frame's own mask.
    await page.click("#toggle-overlays");
    await page.waitForFunction(() => {
      const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
      const copy = document.createElement("canvas");
      copy.width = canvas.width; copy.height = canvas.height;
      const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
      const side = Math.min(canvas.width, canvas.height);
      const left = (canvas.width - side) / 2, top = (canvas.height - side) / 2;
      return ctx.getImageData(Math.floor(left + side * 0.25), Math.floor(top + side * 0.25), 1, 1).data[0] === 0;
    }, undefined, { timeout: 30000 });
    assert.deepEqual(await remotePixels(page), [0, 64, 128, 255],
      "the retried frame draws unmasked with the overlay toggle off");
    await page.click("#toggle-overlays");
    await page.waitForFunction(() => {
      const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
      const copy = document.createElement("canvas");
      copy.width = canvas.width; copy.height = canvas.height;
      const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
      const side = Math.min(canvas.width, canvas.height);
      const left = (canvas.width - side) / 2, top = (canvas.height - side) / 2;
      return ctx.getImageData(Math.floor(left + side * 0.25), Math.floor(top + side * 0.25), 1, 1).data[0] === 255;
    }, undefined, { timeout: 30000 });
    assert.deepEqual(await remotePixels(page), [255, 64, 128, 255],
      "the retried frame's settled draw re-applies its own mask");

    // Review pass 2, S1: pass 1's D2 browser case. Toggle off, then step
    // to a fresh non-resident frame and back: neither draw may carry the
    // mask while the toggle reads off, so the remote mask always matches
    // the toolbar whatever the pair's press history.
    const toggleActive = () => page.evaluate(() =>
      document.getElementById("toggle-overlays").classList.contains("active"));
    await page.click("#toggle-overlays");
    await page.waitForFunction(() => {
      const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
      const copy = document.createElement("canvas");
      copy.width = canvas.width; copy.height = canvas.height;
      const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
      const side = Math.min(canvas.width, canvas.height);
      const left = (canvas.width - side) / 2, top = (canvas.height - side) / 2;
      return ctx.getImageData(Math.floor(left + side * 0.25), Math.floor(top + side * 0.25), 1, 1).data[0] === 0;
    }, undefined, { timeout: 30000 });
    assert.equal(await toggleActive(), false, "the overlay toggle reads off");
    assert.deepEqual(await remotePixels(page), [0, 64, 128, 255],
      "frame 0 draws unmasked with the toggle off");
    await page.locator("#scrub").focus();
    await page.keyboard.press("ArrowRight");
    await page.waitForFunction(() => remoteOwner?.publishedFrame === 1
      && remoteOwner?.publishedFacts?.parseCount === 1);
    assert.equal(await toggleActive(), false, "the toggle still reads off on the fresh frame");
    assert.deepEqual(await remotePixels(page), [0, 64, 128, 255],
      "the fresh non-resident frame draws unmasked with the toggle off");
    await page.keyboard.press("ArrowLeft");
    await page.waitForFunction(() => remoteOwner?.publishedFrame === 0);
    assert.equal(await toggleActive(), false, "the toggle still reads off after the return");
    assert.deepEqual(await remotePixels(page), [0, 64, 128, 255],
      "the resident return draws unmasked with the toggle off");
    // The block leaves the state it found: the toggle pressed back on and
    // read on before the AC15 arm below, so that case's re-display is a
    // masked stage whose drawn pixels answer the armed tamper, not the
    // toggle left off.
    await page.click("#toggle-overlays");
    await page.waitForFunction(() => {
      const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
      const copy = document.createElement("canvas");
      copy.width = canvas.width; copy.height = canvas.height;
      const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
      const side = Math.min(canvas.width, canvas.height);
      const left = (canvas.width - side) / 2, top = (canvas.height - side) / 2;
      return ctx.getImageData(Math.floor(left + side * 0.25), Math.floor(top + side * 0.25), 1, 1).data[0] === 255;
    }, undefined, { timeout: 30000 });
    assert.equal(await toggleActive(), true, "the overlay toggle reads on again");
    assert.deepEqual(await remotePixels(page), [255, 64, 128, 255],
      "the resident frame's settled draw re-applies the mask with the toggle on");

    // AC15. An omitted mask buffer on a new frame message leaves the new
    // frame unmasked: the re-display restages again and decodes frame 0,
    // whose mask the armed wrap omits whole.
    await armDecodeMaskTamper(decodeWorker, "omit");
    await page.click("#remote-local");
    await state(page, "The DICOMweb panel is idle.");
    await page.locator("#remote-list button", { hasText: MASKED }).click();
    await state(page, FETCHED);
    await page.click("#remote-display");
    await state(page, SHOWN);
    await page.waitForFunction(() => remoteOwner?.publishedFrame === 0
      && remoteOwner?.publishedFacts !== null && remoteOwner?.publishedFacts !== undefined);
    assert.deepEqual(await remotePixels(page), [0, 64, 128, 255],
      "an omitted mask buffer leaves the new frame unmasked");
    assert.equal(await corner(), "", "an unmasked frame with a no-notice token shows no notice");
    assert.deepEqual(errors, []);
    console.log("F-247: the masked remote display draws, steps, restores, refuses by name and never reaches the page");

    // ------------------------------------------------------------------
    // F-202 slice V, the browser half of the open acceptance rows that
    // name this suite. One fresh context carries its own observation
    // wraps, so the routing sequence, the stage counts and the release
    // receipts below are exact and no earlier section's state leaks in.
    const sliceV = await browser.newContext({ viewport: { width: 1100, height: 800 } });
    try {
      await sliceV.addInitScript(() => {
        window.__f202V = { outbound: [], inbound: [], sequence: [],
          publishes: 0, decodeFrames: [], decodePosts: [] };
        const kindOf = (value) => value instanceof ArrayBuffer ? "ArrayBuffer"
          : value instanceof MessagePort ? "MessagePort"
          : value instanceof OffscreenCanvas ? "OffscreenCanvas" : typeof value;
        const OriginalWorker = window.Worker;
        window.Worker = class extends OriginalWorker {
          constructor(url, options) {
            super(url, options);
            this.__role = new URL(String(url), location.href).pathname === "/decode-worker.js" ? "decode" : "render";
            this.addEventListener("message", (event) => {
              const data = event.data;
              const facts = data && typeof data === "object" ? data.facts : undefined;
              const entry = { role: this.__role, kind: data?.kind ?? null, via: data?.via ?? null,
                resident: typeof data?.resident === "boolean" ? data.resident : null,
                published: typeof data?.published === "number" ? data.published : null,
                parseCount: typeof facts?.parseCount === "number" ? facts.parseCount : null,
                frame: typeof data?.frame === "number" ? data.frame : null };
              window.__f202V.inbound.push(entry);
              if (entry.kind === "facts") {
                window.__f202V.sequence.push({ dir: "in", kind: "facts", via: entry.via, frame: entry.frame });
              }
              if (entry.kind === "status" && entry.resident !== null) {
                window.__f202V.sequence.push({ dir: "in", kind: "status", resident: entry.resident, frame: entry.frame });
              }
              if (entry.kind === "status" && entry.published !== null) {
                window.__f202V.publishes += 1;
                window.__f202V.sequence.push({ dir: "in", kind: "publish" });
              }
            });
          }
          postMessage(...args) {
            const message = args[0];
            const transfer = Array.isArray(args[1]) ? args[1] : [];
            window.__f202V.outbound.push({ role: this.__role, kind: message?.kind ?? null,
              transfers: transfer.map(kindOf) });
            if (this.__role === "decode" && message?.kind === "decode") {
              window.__f202V.decodeFrames.push(message.frame);
              window.__f202V.decodePosts.push(Object.keys(message ?? {}).sort());
            }
            if (this.__role === "render" && message?.kind === "commands") {
              window.__f202V.sequence.push({ dir: "out", kind: "commands" });
            }
            if (this.__role === "render" && message?.kind === "show") {
              window.__f202V.sequence.push({ dir: "out", kind: "show" });
            }
            return Reflect.apply(OriginalWorker.prototype.postMessage, this, args);
          }
        };
      });
      const vpage = await sliceV.newPage();
      vpage.setDefaultTimeout(30000);
      const vErrors = [];
      vpage.on("pageerror", (error) => { vErrors.push(error.message); console.error("page error", error.message); });
      const seqSince = async (mark) => vpage.evaluate((mark) => window.__f202V.sequence.slice(mark)
        .map((e) => e.dir + ":" + e.kind + (e.via ? ":" + e.via : "") + (e.resident === false ? ":miss" : "")), mark);
      const seqMark = () => vpage.evaluate(() => window.__f202V.sequence.length);
      const waitPublish = (mark) => vpage.waitForFunction((mark) => window.__f202V.sequence.slice(mark)
        .some((e) => e.dir === "in" && e.kind === "publish"), mark, { timeout: 30000 });
      const cornerLast = () => vpage.evaluate(() =>
        (activeViewport().dom.corners.br.textContent || "").split("\n").pop());
      // The routing path's shape, read off one step's slice: exactly one
      // show, the residency answer, the facts record, the settle batch,
      // then the publish, with nothing published before the settle.
      const assertRouting = (steps, { miss }) => {
        assert.equal(steps.filter((step) => step === "out:show").length, 1,
          `a step posted ${steps.filter((step) => step === "out:show").length} show requests, not one`);
        const factsToken = miss ? "in:facts:decode" : "in:facts:resident";
        assert.ok(steps.includes(factsToken), `the step answered through ${factsToken}, got ${JSON.stringify(steps)}`);
        assert.equal(steps.includes(miss ? "in:facts:resident" : "in:facts:decode"), false,
          "the step answered through the wrong residency route");
        const factsAt = steps.indexOf(factsToken);
        const publishAt = steps.indexOf("in:publish");
        assert.ok(publishAt > factsAt, "the publish preceded the record");
        assert.ok(steps.slice(factsAt, publishAt).includes("out:commands"),
          "no settle batch ran between the record and the publish");
        assert.equal(steps.slice(0, publishAt).filter((step) => step === "in:publish").length, 0,
          "something published before the record's settle batch");
      };

      // AC35's setup: a local image with one key image, and F-204's
      // one-to-one mode held on it.
      await vpage.goto(origin);
      await vpage.click("#source-synthetic");
      await vpage.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
      await vpage.click("#key-image");
      const localStructure = () => vpage.evaluate(() => ({ seriesKey: activeViewport().seriesKey,
        viewIndex: activeViewport().viewIndex, scale: activeViewport().scale,
        panX: activeViewport().panX, panY: activeViewport().panY,
        rotation: activeViewport().rotation, flipH: activeViewport().flipH, flipV: activeViewport().flipV,
        keys: keyImages.size }));
      const structureBefore = await localStructure();
      assert.equal(structureBefore.keys, 1, "the key image did not mark");
      await vpage.keyboard.press("\\");
      assert.equal(await vpage.evaluate(() => activeViewport().zoomMode), "one", "the key did not enter the mode");
      assert.ok(/^Zoom 1:1( rows)?$/.test(await cornerLast()),
        `the held mode's corner reads ${JSON.stringify(await cornerLast())}, not a 1:1 label`);

      // AC35: displaying the remote frame drops the held mode to fit, the
      // key refuses on #remote-state with the panel forced visible and the
      // corner untouched, Show local releases to the exact held series, and
      // the key re-enters the mode afterwards.
      await vpage.click("#source-dicomweb");
      await vpage.locator("#remote-list button", { hasText: STUDY }).click();
      await vpage.locator("#remote-list button", { hasText: SERIES }).click();
      await vpage.locator("#remote-list button", { hasText: QUADRANTS }).click();
      await state(vpage, FETCHED);
      // The panel-forced-visible check must not start from a page that
      // itself opened the panel (review pass 1, S1). The source toggle
      // closes the section again while nothing is displayed, and the
      // Display action then runs from the hidden panel through the page's
      // own button handler, so the activation's own forcing is what the
      // panelHidden assertion below observes.
      await vpage.click("#source-dicomweb");
      assert.equal(await vpage.evaluate(() => document.getElementById("remote").hidden), true,
        "the panel was not hidden before the display");
      await vpage.evaluate(() => document.getElementById("remote-display").click());
      await state(vpage, SHOWN);
      await vpage.waitForFunction(() => remoteOwner?.publishedFrame === 0
        && remoteOwner?.publishedFacts !== null && remoteOwner?.publishedFacts !== undefined);
      const shownState = await vpage.evaluate(() => ({ mode: activeViewport().zoomMode,
        label: activeViewport().zoomLabel,
        panelHidden: document.getElementById("remote").hidden }));
      assert.equal(shownState.mode, "fit", "the held one-to-one mode survived the remote display");
      assert.ok(/^\d+%$/.test(shownState.label),
        `the record's label after display is ${JSON.stringify(shownState.label)}, not a fit percent`);
      assert.equal(shownState.panelHidden, false, "the remote panel is not visible while the frame is shown");
      assert.equal((await cornerLast()).includes("Zoom 1:1"), false,
        "the remote canvas carries a Zoom 1:1 corner line");
      const cornerBefore = await cornerLast();
      await vpage.keyboard.press("\\");
      assert.equal(await vpage.evaluate(() => document.getElementById("remote-state").textContent),
        "1:1 is not available on the remote frame.", "the key's refusal is not on #remote-state");
      assert.equal(await cornerLast(), cornerBefore, "the refusal wrote to the corner line");
      assert.equal(await vpage.evaluate(() => activeViewport().zoomMode), "fit", "the refusal entered the mode");
      await vpage.click("#remote-local");
      await state(vpage, IDLE);
      await vpage.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
      const releasedState = await vpage.evaluate(() => ({ mode: activeViewport().zoomMode,
        label: activeViewport().zoomLabel,
        remoteDisplayed: activeViewport().remoteDisplayed,
        wrapperHidden: activeViewport().dom.remoteWrap.hidden }));
      assert.equal(releasedState.remoteDisplayed, false);
      assert.equal(releasedState.wrapperHidden, true, "the release left the remote wrapper shown");
      assert.equal(releasedState.mode, "fit", "the release did not return the layout to fit");
      assert.ok(/^\d+%$/.test(releasedState.label),
        `the released label is ${JSON.stringify(releasedState.label)}, not a fit percent`);
      assert.equal((await cornerLast()).includes("Zoom 1:1"), false,
        "the released corner reads Zoom 1:1");
      assert.deepEqual(await localStructure(), structureBefore, "the release disturbed the local series");
      await vpage.keyboard.press("\\");
      assert.equal(await vpage.evaluate(() => activeViewport().zoomMode), "one", "the key did not re-enter the mode");
      await vpage.click("#fit");
      assert.equal(await vpage.evaluate(() => activeViewport().zoomMode), "fit");
      console.log("AC35: the held one-to-one mode drops to fit, the key refuses, the release restores and re-entry works");

      // AC29 and AC24: the one routing path over a three-frame instance.
      // Initial display, a decode miss on the step out, a resident hit on
      // the step back, and the third frame's own record.
      let mark = await seqMark();
      const outboundMark = await vpage.evaluate(() => window.__f202V.outbound.length);
      const decodeMark = await vpage.evaluate(() => window.__f202V.decodeFrames.length);
      // The release button exists only while a frame is shown, and AC35
      // released its display, so this display starts from the idle panel.
      if (await vpage.evaluate(() => remoteOwner !== null && remoteOwner !== undefined)) {
        await vpage.click("#remote-local");
      }
      await state(vpage, IDLE);
      await vpage.locator("#remote-list button", { hasText: MASKED }).click();
      await state(vpage, FETCHED);
      await vpage.click("#remote-display");
      await state(vpage, SHOWN);
      await vpage.waitForFunction(() => remoteOwner?.publishedFrame === 0
        && remoteOwner?.publishedFacts !== null && remoteOwner?.publishedFacts !== undefined);
      await waitPublish(mark);
      assertRouting(await seqSince(mark), { miss: true });
      await vpage.locator("#scrub").focus();
      mark = await seqMark();
      await vpage.keyboard.press("ArrowRight");
      await vpage.waitForFunction(() => remoteOwner?.publishedFrame === 1
        && remoteOwner?.publishedFacts?.parseCount === 1);
      await waitPublish(mark);
      assertRouting(await seqSince(mark), { miss: true });
      mark = await seqMark();
      // AC24: the step to the third frame, on the one staged body.
      await vpage.keyboard.press("ArrowRight");
      await vpage.waitForFunction(() => remoteOwner?.publishedFrame === 2
        && remoteOwner?.publishedFacts?.parseCount === 1);
      await waitPublish(mark);
      assertRouting(await seqSince(mark), { miss: true });
      mark = await seqMark();
      await vpage.keyboard.press("ArrowLeft");
      await vpage.waitForFunction(() => remoteOwner?.publishedFrame === 1
        && remoteOwner?.publishedFacts?.parseCount === 1);
      await waitPublish(mark);
      assertRouting(await seqSince(mark), { miss: false });
      const route = await vpage.evaluate(({ outboundMark, decodeMark }) => ({ decodes: window.__f202V.decodeFrames.slice(decodeMark),
        decodePostKeys: window.__f202V.decodePosts,
        stages: window.__f202V.outbound.slice(outboundMark)
          .filter((post) => post.kind === "stage" && post.role === "decode"),
        bodiesToDecode: window.__f202V.outbound.slice(outboundMark)
          .filter((post) => post.role === "decode" && post.transfers.includes("ArrayBuffer")).length,
        parseCounts: window.__f202V.inbound.filter((entry) => entry.kind === "facts")
          .map((entry) => entry.parseCount) }), { outboundMark, decodeMark });
      // AC24: the body is staged exactly once, the bounded parse runs once
      // per frame record, the per-frame messages carry frame indexes and no
      // second body, and the third frame is the record's own.
      assert.equal(route.stages.length, 1, `the body was staged ${route.stages.length} times`);
      assert.deepEqual(route.stages[0].transfers, ["ArrayBuffer"],
        "the stage did not transfer the body exactly once: the channel's decode end rode this spawn's first stage in AC35");
      assert.equal(route.bodiesToDecode, 1,
        `an ArrayBuffer reached the decode worker ${route.bodiesToDecode} times, not once`);
      assert.deepEqual(route.decodes, [0, 1, 2], `the frame requests were ${JSON.stringify(route.decodes)}`);
      assert.ok(route.decodePostKeys.every((keys) => !keys.includes("body")),
        `a frame message carried a body: ${JSON.stringify(route.decodePostKeys)}`);
      assert.ok(route.parseCounts.length > 0 && route.parseCounts.every((count) => count === 1),
        `a frame record was parsed twice: ${JSON.stringify(route.parseCounts)}`);
      assert.deepEqual(await vpage.evaluate(() => remoteOwner.publishedFacts.parseCount), 1);
      console.log("AC29, AC24: the routing sequence holds and the third frame's record is parsed once on one staged body");

      // AC31: over the drawn remote frame, with the corners toggled off and
      // on, the cross enabled and the magnifier enabled and hovered, every
      // local-derived element reads not rendered by computed style. The
      // frame is the quadrants instance, so the byte read is exact.
      await vpage.click("#remote-local");
      await state(vpage, IDLE);
      await vpage.locator("#remote-list button", { hasText: QUADRANTS }).click();
      await state(vpage, FETCHED);
      await vpage.click("#remote-display");
      await state(vpage, SHOWN);
      await vpage.waitForFunction(() => remoteOwner?.publishedFrame === 0
        && remoteOwner?.publishedFacts !== null && remoteOwner?.publishedFacts !== undefined);
      await vpage.click("#toggle-corners");
      await vpage.click("#toggle-corners");
      await vpage.click("#toggle-cross");
      await vpage.click("#toggle-mag");
      const remoteBox = await vpage.locator(".cell.active .remote-wrap canvas").boundingBox();
      await vpage.mouse.move(remoteBox.x + remoteBox.width / 2, remoteBox.y + remoteBox.height / 2);
      await vpage.evaluate(() => new Promise((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(resolve))));
      const walk = await vpage.evaluate(() => {
        const cell = activeViewport().dom.cell;
        const unseen = [];
        const judge = (name, el, style) => {
          const display = style.display;
          if (display !== "none" && style.visibility !== "hidden") unseen.push({ name, display });
        };
        for (const el of cell.querySelectorAll(".overlay, .scale, .edge")) {
          // The bottom-right corner is the remote display's own notice
          // panel while a remote frame is shown, not a local-derived
          // element, so it is judged by its text below and not here.
          if (el.className === "overlay br") continue;
          judge(el.className, el, getComputedStyle(el));
        }
        const refLines = cell.querySelector(".ref-lines");
        if (refLines) judge(".ref-lines", refLines, refLines.style);
        const ink = cell.querySelector(".ink");
        if (ink && ink.childElementCount !== 0) unseen.push({ name: ".ink children", display: ink.childElementCount });
        for (const id of ["cross-h", "cross-v", "cross-read", "mag"]) {
          const el = document.getElementById(id);
          if (!el) { unseen.push({ name: "#" + id, display: "absent" }); continue; }
          judge("#" + id, el, getComputedStyle(el));
        }
        const notice = cell.querySelector(".overlay.br");
        const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
        return { unseen, notice: notice ? notice.textContent : null,
          canvasBox: canvas.getBoundingClientRect() };
      });
      assert.deepEqual(walk.unseen, [], `local-derived elements rendered over the remote frame: ${JSON.stringify(walk.unseen)}`);
      // QUADRANTS carries no overlay and no shutter, so the remote notice
      // corner's exact expected value is the empty notice, not any text
      // that merely contains "remote" (review pass 1, S3).
      assert.equal(walk.notice, "",
        `the remote notice corner carries ${JSON.stringify(walk.notice)}, not the empty notice`);
      assert.deepEqual(await remotePixels(vpage), [0, 64, 128, 255],
        "the remote frame's bytes under the toggles");
      console.log("AC31: the computed-visibility walk over the corners, scale, edges, ref-lines, ink, cross and magnifier is clean");

      // AC34, the wrapper's visible box with the remote frame drawn, in
      // tile mode and in an empty cell with no local frame loaded. Tile
      // mode is armed on the local image first, because setTileMode refuses
      // a remote-owned cell, and the remote frame is then displayed into
      // that tiled cell.
      await vpage.click("#remote-local");
      await state(vpage, IDLE);
      await vpage.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
      await vpage.keyboard.press("Shift+G");
      await vpage.waitForFunction(() => activeViewport().tileMode, null, { timeout: 10000 });
      await vpage.locator("#remote-list button", { hasText: QUADRANTS }).click();
      await state(vpage, FETCHED);
      await vpage.click("#remote-display");
      await state(vpage, SHOWN);
      await vpage.waitForFunction(() => remoteOwner?.publishedFrame === 0
        && remoteOwner?.publishedFacts !== null && remoteOwner?.publishedFacts !== undefined);
      const tileWalk = await vpage.evaluate(() => {
        const cell = activeViewport().dom.cell;
        const wrap = activeViewport().dom.remoteWrap;
        const rect = wrap.getBoundingClientRect();
        const labels = [...cell.querySelectorAll(".tile-label")]
          .filter((label) => label.getBoundingClientRect().width > 0)
          .map((label) => label.getBoundingClientRect());
        // The stacking read, not only box containment: the element on top
        // at each label's centre is the wrapper or something inside it, so
        // a wrapper the local layout paints under is caught whatever the
        // boxes say (review pass 1, D5).
        const onTop = labels.every((box) => {
          const at = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
          return at !== null && wrap.contains(at);
        });
        return { width: rect.width, height: rect.height, opacity: getComputedStyle(wrap).opacity,
          labels: labels.length, onTop };
      });
      assert.ok(tileWalk.width > 0 && tileWalk.height > 0,
        `the wrapper's box in tile mode is ${tileWalk.width} by ${tileWalk.height}`);
      assert.equal(tileWalk.opacity, "1", "the wrapper is not opaque in tile mode");
      assert.ok(tileWalk.labels > 0 && tileWalk.onTop,
        "a visible tile-label is on top of the remote wrapper");
      assert.deepEqual(await remotePixels(vpage), [0, 64, 128, 255],
        "the remote frame survives tile mode");
      // The empty cell: the remote frame moves to a cell with no local
      // frame loaded, and .cell-empty sits beneath the wrapper there.
      await vpage.click("#remote-local");
      await state(vpage, IDLE);
      await vpage.keyboard.press("Shift+G");
      await vpage.waitForFunction(() => !activeViewport().tileMode, null, { timeout: 10000 });
      await vpage.locator("#layout").click();
      await vpage.locator('#layout-picker [data-columns="2"][data-rows="2"]').click();
      await vpage.waitForFunction(() => viewports.length === 4, null, { timeout: 10000 });
      await vpage.locator('.cell[data-cell="3"]').click();
      await vpage.waitForFunction(() => activeViewport() === viewports[3], null, { timeout: 10000 });
      await vpage.locator("#remote-list button", { hasText: QUADRANTS }).click();
      await state(vpage, FETCHED);
      await vpage.click("#remote-display");
      await state(vpage, SHOWN);
      await vpage.waitForFunction(() => remoteOwner?.publishedFrame === 0
        && remoteOwner?.publishedFacts !== null && remoteOwner?.publishedFacts !== undefined);
      const emptyWalk = await vpage.evaluate(() => {
        const cell = activeViewport().dom.cell;
        const wrap = activeViewport().dom.remoteWrap;
        const rect = wrap.getBoundingClientRect();
        const empty = cell.querySelector(".cell-empty");
        const box = empty?.getBoundingClientRect();
        // The same stacking read as the tile case: the element on top at
        // the empty state's centre is the wrapper (review pass 1, D5).
        const at = box ? document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2) : null;
        return { width: rect.width, height: rect.height,
          emptyShown: empty ? !empty.hidden : false,
          onTop: at !== null && wrap.contains(at) };
      });
      assert.ok(emptyWalk.width > 0 && emptyWalk.height > 0,
        `the wrapper's box in an empty cell is ${emptyWalk.width} by ${emptyWalk.height}`);
      assert.equal(emptyWalk.emptyShown, true, "the empty cell did not keep its .cell-empty state shown");
      assert.equal(emptyWalk.onTop, true, ".cell-empty is on top of the remote wrapper");
      // The byte read the row declares, not a width: the empty cell's
      // remote canvas carries the drawn quadrants bytes.
      assert.deepEqual(await remotePixels(vpage), [0, 64, 128, 255],
        "the empty cell's remote canvas does not carry the drawn quadrants bytes");
      console.log("AC34: the wrapper's box is non-zero in tile mode and in an empty cell, over both labels");

      // AC34's after-fault case, the honest route the review names: the
      // page's own showFault runs from a local preview refused at the
      // network layer, the pattern colour.mjs and forget.mjs use, and the
      // remote display then lands in the faulted cell (review pass 1, D6).
      // The local image is cell 0's, so the fault is armed there.
      await vpage.click("#remote-local");
      await state(vpage, IDLE);
      await vpage.locator('.cell[data-cell="0"]').click();
      await vpage.waitForFunction(() => activeViewport() === viewports[0], null, { timeout: 10000 });
      await vpage.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
      await vpage.route("**/preview", (route) => route.fulfill({ status: 500, body: "refused" }));
      try {
        await vpage.evaluate(() => { dropCache(); showIndex(activeViewport(), activeViewport().viewIndex); });
        await vpage.waitForFunction(() => !activeViewport().dom.fault.hidden
          && activeViewport().dom.fault.textContent.length > 0, null, { timeout: 30000 });
        const faulted = await vpage.evaluate(() => ({ fault: !activeViewport().dom.fault.hidden,
          text: activeViewport().dom.fault.textContent,
          painted: activeViewport().paintedImage === null }));
        assert.equal(faulted.fault, true, "the refused preview did not fault the cell");
        assert.ok(faulted.text.includes("refused"),
          `the fault text is ${JSON.stringify(faulted.text)}, not the refusal`);
        assert.equal(faulted.painted, true, "the fault did not blank the cell's painted image");
      } finally { await vpage.unroute("**/preview"); }
      await vpage.locator("#remote-list button", { hasText: QUADRANTS }).click();
      await state(vpage, FETCHED);
      await vpage.click("#remote-display");
      await state(vpage, SHOWN);
      await vpage.waitForFunction(() => remoteOwner?.publishedFrame === 0
        && remoteOwner?.publishedFacts !== null && remoteOwner?.publishedFacts !== undefined);
      const faultWalk = await vpage.evaluate(() => {
        const cell = activeViewport().dom.cell;
        const wrap = activeViewport().dom.remoteWrap;
        const rect = wrap.getBoundingClientRect();
        const fault = cell.querySelector(".fault");
        const box = fault?.getBoundingClientRect();
        const at = box ? document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2) : null;
        return { width: rect.width, height: rect.height,
          faultShown: fault ? !fault.hidden : false,
          onTop: at !== null && wrap.contains(at) };
      });
      assert.ok(faultWalk.width > 0 && faultWalk.height > 0,
        `the wrapper's box after a fault is ${faultWalk.width} by ${faultWalk.height}`);
      assert.equal(faultWalk.faultShown, true, "the faulted cell did not keep its .fault state");
      assert.equal(faultWalk.onTop, true, ".fault is on top of the remote wrapper");
      assert.deepEqual(await remotePixels(vpage), [0, 64, 128, 255],
        "the faulted cell's remote canvas does not carry the drawn quadrants bytes");
      console.log("AC34: the wrapper's box is non-zero after a fault, over the fault state");
      // Hand the cell back to AC6 healthy: the local route repaints from a
      // served preview once the network refusal is gone.
      await vpage.click("#remote-local");
      await state(vpage, IDLE);
      await vpage.evaluate(() => { dropCache(); showIndex(activeViewport(), activeViewport().viewIndex); });
      await vpage.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);

      // AC6: local A open, display remote B, open local A again. The local
      // canvas is byte-identical as a whole snapshot, not four points, the
      // key image survives, cache.released is the render session's own
      // counted release read in the worker (review pass 1, D2), and the
      // remote surface is gone from view (review pass 1, S2). The fault
      // case above already released its display, so the walk starts idle
      // and activates cell 0 again.
      await state(vpage, IDLE);
      await vpage.locator('.cell[data-cell="0"]').click();
      await vpage.waitForFunction(() => activeViewport() === viewports[0], null, { timeout: 10000 });
      await vpage.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
      const beforeBytes = await localCanvasBytes(vpage);
      const beforeStructure = await localStructure();
      assert.equal(beforeStructure.keys, 1, "the key image did not survive the earlier rows");
      const renderWorker = vpage.workers().find((worker) =>
        new URL(worker.url()).pathname === "/render-worker.js");
      assert.ok(renderWorker, "the image route's render worker is observable");
      const releasesBefore = await renderWorker.evaluate(() => self.__ocelliReleaseCount());
      await vpage.locator("#remote-list button", { hasText: QUADRANTS }).click();
      await state(vpage, FETCHED);
      await vpage.click("#remote-display");
      await state(vpage, SHOWN);
      await vpage.waitForFunction(() => remoteOwner?.publishedFrame === 0
        && remoteOwner?.publishedFacts !== null && remoteOwner?.publishedFacts !== undefined);
      await vpage.click("#remote-local");
      await state(vpage, IDLE);
      await vpage.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
      assert.deepEqual(await localCanvasBytes(vpage), beforeBytes,
        "the handback did not repaint the local image byte-for-byte");
      assert.deepEqual(await localStructure(), beforeStructure, "the handback disturbed the local model");
      assert.equal(await vpage.evaluate(() => activeViewport().remoteDisplayed), false);
      assert.equal(await vpage.evaluate(() => activeViewport().dom.remoteWrap.hidden), true,
        "the remote surface stayed in view after the handback");
      const releasesAfter = await renderWorker.evaluate(() => self.__ocelliReleaseCount());
      assert.equal(releasesAfter, releasesBefore + 1,
        `the render session's counted cache releases read ${releasesBefore} before and ${releasesAfter} after the handback, not one cache.released`);
      const labelsBack = await vpage.evaluate(() => {
        const cell = activeViewport().dom.cell;
        // The bottom-right corner is the remote panel's own notice, hidden
        // again after the handback, so the local-derived labels are the
        // other three corners.
        return ["tl", "tr", "bl"].every((at) =>
          getComputedStyle(cell.querySelector(".overlay." + at)).display !== "none");
      });
      assert.equal(labelsBack, true, "the local-derived labels did not return after the handback");
      console.log("AC6: the handback is byte-identical, the key image survives, cache.released is the render session's counted release, and the remote surface is gone");

      // Slice V4, S1. The counted release wrapper resolves the release_series
      // export once at instance setup and counts only a completed call. This
      // page serves the render glue with the export's body replaced by a
      // plain refusal, so the stage binds, the display draws, and the release
      // is refused inside the wrapper itself. A wrapper that counted before
      // the call, or re-resolved the export on every call, binds a glue
      // without the export cleanly and answers this walk with one counted
      // release thrown in the middle of the drop (audit 2, S1). The refused
      // release is driven through the page's own pending entry, because the
      // page's release path poisons the pair on a refusal and terminates the
      // workers before the count could be read.
      {
        const releasePage = await sliceV.newPage();
        releasePage.setDefaultTimeout(30000);
        const releaseErrors = [];
        releasePage.on("pageerror", (error) => { releaseErrors.push(error.message); console.error("page error", error.message); });
        let doctored = 0;
        await releasePage.route("**/lib/ocelli-wasm/ocelli_wasm.js", async (route) => {
          const reply = await route.fetch();
          const source = await reply.text();
          const start = source.indexOf("export function release_series(series)");
          assert.ok(start >= 0, "the served render glue carries no release_series export to refuse");
          const end = source.indexOf("\n}", start);
          assert.ok(end > start, "the render glue's release_series export has no closing brace");
          doctored += 1;
          await route.fulfill({ response: reply, contentType: "text/javascript; charset=utf-8",
            body: source.slice(0, start) + "export function release_series(series) {\n"
              + "    throw new Error(\"the suite refused the release\");\n" + source.slice(end) });
        });
        await releasePage.goto(origin);
        await releasePage.click("#source-dicomweb");
        await releasePage.locator("#remote-list button", { hasText: STUDY }).click();
        await releasePage.locator("#remote-list button", { hasText: SERIES }).click();
        await releasePage.locator("#remote-list button", { hasText: QUADRANTS }).click();
        await state(releasePage, FETCHED);
        await releasePage.click("#remote-display");
        await state(releasePage, SHOWN);
        await releasePage.waitForFunction(() => remoteOwner?.publishedFrame === 0
          && remoteOwner?.publishedFacts !== null && remoteOwner?.publishedFacts !== undefined);
        assert.ok(doctored >= 1, "the doctored render glue was never served, so this row read the real module");
        const releaseWorker = releasePage.workers().find((worker) =>
          new URL(worker.url()).pathname === "/render-worker.js");
        assert.ok(releaseWorker, "the doctored route's render worker is observable");
        const countBefore = await releaseWorker.evaluate(() => self.__ocelliReleaseCount());
        assert.equal(countBefore, 0, "the display counted a release before any release ran");
        await releasePage.evaluate(() => {
          const pair = remotePairs.get(remoteOwner.spawn);
          const id = remoteNextRpcId();
          pair.pending.set(id, { worker: "render", kind: "release", handle: (reply) => {
            window.__f202RefusedRelease = { ok: reply.ok, code: reply.code ?? null };
          } });
          remotePost(pair, "render", { kind: "release", id, generation: remoteOwner.renderGeneration });
        });
        await releasePage.waitForFunction(() => window.__f202RefusedRelease !== undefined, null, { timeout: 30000 });
        const refused = await releasePage.evaluate(() => window.__f202RefusedRelease);
        assert.equal(refused.ok, false, "the release the doctored glue refuses was answered ok");
        const countAfter = await releaseWorker.evaluate(() => self.__ocelliReleaseCount());
        assert.equal(countAfter, 0,
          `the refused release moved the count to ${countAfter}, so the wrapper counted a release that never returned`);
        await state(releasePage, SHOWN);
        assert.deepEqual(releaseErrors, []);
        await releasePage.close();
        console.log("S1: the release_series export is resolved once at setup and a refused release does not count");
      }

      assert.deepEqual(vErrors, []);
    } finally { await sliceV.close(); }
  } finally {
    try { if (browser) await browser.close(); }
    finally {
      try { if (viewer) await stopViewer(viewer.child); }
      finally {
        try { await proxy.close(); }
        finally { await upstream.close(); }
      }
    }
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
