/** Actual inline page functions in a CPU sandbox. No canvas/browser/WebCodecs proof. */
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import * as ts from "typescript";
import { JSDOM } from "jsdom";
import { describe, expect, it, vi } from "vitest";
import { folderVideoInterval } from "../../../packages/core/src/video-folder-page.js";

const html = readFileSync(new URL("./page.html", import.meta.url), "utf8");
const script = html.slice(html.lastIndexOf("<script>") + 8, html.lastIndexOf("</script>"));
const parsed = ts.createSourceFile("page.js", script, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
const functions = new Map(parsed.statements.filter(ts.isFunctionDeclaration).map(node => [node.name!.text, node.getText(parsed)]));
function page(names: string[], globals: Record<string, unknown> = {}) {
  const context = createContext({ mixedScene: null, slideOwns: () => false, syncAxisControls: () => false, seriesOf: () => null, Error, Number, Map, Set, Uint8Array, AbortController, AbortSignal, TextDecoder,
    displayBinding: null, publishDisplayPresentation: vi.fn(),
    acquiredSeg: null, acquiredSegJob: null, acquiredSegControls: null, remoteConfig: null, slideView: null,
    segEditSessions: new Map(), segEditJob: null, retireSegFile: vi.fn(),
    // F-313's page default, the seg-stale refusal the pump last wrote, none.
    segStaleNotice: null,
    remoteDisplayTarget: null, remoteOwner: null, folderVideoClosed: false, changedFiles: new Set(), openFiles: new Set(), filePosts: new Map(),
    document: { visibilityState: "visible" }, videoSources: new Map(), currentGeneration: 1,
    // F-247's page default, the mask drawn. F-248's histogram hooks.
    showPresentationMask: true, histogramRepaintBand: vi.fn(), scheduleHistogram: vi.fn(),
    histogramSelect: vi.fn(), histogramRegionNote: () => null,
    // F-280's paintedKey, recorded by adoptGrey beside paintedImage.
    cacheKey: () => "synthetic-key",
    // F-246. The selector state the painters resync, a collaborator these
    // transitions do not assert on, and the display request the preview
    // request path derives, which returns null for a view without the
    // viewport's own interpolation state. The cap refusal beside it never
    // fires in these scheduling rows.
    updateInterpControl: vi.fn(), displayRequestFor: vi.fn(() => null),
    displayTargetRefusal: vi.fn(() => ""),
    ...globals });
  for (const name of new Set(["axisLayout", "localFrameAxis", "axisForward", "axisInverse", "nextIndex", "remoteOwns", "remoteLocalAction", "remoteSyncViewportChrome", "honourOwedDraw", "mprCell", "segEditRevision", "segEditKeyed", "volumeBetweenOwns", ...names])) {
    const text = functions.get(name);
    if (!text) throw new Error("missing actual page function " + name);
    runInContext(text, context);
  }
  return { context, call<T>(name: string, ...args: unknown[]): T {
    const fn = runInContext(name, context) as (...values: unknown[]) => T;
    return fn(...args);
  } };
}
function held<T>() { let resolve!: (value: T) => void; const promise = new Promise<T>(yes => { resolve = yes; }); return { promise, resolve }; }
function fixture() {
  const file = { name: "synthetic-video.dcm", slice: () => ({ arrayBuffer: async () => new ArrayBuffer(1) }) };
  const source = { samples: 4, visibleSize: { width: 2, height: 1 }, codedSize: { width: 2, height: 1 },
    timescale: 1000, pts: ["9223372036854775000", "9223372036854775001", "9223372036854775005", "9223372036854775014"] };
  const video = { id: "a.b", source, declared: {}, error: null };
  const image = { file, video, frame: 1, info: { colour: true }, seriesKey: "s" };
  const owner = { cell: 2, loadToken: 1, viewIndex: 1, windowChoice: 0, videoBound: false };
  return { file, source, video, image, owner };
}
const common = ["videoImage", "videoUnavailable", "abortError"];
const consumers = [...common, "videoConsumer", "videoSignal", "videoConsumerCurrent"];
function consumer(extra: Record<string, unknown> = {}) {
  const f = fixture();
  const client = { ensure: vi.fn(async (target: unknown) => { void target; return {}; }), request: vi.fn(async (_target: unknown, send: (id: string, signal: AbortSignal) => Promise<Response>) => send("a.b", new AbortController().signal)) };
  const globals = { openFiles: new Set([f.file]), filePosts: new Map([[f.file, "a.b"]]), cacheKey: () => "key", cellShown: () => true,
    videoClient: async () => client, ensureFile: vi.fn(async () => "a.b"), recoverVideoFile: vi.fn(async () => {}), ...extra };
  const p = page(consumers, globals);
  return { ...f, ...p, client, globals };
}

describe("folder video classification before grouping", () => {
  it("leaves ordinary held0 rows on their original policy without loading video", async () => {
    const client = vi.fn(); const f = fixture();
    const p = page([...common, "prepareVideoRow"], { videoClient: client });
    const declared = { frames: 3, monochrome: true, videoTransferSyntax: false };
    expect(await p.call<Promise<unknown>>("prepareVideoRow", f.file, declared, "", 1)).toEqual({ file: f.file, info: declared, video: null });
    expect(client).not.toHaveBeenCalled();
  });
  it("names video held0 unavailable without describing or reposting", async () => {
    const client = vi.fn(); const f = fixture();
    const p = page([...common, "prepareVideoRow"], { videoClient: client });
    const result = await p.call<Promise<{ video: { error: Error } }>>("prepareVideoRow", f.file, { videoTransferSyntax: true }, "", 1);
    expect(result.video.error.name).toBe("VideoUnavailable"); expect(client).not.toHaveBeenCalled();
  });
  it("groups actual sample count and visible grid while retaining shared raw declarations", async () => {
    const f = fixture(); const declared = { videoTransferSyntax: true, frames: 1, rows: 900, columns: 800, seriesUid: "S", windows: [1] };
    const p = page([...common, "prepareVideoRow", "groupSeries", "numeric"], { openFiles: new Set([f.file]),
      videoClient: async () => ({ describe: async () => f.source }), FRAME_LIST_CAP: 100, seriesByKey: new Map(), seriesList: [], drawable: () => true });
    const row = await p.call<Promise<{ video: { declared: unknown; source: unknown } }>>("prepareVideoRow", f.file, declared, "a.b", 1);
    p.call("groupSeries", [row]);
    const list = p.context.seriesList as { images: { frame: number; video: unknown; info: { rows: number; columns: number; windows: unknown[] } }[] }[];
    expect(list[0]!.images.map(i => i.frame)).toEqual([0, 1, 2, 3]);
    expect(list[0]!.images[3]!.video).toBe(row.video); expect(row.video.declared).toBe(declared);
    expect(list[0]!.images[3]!.info).toMatchObject({ rows: 1, columns: 2, windows: [] });
  });
  it("labels a MONOCHROME2 video source's row monochrome and not colour, review S4", async () => {
    const f = fixture();
    const p = page([...common, "prepareVideoRow"], { openFiles: new Set([f.file]),
      videoClient: async () => ({ describe: async () => ({ ...f.source, photometric: "MONOCHROME2" }) }) });
    const row = await p.call<Promise<{ info: { colour: boolean; monochrome: boolean } }>>("prepareVideoRow", f.file, { videoTransferSyntax: true }, "a.b", 1);
    expect(row.info).toMatchObject({ colour: false, monochrome: true });
  });
  it("labels a colour video source's row colour and not monochrome", async () => {
    const f = fixture();
    const p = page([...common, "prepareVideoRow"], { openFiles: new Set([f.file]),
      videoClient: async () => ({ describe: async () => ({ ...f.source, photometric: "YBR_PARTIAL_420" }) }) });
    const row = await p.call<Promise<{ info: { colour: boolean; monochrome: boolean } }>>("prepareVideoRow", f.file, { videoTransferSyntax: true }, "a.b", 1);
    expect(row.info).toMatchObject({ colour: true, monochrome: false });
  });
  it("only native video-not-video permits image fallback", async () => {
    const f = fixture();
    for (const reason of ["video-not-video", "video-mpeg2", "video-instance", "video-colour"]) {
      const p = page([...common, "prepareVideoRow"], { openFiles: new Set([f.file]), videoClient: async () => ({ describe: async () => { throw Object.assign(new Error(reason), { status: 400, reason }); } }) });
      const row = await p.call<Promise<{ video: unknown }>>("prepareVideoRow", f.file, { videoTransferSyntax: true }, "a.b", 1);
      expect(row.video === null).toBe(reason === "video-not-video");
    }
  });
});

describe("video consumer ownership and held-only paths", () => {
  it("does not repost or forget for any auxiliary trueGone while foreground work is pending", async () => {
    for (const purpose of ["readout", "measure", "prefetch", "tile"]) {
      const p = consumer();
      await expect(p.call<Promise<unknown>>("videoConsumer", p.image, p.owner, { owner: p.owner, purpose }, async () => new Response(null, { status: 410 }))).rejects.toMatchObject({ name: "VideoUnavailable" });
      expect(p.globals.ensureFile).not.toHaveBeenCalled(); expect(p.globals.recoverVideoFile).not.toHaveBeenCalled();
      expect(p.client.request.mock.calls[0]![0]).toMatchObject({ cell: 2, sample: 1, purpose });
    }
  });
  it("foreground trueGone gets one qualified repair and a fresh FileId", async () => {
    const p = consumer(); let calls = 0;
    p.context.recoverVideoFile = vi.fn(async () => { (p.context.filePosts as Map<unknown, string>).set(p.file, "c.d"); p.context.ensureFile = async () => "c.d"; });
    const transport = { file: null };
    await p.call("videoConsumer", p.image, p.owner, { owner: p.owner, purpose: "render", transport }, async () => new Response(null, { status: ++calls === 1 ? 410 : 200 }));
    expect(calls).toBe(2); expect(transport.file).toBe("c.d"); expect(p.context.recoverVideoFile).toHaveBeenCalledOnce();
  });
  it("does not repair stale foreground or changed files", async () => {
    const p = consumer(); const response = held<Response>();
    const work = p.call<Promise<unknown>>("videoConsumer", p.image, p.owner, { owner: p.owner }, () => response.promise);
    await Promise.resolve(); await Promise.resolve(); p.owner.viewIndex = 2;
    response.resolve(new Response(null, { status: 410 }));
    await expect(work).rejects.toMatchObject({ name: "AbortError" }); expect(p.globals.recoverVideoFile).not.toHaveBeenCalled();
    (p.context.changedFiles as Set<unknown>).add(p.file);
    await expect(p.call<Promise<unknown>>("videoConsumer", p.image, p.owner, { owner: p.owner }, async () => new Response())).rejects.toMatchObject({ name: "AbortError" });
  });
  it("rejects a synthetic trial without a real cell", async () => {
    const p = consumer();
    await expect(p.call<Promise<unknown>>("videoConsumer", p.image, {}, { purpose: "trial" }, null)).rejects.toMatchObject({ name: "VideoUnavailable" });
    expect(p.client.ensure).not.toHaveBeenCalled();
  });
  it("carries the real owner for a synthetic window trial", async () => {
    const p = consumer();
    await p.call("videoConsumer", p.image, { overrideWindow: { center: 1 } }, { owner: p.owner, purpose: "trial" }, null);
    expect(p.client.ensure.mock.calls[0]![0]).toMatchObject({ cell: 2, sample: 1, purpose: "trial" });
  });
  it("thumbnail requests remain id-only on native409 and410 without a controller or file post", async () => {
    const f = fixture(); const ensure = vi.fn(); const client = vi.fn();
    for (const status of [409, 410]) {
      const send = vi.fn(async () => new Response(null, { status }));
      const p = page([...common, "postPreview"], { filePosts: new Map([[f.file, "a.b"]]), sendPreview: send, ensureFile: ensure, videoConsumer: client });
      const response = await p.call<Promise<Response>>("postPreview", f.image, {}, undefined, { heldOnly: true });
      expect(response.status).toBe(status); expect(send).toHaveBeenCalledWith(f.image, {}, "a.b", undefined);
    }
    expect(ensure).not.toHaveBeenCalled(); expect(client).not.toHaveBeenCalled();
  });
  it("thumbnail held0 refuses without an original File body", async () => {
    const f = fixture(); const send = vi.fn();
    const p = page([...common, "postPreview"], { filePosts: new Map(), sendPreview: send });
    await expect(p.call<Promise<unknown>>("postPreview", f.image, {}, undefined, { heldOnly: true })).rejects.toMatchObject({ name: "VideoUnavailable" });
    expect(send).not.toHaveBeenCalled();
  });
  it("restores a cached video native want before exposing its raster", async () => {
    const f = fixture(), wait = held<void>(); const events: string[] = [], raster = {};
    const p = page([...common, "fetchGrey"], { cacheKey: () => "k", cache: new Map([["k", raster]]), filePosts: new Map([[f.file, "a.b"]]),
      videoConsumerCurrent: () => () => true, videoConsumer: async () => { events.push("ensure"); await wait.promise; }, takeGrey: () => { events.push("take"); return raster; } });
    const work = p.call<Promise<unknown>>("fetchGrey", f.image, f.owner);
    expect(events).toEqual(["ensure"]); wait.resolve(); expect(await work).toBe(raster); expect(events).toEqual(["ensure", "take"]);
  });
  it("does not share a cancellable video promise across cells", async () => {
    const f = fixture(), wait = held<unknown>(); const request = vi.fn(() => wait.promise);
    const p = page([...common, "fetchGrey"], { cacheKey: () => "k", cache: new Map(), filePosts: new Map([[f.file, "a.b"]]), videoConsumerCurrent: () => () => true,
      requestGrey: request, cacheGeneration: 1, rememberGrey: vi.fn() });
    const a = p.call<Promise<unknown>>("fetchGrey", f.image, f.owner);
    const b = p.call<Promise<unknown>>("fetchGrey", f.image, { ...f.owner, cell: 3 });
    expect(request).toHaveBeenCalledTimes(2); wait.resolve({}); await Promise.all([a, b]);
  });
  it("keeps ordinary raster request sharing", async () => {
    const f = fixture(), wait = held<unknown>(); const request = vi.fn(() => wait.promise);
    const p = page([...common, "fetchGrey"], { cacheKey: () => "k", takeGrey: () => null, inflight: new Map(), requestGrey: request, cacheGeneration: 1, rememberGrey: vi.fn() });
    const image = { ...f.image, video: null };
    const a = p.call<Promise<unknown>>("fetchGrey", image, f.owner); const b = p.call<Promise<unknown>>("fetchGrey", image, f.owner);
    expect(request).toHaveBeenCalledOnce(); wait.resolve({}); await Promise.all([a, b]);
  });
});

describe("video response body ownership", () => {
  it("cancels an independently held body on DOM abort and releases its reader", async () => {
    let cancelled = 0;
    const stream = new ReadableStream<Uint8Array>({ cancel() { cancelled += 1; return new Promise(() => {}); } });
    const abort = new AbortController(); const p = page([...common, "readVideoBytes"]);
    const work = p.call<Promise<unknown>>("readVideoBytes", new Response(stream), 6, abort.signal, true);
    abort.abort(); await expect(work).rejects.toMatchObject({ name: "AbortError" });
    expect(cancelled).toBe(1); expect(stream.locked).toBe(false);
  });
  it("refuses short and oversized frame bodies before adoption", async () => {
    const p = page([...common, "readVideoBytes"]);
    for (const bytes of [new Uint8Array(5), new Uint8Array(7)]) {
      await expect(p.call<Promise<unknown>>("readVideoBytes", new Response(bytes), 6, undefined, true)).rejects.toMatchObject({ name: "VideoUnavailable" });
    }
    expect(await p.call("readVideoBytes", new Response(new Uint8Array([1, 2, 3, 4, 5, 6])), 6, undefined, true)).toEqual(new Uint8Array([1, 2, 3, 4, 5, 6]));
  });
  it("does not cache a completed body after its native FileId was replaced", async () => {
    const f = fixture(), wait = held<unknown>(); let ticket!: () => boolean; const remember = vi.fn();
    const posts = new Map([[f.file, "a.b"]]);
    const p = page([...common, "fetchGrey"], { cacheKey: () => "k", cache: new Map(), filePosts: posts, videoConsumerCurrent: () => () => true, cacheGeneration: 1, rememberGrey: remember,
      requestGrey: (_image: unknown, options: { transport: { file: string }; ticket: () => boolean }) => { options.transport.file = "a.b"; ticket = options.ticket; return wait.promise; } });
    const work = p.call<Promise<unknown>>("fetchGrey", f.image, f.owner); posts.set(f.file, "c.d"); expect(ticket()).toBe(false); wait.resolve({});
    await expect(work).rejects.toMatchObject({ name: "AbortError" }); expect(remember).not.toHaveBeenCalled();
  });
});

describe("physical painted identity", () => {
  it("keeps the accepted identity for readout while another frame is pending", () => {
    const f = fixture(), next = { ...f.image, frame: 2 }; const state = { key: "k", cell: 2, generation: 7, abort: new AbortController(), busy: true, shownColumn: -1, shownRow: -1 };
    const vp = { ...f.owner, paintedImage: f.image };
    const p = page(["displayedImage", "requestValue"], { currentImage: () => next, drawable: () => true, noteKey: () => "k", valueState: state });
    p.call("requestValue", vp, { x: 1.25, y: 0.5 }, 1, 0);
    expect((state as typeof state & { want: { image: unknown; cell: number } }).want).toMatchObject({ image: f.image, cell: 2 });
    expect(p.call("displayedImage", vp)).toBe(f.image);
  });
  it("commits identity only after the actual paint call", () => {
    const f = fixture(), old = { ...f.image, frame: 0 }, grey = { width: 2, height: 1, facts: {}, center: "128", widthText: "256", bytes: new Uint8Array(6) };
    const dom = { canvas: {}, ink: { setAttribute: vi.fn(), childElementCount: 0 }, refs: { setAttribute: vi.fn() } };
    const vp = { ...f.owner, dom, paintedImage: old, viewContext: {}, tileMode: true, inkViewBox: "" };
    const paint = vi.fn(() => expect(vp.paintedImage).toBe(old));
    const p = page(["applyGrey", "drawGrey", "adoptGrey", "clearImageLines", "syncRefLayer", "hideLineNodes", "anyToggleHeld", "shownViewports"],
      { layout: { columns: 1, rows: 1 }, viewports: [], paintGrey: paint, greyAspect: () => ({ x: 1, y: 1 }), windowWord: () => "colour", syncStage: vi.fn(), refreshMag: vi.fn(),
      currentImage: () => f.image, activeCell: -1, valueState: { cell: -1 }, noteKey: (image: { frame: number }) => image.frame,
      hideFault: vi.fn(), clearLine: vi.fn(), commitLabels: vi.fn(), paintOverlays: vi.fn(), paintEdges: vi.fn() });
    expect(p.call("applyGrey", vp, grey, f.image)).toBe(true); expect(paint).toHaveBeenCalledOnce(); expect(vp.paintedImage).toBe(f.image);
  });
  it("retains a previous bitmap and labels on video failure, and stops cine", () => {
    const f = fixture(); const vp = { ...f.owner, paintedImage: f.image, dom: {} }; const commit = vi.fn(), fault = vi.fn(), stop = vi.fn();
    const p = page(["retainedVideoFault"], { activeCell: 2, playing: true, stopPlay: stop, videoFailureText: () => "unavailable", showFault: fault, hideFault: vi.fn(), syncStage: vi.fn(), paintOverlays: vi.fn(), commitLabels: commit });
    expect(p.call("retainedVideoFault", vp, { ...f.image, frame: 2 }, new Error())).toBe(false);
    expect(vp.paintedImage).toBe(f.image); expect(fault).not.toHaveBeenCalled(); expect(commit).toHaveBeenCalledWith(vp); expect(stop).toHaveBeenCalledOnce();
  });
  it("release cancels body owners and worker once without replacing the page manager", () => {
    const release = vi.fn(async () => {}), body = new AbortController(), main = new AbortController(), readout = new AbortController();
    const manager = { release }; const vp = { cell: 2, videoBound: true, mainAbort: main, videoBodies: new Set([body]) };
    const p = page(["releaseVideoCell"], { folderVideoClient: manager, valueState: { cell: 2, abort: readout } });
    p.call("releaseVideoCell", vp); p.call("releaseVideoCell", vp);
    expect(body.signal.aborted && main.signal.aborted && readout.signal.aborted).toBe(true); expect(release).toHaveBeenCalledExactlyOnceWith(2); expect(p.context.folderVideoClient).toBe(manager);
  });
});

describe("page timing uses shared stream PTS arithmetic", () => {
  function timing() { return page(["videoImage", "videoInterval", "sameFileNext", "fileInterval", "stepInterval", "cineText"], { folderVideoModule: { folderVideoInterval }, timingMode: "file", fpsInput: { value: "10" }, playing: false, playLate: false }); }
  it("uses tiny adjacent deltas near both signed-i64 endpoints", () => {
    for (const pts of [["9223372036854775000", "9223372036854775001"], ["-9223372036854775808", "-9223372036854775807"]]) {
      const f = fixture(); f.source.pts = pts; f.source.samples = 2; const a = { ...f.image, frame: 0 }, b = { ...f.image, frame: 1 };
      const p = timing(); expect(p.call("fileInterval", a, b)).toBe(1); expect(p.call("stepInterval", a, b)).toBe(1); expect(p.call<string>("cineText", a, b)).toContain("1 ms");
    }
  });
  it("wraps from the displayed range end rather than the source tail", () => {
    const f = fixture(); const p = timing();
    expect(p.call("fileInterval", { ...f.image, frame: 2 }, { ...f.image, frame: 0 })).toBe(4);
  });
  it("uses the slider for singleton, nonpositive, missing or host-overflow timing", () => {
    for (const pts of [["1"], ["2", "2"], ["2", "1"], [], ["0", "9223372036854775807"]]) {
      const f = fixture(); f.source.pts = pts; f.source.samples = Math.max(1, pts.length);
      const a = { ...f.image, frame: 0 }, b = { ...f.image, frame: pts.length < 2 ? 0 : 1 }; const p = timing();
      expect(p.call("fileInterval", a, b)).toBeNull(); expect(p.call("stepInterval", a, b)).toBe(100); expect(p.call<string>("cineText", a, b)).toContain("slider");
    }
  });
  it("plays each video frame on its accumulated stream deadline through timer jitter", async () => {
    const f = fixture();
    f.source.pts = ["0", "40", "80", "120"];
    const images = f.source.pts.map((_, frame) => ({ ...f.image, frame }));
    const vp = { ...f.owner, viewIndex: 0, paintedImage: images[0] };
    const presented: number[] = [];
    const starts: number[] = [];
    const done = held<void>();
    let now = 0;
    const current = () => images[vp.viewIndex];
    const upcoming = () => images[(vp.viewIndex + 1) % images.length];
    const p = page(["startPlay", "videoImage", "videoInterval", "sameFileNext", "fileInterval", "stepInterval"], {
      activeViewport: () => vp, currentImage: current, upcomingImage: upcoming, seriesOf: () => ({ images }),
      folderVideoModule: { folderVideoInterval }, timingMode: "file", fpsInput: { value: "10" },
      playing: false, playToken: 0, playLate: false, performance: { now: () => now },
      ICON_PAUSE: "pause", playButton: { setAttribute: vi.fn(), classList: { add: vi.fn() } },
      syncCineLine: vi.fn(), stopPlay: vi.fn(),
      showIndex: async (_viewport: unknown, index: number) => {
        starts.push(now);
        vp.viewIndex = index % images.length;
        vp.paintedImage = current();
        presented.push(vp.viewIndex);
        now += 10;
        return true;
      },
      delay: async (ms: number) => {
        now += ms + 0.9;
        if (presented.length === 250) {
          p.context.playing = false;
          done.resolve();
        }
      },
    });
    p.call("startPlay");
    await done.promise;
    expect(presented).toEqual(Array.from({ length: 250 }, (_, index) => (index + 1) % images.length));
    expect(starts[249]).toBeCloseTo(249 * 40 + 0.9, 6);
    expect(p.context.playLate).toBe(false);
  });
  it("preserves explicit slider choice and ordinary Frame Time/vector/rate behavior", () => {
    const f = fixture(); const p = timing(); const a = { ...f.image, video: null, info: { cine: "frame-time", frameTimeMs: "40" } }, b = { ...a, frame: 2 };
    expect(p.call("fileInterval", a, b)).toBe(40); expect(p.call<string>("cineText", a, b)).toContain("Frame Time 40 ms");
    for (const cine of ["vector", "rate"]) expect(p.call("fileInterval", { ...a, info: { cine, frameTimeMs: "40" } }, b)).toBeNull();
    p.context.timingMode = "custom"; expect(p.call("fileInterval", f.image, { ...f.image, frame: 2 })).toBeNull(); expect(p.call("stepInterval", a, b)).toBe(100);
  });
});

describe("actual preview consumer guards", () => {
  function preview(response: Response, info: { colour: boolean; monochrome?: boolean } = { colour: true },
    capture?: (headers: Record<string, string>) => void) {
    const f = fixture(); const posts = new Map([[f.file, "a.b"]]);
    const image = { ...f.image, info };
    const p = page([...common, "requestGrey", "requestWindowChoice", "readVideoBytes", "headerNumber", "validPixelAspectRatio"], { PLAIN_VIEW: {}, windowView: (_image: unknown, view: unknown) => view,
      effectiveIndex: () => 0, seriesHeader: () => "", superseded: (_view: unknown, _wanted: unknown, _token: unknown, signal?: AbortSignal) => Boolean(signal?.aborted),
      postPreview: async (_image: unknown, headers: Record<string, string>, _signal: unknown, options: { transport: { file: string } }) => {
        options.transport.file = "a.b";
        if (capture) capture(headers);
        return response;
      },
      processBack: vi.fn(), fileSerial: () => 1, filePosts: posts });
    return { ...f, image, ...p, posts };
  }
  function raster(body: BodyInit) { return new Response(body, { headers: { "X-Ocelli-Width": "2", "X-Ocelli-Height": "1", "X-Ocelli-Channels": "3" } }); }
  it("rejects a superseded window after body headers without adopting bytes", async () => {
    const body = held<ReadableStreamDefaultController<Uint8Array>>();
    const stream = new ReadableStream<Uint8Array>({ start(controller) { body.resolve(controller); } });
    const p = preview(raster(stream)); let current = true;
    const work = p.call<Promise<unknown>>("requestGrey", p.image, { view: p.owner, current: () => current });
    await Promise.resolve(); current = false; const controller = await body.promise; controller.enqueue(new Uint8Array(6)); controller.close();
    await expect(work).rejects.toMatchObject({ name: "AbortError" });
  });
  it("rejects a replaced native identity after the exact body arrives", async () => {
    let control!: ReadableStreamDefaultController<Uint8Array>;
    const p = preview(raster(new ReadableStream<Uint8Array>({ start(controller) { control = controller; } })));
    const work = p.call<Promise<unknown>>("requestGrey", p.image, { view: p.owner });
    await Promise.resolve(); p.posts.set(p.file, "c.d"); control.enqueue(new Uint8Array(6)); control.close();
    await expect(work).rejects.toMatchObject({ name: "AbortError" });
  });
  it("cancels a response with the wrong visible grid before reading its body", async () => {
    const cancel = vi.fn(); const response = new Response(new ReadableStream({ cancel }), { headers: { "X-Ocelli-Width": "3", "X-Ocelli-Height": "1", "X-Ocelli-Channels": "3" } });
    const p = preview(response);
    await expect(p.call<Promise<unknown>>("requestGrey", p.image, { view: p.owner })).rejects.toMatchObject({ name: "VideoUnavailable" }); expect(cancel).toHaveBeenCalledOnce();
  });
  it("adopts a one-channel reply for a MONOCHROME2 row and refuses a three-channel one by name, review D1", async () => {
    // prepareVideoRow marks a MONOCHROME2 video source's row colour false
    // and monochrome true, and the local process answers its held frame
    // with X-Ocelli-Channels 1: the two by one visible grid's stored Y
    // samples come back one per pixel.
    const mono = { colour: false, monochrome: true };
    // The two stored Y samples the reply carries, and the same values the
    // adoption must hand back unchanged.
    const good = preview(new Response(new Uint8Array([78, 16]), { headers: { "X-Ocelli-Width": "2", "X-Ocelli-Height": "1", "X-Ocelli-Channels": "1" } }), mono);
    const shown = await good.call<{ channels: number; bytes: Uint8Array }>("requestGrey", good.image, { view: good.owner });
    expect(shown.channels).toBe(1);
    expect(shown.bytes).toEqual(new Uint8Array([78, 16]));
    const bad = preview(new Response(new Uint8Array(6), { headers: { "X-Ocelli-Width": "2", "X-Ocelli-Height": "1", "X-Ocelli-Channels": "3" } }), mono);
    await expect(bad.call<Promise<unknown>>("requestGrey", bad.image, { view: bad.owner })).rejects.toMatchObject({ name: "VideoUnavailable" });
  });
  it("sends the active preset's header through the shared request window choice", async () => {
    // The lead ruling after the browser slice's review pass 1: the local
    // request's window rule keeps sending an active preset as its header
    // token, now through the one chooser the remote route calls too.
    const mono = { colour: false, monochrome: true };
    let headers: Record<string, string> | null = null;
    const p = preview(new Response(new Uint8Array([78, 16]), { headers: { "X-Ocelli-Width": "2", "X-Ocelli-Height": "1", "X-Ocelli-Channels": "1" } }), mono,
      (sent: Record<string, string>) => { headers = sent; });
    Object.assign(p.owner, { activePreset: "lung" });
    await p.call<Promise<unknown>>("requestGrey", p.image, { view: p.owner });
    expect(headers!["X-Ocelli-Window-Preset"]).toBe("lung");
    expect(headers!["X-Ocelli-Window-Center"]).toBeUndefined();
    expect(headers!["X-Ocelli-Window-Index"]).toBeUndefined();
    expect(headers!["X-Ocelli-Series-Window"]).toBeUndefined();
  });
  it("refuses a one-channel reply to a colour row with the grid sentence and cancels its body, review N2", async () => {
    // The grid guard requires a colour video row's reply to carry exactly
    // the row's three channels, and it decides on the headers alone: the
    // one-channel body is cancelled unread and the refusal names the grid.
    const cancel = vi.fn();
    const response = new Response(new ReadableStream({ cancel }), { headers: { "X-Ocelli-Width": "2", "X-Ocelli-Height": "1", "X-Ocelli-Channels": "1" } });
    const p = preview(response);
    await expect(p.call<Promise<unknown>>("requestGrey", p.image, { view: p.owner })).rejects.toMatchObject({
      name: "VideoUnavailable", message: "The video preview grid did not match its source." });
    expect(cancel).toHaveBeenCalledOnce();
  });
  it("cancels a held video error body when the viewport aborts", async () => {
    const cancel = vi.fn(); const stream = new ReadableStream({ cancel }); const abort = new AbortController();
    const p = preview(new Response(stream, { status: 400 }));
    const work = p.call<Promise<unknown>>("requestGrey", p.image, { view: p.owner, signal: abort.signal });
    await Promise.resolve(); await Promise.resolve(); abort.abort();
    await expect(work).rejects.toMatchObject({ name: "AbortError" }); expect(cancel).toHaveBeenCalledOnce(); expect(stream.locked).toBe(false);
  });
  it("keeps thumbnail missing-frame responses named and cancels their bodies", async () => {
    for (const status of [409, 410]) {
      const cancel = vi.fn(); const p = preview(new Response(new ReadableStream({ cancel }), { status, headers: { "X-Ocelli-Error": "video-frame-required" } }));
      await expect(p.call<Promise<unknown>>("requestGrey", p.image, { view: p.owner, heldOnly: true })).rejects.toMatchObject({ name: "VideoUnavailable" });
      expect(cancel).toHaveBeenCalledOnce();
    }
  });
});

describe("mixed tiles, painted labels and failed cine", () => {
  it("draws mixed-file tiles sequentially with the real originating cell", async () => {
    const f = fixture(); const second = { ...f.image, file: { name: "second.dcm" } }, ordinary = { ...f.image, video: null, file: { name: "ordinary.dcm" } };
    const first = held<unknown>(), grey = { widthText: "256", center: "128", facts: {} };
    const posts = new Map([[f.file, "a.b"], [second.file, "c.d"]]);
    const fetcher = vi.fn(async (image: typeof f.image, view: unknown, options: { transport: { file: string | null } }) => { void view; options.transport.file = posts.get(image.file)!; return grey; });
    fetcher.mockImplementationOnce((image, _view, options) => { options.transport.file = posts.get(image.file)!; return first.promise as Promise<typeof grey>; });
    const nodes = [0, 1, 2].map(() => ({ getContext: () => ({}), dataset: {}, paintedImage: null }));
    const labels = nodes.map(() => ({ textContent: "", classList: { remove: vi.fn(), add: vi.fn() } }));
    const vp = { ...f.owner, tileMode: true, viewIndex: 0, tileToken: 0, tileAbort: new AbortController(), dom: { tiles: { querySelectorAll: (selector: string) => selector === "canvas" ? nodes : labels } } };
    const request = vi.fn(async () => grey);
    const p = page([...common, "paintTiles"], { seriesOf: () => ({ images: [f.image, second, ordinary] }), drawable: () => true,
      refreshFrameWindows: vi.fn(), windowWord: () => "", cacheKey: () => "k", takeGrey: () => null, fetchGrey: fetcher, requestGrey: request,
      rememberGrey: vi.fn(), filePosts: posts, paintGrey: vi.fn(), autoWords: () => "", greyAspect: () => ({ x: 1, y: 1 }), sizeTile: vi.fn(), lastPointer: null });
    const work = p.call<Promise<void>>("paintTiles", vp); expect(fetcher).toHaveBeenCalledOnce(); expect(request).not.toHaveBeenCalled();
    first.resolve(grey); await work;
    expect(fetcher).toHaveBeenCalledTimes(2); expect(request).toHaveBeenCalledOnce();
    expect(fetcher.mock.calls[1]![2]).toMatchObject({ owner: vp, purpose: "tile" });
    expect(nodes.map(node => node.paintedImage)).toEqual([f.image, second, ordinary]);
  });
  it("labels the accepted image while navigation points elsewhere", () => {
    const f = fixture(), next = { ...f.image, frame: 2 }, vp = { ...f.owner, paintedImage: f.image };
    const scrubber = { value: "", max: "", disabled: false }, counter = { textContent: "" };
    const p = page(["videoImage", "displayedImage", "commitLabels"], { activeCell: 2, currentImage: () => next, seriesByKey: new Map([["s", { images: [{}, f.image, next], omitted: 0 }]]), scrubber, counter,
      paintMarks: vi.fn(), syncCineLine: vi.fn() });
    p.call("commitLabels", vp); expect(scrubber.value).toBe("1"); expect(counter.textContent).toBe("2 / 3");
  });
  it("asks linked geometry for the painted series and index", () => {
    const f = fixture(), targetImage = { ...f.image, seriesKey: "old" };
    const source = { ...f.owner, cell: 0, paintedImage: f.image }, target = { ...f.owner, cell: 1, viewIndex: 9, paintedImage: targetImage };
    const p = page(["displayedImage", "linkRequest", "mprCell", "countLinkSources", "clearLinkCapSentence", "syncRefLayer", "hideLineNodes"], { status: { dataset: {}, textContent: "" }, activeCell: 0, activeViewport: () => source, shownViewports: () => [source, target], currentImage: () => ({}),
      frameUid: () => "sourceframe", planeToken: () => "plane", seriesByKey: new Map([["old", { images: [targetImage] }]]), FRAME_LIST_CAP: 100, LINK_SOURCES: 100,
      links: { scroll: false }, linkList: () => " old-frame", clearLine: vi.fn() });
    const request = p.call<{ body: string; sent: { image: unknown }[] }>("linkRequest");
    expect(request.body).toContain("target 1 0 0 old-frame"); expect(request.sent[0]!.image).toBe(targetImage);
  });
  it("stops at the first failed video cine step", async () => {
    const f = fixture(), vp = { ...f.owner, paintedImage: f.image };
    const show = vi.fn(async () => false), stop = vi.fn();
    const p = page(["videoImage", "startPlay"], { activeViewport: () => vp, currentImage: () => f.image, upcomingImage: () => ({ ...f.image, frame: 2 }), seriesOf: () => ({ images: [f.image] }), showIndex: show,
      playing: false, playToken: 0, playLate: false, performance: { now: () => 0 }, ICON_PAUSE: "pause", syncCineLine: vi.fn(), stopPlay: () => { p.context.playing = false; stop(); },
      playButton: { setAttribute: vi.fn(), classList: { add: vi.fn() } } });
    p.call("startPlay");
    await vi.waitFor(() => expect(stop).toHaveBeenCalledOnce());
    expect(show).toHaveBeenCalledOnce(); expect(vp.paintedImage).toBe(f.image);
  });
  it("native source matrix errors retain their numeric name in the visible sentence", () => {
    const p = page(["videoFailureText"]);
    expect(p.call("videoFailureText", { reason: "video-colour", matrix: 65535 })).toBe("matrix_coefficients 65535 is unsupported");
    expect(p.call("videoFailureText", { reason: "video-mpeg2" })).toContain("MPEG-2");
  });
});

describe("page lifecycle and subordinate consumers", () => {
  it("page close aborts already-returned response bodies before retiring the manager", () => {
    const main = new AbortController(), tile = new AbortController(), prefetch = new AbortController(), body = new AbortController(), readout = new AbortController(), thumb = new AbortController();
    const vp = { videoBound: true, mainAbort: main, tileAbort: tile, prefetchAbort: prefetch, videoBodies: new Set([body]) };
    const close = vi.fn(() => expect([main, tile, prefetch, body, readout, thumb].every(value => value.signal.aborted)).toBe(true));
    const p = page(["closeFolderVideo"], { viewports: [vp], thumbAbort: thumb, valueState: { abort: readout }, folderVideoClient: { close } });
    p.call("closeFolderVideo"); expect(close).toHaveBeenCalledOnce(); expect(p.context.folderVideoClosed).toBe(true); expect(vp.videoBound).toBe(false);
  });
  it("readout of a retained physical frame is historical held-only", async () => {
    const f = fixture(), next = { ...f.image, frame: 2 }, owner = { ...f.owner, paintedImage: f.image };
    const consume = vi.fn(async (_image: unknown, _view: unknown, options: { transport: { file: string } }) => {
      options.transport.file = "a.b"; return new Response(JSON.stringify({ points: [{ text: "RGB 1 2 3" }] }));
    });
    const p = page([...common, "displayedImage", "fetchValue", "readVideoBytes", "readVideoJson"], { currentImage: () => next,
      viewports: [null, null, owner], valueState: { generation: 3, cell: 2 }, videoConsumer: consume, filePosts: new Map([[f.file, "a.b"]]) });
    const result = await p.call("fetchValue", { image: f.image, cell: 2, generation: 3, column: 1, row: 0 });
    expect(result).toEqual({ text: "RGB 1 2 3" }); expect(consume.mock.calls[0]![2]).toMatchObject({ purpose: "readout", heldOnly: true });
  });
  it("prefetch carries auxiliary priority and a captured viewport owner", async () => {
    const f = fixture(), neighbours = [{ ...f.image, frame: 0 }, f.image, { ...f.image, frame: 2 }, { ...f.image, frame: 3 }];
    const vp = { ...f.owner, scrollDir: 1, prefetchAbort: new AbortController() };
    const request = vi.fn(async () => ({}));
    const p = page([...common, "schedulePrefetch", "greyBytes"], { seriesOf: () => ({ images: neighbours }), seriesWindowWanted: () => false, currentImage: () => f.image,
      prefetchCovered: () => false, cacheGeneration: 1, drawable: () => true, cacheKey: (image: { frame: number }) => String(image.frame), cache: new Map(), inflight: new Map(),
      CACHE_BYTE_BUDGET: 64 * 1024 * 1024,
      requestGrey: request, rememberGrey: vi.fn() });
    p.call("schedulePrefetch", vp); await Promise.resolve();
    expect(request).toHaveBeenCalledTimes(3);
    for (const args of request.mock.calls as unknown as [unknown, { owner: unknown; purpose: string }][]) expect(args[1]).toMatchObject({ owner: vp, purpose: "prefetch" });
  });
  // S1, review pass 9. The three scheduling behaviours the browser rows
  // cannot observe, pinned over the scheduling function itself, each red
  // when that one behaviour is removed.
  it("a second prefetch schedule aborts the first schedule's signal", () => {
    const f = fixture(), images = [{ ...f.image, frame: 0 }, f.image, { ...f.image, frame: 2 }, { ...f.image, frame: 3 }];
    const vp = { ...f.owner, scrollDir: 1, prefetchAbort: new AbortController() };
    const request = vi.fn(async () => new Promise(() => {}));
    const p = page([...common, "schedulePrefetch", "greyBytes"], { seriesOf: () => ({ images }), seriesWindowWanted: () => false,
      currentImage: () => f.image, prefetchCovered: () => false, cacheGeneration: 1, drawable: () => true,
      cacheKey: (image: { frame: number }) => String(image.frame), cache: new Map(), inflight: new Map(),
      CACHE_BYTE_BUDGET: 64 * 1024 * 1024, requestGrey: request, rememberGrey: vi.fn() });
    p.call("schedulePrefetch", vp);
    expect(request).toHaveBeenCalledTimes(3);
    const first = (vp.prefetchAbort as AbortController).signal;
    p.call("schedulePrefetch", vp);
    expect(first.aborted).toBe(true);
    expect((vp.prefetchAbort as AbortController).signal).not.toBe(first);
  });
  it("a budget that holds two greys but not four sends one neighbour", () => {
    // Review pass 10, D1. Each display grey is 40 bytes, so the budget of
    // 80 holds the drawn grey and one neighbour, and not the drawn grey
    // and three. The schedule total starts at the drawn grey and every
    // neighbour admitted adds its own size, so the second and third
    // neighbours pass the old per-neighbour check and fail this one. The
    // offsets are ordered forward first, so the single neighbour is the
    // frame the reader scrolls to next.
    const f = fixture(), grey = { columns: 8, rows: 5 };
    const plain = { file: f.file, frame: 1, info: { colour: false, ...grey }, seriesKey: "s" };
    const images = [{ ...plain, frame: 0 }, plain, { ...plain, frame: 2 }, { ...plain, frame: 3 }];
    const vp = { ...f.owner, scrollDir: 1, prefetchAbort: new AbortController() };
    const sent: number[] = [];
    const request = vi.fn(async (image: { frame: number }) => {
      sent.push(image.frame);
      return new Promise(() => {});
    });
    const p = page([...common, "schedulePrefetch", "greyBytes"], { seriesOf: () => ({ images }), seriesWindowWanted: () => false,
      currentImage: () => plain, prefetchCovered: () => false, cacheGeneration: 1, drawable: () => true,
      cacheKey: (image: { frame: number }) => String(image.frame), cache: new Map(), inflight: new Map(),
      CACHE_BYTE_BUDGET: 80, requestGrey: request, rememberGrey: vi.fn() });
    p.call("schedulePrefetch", vp);
    expect(request).toHaveBeenCalledTimes(1);
    expect(sent).toEqual([2]);
  });
  it("a prefetch job stays out of inflight", () => {
    // Review pass 10, S1. The images are the non-video plain shape, so the
    // exclusion is the one the old inflight.set guarded, and the request
    // never settles, so no finally could delete a key the row would see.
    const f = fixture(), plain = { file: f.file, frame: 1, info: { colour: false }, seriesKey: "s" };
    const images = [{ ...plain, frame: 0 }, plain, { ...plain, frame: 2 }, { ...plain, frame: 3 }];
    const vp = { ...f.owner, scrollDir: 1, prefetchAbort: new AbortController() };
    const inflight = new Map();
    const request = vi.fn(async () => new Promise(() => {}));
    const p = page([...common, "schedulePrefetch", "greyBytes"], { seriesOf: () => ({ images }), seriesWindowWanted: () => false,
      currentImage: () => plain, prefetchCovered: () => false, cacheGeneration: 1, drawable: () => true,
      cacheKey: (image: { frame: number }) => String(image.frame), cache: new Map(), inflight,
      CACHE_BYTE_BUDGET: 64 * 1024 * 1024, requestGrey: request, rememberGrey: vi.fn() });
    p.call("schedulePrefetch", vp);
    expect(request).toHaveBeenCalledTimes(3);
    expect(inflight.size).toBe(0);
  });
  it("a reply that resolves after a replacement schedule is not remembered", async () => {
    const f = fixture(), plain = { file: f.file, frame: 1, info: { colour: false }, seriesKey: "s" };
    const images = [{ ...plain, frame: 0 }, plain, { ...plain, frame: 2 }, { ...plain, frame: 3 }];
    const vp = { ...f.owner, scrollDir: 1, prefetchAbort: new AbortController() };
    const pending: Array<{ signal: AbortSignal, resolve: (value: unknown) => void }> = [];
    const request = vi.fn(async (_image: unknown, options: { signal: AbortSignal }) =>
      new Promise((resolve) => { pending.push({ signal: options.signal, resolve }); }));
    const remember = vi.fn();
    const p = page([...common, "schedulePrefetch", "greyBytes"], { seriesOf: () => ({ images }), seriesWindowWanted: () => false,
      currentImage: () => plain, prefetchCovered: () => false, cacheGeneration: 1, drawable: () => true,
      cacheKey: (image: { frame: number }) => String(image.frame), cache: new Map(), inflight: new Map(),
      CACHE_BYTE_BUDGET: 64 * 1024 * 1024, requestGrey: request, rememberGrey: remember });
    p.call("schedulePrefetch", vp);
    p.call("schedulePrefetch", vp);
    expect(request).toHaveBeenCalledTimes(6);
    for (const entry of pending) if (entry.signal.aborted) entry.resolve({});
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(remember).not.toHaveBeenCalled();
  });
  it("schedules the neighbour prefetch from a current visible reply alone", async () => {
    // F-246, the lead ruling after review pass 12, S1 and D1. The ordering
    // is pinned deterministically, in two halves that compose the real
    // chain. postPreview's half: the caller's `sent` runs only once a
    // non-410 reply is held, never at the send, so the prefetch is never
    // scheduled in the same task as the visible fetch. The pump's half: the
    // `sent` the pump hands down reads the viewport at the reply, so a
    // reply for a viewport that moved while the draw rendered schedules
    // nothing, and the current reply's `sent` schedules the neighbours
    // exactly once. Each case is red under a schedule made at the send
    // point or from a stale reply.
    const f = fixture();
    const plain = { file: f.file, frame: 1, info: { colour: false }, seriesKey: "s" };
    {
      const sent = vi.fn(), pending = held<Response>();
      const p = page([...common, "postPreview"], { filePosts: new Map([[f.file, "a.b"]]), ensureFile: async () => "a.b", sendPreview: vi.fn(() => pending.promise) });
      const work = p.call<Promise<Response>>("postPreview", plain, {}, undefined, { sent });
      await new Promise((resolve) => setTimeout(resolve, 0));
      expect(sent).not.toHaveBeenCalled();
      pending.resolve(new Response(null, { status: 200 }));
      await work;
      expect(sent).toHaveBeenCalledTimes(1);
    }
    {
      const sent = vi.fn(), send = vi.fn(async () => new Response(null, { status: 410 }));
      const p = page([...common, "postPreview"], { filePosts: new Map([[f.file, "a.b"]]), ensureFile: vi.fn(async () => "a.b"), sendPreview: send });
      const response = await p.call<Promise<Response>>("postPreview", plain, {}, undefined, { sent });
      expect(response.status).toBe(410);
      expect(send).toHaveBeenCalledTimes(2);
      expect(sent).not.toHaveBeenCalled();
    }
    {
      const sent = vi.fn();
      const p = page([...common, "postPreview"], { filePosts: new Map([[f.file, "a.b"]]), ensureFile: async () => "a.b",
        sendPreview: async () => { throw new Error("the connection dropped"); } });
      await expect(p.call<Promise<unknown>>("postPreview", plain, {}, undefined, { sent })).rejects.toThrow("the connection dropped");
      expect(sent).not.toHaveBeenCalled();
    }
    {
      const schedule = vi.fn();
      let calls = 0;
      const vp = { ...f.owner, paintedImage: null, mainBusy: false, mainAbort: new AbortController(), tileMode: false };
      const p = page([...common, "pumpMain"], { currentImage: () => plain, drawable: () => true, cellShown: () => true,
        cacheKey: () => "k", seriesWindowWanted: () => false, paintHeld: () => false, schedulePrefetch: schedule, applyGrey: vi.fn(() => true),
        fetchGrey: async (_image: unknown, _view: unknown, options: { sent: () => void }) => {
          calls += 1;
          if (calls === 1) vp.viewIndex = 2;
          options.sent();
          return { width: 1, height: 1, channels: 1 };
        } });
      await p.call<Promise<boolean>>("pumpMain", vp);
      expect(calls).toBe(2);
      expect(schedule).toHaveBeenCalledTimes(1);
    }
  });
});


describe("review closure controls", () => {
  // F-246, review pass 1 smell S4. The selector's local video refusal is a
  // named sentence of the interpolation surface, observed through the real
  // chooseInterpolation entry: it refuses before any trial, clears a trial
  // a prior state left, never reaches the pump and keeps the committed
  // mode, so the sentence is the whole named surface AC11's local video
  // clause asks for.
  it("refuses the interpolation choice on a video frame with its named sentence", () => {
    const f = fixture();
    const vp: Record<string, unknown> = {
      cell: 0, interpTrial: { mode: 1 }, interpolation: 0,
    };
    const pumpMain = vi.fn();
    const updateInterpControl = vi.fn();
    const p = page([...common, "chooseInterpolation", "refuseInterpolation"], {
      remoteOwns: () => false, currentImage: () => f.image, pumpMain, updateInterpControl,
      status: { textContent: "" }, activeCell: 0,
    });
    p.call("chooseInterpolation", vp, 1);
    expect(vp.interpTrial).toBeNull();
    expect(vp.interpolation).toBe(0);
    expect((p.context.status as { textContent: string }).textContent).toBe("Not available on a video frame.");
    expect(pumpMain).not.toHaveBeenCalled();
    expect(updateInterpControl).toHaveBeenCalledOnce();
  });
  it("keeps stream facts visible independently of conformance findings", () => {
    const dom = new JSDOM(html); const document = dom.window.document;
    const facts = document.getElementById("video-source-facts")!;
    document.getElementById("modal")!.hidden = false;
    facts.hidden = false;
    expect(document.getElementById("checks-wrap")!.hidden).toBe(true);
    expect(facts.closest("[hidden]") === null).toBe(true);
  });
  it("names the applied default matrix and range when stream colour is absent", () => {
    const f = fixture(); const p = page([...common, "videoSourceText"], { videoFailureText: () => "unavailable" });
    const text = p.call<string>("videoSourceText", { ...f.image, video: { ...f.video, source: { ...f.source, colour: null } } });
    expect(text).toContain("BT.601"); expect(text).toContain("PS3.3 default"); expect(text).toContain("limited range");
  });
  it("keeps signalled matrix2 and applies the PS3.3 default while retaining range origin", () => {
    const f = fixture(); const p = page([...common, "videoSourceText"], { videoFailureText: () => "unavailable" });
    const source = { ...f.source, colour: { matrixCoefficients: 2, codePointSource: "Container", fullRange: true, rangeSource: "Vui" } };
    const text = p.call<string>("videoSourceText", { ...f.image, video: { ...f.video, source } });
    expect(text).toContain("matrix_coefficients 2 from Container"); expect(text).toContain("BT.601"); expect(text).toContain("PS3.3 default"); expect(text).toContain("full range from Vui");
  });
  it("names the structure the local MPEG-2 decoder refused, F-242", () => {
    const p = page(["videoFailureText"]);
    expect(p.call<string>("videoFailureText", { reason: "video-mpeg2" })).toBe("The MPEG-2 decoder refused this stream or frame.");
    expect(p.call<string>("videoFailureText", { reason: "video-mpeg2", detail: "MPEG-2 picture" })).toBe("The MPEG-2 decoder refused the MPEG-2 picture.");
    expect(p.call<string>("videoFailureText", { reason: "video-mpeg2" })).not.toContain("F-242");
  });
  it("says a MONOCHROME2 MPEG-2 file's chroma was not drawn and names no matrix, F-242 plan item 5", () => {
    const f = fixture(); const p = page([...common, "videoSourceText"], { videoFailureText: () => "unavailable" });
    const source = { ...f.source, photometric: "MONOCHROME2", colour: { matrixCoefficients: 6, codePointSource: "SequenceDisplayExtension", fullRange: false, rangeSource: "SequenceDisplayExtension" } };
    const text = p.call<string>("videoSourceText", { ...f.image, video: { ...f.video, source } });
    expect(text).toContain("chroma was decoded and not drawn"); expect(text).not.toContain("matrix");
  });
  it("discards a stale Response even while its fetch signal remains live", async () => {
    const p = consumer(), response = held<Response>(), cancel = vi.fn();
    const work = p.call<Promise<unknown>>("videoConsumer", p.image, p.owner, { owner: p.owner }, () => response.promise);
    await vi.waitFor(() => expect(p.client.request).toHaveBeenCalledOnce());
    p.owner.viewIndex = 2;
    response.resolve(new Response(new ReadableStream({ cancel })));
    await expect(work).rejects.toMatchObject({ name: "AbortError" }); expect(cancel).toHaveBeenCalledOnce();
  });
  it("does not re-enter a failed foreground source repair", async () => {
    const p = consumer(); const repair = vi.fn(async () => { throw Object.assign(new Error("gone"), { status: 410 }); }); p.context.recoverVideoFile = repair;
    await expect(p.call<Promise<unknown>>("videoConsumer", p.image, p.owner, { owner: p.owner }, async () => new Response(null, { status: 410 }))).rejects.toMatchObject({ status: 410 });
    expect(repair).toHaveBeenCalledOnce();
  });
  it("discards a measurement Response when its note was deleted before headers", async () => {
    const f = fixture(), response = held<Response>(), cancel = vi.fn(); let current = true;
    const p = page([...common, "askMeasure"], { videoConsumer: () => response.promise });
    const work = p.call<Promise<unknown>>("askMeasure", "rect", [], f.image, { owner: f.owner, current: () => current });
    current = false; response.resolve(new Response(new ReadableStream({ cancel })));
    expect(await work).toMatchObject({ result: null }); expect(cancel).toHaveBeenCalledOnce();
  });
  it("deleting a mark aborts its already-reading video measurement body", async () => {
    const f = fixture(), abort = new AbortController(), note = { id: 8 }, requests = new WeakMap(), pool = new Set([abort]); requests.set(note, { abort, pool });
    const p = page([...common, "readVideoBytes", "deleteSelected", "displayedImage", "cancelVideoMeasurement"], { activeViewport: () => ({ paintedImage: f.image }), selected: 8, noteKey: () => "k", notes: new Map([["k", [note]]]),
      videoMeasurements: requests, markStudyChanged: vi.fn(), renderInkAll: vi.fn(), paintMarks: vi.fn(), commitMarks: vi.fn() });
    const cancel = vi.fn(); const stream = new ReadableStream({ cancel });
    const work = p.call<Promise<unknown>>("readVideoBytes", new Response(stream), 4096, abort.signal);
    p.call("deleteSelected"); expect(abort.signal.aborted).toBe(true); expect(pool.size).toBe(0); expect(requests.has(note)).toBe(false);
    await expect(work).rejects.toMatchObject({ name: "AbortError" }); expect(cancel).toHaveBeenCalledOnce(); expect(stream.locked).toBe(false);
  });
});

describe("live preview adoption composition", () => {
  it("adopts a newly painted frame through the same label/readout/selection commit", async () => {
    const f = fixture(), next = { ...f.image, frame: 2 }, response = held<unknown>();
    const vp = { ...f.owner, paintedImage: f.image, liveBusy: false, liveDirty: false, liveToken: 7, tileMode: false,
      dom: { ink: { setAttribute: vi.fn(), childElementCount: 0 }, refs: { setAttribute: vi.fn() } },
      draftWindow: { center: 128, width: 256, fn: "LINEAR" }, mainAbort: new AbortController(), scale: 2, panX: 4, panY: 6, zoomMode: "free" };
    const state = { cell: 2, abort: new AbortController(), generation: 3, shown: "old RGB", want: {} };
    const counter = { textContent: "2 / 4" }, scrubber = { value: "1", max: "3", disabled: false };
    const checks = vi.fn(), clear = vi.fn();
    const p = page([...common, "scheduleLive", "applyGrey", "adoptGrey", "resetValue", "displayedImage", "commitLabels",
      "clearImageLines", "syncRefLayer", "hideLineNodes", "anyToggleHeld", "shownViewports"], { layout: { columns: 1, rows: 1 }, viewports: [],
      currentImage: () => next,
      requestGrey: (_image: unknown, options: { transport: { file: string } }) => { options.transport.file = "a.b"; return response.promise; }, filePosts: new Map([[f.file, "a.b"]]), noteKey: (image: { frame: number } | null) => image ? String(image.frame) : "", activeCell: 2, selected: 8, valueState: state,
      drawGrey: (view: typeof vp) => { expect(p.context.selected).toBe(8); expect(state.shown).toBe("old RGB"); expect(counter.textContent).toBe("2 / 4"); view.scale = 999; return true; },
      greyAspect: () => ({ x: 1, y: 1 }), windowWord: () => "", syncStage: vi.fn(), refreshMag: vi.fn(), notes: new Map(), draft: null, renderInk: vi.fn(),
      hideFault: vi.fn(), cancelDraft: vi.fn(), paintValue: vi.fn(), clearLine: clear, scheduleLink: vi.fn(), paintOverlays: vi.fn(), paintEdges: vi.fn(), checksShown: checks,
      syncKey: vi.fn(), showSentence: vi.fn(), layoutViewport: vi.fn(), seriesByKey: new Map([["s", { images: [{}, f.image, next, {}], omitted: 0 }]]),
      counter, scrubber, paintMarks: vi.fn(), syncCineLine: vi.fn() });
    const work = p.call<Promise<void>>("scheduleLive", vp);
    expect(vp.paintedImage).toBe(f.image); expect(state.shown).toBe("old RGB"); expect(p.context.selected).toBe(8);
    response.resolve({ width: 2, height: 1, facts: {}, center: "128", widthText: "256" }); await work;
    expect(vp.paintedImage).toBe(next); expect(p.context.selected).toBeNull(); expect(state.shown).toBe(""); expect(state.generation).toBe(4);
    expect(counter.textContent).toBe("3 / 4"); expect(scrubber.value).toBe("2"); expect(clear).toHaveBeenCalledOnce(); expect(checks).toHaveBeenCalledWith(f.file);
    expect([vp.scale, vp.panX, vp.panY, vp.zoomMode]).toEqual([2, 4, 6, "free"]);
  });
});

describe("unprepared video counts and refusal-body ownership", () => {
  it("keeps an unavailable entry without inventing a sample count", () => {
    const f = fixture(); const row = { file: f.file, info: { frames: 999, seriesUid: "S" }, video: { ...f.video, source: null, error: new Error("not held") } };
    const p = page(["videoImage", "groupSeries", "numeric"], { FRAME_LIST_CAP: 100, seriesList: [], seriesByKey: new Map(), drawable: () => true });
    p.call("groupSeries", [row]);
    const list = p.context.seriesList as { unavailableVideos: number; images: { reported: number | null; availableIndex: number | null }[] }[];
    expect(list[0]!.images).toHaveLength(1); expect(list[0]!.unavailableVideos).toBe(1); expect(list[0]!.images[0]).toMatchObject({ reported: null, availableIndex: null });
  });
  it("renders unavailable/count-unknown separately from actual image totals", () => {
    const f = fixture(), document = new JSDOM("<div></div>").window.document, seriesEl = document.createElement("div");
    const p = page(["renderSeries"], { document, seriesEl, seriesEmpty: document.createElement("div"), emptyEl: document.createElement("div"), status: document.createElement("p"),
      seriesList: [{ key: "s", number: "", modality: "", description: "Synthetic series", images: [f.image, {}], unavailableVideos: 1, omitted: 0 }],
      paintThumb: vi.fn(), keyImages: new Set(), noteKey: () => "", clearDropTargets: vi.fn(), syncSeriesRows: vi.fn() });
    p.call("renderSeries"); expect(seriesEl.textContent).toContain("1 image. 1 unavailable video file. Sample count unknown."); expect(seriesEl.textContent).not.toContain("2 images");
  });
  it("does not label the unavailable entry as frame1 of1", () => {
    const f = fixture(), image = { ...f.image, video: { ...f.video, source: null } }, counter = { textContent: "" };
    const vp = { ...f.owner, paintedImage: null, viewIndex: 0 };
    const p = page(["videoImage", "displayedImage", "commitLabels"], { activeCell: 2, currentImage: () => image, seriesByKey: new Map([["s", { images: [image], unavailableVideos: 1 }]]),
      scrubber: {}, counter, paintMarks: vi.fn(), syncCineLine: vi.fn() });
    p.call("commitLabels", vp); expect(counter.textContent).toBe("Video unavailable. Sample count unknown.");
  });
  it("cancels a body if the reader cannot admit its declared allocation", async () => {
    const cancel = vi.fn(), stream = new ReadableStream({ cancel });
    const p = page([...common, "readVideoBytes"], { Uint8Array: class { constructor() { throw new Error("synthetic allocation refusal"); } } });
    await expect(p.call<Promise<unknown>>("readVideoBytes", new Response(stream), 6)).rejects.toThrow("synthetic allocation refusal"); expect(cancel).toHaveBeenCalledOnce(); expect(stream.locked).toBe(false);
  });
});


describe("video grid visible-publication composition", () => {
  function grid(trial = false) {
    const f = fixture(), old = { ...f.image, frame: 0 }, second = { ...f.image, frame: 2 }, first = held<unknown>(), rest = held<unknown>();
    const grey = { width: 2, height: 1, facts: {}, center: "128", widthText: "256" };
    const nodes = [old, old].map(image => ({ getContext: () => ({}), dataset: {}, paintedImage: image }));
    const labels = nodes.map(() => ({ textContent: "Old physical tile", classList: { remove: vi.fn(), add: vi.fn() } }));
    const vp = { ...f.owner, viewIndex: 0, paintedImage: old, tileMode: true, tileAbort: new AbortController(), tileToken: 0, mainAbort: new AbortController(),
      overrideWindow: { center: 1, width: 2, fn: "LINEAR" }, activePreset: null, windowIndex: 0, draftWindow: null,
      dom: { ink: { setAttribute: vi.fn(), childElementCount: 0 }, refs: { setAttribute: vi.fn() }, tiles: { querySelectorAll: (selector: string) => selector === "canvas" ? nodes : labels } } };
    const state = { cell: 2, abort: new AbortController(), generation: 3, shown: "old RGB" }, counter = { textContent: "Old frame" }, scrubber = {};
    let calls = 0;
    const fetcher = vi.fn(async (_image: unknown, _view: unknown, options: { transport: { file: string } }) => {
      options.transport.file = "a.b";
      calls += 1; if (trial && calls === 1) return grey;
      const value = await ((calls === (trial ? 2 : 1)) ? first.promise : rest.promise);
      if (value instanceof Error) throw value; return value;
    });
    const draw = vi.fn(); const copy = vi.fn();
    const p = page([...common, "publishVideoGrid", "paintTiles", "adoptGrey", "resetValue", "displayedImage", "commitLabels", "chooseWindow", "startPlay",
      "clearImageLines", "syncRefLayer", "hideLineNodes", "anyToggleHeld", "shownViewports"], {
      layout: { columns: 1, rows: 1 }, viewports: [],
      currentImage: () => f.image, cellShown: () => true, seriesOf: () => ({ images: [f.image, second] }), cacheKey: () => "k", drawable: () => true,
      refreshFrameWindows: vi.fn(), windowWord: () => "", fetchGrey: fetcher, paintGrey: vi.fn(), autoWords: () => "", greyAspect: () => ({ x: 1, y: 1 }), sizeTile: vi.fn(), lastPointer: null,
      filePosts: new Map([[f.file, "a.b"]]), activeCell: 2, selected: 8, valueState: state, noteKey: (image: { frame: number } | null) => image ? String(image.frame) : "", hideFault: vi.fn(), syncStage: vi.fn(), refreshMag: vi.fn(),
      cancelDraft: vi.fn(), paintValue: vi.fn(), clearLine: vi.fn(), scheduleLink: vi.fn(), paintOverlays: vi.fn(), paintEdges: vi.fn(), checksShown: vi.fn(), syncKey: vi.fn(), showSentence: vi.fn(),
      seriesByKey: new Map([["s", { images: [f.image, second], omitted: 0 }]]), counter, scrubber, paintMarks: vi.fn(), syncCineLine: vi.fn(), drawGrey: draw, copyWindow: copy, schedulePrefetch: vi.fn() });
    return { ...f, ...p, old, vp, grey, first, rest, fetcher, nodes, labels, state, counter, draw, copy };
  }
  it("keeps primary identity and labels until tile0 writes, then awaits the remaining turn", async () => {
    const p = grid(); let done = false;
    const work = p.call<Promise<boolean>>("publishVideoGrid", p.vp, p.image, p.vp).then(value => { done = true; return value; });
    expect(p.vp.paintedImage).toBe(p.old); expect(p.counter.textContent).toBe("Old frame"); expect(p.state.shown).toBe("old RGB"); expect(p.context.selected).toBe(8);
    p.first.resolve(p.grey); await vi.waitFor(() => expect(p.fetcher).toHaveBeenCalledTimes(2));
    expect(p.vp.paintedImage).toBe(p.image); expect(p.counter.textContent).toBe("1 / 2"); expect(p.state.shown).toBe(""); expect(p.context.selected).toBeNull(); expect(done).toBe(false);
    p.rest.resolve(p.grey); expect(await work).toBe(true); expect(p.fetcher).toHaveBeenCalledTimes(2); expect(p.draw).not.toHaveBeenCalled();
  });
  it("first-tile refusal preserves old publication and stops the cine step", async () => {
    const p = grid(), stop = vi.fn(), work = p.call<Promise<boolean>>("publishVideoGrid", p.vp, p.image, p.vp), show = vi.fn(() => work);
    Object.assign(p.context, { activeViewport: () => p.vp, upcomingImage: () => p.image, showIndex: show, playing: false, playToken: 0, playLate: false,
      performance: { now: () => 0 }, ICON_PAUSE: "pause", playButton: { setAttribute: vi.fn(), classList: { add: vi.fn() } }, stopPlay: () => { p.context.playing = false; stop(); } });
    p.call("startPlay"); expect(p.vp.paintedImage).toBe(p.old); expect(p.counter.textContent).toBe("Old frame");
    p.first.resolve(new Error("Video preview unavailable")); expect(await work).toBe(false); await vi.waitFor(() => expect(stop).toHaveBeenCalledOnce());
    expect(show).toHaveBeenCalledOnce(); expect(p.vp.paintedImage).toBe(p.old); expect(p.nodes[0]!.paintedImage).toBe(p.old); expect(p.counter.textContent).toBe("Old frame"); expect(p.state.shown).toBe("old RGB"); expect(p.context.selected).toBe(8);
  });
  it("commits a grid window trial only after its first visible tile succeeds", async () => {
    const p = grid(true), previous = p.vp.overrideWindow;
    const work = p.call<Promise<boolean>>("chooseWindow", p.vp, { override: { center: 128, width: 256, fn: "LINEAR" } });
    await vi.waitFor(() => expect(p.fetcher).toHaveBeenCalledTimes(2)); expect(p.vp.overrideWindow).toBe(previous); expect(p.vp.paintedImage).toBe(p.old);
    p.first.resolve(p.grey); await vi.waitFor(() => expect(p.fetcher).toHaveBeenCalledTimes(3)); expect(p.vp.overrideWindow).toMatchObject({ center: 128, width: 256 }); expect(p.copy).not.toHaveBeenCalled();
    p.rest.resolve(p.grey); expect(await work).toBe(true); expect(p.copy).toHaveBeenCalledOnce(); expect(p.draw).not.toHaveBeenCalled();
  });
  it("a failed visible trial keeps the old window and never propagates it", async () => {
    const p = grid(true), previous = p.vp.overrideWindow;
    const work = p.call<Promise<boolean>>("chooseWindow", p.vp, { override: { center: 128, width: 256, fn: "LINEAR" } });
    await vi.waitFor(() => expect(p.fetcher).toHaveBeenCalledTimes(2)); p.first.resolve(new Error("Video preview unavailable"));
    expect(await work).toBe(false); expect(p.vp.overrideWindow).toBe(previous); expect(p.vp.paintedImage).toBe(p.old); expect(p.copy).not.toHaveBeenCalled();
  });
  it("does not publish a tile when its settled raster carries an older native ID", async () => {
    const p = grid(), posts = p.context.filePosts as Map<unknown, string>;
    p.context.fetchGrey = async (_image: unknown, _view: unknown, options: { transport: { file: string } }) => {
      options.transport.file = "a.b"; queueMicrotask(() => posts.set(p.file, "c.d")); return p.grey;
    };
    expect(await p.call("publishVideoGrid", p.vp, p.image, p.vp)).toBe(false);
    expect(p.vp.paintedImage).toBe(p.old); expect(p.nodes[0]!.paintedImage).toBe(p.old); expect(p.counter.textContent).toBe("Old frame");
  });
  it("does not commit a trial after its native ID changes at the promise handoff", async () => {
    const p = grid(true), previous = p.vp.overrideWindow, posts = p.context.filePosts as Map<unknown, string>;
    p.context.fetchGrey = async (_image: unknown, _view: unknown, options: { transport: { file: string } }) => {
      options.transport.file = "a.b"; queueMicrotask(() => posts.set(p.file, "c.d")); return p.grey;
    };
    expect(await p.call("chooseWindow", p.vp, { override: { center: 128, width: 256, fn: "LINEAR" } })).toBe(false);
    expect(p.vp.overrideWindow).toBe(previous); expect(p.vp.paintedImage).toBe(p.old); expect(p.copy).not.toHaveBeenCalled();
  });

});

describe("main-to-visible-grid scheduling", () => {
  it("defers the grid until main preparation and awaits visible failure without hidden publication", async () => {
    const f = fixture(), old = { ...f.image, frame: 0 }, main = held<unknown>(), visible = held<boolean>(), order: string[] = [];
    const vp = { ...f.owner, paintedImage: old, mainAbort: new AbortController(), tileAbort: new AbortController(), tileToken: 0, liveToken: 0,
      tileMode: true, mainBusy: false, mainTail: Promise.resolve(false), scrollDir: 1, invert: false, activePreset: null, draftWindow: null };
    const paint = vi.fn(() => { order.push("hidden publication"); vp.paintedImage = f.image; return true; });
    const tiles = vi.fn(() => { order.push("early tiles"); });
    const publish = vi.fn(async () => { order.push("visible grid"); return await visible.promise; });
    const p = page([...common, "showIndex", "pumpMain"], { seriesOf: () => ({ key: "s", images: [old, f.image] }), currentImage: () => f.image,
      noteKey: () => "same-file", directionOf: () => 1, positions: new Map(), activeCell: 2, refreshFrameWindows: vi.fn(), syncWindowList: vi.fn(),
      gridAllowed: () => true, syncToolButtons: vi.fn(), drawable: () => true, cellShown: () => true, cacheKey: () => "k", paintHeld: () => false,
      seriesWindowWanted: () => false, schedulePrefetch: vi.fn(), paintTiles: tiles, filePosts: new Map([[f.file, "a.b"]]),
      fetchGrey: async (_image: unknown, _view: unknown, options: { transport: { file: string } }) => { options.transport.file = "a.b"; order.push("main preparation"); return await main.promise; },
      publishVideoGrid: publish, applyGrey: paint });
    const work = p.call<Promise<boolean>>("showIndex", vp, 1);
    expect(order).toEqual(["main preparation"]); expect(vp.tileAbort.signal.aborted).toBe(true);
    main.resolve({}); await vi.waitFor(() => expect(publish).toHaveBeenCalledOnce());
    expect(vp.paintedImage).toBe(old); expect(paint).not.toHaveBeenCalled(); expect(tiles).not.toHaveBeenCalled();
    visible.resolve(false); expect(await work).toBe(false); expect(vp.paintedImage).toBe(old); expect(order).toEqual(["main preparation", "visible grid"]);
  });
});


describe("final native-ID publication handoff", () => {
  it("retries main preparation rather than publishing a raster for the previous ID", async () => {
    const f = fixture(), old = { ...f.image, frame: 0 }, posts = new Map([[f.file, "a.b"]]), paint = vi.fn(() => true); let calls = 0;
    const vp = { ...f.owner, paintedImage: old, mainBusy: false, mainAbort: new AbortController(), tileMode: false };
    const p = page([...common, "pumpMain"], { currentImage: () => f.image, drawable: () => true, cellShown: () => true, cacheKey: () => "k", seriesWindowWanted: () => false,
      paintHeld: () => false, filePosts: posts, openFiles: new Set([f.file]), applyGrey: paint, retainedVideoFault: vi.fn(),
      fetchGrey: async (_image: unknown, _view: unknown, options: { transport: { file: string } }) => {
        calls += 1; if (calls > 1) throw new Error("controlled next request refusal");
        options.transport.file = "a.b"; queueMicrotask(() => posts.set(f.file, "c.d")); return {};
      } });
    expect(await p.call("pumpMain", vp)).toBe(false); expect(calls).toBe(2); expect(paint).not.toHaveBeenCalled(); expect(vp.paintedImage).toBe(old);
  });
  it("does not publish a live trial whose native ID changed after response settlement", async () => {
    const f = fixture(), old = { ...f.image, frame: 0 }, posts = new Map([[f.file, "a.b"]]), paint = vi.fn();
    const vp = { ...f.owner, paintedImage: old, mainAbort: new AbortController(), liveBusy: false, liveToken: 2, tileMode: false, draftWindow: { center: 1, width: 2, fn: "LINEAR" } };
    const p = page([...common, "scheduleLive"], { currentImage: () => f.image, filePosts: posts, applyGrey: paint,
      requestGrey: async (_image: unknown, options: { transport: { file: string } }) => { options.transport.file = "a.b"; queueMicrotask(() => posts.set(f.file, "c.d")); return {}; } });
    await p.call("scheduleLive", vp); expect(paint).not.toHaveBeenCalled(); expect(vp.paintedImage).toBe(old);
  });
  it("rejects stale native thumbnail replies but still displays a completed held-only cached raster", async () => {
    const f = fixture();
    for (const [cached, changed] of [[false, false], [true, false], [true, true]]) {
      const posts = new Map([[f.file, "a.b"]]), bitmap = vi.fn(() => ({})), changedFlags = new Set();
      const p = page([...common, "paintThumbs"], { thumbGeneration: 0, thumbBitmaps: new Map(), thumbFiles: new Map(), seriesList: [{ key: "s", images: [f.image] }],
        drawable: () => true, PLAIN_VIEW: {}, filePosts: posts, changedFiles: changedFlags, seriesEl: { querySelectorAll: () => [] }, paintThumbBitmap: bitmap,
        fetchGrey: async (_image: unknown, _view: unknown, options: { heldOnly: boolean; transport: { file: string } }) => {
          expect(options.heldOnly).toBe(true); if (!cached) options.transport.file = "a.b";
          queueMicrotask(() => { posts.set(f.file, "c.d"); if (changed) changedFlags.add(f.file); }); return {};
        } });
      await p.call("paintThumbs"); expect(bitmap).toHaveBeenCalledTimes(cached && !changed ? 1 : 0);
    }
  });
  it("does not put a stale native prefetch reply into the raster cache", async () => {
    const f = fixture(), posts = new Map([[f.file, "a.b"]]), remember = vi.fn();
    const vp = { ...f.owner, scrollDir: 1, prefetchAbort: new AbortController() };
    const p = page([...common, "schedulePrefetch", "greyBytes"], { currentImage: () => f.image, seriesOf: () => ({ images: [{ ...f.image, frame: 0 }, f.image, { ...f.image, frame: 2 }] }),
      seriesWindowWanted: () => false, prefetchCovered: () => false, cacheGeneration: 1, drawable: () => true, cacheKey: () => "k", cache: new Map(), inflight: new Map(),
      CACHE_BYTE_BUDGET: 64 * 1024 * 1024,
      filePosts: posts, rememberGrey: remember,
      requestGrey: async (_image: unknown, options: { transport: { file: string } }) => { options.transport.file = "a.b"; queueMicrotask(() => posts.set(f.file, "c.d")); return {}; } });
    p.call("schedulePrefetch", vp); await new Promise(resolve => setTimeout(resolve, 0)); expect(remember).not.toHaveBeenCalled();
  });
});

// A named native preview refusal must leave a genuinely committed local frame
// in place until the existing series button retries the current render.
describe("native reconstruction capacity retry", () => {
  function localPreview(failedTile: number | null = null) {
    const file = { name: "synthetic-reconstruction.dcm" };
    const current = { file, frame: 1, info: { colour: true } };
    const old = { ...current, frame: 0 };
    const oldBytes = new Uint8Array([10, 30, 50, 100, 110, 120]);
    const newBytes = new Uint8Array([31, 63, 95, 127, 159, 191]);
    const tiles = Array.from({ length: 4 }, (_, index) => ({ ...current, frame: index + 1 }));
    tiles[0] = current;
    const nodes = tiles.map((image, index) => ({ width: 2, height: 1, bytes: oldBytes,
      paintedImage: index === failedTile ? old : image,
      paintedKey: index === failedTile ? "old" : `tile-${image.frame}`,
      getContext: () => ({}), dataset: { aspect: "1" } }));
    const labels = nodes.map((_, index) => ({ textContent: `Held tile ${index} at a prior window`,
      classList: { remove: vi.fn(), add: vi.fn() } }));
    const vp = { cell: 0, loadToken: 4, viewIndex: 1, windowChoice: 2, seriesKey: "s",
      overrideWindow: { center: 84, width: 192, fn: "LINEAR" },
      tileMode: failedTile !== null, tileToken: 0, tileAbort: new AbortController(),
      mainBusy: false, mainAbort: new AbortController(), paintedImage: old,
      paintedKey: "old", grey: { bytes: oldBytes }, owedDraw: true, trialInFlight: null as number | null,
      dom: { ink: { setAttribute: vi.fn(), childElementCount: 0 }, refs: { setAttribute: vi.fn() },
        tiles: { querySelectorAll: (selector: string) => selector === "canvas" ? nodes : labels } } };
    const series = { images: [old, ...tiles] };
    const bitmap: { hidden: boolean; bytes: Uint8Array } = { hidden: false, bytes: oldBytes };
    const good = new Response(newBytes, { headers: {
      "X-Ocelli-Width": "2", "X-Ocelli-Height": "1", "X-Ocelli-Channels": "3",
    } });
    const busy = new Response("Reconstruction is busy.", { status: 503, headers: { "X-Ocelli-Error": "reconstruction-busy" } });
    const postPreview = vi.fn().mockResolvedValueOnce(busy).mockResolvedValueOnce(good);
    const showFault = vi.fn(() => { bitmap.hidden = true; });
    const faultShown = vi.fn();
    const drawGrey = vi.fn((_vp: unknown, grey: { bytes: Uint8Array }) => {
      bitmap.bytes = grey.bytes;
      return true;
    });
    const paintGrey = vi.fn((_context: unknown, node: { bytes: Uint8Array }, grey: { bytes: Uint8Array }) => {
      node.bytes = grey.bytes;
    });
    const sentence = { textContent: "" };
    const inflight = new Map();
    const rememberGrey = vi.fn();
    const p = page([...common, "requestGrey", "requestWindowChoice", "headerNumber", "validPixelAspectRatio", "superseded", "fetchGrey",
      "pumpMain", "loadSeries", "previewReconstructionRetryCurrent", "showSentence", "toolId", "applyGrey", "adoptGrey", "paintTiles"], {
      activeCell: 0, activeViewport: () => vp, currentImage: () => series.images[vp.viewIndex],
      seriesByKey: new Map([["s", series]]), cacheKey: (image: { frame: number }) => `tile-${image.frame}`, drawable: () => true,
      seriesOf: () => series, openFiles: new Set([file]), refreshFrameWindows: vi.fn(), paintGrey,
      lastPointer: null, autoWords: () => "", sizeTile: vi.fn(),
      seriesWindowWanted: () => false, cellShown: () => true, schedulePrefetch: vi.fn(), paintHeld: () => false,
      postPreview, PLAIN_VIEW: {}, processBack: vi.fn(), windowView: (_image: unknown, view: unknown) => view,
      effectiveIndex: () => 0, seriesHeader: () => "", fileSerial: () => 1,
      takeGrey: () => null, cacheGeneration: 1, inflight, rememberGrey,
      showFault, faultShown, drawGrey, sentence, hoverSentence: "", windowNotice: "", SENTENCE: {}, tool: "scroll",
      displayedImage: () => vp.paintedImage, iccWarning: () => "",
      hideFault: vi.fn(), greyAspect: () => ({ x: 1, y: 1 }), windowWord: () => "", syncStage: vi.fn(),
      layoutViewport: vi.fn(), noteKey: (image: { frame: number }) => image.frame, notes: new Map(), draft: null,
      selected: null, valueState: { cell: -1 }, cancelDraft: vi.fn(), clearImageLines: vi.fn(), scheduleLink: vi.fn(),
      refreshMag: vi.fn(), commitLabels: vi.fn(), paintOverlays: vi.fn(), paintEdges: vi.fn(), syncKey: vi.fn(), checksShown: vi.fn(), syncFilter: vi.fn(),
    });
    return { p, vp, bitmap, old, current, oldBytes, newBytes, busy, postPreview, showFault, faultShown,
      drawGrey, sentence, inflight, rememberGrey, paintGrey, nodes, labels, tiles };
  }

  it("keeps prior pixels and reissues the exact frame from the same series without changing generation", async () => {
    const f = localPreview();
    const first = await f.p.call("pumpMain", f.vp);
    expect(f.bitmap).toEqual({ hidden: false, bytes: f.oldBytes });
    expect(first).toBe(false);
    expect(f.postPreview).toHaveBeenCalledOnce();
    expect(f.vp.paintedImage).toBe(f.old);
    expect(f.vp.paintedKey).toBe("old");
    expect(f.vp.loadToken).toBe(4);
    expect(f.showFault).not.toHaveBeenCalled();
    expect(f.faultShown).not.toHaveBeenCalled();
    expect(f.drawGrey).not.toHaveBeenCalled();
    expect(f.rememberGrey).not.toHaveBeenCalled();
    expect(f.inflight.size).toBe(0);
    expect(f.sentence.textContent).toContain("reconstruction-busy");
    expect(await f.p.call("loadSeries", f.vp, "s")).toBe(true);
    expect(f.postPreview).toHaveBeenCalledTimes(2);
    const headers = { "X-Ocelli-Frame": "1", "X-Ocelli-Window-Center": "84",
      "X-Ocelli-Window-Width": "192", "X-Ocelli-Window-Function": "LINEAR" };
    expect(f.postPreview.mock.calls.map(call => [call[0], call[1]])).toEqual([[f.current, headers], [f.current, headers]]);
    expect(f.vp.loadToken).toBe(4);
    expect(f.vp.windowChoice).toBe(2);
    expect(f.vp.paintedImage).toBe(f.current);
    expect(f.bitmap).toEqual({ hidden: false, bytes: f.newBytes });
    expect(f.drawGrey).toHaveBeenCalledOnce();
    expect(f.rememberGrey).toHaveBeenCalledOnce();
    expect(f.inflight.size).toBe(0);
    f.p.call("showSentence");
    expect(f.sentence.textContent).toBe("");
  });

  it("does not show a named busy reply for a superseded render", async () => {
    const f = localPreview();
    const reply = held<Response>();
    f.postPreview.mockReset().mockReturnValueOnce(reply.promise);
    const drawing = f.p.call<Promise<boolean>>("pumpMain", f.vp);
    f.vp.windowChoice += 1;
    f.vp.trialInFlight = 3;
    reply.resolve(f.busy);
    expect(await drawing).toBe(false);
    expect(f.postPreview).toHaveBeenCalledOnce();
    expect(f.sentence.textContent).toBe("");
    expect(f.vp.paintedImage).toBe(f.old);
    expect(f.showFault).not.toHaveBeenCalled();
    expect(f.inflight.size).toBe(0);
  });

  it.each([0, 1])("keeps visible tile %s and its label until the exact four-image retry", async failedTile => {
    const f = localPreview(failedTile);
    const reply = held<Response>();
    const good = new Response(f.newBytes, { headers: {
      "X-Ocelli-Width": "2", "X-Ocelli-Height": "1", "X-Ocelli-Channels": "3",
    } });
    f.postPreview.mockReset().mockReturnValueOnce(reply.promise).mockResolvedValueOnce(good);
    const previousLabel = f.labels[failedTile]!.textContent;
    const draw = f.p.call<Promise<unknown>>("paintTiles", f.vp);
    await vi.waitFor(() => expect(f.postPreview).toHaveBeenCalledOnce());
    expect(f.labels[failedTile]!.textContent).toBe(previousLabel);
    reply.resolve(f.busy);
    await draw;
    expect(f.nodes[failedTile]).toMatchObject({ paintedImage: f.old, paintedKey: "old", width: 2, height: 1, bytes: f.oldBytes });
    expect(f.labels[failedTile]!.textContent).toBe(previousLabel);
    expect(f.paintGrey).not.toHaveBeenCalled();
    expect(f.rememberGrey).not.toHaveBeenCalled();
    expect(f.sentence.textContent).toContain("reconstruction-busy");
    await f.p.call("loadSeries", f.vp, "s");
    const image = f.tiles[failedTile]!;
    const headers = { "X-Ocelli-Frame": String(image.frame), "X-Ocelli-Window-Center": "84",
      "X-Ocelli-Window-Width": "192", "X-Ocelli-Window-Function": "LINEAR" };
    expect(f.postPreview.mock.calls.map(call => [call[0], call[1]])).toEqual([[image, headers], [image, headers]]);
    expect(f.vp.loadToken).toBe(4);
    expect(f.vp.windowChoice).toBe(2);
    expect(f.paintGrey).toHaveBeenCalledOnce();
    expect(f.drawGrey).not.toHaveBeenCalled();
    expect(f.showFault).not.toHaveBeenCalled();
    expect(f.nodes[failedTile]).toMatchObject({ paintedImage: image, paintedKey: `tile-${image.frame}`, bytes: f.newBytes });
    expect(f.labels[failedTile]!.textContent).toMatch(`Image ${image.frame + 1}  WW`);
    expect(f.sentence.textContent).toBe("");
    for (const [index, node] of f.nodes.entries()) {
      if (index !== failedTile) {
        expect(node.bytes).toBe(f.oldBytes);
        expect(f.labels[index]!.textContent).toBe(`Held tile ${index} at a prior window`);
      }
    }
  });
});
