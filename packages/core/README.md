# @ocelli/core

JavaScript APIs for Ocelli, a browser library for DICOM medical images.
The package supplies viewport and session commands, DICOMweb transport,
and DICOM document helpers.

Coming from cornerstone-core 2.x? See the
[migration guide](https://github.com/tensorbee/ocelli/blob/main/docs/guides/legacy-cornerstone.md).

## Install

Use matching versions of `@ocelli/core` and `@ocelli/wasm`. To build local
tarballs before the registry release, run these commands from the
[Ocelli repository](https://github.com/tensorbee/ocelli) with Node.js 24 or newer,
npm, the pinned Rust toolchain and `wasm-pack` installed:

```sh
npm ci
npm run build --workspace @ocelli/core
bin/ocelli.sh wasm
bin/ocelli.sh wasm-decode
npm pack --workspace @ocelli/core --workspace @ocelli/wasm
```

In your Vite app directory, install the two tarballs printed by `npm pack`.

```sh
npm install /path/to/ocelli-core-*.tgz /path/to/ocelli-wasm-*.tgz
```

When the packages are available from your registry, install them there
with `npm install @ocelli/core @ocelli/wasm`.

## Load the imaging core

This example uses a browser that supports module workers and WebAssembly.
Add these files at the root of a Vite app.

**index.html**

<!-- example: index.html -->
```html
<!doctype html>
<meta charset="utf-8">
<output id="status">Loading Ocelli…</output>
<script type="module" src="/main.js"></script>
```

**main.js**

<!-- example: main.js -->
```js
const status = document.querySelector("#status");
const worker = new Worker(new URL("./ocelli-worker.js", import.meta.url), {
  type: "module",
});

worker.addEventListener("message", ({ data }) => {
  status.textContent = data.ready
    ? `Ocelli ${data.version} ready`
    : `${data.code} (ready: ${data.ready}). Serve the Vite output over HTTP and check the .wasm request.`;
  worker.terminate();
}, { once: true });

worker.addEventListener("error", () => {
  status.textContent = "The Ocelli worker did not load. Check the worker script URL.";
  worker.terminate();
}, { once: true });
```

**ocelli-worker.js**

<!-- example: ocelli-worker.js -->
```js
import { VERSION, coreAvailable, loadCore } from "@ocelli/core";
import init, { install_panic_hook, ocelli_version } from "@ocelli/wasm";

async function start() {
  try {
    await loadCore(async () => {
      await init();
      install_panic_hook();
      if (ocelli_version() !== VERSION) {
        throw new Error("Install matching @ocelli/core and @ocelli/wasm versions.");
      }
    });
    self.postMessage({ ready: coreAvailable(), version: ocelli_version() });
  } catch (error) {
    self.postMessage({ ready: coreAvailable(), code: error.code ?? "CoreLoadFailed" });
  }
}

void start();
```

Run the app through Vite over HTTP. When initialization succeeds, the page
shows `Ocelli 0.1.0 ready` for version 0.1.0. When deploying a production build,
serve the complete Vite output and return `application/wasm` for its
`.wasm` asset.

If your site sends a Content Security Policy, apply it to the worker response
as well as the page. Allow WebAssembly compilation and the worker and asset
requests. For a same-origin app:

<!-- ocelli:csp -->
```text
Content-Security-Policy: default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; connect-src 'self'
```

For a DICOMweb service on another origin, include that origin in
`connect-src`. Configure the service to allow browser requests from your app.

<!-- ocelli:csp -->
```text
Content-Security-Policy: default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; connect-src 'self' https://pacs.example
```

## Stack decode pool

`@ocelli/core` ships a stack decode worker, `dist/stack-decode.worker.js`,
so a page does not write its own. Serve both `@ocelli/wasm` modules from
your own origin and name them when you open the page's one decode pool:

- `modules.render` is the URL of `@ocelli/wasm`'s `dist/ocelli_wasm.js`.
- `modules.decode` is the URL of `@ocelli/wasm`'s `dist/decode/ocelli_wasm.js`.

Both URLs must come from the `@ocelli/wasm` version this `@ocelli/core`
depends on. A module from another version is unsupported. No version is
checked, only the exports a worker calls: an older decode module lacks
`sample_bytes_u16` and refuses every frame, and an older render module lacks
`commit_cached_frame_u16` and refuses the u16 frames. A `decodeWorker` or
`renderWorker` factory you supply must likewise come from the same
`@ocelli/core` build.

`openStackDecodePool(owner, { modules })` holds between 1 and 4 decode
workers, by default as many as `navigator.hardwareConcurrency` reports, up
to 4. With no `decodeWorker` factory and no `decodeWorkers` count, it starts
the first worker at open and each other one on its first fetch, so a worker
that fails to start answers that fetch `aborted` and the next fetch tries
again. Every option is checked before a worker starts, and an unknown option
throws. One owner holds one pool. `close()` stops the decode workers.

`defaultWindow` chooses the window for a frame that stores no window
values: `"auto"` (the default) or `"range"`, the frame's lowest to highest
value. A frame's own window values win over either. `ptWindow:
INCUMBENT_PET_WINDOW` turns on the PET window for a frame whose Modality is
PT: 0 to the 99.5th percentile of its positive values, which wins over the
frame's own window values. A frame with a VOI LUT keeps it, and a frame
with fewer than 10 sampled positive values falls back to the windows above. It is
off by default. `fetch: { credentials,
headers, cache }` sets how the decode workers request files. By default
they send cookies to the same origin only and use the browser's normal
HTTP cache. Your Content Security Policy's `worker-src` must allow the
worker script.

## Stack view

`createStackView(element, { pool })` draws a stack of Part 10 files into an
element you own. It adds one `<canvas>` that fills the element and starts
one render worker for the view. Views opened with the same pool share its
decode workers.

```js
import { createStackView, openStackDecodePool } from "@ocelli/core";

const pool = openStackDecodePool(window, { modules });
const view = createStackView(document.getElementById("viewer"), { pool });
view.setStack(urls.map((url) => ({ url, frame: 0 })));
view.setDisplay({ window: null, invert: false, zoom: 1, pan: { x: 0, y: 0 } });
const result = await view.show(0);
view.prefetch([1, 2, 3, 4]);
```

`show(index)` resolves `shown`, `superseded` when a newer call replaced it,
or `refused` with a code. `prefetch` keeps frames ready without drawing
them. A frame larger than the view's `frameBudgetBytes` is not kept, and a
budget of 0 turns prefetch off. `setDisplay` takes the window, invert, zoom and pan you want, and the
view copies it, so you can keep and change your own object. A `null`
window uses each frame's own window. A frame with its own VOI LUT keeps it,
and a window you set on that frame raises an `error` event on the element
whose `detail.code` is `voi-lut-active`. Call `useFileVoiLut(false)` to use your
window instead. `imageToCanvas` and `canvasToImage` convert points.
`clear()` blanks the canvas and releases the view's frames, and
`destroy()` removes the canvas at once.

To smooth monochrome PET, pass `petInterpolation: "linear"` to
`createStackView`. It uses linear sampling and caps the raster's device
pixel ratio at 1 for those frames. Omit the option for nearest sampling.
CT, MR, and colour frames follow their usual rendering paths. Display
and overlay coordinates stay in CSS pixels.

### Draw your own overlay

`pixelMap()` returns where the drawn image sits, as an affine from image
pixels to the element's CSS pixels, and `onView` calls you whenever that
changes. `imageToElement` and `elementToImage` convert points with one
map, so your shapes, pointer handling and hit tests stay in your code.
Image `(0, 0)` is the top-left corner of the first pixel, so the centre of
pixel `(i, j)` is `(i + 0.5, j + 0.5)`.

```js
import { imageToElement } from "@ocelli/core";

const rect = document.querySelector("#overlay rect");
view.onView((map) => {
  if (map === null) return rect.setAttribute("visibility", "hidden");
  const from = imageToElement(map, 0, 0);
  const to = imageToElement(map, map.columns, map.rows);
  rect.setAttribute("visibility", "visible");
  rect.setAttribute("x", String(from.x));
  rect.setAttribute("y", String(from.y));
  rect.setAttribute("width", String(to.x - from.x));
  rect.setAttribute("height", String(to.y - from.y));
});
```

Place the overlay over the element with `pointer-events: none`. The view
adds no pointer, wheel or key listener of its own. A map changes only when
the drawn image changes, and it reaches you as soon as the view learns of
it. During a fast pan the overlay can trail the drawn image by a few
frames, and it settles once the pan stops. The map is
null before the first frame and after `clear()`.

Every frame draws on the CPU. A browser without `OffscreenCanvas` draws
nothing, and every `show` resolves `refused` with `no-offscreen-canvas`. If
the render worker cannot start, for example because the page's policy
refuses it or the pool is closed, the view removes its canvas, `drawing`
reads `"unavailable"`, and every `show` resolves `refused` with
`render-worker-unavailable`.

## Search DICOMweb studies

Pass your DICOMweb root and WADO-URI endpoint to this example. It requests
up to 20 studies and limits the response body to 1 MiB. The result is the
number of rows in the returned page.

**qido.js**

<!-- example: qido.js -->
```js
import { DicomwebClient } from "@ocelli/core";

export async function searchStudies(studiesServiceUrl, wadoUriUrl) {
  let count = 0;
  const client = new DicomwebClient({
    studiesServiceUrl,
    wadoUriUrl,
    fetch: (url, options) => fetch(url, options),
    maxResponseBytes: 1024 * 1024,
    receive(bytes, kind) {
      if (kind.type !== "qido-json") {
        throw new Error("Expected a DICOM JSON study response.");
      }
      const studies = JSON.parse(new TextDecoder().decode(bytes));
      if (!Array.isArray(studies)) {
        throw new Error("Expected an array of studies.");
      }
      count = studies.length;
    },
  });

  await client.searchStudies({ limit: 20 });
  return count;
}
```

Call `searchStudies(studiesServiceUrl, wadoUriUrl)` with both absolute URLs.
Use the DICOMweb root without a trailing `studies` segment.
A same-origin test service that returns two studies gives `2`.

## Licence

MIT or Apache-2.0, at your option.
