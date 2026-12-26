<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/ocelli-slice-svg/ocelli-slice-logo-light.svg">
    <img alt="Ocelli" src="docs/ocelli-slice-svg/ocelli-slice-logo-dark.svg" width="320">
  </picture>
</p>

# Ocelli

Ocelli is a browser viewer and library for DICOM medical images. Open a folder
on your computer, explore the built-in synthetic study, or connect to a
configured DICOMweb service.

## What you can do in the viewer

- Browse series and arrange images side by side. Adjust window and level,
  zoom, pan, rotate and flip. Link compatible local viewports by position,
  window or zoom.
  In a supported local 4D stack, **Slice** and **Time** stay below the image.
  Playback cycles through Time while keeping the selected Slice.
- On a single monochrome stack with Nearest interpolation, choose **Denoise**,
  **Smooth**, **Sharpen** or **Gradient** in **Image**. Set strength in
  **View** from 25% to 100%. The CPU filters windowed grey values before zoom.
  Measurements and stored data stay unchanged. Clear segmentation overlays
  and applied presentation states first. DICOMweb stacks also require confirmed absence of stored padding.
- Use **Compare → Displays** in Chrome to open the active local stack frame
  on a second display. Save the window placements and restore them from
  the same browser profile and viewer address. Link viewer windows to share
  the current local grayscale frame, scalar window and polarity. Concurrent
  edits to different controls merge, while each window keeps its own camera.
- In linked viewer windows, use **Annotations → Share new marks** to
  collaborate on supported marks created after opting in. Existing and
  imported marks stay local. Undo and Redo apply to local marks.
- In linked viewer windows, use **Compare → Participants** to share your
  cursor, see who is present, and follow one viewer's slice, window settings,
  and inversion. Each viewer controls their own camera.
- Use **Compare → Remote collaboration** to share a local grayscale stack
  with someone in another browser. A self-hosted room service issues
  single-use invitations. Each person opens the same files independently.
  Standalone viewing and embedding work without accounts or a room service.
- Use **Inspect → Display capabilities** to read Chrome's current screen
  metadata. DICOM Part 14 is unassessed and needs external luminance measurements.
- Explore supported local and DICOMweb series in orthographic or oblique
  multiplanar views. WebGPU reslices eligible planes at full source
  resolution. Other supported routes use the Rust CPU reslice. Choose
  **Between slices** in Acquired MPR to inspect positions halfway between source slices. Use slab projections where your
  browser and device support them, or choose **3D volume** to orbit, pan and
  zoom an admitted volume. In the 3D cell, choose opacity and colour
  presets, adjust shading, or clip the view with up to six patient-space planes.
  Use **Depth** to move a band through the volume along the viewing
  direction. **Reset view** restores the full depth. The viewer can load
  nearby bricks ahead of movement within its GPU residency budget. For a
  supported local 4D series, **Time** changes the displayed timepoint while
  keeping the slice, camera and window.
  If the full view is too large, the viewer tries 2×, 4× and 8× zoom
  in order. It opens the first view that fits and reports when none
  fits. The cell shows the level of detail for the current view.
- Fuse two monochrome volumes in one acquired or orthographic MPR pane.
  Choose the second series from the base pane’s **Overlay** picker or use
  **Use as fusion overlay** in the DICOMweb panel. The series must share a
  Frame of Reference UID. A directly selected DICOMweb overlay must come
  from a different series in the base volume’s study. Adjust window, opacity
  and palette for each volume. Fusion requires compatible WebGPU or WebGL2
  formats.
- Display supported BINARY DICOM SEG, RT Structure Set contours and Surface
  Segmentation outlines on local acquired stacks and MPR planes. Use a
  compatible GPU to orbit an opaque triangle surface in 3D.
- Measure distances and regions, inspect pixel values, and use histograms
  and metadata to understand the selected image. The Folder viewer can use
  its GPU for supported monochrome histograms and region statistics. CPU
  fallback preserves the same source-value rules. Region growing and
  display filters also have CPU implementations for use without compute
  shaders. Save supported marks, key
  images and rendered views as DICOM documents. Export the current fitted
  local grayscale frame's window, polarity and aspect as a DICOM GSPS from
  Annotations. The Rust GSPS writer also supports a bounded displayed area
  and point, polyline and anchored text graphics.
- Rust callers can author DICOM SR length, area and volume measurements with
  `ocelli_dicom::measurement_item` and compatible SNOMED CT and UCUM codes.
  Use `write_bulk_annotations` and `read_bulk_annotations` for Ocelli binary
  storage of collections from 4,000 content nodes. Rust callers can also
  set and read a measurement group's tool, engine version, operator and
  optional algorithm name and version. Use grouped TID 1500 or bulk
  storage to preserve those values with their measurement group.
- On Tier A WebGPU, choose a compatible local ONNX file in Segmentation and
  place a point or box in Acquired MPR. Apply the model's mask to the current
  slice or across acquired slices. The viewer reads the file on the first
  prompt and keeps the volume tensors and mask on the renderer device.
  Enter model name, version and operator before placing a prompt to export
  the applied mask as DICOM SEG with provenance. You supply the model
  weights. Tier B and Tier C report prompting unavailable.
- Rust callers can use `ocelli_render::attestation::render_attested_stack`
  to render a settled monochrome stack frame and obtain its pre-display
  RGBA8 bytes, exact presentation snapshot and output digest.
  The native Tier A comparison records the compiled stack pipeline ID and
  nearest sampling alongside its offscreen output.
- Open supported JPEG XL JPEG Recompression images from a local folder or
  DICOMweb. The viewer restores the original baseline JPEG for decoding.
- Show supported DICOM overlays and display shutters, play supported video
  objects, and inspect ECG waveforms. The viewer identifies unavailable
  operations for the selected source and rendering tier.

## Open the viewer

The launcher supports macOS and Linux. Install Node.js 24 or newer, npm
and the pinned Rust toolchain, then run from the repository root:

```sh
npm ci
npm run dev
```

Open the loopback URL printed by the launcher. Choose **Synthetic study** to
try the viewer immediately, or choose **Folder** and select a folder containing
DICOM files. The **Use** tab in the viewer explains the tools and keyboard
controls. The **More** tab lists supported workflows and their limits.

The viewer remembers your mouse profile, play rate, side panel visibility and
default window preset at the same local address. Check the **Mouse** section
for a profile change the browser could not save. The Playback ribbon's timing
mode is not kept and returns to File timing on reload.

### Connect to DICOMweb

Build the render and decode WebAssembly modules with `wasm-pack` installed.
Then start the viewer with your DICOMweb service's absolute URLs.

```sh
bin/ocelli.sh wasm
bin/ocelli.sh wasm-decode
OCELLI_VIEWER_STUDIES_SERVICE_URL=https://pacs.example/dicomweb \
OCELLI_VIEWER_WADO_URI_URL=https://pacs.example/wado \
npm run dev
```

Choose **DICOMweb** to open the browser in the left **Series** column. Select
a study, series and instance, then choose **Display remote frame** after the
fetch completes. The service must allow requests from the viewer's origin.

For compatible microscopy series, choose **Open whole slide** after
selecting the series. Use **Pan**, **Zoom**, and **Fit** in Navigate.
The archive must provide DICOM JSON series metadata and native 8-bit
RGB or MONOCHROME2 frames through WADO-RS.
Compatible optical-path ICC profiles are converted to sRGB for display.
On compatible fluorescence slides, choose **Slide channels** in Image
and adjust the active channels in View. The blend uses supported archive
palettes and ICC profiles, with assignable colours for grayscale channels
without an archive palette.
Open **Inspect** for the visible slide's profile status. Colour stacks
also apply compatible embedded matrix and lookup-table profiles.

Open a local volume in the first grid cell and a DICOMweb whole slide,
then choose **Compare slide and volume** in Compare. The two views open side by side. Use
**Layout** to expand the grid, select a cell, and move the slide or open
another volume view there. Navigate follows the selected cell's tools.

In mixed Compare, open **Point correlation** in Annotations. Load a
matching registration JSON file to calculate corresponding points, or
select one point in each view to save a manual pair. **Show counterpart**
takes the selected point to its location on the other view.

An administrator can configure separate DICOMweb Studies Service URLs
for annotations and AI results. Open an image or whole slide from the
image archive, then use **Study results** in the DICOMweb panel to load
supported measurements, AI outlines or whole-slide annotations for that study.

To read two studies side by side, enter an exact **Patient ID** and an
optional **Study date or range** in the DICOMweb panel. Choose **Current**
or **Prior**, select an instance and display it in that reading cell.

Run `bin/ocelli.sh wasm-waveform` to display supported remote ECG and waveform
instances. Run `bin/ocelli.sh wasm-checks` to use **Checks** under **Headers**
on local or remote images. The browser loads these modules when needed.

For multiplanar and 3D views, run `bin/ocelli.sh wasm-volume` before starting
the viewer. Display a single-frame image from a supported DICOMweb series,
then choose a plane, **3D volume**, or the **MPR** preset. The viewer retrieves
the series and keeps the acquired frame visible until the requested view is ready.
For local compressed DICOM images in MPR, also build the decode module
with `bin/ocelli.sh wasm-decode`.

For a local segmentation, open the image series and its segmentation object
from the same folder. Use **Stack** in Nearest mode or a local MPR plane at
zero slab thickness. In the **Segmentation** sidebar tab, choose the object
under **Segmentation overlay**, select a display style and choose **Apply overlay**.
**Opaque 3D surface** is available for admitted Surface Segmentation objects
from a local MPR plane on a compatible GPU. While a local MPR plane is
shown, you can fetch a compatible segmentation object in **DICOMweb** and
choose **Outline remote segmentation**.

To grow a segment on a local stack, open **Segmentation** and expand
**Edit segmentation**. Choose **Grow region**, set the threshold range
in modality units and click a seed. Growth stays on the current slice
unless you select **Aligned stack**. It stops at padding and other
segments. **Undo** reverses all slices changed by that click.

## Use the library in a web app

Start with the [JavaScript examples for `@ocelli/core`](packages/core/README.md).
They initialize the matching [WebAssembly package](packages/wasm/README.md) in
a module worker and make a bounded DICOMweb study query.
[`@ocelli/react`](packages/react/README.md) supplies React bindings.
`@ocelli/core` also ships a stack decode worker pool, opened with
`openStackDecodePool`, and `createStackView`, which draws a stack of Part 10
files by URL into an element you own. `@ocelli/react` wraps it as
`useStackView` and `OcelliStackView`. You serve the two `@ocelli/wasm`
modules from your own origin.

Set `petInterpolation: "linear"` on a Core or React stack view to smooth
monochrome PET at up to CSS resolution. The image-to-element mapping
stays in CSS pixels for overlay drawing and hit testing.

Copy `node_modules/@ocelli/wasm/dist` as it is to a folder your server
answers on the page's origin, for example `/vendor/ocelli-wasm/`, so each
glue file keeps its `.wasm` beside it. Name both glue files once, to the
pool, and give every view the same pool:

```js
import { openStackDecodePool } from "@ocelli/core";

const vendor = new URL("/vendor/ocelli-wasm/", location.href);
const pool = openStackDecodePool(window, {
  modules: {
    render: new URL("ocelli_wasm.js", vendor).href,
    decode: new URL("decode/ocelli_wasm.js", vendor).href,
  },
});
```

A stack entry is `{ url, frame }`, with `frame` the 0-based frame of a
multi-frame file. The view's workers ship inside `@ocelli/core`, and Vite
finds them with no extra configuration. Send this header on every response,
the worker scripts included:

```text
Content-Security-Policy: default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; connect-src 'self'
```

To blank a view, call `clear()`. Setting the width of its canvas throws,
because the canvas belongs to the view's worker.

A stack view keeps the frames it decoded in its own cache. On a study
change, call `release()` on each view you hold and `releaseBodies()` on the
pool before the new study's first `show`. `releaseFrame(index)` drops one
frame. Neither blanks the frame on screen.

For cine, prefetch the next four frames. A show for an in-flight
prefetch waits for that frame. On one Linux workstation the packaged
viewer sustained 30 fps per view on synthetic CT/CT and CT/PT stacks at
DPR 2. The 2026-12-16 matched batch recorded 27.77 CPU ms per image at DPR 1
CT/CT and 34.14 at DPR 2, against 32.72 and 36.64 before the promotion. The
batch checks the opening frame against the reference, and the Rust and
`cpu-canvas.mjs` tests prove byte identity for the promoted paths. The same
batch recorded the legacy trial, Cornerstone 2.6.1, at 19.6 to 20.1 and 19.7
ms. See the
[dual-view measurements](docs/lld/benchmarks.md#f-325-matched-batch-2026-12-16)
for the workload and the equal-resolution comparison.

To draw your own shapes over a stack view, read its pixel map, which says
where the drawn image sits in the element, and redraw when `onView` calls
you. This puts a rectangle around the image, in image pixels:

```js
import { imageToElement } from "@ocelli/core";

view.onView((map) => {
  if (map === null) return;
  const from = imageToElement(map, 0, 0);
  const to = imageToElement(map, map.columns, map.rows);
  Object.assign(box.style, {
    left: `${from.x}px`,
    top: `${from.y}px`,
    width: `${to.x - from.x}px`,
    height: `${to.y - from.y}px`,
  });
});
```

`elementToImage` turns a pointer position back into image pixels. In React,
`OcelliStackView` takes an `overlay` render prop for the same layer.

Install the released browser packages from npm.

```sh
npm install @ocelli/core@0.1.1 @ocelli/wasm@0.1.1
```

React applications can also install `@ocelli/react@0.1.1`. The package guide
shows how to build and install local tarballs from a source checkout.

Coming from cornerstone-core 2.x? The
[migration guide](docs/guides/legacy-cornerstone.md) maps each
cornerstone-core 2.6.1 and cornerstoneWADOImageLoader 4.1.5 call to its
Ocelli replacement and lists the behaviour that differs.

## Use registration refinement from Rust

`ocelli_compute::RegistrationRefinement` searches nearby translations from a
supplied fixed-to-moving affine on a compute-capable WebGPU device. It takes
two scalar grids in comparable intensity units and returns scores for a
bounded region. Rust callers can select a correction in moving patient-space
millimetres and apply it after the seed affine. WebGL2 and CPU report
refinement unavailable. See [GPU ownership](docs/lld/gpu-ownership.md#registration-refinement)
for the input and device contracts.

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
