# @ocelli/core

JavaScript APIs for Ocelli, a browser library for DICOM medical images.
The package supplies viewport and session commands, DICOMweb transport,
and DICOM document helpers.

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
