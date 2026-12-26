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
  if (profile.status !== undefined && profile.status !== "pending") return profile.status;
  const blend = profile.channel !== undefined;
  const route = "/slide/" + (blend ? "blend-profile/" : "profile/") + owner.nonce + "/" + profile.sop
    + (blend ? "/" + profile.channel : "");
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

export function mountSlide(panel, inspect, status, syncTools, openView, focus, closed, presented) {
  const canvas = panel.querySelector("canvas");
  const context = canvas.getContext("2d", { alpha: false, colorSpace: "srgb" });
  const state = panel.querySelector("output");
  const warning = panel.querySelector("#slide-icc-warning");
  const channelWarning = panel.querySelector("#slide-channel-warning");
  const channelButton = document.getElementById("slide-channels");
  const channelSettings = document.getElementById("slide-channel-settings");
  const channelList = document.getElementById("slide-channel-list");
  const channelNotice = document.getElementById("slide-channel-notice");
  const work = document.createElement("canvas");
  const workContext = work.getContext("2d", { alpha: false, colorSpace: "srgb" });
  let source = null;
  let view = null;
  let job = null;
  let animation = 0;
  let drag = null;
  let mode = "pan";
  let placement = null;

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

  function settingsSnapshot(owner) {
    return { composite: owner.composite, channels: owner.channels.map((item) => ({
      ...item, colour: item.colour.slice(),
    })) };
  }

  function setChannelControls(owner) {
    const active = owner?.composite === true;
    channelButton.hidden = !owner?.channels?.length;
    channelButton.setAttribute("aria-pressed", String(active));
    channelSettings.hidden = !active;
    channelNotice.textContent = "";
    channelList.replaceChildren();
    if (!active) return;
    owner.channels.forEach((channel, index) => {
      const row = document.createElement("div");
      row.className = "channel-row";
      const toggleLabel = document.createElement("label");
      const selected = document.createElement("input");
      selected.type = "checkbox";
      selected.checked = channel.enabled;
      selected.dataset.channel = String(index);
      selected.addEventListener("change", () => {
        if (selected.checked && owner.channels.filter((item) => item.enabled).length >= 8) {
          selected.checked = false;
          channelNotice.textContent = "Select up to eight channels.";
          return;
        }
        channel.enabled = selected.checked;
        channelNotice.textContent = "";
        schedule();
      });
      toggleLabel.append(selected, channel.name);
      row.append(toggleLabel);
      if (channel.authored) {
        const label = document.createElement("span");
        label.textContent = "Archive palette";
        row.append(label);
      } else {
        const colour = document.createElement("input");
        colour.type = "color";
        colour.value = "#" + channel.colour.map((byte) => byte.toString(16).padStart(2, "0")).join("");
        colour.setAttribute("aria-label", channel.name + " colour");
        colour.addEventListener("input", () => {
          channel.colour = [1, 3, 5].map((offset) => Number.parseInt(colour.value.slice(offset, offset + 2), 16));
          schedule();
        });
        row.append(colour);
      }
      const gainLabel = document.createElement("label");
      gainLabel.textContent = "Brightness ";
      const brightness = document.createElement("input");
      brightness.type = "range";
      brightness.min = "0";
      brightness.max = "4";
      brightness.step = "0.05";
      brightness.value = String(channel.gain);
      brightness.setAttribute("aria-label", channel.name + " brightness");
      const gainValue = document.createElement("span");
      gainValue.textContent = String(channel.gain);
      brightness.addEventListener("input", () => {
        channel.gain = Number(brightness.value);
        gainValue.textContent = String(channel.gain);
        schedule();
      });
      gainLabel.append(brightness);
      row.append(gainLabel, gainValue);
      channelList.append(row);
    });
  }

  channelButton.addEventListener("click", () => {
    if (!source?.channels.length) return;
    source.composite = !source.composite;
    setChannelControls(source);
    if (source.composite) openView();
    schedule();
  });

  function close() {
    const previous = source;
    source = null;
    view = null;
    drag = null;
    job?.abort();
    cancelAnimationFrame(animation);
    animation = 0;
    panel.hidden = true;
    setChannelControls(null);
    showColour([]);
    channelWarning.hidden = true;
    canvas.width = 1;
    canvas.height = 1;
    work.width = 1;
    work.height = 1;
    panel.removeAttribute("data-level");
    if (previous) {
      previous.annotationLayer?.remove();
      previous.controller.abort();
      release(previous);
      closed();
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
    const owner = { base, study, nonce, controller, size: null, channels: [], composite: false, revision: 0 };
    source = owner;
    tool("pan");
    panel.hidden = false;
    canvas.width = 1;
    canvas.height = 1;
    state.textContent = "Loading whole-slide metadata.";
    status(state.textContent);
    syncTools();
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
      const opened = await result.json();
      if (source !== owner) return;
      owner.size = opened.size;
      owner.frame = opened.frameOfReferenceUid;
      channelWarning.hidden = !opened.channelsLimited;
      owner.channels = (opened.channels ?? []).map((channel, index) => ({
        ...channel, enabled: index < 8, gain: 1,
      }));
      owner.displayed = settingsSnapshot(owner);
      setChannelControls(owner);
      status("Whole slide opened.");
      fit();
      syncTools();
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

  function place(target, revision) {
    if (panel.parentNode === target && placement === revision) return;
    placement = revision;
    job?.abort();
    drag = null;
    retireAnnotationCamera();
    target.append(panel);
    if (view?.fitted) fit();
    else if (view) schedule();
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
      const presentedView = { ...view, origin: view.origin.slice() };
      const camera = { origin: presentedView.origin, scale: presentedView.scale, viewport: size, density };
      const settings = settingsSnapshot(source);
      const channels = settings.composite ? settings.channels.flatMap((item, channel) =>
        item.enabled ? [{ channel, colour: item.colour, gain: item.gain }] : []) : null;
      const revision = ++source.revision;
      void render(source, camera, controller, channels && { camera, revision, channels }, settings, presentedView);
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

  async function blendInput(owner, tile, key, signal) {
    const path = "/slide/blend-input/" + key;
    const localFrame = await fetch(path, { signal, cache: "no-store" });
    if (localFrame.status !== 204) return;
    const response = await archiveGet(owner.base + "/instances/" + tile.sop + "/frames/" + tile.frame,
      FRAME_ACCEPT, signal);
    const media = response.headers.get("content-type");
    const bytes = await limited(response, FRAME_MAX);
    if (!media) throw new Error("Missing channel frame media type");
    await local(path, bytes, signal, media);
  }

  async function blended(owner, tile, index, revision, signal) {
    const key = owner.nonce + "/" + revision + "/" + index;
    for (let from = 0; from < tile.frames.length; from += 4) {
      const batch = tile.frames.slice(from, from + 4);
      await Promise.allSettled(batch.map((frame, offset) =>
        blendInput(owner, frame, key + "/" + (from + offset), signal)));
    }
    const response = await fetch("/slide/blend/" + key, { signal, cache: "no-store" });
    if (!response.ok) throw new Error("Slide composition refused");
    const raw = new Uint8Array(await response.arrayBuffer());
    return { missing: raw[0], rgb: raw.subarray(1) };
  }

  function draw(target, camera, tile, raw, scratch, scratchContext) {
    const [width, height] = tile.nominal;
    if (raw.length !== width * height * tile.components) throw new Error("Unexpected slide pixel count");
    scratch.width = width;
    scratch.height = height;
    const image = scratchContext.createImageData(width, height);
    for (let from = 0, to = 0; from < raw.length; from += tile.components, to += 4) {
      const mono = raw[from + (tile.components === 2 ? 1 : 0)];
      image.data[to] = mono;
      image.data[to + 1] = tile.components === 3 ? raw[from + 1] : mono;
      image.data[to + 2] = tile.components === 3 ? raw[from + 2] : mono;
      image.data[to + 3] = 255;
    }
    scratchContext.putImageData(image, 0, 0);
    target.drawImage(scratch, 0, 0, ...tile.clip,
      (tile.origin[0] - camera.origin[0]) * camera.scale,
      (tile.origin[1] - camera.origin[1]) * camera.scale,
      tile.extent[0] * camera.scale, tile.extent[1] * camera.scale);
  }

  async function render(owner, camera, controller, composite, settings, presentedView) {
    const { signal } = controller;
    const revision = placement;
    const current = () => source === owner && placement === revision && job === controller && !signal.aborted;
    try {
      const route = composite ? "blend-plan/" : "plan/";
      const response = await local("/slide/" + route + owner.nonce, JSON.stringify(composite ?? camera), signal);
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
      let tileShown = false;
      if (composite) {
        for (const [index, tile] of plan.groups.entries()) {
          if (!current()) return;
          const result = await blended(owner, tile, index, plan.revision, signal);
          if (!current()) return;
          failures += result.missing;
          if (result.rgb.length) {
            draw(workContext, camera, { ...tile, components: 3 }, result.rgb, scratch, scratchContext);
            tileShown = true;
          }
        }
      } else {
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
              tileShown = true;
              drawn.add(statuses.get(tile.sop));
              tile.presented = true;
            }
          }
        }
      }
      if (!current()) return;
      canvas.width = work.width;
      canvas.height = work.height;
      context.drawImage(work, 0, 0);
      owner.displayed = settings;
      owner.displayedView = presentedView;
      owner.annotationCamera = tileShown ? camera : null;
      paintAnnotations(owner);
      owner.observation = composite ? null : {
        level: plan.level, camera, tiles: plan.tiles,
      };
      panel.dataset.level = String(plan.level);
      presented();
      showColour([...drawn]);
      if (composite) {
        if (!composite.channels.length) state.textContent = "No slide channels selected.";
        else if (!plan.groups.length) state.textContent = "No selected channel tiles are visible.";
        else if (failures) state.textContent = "Some visible channel tiles or archive colours are unavailable.";
        else state.textContent = "Slide channels, level " + (plan.level + 1) + ".";
        return;
      }
      state.textContent = failures ? "Some visible tiles could not be loaded. Move the view to retry."
        : "Whole slide, level " + (plan.level + 1) + ".";
    } catch {
      if (current()) {
        if (composite || owner.displayed.composite) {
          owner.composite = owner.displayed.composite;
          owner.channels = owner.displayed.channels;
          owner.displayed = settingsSnapshot(owner);
          if (owner.displayedView) view = { ...owner.displayedView, origin: owner.displayedView.origin.slice() };
          setChannelControls(owner);
          state.textContent = "The slide channel change could not be applied.";
          return;
        }
        owner.observation = null;
        owner.annotationCamera = null;
        owner.annotationLayer?.hide();
        presented();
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

  function observed() {
    const observation = source?.observation;
    if (!observation || !view) return null;
    const size = viewport();
    return size.every((value, axis) => value === observation.camera.viewport[axis]) ? observation : null;
  }

  function visibleTile(observation, [x, y]) {
    return observation.tiles.findLast(({ origin, extent, presented: shown }) =>
      shown && x >= origin[0] && x < origin[0] + extent[0] && y >= origin[1] && y < origin[1] + extent[1]);
  }

  function point(event) {
    const observation = observed();
    if (!observation || event.target !== canvas) return null;
    const rect = canvas.getBoundingClientRect();
    const { origin, scale } = observation.camera;
    const pixel = [origin[0] + (event.clientX - rect.left) / scale,
      origin[1] + (event.clientY - rect.top) / scale];
    const tile = visibleTile(observation, pixel);
    return tile ? { observation, pixel, sop: tile.sop, frame: tile.frame } : null;
  }

  function pointClient(pixel) {
    const observation = observed();
    if (!observation || !visibleTile(observation, pixel)) return null;
    const { origin, scale, viewport: extent } = observation.camera;
    const [x, y] = pixel.map((value, axis) => (value - origin[axis]) * scale);
    if (x < 0 || y < 0 || x >= extent[0] || y >= extent[1]) return null;
    const rect = canvas.getBoundingClientRect();
    return { x: rect.left + x, y: rect.top + y };
  }

  function paintAnnotations(owner) {
    if (!owner.annotationLayer) return;
    if (!annotationCameraFits(owner)) { owner.annotationLayer.hide(); return; }
    const { origin, scale, viewport: [width, height] } = owner.annotationCamera;
    owner.annotationLayer.show([scale, 0, 0, scale, -origin[0] * scale, -origin[1] * scale], width, height);
  }

  function annotationCameraFits(owner) {
    return owner?.annotationCamera && viewport().every((value, axis) => value === owner.annotationCamera.viewport[axis]);
  }

  function retireAnnotationCamera() {
    if (!source?.annotationCamera) return;
    source.annotationCamera = null;
    source.annotationLayer?.hide();
    presented();
  }

  function reveal(pixel) {
    if (!view) return false;
    view.origin = viewport().map((size, axis) => pixel[axis] - size / view.scale / 2);
    view.fitted = false;
    schedule();
    return true;
  }

  canvas.addEventListener("focus", focus);
  canvas.addEventListener("wheel", (event) => {
    if (!view) return;
    focus();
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
    if (!annotationCameraFits(source)) retireAnnotationCamera();
    if (view.fitted) fit();
    else schedule();
  }).observe(canvas);
  window.addEventListener("pagehide", close);
  function tool(next) {
    mode = next;
    panel.dataset.tool = next;
    syncTools();
  }
  return {
    open, close, fit, place, observed, point, pointClient, reveal, active: () => source !== null, tool,
    placement: () => source?.frame ? { kind: "pyramid", id: source.nonce, frame: source.frame } : null,
    annotationTarget: () => annotationCameraFits(source) ? { key: source, study: source.study, nonce: source.nonce } : null,
    setAnnotationLayer(owner, layer) {
      if (owner !== source) { layer?.remove(); return; }
      owner.annotationLayer = layer;
      paintAnnotations(owner);
    },
  };

}
