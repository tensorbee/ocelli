/** Specification controls over actual inline page functions, not browser acceptance. */
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import * as ts from "typescript";
import { describe, expect, it, vi } from "vitest";

const html = readFileSync(new URL("./page.html", import.meta.url), "utf8");
const source = html.slice(html.lastIndexOf("<script>") + 8, html.lastIndexOf("</script>"));
const parsed = ts.createSourceFile("page.js", source, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
const functions = new Map(parsed.statements.filter(ts.isFunctionDeclaration).map(node => [node.name!.text, node.getText(parsed)]));
function page(name: string, globals: Record<string, unknown>) {
  const context = createContext({ mixedScene: null, slideOwns: () => false, syncAxisControls: () => false, acquiredSeg: null, acquiredSegJob: null, acquiredSegControls: null, remoteConfig: null, slideView: null, ...globals });
  // mprCell is the page-wide MPR predicate, injected beside the function
  // under test the way remoteOwns is, so a fixture that reads it reads the
  // actual page function and reads false for a stack cell.
  const mprCell = functions.get("mprCell");
  if (mprCell) runInContext(mprCell, context);
  runInContext(functions.get(name) ?? `throw new Error("missing page function ${name}")`, context);
  return (...args: unknown[]) => {
    context.args = args;
    return runInContext(`${name}(...args)`, context) as unknown;
  };
}

describe("local waveform page ownership", () => {
  it("draws only inspect modality on the waveform thumbnail without fetching a record or image", () => {
    const fillText = vi.fn(), fillRect = vi.fn(), drawImage = vi.fn();
    const fetch = vi.fn();
    const context = { fillText, fillRect, drawImage };
    const canvas = { width: 128, height: 128, title: "", getContext: () => context };
    const image = { info: { waveform: true, modality: "ECG" } };
    const paint = page("paintThumb", { thumbBitmaps: new Map(), videoImage: () => false, fetch });
    paint(canvas, { key: "ecg", images: [image] });
    expect(fillRect).toHaveBeenCalledOnce();
    expect(fillText.mock.calls.map(call => call[0])).toEqual(["ECG"]);
    expect(drawImage).not.toHaveBeenCalled();
    expect(fetch).not.toHaveBeenCalled();
  });

  it("rejects an old grey reply while a waveform owns the local canvas", () => {
    const image = { file: {} }, drawGrey = vi.fn(() => true), adoptGrey = vi.fn(() => true);
    const apply = page("applyGrey", { currentImage: () => image, remoteOwns: () => false, drawGrey, adoptGrey });
    expect(apply({ signalDisplayed: true }, {}, image)).toBe(false);
    expect(drawGrey).not.toHaveBeenCalled();
    expect(adoptGrey).not.toHaveBeenCalled();
  });

  it("permits the ordinary image painter again after waveform ownership clears", () => {
    const image = { file: {} }, drawGrey = vi.fn(() => true), adoptGrey = vi.fn(() => true);
    const apply = page("applyGrey", { currentImage: () => image, remoteOwns: () => false, drawGrey, adoptGrey });
    // The adopted paint re-renders a placed lens after vp.grey is written,
    // so the stub cell carries the dom that read touches and no lens node.
    expect(apply({ signalDisplayed: false, dom: {} }, {}, image)).toBe(true);
    expect(drawGrey).toHaveBeenCalledOnce();
    expect(adoptGrey).toHaveBeenCalledOnce();
  });
});

import { parseWaveformRecord, prepareWaveform, drawWaveform, defaultWaveformView, readWaveformPoint, caliperReadout } from "../../../packages/core/src/waveform.js";
// Yield one task for the independently supplied readiness diagnostic.
const setImmediate = (done: () => void) => setTimeout(done, 0);

function wireRecord(samplingFrequency = 500, values = [0.5, -2.5, 1], timeOffsetSeconds = 0) {
  // Scope2 literal WFM1 schema, synthetic calibrated samples .5,-2.5,1mV.
  const json = new TextEncoder().encode(JSON.stringify({ samplingFrequency, samples: values.length,
    multiplexGroupLabel: "synthetic", sampleInterpretation: "SS", bitsAllocated: 16,
    displayScaleMmPerS: null, paddingValue: null,
    channels: [{ label: "II", unit: "mV", timeOffsetSeconds, status: null }] }));
  const length = Math.ceil(json.length / 4) * 4;
  const bytes = new Uint8Array(8 + length + 4 * values.length), words = new DataView(bytes.buffer);
  bytes.set([0x57, 0x46, 0x4d, 0x31]); words.setUint32(4, length, true);
  bytes.fill(0x20, 8, 8 + length); bytes.set(json, 8);
  for (const [index, value] of values.entries()) words.setFloat32(8 + length + index * 4, value, true);
  return bytes;
}
function recordReply() {
  const bytes = wireRecord();
  return new Response(bytes, { headers: { "Content-Length": String(bytes.length) } });
}
function held<T>() { let resolve!: (value: T) => void; const promise = new Promise<T>(done => { resolve = done; }); return { promise, resolve }; }
function signalHarness() {
  const methods = { save: vi.fn(), restore: vi.fn(), measureText: vi.fn(() => ({ width: 35 })),
    setTransform: vi.fn(), setLineDash: vi.fn(), fillRect: vi.fn(), beginPath: vi.fn(),
    moveTo: vi.fn(), lineTo: vi.fn(), stroke: vi.fn(), fillText: vi.fn() };
  const canvas = { getBoundingClientRect: () => ({ left: 10, top: 20, width: 400, height: 200 }), setPointerCapture: vi.fn(), releasePointerCapture: vi.fn(), width: 1, height: 1, style: {} as Record<string, unknown>, getContext: vi.fn(() => methods) };
  const node = () => ({ hidden: false, style: {} as Record<string, unknown> });
  const dom = { canvas, cell: { clientWidth: 400, clientHeight: 200, hidden: false }, frame: node(), stage: node(), tiles: node(), empty: node(),
    fault: { textContent: "" }, ink: { replaceChildren: vi.fn() }, refs: { style: { display: "flex" } } };
  const a = { file: {}, info: { waveform: true, modality: "ECG" } };
  const b = { file: {}, info: { waveform: true, modality: "ECG" } };
  const state = { image: a, remote: false };
  const filePosts = new Map<object, string>(), raf = new Map<number, () => void>();
  let nextRaf = 0;
  const core = { parseWaveformRecord: vi.fn(parseWaveformRecord), prepareWaveform: vi.fn(prepareWaveform),
    defaultWaveformView: vi.fn(defaultWaveformView), drawWaveform: vi.fn(drawWaveform), readWaveformPoint: vi.fn(readWaveformPoint), caliperReadout: vi.fn(caliperReadout) };
  const context = createContext({ mixedScene: null, slideOwns: () => false, syncAxisControls: () => false, Number, Math, Error, Uint8Array, ArrayBuffer, AbortController, Promise, Object,
    displayBinding: null,
    acquiredSeg: null, acquiredSegJob: null, acquiredSegControls: null, remoteConfig: null, slideView: null,
    remoteOwners: new Map(), remoteOwnerAt: () => null, remoteReadingActive: () => false, remotePendingAt: () => false, remotePairs: new Map(), remoteStillOwner: () => false,
    remoteDisplayTarget: null, remoteRelease: vi.fn(), remoteState: vi.fn(), remoteSyncViewportChrome: vi.fn(),
    remoteBrowseOwner: null, remoteStudyPage: null, remoteReadingSlots: { current: null, prior: null },
    document: { getElementById: (id: string) =>
      ["prior-next-page", "remote-list", "remote-slide"].includes(id) ? { hidden: false, replaceChildren: vi.fn() } : null },
    activeViewport: () => vp,
    currentImage: () => state.image, remoteOwns: () => state.remote, openFiles: new WeakSet([a.file, b.file]), changedFiles: new Set(),
    filePosts, loadLibrary: vi.fn(async () => core), ensureFile: vi.fn(async (file: object) => {
      if (!filePosts.has(file)) filePosts.set(file, file === a.file ? "a" : "b");
      return filePosts.get(file);
    }),
    fetch: vi.fn(async () => recordReply()), window: { devicePixelRatio: 2 },
    requestAnimationFrame: (callback: () => void) => { raf.set(++nextRaf, callback); return nextRaf; },
    cancelAnimationFrame: vi.fn((id: number) => { raf.delete(id); }),
    wheelFrame: 0, pendingDelta: 0, wheelCell: 0,
    showFault: vi.fn((_vp: unknown, text: string) => { dom.fault.textContent = text; }),
    hideFault: vi.fn(() => { dom.fault.textContent = ""; }),
    paintOverlays: vi.fn(), paintEdges: vi.fn(), renderInk: vi.fn(), clearLine: vi.fn(), leavePointerFor: vi.fn(),
    draft: null, move: null, grip: null, drag: null, sculpt: null, sculptEnd: vi.fn(), cancelDraft: vi.fn(),
    syncWindowList: vi.fn(),
    syncCineLine: vi.fn(),
    timingFileButton: {},
    timingCustomButton: {},
    // F-248. The histogram panel the remote paths invalidate.
    histogram: { generation: 0, timer: 0, issued: null, committed: null, counts: null, span: null },
    histogramRefuseRemote: vi.fn(), scheduleHistogram: vi.fn(),
    // F-283 D1. The remote ownership change schedules the link, a
    // collaborator these transitions do not assert on.
    scheduleLink: vi.fn(),
    // F-246. The selector state the activation resyncs, a collaborator
    // these transitions do not assert on.
    updateInterpControl: vi.fn(),
    // The waveform fixtures start with neither a prompt nor a segmentation edit.
    promptArm: null, promptGesture: null,
    segEditGesture: null, segEditJob: null, syncSegEditor: vi.fn(), syncFilter: vi.fn(),
    // F-249. The Headers sheet's remote branch and the badge the remote paths resync.
    remoteHeaders: null, remoteHeadersSheet: null, remoteHeadersSettle: vi.fn(), remoteHeadersRelease: vi.fn(), remoteHeadersReply: vi.fn(), syncChecksBadge: vi.fn(),
    vp: undefined,
  });
  const names = ["placeSignalControls", "remoteWaveformInput", "remoteLocalAction", "blankViewport", "remoteDeferred", "abortError", "signalCode", "retireSignal", "signalCurrent", "readSignalResponse",
    "showLocalWaveform", "queueSignalDraw", "drawSignal", "layoutViewport", "retireSignalImageGestures", "clearSignalInput", "signalInputOwner", "syncSignalControls", "signalClearCaliper", "signalScale", "signalPoint", "signalReadout", "signalWheel", "signalPointerDown", "signalPointerMove", "signalPointerUp",
    // The image-change line clearing the waveform display runs, with its
    // own pair helpers, as the page's actual source.
    "clearImageLines", "syncRefLayer", "hideLineNodes",
    // The page-wide MPR predicate, injected as the page's actual function,
    // false for these stack fixtures.
    "mprCell", "syncVolumeBar", "startPromptGesture", "movePromptGesture", "endPromptGesture", "moveSegGesture", "endSegGesture", "cancelSegGesture", "hideSegCursor"];
  for (const name of names) runInContext(functions.get(name)!, context);
  const vp = runInContext("blankViewport(0)", context) as Record<string, unknown>;
  vp.dom = dom; context.vp = vp;
  return { context, vp, dom, a, b, state, core, methods, raf, filePosts,
    call<T>(name: string, ...args: unknown[]): T {
      context.args = args;
      return runInContext(`${name}(...args)`, context) as T;
    },
    flush() { const pending = [...raf.values()]; raf.clear(); for (const callback of pending) callback(); },
  };
}

async function committedSignal() {
  const h = signalHarness();
  const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
  await vi.waitFor(() => expect(h.vp.signal).not.toBeNull());
  expect(h.vp.signalDisplayed).toBe(false);
  h.flush();
  expect(await work).toBe(true);
  return h;
}

describe("local waveform route, draw and lifetime", () => {
  it("uses one held request, shared parser/preparation and commits only after its first device-sized draw", async () => {
    const h = await committedSignal();
    expect(h.context.fetch).toHaveBeenCalledOnce();
    expect((h.context.fetch as ReturnType<typeof vi.fn>).mock.calls[0]?.slice(0, 1)).toEqual(["/waveform"]);
    const request = (h.context.fetch as ReturnType<typeof vi.fn>).mock.calls[0]?.[1] as RequestInit;
    expect(request.headers).toEqual({ "X-Ocelli-File": "a" });
    expect((request.body as Uint8Array).byteLength).toBe(0);
    expect(h.vp.signalDisplayed).toBe(true);
    expect(h.dom.canvas.width).toBe(800); expect(h.dom.canvas.height).toBe(400);
    expect(h.dom.stage.style).toMatchObject({ width: "400px", height: "200px", marginLeft: "-200px", marginTop: "-100px", transform: "none" });
    expect(h.core.parseWaveformRecord).toHaveBeenCalledOnce();
    expect(h.core.prepareWaveform).toHaveBeenCalledOnce();
    expect(h.core.drawWaveform).toHaveBeenCalledOnce();
    expect(h.dom.stage.hidden).toBe(false); expect(h.dom.tiles.hidden).toBe(true);
  });

  it("does not adopt A after B replaces its request, even if A's fetch finally succeeds", async () => {
    const h = signalHarness(), a = held<Response>();
    (h.context.fetch as ReturnType<typeof vi.fn>).mockImplementationOnce(() => a.promise);
    const old = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.context.fetch).toHaveBeenCalledOnce());
    h.state.image = h.b;
    const latest = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.b);
    await vi.waitFor(() => expect(h.vp.signal).not.toBeNull());
    h.flush(); expect(await latest).toBe(true);
    const response = recordReply(), cancel = vi.spyOn(response.body!, "cancel");
    a.resolve(response);
    expect(await old).toBe(false);
    expect(cancel).toHaveBeenCalled();
    expect(h.core.parseWaveformRecord).toHaveBeenCalledOnce();
    expect((h.vp.signal as { image: unknown }).image).toBe(h.b);
  });

  it("retires an old request before an image/source replacement and rejects even its queued RAF", async () => {
    const h = signalHarness();
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.vp.signal).not.toBeNull());
    h.call("retireSignal", h.vp);
    h.state.image = h.b; h.vp.loadToken = Number(h.vp.loadToken) + 1;
    h.flush();
    expect(await work).toBe(false);
    expect(h.core.drawWaveform).not.toHaveBeenCalled();
    expect(h.vp.signalDisplayed).toBe(false);
  });

  it("suspends held local drawing across remote ownership and restores it without another request", async () => {
    const h = await committedSignal();
    const original = (h.vp.signal as { record: unknown }).record;
    h.call("queueSignalDraw", h.vp, h.vp.signal);
    h.call("retireSignal", h.vp, true);
    h.state.remote = true;
    h.flush();
    expect(h.core.drawWaveform).toHaveBeenCalledOnce();
    h.state.remote = false;
    expect(await h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a)).toBe(true);
    h.flush();
    expect(h.core.drawWaveform).toHaveBeenCalledTimes(2);
    expect((h.vp.signal as { record: unknown }).record).toBe(original);
    expect(h.context.fetch).toHaveBeenCalledOnce();
    expect(h.core.prepareWaveform).toHaveBeenCalledOnce();
  });

  it("redraws once for repeated resize requests with the same prepared record and latest DPR", async () => {
    const h = await committedSignal(), measured = h.methods.measureText.mock.calls.length;
    h.dom.cell.clientWidth = 500;
    h.call("layoutViewport", h.vp);
    h.dom.cell.clientHeight = 250;
    (h.context.window as { devicePixelRatio: number }).devicePixelRatio = 1.5;
    h.call("layoutViewport", h.vp);
    expect(h.raf.size).toBe(1);
    h.flush();
    expect(h.dom.canvas.width).toBe(750); expect(h.dom.canvas.height).toBe(375);
    expect(h.core.drawWaveform).toHaveBeenCalledTimes(2);
    expect(h.methods.measureText.mock.calls.length).toBe(measured);
    expect(h.core.prepareWaveform).toHaveBeenCalledOnce();
  });

  it("retries one held410 with a new file identity and does not mix id and source body", async () => {
    const h = signalHarness();
    let posted = 0;
    h.context.ensureFile = vi.fn(async (file: object) => { const id = "held" + ++posted; h.filePosts.set(file, id); return id; });
    (h.context.fetch as ReturnType<typeof vi.fn>).mockResolvedValueOnce(new Response(null, { status: 410 }));
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.vp.signal).not.toBeNull());
    h.flush(); expect(await work).toBe(true);
    const calls = (h.context.fetch as ReturnType<typeof vi.fn>).mock.calls;
    expect(calls).toHaveLength(2);
    expect(calls[0]?.[1].headers).toEqual({ "X-Ocelli-File": "held1" });
    expect(calls[1]?.[1].headers).toEqual({ "X-Ocelli-File": "held2" });
    expect(calls.every(call => call[1].body.byteLength === 0)).toBe(true);
  });

  it("uses the original body for held0 and displays only named refusal codes", async () => {
    const h = signalHarness();
    h.context.ensureFile = vi.fn(async (file: object) => { h.filePosts.set(file, ""); return ""; });
    (h.context.fetch as ReturnType<typeof vi.fn>).mockResolvedValueOnce(new Response("ignored body", { status: 400, headers: { "X-Ocelli-Error": "waveform-class" } }));
    expect(await h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a)).toBe(false);
    expect((h.context.fetch as ReturnType<typeof vi.fn>).mock.calls[0]?.[1].body).toBe(h.a.file);
    expect((h.context.fetch as ReturnType<typeof vi.fn>).mock.calls[0]?.[1].headers).toEqual({});
    expect(h.dom.fault.textContent).toBe("waveform-class");
    expect(h.vp.signalDisplayed).toBe(false);
  });

  it("rejects a declared oversized or truncated response before parser adoption", async () => {
    for (const response of [new Response(new Uint8Array(8), { headers: { "Content-Length": "16842761" } }),
      new Response(new Uint8Array(8), { headers: { "Content-Length": "12" } })]) {
      const h = signalHarness();
      (h.context.fetch as ReturnType<typeof vi.fn>).mockResolvedValueOnce(response);
      expect(await h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a)).toBe(false);
      expect(h.core.parseWaveformRecord).not.toHaveBeenCalled();
      expect(h.dom.fault.textContent).toBe("waveform-record");
    }
  });
});

function installActual(h: ReturnType<typeof signalHarness>, ...names: string[]) {
  for (const name of ["viewerPickerTarget", "timingButtonTarget", ...names]) runInContext(functions.get(name)!, h.context);
  // F-252. onPointerMove's cursor entry beside the readout is the page's
  // actual source, so its schedule half and state come with it, off while
  // cursorState.on stays false.
  if (names.includes("onPointerMove")) {
    runInContext(functions.get("scheduleCursor")!, h.context);
    for (const node of parsed.statements) {
      if (ts.isVariableStatement(node) && node.declarationList.declarations.some((d) => ts.isIdentifier(d.name)
        && ["cursorState", "cursorFrame"].includes(d.name.text))) {
        runInContext(node.getText(parsed), h.context);
      }
    }
  }
}

describe("actual page source transitions for a local waveform", () => {
  it("cancels a waveform still awaiting its response at actual remote activation, before a record exists", async () => {
    const h = signalHarness(), response = held<Response>();
    (h.context.fetch as ReturnType<typeof vi.fn>).mockImplementationOnce(() => response.promise);
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.context.fetch).toHaveBeenCalledOnce());
    Object.assign(h.context, { wheelCell: -1, activeCell: 1 });
    installActual(h, "remotePrepareActivation");
    h.state.remote = true;
    h.call("remotePrepareActivation", h.vp);
    expect(h.vp.signalRequest).toBeNull();
    response.resolve(recordReply());
    expect(await work).toBe(false);
    h.flush();
    expect(h.core.parseWaveformRecord).not.toHaveBeenCalled();
    expect(h.vp.signalDisplayed).toBe(false);
  });

  it("uses actual Show local and showIndex to restore a retained waveform without refetching", async () => {
    const h = await committedSignal(), owner = h.vp.signal;
    const series = { key: "waveform", images: [h.a] };
    Object.assign(h.context, { viewports: [h.vp], wheelCell: -1, activeCell: 0, playing: false,
      selected: null, noteInput: { hidden: true },
      remoteEpoch: 1, remoteStagedMeta: null, remoteFetchOwner: null, remoteDisplayTarget: null,
      remoteDisplayBusy: false, remoteProvider: null,
      remoteSyncActions: vi.fn(), remoteState: vi.fn(), syncControls: vi.fn(), commitLabels: vi.fn(),
      activeViewport: () => h.vp, seriesOf: () => series, positions: new Map(),
      remoteOwns: (vp: { remoteDisplayed?: boolean }) => Boolean(vp.remoteDisplayed),
    });
    installActual(h, "remotePrepareActivation", "remoteRelease", "remoteRestoreCell",
      "remoteClearBrowse", "remoteCancelDisplay", "syncStage", "showIndex");
    h.vp.remoteDisplayed = true;
    h.call("remotePrepareActivation", h.vp);
    h.call("remoteRelease");
    expect(h.vp.remoteDisplayed).toBe(false);
    expect(h.vp.signal).toBe(owner);
    h.flush();
    expect(h.core.drawWaveform).toHaveBeenCalledTimes(2);
    expect(h.context.fetch).toHaveBeenCalledOnce();
    expect(h.core.prepareWaveform).toHaveBeenCalledOnce();
  });

  it("actual image selection retires waveform RAF ownership and invalidates the old image layout stamp", async () => {
    const h = await committedSignal();
    const ordinary = { file: {}, info: { monochrome: true, colour: false } };
    const series = { key: "mixed", images: [h.a, ordinary] };
    Object.assign(h.context, { localFrameAxis: () => false, seriesOf: () => series, currentImage: () => series.images[Number(h.vp.viewIndex)],
      positions: new Map(), activeCell: 1, noteKey: () => "synthetic", directionOf: () => 1,
      videoImage: () => false, refreshFrameWindows: vi.fn(), syncWindowList: vi.fn(),
      drawable: () => true, schedulePrefetch: vi.fn(), seriesWindowWanted: () => false,
      takeGrey: () => null, cacheKey: () => "synthetic-image", pumpMain: vi.fn(async () => true) });
    h.vp.paintedImage = ordinary; h.vp.layoutDirty = false;
    installActual(h, "showIndex");
    h.call("queueSignalDraw", h.vp, h.vp.signal);
    expect(await h.call<Promise<boolean>>("showIndex", h.vp, 1)).toBe(true);
    h.flush();
    expect(h.vp.signal).toBeNull(); expect(h.vp.signalDisplayed).toBe(false);
    expect(h.vp.layoutDirty).toBe(true);
    expect(h.core.drawWaveform).toHaveBeenCalledOnce();
    expect(h.context.pumpMain).toHaveBeenCalledOnce();
  });

  it("actual new-open retirement drops held records and prevents an old RAF from drawing into the next source", async () => {
    const h = await committedSignal();
    Object.assign(h.context, { viewports: [h.vp], videoSources: new Map(), openIds: new Set(["a"]), forgetIds: vi.fn() });
    installActual(h, "beginOpen");
    h.call("queueSignalDraw", h.vp, h.vp.signal);
    h.call("beginOpen", []);
    h.flush();
    expect(h.vp.signal).toBeNull(); expect(h.vp.signalDisplayed).toBe(false);
    expect(h.core.drawWaveform).toHaveBeenCalledOnce();
    expect(h.context.forgetIds).toHaveBeenCalledWith(["a"]);
  });

  it("cancels and unlocks an outstanding owned body reader on replacement", async () => {
    const h = signalHarness(), cancel = vi.fn();
    const stream = new ReadableStream<Uint8Array>({ cancel });
    const response = new Response(stream, { headers: { "Content-Length": String(wireRecord().byteLength) } });
    (h.context.fetch as ReturnType<typeof vi.fn>).mockResolvedValueOnce(response);
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(response.body?.locked).toBe(true));
    h.call("retireSignal", h.vp);
    expect(await work).toBe(false);
    expect(cancel).toHaveBeenCalled();
    expect(response.body?.locked).toBe(false);
    expect(h.core.parseWaveformRecord).not.toHaveBeenCalled();
  });

  it("does not call the image/thumbnail transport for inspect-classified waveform series", async () => {
    const fetchGrey = vi.fn();
    const paint = page("paintThumbs", { AbortController, thumbAbort: null, thumbGeneration: 0,
      seriesList: [{ key: "wf", images: [{ info: { waveform: true, monochrome: true } }] }],
      thumbBitmaps: new Map(), fetchGrey, drawable: () => true });
    await paint();
    expect(fetchGrey).not.toHaveBeenCalled();
  });
});

describe("waveform image-control boundary", () => {
  it("refuses an image Fit without preventing a local source selection out of the waveform", async () => {
    const h = await committedSignal();
    h.context.status = { textContent: "" };
    h.context.remoteDisplayTarget = null;
    installActual(h, "remoteLocalAction", "fitView");
    expect(h.call("fitView", h.vp)).toBe(false);
    expect((h.context.status as { textContent: string }).textContent).toBe("Not available on a waveform.");
    expect(h.call("remoteLocalAction", h.vp)).toBe(true);
    expect(h.vp.signalDisplayed).toBe(true);
  });

  it("gates direct one-to-one image writes before touching canvas or local image data", () => {
    const draw = page("paintOneToOne", {});
    expect(draw({ signalDisplayed: true }, 4, 4, 4, 4, 0, 0)).toBeUndefined();
  });
});

describe("pending waveform module ownership", () => {
  it("settles its cancelled load while leaving the shared library promise owned by its loader", async () => {
    const h = signalHarness(), library = held<unknown>();
    h.context.loadLibrary = vi.fn(() => library.promise);
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.context.loadLibrary).toHaveBeenCalledOnce());
    h.call("retireSignal", h.vp, true);
    expect(await work).toBe(false);
    expect(h.context.fetch).not.toHaveBeenCalled();
    library.resolve(h.core);
    await Promise.resolve();
    expect(h.vp.signal).toBeNull();
  });
});

describe("distinct local and remote waveform ownership", () => {
  it("does not use the hidden local waveform's refusal surface for a remote owner's control", async () => {
    const status = { textContent: "remote state" };
    const remoteChooseWindow = vi.fn(() => false);
    const invoke = page("chooseWindow", { remoteOwns: () => true, remoteChooseWindow, status });
    const vp = { signalDisplayed: true };
    expect(await invoke(vp, {})).toBe(false);
    expect(remoteChooseWindow).toHaveBeenCalledWith(vp, {}, {});
    expect(status.textContent).toBe("remote state");
  });
});

describe("independent first-draw and queued image authority", () => {
  it("refuses a nonrepresentable default time axis without committing a no-touch draw", async () => {
    const h = signalHarness();
    h.context.fetch = vi.fn(async () => {
      const bytes = wireRecord(1e308);
      return new Response(bytes, { headers: { "Content-Length": String(bytes.length) } });
    });
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.vp.signal).not.toBeNull());
    h.flush();
    expect(await work).toBe(false);
    expect(h.vp.signalDisplayed).toBe(false);
    expect(h.vp.signal).toBeNull();
    expect(h.methods.fillRect).not.toHaveBeenCalled();
    expect(h.dom.fault.textContent).toBe("waveform-record");
  });

  it("retires this cell's queued image-wheel navigation before the waveform owns it", async () => {
    const h = signalHarness(), showIndex = vi.fn();
    h.context.cancelAnimationFrame = vi.fn((id: number) => { h.raf.delete(id); });
    Object.assign(h.context, { wheelFrame: 0, pendingDelta: 0, wheelCell: 0, viewports: [h.vp], showIndex });
    runInContext(functions.get("queueSlice")!, h.context);
    h.call("queueSlice", 1);
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.vp.signal).not.toBeNull());
    h.flush();
    expect(await work).toBe(true);
    expect(showIndex).not.toHaveBeenCalled();
    expect(h.context.pendingDelta).toBe(0);
    expect(h.context.cancelAnimationFrame).toHaveBeenCalled();
  });
});

describe("waveform refused ownership cleanup", () => {
  it("preserves another cell's queued image wheel work", async () => {
    const h = signalHarness(), other = { viewIndex: 4 }, showIndex = vi.fn();
    Object.assign(h.context, { wheelCell: 1, viewports: [h.vp, other], showIndex });
    runInContext(functions.get("queueSlice")!, h.context);
    h.call("queueSlice", 2);
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.vp.signal).not.toBeNull()); h.flush();
    expect(await work).toBe(true);
    expect(showIndex).toHaveBeenCalledWith(other, 6);
  });
  it("retires a thrown first draw and cannot revive it on resize", async () => {
    const h = signalHarness(); h.core.drawWaveform.mockImplementation(() => { throw new Error("synthetic"); });
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.vp.signal).not.toBeNull()); const owner = h.vp.signal;
    h.flush(); expect(await work).toBe(false);
    expect(h.vp.signal).toBeNull(); expect(h.vp.signalDisplayed).toBe(false);
    expect(h.vp.signalRequest).toBeNull(); expect(h.vp.viewContext).toBeNull();
    expect(h.dom.fault.textContent).toBe("waveform-record");
    h.call("queueSignalDraw", h.vp, owner); expect(h.raf.size).toBe(0);
    expect(h.context.paintOverlays).not.toHaveBeenCalled();
  });
  it("retires a failed redraw without invoking image painters", async () => {
    const h = await committedSignal(); (h.context.paintOverlays as ReturnType<typeof vi.fn>).mockClear();
    h.core.drawWaveform.mockReturnValue(false);
    h.call("queueSignalDraw", h.vp, h.vp.signal); h.flush();
    expect(h.vp.signal).toBeNull(); expect(h.vp.signalDisplayed).toBe(false);
    expect(h.vp.viewContext).toBeNull(); expect(h.dom.fault.textContent).toBe("waveform-record");
    expect(h.context.paintOverlays).not.toHaveBeenCalled();
  });
});

function signalDom() {
  const nodes: SignalNode[] = [];
  type Handler = () => void;
  type SignalNode = { tag: string; children: unknown[]; hidden: boolean; textContent: string; style: Record<string, unknown>;
    attrs: Record<string, string>; listeners: Record<string, Handler>; signalOwner?: unknown; type?: string; checked?: boolean;
    value?: string; id?: string; firstChild?: SignalNode; append: (...items: unknown[]) => void; replaceChildren: () => void;
    setAttribute: (name: string, value: string) => void; addEventListener: (name: string, callback: Handler) => void; remove: () => void };
  function node(tag: string): SignalNode {
    const result: SignalNode = { tag, children: [], hidden: false, textContent: "", style: {}, attrs: {}, listeners: {},
      append(...items) { result.children.push(...items); result.firstChild = result.children[0] as SignalNode; },
      replaceChildren() { result.children = []; }, setAttribute(name, value) { result.attrs[name] = value; },
      addEventListener(name, callback) { result.listeners[name] = callback; }, remove: vi.fn() };
    nodes.push(result); return result;
  }
  const controls = node("div");
  return { nodes, controls, document: { getElementById: () => controls, createElement: node,
    createElementNS: (_ns: string, tag: string) => node(tag), createTextNode: (text: string) => text } };
}

describe("held local waveform controls and gestures", () => {
  it("uses owner-scoped controls and batches many inputs into one held-record redraw", async () => {
    const h = await committedSignal(), dom = signalDom(); h.context.document = dom.document;
    h.call("syncSignalControls");
    const owner = h.vp.signal as { view: { showGrid: boolean; lineWidth: number; visible: boolean[]; amplitudeScale: number } };
    const checks = dom.nodes.filter(node => node.type === "checkbox");
    expect(checks).toHaveLength(2); checks[0]!.checked = false; checks[0]!.listeners.change!();
    checks[1]!.checked = false; checks[1]!.listeners.change!();
    const width = dom.nodes.find(node => node.type === "number")!;
    width.value = "2.5"; width.listeners.change!(); width.value = "Infinity"; width.listeners.change!();
    const plus = dom.nodes.find(node => node.textContent === "Amplitude +")!; plus.listeners.click!();
    expect(owner.view).toMatchObject({ visible: [false], showGrid: false, lineWidth: 2.5, amplitudeScale: 2 });
    expect(h.raf.size).toBe(1); h.flush();
    expect(h.core.parseWaveformRecord).toHaveBeenCalledOnce(); expect(h.core.prepareWaveform).toHaveBeenCalledOnce();
    expect(h.context.fetch).toHaveBeenCalledOnce();
    h.state.image = h.b; plus.listeners.click!(); expect(owner.view.amplitudeScale).toBe(2);
  });
  it("anchors time zoom at the pointer, selects axes and pans in device coordinates", async () => {
    const h = await committedSignal();
    const owner = h.vp.signal as { view: { timeSpan: number; timeStart: number; amplitudeScale: number; amplitudeOffset: number } };
    const wheel = (extra = {}) => ({ clientX: 210, clientY: 120, deltaY: -400, ctrlKey: false, shiftKey: false, preventDefault: vi.fn(), ...extra });
    h.call("signalWheel", h.vp, wheel({ ctrlKey: true }));
    expect(owner.view.timeSpan).toBe(0.003); expect(owner.view.timeStart).toBe(0.0015); expect(owner.view.amplitudeScale).toBe(1);
    h.call("signalWheel", h.vp, wheel({ shiftKey: true })); expect(owner.view.amplitudeScale).toBe(2); expect(owner.view.timeSpan).toBe(0.003);
    h.call("signalWheel", h.vp, wheel()); expect(owner.view.amplitudeScale).toBe(4); expect(owner.view.timeSpan).toBe(0.0015);
    h.call("signalPointerDown", h.vp, { clientX: 110, clientY: 70, button: 0, pointerId: 7, preventDefault: vi.fn() });
    const start = owner.view.timeStart;
    h.call("signalPointerMove", h.vp, { clientX: 150, clientY: 80, pointerId: 7 });
    expect(owner.view.timeStart).toBeCloseTo(start - 0.00015, 14); expect(owner.view.amplitudeOffset).toBe(-20);
    expect(h.raf.size).toBe(1); h.flush(); expect(h.core.prepareWaveform).toHaveBeenCalledOnce();
  });
  it("reads the actual calibrated 500Hz endpoints as absolute 1s and 2mV", async () => {
    const h = signalHarness(), dom = signalDom(); h.context.document = dom.document;
    // Actual WFM1 samples from stored1000 and0 under sensitivity.002,
    // correction1, baseline-1.5: calibrated.5 and-1.5mV. Not pixel deltas.
    const values = new Array<number>(501).fill(-1.5); values[0] = 0.5;
    h.context.fetch = vi.fn(async () => { const bytes = wireRecord(500, values); return new Response(bytes, { headers: { "Content-Length": String(bytes.length) } }); });
    const frame = { append: vi.fn() }; Object.assign(h.dom.frame, frame);
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.vp.signal).not.toBeNull()); h.flush(); expect(await work).toBe(true);
    const owner = h.vp.signal as { caliperEnabled: boolean; caliper: unknown; ui: { caliper: { textContent: string } } };
    owner.caliperEnabled = true;
    h.call("signalPointerDown", h.vp, { clientX: 10, clientY: 70, button: 0, pointerId: 5, preventDefault: vi.fn() });
    h.call("signalPointerMove", h.vp, { clientX: 10 + 400 * 500 / 501, clientY: 120, pointerId: 5 });
    expect(owner.caliper).toEqual({ channel: 0, deltaSeconds: 1, deltaValue: 2, unit: "mV" });
    expect(owner.ui.caliper.textContent).toBe("1 s, 2 mV"); expect(h.core.caliperReadout).toHaveBeenCalledOnce();
    expect((h.vp.signal as { ui: { readout: { textContent: string } } }).ui.readout.textContent).toBe("II: 1 s, -1.5 mV");
    h.call("signalClearCaliper", h.vp, owner); expect(owner.caliper).toBeNull();
  });
  it("reports no sample for NaN and retires inputs on remote suspension while keeping record/view", async () => {
    const h = await committedSignal(), dom = signalDom(); h.context.document = dom.document; h.call("syncSignalControls");
    const owner = h.vp.signal as { record: { samples: Float32Array }; view: unknown; ui: { readout: { textContent: string } }; gesture: unknown };
    owner.record.samples[0] = NaN;
    h.call("signalReadout", h.vp, owner, { clientX: 10, clientY: 70 }); expect(owner.ui.readout.textContent).toBe("no sample");
    h.call("signalPointerDown", h.vp, { clientX: 10, clientY: 70, button: 0, pointerId: 4, preventDefault: vi.fn() });
    const view = owner.view; h.call("retireSignal", h.vp, true);
    expect(h.vp.signal).toBe(owner); expect(owner.view).toBe(view); expect(owner.gesture).toBeNull(); expect(dom.controls.hidden).toBe(true);
  });
  it("retires image gestures created during the asynchronous waveform load at actual first commit", async () => {
    const h = signalHarness(); const reply = held<Response>(); h.context.fetch = vi.fn(() => reply.promise);
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.context.fetch).toHaveBeenCalled());
    h.context.drag = { cell: 0, id: 9 }; h.context.wrap = { releasePointerCapture: vi.fn() };
    reply.resolve(recordReply()); await vi.waitFor(() => expect(h.vp.signal).not.toBeNull()); h.flush();
    expect(await work).toBe(true); expect(h.context.drag).toBeNull();
    expect((h.context.wrap as { releasePointerCapture: ReturnType<typeof vi.fn> }).releasePointerCapture).toHaveBeenCalledWith(9);
  });
});

describe("local waveform input authority", () => {
  it("refuses stale gesture moves and empty-unit readout never invents a unit", async () => {
    const h = await committedSignal();
    const owner = h.vp.signal as { ui: unknown; record: { header: { channels: { unit: string }[] } }; view: { timeStart: number } };
    const ui = { readout: { textContent: "" }, caliper: { textContent: "" } }; owner.ui = ui;
    owner.record.header.channels[0]!.unit = "";
    h.call("signalReadout", h.vp, owner, { clientX: 10, clientY: 70 }); expect(ui.readout.textContent).toBe("II: 0 s, 0.5");
    h.call("signalPointerDown", h.vp, { clientX: 10, clientY: 70, button: 0, pointerId: 3, preventDefault: vi.fn() });
    const start = owner.view.timeStart; h.state.image = h.b;
    h.call("signalPointerMove", h.vp, { clientX: 210, clientY: 120, pointerId: 3 }); expect(owner.view.timeStart).toBe(start);
    h.call("signalWheel", h.vp, { clientX: 210, clientY: 120, deltaY: -1, preventDefault: vi.fn() }); expect(owner.view.timeStart).toBe(start);
  });
  it("rejects nonfinite scale products and retires calipers at a geometry change", async () => {
    const h = await committedSignal();
    const owner = h.vp.signal as { view: { amplitudeScale: number }; caliper: unknown; overlay: unknown };
    owner.view.amplitudeScale = Number.MAX_VALUE;
    h.call("signalScale", h.vp, owner, 2); expect(owner.view.amplitudeScale).toBe(Number.MAX_VALUE); expect(h.raf.size).toBe(0);
    owner.view.amplitudeScale = 1; owner.caliper = { deltaSeconds: 1 };
    h.dom.cell.clientWidth = 500; h.call("queueSignalDraw", h.vp, owner); expect(owner.caliper).toBeNull();
  });
  it("refuses annotation, mark and image-grid controls without blocking source selection", async () => {
    const h = await committedSignal(), status = { textContent: "" }; h.context.status = status;
    for (const name of ["deleteSelected", "beginEdit", "toggleKey", "chooseSize", "chooseColor", "toggleTileMode"]) {
      runInContext(functions.get(name)!, h.context); h.call(name, {}); expect(status.textContent).toBe("Not available on a waveform.");
    }
  });
});

describe("local waveform caliper cancellation", () => {
  it("uses actual Escape to retire the toggle, endpoint and capture owner", async () => {
    const h = await committedSignal(), dom = signalDom(); h.context.document = dom.document; h.call("syncSignalControls");
    const owner = h.vp.signal as { caliperEnabled: boolean; gesture: unknown; caliper: unknown };
    owner.caliperEnabled = true;
    h.call("signalPointerDown", h.vp, { clientX: 10, clientY: 70, button: 0, pointerId: 8, preventDefault: vi.fn() });
    installActual(h, "onKey"); h.call("onKey", { key: "Escape" });
    expect(owner.caliperEnabled).toBe(false); expect(owner.gesture).toBeNull(); expect(owner.caliper).toBeNull();
    expect(h.dom.canvas.releasePointerCapture).toHaveBeenCalledWith(8);
  });
});

describe("independent waveform controls consumer combinations", () => {
  it("uses the approved continuous magnitude for a one-unit wheel delta", async () => {
    const h = await committedSignal();
    const view = (h.vp.signal as { view: { amplitudeScale: number; timeSpan: number } }).view;
    const span = view.timeSpan;
    h.call("signalWheel", h.vp, { clientX: 210, clientY: 70, deltaY: -1, ctrlKey: false, shiftKey: false, preventDefault: vi.fn() });
    // Canonical Scope7, independently stated before repair. -400 doubles,
    // whereas -1 is the400th root of2, preserving actual event magnitude.
    const factor = 2 ** (1 / 400);
    expect(view.amplitudeScale).toBe(factor);
    expect(view.timeSpan).toBe(span / factor);
  });

  it("names the actual header channel in its point readout", async () => {
    const h = await committedSignal(), dom = signalDom(); h.context.document = dom.document; h.call("syncSignalControls");
    h.call("signalReadout", h.vp, h.vp.signal, { clientX: 10, clientY: 70 });
    expect((h.vp.signal as { ui: { readout: { textContent: string } } }).ui.readout.textContent).toContain("II");
  });
  it("does not read the active waveform while hovering another cell", async () => {
    const h = await committedSignal(), dom = signalDom(); h.context.document = dom.document; h.call("syncSignalControls");
    h.context.viewportAt = () => ({ cell: 1 }); h.context.pointReadout = vi.fn();
    installActual(h, "onPointerMove");
    h.call("onPointerMove", { clientX: 510, clientY: 70, pointerId: 1 });
    expect((h.vp.signal as { ui: { readout: { textContent: string } } }).ui.readout.textContent).toBe("");
  });
  it("retires or recomputes a prior point readout after time zoom", async () => {
    const h = await committedSignal(), dom = signalDom(); h.context.document = dom.document; h.call("syncSignalControls");
    h.call("signalReadout", h.vp, h.vp.signal, { clientX: 10, clientY: 70 });
    const output = (h.vp.signal as { ui: { readout: { textContent: string } } }).ui.readout;
    const before = output.textContent; expect(before).not.toBe("");
    h.call("signalWheel", h.vp, { clientX: 210, clientY: 70, deltaY: -400, ctrlKey: true, shiftKey: false, preventDefault: vi.fn() });
    h.flush(); expect(output.textContent).not.toBe(before);
  });
  it("settles and retires a prepared first draw when layout hides its cell", async () => {
    const h = signalHarness(); h.vp.cell = 1;
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.vp.signal).not.toBeNull());
    const first = { cell: 0, dom: { cell: { hidden: false } } };
    Object.assign(h.context, { viewports: [first, h.vp], activeCell: 0, MAX_SIDE: 3,
      remoteDisplayTarget: null, remoteLocalAction: vi.fn(() => true),
      clamp: (value: number, low: number, high: number) => Math.min(high, Math.max(low, value)),
      ensureViewport: vi.fn(), wrap: { style: { setProperty: vi.fn() }, classList: { toggle: vi.fn() } },
      releaseVideoCell: vi.fn(), leavePointer: vi.fn(), setActive: vi.fn(), syncActiveOutline: vi.fn(),
      fillCells: vi.fn(), shownViewports: () => [], relayout: vi.fn(), syncSeriesRows: vi.fn(), markPicker: vi.fn(), scheduleLink: vi.fn() });
    installActual(h, "setLayout", "volumeFusionSourceLeaving", "volumeFusionLeave");
    let result: boolean | "pending" = "pending"; void work.then(value => { result = value; });
    h.call("setLayout", 1, 1); h.flush();
    await new Promise<void>(done => setImmediate(done));
    try { expect(result).toBe(false); expect(h.vp.signalRequest).toBeNull(); expect(h.vp.signal).toBeNull(); }
    finally { h.call("retireSignal", h.vp); await work; }
  });
});

function installSignalLayout(h: ReturnType<typeof signalHarness>) {
  h.vp.cell = 1;
  const first = { cell: 0, dom: { cell: { hidden: false } } };
  Object.assign(h.context, { viewports: [first, h.vp], activeCell: 0, MAX_SIDE: 3,
    remoteDisplayTarget: null, remoteLocalAction: vi.fn(() => true),
    clamp: (value: number, low: number, high: number) => Math.min(high, Math.max(low, value)),
    ensureViewport: vi.fn(), wrap: { style: { setProperty: vi.fn() }, classList: { toggle: vi.fn() } },
    releaseVideoCell: vi.fn(), leavePointer: vi.fn(), setActive: vi.fn(), syncActiveOutline: vi.fn(),
    fillCells: vi.fn(), shownViewports: () => h.dom.cell.hidden ? [] : [h.vp], relayout: vi.fn(),
    syncStage: vi.fn(), syncSeriesRows: vi.fn(), markPicker: vi.fn(), scheduleLink: vi.fn(),
    currentImage: (vp: unknown) => vp === h.vp ? h.state.image : null,
    seriesOf: () => ({ key: "held-waveform", images: [h.a] }), positions: new Map() });
  installActual(h, "setLayout", "showIndex", "volumeFusionSourceLeaving", "volumeFusionLeave");
}

describe("repaired waveform input and layout authority", () => {
  it("retains a committed record/view across hide/reveal but never revives old control listeners", async () => {
    const h = await committedSignal(), dom = signalDom(); h.context.document = dom.document; h.call("syncSignalControls");
    const owner = h.vp.signal as { view: { amplitudeScale: number }; load: number };
    const oldPlus = dom.nodes.find(node => node.textContent === "Amplitude +")!.listeners.click!;
    oldPlus(); h.flush(); expect(owner.view.amplitudeScale).toBe(2);
    const view = owner.view, epoch = h.vp.signalEpoch, load = h.vp.loadToken;
    installSignalLayout(h); h.call("setLayout", 1, 1);
    expect(h.dom.cell.hidden).toBe(true); expect(h.vp.signal).toBe(owner); expect(owner.view).toBe(view);
    expect(h.vp.loadToken).toBe(Number(load) + 1); expect(owner.load).toBe(h.vp.loadToken); expect(h.vp.signalEpoch).toBe(Number(epoch) + 1);
    expect(dom.controls.hidden).toBe(true); expect(h.raf.size).toBe(0);
    oldPlus(); expect(view.amplitudeScale).toBe(2);
    h.call("setLayout", 2, 1); h.flush();
    expect(h.vp.signal).toBe(owner); expect(owner.view).toBe(view); expect(h.vp.signalDisplayed).toBe(true);
    oldPlus(); expect(view.amplitudeScale).toBe(2);
    const newPlus = dom.nodes.filter(node => node.textContent === "Amplitude +").at(-1)!;
    newPlus.listeners.click!(); expect(view.amplitudeScale).toBe(4);
    expect(h.context.fetch).toHaveBeenCalledOnce(); expect(h.core.parseWaveformRecord).toHaveBeenCalledOnce(); expect(h.core.prepareWaveform).toHaveBeenCalledOnce();
  });
  it("routes ordinary hover to the actual other image cell while a captured pan can leave its canvas", async () => {
    const h = await committedSignal(), dom = signalDom(); h.context.document = dom.document; h.call("syncSignalControls");
    const image = { cell: 1 }, ordinary = vi.fn(); h.context.viewportAt = () => image; h.context.pointReadout = ordinary;
    installActual(h, "onPointerMove");
    h.call("onPointerMove", { clientX: 510, clientY: 70, pointerId: 7 });
    expect(ordinary).toHaveBeenCalledOnce(); expect(h.core.readWaveformPoint).not.toHaveBeenCalled();
    h.call("signalPointerDown", h.vp, { clientX: 110, clientY: 70, button: 0, pointerId: 7, preventDefault: vi.fn() });
    const view = (h.vp.signal as { view: { timeStart: number } }).view;
    h.call("onPointerMove", { clientX: 510, clientY: 70, pointerId: 7 });
    expect(view.timeStart).toBe(-0.006); expect(ordinary).toHaveBeenCalledOnce();
  });
  it("clears stale point text after pan, visibility change, amplitude and resize", async () => {
    const h = await committedSignal(), dom = signalDom(); h.context.document = dom.document; h.call("syncSignalControls");
    const owner = h.vp.signal as { ui: { readout: { textContent: string } } };
    const show = () => { h.call("signalReadout", h.vp, owner, { clientX: 10, clientY: 70 }); expect(owner.ui.readout.textContent).not.toBe(""); };
    show(); h.call("signalPointerDown", h.vp, { clientX: 10, clientY: 70, button: 0, pointerId: 1, preventDefault: vi.fn() });
    h.call("signalPointerMove", h.vp, { clientX: 110, clientY: 80, pointerId: 1 }); expect(owner.ui.readout.textContent).toBe("");
    show(); h.call("signalScale", h.vp, owner, 2); expect(owner.ui.readout.textContent).toBe("");
    show(); const channel = dom.nodes.find(node => node.type === "checkbox")!; channel.checked = false; channel.listeners.change!(); expect(owner.ui.readout.textContent).toBe("");
    channel.checked = true; channel.listeners.change!(); show(); h.dom.cell.clientWidth = 500;
    h.call("queueSignalDraw", h.vp, owner); expect(owner.ui.readout.textContent).toBe("");
  });
  it("prints a literal source-owned channel name and absolute offset time", async () => {
    const h = signalHarness(), dom = signalDom(); h.context.document = dom.document;
    h.context.fetch = vi.fn(async () => { const bytes = wireRecord(500, [0.5, -2.5, 1], 0.25); return new Response(bytes, { headers: { "Content-Length": String(bytes.length) } }); });
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.vp.signal).not.toBeNull()); h.flush(); expect(await work).toBe(true);
    h.call("signalReadout", h.vp, h.vp.signal, { clientX: 10, clientY: 70 });
    expect((h.vp.signal as { ui: { readout: { textContent: string } } }).ui.readout.textContent).toBe("II: 0.25 s, 0.5 mV");
  });
});

describe("hidden waveform source qualification", () => {
  it("drops a committed record rather than rebinding a changed posted identity", async () => {
    const h = await committedSignal(), owner = h.vp.signal;
    installSignalLayout(h); h.filePosts.set(h.a.file, "replacement"); h.call("setLayout", 1, 1);
    expect(h.vp.signal).toBeNull(); expect(h.vp.signalDisplayed).toBe(false); expect(h.vp.viewContext).toBeNull();
    expect(owner).not.toBeNull(); expect(h.context.fetch).toHaveBeenCalledOnce();
  });
  it("aborts its actual pending fetch ownership when hidden before record preparation", async () => {
    const h = signalHarness(); installSignalLayout(h);
    let signal: AbortSignal | undefined;
    h.context.fetch = vi.fn((_url: string, init: RequestInit) => new Promise((_resolve, reject) => {
      signal = init.signal as AbortSignal;
      signal.addEventListener("abort", () => reject(Object.assign(new Error("aborted"), { name: "AbortError" })), { once: true });
    }));
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.context.fetch).toHaveBeenCalledOnce()); h.call("setLayout", 1, 1);
    expect(await work).toBe(false); expect(signal?.aborted).toBe(true); expect(h.vp.signalRequest).toBeNull();
    expect(h.vp.signal).toBeNull(); h.flush(); expect(h.core.drawWaveform).not.toHaveBeenCalled();
  });
});

describe("waveform hover replaces image pointer authority", () => {
  it("clears the old image cross when actual under-pointer hover enters a waveform", async () => {
    const h = await committedSignal(), dom = signalDom(); h.context.document = dom.document; h.call("syncSignalControls");
    Object.assign(h.context, { viewportAt: () => h.vp, lastPointer: {}, hideCross: vi.fn(), mag: { hidden: false } });
    installActual(h, "onPointerMove", "pointReadout");
    h.call("onPointerMove", { clientX: 10, clientY: 70, pointerId: 1 });
    expect(h.context.lastPointer).toBeNull(); expect(h.context.hideCross).toHaveBeenCalledOnce();
    expect((h.vp.signal as { ui: { readout: { textContent: string } } }).ui.readout.textContent).toBe("II: 0 s, 0.5 mV");
  });
});

describe("ROOT waveform user intent during pending remote Display", () => {
  function pending(h: ReturnType<typeof signalHarness>) {
    h.context.remoteDisplayTarget = {vp:h.vp};
    h.context.activeCell = 0;
    h.context.remoteCancelDisplay = vi.fn(() => { h.context.remoteDisplayTarget = null; });
    h.context.remoteState = vi.fn(); h.context.remoteSyncViewportChrome = vi.fn();
    h.context.viewportAt = () => h.vp;
    installActual(h,"remoteLocalAction");
    return h.context.remoteCancelDisplay as ReturnType<typeof vi.fn>;
  }
  it("actual local waveform pointer press cancels the older pending Display", async () => {
    const h = await committedSignal(), release = pending(h); installActual(h,"onPointerDown");
    h.call("onPointerDown",{clientX:210,clientY:120,button:0,pointerId:11,preventDefault:vi.fn()});
    expect(release).toHaveBeenCalledOnce(); expect(h.context.remoteDisplayTarget).toBeNull();
    expect(h.vp.signalDisplayed).toBe(true);
  });
  it("actual local waveform wheel cancels the older pending Display", async () => {
    const h = await committedSignal(), release = pending(h); installActual(h,"onWheel");
    h.call("onWheel",{clientX:210,clientY:120,deltaX:0,deltaY:-400,deltaMode:0,ctrlKey:true,shiftKey:false,preventDefault:vi.fn()});
    expect(release).toHaveBeenCalledOnce(); expect(h.context.remoteDisplayTarget).toBeNull();
  });
  it("actual current waveform control cancels the older pending Display", async () => {
    const h = await committedSignal(), release = pending(h), dom = signalDom(); h.context.document=dom.document;
    h.call("syncSignalControls"); const plus=dom.nodes.find(n=>n.textContent==="Amplitude +")!; plus.listeners.click!();
    expect(release).toHaveBeenCalledOnce(); expect(h.context.remoteDisplayTarget).toBeNull();
  });
  it("a retired waveform control cannot cancel the current pending Display", async () => {
    const h = await committedSignal(), dom = signalDom(); h.context.document = dom.document;
    h.call("syncSignalControls"); const old = dom.nodes.find(n => n.textContent === "Amplitude +")!.listeners.click!;
    h.vp.signalEpoch = Number(h.vp.signalEpoch) + 1;
    const release = pending(h), target = h.context.remoteDisplayTarget;
    old(); expect(release).not.toHaveBeenCalled(); expect(h.context.remoteDisplayTarget).toBe(target);
  });
  it("background waveform drawing preserves pending Display", async () => {
    const h = await committedSignal(), release = pending(h), target=h.context.remoteDisplayTarget;
    h.call("queueSignalDraw",h.vp,h.vp.signal);h.flush();
    expect(release).not.toHaveBeenCalled();expect(h.context.remoteDisplayTarget).toBe(target);
  });
});

describe("independent captured current waveform input", () => {
  for (const handler of ["onPointerMove", "onPointerUp"]) {
    it(handler + " cancels a Display started after capture when current user motion changes the view", async () => {
      const h = await committedSignal();
      h.context.viewportAt = () => h.vp;
      installActual(h, "onPointerDown", "onPointerMove", "onPointerUp");
      h.call("onPointerDown", { clientX:210, clientY:120, button:0, pointerId:11, preventDefault:vi.fn() });
      const owner = h.vp.signal as { gesture: unknown; view: { timeStart: number } };
      expect(owner.gesture).not.toBeNull();
      const before = owner.view.timeStart;
      h.context.remoteDisplayTarget = { vp:h.vp };
      h.context.remoteCancelDisplay = vi.fn(() => { h.context.remoteDisplayTarget = null; });
      h.call(handler, { type:handler === "onPointerUp" ? "pointerup" : "pointermove", clientX:250, clientY:120,
        pointerId:11, preventDefault:vi.fn() });
      expect(owner.view.timeStart).not.toBe(before);
      expect(h.context.remoteCancelDisplay).toHaveBeenCalledOnce();
      expect(h.context.remoteDisplayTarget).toBeNull();
    });
  }
});

describe("waveform non-authoring input preserves pending Display", () => {
  for (const input of ["hover","other-pointer","cancel"]) {
    it(input+" cannot cancel pending Display",async()=>{
      const h=await committedSignal(),dom=signalDom();h.context.document=dom.document;h.call("syncSignalControls");
      Object.assign(h.context,{viewportAt:()=>h.vp,lastPointer:{},hideCross:vi.fn(),mag:{hidden:false}});
      installActual(h,"onPointerDown","onPointerMove","onPointerUp","pointReadout");
      if(input!=="hover")h.call("onPointerDown",{clientX:210,clientY:120,button:0,pointerId:11,preventDefault:vi.fn()});
      const target={vp:h.vp};h.context.remoteDisplayTarget=target;
      h.context.remoteCancelDisplay=vi.fn(()=>{h.context.remoteDisplayTarget=null;});
      const before={...(h.vp.signal as {view:Record<string,unknown>}).view};
      h.call(input==="cancel"?"onPointerUp":"onPointerMove",{type:input==="cancel"?"pointercancel":"pointermove",
        clientX:250,clientY:120,pointerId:input==="other-pointer"?22:11,preventDefault:vi.fn()});
      expect(h.context.remoteCancelDisplay).not.toHaveBeenCalled();expect(h.context.remoteDisplayTarget).toBe(target);
      expect((h.vp.signal as {view:Record<string,unknown>}).view).toEqual(before);
    });
  }
});


describe("remote activation and a never-painted local waveform", () => {
  it("retires a prepared first RAF rather than retaining an uncommitted record", async () => {
    const h = signalHarness();
    const work = h.call<Promise<boolean>>("showLocalWaveform", h.vp, h.a);
    await vi.waitFor(() => expect(h.vp.signal).not.toBeNull());
    expect(h.vp.signalDisplayed).toBe(false);
    Object.assign(h.context, { wheelCell: -1, activeCell: 1 });
    installActual(h, "remotePrepareActivation");
    h.state.remote = true;
    h.call("remotePrepareActivation", h.vp);
    expect(await work).toBe(false);
    expect(h.vp.signal).toBeNull();
    h.flush();
    expect(h.core.drawWaveform).not.toHaveBeenCalled();
  });
});

describe("committed local waveform through remote waveform activation", () => {
  it("keeps exact local record and changed view through actual activation and Show local without reacquisition", async () => {
    const h = await committedSignal();
    const local = h.vp.signal as { record: unknown; view: {timeStart:number; amplitudeScale:number} };
    const record = local.record, view = local.view;
    view.timeStart = 0.25; view.amplitudeScale = 2;
    const remoteCanvas = {style:{}}, remoteWrap = {children:[] as unknown[],hidden:true,replaceChildren(...children:unknown[]){this.children=children;}};
    Object.assign(h.dom,{remoteWrap});
    const remote = {vp:h.vp,spawn:1,sourceKind:1,waveformPublished:true,epoch:1,loadToken:h.vp.loadToken};
    const checks = {shown:h.a.file,sheet:null,due:null,token:0,timer:1};
    Object.assign(h.context, {checks,clearTimeout:vi.fn(),viewports:[h.vp],wheelCell:-1,activeCell:0,playing:false,selected:null,noteInput:{hidden:true},
      remoteEpoch:1,remoteStagedMeta:null,remoteFetchOwner:null,remoteDisplayBusy:false,
      remoteDisplayTarget:{vp:h.vp,owner:remote,cancel:{resolve:vi.fn()}},
      remoteOwners:new Map(),remoteProvider:null,remotePairs:new Map([[1,{canvas:remoteCanvas,owner:remote}]]),
      remoteBrowseOwner:null,remoteStudyPage:null,remoteReadingSlots:{current:null,prior:null},
      remoteHeaders:null,remoteHeadersSheet:null,remoteShutdownOwner:vi.fn(),remoteSyncActions:vi.fn(),
      positionRemotePanel:vi.fn(),syncControls:vi.fn(),commitLabels:vi.fn(),
      document:{getElementById:(id:string)=>["prior-next-page","remote-list","remote","remote-slide"].includes(id)
        ? {hidden:false,replaceChildren:vi.fn()} : null},
      activeViewport:()=>h.vp,seriesOf:()=>({key:"waveform",images:[h.a]}),positions:new Map(),
      remoteOwns:(vp:{remoteDisplayed?:boolean})=>Boolean(vp.remoteDisplayed)});
    installActual(h,"remotePrepareActivation","showRemoteFrame","remoteIccNotice","remoteIccKindName","iccWarning",
      "remoteLayoutWaveform","remoteRelease","remoteRestoreCell","remoteClearBrowse","remoteCancelDisplay",
      "remoteOwnerAt","remoteStillOwner","syncStage","showIndex","checksRemoteTarget","checksShown");
    h.call("showRemoteFrame",h.vp,remote);
    expect(h.vp.remoteDisplayed).toBe(true); expect(h.vp.signal).toBe(local);
    expect(checks.shown).toBeNull();
    expect(h.context.clearTimeout).toHaveBeenCalledWith(1);
    expect(local.record).toBe(record); expect(local.view).toBe(view);
    h.call("remoteRelease"); h.flush();
    expect(h.vp.remoteDisplayed).toBe(false); expect(h.vp.signal).toBe(local);
    expect(local.view).toBe(view); expect(view).toMatchObject({timeStart:0.25,amplitudeScale:2});
    expect(h.core.drawWaveform).toHaveBeenCalledTimes(2);
    expect(h.core.parseWaveformRecord).toHaveBeenCalledOnce(); expect(h.core.prepareWaveform).toHaveBeenCalledOnce();
    expect(h.context.fetch).toHaveBeenCalledOnce();
  });
});
