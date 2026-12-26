/* global AbortController, AbortSignal, Blob, ResizeObserver, URL, cancelAnimationFrame, crypto, devicePixelRatio, document, fetch, requestAnimationFrame, window */
// Loaded only when the user opens a whole slide.
const FRAME_MAX = 4 * 1024 * 1024;
const METADATA_MAX = 16 * 1024 * 1024;
const PROFILE_MAX = 4 * 1024 * 1024 + 4096;
const PROFILE_ACCEPT = 'application/octet-stream, multipart/related; type="application/octet-stream"';
const FRAME_ACCEPT = 'multipart/related; type="application/octet-stream"; transfer-syntax=1.2.840.10008.1.2.1';
const BACKGROUND = "#11151b";

async function limited(response, limit) {
  if (!response.ok || !response.body || Number(response.headers.get("content-length")) > limit) {
    await response.body?.cancel();
    throw new Error("Slide response refused");
  }
  const reader = response.body.getReader();
  const chunks = [];
  let length = 0;
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      length += value.byteLength;
      if (length > limit) throw new Error("Slide response limit");
      chunks.push(value);
    }
  } catch (error) {
    await reader.cancel().catch(() => {});
    throw error;
  } finally {
    reader.releaseLock();
  }
  return new Blob(chunks);
}

function archiveGet(url, accept, signal) {
  return fetch(url, { headers: { Accept: accept }, credentials: "omit", mode: "cors",
    redirect: "error", cache: "no-store", signal: AbortSignal.any([signal, AbortSignal.timeout(15000)]) });
}

function local(path, body, signal, media = "application/json") {
  return fetch(path, { method: "POST", body, headers: { "Content-Type": media },
    cache: "no-store", signal });
}

async function settleProfile(owner, profile, signal) {
  if (profile.status !== "pending") return profile.status;
  const route = "/slide/profile/" + owner.nonce + "/" + profile.sop;
  let result;
  try {
    const url = new URL(profile.uri);
    const origin = new URL(owner.base).origin;
    if (url.origin !== origin || url.username || url.password || url.hash) throw new Error("Profile location refused");
    const archive = await archiveGet(url, PROFILE_ACCEPT, signal);
    const media = archive.headers.get("content-type");
    if (!media) {
      await archive.body?.cancel();
      throw new Error("Missing profile media type");
    }
    result = await local(route, await limited(archive, PROFILE_MAX), signal, media);
    if (!result.ok) throw new Error("Profile response refused");
  } catch (error) {
    if (signal.aborted) throw error;
    result = await local(route, "", signal);
  }
  if (!result.ok) throw new Error("Profile disposition refused");
  return (await result.json()).status;
}

export function mountSlide(panel, inspect, status, syncTools) {
  const canvas = panel.querySelector("canvas");
  const context = canvas.getContext("2d", { alpha: false, colorSpace: "srgb" });
  const state = panel.querySelector("output");
  const warning = panel.querySelector("#slide-icc-warning");
  const work = document.createElement("canvas");
  const workContext = work.getContext("2d", { alpha: false, colorSpace: "srgb" });
  let source = null;
  let view = null;
  let job = null;
  let animation = 0;
  let drag = null;
  let mode = "pan";

  function showColour(statuses) {
    const reasons = [];
    if (statuses.includes("missing")) reasons.push("Some visible RGB tiles have no ICC profile.");
    if (statuses.includes("refused")) reasons.push("Some visible ICC profiles could not be applied.");
    warning.textContent = reasons.join(" ");
    warning.hidden = reasons.length === 0;
    if (statuses.includes("applied")) reasons.unshift("ICC colour applied to sRGB.");
    inspect.textContent = reasons.join(" ");
    inspect.hidden = reasons.length === 0;
  }

  function close() {
    const previous = source;
    source = null;
    view = null;
    drag = null;
    job?.abort();
    cancelAnimationFrame(animation);
    animation = 0;
    panel.hidden = true;
    showColour([]);
    canvas.width = 1;
    canvas.height = 1;
    work.width = 1;
    work.height = 1;
    panel.removeAttribute("data-level");
    if (previous) {
      previous.controller.abort();
      release(previous);
      syncTools();
    }
  }

  function release(owner) {
    fetch("/slide/close/" + owner.nonce, { method: "POST", body: "", keepalive: true })
      .catch(() => {});
  }

  async function open(service, study, series) {
    close();
    const base = service.replace(/\/$/, "") + "/studies/" + study + "/series/" + series;
    const controller = new AbortController();
    const nonce = crypto.randomUUID().replaceAll("-", "");
    const owner = { base, nonce, controller, size: null };
    source = owner;
    tool("pan");
    panel.hidden = false;
    canvas.width = 1;
    canvas.height = 1;
    state.textContent = "Loading whole-slide metadata.";
    status(state.textContent);
    try {
      const reservation = await local("/slide/reserve/" + nonce, "");
      if (source !== owner) {
        release(owner);
        return;
      }
      if (!reservation.ok) throw new Error("Slide reservation refused");
      const response = await archiveGet(base + "/metadata", "application/dicom+json", controller.signal);
      if (response.headers.get("content-type")?.split(";")[0].trim().toLowerCase() !== "application/dicom+json") {
        await response.body?.cancel();
        throw new Error("Slide metadata type");
      }
      const body = await limited(response, METADATA_MAX);
      // Once this bounded request starts, await the acknowledgement even if the
      // view closes. Closing before native admission must also release late admission.
      if (source !== owner) return;
      const result = await local("/slide/open/" + nonce + "/" + study + "/" + series, body);
      if (source !== owner) {
        release(owner);
        return;
      }
      if (!result.ok) throw new Error("Slide metadata refused");
      owner.size = (await result.json()).size;
      if (source !== owner) return;
      status("Whole slide opened.");
      fit();
      canvas.focus({ preventScroll: true });
    } catch {
      release(owner);
      if (source !== owner) return;
      state.textContent = "This series could not be opened as a whole slide.";
      status(state.textContent);
    }
  }

  function viewport() {
    return [Math.max(1, Math.min(8192, canvas.clientWidth)), Math.max(1, Math.min(8192, canvas.clientHeight))];
  }

  function fit() {
    if (!source?.size) return;
    const size = viewport();
    const scale = Math.min(256, ...size.map((length, axis) => length / source.size[axis]));
    view = { scale, origin: size.map((length, axis) => (source.size[axis] - length / scale) / 2), fitted: true };
    schedule();
  }

  function schedule() {
    job?.abort();
    if (animation) return;
    animation = requestAnimationFrame(() => {
      animation = 0;
      if (!source?.size || !view) return;
      const controller = new AbortController();
      job = controller;
      const size = viewport();
      // Cap the canvas to four million backing pixels independently of DPR.
      const density = Math.max(0.125, Math.min(4, devicePixelRatio,
        8192 / Math.max(...size), Math.sqrt(4_000_000 / (size[0] * size[1]))));
      const camera = { origin: view.origin.slice(), scale: view.scale, viewport: size, density };
      void render(source, camera, controller);
    });
  }

  async function frame(owner, tile, signal) {
    const path = "/slide/frame/" + owner.nonce + "/" + tile.sop + "/" + tile.frame;
    let result = await fetch(path, { signal, cache: "no-store" });
    if (result.status === 204) {
      const response = await archiveGet(owner.base + "/instances/" + tile.sop + "/frames/" + tile.frame,
        FRAME_ACCEPT, signal);
      const media = response.headers.get("content-type");
      const bytes = await limited(response, FRAME_MAX);
      if (!media) throw new Error("Missing slide media type");
      result = await local(path, bytes, signal, media);
    }
    if (!result.ok) throw new Error("Slide frame refused");
    return new Uint8Array(await result.arrayBuffer());
  }

  function draw(target, camera, tile, raw, scratch, scratchContext) {
    const [width, height] = tile.nominal;
    if (raw.length !== width * height * tile.components) throw new Error("Unexpected slide pixel count");
    scratch.width = width;
    scratch.height = height;
    const image = scratchContext.createImageData(width, height);
    for (let from = 0, to = 0; from < raw.length; from += tile.components, to += 4) {
      image.data[to] = raw[from];
      image.data[to + 1] = raw[from + (tile.components === 3 ? 1 : 0)];
      image.data[to + 2] = raw[from + (tile.components === 3 ? 2 : 0)];
      image.data[to + 3] = 255;
    }
    scratchContext.putImageData(image, 0, 0);
    target.drawImage(scratch, 0, 0, ...tile.clip,
      (tile.origin[0] - camera.origin[0]) * camera.scale,
      (tile.origin[1] - camera.origin[1]) * camera.scale,
      tile.extent[0] * camera.scale, tile.extent[1] * camera.scale);
  }

  async function render(owner, camera, controller) {
    const { signal } = controller;
    const current = () => source === owner && job === controller && !signal.aborted;
    try {
      const response = await local("/slide/plan/" + owner.nonce, JSON.stringify(camera), signal);
      if (!response.ok) throw new Error("Slide plan refused");
      const plan = await response.json();
      if (!current()) return;
      work.width = Math.max(1, Math.floor(camera.viewport[0] * camera.density));
      work.height = Math.max(1, Math.floor(camera.viewport[1] * camera.density));
      workContext.fillStyle = BACKGROUND;
      workContext.fillRect(0, 0, work.width, work.height);
      workContext.setTransform(work.width / camera.viewport[0], 0, 0, work.height / camera.viewport[1], 0, 0);
      workContext.imageSmoothingEnabled = false;
      state.textContent = "Loading visible slide tiles.";
      const statuses = new Map();
      for (let from = 0; current() && from < plan.profiles.length; from += 4) {
        const profiles = plan.profiles.slice(from, from + 4);
        const resolved = await Promise.all(profiles.map((profile) => settleProfile(owner, profile, signal)));
        if (!current()) return;
        for (const [index, profile] of profiles.entries()) statuses.set(profile.sop, resolved[index]);
      }
      const drawn = new Set();
      const scratch = document.createElement("canvas");
      const scratchContext = scratch.getContext("2d", { alpha: false, colorSpace: "srgb" });
      let failures = 0;
      // Native plan order decides overlap. Bound in-flight bodies while
      // drawing in that order irrespective of cache or archive latency.
      for (let from = 0; current() && from < plan.tiles.length; from += 4) {
        const tiles = plan.tiles.slice(from, from + 4);
        const results = await Promise.allSettled(tiles.map((tile) => frame(owner, tile, signal)));
        if (!current()) return;
        for (const [index, tile] of tiles.entries()) {
          const result = results[index];
          if (result.status === "rejected") {
            failures++;
          } else {
            draw(workContext, camera, tile, result.value, scratch, scratchContext);
            drawn.add(statuses.get(tile.sop));
          }
        }
      }
      if (!current()) return;
      canvas.width = work.width;
      canvas.height = work.height;
      context.drawImage(work, 0, 0);
      panel.dataset.level = String(plan.level);
      showColour([...drawn]);
      state.textContent = failures ? "Some visible tiles could not be loaded. Move the view to retry."
        : "Whole slide, level " + (plan.level + 1) + ".";
    } catch {
      if (current()) {
        canvas.width = 1;
        canvas.height = 1;
        context.fillStyle = BACKGROUND;
        context.fillRect(0, 0, 1, 1);
        panel.removeAttribute("data-level");
        showColour([]);
        state.textContent = "This slide view could not be loaded.";
      }
    }
  }

  function zoom(x, y, change) {
    if (!view) return;
    const anchor = [x, y];
    const minimum = Math.min(...viewport().map((length, axis) => length / source.size[axis])) / 4;
    const scale = Math.max(1e-8, minimum, Math.min(256, view.scale * change));
    view.origin = view.origin.map((origin, axis) => origin + anchor[axis] / view.scale - anchor[axis] / scale);
    view.scale = scale;
    view.fitted = false;
    schedule();
  }

  canvas.addEventListener("wheel", (event) => {
    if (!view) return;
    event.preventDefault();
    zoom(event.offsetX, event.offsetY, Math.exp(Math.max(-2, Math.min(2, -event.deltaY / 250))));
  }, { passive: false });
  canvas.addEventListener("pointerdown", (event) => {
    if (!view || drag || event.button !== 0) return;
    canvas.setPointerCapture(event.pointerId);
    drag = { id: event.pointerId, x: event.clientX, y: event.clientY, anchor: [event.offsetX, event.offsetY] };
  });
  canvas.addEventListener("pointermove", (event) => {
    if (drag?.id !== event.pointerId || !view) return;
    const dx = event.clientX - drag.x;
    const dy = event.clientY - drag.y;
    drag.x = event.clientX;
    drag.y = event.clientY;
    if (mode === "zoom") {
      zoom(...drag.anchor, Math.exp(Math.max(-2, Math.min(2, -dy / 120))));
    } else {
      view.origin = [view.origin[0] - dx / view.scale, view.origin[1] - dy / view.scale];
      view.fitted = false;
      schedule();
    }
  });
  canvas.addEventListener("lostpointercapture", () => { drag = null; });
  for (const name of ["wheel", "pointerdown", "pointermove", "pointerup", "pointercancel", "dblclick"]) {
    panel.addEventListener(name, (event) => event.stopPropagation());
  }
  panel.querySelector("button").addEventListener("click", close);
  new ResizeObserver(() => {
    if (!view) return;
    if (view.fitted) fit();
    else schedule();
  }).observe(canvas);
  window.addEventListener("pagehide", close);
  function tool(next) {
    mode = next;
    panel.dataset.tool = next;
    syncTools();
  }
  return { open, close, fit, active: () => source !== null, tool };

}
