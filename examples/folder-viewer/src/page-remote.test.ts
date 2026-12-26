/** Actual inline page functions in a CPU sandbox. No worker, wasm or browser proof. */
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import * as ts from "typescript";
import { describe, expect, it, vi } from "vitest";
import { packCommands } from "../../../packages/core/src/commands.js";

const html = readFileSync(new URL("./page.html", import.meta.url), "utf8");
const script = html.slice(html.lastIndexOf("<script>") + 8, html.lastIndexOf("</script>"));
const parsed = ts.createSourceFile("page.js", script, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
const functions = new Map(parsed.statements.filter(ts.isFunctionDeclaration).map(node => [node.name!.text, node.getText(parsed)]));

describe("remote display filter ownership", () => {
  it.each([{ tileMode: true }, { signalDisplayed: true }])("ignores retained local state %o", local => {
    const vp = { ...local, cell: 0, remoteDisplayed: true, dom: { corners: {
      tl: {}, tr: {}, bl: {}, br: { hidden: true, textContent: "" }
    } } };
    const owner = { sourceKind: 0, paintedFilter: 612, facts: { kind: 0, filterWithoutPadding: true } };
    const pick = { disabled: true, value: "0" };
    const strength = { disabled: true, value: "25" };
    const note = { textContent: "" };
    const context = createContext({ vp, remoteOwners: new Map([[vp, owner]]), activeCell: 0,
      updateInterpControl: vi.fn(), paintScale: vi.fn(),
      setViewerSelect: (el: typeof pick, value: string) => { el.value = value; },
      document: { getElementById: (id: string) => id === "image-filter" ? pick : id === "filter-strength" ? strength : note }
    });
    for (const name of ["remoteOwns", "remoteOwnerAt", "mprCell", "filterStack", "filterReason", "filterLabel",
      "syncFilter", "paintOverlays", "assignText", "remotePresentationNotice"]) {
      runInContext(functions.get(name)!, context);
    }
    runInContext("syncFilter(vp); paintOverlays(vp)", context);
    expect(pick).toEqual({ disabled: false, value: "2" });
    expect(strength).toEqual({ disabled: false, value: "100" });
    expect(vp.dom.corners.br).toEqual({ hidden: false, textContent: "Smooth 100%" });
    owner.facts.filterWithoutPadding = false;
    owner.paintedFilter = 0;
    runInContext("syncFilter(vp)", context);
    expect(pick.disabled).toBe(true);
    expect(note.textContent).toContain("padding");
    owner.facts.filterWithoutPadding = true;
    runInContext("syncFilter(vp)", context);
    expect(pick.disabled).toBe(false);
  });
});

// The staged receipt shape the provider hands back. The page reads the
// identity triple and the representation boundary and never the body bytes.
const META = Object.freeze({
  identity: Object.freeze({ studyUid: "2.25.1", seriesUid: "2.25.2", instanceUid: "2.25.3" } as { studyUid: string; seriesUid: string; instanceUid: string }),
  rawBodySha256: "a".repeat(64),
  sourceNonce: "b".repeat(32),
  generation: 1,
  byteLength: 8,
  representation: Object.freeze({ field: "wado-rs-instances", boundary: "f202-boundary" })
});

const FACTS = {
  kind: 0, columns: 4, rows: 1, frames: 1, sampleLen: 8,
  windowCenter: 40, windowWidth: 400, windowFn: 0, windowSource: 0, windowIndex: 0,
  invert: 0, icc: 0, iccKind: 0, content: 1n, series: 2n, parseCount: 1
};

// The lifecycle functions plus the painters showRemoteFrame and
// remoteRelease reach for, all extracted as the page's actual source.
const LIFECYCLE = ["remoteTestTrapArm", "remoteWaveformView", "remoteLayoutWaveform", "remoteSendWaveformResize", "remoteCanvasFault", "remoteWaveformRefusalCode", "remoteImageRefusalCode", "remoteWaveformInput", "remoteWaveformPoint", "remoteClearWaveformPoints", "remoteClearWaveformInput", "remoteQueueWaveform", "remoteWaveformResult", "remoteWaveformText", "remoteWaveformScale", "remoteWaveformWheel", "remoteWaveformReadout", "remoteWaveformDown", "remoteWaveformMove", "remoteWaveformUp","pixelDelta","remoteWaveformKeys", "remoteWaveformMetadata", "remoteWaveformRelay", "remoteWaveformRefused", "remoteSendWaveformView", "remoteOwns", "remoteLocalAction", "remotePrepareActivation", "remoteSyncViewportChrome", "remoteDeferred", "remoteNextRpcId", "remoteSyncActions",
  "remotePairEnsure", "remotePost", "remotePairWire", "remoteStillOwner", "remoteFailOwner", "remoteDisplay",
  "remoteParsePresets", "remoteCatalogue", "remoteSyncPresets", "remoteChoosePreset", "remoteNormalizeWindow", "remoteWindowCandidate", "chooseRow", "typingTarget", "oneToOneView", "togglePlay", "remoteStageReply", "remoteStageRender", "remoteRenderStageReply", "remoteSelectFrame", "remoteStepFrame", "remoteScheduleBatch", "remoteFrameCurrent", "remoteRecoverIntent", "remoteShowFrame", "remoteShowReply",
  "remoteDecodeRefusal", "remoteFactsRelay", "remoteVoiLutActive", "remoteRefuseVoiLut", "remoteWindowFromFacts", "requestWindowChoice", "remoteRequestWindow", "remoteIccNotice", "remoteIccKindName", "remoteInitialPresentation", "remoteReplayView", "remoteViewAction", "remoteViewReady",
  "remoteEndGesture", "remoteLostPointerCapture", "remoteVisibilityChanged", "remotePointerCurrent", "remotePointerPoint", "remoteZoomAt", "remotePointerDown", "remotePointerMove", "onPointerDown", "onPointerMove", "onPointerUp", "startPromptGesture", "movePromptGesture", "endPromptGesture", "beginSegGesture", "moveSegGesture", "endSegGesture", "hideSegCursor", "cancelSegGesture", "pointerMode", "setTool", "viewportAt", "pointReadout",
  "remoteNextChoice", "remoteQueueBatch", "remoteQueueMaskFlag", "remoteFlushBatch", "remoteSettle", "remoteSettleReply", "showRemoteFrame", "fitView", "resetView", "zoomCentre",
  // F-246. The selector's remote trial path and its refusal handling.
  "remoteChooseInterpolation",
  "remoteReleaseDecodeAt", "remoteReleaseDecode", "remoteReleaseRenderAt", "remoteReleaseRender",
  "remoteShutdownOwner", "remotePairPoisoned", "remotePairDisposeAll", "remoteDecodeReply",
  "remoteRenderReply", "remoteRelease", "remoteFetchInstance", "onWheel", "onKey", "viewerPickerTarget", "revealViewerControl",
  "assignText", "assignEdge", "paintOverlays", "presentationNotice", "paintScale", "paintEdges", "renderInk", "clearLine",
  // F-252. paintOverlays checks the deferred cursor entries beside the
  // paint, and onPointerMove schedules the cursor beside the readout.
  "cursorPendingPaint", "scheduleCursor", "clearCursor",
  "clearImageLines", "syncRefLayer", "hideLineNodes", "mprCell", "countLinkSources", "clearLinkCapSentence",
  "remotePresentationNotice",
  "chooseWindow", "remoteChooseWindow", "honourOwedDraw", "setLayout", "relayout"];

interface FakeNode {
  hidden: boolean;
  disabled: boolean;
  textContent: string;
  attrs: Record<string, string>;
  dataset: Record<string, string>;
  append(...nodes: unknown[]): void;
  prepend(...nodes: unknown[]): void;
  emit(name:string):void;
  remove():void;
  parentNode: FakeNode | null;
  value:string;
  checked:boolean;
  style: Record<string, string>;
  setAttribute(name: string, value: string): void;
  getAttribute(name: string): string | null;
  closest(selector: string): FakeNode | null;
  addEventListener(name: string, fn: () => void): void;
  replaceChildren(...nodes: unknown[]): void;
  children: unknown[];
  click(): void;
  classList: { toggle(name: string, force?: boolean): boolean; contains(name: string): boolean };
}

function fakeNode(): FakeNode {
  const events = new Map<string, () => void>();
  const classes = new Set<string>();
  const node: FakeNode = {
    hidden: true, disabled: false, textContent: "", attrs: {}, dataset: {}, style: {}, children: [], parentNode:null, value:"", checked:false,
    setAttribute(name, value) { node.attrs[name] = value; },
    getAttribute(name) { return node.attrs[name] ?? null; },
    closest() { return null; },
    addEventListener(name, fn) { events.set(name, fn); },
    click() { events.get("click")?.(); },
    emit(name) { events.get(name)?.(); },
    remove() { if (node.parentNode) node.parentNode.children = node.parentNode.children.filter(child => child !== node); node.parentNode = null; },
    classList: {
      toggle(name, force) { const on = force ?? !classes.has(name); if (on) classes.add(name); else classes.delete(name); return on; },
      contains(name) { return classes.has(name); },
    },
    replaceChildren(...nodes) { node.children = nodes; },
    append(...nodes) { for (const child of nodes) { if (child && typeof child === "object" && "parentNode" in child) { (child as FakeNode).remove(); (child as FakeNode).parentNode=node; } node.children.push(child); } },
    prepend(...nodes) { for (const child of [...nodes].reverse()) { if (child && typeof child === "object" && "parentNode" in child) { (child as FakeNode).remove(); (child as FakeNode).parentNode=node; } node.children.unshift(child); } }
  };
  return node;
}

function fakeCanvas() {
  let controls = 0;
  return {
    width: 0,
    height: 0,
    style: {} as Record<string, string>,
    getBoundingClientRect: () => ({left:0,top:0,width:400,height:300}),
    setPointerCapture: vi.fn(), releasePointerCapture: vi.fn(),
    controls: () => controls,
    transferControlToOffscreen() {
      controls += 1;
      if (controls > 1) throw new Error("transferControlToOffscreen runs once");
      return { width: 0, height: 0, kind: "offscreen" };
    }
  };
}

class FakePort {
  messages: unknown[] = [];
  transfers: unknown[][] = [];
  onmessage: ((event: { data: unknown }) => void) | null = null;
  onerror: (() => void) | null = null;
  closed = false;
  terminated = false;
  postMessage(data: unknown, transfer?: unknown[]) {
    this.messages.push(data);
    this.transfers.push(transfer ?? []);
  }
  close() { this.closed = true; }
  terminate() { this.terminated = true; }
  deliver(data: unknown) { this.onmessage?.({ data }); }
  kinds(): string[] {
    return this.messages.map((message) => (message as { kind?: string }).kind ?? "?");
  }
  first(kind: string): Record<string, unknown> | undefined {
    return this.messages.find((message) => (message as { kind?: string }).kind === kind) as Record<string, unknown> | undefined;
  }
}

class FakeChannel {
  port1 = new FakePort();
  port2 = new FakePort();
}

interface FakePair {
  spawn: number;
  decode: FakePort;
  render: FakePort;
  channel: FakeChannel;
  canvas: ReturnType<typeof fakeCanvas>;
  batch: { generation: number; intent: number; buffer: ArrayBuffer } | null;
  dead: boolean;
  showBusy: boolean;
  pending: Map<number, unknown>;
  odd: Map<number, unknown>;
}

interface PageDom {
  cell: { hidden: boolean; clientWidth: number; clientHeight: number; getBoundingClientRect(): { left: number; top: number; width: number; height: number } };
  remoteWrap: FakeNode;
  corners: Record<"tl" | "tr" | "bl" | "br", FakeNode>;
  edges: Record<"left" | "right" | "top" | "bottom", FakeNode>;
  scale: FakeNode;
  refs: { style: Record<string, string> };
  ink: { replaceChildren: ReturnType<typeof vi.fn> };
  canvas: unknown;
}

function domOf(vp: Record<string, unknown>): PageDom {
  return vp.dom as unknown as PageDom;
}

function fixtureViewport(overrides: Record<string, unknown> = {}) {
  const corners = { tl: fakeNode(), tr: fakeNode(), bl: fakeNode(), br: fakeNode() };
  corners.tl.hidden = false;
  corners.tl.textContent = "local";
  const dom = {
    cell: { hidden: false, clientWidth: 400, clientHeight: 300, getBoundingClientRect: () => ({ left: 0, top: 0, width: 400, height: 300, right: 400, bottom: 300 }) },
    remoteWrap: fakeNode(),
    canvas: fakeCanvas(),
    stage: fakeNode(),
    frame: fakeNode(),
    tiles: Object.assign(fakeNode(), { querySelector: () => null, querySelectorAll: () => [] }),
    fault: fakeNode(),
    scale: fakeNode(),
    corners,
    edges: { left: fakeNode(), right: fakeNode(), top: fakeNode(), bottom: fakeNode() },
    ink: { replaceChildren: vi.fn(), childElementCount: 0, setAttribute: vi.fn() },
    refs: { style: { display: "flex" } }
  };
  const vp: Record<string, unknown> = {
    cell: 0, loadToken: 1, viewIndex: 0, remoteDisplayed: false, tileMode: false,
    liveBusy: false, liveDirty: false, liveToken: 1,
    mainAbort: new AbortController(), prefetchAbort: new AbortController(), tileAbort: new AbortController(),
    dom, paintedImage: { file: {} },
    shownFacts: { calibrationColumn: 1 }, scale: 1, draftWindow: null, inkViewBox: "",
    ...overrides
  };
  return vp;
}

interface Harness {
  context: Record<string, unknown>;
  raf: (() => void)[];
  state: FakeNode;
  panel: FakeNode;
  actions: FakeNode;
  displayButton: FakeNode;
  localButton: FakeNode;
  call<T>(name: string, ...args: unknown[]): T;
  pair(): FakePair;
}

function page(names: string[], globals: Record<string, unknown> = {}): Harness {
  if (names.includes("remoteSyncActions")) {
    names = [...new Set([...names, "remoteRetryOwner", "syncRemoteSegmentationActions", "canChangeMprSeg", "mprSegState"])];
  }
  const raf: (() => void)[] = [];
  const elements = new Map<string, FakeNode>();
  const nodeFor = (id: string) => {
    let node = elements.get(id);
    if (!node) {
      node = fakeNode();
      elements.set(id, node);
    }
    return node;
  };
  const captures = new Set<number>();
  const document = {
    querySelector: () => null,
    getElementById: (id: string) => nodeFor(id),
    createElement: (tag: string) => (tag === "canvas" ? fakeCanvas() : fakeNode()),
    createElementNS: () => fakeNode(),
    createTextNode: (text:string) => text,
    visibilityState: "visible"
  };
  const context = createContext({ mixedScene: null, pointCorrelation: null, slideOwns: () => false, syncMixedCompare: () => {}, syncAxisControls: () => false,
    displayBinding: null,
    acquiredSeg: null, acquiredSegJob: null, acquiredSegControls: null, remoteConfig: null, slideView: null,
    promptArm: null, promptGesture: null, promptFlight: null, promptPreview: { hidden: true },
    segEditGesture: null, segEditJob: null, syncSegEditor: vi.fn(), retireSegFile: vi.fn(),
    Error, Number, Map, Set, Promise, Object, Array, String, Boolean, Math, JSON, BigInt, TextEncoder, performance: {now:()=>1000},
    AbortController,
    Worker: FakePort,
    MessageChannel: FakeChannel,
    requestAnimationFrame: (callback: () => void) => { raf.push(callback); return raf.length; },
    cancelAnimationFrame: () => {},
    window: { devicePixelRatio: 1 },
    activeProfile: "ocelli", tool: "scroll", modal: { hidden: true },
    shownViewports: () => context.viewports,
    document,
    scrubber: { value: "0", max: "0", disabled: true },
    counter: { textContent: "" },
    mag: { hidden: true, dataset: {}, getContext: vi.fn() },
    lastPointer: { clientX: 1, clientY: 1 },
    hideCross: vi.fn(),
    showCross: true,
    showMag: true,
    showCorners: true,
    showLetters: true,
    showReference: true,
    // F-247. The page's own default for the presentation mask flag, which
    // remoteStageRender reads (review pass 2, D1).
    showPresentationMask: true,
    viewports: [],
    draft: null, move: null, grip: null, drag: null, sculpt: null, sculptEnd: () => {},
    MAC_PLATFORM: false,
    wheelCell: null, wheelFrame: 0, wheelAcc: 0, wheelSign: 0, wheelIdle: 0, pendingDelta: 0,
    playing: false, selected: null, noteInput: fakeNode(),
    wrap: {
      setPointerCapture: vi.fn((id: number) => captures.add(id)),
      hasPointerCapture: (id: number) => captures.has(id),
      releasePointerCapture: vi.fn((id: number) => captures.delete(id))
    },
    noteKey: () => "synthetic-local",
    remoteWaveformInput: () => null, placeSignalControls: vi.fn(),
    syncFilter: vi.fn(), syncControls: vi.fn(), syncSignalControls: vi.fn(), commitLabels: vi.fn(), volumeSyncRayCost: vi.fn(),
    syncCineLine: vi.fn(),
    timingFileButton: fakeNode(),
    timingCustomButton: fakeNode(),
    activeCell: 0,
    notes: new Map(),
    seriesByKey: new Map(),
    fileSerials: new WeakMap(), nextFileSerial: 0,
    remoteProvider: null,
    remoteEpoch: 0,
    remoteStagedMeta: null,
    remoteStagedReading: null,
    remoteReadingSlots: { current: null, prior: null },
    remoteStudyPage: null,
    remoteBrowseOwner: null,
    remoteFetchOwner: null,
    remoteOwner: null,
    remoteDisplayBusy: false,
    remoteDisplayTarget: null,
    remoteNextSpawn: 0,
    remoteNextRpc: 2,
    remoteOwners: new Map(),
    remotePairs: new Map(),
    REMOTE_COMMITTED_CAP: 2,
    REMOTE_PAIR_CAP: 3,
    REMOTE_VIEWPORT: 1,
    activeViewport: () => (context.viewports as Record<string, unknown>[])[context.activeCell as number],
    syncStage: vi.fn(),
    layoutViewport: vi.fn(),
    showIndex: vi.fn(),
    currentImage: () => null,
    displayedImage: (vp: Record<string, unknown>) => (vp.paintedImage ?? null),
    syncToolButtons: vi.fn(),
    paintMarks: vi.fn(),
    paintSelection: vi.fn(),
    syncKey: vi.fn(),
    syncSeriesRows: vi.fn(),
    showSentence: vi.fn(),
    syncWindowList: vi.fn(),
    resetValue: vi.fn(),
    paintValue: vi.fn(),
    requestValue: vi.fn(),
    leavePointerFor: vi.fn(),
    checks: { sheet: null },
    checksShown: vi.fn(), checksRemoteTarget: vi.fn(), checksRemoteReleased: vi.fn(),
    checksRemoteActivity: vi.fn(),
    checksClose: vi.fn(), CHECKS_REMOTE_UNAVAILABLE: "staged image unavailable",
    paintPrefsNote: vi.fn(),
    noteChanged: vi.fn(),
    probeActive: vi.fn(),
    stopPlay: vi.fn(),
    cancelDraft: vi.fn(),
    clearAllLines: vi.fn(),
    scheduleLink: vi.fn(),
    volumeFusionSourceLeaving: vi.fn(),
    releaseVideoCell: vi.fn(),
    closeFolderVideo: vi.fn(),
    copyZoom: vi.fn(),
    // F-248. The histogram panel the remote paths invalidate.
    histogram: { generation: 0, timer: 0, issued: null, committed: null, counts: null, span: null },
    histogramRefuseRemote: vi.fn(), scheduleHistogram: vi.fn(),
    // F-249. The Headers sheet's remote branch and the badge the remote paths resync.
    remoteHeaders: null, remoteHeadersSheet: null, remoteHeadersSettle: vi.fn(), remoteHeadersRelease: vi.fn(), remoteHeadersReply: vi.fn(), syncChecksBadge: vi.fn(),
    ...globals
  });
  const owners = context.remoteOwners as Map<unknown, unknown>;
  const pairs = context.remotePairs as Map<number, FakePair & { owner?: unknown }>;
  const selectedCell = () => (context.viewports as unknown[])[context.activeCell as number];
  const oldOwner = context.remoteOwner as { vp?: unknown; spawn?: number } | null;
  if (oldOwner) owners.set(oldOwner.vp ?? selectedCell(), oldOwner);
  // Existing single-source cases observe their candidate before first paint
  // and their committed owner afterwards. Both values come from page state.
  Object.defineProperty(context, "remoteOwner", {
    get() {
      const attempt = context.remoteDisplayTarget as { owner?: { cancelled?: boolean } } | null;
      if (attempt?.owner && !attempt.owner.cancelled) return attempt.owner;
      return owners.get(selectedCell()) ?? owners.values().next().value ?? null;
    },
    set(owner: { vp?: unknown; spawn?: number } | null) {
      if (!owner) {
        owners.delete(selectedCell());
        return;
      }
      owners.set(owner.vp ?? selectedCell(), owner);
      const pair = typeof owner.spawn === "number" ? pairs.get(owner.spawn) : null;
      if (pair) pair.owner = owner;
    },
  });
  const scaleSizes = parsed.statements.find(node => ts.isVariableStatement(node)
    && node.declarationList.declarations.some(d => ts.isIdentifier(d.name) && d.name.text === "SCALE_SIZES"));
  if (!scaleSizes) throw new Error("missing actual page SCALE_SIZES");
  runInContext(scaleSizes.getText(parsed), context);
  for (const node of parsed.statements) {
    if (ts.isVariableStatement(node) && node.declarationList.declarations.some(d => ts.isIdentifier(d.name)
      && ["DRAW", "NAV", "TOOLS", "PROFILES", "remoteMaskPending", "studySources", "studyOverlayTools",
        // F-252. The cursor's own state, the pending entries and the two
        // follow-refusal words the painters read.
        "cursorPending", "cursorState", "cursorFrame",
        "CURSOR_OBLIQUE_WORDS", "CURSOR_EDGE_WORDS"].includes(d.name.text))) runInContext(node.getText(parsed), context);
  }
  for (const name of new Set(["remoteSyncPresets", "remoteCatalogue", "remoteOwns", "remoteOwnerAt", "remoteReadingActive", "remoteReadingPeer", "remoteReadingConflict", "remotePendingAt", "remoteState", "remoteError", "remoteClearBrowse",
    "remoteCancelDisplay", "remoteRestoreCell", "remoteReleaseCell", "volumeLeaveRemotePeers", "blankViewport", "fileSerial", "drawable", "autoWords", "iccWarning", "turnedOrFlipped",
    "syncStudySources", "paintRemoteStudyLayer",
    // F-246. The selector state paintOverlays and the lifecycle resync.
    "updateInterpControl", "setViewerSelect", "syncVolumeBar", "mprCell", "timingButtonTarget", ...names])) {
    const text = functions.get(name);
    if (!text) throw new Error("missing actual page function " + name);
    runInContext(text, context);
  }
  // Register only these actual production toolbar statements, not test
  // reimplementations of their routing or click callbacks.
  for (const statement of parsed.statements) {
    const text = statement.getText(parsed);
    if (text === 'playButton.addEventListener("click", togglePlay);' && context.togglePlay) { context.playButton = nodeFor("play"); runInContext(text, context); }
    if (text.startsWith("for (const name of TOOLS)")) runInContext(text, context);
    if (/^document\.getElementById\("(?:reset|fit|rotate|flip-h|flip-v|source-dicomweb|remote-local|invert|one-to-one|toggle-overlays)"\)\.addEventListener\("click",/.test(text)) runInContext(text, context);
  }
  return {
    context: context as Record<string, unknown>,
    raf,
    state: nodeFor("remote-state"),
    panel: nodeFor("remote"),
    actions: nodeFor("remote-actions"),
    displayButton: nodeFor("remote-display"),
    localButton: nodeFor("remote-local"),
    call<T>(name: string, ...args: unknown[]): T {
      const fn = runInContext(name, context) as (...values: unknown[]) => T;
      return fn(...args);
    },
    pair() {
      const owner = context.remoteOwner as { spawn: number } | null;
      const pairs = context.remotePairs as Map<number, FakePair>;
      const pair = owner ? pairs.get(owner.spawn) : Array.from(pairs.values()).at(-1);
      if (!pair) throw new Error("no live remote pair");
      return pair;
    }
  };
}

function fullHarness(globals: Record<string, unknown> = {}) {
  const vp = fixtureViewport();
  const provider = {
    takes: 0,
    cancelled: 0,
    released: 0,
    readStagedInfo: vi.fn(() => META),
    takeStagedInstance: vi.fn(() => {
      provider.takes += 1;
      return { body: new ArrayBuffer(8), metadata: META };
    }),
    cancelPending: vi.fn(() => { provider.cancelled += 1; }),
    releaseStaged: vi.fn(() => { provider.released += 1; })
  };
  let resolveCore: (core: unknown) => void = () => {};
  const h = page(LIFECYCLE, {
    viewports: [vp],
    remoteProvider: provider,
    remoteStagedMeta: META,
    loadLibrary: () => new Promise((resolve) => { resolveCore = resolve; }),
    ...globals
  });
  return { h, vp, provider, resolve: () => resolveCore({ packCommands }) };
}

/** Flush the real Scroll batch and acknowledge its admitted source/intent. */
function selectBeforeShow(h: Harness, pair: FakePair) {
  for (const callback of h.raf.splice(0)) callback();
  const selection = pair.render.messages.at(-1) as Record<string, unknown>;
  expect(selection.kind).toBe("commands");
  expect(selection).not.toHaveProperty("frame");
  pair.render.deliver({ kind: "status", id: selection.id, ok: true,
    generation: selection.generation, intent: selection.intent });
}

/** Drives the real controller to a current cold miss, before facts arrive. */
async function decoding(overrides: Record<string, unknown> = {}) {
  const built = fullHarness(overrides);
  const { h, vp, provider } = built;
  const work = h.call<Promise<boolean>>("remoteDisplay");
  built.resolve();
  await vi.waitFor(() => { if (!h.context.remoteOwner) throw new Error("no owner yet"); });
  const pair = h.pair();
  const stageId = (pair.decode.messages[0] as { id: number }).id;
  pair.decode.deliver({ kind: "status", id: stageId, ok: true, staged: true, sourceKind: 0, presets: overrides.fixturePresets ?? [], poisoned: false, generation: 3, frames: (overrides.fixtureFrames as number | undefined) ?? 1 });
  await vi.waitFor(() => expect(pair.render.messages.length).toBe(1));
  const stageRenderId = (pair.render.messages[0] as { id: number }).id;
  pair.render.deliver({ kind: "status", id: stageRenderId, ok: true, bound: true, staged: true, poisoned: false, generation: 7, intent: 1, dropped: 0 });
  selectBeforeShow(h, pair);
  await vi.waitFor(() => expect(pair.render.messages.length).toBe(3));
  const showId = (pair.render.messages[2] as { id: number }).id;
  pair.render.deliver({ kind: "status", id: showId, ok: true, resident: false, frame: 0, intent: 5, generation: 7, dropped: 0 });
  await vi.waitFor(() => expect(pair.decode.messages.length).toBe(2));
  expect(pair.decode.messages[1]).toEqual({ kind: "decode", id: 11, generation: 3, frame: 0,
    study: "2.25.1", series: "2.25.2", instance: "2.25.3" });
  const oddId = (pair.decode.messages[1] as { id: number }).id;
  expect(oddId).toBe(11);
  return { h, vp, provider, pair, showId, oddId, work };
}

/** Drives one display to the published frame 0. */
async function published(overrides: Record<string, unknown> = {}) {
  const { h, vp, provider, pair, showId, oddId, work } = await decoding(overrides);
  pair.render.deliver({ kind: "facts", id: showId, frame: 0, facts: { ...FACTS, ...(overrides.fixtureFacts as object | undefined), frames: (overrides.fixtureFrames as number | undefined) ?? 1 }, intent: 5, generation: 7, via: "decode" });
  // Presentation is queued until RAF. The commands must be posted BEFORE
  // settle, otherwise the worker can publish the old fit/window.
  expect(pair.render.kinds()).toEqual(["stage", "commands", "show"]);
  for (const callback of h.raf.splice(0)) callback();
  expect(pair.render.kinds()).toEqual(["stage", "commands", "show", "commands"]);
  const expected = { ...FACTS, ...(overrides.fixtureFacts as Partial<typeof FACTS> | undefined) };
  // F-300. A VOI LUT item's record (window source 5) carries no window,
  // so like a colour record its owner holds none.
  expect((h.context.remoteOwner as Record<string, unknown>).remoteWindow).toEqual(expected.kind !== 0 || expected.windowSource === 5 ? null
    : { center: expected.windowCenter, width: expected.windowWidth, fn: ["linear", "linear_exact", "sigmoid"][expected.windowFn] });
  acknowledgePresentation({ pair });
  expect(pair.render.kinds()).toEqual(["stage", "commands", "show", "commands", "settle"]);
  const settleId = pair.render.first("settle")!.id as number;
  pair.render.deliver({ kind: "status", id: settleId, ok: true, published: 0, intent: 5, generation: 7, dropped: 0 });
  expect(await work).toBe(true);
  expect(vp.remoteDisplayed).toBe(true);
  return { h, vp, provider, pair, showId, settleId, oddId };
}

describe("independent remote reading cells", () => {
  it("refuses a remote Prior for the painted local Current study before taking its staged body", async () => {
    const current = fixtureViewport({ paintedImage: { info: { studyUid: META.identity.studyUid } } });
    const prior = fixtureViewport({ cell: 1 });
    domOf(current).cell.hidden = false;
    const { h, provider } = fullHarness({ viewports: [current, prior], remoteReadingSlots: { current, prior } });

    expect(await h.call<Promise<boolean>>("remoteDisplay", prior, "prior")).toBe(false);
    expect(h.state.textContent).toBe("That study is already selected in another reading cell.");
    expect(provider.takeStagedInstance).not.toHaveBeenCalled();
    expect(h.context.remoteStagedMeta).toBe(META);
    expect(current.paintedImage).toEqual({ info: { studyUid: META.identity.studyUid } });
  });

  it("reserves an admitted local Current whose next draw has not settled", async () => {
    const current = fixtureViewport({ paintedImage: { info: { studyUid: "2.25.257" } } });
    const prior = fixtureViewport({ cell: 1 });
    domOf(current).cell.hidden = false;
    const { h, provider } = fullHarness({ viewports: [current, prior], remoteReadingSlots: { current, prior },
      currentImage: (vp: unknown) => vp === current ? { info: META.identity } : null });

    expect(await h.call<Promise<boolean>>("remoteDisplay", prior, "prior")).toBe(false);
    expect(h.state.textContent).toBe("That study is already selected in another reading cell.");
    expect(provider.takeStagedInstance).not.toHaveBeenCalled();
    expect(current.paintedImage).toEqual({ info: { studyUid: "2.25.257" } });
  });

  it.each(["committed", "starting"])("holds the local Current against a %s remote Prior of the proposed study", (phase) => {
    const current = fixtureViewport({ seriesKey: "held", paintedImage: { info: { studyUid: "2.25.257" } } });
    const prior = fixtureViewport({ cell: 1 });
    domOf(prior).cell.hidden = false;
    const retireFusion = vi.fn();
    const h = page(["loadSeries"], {
      viewports: [current, prior], remoteReadingSlots: { current, prior },
      remoteOwners: new Map(phase === "committed" ? [[prior, { identity: META.identity }]] : []),
      remoteDisplayTarget: phase === "starting" ? { vp: prior, role: "prior", studyUid: META.identity.studyUid } : null,
      seriesByKey: new Map([["proposed", { images: [{ info: META.identity }] }]]), positions: new Map(),
      volumeFusionSourceLeaving: retireFusion,
    });

    h.call("loadSeries", current, "proposed");
    expect(h.state.textContent).toBe("That study is already selected in another reading cell.");
    expect(current.seriesKey).toBe("held");
    expect(current.paintedImage).toEqual({ info: { studyUid: "2.25.257" } });
    expect(retireFusion).not.toHaveBeenCalled();
  });

  it("retires a Prior admission without releasing Current or accepting the late stage", async () => {
    const current = await published();
    const currentOwner = current.h.call("remoteOwnerAt", current.vp);
    const prior = fixtureViewport({ cell: 1 });
    (current.h.context.viewports as unknown[]).push(prior);
    current.h.context.remoteStagedMeta = {
      ...META,
      identity: { studyUid: "2.25.10", seriesUid: "2.25.11", instanceUid: "2.25.12" },
    };
    current.h.context.loadLibrary = async () => ({ packCommands });
    const pending = current.h.call<Promise<boolean>>("remoteDisplay", prior, "prior");
    await vi.waitFor(() => expect((current.h.context.remoteDisplayTarget as { owner?: unknown })?.owner).toBeTruthy());
    const staged = current.h.pair();
    const stage = staged.decode.first("stage")!;
    expect(staged).not.toBe(current.pair);
    expect(current.h.call("remoteOwnerAt", prior)).toBeNull();

    const third = fixtureViewport({ cell: 2 });
    (current.h.context.viewports as unknown[]).push(third);
    current.h.context.activeCell = third.cell;
    current.h.call("remoteSyncActions");
    expect(current.h.localButton.hidden).toBe(true);
    current.h.localButton.click();
    expect(current.h.context.remoteDisplayTarget).toBeTruthy();
    expect(current.h.call("remoteOwnerAt", current.vp)).toBe(currentOwner);

    current.h.context.activeCell = prior.cell;
    current.h.call("remoteSyncActions");
    expect(current.h.localButton.hidden).toBe(false);
    current.h.localButton.click();
    expect(await pending).toBe(false);
    staged.decode.deliver({ kind: "status", id: stage.id, ok: true, staged: true, sourceKind: 0,
      poisoned: false, generation: 8, frames: 1, presets: [] });

    expect(current.h.call("remoteOwnerAt", current.vp)).toBe(currentOwner);
    expect(current.h.call("remoteOwnerAt", prior)).toBeNull();
    expect(current.vp.remoteDisplayed).toBe(true);
    expect(prior.remoteDisplayed).toBe(false);
    expect(current.pair.decode.kinds()).not.toContain("release");
    expect(current.provider.cancelled).toBe(0);
  });

  it("retires a pending Prior fetch when its cell closes through layout", async () => {
    const current = await published();
    const before = current.h.call("remoteOwnerAt", current.vp);
    const prior = fixtureViewport({ cell: 1 });
    const cells = [current.vp, prior];
    let returnBody!: (body: unknown) => void;
    const fetchSelectedInstance = vi.fn(() => new Promise(resolve => { returnBody = resolve; }));
    Object.assign(current.provider, { fetchSelectedInstance });
    Object.assign(current.h.context, {
      viewports: cells,
      shownViewports: () => cells.filter(cell => !domOf(cell).cell.hidden),
      MAX_SIDE: 3,
      clamp: (value: number, lower: number, upper: number) => Math.min(Math.max(value, lower), upper),
      layout: { columns: 2, rows: 1 },
      wrap: { style: { setProperty: vi.fn() }, classList: { toggle: vi.fn() } },
      ensureViewport: vi.fn(), leavePointer: vi.fn(), fillCells: vi.fn(), relayout: vi.fn(),
      syncActiveOutline: vi.fn(), markPicker: vi.fn(),
    });
    const reading = { role: "prior", vp: prior };
    const validated = { ...META, identity: { studyUid: "2.25.12", seriesUid: "2.25.13", instanceUid: "2.25.14" } };
    const inflight = current.h.call<Promise<void>>("remoteFetchInstance", "2.25.12", "2.25.13", "2.25.14", reading);
    expect(fetchSelectedInstance).toHaveBeenCalledOnce();

    current.h.call("setLayout", 1, 1);
    expect(domOf(prior).cell.hidden).toBe(true);
    expect(current.h.context.remoteFetchOwner).toBeNull();
    current.h.call("setLayout", 2, 1, null, true);
    expect(domOf(prior).cell.hidden).toBe(false);
    returnBody(validated);
    await inflight;

    expect(current.provider.takeStagedInstance).toHaveBeenLastCalledWith(validated);
    expect(current.h.context.remoteStagedMeta).toBeNull();
    expect(current.h.context.remoteStagedReading).toBeNull();
    expect(current.h.state.textContent).not.toContain("fetched and validated");
    expect(current.provider.cancelled).toBe(0);
    expect(current.h.call("remoteOwnerAt", current.vp)).toBe(before);
    expect(current.vp.remoteDisplayed).toBe(true);
    expect(prior.remoteDisplayed).toBe(false);
  });
});

describe("the one-shot test arming flags", () => {
  it("arms once, then disarms every later stage, and stays absent on an unarmed page", () => {
    const armed = page(["remoteTestTrapArm"], {
      window: { devicePixelRatio: 1,
        __ocelliTestArming: true, __ocelliTestFlags: ["ocelli-test-trap-decode", "ocelli-test-trap-render"] },
    });
    expect(armed.call("remoteTestTrapArm", "ocelli-test-trap-decode")).toBe(true);
    // The flag is consumed: the next stage of the same page disarms.
    expect(armed.call("remoteTestTrapArm", "ocelli-test-trap-decode")).toBe(false);
    expect(armed.call("remoteTestTrapArm", "ocelli-test-trap-render")).toBe(true);
    expect(armed.call("remoteTestTrapArm", "ocelli-test-trap-render")).toBe(false);
    expect(armed.call("remoteTestTrapArm", "ocelli-test-trap-render")).toBe(false);
    // A name the query never carried disarms without consuming anything.
    expect(armed.call("remoteTestTrapArm", "ocelli-test-probe-adapter")).toBe(false);
    const unarmed = page(["remoteTestTrapArm"], { window: { devicePixelRatio: 1 } });
    expect(unarmed.call("remoteTestTrapArm", "ocelli-test-trap-decode")).toBeUndefined();
  });
});

describe("the normal remote page lifecycle's staging and ownership", () => {
  it("takes the staged body exactly once and stages it with one port per spawn", async () => {
    const built = fullHarness();
    const work = built.h.call<Promise<boolean>>("remoteDisplay");
    built.resolve();
    await vi.waitFor(() => { if (!built.h.context.remoteOwner) throw new Error("no owner yet"); });
    expect(built.provider.takes).toBe(1);
    expect(built.h.state.textContent).toBe("Staging the remote instance.");
    const pair = built.h.pair();
    const stage = pair.decode.messages[0] as Record<string, unknown>;
    expect(stage.kind).toBe("stage");
    expect(stage.boundary).toBe("f202-boundary");
    expect(stage.study).toBe("2.25.1");
    expect(stage.series).toBe("2.25.2");
    expect(stage.instance).toBe("2.25.3");
    expect(stage.port).toBe(pair.channel.port1);
    expect(pair.decode.transfers[0]).toHaveLength(2);
    expect(pair.decode.transfers[0]?.[0]).toBe(stage.body);
    expect((stage.id as number) % 2).toBe(0);
    void work;
  });

  it("binds one canvas and one render port on the first stage and neither on a reused pair", async () => {
    const first = await published();
    expect(first.pair.canvas.controls()).toBe(1);
    const renderStage = first.pair.render.messages[0] as Record<string, unknown>;
    expect(renderStage.canvas).toBeDefined();
    expect(renderStage.port).toBe(first.pair.channel.port2);
    expect(first.pair.render.transfers[0]).toHaveLength(2);
    // Show local keeps the workers, ports and canvas reusable.
    first.h.call("remoteRelease");
    expect(first.pair.decode.terminated).toBe(false);
    expect(first.pair.render.terminated).toBe(false);
    // A second display reuses the same pair and the same canvas control, and
    // its activating stage carries no canvas and no port.
    // Reuse the page context as well as its workers. Their message handlers
    // belong to this page, so moving them to another VM is not a real reuse.
    first.h.context.remoteStagedMeta = META;
    first.h.context.loadLibrary = async () => ({ packCommands });
    const work = first.h.call<Promise<boolean>>("remoteDisplay");
    await vi.waitFor(() => { if (!first.h.context.remoteOwner) throw new Error("no owner yet"); });
    const pair = first.h.pair();
    expect(pair).toBe(first.pair);
    expect(pair.canvas.controls()).toBe(1);
    const stage = pair.decode.messages[pair.decode.messages.length - 1] as Record<string, unknown>;
    expect(stage.kind).toBe("stage");
    expect(stage.port).toBeUndefined();
    expect(pair.decode.transfers[pair.decode.transfers.length - 1]).toHaveLength(1);
    pair.decode.deliver({ kind: "status", id: stage.id, ok: true, staged: true, sourceKind: 0, presets: [], frames: 1, poisoned: false, generation: 4 });
    await vi.waitFor(() => expect(pair.render.kinds().filter((kind) => kind === "stage")).toHaveLength(2));
    const reuse = pair.render.messages[pair.render.messages.length - 1] as Record<string, unknown>;
    expect(reuse.canvas).toBeUndefined();
    expect(reuse.port).toBeUndefined();
    expect(reuse.decode).toBe(4);
    expect(pair.render.transfers[pair.render.transfers.length - 1]).toHaveLength(0);
    void work;
  });

  it("runs one display at a time and fails closed on a stale receipt", async () => {
    const started = fullHarness();
    const first = started.h.call<Promise<boolean>>("remoteDisplay");
    started.resolve();
    await vi.waitFor(() => { if (!started.h.context.remoteOwner) throw new Error("no owner yet"); });
    expect(started.provider.takes).toBe(1);
    const busy = await started.h.call<Promise<boolean>>("remoteDisplay");
    expect(busy).toBe(false);
    expect(started.provider.takes).toBe(1);
    // The release settles the entry's own result at once.
    started.h.call("remoteRelease");
    expect(await first).toBe(false);
    // A second display with the stale receipt fails closed instead of
    // refetching.
    const again = fullHarness({ remoteStagedMeta: META });
    again.h.context.remoteProvider = { readStagedInfo: () => null, takeStagedInstance: () => null };
    expect(await again.h.call<Promise<boolean>>("remoteDisplay")).toBe(false);
    expect(again.h.state.textContent).toBe("The staged remote instance is no longer held. Fetch the instance again.");
  });

  it("refuses a second display while an owner holds the pair", async () => {
    // F-249 lead amendment after review pass 2, N3: one pair serves one
    // remote cell, so Display refuses while an owner exists, whatever the
    // button's state.
    const { h, provider } = await published();
    const owner = h.context.remoteOwner;
    const takes = provider.takes;
    h.context.remoteStagedMeta = META;
    expect(await h.call<Promise<boolean>>("remoteDisplay")).toBe(false);
    expect(h.context.remoteOwner).toBe(owner);
    expect(provider.takes).toBe(takes);
    expect(h.state.textContent).toBe("Show local before displaying another remote instance.");
  });

  it("carries deliberately unequal decode and render generations and never compares them", async () => {
    const run = await published();
    for (const callback of run.h.raf.splice(0)) callback();
    const commands = run.pair.render.messages.filter(message => (message as { kind: string }).kind === "commands").at(-1) as Record<string, unknown>;
    expect(commands).toBeDefined();
    expect(commands!.generation).toBe(7);
    expect(commands!.intent).toBe(5);
    run.h.call("remoteRelease");
    const decodeRelease = run.pair.decode.first("release");
    const renderRelease = run.pair.render.first("release");
    expect(decodeRelease!.generation).toBe(3);
    expect(renderRelease!.generation).toBe(7);
  });

  it("keeps the odd decode namespace disjoint from the even RPC allocator", async () => {
    const run = await published();
    expect(run.oddId).toBe(2 * 5 + 1);
    expect((run.pair.decode.messages[0] as { id: number }).id % 2).toBe(0);
    expect(run.pair.pending.has(run.oddId)).toBe(false);
  });
});

describe("the initial frame0 presentation", () => {
  it("maps the record's windowFn onto the landed command vocabulary and refuses an unusable pair", () => {
    const h = page(["remoteWindowFromFacts"]);
    expect(h.call("remoteWindowFromFacts", { windowCenter: 40, windowWidth: 400, windowFn: 0 })).toEqual({ center: 40, width: 400, fn: "linear" });
    expect(h.call("remoteWindowFromFacts", { windowCenter: 40, windowWidth: 400, windowFn: 1 })).toEqual({ center: 40, width: 400, fn: "linear_exact" });
    expect(h.call("remoteWindowFromFacts", { windowCenter: 40, windowWidth: 400, windowFn: 2 })).toEqual({ center: 40, width: 400, fn: "sigmoid" });
    expect(h.call("remoteWindowFromFacts", { windowCenter: 40, windowWidth: 0, windowFn: 0 })).toBeNull();
    expect(h.call("remoteWindowFromFacts", { windowCenter: NaN, windowWidth: 400, windowFn: 0 })).toBeNull();
  });

  it("packs the record's fit, window and invert for viewport 1 and commits the choice at dispatch", async () => {
    const run = await published();
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    expect(owner.remoteWindow).toEqual({ center: 40, width: 400, fn: "linear" });
    for (const callback of run.h.raf.splice(0)) callback();
    const commands = run.pair.render.messages.filter(message => (message as { kind: string }).kind === "commands").at(-1) as Record<string, unknown>;
    expect(commands).toBeDefined();
    expect(commands!.generation).toBe(7);
    expect(commands!.intent).toBe(5);
    const buffer = new Uint8Array(commands!.buffer as ArrayBuffer);
    expect(buffer.length).toBeGreaterThan(4);
    // Complete replay preserves the literal record and native canvas geometry.
    expect(buffer).toEqual(replayGold());
  });

  it("orders the initial relay before the settle and the packed batch in one animation frame", async () => {
    const run = await published();
    expect(run.pair.render.kinds()).toEqual(["stage", "commands", "show", "commands", "settle"]);
    for (const callback of run.h.raf.splice(0)) callback();
    expect(run.pair.render.kinds()).toEqual(["stage", "commands", "show", "commands", "settle"]);
  });

  it("ignores direct decoder facts and a stale relay for the settled frame", async () => {
    const run = await published();
    const before = run.pair.render.messages.length;
    run.pair.decode.deliver({ kind: "facts", id: run.showId, frame: 0, facts: FACTS, generation: 3 });
    run.pair.render.deliver({ kind: "facts", id: 9999, frame: 0, facts: FACTS, intent: 5, generation: 7, via: "decode" });
    expect(run.pair.render.messages.length).toBe(before);
    expect(run.h.state.textContent).toContain("Showing the remote frame");
  });

  it("accepts a current low-id relay and drops a stale high-id one before any settle", async () => {
    const built = fullHarness();
    const work = built.h.call<Promise<boolean>>("remoteDisplay");
    built.resolve();
    await vi.waitFor(() => { if (!built.h.context.remoteOwner) throw new Error("no owner yet"); });
    const pair = built.h.pair();
    const stageId = (pair.decode.messages[0] as { id: number }).id;
    pair.decode.deliver({ kind: "status", id: stageId, ok: true, staged: true, sourceKind: 0, presets: [], frames: 1, poisoned: false, generation: 3 });
    await vi.waitFor(() => expect(pair.render.messages.length).toBe(1));
    const renderStageId = (pair.render.messages[0] as { id: number }).id;
    pair.render.deliver({ kind: "status", id: renderStageId, ok: true, bound: true, staged: true, poisoned: false, generation: 7, intent: 1, dropped: 0 });
    selectBeforeShow(built.h, pair);
    await vi.waitFor(() => expect(pair.render.messages.length).toBe(3));
    const showId = (pair.render.messages[2] as { id: number }).id;
    pair.render.deliver({ kind: "facts", id: Number.MAX_SAFE_INTEGER - 1, frame: 0, facts: FACTS, intent: 5, generation: 7, via: "decode" });
    expect(pair.render.messages.length).toBe(3);
    pair.render.deliver({ kind: "facts", id: showId, frame: 0, facts: FACTS, intent: 5, generation: 7, via: "resident" });
    expect(pair.render.messages.length).toBe(3);
    for (const callback of built.h.raf.splice(0)) callback();
    acknowledgePresentation({ pair });
    expect(pair.render.kinds()).toEqual(["stage", "commands", "show", "commands", "settle"]);
    built.h.call("remoteRelease");
    expect(await work).toBe(false);
  });
});

describe("release, cancellation and poisoned workers", () => {
  it("retains the stage RPC's finalizer across a UI cancellation and releases the acquired generation", async () => {
    const built = fullHarness();
    const work = built.h.call<Promise<boolean>>("remoteDisplay");
    built.resolve();
    await vi.waitFor(() => { if (!built.h.context.remoteOwner) throw new Error("no owner yet"); });
    const pair = built.h.pair();
    const stageId = (pair.decode.messages[0] as { id: number }).id;
    // The UI cancels while the decode stage is in flight.
    built.h.call("remoteRelease");
    expect(built.h.state.textContent).toBe("The DICOMweb panel is idle.");
    // The stage still completes. Its finalizer runs, ownership fails, and
    // the acquired generation 5 is released exactly, so a newer source
    // could never be dropped by it.
    pair.decode.deliver({ kind: "status", id: stageId, ok: true, staged: true, sourceKind: 0, presets: [], frames: 1, poisoned: false, generation: 5 });
    await vi.waitFor(() => expect(pair.decode.kinds()).toContain("release"));
    expect(pair.decode.first("release")!.generation).toBe(5);
    // No renderer generation was acquired, so it must not be released.
    expect(pair.render.messages).toHaveLength(0);
    expect(pair.decode.terminated).toBe(false);
    expect(pair.render.terminated).toBe(false);
    expect(await work).toBe(false);
  });

  it.each(["waveform-calibration", "waveform-frequency"])("names the native waveform stage refusal %s without keeping its staged body", async code => {
    const built = fullHarness();
    const work = built.h.call<Promise<boolean>>("remoteDisplay");
    built.resolve();
    await vi.waitFor(() => { if (!built.h.context.remoteOwner) throw new Error("no owner yet"); });
    const pair = built.h.pair();
    const stageId = (pair.decode.messages[0] as { id: number }).id;
    pair.decode.deliver({ kind: "status", id: stageId, ok: false, code });
    await vi.waitFor(() => expect(pair.decode.kinds()).toContain("release"));
    expect(pair.decode.first("release")!.generation).toBe(0);
    expect(built.h.state.textContent).toBe("The remote instance could not be staged. " + code + ".");
    expect(await work).toBe(false);
  });

  it("does not present an unknown waveform-like stage code as a recognized refusal", async () => {
    const built = fullHarness();
    const work = built.h.call<Promise<boolean>>("remoteDisplay");
    built.resolve();
    await vi.waitFor(() => { if (!built.h.context.remoteOwner) throw new Error("no owner yet"); });
    const pair = built.h.pair();
    const stageId = (pair.decode.messages[0] as { id: number }).id;
    pair.decode.deliver({ kind: "status", id: stageId, ok: false, code: "waveform-unknown" });
    expect(built.h.state.textContent).toBe("The remote instance could not be staged.");
    expect(await work).toBe(false);
  });

  it("sends the failed-stage cleanup at the pair's last successful decode generation", async () => {
    const built = fullHarness();
    const work = built.h.call<Promise<boolean>>("remoteDisplay");
    built.resolve();
    await vi.waitFor(() => { if (!built.h.context.remoteOwner) throw new Error("no owner yet"); });
    const pair = built.h.pair();
    const stageId = (pair.decode.messages[0] as { id: number }).id;
    pair.decode.deliver({ kind: "status", id: stageId, ok: false, code: "wrong-uid" });
    await vi.waitFor(() => expect(pair.decode.kinds()).toContain("release"));
    expect(pair.decode.first("release")!.generation).toBe(0);
    expect(built.h.state.textContent).toContain("could not be staged");
    expect(await work).toBe(false);
  });

  it("routes a direct decode refusal only through a still-current odd mapping", async () => {
    const run = await published();
    run.pair.decode.deliver({ kind: "status", id: 13, ok: false, code: "frame" });
    expect(run.h.state.textContent).toContain("Showing the remote frame");
    run.h.call("remoteRelease");
    const before = run.h.state.textContent;
    run.pair.decode.deliver({ kind: "status", id: run.oddId, ok: false, code: "wrong-uid" });
    expect(run.h.state.textContent).toBe(before);
    expect(before).toBe("The DICOMweb panel is idle.");
  });

  it("drops a facts relay and a settle reply whose cohort a release retired", async () => {
    const built = fullHarness();
    const work = built.h.call<Promise<boolean>>("remoteDisplay");
    built.resolve();
    await vi.waitFor(() => { if (!built.h.context.remoteOwner) throw new Error("no owner yet"); });
    const pair = built.h.pair();
    const stageId = (pair.decode.messages[0] as { id: number }).id;
    pair.decode.deliver({ kind: "status", id: stageId, ok: true, staged: true, sourceKind: 0, presets: [], frames: 1, poisoned: false, generation: 3 });
    await vi.waitFor(() => expect(pair.render.messages.length).toBe(1));
    const renderStageId = (pair.render.messages[0] as { id: number }).id;
    pair.render.deliver({ kind: "status", id: renderStageId, ok: true, bound: true, staged: true, poisoned: false, generation: 7, intent: 1, dropped: 0 });
    selectBeforeShow(built.h, pair);
    await vi.waitFor(() => expect(pair.render.messages.length).toBe(3));
    const showId = (pair.render.messages[2] as { id: number }).id;
    built.h.call("remoteRelease");
    pair.render.deliver({ kind: "facts", id: showId, frame: 0, facts: FACTS, intent: 5, generation: 7, via: "decode" });
    const settleId = (pair.render.messages.at(-1) as { id: number }).id;
    pair.render.deliver({ kind: "status", id: settleId, ok: true, published: 0, intent: 5, generation: 7, dropped: 0 });
    expect(built.h.state.textContent).toBe("The DICOMweb panel is idle.");
    expect(await work).toBe(false);
  });

  it("sends no release export to a poisoned pair and reports the rebuild sentence", async () => {
    const run = await published();
    const decodeCount = run.pair.decode.messages.length;
    const renderCount = run.pair.render.messages.length;
    run.pair.decode.deliver({ kind: "trap", code: 101 });
    expect(run.pair.dead).toBe(true);
    expect(run.h.state.textContent).toContain("The remote workers failed");
    run.h.call("remoteRelease");
    expect(run.pair.decode.messages.length).toBe(decodeCount);
    expect(run.pair.render.messages.length).toBe(renderCount);
  });

  it("disposes every pair at page exit and closes the channel ports", async () => {
    const run = await published();
    run.h.call("remotePairDisposeAll");
    expect(run.pair.decode.terminated).toBe(true);
    expect(run.pair.render.terminated).toBe(true);
    expect(run.pair.channel.port1.closed).toBe(true);
    expect(run.pair.channel.port2.closed).toBe(true);
    expect((run.h.context.remotePairs as Map<number, unknown>).size).toBe(0);
  });

  it("keeps the local model untouched through Show local and repaints from the cache", async () => {
    const showIndex = vi.fn();
    const run = await published({ showIndex, currentImage: () => ({ file: {} }) });
    run.vp.shownWindow = { center: "128", width: "256", fn: "LINEAR" };
    run.h.call("remoteRelease");
    expect(run.vp.remoteDisplayed).toBe(false);
    const dom = domOf(run.vp);
    expect(dom.remoteWrap.hidden).toBe(true);
    expect(dom.remoteWrap.children).toHaveLength(0);
    expect(showIndex).toHaveBeenCalledExactlyOnceWith(run.vp, 0);
    expect(run.provider.cancelled).toBe(1);
    expect(run.provider.released).toBe(1);
    expect(run.h.state.textContent).toBe("The DICOMweb panel is idle.");
    expect(run.h.localButton.hidden).toBe(true);
    expect(run.h.displayButton.disabled).toBe(true);
  });
});

describe("the fetch stage remembers the receipt", () => {
  it("updates the delivered sentence and enables Display without touching the local image", async () => {
    const provider = { fetchSelectedInstance: vi.fn(async () => META) };
    const h = page(["remoteFetchInstance", "remoteError", "remoteSyncActions"], { remoteProvider: provider, remoteEpoch: 0 });
    await h.call<Promise<void>>("remoteFetchInstance", "2.25.1", "2.25.2", "2.25.3");
    expect(provider.fetchSelectedInstance).toHaveBeenCalledExactlyOnceWith({ studyUid: "2.25.1", seriesUid: "2.25.2", instanceUid: "2.25.3" });
    expect(h.context.remoteStagedMeta).toBe(META);
    expect(h.state.textContent).toBe("The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.");
    expect(h.displayButton.disabled).toBe(false);
    expect(h.actions.hidden).toBe(false);
  });
});

describe("local writer isolation while a remote frame owns the cell", () => {
  function ownedHarness(names: string[], globals: Record<string, unknown> = {}) {
    const vp = fixtureViewport({ remoteDisplayed: true });
    const h = page(names, { viewports: [vp], activeViewport: () => vp, ...globals });
    return { h, vp };
  }

  it("returns early from the local paint entries", async () => {
    const drawGrey = vi.fn(() => true);
    const adoptGrey = vi.fn(() => true);
    const image = { file: {} };
    const { h, vp } = ownedHarness(["remoteOwns", "applyGrey", "adoptGrey", "paintTiles", "scheduleLive", "renderInk", "paintSelection"], {
      drawGrey, adoptGrey, currentImage: () => image
    });
    expect(h.call("applyGrey", vp, {}, image)).toBe(false);
    expect(drawGrey).not.toHaveBeenCalled();
    expect(adoptGrey).not.toHaveBeenCalled();
    const tileAbort = { abort: vi.fn() };
    const tileVp = fixtureViewport({ remoteDisplayed: true, tileAbort });
    expect(await h.call<Promise<boolean>>("paintTiles", tileVp)).toBe(false);
    expect(tileAbort.abort).not.toHaveBeenCalled();
    const liveVp = fixtureViewport({ remoteDisplayed: true, draftWindow: { center: 1 } });
    expect(await h.call<Promise<void>>("scheduleLive", liveVp)).toBeUndefined();
    h.call("renderInk", vp);
    expect(domOf(vp).ink.replaceChildren).toHaveBeenCalledOnce();
    h.call("paintSelection", vp);
    expect(domOf(vp).ink.replaceChildren).toHaveBeenCalledOnce();
  });

  it("clears the corner, scale and edge writers over the remote canvas", () => {
    const { h, vp } = ownedHarness(["assignText", "assignEdge", "remoteOwns", "mprCell", "paintOverlays", "paintScale", "paintEdges", "remotePresentationNotice"],
      { remoteOwner: { sourceKind: 0 } });
    h.call("paintOverlays", vp);
    const dom = domOf(vp);
    expect(dom.corners.tl.textContent).toBe("");
    expect(dom.corners.tr.textContent).toBe("");
    expect(dom.corners.bl.textContent).toBe("");
    // The remote image frame's own notice holds the bottom right corner,
    // and this harness's owner carries no facts token, so it is empty.
    expect(dom.corners.br.textContent).toBe("");
    expect(dom.corners.tl.hidden && dom.corners.tr.hidden && dom.corners.bl.hidden).toBe(true);
    expect(dom.corners.br.hidden).toBe(false);
    expect(dom.scale.hidden).toBe(true);
    h.call("paintEdges", vp);
    for (const edge of Object.values(dom.edges)) {
      expect(edge.hidden).toBe(true);
      expect(edge.textContent).toBe("");
    }
  });

  it("suppresses the readout, magnifier and local link writers", () => {
    const hideCross = vi.fn();
    const { h, vp } = ownedHarness(["remoteOwns", "pointReadout", "updateMag", "drawLine", "clearLine", "commitLabels"], {
      hideCross, viewportAt: () => vp, links: { window: true, zoom: true, scroll: true },
      scrubber: { value: "1", max: "3", disabled: false }, counter: { textContent: "" },
      paintMarks: vi.fn(), syncCineLine: vi.fn()
    });
    h.call("pointReadout", { clientX: 5, clientY: 5, target: null });
    expect(hideCross).toHaveBeenCalledOnce();
    expect((h.context.mag as Record<string, unknown>).hidden).toBe(true);
    expect(h.context.lastPointer).toBeNull();
    expect((h.context.mag as { getContext: ReturnType<typeof vi.fn> }).getContext).not.toHaveBeenCalled();
    h.call("drawLine", vp, [0, 0, 1, 1]);
    expect(domOf(vp).refs.style.display).toBe("flex");
    h.call("clearLine", vp);
    expect(domOf(vp).refs.style.display).toBe("flex");
    h.call("commitLabels", vp);
    expect((h.context.counter as Record<string, unknown>).textContent).toBe("");
    expect((h.context.scrubber as Record<string, unknown>).value).toBe("1");
  });

  it("refuses local navigation and propagation for an owned cell", async () => {
    const layoutViewport = vi.fn();
    const { h, vp } = ownedHarness(["remoteOwns", "showIndex", "copyWindow", "copyZoom", "linkRequest", "mprCell", "countLinkSources", "clearLinkCapSentence", "syncRefLayer", "hideLineNodes"], {
      status: { dataset: {}, textContent: "" },
      links: { window: true, zoom: true }, layoutViewport, currentImage: () => ({ file: {}, info: { colour: false } }),
      shownViewports: () => [vp], FRAME_LIST_CAP: 100, LINK_SOURCES: 100, fitScale: () => 1, currentWindowText: () => ""
    });
    expect(await h.call<Promise<boolean>>("showIndex", vp, 1)).toBe(false);
    h.call("copyWindow", vp);
    h.call("copyZoom", vp);
    expect(h.call("linkRequest")).toBeNull();
    expect(layoutViewport).not.toHaveBeenCalled();
    // A target owned by a remote frame is skipped too.
    const layoutViewport2 = vi.fn();
    const source = fixtureViewport({ imageWidth: 10, imageHeight: 10, scale: 1 });
    const target = fixtureViewport({ cell: 1, remoteDisplayed: true });
    const h2 = page(["remoteOwns", "linkRequest", "copyZoom", "mprCell", "countLinkSources", "clearLinkCapSentence", "syncRefLayer", "hideLineNodes"], {
      status: { dataset: {}, textContent: "" },
      viewports: [source, target], activeViewport: () => source, activeCell: 0,
      links: { window: true, zoom: true }, shownViewports: () => [source, target],
      FRAME_LIST_CAP: 100, LINK_SOURCES: 100, frameUid: () => "uid", planeToken: () => "plane",
      seriesByKey: new Map([["s", { images: [{}] }]]), linkList: () => "", fitScale: () => 1,
      currentImage: () => ({ file: {}, info: { colour: false } }), layoutViewport: layoutViewport2
    });
    source.paintedImage = { file: {}, seriesKey: "s" };
    expect(h2.call("linkRequest")).toBeNull();
    h2.call("copyZoom", source);
    expect(layoutViewport2).not.toHaveBeenCalled();
  });

  it("keeps the control sync off the stale local labels", () => {
    const { h } = ownedHarness(["remoteOwns", "syncControls"], {
      scrubber: { value: "1", max: "3", disabled: false }, counter: { textContent: "2 / 4" }
    });
    h.call("syncControls");
    expect((h.context.counter as Record<string, unknown>).textContent).toBe("2 / 4");
    expect((h.context.scrubber as Record<string, unknown>).value).toBe("1");
  });

  it("activates through the wrapper with the remote status and scrub extent", async () => {
    const run = await published();
    const dom = run.vp.dom as Record<string, never> & { remoteWrap: FakeNode; canvas: unknown };
    expect(dom.remoteWrap.hidden).toBe(false);
    expect(dom.remoteWrap.children[0]).toBe(run.pair.canvas);
    expect(dom.remoteWrap.children[0]).not.toBe(dom.canvas);
    expect(run.h.panel.hidden).toBe(false);
    expect(run.h.localButton.hidden).toBe(false);
    expect(run.h.displayButton.disabled).toBe(true);
    expect(run.h.state.textContent).toContain("Showing the remote frame");
    expect((run.h.context.counter as Record<string, unknown>).textContent).toBe("1 / 1 remote");
    expect((run.h.context.scrubber as Record<string, unknown>).max).toBe("0");
    expect((run.h.context.scrubber as Record<string, unknown>).value).toBe("0");
  });

  it("hides an old owner when a new study resets the viewports", () => {
    const vp = fixtureViewport({ remoteDisplayed: true });
    const dom = vp.dom as Record<string, never> & { remoteWrap: FakeNode };
    dom.remoteWrap.hidden = false;
    dom.remoteWrap.children = [dom.canvas];
    const h = page(["resetViewports", "remoteOwns", "clearImageLines", "syncRefLayer", "hideLineNodes"], {
      viewports: [vp],
      resetValue: vi.fn(), cancelDraft: vi.fn(), cancelNote: vi.fn(),
      linkState: { ticket: 0, want: false }, releaseVideoCell: vi.fn(),
      hideFault: vi.fn(), clearLine: vi.fn(), paintOverlays: vi.fn(), paintEdges: vi.fn(),
      syncActiveOutline: vi.fn(), renderSeries: vi.fn(), syncControls: vi.fn()
    });
    h.call("resetViewports");
    expect(dom.remoteWrap.hidden).toBe(true);
    expect(dom.remoteWrap.children).toHaveLength(0);
  });
});


describe("remote ownership regression combinations", () => {
  it("commits a presentation only at send, before any acknowledgement", async () => {
    const run = await decoding();
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    run.pair.render.deliver({ kind: "facts", id: run.showId, frame: 0, facts: FACTS, intent: 5, generation: 7 });
    expect(owner.remoteWindow).toBeNull();
    expect(run.vp.remoteDisplayed).toBe(false);
    for (const callback of run.h.raf.splice(0)) callback();
    expect(run.pair.render.kinds()).toEqual(["stage", "commands", "show", "commands"]);
    expect(owner.remoteWindow).toEqual({ center: 40, width: 400, fn: "linear" });
    expect(run.vp.remoteDisplayed).toBe(false);
    run.h.call("remoteRelease");
    expect(await run.work).toBe(false);
  });

  it("routes a current cold-miss decode refusal and retires its display", async () => {
    const run = await decoding();
    run.pair.decode.deliver({ kind: "status", id: run.oddId, ok: false, code: "wrong-uid" });
    expect(await run.work).toBe(false);
    expect(run.h.state.textContent).toBe("The remote frame could not be decoded. Code wrong-uid.");
    expect(run.vp.remoteDisplayed).toBe(false);
    expect(run.pair.render.kinds().filter(kind => kind === "commands")).toHaveLength(1);
    expect(run.pair.render.kinds()).not.toContain("settle");
  });

  it.each([
    { generation: 8 }, { intent: 6 }, { frame: 1 }
  ])("ignores a facts relay with an obsolete lease %j", async (changed) => {
    const run = await decoding();
    run.pair.render.deliver({ kind: "facts", id: run.showId, frame: 0, facts: FACTS, intent: 5, generation: 7, ...changed });
    expect(run.h.raf).toHaveLength(0);
    expect((run.h.context.remoteOwner as Record<string, unknown>).facts).toBeNull();
    expect(run.vp.remoteDisplayed).toBe(false);
    run.h.call("remoteRelease");
    expect(await run.work).toBe(false);
  });

  it("rejects a settle from another generation without revealing the wrapper", async () => {
    const run = await decoding();
    run.pair.render.deliver({ kind: "facts", id: run.showId, frame: 0, facts: FACTS, intent: 5, generation: 7 });
    for (const callback of run.h.raf.splice(0)) callback();
    acknowledgePresentation(run);
    run.pair.render.deliver({ kind: "status", id: run.pair.render.first("settle")!.id, ok: true, published: 0, intent: 5, generation: 8 });
    expect(await run.work).toBe(false);
    expect(run.vp.remoteDisplayed).toBe(false);
    expect(domOf(run.vp).remoteWrap.hidden).toBe(true);
  });

  it("keeps newer decode ownership when a cancelled render stage finally replies", async () => {
    const built = fullHarness();
    const first = built.h.call<Promise<boolean>>("remoteDisplay");
    built.resolve();
    await vi.waitFor(() => expect(built.h.context.remoteOwner).not.toBeNull());
    const pair = built.h.pair();
    pair.decode.deliver({ kind: "status", id: pair.decode.first("stage")!.id, ok: true, staged: true, sourceKind: 0, presets: [], frames: 1, generation: 3 });
    const oldRenderStage = pair.render.first("stage")!;
    built.h.call("remoteRelease");
    expect(await first).toBe(false);
    built.h.context.remoteStagedMeta = META;
    built.h.context.loadLibrary = async () => ({ packCommands });
    const second = built.h.call<Promise<boolean>>("remoteDisplay");
    await vi.waitFor(() => expect(pair.decode.kinds().filter(kind => kind === "stage")).toHaveLength(2));
    const newStage = pair.decode.messages.at(-1) as Record<string, unknown>;
    pair.decode.deliver({ kind: "status", id: newStage.id, ok: true, staged: true, sourceKind: 0, presets: [], frames: 1, generation: 4 });
    const newRenderStage = pair.render.messages.at(-1) as Record<string, unknown>;
    const count = pair.decode.messages.length;
    pair.render.deliver({ kind: "status", id: oldRenderStage.id, ok: true, bound: true, staged: true, generation: 7, intent: 1 });
    // A acquired decoder3 and renderer7. It must never borrow decoder4
    // from the physical pair while cleaning up its late renderer reply.
    expect(pair.decode.messages).toHaveLength(count);
    expect(pair.render.first("release")!.generation).toBe(7);
    pair.render.deliver({ kind: "status", id: newRenderStage.id, ok: true, bound: true, staged: true, generation: 8, intent: 2 });
    selectBeforeShow(built.h, pair);
    const show = pair.render.messages.at(-1) as Record<string, unknown>;
    expect(show.kind).toBe("show");
    expect(show.generation).toBe(8);
    expect((built.h.context.remoteOwner as Record<string, unknown>).decodeGeneration).toBe(4);
    // A stale release refusal cannot destroy the newly acquired pair.
    pair.render.deliver({ kind: "status", id: pair.render.first("release")!.id, ok: false, code: "stale" });
    expect(pair.dead).toBe(false);
    built.h.call("remoteRelease");
    expect(await second).toBe(false);
  });

  it("cancels while Core is loading without waiting for the library", async () => {
    const built = fullHarness();
    const work = built.h.call<Promise<boolean>>("remoteDisplay");
    expect(built.h.context.remoteDisplayBusy).toBe(true);
    built.h.call("remoteRelease");
    expect(await work).toBe(false);
    expect(built.h.context.remoteOwner).toBeNull();
    expect((built.h.context.remotePairs as Map<number, unknown>).size).toBe(0);
    built.resolve();
    await Promise.resolve();
    expect(built.h.state.textContent).toBe("The DICOMweb panel is idle.");
  });

  it("resolves a pending source on page exit without sending native cleanup", async () => {
    const run = await decoding();
    const before = [run.pair.decode.messages.length, run.pair.render.messages.length];
    run.h.call("remotePairDisposeAll");
    expect(await run.work).toBe(false);
    expect([run.pair.decode.messages.length, run.pair.render.messages.length]).toEqual(before);
    expect(run.pair.decode.terminated && run.pair.render.terminated).toBe(true);
    expect(run.h.context.remoteOwner).toBeNull();
  });

  it("cannot consume a renderer RPC through the decoder channel", async () => {
    const run = await decoding();
    run.pair.render.deliver({ kind: "facts", id: run.showId, frame: 0, facts: FACTS, intent: 5, generation: 7 });
    for (const callback of run.h.raf.splice(0)) callback();
    acknowledgePresentation(run);
    const id = run.pair.render.first("settle")!.id as number;
    run.pair.decode.deliver({ kind: "status", id, ok: true, published: 0, intent: 5, generation: 7 });
    expect(run.pair.pending.has(id)).toBe(true);
    expect(run.vp.remoteDisplayed).toBe(false);
    run.pair.render.deliver({ kind: "status", id, ok: true, published: 0, intent: 5, generation: 7 });
    expect(await run.work).toBe(true);
  });
});


describe("local asynchronous work across remote activation and release", () => {
  it("retires an ordinary window trial waiting on another caller's grey promise", async () => {
    const image = { file: {}, info: { monochrome: true } };
    const run = await decoding({ currentImage: () => image });
    let finishGrey: (value: unknown) => void = () => {};
    const fetchGrey = vi.fn(() => new Promise(resolve => { finishGrey = resolve; }));
    const showIndex = vi.fn(), copyWindow = vi.fn();
    // F-246 review pass 3. chooseWindow now asks the cap refusal beside its
    // trial, and this harness's image derives no display request.
    Object.assign(run.h.context, { fetchGrey, showIndex, copyWindow, setWindowNotice: vi.fn(), windowNotice: "", displayTargetRefusal: () => "" });
    runInContext(functions.get("videoImage")!, run.h.context);
    runInContext(functions.get("chooseWindow")!, run.h.context);
    const original = { center: 40, width: 400, fn: "LINEAR" };
    run.vp.overrideWindow = original;
    const oldTrial = run.h.call<Promise<boolean>>("chooseWindow", run.vp, { override: { center: 5, width: 8, fn: "LINEAR" } });
    await vi.waitFor(() => expect(fetchGrey).toHaveBeenCalledOnce());
    run.pair.render.deliver({ kind: "facts", id: run.showId, frame: 0, facts: FACTS, intent: 5, generation: 7 });
    for (const callback of run.h.raf.splice(0)) callback();
    acknowledgePresentation(run);
    run.pair.render.deliver({ kind: "status", id: run.pair.render.first("settle")!.id, ok: true, published: 0, intent: 5, generation: 7 });
    expect(await run.work).toBe(true);
    run.h.call("remoteRelease");
    finishGrey({});
    expect(await oldTrial).toBe(false);
    expect(run.vp.overrideWindow).toBe(original);
    expect(copyWindow).not.toHaveBeenCalled();
  });

  function fileChangeHarness(run: Awaited<ReturnType<typeof decoding>>) {
    const showIndex = vi.fn();
    Object.assign(run.h.context, { changedFiles: new Set(), filePosts: new Map(),
      openIds: new Set(), thumbFiles: new Map(), thumbBitmaps: new Map(),
      dropFileGrey: vi.fn(), showsFile: () => true, shownViewports: () => [run.vp],
      showIndex, noteChanged: vi.fn() });
    runInContext(functions.get("volumeFusionForgetFile")!, run.h.context);
    runInContext(functions.get("markChanged")!, run.h.context);
    return showIndex;
  }

  it("cancels pending Display before repainting a changed local file", async () => {
    const run = await decoding(), file = {};
    const showIndex = fileChangeHarness(run), token = run.vp.loadToken as number;
    run.h.call("markChanged", file);
    expect((run.h.context.changedFiles as Set<unknown>).has(file)).toBe(true);
    expect(await run.work).toBe(false);
    expect(run.h.context.remoteOwner).toBeNull();
    expect(run.h.context.remoteDisplayBusy).toBe(false);
    expect(run.h.state.textContent).toBe("The DICOMweb panel is idle.");
    expect(run.vp.loadToken).toBe(token + 1);
    expect(showIndex).toHaveBeenCalledExactlyOnceWith(run.vp, run.vp.viewIndex);
    run.pair.render.deliver({ kind: "facts", id: run.showId, frame: 0, facts: FACTS, intent: 5, generation: 7 });
    expect(run.vp.remoteDisplayed).toBe(false);
    expect(run.pair.decode.first("release")!.generation).toBe(3);
    expect(run.pair.render.first("release")!.generation).toBe(7);
  });

  it("keeps a published remote lease independent of a changed hidden local file", async () => {
    const run = await published(), file = {};
    const showIndex = fileChangeHarness({ ...run, work: Promise.resolve(true) });
    const token = run.vp.loadToken;
    run.h.call("markChanged", file);
    expect((run.h.context.changedFiles as Set<unknown>).has(file)).toBe(true);
    expect(run.vp.loadToken).toBe(token);
    expect(showIndex).not.toHaveBeenCalled();
    expect(run.vp.remoteDisplayed).toBe(true);
    run.h.call("remoteRelease");
    expect(run.vp.remoteDisplayed).toBe(false);
  });

  it("retires an old region reply even after Show local makes the cell local again", async () => {
    const image = { file: {}, info: { monochrome: true } };
    const run = await decoding({ currentImage: () => image });
    let finishRegion: (value: unknown) => void = () => {};
    const chooseWindow = vi.fn();
    const fetchRegion = vi.fn(() => new Promise(resolve => { finishRegion = resolve; }));
    Object.assign(run.h.context, { loadLibrary: async () => ({ windowRegion: () => ({ centre: 5, width: 8 }) }),
      fetchRegion, chooseWindow, knownFunction: (fn: unknown) => fn, dragWindow: () => ({ fn: "LINEAR" }),
      paintOverlays: vi.fn() });
    runInContext(functions.get("applyRegion")!, run.h.context);
    run.vp.paintedImage = image;
    const origin = { image, loadToken: run.vp.loadToken };
    const oldRegion = run.h.call<Promise<void>>("applyRegion", run.vp, { x: 0, y: 0 }, { x: 3, y: 1 }, origin);
    await vi.waitFor(() => expect(fetchRegion).toHaveBeenCalledOnce());
    run.pair.render.deliver({ kind: "facts", id: run.showId, frame: 0, facts: FACTS, intent: 5, generation: 7 });
    for (const callback of run.h.raf.splice(0)) callback();
    acknowledgePresentation(run);
    run.pair.render.deliver({ kind: "status", id: run.pair.render.first("settle")!.id, ok: true, published: 0, intent: 5, generation: 7 });
    expect(await run.work).toBe(true);
    run.h.call("remoteRelease");
    finishRegion({ min: 1, max: 9 }); await oldRegion;
    expect(chooseWindow).not.toHaveBeenCalled();
  });
});

function lastRemoteMessage(port: FakePort, kind: string) {
  const message = port.messages.filter(value => (value as { kind?: string }).kind === kind).at(-1);
  if (!message) throw new Error("missing " + kind);
  return message as Record<string, unknown>;
}
function scrollStep(message: Record<string, unknown>): number {
  const view = new DataView(message.buffer as ArrayBuffer);
  // Rust commands.rs: Scroll11, viewport1, i32 payload4, explicit LE.
  expect(view.byteLength).toBe(12);
  expect(view.getUint16(0, true)).toBe(11);
  expect(view.getUint16(2, true)).toBe(1);
  expect(view.getUint32(4, true)).toBe(4);
  return view.getInt32(8, true);
}
function settleRemoteFrame(run: Pick<Awaited<ReturnType<typeof published>>, "h" | "pair">, frame: number, intent: number, center: number, frames: number, via = "decode", camera: Parameters<typeof replayGold>[0] = {}) {
  const show = lastRemoteMessage(run.pair.render, "show");
  run.pair.render.deliver({ kind: "facts", id: show.id, generation: 7, intent, frame, via,
    facts: { ...FACTS, frames, windowCenter: center } });
  for (const callback of run.h.raf.splice(0)) callback();
  const batch = lastRemoteMessage(run.pair.render, "commands");
  expect(new Uint8Array(batch.buffer as ArrayBuffer)).toEqual(replayGold({ ...camera, centre: center }));
  acknowledgePresentation(run);
  expect(batch.frame).toBe(frame);
  const settle = lastRemoteMessage(run.pair.render, "settle");
  expect(settle.frame).toBe(frame);
  expect(settle.intent).toBe(intent);
  run.pair.render.deliver({ kind: "status", id: settle.id, ok: true, published: frame, generation: 7, intent });
}

describe("remote frame navigation's one selection and publication path", () => {
  it("selects before initial show and cold1 then resident0 with each record's own window", async () => {
    const run = await published({ fixtureFrames: 2 });
    expect(scrollStep(run.pair.render.messages[1] as Record<string, unknown>)).toBe(0);
    expect(run.pair.render.kinds()).toEqual(["stage", "commands", "show", "commands", "settle"]);
    expect(run.h.call("remoteSelectFrame", run.vp, 1)).toBe(true);
    const before = run.pair.render.messages.length;
    for (const callback of run.h.raf.splice(0)) callback();
    expect(run.pair.render.messages.length).toBe(before + 1);
    const selection = lastRemoteMessage(run.pair.render, "commands");
    expect(scrollStep(selection)).toBe(1);
    expect(selection.intent).toBe(5);
    expect(lastRemoteMessage(run.pair.render, "show").frame).toBe(0);
    run.pair.render.deliver({ kind: "status", id: selection.id, ok: true, generation: 7, intent: 5 });
    const show1 = lastRemoteMessage(run.pair.render, "show");
    expect(show1.frame).toBe(1);
    run.pair.render.deliver({ kind: "status", id: show1.id, ok: true, resident: false, generation: 7, intent: 6, frame: 1 });
    expect(lastRemoteMessage(run.pair.decode, "decode")).toEqual({ kind: "decode", id: 13, generation: 3, frame: 1, study: "2.25.1", series: "2.25.2", instance: "2.25.3" });
    expect((run.h.context.counter as { textContent: string }).textContent).toBe("1 / 2 remote");
    settleRemoteFrame(run, 1, 6, 2000, 2);
    expect((run.h.context.counter as { textContent: string }).textContent).toBe("2 / 2 remote");
    const decodes = run.pair.decode.messages.length;
    run.h.call("remoteSelectFrame", run.vp, 0);
    selectBeforeShow(run.h, run.pair);
    const show0 = lastRemoteMessage(run.pair.render, "show");
    expect(show0.frame).toBe(0);
    settleRemoteFrame(run, 0, 7, 40, 2, "resident");
    expect(run.pair.decode.messages.length).toBe(decodes);
    expect((run.h.context.remoteOwner as Record<string, unknown>).remoteWindow).toEqual({ center: 40, width: 400, fn: "linear" });
    expect((run.h.context.counter as { textContent: string }).textContent).toBe("1 / 2 remote");
    expect(run.vp.viewIndex).toBe(0);
  });

  it("queues only the latest target while a show's actual future intent is unknown", async () => {
    const run = await published({ fixtureFrames: 4 });
    run.h.call("remoteSelectFrame", run.vp, 1);
    selectBeforeShow(run.h, run.pair);
    const oldShow = lastRemoteMessage(run.pair.render, "show");
    run.h.call("remoteSelectFrame", run.vp, 2);
    run.h.call("remoteSelectFrame", run.vp, 3);
    const before = run.pair.render.messages.length, decodes = run.pair.decode.messages.length;
    for (const callback of run.h.raf.splice(0)) callback();
    expect(run.pair.render.messages.length).toBe(before);
    run.pair.render.deliver({ kind: "status", id: oldShow.id, ok: true, resident: false, generation: 7, intent: 6, frame: 1 });
    expect(run.pair.decode.messages.length).toBe(decodes);
    for (const callback of run.h.raf.splice(0)) callback();
    const selection = lastRemoteMessage(run.pair.render, "commands");
    expect(scrollStep(selection)).toBe(2);
    expect(selection.intent).toBe(6);
    run.pair.render.deliver({ kind: "status", id: selection.id, ok: true, generation: 7, intent: 6 });
    expect(lastRemoteMessage(run.pair.render, "show").frame).toBe(3);
    expect(run.pair.render.kinds().filter(kind => kind === "show")).toHaveLength(3);
  });

  it("coalesces before selection ACK without issuing the obsolete show", async () => {
    const run = await published({ fixtureFrames: 4 });
    run.h.call("remoteSelectFrame", run.vp, 1);
    for (const callback of run.h.raf.splice(0)) callback();
    const first = lastRemoteMessage(run.pair.render, "commands");
    run.h.call("remoteSelectFrame", run.vp, 3);
    for (const callback of run.h.raf.splice(0)) callback();
    run.pair.render.deliver({ kind: "status", id: first.id, ok: true, generation: 7, intent: 5 });
    expect(lastRemoteMessage(run.pair.render, "show").frame).toBe(0);
    for (const callback of run.h.raf.splice(0)) callback();
    const latest = lastRemoteMessage(run.pair.render, "commands");
    expect(scrollStep(latest)).toBe(2);
    run.pair.render.deliver({ kind: "status", id: latest.id, ok: true, generation: 7, intent: 5 });
    expect(lastRemoteMessage(run.pair.render, "show").frame).toBe(3);
  });

  it("discards old facts, command refusal and settle after newer input before its RAF", async () => {
    const run = await published({ fixtureFrames: 3 });
    run.h.call("remoteSelectFrame", run.vp, 1);
    selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, generation: 7, intent: 6, frame: 1 });
    run.pair.render.deliver({ kind: "facts", id: show.id, generation: 7, intent: 6, frame: 1, facts: { ...FACTS, frames: 3 } });
    for (const callback of run.h.raf.splice(0)) callback();
    const command = lastRemoteMessage(run.pair.render, "commands");
    acknowledgePresentation(run);
    const settle = lastRemoteMessage(run.pair.render, "settle");
    const status = run.h.state.textContent;
    run.h.call("remoteSelectFrame", run.vp, 2);
    run.pair.render.deliver({ kind: "status", id: command.id, ok: false, code: "old" });
    run.pair.render.deliver({ kind: "status", id: settle.id, ok: true, published: 1, generation: 7, intent: 6 });
    const before = run.pair.render.messages.length;
    run.pair.render.deliver({ kind: "facts", id: show.id, generation: 7, intent: 6, frame: 1, facts: { ...FACTS, frames: 3 } });
    expect(run.pair.render.messages.length).toBe(before);
    expect(run.h.state.textContent).toBe(status);
    expect((run.h.context.counter as { textContent: string }).textContent).toBe("1 / 3 remote");
    expect((run.h.context.remoteOwner as Record<string, unknown>).publishedFrame).toBe(0);
  });

  it("keeps the published canvas on decode refusal and allows a same-target valid retry", async () => {
    const run = await published({ fixtureFrames: 2 });
    run.h.call("remoteSelectFrame", run.vp, 1);
    selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, generation: 7, intent: 6, frame: 1 });
    run.pair.decode.deliver({ kind: "status", id: 13, ok: false, code: "wrong-uid" });
    expect(run.vp.remoteDisplayed).toBe(true);
    expect(domOf(run.vp).remoteWrap.hidden).toBe(false);
    expect((run.h.context.counter as { textContent: string }).textContent).toBe("1 / 2 remote");
    run.h.call("remoteSelectFrame", run.vp, 1);
    selectBeforeShow(run.h, run.pair);
    const retry = lastRemoteMessage(run.pair.render, "show");
    expect(retry.id).not.toBe(show.id);
    expect(retry.frame).toBe(1);
    run.pair.render.deliver({ kind: "status", id: retry.id, ok: true, resident: false, generation: 7, intent: 7, frame: 1 });
    settleRemoteFrame(run, 1, 7, 2000, 2);
    expect((run.h.context.counter as { textContent: string }).textContent).toBe("2 / 2 remote");
  });

  it("recovers an unknown show intent through its actual qualified worker status before retry", async () => {
    const run = await published({ fixtureFrames: 3 });
    run.h.call("remoteSelectFrame", run.vp, 1);
    selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    run.h.call("remoteSelectFrame", run.vp, 2);
    run.pair.render.deliver({ kind: "status", id: show.id, ok: false, code: "Selection" });
    const recovery = lastRemoteMessage(run.pair.render, "status");
    const count = run.pair.render.messages.length;
    for (const callback of run.h.raf.splice(0)) callback();
    expect(run.pair.render.messages.length).toBe(count);
    run.pair.render.deliver({ kind: "status", id: recovery.id, ok: true, bound: true, staged: true, generation: 7, intent: 8 });
    for (const callback of run.h.raf.splice(0)) callback();
    const selection = lastRemoteMessage(run.pair.render, "commands");
    expect(selection.intent).toBe(8);
    expect(scrollStep(selection)).toBe(1);
    expect(run.vp.remoteDisplayed).toBe(true);
  });

  it("validates frame targets and uses signed Scroll at the maximum accepted frame extent", async () => {
    const run = await published({ fixtureFrames: 4194304 });
    const before = run.pair.render.messages.length;
    for (const target of [-1, 4194304, 2 ** 32, NaN, 0.5]) expect(run.h.call("remoteSelectFrame", run.vp, target)).toBe(false);
    expect(run.pair.render.messages.length).toBe(before);
    run.h.call("remoteSelectFrame", run.vp, 4194303);
    selectBeforeShow(run.h, run.pair);
    expect(scrollStep(run.pair.render.messages.at(-2) as Record<string, unknown>)).toBe(4194303);
    const show = lastRemoteMessage(run.pair.render, "show");
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, generation: 7, intent: 6, frame: 4194303 });
    run.h.call("remoteSelectFrame", run.vp, 0);
    for (const callback of run.h.raf.splice(0)) callback();
    expect(scrollStep(lastRemoteMessage(run.pair.render, "commands"))).toBe(-4194303);
  });

  it("drops queued navigation on release and rejects the old ACK without resurrecting a show", async () => {
    const run = await published({ fixtureFrames: 3 });
    run.h.call("remoteSelectFrame", run.vp, 1);
    for (const callback of run.h.raf.splice(0)) callback();
    const selection = lastRemoteMessage(run.pair.render, "commands");
    run.h.call("remoteSelectFrame", run.vp, 2);
    run.h.call("remoteRelease");
    const count = run.pair.render.messages.length;
    run.pair.render.deliver({ kind: "status", id: selection.id, ok: true, generation: 7, intent: 5 });
    for (const callback of run.h.raf.splice(0)) callback();
    expect(run.pair.render.messages.length).toBe(count);
    expect(run.pair.odd.size).toBe(0);
    expect(run.h.context.remoteOwner).toBeNull();
  });
});

describe("remote navigation UI and refusals", () => {
  it("combines actual scrubber, arrow and plain-wheel handlers into one latest RAF selection", async () => {
    const run = await published({ fixtureFrames: 5, performance: { now: () => 10 },
      modal: { hidden: true }, typingTarget: () => false,
      pixelDelta: (event: { deltaY: number }) => event.deltaY });
    run.h.context.viewportAt = () => run.vp;
    let scrub: () => void = () => { throw new Error("scrub handler absent"); };
    const scrubber = run.h.context.scrubber as Record<string, unknown>;
    scrubber.addEventListener = (_name: string, listener: () => void) => { scrub = listener; };
    const listener = parsed.statements.find(node => ts.isExpressionStatement(node)
      && node.getText(parsed).startsWith('scrubber.addEventListener("input"'));
    if (!listener) throw new Error("missing real scrubber listener");
    runInContext(listener.getText(parsed), run.h.context);
    const before = run.pair.render.messages.length, localIndex = run.vp.viewIndex;
    scrubber.value = "2";
    scrub();
    run.h.call("onKey", { key: "ArrowRight", preventDefault: vi.fn() });
    run.h.call("onWheel", { clientX: 0, clientY: 0, deltaX: 0, deltaY: 40, ctrlKey: false, preventDefault: vi.fn() });
    expect(run.pair.render.messages.length).toBe(before);
    expect(run.h.raf).toHaveLength(1);
    for (const callback of run.h.raf.splice(0)) callback();
    expect(run.pair.render.messages.length).toBe(before + 1);
    expect(scrollStep(lastRemoteMessage(run.pair.render, "commands"))).toBe(4);
    expect(run.vp.viewIndex).toBe(localIndex);
    expect(run.h.context.showIndex).not.toHaveBeenCalled();
    // Ctrl-wheel is a later remote view-control slice, never local zoom.
    run.h.call("onWheel", { clientX: 0, clientY: 0, deltaX: 0, deltaY: 40, ctrlKey: true, preventDefault: vi.fn() });
    expect(run.h.context.copyZoom).not.toHaveBeenCalled();
  });

  it("does not show after a refused or wrongly qualified selection ACK, and retries after status recovery", async () => {
    const run = await published({ fixtureFrames: 2 });
    run.h.call("remoteSelectFrame", run.vp, 1);
    for (const callback of run.h.raf.splice(0)) callback();
    const selection = lastRemoteMessage(run.pair.render, "commands"), shows = run.pair.render.kinds().filter(kind => kind === "show").length;
    run.pair.render.deliver({ kind: "status", id: selection.id, ok: true, generation: 8, intent: 5 });
    expect(run.pair.render.kinds().filter(kind => kind === "show")).toHaveLength(shows);
    const recovery = lastRemoteMessage(run.pair.render, "status");
    run.pair.render.deliver({ kind: "status", id: recovery.id, ok: true, bound: true, staged: true, generation: 7, intent: 5 });
    run.h.call("remoteSelectFrame", run.vp, 1);
    selectBeforeShow(run.h, run.pair);
    expect(scrollStep(run.pair.render.messages.at(-2) as Record<string, unknown>)).toBe(1);
    expect(lastRemoteMessage(run.pair.render, "show").frame).toBe(1);
    expect(domOf(run.vp).remoteWrap.hidden).toBe(false);
  });

  it("rejects a record with no usable own window without publishing or reusing the old frame's window", async () => {
    const run = await published({ fixtureFrames: 2 });
    run.h.call("remoteSelectFrame", run.vp, 1);
    selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, generation: 7, intent: 6, frame: 1 });
    const before = run.pair.render.messages.length;
    run.pair.render.deliver({ kind: "facts", id: show.id, generation: 7, intent: 6, frame: 1,
      facts: { ...FACTS, frames: 2, windowWidth: 0 } });
    for (const callback of run.h.raf.splice(0)) callback();
    expect(run.pair.render.messages.length).toBe(before);
    expect((run.h.context.remoteOwner as Record<string, unknown>).publishedFrame).toBe(0);
    expect((run.h.context.remoteOwner as Record<string, unknown>).remoteWindow).toEqual({ center: 40, width: 400, fn: "linear" });
    expect(run.h.state.textContent).toBe("The remote frame facts are unusable.");
  });

  it.each([
    ["a window width", { windowSource: 5, windowCenter: 0, windowWidth: 400 }],
    ["a window centre", { windowSource: 5, windowCenter: 40, windowWidth: 0 }],
    ["colour", { windowSource: 5, windowCenter: 0, windowWidth: 0, kind: 1 }],
  ])("rejects a VOI LUT record carrying %s without publishing, F-300", async (_name, forged) => {
    // F-300. A code 5 record is monochrome with no window, the contract
    // both workers check, so forged facts that break it are unusable.
    const run = await published({ fixtureFrames: 2 });
    run.h.call("remoteSelectFrame", run.vp, 1);
    selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, generation: 7, intent: 6, frame: 1 });
    const before = run.pair.render.messages.length;
    run.pair.render.deliver({ kind: "facts", id: show.id, generation: 7, intent: 6, frame: 1,
      facts: { ...FACTS, frames: 2, windowIndex: 0xffffffff, ...forged } });
    for (const callback of run.h.raf.splice(0)) callback();
    expect(run.pair.render.messages.length).toBe(before);
    expect((run.h.context.remoteOwner as Record<string, unknown>).publishedFrame).toBe(0);
    expect(run.h.state.textContent).toBe("The remote frame facts are unusable.");
  });

  it("refuses an oversized staged extent and releases the generation actually acquired", async () => {
    const built = fullHarness();
    const work = built.h.call<Promise<boolean>>("remoteDisplay");
    built.resolve();
    await vi.waitFor(() => { if (!built.h.context.remoteOwner) throw new Error("not started"); });
    const pair = built.h.pair(), stage = lastRemoteMessage(pair.decode, "stage");
    pair.decode.deliver({ kind: "status", id: stage.id, ok: true, staged: true, sourceKind: 0, presets: [], frames: 4194305, generation: 3 });
    expect(await work).toBe(false);
    expect(lastRemoteMessage(pair.decode, "release").generation).toBe(3);
    expect(pair.render.messages).toHaveLength(0);
  });
});

describe("render-side cold-frame refusal ownership", () => {
  it("routes a current commit refusal after the miss status and permits retry on the retained canvas", async () => {
    const run = await published({ fixtureFrames: 2 });
    run.h.call("remoteSelectFrame", run.vp, 1);
    selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, generation: 7, intent: 6, frame: 1 });
    run.pair.render.deliver({ kind: "status", id: show.id, ok: false, code: "Selection" });
    expect(run.h.state.textContent).toBe("The remote frame could not be committed. Code Selection.");
    expect(run.pair.odd.size).toBe(0);
    expect((run.h.context.remoteOwner as Record<string, unknown>).publishedFrame).toBe(0);
    expect(domOf(run.vp).remoteWrap.hidden).toBe(false);
    run.h.call("remoteSelectFrame", run.vp, 1);
    selectBeforeShow(run.h, run.pair);
    expect(lastRemoteMessage(run.pair.render, "show").id).not.toBe(show.id);
  });

  it("retires a previous frame's render refusal as soon as newer navigation is queued", async () => {
    const run = await published({ fixtureFrames: 3 });
    run.h.call("remoteSelectFrame", run.vp, 1);
    selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, generation: 7, intent: 6, frame: 1 });
    run.h.call("remoteSelectFrame", run.vp, 2);
    const status = run.h.state.textContent;
    expect(run.pair.pending.has(show.id as number)).toBe(false);
    run.pair.render.deliver({ kind: "status", id: show.id, ok: false, code: "old" });
    expect(run.h.state.textContent).toBe(status);
    expect((run.h.context.remoteOwner as Record<string, unknown>).frameFailed).toBe(false);
    selectBeforeShow(run.h, run.pair);
    expect(lastRemoteMessage(run.pair.render, "show").frame).toBe(2);
  });
});

/** Existing correlated command status, not a new window-state ACK. */
function acknowledgePresentation(run: { pair: FakePair }) {
  const command = lastRemoteMessage(run.pair.render, "commands");
  run.pair.render.deliver({ kind: "status", id: command.id, ok: true,
    generation: command.generation, intent: command.intent });
}
async function coldFrameOne() {
  const run = await published({ fixtureFrames: 2 });
  run.h.call("remoteSelectFrame", run.vp, 1);
  selectBeforeShow(run.h, run.pair);
  const show = lastRemoteMessage(run.pair.render, "show");
  run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, generation: 7, intent: 6, frame: 1 });
  return { ...run, frameShow: show };
}

describe("remote reconstruction Busy Display retry", () => {
  it("offers Display again before first paint and retries the captured source without staging twice", async () => {
    const run = await decoding();
    const painted = run.vp.paintedImage;
    const load = run.vp.loadToken;
    const owner = run.h.context.remoteOwner;
    run.pair.decode.deliver({ kind: "status", id: run.oddId, ok: false, code: "reconstruction-busy" });
    expect(await run.work).toBe(false);
    expect(run.h.displayButton.disabled).toBe(false);
    expect(run.h.state.textContent).toContain("Choose Display to retry");
    expect(run.vp.paintedImage).toBe(painted);
    expect(run.vp.loadToken).toBe(load);
    expect(domOf(run.vp).remoteWrap.hidden).toBe(true);
    expect(run.h.context.remoteOwner).toBe(owner);
    expect(run.pair.decode.kinds()).toEqual(["stage", "decode"]);
    expect(run.pair.render.kinds()).toEqual(["stage", "commands", "show"]);

    const retry = run.h.call<Promise<boolean>>("remoteDisplay");
    expect(run.h.displayButton.disabled).toBe(true);
    selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    expect(show.id).not.toBe(run.showId);
    expect(show.frame).toBe(0);
    run.pair.render.deliver({ kind: "facts", id: run.showId, generation: 7, intent: 5, frame: 0, facts: FACTS });
    expect(domOf(run.vp).remoteWrap.hidden).toBe(true);
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, generation: 7, intent: 6, frame: 0 });
    expect(lastRemoteMessage(run.pair.decode, "decode")).toEqual({ kind: "decode", id: 13, generation: 3,
      frame: 0, study: "2.25.1", series: "2.25.2", instance: "2.25.3" });
    settleRemoteFrame(run, 0, 6, 40, 1);
    expect(await retry).toBe(true);
    expect(run.vp.remoteDisplayed).toBe(true);
    expect(run.provider.takes).toBe(1);
    expect(run.pair.decode.kinds()).toEqual(["stage", "decode", "decode"]);
  });

  it("keeps the prior committed frame and uses a new show identity for a settled Display retry", async () => {
    const run = await coldFrameOne();
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    const facts = owner.publishedFacts;
    const wrapper = domOf(run.vp).remoteWrap;
    const canvas = wrapper.children[0];
    run.pair.decode.deliver({ kind: "status", id: 13, ok: false, code: "reconstruction-busy" });
    expect(run.h.displayButton.disabled).toBe(false);
    expect(owner.publishedFrame).toBe(0);
    expect(owner.publishedFacts).toBe(facts);
    expect(wrapper.children[0]).toBe(canvas);
    expect(wrapper.hidden).toBe(false);

    const retry = run.h.call<Promise<boolean>>("remoteDisplay");
    selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    expect(show).toMatchObject({ frame: 1, generation: 7 });
    expect(show.id).not.toBe(run.frameShow.id);
    run.pair.decode.deliver({ kind: "status", id: 13, ok: false, code: "reconstruction-busy" });
    expect(run.h.displayButton.disabled).toBe(true);
    expect(owner.publishedFacts).toBe(facts);
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, generation: 7, intent: 7, frame: 1 });
    expect(lastRemoteMessage(run.pair.decode, "decode")).toMatchObject({ id: 15, generation: 3, frame: 1 });
    settleRemoteFrame(run, 1, 7, 2000, 2);
    expect(await retry).toBe(true);
    expect(owner.publishedFrame).toBe(1);
    expect(wrapper.children[0]).toBe(canvas);
    expect(run.provider.takes).toBe(1);
  });

  it.each(["local", "replacement", "replacement during retry"] as const)("releases an initial Busy on %s supersession", async (kind) => {
    const run = await decoding();
    run.pair.decode.deliver({ kind: "status", id: run.oddId, ok: false, code: "reconstruction-busy" });
    expect(await run.work).toBe(false);
    expect(run.h.displayButton.disabled).toBe(false);

    if (kind === "local") {
      expect(run.h.call("remoteLocalAction", run.vp)).toBe(true);
      expect(run.h.displayButton.disabled).toBe(true);
    } else {
      const retry = kind === "replacement during retry" ? run.h.call<Promise<boolean>>("remoteDisplay") : null;
      const replacement = { ...META, identity: { ...META.identity, instanceUid: "2.25.4" } };
      const fetch = vi.fn(async () => replacement);
      Object.assign(run.provider, { fetchSelectedInstance: fetch });
      await run.h.call<Promise<void>>("remoteFetchInstance", "2.25.1", "2.25.2", "2.25.4");
      if (retry) expect(await retry).toBe(false);
      expect(fetch).toHaveBeenCalledOnce();
      expect(run.h.context.remoteStagedMeta).toBe(replacement);
      expect(run.h.displayButton.disabled).toBe(false);
    }
    expect(run.h.context.remoteOwner).toBeNull();
    expect(domOf(run.vp).remoteWrap.hidden).toBe(true);
    expect(run.pair.decode.first("release")?.generation).toBe(3);
    expect(run.pair.render.first("release")?.generation).toBe(7);
    const prior = run.h.state.textContent;
    run.pair.decode.deliver({ kind: "status", id: run.oddId, ok: false, code: "reconstruction-busy" });
    expect(run.h.state.textContent).toBe(prior);
  });
});

describe("single-use facts authority and presentation publication barrier", () => {
  it("posts no settle for refused presentation, keeps old publication and accepts a qualified retry", async () => {
    const run = await coldFrameOne();
    const before = run.pair.render.kinds().filter(kind => kind === "settle").length;
    run.pair.render.deliver({ kind: "facts", id: run.frameShow.id, generation: 7, intent: 6, frame: 1,
      facts: { ...FACTS, frames: 2, windowCenter: 2000 } });
    for (const callback of run.h.raf.splice(0)) callback();
    const command = lastRemoteMessage(run.pair.render, "commands");
    // The logical choice commits at SEND, independently of publication ACK.
    expect((run.h.context.remoteOwner as Record<string, unknown>).remoteWindow).toEqual({ center: 2000, width: 400, fn: "linear" });
    run.pair.render.deliver({ kind: "status", id: command.id, ok: false, code: "InvalidValue" });
    const settles = run.pair.render.messages.filter(value => (value as { kind?: string }).kind === "settle");
    const oldSettle = settles.length > before ? settles.at(-1) as Record<string, unknown> : null;
    // An old implementation already emitted this unsafe settle. Its reply
    // demonstrates the wrong publication, while the repaired page emits none.
    if (oldSettle) run.pair.render.deliver({ kind: "status", id: oldSettle.id, ok: true, generation: 7, intent: 6, published: 1 });
    expect(settles).toHaveLength(before);
    expect((run.h.context.remoteOwner as Record<string, unknown>).publishedFrame).toBe(0);
    expect((run.h.context.counter as { textContent: string }).textContent).toBe("1 / 2 remote");
    expect(run.h.state.textContent).toBe("The remote presentation could not be applied.");
    expect(domOf(run.vp).remoteWrap.hidden).toBe(false);
    run.h.call("remoteSelectFrame", run.vp, 1);
    selectBeforeShow(run.h, run.pair);
    settleRemoteFrame(run, 1, 7, 2000, 2, "resident");
    expect((run.h.context.remoteOwner as Record<string, unknown>).publishedFrame).toBe(1);
  });

  it("does not reuse a consumed same-job facts record after successful publication", async () => {
    const run = await published({ fixtureFrames: 2 });
    const before = run.pair.render.messages.length;
    run.pair.render.deliver({ kind: "facts", id: run.showId, generation: 7, intent: 5, frame: 0,
      facts: { ...FACTS, frames: 2, windowCenter: 2000 } });
    expect(run.pair.batch).toBeNull();
    for (const callback of run.h.raf.splice(0)) callback();
    expect(run.pair.render.messages.length).toBe(before);
    expect((run.h.context.remoteOwner as Record<string, unknown>).remoteWindow).toEqual({ center: 40, width: 400, fn: "linear" });
  });

  it("does not revive terminal decode or render refusals with late same-job facts", async () => {
    for (const origin of ["decode", "render"]) {
      const run = await coldFrameOne();
      if (origin === "decode") run.pair.decode.deliver({ kind: "status", id: 13, ok: false, code: "InvalidValue" });
      else run.pair.render.deliver({ kind: "status", id: run.frameShow.id, ok: false, code: "Selection" });
      const status = run.h.state.textContent, before = run.pair.render.messages.length;
      run.pair.render.deliver({ kind: "facts", id: run.frameShow.id, generation: 7, intent: 6, frame: 1,
        facts: { ...FACTS, frames: 2, windowCenter: 2000 } });
      expect(run.pair.batch).toBeNull();
      for (const callback of run.h.raf.splice(0)) callback();
      expect(run.pair.render.messages.length).toBe(before);
      expect(run.h.state.textContent).toBe(status);
      expect((run.h.context.remoteOwner as Record<string, unknown>).publishedFrame).toBe(0);
    }
  });

  it("cannot clear a same-target retry's selection wait through its retired predecessor's facts", async () => {
    const run = await coldFrameOne();
    run.pair.decode.deliver({ kind: "status", id: 13, ok: false, code: "InvalidValue" });
    run.h.call("remoteSelectFrame", run.vp, 1);
    for (const callback of run.h.raf.splice(0)) callback();
    const selection = lastRemoteMessage(run.pair.render, "commands");
    expect(run.pair.showBusy).toBe(true);
    run.pair.render.deliver({ kind: "facts", id: run.frameShow.id, generation: 7, intent: 6, frame: 1,
      facts: { ...FACTS, frames: 2, windowCenter: 2000 } });
    expect(run.pair.showBusy).toBe(true);
    expect(run.pair.batch).toBeNull();
    run.pair.render.deliver({ kind: "status", id: selection.id, ok: true, generation: 7, intent: 6 });
    const show = lastRemoteMessage(run.pair.render, "show");
    expect(show.id).not.toBe(run.frameShow.id);
    expect(show.frame).toBe(1);
  });
});

// F-246, the D5 rows the lead amendment assigns here: the page's
// interpolation generation paired with the remote source generation, the
// generation-tagged error restore, the old failure racing a newer intent,
// and the retryable refusal that is retried rather than failing the owner.
describe("the interpolation selector's remote trial and its refusals", () => {
  /** Dispatches one selector choice through the real queue and RAF flush. */
  function chooseAndFlush(run: Awaited<ReturnType<typeof published>>, mode: number) {
    run.h.call("remoteChooseInterpolation", run.vp, mode);
    for (const callback of run.h.raf.splice(0)) callback();
    return lastRemoteMessage(run.pair.render, "commands");
  }

  it("commits the dispatched trial at send and keeps the selector over the prior pixels", async () => {
    const run = await published();
    expect((run.vp as Record<string, unknown>).interpolation).toBe(0);
    const trial = chooseAndFlush(run, 1);
    expect(trial.interpolation).toBe(1);
    expect(trial.interpolationGeneration).toBe(1);
    expect((run.h.context.remoteOwner as Record<string, unknown>).interpSent)
      .toEqual({ mode: 1, generation: 1 });
    expect((run.h.context.remoteOwner as Record<string, unknown>).interpPending).toBeNull();
    // The send commits the intent: the committed mode is the dispatched one
    // while the worker still shows the prior pixels, and the owner is not
    // failed, so the state line keeps the shown sentence.
    expect((run.vp as Record<string, unknown>).interpolation).toBe(1);
    expect(run.h.state.textContent).toBe("Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.");
  });

  it("restores the selector from a terminal refusal only while that trial is the newest intent", async () => {
    const run = await published();
    const trial = chooseAndFlush(run, 1);
    expect((run.vp as Record<string, unknown>).interpolation).toBe(1);
    run.pair.render.deliver({ kind: "status", id: trial.id, ok: false, code: "cpu raster refused",
      interpolationGeneration: 1, previousInterpolation: 0 });
    // The failed generation is still the newest intent, so the page
    // restores the worker's own previous mode and cancels the trial.
    expect((run.vp as Record<string, unknown>).interpolation).toBe(0);
    expect((run.h.context.remoteOwner as Record<string, unknown>).interpSent).toBeNull();
    expect((run.h.context.remoteOwner as Record<string, unknown>).interpPending).toBeNull();
    expect(run.h.state.textContent).toBe("The remote presentation could not be applied.");
  });

  it("never rolls the selector back to an old failure's mode after a newer intent", async () => {
    const run = await published();
    const first = chooseAndFlush(run, 1);
    const newer = chooseAndFlush(run, 1);
    expect(newer.interpolationGeneration).toBe(2);
    expect((run.h.context.remoteOwner as Record<string, unknown>).interpSent)
      .toEqual({ mode: 1, generation: 2 });
    // The first batch's terminal refusal names the old trial's generation.
    // The newer choice's epoch already deleted the old batch's pending
    // entry, so the failure never reaches the restore handler, and the
    // generation comparison beside the restore is defence. The page
    // restores nothing and the newer trial's mode stays committed.
    run.pair.render.deliver({ kind: "status", id: first.id, ok: false, code: "cpu raster refused",
      interpolationGeneration: 1, previousInterpolation: 0 });
    expect((run.vp as Record<string, unknown>).interpolation).toBe(1);
    expect((run.h.context.remoteOwner as Record<string, unknown>).interpSent)
      .toEqual({ mode: 1, generation: 2 });
  });

  it("retries a retryable refusal with the same trial instead of failing the owner", async () => {
    const run = await published();
    const trial = chooseAndFlush(run, 1);
    const settled = run.pair.render.kinds().filter(kind => kind === "settle").length;
    run.pair.render.deliver({ kind: "status", id: trial.id, ok: false, code: "canvas blit failed",
      interpolationGeneration: 1 });
    // The retryable refusal names the generation alone: the worker kept the
    // trial and the prior pixels, so the page keeps the committed intent
    // and re-queues that same trial, and the owner is not failed.
    expect((run.vp as Record<string, unknown>).interpolation).toBe(1);
    expect((run.h.context.remoteOwner as Record<string, unknown>).interpSent).toBeNull();
    expect((run.h.context.remoteOwner as Record<string, unknown>).interpPending)
      .toEqual({ mode: 1, generation: 1 });
    expect((run.h.context.remoteOwner as Record<string, unknown>).frameFailed).toBe(false);
    expect(run.h.state.textContent)
      .toBe("Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.");
    for (const callback of run.h.raf.splice(0)) callback();
    const retry = lastRemoteMessage(run.pair.render, "commands");
    expect(retry.interpolation).toBe(1);
    expect(retry.interpolationGeneration).toBe(1);
    expect((run.h.context.remoteOwner as Record<string, unknown>).interpSent)
      .toEqual({ mode: 1, generation: 1 });
    // The successful retry publishes: the qualified status proceeds through
    // the existing settle, and the canvas and selected intent agree.
    run.pair.render.deliver({ kind: "status", id: retry.id, ok: true,
      generation: retry.generation, intent: retry.intent });
    run.pair.render.deliver({ kind: "status", id: lastRemoteMessage(run.pair.render, "settle")!.id,
      ok: true, published: 0, generation: retry.generation, intent: retry.intent });
    expect((run.h.context.remoteOwner as Record<string, unknown>).publishedFrame).toBe(0);
    expect(run.pair.render.kinds().filter(kind => kind === "settle").length).toBe(settled + 1);
    expect(run.h.state.textContent).toBe("Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.");
  });
});

// Review D1. The remote route draws no overlay plane and no shutter, and
// nothing on the remote route produces the presentation mask facts yet, so
// the page cannot tell a masked frame from an unmasked one. Every remote
// image frame therefore names the gap on the cell's own corner notice, the
// same .overlay.br element and assignText mechanism the drawn frame's
// refused-mask corner notice uses, with a mask declared or without one.
// The status line stays F-202's own sentence, by exact equality.
describe("the remote frame's presentation notice", () => {
  const REFUSED = "The overlay and shutter could not be read: mask.";
  const ABSENT = "The shutter presentation value is absent.";
  const SHOWN = "Showing the remote frame. Local tools are unavailable on it. Show local returns the local image.";

  it("shows no notice when the drawn frame's mask applied with nothing wrong", async () => {
    const run = await published({ fixtureFacts: { presentation: "none" } });
    expect(domOf(run.vp).corners.br.textContent).toBe("");
    expect(run.h.state.textContent).toBe(SHOWN);
  });

  it("names a refused mask on the corner notice", async () => {
    const run = await published({ fixtureFacts: { presentation: "refused-mask" } });
    expect(domOf(run.vp).corners.br.textContent).toBe(REFUSED);
    expect(domOf(run.vp).corners.br.hidden).toBe(false);
    expect(run.h.state.textContent).toBe(SHOWN);
  });

  it("names the absent shutter presentation value on the corner notice", async () => {
    const run = await published({ fixtureFacts: { presentation: "absent-value" } });
    expect(domOf(run.vp).corners.br.textContent).toBe(ABSENT);
    expect(domOf(run.vp).corners.br.hidden).toBe(false);
    expect(run.h.state.textContent).toBe(SHOWN);
  });

  it("names the reader's unnamed refusal with its own token and sentence", async () => {
    // Review pass 1, S4. Code 8 is the reader's refusal with a reason the
    // vocabulary does not name, its own token, never the session's refused
    // wire token.
    const run = await published({ fixtureFacts: { presentation: "refused-reader" } });
    expect(domOf(run.vp).corners.br.textContent)
      .toBe("The overlay and shutter could not be read: reader.");
  });

  it("names a stale mask accept with its own sentence", async () => {
    // Review pass 1, S4. A stale accept is not a mask refusal, so it names
    // its own token and its own sentence.
    const run = await published({ fixtureFacts: { presentation: "stale-mask" } });
    expect(domOf(run.vp).corners.br.textContent)
      .toBe("The frame changed before its mask was accepted.");
    expect(domOf(run.vp).corners.br.hidden).toBe(false);
    expect(run.h.state.textContent).toBe(SHOWN);
  });

  it("names a length refusal with its own sentence", async () => {
    // Review pass 2, N4. A length mismatch is not a stale accept, so it
    // names its own token and its own sentence, never the stale one.
    const run = await published({ fixtureFacts: { presentation: "wrong-length" } });
    expect(domOf(run.vp).corners.br.textContent)
      .toBe("The overlay mask was not the length the session expected.");
    expect(domOf(run.vp).corners.br.hidden).toBe(false);
    expect(run.h.state.textContent).toBe(SHOWN);
  });

  it("shows no notice when the facts carry no token at all", async () => {
    const run = await published({});
    expect(domOf(run.vp).corners.br.textContent).toBe("");
  });

  it("clears the notice when the cell returns to local", async () => {
    const run = await published({ fixtureFacts: { presentation: "refused-mask" } });
    expect(domOf(run.vp).corners.br.textContent).toBe(REFUSED);
    run.h.call("remoteRelease");
    expect(run.vp.remoteDisplayed).toBe(false);
    // The local corner writer owns the corner again, so the released text
    // is whatever the local image's own corner line says, never the notice.
    expect(domOf(run.vp).corners.br.textContent).not.toBe(REFUSED);
    expect(domOf(run.vp).corners.br.hidden).toBe(false);
    expect(run.h.state.textContent).toBe("The DICOMweb panel is idle.");
  });

  it("queues the flag-only mask batch and repaints the corner when the overlay toggle is pressed", async () => {
    const run = await published({ fixtureFacts: { presentation: "refused-mask" } });
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    run.h.context.showPresentationMask = true;
    click(run, "toggle-overlays");
    expect(run.h.context.showPresentationMask).toBe(false);
    for (const callback of run.h.raf.splice(0)) callback();
    // The flag-only form: an empty command buffer with the mask flag
    // beside it, on the frame the owner shows, and no status line.
    const batch = lastRemoteMessage(run.pair.render, "commands") as Record<string, unknown>;
    expect(batch.mask).toBe(0);
    expect((batch.buffer as ArrayBuffer).byteLength).toBe(0);
    expect(batch.frame).toBe(owner.frame);
    expect(run.h.state.textContent).toBe(SHOWN);
    // The corner repaints from the facts' own token, not from the toggle.
    expect(domOf(run.vp).corners.br.textContent).toBe(REFUSED);
  });
});

// The page cannot import Rust, so remoteIccKindName keeps its own table of
// the sixteen ICC kind names, keyed by the record's icc_kind column. The
// normative table is read_profile's IccError match in the folder viewer's
// own Rust source, examples/folder-viewer/src/colour.rs, whose kinds the
// decode side restates as the icc_kinds codes in
// crates/ocelli-wasm/src/remote.rs. The browser case reads three kinds
// only, so this test reads the Rust table from its source file and pins
// the page's table entry by entry, in order, so a drift in any of the
// sixteen goes red.
describe("the remote ICC kind table against the Rust classification", () => {
  it("names all sixteen kinds in read_profile's order, entry by entry", () => {
    const rust = readFileSync(new URL("./colour.rs", import.meta.url), "utf8");
    const from = rust.indexOf("let kind = match error {");
    const to = rust.indexOf("(IccStatus::NotApplied(kind), None)");
    expect(from).toBeGreaterThan(0);
    expect(to).toBeGreaterThan(from);
    const names = [...rust.slice(from, to).matchAll(/=>\s*"([^"]+)"/g)].map(match => match[1]);
    expect(names).toHaveLength(16);
    const h = page(["remoteIccKindName"]);
    expect(h.call("remoteIccKindName", 0)).toBe("");
    names.forEach((name, index) => {
      expect(h.call("remoteIccKindName", index + 1)).toBe(name);
    });
    // Outside the table the function reads undefined, and the local
    // sentence's own fallback names that unsupported.
    expect(h.call("remoteIccKindName", 17)).toBeUndefined();
  });
});


describe("remote activation retires only the local one-to-one mode", () => {
  async function finish(run: Awaited<ReturnType<typeof decoding>>) {
    run.pair.render.deliver({ kind: "facts", id: run.showId, frame: 0,
      facts: { ...FACTS }, intent: 5, generation: 7, via: "decode" });
    for (const callback of run.h.raf.splice(0)) callback();
    acknowledgePresentation(run);
    const settle = lastRemoteMessage(run.pair.render, "settle");
    run.pair.render.deliver({ kind: "status", id: settle.id, ok: true,
      published: 0, intent: 5, generation: 7 });
    expect(await run.work).toBe(true);
  }

  it("fits a former one-to-one cell before activation without cancelling Display or copying linked zoom", async () => {
    const run = await decoding();
    const other = fixtureViewport({ cell: 1, zoomMode: "one", scale: 3, panX: 19 });
    (run.h.context.viewports as unknown[]).push(other);
    Object.assign(run.vp, { zoomMode: "one", rotation: 90, flipH: true, flipV: true,
      overrideWindow: { center: 40, width: 400 }, viewIndex: 0 });
    const local = { rotation: run.vp.rotation, flipH: run.vp.flipH, flipV: run.vp.flipV,
      window: run.vp.overrideWindow, viewIndex: run.vp.viewIndex };
    const layout = vi.fn((vp: Record<string, unknown>) => {
      expect(vp).toBe(run.vp);
      expect(vp.remoteDisplayed).toBe(false);
      expect(vp.zoomMode).toBe("fit");
    });
    run.h.context.layoutViewport = layout;
    await finish(run);
    expect(run.vp.zoomMode).toBe("fit");
    expect(layout).toHaveBeenCalledOnce();
    expect(run.h.context.copyZoom).not.toHaveBeenCalled();
    expect(other.zoomMode).toBe("one"); expect(other.scale).toBe(3); expect(other.panX).toBe(19);
    expect({ rotation: run.vp.rotation, flipH: run.vp.flipH, flipV: run.vp.flipV,
      window: run.vp.overrideWindow, viewIndex: run.vp.viewIndex }).toEqual(local);
    expect(run.provider.released).toBe(0);
    expect(run.pair.decode.kinds()).not.toContain("release");
    run.h.call("showRemoteFrame", run.vp);
    expect(layout).toHaveBeenCalledOnce();
  });

  it("keeps a free local camera intact during first activation", async () => {
    const run = await decoding();
    const camera = { zoomMode: "free", scale: 2, panX: 17, panY: -9, rotation: 90, flipH: true, flipV: false };
    Object.assign(run.vp, camera);
    await finish(run);
    for (const [key, value] of Object.entries(camera)) expect(run.vp[key]).toBe(value);
    expect(run.h.context.layoutViewport).not.toHaveBeenCalled();
    expect(run.h.context.copyZoom).not.toHaveBeenCalled();
  });

  it("keeps ordinary Fit gated and propagating through its existing local caller", () => {
    const vp = fixtureViewport({ zoomMode: "free" });
    const local = vi.fn(() => true), layout = vi.fn(), copy = vi.fn();
    const h = page(["fitView"], { remoteLocalAction: local, layoutViewport: layout, copyZoom: copy });
    h.call("fitView", vp);
    expect(local).toHaveBeenCalledExactlyOnceWith(vp);
    expect(layout).toHaveBeenCalledExactlyOnceWith(vp);
    expect(copy).toHaveBeenCalledExactlyOnceWith(vp);
    expect(vp.zoomMode).toBe("fit");
    local.mockReturnValue(false); vp.zoomMode = "one";
    h.call("fitView", vp);
    expect(vp.zoomMode).toBe("one"); expect(layout).toHaveBeenCalledOnce(); expect(copy).toHaveBeenCalledOnce();
  });
});


describe("same-frame choice and new-source camera ownership", () => {
  it("retires a held command ACK as soon as a newer same-frame choice queues", async () => {
    const run = await published(); const owner = run.h.context.remoteOwner as Record<string, unknown>;
    const before = run.pair.render.kinds().filter(kind => kind === "settle").length;
    run.h.call("remoteQueueBatch", run.pair, owner,
      [{ kind: "SetWindow", centre: 100, width: 400, function: "linear" }], { center: 100, width: 400, fn: "linear" });
    for (const callback of run.h.raf.splice(0)) callback();
    const old = lastRemoteMessage(run.pair.render, "commands");
    run.h.call("remoteQueueBatch", run.pair, owner,
      [{ kind: "SetWindow", centre: 200, width: 400, function: "linear" }], { center: 200, width: 400, fn: "linear" });
    expect(owner.remoteWindow).toEqual({ center: 100, width: 400, fn: "linear" });
    run.pair.render.deliver({ kind: "status", id: old.id, ok: true, generation: 7, intent: 5 });
    expect(run.pair.render.kinds().filter(kind => kind === "settle")).toHaveLength(before);
    for (const callback of run.h.raf.splice(0)) callback();
    const current = lastRemoteMessage(run.pair.render, "commands");
    expect(owner.remoteWindow).toEqual({ center: 200, width: 400, fn: "linear" });
    run.pair.render.deliver({ kind: "status", id: current.id, ok: true, generation: 7, intent: 5 });
    expect(run.pair.render.kinds().filter(kind => kind === "settle")).toHaveLength(before + 1);
  });

  it("does not publish a held original settle after a newer choice queues in the same job", async () => {
    const run = await decoding(); const owner = run.h.context.remoteOwner as Record<string, unknown>;
    run.pair.render.deliver({ kind: "facts", id: run.showId, frame: 0, facts: { ...FACTS }, intent: 5, generation: 7, via: "decode" });
    for (const callback of run.h.raf.splice(0)) callback();
    acknowledgePresentation(run);
    const old = lastRemoteMessage(run.pair.render, "settle");
    let completed = false; void run.work.then(() => { completed = true; });
    run.h.call("remoteQueueBatch", run.pair, owner,
      [{ kind: "SetWindow", centre: 200, width: 400, function: "linear" }], { center: 200, width: 400, fn: "linear" });
    run.pair.render.deliver({ kind: "status", id: old.id, ok: true, generation: 7, intent: 5, published: 0 });
    await Promise.resolve();
    expect(owner.publishedFrame).toBeNull(); expect(run.vp.remoteDisplayed).toBe(false); expect(completed).toBe(false);
    for (const callback of run.h.raf.splice(0)) callback();
    acknowledgePresentation(run);
    const current = lastRemoteMessage(run.pair.render, "settle");
    run.pair.render.deliver({ kind: "status", id: current.id, ok: true, generation: 7, intent: 5, published: 0 });
    expect(await run.work).toBe(true); expect(run.vp.remoteDisplayed).toBe(true);
  });

  it("retries a refused same-frame choice and sends reset commands only for a new source", async () => {
    const run = await published({ fixtureFrames: 2 }); const owner = run.h.context.remoteOwner as Record<string, unknown>;
    const initial = run.pair.render.messages.filter(message => (message as { kind?: string }).kind === "commands").at(-1) as Record<string, unknown>;
    expect(new Uint8Array(initial.buffer as ArrayBuffer)).toEqual(replayGold());
    run.h.call("remoteQueueBatch", run.pair, owner,
      [{ kind: "SetWindow", centre: 100, width: 400, function: "linear" }], { center: 100, width: 400, fn: "linear" });
    for (const callback of run.h.raf.splice(0)) callback();
    const refused = lastRemoteMessage(run.pair.render, "commands");
    run.pair.render.deliver({ kind: "status", id: refused.id, ok: false, code: "CommitRefused" });
    run.h.call("remoteQueueBatch", run.pair, owner,
      [{ kind: "SetWindow", centre: 200, width: 400, function: "linear" }], { center: 200, width: 400, fn: "linear" });
    for (const callback of run.h.raf.splice(0)) callback();
    const before = run.pair.render.kinds().filter(kind => kind === "settle").length;
    acknowledgePresentation(run);
    expect(run.pair.render.kinds().filter(kind => kind === "settle")).toHaveLength(before + 1);
    run.h.call("remoteSelectFrame", run.vp, 1); selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, generation: 7, intent: 6, frame: 1 });
    settleRemoteFrame(run, 1, 6, 2000, 2);
  });
});


it("resets a reused worker source after accepted rotation/flips while same-source stepping preserves them", async () => {
  const run = await published({ fixtureFrames: 2 }); const oldOwner = run.h.context.remoteOwner as Record<string, unknown>;
  click(run, "rotate"); click(run, "flip-h"); click(run, "flip-v");
  for (const callback of run.h.raf.splice(0)) callback();
  const rotated = lastRemoteMessage(run.pair.render, "commands");
  expect(new Uint8Array(rotated.buffer as ArrayBuffer)).toEqual(replayGold({ rotation: Math.PI / 2, flipH: true, flipV: true }));
  acknowledgePresentation(run);
  const rotatedSettle = lastRemoteMessage(run.pair.render, "settle");
  run.pair.render.deliver({ kind: "status", id: rotatedSettle.id, ok: true, published: 0, generation: 7, intent: 5 });
  run.h.call("remoteSelectFrame", run.vp, 1); selectBeforeShow(run.h, run.pair);
  const showOne = lastRemoteMessage(run.pair.render, "show");
  run.pair.render.deliver({ kind: "status", id: showOne.id, ok: true, resident: false, frame: 1, generation: 7, intent: 6 });
  // Stepping fits at the retained angle and retains both flips.
  settleRemoteFrame(run, 1, 6, 2000, 2, "decode", { rotation: Math.PI / 2, fitRotation: Math.PI / 2, flipH: true, flipV: true });
  run.h.call("remoteRelease");
  expect(oldOwner.choice).toBeNull();
  run.h.context.remoteStagedMeta = META;
  run.h.context.loadLibrary = async () => ({ packCommands });
  const work = run.h.call<Promise<boolean>>("remoteDisplay");
  await vi.waitFor(() => {
    if (!run.h.context.remoteOwner) throw new Error("new source owner not installed yet");
    expect(run.h.context.remoteOwner).not.toBe(oldOwner);
  });
  expect(run.h.pair()).toBe(run.pair);
  const stage = lastRemoteMessage(run.pair.decode, "stage");
  expect(stage).not.toHaveProperty("port");
  run.pair.decode.deliver({ kind: "status", id: stage.id, ok: true, staged: true, sourceKind: 0, presets: [], frames: 1, generation: 4 });
  const renderStage = lastRemoteMessage(run.pair.render, "stage");
  expect(renderStage).not.toHaveProperty("canvas"); expect(renderStage).not.toHaveProperty("port");
  run.pair.render.deliver({ kind: "status", id: renderStage.id, ok: true, bound: true, staged: true, generation: 8, intent: 9 });
  selectBeforeShow(run.h, run.pair);
  const show = lastRemoteMessage(run.pair.render, "show");
  run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, frame: 0, generation: 8, intent: 10 });
  run.pair.render.deliver({ kind: "facts", id: show.id, frame: 0, facts: { ...FACTS }, generation: 8, intent: 10, via: "decode" });
  for (const callback of run.h.raf.splice(0)) callback();
  const reset = lastRemoteMessage(run.pair.render, "commands");
  expect(new Uint8Array(reset.buffer as ArrayBuffer)).toEqual(replayGold());
  acknowledgePresentation(run);
  const settle = lastRemoteMessage(run.pair.render, "settle");
  run.pair.render.deliver({ kind: "status", id: settle.id, ok: true, published: 0, generation: 8, intent: 10 });
  expect(await work).toBe(true);
});


function replayGold(values: { rotation?: number; fitRotation?: number; flipH?: boolean; flipV?: boolean;
  zoom?: number; panX?: number; panY?: number; centre?: number; invert?: "identity" | "inverse"; colour?: boolean; voiLut?: boolean; width?: number; fn?: "linear" | "linear_exact" | "sigmoid"; preset?: "bone" | "lung" | "soft_tissue"; columns?: number; rows?: number } = {}): Uint8Array {
  return packCommands(1, [
    { kind: "Rotate", radians: values.fitRotation ?? 0 },
    { kind: "FlipHorizontal", enabled: values.flipH ?? false }, { kind: "FlipVertical", enabled: values.flipV ?? false },
    { kind: "Fit", width: 400, height: 300, columns: values.columns ?? 4, rows: values.rows ?? 1 },
    { kind: "Rotate", radians: values.rotation ?? 0 }, { kind: "Zoom", factor: values.zoom ?? 1 },
    { kind: "Pan", x: values.panX ?? 0, y: values.panY ?? 0 },
    ...(values.colour ? [] : [
      // F-300. A VOI LUT frame's batches carry no window command.
      ...(values.voiLut ? [] : values.preset ? [{ kind: "ApplyPreset" as const, preset: values.preset }]
        : [{ kind: "SetWindow" as const, centre: values.centre ?? 40, width: values.width ?? 400, function: values.fn ?? "linear" as const }]),
      { kind: "SetInvert" as const, invert: values.invert ?? "identity" },
    ]),
  ]);
}

function click(run: Pick<Awaited<ReturnType<typeof published>>, "h">, id: string): void {
  const document = run.h.context.document as { getElementById(id: string): FakeNode };
  document.getElementById(id).click();
}

// Review pass 1, D3. The overlay toggle's queued batch must keep the
// owner's remote window, must not be dropped during a frame step, and must
// not overwrite a pending camera replay.
describe("the overlay toggle's queued batch", () => {
  it("keeps the owner's remote window through the toggle's flush", async () => {
    const run = await published({});
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    expect(owner.remoteWindow).toEqual({ center: 40, width: 400, fn: "linear" });
    run.h.context.showPresentationMask = true;
    click(run, "toggle-overlays");
    for (const callback of run.h.raf.splice(0)) callback();
    // The toggle batch is not a full replay, so its flush must write the
    // window the drag would use, never a null that a later W/L drag
    // refuses.
    expect(owner.remoteWindow).toEqual({ center: 40, width: 400, fn: "linear" });
  });

  it("rides the frame step's own replay instead of being dropped", async () => {
    const run = await published({ fixtureFrames: 3 });
    run.h.context.showPresentationMask = true;
    // A frame step is mid flight: the selection is queued, not yet ACKed.
    run.h.call("remoteSelectFrame", run.vp, 1);
    const during = run.pair.render.messages.length;
    click(run, "toggle-overlays");
    // A press during a frame step queues nothing of its own.
    expect(run.pair.render.messages.length).toBe(during);
    for (const callback of run.h.raf.splice(0)) callback();
    const selection = lastRemoteMessage(run.pair.render, "commands");
    expect(selection.mask).toBeUndefined();
    run.pair.render.deliver({ kind: "status", id: selection.id, ok: true, generation: 7, intent: 5 });
    const show = lastRemoteMessage(run.pair.render, "show");
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false,
      frame: 1, intent: 6, generation: 7 });
    run.pair.render.deliver({ kind: "facts", id: show.id, frame: 1, generation: 7, intent: 6,
      facts: { ...FACTS, frames: 3 }, via: "decode" });
    for (const callback of run.h.raf.splice(0)) callback();
    const replay = lastRemoteMessage(run.pair.render, "commands");
    expect(replay.frame).toBe(1);
    expect((replay.buffer as ArrayBuffer).byteLength).toBeGreaterThan(0);
    // The pressed flag reaches the worker on the step's own replay, so the
    // page and the session never disagree.
    expect(replay.mask).toBe(0);
  });

  it("folds the flag into a pending camera replay instead of replacing it", async () => {
    const run = await published({});
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    run.h.context.showPresentationMask = true;
    run.h.call("remoteViewAction", run.vp, "rotate");
    const replay = run.pair.batch as Record<string, unknown> | null;
    expect(replay).not.toBeNull();
    const replayWindow = replay!.remoteWindow;
    click(run, "toggle-overlays");
    // The same batch object survives, now carrying the flag beside its
    // camera commands.
    expect(run.pair.batch).toBe(replay);
    expect(replay!.mask).toBe(0);
    const before = run.pair.render.messages.length;
    for (const callback of run.h.raf.splice(0)) callback();
    const posted = run.pair.render.messages.slice(before)
      .filter((m) => (m as Record<string, unknown>).kind === "commands") as Array<Record<string, unknown>>;
    expect(posted).toHaveLength(1);
    expect(posted[0]!.mask).toBe(0);
    expect(((posted[0] as Record<string, unknown>).buffer as ArrayBuffer).byteLength)
      .toBeGreaterThan(0);
    expect(owner.remoteWindow).toEqual(replayWindow);
  });
});

// Review pass 2, D1. The page's flag must reach the render worker even
// when no toggle press is pending: on the activating stage, and on every
// remote frame's first replay. Otherwise a session whose owner pressed
// the toggle before Display starts with the worker's default and draws
// the opposite mask state from the toolbar.
describe("the page's mask flag reaches the worker without a press", () => {
  it("carries the flag on the stage message and the first replay after a local toggle-off", async () => {
    // Toggle off locally, then Display: the fresh pair's stage and the
    // first frame's initial presentation replay both carry mask 0, so the
    // remote frame draws unmasked while the toolbar reads off.
    const run = await published({ showPresentationMask: false });
    const stage = run.pair.render.messages[0] as Record<string, unknown>;
    expect(stage.kind).toBe("stage");
    expect(stage.mask).toBe(0);
    const replay = run.pair.render.messages[3] as Record<string, unknown>;
    expect(replay.kind).toBe("commands");
    expect(replay.frame).toBe(0);
    expect(replay.mask).toBe(0);
  });

  it("keeps the flag through a Show local round trip on the reused pair", async () => {
    // The remote cell shows with the flag off, Show local, then toggle on
    // while the local study owns the cell: nothing is sent to the idle
    // pair. Display again on the reused pair: its stage and first replay
    // carry the page's on flag, so the remote frame draws the mask the
    // toolbar reads.
    const first = await published({ showPresentationMask: false });
    first.h.call("remoteRelease");
    click(first, "toggle-overlays");
    expect(first.h.context.showPresentationMask).toBe(true);
    first.h.context.remoteStagedMeta = META;
    first.h.context.loadLibrary = async () => ({ packCommands });
    const work = first.h.call<Promise<boolean>>("remoteDisplay");
    await vi.waitFor(() => { if (!first.h.context.remoteOwner) throw new Error("no owner yet"); });
    const pair = first.h.pair();
    expect(pair).toBe(first.pair);
    const stage = pair.decode.messages[pair.decode.messages.length - 1] as Record<string, unknown>;
    pair.decode.deliver({ kind: "status", id: stage.id, ok: true, staged: true, sourceKind: 0, presets: [], frames: 1, poisoned: false, generation: 4 });
    await vi.waitFor(() => expect(pair.render.kinds().filter((kind) => kind === "stage")).toHaveLength(2));
    const renderStage = pair.render.messages[pair.render.messages.length - 1] as Record<string, unknown>;
    expect(renderStage.kind).toBe("stage");
    expect(renderStage.mask).toBe(1);
    pair.render.deliver({ kind: "status", id: renderStage.id, ok: true, bound: true, staged: true, poisoned: false, generation: 8, intent: 2, dropped: 0 });
    selectBeforeShow(first.h, pair);
    await vi.waitFor(() => expect(pair.render.kinds().filter((kind) => kind === "show")).toHaveLength(2));
    const show = pair.render.messages[pair.render.messages.length - 1] as Record<string, unknown>;
    pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, frame: 0, intent: 6, generation: 8, dropped: 0 });
    await vi.waitFor(() => expect(pair.decode.messages.filter((m) => (m as Record<string, unknown>).kind === "decode")).toHaveLength(2));
    const decode = pair.decode.messages[pair.decode.messages.length - 1] as Record<string, unknown>;
    pair.render.deliver({ kind: "facts", id: show.id, frame: 0, facts: { ...FACTS }, intent: 6, generation: 8, via: "decode" });
    void decode;
    for (const callback of first.h.raf.splice(0)) callback();
    const replay = lastRemoteMessage(pair.render, "commands") as Record<string, unknown>;
    expect(replay.frame).toBe(0);
    expect(replay.mask).toBe(1);
    void work;
  });
});

describe("desired native camera toolbar replay", () => {
  it("preserves the last Fit angle during actual toolbar/key redraw and batches five events once", async () => {
    const run = await published({ modal: { hidden: true }, typingTarget: () => false });
    const local = { rotation: 37, flipH: true, flipV: true, scale: 3, panX: 19, panY: -8 };
    Object.assign(run.vp, local);
    const messages = run.pair.render.messages.length; const decodes = run.pair.decode.messages.length;
    click(run, "rotate");
    run.h.call("onKey", { key: "+", preventDefault: vi.fn() });
    click(run, "flip-h"); click(run, "flip-v"); click(run, "rotate");
    expect(run.h.raf).toHaveLength(1);
    for (const callback of run.h.raf.splice(0)) callback();
    const batch = lastRemoteMessage(run.pair.render, "commands");
    expect(new Uint8Array(batch.buffer as ArrayBuffer)).toEqual(replayGold({ rotation: Math.PI, fitRotation: 0,
      flipH: true, flipV: true, zoom: Math.exp(0.1) }));
    expect(run.pair.render.messages.length).toBe(messages + 1); expect(run.pair.decode.messages.length).toBe(decodes);
    expect(Object.fromEntries(Object.keys(local).map(key => [key, run.vp[key]]))).toEqual(local);
    expect(run.h.context.copyZoom).not.toHaveBeenCalled();
  });

  it("replays the latest sent logical window after atomic refusal and accepts zoom beyond the local clamp", async () => {
    const run = await published(); const owner = run.h.context.remoteOwner as Record<string, unknown>;
    run.h.call("remoteQueueBatch", run.pair, owner,
      [{ kind: "SetWindow", centre: 100, width: 400, function: "linear" }], { center: 100, width: 400, fn: "linear" });
    for (const callback of run.h.raf.splice(0)) callback();
    const refused = lastRemoteMessage(run.pair.render, "commands");
    run.pair.render.deliver({ kind: "status", id: refused.id, ok: false, code: "CommitRefused" });
    run.h.call("zoomCentre", run.vp, 50);
    for (const callback of run.h.raf.splice(0)) callback();
    const retry = lastRemoteMessage(run.pair.render, "commands");
    expect(new Uint8Array(retry.buffer as ArrayBuffer)).toEqual(replayGold({ centre: 100, zoom: 50 }));
    acknowledgePresentation(run);
    expect(lastRemoteMessage(run.pair.render, "settle").frame).toBe(0);
  });

  it("uses queued window candidate without committing before send and Fit records the current angle", async () => {
    const run = await published(); const owner = run.h.context.remoteOwner as Record<string, unknown>;
    click(run, "rotate");
    run.h.call("remoteQueueBatch", run.pair, owner,
      [{ kind: "SetWindow", centre: 200, width: 400, function: "linear" }], { center: 200, width: 400, fn: "linear" });
    click(run, "fit");
    expect(owner.remoteWindow).toEqual({ center: 40, width: 400, fn: "linear" });
    for (const callback of run.h.raf.splice(0)) callback();
    const batch = lastRemoteMessage(run.pair.render, "commands");
    expect(new Uint8Array(batch.buffer as ArrayBuffer)).toEqual(replayGold({ rotation: Math.PI / 2, fitRotation: Math.PI / 2, centre: 200 }));
    expect(owner.remoteWindow).toEqual({ center: 200, width: 400, fn: "linear" });
    click(run, "reset");
    for (const callback of run.h.raf.splice(0)) callback();
    expect(new Uint8Array(lastRemoteMessage(run.pair.render, "commands").buffer as ArrayBuffer)).toEqual(replayGold());
  });

  it("refuses controls during navigation or a native CSS resize without cancelling either owner", async () => {
    const run = await published({ fixtureFrames: 2 });
    const owner = run.h.context.remoteOwner; const count = run.pair.render.messages.length;
    const cell = domOf(run.vp).cell;
    cell.clientWidth = 401;
    click(run, "rotate");
    expect(run.h.state.textContent).toBe("Remote view controls are unavailable until the remote canvas is resized.");
    expect(run.h.raf).toHaveLength(0); expect(run.pair.render.messages.length).toBe(count);
    cell.clientWidth = 400;
    run.h.call("remoteSelectFrame", run.vp, 1);
    click(run, "fit");
    expect(run.h.state.textContent).toBe("Wait for the current remote frame before changing its view.");
    expect(run.h.context.remoteOwner).toBe(owner);
    selectBeforeShow(run.h, run.pair);
    expect(lastRemoteMessage(run.pair.render, "show").frame).toBe(1);
  });
  it("keeps colour initial, redraw and Reset free of Presentation commands", async () => {
    const run = await published({ fixtureFacts: { kind: 1, invert: 1 } });
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    expect(new Uint8Array(lastRemoteMessage(run.pair.render, "commands").buffer as ArrayBuffer)).toEqual(replayGold({ colour: true }));
    expect(owner.remoteWindow).toBeNull();
    click(run, "rotate"); click(run, "flip-h");
    for (const callback of run.h.raf.splice(0)) callback();
    expect(new Uint8Array(lastRemoteMessage(run.pair.render, "commands").buffer as ArrayBuffer)).toEqual(replayGold({ colour: true, rotation: Math.PI / 2, flipH: true }));
    click(run, "reset");
    for (const callback of run.h.raf.splice(0)) callback();
    expect(new Uint8Array(lastRemoteMessage(run.pair.render, "commands").buffer as ArrayBuffer)).toEqual(replayGold({ colour: true }));
    expect(owner.remoteWindow).toBeNull();
  });

  it("Reset restores this mono record's explicit invert without touching local presentation", async () => {
    const run = await published({ fixtureFacts: { invert: 1 } });
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    run.vp.invert = false; run.vp.overrideWindow = { center: -100, width: 10 };
    click(run, "rotate"); click(run, "flip-v"); click(run, "reset");
    for (const callback of run.h.raf.splice(0)) callback();
    expect(new Uint8Array(lastRemoteMessage(run.pair.render, "commands").buffer as ArrayBuffer)).toEqual(replayGold({ invert: "inverse" }));
    expect(owner.remoteWindow).toEqual({ center: 40, width: 400, fn: "linear" });
    expect(run.vp.invert).toBe(false); expect(run.vp.overrideWindow).toEqual({ center: -100, width: 10 });
  });

  it("accepts transformed CSS rectangles but rejects invalid zoom without replacing a queued choice", async () => {
    const run = await published();
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    const cell = domOf(run.vp).cell;
    Object.assign(cell, { getBoundingClientRect: () => ({ left: 100, top: 50, width: 800, height: 600 }) });
    click(run, "rotate"); const choice = owner.choice;
    for (const factor of [0, -1, NaN, Infinity]) run.h.call("zoomCentre", run.vp, factor);
    expect(owner.choice).toBe(choice); expect(run.h.raf).toHaveLength(1);
    for (const callback of run.h.raf.splice(0)) callback();
    expect(new Uint8Array(lastRemoteMessage(run.pair.render, "commands").buffer as ArrayBuffer)).toEqual(replayGold({ rotation: Math.PI / 2 }));
  });

  it("refuses stale intent/generation and busy show without retiring navigation or choice", async () => {
    const run = await published();
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    const pair = run.pair as unknown as Record<string, unknown>;
    const choice = owner.choice; const messages = run.pair.render.messages.length;
    pair.renderIntent = 99; click(run, "fit"); pair.renderIntent = 5;
    pair.renderGeneration = 99; click(run, "rotate"); pair.renderGeneration = 7;
    pair.showBusy = true; click(run, "reset"); pair.showBusy = false;
    expect(run.h.raf).toHaveLength(0); expect(owner.choice).toBe(choice);
    expect(run.pair.render.messages.length).toBe(messages);
    expect(run.h.state.textContent).toBe("Wait for the current remote frame before changing its view.");
    click(run, "fit"); expect(run.h.raf).toHaveLength(1);
  });

});


describe("docked DICOMweb source controls", () => {
  it("opens and closes Source without changing the local viewport", () => {
    const open = vi.fn();
    const vp = fixtureViewport({ rotation: 37, scale: 3 });
    const h = page([], { viewports: [vp], remoteOpenStudies: open });
    const source = (h.context.document as { getElementById(id: string): FakeNode }).getElementById("source-dicomweb");
    source.click();
    expect(h.panel.hidden).toBe(false);
    expect(source.getAttribute("aria-expanded")).toBe("true");
    expect(open).toHaveBeenCalledOnce();
    source.click();
    expect(h.panel.hidden).toBe(true);
    expect(source.getAttribute("aria-expanded")).toBe("false");
    expect(open).toHaveBeenCalledOnce();
    expect(vp).toMatchObject({ remoteDisplayed: false, rotation: 37, scale: 3 });
    expect(h.context.layoutViewport).not.toHaveBeenCalled();
  });

  it("keeps an owned frame's Source open and Show local reachable", async () => {
    const run = await published();
    const source = (run.h.context.document as { getElementById(id: string): FakeNode }).getElementById("source-dicomweb");
    run.h.panel.hidden = true;
    source.setAttribute("aria-expanded", "false");
    run.h.call("showRemoteFrame", run.vp);
    expect(run.h.panel.hidden).toBe(false);
    expect(source.getAttribute("aria-expanded")).toBe("true");
    expect(run.h.localButton.hidden).toBe(false);
    source.click();
    expect(run.h.panel.hidden).toBe(false);
    expect(run.h.state.textContent).toContain("Show local first.");
    run.h.localButton.click();
    expect(run.vp.remoteDisplayed).toBe(false);
    expect(run.h.context.remoteOwner).toBeNull();
  });

  it("relayout visits each viewport and keeps the dock and camera ownership", async () => {
    const leavePointer = vi.fn();
    const run = await published({ leavePointer });
    const peer = fixtureViewport({ cell: 1, rotation: 37, scale: 3 });
    (run.h.context.viewports as Record<string, unknown>[]).push(peer);
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    const camera = { ...(owner.camera as object) };
    const renderMessages = run.pair.render.messages.length;
    const h = run.h;
    h.call("relayout");
    expect(h.context.layoutViewport).toHaveBeenCalledWith(run.vp);
    expect(h.context.layoutViewport).toHaveBeenCalledWith(peer);
    expect(run.vp.layoutDirty).toBe(true);
    expect(peer).toMatchObject({ layoutDirty: true, rotation: 37, scale: 3 });
    expect(h.panel.hidden).toBe(false);
    expect(h.localButton.hidden).toBe(false);
    expect(h.context.remoteOwner).toBe(owner);
    expect(owner.camera).toEqual(camera);
    expect(run.pair.render.messages).toHaveLength(renderMessages);
    expect(leavePointer).toHaveBeenCalledOnce();
  });
});

function pointerEvent(values: Record<string, unknown> = {}) {
  return { pointerId: 11, button: 0, ctrlKey: false, clientX: 300, clientY: 200, preventDefault: vi.fn(), ...values };
}
async function pointerCamera(dpr = 1, frames = 1) {
  const run = await published({ fixtureFrames: frames, window: { devicePixelRatio: dpr } });
  domOf(run.vp).cell.getBoundingClientRect = () => ({ left: 100, top: 50, width: 800, height: 600, right: 900, bottom: 650 });
  return run;
}
function flushCamera(run: Pick<Awaited<ReturnType<typeof published>>, "h" | "pair">) {
  for (const callback of run.h.raf.splice(0)) callback();
  return new Uint8Array(lastRemoteMessage(run.pair.render, "commands").buffer as ArrayBuffer);
}

describe("remote pointer camera inputs", () => {
  it.each([1, 2])("maps transformed pan deltas to bound CSS at DPR%s and batches five outside moves", async (dpr) => {
    const run = await pointerCamera(dpr);
    const messages = run.pair.render.messages.length, decodes = run.pair.decode.messages.length;
    const local = { rotation: 37, panX: 19, panY: -8, scale: 3, invert: true };
    Object.assign(run.vp, local);
    const other = fixtureViewport({ cell: 1, panX: 100 });
    (run.h.context.viewports as unknown[]).push(other);
    click(run, "tool-pan");
    expect(run.h.context.tool).toBe("scroll"); expect(run.h.context.activeProfile).toBe("ocelli");
    run.h.call("onPointerDown", pointerEvent({ clientX: 880, clientY: 640 }));
    const capture = run.h.context.wrap as { setPointerCapture: ReturnType<typeof vi.fn>; hasPointerCapture(id: number): boolean; releasePointerCapture: ReturnType<typeof vi.fn> };
    expect(capture.setPointerCapture).toHaveBeenCalledExactlyOnceWith(11);
    for (let n = 1; n <= 5; n++) run.h.call("onPointerMove", pointerEvent({ clientX: 880 + 8 * n, clientY: 640 - 4 * n }));
    expect(capture.hasPointerCapture(11)).toBe(true);
    expect(run.h.raf).toHaveLength(1);
    expect(flushCamera(run)).toEqual(replayGold({ panX: 20, panY: -10 }));
    expect(run.pair.render.messages.length).toBe(messages + 1); expect(run.pair.decode.messages.length).toBe(decodes);
    expect(Object.fromEntries(Object.keys(local).map(key => [key, run.vp[key]]))).toEqual(local);
    expect(other.panX).toBe(100); expect(run.h.context.copyZoom).not.toHaveBeenCalled();
    run.h.call("onPointerUp", pointerEvent({ clientX: 920, clientY: 620 }));
    expect(capture.hasPointerCapture(11)).toBe(false); expect(run.h.context.drag).toBeNull();
  });

  it.each([1, 2])("anchors Ctrl-wheel at CSS point300/150 with f64 zoom2->3 at DPR%s", async (dpr) => {
    const run = await pointerCamera(dpr);
    const owner = run.h.context.remoteOwner as { camera: { zoom: number; panX: number; panY: number } };
    Object.assign(owner.camera, { zoom: 2, panX: 10, panY: -20 });
    const event = { ctrlKey: true, deltaX: 0, deltaY: -Math.log(1.5) / 0.01, clientX: 700, clientY: 350, preventDefault: vi.fn() };
    run.h.context.pixelDelta = (e: { deltaY: number }) => e.deltaY;
    run.h.call("onWheel", event);
    expect(flushCamera(run)).toEqual(replayGold({ zoom: 3, panX: -35, panY: -30 }));
    expect(event.preventDefault).toHaveBeenCalled();
  });

  it("routes actual selected zoom and profile pan without mutating local tool/profile", async () => {
    const run = await pointerCamera();
    click(run, "tool-zoom");
    run.h.call("onPointerDown", pointerEvent({ clientX: 700, clientY: 350 }));
    run.h.call("onPointerMove", pointerEvent({ clientX: 700, clientY: 350 - 2 * Math.log(1.5) / 0.01 }));
    const factor = Math.exp(-((350 - 2 * Math.log(1.5) / 0.01) - 350) * 0.5 * 0.01);
    expect(flushCamera(run)).toEqual(replayGold({ zoom: factor, panX: (1 - factor) * 100 }));
    run.h.call("onPointerUp", pointerEvent());
    run.h.call("onPointerDown", pointerEvent({ button: 2 }));
    run.h.call("onPointerMove", pointerEvent({ clientX: 340, clientY: 180 }));
    expect(flushCamera(run)).toEqual(replayGold({ zoom: factor, panX: (1 - factor) * 100 + 20, panY: -10 }));
    expect(run.h.context.tool).toBe("scroll"); expect(run.h.context.activeProfile).toBe("ocelli");
  });

  it("keeps a gesture through its own choices but retires on another toolbar choice", async () => {
    const run = await pointerCamera();
    run.h.call("onPointerDown", pointerEvent());
    run.h.call("onPointerMove", pointerEvent({ clientX: 320 }));
    run.h.call("onPointerMove", pointerEvent({ clientX: 340 }));
    expect(run.h.context.drag).not.toBeNull();
    click(run, "rotate");
    expect(run.h.context.drag).toBeNull();
    run.h.call("onPointerMove", pointerEvent({ clientX: 800 }));
    expect(flushCamera(run)).toEqual(replayGold({ rotation: Math.PI / 2, panX: 20 }));
  });

  it.each(["onPointerUp", "remoteLostPointerCapture"])("retires own capture on %s and ignores unrelated pointer identities", async (handler) => {
    const run = await pointerCamera(); run.h.call("onPointerDown", pointerEvent());
    run.h.call(handler, pointerEvent({ pointerId: 22 })); expect(run.h.context.drag).not.toBeNull();
    run.h.call(handler, pointerEvent()); expect(run.h.context.drag).toBeNull();
    const capture = run.h.context.wrap as { hasPointerCapture(id: number): boolean };
    expect(capture.hasPointerCapture(11)).toBe(false);
    run.h.call("onPointerMove", pointerEvent({ clientX: 800 })); expect(run.h.raf).toHaveLength(0);
  });

  it("retires on hidden, selection ABA and source release without stealing a later capture", async () => {
    const run = await pointerCamera(1, 2);
    run.h.call("onPointerDown", pointerEvent());
    (run.h.context.document as { visibilityState: string }).visibilityState = "hidden";
    run.h.call("remoteVisibilityChanged"); expect(run.h.context.drag).toBeNull();
    (run.h.context.document as { visibilityState: string }).visibilityState = "visible";
    run.h.call("onPointerDown", pointerEvent());
    const old = run.h.context.drag;
    run.h.call("remoteSelectFrame", run.vp, 1); expect(run.h.context.drag).toBeNull();
    selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, frame: 1, generation: 7, intent: 6 });
    settleRemoteFrame(run, 1, 6, 2000, 2);
    run.h.call("remoteSelectFrame", run.vp, 0); selectBeforeShow(run.h, run.pair);
    settleRemoteFrame(run, 0, 7, 40, 2, "resident");
    run.h.call("onPointerDown", pointerEvent({ pointerId: 22 }));
    run.h.call("remoteEndGesture", old);
    expect((run.h.context.drag as { id: number }).id).toBe(22);
    run.h.call("remoteRelease"); expect(run.h.context.drag).toBeNull();
    expect(run.h.context.remoteOwner).toBeNull();
    expect((run.h.context.wrap as { hasPointerCapture(id: number): boolean }).hasPointerCapture(22)).toBe(false);
  });

  it("keeps current-frame/resize refusals out of native batches and permits valid retry after refusal", async () => {
    const run = await pointerCamera(); const owner = run.h.context.remoteOwner as Record<string, unknown>;
    domOf(run.vp).cell.clientWidth = 401;
    run.h.call("onPointerDown", pointerEvent()); expect(run.h.context.drag).toBeNull();
    expect(run.h.state.textContent).toBe("Remote view controls are unavailable until the remote canvas is resized.");
    domOf(run.vp).cell.clientWidth = 400;
    owner.publishedFrame = null;
    run.h.call("onPointerDown", pointerEvent()); expect(run.h.context.drag).toBeNull();
    owner.publishedFrame = 0;
    run.h.call("onPointerDown", pointerEvent()); run.h.call("onPointerMove", pointerEvent({ clientX: 340 }));
    flushCamera(run); const first = lastRemoteMessage(run.pair.render, "commands");
    run.pair.render.deliver({ kind: "status", id: first.id, ok: false, code: "CommitRefused" });
    run.h.call("onPointerMove", pointerEvent({ clientX: 360 }));
    expect(flushCamera(run)).toEqual(replayGold({ panX: 30 }));
    acknowledgePresentation(run); expect(lastRemoteMessage(run.pair.render, "settle").frame).toBe(0);
  });
  it("preserves a new source's capture against old gesture completion", async () => {
    const run = await pointerCamera(); run.h.call("onPointerDown", pointerEvent());
    const old = run.h.context.drag, oldOwner = run.h.context.remoteOwner;
    run.h.call("remoteRelease");
    run.h.context.remoteStagedMeta = META; run.h.context.loadLibrary = async () => ({ packCommands });
    const work = run.h.call<Promise<boolean>>("remoteDisplay");
    await vi.waitFor(() => { expect(run.h.context.remoteOwner).not.toBeNull(); expect(run.h.context.remoteOwner).not.toBe(oldOwner); });
    const stage = lastRemoteMessage(run.pair.decode, "stage");
    run.pair.decode.deliver({ kind: "status", id: stage.id, ok: true, staged: true, sourceKind: 0, presets: [], frames: 1, generation: 4 });
    const renderStage = lastRemoteMessage(run.pair.render, "stage");
    run.pair.render.deliver({ kind: "status", id: renderStage.id, ok: true, bound: true, staged: true, generation: 8, intent: 9 });
    selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, frame: 0, generation: 8, intent: 10 });
    run.pair.render.deliver({ kind: "facts", id: show.id, frame: 0, facts: { ...FACTS }, generation: 8, intent: 10, via: "decode" });
    flushCamera(run); acknowledgePresentation(run);
    const settle = lastRemoteMessage(run.pair.render, "settle");
    run.pair.render.deliver({ kind: "status", id: settle.id, ok: true, published: 0, generation: 8, intent: 10 });
    expect(await work).toBe(true);
    run.h.call("onPointerDown", pointerEvent({ pointerId: 22 }));
    const current = run.h.context.drag; expect(current).not.toBeNull();
    run.h.call("remoteEndGesture", old); run.h.call("onPointerUp", pointerEvent());
    expect(run.h.context.drag).toBe(current);
    run.h.call("onPointerMove", pointerEvent({ pointerId: 22, clientX: 340 }));
    expect(flushCamera(run)).toEqual(replayGold({ panX: 20 }));
  });

  it("honours middle-button profile pan and refuses unsupported modes without changing local selection", async () => {
    const run = await pointerCamera(); run.h.context.activeProfile = "window-left";
    run.h.call("onPointerDown", pointerEvent({ button: 1 }));
    run.h.call("onPointerMove", pointerEvent({ clientX: 340, clientY: 180 }));
    expect(flushCamera(run)).toEqual(replayGold({ panX: 20, panY: -10 }));
    run.h.call("onPointerUp", pointerEvent({ type: "pointercancel" }));
    expect(run.h.context.drag).toBeNull();
    click(run, "tool-wlregion");
    expect(run.h.state.textContent).toBe("The wlregion tool is not available on the remote frame.");
    expect(run.h.context.tool).toBe("scroll"); expect(run.h.context.activeProfile).toBe("window-left");
    expect(run.h.raf).toHaveLength(0);
  });

  it("renders source-owned tool selection and restores local selection on Show local", () => {
    const vp = fixtureViewport({ remoteDisplayed: true });
    const h = page(["syncToolButtons"], { viewports: [vp], remoteOwner: { tool: "zoom" },
      tool: "wl", tileButton: fakeNode(), gridAllowed: () => true, isDraw: () => false });
    h.call("syncToolButtons");
    const document = h.context.document as { getElementById(id: string): FakeNode };
    expect(document.getElementById("tool-zoom").classList.contains("active")).toBe(true);
    expect(document.getElementById("tool-wl").classList.contains("active")).toBe(false);
    vp.remoteDisplayed = false; h.call("syncToolButtons");
    expect(document.getElementById("tool-zoom").classList.contains("active")).toBe(false);
    expect(document.getElementById("tool-wl").classList.contains("active")).toBe(true);
    expect(h.context.tool).toBe("wl");
  });

  it("sends Invert to the presented remote MPR with its initial window", () => {
    const mprRemote = { shown: true, invert: false };
    const vp = fixtureViewport({ remoteDisplayed: true, mprRemote, mprMode: "acquired", mprResidency: 7,
      mprGeneration: 3, mprWindow: { center: 40, width: 400, fn: "LINEAR" }, invert: false });
    const owner = { vp, remoteInvert: false };
    const volumeSend = vi.fn();
    const volumeSchedule = vi.fn();
    const h = page(["remoteLocalAction", "mprCell", "volumeSendWindow", "volumeWindowMessage", "volumeWindowFnWire"], {
      viewports: [vp], remoteOwner: owner, volumeViewportSeries: () => 11, volumeNextId: 1,
      volumeSend, volumeSchedule, paintOverlays: vi.fn(),
    });
    click({ h }, "invert");
    expect(volumeSend).toHaveBeenCalledExactlyOnceWith({
      kind: "window", id: 1, generation: 3, series: 11, viewport: 0,
      centre: 40, width: 400, invert: 1, function: 0,
    }, null, null);
    expect(volumeSchedule).toHaveBeenCalledTimes(1);
    expect(mprRemote.invert).toBe(true);
    expect(owner.remoteInvert).toBe(false);
    expect(vp.invert).toBe(false);
  });

  it("windows the presented MPR from the current remote preset catalogue", async () => {
    const volumeSource = {};
    const vp = fixtureViewport({ remoteDisplayed: true, mprMode: "axial",
      mprRemote: { shown: true, source: volumeSource } });
    const owner = { vp, volumeSource, spawn: 1, decodeGeneration: 3, presetGeneration: 3,
      presets: [{ id: "bone", center: 700, width: 2000 }] };
    const volumeSendWindow = vi.fn();
    const currentImage = vi.fn();
    const h = page(["mprCell", "chooseWindow"], {
      viewports: [vp], remoteOwner: owner, windowNotice: "",
      remotePairs: new Map([[1, { decodeGeneration: 3 }]]), remoteStillOwner: () => true,
      setWindowNotice: vi.fn(),
      volumeSendWindow, volumeSchedule: vi.fn(), currentImage,
    });
    expect(await h.call("chooseWindow", vp, { preset: "bone" }, { owner: { ...owner } })).toBe(false);
    expect(volumeSendWindow).not.toHaveBeenCalled();
    expect(await h.call("chooseWindow", vp, { preset: "bone" }, { owner })).toBe(true);
    expect(vp.overrideWindow).toEqual({ center: 700, width: 2000, fn: "LINEAR", from: "preset" });
    expect(volumeSendWindow).toHaveBeenCalledExactlyOnceWith(vp);
    expect(currentImage).not.toHaveBeenCalled();
  });

});


describe("remote pair disposal retires only its remote gesture", () => {
  it("releases visible-page capture before teardown and rejects queued and late continuations", async () => {
    const run = await pointerCamera();
    expect((run.h.context.document as { visibilityState: string }).visibilityState).toBe("visible");
    run.h.call("onPointerDown", pointerEvent());
    run.h.call("onPointerMove", pointerEvent({ clientX: 340 }));
    const capture = run.h.context.wrap as { hasPointerCapture(id: number): boolean; releasePointerCapture: ReturnType<typeof vi.fn> };
    expect(capture.hasPointerCapture(11)).toBe(true); expect(run.h.context.drag).not.toBeNull();
    const callbacks = run.h.raf.splice(0); expect(callbacks).toHaveLength(1);
    const messages = run.pair.render.messages.length, decodes = run.pair.decode.messages.length;
    const oldSettle = lastRemoteMessage(run.pair.render, "settle");
    run.h.call("remotePairDisposeAll");
    expect(run.h.context.drag).toBeNull(); expect(capture.hasPointerCapture(11)).toBe(false);
    expect(capture.releasePointerCapture).toHaveBeenCalledExactlyOnceWith(11);
    expect(run.pair.decode.terminated).toBe(true); expect(run.pair.render.terminated).toBe(true);
    expect(run.pair.dead).toBe(true); expect(run.h.context.remoteOwner).toBeNull();
    expect((run.h.context.remotePairs as Map<number, unknown>).size).toBe(0);
    for (const callback of callbacks) callback();
    run.pair.render.deliver({ kind: "status", id: oldSettle.id, ok: true, published: 0, generation: 7, intent: 5 });
    run.h.call("onPointerMove", pointerEvent({ clientX: 800 }));
    expect(run.h.context.drag).toBeNull(); expect(capture.hasPointerCapture(11)).toBe(false);
    expect(run.pair.render.messages.length).toBe(messages); expect(run.pair.decode.messages.length).toBe(decodes);
    expect(run.h.context.remoteOwner).toBeNull();
  });

  it("leaves a local gesture and capture untouched", () => {
    const local = { id: 22, cell: 0, mode: "pan" };
    const h = page(["remotePairDisposeAll"], { drag: local });
    const capture = h.context.wrap as { setPointerCapture(id: number): void; hasPointerCapture(id: number): boolean; releasePointerCapture: ReturnType<typeof vi.fn> };
    capture.setPointerCapture(22);
    h.call("remotePairDisposeAll");
    expect(h.context.drag).toBe(local); expect(capture.hasPointerCapture(22)).toBe(true);
    expect(capture.releasePointerCapture).not.toHaveBeenCalled();
  });
});


const RELAY_PRESETS = [
  { id: "bone", label: "Bone", center: 123, width: 456, function: "linear" },
  { id: "lung", label: "Lung", center: -333, width: 777, function: "linear" },
]; // Synthetic native-shaped values deliberately test relay, not a JS preset table.
function remoteRows(run: Awaited<ReturnType<typeof published>>): FakeNode {
  return (run.h.context.document as { getElementById(id: string): FakeNode }).getElementById("remote-presets");
}

describe("remote source windows, catalogue and named refusals", () => {
  it("validates the native catalogue closed shape without a JS numeric catalogue", () => {
    const h = page(["remoteParsePresets"]);
    expect(h.call("remoteParsePresets", RELAY_PRESETS)).toEqual(RELAY_PRESETS);
    expect(h.call("remoteParsePresets", [])).toEqual([]);
    for (const rows of [undefined, {}, Array(4).fill(RELAY_PRESETS[0]),
      [{ ...RELAY_PRESETS[0], extra: 0 }], [{ ...RELAY_PRESETS[0], id: "unknown" }],
      [{ ...RELAY_PRESETS[0], label: "Other" }], [{ ...RELAY_PRESETS[0], function: "sigmoid" }],
      [{ ...RELAY_PRESETS[0], width: 0.5 }], [{ ...RELAY_PRESETS[0], width: Infinity }],
      [{ ...RELAY_PRESETS[0], center: 1e100 }], [RELAY_PRESETS[0], RELAY_PRESETS[0]],
      [{ id: "bone", label: "Bone", center: 123, width: 456 }]]) {
      expect(h.call("remoteParsePresets", rows)).toBeNull();
    }
  });

  it("captures acquired generation before invalid catalogue cleanup and never stages its renderer", async () => {
    const built = fullHarness(); const work = built.h.call<Promise<boolean>>("remoteDisplay"); built.resolve();
    await vi.waitFor(() => expect(built.h.context.remoteOwner).not.toBeNull());
    const owner = built.h.context.remoteOwner as Record<string, unknown>, pair = built.h.pair();
    const stage = lastRemoteMessage(pair.decode, "stage");
    pair.decode.deliver({ kind: "status", id: stage.id, ok: true, staged: true, sourceKind: 0, generation: 3, frames: 1,
      presets: [{ ...RELAY_PRESETS[0], extra: true }] });
    expect(await work).toBe(false); expect(owner.decodeGeneration).toBe(3);
    expect(lastRemoteMessage(pair.decode, "release").generation).toBe(3);
    expect(pair.render.messages).toHaveLength(0); expect(owner.presets).toEqual([]);
    expect(owner.presetGeneration).toBeNull();
  });

  it("renders real source buttons, preserves ApplyPreset through camera/invert coalescing and commits only at send", async () => {
    const run = await published({ fixturePresets: RELAY_PRESETS });
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    const list = remoteRows(run); expect(list.hidden).toBe(false);
    expect((list.children as FakeNode[]).map(node => node.textContent)).toEqual(["1 Bone", "2 Lung"]);
    (list.children[0] as FakeNode).click(); click(run, "rotate"); click(run, "invert");
    expect(owner.remoteWindow).toEqual({ center: 40, width: 400, fn: "linear" });
    expect(run.h.raf).toHaveLength(1);
    expect(flushCamera(run)).toEqual(replayGold({ preset: "bone", rotation: Math.PI / 2, invert: "inverse" }));
    expect(owner.remoteWindow).toEqual({ center: 123, width: 456, fn: "linear" });
    const sent = lastRemoteMessage(run.pair.render, "commands");
    run.pair.render.deliver({ kind: "status", id: sent.id, ok: false, code: "CommitRefused" });
    click(run, "fit");
    expect(flushCamera(run)).toEqual(replayGold({ centre: 123, width: 456, rotation: Math.PI / 2,
      fitRotation: Math.PI / 2, invert: "inverse" }));
    acknowledgePresentation(run); expect(lastRemoteMessage(run.pair.render, "settle").frame).toBe(0);
    expect(run.vp.invert).not.toBe(true);
  });

  it("selects by actual number key and retires an old preset ACK when newer W/L is queued", async () => {
    const run = await published({ fixturePresets: RELAY_PRESETS });
    domOf(run.vp).cell.getBoundingClientRect = () => ({ left: 100, top: 50, width: 800, height: 600, right: 900, bottom: 650 });
    run.h.call("onKey", { key: "1", preventDefault: vi.fn() }); flushCamera(run);
    const old = lastRemoteMessage(run.pair.render, "commands");
    const settles = run.pair.render.kinds().filter(kind => kind === "settle").length;
    click(run, "tool-wl"); run.h.call("onPointerDown", pointerEvent());
    run.h.call("onPointerMove", pointerEvent({ clientX: 340 }));
    run.pair.render.deliver({ kind: "status", id: old.id, ok: true, generation: 7, intent: 5 });
    expect(run.pair.render.kinds().filter(kind => kind === "settle")).toHaveLength(settles);
    expect(flushCamera(run)).toEqual(replayGold({ centre: 123, width: Math.fround(501.6) }));
  });

  it("new numeric W/L supersedes an unsent preset while using its queued origin", async () => {
    const run = await published({ fixturePresets: RELAY_PRESETS });
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    (remoteRows(run).children[0] as FakeNode).click(); click(run, "tool-wl");
    run.h.call("onPointerDown", pointerEvent({ clientX: 200, clientY: 200 }));
    run.h.call("onPointerMove", pointerEvent({ clientX: 200, clientY: 200 }));
    expect(owner.remoteWindow).toEqual({ center: 40, width: 400, fn: "linear" });
    expect(flushCamera(run)).toEqual(replayGold({ centre: 123, width: 456 }));
    expect(owner.remoteWindow).toEqual({ center: 123, width: 456, fn: "linear" });
  });

  it.each([1, 2])("maps W/L into native CSS and preserves local state at DPR%s", async (dpr) => {
    const run = await pointerCamera(dpr);
    const local = {
      windowChoice: 77, overrideWindow: { center: -9, width: 20 }, invert: true,
      activePreset: "local-preset", windowIndex: 3, draftWindow: { center: 4, width: 6 },
    };
    Object.assign(run.vp, local);
    const other = fixtureViewport({ cell: 1, overrideWindow: { center: 10, width: 20 } });
    (run.h.context.viewports as unknown[]).push(other);
    const links = { window: true, zoom: true }; run.h.context.links = links;
    click(run, "tool-wl"); run.h.call("onPointerDown", pointerEvent());
    for (let n = 1; n <= 5; n++) run.h.call("onPointerMove", pointerEvent({ clientX: 300 + 8 * n, clientY: 200 - 4 * n }));
    expect(run.h.raf).toHaveLength(1);
    expect(flushCamera(run)).toEqual(replayGold({ centre: 60, width: 440 }));
    // F-280: every accepted remote W/L choice is an entry-point choice and
    // bumps the epoch, one per move here. The four local window fields stay as
    // they were, per the F-280 lead amendment after implementation, which
    // keeps F-202's AC6.
    expect(run.vp.windowChoice).toBe(77 + 5); expect(run.vp.overrideWindow).toEqual(local.overrideWindow);
    expect(run.vp.activePreset).toBe(local.activePreset); expect(run.vp.windowIndex).toBe(local.windowIndex);
    expect(run.vp.draftWindow).toEqual(local.draftWindow);
    expect(run.vp.invert).toBe(true); expect(run.h.context.tool).toBe("scroll");
    expect(other.overrideWindow).toEqual({ center: 10, width: 20 });
    expect(run.h.context.links).toBe(links); expect(links).toEqual({ window: true, zoom: true });
    expect(run.h.context.copyZoom).not.toHaveBeenCalled();
  });

  it("keeps positive sub0.01 nonLINEAR widths and refuses LINEAR0.5, zero and f32 underflow", async () => {
    const h = page(["remoteNormalizeWindow"]);
    expect(h.call("remoteNormalizeWindow", 0, 0.5, "linear")).toBeNull();
    for (const fn of ["linear_exact", "sigmoid"] as const) {
      expect(h.call("remoteNormalizeWindow", 0, 0, fn)).toBeNull();
      expect(h.call("remoteNormalizeWindow", 0, Number.MIN_VALUE, fn)).toBeNull();
      expect(h.call("remoteNormalizeWindow", 0, 0.004, fn)).toEqual({ center: 0, width: Math.fround(0.004), fn });
      const run = await published({ fixtureFacts: { windowWidth: Math.fround(0.004), windowFn: fn === "linear_exact" ? 1 : 2 } });
      click(run, "tool-wl"); run.h.call("onPointerDown", pointerEvent({ clientX: 200, clientY: 200 }));
      run.h.call("onPointerMove", pointerEvent({ clientX: 200, clientY: 200 }));
      expect(flushCamera(run)).toEqual(replayGold({ width: Math.fround(0.004), fn }));
    }
    const run = await published({ fixtureFacts: { windowWidth: 1 } });
    click(run, "tool-wl"); run.h.call("onPointerDown", pointerEvent({ clientX: 200, clientY: 200 }));
    run.h.call("onPointerMove", pointerEvent({ clientX: 199, clientY: 200 }));
    expect(run.h.raf).toHaveLength(0);
    expect(run.h.state.textContent).toBe("The remote window is outside its native function domain.");
  });

  it("names colour W/L, preset and invert refusals without any Presentation post", async () => {
    const run = await published({ fixtureFacts: { kind: 1 } });
    const count = run.pair.render.messages.length, decodes = run.pair.decode.messages.length;
    click(run, "tool-wl"); expect(run.h.state.textContent).toBe("Colour W/L is unavailable on the remote frame.");
    run.h.context.activeProfile = "scroll-left";
    run.h.call("onPointerDown", pointerEvent({ button: 1, clientX: 200, clientY: 200 }));
    expect(run.h.context.drag).toBeNull();
    run.h.call("onKey", { key: "1", preventDefault: vi.fn() });
    expect(run.h.state.textContent).toBe("Colour presets are unavailable on the remote frame.");
    click(run, "invert"); expect(run.h.state.textContent).toBe("Colour invert is unavailable on the remote frame.");
    expect(remoteRows(run).hidden).toBe(true); expect(run.h.raf).toHaveLength(0);
    expect(run.pair.render.messages.length).toBe(count); expect(run.pair.decode.messages.length).toBe(decodes);
  });

  it("refuses window controls by name on a VOI LUT frame and still zooms, F-300", async () => {
    // F-300 AC9's record: window source 5. The folder viewer draws the VOI
    // LUT Sequence item rather than a pair beside it, an alternative PS3.3
    // C.11.2.1.2.2 permits, so the record carries no window and the
    // session refuses a window command while the table is installed.
    const run = await published({ fixtureFacts: { windowSource: 5, windowCenter: 0, windowWidth: 0, windowIndex: 0xffffffff },
      window: { devicePixelRatio: 1 } });
    domOf(run.vp).cell.getBoundingClientRect = () => ({ left: 100, top: 50, width: 800, height: 600, right: 900, bottom: 650 });
    // The first presentation carries the camera and invert, no SetWindow.
    expect(new Uint8Array(lastRemoteMessage(run.pair.render, "commands").buffer as ArrayBuffer))
      .toEqual(replayGold({ voiLut: true }));
    const ACTIVE = "The remote frame draws through its own VOI LUT, so window and preset changes are unavailable on it. Code voi-lut-active.";
    const count = run.pair.render.messages.length, decodes = run.pair.decode.messages.length;
    click(run, "tool-wl"); expect(run.h.state.textContent).toBe(ACTIVE);
    run.h.state.textContent = "";
    run.h.context.activeProfile = "scroll-left";
    run.h.call("onPointerDown", pointerEvent({ button: 1, clientX: 200, clientY: 200 }));
    expect(run.h.context.drag).toBeNull(); expect(run.h.state.textContent).toBe(ACTIVE);
    run.h.state.textContent = "";
    run.h.call("onKey", { key: "1", preventDefault: vi.fn() }); expect(run.h.state.textContent).toBe(ACTIVE);
    run.h.state.textContent = "";
    expect(run.h.call("remoteChooseWindow", run.vp, { override: { center: 0, width: 10, fn: "linear" } })).toBe(false);
    expect(run.h.state.textContent).toBe(ACTIVE);
    run.h.state.textContent = "";
    expect(run.h.call("remoteChooseWindow", run.vp, { preset: "bone" })).toBe(false);
    expect(run.h.state.textContent).toBe(ACTIVE);
    expect(run.h.raf).toHaveLength(0);
    expect(run.pair.render.messages.length).toBe(count); expect(run.pair.decode.messages.length).toBe(decodes);
    // The camera still moves: the Ctrl-wheel zoom of the DPR test above,
    // with no window command in its batch.
    const owner = run.h.context.remoteOwner as { camera: { zoom: number; panX: number; panY: number } };
    Object.assign(owner.camera, { zoom: 2, panX: 10, panY: -20 });
    run.h.context.pixelDelta = (e: { deltaY: number }) => e.deltaY;
    run.h.call("onWheel", { ctrlKey: true, deltaX: 0, deltaY: -Math.log(1.5) / 0.01, clientX: 700, clientY: 350, preventDefault: vi.fn() });
    expect(flushCamera(run)).toEqual(replayGold({ voiLut: true, zoom: 3, panX: -35, panY: -30 }));
  });

  it("steps a windowed frame to a VOI LUT frame of the same multiframe with no window in the replay, F-300", async () => {
    // remote.rs resolves the VOI LUT item per frame, so frame 0 may carry
    // the pair 40/400 and frame 1 an item. The window frame 0 set on the
    // owner must not ride frame 1's first replay, because the session
    // refuses a SetWindow while the item's table is installed.
    const run = await published({ fixtureFrames: 2 });
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    expect(owner.remoteWindow).toEqual({ center: 40, width: 400, fn: "linear" });
    run.h.call("remoteSelectFrame", run.vp, 1);
    selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, generation: 7, intent: 6, frame: 1 });
    run.pair.render.deliver({ kind: "facts", id: show.id, generation: 7, intent: 6, frame: 1,
      facts: { ...FACTS, frames: 2, windowSource: 5, windowCenter: 0, windowWidth: 0, windowIndex: 0xffffffff } });
    for (const callback of run.h.raf.splice(0)) callback();
    expect(new Uint8Array(lastRemoteMessage(run.pair.render, "commands").buffer as ArrayBuffer))
      .toEqual(replayGold({ voiLut: true }));
    expect(owner.remoteWindow).toBeNull();
    // Publish frame 1, then zoom: a later camera replay reads the owner's
    // window, so it must carry none either.
    acknowledgePresentation(run);
    const settle = lastRemoteMessage(run.pair.render, "settle");
    run.pair.render.deliver({ kind: "status", id: settle.id, ok: true, published: 1, generation: 7, intent: 6 });
    run.h.call("remoteViewAction", run.vp, "zoom", 2);
    expect(flushCamera(run)).toEqual(replayGold({ voiLut: true, zoom: 2 }));
  });

  it("names actual one-to-one and cine button/key refusals without local play or camera mutations", async () => {
    const run = await published(); const owner = run.h.context.remoteOwner as Record<string, unknown>;
    const camera = { ...(owner.camera as object) }, messages = run.pair.render.messages.length;
    click(run, "one-to-one"); expect(run.h.state.textContent).toBe("1:1 is not available on the remote frame.");
    run.h.call("onKey", { key: "\\", preventDefault: vi.fn() });
    expect(run.h.state.textContent).toBe("1:1 is not available on the remote frame.");
    click(run, "play"); expect(run.h.state.textContent).toBe("Cine play is not available on the remote frame.");
    run.h.call("onKey", { key: " ", preventDefault: vi.fn() });
    expect(run.h.state.textContent).toBe("Cine play is not available on the remote frame.");
    expect(run.h.context.playing).toBe(false); expect(owner.camera).toEqual(camera);
    expect(run.h.raf).toHaveLength(0); expect(run.pair.render.messages.length).toBe(messages);
  });
  it("does not retain sourceA rows or callbacks on sourceB and checks catalogue generation", async () => {
    const run = await published({ fixturePresets: RELAY_PRESETS });
    const oldOwner = run.h.context.remoteOwner, oldButton = remoteRows(run).children[0] as FakeNode;
    run.h.call("remoteRelease"); expect(remoteRows(run).hidden).toBe(true);
    const metaB = { ...META, identity: { ...META.identity, instanceUid: "2.25.4" }, rawBodySha256: "c".repeat(64), sourceNonce: "d".repeat(32) };
    run.provider.readStagedInfo.mockReturnValue(metaB);
    run.provider.takeStagedInstance.mockImplementation(() => ({ body: new ArrayBuffer(8), metadata: metaB }));
    run.h.context.remoteStagedMeta = metaB; run.h.context.loadLibrary = async () => ({ packCommands });
    const work = run.h.call<Promise<boolean>>("remoteDisplay");
    await vi.waitFor(() => { expect(run.h.context.remoteOwner).not.toBeNull(); expect(run.h.context.remoteOwner).not.toBe(oldOwner); });
    const stage = lastRemoteMessage(run.pair.decode, "stage"); expect(stage.instance).toBe("2.25.4");
    run.pair.decode.deliver({ kind: "status", id: stage.id, ok: true, staged: true, sourceKind: 0, presets: [], frames: 1, generation: 4 });
    const renderStage = lastRemoteMessage(run.pair.render, "stage");
    run.pair.render.deliver({ kind: "status", id: renderStage.id, ok: true, bound: true, staged: true, generation: 8, intent: 9 });
    selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, frame: 0, generation: 8, intent: 10 });
    run.pair.render.deliver({ kind: "facts", id: show.id, frame: 0, facts: { ...FACTS }, generation: 8, intent: 10, via: "decode" });
    flushCamera(run); acknowledgePresentation(run);
    const settle = lastRemoteMessage(run.pair.render, "settle");
    run.pair.render.deliver({ kind: "status", id: settle.id, ok: true, published: 0, generation: 8, intent: 10 });
    expect(await work).toBe(true);
    expect(remoteRows(run).hidden).toBe(true); expect(remoteRows(run).children).toHaveLength(0);
    const messages = run.pair.render.messages.length; oldButton.click();
    expect(run.h.raf).toHaveLength(0); expect(run.pair.render.messages.length).toBe(messages);
    const ownerB = run.h.context.remoteOwner as Record<string, unknown>;
    expect(ownerB.presets).toEqual([]); expect(ownerB.presetGeneration).toBe(4);
    const sourceA = await published({ fixturePresets: RELAY_PRESETS });
    (sourceA.h.context.remoteOwner as Record<string, unknown>).presetGeneration = 2;
    sourceA.h.call("remoteSyncPresets"); expect(remoteRows(sourceA).hidden).toBe(true);
  });

  it("clears retained local inspector rows without consulting the local window provider", () => {
    const vp = fixtureViewport({ remoteDisplayed: true });
    const list = fakeNode(), note = fakeNode(), current = vi.fn();
    list.children = [fakeNode()];
    const h = page(["syncWindowList"], { viewports: [vp], currentImage: current, windowList: list,
      windowNote: note, windowListSig: "old-local", remoteOwner: null });
    h.call("syncWindowList"); expect(list.children).toHaveLength(0);
    expect(note.textContent).toBe("Remote source presets are in the DICOMweb panel.");
    expect(current).not.toHaveBeenCalled();
  });

});


describe("native source-kind page bridge", () => {
  it("forwards both exact native dispositions to the activating renderer", async () => {
    for (const sourceKind of [0,1]) {
      const built=fullHarness(); const work=built.h.call<Promise<boolean>>("remoteDisplay");built.resolve();
      await vi.waitFor(()=>expect(built.h.context.remoteOwner).not.toBeNull());
      const pair=built.h.pair(),stage=lastRemoteMessage(pair.decode,"stage");
      pair.decode.deliver({kind:"status",id:stage.id,ok:true,staged:true,generation:3,frames:1,presets:[],sourceKind});
      expect(lastRemoteMessage(pair.render,"stage")).toMatchObject({decode:3,sourceKind});
      expect((built.h.context.remoteOwner as Record<string,unknown>).sourceKind).toBe(sourceKind);
      built.h.call("remoteRelease","test cleanup");expect(await work).toBe(false);
    }
  });
  it("requires the waveform single-frame empty-catalogue disposition before renderer activation", async () => {
    for (const fields of [{frames:2,presets:[]},{frames:1,presets:RELAY_PRESETS}]) {
      const built=fullHarness();const work=built.h.call<Promise<boolean>>("remoteDisplay");built.resolve();
      await vi.waitFor(()=>expect(built.h.context.remoteOwner).not.toBeNull());
      const pair=built.h.pair(),stage=lastRemoteMessage(pair.decode,"stage");
      pair.decode.deliver({kind:"status",id:stage.id,ok:true,staged:true,generation:3,sourceKind:1,...fields});
      expect(pair.render.messages).toHaveLength(0);
      expect(lastRemoteMessage(pair.decode,"release").generation).toBe(3);
      expect(await work).toBe(false);
    }
  });
  it("retires the acquired body on invalid native disposition without activating a renderer", async () => {
    for (const sourceKind of [undefined,null,-1,2,"0",false]) {
      const built=fullHarness();const work=built.h.call<Promise<boolean>>("remoteDisplay");built.resolve();
      await vi.waitFor(()=>expect(built.h.context.remoteOwner).not.toBeNull());
      const pair=built.h.pair(),stage=lastRemoteMessage(pair.decode,"stage");
      pair.decode.deliver({kind:"status",id:stage.id,ok:true,staged:true,generation:3,frames:1,presets:[],sourceKind});
      expect(pair.render.messages).toHaveLength(0);
      expect(lastRemoteMessage(pair.decode,"release").generation).toBe(3);
      expect(await work).toBe(false);
    }
  });
});

describe("remote presets across the actual active-cell transition", () => {
  it("hides remote rows on local activation and restores them without changing the source catalogue", async () => {
    const run = await published({ fixturePresets: RELAY_PRESETS });
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    const catalogue = owner.presets, generation = owner.presetGeneration;
    const saved = remoteRows(run).children[0] as FakeNode;
    const image = { file: {}, info: { monochrome: true, colour: false, presets: [], voiLuts: [],
      windows: [{ label: "Local stored window", center: 10, width: 20 }] } };
    const local = fixtureViewport({ cell: 1, paintedImage: image, paintedFile: image.file,
      windowIndex: 0, overrideWindow: null, draftWindow: null, invert: true });
    (run.h.context.viewports as unknown[]).push(local);
    Object.assign(run.h.context, { currentImage: (vp: unknown) => vp === local ? image : null,
      windowList: fakeNode(), windowNote: fakeNode(), windowListSig: "", marksSig: "", keyButtonOn: null,
      syncActiveOutline: vi.fn(), windowNotice: "", seriesWindows: new Map() });
    for (const node of parsed.statements) {
      if (ts.isVariableStatement(node) && node.declarationList.declarations.some(d => ts.isIdentifier(d.name)
        && ["PRESET_ROW", "FILE_ROW", "VOI_LUT_ROW", "AUTO_ROW", "AUTO_NOTE", "WINDOW_HINT"].includes(d.name.text)))
        runInContext(node.getText(parsed), run.h.context);
    }
    for (const name of ["setActive", "syncControls", "syncWindowList", "windowRows", "windowInfo", "activeRow", "autoEligible", "effectiveIndex", "windowsKnown"])
      runInContext(functions.get(name)!, run.h.context);
    const messages = run.pair.render.messages.length, decodes = run.pair.decode.messages.length;
    run.h.call("setActive", 1);
    expect(remoteRows(run).hidden).toBe(true); expect(remoteRows(run).children).toHaveLength(0);
    const localRows = (run.h.context.windowList as FakeNode).children as FakeNode[];
    expect(localRows).toHaveLength(1);
    expect((localRows[0]!.children[1] as FakeNode).textContent).toBe("Local stored window");
    saved.click(); expect(run.h.raf).toHaveLength(0);
    run.h.call("setActive", 0);
    expect(remoteRows(run).hidden).toBe(false);
    expect((remoteRows(run).children as FakeNode[]).map(node => node.textContent)).toEqual(["1 Bone", "2 Lung"]);
    expect(owner.presets).toBe(catalogue); expect(owner.presetGeneration).toBe(generation);
    expect(local.windowIndex).toBe(0); expect(local.overrideWindow).toBeNull(); expect(local.invert).toBe(true);
    expect(run.pair.render.messages.length).toBe(messages); expect(run.pair.decode.messages.length).toBe(decodes);
  });
  it("reports current-frame wait during mono navigation before classifying W/L or preset input", async () => {
    const run = await published({ fixturePresets: RELAY_PRESETS, fixtureFrames: 2 });
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    run.h.call("remoteSelectFrame", run.vp, 1);
    const choice = owner.choice, queued = owner.queuedFrame;
    const messages = run.pair.render.messages.length;
    click(run, "tool-wl");
    expect(run.h.state.textContent).toBe("Wait for the current remote frame before changing its view.");
    run.h.call("onKey", { key: "1", preventDefault: vi.fn() });
    expect(run.h.state.textContent).toBe("Wait for the current remote frame before changing its view.");
    expect(owner.choice).toBe(choice); expect(owner.queuedFrame).toBe(queued);
    expect(run.pair.render.messages.length).toBe(messages); expect(run.h.raf).toHaveLength(1);
    selectBeforeShow(run.h, run.pair);
    const show = lastRemoteMessage(run.pair.render, "show");
    const showChoice = owner.choice;
    expect(owner.facts).toBeNull();
    click(run, "tool-wl"); run.h.call("onKey", { key: "1", preventDefault: vi.fn() });
    expect(run.h.state.textContent).toBe("Wait for the current remote frame before changing its view.");
    expect(owner.choice).toBe(showChoice); expect(run.h.raf).toHaveLength(0);
    run.pair.render.deliver({ kind: "status", id: show.id, ok: true, resident: false, frame: 1, generation: 7, intent: 6 });
    settleRemoteFrame(run, 1, 6, 2000, 2);
    click(run, "tool-wl"); expect(owner.tool).toBe("wl");
    run.h.call("onKey", { key: "1", preventDefault: vi.fn() });
    expect(flushCamera(run)).toEqual(replayGold({ preset: "bone" }));
  });

});


const WAVE_READY = {
  kind: "waveform", frame: 0, generation: 7, decodeGeneration: 3, intent: 5,
  deviceWidth: 800, deviceHeight: 600,
  metadata: { channels: [{ label: "II", unit: "mV", status: null }], parseCount: 1 },
  view: { timeStart: 0, timeSpan: 1, amplitudeScale: 1, amplitudeOffset: 0, visible: [true], showGrid: true, lineWidth: 1 }
};
async function waveformMiss() {
  const built = fullHarness();
  const work = built.h.call<Promise<boolean>>("remoteDisplay"); built.resolve();
  await vi.waitFor(() => expect(built.h.context.remoteOwner).not.toBeNull());
  const pair = built.h.pair();
  pair.decode.deliver({kind:"status",id:pair.decode.first("stage")!.id,ok:true,staged:true,sourceKind:1,presets:[],generation:3,frames:1});
  const stage = pair.render.first("stage")!;
  pair.render.deliver({kind:"status",id:stage.id,ok:true,bound:true,staged:true,generation:7,intent:1});
  for (const callback of built.h.raf.splice(0)) callback();
  expect(pair.render.kinds()).toEqual(["stage","show"]);
  const show = pair.render.first("show")!;
  pair.render.deliver({kind:"status",id:show.id,ok:true,resident:false,frame:0,generation:7,intent:5});
  return {...built,pair,work,showId:show.id};
}
function waveformReady(run: Awaited<ReturnType<typeof waveformMiss>>, changes: Record<string,unknown> = {}) {
  run.pair.render.deliver({...WAVE_READY,view:{...WAVE_READY.view,visible:WAVE_READY.view.visible.slice()},id:run.showId,...changes});
}
function waveformDraw(run: Awaited<ReturnType<typeof waveformMiss>>, changes: Record<string,unknown> = {}) {
  for (const callback of run.h.raf.splice(0)) callback();
  const draw = lastRemoteMessage(run.pair.render,"ecg-view");
  run.pair.render.deliver({kind:"ecg-view",id:draw.id,ok:true,generation:7,intent:5,frame:0,drawn:true,readout:null,caliper:null,...changes});
  return draw;
}

describe("remote waveform first page consumer", () => {
  it("uses native kind, one default-view RAF and true draw ACK without image commands or fake facts", async () => {
    const run = await waveformMiss();
    run.pair.decode.deliver({kind:"status",id:11,ok:true});
    expect(run.vp.remoteDisplayed).toBe(false);
    waveformReady(run);
    expect(run.vp.remoteDisplayed).toBe(false);
    expect(run.pair.render.kinds()).toEqual(["stage","show"]);
    const draw = waveformDraw(run);
    expect(draw).toEqual({kind:"ecg-view",id:draw.id,generation:7,intent:5,frame:0,view:WAVE_READY.view,readout:null,caliper:null});
    expect(await run.work).toBe(true);
    expect(run.vp.remoteDisplayed).toBe(true);
    expect(run.pair.render.kinds()).toEqual(["stage","show","ecg-view"]);
    const owner = run.h.context.remoteOwner as Record<string,unknown>;
    expect(owner.facts).toBeNull(); expect(owner.publishedFacts).toBeNull();
    expect(owner.waveform).toEqual({spawn:run.pair.spawn,metadata:WAVE_READY.metadata,view:WAVE_READY.view,deviceWidth:800,deviceHeight:600});
    expect(run.h.context.counter).toEqual({textContent:"1 / 1 remote"});
    run.h.call("remoteViewAction",run.vp,"invert");
    expect(run.h.state.textContent).toContain("unavailable on the remote waveform");
    expect(run.pair.render.kinds()).toEqual(["stage","show","ecg-view"]);
  });

  it("requires both source generations, frame, show and intent and consumes metadata authority once", async () => {
    const run = await waveformMiss();
    for (const fields of [{decodeGeneration:2},{generation:6},{frame:1},{id:999},{intent:4}]) waveformReady(run,fields);
    expect(run.h.raf).toHaveLength(0);
    waveformReady(run); waveformReady(run);
    expect(run.h.raf).toHaveLength(1);
    waveformDraw(run); expect(await run.work).toBe(true);
    waveformReady(run); expect(run.h.raf).toHaveLength(0);
    expect(run.pair.render.kinds()).toEqual(["stage","show","ecg-view"]);
  });

  it("rejects unusable metadata or extent without publishing", async () => {
    for (const fields of [{deviceWidth:0},{deviceHeight:4294967296},{metadata:{...WAVE_READY.metadata,parseCount:0}},
      {view:{...WAVE_READY.view,visible:[true,false]}},{samples:[1]},{view:{...WAVE_READY.view,timeSpan:Infinity}}]) {
      const run = await waveformMiss(); waveformReady(run,fields);
      expect(await run.work).toBe(false); expect(run.vp.remoteDisplayed).toBe(false);
      expect(run.pair.render.kinds()).not.toContain("ecg-view");
    }
  });

  it("source refusal is generation-qualified and terminal without borrowing a show id", async () => {
    const run = await waveformMiss();
    for (const fields of [{generation:6},{decodeGeneration:2},{code:"untrusted"},{id:run.showId}]) {
      run.pair.render.deliver({kind:"source-refused",generation:7,decodeGeneration:3,code:"waveform-record",...fields});
      expect(run.h.context.remoteOwner).not.toBeNull();
    }
    run.pair.render.deliver({kind:"source-refused",generation:7,decodeGeneration:3,code:"waveform-record"});
    expect(await run.work).toBe(false); expect(run.vp.remoteDisplayed).toBe(false);
    waveformReady(run); expect(run.h.raf).toHaveLength(0);
  });

  it("false or malformed draw acknowledgement does not activate", async () => {
    for (const fields of [{drawn:false},{readout:{channel:0}},{ok:false,code:1}]) {
      const run = await waveformMiss(); waveformReady(run); waveformDraw(run,fields);
      expect(await run.work).toBe(false); expect(run.vp.remoteDisplayed).toBe(false);
    }
  });

  it("a replaced choice and Show local retire an old default-view ACK", async () => {
    const run = await waveformMiss(); waveformReady(run);
    for (const callback of run.h.raf.splice(0)) callback();
    const draw = lastRemoteMessage(run.pair.render,"ecg-view");
    run.h.call("remoteNextChoice",run.h.context.remoteOwner,run.pair);
    run.pair.render.deliver({kind:"ecg-view",id:draw.id,ok:true,generation:7,intent:5,frame:0,drawn:true,readout:null,caliper:null});
    expect(run.vp.remoteDisplayed).toBe(false);
    run.h.call("remoteRelease"); expect(await run.work).toBe(false);
  });
});


describe("remote waveform stale publication boundaries", () => {
  it("ignores wrong generation/intent/frame draw replies before consuming the current ACK", async () => {
    const run = await waveformMiss(); waveformReady(run);
    for (const callback of run.h.raf.splice(0)) callback();
    const draw = lastRemoteMessage(run.pair.render,"ecg-view");
    for (const change of [{generation:6},{intent:4},{frame:1}]) {
      run.pair.render.deliver({kind:"ecg-view",id:draw.id,ok:true,generation:7,intent:5,frame:0,drawn:true,readout:null,caliper:null,...change});
      expect(run.vp.remoteDisplayed).toBe(false); expect(run.pair.pending.has(draw.id as number)).toBe(true);
    }
    run.pair.render.deliver({kind:"ecg-view",id:draw.id,ok:true,generation:7,intent:5,frame:0,drawn:true,readout:null,caliper:null});
    expect(await run.work).toBe(true);
  });

  it("does not accept image facts or a late source packet after the viewport load changes", async () => {
    const run = await waveformMiss();
    run.pair.render.deliver({kind:"facts",id:run.showId,generation:7,intent:5,frame:0,facts:FACTS});
    expect(run.h.raf).toHaveLength(0);
    run.vp.loadToken = 2;
    waveformReady(run);
    run.pair.render.deliver({kind:"source-refused",generation:7,decodeGeneration:3,code:"waveform-record"});
    expect(run.h.raf).toHaveLength(0); expect(run.vp.remoteDisplayed).toBe(false);
    run.h.call("remoteRelease"); expect(await run.work).toBe(false);
  });

  it("preserves the displayed bitmap on a later source fault until explicit Show local", async () => {
    const run = await waveformMiss(); waveformReady(run); waveformDraw(run); expect(await run.work).toBe(true);
    const bitmap = domOf(run.vp).remoteWrap.children[0];
    run.pair.render.deliver({kind:"source-refused",generation:7,decodeGeneration:3,code:"waveform-record"});
    expect(run.vp.remoteDisplayed).toBe(true); expect(domOf(run.vp).remoteWrap.children[0]).toBe(bitmap);
    expect(run.h.state.textContent).toContain("waveform-record");
    expect(run.h.context.showIndex).not.toHaveBeenCalled();
    waveformReady(run); expect(run.h.raf).toHaveLength(0);
    run.h.call("remoteRelease"); expect(run.vp.remoteDisplayed).toBe(false);
  });
});

// remote.rs no-window colour disposition, emitted from its actual native
// facts writer. The observed64x64 RGB shape occupies49152 bytes, not stored mono bytes.
const RGB_NO_WINDOW_FACTS = { ...FACTS, kind: 1, columns: 64, rows: 64, sampleLen: 49152, windowCenter: 0, windowWidth: 0,
  windowFn: 0, windowSource: 1, windowIndex: 0xffffffff };

describe("native RGB no-window facts admission", () => {
  it("publishes native no-window RGB with geometry only and no manufactured window", async () => {
    const run = await decoding(); const owner = run.h.context.remoteOwner as Record<string, unknown>;
    for (const tuple of [{ id: 9999 }, { generation: 8 }, { intent: 6 }, { frame: 1 }]) {
      run.pair.render.deliver({ kind: "facts", id: run.showId, frame: 0, facts: RGB_NO_WINDOW_FACTS,
        generation: 7, intent: 5, via: "decode", ...tuple });
      expect(run.h.raf).toHaveLength(0); expect(owner.facts).toBeNull();
      expect(run.pair.pending.has(run.showId)).toBe(true);
    }
    run.pair.render.deliver({ kind: "facts", id: run.showId, frame: 0, facts: RGB_NO_WINDOW_FACTS,
      generation: 7, intent: 5, via: "decode" });
    expect(run.h.raf).toHaveLength(1);
    expect(flushCamera(run)).toEqual(replayGold({ colour: true, columns: 64, rows: 64 }));
    expect(owner.facts).toEqual(RGB_NO_WINDOW_FACTS); expect(owner.remoteWindow).toBeNull();
    acknowledgePresentation(run);
    const settle = lastRemoteMessage(run.pair.render, "settle");
    run.pair.render.deliver({ kind: "status", id: settle.id, ok: true, published: 0, generation: 7, intent: 5 });
    expect(await run.work).toBe(true); expect(run.vp.remoteDisplayed).toBe(true);
    click(run, "rotate"); expect(flushCamera(run)).toEqual(replayGold({ colour: true, columns: 64, rows: 64, rotation: Math.PI / 2 }));
    expect(owner.remoteWindow).toBeNull();
    click(run, "reset"); expect(flushCamera(run)).toEqual(replayGold({ colour: true, columns: 64, rows: 64 }));
    expect(owner.remoteWindow).toBeNull();
  });

  it("retains a usable mono window and refuses mono zero-window with exact cleanup", async () => {
    const valid = await published();
    expect(new Uint8Array(lastRemoteMessage(valid.pair.render, "commands").buffer as ArrayBuffer)).toEqual(replayGold());
    const invalid = await decoding();
    invalid.pair.render.deliver({ kind: "facts", id: invalid.showId, frame: 0,
      facts: { ...FACTS, windowWidth: 0 }, generation: 7, intent: 5, via: "decode" });
    expect(await invalid.work).toBe(false); expect(invalid.h.raf).toHaveLength(0);
    expect(lastRemoteMessage(invalid.pair.decode, "release").generation).toBe(3);
    expect(lastRemoteMessage(invalid.pair.render, "release").generation).toBe(7);
    expect(invalid.h.context.remoteOwner).toBeNull(); expect(invalid.pair.odd.size).toBe(0);
  });

  it("retains RGB scalar, dimension, frame, kind and invert refusal guards", async () => {
    for (const fields of [{ windowCenter: NaN }, { windowCenter: Infinity }, { windowWidth: NaN }, { windowWidth: Infinity }, { windowWidth: -1 },
      { windowFn: -1 }, { windowFn: 0.5 }, { windowFn: 3 }, { kind: 2 }, { invert: 2 }, { columns: 0 }, { rows: 0 }, { frames: 0 }]) {
      const run = await decoding();
      run.pair.render.deliver({ kind: "facts", id: run.showId, frame: 0,
        facts: { ...RGB_NO_WINDOW_FACTS, ...fields }, generation: 7, intent: 5, via: "decode" });
      expect(await run.work).toBe(false); expect(run.h.raf).toHaveLength(0);
      expect(lastRemoteMessage(run.pair.decode, "release").generation).toBe(3);
      expect(lastRemoteMessage(run.pair.render, "release").generation).toBe(7);
      expect(run.h.context.remoteOwner).toBeNull(); expect(run.pair.odd.size).toBe(0);
    }
  });
});

// The lead ruling after the browser slice's review pass 1: the remote
// route's request window is chosen by the same rule the local request
// uses, so an active preset is a request window on both routes and a
// preset-chosen cell applies the same window on both routes. Each route
// quantizes through its own path, the measured divergence of the ruling
// after review pass 2. The catalogue rows carry the preset's own pair,
// the same rows the DICOMweb panel offers.
describe("the remote request window's preset choice", () => {
  const NO_WINDOW = { windowSource: 2, windowCenter: 0, windowWidth: 0, windowIndex: 0xffffffff };

  function deliverNoWindowFacts(run: Awaited<ReturnType<typeof decoding>>) {
    run.pair.render.deliver({ kind: "facts", id: run.showId, frame: 0,
      facts: { ...FACTS, ...NO_WINDOW }, generation: 7, intent: 5, via: "decode" });
  }

  it("applies a preset-chosen cell's preset window to a refused own window", async () => {
    const run = await decoding({ fixturePresets: RELAY_PRESETS });
    run.vp.activePreset = "lung";
    deliverNoWindowFacts(run);
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    expect(owner.remoteWindow).toEqual({ center: -333, width: 777, fn: "linear" });
    expect(flushCamera(run)).toEqual(replayGold({ centre: -333, width: 777 }));
    acknowledgePresentation(run);
    const settle = lastRemoteMessage(run.pair.render, "settle");
    run.pair.render.deliver({ kind: "status", id: settle.id, ok: true, published: 0, generation: 7, intent: 5 });
    expect(await run.work).toBe(true);
    expect(run.vp.remoteDisplayed).toBe(true);
  });

  it("refuses the code window when the cell's preset names no catalogue row", async () => {
    const run = await decoding({});
    run.vp.activePreset = "lung";
    deliverNoWindowFacts(run);
    expect(await run.work).toBe(false);
    expect(run.vp.remoteDisplayed).toBe(false);
    expect(run.h.state.textContent).toContain("Code window");
  });
});

describe("remote waveform draw reply discriminant", () => {
  it("does not treat a status-shaped success as a draw acknowledgement", async () => {
    const run = await waveformMiss(); waveformReady(run);
    for (const callback of run.h.raf.splice(0)) callback();
    const draw = lastRemoteMessage(run.pair.render,"ecg-view");
    run.pair.render.deliver({kind:"status",id:draw.id,ok:true,generation:7,intent:5,frame:0,drawn:true,readout:null,caliper:null});
    expect(run.vp.remoteDisplayed).toBe(false);
    expect(run.pair.pending.has(draw.id as number)).toBe(true);
    run.pair.render.deliver({kind:"ecg-view",id:draw.id,ok:true,generation:7,intent:5,frame:0,drawn:true,readout:null,caliper:null});
    expect(await run.work).toBe(true);
  });
});


describe("remote waveform native draw refusal", () => {
  it("still consumes a real error status and resolves Display false", async () => {
    const run = await waveformMiss(); waveformReady(run);
    for (const callback of run.h.raf.splice(0)) callback();
    const draw = lastRemoteMessage(run.pair.render,"ecg-view");
    run.pair.render.deliver({kind:"status",id:draw.id,ok:false,code:"waveform-record"});
    expect(await run.work).toBe(false); expect(run.vp.remoteDisplayed).toBe(false);
    expect(run.pair.pending.has(draw.id as number)).toBe(false);
    run.pair.render.deliver({kind:"ecg-view",id:draw.id,ok:true,generation:7,intent:5,frame:0,drawn:true,readout:null,caliper:null});
    expect(run.vp.remoteDisplayed).toBe(false);
  });
});

async function interactiveWaveform(fields:Record<string,unknown> = {}) {
  const run = await waveformMiss(); waveformReady(run,fields); waveformDraw(run); expect(await run.work).toBe(true);
  return run;
}

describe("remote ECG interactive page controls", () => {
  it("routes the canonical wheel magnitude and axes through the owned remote view", async () => {
    for (const axes of [{ctrlKey:false,shiftKey:false,span:.5,scale:2}, {ctrlKey:true,shiftKey:false,span:.5,scale:1}, {ctrlKey:false,shiftKey:true,span:1,scale:2}]) {
      const run = await interactiveWaveform();
      run.h.call("onWheel", {clientX:100,clientY:75,deltaY:-400,deltaX:0,preventDefault:vi.fn(),...axes});
      const owner = run.h.context.remoteOwner as {waveform:{view:Record<string,unknown>}};
      expect(owner.waveform.view.timeSpan).toBe(axes.span);
      expect(owner.waveform.view.amplitudeScale).toBe(axes.scale);
      expect(owner.waveform.view.timeStart).toBe(axes.ctrlKey || !axes.shiftKey ? .125 : 0);
    }
  });
});


function remoteToolbar(run: Awaited<ReturnType<typeof interactiveWaveform>>) {
  const doc = run.h.context.document as {getElementById(id:string):FakeNode};
  const home=doc.getElementById("inspector"), controls=doc.getElementById("ecg-controls");
  if (!controls.parentNode) home.append(controls);
  for (const name of ["signalInputOwner","signalCurrent","placeSignalControls","syncSignalControls"]) runInContext(functions.get(name)!,run.h.context);
  run.h.call("syncSignalControls");
  return {doc,home,controls,
    button:(label:string)=>controls.children.find(child=>(child as FakeNode).textContent===label) as FakeNode,
    check:(index:number)=>(controls.children[index] as FakeNode).children.find(child=>typeof child === "object") as FakeNode,
    output:(id:string)=>controls.children.find(child=>(child as {id?:string}).id===id) as FakeNode};
}
function interactiveAck(run:Awaited<ReturnType<typeof interactiveWaveform>>, fields:Record<string,unknown>={}) {
  for (const callback of run.h.raf.splice(0)) callback();
  const batch=lastRemoteMessage(run.pair.render,"ecg-view");
  run.pair.render.deliver({kind:"ecg-view",id:batch.id,ok:true,generation:7,intent:5,frame:0,drawn:true,readout:null,caliper:null,...fields});
  return batch;
}

describe("remote ECG toolbar, points and callback ownership",()=>{
  it("reuses one physically reachable toolbar and coalesces current controls across their own choices",async()=>{
    const run=await interactiveWaveform(), ui=remoteToolbar(run);
    expect(ui.controls.parentNode).toBe(ui.doc.getElementById("remote"));
    const channel=ui.check(0),grid=ui.check(1),width=ui.check(2),plus=ui.button("Amplitude +");
    channel.checked=false;channel.emit("change");grid.checked=false;grid.emit("change");width.value="3";width.emit("change");plus.click();
    expect(run.h.raf).toHaveLength(1);
    const batch=interactiveAck(run);
    expect(batch.view).toMatchObject({visible:[false],showGrid:false,lineWidth:3,amplitudeScale:2});
    plus.click();interactiveAck(run);
    expect((lastRemoteMessage(run.pair.render,"ecg-view").view as {amplitudeScale:number}).amplitudeScale).toBe(4);
    expect(run.pair.render.kinds().filter(kind=>["commands","settle"].includes(kind))).toEqual([]);
    run.h.call("remoteRelease");
    // Actual ordinary sync returns the same control set to its inspector home.
    run.h.context.activeViewport=()=>null;run.h.call("syncSignalControls");
    expect(ui.controls.parentNode).toBe(ui.home);
  });

  it("maps client points once through actual extent at DPR1/2, never the placeholder or DPR a second time",async()=>{
    for (const width of [400,800]) {
      const run=await interactiveWaveform({deviceWidth:width,deviceHeight:width*3/4});
      run.pair.canvas.width=300;run.pair.canvas.height=150;
      run.pair.canvas.getBoundingClientRect=()=>({left:10,top:20,width:400,height:300});
      (run.h.context.window as {devicePixelRatio:number}).devicePixelRatio=width/400;
      Object.assign(domOf(run.vp).cell,{clientWidth:400,clientHeight:300});
      Object.assign(run.pair,{boundWidth:400,boundHeight:300,boundDpr:width/400});
      run.h.call("remoteWaveformReadout",run.vp,{clientX:110,clientY:95});
      const batch=interactiveAck(run);
      expect(batch.readout).toEqual({x:width/4,y:width*3/16});
    }
  });

  it("relays only renderer channel/value/unit results, including start-lane caliper1s/2mV and raw/no-sample",async()=>{
    const run=await interactiveWaveform({metadata:{channels:[{label:"II",unit:"mV",status:null},{label:"raw",unit:"",status:null}],parseCount:1},view:{...WAVE_READY.view,visible:[true,true]}}),ui=remoteToolbar(run);
    ui.button("Caliper").click();interactiveAck(run);
    run.h.call("onPointerDown",{button:0,pointerId:9,clientX:0,clientY:50,preventDefault:vi.fn()});
    run.h.call("onPointerMove",{pointerId:9,clientX:400*500/501,clientY:250});
    const batch=interactiveAck(run,{readout:{channel:1,timeSeconds:1,value:7,unit:""},caliper:{channel:0,deltaSeconds:1,deltaValue:2,unit:"mV"}});
    expect(batch.caliper).toEqual({p0:{x:0,y:100},p1:{x:800*500/501,y:500}});
    expect(ui.output("ecg-caliper-readout").textContent).toBe("II: 1 s, 2 mV");
    expect(ui.output("ecg-readout").textContent).toBe("raw: 1 s, 7");
    run.h.call("onPointerUp",{type:"pointercancel",pointerId:9});interactiveAck(run);
    run.h.call("remoteWaveformReadout",run.vp,{clientX:10,clientY:50});interactiveAck(run,{readout:null});
    expect(ui.output("ecg-readout").textContent).toBe("no sample");
  });

  it("retires old readout ACKs at the next geometry choice and preserves the latest desired view",async()=>{
    const run=await interactiveWaveform(),ui=remoteToolbar(run);
    run.h.call("remoteWaveformReadout",run.vp,{clientX:100,clientY:50});
    for(const callback of run.h.raf.splice(0))callback();
    const old=lastRemoteMessage(run.pair.render,"ecg-view");
    ui.button("Amplitude +").click();
    run.pair.render.deliver({kind:"ecg-view",id:old.id,ok:true,generation:7,intent:5,frame:0,drawn:true,readout:{channel:0,timeSeconds:0,value:999,unit:"mV"},caliper:null});
    expect(ui.output("ecg-readout").textContent).toBe("");
    expect((run.h.context.remoteOwner as {waveform:{view:{amplitudeScale:number}}}).waveform.view.amplitudeScale).toBe(2);
    interactiveAck(run);expect(ui.output("ecg-readout").textContent).toBe("");
  });

  it("keeps stale controls dead after clear/rebuild ABA but lets the new controls work",async()=>{
    const run=await interactiveWaveform(),ui=remoteToolbar(run),old=ui.button("Amplitude +");
    const owner=run.h.context.remoteOwner as {waveform:unknown};
    run.h.call("remoteClearWaveformInput",run.vp,owner.waveform);
    run.h.call("syncSignalControls");
    old.click();expect(run.h.raf).toHaveLength(0);
    ui.button("Amplitude +").click();expect(run.h.raf).toHaveLength(1);interactiveAck(run);
    expect((owner.waveform as {view:{amplitudeScale:number}}).view.amplitudeScale).toBe(2);
  });

  it("pans with device deltas and the current span without local image geometry",async()=>{
    const run=await interactiveWaveform();remoteToolbar(run);
    run.h.call("onPointerDown",{button:0,pointerId:8,clientX:100,clientY:50,preventDefault:vi.fn()});
    run.h.call("onPointerMove",{pointerId:8,clientX:200,clientY:100});
    const batch=interactiveAck(run);
    expect(batch.view).toMatchObject({timeStart:-.25,amplitudeOffset:-100});
    expect(batch.readout).toBeNull();expect(batch.caliper).toBeNull();
  });
});


describe("remote ECG input retirement and literal wheel detail",()=>{
  it("uses the literal deltaY -1 factor instead of a sign-only step",async()=>{
    const run=await interactiveWaveform();
    run.h.call("onWheel",{clientX:0,clientY:0,deltaX:0,deltaY:-1,ctrlKey:false,shiftKey:false,preventDefault:vi.fn()});
    const batch=interactiveAck(run);
    expect((batch.view as {amplitudeScale:number}).amplitudeScale).toBe(1.001734370234696);
    expect((batch.view as {timeSpan:number}).timeSpan).toBe(0.9982686325973925);
  });

  it("retires actual active-cell and visibility UI lifetimes, keeping old callbacks dead after ABA",async()=>{
    const run=await interactiveWaveform(),ui=remoteToolbar(run),old=ui.button("Amplitude +");
    const other=fixtureViewport({cell:1});
    run.h.context.viewports=[run.vp,other];run.h.context.syncActiveOutline=vi.fn();
    for(const name of ["setActive","syncControls"])runInContext(functions.get(name)!,run.h.context);
    run.h.call("setActive",1);run.h.call("setActive",0);
    old.click();expect(run.h.raf).toHaveLength(0);
    const current=ui.button("Amplitude +");current.click();interactiveAck(run);
    const doc=run.h.context.document as {visibilityState:string};
    doc.visibilityState="hidden";run.h.call("remoteVisibilityChanged");
    doc.visibilityState="visible";run.h.call("remoteVisibilityChanged");
    // Reveal needs a new current geometry ACK even when the physical size
    // did not change. The old toolbar callback cannot add another choice.
    const queued=run.h.raf.length;current.click();expect(run.h.raf).toHaveLength(queued);
    for(const callback of run.h.raf.splice(0))callback();
    const resize=lastRemoteMessage(run.pair.render,"resize");
    run.pair.render.deliver({kind:"resize",id:resize.id,ok:true,generation:7,intent:5,frame:0,deviceWidth:800,deviceHeight:600,drawn:false});
    ui.button("Amplitude +").click();const batch=interactiveAck(run);
    expect((batch.view as {amplitudeScale:number}).amplitudeScale).toBe(4);
  });

  it("clears hover output when the pointer leaves its source and rejects the old pending result",async()=>{
    const run=await interactiveWaveform(),ui=remoteToolbar(run);
    run.h.call("pointReadout",{clientX:100,clientY:50,target:{closest:()=>null}});
    for(const callback of run.h.raf.splice(0))callback();
    const old=lastRemoteMessage(run.pair.render,"ecg-view");
    run.h.context.viewportAt=()=>null;
    run.h.call("pointReadout",{clientX:500,clientY:500});
    run.pair.render.deliver({kind:"ecg-view",id:old.id,ok:true,generation:7,intent:5,frame:0,drawn:true,readout:{channel:0,timeSeconds:0,value:123,unit:"mV"},caliper:null});
    expect(ui.output("ecg-readout").textContent).toBe("");
    expect(interactiveAck(run).readout).toBeNull();
  });

  it("Escape and pointer cancellation retire captured remote calipers without touching held local samples",async()=>{
    const run=await interactiveWaveform(),ui=remoteToolbar(run);
    ui.button("Caliper").click();interactiveAck(run);
    run.h.call("onPointerDown",{button:0,pointerId:2,clientX:10,clientY:40,preventDefault:vi.fn()});
    run.h.call("onPointerMove",{pointerId:2,clientX:100,clientY:120});
    expect(run.pair.canvas.setPointerCapture).toHaveBeenCalledWith(2);
    run.h.call("onKey",{key:"Escape"});
    expect(interactiveAck(run).caliper).toBeNull();
    expect(run.pair.canvas.releasePointerCapture).toHaveBeenCalledWith(2);
    const waveform=(run.h.context.remoteOwner as {waveform:{gesture:unknown;caliperEnabled:boolean}}).waveform;
    expect(waveform.gesture).toBeNull();expect(waveform.caliperEnabled).toBe(false);
  });

  it("rejects malformed or nonfinite renderer readouts while retaining the already displayed source bitmap",async()=>{
    for(const result of [{channel:1,timeSeconds:0,value:1,unit:"mV"},{channel:0,timeSeconds:Infinity,value:1,unit:"mV"},{channel:0,timeSeconds:0,value:1,unit:"mV",samples:[1]}]){
      const run=await interactiveWaveform();remoteToolbar(run);
      run.h.call("remoteWaveformReadout",run.vp,{clientX:10,clientY:50});
      interactiveAck(run,{readout:result});
      expect(run.vp.remoteDisplayed).toBe(true);
      expect((run.h.context.remoteOwner as {frameFailed:boolean}).frameFailed).toBe(true);
      expect(run.h.state.textContent).toContain("could not be drawn");
    }
  });
});

describe("remote ECG independent control repair",()=>{
  it("disposes live capture, overlay, toolbar and callbacks directly without a visibility event",async()=>{
    const run=await interactiveWaveform(),ui=remoteToolbar(run),old=ui.button("Amplitude +");
    ui.button("Caliper").click();interactiveAck(run);
    run.h.call("onPointerDown",{button:0,pointerId:17,clientX:10,clientY:40,preventDefault:vi.fn()});
    run.h.call("onPointerMove",{pointerId:17,clientX:100,clientY:120});
    const waveform=(run.h.context.remoteOwner as {waveform:{gesture:unknown;readoutPoint:unknown;caliperPoints:unknown;ui:unknown;overlay:FakeNode|null}}).waveform;
    const overlay=waveform.overlay!; expect(overlay.parentNode).toBe(domOf(run.vp).remoteWrap);
    const callbacks=run.h.raf.splice(0);for(const callback of callbacks)callback();
    const former=lastRemoteMessage(run.pair.render,"ecg-view"),posts=run.pair.render.messages.length;
    expect(run.pair.pending.has(former.id as number)).toBe(true);
    expect((run.h.context.document as {visibilityState:string}).visibilityState).toBe("visible");
    run.h.call("remotePairDisposeAll");
    expect(run.pair.canvas.releasePointerCapture).toHaveBeenCalledExactlyOnceWith(17);
    expect(waveform.gesture).toBeNull();expect(waveform.readoutPoint).toBeNull();expect(waveform.caliperPoints).toBeNull();
    expect(waveform.ui).toBeNull();expect(waveform.overlay).toBeNull();expect(overlay.parentNode).toBeNull();
    expect((ui.controls as FakeNode&{signalOwner:unknown}).signalOwner).toBeNull();expect(ui.controls.hidden).toBe(true);
    expect(run.pair.pending.size).toBe(0);expect(run.pair.batch).toBeNull();
    expect((run.h.context.remotePairs as Map<number,unknown>).size).toBe(0);
    for(const callback of callbacks)callback();old.click();
    run.pair.render.deliver({kind:"ecg-view",id:former.id,ok:true,generation:7,intent:5,frame:0,drawn:true,readout:null,caliper:null});
    expect(run.pair.render.messages.length).toBe(posts);expect(waveform.ui).toBeNull();
  });

  it.each([{deltaSeconds:-1,deltaValue:2},{deltaSeconds:1,deltaValue:-2}])("rejects negative caliper differences from a current ACK %j",async result=>{
    const run=await interactiveWaveform(),ui=remoteToolbar(run);
    ui.button("Caliper").click();interactiveAck(run);
    run.h.call("onPointerDown",{button:0,pointerId:7,clientX:10,clientY:40,preventDefault:vi.fn()});
    run.h.call("onPointerMove",{pointerId:7,clientX:100,clientY:120});
    const output=ui.output("ecg-caliper-readout");
    interactiveAck(run,{readout:{channel:0,timeSeconds:0,value:1,unit:"mV"},caliper:{channel:0,unit:"mV",...result}});
    expect((run.h.context.remoteOwner as {frameFailed:boolean}).frameFailed).toBe(true);
    expect(run.h.state.textContent).toContain("could not be drawn");expect(output.textContent).toBe("");
    expect(run.vp.remoteDisplayed).toBe(true);
  });

  it("accepts zero caliper differences and signed ordinary readout time/value",async()=>{
    const run=await interactiveWaveform(),ui=remoteToolbar(run);
    ui.button("Caliper").click();interactiveAck(run);
    run.h.call("onPointerDown",{button:0,pointerId:7,clientX:10,clientY:40,preventDefault:vi.fn()});
    run.h.call("onPointerMove",{pointerId:7,clientX:10,clientY:40});
    interactiveAck(run,{readout:{channel:0,timeSeconds:-1,value:-2,unit:"mV"},caliper:{channel:0,deltaSeconds:0,deltaValue:0,unit:"mV"}});
    expect(ui.output("ecg-readout").textContent).toBe("II: -1 s, -2 mV");
    expect(ui.output("ecg-caliper-readout").textContent).toBe("II: 0 s, 0 mV");
    expect((run.h.context.remoteOwner as {frameFailed:boolean}).frameFailed).toBe(false);
  });

  it("leaves another cell's local image drag alone during direct disposal",async()=>{
    const run=await interactiveWaveform();
    const local={cell:1,id:91,mode:"pan"};run.h.context.drag=local;
    run.h.call("remotePairDisposeAll");expect(run.h.context.drag).toBe(local);
  });
});


describe("remote ECG direct disposal queued ownership",()=>{
  it("cancels the owned queued RAF and prevents its saved callback or UI callback from sending",async()=>{
    const run=await interactiveWaveform(),ui=remoteToolbar(run),old=ui.button("Amplitude +");
    const cancel=vi.fn();run.h.context.cancelAnimationFrame=cancel;
    old.click();const callbacks=run.h.raf.splice(0),count=run.pair.render.messages.length;
    expect(callbacks).toHaveLength(1);
    run.h.call("remotePairDisposeAll");
    expect(cancel).toHaveBeenCalledOnce();expect(run.pair.batch).toBeNull();
    for(const callback of callbacks)callback();old.click();
    expect(run.pair.render.messages.length).toBe(count);
  });
});


describe("remote ECG resize cohort lifetime", () => {
  it("keeps the displayed failure owner and Show local after a real pair canvas-fault", async () => {
    const run = await interactiveWaveform();
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    const heldLocal = { signal: run.vp.signal, paintedImage: run.vp.paintedImage, loadToken: run.vp.loadToken };
    run.pair.render.deliver({kind:"canvas-fault",code:"waveform-record"});
    expect(run.pair.dead).toBe(true);
    expect(run.pair.decode.terminated).toBe(true); expect(run.pair.render.terminated).toBe(true);
    expect(run.h.context.remoteOwner).toBe(owner); expect(owner.frameFailed).toBe(true);
    expect(owner.waveform).toBeNull(); expect(run.vp.remoteDisplayed).toBe(true);
    const wrapper=domOf(run.vp).remoteWrap as FakeNode;
    expect(wrapper.hidden).toBe(false); expect((wrapper.children[0] as FakeNode).getAttribute("role")).toBe("alert");
    expect((run.h.context.document as {getElementById(id:string):FakeNode}).getElementById("remote-local").hidden).toBe(false);
    expect({signal:run.vp.signal,paintedImage:run.vp.paintedImage,loadToken:run.vp.loadToken}).toEqual(heldLocal);
    run.h.call("remoteRelease"); expect(run.vp.remoteDisplayed).toBe(false);
    expect(wrapper.hidden).toBe(true);
  });

  it("retains the physical resize finalizer through Show local cancellation", async () => {
    const run = await interactiveWaveform();
    const owner = run.h.context.remoteOwner as Record<string, unknown>;
    const handle=vi.fn();
    run.pair.pending.set(700,{worker:"render",kind:"resize",owner,generation:7,intent:5,frame:0,handle});
    run.h.call("remoteRelease");
    expect(run.pair.pending.has(700)).toBe(true); expect(handle).not.toHaveBeenCalled();
    expect(run.vp.remoteDisplayed).toBe(false);
  });

  it("settles a pending Headers request with the registered sentence on a canvas fault", async () => {
    // F-249 lead amendment after review pass 2, N2: the canvas fault takes the
    // sheet half of the release a trap takes, so a pending metadata request
    // never leaves the sheet empty with no sentence.
    const run = await interactiveWaveform();
    for (const name of ["remoteHeadersRelease", "remoteHeadersSettle"]) runInContext(functions.get(name)!, run.h.context);
    const unread = "the rows could not be read. Display again and reopen the sheet.";
    const shown = vi.fn();
    // The cell keeps its failure card and stays remote, so Checks keeps the
    // remote sentence: the local file's Checks must not be painted.
    const checks = { sheet: null };
    const paintChecks = vi.fn(), checksNow = vi.fn();
    Object.assign(run.h.context, { REMOTE_HEADERS_UNREAD: unread, showHeaderMessage: shown, headerToken: 5,
      modal: { hidden: false }, headerRows: [], checks, paintChecks, checksNow,
      displayedImage: () => ({ file: "local-file" }), checksRows: fakeNode(), checksWrap: fakeNode(),
      checksScope: fakeNode(), checksModules: fakeNode(), checksMessage: fakeNode() });
    run.pair.pending.set(901, { worker: "decode", kind: "metadata", owner: run.h.context.remoteOwner, handle: vi.fn() });
    run.h.context.remoteHeaders = { token: 5, pair: run.pair, id: 901, owner: run.h.context.remoteOwner };
    run.h.context.remoteHeadersSheet = { token: 5, vp: run.vp, painted: false };
    run.pair.render.deliver({kind:"canvas-fault",code:"waveform-record"});
    expect(run.pair.dead).toBe(true);
    expect(shown).toHaveBeenCalledWith(unread);
    expect(run.h.context.remoteHeaders).toBeNull();
    expect(run.vp.remoteDisplayed).toBe(true);
    expect(checks.sheet).toBeNull();
    expect(paintChecks).not.toHaveBeenCalled();
    expect(checksNow).not.toHaveBeenCalled();
  });

  it("leaves Checks in its no-file state when a remote cell with no local image is released", () => {
    // F-249 lead amendment after review pass 3, N3: a cell with no local
    // image has no file to check, so the release must not write "Checking.".
    const h = page(["remoteHeadersRelease", "remoteHeadersSettle", "checksOpen", "checksNow", "paintChecks"]);
    const message = fakeNode(), wrap = fakeNode(), rows = fakeNode();
    message.textContent = "A prior remote Checks result.";
    const checks = { sheet: null, failure: null };
    const pumpChecks = vi.fn(), shown = vi.fn();
    const vp = { cell: 1 };
    Object.assign(h.context, { remoteHeaders: null, remoteHeadersSheet: { token: 3, vp, painted: true }, headerToken: 3,
      modal: { hidden: false }, headerRows: [{}], checks, pumpChecks, checksResult: () => null, displayedImage: () => null,
      activeViewport: () => vp, showHeaderMessage: shown, REMOTE_HEADERS_UNREAD: "unread", checksRows: rows, checksWrap: wrap,
      checksScope: fakeNode(), checksModules: fakeNode(), checksMessage: message });
    h.call("remoteHeadersRelease", true);
    expect(shown).toHaveBeenCalledWith("unread");
    expect(pumpChecks).not.toHaveBeenCalled();
    expect(message.textContent).toBe("");
    expect(wrap.hidden).toBe(true);
    expect(checks.sheet).toMatchObject({ target: null, vp, token: 3 });
    expect(h.context.remoteHeadersSheet).toBeNull();
  });

  it("does not accept a malformed canvas-fault as authority over a live pair", async () => {
    const run = await interactiveWaveform(), owner=run.h.context.remoteOwner;
    for(const message of [{kind:"canvas-fault",code:"other"},{kind:"canvas-fault",code:"waveform-record",extra:1}]) run.pair.render.deliver(message);
    expect(run.pair.dead).toBe(false); expect(run.h.context.remoteOwner).toBe(owner);
    expect(run.vp.remoteDisplayed).toBe(true);
  });
});


function queueWaveResize(run:Awaited<ReturnType<typeof interactiveWaveform>>,width=500,height=350,dpr=2) {
  Object.assign(domOf(run.vp).cell,{clientWidth:width,clientHeight:height});
  (run.h.context.window as {devicePixelRatio:number}).devicePixelRatio=dpr;
  run.h.call("remoteLayoutWaveform",run.vp);
}
function flushWaveResize(run:Awaited<ReturnType<typeof interactiveWaveform>>) {
  for(const callback of run.h.raf.splice(0))callback();
  return lastRemoteMessage(run.pair.render,"resize");
}
function replyWaveResize(run:Awaited<ReturnType<typeof interactiveWaveform>>,message:Record<string,unknown>,changes:Record<string,unknown>={}) {
  run.pair.render.deliver({kind:"resize",id:message.id,ok:true,generation:7,intent:5,frame:0,deviceWidth:1000,deviceHeight:700,drawn:true,...changes});
}

describe("remote ECG page resize choices and physical outcomes",()=>{
  it("coalesces latest geometry in the existing RAF and retires old points before sending",async()=>{
    const run=await interactiveWaveform(),owner=run.h.context.remoteOwner as Record<string,unknown>;
    const waveform=owner.waveform as Record<string,unknown>;
    waveform.readoutPoint={x:10,y:20};waveform.caliperPoints={p0:{x:0,y:0},p1:{x:1,y:1}};
    queueWaveResize(run);
    expect(waveform.readoutPoint).toBeNull();expect(waveform.caliperPoints).toBeNull();
    expect(run.h.call("remoteWaveformInput",run.vp)).toBeNull();
    run.h.call("remoteWaveformReadout",run.vp,{clientX:200,clientY:150});
    queueWaveResize(run,600,400,2);expect(run.h.raf).toHaveLength(1);
    const message=flushWaveResize(run);
    expect(message).toEqual({kind:"resize",id:message.id,generation:7,intent:5,frame:0,width:600,height:400,dpr:2,view:WAVE_READY.view});
    expect(run.pair.render.kinds().filter(k=>k==="resize")).toHaveLength(1);
    expect(run.pair.render.kinds().filter(k=>["commands","settle"].includes(k))).toEqual([]);
    replyWaveResize(run,message,{deviceWidth:1200,deviceHeight:800});
    expect(waveform).toMatchObject({deviceWidth:1200,deviceHeight:800,geometryPending:null,view:WAVE_READY.view});
    expect(run.h.call("remoteWaveformInput",run.vp)).toBe(waveform);
    run.h.call("remoteWaveformReadout",run.vp,{clientX:100,clientY:75});
    const next=interactiveAck(run);expect(next.readout).toEqual({x:300,y:200});
  });

  it("restores only the refused accepted view and retries only a changed valid geometry",async()=>{
    const run=await interactiveWaveform(),owner=run.h.context.remoteOwner as Record<string,unknown>,waveform=owner.waveform as Record<string,unknown>;
    const view=waveform.view as Record<string,unknown>;view.amplitudeScale=2;
    queueWaveResize(run);const message=flushWaveResize(run);
    run.pair.render.deliver({kind:"resize",id:message.id,ok:false,code:"waveform-record",generation:7,intent:5,frame:0,
      deviceWidth:800,deviceHeight:600,view:{...WAVE_READY.view,visible:[true]}});
    expect(waveform.view).toEqual(WAVE_READY.view);expect(owner.frameFailed).toBe(false);
    expect(waveform).toMatchObject({deviceWidth:800,deviceHeight:600,geometryPending:{refused:true}});
    expect(run.pair).toMatchObject({boundWidth:400,boundHeight:300,boundDpr:1});
    run.h.call("remoteLayoutWaveform",run.vp);expect(run.h.raf).toHaveLength(0);
    expect(run.h.call("remoteWaveformInput",run.vp)).toBeNull();
    queueWaveResize(run,450,320,1);const retry=flushWaveResize(run);
    replyWaveResize(run,retry,{deviceWidth:450,deviceHeight:320});
    expect(run.h.call("remoteWaveformInput",run.vp)).toBe(waveform);
    expect(waveform.view).toEqual(WAVE_READY.view);
  });

  it("finishes real captured physical bookkeeping after Show local, without publishing",async()=>{
    const run=await interactiveWaveform(),owner=run.h.context.remoteOwner as Record<string,unknown>;
    queueWaveResize(run);const message=flushWaveResize(run);
    run.h.call("remoteRelease");expect(run.pair.pending.has(message.id as number)).toBe(true);
    expect(owner.cancelled).toBe(true);expect(run.vp.remoteDisplayed).toBe(false);
    replyWaveResize(run,message);
    expect(run.pair).toMatchObject({boundWidth:500,boundHeight:350,boundDpr:2});
    expect(run.pair.pending.has(message.id as number)).toBe(false);
    expect(run.h.context.remoteOwner).toBeNull();expect(run.vp.remoteDisplayed).toBe(false);
    expect(domOf(run.vp).remoteWrap.hidden).toBe(true);
  });

  it("does not let generic success or a foreign tuple consume the resize finalizer",async()=>{
    const run=await interactiveWaveform();queueWaveResize(run);const message=flushWaveResize(run);
    run.pair.render.deliver({kind:"status",id:message.id,ok:true,generation:7,intent:5});
    replyWaveResize(run,message,{generation:6});replyWaveResize(run,message,{intent:4});
    expect(run.pair.pending.has(message.id as number)).toBe(true);
    expect(run.pair).toMatchObject({boundWidth:400,boundHeight:300,boundDpr:1});
    replyWaveResize(run,message);expect(run.pair.pending.has(message.id as number)).toBe(false);
    expect(run.pair).toMatchObject({boundWidth:500,boundHeight:350,boundDpr:2});
  });

  it("requalifies geometry after UI cancellation without publishing an obsolete acknowledgement",async()=>{
    const run=await interactiveWaveform(),owner=run.h.context.remoteOwner as Record<string,unknown>,waveform=owner.waveform as Record<string,unknown>;
    queueWaveResize(run);const old=flushWaveResize(run);
    run.h.call("remoteClearWaveformInput",run.vp,waveform);
    replyWaveResize(run,old);
    expect(waveform.deviceWidth).toBe(800);expect(waveform.deviceHeight).toBe(600);
    expect(run.h.call("remoteWaveformInput",run.vp)).toBeNull();
    expect(run.h.raf).toHaveLength(1);const fresh=flushWaveResize(run);expect(fresh.id).not.toBe(old.id);
    replyWaveResize(run,fresh,{drawn:false});expect(waveform.deviceWidth).toBe(1000);
    expect(waveform.deviceHeight).toBe(700);expect(run.h.call("remoteWaveformInput",run.vp)).toBe(waveform);
  });

  it("waits for hidden geometry and resizes an inactive visible cell on reveal",async()=>{
    const run=await interactiveWaveform(),owner=run.h.context.remoteOwner as Record<string,unknown>,waveform=owner.waveform as Record<string,unknown>;
    Object.assign(domOf(run.vp).cell,{hidden:true,clientWidth:0,clientHeight:0});
    waveform.readoutPoint={x:10,y:20};run.h.call("remoteLayoutWaveform",run.vp);
    expect(waveform.readoutPoint).toBeNull();expect(run.h.raf).toHaveLength(0);
    expect(run.h.call("remoteWaveformInput",run.vp)).toBeNull();
    run.h.context.activeCell=1;Object.assign(domOf(run.vp).cell,{hidden:false});
    queueWaveResize(run);const message=flushWaveResize(run);replyWaveResize(run,message);
    expect(waveform).toMatchObject({deviceWidth:1000,deviceHeight:700,geometryPending:null});
    expect(run.pair).toMatchObject({boundWidth:500,boundHeight:350,boundDpr:2});
  });

  it("resizes a reused pair's first waveform after its required first successful draw",async()=>{
    const run=await waveformMiss();Object.assign(domOf(run.vp).cell,{clientWidth:500,clientHeight:350});
    waveformReady(run);expect(run.pair.render.kinds()).not.toContain("resize");
    waveformDraw(run);expect(await run.work).toBe(true);
    expect(run.h.raf).toHaveLength(1);const message=flushWaveResize(run);
    expect(message).toMatchObject({kind:"resize",width:500,height:350,dpr:1});
    expect(run.pair.decode.kinds().filter(k=>k==="decode")).toHaveLength(1);
    replyWaveResize(run,message,{deviceWidth:500,deviceHeight:350});
    expect(run.h.call("remoteWaveformInput",run.vp)).not.toBeNull();
  });

  it("retains no false canvas authority after a qualified malformed resize acknowledgement",async()=>{
    const run=await interactiveWaveform();queueWaveResize(run);const message=flushWaveResize(run);
    replyWaveResize(run,message,{deviceWidth:0});
    expect(run.pair.dead).toBe(true);expect(run.vp.remoteDisplayed).toBe(true);
    const card=domOf(run.vp).remoteWrap.children[0] as FakeNode;
    expect(card.getAttribute("role")).toBe("alert");expect(card.textContent).toContain("waveform-record");
  });

  it("keeps a not-yet-displayed source local when the cohort fails",async()=>{
    const run=await waveformMiss(),local=run.vp.paintedImage;
    run.pair.render.deliver({kind:"canvas-fault",code:"waveform-record"});
    expect(await run.work).toBe(false);expect(run.h.context.remoteOwner).toBeNull();
    expect(run.vp.remoteDisplayed).toBe(false);expect(run.vp.paintedImage).toBe(local);
    expect(domOf(run.vp).remoteWrap.hidden).toBe(true);expect(run.pair.dead).toBe(true);
  });
});

describe("remote ECG resize cross-owner isolation",()=>{
  it("does not restore an obsolete refused view after a newer geometry choice",async()=>{
    const run=await interactiveWaveform(),owner=run.h.context.remoteOwner as Record<string,unknown>,waveform=owner.waveform as Record<string,unknown>;
    queueWaveResize(run);const old=flushWaveResize(run);
    queueWaveResize(run,600,400,2);
    run.pair.render.deliver({kind:"resize",id:old.id,ok:false,code:"waveform-record",generation:7,intent:5,frame:0,
      deviceWidth:800,deviceHeight:600,view:{...WAVE_READY.view,amplitudeScale:.5,visible:[true]}});
    expect(waveform.view).toEqual(WAVE_READY.view);expect(owner.frameFailed).toBe(false);
    const fresh=flushWaveResize(run);replyWaveResize(run,fresh,{deviceWidth:1200,deviceHeight:800});
    expect(waveform).toMatchObject({deviceWidth:1200,deviceHeight:800,geometryPending:null,view:WAVE_READY.view});
  });

  it("retires a failed old pair without touching the owner or fetch of another pair",async()=>{
    const run=await interactiveWaveform(),oldOwner=run.h.context.remoteOwner as Record<string,unknown>;
    const next=run.h.call<FakePair>("remotePairEnsure");
    const vp=fixtureViewport({cell:1,remoteDisplayed:true});
    const waveform={...(oldOwner.waveform as Record<string,unknown>),spawn:next.spawn};
    const owner={...oldOwner,spawn:next.spawn,vp,waveform};run.h.context.remoteOwner=owner;
    (run.h.context.viewports as unknown[]).push(vp);
    run.h.context.activeCell = vp.cell;
    const fetch={};run.h.context.remoteFetchOwner=fetch;run.h.context.remoteStagedMeta=META;
    run.pair.render.deliver({kind:"canvas-fault",code:"waveform-record"});
    expect(run.pair.dead).toBe(true);expect(next.dead).toBe(false);
    expect(run.h.context.remoteOwner).toBe(owner);expect(owner.waveform).toBe(waveform);
    expect(run.h.context.remoteFetchOwner).toBe(fetch);expect(run.h.context.remoteStagedMeta).toBe(META);
    expect((run.h.context.remotePairs as Map<number, FakePair>).get(next.spawn)).toBe(next);
  });
});

describe("remote ECG queued resize through active-cell changes",()=>{
  it("keeps unsent geometry through actual cell ABA while retiring the old toolbar callback",async()=>{
    const run=await interactiveWaveform(),ui=remoteToolbar(run),old=ui.button("Amplitude +");
    const owner=run.h.context.remoteOwner as Record<string,unknown>,waveform=owner.waveform as Record<string,unknown>;
    run.h.context.viewports=[run.vp,fixtureViewport({cell:1})];run.h.context.syncActiveOutline=vi.fn();
    for(const name of ["setActive","syncControls"])runInContext(functions.get(name)!,run.h.context);
    queueWaveResize(run);expect(run.h.raf).toHaveLength(1);
    run.h.call("setActive",1);run.h.call("setActive",0);
    old.click();expect((waveform.view as {amplitudeScale:number}).amplitudeScale).toBe(1);
    for(const callback of run.h.raf.splice(0))callback();
    expect(run.pair.render.kinds().filter(k=>k==="resize")).toHaveLength(1);
    const message=lastRemoteMessage(run.pair.render,"resize");
    replyWaveResize(run,message);expect(run.h.call("remoteWaveformInput",run.vp)).toBe(waveform);
    old.click();expect(run.h.raf).toHaveLength(0);
    ui.button("Amplitude +").click();const next=interactiveAck(run);
    expect((next.view as {amplitudeScale:number}).amplitudeScale).toBe(2);
  });
});

describe("remote ECG unsent resize source retirement",()=>{
  it("still discards unsent geometry on Show local, instead of carrying it into another source",async()=>{
    const run=await interactiveWaveform();queueWaveResize(run);
    run.h.call("remoteRelease");for(const callback of run.h.raf.splice(0))callback();
    expect(run.pair.render.kinds().filter(k=>k==="resize")).toEqual([]);
    expect(run.pair).toMatchObject({boundWidth:400,boundHeight:300,boundDpr:1});
    expect(run.h.context.remoteOwner).toBeNull();expect(run.vp.remoteDisplayed).toBe(false);
  });
});

// F-283 N1. The actual LINK_REASON_WORDS and linkReasonWords, so a deleted
// key or a changed sentence turns red. The reply tokens are the refused
// literals link.rs writes (frame-of-reference, no-plane, degenerate) and
// the words reason_of maps LinkError to (not-coplanar, parallel,
// degenerate), plus the page's own remote and mpr exclusion reasons. The
// sentences are written here, not read back from the page, so the test
// derives from what link.rs refuses and not from the implementation's
// output. An unmapped token names itself in the note, and the Rust pin
// the_page_sentences_every_reason_token_the_link_process_emits holds the
// same inventory against link.rs itself, so a new token there without a
// page sentence goes red before a reply could carry it.
describe("F-283 N1 the actual link reason sentences",()=>{
  const mapStatement=parsed.statements.find((node):node is ts.VariableStatement=>
    ts.isVariableStatement(node)&&node.declarationList.declarations.some(d=>d.name.getText(parsed)==="LINK_REASON_WORDS"));
  const context=createContext({Map});
  runInContext(mapStatement?.getText(parsed)??"",context);
  runInContext(functions.get("linkReasonWords")!,context);
  const words=(cell:number,reason:string):string=>
    runInContext(`linkReasonWords(${cell}, ${JSON.stringify(reason)})`,context) as string;
  // not-coplanar cannot reach a note today: link.rs gives it only on a ref
  // answer (closest_coplanar runs only for the ref purpose) and applyLink
  // records reasons only from cut and grid answers. Its sentence is
  // asserted anyway, worded as the orientation link.rs tests, so the map
  // keeps describing every token the reply can carry.
  const REPLY_REASONS:Array<[string,string]>=[
    ["frame-of-reference","the two series do not share a frame of reference"],
    ["no-plane","an image of the pair carries no plane"],
    ["degenerate","the drawn image's geometry is degenerate, so no line is computed"],
    ["parallel","the planes are parallel"],
    ["not-coplanar","the shown image's plane is not aligned with the source's"],
  ];
  const PAGE_REASONS:Array<[string,string]>=[
    ["remote","a remote frame owns it, so no local geometry is computed from it"],
    ["mpr","an MPR mode draws its plane in the volume worker, so no local geometry is computed from it"],
  ];
  it.each(REPLY_REASONS)("answers the reply token %s with its sentence",(token,sentence)=>{
    expect(words(2,token)).toBe("Cell 2 draws no line: "+sentence+".");
  });
  it.each(PAGE_REASONS)("answers the page's own %s exclusion with its sentence",(token,sentence)=>{
    expect(words(4,token)).toBe("Cell 4 draws no line: "+sentence+".");
  });
  it("names an unmapped token in the note",()=>{
    expect(words(3,"some-future-reason")).toBe("Cell 3 draws no line: some-future-reason.");
  });
  it("carries a sentence for exactly the reply tokens and the page's own two",()=>{
    // A top-level const is a global lexical binding, not a context
    // property, so the map is read in the context, not off it.
    const keys=runInContext("Object.keys(LINK_REASON_WORDS)",context) as string[];
    expect(keys.sort()).toEqual(["degenerate","frame-of-reference","mpr","no-plane","not-coplanar","parallel","remote"]);
  });
});

describe("Checks page ownership", () => {
  it("waits for the current remote frame and restarts the quiet delay on a new selection", async () => {
    const owner = { vp: {}, frames: 13, frame: 0, queuedFrame: null as number | null, publishedFrame: 0 };
    const pair = { showBusy: false, batch: null, odd: new Map(), pending: new Map() };
    const target = { owner, pair, report: null };
    const checks = { remote: target, shown: target, due: null, timer: null, token: 1, job: null };
    const timers: (() => void)[] = [];
    const fetchChecks = vi.fn(async () => ({ report: { findings: [] } }));
    const h = page(["remoteSelectFrame", "checksRemoteActivity", "checksWait", "checksDue", "checksBusy",
      "pumpChecks", "checksResult"], {
      checks, remoteOwner: owner, remotePairs: new Map([[undefined, pair]]),
      remoteStillOwner: () => true, remoteNextChoice: () => 1, remoteScheduleBatch: vi.fn(),
      checksRemoteCurrent: () => true, syncChecksBadge: vi.fn(), fetchChecks, currentGeneration: 1,
      setTimeout: (callback: () => void) => { timers.push(callback); return timers.length; },
      clearTimeout: vi.fn(), filePostsOpen: 0, thumbRuns: 0, CHECKS_DELAY_MS: 300,
    });
    h.call("checksWait");
    expect(h.call("remoteSelectFrame", owner.vp, 12)).toBe(true);
    expect(owner.queuedFrame).toBe(12);
    expect(checks.token).toBe(2);
    timers.shift()?.();
    expect(fetchChecks).not.toHaveBeenCalled();
    timers.shift()?.();
    expect(fetchChecks).not.toHaveBeenCalled();

    owner.queuedFrame = null;
    owner.frame = 12;
    pair.showBusy = true;
    timers.shift()?.();
    expect(fetchChecks).not.toHaveBeenCalled();
    pair.showBusy = false;
    timers.shift()?.();
    expect(fetchChecks).not.toHaveBeenCalled();
    owner.publishedFrame = 12;
    h.call("checksRemoteActivity", owner);
    timers.shift()?.();
    expect(fetchChecks).not.toHaveBeenCalled();
    timers.shift()?.();
    expect(fetchChecks).toHaveBeenCalledTimes(1);
    await vi.waitFor(() => expect(target.report).toEqual({ report: { findings: [] } }));
  });

  it("checks the remote quiet token again after loading the report reader", async () => {
    const owner = { queuedFrame: null as number | null, frame: 0, publishedFrame: 0 };
    const target = { owner, pair: { showBusy: false } };
    const checks = { remote: target, token: 2 };
    const checksStaged = vi.fn(async () => ({ report: "{}" }));
    const checksReaderModule = Promise.resolve({ readConformanceReport: () => ({ ok: true, report: { findings: [] } }) });
    const h = page(["fetchChecks", "checksBusy"], {
      checks, checksStaged, checksReaderModule, filePostsOpen: 0, thumbRuns: 0,
      CHECKS_MAX_BYTES: 2 * 1024 * 1024, CHECKS_MAX_FINDINGS: 4096,
    });
    const signal = new AbortController().signal;
    const readyToPost = () => checks.token === 2 && !h.call("checksBusy", target);
    const automatic = h.call<Promise<unknown>>("fetchChecks", target, true, () => true, signal, readyToPost);
    checks.token = 3;
    owner.queuedFrame = 12;
    await expect(automatic).resolves.toEqual({ deferred: true });
    expect(checksStaged).not.toHaveBeenCalled();
    await expect(h.call<Promise<unknown>>("fetchChecks", target, true, () => true, signal, () => true))
      .resolves.toEqual({ report: { findings: [] } });
    expect(checksStaged).toHaveBeenCalledTimes(1);
  });

  it("upgrades the pending report when Headers explicitly requests the same target", async () => {
    const owner = { queuedFrame: null as number | null, frame: 0, publishedFrame: 0, frameFailed: false };
    const target = { owner, pair: { showBusy: false }, report: null };
    const checks = { remote: target, shown: target, token: 2, due: { target, explicit: false }, job: null, timer: 0 };
    const checksStaged = vi.fn(async () => ({ report: "{}" }));
    let ready: () => void = () => undefined;
    const checksReaderModule = new Promise(resolve => {
      ready = () => resolve({ readConformanceReport: () => ({ ok: true, report: { findings: [] } }) });
    });
    const h = page(["pumpChecks", "checksBusy", "checksResult", "fetchChecks", "checksNow"], {
      checks, checksStaged, checksReaderModule, currentGeneration: 1, checksRemoteCurrent: () => true,
      filePostsOpen: 0, thumbRuns: 0, CHECKS_MAX_BYTES: 2 * 1024 * 1024, CHECKS_MAX_FINDINGS: 4096,
    });
    const automatic = h.call<Promise<void>>("pumpChecks");
    h.call("checksNow", target);
    owner.queuedFrame = 12;
    checks.token = 3;
    ready();
    await automatic;
    expect(checksStaged).toHaveBeenCalledTimes(1);
    expect(target.report).toEqual({ report: { findings: [] } });
    owner.queuedFrame = null;
    owner.frame = 12;
    owner.frameFailed = true;
    expect(h.call("checksBusy", target)).toBe(false);
  });

  it("uses one selected-instance request with exact echo and retires only its own pending entry", async () => {
    const postMessage = vi.fn();
    const pair = { dead: false, pending: new Map(), decode: { postMessage } };
    const owner = {};
    const target = { owner, pair, decodeGeneration: 54, study: "2.25.1", series: "2.25.2", instance: "2.25.3" };
    const h = page(["checksStaged", "remoteDecodeReply"], {
      remoteNextRpcId: () => 8, checksRemoteCurrent: () => true,
    });
    const metadata = { worker: "decode", kind: "metadata", handle: vi.fn() };
    pair.pending.set(6, metadata);
    const start = (signal: AbortSignal) => h.call<Promise<unknown>>("checksStaged", target, signal);
    const deliver = (reply: Record<string, unknown>) => h.call("remoteDecodeReply", pair, reply);
    const reply = { kind: "checks-staged", id: 8, decodeGeneration: 54,
      study: "2.25.1", series: "2.25.2", instance: "2.25.3", report: "{}" };

    const first = start(new AbortController().signal);
    expect(postMessage).toHaveBeenCalledExactlyOnceWith({
      kind: "checks-staged", id: 8, decodeGeneration: 54,
      study: "2.25.1", series: "2.25.2", instance: "2.25.3",
    });
    deliver({ ...reply, id: 6 });
    expect(pair.pending.get(6)).toBe(metadata);
    expect(pair.pending.has(8)).toBe(true);
    deliver({ ...reply, decodeGeneration: 53 });
    await expect(first).resolves.toBeNull();
    expect(pair.pending.has(8)).toBe(false);

    const second = start(new AbortController().signal);
    deliver(reply);
    await expect(second).resolves.toEqual(reply);

    const controller = new AbortController();
    const retired = start(controller.signal);
    controller.abort();
    deliver(reply);
    await expect(retired).resolves.toBeNull();
    expect(pair.pending.get(6)).toBe(metadata);
    expect(metadata.handle).not.toHaveBeenCalled();
  });

  it("retires a transient local worker immediately and ignores its captured late callback", async () => {
    const file = { size: 4 };
    const body = new ArrayBuffer(file.size);
    const terminated = vi.fn();
    const postMessage = vi.fn();
    let resolveWorker: (worker: WorkerProbe) => void = () => undefined;
    const constructed = new Promise<WorkerProbe>((resolve) => { resolveWorker = resolve; });
    const spawn = vi.fn<(url: string, options: WorkerOptions, worker: WorkerProbe) => void>();
    class WorkerProbe {
      onmessage: ((event: { data: unknown }) => void) | null = null;
      postMessage = postMessage;
      terminate = terminated;
      constructor(url: string, options: WorkerOptions) {
        spawn(url, options, this);
        resolveWorker(this);
      }
    }
    const h = page(["checksPart10"], {
      checksReadFile: () => Promise.resolve(body), checksNextId: 1,
      Worker: WorkerProbe, changedFiles: new WeakSet(),
    });
    const controller = new AbortController();
    const result = h.call<Promise<unknown>>("checksPart10", file, () => !controller.signal.aborted, controller.signal);
    const worker = await constructed;
    expect(spawn).toHaveBeenCalledExactlyOnceWith("/decode-worker.js", { type: "module" }, worker);
    expect(postMessage).toHaveBeenCalledExactlyOnceWith({ kind: "checks-part10", id: 1, body }, [body]);
    const late = worker.onmessage;
    expect(late).toBeTypeOf("function");
    controller.abort();
    late?.({ data: { kind: "checks-part10", id: 1, report: "{}" } });
    await expect(result).resolves.toBeNull();
    expect(terminated).toHaveBeenCalledTimes(1);
  });

  it("caches a late same-open result under its file without repainting a newer viewport", async () => {
    const first = {}, second = {};
    type Result = { report: { findings: unknown[] } };
    let finish: (result: Result) => void = () => undefined;
    const pendingResult = new Promise<Result>((resolve) => { finish = resolve; });
    const checks = { reports: new Map(), remote: null, job: null, shown: first, due: { target: first, explicit: false },
      sheet: { target: first }, token: 1 };
    const syncChecksBadge = vi.fn(), paintChecks = vi.fn();
    const h = page(["pumpChecks", "checksResult", "checksBusy"], {
      checks, syncChecksBadge, paintChecks, fetchChecks: () => pendingResult,
      openFiles: new WeakSet([first, second]), changedFiles: new WeakSet(), currentGeneration: 7,
      filePostsOpen: 0, thumbRuns: 0, CHECKS_CAP: 512,
    });
    const pending = h.call<Promise<void>>("pumpChecks");
    checks.shown = second;
    checks.sheet = { target: second };
    const result = { report: { findings: [{}] } };
    finish(result);
    await pending;
    expect(checks.reports.get(first)).toBe(result);
    expect(checks.reports.has(second)).toBe(false);
    expect(syncChecksBadge).not.toHaveBeenCalled();
    expect(paintChecks).not.toHaveBeenCalled();
    expect(checks.job).toBeNull();
  });
});
