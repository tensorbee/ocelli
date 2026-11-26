/* global remoteDisplayBusy, remoteOwner, remotePairs, fileSerial, requestAnimationFrame, structuredClone */
// F-202 normal-worker single and multiframe controls. Synthetic files remain in memory.
// PS3.3 C.11.2.1.3.2: LINEAR_EXACT centre127.5/width255 maps stored
// 0,64,128,255 to the same display bytes. Large quadrant interiors avoid
// interpolation at boundaries. MONOCHROME1 reverses those bytes once.
// This script acquires no performance, security or actual trap evidence.
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createServer } from "node:net";
import http from "node:http";
import { longEl, shortEl, startViewer, stopViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright } from "./aspect.mjs";
import { startSyntheticDicomweb } from "./dicomweb.mjs";

const STUDY = "2.25.202001";
const SERIES = "2.25.202002";
const A = "2.25.202003";
const B = "2.25.202004";
const C = "2.25.202005";
const D = "2.25.202006";
const E = "2.25.202007";
const WF = "2.25.202008";
const FETCHED = "The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.";
const SHOWN = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";

function text(value, nul = false) {
  return Buffer.from(value.length % 2 ? value + (nul ? "\0" : " ") : value, "ascii");
}
function u16(value) { const out = Buffer.alloc(2); out.writeUInt16LE(value); return out; }

function image(uid, inverse) {
  const sop = "1.2.840.10008.5.1.4.1.1.7";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)),
    shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)),
    shortEl(2, 0x12, "UI", text("2.25.202", true))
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
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text(inverse ? "MONOCHROME1" : "MONOCHROME2")),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(64)),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1050, "DS", text("127.5")), shortEl(0x28, 0x1051, "DS", text("255")),
    shortEl(0x28, 0x1056, "CS", text("LINEAR_EXACT")), longEl(0x7fe0, 0x10, "OW", pixels)
  ]);
}

// F-265 AC27, PS3.3 C.10.9.1.4.2/.7. The existing explicit-VR builders
// write channel-fastest signed16 samples, with no pixel module or fake facts.
function waveformImage(uid) {
  const sop = "1.2.840.10008.5.1.4.1.1.9.1.2";
  const sequence = (group, element, items) => longEl(group, element, "SQ", Buffer.concat(items.map(bytes => {
    const header = Buffer.alloc(8); header.writeUInt16LE(0xfffe); header.writeUInt16LE(0xe000, 2); header.writeUInt32LE(bytes.length, 4);
    return Buffer.concat([header, bytes]);
  })));
  const channels = ["I", "II", "III"].map(label => Buffer.concat([
    shortEl(0x3a, 0x203, "SH", text(label)), shortEl(0x3a, 0x21a, "US", u16(16)),
    shortEl(0x3a, 0x210, "DS", text("0.001")), shortEl(0x3a, 0x212, "DS", text("1")),
    shortEl(0x3a, 0x213, "DS", text("0")), shortEl(0x3a, 0x214, "DS", text("0")),
    sequence(0x3a, 0x211, [shortEl(8, 0x100, "SH", text("mV"))])
  ]));
  // Each lane spans0..1mV (0..1000uV). At lane height h the own baseline
  // is the lane bottom; the .5mV plateau moves500*h/(1000*1.25)=.4h
  // upwards. Its independent expected row is therefore laneTop+.6h.
  const samples = Buffer.alloc(501 * 3 * 2);
  for (let index = 0; index < 501; index++) for (let channel = 0; channel < 3; channel++) {
    samples.writeInt16LE(index === 0 ? 0 : index === 500 ? 1000 : 500, (index * 3 + channel) * 2);
  }
  const count = Buffer.alloc(4); count.writeUInt32LE(501);
  const multiplex = Buffer.concat([
    shortEl(0x3a, 5, "US", u16(3)), shortEl(0x3a, 0x10, "UL", count), shortEl(0x3a, 0x1a, "DS", text("500")),
    shortEl(0x3a, 0x20, "SH", text("AC27 synthetic")), sequence(0x3a, 0x200, channels),
    shortEl(0x5400, 0x1004, "US", u16(16)), shortEl(0x5400, 0x1006, "CS", text("SS")),
    longEl(0x5400, 0x1010, "OW", samples)
  ]);
  const meta = Buffer.concat([longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)), shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)), shortEl(2, 0x12, "UI", text("2.25.202", true))]);
  const length = Buffer.alloc(4); length.writeUInt32LE(meta.length);
  return Buffer.concat([Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", length), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uid, true)), shortEl(8, 0x60, "CS", text("ECG")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)), sequence(0x5400, 0x100, [multiplex])]);
}

// PS3.3 C.7.6.3: interleaved RGB, unsigned8 bits, no window or ICC.
// Four constant quadrant interiors directly specify the rendered colours.
function colourImage(uid) {
  const sop="1.2.840.10008.5.1.4.1.1.7";
  const meta=Buffer.concat([longEl(2,1,"OB",Buffer.from([0,1])),
    shortEl(2,2,"UI",text(sop,true)),shortEl(2,3,"UI",text(uid,true)),
    shortEl(2,0x10,"UI",text("1.2.840.10008.1.2.1",true)),shortEl(2,0x12,"UI",text("2.25.202",true))]);
  const length=Buffer.alloc(4);length.writeUInt32LE(meta.length);
  const bytes=Buffer.alloc(64*64*3),colours=[[255,0,0],[0,255,0],[0,0,255],[128,64,32]];
  for(let y=0;y<64;y++)for(let x=0;x<64;x++){
    const rgb=colours[(y>=32?2:0)+(x>=32?1:0)];
    for(let c=0;c<3;c++)bytes[(y*64+x)*3+c]=rgb[c];
  }
  return Buffer.concat([Buffer.alloc(128),Buffer.from("DICM"),shortEl(2,0,"UL",length),meta,
    shortEl(8,0x16,"UI",text(sop,true)),shortEl(8,0x18,"UI",text(uid,true)),shortEl(8,0x60,"CS",text("OT")),
    shortEl(0x20,0xd,"UI",text(STUDY,true)),shortEl(0x20,0xe,"UI",text(SERIES,true)),
    shortEl(0x28,2,"US",u16(3)),shortEl(0x28,4,"CS",text("RGB")),shortEl(0x28,6,"US",u16(0)),
    shortEl(0x28,0x10,"US",u16(64)),shortEl(0x28,0x11,"US",u16(64)),
    shortEl(0x28,0x100,"US",u16(8)),shortEl(0x28,0x101,"US",u16(8)),shortEl(0x28,0x102,"US",u16(7)),
    shortEl(0x28,0x103,"US",u16(0)),longEl(0x7fe0,0x10,"OB",bytes)]);
}

// Enhanced CT per-frame transformations, PS3.3 C.7.6.16.2.9/.10.
// Both stored frames are identical. Only the resolved frame facts can
// distinguish the images. Top-level rescale 3/0 is a deliberate wrong fallback.
function enhancedImage(uid = C, aspect = false) {
  const sop = "1.2.840.10008.5.1.4.1.1.2.1";
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])),
    shortEl(2, 2, "UI", text(sop, true)), shortEl(2, 3, "UI", text(uid, true)),
    shortEl(2, 0x10, "UI", text("1.2.840.10008.1.2.1", true)),
    shortEl(2, 0x12, "UI", text("2.25.202", true))
  ]);
  const groupLength = Buffer.alloc(4); groupLength.writeUInt32LE(meta.length);
  const item = bytes => {
    const header = Buffer.alloc(8);
    header.writeUInt16LE(0xfffe, 0); header.writeUInt16LE(0xe000, 2);
    header.writeUInt32LE(bytes.length, 4);
    return Buffer.concat([header, bytes]);
  };
  const frame = (slope, intercept, center, spacing) => item(Buffer.concat([
    ...(spacing ? [longEl(0x28, 0x9110, "SQ", item(shortEl(0x28, 0x30, "DS",
      text(String(spacing[0]) + String.fromCharCode(92) + String(spacing[1])))))] : []),
    longEl(0x28, 0x9132, "SQ", item(Buffer.concat([
      shortEl(0x28, 0x1050, "DS", text(String(center))),
      shortEl(0x28, 0x1051, "DS", text("400")),
      shortEl(0x28, 0x1056, "CS", text("LINEAR"))
    ]))),
    longEl(0x28, 0x9145, "SQ", item(Buffer.concat([
      shortEl(0x28, 0x1052, "DS", text(String(intercept))),
      shortEl(0x28, 0x1053, "DS", text(String(slope))),
      shortEl(0x28, 0x1054, "LO", text("HU"))
    ])))
  ]));
  const pixels = Buffer.alloc(2 * 64 * 64 * 2);
  for (let offset = 0; offset < pixels.length; offset += 2) pixels.writeUInt16LE(1000, offset);
  return Buffer.concat([
    Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", groupLength), meta,
    shortEl(8, 0x16, "UI", text(sop, true)), shortEl(8, 0x18, "UI", text(uid, true)),
    shortEl(8, 0x60, "CS", text("CT")),
    shortEl(0x20, 0xd, "UI", text(STUDY, true)), shortEl(0x20, 0xe, "UI", text(SERIES, true)),
    shortEl(0x28, 2, "US", u16(1)), shortEl(0x28, 4, "CS", text("MONOCHROME2")),
    shortEl(0x28, 8, "IS", text("2")),
    shortEl(0x28, 0x10, "US", u16(64)), shortEl(0x28, 0x11, "US", u16(64)),
    ...(aspect ? [shortEl(0x28, 0x30, "DS", text("9" + String.fromCharCode(92) + "9"))] : []),
    shortEl(0x28, 0x100, "US", u16(16)), shortEl(0x28, 0x101, "US", u16(16)),
    shortEl(0x28, 0x102, "US", u16(15)), shortEl(0x28, 0x103, "US", u16(0)),
    shortEl(0x28, 0x1052, "DS", text("0")), shortEl(0x28, 0x1053, "DS", text("3")),
    longEl(0x5200, 0x9230, "SQ", Buffer.concat([frame(1, -1024, 40, aspect ? [2, 1] : null), frame(2, 0, 2000, aspect ? [1, 2] : null)])),
    longEl(0x7fe0, 0x10, "OW", pixels)
  ]);
}

async function freePort() {
  const server = createServer();
  await new Promise((resolve, reject) => { server.once("error", reject); server.listen(0, "127.0.0.1", resolve); });
  const port = server.address().port;
  await new Promise(resolve => server.close(resolve));
  return port;
}

// A test-only relay holds the actual normal renderer asset request. Browser
// routing did not observe worker fetches on this host, so its counter could
// not prove the intended hold. All other bytes pass through unchanged.
async function relay(port, nativePort) {
  let gate = null, heldResolve = null, count = 0;
  const server = http.createServer(async (req, res) => {
    if (gate && req.url === "/lib/ocelli-wasm/ocelli_wasm_bg.wasm") {
      count++; heldResolve(); await gate;
    }
    const request = http.request({ hostname: "127.0.0.1", port: nativePort,
      path: req.url, method: req.method, headers: req.headers }, response => {
      res.writeHead(response.statusCode, response.headers); response.pipe(res);
    });
    request.on("error", () => { res.writeHead(502); res.end(); });
    req.pipe(request);
  });
  await new Promise((resolve, reject) => { server.once("error", reject); server.listen(port, "127.0.0.1", resolve); });
  return {
    hold() {
      let release;
      gate = new Promise(resolve => { release = resolve; });
      const held = new Promise(resolve => { heldResolve = resolve; });
      return { held, release() { release(); gate = null; }, count: () => count };
    },
    close: () => new Promise(resolve => server.close(resolve))
  };
}

async function state(page, expected) {
  try {
    await page.waitForFunction(value => document.querySelector("#remote-state")?.textContent === value, expected);
  } catch (error) {
    console.error("synthetic controller state", await page.evaluate(() => ({
      state: document.querySelector("#remote-state")?.textContent,
      busy: remoteDisplayBusy, owner: remoteOwner ? { frame: remoteOwner.frame,
        decodeGeneration: remoteOwner.decodeGeneration, renderGeneration: remoteOwner.renderGeneration,
        intent: remoteOwner.intent, done: remoteOwner.done } : null,
      pairs: [...remotePairs.values()].map(p => ({ dead: p.dead, pending: [...p.pending.values()].map(e => e.kind) }))
    })));
    throw error;
  }
}

async function localState(page) {
  return page.evaluate(() => {
    const vp = activeViewport();
    return { seriesKey: vp.seriesKey, viewIndex: vp.viewIndex, scale: vp.scale,
      panX: vp.panX, panY: vp.panY, rotation: vp.rotation, flipH: vp.flipH, flipV: vp.flipV,
      zoomMode: vp.zoomMode, invert: vp.invert, activePreset: vp.activePreset, windowIndex: vp.windowIndex,
      overrideWindow: vp.overrideWindow, shownWindow: vp.shownWindow,
      painted: fileSerial(vp.paintedImage.file), notes: JSON.stringify([...notes]),
      keys: keyImages.size, documents: sessionDocuments.size };
  });
}

async function pixels(page) {
  return page.evaluate(() => {
    const canvas = activeViewport().dom.remoteWrap.querySelector("canvas");
    // Test-only canvas observation. Production pixels stay in the worker.
    const copy = document.createElement("canvas"); copy.width = canvas.width; copy.height = canvas.height;
    const ctx = copy.getContext("2d"); ctx.drawImage(canvas, 0, 0);
    const side = Math.min(canvas.width, canvas.height);
    const left = (canvas.width - side) / 2, top = (canvas.height - side) / 2;
    const values = [[.25, .25], [.75, .25], [.25, .75], [.75, .75]].map(([x, y]) =>
      [...ctx.getImageData(Math.floor(left + side * x), Math.floor(top + side * y), 1, 1).data]);
    return { width: canvas.width, height: canvas.height, values };
  });
}

// Physical bounds derive only from the literal64x64 PixelSpacing(2,1)
// fixture and requested input actions, never from the desired/native camera.
async function cameraBounds(page, {quarter, fitQuarter = false, zoom = 1}) {
  await page.waitForFunction(({quarter, fitQuarter, zoom}) => {
    const owner = remoteOwner, canvas = owner && remotePairs.get(owner.spawn)?.canvas;
    if (!canvas || owner.publishedFrame !== 0 || owner.frameFailed || owner.vp.dom.remoteWrap.hidden
      || owner.vp.dom.remoteWrap.firstElementChild !== canvas) return false;
    const w = canvas.width, h = canvas.height;
    const scale = Math.min(w / (fitQuarter ? 128 : 64), h / (fitQuarter ? 64 : 128)) * zoom;
    const drawW = (quarter ? 128 : 64) * scale, drawH = (quarter ? 64 : 128) * scale;
    const left = (w - drawW) / 2, top = (h - drawH) / 2;
    const scratch = document.createElement("canvas"); scratch.width = w; scratch.height = h;
    const ctx = scratch.getContext("2d"); ctx.drawImage(canvas, 0, 0);
    const sample = (x, y) => Array.from(ctx.getImageData(Math.floor(x), Math.floor(y), 1, 1).data);
    const inside = [sample(Math.max(2, left + drawW * .025), h / 2), sample(w / 2, Math.max(2, top + drawH * .025))];
    const outside = left > 4 ? sample(left / 2, h / 2) : sample(w / 2, top / 2);
    return inside.every(p => p[0] === 87 && p[1] === 87 && p[2] === 87 && p[3] === 255)
      && outside.every((v, i) => v === (i === 3 ? 255 : 0));
  }, {quarter, fitQuarter, zoom});
}
async function cameraQuadrants(page, values) {
  await page.waitForFunction(values => {
    const owner = remoteOwner, canvas = owner && remotePairs.get(owner.spawn)?.canvas;
    if (!canvas || owner.publishedFrame !== 0 || owner.frameFailed || owner.vp.dom.remoteWrap.hidden
      || owner.vp.dom.remoteWrap.firstElementChild !== canvas) return false;
    const scratch = document.createElement("canvas"); scratch.width = canvas.width; scratch.height = canvas.height;
    const ctx = scratch.getContext("2d"); ctx.drawImage(canvas, 0, 0);
    return [[.25,.25],[.75,.25],[.25,.75],[.75,.75]].every(([x,y], i) => {
      const p = ctx.getImageData(Math.floor(x * canvas.width), Math.floor(y * canvas.height), 1, 1).data;
      return p[0] === values[i] && p[1] === values[i] && p[2] === values[i] && p[3] === 255;
    });
  }, values);
  assert.deepEqual((await pixels(page)).values, values.map(v => [v,v,v,255]));
}

async function pointerPixels(page, points) {
  await page.waitForFunction(points => {
    const owner = remoteOwner, canvas = owner && remotePairs.get(owner.spawn)?.canvas;
    if (!canvas || owner.publishedFrame !== 0 || owner.frameFailed || owner.vp.dom.remoteWrap.hidden
      || owner.vp.dom.remoteWrap.firstElementChild !== canvas) return false;
    const scratch = document.createElement("canvas"); scratch.width = canvas.width; scratch.height = canvas.height;
    const ctx = scratch.getContext("2d"); ctx.drawImage(canvas, 0, 0);
    return points.every(([x,y,grey]) => {
      const p = ctx.getImageData(Math.floor(x), Math.floor(y), 1, 1).data;
      return p[0] === grey && p[1] === grey && p[2] === grey && p[3] === 255;
    });
  }, points);
}

async function waitUniformPixels(page,grey) {
  await page.waitForFunction(expected => {
    const canvas=activeViewport().dom.remoteWrap.querySelector("canvas");
    const copy=document.createElement("canvas");copy.width=canvas.width;copy.height=canvas.height;
    const ctx=copy.getContext("2d");ctx.drawImage(canvas,0,0);
    const v=ctx.getImageData(Math.floor(canvas.width/2),Math.floor(canvas.height/2),1,1).data;
    return v[0]===expected&&v[1]===expected&&v[2]===expected&&v[3]===255;
  },grey);
  assert.deepEqual((await pixels(page)).values,Array.from({length:4},()=>[grey,grey,grey,255]));
}

async function handbackImagePixels(page, uid, start, bands = null) {
  const observed = await page.waitForFunction(({uid, start, bands, study, series}) => {
    const owner = remoteOwner, held = window.__f265Handback, pair = owner && remotePairs.get(owner.spawn);
    if (!owner || !held || !pair || pair.dead || remoteDisplayBusy || pair !== held.pair || pair.canvas !== held.canvas || pair.decode !== held.decode || pair.render !== held.render
      || owner.spawn !== held.spawn || owner.identity.instanceUid !== uid || owner.identity.studyUid !== study || owner.identity.seriesUid !== series || owner.sourceKind !== 0 || owner.cancelled || owner.frameFailed
      || owner.vp !== activeViewport() || owner.vp.loadToken !== owner.loadToken || !owner.done || !owner.vp.remoteDisplayed
      || owner.publishedFacts?.kind !== 0 || owner.publishedFacts?.columns !== 64 || owner.publishedFacts?.rows !== 64
      || owner.publishedFrame !== 0 || owner.frame !== 0 || owner.intent !== pair.renderIntent
      || owner.renderGeneration !== pair.renderGeneration || owner.decodeGeneration !== pair.decodeGeneration
      || owner.vp.dom.remoteWrap.hidden || owner.vp.dom.remoteWrap.firstElementChild !== pair.canvas) return false;
    const posts = window.__f265HandbackPosts.slice(start), replies = window.__f265HandbackReplies;
    const stage = posts.findLast(p => p.worker === pair.decode && p.kind === "stage" && p.instance === uid && p.study === study && p.series === series);
    const staged = stage && replies.find(r => r.worker === pair.decode && r.id === stage.id && r.kind === "status" && r.ok === true
      && r.staged === true && r.sourceKind === 0 && r.generation === owner.decodeGeneration);
    const renderStage = posts.findLast(p => p.worker === pair.render && p.kind === "stage" && p.sourceKind === 0 && p.decode === owner.decodeGeneration);
    const renderStaged = renderStage && replies.find(r => r.worker === pair.render && r.kind === "status" && r.id === renderStage.id
      && r.ok === true && r.bound === true && r.staged === true && r.generation === owner.renderGeneration);
    const show = posts.findLast(p => p.worker === pair.render && p.kind === "show" && p.id === owner.showId && p.generation === owner.renderGeneration && p.frame === 0);
    const decode = posts.findLast(p => p.worker === pair.decode && p.kind === "decode" && p.instance === uid && p.study === study && p.series === series && p.generation === owner.decodeGeneration && p.frame === 0);
    const facts = replies.find(r => r.worker === pair.render && r.kind === "facts" && r.id === owner.showId && r.frame === 0
      && r.generation === owner.renderGeneration && r.intent === owner.intent && r.via === "decode");
    const settle = posts.findLast(p => p.worker === pair.render && p.kind === "settle" && p.frame === 0 && p.intent === owner.intent);
    const settled = settle && replies.find(r => r.worker === pair.render && r.kind === "status" && r.id === settle.id && r.ok === true
      && r.published === 0 && r.generation === owner.renderGeneration && r.intent === owner.intent);
    if (!stage || !staged || !renderStaged || !show || !decode || decode.id !== 2 * owner.intent + 1 || !facts || !settled) return false;
    const canvas = pair.canvas, width = canvas.width, height = canvas.height;
    if (!(width > 0 && height > 0) || (bands && (width !== bands.width || height !== bands.height))) return false;
    // Literal64x64 unit-spacing source at Fit, no prior rotation/flip/pan.
    const scale = Math.min(width / 64, height / 64), side = 64 * scale;
    const left = (width - side) / 2, top = (height - side) / 2;
    const scratch = document.createElement("canvas"); scratch.width = width; scratch.height = height;
    const context = scratch.getContext("2d"); context.drawImage(canvas, 0, 0);
    const quad = [[.25,.25],[.75,.25],[.25,.75],[.75,.75]].map(([x,y]) =>
      Array.from(context.getImageData(Math.floor(left + side*x), Math.floor(top + side*y), 1, 1).data));
    if (!quad.every((pixel,i) => pixel.every((value,c) => value === (c === 3 ? 255 : [0,64,128,255][i])))) return false;
    const oldBands = bands ? bands.rows.map(y => Array.from(context.getImageData(bands.column, y-2, 1, 5).data)) : [];
    if (!oldBands.every(strip => strip.every((value,i) => value === (i%4 === 3 ? 255 : 0)))) return false;
    return {uid,spawn:owner.spawn,showId:owner.showId,decodeGeneration:owner.decodeGeneration,renderGeneration:owner.renderGeneration,
      intent:owner.intent,width,height,quad,left,top,side,oldBands,via:facts.via,decodeId:decode.id,settleId:settle.id};
  }, {uid,start,bands,study:STUDY,series:SERIES});
  try { return await observed.jsonValue(); } finally { await observed.dispose(); }
}

async function handbackWaveformPixels(page, uid, start, bands) {
  const observed = await page.waitForFunction(({uid,start,bands,study,series}) => {
    const owner = remoteOwner, held = window.__f265Handback, pair = owner && remotePairs.get(owner.spawn);
    if (!owner || !held || !pair || pair.dead || remoteDisplayBusy || pair !== held.pair || pair.canvas !== held.canvas || pair.decode !== held.decode || pair.render !== held.render
      || owner.spawn !== held.spawn || owner.identity.instanceUid !== uid || owner.identity.studyUid !== study || owner.identity.seriesUid !== series || owner.sourceKind !== 1 || owner.cancelled || owner.frameFailed
      || owner.vp !== activeViewport() || owner.vp.loadToken !== owner.loadToken || !owner.done || !owner.vp.remoteDisplayed || !owner.waveformPublished
      || owner.publishedFrame !== 0 || owner.frame !== 0 || owner.intent !== pair.renderIntent
      || owner.renderGeneration !== pair.renderGeneration || owner.decodeGeneration !== pair.decodeGeneration
      || owner.vp.dom.remoteWrap.hidden || owner.vp.dom.remoteWrap.firstElementChild !== pair.canvas
      || !owner.waveform || owner.waveform.geometryPending || pair.raf || pair.batch
      || [...pair.pending.values()].some(entry=>entry.owner===owner&&["show","frame","ecg-view","resize"].includes(entry.kind))) return false;
    const posts = window.__f265HandbackPosts.slice(start), replies = window.__f265HandbackReplies;
    const stage = posts.findLast(p => p.worker === pair.decode && p.kind === "stage" && p.instance === uid && p.study === study && p.series === series);
    const staged = stage && replies.find(r => r.worker === pair.decode && r.id === stage.id && r.kind === "status" && r.ok === true
      && r.staged === true && r.sourceKind === 1 && r.generation === owner.decodeGeneration);
    const renderStage = posts.findLast(p => p.worker === pair.render && p.kind === "stage" && p.sourceKind === 1 && p.decode === owner.decodeGeneration);
    const renderStaged = renderStage && replies.find(r => r.worker === pair.render && r.kind === "status" && r.id === renderStage.id
      && r.ok === true && r.bound === true && r.staged === true && r.generation === owner.renderGeneration);
    const decodes = posts.filter(p => p.worker === pair.decode && p.kind === "decode" && p.instance === uid && p.study === study && p.series === series
      && p.generation === owner.decodeGeneration && p.frame === 0 && p.id === 2 * owner.intent + 1);
    const ready = replies.findLast(r => r.worker === pair.render && r.kind === "waveform" && r.id === owner.showId && r.frame === 0
      && r.generation === owner.renderGeneration && r.decodeGeneration === owner.decodeGeneration && r.intent === owner.intent);
    const draw = posts.findLast(p => p.worker === pair.render && p.kind === "ecg-view" && p.generation === owner.renderGeneration && p.intent === owner.intent && p.frame === 0);
    const drawn = draw && replies.find(r => r.worker === pair.render && r.kind === "ecg-view" && r.id === draw.id && r.ok === true && r.drawn === true
      && r.generation === owner.renderGeneration && r.intent === owner.intent && r.frame === 0);
    const canvas = pair.canvas, waveform = owner.waveform, view = waveform?.view;
    if (!stage || !staged || !renderStaged || decodes.length !== 1 || !ready || !drawn || !waveform || !view || owner.facts !== null || owner.publishedFacts !== null
      || canvas.width !== bands.width || canvas.height !== bands.height || waveform.deviceWidth !== canvas.width || waveform.deviceHeight !== canvas.height
      || ready.deviceWidth !== canvas.width || ready.deviceHeight !== canvas.height
      || view.timeStart !== 0 || view.timeSpan !== 1.002 || view.amplitudeScale !== 1 || view.amplitudeOffset !== 0
      || view.showGrid !== true || view.lineWidth !== 1 || view.visible.length !== 3 || !view.visible.every(v=>v===true)) return false;
    const scratch = document.createElement("canvas"); scratch.width = canvas.width; scratch.height = canvas.height;
    const context = scratch.getContext("2d"); context.drawImage(canvas, 0, 0);
    const strips = bands.rows.map(y => Array.from(context.getImageData(bands.column,y-2,1,5).data));
    // Accepted trace discriminator: white/AA over red has equal positiveG/B
    // and R>=G. Red grids/brown baselines/yellow labels have zero blue.
    const traces = strips.map(strip => {
      for (let i=0;i<strip.length;i+=4) if (strip[i+1]>0 && strip[i+1]===strip[i+2] && strip[i]>=strip[i+1] && strip[i+3]===255) return true;
      return false;
    });
    if (!traces.every(Boolean)) return false;
    return {uid,spawn:owner.spawn,showId:owner.showId,decodeGeneration:owner.decodeGeneration,renderGeneration:owner.renderGeneration,intent:owner.intent,
      width:canvas.width,height:canvas.height,column:bands.column,rows:bands.rows,traces,strips,metadata:ready.metadata,readyKeys:ready.keys,
      view:ready.view,drawId:draw.id,decodeId:decodes[0].id,forbidden:posts.filter(p=>p.worker===pair.render&&(p.kind==="commands"||p.kind==="settle")).map(p=>p.kind)};
  }, {uid,start,bands,study:STUDY,series:SERIES});
  try { return await observed.jsonValue(); } finally { await observed.dispose(); }
}

async function main() {
  const binary = process.env.F202_VIEWER_BINARY;
  if (!binary) throw new Error("F202_VIEWER_BINARY must name the separately built normal viewer");
  const port = await freePort(), origin = `http://127.0.0.1:${port}`;
  const upstream = await startSyntheticDicomweb({ origin, study: STUDY, series: SERIES,
    instances: [{ uid: A, part10: image(A, true) }, { uid: B, part10: image(B, false) }, { uid: C, part10: enhancedImage() }, { uid: D, part10: enhancedImage(D, true) }, { uid: E, part10: colourImage(E) }, { uid: WF, part10: waveformImage(WF) }] });
  const nativePort = await freePort();
  let viewer, browser, proxy;
  const observations = [];
  try {
    viewer = await startViewer(binary, { OCELLI_PORT: String(nativePort),
      OCELLI_VIEWER_STUDIES_SERVICE_URL: upstream.url, OCELLI_VIEWER_WADO_URI_URL: upstream.url + "/wado" });
    proxy = await relay(port, nativePort);
    const { chromium } = await loadPlaywright(); browser = await chromium.launch();
    const page = await browser.newPage({ viewport: { width: 1100, height: 800 } });
    page.setDefaultTimeout(30000);
    const errors = []; page.on("pageerror", error => { errors.push(error.message); console.error("page error", error.message); });
    page.on("worker", worker => worker.on("close", () => console.error("worker closed", new URL(worker.url()).pathname)));
    await page.goto(origin); await page.click("#source-synthetic");
    await page.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
    await page.click("#rotate"); await page.click("#flip-h"); await page.click("#flip-v");
    const before = await localState(page);
    assert.equal(before.rotation, 90); assert.equal(before.flipH, true); assert.equal(before.flipV, true);
    await page.click("#source-dicomweb");
    await page.locator("#remote-list button", { hasText: STUDY }).click();
    await page.locator("#remote-list button", { hasText: SERIES }).click();
    let spawn;
    for (const [uid, expected] of [[A, [255, 191, 127, 0]], [B, [0, 64, 128, 255]]]) {
      await page.locator("#remote-list button", { hasText: uid }).click(); await state(page, FETCHED);
      assert.deepEqual(await localState(page), before, "fetch changed the local model");
      await page.click("#remote-display"); await state(page, SHOWN);
      const observed = await pixels(page);
      assert.deepEqual(observed.values, expected.map(v => [v, v, v, 255]), "normal worker quadrant pixels");
      const ownership = await page.evaluate(() => ({ spawn: remoteOwner.spawn, decoder: remoteOwner.decodeGeneration,
        renderer: remoteOwner.renderGeneration,
        hiddenCorners: ["tl", "tr", "bl"].every(k => activeViewport().dom.corners[k].hidden),
        notice: { hidden: activeViewport().dom.corners.br.hidden, text: activeViewport().dom.corners.br.textContent } }));
      // No local label is left over a remote frame. The bottom-right corner
      // carries only the remote display's own presentation notice. F-247's
      // remote half now applies the drawn frame's presentation mask, and
      // these quadrant instances carry no overlay and no shutter, so the
      // corner is the empty notice where it used to name the unapplied
      // mask.
      assert.equal(ownership.hiddenCorners, true);
      assert.deepEqual(ownership.notice, { hidden: false, text: "" });
      if (spawn !== undefined) assert.equal(ownership.spawn, spawn, "Show local should preserve the cohort");
      spawn = ownership.spawn;
      assert.deepEqual(await localState(page), before, "Display changed committed local state");
      await page.click("#remote-local"); await state(page, "The DICOMweb panel is idle.");
      assert.equal(await page.evaluate(() => activeViewport().remoteDisplayed), false);
      assert.deepEqual(await localState(page), before, "Show local changed committed local state");
      observations.push({ uid, ...observed, ...ownership });
    }
    assert.deepEqual(errors, []);

    // Hold this exact renderer WASM request on a fresh page. Decoder A has
    // acquired ownership before cancellation, while renderer A is awaiting
    // instantiation. B acquires a newer decoder before A's renderer replies.
    const race = await browser.newPage({ viewport: { width: 1100, height: 800 } });
    race.setDefaultTimeout(30000);
    const raceErrors = []; race.on("pageerror", error => raceErrors.push(error.message));
    await race.goto(origin); await race.click("#source-synthetic");
    await race.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
    await race.click("#source-dicomweb");
    await race.locator("#remote-list button", { hasText: STUDY }).click();
    await race.locator("#remote-list button", { hasText: SERIES }).click();
    const wasmHold = proxy.hold();
    try {
      await race.locator("#remote-list button", { hasText: A }).click(); await state(race, FETCHED);
      await race.click("#remote-display");
      let holdTimer;
      try {
        await Promise.race([wasmHold.held, new Promise((_, reject) => { holdTimer = setTimeout(() => reject(new Error("exact render WASM request was not held")), 30000); })]);
      } catch (error) {
        console.error("race state", await race.evaluate(() => ({ status: document.querySelector("#remote-state").textContent,
          owner: remoteOwner ? { decode: remoteOwner.decodeGeneration, render: remoteOwner.renderGeneration } : null })));
        throw error;
      } finally { clearTimeout(holdTimer); }
      assert.equal(wasmHold.count(), 1);
      const firstGeneration = await race.evaluate(() => remoteOwner.decodeGeneration);
      assert.equal(firstGeneration, 1);
      await race.click("#remote-local"); await state(race, "The DICOMweb panel is idle.");
      await race.locator("#remote-list button", { hasText: B }).click(); await state(race, FETCHED);
      await race.click("#remote-display");
      await race.waitForFunction(() => remoteOwner?.decodeGeneration === 2);
      wasmHold.release(); await state(race, SHOWN);
      const observed = await pixels(race);
      assert.deepEqual(observed.values, [0, 64, 128, 255].map(v => [v, v, v, 255]), "cancelled A cleanup freed or painted over B");
      const owned = await race.evaluate(() => ({ decoder: remoteOwner.decodeGeneration, renderer: remoteOwner.renderGeneration }));
      assert.deepEqual(owned, { decoder: 2, renderer: 2 });
      assert.deepEqual(raceErrors, []);
      observations.push({ case: "cancelled-render-stage-versus-new-decode", heldCount: wasmHold.count(), ...observed, ...owned });
    } finally { wasmHold.release(); await race.close(); }
    // A fresh context proves a single parse and cold decodes 0,1 followed by
    // a resident 0 revisit. Observe page-to-worker traffic without replacing
    // messages, callbacks or transfer lists. Pixels are read only from the
    // real transferred canvas through the existing scratch observation.
    const multiframeContext = await browser.newContext({ viewport: { width: 1100, height: 800 } });
    try {
      await multiframeContext.addInitScript(() => {
        window.__f202DecodeFrames = [];
        const OriginalWorker = window.Worker;
        window.Worker = class extends OriginalWorker {
          constructor(url, options) {
            super(url, options);
            this.__f202Decode = new URL(String(url), location.href).pathname === "/decode-worker.js";
          }
          postMessage(...args) {
            const message = args[0];
            if (this.__f202Decode && message?.kind === "decode") window.__f202DecodeFrames.push(message.frame);
            return Reflect.apply(OriginalWorker.prototype.postMessage, this, args);
          }
        };
      });
      const multi = await multiframeContext.newPage(); multi.setDefaultTimeout(30000);
      const multiErrors = []; multi.on("pageerror", error => multiErrors.push(error.message));
      await multi.goto(origin); await multi.click("#source-synthetic");
      await multi.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
      await multi.click("#source-dicomweb");
      await multi.locator("#remote-list button", { hasText: STUDY }).click();
      await multi.locator("#remote-list button", { hasText: SERIES }).click();
      await multi.locator("#remote-list button", { hasText: C }).click(); await state(multi, FETCHED);
      await multi.click("#remote-display");
      // C.11.2 LINEAR: ((x-(c-0.5))/399+0.5)*255.
      // Stored1000 -> -24 at c40: 86.917... ->87. Frame1 ->2000
      // at c2000:127.819... ->128. Reusing frame1's window on resident0
      // would paint black, so the final87 also challenges cache-hit facts.
      const frames = [];
      for (const [frame, center, grey] of [[0, 40, 87], [1, 2000, 128], [0, 40, 87]]) {
        if (frames.length === 1) {
          await multi.locator("#scrub").focus();
          await multi.locator("#scrub").press("End");
        } else if (frames.length === 2) {
          await multi.locator("#scrub").blur();
          await multi.keyboard.press("ArrowLeft");
        }
        await multi.waitForFunction(({frame, center}) => remoteOwner?.remoteWindow?.center === center
          && remoteOwner.remoteWindow.width === 400 && remoteOwner.remoteWindow.fn === "linear"
          && remoteOwner.publishedFrame === frame && remoteOwner.publishedFacts?.parseCount === 1,
        {frame, center});
        const owned = await multi.evaluate(() => ({ frame: remoteOwner.publishedFrame,
          frames: remoteOwner.frames, window: remoteOwner.remoteWindow,
          parseCount: remoteOwner.publishedFacts.parseCount, counter: document.querySelector("#counter").textContent,
          decodes: [...window.__f202DecodeFrames] }));
        assert.equal(owned.frames, 2); assert.equal(owned.parseCount, 1);
        assert.equal(owned.counter, `${frame + 1} / 2 remote`);
        assert.deepEqual(owned.decodes, frames.length === 0 ? [0] : [0, 1], "resident revisit must not decode again");
        const observed = await pixels(multi);
        assert.deepEqual(observed.values, Array.from({length: 4}, () => [grey, grey, grey, 255]),
          "per-frame modality and VOI must reach the actual remote canvas");
        frames.push({...owned, ...observed});
      }
      // Test-only one-shot native command mutation. LINEAR width0.5 is
      // invalid (minimum1). The normal native command transaction must refuse
      // the whole presentation batch. No worker reply or pixel is injected.
      await multi.evaluate(() => {
        const owner = remoteOwner, original = owner.core;
        window.__f202PresentationMutation = { count: 0, restore: () => { owner.core = original; } };
        owner.core = { ...original, packCommands(...args) {
          const [viewport, commands] = args;
          if (owner.frame === 1 && window.__f202PresentationMutation.count === 0
            && commands.some(command => command.kind === "SetWindow")) {
            window.__f202PresentationMutation.count++;
            const invalid = commands.map(command => command.kind === "SetWindow"
              ? { ...command, width: 0.5, function: "linear" } : command);
            return Reflect.apply(original.packCommands, original, [viewport, invalid]);
          }
          return Reflect.apply(original.packCommands, original, args);
        } };
      });
      try {
        await multi.locator("#scrub").focus(); await multi.locator("#scrub").press("End");
        await state(multi, "The remote presentation could not be applied.");
        await multi.waitForFunction(() => {
          const owner = remoteOwner, pair = remotePairs.get(owner?.spawn);
          return owner?.frameFailed && pair && !pair.raf && !pair.showBusy && pair.pending.size === 0;
        });
        const refused = await multi.evaluate(() => ({ published: remoteOwner.publishedFrame,
          frame: remoteOwner.frame, window: remoteOwner.remoteWindow,
          counter: document.querySelector("#counter").textContent,
          status: document.querySelector("#remote-state").textContent,
          decodes: [...window.__f202DecodeFrames], mutations: window.__f202PresentationMutation.count }));
        assert.equal(refused.mutations, 1);
        assert.equal(refused.frame, 1); assert.equal(refused.published, 0);
        assert.deepEqual(refused.window, {center: 2000, width: 400, fn: "linear"}, "logical window commits at send despite refusal");
        assert.equal(refused.counter, "1 / 2 remote");
        assert.equal(refused.status, "The remote presentation could not be applied.");
        assert.deepEqual(refused.decodes, [0, 1]);
        const retained = await pixels(multi);
        assert.deepEqual(retained.values, Array.from({length: 4}, () => [87, 87, 87, 255]),
          "refused presentation must retain the last published canvas, never settle frame1 under window40");
        observations.push({case: "native-invalid-LINEAR-width-0.5-retains-publication", ...refused, ...retained});
      } finally {
        await multi.evaluate(() => window.__f202PresentationMutation.restore());
      }
      // Same-target ArrowRight clamps to1. The failed selection is retryable,
      // and both frames remain resident throughout refusal and valid retry.
      await multi.locator("#scrub").blur(); await multi.keyboard.press("ArrowRight");
      for (const [frame, center, grey] of [[1, 2000, 128], [0, 40, 87]]) {
        if (frame === 0) await multi.keyboard.press("ArrowLeft");
        await multi.waitForFunction(({frame, center}) => remoteOwner?.publishedFrame === frame
          && !remoteOwner.frameFailed && remoteOwner.remoteWindow?.center === center
          && remoteOwner.publishedFacts?.parseCount === 1, {frame, center});
        const receipt = await multi.evaluate(() => ({ published: remoteOwner.publishedFrame,
          window: remoteOwner.remoteWindow, counter: document.querySelector("#counter").textContent,
          parseCount: remoteOwner.publishedFacts.parseCount, decodes: [...window.__f202DecodeFrames] }));
        assert.equal(receipt.counter, `${frame + 1} / 2 remote`);
        assert.deepEqual(receipt.decodes, [0, 1], "valid cached retry must not decode either resident frame");
        const observed = await pixels(multi);
        assert.deepEqual(observed.values, Array.from({length: 4}, () => [grey, grey, grey, 255]));
        observations.push({case: "valid-resident-retry-after-native-presentation-refusal", frame, ...receipt, ...observed});
      }
      // Native CT catalogue values are the approved HLD/plan windows.
      // PS3.3 C.11.2 LINEAR for modality -24 gives rounded bytes
      // 87 at40/400, 226 at-600/1500 and73 at300/1500 after the pinned1024-entry grey ramp.
      // Real button/keyboard actions must reach the published canvas.
      const controlsBefore = await localState(multi);
      const presetLabels = await multi.locator("#remote-presets button").allTextContents();
      assert.deepEqual(presetLabels,["1 Soft tissue","2 Lung","3 Bone"]);
      for (const [input,grey] of [["lung",226],["bone",73],["soft",87]]) {
        if(input==="lung") await multi.locator("#remote-presets button",{hasText:"2 Lung"}).click();
        else { await multi.locator("#remote-presets button").first().blur(); await multi.keyboard.press(input==="bone"?"3":"1"); }
        await waitUniformPixels(multi,grey);
        assert.deepEqual(await localState(multi),controlsBefore,"remote preset must preserve local state");
        observations.push({case:"actual-native-preset-"+input,grey,...await pixels(multi)});
      }
      await multi.click("#invert"); await waitUniformPixels(multi,168);
      await multi.click("#reset"); await waitUniformPixels(multi,87);
      for(const [button,sentence] of [["#one-to-one","1:1 is not available on the remote frame."],["#play","Cine play is not available on the remote frame."]]) {
        await multi.click(button); await state(multi,sentence); await waitUniformPixels(multi,87);
      }
      assert.deepEqual(await localState(multi),controlsBefore);
      assert.deepEqual(await multi.evaluate(()=>[...window.__f202DecodeFrames]),[0,1],"preset/invert/refusals cannot decode resident frames");
      assert.deepEqual(multiErrors, []);
      observations.push({case: "enhanced-CT-cold-0-cold-1-resident-0", frames});
    } finally { await multiframeContext.close(); }
    // PS3.3 10.7.1.3: spacing is row then column. Deliberately wrong
    // top-level9/9 must lose to actual per-frame2/1 and1/2. A fresh bind
    // keeps resize/rebinding outside this physical-aspect observation.
    const aspectContext = await browser.newContext({ viewport: { width: 1100, height: 800 }, deviceScaleFactor: 1 });
    try {
      await aspectContext.addInitScript(() => {
        window.__f202AspectDecodes = [];
        window.__f202AspectCommands = 0;
        window.__f265HandbackPosts = []; window.__f265HandbackReplies = [];
        const OriginalWorker = window.Worker;
        window.Worker = class extends OriginalWorker {
          constructor(url, options) {
            super(url, options);
            const path = new URL(String(url), location.href).pathname;
            this.__decode = path === "/decode-worker.js"; this.__render = path === "/render-worker.js";
            if (this.__decode || this.__render) this.addEventListener("message", ({data}) => {
              if (!data || typeof data !== "object") return;
              // Observe actual messages, never replace/inject replies or retain buffers.
              const reply = { worker: this, role: this.__decode ? "decode" : "render", kind: data.kind, id: data.id,
                generation: data.generation, decodeGeneration: data.decodeGeneration, intent: data.intent, frame: data.frame,
                ok: data.ok, staged: data.staged, bound: data.bound, sourceKind: data.sourceKind, resident: data.resident,
                published: data.published, drawn: data.drawn, deviceWidth: data.deviceWidth, deviceHeight: data.deviceHeight,
                via: data.via, parseCount: data.facts?.parseCount, keys: Object.keys(data).sort() };
              if (data.kind === "waveform") { reply.metadata = structuredClone(data.metadata); reply.view = structuredClone(data.view); }
              window.__f265HandbackReplies.push(reply);
            });
          }
          postMessage(...args) {
            if (this.__decode && args[0]?.kind === "decode") window.__f202AspectDecodes.push(args[0].frame);
            if (!this.__decode && args[0]?.kind === "commands") window.__f202AspectCommands++;
            if (this.__decode || this.__render) {
              const data = args[0];
              const post = { worker: this, role: this.__decode ? "decode" : "render", kind: data?.kind, id: data?.id,
                generation: data?.generation, intent: data?.intent, frame: data?.frame, decode: data?.decode,
                sourceKind: data?.sourceKind, instance: data?.instance, study: data?.study, series: data?.series,
                hasCanvas: Boolean(data && Object.hasOwn(data, "canvas")) };
              if (data?.kind === "ecg-view") post.view = structuredClone(data.view);
              window.__f265HandbackPosts.push(post);
            }
            return Reflect.apply(OriginalWorker.prototype.postMessage, this, args);
          }
        };
      });
      const aspectPage = await aspectContext.newPage(); aspectPage.setDefaultTimeout(30000);
      const errors = []; aspectPage.on("pageerror", error => errors.push(error.message));
      await aspectPage.goto(origin); await aspectPage.click("#source-synthetic");
      await aspectPage.waitForFunction(() => activeViewport()?.paintedImage && !activeViewport().liveBusy);
      await aspectPage.click("#source-dicomweb");
      await aspectPage.locator("#remote-list button", {hasText: STUDY}).click();
      await aspectPage.locator("#remote-list button", {hasText: SERIES}).click();
      await aspectPage.locator("#remote-list button", {hasText: D}).click(); await state(aspectPage, FETCHED);
      await aspectPage.click("#remote-display"); await state(aspectPage, SHOWN);
      const frames = [];
      for (const [index, grey] of [[0, 87], [1, 128], [0, 87]]) {
        if (frames.length === 1) { await aspectPage.locator("#scrub").focus(); await aspectPage.locator("#scrub").press("End"); }
        if (frames.length === 2) { await aspectPage.locator("#scrub").blur(); await aspectPage.keyboard.press("ArrowLeft"); }
        await aspectPage.waitForFunction(frame => remoteOwner?.publishedFrame === frame && !remoteOwner.frameFailed, index);
        const observed = await aspectPage.evaluate(({index, grey}) => {
          const owner = remoteOwner, canvas = remotePairs.get(owner.spawn).canvas;
          const width = canvas.width, height = canvas.height;
          const scratch = document.createElement("canvas"); scratch.width = width; scratch.height = height;
          const context = scratch.getContext("2d"); context.drawImage(canvas, 0, 0);
          // Literal source extents:64 columns x64rows. Physical64x128 then
          //128x64. Expected Fit is derived from input, not worker aspect.
          const physicalW = index === 0 ? 64 : 128, physicalH = index === 0 ? 128 : 64;
          const fit = Math.min(width / physicalW, height / physicalH);
          const drawW = physicalW * fit, drawH = physicalH * fit;
          const left = (width - drawW) / 2, top = (height - drawH) / 2;
          const sample = (x, y) => [...context.getImageData(Math.floor(x), Math.floor(y), 1, 1).data];
          const inside = [sample(width / 2, height / 2), sample(left + drawW / 4, top + drawH / 4)];
          const outside = left > 4 ? sample(left / 2, height / 2) : sample(width / 2, top / 2);
          return {width, height, cssWidth: owner.vp.dom.cell.clientWidth, cssHeight: owner.vp.dom.cell.clientHeight,
            dpr: window.devicePixelRatio, left, top, drawW, drawH, inside, outside, grey,
            parseCount: owner.publishedFacts.parseCount, decodes: [...window.__f202AspectDecodes]};
        }, {index, grey});
        assert.equal(observed.dpr, 1);
        assert.equal(observed.width, observed.cssWidth); assert.equal(observed.height, observed.cssHeight);
        assert.ok(index === 0 ? observed.left > 4 : observed.top > 4, "fixture must contain its discriminating letterbox margin");
        assert.deepEqual(observed.inside, Array.from({length: 2}, () => [grey, grey, grey, 255]));
        assert.deepEqual(observed.outside, [0, 0, 0, 255], "unit or preceding-frame aspect paints into the expected margin");
        assert.equal(observed.parseCount, 1);
        assert.deepEqual(observed.decodes, frames.length === 0 ? [0] : [0, 1], "resident aspect return must not decode again");
        frames.push({index, ...observed});
      }
      assert.deepEqual(errors, []);
      observations.push({case: "actual-per-frame-physical-aspect-cold0-cold1-resident0", frames});
      const controlsDecodes = await aspectPage.evaluate(() => [...window.__f202AspectDecodes]);
      await aspectPage.click("#rotate");
      await cameraBounds(aspectPage, {quarter: true});
      // A quarter turn preserves the previous Fit scale. Re-Fitting at90
      // would fill the width and wrongly erase its29.5CSSpx side margins.
      await aspectPage.click("#fit");
      await cameraBounds(aspectPage, {quarter: true, fitQuarter: true});
      await aspectPage.keyboard.press("=");
      await cameraBounds(aspectPage, {quarter: true, fitQuarter: true, zoom: Math.exp(.1)});
      await aspectPage.click("#reset");
      await cameraBounds(aspectPage, {quarter: false});
      assert.deepEqual(await aspectPage.evaluate(() => [...window.__f202AspectDecodes]), controlsDecodes,
        "geometry controls must not decode or request new frame facts");
      const reusedSpawn = await aspectPage.evaluate(() => remoteOwner.spawn);
      await aspectPage.click("#remote-local"); await state(aspectPage, "The DICOMweb panel is idle.");
      await aspectPage.locator("#remote-list button", {hasText: A}).click(); await state(aspectPage, FETCHED);
      await aspectPage.click("#remote-display"); await state(aspectPage, SHOWN);
      await cameraQuadrants(aspectPage, [255,191,127,0]);
      await aspectPage.click("#rotate");
      // Canvas positive quarter turn: original bottom-left becomes top-left.
      await cameraQuadrants(aspectPage, [127,255,0,191]);
      await aspectPage.click("#flip-h"); await aspectPage.click("#flip-v");
      // Both flips add a half turn, giving a net three-quarter turn.
      await cameraQuadrants(aspectPage, [191,0,255,127]);
      await aspectPage.click("#remote-local"); await state(aspectPage, "The DICOMweb panel is idle.");
      await aspectPage.locator("#remote-list button", {hasText: B}).click(); await state(aspectPage, FETCHED);
      await aspectPage.click("#remote-display"); await state(aspectPage, SHOWN);
      await cameraQuadrants(aspectPage, [0,64,128,255]);
      assert.equal(await aspectPage.evaluate(() => remoteOwner.spawn), reusedSpawn);
      assert.deepEqual(errors, []);
      observations.push({case: "actual-camera-fit-basis-zoom-reset-flips-and-source-reuse", controlsDecodes, reusedSpawn});
      const pointerDecodes = await aspectPage.evaluate(() => [...window.__f202AspectDecodes]);
      const pointerBox = await aspectPage.locator(".cell.active").boundingBox();
      assert.ok(pointerBox);
      const pointerExtent = await aspectPage.evaluate(() => {
        const canvas = remotePairs.get(remoteOwner.spawn).canvas;
        return {w:canvas.width,h:canvas.height};
      });
      assert.equal(pointerBox.width, pointerExtent.w); assert.equal(pointerBox.height, pointerExtent.h);
      const side = Math.min(pointerExtent.w,pointerExtent.h), left = (pointerExtent.w-side)/2;
      assert.ok(left > 8 && left < 50, "square source has a discriminating side margin");
      await aspectPage.click("#tool-pan");
      await aspectPage.mouse.move(pointerBox.x + pointerBox.width/2, pointerBox.y + pointerBox.height/2);
      await aspectPage.mouse.down();
      await aspectPage.mouse.move(pointerBox.x + pointerBox.width/2 + 50, pointerBox.y + pointerBox.height/2 + 20);
      await aspectPage.mouse.up();
      // Actual +50/+20 pan moves old left/bottom128 and top/right64 into
      // opposite opaque-black margins, and fills the former right margin.
      await pointerPixels(aspectPage, [[left+25,pointerExtent.h*.75,0],
        [(pointerExtent.w+side)/4 + pointerExtent.w/2,pointerExtent.h*.25,64],
        [pointerExtent.w*.75,10,0]]);
      await aspectPage.mouse.move(pointerBox.x + pointerBox.width/4, pointerBox.y + pointerBox.height/4);
      await aspectPage.keyboard.down("Control");
      try { for (let i=0;i<3;i++) await aspectPage.mouse.wheel(0,-10); }
      finally { await aspectPage.keyboard.up("Control"); }
      const k = Math.exp(.1) ** 3;
      const panX = 50 + (1-k) * (pointerExtent.w/4 - pointerExtent.w/2 - 50);
      const zoomLeft = (pointerExtent.w-side*k)/2 + panX;
      assert.ok(zoomLeft > 8 && left+50-zoomLeft > side*k/32,
        "anchor probes must be inside the new picture and outside the old pan");
      // The first probe rejects a missing zoom. The second rejects zooming
      // around the cell centre instead of preserving the quarter-point.
      await pointerPixels(aspectPage, [[(zoomLeft+left+50)/2,pointerExtent.h*.75,128],
        [zoomLeft/2,pointerExtent.h*.75,0]]);
      await aspectPage.click("#reset"); await cameraQuadrants(aspectPage,[0,64,128,255]);
      await pointerPixels(aspectPage, [[(pointerExtent.w+side)/4 + pointerExtent.w/2,pointerExtent.h*.25,0]]);
      assert.deepEqual(await aspectPage.evaluate(() => [...window.__f202AspectDecodes]),pointerDecodes);
      assert.deepEqual(errors,[]);
      observations.push({case:"actual-pointer-pan-and-quarter-point-Ctrl-wheel",pointerExtent,zoomLeft,pointerDecodes});
      const wlLocalBefore=await localState(aspectPage);
      await aspectPage.click("#tool-wl");
      await aspectPage.mouse.move(pointerBox.x+pointerBox.width/2,pointerBox.y+pointerBox.height/2);
      await aspectPage.mouse.down();
      await aspectPage.mouse.move(pointerBox.x+pointerBox.width/2+40,pointerBox.y+pointerBox.height/2-20);
      await aspectPage.mouse.up();
      // LINEAR_EXACT, origin127.5/255, speed255/200=1.275,
      // dx40/dy-20 gives centre153/width306. Rounded bytes0/53/107/213.
      await aspectPage.waitForFunction(()=>remoteOwner.remoteWindow.center===153&&remoteOwner.remoteWindow.width===306);
      await aspectPage.waitForFunction(()=>{
        const c=remotePairs.get(remoteOwner.spawn).canvas;
        const t=document.createElement("canvas");t.width=c.width;t.height=c.height;
        const x=t.getContext("2d");x.drawImage(c,0,0);
        return x.getImageData(Math.floor(c.width*.7),Math.floor(c.height*.75),1,1).data[0]===213;
      });
      assert.deepEqual((await pixels(aspectPage)).values,[0,53,107,213].map(v=>[v,v,v,255]));
      assert.deepEqual(await localState(aspectPage),wlLocalBefore);
      await aspectPage.click("#invert");
      await aspectPage.waitForFunction(()=>remoteOwner.remoteInvert===true);
      // Wait for published pixel change, not merely the sent logical invert.
      await aspectPage.waitForFunction(()=>{
        const c=remotePairs.get(remoteOwner.spawn).canvas;
        const t=document.createElement("canvas");t.width=c.width;t.height=c.height;
        const x=t.getContext("2d");x.drawImage(c,0,0);
        return x.getImageData(Math.floor(c.width*.3),Math.floor(c.height*.25),1,1).data[0]===255;
      });
      assert.deepEqual((await pixels(aspectPage)).values,[255,202,148,42].map(v=>[v,v,v,255]));
      await aspectPage.click("#reset");await cameraQuadrants(aspectPage,[0,64,128,255]);
      assert.deepEqual(await aspectPage.evaluate(()=>[...window.__f202AspectDecodes]),pointerDecodes);
      assert.deepEqual(await localState(aspectPage),wlLocalBefore);
      assert.deepEqual(errors,[]);
      observations.push({case:"actual-mono-WL-drag-and-invert",centre:153,width:306,bytes:[0,53,107,213]});
      const preColourDecodes=await aspectPage.evaluate(()=>[...window.__f202AspectDecodes]);
      await aspectPage.click("#remote-local");await state(aspectPage,"The DICOMweb panel is idle.");
      await aspectPage.locator("#remote-list button",{hasText:E}).click();await state(aspectPage,FETCHED);
      await aspectPage.click("#remote-display");await state(aspectPage,SHOWN);
      const rgbGold=[[255,0,0,255],[0,255,0,255],[0,0,255,255],[128,64,32,255]];
      assert.deepEqual((await pixels(aspectPage)).values,rgbGold,"literal RGB source pixels");
      const colourLocalBefore=await localState(aspectPage);
      const colourCommands=await aspectPage.evaluate(()=>window.__f202AspectCommands);
      await aspectPage.click("#tool-wl");await state(aspectPage,"Colour W/L is unavailable on the remote frame.");
      await aspectPage.locator("#tool-wl").blur();await aspectPage.keyboard.press("1");
      await state(aspectPage,"Colour presets are unavailable on the remote frame.");
      await aspectPage.click("#invert");await state(aspectPage,"Colour invert is unavailable on the remote frame.");
      await aspectPage.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
      assert.equal(await aspectPage.evaluate(()=>window.__f202AspectCommands),colourCommands,"refused colour controls post no commands");
      assert.equal(await aspectPage.locator("#remote-presets").isHidden(),true);
      assert.deepEqual((await pixels(aspectPage)).values,rgbGold,"colour refusals retain the published bitmap");
      assert.deepEqual(await localState(aspectPage),colourLocalBefore);
      assert.deepEqual(await aspectPage.evaluate(()=>[...window.__f202AspectDecodes]),[...preColourDecodes,0]);
      assert.deepEqual(errors,[]);
      observations.push({case:"actual-colour-WL-preset-invert-refusals",rgbGold,colourCommands});
      // AC27: refetch B, then waveform, then the SAME B through the normal
      // commit path on one physical paired canvas. No reply/pixel injection.
      const handbackLocal = await localState(aspectPage);
      await aspectPage.evaluate(() => {
        const vp=activeViewport(),pair=remotePairs.get(remoteOwner.spawn),canvas=vp.dom.canvas;
        if(!vp.paintedImage || !(canvas.width>0&&canvas.height>0))throw new Error("held local image must have a real bitmap");
        window.__f265Handback={pair,canvas:pair.canvas,decode:pair.decode,render:pair.render,spawn:remoteOwner.spawn,
          localImage:vp.paintedImage,localCurrent:currentImage(vp),localSeries:vp.seriesKey,
          localWidth:canvas.width,localHeight:canvas.height,
          localPixels:canvas.getContext("2d").getImageData(0,0,canvas.width,canvas.height).data};
      });
      const getCount=uid=>upstream.requests.filter(r=>r.method==="GET"&&r.path.split("?")[0]===`/dicom-web/studies/${STUDY}/series/${SERIES}/instances/${uid}`).length;
      const restoreLocal=async()=>{
        await aspectPage.click("#remote-local");await state(aspectPage,"The DICOMweb panel is idle.");
        await aspectPage.waitForFunction(()=>{
          const vp=activeViewport(),held=window.__f265Handback,canvas=vp.dom.canvas;
          if(vp.remoteDisplayed||vp.liveBusy||vp.paintedImage!==held.localImage||currentImage(vp)!==held.localCurrent||vp.seriesKey!==held.localSeries
            ||canvas.width!==held.localWidth||canvas.height!==held.localHeight)return false;
          const bytes=canvas.getContext("2d").getImageData(0,0,canvas.width,canvas.height).data;
          return bytes.length===held.localPixels.length&&bytes.every((v,i)=>v===held.localPixels[i]);
        });
        assert.deepEqual(await localState(aspectPage),handbackLocal,"remote handback must preserve the exact held local state");
      };
      const refetch=async uid=>{
        const before=getCount(uid),start=await aspectPage.evaluate(()=>window.__f265HandbackPosts.length);
        await aspectPage.locator("#remote-list button",{hasText:uid}).click();await state(aspectPage,FETCHED);
        assert.equal(getCount(uid),before+1,"each handback source must be genuinely fetched again");
        await aspectPage.click("#remote-display");return start;
      };
      await restoreLocal();
      const firstStart=await refetch(B);const firstImage=await handbackImagePixels(aspectPage,B,firstStart);
      // A square64x64 fit has side=min(W,H), not the preceding D aspect.
      // Select a column strictly inside its LEFT black letterbox and within
      // the waveform's constant sample1..499 plateau, away from endpoints.
      const handbackLeft=(firstImage.width-Math.min(firstImage.width,firstImage.height))/2;
      const column=Math.floor(handbackLeft/2),rows=[0,1,2].map(lane=>Math.round((lane+.6)*firstImage.height/3));
      assert.ok(handbackLeft>0&&column<handbackLeft&&column>firstImage.width/501&&column<firstImage.width*499/501,"actual fitted image must provide the discriminating black/plateau column");
      assert.ok(rows.every(y=>y>=2&&y+2<firstImage.height));
      const bands={width:firstImage.width,height:firstImage.height,column,rows};
      const imageBefore=await handbackImagePixels(aspectPage,B,firstStart,bands);
      await restoreLocal();
      const waveformStart=await refetch(WF);const waveform=await handbackWaveformPixels(aspectPage,WF,waveformStart,bands);
      assert.deepEqual(waveform.traces,[true,true,true]);assert.deepEqual(waveform.forbidden,[]);
      assert.deepEqual(waveform.metadata,{channels:[{label:"I",unit:"mV",status:null},{label:"II",unit:"mV",status:null},{label:"III",unit:"mV",status:null}],parseCount:1});
      assert.deepEqual(waveform.readyKeys,["decodeGeneration","deviceHeight","deviceWidth","frame","generation","id","intent","kind","metadata","view"]);
      await restoreLocal();
      const returnStart=await refetch(B);const imageReturned=await handbackImagePixels(aspectPage,B,returnStart,bands);
      assert.equal(imageBefore.spawn,reusedSpawn);assert.equal(waveform.spawn,reusedSpawn);assert.equal(imageReturned.spawn,reusedSpawn);
      assert.deepEqual(imageReturned.quad,[0,64,128,255].map(v=>[v,v,v,255]));
      assert.deepEqual(await localState(aspectPage),handbackLocal);
      assert.equal(await aspectPage.evaluate(()=>window.__f265HandbackPosts.filter(p=>p.worker===window.__f265Handback.render&&p.kind==="stage"&&p.hasCanvas).length),1,"one physical canvas binds once across every source");
      await restoreLocal();assert.deepEqual(errors,[]);
      observations.push({case:"AC27-image-waveform-same-image-handback",bands,imageBefore,waveform,imageReturned,localRestored:true});
    } finally { await aspectContext.close(); }
    console.log(JSON.stringify({ scope: "actual normal workers and WASM, CPU canvas single and multiframe controls", observations }));
  } finally {
    try { if (browser) await browser.close(); }
    finally {
      try { if (proxy) await proxy.close(); }
      finally {
        try { if (viewer) await stopViewer(viewer.child); }
        finally { await upstream.close(); }
      }
    }
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
