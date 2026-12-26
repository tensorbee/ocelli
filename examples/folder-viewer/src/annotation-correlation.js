/* global AbortController, document, fetch */

const FILE_LIMIT = 2048;
const POINT_LIMIT = 64;

export function mountCorrelation(panel, wrap, provider) {
  const place = panel.querySelector("#correlation-place");
  const points = panel.querySelector("#correlation-points");
  const reveal = panel.querySelector("#correlation-reveal");
  const remove = panel.querySelector("#correlation-remove");
  const file = panel.querySelector("#correlation-file");
  const clear = panel.querySelector("#correlation-clear-registration");
  const status = panel.querySelector("#correlation-status");
  const coordinates = panel.querySelector("#correlation-coordinates");
  const markers = new Map();
  let scene = null;
  let registration = null;
  let records = [];
  let selected = null;
  let draft = null;
  let armed = false;
  let task = null;
  let nextPoint = 1;
  let slideLocator = null;
  let volumeLocator = null;

  function clearMarkers() {
    for (const { marker } of markers.values()) marker.remove();
    markers.clear();
  }

  function marker(slot, client, derived) {
    const cell = provider.cell(slot.cell);
    if (!cell) return;
    const existing = markers.get(slot.cell);
    if (!client) {
      existing?.marker.remove();
      markers.delete(slot.cell);
      return;
    }
    const box = cell.getBoundingClientRect();
    const node = existing?.marker ?? document.createElement("span");
    node.className = "correlation-marker";
    node.dataset.derived = String(derived);
    node.setAttribute("aria-hidden", "true");
    node.style.left = (client.x - box.left) + "px";
    node.style.top = (client.y - box.top) + "px";
    if (!existing) {
      cell.append(node);
      markers.set(slot.cell, { marker: node });
    }
  }

  function find(point) {
    return point ? scene?.placements.find(({ source }) =>
      source.kind === point.kind && source.id === point.id && source.frame === point.frame) : null;
  }

  function matchesSlot(slot) {
    return scene?.placements.includes(slot);
  }

  function selectVolume(point) {
    const found = find(point);
    const focused = scene?.placements.find(slot => slot.cell === scene.focus);
    return found && focused?.source.kind === "volume"
      && focused.source.id === found.source.id && focused.source.frame === found.source.frame ? focused : found;
  }

  function slideSlot() {
    return scene?.placements.find(({ source }) => source.kind === "pyramid");
  }

  function endTask() {
    task?.controller.abort();
    task = null;
  }

  function begin() {
    endTask();
    const operation = { controller: new AbortController(), scene };
    task = operation;
    return operation;
  }

  function current(operation) {
    return task === operation && scene === operation.scene;
  }

  function setArmed(value) {
    armed = value;
    place.textContent = value ? "Cancel point" : "Place correlation point";
    place.setAttribute("aria-pressed", String(value));
    wrap.classList.toggle("correlation-armed", value);
  }

  function showSelected() {
    points.replaceChildren();
    for (const record of records) {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = "Point " + record.id + (record.projected ? " · Registration" : " · Manual pair");
      button.setAttribute("aria-pressed", String(record === selected));
      button.addEventListener("click", () => select(record));
      points.append(button);
    }
    reveal.hidden = !selected;
    remove.hidden = !selected;
    clear.hidden = !registration;
    const label = (point) => point.position.map((axis) => axis.toFixed(2)).join(", ");
    coordinates.textContent = selected
      ? "Slide (" + label(selected.slide) + ") mm. Volume (" + label(selected.volume) + ") mm LPS."
      : "";
  }

  async function request(payload, signal) {
    const response = await fetch("/annotation-correlation", {
      method: "POST", headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload), signal,
    });
    if (!response.ok) throw new Error("The point or registration could not be applied.");
    return response.json();
  }

  function identity(slot, position) {
    const { kind, id, frame } = slot.source;
    return { kind, id, frame, position };
  }

  async function observe(slot, event, operation) {
    if (slot.source.kind === "pyramid") {
      const slide = provider.slide();
      const captured = slide?.point(event);
      if (!captured) return null;
      const { observation, pixel, sop, frame } = captured;
      const reply = await request({
        operation: "slide-point", slide: slot.source.id, level: observation.level, pixel, sop, frame,
      }, operation.controller.signal);
      return slide.observed() === observation ? identity(slot, reply.point) : null;
    }
    const observed = await provider.volumePoint(slot.cell, event, operation.controller.signal);
    return observed?.frame === slot.source.frame ? identity(slot, observed.position) : null;
  }

  async function correlate(slot, event) {
    const operation = begin();
    try {
      const point = await observe(slot, event, operation);
      if (!current(operation) || !matchesSlot(slot)) return;
      if (!point) throw new Error("Choose a point on a drawn single-path slide tile or acquired slice.");
      const fromSlide = point.kind === "pyramid";
      const registered = registration && find(registration.slide) && find(registration.volume)
        && (fromSlide ? point.id === registration.slide.id : point.id === registration.volume.id);
      if (registered) {
        const reply = await request({
          operation: "project", slide: registration.slide.id, volumeFrame: registration.volume.frame,
          registration: registration.file, fromSlide, point: point.position,
        }, operation.controller.signal);
        if (!current(operation)) return;
        const target = { ...(fromSlide ? registration.volume : registration.slide), position: reply.point };
        const destination = fromSlide ? selectVolume(target) : find(target);
        if (!destination) throw new Error("The registered counterpart's source is unavailable.");
        const level = provider.slide()?.observed()?.level;
        const mapped = fromSlide
          ? await provider.volumeLocate(destination.cell, target, operation.controller.signal)
          : level === undefined ? null
            : await locateSlide(destination, target, level, operation.controller.signal);
        if (!current(operation) || !matchesSlot(destination)) return;
        if (!mapped || (!fromSlide && provider.slide()?.observed()?.level !== level)) {
          throw new Error("The registered point is outside the available destination image.");
        }
        save(fromSlide ? point : target, fromSlide ? target : point, fromSlide, true);
      } else if (draft && draft.kind !== point.kind) {
        save(fromSlide ? point : draft, fromSlide ? draft : point, draft.kind === "pyramid", false);
      } else {
        draft = point;
        status.textContent = fromSlide ? "Choose its matching point on the volume." : "Choose its matching point on the slide.";
        place.textContent = "Cancel pair";
      }
    } catch (error) {
      if (current(operation)) status.textContent = error.message;
    }
  }

  function save(slide, volume, fromSlide, projected) {
    const samePoint = (a, b) => a.id === b.id && a.frame === b.frame
      && a.position.every((value, index) => value === b.position[index]);
    const existing = records.find(record => record.projected === projected
      && samePoint(record.slide, slide) && samePoint(record.volume, volume));
    if (existing) {
      select(existing);
      status.textContent = "This point pair is already saved.";
      return;
    }
    if (records.length >= POINT_LIMIT) throw new Error("Remove a saved point before adding another.");
    const record = { id: nextPoint++, slide, volume, fromSlide, projected };
    records.push(record);
    status.textContent = projected ? "Point mapped using the supplied registration." : "Manual point pair saved.";
    select(record);
  }

  function select(record) {
    endTask();
    draft = null;
    setArmed(false);
    clearMarkers();
    selected = record;
    slideLocator?.controller.abort();
    slideLocator = null;
    volumeLocator?.controller?.abort();
    volumeLocator = null;
    showSelected();
    if (record) {
      paint();
      void locateVolume(false);
    }
  }

  async function locateVolume(move) {
    const record = selected;
    const slot = selectVolume(record?.volume);
    if (!slot) return;
    if (volumeLocator?.slot !== slot || volumeLocator.record !== record) {
      if (volumeLocator) marker(volumeLocator.slot, null, false);
      volumeLocator?.controller?.abort();
      volumeLocator = { slot, locator: null, record };
    }
    const binding = volumeLocator;
    const draw = provider.volumeDraw(slot.cell);
    if (!draw) {
      if (move) status.textContent = "Wait for the acquired volume image, then show the counterpart.";
      return;
    }
    const operation = begin();
    binding.attemptedDraw = draw;
    const locator = await provider.volumeLocate(slot.cell, record.volume, operation.controller.signal);
    if (!current(operation) || selected !== record || volumeLocator !== binding || !matchesSlot(slot)) return;
    if (!locator) {
      if (move) status.textContent = "The counterpart is outside the acquired volume view.";
      return;
    }
    binding.controller?.abort();
    binding.locator = locator;
    if (move && provider.volumeReveal(slot.cell, locator)) {
      provider.focus(slot.cell);
      const distance = Math.abs(locator.distanceMm);
      if (distance >= 0.01) status.textContent = "Nearest acquired slice, " + distance.toFixed(2) + " mm from the point.";
    }
    paint();
  }

  async function refineVolume(pending, draw) {
    const { slot, record } = pending;
    pending.attemptedDraw = draw;
    pending.controller = new AbortController();
    try {
      const locator = await provider.volumeLocate(slot.cell, record.volume, pending.controller.signal);
      if (volumeLocator === pending && matchesSlot(slot) && locator) {
        pending.locator = locator;
      }
    } finally {
      pending.controller = null;
      if (volumeLocator === pending) paint();
    }
  }

  async function locateSlide(slot, point, level, signal) {
    return (await request({
      operation: "slide-pixel", slide: slot.source.id, level, point: point.position,
    }, signal)).pixel;
  }

  async function showOther() {
    const record = selected;
    if (!record) return;
    if (record.fromSlide) {
      await locateVolume(true);
      return;
    }
    const slot = find(record.slide);
    const slide = provider.slide();
    const level = slide?.observed()?.level;
    if (!slot || level === undefined) return;
    const operation = begin();
    try {
      const pixel = await locateSlide(slot, record.slide, level, operation.controller.signal);
      if (current(operation) && slide.observed()?.level === level && slide.reveal(pixel)) {
        provider.focus(slot.cell);
      }
    } catch {
      if (current(operation)) status.textContent = "The counterpart is outside the acquired slide plane.";
    }
  }

  function paint() {
    if (!scene || !selected) return;
    const record = selected;
    const slot = find(record.slide);
    const slide = provider.slide();
    const level = slide?.observed()?.level;
    const previous = slideLocator;
    if (slot && level !== undefined && (previous?.record !== record || previous?.slot !== slot || previous?.level !== level)) {
      previous?.controller.abort();
      const pending = { slot, record, level, controller: new AbortController() };
      slideLocator = pending;
      // A displayed level changes infrequently. Camera-only redraws reuse
      // this physical locator and update its client position.
      void locateSlide(slot, record.slide, level, pending.controller.signal).then(pixel => {
        if (slideLocator !== pending) return;
        pending.pixel = pixel;
        paint();
      }).catch(() => {});
    }
    if (slot) {
      const pixel = slideLocator?.level === level ? slideLocator?.pixel : null;
      marker(slot, pixel ? slide.pointClient(pixel) : null, record.projected && !record.fromSlide);
    }
    if (volumeLocator?.record === record && matchesSlot(volumeLocator.slot)) {
      const { slot: volumeSlot, locator } = volumeLocator;
      marker(volumeSlot, locator ? provider.volumeClient(volumeSlot.cell, locator) : null,
        record.projected && record.fromSlide);
      const draw = provider.volumeDraw(volumeSlot.cell);
      if (draw && !volumeLocator.controller && volumeLocator.attemptedDraw !== draw
        && (!locator || !provider.volumeBound(volumeSlot.cell, locator)
          || (locator.status === "moved" && provider.volumeReached(volumeSlot.cell, locator)))) {
        void refineVolume(volumeLocator, draw);
      }
    }
  }

  function sync(next) {
    if (scene === next) return;
    endTask();
    clearMarkers();
    scene = next;
    panel.hidden = !scene;
    const available = slideSlot()?.source.frame && scene?.placements.some(({ source }) =>
      source.kind === "volume" && source.frame);
    place.disabled = !available;
    file.disabled = !available;
    if (!available) {
      registration = null;
      records = [];
      selected = null;
      nextPoint = 1;
      status.textContent = scene ? "Point correlation requires a frame of reference for both sources." : "";
    } else {
      records = records.filter(record => find(record.slide) && find(record.volume));
      if (registration && !(find(registration.slide) && find(registration.volume))) registration = null;
      if (!records.includes(selected)) selected = null;
      status.textContent = "";
    }
    select(selected);
  }

  async function importRegistration() {
    const chosen = file.files?.[0];
    file.value = "";
    if (!chosen || !scene) return;
    const operation = begin();
    try {
      if (chosen.size > FILE_LIMIT) throw new Error("Choose a registration JSON file under 2 KB.");
      const supplied = JSON.parse(await chosen.text());
      if (!current(operation)) return;
      const slide = slideSlot();
      const volume = scene.placements.find(({ source }) => source.kind === "volume"
        && source.frame === supplied?.volumeFrame);
      if (!slide || !volume) throw new Error("The registration must match the open slide and volume frames.");
      await request({
        operation: "validate", slide: slide.source.id, volumeFrame: volume.source.frame, registration: supplied,
      }, operation.controller.signal);
      if (!current(operation)) return;
      const old = registration;
      if (old?.slide.id === slide.source.id && old.volume.id === volume.source.id
        && JSON.stringify(old.file.slideMmToPatientLpsMm) === JSON.stringify(supplied.slideMmToPatientLpsMm)) {
        status.textContent = "This registration is already loaded.";
        return;
      }
      registration = { slide: identity(slide, null), volume: identity(volume, null), file: supplied };
      retireRegistered(old);
      status.textContent = "Registration loaded for the matching frames.";
    } catch (error) {
      if (current(operation)) status.textContent = error instanceof SyntaxError
        ? "The registration file must contain valid JSON." : error.message;
    }
  }

  function retireRegistered(previous) {
    records = records.filter(record => !record.projected || !previous ||
      record.slide.id !== previous.slide.id || record.volume.id !== previous.volume.id);
    select(records.includes(selected) ? selected : null);
  }

  place.addEventListener("click", () => {
    endTask();
    draft = null;
    setArmed(!armed);
    status.textContent = armed ? "Choose a point on the slide or an acquired volume slice." : "";
  });
  file.addEventListener("change", () => { void importRegistration(); });
  clear.addEventListener("click", () => {
    endTask();
    draft = null;
    const old = registration;
    registration = null;
    retireRegistered(old);
    status.textContent = "Choose two points to create a manual pair.";
  });
  reveal.addEventListener("click", () => { void showOther(); });
  remove.addEventListener("click", () => {
    records = records.filter(record => record !== selected);
    select(null);
    status.textContent = "Point removed.";
  });
  document.addEventListener("pointerdown", event => {
    if (!armed || event.button !== 0 || !wrap.contains(event.target)) return;
    const cell = event.target.closest(".cell");
    const slot = scene?.placements.find(item => item.cell === Number(cell?.dataset.cell));
    if (!slot || !slot.source.frame || (slot.source.kind === "pyramid"
      ? !event.target.closest("#slide-canvas") : !event.target.closest(".mpr-plane"))) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    void correlate(slot, event);
  }, true);

  return { sync, paint };
}
