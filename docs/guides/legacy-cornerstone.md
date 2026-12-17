# Migrating from cornerstone-core 2.6.1

This guide is for an application that draws DICOM stacks with
cornerstone-core 2.6.1 and cornerstoneWADOImageLoader 4.1.5, loaded as
vendored scripts, and that wants to draw them with Ocelli instead. It was
written against one such application, the dicom-tools operator workspace
(`frontend/` on branch `feature/operator-workspace`, HEAD `a885d19a`), and
every legacy name below was read from that application's source. Paths of
the form `viewer/cornerstone.ts:121` are under its `frontend/src`.

Ocelli is not a drop-in replacement. It keeps the same integration seam, a
plain DOM element that the library enables and dispatches events on, so a
page can move one viewport at a time. The API is new, and several things
that look like renames change a unit, a default or where the pixels live.
Those are the places a port goes quietly wrong, so they have their own
section, "Behaviour that differs".

The reference for a port is cornerstone-core 2.6.1's own output. Every
difference below is stated against what cornerstone-core and the legacy
loader draw for the same file, with the number measured and its source, so
a port can compare its pixels against the application it replaces and
know which differences to expect.

For cornerstone3D 5.8.2 event names, see `docs/lld/migration.md` instead.

## How this guide stays true

`docs/guides/legacy-cornerstone-names.json` lists the names the
application relies on: its calls, globals and schemes, image fields and
viewport fields, each with its `kind`. `python3 scripts/guide_census.py` refuses a listed name
with no row in the call map below, a name with two rows, and a row that
neither names a replacement nor says "nothing" with a reason. It also
refuses an Ocelli name the built `@ocelli/core` or `@ocelli/react`
declarations do not have. The checked names column holds only code spans
of the form `Name` or `Name.member`, separated by commas, and each must
be an export or a member of one. Any other form there is refused. In the Ocelli cell it is every identifier path in a code
span, each segment followed through the declared types, and every
object-literal key, which must be a field of a type the checked names
cite. A quoted dotted name is an event name and must be in
`OCELLI_EVENTS`. Any other quoted string must be compared with `===` or
`!==`, or be given as the value of a key, of a member whose type is a
union of string literals, and must be one of them. `==` and `!=` are
refused, and so is bracket access. A span it cannot resolve is refused,
apart from a short list that names no API, such as `npm install` or `f32`, the bare legacy
fields `scale` and `translation` in rows V1 and V2, and a call
argument that is exactly one of the parameter names `owner`, `host`,
`index`, `indices`, `entries`, `wasm`, `key`, `listener`, `view` or
`display`, neither dotted nor called. It also refuses a guide that
still carries a `pending` placeholder, unless the run allows them. With
`--target PATH` it reads the application's non-test source again, read
only, and refuses a member reached through a value typed by one of the
wrapper's five types (`Cornerstone`, `WadoLoader`, `CsImage`, `CsViewport`
and the globals record) that the list lacks, a listed name the source has
dropped, and an image loader scheme the list lacks. It does not see an
access through `any`, such as `(window as any).cornerstone.x`, or a new
global outside those types, so a port reviews those by hand. Run it at the
start of a port, because the application keeps changing.

The census reads the call map and nothing else. The code blocks and the
prose elsewhere in this guide, such as the pool example below, `toAppMap`,
`INCUMBENT_PET_WINDOW`'s values and the `voi-lut-active` event, were
checked by hand against the declarations when the guide was written, and
a rename that reaches only them is not refused. Check them against
`packages/core/dist/index.d.ts` when you copy one.

## Loading the library

The application injects three scripts from `/vendor/` (`VENDOR_SCRIPTS`,
`viewer/cornerstone.ts:12-16`) and reads three globals. With Ocelli:

1. Install the three packages, `@ocelli/core`, `@ocelli/react` and
   `@ocelli/wasm`, from their tarballs.
2. Copy `@ocelli/wasm`'s `dist` to a same-origin path the server already
   serves, for example `/vendor/ocelli-wasm/`, and name the two glue files when
   you open the page's one decode pool:

```ts
import { INCUMBENT_PET_WINDOW, openStackDecodePool } from "@ocelli/core";

const pool = openStackDecodePool(window, {
  modules: {
    render: "/vendor/ocelli-wasm/ocelli_wasm.js",
    decode: "/vendor/ocelli-wasm/decode/ocelli_wasm.js",
  },
  defaultWindow: "range",
  ptWindow: INCUMBENT_PET_WINDOW,
  fetch: { cache: "no-store" },
});
```

`defaultWindow: "range"` and `ptWindow` reproduce the application's first
paint, see "Behaviour that differs". `fetch: { cache: "no-store" }` takes
the place of the application's cache token, see C12. Every option is checked before a
worker starts, and an unknown key throws.

3. The page needs the policy in `docs/lld/typescript-packaging.md`, "The
   Content Security Policy an embedder needs", on every response including
   the worker scripts. The application's own header
   (`src/dicom_tools/viewer/app.py:332-345` in the dicom-tools repository)
   already allows `script-src 'self' 'wasm-unsafe-eval'`, `worker-src
   'self'` and `connect-src 'self'`, which is everything Ocelli needs.

F-304's template, `packages/core/browser/stack-consumer/`, is an app
outside the workspace with the application's toolchain pinned, Vite
8.4.0, `@vitejs/plugin-react` 6.3.0, React 18.3.1 and TypeScript 7.0.2.
It builds at `base: '/app/'`, as the application is served, and
`node_modules/@ocelli/wasm/dist` is copied to `/vendor/ocelli-wasm/`
beside it. Vite bundles both packaged workers from the installed
`@ocelli/core` with no configuration, and `vite dev` draws the same
bytes as the build with no `optimizeDeps.exclude`
(`docs/lld/typescript-packaging.md`, "The browser consumer proof"). Its
runner checks that the app and both workers under `/app/`, and both glue
files and both modules under `/vendor/ocelli-wasm/`, are each answered
200 (F-304's AC4), and that the
dev server draws both views byte-identical to the build (AC6). The dev
server runs without the strict policy, because Vite's inline React
refresh preamble needs `'unsafe-inline'`, so the policy belongs on the
production server.

## The call map

One row per listed name. "Checked names" are the exports, or `Type.member`
pairs of exported types, that `guide_census.py` closes against the built
declarations. A `view` is a `StackView`, a `pool` is a `StackDecodePool`,
a `display` is a `StackDisplay`, a `map` is a `StackPixelMap` and `facts`
is a `FrameFacts`.

<!-- call-map:start -->

| ID | Legacy name, where | Ocelli | Checked names |
|----|--------------------|--------|---------------|
| C1 | `VENDOR_SCRIPTS` and the globals `window.cornerstone`, `window.cornerstoneWADOImageLoader`, `window.dicomParser`, `viewer/cornerstone.ts:12-16`, `:93-133` | `npm install` of the three tarballs, `@ocelli/wasm/dist` served from a same-origin `vendor/` path, and `openStackDecodePool(owner, { modules: { render, decode } })` naming the two glue files. No global | `openStackDecodePool`, `StackWorkerOptions.modules`, `StackModuleUrls.render`, `StackModuleUrls.decode` |
| C2 | `cornerstoneWADOImageLoader.external.cornerstone = cs`, `viewer/cornerstone.ts:118` | nothing, there is no wiring step between a loader and a renderer | nothing |
| C3 | `cornerstoneWADOImageLoader.external.dicomParser`, `viewer/cornerstone.ts:119` | nothing, the parser is inside the decode worker | nothing |
| C4 | `cornerstoneWADOImageLoader.configure({ decodeConfig: { convertFloatPixelDataToInt: false } })`, `viewer/cornerstone.ts:120` | nothing, decoded samples are already `f32` after the rescale. Float Pixel Data (7FE0,0008) and Double Float Pixel Data (7FE0,0009) are not decoded | nothing |
| C5 | `cornerstone.imageCache.setMaximumSizeBytes(512 MiB)`, `viewer/cornerstone.ts:10`, `:121` | `frameBudgetBytes` per view, 256 MiB for this port, frames held as `f32`. The default is 128 MiB. Low level: `setFrameBudget` | `StackViewOptions.frameBudgetBytes`, `setFrameBudget` |
| C6 | `cornerstoneWADOImageLoader.webWorkerManager.initialize({ maxWebWorkers: max(1, min(hardwareConcurrency or 2, 4)), ... })`, `viewer/cornerstone.ts:122-126` | `openStackDecodePool(owner, { modules, decodeWorkers })`, one pool per page shared by every view, each view with its own render worker. Default `min(hardwareConcurrency or 1, 4)`. Low level: `openDecodePool` | `openStackDecodePool`, `StackWorkerOptions.decodeWorkers`, `openDecodePool` |
| C7 | `cornerstone.imageCache.purgeCache()`, `viewer/cornerstone.ts:146` | `view.release()` on each view the page holds, then `view.setStack(entries)` for the new study. On a session clear, see "Purge, late loads and session clear" | `StackView.release`, `StackView.setStack`, `StackView.clear` |
| C8 | `cornerstoneWADOImageLoader.wadouri.dataSetCacheManager.purge()`, `viewer/cornerstone.ts:151` | `pool.releaseBodies()`. There is no raw-file cache, only one staged body per decode worker, and this drops every one and aborts every fetch in flight | `StackDecodePool.releaseBodies` |
| C9 | `cornerstone.imageCache.removeImageLoadObject(imageId)`, `viewer/cornerstone.ts:167` | `view.releaseFrame(index)`, which also releases every index whose entry is the same frame of the same URL. Low level: `releaseFrame(wasm, key)` | `StackView.releaseFrame`, `releaseFrame` |
| C10 | `cornerstoneWADOImageLoader.wadouri.dataSetCacheManager.unload(uri)`, `viewer/cornerstone.ts:172` | nothing per file, because a decode worker holds one staged body, replaced by its next fetch and dropped by C8's `pool.releaseBodies()` | nothing |
| C11 | `cornerstone.loadAndCacheImage(imageId)`, `viewer/cornerstone.ts:185`, called for show at `viewer/StackViewport.tsx:228` and `viewer/DicomViewport.tsx:80`, and for cine prefetch at `viewer/StackViewport.tsx:367` | show: `view.setStack(entries)` once, then `view.show(index)`, which resolves a `ShowResult` and no image object. A result whose status is superseded counts as neither shown nor failed, so the port must not mark the slice failed on it. Prefetch: `view.prefetch(indices)`, which fetches, decodes and keeps frames without drawing them | `StackView.setStack`, `StackView.show`, `StackView.prefetch`, `ShowResult` |
| C12 | image ID `wadouri:<url>?_cb=<token>&frame=<n>`, built by `imageIdFor`, `viewer/cornerstone.ts:214-219` | a `StackEntry`, `{ url, frame }`, from the application's URL without the `_cb` token. The token defeated the legacy loader's URL-keyed caches, which `view.release()` and `pool.releaseBodies()` replace, and the pool's `fetch: { cache: "no-store" }` keeps the browser's HTTP cache out. A trailing `frame=N` is split off by the first two lines of the application's image ID builder, and `frame` is that N, 0-based, see "Multi-frame files by URL" | `StackEntry`, `FrameSource.url`, `FrameSource.frame`, `StackWorkerOptions.fetch`, `StackFetchOptions.cache` |
| C13 | `cornerstone.enable(el)`, `viewer/StackViewport.tsx:167`, `viewer/DicomViewport.tsx:51` | `createStackView(host, { pool })`, or `<OcelliStackView>` and `useStackView` in React. Either enables the element through the seam, `enableElement` | `createStackView`, `StackViewOptions.pool`, `OcelliStackView`, `useStackView`, `enableElement` |
| C14 | `cornerstone.disable(el)`, `viewer/StackViewport.tsx:175`, `viewer/DicomViewport.tsx:59` | `view.destroy()`, or unmounting `<OcelliStackView>`. It removes the canvas before it returns. The pool is closed by its owner with `pool.close()` | `StackView.destroy`, `StackDecodePool.close` |
| C15 | `cornerstone.displayImage(el, image, viewport)`, `viewer/StackViewport.tsx:246`, `viewer/DicomViewport.tsx:81` | `view.show(index)` for the frame and `view.setDisplay(display)` for how it is drawn | `StackView.show`, `StackView.setDisplay` |
| C16 | `cornerstone.getViewport(el)`, `viewer/StackViewport.tsx:247`, `:273-274`, `:658` | nothing is read back as a viewport object. The application keeps its own display state, `view.fitScale()` answers the fit, and `view.pixelMap()` answers where the drawn image sits | `StackDisplay`, `StackView.fitScale`, `StackView.pixelMap` |
| C17 | `cornerstone.setViewport(el, vp)`, `viewer/StackViewport.tsx:287` | `view.setDisplay(display)`, with zoom and pan converted, see V1 and V2 | `StackView.setDisplay` |
| C18 | `cornerstone.getDefaultViewportForImage(el, img)`, reading `.voi` and `.scale`, `viewer/StackViewport.tsx:234`, `:281`, `:303` | `view.defaultWindow()`, or `view.facts.window`, for the window, and `view.fitScale()` for the scale | `StackView.defaultWindow`, `StackView.facts`, `FrameFacts.window`, `StackView.fitScale` |
| C19 | `cornerstone.getImage(el).rows`, `.columns`, `viewer/StackViewport.tsx:659-661` | `view.rows` and `view.columns`, the shown frame's, null before the first | `StackView.rows`, `StackView.columns` |
| C20 | `cornerstone.resize(el, false)` from a `ResizeObserver`, `viewer/StackViewport.tsx:196` | nothing to call. The view observes its host and refits, with zoom kept relative to fit. `view.resize()` asks again explicitly, and `"viewport.resized"` fires on the host after the refit | `StackView.resize` |
| C21 | `cornerstone.pixelToCanvas(el, pt)`, sampled at three points into an affine, `viewer/StackViewport.tsx:663-667` | `view.pixelMap()`, an exact affine from image pixels to element CSS pixels taken from the presented bitmap, with `view.onView(listener)` for each change and the pure helpers `imageToElement` and `elementToImage`. `useStackPixelMap(view)` in React | `StackView.pixelMap`, `StackView.onView`, `StackPixelMap.affine`, `imageToElement`, `elementToImage`, `useStackPixelMap` |
| F1 | `image.getPixelData()`, read by `petWindow`, `viewer/cornerstone.ts:37` | nothing on the main thread, because pixels never leave the workers. The PET window is a decode-worker rule with the same parameters, `ptWindow: INCUMBENT_PET_WINDOW` | `INCUMBENT_PET_WINDOW`, `PercentileWindowRule`, `StackWorkerOptions.ptWindow` |
| F2 | `image.slope`, `viewer/cornerstone.ts:39` | nothing, samples arrive already rescaled | nothing |
| F3 | `image.intercept`, `viewer/cornerstone.ts:40` | nothing, as F2 | nothing |
| F4 | `image.color`, `viewer/StackViewport.tsx:619` | `view.facts.kind === "rgb"` | `FrameFacts.kind` |
| F5 | `image.data.string('x00080060')`, the Modality, `viewer/cornerstone.ts:36` | the decode worker reads the Modality itself for the PT rule. `FrameFacts` carries no Modality, and `facts.window.source === "percentile"` says the PET rule drew the frame | `StackWorkerOptions.ptWindow`, `FrameWindow.source` |
| F6 | `image.imageId`, declared at `viewer/cornerstone.ts:19` and read only by the test double | nothing, an entry is its own identity | nothing |
| V1 | `viewport.scale`, element pixels per image pixel, `viewer/StackViewport.tsx:235`, `:303`, `:602`, `:631`, `:661` | `display.zoom`, the app scale divided by the fitted base scale | `StackDisplay.zoom`, `StackView.fitScale` |
| V2 | `viewport.translation { x, y }`, image pixels, `viewer/StackViewport.tsx:632`, `:662` | `display.pan`, element CSS pixels: multiply each translation by its axis magnification | `StackDisplay.pan` |
| V3 | `viewport.voi { windowWidth, windowCenter }`, `viewer/StackViewport.tsx:587-629` | `display.window`, `{ center, width }`, or null for each frame's own window | `StackDisplay.window`, `StackWindow.center`, `StackWindow.width` |
| V4 | `viewport.invert`, `viewer/StackViewport.tsx:633` | `display.invert` | `StackDisplay.invert` |

<!-- call-map:end -->

## Behaviour that differs

Each item gives cornerstone-core's rule, Ocelli's rule and the number, with
where the number comes from.

### VOI arithmetic

cornerstone-core 2.6.1 draws every greyscale image through one expression
whatever the file's VOI LUT Function, read from the vendored
`cornerstone-2.6.1.min.js` with width `d` and centre `m`:

```js
(d=e,m=t,function(e){return 255*((e-m)/d+.5)})
```

That is DICOM's LINEAR_EXACT, PS3.3 C.11.2.1.3.2. Ocelli follows the file:
the function the file declares, and LINEAR, PS3.3 C.11.2.1.2, when it
declares none. The operator ruled on 2026-12-03: "VOI arithmetic: follow
DICOM. Ocelli keeps the file's VOI function (LINEAR by default). The guide
documents the difference from cornerstone-core 2.6.1's fixed LINEAR_EXACT
expression. No option and no deviation."

The size of the difference, from the HLD's section 18.3 table: an input of
40 HU at centre 40 and width 400 draws 127.819 under LINEAR and 127.500
under LINEAR_EXACT, 0.32 of 255. No reviewer sees that by eye, and a pixel
diff sees it at once. Expect a port's pixel comparison against cornerstone-core to
differ by that much on files with no declared function, and do not set a
window function to hide it.

### The default window when a file has none

cornerstoneWADOImageLoader 4.1.5, with no window pair in the file, uses the
full rescaled range, read from its vendored bundle:
`A.windowWidth=C-L,A.windowCenter=(C+L)/2`, with `C` and `L` the largest
and smallest pixel values after slope and intercept. Ocelli's default rule
is `"auto"`, an automatic LINEAR_EXACT window. Pass `defaultWindow:
"range"` to `openStackDecodePool` for the legacy loader's first paint: the
minimum to maximum of the frame's post-modality values, drawn LINEAR_EXACT.
Without a Modality LUT Sequence and with a positive slope it equals the
legacy loader's window. For a negative slope the loader's `C-L` is a
negative width, and Ocelli's stays a valid window (F-300's design plan,
item 3, and its AC2 fixture, `crates/ocelli-pixel/tests/range_window.rs`).
With a Modality LUT Sequence the two differ, see "VOI LUT and Modality LUT
Sequences". A frame's own pair wins over
either rule.

### Colour

The application forces every colour image to centre 127.5 and width 255
(`COLOUR_VOI`, `viewer/StackViewport.tsx:616`). Under cornerstone-core's
expression that is the identity:

```text
255 * ((x - 127.5) / 255 + 0.5)
  = 255 * (x / 255 - 0.5 + 0.5)
  = x
```

Ocelli shows colour as stored and takes no window for a colour frame, the
operator's ruling 4 of 2026-12-03, "colour files carrying a window pair:
show as stored". So the two agree, and the port sets no colour window. Keep
the application's rule that a window drag on a colour image changes
nothing (`viewer/StackViewport.tsx:415`).

### PET

`petWindow` (`viewer/cornerstone.ts:34-55`) reads the pixels on the main
thread. In Ocelli the same rule runs in the decode worker:
`INCUMBENT_PET_WINDOW` is `{ upper: 0.995, sampleTarget: 200000, minCount:
10 }`, the application's 99.5th percentile, about 200,000 samples and at
least 10 positive values. The window is drawn LINEAR_EXACT, the operator's
ruling 2 of 2026-12-03, so the display values match the application's.

The bytes differ by at most one. Ocelli quantises through one ramp, the
cornerstone3D 1024-wide ramp, and cornerstone-core writes a
`Uint8ClampedArray`. At centre 3.25 and width 6.5, F-303's AC8 measures
these rows (`crates/ocelli-wasm/tests/remote_display.rs`,
`PERCENTILE_RAMP_BYTES` and `INCUMBENT_PERCENTILE_BYTES`):

| Modality value | 0 | 0.5 | 1 | 3 | 3.25 | 6 | 6.5 | 7 |
|---|---|---|---|---|---|---|---|---|
| Display value | 0 | 19.6154 | 39.2308 | 117.6923 | 127.5 | 235.3846 | 255 | 255 |
| Ocelli byte | 0 | 19 | 39 | 118 | 128 | 236 | 255 | 255 |
| cornerstone-core byte | 0 | 20 | 39 | 118 | 128 | 235 | 255 | 255 |

Two of the eight rows differ, each by one byte. That is a measured
divergence under decision D14, decided by the operator on 2026-12-08, so a
PET pixel comparison during the port has a stated tolerance of one byte.

### Zoom

cornerstone-core's `scale` is the smaller magnification in element pixels
per image pixel. Ocelli's `zoom` is the app scale divided by the fitted
base scale, so 1 fits the image. Across a resize Ocelli keeps that
fit-relative zoom. The trial preserves the app's
chosen absolute zoom for manually positioned views and refits a centered
view that was already fitted. The legacy 2.6.1 transform multiplies the
base scale by the ratio of the larger to smaller physical spacing on the
larger-spacing axis. Derive that ratio from the lengths of the two
presented affine axes. Divide the fitted column magnification by its axis
factor to recover the fitted base scale. For pan, multiply the app's two
image-pixel translations by their respective CSS magnifications. At a
base scale of 4 with row spacing 0.5 mm and column spacing 0.25 mm, moving
by (7, -3) image pixels sets pan to (28, -24) CSS pixels.

The application's clamp (`viewer/StackViewport.tsx:72-75`) is:

```ts
Math.max(Math.min(0.05, f / 20), Math.min(Math.max(20, f * 32), s))
```

with `f` the fitted scale. Divided by `f`, the same clamp on `zoom` is
`min(0.05 / f, 1 / 20)` to `max(20 / f, 32)`. That reduces to `1 / 20` to
`32` only for a fitted scale between 0.625 and 1. The percentage the
application shows (`:429`, `scale / fit * 100`) is `zoom * 100`.

### Pan

cornerstone-core's `translation` is in image pixels: a drag adds `dx / scale`
(`viewer/StackViewport.tsx:422`). Ocelli's `pan` is element CSS pixels, so
`pan = translation * scale` and a drag adds `dx` itself. Two views sharing
one display pan by the same CSS distance even when their images differ in
size, where cornerstone-core pans them by the same image distance. The
application's paired views show equal sizes today, so they agree (routine
choice 31 of 2026-12-03, no library change).

### Canvas pixels

The application assumes canvas pixels are element pixels
(`viewer/StackViewport.tsx:637-643`). Ocelli's canvas is sized in device
pixels, and every transform it gives, `pixelMap()`, `imageToElement` and
`elementToImage`, is in element CSS pixels, so what the application reads
still holds.

### The overlay transform

Three `pixelToCanvas` samples become one exact affine from the presented
bitmap, the operator's ruling 3 of 2026-12-03, option A. Ocelli adds no
pointer, mouse, wheel or key listener, so the application's own editors
keep running on top. `PixelMap` stays the application's type, because it
also builds one without any library for a page preview
(`pages/assurance/ReportBounds.tsx:93-104`). An adapter from Ocelli's map:

```ts
import type { StackPixelMap } from "@ocelli/core";

function toAppMap(map: StackPixelMap, host: HTMLElement): PixelMap {
  const { a, b, c, d, e, f } = map.affine;
  return {
    rows: map.rows,
    cols: map.columns,
    scale: map.scale,
    cx: host.clientWidth / 2,
    cy: host.clientHeight / 2,
    tx: 0,
    ty: 0,
    affine: { a, b, c, d, e, f },
  };
}
```

The application's `toElement` and `toImage` read `affine` first, so the
fallback fields are not used while it is set. Image space puts the centre
of pixel `(i, j)` at `(i + 0.5, j + 0.5)`, PS3.3 C.7.6.2.1.1, the same
corner origin as `pixelToCanvas`.

### Cache

cornerstone-core keeps one 512 MiB cache of decoded frames for the page. Ocelli
keeps a cache per view, of `f32` samples, set by `frameBudgetBytes`. This
port uses 256 MiB per view (routine choice 22 of 2026-12-03).

### VOI LUT and Modality LUT Sequences

Ocelli applies both sequences as DICOM defines them, which differs from
cornerstone-core and the legacy loader in five recorded ways. Each was
decided by the operator, on 2026-12-03 (decision 1, follow DICOM) or
2026-12-08. The expressions on the legacy side are read from the vendored
`cornerstone-2.6.1.min.js` and `cornerstoneWADOImageLoader.min.js`, and the
Ocelli side from `crates/ocelli-pixel/src/lut.rs`, `range_window.rs` and
`crates/ocelli-wasm/src/remote.rs`.

| # | Legacy side | Ocelli side | PS3.3 |
|---|---|---|---|
| 1 | The Modality LUT is indexed `n.lut[e]` with the stored value itself, without subtracting the first value mapped. The two agree only when the first value mapped is 0 | The entry is the one whose input, counted from the first value mapped, is at or below the stored value | C.11.1.1.1 |
| 2 | With a fractional Rescale Slope or Intercept, the modality value is rounded with `Math.round` before the VOI LUT lookup, `a.lut[Math.round(e)-a.firstValueMapped]` | No rounding. The entry whose input is at or below the value, `LutDescriptor::lookup_index` | C.11.2.1.1 |
| 3 | With a Modality LUT Sequence and no window pair, the default window is the stored extremes with slope 1 and intercept 0, `C=A.maxPixelValue*A.slope+A.intercept`, so it ignores the LUT | Under `defaultWindow: "range"` the window spans the LUT's output, the post-modality values `range_window` reads | C.11.1, C.11.2.1.3.2 |
| 4 | The Modality LUT Sequence is skipped for X-Ray Angiographic Image Storage (`1.2.840.10008.5.1.4.1.1.12.1`) and Enhanced XRF Image Storage (`1.2.840.10008.5.1.4.1.1.12.2.1`), the loader's `me(sopClassUID)` | The sequence is skipped for those two classes and for X-Ray Radiofluoroscopic Image Storage (`1.2.840.10008.5.1.4.1.1.12.2`) and Enhanced XA Image Storage (`1.2.840.10008.5.1.4.1.1.12.1.1`). The frame uses rescale, or identity when rescale is absent | C.11.1 |
| 5 | A VOI LUT item's output is shifted right by the bit length of its largest entry less 8, `a.lut[...]>>o` | Scaled by the declared output range, `round(v * 255 / (2^bits - 1))` | C.11.2.1.1 |

For row 5, F-300's AC7 measures a 16-bit item holding `[0, 1024, 2048,
4095]`: Ocelli draws `0, 4, 8, 16` and the legacy loader `0, 64, 128, 255`
(`crates/ocelli-wasm/tests/remote_display.rs`). A 16-bit table holding
12-bit values draws darker in Ocelli. Rows 1 to 4 have no measured byte
row of their own, so a port that meets one compares that file by hand.

One behaviour differs in what the caller can do. A window set on a frame
that carries a VOI LUT Sequence is refused by name: the view dispatches an
`error` event on the host with `detail.code` `voi-lut-active`, where
cornerstone-core ignores the window silently. Call
`view.useFileVoiLut(false)` to drop the file's LUT so the window applies.

### Prefetch

The application's cine loads the next `PREFETCH = 4` files ahead while
playing (`viewer/StackViewport.tsx:61`, `:361-368`), without drawing them.
`view.prefetch(indices)` does the same: it fetches, decodes and keeps each
frame in the view's cache without drawing it, below every `show`, and the
kept frames count against `frameBudgetBytes` like any other. After
`setStack` or `clear` the indices must be asked for again.

**Cine performance in 0.1.0.** The packaged viewer presented 15 frames
per second per view in one 10-second run for each synthetic workload and
cache mode on an Apple M4 Max with background activity, using Chrome stable
159.0.8154.58. Each view used a 512 by 512 CSS canvas at device pixel ratio
2. Cold-cache runs with four-frame prefetch had 42.4 to 46.2 ms p95
show-to-presented latency across CT/CT and CT/PT. Treat 15 fps as an
observed release limitation.

**Cine after 0.1.0.** When a requested frame is already being prefetched,
`show` joins that work. A failed prefetch can still be fetched on demand.
Keep the current frame on screen until the next one is shown. In the
trial the original renderer regularly exceeded the application's 120 ms
loading delay. The optimized build keeps that delay unchanged. See the
[Linux measurements](../lld/benchmarks.md#s531-measurements) for latency,
frame spacing and loading indicators. Compare at DPR 1 for an equal
512 by 512 raster. At DPR 2 Ocelli draws four times as many pixels as
legacy for the same CSS area.

## Multi-frame files by URL

`imageIdFor` (`viewer/cornerstone.ts:214-219`) moves a trailing `frame=N`
from the URL into the loader's `frame` parameter, which the loader reads as
a 0-based frame offset, and adds the `_cb` cache token. Its first two lines,
without the token, give a `StackEntry`:

```ts
function entryFor(url: string): StackEntry {
  const frame = /[?&]frame=(\d+)$/.exec(url);
  return frame
    ? { url: url.slice(0, frame.index), frame: Number(frame[1]) }
    : { url, frame: 0 };
}
```

`frame` is the same N, 0-based, never N minus 1. Four URL builders produce
such URLs: `pages/ReleaseViewerPage.tsx:108`,
`pages/assurance/ReleaseReview.tsx:102` and
`pages/AssuranceRefinement.tsx:221`, `:230`.

F-304's runner loads `/files/mf.dcm?_cb=1&frame=1`, the synthetic
multi-frame CT `synthetic/ct_multiframe_perframe.dcm`, through the same
split. It checks that the server sees one request, for
`/files/mf.dcm?_cb=1`, and that the pixels drawn match frame 1's stored
values and fail the same rule over frame 0's (F-304's AC10). Its template
keeps `_cb` in the URL. A port drops it, see C12.

## Purge, late loads and session clear

The application's `purgeEpoch` (`viewer/cornerstone.ts:139-195`) drops a
load that lands after a purge. A port does not need it: `setStack` and
`clear` start a new epoch, and the render worker refuses an older epoch's
frame before it is cached. The application's cache token renews on every
purge (`:140-144`), not only on Reload. A port drops it, see C12: after
`release()` and `releaseBodies()` no Ocelli cache holds the old bytes, and
`fetch: { cache: "no-store" }` makes every fetch go to the server.

**Study change.** On each view the page holds, `view.release()`, then
`pool.releaseBodies()`, then `view.setStack(newEntries)`. Call
`releaseBodies()` before the new study's first `show`, because it aborts
every fetch in flight. The library holds no registry of views, so the page
keeps its own set, as it keeps their reset handlers.

**The wrapper's purge entry points.** C7 and C8 run inside the wrapper's
`purgeImageCaches` (`viewer/cornerstone.ts:142`), which three more exports
reach, and a sixth tells the viewports about a Reload. These are the
application's own names, not cornerstone's, so they are not in the name
list, but each keeps its contract in the port and its body becomes Ocelli
calls over the set of views the page holds:

| Export | Callers outside `viewer/cornerstone.ts` | Body in the port |
|---|---|---|
| `purgeImageCaches()`, `viewer/cornerstone.ts:142` | `session/SessionProvider.tsx:130`, on a `pagehide` that stores the page in the back-forward cache | `view.release()` on every held view, then `pool.releaseBodies()`. Wherever the page calls `view.destroy()` it also drops the view from its set, because `release()` throws on a destroyed view. The `pagehide` handler does not call it, see below |
| `enterStudy(key)`, `:201` | `pages/StudyPage.tsx:213`, `pages/ReleaseViewerPage.tsx:145`, `:157`, `pages/refine/RefineStudyPage.tsx:102`, and `viewer/DicomViewport.tsx:32` | unchanged, it calls `purgeImageCaches()` on a new key, before the new study's first `show` |
| `forgetStudy()`, `:207` | `pages/StudyPage.tsx:215` and `pages/refine/RefineStudyPage.tsx:104` on unmount, `pages/ReleaseViewerPage.tsx:166`, `:179`, `session/clear.ts:74` | unchanged, it calls `purgeImageCaches()` |
| `reloadImages()`, `:221` | the Reload buttons, `pages/StudyPage.tsx:595`, `pages/refine/RefineStudyPage.tsx:263`, `viewer/DicomViewport.tsx:100` | unchanged, it calls `purgeImageCaches()`, then `onReload`'s listeners |
| `onReload(fn)`, `:227` | `viewer/StackViewport.tsx:153`, `viewer/DicomViewport.tsx:37` | unchanged. Each listener keeps its target body as it is, and adds `view.setStack(entries)` inside a `try` before that body, when the stack is not empty, since it can throw synchronously and one listener's throw would stop the later ones in `reloadImages`'s loop (`viewer/cornerstone.ts:224`). `StackViewport`'s body still sets `reloadedAt` and `setLoading(true)` and bumps `ready` (`viewer/StackViewport.tsx:153-157`), and `DicomViewport`'s still calls `setFailed(false)` and bumps `token` (`viewer/DicomViewport.tsx:35-41`). The port's show effect then runs as before. `release()` keeps the frame on screen and a `show` of it resolves at once without a fetch, so a re-`show` alone reloads nothing. `setStack` starts a new epoch, which forgets the shown frame |

`enterStudy`, `forgetStudy` and `reloadImages` keep calling
`purgeImageCaches`, so only its body changes, and it never destroys a view.

The legacy purge was synchronous: it dropped main-thread references before
it returned. `release()` and `releaseBodies()` are messages to the workers
that resolve when the workers answer. Where the caller goes on at once, as
`enterStudy` does, that is harmless, because a `show` posted after them
reaches each worker after the release. The `pagehide` caller is different.
A page stored in the back-forward cache is frozen after the event, and a
release still in flight may not be answered before the freeze, so the port
must not rely on that promise there. Its handler calls `view.destroy()` on
every held view, empties the set, and calls `pool.close()` in place of
`purgeImageCaches()`. `view.destroy()` removes the canvas and terminates
the view's render worker before it returns, and
`pool.close()` terminates the decode workers, so no decoded frame or staged
body outlives the handler. The restore already runs `clear('restored')`
(`session/SessionProvider.tsx:134`), which remounts the page tree and so
builds new views. A port that keeps the pool at module scope opens a new
one there, since `close()` has terminated its decode workers.

**Session clear.** `clearBrowserState` (`session/clear.ts:64-85`) runs every
registered reset, then `blankCanvases` (`:29-39`), which sets `width = 0` on
every canvas in the document, outside any `try`. An Ocelli view's canvas
has been transferred to its render worker, and setting its width throws.
F-301's AC20 ran the application's `blankCanvases` loop against a live view
in headless Chromium and recorded:

```text
Failed to set the 'width' property on 'HTMLCanvasElement': Cannot resize canvas after call to transferControlToOffscreen().
```

The HTML specification raises that as an `InvalidStateError`. Uncaught, it
stops the clear before `blankDocuments`, `revokeAllObjectUrls`,
`clearStudyKeys`, the history reset and the broadcast to other tabs, which
is the PHI-hygiene path. So the port must do both of these:

1. In the reset hook each viewport already registers
   (`viewer/StackViewport.tsx:182`, `onClear`), call `view.destroy()` and
   drop the view from the page's set, so `forgetStudy` at `session/clear.ts:74`
   releases only live views. `destroy()` is the replacement for today's
   `cornerstone.disable`. It removes the canvas before it returns, and F-301's AC20 ran `blankCanvases` after `destroy()`
   with no throw and no Ocelli canvas found. A view that must stay mounted
   calls `view.clear()` instead, which blanks the canvas in the worker and
   resolves later.
2. Exclude Ocelli's canvases from the width reset, for any view the reset
   did not destroy, for example by skipping a canvas whose parent element
   the page enabled with `createStackView`.

F-304's runner asked a view for a slow file, called `clear()` before the
server answered, and checked that the view showed the page background at
every pixel, still so 500 ms after the answer. On the same view,
`canvas.width = 0`, as `blankCanvases` does, threw `InvalidStateError`
(F-304's AC12).

A 401 reaches the view as a `show` resolving `refused` with code `http`.
`ShowResult` carries the code and not the HTTP status, so the view cannot
tell a 401 from a 404. The application's API client (`api/client.ts:91`)
reports a 401 on its own requests to the session, but image fetches run in
the decode workers and never pass through it, as with the legacy
loader. A port that wants an image 401 to end the session treats a
`refused` `http` show as a reason to check the session.

## Tests

The application's test double, `fakeCornerstone` (`test/server.ts:79-125`),
is used by the application's test files, which
`grep -rl fakeCornerstone src` lists beside `test/server.ts`
itself. It stands in for the cache, the enable set, the
loader and the purge. A stand-in for a view needs the calls the port makes,
from the call map above: `setStack`, `show` resolving a `ShowResult`,
`prefetch`, `setDisplay`, `defaultWindow`, `fitScale`, `pixelMap`,
`onView`, `release`, `releaseFrame`, `clear` and `destroy`, with `rows`,
`columns` and `facts`. A stand-in for the pool needs `releaseBodies` and
`close`. A test that checked the cache emptied by a purge checks instead
that `release` and `releaseBodies` were called on study change and that
`destroy` ran in the reset hook. `DicomViewport` (`viewer/DicomViewport.tsx`)
is mounted by no page and used only by tests, so it can be ported last or
removed with its tests.

## Worked example

The worked example is F-304's template app,
`packages/core/browser/stack-consumer/src/main.tsx`, in the application's
Split pattern. It opens one decode pool for the page,
`openStackDecodePool(globalThis, ...)` with the two module URLs under
`/vendor/ocelli-wasm/`.
<!-- example-anchor: const pool = openStackDecodePool(globalThis, { -->
It splits a trailing `frame=N` off a pane's URL as `entryFor` does above.
<!-- example-anchor: function entryFor(url: string): StackEntry { -->
It holds one `StackDisplay` in the app and passes it to both panes.
<!-- example-anchor: const [display] = useState<StackDisplay>( -->
Each pane is an `OcelliStackView` on that pool, whose `viewRef` adds the
view to the page's set and deletes it when it is passed null.
<!-- example-anchor: <OcelliStackView -->
<!-- example-anchor: if (view === null) views.delete(pane) -->
It renders under `StrictMode`, as the application's entry does, so the
dev server mounts, unmounts and remounts each view on one host.

**F-304 AC16 passed on the equipped Mac.** On 2026-12-12,
`node packages/core/browser/stack-consumer.mjs --floor` and `--corpus`
both exited 0. The separately installed tarballs drew both views, the
production app and worker responses carried the same-origin policy, and
Vite dev drew the same pixels as the build. The corpus variant uses a real
CT and a synthetic RGB frame.

## Where the application mounts viewers

`<StackViewport>` is mounted at these places at the HEAD this guide names:
`pages/StudyPage.tsx:675`, `:695`, `:706`,
`pages/ReleaseViewerPage.tsx:132`, `pages/AssuranceRefinement.tsx:1083`,
`:1397`, `pages/refine/RefineStudyPage.tsx:315`,
`pages/assurance/EntryPane.tsx:115` and
`pages/assurance/ReportBounds.tsx:80`. The wrapper and the two components,
`viewer/cornerstone.ts`, `viewer/StackViewport.tsx` and
`viewer/DicomViewport.tsx`, are the only files that touch the library, so
no codemod is offered. Every mapping above changes a concept rather than a
name.
