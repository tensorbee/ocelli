# F-306, Migration guide from cornerstone-core 2.6.1

**Status**: approved
**Epic ref**: E17.13
**Sprint**: S52
**Estimate**: 1w in the backlog. Re-sized at design to 3.5 d, provisional, see "Approach"
**Implementer**: a Claude agent for every part, the call-map tables, the census list, `scripts/guide_census.py` and the behaviour sections. Every change is reviewed by a separate Claude agent who is not its author (operator, 2026-12-08, S52 design round, no GLM).

Every repository `file:line` was read on `sprint/s52` at `7b70c908`. **The census below was built from the migration target's own source**, `/data/projects/dicom-tools/frontend`, branch `feature/operator-workspace`, HEAD `a885d19a` (2026-12-08), read only, and not from the inventory's count (INDEX.md finding 15). The earlier draft is `.claude/scratch/s50-designs/GUIDE.md`, read on `sprint/s49`.

## Normative source, transcribed

- HLD section 12, `docs/hld/09-migration.md`: "A new API plus an existing product means the migration is engineering work, not documentation. The mitigation is to keep the **integration seam** identical even though the API is not: the new library enables on a plain DOM element and dispatches events on it, exactly as cornerstone does. That single constraint is what makes incremental replacement possible." And: "**Codemods** for the mechanical call-site changes, with genuinely different concepts documented rather than auto-migrated."
- Decision D1: "Feature parity with a NEW API. Not a drop-in shim."
- Decision D14: "Claim MEASURED divergence, never bit-exact reproducibility."
- HLD 18.2 LINEAR and LINEAR_EXACT, `docs/hld/15-lut-chain.md`, character for character:

  ```text
  // PS3.3 C.11.2.1.2 -- LINEAR. Requires w >= 1.
  // c' = c - 0.5 ; w' = w - 1
  // x <= c' - w'/2 -> ymin
  // x > c' + w'/2 -> ymax
  // else y = ((x - c') / w' + 0.5) * (ymax - ymin) + ymin
  // PS3.3 C.11.2.1.3.2 -- LINEAR_EXACT. Requires w > 0.
  // x <= c - w/2 -> ymin
  // x > c + w/2 -> ymax
  // else y = ((x - c) / w + 0.5) * (ymax - ymin) + ymin
  ```

  and HLD 18.3's centre row: input 40 HU at centre 40, width 400 gives LINEAR 127.819 and LINEAR_EXACT 127.500, "A 0.32 divergence no reviewer would see by eye".
- The incumbent's arithmetic, read from the target's vendored, MIT-licensed bundles (in bounds, `.claude/WORKFLOW.md` source policy lists cornerstone among the projects that may be read):
  - cornerstone-core 2.6.1 (`../src/dicom_tools/viewer/static/vendor/cornerstone-2.6.1.min.js`): `(d=e,m=t,function(e){return 255*((e-m)/d+.5)})`, width `d`, centre `m`, for every image whatever its VOI LUT Function.
  - cornerstoneWADOImageLoader 4.1.5: with no window pair, `A.windowWidth=C-L,A.windowCenter=(C+L)/2` where `C=A.maxPixelValue*A.slope+A.intercept` and `L=A.minPixelValue*A.slope+A.intercept`, and for colour `A.windowWidth=255,A.windowCenter=127`. Its image ID parser reads `frame=` as an integer, and `ze(dataSet, frame)` uses it directly as a 0-based frame offset.
- The operator's rulings of 2026-12-03 (INDEX.md), quoted:
  1. "VOI arithmetic: follow DICOM. Ocelli keeps the file's VOI function (LINEAR by default). The guide documents the difference from cornerstone-core 2.6.1's fixed LINEAR_EXACT expression. No option and no deviation."
  2. "the PET window's function: LINEAR_EXACT, the incumbent's arithmetic, so PET looks the same after the port."
  3. "overlays: option A. Ocelli exposes a PixelMap and the image-to-element transforms, and the app's own editors (about 2,400 lines) keep running on top."
  4. "colour files carrying a window pair: show as stored."
  5. Routine choices 9 to 32 take their recommendation, among them 30 ("`docs/guides/legacy-cornerstone.md` plus a pointer in `packages/core/README.md`"), 31 ("shared pan across views of different image sizes: documented, no library change"), 32 ("the census uses a committed name list, not '19'"), 17 (the name `StackView`), 19 (zoom and pan "the guide converts, plus a `fitScale` read"), 22 (256 MiB per view) and 29 (`imageToElement` and `elementToImage`).

## The census, from the target's source

Method: every member access on the target's `Cornerstone` and `WadoLoader` types, every field of `CsImage`, `CsViewport` and `getImage`'s result, and every global or scheme the wrapper relies on, found by reading `src/viewer/cornerstone.ts` in full and grepping every non-test `.ts` and `.tsx` under `src` for the call names. Paths are under `frontend/src`. 31 names: 21 calls, globals and schemes, 6 image fields, 4 viewport fields.

"no, F-NNN" in the Settled column means the Ocelli name is fixed by that story's approved plan and is closed against the built declarations by AC2. "yes" means nothing Ocelli builds is involved.

| ID | Legacy name | Call sites in the target | Ocelli mapping (owner) | Settled? |
|----|-------------|--------------------------|------------------------|----------|
| C1 | `VENDOR_SCRIPTS` script injection, globals `window.cornerstone`, `window.cornerstoneWADOImageLoader`, `window.dicomParser` | `viewer/cornerstone.ts:12-16`, `:93-133` | `npm install` of the three tarballs, `@ocelli/wasm/dist` copied to a same-origin `vendor/` path, `StackModuleUrls { render, decode }` naming the two glue files (F-300) | no, F-300 |
| C2 | `cornerstoneWADOImageLoader.external.cornerstone` | `cornerstone.ts:118` | nothing, there is no wiring step | yes |
| C3 | `cornerstoneWADOImageLoader.external.dicomParser` | `cornerstone.ts:119` | nothing | yes |
| C4 | `configure({ decodeConfig: { convertFloatPixelDataToInt: false } })` | `cornerstone.ts:120` | nothing, decoded samples are `f32` after the rescale. Float Pixel Data `(7FE0,0008)` and Double Float `(7FE0,0009)` are not decoded (routine choice 11) | yes |
| C5 | `imageCache.setMaximumSizeBytes(512 MiB)` | `cornerstone.ts:10`, `:121` | `frameBudgetBytes` per view, 256 MiB for the port (routine choice 22), frames held as `f32`. Low level today: `setFrameBudget` | no, F-301 |
| C6 | `webWorkerManager.initialize({ maxWebWorkers: max(1, min(hardwareConcurrency or 2, 4)), startWebWorkersOnDemand: true, taskConfiguration.decodeTask.initializeCodecsOnStartup: false })` | `cornerstone.ts:122-126` | `openStackDecodePool(owner, { modules, decodeWorkers })`, one pool per page shared by every view, each view with its own render worker (D-36), default `min(hardwareConcurrency, 4)` (routine choice 16). Low level today: `openDecodePool` | no, F-300 and F-301 |
| C7 | `imageCache.purgeCache()` | `cornerstone.ts:146` | `view.release()` per view, then `setStack` for a new epoch. On session clear, `view.clear()` | no, F-302 and F-301 |
| C8 | `wadouri.dataSetCacheManager.purge()` | `cornerstone.ts:151` | `pool.releaseBodies()`. There is no raw-file cache, only one staged body per decode worker, and this drops every one | no, F-302 |
| C9 | `imageCache.removeImageLoadObject(imageId)` | `cornerstone.ts:167` | `view.releaseFrame(index)`. Low level: `releaseFrame(wasm, key)` | no, F-302 |
| C10 | `wadouri.dataSetCacheManager.unload(uri)` | `cornerstone.ts:172` | nothing per file: a decode worker holds one staged body, replaced on its next fetch and dropped by C8's `pool.releaseBodies()` | yes |
| C11 | `cornerstone.loadAndCacheImage(imageId)` | `cornerstone.ts:185`, called from `viewer/StackViewport.tsx:228` (show), `:367` (cine prefetch) and `viewer/DicomViewport.tsx:80` | show: `view.setStack(entries)` then `view.show(index)`, no image object returned (D3). Prefetch: `view.prefetch(indices)`, which fetches and keeps the frames without drawing them (operator, 2026-12-08, Open question 1) | no, F-301 |
| C12 | image ID `wadouri:<url>?_cb=<token>&frame=<n>` | `cornerstone.ts:214-219`, token renewed on every purge at `:144` | `StackEntry { url, frame }`, F-299's `FrameSource`. The `_cb` token stays part of the URL, the trailing `frame=N` is split off by the same three lines `imageIdFor` uses, and `frame` is the 0-based frame it names (built at `pages/ReleaseViewerPage.tsx:108`, `pages/assurance/ReleaseReview.tsx:102`, `pages/AssuranceRefinement.tsx:221`, `:230`) | no, F-299 and F-301 |
| C13 | `cornerstone.enable(el)` | `StackViewport.tsx:167`, `DicomViewport.tsx:51` | `createStackView(host, options)` or `<OcelliStackView>`, which enables the element through the existing seam `enableElement` | no, F-301. The backlog title says "StackViewport", routine choice 17 says `StackView` |
| C14 | `cornerstone.disable(el)` | `StackViewport.tsx:175`, `DicomViewport.tsx:59` | `view.destroy()`, or unmount of `<OcelliStackView>`. The pool is closed by its owner | no, F-301 |
| C15 | `cornerstone.displayImage(el, image, viewport?)` | `StackViewport.tsx:246`, `DicomViewport.tsx:81` | `view.show(index)` and `view.setDisplay(display)` | no, F-301 |
| C16 | `cornerstone.getViewport(el)` | `StackViewport.tsx:247`, `:274`, `:658` | the app's own `Display` state, plus `view.fitScale()` and the pixel map for what is on screen | no, F-301 and F-305 |
| C17 | `cornerstone.setViewport(el, vp)` | `StackViewport.tsx:287` | `view.setDisplay(display)`, units converted, see "Behaviour that differs" | no, F-301 |
| C18 | `cornerstone.getDefaultViewportForImage(el, img)`, using `.scale` and `.voi` | `StackViewport.tsx:234`, `:281`, `:303` | `view.facts.window` (or `view.defaultWindow()`) for the window, `view.fitScale()` for the scale | no, F-300 and F-301 |
| C19 | `cornerstone.getImage(el).rows`, `.columns` | `StackViewport.tsx:659` | `view.rows`, `view.columns`, from the facts record | no, F-300 and F-301 |
| C20 | `cornerstone.resize(el, false)` | `StackViewport.tsx:196`, from a `ResizeObserver` | automatic, the view observes its host and refits with zoom kept relative to fit. `view.resize()` for an explicit call. A port that wants the incumbent's absolute scale recomputes zoom from `fitScale()` on `viewport.resized` | no, F-301 |
| C21 | `cornerstone.pixelToCanvas(el, pt)`, sampled at three points into an affine | `StackViewport.tsx:663-667` | `view.pixelMap()` with `imageToElement` and `elementToImage` (routine choice 29), an exact affine from the presented camera | no, F-305 |
| F1 | `image.getPixelData()` | `cornerstone.ts:37` (`petWindow`) | nothing on the main thread, D3. The window is requested from the worker, `ptWindow: INCUMBENT_PET_WINDOW` | no, F-303 |
| F2 | `image.slope` | `cornerstone.ts:39` | nothing, samples arrive rescaled | yes |
| F3 | `image.intercept` | `cornerstone.ts:40` | nothing, as F2 | yes |
| F4 | `image.color` | `StackViewport.tsx:619` | `view.facts.kind === "rgb"` | no, F-300 |
| F5 | `image.data.string('x00080060')` | `cornerstone.ts:36` | the Modality from the facts or the decode route's modality read, used by the worker's PT rule | no, F-300 and F-303 |
| F6 | `image.imageId` | declared at `cornerstone.ts:19`, never read outside the test double | nothing | yes |
| V1 | `viewport.scale` | `CsViewport` at `cornerstone.ts:80`, used at `StackViewport.tsx:72-75`, `:295`, `:303`, `:419`, `:429` | `display.zoom = scale / fitScale` | no, F-301 |
| V2 | `viewport.translation { x, y }`, image pixels | `cornerstone.ts:81`, `StackViewport.tsx:422`, `:632` | `display.pan`, element CSS pixels, `translation * scale` | no, F-301 |
| V3 | `viewport.voi { windowWidth, windowCenter }` | `cornerstone.ts:82`, `StackViewport.tsx:616-631` | `display.window { center, width }` | no, F-301 |
| V4 | `viewport.invert` | `cornerstone.ts:83`, `StackViewport.tsx:633` | `display.invert` | no, F-301 |

Counted against the inputs: the inventory's headline says 19, its section 2 rows name 24 calls and fields, and the source has 31 because it also has the four viewport fields, `image.imageId`, the frame part of the image ID, and the globals of C1. The committed list, not any of these numbers, is what AC1 checks (routine choice 32).

Things in the target that are not library names but that the guide must cover, all read from source:

- The test double `fakeCornerstone` (`test/server.ts:79-125`), used by 14 test files. The port needs a stand-in for the view.
- `DicomViewport` (`viewer/DicomViewport.tsx`), mounted by no page, used only by tests.
- The app's own `PixelMap` type (`StackViewport.tsx:644-653`) is also built by the app without any library, for a page preview image (`pages/assurance/ReportBounds.tsx:93-104`). So `PixelMap` stays the app's type, and the guide gives an adapter from Ocelli's map to it.
- Viewer host sites: `<StackViewport>` is mounted at 9 places in 6 files (`pages/StudyPage.tsx:675`, `:695`, `:706`, `pages/ReleaseViewerPage.tsx:132`, `pages/AssuranceRefinement.tsx:1083`, `:1397`, `pages/refine/RefineStudyPage.tsx:315`, `pages/assurance/EntryPane.tsx:115`, `pages/assurance/ReportBounds.tsx:80`). The inventory of 2026-12-02 says 6 sites on 4 screens, and so does F-307's backlog row. Recorded here for the lead.

## What the specification does not cover

1. **The legacy cornerstone-core 2.x API at all.** `docs/lld/migration.md` (F-108) covers cornerstone3D event names and `rewriteListenerNames`. The guide is a new document for the 2.x API.
2. **A codemod.** HLD section 12 asks for codemods for mechanical changes. The target touches the library from one wrapper file and two components, `viewer/cornerstone.ts`, `viewer/StackViewport.tsx` and `viewer/DicomViewport.tsx`, so a codemod costs more than the edit, and every mapping above changes a concept (units, object returned, where pixels live) rather than a name. Decision: no codemod, every row documented, which is the section's own rule for "genuinely different concepts".
3. **Where it lives.** Routine choice 30: `docs/guides/legacy-cornerstone.md` and a pointer in `packages/core/README.md`, so the npm tarball carries the pointer. `docs/guides/` is not in `scripts/prose_check.py`'s scope today. Decision: add `"docs/guides/"` to `INCLUDE_PREFIXES`, so the guide is held to the voice rules like every other tracked document.
4. **How the census stays true.** Decision: a committed list, `docs/guides/legacy-cornerstone-names.json`, one object per row above with its ID, legacy name, kind and target `file:line` at a recorded target HEAD, and `scripts/guide_census.py` that checks the guide against the list, the list's Ocelli names against the built declarations, and, when given the target's path, the list against the target's source.

## Problem and reproducer

Inventory "the migration" need, and `S50-replan-inputs.md` replacement blocker 4: "no cornerstone-to-Ocelli API map exists". S53's trial port (F-307) and any other legacy app need one. Without it each call site is re-derived during the port, and the differences that are invisible in a screenshot (VOI arithmetic, the default window, zoom and pan units) are where the port goes quietly wrong.

Changed since the GUIDE draft, found in the target's source:

- **Multi-frame by URL.** Since `a67271a8` (2026-12-03) `imageIdFor` (`cornerstone.ts:214-219`) moves a trailing `frame=N` from the URL into the loader's `frame` parameter, so the library is asked for frame N, 0-based, of a multi-frame file at four URL builders. The inventory says "the client never uses the loader's `&frame=`", which was true on 2026-12-02 and is not now. F-299 and F-301 must load a chosen frame from a Part 10 URL, and F-304 AC10 proves it.
- **The cache token renews on every purge**, not only on Reload (`cornerstone.ts:140-144`).
- **Session clear would throw on an Ocelli canvas.** `blankCanvases` (`session/clear.ts:29-39`) sets `c.width = 0` on every canvas outside its `try`. On a canvas whose control was transferred to an `OffscreenCanvas`, the width setter throws `InvalidStateError` (HTML, the canvas element's placeholder state), so `clearBrowserState` (`:64-85`) would stop before `blankDocuments`, `revokeAllObjectUrls`, `clearStudyKeys`, the history reset and the broadcast to other tabs. That is a PHI-hygiene path. The guide tells the port to call `view.clear()` from the reset hook the viewport already registers (`StackViewport.tsx:182`, `onClear`) and to exclude Ocelli's canvas from the width reset. F-304 AC12 measures the throw.
- **Cine prefetch.** `StackViewport.tsx:361-368` loads the next `PREFETCH = 4` files (`:61`) ahead while playing, without displaying them. R3's view had no such call. The operator's answer to Open question 1 adds `view.prefetch(indices)` to F-301.
- More viewer sites than the inventory lists, above.

## Scope, API and compatibility

The guide's parts:

1. **Loading the library.** Script injection becomes `npm install` of the three tarballs. `@ocelli/wasm/dist` is copied to the app's same-origin `vendor/` path and named through `StackModuleUrls`. The policy header the app needs, from `docs/lld/typescript-packaging.md`'s marked block, and the observation that the target's own header already permits it. The base path and dev-server setting F-304 AC4 and AC6 establish.
2. **The call map.** The census table above, one row per committed name, with the final Ocelli names once the sibling plans are approved.
3. **Behaviour that differs**, each item stating the incumbent's rule, Ocelli's rule and the number, with its source:
   - VOI arithmetic. The incumbent's `255*((x-c)/w+0.5)` for every image against the file's function, LINEAR by default. At HLD 18.3's soft-tissue centre the two differ by 0.32 of 255 (127.500 against 127.819). The operator's ruling 1, quoted.
   - Default window with no file pair. The loader's full rescaled range against Ocelli's automatic window. The library default stays `"auto"`, and the port sets `defaultWindow: "range"` in `openStackDecodePool`'s options to get the incumbent's first paint (operator, 2026-12-08, F-300's Open question 3).
   - Colour. The target forces centre 127.5 and width 255 (`StackViewport.tsx:616`), which under the incumbent's expression is the identity, `255*((x-127.5)/255+0.5) = x`. Ocelli shows colour as stored (ruling 4). The two agree, and window drags on colour stay disabled in the app.
   - PET. `petWindow` (`cornerstone.ts:34-55`) becomes a worker rule with the same parameters (upper percentile 0.995, about 200,000 samples, at least 10 positive values), drawn with LINEAR_EXACT (ruling 2), so PET display values match. The bytes go through Ocelli's one quantiser, the cornerstone3D 1024-wide ramp, and differ from the incumbent's by at most one byte at about one level in four, a measured divergence under decision D14 (operator, 2026-12-08, F-303's open question). Values and the measured byte rows from F-303's AC8.
   - Zoom. The incumbent's `scale` is element pixels per image pixel. Ocelli's `zoom` is relative to fit, and stays relative to fit across a resize, so a resized panel refits where the incumbent keeps its absolute scale (operator, 2026-12-08, F-301's OQ2). The app's clamp `fit/20 .. fit*32` (`StackViewport.tsx:72-75`) becomes `zoom` in `1/20 .. 32`, and its percent (`:429`) is `zoom * 100`.
   - Pan. The incumbent's `translation` is in image pixels (`:422` adds `dx / scale`). Ocelli's `pan` is element CSS pixels, so `pan = translation * scale`. Two views sharing one display with different image sizes pan by the same CSS distance (routine choice 31), which matches the target's pairs today because each pair shows equal sizes.
   - Canvas pixels. The target assumes canvas pixels are element pixels (`StackViewport.tsx:637-643`). Ocelli's canvas has device pixels, and every transform it gives is in element CSS pixels, so the app's assumption still holds for what it reads.
   - The overlay transform. Three samples of `pixelToCanvas` become an exact affine (ruling 3), and the app's `toElement` and `toImage` read it through the adapter.
   - Cache. `f32` frames, per view, 256 MiB each for the port (routine choice 22), against one shared 512 MiB cache of 16-bit frames.
   - VOI LUT and Modality LUT Sequences, displayed as the loader displays them, and the XA and XRF exclusion Ocelli records (routine choice 14, F-300). Two differences, each decided by the operator on 2026-12-08. A VOI LUT item's output reaches display bytes by DICOM's declared output range, `round(v * 255 / (2^bits - 1))`, where the incumbent shifts by the largest entry's bit length, so a 16-bit table holding 12-bit values draws darker in Ocelli (F-300 AC7's numbers). A window drag on a frame carrying a VOI LUT Sequence is refused by name, `voi-lut-active`, where the incumbent ignores it silently, and `view.useFileVoiLut(false)` drops the file's LUT so the drag applies (F-300's Open question 4, F-301 AC31).
   - Prefetch. The incumbent's cine loads the next four files ahead. `view.prefetch(indices)` does the same without drawing, bounded by the view's cache budget, and F-301's cine measurement runs both from a resident cache and from a cold cache with prefetch.
4. **Purge, late loads and session clear.** The app's `purgeEpoch` (`cornerstone.ts:139-195`) becomes optional, because a frame from an older stack epoch is refused by the view. Study change: `release()` and `setStack` on each view, then `pool.releaseBodies()`. Sign-out and the other clear reasons: `view.clear()` in the reset hook, and the canvas exclusion above. A 401 surfaces as the fetch refusal with its status (F-299).
5. **Tests.** Replacing `fakeCornerstone`: what a stand-in for the view must implement for the 14 test files, derived from the calls in part 2.
6. **A worked example.** F-304's template app, `packages/core/browser/stack-consumer/src/main.tsx`, which F-304 compiles with the target's toolchain and runs. The guide includes it by reference with line anchors, so the example cannot rot without a gate going red.

Non-goals: the port itself (F-307, S53), UI redesign, a codemod, cornerstone3D 5.8.2 (already `docs/lld/migration.md`).

### `scripts/guide_census.py`

```text
python3 scripts/guide_census.py                     # guide vs list, Ocelli names vs built .d.ts, example anchors
python3 scripts/guide_census.py --target PATH       # also re-derives the list from the target's src, read only
```

- Default mode refuses: a list entry with no table row or with two, a row with an empty Ocelli column that does not say "nothing" with a reason, an Ocelli name not exported by the built `packages/core/dist/index.d.ts` or `packages/react/dist/index.d.ts` (a `view.member` name is checked as a member of the exported interface its row names), and an example anchor that does not resolve in F-304's template. Exports are read through a small Node helper using the `typescript` package already in the workspace, not by a regular expression over declarations.
- `--target` mode reads every non-test `.ts` and `.tsx` under `PATH/src`, collects member accesses on values typed by the target's `Cornerstone`, `WadoLoader`, `CsImage` and `CsViewport` declarations and the `getImage` result, and refuses when the set differs from the list, naming each extra and each missing name. It opens files only for reading.
- Runs in the `packages` gate after `package_check.py`, which has just built `dist`. `--target` is not gated, because the target is outside this repository. The implementer runs it at S52 and F-307 runs it at the start of the port.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| F-307's trial port | `docs/guides/legacy-cornerstone.md` | the target's call sites | a port that maps each name and each behaviour |
| `packages/core/README.md` readers, npm tarball | one pointer line | outside the `<!-- example: -->` markers `readme.mjs` parses | a link |
| `gate packages` | `scripts/guide_census.py` | after the build | refusal naming the row |
| `gate prose` | `scripts/prose_check.py` with `docs/guides/` added | every run | voice rules over the guide |
| Unchanged consumers: `readme.mjs --check` | the README examples | the pointer must not sit inside a marker | as today |

Providers whose names the guide cites: F-299 (entries, fetch refusals), F-300 (facts, workers, module URLs, window rules), F-301 (the view and its React binding), F-302 (release calls), F-303 (the PET rule), F-305 (pixel map and transforms), F-304 (the example).

## Names from the approved sibling plans

The guide's Ocelli column is written from the approved plans of the 2026-12-08 design round and closed against the built exports (AC2), so a name renamed in a later review is caught there.

| Name | Approved plan | Owner |
|---|---|---|
| `StackView`, `createStackView`, `OcelliStackView`, `useStackView`, `StackDisplay`, `StackEntry`, `view.show`, `view.prefetch`, `view.useFileVoiLut`, `setStack`, `setDisplay`, `fit`, `resize`, `clear`, `destroy`, `rows`, `columns`, `facts`, `fitScale` | `.claude/plans/F-301-design.md`, routine choices 17 to 19 | F-301 |
| `openStackDecodePool`, `StackDecodePool`, `StackModuleUrls`, `StackWorkerOptions`, `FrameFacts`, `readFrameFacts`, `defaultWindow` | `.claude/plans/F-300-design.md` | F-300 |
| `FrameSource`, `StackFetchOptions`, `FetchRefusal` | `.claude/plans/F-299-design.md` | F-299 |
| `view.release`, `view.releaseFrame`, `releaseFrame`, `pool.releaseBodies` | `.claude/plans/F-302-design.md` | F-302 |
| `INCUMBENT_PET_WINDOW`, `PercentileWindowRule`, `ptWindow` | `.claude/plans/F-303-design.md` | F-303 |
| `view.pixelMap`, `view.onView`, `StackPixelMap`, `imageToElement`, `elementToImage`, `useStackPixelMap` | `.claude/plans/F-305-design.md`, routine choice 29 | F-305 |

The points the drafts left open are settled by the operator's answers of 2026-12-08 and recorded in the owners' plans: `StackEntry` is `{ url, frame }` (row C12), `view.prefetch(indices)` exists (row C11), zoom stays relative to fit across a resize (row C20), the default window rule is `"auto"` with the port setting `"range"`, and a window drag on a VOI LUT frame is refused by name with `useFileVoiLut(false)` to drop the LUT.

## State transitions and invariants

Not applicable. The story writes a document, a name list and a stateless check.

## Ownership, commit and recovery

Not applicable. No runtime resource.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Every entry of `legacy-cornerstone-names.json` has exactly one row in the guide's call map, with an Ocelli name or "nothing" and a reason. Negative probes: an entry with no row, a duplicated row, and a row with an empty Ocelli column, each refused with its own reason | `scripts/guide_census.py`, its unit tests | A silently omitted call. A count checked instead of names | implementation, Claude |
| AC2 | Every Ocelli name in the call map is exported by the built `@ocelli/core` or `@ocelli/react` declarations, or is a member of the exported interface its row names. Negative probe: a row citing a name absent from `dist`, refused | `guide_census.py` after `npm run build` | A guide naming an API renamed in review | implementation, closed after F-299 to F-305 integrate |
| AC3 | `guide_census.py --target /data/projects/dicom-tools/frontend` reports the same 31 names as the committed list at the recorded target HEAD, and refuses a synthetic target copy with one extra `cs.getEnabledElement(...)` call and one with `petWindow` removed | manual run recorded in the review, unit tests over synthetic sources | The inventory's 19 or 24. A census that drifted from the target | implementation, Claude, reviewer reruns |
| AC4 | The worked example is F-304's template, and every anchor the guide cites resolves in it | `guide_census.py`, F-304's runner compiling and running the example | Example code that does not compile | integration, after F-304 |
| AC5 | Every number in "Behaviour that differs" cites its source: HLD 18.3 for 0.32 of 255, the vendored bundle for each incumbent formula, F-303's AC8 for the PET display values and the one-byte divergence under D14, F-300's AC7 for the VOI LUT bytes, F-301's measurement for cine, the operator's ruling for each decided item | reviewer, one line per number in the review file | An unmeasured number. A paraphrased formula | review, Claude author, independent reviewer |
| AC6 | The colour identity is stated with its derivation, `255*((x-127.5)/255+0.5) = x`, and the guide says the two agree under ruling 4 | reviewer checks the algebra | A guide telling the port to set a colour window | review |
| AC7 | The session-clear section names the `InvalidStateError` from `blankCanvases`' width reset, cites F-304 AC12's observation, and gives the replacement: `view.clear()` in the reset hook and the canvas exclusion | reviewer against F-304 AC12's printed result | A guide that keeps the width reset, which would stop the PHI clear midway | review, after F-304 |
| AC8 | The multi-frame row maps the trailing `frame=N` to the entry's 0-based frame and cites F-304 AC10 | reviewer | A 1-based mapping | review, after F-304 |
| AC9 | The prefetch row maps the target's `PREFETCH = 4` loads to `view.prefetch(indices)`, states that prefetched frames are kept and not drawn and are bounded by the view's cache budget, and cites F-301's cold-cache cine run with prefetch | reviewer, and AC2 for the name | A guide implying a prefetch that draws, or a cine figure from the resident run presented as the port's first play-through | review |
| AC10 | `docs/guides/` is in `prose_check.py`'s scope and the guide passes. `readme.mjs --check` still passes with the README pointer | `gate prose`, `gate packages` | A pointer inside an example marker that breaks F-294's proof | integration |
| AC11 | `docs/lld/migration.md` gains one paragraph naming the guide and saying it covers cornerstone-core 2.6.1 with cornerstoneWADOImageLoader 4.1.5 | reviewer | Two migration documents with no link between them | review |

## Approach

1. A Claude agent: `legacy-cornerstone-names.json` from the census above, `guide_census.py` with its unit tests over synthetic guide and target sources, AC1 and AC3 first, run against the real target. 2. A Claude agent: parts 1, 2 and 6 of the guide, drafted from the approved sibling plans. 3. A Claude agent: parts 3, 4 and 5. 4. After F-299 to F-305 integrate, close AC2 against the built declarations, and after F-304, AC4, AC7 and AC8. 5. The `prose_check.py` scope line, the README pointer, the LLD paragraph, the `packages` gate line.

Rejected: a codemod (item 2 above). Extending `docs/lld/migration.md` (it is the living design record of F-108, not user documentation for a different incumbent). A census by regular expression over declaration files (re-exports and interfaces defeat it).

Size: census list and script 1 d, guide tables 0.5 d, behaviour sections 1.5 d, closure against built names and review 0.5 d. Provisional 3.5 d against the backlog's 1w and the GUIDE draft's 2 to 3 d. The extra is the census script's target mode, the four behaviours the source revealed since the draft, and the design round's decided differences (VOI LUT bytes and drags, PET's one byte, refit on resize, prefetch).

## Dependencies, write ownership and resources

- Declared: F-301. Source-level: F-299, F-300, F-302, F-303, F-305 for names, F-304 for the example and the AC7 and AC8 observations. So this story closes last in the sprint. Its list, script and drafts can start at once.
- Writes: `docs/guides/legacy-cornerstone.md`, `docs/guides/legacy-cornerstone-names.json`, `scripts/guide_census.py`, its Node export helper, `scripts/tests/test_guide_census.py`, `scripts/prose_check.py` (one tuple entry), `packages/core/README.md` (one pointer line), `bin/ocelli.sh` (one line in the `packages` arm), `docs/lld/migration.md`, `README.md` (a link).
- Shared: `bin/ocelli.sh` `packages` arm, `packages/core/README.md` (F-300 and F-301 may add usage), `scripts/prose_check.py`. Small edits, three-way merge.
- No GPU, no corpus. `--target` reads a repository outside this one and must never write to it.

## Verification and evidence reuse

Focused: `python3 scripts/guide_census.py`, `python3 -m unittest scripts/tests/test_guide_census.py`, `python3 scripts/guide_census.py --target /data/projects/dicom-tools/frontend` with the target's HEAD recorded, `python3 scripts/prose_check.py`, `bin/ocelli.sh gate packages`. Final: the feature profile at the integration tree on this Linux host. The story needs no device. The target HEAD is part of AC3's evidence identity, and a new target commit invalidates it.

Development verification runs on Linux. If a profile runs `gate corpus`, the seven lossy decode-digest rows `syntax/j2k_lossy.dcm`, `j2k_lossy_empty_bot.dcm`, `htj2k_lossy.dcm`, `htj2k_lossy_empty_bot.dcm`, `jpegxl_lossy.dcm`, `jpegxl_lossy_empty_bot.dcm` and `jpegxl_xyb_rgb8.dcm` are named in this story's evidence as a known Linux environment difference and never recorded as a Linux pass. Any other corpus failure blocks.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no. The guide replaces the incumbent's main-thread `getPixelData` with a worker rule, D3
- Render-loop allocation: not touched
- unsafe: none
- Tier A (WebGPU): n/a, documentation. The guide states that the view draws through the CPU raster on every tier under Option A
- Tier B (WebGL2): n/a, documentation, the same statement
- Tier C (CPU): n/a, documentation

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| unit | AC1 to AC3 refusals and positives over synthetic inputs | `scripts/tests/test_guide_census.py` |
| integration | AC1, AC2, AC4, AC10 over the real files | `gate packages`, `gate prose` |
| review | AC5 to AC9, AC11 | `.claude/reviews/F-306-*-pass-N.md` |

The guide quotes pixel arithmetic but implements none, so it needs no fixture of its own. Each number it states cites the fixture or measurement that owns it (AC5).

## Parity surface covered

None. Appendix B covers cornerstone3D, not cornerstone-core 2.x.

## Deviations

None.

## LLD impact

`docs/lld/migration.md`, one paragraph (AC11).

## User-facing documentation impact

`README.md`: a "Coming from cornerstone-core 2.x" link to the guide. `packages/core/README.md`: one pointer line outside the example markers. `examples/folder-viewer/src/more.html`: one row naming the guide, if `more.html` lists library documents, to be confirmed by `/implement-feature` section 7's search. `use.html`: no change.

## Open questions

1. **Prefetch without display.** Answered by the operator, 2026-12-08, S52 design round, "Accept all recommendations": option (a), F-301 adds `view.prefetch(indices)`, which fetches, decodes and keeps frames in the render worker's cache without drawing them, refused by epoch like `show` and bounded by the cache budget, and F-301's cine measurement adds a cold-cache run with prefetch. What it changed: row C11 maps the target's prefetch to `view.prefetch`, the behaviour section gains a prefetch item, AC9 states what the row must say, and the names table lists `view.prefetch` under F-301.

Also applied from the same round, each decided in its owner's plan and reflected here: frame selection is `{ url, frame }` (row C12, AC8), one render worker per view with a shared decode pool under D-36 (row C6), the default window rule (behaviour section), VOI LUT bytes and window drags (behaviour section), PET's one-byte divergence under D14 (behaviour section, AC5), zoom relative to fit across a resize (row C20). Every part is implemented by a Claude agent and reviewed by a separate Claude agent who is not its author, no GLM.

Answered earlier and reused, not reopened: VOI arithmetic, PET function, overlays option A, colour as stored (operator, 2026-12-03, rulings 1 to 4). Location, shared pan, committed list, names, units and cache size (routine choices 17, 19, 22, 29, 30, 31 and 32, operator decision 5, 2026-12-03).

## Implementation notes

Recorded by the implementer during review pass 1, 2026-12-09.

- **Placeholders and release.** `scripts/guide_census.py` refuses every `<!-- pending: ... -->` placeholder in the guide, whatever story it names, unless run with `--allow-pending`. The `packages` arm of `bin/ocelli.sh` passes `--allow-pending` until F-304 lands and the four F-304 blocks and the F-301 AC24 block are filled. Only `/release` runs `python3 scripts/guide_census.py` without the flag, as the last preflight item, 12, of `.claude/commands/release.md` and item 12 of `docs/RELEASE.md`'s preflight list, so a guide that still carries a placeholder cannot ship. It was appended rather than inserted, so no existing preflight number moved. `/close-sprint` reaches the census only through `gate --sprint` and the `packages` arm, with the flag, so a sprint can close while the operator's F-301 AC24 cine figure is pending. The refusal matches the comment in any case and spacing, and also the visible marker, the word Pending opening bold or italic text in either spelling, a list item or a table cell. The success line counts placeholders, not markers. Once `packages/core/browser/stack-consumer/src/main.tsx` exists, the census also refuses a guide that cites no `example-anchor` in it.
- **Files outside the write list.** Three writes follow from listed ones and are not in "Dependencies, write ownership and resources": `scripts/guards/catalogue.py` (the `guide-census` entry, because the guard census claims every refusal of a new script), `ci/guard-probe-budget.json` (the entry's site count and the `prose_check.py` `INCLUDE_PREFIXES` digest, through `guard_census.py --record`), and `docs/runbooks/guard-verification.md` (re-rendered by `--render-runbook`). F-310 also edits the runbook, so the merge re-renders it rather than resolving the generated table by hand.
- **Ocelli cells.** The census checks every identifier path in every code span of an Ocelli cell, as well as the checked-names column. Each segment of a dotted path is resolved through the built declarations, starting from an export, a receiver the guide declares above its call map (`view`, `pool`, `display`, `map` and `facts`) or a field of a type the row's checked column cites, and each object-literal key is resolved as a field of a type that row cites. A quoted dotted name is an event name and must be in the built `OCELLI_EVENTS`. A span the checker cannot resolve that way is refused, with two exemptions: the exact spans in `NOT_API` (a shell command, two paths, `f32`, the `_cb` token, `frame=N` and the legacy worker-count formula), with `scale` and `translation` alone in rows V1 and V2 only (`LEGACY_TERM_ROWS`), and a call argument that is exactly one of `PLACEHOLDERS`, neither dotted nor called. Since review pass 4, any other quoted string must be compared with, or be the value of a key of, a member whose type is a union of string literals, which `scripts/guide_census_ts.mjs` reports as an `Owner.member` entry of `literal` values, and must be one of them. `==` and `!=` are refused, as is bracket access, and the checked-names column refuses any span that is not `Name` or `Name.member`. The three exemption sets are pinned to literal values by a unit test. The census reads the call map only, and the guide says its other code was checked by hand.
- **Purge entry points.** The wrapper's `purgeImageCaches`, `enterStudy`, `forgetStudy`, `reloadImages` and `onReload` are the application's names, not cornerstone's, so they are in the guide's purge section with their callers and Ocelli bodies and not in the name list or the census.
- **`--target` scope.** It follows values typed by the wrapper's five types and the loader schemes in strings. An access through `any` and a global outside those types are not seen, and the guide says so.
- **F-304's evidence and anchors.** Review pass 9 filled the F-304 AC4, AC6, AC10 and AC12 blocks and the worked example from F-304's commit `b5a7ccc8` (its runner's assertions, its plan's implementation notes and `docs/lld/typescript-packaging.md`), and added one placeholder for F-304's AC16, the equipped rerun on the Mac. The branch was moved onto `b5a7ccc8` so the worked example's five `example-anchor`s resolve against `packages/core/browser/stack-consumer/src/main.tsx` in the tree.
