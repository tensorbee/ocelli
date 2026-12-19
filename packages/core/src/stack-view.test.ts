/**
 * F-301, the stack view on the main thread, with stubbed workers.
 *
 * The render and decode workers are fakes that record every message and
 * answer only what each test says, so the tests count what the view posts
 * and read what it resolves. The pool is F-300's real `openStackDecodePool`
 * over fake decode workers. The DOM is the minimum the view touches: a host
 * that is an `EventTarget` with `appendChild`, a canvas whose box the test
 * sets, `ResizeObserver`, `matchMedia` and a manual animation frame.
 *
 * AC9 and AC13 are fixtures from `docs/lld/viewport.md` "The mapping" and
 * PS3.3 C.7.6.2.1.1, typed in from the hand arithmetic beside each row and
 * never read off the implementation.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  COMMAND_ID,
  EVENT_HEADER_BYTES,
  EVENT_KIND_OFFSET,
  EVENT_PAYLOAD_OFFSET,
  EVENT_RING_PENDING_OFFSET,
  EVENT_SEQ_OFFSET,
  EVENT_STRIDE,
  EVENT_VIEWPORT_OFFSET,
  RING_EVENT_KIND,
  STATE_CAMERA_OFFSET,
  VIEWPORT_STATE_BYTES,
} from "./generated.js";
import type { FrameFacts } from "./frame-facts.js";
import { OcelliError } from "./ocelli-error.js";
import {
  cameraCanvasToImage,
  cameraImageToCanvas,
  createStackView,
  elementToImage,
  imageToElement,
  type StackDisplay,
  type StackPixelMap,
  type StackView,
} from "./stack-view.js";
import { openStackDecodePool, type StackDecodePool } from "./stack-workers.js";

type Message = Record<string, unknown>;

class FakeWorker {
  readonly messages: Message[] = [];
  readonly listeners = new Set<(event: { data: unknown }) => void>();
  terminated = false;
  responder: ((message: Message) => void) | null = null;
  postMessage(message: Message): void {
    this.messages.push(message);
    for (const value of Object.values(message)) {
      if (value instanceof MessagePort) ports.push(value);
      if (Array.isArray(value)) for (const item of value) if (item instanceof MessagePort) ports.push(item);
    }
    const responder = this.responder;
    if (responder !== null) queueMicrotask(() => responder(message));
  }
  addEventListener(type: string, listener: (event: { data: unknown }) => void): void {
    if (type === "message") this.listeners.add(listener);
  }
  removeEventListener(type: string, listener: (event: { data: unknown }) => void): void {
    if (type === "message") this.listeners.delete(listener);
  }
  terminate(): void {
    this.terminated = true;
  }
  emit(data: unknown): void {
    for (const listener of [...this.listeners]) listener({ data });
  }
  sent(kind: string): Message[] {
    return this.messages.filter((message) => message.kind === kind);
  }
}

class FakeCanvas {
  readonly style: Record<string, string> = {};
  parent: FakeHost | null = null;
  box = { width: 200, height: 100 };
  transferControlToOffscreen(): object {
    return {};
  }
  remove(): void {
    if (this.parent !== null) {
      this.parent.children.splice(this.parent.children.indexOf(this), 1);
      this.parent = null;
    }
  }
  getBoundingClientRect(): { width: number; height: number } {
    return this.box;
  }
}

class FakeHost extends EventTarget {
  readonly children: FakeCanvas[] = [];
  readonly events: Event[] = [];
  appendChild(child: FakeCanvas): FakeCanvas {
    this.children.push(child);
    child.parent = this;
    return child;
  }
  override dispatchEvent(event: Event): boolean {
    this.events.push(event);
    return super.dispatchEvent(event);
  }
  named(name: string): Event[] {
    return this.events.filter((event) => event.type === name);
  }
}

const ports: MessagePort[] = [];
let frames: (() => void)[] = [];
let observers: (() => void)[] = [];
let ratioListeners: (() => void)[] = [];
let renders: FakeWorker[] = [];

function animationFrame(): void {
  const due = frames;
  frames = [];
  for (const run of due) run();
}

async function settle(): Promise<void> {
  for (let turn = 0; turn < 6; turn += 1) await new Promise((resolve) => setTimeout(resolve, 0));
}

/** The 96-byte readback with `camera` written as f32, the session's layout. */
function stateWith(camera: readonly number[]): ArrayBuffer {
  const state = new ArrayBuffer(VIEWPORT_STATE_BYTES);
  const view = new DataView(state);
  camera.forEach((value, at) => view.setFloat32(STATE_CAMERA_OFFSET + at * 4, value, true));
  return state;
}

/**
 * The column-major canvas-to-image camera of a fitted view, by hand.
 * `docs/lld/viewport.md` "The mapping": canvas = (image - centre) * s * zoom
 * + anchor + pan at spacing 1, no rotation and no flip, so image =
 * (canvas - anchor - pan) / (s * zoom) + centre.
 */
function fittedCamera(
  css: { width: number; height: number },
  image: { columns: number; rows: number },
  zoom: number,
  pan: { x: number; y: number },
): number[] {
  const s = Math.min(css.width / image.columns, css.height / image.rows);
  const k = 1 / (s * zoom);
  const tx = -(css.width / 2 + pan.x) * k + image.columns / 2;
  const ty = -(css.height / 2 + pan.y) * k + image.rows / 2;
  return [k, 0, 0, 0, 0, k, 0, 0, 0, 0, 1, 0, tx, ty, 0, 1];
}

const FIT_200_100 = fittedCamera({ width: 200, height: 100 }, { columns: 4, rows: 2 }, 1, { x: 0, y: 0 });

function facts(kind: "monochrome" | "rgb" = "monochrome", window: FrameFacts["window"] = null): FrameFacts {
  return {
    kind,
    columns: 4,
    rows: 2,
    frames: 1,
    window,
    windowSource: window === null ? (kind === "rgb" ? "none" : "voi-lut") : "file",
    monochrome1: false,
    icc: "none",
    presentation: "none",
    content: 7n,
  };
}

interface FakeKey {
  readonly series: bigint;
  readonly instance: number;
  readonly frame: number;
}

function keyText(key: FakeKey): string {
  return `${key.series}:${key.instance}:${key.frame}`;
}

/** A render worker that answers the bookkeeping messages and nothing else. */
function fakeRender(): FakeWorker {
  const render = new FakeWorker();
  let epoch = 0;
  let camera = FIT_200_100;
  // The seq of the last display this worker applied, which every readback
  // echoes, as the real render worker does. A new worker starts at 0.
  let displaySeq = 0;
  const resident = new Map<number, FrameFacts>();
  // F-302. The keys of the installed stack, so a one-frame release drops
  // every index the session keys the same, as the session's cache does.
  let keys: FakeKey[] = [];
  Object.assign(render, {
    resident,
    setCamera: (next: number[]) => (camera = next),
    displaySeq: () => displaySeq,
  });
  render.responder = (message) => {
    const id = message.id;
    switch (message.kind) {
      case "bind":
        render.emit({ kind: "ready", id, ok: true });
        return;
      case "stack":
        epoch += 1;
        keys = message.keys as FakeKey[];
        resident.clear();
        render.emit({ kind: "stack", id, ok: true, epoch });
        return;
      case "release-frame": {
        const wanted = keyText(message as unknown as FakeKey);
        let count = 0;
        for (const index of [...resident.keys()]) {
          const key = keys[index];
          if (key !== undefined && keyText(key) === wanted) {
            resident.delete(index);
            count = 1;
          }
        }
        render.emit({ kind: "released", id, ok: true, count });
        return;
      }
      case "release": {
        const held = new Set([...resident.keys()].map((index) => keyText(keys[index] as FakeKey)));
        resident.clear();
        render.emit({ kind: "released", id, ok: true, count: held.size });
        return;
      }
      case "show": {
        const kept = resident.get(message.index as number);
        render.emit(
          kept === undefined
            ? { kind: "shown", id, ok: true, resident: false }
            : { kind: "shown", id, ok: true, resident: true, facts: kept, seq: displaySeq, state: stateWith(camera) },
        );
        return;
      }
      case "display":
        displaySeq = message.seq as number;
        render.emit({ kind: "displayed", id, ok: true, seq: message.seq, state: stateWith(camera) });
        return;
      case "resize":
        render.emit({ kind: "resized", id, ok: true, seq: displaySeq, state: stateWith(camera) });
        return;
      case "clear":
        render.emit({ kind: "cleared", id, ok: true });
        return;
      default:
    }
  };
  renders.push(render);
  return render;
}

function residentOf(render: FakeWorker): Map<number, FrameFacts> {
  return (render as unknown as { resident: Map<number, FrameFacts> }).resident;
}

function displaySeqOf(render: FakeWorker): number {
  return (render as unknown as { displaySeq: () => number }).displaySeq();
}

function setCamera(render: FakeWorker, camera: number[]): void {
  (render as unknown as { setCamera: (next: number[]) => void }).setCamera(camera);
}

interface World {
  readonly host: FakeHost;
  readonly pool: StackDecodePool;
  readonly decode: FakeWorker[];
  readonly view: StackView;
  render(): FakeWorker;
}

const ENTRIES = Array.from({ length: 8 }, (_, index) => ({ url: `http://ocelli.test/${index}.dcm`, frame: 0 }));

function openPool(decodeWorkers = 2): { pool: StackDecodePool; decode: FakeWorker[] } {
  const decode: FakeWorker[] = [];
  const pool = openStackDecodePool(
    {},
    {
      modules: { render: "http://ocelli.test/render.js", decode: "http://ocelli.test/decode.js" },
      decodeWorkers,
      decodeWorker: () => {
        const worker = new FakeWorker();
        decode.push(worker);
        return worker as unknown as Worker;
      },
    },
  );
  return { pool, decode };
}

async function world(shared?: { pool: StackDecodePool; decode: FakeWorker[] }, budget?: number): Promise<World> {
  const { pool, decode } = shared ?? openPool();
  const host = new FakeHost();
  const ownRenders: FakeWorker[] = [];
  const view = createStackView(host as unknown as HTMLElement, {
    pool,
    renderWorker: () => {
      const render = fakeRender();
      ownRenders.push(render);
      return render as unknown as Worker;
    },
    ...(budget === undefined ? {} : { frameBudgetBytes: budget }),
  });
  view.setStack(ENTRIES);
  await settle();
  return { host, pool, decode, view, render: () => ownRenders[ownRenders.length - 1] as FakeWorker };
}

/** Every fetch the decode workers were sent, in the order the view posted them. */
function fetches(decode: FakeWorker[]): Message[] {
  return decode.flatMap((worker) => worker.sent("fetch")).sort((a, b) => (a.id as number) - (b.id as number));
}

/** Answer one posted fetch as a decode worker and its frame would. */
function answer(
  w: World,
  fetch: Message,
  facts_: FrameFacts = facts(),
  camera: number[] = FIT_200_100,
): void {
  const worker = w.decode.find((candidate) => candidate.messages.includes(fetch));
  if (worker === undefined) throw new Error("the fetch was not posted");
  const render = w.render();
  if (fetch.prefetch === true) {
    render.emit({ kind: "cached", id: fetch.id, ok: true, index: fetch.index, epoch: fetch.epoch, facts: facts_ });
    residentOf(render).set(fetch.index as number, facts_);
  } else {
    render.emit({
      kind: "presented",
      id: fetch.id,
      ok: true,
      index: fetch.index,
      epoch: fetch.epoch,
      facts: facts_,
      seq: displaySeqOf(render),
      state: stateWith(camera),
    });
    residentOf(render).set(fetch.index as number, facts_);
  }
  worker.emit({
    kind: "fetched",
    id: fetch.id,
    portId: fetch.portId,
    generation: fetch.generation,
    ok: true,
    facts: new ArrayBuffer(76),
    frames: 1,
    modality: "OT",
  });
}

/** Read the display's invert flag and its packed Zoom factor and Pan. */
function displayed(message: Message): { invert: unknown; zoom: number; pan: [number, number] } {
  const bytes = new DataView(message.buffer as ArrayBuffer);
  const out = { invert: message.invert, zoom: Number.NaN, pan: [Number.NaN, Number.NaN] as [number, number] };
  let offset = 0;
  while (offset + 8 <= bytes.byteLength) {
    const kind = bytes.getUint16(offset, true);
    const length = bytes.getUint32(offset + 4, true);
    if (kind === COMMAND_ID.SetInvert) throw new Error("the view packs no SetInvert");
    if (kind === COMMAND_ID.Zoom) out.zoom = bytes.getFloat64(offset + 8, true);
    if (kind === COMMAND_ID.Pan) out.pan = [bytes.getFloat64(offset + 8, true), bytes.getFloat64(offset + 16, true)];
    offset += 8 + length;
  }
  return out;
}

const DISPLAY: StackDisplay = Object.freeze({
  window: null,
  invert: false,
  zoom: 1,
  pan: Object.freeze({ x: 0, y: 0 }),
});

function deepFreeze<T>(value: T): T {
  if (value !== null && typeof value === "object") {
    for (const inner of Object.values(value)) deepFreeze(inner);
    Object.freeze(value);
  }
  return value;
}

beforeEach(() => {
  frames = [];
  observers = [];
  ratioListeners = [];
  renders = [];
  vi.stubGlobal("OffscreenCanvas", function OffscreenCanvas() {});
  vi.stubGlobal("Worker", function Worker() {});
  vi.stubGlobal("devicePixelRatio", 1);
  vi.stubGlobal("document", { createElement: () => new FakeCanvas() });
  vi.stubGlobal("requestAnimationFrame", (run: () => void) => {
    frames.push(run);
    return frames.length;
  });
  vi.stubGlobal("cancelAnimationFrame", () => undefined);
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(readonly callback: () => void) {
        observers.push(callback);
      }
      observe(): void {}
      disconnect(): void {}
    },
  );
  vi.stubGlobal("matchMedia", () => ({
    addEventListener: (_type: string, listener: () => void) => ratioListeners.push(listener),
    removeEventListener: (_type: string, listener: () => void) => {
      ratioListeners = ratioListeners.filter((other) => other !== listener);
    },
  }));
});

afterEach(() => {
  for (const port of ports.splice(0)) port.close();
  vi.unstubAllGlobals();
});

function canvasOf(host: FakeHost): FakeCanvas {
  const canvas = host.children[0];
  if (canvas === undefined) throw new Error("no canvas");
  return canvas;
}

describe("AC9, the transform fixture: docs/lld/viewport.md 'The mapping', PS3.3 C.7.6.2.1.1", () => {
  // A 4 by 2 image at spacing 1 by 1 on a 200 by 100 CSS canvas, fit. The
  // fit scale is min(200 / 4, 100 / 2) = 50, the image centre (2, 1) lands
  // on the canvas centre (100, 50), and canvas = (image - (2, 1)) * 50 *
  // zoom + (100, 50) + pan. The camera holds f32, so each point is read to
  // 1e-4 CSS px. f32(0.02) is 0.0199999995529651641845703125, so the
  // inverse of image x = 4 is 200.0000045, inside that bound.
  const rows: [string, number[], [number, number], [number, number]][] = [
    ["fit, image (0, 0)", FIT_200_100, [0, 0], [0, 0]],
    ["fit, image (4, 2)", FIT_200_100, [4, 2], [200, 100]],
    ["fit, image (2, 1)", FIT_200_100, [2, 1], [100, 50]],
    // The centre of pixel (0, 0) is image (0.5, 0.5), C.7.6.2.1.1: 0.5 * 50.
    ["fit, pixel centre (0.5, 0.5)", FIT_200_100, [0.5, 0.5], [25, 25]],
    // Zoom 2: (0 - 2) * 100 + 100 = -100 and (0 - 1) * 100 + 50 = -50.
    [
      "zoom 2, image (0, 0)",
      fittedCamera({ width: 200, height: 100 }, { columns: 4, rows: 2 }, 2, { x: 0, y: 0 }),
      [0, 0],
      [-100, -50],
    ],
    // Then Pan (10, -5): (-100 + 10, -50 - 5).
    [
      "zoom 2 and pan (10, -5), image (0, 0)",
      fittedCamera({ width: 200, height: 100 }, { columns: 4, rows: 2 }, 2, { x: 10, y: -5 }),
      [0, 0],
      [-90, -55],
    ],
  ];

  for (const [name, camera, image, canvas] of rows) {
    it(name, async () => {
      const w = await world();
      void w.view.show(0);
      await settle();
      const fetch = fetches(w.decode)[0];
      if (fetch === undefined) throw new Error("no fetch");
      answer(w, fetch, facts(), camera);
      await settle();
      const forward = w.view.imageToCanvas(image[0], image[1]);
      expect(forward?.x).toBeCloseTo(canvas[0], 4);
      expect(forward?.y).toBeCloseTo(canvas[1], 4);
      const back = w.view.canvasToImage(canvas[0], canvas[1]);
      expect(back?.x).toBeCloseTo(image[0], 4);
      expect(back?.y).toBeCloseTo(image[1], 4);
    });
  }

  it("reads the camera column-major: a quarter turn exact in f32", () => {
    // canvas -> image: x' = y / 64, y' = -x / 64 + 2. Column-major, m4 is
    // the y coefficient of x' and m1 the x coefficient of y'. Inverting by
    // hand: y = 64 x', x = 64 (2 - y'). Image (1, 0.5) is canvas (96, 64).
    // A row-major reading swaps m1 and m4 and gives (-32, -64).
    const quarter = [0, -1 / 64, 0, 0, 1 / 64, 0, 0, 0, 0, 0, 1, 0, 0, 2, 0, 1];
    const f32 = Array.from(new Float32Array(quarter));
    expect(cameraImageToCanvas(f32, 1, 0.5)).toEqual({ x: 96, y: 64 });
    expect(cameraCanvasToImage(f32, 96, 64)).toEqual({ x: 1, y: 0.5 });
  });

  it("answers null for a singular or non-finite camera", () => {
    expect(cameraImageToCanvas([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1], 1, 1)).toBeNull();
    expect(cameraImageToCanvas([Number.NaN, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1], 1, 1)).toBeNull();
  });

  it("fitScale is the presented column length over the batch's zoom: 50 at fit, 50 at zoom 2", async () => {
    const w = await world();
    expect(w.view.fitScale()).toBeNull();
    void w.view.show(0);
    await settle();
    const fetch = fetches(w.decode)[0];
    if (fetch === undefined) throw new Error("no fetch");
    answer(w, fetch);
    await settle();
    expect(w.view.fitScale()).toBeCloseTo(50, 4);
    setCamera(w.render(), fittedCamera({ width: 200, height: 100 }, { columns: 4, rows: 2 }, 2, { x: 0, y: 0 }));
    w.view.setDisplay({ ...DISPLAY, zoom: 2 });
    animationFrame();
    await settle();
    expect(w.view.fitScale()).toBeCloseTo(50, 4);
  });
});

describe("AC13, a resize keeps the image centred: docs/lld/viewport.md 'The mapping'", () => {
  it("F-328 permits the identical public resize after a refusal", async () => {
    const w = await world();
    const worker = w.render();
    const respond = worker.responder;
    const shown = w.view.show(0);
    await settle();
    const fetch = fetches(w.decode)[0];
    if (fetch === undefined) throw new Error("no fetch");
    answer(w, fetch);
    expect(await shown).toMatchObject({ status: "shown" });
    const map = w.view.pixelMap();
    expect(map).not.toBeNull();
    worker.responder = (message) => {
      if (message.kind === "resize") {
        worker.emit({ kind: "presentation-lost" });
        worker.emit({ kind: "refused", id: message.id, code: "extent" });
      } else respond?.(message);
    };
    canvasOf(w.host).box = { width: 400, height: 100 };
    w.view.resize();
    await settle();
    expect(w.view.pixelMap()).toBeNull();
    const stack = worker.sent("stack").length;
    worker.responder = (message) => {
      if (message.kind === "resize") {
        worker.emit({
          kind: "presentation-restored", ok: true, epoch: stack, index: 0,
          facts: facts(), seq: 0, state: stateWith(FIT_200_100),
        });
        worker.emit({ kind: "resized", id: message.id, ok: true, seq: 0, state: stateWith(FIT_200_100) });
      } else respond?.(message);
    };
    w.view.resize();
    await settle();
    expect(worker.sent("resize")).toHaveLength(2);
    expect(w.host.named("viewport.resized")).toHaveLength(1);
    expect(w.view.pixelMap()).toMatchObject({ rows: map?.rows, columns: map?.columns, affine: map?.affine });
    expect(await w.view.show(0)).toMatchObject({ status: "shown", resident: true });
  });

  it("posts one resize for a new box, none for the same box, and reads (210, 45)", async () => {
    const w = await world();
    const canvas = canvasOf(w.host);
    canvas.box = { width: 400, height: 100 };
    // 400 by 100, fit scale min(400 / 4, 100 / 2) = 50, centre (200, 50).
    // Zoom 2 and pan (10, -5): image (2, 1) lands on (200 + 10, 50 - 5).
    setCamera(w.render(), fittedCamera({ width: 400, height: 100 }, { columns: 4, rows: 2 }, 2, { x: 10, y: -5 }));
    for (const observe of observers) observe();
    await settle();
    expect(w.render().sent("resize")).toEqual([
      expect.objectContaining({ kind: "resize", width: 400, height: 100, dpr: 1 }),
    ]);
    const centre = w.view.imageToCanvas(2, 1);
    expect(centre?.x).toBeCloseTo(210, 4);
    expect(centre?.y).toBeCloseTo(45, 4);
    w.view.resize();
    for (const observe of observers) observe();
    await settle();
    expect(w.render().sent("resize")).toHaveLength(1);
    expect(w.host.named("viewport.resized")).toHaveLength(1);
  });

  it("AC12: a ratio change with the box unchanged posts one resize at the new ratio", async () => {
    const w = await world();
    vi.stubGlobal("devicePixelRatio", 2);
    expect(ratioListeners).toHaveLength(1);
    for (const listener of [...ratioListeners]) listener();
    await settle();
    expect(w.render().sent("resize")).toEqual([
      expect.objectContaining({ width: 200, height: 100, dpr: 2 }),
    ]);
    // The query is re-armed for the new ratio, once.
    expect(ratioListeners).toHaveLength(1);
    expect(w.host.named("viewport.resized")).toHaveLength(1);
  });

  it("AC12: a window resize at a new ratio posts one resize, and none when nothing moved", async () => {
    const resizes = new Set<() => void>();
    vi.stubGlobal("addEventListener", (type: string, listener: () => void) => {
      if (type === "resize") resizes.add(listener);
    });
    vi.stubGlobal("removeEventListener", (type: string, listener: () => void) => {
      if (type === "resize") resizes.delete(listener);
    });
    const w = await world();
    expect(resizes.size).toBe(1);
    for (const listener of resizes) listener();
    await settle();
    expect(w.render().sent("resize")).toHaveLength(0);
    vi.stubGlobal("devicePixelRatio", 2);
    for (const listener of resizes) listener();
    await settle();
    expect(w.render().sent("resize")).toEqual([expect.objectContaining({ dpr: 2 })]);
    w.view.destroy();
    expect(resizes.size).toBe(0);
  });
});

describe("AC1 and AC2, mount and destroy", () => {
  it("appends one canvas, refuses a second view, removes the canvas inside destroy", async () => {
    const w = await world();
    expect(w.host.children).toHaveLength(1);
    expect(w.view.drawing).toBe("available");
    expect(w.view.route).toBe("cpu");
    expect(() => createStackView(w.host as unknown as HTMLElement, { pool: w.pool })).toThrow(
      expect.objectContaining({ code: "InvalidOptions" }),
    );
    w.view.destroy();
    expect(w.host.children).toHaveLength(0);
    expect(w.render().terminated).toBe(true);
    expect(w.host.named("viewport.unmounted")).toHaveLength(1);
    w.view.destroy();
    expect(w.host.named("viewport.unmounted")).toHaveLength(1);
    expect(() => w.view.setDisplay(DISPLAY)).toThrow(expect.objectContaining({ code: "InvalidOptions" }));
    await expect(w.view.show(0)).resolves.toEqual({ status: "refused", index: 0, code: "destroyed" });
  });

  it("without OffscreenCanvas appends nothing, starts nothing and refuses every show by name", async () => {
    vi.stubGlobal("OffscreenCanvas", undefined);
    const w = await world();
    expect(w.host.children).toHaveLength(0);
    expect(renders).toHaveLength(0);
    expect(w.view.drawing).toBe("unavailable");
    await expect(w.view.show(1)).resolves.toEqual({ status: "refused", index: 1, code: "no-offscreen-canvas" });
  });

  it("refuses an unknown option and a bad budget before anything is appended", () => {
    const { pool } = openPool();
    const host = new FakeHost();
    expect(() => createStackView(host as unknown as HTMLElement, { pool, extra: 1 } as never)).toThrow(
      expect.objectContaining({ code: "UnknownOption" }),
    );
    expect(() => createStackView(host as unknown as HTMLElement, { pool, frameBudgetBytes: -1 })).toThrow(
      expect.objectContaining({ code: "InvalidValue" }),
    );
    expect(host.children).toHaveLength(0);
  });
});

describe("AC3, AC4 and AC18, show", () => {
  it("a kept index in the current epoch fetches nothing and resolves resident, a new stack fetches again", async () => {
    const w = await world();
    expect(w.view.rows).toBeNull();
    expect(w.view.columns).toBeNull();
    const first = w.view.show(0);
    await settle();
    answer(w, fetches(w.decode)[0] as Message);
    expect(await first).toEqual(expect.objectContaining({ status: "shown", index: 0, resident: false }));
    expect(w.view.columns).toBe(4);
    expect(w.view.rows).toBe(2);
    const second = w.view.show(1);
    await settle();
    answer(w, fetches(w.decode)[1] as Message);
    await second;
    expect(fetches(w.decode)).toHaveLength(2);
    expect(await w.view.show(0)).toEqual(expect.objectContaining({ status: "shown", index: 0, resident: true }));
    expect(fetches(w.decode)).toHaveLength(2);
    expect(w.render().sent("show")).toHaveLength(1);
    w.view.setStack(ENTRIES);
    const again = w.view.show(0);
    await settle();
    expect(fetches(w.decode)).toHaveLength(3);
    answer(w, fetches(w.decode)[2] as Message);
    expect((await again).status).toBe("shown");
  });

  it("an already shown index resolves resident with nothing posted", async () => {
    const w = await world();
    const first = w.view.show(2);
    await settle();
    answer(w, fetches(w.decode)[0] as Message);
    await first;
    const before = w.render().messages.length;
    expect(await w.view.show(2)).toEqual(expect.objectContaining({ status: "shown", resident: true }));
    expect(w.render().messages.length).toBe(before);
  });

  it("two shows in flight: the first resolves superseded and its late frame is not the view's", async () => {
    const w = await world();
    const older = w.view.show(0);
    const newer = w.view.show(1);
    await settle();
    expect(await older).toEqual({ status: "superseded", index: 0 });
    const posted = fetches(w.decode);
    const late = posted.find((fetch) => fetch.index === 0);
    const wanted = posted.find((fetch) => fetch.index === 1);
    // The render worker refuses the older request's frame as stale.
    if (late !== undefined) w.render().emit({ kind: "presented", id: late.id, ok: false, index: 0, code: "stale" });
    answer(w, wanted as Message);
    expect(await newer).toEqual(expect.objectContaining({ status: "shown", index: 1 }));
    expect(w.view.index).toBe(1);
  });

  it("uses the idle decoder of the displayed frame on a single step to a new URL", async () => {
    const w = await world();
    for (const index of [0, 1]) {
      const shown = w.view.show(index);
      await settle();
      const posted = fetches(w.decode);
      answer(w, posted[index] as Message);
      expect((await shown).status).toBe("shown");
    }
    expect(w.decode.map((worker) => worker.sent("fetch").length).sort()).toEqual([0, 2]);
    w.view.prefetch([2, 3]);
    await settle();
    expect(w.decode.map((worker) => worker.sent("fetch").length).sort()).toEqual([1, 3]);
  });

  it("routes every frame of one URL to the worker it last sent that URL to", async () => {
    const w = await world();
    const entries = [0, 1, 2].map((frame) => ({ url: "http://ocelli.test/multi.dcm", frame }));
    w.view.setStack(entries);
    await settle();
    for (const index of [0, 1, 2]) {
      const shown = w.view.show(index);
      await settle();
      const posted = fetches(w.decode);
      answer(w, posted[posted.length - 1] as Message);
      await shown;
    }
    const counts = w.decode.map((worker) => worker.sent("fetch").length);
    expect(counts.sort()).toEqual([0, 3]);
  });
});

describe("AC5, AC14 and AC15, display coalescing by value", () => {
  it("three setDisplay calls in one animation frame post one batch with the last value", async () => {
    const w = await world();
    w.view.setDisplay({ ...DISPLAY, zoom: 2 });
    w.view.setDisplay({ ...DISPLAY, zoom: 3 });
    w.view.setDisplay({ ...DISPLAY, zoom: 4, invert: true, pan: { x: 10, y: -5 } });
    animationFrame();
    await settle();
    const sent = w.render().sent("display");
    expect(sent).toHaveLength(1);
    expect(displayed(sent[0] as Message)).toEqual({ invert: true, zoom: 4, pan: [10, -5] });
    w.view.setDisplay({ ...DISPLAY, zoom: 4, invert: true, pan: { x: 10, y: -5 } });
    animationFrame();
    await settle();
    expect(w.render().sent("display")).toHaveLength(1);
  });

  it("two views on one shared display: A's window posts to A only, D stays untouched", async () => {
    const shared = openPool();
    const a = await world(shared);
    const b = await world(shared);
    const d = deepFreeze({ window: { center: 40, width: 400 }, invert: false, zoom: 1, pan: { x: 0, y: 0 } });
    a.view.setDisplay(d);
    b.view.setDisplay(d);
    animationFrame();
    await settle();
    const bBefore = b.render().messages.length;
    a.view.setDisplay({ ...d, window: { center: 10, width: 20 } });
    animationFrame();
    await settle();
    expect(a.render().sent("display").at(-1)?.window).toEqual({ center: 10, width: 20, fn: null });
    expect(b.render().messages.length).toBe(bBefore);
  });

  it("a display mutated in place and passed again applies its new values", async () => {
    const w = await world();
    const d = { window: null, invert: false, zoom: 2, pan: { x: 0, y: 0 } };
    w.view.setDisplay(d);
    animationFrame();
    await settle();
    d.zoom = 3;
    w.view.setDisplay(d);
    animationFrame();
    await settle();
    const sent = w.render().sent("display");
    expect(sent.map((message) => displayed(message).zoom)).toEqual([2, 3]);
  });

  it("a show posts the pending display first, so the frame commits under it", async () => {
    const w = await world();
    const first = w.view.show(0);
    await settle();
    answer(w, fetches(w.decode)[0] as Message);
    await first;
    const second = w.view.show(1);
    await settle();
    answer(w, fetches(w.decode)[1] as Message);
    await second;
    w.view.useFileVoiLut(false);
    const resident = w.view.show(0);
    await settle();
    const kinds = w.render().messages.map((message) => message.kind);
    expect(kinds.lastIndexOf("display")).toBeGreaterThan(-1);
    expect(kinds.lastIndexOf("display")).toBeLessThan(kinds.lastIndexOf("show"));
    expect(w.render().sent("display").at(-1)?.fileLut).toBe(false);
    expect((await resident).status).toBe("shown");
    // The animation frame finds nothing left to post.
    animationFrame();
    await settle();
    expect(w.render().sent("display")).toHaveLength(1);
  });

  it("a refused display posts nothing and an identical retry after a refusal posts again", async () => {
    const w = await world();
    expect(() => w.view.setDisplay({ ...DISPLAY, zoom: Number.NaN })).toThrow(OcelliError);
    expect(() => w.view.setDisplay({ ...DISPLAY, zoom: 0 })).toThrow(expect.objectContaining({ code: "InvalidValue" }));
    expect(() => w.view.setDisplay({ ...DISPLAY, extra: 1 } as never)).toThrow(
      expect.objectContaining({ code: "UnknownOption" }),
    );
    animationFrame();
    await settle();
    expect(w.render().sent("display")).toHaveLength(0);
  });
});

describe("AC17, one view's fit, resize, clear and destroy reach nothing of another's", () => {
  it("posts nothing to B and releases only A's port", async () => {
    const shared = openPool();
    const a = await world(shared);
    const b = await world(shared);
    const bBefore = b.render().messages.length;
    a.view.setDisplay({ ...DISPLAY, zoom: 2 });
    animationFrame();
    await settle();
    a.view.fit();
    animationFrame();
    canvasOf(a.host).box = { width: 300, height: 100 };
    a.view.resize();
    const cleared = a.view.clear();
    await settle();
    const releases = shared.decode.flatMap((worker) => worker.sent("release"));
    expect(releases).toHaveLength(2);
    const aPort = a.render().sent("connect")[0]?.portId;
    expect(releases.every((release) => release.portId === aPort)).toBe(true);
    for (const worker of shared.decode) {
      for (const release of worker.sent("release")) worker.emit({ kind: "released", id: release.id, released: true });
    }
    await cleared;
    expect(a.render().sent("display").map((message) => displayed(message).zoom)).toEqual([2, 1]);
    a.view.destroy();
    expect(b.render().messages.length).toBe(bBefore);
    expect(b.render().terminated).toBe(false);
    expect(b.view.drawing).toBe("available");
  });
});

describe("F-325 S2, the first show warms the stock decode pool once", () => {
  // The stock factory is the only one that warms. The pool starts both slots
  // for an explicit count, and slot 0's instance is warmed on the first show
  // and never again, so a later show posts no second warm.
  function stockPool(): { pool: StackDecodePool; decode: FakeWorker[] } {
    const decode: FakeWorker[] = [];
    vi.stubGlobal("Worker", function () {
      const worker = new FakeWorker();
      decode.push(worker);
      return worker;
    });
    const pool = openStackDecodePool(
      {},
      {
        modules: { render: "http://ocelli.test/render.js", decode: "http://ocelli.test/decode.js" },
        decodeWorkers: 2,
      },
    );
    return { pool, decode };
  }

  it("posts warm once to slot 0 on the first show, and nothing on a second show", async () => {
    const shared = stockPool();
    const w = await world(shared);
    expect(shared.decode.flatMap((worker) => worker.sent("warm"))).toHaveLength(0);
    void w.view.show(0);
    await settle();
    expect(shared.decode.flatMap((worker) => worker.sent("warm"))).toHaveLength(1);
    expect(shared.decode[0]?.sent("warm")).toHaveLength(1);
    expect(shared.decode[1]?.sent("warm")).toHaveLength(0);
    void w.view.show(1);
    await settle();
    expect(shared.decode.flatMap((worker) => worker.sent("warm"))).toHaveLength(1);
  });
});

describe("AC21, events", () => {
  it("one drained batch dispatches one frame.presented per presented event on the host", async () => {
    const w = await world();
    const ring = new ArrayBuffer(EVENT_HEADER_BYTES + 2 * EVENT_STRIDE);
    const view = new DataView(ring);
    view.setUint32(EVENT_RING_PENDING_OFFSET, 2, true);
    for (const slot of [0, 1]) {
      const at = EVENT_HEADER_BYTES + slot * EVENT_STRIDE;
      view.setUint32(at + EVENT_KIND_OFFSET, RING_EVENT_KIND.presented, true);
      view.setUint32(at + EVENT_VIEWPORT_OFFSET, 1, true);
      view.setBigUint64(at + EVENT_SEQ_OFFSET, BigInt(slot + 1), true);
      view.setUint32(at + EVENT_PAYLOAD_OFFSET, slot + 1, true);
    }
    w.render().emit({ kind: "events", buffer: ring });
    expect(w.host.named("frame.presented")).toHaveLength(2);
  });
});

describe("AC22, a render worker trap", () => {
  it("replaces the canvas and the worker, replays stack and display, and draws the index", async () => {
    const w = await world();
    w.view.setDisplay({ ...DISPLAY, zoom: 2 });
    animationFrame();
    await settle();
    const first = w.render();
    const firstCanvas = canvasOf(w.host);
    const shown = w.view.show(5);
    await settle();
    first.emit({ kind: "trap", code: 1 });
    await settle();
    const second = w.render();
    expect(second).not.toBe(first);
    expect(first.terminated).toBe(true);
    expect(firstCanvas.parent).toBeNull();
    expect(w.host.children).toHaveLength(1);
    expect(second.sent("bind")).toHaveLength(1);
    expect(second.sent("stack")).toHaveLength(1);
    expect(second.sent("display").map((message) => displayed(message).zoom)).toEqual([2]);
    const posted = fetches(w.decode);
    answer(w, posted[posted.length - 1] as Message);
    expect(await shown).toEqual(expect.objectContaining({ status: "shown", index: 5 }));
  });

  it("fitScale reads the fresh worker's seq 0 at zoom 1 after a trap with the default display", async () => {
    const w = await world();
    void w.view.show(0);
    await settle();
    answer(w, fetches(w.decode)[0] as Message);
    await settle();
    setCamera(w.render(), fittedCamera({ width: 200, height: 100 }, { columns: 4, rows: 2 }, 2, { x: 0, y: 0 }));
    w.view.setDisplay({ ...DISPLAY, zoom: 2 });
    animationFrame();
    await settle();
    setCamera(w.render(), FIT_200_100);
    w.view.setDisplay(DISPLAY);
    animationFrame();
    await settle();
    expect(w.view.fitScale()).toBeCloseTo(50, 4);
    const shown = w.view.show(5);
    await settle();
    w.render().emit({ kind: "trap", code: 1 });
    await settle();
    // The caller's display is the initial one, so nothing is replayed and
    // the new worker's readback carries seq 0.
    expect(w.render().sent("display")).toHaveLength(0);
    const posted = fetches(w.decode);
    answer(w, posted[posted.length - 1] as Message);
    expect(await shown).toEqual(expect.objectContaining({ status: "shown", index: 5 }));
    expect(w.view.fitScale()).toBeCloseTo(50, 4);
  });

  it("a second trap in the same show resolves refused trap", async () => {
    const w = await world();
    const shown = w.view.show(5);
    await settle();
    w.render().emit({ kind: "trap", code: 1 });
    await settle();
    w.render().emit({ kind: "trap", code: 1 });
    expect(await shown).toEqual({ status: "refused", index: 5, code: "trap" });
  });
});

describe("AC28 and AC29, prefetch", () => {
  it("caches without display, then shows a prefetched index resident, and posts nothing twice", async () => {
    const w = await world();
    const shown = w.view.show(3);
    await settle();
    answer(w, fetches(w.decode)[0] as Message);
    await shown;
    const readback = w.view.imageToCanvas(4, 2);
    w.view.prefetch([4, 5, 6, 7]);
    await settle();
    // Two decode workers, so two prefetches go now and two queue.
    let posted = fetches(w.decode).filter((fetch) => fetch.prefetch === true);
    expect(posted).toHaveLength(2);
    expect(w.render().sent("request")).toHaveLength(1);
    for (const fetch of posted) answer(w, fetch);
    await settle();
    posted = fetches(w.decode).filter((fetch) => fetch.prefetch === true);
    expect(posted.map((fetch) => fetch.index)).toEqual([4, 5, 6, 7]);
    for (const fetch of posted.slice(2)) answer(w, fetch);
    await settle();
    expect(w.view.index).toBe(3);
    expect(w.view.imageToCanvas(4, 2)).toEqual(readback);
    expect(w.host.named("frame.presented")).toHaveLength(0);
    const before = fetches(w.decode).length;
    expect(await w.view.show(5)).toEqual(expect.objectContaining({ status: "shown", index: 5, resident: true }));
    w.view.prefetch([4]);
    await settle();
    expect(fetches(w.decode)).toHaveLength(before);
    expect(() => w.view.prefetch([1.5])).toThrow(expect.objectContaining({ code: "InvalidValue" }));
    expect(() => w.view.prefetch([8])).toThrow(expect.objectContaining({ code: "InvalidValue" }));
    expect(fetches(w.decode)).toHaveLength(before);
  });

  it("prefetches nothing under a zero frame budget", async () => {
    const w = await world(undefined, 0);
    w.view.prefetch([4, 5]);
    await settle();
    expect(fetches(w.decode).filter((fetch) => fetch.prefetch === true)).toHaveLength(0);
  });

  it("does not prefetch again an index the cache refused to keep", async () => {
    const w = await world();
    w.view.prefetch([4]);
    await settle();
    const first = fetches(w.decode)[0] as Message;
    w.render().emit({ kind: "cached", id: first.id, ok: false, index: 4, epoch: first.epoch, code: "cache" });
    const worker = w.decode.find((candidate) => candidate.messages.includes(first));
    worker?.emit({
      kind: "fetched",
      id: first.id,
      portId: first.portId,
      generation: first.generation,
      ok: true,
      facts: new ArrayBuffer(76),
      frames: 1,
      modality: "OT",
    });
    await settle();
    w.view.prefetch([4]);
    await settle();
    expect(fetches(w.decode).filter((fetch) => fetch.index === 4)).toHaveLength(1);
    const shown = w.view.show(4);
    await settle();
    const demands = fetches(w.decode).filter((fetch) => fetch.index === 4 && fetch.prefetch !== true);
    expect(demands).toHaveLength(1);
    answer(w, demands[0] as Message);
    expect(await shown).toMatchObject({ status: "shown", index: 4 });
    // A new stack is a new epoch, whose cache may keep the frame.
    w.view.setStack(ENTRIES);
    await settle();
    const before = fetches(w.decode).filter((fetch) => fetch.index === 4 && fetch.prefetch === true).length;
    w.view.prefetch([4]);
    await settle();
    expect(fetches(w.decode).filter((fetch) => fetch.index === 4 && fetch.prefetch === true)).toHaveLength(before + 1);
  });

  it("prefetches again an index refused for another reason or by an older epoch", async () => {
    const w = await world();
    const refuse = (index: number, code: string, epochShift: number): void => {
      const fetch = fetches(w.decode).filter((each) => each.index === index).at(-1) as Message;
      w.render().emit({
        kind: "cached",
        id: fetch.id,
        ok: false,
        index,
        epoch: (fetch.epoch as number) + epochShift,
        code,
      });
      const worker = w.decode.find((candidate) => candidate.messages.includes(fetch));
      worker?.emit({
        kind: "fetched",
        id: fetch.id,
        portId: fetch.portId,
        generation: fetch.generation,
        ok: true,
        facts: new ArrayBuffer(76),
        frames: 1,
        modality: "OT",
      });
    };
    // A refusal that is not the cache's is transient, so the index stays
    // prefetchable.
    w.view.prefetch([4]);
    await settle();
    refuse(4, "decode", 0);
    await settle();
    w.view.prefetch([4]);
    await settle();
    expect(fetches(w.decode).filter((fetch) => fetch.index === 4)).toHaveLength(2);
    // A cache refusal naming another epoch says nothing about this one.
    w.view.prefetch([5]);
    await settle();
    refuse(5, "cache", 1);
    await settle();
    w.view.prefetch([5]);
    await settle();
    expect(fetches(w.decode).filter((fetch) => fetch.index === 5)).toHaveLength(2);
  });

  it("shows a queued prefetch index once, so a freed decoder does not decode it again", async () => {
    const w = await world();
    // Two decode workers: 4 and 5 go now and 6 waits in the queue.
    w.view.prefetch([4, 5, 6]);
    await settle();
    expect(fetches(w.decode).map((fetch) => fetch.index)).toEqual([4, 5]);
    const shown = w.view.show(6);
    await settle();
    for (const fetch of fetches(w.decode).filter((each) => each.index !== 6)) answer(w, fetch);
    await settle();
    const sixes = fetches(w.decode).filter((fetch) => fetch.index === 6);
    expect(sixes).toHaveLength(1);
    answer(w, sixes[0] as Message);
    await shown;
    await settle();
    expect(fetches(w.decode).filter((fetch) => fetch.index === 6)).toHaveLength(1);
  });

  it("does not prefetch the index a pending show is already fetching", async () => {
    const w = await world();
    const shown = w.view.show(2);
    w.view.prefetch([2]);
    await settle();
    const twos = fetches(w.decode).filter((fetch) => fetch.index === 2);
    expect(twos).toHaveLength(1);
    answer(w, twos[0] as Message);
    await shown;
    await settle();
    expect(fetches(w.decode).filter((fetch) => fetch.index === 2)).toHaveLength(1);
  });

  it("joins the requested prefetch while it is decoding, then shows the cached frame", async () => {
    const w = await world();
    w.view.prefetch([4]);
    await settle();
    const first = fetches(w.decode)[0] as Message;
    const shown = w.view.show(4);
    await settle();
    expect(fetches(w.decode)).toHaveLength(1);
    answer(w, first);
    expect(await shown).toMatchObject({ status: "shown", index: 4, resident: true });
    expect(fetches(w.decode)).toHaveLength(1);
  });

  it("supersedes the old demand on the worker before waiting for prefetch", async () => {
    const w = await world();
    w.view.prefetch([4]);
    await settle();
    const old = w.view.show(2);
    await settle();
    const next = w.view.show(4);
    await settle();
    expect(await old).toEqual({ status: "superseded", index: 2 });
    const posted = fetches(w.decode);
    expect(posted.map((fetch) => fetch.index)).toEqual([4, 2]);
    expect(w.render().messages.at(-1)?.kind).toBe("supersede");
    expect(w.view.pixelMap()).toBeNull();
    answer(w, posted[0] as Message);
    expect(await next).toMatchObject({ status: "shown", index: 4, resident: true });
  });

  it("a superseded join cannot select a frame after the stack changes", async () => {
    const w = await world();
    w.view.prefetch([4]);
    await settle();
    const old = fetches(w.decode)[0] as Message;
    const pending = w.view.show(4);
    await settle();
    w.view.setStack(ENTRIES);
    expect(await pending).toEqual({ status: "superseded", index: 4 });
    const next = w.view.show(4);
    await settle();
    answer(w, old);
    await settle();
    expect(w.render().sent("show")).toHaveLength(0);
    const fresh = fetches(w.decode)[1] as Message;
    expect(fresh.epoch).not.toBe(old.epoch);
    answer(w, fresh);
    expect(await next).toMatchObject({ status: "shown", index: 4, resident: false });
  });

  it("retries an aborted prefetch for a waiting show", async () => {
    const w = await world();
    w.view.prefetch([4]);
    await settle();
    const first = fetches(w.decode)[0] as Message;
    const shown = w.view.show(4);
    await settle();
    const worker = w.decode.find((candidate) => candidate.messages.includes(first)) as FakeWorker;
    worker.emit({ kind: "fetched", id: first.id, portId: first.portId, generation: first.generation,
      ok: false, refusal: { code: "aborted" } });
    await settle();
    const retry = fetches(w.decode)[1] as Message;
    expect(retry.prefetch).toBeUndefined();
    answer(w, retry);
    expect(await shown).toMatchObject({ status: "shown", index: 4, resident: false });
  });

  it("a prefetch whose fetched reply beats its cached reply is not fetched again", async () => {
    const w = await world();
    w.view.prefetch([4]);
    await settle();
    const first = fetches(w.decode).filter((fetch) => fetch.prefetch === true);
    expect(first).toHaveLength(1);
    const fetch = first[0] as Message;
    const worker = w.decode.find((candidate) => candidate.messages.includes(fetch));
    if (worker === undefined) throw new Error("the fetch was not posted");
    // The decode worker answers first. The render worker's cached reply
    // crosses a different channel and has not arrived.
    worker.emit({
      kind: "fetched",
      id: fetch.id,
      portId: fetch.portId,
      generation: fetch.generation,
      ok: true,
      facts: new ArrayBuffer(76),
      frames: 1,
      modality: "OT",
    });
    await settle();
    w.view.prefetch([4]);
    await settle();
    expect(fetches(w.decode).filter((posted) => posted.index === 4)).toHaveLength(1);
    w.render().emit({ kind: "cached", id: fetch.id, ok: true, index: 4, epoch: fetch.epoch, facts: facts() });
    await settle();
    w.view.prefetch([4]);
    await settle();
    expect(fetches(w.decode).filter((posted) => posted.index === 4)).toHaveLength(1);
  });

  describe("a closed pool, a render worker that cannot start, and a replaced stack", () => {
    // The test runs under Node, whose process this config does not type.
    const node = (globalThis as unknown as {
      process: {
        on(name: "unhandledRejection", listener: (reason: unknown) => void): void;
        off(name: "unhandledRejection", listener: (reason: unknown) => void): void;
      };
    }).process;
    const rejections: unknown[] = [];
    const onRejection = (reason: unknown): void => {
      rejections.push(reason);
    };
    beforeEach(() => {
      rejections.length = 0;
      node.on("unhandledRejection", onRejection);
    });
    afterEach(() => {
      node.off("unhandledRejection", onRejection);
    });

    it("leaks no rejection, and destroy afterwards dispatches nothing", async () => {
      const w = await world();
      w.view.prefetch([1, 2, 3, 4]);
      await settle();
      w.pool.close();
      await settle();
      expect(rejections.map((reason) => (reason as Error).message)).toEqual([]);
      w.view.destroy();
      await settle();
      expect(w.host.named("error")).toEqual([]);
      expect(rejections).toEqual([]);
    });

    it("clear on a view whose pool closed resolves", async () => {
      const w = await world();
      void w.view.show(0);
      await settle();
      answer(w, fetches(w.decode)[0] as Message);
      await settle();
      w.pool.close();
      let outcome = "pending";
      await w.view.clear().then(
        () => (outcome = "resolved"),
        (error: unknown) => (outcome = `rejected ${(error as Error).message}`),
      );
      expect(outcome).toBe("resolved");
      expect(w.render().sent("clear")).toHaveLength(1);
      await settle();
      expect(rejections).toEqual([]);
    });

    it("a renderWorker builder that throws leaves no canvas, reads unavailable and refuses by name", async () => {
      const { pool } = openPool();
      const host = new FakeHost();
      const view = createStackView(host as unknown as HTMLElement, {
        pool,
        renderWorker: () => {
          throw new Error("SecurityError: worker-src");
        },
      });
      await settle();
      expect(host.children).toHaveLength(0);
      expect(view.drawing).toBe("unavailable");
      view.setStack(ENTRIES);
      expect(await view.show(0)).toEqual({ status: "refused", index: 0, code: "render-worker-unavailable" });
      view.destroy();
      expect(rejections).toEqual([]);
    });

    it("a view made on a closed pool leaves no canvas and refuses by name", async () => {
      const { pool } = openPool();
      pool.close();
      const host = new FakeHost();
      const view = createStackView(host as unknown as HTMLElement, {
        pool,
        renderWorker: () => fakeRender() as unknown as Worker,
      });
      await settle();
      expect(host.children).toHaveLength(0);
      expect(view.drawing).toBe("unavailable");
      view.setStack(ENTRIES);
      expect(await view.show(0)).toEqual({ status: "refused", index: 0, code: "render-worker-unavailable" });
      expect(rejections).toEqual([]);
    });

    it("a trap after the pool closed: the failed recovery leaves no canvas and refuses by name", async () => {
      const w = await world();
      void w.view.show(0);
      await settle();
      answer(w, fetches(w.decode)[0] as Message);
      await settle();
      w.pool.close();
      w.render().emit({ kind: "trap", code: 1 });
      expect(await w.view.show(1)).toEqual({ status: "refused", index: 1, code: "render-worker-unavailable" });
      expect(w.host.children).toHaveLength(0);
      expect(w.view.drawing).toBe("unavailable");
      expect(await w.view.show(2)).toEqual({ status: "refused", index: 2, code: "render-worker-unavailable" });
      await settle();
      expect(rejections).toEqual([]);
    });

    it("the pool closes and the render worker traps with a show in flight, and nothing is left behind", async () => {
      const w = await world();
      const shown = w.view.show(2);
      await settle();
      w.pool.close();
      w.render().emit({ kind: "trap", code: 1 });
      await settle();
      expect((await shown).status).toBe("refused");
      expect(w.host.children).toHaveLength(0);
      expect(w.view.drawing).toBe("unavailable");
      expect(rejections).toEqual([]);
    });

    it("an index the old stack is still prefetching is prefetched again for the new stack", async () => {
      const w = await world();
      w.view.prefetch([1]);
      await settle();
      const old = fetches(w.decode)[0] as Message;
      w.view.setStack(ENTRIES.map((entry) => ({ url: entry.url.replace(".dcm", "b.dcm"), frame: 0 })));
      await settle();
      w.view.prefetch([1]);
      await settle();
      const worker = w.decode.find((candidate) => candidate.messages.includes(old)) as FakeWorker;
      worker.emit({ kind: "fetched", id: old.id, portId: old.portId, generation: old.generation, ok: false, refusal: { code: "stale" } });
      await settle();
      const ones = fetches(w.decode).filter((fetch) => fetch.index === 1);
      expect(ones).toHaveLength(2);
      expect(ones[1]?.url).toBe("http://ocelli.test/1b.dcm");
    });

    it("the same after clear, with the old prefetch answered", async () => {
      const w = await world();
      w.view.prefetch([1]);
      await settle();
      const old = fetches(w.decode)[0] as Message;
      const cleared = w.view.clear();
      await settle();
      for (const worker of w.decode) {
        for (const release of worker.sent("release")) worker.emit({ kind: "released", id: release.id, released: true });
      }
      await cleared;
      w.view.prefetch([1]);
      await settle();
      answer(w, old);
      await settle();
      expect(fetches(w.decode).filter((fetch) => fetch.index === 1)).toHaveLength(2);
    });

    it("a clear posted to a trapped worker resolves when a show replaces that worker", async () => {
      const w = await world();
      void w.view.show(0);
      await settle();
      answer(w, fetches(w.decode)[0] as Message);
      await settle();
      const first = w.render();
      // A trap with no show in flight. The poisoned worker then answers
      // every message with trap, in a later task.
      first.emit({ kind: "trap", code: 1 });
      first.responder = () => {
        setTimeout(() => first.emit({ kind: "trap", code: 1 }), 0);
      };
      let state = "pending";
      void w.view.clear().then(
        () => (state = "resolved"),
        () => (state = "rejected"),
      );
      for (let turn = 0; turn < 5; turn += 1) await Promise.resolve();
      expect(first.sent("clear")).toHaveLength(1);
      const shown = w.view.show(1);
      await settle();
      for (const worker of w.decode) {
        for (const release of worker.sent("release")) worker.emit({ kind: "released", id: release.id, released: true });
      }
      await settle();
      const posted = fetches(w.decode);
      answer(w, posted[posted.length - 1] as Message);
      expect((await shown).status).toBe("shown");
      await settle();
      expect(first.terminated).toBe(true);
      expect(state).toBe("resolved");
      expect(rejections).toEqual([]);
    });

    it("a clear queued behind a replacement's refused bind resolves", async () => {
      const { pool, decode } = openPool();
      const host = new FakeHost();
      const all: FakeWorker[] = [];
      const view = createStackView(host as unknown as HTMLElement, {
        pool,
        renderWorker: () => {
          const render = fakeRender();
          // The replacement answers nothing by itself, so its bind is held.
          if (all.length >= 1) render.responder = null;
          all.push(render);
          return render as unknown as Worker;
        },
      });
      view.setStack(ENTRIES);
      await settle();
      (all[0] as FakeWorker).emit({ kind: "trap", code: 1 });
      await settle();
      let state = "pending";
      void view.clear().then(
        () => (state = "resolved"),
        () => (state = "rejected"),
      );
      view.setStack(ENTRIES);
      const shown = view.show(0);
      await settle();
      const second = all[1] as FakeWorker;
      expect(second.sent("clear")).toHaveLength(1);
      for (const worker of decode) {
        for (const release of worker.sent("release")) worker.emit({ kind: "released", id: release.id, released: true });
      }
      second.emit({ kind: "ready", id: (second.sent("bind")[0] as Message).id, ok: false });
      await settle();
      expect(await shown).toEqual({ status: "refused", index: 0, code: "render-worker-unavailable" });
      expect(second.terminated).toBe(true);
      expect(state).toBe("resolved");
      expect(rejections).toEqual([]);
    });

    it("a refused bind removes the canvas, terminates the worker and refuses by name", async () => {
      const { pool } = openPool();
      const host = new FakeHost();
      let render: FakeWorker | null = null;
      const view = createStackView(host as unknown as HTMLElement, {
        pool,
        renderWorker: () => {
          const made = fakeRender();
          made.responder = (message) => {
            if (message.kind === "bind") made.emit({ kind: "ready", id: message.id, ok: false, code: "refused" });
          };
          render = made;
          return made as unknown as Worker;
        },
      });
      await settle();
      expect(host.children).toHaveLength(0);
      expect(view.drawing).toBe("unavailable");
      expect((render as unknown as FakeWorker).terminated).toBe(true);
      view.setStack(ENTRIES);
      expect(await view.show(0)).toEqual({ status: "refused", index: 0, code: "render-worker-unavailable" });
      expect(rejections).toEqual([]);
    });

    it("a destroy between an accepted bind and its continuation builds no ResizeObserver", async () => {
      const { pool } = openPool();
      const host = new FakeHost();
      let render: FakeWorker | null = null;
      const view = createStackView(host as unknown as HTMLElement, {
        pool,
        renderWorker: () => {
          const made = fakeRender();
          made.responder = null;
          render = made;
          return made as unknown as Worker;
        },
      });
      await settle();
      const made = render as unknown as FakeWorker;
      const before = observers.length;
      made.emit({ kind: "ready", id: (made.sent("bind")[0] as Message).id, ok: true });
      view.destroy();
      await settle();
      expect(observers.length).toBe(before);
      expect(rejections).toEqual([]);
    });

    function holdStacks(render: FakeWorker): { held: Message[]; hold: (on: boolean) => void } {
      const held: Message[] = [];
      let holding = false;
      const base = render.responder;
      render.responder = (message) => {
        if (message.kind === "stack" && holding) held.push(message);
        else base?.(message);
      };
      return { held, hold: (on) => (holding = on) };
    }

    it("a stack reply that lands after clear dropped its stack sets no epoch", async () => {
      const w = await world();
      w.view.setStack(ENTRIES);
      await settle();
      const render = w.render();
      const stacks = holdStacks(render);
      w.view.prefetch([1]);
      await settle();
      const first = fetches(w.decode).find((fetch) => fetch.index === 1) as Message;
      stacks.hold(true);
      w.view.setStack(ENTRIES);
      void w.view.clear();
      await settle();
      for (const worker of w.decode) {
        for (const release of worker.sent("release")) worker.emit({ kind: "released", id: release.id, released: true });
      }
      // The stack setStack posted answers after clear dropped it.
      for (const message of stacks.held.splice(0)) render.emit({ kind: "stack", id: message.id, ok: true, epoch: 90 });
      w.view.prefetch([3]);
      await settle();
      // An unrelated fetch settles, which pumps the queue.
      const worker = w.decode.find((candidate) => candidate.messages.includes(first)) as FakeWorker;
      worker.emit({ kind: "fetched", id: first.id, portId: first.portId, generation: first.generation, ok: true, facts: new ArrayBuffer(76), frames: 1, modality: "OT" });
      await settle();
      for (const message of stacks.held.splice(0)) render.emit({ kind: "stack", id: message.id, ok: true, epoch: 91 });
      await settle();
      expect(fetches(w.decode).filter((fetch) => fetch.index === 3).map((fetch) => fetch.epoch)).toEqual([91]);
    });

    it("two setStack calls in one task: the first stack's reply sets no epoch", async () => {
      const w = await world();
      w.view.setStack(ENTRIES);
      await settle();
      const render = w.render();
      const stacks = holdStacks(render);
      w.view.prefetch([1]);
      await settle();
      const first = fetches(w.decode).find((fetch) => fetch.index === 1) as Message;
      stacks.hold(true);
      w.view.setStack(ENTRIES);
      w.view.setStack(ENTRIES);
      w.view.prefetch([3]);
      await settle();
      const [older, newer] = stacks.held;
      render.emit({ kind: "stack", id: (older as Message).id, ok: true, epoch: 90 });
      await settle();
      const worker = w.decode.find((candidate) => candidate.messages.includes(first)) as FakeWorker;
      worker.emit({ kind: "fetched", id: first.id, portId: first.portId, generation: first.generation, ok: true, facts: new ArrayBuffer(76), frames: 1, modality: "OT" });
      await settle();
      render.emit({ kind: "stack", id: (newer as Message).id, ok: true, epoch: 91 });
      await settle();
      expect(fetches(w.decode).filter((fetch) => fetch.index === 3).map((fetch) => fetch.epoch)).toEqual([91]);
    });

    it("a failed recovery detaches the resize observer, the ratio query and the window resize", async () => {
      const resizes = new Set<() => void>();
      vi.stubGlobal("addEventListener", (type: string, listener: () => void) => {
        if (type === "resize") resizes.add(listener);
      });
      vi.stubGlobal("removeEventListener", (type: string, listener: () => void) => {
        if (type === "resize") resizes.delete(listener);
      });
      let live = 0;
      vi.stubGlobal(
        "ResizeObserver",
        class {
          constructor(readonly callback: () => void) {
            live += 1;
          }
          observe(): void {}
          disconnect(): void {
            live -= 1;
          }
        },
      );
      const w = await world();
      void w.view.show(0);
      await settle();
      answer(w, fetches(w.decode)[0] as Message);
      await settle();
      expect([live, ratioListeners.length, resizes.size]).toEqual([1, 1, 1]);
      w.pool.close();
      w.render().emit({ kind: "trap", code: 1 });
      expect(await w.view.show(1)).toEqual({ status: "refused", index: 1, code: "render-worker-unavailable" });
      await settle();
      expect([live, ratioListeners.length, resizes.size]).toEqual([0, 0, 0]);
      expect(rejections).toEqual([]);
    });

    it("a builder that throws at once still leaves the view unavailable with no watches", async () => {
      const resizes = new Set<() => void>();
      vi.stubGlobal("addEventListener", (type: string, listener: () => void) => {
        if (type === "resize") resizes.add(listener);
      });
      vi.stubGlobal("removeEventListener", (type: string, listener: () => void) => {
        if (type === "resize") resizes.delete(listener);
      });
      const { pool } = openPool();
      const host = new FakeHost();
      const view = createStackView(host as unknown as HTMLElement, {
        pool,
        renderWorker: () => {
          throw new Error("SecurityError: worker-src");
        },
      });
      await settle();
      expect(host.children).toHaveLength(0);
      expect(view.drawing).toBe("unavailable");
      expect([ratioListeners.length, resizes.size]).toEqual([0, 0]);
      expect(rejections).toEqual([]);
    });

    it("a display rejected by a recovery does not undo the replay, so a later show posts it once", async () => {
      const w = await world();
      void w.view.show(0);
      await settle();
      answer(w, fetches(w.decode)[0] as Message);
      await settle();
      const first = w.render();
      const base = first.responder;
      // The first worker holds every display.
      first.responder = (message) => {
        if (message.kind !== "display") base?.(message);
      };
      w.view.setDisplay({ ...DISPLAY, zoom: 2 });
      animationFrame();
      await settle();
      expect(first.sent("display")).toHaveLength(1);
      first.emit({ kind: "trap", code: 1 });
      const shown = w.view.show(1);
      await settle();
      const second = w.render();
      expect(second).not.toBe(first);
      expect(second.sent("display")).toHaveLength(1);
      let posted = fetches(w.decode);
      answer(w, posted[posted.length - 1] as Message);
      await shown;
      const again = w.view.show(2);
      await settle();
      posted = fetches(w.decode);
      answer(w, posted[posted.length - 1] as Message);
      await again;
      expect(second.sent("display")).toHaveLength(1);
    });

    it("a show in flight resolves refused aborted", async () => {
      const w = await world();
      w.view.prefetch([1, 2, 3, 4]);
      await settle();
      const shown = w.view.show(5);
      await settle();
      w.pool.close();
      await settle();
      const result = await shown;
      expect({ result, rejections: rejections.map((reason) => (reason as Error).message) }).toEqual({
        result: { status: "refused", index: 5, code: "aborted" },
        rejections: [],
      });
    });
  });

  it("destroy with a display and a resize in flight dispatches no error event", async () => {
    const w = await world();
    void w.view.show(0);
    await settle();
    answer(w, fetches(w.decode)[0] as Message);
    await settle();
    const render = w.render();
    const answers = render.responder;
    // This render worker holds every display and resize.
    render.responder = (message) => {
      if (message.kind !== "display" && message.kind !== "resize") answers?.(message);
    };
    const errors: unknown[] = [];
    w.host.addEventListener("error", (event) => errors.push((event as CustomEvent).detail));
    w.view.setDisplay({ ...DISPLAY, zoom: 2 });
    animationFrame();
    canvasOf(w.host).box = { width: 300, height: 100 };
    w.view.resize();
    await settle();
    expect(render.sent("display")).toHaveLength(1);
    expect(render.sent("resize")).toHaveLength(1);
    w.view.destroy();
    await settle();
    expect(errors).toEqual([]);
  });

  it("destroy before the render worker's cleared reply resolves clear", async () => {
    const w = await world();
    void w.view.show(0);
    await settle();
    answer(w, fetches(w.decode)[0] as Message);
    await settle();
    const render = w.render();
    const answers = render.responder;
    // This render worker never answers clear.
    render.responder = (message) => {
      if (message.kind !== "clear") answers?.(message);
    };
    let settled = false;
    const cleared = w.view.clear().then(() => {
      settled = true;
    });
    await settle();
    expect(render.sent("clear")).toHaveLength(1);
    for (const worker of w.decode) {
      for (const release of worker.sent("release")) worker.emit({ kind: "released", id: release.id, released: true });
    }
    await settle();
    expect(settled).toBe(false);
    w.view.destroy();
    await settle();
    expect(settled).toBe(true);
    await cleared;
  });

  it("clear drops the queue, a late prefetched frame is not kept, and the next show fetches", async () => {
    const w = await world();
    w.view.prefetch([4, 5, 6]);
    await settle();
    const inFlight = fetches(w.decode).filter((fetch) => fetch.prefetch === true);
    expect(inFlight).toHaveLength(2);
    const cleared = w.view.clear();
    await settle();
    for (const worker of w.decode) {
      for (const release of worker.sent("release")) worker.emit({ kind: "released", id: release.id, released: true });
    }
    await cleared;
    // The late frames answer with the old epoch.
    for (const fetch of inFlight) answer(w, fetch);
    await settle();
    expect(fetches(w.decode).filter((fetch) => fetch.prefetch === true)).toHaveLength(2);
    const shown = w.view.show(4);
    await settle();
    const posted = fetches(w.decode);
    expect(posted[posted.length - 1]).toEqual(expect.objectContaining({ index: 4 }));
    expect(posted[posted.length - 1]?.prefetch).toBeUndefined();
    answer(w, posted[posted.length - 1] as Message);
    expect(await shown).toEqual(expect.objectContaining({ status: "shown", resident: false }));
  });

  it("a show sent to a worker busy with this view's prefetch draws, and the aborted index fetches again", async () => {
    const w = await world();
    w.view.prefetch([4, 5]);
    await settle();
    const prefetched = fetches(w.decode).filter((fetch) => fetch.prefetch === true);
    expect(prefetched).toHaveLength(2);
    const shown = w.view.show(6);
    await settle();
    const show = fetches(w.decode).at(-1) as Message;
    expect(show.prefetch).toBeUndefined();
    // The decode worker the show landed on aborts this port's older request.
    const busy = w.decode.find((worker) => worker.messages.includes(show)) as FakeWorker;
    const aborted = prefetched.find((fetch) => busy.messages.includes(fetch)) as Message;
    busy.emit({ kind: "fetched", id: aborted.id, portId: aborted.portId, generation: aborted.generation, ok: false, refusal: { code: "aborted" } });
    answer(w, show);
    expect(await shown).toEqual(expect.objectContaining({ status: "shown", index: 6, resident: false }));
    const again = w.view.show(aborted.index as number);
    await settle();
    expect(fetches(w.decode).at(-1)).toEqual(expect.objectContaining({ index: aborted.index }));
    answer(w, fetches(w.decode).at(-1) as Message);
    expect((await again).status).toBe("shown");
  });

  it("setStack keeps no old prefetched frame, and prefetch after destroy throws", async () => {
    const w = await world();
    w.view.prefetch([1]);
    await settle();
    const old = fetches(w.decode)[0] as Message;
    w.view.setStack(ENTRIES);
    await settle();
    answer(w, old);
    await settle();
    const shown = w.view.show(1);
    await settle();
    expect(fetches(w.decode)).toHaveLength(2);
    answer(w, fetches(w.decode)[1] as Message);
    expect((await shown).status).toBe("shown");
    w.view.destroy();
    expect(() => w.view.prefetch([1])).toThrow(expect.objectContaining({ code: "InvalidOptions" }));
  });
});

describe("AC31, a window on a VOI LUT frame", () => {
  it("a refused display named voi-lut-active dispatches one error event and the last display stays", async () => {
    const w = await world();
    w.render().responder = (message) => {
      if (message.kind === "display") {
        w.render().emit({ kind: "displayed", id: message.id, ok: false, seq: message.seq, code: "voi-lut-active" });
      }
    };
    w.view.setDisplay({ ...DISPLAY, window: { center: 40, width: 400 } });
    animationFrame();
    await settle();
    const errors = w.host.named("error") as CustomEvent<{ code: string }>[];
    expect(errors).toHaveLength(1);
    expect(errors[0]?.detail.code).toBe("voi-lut-active");
  });

  it("useFileVoiLut(false) is carried in the next display batch", async () => {
    const w = await world();
    w.view.useFileVoiLut(false);
    animationFrame();
    await settle();
    expect(w.render().sent("display").at(-1)?.fileLut).toBe(false);
    expect(() => w.view.useFileVoiLut("no" as never)).toThrow(expect.objectContaining({ code: "InvalidValue" }));
  });
});

describe("defaultWindow", () => {
  it("is the shown frame's own pair, null for colour", async () => {
    const w = await world();
    expect(w.view.defaultWindow()).toBeNull();
    const shown = w.view.show(0);
    await settle();
    answer(w, fetches(w.decode)[0] as Message, facts("monochrome", { center: 40, width: 400, fn: "linear", source: "file", fileIndex: 0 }));
    await shown;
    expect(w.view.defaultWindow()).toEqual({ center: 40, width: 400, fn: "linear" });
    const colour = w.view.show(1);
    await settle();
    answer(w, fetches(w.decode)[1] as Message, facts("rgb"));
    await colour;
    expect(w.view.defaultWindow()).toBeNull();
  });
});

// F-305, the overlay surface, option A. Every expected value below is typed
// in from `docs/lld/viewport.md` "The mapping" and PS3.3 C.7.6.2.1.1 by the
// hand arithmetic beside it, never read off the implementation. The map is
// image pixels to canvas CSS pixels, x' = a x + c y + e and y' = b x + d y +
// f, the inverse of the presented column-major camera.

/** Show index 0 and answer it presented under `camera`. */
async function presentedWorld(camera: number[] = FIT_200_100, frame: FrameFacts = facts()): Promise<World> {
  const w = await world();
  const shown = w.view.show(0);
  await settle();
  answer(w, fetches(w.decode)[0] as Message, frame, camera);
  await shown;
  return w;
}

function expectAffine(map: StackPixelMap | null, want: [number, number, number, number, number, number]): void {
  expect(map).not.toBeNull();
  const { a, b, c, d, e, f } = (map as StackPixelMap).affine;
  [a, b, c, d, e, f].forEach((value, at) => expect(value).toBeCloseTo(want[at] as number, 4));
}

function expectPoint(point: { x: number; y: number } | null, want: [number, number], digits = 4): void {
  expect(point).not.toBeNull();
  expect(point?.x).toBeCloseTo(want[0], digits);
  expect(point?.y).toBeCloseTo(want[1], digits);
}

/** A display reply the test releases by hand, so the map's timing is visible. */
function holdDisplays(render: FakeWorker): { release(ok?: boolean): void } {
  const answerAll = render.responder;
  const held: Message[] = [];
  render.responder = (message) => {
    if (message.kind === "display") held.push(message);
    else answerAll?.(message);
  };
  return {
    release(ok = true) {
      for (const message of held.splice(0)) {
        if (ok) answerAll?.(message);
        else render.emit({ kind: "displayed", id: message.id, ok: false, seq: message.seq, code: "CommitRefused" });
      }
    },
  };
}

describe("F-305 AC1 to AC3, the pixel map: docs/lld/viewport.md 'The mapping', PS3.3 C.7.6.2.1.1", () => {
  it("AC1: fit is a 50, d 50, e 0, f 0, and zoom 2 with pan (10, -5) is a 100, d 100, e -90, f -55", async () => {
    // 4 by 2 image on 200 by 100 CSS, fit scale min(200 / 4, 100 / 2) = 50,
    // centre (2, 1) on (100, 50): canvas = (image - (2, 1)) * 50 + (100, 50)
    // = 50 image. The camera is f32, so f32(0.02) inverts to 50.0000011.
    const w = await presentedWorld();
    const fit = w.view.pixelMap();
    expectAffine(fit, [50, 0, 0, 50, 0, 0]);
    expect(fit?.rows).toBe(2);
    expect(fit?.columns).toBe(4);
    expect(fit?.scale).toBeCloseTo(50, 4);
    // Zoom 2 and pan (10, -5): canvas = (image - (2, 1)) * 100 + (110, 45),
    // so e = -200 + 110 = -90 and f = -100 + 45 = -55. Image (2, 1) is
    // (110, 45).
    setCamera(w.render(), fittedCamera({ width: 200, height: 100 }, { columns: 4, rows: 2 }, 2, { x: 10, y: -5 }));
    w.view.setDisplay({ ...DISPLAY, zoom: 2, pan: { x: 10, y: -5 } });
    animationFrame();
    await settle();
    const zoomed = w.view.pixelMap() as StackPixelMap;
    expectAffine(zoomed, [100, 0, 0, 100, -90, -55]);
    expect(zoomed.scale).toBeCloseTo(100, 4);
    expectPoint(imageToElement(zoomed, 2, 1), [110, 45]);
    expectPoint(elementToImage(zoomed, 110, 45), [2, 1]);
  });

  it("AC1 exactly, where f32 holds the camera: 256 by 128 CSS, zoom 2, pan (16, -8)", async () => {
    // Fit min(256 / 4, 128 / 2) = 64, zoom 2 gives 128 per image pixel, a
    // camera step of 1/128, exact in f32. canvas = (image - (2, 1)) * 128 +
    // (128 + 16, 64 - 8), so e = -256 + 144 = -112 and f = -128 + 56 = -72,
    // and image (2, 1) is (144, 56).
    const camera = fittedCamera({ width: 256, height: 128 }, { columns: 4, rows: 2 }, 2, { x: 16, y: -8 });
    const w = await presentedWorld(camera);
    const map = w.view.pixelMap() as StackPixelMap;
    expect(map.affine).toEqual({ a: 128, b: 0, c: 0, d: 128, e: -112, f: -72 });
    expect(map.scale).toBe(128);
    expect(imageToElement(map, 2, 1)).toEqual({ x: 144, y: 56 });
    expect(elementToImage(map, 144, 56)).toEqual({ x: 2, y: 1 });
  });

  it("AC2: a quarter turn then fit is a 0, b 25, c -25, d 0, e 125, f 0", async () => {
    // Step 3 sends (dx, dy) to (-dy, dx). The turned bounds are 2 by 4, fit
    // min(200 / 2, 100 / 4) = 25. canvas = R (image - (2, 1)) 25 + (100,
    // 50) = (100 - 25 (y - 1), 50 + 25 (x - 2)) = (125 - 25 y, 25 x). Its
    // inverse is the camera: image x = cy / 25, image y = 5 - cx / 25, so
    // m0 0, m1 -1/25, m4 1/25, m5 0, m12 0, m13 5, column-major.
    const quarter = [0, -1 / 25, 0, 0, 1 / 25, 0, 0, 0, 0, 0, 1, 0, 0, 5, 0, 1];
    const w = await presentedWorld(quarter);
    const map = w.view.pixelMap() as StackPixelMap;
    expectAffine(map, [0, 25, -25, 0, 125, 0]);
    expect(map.scale).toBeCloseTo(25, 4);
    // (4, 2): (125 - 50, 100). Transposed b and c would give (175, -100).
    expectPoint(imageToElement(map, 4, 2), [75, 100]);
    for (const corner of [[0, 0], [4, 0], [0, 2], [4, 2]] as const) {
      const there = imageToElement(map, corner[0], corner[1]);
      expectPoint(elementToImage(map, there.x, there.y), [corner[0], corner[1]], 9);
    }
  });

  it("AC2 exactly: F-301's f32-exact quarter turn, image (1, 0.5) at (96, 64)", async () => {
    // image x = cy / 64, image y = 2 - cx / 64, so cy = 64 x and cx = 128 -
    // 64 y: a 0, b 64, c -64, d 0, e 128, f 0.
    const quarter = [0, -1 / 64, 0, 0, 1 / 64, 0, 0, 0, 0, 0, 1, 0, 0, 2, 0, 1];
    const w = await presentedWorld(quarter);
    const map = w.view.pixelMap() as StackPixelMap;
    expect(map.affine).toEqual({ a: 0, b: 64, c: -64, d: 0, e: 128, f: 0 });
    expect(imageToElement(map, 1, 0.5)).toEqual({ x: 96, y: 64 });
    expect(elementToImage(map, 96, 64)).toEqual({ x: 1, y: 0.5 });
  });

  it("AC3: the centre of pixel (0, 0) is image (0.5, 0.5), element (25, 25), and the cell covers [0, 50)", async () => {
    const w = await presentedWorld();
    const map = w.view.pixelMap() as StackPixelMap;
    // 0.5 * 50 = 25. An index-space map would put it at (1, 1) * 50.
    expectPoint(imageToElement(map, 0.5, 0.5), [25, 25]);
    expectPoint(imageToElement(map, 0, 0), [0, 0]);
    expectPoint(imageToElement(map, 1, 1), [50, 50]);
    expectPoint(elementToImage(map, 25, 25), [0.5, 0.5]);
  });

  it("AC3 exactly: at 64 per pixel the centre of pixel (0, 0) is (32, 32)", async () => {
    const w = await presentedWorld(fittedCamera({ width: 256, height: 128 }, { columns: 4, rows: 2 }, 1, { x: 0, y: 0 }));
    const map = w.view.pixelMap() as StackPixelMap;
    expect(imageToElement(map, 0.5, 0.5)).toEqual({ x: 32, y: 32 });
    expect(imageToElement(map, 1, 1)).toEqual({ x: 64, y: 64 });
    expect(elementToImage(map, 32, 32)).toEqual({ x: 0.5, y: 0.5 });
  });

  it("pixel spacing 2\\1, F-301 AC10: image (0, 0) at (50, 0), a 25, d 50", async () => {
    // Rows 2 mm apart, columns 1 mm: 4 by 4 mm in 200 by 100, 25 per mm.
    // canvas x = 50 + 25 x, canvas y = 50 y, so the camera is image x =
    // (cx - 50) / 25 and image y = cy / 50.
    const aspect = [1 / 25, 0, 0, 0, 0, 1 / 50, 0, 0, 0, 0, 1, 0, -2, 0, 0, 1];
    const w = await presentedWorld(aspect);
    const map = w.view.pixelMap() as StackPixelMap;
    expectAffine(map, [25, 0, 0, 50, 50, 0]);
    expect(map.scale).toBeCloseTo(25, 4);
    expectPoint(imageToElement(map, 0.5, 0.5), [62.5, 25]);
  });
});

describe("F-305 AC10, a singular or non-finite map", () => {
  const base: StackPixelMap = Object.freeze({
    rows: 2,
    columns: 4,
    affine: Object.freeze({ a: 50, b: 0, c: 0, d: 50, e: 0, f: 0 }),
    scale: 50,
    generation: 1,
  });
  const withAffine = (affine: Partial<StackPixelMap["affine"]>): StackPixelMap => ({
    ...base,
    affine: { ...base.affine, ...affine },
  });

  it("elementToImage answers null for determinant 0 and for any non-finite entry", () => {
    // a d - b c = 0 when both columns are parallel: (2, 1) and (4, 2).
    expect(elementToImage(withAffine({ a: 2, b: 1, c: 4, d: 2 }), 1, 1)).toBeNull();
    expect(elementToImage(withAffine({ a: 0, d: 0 }), 1, 1)).toBeNull();
    for (const key of ["a", "b", "c", "d", "e", "f"] as const) {
      expect(elementToImage(withAffine({ [key]: Number.NaN }), 1, 1)).toBeNull();
      expect(elementToImage(withAffine({ [key]: Number.POSITIVE_INFINITY }), 1, 1)).toBeNull();
    }
    // 1e200 squared overflows the determinant to Infinity.
    expect(elementToImage(withAffine({ a: 1e200, d: 1e200 }), 1, 1)).toBeNull();
  });

  it("imageToElement on a finite map answers finite numbers", () => {
    for (const [x, y] of [[0, 0], [4, 2], [-1e6, 1e6], [0.5, 0.5]] as const) {
      const point = imageToElement(withAffine({ a: 0, b: 25, c: -25, d: 0, e: 125, f: 0 }), x, y);
      expect(Number.isFinite(point.x) && Number.isFinite(point.y)).toBe(true);
    }
    expect(imageToElement(base, 2, 1)).toEqual({ x: 100, y: 50 });
  });
});

describe("F-305 AC4, onView follows the presented bitmap, never the requested display", () => {
  it("is null before the first presented frame, then fires once with it", async () => {
    const w = await world();
    const seen: (StackPixelMap | null)[] = [];
    w.view.onView((map) => seen.push(map));
    expect(w.view.pixelMap()).toBeNull();
    const shown = w.view.show(0);
    await settle();
    expect(seen).toEqual([]);
    answer(w, fetches(w.decode)[0] as Message);
    await shown;
    expect(seen).toHaveLength(1);
    expect(seen[0]).toBe(w.view.pixelMap());
    expectAffine(seen[0] ?? null, [50, 0, 0, 50, 0, 0]);
  });

  it("a setDisplay with zoom 2 fires nothing until the worker's reply for that batch arrives", async () => {
    const w = await presentedWorld();
    const before = w.view.pixelMap() as StackPixelMap;
    const seen: (StackPixelMap | null)[] = [];
    w.view.onView((map) => seen.push(map));
    const held = holdDisplays(w.render());
    setCamera(w.render(), fittedCamera({ width: 200, height: 100 }, { columns: 4, rows: 2 }, 2, { x: 0, y: 0 }));
    w.view.setDisplay({ ...DISPLAY, zoom: 2 });
    await settle();
    animationFrame();
    await settle();
    expect(w.render().sent("display")).toHaveLength(1);
    expect(seen).toEqual([]);
    expect(w.view.pixelMap()).toBe(before);
    held.release();
    await settle();
    expect(seen).toHaveLength(1);
    expectAffine(seen[0] ?? null, [100, 0, 0, 100, -100, -50]);
    expect((seen[0] as StackPixelMap).generation).toBeGreaterThan(before.generation);
  });

  it("a refused batch fires nothing and keeps the map", async () => {
    const w = await presentedWorld();
    const before = w.view.pixelMap();
    const seen: (StackPixelMap | null)[] = [];
    w.view.onView((map) => seen.push(map));
    const held = holdDisplays(w.render());
    w.view.setDisplay({ ...DISPLAY, zoom: 2 });
    animationFrame();
    await settle();
    held.release(false);
    await settle();
    animationFrame();
    expect(seen).toEqual([]);
    expect(w.view.pixelMap()).toBe(before);
  });

  it("an identical display, a republished camera and a resident reshow fire nothing", async () => {
    const w = await presentedWorld();
    const before = w.view.pixelMap();
    const seen: (StackPixelMap | null)[] = [];
    w.view.onView((map) => seen.push(map));
    // A window change republishes the same camera.
    w.view.setDisplay({ ...DISPLAY, window: { center: 40, width: 400 } });
    animationFrame();
    await settle();
    expect(w.render().sent("display")).toHaveLength(1);
    w.view.setDisplay({ ...DISPLAY, window: { center: 40, width: 400 } });
    animationFrame();
    await settle();
    expect(w.render().sent("display")).toHaveLength(1);
    // A resize whose camera is unchanged.
    canvasOf(w.host).box = { width: 200, height: 101 };
    for (const observe of observers) observe();
    await settle();
    expect(w.render().sent("resize")).toHaveLength(1);
    await w.view.show(0);
    animationFrame();
    expect(seen).toEqual([]);
    expect(w.view.pixelMap()).toBe(before);
  });

  it("a presented resize with a new camera, and a new frame of another extent, each fire once", async () => {
    const w = await presentedWorld();
    const seen: (StackPixelMap | null)[] = [];
    w.view.onView((map) => seen.push(map));
    // 400 by 100: fit min(400 / 4, 100 / 2) = 50, centre (200, 50), so e =
    // 200 - 100 = 100.
    setCamera(w.render(), fittedCamera({ width: 400, height: 100 }, { columns: 4, rows: 2 }, 1, { x: 0, y: 0 }));
    canvasOf(w.host).box = { width: 400, height: 100 };
    for (const observe of observers) observe();
    await settle();
    animationFrame();
    expect(seen).toHaveLength(1);
    expectAffine(seen[0] ?? null, [50, 0, 0, 50, 100, 0]);
    // An 8 by 4 frame under the same camera: rows and columns change.
    const shown = w.view.show(1);
    await settle();
    const wider: FrameFacts = { ...facts(), columns: 8, rows: 4 };
    answer(w, fetches(w.decode)[1] as Message, wider, fittedCamera({ width: 400, height: 100 }, { columns: 4, rows: 2 }, 1, { x: 0, y: 0 }));
    await shown;
    animationFrame();
    expect(seen).toHaveLength(2);
    expect(seen[1]?.columns).toBe(8);
    expect(seen[1]?.rows).toBe(4);
    expect((seen[1] as StackPixelMap).generation).toBeGreaterThan((seen[0] as StackPixelMap).generation);
  });

  it("clear fires null once, ignores a readback posted before the worker cleared, and a later frame fires again", async () => {
    const w = await presentedWorld();
    const seen: (StackPixelMap | null)[] = [];
    w.view.onView((map) => seen.push(map));
    const render = w.render();
    const answerAll = render.responder;
    let heldClear: Message | null = null;
    render.responder = (message) => {
      if (message.kind === "clear") heldClear = message;
      else answerAll?.(message);
    };
    const cleared = w.view.clear();
    expect(seen).toEqual([null]);
    expect(w.view.pixelMap()).toBeNull();
    await settle();
    // Replies the worker posted before it handled the clear: a redraw and a
    // frame presented by a show the clear overtook.
    render.emit({ kind: "displayed", id: 0xfffffff0, ok: true, seq: 0, state: stateWith(FIT_200_100) });
    render.emit({
      kind: "presented",
      id: 0xfffffff1,
      ok: true,
      index: 1,
      epoch: 1,
      facts: facts(),
      seq: 0,
      state: stateWith(FIT_200_100),
    });
    animationFrame();
    expect(seen).toEqual([null]);
    expect(w.view.pixelMap()).toBeNull();
    const pending = heldClear as Message | null;
    if (pending === null) throw new Error("the clear was not posted");
    render.responder = answerAll;
    answerAll?.(pending);
    const released = (): void => {
      for (const worker of w.decode) {
        for (const release of worker.sent("release")) worker.emit({ kind: "released", id: release.id, released: true });
      }
    };
    await settle();
    released();
    await cleared;
    const again = w.view.clear();
    await settle();
    released();
    await again;
    expect(seen).toEqual([null]);
    w.view.setStack(ENTRIES);
    const shown = w.view.show(0);
    await settle();
    const posted = fetches(w.decode);
    answer(w, posted[posted.length - 1] as Message);
    await shown;
    animationFrame();
    expect(seen).toHaveLength(2);
    expectAffine(seen[1] ?? null, [50, 0, 0, 50, 0, 0]);
  });

  it("an unsubscribed listener and every listener after destroy are never called", async () => {
    const w = await presentedWorld();
    const seen: string[] = [];
    const stop = w.view.onView(() => seen.push("first"));
    w.view.onView(() => seen.push("second"));
    stop();
    stop();
    setCamera(w.render(), fittedCamera({ width: 200, height: 100 }, { columns: 4, rows: 2 }, 2, { x: 0, y: 0 }));
    w.view.setDisplay({ ...DISPLAY, zoom: 2 });
    animationFrame();
    await settle();
    expect(seen).toEqual(["second"]);
    const render = w.render();
    w.view.destroy();
    render.emit({ kind: "displayed", id: 1, ok: true, seq: 1, state: stateWith(FIT_200_100) });
    await settle();
    expect(seen).toEqual(["second"]);
    expect(w.view.pixelMap()).toBeNull();
    const late = vi.fn();
    w.view.onView(late)();
    expect(late).not.toHaveBeenCalled();
  });

  it("a listener that throws is reported, and the next listener and the show still settle", async () => {
    const reported: unknown[] = [];
    vi.stubGlobal("reportError", (error: unknown) => reported.push(error));
    const w = await world();
    const seen: string[] = [];
    w.view.onView(() => {
      throw new Error("app");
    });
    w.view.onView(() => seen.push("second"));
    const shown = w.view.show(0);
    await settle();
    answer(w, fetches(w.decode)[0] as Message);
    expect((await shown).status).toBe("shown");
    animationFrame();
    expect(seen).toEqual(["second"]);
    expect(reported).toEqual([expect.objectContaining({ message: "app" })]);
  });

  it("a listener that destroys the view stops the rest, and the show settles", async () => {
    const w = await world();
    const seen: string[] = [];
    w.view.onView(() => {
      seen.push("first");
      w.view.destroy();
    });
    w.view.onView(() => seen.push("second"));
    const shown = w.view.show(0);
    await settle();
    answer(w, fetches(w.decode)[0] as Message);
    expect((await shown).status).toBe("refused");
    expect(seen).toEqual(["first"]);
    expect(w.view.pixelMap()).toBeNull();
  });

  it("a trap drops the map with the canvas, and the recovered frame fires the recovered camera", async () => {
    const w = await presentedWorld();
    const seen: (StackPixelMap | null)[] = [];
    w.view.onView((map) => seen.push(map));
    const shown = w.view.show(5);
    await settle();
    w.render().emit({ kind: "trap", code: 1 });
    await settle();
    expect(seen).toEqual([null]);
    const posted = fetches(w.decode);
    answer(w, posted[posted.length - 1] as Message);
    expect((await shown).status).toBe("shown");
    animationFrame();
    expect(seen).toHaveLength(2);
    expectAffine(seen[1] ?? null, [50, 0, 0, 50, 0, 0]);
  });

  it("a failed mount and a closed pool leave the map null and call no listener", async () => {
    const w = await world();
    const seen: unknown[] = [];
    w.view.onView((map) => seen.push(map));
    w.render().emit({ kind: "trap", code: 1 });
    w.pool.close();
    expect((await w.view.show(0)).status).toBe("refused");
    expect(w.view.pixelMap()).toBeNull();
    expect(seen).toEqual([]);
  });
});

describe("F-305 AC8, the view adds no input listener to the host, the canvas or the window", () => {
  it("records only resize and message listeners", async () => {
    const added: string[] = [];
    const record = (where: string) =>
      function (this: unknown, type: string) {
        added.push(`${where} ${type}`);
      };
    const hostAdd = vi.spyOn(FakeHost.prototype, "addEventListener").mockImplementation(record("host"));
    vi.stubGlobal("addEventListener", record("window"));
    vi.stubGlobal("removeEventListener", () => undefined);
    vi.stubGlobal("document", {
      createElement: () => Object.assign(new FakeCanvas(), { addEventListener: record("canvas") }),
    });
    try {
      const w = await presentedWorld();
      w.view.onView(() => undefined);
      w.view.setDisplay({ ...DISPLAY, zoom: 2 });
      animationFrame();
      await settle();
      w.view.destroy();
    } finally {
      hostAdd.mockRestore();
    }
    const input = /^(?:\S+) (?:pointer|mouse|wheel|key|contextmenu|touch|click|dblclick)/;
    expect(added.filter((entry) => input.test(entry))).toEqual([]);
    expect(added).toEqual(["window resize"]);
  });
});

describe("F-305 follow-up, at most one display batch in flight", () => {
  it("a burst of 100 setDisplay calls during one batch in flight posts exactly one more, the last value", async () => {
    const w = await presentedWorld();
    const held = holdDisplays(w.render());
    w.view.setDisplay({ ...DISPLAY, zoom: 1.5 });
    animationFrame();
    await settle();
    expect(w.render().sent("display")).toHaveLength(1);
    for (let step = 1; step <= 100; step += 1) {
      w.view.setDisplay({ ...DISPLAY, zoom: 2 + step / 100, pan: { x: step, y: 0 } });
      animationFrame();
      await settle();
    }
    expect(w.render().sent("display")).toHaveLength(1);
    held.release();
    await settle();
    const posted = w.render().sent("display");
    expect(posted).toHaveLength(2);
    expect(displayed(posted[1] as Message)).toEqual({ invert: false, zoom: 3, pan: [100, 0] });
    held.release();
    await settle();
    animationFrame();
    await settle();
    expect(w.render().sent("display")).toHaveLength(2);
  });

  it("a refused batch in flight still posts the pending one, and a lone refusal is not re-posted", async () => {
    const w = await presentedWorld();
    const held = holdDisplays(w.render());
    w.view.setDisplay({ ...DISPLAY, zoom: 2 });
    animationFrame();
    await settle();
    w.view.setDisplay({ ...DISPLAY, zoom: 4 });
    animationFrame();
    await settle();
    held.release(false);
    await settle();
    const posted = w.render().sent("display");
    expect(posted.map((message) => displayed(message).zoom)).toEqual([2, 4]);
    held.release(false);
    await settle();
    animationFrame();
    await settle();
    expect(w.render().sent("display")).toHaveLength(2);
    expect(w.host.named("error")).toHaveLength(2);
  });

  it("a show posts the newest display at once, past a batch in flight", async () => {
    const w = await presentedWorld();
    const held = holdDisplays(w.render());
    w.view.setDisplay({ ...DISPLAY, zoom: 2 });
    animationFrame();
    await settle();
    w.view.setDisplay({ ...DISPLAY, zoom: 3 });
    animationFrame();
    await settle();
    expect(w.render().sent("display")).toHaveLength(1);
    void w.view.show(1);
    await Promise.resolve();
    await Promise.resolve();
    expect(w.render().sent("display").map((message) => displayed(message).zoom)).toEqual([2, 3]);
    held.release();
    await settle();
    expect(w.render().sent("display")).toHaveLength(2);
  });

  it("a trap with a batch pending settles everything and the replay is posted once with the last value", async () => {
    const w = await presentedWorld();
    const first = w.render();
    holdDisplays(first);
    w.view.setDisplay({ ...DISPLAY, zoom: 2 });
    animationFrame();
    await settle();
    w.view.setDisplay({ ...DISPLAY, zoom: 5 });
    animationFrame();
    await settle();
    first.emit({ kind: "trap", code: 1 });
    await settle();
    expect(first.sent("display")).toHaveLength(1);
    const shown = w.view.show(2);
    await settle();
    const second = w.render();
    expect(second).not.toBe(first);
    expect(second.sent("display").map((message) => displayed(message).zoom)).toEqual([5]);
    const posted = fetches(w.decode);
    answer(w, posted[posted.length - 1] as Message);
    expect((await shown).status).toBe("shown");
    animationFrame();
    await settle();
    expect(second.sent("display")).toHaveLength(1);
    expect(first.sent("display")).toHaveLength(1);
  });

  it("a destroy with a batch in flight and one pending posts nothing more and dispatches nothing", async () => {
    const w = await presentedWorld();
    const render = w.render();
    const held = holdDisplays(render);
    w.view.setDisplay({ ...DISPLAY, zoom: 2 });
    animationFrame();
    await settle();
    w.view.setDisplay({ ...DISPLAY, zoom: 5 });
    animationFrame();
    await settle();
    const errors = w.host.named("error").length;
    w.view.destroy();
    held.release(false);
    await settle();
    animationFrame();
    await settle();
    expect(render.sent("display")).toHaveLength(1);
    expect(w.host.named("error")).toHaveLength(errors);
  });
});

describe("F-305 follow-up, a trap during a show with a batch in flight", () => {
  it("the ended worker's settle posts nothing to the new worker, whose one display is the replay", async () => {
    const w = await presentedWorld();
    const first = w.render();
    holdDisplays(first);
    w.view.setDisplay({ ...DISPLAY, zoom: 2 });
    animationFrame();
    await settle();
    const shown = w.view.show(5);
    await settle();
    w.view.setDisplay({ ...DISPLAY, zoom: 5 });
    animationFrame();
    await settle();
    first.emit({ kind: "trap", code: 1 });
    await settle();
    const second = w.render();
    expect(second).not.toBe(first);
    const posted = fetches(w.decode);
    answer(w, posted[posted.length - 1] as Message);
    expect((await shown).status).toBe("shown");
    animationFrame();
    await settle();
    expect(second.sent("display").map((message) => displayed(message).zoom)).toEqual([5]);
  });
});

describe("F-305, onView lifecycle on immediate delivery", () => {
  const zoomCamera = (zoom: number): number[] =>
    fittedCamera({ width: 200, height: 100 }, { columns: 4, rows: 2 }, zoom, { x: 0, y: 0 });
  /** Emit one readback of `camera` as a displayed reply nobody waits on. */
  const readbackOf = (w: World, camera: number[]): void =>
    w.render().emit({ kind: "displayed", id: 0xffffff00, ok: true, seq: 0, state: stateWith(camera) });

  it("delivers each changed readback as it arrives, synchronously", async () => {
    const w = await presentedWorld();
    const seen: (StackPixelMap | null)[] = [];
    w.view.onView((map) => seen.push(map));
    readbackOf(w, zoomCamera(2));
    expect(seen).toHaveLength(1);
    readbackOf(w, zoomCamera(4));
    expect(seen).toHaveLength(2);
    // Zoom 4 is 200 per image pixel, centre (2, 1) on (100, 50).
    expectAffine(seen[1] ?? null, [200, 0, 0, 200, -300, -150]);
    expect(w.view.pixelMap()).toBe(seen[1]);
  });

  it("a failed recovery mount delivers null at once, and nothing after", async () => {
    const w = await presentedWorld();
    const seen: (StackPixelMap | null)[] = [];
    w.view.onView((map) => seen.push(map));
    w.render().emit({ kind: "trap", code: 1 });
    w.pool.close();
    expect((await w.view.show(0)).status).toBe("refused");
    animationFrame();
    await settle();
    expect(seen).toEqual([null]);
    expect(w.view.pixelMap()).toBeNull();
  });

  it("destroy delivers nothing, and a late readback delivers nothing", async () => {
    const w = await presentedWorld();
    const seen: (StackPixelMap | null)[] = [];
    w.view.onView((map) => seen.push(map));
    const render = w.render();
    w.view.destroy();
    render.emit({ kind: "displayed", id: 0xffffff00, ok: true, seq: 0, state: stateWith(zoomCamera(2)) });
    await settle();
    expect(seen).toEqual([]);
  });

  it("D1: a listener that calls clear() leaves every listener on null, in order", async () => {
    const w = await world();
    const firstSeen: (number | null)[] = [];
    const secondSeen: (number | null)[] = [];
    w.view.onView((map) => {
      firstSeen.push(map?.generation ?? null);
      if (map !== null) void w.view.clear();
    });
    w.view.onView((map) => secondSeen.push(map?.generation ?? null));
    const shown = w.view.show(0);
    await settle();
    answer(w, fetches(w.decode)[0] as Message);
    await shown;
    animationFrame();
    await settle();
    expect(w.view.pixelMap()).toBeNull();
    expect(firstSeen).toEqual([1, null]);
    expect(secondSeen).toEqual([null]);
  });

  it("N1: a listener removed during a delivery is not called, and one function subscribed twice is called twice", async () => {
    const w = await presentedWorld();
    const seen: string[] = [];
    const tally = (): void => {
      seen.push("twice");
    };
    const stopTally = w.view.onView(tally);
    w.view.onView(tally);
    let stopLater: () => void = () => undefined;
    w.view.onView(() => {
      seen.push("remover");
      stopLater();
    });
    stopLater = w.view.onView(() => seen.push("removed"));
    readbackOf(w, zoomCamera(2));
    animationFrame();
    expect(seen).toEqual(["twice", "twice", "remover"]);
    stopTally();
    readbackOf(w, zoomCamera(3));
    animationFrame();
    expect(seen.slice(3)).toEqual(["twice", "remover"]);
  });
});

describe("F-305 review pass 1, S2: the two lines a mutation alone did not reach", () => {
  it("P1: show, then a display in flight and one held, then a trap: the new worker receives the newest once", async () => {
    const w = await presentedWorld();
    const first = w.render();
    holdDisplays(first);
    const shown = w.view.show(5);
    await settle();
    w.view.setDisplay({ ...DISPLAY, zoom: 2 });
    animationFrame();
    await settle();
    w.view.setDisplay({ ...DISPLAY, zoom: 5 });
    animationFrame();
    await settle();
    expect(first.sent("display")).toHaveLength(1);
    first.emit({ kind: "trap", code: 1 });
    await settle();
    const second = w.render();
    expect(second).not.toBe(first);
    const posted = fetches(w.decode);
    answer(w, posted[posted.length - 1] as Message);
    expect((await shown).status).toBe("shown");
    animationFrame();
    await settle();
    expect(second.sent("display").map((message) => displayed(message).zoom)).toEqual([5]);
  });

  it("P4: after the worker's cleared reply, a frame shown before the decode release answers is delivered", async () => {
    const w = await presentedWorld();
    const seen: (StackPixelMap | null)[] = [];
    w.view.onView((map) => seen.push(map));
    const cleared = w.view.clear();
    await settle();
    // The render worker has answered cleared. No decode worker has answered
    // its release, so the clear is still running.
    expect(w.render().sent("clear")).toHaveLength(1);
    w.view.setStack(ENTRIES);
    const shown = w.view.show(0);
    await settle();
    const posted = fetches(w.decode);
    answer(w, posted[posted.length - 1] as Message);
    expect((await shown).status).toBe("shown");
    animationFrame();
    expect(seen).toHaveLength(2);
    expect(seen[0]).toBeNull();
    expectAffine(seen[1] ?? null, [50, 0, 0, 50, 0, 0]);
    expect(w.view.pixelMap()).toBe(seen[1]);
    for (const worker of w.decode) {
      for (const release of worker.sent("release")) worker.emit({ kind: "released", id: release.id, released: true });
    }
    await cleared;
  });
});

/** Show `index` through a fetch the test answers, and wait for the result. */
async function showFetched(w: World, index: number): Promise<void> {
  const shown = w.view.show(index);
  await settle();
  const posted = fetches(w.decode);
  answer(w, posted[posted.length - 1] as Message);
  expect(await shown).toEqual(expect.objectContaining({ status: "shown", index, resident: false }));
}

/** Hold every release request a render worker is sent, to answer later. */
function holdReleases(render: FakeWorker): Message[] {
  const held: Message[] = [];
  const base = render.responder;
  render.responder = (message) => {
    if (message.kind === "release-frame" || message.kind === "release") held.push(message);
    else base?.(message);
  };
  return held;
}

describe("F-302 AC5, releaseFrame and release on the view", () => {
  it("releaseFrame(i) makes the next show(i) fetch and leaves show(j) resident", async () => {
    const w = await world();
    await showFetched(w, 0);
    await showFetched(w, 1);
    await showFetched(w, 2);
    expect(await w.view.releaseFrame(0)).toBe(true);
    // The key setStack installed at 0: the first URL is series 1, instance 1.
    expect(w.render().sent("release-frame")).toEqual([
      expect.objectContaining({ series: 1n, instance: 1, frame: 0 }),
    ]);
    const before = fetches(w.decode).length;
    expect(await w.view.show(1)).toEqual(expect.objectContaining({ status: "shown", index: 1, resident: true }));
    expect(fetches(w.decode)).toHaveLength(before);
    // The released index goes straight to a fetch, with no resident show asked first.
    const shows = w.render().sent("show").length;
    await showFetched(w, 0);
    expect(fetches(w.decode)).toHaveLength(before + 1);
    expect(w.render().sent("show")).toHaveLength(shows);
    // An index never cached releases nothing.
    expect(await w.view.releaseFrame(5)).toBe(false);
  });

  it("a show in the same task as releaseFrame goes straight to a fetch", async () => {
    const w = await world();
    await showFetched(w, 0);
    await showFetched(w, 1);
    const shows = w.render().sent("show").length;
    const released = w.view.releaseFrame(0);
    await showFetched(w, 0);
    expect(await released).toBe(true);
    expect(w.render().sent("show")).toHaveLength(shows);
  });

  it("D1: the released index on screen still resolves at once, and another released index fetches", async () => {
    const w = await world();
    await showFetched(w, 0);
    await showFetched(w, 1);
    expect(await w.view.releaseFrame(1)).toBe(true);
    expect(await w.view.releaseFrame(0)).toBe(true);
    const before = fetches(w.decode).length;
    const messages = w.render().messages.length;
    expect(await w.view.show(1)).toEqual(expect.objectContaining({ status: "shown", index: 1, resident: true }));
    expect(fetches(w.decode)).toHaveLength(before);
    expect(w.render().messages).toHaveLength(messages);
    await showFetched(w, 0);
    expect(fetches(w.decode)).toHaveLength(before + 1);
  });

  it("S2: releasing frame 0 of a multiframe file keeps frame 1 of the same file", async () => {
    const w = await world();
    const multi = "http://ocelli.test/multi.dcm";
    w.view.setStack([
      { url: multi, frame: 0 },
      { url: multi, frame: 1 },
      { url: "http://ocelli.test/other.dcm", frame: 0 },
    ]);
    await settle();
    await showFetched(w, 0);
    await showFetched(w, 1);
    await showFetched(w, 2);
    expect(await w.view.releaseFrame(0)).toBe(true);
    expect(w.render().sent("release-frame").at(-1)).toEqual(expect.objectContaining({ frame: 0 }));
    const before = fetches(w.decode).length;
    expect(await w.view.show(1)).toEqual(expect.objectContaining({ status: "shown", index: 1, resident: true }));
    expect(fetches(w.decode)).toHaveLength(before);
  });

  it("releaseFrame drops every index whose entry is the same frame of the same file", async () => {
    const w = await world();
    const same = { url: "http://ocelli.test/same.dcm", frame: 3 };
    w.view.setStack([same, ENTRIES[1] as (typeof ENTRIES)[number], same]);
    await settle();
    await showFetched(w, 0);
    await showFetched(w, 1);
    expect(await w.view.releaseFrame(2)).toBe(true);
    const before = fetches(w.decode).length;
    const shows = w.render().sent("show").length;
    await showFetched(w, 0);
    expect(fetches(w.decode)).toHaveLength(before + 1);
    expect(w.render().sent("show")).toHaveLength(shows);
  });

  it("release() makes every next show fetch while the bitmap, the index and the map stay", async () => {
    const w = await world();
    await showFetched(w, 0);
    await showFetched(w, 1);
    await showFetched(w, 2);
    const canvas = canvasOf(w.host);
    const map = w.view.pixelMap();
    expect(await w.view.release()).toBe(3);
    expect(w.render().sent("release")).toHaveLength(1);
    expect(w.render().sent("clear")).toHaveLength(0);
    expect(canvas.parent).toBe(w.host);
    expect(w.view.index).toBe(2);
    expect(w.view.pixelMap()).toBe(map);
    const before = fetches(w.decode).length;
    const shows = w.render().sent("show").length;
    await showFetched(w, 0);
    await showFetched(w, 1);
    expect(fetches(w.decode)).toHaveLength(before + 2);
    expect(w.render().sent("show")).toHaveLength(shows);
    expect(await w.view.release()).toBe(2);
  });

  it("an index of length, a fraction or a destroyed view throws, with nothing posted", async () => {
    const w = await world();
    const before = w.render().messages.length;
    expect(() => w.view.releaseFrame(ENTRIES.length)).toThrow(expect.objectContaining({ code: "InvalidValue" }));
    expect(() => w.view.releaseFrame(-1)).toThrow(expect.objectContaining({ code: "InvalidValue" }));
    expect(() => w.view.releaseFrame(0.5)).toThrow(expect.objectContaining({ code: "InvalidValue" }));
    expect(w.render().messages.length).toBe(before);
    w.view.destroy();
    expect(() => w.view.releaseFrame(0)).toThrow(expect.objectContaining({ code: "InvalidOptions" }));
    expect(() => w.view.release()).toThrow(expect.objectContaining({ code: "InvalidOptions" }));
  });

  it("a release in flight across setStack resolves against the old keys and keeps the new stack's facts", async () => {
    const w = await world();
    await showFetched(w, 0);
    const held = holdReleases(w.render());
    const released = w.view.releaseFrame(0);
    await settle();
    expect(held).toHaveLength(1);
    w.view.setStack(ENTRIES);
    await settle();
    await showFetched(w, 0);
    await showFetched(w, 1);
    const message = held[0] as Message;
    w.render().emit({ kind: "released", id: message.id, ok: true, count: 1 });
    expect(await released).toBe(true);
    const before = fetches(w.decode).length;
    expect(await w.view.show(0)).toEqual(expect.objectContaining({ status: "shown", index: 0, resident: true }));
    expect(fetches(w.decode)).toHaveLength(before);
  });

  it("a frame cached before the worker released it is not kept after the reply", async () => {
    const w = await world();
    await showFetched(w, 0);
    const held = holdReleases(w.render());
    const released = w.view.release();
    await settle();
    // A prefetch the worker cached before it ran the release.
    w.view.prefetch([4]);
    await settle();
    const prefetched = fetches(w.decode).filter((fetch) => fetch.prefetch === true);
    answer(w, prefetched[0] as Message);
    await settle();
    const message = held[0] as Message;
    residentOf(w.render()).clear();
    w.render().emit({ kind: "released", id: message.id, ok: true, count: 2 });
    expect(await released).toBe(2);
    const before = fetches(w.decode).length;
    const shows = w.render().sent("show").length;
    await showFetched(w, 4);
    expect(fetches(w.decode)).toHaveLength(before + 1);
    expect(w.render().sent("show")).toHaveLength(shows);
  });

  describe("every lifecycle state settles the release, and nothing leaks", () => {
    const node = (globalThis as unknown as {
      process: {
        on(name: "unhandledRejection", listener: (reason: unknown) => void): void;
        off(name: "unhandledRejection", listener: (reason: unknown) => void): void;
      };
    }).process;
    const rejections: unknown[] = [];
    const onRejection = (reason: unknown): void => {
      rejections.push(reason);
    };
    beforeEach(() => {
      rejections.length = 0;
      node.on("unhandledRejection", onRejection);
    });
    afterEach(() => {
      node.off("unhandledRejection", onRejection);
    });

    it("U: without OffscreenCanvas both resolve nothing released and nothing starts", async () => {
      vi.stubGlobal("OffscreenCanvas", undefined);
      const { pool } = openPool();
      const host = new FakeHost();
      const view = createStackView(host as unknown as HTMLElement, { pool, renderWorker: () => fakeRender() as unknown as Worker });
      view.setStack(ENTRIES);
      expect(await view.releaseFrame(0)).toBe(false);
      expect(await view.release()).toBe(0);
      expect(renders).toHaveLength(0);
      expect(rejections).toEqual([]);
    });

    it("M: a release made while the bind is pending is posted after it and resolves", async () => {
      const { pool } = openPool();
      const host = new FakeHost();
      let render: FakeWorker | null = null;
      const view = createStackView(host as unknown as HTMLElement, {
        pool,
        renderWorker: () => {
          const made = fakeRender();
          const base = made.responder;
          made.responder = (message) => {
            if (message.kind !== "bind") base?.(message);
          };
          render = made;
          return made as unknown as Worker;
        },
      });
      view.setStack(ENTRIES);
      const all = view.release();
      const one = view.releaseFrame(0);
      await settle();
      const made = render as unknown as FakeWorker;
      expect(made.sent("release")).toHaveLength(0);
      made.emit({ kind: "ready", id: (made.sent("bind")[0] as Message).id, ok: true });
      expect(await all).toBe(0);
      expect(await one).toBe(false);
      expect(made.sent("release")).toHaveLength(1);
      expect(made.sent("release-frame")).toHaveLength(1);
      expect(rejections).toEqual([]);
    });

    it("T: a trapped worker is sent nothing and both resolve nothing released", async () => {
      const w = await world();
      await showFetched(w, 0);
      const trapped = w.render();
      trapped.emit({ kind: "trap", code: 1 });
      await settle();
      expect(await w.view.releaseFrame(0)).toBe(false);
      expect(await w.view.release()).toBe(0);
      expect(trapped.sent("release")).toHaveLength(0);
      expect(trapped.sent("release-frame")).toHaveLength(0);
      expect(rejections).toEqual([]);
    });

    it("T: a trap reply with a release in flight settles it, and destroy afterwards dispatches nothing", async () => {
      const w = await world();
      await showFetched(w, 0);
      holdReleases(w.render());
      const all = w.view.release();
      const one = w.view.releaseFrame(0);
      await settle();
      w.render().emit({ kind: "trap", code: 1 });
      expect(await all).toBe(0);
      expect(await one).toBe(false);
      w.view.destroy();
      await settle();
      expect(w.host.named("error")).toEqual([]);
      expect(rejections).toEqual([]);
    });

    it("R: a release during a recovery waits for the replacement, posts to it alone and resolves", async () => {
      const { pool } = openPool();
      const host = new FakeHost();
      const all: FakeWorker[] = [];
      const view = createStackView(host as unknown as HTMLElement, {
        pool,
        renderWorker: () => {
          const made = fakeRender();
          if (all.length >= 1) {
            const base = made.responder;
            made.responder = (message) => {
              if (message.kind !== "bind") base?.(message);
            };
          }
          all.push(made);
          return made as unknown as Worker;
        },
      });
      view.setStack(ENTRIES);
      await settle();
      const first = all[0] as FakeWorker;
      first.emit({ kind: "trap", code: 1 });
      await settle();
      const shown = view.show(0);
      await settle();
      const second = all[1] as FakeWorker;
      const released = view.release();
      await settle();
      expect(second.sent("release")).toHaveLength(0);
      second.emit({ kind: "ready", id: (second.sent("bind")[0] as Message).id, ok: true });
      expect(await released).toBe(0);
      expect(second.sent("release")).toHaveLength(1);
      expect(first.sent("release")).toHaveLength(0);
      view.destroy();
      expect((await shown).status).toBe("refused");
      expect(rejections).toEqual([]);
    });

    it("T then R: a trap reply settles a release in flight, and after the recovery a release reaches the new worker only", async () => {
      const w = await world();
      await showFetched(w, 0);
      const first = w.render();
      holdReleases(first);
      const released = w.view.release();
      await settle();
      expect(first.sent("release")).toHaveLength(1);
      first.emit({ kind: "trap", code: 1 });
      expect(await released).toBe(0);
      const shown = w.view.show(3);
      await settle();
      const posted = fetches(w.decode);
      answer(w, posted[posted.length - 1] as Message);
      expect((await shown).status).toBe("shown");
      const second = w.render();
      expect(second).not.toBe(first);
      expect(await w.view.releaseFrame(3)).toBe(true);
      expect(second.sent("release-frame")).toHaveLength(1);
      expect(first.sent("release-frame")).toHaveLength(0);
      expect(rejections).toEqual([]);
    });

    it("F and G: a builder that throws at once leaves both resolving nothing released", async () => {
      const { pool } = openPool();
      const host = new FakeHost();
      const view = createStackView(host as unknown as HTMLElement, {
        pool,
        renderWorker: () => {
          throw new Error("SecurityError: worker-src");
        },
      });
      // G: called synchronously in the one-microtask gap.
      view.setStack(ENTRIES);
      const inGap = [view.releaseFrame(0), view.release()] as const;
      await settle();
      // F: after the failure.
      expect(await view.releaseFrame(1)).toBe(false);
      expect(await view.release()).toBe(0);
      expect(await inGap[0]).toBe(false);
      expect(await inGap[1]).toBe(0);
      expect(rejections).toEqual([]);
    });

    it("F: a refused bind leaves both resolving nothing released", async () => {
      const { pool } = openPool();
      const host = new FakeHost();
      let render: FakeWorker | null = null;
      const view = createStackView(host as unknown as HTMLElement, {
        pool,
        renderWorker: () => {
          const made = fakeRender();
          made.responder = (message) => {
            if (message.kind === "bind") made.emit({ kind: "ready", id: message.id, ok: false, code: "refused" });
          };
          render = made;
          return made as unknown as Worker;
        },
      });
      view.setStack(ENTRIES);
      const pending = view.release();
      await settle();
      expect(await pending).toBe(0);
      expect(await view.releaseFrame(0)).toBe(false);
      expect((render as unknown as FakeWorker).sent("release")).toHaveLength(0);
      expect(rejections).toEqual([]);
    });

    it("D: a destroy with a release in flight settles it and dispatches nothing", async () => {
      const w = await world();
      await showFetched(w, 0);
      const render = w.render();
      holdReleases(render);
      const all = w.view.release();
      const one = w.view.releaseFrame(0);
      await settle();
      w.view.destroy();
      expect(await all).toBe(0);
      expect(await one).toBe(false);
      // A late reply from the ended worker reaches nothing.
      for (const message of [...render.sent("release"), ...render.sent("release-frame")]) {
        render.emit({ kind: "released", id: message.id, ok: true, count: 1 });
      }
      await settle();
      expect(w.host.named("error")).toEqual([]);
      expect(rejections).toEqual([]);
    });

    it("P: a closed pool leaves the render worker's cache to release", async () => {
      const w = await world();
      await showFetched(w, 0);
      w.pool.close();
      expect(await w.view.releaseFrame(0)).toBe(true);
      expect(await w.view.release()).toBe(0);
      expect(rejections).toEqual([]);
    });

    it("a release the render worker refuses resolves nothing released and keeps nothing it dropped", async () => {
      const w = await world();
      await showFetched(w, 0);
      await showFetched(w, 1);
      const render = w.render();
      render.responder = (message) => {
        if (message.kind === "release-frame" || message.kind === "release") {
          render.emit({ kind: "refused", id: message.id, code: "InvalidValue" });
        }
      };
      expect(await w.view.releaseFrame(0)).toBe(false);
      expect(await w.view.release()).toBe(0);
      expect(w.host.named("error")).toEqual([]);
      expect(rejections).toEqual([]);
    });
  });
});
