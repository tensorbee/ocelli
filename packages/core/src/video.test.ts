/**
 * The library video source against a scripted worker, in this realm.
 *
 * These tests derive from the plan, never from the implementation: the
 * worker is a fake that honours the protocol's own contract, so each case
 * asserts what the shell must do, not what the wasm does. The real canvas,
 * decoder and copy lifetime are the browser suite's, `../browser/video.mjs`,
 * which needs the built module and an H.264-capable Chrome.
 *
 * The schedule tests use vitest's fake timers, so the stream's own
 * presentation times are the only clock in the room.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { COMMAND_ID } from "./generated.js";
import { DicomwebClient, DicomwebError } from "./dicomweb.js";
import type { DicomwebCacheMode } from "./dicomweb.js";
import { loadVideo } from "./index.js";
import { OcelliError } from "./ocelli-error.js";
import * as optionsRegistry from "./options.js";
import {
  VIDEO_DICOMWEB_ENVELOPE_MAGIC,
  VIDEO_DICOMWEB_ENVELOPE_VERSION,
  VIDEO_DICOMWEB_HEADER_BYTES,
} from "./video-dicomweb.js";
import {
  VIDEO_ERROR_CODES,
  VIDEO_MPEG2_TRANSFER_SYNTAX_UIDS,
  VideoControlRefused,
  VideoError,
  VideoSource,
  readMetadata,
} from "./video.js";
import type { VideoPresentationChoice } from "./video.js";
import type { VideoDicomwebRequest, VideoSourceOptions, VideoStream } from "./video.js";
import type {
  VideoCanvasState,
  VideoWorkerCommand,
  VideoWorkerPresented,
  VideoWorkerPresentationSettled,
  VideoWorkerResponse,
  VideoWorkerShown,
} from "./video-protocol.js";

/**
 * The private encoder's one test seam: when enabled, the envelope encoder
 * refuses exactly once from inside the module mock, so the preparation
 * failure's own cleanup is reachable without a public response-injection
 * API. `calls` counts how many times the fault branch actually ran, which
 * is the proof the test reached the encoder rather than a transport
 * refusal. Every other export stays the actual implementation, so no other
 * test in this file observes the seam.
 */
const encoderFault = vi.hoisted(() => ({ enabled: false, calls: 0 }));

vi.mock("./video-dicomweb.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./video-dicomweb.js")>();
  const { OcelliError } = await import("./ocelli-error.js");
  return {
    ...actual,
    encodeVideoDicomwebEnvelope: (
      ...args: Parameters<typeof actual.encodeVideoDicomwebEnvelope>
    ) => {
      if (encoderFault.enabled) {
        encoderFault.calls += 1;
        throw new OcelliError("InvalidValue", "the spied video dicomweb encoder refused the response");
      }
      return actual.encodeVideoDicomwebEnvelope(...args);
    },
  };
});

/** One 60-frame stream's metadata, in the worker's own JSON form. */
function metadataJson(
  samples = 60,
  timescale: number | null = 25,
  pts = Array.from({ length: samples }, (_, index) => (timescale === null ? 0 : index)),
  codec: string | null = "avc1.640029",
): Uint8Array {
  // The presentation times are in the stream's own timescale, so 25 fps at
  // timescale 25 is one unit per frame: a 40 millisecond delta.
  return new TextEncoder().encode(
    JSON.stringify({
      samples,
      container: "mp4",
      codec,
      codedWidth: 64,
      codedHeight: 64,
      visibleWidth: 64,
      visibleHeight: 64,
      audio: false,
      interlaced: false,
      timescale,
      pts,
      colour: {
        matrix_coefficients: 1,
        full_range: false,
        code_point_source: "vui",
        range_source: "vui",
      },
    }),
  );
}

/**
 * A scripted worker honouring the protocol: records requests, answers each
 * with the outcome its table names, and can hold a show unanswered.
 */
type ScriptedResponse =
  | Exclude<
      VideoWorkerResponse,
      VideoWorkerShown | VideoWorkerPresented | VideoWorkerPresentationSettled
    >
  | (Omit<VideoWorkerShown, keyof VideoCanvasState> & Partial<VideoCanvasState>)
  | (Omit<VideoWorkerPresented, keyof VideoCanvasState> & Partial<VideoCanvasState>)
  | (Omit<VideoWorkerPresentationSettled, keyof VideoCanvasState> & Partial<VideoCanvasState>);

class FakeWorker {
  #canvasRevision = 0;
  #presentedIndex: number | null = null;
  readonly #heldCanvas = new Map<number, VideoCanvasState>();
  readonly requests: VideoWorkerCommand[] = [];
  /** Show outcomes by index; a missing entry is an ok show. */
  readonly outcomes = new Map<number, { ok: boolean; code?: number; error?: string }>();
  onmessage: ((event: MessageEvent<VideoWorkerResponse>) => void) | null = null;
  onerror: ((event: { message: string }) => void) | null = null;
  onmessageerror: (() => void) | null = null;
  released = 0;
  terminated = 0;
  /**
   * When set, the next open responds with this refusal instead of the ok
   * default, D3's ready-then-refusal control.
   */
  openRefusal: { code: number; error: string } | null = null;
  openMetadata = metadataJson();
  /**
   * The private resize acknowledgement outcome. The default acks every
   * resize as a changed extent that published; null leaves the resize
   * unanswered, and a test may set a refused or failed outcome, D2.
   */
  resizeOutcome: { ok: boolean; changed: boolean; error?: string } | { silent: true } | null = {
    ok: true,
    changed: true,
  };
  /** Resizes recorded and left unanswered while the outcome is silent. */
  readonly heldResizes: Extract<VideoWorkerCommand, { type: "resize" }>[] = [];
  /**
   * Presentation requests are recorded and left unanswered, so a test
   * delivers the replies itself, out of order and with explicit canvas
   * snapshots, the delayed-reply and fence controls' own instrument.
   */
  readonly heldPresentations: Extract<VideoWorkerCommand, { type: "presentation" }>[] = [];
  /**
   * The transfer list every postMessage carried, parallel to `requests`.
   * The presentation batch is the one request whose buffer transfers.
   */
  transferLists: Transferable[][] = [];
  /**
   * Opens are recorded and left unanswered while this is set, so a test
   * can complete them out of order, D2's reverse-candidate control.
   */
  holdOpens = false;
  readonly heldOpens: Extract<VideoWorkerCommand, { type: "open" }>[] = [];
  /**
   * The fake worker's own accepted source epoch, the worker-side analogue
   * of the production worker's state. Shows and resizes are qualified
   * against it: a stale epoch is refused before any selection, and a
   * stale resize's acknowledgement stamps this epoch, not the request's.
   * Tests move it to simulate the install-to-delivery adoption gap.
   */
  workerAcceptedEpoch = 1;
  #held: Extract<VideoWorkerCommand, { type: "show" }> | null = null;
  #listeners = new Map<string, ((event: unknown) => void)[]>();

  terminate(): void {
    this.terminated += 1;
  }

  /** Worker death, through the handler the source itself installs. */
  fail(message: string): void {
    this.onerror?.({ message });
    for (const listener of this.#listeners.get("error") ?? []) {
      listener({ message });
    }
  }

  addEventListener(type: string, listener: (event: unknown) => void): void {
    const list = this.#listeners.get(type) ?? [];
    list.push(listener);
    this.#listeners.set(type, list);
  }

  removeEventListener(type: string, listener: (event: unknown) => void): void {
    const list = this.#listeners.get(type) ?? [];
    const at = list.indexOf(listener);
    if (at >= 0) {
      list.splice(at, 1);
    }
  }

  /** How many listeners of one type the fake currently holds. */
  listenerCount(type: string): number {
    return this.#listeners.get(type)?.length ?? 0;
  }

  postMessage(request: VideoWorkerCommand, transfer?: Transferable[]): void {
    this.requests.push(request);
    this.transferLists.push(transfer ?? []);
    if (request.type === "start") {
      this.respond({ type: "ready", version: "0.1.0", device: [64, 64] });
      return;
    }
    if (request.type === "open") {
      if (this.holdOpens) {
        this.heldOpens.push(request);
        return;
      }
      if (this.openRefusal !== null) {
        this.respond({
          type: "opened",
          id: request.id,
          intent: request.intent,
          ok: false,
          code: this.openRefusal.code,
          error: this.openRefusal.error,
        });
        return;
      }
      this.respond({
        type: "opened",
        id: request.id,
        intent: request.intent,
        ok: true,
        epoch: 1,
        metadata: this.openMetadata,
      });
      return;
    }
    if (request.type === "resize") {
      // The private acknowledgement echoes the request's own identity.
      if (this.resizeOutcome === null) {
        return;
      }
      if ("silent" in this.resizeOutcome) {
        this.heldResizes.push(request);
        this.#canvasRevision += 1;
        this.#presentedIndex = null;
        this.#heldCanvas.set(request.geometry, {
          canvasRevision: this.#canvasRevision, presentedIndex: null,
        });
        return;
      }
      this.respond({
        type: "presented",
        // The acknowledgement stamps the worker's actual accepted epoch,
        // never an echo of the request, so a stale resize's own result
        // cannot read as the new source's.
        epoch: this.workerAcceptedEpoch,
        geometry: request.geometry,
        ok: this.resizeOutcome.ok,
        changed: this.resizeOutcome.changed,
        ...(this.resizeOutcome.error === undefined ? {} : { error: this.resizeOutcome.error }),
      });
      return;
    }
    if (request.type === "show") {
      // The worker's own source qualification, D1's command rule: a show
      // whose epoch differs from the worker's actual accepted epoch is
      // refused before any selection, decode or state change.
      if (request.epoch !== this.workerAcceptedEpoch) {
        this.respond({
          type: "shown",
          id: request.id,
          index: request.index,
          ok: false,
          code: 16,
          error: "the frame belongs to a source that is no longer the accepted one",
          events: null,
        });
        return;
      }
      // The protocol's own supersession, D4: a second concurrent show
      // settles the first with its named refusal rather than dropping it.
      if (this.#held !== null) {
        const first = this.#held;
        this.#held = null;
        this.respond({
          type: "shown",
          id: first.id,
          index: first.index,
          ok: false,
          code: 16,
          error: "a later frame was requested before this one arrived",
          events: null,
        });
      }
      if (this.outcomes.has(request.index)) {
        // Held, until the test answers it by index.
        this.#held = request;
        return;
      }
      this.respond({ type: "shown", id: request.id, index: request.index, ok: true, events: null });
      return;
    }
    if (request.type === "release") {
      this.released += 1;
    }
    if (request.type === "presentation") {
      this.heldPresentations.push(request);
    }
  }

  answer(index: number, events: ArrayBuffer | null = null, publication?: { canvasRevision: number; presentedIndex: number | null }): void {
    const request = this.#held;
    if (request === null || request.index !== index) {
      throw new Error(`no held show for ${index}`);
    }
    this.#held = null;
    const outcome = this.outcomes.get(index) ?? { ok: true };
    const response: ScriptedResponse = {
      type: "shown",
      id: request.id,
      index,
      ok: outcome.ok,
      ...(outcome.code === undefined ? {} : { code: outcome.code }),
      ...(outcome.error === undefined ? {} : { error: outcome.error }),
      events,
      ...publication,
    };
    this.respond(response);
  }

  respond(response: ScriptedResponse): void {
    if (response.type === "opened" && response.ok) {
      this.#canvasRevision += 1;
      this.#presentedIndex = null;
    }
    let delivered: VideoWorkerResponse;
    if (response.type === "shown" || response.type === "presented" || response.type === "presentationSettled") {
      let snapshot = response.canvasRevision === undefined ? undefined : {
        canvasRevision: response.canvasRevision,
        presentedIndex: response.presentedIndex ?? null,
      };
      if (snapshot === undefined && response.type === "presented") {
        snapshot = this.#heldCanvas.get(response.geometry);
      }
      if (snapshot === undefined && response.type === "presentationSettled") {
        // The real worker's own snapshot discipline: an accepted batch
        // always advances the revision at least once, the logical
        // invalidation, and claims no index without a confirmed repaint.
        // A refusal changes nothing.
        if (response.ok) {
          this.#canvasRevision += 1;
          this.#presentedIndex = null;
        }
        snapshot = { canvasRevision: this.#canvasRevision, presentedIndex: this.#presentedIndex };
      }
      if (snapshot === undefined) {
        if (response.type === "shown" && response.ok) {
          this.#canvasRevision += 1;
          this.#presentedIndex = response.index;
        } else if (response.type === "presented" && response.changed) {
          this.#canvasRevision += 1;
          if (!response.ok) this.#presentedIndex = null;
        }
        snapshot = { canvasRevision: this.#canvasRevision, presentedIndex: this.#presentedIndex };
      }
      if (snapshot.canvasRevision >= this.#canvasRevision) {
        this.#canvasRevision = snapshot.canvasRevision;
        this.#presentedIndex = snapshot.presentedIndex;
      }
      delivered = { ...response, ...snapshot };
    } else {
      delivered = response;
    }
    this.onmessage?.(new MessageEvent("message", { data: delivered }));
    for (const listener of this.#listeners.get("message") ?? []) {
      listener(new MessageEvent("message", { data: delivered }));
    }
  }
}

/** The requests of one kind a test's worker has recorded. */
function worker_requests_of(worker: FakeWorker, kind: "open" | "show"): unknown[] {
  return worker.requests.filter((request) => request.type === kind);
}

function source(worker: FakeWorker): VideoSource {
  return new VideoSource(worker as unknown as Worker, false);
}

const STREAM = { uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([1, 2, 3]) };
/** A three-sample and a seven-sample stream for the replacement controls. */
const THREE_STREAM = { uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([1]) };
const SEVEN_STREAM = { uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([2]) };

async function opened(worker: FakeWorker = new FakeWorker()): Promise<VideoSource> {
  const video = source(worker);
  await video.open(STREAM);
  return video;
}

/** A drained ring of one presented event, the copy's own layout. */
function presentedRing(generation = 3): ArrayBuffer {
  // `copy_pending` writes head = the pending count and tail = 0, so the
  // events are a linear prefix after the 16-byte header.
  const buffer = new ArrayBuffer(16 + 48);
  const view = new DataView(buffer);
  view.setUint32(0, 1, true); // head: the pending count the copy carries
  view.setUint32(4, 0, true); // tail: zero in a copy
  view.setUint32(8, 4, true); // capacity
  view.setUint32(12, 0, true); // dropped
  const at = 16;
  view.setUint32(at + 0, 6, true); // kind: presented
  view.setUint32(at + 4, 1, true); // viewport
  view.setBigUint64(at + 8, 7n, true); // seq
  view.setUint32(at + 16, generation, true);
  view.setUint32(at + 20, 64, true); // drawnWidth
  view.setUint32(at + 24, 64, true); // drawnHeight
  view.setUint32(at + 28, 0, true); // flags
  return buffer;
}

/**
 * The public refusal catalogue's own contract. The values are the plan's,
 * not the implementation's: codes 1 to 19 keep their named meanings and
 * the Part 10 instance refusal is 20. Literal and type membership of the
 * named value are validated separately through the built public
 * declarations, by a compiled consumer of them.
 */
describe("VIDEO_ERROR_CODES, the public refusal catalogue", () => {
  it("names the Part 10 instance refusal 20 beside every earlier code", () => {
    expect(VIDEO_ERROR_CODES.Instance).toBe(20);
    expect(VIDEO_ERROR_CODES.NotVideoTransferSyntax).toBe(1);
    expect(VIDEO_ERROR_CODES.Demux).toBe(2);
    expect(VIDEO_ERROR_CODES.Mpeg2).toBe(3);
    expect(VIDEO_ERROR_CODES.CodedSize).toBe(4);
    expect(VIDEO_ERROR_CODES.Colour).toBe(5);
    expect(VIDEO_ERROR_CODES.BitsStored).toBe(6);
    expect(VIDEO_ERROR_CODES.Format).toBe(7);
    expect(VIDEO_ERROR_CODES.Unsupported).toBe(8);
    expect(VIDEO_ERROR_CODES.Decoder).toBe(9);
    expect(VIDEO_ERROR_CODES.OutOfRange).toBe(10);
    expect(VIDEO_ERROR_CODES.NoRandomAccess).toBe(11);
    expect(VIDEO_ERROR_CODES.NoParameterSets).toBe(12);
    expect(VIDEO_ERROR_CODES.Ticket).toBe(13);
    expect(VIDEO_ERROR_CODES.Busy).toBe(14);
    expect(VIDEO_ERROR_CODES.Commit).toBe(15);
    expect(VIDEO_ERROR_CODES.Superseded).toBe(16);
    expect(VIDEO_ERROR_CODES.Released).toBe(17);
    expect(VIDEO_ERROR_CODES.NoStartBeforeRasl).toBe(18);
    expect(VIDEO_ERROR_CODES.NoOutput).toBe(19);
  });

  it("carries exactly the twenty-four distinct codes 1 to 24, none renumbered", () => {
    const values = Object.values(VIDEO_ERROR_CODES);
    expect(values).toHaveLength(24);
    expect(new Set(values).size).toBe(24);
    expect([...values].sort((a, b) => a - b)).toEqual(
      Array.from({ length: 24 }, (_, index) => index + 1),
    );
  });
});

describe("VIDEO_MPEG2_TRANSFER_SYNTAX_UIDS, the shell's MPEG-2 list", () => {
  it("holds exactly the four MPEG-2 transfer syntax UIDs, none more and none fewer", () => {
    expect([...VIDEO_MPEG2_TRANSFER_SYNTAX_UIDS]).toEqual([
      "1.2.840.10008.1.2.4.100",
      "1.2.840.10008.1.2.4.100.1",
      "1.2.840.10008.1.2.4.101",
      "1.2.840.10008.1.2.4.101.1",
    ]);
  });
});

describe("readMetadata", () => {
  it("reads the worker's JSON with the presentation times frozen", () => {
    const metadata = readMetadata(metadataJson());
    expect(metadata.samples).toBe(60);
    expect(metadata.pts).toEqual(Array.from({ length: 60 }, (_, index) => index));
    expect(metadata.colour?.matrix_coefficients).toBe(1);
    expect(() => (metadata.pts as number[]).push(99)).toThrow();
  });

  it("keeps an absent timescale and colour absent, never a default", () => {
    const metadata = readMetadata(metadataJson(3, null));
    expect(metadata.timescale).toBeNull();
    expect(metadata.pts).toEqual([0, 0, 0]);
  });

  it("carries the stream's own timescale beside its presentation times", () => {
    const metadata = readMetadata(metadataJson());
    expect(metadata.timescale).toBe(25);
    expect(metadata.pts[1]).toBe(1);
  });

  it("carries the worker's photometric when the module names one, and stays absent when it does not", () => {
    const named = new TextEncoder().encode(
      JSON.stringify({
        samples: 12,
        container: "mp4",
        codec: "mp2v",
        codedWidth: 64,
        codedHeight: 64,
        visibleWidth: 64,
        visibleHeight: 64,
        audio: false,
        interlaced: false,
        timescale: 25,
        pts: [0, 1, 2],
        photometric: "MONOCHROME2",
        colour: null,
      }),
    );
    expect(readMetadata(named).photometric).toBe("MONOCHROME2");
    // An older module's JSON carries no photometric at all, and the field
    // is optional, so the read stays a pass-through and never invents one.
    expect(readMetadata(metadataJson()).photometric).toBeUndefined();
  });

  it("refuses a photometric the shell does not name, by name", () => {
    const forged = new TextEncoder().encode(
      JSON.stringify({
        samples: 12,
        container: "mp4",
        codec: "mp2v",
        codedWidth: 64,
        codedHeight: 64,
        visibleWidth: 64,
        visibleHeight: 64,
        audio: false,
        interlaced: false,
        timescale: 25,
        pts: [0, 1, 2],
        photometric: "RGB",
        colour: null,
      }),
    );
    expect(() => readMetadata(forged)).toThrow(TypeError);
    expect(() => readMetadata(forged)).toThrow(
      "the video metadata's photometric is neither MONOCHROME2 nor YBR_PARTIAL_420",
    );
  });
});

describe("open", () => {
  it("hands the exact stream to the worker and reads the metadata back", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    await video.open({ uid: "1.2.840.10008.1.2.4.107", bitsStored: 10, bytes: new Uint8Array([9]) });
    const open = worker.requests.find((request) => request.type === "open");
    expect(open).toMatchObject({
      type: "open",
      input: { kind: "stream", uid: "1.2.840.10008.1.2.4.107", bitsStored: 10 },
    });
    expect(video.metadata?.samples).toBe(60);
    expect(video.samples).toBe(60);
  });

  it("refuses an MPEG-2 stream by name on a source whose worker is not the MPEG-2 module", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    await expect(
      video.open({ uid: "1.2.840.10008.1.2.4.100", bitsStored: 8, bytes: new Uint8Array([1]) }),
    ).rejects.toMatchObject({ name: "VideoControlRefused", control: "mpeg2ModuleUrl" });
    expect(worker.requests).toEqual([]);
  });

  it("posts an MPEG-2 stream on a source the load started with the MPEG-2 module", async () => {
    const worker = new FakeWorker();
    const video = new VideoSource(worker as unknown as Worker, false, "mpeg2");
    await video.open({ uid: "1.2.840.10008.1.2.4.100", bitsStored: 8, bytes: new Uint8Array([1]) });
    const open = worker.requests.find((request) => request.type === "open");
    expect(open).toMatchObject({
      type: "open",
      input: { kind: "stream", uid: "1.2.840.10008.1.2.4.100", bitsStored: 8 },
    });
  });

  it("surfaces the worker's refusal by code and sentence, verbatim", async () => {
    const worker = new FakeWorker();
    // The source's worker runs the MPEG-2 module, so the MPEG-2 stream's
    // open posts and the fake's refusal reaches the verbatim pass-through
    // this test proves. A plain source refuses that stream by name before
    // any post, which the open describe's own refusal test covers.
    const video = new VideoSource(worker as unknown as Worker, false, "mpeg2");
    const errors: string[] = [];
    video.onError((event) => errors.push(event.message));
    // The fake refuses every open with the MPEG-2 sentence the Rust open
    // itself names, so the shell must carry it verbatim and add nothing.
    const originalPost = worker.postMessage.bind(worker);
    worker.postMessage = (request: VideoWorkerCommand) => {
      worker.requests.push(request);
      if (request.type === "open") {
        worker.respond({
          type: "opened",
          id: request.id,
          intent: request.intent,
          ok: false,
          code: 3,
          error:
            "the MPEG-2 decoder refused the stream or frame",
        });
        return;
      }
      if (request.type === "start") {
        worker.respond({ type: "ready", version: "0.1.0", device: [64, 64] });
        return;
      }
      originalPost(request);
    };
    await expect(video.open({ uid: "1.2.840.10008.1.2.4.100", bitsStored: 8, bytes: new Uint8Array([1]) }))
      .rejects.toMatchObject({
        code: VIDEO_ERROR_CODES.Mpeg2,
        message: expect.stringContaining("the MPEG-2 decoder refused"),
      });
    expect(errors).toEqual([
      "the MPEG-2 decoder refused the stream or frame",
    ]);
  });
});

describe("setFrame, the exact sample index", () => {
  it("sends the index and reports the shown frame", async () => {
    const video = await opened();
    await video.setFrame(41);
    expect(video.shownIndex).toBe(41);
  });

  it("answers a repeated request for the shown frame without a second show", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    await video.setFrame(7);
    const afterFirst = worker.requests.filter((request) => request.type === "show").length;
    await video.setFrame(7);
    const afterSecond = worker.requests.filter((request) => request.type === "show").length;
    expect(afterFirst).toBe(1);
    expect(afterSecond).toBe(1);
  });

  it("refuses an index outside the table by name before the worker", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    await expect(video.setFrame(60)).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.OutOfRange });
    await expect(video.setFrame(-1)).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.OutOfRange });
    expect(worker.requests.filter((request) => request.type === "show")).toHaveLength(0);
  });

  it("reports a refused show by code, keeps the last frame and offers the retry", async () => {
    const worker = new FakeWorker();
    worker.outcomes.set(12, { ok: false, code: VIDEO_ERROR_CODES.Unsupported, error: "the browser reports no decoder for this video's configuration" });
    const video = await opened(worker);
    const errors: { code: number; index?: number }[] = [];
    video.onError((event) => {
      if (event.index === undefined) {
        errors.push({ code: event.code });
      } else {
        errors.push({ code: event.code, index: event.index });
      }
    });
    await expect(video.setFrame(5)).resolves.toBeUndefined();
    const refused = video.setFrame(12);
    worker.answer(12);
    await expect(refused).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Unsupported });
    expect(errors).toEqual([{ code: VIDEO_ERROR_CODES.Unsupported, index: 12 }]);
    // The last visible frame is the one before the refusal.
    expect(video.shownIndex).toBe(5);
    expect(video.lastRefused).toBe(12);
    worker.outcomes.delete(12);
    await expect(video.retry()).resolves.toBeUndefined();
    expect(video.shownIndex).toBe(12);
    expect(video.lastRefused).toBeNull();
  });

  it("refuses a retry with nothing refused", async () => {
    const video = await opened();
    await expect(video.retry()).rejects.toMatchObject({ code: 0 });
  });

  it("supersedes a pending seek by generation: the older promise refuses, the newer shows", async () => {
    const worker = new FakeWorker();
    worker.outcomes.set(5, { ok: true });
    const video = await opened(worker);
    await video.setFrame(2);
    const older = video.setFrame(5);
    const newer = video.setFrame(9);
    await expect(older).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Superseded });
    await expect(newer).resolves.toBeUndefined();
    expect(video.shownIndex).toBe(9);
    worker.outcomes.delete(5);
  });

  it("retires a conflicting pending seek even when returning to the shown frame", async () => {
    // D1: show 0, hold a seek to 3, then choose 0 again. The return to the
    // visible frame is the latest intent. It may not resolve locally while
    // a conflicting choice is outstanding, or the late 3 would win.
    const worker = new FakeWorker();
    worker.outcomes.set(3, { ok: true });
    const video = await opened(worker);
    await video.setFrame(0);
    const pending = video.setFrame(3);
    // The matcher attaches before the superseding post, so the refused
    // 3 settles inside the post and never reads as an unhandled rejection.
    const retired = expect(pending).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Superseded });
    const back = video.setFrame(0);
    const shows = worker.requests.filter((request) => request.type === "show");
    expect(shows).toHaveLength(3);
    expect(shows[2]).toMatchObject({ type: "show", index: 0 });
    // The fake holds no outcome for 0, so the superseding show is answered
    // ok the moment it is posted.
    await expect(back).resolves.toBeUndefined();
    await retired;
    expect(video.shownIndex).toBe(0);
    worker.outcomes.delete(3);
  });

  it("delivers the drained ring events beside the frame", async () => {
    const worker = new FakeWorker();
    worker.outcomes.set(3, { ok: true });
    const video = await opened(worker);
    const seen: number[][][] = [];
    video.onEvents((named) => seen.push(named.map((event) => (event.name === "frame.presented" ? [event.payload.generation] : [-1]))));
    const shown = video.setFrame(3);
    worker.answer(3, presentedRing(9));
    await shown;
    expect(seen).toEqual([[[9]]]);
    expect(video.shownIndex).toBe(3);
    worker.outcomes.delete(3);
  });
});

describe("open identity across replacements, D2", () => {
  it("clears the shown-index claim, so the same index is requested again", async () => {
    // The replacement's same numeric index names different images: the
    // previous source's frame can never satisfy it.
    const worker = new FakeWorker();
    const video = source(worker);
    await video.open(THREE_STREAM);
    await video.setFrame(5);
    await video.open(SEVEN_STREAM);
    expect(video.shownIndex).toBeNull();
    await video.setFrame(5);
    const shows = worker.requests.filter((request) => request.type === "show");
    expect(shows).toHaveLength(2);
    expect(shows[1]).toMatchObject({ type: "show", index: 5 });
  });

  it("adopts the newest accepted candidate and settles an older one without adoption", async () => {
    const worker = new FakeWorker();
    worker.holdOpens = true;
    const video = source(worker);
    const older = video.open(THREE_STREAM);
    const newer = video.open(SEVEN_STREAM);
    // The newer candidate answers first and installs.
    const newerId = worker.heldOpens[1]?.id;
    expect(newerId).toBeDefined();
    worker.respond({ type: "opened", id: newerId as number, intent: worker.heldOpens.find((request) => request.id === newerId)?.intent as number, epoch: 1, ok: true, metadata: metadataJson(7) });
    await newer;
    // The older candidate completes last: its own acceptance is real, so
    // its own promise resolves successfully, and it adopts nothing. The
    // newest logical request never suppresses an actual acceptance, and
    // the last accepted source stays the newer one.
    const olderId = worker.heldOpens[0]?.id;
    worker.respond({ type: "opened", id: olderId as number, intent: worker.heldOpens.find((request) => request.id === olderId)?.intent as number, epoch: 1, ok: true, metadata: metadataJson(3) });
    await older;
    expect(video.samples).toBe(7);
  });

  it("keeps the new source unshown when an old show refuses across the replacement", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    await video.open(THREE_STREAM);
    await video.setFrame(0);
    // The old show refuses the way the provider's own replacement does:
    // by name, superseded.
    worker.outcomes.set(3, {
      ok: false,
      code: VIDEO_ERROR_CODES.Superseded,
      error: "a later frame was requested before this one arrived",
    });
    const stale = video.setFrame(3);
    const refused = expect(stale).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Superseded });
    worker.holdOpens = true;
    const replaced = video.open(SEVEN_STREAM);
    const replacedId = worker.heldOpens[0]?.id;
    expect(replacedId).toBeDefined();
    worker.respond({ type: "opened", id: replacedId as number, intent: worker.heldOpens.find((request) => request.id === replacedId)?.intent as number, epoch: 1, ok: true, metadata: metadataJson(7) });
    await replaced;
    // The old show's response arrives against the old epoch and must not
    // mark the new source, whose own frame is not shown yet.
    worker.answer(3);
    await refused;
    expect(video.shownIndex).toBeNull();
    expect(video.samples).toBe(7);
    worker.outcomes.delete(3);
  });

  it("keeps the accepted source on a refused replacement", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    await video.open(THREE_STREAM);
    await video.setFrame(5);
    const originalPost = worker.postMessage.bind(worker);
    worker.postMessage = (request: VideoWorkerCommand) => {
      if (request.type === "open") {
        worker.requests.push(request);
        worker.respond({
          type: "opened",
          id: request.id,
          intent: request.intent,
          ok: false,
          code: VIDEO_ERROR_CODES.Mpeg2,
          error: "the MPEG-2 decoder refused the stream or frame",
        });
        return;
      }
      originalPost(request);
    };
    await expect(video.open(SEVEN_STREAM)).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Mpeg2 });
    worker.postMessage = originalPost;
    // The accepted source stands: its metadata, its shown frame and its
    // refusals all still answer, and its schedule is still startable. A
    // failed source would refuse play by name, D2.
    expect(video.samples).toBe(60);
    expect(video.shownIndex).toBe(5);
    await video.setFrame(6);
    expect(video.shownIndex).toBe(6);
    video.play();
    expect(video.playing).toBe(true);
    video.pause();
  });
});

describe("the accepted presentation claim, D2", () => {
  function showIndexes(worker: FakeWorker): (number | undefined)[] {
    return worker.requests
      .filter((request) => request.type === "show")
      .map((request) => (request as { index: number }).index);
  }

  it("retries the same frame request after a failed changed resize", async () => {
    // D2: show 5, a changed resize whose publication fails, then the
    // identical request. The failed publication cleared the bitmap, so
    // the duplicate fast path cannot answer and the request must be
    // issued: the worker answers it from the held frame and republishes.
    const worker = new FakeWorker();
    const video = await opened(worker);
    await video.setFrame(5);
    worker.resizeOutcome = { ok: false, changed: true, error: "canvas blit failed" };
    video.resize(64, 64, 2);
    await video.setFrame(5);
    expect(showIndexes(worker)).toEqual([5, 5]);
    worker.resizeOutcome = { ok: true, changed: true };
  });

  it("retries the same frame request while a resize is unresolved", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    await video.setFrame(5);
    // The resize is left unanswered: the bitmap's acceptance is unknown.
    worker.resizeOutcome = { silent: true };
    video.resize(64, 64, 2);
    await video.setFrame(5);
    expect(showIndexes(worker)).toEqual([5, 5]);
    worker.resizeOutcome = { ok: true, changed: true };
  });

  it("keeps the duplicate no-op after a changed resize that published", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    await video.setFrame(5);
    await video.setFrame(9);
    video.resize(64, 64, 2);
    await video.setFrame(9);
    // The resize republished the committed sample 9, so the duplicate of
    // the shown frame is the accepted presentation and moves nothing.
    expect(showIndexes(worker)).toEqual([5, 9]);
  });

  it("retains the claim across an unchanged resize that succeeded", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    await video.setFrame(5);
    worker.resizeOutcome = { ok: true, changed: false };
    video.resize(64, 64, 1);
    await video.setFrame(5);
    // The unchanged resize never touched the bitmap, so the valid
    // presentation stands and the duplicate answers locally.
    expect(showIndexes(worker)).toEqual([5]);
    worker.resizeOutcome = { ok: true, changed: true };
  });

  it("retains the claim across a refused resize", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    await video.setFrame(5);
    worker.resizeOutcome = { ok: false, changed: false, error: "canvas bitmap and cpu extent disagree" };
    video.resize(48, 48, 0);
    await video.setFrame(5);
    // A refused resize changed nothing: the bound extent and the valid
    // presentation stand.
    expect(showIndexes(worker)).toEqual([5]);
    worker.resizeOutcome = { ok: true, changed: true };
  });

  it("names the failed publication on the error listeners", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    await video.setFrame(5);
    const errors: string[] = [];
    video.onError((event) => errors.push(event.message));
    worker.resizeOutcome = { ok: false, changed: true, error: "canvas blit failed" };
    video.resize(64, 64, 2);
    expect(errors).toEqual(["canvas blit failed"]);
    worker.resizeOutcome = { ok: true, changed: true };
  });

  it("ignores a late presented result after a newer show", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    await video.setFrame(5);
    // The resize is held unanswered while a newer show is issued and
    // accepted: the show's own response establishes the claim.
    worker.resizeOutcome = { silent: true };
    video.resize(64, 64, 2);
    await video.setFrame(9);
    expect(video.shownIndex).toBe(9);
    // The held resize's failure arrives late: it is stale by
    // presentation intent and must not clear the newer claim.
    worker.resizeOutcome = { ok: false, changed: true, error: "canvas blit failed" };
    const held = worker.heldResizes[0]!;
    worker.respond({
      type: "presented",
      epoch: held.epoch,
      geometry: held.geometry,
      ok: false,
      changed: true,
      error: "canvas blit failed",
    });
    worker.resizeOutcome = { ok: true, changed: true };
    // The stale geometry's lifecycle was superseded by the newer show's
    // own publication: the failed snapshot carries no newer revision than
    // the show's, so the claim stands and the duplicate answers locally.
    await video.setFrame(9);
    expect(showIndexes(worker)).toEqual([5, 9]);
    expect(video.shownIndex).toBe(9);
  });

  it("a failed changed publication under the shell's own epoch issues an identical retry", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    await video.setFrame(5);
    // A changed resize whose publication failed: the bitmap was cleared
    // and the redrew refused, so the accepted claim is gone and the
    // identical request must be issued.
    worker.resizeOutcome = { ok: false, changed: true, error: "canvas blit failed" };
    video.resize(64, 64, 2);
    expect(video.shownIndex).toBe(5);
    const issued = video.setFrame(5);
    const shows = worker.requests.filter((request) => request.type === "show");
    expect(shows.length).toBeGreaterThanOrEqual(2);
    worker.resizeOutcome = { ok: true, changed: true };
    await issued;
    expect(video.shownIndex).toBe(5);
  });

  it("ignores a presented result after close", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    await video.setFrame(5);
    worker.resizeOutcome = { silent: true };
    video.resize(64, 64, 2);
    video.close();
    worker.resizeOutcome = { ok: true, changed: true };
    await expect(video.setFrame(0)).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Released });
  });
});

describe("the frame range across replacements, D3", () => {
  it("resets the range to the whole table on a successful shorter replacement", async () => {
    vi.useFakeTimers();
    const worker = new FakeWorker();
    const video = source(worker);
    await video.open(THREE_STREAM);
    video.setFrameRange([50, 59]);
    worker.holdOpens = true;
    const replaced = video.open(THREE_STREAM);
    const replacedId = worker.heldOpens[0]?.id;
    worker.respond({ type: "opened", id: replacedId as number, intent: worker.heldOpens.find((request) => request.id === replacedId)?.intent as number, epoch: 1, ok: true, metadata: metadataJson(3) });
    await replaced;
    worker.holdOpens = false;
    // The inherited range is invalid for a seven-sample table: the
    // replacement's own whole table is the range, and play presents.
    expect(video.frameRange).toBeNull();
    video.play();
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(0);
    vi.useRealTimers();
  });

  it("resets the range on a successful longer replacement", async () => {
    vi.useFakeTimers();
    const worker = new FakeWorker();
    const video = source(worker);
    await video.open(THREE_STREAM);
    video.setFrameRange([0, 2]);
    worker.holdOpens = true;
    const replaced = video.open(SEVEN_STREAM);
    const replacedId = worker.heldOpens[0]?.id;
    worker.respond({ type: "opened", id: replacedId as number, intent: worker.heldOpens.find((request) => request.id === replacedId)?.intent as number, epoch: 1, ok: true, metadata: metadataJson(60) });
    await replaced;
    worker.holdOpens = false;
    expect(video.frameRange).toBeNull();
    video.play();
    await vi.advanceTimersByTimeAsync(41);
    await vi.advanceTimersByTimeAsync(0);
    // The wider table plays past the old range's own end.
    expect(video.shownIndex).toBe(1);
    vi.useRealTimers();
  });

  it("retains the range when a replacement is refused", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    worker.holdOpens = true;
    const first = video.open(THREE_STREAM);
    const firstId = worker.heldOpens[0]?.id;
    worker.respond({ type: "opened", id: firstId as number, intent: worker.heldOpens.find((request) => request.id === firstId)?.intent as number, epoch: 1, ok: true, metadata: metadataJson(3) });
    await first;
    worker.holdOpens = false;
    video.setFrameRange([0, 2]);
    const originalPost = worker.postMessage.bind(worker);
    worker.postMessage = (request: VideoWorkerCommand) => {
      if (request.type === "open") {
        worker.requests.push(request);
        worker.respond({
          type: "opened",
          id: request.id,
          intent: request.intent,
          ok: false,
          code: VIDEO_ERROR_CODES.Mpeg2,
          error: "the MPEG-2 decoder refused the stream or frame",
        });
        return;
      }
      originalPost(request);
    };
    await expect(video.open(SEVEN_STREAM))
      .rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Mpeg2 });
    worker.postMessage = originalPost;
    // The accepted source and its range stand.
    expect(video.frameRange).toEqual([0, 2]);
    expect(video.samples).toBe(3);
  });

  it("retires a running schedule on the replacement and plays the new table", async () => {
    vi.useFakeTimers();
    const worker = new FakeWorker();
    const video = source(worker);
    await video.open({ uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([1]) });
    video.setFrameRange([10, 20]);
    video.play();
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(10);
    worker.holdOpens = true;
    const replaced = video.open(THREE_STREAM);
    const replacedId = worker.heldOpens[0]?.id;
    worker.respond({ type: "opened", id: replacedId as number, intent: worker.heldOpens.find((request) => request.id === replacedId)?.intent as number, epoch: 1, ok: true, metadata: metadataJson(3) });
    await replaced;
    worker.holdOpens = false;
    // The running schedule was retired with the old source; the new
    // table plays from its own start under the reset range.
    expect(video.playing).toBe(false);
    video.play();
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(0);
    vi.useRealTimers();
  });
});

describe("obsolete responses settle their own requests only, S1", () => {
  it("settles an old successful show without claiming or emitting for the current source", async () => {
    const worker = new FakeWorker();
    worker.outcomes.set(3, { ok: true });
    const video = source(worker);
    await video.open(THREE_STREAM);
    const stale = video.setFrame(3);
    const settled = expect(stale).resolves.toBeUndefined();
    const frames: number[] = [];
    const rings: number[][] = [];
    video.onFrame((event) => frames.push(event.index));
    video.onEvents((named) => rings.push(named.map((event) => (event.name === "frame.presented" ? event.payload.generation : -1))));
    worker.holdOpens = true;
    const replaced = video.open(SEVEN_STREAM);
    const replacedId = worker.heldOpens[0]?.id;
    worker.respond({ type: "opened", id: replacedId as number, intent: worker.heldOpens.find((request) => request.id === replacedId)?.intent as number, epoch: 1, ok: true, metadata: metadataJson(7) });
    await replaced;
    worker.holdOpens = false;
    // The replacement retires the outstanding show; its own response
    // arrives afterwards and settles it, but claims and emits nothing
    // for the current source.
    worker.answer(3);
    await settled;
    expect(video.shownIndex).toBeNull();
    expect(frames).toEqual([]);
    expect(rings).toEqual([]);
  });

  it("settles an old refused show without emitting for the current source", async () => {
    const worker = new FakeWorker();
    worker.outcomes.set(3, { ok: false, code: VIDEO_ERROR_CODES.OutOfRange, error: "refused" });
    const video = source(worker);
    await video.open(THREE_STREAM);
    const stale = video.setFrame(3);
    const settled = expect(stale).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.OutOfRange });
    const errors: number[] = [];
    video.onError((event) => errors.push(event.code));
    worker.holdOpens = true;
    const replaced = video.open(SEVEN_STREAM);
    const replacedId = worker.heldOpens[0]?.id;
    worker.respond({ type: "opened", id: replacedId as number, intent: worker.heldOpens.find((request) => request.id === replacedId)?.intent as number, epoch: 1, ok: true, metadata: metadataJson(7) });
    await replaced;
    worker.holdOpens = false;
    worker.answer(3);
    await settled;
    expect(errors).toEqual([]);
  });
});

describe("the frame choice survives a resize, D1", () => {
  function showIndexes(worker: FakeWorker): (number | undefined)[] {
    return worker.requests
      .filter((request) => request.type === "show")
      .map((request) => (request as { index: number }).index);
  }

  it("does not retire a pending frame choice, whose own success then claims and emits", async () => {
    // D1's real-provider sequence in the shell's own contract: frame 0 is
    // shown, frame 5's copy is held in flight, an unchanged resize is
    // acknowledged, and the held copy then releases. The resize selects
    // no sample, so it must not retire the frame choice: the show's own
    // success establishes the index, the claim and the callbacks.
    const worker = new FakeWorker();
    worker.outcomes.set(5, { ok: true });
    const video = await opened(worker);
    const frames: number[] = [];
    video.onFrame((event) => frames.push(event.index));
    await video.setFrame(0);
    const pending = video.setFrame(5);
    const settled = expect(pending).resolves.toBeUndefined();
    video.resize(64, 64, 1);
    worker.answer(5);
    await settled;
    expect(video.shownIndex).toBe(5);
    expect(frames).toEqual([0, 5]);
    worker.outcomes.delete(5);
  });

  it("keeps the geometry identity from clearing a claim a newer show owns", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    await video.setFrame(5);
    worker.resizeOutcome = { silent: true };
    video.resize(64, 64, 2);
    await video.setFrame(9);
    expect(video.shownIndex).toBe(9);
    // The held resize's failure arrives after the newer show: the show
    // owns the newer presentation effect, so the stale geometry refusal
    // clears nothing and the duplicate still answers locally.
    worker.resizeOutcome = { ok: false, changed: true, error: "canvas blit failed" };
    const held = worker.heldResizes[0]!;
    worker.respond({
      type: "presented",
      epoch: held.epoch,
      geometry: held.geometry,
      ok: false,
      changed: true,
      error: "canvas blit failed",
      canvasRevision: 6,
      presentedIndex: null,
    });
    worker.resizeOutcome = { ok: true, changed: true };
    // The stale geometry's failure carries a revision newer than the
    // show's own publication: the physical clear is real, so the claim is
    // invalidated and the identical request is issued again, whose own
    // success re-establishes it.
    await video.setFrame(9);
    expect(showIndexes(worker)).toEqual([5, 9, 9]);
    expect(video.shownIndex).toBe(9);
  });

  it("resolves a show that publishes after a resize refusal, D1's outcome rule", async () => {
    const worker = new FakeWorker();
    worker.outcomes.set(5, { ok: true });
    const video = await opened(worker);
    const frames: number[] = [];
    video.onFrame((event) => frames.push(event.index));
    await video.setFrame(0);
    const pending = video.setFrame(5);
    const settled = expect(pending).resolves.toBeUndefined();
    // The changed resize's publication refuses; the later show's own
    // publication succeeds, and the prior refusal never rejects it.
    worker.resizeOutcome = { ok: false, changed: true, error: "canvas blit failed" };
    video.resize(48, 48, 1);
    worker.resizeOutcome = { ok: true, changed: true };
    worker.answer(5);
    await settled;
    expect(video.shownIndex).toBe(5);
    expect(frames).toEqual([0, 5]);
    worker.outcomes.delete(5);
  });

  it("rejects a show whose own publication refuses, after a resize refusal", async () => {
    const worker = new FakeWorker();
    worker.outcomes.set(5, { ok: false, code: VIDEO_ERROR_CODES.Commit, error: "the commit refused" });
    const video = await opened(worker);
    const errors: number[] = [];
    video.onError((event) => errors.push(event.code));
    await video.setFrame(0);
    const pending = video.setFrame(5);
    const settled = expect(pending).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Commit });
    worker.resizeOutcome = { ok: false, changed: true, error: "canvas blit failed" };
    video.resize(48, 48, 1);
    worker.resizeOutcome = { ok: true, changed: true };
    worker.answer(5);
    await settled;
    // The show's own named rejection stands, beside the resize's own
    // refusal: a prior resize failure neither forces nor erases it.
    expect(errors).toEqual([0, VIDEO_ERROR_CODES.Commit]);
    worker.outcomes.delete(5);
  });
});

describe("close", () => {
  it("stops cine, releases the decoder and refuses later frames", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    video.close();
    expect(worker.released).toBe(1);
    await expect(video.setFrame(0)).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Released });
  });
});

describe("the terminal failure state, D4", () => {
  it("refuses a show after the worker died instead of leaving it pending", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    worker.fail("the video worker crashed");
    await expect(video.setFrame(3)).rejects.toMatchObject({
      code: 0,
      message: "the video worker crashed",
    });
    expect(worker.requests.filter((request) => request.type === "show")).toHaveLength(0);
  });

  it("refuses an open after the worker died", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    worker.fail("the video worker crashed");
    await expect(video.open(STREAM)).rejects.toMatchObject({
      code: 0,
      message: "the video worker crashed",
    });
  });

  it("settles a show pending across the death and refuses later ones", async () => {
    const worker = new FakeWorker();
    worker.outcomes.set(3, { ok: true });
    const video = await opened(worker);
    const pending = video.setFrame(3);
    const settled = expect(pending).rejects.toMatchObject({ code: 0 });
    worker.fail("the video worker crashed");
    await settled;
    expect(video.playing).toBe(false);
    await expect(video.setFrame(1)).rejects.toMatchObject({ code: 0 });
    worker.outcomes.delete(3);
  });

  it("stops cine at the death instead of issuing into the dead worker", async () => {
    vi.useFakeTimers();
    const worker = new FakeWorker();
    const video = await opened(worker);
    video.play();
    await vi.advanceTimersByTimeAsync(0);
    expect(video.playing).toBe(true);
    worker.fail("the video worker crashed");
    expect(video.playing).toBe(false);
    await vi.advanceTimersByTimeAsync(2000);
    const shows = worker.requests.filter((request) => request.type === "show");
    expect(shows).toHaveLength(1);
    vi.useRealTimers();
  });

  it("refuses a resize after the death by name", () => {
    const worker = new FakeWorker();
    const video = source(worker);
    worker.fail("the video worker crashed");
    expect(() => video.resize(64, 64, 1)).toThrow(VideoControlRefused);
  });
});

describe("caller listeners cannot strand settlement, D5", () => {
  it("resolves a show whose frame listener throws, and runs later listeners", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const later: number[] = [];
    video.onFrame(() => {
      throw new Error("the listener's own");
    });
    video.onFrame((event) => later.push(event.index));
    await expect(video.setFrame(4)).resolves.toBeUndefined();
    expect(video.shownIndex).toBe(4);
    expect(later).toEqual([4]);
  });

  it("resolves a show whose events listener throws", async () => {
    const worker = new FakeWorker();
    worker.outcomes.set(3, { ok: true });
    const video = await opened(worker);
    video.onEvents(() => {
      throw new Error("the listener's own");
    });
    const shown = video.setFrame(3);
    worker.answer(3, presentedRing(2));
    await expect(shown).resolves.toBeUndefined();
    expect(video.shownIndex).toBe(3);
    worker.outcomes.delete(3);
  });

  it("rejects a refused show whose error listener throws, and runs later listeners", async () => {
    const worker = new FakeWorker();
    worker.outcomes.set(12, { ok: false, code: VIDEO_ERROR_CODES.Unsupported, error: "refused" });
    const video = await opened(worker);
    video.onError(() => {
      throw new Error("the listener's own");
    });
    const later: number[] = [];
    video.onError((event) => later.push(event.code));
    const refused = video.setFrame(12);
    const settled = expect(refused).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Unsupported });
    worker.answer(12);
    await settled;
    expect(later).toEqual([VIDEO_ERROR_CODES.Unsupported]);
    worker.outcomes.delete(12);
  });

  it("rejects every pending request across death even with a throwing error listener", async () => {
    const worker = new FakeWorker();
    worker.outcomes.set(3, { ok: true });
    const video = await opened(worker);
    video.onError(() => {
      throw new Error("the listener's own");
    });
    const pending = video.setFrame(3);
    const settled = expect(pending).rejects.toMatchObject({ code: 0 });
    worker.fail("the video worker crashed");
    await settled;
    expect(video.shownIndex).toBeNull();
    worker.outcomes.delete(3);
  });
});

describe("the running range adopts its changes, D6", () => {
  function showIndexes(worker: FakeWorker): (number | undefined)[] {
    return worker.requests
      .filter((request) => request.type === "show")
      .map((request) => (request as { index: number }).index);
  }

  it("adopts a range shrunk from the frame callback itself", async () => {
    vi.useFakeTimers();
    const worker = new FakeWorker();
    const video = await opened(worker);
    video.onFrame(() => video.setFrameRange([0, 1]));
    video.play();
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(0);
    await vi.advanceTimersByTimeAsync(41);
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(1);
    await vi.advanceTimersByTimeAsync(200);
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(1);
    expect(showIndexes(worker)).toEqual([0, 1]);
    vi.useRealTimers();
  });

  it("adopts a cleared range by playing the whole table", async () => {
    vi.useFakeTimers();
    const worker = new FakeWorker();
    const video = await opened(worker);
    video.setFrameRange([0, 1]);
    video.play();
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(0);
    // Cleared while the next show's timer is pending.
    video.setFrameRange(null);
    await vi.advanceTimersByTimeAsync(41);
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(1);
    await vi.advanceTimersByTimeAsync(40);
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(2);
    vi.useRealTimers();
  });

  it("adopts a range whose lower bound moves past the pending index", async () => {
    vi.useFakeTimers();
    const worker = new FakeWorker();
    const video = await opened(worker);
    video.play();
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(0);
    video.setFrameRange([2, 5]);
    await vi.advanceTimersByTimeAsync(80);
    await vi.advanceTimersByTimeAsync(0);
    const shows = showIndexes(worker);
    // The schedule re-anchored past the moved bound: frame 1 was never
    // requested, and the range's own frames follow in order.
    expect(shows).not.toContain(1);
    expect(shows[1]).toBe(2);
    vi.useRealTimers();
  });

  it("keeps the run identity across a range change, so pause and rate still own it", async () => {
    vi.useFakeTimers();
    const worker = new FakeWorker();
    const video = await opened(worker);
    video.setPlaybackRate(2);
    video.play();
    await vi.advanceTimersByTimeAsync(0);
    video.setFrameRange([0, 3]);
    await vi.advanceTimersByTimeAsync(20);
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(1);
    video.pause();
    expect(video.playing).toBe(false);
    await vi.advanceTimersByTimeAsync(200);
    expect(video.shownIndex).toBe(1);
    vi.useRealTimers();
  });
});

/** The loader options' stream form, overridable per test. */
const LOAD_OPTIONS = (canvas: HTMLCanvasElement, overrides: Record<string, unknown> = {}): VideoSourceOptions => ({
  canvas,
  moduleUrl: "/wasm/ocelli_wasm.js",
  stream: { uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([1, 2, 3]) },
  ...overrides,
} as VideoSourceOptions);

/** A canvas stub whose geometry read is ordinary, unless a test replaces it. */
function canvasStub(geometry?: () => { width: number; height: number }): HTMLCanvasElement {
  return {
    transferControlToOffscreen: () => ({}),
    getBoundingClientRect: geometry ?? (() => ({ width: 64, height: 64 })),
  } as unknown as HTMLCanvasElement;
}

describe("first play of a mounted MPEG-2 seed", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  async function mounted(openMetadata = metadataJson(4, 25, [0, 1, 3, 4], null), uid: string = VIDEO_MPEG2_TRANSFER_SYNTAX_UIDS[0]) {
    const worker = new FakeWorker();
    worker.openMetadata = openMetadata;
    const doc = Object.assign(new EventTarget(), { visibilityState: "visible" });
    const add = vi.spyOn(doc, "addEventListener");
    const remove = vi.spyOn(doc, "removeEventListener");
    const visibility = vi.fn(() => true);
    const canvas = Object.assign(canvasStub(), { ownerDocument: doc, isConnected: true, checkVisibility: visibility });
    const video = await loadVideo(LOAD_OPTIONS(canvas, {
      worker: () => worker as unknown as Worker,
      mpeg2ModuleUrl: "/wasm/mpeg2/ocelli_wasm.js",
      stream: { ...STREAM, uid },
    }));
    const frames = () => worker.requests.flatMap(row => row.type === "show" ? [row.index] : []);
    return { video, worker, canvas, doc, add, remove, visibility, frames };
  }

  it.each([20, 40, 200])("caps %sms of accepted seed time and keeps the irregular next PTS gap", async dwell => {
    const { video, frames, add, remove, visibility } = await mounted();
    const events = vi.fn();
    video.onFrame(events);
    try {
      await video.setFrame(0);
      await vi.advanceTimersByTimeAsync(dwell);
      expect(frames()).toEqual([0]);
      expect(visibility).toHaveBeenCalledWith({
        opacityProperty: true, visibilityProperty: true, contentVisibilityAuto: true,
      });
      expect(add).toHaveBeenCalledTimes(1);
      video.play();
      expect(remove).toHaveBeenCalledWith(...add.mock.calls[0]!);
      if (dwell === 20) {
        await vi.advanceTimersByTimeAsync(19);
        expect(frames()).toEqual([0]);
      }
      await vi.advanceTimersByTimeAsync(dwell === 20 ? 1 : 0);
      expect(frames()).toEqual([0, 1]);
      expect(video.lateFrames).toBe(0);
      expect(events.mock.calls.map(([event]) => event.index)).toEqual([0, 1]);
      await vi.advanceTimersByTimeAsync(79);
      expect(frames()).toEqual([0, 1]);
      await vi.advanceTimersByTimeAsync(1);
      expect(frames()).toEqual([0, 1, 2]);

      video.pause();
      await vi.advanceTimersByTimeAsync(100);
      video.play();
      await vi.advanceTimersByTimeAsync(39);
      expect(frames()).toEqual([0, 1, 2]);
      await vi.advanceTimersByTimeAsync(1);
      expect(frames()).toEqual([0, 1, 2, 3]);
      expect(add).toHaveBeenCalledTimes(1);
    } finally {
      video.close();
    }
  });

  it.each(["hidden", "visibility event", "detached", "missing check", "throwing check", "new document", "rate", "range", "resize", "show", "presentation", "open", "new canvas effect"] as const)(
    "falls back to ordinary first-frame timing when the seed has %s",
    async boundary => {
      const { video, worker, canvas, doc, visibility, frames } = await mounted();
      try {
        await video.setFrame(0);
        await vi.advanceTimersByTimeAsync(50);
        switch (boundary) {
          case "hidden": doc.visibilityState = "hidden"; break;
          case "visibility event": doc.dispatchEvent(new Event("visibilitychange")); break;
          case "detached": Object.defineProperty(canvas, "isConnected", { value: false }); break;
          case "missing check": Object.defineProperty(canvas, "checkVisibility", { value: undefined }); break;
          case "throwing check": visibility.mockImplementation(() => { throw new Error("no observation"); }); break;
          case "new document": Object.defineProperty(canvas, "ownerDocument", {
            value: Object.assign(new EventTarget(), { visibilityState: "visible" }),
          }); break;
          case "rate": video.setPlaybackRate(2); break;
          case "range": video.setFrameRange([0, 2]); break;
          case "resize": worker.resizeOutcome = null; video.resize(96, 96, 1); break;
          case "show": worker.outcomes.set(3, { ok: true }); void video.setFrame(3).catch(() => {}); break;
          case "presentation": void video.setPresentation({ invert: true }).catch(() => {}); break;
          case "open": worker.holdOpens = true; void video.open(STREAM).catch(() => {}); break;
          case "new canvas effect": video.resize(96, 96, 1); break;
        }
        video.play();
        const before = frames();
        await vi.advanceTimersByTimeAsync(boundary === "rate" ? 19 : 39);
        expect(frames()).toEqual(before);
        expect(video.shownIndex).toBe(0);
        await vi.advanceTimersByTimeAsync(1);
        expect(frames()).toEqual([...before, 1]);
      } finally {
        video.close();
      }
    },
  );

  it.each(["show", "open", "resize", "presentation"] as const)(
    "retires dwell on a current %s failure that keeps the seed",
    async failure => {
      const { video, worker, remove, frames } = await mounted();
      try {
        await video.setFrame(0);
        await vi.advanceTimersByTimeAsync(50);
        switch (failure) {
          case "show": {
            worker.outcomes.set(2, { ok: false, code: 0, error: "show refused" });
            const show = video.setFrame(2);
            worker.answer(2);
            await expect(show).rejects.toMatchObject({ code: 0 });
            break;
          }
          case "open": {
            worker.openRefusal = { code: 0, error: "open refused" };
            await expect(video.open(STREAM)).rejects.toMatchObject({ code: 0 });
            break;
          }
          case "resize": {
            worker.resizeOutcome = { ok: false, changed: false, error: "resize refused" };
            video.resize(96, 96, 1);
            break;
          }
          case "presentation": {
            const settled = video.setPresentation({ invert: true });
            await vi.advanceTimersByTimeAsync(0);
            worker.respond({
              type: "presentationSettled", id: worker.heldPresentations[0]!.id,
              ok: false, code: 0, error: "presentation refused", presentation: null, events: null,
            });
            await expect(settled).rejects.toMatchObject({ code: 0 });
            break;
          }
        }
        expect(video.shownIndex).toBe(0);
        const before = frames();
        video.play();
        await vi.advanceTimersByTimeAsync(39);
        expect(frames()).toEqual(before);
        await vi.advanceTimersByTimeAsync(1);
        expect(frames()).toEqual([...before, 1]);
        expect(remove).toHaveBeenCalledTimes(1);
      } finally {
        video.close();
      }
    },
  );

  it("a retired failed open does not remove a new adopted source's seed", async () => {
    const { video, worker, frames } = await mounted();
    try {
      worker.holdOpens = true;
      const retired = video.open(STREAM);
      const replacement = video.open({ ...STREAM, uid: VIDEO_MPEG2_TRANSFER_SYNTAX_UIDS[0] });
      const [oldOpen, newOpen] = worker.heldOpens;
      worker.workerAcceptedEpoch = 2;
      worker.respond({
        type: "opened", id: newOpen!.id, intent: newOpen!.intent, ok: true,
        epoch: worker.workerAcceptedEpoch, metadata: worker.openMetadata,
      });
      await replacement;
      await video.setFrame(0);
      await vi.advanceTimersByTimeAsync(40);
      worker.respond({
        type: "opened", id: oldOpen!.id, intent: oldOpen!.intent, ok: false, code: 0, error: "old refusal",
      });
      await expect(retired).rejects.toMatchObject({ code: 0 });
      video.play();
      expect(frames()).toEqual([0, 1]);
    } finally {
      video.close();
    }
  });

  it("does not credit a seed for a different source or without finite positive PTS", async () => {
    for (const [meta, uid] of [
      [metadataJson(4, 25, [0, 1, 3, 4], null), STREAM.uid],
      [metadataJson(4, null, undefined, null), VIDEO_MPEG2_TRANSFER_SYNTAX_UIDS[0]],
      [metadataJson(4, 25, [0, 0, 3, 4], null), VIDEO_MPEG2_TRANSFER_SYNTAX_UIDS[0]],
    ] as const) {
      const { video, add, frames } = await mounted(meta, uid);
      try {
        await video.setFrame(0);
        if (uid === STREAM.uid) expect(add).not.toHaveBeenCalled();
        await vi.advanceTimersByTimeAsync(50);
        video.play();
        // An uncredited run starts by awaiting its seed even with zero PTS gap.
        expect(frames()).toEqual([0]);
      } finally {
        video.close();
      }
    }
  });

  it("refuses an old shown revision and retires the observation on replacement", async () => {
    const { video, worker, add, remove, frames } = await mounted();
    try {
      video.resize(96, 96, 1);
      worker.outcomes.set(0, { ok: true });
      const stale = video.setFrame(0);
      worker.answer(0, null, { canvasRevision: 0, presentedIndex: 0 });
      await stale;
      expect(add).not.toHaveBeenCalled();
      worker.outcomes.delete(0);
      await video.setFrame(0);
      expect(add).toHaveBeenCalledTimes(1);
      const stream = { ...STREAM, uid: VIDEO_MPEG2_TRANSFER_SYNTAX_UIDS[0] };
      worker.holdOpens = true;
      const replacement = video.open(stream);
      const open = worker.heldOpens[0]!;
      worker.workerAcceptedEpoch = 2;
      worker.respond({
        type: "opened", id: open.id, intent: open.intent, ok: true,
        epoch: worker.workerAcceptedEpoch, metadata: worker.openMetadata,
      });
      await replacement;
      expect(remove).toHaveBeenCalledWith(...add.mock.calls[0]!);
      expect(video.shownIndex).toBeNull();
      await video.setFrame(0);
      await vi.advanceTimersByTimeAsync(40);
      video.play();
      expect(frames()).toEqual([0, 0, 0, 1]);
      expect(add).toHaveBeenCalledTimes(2);
      expect(remove).toHaveBeenCalledTimes(2);
    } finally {
      video.close();
    }
  });

  it("does not take a dwell shortcut from the end of the active range", async () => {
    const { video, frames } = await mounted();
    try {
      video.setFrameRange([0, 1]);
      video.setLoop(true);
      await video.setFrame(1);
      await vi.advanceTimersByTimeAsync(60);
      video.play();
      await vi.advanceTimersByTimeAsync(39);
      expect(frames()).toEqual([1]);
      await vi.advanceTimersByTimeAsync(1);
      expect(frames()).toEqual([1, 0]);
    } finally {
      video.close();
    }
  });

  it("starts normally without a seed and does not recredit at a loop wrap", async () => {
    const { video, frames } = await mounted();
    try {
      video.setLoop(true);
      video.setFrameRange([0, 1]);
      video.play();
      expect(frames()).toEqual([0]);
      await vi.advanceTimersByTimeAsync(39);
      expect(frames()).toEqual([0]);
      await vi.advanceTimersByTimeAsync(1);
      expect(frames()).toEqual([0, 1]);
      await vi.advanceTimersByTimeAsync(39);
      expect(frames()).toEqual([0, 1]);
      await vi.advanceTimersByTimeAsync(1);
      expect(frames()).toEqual([0, 1, 0]);
    } finally {
      video.close();
    }
  });
});

/**
 * Swaps in a stubbed owned-worker constructor for one run, so a load's
 * cleanup on the worker it built is observable. A customizer may throw to
 * refuse construction itself, or mutate the stub before the load runs.
 */
async function withStubbedWorker(
  scriptedRefusal: { code: number; error: string } | null,
  run: (created: FakeWorker[]) => Promise<void>,
  customize?: (stub: FakeWorker) => void,
): Promise<void> {
  const created: FakeWorker[] = [];
  const original = globalThis.Worker;
  class Stub extends FakeWorker {
    constructor() {
      super();
      this.openRefusal = scriptedRefusal;
      customize?.(this);
      created.push(this);
    }
  }
  (globalThis as unknown as { Worker: unknown }).Worker = Stub;
  try {
    await run(created);
  } finally {
    globalThis.Worker = original;
  }
}

describe("loadVideo, the owned worker's cleanup, D3", () => {
  it("terminates an owned worker whose open refused after the ready handshake", async () => {
    await withStubbedWorker(
      { code: VIDEO_ERROR_CODES.Unsupported, error: "the browser reports no decoder for this video's configuration" },
      async (created) => {
        await expect(loadVideo(LOAD_OPTIONS(canvasStub()))).rejects.toMatchObject({
          code: VIDEO_ERROR_CODES.Unsupported,
        });
        expect(created).toHaveLength(1);
        expect(created[0]?.terminated).toBe(1);
      },
    );
  });

  it("keeps a following load valid after a refused one", async () => {
    await withStubbedWorker(null, async (created) => {
      const source = await loadVideo(LOAD_OPTIONS(canvasStub()));
      expect(created).toHaveLength(1);
      expect(created[0]?.terminated).toBe(0);
      source.close();
      expect(created[0]?.terminated).toBe(1);
    });
  });

  it("never terminates a worker the caller supplied", async () => {
    const supplied = new FakeWorker();
    supplied.openRefusal = { code: VIDEO_ERROR_CODES.Mpeg2, error: "the MPEG-2 decoder refused the stream or frame" };
    await expect(
      loadVideo({ ...LOAD_OPTIONS(canvasStub()), worker: () => supplied as unknown as Worker }),
    ).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Mpeg2 });
    expect(supplied.terminated).toBe(0);
  });
});

describe("the Part10 instance input, its normalization and snapshot", () => {
  it("accepts instance bytes as an exact wrapper and carries no auxiliaries to the worker", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    await video.open({ instance: new Uint8Array([1, 2, 3, 4]) });
    const open = worker.requests.find((request) => request.type === "open") as Extract<VideoWorkerCommand, { type: "open" }>;
    expect(open.intent).toBe(1);
    expect(open.input.kind).toBe("instance");
    const bytes = open.input.kind === "instance" ? open.input.bytes : new ArrayBuffer(0);
    expect(bytes.byteLength).toBe(4);
    expect("uid" in open.input).toBe(false);
    expect("bitsStored" in open.input).toBe(false);
  });

  it("copies only the viewed range of a subarray, excluding prefix and suffix", async () => {
    const backing = new Uint8Array([9, 9, 1, 2, 3, 9, 9]);
    const worker = new FakeWorker();
    const video = source(worker);
    await video.open({ instance: backing.subarray(2, 5) });
    const open = worker.requests.find((request) => request.type === "open") as Extract<VideoWorkerCommand, { type: "open" }>;
    const bytes = open.input.kind === "instance" ? new Uint8Array(open.input.bytes) : new Uint8Array(0);
    expect(Array.from(bytes)).toEqual([1, 2, 3]);
    // The caller's own buffer is untouched.
    expect(Array.from(backing)).toEqual([9, 9, 1, 2, 3, 9, 9]);
  });

  it("rejects both inputs, neither, an explicitly undefined selected value, null and a primitive", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const baseline = worker.requests.length;
    // The public both-inputs shape is the wrapped union form.
    await expect(video.open({
      stream: { uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([1]) },
      instance: new Uint8Array([2]),
    } as unknown as { instance: Uint8Array })).rejects.toMatchObject({ code: 0 });
    // A mixed wrapper carrying stream fields on the instance shape is a
    // wrapper-extras refusal, whatever its own wording.
    await expect(video.open({
      instance: new Uint8Array([1]),
      uid: "1.2.840.10008.1.2.4.102",
    } as unknown as { instance: Uint8Array })).rejects.toMatchObject({ code: 0 });
    await expect(video.open({ instance: undefined } as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0 });
    await expect(video.open(null as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0 });
    await expect(video.open(undefined as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0 });
    await expect(video.open(42 as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0 });
    expect(worker.requests.length).toBe(baseline);
  });

  it("rejects an unlabelled byte array, a DataView, other views and array-likes", async () => {
    const video = await opened();
    await expect(video.open(new Uint8Array([1]) as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0, message: expect.stringContaining("unlabelled") });
    await expect(video.open(new ArrayBuffer(8) as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0 });
    await expect(video.open(new DataView(new ArrayBuffer(8)) as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0 });
    await expect(video.open(new Int16Array([1, 2]) as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0 });
    await expect(video.open({ length: 2, 0: 1, 1: 2 } as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0 });
    await expect(video.open([1, 2] as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0 });
  });

  it("rejects an instance wrapper that smuggles uid, bitsStored or stream fields", async () => {
    const video = await opened();
    // The exact wrapper carries only its own key: any other own key on
    // the wrapper is a refusal before any intent or request, and the
    // refusal names the smuggled key it found.
    await expect(video.open({
      instance: new Uint8Array([1]),
      uid: "1.2.840.10008.1.2.4.102",
    } as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0, message: expect.stringContaining("uid") });
    await expect(video.open({ instance: new Uint8Array([1]), bitsStored: 8 } as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0, message: expect.stringContaining("bitsStored") });
    await expect(video.open({
      instance: new Uint8Array([1]),
      stream: { uid: "x", bitsStored: 8, bytes: new Uint8Array([1]) },
    } as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0, message: expect.stringContaining("stream") });
    // An unexpected key the union does not name at all is the same
    // exact-wrapper refusal.
    await expect(video.open({
      instance: new Uint8Array([1]),
      unexpected: 1,
    } as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0, message: expect.stringContaining("unexpected") });
  });

  it("refuses a shared-backed input when the host names SharedArrayBuffer", async () => {
    if (typeof SharedArrayBuffer === "undefined") {
      return;
    }
    const video = await opened();
    await expect(video.open({ instance: new Uint8Array(new SharedArrayBuffer(8)) }))
      .rejects.toMatchObject({ code: 0, message: expect.stringContaining("shareable") });
    await expect(video.open({ instance: new Uint8Array([1, 2]) })).resolves.toBeUndefined();
  });

  it("refuses a detached buffer before any worker request", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const baseline = worker.requests.length;
    // The view is constructed while the buffer is attached, then the
    // buffer is detached under it.
    const view = new Uint8Array(8);
    structuredClone(view.buffer, { transfer: [view.buffer] });
    await expect(video.open({ instance: view }))
      .rejects.toMatchObject({ code: 0, message: expect.stringContaining("detached") });
    // A detached ArrayBuffer passed directly is refused by the same gate.
    const buffer = new ArrayBuffer(8);
    structuredClone(buffer, { transfer: [buffer] });
    await expect(video.open({ instance: buffer as unknown as Uint8Array }))
      .rejects.toMatchObject({ code: 0 });
    expect(worker.requests.length).toBe(baseline);
  });

  it("keeps the caller's bytes unchanged and their length intact across a refused and an accepted open", async () => {
    const worker = new FakeWorker();
    worker.openRefusal = { code: VIDEO_ERROR_CODES.Mpeg2, error: "refused" };
    const video = source(worker);
    const bytes = new Uint8Array([5, 6, 7]);
    await expect(video.open({ instance: bytes })).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Mpeg2 });
    expect(Array.from(bytes)).toEqual([5, 6, 7]);
    expect(bytes.byteLength).toBe(3);
    expect(bytes.buffer.byteLength).toBe(3);
    worker.openRefusal = null;
    await expect(video.open({ instance: bytes })).resolves.toBeUndefined();
    expect(Array.from(bytes)).toEqual([5, 6, 7]);
  });

  it("holds the issued snapshot immutable across worker startup while the caller mutates", async () => {
    const worker = new FakeWorker();
    worker.holdOpens = true;
    const video = source(worker);
    const bytes = new Uint8Array([1, 2, 3]);
    const pending = video.open({ instance: bytes });
    // The snapshot was taken synchronously at issue. Mutate the caller's
    // own buffer while the open is held.
    bytes.fill(0);
    const held = worker.heldOpens[0];
    expect(held).toBeDefined();
    const snapshot = held && held.input.kind === "instance" ? new Uint8Array(held.input.bytes) : new Uint8Array(0);
    expect(Array.from(snapshot)).toEqual([1, 2, 3]);
    const meta = metadataJson(3);
    worker.respond({ type: "opened", id: held?.id as number, intent: held?.intent as number, epoch: 1, ok: true, metadata: meta });
    await expect(pending).resolves.toBeUndefined();
  });

  it("carries the shell intent beside the request id and the instance shape beside the raw shape", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    await video.open(STREAM);
    await video.open({ instance: new Uint8Array([1]) });
    const opens = worker_requests_of(worker, "open") as Extract<VideoWorkerCommand, { type: "open" }>[];
    expect(opens).toHaveLength(2);
    expect(opens[0]?.input.kind).toBe("stream");
    expect(opens[0]?.intent).toBe((opens[1]?.intent as number) - 1);
    expect(opens[1]?.input.kind).toBe("instance");
  });

  it("a valid stream wrapper is refused on the public open with no added worker request", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const baseline = worker.requests.length;
    // The approved `open` shape is a bare VideoStream or an exact
    // {instance} wrapper: a {stream: ...} wrapper is refused even when
    // its value is a completely valid stream.
    await expect(video.open({
      stream: { uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([1, 2, 3]) },
    } as unknown as { instance: Uint8Array }))
      .rejects.toMatchObject({ code: 0, message: expect.stringContaining("stream wrapper") });
    expect(worker.requests.length).toBe(baseline);
    // The same bare stream opens normally: the refusal is the wrapper's,
    // never the stream's.
    await expect(video.open({ uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([1, 2, 3]) }))
      .resolves.toBeUndefined();
  });

  it("a selected stream option must carry a stream shape and a selected instance option must carry bytes, never inverted", async () => {
    const video = await opened();
    // A stream key holding raw bytes is the stream key's own refusal.
    await expect(video.open({
      stream: new Uint8Array([1]) as unknown as VideoStream,
    } as unknown as { instance: Uint8Array })).rejects.toMatchObject({ code: 0, message: expect.stringContaining("stream option") });
    // An instance key holding a stream object is the instance key's own
    // refusal, never swapped to the stream route by its value.
    await expect(video.open({
      instance: { uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([1]) } as unknown as Uint8Array,
    })).rejects.toMatchObject({ code: 0, message: expect.stringContaining("instance option") });
  });

  it("captures a stream's uid, bitsStored and bytes once, so a mutating getter cannot pass then fail", async () => {
    const worker = new FakeWorker();
    worker.holdOpens = true;
    const video = source(worker);
    let reads = 0;
    let value = 8;
    const stream = {
      uid: "1.2.840.10008.1.2.4.102",
      get bitsStored(): number {
        reads += 1;
        return value;
      },
      bytes: new Uint8Array([1, 2, 3]),
    };
    const pending = video.open(stream);
    // A second read of the captured value sees the mutation, but the
    // dispatch used the first capture.
    value = 4294967296;
    const held = worker.heldOpens[0];
    expect(held).toBeDefined();
    expect(held?.input.kind).toBe("stream");
    if (held?.input.kind === "stream") {
      expect(held.input.bitsStored).toBe(8);
    }
    const meta = metadataJson(60);
    worker.respond({ type: "opened", id: held?.id as number, intent: held?.intent as number, epoch: 1, ok: true, metadata: meta });
    await expect(pending).resolves.toBeUndefined();
    expect(reads).toBe(1);
  });

  it("refuses a stream whose uid getter changes between capture and dispatch", async () => {
    const worker = new FakeWorker();
    worker.holdOpens = true;
    const video = source(worker);
    let uidReads = 0;
    let bytesReads = 0;
    const backing = new Uint8Array([9, 9, 7, 1, 2, 9, 9]);
    const stream = {
      get uid(): string {
        uidReads += 1;
        // The first read is the capture. Any second read observes a
        // different value, so a reread cannot pass unnoticed.
        return uidReads === 1 ? "1.2.840.10008.1.2.4.102" : "9.9.9.changed-after-capture";
      },
      bitsStored: 8,
      get bytes(): Uint8Array {
        bytesReads += 1;
        return backing.subarray(2, 5);
      },
    };
    const pending = video.open(stream as VideoStream);
    // The caller's own storage mutates after the synchronous capture,
    // while the open is held.
    backing.fill(0);
    // The actual posted request is the witness, and the assertions on it
    // are unconditional: a missing or non-stream request is a failure,
    // not a skipped branch.
    const held = worker.heldOpens[0];
    expect(held?.input.kind).toBe("stream");
    const packet = held?.input.kind === "stream" ? held.input : null;
    // The dispatch carried the captured packet: the issue-time uid, the
    // issue-time selected byte range with its distinctive prefix and
    // suffix excluded, and none of the caller's later mutation.
    expect(packet?.uid).toBe("1.2.840.10008.1.2.4.102");
    expect(packet?.bitsStored).toBe(8);
    expect(Array.from(new Uint8Array(packet?.bytes as ArrayBuffer))).toEqual([7, 1, 2]);
    // Exactly one read of each getter: the capture, never a second one.
    expect(uidReads).toBe(1);
    expect(bytesReads).toBe(1);
    const meta = metadataJson();
    worker.respond({ type: "opened", id: held?.id as number, intent: held?.intent as number, epoch: 1, ok: true, metadata: meta });
    await expect(pending).resolves.toBeUndefined();
  });

  it("empty but attached bytes are a valid shape routed to the native refusal", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    await video.open({ instance: new Uint8Array(0) });
    const open = worker_requests_of(worker, "open")[0] as Extract<VideoWorkerCommand, { type: "open" }>;
    const bytes = open.input.kind === "instance" ? open.input.bytes : new ArrayBuffer(1);
    expect(bytes.byteLength).toBe(0);
  });
});

describe("loadVideo instance input and pre-transfer refusals", () => {
  function canvasSpy(): { canvas: HTMLCanvasElement; transfers: () => number } {
    const state = { count: 0 };
    const canvas = {
      transferControlToOffscreen: () => {
        state.count += 1;
        return {};
      },
      getBoundingClientRect: () => ({ width: 64, height: 64 }),
    } as unknown as HTMLCanvasElement;
    return { canvas, transfers: () => state.count };
  }

  async function withStubbedWorker(
    scriptedRefusal: { code: number; error: string } | null,
    run: (created: FakeWorker[]) => Promise<void>,
  ): Promise<void> {
    const created: FakeWorker[] = [];
    const original = globalThis.Worker;
    class Stub extends FakeWorker {
      constructor() {
        super();
        this.openRefusal = scriptedRefusal;
        created.push(this);
      }
    }
    (globalThis as unknown as { Worker: unknown }).Worker = Stub;
    try {
      await run(created);
    } finally {
      globalThis.Worker = original;
    }
  }

  it("refuses an invalid input before transferring the canvas or creating a worker", async () => {
    const { canvas, transfers } = canvasSpy();
    await withStubbedWorker(null, async (workers) => {
      await expect(loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        instance: null as unknown as Uint8Array,
      })).rejects.toMatchObject({ control: "input" });
      await expect(loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        stream: { uid: "x", bitsStored: 8, bytes: new Uint8Array([1]) },
        instance: new Uint8Array([1]),
      } as unknown as Parameters<typeof loadVideo>[0])).rejects.toMatchObject({ control: "input" });
      await expect(loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        instance: new DataView(new ArrayBuffer(8)) as unknown as Uint8Array,
      })).rejects.toMatchObject({ control: "input" });
      expect(transfers()).toBe(0);
      expect(workers).toHaveLength(0);
    });
  });

it("terminates an owned worker whose geometry setup throws, and never terminates a supplied one", async () => {
    await withStubbedWorker(null, async (created) => {
      const throwingCanvas = {
        transferControlToOffscreen: () => ({}),
        getBoundingClientRect: () => {
          throw new TypeError("the canvas box is unreadable");
        },
      } as unknown as HTMLCanvasElement;
      // The owned worker is this load's to clean up: the throwing setup
      // leaves nothing alive.
      await expect(loadVideo({
        canvas: throwingCanvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        instance: new Uint8Array([1, 2, 3]),
      })).rejects.toMatchObject({ message: expect.stringContaining("unreadable") });
      expect(created).toHaveLength(1);
      expect(created[0]?.terminated).toBe(1);
      // A supplied worker keeps its owner's termination policy.
      const supplied = new FakeWorker();
      await expect(loadVideo({
        canvas: throwingCanvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        instance: new Uint8Array([1, 2, 3]),
        worker: () => supplied as unknown as Worker,
      })).rejects.toMatchObject({ message: expect.stringContaining("unreadable") });
      expect(supplied.terminated).toBe(0);
      expect(created).toHaveLength(1);
    });
  });

  it("refuses a shared-backed instance before the transfer, and loads ordinary bytes with the global absent", async () => {
    if (typeof SharedArrayBuffer === "undefined") {
      await withStubbedWorker(null, async () => {
        const { canvas, transfers } = canvasSpy();
        const loaded = await loadVideo({
          canvas,
          moduleUrl: "/wasm/ocelli_wasm.js",
          instance: new Uint8Array([1, 2, 3]),
        }).then(() => true, () => false);
        expect(loaded).toBe(true);
        expect(transfers()).toBe(1);
      });
      return;
    }
    const { canvas, transfers } = canvasSpy();
    await withStubbedWorker(null, async (workers) => {
      await expect(loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        instance: new Uint8Array(new SharedArrayBuffer(8)),
      })).rejects.toMatchObject({ control: "input", message: expect.stringContaining("shareable") });
      expect(transfers()).toBe(0);
      expect(workers).toHaveLength(0);
    });
  });

  it("holds one issue-time snapshot through readiness for instance and raw inputs", async () => {
    // The named handshake control: the supplied worker withholds the
    // actual ready reply until the test releases it. No elapsed time and
    // no allocation-count spy stand in for the held readiness.
    class ReadyHeldWorker extends FakeWorker {
      readonly heldStarts: Extract<VideoWorkerCommand, { type: "start" }>[] = [];
      #holding = true;
      override postMessage(request: VideoWorkerCommand): void {
        if (this.#holding && request.type === "start") {
          this.heldStarts.push(request);
          return;
        }
        super.postMessage(request);
      }
      releaseReady(): void {
        this.#holding = false;
        for (const start of this.heldStarts) {
          super.postMessage(start);
        }
      }
    }

    // The instance variant: a subarray with a distinctive prefix and
    // suffix, whose selected range is [7, 2, 3].
    const instanceBacking = new Uint8Array([9, 9, 7, 2, 3, 9, 9]);
    const instanceWorker = new ReadyHeldWorker();
    const instanceLoad = loadVideo({
      canvas: canvasSpy().canvas,
      moduleUrl: "/wasm/ocelli_wasm.js",
      instance: instanceBacking.subarray(2, 5),
      worker: () => instanceWorker as unknown as Worker,
    });
    // The control is actually holding the startup boundary: exactly one
    // start is held and no open request has run prematurely.
    await vi.waitFor(() => expect(instanceWorker.heldStarts).toHaveLength(1));
    expect(worker_requests_of(instanceWorker, "open")).toHaveLength(0);
    // The snapshot was taken synchronously at issue. Mutate the caller's
    // own storage while readiness is held, then release.
    instanceBacking.fill(1);
    instanceWorker.releaseReady();
    const instanceSource = await instanceLoad;
    expect(instanceSource.samples).toBe(60);
    const instanceOpen = worker_requests_of(instanceWorker, "open")[0] as
      Extract<VideoWorkerCommand, { type: "open" }>;
    expect(instanceOpen.input.kind).toBe("instance");
    // The posted input is the original issue-time selected range: the
    // prefix and suffix excluded, and none of the caller's held-time
    // mutation. A second caller snapshot on the private symbol-named
    // dispatch would have re-read the mutated storage and posted the
    // mutated bytes instead.
    expect(Array.from(new Uint8Array(
      instanceOpen.input.kind === "instance" ? instanceOpen.input.bytes : new ArrayBuffer(0),
    ))).toEqual([7, 2, 3]);
    // The caller's own storage was never detached.
    expect(instanceBacking.byteLength).toBe(7);
    expect(Array.from(instanceBacking)).toEqual([1, 1, 1, 1, 1, 1, 1]);

    // The raw variant: uid, bitsStored and bytes are getters whose later
    // values differ observably from the captured ones, and the caller's
    // own bytes mutate while readiness is held.
    let uidReads = 0;
    let bitsReads = 0;
    let bytesReads = 0;
    const rawBacking = new Uint8Array([8, 8, 4, 5, 6, 8, 8]);
    const rawWorker = new ReadyHeldWorker();
    const rawStream = {
      get uid(): string {
        uidReads += 1;
        return uidReads === 1 ? "1.2.840.10008.1.2.4.102" : "9.9.9.after-capture";
      },
      get bitsStored(): number {
        bitsReads += 1;
        return bitsReads === 1 ? 8 : 4294967296;
      },
      get bytes(): Uint8Array {
        bytesReads += 1;
        return rawBacking.subarray(2, 5);
      },
    };
    const rawLoad = loadVideo({
      canvas: canvasSpy().canvas,
      moduleUrl: "/wasm/ocelli_wasm.js",
      stream: rawStream,
      worker: () => rawWorker as unknown as Worker,
    });
    // The same held-startup witness on the raw variant.
    await vi.waitFor(() => expect(rawWorker.heldStarts).toHaveLength(1));
    expect(worker_requests_of(rawWorker, "open")).toHaveLength(0);
    rawBacking.fill(0);
    rawWorker.releaseReady();
    const rawSource = await rawLoad;
    expect(rawSource.samples).toBe(60);
    const rawOpen = worker_requests_of(rawWorker, "open")[0] as
      Extract<VideoWorkerCommand, { type: "open" }>;
    expect(rawOpen.input.kind).toBe("stream");
    const rawPacket = rawOpen.input.kind === "stream" ? rawOpen.input : null;
    // The issue-time scalars and range, never a later caller or scalar
    // reread and never the mutated values.
    expect(rawPacket?.uid).toBe("1.2.840.10008.1.2.4.102");
    expect(rawPacket?.bitsStored).toBe(8);
    expect(Array.from(new Uint8Array(rawPacket?.bytes as ArrayBuffer))).toEqual([4, 5, 6]);
    // Exactly one read of each getter: the issue-time capture.
    expect(uidReads).toBe(1);
    expect(bitsReads).toBe(1);
    expect(bytesReads).toBe(1);
    // The caller's own storage was never detached.
    expect(rawBacking.byteLength).toBe(7);
    expect(Array.from(rawBacking)).toEqual([0, 0, 0, 0, 0, 0, 0]);
  });

  it("refuses inverted selected options through the loader with zero canvas transfers and workers", async () => {
    const { canvas, transfers } = canvasSpy();
    await withStubbedWorker(null, async (workers) => {
      // A stream key holding instance bytes is the stream key's own
      // refusal, through the loader itself rather than only public open.
      await expect(loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        stream: new Uint8Array([1]) as unknown as VideoStream,
      } as unknown as Parameters<typeof loadVideo>[0])).rejects.toMatchObject({
        control: "input",
        message: expect.stringContaining("stream option"),
      });
      // An instance key holding a stream object is the instance key's own
      // refusal, never swapped to the stream route by its value.
      await expect(loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        instance: { uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([1]) } as unknown as Uint8Array,
      })).rejects.toMatchObject({
        control: "input",
        message: expect.stringContaining("instance option"),
      });
      expect(transfers()).toBe(0);
      expect(workers).toHaveLength(0);
    });
  });

  it("uses the registered options for an MPEG-2 stream and starts the supplied module", async () => {
    const { canvas } = canvasSpy();
    const supplied = new FakeWorker();
    const guard = vi.spyOn(optionsRegistry, "refuseUnknownOptions");
    try {
      const video = await loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        mpeg2ModuleUrl: "/wasm/mpeg2/ocelli_wasm.js",
        stream: { uid: "1.2.840.10008.1.2.4.100", bitsStored: 8, bytes: new Uint8Array([1, 2, 3]) },
        worker: () => supplied as unknown as Worker,
      });
      video.close();

      expect(supplied.requests[0]).toMatchObject({ type: "start", moduleUrl: "/wasm/mpeg2/ocelli_wasm.js" });
      expect(worker_requests_of(supplied, "open")).toMatchObject([{ input: { kind: "stream" } }]);
      const check = guard.mock.calls.find(([owner]) => owner === "VideoSourceOptions");
      expect(check?.[2]).toBe(optionsRegistry.OPTION_KEY_LISTS.VideoSourceOptions);
    } finally {
      guard.mockRestore();
    }
  });

  it("keeps accepting a second MPEG-2 stream on a source the load started on the mpeg2 module", async () => {
    await withStubbedWorker(null, async (created) => {
      const { canvas } = canvasSpy();
      const video = await loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        mpeg2ModuleUrl: "/wasm/mpeg2/ocelli_wasm.js",
        stream: { uid: "1.2.840.10008.1.2.4.100", bitsStored: 8, bytes: new Uint8Array([1, 2, 3]) },
      });
      // The handoff: the load started the worker on the MPEG-2 module, so
      // the source's own module fact is that it decodes MPEG-2, and a
      // later open of a second MPEG-2 stream on the same source is posted
      // to that worker instead of refused by name before the post.
      await expect(
        video.open({ uid: "1.2.840.10008.1.2.4.101", bitsStored: 8, bytes: new Uint8Array([4, 5, 6]) }),
      ).resolves.toBeUndefined();
      const opens = created[0]?.requests.filter((request) => request.type === "open") ?? [];
      expect(opens).toHaveLength(2);
    });
  });

  it("posts an MPEG-2 stream open on a source an instance load started with the MPEG-2 module as its moduleUrl", async () => {
    await withStubbedWorker(null, async (created) => {
      const { canvas } = canvasSpy();
      // The documented instance route: an MPEG-2 instance or DICOMweb
      // input is opened with the MPEG-2 build as its moduleUrl. The
      // instance's transfer syntax sits inside the Part 10 bytes only
      // the worker parses, so the load's module fact is unknown, not
      // plain, and a later open of an MPEG-2 stream posts to that worker
      // rather than refusing before the post with a reason that names an
      // option this route never used. The worker's own code-3 refusal is
      // the answer when the running module cannot decode it.
      const video = await loadVideo({
        canvas,
        moduleUrl: "/wasm/mpeg2/ocelli_wasm.js",
        instance: new Uint8Array([1, 2, 3, 4]),
      });
      await expect(
        video.open({ uid: "1.2.840.10008.1.2.4.100", bitsStored: 8, bytes: new Uint8Array([4, 5, 6]) }),
      ).resolves.toBeUndefined();
      const opens = created[0]?.requests.filter((request) => request.type === "open") ?? [];
      expect(opens).toHaveLength(2);
      const second = opens[1] as Extract<VideoWorkerCommand, { type: "open" }>;
      expect(second.input.kind).toBe("stream");
      if (second.input.kind === "stream") {
        expect(second.input.uid).toBe("1.2.840.10008.1.2.4.100");
      }
    });
  });

  it("refuses an MPEG-2 stream by name before the canvas transfers or a worker exists when no mpeg2 module URL is present", async () => {
    await withStubbedWorker(null, async (workers) => {
      const { canvas, transfers } = canvasSpy();
      await expect(loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        stream: { uid: "1.2.840.10008.1.2.4.101", bitsStored: 8, bytes: new Uint8Array([1]) },
      })).rejects.toMatchObject({
        control: "mpeg2ModuleUrl",
        message: "an MPEG-2 stream needs the built MPEG-2 module's URL",
      });
      expect(transfers()).toBe(0);
      expect(workers).toHaveLength(0);
    });
  });

  it("starts a stream whose UID is not an MPEG-2 transfer syntax on the plain moduleUrl, the mpeg2 option ignored at the start", async () => {
    await withStubbedWorker(null, async (created) => {
      const { canvas } = canvasSpy();
      await loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        mpeg2ModuleUrl: "/wasm/mpeg2/ocelli_wasm.js",
        stream: { uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([1, 2, 3]) },
      });
      expect(created).toHaveLength(1);
      const start = created[0]?.requests.find((request) => request.type === "start");
      expect(start).toMatchObject({ type: "start", moduleUrl: "/wasm/ocelli_wasm.js" });
    });
  });

  it("refuses an MPEG-2 stream open by name on a source a non-MPEG-2 stream load started on a different moduleUrl, before any open posts", async () => {
    await withStubbedWorker(null, async (created) => {
      const { canvas } = canvasSpy();
      // The documented stream route: the caller names the MPEG-2 module
      // by the mpeg2ModuleUrl option, and the load starts the worker on
      // a different moduleUrl. The check compares the URL strings the
      // caller supplied, so the source is not the named MPEG-2 module
      // and runs the plain module. A later open of an MPEG-2 stream is
      // refused by name before the post, with no open reaching the
      // worker at all.
      const video = await loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        mpeg2ModuleUrl: "/wasm/mpeg2/ocelli_wasm.js",
        stream: { uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([1, 2, 3]) },
      });
      await expect(
        video.open({ uid: "1.2.840.10008.1.2.4.100", bitsStored: 8, bytes: new Uint8Array([4, 5, 6]) }),
      ).rejects.toMatchObject({
        name: "VideoControlRefused",
        control: "mpeg2ModuleUrl",
        message: "an MPEG-2 stream needs the built MPEG-2 module's URL",
      });
      // The only open on the worker is the load's own non-MPEG-2 stream
      // open. The MPEG-2 open never posted.
      const opens = created[0]?.requests.filter((request) => request.type === "open") ?? [];
      expect(opens).toHaveLength(1);
      const only = opens[0] as Extract<VideoWorkerCommand, { type: "open" }>;
      if (only.input.kind === "stream") {
        expect(only.input.uid).toBe("1.2.840.10008.1.2.4.102");
      }
    });
  });

  it("posts an MPEG-2 stream open on a source a non-MPEG-2 stream load started when both options name the same moduleUrl", async () => {
    await withStubbedWorker(null, async (created) => {
      const { canvas } = canvasSpy();
      // S48 review S1, case (a). The caller names the same URL for
      // moduleUrl and mpeg2ModuleUrl, so the load's module fact is that
      // the one module it started is the MPEG-2 build, and a later open
      // of an MPEG-2 stream posts to that worker instead of refusing by
      // name before the post.
      const video = await loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        mpeg2ModuleUrl: "/wasm/ocelli_wasm.js",
        stream: { uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([1, 2, 3]) },
      });
      await expect(
        video.open({ uid: "1.2.840.10008.1.2.4.100", bitsStored: 8, bytes: new Uint8Array([4, 5, 6]) }),
      ).resolves.toBeUndefined();
      const opens = created[0]?.requests.filter((request) => request.type === "open") ?? [];
      expect(opens).toHaveLength(2);
      const second = opens[1] as Extract<VideoWorkerCommand, { type: "open" }>;
      expect(second.input.kind).toBe("stream");
      if (second.input.kind === "stream") {
        expect(second.input.uid).toBe("1.2.840.10008.1.2.4.100");
      }
    });
  });

  it("posts an MPEG-2 stream open on a source a non-MPEG-2 stream load started with no mpeg2ModuleUrl option", async () => {
    await withStubbedWorker(null, async (created) => {
      const { canvas } = canvasSpy();
      // S48 review S1, case (b). With no mpeg2ModuleUrl the load cannot
      // tell the builds apart, so its module fact stays unknown and a
      // later open of an MPEG-2 stream is posted for the worker's own
      // code-3 refusal to answer, not refused by name before the post.
      const video = await loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        stream: { uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([1, 2, 3]) },
      });
      await expect(
        video.open({ uid: "1.2.840.10008.1.2.4.100", bitsStored: 8, bytes: new Uint8Array([4, 5, 6]) }),
      ).resolves.toBeUndefined();
      const opens = created[0]?.requests.filter((request) => request.type === "open") ?? [];
      expect(opens).toHaveLength(2);
      const second = opens[1] as Extract<VideoWorkerCommand, { type: "open" }>;
      expect(second.input.kind).toBe("stream");
      if (second.input.kind === "stream") {
        expect(second.input.uid).toBe("1.2.840.10008.1.2.4.100");
      }
    });
  });

  it("refuses an empty mpeg2 module URL before the canvas transfers, beside the module URL's own validation", async () => {
    await withStubbedWorker(null, async (workers) => {
      const { canvas, transfers } = canvasSpy();
      await expect(loadVideo({
        canvas,
        moduleUrl: "/wasm/ocelli_wasm.js",
        mpeg2ModuleUrl: "",
        stream: { uid: "1.2.840.10008.1.2.4.102", bitsStored: 8, bytes: new Uint8Array([1]) },
      })).rejects.toMatchObject({
        control: "mpeg2ModuleUrl",
        message: "the built MPEG-2 module's URL is not a non-empty string",
      });
      expect(transfers()).toBe(0);
      expect(workers).toHaveLength(0);
    });
  });
});

describe("adoption ordering and the issue sequence across replacements", () => {
  it("keeps the issue sequence monotonic so a stale acknowledgement cannot reuse a new geometry id", async () => {
    const worker = new FakeWorker();
    worker.holdOpens = true;
    const video = source(worker);
    const older = video.open(THREE_STREAM);
    const newer = video.open(SEVEN_STREAM);
    // The newer candidate installs first.
    const newerId = worker.heldOpens[1]?.id as number;
    const newerIntent = worker.heldOpens[1]?.intent as number;
    worker.respond({ type: "opened", id: newerId, intent: newerIntent, epoch: 2, ok: true, metadata: metadataJson(7) });
    await newer;
    // A resize under the new source is pending, at the allocator's next id.
    worker.resizeOutcome = { silent: true };
    video.resize(32, 32, 1);
    const pendingResize = worker.heldResizes[worker.heldResizes.length - 1];
    expect(pendingResize).toBeDefined();
    // The older candidate's reply now arrives and adopts nothing: its
    // intent is not strictly newer than the last adopted one.
    const olderId = worker.heldOpens[0]?.id as number;
    const olderIntent = worker.heldOpens[0]?.intent as number;
    expect(olderIntent).toBeLessThan(newerIntent);
    worker.respond({ type: "opened", id: olderId, intent: olderIntent, epoch: 1, ok: true, metadata: metadataJson(3) });
    await older;
    expect(video.samples).toBe(7);
    // The allocator was never rewound, so a second resize gets a strictly
    // newer geometry id and the pending one stays its own entry.
    video.resize(48, 48, 1);
    expect(worker.heldResizes).toHaveLength(2);
    expect(worker.heldResizes[1]?.geometry).toBeGreaterThan(pendingResize?.geometry as number);
  });

  it("an old accepted reply arriving after a newer adoption resolves its own promise and changes nothing", async () => {
    const worker = new FakeWorker();
    worker.holdOpens = true;
    const video = source(worker);
    const older = video.open(THREE_STREAM);
    const newer = video.open(SEVEN_STREAM);
    const newerId = worker.heldOpens[1]?.id as number;
    const newerIntent = worker.heldOpens[1]?.intent as number;
    worker.respond({ type: "opened", id: newerId, intent: newerIntent, epoch: 2, ok: true, metadata: metadataJson(7) });
    await newer;
    // The worker's own accepted epoch follows its actual acceptance.
    worker.workerAcceptedEpoch = 2;
    await video.setFrame(1);
    expect(video.shownIndex).toBe(1);
    const olderId = worker.heldOpens[0]?.id as number;
    const olderIntent = worker.heldOpens[0]?.intent as number;
    worker.respond({ type: "opened", id: olderId, intent: olderIntent, epoch: 1, ok: true, metadata: metadataJson(3) });
    await older;
    // The old acceptance resolved, and no state rolled back to it.
    expect(video.samples).toBe(7);
    expect(video.shownIndex).toBe(1);
    // The shell's adopted epoch is still the newer source's own: the
    // old reply's smaller epoch never reached the shell's identity.
    // A further show under the adopted epoch answers normally.
    await expect(video.setFrame(2)).resolves.toBeUndefined();
  });

  it("a wrapped native epoch smaller than the previous one still adopts by intent", async () => {
    const worker = new FakeWorker();
    worker.holdOpens = true;
    const video = source(worker);
    const first = video.open(STREAM);
    const firstId = worker.heldOpens[0]?.id as number;
    const firstIntent = worker.heldOpens[0]?.intent as number;
    // The wrapping counter may hand out u32::MAX first.
    worker.respond({ type: "opened", id: firstId, intent: firstIntent, epoch: 4294967295, ok: true, metadata: metadataJson(60) });
    await first;
    const second = video.open(THREE_STREAM);
    const secondId = worker.heldOpens[1]?.id as number;
    const secondIntent = worker.heldOpens[1]?.intent as number;
    // A wrapped epoch of 1 is smaller, and adoption is by intent only.
    worker.respond({ type: "opened", id: secondId, intent: secondIntent, epoch: 1, ok: true, metadata: metadataJson(3) });
    await second;
    expect(video.samples).toBe(3);
  });
});

describe("source-qualified show and resize under the adoption gap", () => {
  it("refuses a show whose epoch is behind the worker's accepted source with code 16", async () => {
    const worker = new FakeWorker();
    worker.holdOpens = true;
    const video = source(worker);
    const first = video.open(THREE_STREAM);
    const firstId = worker.heldOpens[0]?.id as number;
    const firstIntent = worker.heldOpens[0]?.intent as number;
    worker.respond({ type: "opened", id: firstId, intent: firstIntent, epoch: 1, ok: true, metadata: metadataJson(3) });
    await first;
    worker.holdOpens = false;
    // The worker accepts a replacement the shell has not received yet.
    worker.workerAcceptedEpoch = 2;
    // A show under the old adopted epoch 1 is refused 16 before any show
    // effect: the one show request is answered by the epoch refusal, not
    // by a frame publication.
    await expect(video.setFrame(1)).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Superseded });
    const shows = worker_requests_of(worker, "show");
    expect(shows).toHaveLength(1);
  });

  it("a stale resize applies the extent and its epoch-B acknowledgement settles geometry without qualifying a claim", async () => {
    const worker = new FakeWorker();
    worker.holdOpens = true;
    const video = source(worker);
    const first = video.open(THREE_STREAM);
    const firstId = worker.heldOpens[0]?.id as number;
    const firstIntent = worker.heldOpens[0]?.intent as number;
    worker.respond({ type: "opened", id: firstId, intent: firstIntent, epoch: 1, ok: true, metadata: metadataJson(3) });
    await first;
    worker.holdOpens = false;
    // The worker accepts the replacement ahead of the shell.
    worker.workerAcceptedEpoch = 2;
    worker.resizeOutcome = { silent: true };
    video.resize(40, 40, 1);
    const resize = worker.heldResizes[worker.heldResizes.length - 1] as { geometry: number; epoch: number };
    expect(resize.epoch).toBe(1);
    // The acknowledgement stamps the worker's actual epoch 2, not the
    // request's 1: the shell's mismatch branch settles its own pending
    // geometry lifecycle and qualifies nothing.
    worker.respond({
      type: "presented",
      epoch: worker.workerAcceptedEpoch,
      geometry: resize.geometry,
      ok: true,
      changed: true,
      canvasRevision: 4,
      presentedIndex: 0,
    });
    // The foreign presentedIndex is not adopted as this source's claim:
    // a duplicate of the old shown frame is issued rather than answered
    // locally, because the bitmap's acceptance is unknown. The worker
    // still owns epoch 2, so the issued show is refused 16 by the fake's
    // own source qualification and settles by that outcome.
    const shown = video.setFrame(0);
    const shows = worker_requests_of(worker, "show");
    expect(shows).toHaveLength(1);
    await expect(shown).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Superseded });
    expect(video.shownIndex).toBeNull();
  });
});

describe("the opened outcome and its operation-local facts", () => {
  it("settles a refused replacement with its own refusal and preserves the accepted source", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    await video.setFrame(2);
    worker.openRefusal = { code: VIDEO_ERROR_CODES.Mpeg2, error: "the newer body was refused" };
    await expect(video.open(SEVEN_STREAM)).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Mpeg2, message: "the newer body was refused" });
    worker.openRefusal = null;
    expect(video.samples).toBe(60);
    expect(video.shownIndex).toBe(2);
    await expect(video.setFrame(3)).resolves.toBeUndefined();
  });
});

describe("the adoption-gap presentation traces", () => {
  it("trace A: a held old shown reply cannot revive the presentation a foreign-epoch changed resize cleared", async () => {
    const worker = new FakeWorker();
    worker.holdOpens = true;
    const video = source(worker);
    // A accepts and its opened reply is delivered: both sides on epoch 1.
    const a = video.open(THREE_STREAM);
    const aId = worker.heldOpens[0]?.id as number;
    const aIntent = worker.heldOpens[0]?.intent as number;
    worker.respond({ type: "opened", id: aId, intent: aIntent, epoch: 1, ok: true, metadata: metadataJson(3) });
    await a;
    // A0 is shown at some revision, but its shown reply is held.
    worker.outcomes.set(0, { ok: true });
    const shownA0 = video.setFrame(0);
    // B is issued and the worker accepts it, while B's opened reply is
    // also held: the shell still adopts A.
    worker.holdOpens = true;
    const b = video.open(SEVEN_STREAM);
    const bRequest = worker.heldOpens[worker.heldOpens.length - 1] as { id: number; intent: number };
    worker.workerAcceptedEpoch = 2;
    // A resize issued under A changes the actual canvas while the worker
    // owns B. Its acknowledgement is delivered now, stamping epoch B.
    worker.resizeOutcome = { silent: true };
    video.resize(40, 40, 1);
    const resize = worker.heldResizes[0] as { geometry: number };
    worker.respond({
      type: "presented",
      epoch: worker.workerAcceptedEpoch,
      geometry: resize.geometry,
      ok: true,
      changed: true,
      canvasRevision: 9,
      presentedIndex: 0,
    });
    // The held A shown reply arrives before B's opened reply. The shell
    // still adopts A, so the reply is current by its own identity: it
    // settles its own promise, but its old revision cannot claim over
    // the foreign-epoch clear at revision 9.
    worker.answer(0, null, { canvasRevision: 3, presentedIndex: 0 });
    await shownA0;
    // Still inside the adoption gap: the duplicate request for A's index
    // must be issued, and the worker now owning B refuses it stale 16
    // before any selection or decode.
    const stale = video.setFrame(0);
    const shows = worker_requests_of(worker, "show");
    expect(shows.length).toBe(2);
    await expect(stale).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Superseded });
    // B's opened reply is delivered last: the shell adopts B now.
    worker.respond({ type: "opened", id: bRequest.id, intent: bRequest.intent, epoch: 2, ok: true, metadata: metadataJson(7) });
    await b;
    // After the adoption the same index is the new source's own normal
    // first decode and it publishes.
    worker.outcomes.delete(0);
    const again = video.setFrame(0);
    const showsAfter = worker_requests_of(worker, "show");
    expect(showsAfter.length).toBe(3);
    await again;
    expect(video.shownIndex).toBe(0);
  });

  it("trace B: a stale epoch-B geometry acknowledgement cannot clear a newer pending resize whose own ack is held", async () => {
    const worker = new FakeWorker();
    worker.holdOpens = true;
    const video = source(worker);
    // A accepts and is delivered.
    const a = video.open(THREE_STREAM);
    const aId = worker.heldOpens[0]?.id as number;
    const aIntent = worker.heldOpens[0]?.intent as number;
    worker.respond({ type: "opened", id: aId, intent: aIntent, epoch: 1, ok: true, metadata: metadataJson(3) });
    await a;
    // A0 shown with issue 1.
    await video.setFrame(0);
    // B is issued; the worker accepts it, B's opened reply is held.
    worker.holdOpens = true;
    const b = video.open(SEVEN_STREAM);
    const bRequest = worker.heldOpens[worker.heldOpens.length - 1] as { id: number; intent: number };
    worker.workerAcceptedEpoch = 2;
    // A resize under A takes geometry 2. The worker, now owning B,
    // answers it with epoch B and the ack is held.
    worker.resizeOutcome = { silent: true };
    video.resize(40, 40, 1);
    const staleGeometry = worker.heldResizes[0]?.geometry as number;
    // B's opened reply is delivered: the shell adopts B.
    worker.respond({ type: "opened", id: bRequest.id, intent: bRequest.intent, epoch: 2, ok: true, metadata: metadataJson(7) });
    await b;
    // B0 shown with the allocator's next issue; it succeeds at a later
    // revision.
    worker.outcomes.set(0, { ok: true });
    const shownB0 = video.setFrame(0);
    worker.answer(0, null, { canvasRevision: 8, presentedIndex: 0 });
    await shownB0;
    expect(video.shownIndex).toBe(0);
    // B's own resize takes geometry 3 and its blit fails after the actual
    // clear; its own ack is held.
    worker.resizeOutcome = { silent: true };
    video.resize(48, 48, 1);
    const newGeometry = worker.heldResizes[worker.heldResizes.length - 1]?.geometry as number;
    expect(newGeometry).toBeGreaterThan(staleGeometry);
    // The OLD epoch-B geometry-2 ack is delivered now.
    worker.respond({
      type: "presented",
      epoch: worker.workerAcceptedEpoch,
      geometry: staleGeometry,
      ok: true,
      changed: true,
      canvasRevision: 4,
      presentedIndex: 0,
    });
    // The old ack must not clear the NEW geometry's pending lifecycle,
    // even though its epoch is the worker's actual one: the geometry ids
    // differ, so the shell's newer pending resize stays pending and the
    // bitmap's acceptance stays unknown. The identical B0 request is
    // therefore issued, exactly once.
    const beforeAgain = worker_requests_of(worker, "show").length;
    const again = video.setFrame(0);
    expect(worker_requests_of(worker, "show").length).toBe(beforeAgain + 1);
    // The issued show is answered from the held frame and republishes.
    worker.answer(0, null, { canvasRevision: 8, presentedIndex: 0 });
    await again;
    expect(video.shownIndex).toBe(0);
    expect(video.metadata?.samples).toBe(7);
    // B's own failed ack then arrives for its own geometry: it clears
    // the claim it owns, and a further identical request is issued again
    // rather than answered locally over the cleared bitmap.
    worker.respond({
      type: "presented",
      epoch: worker.workerAcceptedEpoch,
      geometry: newGeometry,
      ok: false,
      changed: true,
      error: "canvas blit failed",
      canvasRevision: 9,
      presentedIndex: null,
    });
    const beforeRetry = worker_requests_of(worker, "show").length;
    const retry = video.setFrame(0);
    expect(worker_requests_of(worker, "show").length).toBe(beforeRetry + 1);
    worker.outcomes.delete(0);
    worker.answer(0, null, { canvasRevision: 10, presentedIndex: 0 });
    await retry;
    expect(video.shownIndex).toBe(0);
  });
});

describe("the control surface", () => {
  it("refuses a rate that is not a positive finite number", async () => {
    const video = await opened();
    expect(() => video.setPlaybackRate(0)).toThrow(VideoControlRefused);
    expect(() => video.setPlaybackRate(-1)).toThrow(VideoControlRefused);
    expect(() => video.setPlaybackRate(Number.NaN)).toThrow(VideoControlRefused);
  });

  it("refuses a range outside the table or in reverse", async () => {
    const video = await opened();
    expect(() => video.setFrameRange([5, 2])).toThrow(VideoControlRefused);
    expect(() => video.setFrameRange([-1, 4])).toThrow(VideoControlRefused);
    expect(() => video.setFrameRange([0, 60])).toThrow(VideoControlRefused);
    video.setFrameRange([10, 20]);
    expect(video.frameRange).toEqual([10, 20]);
    video.setFrameRange(null);
    expect(video.frameRange).toBeNull();
  });
});

describe("cine at the stream's own presentation times", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("issues each next frame at its own pts, never a time times a rate", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    video.play();
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(0);
    // 25 fps: each next frame one fortieth of a second after its predecessor.
    await vi.advanceTimersByTimeAsync(39);
    expect(video.shownIndex).toBe(0);
    await vi.advanceTimersByTimeAsync(1);
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(1);
    video.pause();
    await vi.advanceTimersByTimeAsync(1000);
    expect(video.shownIndex).toBe(1);
  });

  it("keeps accumulated PTS deadlines when worker service fits the next interval", async () => {
    const worker = new FakeWorker();
    worker.outcomes.set(1, { ok: true });
    worker.outcomes.set(2, { ok: true });
    const video = await opened(worker);
    try {
      video.play();
      await vi.advanceTimersByTimeAsync(40);
      expect(worker.requests.filter(request => request.type === "show").map(request => request.index)).toEqual([0, 1]);
      // A 10ms worker service belongs inside the 40ms stream period.
      // Independent deadlines are 40, 80 and 120ms, rather than 40, 90, 140.
      await vi.advanceTimersByTimeAsync(10);
      worker.answer(1);
      await vi.advanceTimersByTimeAsync(30);
      expect(worker.requests.filter(request => request.type === "show").map(request => request.index)).toEqual([0, 1, 2]);
      await vi.advanceTimersByTimeAsync(10);
      worker.answer(2);
      await vi.advanceTimersByTimeAsync(30);
      expect(video.shownIndex).toBe(3);
    } finally {
      video.close();
    }
  });

  it("an overrun resumes without a full extra PTS wait or a catch-up burst", async () => {
    const worker = new FakeWorker();
    worker.outcomes.set(1, { ok: true });
    const video = await opened(worker);
    try {
      video.play();
      await vi.advanceTimersByTimeAsync(110);
      expect(video.shownIndex).toBe(0);
      worker.answer(1);
      await vi.advanceTimersByTimeAsync(0);
      // Frame1 took 70ms, beyond frame2's nominal 80ms deadline.
      // Frame2 is admitted immediately at110ms, then frame3 at150ms.
      expect(worker.requests.filter(request => request.type === "show").map(request => request.index)).toEqual([0, 1, 2]);
      expect(video.lateFrames).toBe(1);
      await vi.advanceTimersByTimeAsync(39);
      expect(video.shownIndex).toBe(2);
      await vi.advanceTimersByTimeAsync(1);
      expect(video.shownIndex).toBe(3);
    } finally {
      video.close();
    }
  });

  it("nonzero worker service preserves the PTS cadence across a loop boundary", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    try {
      video.setFrameRange([0, 1]);
      video.setLoop(true);
      video.play();
      await vi.advanceTimersByTimeAsync(0);
      worker.outcomes.set(0, { ok: true });
      worker.outcomes.set(1, { ok: true });
      await vi.advanceTimersByTimeAsync(40);
      await vi.advanceTimersByTimeAsync(10);
      worker.answer(1);
      await vi.advanceTimersByTimeAsync(30);
      // Two PTS units per cycle, not two draws plus their worker times.
      expect(worker.requests.filter(request => request.type === "show").map(request => request.index))
        .toEqual([0, 1, 0]);
      await vi.advanceTimersByTimeAsync(10);
      worker.answer(0);
      await vi.advanceTimersByTimeAsync(30);
      expect(worker.requests.filter(request => request.type === "show").map(request => request.index))
        .toEqual([0, 1, 0, 1]);
    } finally {
      video.close();
    }
  });

  it("doubles the rate by re-anchoring, so the next frame is due in half the delta", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    video.play();
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(0);
    await vi.advanceTimersByTimeAsync(40);
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(1);
    video.setPlaybackRate(2);
    await vi.advanceTimersByTimeAsync(19);
    expect(video.shownIndex).toBe(1);
    await vi.advanceTimersByTimeAsync(1);
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(2);
  });

  it("wraps inside the range when loop is set and stops without it", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    video.setFrameRange([0, 1]);
    video.setLoop(true);
    video.play();
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(0);
    await vi.advanceTimersByTimeAsync(40);
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(1);
    await vi.advanceTimersByTimeAsync(40);
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(0);
    await vi.advanceTimersByTimeAsync(40);
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(1);
  });

  it.each(["pause/play", "rate"] as const)("a retired successful cine show cannot re-anchor a restarted run (%s)", async (restart) => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const deliver = worker.onmessage!;
    let held: MessageEvent<VideoWorkerResponse> | null = null;
    let heldOnce = false;
    // The fake worker has already accepted and stamped this publication.
    // Delay only delivery, so a newer show does not turn it into a refusal.
    worker.onmessage = (event) => {
      if (!heldOnce && event.data.type === "shown" && event.data.index === 1 && event.data.ok) {
        heldOnce = true;
        held = event;
      } else deliver(event);
    };
    try {
      video.play();
      await vi.advanceTimersByTimeAsync(40);
      expect(held).not.toBeNull();
      expect(video.shownIndex).toBe(0);
      const interval = restart === "rate" ? 20 : 40;
      if (restart === "rate") video.setPlaybackRate(2);
      else { video.pause(); video.play(); }
      await vi.advanceTimersByTimeAsync(interval);
      expect(video.shownIndex).toBe(1);
      await vi.advanceTimersByTimeAsync(interval / 2);
      deliver(held!);
      await vi.advanceTimersByTimeAsync(0);
      // The next frame remains one rate-adjusted PTS step after the
      // replacement's own frame1, despite the old success arriving between.
      await vi.advanceTimersByTimeAsync(interval / 2);
      expect(video.shownIndex).toBe(2);
      expect(video.lateFrames).toBe(0);
      const beforeDuplicate = worker_requests_of(worker, "show").length;
      await video.setFrame(2);
      expect(worker_requests_of(worker, "show").length).toBe(beforeDuplicate);
    } finally {
      video.close();
    }
  });

  it("counts a late show and never skips a frame silently", async () => {
    const worker = new FakeWorker();
    worker.outcomes.set(1, { ok: true });
    // Hold the overdue successor too, so its independent publication can
    // be observed after frame1 rather than in the same fake-clock tick.
    worker.outcomes.set(2, { ok: true });
    const video = await opened(worker);
    const frames: number[] = [];
    video.onFrame(event => frames.push(event.index));
    video.play();
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(0);
    // Frame 1 is due at 40ms. Its show is held past 80ms, so the schedule
    // must keep frame 0 on the canvas, and show 1 when it settles rather
    // than jumping to 2.
    await vi.advanceTimersByTimeAsync(80);
    expect(video.shownIndex).toBe(0);
    const settled = worker.answer(1);
    void settled;
    await vi.advanceTimersByTimeAsync(0);
    expect(video.shownIndex).toBe(1);
    expect(video.lateFrames).toBe(1);
    expect(frames).toEqual([0, 1]);
    worker.answer(2);
    await vi.advanceTimersByTimeAsync(0);
    expect(frames).toEqual([0, 1, 2]);
    video.pause();
    worker.outcomes.delete(1);
    worker.outcomes.delete(2);
  });
});


describe("provider canvas effect order, consumer pass 14", () => {
  const shows = (worker: FakeWorker) => worker.requests.filter((request) => request.type === "show");

  it("keeps a publication that completed after the retained resize failure", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const frames: number[] = [];
    video.onFrame((event) => frames.push(event.index));
    await video.setFrame(0);
    worker.outcomes.set(5, { ok: true });
    const pending = video.setFrame(5);
    worker.resizeOutcome = { silent: true };
    video.resize(48, 48, 1);
    const resize = worker.heldResizes[0]!;
    // The provider cleared at revision 3, then published frame 5 at 4.
    worker.answer(5, null, { canvasRevision: 4, presentedIndex: 5 });
    await pending;
    worker.respond({ type: "presented", epoch: resize.epoch, geometry: resize.geometry,
      ok: false, changed: true, error: "canvas blit failed", canvasRevision: 3, presentedIndex: null });
    worker.outcomes.delete(5);
    // The retained resize failure is older than the frame 5 publication,
    // so it cannot invalidate the accepted claim: the duplicate still
    // answers locally.
    await video.setFrame(5);
    expect(shows(worker).map((request) => request.index)).toEqual([0, 5]);
    expect(frames).toEqual([0, 5]);
  });
  it("does not restore a publication cleared after it, even if its show reply arrives last", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    await video.setFrame(0);
    worker.outcomes.set(5, { ok: true });
    const pending = video.setFrame(5);
    worker.resizeOutcome = { silent: true };
    video.resize(48, 48, 1);
    const resize = worker.heldResizes[0]!;
    // The fake's own effects open at revision 1 (the accepted open) and
    // 2 (frame 0's publication), so frame 5's publication is revision 3
    // and the later real clear at 4 is newer than it.
    worker.respond({ type: "presented", epoch: resize.epoch, geometry: resize.geometry,
      ok: false, changed: true, error: "canvas blit failed", canvasRevision: 4, presentedIndex: null });
    worker.answer(5, null, { canvasRevision: 3, presentedIndex: 5 });
    await expect(pending).resolves.toBeUndefined();
    // The show reply settles its own promise, and its older snapshot
    // cannot restore the real later clear.
    expect(video.shownIndex).toBe(5);
    expect(video.metadata?.samples).toBe(60);
    worker.outcomes.delete(5);
    // The accepted-presentation claim is the newer clear, so the identical
    // request is issued and its own success re-establishes it.
    await video.setFrame(5);
    expect(shows(worker).map((request) => request.index)).toEqual([0, 5, 5]);
    expect(video.shownIndex).toBe(5);
  });

  it("an older failed resize cannot invalidate a newer show's publication", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const frames: number[] = [];
    video.onFrame((event) => frames.push(event.index));
    await video.setFrame(0);
    worker.outcomes.set(5, { ok: true });
    const pending = video.setFrame(5);
    worker.resizeOutcome = { silent: true };
    video.resize(48, 48, 1);
    const resize = worker.heldResizes[0]!;
    // The provider cleared at revision 3, then published frame 5 at 4.
    worker.answer(5, null, { canvasRevision: 4, presentedIndex: 5 });
    await pending;
    // The retained resize failure is older than the frame 5 publication,
    // so it cannot invalidate the accepted claim: the duplicate still
    // answers locally.
    worker.respond({ type: "presented", epoch: resize.epoch, geometry: resize.geometry,
      ok: false, changed: true, error: "canvas blit failed", canvasRevision: 3, presentedIndex: null });
    worker.outcomes.delete(5);
    await video.setFrame(5);
    expect(shows(worker).map((request) => request.index)).toEqual([0, 5]);
    expect(frames).toEqual([0, 5]);
  });

  it("distinguishes two real publications of the same numeric frame", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    await video.setFrame(5);
    worker.resizeOutcome = { silent: true };
    video.resize(48, 48, 1);
    const resize = worker.heldResizes[0]!;
    worker.outcomes.set(5, { ok: true });
    const pending = video.setFrame(5);
    worker.answer(5, null, { canvasRevision: 4, presentedIndex: 5 });
    await pending;
    worker.respond({ type: "presented", epoch: resize.epoch, geometry: resize.geometry,
      ok: false, changed: true, error: "canvas blit failed", canvasRevision: 3, presentedIndex: null });
    worker.outcomes.delete(5);
    // The failed changed publication arrived with an older revision than
    // the frame's own publication, so it cannot invalidate the accepted
    // claim: the duplicate still answers locally.
    await video.setFrame(5);
    expect(shows(worker)).toHaveLength(2);
  });
});

/** The ids of the presentation batches one worker holds, in post order. */
function heldPresentationIds(worker: FakeWorker): number[] {
  return worker.heldPresentations.map((request) => request.id);
}

/** The command kinds one packed presentation buffer carries, in order. */
function packedKinds(buffer: ArrayBuffer): string[] {
  const view = new DataView(buffer);
  const names: string[] = [];
  let at = 0;
  while (at < buffer.byteLength) {
    const id = view.getUint16(at, true);
    const viewport = view.getUint16(at + 2, true);
    const length = view.getUint32(at + 4, true);
    expect(viewport).toBe(1);
    at += 4 + 4 + length;
    if (id === COMMAND_ID.SetWindow) {
      names.push("SetWindow");
    } else if (id === COMMAND_ID.SetInvert) {
      names.push("SetInvert");
    } else {
      names.push(`command${id}`);
    }
  }
  return names;
}

/** The one animation-frame flush the unit realm runs, the task fallback. */
async function flushBatch(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
}

describe("the presentation getter, LW1's observed readback", () => {
  it("starts null on a fresh source", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    expect(video.presentation).toBeNull();
    await video.open(STREAM);
    expect(video.presentation).toBeNull();
  });

  it("adopts the ready readback's actual nondefault triple, never a hardcoded default", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 85, width: 40, invert: true },
    });
    expect(video.presentation).toEqual({ centre: 85, width: 40, invert: true });
  });

  it("keeps null when the ready readback is absent, so no default stands in", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    worker.respond({ type: "ready", version: "0.1.0", device: [64, 64] });
    expect(video.presentation).toBeNull();
  });

  it("close before the held original ready keeps the public terminal gate: the setter rejects 17 and posts nothing", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    video.close();
    // The original ready reply, delivered after the boundary, is ignored
    // before any state or snapshot mutation.
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 85, width: 40, invert: true },
    });
    expect(video.presentation).toBeNull();
    // The public entry still sees the closed source: an immediate named
    // refusal with no queue and no post through the flush.
    await expect(
      video.setPresentation({ invert: true }),
    ).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Released });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(0);
    // A second late ready cannot restore a live producer either.
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 128, width: 256, invert: false },
    });
    await expect(
      video.setPresentation({ window: { centre: 20, width: 40 } }),
    ).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Released });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(0);
    expect(video.presentation).toBeNull();
  });

  it("close after a live ready keeps the historical observation under a repeated ready, and the setter stays closed", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 85, width: 40, invert: true },
    });
    video.close();
    // A repeated ready after the boundary changes nothing: the retained
    // snapshot is historical state, not a live observation or producer.
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 128, width: 256, invert: false },
    });
    expect(video.presentation).toEqual({ centre: 85, width: 40, invert: true });
    await expect(
      video.setPresentation({ invert: false }),
    ).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Released });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(0);
  });

  it("a worker failure before the held original ready keeps the public terminal gate at 0", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    worker.fail("the video worker failed");
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 85, width: 40, invert: true },
    });
    expect(video.presentation).toBeNull();
    await expect(
      video.setPresentation({ invert: true }),
    ).rejects.toMatchObject({ code: 0 });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(0);
  });

  it("a late ready after a worker failure keeps the historical observation and the failure gate", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 85, width: 40, invert: true },
    });
    worker.fail("the video worker failed");
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 128, width: 256, invert: false },
    });
    expect(video.presentation).toEqual({ centre: 85, width: 40, invert: true });
    await expect(
      video.setPresentation({ invert: false }),
    ).rejects.toMatchObject({ code: 0 });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(0);
  });

  it("a late start failure after close cannot defeat the same terminal gate", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const errors: unknown[] = [];
    video.onError((event) => errors.push(event));
    video.close();
    // The late startup status is ignored before any state mutation: no
    // late error emission and the closed state is retained.
    worker.respond({ type: "startFailed", error: "the module failed to start" });
    expect(errors).toHaveLength(0);
    await expect(
      video.setPresentation({ invert: true }),
    ).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Released });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(0);
  });

  it("a repeated ready cannot replace a newer accepted presentation observation", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 85, width: 40, invert: true },
    });
    await video.open(STREAM);
    const pending = video.setPresentation({ window: { centre: 20, width: 40 } });
    await flushBatch();
    worker.respond({
      type: "presentationSettled",
      id: heldPresentationIds(worker)[0]!,
      ok: true,
      presentation: { centre: 20, width: 40, invert: false },
      canvasRevision: 4,
      presentedIndex: null,
      events: null,
    });
    await pending;
    expect(video.presentation).toEqual({ centre: 20, width: 40, invert: false });
    // The original ready reply, delivered again after the accepted choice,
    // cannot reset the getter to its startup values.
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 85, width: 40, invert: true },
    });
    expect(video.presentation).toEqual({ centre: 20, width: 40, invert: false });
  });

  it("source adoption, refusal and a settled batch do not reset the observation", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 85, width: 40, invert: true },
    });
    await video.open(STREAM);
    expect(video.presentation).toEqual({ centre: 85, width: 40, invert: true });
    const pending = video.setPresentation({ invert: false });
    await flushBatch();
    worker.respond({
      type: "presentationSettled",
      id: heldPresentationIds(worker)[0]!,
      ok: true,
      presentation: { centre: 85, width: 40, invert: false },
      canvasRevision: 4,
      presentedIndex: null,
      events: null,
    });
    const result = await pending;
    expect(result.presentation).toEqual({ centre: 85, width: 40, invert: false });
    expect(video.presentation).toEqual({ centre: 85, width: 40, invert: false });
    // A replacement adopts a new source without resetting the observation.
    await video.open(THREE_STREAM);
    expect(video.presentation).toEqual({ centre: 85, width: 40, invert: false });
  });

  it("an accepted choice's malformed readback creates no getter and reports code 0", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 85, width: 40, invert: true },
    });
    const pending = video.setPresentation({ invert: false });
    await flushBatch();
    worker.respond({
      type: "presentationSettled",
      id: heldPresentationIds(worker)[0]!,
      ok: true,
      presentation: null,
      canvasRevision: 4,
      presentedIndex: null,
      events: null,
    });
    await expect(pending).rejects.toMatchObject({ code: 0 });
    // The observed state is exactly what it was: no getter was created.
    expect(video.presentation).toEqual({ centre: 85, width: 40, invert: true });
  });
  it("a mutated plain-JS result cannot change the getter's later observations", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const pending = video.setPresentation({ window: { centre: 20, width: 40 } });
    await flushBatch();
    worker.respond({
      type: "presentationSettled",
      id: heldPresentationIds(worker)[0]!,
      ok: true,
      presentation: { centre: 20, width: 40, invert: true },
      canvasRevision: 4,
      presentedIndex: null,
      events: null,
    });
    const result = await pending;
    // Plain-JS-style mutation of the caller's own result object. A frozen
    // object refuses the write in this strict realm, which is itself the
    // immutability the contract names.
    let refusedWrite = false;
    try {
      (result.presentation as { centre: number }).centre = 999;
      (result.presentation as { invert: boolean }).invert = false;
    } catch {
      refusedWrite = true;
    }
    expect(refusedWrite || (result.presentation.centre === 20 && result.presentation.invert === true)).toBe(true);
    expect(result.presentation.centre).toBe(20);
    expect(result.presentation.invert).toBe(true);
    // The getter's observation is the frozen adoption, unchanged.
    expect(video.presentation?.centre).toBe(20);
    expect(video.presentation?.invert).toBe(true);
    // And the frozen observation is never an input a missing choice field
    // is filled from: a partial choice after this posts its own field only.
    void video.setPresentation({ invert: false });
    await flushBatch();
    expect(packedKinds(worker.heldPresentations[1]!.commands)).toEqual(["SetInvert"]);
  });
});

describe("setPresentation batches, LW2's one flush", () => {
  it("two choices in one flush travel as one transfer of at most two commands", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const first = video.setPresentation({ window: { centre: 85, width: 40 } });
    const second = video.setPresentation({ invert: true });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(1);
    const request = worker.heldPresentations[0]!;
    expect(packedKinds(request.commands)).toEqual(["SetWindow", "SetInvert"]);
    // One transferred owned buffer per flush.
    const index = worker.requests.findIndex((entry) => entry.type === "presentation");
    const transfers = worker.transferLists[index] ?? [];
    expect(transfers).toHaveLength(1);
    expect(transfers[0]).toBe(request.commands);
    // Every caller shares the one final batch result.
    worker.respond({
      type: "presentationSettled",
      id: request.id,
      ok: true,
      presentation: { centre: 85, width: 40, invert: true },
      canvasRevision: 4,
      presentedIndex: null,
      events: null,
    });
    const [left, right] = await Promise.all([first, second]);
    expect(left).toBe(right);
    expect(left.presentation).toEqual({ centre: 85, width: 40, invert: true });
    expect(left.presentedIndex).toBeNull();
  });

  it("a partial invert preserves the native pair and a partial window preserves the native invert", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    void video.setPresentation({ invert: true });
    await flushBatch();
    expect(packedKinds(worker.heldPresentations[0]!.commands)).toEqual(["SetInvert"]);
    void video.setPresentation({ window: { centre: 20, width: 40 } });
    await flushBatch();
    expect(packedKinds(worker.heldPresentations[1]!.commands)).toEqual(["SetWindow"]);
  });

  it("reset is one two-command batch", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    void video.setPresentation({ window: { centre: 128, width: 256 }, invert: false });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(1);
    expect(packedKinds(worker.heldPresentations[0]!.commands)).toEqual(["SetWindow", "SetInvert"]);
  });

  it("a later call coalesces to the latest pending value of each field", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    void video.setPresentation({ window: { centre: 85, width: 40 } });
    void video.setPresentation({ window: { centre: 20, width: 40 }, invert: true });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(1);
    expect(packedKinds(worker.heldPresentations[0]!.commands)).toEqual(["SetWindow", "SetInvert"]);
    // The latest pending window won.
    const view = new DataView(worker.heldPresentations[0]!.commands);
    expect(view.getFloat64(8, true)).toBe(20);
    expect(view.getFloat64(16, true)).toBe(40);
  });
});

describe("malformed presentation choices refuse locally, LW3", () => {
  it.each([
    ["empty", {}],
    ["unknown key", { window: { centre: 1, width: 2 }, colour: "grey" }],
    ["incomplete window", { window: { centre: 1 } }],
    ["over-keyed window", { window: { centre: 1, width: 2, function: "linear" } }],
    ["nonboolean invert", { invert: "yes" }],
    ["nonfinite centre", { window: { centre: Number.NaN, width: 2 } }],
    ["nonfinite width", { window: { centre: 1, width: Number.POSITIVE_INFINITY } }],
    ["non-f32 centre", { window: { centre: 1e300, width: 2 } }],
    ["width below 1", { window: { centre: 1, width: 0.5 } }],
    ["width narrowing to 0", { window: { centre: 1, width: 1e-320 } }],
    ["nonobject choice", "invert"],
  ] as [string, unknown][])("%s rejects locally with code 0 and posts nothing", async (_name, choice) => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const errors: unknown[] = [];
    video.onError((event) => errors.push(event));
    await expect(video.setPresentation(choice as VideoPresentationChoice)).rejects.toMatchObject({ code: 0 });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(0);
    expect(errors).toHaveLength(0);
  });

  it("an invalid choice never poisons a queued valid one", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const pending = video.setPresentation({ invert: true });
    await expect(
      video.setPresentation({ window: { centre: Number.NaN, width: 2 } }),
    ).rejects.toMatchObject({ code: 0 });
    await flushBatch();
    // The valid choice's batch flushed with only its own field.
    expect(worker.heldPresentations).toHaveLength(1);
    expect(packedKinds(worker.heldPresentations[0]!.commands)).toEqual(["SetInvert"]);
    worker.respond({
      type: "presentationSettled",
      id: heldPresentationIds(worker)[0]!,
      ok: true,
      presentation: { centre: 128, width: 256, invert: true },
      canvasRevision: 4,
      presentedIndex: null,
      events: null,
    });
    await expect(pending).resolves.toMatchObject({
      presentation: { centre: 128, width: 256, invert: true },
      presentedIndex: null,
    });
  });

  it("a narrowed width below 1 is refused after f32 narrowing, matching native decoding", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    // The f64 value 1e-320 survives narrowing as zero, and the width-domain
    // check runs on the narrowed value.
    await expect(
      video.setPresentation({ window: { centre: 1, width: 1e-320 } }),
    ).rejects.toMatchObject({ code: 0 });
    // The smallest f32 width above the domain is admitted.
    const pending = video.setPresentation({ window: { centre: 0, width: 1 } });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(1);
    worker.respond({
      type: "presentationSettled",
      id: heldPresentationIds(worker)[0]!,
      ok: true,
      presentation: { centre: 0, width: 1, invert: false },
      canvasRevision: 4,
      presentedIndex: null,
      events: null,
    });
    await expect(pending).resolves.toBeDefined();
  });
});

describe("presentation terminal cancellation, LW11's shell half", () => {
  it("close rejects the queued batch with 17 and the flush posts nothing", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const pending = video.setPresentation({ invert: true });
    video.close();
    await expect(pending).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Released });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(0);
    expect(worker.released).toBe(1);
  });

  it("worker failure rejects queued and issued callers with 0", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const queued = video.setPresentation({ invert: true });
    await flushBatch();
    const issued = video.setPresentation({ window: { centre: 20, width: 40 } });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(2);
    worker.fail("the video worker failed");
    await expect(queued).rejects.toMatchObject({ code: 0 });
    await expect(issued).rejects.toMatchObject({ code: 0 });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(2);
  });
});

describe("a synchronous flush transport failure settles its own batch", () => {
  it("settles two joined callers with code 0 once, strands nothing and recovers", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    // An unrelated issued show stays pending across the failure.
    worker.outcomes.set(2, { ok: true });
    const shown = video.setFrame(2);
    // The supplied worker throws synchronously when the transferred
    // presentation request is posted.
    const realPostMessage = worker.postMessage.bind(worker);
    worker.postMessage = (request: VideoWorkerCommand, transfer?: Transferable[]): void => {
      if (request.type === "presentation") {
        throw new Error("the transport refused the batch");
      }
      realPostMessage(request, transfer);
    };
    const first = video.setPresentation({ window: { centre: 85, width: 40 } });
    const second = video.setPresentation({ invert: true });
    // The settlement expectations attach before the flush runs, so both
    // rejections are handled from the turn they happen in.
    const firstSettled = expect(first).rejects.toMatchObject({ code: 0, name: "VideoError" });
    const secondSettled = expect(second).rejects.toMatchObject({ code: 0 });
    await flushBatch();
    // Every joined caller settles exactly once with a named code 0, and
    // no uncaught exception escapes the flush callback: the clean run is
    // the proof, since an escaping error would fail the test realm itself.
    await firstSettled;
    await secondSettled;
    expect(worker.heldPresentations).toHaveLength(0);
    // No unrelated pending request was cleared: the issued show still
    // settles through its own reply.
    worker.answer(2);
    await expect(shown).resolves.toBeUndefined();
    // A later valid batch recovers through the same worker.
    worker.postMessage = realPostMessage;
    const third = video.setPresentation({ invert: false });
    await flushBatch();
    expect(worker.heldPresentations).toHaveLength(1);
    worker.respond({
      type: "presentationSettled",
      id: worker.heldPresentations[0]!.id,
      ok: true,
      presentation: { centre: 85, width: 40, invert: false },
      canvasRevision: 4,
      presentedIndex: null,
      events: null,
    });
    const result = await third;
    expect(result.presentation).toEqual({ centre: 85, width: 40, invert: false });
  });
});

describe("stale presentation replies and the readback fence, LW8", () => {
  it("a delayed original reply settles its own result and cannot replace a newer acceptance", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const older = video.setPresentation({ window: { centre: 85, width: 40 } });
    await flushBatch();
    const newer = video.setPresentation({ window: { centre: 20, width: 40 }, invert: true });
    await flushBatch();
    const [olderId, newerId] = heldPresentationIds(worker);
    // B accepts first, at a newer revision.
    worker.respond({
      type: "presentationSettled",
      id: newerId!,
      ok: true,
      presentation: { centre: 20, width: 40, invert: true },
      canvasRevision: 8,
      presentedIndex: 1,
      events: null,
    });
    const newerResult = await newer;
    expect(newerResult.presentedIndex).toBe(1);
    expect(video.presentation).toEqual({ centre: 20, width: 40, invert: true });
    // A's original reply is delivered late, with its own accepted result.
    worker.respond({
      type: "presentationSettled",
      id: olderId!,
      ok: true,
      presentation: { centre: 85, width: 40, invert: false },
      canvasRevision: 5,
      presentedIndex: 2,
      events: null,
    });
    const olderResult = await older;
    expect(olderResult.presentation).toEqual({ centre: 85, width: 40, invert: false });
    // A's own result claims no publication: its revision is older than the
    // association the shell already accepted, and its readback stays below
    // the fence, so neither the getter nor the association moves.
    expect(olderResult.presentedIndex).toBeNull();
    expect(video.presentation).toEqual({ centre: 20, width: 40, invert: true });
  });

  it("a delayed accepted reply cannot revive an association a newer failed publication cleared", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const older = video.setPresentation({ window: { centre: 85, width: 40 } });
    await flushBatch();
    const newer = video.setPresentation({ invert: true });
    await flushBatch();
    const [olderId, newerId] = heldPresentationIds(worker);
    // B's choice is accepted but its blit failed: the association is
    // invalidated and the error rides the resolved result.
    worker.respond({
      type: "presentationSettled",
      id: newerId!,
      ok: true,
      presentation: { centre: 128, width: 256, invert: true },
      code: 0,
      error: "canvas blit failed",
      canvasRevision: 7,
      presentedIndex: null,
      events: null,
    });
    const newerResult = await newer;
    expect(newerResult.error).toBeInstanceOf(VideoError);
    expect(newerResult.error?.code).toBe(0);
    expect(newerResult.presentedIndex).toBeNull();
    // A's accepted reply arrives late. Its older revision cannot revive the
    // cleared association and its id is below the fence.
    worker.respond({
      type: "presentationSettled",
      id: olderId!,
      ok: true,
      presentation: { centre: 85, width: 40, invert: false },
      canvasRevision: 5,
      presentedIndex: 2,
      events: null,
    });
    const olderResult = await older;
    expect(olderResult.presentedIndex).toBeNull();
    expect(video.presentation).toEqual({ centre: 128, width: 256, invert: true });
  });
});

describe("an accepted malformed readback still consumes its known fences", () => {
  it("invalidates the occupied association before the honest rejection, so the same frame posts again", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 85, width: 40, invert: true },
    });
    // Seed an occupied association: show3 accepted and published at
    // revision 2, the claim the stale duplicate fast path would use.
    worker.outcomes.set(3, { ok: true });
    const shown = video.setFrame(3);
    worker.answer(3, null, { canvasRevision: 2, presentedIndex: 3 });
    await shown;
    expect(video.shownIndex).toBe(3);
    // The accepted-but-unpainted choice applies natively, advances the
    // revision to 3 and clears the association, and its copied readback is
    // malformed: the invalidation is consumed before the rejection.
    const pending = video.setPresentation({ invert: true });
    await flushBatch();
    worker.respond({
      type: "presentationSettled",
      id: heldPresentationIds(worker)[0]!,
      ok: true,
      presentation: null,
      canvasRevision: 3,
      presentedIndex: null,
      events: null,
    });
    await expect(pending).rejects.toMatchObject({ code: 0 });
    // The prior getter is kept and no index is adopted from the malformed
    // data.
    expect(video.presentation).toEqual({ centre: 85, width: 40, invert: true });
    // The known acceptance consumed the invalidation, so the same index is
    // no longer claimable: the retry posts instead of fast-pathing.
    const showsBefore = worker.requests.filter((request) => request.type === "show").length;
    const retry = video.setFrame(3);
    worker.answer(3, null, { canvasRevision: 4, presentedIndex: 3 });
    await retry;
    const showsAfter = worker.requests.filter((request) => request.type === "show").length;
    expect(showsAfter).toBe(showsBefore + 1);
  });

  it("a held older accepted reply cannot replace the getter over a newer malformed acceptance", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 85, width: 40, invert: true },
    });
    const older = video.setPresentation({ window: { centre: 85, width: 40 } });
    await flushBatch();
    const newer = video.setPresentation({ invert: true });
    await flushBatch();
    const [olderId, newerId] = heldPresentationIds(worker);
    // The newer choice is accepted but its readback is malformed: the
    // known acceptance advances the fence before the honest rejection.
    worker.respond({
      type: "presentationSettled",
      id: newerId!,
      ok: true,
      presentation: null,
      canvasRevision: 7,
      presentedIndex: null,
      events: null,
    });
    await expect(newer).rejects.toMatchObject({ code: 0 });
    expect(video.presentation).toEqual({ centre: 85, width: 40, invert: true });
    // The older choice's original accepted reply arrives late, with good
    // readback, but its id is below the fence the malformed acceptance
    // advanced: the getter keeps the newer observation.
    worker.respond({
      type: "presentationSettled",
      id: olderId!,
      ok: true,
      presentation: { centre: 85, width: 40, invert: false },
      canvasRevision: 5,
      presentedIndex: 2,
      events: null,
    });
    const olderResult = await older;
    expect(olderResult.presentedIndex).toBeNull();
    expect(video.presentation).toEqual({ centre: 85, width: 40, invert: true });
  });
});

describe("no-frame, failed publication and foreign source results", () => {
  it("an accepted choice without a publication resolves with a null index and no error", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const pending = video.setPresentation({ window: { centre: 85, width: 40 } });
    await flushBatch();
    worker.respond({
      type: "presentationSettled",
      id: heldPresentationIds(worker)[0]!,
      ok: true,
      presentation: { centre: 85, width: 40, invert: false },
      canvasRevision: 4,
      presentedIndex: null,
      events: null,
    });
    const result = await pending;
    expect(result.error).toBeUndefined();
    expect(result.presentedIndex).toBeNull();
    expect(result.presentation).toEqual({ centre: 85, width: 40, invert: false });
  });

  it("a failed publication resolves, does not reject, and names its error", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const pending = video.setPresentation({ invert: true });
    await flushBatch();
    worker.respond({
      type: "presentationSettled",
      id: heldPresentationIds(worker)[0]!,
      ok: true,
      presentation: { centre: 128, width: 256, invert: true },
      code: 0,
      error: "canvas blit failed",
      canvasRevision: 4,
      presentedIndex: null,
      events: null,
    });
    const result = await pending;
    expect(result.error).toBeInstanceOf(VideoError);
    expect(result.error?.code).toBe(0);
    expect(result.presentedIndex).toBeNull();
  });

  it("a native count 0 refusal rejects by name and preserves the observed state", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    worker.respond({
      type: "ready",
      version: "0.1.0",
      device: [64, 64],
      presentation: { centre: 85, width: 40, invert: true },
    });
    const pending = video.setPresentation({ invert: true });
    await flushBatch();
    worker.respond({
      type: "presentationSettled",
      id: heldPresentationIds(worker)[0]!,
      ok: false,
      code: 0,
      error: "the presentation batch was refused by the session",
      presentation: null,
      canvasRevision: 2,
      presentedIndex: null,
      events: null,
    });
    await expect(pending).rejects.toMatchObject({ code: 0 });
    expect(video.presentation).toEqual({ centre: 85, width: 40, invert: true });
  });

  it("a choice flushed under a replaced source accepts without claiming a foreign index", async () => {
    const worker = new FakeWorker();
    const video = await opened(worker);
    const pending = video.setPresentation({ window: { centre: 85, width: 40 } });
    await flushBatch();
    // The replacement adopts a different source epoch before the reply
    // arrives: the held open is answered with epoch 2.
    worker.holdOpens = true;
    const replacement = video.open(THREE_STREAM);
    await flushBatch();
    const held = worker.heldOpens[0]!;
    worker.respond({
      type: "opened",
      id: held.id,
      intent: held.intent,
      ok: true,
      epoch: 2,
      metadata: metadataJson(),
    });
    await replacement;
    worker.respond({
      type: "presentationSettled",
      id: heldPresentationIds(worker)[0]!,
      ok: true,
      presentation: { centre: 85, width: 40, invert: false },
      canvasRevision: 6,
      presentedIndex: 3,
      events: null,
    });
    const result = await pending;
    expect(result.error).toBeUndefined();
    // No foreign index is claimed and no foreign metadata is adopted.
    expect(result.presentedIndex).toBeNull();
    expect(video.presentation).toEqual({ centre: 85, width: 40, invert: false });
    expect(video.metadata?.samples).toBe(60);
  });
});

/**
 * The remote open's CPU controls, through the real source method and the
 * real bounded client over an injected controlled fetch. The worker is the
 * scripted fake above, so these tests prove the shell's own fetching and
 * posting ownership, labelled CPU: no actual wasm, HTTP server or browser
 * runs here, and no native acceptance is claimed.
 */

/** The requested identity triple every test names. */
const UIDS = {
  studyUid: "1.2.826.0.1.3680043.8.498.201.1",
  seriesUid: "1.2.826.0.1.3680043.8.498.201.2",
  instanceUid: "1.2.826.0.1.3680043.8.498.201.3",
};

/** Synthetic Part 10 bytes, whose content only the native provider reads. */
const PART10 = new Uint8Array([0x44, 0x49, 0x43, 0x4d, 1, 2, 3, 4]);

/** Synthetic multipart bytes, never parsed on this side of the boundary. */
const MULTIPART = new Uint8Array([0x2d, 0x2d, 0x62, 0x6e, 0x64, 9, 8, 7]);

/** One deferred promise a test resolves or rejects in its own order. */
function deferred<T>(): {
  promise: Promise<T>;
  resolve: (value: T) => void;
  reject: (error: unknown) => void;
} {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

/** A fetch function whose responses and calls a test scripts. */
class ControlledFetch {
  readonly calls: { url: URL; accept: string; signal: AbortSignal | undefined }[] = [];
  readonly #queue: Promise<Response>[] = [];

  /** Scripts the next call's response, pending until the test resolves it. */
  next(response: Response | Promise<Response>): void {
    this.#queue.push(response instanceof Promise ? response : Promise.resolve(response));
  }

  readonly impl = (input: URL | RequestInfo, init?: RequestInit): Promise<Response> => {
    this.calls.push({
      url: input instanceof URL ? input : new URL(String(input)),
      accept: new Headers(init?.headers).get("Accept") ?? "",
      signal: init?.signal as AbortSignal | undefined,
    });
    const response = this.#queue.shift();
    if (response === undefined) {
      return Promise.reject(new TypeError("no scripted response"));
    }
    return response;
  };
}

function uriResponse(bytes: Uint8Array): Response {
  // A fresh owned ArrayBuffer-backed copy: the concrete buffer type is the
  // BodyInit the Response constructor names, and the helper never retains
  // or detaches the caller's own view.
  return new Response(new Uint8Array(bytes).buffer as ArrayBuffer, {
    status: 200,
    headers: { "Content-Type": "application/dicom" },
  });
}

function rsResponse(bytes: Uint8Array, boundary: string): Response {
  // The same fresh owned copy as the URI helper, one per Response.
  return new Response(new Uint8Array(bytes).buffer as ArrayBuffer, {
    status: 200,
    headers: {
      "Content-Type": `multipart/related; type="application/dicom"; boundary=${boundary}`,
    },
  });
}

function dicomwebRequest(overrides: Partial<VideoDicomwebRequest> = {}): VideoDicomwebRequest {
  return {
    representation: "wado-uri",
    studiesServiceUrl: "https://dicom.example/api",
    wadoUriUrl: "https://dicom.example/wado",
    fetch: () => Promise.reject(new TypeError("unscripted")),
    studyUid: UIDS.studyUid,
    seriesUid: UIDS.seriesUid,
    instanceUid: UIDS.instanceUid,
    ...overrides,
  };
}

type VideoOpenCommand = Extract<VideoWorkerCommand, { type: "open" }>;

function dicomwebOpens(worker: FakeWorker): VideoOpenCommand[] {
  return worker.requests.filter(
    (request): request is VideoOpenCommand =>
      request.type === "open" && request.input.kind === "dicomweb",
  );
}

/** One independently decoded envelope, through its own DataView. */
function decodeEnvelope(bytes: ArrayBuffer): {
  context: { representation: string; expected: Record<string, string>; boundary?: string };
  body: Uint8Array;
} {
  const view = new DataView(bytes);
  expect(view.getUint32(0, true)).toBe(VIDEO_DICOMWEB_ENVELOPE_MAGIC);
  expect(view.getUint32(4, true)).toBe(VIDEO_DICOMWEB_ENVELOPE_VERSION);
  const contextLength = view.getUint32(8, true);
  const bodyLength = view.getUint32(12, true);
  expect(bytes.byteLength).toBe(VIDEO_DICOMWEB_HEADER_BYTES + contextLength + bodyLength);
  const context = JSON.parse(
    new TextDecoder().decode(new Uint8Array(bytes, VIDEO_DICOMWEB_HEADER_BYTES, contextLength)),
  ) as { representation: string; expected: Record<string, string>; boundary?: string };
  const body = new Uint8Array(bytes.slice(VIDEO_DICOMWEB_HEADER_BYTES + contextLength));
  return { context, body };
}

/** Lets the retrieval's own settled continuations run. */
async function settleFetch(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  await new Promise((resolve) => setTimeout(resolve, 0));
}

/**
 * One real signal whose abort listener bookkeeping a test observes, while
 * the signal itself stays live: the add and remove calls are recorded and
 * forwarded, so the source's own listener hygiene is the assertion.
 */
function spiedSignal(): {
  controller: AbortController;
  signal: AbortSignal;
  added: unknown[];
  removed: unknown[];
} {
  const controller = new AbortController();
  const signal = controller.signal;
  const added: unknown[] = [];
  const removed: unknown[] = [];
  const originalAdd = signal.addEventListener.bind(signal);
  const originalRemove = signal.removeEventListener.bind(signal);
  signal.addEventListener = ((type: string, listener: EventListener, options?: AddEventListenerOptions) => {
    if (type === "abort") {
      added.push(listener);
    }
    return originalAdd(type, listener, options);
  }) as typeof signal.addEventListener;
  signal.removeEventListener = ((type: string, listener: EventListener) => {
    if (type === "abort") {
      removed.push(listener);
    }
    return originalRemove(type, listener);
  }) as typeof signal.removeEventListener;
  return { controller, signal, added, removed };
}

describe("the remote open, the real bounded client over a controlled fetch", () => {
  it("retrieves WADO-URI and posts the kind2 envelope under the reserved id and intent", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const fetcher = new ControlledFetch();
    fetcher.next(uriResponse(PART10));
    await video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    const opens = dicomwebOpens(worker);
    expect(opens).toHaveLength(1);
    expect(opens[0]!.id).toBe(1);
    expect(opens[0]!.intent).toBe(1);
    expect(worker.released).toBe(0);
    expect(fetcher.calls).toHaveLength(1);
    expect(fetcher.calls[0]!.url.origin).toBe("https://dicom.example");
    expect(fetcher.calls[0]!.url.pathname).toBe("/wado");
    expect(fetcher.calls[0]!.url.searchParams.get("requestType")).toBe("WADO");
    expect(fetcher.calls[0]!.url.searchParams.get("studyUID")).toBe(UIDS.studyUid);
    expect(fetcher.calls[0]!.url.searchParams.get("seriesUID")).toBe(UIDS.seriesUid);
    expect(fetcher.calls[0]!.url.searchParams.get("objectUID")).toBe(UIDS.instanceUid);
    expect(fetcher.calls[0]!.accept).toBe("application/dicom");
    const decoded = decodeEnvelope(opens[0]!.input.bytes);
    expect(decoded.context).toEqual({
      representation: "uri",
      expected: {
        study_uid: UIDS.studyUid,
        series_uid: UIDS.seriesUid,
        instance_uid: UIDS.instanceUid,
      },
    });
    expect("boundary" in decoded.context).toBe(false);
    expect(Array.from(decoded.body)).toEqual(Array.from(PART10));
  });

  it("retrieves WADO-RS instances and carries the boundary verbatim in the context", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const fetcher = new ControlledFetch();
    fetcher.next(rsResponse(MULTIPART, "synthetic+boundary+7f3a"));
    await video.openDicomweb(dicomwebRequest({ representation: "wado-rs", fetch: fetcher.impl }));
    const opens = dicomwebOpens(worker);
    expect(opens).toHaveLength(1);
    expect(fetcher.calls[0]!.url.pathname).toBe(
      `/api/studies/${UIDS.studyUid}/series/${UIDS.seriesUid}/instances/${UIDS.instanceUid}`,
    );
    expect(fetcher.calls[0]!.accept).toBe('multipart/related; type="application/dicom"; transfer-syntax=*');
    const decoded = decodeEnvelope(opens[0]!.input.bytes);
    expect(decoded.context).toEqual({
      representation: "rs",
      boundary: "synthetic+boundary+7f3a",
      expected: {
        study_uid: UIDS.studyUid,
        series_uid: UIDS.seriesUid,
        instance_uid: UIDS.instanceUid,
      },
    });
    expect(Array.from(decoded.body)).toEqual(Array.from(MULTIPART));
  });

  it("captures the request primitives once, ignoring later caller mutation", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const fetcher = new ControlledFetch();
    fetcher.next(uriResponse(PART10));
    const request = dicomwebRequest({ fetch: fetcher.impl });
    const pending = video.openDicomweb(request);
    (request as { studyUid: string }).studyUid = "1.2.3";
    (request as { representation: string }).representation = "wado-rs";
    (request as { fetch: unknown }).fetch = () => Promise.reject(new TypeError("mutated"));
    await pending;
    expect(fetcher.calls[0]!.url.searchParams.get("studyUID")).toBe(UIDS.studyUid);
    expect(fetcher.calls[0]!.accept).toBe("application/dicom");
    const decoded = decodeEnvelope(dicomwebOpens(worker)[0]!.input.bytes);
    expect(decoded.context.representation).toBe("uri");
    expect(decoded.context.expected.study_uid).toBe(UIDS.studyUid);
  });

  it("a newer valid open retires an older fetching one with 16 and no late post", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const fetcher = new ControlledFetch();
    const heldA = deferred<Response>();
    fetcher.next(heldA.promise);
    const older = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    const heldB = deferred<Response>();
    fetcher.next(heldB.promise);
    const newer = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    await expect(older).rejects.toMatchObject({ name: "VideoError", code: VIDEO_ERROR_CODES.Superseded });
    expect(dicomwebOpens(worker)).toHaveLength(0);
    // The retired fetch's losing completion is observed and posts nothing.
    heldA.resolve(uriResponse(PART10));
    await settleFetch();
    expect(dicomwebOpens(worker)).toHaveLength(0);
    heldB.resolve(uriResponse(PART10));
    await newer;
    const opens = dicomwebOpens(worker);
    expect(opens).toHaveLength(1);
    // The retired fetch's id and intent were consumed by its own issue, so
    // the newer one carries the next intent with no fresh allocation.
    expect(opens[0]!.id).toBe(2);
    expect(opens[0]!.intent).toBe(2);
  });

  it("a newer valid local open retires an older fetching one the same way", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const fetcher = new ControlledFetch();
    const held = deferred<Response>();
    fetcher.next(held.promise);
    const older = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    const local = video.open(STREAM);
    await expect(older).rejects.toMatchObject({ name: "VideoError", code: VIDEO_ERROR_CODES.Superseded });
    held.resolve(uriResponse(PART10));
    await settleFetch();
    expect(dicomwebOpens(worker)).toHaveLength(0);
    const localOpens = worker.requests.filter(
      (request): request is VideoOpenCommand =>
        request.type === "open" && request.input.kind !== "dicomweb",
    );
    expect(localOpens).toHaveLength(1);
    expect(localOpens[0]!.intent).toBe(2);
    worker.respond({
      type: "opened",
      id: localOpens[0]!.id,
      intent: localOpens[0]!.intent,
      ok: true,
      epoch: 3,
      metadata: metadataJson(),
    });
    await local;
  });

  it("a malformed or already aborted request cannot poison an older fetching one", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const fetcher = new ControlledFetch();
    const held = deferred<Response>();
    fetcher.next(held.promise);
    const older = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    const refused: Promise<void>[] = [
      video.openDicomweb(dicomwebRequest({ studyUid: "not a uid", fetch: fetcher.impl })),
      video.openDicomweb(dicomwebRequest({ representation: "qido" as "wado-uri", fetch: fetcher.impl })),
      video.openDicomweb({ ...dicomwebRequest(), extra: true } as unknown as VideoDicomwebRequest),
      video.openDicomweb(dicomwebRequest({ fetch: "not callable" as unknown as typeof fetch })),
      video.openDicomweb(dicomwebRequest({ studiesServiceUrl: "not absolute", fetch: fetcher.impl })),
      video.openDicomweb(dicomwebRequest({ signal: AbortSignal.abort("x"), fetch: fetcher.impl })),
    ];
    for (const pending of refused) {
      const error = await pending.then(() => null, (cause: unknown) => cause);
      expect(
        (error instanceof VideoError && error.code === 0) ||
        (error instanceof DicomwebError && error.code === "Aborted") ||
        error instanceof OcelliError,
      ).toBe(true);
    }
    // None of the refusals retired the older fetch, and none consumed an
    // intent, so the older one still posts under its own reservation.
    held.resolve(uriResponse(PART10));
    await settleFetch();
    await older;
    const opens = dicomwebOpens(worker);
    expect(opens).toHaveLength(1);
    expect(opens[0]!.id).toBe(1);
    expect(opens[0]!.intent).toBe(1);
  });

  it("an accepted A adopts while a newer B fetch is pending or later fails", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const fetcher = new ControlledFetch();
    worker.holdOpens = true;
    fetcher.next(uriResponse(PART10));
    const a = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    await settleFetch();
    const heldB = deferred<Response>();
    fetcher.next(heldB.promise);
    const b = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    const opens = dicomwebOpens(worker);
    expect(opens).toHaveLength(1);
    worker.holdOpens = false;
    worker.respond({
      type: "opened",
      id: opens[0]!.id,
      intent: opens[0]!.intent,
      ok: true,
      epoch: 5,
      metadata: metadataJson(7),
    });
    await a;
    // The actual acceptance stands while B is still fetching.
    expect(video.metadata?.samples).toBe(7);
    expect(video.metadata).not.toBeNull();
    heldB.reject(new TypeError("down"));
    await expect(b).rejects.toBeInstanceOf(DicomwebError);
    // An unposted B failure changes no accepted fact.
    expect(video.metadata?.samples).toBe(7);
  });

  it("an older accepted reply cannot unseat a newer actual acceptance", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const fetcher = new ControlledFetch();
    worker.holdOpens = true;
    fetcher.next(uriResponse(PART10));
    const a = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    await settleFetch();
    fetcher.next(uriResponse(PART10));
    const b = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    await settleFetch();
    const opens = dicomwebOpens(worker);
    expect(opens).toHaveLength(2);
    // The newer B is accepted first, then the older A's own reply arrives.
    worker.holdOpens = false;
    worker.respond({
      type: "opened",
      id: opens[1]!.id,
      intent: opens[1]!.intent,
      ok: true,
      epoch: 6,
      metadata: metadataJson(9),
    });
    await b;
    worker.respond({
      type: "opened",
      id: opens[0]!.id,
      intent: opens[0]!.intent,
      ok: true,
      epoch: 5,
      metadata: metadataJson(7),
    });
    await a;
    // A settles by its own acceptance and changes nothing.
    expect(video.metadata?.samples).toBe(9);
  });

  it("a fetched open's own native 15 refusal stays a VideoError 15, not a CommitRefused", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const errors: { code: number; message: string }[] = [];
    video.onError((event) => errors.push({ code: event.code, message: event.message }));
    worker.openRefusal = { code: VIDEO_ERROR_CODES.Commit, error: "the native commit refused" };
    const fetcher = new ControlledFetch();
    fetcher.next(uriResponse(PART10));
    await expect(video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }))).rejects.toMatchObject({
      name: "VideoError",
      code: VIDEO_ERROR_CODES.Commit,
      message: "the native commit refused",
    });
    expect(errors).toEqual([{ code: VIDEO_ERROR_CODES.Commit, message: "the native commit refused" }]);
  });

  it("an unposted HTTP failure rejects by name and emits no playback error", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const errors: unknown[] = [];
    video.onError((event) => errors.push(event));
    const fetcher = new ControlledFetch();
    fetcher.next(Promise.reject(new TypeError("down")));
    await expect(video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }))).rejects.toMatchObject({
      name: "DicomwebError",
      code: "Network",
    });
    expect(errors).toEqual([]);
    expect(dicomwebOpens(worker)).toHaveLength(0);
    const failing = new Response("no", { status: 503 });
    fetcher.next(failing);
    await expect(video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }))).rejects.toMatchObject({
      name: "DicomwebError",
      code: "HttpStatus",
    });
    expect(errors).toEqual([]);
    expect(dicomwebOpens(worker)).toHaveLength(0);
  });

  it("a user abort before the post aborts the owned HTTP and never posts or releases", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const errors: unknown[] = [];
    video.onError((event) => errors.push(event));
    const fetcher = new ControlledFetch();
    const held = deferred<Response>();
    fetcher.next(held.promise);
    const controller = new AbortController();
    const pending = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl, signal: controller.signal }));
    controller.abort();
    await expect(pending).rejects.toMatchObject({ name: "DicomwebError", code: "Aborted" });
    // The owned HTTP controller was aborted with the user's signal.
    expect(fetcher.calls[0]!.signal?.aborted).toBe(true);
    expect(dicomwebOpens(worker)).toHaveLength(0);
    expect(worker.released).toBe(0);
    expect(errors).toEqual([]);
    // A completion that ignores the abort posts nothing.
    held.resolve(uriResponse(PART10));
    await settleFetch();
    expect(dicomwebOpens(worker)).toHaveLength(0);
  });

  it("an abort after the post never rejects the posted open's own outcome", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const fetcher = new ControlledFetch();
    fetcher.next(uriResponse(PART10));
    worker.holdOpens = true;
    const controller = new AbortController();
    const pending = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl, signal: controller.signal }));
    await settleFetch();
    expect(dicomwebOpens(worker)).toHaveLength(1);
    controller.abort();
    const open = dicomwebOpens(worker)[0]!;
    worker.holdOpens = false;
    worker.respond({ type: "opened", id: open.id, intent: open.intent, ok: true, epoch: 4, metadata: metadataJson() });
    await pending;
    expect(video.metadata?.samples).toBe(60);
  });

  it("close aborts a fetching open with 17 and its late completion posts nothing", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const fetcher = new ControlledFetch();
    const held = deferred<Response>();
    fetcher.next(held.promise);
    const pending = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    const closeExpected = expect(pending).rejects.toMatchObject({
      name: "VideoError",
      code: VIDEO_ERROR_CODES.Released,
    });
    video.close();
    await closeExpected;
    expect(worker.released).toBe(1);
    expect(fetcher.calls[0]!.signal?.aborted).toBe(true);
    held.resolve(uriResponse(PART10));
    await settleFetch();
    expect(dicomwebOpens(worker)).toHaveLength(0);
  });

  it("worker death aborts a fetching open with 0 and its late completion posts nothing", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const errors: { code: number; message: string }[] = [];
    video.onError((event) => errors.push({ code: event.code, message: event.message }));
    const fetcher = new ControlledFetch();
    const held = deferred<Response>();
    fetcher.next(held.promise);
    const pending = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    const deathExpected = expect(pending).rejects.toMatchObject({
      name: "VideoError",
      code: 0,
      message: "boom",
    });
    worker.fail("boom");
    await deathExpected;
    expect(errors).toEqual([{ code: 0, message: "boom" }]);
    expect(fetcher.calls[0]!.signal?.aborted).toBe(true);
    held.resolve(uriResponse(PART10));
    await settleFetch();
    expect(dicomwebOpens(worker)).toHaveLength(0);
  });

  it("a throwing post cleans only its own entry at 0 and a later valid request works", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const fetcher = new ControlledFetch();
    let thrown = false;
    const original = worker.postMessage.bind(worker);
    worker.postMessage = (request: VideoWorkerCommand, transfer?: Transferable[]): void => {
      if (request.type === "open" && request.input.kind === "dicomweb" && !thrown) {
        thrown = true;
        throw new TypeError("post refused");
      }
      original(request, transfer);
    };
    fetcher.next(uriResponse(PART10));
    const first = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    await expect(first).rejects.toMatchObject({
      name: "VideoError",
      code: 0,
      // Static by contract: the host's own postMessage message is never
      // echoed into the refusal sentence.
      message: "the dicomweb open could not be posted",
    });
    expect(dicomwebOpens(worker)).toHaveLength(0);
    fetcher.next(uriResponse(PART10));
    await video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    const opens = dicomwebOpens(worker);
    expect(opens).toHaveLength(1);
    // The failed entry's own id and intent were consumed once, and the
    // retry allocated its own fresh ones.
    expect(opens[0]!.id).toBe(2);
    expect(opens[0]!.intent).toBe(2);
  });

  it("a throwing local post cleans only its own entry at 0 and a late reply for it is ignored", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const errors: unknown[] = [];
    video.onError((event) => errors.push(event));
    const fetcher = new ControlledFetch();
    const heldRemote = deferred<Response>();
    fetcher.next(heldRemote.promise);
    const remote = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    // The local post throws once; the retry's own post passes through.
    let thrown = false;
    const original = worker.postMessage.bind(worker);
    worker.postMessage = (request: VideoWorkerCommand, transfer?: Transferable[]): void => {
      if (request.type === "open" && request.input.kind !== "dicomweb" && !thrown) {
        thrown = true;
        throw new TypeError("post refused");
      }
      original(request, transfer);
    };
    const local = video.open(STREAM);
    // The valid local open retired the older fetching remote with 16, and
    // its own failed post settles once with the static code 0 sentence.
    await expect(remote).rejects.toMatchObject({ name: "VideoError", code: VIDEO_ERROR_CODES.Superseded });
    await expect(local).rejects.toMatchObject({
      name: "VideoError",
      code: 0,
      message: "the video open could not be posted",
    });
    expect(errors).toEqual([]);
    expect(dicomwebOpens(worker)).toHaveLength(0);
    // The late remote completion finds no pending entry and posts nothing.
    heldRemote.resolve(uriResponse(PART10));
    await settleFetch();
    expect(dicomwebOpens(worker)).toHaveLength(0);
    // A late opened reply under the failed local id finds no entry: it is
    // ignored and adopts nothing.
    worker.respond({
      type: "opened",
      id: 2,
      intent: 2,
      ok: true,
      epoch: 3,
      metadata: metadataJson(),
    });
    expect(video.metadata).toBeNull();
    // The next valid retry works unchanged.
    await video.open(STREAM);
    expect(video.metadata?.samples).toBe(60);
  });

  it("reaches POSTED with the user listener removed while the native open is held", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const fetcher = new ControlledFetch();
    fetcher.next(uriResponse(PART10));
    worker.holdOpens = true;
    const { signal, added, removed, controller } = spiedSignal();
    const pending = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl, signal }));
    await settleFetch();
    // The envelope is posted and the native open is held, and the user's
    // abort listener is already the removed one.
    expect(dicomwebOpens(worker)).toHaveLength(1);
    expect(worker.heldOpens).toHaveLength(1);
    expect(worker.released).toBe(0);
    expect(added).toHaveLength(1);
    expect(removed).toEqual(added);
    // An abort after the post is inert while the native outcome is held.
    controller.abort();
    const held = worker.heldOpens[0]!;
    worker.holdOpens = false;
    worker.respond({
      type: "opened",
      id: held.id,
      intent: held.intent,
      ok: true,
      epoch: 4,
      metadata: metadataJson(),
    });
    await pending;
    expect(video.metadata?.samples).toBe(60);
  });

  it("the named missing-capture fallback disposes the owned fetch and rejects once at 0", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const errors: unknown[] = [];
    video.onError((event) => errors.push(event));
    const fetcher = new ControlledFetch();
    // The existing client's own method resolves without the receive
    // callback ever running, so the cell stays empty: the named fallback
    // is the preparation failure under test.
    const retrieve = vi
      .spyOn(DicomwebClient.prototype, "retrieveWadoUri")
      .mockResolvedValue(undefined);
    try {
      const { signal, added, removed, controller } = spiedSignal();
      const pending = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl, signal }));
      await expect(pending).rejects.toMatchObject({
        name: "VideoError",
        code: 0,
        message: "the dicomweb response body was not captured",
      });
      expect(added).toHaveLength(1);
      expect(removed).toEqual(added);
      // The caller's own signal was never aborted: the disposal owns the
      // entry's own HTTP controller, whose signal this retrieval carried
      // as its fourth argument and which the disposal aborted even though
      // no fetch used it.
      expect(controller.signal.aborted).toBe(false);
      const ownedSignal = retrieve.mock.calls[0]![3] as AbortSignal;
      expect(ownedSignal).not.toBe(signal);
      expect(ownedSignal.aborted).toBe(true);
      expect(dicomwebOpens(worker)).toHaveLength(0);
      expect(worker.released).toBe(0);
      expect(errors).toEqual([]);
    } finally {
      retrieve.mockRestore();
    }
    // The next valid request works unchanged.
    fetcher.next(uriResponse(PART10));
    await video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    expect(dicomwebOpens(worker)).toHaveLength(1);
  });

  it("an encoder refusal preserves the OcelliError, disposes the owned fetch and removes the listener", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const errors: unknown[] = [];
    video.onError((event) => errors.push(event));
    const fetcher = new ControlledFetch();
    // The retrieval itself succeeds, so the refusal can only come from the
    // encoder branch, never from a transport error the broad OcelliError
    // check would mistake for it.
    fetcher.next(uriResponse(PART10));
    const { signal, added, removed, controller } = spiedSignal();
    encoderFault.enabled = true;
    encoderFault.calls = 0;
    try {
      const pending = video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl, signal }));
      const cause = await pending.then(
        () => null,
        (error: unknown) => error,
      );
      // The fault branch ran exactly once, and the refusal is its own
      // exact OcelliError, not a DicomwebError transport wrapper.
      expect(encoderFault.calls).toBe(1);
      expect(cause).toBeInstanceOf(OcelliError);
      expect(cause).not.toBeInstanceOf(DicomwebError);
      expect((cause as OcelliError).code).toBe("InvalidValue");
      expect((cause as OcelliError).message).toBe("the spied video dicomweb encoder refused the response");
      expect(added).toHaveLength(1);
      expect(removed).toEqual(added);
      // The caller's own signal stays live, and the retrieval's own
      // signal, the entry's owned HTTP controller's, is the one the
      // disposal aborted.
      expect(controller.signal.aborted).toBe(false);
      expect(fetcher.calls[0]!.signal?.aborted).toBe(true);
      expect(dicomwebOpens(worker)).toHaveLength(0);
      expect(worker.released).toBe(0);
      expect(errors).toEqual([]);
    } finally {
      encoderFault.enabled = false;
      encoderFault.calls = 0;
    }
    // The next valid request works unchanged.
    fetcher.next(uriResponse(PART10));
    await video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl }));
    expect(dicomwebOpens(worker)).toHaveLength(1);
  });

  it("the new local refusals stay static and never echo request-controlled text", async () => {
    const worker = new FakeWorker();
    const video = source(worker);
    const errors: unknown[] = [];
    video.onError((event) => errors.push(event));
    const refusalOf = (pending: Promise<void>): Promise<VideoError | null> =>
      pending.then(
        () => null,
        (cause: unknown) => cause as VideoError,
      );
    // An unknown property whose synthetic name is a URL. The outer
    // normalization catch is the static wall: every synchronous refusal
    // inside it, this one included, surfaces as the one static sentence.
    const urlKey = "https://attacker.example/leak?study=1.2.3";
    const unknownKey = await refusalOf(
      video.openDicomweb({ ...dicomwebRequest(), [urlKey]: true } as unknown as VideoDicomwebRequest),
    );
    expect(unknownKey).toBeInstanceOf(VideoError);
    expect(unknownKey!.code).toBe(0);
    expect(unknownKey!.message).toBe("the dicomweb request was refused");
    expect(unknownKey!.message).not.toContain("attacker.example");
    // A caller getter throwing a plain Error with a synthetic UID.
    const uidMarker = "1.2.826.0.1.3680043.8.498.999.leak";
    const getterRequest = dicomwebRequest();
    Object.defineProperty(getterRequest, "studyUid", {
      get() {
        throw new Error(`transport down for ${uidMarker}`);
      },
    });
    const getterError = await refusalOf(video.openDicomweb(getterRequest));
    expect(getterError).toBeInstanceOf(VideoError);
    expect(getterError!.code).toBe(0);
    expect(getterError!.message).toBe("the dicomweb request was refused");
    expect(getterError!.message).not.toContain(uidMarker);
    // A caller getter throwing a VideoError cannot bypass the static
    // normalization either.
    const videoGetterRequest = dicomwebRequest();
    Object.defineProperty(videoGetterRequest, "seriesUid", {
      get() {
        throw new VideoError(0, `native leak ${uidMarker}`);
      },
    });
    const getterVideoError = await refusalOf(video.openDicomweb(videoGetterRequest));
    expect(getterVideoError).toBeInstanceOf(VideoError);
    expect(getterVideoError!.code).toBe(0);
    expect(getterVideoError!.message).toBe("the dicomweb request was refused");
    expect(getterVideoError!.message).not.toContain(uidMarker);
    // A controlled post throwing a synthetic body marker.
    const bodyMarker = "--synthetic-body-leak--";
    worker.postMessage = (): void => {
      throw new TypeError(`envelope ${bodyMarker} refused by the host`);
    };
    const fetcher = new ControlledFetch();
    fetcher.next(uriResponse(PART10));
    const postThrow = await refusalOf(video.openDicomweb(dicomwebRequest({ fetch: fetcher.impl })));
    expect(postThrow).toBeInstanceOf(VideoError);
    expect(postThrow!.code).toBe(0);
    expect(postThrow!.message).toBe("the dicomweb open could not be posted");
    expect(postThrow!.message).not.toContain(bodyMarker);
    // Every one of these is an unposted fault: no playback error.
    expect(errors).toEqual([]);
    expect(dicomwebOpens(worker)).toHaveLength(0);
  });
});

describe("loadVideo's initial dicomweb input, one reservation across startup and HTTP", () => {
  /** The dicomweb variant of the loader options, overridable per test. */
  const DICOMWEB_LOAD = (
    canvas: HTMLCanvasElement,
    overrides: Partial<VideoDicomwebRequest> = {},
    extra: Record<string, unknown> = {},
  ): VideoSourceOptions => ({
    canvas,
    moduleUrl: "/wasm/ocelli_wasm.js",
    dicomweb: dicomwebRequest(overrides),
    ...extra,
  } as VideoSourceOptions);

  /** A worker whose start command is recorded and never answered. */
  function silentWorker(): FakeWorker {
    const worker = new FakeWorker();
    worker.postMessage = (): void => {};
    return worker;
  }

  /** A canvas stub that counts its own transfer. */
  function countedCanvas(): { canvas: HTMLCanvasElement; transfers: () => number } {
    let transfers = 0;
    const canvas = {
      transferControlToOffscreen: () => {
        transfers += 1;
        return {};
      },
      getBoundingClientRect: () => ({ width: 64, height: 64 }),
    } as unknown as HTMLCanvasElement;
    return { canvas, transfers: () => transfers };
  }

  /**
   * A held-start customize: every post is recorded and answered by
   * nothing, so the load parks inside its pre-ready startup wait and the
   * test delivers each reply itself, in its own order.
   */
  function heldStartWorker(): (stub: FakeWorker) => void {
    return (stub) => {
      stub.postMessage = (request: VideoWorkerCommand, transfer?: Transferable[]): void => {
        stub.requests.push(request);
        stub.transferLists.push(transfer ?? []);
      };
    };
  }

  it.each(["zzUnknown", Symbol("zzUnknown")])(
    "refuses unknown own option %s before startup and accepts the corrected load",
    async (unknownKey) => {
      const { canvas, transfers } = countedCanvas();
      const supplied = new FakeWorker();
      const worker = vi.fn(() => supplied as unknown as Worker);
      const fetcher = new ControlledFetch();
      fetcher.next(uriResponse(PART10));
      const options = DICOMWEB_LOAD(canvas, { fetch: fetcher.impl }, { worker });

      await expect(loadVideo({ ...options, [unknownKey]: true })).rejects.toMatchObject({
        name: "OcelliError",
        code: "UnknownOption",
        option: String(unknownKey),
      });
      expect(transfers()).toBe(0);
      expect(worker).not.toHaveBeenCalled();
      expect(fetcher.calls).toHaveLength(0);

      const video = await loadVideo(options);
      video.close();
      expect(transfers()).toBe(1);
      expect(worker).toHaveBeenCalledTimes(1);
      expect(fetcher.calls).toHaveLength(1);
      expect(dicomwebOpens(supplied)).toHaveLength(1);
    },
  );

  it("loads the initial video from WADO-URI and posts the envelope under the pre-ready reservation", async () => {
    await withStubbedWorker(null, async (created) => {
      const fetcher = new ControlledFetch();
      fetcher.next(uriResponse(PART10));
      const source = await loadVideo(DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl }));
      expect(created).toHaveLength(1);
      expect(created[0]?.terminated).toBe(0);
      // The canvas transferred with the start command, and the open is
      // the same id and intent the reservation stamped before ready ran.
      const opens = dicomwebOpens(created[0]!);
      expect(opens).toHaveLength(1);
      expect(opens[0]!.id).toBe(1);
      expect(opens[0]!.intent).toBe(1);
      const start = created[0]!.requests[0];
      expect(start?.type).toBe("start");
      expect(created[0]!.transferLists[0]).toHaveLength(1);
      const decoded = decodeEnvelope(opens[0]!.input.bytes);
      expect(decoded.context).toEqual({
        representation: "uri",
        expected: {
          study_uid: UIDS.studyUid,
          series_uid: UIDS.seriesUid,
          instance_uid: UIDS.instanceUid,
        },
      });
      expect(Array.from(decoded.body)).toEqual(Array.from(PART10));
      expect(fetcher.calls[0]!.url.searchParams.get("studyUID")).toBe(UIDS.studyUid);
      expect(fetcher.calls[0]!.accept).toBe("application/dicom");
      source.close();
      expect(created[0]?.terminated).toBe(1);
    });
  });

  it("loads the initial video from WADO-RS with the boundary verbatim and the same reservation", async () => {
    await withStubbedWorker(null, async (created) => {
      const fetcher = new ControlledFetch();
      fetcher.next(rsResponse(MULTIPART, "synthetic+boundary+7f3a"));
      await loadVideo(DICOMWEB_LOAD(canvasStub(), { representation: "wado-rs", fetch: fetcher.impl }));
      const opens = dicomwebOpens(created[0]!);
      expect(opens).toHaveLength(1);
      expect(opens[0]!.id).toBe(1);
      expect(opens[0]!.intent).toBe(1);
      expect(fetcher.calls[0]!.url.pathname).toBe(
        `/api/studies/${UIDS.studyUid}/series/${UIDS.seriesUid}/instances/${UIDS.instanceUid}`,
      );
      const decoded = decodeEnvelope(opens[0]!.input.bytes);
      expect(decoded.context).toEqual({
        representation: "rs",
        boundary: "synthetic+boundary+7f3a",
        expected: {
          study_uid: UIDS.studyUid,
          series_uid: UIDS.seriesUid,
          instance_uid: UIDS.instanceUid,
        },
      });
    });
  });

  it("captures the initial request once, ignoring later mutation across the awaits", async () => {
    await withStubbedWorker(null, async (created) => {
      const fetcher = new ControlledFetch();
      // The controlled response is held: it stays provably pending until
      // the test resolves it.
      const body = deferred<Response>();
      fetcher.next(body.promise);
      const request = dicomwebRequest({ fetch: fetcher.impl });
      const pending = loadVideo(DICOMWEB_LOAD(canvasStub(), {}, { dicomweb: request }));
      // Actual ready is held too: the start command is posted and answered
      // by nothing, so the load is parked inside its pre-ready startup
      // wait with no retrieval started.
      await settleFetch();
      expect(created[0]!.requests.map((entry) => entry.type)).toEqual(["start"]);
      expect(fetcher.calls).toHaveLength(0);
      // The first mutation happens while actual ready is provably pending.
      (request as { studyUid: string }).studyUid = "1.2.3";
      (request as { representation: string }).representation = "wado-rs";
      (request as { fetch: unknown }).fetch = () => Promise.reject(new TypeError("mutated"));
      // Releasing the ready starts the retrieval, and what runs is the
      // captured request: the original fetch primitive and the original
      // UID, while the controlled response is still pending.
      created[0]!.respond({ type: "ready", version: "0.1.0", device: [64, 64] });
      await settleFetch();
      expect(fetcher.calls).toHaveLength(1);
      expect(fetcher.calls[0]!.url.searchParams.get("studyUID")).toBe(UIDS.studyUid);
      expect(fetcher.calls[0]!.accept).toBe("application/dicom");
      // The second mutation happens while the controlled response is
      // provably pending.
      (request as { studyUid: string }).studyUid = "9.9.9";
      (request as { representation: string }).representation = "wado-rs";
      (request as { fetch: unknown }).fetch = () => Promise.reject(new TypeError("mutated again"));
      body.resolve(uriResponse(PART10));
      await settleFetch();
      // The one real fetch and the posted envelope carry the exact
      // original fields; the mutated primitives were never consumed.
      expect(fetcher.calls).toHaveLength(1);
      const opens = dicomwebOpens(created[0]!);
      expect(opens).toHaveLength(1);
      const decoded = decodeEnvelope(opens[0]!.input.bytes);
      expect(decoded.context.representation).toBe("uri");
      expect(decoded.context.expected).toEqual({
        study_uid: UIDS.studyUid,
        series_uid: UIDS.seriesUid,
        instance_uid: UIDS.instanceUid,
      });
      // The held-open post is answered by the test itself, so the load
      // settles and hands off.
      created[0]!.respond({
        type: "opened",
        id: opens[0]!.id,
        intent: opens[0]!.intent,
        ok: true,
        epoch: 1,
        metadata: metadataJson(),
      });
      const source = await pending;
      source.close();
    }, heldStartWorker());
  });

  it("refuses a malformed or combined initial input before the canvas transfers", async () => {
    await withStubbedWorker(null, async (created) => {
      const fetcher = new ControlledFetch();
      // The counted canvas is shared by every refusal, so its counter is
      // the transfer oracle for all of them at once.
      const { canvas, transfers } = countedCanvas();
      const badUid = DICOMWEB_LOAD(canvas, { studyUid: "not a uid", fetch: fetcher.impl });
      await expect(loadVideo(badUid)).rejects.toBeInstanceOf(VideoControlRefused);
      const uncallable = DICOMWEB_LOAD(canvas, { fetch: "not callable" as unknown as typeof fetch });
      await expect(loadVideo(uncallable)).rejects.toBeInstanceOf(VideoControlRefused);
      const both = DICOMWEB_LOAD(canvas, { fetch: fetcher.impl }, { stream: STREAM });
      await expect(loadVideo(both)).rejects.toBeInstanceOf(VideoControlRefused);
      // No transfer ever ran, no worker was ever constructed and no HTTP
      // ever started.
      expect(transfers()).toBe(0);
      expect(created).toHaveLength(0);
      expect(fetcher.calls).toHaveLength(0);
    });
  });

  it("refuses a bounded-client configuration before the canvas transfers, each by its own name", async () => {
    await withStubbedWorker(null, async (created) => {
      const fetcher = new ControlledFetch();
      const { canvas, transfers } = countedCanvas();
      // Every other field valid, the endpoint invalid: the bounded
      // client's own constructor validation is the refusal, preserved by
      // name, and it is not the loader's malformed-shape wrapper.
      const badEndpoint = DICOMWEB_LOAD(canvas, {
        studiesServiceUrl: "not an absolute url",
        fetch: fetcher.impl,
      });
      const endpointError = await loadVideo(badEndpoint).then(() => null, (cause: unknown) => cause);
      expect(endpointError).toBeInstanceOf(OcelliError);
      expect(endpointError).not.toBeInstanceOf(VideoControlRefused);
      expect((endpointError as OcelliError).code).toBe("InvalidOptions");
      expect((endpointError as OcelliError).message).toBe(
        "studiesServiceUrl is not a valid absolute URL",
      );
      // Every other field valid, the cache policy invalid: the request
      // shape's own refusal, and not the bounded client's constructor.
      const badCache = DICOMWEB_LOAD(canvas, {
        cache: "force-cache" as DicomwebCacheMode,
        fetch: fetcher.impl,
      });
      const cacheError = await loadVideo(badCache).then(() => null, (cause: unknown) => cause);
      expect(cacheError).toBeInstanceOf(VideoControlRefused);
      expect(cacheError).not.toBeInstanceOf(OcelliError);
      expect((cacheError as VideoControlRefused).control).toBe("dicomweb");
      expect((cacheError as VideoControlRefused).message).toBe(
        "the dicomweb request was refused",
      );
      // Both configuration refusals ran before the transfer, the worker
      // and the HTTP.
      expect(transfers()).toBe(0);
      expect(created).toHaveLength(0);
      expect(fetcher.calls).toHaveLength(0);
    });
  });

  it("reports an already aborted signal as transport Aborted before the canvas transfers", async () => {
    await withStubbedWorker(null, async (created) => {
      const fetcher = new ControlledFetch();
      const controller = new AbortController();
      controller.abort();
      const { canvas, transfers } = countedCanvas();
      const pending = loadVideo(DICOMWEB_LOAD(canvas, { fetch: fetcher.impl, signal: controller.signal }));
      const error = await pending.then(() => null, (cause: unknown) => cause);
      expect(error).toBeInstanceOf(DicomwebError);
      expect((error as DicomwebError).code).toBe("Aborted");
      expect(transfers()).toBe(0);
      expect(created).toHaveLength(0);
      expect(fetcher.calls).toHaveLength(0);
    });
  });

  it("an abort inside the supplied factory retains no subscription and terminates no supplied worker", async () => {
    const fetcher = new ControlledFetch();
    const spied = spiedSignal();
    const supplied = new FakeWorker();
    await expect(
      loadVideo(DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl, signal: spied.signal }, {
        worker: () => {
          // The abort lands inside the construction itself, before the
          // reservation can acquire ownership.
          spied.controller.abort();
          return supplied as unknown as Worker;
        },
      })),
    ).rejects.toMatchObject({ name: "DicomwebError", code: "Aborted" });
    // The abort inside the factory is observed only at the loader's own
    // await, so the transient gate attach and start post still ran. The
    // guarantee is zero retained setup: no HTTP, no native open, no
    // retained subscription or own property handler, and no termination
    // of the caller's worker.
    expect(fetcher.calls).toHaveLength(0);
    expect(supplied.requests.some((entry) => entry.type === "start")).toBe(true);
    expect(dicomwebOpens(supplied)).toHaveLength(0);
    expect(supplied.terminated).toBe(0);
    expect(supplied.listenerCount("message")).toBe(0);
    expect(supplied.listenerCount("error")).toBe(0);
    expect(supplied.listenerCount("messageerror")).toBe(0);
    expect(supplied.onmessage).toBeNull();
    expect(supplied.onerror).toBeNull();
    expect(supplied.onmessageerror).toBeNull();
    // The reservation was refused before it acquired ownership, so the
    // caller's own signal never gained a listener.
    expect(spied.added).toHaveLength(0);
  });

  it("an abort before ready starts no fetch and leaves no subscription on the owned worker", async () => {
    const fetcher = new ControlledFetch();
    fetcher.next(deferred<Response>().promise);
    const spied = spiedSignal();
    await withStubbedWorker(null, async (created) => {
      const pending = loadVideo(DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl, signal: spied.signal }));
      await settleFetch();
      spied.controller.abort();
      const error = await pending.then(() => null, (cause: unknown) => cause);
      expect(error).toBeInstanceOf(DicomwebError);
      expect((error as DicomwebError).code).toBe("Aborted");
      // FETCHING ownership covered the pre-ready phase: no retrieval, no
      // native open, exactly one owned termination, and every
      // subscription the load attached is gone.
      expect(fetcher.calls).toHaveLength(0);
      expect(dicomwebOpens(created[0]!)).toHaveLength(0);
      expect(created[0]?.terminated).toBe(1);
      expect(created[0]!.listenerCount("message")).toBe(0);
      expect(created[0]!.listenerCount("error")).toBe(0);
      expect(created[0]!.listenerCount("messageerror")).toBe(0);
      expect(created[0]!.onmessage).toBeNull();
      expect(created[0]!.onerror).toBeNull();
      expect(created[0]!.onmessageerror).toBeNull();
      expect(spied.added).toHaveLength(1);
      expect(spied.removed).toContain(spied.added[0]);
    }, (stub) => {
      stub.postMessage = (): void => {};
    });
  });

  it("a late ready after the abort is ignored and starts nothing", async () => {
    const fetcher = new ControlledFetch();
    fetcher.next(deferred<Response>().promise);
    const spied = spiedSignal();
    await withStubbedWorker(null, async (created) => {
      const pending = loadVideo(DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl, signal: spied.signal }));
      await settleFetch();
      spied.controller.abort();
      await pending.catch(() => {});
      // The ready the retired load can no longer use arrives now.
      created[0]!.respond({ type: "ready", version: "0.1.0", device: [64, 64] });
      await settleFetch();
      expect(fetcher.calls).toHaveLength(0);
      expect(dicomwebOpens(created[0]!)).toHaveLength(0);
      expect(created[0]!.listenerCount("message")).toBe(0);
    }, (stub) => {
      stub.postMessage = (): void => {};
    });
  });

  it("an abort while ready is held settles Aborted once with no fetch and no native open", async () => {
    const fetcher = new ControlledFetch();
    fetcher.next(deferred<Response>().promise);
    const spied = spiedSignal();
    const probe = (event: unknown): void => {
      const data = (event as MessageEvent<{ type?: string }>).data;
      if (data?.type === "ready") {
        spied.controller.abort();
      }
    };
    await withStubbedWorker(null, async (created) => {
      const pending = loadVideo(DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl, signal: spied.signal }));
      const error = await pending.then(() => null, (cause: unknown) => cause);
      expect(error).toBeInstanceOf(DicomwebError);
      expect((error as DicomwebError).code).toBe("Aborted");
      // The abort ran inside the ready delivery itself, before the
      // ready continuation could start the retrieval: no fetch, no
      // native open, one owned termination, no retained subscription.
      expect(fetcher.calls).toHaveLength(0);
      expect(dicomwebOpens(created[0]!)).toHaveLength(0);
      expect(created[0]?.terminated).toBe(1);
      // The probe listener was this test's own, so it is removed before
      // the subscription counts are read.
      created[0]!.removeEventListener("message", probe);
      expect(created[0]!.listenerCount("message")).toBe(0);
      expect(created[0]!.listenerCount("error")).toBe(0);
      expect(created[0]!.listenerCount("messageerror")).toBe(0);
      expect(spied.added).toHaveLength(1);
      expect(spied.removed).toContain(spied.added[0]);
    }, (stub) => {
      // The load's own startup listener is added after construction, so
      // this listener sees the ready first and commands the abort inside
      // the delivery, deterministically.
      stub.addEventListener("message", probe);
    });
  });

  it("a throwing geometry read after the reservation cleans the operation and keeps the refusal", async () => {
    const fetcher = new ControlledFetch();
    fetcher.next(deferred<Response>().promise);
    const spied = spiedSignal();
    await withStubbedWorker(null, async (created) => {
      const pending = loadVideo(DICOMWEB_LOAD(canvasStub(() => {
        throw new TypeError("synthetic geometry refusal");
      }), { fetch: fetcher.impl, signal: spied.signal }));
      const error = await pending.then(() => null, (cause: unknown) => cause);
      // The primary refusal is preserved by name, not relabelled by the
      // reservation's own retirement.
      expect(error).toBeInstanceOf(TypeError);
      expect((error as TypeError).message).toBe("synthetic geometry refusal");
      expect(fetcher.calls).toHaveLength(0);
      expect(dicomwebOpens(created[0]!)).toHaveLength(0);
      expect(created[0]?.terminated).toBe(1);
      expect(created[0]!.listenerCount("message")).toBe(0);
      expect(created[0]!.listenerCount("error")).toBe(0);
      expect(created[0]!.listenerCount("messageerror")).toBe(0);
      expect(spied.removed).toContain(spied.added[0]);
    }, (stub) => {
      stub.postMessage = (): void => {};
    });
  });

  it("a raw startup post throw preserves the refusal and cleans both subscription sets", async () => {
    await withStubbedWorker(null, async (created) => {
      const pending = loadVideo(LOAD_OPTIONS(canvasStub()));
      const error = await pending.then(() => null, (cause: unknown) => cause);
      expect(error).toBeInstanceOf(TypeError);
      expect((error as TypeError).message).toBe("the start post was refused by the host");
      expect(created[0]?.terminated).toBe(1);
      expect(created[0]!.listenerCount("message")).toBe(0);
      expect(created[0]!.listenerCount("error")).toBe(0);
      expect(created[0]!.listenerCount("messageerror")).toBe(0);
    }, (stub) => {
      stub.postMessage = (): void => {
        throw new TypeError("the start post was refused by the host");
      };
    });
  });

  it("a supplied factory set to undefined while the load waits is never terminated", async () => {
    const fetcher = new ControlledFetch();
    fetcher.next(deferred<Response>().promise);
    const spied = spiedSignal();
    const supplied = silentWorker();
    const options = DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl, signal: spied.signal }, { worker: () => supplied as unknown as Worker });
    const pending = loadVideo(options as Parameters<typeof loadVideo>[0]);
    await settleFetch();
    (options as { worker?: unknown }).worker = undefined;
    spied.controller.abort();
    const error = await pending.then(() => null, (cause: unknown) => cause);
    expect(error).toBeInstanceOf(DicomwebError);
    // Ownership came from the factory captured before construction, so
    // the mutated options object decides nothing.
    expect(supplied.terminated).toBe(0);
    expect(supplied.listenerCount("message")).toBe(0);
    expect(supplied.onmessage).toBeNull();
  });

  it("an initially owned worker whose options gain a factory still owns its cleanup", async () => {
    const fetcher = new ControlledFetch();
    fetcher.next(deferred<Response>().promise);
    const spied = spiedSignal();
    const supplied = silentWorker();
    await withStubbedWorker(null, async (created) => {
      const options = DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl, signal: spied.signal });
      const pending = loadVideo(options);
      await settleFetch();
      (options as { worker?: unknown }).worker = () => supplied as unknown as Worker;
      spied.controller.abort();
      await pending.catch(() => {});
      // The ownership came from the absence of a factory at construction.
      expect(created[0]?.terminated).toBe(1);
      expect(supplied.terminated).toBe(0);
      expect(created[0]!.listenerCount("message")).toBe(0);
      expect(created[0]!.listenerCount("error")).toBe(0);
      expect(created[0]!.listenerCount("messageerror")).toBe(0);
    });
  });

  it("handlers the caller replaced on a supplied worker survive a failed load", async () => {
    const fetcher = new ControlledFetch();
    fetcher.next(deferred<Response>().promise);
    const spied = spiedSignal();
    const supplied = silentWorker();
    const mineMessage = (): void => {};
    const mineError = (): void => {};
    const mineMessageError = (): void => {};
    const options = DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl, signal: spied.signal }, {
      worker: () => {
        // The replacement happens inside the load, after the source
        // constructor installed its own handlers.
        queueMicrotask(() => {
          supplied.onmessage = mineMessage as unknown as FakeWorker["onmessage"];
          supplied.onerror = mineError as unknown as FakeWorker["onerror"];
          supplied.onmessageerror = mineMessageError;
        });
        return supplied as unknown as Worker;
      },
    });
    const pending = loadVideo(options as Parameters<typeof loadVideo>[0]);
    await settleFetch();
    spied.controller.abort();
    await pending.catch(() => {});
    expect(supplied.onmessage).toBe(mineMessage as unknown as FakeWorker["onmessage"]);
    expect(supplied.onerror).toBe(mineError as unknown as FakeWorker["onerror"]);
    expect(supplied.onmessageerror).toBe(mineMessageError);
    expect(supplied.terminated).toBe(0);
  });

  it("never terminates a supplied worker when the native open refuses", async () => {
    const fetcher = new ControlledFetch();
    fetcher.next(uriResponse(PART10));
    const supplied = new FakeWorker();
    supplied.openRefusal = { code: VIDEO_ERROR_CODES.Unsupported, error: "the browser reports no decoder for this video's configuration" };
    await expect(
      loadVideo(DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl }, { worker: () => supplied as unknown as Worker })),
    ).rejects.toMatchObject({ code: VIDEO_ERROR_CODES.Unsupported });
    expect(supplied.terminated).toBe(0);
  });

  it("a pre-ready startFailed settles the load once with its own refusal and cleans the owned worker", async () => {
    const fetcher = new ControlledFetch();
    fetcher.next(deferred<Response>().promise);
    const spied = spiedSignal();
    await withStubbedWorker(null, async (created) => {
      const pending = loadVideo(DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl, signal: spied.signal }));
      await settleFetch();
      // The start is posted and unanswered, so the scripted failure lands
      // while the load is parked inside its pre-ready startup wait.
      expect(created[0]!.requests.map((entry) => entry.type)).toEqual(["start"]);
      created[0]!.respond({ type: "startFailed", error: "the synthetic startup refusal" });
      const error = await pending.then(() => null, (cause: unknown) => cause);
      // The exact primary refusal, settled once: the startFailed's own
      // VideoError, preserved through the loader's catch.
      expect(error).toBeInstanceOf(VideoError);
      expect((error as VideoError).code).toBe(0);
      expect((error as VideoError).message).toBe("the synthetic startup refusal");
      // No retrieval started and no native open was posted.
      expect(fetcher.calls).toHaveLength(0);
      expect(dicomwebOpens(created[0]!)).toHaveLength(0);
      // Zero retained gate subscriptions and own property handlers.
      expect(created[0]!.listenerCount("message")).toBe(0);
      expect(created[0]!.listenerCount("error")).toBe(0);
      expect(created[0]!.listenerCount("messageerror")).toBe(0);
      expect(created[0]!.onmessage).toBeNull();
      expect(created[0]!.onerror).toBeNull();
      expect(created[0]!.onmessageerror).toBeNull();
      // Exactly one owned termination; the caller's own signal is never
      // aborted by the cleanup, and its listener left by identity.
      expect(created[0]?.terminated).toBe(1);
      expect(spied.controller.signal.aborted).toBe(false);
      expect(spied.removed).toContain(spied.added[0]);
    }, heldStartWorker());
    // The same refusal against a supplied factory: identical cleanup, and
    // zero terminations of the caller's worker.
    const supplied = silentWorker();
    const pending = loadVideo(DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl }, {
      worker: () => supplied as unknown as Worker,
    }));
    await settleFetch();
    supplied.respond({ type: "startFailed", error: "the synthetic startup refusal" });
    const error = await pending.then(() => null, (cause: unknown) => cause);
    expect(error).toBeInstanceOf(VideoError);
    expect((error as VideoError).message).toBe("the synthetic startup refusal");
    expect(fetcher.calls).toHaveLength(0);
    expect(supplied.terminated).toBe(0);
    expect(supplied.listenerCount("message")).toBe(0);
    expect(supplied.onmessage).toBeNull();
  });

  it("a pre-ready worker death and a pre-ready unreadable message settle the load with their own terminal refusals", async () => {
    const fetcher = new ControlledFetch();
    fetcher.next(deferred<Response>().promise);
    const spied = spiedSignal();
    await withStubbedWorker(null, async (created) => {
      const pending = loadVideo(DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl, signal: spied.signal }));
      await settleFetch();
      expect(created[0]!.requests.map((entry) => entry.type)).toEqual(["start"]);
      // The scripted worker error event, delivered before any ready.
      created[0]!.fail("the synthetic worker death");
      const error = await pending.then(() => null, (cause: unknown) => cause);
      expect(error).toBeInstanceOf(VideoError);
      expect((error as VideoError).code).toBe(0);
      expect((error as VideoError).message).toBe("the synthetic worker death");
      expect(fetcher.calls).toHaveLength(0);
      expect(dicomwebOpens(created[0]!)).toHaveLength(0);
      expect(created[0]!.listenerCount("message")).toBe(0);
      expect(created[0]!.listenerCount("error")).toBe(0);
      expect(created[0]!.listenerCount("messageerror")).toBe(0);
      expect(created[0]!.onmessage).toBeNull();
      expect(created[0]!.onerror).toBeNull();
      expect(created[0]!.onmessageerror).toBeNull();
      expect(created[0]?.terminated).toBe(1);
      expect(spied.controller.signal.aborted).toBe(false);
      expect(spied.removed).toContain(spied.added[0]);
    }, heldStartWorker());
    await withStubbedWorker(null, async (created) => {
      const pending = loadVideo(DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl, signal: spied.signal }));
      await settleFetch();
      expect(created[0]!.requests.map((entry) => entry.type)).toEqual(["start"]);
      // The host's unreadable-message event, delivered through the
      // constructor's own handler.
      created[0]!.onmessageerror?.();
      const error = await pending.then(() => null, (cause: unknown) => cause);
      expect(error).toBeInstanceOf(VideoError);
      expect((error as VideoError).code).toBe(0);
      expect((error as VideoError).message).toBe("the video worker posted an unreadable message");
      expect(fetcher.calls).toHaveLength(0);
      expect(dicomwebOpens(created[0]!)).toHaveLength(0);
      expect(created[0]!.listenerCount("message")).toBe(0);
      expect(created[0]!.listenerCount("error")).toBe(0);
      expect(created[0]!.listenerCount("messageerror")).toBe(0);
      expect(created[0]?.terminated).toBe(1);
      expect(spied.controller.signal.aborted).toBe(false);
    }, heldStartWorker());
  });

  it("an abort while the held HTTP retrieval is pending settles Aborted once and the late body is ignored", async () => {
    const fetcher = new ControlledFetch();
    // The controlled response is held until the test resolves it, so the
    // retrieval is provably pending at the abort.
    const body = deferred<Response>();
    fetcher.next(body.promise);
    const spied = spiedSignal();
    await withStubbedWorker(null, async (created) => {
      const pending = loadVideo(DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl, signal: spied.signal }));
      await settleFetch();
      expect(created[0]!.requests.map((entry) => entry.type)).toEqual(["start"]);
      // Actual ready is released now: the retrieval starts and its
      // controlled response stays pending.
      created[0]!.respond({ type: "ready", version: "0.1.0", device: [64, 64] });
      await settleFetch();
      expect(fetcher.calls).toHaveLength(1);
      // The caller aborts while the HTTP retrieval is pending.
      spied.controller.abort();
      const error = await pending.then(() => null, (cause: unknown) => cause);
      expect(error).toBeInstanceOf(DicomwebError);
      expect((error as DicomwebError).code).toBe("Aborted");
      // The cleanup aborted the owned HTTP controller and removed the
      // caller's own listener by identity.
      expect(fetcher.calls[0]!.signal?.aborted).toBe(true);
      expect(spied.removed).toContain(spied.added[0]);
      // The late body arrives after the retirement and is ignored: no
      // native open, no second fetch, no late reopen.
      body.resolve(uriResponse(PART10));
      await settleFetch();
      expect(fetcher.calls).toHaveLength(1);
      expect(dicomwebOpens(created[0]!)).toHaveLength(0);
      // Zero retained subscriptions and own handlers, one owned
      // termination.
      expect(created[0]!.listenerCount("message")).toBe(0);
      expect(created[0]!.listenerCount("error")).toBe(0);
      expect(created[0]!.listenerCount("messageerror")).toBe(0);
      expect(created[0]!.onmessage).toBeNull();
      expect(created[0]!.onerror).toBeNull();
      expect(created[0]!.onmessageerror).toBeNull();
      expect(created[0]?.terminated).toBe(1);
    }, heldStartWorker());
  });

  it("a worker death while the held HTTP retrieval is pending settles the terminal refusal, keeps the caller's signal live and the late body is ignored", async () => {
    const fetcher = new ControlledFetch();
    const body = deferred<Response>();
    fetcher.next(body.promise);
    const spied = spiedSignal();
    await withStubbedWorker(null, async (created) => {
      const pending = loadVideo(DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl, signal: spied.signal }));
      await settleFetch();
      created[0]!.respond({ type: "ready", version: "0.1.0", device: [64, 64] });
      await settleFetch();
      expect(fetcher.calls).toHaveLength(1);
      // The worker dies while the controlled response is still pending.
      created[0]!.fail("the synthetic death while retrieving");
      const error = await pending.then(() => null, (cause: unknown) => cause);
      expect(error).toBeInstanceOf(VideoError);
      expect((error as VideoError).code).toBe(0);
      expect((error as VideoError).message).toBe("the synthetic death while retrieving");
      // The cleanup aborted the owned HTTP controller, and never the
      // caller's own signal: the user abort signal distinction.
      expect(fetcher.calls[0]!.signal?.aborted).toBe(true);
      expect(spied.controller.signal.aborted).toBe(false);
      expect(spied.removed).toContain(spied.added[0]);
      // The late body is ignored: no native open, no second fetch, no
      // late reopen.
      body.resolve(uriResponse(PART10));
      await settleFetch();
      expect(fetcher.calls).toHaveLength(1);
      expect(dicomwebOpens(created[0]!)).toHaveLength(0);
      expect(created[0]!.listenerCount("message")).toBe(0);
      expect(created[0]!.listenerCount("error")).toBe(0);
      expect(created[0]!.listenerCount("messageerror")).toBe(0);
      expect(created[0]!.onmessage).toBeNull();
      expect(created[0]!.onerror).toBeNull();
      expect(created[0]!.onmessageerror).toBeNull();
      expect(created[0]?.terminated).toBe(1);
    }, heldStartWorker());
  });

  it("the initial posted native code 15 refusal stays the native VideoError through the loader's catch", async () => {
    const fetcher = new ControlledFetch();
    // PART10 is the eight-byte transport fixture: it proves the envelope
    // pipeline only, and is not established valid Part 10 or real native
    // proof.
    fetcher.next(uriResponse(PART10));
    const spied = spiedSignal();
    // The scripted native outcome: the open reply refuses with code 15.
    await withStubbedWorker(
      { code: VIDEO_ERROR_CODES.Commit, error: "the synthetic native open refused the commit" },
      async (created) => {
        const pending = loadVideo(DICOMWEB_LOAD(canvasStub(), { fetch: fetcher.impl, signal: spied.signal }));
        const error = await pending.then(() => null, (cause: unknown) => cause);
        // The exact native refusal, preserved by name through the loader's
        // catch: the native code 15 and the worker's own sentence, never a
        // client CommitRefused and never any OcelliError.
        expect(error).toBeInstanceOf(VideoError);
        expect((error as VideoError).code).toBe(15);
        expect((error as VideoError).message).toBe("the synthetic native open refused the commit");
        expect(error).not.toBeInstanceOf(OcelliError);
        // The open was actually posted under the reserved id and intent
        // before the refusal arrived.
        const opens = dicomwebOpens(created[0]!);
        expect(opens).toHaveLength(1);
        expect(opens[0]!.id).toBe(1);
        expect(opens[0]!.intent).toBe(1);
        expect(fetcher.calls).toHaveLength(1);
        // Zero retained subscriptions and own handlers, exactly one owned
        // termination, and the caller's signal is untouched.
        expect(created[0]!.listenerCount("message")).toBe(0);
        expect(created[0]!.listenerCount("error")).toBe(0);
        expect(created[0]!.listenerCount("messageerror")).toBe(0);
        expect(created[0]!.onmessage).toBeNull();
        expect(created[0]!.onerror).toBeNull();
        expect(created[0]!.onmessageerror).toBeNull();
        expect(created[0]?.terminated).toBe(1);
        expect(spied.controller.signal.aborted).toBe(false);
        expect(spied.removed).toContain(spied.added[0]);
      },
    );
  });

  it("keeps the initial raw and instance loads valid beside the new variant", async () => {
    await withStubbedWorker(null, async (created) => {
      const streamSource = await loadVideo(LOAD_OPTIONS(canvasStub()));
      const streamOpen = created[0]!.requests.find((request) => request.type === "open") as
        | Extract<VideoWorkerCommand, { type: "open" }>
        | undefined;
      expect(streamOpen?.input.kind).toBe("stream");
      expect(created[0]?.terminated).toBe(0);
      streamSource.close();
      expect(created[0]?.terminated).toBe(1);
    });
    await withStubbedWorker(null, async (created) => {
      await loadVideo({
        canvas: canvasStub(),
        moduleUrl: "/wasm/ocelli_wasm.js",
        instance: new Uint8Array([1, 2, 3, 4]),
      });
      const instanceOpen = created[0]!.requests.find((request) => request.type === "open") as
        | Extract<VideoWorkerCommand, { type: "open" }>
        | undefined;
      expect(instanceOpen?.input.kind).toBe("instance");
      expect(created[0]?.terminated).toBe(0);
    });
  });
});

/** Public query fixtures use the approved ABI offsets, not the production codec. */
type QueryRequest = Extract<VideoWorkerCommand, { type: "query" }>;
const QUERY_RECT = { kind: "rectangle", corner: { column: -0.5, row: -0.5 },
  opposite: { column: 1.5, row: 0.5 } } as const;
function queries(worker: FakeWorker): QueryRequest[] {
  return worker.requests.filter((request): request is QueryRequest => request.type === "query");
}
function queryReply(request: QueryRequest, codes: readonly number[] = []): ArrayBuffer {
  const input = new DataView(request.commands);
  const rows: Uint8Array[] = [];
  for (let at = 0; at < input.byteLength;) {
    const kind = input.getUint16(at, true), code = codes[rows.length] ?? 0;
    const payload = code !== 0 ? 32 : kind === 1 ? 52 : 144;
    const row = new Uint8Array(8 + payload), view = new DataView(row.buffer);
    view.setUint16(0, kind, true); view.setUint16(2, 1, true); view.setUint32(4, payload, true);
    view.setBigUint64(8, input.getBigUint64(at + 8, true), true);
    view.setUint32(16, code === 0 ? 1 : 0, true); view.setUint32(20, code, true);
    view.setUint32(24, input.getUint32(at + 16, true), true);
    view.setUint32(28, input.getUint32(at + 20, true), true);
    view.setBigUint64(32, input.getBigUint64(at + 24, true), true);
    if (code === 0 && kind === 1) {
      view.setUint32(40, input.getUint32(at + 32, true), true);
      view.setUint32(44, input.getUint32(at + 36, true), true);
      [20, 40, -3.5].forEach((value, i) => view.setFloat32(48 + i * 4, value, true));
    } else if (code === 0) {
      view.setUint32(40, 2, true); view.setFloat64(48, 2, true);
      [15, 5, 10, 20, 30, 10, 20, 40, 148.25, 151.75, -3.5, 300]
        .forEach((value, i) => view.setFloat64(56 + i * 8, value, true));
    }
    rows.push(row); at += 8 + input.getUint32(at + 4, true);
  }
  const result = new Uint8Array(12 + rows.reduce((sum, row) => sum + row.byteLength, 0));
  const view = new DataView(result.buffer);
  view.setUint32(0, 1, true); view.setUint32(8, rows.length, true);
  let offset = 12;
  for (const row of rows) { result.set(row, offset); offset += row.byteLength; }
  return result.buffer;
}
function answerQuery(worker: FakeWorker, request: QueryRequest, codes: readonly number[] = []): void {
  worker.respond({ type: "querySettled", id: request.id, code: 0, readback: queryReply(request, codes) });
}

describe("public converted-video queries", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

  async function visible() {
    const worker = new FakeWorker(), video = await opened(worker);
    await video.setFrame(0);
    expect(video.shownIndex).toBe(0);
    return { worker, video };
  }
  async function flush(worker: FakeWorker): Promise<QueryRequest> {
    await vi.advanceTimersByTimeAsync(0);
    const request = queries(worker).at(-1);
    expect(request).toBeDefined();
    return request!;
  }

  it("coalesces independent kinds once per RAF and transfers one owned packet", async () => {
    const { worker, video } = await visible();
    const callbacks: FrameRequestCallback[] = [];
    vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => { callbacks.push(callback); return 1; });
    const original = worker.postMessage.bind(worker);
    let detached = false;
    vi.spyOn(worker, "postMessage").mockImplementation((request, transfer) => {
      if (request.type !== "query") { original(request, transfer); return; }
      expect(transfer).toEqual([request.commands]);
      const received = structuredClone(request, { transfer: [request.commands] });
      detached = request.commands.byteLength === 0;
      original(received, transfer);
    });
    const older = video.readValue(0, 0).catch(error => error as VideoError);
    const point = video.readValue(1, 0), roi = video.regionStatistics(QUERY_RECT);
    expect(await older).toMatchObject({ code: 16 });
    expect(callbacks).toHaveLength(1); expect(queries(worker)).toHaveLength(0);
    callbacks[0]!(0);
    expect(queries(worker)).toHaveLength(1); expect(detached).toBe(true);
    const request = queries(worker)[0]!;
    expect(request.commands.byteLength).toBe(112);
    answerQuery(worker, request);
    const value = await point, stats = await roi;
    expect(value).toEqual({ index: 0, column: 1, row: 0, unit: "RGB", rgb: [20, 40, -3.5] });
    expect(stats).toEqual({ index: 0, unit: "RGB", count: 2, areaPx2: 2, paddingExcluded: 0,
      r: { mean: 15, sd: 5, min: 10, max: 20 }, g: { mean: 30, sd: 10, min: 20, max: 40 },
      b: { mean: 148.25, sd: 151.75, min: -3.5, max: 300 } });
    expect([value, value.rgb, stats, stats.r, stats.g, stats.b].every(Object.isFrozen)).toBe(true);
  });

  it.each(["point", "region"] as const)("retains the other row when an issued mixed batch loses its %s", async kind => {
    const { worker, video } = await visible();
    const oldPoint = video.readValue(1, 0).catch(error => error as VideoError);
    const oldRegion = video.regionStatistics(QUERY_RECT).catch(error => error as VideoError);
    const first = await flush(worker);
    const next = kind === "point" ? video.readValue(2, 1) : video.regionStatistics(QUERY_RECT);
    const retired = await (kind === "point" ? oldPoint : oldRegion);
    expect(retired).toBeInstanceOf(VideoError); expect(retired).toMatchObject({ code: 16 });
    answerQuery(worker, first);
    expect(await (kind === "point" ? oldRegion : oldPoint)).toMatchObject({ index: 0, unit: "RGB" });
    const second = await flush(worker); answerQuery(worker, second);
    expect(await next).toMatchObject({ index: 0, unit: "RGB" });
    worker.respond({ type: "querySettled", id: first.id, code: 0, readback: new ArrayBuffer(0) });
    expect(video.shownIndex).toBe(0);
  });

  it.each([-1, 0.5, NaN, Infinity, 4294967296])("invalid point %s does not retire either valid pending kind", async column => {
    const { worker, video } = await visible();
    const point = video.readValue(1, 0), roi = video.regionStatistics(QUERY_RECT);
    await expect(video.readValue(column, 0)).rejects.toMatchObject({ code: 0 });
    const request = await flush(worker); answerQuery(worker, request);
    await expect(point).resolves.toMatchObject({ rgb: [20, 40, -3.5] });
    await expect(roi).resolves.toMatchObject({ count: 2 });
    expect(queries(worker)).toHaveLength(1);
  });

  it("snapshots region once and refuses throwing getters without poisoning issued rows", async () => {
    const { worker, video } = await visible();
    let reads = 0;
    const corner = { column: -0.5, row: -0.5 };
    const region = video.regionStatistics({ kind: "rectangle", get corner() { reads++; return corner; },
      opposite: { column: 1.5, row: 0.5 } });
    corner.column = 99;
    const request = await flush(worker);
    expect(reads).toBe(1); expect(new DataView(request.commands).getFloat64(40, true)).toBe(-0.5);
    await expect(video.regionStatistics({ kind: "rectangle", get corner(): { column: number; row: number } { throw new Error("PRIVATE INPUT"); },
      opposite: { column: 1, row: 1 } })).rejects.toMatchObject({ code: 0 });
    answerQuery(worker, request); await expect(region).resolves.toMatchObject({ count: 2 });
  });

  it.each([false, true])("cancels queued and issued queries on close, issued=%s", async issued => {
    const { worker, video } = await visible();
    const point = video.readValue(1, 0).catch(error => error as VideoError);
    const region = video.regionStatistics(QUERY_RECT).catch(error => error as VideoError);
    const request = issued ? await flush(worker) : null;
    video.close();
    expect(await point).toMatchObject({ code: 17 }); expect(await region).toMatchObject({ code: 17 });
    if (request !== null) answerQuery(worker, request);
    await vi.advanceTimersByTimeAsync(0);
    expect(queries(worker)).toHaveLength(issued ? 1 : 0);
    await expect(video.readValue(1, 0)).rejects.toMatchObject({ code: 17 });
  });

  it("terminal worker error settles both issued kinds and late replies do not revive them", async () => {
    const { worker, video } = await visible();
    const point = video.readValue(1, 0).catch(error => error as VideoError);
    const region = video.regionStatistics(QUERY_RECT).catch(error => error as VideoError);
    const request = await flush(worker); worker.fail("worker stopped");
    expect(await point).toMatchObject({ code: 0 }); expect(await region).toMatchObject({ code: 0 });
    answerQuery(worker, request);
    await expect(video.regionStatistics(QUERY_RECT)).rejects.toMatchObject({ code: 0 });
  });

  it("post failure settles both kinds locally and a later batch recovers", async () => {
    const { worker, video } = await visible(); const errors: number[] = [];
    video.onError(error => errors.push(error.code));
    const original = worker.postMessage.bind(worker); let fail = true;
    vi.spyOn(worker, "postMessage").mockImplementation((request, transfer) => {
      if (request.type === "query" && fail) { fail = false; throw new Error("PRIVATE TRANSPORT"); }
      original(request, transfer);
    });
    const point = video.readValue(1, 0).catch(error => error as VideoError);
    const roi = video.regionStatistics(QUERY_RECT).catch(error => error as VideoError);
    await vi.advanceTimersByTimeAsync(0);
    expect(await point).toMatchObject({ code: 0 }); expect(await roi).toMatchObject({ code: 0 });
    const recovered = video.readValue(1, 0), request = await flush(worker); answerQuery(worker, request);
    await expect(recovered).resolves.toMatchObject({ index: 0 }); expect(errors).toEqual([]);
  });

  it("pending replacement keeps the adopted visible source queryable until actual adoption", async () => {
    const { worker, video } = await visible(); worker.holdOpens = true;
    const replacement = video.open(STREAM);
    const query = video.readValue(1, 0), request = await flush(worker);
    expect(new DataView(request.commands).getUint32(16, true)).toBe(1);
    answerQuery(worker, request); await expect(query).resolves.toMatchObject({ index: 0 });
    const stale = video.readValue(1, 0).catch(error => error as VideoError);
    const held = await flush(worker), open = worker.heldOpens[0]!;
    worker.workerAcceptedEpoch = 2;
    worker.respond({ type: "opened", id: open.id, intent: open.intent, ok: true, epoch: 2, metadata: metadataJson() });
    await replacement;
    expect(await stale).toMatchObject({ code: 16 }); answerQuery(worker, held);
    await expect(video.readValue(1, 0)).rejects.toMatchObject({ code: 21 });
  });

  it.each([false, true])("actual newer show retires a captured target, issued=%s", async issued => {
    const { worker, video } = await visible();
    const query = video.readValue(1, 0).catch(error => error as VideoError);
    const request = issued ? await flush(worker) : null;
    await video.setFrame(5); expect(await query).toMatchObject({ code: 16 });
    if (request !== null) answerQuery(worker, request);
    await vi.advanceTimersByTimeAsync(0);
    expect(queries(worker)).toHaveLength(issued ? 1 : 0);
  });

  it("pending geometry refuses new queries and a real failed canvas effect retires issued observations", async () => {
    const { worker, video } = await visible();
    const query = video.readValue(1, 0).catch(error => error as VideoError);
    const request = await flush(worker);
    worker.resizeOutcome = { silent: true }; video.resize(80, 48, 1);
    await expect(video.readValue(1, 0)).rejects.toMatchObject({ code: 21 });
    expect(await query).toMatchObject({ code: 16 });
    const resize = worker.heldResizes[0]!;
    worker.respond({ type: "presented", epoch: 1, geometry: resize.geometry, ok: false, changed: true });
    answerQuery(worker, request);
    await expect(video.readValue(1, 0)).rejects.toMatchObject({ code: 21 });
  });

  it.each([14, 21, 22, 23, 24])("native row refusal %s leaves playback and pending show unchanged", async code => {
    const { worker, video } = await visible(); const errors: number[] = [];
    video.onError(error => errors.push(error.code)); worker.outcomes.set(5, { ok: true });
    const show = video.setFrame(5), query = video.readValue(1, 0);
    const request = await flush(worker); answerQuery(worker, request, [code]);
    await expect(query).rejects.toMatchObject({ code }); expect(errors).toEqual([]);
    expect(video.shownIndex).toBe(0); worker.answer(5); await show;
    expect(video.shownIndex).toBe(5);
  });

  it("validates a retired row before exposing the surviving mixed-batch row", async () => {
    const { worker, video } = await visible();
    const point = video.readValue(1, 0).catch(error => error as VideoError);
    const roi = video.regionStatistics(QUERY_RECT).catch(error => error as VideoError);
    const first = await flush(worker);
    const newer = video.readValue(2, 1); expect(await point).toMatchObject({ code: 16 });
    const corrupt = queryReply(first); new DataView(corrupt).setUint32(12 + 40, 99, true);
    worker.respond({ type: "querySettled", id: first.id, code: 0, readback: corrupt });
    expect(await roi).toMatchObject({ code: 0 });
    const second = await flush(worker); answerQuery(worker, second); await newer;
  });

  it("window acceptance retires an issued observation even when the displayed index stays identical", async () => {
    const { worker, video } = await visible();
    const query = video.readValue(1, 0).catch(error => error as VideoError);
    const held = await flush(worker), choice = video.setPresentation({ window: { centre: 85, width: 40 } });
    await vi.advanceTimersByTimeAsync(0);
    const presentation = worker.heldPresentations[0]!;
    worker.respond({ type: "presentationSettled", id: presentation.id, ok: true,
      presentation: { centre: 85, width: 40, invert: false }, events: null,
      canvasRevision: 3, presentedIndex: 0 });
    await choice; expect(await query).toMatchObject({ code: 16 }); answerQuery(worker, held);
    const next = video.readValue(1, 0), request = await flush(worker); answerQuery(worker, request);
    await expect(next).resolves.toMatchObject({ rgb: [20, 40, -3.5] });
    expect(worker.requests.filter(item => item.type === "show")).toHaveLength(1);
  });

  it("input getter reentry cannot label newer pixels with a captured old target", async () => {
    const { worker, video } = await visible(); let show: Promise<void> | undefined;
    const query = video.regionStatistics({ kind: "rectangle", get corner() {
      show = video.setFrame(5); return { column: 0, row: 0 };
    }, opposite: { column: 1, row: 1 } });
    await expect(query).rejects.toMatchObject({ code: 16 }); await show;
    await vi.advanceTimersByTimeAsync(0); expect(queries(worker)).toHaveLength(0);
    const recovered = video.readValue(1, 0), request = await flush(worker); answerQuery(worker, request);
    await expect(recovered).resolves.toMatchObject({ index: 5 });
  });

  it("unavailable source rejects without posting and u32 endpoint is encoded without truncation", async () => {
    const worker = new FakeWorker(), video = await opened(worker);
    await expect(video.readValue(1, 0)).rejects.toMatchObject({ code: 21 });
    await expect(video.regionStatistics(QUERY_RECT)).rejects.toMatchObject({ code: 21 });
    await vi.advanceTimersByTimeAsync(0); expect(queries(worker)).toHaveLength(0);
    await video.setFrame(0);
    const point = video.readValue(4294967295, 0), request = await flush(worker);
    expect(new DataView(request.commands).getUint32(32, true)).toBe(4294967295);
    answerQuery(worker, request, [22]); await expect(point).rejects.toMatchObject({ code: 22 });
  });

  it("one native row refusal does not discard the other successful observation", async () => {
    const { worker, video } = await visible();
    const point = video.readValue(1, 0), region = video.regionStatistics(QUERY_RECT);
    const request = await flush(worker);
    const rejected = expect(point).rejects.toMatchObject({ code: 22 });
    answerQuery(worker, request, [22, 0]); await rejected;
    await expect(region).resolves.toMatchObject({ count: 2 });
  });

  it.each(["global", "outer", "malformed"] as const)("settles the whole batch on %s refusal without a playback event", async reason => {
    const { worker, video } = await visible(), errors: number[] = [];
    video.onError(error => errors.push(error.code));
    const point = video.readValue(1, 0).catch(error => error as VideoError);
    const roi = video.regionStatistics(QUERY_RECT).catch(error => error as VideoError);
    const request = await flush(worker);
    const readback = reason === "global" ? new ArrayBuffer(12) : new ArrayBuffer(0);
    if (reason === "global") { const view = new DataView(readback); view.setUint32(0, 1, true); view.setUint32(4, 14, true); }
    worker.respond({ type: "querySettled", id: request.id, code: reason === "outer" ? 21 : 0,
      readback: reason === "outer" ? null : readback });
    const code = reason === "global" ? 14 : reason === "outer" ? 21 : 0;
    expect(await point).toMatchObject({ code }); expect(await roi).toMatchObject({ code });
    expect(errors).toEqual([]);
  });


  it.each(["both valid", "outer invalid", "inner invalid"] as const)("same-kind getter reentry preserves validated call order, %s", async mode => {
    const { worker, video } = await visible();
    let inner: Promise<unknown> | undefined;
    const outer = video.regionStatistics({ kind: "rectangle", get corner() {
      inner = video.regionStatistics(mode === "inner invalid"
        ? { kind: "ellipse", center: { column: 0, row: 0 }, radiusColumns: 0, radiusRows: 1 }
        : QUERY_RECT).catch(error => error as VideoError);
      return { column: mode === "outer invalid" ? NaN : 5, row: 6 };
    }, opposite: { column: 7, row: 8 } }).catch(error => error as VideoError);
    const request = await flush(worker);
    expect(queries(worker)).toHaveLength(1);
    expect(new DataView(request.commands).getFloat64(40, true)).toBe(mode === "inner invalid" ? 5 : -0.5);
    answerQuery(worker, request);
    if (mode === "inner invalid") {
      expect(await inner).toMatchObject({ code: 0 }); expect(await outer).toMatchObject({ count: 2 });
    } else {
      expect(await inner).toMatchObject({ count: 2 });
      expect(await outer).toMatchObject({ code: mode === "outer invalid" ? 0 : 16 });
    }
  });

});
