# The oracle, reference half

**F-IDs that contributed:** F-010, F-012, F-013, F-014, F-X006, F-X007, F-X008, F-X009, F-X012, F-X013, F-X003, F-026, F-X021, F-229, F-239, F-240, F-244, F-272, F-288, F-273, F-262, F-335
**Last updated:** 2026-12-27

HLD section 11 names cornerstone3D as the reference the differential harness
measures against, and decision D7 makes the oracle the thing that exists before
port code. This file is the design behind `tools/oracle`. Read it beside
`docs/lld/corpus.md`, because the corpus is what this renders and the two are
one instrument.

**This half compares nothing.** It produces, for every
applicable corpus row, a reference frame plus the metadata that explains it,
and for every declared series directory a reference volume and three orthogonal
reformats of it. The half that judges is F-011 and it is
`docs/lld/comparator.md`. `compare produce` writes the Ocelli candidate those
frames are judged against. Decision D7 still holds, because this reference
half existed before that producer.

F-026 has no production render bridge. Its JPEG 2000 conformance evidence is
therefore a sample-domain native and actual Node-hosted wasm comparison against
synthetic truth. Neither `gate wasm` nor this browser oracle is claimed to
exercise the new codec. Rendered differential evidence waits for the production
decoder-to-renderer connection.

Two passes, in two pages, in that order. The **stack pass** attempts one frame
of one instance for every applicable corpus row and renders every one the
reference can render, which is not the same count: `run.json`'s `boundaries`
carries both, and the difference is declared in `unsupported.json`.
The **volume pass** attempts four series
directories and assembles the ones that are volumes, which is not the same
count either: one of the four is refused as declared, and `boundaries` carries
both numbers. Twelve are
declared and nine are reference output, because one of the four directories
turns out not to be a volume at all.
The volume pass runs second, in its own browser context, after the stack page
has been closed, so nothing it does can move a stack frame.

## The defect it exists to prevent

From `docs/sprints/CURRENT_SPRINT.md`:

> A headless page can start, load a test runner and exit successfully without
> decoding every corpus row, presenting a frame or reading back the rendered
> pixels.

Every design choice below is shaped by that sentence. In particular a blank
canvas reads back perfectly and hashes stably, so a digest count alone is not
evidence of anything on its own.

## Layout

| Path | What it is |
|------|-----------|
| `tools/oracle/package.json` | the pins, with the reasoning per group in `$pins` |
| `tools/oracle/run.mjs` | the driver, and the whole gate |
| `tools/oracle/build-page.mjs` | esbuild, into `page/dist` |
| `tools/oracle/build-stable-page.mjs` | isolated builder for the pinned 5.28.0 development role |
| `tools/oracle/page/app.mjs` | the stack render page, `window.__oracle` |
| `tools/oracle/page/volume.mjs` | the volume and MPR render page, `window.__oracleVolume` |
| `tools/oracle/src/` | the reference half's `.mjs` modules: paths, manifest, params, voi, geometry, volume, sidecar, output, pins, server, unsupported, faults, metadata-sources. The comparator's Rust sits beside them, its binary under `src/bin/` |
| `tools/oracle/tests/` | thirteen `node:test` suites, the fault runner, and the comparator's Rust fixtures |
| `tools/oracle/check_sidecars.py` | the pydicom cross-read of the sidecars |
| `tools/oracle/render-params.json` | committed, and it decides every stack frame |
| `tools/oracle/unsupported.json` | committed, what 5.8.2 cannot render |
| `tools/oracle/volume-params.json` | committed, the volume subjects and the volume pass's own parameters |
| `tools/oracle/volume-truth.json` | committed, what is TRUE of each subject, and where 5.8.2 disagrees |
| `tools/oracle/*-5.28.0-development.json` | source refusals and volume truth for the pinned development role |
| `tools/oracle/metadata-truth.json` | committed PS3.3 truth for named synthetic metadata, display values and geometry fixtures |
| `tools/oracle/out/` | ignored, and refused by the pre-commit hook |

`tools/oracle/Cargo.toml` and `src/lib.rs` are the Rust side, and F-011 made
that crate the COMPARATOR rather than a runner of Ocelli. **The candidate side
is a directory contract, not a call into a renderer.** `docs/lld/comparator.md`
is its design.

F-012 makes that directory contract explicit through `ocelli-compare gate`.
It requires two distinct resolved directories and reports judged views,
unmeasured views, absent views, unsupported source rows and declared volume
refusals as separate counts. F-X003 writes a bounded monochrome stack
candidate directory and points that existing command at it. F-X021 writes
one Ocelli image for every current view with `compare produce` and binds
`--require-comparison` on the sprint profile and on pre-push. Colour
pixels are not scored here.

## The pins, and deviation D-11

`@cornerstonejs/core`, `@cornerstonejs/tools`, `@cornerstonejs/dicom-image-loader`,
`@cornerstonejs/metadata` and `@cornerstonejs/utils` are pinned at exactly
`5.8.2`, and `playwright` at exactly `1.62.1`. No caret and no tilde, for HLD
15.2's stated reason applied to the reference rather than to wgpu: **an oracle
that drifts is not an oracle.**

The pin is 5.8.2 and not Appendix B's v5.8.9, which does not exist. That is
deviation **D-11** and the reasoning is there, not repeated here.

The executable authority for that effective target is the exact dependency
set in `tools/oracle/package.json`. Three operational consumers repeat it.
`.claude/commands/parity.md` tells contributors what parity means. The
PREAMBLE in `scripts/gen_sprint_plan.py` supplies the target when bootstrapping
a sprint plan. `docs/sprints/SPRINT_PLAN.md` is the live, hand-curated plan and
has an independent lifecycle after F-X020. `tools/oracle/tests/pins_test.mjs`
reads all three files and requires both the exact `5.8.2` claim and the D-11
explanation. Historical HLD, deviation and release-diagnostic prose may still
name v5.8.9 while explaining why it is unavailable. It is not an operational
target.

`metadata` and `utils` are peer dependencies of `core`, so leaving them to
resolve themselves would leave part of the reference unpinned. The stack page's
import list is three names: `@cornerstonejs/core`,
`@cornerstonejs/dicom-image-loader` and `dicom-parser`. The volume page names a
fourth, `@cornerstonejs/metadata`, for one call: `addDicomPart10Instance`, which
records a member's bytes in the reference's own NATURALIZED store so its Image
Plane module is resolvable before the volume is built. That package was already
pinned and already reached the bundle, so the import adds no dependency.
`utils` arrives as a direct dependency of `core`, so all five reach the bundle
whether or not a page names them.

**`tools` is pinned and is never loaded.** Nothing in the harness imports it and
nothing peer-depends on it. It is pinned because D-11 pins the three
cornerstone3D packages together and because the parity surface is measured
against it, so `bin/ocelli.sh oracle` refuses a tree where any of the three has
moved. `@kitware/vtk.js`, `gl-matrix`, `d3-array` and `d3-interpolate` are
declared for the same reason: they are `tools`' peers.

Three more pins exist for reasons of their own.

- **`dicom-parser`**, at `1.8.21`. The page imports it directly, to read the
  sidecar's `attributes` block straight from the bytes independently of
  anything cornerstone3D resolved, and HLD section 11 makes that block
  load-bearing. It is also a dependency of `dicom-image-loader`, so it is
  inside the renderer as well as beside it, and one version is pinned for both
  uses. A drifting metadata reader is the same problem as a drifting
  renderer.
- **The four `@cornerstonejs/codec-*` packages.** Nothing imports them by name
  at run time, `build-page.mjs` resolves them to copy their `.wasm` binaries
  into the page, and those binaries decide the decoded pixels for every JPEG,
  JPEG-LS, JPEG 2000 and HTJ2K row. Leaving them to npm's hoisting would make
  the decoders a phantom dependency, which is the one kind hoisting can stop
  providing without warning.
- **`esbuild`.** Not part of the reference either. It is what turns the
  reference into a page a browser can load, and a bundler that changed the
  module graph between two runs would move the output for a reason nobody
  could see.

`@kitware/vtk.js` and `gl-matrix` are pinned twice over: they are `tools`'
peers and they are also direct dependencies of `core`. vtk.js is what
cornerstone3D v5 actually renders through, so of everything here it is the
package whose drift would move the most reference pixels.

`checkPins` in `run.mjs` enforces all of this at run time, over all sixteen
declared dependencies with no exceptions, and it enforces two lists against
each other as well: what the driver requires and what `package.json` declares.
A package in one and not the other is refused, so a pin cannot be recorded in a
place nothing reads.

Six of the sixteen expose no `./package.json` in their exports map, so their
version is found by resolving the package's main entry and walking up to the
`package.json` whose `name` matches. That entry sits in `dist/` or `src/`, so
the walk starts one level below the root and finds the manifest on its second
step. Measured today, each of those six has exactly one manifest, and it is
that root one.

**The name predicate is a guard rather than a workaround, and it is worth
keeping for a reason that is not yet load-bearing.** Nested `package.json`
files carrying nothing but `{"type": "module"}` do exist in this tree, in five
of the `@cornerstonejs/*` packages, and all five of those take the direct route
and never enter the walk. A walk that took the first manifest it met would read
`undefined` from one of them, and record it as an installed version, the day an
exports map changes and moves a package from one route to the other.
`tests/pins_test.mjs` builds that shape explicitly, so the predicate is
exercised before the tree needs it.

Absent is refused by `bin/ocelli.sh`, present at the wrong version is refused
by the driver, and neither is a warning.

## How the reference is driven

Playwright drives headless Chromium. The pages are **static**, built once per
run into a private temporary directory and served from loopback on an ephemeral port. Three kinds
of thing have to land there and each has a reason:

1. `app.js` and `volume.js`, the two bundles, beside `index.html` and
   `volume.html`.
2. `decodeImageFrameWorker.js`, under exactly that name, beside `app.js`.
   `@cornerstonejs/dicom-image-loader`'s `init` starts its decode worker with
   `new Worker(new URL('./decodeImageFrameWorker.js', import.meta.url))`.
3. The four codec `.wasm` binaries under `wasm/`, named the way the decoders
   ask `locateFile` for them. The page passes `wasmBasePath` to `init` so they
   are found by name rather than through the bare-specifier `new URL` the
   sources fall back to, which no bundler resolves.

An HTTP origin rather than `file://`, because a module worker from `file://` is
refused by the browser's origin rules.

**Two documents in two browser contexts, not two viewports in one.** The volume
pass could probably have shared the stack page's rendering engine, since
cornerstone3D 5.8.2 defaults to `renderingEngineMode: ContextPool` with
`webGlContextCount: 7`. "Probably" is not a property worth spending F-011's
schedule on while it is reading the stack frames this design must not move, so
the stack page is opened, used and CLOSED, and only then does the volume page
open. One browser at a time, and the stack render is provably the same program
it was.

**The corpus is not reachable through that server.** Bytes reach the page as an
argument to `page.evaluate`, base64 encoded, so no server in this harness can
read `corpus/data`.

Two Emscripten details are worth knowing before touching `build-page.mjs`. The
codec glue files are built for node as well as the browser and name node
builtins on a branch the browser never enters, so those specifiers resolve to
an empty module. `events` is the exception: `xmlbuilder2`, which vtk.js pulls
in, does `class ... extends EventEmitter` at module scope, and extending
`undefined` throws while the bundle is still evaluating. That one gets a small
real EventEmitter.

## SwiftShader, and why the reference does not move

Chromium is launched with `--use-gl=angle --use-angle=swiftshader
--enable-unsafe-swiftshader`, so rasterisation is software. The adapter string
is read back from the page through `WEBGL_debug_renderer_info` and recorded in
`run.json`, and the run **refuses to proceed** unless three things cornerstone3D
itself reports are true, plus one the browser reports. From cornerstone3D's own
`getRenderingCapabilities` and `getShouldUseCPURendering`: a software
rasteriser, a WebGL2 context, and its GPU rendering path rather than its CPU
fallback. From the browser: `window.devicePixelRatio` is exactly one, which is
what makes the viewport canvas the size `render-params.json` declares.
cornerstone3D has no opinion about that fourth one, and the refusal says so.
The choice is therefore checked rather than implied by a flag nobody reads.

All four refusals have been observed red: the adapter one by dropping
`--use-angle=swiftshader`, the WebGL2 one by adding `--disable-webgl2`, the
device pixel ratio one by launching at scale factor two, and the CPU path one
by forcing `useCPURendering`.

Decision D14 says to claim measured divergence and never bit-exact
reproducibility, and the counter-argument to freezing the reference is real:
the divergence a user sees is on their hardware. The answer is that the
reference is held still HERE and the measured divergence F-011 publishes is
Ocelli's own render on real hardware against this stable reference.

The recorded adapter on the machine this was built on:

```
ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (LLVM 10.0.0) (0x0000C0DE)), SwiftShader driver)
```

`run.json` also records `norm16`, `float` and `halfFloat` texture support,
because those decide how a 16-bit frame is carried to the GPU and a machine
that answered differently would render differently for a reason worth seeing.

## The render parameters are declared, not defaulted

A frame is a function of the window, the camera, the canvas size and the
interpolation, and the DICOM file carries only the first of those. So
`render-params.json` is committed and it decides every frame:

- canvas 512 by 512, fixed and square, so no row's aspect ratio decides the
  output size,
- background black,
- interpolation `NEAREST`, so no resampling smears a difference,
- camera `reset`, which is cornerstone3D's own fit. It is the only mode the
  page implements and the page refuses any other value rather than ignoring it,
  so the declared mode acts. The resulting camera is recorded per row rather
  than assumed,
- VOI from the file where the file has one, and from the declared per-modality
  default where it does not.

Resolution is `base`, then every rule in `rules` whose `match` holds, in file
order, later winning. A rule **replaces** a key wholesale rather than merging
into it, so a rule that sets `voi.source` to `none` cannot carry along the
base's explanation of why the file's own window is used. The rules that fired,
and the reason each exists, are recorded per row in the sidecar.

A rule matching on a key nobody reads, or setting one, is **refused** rather
than quietly matching nothing, and a unit test fails a rule that matches no row
in the committed manifest. `canvas` and `background` are deliberately not
settable by a rule at all: one viewport serves every row and is sized and
coloured once, so a per-row value would be published in the sidecar as a
parameter that produced the frame, having produced nothing.

**Ninety-one of the ninety-three rendered rows are smaller than the canvas
and are magnified into it. Two are not.** `real/dx_varepop/00000001.dcm` is
879 by 1168 and `real/us_cmb_crc/00000001.dcm` is 590 by 819, both larger than
512 in both dimensions, so both are fitted DOWN under `NEAREST`, which discards
source pixels. A per-modality tolerance written against a magnified frame does
not automatically hold for a decimated one, so `run.json` lists them under
`downsampled` rather than leaving F-011 to work it out from the sidecar.

**The scale it lists is per axis and follows the physical fit.**
`resetCamera` fits the image by its extent in millimetres, not by its pixel
count, so a frame with non-square pixels is scaled differently in each
direction and neither factor is `canvasWidth / columns`. `canvasScale` in
`src/params.mjs` derives both from the camera's own `parallelScale` and the
row and column spacing. `syntax/reference_mono12.dcm` is the worked case: 64 by
96 at spacing [0.5, 0.25] with `parallelScale` 16 gives 8 canvas pixels per
source pixel vertically and 4 horizontally, so the image fills the height and
384 of the 512 columns, and the frame's recorded `blackFraction` is 0.25
exactly. A pixel-count model would have answered 5.333 for both axes and
matched neither.

**A change to that file changes every reference frame.** Treat it the way HLD
25.1 treats a tolerance: a pull request with a rationale, reviewed like code.

`tools/oracle/volume-params.json` carries the same discipline for the volume
pass and is refused if it names any key `render-params.json` already owns, so
the canvas, the background, the interpolation and the VOI policy are declared
once and read from one place.

**Every rendered stack row carries `canvasPixelsPerSourcePixel` in its
sidecar**, not only the two the run lists under `downsampled`. The derivation
lives once, in `canvasScale`, and publishing it on every frame is what stops
F-011 writing a second copy of it in Rust. HLD section 18's rule about the LUT
chain existing exactly once is about arithmetic living in one place, and the
reasoning generalises.

### The VOI rule, and the one number in it

`tools/oracle/src/voi.mjs` is bundled into the page by `build-page.mjs` and is
imported under node by the unit tests, so the function the tests exercise is
the function the browser executes. Inside the page it is called once per row,
and its result both sets the viewport's window and fills the sidecar's, so the
rendered window and the recorded window are one value rather than two that
happen to agree.

The declared CT default is the soft-tissue window, centre 40 and width 400.
Everything else falls to a `full-range` rule that derives the window from the
image's own minimum and maximum. PS3.3 C.11.2.1.2 places the LINEAR window's
lower edge at `c - 0.5 - (w - 1) / 2` and its upper at `c - 0.5 + (w - 1) / 2`,
so

```
w = max - min + 1
c = (max + min + 1) / 2
```

puts the lower edge exactly at `min` and the upper exactly at `max`. No stored
value clips and none of the display range is wasted.

A constant image answers `w = 1`. That is the smallest width C.11.2.1.2 allows
and it is also degenerate, because `w' = w - 1` is then zero. Nothing clamps it
to hide that: a constant image has no window that shows anything, and the
uniform frame it produces is refused by the read-back guard, which is where a
frame that shows nothing belongs. `max < min` is not a range at all and is
refused outright.

**The minimum width is per function, not shared.** C.11.2.1.2 requires
`w >= 1` for LINEAR because it divides by `w - 1`. C.11.2.1.3.1 (SIGMOID) and
C.11.2.1.3.2 (LINEAR_EXACT) require only `w > 0` because they divide by `w`.
One constant shared between them would be the same class of defect as one
branch shared between them, and the difference between LINEAR and LINEAR_EXACT
is a half and a one.

**One helper divergence between that rule and the reference, reached by
F-X012.**
cornerstone3D 5.8.2's `toLowHighRange` applies LINEAR's `(w - 1) / 2` to
`SAMPLED_SIGMOID` as well, so a file declaring SIGMOID with a width between 0
and 1 is accepted here, correctly under C.11.2.1.3.1, while that helper returns
an inverted range. The new synthetic row reaches it: width 0.5 at centre 40
returns lower 39.75 and upper 39.25, so lower exceeds upper by 0.5.

The approved F-X012 plan expected that helper result to invert the presented
pixels. The viewport stays monotonic. It does not follow the file width.
`toWindowLevel` rebuilds the inverted helper range as width 1.5 at centre 40,
and the rendered codes follow that recovered window. At modality 39.5 the
code is 53, not the PS3.3 value 5. The centre code is 127 where nearest of
127.5 is 128, and one shoulder is 239 where the continuous value is 238.433.
Both are one code. The frame digest is
`03da6fdededcadf69d33416c37ec80bd5a32c3ded31cf685bc122eda16155aea`.
The presented window for a file width in `(0, 1)` is that recovery, and the
DICOM formula then runs unchanged. A width of at least one is not on this path.

F-014 makes this row the worked permanent quirk capture. The record in
`corpus/quirks.json` names the focused comparator test as its executable
regression and binds it to the synthetic recipe, manifest row, PS3.3 fixture
and three observed mutations. The tier-independent `quirks` gate validates
the source and literal links in the CI floor without pretending a GPU
comparison ran there. The non-floor `quirk-mutations` gate executes its three
checker-owned edits in the CI corpus-tooling job, binds the regression command
to the attribution mutation and requires every fixed boundary to go red for
the recorded reason. The full oracle and corpus gates
remain the local proof that the named generated bytes reach decode,
presentation, readback and comparison under deviation D-04.

**Neither the CT default nor the full-range rule is reached by the corpus as it
stands.** Eighty-six of the ninety-three rendered rows carry their own window
and seven are colour, so both fallback branches are exercised by the unit tests
alone. They are not dead code, they are the declared answer for a file that
arrives without a window, and the tests are what keep them honest until one
does.

Centre and width are converted to a `voiRange` by cornerstone3D's own
`utilities.windowLevel.toLowHighRange`, so no arithmetic of ours enters the
reference.

The VOI a file asks for is read from the top-level tags first and from
cornerstone3D's `voiLutModule` second, and which of the two answered is
recorded as `voi.origin` in the sidecar. The second source exists for
`synthetic/ct_multiframe_perframe.dcm`, whose window lives in per-frame
functional groups (PS3.3 C.7.6.16.2.10) and not at the top level at all.

It is NOT read from the loaded image's `voiLUTFunction`. In cornerstone3D
5.8.2, `createImage.js` computes that as
`(voiLutModule.voiLUTFunction?.length && voiLutModule.voiLUTFunction[0])`,
which indexes a **string** and yields `"L"` for a file saying `"LINEAR"`.
Feeding that back into the reference's own `toLowHighRange` throws `Invalid VOI
LUT function`. Recorded here because the next person to reach for that field
should know before they lose an afternoon.

## The eight boundaries

| Boundary | Where | What fails it |
|----------|-------|---------------|
| reached | `run.mjs` | a manifest row the loop never attempted |
| decoded | `page/app.mjs` | the image load rejected, or resolved with no image |
| presented | `page/app.mjs` | cornerstone3D's own `IMAGE_RENDERED` did not fire inside 30 seconds, or the viewport is showing another row's image |
| read back | `page/app.mjs` | the canvas is not the declared size, or the frame is one value |
| volume-loaded | `page/volume.mjs` | a member did not parse, the volume did not build, `IMAGE_VOLUME_LOADING_COMPLETED` did not fire inside the declared timeout, the slice count is not the member count, the sorted image ids are not a permutation of the members, or the z profile is not the declared ramp |
| volume-geometry | `run.mjs` | the harness's own reading of the series geometry disagrees with `volume-truth.json`, or the reference diverges from it with nothing declared, or a declared divergence did not occur |
| reformat-presented | `page/volume.mjs` | the orientation or the blend mode is one the page does not implement, or `IMAGE_RENDERED` did not fire for that orientation |
| reformat-read-back | `page/volume.mjs` | the canvas is not the declared size, the reformat is one value, or it is still the sentinel |

The first four are the stack pass's. The last four are the volume pass's, and
the first of those exists because a volume has a degeneracy the stack path has
no analogue for.

**The volume four are listed in the order a reader thinks about them and not in
the order they run.** `volume-geometry` is the DRIVER's, so it runs LAST, after
the page has presented and read back every orientation of the subject. That
ordering has one consequence worth stating rather than deriving: a subject
refused at `volume-geometry` has already rendered its reformats, and none of
them is reference output. So `reformatsPresented`, `reformatsReadBack` and
`reformatsWritten` all count only the frames of subjects that survived every
boundary, and what a refused subject reached is recorded on that subject in
`volumes[]` instead. An accounting identity ties all three to
`volumesBuilt * orientations`, and it is written over the trio rather than over
one of them, because the first version watched `reformatsWritten` alone and the
other two were free to count the declared total instead. They did.

Three things about the first four are load-bearing.

**Presented waits on the event, never on a sleep.** A fixed sleep is the exact
shape this defect class takes, and a timeout here is a failure rather than a
retry. The viewport's current image id is also checked against the row's, so a
frame left over from the previous row cannot satisfy it.

**Read back checks for degeneracy.** A blank canvas reads back perfectly. The
viewport canvas is also painted a sentinel magenta immediately before
`render()`, so a frame that comes back still sentinel says specifically that
`IMAGE_RENDERED` fired without anything reaching the canvas.

**The frame is hashed twice**, once in the page before it is base64 encoded out
of the browser and once by the driver over what arrived, and a mismatch is
refused. A truncation between the two would leave F-011 comparing against a
frame nobody rendered.

Each of the four has been observed red by fault injection, and the injections
are kept rather than described: `node tools/oracle/run.mjs --inject <name>`, or
`tools/oracle/tests/faults.mjs` for every one at once, which the oracle gate
runs. A guard nobody has watched fail is not a guard.

The catalogue is `tools/oracle/src/faults.mjs` and it is the authority. This
table is the same list in prose, and where the two disagree the code is right.
Some entries aim at a boundary's own check and some at a refusal inside one
that no other fault reaches. Every refusal in `page/app.mjs` is reached by one
of them.

| Fault | Boundary | What it breaks |
|-------|----------|----------------|
| `drop-row` | reached | the driver's own loop skips a row |
| `truncate` | decoded | the row's bytes are cut to 256 |
| `reject-syntax` | decoded | the Transfer Syntax UID becomes one no decoder claims |
| `no-render-event` | presented | the page never calls `render()` |
| `no-stack` | presented | the row never reaches the viewport |
| `stack-throws` | presented | `setStack` rejects |
| `bad-interpolation` | presented | an interpolation resolved from `Object.prototype` |
| `bad-camera` | presented | a camera mode the page does not implement |
| `stale-frame` | read back | the page fires `IMAGE_RENDERED` without drawing |
| `uniform-canvas` | read back | the frame is overwritten with one value |
| `wrong-canvas-size` | read back | the frame is read back against a size nobody declared |
| `bad-voi-source` | internal | an unexpected throw inside the page |
| `volume-member-unparseable` | volume-loaded | one member's bytes are cut to 256 |
| `no-volume-load-event` | volume-loaded | the page creates the volume and never calls `load()` |
| `volume-short-load` | volume-loaded | one member is dropped, so the slice count and the member count disagree |
| `volume-repeat-slice` | volume-loaded | one member is replaced by a copy of another, so the count is right and the membership is not |
| `volume-z-profile` | volume-loaded | one slice of the assembled volume carries another slice's value |
| `volume-geometry-drift` | volume-geometry | a projected position is moved 2e-6 mm, which is over HLD 25.1's 1e-6 mm |
| `bad-orientation` | reformat-presented | an orientation resolved from `Object.prototype` |
| `no-reformat-render-event` | reformat-presented | the volume viewport never calls `render()` |
| `reformat-stale-frame` | reformat-read-back | the page fires `IMAGE_RENDERED` without drawing the reformat |
| `reformat-uniform-canvas` | reformat-read-back | the reformat is overwritten with one value |
| `wrong-reformat-canvas-size` | reformat-read-back | the reformat is read back against a size nobody declared |

**The eleven volume faults select a whole series directory**, which the runner
needed no change for because `--rows` was already a substring. They use
`synthetic/ct_series_uniform/`, which is one complete subject and the smallest
one, so a volume fault costs one build of ten 20 by 12 slices. `SUBJECT`, the
row the twelve stack faults use, touches no series row at all, so those runs
select no complete subject and no partial one either, and `run.json` records
`checks.volumePass` false rather than leaving a skipped pass indistinguishable
from a pass that happened.

**Their hooks have different names from the stack pass's, and that is
load-bearing.** `mutateBytes`, `mutateParams` and `pageFault` are read by the
stack `renderPass`, so a volume fault carrying one would fire on the first of
the ten rows it selects, leave the run red at a STACK boundary, and prove
nothing about the guard it was aimed at. `mutateMemberBytes`,
`mutateVolumeRequest`, `mutateVolumeResult` and `pageVolumeFault` are read only
by the volume pass, so the ten stack frames come out normally and the failure is
where the fault claims it is.

`volume-geometry-drift` is the one worth explaining. It perturbs the member
position in the RESULT rather than in the file, because the geometry the driver
measures comes from the attributes `page/app.mjs` read during the stack pass,
and perturbing the file would break that pass first. The perturbation is 2e-6
mm specifically, which is just over HLD 25.1's 1e-6, and `tests/volume_test.mjs`
shows 5e-7 passing. A fault at 1 mm would have gone red against any tolerance at
all, including none.

`stack-throws` says **presented** and not decoded, which was wrong here for
several rounds. By the time `setStack` runs, the image has loaded and
`stage.decoded` is already true, so a row counted in `decoded` cannot also have
failed there, and `unsupported.json` matches entries on the boundary name.

`stale-frame` is the one that exercises the sentinel specifically. Without it
the sentinel branch would be present, authoritative-looking and never reached,
which is the defect class it was written to catch.

**`no-stack` is the important one.** It aims at the check that the viewport is
showing THIS row's image and not the previous row's, which is the
quietly-wrong-pixel class this project names as its dangerous defect: a frame
from the wrong row reads back perfectly and hashes stably under the right row's
name. `bad-interpolation` and `bad-camera` aim at the two declared parameters
the page refuses rather than ignores, and `bad-interpolation` uses
`constructor` specifically, because `InterpolationType` is a numeric enum on
`Object.prototype` and a guard that looked the string up rather than checking
the name would accept it. `bad-voi-source` is the only one that proves an
unexpected throw inside the page arrives as a boundary rather than as a
Playwright evaluation error, which is why its boundary is `internal` and not
one of the four.

The catalogue lives in `src/faults.mjs` rather than in `tests/`, because two
entries mutate the bytes the driver sends, four mutate the render parameters
and one changes the driver's loop, so the declarations are production data.
`tests/faults.mjs` is only the runner. The cost is one extra browser launch per
fault on every oracle gate, and it buys a re-runnable proof rather than a note
saying somebody once watched them fail.

**The fault catalogue has a second reader, and it adopts rather than copies.**
`scripts/guards/census.py`, the repository guard census described in
`docs/lld/guards.md`, needs to know that this harness's refusals are watched.
Re-declaring the same faults there would be the same defect as a second copy of
the LUT chain, except that it would only run where nobody looks, so the census
verifies the real file instead and re-declares none of it. It checks that
`src/faults.mjs` declares faults at all, that each one carries the message
fragment proving its run went red at its own boundary, and that `run.mjs` still
reaches `tests/faults.mjs`, which is what makes the `oracle` gate replay them.
The declared count is a ratchet recorded in `ci/guard-probe-budget.json`, so
the catalogue may grow and a silent shrink fails the `guards` gate. The census
also owns `run.mjs`'s own refusals, which no injected fault reaches, against
the argument, path and pin suites. It never launches a browser, so it proves
the adoption is still wired and not that the faults fired. Only
`bin/ocelli.sh gate oracle` does that.

## Applicability is discovered and recorded, never skipped

Every row is attempted. A row that fails is checked against `unsupported.json`,
which is committed, and an entry has to match the row's transfer syntax, the
boundary, the row's own path, and a fragment of the error the reference
produced. Strict in both directions:

- a failure no entry describes fails the run, so the file cannot grow into a
  list of excuses,
- a row an entry claims that then succeeds fails the run, so a stale claim
  cannot read as a known limit and hide a coverage gain.

That is the difference between an oracle that knows which rows it covers and
one that reports rows it never rendered.

### What cornerstone3D 5.8.2 could not render, measured

The rows below. Every one is in `unsupported.json` with the full reasoning.

- **`synthetic/us_ybr_full_422.dcm`**, uncompressed YBR_FULL_422. PS3.3
  C.7.6.3.1.2 subsamples chroma two to one horizontally, so the frame is
  `Rows * Columns * 2` bytes and not `Rows * Columns * SamplesPerPixel`.
  Measured on the file: 480 bytes where the naive size is 720. cornerstone3D
  sizes the texture the naive way, the browser refuses the short upload, and
  the frame reads back blank. **The load resolves**, so this fails at read back
  and not at decode. Without the degeneracy check the run would have written a
  stable digest for a blank frame and called the row covered.
- **`syntax/deflated_explicit_vr_le.dcm`**, Deflated Explicit VR Little Endian.
  The default `loadImageFromNaturalizedMetadata` path does not inflate before
  parsing, so it reads compressed bytes as a data set and throws on a garbage
  length. The package does carry an inflater, but only the deprecated
  `useLegacyMetadataProvider` path reaches it. The harness runs the default,
  because the default is what a cornerstone3D 5.8.2 user gets and is therefore
  what the reference is.
- **The five `syntax/jpegxl_*.dcm` rows**, JPEG XL Lossless, JPEG XL JPEG
  Recompression and JPEG XL. `dicom-image-loader` 5.8.2 carries no JPEG XL
  codec and its `dist` names none of the three UIDs, which is fact 12 of the
  F-229 design plan. Each load rejects at decode with `No decoder for transfer
  syntax` and the UID. The three entries, one per syntax, carry the error as
  `--report-unsupported` printed it.

**This does not answer Appendix A gates A1 or A2, and it is worth being exact
about why.** A1 asks whether HTJ2K decodes correctly "in openjp2 under wasm32,
bit-exact against OpenJPH", and A2 asks what the JPEG-LS answer is, "CharLS
bridge, self-compiled CharLS, or a young pure-Rust crate". Both are questions
about Ocelli's own codec build, which does not exist yet. What this half of the
harness gives them is the other half of the measurement: all three HTJ2K rows
and all three JPEG-LS rows decode, present and read back through the reference,
so there are reference frames for those six rows to be compared against once
there is something to compare.

**F-X006 answered them, and the answers are in `docs/spikes/`.**
`A1-htj2k-openjp2.md` records `Fail`, because `openjp2` 0.6.1 does not link for
`wasm32-unknown-unknown` and traps on every codestream once forced to, HTJ2K and
JPEG 2000 Part 1 alike. `A1-htj2k-route.md` records F-X013's replacement
measurement and recommends `openjph-core` 0.1.0 for E2.6's production design.
The two lossless syntaxes are exact on native and wasm. The irreversible row
is identical across those targets and differs from OpenJPH 0.31.0 by one at 41
of 6,144 samples. HTJ2K still has no registered Ocelli decoder, because F-X013
is evidence and not production activation.
`A2-jpeg-ls.md` records `Pure Rust`, `pure_jpegls` 2.0.0 on every target. Read
those beside this paragraph rather than in place of it: **neither answer moves a
reference frame here.** The oracle decodes those six rows with the four
`@cornerstonejs/codec-*` binaries listed above, so it is unaffected by which
decoder Ocelli picks,
which is the property that lets the reference judge the decoder rather than
share its fate.

## Output, and why none of it is committed

**The output directory holds one complete run that passed every boundary, or
it holds nothing.** That is arranged from both ends. `prepareOutput` empties it
before the pins are checked and before the first row is read, so everything
that aborts early leaves nothing behind. The two checks that can only run after
the frames exist, the pydicom cross-read and the fault self test, record a
failure rather than throwing, and the single failure path discards the
directory again. `run.json` therefore carries no `ok` field: the file exists
only for a run that passed, and a field that could say only one thing would be
one more thing to keep true.

It will not empty a directory it did not write. `--rows` requires `--out`, so
an operator types a directory name on the normal path, and a non-empty
directory with no `run.json` in it is refused rather than deleted. So is an
`--out` that turns out to be a file, named as such, rather than swallowed as
"nothing there yet" and surfacing much later as an unexplained `EEXIST`.
`tests/output_test.mjs` covers all five cases.

Per row into ignored `tools/oracle/out/`:

- `<id>.raw`, the RGBA8 bytes the PNG encoder never touched. **The comparator
  reads these and never the PNG**, because the PNG encoder is a second
  transformation and comparing its output would measure it.
- `<id>.png`, for a human looking at a divergence.
- `<id>.json`, the sidecar.

Once per run, `run.json`: the manifest digest, the digests of
`render-params.json`, `unsupported.json`, `volume-params.json` and
`volume-truth.json`, the installed versions of all sixteen pinned packages, the
page's own environment, the host, the counts under `boundaries`, covering the
eight boundaries of both passes rather than the stack pass's four, the
determinism result, and a digest per row.

It also records **which checks ran**, under `checks`. The `--no-*` flags are
development aids and the gate passes none of them, but a record that did not
say so would look identical whether they were passed or not, and `partial` is
in the file for exactly the same reason.

`<id>` is the manifest path with `/` replaced by `__` and `.dcm` dropped, so
the three files for a row always sit beside each other and no two rows collide.

**Nothing under `out/` is ever committed**, and the reason is the project's
first rule rather than tidiness. A reference frame of a real corpus row is a
rendered picture of patient data and every real row carries
`burned-in-unchecked`, because HLD story E22.3 is not built. The pre-commit
hook refuses staged DICOM by magic bytes and would not refuse a PNG, so
`scripts/staged_content_check.py` refuses anything under `tools/oracle/out/` by
path. `.gitignore` covers it too, and that is not enough on its own because
`git add -f` exists.

### The sidecar carries two readings of the same metadata

HLD section 11 diffs metadata alongside pixels "because a wrong rescale slope
can still produce a plausible image". So the sidecar carries:

- `attributes`, read straight from the bytes by `dicom-parser` in the page,
  independently of the render path,
- `cornerstoneMetadata`, the modules the reference itself resolved and used.

Two readings on purpose. A sidecar that only transcribed the reference's own
reading could not show the reference reading a file wrong, which is exactly
what happened with YBR_FULL_422 and with `voiLUTFunction`.

`attributes` is then cross-read a third time by `check_sidecars.py` under
pydicom, over every sidecar, plus `metadata-truth.json` for every row in
its `entries` object, whose values are known by construction from
`scripts/corpus_synth.py` and PS3.3. The truth file is required to ASSERT every
photometric interpretation and both values of Pixel Representation that the
corpus's sidecars carry, and the checker fails if that stops being true.
Asserting, not merely naming: a row can sit in the file with five assertions,
none of them about photometric interpretation, and a check that only asked
which rows were named would call that value covered.

The same file is the Rust comparator's metadata and display truth. The existing
`volume-truth.json` remains the sole owner of series geometry. Each resolved
field binds its declared scope to an exact pointer in the sidecar's
`metadataSources` block. That block is derived from dicom-parser's raw sequence
structure with per-frame values taking precedence over shared values, then
top-level values. Arrays retain order. Missing differs from explicit null,
null differs from an empty array, signed zero remains distinct, and non-finite
JSON numbers are refused. The file also carries four literal PS3.3 C.11
display values and oblique non-square geometry samples. No second LUT evaluator
exists in the harness.

`cornerstoneMetadata` is checked too, from that same truth file on two rows,
and one of them is the whole point. `synthetic/ct_multiframe_perframe.dcm`
carries its rescale and its
window only in the per-frame functional groups (PS3.3 C.7.6.16), so the
independent top-level read correctly reports absent, both readers agree on
absent, and the values that actually drove the render would be verified by
nothing. Slope 1 and intercept -1024 for frame 0 are asserted against the
generator's own constants instead.

`attributes.presentationLutShape` is read independently with the other pixel
attributes. `synthetic/ct_unsigned_16.dcm` positively declares `INVERSE`, and a
standing mutation changes it to `IDENTITY`. The per-frame modality and VOI
modules and the shared pixel measures are copied into the sidecar without
flattening their array shapes, so the browser fixture proves that the values
which drove the frame crossed the boundary intact.

Real corpus rows report a mismatched attribute by name only and never by value,
following `corpus_check.py`'s convention.

## Determinism, measured and bounded

Every gate run renders the corpus twice. The stack and reformat passes
each use the same browser and page for their own repeat, and the gate
requires identical digests. That establishes stability on the browser
build and machine that ran it. The `run.json` record includes the host,
installed package pins, and the observed Chromium build, user agent, and
rendering capabilities of both pages.

For an independent reference experiment, run the complete oracle on each
physical machine with its own Chromium build. Both machines use the same
manifest, render parameters, unsupported register, and reference packages and page assets.
To select a different Chromium executable, use
`bin/ocelli.sh oracle --out PATH --chromium-executable CHROMIUM`.
Use a new ignored directory under an existing parent outside the standing
oracle output. The alternate executable also runs the corresponding fault
checks. The capture hashes the same declaration bytes used for rendering
and serves its own page build. Compare
the two bundles with the reference determinism command in
`docs/lld/comparator.md`. Record physical-host provenance separately.
F-X011 owns the measured result from the two physical hosts.

Decoding runs on **one** web worker, so decode order is fixed, and the image
cache is purged between rows, so eviction order cannot differ between the two
passes.

## Covered is not the same as measured

A frame can pass all four boundaries and still say very little. The synthetic
transfer-syntax rows are full-range ramps that declare a soft-tissue CT window,
so most of the ramp clips to white: `syntax/reference_mono12.dcm` comes back
25% black and 71% white, and a codec error in the clipped values would not show
in a pixel diff.

That is not a failure. The frame is exactly what the file asks for, and the
plan's rule is that the file's own window wins. So the run **counts and names**
these rows instead: any frame over `informationFloor.extremeFractionWarnAbove`
black and white together is listed in `run.json` under `lowInformation` and
noted on stdout. Sixteen of the ninety-three rendered rows are on that list:
every rendered `syntax/` row whose content is a mono16 ramp, which is fifteen
of them, plus `synthetic/ct_unsigned_16.dcm`, which is a 16-bit ramp under the
same CT window. (`syntax/` holds twenty-four rows. Fifteen of its mono16 rows
are rendered and on this list. Three more mono16 rows are not rendered at all,
`deflated_explicit_vr_le` and the two JPEG XL monochrome rows, and its other
six rows are colour.) F-011 should weight them accordingly, and the
fuller fix is either a declared category rule here or a corrected declared
window in `scripts/corpus_synth.py`. Both are later stories, and neither should
be done by accident.

The two rows fitted DOWN into the canvas are the same kind of fact and are
counted the same way, under `downsampled`. Neither list fails a run. Both exist
so that "the row was covered" cannot be read as "the row was measured".

## Stack and volume, and what each covers

HLD section 28 says the goal of the **first two weeks** is to diff one windowed
2D image. That is a statement of ordering rather than of scope, and F-010 was
written inside it: every reference frame it produced is a **stack** render of
one frame of one instance. F-X007 adds the volume pass.

The accounting is worth keeping written down. **Sixty-two manifest rows carry
the `series` category token**: ten under `synthetic/ct_series_uniform/`, ten
under `synthetic/ct_series_nonuniform/`, twenty-seven under `real/ct_cmb_mml`
and fifteen under `real/mr_eay131`. The other two real directories are single
instances and carry no such token. `tests/volume_test.mjs` asserts that
arithmetic against the committed manifest, so it goes red rather than stale.

All sixty-two are rendered **twice over**, once as independent stacks and once
as members of a volume, and the two answer different questions. The stack frame
of `slice_007` says what that instance's pixels look like. The volume says where
it sits, which is the question the twenty synthetic spacing rows were written to
ask and which nothing asked until this pass existed.

**Four subjects, three orientations each, so twelve reformats are DECLARED
and nine are written.** `real/ct_cmb_mml` is refused as declared, and a refused
subject writes no frame. `run.json` carries both numbers under
`reformatsDeclared` and `reformatsWritten`, which is why they have separate
names.

| Subject id | Directory | Members | Truth |
|---|---|---|---|
| `volume__synthetic__ct_series_uniform` | `synthetic/ct_series_uniform` | 10 | hand-computed |
| `volume__synthetic__ct_series_nonuniform` | `synthetic/ct_series_nonuniform` | 10 | hand-computed |
| `volume__real__ct_cmb_mml` | `real/ct_cmb_mml` | 27 | measured, not judged |
| `volume__real__mr_eay131` | `real/mr_eay131` | 15 | measured, not judged |

What is still undone is named rather than left to be inferred. The **`wadouri:`
branch** of the reference's spacing calculation is never taken here, because
this harness's image ids are `dicomfile:`. That branch is coarser still: it
computes the spacing from the first and middle slices only, over
`floor(N / 2)`, and `sortImageIdsAndGetSpacing.js:38` does not sort at all, it
keeps the caller's order. On our non-uniform series it never even looks at slice
7, so it also answers 2.5. A DICOMweb deployment would meet that path and this
harness does not, and covering it is worth its own story.

## The volume subjects are declared, not discovered

`tools/oracle/volume-params.json` is committed and it declares the subjects and
the parameters of the volume pass. Resolution follows one rule a reader already
holds from `render-params.json`, and the two files do not overlap: `canvas`,
`background`, `interpolation` and the VOI policy are declared THERE and read
from there, and `src/volume.mjs` refuses a `volume-params.json` that names any
key `render-params.json` already owns.

Strict in both directions, in the manner `unsupported.json` sets:

- every declared member must be a manifest row, and the run refuses one that is
  not,
- every manifest row carrying the `series` category token must belong to exactly
  one declared subject, so the file cannot quietly stop covering a directory
  somebody adds,
- a subject is attempted only when **every** member is in the selected rows. A
  partially selected subject is **refused by name** rather than skipped, so
  `--rows synthetic/ct_series_uniform/slice_000.dcm` says what it did rather
  than producing no volumes and reporting success.

**The volume timeout is declared here with its reason** rather than inheriting
the stack pass's `RENDER_TIMEOUT_MS`. A volume load is a different unit of work
from a single frame: `real/ct_cmb_mml` is twenty-seven full-resolution CT
instances decoded and assembled under SwiftShader, which is the slowest thing
this harness attempts. Five minutes, and a timeout is a failure and never a
retry. A subject that cannot complete is declared and named with its reason,
never silently dropped.

Three orientations, `AXIAL`, `SAGITTAL` and `CORONAL`, and the reason is
specific rather than completionist. `constants/mprCameraValues.js` fixes those
three in patient LPS axes, and the two synthetic series are **oblique**, with
slice normal `(-0.6, 0.8, 0)` lying in the patient XY plane. So none of the
three is the acquisition plane and all three cut across the slice normal. The
page refuses any other orientation rather than passing it through, including
the five the enum names and it does not implement.

## The harness measures the geometry itself

`tools/oracle/src/geometry.mjs` computes each subject's geometry from the
member attributes `page/app.mjs` read straight from the bytes with
`dicom-parser` during the stack pass. **It never reads a cornerstone3D module.**
This is the same second opinion the sidecar already carries for pixel metadata,
applied to geometry, and it exists for the same reason: a harness that
transcribed the reference's own answer could not show the reference getting a
series wrong, which is exactly the case below.

Everything it computes is `World` in HLD section 16's sense, DICOM patient
coordinates, LPS, millimetres. Two derivations are the ones to check against
PS3.3 rather than against the comment above them, because both have a plausible
wrong form.

**Through-plane spacing comes from projected `ImagePositionPatient`.** Each
member's position is projected onto the cross product of the two direction
cosines, and the gaps are the differences between consecutive projections after
sorting. Never `SpacingBetweenSlices` (0018,0088), which is Type 3 and
frequently wrong, and never `SliceThickness` (0018,0050), which is Type 2 and
describes the slab rather than the step. `scripts/corpus_synth.py`'s
`case_series` omits (0018,0088) deliberately and gives both series a (0018,0050)
of 2.5, so a reader that took either tag would answer 2.5 for a series whose
gaps are 2.5, 3.75 and 1.25. `check_sidecars.py` asserts both of those facts
about the files under pydicom.

**`PixelSpacing[0]` multiplies the COLUMN direction cosine.** PS3.3 C.7.6.2.1.1
gives Pixel Spacing as `[between rows, between columns]`, and advancing one row
moves along the column direction cosine, which is the second triplet of
(0020,0037). Getting that index the other way round is the transposition the
corpus's deliberately non-square `[0.5, 0.25]` exists to catch, and
`tests/geometry_test.mjs` asserts it by hand rather than describing it:

```
IOP        = [0.8, 0.6, 0.0,  0.0, 0.0, -1.0]
row        = (0.8, 0.6,  0.0)
col        = (0.0, 0.0, -1.0)
normal     = row x col = (-0.6, 0.8, 0.0),  |normal| = 1 exactly

rowStep    = PixelSpacing[0] * col = 0.5  * (0, 0, -1)     = ( 0.0,  0.0, -0.5)
columnStep = PixelSpacing[1] * row = 0.25 * (0.8, 0.6, 0)  = ( 0.2,  0.15, 0.0)
sliceStep  = meanGap        * normal = 2.5 * (-0.6, 0.8, 0) = (-1.5,  2.0, 0.0)
```

The slice step is the MEAN gap, which is what an averaging builder uses, and it
is recorded under a name that says it is a step so a reader can see that on a
non-uniform series no interior slice sits where it says. On both corpus series
the mean and the median are exactly 2.5, so neither the corpus nor a fixture
built from it can tell a mean from a median. Measured: swapping `meanGapMm` for
the median left the whole geometry suite green. `tests/geometry_test.mjs`
therefore asserts the choice on a four-slice series where the two differ, which
the corpus does not contain and does not need to.

**A finding for the story that builds the volume, recorded here rather than
raised as a deviation.** HLD section 19 declares `spacing: [f64; 3]` in
millimetres and `origin` as "IPP of the first slice", and says nothing about how
the through-plane element is derived: nothing about `SpacingBetweenSlices`,
nothing about `SliceThickness`, and nothing about non-uniform spacing. A grep of
`docs/hld/` finds no mention of any of them outside `DEVIATIONS.md`. The rule is
correct and it comes from PS3.3 C.7.6.2.1.1, which is what this module cites at
the site. Its normative status matters to the volume builder rather than
to a reference-render harness, so it is written down here as evidence rather
than asserted, and a deviation row proposing it was considered and declined in
S03's design round. That record is kept in `.claude/plans/F-X007-design.md`
under `## Open questions` so the next person does not propose it again from
scratch.

## What cornerstone3D 5.8.2 does with a non-uniform series

**It averages, silently, with no tolerance, no warning and no error.** This
sits beside the SIGMOID divergence recorded above, because the two are the same
kind of fact: a measured property of the pinned reference, attributed to a side,
recorded so F-011 does not chase it as an Ocelli defect.

`utilities/calculateSpacingBetweenImageIds.js`, the `!usingWadoUri` branch,
computes

```
spacing = |d_last - d_first| / (numImages - 1)
```

from the ENDPOINTS ONLY. The intermediate distances telescope out, so it is the
arithmetic mean of the N-1 gaps. It is not the first gap, not the median, not
the minimum, and **no individual gap is ever compared with any other**. The
distances themselves come from `ImagePositionPatient` projected onto the cross
product of the two direction cosines, which is the one thing it gets right, and
`SliceThickness` and `SpacingBetweenSlices` are read only on two dead-end
branches. So the failure mode is not the obvious one. It uses the projected IPP
correctly and then discards every interior gap.

There is nothing to apply a tolerance to. The only spacing-related throw in the
file is for absent metadata, and its three `console.debug` calls are gated
behind `strictZSpacingForVolumeViewport`, which `init.js` defaults to `true`, so
on a default init even that branch is dead. `isValidVolume`, the only "is this
series a volume" gate in 5.8.2, reads `imagePositionPatient` nowhere in the
file.

`generateVolumePropsFromImageIds` then turns the averaged number into a uniform
grid by relabelling. Slice k is written into frame slot k by its ordinal
position in the sorted array, never by its physical position, so a displaced
slice is not interpolated into place. That same function is worth noticing for
the opposite reason: it maps `PixelSpacing[1]` onto x and `PixelSpacing[0]` onto
y, which is PS3.3 C.7.6.2.1.1 applied correctly. **cornerstone3D 5.8.2 gets the
in-plane index right and the through-plane one wrong.**

**The consequence, measured.** `scripts/corpus_synth.py` displaces slice 7 of
the non-uniform series by half a gap, so the gaps become 2.5 six times, then
3.75, 1.25, 2.5. The displacement cancels out of the endpoint difference, so
`|22.5 - 0| / 9` is 2.5 for **both** series, and so is the median, and
`SliceThickness` is 2.5 on every slice of both. Only an examination of the
individual gaps separates them. The reference therefore resolves the same
origin, the same direction, the same dimensions `[20, 12, 10]` and the same
spacing `[0.25, 0.5, 2.5]` for both, and `case_series` writes byte-identical
pixel content per slice index into both.

**So the two series are predicted to render to bit-identical reformats, and the
run checks that rather than assuming it.** `volume-truth.json` declares the pair
under `framePairs`, and the run compares the three orientation digests. Measured
on the machine this was built on, and identical across two determinism passes:

```
volume__synthetic__ct_series_uniform      AXIAL 28e181505dd2  SAGITTAL 71197af38345  CORONAL 5defc7573a75
volume__synthetic__ct_series_nonuniform   AXIAL 28e181505dd2  SAGITTAL 71197af38345  CORONAL 5defc7573a75
```

Three pairs of equal digests. Recording the divergence that way is a stronger
and cheaper claim than recording it as a sentence, and if cornerstone3D ever
stops averaging it goes red and names the orientation.

**The reference's behaviour is not a refusal, so the oracle cannot use it to
prove ours is right.** The ground truth comes from PS3.3 and from the
generator's construction instead. And **this story asserts nothing about what
Ocelli should do with a non-uniform series.** No HLD section states a refusal
policy, a threshold, or what a caller sees. `volume-truth.json` writes `uniform: false` and the measured
deviation and writes no Ocelli verdict. What F-X007 delivers is the reference
output that makes that decision checkable.

## `volume-truth.json`, and the two directions it is strict in

The hand-computed ground truth per subject, citing PS3.3 C.7.6.2.1.1 and
`scripts/corpus_synth.py`, plus the recorded fact of where 5.8.2 disagrees with
it. Every declared subject has an entry and every entry names a declared
subject, so the file cannot quietly stop covering one.

- **The harness's own `measuredGeometry` must match the declared truth within
  HLD 25.1's 1e-6 mm**, and a mismatch fails the run. That is what makes
  `geometry.mjs` a tested instrument rather than a source of numbers nobody
  checked.
- **A declared `referenceDivergence` that does not occur fails the run**, and a
  reference that diverges from the truth with no declared entry fails the run
  too. So the file cannot grow into a list of excuses and a stale claim cannot
  hide a reference that improved.

**A subject that cannot be a volume is declared, never dropped.** A truth entry
may carry an `expectedRefusal` naming the boundary and a fragment of the
message, which is the volume pass's `unsupported.json` and is strict in the same
two directions: a refusal no entry describes fails the run, and a declared
refusal that does not occur fails the run.

One subject carries one. **`real/ct_cmb_mml` is not one spatial volume.** Its
twenty-seven instances occupy only NINE distinct positions on the slice normal,
four deep at six of them, across three values of `AcquisitionNumber`
(0020,0012). PS3.3 C.7.6.2.1.1 defines no spacing between two instances other
than their projected position difference, and between two at the same position
that difference is zero, which is not a gap. `geometry.mjs` refuses it and
`volume-truth.json` says why. cornerstone3D 5.8.2 builds a volume from it
without complaint, spreading nine real positions over twenty-six imaginary ones,
so the refusal is a divergence of the same kind as the averaging one and is
recorded the same way. `docs/lld/corpus.md` carries the corpus half of that
finding.

**`uniform: null` means the question was not asked**, not that the answer is
unknown. HLD 25.1's 1e-6 mm is a comparison tolerance and it is exact for the
two synthetic subjects by construction. It would classify almost any real series
as non-uniform, which is a verdict the corpus cannot support, so the real
subjects publish `maxDeviationFromMeanMm` and are classified by nothing. What
uniformity tolerance applies to real clinical data is a policy question, and it
belongs to the story that builds the volume rather than to the one that measures
the reference.

## One volume viewport carries one window

A volume viewport has a single `voiRange`, so a subject's frames are rendered
with the window resolved from ONE member, its first, by the same `src/voi.mjs`
the stack pass uses and the unit tests exercise. Every member's own resolved
window is recorded beside it in the sidecar under `voiMembers`, and `run.json`
notes any subject whose members disagree.

**They do disagree, on real data.** `real/mr_eay131` carries fifteen different
windows, one per instance, ranging from centre 293 width 678 to centre 413 width
881. That is ordinary for real MR and it is not a failure, so the run counts and
names it the way it counts saturated frames and decimated rows. What it must not
do is publish one member's window as though the other fourteen agreed, which is
why the sidecar carries all of them and says which one acted.

## The z profile, and the degeneracy it catches

A volume assembled from the wrong slices, or from one slice ten times, renders a
perfectly plausible frame that hashes stably. That is the stack path's
"the viewport is showing THIS row's image", one dimension up, and it needs more
than a slice count.

Three checks, in order, all at the `volume-loaded` boundary:

1. `dimensions[2]` is the member count.
2. The reference's own sorted image id list is a permutation of exactly the
   members, with no repeats.
3. **The z profile.** `case_series` writes `trap_frame(probe=False) + index * 16`
   into every slice, so the value at a fixed in-plane voxel is a ramp of exactly
   16 per slice along the volume's z axis. The harness samples the built
   volume's own voxels down that axis and checks both the step and the first
   value, hand-computed:

```
volume is 20 columns by 12 rows, so voxel (i=10, j=6) is flat index
  6 * 20 + 10 = 130

trap_frame(probe=False)[130] = (130 * 16) & 0xFFFF = 2080          (12 bits in 16,
                                                     unsigned, PS3.3 C.7.6.3.1.4)
case_series writes slice k as that frame plus k * 16, so stored_k = 2080 + 16k

PS3.3 C.11.1 Modality LUT: value = stored * RescaleSlope + RescaleIntercept
ct_common declares slope 1 and intercept -1024, and cornerstone3D 5.8.2 enables
preScale from a numeric slope and intercept, so

  value_k = 2080 + 16k - 1024 = 1056 + 16k
```

Measured: `1056, 1072, 1088, ... 1200`, exactly. The step alone would not catch
an off-by-one in the IN-PLANE index, which is why the first value is checked
too, and a `tests/volume_test.mjs` case covers exactly that.

This applies to the two synthetic subjects, because `volume-truth.json` declares
it for them. The two real subjects are not asked a question their content cannot
answer.

## The output contract F-011 consumes

**`volume__` is a reserved output-name prefix.** `rowId` in `src/manifest.mjs`
refuses a corpus path that reduces to an id starting with it, so a future corpus
row cannot collide with a volume frame in the flat output directory. No current
row does, which is exactly why it is a check rather than an observation.

- Subject id: `volume__` plus the series directory with `/` replaced by `__`.
- Frame id: the subject id, `__`, and the orientation in the exact spelling of
  the `Enums.OrientationAxis` KEY, so
  `volume__synthetic__ct_series_nonuniform__SAGITTAL`.

Each frame id writes the same three files beside the stack frames, in the same
flat `out/` directory: `<id>.raw`, `<id>.png`, `<id>.json`.

**Every sidecar carries a top-level `kind`, including the ninety-three stack
ones.** `"stack"` on those, `"volume-reformat"` on the nine that are written. F-011 switches on
it and must not infer a shape from a filename. This is the single field that
makes "a comparator written before F-X007 lands must not assume stack-only
input" actionable, and `check_sidecars.py` partitions on the same field and
refuses a sidecar carrying neither value.

The volume sidecar is **additive** to the stack sidecar's shape. `renderParams`,
`voi`, `camera`, `frame`, `reference` and `files` keep their existing meanings,
so F-011's readers for those are reusable unchanged. What is new sits under
`volume`, `reformat`, `volumeParams` and `voiMembers`. Three points to hold:

- **The `volume` block is repeated identically in all three orientation
  sidecars for a subject.** That is deliberate. The existing design's rule is
  that a frame never travels alone, and a comparator that had to join two files
  to explain one frame would break it.
- `camera` gains `viewPlaneNormal`, which the stack sidecar does not carry and
  which a reformat is meaningless without.
- `reformat.slabThicknessMm` is what the viewport RESOLVED, and
  `volumeParams.slabThicknessMm` in the same sidecar is what was declared.
  Declaring null means "keep cornerstone3D's own default", and the default is
  0.05, so the two differ on purpose and both are published.
- **`downsampled` and `canvasPixelsPerSourcePixel` stay stack concepts.** A
  reformat plane has no source pixel grid to be a magnification of, so rather
  than publish a number that means something else under the same name, a volume
  frame records `reformat.millimetresPerCanvasPixel`, computed from the camera's
  own `parallelScale` and the canvas height.

`run.json` is additive too, and nothing existing changes shape or meaning with
one exception.

- `story` is `"F-010, F-X007"`.
- `rows[]` **stays stack-only** and every entry gains `"kind": "stack"`. The
  accounting identity `readBack + unsupported === applicable` is asserted over
  that array, and mixing volume frames into it would break an assertion that
  means something exact.
- new `volumeParamsSha256` and `volumeTruthSha256`, beside `renderParamsSha256`
  and `unsupportedSha256`. **`renderParamsSha256` not moving is mechanical
  evidence that the stack frames are the same artefact F-011
  started against**, which is why F-X007 does not touch `render-params.json` at
  all.
- new `volumes[]`, one entry per subject, and `framePairs[]`, one per declared
  pair.
- `boundaries` gains `volumesApplicable`, `volumesBuilt`, `volumesRefused`,
  `volumesRefusedAsDeclared`, `reformatsDeclared`, `reformatsPresented`,
  `reformatsReadBack` and `reformatsWritten`. **The last three all mean
  ACHIEVED, the way the stack half's `readBack` does**, so on this corpus they
  are 9, 9 and 9 against a `reformatsDeclared` of 12, and `readBack: 93` and
  `reformatsReadBack: 9` both equal their own count of files on disk.
  `reformatsDeclared` is the subjects times the orientations and is the only
  one that says what was asked for.
- `determinism.mismatches[]` entries gain `kind` and use `id` for a volume frame
  where a stack entry uses `path`. `lowInformation.rows[]` entries gain `kind`
  and a saturated reformat is listed there under the same declared threshold.
- `checks` gains `volumePass`, false only when the row selection contained no
  complete subject, so a run that skipped the pass is not indistinguishable from
  one that did it.

The exception is `check_sidecars.py`, which globs `out/*.json` and previously
refused any sidecar whose `row.path` was not a manifest row. It now partitions
on `kind`: stack sidecars keep every check they had, and volume sidecars are
cross-read against pydicom on their per-member `ImagePositionPatient`,
`ImageOrientationPatient`, `PixelSpacing` and `SliceThickness`, which is where
their load-bearing metadata lives. Completeness stays strict in both directions
on both partitions.

**One attribute the volume sidecar does not carry**, named rather than left to
be noticed. `SpacingBetweenSlices` (0018,0088) is not in `page/app.mjs`'s
attribute reader, and the volume pass takes its member metadata from that reader
rather than adding a second one. The claim that matters about that tag is that
it is ABSENT from every member of both synthetic series, and
`check_sidecars.py` asserts that directly against the files under pydicom, which
is where an absence can actually be checked.

## Current oracle evidence, 2026-11-09

Root executed the source repair at staged tree `d73cc1a8e53af777a767ca3f8de47f40ca29e2d6`. The reviewer independently inspected the three approved file objects and retained synthetic metadata and results, and did not run hardware.

**Reference identity.** The current reference named oracle exited 0 in 170.431266292s with 29 mutation controls and zero undetected. The original old-reference/new-truth semantic control exited 1 in 2.778195667s, with 133 views, 74 pass, 1 fail, 58 unmeasured and 0 absent. Its sole failure is the EOT view at the metadata-truth rung, answered before pixel bytes were read, and the retained old sidecar has `attributes: null`. Six metadata-fixture cases passed separately. Separately executed File Meta merge and shared-FG stop implementation mutants are not claimed. Before/after run records preserve all source-row identities and all 133 digest values, including nine null refusal hashes. All 133 non-null rendered digests agree across 124 source images plus nine volume reformats, and manifest and render-parameter identities agree. This compares retained digest evidence, not unretained old raw pixel bodies. The EOT sidecar's changed metadata hash is `8b4ebea4ca67bbea39ddf7c9497d7d1b194693afb1982758e10acf8d357ebca9`.

**Current native candidate.** This is the production candidate comparison, separate from reference identity. Candidate produce exited 0 in 7.783573167s with 133 written, zero omitted and nine declared unsupported inputs. The actual candidate gate exited 0 in 3.327361208s with 133 views, 74 pass, 0 fail, 59 unmeasured and 0 absent. The EOT view is present and unmeasured solely for its existing weak-content qualifier. Unmeasured is not a pass, and weak content is not inflated into scored pixel parity.

**Narrow EOT metadata prefix fix.** Pinned MIT dicom-parser 1.8.21 mishandles OV long VL. Reference `readAttributes` now calls exactly `parseDicom(bytes,{untilTag:'x7fe00001'})`, stopping at the top-level Extended Offset Table before value traversal, with FileMeta merged after the normal prefix return. All 31 queried attributes and FG selectors precede EOT, max `x52009230`, and nested SQ parsing does not forward the top-level stop. Earlier parse errors remain refusal/null, with no `error.dataSet` recovery, no Ocelli metadata substitution, no dependency patch and no generic OV support. The bulk-data tail is not validated by this. Ordinary files without EOT retain traversal. One explicit truth entry, `syntax/j2k_lossless_multiframe_eot.dcm`, asserts 17 generator facts including the `.90` transfer syntax, 64x96, 3 frames, mono16, shared rescale 1/0 and VOI 40/400/LINEAR, and existing truth entries are unchanged. The EOT sidecar now carries 17 generator-derived truth fields with five shared-FG source pointers and no attributes error.

**Eleven explicit class-two colour census additions, no threshold.** The existing 48 entries and qualifiers are byte-identical, and 59 entries are declared after exactly 11 additions, each with the sole `unstated-threshold` qualifier, so no prior pass is demoted. All 11 synthetic rows are new since canonical `7f6a3e908eac21b2959bd5a1ad255bf4f3cbac8d`, with 8 stored bits and 3 components: `syntax__htj2k_lossless_ybr_rct`, `syntax__htj2k_lossy_ybr_ict`, `syntax__j2k_lossless_ybr_rct`, `syntax__j2k_lossy_ybr_ict`, `syntax__reference_rgb8_saturated`, `synthetic__sc_rgb_icc`, `synthetic__sc_rgb_icc_gamma1`, `synthetic__sc_rgb_icc_gamma22`, `synthetic__sc_rgb_icc_lut`, `synthetic__sc_rgb_icc_srgb_para`, `synthetic__sc_rgb_icc_swap`. HLD 25.1 supplies no colour perceptual metric or threshold, and D-16 and the approved F239 unscored scope require observations/unmeasured, not pass. F240 does not claim Cornerstone applies ICC. No numerical policy, tolerance, pixel gold, CSV or gate bypass changed. Root's dated 11-09 lead rulings in both plans and the tracked `F-239-F-240-oracle-census-pass-1` review approve the census amendment subject to actual identity, mutation and named consumers, now run. Existing colour/ICC differences remain observations, not scored colour parity.

Receipts under `/private/tmp/ocelli-s46-codex`: `f244-eot-prefix-repaired-oracle.json/log`, `f244-eot-prefix-current-candidate-produce.json/log`, `f244-eot-prefix-current-candidate-gate.json/log`, comparison `f244-eot-prefix-current-candidate-comparison/compare.json`, and `reference-frame-stability.json` under `f244-eot-reference-metadata-remediation`.

These results support the narrow metadata-prefix repair and restore the missing candidate observation. The dated F-244 observation below remains a historical record. Formal acceptance, the final verification profile and sprint closure remain separate.

## F-244 empty-table reference observation

Measured on 2026-11-08 from HEAD `025f3736`, staged source tree
`33410eca25489449adbe297173d596bb1c941e1a`, in the detached worktree
`/private/tmp/ocelli-f244-ac22-gate-source`. Its ignored corpus and pinned
reference dependencies are linked, while `tools/oracle/out` and `compare-out`
are private real directories. The unchanged `bin/ocelli.sh gate oracle` has no
output override, so running it there leaves the shared output untouched.
`CARGO_BUILD_JOBS=2` and the existing pydicom interpreter were explicit.

The reference passed all default checks, including its fault self-test and two
deterministic passes. All 119 stack rows were reached. There were 110 readbacks
and nine declared unsupported rows. Three volumes produced nine reformats, and
one volume refusal was declared. The event catalogue matched the pinned
5.8.2 package, 50 core and 53 tool event names. The renderer was ANGLE
SwiftShader with WebGL2, `effectiveRenderBackend: gpu` and
`useCPURendering: false`, as this reference harness requires. This is a software
rasterizer observation.

Of F-244's nineteen new rows, seventeen produced reference frames. The two
JPEG XL rows failed at `decoded`, with `No decoder for transfer syntax`
followed by `.110` or `.112`'s full UID. Only their exact paths were added to
the existing syntax-specific `unsupported.json` entries. Their error and
boundary predicates were retained. The seventeen rendered views were all
`unmeasured` in the identity comparator: sixteen have `weak`, and
`syntax__jpeg_baseline_rgb8_empty_bot` has `unstated-threshold`. These are
separate reasons, with the same definitions and thresholds as the existing
census. The file window is used without a new presentation rule.

The independent metadata checker cross-read 109 stack sidecars overall,
including sixteen of F-244's new reference sidecars. The EOT row records
`attributes: null` and `attributesError: [object Object]`, so its attributes
were not cross-read. Its reference frame still reached every render boundary.
Its black and white fractions sum to 0.997192, which also limits the pixel
differences its `weak` frame can reveal. The stack pass renders one frame per
row. The native all-frame decode evidence is recorded separately in the story.

The initial named gate exited 1 after its identity comparator reported exactly
seventeen missing census entries, 71 passing views, zero failing views and
48 unmeasured views. The comparator mutation command did not run because the
identity command was red. The same observation supplies the seventeen exact
qualifier entries now recorded in `compare-expectations.json`. The census
reconciliation passed independent review on staged tree
`3aec4ae5e5967354a2023ab2a27d088608b5bae7`. The final unchanged named gate
ran from that exact tree in the same private detached worktree and exited 0
in 164.870 seconds. The reference checks, event catalogue, identity comparison
and all 29 comparator mutations passed. There were zero undetected mutations.
The identity comparison reported 119 views, 71 pass, zero fail, 48 unmeasured
and zero absent, with the qualifications above retained.
A bounded identity rerun with the reconciled census exited 0. Two isolated
census controls exited 1 at the intended coverage assertion: removing
`syntax__htj2k_lossless_empty_bot`, and replacing the JPEG baseline RGB row's
`unstated-threshold` qualifier with `weak`. The canonical census was unchanged
by those controls.
An identity comparison exercises the comparator against its own reference
frames. It does not render an Ocelli candidate.

Receipts are under `/private/tmp/ocelli-s46-codex`:
`f244-oracle-empty-bot` preserves the first missing-census refusal,
`f244-oracle-eot` preserves the isolated one-row check, and
`f244-oracle-gate-census-red` records the full named gate, exit 1 in
143.831 seconds. The bounded rerun and controls are
`f244-oracle-census-identity-green`, `f244-oracle-census-drop-red` and
`f244-oracle-census-wrong-qualifier-red`. The complete passing gate is
`f244-oracle-gate-final`. Each has a JSON command receipt and a log. The private
full reference has its own `run.json`, sidecars and console record, and its
current green identity report is `tools/oracle/compare-out/compare.json`.
The original red comparison and reference run records were preserved beside
the receipts as `f244-oracle-gate-census-red-compare.json` and
`f244-oracle-gate-census-red-reference-run.json` before output reuse.
Temporary structured summaries are `/private/tmp/f244-ac22-observation.json`,
`/private/tmp/f244-ac22-new-qualifiers.json` and
`/private/tmp/f244-ac22-final-observation.json`. Historical receipts were not
counted as these new runs.

## Where it sits in the gates

`bin/ocelli.sh oracle` runs everything: the pins, the unit suites, two corpus
passes, the pydicom cross-read and the fault self test. `bin/ocelli.sh gate
oracle` calls it. It stays out of `--floor`, which is deviation D-04 and is
unchanged by this story.

**The S01 pre-oracle skip is gone.** It let `gate --sprint` report an absent
oracle as a named skip while S01 was building the corpus the oracle needs, and
its condition cannot be true now that the oracle exists. `s01_pre_oracle` has
been removed from `bin/ocelli.sh` rather than left with a condition that can no
longer fire, and `.claude/WORKFLOW.md`, `.claude/commands/verify.md` and
`.claude/commands/close-sprint.md` are corrected in the same change. A dead
exception is a live misreading.

### F-262 development reference

D-11 keeps 5.8.2 as the reference for `bin/ocelli.sh gate oracle` and the
sprint comparison. F-262 adds an explicit 5.28.0 development role for the
approved AC7 comparison.

```bash
node tools/oracle/run.mjs --strict-stable-development \
  --stable-install "$stable_install" --out "$fresh_output"
```

Run this from the product root with the approved, separately installed
5.28.0 dependency tree and a fresh output path. The builder checks the
installation lock, five Cornerstone packages, the decoder worker and codec
assets before bundling. The runner uses the full approved manifest and four
volume subjects with the same render parameters as 5.8.2. It checks the
development role's declared source refusals and volume truth, uses both
determinism passes and verifies the hashes of the assets served to the page
before and after capture. Each development page also supplies a fresh
WebGL2 pixel readback and an orientation witness.

The development `run.json` records the build and policy digests. The
pydicom cross-read binds its checks to that policy. The fault self-test
included in this run exercises the incumbent 5.8.2 route. The existing
Folder Reference build continues to use its own manifest and installed pin.

For the AC7 comparison, generate a candidate from each reference output
with the same release `ocelli-compare` binary, then retain both gate reports.
The current native candidate uses the colour path for a three-sample Lossy
JPEG XL (`.112`) row with JPEG XL XYB photometric interpretation even if the
reference sidecar has a false colour flag. This dispatch preserves the
existing colour scoring policy.

## Prerequisites

```bash
cd tools/oracle && npm ci && npx playwright install chromium
uv sync --locked                 # pydicom, for the sidecar cross-read
```

The cross-read resolves its interpreter the way `corpus_tests.py` does, and
the important half is where it stops. `$OCELLI_PYTHON` is **authoritative**: if
it is set and cannot import pydicom, nothing else is tried, because answering
with a different interpreter from the one the operator asked for is its own
quiet failure. With it unset the implicit candidates are `.venv/bin/python`
then `python3`, and one that cannot import pydicom is passed over. Running out
of candidates is a failure and never a skip.

## S16 bounded native candidates and paired diagnosis

`produce_applicable` draws matched settled monochrome stacks with CpuRaster.
`produce_tier_a` opens the resolved native tier A adapter and draws the same
stack set through RenderGraph with the declared Grey LUT. It refuses tier B
and CPU resolution. Readback belongs to the native oracle, not the public
shell. Device limits are checked before allocating targets. Readback waits
are bounded. Candidate run metadata records `ocelliCandidateExecution`
separately from the inherited reference environment.

Producer-writing tests in tools/oracle/src/produce.rs write only to unique, per-invocation, guard-owned temporary directories, cleaned on normal finish and unwind, with this scope covering produce::tests and both normal-finish and unwind paths and not extending F-272 to produce_current.rs. Real producer APIs and caller-requested output paths are unchanged. Only the immediate `tools/oracle/node_modules` directory generated by pinned `npm ci` is excluded from the guard snapshot. A directory merely named `node_modules` deeper in the tree stays protected. `Cargo.lock`, `package-lock.json`, reference files, `out` and `compare-out` remain protected. These are ordinary Rust tests with no new gate or CI profile. The `produce::tests::guard_no_checkout_write` guard re-runs the producer selection as a child process against a per-run temporary mirror root, selected through `F272_PRODUCER_REPO_ROOT`, an environment variable set only on the guard's child process and read by the producer tests' root helper and by the child's working-directory pin. The mirror copies the real `tools/oracle/out` reference run when the real tree has it, and never copies corpus data. The mirror's `corpus/data` is a directory symlink to the real corpus root, which `open_corpus` canonicalises back to the same directory, so the child reads the same bytes and no corpus file is ever duplicated. The child also runs with its working directory inside the mirror's protected oracle tree, so a relative output path lands in the digested mirror too. After the child run the guard digests the mirror's `tools/oracle` tree and fails when a protected entry appears or changes, which catches a selected writer whatever the parent process did before the guard and however deterministic the written bytes are. A second digest compares the real `tools/oracle` tree beside the oracle crate manifest across the child run, which catches a producer root computed without the helper when the child's bytes differ from the state the parent's own run left behind. A deterministic write is caught for new entries and changed copies only, and an identical rewrite of an existing file, including one inside the mirrored `out` copy, is caught by neither digest, and that gap stays open. A scan of the test module stops exactly two literal patterns. The text CARGO_MANIFEST_DIR must appear once in the test module's code and only inside the real-root helper, and every occurrence the line scan treats as code of the text f272_real_repo_root outside the helper's own definition must sit inside an explicit allowlist of the guard-infrastructure functions and inside a plain four-space fn item, with any other enclosing item refused. A mention on a comment-only line is prose about the scan and not counted. The protected-tree helper takes the repository root as a parameter from the guard and holds no root access of its own. The scan is textual and line-based, so it does not stop a rewrite made through the helper, a macro-built environment name such as env!(concat!(...)) or std::env::var(concat!(...)), a root found by walking current_exe or file!(), a call to an allowlisted function that reads the real root, or a string literal that hides a code occurrence behind a comment-looking line or plants a fake four-space fn line to borrow an allowlisted owner, and those forms stay open. Neither check observes the parent process's own writes before the guard. The guarantee is new protected entries and changed content during the child run of one `cargo test -p ocelli-oracle` invocation, and it is never a claim about transient writes restored before a digest or about the parent's own state.

Run each producer, then the unchanged comparator:

```sh
bin/ocelli.sh cargo run --release -p ocelli-oracle --example produce_stack -- tools/oracle/out corpus/data tools/oracle/compare-out/codex-tier-c
bin/ocelli.sh cargo run --release -p ocelli-oracle --example produce_stack -- tools/oracle/out corpus/data tools/oracle/compare-out/codex-tier-a tier-a
bin/ocelli.sh compare gate --reference tools/oracle/compare-out/codex-tier-c/candidate --candidate tools/oracle/compare-out/codex-tier-a/candidate --out tools/oracle/compare-out/codex-tier-a-c
```

Producer exit 2 preserves failed or unmeasured pixel results. It is not a
successful numerical gate. After the display-code rounding repair the
tier A/C run is byte-identical on all 84 produced frames, with render hash
`95ac9185be70be670e29a62bdafeec2180f287785bf99658fa3aa50218d45aa4` on both
sides. It has 67 pixel passes, zero pixel failures and 17 unmeasured views.
The pre-repair run bounded the same frames to one output code, with every
pixel within one LSB and maximum informative signed mean
0.0037249936353526015. Its gate still refuses the coverage contract. AC5
remains open. The cornerstone comparison remains red with 39 passes, 28 pixel
failures and 17 unmeasured views, from
`tools/oracle/compare-out/tier-c-rounding-gate/compare.json`. Do not replace
one verdict with the other or relax the shared census to make this bounded
subset green.

`node tools/oracle/diagnose-sigmoid.mjs` builds a deterministic synthetic
shoulder ramp, renders the installed pinned reference and the real CPU
candidate, and records both alongside the PS3.3 C.11.2.1.3.1 equation. It
observed 17 mismatching samples out of 20 while the candidate still used the
file width. The same reference raw, digest
`03da6fdededcadf69d33416c37ec80bd5a32c3ded31cf685bc122eda16155aea`, follows
the recovered width 1.5. The five codes 5, 30, 127, 225 and 250 do occur in
that frame, at stored columns other than the five the file-width curve names.
The traced `toLowHighRange` result is lower 39.75 and upper 39.25, and
`toWindowLevel` rebuilds that range as width 1.5 at centre 40. The product
LUT keeps the file width. The producer passes the recovered window into the
unchanged C.11.2.1.3.1 function. A width of at least one stays the file
window. The parity bounds in section 25.1 are unchanged.

## F-239 unscored colour observations, 2026-11-08

The observation source is the resumed colour implementation. Its exact source
identities and independent review remain in the F-239 review records. This is
not a scored colour oracle. The existing colour-not-scored reasons and all
scored tolerances remain unchanged.

The installed dicom-image-loader 5.8.2 package matches all 248 regular files
in its official registry tarball, verified against the lockfile SHA-512.
createImage.js, including its debug block, is byte-identical. No installed
source was changed. The reference is pinned headless Chromium on SwiftShader.

The initial full observation ran normal unit, pin and metadata checks, one
reference pass and no fault self-test. Its first attempt failed metadata
coverage because no hand-written row asserted YBR_RCT or YBR_ICT. Four
literal expectations from the approved unsigned RGB8, 64 by 96 source
specification repair that coverage. The repeated reference run passed.
The candidate producer wrote all 111 applicable frames and omitted none,
with seven declared reference refusals. That command's success is production
evidence, not a scored comparator verdict.

All 86 shared monochrome frames, including MONOCHROME1, are byte-identical
to the earlier F-244 AC22 reference. A review found and removed an unconditional
invert=false assignment before this observation. Only an explicit colour
case now sets inversion. The failed initial source and receipts remain kept.

Each table row below compares the entire 512 by 512 RGBA canvas. RGB maximum
and differing-pixel count are observations, not acceptance thresholds. Alpha
is identical throughout. Source centres are additional diagnostics using the
recorded physical camera and pixel spacing. They do not replace the full
canvas figures.

| Corpus row | Maximum RGB difference | Different canvas pixels | Source centres different / sampled | Attribution |
|------------|------------------------|-------------------------|------------------------------------|-------------|
| `syntax__htj2k_lossless_ybr_rct` | 0 | 0 | 0 / 6144 | Exact whole canvas |
| `syntax__htj2k_lossy_ybr_ict` | 0 | 0 | 0 / 6144 | Exact whole canvas |
| `syntax__j2k_lossless_ybr_rct` | 0 | 0 | 0 / 6144 | Exact whole canvas |
| `syntax__j2k_lossy_ybr_ict` | 1 | 1312 | 41 / 6144 | Previously recorded lossy decoder rounding observation, AC25 |
| `syntax__jpeg_baseline_rgb8` | 2 | 123424 | 3857 / 6144 | Existing decoder RGB difference, no second colour inverse |
| `syntax__jpegls_lossless_rgb8` | 0 | 0 | 0 / 6144 | Exact whole canvas |
| `syntax__reference_rgb8` | 0 | 0 | 0 / 6144 | Exact whole canvas |
| `syntax__reference_rgb8_saturated` | 0 | 0 | 0 / 6144 | Exact whole canvas |
| `synthetic__sc_palette_color` | 64 | 1024 | 0 / 240 | Fractional quad coverage, centre colours exact |
| `synthetic__sc_palette_color_16` | 64 | 1024 | 0 / 240 | Fractional quad coverage, centre colours exact |
| `synthetic__sc_rgb_icc` | 64 | 981 | 0 / 240 | Fractional quad coverage, centre colours exact |
| `synthetic__sc_rgb_interleaved` | 64 | 981 | 0 / 240 | Fractional quad coverage, centre colours exact |
| `synthetic__sc_rgb_planar` | 64 | 981 | 0 / 240 | Fractional quad coverage, centre colours exact |

The native YBR_FULL_422 row is a declared reference read-back refusal. It is
not included as a measured colour success. Every renderable colour row in
this manifest has a corresponding candidate and is listed above.

Two additional declared render-params observations use the existing synthetic
RGB frame, width 100, centre 128, invert off and on. Each has its own partial
output directory, guarded from replacing the canonical reference. The page
applies and records the same explicit LINEAR window and inversion.

| Observation | Maximum RGB difference | Different canvas pixels | Pixels above one code at fractional edges | Source-centre result |
|-------------|------------------------|-------------------------|------------------------------------------|----------------------|
| `rgb-window` | 64 | 9948 | 853 | Ocelli equals all 720 hand channels. Reference differs at 10 channels by one code |
| `rgb-window-invert` | 64 | 9948 | 853 | Ocelli equals all 720 hand channels. Reference differs at 10 channels by one code |

The independent reviewer computed every source-centre expected value from
PS3.3 C.11.2.1.2 and approved ties-to-even byte rounding. Five reference
channels lie one code below that hand result and five above, in each case.
All differences above one code lie on canvas columns 42 and 469, at the
fractional image boundaries. This geometry difference belongs to the native
observation producer, which projects packed display RGB through CpuRaster.
It is an explicitly named gap, not a colour threshold exception or a claim
that the folder viewer uses this canvas projector.

Reproduce the two reference cases with `node tools/oracle/run.mjs
--colour-observation <id> --out <separate-dir> --once --no-self-test`,
then `bin/ocelli.sh compare produce --reference <separate-dir>
--candidate <candidate-dir> --corpus corpus/data`. The default observation
uses the same reference command without `--colour-observation`. The producer
reuses colour_bytes_into for the scale, stage 4, colour window and final byte
conversion. ICC profile application is not compared against a reference that
ignores profiles. F-240 has its independent colour-management comparison.

Receipts, immutable input identities, full per-pixel aggregate observations
and the independent source-centre calculation are under
`/private/tmp/ocelli-s46-codex/`, named `colour-reference-*`,
`colour-candidate-*`, `colour-default-observations.json`,
`colour-default-monochrome-preservation.json` and `ac20-review-p1/`.
These private outputs are not tracked DICOM data or a new scored baseline.

## Comparison page entry, F-223

`buildPage({ dist })` also builds `bench.html` and `bench.js` for the explicit
`bin/ocelli.sh bench --compare-cornerstone` mode. The controller imports the
unchanged pin check and uses the installed cornerstone3D 5.8.2 packages. This
page parses folders and exposes count, commit and window endpoints, while the
stack and volume oracle entries keep their existing programs. Adding the entry
was checked against the before-build hashes of both existing bundles.
`bench_series_test.mjs` is registered in both exact oracle Node test lists.
The comparison's one-frame CT agreement precondition and cost measurements do
not replace a rendered oracle corpus or its comparator gate. See the dedicated
mode in `docs/lld/benchmarks.md`.

For the scalar comparison, `buildPage({ dist, variant })` binds the stock
or selected reference route when it builds the bench entry. It writes
`variant-manifest.json` after hashing the declared assets. The controller
hashes the manifest separately from the assets it describes. The selected
reference page installs its loader after the pinned DICOM image loader and
before loading images. The route admits supported grayscale input with a
matched top-level transform and applies that transform once to the admitted
`Float32Array` view. Observation follows the currently displayed image. A
failed selected frame records a fixed refusal and retains any image already
on display.

### Shared palette reader in the native candidate

The native current-view producer calls `ocelli_dicom::palette_color_lut`.
Its adapter projects only eleven palette input attributes into `MetadataSet`,
excluding Pixel Data. The private descriptor and table parser is removed.
Decoder-reported RGB and non-palette sidecars retain their existing bypass,
and provider refusals map to the candidate's fixed `palette-refused` reason.

Actual release producers were built before and after the repair, at source
`7678f744063b674c2fffec3547adb162cfd5d638` and
`8d142a48d22672824a1a6cf758f6f320d57e0633`. Both returned zero on the
same two synthetic palette rows selected from the existing reference run.
Each candidate contains 1048576 RGBA bytes and is byte-identical across the
pair. Candidate SHA-256 values are:

| Input | Candidate SHA-256, before and after |
| --- | --- |
| synthetic/sc_palette_color.dcm | `19341b4f4e8c7cf95501015c324e1964bfa5d70cbaf4cef0e1fe2ffa25472f0c` |
| synthetic/sc_palette_color_16.dcm | `06ddef8c9a7e4511f638314506b8f86fd6bc76bff930f5b8250d611a3a7a03f0` |

The second row declares 16 bits with every table entry at most 255. Both
products follow the approved R1 eight-bit reading. The observation records
input and sidecar digests, exact producer binary hashes and direct exits.
It reuses reference pixels without rerunning the browser and makes no new
colour parity or whole-corpus gate claim. The normal final corpus gate
remains separate.

## ECG waveform comparison, F-288

`buildPage` also builds `ecg.html` and `ecg.js`, the fourth page, and
`node tools/oracle/src/ecg.mjs` drives it. The driver imports the F-265
synthetic record builders from
`examples/folder-viewer/tests/browser/waveform-records.mjs`, the same module
the browser tests import, so both sides of every row consume the same bytes.
It writes thirteen records into a temporary directory: R0 to R10 from the
shared builders, plus two cornerstone-side-only records composed by the
driver's side-effect-free record-set module
`tools/oracle/src/ecg-records.mjs`, R3b (two groups whose group items
differ) and R11 (a nonzero Channel Time Skew). Before the run it asserts that
its composer with no variation is
byte-equal to `waveform(0, 'Base', {})` and that R11 naturalises to R0's
dataset with only `ChannelTimeSkew` 0.1 differing on the three channel items.

The page naturalises one record per distinct image id through the NATURALIZED
add path, records the ECG and CALIBRATION metadata modules, drives the legacy
`ViewportType.ECG` viewport through `setEcg`, and for R1 additionally the
`ViewportType.ECG_NEXT` viewport through `setDisplaySets`. It reads the drawn
canvas back as per-row counts of trace white, baseline brown and label
yellow plus each row's first and last white column, so no pixel leaves the
page. Each record's console capture is settled shut inside the page after
the readback, and the driver attributes every console and pageerror message
its listener collects after the ready window to exactly one record, failing
the run otherwise. R1 is the positive control: the driver
reports no later row from a run in which AC1 failed, and it exits non-zero
unless every record produced an observation.

The output is `tools/oracle/out/ecg-comparison.json`, gitignored like the
other oracle output. It names the pin (5.8.2, asserted against both the core
and metadata package versions the page reports), the record set, the driver
command above and the page's `ready()` console output, and carries one entry
per record with the measured rows beside the hand-computed expectations
cited from the pinned source. The measured statements themselves live in the
F-288 plan's comparison table and the F-265 row of the showcase's More page,
not here.

### S50 development reference disposition

On exact Ocelli tree `04e7cb675a619de0201c8462b0a52f45eef2a05a`,
both pinned reference profiles attempted all 145 manifest entries and four
volume subjects. The 5.8.2 arm captured 124 stack views and nine volume
reformats. Its candidate gate passed all 74 judged views, with 59
unmeasured and no absent views. The 5.28.0 development arm captured 131
stack views and nine reformats. All 133 common views kept the same
verdict and qualifiers. Four additional monochrome JPEG XL views were
weak, and three additional RGB JPEG XL views lacked a stated threshold.
The development gate returned coverage-loss. D-11 retains 5.8.2.

The same-source wrong-frame and missing-view controls rejected in both
arms. The alternate-frame control changed only the intended synthetic
multiframe outcome. All comparison thresholds and classification rules
were held fixed.

The alternating latency run used a separate 1,693-image marked synthetic
CT on the Apple M4 Max and Chromium 151.0.7922.34 with the Metal ANGLE
renderer. Both physical pixel prechecks passed. Each arm had nine timed
observations after its warmups and shared the input identity and viewer
build. Median first and next completion times in milliseconds were
24.7 and 12.6 for 5.8.2, 24.2 and 13.8 for 5.28.0, and 13.9 and 5.4
for Ocelli. The host sampler qualified both timings. These are the
observations for this workload and host.
