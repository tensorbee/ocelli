/* global window, document, CanvasRenderingContext2D, performance, requestAnimationFrame, activeViewport, showIndex, togglePlay */
// The folder viewer page's video observation and drive surface.
//
// Everything the video runners and the video comparison do inside the page
// lives here, as functions Playwright serialises into the page. The page's
// own classic top-level functions, `activeViewport`, `showIndex`, `togglePlay`
// and `currentImage`, are the only viewer entry points used. No parallel
// video element, no direct library canvas and no reported index stands in
// for the picture: frame identity is read from the actual visible canvas
// pixels of `.cell.active canvas.view` through the viewport's actual geometry
// map, and a blank canvas cannot pass as identity 0 because the identity
// reader refuses absent neutral content.
//
// The functions passed to `page.evaluate` must be self-contained: Playwright
// serialises their source, so none may close over module scope. The shared
// page-side helpers are installed into the page from
// `videoInstallScript`'s own provider, so the page decodes identities with
// the accepted metric, reads them through the geometry map and seeks through
// the one seek helper, never with a second copy of any of them.

/**
 * Install the accepted identity reader and the geometry-mapped read into the
 * page, before any page script runs. Both are injected as source text, so
 * the page decodes identities with the accepted metric's own function and
 * the geometry map's own function, never with copies or eval.
 */
export function videoInstallScript(readerSource, readSource) {
  for (const [name, source] of [["reader", readerSource], ["read", readSource]]) {
    if (typeof source !== "string" || !source.includes("function")) {
      throw new Error(`the video ${name} source is not a function source`);
    }
  }
  if (!readerSource.includes("neutral patch")) {
    throw new Error("the identity reader source is not the accepted metric");
  }
  // The shared seek helper is installed here, from this module's own
  // function source, because the serialised battery cannot reach any module
  // binding once Playwright has copied it into the page: a page-side caller
  // that is not installed is a ReferenceError in the real page. The one
  // provider keeps every page-side helper's installation in one place.
  return `window.__videoIdentity = (${readerSource});
window.__videoReadIdentity = (${readSource});
window.__videoSeekOne = (${videoSeekOne.toString()});
window.__videoFirstFrameSample = (${videoFirstFrameSample.toString()});`;
}

/** The init script: physical commit and file-post observation. */
export function observeVideoPage() {
  const state = { commits: [], commitSequence: 0, filePosts: [] };
  window.__videoBench = state;
  const put = CanvasRenderingContext2D.prototype.putImageData;
  CanvasRenderingContext2D.prototype.putImageData = function (...args) {
    const result = put.apply(this, args);
    const canvas = this.canvas;
    if (canvas && canvas.classList.contains("view") &&
        canvas.closest(".cell.active")) {
      state.commitSequence += 1;
      state.commits.push({ sequence: state.commitSequence, at: performance.now() });
    }
    return result;
  };
  const originalFetch = window.fetch.bind(window);
  window.fetch = function observed(input, init) {
    const url = typeof input === "string" ? input : (input && input.url) || "";
    if (url.endsWith("/file")) {
      state.filePosts.push({ at: performance.now(), url });
    }
    return originalFetch(input, init);
  };
}

/**
 * One identity observation through the actual geometry map.
 *
 * The inverse of the page's own `clientToImage` mapping places each source
 * pixel of the 64 by 32 marker region on the visible canvas, one
 * `getImageData` reads that mapped bounding box, and the accepted metric
 * decodes the eight blocks from those actual canvas pixels. Rotation, flip,
 * scale, pan and device ratio all come from the live viewport record and the
 * live canvas rectangle. A marker outside the laid-out canvas refuses.
 */
export function videoReadIdentity() {
  const read = window.__videoIdentity;
  if (typeof read !== "function") {
    throw new Error("the page never received the accepted identity reader");
  }
  const vp = activeViewport();
  const canvas = document.querySelector(".cell.active canvas.view");
  if (!canvas || !canvas.width || !canvas.height) {
    throw new Error("the active viewport has no visible canvas");
  }
  const rect = canvas.getBoundingClientRect();
  if (!rect.width || !rect.height) {
    throw new Error("the active canvas is not laid out");
  }
  const cell = vp.dom.cell.getBoundingClientRect();
  const rad = -vp.rotation * Math.PI / 180;
  const cos = Math.cos(rad);
  const sin = Math.sin(rad);
  const fx = vp.flipH ? -1 : 1;
  const fy = vp.flipV ? -1 : 1;
  const scaleX = canvas.width / rect.width;
  const scaleY = canvas.height / rect.height;
  const toCanvas = (x, y) => {
    const rx = (x - vp.imageWidth / 2) * fx * vp.scale * vp.aspectX;
    const ry = (y - vp.imageHeight / 2) * fy * vp.scale * vp.aspectY;
    const x0 = rx * cos + ry * sin;
    const y0 = -rx * sin + ry * cos;
    const clientX = x0 + cell.left + cell.width / 2 + vp.panX;
    const clientY = y0 + cell.top + cell.height / 2 + vp.panY;
    return {
      x: (clientX - rect.left) * scaleX,
      y: (clientY - rect.top) * scaleY,
    };
  };
  // The bounding box covers the marker region and the neutral probe pixel
  // the accepted metric reads at (48, 48), which sits below the marker.
  const corners = [
    toCanvas(0, 0), toCanvas(64, 0), toCanvas(0, 32), toCanvas(64, 32),
    toCanvas(48, 48),
  ];
  const left = Math.max(0, Math.floor(Math.min(...corners.map((p) => p.x))));
  const top = Math.max(0, Math.floor(Math.min(...corners.map((p) => p.y))));
  // One pixel of margin on the right and bottom edges, because a mapped
  // coordinate that lands exactly on the boundary must stay inside the box.
  const right = Math.min(canvas.width, Math.ceil(Math.max(...corners.map((p) => p.x))) + 1);
  const bottom = Math.min(canvas.height, Math.ceil(Math.max(...corners.map((p) => p.y))) + 1);
  if (right - left < 1 || bottom - top < 1) {
    throw new Error("the identity marker is outside the visible canvas");
  }
  const box = canvas.getContext("2d").getImageData(left, top, right - left, bottom - top);
  const sample = (x, y) => {
    const p = toCanvas(x, y);
    const column = Math.round(p.x) - left;
    const row = Math.round(p.y) - top;
    if (column < 0 || row < 0 || column >= box.width || row >= box.height) {
      throw new Error("the identity marker is outside the visible canvas");
    }
    const at = (row * box.width + column) * 4;
    return [box.data[at], box.data[at + 1], box.data[at + 2], box.data[at + 3]];
  };
  return read(sample);
}

/**
 * One animation-frame observation while cine plays: the physical identity on
 * the canvas and the page's own late sentence. `late` is read from the cine
 * line the page itself writes when play is running slower than the stream
 * asks, never from a reported rate. The sentence is defined once here, and
 * every page-side reader and control spells it from this module.
 */
export const VIDEO_LATE_SENTENCE = "Playing slower than the stream asks";

/**
 * Page side: the first-frame observation. The clock starts at the page's
 * first POST /file of the clip and stops at the first physical commit on
 * the active viewport's canvas that follows it. The identity of that
 * presented frame is read from the canvas pixels. An optional opening
 * watermark binds a reused page to its own new file post and physical commit.
 * Self-contained for Playwright serialisation.
 */
export function videoFirstFrameSample(opening) {
  const state = window.__videoBench;
  const post = state.filePosts[opening?.filePostIndex ?? 0];
  if (!post) throw new Error("the page posted no video file");
  const commit = state.commits.find((row) => row.at >= post.at &&
    (opening?.commitSequence === undefined || row.sequence > opening.commitSequence));
  if (!commit) throw new Error("no physical commit followed the file post");
  return {
    first_frame_ms: commit.at - post.at,
    identity: window.__videoReadIdentity(),
    file_posts: state.filePosts.length,
    producer: typeof activeViewport === "function" ? activeViewport().paintedImage?.video?.source?.producer ?? null : null,
  };
}

/**
 * Page side: ten seconds of the page's own play loop. Each animation frame
 * samples the visible canvas identity and the page's late sentence. A read
 * that refuses stops the observation: a blank canvas is a fault, never
 * identity 0. Self-contained for Playwright serialisation.
 */
export function videoCineSampleRun(seconds) {
  return (async (seconds) => {
    const samples = [];
    const startedAt = performance.now();
    const endAt = startedAt + seconds;
    togglePlay();
    let failure = null;
    await new Promise((done) => {
      function frame() {
        const at = performance.now();
        if (at >= endAt || failure) {
          done();
          return;
        }
        const line = document.getElementById("cine-line");
        const text = line ? line.textContent || "" : "";
        try {
          samples.push({
            at,
            identity: window.__videoReadIdentity(),
            late: text.includes("Playing slower than the stream asks"),
          });
        } catch (error) {
          failure = String(error?.message ?? error);
          done();
          return;
        }
        requestAnimationFrame(frame);
      }
      requestAnimationFrame(frame);
    });
    togglePlay();
    const endedAt = performance.now();
    return { samples, startedAt, endedAt, failure };
  })(seconds);
}

/**
 * Page side: one seeded seek. The clock starts BEFORE the page's own
 * `showIndex` request, so the measured time carries the whole fetch, decode
 * and publication work and not only the following observation turn. The
 * request turn is owned: its rejection becomes this seek's named refusal,
 * never an unhandled page error, and the whole seek is bounded by the
 * timeout from that same start. The observation completes when the visible
 * canvas presents the requested embedded identity: on timeout the
 * observation records the identity the canvas actually shows, so a wrong
 * physical frame becomes a named miss instead of a faster success.
 * Self-contained for Playwright serialisation.
 */
export function videoSeekOne(request) {
  return (async ({ requested, timeoutMs }) => {
    const started = performance.now();
    let refusal = null;
    const turn = Promise.resolve(showIndex(activeViewport(), requested)).catch((error) => {
      refusal = String(error?.message ?? error);
      return null;
    });
    let timerHandle;
    const bounded = await Promise.race([
      turn,
      new Promise((done) => {
        timerHandle = setTimeout(() => done("timeout"), timeoutMs);
      }),
    ]);
    clearTimeout(timerHandle);
    if (refusal !== null) {
      return {
        requested, observed: -1, elapsed_ms: performance.now() - started,
        error: refusal, refused: true,
      };
    }
    if (bounded === "timeout") {
      return {
        requested, observed: -1, elapsed_ms: performance.now() - started,
        error: `the seek request exceeded its ${timeoutMs} ms bound`, timeout: true,
      };
    }
    return await new Promise((done) => {
      function frame() {
        let observed;
        try {
          observed = window.__videoReadIdentity();
        } catch (error) {
          done({ requested, observed: -1, elapsed_ms: performance.now() - started, error: String(error?.message ?? error) });
          return;
        }
        if (observed === requested || performance.now() - started >= timeoutMs) {
          done({ requested, observed, elapsed_ms: performance.now() - started });
          return;
        }
        requestAnimationFrame(frame);
      }
      requestAnimationFrame(frame);
    });
  })(request);
}

/**
 * Page side: the seeded seeks, in order, in one page evaluation. The one
 * seek helper is the shared installation `videoInstallScript` placed on the
 * page from its own source; a page that never received it is a named
 * refusal, because a serialised function cannot reach any module binding.
 * Self-contained for Playwright serialisation.
 */
export function videoSeekBattery(request) {
  return (async ({ indices, timeoutMs }) => {
    const seekOne = window.__videoSeekOne;
    if (typeof seekOne !== "function") {
      throw new Error("the page never received the shared seek helper");
    }
    const observations = [];
    for (const requested of indices) {
      observations.push(await seekOne({ requested, timeoutMs }));
    }
    return observations;
  })(request);
}

/**
 * Page side: one AC24 decode-30 repetition. The page's own video cell client
 * releases the cell first, so the page's own next request starts a fresh
 * producer; a page without that client cannot establish the contract and the
 * repetition is unavailable with that cause, never a figure over retained
 * state. The clock starts at the showIndex call for the target, the request
 * turn is owned (its refusal is named, never an unhandled page error) and
 * the whole repetition is bounded by the timeout. The observation completes
 * only on a physical commit PAST the release watermark whose visible canvas
 * presents the target's identity, so the previous producer's retained frame,
 * however identical, never satisfies a repetition. Self-contained for
 * Playwright serialisation.
 */
export function videoDecode30(request) {
  return (async ({ target, timeoutMs }) => {
    const unavailable = (reason) => ({
      available: false,
      reason,
      elapsed_ms: null,
      observed: -1,
      error: reason,
      fresh_commit: false,
      commit_sequence: null,
    });
    const state = window.__videoBench;
    if (!state) {
      return unavailable("the page never installed the physical commit observer");
    }
    if (typeof window.videoClient !== "function") {
      return unavailable(
        "the page exposes no video cell client, so no fresh producer can be established",
      );
    }
    let client;
    try {
      client = await window.videoClient();
    } catch (error) {
      return unavailable(`the video cell client refused: ${String(error?.message ?? error)}`);
    }
    if (client === null || typeof client !== "object" || typeof client.release !== "function") {
      return unavailable("the video cell client offers no cell release");
    }
    const viewport = activeViewport();
    try {
      await client.release(viewport.cell);
    } catch (error) {
      return unavailable(`the cell release refused: ${String(error?.message ?? error)}`);
    }
    // Setup and any paint it caused finish before the measured seek.
    const watermark = state.commitSequence;
    const started = performance.now();
    let refusal = null;
    const turn = Promise.resolve(showIndex(viewport, target)).catch((error) => {
      refusal = String(error?.message ?? error);
      return null;
    });
    let timerHandle;
    const bounded = await Promise.race([
      turn,
      new Promise((done) => {
        timerHandle = setTimeout(() => done("timeout"), timeoutMs);
      }),
    ]);
    clearTimeout(timerHandle);
    if (refusal !== null) {
      return unavailable(`the fresh producer's showIndex turn refused: ${refusal}`);
    }
    if (bounded === "timeout") {
      return unavailable(`the fresh producer's showIndex turn exceeded its ${timeoutMs} ms bound`);
    }
    const observed = await new Promise((done) => {
      let lastError = null;
      function frame() {
        let identity = -1;
        let fresh = false;
        try {
          fresh = state.commitSequence > watermark;
          identity = window.__videoReadIdentity();
        } catch (error) {
          // A released cell may blank the canvas while the fresh producer
          // starts. The poll continues to the bound and the last cause
          // travels with the result.
          lastError = String(error?.message ?? error);
        }
        if ((fresh && identity === target) || performance.now() - started >= timeoutMs) {
          done({ observed: identity, fresh: fresh && identity === target, error: lastError });
          return;
        }
        requestAnimationFrame(frame);
      }
      requestAnimationFrame(frame);
    });
    return {
      available: true,
      elapsed_ms: performance.now() - started,
      observed: observed.observed,
      error: observed.error ?? null,
      fresh_commit: observed.fresh,
      commit_sequence: state.commitSequence,
      release_watermark: watermark,
    };
  })(request);
}
