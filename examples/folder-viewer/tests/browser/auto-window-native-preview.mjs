/* global File, Response */

// The viewport keeps the actual bytes returned by requestGrey. A preview
// lease can change after that request without changing the painted file.
export function observeAcceptedAutoPreview() {
  const nativeFetch = window.fetch;
  const nativeArrayBuffer = Response.prototype.arrayBuffer;
  const routes = new WeakMap();
  const buffers = new WeakMap();
  const leases = new WeakMap();

  window.fetch = async function (input, init) {
    const response = await nativeFetch.apply(this, arguments);
    const url = new URL(typeof input === "string" || input instanceof URL ? input : input.url, window.location.href);
    if (url.origin !== window.location.origin || url.search || init?.method !== "POST") return response;
    if (url.pathname === "/file" && init.body instanceof File && response.ok &&
        response.headers.get("X-Ocelli-Held") !== "0") {
      const lease = response.headers.get("X-Ocelli-File");
      if (lease) {
        const known = leases.get(init.body) ?? new Set();
        known.add(lease);
        leases.set(init.body, known);
      }
    }
    if (url.pathname === "/preview" && response.ok) {
      const headers = new Headers(init.headers);
      routes.set(response, {
        lease: headers.get("X-Ocelli-File"),
        frame: headers.get("X-Ocelli-Frame"),
        bodyFile: init.body instanceof File ? init.body : null,
        status: response.status,
        headers: response.headers,
        explicitWindow: ["center", "width", "function", "index", "preset"].some(
          field => headers.has("X-Ocelli-Window-" + field)) || headers.has("X-Ocelli-Series-Window"),
      });
    }
    return response;
  };
  Response.prototype.arrayBuffer = async function (...args) {
    const buffer = await nativeArrayBuffer.apply(this, args);
    const route = routes.get(this);
    if (route) buffers.set(buffer, route);
    return buffer;
  };
  window.__autoAcceptedPreview = (image, grey, size) => {
    const route = buffers.get(grey?.bytes?.buffer);
    if (!route) return null;
    const { headers, lease, bodyFile } = route;
    const heldOwner = Boolean(lease && leases.get(image.file)?.has(lease));
    const bodyOwner = bodyFile === image.file;
    const source = lease && bodyFile === null && heldOwner ? "held" : lease === null && bodyOwner ? "body" : null;
    if (!source) return null;
    const centre = size / 2;
    const positions = [centre * size + centre, centre * size + centre + 3];
    return {
      path: "POST /preview", status: route.status, file: lease, frame: route.frame, source,
      owner: image.file.name, currentPixels: true, explicitWindow: route.explicitWindow,
      mime: headers.get("Content-Type"), extent: ["Width", "Height", "Channels"].map(field => Number(headers.get("X-Ocelli-" + field))),
      length: grey.bytes.length, responseFrame: headers.get("X-Ocelli-Frame"),
      window: [headers.get("X-Ocelli-Window-Width"), headers.get("X-Ocelli-Window-Center")],
      auto: headers.get("X-Ocelli-Auto-Window"), fn: headers.get("X-Ocelli-Window-Function"),
      pixels: positions.map(at => grey.bytes[at]),
    };
  };
}
