/* global AbortController, Blob, document, fetch */
// Source slots are fixed by the administrator. Each pending action captures
// both its archive and the visible image or slide that can consume it.
export function mountStudySources(panel, archives, { context, providerFor, marksFor, paint }) {
  const picker = panel.querySelector("select");
  const browse = panel.querySelector("[data-study-browse]");
  const clear = panel.querySelector("[data-study-clear]");
  const list = panel.querySelector("ol");
  const status = panel.querySelector("output");
  const values = panel.querySelector("ul");
  const applied = new WeakMap();
  let current = null;
  let operation = null;

  const label = { annotations: "Annotations archive", ai: "AI archive" };
  function sync() {
    const target = context();
    if (target?.key !== current?.key || target?.study !== current?.study) {
      cancel();
      current = target;
      list.replaceChildren();
      status.textContent = "";
    }
    const previous = picker.value;
    const allowed = Object.keys(archives).filter(role => role !== "ai" || !target?.nonce);
    if (allowed.join(",") !== [...picker.options].map(option => option.value).join(",")) {
      picker.replaceChildren(...allowed.map(role => {
        const option = document.createElement("option");
        option.value = role;
        option.textContent = label[role];
        return option;
      }));
      if (allowed.includes(previous)) picker.value = previous;
    }
    browse.disabled = !target || !picker.value;
    const result = target && applied.get(target.key);
    clear.disabled = !result?.size;
    const report = result?.get("annotations");
    const measurements = report?.measurements || [];
    const existing = [...values.children].map(item => item.textContent);
    if (measurements.length !== existing.length || measurements.some((value, index) => value !== existing[index])) {
      values.replaceChildren(...measurements.map(value => {
        const row = document.createElement("li");
        row.textContent = value;
        return row;
      }));
    }
    return target;
  }

  function cancel() {
    operation?.controller.abort();
    operation = null;
  }

  function rows(items, name, select) {
    list.replaceChildren(...items.map(item => {
      const li = document.createElement("li");
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = name(item);
      button.addEventListener("click", () => select(item));
      li.append(button);
      return li;
    }));
  }

  async function action(work) {
    const target = sync();
    const role = picker.value;
    if (!target || !archives[role]) return;
    cancel();
    const controller = new AbortController();
    const job = { controller, target, role };
    operation = job;
    const live = () => operation === job && !controller.signal.aborted
      && picker.value === role && context()?.key === target.key;
    status.textContent = "Contacting " + label[role].toLowerCase() + ".";
    try {
      const provider = await providerFor(archives[role]);
      try {
        controller.signal.addEventListener("abort", () => provider.cancelPending(), { once: true });
        if (live()) await work({ target, role, provider, live, signal: controller.signal });
      } finally {
        provider.dispose();
      }
    } catch {
      if (live()) status.textContent = "The archive or result was unavailable. Try again or choose another result.";
    } finally {
      if (operation === job) operation = null;
    }
  }

  function browseSeries() {
    return action(async ({ target, provider, live, signal }) => {
      const response = await provider.searchSeries(target.study, { signal, limit: 50 });
      if (!live()) return;
      rows(response.rows, row => row.seriesUid, row => browseInstances(row.seriesUid));
      status.textContent = response.rows.length ? "Choose a result series." : "No result series for this study.";
    });
  }

  function browseInstances(seriesUid) {
    return action(async ({ target, provider, live, signal }) => {
      const result = await provider.searchInstances(target.study, seriesUid, { signal, limit: 100 });
      if (!live()) return;
      rows(result.rows, row => row.instanceUid, row => apply(seriesUid, row.instanceUid));
      status.textContent = result.rows.length ? "Choose a result to display." : "No results in this series.";
    });
  }

  function apply(seriesUid, instanceUid) {
    return action(async ({ target, role, provider, live, signal }) => {
      const kind = target.nonce ? "ann" : role === "ai" ? "seg" : "sr";
      const previous = applied.get(target.key);
      const selected = previous?.get(role);
      if (selected?.seriesUid === seriesUid && selected?.instanceUid === instanceUid) {
        status.textContent = "The selected result is already displayed.";
        return;
      }
      const identity = { studyUid: target.study, seriesUid, instanceUid };
      const staged = await provider.fetchSelectedInstance(identity);
      const encoded = provider.takeStagedInstance(staged);
      if (!live()) return;
      if (!encoded) throw new Error("Result ownership expired");
      const header = { boundary: staged.representation.boundary, image: null };
      const parts = [];
      if (target.image) {
        const image = target.image;
        header.image = { boundary: image.boundary, length: image.body.byteLength,
          series: image.identity.seriesUid, instance: image.identity.instanceUid };
        parts.push(image.body);
      }
      const url = "/study-result/" + [kind, target.study, seriesUid, instanceUid, target.nonce].filter(Boolean).join("/");
      const response = await fetch(url, {
        method: "POST", signal, cache: "no-store",
        body: new Blob([JSON.stringify(header) + "\n", ...parts, encoded.body]),
      });
      if (!response.ok) throw new Error("Result refused");
      const result = await response.json();
      if (kind === "sr") {
        const marks = await marksFor();
        Object.assign(result, reportShapes(result, marks, target));
      }
      if (!live()) return;
      const next = previous || new Map();
      next.set(role, { ...result, seriesUid, instanceUid });
      applied.set(target.key, next);
      paint(target, next);
      sync();
      status.textContent = kind === "ann" ? "Showing slide annotations."
        : kind === "sr" ? "Showing measurement annotations."
          : result.edges.length ? "Showing AI outlines." : "The AI result has no marked pixels on this image.";
    });
  }

  picker.addEventListener("change", () => {
    cancel();
    list.replaceChildren();
    status.textContent = "";
  });
  browse.addEventListener("click", browseSeries);
  clear.addEventListener("click", () => {
    const target = sync();
    if (!target) return;
    cancel();
    applied.delete(target.key);
    paint(target, null);
    sync();
    status.textContent = "Study results cleared.";
  });
  panel.hidden = false;
  sync();
  return { sync };
}

function reportShapes(result, marks, { image, columns, rows }) {
  const shapes = [];
  const measurements = [];
  for (const group of result.report.groups) {
    const { mark, reference } = marks.groupToMark(group);
    if (!mark || reference.sopInstance !== image.identity.instanceUid
      || (reference.frame !== undefined && reference.frame !== 1)) continue;
    const points = mark.points.map(({ x, y }) => [x, y]);
    if (!points.every(([x, y]) => x >= 0 && y >= 0 && x <= columns && y <= rows)) continue;
    if (mark.type === "bidirectional" || mark.type === "cobb") {
      // The server checks every image reference in the same measurement group.
      shapes.push({ kind: "polyline", points: points.slice(0, 2) },
        { kind: "polyline", points: points.slice(2) });
    } else if (mark.type === "probe" || mark.type === "text") shapes.push({ kind: "point", points });
    else if (mark.type === "rect") {
      const [[x, y], [right, bottom]] = points;
      shapes.push({ kind: "polygon", points: [[x, y], [right, y], [right, bottom], [x, bottom]] });
    } else if (mark.type === "circle") {
      const [[x, y], [right, bottom]] = points;
      const radius = Math.hypot(right - x, bottom - y);
      shapes.push({ kind: "ellipse", points: [[x - radius, y - radius], [x + radius, y + radius]] });
    } else if (mark.type === "ellipse") {
      // The existing reader's ellipse geometry is a bounding box.
      shapes.push({ kind: "ellipse", points });
    } else {
      shapes.push({ kind: mark.type === "contour" ? "polygon" : "polyline", points });
    }
    for (const item of group.children) {
      if (item.valueType === "NUM" && Number.isFinite(item.number)) {
        measurements.push([item.concept.meaning, item.number, item.unitMeaning || item.unit].filter(value => value !== undefined).join(" "));
      }
    }
  }
  if (!shapes.length) throw new Error("The SR has no supported measurements on this image");
  return { shapes, measurements };
}

const SVG = "http://www.w3.org/2000/svg";

export function overlayLayer(parent, results) {
  parent.querySelector(".study-overlay")?.remove();
  if (!results?.size) return null;
  const layer = document.createElementNS(SVG, "svg");
  layer.setAttribute("class", "study-overlay");
  layer.setAttribute("aria-hidden", "true");
  const scene = document.createElementNS(SVG, "g");
  for (const [role, result] of results) {
    const path = document.createElementNS(SVG, "path");
    path.setAttribute("class", role === "ai" ? "study-ai-outline" : "study-annotation");
    path.setAttribute("vector-effect", "non-scaling-stroke");
    const edges = result.edges?.map(([x, y, right, bottom]) => "M" + x + " " + y + "L" + right + " " + bottom);
    path.setAttribute("d", (edges || result.shapes.map(shapePath)).join(" "));
    scene.append(path);
  }
  layer.append(scene);
  parent.append(layer);
  return {
    show(matrix, width, height) {
      layer.style.height = height + "px";
      layer.setAttribute("viewBox", "0 0 " + width + " " + height);
      scene.setAttribute("transform", "matrix(" + matrix.join(" ") + ")");
      layer.removeAttribute("hidden");
    },
    hide() { layer.setAttribute("hidden", ""); },
    remove() { layer.remove(); },
  };
}

function shapePath({ kind, points }) {
  const [[x, y]] = points;
  if (kind === "point") return "M" + (x - 0.5) + " " + y + "h1M" + x + " " + (y - 0.5) + "v1";
  if (kind === "ellipse") {
    const [, [right, bottom]] = points;
    const rx = Math.abs(right - x) / 2;
    const ry = Math.abs(bottom - y) / 2;
    const cy = (y + bottom) / 2;
    return "M" + Math.min(x, right) + " " + cy + "a" + rx + " " + ry + " 0 1 0 " + (2 * rx)
      + " 0a" + rx + " " + ry + " 0 1 0 " + (-2 * rx) + " 0";
  }
  return "M" + points.map(point => point.join(" ")).join("L") + (kind === "polygon" ? "Z" : "");
}

export function fittedOverlayMatrix(camera, width, height, columns, rows, aspect) {
  const [column, row] = aspect;
  const cos = Math.cos(camera.fitRotation);
  const sin = Math.sin(camera.fitRotation);
  const fittingWidth = columns * column * Math.abs(cos) + rows * row * Math.abs(sin);
  const fittingHeight = columns * column * Math.abs(sin) + rows * row * Math.abs(cos);
  const scale = Math.min(width / fittingWidth, height / fittingHeight) * camera.zoom;
  const x = scale * column * (camera.flipH ? -1 : 1);
  const y = scale * row * (camera.flipV ? -1 : 1);
  const a = x * Math.cos(camera.rotation), b = x * Math.sin(camera.rotation);
  const c = -y * Math.sin(camera.rotation), d = y * Math.cos(camera.rotation);
  return [a, b, c, d,
    width / 2 + camera.panX - a * columns / 2 - c * rows / 2,
    height / 2 + camera.panY - b * columns / 2 - d * rows / 2];
}
