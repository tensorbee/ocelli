// The cornerstone3D 5.8.2 video comparison page, F-241 AC25.
//
// This page is the reference side of the video comparison: the same
// synthetic clips, served by the harness as rendered URLs, played through
// the actual VideoViewport of the pinned @cornerstonejs/core install. It
// exists only inside a comparison run's built page directory and is bundled
// from the pinned tools/oracle install, exactly as bench.mjs is.
//
// Frame identity here is the embedded code of the frame the viewport's own
// canvas shows, read from canvas pixels through the accepted metric the
// harness installs as window.__videoIdentity before any page script runs,
// never currentTime or the reported frame number: that is the axis the
// comparison measures. cornerstone3D is MIT licensed and in bounds to read
// and use.
//
// Every library name below is grounded in the installed 5.8.2 source. The
// viewport type is Enums.ViewportType.VIDEO. setVideoURL assigns the video
// element's src and resolves on loadedmetadata. fps is a plain property
// with no setFPS method. setFrameRange takes one-based inclusive endpoints,
// setFrameNumber is one-based, and play and pause drive the element through
// the viewport. The engine itself applies only defaultOptions.background,
// so the playback properties go through the viewport's own setProperties.

import { Enums, RenderingEngine, init as coreInit } from "@cornerstonejs/core";

// The bench page block grants this file window, document, performance,
// fetch, WebAssembly and globalThis. The two browser builtins beyond those
// grants are reached through globalThis and named once here, so the node
// lint still catches a typo in everything else. They are the real
// builtins, never shims.
const raf = globalThis.requestAnimationFrame.bind(globalThis);
const CanvasContext = globalThis.CanvasRenderingContext2D;

const VIEWPORT_ID = "video-bench";
const READY = { done: false, error: null };
const STATE = {
  engine: null,
  viewport: null,
  openedAt: null,
  openDurationMs: null,
  openStartedAt: null,
  firstPaintAt: null,
  frames: 0,
  fps: 0,
  draws: 0,
  localUrl: null,
};

window.__videoBench = {
  async ready() {
    if (READY.done) return;
    try {
      await coreInit();
      READY.done = true;
    } catch (error) {
      READY.error = String(error?.message ?? error);
      throw error;
    }
  },
  /**
   * Open one clip URL. The viewport element is sized to the video's own
   * pixel dimensions, so the canvas pixel grid is the video pixel grid and
   * the embedded marker reads back without a resampling map. The declared
   * first-frame start is the video element's src assignment inside
   * setVideoURL, so the clock starts immediately before that call and the
   * first-paint marker resets with it.
   */
  async open(url, fps, frames, beforeSource) {
    const element = document.getElementById("viewport");
    if (!STATE.engine) {
      STATE.engine = new RenderingEngine(VIEWPORT_ID);
    }
    STATE.engine.enableElement({
      viewportId: VIEWPORT_ID,
      type: Enums.ViewportType.VIDEO,
      element,
      defaultOptions: { background: [0, 0, 0] },
    });
    const viewport = STATE.engine.getViewport(VIEWPORT_ID);
    STATE.viewport = viewport;
    STATE.frames = frames;
    STATE.fps = fps;
    viewport.fps = fps;
    // Without a frame range the 5.8.2 viewport's own render loop pauses a
    // non-looping video after its first frame, because the constructor's
    // default range is [0, 0] and every real frame number lies above it.
    viewport.setProperties({ loop: false, muted: true });
    viewport.setFrameRange([1, frames]);
    STATE.openStartedAt = performance.now();
    STATE.firstPaintAt = null;
    beforeSource?.(viewport.videoElement);
    await viewport.setVideoURL(url);
    const canvas = viewport.canvas;
    canvas.style.width = `${viewport.videoWidth}px`;
    canvas.style.height = `${viewport.videoHeight}px`;
    viewport.resize();
    viewport.pause();
    await viewport.setFrameNumber(1);
    STATE.openedAt = performance.now();
    STATE.openDurationMs = STATE.openedAt - STATE.openStartedAt;
    return { videoWidth: viewport.videoWidth, videoHeight: viewport.videoHeight };
  },
  /** Test the original File through the same pinned viewport. Unlike the
   * served URL route, the expected outcome can be an actual media error.
   */
  async openLocal(fps, frames, timeoutMs) {
    const file = document.getElementById("local-video").files[0];
    if (!file) throw new Error("the local-file reference has no selected File");
    this.releaseLocal();
    const url = globalThis.URL.createObjectURL(file);
    const baseline = STATE.draws;
    let timer, detach;
    const failure = new Promise((resolve) => {
      const observe = (video) => {
        const onError = () => resolve({
          kind: "media-error", code: video.error?.code ?? null,
          readyState: video.readyState, publications: STATE.draws - baseline,
        });
        video.addEventListener("error", onError, { once: true });
        detach = () => video.removeEventListener("error", onError);
      };
      const opening = this.open(url, fps, frames, observe).then(
        (metadata) => ({ kind: "opened", metadata }),
        () => ({ kind: "open-failed" }),
      );
      timer = globalThis.setTimeout(() => resolve({ kind: "timeout" }), timeoutMs);
      opening.then(resolve);
    });
    try {
      const result = await failure;
      if (result.kind === "opened") STATE.localUrl = url;
      return result;
    } finally {
      globalThis.clearTimeout(timer);
      detach?.();
      if (STATE.localUrl !== url) globalThis.URL.revokeObjectURL(url);
    }
  },
  releaseLocal() {
    if (STATE.localUrl === null) return;
    STATE.viewport?.pause();
    globalThis.URL.revokeObjectURL(STATE.localUrl);
    STATE.localUrl = null;
  },
  /** One seeded seek. cornerstone3D's frame numbers are 1-based. */
  async seek(zeroBased, timeoutMs) {
    const viewport = STATE.viewport;
    const video = viewport.videoElement;
    let drawsAtSeeked = null;
    const markSeeked = () => { drawsAtSeeked = STATE.draws; };
    // Our listener runs before VideoViewport installs its draw listener.
    video.addEventListener("seeked", markSeeked, { once: true });
    try {
      await viewport.setFrameNumber(zeroBased + 1);
      const started = performance.now();
      for (;;) {
        const elapsed = performance.now() - started;
        const painted = drawsAtSeeked !== null && STATE.draws > drawsAtSeeked;
        let observed;
        try {
          observed = this.presentedIdentity();
        } catch (error) {
          if (elapsed >= timeoutMs) throw error;
          await new Promise((done) => raf(done));
          continue;
        }
        // VideoViewport redraws its paused canvas in the seeked event.
        // A newly drawn wrong frame is already a witnessed identity miss.
        if (observed === zeroBased || painted || elapsed >= timeoutMs) {
          return { observed, elapsed_ms: elapsed };
        }
        await new Promise((done) => raf(done));
      }
    } finally {
      video.removeEventListener("seeked", markSeeked);
    }
  },
  /**
   * play starts the viewport's actual playback and fails when the video
   * element does not start. pause stops it. The cine driver owns the
   * window between the two, so one play and one pause bound every
   * observation and no timer inside the page decides when playback stops.
   */
  async play() {
    if (!STATE.viewport) throw new Error("the video viewport is not open");
    await STATE.viewport.play();
    if (!STATE.viewport.isPlaying || STATE.viewport.videoElement.paused) {
      throw new Error("the video viewport did not start playing");
    }
  },
  pause() {
    STATE.viewport?.pause();
  },
  snapshot() {
    return {
      openedAt: STATE.openedAt,
      openDurationMs: STATE.openDurationMs,
      openStartedAt: STATE.openStartedAt,
      firstPaintAt: STATE.firstPaintAt,
      draws: STATE.draws,
      frames: STATE.frames,
      fps: STATE.fps,
      videoWidth: STATE.viewport?.videoWidth ?? null,
      videoHeight: STATE.viewport?.videoHeight ?? null,
      canvasWidth: STATE.viewport?.canvas?.width ?? null,
      canvasHeight: STATE.viewport?.canvas?.height ?? null,
    };
  },
  /**
   * The embedded identity of the frame the canvas actually shows, through
   * the accepted metric's sampler. The read covers 64 by 64: the eight
   * marker blocks occupy the top 64 by 32 and the accepted reader also
   * samples the neutral witness at (48, 48), so a smaller box would read
   * the witness from outside its own data and refuse.
   */
  presentedIdentity() {
    if (typeof window.__videoIdentity !== "function") {
      throw new Error("the page never received the accepted identity reader");
    }
    const canvas = STATE.viewport?.canvas;
    if (!canvas || !canvas.width || !canvas.height) {
      throw new Error("the video viewport has no visible canvas");
    }
    if (canvas.width < 64 || canvas.height < 64) {
      throw new Error("the video canvas is smaller than the identity marker and its neutral witness");
    }
    const context = canvas.getContext("2d");
    const box = context.getImageData(0, 0, 64, 64);
    const sample = (x, y) => {
      const at = (y * box.width + x) * 4;
      return [box.data[at], box.data[at + 1], box.data[at + 2], box.data[at + 3]];
    };
    return window.__videoIdentity(sample);
  },
};

// Physical presentation counting. VideoViewport paints the video element
// onto its canvas with drawImage, so the wrap counts paints of the enabled
// viewport's canvas that carried actual frame data, and records the first
// one that followed the current open's src assignment. A draw call below
// the DOM's HAVE_CURRENT_DATA readyState paints nothing, so counting it
// would claim a frame the canvas never showed.
const draw = CanvasContext.prototype.drawImage;
CanvasContext.prototype.drawImage = function (...args) {
  const result = draw.apply(this, args);
  const source = args[0];
  if (STATE.viewport && this.canvas === STATE.viewport.canvas &&
      source && typeof source.readyState === "number" && source.readyState >= 2) {
    STATE.draws += 1;
    if (STATE.firstPaintAt === null && STATE.openStartedAt !== null &&
        performance.now() >= STATE.openStartedAt) {
      STATE.firstPaintAt = performance.now();
    }
  }
  return result;
};

// The harness checks readiness through this flag, as bench.html's does.
window.__videoBenchLoaded = true;
