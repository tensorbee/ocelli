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
// This script acquires no performance, security or trap evidence. Synthetic
// files remain in memory on the DICOMweb upstream.
//
// Browser globals inside page.evaluate callbacks.
/* global remoteOwner, remotePairs, remoteFlushBatch, MessagePort, self */
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createServer } from "node:net";
import http from "node:http";
import { fileURLToPath } from "node:url";

import { longEl, shortEl, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { startSyntheticDicomweb } from "./dicomweb.mjs";

const STUDY = "2.25.203001";
const SERIES = "2.25.203002";
const QUADRANTS = "2.25.203003";
const JXL = "2.25.203004";
const MASKED = "2.25.203005";
const FETCHED = "The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.";
const SHOWN = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";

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
            factsMask: facts !== null && typeof facts === "object" ? Object.hasOwn(facts, "mask") : false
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
// suites, and so the control owns no upstream bytes of its own.
function relay(port, nativePort) {
  const server = http.createServer((req, res) => {
    const request = http.request({ hostname: "127.0.0.1", port: nativePort,
      path: req.url, method: req.method, headers: req.headers }, (response) => {
      res.writeHead(response.statusCode, response.headers); response.pipe(res);
    });
    request.on("error", () => { res.writeHead(502); res.end(); });
    req.pipe(request);
  });
  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, "127.0.0.1", () => resolve(server));
  });
}

async function state(page, expected) {
  await page.waitForFunction((value) => document.querySelector("#remote-state")?.textContent === value, expected);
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

async function remotePixels(page) {
  return page.evaluate(() => {
    const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
    const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
    const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
    const side = Math.min(canvas.width, canvas.height);
    const left = (canvas.width - side) / 2, top = (canvas.height - side) / 2;
    const values = [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]].map(([x, y]) =>
      ctx.getImageData(Math.floor(left + side * x), Math.floor(top + side * y), 1, 1).data[0]);
    return values;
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
  const upstream = await startSyntheticDicomweb({ origin, study: STUDY, series: SERIES,
    instances: [{ uid: QUADRANTS, part10: quadrantImage(QUADRANTS) }, { uid: JXL, part10: jpegXlImage(JXL) },
      { uid: MASKED, part10: maskedMultiFrameImage(MASKED) }] });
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
    // stage-refusal sentence is the one it writes today, the AC36
    // precedent, and the code itself is read from the reply the page
    // receives through the wrapped stage reply handler above, so a fixture
    // refused as anything but `unsupported-syntax` goes red.
    const refusal = "The remote instance could not be staged.";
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
  } finally {
    try { if (browser) await browser.close(); }
    finally {
      try { if (viewer) await stopViewer(viewer.child); }
      finally {
        try { await new Promise((resolve) => proxy.close(resolve)); }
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
